//! Finds which running program belongs to which account, by the folder named in its own command
//! line. Process numbers alone are never trusted, because systems reuse them.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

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

/// Remembered after a launch, to recognise that very process again.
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
    /// Which process started which: child, parent.
    parents: HashMap<u32, u32>,
    /// Copies of apps that write a name over what they were started with. See [`Table::knows`].
    renamed: HashSet<u32>,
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
        let parent = |p: &sysinfo::Process| Some((p.pid().as_u32(), p.parent()?.as_u32()));
        let parents = system.processes().values().filter_map(parent).collect();
        Ok(Self { procs, parents, renamed: HashSet::new() })
    }

    #[cfg(test)]
    pub fn from_procs(procs: Vec<Proc>) -> Self {
        Self { procs, ..Self::default() }
    }

    /// The main processes that were told to use exactly this folder. One, if all is well. What such
    /// a process starts itself and gives the same folder is a part of it.
    fn owners_of(&self, data_dir: &Path) -> Vec<&Proc> {
        let all: Vec<&Proc> = self.procs.iter().filter(|p| is_main(p) && uses_dir(p, data_dir)).collect();
        let is_part = |p: &Proc| self.above(p).any(|above| all.iter().any(|a| a.pid == above.pid));
        all.iter().copied().filter(|p| !is_part(p)).collect()
    }

    /// What started a process, what started that, and so on.
    fn above<'a>(&'a self, p: &'a Proc) -> impl Iterator<Item = &'a Proc> {
        std::iter::successors(Some(p), |child| {
            let parent = self.by_pid(*self.parents.get(&child.pid)?)?;
            // An older number that was given out again is not the parent.
            (parent.start <= child.start && parent.pid != child.pid).then_some(parent)
        })
        .skip(1)
        .take(16)
    }

    /// Notes the process that was started for a copy of an app that hides how it was started, if it
    /// is still the same one. Answers whether it is.
    pub fn knows(&mut self, record: &RunRecord, programs: &[PathBuf]) -> bool {
        let same = self.by_pid(record.pid).is_some_and(|p| {
            p.start == record.start && p.exe.as_deref().is_some_and(|exe| programs.iter().any(|x| same_path(x, exe)))
        });
        if same {
            self.renamed.insert(record.pid);
        }
        same
    }

    pub fn is_renamed(&self, record: &RunRecord) -> bool {
        self.renamed.contains(&record.pid)
    }

    /// Main processes of an app, whatever folder they use.
    pub fn of_app(&self, executable: &Path) -> Vec<&Proc> {
        self.procs.iter().filter(|p| p.exe.as_deref().is_some_and(|e| same_path(e, executable)) && is_main(p)).collect()
    }

    pub fn by_pid(&self, pid: u32) -> Option<&Proc> {
        self.procs.iter().find(|p| p.pid == pid)
    }

    /// A copy counts as open only if folder, program and number fit together. `programs` are the
    /// places the app may run from: where it is installed, and where this copy was started from.
    /// Anything that leaves a doubt is `Unknown`, so nothing is shown, closed or removed by mistake.
    pub fn state_of(&self, data_dir: &Path, record: Option<&RunRecord>, programs: &[PathBuf]) -> RunState {
        let started_by_us = |p: &Proc| record.is_some_and(|r| r.pid == p.pid && r.start == p.start);
        match self.owners_of(data_dir).as_slice() {
            [one] => match &one.exe {
                Some(exe) if programs.iter().any(|p| same_path(p, exe)) => RunState::Running(one.pid),
                None if started_by_us(one) => RunState::Running(one.pid),
                _ => RunState::Unknown("A program that RunApart does not know is using this copy's folder.".into()),
            },
            [] if self.procs.iter().any(started_by_us) => RunState::Unknown(
                "A program started for this copy is still running, but it cannot be confirmed.".into(),
            ),
            // A helper can outlive the main window and still hold files.
            [] if self.procs.iter().any(|p| mentions_dir(p, data_dir)) => {
                RunState::Unknown("A background helper is still using this copy. Wait a moment.".into())
            }
            [] => RunState::Stopped,
            _ => RunState::Unknown(
                "More than one program is using this copy's folder. Close the one you do not need in its own window."
                    .into(),
            ),
        }
    }

    /// Whether the app itself is gone and at most helpers of it are left. The person has closed the
    /// copy then, and it can be opened again. Its folder may still be in use.
    pub fn app_is_gone(&self, data_dir: &Path, record: Option<&RunRecord>) -> bool {
        let started_by_us = |p: &Proc| record.is_some_and(|r| r.pid == p.pid && r.start == p.start);
        self.owners_of(data_dir).is_empty() && !self.procs.iter().any(started_by_us)
    }

    /// What a closed copy left running: programs that name its folder or lie in it, and that come
    /// from there or from the app itself. Nothing at all when anything else is involved.
    pub fn left_behind(&self, folder: &Path, record: Option<&RunRecord>, app: &[PathBuf]) -> Vec<Proc> {
        let started_by_us = |p: &Proc| record.is_some_and(|r| r.pid == p.pid && r.start == p.start);
        let from = |p: &Proc, place: &Path| p.exe.as_deref().is_some_and(|exe| lies_in(exe, place));
        let using = |p: &&Proc| mentions_dir(p, folder) || from(p, folder);
        let all: Vec<&Proc> = self.procs.iter().filter(using).collect();
        let harmless = |p: &&Proc| {
            let known = from(p, folder) || app.iter().any(|place| from(p, place));
            known && !started_by_us(p) && !(is_main(p) && given_dirs(p).next().is_some())
        };
        if all.iter().all(harmless) { all.into_iter().cloned().collect() } else { Vec::new() }
    }

    /// For tests that are not about which program it is.
    #[cfg(test)]
    pub fn state(&self, data_dir: &Path, record: Option<&RunRecord>) -> RunState {
        let programs: Vec<PathBuf> = self.procs.iter().filter_map(|p| p.exe.clone()).collect();
        self.state_of(data_dir, record, &programs)
    }

    /// Whether a copy started this process, directly or through others. Editors run parts of
    /// themselves as programs of their own, which do not name the copy's folder.
    fn belongs_to_a_copy(&self, p: &Proc, ours: impl Fn(&Path) -> bool) -> bool {
        self.above(p).any(|above| self.renamed.contains(&above.pid) || given_dirs(above).any(&ours))
    }

    /// Main processes of an app that belong to none of the folders in `ours`. An unreadable command
    /// line is a doubt, not a no.
    pub fn original(&self, executable: &Path, ours: impl Fn(&Path) -> bool) -> RunState {
        let mut unclear = false;
        for p in self.of_app(executable).into_iter().filter(|p| !self.renamed.contains(&p.pid)) {
            if p.args.is_empty() {
                unclear = true;
            } else if !given_dirs(p).any(&ours) && !self.belongs_to_a_copy(p, &ours) {
                return RunState::Running(p.pid);
            }
        }
        if unclear { RunState::Unknown("It cannot be seen which folder it uses.".into()) } else { RunState::Stopped }
    }
}

/// Browser and Electron helpers carry `--type=`; the window owner does not.
fn is_main(p: &Proc) -> bool {
    !p.args.iter().any(|a| {
        a.as_encoded_bytes().starts_with(b"--type=") || a.as_encoded_bytes().windows(8).any(|w| w == b" --type=")
    })
}

/// The folders a process was told to keep its data in.
fn given_dirs(p: &Proc) -> impl Iterator<Item = &Path> {
    const FLAG: &str = "--user-data-dir";
    p.args.iter().enumerate().filter_map(|(i, arg)| {
        if arg == FLAG {
            return p.args.get(i + 1).map(Path::new);
        }
        arg.to_str()?.strip_prefix(FLAG)?.strip_prefix('=').map(Path::new)
    })
}

fn uses_dir(p: &Proc, dir: &Path) -> bool {
    given_dirs(p).any(|given| same_path(given, dir))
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

fn lies_in(file: &Path, folder: &Path) -> bool {
    file.ancestors().skip(1).any(|above| same_path(above, folder))
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        let fold = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
        fold(a) == fold(b)
    } else {
        a == b
    }
}

/// A process that RunApart started, and whether it was seen writing to every folder it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    pub pid: u32,
    pub start: u64,
    pub exe: Option<PathBuf>,
    pub kept: bool,
}

impl Started {
    fn of(proc: &Proc, kept: bool) -> Self {
        Self { pid: proc.pid, start: proc.start, exe: proc.exe.clone(), kept }
    }
}

/// How long an app may take to write to its folders for the first time.
const WRITING: Duration = Duration::from_secs(25);

/// Starts a plan and waits until its own process is up, stays up and writes to its folders.
///
/// Only what changes after the start counts. Files from an earlier session prove nothing: an app
/// that ignores its folder leaves them as they are.
pub fn start(plan: &LaunchPlan, settle: Duration) -> Result<Started> {
    for dir in &plan.create {
        crate::paths::create_private(dir)?;
    }
    for (target, link) in &plan.links {
        crate::paths::make_link(target, link)?;
    }
    let before: Vec<Traces> = plan.proof.iter().map(|dir| traces(dir)).collect();
    let was_used = before.iter().any(|t| !t.is_empty());
    let spawned = platform::spawn(plan)?;
    let begin = Instant::now();
    let mut seen: Option<(Proc, Instant)> = None;
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let table = Table::scan()?;
        let mut owners: Vec<Proc> = table.owners_of(&plan.data_dir).into_iter().cloned().collect();
        let is_app = |p: &Proc| p.exe.as_deref().is_some_and(|exe| same_path(exe, &plan.executable));
        let known = |p: &Proc| Some(p.pid) == spawned || is_app(p);
        if plan.renames_itself && owners.is_empty() {
            // It cannot be told by its folder any more, but it is the one that was started here.
            owners.extend(spawned.and_then(|pid| table.by_pid(pid)).filter(|p| is_app(p)).cloned());
        }
        match (owners.as_slice(), &seen) {
            ([owner], Some((first, since))) if first.pid == owner.pid && first.start == owner.start => {
                if since.elapsed() < settle {
                    continue;
                }
                if plan.proof.iter().zip(&before).all(|(dir, before)| changed(before, &traces(dir))) {
                    return Ok(Started::of(owner, true));
                }
                if since.elapsed() < settle + WRITING {
                    continue;
                }
                if was_used {
                    // Perhaps it had nothing to write. There may be work in it, so it stays open and
                    // the person is told.
                    return Ok(Started::of(owner, false));
                }
                let gone = stop_ours(owner, Duration::from_secs(5));
                return Err(Error::NotSeparate(format!(
                    "The app opened but did not use its own folder, so {}. This version may have changed how it works. Your normal app was not touched.",
                    if gone { "RunApart closed it again" } else { "please close its new window yourself" }
                )));
            }
            ([owner], _) if known(owner) => seen = Some((owner.clone(), Instant::now())),
            ([_], _) if begin.elapsed() > Duration::from_secs(10) => {
                return Err(Error::launch("Another program is using this copy's folder. Nothing was changed."));
            }
            ([_, _, ..], _) if begin.elapsed() > Duration::from_secs(30) => {
                return Err(Error::launch(
                    "Two programs are using this copy's folder. Close the one you do not need in its own window.",
                ));
            }
            ([], Some(_)) if begin.elapsed() > Duration::from_secs(6) => {
                return Err(Error::launch(
                    "The app closed again right away. It probably passed the request to a copy that was already open.",
                ));
            }
            ([], None)
                if begin.elapsed() > Duration::from_secs(8)
                    && spawned.is_some_and(|pid| !table.procs.iter().any(|p| p.pid == pid)) =>
            {
                return Err(Error::launch("The app closed again before its window appeared. Nothing was changed."));
            }
            ([], None) if begin.elapsed() > Duration::from_secs(30) => {
                // The program is there but ignores the folder it was given.
                if let Some(stray) = table.procs.iter().find(|p| Some(p.pid) == spawned) {
                    stop_ours(stray, Duration::from_secs(5));
                }
                return Err(if spawned.is_some() {
                    Error::NotSeparate("The app did not start with its own folder. Nothing was changed.".into())
                } else {
                    Error::launch(
                        "The app did not start in time. If the system asks whether to open it, answer that first and try again.",
                    )
                });
            }
            _ => {}
        }
    }
}

/// What came of asking an open app for its window by starting it once more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The new process passed the request on and went away.
    HandedOver,
    /// It stayed. It was certainly the one started here, so it was closed again.
    ClosedAgain,
    /// Something new is there that RunApart cannot prove to have started. It is left alone.
    Unclear,
}

/// A process, by the two numbers that no other one shares.
type Who = (u32, u64);

/// Judges the programs that turned up since `before`. `ours` is the one that was just started, as
/// it was first seen. Being new is not enough to be ours: somebody may have opened the app at the
/// same moment.
fn newcomers(before: &HashSet<Who>, now: &[Who], ours: Option<Who>) -> (Option<Who>, bool) {
    let mut own = None;
    let mut others = false;
    for who in now.iter().filter(|w| !before.contains(w)) {
        if Some(*who) == ours { own = Some(*who) } else { others = true }
    }
    (own, others)
}

/// Asks an app that is open on this folder to show its window, by starting it there once more. It
/// passes the request on and goes away. If it does not, it is closed again, but only if it is
/// certainly the process that was started here: nothing can be lost in that one yet.
pub fn ask_again(plan: &LaunchPlan) -> Result<Asked> {
    let before: HashSet<Who> = Table::scan()?.procs.iter().map(|p| (p.pid, p.start)).collect();
    let spawned = platform::spawn(plan)?;
    let begin = Instant::now();
    let mut appeared = false;
    let mut ours: Option<Who> = None;
    // The normal app has no folder of its own in its command line.
    let normal = plan.data_dir.as_os_str().is_empty();
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let table = Table::scan()?;
        // Noted once, so a number that is given out again later does not count.
        ours = ours.or_else(|| {
            let p = table.by_pid(spawned?)?;
            (!before.contains(&(p.pid, p.start))).then_some((p.pid, p.start))
        });
        let all = if normal { table.of_app(&plan.executable) } else { table.owners_of(&plan.data_dir) };
        let now: Vec<Who> =
            all.iter().filter(|p| !normal || given_dirs(p).next().is_none()).map(|p| (p.pid, p.start)).collect();
        let (own, others) = newcomers(&before, &now, ours);
        let long = begin.elapsed() > Duration::from_secs(8);
        match (own, others) {
            (Some((pid, _)), _) if long => {
                let gone = table.by_pid(pid).is_none_or(|p| stop_ours(p, Duration::from_secs(3)));
                return Ok(if gone && !others { Asked::ClosedAgain } else { Asked::Unclear });
            }
            (None, true) if long => return Ok(Asked::Unclear),
            (None, false) if appeared || begin.elapsed() > Duration::from_secs(3) => return Ok(Asked::HandedOver),
            (None, false) => {}
            _ => appeared = true,
        }
    }
}

/// What lies in a folder and when it last changed, down to three levels.
type Traces = HashMap<PathBuf, (Option<SystemTime>, u64)>;

fn traces(dir: &Path) -> Traces {
    const DEPTH: usize = 3;
    const MOST: usize = 4000;
    let mut found = Traces::new();
    let mut level = vec![dir.to_owned()];
    for _ in 0..DEPTH {
        let mut next = Vec::new();
        for entry in level.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()) {
            // Links are looked at, not followed.
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
            if found.len() >= MOST {
                return found;
            }
            if meta.is_dir() && !crate::paths::is_link(&meta) {
                next.push(entry.path());
            }
            found.insert(entry.path(), (meta.modified().ok(), meta.len()));
        }
        level = next;
    }
    found
}

fn changed(before: &Traces, now: &Traces) -> bool {
    now.iter().any(|(path, state)| before.get(path) != Some(state))
}

/// Waits until one of these programs ends, at most this long. It asks only about them, so it can do
/// so often. Answers whether one has ended.
pub fn wait_for_an_end(pids: &[u32], limit: Duration) -> bool {
    let begin = Instant::now();
    let pids: Vec<_> = pids.iter().map(|pid| sysinfo::Pid::from_u32(*pid)).collect();
    let mut system = if pids.is_empty() { None } else { System::new().ok() };
    while begin.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(700).min(limit));
        if let Some(system) = &mut system {
            system.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), true, ProcessRefreshKind::nothing());
            let over = |p: &sysinfo::Process| {
                matches!(p.status(), sysinfo::ProcessStatus::Zombie | sysinfo::ProcessStatus::Dead)
            };
            if pids.iter().any(|pid| system.process(*pid).is_none_or(over)) {
                return true;
            }
        }
    }
    false
}

/// Looks only at this one process, which is much cheaper than reading all of them.
fn is_alive(system: &mut System, proc: &Proc) -> bool {
    let pid = sysinfo::Pid::from_u32(proc.pid);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    system.process(pid).is_some_and(|p| {
        p.start_time() == proc.start
            && !matches!(p.status(), sysinfo::ProcessStatus::Zombie | sysinfo::ProcessStatus::Dead)
    })
}

pub fn wait_gone(proc: &Proc, limit: Duration) -> bool {
    let begin = Instant::now();
    let Ok(mut system) = System::new() else { return false };
    while is_alive(&mut system, proc) {
        if begin.elapsed() > limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

/// Asks a process to quit and ends it if it does not. Returns whether it is gone. Only used where
/// nothing can be lost, right after a start, and when the person confirmed it.
pub fn stop_ours(proc: &Proc, patience: Duration) -> bool {
    platform::ask_to_close(proc.pid);
    if wait_gone(proc, patience) {
        return true;
    }
    let Ok(mut system) = System::new() else { return false };
    if is_alive(&mut system, proc)
        && let Some(p) = system.process(sysinfo::Pid::from_u32(proc.pid))
    {
        p.kill();
    }
    wait_gone(proc, Duration::from_secs(5))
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

    const DIR: &str = "/data/p/aaa/d";
    fn main_on(pid: u32, start: u64, exe: &str) -> Proc {
        Proc { exe: Some(exe.into()), ..proc(pid, start, &["app", "--user-data-dir=/data/p/aaa/d"]) }
    }

    /// Seen with Trae on a Mac.
    #[test]
    fn what_a_copy_starts_on_its_own_folder_is_a_part_of_it() {
        let dir = Path::new(DIR);
        let mut table =
            Table::from_procs(vec![main_on(8, 10, "/app/x"), main_on(9, 11, "/app/helper"), proc(7, 11, &["sh"])]);
        let state = |table: &Table| table.state_of(dir, None, &["/app/x".into()]);
        assert!(matches!(state(&table), RunState::Unknown(_)), "nobody knows where it came from");
        table.parents = [(9, 7), (7, 8)].into();
        assert_eq!(state(&table), RunState::Running(8));
        table.procs[0].start = 12;
        assert!(matches!(state(&table), RunState::Unknown(_)), "the number was given out again");
    }

    /// Seen with ZCode on a Mac.
    #[test]
    fn a_copy_that_renamed_itself_is_known_by_its_number_and_start() {
        let app: [PathBuf; 1] = ["/app/chrome".into()];
        let ours = |p: &Path| p.starts_with("/data/p");
        let mut table = Table::from_procs(vec![proc(8, 10, &["Name"]), proc(9, 11, &["Name", "worker"])]);
        table.parents = [(9, 8)].into();
        assert_eq!(table.original(&app[0], ours), RunState::Running(8));
        for (record, programs) in [
            (RunRecord { pid: 8, start: 9 }, &app[..]),
            (RunRecord { pid: 7, start: 10 }, &app[..]),
            (RunRecord { pid: 8, start: 10 }, &["/app/other".into()][..]),
        ] {
            assert!(!table.knows(&record, programs) && !table.is_renamed(&record));
        }
        let record = RunRecord { pid: 8, start: 10 };
        assert!(table.knows(&record, &app) && table.is_renamed(&record));
        assert_eq!(table.original(&app[0], ours), RunState::Stopped, "neither it nor what it started");
    }

    #[test]
    fn two_programs_on_one_folder_are_never_guessed_between() {
        let dir = Path::new(DIR);
        let two = Table::from_procs(vec![main_on(8, 10, "/app/x"), main_on(9, 10, "/app/x")]);
        for record in [None, Some(RunRecord { pid: 9, start: 10 }), Some(RunRecord { pid: 8, start: 10 })] {
            assert!(matches!(two.state_of(dir, record.as_ref(), &["/app/x".into()]), RunState::Unknown(_)));
        }
        // An app that starts itself again leaves one behind, and that one counts.
        let after = Table::from_procs(vec![main_on(9, 12, "/app/x")]);
        let record = RunRecord { pid: 8, start: 10 };
        assert_eq!(after.state_of(dir, Some(&record), &["/app/x".into()]), RunState::Running(9));
    }

    /// Seen with ChatGPT on a Mac.
    #[test]
    fn a_copy_is_closed_when_only_helpers_are_left() {
        let (dir, record) = (Path::new(DIR), RunRecord { pid: 8, start: 10 });
        let helper = proc(9, 11, &["helper", "--database=/data/p/aaa/d/Crashpad"]);
        let gone = |procs: Vec<Proc>| Table::from_procs(procs).app_is_gone(dir, Some(&record));
        assert!(gone(vec![helper.clone()]));
        assert!(!gone(vec![helper.clone(), main_on(8, 10, "/app/x")]));
        assert!(!gone(vec![helper.clone(), main_on(7, 12, "/app/x")]), "it has started itself again");
        assert!(!gone(vec![helper.clone(), main_on(7, 12, "/tmp/other")]), "somebody else works there");
        assert!(!gone(vec![helper, proc(8, 10, &["Name"])]), "it is still there under another name");
    }

    #[test]
    fn the_end_of_a_program_is_noticed() {
        let own = std::process::id();
        assert!(!wait_for_an_end(&[own], Duration::from_millis(100)));
        assert!(!wait_for_an_end(&[], Duration::from_millis(100)));
        assert!(wait_for_an_end(&[own, u32::MAX - 1], Duration::from_secs(20)));
    }

    #[test]
    fn helpers_of_a_closed_copy_are_told_from_everything_else() {
        let (folder, app) = (Path::new("/data/p/aaa"), ["/Applications/X.app".into()]);
        let program = |pid, exe: &str, args: &[&str]| Proc { exe: Some(exe.into()), ..proc(pid, 5, args) };
        let own = program(1, "/data/p/aaa/h/.x/bin/bridge", &["bridge", "run"]);
        let helper = program(2, "/Applications/X.app/Contents/MacOS/node", &["node", "/data/p/aaa/d/agent"]);
        let other_copy = program(3, "/Applications/X.app/Contents/MacOS/X", &["X", "--user-data-dir=/data/p/bbb/d"]);
        let left = |procs: &[&Proc]| {
            let table = Table::from_procs(procs.iter().map(|p| (*p).clone()).collect());
            table.left_behind(folder, Some(&RunRecord { pid: 9, start: 5 }), &app).len()
        };
        assert_eq!(left(&[&own, &helper, &other_copy]), 2);
        assert_eq!(left(&[&other_copy]), 0);
        // With the copy itself open, or a stranger at work in its folder, nothing is touched.
        assert_eq!(left(&[&own, &main_on(4, 5, "/Applications/X.app/Contents/MacOS/X")]), 0);
        assert_eq!(left(&[&helper, &program(5, "/usr/bin/tail", &["tail", "/data/p/aaa/d/log"])]), 0);
        assert_eq!(left(&[&own, &program(9, "/Applications/X.app/Contents/MacOS/X", &["/data/p/aaa/d"])]), 0);
    }

    /// From the review of 0.3.0.
    #[test]
    fn audit_ambiguous_owner_should_be_unknown() {
        let dir = Path::new("/test/d");
        let make =
            |pid| Proc { args: vec!["test".into(), "--user-data-dir=/test/d".into()], ..main_on(pid, 10, "/app/test") };
        let table = Table::from_procs(vec![make(8), make(9)]);
        let state = table.state_of(dir, Some(&RunRecord { pid: 9, start: 10 }), &["/app/test".into()]);
        assert!(matches!(state, RunState::Unknown(_)), "ambiguous result: {state:?}");
    }

    #[test]
    fn another_program_on_the_folder_is_not_our_app() {
        let dir = Path::new(DIR);
        let table = Table::from_procs(vec![main_on(8, 10, "/tmp/other")]);
        assert!(matches!(table.state_of(dir, None, &["/app/x".into()]), RunState::Unknown(_)));
        // An app that was updated in the meantime still runs from its earlier place.
        assert_eq!(table.state_of(dir, None, &["/app/x".into(), "/tmp/other".into()]), RunState::Running(8));
        // Without a readable program only the exact process RunApart started counts.
        let hidden = Table::from_procs(vec![Proc { exe: None, ..main_on(8, 10, "") }]);
        let state = |start| hidden.state_of(dir, Some(&RunRecord { pid: 8, start }), &["/app/x".into()]);
        assert_eq!(state(10), RunState::Running(8));
        assert!(matches!(state(11), RunState::Unknown(_)));
    }

    #[test]
    fn the_normal_app_is_told_from_copies_and_from_doubts() {
        let app = Path::new("/app/chrome");
        let ours = |p: &Path| p.starts_with("/data/p");
        let state = |procs: Vec<Proc>| Table::from_procs(procs).original(app, ours);
        let copy = || proc(1, 5, &["chrome", "--user-data-dir=/data/p/aaa/d"]);
        assert_eq!(state(vec![copy()]), RunState::Stopped);
        assert_eq!(state(vec![copy(), proc(2, 5, &["chrome"])]), RunState::Running(2));
        assert_eq!(state(vec![proc(3, 5, &["chrome", "--user-data-dir=/elsewhere"])]), RunState::Running(3));
        assert!(matches!(state(vec![copy(), proc(4, 5, &[])]), RunState::Unknown(_)));

        // A copy's own helper, started through a shell in between, is not the normal app.
        let mut table =
            Table::from_procs(vec![copy(), proc(20, 6, &["sh"]), proc(21, 7, &["chrome", "/app/worker.js"])]);
        table.parents = [(20, 1), (21, 20)].into();
        assert_eq!(table.original(app, ours), RunState::Stopped);
        table.procs[0].start = 8;
        // That number was given out again since.
        assert!(matches!(table.original(app, ours), RunState::Running(_)));
    }

    /// Two people, or a person and RunApart, open the app at the same moment.
    #[test]
    fn a_program_that_is_only_new_is_not_ours() {
        let before: HashSet<Who> = [(1, 10), (2, 10)].into();
        assert_eq!(newcomers(&before, &[(1, 10)], Some((5, 20))), (None, false), "handed over");
        assert_eq!(newcomers(&before, &[(1, 10), (5, 20)], Some((5, 20))), (Some((5, 20)), false));
        assert_eq!(newcomers(&before, &[(1, 10), (6, 20)], Some((5, 20))), (None, true), "somebody else's");
        assert_eq!(newcomers(&before, &[(1, 10), (6, 20)], None), (None, true), "no number from the system");
        assert_eq!(newcomers(&before, &[(5, 99)], Some((5, 20))), (None, true), "the number was given out again");
        assert_eq!(newcomers(&before, &[(5, 20), (6, 20)], Some((5, 20))), (Some((5, 20)), true));
    }

    #[test]
    fn only_changes_count_as_traces() {
        let tmp = tempfile::tempdir().unwrap();
        let deep = tmp.path().join("a/b");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("old"), "x").unwrap();
        let before = traces(tmp.path());
        assert!(!changed(&before, &traces(tmp.path())));
        std::fs::write(deep.join("old"), "xy").unwrap();
        assert!(changed(&before, &traces(tmp.path())));
        let before = traces(tmp.path());
        std::fs::write(tmp.path().join("new"), "").unwrap();
        assert!(changed(&before, &traces(tmp.path())));
        assert!(!changed(&Traces::new(), &traces(&tmp.path().join("missing"))));
    }
}
