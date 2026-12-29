//! The few things each system does its own way.

use std::path::{Path, PathBuf};

use crate::adapter::Adapter;
use crate::error::Result;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as imp;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;

#[cfg(not(any(target_os = "macos", windows)))]
mod linux;
#[cfg(not(any(target_os = "macos", windows)))]
use linux as imp;

pub use imp::{
    app_icon, ask_to_close, create_shortcut, find_installed, focus, inspect, installed_apps, local_data_dir,
    managed_data_folder, normal_data_dir, opens_at_login, reduce_motion, set_open_at_login, spawn,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    pub path: PathBuf,
}

pub fn os_and_arch() -> (&'static str, &'static str) {
    (std::env::consts::OS, std::env::consts::ARCH)
}

pub fn os_version() -> String {
    sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_owned())
}

/// Names of variables a child must not inherit: another profile's folder, provider keys that would
/// silently decide which account is used, and switches that change how Electron apps start.
pub fn must_not_inherit(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    const PREFIXES: [&str; 11] = [
        "CLAUDE",
        "ANTHROPIC_",
        "CODEX_",
        "OPENAI_",
        "KIMI_",
        "MOONSHOT_",
        "DEEPSEEK_",
        "GEMINI_",
        "CURSOR_",
        "VSCODE_",
        "ELECTRON_",
    ];
    const EXACT: [&str; 5] = ["CHROME_USER_DATA_DIR", "NODE_OPTIONS", "GOOGLE_API_KEY", "GITHUB_TOKEN", "GH_TOKEN"];
    PREFIXES.iter().any(|p| name.starts_with(p)) || EXACT.contains(&name.as_str())
}

/// Shortcut file names must be valid on both systems.
pub fn safe_file_name(text: &str) -> String {
    let cleaned: String =
        text.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = cleaned.trim_matches(['.', ' ']);
    let stem = cleaned.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if cleaned.is_empty() || reserved { format!("Profile {cleaned}").trim().to_owned() } else { cleaned.to_owned() }
}

/// Existing usual locations of an adapter's app, for one that was not chosen by hand.
pub fn find_and_inspect(adapter: &Adapter) -> Option<Result<crate::model::AppIdentity>> {
    find_installed(adapter).map(|path| inspect(&path))
}

pub fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_account_deciding_variables_only() {
        for name in
            ["CLAUDE_CONFIG_DIR", "anthropic_api_key", "ELECTRON_RUN_AS_NODE", "VSCODE_PORTABLE", "NODE_OPTIONS"]
        {
            assert!(must_not_inherit(name), "{name}");
        }
        for name in ["PATH", "HOME", "HTTPS_PROXY", "LANG", "APPDATA", "SSL_CERT_FILE"] {
            assert!(!must_not_inherit(name), "{name}");
        }
    }

    #[test]
    fn shortcut_names_are_valid_everywhere() {
        assert_eq!(safe_file_name("Client A/B: \"x\"?"), "Client A B x");
        assert_eq!(safe_file_name("..."), "Profile");
        assert_eq!(safe_file_name("con"), "Profile con");
        assert_eq!(safe_file_name("LPT1.txt"), "Profile LPT1.txt");
        assert_eq!(safe_file_name("ذاتی"), "ذاتی");
    }
}
