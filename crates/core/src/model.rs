//! What RunApart remembers: account names and folders. Never logins, emails or keys.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::adapter::{ADAPTERS, Adapter, OLD_SITES};
use crate::added::Added;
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
    /// Confirmed once, but something changed since. The person has to look at its window again.
    LookAgain,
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
    /// `Build::mark` at that time. Lists from before 0.4 have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    pub at: i64,
}

/// Which build of an app is installed: its version, and what else tells it from another one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub version: String,
    /// What it is, who made it, how it was installed and where.
    pub mark: String,
}

impl AppIdentity {
    pub fn build(&self) -> Build {
        let signer = self.signer.as_deref().unwrap_or("no signer");
        let mark = format!("{} | {signer} | {:?} | {}", self.identifier, self.packaging, self.path.display());
        Build { version: self.version.clone(), mark }
    }
}

/// What is known about a copy's own folder. It says nothing about which account is signed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Separation {
    Verified,
    /// Never seen.
    Unverified,
    /// Seen, but since then the app, how it is installed, the system or RunApart's way of starting it
    /// changed.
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
    /// `build` is the installed one, if the app is there.
    pub fn separation(&self, revision: u32, build: Option<&Build>) -> Separation {
        match &self.check {
            None => Separation::Unverified,
            Some(check) if !check.kept => Separation::Failed,
            Some(check)
                if check.revision == revision
                    && build.is_none_or(|b| {
                        // Without a mark nobody knows which build it was, so it is looked at once more.
                        b.version == check.app_version && check.mark.as_ref() == Some(&b.mark)
                    })
                    && check.os == crate::platform::os_version() =>
            {
                Separation::Verified
            }
            Some(_) => Separation::NeedsReview,
        }
    }

    /// Whether it was once seen in its own folder and the person confirmed the account. Without
    /// both it is always opened by itself. `Metadata::not_together` has all conditions.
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
    /// Not a copy, but files that two entries claimed and none owns any more. Restored, they become
    /// a copy whose account has to be looked at.
    LeftBehind,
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
    /// Its folder was claimed by another entry too. Stays true for good, also when the other one is
    /// gone: whose files they are cannot be found out later either.
    #[serde(default)]
    pub contested: bool,
}

/// A copy on its way out. Written before anything is touched, and gone when all is done, so a
/// removal that was cut short is always known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removal {
    pub profile: Profile,
    /// How it was put away, if it was.
    #[serde(default)]
    pub aside: Option<SetAside>,
    pub permanently: bool,
    /// Deleting for good has begun, so what is left is no longer whole.
    #[serde(default)]
    pub begun: bool,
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
    /// Follows the system.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub text_scale: f32,
    pub reduce_motion: bool,
    /// Solid colours instead of glass, for the best contrast.
    pub solid: bool,
    /// Ask which copy a link from the browser is for, such as the one at the end of a sign-in.
    pub ask_links: bool,
    /// Get the official icons of services from their makers.
    pub logos: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            text_scale: 1.0,
            reduce_motion: false,
            solid: false,
            ask_links: true,
            logos: true,
        }
    }
}

impl Settings {
    /// Takes over what is different in `after`, and leaves everything else as it is here.
    pub fn take_changes(&mut self, before: &Self, after: &Self) {
        // Named one by one, so a new setting cannot be forgotten here.
        let Self { theme, text_scale, reduce_motion, solid, ask_links, logos } = after;
        fn take<T: PartialEq + Clone>(here: &mut T, before: &T, after: &T) {
            if before != after {
                here.clone_from(after);
            }
        }
        take(&mut self.theme, &before.theme, theme);
        take(&mut self.text_scale, &before.text_scale, text_scale);
        take(&mut self.reduce_motion, &before.reduce_motion, reduce_motion);
        take(&mut self.solid, &before.solid, solid);
        take(&mut self.ask_links, &before.ask_links, ask_links);
        take(&mut self.logos, &before.logos, logos);
    }
}

pub const SCHEMA: u32 = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub schema: u32,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub set_aside: Vec<SetAside>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removing: Vec<Removal>,
    #[serde(default)]
    pub settings: Settings,
    /// Apps and websites beside the supported ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<Added>,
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
            removing: Vec::new(),
            settings: Settings::default(),
            added: Vec::new(),
            retired: Vec::new(),
            recovered: None,
        }
    }
}

impl Metadata {
    /// What RunApart supports and what the person added, and websites from before that still have
    /// copies.
    pub fn apps(&self) -> Vec<&'static Adapter> {
        let used = |a: &&Adapter| {
            a.web.is_none() && (a.is_added() || a.is_for_this_system()) || self.profiles.iter().any(|p| p.app == a.id)
        };
        ADAPTERS.iter().chain(OLD_SITES).chain(self.added.iter().map(Added::adapter)).filter(used).collect()
    }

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
        self.entries().any(|p| p.id != except && same_token(&p.dir, dir))
            || self.retired_folders().any(|d| same_token(d, dir))
    }

    fn entries(&self) -> impl Iterator<Item = &Profile> {
        let aside = self.set_aside.iter().map(|a| &a.profile);
        self.profiles.iter().chain(aside).chain(self.removing.iter().map(|r| &r.profile))
    }

    /// Whether the folder belongs to this entry alone and always has. Only then may it go with it.
    pub fn owns_folder(&self, id: Uuid) -> bool {
        let contested = self.aside(id).is_some_and(|a| a.contested || a.why == Why::BadFolder);
        self.any(id).is_some_and(|p| valid_token(&p.dir) && !contested && !self.folder_shared(&p.dir, id))
    }

    pub fn goes_with(&self, id: Uuid) -> crate::engine::Goes {
        if self.owns_folder(id) { crate::engine::Goes::Folder } else { crate::engine::Goes::LineOnly }
    }

    /// For a list that is not the newest. "This is the right account" may have been taken back since,
    /// so it has to be said again. "Wrong account" stays.
    pub fn doubt_accounts(&mut self) {
        let away = self.set_aside.iter_mut().map(|a| &mut a.profile);
        for p in self.profiles.iter_mut().chain(away).filter(|p| p.sign_in == SignIn::Confirmed) {
            p.sign_in = SignIn::LookAgain;
        }
    }

    /// Why a copy may not start together with others, or nothing if it may. This is the one place that
    /// decides it, for the window, the menu bar and the engine. After any change each copy is opened
    /// by itself once, and the person looks at its account.
    pub fn not_together(&self, id: Uuid, revision: u32, build: &Build) -> Option<&'static str> {
        let Some(p) = self.profile(id) else { return Some("It is no longer in the list.") };
        if self.folder_shared(&p.dir, id) {
            return Some("Another entry names its folder. Restore or remove that one first.");
        }
        match (p.sign_in, p.separation(revision, Some(build))) {
            (SignIn::WrongWindow, _) => Some("It showed the wrong account."),
            (SignIn::Pending, _) => Some("Its account is not confirmed."),
            (SignIn::LookAgain, _) => Some("Its account has to be looked at again."),
            (_, Separation::Failed) => Some("It was not seen using its own folder last time."),
            (_, Separation::Unverified) => Some("It was never seen using its own folder."),
            (_, Separation::NeedsReview) => Some("The app or the system changed. Open it by itself once."),
            (SignIn::Confirmed, Separation::Verified) => None,
        }
    }

    /// Files that several entries claimed and that nobody claims any more are kept in sight.
    pub fn keep_left_behind(&mut self, from: &Profile, since: i64) {
        if valid_token(&from.dir) && !self.folder_shared(&from.dir, Uuid::nil()) {
            let profile =
                Profile { id: Uuid::new_v4(), shortcut: None, sign_in: SignIn::Pending, check: None, ..from.clone() };
            let entry = SetAside { profile, since, why: Why::LeftBehind, seen: true, contested: false };
            self.set_aside.push(entry);
        }
    }

    fn retired_folders(&self) -> impl Iterator<Item = &str> {
        self.retired.iter().filter_map(|r| r["dir"].as_str())
    }

    /// Reads a list saved by version 0.1 or 0.2. Desktop profiles go on as copies, archived ones
    /// stay put away.
    pub fn from_first_version(old: &Map<String, Value>) -> Self {
        let settings = old.get("settings").cloned().and_then(|s| serde_json::from_value(s).ok());
        let mut new = Self { settings: settings.unwrap_or_default(), ..Self::default() };
        for row in old.get("profiles").and_then(Value::as_array).into_iter().flatten() {
            match desktop_row(row) {
                Some((profile, None)) => new.profiles.push(profile),
                Some((profile, Some(since))) => {
                    new.set_aside.push(SetAside { profile, since, why: Why::Archived, seen: true, contested: false })
                }
                // Websites, terminal tools and whatever cannot be read stay as they are.
                None => new.retired.push(row.clone()),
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
                    self.set_aside.push(SetAside { profile, since, why: Why::Archived, seen: false, contested: false });
                }
                _ => self.profiles.push(profile),
            }
        }
    }

    /// Puts entries aside that contradict another one, so a name always stands for one folder.
    /// Their data is left alone. Gives the same answer for the same list every time, and changes
    /// nothing in a list it has already been through.
    pub fn sort_out(&mut self) {
        // Everybody who names a folder, before anybody is judged.
        let mut claims: HashMap<String, usize> = HashMap::new();
        for dir in self.entries().map(|p| p.dir.as_str()).chain(self.retired_folders()) {
            *claims.entry(dir.to_lowercase()).or_default() += 1;
        }
        let shared = |dir: &str| claims.get(&dir.to_lowercase()).is_some_and(|n| *n > 1);

        // A conflict is news as long as one of those put away does not know of it. Then nobody can
        // tell whose login is in the folder, and the one that keeps it has to be looked at again.
        let mut news: HashSet<String> = HashSet::new();
        for entry in &mut self.set_aside {
            if shared(&entry.profile.dir) && !entry.contested {
                news.insert(entry.profile.dir.to_lowercase());
                (entry.contested, entry.seen) = (true, false);
                (entry.profile.sign_in, entry.profile.check) = (SignIn::Pending, None);
                if matches!(entry.why, Why::Archived | Why::LeftBehind) {
                    entry.why = Why::SameFolder;
                }
            }
        }

        let mut ids: HashSet<Uuid> = self.removing.iter().map(|r| r.profile.id).collect();
        let mut taken: HashSet<String> = self
            .retired_folders()
            .chain(self.removing.iter().map(|r| r.profile.dir.as_str()))
            .map(str::to_lowercase)
            .collect();
        let mut kept: Vec<Profile> = Vec::new();
        for mut profile in std::mem::take(&mut self.profiles) {
            let folder = profile.dir.to_lowercase();
            let contested = shared(&profile.dir);
            let why = if !valid_token(&profile.dir) {
                Some(Why::BadFolder)
            } else if !taken.insert(folder.clone()) {
                Some(Why::SameFolder)
            } else if ids.contains(&profile.id) {
                Some(Why::SameId)
            } else {
                None
            };
            unique(&mut profile, &mut ids);
            let Some(why) = why else {
                kept.push(profile);
                continue;
            };
            if contested {
                news.insert(folder);
                (profile.sign_in, profile.check) = (SignIn::Pending, None);
            }
            self.set_aside.push(SetAside { profile, since: 0, why, seen: false, contested });
        }
        for profile in &mut kept {
            if news.contains(&profile.dir.to_lowercase()) {
                (profile.sign_in, profile.check) = (SignIn::Pending, None);
            }
        }
        self.profiles = kept;
        for n in 0..self.profiles.len() {
            let (before, rest) = self.profiles.split_at_mut(n);
            let taken = |label: &str| before.iter().any(|p| p.app == rest[0].app && same_label(&p.label, label));
            rest[0].label = free_label(&rest[0].label, taken);
        }
        let mut used: HashSet<Uuid> =
            self.profiles.iter().map(|p| p.id).chain(self.removing.iter().map(|r| r.profile.id)).collect();
        for entry in &mut self.set_aside {
            if used.contains(&entry.profile.id) {
                entry.why = if entry.contested { Why::SameFolder } else { Why::SameId };
            }
            unique(&mut entry.profile, &mut used);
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
        let others = self.set_aside.iter().map(|a| &a.profile).chain(self.removing.iter().map(|r| &r.profile));
        if others.into_iter().any(|p| !ids.insert(p.id)) {
            return Some("two copies would share one number");
        }
        if self.retired_folders().any(|d| folders.contains(&d.to_lowercase())) {
            return Some("a copy would use the folder of an earlier profile");
        }
        None
    }
}

/// A desktop profile of the first format, and since when it was archived. Nothing in the row is
/// taken for granted: a list may have been edited or half written.
fn desktop_row(row: &Value) -> Option<(Profile, Option<i64>)> {
    let route = row.get("route")?;
    if route.get("kind")?.as_str()? != "desktop" {
        return None;
    }
    let mut fields = row.as_object()?.clone();
    fields.insert("app".into(), Value::from(route.get("adapter")?.as_str()?));
    let archived = match fields.get("archived_at") {
        None | Some(Value::Null) => None,
        Some(since) => Some(since.as_i64()?),
    };
    Some((serde_json::from_value(Value::Object(fields)).ok()?, archived))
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
