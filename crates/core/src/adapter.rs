//! The supported apps, and exactly how a separate copy of each one is started.
//!
//! Every app here can be told to keep its data in another folder. RunApart starts the maker's own,
//! unchanged app with that folder and never reads what is stored in it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::model::{AppIdentity, Build, Packaging};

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
    /// Where Edge is, also on a 64-bit Windows.
    ProgramFilesX86(&'static str),
    /// Where an app was that the person added.
    Exact(&'static str),
    /// Installed from the Microsoft Store. The family name contains a code made from the maker's
    /// certificate, so another maker cannot use it.
    Package {
        family: &'static str,
        program: &'static str,
        alias: Option<&'static str>,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct WindowsMatch {
    /// Start of the organisation on the certificate. `None`: the maker does not sign this program.
    pub signer: Option<&'static str>,
    pub places: &'static [Place],
}

impl Place {
    /// How its program is called, where that says something.
    pub fn file_name(&self) -> Option<&'static str> {
        match self {
            Self::LocalAppData(rest) | Self::ProgramFiles(rest) | Self::ProgramFilesX86(rest) | Self::Exact(rest) => {
                rest.rsplit('\\').next()
            }
            Self::Package { .. } => None,
        }
    }
}

impl WindowsMatch {
    /// Whether a program has the name that this maker gives it.
    fn is_at(&self, program: &Path) -> bool {
        let name = program.file_name().unwrap_or_default().to_string_lossy();
        self.places.iter().any(|place| place.file_name().is_some_and(|n| n.eq_ignore_ascii_case(&name)))
    }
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

/// A service that is used in a browser window.
#[derive(Clone, Copy, Debug)]
pub struct Web {
    pub address: &'static str,
    /// Its tile in RunApart, because the browser's own icon would be the same for all.
    pub letters: &'static str,
    pub colour: [u8; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct Adapter {
    pub id: &'static str,
    pub name: &'static str,
    /// The first one that is installed is used.
    pub mac: &'static [MacMatch],
    pub windows: &'static [WindowsMatch],
    pub linux: &'static [&'static str],
    /// Editors keep extensions in a folder of their own.
    pub extensions: bool,
    /// Counts up when RunApart changes how it starts this app. Earlier checks then no longer count.
    pub revision: u32,
    /// When somebody used it with real accounts, for the list in docs/TRIAL.md. `None`: starts and
    /// folders were tried, accounts were not.
    pub accounts_tried: Option<&'static str>,
    /// A service on the web, shown by a browser in a window of its own. `None`: an app of its own.
    pub web: Option<Web>,
    /// It keeps part of its login in the home folder, so each copy gets a home folder of its own.
    pub own_home: bool,
    /// It takes no other folder and always uses this one in the place for the data of programs. Then
    /// that place moves with the home folder. `None`: it takes the folder it is given.
    pub fixed_folder: Option<&'static str>,
    /// The kinds of links it is called with from the browser, for example at the end of a sign-in.
    pub links: &'static [&'static str],
    /// What comes before such a link when the app is started with it.
    pub before_link: &'static [&'static str],
    /// Asked again on the same folder, the app shows the window it hid in the notification area and
    /// starts nothing new. Only set where that was tried.
    pub hands_over: bool,
    /// It writes a name over what it was started with. Then it is told by its number instead of by
    /// its folder.
    pub renames_itself: bool,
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
        mac: &[MacMatch { bundle: "com.anthropic.claudefordesktop", team: "Q6L2SF6YDW" }],
        windows: &[WindowsMatch {
            signer: Some("Anthropic, PBC"),
            // The current installer brings a Windows app package, the earlier one a plain program.
            places: &[
                Place::Package {
                    family: "Claude_pzs8sxrjxfjjc",
                    program: r"app\Claude.exe",
                    alias: Some("claude-desktop.exe"),
                },
                Place::LocalAppData(r"AnthropicClaude\claude.exe"),
            ],
        }],
        linux: &[],
        extensions: false,
        revision: 2,
        accounts_tried: Some("31 December 2026"),
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &["claude"],
        before_link: &["--"],
        hands_over: true,
        renames_itself: false,
        // The second one is for Claude Code inside the app.
        env: &[("CLAUDE_USER_DATA_DIR", Value::Data), ("CLAUDE_CONFIG_DIR", Value::Home)],
        proof: &["d"],
        website: "https://claude.ai/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Claude Code inside this copy starts fresh too, with its own sessions, memory and settings.",
    },
    Adapter {
        id: "chatgpt-desktop",
        name: "ChatGPT",
        mac: &[MacMatch { bundle: "com.openai.codex", team: "2DC432GLL2" }],
        windows: &[WindowsMatch {
            signer: None,
            places: &[Place::Package {
                family: "OpenAI.Codex_2p2nqsd0c76g0",
                program: r"app\ChatGPT.exe",
                alias: Some("chatgpt-desktop.exe"),
            }],
        }],
        linux: &[],
        extensions: false,
        revision: 2,
        accounts_tried: Some("31 December 2026"),
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &[],
        before_link: &[],
        hands_over: true,
        renames_itself: false,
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
        mac: &[MacMatch { bundle: "com.google.antigravity", team: "EQHXZ8M8AV" }],
        windows: &[WindowsMatch {
            signer: Some("Google LLC"),
            places: &[Place::LocalAppData(r"Programs\antigravity\Antigravity.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 4,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: None,
        links: &["antigravity"],
        before_link: &["--"],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d", "h/.gemini"],
        website: "https://antigravity.google/download",
        sign_in: ONE_AT_A_TIME,
        shared: GOOGLE_ACCOUNTS,
    },
    Adapter {
        id: "google-antigravity-ide",
        name: "Antigravity IDE",
        mac: &[MacMatch { bundle: "com.google.antigravity-ide", team: "EQHXZ8M8AV" }],
        windows: &[WindowsMatch {
            signer: None,
            places: &[Place::LocalAppData(r"Programs\Antigravity IDE\Antigravity IDE.exe")],
        }],
        linux: &[],
        extensions: true,
        revision: 4,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: None,
        links: &["antigravity-ide"],
        before_link: &["--open-url", "--"],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d", "h/.gemini"],
        website: "https://antigravity.google/download",
        sign_in: ONE_AT_A_TIME,
        shared: GOOGLE_ACCOUNTS,
    },
    Adapter {
        id: "cursor",
        // Renamed on 30 November 2026. The app still uses its earlier identity and folders.
        name: "Cursor (Grok Build)",
        mac: &[MacMatch { bundle: "com.todesktop.230313mzl4w4u92", team: "VDXQ22DGB9" }],
        windows: &[WindowsMatch {
            signer: Some("Anysphere"),
            places: &[Place::LocalAppData(r"Programs\cursor\Cursor.exe"), Place::ProgramFiles(r"cursor\Cursor.exe")],
        }],
        linux: &[],
        extensions: true,
        revision: 2,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &["cursor"],
        before_link: &["--open-url", "--"],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://cursor.com/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Rules and tool connections in the .cursor folder of your home folder are used by every copy.",
    },
    Adapter {
        id: "vs-code",
        name: "VS Code",
        mac: &[MacMatch { bundle: "com.microsoft.VSCode", team: "UBF8T346G9" }],
        windows: &[WindowsMatch {
            signer: Some("Microsoft Corporation"),
            places: &[
                Place::LocalAppData(r"Programs\Microsoft VS Code\Code.exe"),
                Place::ProgramFiles(r"Microsoft VS Code\Code.exe"),
            ],
        }],
        linux: &["/usr/share/code/code"],
        extensions: true,
        revision: 2,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &["vscode"],
        before_link: &["--open-url", "--"],
        hands_over: false,
        renames_itself: false,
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
        mac: &[MacMatch { bundle: "com.exafunction.windsurf", team: "83Z2LHX6XW" }],
        windows: &[WindowsMatch {
            signer: Some("Exafunction, Inc."),
            places: &[
                Place::LocalAppData(r"Programs\Devin\Devin.exe"),
                Place::LocalAppData(r"Programs\Windsurf\Devin.exe"),
                Place::ProgramFiles(r"Devin\Devin.exe"),
                Place::ProgramFiles(r"Windsurf\Devin.exe"),
            ],
        }],
        linux: &[],
        extensions: true,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &["devin", "windsurf"],
        before_link: &["--open-url", "--"],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://devin.ai/desktop",
        sign_in: ONE_AT_A_TIME,
        shared: "Rules, workflows and tool connections in the .codeium and .devin folders of your home folder are used by every copy.",
    },
    Adapter {
        id: "poe-desktop",
        name: "Poe",
        mac: &[MacMatch { bundle: "com.quora.poe.electron", team: "FGJBMX4XZF" }],
        windows: &[WindowsMatch { signer: Some("Quora, Inc."), places: &[Place::LocalAppData(r"Poe\Poe.exe")] }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &[],
        before_link: &[],
        hands_over: true,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://poe.com/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Nothing that is known. Poe asks for the login inside its own window.",
    },
    Adapter {
        id: "kimi-desktop",
        name: "Kimi",
        mac: &[MacMatch { bundle: "com.moonshot.kimichat", team: "2J9472RW75" }],
        windows: &[WindowsMatch {
            // "Beijing Moonshot AI Technology Co., Ltd.", as it is written on the certificate.
            signer: Some("北京月之暗面科技有限公司"),
            places: &[Place::LocalAppData(r"Programs\Kimi\Kimi.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 2,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: None,
        links: &["kimi", "kimi-work"],
        before_link: &["--"],
        hands_over: true,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://www.kimi.com/products/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Kimi Work in this copy starts fresh too, with its own skills and tools.",
    },
    Adapter {
        id: "deepseek-harness",
        name: "DeepSeek Harness",
        mac: &[MacMatch { bundle: "com.deepseek.dsh", team: "NAN929V4UM" }],
        windows: &[WindowsMatch {
            signer: Some("Hangzhou DeepSeek Artificial Intelligence"),
            places: &[Place::LocalAppData(r"Programs\DeepSeek Harness\DeepSeek Harness.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &["dsh"],
        before_link: &[],
        hands_over: false,
        renames_itself: false,
        env: &[("DSH_HOME", Value::Home)],
        proof: &["d", "h"],
        website: "https://www.deepseek.com/en/download/",
        sign_in: ONE_AT_A_TIME,
        shared: "DeepSeek calls this app a trial version. It is their only one for computers; the chat is a website.",
    },
    Adapter {
        id: "gemini-desktop",
        name: "Gemini",
        mac: &[],
        windows: &[WindowsMatch {
            signer: Some("Google LLC"),
            places: &[Place::LocalAppData(r"Google\Gemini\Gemini.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &[],
        before_link: &[],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://gemini.google/desktop/",
        sign_in: ONE_AT_A_TIME,
        shared: "Nothing that is known. On a Mac Gemini keeps one login for the whole computer, so copies are only possible on Windows.",
    },
    Adapter {
        id: "manus-desktop",
        name: "Manus Studio",
        mac: &[MacMatch { bundle: "im.manus.desktop", team: "5V8XDGQQB6" }],
        windows: &[WindowsMatch {
            signer: None,
            places: &[Place::Package { family: "ManusAI.Manus_vajzd2mq3s8wj", program: "Manus.exe", alias: None }],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: Some("Manus"),
        links: &["manus"],
        before_link: &[],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &[],
        website: "https://manus.im/desktop",
        sign_in: ONE_AT_A_TIME,
        shared: "Each copy also has a home folder of its own, so tools and settings from yours are not in it.",
    },
    Adapter {
        id: "genspark-desktop",
        name: "Genspark",
        mac: &[],
        windows: &[WindowsMatch {
            signer: Some("GENSPARK INC."),
            places: &[Place::LocalAppData(r"Programs\gensparkaio\Genspark Super App.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &["gensparkaio"],
        before_link: &[],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://superapp.genspark.ai/",
        sign_in: ONE_AT_A_TIME,
        shared: "Nothing that is known.",
    },
    Adapter {
        id: "grok-bot",
        name: "Grok Bot",
        mac: &[MacMatch { bundle: "com.anysphere.sand", team: "DCNK4UB866" }],
        windows: &[WindowsMatch {
            signer: Some("Anysphere, Inc."),
            places: &[Place::LocalAppData(r"Programs\Grok Bot\Grok Bot.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: Some("Grok Bot"),
        links: &["grokbot", "sand"],
        before_link: &["--"],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &[],
        website: "https://x.ai/bot",
        sign_in: ONE_AT_A_TIME,
        shared: "This is xAI's app for bots. The Grok chat is a website, it has no app for computers. Each copy also has a home folder of its own, so tools and settings from yours are not in it.",
    },
    Adapter {
        id: "zcode",
        name: "ZCode (Z.ai)",
        mac: &[MacMatch { bundle: "dev.zcode.app", team: "8A5X4JJ39T" }],
        windows: &[WindowsMatch {
            signer: Some("北京智谱华章科技股份有限公司"),
            places: &[Place::LocalAppData(r"Programs\ZCode\ZCode.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: Some("ZCode"),
        links: &["zcode"],
        before_link: &["--"],
        hands_over: false,
        renames_itself: cfg!(target_os = "macos"),
        env: &[],
        proof: &[],
        website: "https://zcode.z.ai/en",
        sign_in: ONE_AT_A_TIME,
        shared: "Each copy also has a home folder of its own, so tools and settings from yours are not in it.",
    },
    Adapter {
        id: "qwen-desktop",
        name: "Qwen",
        mac: &[],
        windows: &[WindowsMatch { signer: None, places: &[Place::LocalAppData(r"Programs\Qwen\Qwen.exe")] }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &["qwen"],
        before_link: &[],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://qwen.ai/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Its maker does not sign this program, so RunApart knows it only by its place. Get it from qwen.ai only.",
    },
    Adapter {
        id: "kiro",
        name: "Kiro",
        mac: &[MacMatch { bundle: "dev.kiro.desktop", team: "94KV3E626L" }],
        windows: &[WindowsMatch {
            signer: Some("Amazon.com, Inc."),
            places: &[Place::LocalAppData(r"Programs\Kiro\Kiro.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: None,
        links: &["kiro"],
        before_link: &["--open-url", "--"],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://kiro.dev/downloads/",
        sign_in: ONE_AT_A_TIME,
        shared: "Extensions, rules and tool connections start empty in each copy.",
    },
    Adapter {
        id: "trae",
        name: "Trae",
        mac: &[MacMatch { bundle: "com.trae.app", team: "79M8227NKH" }],
        windows: &[WindowsMatch {
            signer: Some("SPRING (SG) PTE. LTD"),
            places: &[Place::LocalAppData(r"Programs\Trae\Trae.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: None,
        links: &["trae"],
        before_link: &["--open-url", "--"],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://www.trae.ai/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Extensions, rules and tool connections start empty in each copy.",
    },
    Adapter {
        id: "qoder",
        name: "Qoder",
        mac: &[MacMatch { bundle: "com.qoder.app", team: "B6U242QL73" }],
        windows: &[WindowsMatch {
            signer: Some("BRIGHT ZENITH PRIVATE LIMITED"),
            places: &[Place::LocalAppData(r"Programs\Qoder\Qoder.exe")],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: true,
        fixed_folder: Some("com.qoder.app.stable"),
        links: &["qoder", "qoder-app"],
        before_link: &["--"],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &[],
        website: "https://qoder.com/download",
        sign_in: ONE_AT_A_TIME,
        shared: "Logins of tools that you connect to it are in the system's password store, one for all copies.",
    },
    Adapter {
        id: "replit-desktop",
        name: "Replit",
        mac: &[MacMatch { bundle: "com.electron.replit", team: "DHGAN2LN9Q" }],
        windows: &[WindowsMatch {
            signer: None,
            places: &[Place::Package {
                family: "msstorefast.Rd-replitpreviewpwa_fespsf2pqzq82",
                program: r"app\Replit.exe",
                alias: None,
            }],
        }],
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: None,
        own_home: false,
        fixed_folder: None,
        links: &["replit"],
        before_link: &[],
        hands_over: false,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: "https://replit.com/desktop",
        sign_in: ONE_AT_A_TIME,
        shared: "Nothing that is known.",
    },
];

/// Google describes one login for the whole computer (https://antigravity.google/docs/cli/install)
/// and has neither allowed nor forbidden copies like these. The owner decided on 31 December 2026
/// to offer them all the same, with these words.
const GOOGLE_ACCOUNTS: &str = "Google does not offer several accounts at once and has not approved this way. An update of Antigravity may change it, so look at the account in each window. Google's terms do not allow several accounts to get around usage limits.";

const IN_ITS_WINDOW: &str = "Sign in inside this window. It has cookies of its own, so nothing you are signed in to in your normal browser counts here.";
const IN_A_BROWSER: &str = "RunApart is for desktop apps now, so it makes no new copies of websites. The copies you have still open in a window of Chrome, Edge or Brave, until you remove them.";

const CHROME: MacMatch = MacMatch { bundle: "com.google.Chrome", team: "EQHXZ8M8AV" };
const EDGE: MacMatch = MacMatch { bundle: "com.microsoft.edgemac", team: "UBF8T346G9" };
const BRAVE: MacMatch = MacMatch { bundle: "com.brave.Browser", team: "KL8N8XSYF4" };
const BROWSERS_WINDOWS: &[WindowsMatch] = &[
    WindowsMatch {
        signer: Some("Google LLC"),
        places: &[
            Place::ProgramFiles(r"Google\Chrome\Application\chrome.exe"),
            Place::ProgramFilesX86(r"Google\Chrome\Application\chrome.exe"),
            Place::LocalAppData(r"Google\Chrome\Application\chrome.exe"),
        ],
    },
    WindowsMatch {
        signer: Some("Microsoft Corporation"),
        places: &[
            Place::ProgramFilesX86(r"Microsoft\Edge\Application\msedge.exe"),
            Place::ProgramFiles(r"Microsoft\Edge\Application\msedge.exe"),
        ],
    },
    WindowsMatch {
        signer: Some("Brave Software, Inc."),
        places: &[
            Place::ProgramFiles(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
            Place::LocalAppData(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
        ],
    },
];

/// Until 0.7 RunApart also opened services on the web in a browser. It is for desktop apps, so no new
/// copies of these are made. The ones that people have still open, with their logins.
pub const OLD_SITES: &[Adapter] = &[
    web("web-deepseek", "DeepSeek", "https://chat.deepseek.com/", "DS", [0x3B, 0x5B, 0xDB]),
    web("web-grok", "Grok", "https://grok.com/", "Gr", [0x26, 0x26, 0x2B]),
    web("web-perplexity", "Perplexity", "https://www.perplexity.ai/", "Px", [0x12, 0x6E, 0x78]),
    web("web-gemini", "Gemini", "https://gemini.google.com/app", "Ge", [0x4A, 0x63, 0xD9]),
    web("web-copilot", "Microsoft Copilot", "https://copilot.microsoft.com/", "Co", [0x8A, 0x3F, 0xA8]),
    web("web-mistral", "Mistral", "https://chat.mistral.ai/", "Mi", [0xC2, 0x4A, 0x12]),
    web("web-qwen", "Qwen", "https://chat.qwen.ai/", "Qw", [0x5B, 0x3F, 0xC4]),
    web("web-meta-ai", "Meta AI", "https://www.meta.ai/", "Me", [0x0A, 0x5F, 0xC2]),
    web("web-manus", "Manus", "https://manus.im/app", "Ma", [0x4A, 0x45, 0x40]),
    web("web-zai", "Z.ai", "https://chat.z.ai/", "Z", [0x2B, 0x54, 0x6B]),
    web("web-gemini-notebook", "Gemini Notebook", "https://notebooklm.google.com/", "GN", [0x2A, 0x6B, 0x4A]),
    web("web-genspark", "Genspark", "https://www.genspark.ai/", "GS", [0xA8, 0x32, 0x5A]),
];

pub(crate) const fn web(
    id: &'static str,
    name: &'static str,
    address: &'static str,
    letters: &'static str,
    colour: [u8; 3],
) -> Adapter {
    Adapter {
        id,
        name,
        mac: &[CHROME, EDGE, BRAVE],
        windows: BROWSERS_WINDOWS,
        linux: &[],
        extensions: false,
        revision: 1,
        accounts_tried: None,
        web: Some(Web { address, letters, colour }),
        own_home: false,
        fixed_folder: None,
        links: &[],
        before_link: &[],
        // Asked again on the same folder, the browser opens the window anew.
        hands_over: true,
        renames_itself: false,
        env: &[],
        proof: &["d"],
        website: address,
        sign_in: IN_ITS_WINDOW,
        shared: IN_A_BROWSER,
    }
}

/// Settings of the person that a copy with a home folder of its own would not find any more.
fn settings_of(home: &Path) -> Vec<(String, OsString)> {
    let mut found = Vec::new();
    let git = home.join(".gitconfig");
    if git.is_file() {
        found.push(("GIT_CONFIG_GLOBAL".to_owned(), git.into()));
    }
    if cfg!(target_os = "macos") {
        found.push(("ZDOTDIR".to_owned(), home.into()));
    }
    found
}

/// Which app a link belongs to, from its beginning: "claude://...".
pub fn of_link(link: &str) -> Option<&'static Adapter> {
    let (scheme, _) = link.split_once(':')?;
    ADAPTERS.iter().find(|a| a.links.iter().any(|l| l.eq_ignore_ascii_case(scheme)))
}

pub fn get(id: &str) -> Option<&'static Adapter> {
    ADAPTERS.iter().chain(OLD_SITES).find(|a| a.id == id).or_else(|| crate::added::get(id))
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
    /// Links to make first: what they lead to, and where they are.
    pub links: Vec<(PathBuf, PathBuf)>,
    pub proof: Vec<PathBuf>,
    pub renames_itself: bool,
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
            links: Vec::new(),
            proof: Vec::new(),
            renames_itself: false,
        }
    }
}

impl Adapter {
    /// Where its official icon is, for a service, and for an app that is not installed here. An app
    /// that is installed brings its own. Makers that keep theirs in one place are asked themselves;
    /// for the rest it is the public service that Chrome has its page icons from.
    pub fn logo(&self) -> String {
        match self.id {
            "claude-desktop" => "https://claude.ai/apple-touch-icon.png",
            "google-antigravity-app" | "google-antigravity-ide" => "https://antigravity.google/apple-touch-icon.png",
            "cursor" => "https://cursor.com/apple-touch-icon.png",
            "vs-code" => "https://code.visualstudio.com/apple-touch-icon.png",
            "devin-desktop" => "https://devin.ai/apple-icon.png",
            "poe-desktop" => "https://poe.com/apple-touch-icon.png",
            "web-grok" => "https://grok.com/images/apple-touch-icon.png",
            "web-perplexity" => "https://www.perplexity.ai/apple-touch-icon.png",
            "web-genspark" => "https://www.genspark.ai/apple-touch-icon.png",
            _ => {
                let host = self.website.split('/').nth(2).unwrap_or_default();
                return format!(
                    "https://t2.gstatic.com/faviconV2?client=SOCIAL&type=FAVICON&fallback_opts=TYPE,SIZE,URL&size=256&url=https://{host}"
                );
            }
        }
        .to_owned()
    }

    /// Without what is in brackets.
    pub fn short_name(&self) -> &'static str {
        self.name.split(" (").next().unwrap_or(self.name)
    }

    /// Whether it can come as a Windows app package.
    pub fn is_packaged(&self) -> bool {
        self.windows.iter().any(|w| w.places.iter().any(|p| matches!(p, Place::Package { .. })))
    }

    /// What has to be there first, in the words that are shown when it is not.
    pub fn missing(&self) -> String {
        if self.web.is_some() {
            format!(
                "{} opens in a browser window of its own. You need Google Chrome, Microsoft Edge or Brave first.",
                self.name
            )
        } else if self.is_added() {
            format!("{} is not where it was when you added it. Install it again, or add it once more.", self.name)
        } else {
            format!(
                "You need to download the official {} desktop app first. Install it, and it is ready here.",
                self.short_name()
            )
        }
    }

    /// Some makers have the app for one system only, or keep its accounts apart on one only.
    pub fn is_for_this_system(&self) -> bool {
        match std::env::consts::OS {
            "macos" => !self.mac.is_empty(),
            "windows" => !self.windows.is_empty(),
            _ => true,
        }
    }

    /// By the person, and not one that RunApart brings.
    pub fn is_added(&self) -> bool {
        crate::added::is_added(self.id)
    }

    /// Where to get that.
    pub fn get_it(&self) -> &'static str {
        if self.web.is_some() { "https://www.google.com/chrome/" } else { self.website }
    }

    /// What is installed, to see whether it changed. A browser changes every few weeks, and nothing
    /// about its folders with it, so nobody has to look at each copy again then.
    pub fn build(&self, app: &AppIdentity) -> Build {
        if self.web.is_some() { Build { version: String::new(), mark: "a browser".into() } } else { app.build() }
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
        let windows = matches!(app.packaging, Packaging::WindowsExe | Packaging::WindowsPackage);
        let mut args = vec![flag("--user-data-dir", &data_dir)];
        let mut create = vec![data_dir.clone()];
        if self.extensions {
            args.push(flag("--extensions-dir", &dir.join("e")));
            args.push("--new-window".into());
            create.push(dir.join("e"));
        }
        if let Some(web) = self.web {
            args.push(format!("--app={}", web.address).into());
            args.extend(["--no-first-run".into(), "--no-default-browser-check".into()]);
        }
        if matches!(self.id, "vs-code" | "devin-desktop") {
            // Otherwise every copy also uses `.vscode-shared` or `.devin-shared` in the home folder.
            args.push(flag("--shared-data-dir", &dir.join("s")));
        }
        let mut env: Vec<(String, OsString)> = Vec::new();
        let mut links = Vec::new();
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
        if self.own_home {
            env.push(("HOME".into(), own_home.clone().into()));
            if windows {
                env.push(("USERPROFILE".into(), own_home.clone().into()));
            }
            if self.id.starts_with("google-antigravity") {
                // Its helper then keeps the login in a file in this home folder. Otherwise every copy
                // would use the one entry in the system's password store.
                env.push(("SSH_CONNECTION".into(), "127.0.0.1 50000 127.0.0.1 22".into()));
                env.push(("SSH_CLIENT".into(), "127.0.0.1 50000 22".into()));
            }
            if let Some(home) = crate::platform::home_dir() {
                // Its terminal and Git go on with what the person set up. Both only read these.
                env.extend(settings_of(&home));
                // The way to the system's password store, which stays where it is. Without it macOS
                // reports that there is none.
                if app.packaging == Packaging::MacBundle {
                    links.push((home.join("Library/Keychains"), own_home.join("Library/Keychains")));
                }
            }
        }
        let mut proof: Vec<PathBuf> =
            self.proof.iter().map(|p| p.split('/').fold(dir.to_owned(), |dir, part| dir.join(part))).collect();
        if let Some(name) = self.fixed_folder {
            let places = if app.packaging == Packaging::MacBundle {
                env.push(("CFFIXED_USER_HOME".into(), own_home.clone().into()));
                own_home.join("Library/Application Support")
            } else {
                let places = own_home.join("AppData");
                env.push(("APPDATA".into(), places.join("Roaming").into()));
                env.push(("LOCALAPPDATA".into(), places.join("Local").into()));
                places.join("Roaming")
            };
            create.push(places.clone());
            proof.push(places.join(name));
        }
        if self.own_home && windows {
            // Windows finds the places for programs through the home folder too. Without them some
            // apps start and then do nothing at all.
            let places = own_home.join("AppData");
            create.extend([places.join("Roaming"), places.join("Local").join("Temp")]);
        }
        if self.own_home || self.env.iter().any(|(_, v)| matches!(v, Value::Home)) {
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
            links,
            proof,
            renames_itself: self.renames_itself,
        })
    }

    /// How it is started to receive a link: on the folder of a copy, or without one for the normal app.
    pub fn with_link(&self, mut plan: LaunchPlan, link: &str) -> LaunchPlan {
        plan.args.retain(|arg| arg != "--new-window");
        plan.args.extend(self.before_link.iter().map(OsString::from));
        plan.args.push(link.into());
        plan
    }

    /// Refuses an app that only calls itself by the same name.
    pub fn check_maker(&self, app: &AppIdentity) -> Result<()> {
        let trusted = match app.packaging {
            Packaging::MacBundle => {
                self.mac.iter().any(|m| app.identifier == m.bundle && app.signer.as_deref() == Some(m.team))
            }
            Packaging::WindowsExe => self
                .windows
                .iter()
                .filter(|w| w.is_at(&app.executable))
                .any(|w| w.signer.is_none_or(|want| app.signer.as_deref().is_some_and(|s| s.starts_with(want)))),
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
            let settings = ["GIT_CONFIG_GLOBAL", "ZDOTDIR"];
            for (name, value) in
                a.env.iter().filter(|(n, v)| Path::new(v).is_absolute() && !settings.contains(&n.as_str()))
            {
                assert!(Path::new(value).starts_with(dir.join("a")), "{}: {name}", adapter.id);
            }
            assert!(adapter.plan(&app, Path::new("relative")).is_err());
        }
    }

    #[test]
    fn ids_are_unique_and_every_app_has_its_words() {
        let ids: std::collections::HashSet<_> = ADAPTERS.iter().chain(OLD_SITES).map(|a| a.id).collect();
        assert_eq!(ids.len(), ADAPTERS.len() + OLD_SITES.len());
        assert!(ADAPTERS.iter().all(|a| !a.sign_in.is_empty() && !a.shared.is_empty()));
        // Without a place to look at, a copy that uses the normal account would count as separate.
        assert!(ADAPTERS.iter().all(|a| !a.proof.is_empty() || a.fixed_folder.is_some() && a.own_home));
        assert!(ADAPTERS.iter().all(|a| !a.mac.is_empty() || !a.windows.is_empty()));
    }

    #[test]
    fn chatgpt_moves_both_of_its_folders() {
        let dir = std::env::temp_dir().join("p");
        let plan = get("chatgpt-desktop").unwrap().plan(&app(Packaging::MacBundle, "", None), &dir).unwrap();
        assert_eq!(value(&plan, "CODEX_HOME").unwrap(), dir.join("h").as_os_str());
        assert_eq!(value(&plan, "CODEX_ELECTRON_USER_DATA_PATH").unwrap(), dir.join("d").as_os_str());
        assert_eq!(plan.proof, vec![dir.join("d"), dir.join("h")]);
    }

    /// Moving the home folder changes a lot, so it is only done where the login needs it.
    #[test]
    fn only_apps_that_need_it_get_a_home_of_their_own() {
        let dir = std::env::temp_dir().join("p");
        for adapter in ADAPTERS {
            let plan = adapter.plan(&app(Packaging::WindowsExe, "", None), &dir).unwrap();
            let expected = adapter.own_home.then(|| dir.join("h").into_os_string());
            assert_eq!(value(&plan, "HOME"), expected.as_ref(), "{}", adapter.id);
            assert_eq!(value(&plan, "USERPROFILE"), expected.as_ref(), "{}", adapter.id);
            let places = dir.join("h/AppData/Roaming");
            assert_eq!(plan.create.contains(&places), adapter.own_home, "{}", adapter.id);
            let google = adapter.id.starts_with("google-antigravity");
            assert_eq!(value(&plan, "SSH_CONNECTION").is_some(), google, "{}", adapter.id);
            assert_eq!(adapter.shared.contains("not approved"), google, "it is said to the person");
        }
        let own: Vec<_> = ADAPTERS.iter().filter(|a| a.own_home).map(|a| a.id).collect();
        let editors = ["google-antigravity-app", "google-antigravity-ide", "kiro", "trae"];
        let others = ["kimi-desktop", "manus-desktop", "grok-bot", "zcode", "qoder"];
        assert!(own.iter().all(|id| editors.contains(id) || others.contains(id)) && own.len() == 9, "{own:?}");
    }

    /// Some take no folder. For them the place that all programs keep their data in is moved.
    #[test]
    fn an_app_with_a_fixed_folder_gets_the_place_around_it() {
        let dir = std::env::temp_dir().join("p");
        let bot = get("grok-bot").unwrap();
        let mac = bot.plan(&app(Packaging::MacBundle, "", None), &dir).unwrap();
        assert_eq!(value(&mac, "CFFIXED_USER_HOME").unwrap(), dir.join("h").as_os_str());
        assert_eq!(mac.proof, [dir.join("h/Library/Application Support/Grok Bot")]);
        assert!(mac.links.iter().all(|(to, at)| to.ends_with("Library/Keychains") && at.starts_with(&dir)));
        let windows = bot.plan(&app(Packaging::WindowsExe, "", None), &dir).unwrap();
        assert_eq!(value(&windows, "APPDATA").unwrap(), dir.join("h/AppData/Roaming").as_os_str());
        assert_eq!(value(&windows, "LOCALAPPDATA").unwrap(), dir.join("h/AppData/Local").as_os_str());
        assert_eq!(windows.proof, [dir.join("h/AppData/Roaming/Grok Bot")]);
        assert!(windows.links.is_empty() && value(&windows, "CFFIXED_USER_HOME").is_none());
        for other in ADAPTERS.iter().filter(|a| a.fixed_folder.is_none()) {
            let plan = other.plan(&app(Packaging::MacBundle, "", None), &dir).unwrap();
            assert!(value(&plan, "CFFIXED_USER_HOME").is_none(), "{}", other.id);
            assert!(plan.links.is_empty() || other.own_home, "{}", other.id);
        }
    }

    #[test]
    fn a_service_opens_in_a_browser_window_with_its_own_folder() {
        let dir = std::env::temp_dir().join("p");
        assert!(ADAPTERS.iter().all(|a| a.web.is_none()), "RunApart is for desktop apps");
        for adapter in OLD_SITES {
            let plan = adapter.plan(&app(Packaging::MacBundle, "com.google.Chrome", None), &dir).unwrap();
            let address = adapter.web.unwrap().address;
            assert!(address.starts_with("https://") && address.is_ascii());
            assert_eq!(plan.args[1], *format!("--app={address}"));
            assert!(plan.env.is_empty());
            for (bundle, team, good) in [
                ("com.google.Chrome", "EQHXZ8M8AV", true),
                ("com.microsoft.edgemac", "UBF8T346G9", true),
                ("com.google.Chrome", "UBF8T346G9", false),
                ("org.example.browser", "EQHXZ8M8AV", false),
            ] {
                assert_eq!(adapter.check_maker(&app(Packaging::MacBundle, bundle, Some(team))).is_ok(), good);
            }
        }
        // Another maker's browser under the name of Chrome.
        let grok = get("web-grok").unwrap();
        let exe = |name: &str, signer| AppIdentity {
            executable: format!("/p/{name}").into(),
            ..app(Packaging::WindowsExe, name, Some(signer))
        };
        assert!(grok.check_maker(&exe("chrome.exe", "Google LLC")).is_ok());
        assert!(grok.check_maker(&exe("msedge.exe", "Microsoft Corporation")).is_ok());
        assert!(grok.check_maker(&exe("chrome.exe", "Microsoft Corporation")).is_err());
    }

    #[test]
    fn links_belong_to_one_app() {
        assert_eq!(of_link("claude://claude.ai/x?code=1").unwrap().id, "claude-desktop");
        assert_eq!(of_link("KIMI-WORK:x").unwrap().id, "kimi-desktop");
        for wrong in ["https://claude.ai", "claude", "", "file:///etc/passwd", "claudex://"] {
            assert!(of_link(wrong).is_none(), "{wrong}");
        }
        let all: Vec<_> = ADAPTERS.iter().flat_map(|a| a.links).collect();
        assert_eq!(all.iter().collect::<std::collections::HashSet<_>>().len(), all.len());
        let code = get("vs-code").unwrap();
        let plan = code.with_link(LaunchPlan::normal(&app(Packaging::WindowsExe, "", None)), "vscode://x");
        assert_eq!(plan.args, ["--open-url", "--", "vscode://x"]);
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
        let exe = |signer| AppIdentity {
            executable: "/x/claude.exe".into(),
            ..app(Packaging::WindowsExe, "claude.exe", Some(signer))
        };
        assert!(claude.check_maker(&exe("Someone")).is_err());
        assert!(claude.check_maker(&exe("Anthropic, PBC")).is_ok());
    }
}
