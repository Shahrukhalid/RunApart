//! The built-in list of reviewed launch recipes. Nothing outside this file can start a program.
//!
//! An adapter states which signed app it is for, how that app is told to use another folder, and
//! what is known to stay shared. It is a claim to test, not proof: `gate` says which check has to
//! pass on this computer, for this exact version, before a profile opens.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::model::{AppIdentity, Packaging, RouteKind};

/// What must be true before the route can be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Two browser profiles on a loopback page must keep their own cookies and storage.
    BrowserCheck,
    /// Two empty copies must run side by side, each writing only to its own folder.
    LaunchCheck,
    /// The maker documents the setting; the person starts the tool in their own terminal.
    Documented,
    /// Known to mix accounts or affect the original app. The text is shown to the person.
    Hold(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Mechanism {
    /// `--user-data-dir`, with the policy that can override it.
    Browser { mac_policy: &'static str, windows_policy: &'static str },
    /// An Electron app that takes a data folder, optionally with matching variables.
    Desktop { extensions_dir: bool, env: &'static [(&'static str, &'static str)] },
    /// A terminal tool whose whole state moves with one variable.
    Terminal { command: &'static str, variable: &'static str },
}

#[derive(Clone, Copy, Debug)]
pub struct MacMatch {
    pub bundle: &'static str,
    pub team: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct WindowsMatch {
    pub exe: &'static str,
    /// Organisation name in the verified signing certificate.
    pub signer: &'static str,
    /// Usual places, relative to a known folder.
    pub places: &'static [(KnownFolder, &'static str)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnownFolder {
    LocalAppData,
    ProgramFiles,
    ProgramFilesX86,
}

/// How one kind of data behaves between two profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    Separate,
    Shared,
    Unknown,
    NotApplicable,
}

impl Boundary {
    pub fn label(self) -> &'static str {
        match self {
            Self::Separate => "Separate",
            Self::Shared => "Shared",
            Self::Unknown => "Unknown",
            Self::NotApplicable => "Not applicable",
        }
    }
}

pub const AREAS: [&str; 8] = [
    "Sign-in",
    "Settings",
    "History",
    "Extensions",
    "Project files",
    "Links opened from a browser",
    "System permissions",
    "Background services",
];

#[derive(Clone, Copy, Debug)]
pub struct Adapter {
    pub id: &'static str,
    /// Raise this when the recipe changes; older results stop counting.
    pub revision: u32,
    /// Catalog product this belongs to; rows are grouped by it.
    pub product: &'static str,
    pub product_name: &'static str,
    pub name: &'static str,
    pub route: RouteKind,
    pub gate: Gate,
    pub mechanism: Mechanism,
    pub mac: Option<MacMatch>,
    pub windows: Option<WindowsMatch>,
    pub linux: &'static [&'static str],
    /// The app's normal data folder: under Application Support, and under %APPDATA%.
    pub normal_data: (&'static str, &'static str),
    /// One entry per area in `AREAS`, with the reason.
    pub boundaries: [(Boundary, &'static str); 8],
    pub source: &'static str,
}

use Boundary::{NotApplicable, Separate, Shared, Unknown};

const FILES: (Boundary, &str) =
    (Shared, "Every profile can open the same files. Use separate folders for separate clients.");
const PERMISSIONS: (Boundary, &str) =
    (Shared, "The system gives camera, microphone and file access to the app, not to one profile.");

const BROWSER_AREAS: [(Boundary, &str); 8] = [
    (Separate, "Cookies and site storage stay in the profile's own folder. The check on this computer tests this."),
    (Separate, "Browser settings live in the profile's own folder."),
    (Separate, "Browsing history is separate. A website shows the same history wherever the same account is used."),
    (Separate, "Extensions are installed per profile."),
    FILES,
    (Shared, "Links in other apps open in your normal browser, not in this profile."),
    PERMISSIONS,
    (NotApplicable, "Websites do not install background services here."),
];

const EDITOR_AREAS: [(Boundary, &str); 8] = [
    (
        Unknown,
        "Sign-ins are stored in the profile's folder, but encrypted with a key the whole app shares. Not tested with real accounts.",
    ),
    (Separate, "Settings are written to the profile's own folder."),
    (Separate, "Recent files and local history are in the profile's own folder."),
    (Separate, "Extensions use the profile's own folder."),
    FILES,
    (Unknown, "A sign-in that returns from the browser may reach another open window. Sign in one profile at a time."),
    PERMISSIONS,
    (Unknown, "Extensions can start helpers that keep files in your home folder."),
];

const ASSISTANT_AREAS: [(Boundary, &str); 8] = [
    (
        Unknown,
        "The sign-in is stored in the profile's folder, protected by a system key that every copy shares. Not tested with real accounts.",
    ),
    (Separate, "App settings are written to the profile's own folder. Log files are shared by all copies."),
    (Shared, "Chats belong to the account and appear wherever that account is signed in."),
    (Unknown, "Desktop extensions and connectors have not been tested."),
    FILES,
    (Unknown, "A sign-in that returns from the browser may reach another open window. Sign in one profile at a time."),
    PERMISSIONS,
    (Unknown, "Coding and agent features may use shared helpers. They have not been tested."),
];

const TERMINAL_AREAS: [(Boundary, &str); 8] = [
    (
        Unknown,
        "The maker documents a separate folder. On some systems the sign-in is kept in the shared system keychain instead.",
    ),
    (Separate, "Settings are read from the profile's own folder."),
    (Separate, "Session history is kept in the profile's own folder."),
    (NotApplicable, "Terminal tools have no separate extension folder here."),
    FILES,
    (Unknown, "The browser sign-in returns to the terminal that started it."),
    PERMISSIONS,
    (Unknown, "Tools in the editor may share the same sign-in."),
];

const UNTESTED_AREAS: [(Boundary, &str); 8] = [
    (Unknown, "Not tested."),
    (Unknown, "Not tested."),
    (Unknown, "Not tested."),
    (Unknown, "Not tested."),
    FILES,
    (Unknown, "Not tested."),
    PERMISSIONS,
    (Unknown, "Not tested."),
];

const SHARED_LOGIN: &str = "Its maker says the sign-in is shared by every copy on this computer. \
Separate windows would still use one account, so RunApart does not open copies of it.";

pub const ADAPTERS: &[Adapter] = &[
    Adapter {
        id: "google-chrome",
        revision: 1,
        product: "google-chrome",
        product_name: "Google Chrome",
        name: "Google Chrome",
        route: RouteKind::Web,
        gate: Gate::BrowserCheck,
        mechanism: Mechanism::Browser {
            mac_policy: "com.google.Chrome",
            windows_policy: r"SOFTWARE\Policies\Google\Chrome",
        },
        mac: Some(MacMatch { bundle: "com.google.Chrome", team: "EQHXZ8M8AV" }),
        windows: Some(WindowsMatch {
            exe: "chrome.exe",
            signer: "Google LLC",
            places: &[
                (KnownFolder::ProgramFiles, r"Google\Chrome\Application\chrome.exe"),
                (KnownFolder::ProgramFilesX86, r"Google\Chrome\Application\chrome.exe"),
                (KnownFolder::LocalAppData, r"Google\Chrome\Application\chrome.exe"),
            ],
        }),
        linux: &["/opt/google/chrome/chrome", "/opt/pw-browsers/chromium", "/usr/lib/chromium/chromium"],
        normal_data: ("Google/Chrome", ""),
        boundaries: BROWSER_AREAS,
        source: "https://chromium.googlesource.com/chromium/src/+/main/docs/user_data_dir.md",
    },
    Adapter {
        id: "microsoft-edge",
        revision: 1,
        product: "microsoft-edge",
        product_name: "Microsoft Edge",
        name: "Microsoft Edge",
        route: RouteKind::Web,
        gate: Gate::BrowserCheck,
        mechanism: Mechanism::Browser {
            mac_policy: "com.microsoft.Edge",
            windows_policy: r"SOFTWARE\Policies\Microsoft\Edge",
        },
        mac: Some(MacMatch { bundle: "com.microsoft.edgemac", team: "UBF8T346G9" }),
        windows: Some(WindowsMatch {
            exe: "msedge.exe",
            signer: "Microsoft Corporation",
            places: &[
                (KnownFolder::ProgramFilesX86, r"Microsoft\Edge\Application\msedge.exe"),
                (KnownFolder::ProgramFiles, r"Microsoft\Edge\Application\msedge.exe"),
            ],
        }),
        linux: &["/opt/microsoft/msedge/msedge"],
        normal_data: ("Microsoft Edge", ""),
        boundaries: {
            let mut areas = BROWSER_AREAS;
            areas[0].1 = "Cookies and site storage stay in the profile's own folder. Edge itself may still sign in with your Windows account.";
            areas
        },
        source: "https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/UserDataDir",
    },
    Adapter {
        id: "vs-code",
        revision: 1,
        product: "vs-code",
        product_name: "VS Code",
        name: "VS Code",
        route: RouteKind::Desktop,
        gate: Gate::LaunchCheck,
        mechanism: Mechanism::Desktop { extensions_dir: true, env: &[] },
        mac: Some(MacMatch { bundle: "com.microsoft.VSCode", team: "UBF8T346G9" }),
        windows: Some(WindowsMatch {
            exe: "Code.exe",
            signer: "Microsoft Corporation",
            places: &[
                (KnownFolder::LocalAppData, r"Programs\Microsoft VS Code\Code.exe"),
                (KnownFolder::ProgramFiles, r"Microsoft VS Code\Code.exe"),
            ],
        }),
        linux: &["/usr/share/code/code"],
        normal_data: ("Code", "Code"),
        boundaries: EDITOR_AREAS,
        source: "https://code.visualstudio.com/docs/configure/command-line",
    },
    Adapter {
        id: "claude-desktop",
        revision: 1,
        product: "claude",
        product_name: "Claude",
        name: "Claude Desktop",
        route: RouteKind::Desktop,
        gate: Gate::LaunchCheck,
        mechanism: Mechanism::Desktop { extensions_dir: false, env: &[("CLAUDE_USER_DATA_DIR", "d")] },
        mac: Some(MacMatch { bundle: "com.anthropic.claudefordesktop", team: "Q6L2SF6YDW" }),
        windows: Some(WindowsMatch {
            exe: "claude.exe",
            signer: "Anthropic, PBC",
            places: &[(KnownFolder::LocalAppData, r"AnthropicClaude\claude.exe")],
        }),
        linux: &[],
        normal_data: ("Claude", "Claude"),
        boundaries: ASSISTANT_AREAS,
        source: "https://claude.com/download",
    },
    Adapter {
        id: "cursor",
        revision: 1,
        product: "cursor",
        // Renamed on 30 November 2026. The app still uses its earlier identity and folders.
        product_name: "Grok Build",
        name: "Grok Build (Cursor)",
        route: RouteKind::Desktop,
        gate: Gate::LaunchCheck,
        mechanism: Mechanism::Desktop { extensions_dir: true, env: &[] },
        mac: Some(MacMatch { bundle: "com.todesktop.230313mzl4w4u92", team: "VDXQ22DGB9" }),
        windows: Some(WindowsMatch {
            exe: "Cursor.exe",
            signer: "Anysphere",
            places: &[
                (KnownFolder::LocalAppData, r"Programs\cursor\Cursor.exe"),
                (KnownFolder::ProgramFiles, r"cursor\Cursor.exe"),
            ],
        }),
        linux: &[],
        normal_data: ("Cursor", "Cursor"),
        boundaries: {
            let mut areas = EDITOR_AREAS;
            areas[7] = (
                Shared,
                "Rules, tool connections and agent files in the .cursor folder of your home folder are used by every window.",
            );
            areas
        },
        source: "https://cursor.com/download",
    },
    Adapter {
        id: "chatgpt-desktop",
        revision: 1,
        product: "chatgpt",
        product_name: "ChatGPT",
        name: "ChatGPT Desktop",
        route: RouteKind::Desktop,
        gate: Gate::Hold(
            "A second copy is reported to take over the browser extension connection of your normal ChatGPT app, \
and all copies share one sign-in port. Use the website route for more accounts.",
        ),
        mechanism: Mechanism::Desktop {
            extensions_dir: false,
            env: &[("CODEX_HOME", "h"), ("CODEX_ELECTRON_USER_DATA_PATH", "d")],
        },
        mac: Some(MacMatch { bundle: "com.openai.codex", team: "2DC432GLL2" }),
        windows: None,
        linux: &[],
        normal_data: ("Codex", "Codex"),
        boundaries: {
            let mut areas = ASSISTANT_AREAS;
            areas[7] =
                (Shared, "Reported: the browser extension connection and the sign-in port are shared by every copy.");
            areas
        },
        source: "https://github.com/AI-Native-Lab/chatgpt-multi-accounts",
    },
    Adapter {
        id: "google-antigravity-app",
        revision: 1,
        product: "google-antigravity-app",
        product_name: "Google Antigravity App",
        name: "Google Antigravity App",
        route: RouteKind::Desktop,
        gate: Gate::Hold(SHARED_LOGIN),
        mechanism: Mechanism::Desktop { extensions_dir: false, env: &[] },
        mac: Some(MacMatch { bundle: "com.google.antigravity", team: "EQHXZ8M8AV" }),
        windows: Some(WindowsMatch { exe: "Antigravity.exe", signer: "Google LLC", places: &[] }),
        linux: &[],
        normal_data: ("Antigravity", "Antigravity"),
        boundaries: {
            let mut areas = UNTESTED_AREAS;
            areas[0] = (Shared, SHARED_LOGIN);
            areas
        },
        source: "https://antigravity.google/docs/install/",
    },
    Adapter {
        id: "google-antigravity-ide",
        revision: 1,
        product: "google-antigravity-ide",
        product_name: "Google Antigravity IDE",
        name: "Google Antigravity IDE",
        route: RouteKind::Desktop,
        gate: Gate::Hold(SHARED_LOGIN),
        mechanism: Mechanism::Desktop { extensions_dir: true, env: &[] },
        mac: Some(MacMatch { bundle: "com.google.antigravity-ide", team: "EQHXZ8M8AV" }),
        windows: None,
        linux: &[],
        normal_data: ("Antigravity IDE", "Antigravity IDE"),
        boundaries: {
            let mut areas = UNTESTED_AREAS;
            areas[0] = (Shared, SHARED_LOGIN);
            areas
        },
        source: "https://antigravity.google/docs/getting-started/",
    },
    Adapter {
        id: "claude-code",
        revision: 1,
        product: "claude-code",
        product_name: "Claude Code",
        name: "Claude Code",
        route: RouteKind::Terminal,
        gate: Gate::Documented,
        mechanism: Mechanism::Terminal { command: "claude", variable: "CLAUDE_CONFIG_DIR" },
        mac: None,
        windows: None,
        linux: &[],
        normal_data: ("", ""),
        boundaries: TERMINAL_AREAS,
        source: "https://code.claude.com/docs/en/env-vars",
    },
    Adapter {
        id: "codex-cli",
        revision: 1,
        product: "codex-cli",
        product_name: "Codex CLI",
        name: "Codex CLI",
        route: RouteKind::Terminal,
        gate: Gate::Documented,
        mechanism: Mechanism::Terminal { command: "codex", variable: "CODEX_HOME" },
        mac: None,
        windows: None,
        linux: &[],
        normal_data: ("", ""),
        boundaries: TERMINAL_AREAS,
        source: "https://developers.openai.com/codex/auth/",
    },
    Adapter {
        id: "kimi-code-cli",
        revision: 1,
        product: "kimi-code-cli",
        product_name: "Kimi Code CLI",
        name: "Kimi Code CLI",
        route: RouteKind::Terminal,
        gate: Gate::Documented,
        mechanism: Mechanism::Terminal { command: "kimi", variable: "KIMI_CODE_HOME" },
        mac: None,
        windows: None,
        linux: &[],
        normal_data: ("", ""),
        boundaries: {
            let mut areas = TERMINAL_AREAS;
            areas[0] =
                (Unknown, "The maker documents that sign-ins move with this folder. Not tested with real accounts.");
            areas[7] = (Shared, "Files in the .agents folder of your home folder are used by every profile.");
            areas
        },
        source: "https://www.kimi.com/code/docs/en/kimi-code-cli/configuration/data-locations.html",
    },
];

pub fn get(id: &str) -> Option<&'static Adapter> {
    ADAPTERS.iter().find(|a| a.id == id)
}

/// The adapter for a catalog record, if a reviewed one exists.
pub fn for_catalog(id: &str) -> Option<&'static Adapter> {
    get(id)
}

pub fn browsers() -> impl Iterator<Item = &'static Adapter> {
    ADAPTERS.iter().filter(|a| a.route == RouteKind::Web)
}

/// Exactly what will be started. Built once, shown on request, then executed unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    /// macOS app bundle, when the system should start it as an app.
    pub bundle: Option<PathBuf>,
    pub args: Vec<OsString>,
    pub env: Vec<(String, PathBuf)>,
    /// The folder this copy must use. Also how its process is recognised later.
    pub data_dir: PathBuf,
    /// Folders to create first.
    pub create: Vec<PathBuf>,
}

pub enum Target<'a> {
    Nothing,
    /// `window` is shown in the browser's own title, so windows can be told apart.
    Url {
        url: &'a str,
        window: &'a str,
    },
    Folder(&'a Path),
}

impl Adapter {
    pub fn plan(&self, app: &AppIdentity, profile_dir: &Path, target: Target<'_>) -> Result<LaunchPlan> {
        if !profile_dir.is_absolute() {
            return Err(Error::blocked("The profile's folder must be a full path."));
        }
        let data_dir = profile_dir.join("d");
        let mut create = vec![data_dir.clone()];
        let mut args: Vec<OsString> = Vec::new();
        let mut env = Vec::new();
        let flag = |name: &str, dir: &Path| {
            let mut arg = OsString::from(name);
            arg.push("=");
            arg.push(dir);
            arg
        };
        match self.mechanism {
            Mechanism::Browser { .. } => {
                args.push(flag("--user-data-dir", &data_dir));
                args.extend(["--no-first-run", "--no-default-browser-check", "--new-window"].map(Into::into));
                match target {
                    // `http://127.0.0.1` is only used by the separation check itself.
                    Target::Url { url, window }
                        if url.starts_with("https://") || url.starts_with("http://127.0.0.1:") =>
                    {
                        args.push(format!("--window-name={window}").into());
                        args.push(url.into());
                    }
                    Target::Nothing => {}
                    _ => return Err(Error::blocked("A browser profile can only open a website.")),
                }
            }
            Mechanism::Desktop { extensions_dir, env: variables } => {
                args.push(flag("--user-data-dir", &data_dir));
                if extensions_dir {
                    let dir = profile_dir.join("e");
                    args.push(flag("--extensions-dir", &dir));
                    args.push("--new-window".into());
                    create.push(dir);
                }
                for (name, sub) in variables {
                    let dir = profile_dir.join(sub);
                    if !create.contains(&dir) {
                        create.push(dir.clone());
                    }
                    env.push(((*name).to_owned(), dir));
                }
                match target {
                    Target::Folder(folder) if extensions_dir => {
                        if !folder.is_absolute() || !folder.is_dir() {
                            return Err(Error::invalid(format!("{} is not a folder.", folder.display())));
                        }
                        args.push(folder.into());
                    }
                    Target::Nothing => {}
                    _ => return Err(Error::blocked(format!("{} cannot open that.", self.name))),
                }
            }
            Mechanism::Terminal { variable, .. } => {
                env.push((variable.to_owned(), data_dir.clone()));
            }
        }
        Ok(LaunchPlan {
            program: app.executable.clone(),
            bundle: (app.packaging == Packaging::MacBundle).then(|| app.path.clone()),
            args,
            env,
            data_dir,
            create,
        })
    }

    /// Does this installed app belong to this adapter? `Err` explains a near miss.
    pub fn matches(&self, app: &AppIdentity) -> Result<bool> {
        match app.packaging {
            Packaging::MacBundle => {
                let Some(want) = self.mac else {
                    return Ok(false);
                };
                if app.identifier != want.bundle {
                    return Ok(false);
                }
                self.check_signer(app, app.signer.as_deref() == Some(want.team))
            }
            Packaging::WindowsExe | Packaging::WindowsStore => {
                let Some(want) = self.windows else {
                    return Ok(false);
                };
                if !app.identifier.eq_ignore_ascii_case(want.exe) {
                    return Ok(false);
                }
                let signed = app.signer.as_deref().is_some_and(|s| s.starts_with(want.signer));
                self.check_signer(app, signed)?;
                if app.packaging == Packaging::WindowsStore {
                    return Err(Error::blocked(format!(
                        "{} was installed as a Windows package. Windows starts packaged apps itself, so RunApart \
cannot give each copy its own folder. Use the website route.",
                        self.name
                    )));
                }
                Ok(true)
            }
            Packaging::LinuxExe => Ok(self.linux.iter().any(|p| Path::new(p) == app.path)),
        }
    }

    fn check_signer(&self, app: &AppIdentity, trusted: bool) -> Result<bool> {
        if trusted {
            return Ok(true);
        }
        Err(Error::blocked(format!(
            "This app calls itself {}, but its signature is {}. RunApart will not open it.",
            self.name,
            app.signer.as_deref().map_or("missing or not valid".to_owned(), |s| format!("from {s}"))
        )))
    }
}

/// Finds the adapter for an inspected app.
pub fn recognise(app: &AppIdentity) -> Result<Option<&'static Adapter>> {
    for adapter in ADAPTERS {
        if adapter.matches(app)? {
            return Ok(Some(adapter));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn mac_app(bundle: &str, team: Option<&str>) -> AppIdentity {
        AppIdentity {
            name: "X".into(),
            version: "1".into(),
            identifier: bundle.into(),
            signer: team.map(Into::into),
            path: "/Applications/X.app".into(),
            executable: "/Applications/X.app/Contents/MacOS/X".into(),
            packaging: Packaging::MacBundle,
        }
    }

    #[test]
    fn adapters_are_unique_and_point_to_catalog_products() {
        let mut seen = std::collections::HashSet::new();
        for adapter in ADAPTERS {
            assert!(seen.insert(adapter.id));
            assert!(Catalog::built_in().get(adapter.id).is_some(), "{}", adapter.id);
            assert!(Catalog::built_in().get(adapter.product).is_some(), "{}", adapter.product);
            assert!(adapter.source.starts_with("https://"));
        }
    }

    #[test]
    fn no_untested_sign_in_is_called_separate() {
        for adapter in ADAPTERS.iter().filter(|a| a.route != RouteKind::Web) {
            assert_ne!(adapter.boundaries[0].0, Separate, "{}", adapter.id);
        }
    }

    #[test]
    fn an_imitation_is_refused_by_signature() {
        let good = mac_app("com.google.Chrome", Some("EQHXZ8M8AV"));
        assert_eq!(recognise(&good).unwrap().unwrap().id, "google-chrome");
        for signer in [None, Some("AAAAAAAAAA")] {
            assert!(matches!(recognise(&mac_app("com.google.Chrome", signer)), Err(Error::Blocked(_))));
        }
        assert!(recognise(&mac_app("com.example.other", None)).unwrap().is_none());
    }

    #[test]
    fn similar_names_stay_different_products() {
        let app = mac_app("com.google.antigravity", Some("EQHXZ8M8AV"));
        let ide = mac_app("com.google.antigravity-ide", Some("EQHXZ8M8AV"));
        assert_eq!(recognise(&app).unwrap().unwrap().id, "google-antigravity-app");
        assert_eq!(recognise(&ide).unwrap().unwrap().id, "google-antigravity-ide");
    }

    #[test]
    fn store_packages_are_refused_with_a_reason() {
        let app = AppIdentity {
            identifier: "claude.exe".into(),
            signer: Some("Anthropic, PBC".into()),
            packaging: Packaging::WindowsStore,
            ..mac_app("", None)
        };
        let message = recognise(&app).unwrap_err().to_string();
        assert!(message.contains("Windows package"), "{message}");
    }

    #[test]
    fn every_value_is_one_argument_and_profiles_never_share_a_folder() {
        let app = mac_app("com.google.Chrome", Some("EQHXZ8M8AV"));
        let base = std::env::temp_dir().join("My \"odd\" $(id) folder; ü");
        let chrome = get("google-chrome").unwrap();
        let a =
            chrome.plan(&app, &base.join("a"), Target::Url { url: "https://example.com/", window: "Work" }).unwrap();
        let b =
            chrome.plan(&app, &base.join("b"), Target::Url { url: "https://example.com/", window: "Work" }).unwrap();
        assert_eq!(a.args[0].to_str().unwrap(), format!("--user-data-dir={}", base.join("a").join("d").display()));
        assert_ne!(a.data_dir, b.data_dir);
        assert_eq!(a.args.last().unwrap(), "https://example.com/");
        for bad in ["--load-extension=/x", "http://example.com/", "file:///x", "javascript:x"] {
            assert!(chrome.plan(&app, &base, Target::Url { url: bad, window: "Work" }).is_err(), "{bad}");
        }
        assert!(chrome.plan(&app, Path::new("relative"), Target::Nothing).is_err());
    }

    #[test]
    fn desktop_plans_move_every_known_folder() {
        let app = mac_app("com.anthropic.claudefordesktop", Some("Q6L2SF6YDW"));
        let dir = std::env::temp_dir().join("p");
        let plan = get("claude-desktop").unwrap().plan(&app, &dir, Target::Nothing).unwrap();
        assert_eq!(plan.env, vec![("CLAUDE_USER_DATA_DIR".to_owned(), dir.join("d"))]);
        assert!(plan.args[0].to_str().unwrap().starts_with("--user-data-dir="));
        let plan = get("vs-code").unwrap().plan(&app, &dir, Target::Nothing).unwrap();
        assert_eq!(plan.create, vec![dir.join("d"), dir.join("e")]);
        assert!(get("claude-desktop").unwrap().plan(&app, &dir, Target::Folder(&dir)).is_err());
    }
}
