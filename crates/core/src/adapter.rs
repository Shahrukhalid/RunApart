//! The supported apps, and exactly how a separate copy of each one is started.
//!
//! Every app here can be told to keep its data in another folder. RunApart starts the maker's own,
//! unchanged app with that folder and never reads what is stored in it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::model::{AppIdentity, Packaging};

#[derive(Clone, Copy, Debug)]
pub struct MacMatch {
    pub bundle: &'static str,
    /// Apple developer team that signs the app.
    pub team: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub enum Place {
    LocalAppData(&'static str),
    ProgramFiles(&'static str),
    /// Installed from the Microsoft Store. The family name contains a code made from the maker's
    /// certificate, so another maker cannot use it.
    Package {
        family: &'static str,
        program: &'static str,
        alias: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct WindowsMatch {
    /// Start of the organisation on the certificate. `None`: the maker does not sign this program.
    pub signer: Option<&'static str>,
    pub places: &'static [Place],
}

/// The value of a variable that a copy is started with.
#[derive(Clone, Copy, Debug)]
pub enum Value {
    /// The copy's folder for windows, cookies and settings.
    Data,
    /// The copy's second folder, for apps that use two.
    Home,
    Text(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Adapter {
    pub id: &'static str,
    pub name: &'static str,
    pub mac: Option<MacMatch>,
    pub windows: Option<WindowsMatch>,
    pub linux: &'static [&'static str],
    /// Editors keep extensions in a folder of their own.
    pub extensions: bool,
    /// The login lives in the home folder, so each copy gets a home folder of its own.
    pub private_home: bool,
    pub env: &'static [(&'static str, Value)],
    /// Inside the copy's folder. Each must hold something soon after the start, or the app ignored
    /// its folder and could be showing the normal account.
    pub proof: &'static [&'static str],
    /// What to know when signing in.
    pub sign_in: &'static str,
    /// What to know about the copies: what they still have in common, or what is new in each.
    pub shared: &'static str,
}

const ONE_AT_A_TIME: &str = "Sign in to one new copy at a time. If your browser goes straight to an account you already use, sign out on that page first.";

pub const ADAPTERS: &[Adapter] = &[
    Adapter {
        id: "claude-desktop",
        name: "Claude",
        mac: Some(MacMatch { bundle: "com.anthropic.claudefordesktop", team: "Q6L2SF6YDW" }),
        windows: Some(WindowsMatch {
            signer: Some("Anthropic, PBC"),
            // The current installer brings a Windows app package, the earlier one a plain program.
            places: &[
                Place::Package {
                    family: "Claude_pzs8sxrjxfjjc",
                    program: r"app\Claude.exe",
                    alias: "claude-desktop.exe",
                },
                Place::LocalAppData(r"AnthropicClaude\claude.exe"),
            ],
        }),
        linux: &[],
        extensions: false,
        private_home: false,
        // The second one is for Claude Code inside the app.
        env: &[("CLAUDE_USER_DATA_DIR", Value::Data), ("CLAUDE_CONFIG_DIR", Value::Home)],
        proof: &["d"],
        sign_in: "Use your email address, not Google. Open the emailed link on your phone and type the code it shows into this window. Opened on this computer, the link can sign in another Claude that is open.",
        shared: "Claude Code inside this copy starts fresh too, with its own sessions, memory and settings.",
    },
    Adapter {
        id: "chatgpt-desktop",
        name: "ChatGPT",
        mac: Some(MacMatch { bundle: "com.openai.codex", team: "2DC432GLL2" }),
        windows: Some(WindowsMatch {
            signer: None,
            places: &[Place::Package {
                family: "OpenAI.Codex_2p2nqsd0c76g0",
                program: r"app\ChatGPT.exe",
                alias: "chatgpt-desktop.exe",
            }],
        }),
        linux: &[],
        extensions: false,
        private_home: false,
        env: &[
            ("CODEX_HOME", Value::Home),
            ("CODEX_ELECTRON_USER_DATA_PATH", Value::Data),
            // Updates are left to the normal app.
            ("CODEX_SPARKLE_ENABLED", Value::Text("false")),
        ],
        proof: &["d", "h"],
        sign_in: ONE_AT_A_TIME,
        shared: "The ChatGPT browser extension connects to the copy that was opened last. Open your normal ChatGPT again to give it back.",
    },
    Adapter {
        id: "google-antigravity-app",
        name: "Antigravity",
        mac: Some(MacMatch { bundle: "com.google.antigravity", team: "EQHXZ8M8AV" }),
        windows: Some(WindowsMatch {
            signer: Some("Google LLC"),
            places: &[Place::LocalAppData(r"Programs\antigravity\Antigravity.exe")],
        }),
        linux: &[],
        extensions: false,
        private_home: true,
        env: &[],
        proof: &["d", "h/.gemini"],
        sign_in: ONE_AT_A_TIME,
        shared: ANTIGRAVITY_NOTE,
    },
    Adapter {
        id: "google-antigravity-ide",
        name: "Antigravity IDE",
        mac: Some(MacMatch { bundle: "com.google.antigravity-ide", team: "EQHXZ8M8AV" }),
        windows: Some(WindowsMatch {
            signer: None,
            places: &[Place::LocalAppData(r"Programs\Antigravity IDE\Antigravity IDE.exe")],
        }),
        linux: &[],
        extensions: true,
        private_home: true,
        env: &[],
        proof: &["d", "h/.gemini"],
        sign_in: ONE_AT_A_TIME,
        shared: ANTIGRAVITY_NOTE,
    },
    Adapter {
        id: "cursor",
        // Renamed on 30 November 2026. The app still uses its earlier identity and folders.
        name: "Grok Build (Cursor)",
        mac: Some(MacMatch { bundle: "com.todesktop.230313mzl4w4u92", team: "VDXQ22DGB9" }),
        windows: Some(WindowsMatch {
            signer: Some("Anysphere"),
            places: &[Place::LocalAppData(r"Programs\cursor\Cursor.exe"), Place::ProgramFiles(r"cursor\Cursor.exe")],
        }),
        linux: &[],
        extensions: true,
        private_home: false,
        env: &[],
        proof: &["d"],
        sign_in: ONE_AT_A_TIME,
        shared: "Rules and tool connections in the .cursor folder of your home folder are used by every copy.",
    },
    Adapter {
        id: "vs-code",
        name: "VS Code",
        mac: Some(MacMatch { bundle: "com.microsoft.VSCode", team: "UBF8T346G9" }),
        windows: Some(WindowsMatch {
            signer: Some("Microsoft Corporation"),
            places: &[
                Place::LocalAppData(r"Programs\Microsoft VS Code\Code.exe"),
                Place::ProgramFiles(r"Microsoft VS Code\Code.exe"),
            ],
        }),
        linux: &["/usr/share/code/code"],
        extensions: true,
        private_home: false,
        env: &[("COPILOT_HOME", Value::Home)],
        proof: &["d"],
        sign_in: ONE_AT_A_TIME,
        shared: "Some extensions keep files in your home folder, which every copy uses.",
    },
];

const ANTIGRAVITY_NOTE: &str = "Each copy keeps its login in its own folder instead of the system's password store. Google's terms do not allow using several accounts to get around usage limits.";

pub fn get(id: &str) -> Option<&'static Adapter> {
    ADAPTERS.iter().find(|a| a.id == id)
}

/// Exactly what will be started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    /// macOS app bundle, when the system should start it as an app.
    pub bundle: Option<PathBuf>,
    pub args: Vec<OsString>,
    pub env: Vec<(String, OsString)>,
    /// The folder this copy must use. Also how its process is recognised later.
    pub data_dir: PathBuf,
    pub create: Vec<PathBuf>,
    /// Things from the real home folder that a private one still needs: (existing item, link).
    pub links: Vec<(PathBuf, PathBuf)>,
    pub proof: Vec<PathBuf>,
}

/// Kept from the real home folder: Git identity, SSH keys, shell setup and, on macOS, the key that
/// the app encrypts its own files with.
const HOME_ITEMS: [&str; 5] = [".gitconfig", ".ssh", ".zshrc", ".zprofile", "Library/Keychains"];

impl LaunchPlan {
    /// The app as it starts without RunApart.
    pub fn normal(app: &AppIdentity) -> Self {
        Self {
            program: app.starter.clone(),
            bundle: (app.packaging == Packaging::MacBundle).then(|| app.path.clone()),
            args: Vec::new(),
            env: Vec::new(),
            data_dir: PathBuf::new(),
            create: Vec::new(),
            links: Vec::new(),
            proof: Vec::new(),
        }
    }
}

impl Adapter {
    /// Without what is in brackets.
    pub fn short_name(&self) -> &'static str {
        self.name.split(" (").next().unwrap_or(self.name)
    }

    /// A copy's name with its app, unless the name says it already: "Claude 2", but "Claude, Work".
    pub fn title(&self, label: &str) -> String {
        let short = self.short_name();
        if label.starts_with(short) { label.to_owned() } else { format!("{short}, {label}") }
    }

    /// `home` is the person's real home folder.
    pub fn plan(&self, app: &AppIdentity, dir: &Path, home: Option<&Path>) -> Result<LaunchPlan> {
        if !dir.is_absolute() {
            return Err(Error::blocked("The copy's folder must be a full path."));
        }
        let flag = |name: &str, dir: &Path| {
            let mut arg = OsString::from(name);
            arg.push("=");
            arg.push(dir);
            arg
        };
        let (data_dir, own_home) = (dir.join("d"), dir.join("h"));
        let mut args = vec![flag("--user-data-dir", &data_dir)];
        let mut create = vec![data_dir.clone()];
        if self.extensions {
            args.push(flag("--extensions-dir", &dir.join("e")));
            args.push("--new-window".into());
            create.push(dir.join("e"));
        }
        if self.id == "vs-code" {
            // Otherwise every copy also uses `.vscode-shared` in the home folder.
            args.push(flag("--shared-data-dir", &dir.join("s")));
        }
        let mut env: Vec<(String, OsString)> = Vec::new();
        for (name, value) in self.env {
            env.push((
                (*name).to_owned(),
                match value {
                    Value::Data => data_dir.clone().into(),
                    Value::Home => own_home.clone().into(),
                    Value::Text(text) => (*text).into(),
                },
            ));
        }
        let mut links = Vec::new();
        if self.private_home {
            let text = own_home.to_string_lossy().into_owned();
            env.push(("HOME".into(), own_home.clone().into()));
            // The app's helper then keeps the login in a file in this home folder. Otherwise every
            // copy would use the one entry in the system's password store.
            env.push(("SSH_CONNECTION".into(), "127.0.0.1 50000 127.0.0.1 22".into()));
            if app.packaging == Packaging::WindowsExe {
                env.push(("SSH_CLIENT".into(), "127.0.0.1 50000 22".into()));
                env.push(("USERPROFILE".into(), own_home.clone().into()));
                if let (Some(drive), Some(rest)) = (text.get(..2).filter(|d| d.ends_with(':')), text.get(2..)) {
                    env.push(("HOMEDRIVE".into(), drive.into()));
                    env.push(("HOMEPATH".into(), rest.into()));
                }
                if let Some(git) = home.map(|h| h.join(".gitconfig")).filter(|g| g.is_file()) {
                    env.push(("GIT_CONFIG_GLOBAL".into(), git.into()));
                }
            } else if let Some(home) = home {
                links = HOME_ITEMS
                    .iter()
                    .map(|item| (home.join(item), own_home.join(item)))
                    .filter(|(real, _)| real.exists())
                    .collect();
            }
        }
        if self.private_home || self.env.iter().any(|(_, v)| matches!(v, Value::Home)) {
            create.push(own_home);
        }
        Ok(LaunchPlan {
            program: app.starter.clone(),
            bundle: (app.packaging == Packaging::MacBundle).then(|| app.path.clone()),
            args,
            env,
            data_dir,
            create,
            links,
            proof: self.proof.iter().map(|p| p.split('/').fold(dir.to_owned(), |dir, part| dir.join(part))).collect(),
        })
    }

    /// Refuses an app that only calls itself by the same name.
    pub fn check_maker(&self, app: &AppIdentity) -> Result<()> {
        let trusted = match app.packaging {
            Packaging::MacBundle => {
                self.mac.is_some_and(|m| app.identifier == m.bundle && app.signer.as_deref() == Some(m.team))
            }
            Packaging::WindowsExe => self.windows.is_some_and(|w| {
                w.signer.is_none_or(|want| app.signer.as_deref().is_some_and(|s| s.starts_with(want)))
            }),
            // Windows only installs a package under this name if the maker signed it.
            Packaging::WindowsPackage | Packaging::LinuxExe => true,
        };
        if trusted {
            return Ok(());
        }
        Err(Error::blocked(format!(
            "The installed {} is not signed by its maker, so RunApart will not open it. Install it again from the maker's website.",
            self.name
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(packaging: Packaging, identifier: &str, signer: Option<&str>) -> AppIdentity {
        AppIdentity {
            version: "1".into(),
            identifier: identifier.into(),
            signer: signer.map(Into::into),
            path: "/Applications/X.app".into(),
            executable: "/Applications/X.app/Contents/MacOS/X".into(),
            starter: "/Applications/X.app/Contents/MacOS/X".into(),
            packaging,
        }
    }

    fn value<'a>(plan: &'a LaunchPlan, name: &str) -> Option<&'a OsString> {
        plan.env.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    #[test]
    fn two_accounts_never_share_a_folder() {
        let dir = std::env::temp_dir().join("My \"odd\" $(id) folder; ü");
        for adapter in ADAPTERS {
            let app = app(Packaging::MacBundle, "", None);
            let plan = |name: &str| adapter.plan(&app, &dir.join(name), None).unwrap();
            let (a, b) = (plan("a"), plan("b"));
            assert_ne!(a.data_dir, b.data_dir);
            assert_eq!(a.args[0].to_str().unwrap(), format!("--user-data-dir={}", a.data_dir.display()));
            for path in a.create.iter().chain(&a.proof) {
                assert!(path.starts_with(dir.join("a")), "{}: {}", adapter.id, path.display());
            }
            // Every folder named in the start itself belongs to this account alone.
            for (name, value) in a.env.iter().filter(|(_, v)| Path::new(v).is_absolute()) {
                assert!(Path::new(value).starts_with(dir.join("a")), "{}: {name}", adapter.id);
            }
            assert!(adapter.plan(&app, Path::new("relative"), None).is_err());
        }
    }

    #[test]
    fn ids_are_unique_and_every_app_has_its_words() {
        let ids: std::collections::HashSet<_> = ADAPTERS.iter().map(|a| a.id).collect();
        assert_eq!(ids.len(), ADAPTERS.len());
        assert!(ADAPTERS.iter().all(|a| !a.sign_in.is_empty() && !a.shared.is_empty() && !a.proof.is_empty()));
    }

    #[test]
    fn chatgpt_moves_both_of_its_folders() {
        let dir = std::env::temp_dir().join("p");
        let plan = get("chatgpt-desktop").unwrap().plan(&app(Packaging::MacBundle, "", None), &dir, None).unwrap();
        assert_eq!(value(&plan, "CODEX_HOME").unwrap(), dir.join("h").as_os_str());
        assert_eq!(value(&plan, "CODEX_ELECTRON_USER_DATA_PATH").unwrap(), dir.join("d").as_os_str());
        assert_eq!(plan.proof, vec![dir.join("d"), dir.join("h")]);
    }

    #[test]
    fn antigravity_gets_a_home_folder_of_its_own() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(".gitconfig"), "").unwrap();
        let dir = tmp.path().join("p");
        let antigravity = get("google-antigravity-app").unwrap();
        let plan = antigravity.plan(&app(Packaging::MacBundle, "", None), &dir, Some(tmp.path())).unwrap();
        assert_eq!(value(&plan, "HOME").unwrap(), dir.join("h").as_os_str());
        assert!(value(&plan, "SSH_CONNECTION").is_some());
        assert_eq!(plan.links, vec![(tmp.path().join(".gitconfig"), dir.join("h").join(".gitconfig"))]);
        let plan = antigravity.plan(&app(Packaging::WindowsExe, "", None), &dir, Some(tmp.path())).unwrap();
        assert_eq!(value(&plan, "USERPROFILE").unwrap(), dir.join("h").as_os_str());
        assert!(plan.links.is_empty());
        assert_eq!(value(&plan, "GIT_CONFIG_GLOBAL").unwrap(), tmp.path().join(".gitconfig").as_os_str());
    }

    #[test]
    fn an_imitation_is_refused() {
        let claude = get("claude-desktop").unwrap();
        let mac = |signer| claude.check_maker(&app(Packaging::MacBundle, "com.anthropic.claudefordesktop", signer));
        assert!(mac(Some("Q6L2SF6YDW")).is_ok());
        assert!(mac(None).is_err());
        assert!(mac(Some("AAAAAAAAAA")).is_err());
        assert!(claude.check_maker(&app(Packaging::WindowsExe, "claude.exe", Some("Someone"))).is_err());
        assert!(claude.check_maker(&app(Packaging::WindowsExe, "claude.exe", Some("Anthropic, PBC"))).is_ok());
    }
}
