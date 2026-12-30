//! One small file with the list of accounts.
//!
//! Writers take an exclusive lock, re-read, change and replace the file in one step, so two
//! programs changing it at the same time cannot lose each other's changes.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::error::{Error, Result};
use crate::model::{Metadata, SCHEMA};
use crate::paths::DataRoot;

const MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Store {
    data: DataRoot,
}

impl Store {
    pub fn new(data: DataRoot) -> Self {
        Self { data }
    }

    pub fn data(&self) -> &DataRoot {
        &self.data
    }

    pub fn read(&self) -> Result<Metadata> {
        let lock = self.lock_handle()?;
        lock.lock_shared().map_err(Error::io(self.data.lock_file("metadata")))?;
        self.load()
    }

    pub fn update<T>(&self, change: impl FnOnce(&mut Metadata) -> Result<T>) -> Result<T> {
        let lock = self.lock_handle()?;
        lock.lock().map_err(Error::io(self.data.lock_file("metadata")))?;
        let mut metadata = self.load()?;
        let value = change(&mut metadata)?;
        self.save(&metadata)?;
        Ok(value)
    }

    fn lock_handle(&self) -> Result<File> {
        open_lock(&self.data.lock_file("metadata"))
    }

    fn load(&self) -> Result<Metadata> {
        let path = self.data.metadata_file();
        match parse(&path) {
            Ok(Some(metadata)) => Ok(metadata),
            Ok(None) => Ok(Metadata::default()),
            Err(Error::Corrupt(reason)) => {
                // The backup is the last state that was written completely.
                match parse(&path.with_extension("json.bak")) {
                    Ok(Some(metadata)) => {
                        let aside = path.with_extension(format!("damaged-{}.json", crate::model::now()));
                        let _ = fs::copy(&path, aside);
                        Ok(metadata)
                    }
                    _ => Err(Error::Corrupt(reason)),
                }
            }
            Err(e) => Err(e),
        }
    }

    fn save(&self, metadata: &Metadata) -> Result<()> {
        let path = self.data.metadata_file();
        let temp = path.with_extension("json.new");
        let text = serde_json::to_vec_pretty(metadata).map_err(|e| Error::Corrupt(e.to_string()))?;
        {
            let mut options = OpenOptions::new();
            options.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&temp).map_err(Error::io(&temp))?;
            file.write_all(&text).and_then(|()| file.sync_all()).map_err(Error::io(&temp))?;
        }
        if first_version(&path) {
            // Kept for good, so nothing from before the change of format is ever lost.
            let old = path.with_file_name("profiles-before-0.3.json");
            fs::copy(&path, &old).map_err(Error::io(&old))?;
        }
        if matches!(parse(&path), Ok(Some(_))) {
            fs::copy(&path, path.with_extension("json.bak")).map_err(Error::io(&path))?;
        }
        fs::rename(&temp, &path).map_err(Error::io(&path))
    }
}

pub fn open_lock(path: &Path) -> Result<File> {
    OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path).map_err(Error::io(path))
}

fn parse(path: &Path) -> Result<Option<Metadata>> {
    let size = match fs::metadata(path) {
        Ok(meta) => meta.len(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::io(path)(e)),
    };
    if size > MAX_BYTES {
        return Err(Error::Corrupt("the file is far larger than it should be".into()));
    }
    let bytes = fs::read(path).map_err(Error::io(path))?;
    let corrupt = |e: serde_json::Error| Error::Corrupt(e.to_string());
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(corrupt)?;
    match value["schema"].as_u64() {
        Some(1) => Ok(Some(Metadata::from_first_version(value))),
        Some(n) if n > u64::from(SCHEMA) => {
            Err(Error::invalid("This list was saved by a newer version of RunApart. Update RunApart to open it."))
        }
        _ => serde_json::from_value(value).map(Some).map_err(corrupt),
    }
}

fn first_version(path: &Path) -> bool {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|value| value["schema"] == 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Profile, ProfileColor, ProfileIcon};

    fn store() -> (tempfile::TempDir, Store) {
        let tmp = tempfile::tempdir().unwrap();
        let data = DataRoot::open(tmp.path().join("data")).unwrap();
        (tmp, Store::new(data))
    }

    fn add(store: &Store, key: &str) {
        store
            .update(|m| {
                m.profiles.push(Profile {
                    id: uuid::Uuid::new_v4(),
                    app: "claude-desktop".into(),
                    label: key.into(),
                    color: ProfileColor::Blue,
                    icon: ProfileIcon::Letter,
                    dir: crate::paths::new_token(),
                    created_at: 1,
                    last_opened: None,
                    shortcut: None,
                });
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn concurrent_writers_keep_every_change() {
        let (_tmp, store) = store();
        std::thread::scope(|s| {
            for t in 0..8 {
                let store = store.clone();
                s.spawn(move || (0..10).for_each(|i| add(&store, &format!("{t}-{i}"))));
            }
        });
        assert_eq!(store.read().unwrap().profiles.len(), 80);
    }

    #[test]
    fn a_damaged_file_falls_back_to_the_backup() {
        let (_tmp, store) = store();
        add(&store, "one");
        add(&store, "two");
        fs::write(store.data().metadata_file(), "{ half a fi").unwrap();
        assert_eq!(store.read().unwrap().profiles.len(), 1);
        add(&store, "three");
        assert_eq!(store.read().unwrap().profiles.len(), 2);
    }

    #[test]
    fn a_failed_change_writes_nothing_and_newer_files_are_left_alone() {
        let (_tmp, store) = store();
        add(&store, "one");
        let failed: Result<()> = store.update(|m| {
            m.profiles.clear();
            Err(Error::invalid("no"))
        });
        assert!(failed.is_err());
        assert_eq!(store.read().unwrap().profiles.len(), 1);

        fs::write(store.data().metadata_file(), r#"{"schema":99}"#).unwrap();
        assert!(matches!(store.read(), Err(Error::Invalid(_))));
        assert!(store.update(|_| Ok(())).is_err());
    }

    #[test]
    fn a_list_from_before_keeps_its_desktop_accounts_and_forgets_nothing() {
        let (_tmp, store) = store();
        let old = r#"{"schema":1,"apps":[{"key":"claude","name":"Claude"}],"profiles":[
            {"id":"00000000-0000-0000-0000-000000000001","app":"claude","label":"Work","color":"green","icon":"briefcase",
             "route":{"kind":"desktop","adapter":"claude-desktop"},"dir":"abcdefghij","created_at":5,"archived_at":null,"sign_in":"confirmed"},
            {"id":"00000000-0000-0000-0000-000000000002","app":"claude","label":"Web","color":"blue","icon":"person",
             "route":{"kind":"web","adapter":"google-chrome","url":"https://claude.ai/"},"dir":"bcdefghijk","created_at":6}],
            "workspaces":[],"settings":{"theme":"dark","text_scale":1.25,"reduce_motion":true,"preferred_browser":null}}"#;
        fs::write(store.data().metadata_file(), old).unwrap();
        let check = |m: &Metadata| {
            assert_eq!(m.profiles.len(), 1);
            assert_eq!((m.profiles[0].app.as_str(), m.profiles[0].dir.as_str()), ("claude-desktop", "abcdefghij"));
            assert_eq!(m.retired.len(), 1);
            assert_eq!(m.retired[0]["dir"], "bcdefghijk");
            assert_eq!(m.settings.text_scale, 1.25);
        };
        check(&store.read().unwrap());
        store.update(|_| Ok(())).unwrap();
        check(&store.read().unwrap());
        let kept = store.data().metadata_file().with_file_name("profiles-before-0.3.json");
        assert_eq!(fs::read_to_string(kept).unwrap(), old);
    }
}
