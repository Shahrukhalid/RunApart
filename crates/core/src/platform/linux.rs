//! Development and automated tests only. RunApart is not released for Linux.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use uuid::Uuid;

use super::InstalledApp;
use crate::adapter::{Adapter, LaunchPlan};
use crate::error::{Error, Result};
use crate::model::{AppIdentity, Packaging};

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn local_data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(home()?.join(".local/share")))
}

pub fn normal_data_dir(adapter: &Adapter) -> Option<PathBuf> {
    (!adapter.normal_data.1.is_empty()).then(|| home().map(|h| h.join(".config").join(adapter.normal_data.1)))?
}

pub fn find_installed(adapter: &Adapter) -> Option<PathBuf> {
    adapter.linux.iter().map(PathBuf::from).find(|p| p.is_file())
}

pub fn installed_apps() -> Vec<InstalledApp> {
    crate::adapter::ADAPTERS
        .iter()
        .filter_map(|a| Some(InstalledApp { name: a.name.into(), path: find_installed(a)? }))
        .collect()
}

pub fn inspect(path: &Path) -> Result<AppIdentity> {
    let meta = std::fs::metadata(path).map_err(Error::io(path))?;
    if !meta.is_file() {
        return Err(Error::invalid(format!("{} is not a program.", path.display())));
    }
    let name = crate::bundle::file_label(path);
    // No version information exists in the file, so its date stands in for one.
    let stamp =
        meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    Ok(AppIdentity {
        identifier: name.clone(),
        name,
        version: format!("build {stamp}-{}", meta.len()),
        signer: None,
        path: path.to_owned(),
        executable: std::fs::canonicalize(path).map_err(Error::io(path))?,
        packaging: Packaging::LinuxExe,
    })
}

pub fn managed_data_folder(_adapter: &Adapter) -> Option<String> {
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

pub fn focus(_pid: u32) -> bool {
    false
}

pub fn ask_to_close(pid: u32) -> bool {
    // SAFETY: plain system call with a process number and a constant.
    unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) == 0 }
}

pub fn reduce_motion() -> bool {
    false
}

pub fn create_shortcut(_name: &str, _program: &Path, _profile: Uuid) -> Result<PathBuf> {
    Err(Error::blocked("Shortcuts are available on macOS and Windows."))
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
