//! The few things each system does its own way.

use std::path::Path;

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
    app_icon, ask_to_close, create_shortcut, focus, has_window, home_dir, is_old_shortcut, local_data_dir, locate,
    opens_at_login, other_at, others, reduce_motion, return_links, reveal, save_app_icon, set_open_at_login,
    short_data_dir, shows_window, signed_by, signer, spawn, take_links, takes_links,
};

/// Who gets the links of an app at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// RunApart, which asks which copy they are for.
    Ours,
    /// Windows asks the person the next time, and RunApart is one of the answers.
    Asks,
    Others,
}

/// What came of the wish to see a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Shown,
    /// It runs, but has no window at the moment.
    NoWindow,
    /// It has a window, and the system did not bring it forward.
    Refused,
}

#[cfg(windows)]
pub use imp::{
    INSTALLED_ENTRY, choose_for_links, colour_title, is_from_store, is_installed_in, known_folder, note_version,
    own_program, return_all_links, tell_windows, windows_build, write_link,
};
#[cfg(target_os = "macos")]
pub use imp::{
    behind_content, clear_desktop, is_unopened, on_links, profile_of_shortcut, reduce_transparency, send_link,
    shortcut_target,
};

/// Whether this is the edition from the Microsoft Store. Windows keeps that one up to date, and moves
/// what it writes to some places.
#[cfg(not(windows))]
pub fn is_from_store() -> bool {
    false
}

/// The page of the system where links are given to the edition from the Store.
#[cfg(not(windows))]
pub fn choose_for_links() -> crate::Result<()> {
    Err(crate::Error::blocked("Only the edition from the Microsoft Store has this page."))
}

/// This program, by a way that stays the same after an update.
#[cfg(not(windows))]
pub fn own_program() -> std::io::Result<std::path::PathBuf> {
    std::env::current_exe()
}

pub fn os_and_arch() -> (&'static str, &'static str) {
    (std::env::consts::OS, std::env::consts::ARCH)
}

/// Asked for often and does not change while RunApart runs.
pub fn os_version() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_owned()))
}

/// Memory that programs can still get, in bytes, and what this computer has.
pub fn memory() -> Option<(u64, u64)> {
    let mut system = sysinfo::System::new().ok()?;
    system.refresh_memory();
    let (free, all) = (system.available_memory(), system.total_memory());
    (free > 0 && all > 0).then_some((free, all))
}

/// Names of variables a copy must not inherit: another account's folder, keys that would silently
/// decide which account is used, and switches that change how these apps start.
pub fn must_not_inherit(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    const PREFIXES: [&str; 15] = [
        "COPILOT_",
        "CLAUDE",
        "ANTHROPIC_",
        "CODEX_",
        "OPENAI_",
        "GEMINI_",
        "ANTIGRAVITY_",
        "CURSOR_",
        "VSCODE_",
        "ELECTRON_",
        "KIMI_",
        "DSH_",
        "DEEPSEEK_",
        "GROK_",
        "XAI_",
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
