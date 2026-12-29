//! One small metadata file, shared by the window app and the command line.
//!
//! Writers take an exclusive lock, re-read, change and replace the file in one step, so two
//! programs creating profiles at the same time cannot lose each other's changes.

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
    let metadata: Metadata = serde_json::from_slice(&bytes).map_err(|e| Error::Corrupt(e.to_string()))?;
    if metadata.schema > SCHEMA {
        return Err(Error::invalid("This list was saved by a newer version of RunApart. Update RunApart to open it."));
    }
    Ok(Some(metadata))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AppEntry;

    fn store() -> (tempfile::TempDir, Store) {
        let tmp = tempfile::tempdir().unwrap();
        let data = DataRoot::open(tmp.path().join("data")).unwrap();
        (tmp, Store::new(data))
    }

    fn add(store: &Store, key: &str) {
        store
            .update(|m| {
                m.apps.push(AppEntry { key: key.into(), name: key.into() });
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
        assert_eq!(store.read().unwrap().apps.len(), 80);
    }

    #[test]
    fn a_damaged_file_falls_back_to_the_backup() {
        let (_tmp, store) = store();
        add(&store, "one");
        add(&store, "two");
        fs::write(store.data().metadata_file(), "{ half a fi").unwrap();
        assert_eq!(store.read().unwrap().apps.len(), 1);
        add(&store, "three");
        assert_eq!(store.read().unwrap().apps.len(), 2);
    }

    #[test]
    fn a_failed_change_writes_nothing_and_newer_files_are_left_alone() {
        let (_tmp, store) = store();
        add(&store, "one");
        let failed: Result<()> = store.update(|m| {
            m.apps.clear();
            Err(Error::invalid("no"))
        });
        assert!(failed.is_err());
        assert_eq!(store.read().unwrap().apps.len(), 1);

        fs::write(store.data().metadata_file(), r#"{"schema":99}"#).unwrap();
        assert!(matches!(store.read(), Err(Error::Invalid(_))));
        assert!(store.update(|_| Ok(())).is_err());
    }
}
