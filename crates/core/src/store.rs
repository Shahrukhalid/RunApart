//! One small file with the list of accounts.
//!
//! Writers take an exclusive lock, re-read, change and replace the file in one step, so two
//! programs changing it at the same time cannot lose each other's changes.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::error::{Error, Recovery, Result};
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

    /// Only reads. What is wrong with the file is put right by the next change, under its lock.
    fn load(&self) -> Result<Metadata> {
        let path = self.data.metadata_file();
        let damaged = match self.parse(&path) {
            Ok(Some(metadata)) => return Ok(metadata),
            Ok(None) => false,
            Err(Error::Corrupt(_)) => true,
            Err(e) => return Err(e),
        };
        match self.backup() {
            // The backup is the last state that was written completely.
            Some((path, at, mut metadata)) if damaged && path == self.data.backup_file() => {
                metadata.recovered = Some(at);
                Ok(metadata)
            }
            // Folders of copies without any list: not a first start either.
            backup if backup.is_some() || damaged || self.data.has_copies() => {
                let backup = backup.map(|(_, at, m)| (at, m.profiles.len() + m.set_aside.len()));
                Err(Error::Recover(Recovery { damaged, backup, stamp: self.stamp() }))
            }
            _ => Ok(Metadata::default()),
        }
    }

    /// The newest complete list from before: file, time and content.
    fn backup(&self) -> Option<(PathBuf, i64, Metadata)> {
        self.backup_files().into_iter().find_map(|path| {
            let mut metadata = self.parse(&path).ok()??;
            metadata.doubt_accounts();
            let at = fs::metadata(&path).ok()?.modified().ok()?;
            let at = at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            Some((path, at, metadata))
        })
    }

    fn backup_files(&self) -> [PathBuf; 4] {
        let root = self.data.root();
        [self.data.backup_file(), root.join(BEFORE_0_4), root.join(BEFORE_0_3_1), root.join(BEFORE_0_3)]
    }

    /// Changes with every byte of the list and of its backups, and with a file that comes or goes.
    fn stamp(&self) -> u64 {
        let files = std::iter::once(self.data.metadata_file()).chain(self.backup_files());
        files.fold(HASH_START, |hash, path| match fs::read(&path) {
            Ok(bytes) => hash_of(hash_of(hash, &(bytes.len() as u64 + 1).to_le_bytes()), &bytes),
            Err(e) => hash_of(hash, if e.kind() == std::io::ErrorKind::NotFound { &[0] } else { &[1] }),
        })
    }

    /// Goes on with the backup, or with an empty list. Nothing is deleted: a damaged list and an
    /// unused backup are kept beside the new one. `asked` is the question the person answered. If
    /// anything changed since, nothing is written and the question has to be asked again.
    pub fn recover(&self, use_backup: bool, asked: Option<&Recovery>) -> Result<()> {
        let lock = self.lock_handle()?;
        lock.lock().map_err(Error::io(self.data.lock_file("metadata")))?;
        if asked.is_some_and(|asked| asked.stamp != self.stamp()) {
            return Err(Error::Outdated);
        }
        match self.parse(&self.data.metadata_file()) {
            // There is a list again. Nothing to recover.
            Ok(Some(_)) => return Ok(()),
            Ok(None) | Err(Error::Corrupt(_)) => {}
            // A newer format, or a file that cannot be read at the moment, is not damage.
            Err(e) => return Err(e),
        }
        let backup = self.backup();
        if use_backup {
            let (_, at, metadata) = backup.ok_or_else(|| Error::NotFound("A usable backup".into()))?;
            return self.save(&Metadata { recovered: Some(at), ..metadata });
        }
        let file = self.data.backup_file();
        if file.exists() {
            self.keep_aside(&file, "unused")?;
            fs::remove_file(&file).map_err(Error::io(&file))?;
        }
        self.save(&Metadata::default())
    }

    fn save(&self, metadata: &Metadata) -> Result<()> {
        if let Some(why) = metadata.contradiction() {
            return Err(Error::Corrupt(format!("{why}. The change was not saved.")));
        }
        let path = self.data.metadata_file();
        // Looked at first: a file that is neither a good list nor a damaged one is never replaced.
        let (good, damaged) = match self.parse(&path) {
            Ok(there) => (there.is_some(), false),
            Err(Error::Corrupt(_)) => (false, true),
            Err(e) => return Err(e),
        };
        let temp = path.with_extension("json.new");
        let metadata = Metadata { schema: SCHEMA, ..metadata.clone() };
        write_private(&temp, &serde_json::to_vec_pretty(&metadata).map_err(|e| Error::Corrupt(e.to_string()))?)?;
        // Kept for good, so nothing from before a change of format is ever lost.
        let before = match schema_of(&path).filter(|_| good) {
            Some(1) => Some(BEFORE_0_3),
            Some(2) => Some(BEFORE_0_3_1),
            Some(3) => Some(BEFORE_0_4),
            _ => None,
        };
        if let Some(old) = before.map(|name| path.with_file_name(name)).filter(|old| !old.exists()) {
            fs::copy(&path, &old).map_err(Error::io(&old))?;
        }
        if good {
            let half = path.with_extension("json.bak.new");
            fs::copy(&path, &half).map_err(Error::io(&half))?;
            fs::rename(&half, self.data.backup_file()).map_err(Error::io(&path))?;
        } else if damaged {
            self.keep_aside(&path, "damaged")?;
        }
        fs::rename(&temp, &path).map_err(Error::io(&path))
    }

    /// Copies a file to `profiles.<what>-<contents>.json`. The same contents are kept once, and at
    /// most three different ones.
    fn keep_aside(&self, file: &Path, what: &str) -> Result<()> {
        let bytes = fs::read(file).map_err(Error::io(file))?;
        let mark =
            bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
        let start = format!("profiles.{what}-");
        let name = self.data.root().join(format!("{start}{mark:016x}.json"));
        if name.exists() {
            return Ok(());
        }
        write_private(&name, &bytes)?;
        let mut kept: Vec<_> = fs::read_dir(self.data.root())
            .map_err(Error::io(self.data.root()))?
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(&start) && e.path() != name)
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        kept.sort();
        for (_, old) in kept.iter().rev().skip(MOST_KEPT - 1) {
            fs::remove_file(old).map_err(Error::io(old))?;
        }
        Ok(())
    }

    fn parse(&self, path: &Path) -> Result<Option<Metadata>> {
        let Some(value) = read_json(path)? else { return Ok(None) };
        let corrupt = |e: serde_json::Error| Error::Corrupt(e.to_string());
        let schema = value.get("schema").and_then(Value::as_u64);
        if schema.is_some_and(|n| n > u64::from(SCHEMA)) {
            return Err(Error::invalid(
                "This list was saved by a newer version of RunApart. Update RunApart to open it.",
            ));
        }
        // Every version writes both, also when the list is empty. Without them it is only a part.
        if !schema.is_some_and(|n| n > 0) || !value.get("profiles").is_some_and(Value::is_array) {
            return Err(Error::Corrupt("the list of copies is not complete".into()));
        }
        let mut metadata = match schema {
            Some(1) => Metadata::from_first_version(&value),
            _ => {
                let mut metadata: Metadata = serde_json::from_value(Value::Object(value)).map_err(corrupt)?;
                if schema == Some(2)
                    && let Ok(Some(before)) = read_json(&self.data.root().join(BEFORE_0_3))
                {
                    metadata.restore_from_before(&Value::Object(before));
                }
                metadata
            }
        };
        metadata.sort_out();
        // Known from now on, for whoever asks for the app of a copy.
        let _ = metadata.apps();
        Ok(Some(metadata))
    }
}

const BEFORE_0_3: &str = "profiles-before-0.3.json";
const BEFORE_0_3_1: &str = "profiles-before-0.3.1.json";
const BEFORE_0_4: &str = "profiles-before-0.4.json";

const HASH_START: u64 = 0xcbf2_9ce4_8422_2325;

fn hash_of(start: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(start, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

const MOST_KEPT: usize = 3;

fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(Error::io(path))?;
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(Error::io(path))
}

pub fn open_lock(path: &Path) -> Result<File> {
    OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path).map_err(Error::io(path))
}

fn read_json(path: &Path) -> Result<Option<Map<String, Value>>> {
    let size = match fs::metadata(path) {
        Ok(meta) => meta.len(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::io(path)(e)),
    };
    if size > MAX_BYTES {
        return Err(Error::Corrupt("the file is far larger than it should be".into()));
    }
    let value: Value =
        serde_json::from_slice(&fs::read(path).map_err(Error::io(path))?).map_err(|e| Error::Corrupt(e.to_string()))?;
    // Half a file can still be valid on its own, such as a number.
    match value {
        Value::Object(fields) => Ok(Some(fields)),
        _ => Err(Error::Corrupt("it is not a list of copies".into())),
    }
}

fn schema_of(path: &Path) -> Option<u64> {
    read_json(path).ok()??.get("schema")?.as_u64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Profile, ProfileColor, ProfileIcon, SetAside, SignIn, Why};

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
                    sign_in: SignIn::Pending,
                    check: None,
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
    fn names(store: &Store, start: &str) -> usize {
        let all = fs::read_dir(store.data().root()).unwrap().flatten();
        all.filter(|f| f.file_name().to_string_lossy().starts_with(start)).count()
    }

    #[test]
    fn a_missing_list_is_not_a_first_start() {
        let (_tmp, store) = store();
        assert!(store.read().unwrap().profiles.is_empty(), "a first start is empty");
        add(&store, "one");
        add(&store, "two");
        let list = store.data().metadata_file();
        fs::remove_file(&list).unwrap();
        let missing = |r: Result<Metadata>| match r {
            Err(Error::Recover(r)) => r,
            other => panic!("{other:?}"),
        };
        assert_eq!(missing(store.read()).backup.map(|(_, n)| n), Some(1));
        assert!(store.update(|_| Ok(())).is_err(), "nothing overwrites it before the person has chosen");
        assert!(!list.exists());
        store.recover(true, None).unwrap();
        let read = store.read().unwrap();
        assert_eq!((read.profiles.len(), read.recovered.is_some()), (1, true));
        store.recover(false, None).unwrap();
        assert_eq!(store.read().unwrap().profiles.len(), 1, "a second answer changes nothing");

        // Starting over keeps the backup under another name.
        fs::remove_file(&list).unwrap();
        store.recover(false, None).unwrap();
        assert!(store.read().unwrap().profiles.is_empty());
        assert_eq!(names(&store, "profiles.unused-"), 1);
    }

    #[test]
    fn folders_without_a_list_are_noticed() {
        let (_tmp, store) = store();
        let dir = store.data().create_profile_dir(&crate::paths::new_token()).unwrap();
        assert!(store.read().is_ok(), "an empty folder holds nothing to lose");
        fs::write(dir.join("data"), "x").unwrap();
        assert!(matches!(store.read(), Err(Error::Recover(Recovery { damaged: false, backup: None, .. }))));
        store.recover(false, None).unwrap();
        assert!(store.read().is_ok() && dir.join("data").exists());
    }

    #[test]
    fn reading_never_writes_and_damage_is_kept_once() {
        let (_tmp, store) = store();
        add(&store, "one");
        add(&store, "two");
        let list = store.data().metadata_file();
        fs::write(&list, "{ half").unwrap();
        let before = fs::read_dir(store.data().root()).unwrap().count();
        for _ in 0..5 {
            assert!(store.read().unwrap().recovered.is_some());
        }
        assert_eq!(fs::read_dir(store.data().root()).unwrap().count(), before);
        for n in 0..6 {
            // The same damage twice, then different ones.
            fs::write(&list, format!("{{ half {}", n / 2)).unwrap();
            store.update(|_| Ok(())).unwrap();
        }
        assert_eq!(names(&store, "profiles.damaged-"), 3);
        for n in 10..16 {
            fs::write(&list, format!("{{ half {n}")).unwrap();
            store.update(|_| Ok(())).unwrap();
        }
        assert_eq!(names(&store, "profiles.damaged-"), 3, "never more than three");
    }

    #[test]
    fn damage_without_a_backup_waits_for_an_answer() {
        let (_tmp, store) = store();
        let list = store.data().metadata_file();
        for bad in ["", "7", "[]", "{ half"] {
            fs::write(&list, bad).unwrap();
            assert!(
                matches!(store.read(), Err(Error::Recover(Recovery { damaged: true, backup: None, .. }))),
                "{bad:?}"
            );
        }
        assert!(store.recover(true, None).is_err());
        store.recover(false, None).unwrap();
        assert!(store.read().unwrap().profiles.is_empty());
        assert_eq!(names(&store, "profiles.damaged-"), 1);
    }

    const OLD: &str = r#"{"schema":1,"profiles":[
        {"id":"00000000-0000-0000-0000-000000000001","app":"claude","label":"Retired","color":"green","icon":"briefcase",
         "route":{"kind":"desktop","adapter":"claude-desktop"},"dir":"abcdefghij","created_at":5,"archived_at":123,"last_opened":9,"sign_in":"confirmed"},
        {"id":"00000000-0000-0000-0000-000000000002","app":"claude","label":"Mixed","color":"blue","icon":"person",
         "route":{"kind":"desktop","adapter":"claude-desktop"},"dir":"bcdefghijk","created_at":6,"sign_in":"wrong-window"},
        {"id":"00000000-0000-0000-0000-000000000003","app":"claude","label":"Back","color":"blue","icon":"person",
         "route":{"kind":"desktop","adapter":"claude-desktop"},"dir":"cdefghijkm","created_at":6,"archived_at":124,"last_opened":10}]}"#;

    fn uuid(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(n)
    }

    #[test]
    fn archived_ones_stay_away_and_reports_stay_known() {
        let (_tmp, store) = store();
        fs::write(store.data().metadata_file(), OLD).unwrap();
        for _ in 0..2 {
            let m = store.read().unwrap();
            assert_eq!(m.profiles.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["Mixed"]);
            assert_eq!(m.profiles[0].sign_in, SignIn::WrongWindow);
            let away = m.aside(uuid(1)).unwrap();
            assert_eq!((away.why, away.since, away.profile.sign_in), (Why::Archived, 123, SignIn::Confirmed));
            assert_eq!(m.set_aside.len(), 2);
            store.update(|_| Ok(())).unwrap();
        }
    }

    /// The list as version 0.3.0 saved it: everything active, renamed and opened since.
    #[test]
    fn an_upgrade_to_0_3_0_is_put_right_without_losing_newer_changes() {
        let (_tmp, store) = store();
        fs::write(store.data().root().join(BEFORE_0_3), OLD).unwrap();
        let from_0_3_0 = r#"{"schema":2,"profiles":[
            {"id":"00000000-0000-0000-0000-000000000001","app":"claude-desktop","label":"New name","color":"red","icon":"star","dir":"abcdefghij","created_at":5,"last_opened":9,"shortcut":null},
            {"id":"00000000-0000-0000-0000-000000000002","app":"claude-desktop","label":"Mixed","color":"blue","icon":"person","dir":"bcdefghijk","created_at":6,"last_opened":50,"shortcut":null},
            {"id":"00000000-0000-0000-0000-000000000003","app":"claude-desktop","label":"Back","color":"blue","icon":"person","dir":"cdefghijkm","created_at":6,"last_opened":60,"shortcut":null},
            {"id":"00000000-0000-0000-0000-000000000004","app":"claude-desktop","label":"Claude 2","color":"teal","icon":"letter","dir":"defghijkmn","created_at":70,"last_opened":70,"shortcut":null}],
            "settings":{"theme":"dark","text_scale":1.1,"reduce_motion":false}}"#;
        fs::write(store.data().metadata_file(), from_0_3_0).unwrap();
        let check = || {
            let m = store.read().unwrap();
            let labels: Vec<_> = m.profiles.iter().map(|p| p.label.as_str()).collect();
            assert_eq!(labels, ["Mixed", "Back", "Claude 2"], "opened since, so in use");
            assert_eq!(m.profiles[0].sign_in, SignIn::WrongWindow);
            let away = m.aside(uuid(1)).unwrap();
            assert_eq!((away.profile.label.as_str(), away.seen), ("New name", false));
            assert_eq!(m.settings.text_scale, 1.1);
        };
        check();
        store.update(|_| Ok(())).unwrap();
        check();
        let kept = store.data().root().join(BEFORE_0_3_1);
        assert_eq!(fs::read_to_string(kept).unwrap(), from_0_3_0);
        // Restored by the person, it stays: the old list is only used once.
        store
            .update(|m| {
                let back = m.set_aside.remove(0).profile;
                m.profiles.push(back);
                Ok(())
            })
            .unwrap();
        assert_eq!(store.read().unwrap().profiles.len(), 4);
    }

    #[test]
    fn entries_that_contradict_each_other_are_put_aside() {
        let (_tmp, store) = store();
        ["one", "two", "three", "four"].iter().for_each(|n| add(&store, n));
        let mut m = store.read().unwrap();
        m.profiles[0].sign_in = SignIn::Confirmed;
        m.profiles[1].dir = m.profiles[0].dir.to_uppercase().to_lowercase();
        m.profiles[2].id = m.profiles[0].id;
        m.profiles[3].dir = "../../other".into();
        fs::write(store.data().metadata_file(), serde_json::to_vec(&m).unwrap()).unwrap();
        let read = store.read().unwrap();
        assert_eq!(read, store.read().unwrap(), "the same answer every time");
        assert_eq!(read.profiles.len(), 1);
        assert_eq!(read.profiles[0].sign_in, SignIn::Pending, "whose login it is has to be looked at");
        let why: Vec<_> = read.set_aside.iter().map(|a| a.why).collect();
        assert_eq!(why, [Why::SameFolder, Why::SameId, Why::BadFolder]);
        assert!(read.folder_shared(&read.profiles[0].dir, read.profiles[0].id));
        assert_eq!(read.contradiction(), None);

        // And such a list is never written.
        let dir = read.profiles[0].dir.clone();
        let copy = |m: &mut Metadata| {
            let twin = Profile { id: uuid::Uuid::new_v4(), dir: dir.clone(), ..m.profiles[0].clone() };
            m.profiles.push(twin);
            Ok(())
        };
        assert!(matches!(store.update(copy), Err(Error::Corrupt(_))));
        assert_eq!(store.read().unwrap(), read);
    }

    #[test]
    fn equal_names_get_a_number() {
        let (_tmp, store) = store();
        ["Work", "work", "Cafe\u{301}", "Café", "a\u{202e}b", "Work (2)"].iter().for_each(|n| add(&store, n));
        let labels: Vec<_> = store.read().unwrap().profiles.into_iter().map(|p| p.label).collect();
        assert_eq!(labels, ["Work", "work (2)", "Café", "Café (2)", "Copy", "Work (2) (2)"]);
    }

    #[test]
    fn a_folder_of_an_earlier_website_profile_is_never_reused() {
        let (_tmp, store) = store();
        add(&store, "one");
        let refused = store.update(|m| {
            m.retired.push(serde_json::json!({ "dir": m.profiles[0].dir }));
            Ok(())
        });
        assert!(refused.is_err());
    }

    #[test]
    fn a_put_away_copy_never_shares_a_number_with_an_active_one() {
        let (_tmp, store) = store();
        add(&store, "one");
        let mut m = store.read().unwrap();
        let twin = Profile { dir: crate::paths::new_token(), ..m.profiles[0].clone() };
        m.set_aside.push(SetAside { profile: twin, since: 1, why: Why::Archived, seen: true, contested: false });
        fs::write(store.data().metadata_file(), serde_json::to_vec(&m).unwrap()).unwrap();
        let read = store.read().unwrap();
        assert_ne!(read.set_aside[0].profile.id, read.profiles[0].id);
        assert_eq!(read.set_aside[0].why, Why::SameId);
    }
}
