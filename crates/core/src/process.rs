//! Finds which running program belongs to which account, by the folder named in its own command
//! line. Process numbers alone are never trusted, because systems reuse them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::adapter::LaunchPlan;
use crate::error::{Error, Result};
use crate::platform;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub start: u64,
    pub exe: Option<PathBuf>,
    pub args: Vec<OsString>,
}

/// Remembered after a launch, to notice a survivor whose command line cannot be read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub pid: u32,
    pub start: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunState {
    Stopped,
    Running(u32),
    /// Something may be using the account's folder. Nothing destructive is allowed.
    Unknown(String),
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    procs: Vec<Proc>,
}

impl Table {
    /// A scan that fails is an error, never an empty list: "nothing is running" must be known.
    pub fn scan() -> Result<Self> {
        let failed = || Error::launch("The list of running programs could not be read. Try again.");
        let mut system = System::new().map_err(|_| failed())?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always).with_exe(UpdateKind::Always).without_tasks(),
        );
        let own = std::process::id();
        let procs: Vec<Proc> = system
            .processes()
            .values()
            .filter(|p| !matches!(p.status(), sysinfo::ProcessStatus::Zombie | sysinfo::ProcessStatus::Dead))
            .map(|p| Proc {
                pid: p.pid().as_u32(),
                start: p.start_time(),
                exe: p.exe().map(Path::to_owned),
                args: p.cmd().to_vec(),
            })
            .collect();
        if !procs.iter().any(|p| p.pid == own) {
            return Err(failed());
        }
        Ok(Self { procs })
    }

    #[cfg(test)]
    pub fn from_procs(procs: Vec<Proc>) -> Self {
        Self { procs }
    }

    /// The main process that was told to use exactly this folder.
    pub fn owner_of(&self, data_dir: &Path) -> Option<&Proc> {
        self.procs.iter().filter(|p| is_main(p) && uses_dir(p, data_dir)).min_by_key(|p| (p.start, p.pid))
    }

    /// Main processes of an app, whatever folder they use.
    pub fn of_app(&self, executable: &Path) -> Vec<&Proc> {
        self.procs.iter().filter(|p| p.exe.as_deref().is_some_and(|e| same_path(e, executable)) && is_main(p)).collect()
    }

    pub fn by_pid(&self, pid: u32) -> Option<&Proc> {
        self.procs.iter().find(|p| p.pid == pid)
    }

    fn alive(&self, record: &RunRecord) -> bool {
        self.procs.iter().any(|p| p.pid == record.pid && p.start == record.start)
    }

    pub fn state(&self, data_dir: &Path, record: Option<&RunRecord>) -> RunState {
        if let Some(owner) = self.owner_of(data_dir) {
            return RunState::Running(owner.pid);
        }
        if record.is_some_and(|r| self.alive(r)) {
            return RunState::Unknown(
                "A program started for this copy is still running, but it cannot be confirmed.".into(),
            );
        }
        // A helper can outlive the main window and still hold files.
        if self.procs.iter().any(|p| mentions_dir(p, data_dir)) {
            return RunState::Unknown("A background helper is still using this copy. Wait a moment.".into());
        }
        RunState::Stopped
    }
}

/// Browser and Electron helpers carry `--type=`; the window owner does not.
fn is_main(p: &Proc) -> bool {
    !p.args.iter().any(|a| {
        a.as_encoded_bytes().starts_with(b"--type=") || a.as_encoded_bytes().windows(8).any(|w| w == b" --type=")
    })
}

fn uses_dir(p: &Proc, dir: &Path) -> bool {
    const FLAG: &str = "--user-data-dir";
    p.args.iter().enumerate().any(|(i, arg)| {
        if arg == FLAG {
            return p.args.get(i + 1).is_some_and(|v| same_path(Path::new(v), dir));
        }
        arg.to_str()
            .and_then(|a| a.strip_prefix(FLAG))
            .and_then(|a| a.strip_prefix('='))
            .is_some_and(|v| same_path(Path::new(v), dir))
    })
}

fn mentions_dir(p: &Proc, dir: &Path) -> bool {
    let Some(dir) = dir.to_str() else {
        return false;
    };
    p.args.iter().any(|a| {
        a.to_str().is_some_and(|a| {
            if cfg!(windows) { a.to_lowercase().contains(&dir.to_lowercase()) } else { a.contains(dir) }
        })
    })
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        let fold = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
        fold(a) == fold(b)
    } else {
        a == b
    }
}

/// Starts a plan and waits until its own process is up and stays up.
///
/// An app that hands the request to a copy that is already open disappears again, so a process
/// that merely appeared does not count.
pub fn start(plan: &LaunchPlan, settle: Duration) -> Result<Proc> {
    for dir in &plan.create {
        crate::paths::create_private(dir)?;
    }
    link_home(&plan.links)?;
    let spawned = platform::spawn(plan)?;
    let begin = Instant::now();
    let mut seen: Option<(Proc, Instant)> = None;
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let table = Table::scan()?;
        match (table.owner_of(&plan.data_dir).cloned(), &seen) {
            (Some(owner), Some((first, since))) if first.pid == owner.pid => {
                let used = !plan.proof.iter().any(|dir| is_empty(dir));
                if since.elapsed() >= settle && used {
                    return Ok(owner);
                }
                if since.elapsed() >= settle + Duration::from_secs(25) {
                    stop_ours(&owner, Duration::from_secs(5));
                    return Err(Error::launch(
                        "The app opened but did not use its own folder, so RunApart closed it again. This version may have changed how it works. Your normal app was not touched.",
                    ));
                }
            }
            (Some(owner), _) => seen = Some((owner, Instant::now())),
            (None, Some(_)) if begin.elapsed() > Duration::from_secs(6) => {
                return Err(Error::launch(
                    "The app closed again right away. It probably passed the request to a copy that was already open.",
                ));
            }
            (None, None)
                if begin.elapsed() > Duration::from_secs(8)
                    && spawned.is_some_and(|pid| !table.procs.iter().any(|p| p.pid == pid)) =>
            {
                return Err(Error::launch("The app closed again before its window appeared. Nothing was changed."));
            }
            (None, None) if begin.elapsed() > Duration::from_secs(30) => {
                // The program is there but ignores the folder it was given.
                if let Some(stray) = table.procs.iter().find(|p| Some(p.pid) == spawned) {
                    stop_ours(stray, Duration::from_secs(5));
                }
                return Err(Error::launch(if spawned.is_some() {
                    "The app did not start with its own folder. Nothing was changed."
                } else {
                    "The app did not start in time. If the system asks whether to open it, answer that first and try again."
                }));
            }
            _ => {}
        }
    }
}

/// A private home folder still needs a few things from the real one. A link that exists stays.
fn link_home(links: &[(PathBuf, PathBuf)]) -> Result<()> {
    for (real, link) in links {
        if platform::exists(link) {
            continue;
        }
        if let Some(parent) = link.parent() {
            std::fs::create_dir_all(parent).map_err(Error::io(parent))?;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(real, link).map_err(Error::io(link))?;
        #[cfg(not(unix))]
        let _ = real;
    }
    Ok(())
}

fn is_empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).map_or(true, |mut d| d.next().is_none())
}

pub fn wait_gone(proc: &Proc, limit: Duration) -> bool {
    let begin = Instant::now();
    loop {
        let record = RunRecord { pid: proc.pid, start: proc.start };
        if Table::scan().is_ok_and(|table| !table.alive(&record)) {
            return true;
        }
        if begin.elapsed() > limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Closes a copy that ignored its folder right after the start. Asks first; ends it only if it does
/// not react. Never used on a working copy: people close their own windows.
pub fn stop_ours(proc: &Proc, patience: Duration) {
    platform::ask_to_close(proc.pid);
    if wait_gone(proc, patience) {
        return;
    }
    let Ok(mut system) = System::new() else {
        return;
    };
    let pid = sysinfo::Pid::from_u32(proc.pid);
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    if let Some(p) = system.process(pid).filter(|p| p.start_time() == proc.start) {
        p.kill();
    }
    wait_gone(proc, Duration::from_secs(5));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, start: u64, args: &[&str]) -> Proc {
        Proc { pid, start, exe: Some("/app/chrome".into()), args: args.iter().map(Into::into).collect() }
    }

    #[test]
    fn matches_only_the_exact_folder_and_the_main_process() {
        let table = Table::from_procs(vec![
            proc(10, 5, &["chrome", "--user-data-dir=/data/p/aaa/d", "https://x"]),
            proc(11, 6, &["chrome", "--type=renderer", "--user-data-dir=/data/p/aaa/d"]),
            proc(12, 6, &["chrome --type=gpu-process --user-data-dir=/data/p/bbb/d"]),
            proc(13, 6, &["chrome", "--user-data-dir", "/data/p/ccc/d"]),
            proc(14, 6, &["chrome"]),
        ]);
        let state = |d: &str| table.state(Path::new(d), None);
        assert_eq!(state("/data/p/aaa/d"), RunState::Running(10));
        assert_eq!(state("/data/p/ccc/d"), RunState::Running(13));
        assert!(matches!(state("/data/p/bbb/d"), RunState::Unknown(_)));
        assert_eq!(state("/data/p/zzz/d"), RunState::Stopped);
        assert_eq!(table.of_app(Path::new("/app/chrome")).len(), 3);
    }

    #[test]
    fn a_reused_process_number_is_not_our_app() {
        let table = Table::from_procs(vec![proc(10, 900, &["something-else"])]);
        let dir = Path::new("/data/p/aaa/d");
        assert_eq!(table.state(dir, Some(&RunRecord { pid: 10, start: 5 })), RunState::Stopped);
        assert!(matches!(table.state(dir, Some(&RunRecord { pid: 10, start: 900 })), RunState::Unknown(_)));
    }
}
