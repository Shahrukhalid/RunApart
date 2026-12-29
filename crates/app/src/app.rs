use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Context, Frame, Id, Key, Margin, Modifiers, TextureHandle, TextureId, Ui};
use runapart_core::adapter::{self, Gate};
use runapart_core::catalog::{Catalog, Entry, REVIEWED_WEB, Surface};
use runapart_core::engine::{Draft, Engine, Inspection, Opened, Preview, Readiness, Source};
use runapart_core::model::{
    Evidence, Outcome, Profile, Route, RouteKind, Settings, SignIn, ThemeChoice, Workspace, WorkspaceItem,
};
use runapart_core::platform::{self, InstalledApp};
use runapart_core::process::RunState;
use runapart_core::site::Site;
use runapart_core::{Error, Result};
use uuid::Uuid;

use crate::jobs::{Event, Jobs, Snapshot};
use crate::parts::{Tone, count};
use crate::row::{self, RowAction, RowInput, RowView};
use crate::theme::{self, palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Profiles,
    Add,
    Review,
    SignIn,
    Workspaces,
    EditWorkspace,
    Compatibility,
    Settings,
}

/// What the person picked on the "Add" page.
#[derive(Clone, Debug)]
pub enum Subject {
    App(Box<Inspection>),
    Record(&'static Entry),
    Site { site: Site, name: String },
}

impl Subject {
    pub fn name(&self) -> &str {
        match self {
            Self::App(found) => found.adapter.map_or(&found.app.name, |a| a.name),
            Self::Record(entry) => &entry.name,
            Self::Site { name, .. } => name,
        }
    }
    /// The group its profiles will belong to.
    pub fn key(&self) -> String {
        match self {
            Self::App(found) => found.adapter.map_or_else(String::new, |a| a.product.to_owned()),
            Self::Record(entry) => adapter::get(&entry.id).map_or_else(|| entry.id.clone(), |a| a.product.to_owned()),
            Self::Site { site, .. } => format!("site:{}", site.host),
        }
    }
}

#[derive(Clone, Debug)]
pub struct RouteOption {
    pub kind: RouteKind,
    pub title: String,
    pub detail: String,
    pub available: bool,
    pub source: Source,
}

pub struct Review {
    pub subject: Subject,
    pub route: usize,
    pub drafts: Vec<Draft>,
    pub many_ok: bool,
    pub alike_ok: bool,
    pub creating: bool,
    pub problem: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AddFilter {
    #[default]
    All,
    Apps,
    Websites,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CatalogFilter {
    #[default]
    Everything,
    Desktop,
    Web,
    Terminal,
    Extension,
    Local,
}

#[derive(Default)]
pub struct SignInGuide {
    pub queue: Vec<Uuid>,
    pub at: usize,
    pub wrong_window: bool,
}

pub enum CheckState {
    Ask,
    Running(String),
    Done(Evidence),
    Stopped(String),
}

pub struct CheckDialog {
    pub adapter: String,
    pub open_after: Option<Uuid>,
    pub state: CheckState,
}

pub struct Rename {
    pub id: Uuid,
    pub draft: Draft,
    pub fresh: bool,
}

pub struct RemoveDialog {
    pub id: Uuid,
    pub bytes: Option<u64>,
    pub failed: Option<String>,
    pub working: bool,
}

#[derive(Clone, Default)]
pub struct WorkspaceDraft {
    pub id: Option<Uuid>,
    pub name: String,
    pub items: Vec<WorkspaceItem>,
}

pub struct WorkspaceRun {
    pub id: Uuid,
    pub preview: Option<Preview>,
    pub started: bool,
    pub finished: bool,
    pub results: HashMap<Uuid, std::result::Result<Opened, String>>,
}

impl WorkspaceRun {
    pub fn unresolved(&self) -> Vec<Uuid> {
        let order = self.preview.iter().flat_map(|p| p.items.iter().map(|i| i.profile.id));
        order.filter(|id| matches!(self.results.get(id), Some(Err(_)))).collect()
    }
}

pub struct Toast {
    pub tone: Tone,
    pub text: String,
    pub undo: Option<Action>,
    pub since: Instant,
}

/// Requested while drawing, carried out afterwards. Always names its target by id.
#[derive(Clone, Debug)]
pub enum Action {
    Go(Page),
    Add(AddFilter),
    AddTo(String),
    Pick(PathBuf),
    Choose(Subject),
    Browse,
    Create,
    /// The main action of a row, whatever it currently is.
    Activate(Uuid),
    Open(Uuid),
    Select(Option<Uuid>),
    Details(bool),
    Rename(Uuid),
    SaveRename,
    Favorite(Uuid, bool),
    Archive(Uuid),
    Restore(Uuid),
    AskRemove(Uuid),
    Remove {
        permanently: bool,
    },
    Shortcut(Uuid),
    CopyCommand(Uuid),
    AskCheck {
        adapter: String,
        open_after: Option<Uuid>,
    },
    StartCheck,
    CloseCheck,
    Guide(Vec<Uuid>),
    Answer(Uuid, SignIn),
    GuideNext,
    EditWorkspace(Option<Uuid>),
    SaveWorkspace,
    DeleteWorkspace(Uuid),
    PickFolder(Uuid),
    PreviewWorkspace(Uuid),
    RunWorkspace,
    RetryWorkspace,
    CloseWorkspaceRun,
    Settings(Settings),
    OpenAtLogin(bool),
    CopyReport,
    DismissProblem(Uuid),
    ClearSearch,
}

pub struct App {
    pub(crate) jobs: Option<Jobs>,
    pub(crate) snap: Option<Snapshot>,
    pub(crate) states: HashMap<Uuid, RunState>,
    pub(crate) originals: HashSet<String>,
    pub(crate) page: Page,
    pub(crate) query: String,
    pub(crate) add_query: String,
    pub(crate) add_filter: AddFilter,
    pub(crate) installed: Option<Vec<InstalledApp>>,
    pub(crate) catalog_query: String,
    pub(crate) catalog_filter: CatalogFilter,
    pub(crate) selected: Option<Uuid>,
    pub(crate) details: bool,
    pub(crate) show_archived: bool,
    pub(crate) opening: HashSet<Uuid>,
    pub(crate) cannot_focus: HashSet<Uuid>,
    /// What went wrong with a profile, shown under its row until it is dealt with.
    pub(crate) problems: HashMap<Uuid, String>,
    pub(crate) looking: bool,
    /// Counts inspections, so an answer to an older question is ignored.
    asked: u64,
    pub(crate) review: Option<Review>,
    pub(crate) add_problem: Option<String>,
    pub(crate) guide: SignInGuide,
    pub(crate) check: Option<CheckDialog>,
    pub(crate) rename: Option<Rename>,
    pub(crate) remove: Option<RemoveDialog>,
    pub(crate) workspace: WorkspaceDraft,
    pub(crate) run: Option<WorkspaceRun>,
    pub(crate) toast: Option<Toast>,
    pub(crate) failure: Option<String>,
    icons: HashMap<PathBuf, Option<TextureHandle>>,
    icons_wanted: Vec<PathBuf>,
    copy_report: bool,
    folder_in: Sender<(Uuid, PathBuf)>,
    folder_out: Receiver<(Uuid, PathBuf)>,
    pub(crate) actions: VecDeque<Action>,
    /// Counts what was sent to the engine. Tests use it to prove that nothing is sent twice.
    pub(crate) sent: Vec<&'static str>,
    pub(crate) focus_search: bool,
    pub(crate) focus_row: bool,
    looked_at: Instant,
    was_focused: bool,
    applied: Option<Settings>,
    placed: bool,
    #[cfg(any(target_os = "macos", windows))]
    tray: Option<crate::tray::Tray>,
}

impl App {
    fn blank() -> Self {
        let (folder_in, folder_out) = channel();
        Self {
            jobs: None,
            snap: None,
            states: HashMap::new(),
            originals: HashSet::new(),
            page: Page::Profiles,
            query: String::new(),
            add_query: String::new(),
            add_filter: AddFilter::All,
            installed: None,
            catalog_query: String::new(),
            catalog_filter: CatalogFilter::Everything,
            selected: None,
            details: false,
            show_archived: false,
            opening: HashSet::new(),
            cannot_focus: HashSet::new(),
            problems: HashMap::new(),
            looking: false,
            asked: 0,
            review: None,
            add_problem: None,
            guide: SignInGuide::default(),
            check: None,
            rename: None,
            remove: None,
            workspace: WorkspaceDraft::default(),
            run: None,
            toast: None,
            failure: None,
            icons: HashMap::new(),
            icons_wanted: Vec::new(),
            copy_report: false,
            folder_in,
            folder_out,
            actions: VecDeque::new(),
            sent: Vec::new(),
            focus_search: false,
            focus_row: false,
            looked_at: Instant::now(),
            was_focused: true,
            applied: None,
            placed: false,
            #[cfg(any(target_os = "macos", windows))]
            tray: None,
        }
    }

    /// `problem` is shown at start, for example when a shortcut could not open its profile.
    pub fn new(ctx: &Context, engine: Engine, problem: Option<(Uuid, Error)>) -> Self {
        let mut app = Self::blank();
        // Known before the first frame, so the window never flashes in the other theme.
        ctx.set_theme(theme_of(&engine.metadata().map(|m| m.settings).unwrap_or_default()));
        #[cfg(any(target_os = "macos", windows))]
        {
            app.tray = crate::tray::Tray::new(ctx, engine.clone());
        }
        let jobs = Jobs::new(engine, ctx.clone());
        jobs.load();
        jobs.watch();
        app.jobs = Some(jobs);
        if let Some((id, error)) = problem {
            app.selected = Some(id);
            app.opened(id, Err(error));
        }
        app
    }

    /// For tests and pictures: fixed data, no engine, no threads.
    #[doc(hidden)]
    pub fn preview(snap: Snapshot, states: HashMap<Uuid, RunState>) -> Self {
        Self { snap: Some(snap), states, ..Self::blank() }
    }
    #[doc(hidden)]
    pub fn act(&mut self, ctx: &Context, action: Action) {
        self.actions.push_back(action);
        self.carry_out(ctx);
    }
    #[doc(hidden)]
    pub fn receive(&mut self, ctx: &Context, event: Event) {
        self.handle(ctx, event);
    }
    #[doc(hidden)]
    pub fn page(&self) -> Page {
        self.page
    }
    #[doc(hidden)]
    pub fn selection(&self) -> Option<Uuid> {
        self.selected
    }
    #[doc(hidden)]
    pub fn sent(&self) -> &[&'static str] {
        &self.sent
    }
    #[doc(hidden)]
    pub fn asked(&self) -> u64 {
        self.asked
    }
    #[doc(hidden)]
    pub fn drafts(&self) -> Vec<Draft> {
        self.review.as_ref().map(|r| r.drafts.clone()).unwrap_or_default()
    }
    #[doc(hidden)]
    pub fn settings_mut(&mut self) -> Option<&mut Settings> {
        self.snap.as_mut().map(|s| &mut s.metadata.settings)
    }
    #[doc(hidden)]
    pub fn set_installed(&mut self, apps: Vec<InstalledApp>) {
        self.installed = Some(apps);
    }

    pub(crate) fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.snap.as_ref()?.metadata.profile(id)
    }

    pub(crate) fn app_name(&self, profile: &Profile) -> String {
        self.snap.as_ref().map_or_else(String::new, |s| s.metadata.app_name(&profile.app).to_owned())
    }

    pub(crate) fn row_view(&self, profile: &Profile) -> RowView {
        let readiness = self.snap.as_ref().and_then(|s| s.readiness.get(profile.route.adapter()));
        row::view(&RowInput {
            profile,
            state: self.states.get(&profile.id).unwrap_or(&RunState::Stopped),
            readiness,
            opening: self.opening.contains(&profile.id),
            cannot_focus: self.cannot_focus.contains(&profile.id),
            failed: self.problems.contains_key(&profile.id),
        })
    }

    /// The icon of an installed app. Asked for once, then drawn from memory.
    pub(crate) fn icon(&mut self, path: Option<&Path>) -> Option<TextureId> {
        let path = path?;
        if let Some(found) = self.icons.get(path) {
            return found.as_ref().map(TextureHandle::id);
        }
        self.icons.insert(path.to_owned(), None);
        self.icons_wanted.push(path.to_owned());
        None
    }

    pub(crate) fn product_icon(&mut self, key: &str) -> Option<TextureId> {
        let path = self.snap.as_ref()?.app_paths.get(key).cloned();
        self.icon(path.as_deref())
    }

    // ---- Events -------------------------------------------------------------------------------

    fn handle(&mut self, ctx: &Context, event: Event) {
        match event {
            Event::Loaded(Ok(snap)) => {
                self.failure = None;
                if self.selected.is_some_and(|id| snap.metadata.profile(id).is_none_or(|p| p.archived_at.is_some())) {
                    self.selected = None;
                }
                self.snap = Some(*snap);
                self.refresh_tray();
            }
            Event::Loaded(Err(e)) => self.failure = Some(e.to_string()),
            Event::States { states: Ok(states), originals } => {
                self.cannot_focus.retain(|id| matches!(states.get(id), Some(RunState::Running(_))));
                self.states = states;
                self.originals = originals;
                self.refresh_tray();
            }
            Event::States { states: Err(_), .. } => {
                let why = "The list of running programs could not be read.";
                self.states.values_mut().for_each(|s| *s = RunState::Unknown(why.into()));
            }
            Event::Installed(apps) => self.installed = Some(apps),
            Event::Icon(path, picture) => {
                let texture = picture.map(|p| {
                    let image = egui::ColorImage::from_rgba_unmultiplied([p.width, p.height], &p.rgba);
                    let options = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
                    ctx.load_texture(path.to_string_lossy(), image, options)
                });
                self.icons.insert(path, texture);
            }
            // Answers to an earlier question, or after leaving the page, are dropped.
            Event::Inspected(asked, _) if asked != self.asked => {}
            Event::Inspected(_, Ok(found)) => {
                self.looking = false;
                self.choose(Subject::App(found));
            }
            Event::Inspected(_, Err(e)) => {
                self.looking = false;
                self.page = Page::Add;
                self.add_problem = Some(e.to_string());
            }
            Event::Created(Ok(profiles)) => {
                let kind = profiles.first().map(|p| p.route.kind());
                self.review = None;
                self.selected = profiles.first().map(|p| p.id);
                if kind == Some(RouteKind::Terminal) {
                    self.page = Page::Profiles;
                    self.say(Tone::Good, format!("Created {}.", count(profiles.len(), "profile")));
                } else {
                    self.guide = SignInGuide { queue: profiles.iter().map(|p| p.id).collect(), ..Default::default() };
                    self.page = Page::SignIn;
                }
            }
            Event::Created(Err(e)) => {
                if let Some(review) = &mut self.review {
                    review.creating = false;
                    review.problem = Some(e.to_string());
                }
            }
            Event::Opened { id, result } => {
                self.opening.remove(&id);
                self.opened(id, result);
            }
            Event::CheckStep(step) => {
                if let Some(CheckDialog { state: state @ CheckState::Running(_), .. }) = &mut self.check {
                    *state = CheckState::Running(step);
                }
            }
            Event::Checked(result) => {
                let Some(check) = &mut self.check else { return };
                match result {
                    Ok(evidence) if evidence.outcome == Outcome::Pass && check.open_after.is_some() => {
                        let id = check.open_after.take();
                        self.check = None;
                        self.actions.extend(id.map(Action::Open));
                    }
                    Ok(evidence) => check.state = CheckState::Done(evidence),
                    Err(e) => check.state = CheckState::Stopped(e.to_string()),
                }
            }
            Event::Archived(id, Ok(())) => {
                let label = self.profile(id).map_or_else(String::new, |p| p.label.clone());
                self.toast = Some(Toast {
                    tone: Tone::Good,
                    text: format!("Archived {label}. Its data is kept."),
                    undo: Some(Action::Restore(id)),
                    since: Instant::now(),
                });
            }
            Event::Archived(id, Err(e)) => {
                self.problems.insert(id, e.to_string());
            }
            Event::Size { id, bytes } => {
                if let Some(remove) = self.remove.as_mut().filter(|r| r.id == id) {
                    remove.bytes = Some(bytes);
                }
            }
            Event::Removed(Ok(()), _) => {
                self.remove = None;
                self.say(Tone::Good, "Profile removed.".to_owned());
            }
            Event::Removed(Err(e), id) => {
                if let Some(remove) = self.remove.as_mut().filter(|r| r.id == id) {
                    remove.working = false;
                    remove.failed = Some(e.to_string());
                }
            }
            Event::Preview(id, Ok(preview)) => {
                if let Some(run) = self.run.as_mut().filter(|r| r.id == id && !r.started) {
                    run.preview = Some(preview);
                }
            }
            Event::Preview(_, Err(e)) => {
                self.run = None;
                self.say(Tone::Bad, e.to_string());
            }
            Event::WorkspaceItem { id, result } => {
                if let Some(run) = &mut self.run {
                    run.results.insert(id, result.map_err(|e| e.to_string()));
                }
            }
            Event::WorkspaceDone => {
                if let Some(run) = &mut self.run {
                    run.finished = true;
                }
            }
            Event::Report(Ok(lines)) => {
                if std::mem::take(&mut self.copy_report) {
                    ctx.copy_text(lines.iter().map(|(k, v)| format!("{k}: {v}\n")).collect());
                    self.say(Tone::Good, "Support summary copied. It has no names, addresses or accounts.".to_owned());
                }
            }
            Event::Report(Err(e)) => self.say(Tone::Bad, e.to_string()),
            Event::Done(Ok(message)) if message.is_empty() => {}
            Event::Done(Ok(message)) => self.say(Tone::Good, message),
            Event::Done(Err(e)) => self.say(Tone::Bad, e.to_string()),
        }
    }

    fn opened(&mut self, id: Uuid, result: Result<Opened>) {
        match result {
            Ok(Opened::Started(_)) => {
                self.problems.remove(&id);
                // Known at once; the next look at the system confirms it.
                self.states.insert(id, RunState::Running(0));
            }
            Ok(Opened::AlreadyOpen { focused: true }) => {
                self.problems.remove(&id);
            }
            Ok(Opened::AlreadyOpen { focused: false }) => {
                self.cannot_focus.insert(id);
                let label = self.profile(id).map_or_else(String::new, |p| p.label.clone());
                self.say(Tone::Info, format!("{label} is already open. Look for its window."));
            }
            Err(Error::CheckNeeded { adapter, .. }) => {
                self.check = Some(CheckDialog { adapter, open_after: Some(id), state: CheckState::Ask });
            }
            Err(Error::Busy(_)) => {}
            Err(e) => {
                self.problems.insert(id, e.to_string());
            }
        }
    }

    pub(crate) fn say(&mut self, tone: Tone, text: String) {
        self.toast = Some(Toast { tone, text, undo: None, since: Instant::now() });
    }

    fn choose(&mut self, subject: Subject) {
        let route = self.routes(&subject).iter().position(|r| r.available).unwrap_or(0);
        self.add_problem = None;
        self.page = Page::Review;
        // Coming back to the same app keeps what was typed.
        if let Some(review) = self.review.as_mut().filter(|r| r.subject.key() == subject.key()) {
            review.subject = subject;
            review.route = route;
            return;
        }
        self.review = Some(Review {
            subject,
            route,
            drafts: Draft::suggestions(3),
            many_ok: false,
            alike_ok: false,
            creating: false,
            problem: None,
        });
        self.rename_taken();
    }

    /// Suggested names step aside for profiles that already exist.
    pub(crate) fn rename_taken(&mut self) {
        let (Some(review), Some(snap)) = (&mut self.review, &self.snap) else { return };
        let key = review.subject.key();
        let mut taken: Vec<String> =
            snap.metadata.profiles.iter().filter(|p| p.app == key).map(|p| p.label.to_lowercase()).collect();
        for draft in &mut review.drafts {
            let base = draft.label.clone();
            let mut n = 2;
            while taken.contains(&draft.label.to_lowercase()) {
                draft.label = format!("{base} {n}");
                n += 1;
            }
            taken.push(draft.label.to_lowercase());
        }
    }

    /// Every way to open the chosen product, including the ones that cannot be used and why.
    pub fn routes(&self, subject: &Subject) -> Vec<RouteOption> {
        let mut routes = Vec::new();
        let Some(snap) = &self.snap else { return routes };
        let state = |id: &str| snap.readiness.get(id).cloned().unwrap_or(Readiness::NotInstalled);
        let usable =
            |r: &Readiness| matches!(r, Readiness::Ready(_) | Readiness::NeedsCheck { .. } | Readiness::Documented);
        let words = |r: &Readiness| match r {
            Readiness::Ready(e) => format!("Checked on version {}.", e.app_version),
            Readiness::NeedsCheck { .. } => "RunApart checks it once before the first use.".to_owned(),
            other => format!("{}.", other.summary().trim_end_matches('.')),
        };
        let found_at = |a: &adapter::Adapter| {
            snap.metadata.installs.get(a.id).map(|i| i.path.clone()).or_else(|| platform::find_installed(a))
        };
        let none = || Source::App(PathBuf::new());

        let (record, site) = match subject {
            Subject::App(found) => {
                let gate = match found.adapter {
                    Some(a) if a.route == RouteKind::Web => {
                        Readiness::Held(format!("{} opens websites. Add the website you want to use in it", a.name))
                    }
                    _ => found.readiness.clone(),
                };
                routes.push(RouteOption {
                    kind: RouteKind::Desktop,
                    title: "Desktop app".to_owned(),
                    detail: words(&gate),
                    available: usable(&gate),
                    source: Source::App(found.app.path.clone()),
                });
                (found.website, None)
            }
            Subject::Record(entry) if entry.surface == Surface::Web => {
                for a in adapter::ADAPTERS.iter().filter(|a| a.product == entry.id && a.route == RouteKind::Desktop) {
                    if let Some(install) = found_at(a) {
                        let gate = state(a.id);
                        routes.push(RouteOption {
                            kind: RouteKind::Desktop,
                            title: "Desktop app".to_owned(),
                            detail: words(&gate),
                            available: usable(&gate),
                            source: Source::App(install),
                        });
                    }
                }
                (Some(*entry), None)
            }
            Subject::Record(entry) => {
                let recipe = adapter::get(&entry.id);
                let kind = match recipe {
                    Some(a) => a.route,
                    None if entry.surface == Surface::Cli => RouteKind::Terminal,
                    None => RouteKind::Desktop,
                };
                let title = if kind == RouteKind::Terminal { "In your terminal" } else { "Desktop app" }.to_owned();
                routes.push(match recipe {
                    Some(a) => {
                        let gate = state(a.id);
                        let source = match a.route {
                            RouteKind::Terminal => Some(Source::Terminal { adapter: a.id.to_owned() }),
                            _ => found_at(a).map(Source::App),
                        };
                        let available = usable(&gate) && source.is_some();
                        RouteOption { kind, title, detail: words(&gate), available, source: source.unwrap_or(none()) }
                    }
                    None => RouteOption {
                        kind,
                        title,
                        detail: entry.review.summary().to_owned(),
                        available: false,
                        source: none(),
                    },
                });
                (entry.related_web_id.as_deref().and_then(|id| Catalog::built_in().get(id)), None)
            }
            Subject::Site { site, name } => (None, Some((site.clone(), name.clone()))),
        };
        // Websites without a reviewed address go through the address field, where it is confirmed.
        let record = record.filter(|e| REVIEWED_WEB.contains(&e.id.as_str()));
        let differs = routes.iter().any(|r| r.kind != RouteKind::Web);
        for browser in &snap.browsers {
            let id = browser.adapter.id.to_owned();
            let source = match (&record, &site) {
                (Some(e), _) => Source::Preset { id: e.id.clone(), browser: id },
                (None, Some((site, name))) => Source::Website { site: site.clone(), name: name.clone(), browser: id },
                (None, None) => break,
            };
            let available = browser.app.is_some() && usable(&browser.readiness);
            let mut detail = words(&browser.readiness);
            if differs && available {
                detail.push_str(" The website cannot do everything the app can, such as working with local files.");
            }
            routes.push(RouteOption {
                kind: RouteKind::Web,
                title: format!("Website in {}", browser.adapter.name),
                detail,
                available,
                source,
            });
        }
        routes
    }

    // ---- Actions ------------------------------------------------------------------------------

    fn carry_out(&mut self, ctx: &Context) {
        while let Some(action) = self.actions.pop_front() {
            self.apply(ctx, action);
        }
    }

    fn apply(&mut self, ctx: &Context, action: Action) {
        match action {
            Action::Go(page) => {
                self.page = page;
                self.rename = None;
                self.focus_row = page == Page::Profiles;
            }
            Action::Add(filter) => {
                self.page = Page::Add;
                self.rename = None;
                self.add_query.clear();
                self.add_filter = filter;
                self.add_problem = None;
                self.looking = false;
                self.asked += 1;
                self.focus_search = true;
                if self.installed.is_none() {
                    self.job("installed", |j| j.list_installed());
                }
            }
            Action::AddTo(key) => {
                let site =
                    self.snap.as_ref().and_then(|s| s.metadata.profiles.iter().find(|p| p.app == key)).and_then(|p| {
                        match &p.route {
                            Route::Web { url, .. } => Some((Site::parse(url).ok()?, self.app_name(p))),
                            _ => None,
                        }
                    });
                let adapter = adapter::ADAPTERS.iter().find(|a| a.product == key);
                let record = Catalog::built_in().get(&key).or_else(|| Catalog::built_in().get(adapter?.id));
                match (record, site) {
                    (Some(entry), _) => self.choose(Subject::Record(entry)),
                    (None, Some((site, name))) => self.choose(Subject::Site { site, name }),
                    (None, None) => self.actions.push_back(Action::Add(AddFilter::All)),
                }
            }
            Action::Pick(path) => {
                self.looking = true;
                self.add_problem = None;
                self.asked += 1;
                let asked = self.asked;
                self.job("inspect", |j| j.inspect(asked, path));
            }
            Action::Choose(subject) => {
                self.asked += 1;
                self.looking = false;
                self.choose(subject);
            }
            Action::Browse => {
                self.asked += 1;
                let asked = self.asked;
                self.job("browse", |j| j.choose_app(asked));
            }
            Action::Create => {
                let routes = self.review.as_ref().map(|r| self.routes(&r.subject)).unwrap_or_default();
                if let Some(review) = self.review.as_mut().filter(|r| !r.creating)
                    && let Some(route) = routes.into_iter().nth(review.route).filter(|r| r.available)
                {
                    review.creating = true;
                    review.problem = None;
                    let drafts = review.drafts.clone();
                    self.job("create", |j| j.create(route.source, drafts));
                }
            }
            Action::Activate(id) => {
                let Some(profile) = self.profile(id) else { return };
                let adapter = profile.route.adapter().to_owned();
                let action = self.row_view(profile).action;
                self.selected = Some(id);
                match action {
                    RowAction::Open | RowAction::Focus => self.actions.push_front(Action::Open(id)),
                    RowAction::SetUp => self.actions.push_front(Action::Guide(vec![id])),
                    RowAction::Opening => {}
                    RowAction::CheckStatus => self.job("states", |j| j.states()),
                    RowAction::ReviewUpdate | RowAction::RunCheck => {
                        self.actions.push_front(Action::AskCheck { adapter, open_after: Some(id) });
                    }
                    RowAction::ShowDetails | RowAction::ViewLimitation | RowAction::ReviewProblem => {
                        self.details = true;
                    }
                    RowAction::CopyCommand => self.actions.push_front(Action::CopyCommand(id)),
                }
            }
            Action::Open(id) => {
                // The engine's lock is the real guard; this keeps the button honest.
                if self.opening.insert(id) {
                    self.problems.remove(&id);
                    self.job("open", |j| j.open(id));
                }
            }
            Action::Select(id) => {
                self.selected = id;
                if id.is_none() {
                    self.details = false;
                }
            }
            Action::Details(open) => {
                self.details = open && self.selected.is_some();
                self.focus_row = !open;
            }
            Action::Rename(id) => {
                self.selected = Some(id);
                self.rename = self.profile(id).map(|p| Rename {
                    id,
                    draft: Draft { label: p.label.clone(), color: p.color, icon: p.icon },
                    fresh: true,
                });
                self.page = Page::Profiles;
                // In a narrow window details cover the list, and the name is edited in the list.
                self.details &= ctx.content_rect().width() >= theme::NARROW;
            }
            Action::SaveRename => {
                if let Some(Rename { id, draft, .. }) = self.rename.take() {
                    self.focus_row = true;
                    self.job("rename", |j| j.edit(id, draft));
                }
            }
            Action::Favorite(id, on) => self.job("favorite", |j| j.favorite(id, on)),
            Action::Archive(id) => {
                self.details = false;
                self.job("archive", |j| j.archive(id));
            }
            Action::Restore(id) => {
                let label = self.profile(id).map_or_else(String::new, |p| p.label.clone());
                self.toast = None;
                self.selected = Some(id);
                self.job("restore", |j| j.restore(id, &label));
            }
            Action::AskRemove(id) => {
                self.remove = Some(RemoveDialog { id, bytes: None, failed: None, working: false });
                self.job("size", |j| j.size(id));
            }
            Action::Remove { permanently } => {
                if let Some(remove) = self.remove.as_mut().filter(|r| !r.working) {
                    remove.working = true;
                    remove.failed = None;
                    let id = remove.id;
                    self.job("remove", |j| j.remove(id, permanently));
                }
            }
            Action::Shortcut(id) => match std::env::current_exe() {
                Ok(program) => self.job("shortcut", |j| j.shortcut(id, program)),
                Err(e) => self.say(Tone::Bad, e.to_string()),
            },
            Action::CopyCommand(id) => {
                ctx.copy_text(terminal_command(id));
                self.say(Tone::Good, "Command copied. Paste it into your terminal.".to_owned());
            }
            Action::AskCheck { adapter, open_after } => {
                self.check = Some(CheckDialog { adapter, open_after, state: CheckState::Ask });
            }
            Action::StartCheck => {
                if let Some(check) = self.check.as_mut().filter(|c| !matches!(c.state, CheckState::Running(_))) {
                    check.state = CheckState::Running("Starting".to_owned());
                    let adapter = check.adapter.clone();
                    self.job("check", |j| j.check(adapter));
                }
            }
            Action::CloseCheck => self.check = None,
            Action::Guide(queue) => {
                self.guide = SignInGuide { queue, ..Default::default() };
                self.page = Page::SignIn;
            }
            Action::Answer(id, answer) => {
                self.job("sign-in", |j| j.sign_in(id, answer));
                if answer == SignIn::WrongWindow {
                    self.guide.wrong_window = true;
                } else {
                    self.actions.push_back(Action::GuideNext);
                }
            }
            Action::GuideNext => {
                self.guide.wrong_window = false;
                self.guide.at += 1;
                if self.guide.at >= self.guide.queue.len() {
                    self.actions.push_front(Action::Go(Page::Profiles));
                }
            }
            Action::EditWorkspace(id) => {
                let found: Option<Workspace> =
                    self.snap.as_ref().and_then(|s| s.metadata.workspaces.iter().find(|w| Some(w.id) == id).cloned());
                self.workspace = found.map_or_else(WorkspaceDraft::default, |w| WorkspaceDraft {
                    id: Some(w.id),
                    name: w.name,
                    items: w.items,
                });
                self.page = Page::EditWorkspace;
            }
            Action::SaveWorkspace => {
                let draft = self.workspace.clone();
                self.page = Page::Workspaces;
                self.job("save workspace", |j| j.save_workspace(draft.id, draft.name, draft.items));
            }
            Action::DeleteWorkspace(id) => self.job("delete workspace", |j| j.delete_workspace(id)),
            Action::PickFolder(id) => {
                let send = self.folder_in.clone();
                self.job("folder", |j| {
                    j.choose_folder(move |folder| {
                        let _ = send.send((id, folder));
                    });
                });
            }
            Action::PreviewWorkspace(id) => {
                self.run =
                    Some(WorkspaceRun { id, preview: None, started: false, finished: false, results: HashMap::new() });
                self.job("preview workspace", |j| j.preview(id));
            }
            Action::RunWorkspace | Action::RetryWorkspace => {
                let only = matches!(action, Action::RetryWorkspace)
                    .then(|| self.run.as_ref().map(WorkspaceRun::unresolved).unwrap_or_default());
                if let Some(run) = self.run.as_mut().filter(|r| !r.started || r.finished) {
                    run.started = true;
                    run.finished = false;
                    if let Some(only) = &only {
                        run.results.retain(|id, _| !only.contains(id));
                    }
                    let id = run.id;
                    self.job("open workspace", |j| j.open_workspace(id, only));
                }
            }
            Action::CloseWorkspaceRun => self.run = None,
            Action::Settings(settings) => {
                if let Some(snap) = &mut self.snap {
                    snap.metadata.settings = settings.clone();
                }
                self.job("settings", |j| j.settings(move |s| *s = settings));
            }
            Action::OpenAtLogin(on) => match std::env::current_exe() {
                Ok(program) => self.job("login", |j| j.open_at_login(program, on)),
                Err(e) => self.say(Tone::Bad, e.to_string()),
            },
            Action::CopyReport => {
                self.copy_report = true;
                self.job("report", |j| j.doctor());
            }
            Action::DismissProblem(id) => {
                self.problems.remove(&id);
            }
            Action::ClearSearch => {
                self.query.clear();
                self.focus_search = true;
            }
        }
    }

    fn job(&mut self, what: &'static str, start: impl FnOnce(&Jobs)) {
        self.sent.push(what);
        if self.sent.len() > 200 {
            self.sent.drain(..100);
        }
        if let Some(jobs) = &self.jobs {
            start(jobs);
        }
    }

    fn refresh_tray(&mut self) {
        #[cfg(any(target_os = "macos", windows))]
        if let (Some(tray), Some(snap)) = (&mut self.tray, &self.snap) {
            tray.update(&snap.metadata, &self.states);
        }
    }

    // ---- Drawing ------------------------------------------------------------------------------

    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let events: Vec<Event> = self.jobs.iter().flat_map(|j| j.receive.try_iter()).collect();
        for event in events {
            self.handle(&ctx, event);
        }
        let picked: Vec<_> = self.folder_out.try_iter().collect();
        for (id, folder) in picked {
            if let Some(item) = self.workspace.items.iter_mut().find(|i| i.profile == id) {
                item.folder = Some(folder);
            }
        }
        self.carry_out(&ctx);
        self.fit_on_screen(&ctx);
        self.follow_settings(&ctx);
        self.notice_updates(&ctx);
        self.take_drop(&ctx);
        self.shortcuts(&ctx);
        self.carry_out(&ctx);

        let wide = ui.available_width() >= theme::NARROW;
        self.side_bar(ui, wide);
        // Details sit beside the list when there is room, and take its place when there is not.
        let details = self.page == Page::Profiles && self.details && self.selected.is_some();
        if wide {
            self.details_panel(ui, details);
        }
        self.page_footer(ui);
        let panel = palette(ui).panel;
        egui::CentralPanel::default().frame(Frame::new().fill(panel)).show(ui, |ui| {
            if details && !wide {
                self.details_page(ui);
                return;
            }
            self.toolbar(ui);
            self.page_body(ui);
        });
        self.dialogs(&ctx);
        self.show_toast(&ctx);
        self.carry_out(&ctx);
        if !self.icons_wanted.is_empty() {
            let wanted = std::mem::take(&mut self.icons_wanted);
            if let Some(jobs) = &self.jobs {
                jobs.icons(wanted);
            }
        }
    }

    fn page_body(&mut self, ui: &mut Ui) {
        if let Some(failure) = self.failure.clone() {
            padded(ui, 720.0, |ui| crate::parts::note(ui, Tone::Bad, &failure));
            return;
        }
        if self.snap.is_none() {
            padded(ui, 720.0, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Reading your profiles");
                });
            });
            return;
        }
        egui::ScrollArea::vertical().id_salt(self.page).auto_shrink(false).show(ui, |ui| {
            padded(ui, self.page_width(), |ui| match self.page {
                Page::Profiles => self.profiles_page(ui),
                Page::Add => self.add_page(ui),
                Page::Review => self.review_page(ui),
                Page::SignIn => self.sign_in_page(ui),
                Page::Workspaces => self.workspaces_page(ui),
                Page::EditWorkspace => self.edit_workspace_page(ui),
                Page::Compatibility => self.compatibility_page(ui),
                Page::Settings => self.settings_page(ui),
            });
        });
    }

    /// Lists use the room there is; forms and text keep a comfortable width.
    pub(crate) fn page_width(&self) -> f32 {
        match self.page {
            Page::Profiles | Page::Workspaces | Page::Compatibility => theme::WIDEST,
            Page::Review => 960.0,
            _ => 720.0,
        }
    }

    /// Whether something is in front of the page. Page shortcuts stop while it is.
    pub(crate) fn covered(&self) -> bool {
        self.check.is_some() || self.remove.is_some() || self.run.is_some()
    }

    fn shortcuts(&mut self, ctx: &Context) {
        if self.covered() || self.snap.is_none() {
            return;
        }
        let pressed =
            |key: Key| ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(Modifiers::COMMAND, key)));
        if pressed(Key::K) {
            if !matches!(self.page, Page::Profiles | Page::Add | Page::Compatibility) {
                self.page = Page::Profiles;
            }
            self.details = self.details && ctx.content_rect().width() >= theme::NARROW;
            self.focus_search = true;
        }
        if pressed(Key::N) {
            self.actions.push_back(Action::Add(AddFilter::All));
        }
        if pressed(Key::Comma) {
            self.actions.push_back(Action::Go(Page::Settings));
        }
        for (key, page) in
            [(Key::Num1, Page::Profiles), (Key::Num2, Page::Workspaces), (Key::Num3, Page::Compatibility)]
        {
            if pressed(key) {
                self.actions.push_back(Action::Go(page));
            }
        }
        if self.page == Page::Profiles && pressed(Key::I) {
            self.actions.push_back(Action::Details(!self.details));
        }
        let popup = ctx.any_popup_open();
        if !popup && ctx.input(|i| i.key_pressed(Key::Escape)) {
            // The nearest temporary thing closes first.
            if self.rename.take().is_some() {
                self.focus_row = true;
            } else if self.details && self.page == Page::Profiles {
                self.actions.push_back(Action::Details(false));
            } else if self.page == Page::Profiles && !self.query.is_empty() {
                self.query.clear();
            } else if matches!(self.page, Page::Add) {
                self.actions.push_back(Action::Go(Page::Profiles));
            } else if matches!(self.page, Page::Review) {
                self.page = Page::Add;
            } else if self.page == Page::EditWorkspace {
                self.actions.push_back(Action::Go(Page::Workspaces));
            }
        }
    }

    /// Apps update while RunApart is in the background. Coming back looks at them again, so a
    /// changed version shows up before anything is opened.
    fn notice_updates(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.focused);
        if focused && !self.was_focused && self.looked_at.elapsed().as_secs() > 60 {
            self.looked_at = Instant::now();
            self.job("load", Jobs::load);
        }
        self.was_focused = focused;
    }

    /// On a small screen the usual size would hide the buttons at the bottom.
    fn fit_on_screen(&mut self, ctx: &Context) {
        let (screen, window) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().outer_rect));
        let (false, Some(screen), Some(window)) = (self.placed, screen, window) else { return };
        self.placed = true;
        if let Some((size, position)) = placement(screen, window) {
            let frame = window.size() - ctx.content_rect().size();
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size - frame.max(egui::Vec2::ZERO)));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
        }
    }

    fn follow_settings(&mut self, ctx: &Context) {
        let Some(settings) = self.snap.as_ref().map(|s| &s.metadata.settings) else { return };
        if self.applied.as_ref() == Some(settings) {
            return;
        }
        ctx.set_theme(theme_of(settings));
        ctx.set_zoom_factor(settings.text_scale.clamp(0.8, 2.0));
        let still = settings.reduce_motion || platform::reduce_motion();
        ctx.all_styles_mut(|s| s.animation_time = if still { 0.0 } else { theme::MOTION });
        self.applied = Some(settings.clone());
    }

    fn take_drop(&mut self, ctx: &Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_owned()).collect());
        if self.covered() || self.snap.is_none() {
            return;
        }
        match dropped.as_slice() {
            [] => {}
            [one] => {
                if !matches!(self.page, Page::Add) {
                    self.actions.push_back(Action::Add(AddFilter::All));
                }
                self.actions.push_back(Action::Pick(one.clone()));
            }
            _ => {
                self.actions.push_back(Action::Add(AddFilter::All));
                self.carry_out(ctx);
                self.add_problem = Some("Drop one app at a time.".to_owned());
            }
        }
    }

    pub(crate) fn dropping(ui: &Ui) -> bool {
        ui.input(|i| !i.raw.hovered_files.is_empty())
    }

    fn show_toast(&mut self, ctx: &Context) {
        let Some(toast) = &self.toast else { return };
        let stay = if toast.undo.is_some() { 10 } else { 5 };
        let age = toast.since.elapsed();
        // Problems stay until they are read.
        if toast.tone != Tone::Bad {
            if age > Duration::from_secs(stay) {
                self.toast = None;
                return;
            }
            ctx.request_repaint_after(Duration::from_secs(stay).saturating_sub(age) + Duration::from_millis(20));
        }
        let (tone, text, undo) = (toast.tone, toast.text.clone(), toast.undo.clone());
        let p = theme::palette_of(ctx);
        let shown = ctx.animate_bool_with_time(Id::unique("toast-shown"), true, theme::MOTION);
        let mut close = false;
        egui::Area::new(Id::unique("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -20.0 - self.footer_height()))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_opacity(shown);
                let shadow = ui.visuals().popup_shadow;
                Frame::new()
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.0, p.control))
                    .corner_radius(theme::PANEL_RADIUS)
                    .shadow(shadow)
                    .inner_margin(Margin { left: 14, right: 8, top: 6, bottom: 6 })
                    .show(ui, |ui| {
                        ui.set_max_width((ctx.content_rect().width() - 80.0).min(560.0));
                        ui.horizontal(|ui| {
                            let (glyph, tint) = tone.look(p);
                            ui.label(egui::RichText::new(glyph).size(18.0).color(tint));
                            ui.label(text);
                            if let Some(undo) = undo
                                && crate::parts::secondary(ui, true, "Undo").clicked()
                            {
                                self.actions.push_back(undo);
                                close = true;
                            }
                            close |=
                                crate::parts::icon_button(ui, egui_phosphor::regular::X, "Dismiss message").clicked();
                        });
                    });
            });
        if close {
            self.toast = None;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}

fn theme_of(settings: &Settings) -> egui::ThemePreference {
    match settings.theme {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    }
}

/// The outer size and place that keep the whole window visible, or nothing if it already is.
fn placement(screen: egui::Vec2, window: egui::Rect) -> Option<(egui::Vec2, egui::Pos2)> {
    // The taskbar or menu bar takes about this much.
    let free = screen - egui::vec2(16.0, 64.0);
    let on_first_screen = window.min.x >= 0.0 && window.min.y >= 0.0 && window.min.x < screen.x;
    let hidden = window.right() > screen.x || window.bottom() > screen.y - 48.0;
    if free.min_elem() < 300.0 || !on_first_screen || !hidden {
        return None;
    }
    let size = window.size().min(free);
    // Below a menu bar at the top and above a taskbar at the bottom.
    Some((size, egui::pos2((screen.x - size.x) / 2.0, ((screen.y - size.y) / 2.0).max(0.0))))
}

/// The page inset, and a comfortable reading width on very wide windows.
pub(crate) fn padded<R>(ui: &mut Ui, widest: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .inner_margin(Margin { left: 24, right: 24, top: 4, bottom: 32 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(widest));
            add(ui)
        })
        .inner
}

/// "Claude website in Google Chrome": app and route together, wherever a profile can be opened.
pub(crate) fn route_words(app: &str, profile: &Profile) -> String {
    let adapter = adapter::get(profile.route.adapter()).map_or("an unknown browser", |a| a.name);
    match profile.route {
        Route::Web { .. } => format!("{app} website in {adapter}"),
        Route::Desktop { .. } => format!("{app} desktop app"),
        Route::Terminal { .. } => format!("{app} in your terminal"),
    }
}

/// Whether the adapter has a check that can be run again.
pub(crate) fn checkable(id: &str) -> bool {
    adapter::get(id).is_some_and(|a| matches!(a.gate, Gate::BrowserCheck | Gate::LaunchCheck))
}

/// The same without the app, for narrow rows below a heading that names it.
pub(crate) fn short_route_words(profile: &Profile) -> String {
    match profile.route {
        Route::Web { .. } => adapter::get(profile.route.adapter()).map_or("Unknown browser", |a| a.name).to_owned(),
        Route::Desktop { .. } => "Desktop app".to_owned(),
        Route::Terminal { .. } => "Terminal".to_owned(),
    }
}

fn terminal_command(id: Uuid) -> String {
    let tool = std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name(format!("runapart-cli{}", std::env::consts::EXE_SUFFIX)))
        .filter(|p| p.is_file())
        .map_or_else(|| "runapart-cli".to_owned(), |p| p.display().to_string());
    if cfg!(windows) {
        // `&` is how PowerShell, the default terminal, starts a program whose path has spaces.
        if tool.contains(' ') { format!("& \"{tool}\" run {id}") } else { format!("{tool} run {id}") }
    } else {
        format!("'{}' run {id}", tool.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2, vec2};

    #[test]
    fn the_window_fits_on_small_screens() {
        let usual = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(1136.0, 779.0));
        for screen in [vec2(1366.0, 768.0), vec2(1024.0, 768.0), vec2(1280.0, 720.0)] {
            let (size, at) = placement(screen, usual(86.0, 78.0)).expect("moved");
            assert!(
                at.x >= 0.0 && at.x + size.x <= screen.x && at.y + size.y <= screen.y - 24.0,
                "{screen} {size} {at}"
            );
        }
        assert!(placement(vec2(1920.0, 1080.0), usual(86.0, 78.0)).is_none());
        // On a second screen its size is not known, so the window stays where the system put it.
        assert!(placement(vec2(1366.0, 768.0), usual(1500.0, 40.0)).is_none());
    }
}
