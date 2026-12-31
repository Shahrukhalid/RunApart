//! Development and automated tests only. RunApart is not released for Linux.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use uuid::Uuid;

use crate::adapter::{Adapter, LaunchPlan};
use crate::error::{Error, Result};
use crate::model::{AppIdentity, Packaging};

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn local_data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(home_dir()?.join(".local/share")))
}

pub fn short_data_dir() -> Option<PathBuf> {
    None
}

pub fn locate(adapter: &Adapter) -> Vec<AppIdentity> {
    find(adapter).into_iter().collect()
}

fn find(adapter: &Adapter) -> Option<AppIdentity> {
    let path = adapter.linux.iter().map(PathBuf::from).find(|p| p.is_file())?;
    let executable = std::fs::canonicalize(&path).ok()?;
    Some(AppIdentity {
        version: "unknown".into(),
        identifier: crate::bundle::file_label(&path),
        signer: None,
        starter: path.clone(),
        path,
        executable,
        packaging: Packaging::LinuxExe,
    })
}

pub fn others() -> Vec<crate::added::Added> {
    Vec::new()
}

pub fn other_at(_app: &Path) -> Option<crate::added::Added> {
    None
}

pub fn spawn(plan: &LaunchPlan) -> Result<Option<u32>> {
    use std::os::unix::process::CommandExt;
    let mut command = Command::new(&plan.program);
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(super::must_not_inherit) {
            command.env_remove(name);
        }
    }
    let mut child = command
        .args(&plan.args)
        .envs(plan.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(Error::io(&plan.program))?;
    let pid = child.id();
    // Reap the process when it ends, so it does not linger as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(Some(pid))
}

pub fn signer(_app: &AppIdentity) -> Option<String> {
    None
}

pub fn signed_by(_app: &Path, _identifier: &str) -> Option<String> {
    None
}

pub fn focus(_pid: u32) -> super::Focus {
    super::Focus::NoWindow
}

pub fn reveal(_folder: &Path) -> Result<()> {
    Err(Error::blocked("Folders can be shown on macOS and Windows."))
}

pub fn ask_to_close(pid: u32) -> bool {
    // SAFETY: plain system call with a process number and a constant.
    unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) == 0 }
}

/// Being asked to quit is enough here, so an app that stays open has a reason.
pub fn has_window(_pid: u32) -> bool {
    true
}

pub fn shows_window(_pid: u32) -> bool {
    true
}

pub fn takes_links(_scheme: &str, _program: &Path) -> super::Taken {
    super::Taken::Others
}

pub fn take_links(_scheme: &str, _program: &Path, _packaged: bool) -> Result<()> {
    Err(Error::blocked("Links are passed on on macOS and Windows."))
}

pub fn return_links(_scheme: &str, _normal: Option<&Path>) -> Result<()> {
    Ok(())
}

pub fn reduce_motion() -> bool {
    false
}

pub fn create_shortcut(_name: &str, _program: &Path, _profile: Uuid, _icon: Option<&Path>) -> Result<PathBuf> {
    Err(Error::blocked("Shortcuts are available on macOS and Windows."))
}

pub fn is_old_shortcut(_link: &Path) -> bool {
    false
}

pub fn save_app_icon(_app: &Path, _to: &Path) -> Option<()> {
    None
}

pub fn app_icon(_path: &Path) -> Option<crate::icon_file::Picture> {
    None
}

/// `None` means that this system has no such setting here.
pub fn opens_at_login() -> Option<bool> {
    None
}

pub fn set_open_at_login(_program: &Path, _on: bool) -> Result<()> {
    Err(Error::blocked("Opening at login is available on macOS and Windows."))
}
