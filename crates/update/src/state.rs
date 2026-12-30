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

/// Something unreadable counts as nothing: neither file holds anything that cannot be found again.
pub fn read<T: serde::de::DeserializeOwned>(file: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

/// Whole or not at all, also when the power goes.
pub fn write<T: Serialize>(file: &Path, what: &T) -> std::io::Result<()> {
    let new = file.with_extension("new");
    let mut out = fs::File::create(&new)?;
    out.write_all(&serde_json::to_vec_pretty(what)?)?;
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
        // A file from another version may know more or less.
        fs::write(&file, "{\"checked\":7,\"other\":1,\"wishes\":{\"install\":true}}").unwrap();
        let m = read::<Memory>(&file).unwrap();
        assert!(m.checked == Some(7) && m.wishes.check && m.wishes.install);
    }
}
