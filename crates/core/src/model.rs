//! What RunApart remembers: names, routes and results. Never credentials or identities.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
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
    /// The first letter of the profile's own name.
    Letter => "First letter",
    Person => "Person", Briefcase => "Briefcase", Handshake => "Handshake", House => "House",
    Star => "Star", Flask => "Flask", Student => "Student", Storefront => "Storefront",
    Code => "Code", Camera => "Camera", Globe => "Globe", Heart => "Heart",
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RouteKind {
    Desktop,
    Web,
    Terminal,
}

impl RouteKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Desktop => "Desktop",
            Self::Web => "Web",
            Self::Terminal => "Terminal",
        }
    }
}

/// The letter shown on a profile that uses its initial.
pub fn initial(label: &str) -> String {
    label.chars().find(|c| c.is_alphanumeric()).map_or_else(|| "?".into(), |c| c.to_uppercase().collect())
}

/// How a profile opens. The adapter always names a reviewed, built-in recipe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Route {
    Desktop { adapter: String },
    Web { adapter: String, url: String },
    Terminal { adapter: String },
}

impl Route {
    pub fn kind(&self) -> RouteKind {
        match self {
            Self::Desktop { .. } => RouteKind::Desktop,
            Self::Web { .. } => RouteKind::Web,
            Self::Terminal { .. } => RouteKind::Terminal,
        }
    }
    pub fn adapter(&self) -> &str {
        match self {
            Self::Desktop { adapter } | Self::Web { adapter, .. } | Self::Terminal { adapter } => adapter,
        }
    }
}

/// What the person told us after signing in. RunApart never reads the account itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignIn {
    #[default]
    NotConfirmed,
    Confirmed,
    WrongWindow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: Uuid,
    /// Groups rows by product, for example the desktop and web versions of one service.
    pub app: String,
    pub label: String,
    pub color: ProfileColor,
    pub icon: ProfileIcon,
    pub route: Route,
    /// Random folder name. Never derived from the label.
    pub dir: String,
    pub created_at: i64,
    #[serde(default)]
    pub archived_at: Option<i64>,
    #[serde(default)]
    pub last_opened: Option<i64>,
    #[serde(default)]
    pub sign_in: SignIn,
    #[serde(default)]
    pub favorite: bool,
    /// Where a shortcut was put, so it can be removed together with the profile.
    #[serde(default)]
    pub shortcut: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppEntry {
    pub key: String,
    pub name: String,
}

/// Facts read from an installed app without running it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppIdentity {
    pub name: String,
    pub version: String,
    /// Bundle identifier on macOS, file name on Windows and Linux.
    pub identifier: String,
    /// Verified signer: team identifier on macOS, certificate subject on Windows.
    pub signer: Option<String>,
    pub path: PathBuf,
    pub executable: PathBuf,
    pub packaging: Packaging,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Packaging {
    MacBundle,
    WindowsExe,
    WindowsStore,
    LinuxExe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Pass,
    Fail,
    Blocked,
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "Pass",
            Self::Fail => "Fail",
            Self::Blocked => "Blocked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Method {
    /// Synthetic cookies and storage on a loopback page, in two browser profiles.
    BrowserFixture,
    /// Two temporary copies started with empty folders; no sign-in.
    LaunchCheck,
    /// The person reported where a sign-in ended up.
    SignInReport,
}

impl Method {
    pub fn label(self) -> &'static str {
        match self {
            Self::BrowserFixture => "Browser storage check",
            Self::LaunchCheck => "Launch and storage check",
            Self::SignInReport => "Sign-in report",
        }
    }
}

/// One result for one exact combination. A different build needs a new one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub adapter: String,
    pub revision: u32,
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub method: Method,
    pub outcome: Outcome,
    pub detail: String,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceItem {
    pub profile: Uuid,
    #[serde(default)]
    pub folder: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    pub items: Vec<WorkspaceItem>,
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
    pub preferred_browser: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: ThemeChoice::Light, text_scale: 1.0, reduce_motion: false, preferred_browser: None }
    }
}

pub const SCHEMA: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub schema: u32,
    #[serde(default)]
    pub apps: Vec<AppEntry>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    /// Where each adapter's app was found, so an update or a move is noticed.
    #[serde(default)]
    pub installs: BTreeMap<String, AppIdentity>,
    #[serde(default)]
    pub evidence: Vec<Evidence>,
    #[serde(default)]
    pub settings: Settings,
}

impl Default for Metadata {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            apps: Vec::new(),
            profiles: Vec::new(),
            workspaces: Vec::new(),
            installs: BTreeMap::new(),
            evidence: Vec::new(),
            settings: Settings::default(),
        }
    }
}

impl Metadata {
    pub fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }
    pub fn app_name<'a>(&'a self, key: &'a str) -> &'a str {
        self.apps.iter().find(|a| a.key == key).map_or(key, |a| a.name.as_str())
    }
    /// Latest result that still applies to this exact build. Newest first.
    pub fn evidence_for(&self, adapter: &str, revision: u32, version: &str) -> Option<&Evidence> {
        let (os, arch) = crate::platform::os_and_arch();
        self.evidence
            .iter()
            .filter(|e| {
                e.adapter == adapter
                    && e.revision == revision
                    && e.app_version == version
                    && e.os == os
                    && e.arch == arch
            })
            // A reported mix-up outranks any automatic pass for the same build.
            .max_by_key(|e| (e.method == Method::SignInReport && e.outcome != Outcome::Pass, e.at))
    }
}

pub fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// A calendar date in the person's own time zone, such as "29 Dec 2026".
pub fn date_text(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds)
        .map(|t| t.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%-d %b %Y").to_string())
        .unwrap_or_else(|_| "unknown date".into())
}
