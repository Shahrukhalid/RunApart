//! What RunApart remembers: account names and folders. Never logins, emails or keys.

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::paths::valid_token;
use crate::text::{clean_label, same_label};

macro_rules! choices {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $variant:ident => $label:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { $($(#[$vm])* $variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub fn label(self) -> &'static str { match self { $(Self::$variant => $label),+ } }
        }
    };
}

choices!(ProfileColor {
    Blue => "Blue", Green => "Green", Amber => "Amber", Red => "Red",
    Violet => "Violet", Teal => "Teal", Pink => "Pink", Slate => "Slate",
});

choices!(ProfileIcon {
    /// The first letter of the account's own name.
    Letter => "First letter",
    Person => "Person", Briefcase => "Briefcase", Handshake => "Handshake", House => "House",
    Star => "Star", Flask => "Flask", Student => "Student", Storefront => "Storefront",
    Code => "Code", Camera => "Camera", Globe => "Globe", Heart => "Heart",
});

/// The letter shown on an account that uses its initial.
pub fn initial(label: &str) -> String {
    let number: String = label.chars().rev().take_while(char::is_ascii_digit).collect();
    if (1..=2).contains(&number.len()) {
        return number.chars().rev().collect();
    }
    label.chars().find(|c| c.is_alphanumeric()).map_or_else(|| "?".into(), |c| c.to_uppercase().collect())
}

/// What the person said about the account in a copy's window. RunApart never reads the account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignIn {
    #[default]
    #[serde(alias = "not-confirmed")]
    Pending,
    Confirmed,
    /// A sign-in ended up in another window, or this window shows an account it should not.
    WrongWindow,
}

/// Whether a copy was seen writing to its own folders during a start, and with what.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub kept: bool,
    pub app_version: String,
    /// `Adapter::revision` at that time.
    pub revision: u32,
    pub os: String,
    pub at: i64,
}

/// What is known about a copy's own folder. It says nothing about which account is signed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Separation {
    Verified,
    /// Never seen.
    Unverified,
    /// Seen, but with another version of the app, the system or RunApart's way of starting it.
    NeedsReview,
    Failed,
}

/// One account: a name for the person, and a folder for the app's copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: Uuid,
    /// The supported app it belongs to, by its id in `adapter.rs`.
    pub app: String,
    pub label: String,
    pub color: ProfileColor,
    pub icon: ProfileIcon,
    /// Random folder name. Never derived from the label.
    pub dir: String,
    pub created_at: i64,
    #[serde(default)]
    pub last_opened: Option<i64>,
    /// Where a shortcut was put, so it can be removed together with the account.
    #[serde(default)]
    pub shortcut: Option<PathBuf>,
    #[serde(default)]
    pub sign_in: SignIn,
    #[serde(default)]
    pub check: Option<Check>,
}

impl Profile {
    /// `version` is the installed one, if the app is there.
    pub fn separation(&self, revision: u32, version: Option<&str>) -> Separation {
        match &self.check {
            None => Separation::Unverified,
            Some(check) if !check.kept => Separation::Failed,
            Some(check)
                if check.revision == revision
                    && version.is_none_or(|v| v == check.app_version)
                    && check.os == crate::platform::os_version() =>
            {
                Separation::Verified
            }
            Some(_) => Separation::NeedsReview,
        }
    }

    /// Whether it may start together with others. One that was never seen in its own folder, or
    /// whose account nobody has confirmed, is opened by itself first.
    pub fn may_open_with_others(&self) -> bool {
        self.sign_in == SignIn::Confirmed && self.check.as_ref().is_some_and(|c| c.kept)
    }
}

/// Why an entry is not in the list of copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// The person put it away.
    Archived,
    /// Another entry names the same folder, so both would open the same account.
    SameFolder,
    /// Another entry had the same number.
    SameId,
    /// The folder name is not one that RunApart makes.
    BadFolder,
}

/// A copy that is kept with its data, but never opens until it is restored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetAside {
    pub profile: Profile,
    pub since: i64,
    pub why: Why,
    /// False until the person was told, when RunApart did it by itself.
    #[serde(default)]
    pub seen: bool,
}

/// Facts read from an installed app without running it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppIdentity {
    pub version: String,
    /// Bundle identifier on macOS, file name on Windows and Linux.
    pub identifier: String,
    /// Verified signer: team identifier on macOS, organisation on the certificate on Windows.
    pub signer: Option<String>,
    pub path: PathBuf,
    /// The program that runs. Its processes are recognised by this.
    pub executable: PathBuf,
    /// What to start. Differs from `executable` for apps from the Microsoft Store.
    pub starter: PathBuf,
    pub packaging: Packaging,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packaging {
    MacBundle,
    WindowsExe,
    WindowsPackage,
    LinuxExe,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeChoice {
    System,
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub text_scale: f32,
    pub reduce_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: ThemeChoice::Light, text_scale: 1.0, reduce_motion: false }
    }
}

pub const SCHEMA: u32 = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub schema: u32,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub set_aside: Vec<SetAside>,
    #[serde(default)]
    pub settings: Settings,
    /// Website and terminal profiles from version 0.2. Kept as they were, together with their
    /// folders, but no longer used.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retired: Vec<Value>,
    /// When the backup was written that this list came from. Shown until the person dismisses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovered: Option<i64>,
}

impl Default for Metadata {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            profiles: Vec::new(),
            set_aside: Vec::new(),
            settings: Settings::default(),
            retired: Vec::new(),
            recovered: None,
        }
    }
}

impl Metadata {
    pub fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn aside(&self, id: Uuid) -> Option<&SetAside> {
        self.set_aside.iter().find(|a| a.profile.id == id)
    }

    /// In the list or put away.
    pub fn any(&self, id: Uuid) -> Option<&Profile> {
        self.profile(id).or_else(|| self.aside(id).map(|a| &a.profile))
    }

    /// Whether an entry other than this one names the folder.
    pub fn folder_shared(&self, dir: &str, except: Uuid) -> bool {
        self.profiles
            .iter()
            .chain(self.set_aside.iter().map(|a| &a.profile))
            .any(|p| p.id != except && same_token(&p.dir, dir))
            || self.retired_folders().any(|d| same_token(d, dir))
    }

    fn retired_folders(&self) -> impl Iterator<Item = &str> {
        self.retired.iter().filter_map(|r| r["dir"].as_str())
    }

    /// Reads a list saved by version 0.1 or 0.2. Desktop profiles go on as copies, archived ones
    /// stay put away.
    pub fn from_first_version(mut old: Value) -> Self {
        let mut new =
            Self { settings: serde_json::from_value(old["settings"].take()).unwrap_or_default(), ..Self::default() };
        let Value::Array(profiles) = old["profiles"].take() else { return new };
        for mut profile in profiles {
            let desktop = profile["route"]["kind"] == "desktop";
            let whole = profile.clone();
            let archived = profile["archived_at"].as_i64();
            profile["app"] = profile["route"]["adapter"].take();
            match serde_json::from_value(profile) {
                Ok(profile) if desktop => match archived {
                    Some(since) => {
                        new.set_aside.push(SetAside { profile, since, why: Why::Archived, seen: true });
                    }
                    None => new.profiles.push(profile),
                },
                _ => new.retired.push(whole),
            }
        }
        new
    }

    /// Version 0.3.0 made archived profiles active again and forgot reports about a sign-in. Both
    /// are taken from the list it kept, per copy. Everything changed since then stays as it is, and
    /// an archived one that was opened since stays active.
    pub fn restore_from_before(&mut self, before: &Value) {
        let old = before["profiles"].as_array().map(Vec::as_slice).unwrap_or_default();
        let find = |id: Uuid| old.iter().find(|o| o["id"].as_str().and_then(|i| i.parse().ok()) == Some(id));
        for mut profile in std::mem::take(&mut self.profiles) {
            let before = find(profile.id);
            if let Some(before) = before {
                profile.sign_in = serde_json::from_value(before["sign_in"].clone()).unwrap_or_default();
            }
            match before.and_then(|b| b["archived_at"].as_i64().map(|since| (since, b["last_opened"].as_i64()))) {
                Some((since, opened)) if opened == profile.last_opened => {
                    self.set_aside.push(SetAside { profile, since, why: Why::Archived, seen: false });
                }
                _ => self.profiles.push(profile),
            }
        }
    }

    /// Puts entries aside that contradict another one, so a name always stands for one folder.
    /// Their data is left alone. Gives the same answer for the same list every time.
    pub fn sort_out(&mut self) {
        let since = 0;
        let mut ids = HashSet::new();
        let mut folders: HashSet<String> = self.retired_folders().map(str::to_lowercase).collect();
        let mut unsure: HashSet<String> = HashSet::new();
        let mut kept: Vec<Profile> = Vec::new();
        for mut profile in std::mem::take(&mut self.profiles) {
            let why = if !valid_token(&profile.dir) {
                Some(Why::BadFolder)
            } else if !folders.insert(profile.dir.to_lowercase()) {
                unsure.insert(profile.dir.to_lowercase());
                Some(Why::SameFolder)
            } else if ids.contains(&profile.id) {
                Some(Why::SameId)
            } else {
                None
            };
            unique(&mut profile, &mut ids);
            match why {
                Some(why) => self.set_aside.push(SetAside { profile, since, why, seen: false }),
                None => kept.push(profile),
            }
        }
        for profile in &mut kept {
            // Nobody can tell from the list whose login is in a folder that two entries claimed.
            if unsure.contains(&profile.dir.to_lowercase()) {
                (profile.sign_in, profile.check) = (SignIn::Pending, None);
            }
        }
        self.profiles = kept;
        for n in 0..self.profiles.len() {
            let (before, rest) = self.profiles.split_at_mut(n);
            let taken = |label: &str| before.iter().any(|p| p.app == rest[0].app && same_label(&p.label, label));
            rest[0].label = free_label(&rest[0].label, taken);
        }
        let mut used: HashSet<Uuid> = self.profiles.iter().map(|p| p.id).collect();
        for n in 0..self.set_aside.len() {
            if used.contains(&self.set_aside[n].profile.id) {
                self.set_aside[n].why = Why::SameId;
            }
            unique(&mut self.set_aside[n].profile, &mut used);
            let (id, dir) = (self.set_aside[n].profile.id, self.set_aside[n].profile.dir.clone());
            if self.set_aside[n].why == Why::Archived && self.folder_shared(&dir, id) {
                (self.set_aside[n].why, self.set_aside[n].seen) = (Why::SameFolder, false);
            }
        }
    }

    /// Checked before every save. A list that would mix up two copies is never written.
    pub fn contradiction(&self) -> Option<&'static str> {
        let (mut ids, mut folders) = (HashSet::new(), HashSet::new());
        for p in &self.profiles {
            if !valid_token(&p.dir) {
                return Some("a copy has an unusable folder name");
            }
            if !ids.insert(p.id) || !folders.insert(p.dir.to_lowercase()) {
                return Some("two copies would share one folder or number");
            }
        }
        if self.set_aside.iter().any(|a| !ids.insert(a.profile.id)) {
            return Some("two copies would share one number");
        }
        if self.retired_folders().any(|d| folders.contains(&d.to_lowercase())) {
            return Some("a copy would use the folder of an earlier profile");
        }
        None
    }
}

/// Windows and macOS do not tell `ABC` from `abc` in folder names.
fn same_token(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Another number for an entry whose own is taken. Made from its folder name, so it stays the same
/// each time the list is read.
fn unique(profile: &mut Profile, ids: &mut HashSet<Uuid>) {
    let mut salt = 0xcbf2_9ce4_8422_2325_u64;
    while !ids.insert(profile.id) {
        for byte in profile.dir.bytes() {
            salt = (salt ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        profile.id = Uuid::from_u128(profile.id.as_u128() ^ u128::from(salt | 1));
    }
}

/// The name itself when it can be used, otherwise with a number behind it.
pub fn free_label(label: &str, taken: impl Fn(&str) -> bool) -> String {
    let label = clean_label(label).unwrap_or_else(|_| "Copy".into());
    if !taken(&label) {
        return label;
    }
    let short: String = label.chars().take(crate::text::MAX_LABEL_CHARS - 6).collect();
    (2..).map(|n| format!("{} ({n})", short.trim_end())).find(|l| !taken(l)).unwrap_or(label)
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
