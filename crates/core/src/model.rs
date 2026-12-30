//! What RunApart remembers: account names and folders. Never logins, emails or keys.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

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

pub const SCHEMA: u32 = 2;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub schema: u32,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub settings: Settings,
    /// Website and terminal profiles from version 0.2. Kept as they were, together with their
    /// folders, but no longer used.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retired: Vec<Value>,
}

impl Default for Metadata {
    fn default() -> Self {
        Self { schema: SCHEMA, profiles: Vec::new(), settings: Settings::default(), retired: Vec::new() }
    }
}

impl Metadata {
    pub fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Reads a list saved by version 0.1 or 0.2. Desktop profiles go on as accounts.
    pub fn from_first_version(mut old: Value) -> Self {
        let mut new =
            Self { settings: serde_json::from_value(old["settings"].take()).unwrap_or_default(), ..Self::default() };
        let Value::Array(profiles) = old["profiles"].take() else { return new };
        for mut profile in profiles {
            let desktop = profile["route"]["kind"] == "desktop";
            let whole = profile.clone();
            profile["app"] = profile["route"]["adapter"].take();
            match serde_json::from_value(profile) {
                Ok(profile) if desktop => new.profiles.push(profile),
                _ => new.retired.push(whole),
            }
        }
        new
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
