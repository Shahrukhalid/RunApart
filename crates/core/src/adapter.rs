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
    /// Counts up when RunApart changes how it starts this app. Earlier checks then no longer count.
    pub revision: u32,
    /// With which version somebody used two real accounts side by side, for the list in
    /// docs/TRIAL.md. `None`: starts and folders were tried, accounts were not.
    pub accounts_tried: Option<&'static str>,
    /// Why no separate copies are opened at the moment.
    pub paused: Option<&'static str>,
    /// Asked again on the same folder, the app shows the window it hid in the notification area and
    /// starts nothing new. Only set where that was tried.
    pub hands_over: bool,
    pub env: &'static [(&'static str, Value)],
    /// Inside the copy's folder. Each must hold something soon after the start, or the app ignored
    /// its folder and could be showing the normal account.
    pub proof: &'static [&'static str],
    /// Where its maker offers it.
    pub website: &'static str,
    /// What to know when signing in.
    pub sign_in: &'static str,
    /// What to know about the copies: what they still have in common, or what is new in each.
    pub shared: &'static str,
}

const ONE_AT_A_TIME: &str = "If your browser goes straight to an account you already use, sign out on that page first.";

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
        revision: 2,
        accounts_tried: None,
        paused: None,
        hands_over: true,
        // The second one is for Claude Code inside the app.
        env: &[("CLAUDE_USER_DATA_DIR", Value::Data), ("CLAUDE_CONFIG_DIR", Value::Home)],
        proof: &["d"],
        website: "https://claude.ai/download",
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
        revision: 2,
        accounts_tried: None,
        paused: None,
        hands_over: true,
        env: &[
            ("CODEX_HOME", Value::Home),
            ("CODEX_ELECTRON_USER_DATA_PATH", Value::Data),
            // Updates are left to the normal app.
            ("CODEX_SPARKLE_ENABLED", Value::Text("false")),
        ],
        proof: &["d", "h"],
        website: "https://chatgpt.com/download",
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
        revision: 2,
        accounts_tried: None,
        paused: Some(ONE_GOOGLE_LOGIN),
        hands_over: false,
        env: &[],
        proof: &["d"],
        website: "https://antigravity.google/download",
        sign_in: ONE_AT_A_TIME,
        shared: ONE_GOOGLE_LOGIN,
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
        revision: 2,
        accounts_tried: None,
        paused: Some(ONE_GOOGLE_LOGIN),
        hands_over: false,
        env: &[],
        proof: &["d"],
        website: "https://antigravity.google/download",
        sign_in: ONE_AT_A_TIME,
        shared: ONE_GOOGLE_LOGIN,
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
        revision: 2,
        accounts_tried: None,
        paused: None,
        hands_over: false,
        env: &[],
        proof: &["d"],
        website: "https://cursor.com/download",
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
        revision: 2,
        accounts_tried: None,
        paused: None,
        hands_over: false,
        env: &[("COPILOT_HOME", Value::Home)],
        proof: &["d"],
        website: "https://code.visualstudio.com/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Some extensions keep files in your home folder, which every copy uses.",
    },
    Adapter {
        // Called Windsurf until June 2026. It kept that identity.
        id: "devin-desktop",
        name: "Devin Desktop",
        mac: Some(MacMatch { bundle: "com.exafunction.windsurf", team: "83Z2LHX6XW" }),
        windows: Some(WindowsMatch {
            signer: Some("Exafunction, Inc."),
            places: &[
                Place::LocalAppData(r"Programs\Devin\Devin.exe"),
                Place::LocalAppData(r"Programs\Windsurf\Devin.exe"),
                Place::ProgramFiles(r"Devin\Devin.exe"),
                Place::ProgramFiles(r"Windsurf\Devin.exe"),
            ],
        }),
        linux: &[],
        extensions: true,
        revision: 1,
        accounts_tried: None,
        paused: None,
        hands_over: false,
        env: &[],
        proof: &["d"],
        website: "https://devin.ai/desktop",
        sign_in: ONE_AT_A_TIME,
        shared: "Rules, workflows and tool connections in the .codeium and .devin folders of your home folder are used by every copy.",
    },
    Adapter {
        id: "poe-desktop",
        name: "Poe",
        mac: Some(MacMatch { bundle: "com.quora.poe.electron", team: "FGJBMX4XZF" }),
        windows: Some(WindowsMatch { signer: Some("Quora, Inc."), places: &[Place::LocalAppData(r"Poe\Poe.exe")] }),
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        paused: None,
        hands_over: true,
        env: &[],
        proof: &["d"],
        website: "https://poe.com/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Nothing that is known. Poe asks for the login inside its own window.",
    },
];

/// https://antigravity.google/docs/cli/install, "unified authentication layer".
const ONE_GOOGLE_LOGIN: &str = "Google keeps one Antigravity login for the whole computer and offers no way to give a copy its own. Signing in to one copy could change the account in all others, so RunApart does not open copies of it for now.";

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
    /// The program whose process uses that folder.
    pub executable: PathBuf,
    pub create: Vec<PathBuf>,
    pub proof: Vec<PathBuf>,
}

impl LaunchPlan {
    /// The app as it starts without RunApart.
    pub fn normal(app: &AppIdentity) -> Self {
        Self {
            program: app.starter.clone(),
            bundle: (app.packaging == Packaging::MacBundle).then(|| app.path.clone()),
            args: Vec::new(),
            env: Vec::new(),
            data_dir: PathBuf::new(),
            executable: app.executable.clone(),
            create: Vec::new(),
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

    pub fn plan(&self, app: &AppIdentity, dir: &Path) -> Result<LaunchPlan> {
        if !dir.is_absolute() {
            return Err(Error::blocked("The copy's folder must be a full path."));
        }
        if self.extensions && self.portable_data(app).iter().any(|d| d.exists()) {
            return Err(Error::blocked(format!(
                "{} is set up as a portable app. It then keeps everything beside the app and ignores other folders, so copies would not be separate.",
                self.name
            )));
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
        if matches!(self.id, "vs-code" | "devin-desktop") {
            // Otherwise every copy also uses `.vscode-shared` or `.devin-shared` in the home folder.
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
        if self.env.iter().any(|(_, v)| matches!(v, Value::Home)) {
            create.push(own_home);
        }
        Ok(LaunchPlan {
            program: app.starter.clone(),
            bundle: (app.packaging == Packaging::MacBundle).then(|| app.path.clone()),
            args,
            env,
            data_dir,
            executable: app.executable.clone(),
            create,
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
        Err(Error::blocked(self.not_trusted()))
    }

    /// Where VS Code and apps made from it look for portable data, which wins over any folder they
    /// are given. https://code.visualstudio.com/docs/setup/portable
    fn portable_data(&self, app: &AppIdentity) -> Vec<PathBuf> {
        if app.packaging != Packaging::MacBundle {
            return vec![app.executable.with_file_name("data")];
        }
        let names: &[&str] = match self.id {
            "vs-code" => &["code"],
            "devin-desktop" => &["windsurf", "devin", "devin-desktop"],
            _ => &["cursor"],
        };
        names.iter().map(|name| app.path.with_file_name(format!("{name}-portable-data"))).collect()
    }

    pub fn not_trusted(&self) -> String {
        format!(
            "The installed {} is not signed by its maker, so RunApart will not open it. Install it again from the maker's website.",
            self.name
        )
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
            let plan = |name: &str| adapter.plan(&app, &dir.join(name)).unwrap();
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
            assert!(adapter.plan(&app, Path::new("relative")).is_err());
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
        let plan = get("chatgpt-desktop").unwrap().plan(&app(Packaging::MacBundle, "", None), &dir).unwrap();
        assert_eq!(value(&plan, "CODEX_HOME").unwrap(), dir.join("h").as_os_str());
        assert_eq!(value(&plan, "CODEX_ELECTRON_USER_DATA_PATH").unwrap(), dir.join("d").as_os_str());
        assert_eq!(plan.proof, vec![dir.join("d"), dir.join("h")]);
    }

    /// Its login is shared by design, so nothing may pretend otherwise.
    #[test]
    fn antigravity_is_paused_and_no_trick_moves_its_login() {
        let dir = std::env::temp_dir().join("p");
        for id in ["google-antigravity-app", "google-antigravity-ide"] {
            let adapter = get(id).unwrap();
            assert!(adapter.paused.is_some_and(|why| why.contains("one Antigravity login")));
            for packaging in [Packaging::MacBundle, Packaging::WindowsExe] {
                assert!(adapter.plan(&app(packaging, "", None), &dir).unwrap().env.is_empty());
            }
        }
        for adapter in ADAPTERS {
            let plan = adapter.plan(&app(Packaging::WindowsExe, "", None), &dir).unwrap();
            let moved = ["HOME", "USERPROFILE", "SSH_CONNECTION", "SSH_CLIENT"].map(|name| value(&plan, name));
            assert!(moved.iter().all(Option::is_none), "{}", adapter.id);
        }
    }

    #[test]
    fn a_portable_editor_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = AppIdentity { executable: tmp.path().join("Code.exe"), ..app(Packaging::WindowsExe, "", None) };
        let mac =
            AppIdentity { path: tmp.path().join("Visual Studio Code.app"), ..app(Packaging::MacBundle, "", None) };
        let dir = tmp.path().join("p");
        let code = get("vs-code").unwrap();
        assert!(code.plan(&exe, &dir).is_ok() && code.plan(&mac, &dir).is_ok());
        std::fs::create_dir(tmp.path().join("data")).unwrap();
        std::fs::create_dir(tmp.path().join("code-portable-data")).unwrap();
        assert!(code.plan(&exe, &dir).is_err() && code.plan(&mac, &dir).is_err());
        assert!(get("claude-desktop").unwrap().plan(&exe, &dir).is_ok(), "only editors have it");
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
