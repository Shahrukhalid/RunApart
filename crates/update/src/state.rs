//! What is remembered between two starts: what the person wants, what was seen, and a change that is
//! under way.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::manifest::Offer;

const DAY: u64 = 24 * 3600;
const HOUR: u64 = 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wishes {
    /// Look for a new version after the start and once a day.
    pub check: bool,
    /// Get it at once, so it is ready when the person is.
    pub download: bool,
    /// Put it in place when RunApart is closed, without asking.
    pub install: bool,
}

impl Wishes {
    /// Nothing by itself. For when it cannot be read what the person wanted: what was switched off
    /// must not come on again by damage.
    pub const NONE: Self = Self { check: false, download: false, install: false };

    /// Takes over what is different in `after`, and leaves everything else as it is here.
    pub fn take_changes(&mut self, before: Self, after: Self) {
        for (here, before, after) in [
            (&mut self.check, before.check, after.check),
            (&mut self.download, before.download, after.download),
            (&mut self.install, before.install, after.install),
        ] {
            if before != after {
                *here = after;
            }
        }
    }
}

impl Default for Wishes {
    fn default() -> Self {
        Self { check: true, download: true, install: false }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub wishes: Wishes,
    /// The last time an answer came that could be trusted.
    pub checked: Option<u64>,
    /// The last time it was tried.
    pub tried: Option<u64>,
    /// The newest version and the latest date that were ever announced.
    pub seen: Option<(Version, u64)>,
    /// The person does not want to hear of a new version before then.
    pub later: Option<u64>,
    /// Nor ever of this one.
    pub skipped: Option<Version>,
    /// Downloaded and waiting.
    pub ready: Option<Offer>,
    /// To be told at the next start, once.
    pub outcome: Option<Outcome>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Updated {
        from: Version,
    },
    /// The new version did not start, so the one before was brought back.
    WentBack {
        from: Version,
    },
}

/// Written before anything is changed, and gone when the new version has shown its window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    pub from: Version,
    pub to: Version,
    pub place: crate::install::Place,
    /// On a Mac: where the app from before is.
    pub before: Option<PathBuf>,
    /// How often the new version was started without showing its window.
    pub starts: u32,
    /// The program from before is back in its place. Only the list of profiles is left to do, and the
    /// two programs must not change places once more.
    #[serde(default)]
    pub back: bool,
}

impl Memory {
    /// Whether it is time to look by itself. A clock that was set back does not stop this forever.
    pub fn is_due(&self, now: u64) -> bool {
        let since = |then: Option<u64>| then.is_none_or(|then| then > now || now - then >= DAY);
        let rested = self.tried.is_none_or(|then| then > now || now - then >= HOUR);
        self.wishes.check && since(self.checked) && rested
    }

    /// Whether the person wants to be told of this by itself. Asking for it always shows it.
    pub fn may_tell(&self, version: &Version, now: u64) -> bool {
        self.skipped.as_ref() != Some(version) && self.later.is_none_or(|then| now >= then || then - now > 30 * DAY)
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What is in a file. That there is none is something else than one that cannot be read.
#[derive(Debug, PartialEq, Eq)]
pub enum Found<T> {
    Nothing,
    Damaged,
    Whole(T),
}

pub fn look<T: serde::de::DeserializeOwned>(file: &Path) -> Found<T> {
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_or(Found::Damaged, Found::Whole),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Found::Nothing,
        Err(_) => Found::Damaged,
    }
}

pub fn read<T: serde::de::DeserializeOwned>(file: &Path) -> Option<T> {
    match look(file) {
        Found::Whole(what) => Some(what),
        _ => None,
    }
}

/// The memory as it is on the disk, or its second copy if the first is damaged. With both damaged
/// nothing happens by itself until the person has said again what they want.
pub fn recall(file: &Path) -> Memory {
    match look(file) {
        Found::Whole(memory) => memory,
        Found::Nothing => Memory::default(),
        Found::Damaged => read(&second(file)).unwrap_or_else(|| Memory { wishes: Wishes::NONE, ..Memory::default() }),
    }
}

pub fn keep(file: &Path, memory: &Memory) -> std::io::Result<()> {
    write(file, memory)?;
    // Only for a damaged first one, so it is no failure of its own.
    let _ = write(&second(file), memory);
    Ok(())
}

fn second(file: &Path) -> PathBuf {
    file.with_extension("json.bak")
}

/// Whole or not at all, also when the power goes.
pub fn write<T: Serialize>(file: &Path, what: &T) -> std::io::Result<()> {
    put(file, &serde_json::to_vec_pretty(what)?)
}

/// The same for bytes as they are.
pub fn put(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let new = file.with_extension("new");
    let mut options = fs::OpenOptions::new();
    options.create(true).truncate(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(&new)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    drop(out);
    fs::rename(&new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_looks_once_a_day_and_after_a_failure_once_an_hour() {
        let mut m = Memory::default();
        assert!(m.is_due(1_000_000));
        (m.checked, m.tried) = (Some(1_000_000), Some(1_000_000));
        assert!(!m.is_due(1_000_000 + DAY - 1));
        assert!(m.is_due(1_000_000 + DAY));
        assert!(m.is_due(5), "the clock was set back");
        m.tried = Some(1_000_000 + DAY);
        assert!(!m.is_due(1_000_000 + DAY + 60), "it just failed");
        assert!(m.is_due(1_000_000 + DAY + HOUR));
        m.wishes.check = false;
        assert!(!m.is_due(9_000_000));
    }

    /// From the audit of 0.8.1.
    #[test]
    fn damage_never_switches_anything_on() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("state.json");
        assert_eq!(recall(&file), Memory::default(), "the first start");
        let off = Memory { wishes: Wishes::NONE, skipped: Some("0.5.0".parse().unwrap()), ..Memory::default() };
        keep(&file, &off).unwrap();
        fs::write(&file, "{\"wishes\":").unwrap();
        assert_eq!(recall(&file), off, "the second copy knows it");
        fs::write(second(&file), "").unwrap();
        let memory = recall(&file);
        assert!(memory.wishes == Wishes::NONE && !memory.is_due(now()));
    }

    #[test]
    fn later_and_never_are_respected() {
        let v: Version = "0.5.0".parse().unwrap();
        let mut m = Memory { later: Some(1000 + DAY), ..Memory::default() };
        assert!(!m.may_tell(&v, 1000) && m.may_tell(&v, 1000 + DAY));
        m = Memory { skipped: Some(v.clone()), ..Memory::default() };
        assert!(!m.may_tell(&v, 1000) && m.may_tell(&"0.5.1".parse().unwrap(), 1000));
    }

    #[test]
    fn what_was_saved_comes_back_and_damage_counts_as_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("state.json");
        assert_eq!(read::<Memory>(&file), None);
        let m = Memory { checked: Some(5), seen: Some(("0.5.0".parse().unwrap(), 9)), ..Memory::default() };
        write(&file, &m).unwrap();
        assert_eq!(read::<Memory>(&file), Some(m));
        fs::write(&file, "{\"checked\":").unwrap();
        assert_eq!(read::<Memory>(&file), None);
        assert_eq!((look::<Memory>(&file), look::<Memory>(&tmp.path().join("no"))), (Found::Damaged, Found::Nothing));
        // A file from another version may know more or less.
        fs::write(&file, "{\"checked\":7,\"other\":1,\"wishes\":{\"install\":true}}").unwrap();
        let m = read::<Memory>(&file).unwrap();
        assert!(m.checked == Some(7) && m.wishes.check && m.wishes.install);
    }
}
