//! Everything the window can do, with its checks.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use uuid::Uuid;

use crate::adapter::{self, ADAPTERS, Adapter, LaunchPlan};
use crate::error::{Error, Result};
use crate::model::{AppIdentity, Metadata, Profile, ProfileColor, ProfileIcon, Settings, now};
use crate::paths::{self, DataRoot};
use crate::platform;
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
    executable: PathBuf,
    /// Why it cannot be used, for example a missing signature.
    pub problem: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    Started(u32),
    AlreadyOpen,
}

impl Installed {
    /// For drawing the window in tests.
    #[doc(hidden)]
    pub fn example(id: &str, problem: Option<&str>) -> Self {
        let adapter = adapter::get(id).expect("a supported app");
        let (version, path) = ("1.0".into(), PathBuf::from(format!("/Applications/{}.app", adapter.name)));
        Self { adapter, version, executable: path.clone(), path, problem: problem.map(str::to_owned) }
    }
}

impl Engine {
    pub fn open_default() -> Result<Self> {
        Ok(Self::new(DataRoot::default_location()?))
    }

    pub fn new(data: DataRoot) -> Self {
        Self { store: Store::new(data), stand_ins: HashMap::new() }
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

    fn find(&self, adapter: &'static Adapter) -> Option<Result<AppIdentity>> {
        if let Some(app) = self.stand_ins.get(adapter.id) {
            return Some(Ok(app.clone()));
        }
        platform::find(adapter).map(|found| found.and_then(|app| adapter.check_maker(&app).map(|()| app)))
    }

    /// The supported apps that are installed, in a fixed order.
    pub fn installed(&self) -> Vec<Installed> {
        let look = |adapter| {
            let (app, problem) = match self.find(adapter)? {
                Ok(app) => (Some(app), None),
                Err(e) => (None, Some(e.to_string())),
            };
            let (version, path, executable) = app.map(|a| (a.version, a.path, a.executable)).unwrap_or_default();
            Some(Installed { adapter, version, path, executable, problem })
        };
        ADAPTERS.iter().filter_map(look).collect()
    }

    // ---- Accounts -----------------------------------------------------------------------------

    /// A new copy with the next free name, so nobody has to fill in anything first.
    pub fn create_next(&self, app: &str) -> Result<Profile> {
        let metadata = self.metadata()?;
        let existing: Vec<_> = metadata.profiles.iter().filter(|p| p.app == app).collect();
        self.create(app, &Draft::suggestion(known(app)?, &existing))
    }

    /// Adds an account with an empty folder. Nothing is opened and the normal app is not touched.
    pub fn create(&self, app: &str, draft: &Draft) -> Result<Profile> {
        let adapter = known(app)?;
        let label = clean_label(&draft.label)?;
        self.store.update(|m| {
            if m.profiles.iter().any(|p| p.app == app && same_label(&p.label, &label)) {
                return Err(Error::invalid(format!("{} already has a copy called {label}.", adapter.name)));
            }
            let mut dir = paths::new_token();
            while m.profiles.iter().any(|p| p.dir == dir) || self.data().profile_dir(&dir)?.exists() {
                dir = paths::new_token();
            }
            self.data().create_profile_dir(&dir)?;
            let profile = Profile {
                id: Uuid::new_v4(),
                app: app.to_owned(),
                label,
                color: draft.color,
                icon: draft.icon,
                dir,
                created_at: now(),
                last_opened: None,
                shortcut: None,
            };
            m.profiles.push(profile.clone());
            Ok(profile)
        })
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

    pub fn states(&self) -> Result<HashMap<Uuid, RunState>> {
        let metadata = self.metadata()?;
        let table = Table::scan()?;
        Ok(metadata.profiles.iter().map(|p| (p.id, self.state_in(&table, p))).collect())
    }

    /// Which of these apps the person has open in the normal way, outside RunApart.
    pub fn originals_running(&self, apps: &[Installed]) -> Result<HashSet<&'static str>> {
        let table = Table::scan()?;
        let ours = self.our_copies(&table)?;
        let open = |app: &&Installed| table.of_app(&app.executable).iter().any(|p| !ours.contains(&p.pid));
        Ok(apps.iter().filter(open).map(|app| app.adapter.id).collect())
    }

    /// Opens the app the way the person always uses it, or brings it forward. On macOS its own icon
    /// only brings forward whichever copy is open, so this cannot be left to the Dock.
    pub fn open_normal(&self, app: &str) -> Result<()> {
        let adapter = known(app)?;
        let app = self.find(adapter).ok_or_else(|| Error::NotFound(adapter.name.to_owned()))??;
        let normal = || -> Result<Option<u32>> {
            let table = Table::scan()?;
            let ours = self.our_copies(&table)?;
            Ok(table.of_app(&app.executable).iter().map(|p| p.pid).find(|pid| !ours.contains(pid)))
        };
        if normal()?.is_some_and(platform::focus) {
            return Ok(());
        }
        platform::spawn(&LaunchPlan::normal(&app))?;
        let begin = Instant::now();
        while begin.elapsed() < PATIENCE {
            if normal()?.is_some() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        Err(Error::launch(format!("{} did not open.", adapter.name)))
    }

    /// Asks a copy to quit, like its own menu does. It may ask about unsaved work first.
    pub fn close(&self, id: Uuid) -> Result<()> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let table = Table::scan()?;
        let RunState::Running(pid) = self.state_in(&table, profile) else { return Ok(()) };
        let Some(proc) = table.by_pid(pid) else { return Ok(()) };
        platform::ask_to_close(pid);
        if process::wait_gone(proc, Duration::from_secs(8)) {
            return Ok(());
        }
        if platform::has_window(pid) {
            let label = &profile.label;
            return Err(Error::blocked(format!(
                "{label} is still open. It may be waiting for an answer in its window."
            )));
        }
        // Its window is closed, but it stays in the notification area.
        process::stop_ours(proc, Duration::from_secs(2));
        Ok(())
    }

    fn our_copies(&self, table: &Table) -> Result<HashSet<u32>> {
        let metadata = self.metadata()?;
        let running = metadata.profiles.iter().filter_map(|p| match self.state_in(table, p) {
            RunState::Running(pid) => Some(pid),
            _ => None,
        });
        Ok(running.collect())
    }

    fn state_in(&self, table: &Table, profile: &Profile) -> RunState {
        match self.data().profile_dir(&profile.dir) {
            Ok(dir) => table.state(&dir.join("d"), self.run_record(profile).as_ref()),
            Err(e) => RunState::Unknown(e.to_string()),
        }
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

    fn run_record(&self, profile: &Profile) -> Option<RunRecord> {
        serde_json::from_slice(&std::fs::read(self.data().run_file(&profile.dir)).ok()?).ok()
    }

    fn lock(&self, profile: &Profile) -> Result<File> {
        let file = open_lock(&self.data().lock_file(&profile.dir))?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(std::fs::TryLockError::WouldBlock) => Err(Error::Busy(profile.label.clone())),
            Err(std::fs::TryLockError::Error(e)) => Err(Error::io(self.data().lock_file(&profile.dir))(e)),
        }
    }

    /// Opens an account in its own copy of the app, or brings it forward when it is already open.
    /// Never starts a second copy on the same folder.
    pub fn open(&self, id: Uuid) -> Result<Opened> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let adapter = known(&profile.app)?;
        let _lock = self.lock(profile)?;
        let state = self.settled_state(profile)?;
        if let RunState::Unknown(why) = state {
            return Err(Error::blocked(why));
        }
        let app = self.find(adapter).ok_or_else(|| Error::NotFound(adapter.name.to_owned()))??;
        let dir = self.data().create_profile_dir(&profile.dir)?;
        let plan = adapter.plan(&app, &dir, platform::home_dir().as_deref())?;
        if let RunState::Running(pid) = state {
            // A window hidden in the notification area comes back when the app is asked again on
            // the same folder: it passes the request to the copy that is already open.
            if !platform::focus(pid) {
                platform::spawn(&plan)?;
            }
            return Ok(Opened::AlreadyOpen);
        }
        let proc = process::start(&plan, SETTLE)?;
        let record = RunRecord { pid: proc.pid, start: proc.start };
        let file = self.data().run_file(&profile.dir);
        std::fs::write(&file, serde_json::to_vec(&record).unwrap_or_default()).map_err(Error::io(&file))?;
        self.store.update(|m| with(m, id, |p| p.last_opened = Some(now())))?;
        Ok(Opened::Started(proc.pid))
    }

    fn require_closed(&self, id: Uuid) -> Result<Profile> {
        let profile = self.metadata()?.profile(id).ok_or_else(missing)?.clone();
        match self.settled_state(&profile)? {
            RunState::Stopped => Ok(profile),
            RunState::Running(_) => Err(Error::blocked(format!("Close {} first.", profile.label))),
            RunState::Unknown(why) => Err(Error::blocked(why)),
        }
    }

    pub fn size_of(&self, id: Uuid) -> Result<u64> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        Ok(paths::tree_size(&self.data().profile_dir(&profile.dir)?))
    }

    /// Removes an account with its folder: to the system bin, or for good when asked to.
    pub fn remove(&self, id: Uuid, permanently: bool) -> Result<()> {
        let profile = self.require_closed(id)?;
        let _lock = self.lock(&profile)?;
        let dir = self.data().profile_dir(&profile.dir)?;
        if dir.exists() {
            // Moving it aside first means nothing can start using it halfway, and a readable name
            // makes it easy to find in the bin.
            let holding = self.data().holding_dir()?;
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
            if let Err(e) = removed {
                if aside.exists() {
                    let _ = std::fs::rename(&aside, &dir);
                }
                let _ = std::fs::remove_dir(&holding);
                return Err(e);
            }
            let _ = std::fs::remove_dir(&holding);
        }
        if let Some(shortcut) = &profile.shortcut {
            remove_shortcut(shortcut, id);
        }
        let _ = std::fs::remove_file(self.data().run_file(&profile.dir));
        self.store.update(|m| {
            m.profiles.retain(|p| p.id != id);
            Ok(())
        })
    }

    pub fn create_shortcut(&self, id: Uuid, program: &Path) -> Result<PathBuf> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let name = known(&profile.app)?.title(&profile.label).replace(',', "");
        let path = platform::create_shortcut(&name, program, id)?;
        self.store.update(|m| with(m, id, |p| p.shortcut = Some(path.clone())))?;
        Ok(path)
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
        .map_err(|e| Error::launch(format!("It could not be moved to the bin ({e}). Nothing was deleted.")))
}

/// Only removes a file that RunApart wrote for this exact account.
fn remove_shortcut(path: &Path, id: Uuid) {
    let script = path.join("Contents/MacOS/open-profile");
    if std::fs::read_to_string(&script).is_ok_and(|s| s.contains(&id.to_string())) {
        let _ = paths::remove_tree(path);
    } else if path.extension().is_some_and(|e| e == "lnk") {
        let needle: Vec<u8> = id.to_string().encode_utf16().flat_map(u16::to_le_bytes).collect();
        if std::fs::read(path).is_ok_and(|bytes| bytes.windows(needle.len()).any(|w| w == needle)) {
            let _ = std::fs::remove_file(path);
        }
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
