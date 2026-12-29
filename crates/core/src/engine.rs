//! Every action a person can take, with its checks. Used by the window app and the command line.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use uuid::Uuid;

use crate::adapter::{self, Adapter, Gate, Mechanism, Target};
use crate::catalog::{Catalog, Entry, Surface};
use crate::error::{Error, Result};
use crate::model::{
    AppEntry, AppIdentity, Evidence, Metadata, Method, Outcome, Profile, ProfileColor, ProfileIcon, Route, RouteKind,
    SignIn, Workspace, WorkspaceItem, now,
};
use crate::paths::{self, DataRoot};
use crate::platform;
use crate::process::{self, RunRecord, RunState, Table};
use crate::separation::{self, Progress, Verdict};
use crate::site::Site;
use crate::store::{Store, open_lock};
use crate::text::{clean_label, same_label};

/// More at once is almost certainly a typing mistake.
pub const MAX_BATCH: usize = 50;
/// Below this, starting another app is likely to slow the whole computer.
pub const LOW_MEMORY: u64 = 1_500_000_000;

#[derive(Clone, Debug)]
pub struct Engine {
    store: Store,
    /// Set by tests. Normal use always takes the system's own location.
    normal_dir: Option<PathBuf>,
}

/// Whether a route may be used right now, and if not, why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readiness {
    Ready(Evidence),
    /// No result for this exact build. `previous` is the version that was checked before.
    NeedsCheck {
        previous: Option<String>,
    },
    Failed(Evidence),
    Held(String),
    Documented,
    NotInstalled,
}

impl Readiness {
    pub fn summary(&self) -> String {
        match self {
            Self::Ready(e) => format!("Checked on version {}", e.app_version),
            Self::NeedsCheck { previous: Some(v) } => {
                format!("Updated since the last check (version {v})")
            }
            Self::NeedsCheck { previous: None } => "Needs a separation check".into(),
            Self::Failed(e) => e.detail.clone(),
            Self::Held(why) => why.clone(),
            Self::Documented => "The maker documents this setting. Sign-in separation is not tested.".into(),
            Self::NotInstalled => "Not installed on this computer".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Inspection {
    pub app: AppIdentity,
    pub adapter: Option<&'static Adapter>,
    pub readiness: Readiness,
    /// A website from the same maker. Offered, never opened without being chosen.
    pub website: Option<&'static Entry>,
}

#[derive(Clone, Debug)]
pub struct BrowserOption {
    pub adapter: &'static Adapter,
    pub app: Option<AppIdentity>,
    pub readiness: Readiness,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub label: String,
    pub color: ProfileColor,
    pub icon: ProfileIcon,
}

impl Draft {
    /// Sensible, visibly different starting values.
    pub fn suggestions(count: usize) -> Vec<Self> {
        const NAMES: [(&str, ProfileIcon); 3] =
            [("Personal", ProfileIcon::Person), ("Work", ProfileIcon::Briefcase), ("Client", ProfileIcon::Handshake)];
        (0..count)
            .map(|i| {
                let (label, icon) = NAMES.get(i).map_or_else(
                    || (format!("Profile {}", i + 1), ProfileIcon::Letter),
                    |(name, icon)| ((*name).to_owned(), *icon),
                );
                Self { label, icon, color: ProfileColor::ALL[i % ProfileColor::ALL.len()] }
            })
            .collect()
    }
}

/// What the new profiles are for.
#[derive(Clone, Debug)]
pub enum Source {
    /// An installed app, looked at with [`Engine::inspect`].
    App(PathBuf),
    /// A reviewed website from the catalog, opened in the given browser.
    Preset { id: String, browser: String },
    /// Any other public website the person confirmed.
    Website { site: Site, name: String, browser: String },
    /// A terminal tool.
    Terminal { adapter: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    Started(u32),
    AlreadyOpen { focused: bool },
}

#[derive(Clone, Debug)]
pub struct PreviewItem {
    pub profile: Profile,
    pub app_name: String,
    pub folder: Option<PathBuf>,
    pub running: bool,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Preview {
    pub items: Vec<PreviewItem>,
    pub warnings: Vec<String>,
}

impl Engine {
    pub fn open_default() -> Result<Self> {
        Ok(Self::new(DataRoot::default_location()?))
    }

    pub fn new(data: DataRoot) -> Self {
        data.sweep_checks();
        Self { store: Store::new(data), normal_dir: None }
    }

    #[doc(hidden)]
    pub fn with_normal_dir(mut self, dir: PathBuf) -> Self {
        self.normal_dir = Some(dir);
        self
    }

    pub fn data(&self) -> &DataRoot {
        self.store.data()
    }

    pub fn metadata(&self) -> Result<Metadata> {
        self.store.read()
    }

    pub fn update_settings(&self, change: impl FnOnce(&mut crate::model::Settings)) -> Result<()> {
        self.store.update(|m| {
            change(&mut m.settings);
            Ok(())
        })
    }

    // ---- Looking at apps ----------------------------------------------------------------------

    /// Reads what an app is. Never runs it.
    pub fn inspect(&self, path: &Path) -> Result<Inspection> {
        let app = platform::inspect(path)?;
        let adapter = adapter::recognise(&app)?;
        let metadata = self.metadata()?;
        let readiness = match adapter {
            Some(adapter) => readiness(&metadata, adapter, &app),
            None => Readiness::Held(
                "RunApart does not know how this app keeps its accounts, so it will not open a second copy. You can ask for it with an app request.".into(),
            ),
        };
        let website = related_website(adapter, &app.name);
        Ok(Inspection { app, adapter, readiness, website })
    }

    pub fn browsers(&self) -> Result<Vec<BrowserOption>> {
        let metadata = self.metadata()?;
        Ok(adapter::browsers()
            .map(|adapter| match self.locate(&metadata, adapter) {
                Ok(app) => BrowserOption { adapter, readiness: readiness(&metadata, adapter, &app), app: Some(app) },
                Err(Error::NotFound(_)) => BrowserOption { adapter, app: None, readiness: Readiness::NotInstalled },
                Err(e) => BrowserOption { adapter, app: None, readiness: Readiness::Held(e.to_string()) },
            })
            .collect())
    }

    /// Finds the adapter's app where it was last seen or in its usual places, and identifies it
    /// again. A swapped or re-signed app is refused here.
    pub fn locate(&self, metadata: &Metadata, adapter: &Adapter) -> Result<AppIdentity> {
        // A path inside a version folder goes stale with the next update, so it is looked up again.
        let versioned = |p: &Path| {
            p.components().any(|c| c.as_os_str().to_str().is_some_and(|c| c.starts_with("app-") && c.contains('.')))
        };
        let remembered =
            metadata.installs.get(adapter.id).map(|a| a.path.clone()).filter(|p| p.exists() && !versioned(p));
        let path = remembered
            .or_else(|| platform::find_installed(adapter))
            .ok_or_else(|| Error::NotFound(adapter.name.to_owned()))?;
        let app = platform::inspect(&path)?;
        if adapter.matches(&app)? {
            Ok(app)
        } else {
            Err(Error::blocked(format!("{} is not {} any more. Choose the app again.", path.display(), adapter.name)))
        }
    }

    pub fn readiness_of(&self, adapter: &Adapter) -> Result<Readiness> {
        let metadata = self.metadata()?;
        if let Gate::Hold(why) = adapter.gate {
            return Ok(Readiness::Held(why.to_owned()));
        }
        if adapter.route == RouteKind::Terminal {
            return Ok(match find_command(adapter) {
                Some(_) => Readiness::Documented,
                None => Readiness::NotInstalled,
            });
        }
        match self.locate(&metadata, adapter) {
            Ok(app) => Ok(readiness(&metadata, adapter, &app)),
            Err(Error::NotFound(_)) => Ok(Readiness::NotInstalled),
            Err(e) => Ok(Readiness::Held(e.to_string())),
        }
    }

    // ---- Checking -----------------------------------------------------------------------------

    /// Runs the separation check for an adapter and stores the result for this exact build.
    pub fn check(&self, adapter_id: &str, profiles: usize, progress: Progress<'_>) -> Result<Evidence> {
        let adapter = known(adapter_id)?;
        let method = match adapter.gate {
            Gate::BrowserCheck => Method::BrowserFixture,
            Gate::LaunchCheck => Method::LaunchCheck,
            Gate::Documented => {
                return Err(Error::invalid(format!(
                    "{} is started in your own terminal, so there is no automatic check.",
                    adapter.name
                )));
            }
            Gate::Hold(why) => return Err(Error::blocked(why)),
        };
        let app = self.locate(&self.metadata()?, adapter)?;
        let _lock = self.lock(&format!("check-{}", adapter.id), "The check")?;
        self.require_no_policy(adapter)?;
        let verdict = match method {
            Method::BrowserFixture => {
                separation::check_browser(adapter, &app, self.data(), profiles.clamp(2, 5), progress)?
            }
            _ => {
                let normal = self.normal_dir.clone().or_else(|| platform::normal_data_dir(adapter));
                separation::check_desktop(adapter, &app, self.data(), normal, progress)?
            }
        };
        self.record(adapter, &app, method, verdict)
    }

    fn record(&self, adapter: &Adapter, app: &AppIdentity, method: Method, verdict: Verdict) -> Result<Evidence> {
        let (os, arch) = platform::os_and_arch();
        let evidence = Evidence {
            adapter: adapter.id.to_owned(),
            revision: adapter.revision,
            app_version: app.version.clone(),
            os: os.to_owned(),
            arch: arch.to_owned(),
            method,
            outcome: verdict.outcome,
            detail: verdict.detail,
            at: now(),
        };
        self.store.update(|m| {
            // A new check replaces earlier results for the same build, including a reported mix-up:
            // the person chose to test again.
            m.evidence.retain(|e| !(e.adapter == evidence.adapter && e.app_version == evidence.app_version));
            m.evidence.push(evidence.clone());
            let extra = m.evidence.len().saturating_sub(200);
            m.evidence.drain(..extra);
            m.installs.insert(adapter.id.to_owned(), app.clone());
            Ok(())
        })?;
        Ok(evidence)
    }

    fn require_no_policy(&self, adapter: &Adapter) -> Result<()> {
        match platform::managed_data_folder(adapter) {
            Some(_) => Err(Error::blocked(format!(
                "Your organisation sets one fixed data folder for {}. Every profile would share it, so RunApart will not use this browser.",
                adapter.name
            ))),
            None => Ok(()),
        }
    }

    // ---- Profiles -----------------------------------------------------------------------------

    /// Creates empty profiles. Nothing is opened and the original app is not touched.
    pub fn create(&self, source: &Source, drafts: &[Draft]) -> Result<Vec<Profile>> {
        if drafts.is_empty() {
            return Err(Error::invalid("Choose at least one profile."));
        }
        if drafts.len() > MAX_BATCH {
            return Err(Error::invalid(format!("Create up to {MAX_BATCH} profiles at a time.")));
        }
        let drafts = drafts
            .iter()
            .map(|d| Ok(Draft { label: clean_label(&d.label)?, ..d.clone() }))
            .collect::<Result<Vec<_>>>()?;

        let (app, route, install) = self.resolve(source)?;
        self.store.update(|m| {
            let mut created: Vec<Profile> = Vec::new();
            for draft in &drafts {
                let taken =
                    m.profiles.iter().chain(&created).any(|p| {
                        p.app == app.key && p.route.kind() == route.kind() && same_label(&p.label, &draft.label)
                    });
                if taken {
                    return Err(Error::invalid(format!("{} already has a profile called {}.", app.name, draft.label)));
                }
                let mut token = paths::new_token();
                while m.profiles.iter().chain(&created).any(|p| p.dir == token)
                    || self.data().profile_dir(&token)?.exists()
                {
                    token = paths::new_token();
                }
                created.push(Profile {
                    id: Uuid::new_v4(),
                    app: app.key.clone(),
                    label: draft.label.clone(),
                    color: draft.color,
                    icon: draft.icon,
                    route: route.clone(),
                    dir: token,
                    created_at: now(),
                    archived_at: None,
                    last_opened: None,
                    sign_in: SignIn::NotConfirmed,
                    favorite: false,
                    shortcut: None,
                });
            }
            for profile in &created {
                self.data().create_profile_dir(&profile.dir)?;
            }
            if !m.apps.iter().any(|a| a.key == app.key) {
                m.apps.push(app.clone());
            }
            if let Some(install) = &install {
                m.installs.insert(route.adapter().to_owned(), install.clone());
            }
            m.profiles.extend(created.iter().cloned());
            Ok(created)
        })
    }

    fn resolve(&self, source: &Source) -> Result<(AppEntry, Route, Option<AppIdentity>)> {
        let browser = |id: &str| -> Result<String> {
            let adapter = known(id)?;
            if adapter.route != RouteKind::Web {
                return Err(Error::invalid(format!("{} is not a browser.", adapter.name)));
            }
            self.locate(&self.metadata()?, adapter)?;
            Ok(adapter.id.to_owned())
        };
        let entry = |key: &str, name: &str| AppEntry { key: key.to_owned(), name: name.to_owned() };
        match source {
            Source::App(path) => {
                let found = self.inspect(path)?;
                let adapter = found.adapter.ok_or_else(|| Error::blocked(found.readiness.summary()))?;
                if adapter.route == RouteKind::Web {
                    return Err(Error::invalid(format!(
                        "{} is used to open websites. Choose Add website and pick the service you need.",
                        adapter.name
                    )));
                }
                if let Readiness::Held(why) = &found.readiness {
                    return Err(Error::blocked(why.clone()));
                }
                let route = Route::Desktop { adapter: adapter.id.to_owned() };
                Ok((entry(adapter.product, adapter.product_name), route, Some(found.app)))
            }
            Source::Preset { id, browser: chosen } => {
                let record = Catalog::built_in()
                    .get(id)
                    .filter(|e| e.surface == Surface::Web && crate::catalog::REVIEWED_WEB.contains(&e.id.as_str()))
                    .ok_or_else(|| {
                        Error::invalid("This website has no reviewed address. Add it as a website instead.")
                    })?;
                let site = Site::parse(record.candidate_url.as_deref().unwrap_or_default())?;
                Ok((entry(&record.id, &record.name), Route::Web { adapter: browser(chosen)?, url: site.url }, None))
            }
            Source::Website { site, name, browser: chosen } => {
                // Parsed again, so a caller cannot slip in an address that was never checked.
                let site = Site::parse(&site.url)?;
                let name = clean_label(name)?;
                Ok((
                    entry(&format!("site:{}", site.host), &name),
                    Route::Web { adapter: browser(chosen)?, url: site.url },
                    None,
                ))
            }
            Source::Terminal { adapter: id } => {
                let adapter = known(id)?;
                if adapter.route != RouteKind::Terminal {
                    return Err(Error::invalid(format!("{} is not a terminal tool.", adapter.name)));
                }
                Ok((entry(adapter.product, adapter.product_name), Route::Terminal { adapter: id.clone() }, None))
            }
        }
    }

    pub fn edit(&self, id: Uuid, draft: &Draft) -> Result<()> {
        let label = clean_label(&draft.label)?;
        self.store.update(|m| {
            let this = m.profile(id).cloned().ok_or_else(missing)?;
            if m.profiles.iter().any(|p| {
                p.id != id && p.app == this.app && p.route.kind() == this.route.kind() && same_label(&p.label, &label)
            }) {
                return Err(Error::invalid(format!("Another profile is already called {label}.")));
            }
            with(m, id, |p| {
                p.label = label;
                p.color = draft.color;
                p.icon = draft.icon;
            })
        })
    }

    pub fn set_favorite(&self, id: Uuid, favorite: bool) -> Result<()> {
        self.store.update(|m| with(m, id, |p| p.favorite = favorite))
    }

    /// Desktop apps whose normal copy is open right now, outside RunApart. Only for display.
    pub fn originals_running(&self) -> Result<std::collections::HashSet<String>> {
        let metadata = self.metadata()?;
        let table = Table::scan()?;
        let root = self.data().root().to_string_lossy().into_owned();
        Ok(metadata
            .installs
            .iter()
            .filter(|(id, app)| {
                adapter::get(id).is_some_and(|a| a.route == RouteKind::Desktop)
                    && table
                        .of_app(&app.executable)
                        .iter()
                        .any(|p| !p.args.iter().any(|a| a.to_string_lossy().contains(&root)))
            })
            .map(|(id, _)| id.clone())
            .collect())
    }

    pub fn states(&self) -> Result<HashMap<Uuid, RunState>> {
        let metadata = self.metadata()?;
        let table = Table::scan()?;
        Ok(metadata.profiles.iter().map(|p| (p.id, self.state_in(&table, p))).collect())
    }

    fn state_in(&self, table: &Table, profile: &Profile) -> RunState {
        let dir = match self.data().profile_dir(&profile.dir) {
            Ok(dir) => dir.join("d"),
            Err(e) => return RunState::Unknown(e.to_string()),
        };
        if profile.route.kind() == RouteKind::Terminal {
            // A held lock is the sign of a running session: `run_terminal` keeps it.
            return match self.lock(&profile.dir, &profile.label) {
                Ok(_) => RunState::Stopped,
                Err(_) => RunState::Unknown("In use in a terminal window.".into()),
            };
        }
        table.state(&dir, self.run_record(profile).as_ref())
    }

    fn run_record(&self, profile: &Profile) -> Option<RunRecord> {
        serde_json::from_slice(&std::fs::read(self.data().run_file(&profile.dir)).ok()?).ok()
    }

    fn lock(&self, name: &str, what: &str) -> Result<File> {
        let file = open_lock(&self.data().lock_file(name))?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(std::fs::TryLockError::WouldBlock) => Err(Error::Busy(what.to_owned())),
            Err(std::fs::TryLockError::Error(e)) => Err(Error::io(self.data().lock_file(name))(e)),
        }
    }

    /// Opens a profile, or brings it forward when it is already open. Never starts a second copy
    /// on the same folder.
    pub fn open(&self, id: Uuid, folder: Option<&Path>) -> Result<Opened> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        if profile.archived_at.is_some() {
            return Err(Error::invalid(format!("{} is archived. Restore it first.", profile.label)));
        }
        let adapter = known(profile.route.adapter())?;
        if adapter.route == RouteKind::Terminal {
            return Err(Error::invalid(format!(
                "{} opens in your terminal. Copy its command and run it there.",
                profile.label
            )));
        }
        let _lock = self.lock(&profile.dir, &profile.label)?;
        match self.state_in(&Table::scan()?, profile) {
            RunState::Running(pid) => {
                return Ok(Opened::AlreadyOpen { focused: platform::focus(pid) });
            }
            RunState::Unknown(why) => return Err(Error::blocked(why)),
            RunState::Stopped => {}
        }
        let app = self.locate(&metadata, adapter)?;
        self.require_no_policy(adapter)?;
        match readiness(&metadata, adapter, &app) {
            Readiness::Ready(_) => {}
            Readiness::NeedsCheck { .. } => {
                return Err(Error::CheckNeeded {
                    adapter: adapter.id.to_owned(),
                    app: adapter.name.to_owned(),
                    version: app.version,
                });
            }
            other => return Err(Error::blocked(other.summary())),
        }
        let window = format!("{} ({})", profile.label, metadata.app_name(&profile.app));
        let target = match (&profile.route, folder) {
            (Route::Web { url, .. }, None) => Target::Url { url, window: &window },
            (_, Some(folder)) => Target::Folder(folder),
            _ => Target::Nothing,
        };
        let dir = self.data().create_profile_dir(&profile.dir)?;
        let plan = adapter.plan(&app, &dir, target)?;
        let settle = Duration::from_millis(if adapter.route == RouteKind::Web { 1_000 } else { 3_000 });
        let proc = process::start(&plan, settle)?;
        let record = RunRecord { pid: proc.pid, start: proc.start };
        let file = self.data().run_file(&profile.dir);
        std::fs::write(&file, serde_json::to_vec(&record).unwrap_or_default()).map_err(Error::io(&file))?;
        self.store.update(|m| {
            m.installs.insert(adapter.id.to_owned(), app);
            with(m, id, |p| p.last_opened = Some(now()))
        })?;
        Ok(Opened::Started(proc.pid))
    }

    /// Records where the person saw the sign-in arrive.
    pub fn report_sign_in(&self, id: Uuid, answer: SignIn) -> Result<()> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let adapter = known(profile.route.adapter())?;
        // For a desktop app this means that the sign-in route itself is not reliable, so the whole
        // adapter stops. For a website it is one link that opened in the normal browser.
        if answer == SignIn::WrongWindow && adapter.route == RouteKind::Desktop {
            let app = self.locate(&metadata, adapter)?;
            self.record(
                adapter,
                &app,
                Method::SignInReport,
                Verdict {
                    outcome: Outcome::Fail,
                    detail: format!(
                        "A sign-in for one {} profile arrived in another window. Check which account each window shows before you use them.",
                        adapter.name
                    ),
                },
            )?;
        }
        self.store.update(|m| with(m, id, |p| p.sign_in = answer))
    }

    pub fn archive(&self, id: Uuid) -> Result<()> {
        self.require_stopped(id)?;
        self.store.update(|m| with(m, id, |p| p.archived_at = Some(now())))
    }

    pub fn restore(&self, id: Uuid) -> Result<()> {
        self.store.update(|m| with(m, id, |p| p.archived_at = None))
    }

    fn require_stopped(&self, id: Uuid) -> Result<Profile> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?.clone();
        match self.state_in(&Table::scan()?, &profile) {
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

    /// Removes an archived profile's folder: to the system bin, or for good when asked to.
    pub fn remove(&self, id: Uuid, permanently: bool) -> Result<()> {
        let profile = self.require_stopped(id)?;
        if profile.archived_at.is_none() {
            return Err(Error::invalid(format!("Archive {} first.", profile.label)));
        }
        let _lock = self.lock(&profile.dir, &profile.label)?;
        let dir = self.data().profile_dir(&profile.dir)?;
        if dir.exists() {
            // Moving it aside first means nothing can start using it halfway, and a readable name
            // makes it easy to find in the bin.
            let holding = self.data().check_dir()?;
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
            m.workspaces.iter_mut().for_each(|w| w.items.retain(|i| i.profile != id));
            m.apps.retain(|a| m.profiles.iter().any(|p| p.app == a.key));
            Ok(())
        })
    }

    pub fn create_shortcut(&self, id: Uuid, program: &Path) -> Result<PathBuf> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        if profile.route.kind() == RouteKind::Terminal {
            return Err(Error::invalid("Terminal tools open in your terminal, so they have no shortcut."));
        }
        let name = format!("{} {}", metadata.app_name(&profile.app), profile.label);
        let path = platform::create_shortcut(&name, program, id)?;
        self.store.update(|m| with(m, id, |p| p.shortcut = Some(path.clone())))?;
        Ok(path)
    }

    // ---- Terminal tools -----------------------------------------------------------------------

    /// Runs a terminal tool in this terminal with the profile's own folder. Returns its exit code.
    pub fn run_terminal(&self, id: Uuid, args: &[std::ffi::OsString]) -> Result<i32> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        let adapter = known(profile.route.adapter())?;
        let Mechanism::Terminal { variable, .. } = adapter.mechanism else {
            return Err(Error::invalid(format!("{} is not a terminal tool.", profile.label)));
        };
        if profile.archived_at.is_some() {
            return Err(Error::invalid(format!("{} is archived. Restore it first.", profile.label)));
        }
        let program = find_command(adapter).ok_or_else(|| Error::NotFound(adapter.name.to_owned()))?;
        let _lock = self.lock(&profile.dir, &profile.label)?;
        let dir = self.data().create_profile_dir(&profile.dir)?.join("d");
        paths::create_private(&dir)?;
        let mut command = std::process::Command::new(&program);
        for (name, _) in std::env::vars_os() {
            if name.to_str().is_some_and(platform::must_not_inherit) {
                command.env_remove(name);
            }
        }
        self.store.update(|m| with(m, id, |p| p.last_opened = Some(now())))?;
        let status = command.args(args).env(variable, &dir).status().map_err(Error::io(&program))?;
        Ok(status.code().unwrap_or(1))
    }

    // ---- Workspaces ---------------------------------------------------------------------------

    pub fn save_workspace(&self, id: Option<Uuid>, name: &str, items: Vec<WorkspaceItem>) -> Result<Uuid> {
        let name = clean_label(name)?;
        if items.is_empty() {
            return Err(Error::invalid("Choose at least one profile for the workspace."));
        }
        self.store.update(|m| {
            for (i, item) in items.iter().enumerate() {
                let profile = m.profile(item.profile).ok_or_else(missing)?;
                if items[..i].iter().any(|other| other.profile == item.profile) {
                    return Err(Error::invalid(format!("{} is listed twice.", profile.label)));
                }
                if let Some(folder) = &item.folder {
                    if !accepts_folder(&profile.route) {
                        return Err(Error::invalid(format!("{} cannot open a folder.", profile.label)));
                    }
                    if !folder.is_absolute() {
                        return Err(Error::invalid("Choose the project folder again."));
                    }
                }
            }
            if m.workspaces.iter().any(|w| Some(w.id) != id && same_label(&w.name, &name)) {
                return Err(Error::invalid(format!("There is already a workspace called {name}.")));
            }
            let id = id.unwrap_or_else(Uuid::new_v4);
            let workspace = Workspace { id, name: name.clone(), items: items.clone() };
            match m.workspaces.iter_mut().find(|w| w.id == id) {
                Some(existing) => *existing = workspace,
                None => m.workspaces.push(workspace),
            }
            Ok(id)
        })
    }

    pub fn delete_workspace(&self, id: Uuid) -> Result<()> {
        self.store.update(|m| {
            m.workspaces.retain(|w| w.id != id);
            Ok(())
        })
    }

    /// What would open, and anything to know first. Starts nothing.
    pub fn preview_workspace(&self, id: Uuid) -> Result<Preview> {
        let metadata = self.metadata()?;
        let workspace =
            metadata.workspaces.iter().find(|w| w.id == id).ok_or_else(|| Error::NotFound("The workspace".into()))?;
        let table = Table::scan()?;
        let mut preview = Preview::default();
        for item in &workspace.items {
            let Some(profile) = metadata.profile(item.profile) else {
                continue;
            };
            let state = self.state_in(&table, profile);
            let problem = if profile.archived_at.is_some() {
                Some("Archived. Restore it first.".to_owned())
            } else if profile.route.kind() == RouteKind::Terminal {
                Some("Opens in your terminal, so it is skipped here.".to_owned())
            } else if let RunState::Unknown(why) = &state {
                Some(why.clone())
            } else if item.folder.as_ref().is_some_and(|f| !f.is_dir()) {
                Some("The project folder is missing.".to_owned())
            } else {
                match self.readiness_of(known(profile.route.adapter())?)? {
                    Readiness::Ready(_) => None,
                    other => Some(other.summary()),
                }
            };
            preview.items.push(PreviewItem {
                app_name: metadata.app_name(&profile.app).to_owned(),
                profile: profile.clone(),
                folder: item.folder.clone(),
                running: matches!(state, RunState::Running(_)),
                problem,
            });
        }
        preview.warnings = folder_warnings(&preview.items);
        let starting = preview.items.iter().filter(|i| !i.running && i.problem.is_none()).count() as u64;
        if let Some(free) = process::available_memory()
            && starting > 0
            && free < LOW_MEMORY + starting * 400_000_000
        {
            preview.warnings.push(format!(
                "Only {} of memory is free. Opening {starting} more may slow this computer down.",
                human_size(free)
            ));
        }
        Ok(preview)
    }

    /// Opens the items one after another. One failure does not stop the rest.
    /// `only` limits it to some items, for trying again after a problem.
    pub fn open_workspace(
        &self,
        id: Uuid,
        only: Option<&[Uuid]>,
        mut each: impl FnMut(&PreviewItem, &Result<Opened>),
    ) -> Result<()> {
        for item in self.preview_workspace(id)?.items {
            if only.is_some_and(|list| !list.contains(&item.profile.id)) {
                continue;
            }
            let result = match &item.problem {
                Some(problem) => Err(Error::blocked(problem.clone())),
                None if !item.running && process::available_memory().is_some_and(|free| free < LOW_MEMORY / 3) => {
                    Err(Error::blocked("Not opened, because almost no memory is free."))
                }
                None => self.open(item.profile.id, item.folder.as_deref()),
            };
            each(&item, &result);
        }
        Ok(())
    }

    // ---- Support ------------------------------------------------------------------------------

    /// A support summary without labels, addresses, folders or account details.
    pub fn doctor(&self) -> Result<Vec<(String, String)>> {
        let metadata = self.metadata()?;
        let (os, arch) = platform::os_and_arch();
        let mut lines = vec![
            ("RunApart".to_owned(), crate::VERSION.to_owned()),
            ("System".to_owned(), format!("{} ({os}, {arch})", platform::os_version())),
            (
                "Catalog".to_owned(),
                format!("{} records, {}", Catalog::built_in().entries.len(), Catalog::built_in().as_of),
            ),
            (
                "Profiles".to_owned(),
                format!(
                    "{} active, {} archived",
                    metadata.profiles.iter().filter(|p| p.archived_at.is_none()).count(),
                    metadata.profiles.iter().filter(|p| p.archived_at.is_some()).count()
                ),
            ),
        ];
        for adapter in adapter::ADAPTERS {
            let version = self.locate(&metadata, adapter).map(|a| format!("{}, ", a.version)).unwrap_or_default();
            lines.push((adapter.name.to_owned(), format!("{version}{}", self.readiness_of(adapter)?.summary())));
        }
        Ok(lines)
    }
}

fn known(id: &str) -> Result<&'static Adapter> {
    adapter::get(id)
        .ok_or_else(|| Error::blocked("This profile uses a launch method that this version of RunApart does not have."))
}

fn missing() -> Error {
    Error::NotFound("The profile".into())
}

fn with(metadata: &mut Metadata, id: Uuid, change: impl FnOnce(&mut Profile)) -> Result<()> {
    change(metadata.profiles.iter_mut().find(|p| p.id == id).ok_or_else(missing)?);
    Ok(())
}

pub fn accepts_folder(route: &Route) -> bool {
    adapter::get(route.adapter())
        .is_some_and(|a| matches!(a.mechanism, Mechanism::Desktop { extensions_dir: true, .. }))
}

pub fn readiness(metadata: &Metadata, adapter: &Adapter, app: &AppIdentity) -> Readiness {
    match adapter.gate {
        Gate::Hold(why) => return Readiness::Held(why.to_owned()),
        Gate::Documented => return Readiness::Documented,
        Gate::BrowserCheck | Gate::LaunchCheck => {}
    }
    match metadata.evidence_for(adapter.id, adapter.revision, &app.version) {
        Some(e) if e.outcome == Outcome::Pass => Readiness::Ready(e.clone()),
        Some(e) => Readiness::Failed(e.clone()),
        None => Readiness::NeedsCheck {
            previous: metadata.evidence.iter().rev().find(|e| e.adapter == adapter.id).map(|e| e.app_version.clone()),
        },
    }
}

/// A website from the same maker, matched by adapter or by the exact product name.
fn related_website(adapter: Option<&Adapter>, name: &str) -> Option<&'static Entry> {
    let catalog = Catalog::built_in();
    let record = match adapter {
        Some(adapter) => catalog.get(adapter.id),
        None => catalog
            .search(name)
            .into_iter()
            .find(|e| std::iter::once(&e.name).chain(&e.aliases).any(|n| same_label(n, name))),
    }?;
    if record.surface == Surface::Web {
        return Some(record);
    }
    catalog.get(record.related_web_id.as_deref()?)
}

/// Looks through PATH for a terminal tool. On Windows only real programs count, not script
/// wrappers, because those would run through a shell.
pub fn find_command(adapter: &Adapter) -> Option<PathBuf> {
    let Mechanism::Terminal { command, .. } = adapter.mechanism else {
        return None;
    };
    let file = format!("{command}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(&file))
        .find(|p| is_executable(p))
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    meta.is_file()
}

fn folder_warnings(items: &[PreviewItem]) -> Vec<String> {
    let folders: Vec<(&str, PathBuf)> = items
        .iter()
        .filter_map(|i| Some((i.profile.label.as_str(), paths::canonical(i.folder.as_deref()?).ok()?)))
        .collect();
    let mut warnings = Vec::new();
    for (i, (a, first)) in folders.iter().enumerate() {
        for (b, second) in &folders[i + 1..] {
            if first.starts_with(second) || second.starts_with(first) {
                warnings.push(format!(
                    "{a} and {b} open the same project files. If both change them, they can overwrite each other. Use a separate copy of the project for each."
                ));
            }
        }
    }
    warnings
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

/// Only removes a file that RunApart wrote for this exact profile.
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
