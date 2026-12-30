//! Everything the window can do, with its checks.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adapter::{self, ADAPTERS, Adapter, LaunchPlan};
use crate::error::{Error, Result};
use crate::model::{
    AppIdentity, Check, Metadata, Profile, ProfileColor, ProfileIcon, SetAside, Settings, SignIn, Why, free_label, now,
};
use crate::paths::{self, DataRoot};
use crate::platform::{self, Focus};
use crate::process::{self, RunRecord, RunState, Table};
use crate::store::{Store, open_lock};
use crate::text::{clean_label, same_label};

/// How long a new copy must stay up before it counts as open.
const SETTLE: Duration = Duration::from_secs(3);
/// How long helpers of a closed copy may take to go away.
const PATIENCE: Duration = Duration::from_secs(12);

#[derive(Clone, Debug)]
pub struct Engine {
    store: Store,
    /// Set by tests, to use a stand-in instead of an installed app.
    stand_ins: HashMap<String, AppIdentity>,
    /// What was found out about each app, so its signature is only read again when it changed.
    known: Arc<Mutex<HashMap<&'static str, Known>>>,
}

#[derive(Clone, Debug)]
struct Known {
    looked: Instant,
    app: Option<AppIdentity>,
    changed: Option<SystemTime>,
    /// `None` until the signature was read.
    problem: Option<Option<String>>,
}

/// Places are looked at again after this long, for recognising what runs.
const FRESH: Duration = Duration::from_secs(60);

/// Written when a copy starts: which process it is and from where.
#[derive(Debug, Serialize, Deserialize)]
struct Launch {
    #[serde(flatten)]
    record: RunRecord,
    #[serde(default)]
    exe: Option<PathBuf>,
}

/// What is open, from one look at the running programs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub copies: HashMap<Uuid, RunState>,
    /// Each installed app as the person always uses it.
    pub originals: HashMap<&'static str, RunState>,
}

/// How an account looks in the list, before it exists or while it is edited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub label: String,
    pub color: ProfileColor,
    pub icon: ProfileIcon,
}

impl Draft {
    /// "Claude 2" for the first copy, because the normal app is number one, in a free colour.
    pub fn suggestion(app: &Adapter, existing: &[&Profile]) -> Self {
        let free = |label: &str| !existing.iter().any(|p| same_label(&p.label, label));
        let label = (2_u32..).map(|n| format!("{} {n}", app.short_name())).find(|l| free(l)).unwrap_or_default();
        let color = ProfileColor::ALL
            .iter()
            .copied()
            .find(|c| !existing.iter().any(|p| p.color == *c))
            .unwrap_or(ProfileColor::ALL[existing.len() % ProfileColor::ALL.len()]);
        Self { label, color, icon: ProfileIcon::Letter }
    }
}

/// A supported app on this computer.
#[derive(Clone, Debug)]
pub struct Installed {
    pub adapter: &'static Adapter,
    pub version: String,
    pub path: PathBuf,
    /// Why it cannot be used, for example a missing signature.
    pub problem: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    /// Up, and seen writing to its own folder.
    Started(u32),
    /// Up on a folder that was in use before, but nothing new was written to it. It stays open.
    Unconfirmed(u32),
    /// Brought forward.
    AlreadyOpen,
    /// It is open, but its window could not be brought forward.
    NotShown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    Gone,
    /// It has a window and may be waiting for an answer there.
    Waiting,
    /// No window, but it goes on working, for example in the notification area.
    Background,
}

/// Below this much free memory, nothing more is opened together with others.
const LEAST_MEMORY: u64 = 1_000_000_000;

pub fn memory_is_short(free: u64, all: u64) -> bool {
    free < LEAST_MEMORY.min(all / 8)
}

impl Installed {
    /// For drawing the window in tests.
    #[doc(hidden)]
    pub fn example(id: &str, problem: Option<&str>) -> Self {
        let adapter = adapter::get(id).expect("a supported app");
        let (version, path) = ("1.0".into(), PathBuf::from(format!("/Applications/{}.app", adapter.name)));
        Self { adapter, version, path, problem: problem.map(str::to_owned) }
    }
}

impl Engine {
    pub fn open_default() -> Result<Self> {
        Ok(Self::new(DataRoot::default_location()?))
    }

    pub fn new(data: DataRoot) -> Self {
        Self { store: Store::new(data), stand_ins: HashMap::new(), known: Arc::default() }
    }

    #[doc(hidden)]
    pub fn with_stand_in(mut self, id: &str, app: AppIdentity) -> Self {
        self.stand_ins.insert(id.to_owned(), app);
        self
    }

    pub fn data(&self) -> &DataRoot {
        self.store.data()
    }

    pub fn metadata(&self) -> Result<Metadata> {
        self.store.read()
    }

    pub fn update_settings(&self, settings: Settings) -> Result<()> {
        self.store.update(|m| {
            m.settings = settings;
            Ok(())
        })
    }

    // ---- Apps ---------------------------------------------------------------------------------

    fn locate(&self, adapter: &'static Adapter) -> Option<AppIdentity> {
        self.stand_ins.get(adapter.id).cloned().or_else(|| platform::locate(adapter))
    }

    /// Finds the app and checks who made it. Always done afresh before anything is started.
    fn find(&self, adapter: &'static Adapter) -> Result<AppIdentity> {
        let mut app = self.locate(adapter).ok_or_else(|| Error::NotFound(adapter.name.to_owned()))?;
        if !self.stand_ins.contains_key(adapter.id) {
            app.signer = platform::signer(&app);
            adapter.check_maker(&app)?;
        }
        Ok(app)
    }

    /// Where the app is, from memory if it was looked at lately. Only for recognising what runs.
    fn place(&self, adapter: &'static Adapter) -> Option<AppIdentity> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = known.get(adapter.id).filter(|k| k.looked.elapsed() < FRESH) {
            return known.app.clone();
        }
        let app = self.locate(adapter);
        self.remember(&mut known, adapter, app.clone());
        app
    }

    fn remember<'a>(
        &self,
        known: &'a mut HashMap<&'static str, Known>,
        adapter: &'static Adapter,
        app: Option<AppIdentity>,
    ) -> &'a mut Known {
        let changed = app.as_ref().and_then(|a| std::fs::metadata(&a.executable).ok()?.modified().ok());
        let same = known.remove(adapter.id).filter(|k| k.app == app && k.changed == changed);
        let problem = same.and_then(|k| k.problem);
        known.entry(adapter.id).or_insert(Known { looked: Instant::now(), app, changed, problem })
    }

    /// The supported apps that are installed, in a fixed order.
    pub fn installed(&self) -> Vec<Installed> {
        let look = |adapter: &'static Adapter| {
            let app = self.locate(adapter)?;
            let lock = || self.known.lock().unwrap_or_else(PoisonError::into_inner);
            let seen = self.remember(&mut lock(), adapter, Some(app.clone())).problem.clone();
            // Reading a signature takes a while, so nobody waits for the lock meanwhile.
            let problem = seen.unwrap_or_else(|| {
                let trusted = self.stand_ins.contains_key(adapter.id)
                    || adapter.check_maker(&AppIdentity { signer: platform::signer(&app), ..app.clone() }).is_ok();
                let problem = (!trusted).then(|| adapter.not_trusted());
                if let Some(entry) = lock().get_mut(adapter.id) {
                    entry.problem = Some(problem.clone());
                }
                problem
            });
            let problem = adapter.paused.map(str::to_owned).or(problem);
            Some(Installed { adapter, version: app.version, path: app.path, problem })
        };
        ADAPTERS.iter().filter_map(look).collect()
    }

    // ---- Accounts -----------------------------------------------------------------------------

    /// A new copy with the next free name, so nobody has to fill in anything first. The name is
    /// chosen under the lock, so two requests at once get two names.
    pub fn create_next(&self, app: &str) -> Result<Profile> {
        let adapter = usable(app)?;
        self.store.update(|m| {
            let existing: Vec<_> = m.profiles.iter().filter(|p| p.app == app).collect();
            let draft = Draft::suggestion(adapter, &existing);
            self.add(m, adapter, &draft)
        })
    }

    /// Adds an account with an empty folder. Nothing is opened and the normal app is not touched.
    pub fn create(&self, app: &str, draft: &Draft) -> Result<Profile> {
        let adapter = usable(app)?;
        self.store.update(|m| self.add(m, adapter, draft))
    }

    fn add(&self, m: &mut Metadata, adapter: &Adapter, draft: &Draft) -> Result<Profile> {
        let label = clean_label(&draft.label)?;
        if m.profiles.iter().any(|p| p.app == adapter.id && same_label(&p.label, &label)) {
            return Err(Error::invalid(format!("{} already has a copy called {label}.", adapter.name)));
        }
        let id = Uuid::new_v4();
        let profile = Profile {
            id,
            app: adapter.id.to_owned(),
            label,
            color: draft.color,
            icon: draft.icon,
            dir: self.new_folder(m, id)?,
            created_at: now(),
            last_opened: None,
            shortcut: None,
            sign_in: SignIn::Pending,
            check: None,
        };
        m.profiles.push(profile.clone());
        Ok(profile)
    }

    /// An empty folder that no entry names, not even one that is no longer used.
    fn new_folder(&self, m: &Metadata, id: Uuid) -> Result<String> {
        loop {
            let dir = paths::new_token();
            if !m.folder_shared(&dir, id) && !self.data().profile_dir(&dir)?.exists() {
                self.data().create_profile_dir(&dir)?;
                return Ok(dir);
            }
        }
    }

    pub fn edit(&self, id: Uuid, draft: &Draft) -> Result<()> {
        let label = clean_label(&draft.label)?;
        self.store.update(|m| {
            let app = m.profile(id).ok_or_else(missing)?.app.clone();
            if m.profiles.iter().any(|p| p.id != id && p.app == app && same_label(&p.label, &label)) {
                return Err(Error::invalid(format!("Another copy is already called {label}.")));
            }
            with(m, id, |p| {
                p.label = label;
                p.color = draft.color;
                p.icon = draft.icon;
            })
        })
    }

    // ---- What is open -------------------------------------------------------------------------

    pub fn look(&self) -> Result<Look> {
        let metadata = self.metadata()?;
        let table = Table::scan()?;
        let copies = metadata.profiles.iter().map(|p| (p.id, self.state_in(&table, p))).collect();
        let original = |adapter: &'static Adapter| {
            let app = self.place(adapter)?;
            Some((adapter.id, table.original(&app.executable, |dir| self.data().holds(dir))))
        };
        Ok(Look { copies, originals: ADAPTERS.iter().filter_map(original).collect() })
    }

    pub fn states(&self) -> Result<HashMap<Uuid, RunState>> {
        self.look().map(|look| look.copies)
    }

    /// Which of these apps the person has open in the normal way, outside RunApart.
    pub fn originals_running(&self, apps: &[Installed]) -> Result<HashSet<&'static str>> {
        let look = self.look()?;
        let open = |id: &&'static str| matches!(look.originals.get(id), Some(RunState::Running(_)));
        Ok(apps.iter().map(|app| app.adapter.id).filter(open).collect())
    }

    fn state_in(&self, table: &Table, profile: &Profile) -> RunState {
        let dir = match self.data().profile_dir(&profile.dir) {
            Ok(dir) => dir.join("d"),
            Err(e) => return RunState::Unknown(e.to_string()),
        };
        let launch = self.launch_of(profile);
        let place = adapter::get(&profile.app).and_then(|a| self.place(a)).map(|app| app.executable);
        let programs: Vec<PathBuf> = [place, launch.as_ref().and_then(|l| l.exe.clone())]
            .into_iter()
            .flatten()
            .flat_map(|exe| [paths::canonical(&exe).unwrap_or_else(|_| exe.clone()), exe])
            .collect();
        table.state_of(&dir, launch.as_ref().map(|l| &l.record), &programs)
    }

    /// Helpers need a few seconds to go after the app was closed, so an unclear state gets a chance
    /// to clear up.
    fn settled_state(&self, profile: &Profile) -> Result<RunState> {
        let begin = Instant::now();
        loop {
            let state = self.state_in(&Table::scan()?, profile);
            if !matches!(state, RunState::Unknown(_)) || begin.elapsed() > PATIENCE {
                return Ok(state);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    fn launch_of(&self, profile: &Profile) -> Option<Launch> {
        serde_json::from_slice(&std::fs::read(self.data().run_file(&profile.dir)).ok()?).ok()
    }

    /// Takes the copy's lock and reads its entry again under it. What another request did in the
    /// meantime, such as removing it, is known from then on.
    fn hold(&self, id: Uuid) -> Result<(File, Metadata, Profile)> {
        let first = self.metadata()?.any(id).ok_or_else(missing)?.clone();
        let named = if paths::valid_token(&first.dir) { first.dir.clone() } else { id.to_string() };
        let path = self.data().lock_file(&named);
        let file = open_lock(&path)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Err(Error::Busy(first.label)),
            Err(std::fs::TryLockError::Error(e)) => return Err(Error::io(path)(e)),
        }
        let metadata = self.metadata()?;
        let profile = metadata.any(id).ok_or_else(missing)?.clone();
        if profile.dir != first.dir {
            return Err(Error::Busy(profile.label));
        }
        Ok((file, metadata, profile))
    }

    /// Like `hold`, and only if nothing uses the copy.
    fn hold_closed(&self, id: Uuid) -> Result<(File, Metadata, Profile)> {
        let (lock, metadata, profile) = self.hold(id)?;
        if !owns_folder(&metadata, &profile) {
            // Whatever runs there belongs to another entry.
            return Ok((lock, metadata, profile));
        }
        match self.settled_state(&profile)? {
            RunState::Stopped => Ok((lock, metadata, profile)),
            RunState::Running(_) => Err(Error::blocked(format!("Close {} first.", profile.label))),
            RunState::Unknown(why) => Err(Error::blocked(why)),
        }
    }

    // ---- Opening and closing ------------------------------------------------------------------

    /// Opens the app the way the person always uses it, or brings it forward. On macOS its own icon
    /// only brings forward whichever copy is open, so this cannot be left to the Dock.
    pub fn open_normal(&self, app: &str) -> Result<Opened> {
        let adapter = known(app)?;
        let app = self.find(adapter)?;
        let state =
            || -> Result<RunState> { Ok(Table::scan()?.original(&app.executable, |dir| self.data().holds(dir))) };
        match state()? {
            RunState::Unknown(why) => return Err(Error::blocked(why)),
            RunState::Running(pid) => return self.show(adapter, &LaunchPlan::normal(&app), pid),
            RunState::Stopped => {}
        }
        platform::spawn(&LaunchPlan::normal(&app))?;
        let begin = Instant::now();
        while begin.elapsed() < PATIENCE {
            if let RunState::Running(pid) = state()? {
                return Ok(Opened::Started(pid));
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        Err(Error::launch(format!("{} did not open.", adapter.name)))
    }

    /// Brings an open app forward. It is only started once more where that is known to show the
    /// window it hid, never because the system refused to bring one forward.
    fn show(&self, adapter: &Adapter, plan: &LaunchPlan, pid: u32) -> Result<Opened> {
        let shown = match platform::focus(pid) {
            Focus::Shown => true,
            Focus::NoWindow if adapter.hands_over => process::ask_again(plan)?,
            Focus::NoWindow | Focus::Refused => false,
        };
        Ok(if shown { Opened::AlreadyOpen } else { Opened::NotShown })
    }

    /// Opens an account in its own copy of the app, or brings it forward when it is already open.
    /// Never starts a second copy on the same folder.
    pub fn open(&self, id: Uuid) -> Result<Opened> {
        let (_lock, metadata, profile) = self.hold(id)?;
        if metadata.profile(id).is_none() {
            return Err(Error::blocked(format!("{} is put away. Restore it first.", profile.label)));
        }
        let adapter = usable(&profile.app)?;
        let state = self.settled_state(&profile)?;
        if let RunState::Unknown(why) = state {
            return Err(Error::blocked(why));
        }
        let app = self.find(adapter)?;
        // A login that disappeared is not quietly replaced by an empty folder.
        let folder = self.data().profile_dir(&profile.dir)?;
        if profile.last_opened.is_some() && !folder.exists() {
            return Err(Error::FolderMissing(profile.label));
        }
        let dir = self.data().create_profile_dir(&profile.dir)?;
        let plan = adapter.plan(&app, &dir)?;
        if let RunState::Running(pid) = state {
            return self.show(adapter, &plan, pid);
        }
        let started = process::start(&plan, SETTLE);
        let check = |kept| Check {
            kept,
            app_version: app.version.clone(),
            revision: adapter.revision,
            os: platform::os_version().to_owned(),
            at: now(),
        };
        let started = match started {
            Ok(started) => started,
            Err(e) => {
                if matches!(e, Error::NotSeparate(_)) {
                    self.store.update(|m| with(m, id, |p| p.check = Some(check(false))))?;
                }
                return Err(e);
            }
        };
        let launch = Launch { record: RunRecord { pid: started.pid, start: started.start }, exe: started.exe };
        let file = self.data().run_file(&profile.dir);
        std::fs::write(&file, serde_json::to_vec(&launch).unwrap_or_default()).map_err(Error::io(&file))?;
        self.store.update(|m| {
            with(m, id, |p| {
                p.last_opened = Some(now());
                p.check = Some(check(started.kept));
            })
        })?;
        Ok(if started.kept { Opened::Started(started.pid) } else { Opened::Unconfirmed(started.pid) })
    }

    /// The process of a copy, looked up right before something is done to it.
    fn running(&self, id: Uuid) -> Result<Option<(process::Proc, Profile)>> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let table = Table::scan()?;
        match self.state_in(&table, profile) {
            RunState::Stopped => Ok(None),
            RunState::Unknown(why) => Err(Error::blocked(why)),
            RunState::Running(pid) => Ok(table.by_pid(pid).map(|proc| (proc.clone(), profile.clone()))),
        }
    }

    /// Asks a copy to quit, like its own menu does. It may ask about unsaved work first. Nothing is
    /// ended by force.
    pub fn close(&self, id: Uuid) -> Result<Closed> {
        let Some((proc, _)) = self.running(id)? else { return Ok(Closed::Gone) };
        platform::ask_to_close(proc.pid);
        Ok(if process::wait_gone(&proc, Duration::from_secs(8)) {
            Closed::Gone
        } else if platform::has_window(proc.pid) {
            Closed::Waiting
        } else {
            Closed::Background
        })
    }

    /// Ends a copy whatever it is doing. Only after the person confirmed that.
    pub fn end(&self, id: Uuid) -> Result<()> {
        let Some((proc, profile)) = self.running(id)? else { return Ok(()) };
        if process::stop_ours(&proc, Duration::from_secs(3)) {
            return Ok(());
        }
        Err(Error::launch(format!("{} is still running. The system did not end it.", profile.label)))
    }

    pub fn set_sign_in(&self, id: Uuid, answer: SignIn) -> Result<()> {
        self.store.update(|m| with(m, id, |p| p.sign_in = answer))
    }

    // ---- Putting away and removing ------------------------------------------------------------

    /// Takes a copy out of the list with everything it has. `restore` brings it back.
    pub fn put_away(&self, id: Uuid) -> Result<()> {
        let _held = self.hold_closed(id)?;
        self.store.update(|m| {
            let at = m.profiles.iter().position(|p| p.id == id).ok_or_else(missing)?;
            let profile = m.profiles.remove(at);
            m.set_aside.push(SetAside { profile, since: now(), why: Why::Archived, seen: true });
            Ok(())
        })
    }

    /// Back into the list. One whose folder belongs to another entry gets a new, empty one, and has
    /// to be signed in again.
    pub fn restore(&self, id: Uuid) -> Result<Profile> {
        let _held = self.hold(id)?;
        self.store.update(|m| {
            let at = m.set_aside.iter().position(|a| a.profile.id == id).ok_or_else(missing)?;
            let SetAside { mut profile, .. } = m.set_aside.remove(at);
            if !owns_folder(m, &profile) {
                profile.dir = self.new_folder(m, id)?;
                (profile.sign_in, profile.check, profile.last_opened) = (SignIn::Pending, None, None);
            }
            let taken = |l: &str| m.profiles.iter().any(|p| p.app == profile.app && same_label(&p.label, l));
            profile.label = free_label(&profile.label, taken);
            m.profiles.push(profile.clone());
            Ok(profile)
        })
    }

    /// The person has read what RunApart did to the list by itself.
    pub fn notices_seen(&self) -> Result<()> {
        self.store.update(|m| {
            m.recovered = None;
            m.set_aside.iter_mut().for_each(|a| a.seen = true);
            Ok(())
        })
    }

    pub fn recover(&self, use_backup: bool) -> Result<()> {
        self.store.recover(use_backup)
    }

    /// An empty folder for a copy whose own is gone. Its login has to be done again.
    pub fn start_afresh(&self, id: Uuid) -> Result<()> {
        let (_lock, _, profile) = self.hold_closed(id)?;
        if self.data().profile_dir(&profile.dir)?.exists() {
            return Err(Error::blocked("Its folder is there again. Open it as usual."));
        }
        self.data().create_profile_dir(&profile.dir)?;
        self.store.update(|m| with(m, id, |p| (p.sign_in, p.check, p.last_opened) = (SignIn::Pending, None, None)))
    }

    pub fn folder_of(&self, id: Uuid) -> Result<PathBuf> {
        self.data().profile_dir(&self.metadata()?.any(id).ok_or_else(missing)?.dir)
    }

    pub fn size_of(&self, id: Uuid) -> Result<u64> {
        Ok(paths::tree_size(&self.folder_of(id)?))
    }

    /// Removes an account with its folder: to the system bin, or for good when asked to. A folder
    /// that another entry names stays where it is.
    pub fn remove(&self, id: Uuid, permanently: bool) -> Result<()> {
        let (_lock, metadata, profile) = self.hold_closed(id)?;
        if owns_folder(&metadata, &profile) {
            self.remove_folder(&profile, permanently)?;
            let _ = std::fs::remove_file(self.data().run_file(&profile.dir));
        }
        if let Some(shortcut) = &profile.shortcut {
            remove_shortcut(shortcut, id);
        }
        self.store.update(|m| {
            m.profiles.retain(|p| p.id != id);
            m.set_aside.retain(|a| a.profile.id != id);
            Ok(())
        })
    }

    fn remove_folder(&self, profile: &Profile, permanently: bool) -> Result<()> {
        let dir = self.data().profile_dir(&profile.dir)?;
        if !dir.exists() {
            return Ok(());
        }
        // Moving it aside first means nothing can start using it halfway, and a readable name makes
        // it easy to find in the bin.
        let holding = self.data().holding_dir(&profile.dir)?;
        let aside = holding.join(format!("RunApart {}", platform::safe_file_name(&profile.label)));
        std::fs::rename(&dir, &aside).map_err(Error::io(&dir))?;
        let link = std::fs::symlink_metadata(&aside).map(|m| paths::is_link(&m)).unwrap_or(true);
        let removed = if link {
            Err(Error::blocked("The folder changed while it was being removed. Nothing was deleted."))
        } else if permanently {
            paths::remove_tree(&aside).map_err(Error::io(&aside))
        } else {
            move_to_bin(&aside)
        };
        if removed.is_err() && aside.exists() {
            let _ = std::fs::rename(&aside, &dir);
        }
        let _ = std::fs::remove_dir(&holding);
        removed
    }

    /// Puts folders back whose removal was cut short, for example by a power cut. Run at the start.
    pub fn finish_interrupted_removals(&self) -> Result<()> {
        let metadata = self.metadata()?;
        for entry in std::fs::read_dir(self.data().root().join("bin")).into_iter().flatten().flatten() {
            let Ok(token) = entry.file_name().into_string() else { continue };
            let all = metadata.profiles.iter().chain(metadata.set_aside.iter().map(|a| &a.profile));
            let Some(profile) = all.into_iter().find(|p| p.dir == token) else { continue };
            // Another window may be removing it right now.
            let Ok(_held) = self.hold(profile.id) else { continue };
            let dir = self.data().profile_dir(&token)?;
            let inside = std::fs::read_dir(entry.path()).into_iter().flatten().flatten().next();
            if let Some(inside) = inside.filter(|_| !dir.exists()) {
                std::fs::rename(inside.path(), &dir).map_err(Error::io(&dir))?;
            }
            let _ = std::fs::remove_dir(entry.path());
        }
        Ok(())
    }

    // ---- Shortcuts and support ----------------------------------------------------------------

    pub fn create_shortcut(&self, id: Uuid, program: &Path) -> Result<PathBuf> {
        let metadata = self.metadata()?;
        let path = platform::create_shortcut(&shortcut_name(metadata.profile(id).ok_or_else(missing)?)?, program, id)?;
        self.store.update(|m| with(m, id, |p| p.shortcut = Some(path.clone())))?;
        Ok(path)
    }

    /// Gives an existing shortcut the copy's present name. The old one goes only after the new one
    /// is there.
    pub fn rename_shortcut(&self, id: Uuid, program: &Path) -> Result<()> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let Some(old) = profile.shortcut.as_ref().filter(|s| is_our_shortcut(s, id)) else { return Ok(()) };
        let name = shortcut_name(profile)?;
        if old.file_stem().is_some_and(|s| s.to_str() == Some(&platform::safe_file_name(&name))) {
            return Ok(());
        }
        let new = platform::create_shortcut(&name, program, id)
            .map_err(|e| Error::blocked(format!("The shortcut still has the old name. {e}")))?;
        remove_shortcut(old, id);
        self.store.update(|m| with(m, id, |p| p.shortcut = Some(new)))
    }

    /// A support summary without names, folders or account details.
    pub fn report(&self) -> Result<Vec<(String, String)>> {
        let metadata = self.metadata()?;
        let mut lines = vec![
            ("RunApart".to_owned(), crate::VERSION.to_owned()),
            ("System".to_owned(), format!("{} ({})", platform::os_version(), std::env::consts::ARCH)),
        ];
        for app in self.installed() {
            let accounts = metadata.profiles.iter().filter(|p| p.app == app.adapter.id).count();
            let state = app.problem.unwrap_or_else(|| format!("version {}, {accounts} copies", app.version));
            lines.push((app.adapter.name.to_owned(), state));
        }
        Ok(lines)
    }
}

/// Whether the folder belongs to this entry alone, and is one that RunApart made.
fn owns_folder(metadata: &Metadata, profile: &Profile) -> bool {
    paths::valid_token(&profile.dir) && !metadata.folder_shared(&profile.dir, profile.id)
}

fn shortcut_name(profile: &Profile) -> Result<String> {
    Ok(known(&profile.app)?.title(&profile.label).replace(',', ""))
}

fn usable(id: &str) -> Result<&'static Adapter> {
    let adapter = known(id)?;
    adapter.paused.map_or(Ok(adapter), |why| Err(Error::blocked(why)))
}

fn known(id: &str) -> Result<&'static Adapter> {
    adapter::get(id).ok_or_else(|| Error::blocked("This version of RunApart does not support that app."))
}

fn missing() -> Error {
    Error::NotFound("The copy".into())
}

fn with(metadata: &mut Metadata, id: Uuid, change: impl FnOnce(&mut Profile)) -> Result<()> {
    change(metadata.profiles.iter_mut().find(|p| p.id == id).ok_or_else(missing)?);
    Ok(())
}

fn move_to_bin(path: &Path) -> Result<()> {
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut context = trash::TrashContext::new();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        context.set_delete_method(DeleteMethod::NsFileManager);
    }
    context
        .delete(path)
        .map_err(|e| Error::Bin(format!("It could not be moved to the bin ({e}). Nothing was deleted.")))
}

/// Whether RunApart wrote this shortcut, for this exact copy.
fn is_our_shortcut(path: &Path, id: Uuid) -> bool {
    if path.extension().is_some_and(|e| e == "lnk") {
        let needle: Vec<u8> = id.to_string().encode_utf16().flat_map(u16::to_le_bytes).collect();
        return std::fs::read(path).is_ok_and(|bytes| bytes.windows(needle.len()).any(|w| w == needle));
    }
    std::fs::read_to_string(path.join("Contents/MacOS/open-profile")).is_ok_and(|s| s.contains(&id.to_string()))
}

fn remove_shortcut(path: &Path, id: Uuid) {
    if is_our_shortcut(path, id) {
        let _ = if path.is_dir() { paths::remove_tree(path) } else { std::fs::remove_file(path) };
    }
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} bytes") } else { format!("{value:.1} {}", UNITS[unit]) }
}
