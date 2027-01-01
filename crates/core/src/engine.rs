//! Everything the window can do, with its checks.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adapter::{self, ADAPTERS, Adapter, LaunchPlan};
use crate::added::{self, Added, What};
use crate::error::{Error, Recovery, Result};
use crate::model::{
    AppIdentity, Build, Check, Metadata, Packaging, Profile, ProfileColor, ProfileIcon, Removal, Separation, SetAside,
    Settings, SignIn, Why, free_label, now,
};
use crate::paths::{self, DataRoot};
use crate::platform::{self, Focus};
use crate::process::{self, Asked, RunRecord, RunState, Table};
use crate::store::{Store, open_lock};
use crate::text::{clean_label, same_label};

/// How long a new copy must stay up before it counts as open.
const SETTLE: Duration = Duration::from_secs(3);
/// How long helpers of a closed copy may take to go away.
const PATIENCE: Duration = Duration::from_secs(12);
/// The same before the copy is only opened again. That does no harm to a helper.
const MOMENT: Duration = Duration::from_secs(3);

#[derive(Clone, Debug)]
pub struct Engine {
    store: Store,
    /// Set by tests, to use a stand-in instead of an installed app.
    stand_ins: HashMap<String, AppIdentity>,
    /// What was found out about each app, so its signature is only read again when it changed.
    known: Arc<Mutex<HashMap<&'static str, Known>>>,
    /// Who signed each program, and when that program was last changed. Many services share a browser.
    makers: Arc<Mutex<Makers>>,
    /// Closed copies with helpers that go on running, and since when that was seen.
    lingering: Arc<Mutex<HashMap<Uuid, Instant>>>,
    /// This program, if it may ask which copy a link from the browser is for.
    asks: Option<PathBuf>,
    trial: Trial,
}

/// What was on the screen when the person answered about the account of a copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub dir: String,
    pub last_opened: Option<i64>,
    /// What was known to be said about it before.
    pub answers: Vec<SignIn>,
}

impl Seen {
    pub fn of(profile: &Profile) -> Self {
        Self { dir: profile.dir.clone(), last_opened: profile.last_opened, answers: vec![profile.sign_in] }
    }
}

type Makers = HashMap<PathBuf, (Option<SystemTime>, Option<String>)>;

/// In the folder of a copy that a browser shows: which browser made it. Another one could not read
/// what is in there, and might spoil it.
const BROWSER: &str = "browser";

/// For tests only: a bin that is just a folder, and a place where everything stops as if the
/// computer had been switched off there.
#[doc(hidden)]
#[derive(Clone, Debug, Default)]
pub struct Trial {
    pub bin: Option<PathBuf>,
    pub stop_at: Option<Step>,
}

/// The points of a removal between which it can be cut short.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Planned,
    Moved,
    Begun,
    Emptied,
    /// Not a power cut: the bin says no.
    BinRefuses,
}

#[derive(Clone, Debug)]
struct Known {
    looked: Instant,
    apps: Vec<AppIdentity>,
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
    pub build: Build,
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
    /// Asked for its window, a second program appeared, and it is not certain that RunApart started
    /// it. So it was left alone.
    PerhapsTwice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    Gone,
    /// It has a window and may be waiting for an answer there.
    Waiting,
    /// No window, but it goes on working, for example in the notification area.
    Background,
}

/// How a copy is opened. It is checked again right before the start, under the copy's lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The person asked for exactly this one, for example to sign in or to put something right.
    ByItself,
    /// Together with others. Only copies without any open question start this way.
    Together,
}

/// What goes when a copy is removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    Folder,
    /// Only its line in the list. The folder belongs to another entry, or to nobody for certain.
    LineOnly,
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
        let build = Build { version: "1.0".into(), mark: "example".into() };
        let path = PathBuf::from(format!("/Applications/{}.app", adapter.name));
        Self { adapter, build, path, problem: problem.map(str::to_owned) }
    }
}

impl Engine {
    pub fn open_default() -> Result<Self> {
        Ok(Self::new(DataRoot::default_location()?))
    }

    pub fn new(data: DataRoot) -> Self {
        Self {
            store: Store::new(data),
            stand_ins: HashMap::new(),
            known: Arc::default(),
            makers: Arc::default(),
            lingering: Arc::default(),
            asks: None,
            trial: Trial::default(),
        }
    }

    /// From now on this program takes the links that belong to apps with copies. See `handover`.
    pub fn asking_with(mut self, program: PathBuf) -> Self {
        self.asks = Some(program);
        self
    }

    pub(crate) fn asker(&self) -> Option<&Path> {
        self.asks.as_deref()
    }

    #[doc(hidden)]
    pub fn with_stand_in(mut self, id: &str, app: AppIdentity) -> Self {
        self.stand_ins.insert(id.to_owned(), app);
        self
    }

    #[doc(hidden)]
    pub fn with_trial(mut self, trial: Trial) -> Self {
        self.trial = trial;
        self
    }

    fn passed(&self, step: Step) -> Result<()> {
        if self.trial.stop_at == Some(step) { Err(Error::blocked(format!("Stopped at {step:?}."))) } else { Ok(()) }
    }

    pub fn data(&self) -> &DataRoot {
        self.store.data()
    }

    pub fn metadata(&self) -> Result<Metadata> {
        self.store.read()
    }

    /// Saves only what the person changed. Another window may have changed something else since.
    pub fn change_settings(&self, before: &Settings, after: &Settings) -> Result<()> {
        self.store.update(|m| {
            m.settings.take_changes(before, after);
            Ok(())
        })
    }

    // ---- Apps ---------------------------------------------------------------------------------

    /// The app, or the browsers that can show a service, best one first.
    fn locate(&self, adapter: &'static Adapter) -> Vec<AppIdentity> {
        self.stand_ins.get(adapter.id).map_or_else(|| platform::locate(adapter), |app| vec![app.clone()])
    }

    /// Finds the app and checks who made it. Always done afresh before anything is started. A copy
    /// that a browser shows stays with the browser that made its folder.
    pub(crate) fn find(&self, adapter: &'static Adapter, dir: Option<&Path>) -> Result<AppIdentity> {
        let noted = || std::fs::read_to_string(dir?.join(BROWSER)).ok();
        let browser = if adapter.web.is_some() { noted() } else { None };
        let mut apps = self.locate(adapter);
        if let Some(browser) = &browser {
            apps.retain(|a| a.identifier == *browser);
            if apps.is_empty() {
                return Err(Error::blocked(format!(
                    "This copy was made with {}, and only that browser can read it. Install it again, or start this copy with an empty folder.",
                    browser_name(browser)
                )));
            }
        }
        let mut problem = Error::blocked(adapter.missing());
        for mut app in apps {
            if !self.stand_ins.contains_key(adapter.id) {
                app.signer = platform::signer(&app);
                if let Err(e) = adapter.check_maker(&app) {
                    problem = e;
                    continue;
                }
            }
            return Ok(app);
        }
        Err(problem)
    }

    /// Where the app is, from memory if it was looked at lately. Only for recognising what runs.
    pub(crate) fn places(&self, adapter: &'static Adapter) -> Vec<AppIdentity> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = known.get(adapter.id).filter(|k| k.looked.elapsed() < FRESH) {
            return known.apps.clone();
        }
        let apps = self.locate(adapter);
        known.insert(adapter.id, Known { looked: Instant::now(), apps: apps.clone() });
        apps
    }

    /// Who signed a program, read again only when it changed. For the list, not for a start.
    fn maker(&self, app: &AppIdentity) -> Option<String> {
        let lock = || self.makers.lock().unwrap_or_else(PoisonError::into_inner);
        let changed = std::fs::metadata(&app.executable).ok().and_then(|m| m.modified().ok());
        if let Some((_, signer)) = lock().get(&app.executable).filter(|(at, _)| *at == changed) {
            return signer.clone();
        }
        // Reading a signature takes a while, so nobody waits for the lock meanwhile.
        let signer = platform::signer(app);
        lock().insert(app.executable.clone(), (changed, signer.clone()));
        signer
    }

    /// The supported apps that are installed, in a fixed order.
    pub fn installed(&self) -> Vec<Installed> {
        let look = |adapter: &'static Adapter| {
            let apps = self.locate(adapter);
            let known = Known { looked: Instant::now(), apps: apps.clone() };
            self.known.lock().unwrap_or_else(PoisonError::into_inner).insert(adapter.id, known);
            let trusted = |app: &&AppIdentity| {
                self.stand_ins.contains_key(adapter.id)
                    || adapter.check_maker(&AppIdentity { signer: self.maker(app), ..(*app).clone() }).is_ok()
            };
            let good = apps.iter().find(trusted);
            let problem = good.is_none().then(|| adapter.not_trusted());
            let app = good.or(apps.first())?;
            Some(Installed { adapter, build: adapter.build(app), path: app.path.clone(), problem })
        };
        self.apps().into_iter().filter_map(look).collect()
    }

    fn apps(&self) -> Vec<&'static Adapter> {
        self.metadata().map_or_else(|_| ADAPTERS.iter().collect(), |m| m.apps())
    }

    // ---- What the person adds -----------------------------------------------------------------

    /// Apps on this computer that are built like the supported ones and take a folder of their own.
    pub fn others(&self) -> Vec<Added> {
        let there = self.metadata().map(|m| m.added).unwrap_or_default();
        let mut found = platform::others();
        found.retain(|a| !added::is_supported(&a.what) && !there.iter().any(|t| same(&t.what, &a.what)));
        found.sort_by_key(|a| a.name.to_lowercase());
        found
    }

    /// Answers which one it is, also when it was there already.
    pub fn add_app(&self, new: Added) -> Result<&'static Adapter> {
        if matches!(new.what, What::Site { .. }) {
            return Err(Error::invalid("Only desktop apps can be added."));
        }
        if added::is_supported(&new.what) {
            return Err(Error::invalid(format!("RunApart has {} already.", new.name)));
        }
        self.store.update(|m| {
            if let Some(there) = m.added.iter().find(|t| same(&t.what, &new.what)) {
                return Ok(there.adapter());
            }
            if m.added.len() >= added::MOST {
                return Err(Error::blocked("There are too many added apps. Take one away first."));
            }
            m.added.push(new.clone());
            Ok(new.adapter())
        })
    }

    /// Takes an added app off the list. With copies it stays, so none of them is ever without its app.
    pub fn take_app_away(&self, id: &str) -> Result<()> {
        self.store.update(|m| {
            let used = m.profiles.iter().chain(m.set_aside.iter().map(|a| &a.profile));
            if used.chain(m.removing.iter().map(|r| &r.profile)).any(|p| p.app == id) {
                return Err(Error::blocked("Remove its copies first, also those that are put away."));
            }
            m.added.retain(|a| a.id != id);
            Ok(())
        })
    }

    // ---- Accounts -----------------------------------------------------------------------------

    /// A new copy with the next free name, so nobody has to fill in anything first. The name is
    /// chosen under the lock, so two requests at once get two names.
    pub fn create_next(&self, app: &str) -> Result<Profile> {
        let adapter = known(app)?;
        self.with_new_folder(|m, folder| {
            let existing: Vec<_> = m.profiles.iter().filter(|p| p.app == app).collect();
            let draft = Draft::suggestion(adapter, &existing);
            self.add(m, adapter, &draft, folder)
        })
    }

    /// Adds an account with an empty folder. Nothing is opened and the normal app is not touched.
    pub fn create(&self, app: &str, draft: &Draft) -> Result<Profile> {
        let adapter = known(app)?;
        self.with_new_folder(|m, folder| self.add(m, adapter, draft, folder))
    }

    /// A change that may need an empty folder. If the list cannot be saved, the folder goes again,
    /// so nothing half made stays behind.
    fn with_new_folder<T>(&self, change: impl FnOnce(&mut Metadata, &mut Option<String>) -> Result<T>) -> Result<T> {
        let mut made = None;
        let result = self.store.update(|m| change(m, &mut made));
        if let (Err(_), Some(token)) = (&result, &made)
            && let Ok(dir) = self.data().profile_dir(token)
        {
            // Only an empty one can go this way.
            let _ = std::fs::remove_dir(dir);
        }
        result
    }

    fn add(&self, m: &mut Metadata, adapter: &Adapter, draft: &Draft, made: &mut Option<String>) -> Result<Profile> {
        if adapter.web.is_some() {
            return Err(Error::blocked(format!(
                "{} is a website. RunApart makes copies of desktop apps.",
                adapter.name
            )));
        }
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
            dir: self.new_folder(m, id, made)?,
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
    fn new_folder(&self, m: &Metadata, id: Uuid, made: &mut Option<String>) -> Result<String> {
        loop {
            let dir = paths::new_token();
            if !m.folder_shared(&dir, id) && !self.data().profile_dir(&dir)?.exists() {
                self.data().create_profile_dir(&dir)?;
                *made = Some(dir.clone());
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
        let table = self.table(&metadata.profiles)?;
        let copies = metadata.profiles.iter().map(|p| (p.id, self.seen_in(&table, p))).collect();
        let original = |adapter: &'static Adapter| {
            // A service has no normal app, only the person's own browser.
            let app = self.places(adapter).into_iter().next().filter(|_| adapter.web.is_none())?;
            Some((adapter.id, table.original(&app.executable, |dir| self.data().holds(dir))))
        };
        Ok(Look { copies, originals: metadata.apps().into_iter().filter_map(original).collect() })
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

    /// What runs now, with the copies noted that can only be told by their number.
    fn table<'a>(&self, profiles: impl IntoIterator<Item = &'a Profile>) -> Result<Table> {
        let mut table = Table::scan()?;
        for profile in profiles {
            if adapter::get(&profile.app).is_some_and(|a| a.renames_itself)
                && let Some(launch) = self.launch_of(profile)
            {
                table.knows(&launch.record, &self.programs_of(profile, Some(&launch)));
            }
        }
        Ok(table)
    }

    /// Where the app of a copy may run from: where it is installed, and where it was started from.
    fn programs_of(&self, profile: &Profile, launch: Option<&Launch>) -> Vec<PathBuf> {
        let places = adapter::get(&profile.app).map(|a| self.places(a)).unwrap_or_default();
        let places = places.into_iter().map(|app| app.executable).chain(launch.and_then(|l| l.exe.clone()));
        places.flat_map(|exe| [paths::canonical(&exe).unwrap_or_else(|_| exe.clone()), exe]).collect()
    }

    fn state_in(&self, table: &Table, profile: &Profile) -> RunState {
        let dir = match self.data().profile_dir(&profile.dir) {
            Ok(dir) => dir.join("d"),
            Err(e) => return RunState::Unknown(e.to_string()),
        };
        let launch = self.launch_of(profile);
        if let Some(Launch { record, .. }) = &launch
            && table.is_renamed(record)
        {
            return RunState::Running(record.pid);
        }
        let programs = self.programs_of(profile, launch.as_ref());
        let state = table.state_of(&dir, launch.as_ref().map(|l| &l.record), &programs);
        let mut lingering = self.lingering.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(state, RunState::Unknown(_)) && !self.left_behind(table, profile).is_empty() {
            // Most are gone in a moment. Some apps have helpers that stay for good, and that is no
            // reason to keep the copy closed.
            let since = *lingering.entry(profile.id).or_insert_with(Instant::now);
            return if since.elapsed() < PATIENCE { state } else { RunState::Stopped };
        }
        lingering.remove(&profile.id);
        state
    }

    /// The same for the eyes: a copy whose app is gone is closed at once, whatever its helpers still
    /// do. Before something happens to its folder, they are waited for.
    fn seen_in(&self, table: &Table, profile: &Profile) -> RunState {
        match self.state_in(table, profile) {
            RunState::Unknown(_) if self.app_is_gone(table, profile) => RunState::Stopped,
            state => state,
        }
    }

    fn app_is_gone(&self, table: &Table, profile: &Profile) -> bool {
        let launch = self.launch_of(profile);
        self.data()
            .profile_dir(&profile.dir)
            .is_ok_and(|dir| table.app_is_gone(&dir.join("d"), launch.as_ref().map(|l| &l.record)))
    }

    /// Waits until one of these programs ends, at most this long, so that it is seen at once when
    /// the person closes a copy in its own window.
    pub fn wait_for_an_end(&self, pids: &[u32], limit: Duration) -> bool {
        process::wait_for_an_end(pids, limit)
    }

    fn left_behind(&self, table: &Table, profile: &Profile) -> Vec<process::Proc> {
        let Ok(folder) = self.data().profile_dir(&profile.dir) else { return Vec::new() };
        let launch = self.launch_of(profile);
        let places = adapter::get(&profile.app).map(|a| self.places(a)).unwrap_or_default();
        let around = |app: AppIdentity| match app.packaging {
            Packaging::MacBundle => vec![app.path],
            _ => app.executable.parent().map(Path::to_owned).into_iter().collect(),
        };
        let places: Vec<PathBuf> = places.into_iter().flat_map(around).collect();
        table.left_behind(&folder, launch.as_ref().map(|l| &l.record), &places)
    }

    /// Before the folder of a closed copy goes, so do the helpers that it left running.
    fn end_left_behind(&self, profile: &Profile) -> Result<()> {
        for helper in self.left_behind(&Table::scan()?, profile) {
            process::stop_ours(&helper, Duration::from_secs(2));
        }
        Ok(())
    }

    /// Helpers need a few seconds to go after the app was closed, so an unclear state gets a chance
    /// to clear up.
    fn settled_state(&self, profile: &Profile) -> Result<RunState> {
        let begin = Instant::now();
        loop {
            let state = self.state_in(&self.table([profile])?, profile);
            if !matches!(state, RunState::Unknown(_)) || begin.elapsed() > PATIENCE + Duration::from_secs(1) {
                return Ok(state);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Before a copy is opened. Helpers that stay are no reason to keep it closed.
    fn state_for_opening(&self, profile: &Profile) -> Result<RunState> {
        let begin = Instant::now();
        loop {
            let table = self.table([profile])?;
            let state = self.state_in(&table, profile);
            if !matches!(state, RunState::Unknown(_)) {
                return Ok(state);
            }
            let gone = self.app_is_gone(&table, profile);
            if begin.elapsed() > if gone { MOMENT } else { PATIENCE } {
                return Ok(if gone { RunState::Stopped } else { state });
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    fn launch_of(&self, profile: &Profile) -> Option<Launch> {
        serde_json::from_slice(&std::fs::read(self.data().run_file(&profile.dir)).ok()?).ok()
    }

    /// Takes the copy's lock and reads its entry again under it. What another request did in the
    /// meantime, such as removing it, is known from then on.
    fn hold(&self, id: Uuid) -> Result<(File, Metadata, Profile)> {
        let first = self.metadata()?.any(id).ok_or_else(missing)?.clone();
        let file = self.lock_folder(&first)?;
        let metadata = self.metadata()?;
        let profile = metadata.any(id).ok_or_else(missing)?.clone();
        if profile.dir != first.dir {
            return Err(Error::Busy(profile.label));
        }
        Ok((file, metadata, profile))
    }

    fn lock_folder(&self, profile: &Profile) -> Result<File> {
        let named = if paths::valid_token(&profile.dir) { profile.dir.clone() } else { profile.id.to_string() };
        let path = self.data().lock_file(&named);
        let file = open_lock(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(std::fs::TryLockError::WouldBlock) => Err(Error::Busy(profile.label.clone())),
            Err(std::fs::TryLockError::Error(e)) => Err(Error::io(path)(e)),
        }
    }

    /// Like `hold`, and only if nothing uses the copy.
    fn hold_closed(&self, id: Uuid) -> Result<(File, Metadata, Profile)> {
        let (lock, metadata, profile) = self.hold(id)?;
        if !metadata.owns_folder(id) {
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
        if adapter.web.is_some() {
            return Err(Error::blocked(format!("{} has no app of its own. Use your browser.", adapter.name)));
        }
        let app = self.find(adapter, None)?;
        let state = || -> Result<RunState> {
            Ok(self.table(&self.metadata()?.profiles)?.original(&app.executable, |dir| self.data().holds(dir)))
        };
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
        // On a Mac a browser goes on running without a window, and says nothing about it.
        let hidden = adapter.web.is_some() && !platform::shows_window(pid);
        Ok(match if hidden { Focus::NoWindow } else { platform::focus(pid) } {
            Focus::Shown => Opened::AlreadyOpen,
            Focus::NoWindow if adapter.hands_over => match process::ask_again(plan)? {
                Asked::HandedOver => Opened::AlreadyOpen,
                Asked::ClosedAgain => Opened::NotShown,
                Asked::Unclear => Opened::PerhapsTwice,
            },
            Focus::NoWindow | Focus::Refused => Opened::NotShown,
        })
    }

    /// Opens an account in its own copy of the app, or brings it forward when it is already open.
    /// Never starts a second copy on the same folder.
    pub fn open(&self, id: Uuid) -> Result<Opened> {
        self.open_as(id, Way::ByItself)
    }

    pub fn open_as(&self, id: Uuid, way: Way) -> Result<Opened> {
        let (_lock, metadata, profile) = self.hold(id)?;
        if metadata.profile(id).is_none() {
            return Err(Error::blocked(format!("{} is put away. Restore it first.", profile.label)));
        }
        let adapter = known(&profile.app)?;
        let state = self.state_for_opening(&profile)?;
        if let RunState::Unknown(why) = state {
            return Err(Error::blocked(why));
        }
        let folder = self.data().profile_dir(&profile.dir)?;
        let app = self.find(adapter, Some(&folder))?;
        let build = adapter.build(&app);
        // macOS asks about a new download the first time, and a copy cannot do anything until then.
        #[cfg(target_os = "macos")]
        if platform::is_unopened(&app.path) {
            return Err(Error::blocked(format!(
                "{} is new on this Mac. Open it once in the usual way and answer what macOS asks. Then try again.",
                if adapter.web.is_some() { browser_name(&app.identifier) } else { adapter.short_name() }
            )));
        }
        // The list may have changed since the button was pressed, in this window or another one.
        if way == Way::Together
            && state == RunState::Stopped
            && let Some(why) = metadata.not_together(id, adapter.revision, &build)
        {
            return Err(Error::Skipped(why.to_owned()));
        }
        // A login that disappeared is not quietly replaced by an empty folder.
        if profile.last_opened.is_some() && !folder.exists() {
            return Err(Error::FolderMissing(profile.label));
        }
        let dir = self.data().create_profile_dir(&profile.dir)?;
        let plan = adapter.plan(&app, &dir)?;
        if let RunState::Running(pid) = state {
            return self.show(adapter, &plan, pid);
        }
        if adapter.web.is_some() {
            let note = dir.join(BROWSER);
            std::fs::write(&note, &app.identifier).map_err(Error::io(&note))?;
        }
        let started = process::start(&plan, SETTLE);
        let check = |kept| Check {
            kept,
            app_version: build.version.clone(),
            revision: adapter.revision,
            os: platform::os_version().to_owned(),
            mark: Some(build.mark.clone()),
            at: now(),
        };
        // A changed app may bring back another account, which no folder can show.
        let changed = profile.separation(adapter.revision, Some(&build)) == Separation::NeedsReview;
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
                if changed && p.sign_in == SignIn::Confirmed {
                    p.sign_in = SignIn::LookAgain;
                }
            })
        })?;
        // The app has just taken its links for itself again.
        let _ = self.tend_links();
        Ok(if started.kept { Opened::Started(started.pid) } else { Opened::Unconfirmed(started.pid) })
    }

    /// The process of a copy, looked up right before something is done to it.
    pub(crate) fn running(&self, id: Uuid) -> Result<Option<(process::Proc, Profile)>> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let table = self.table([profile])?;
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

    /// Closes a copy for good, as its own Quit does. On Windows some apps only put their window away and
    /// go on in the notification area. Without a window nothing in there is waiting for an answer, so
    /// what is left is ended. The login is in the folder and stays.
    pub fn quit(&self, id: Uuid) -> Result<Closed> {
        match self.close(id)? {
            Closed::Background => self.end(id).map(|()| Closed::Gone),
            other => Ok(other),
        }
    }

    /// Ends a copy whatever it is doing. Only after the person confirmed that.
    pub fn end(&self, id: Uuid) -> Result<()> {
        let Some((proc, profile)) = self.running(id)? else { return Ok(()) };
        if process::stop_ours(&proc, Duration::from_secs(3)) {
            return Ok(());
        }
        Err(Error::launch(format!("{} is still running. The system did not end it.", profile.label)))
    }

    /// What the person said about an account. It only counts for the folder they looked at. And
    /// "this is right" only counts if the copy was not opened again since, and if they knew of every
    /// doubt that is saved by now, perhaps from another window.
    pub fn set_sign_in(&self, id: Uuid, answer: SignIn, seen: &Seen) -> Result<()> {
        self.store.update(|m| {
            let now = m.profile(id).ok_or_else(missing)?;
            let same = now.dir == seen.dir;
            let fits = now.last_opened == seen.last_opened && seen.answers.contains(&now.sign_in);
            if !same || (answer == SignIn::Confirmed && !fits) {
                return Err(Error::Outdated);
            }
            with(m, id, |p| p.sign_in = answer)
        })
    }

    // ---- Putting away and removing ------------------------------------------------------------

    /// Takes a copy out of the list with everything it has. `restore` brings it back.
    pub fn put_away(&self, id: Uuid) -> Result<()> {
        let _held = self.hold_closed(id)?;
        self.store.update(|m| {
            let at = m.profiles.iter().position(|p| p.id == id).ok_or_else(missing)?;
            let profile = m.profiles.remove(at);
            m.set_aside.push(SetAside { profile, since: now(), why: Why::Archived, seen: true, contested: false });
            Ok(())
        })
    }

    /// Back into the list. One whose folder another entry ever claimed gets a new, empty one and has
    /// to be signed in again: whose files are in the old one cannot be known. They stay in sight as
    /// an entry of their own.
    pub fn restore(&self, id: Uuid) -> Result<Profile> {
        let _held = self.hold(id)?;
        let mut gone = None;
        let profile = self.with_new_folder(|m, made| {
            let own = m.owns_folder(id);
            let at = m.set_aside.iter().position(|a| a.profile.id == id).ok_or_else(missing)?;
            let SetAside { mut profile, why, since, .. } = m.set_aside.remove(at);
            if !own {
                m.keep_left_behind(&profile, since);
                gone = profile.shortcut.take();
                profile.dir = self.new_folder(m, id, made)?;
                (profile.sign_in, profile.check, profile.last_opened) = (SignIn::Pending, None, None);
            } else if why == Why::LeftBehind {
                (profile.sign_in, profile.check) = (SignIn::Pending, None);
            }
            let taken = |l: &str| m.profiles.iter().any(|p| p.app == profile.app && same_label(&p.label, l));
            profile.label = free_label(&profile.label, taken);
            m.profiles.push(profile.clone());
            Ok(profile)
        })?;
        if let Some(shortcut) = gone {
            remove_shortcut(&shortcut, id);
        }
        Ok(profile)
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
        self.store.recover(use_backup, None)
    }

    /// The answer to a question that was shown. It only counts if nothing changed since.
    pub fn recover_as_asked(&self, use_backup: bool, asked: &Recovery) -> Result<()> {
        self.store.recover(use_backup, Some(asked))
    }

    /// An empty folder for a copy whose own is gone. Its login has to be done again. The folder gets
    /// a new name, so it is never mistaken for the old one if saving the list fails.
    pub fn start_afresh(&self, id: Uuid) -> Result<()> {
        let (_lock, _, before) = self.hold_closed(id)?;
        self.with_new_folder(|m, made| {
            if self.data().profile_dir(&before.dir)?.exists() {
                return Err(Error::blocked("Its folder is there again. Open it as usual."));
            }
            let dir = self.new_folder(m, id, made)?;
            with(m, id, |p| {
                p.dir = dir;
                (p.sign_in, p.check, p.last_opened) = (SignIn::Pending, None, None);
            })
        })?;
        let _ = std::fs::remove_file(self.data().run_file(&before.dir));
        Ok(())
    }

    /// The same copy with a new, empty folder. The folder from before goes to the bin like that of a
    /// removed copy. If the bin refuses it, it comes back into the list as a copy of its own, so
    /// nothing is ever lost.
    pub fn reset(&self, id: Uuid) -> Result<()> {
        let (_lock, metadata, before) = self.hold_closed(id)?;
        if !metadata.owns_folder(id) || metadata.profile(id).is_none() {
            return Err(Error::blocked("Its folder belongs to another entry as well, so it is not emptied."));
        }
        let old = Profile {
            id: Uuid::new_v4(),
            label: format!("{} before the reset", before.label),
            shortcut: None,
            ..before.clone()
        };
        let old_id = old.id;
        self.end_left_behind(&before)?;
        self.with_new_folder(|m, made| {
            let dir = self.new_folder(m, id, made)?;
            m.removing.push(Removal { profile: old, aside: None, permanently: false, begun: false });
            with(m, id, |p| {
                p.dir = dir;
                (p.sign_in, p.check, p.last_opened) = (SignIn::Pending, None, None);
            })
        })?;
        self.passed(Step::Planned)?;
        self.carry_out_removal(old_id)
    }

    pub fn folder_of(&self, id: Uuid) -> Result<PathBuf> {
        self.data().profile_dir(&self.metadata()?.any(id).ok_or_else(missing)?.dir)
    }

    pub fn size_of(&self, id: Uuid) -> Result<u64> {
        let metadata = self.metadata()?;
        if let Some(removal) = metadata.removing.iter().find(|r| r.profile.id == id) {
            return Ok(paths::tree_size(&self.data().holding_place(&removal.profile.dir)));
        }
        Ok(paths::tree_size(&self.folder_of(id)?))
    }

    /// Removes a copy with its folder: to the system bin, or for good when asked to. A folder that
    /// another entry ever claimed stays where it is.
    ///
    /// The plan is saved before anything is touched, and forgotten when all is done. If something
    /// fails on the way, the copy is either whole and back in the list, or shown as half removed.
    pub fn remove(&self, id: Uuid, permanently: bool) -> Result<()> {
        let (_lock, metadata, profile) = self.hold_closed(id)?;
        if !metadata.owns_folder(id) {
            self.store.update(|m| {
                let since = m.aside(id).map_or_else(now, |a| a.since);
                m.profiles.retain(|p| p.id != id);
                m.set_aside.retain(|a| a.profile.id != id);
                m.keep_left_behind(&profile, since);
                Ok(())
            })?;
            profile.shortcut.iter().for_each(|s| remove_shortcut(s, id));
            return Ok(());
        }
        self.end_left_behind(&profile)?;
        let aside = metadata.aside(id).cloned();
        self.store.update(|m| {
            m.profiles.retain(|p| p.id != id);
            m.set_aside.retain(|a| a.profile.id != id);
            m.removing.push(Removal { profile: profile.clone(), aside, permanently, begun: false });
            Ok(())
        })?;
        self.passed(Step::Planned)?;
        self.carry_out_removal(id)
    }

    /// Goes on with a removal that is in the list, wherever it stopped.
    fn carry_out_removal(&self, id: Uuid) -> Result<()> {
        let metadata = self.metadata()?;
        let removal = metadata.removing.iter().find(|r| r.profile.id == id).ok_or_else(missing)?.clone();
        let Removal { profile, permanently, begun, .. } = removal;
        let dir = self.data().profile_dir(&profile.dir)?;
        let holding = self.data().holding_place(&profile.dir);
        // Moving it aside first means nothing can start using it halfway, and a readable name makes
        // it easy to find in the bin.
        let aside = holding.join(format!("RunApart {}", platform::safe_file_name(&profile.label)));
        if dir.exists() && !begun {
            let moved = self.data().holding_dir(&profile.dir).and_then(|_| {
                std::fs::rename(&dir, &aside).map_err(Error::io(&dir))?;
                let link = std::fs::symlink_metadata(&aside).map(|m| paths::is_link(&m)).unwrap_or(true);
                if link {
                    return Err(Error::blocked("The folder changed while it was being removed. Nothing was deleted."));
                }
                Ok(())
            });
            if let Err(e) = moved {
                self.take_back(id)?;
                return Err(e);
            }
        }
        self.passed(Step::Moved)?;
        if platform::exists(&aside) {
            let removed = if permanently {
                self.store.update(|m| {
                    m.removing.iter_mut().filter(|r| r.profile.id == id).for_each(|r| r.begun = true);
                    Ok(())
                })?;
                self.passed(Step::Begun)?;
                paths::remove_tree(&aside).map_err(Error::io(&aside))
            } else {
                self.move_to_bin(&aside)
            };
            if let Err(e) = removed {
                // Whole again after a bin that refused. What was partly deleted is shown as such.
                if !permanently {
                    self.take_back(id)?;
                }
                return Err(e);
            }
        }
        self.passed(Step::Emptied)?;
        let _ = std::fs::remove_dir(&holding);
        let _ = std::fs::remove_file(self.data().run_file(&profile.dir));
        profile.shortcut.iter().for_each(|s| remove_shortcut(s, id));
        self.store.update(|m| {
            m.removing.retain(|r| r.profile.id != id);
            Ok(())
        })
    }

    /// Undoes a removal that has not deleted anything: the folder first, then the line in the list.
    fn take_back(&self, id: Uuid) -> Result<()> {
        let metadata = self.metadata()?;
        let removal = metadata.removing.iter().find(|r| r.profile.id == id).ok_or_else(missing)?;
        let dir = self.data().profile_dir(&removal.profile.dir)?;
        let holding = self.data().holding_place(&removal.profile.dir);
        let inside = std::fs::read_dir(&holding).into_iter().flatten().flatten().next();
        if let Some(inside) = inside {
            if dir.exists() {
                let words = format!(
                    "The folder of {} is there twice, also in {}. Neither was changed.",
                    removal.profile.label,
                    holding.display()
                );
                return Err(Error::blocked(words));
            }
            std::fs::rename(inside.path(), &dir).map_err(Error::io(&dir))?;
        }
        let _ = std::fs::remove_dir(&holding);
        self.store.update(|m| {
            let at = m.removing.iter().position(|r| r.profile.id == id).ok_or_else(missing)?;
            let Removal { profile, aside, .. } = m.removing.remove(at);
            match aside {
                Some(aside) => m.set_aside.push(aside),
                None => m.profiles.push(profile),
            }
            Ok(())
        })
    }

    /// Finishes deleting what a permanent removal left behind. Asked for by the person.
    pub fn finish_removal(&self, id: Uuid) -> Result<()> {
        let removal = self.metadata()?.removing.into_iter().find(|r| r.profile.id == id).ok_or_else(missing)?;
        let _lock = self.lock_folder(&removal.profile)?;
        self.carry_out_removal(id)
    }

    /// Puts right what an interruption left, for example a power cut. Run at the start. Nothing is
    /// deleted here: a removal that had not deleted anything is undone, one that had is shown.
    pub fn finish_interrupted_removals(&self) -> Result<()> {
        let metadata = self.metadata()?;
        let mut trouble = None;
        for removal in &metadata.removing {
            // Another window may be removing it right now.
            let Ok(_held) = self.lock_folder(&removal.profile) else { continue };
            let id = removal.profile.id;
            // It may have finished before this lock was free.
            if !self.metadata()?.removing.iter().any(|r| r.profile.id == id) {
                continue;
            }
            let holding = self.data().holding_place(&removal.profile.dir);
            let held = std::fs::read_dir(&holding).is_ok_and(|mut inside| inside.next().is_some());
            let there = self.data().profile_dir(&removal.profile.dir)?.exists();
            let result = match (there || held, removal.begun) {
                (true, false) => self.take_back(id),
                // Partly deleted: the person decides.
                (true, true) => Ok(()),
                // All gone already, only the list did not know yet.
                (false, _) => self.carry_out_removal(id),
            };
            // One that cannot be put right does not keep the others from it.
            trouble = trouble.or(result.err());
        }
        self.return_folders_of_0_3(&metadata)?;
        trouble.map_or(Ok(()), Err)
    }

    /// Versions up to 0.3.1 kept no plan. Their folders are recognised by their name.
    fn return_folders_of_0_3(&self, metadata: &Metadata) -> Result<()> {
        for entry in std::fs::read_dir(self.data().root().join("bin")).into_iter().flatten().flatten() {
            let Ok(token) = entry.file_name().into_string() else { continue };
            let all = metadata.profiles.iter().chain(metadata.set_aside.iter().map(|a| &a.profile));
            let Some(profile) = all.into_iter().find(|p| p.dir == token) else { continue };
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
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let icon = self.shortcut_icon(&profile.app);
        let path = platform::create_shortcut(&shortcut_name(profile)?, program, id, icon.as_deref())?;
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
        let new = platform::create_shortcut(&name, program, id, self.shortcut_icon(&profile.app).as_deref())
            .map_err(|e| Error::blocked(format!("The shortcut still has the old name. {e}")))?;
        remove_shortcut(old, id);
        self.store.update(|m| with(m, id, |p| p.shortcut = Some(new)))
    }

    /// The icon file for shortcuts of an app: the official one, from the app itself or, for a service,
    /// the picture that was kept of it. Written anew each time, as makers change theirs.
    fn shortcut_icon(&self, app: &str) -> Option<PathBuf> {
        let adapter = adapter::get(app)?;
        let file = self.data().icon_file(app, if cfg!(windows) { "ico" } else { "icns" });
        let own = || {
            let app = self.locate(adapter).into_iter().next().filter(|_| adapter.web.is_none())?;
            platform::save_app_icon(&app.path, &file)
        };
        let kept = || {
            let picture = crate::icon_file::read(&std::fs::read(self.logo_file(app)).ok()?)?;
            crate::icon_file::save(&picture, &file).ok()
        };
        own().or_else(kept);
        Some(file).filter(|f| f.is_file())
    }

    /// Where the picture of an app is kept that came from the web.
    pub fn logo_file(&self, app: &str) -> PathBuf {
        self.data().icon_file(app, "png")
    }

    /// Gives shortcuts from earlier versions their present form and the icon of their app. They kept
    /// working, so one that cannot be changed stays as it is.
    pub fn renew_shortcuts(&self, program: &Path) {
        for profile in self.metadata().map(|m| m.profiles).unwrap_or_default() {
            let Some(old) = profile.shortcut.filter(|s| is_our_shortcut(s, profile.id) && platform::is_old_shortcut(s))
            else {
                continue;
            };
            // A service has its icon later, when RunApart was looking for it.
            if self.shortcut_icon(&profile.app).is_none() {
                continue;
            }
            let aside = old.with_extension("old");
            if std::fs::rename(&old, &aside).is_err() {
                continue;
            }
            let name = old.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let icon = self.shortcut_icon(&profile.app);
            let made = platform::create_shortcut(&name, program, profile.id, icon.as_deref());
            let _ = match made.is_ok_and(|new| new == old) {
                true if aside.is_dir() => paths::remove_tree(&aside),
                true => std::fs::remove_file(&aside),
                false => std::fs::rename(&aside, &old),
            };
        }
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
            let version = if app.adapter.web.is_some() { "in a browser" } else { &app.build.version };
            let state = app.problem.unwrap_or_else(|| format!("version {version}, {accounts} copies"));
            // What somebody added is nobody else's business.
            let name = if app.adapter.is_added() { "An added app" } else { app.adapter.name };
            lines.push((name.to_owned(), state));
        }
        Ok(lines)
    }
}

/// The same app, whatever it is called.
fn same(a: &What, b: &What) -> bool {
    match (a, b) {
        (What::MacApp { bundle: a, .. }, What::MacApp { bundle: b, .. }) => a == b,
        (What::WindowsApp { program: a, .. }, What::WindowsApp { program: b, .. }) => {
            a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
        }
        _ => false,
    }
}

fn shortcut_name(profile: &Profile) -> Result<String> {
    Ok(known(&profile.app)?.title(&profile.label).replace(',', ""))
}

/// As it calls itself, from its identifier or the name of its program.
fn browser_name(identifier: &str) -> &'static str {
    let is = |words: &[&str]| words.iter().any(|w| identifier.eq_ignore_ascii_case(w));
    if is(&["com.google.Chrome", "chrome.exe"]) {
        "Google Chrome"
    } else if is(&["com.microsoft.edgemac", "msedge.exe"]) {
        "Microsoft Edge"
    } else if is(&["com.brave.Browser", "brave.exe"]) {
        "Brave"
    } else {
        "another browser"
    }
}

pub(crate) fn known(id: &str) -> Result<&'static Adapter> {
    adapter::get(id).ok_or_else(|| Error::blocked("This version of RunApart does not support that app."))
}

pub(crate) fn missing() -> Error {
    Error::NotFound("The copy".into())
}

fn with(metadata: &mut Metadata, id: Uuid, change: impl FnOnce(&mut Profile)) -> Result<()> {
    change(metadata.profiles.iter_mut().find(|p| p.id == id).ok_or_else(missing)?);
    Ok(())
}

impl Engine {
    fn move_to_bin(&self, path: &Path) -> Result<()> {
        self.passed(Step::BinRefuses).map_err(|e| Error::Bin(e.to_string()))?;
        match &self.trial.bin {
            Some(bin) => std::fs::rename(path, bin.join(path.file_name().unwrap_or_default())).map_err(Error::io(bin)),
            None => move_to_system_bin(path),
        }
    }
}

fn move_to_system_bin(path: &Path) -> Result<()> {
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
    #[cfg(target_os = "macos")]
    return platform::profile_of_shortcut(path) == Some(id);
    #[cfg(not(target_os = "macos"))]
    false
}

fn remove_shortcut(path: &Path, id: Uuid) {
    if is_our_shortcut(path, id) {
        #[cfg(target_os = "macos")]
        platform::clear_desktop(path);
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
