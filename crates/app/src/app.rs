use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Context, Frame, Key, Margin, Panel, Role, TextEdit, Ui, WidgetInfo};
use egui_phosphor::regular as ph;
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
use crate::theme::{self, Note, palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub creating: bool,
}

#[derive(Default)]
pub struct SignInGuide {
    pub queue: Vec<Uuid>,
    pub at: usize,
    pub moved: bool,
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

pub struct EditDialog {
    pub id: Uuid,
    pub draft: Draft,
}

pub struct RemoveDialog {
    pub id: Uuid,
    pub bytes: Option<u64>,
    pub failed: Option<String>,
    pub working: bool,
}

#[derive(Default)]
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
    pub lines: Vec<(Note, String)>,
}

/// Requested while drawing, carried out afterwards.
pub enum Action {
    Go(Page),
    AddWebsite,
    Pick(PathBuf),
    Choose(Subject),
    Browse,
    Create,
    Open(Uuid),
    Select(Option<Uuid>),
    Edit(Uuid),
    SaveEdit,
    Archive(Uuid),
    Restore(Uuid),
    AskRemove(Uuid),
    Remove { permanently: bool },
    Shortcut(Uuid),
    CopyCommand(Uuid),
    AskCheck { adapter: String, open_after: Option<Uuid> },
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
    CloseWorkspaceRun,
    Settings(Settings),
    CopyReport,
    Say(Note, String),
}

pub struct App {
    pub(crate) jobs: Option<Jobs>,
    pub(crate) snap: Option<Snapshot>,
    pub(crate) states: HashMap<Uuid, RunState>,
    pub(crate) page: Page,
    pub(crate) query: String,
    pub(crate) address: String,
    pub(crate) site_name: String,
    pub(crate) installed: Option<Vec<InstalledApp>>,
    pub(crate) compat_query: String,
    pub(crate) selected: Option<Uuid>,
    pub(crate) show_archived: bool,
    pub(crate) opening: HashSet<Uuid>,
    pub(crate) looking: bool,
    pub(crate) review: Option<Review>,
    pub(crate) guide: SignInGuide,
    pub(crate) check: Option<CheckDialog>,
    pub(crate) edit: Option<EditDialog>,
    pub(crate) remove: Option<RemoveDialog>,
    pub(crate) workspace: WorkspaceDraft,
    pub(crate) run: Option<WorkspaceRun>,
    pub(crate) notice: Option<(Note, String)>,
    pub(crate) failure: Option<String>,
    copy_report: bool,
    folder_in: Sender<(Uuid, PathBuf)>,
    folder_out: Receiver<(Uuid, PathBuf)>,
    pub(crate) focus_address: bool,
    looked_at: std::time::Instant,
    was_focused: bool,
    pub(crate) actions: VecDeque<Action>,
    applied: Option<Settings>,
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
            page: Page::Profiles,
            query: String::new(),
            address: String::new(),
            site_name: String::new(),
            installed: None,
            compat_query: String::new(),
            selected: None,
            show_archived: false,
            opening: HashSet::new(),
            looking: false,
            review: None,
            guide: SignInGuide::default(),
            check: None,
            edit: None,
            remove: None,
            workspace: WorkspaceDraft::default(),
            run: None,
            notice: None,
            failure: None,
            copy_report: false,
            folder_in,
            folder_out,
            focus_address: false,
            looked_at: std::time::Instant::now(),
            was_focused: true,
            actions: VecDeque::new(),
            applied: None,
            #[cfg(any(target_os = "macos", windows))]
            tray: None,
        }
    }

    /// `problem` is shown at start, for example when a shortcut could not open its profile.
    pub fn new(ctx: &Context, engine: Engine, problem: Option<(Uuid, Error)>) -> Self {
        let mut app = Self::blank();
        #[cfg(any(target_os = "macos", windows))]
        {
            app.tray = crate::tray::Tray::new(ctx, engine.clone());
        }
        let jobs = Jobs::new(engine, ctx.clone());
        jobs.load();
        jobs.watch();
        app.jobs = Some(jobs);
        if let Some((id, error)) = problem {
            app.opened(id, Err(error));
        }
        app
    }

    /// For tests and screenshots: fixed data, no engine, no threads.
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
    pub fn set_theme(&mut self, theme: ThemeChoice) {
        if let Some(snap) = &mut self.snap {
            snap.metadata.settings.theme = theme;
        }
    }

    #[doc(hidden)]
    pub fn set_installed(&mut self, apps: Vec<InstalledApp>) {
        self.installed = Some(apps);
    }

    pub(crate) fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.snap.as_ref()?.metadata.profile(id)
    }

    // ---- Events -------------------------------------------------------------------------------

    fn handle(&mut self, ctx: &Context, event: Event) {
        match event {
            Event::Loaded(Ok(snap)) => {
                self.failure = None;
                #[cfg(any(target_os = "macos", windows))]
                if let Some(tray) = &mut self.tray {
                    tray.update(&snap.metadata);
                }
                self.snap = Some(*snap);
            }
            Event::Loaded(Err(e)) => self.failure = Some(e.to_string()),
            Event::States(Ok(states)) => self.states = states,
            Event::States(Err(_)) => {
                let why = "The list of running programs could not be read.";
                self.states.values_mut().for_each(|s| *s = RunState::Unknown(why.into()));
            }
            Event::Installed(apps) => self.installed = Some(apps),
            Event::Inspected(Ok(found)) => {
                self.looking = false;
                self.choose(Subject::App(found));
            }
            Event::Inspected(Err(e)) => {
                self.looking = false;
                self.say(Note::Bad, e.to_string());
            }
            Event::Created(Ok(profiles)) => {
                let kind = profiles.first().map(|p| p.route.kind());
                self.review = None;
                if kind == Some(RouteKind::Terminal) {
                    self.page = Page::Profiles;
                    self.say(
                        Note::Good,
                        format!(
                            "Created {}. Copy a profile's command and run it in your terminal.",
                            count(profiles.len(), "profile")
                        ),
                    );
                } else {
                    self.guide = SignInGuide { queue: profiles.iter().map(|p| p.id).collect(), at: 0, moved: false };
                    self.page = Page::SignIn;
                    self.notice = None;
                }
            }
            Event::Created(Err(e)) => {
                if let Some(review) = &mut self.review {
                    review.creating = false;
                }
                self.say(Note::Bad, e.to_string());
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
                        self.say(Note::Good, "The check passed.".to_owned());
                        self.actions.extend(id.map(Action::Open));
                    }
                    Ok(evidence) => check.state = CheckState::Done(evidence),
                    Err(e) => check.state = CheckState::Stopped(e.to_string()),
                }
            }
            Event::Size { id, bytes } => {
                if let Some(remove) = self.remove.as_mut().filter(|r| r.id == id) {
                    remove.bytes = Some(bytes);
                }
            }
            Event::Removed(Ok(()), _) => {
                self.remove = None;
                self.selected = None;
                self.say(Note::Good, "Profile removed.".to_owned());
            }
            Event::Removed(Err(e), id) => {
                if let Some(remove) = self.remove.as_mut().filter(|r| r.id == id) {
                    remove.working = false;
                    remove.failed = Some(e.to_string());
                }
            }
            Event::Preview(id, Ok(preview)) => {
                if let Some(run) = self.run.as_mut().filter(|r| r.id == id) {
                    run.preview = Some(preview);
                }
            }
            Event::Preview(_, Err(e)) => {
                self.run = None;
                self.say(Note::Bad, e.to_string());
            }
            Event::WorkspaceItem { label, result } => {
                if let Some(run) = &mut self.run {
                    run.lines.push(match result {
                        Ok(Opened::Started(_)) => (Note::Good, format!("{label} opened")),
                        Ok(Opened::AlreadyOpen { .. }) => (Note::Good, format!("{label} was already open")),
                        Err(e) => (Note::Bad, format!("{label}: {e}")),
                    });
                }
            }
            Event::WorkspaceDone => {
                if let Some(run) = &mut self.run {
                    run.finished = true;
                }
            }
            Event::Report(Ok(lines)) => {
                if std::mem::take(&mut self.copy_report) {
                    let text = lines.iter().map(|(k, v)| format!("{k}: {v}\n")).collect::<String>();
                    ctx.copy_text(text);
                    self.say(Note::Good, "Support summary copied. It has no names, addresses or accounts.".to_owned());
                }
            }
            Event::Report(Err(e)) => self.say(Note::Bad, e.to_string()),
            Event::Done(Ok(message)) if message.is_empty() => {}
            Event::Done(Ok(message)) => self.say(Note::Good, message),
            Event::Done(Err(e)) => self.say(Note::Bad, e.to_string()),
        }
    }

    fn opened(&mut self, id: Uuid, result: Result<Opened>) {
        match result {
            Ok(Opened::Started(_)) => {
                self.notice = None;
            }
            Ok(Opened::AlreadyOpen { focused: true }) => {}
            Ok(Opened::AlreadyOpen { focused: false }) => {
                let label = self.profile(id).map_or_else(String::new, |p| p.label.clone());
                self.say(Note::Info, format!("{label} is already open. Look for its window."));
            }
            Err(Error::CheckNeeded { adapter, .. }) => {
                self.check = Some(CheckDialog { adapter, open_after: Some(id), state: CheckState::Ask });
            }
            Err(e) => self.say(Note::Bad, e.to_string()),
        }
    }

    fn say(&mut self, kind: Note, text: String) {
        self.notice = Some((kind, text));
    }

    fn choose(&mut self, subject: Subject) {
        let route = self.routes(&subject).iter().position(|r| r.available).unwrap_or(0);
        self.review = Some(Review { subject, route, drafts: Draft::suggestions(3), many_ok: false, creating: false });
        self.rename_taken();
        self.page = Page::Review;
        self.notice = None;
    }

    /// Suggested names step aside for profiles that already exist.
    fn rename_taken(&mut self) {
        let (Some(review), Some(snap)) = (&mut self.review, &self.snap) else {
            return;
        };
        let key = subject_key(&review.subject);
        let taken: Vec<String> =
            snap.metadata.profiles.iter().filter(|p| p.app == key).map(|p| p.label.to_lowercase()).collect();
        for draft in &mut review.drafts {
            let base = draft.label.clone();
            let mut n = 2;
            while taken.contains(&draft.label.to_lowercase()) {
                draft.label = format!("{base} {n}");
                n += 1;
            }
        }
    }

    /// Every way to open the chosen product, including the ones that cannot be used and why.
    pub fn routes(&self, subject: &Subject) -> Vec<RouteOption> {
        let mut routes = Vec::new();
        let Some(snap) = &self.snap else {
            return routes;
        };
        let state = |id: &str| snap.readiness.get(id).cloned().unwrap_or(Readiness::NotInstalled);
        let usable =
            |r: &Readiness| matches!(r, Readiness::Ready(_) | Readiness::NeedsCheck { .. } | Readiness::Documented);

        let (record, site) = match subject {
            Subject::App(found) => {
                let gate = match found.adapter {
                    Some(a) if a.route == RouteKind::Web => {
                        Readiness::Held(format!("{} opens websites. Add the website you want to use in it.", a.name))
                    }
                    _ => found.readiness.clone(),
                };
                routes.push(RouteOption {
                    kind: RouteKind::Desktop,
                    title: format!("{} app", found.app.name),
                    detail: gate.summary(),
                    available: usable(&gate),
                    source: Source::App(found.app.path.clone()),
                });
                (found.website, None)
            }
            Subject::Record(entry) if entry.surface == Surface::Web => {
                for a in adapter::ADAPTERS.iter().filter(|a| a.product == entry.id && a.route == RouteKind::Desktop) {
                    let gate = state(a.id);
                    if let Some(install) =
                        snap.metadata.installs.get(a.id).map(|i| i.path.clone()).or_else(|| platform::find_installed(a))
                    {
                        routes.push(RouteOption {
                            kind: RouteKind::Desktop,
                            title: a.name.to_owned(),
                            detail: gate.summary(),
                            available: usable(&gate),
                            source: Source::App(install),
                        });
                    }
                }
                (Some(*entry), None)
            }
            Subject::Record(entry) => {
                if let Some(a) = adapter::get(entry.id.as_str()) {
                    let gate = state(a.id);
                    let source = match a.route {
                        RouteKind::Terminal => Some(Source::Terminal { adapter: a.id.to_owned() }),
                        _ => platform::find_installed(a).map(Source::App),
                    };
                    routes.push(RouteOption {
                        kind: a.route,
                        title: a.name.to_owned(),
                        detail: gate.summary(),
                        available: usable(&gate) && source.is_some(),
                        source: source.unwrap_or(Source::App(PathBuf::new())),
                    });
                } else {
                    routes.push(RouteOption {
                        kind: if entry.surface == Surface::Cli { RouteKind::Terminal } else { RouteKind::Desktop },
                        title: entry.name.clone(),
                        detail: entry.review.summary().to_owned(),
                        available: false,
                        source: Source::App(PathBuf::new()),
                    });
                }
                (entry.related_web_id.as_deref().and_then(|id| Catalog::built_in().get(id)), None)
            }
            Subject::Site { site, name } => (None, Some((site.clone(), name.clone()))),
        };
        // Websites that are not reviewed go through "Add website", where the address is confirmed.
        let record = record.filter(|e| REVIEWED_WEB.contains(&e.id.as_str()));
        if record.is_none() && site.is_none() {
            return routes;
        }
        let differs =
            matches!(subject, Subject::App(_)) || matches!(subject, Subject::Record(e) if e.surface != Surface::Web);
        for browser in &snap.browsers {
            let available = browser.app.is_some() && usable(&browser.readiness);
            let mut detail = browser.readiness.summary();
            if differs && available {
                detail = format!("{detail}. The website has different features from the app.");
            }
            let id = browser.adapter.id.to_owned();
            let (name, source) = match (&record, &site) {
                (Some(e), _) => (e.name.clone(), Source::Preset { id: e.id.clone(), browser: id }),
                (None, Some((site, name))) => {
                    (name.clone(), Source::Website { site: site.clone(), name: name.clone(), browser: id })
                }
                (None, None) => continue,
            };
            routes.push(RouteOption {
                kind: RouteKind::Web,
                title: format!("{name} website in {}", browser.adapter.name),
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
                if page == Page::Add {
                    self.query.clear();
                    self.address.clear();
                    self.site_name.clear();
                    if self.installed.is_none() {
                        self.job(|j| j.list_installed());
                    }
                }
                self.page = page;
                self.selected = None;
                self.notice = None;
            }
            Action::AddWebsite => {
                self.actions.push_front(Action::Go(Page::Add));
                self.focus_address = true;
            }
            Action::Pick(path) => {
                self.looking = true;
                self.notice = None;
                self.job(|j| j.inspect(path));
            }
            Action::Choose(subject) => self.choose(subject),
            Action::Browse => self.job(|j| j.choose_app()),
            Action::Create => {
                let routes = self.review.as_ref().map(|r| self.routes(&r.subject)).unwrap_or_default();
                if let Some(review) = &mut self.review
                    && let Some(route) = routes.into_iter().nth(review.route).filter(|r| r.available)
                {
                    review.creating = true;
                    let drafts = review.drafts.clone();
                    self.notice = None;
                    self.job(|j| j.create(route.source, drafts));
                }
            }
            Action::Open(id) => {
                if self.opening.insert(id) {
                    self.job(|j| j.open(id));
                }
            }
            Action::Select(id) => self.selected = id,
            Action::Edit(id) => {
                self.edit = self
                    .profile(id)
                    .map(|p| EditDialog { id, draft: Draft { label: p.label.clone(), color: p.color, icon: p.icon } });
            }
            Action::SaveEdit => {
                if let Some(EditDialog { id, draft }) = self.edit.take() {
                    self.job(|j| j.edit(id, draft));
                }
            }
            Action::Archive(id) => {
                let label = self.profile(id).map_or_else(String::new, |p| p.label.clone());
                self.selected = None;
                self.job(|j| j.archive(id, &label));
            }
            Action::Restore(id) => {
                let label = self.profile(id).map_or_else(String::new, |p| p.label.clone());
                self.job(|j| j.restore(id, &label));
            }
            Action::AskRemove(id) => {
                self.remove = Some(RemoveDialog { id, bytes: None, failed: None, working: false });
                self.job(|j| j.size(id));
            }
            Action::Remove { permanently } => {
                if let Some(remove) = &mut self.remove {
                    remove.working = true;
                    remove.failed = None;
                    let id = remove.id;
                    self.job(|j| j.remove(id, permanently));
                }
            }
            Action::Shortcut(id) => match std::env::current_exe() {
                Ok(program) => self.job(|j| j.shortcut(id, program)),
                Err(e) => self.say(Note::Bad, e.to_string()),
            },
            Action::CopyCommand(id) => {
                ctx.copy_text(terminal_command(id));
                self.say(Note::Good, "Command copied. Paste it into your terminal.".to_owned());
            }
            Action::AskCheck { adapter, open_after } => {
                self.check = Some(CheckDialog { adapter, open_after, state: CheckState::Ask });
            }
            Action::StartCheck => {
                if let Some(check) = &mut self.check {
                    check.state = CheckState::Running("Starting".to_owned());
                    let adapter = check.adapter.clone();
                    self.job(|j| j.check(adapter));
                }
            }
            Action::CloseCheck => self.check = None,
            Action::Guide(queue) => {
                self.guide = SignInGuide { queue, at: 0, moved: false };
                self.selected = None;
                self.page = Page::SignIn;
            }
            Action::Answer(id, answer) => {
                self.job(|j| j.sign_in(id, answer));
                if answer == SignIn::WrongWindow {
                    self.guide.moved = true;
                } else {
                    self.actions.push_back(Action::GuideNext);
                }
            }
            Action::GuideNext => {
                self.guide.moved = false;
                self.guide.at += 1;
                self.notice = None;
                if self.guide.at >= self.guide.queue.len() {
                    self.page = Page::Profiles;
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
                let draft = std::mem::take(&mut self.workspace);
                self.page = Page::Workspaces;
                self.job(|j| j.save_workspace(draft.id, draft.name, draft.items));
            }
            Action::DeleteWorkspace(id) => self.job(|j| j.delete_workspace(id)),
            Action::PickFolder(id) => {
                let send = self.folder_in.clone();
                self.job(|j| {
                    j.choose_folder(move |folder| {
                        let _ = send.send((id, folder));
                    });
                });
            }
            Action::PreviewWorkspace(id) => {
                self.run = Some(WorkspaceRun { id, preview: None, started: false, finished: false, lines: Vec::new() });
                self.job(|j| j.preview(id));
            }
            Action::RunWorkspace => {
                if let Some(run) = &mut self.run {
                    run.started = true;
                    let id = run.id;
                    self.job(|j| j.open_workspace(id));
                }
            }
            Action::CloseWorkspaceRun => self.run = None,
            Action::Settings(settings) => {
                if let Some(snap) = &mut self.snap {
                    snap.metadata.settings = settings.clone();
                }
                self.job(|j| j.settings(move |s| *s = settings));
            }
            Action::CopyReport => {
                self.copy_report = true;
                self.job(|j| j.doctor());
            }
            Action::Say(kind, text) => self.say(kind, text),
        }
    }

    fn job(&self, start: impl FnOnce(&Jobs)) {
        if let Some(jobs) = &self.jobs {
            start(jobs);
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
        self.follow_settings(&ctx);
        self.notice_updates(&ctx);
        self.take_drop(&ctx);

        self.top_bar(ui);
        self.side_bar(ui);
        self.notice_bar(ui);
        self.details_panel(ui);
        let page = palette(ui).page;
        egui::CentralPanel::default().frame(Frame::new().fill(page).inner_margin(Margin::symmetric(24, 18))).show(
            ui,
            |ui| {
                egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink(false).show(ui, |ui| {
                    // Long lines are hard to read; the page keeps a comfortable width.
                    ui.set_max_width(ui.available_width().min(820.0));
                    if let Some(failure) = &self.failure {
                        theme::note(ui, Note::Bad, failure);
                        return;
                    }
                    if self.snap.is_none() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Reading your profiles");
                        });
                        return;
                    }
                    match self.page {
                        Page::Profiles => self.profiles_page(ui),
                        Page::Add => self.add_page(ui),
                        Page::Review => self.review_page(ui),
                        Page::SignIn => self.sign_in_page(ui),
                        Page::Workspaces => self.workspaces_page(ui),
                        Page::EditWorkspace => self.edit_workspace_page(ui),
                        Page::Compatibility => self.compatibility_page(ui),
                        Page::Settings => self.settings_page(ui),
                    }
                });
            },
        );
        self.dialogs(&ctx);
        self.carry_out(&ctx);
    }

    /// Apps update while RunApart is in the background. Coming back looks at them again, so a
    /// changed version shows up before anything is opened.
    fn notice_updates(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.focused);
        if focused && !self.was_focused && self.looked_at.elapsed().as_secs() > 60 {
            self.looked_at = std::time::Instant::now();
            self.job(Jobs::load);
        }
        self.was_focused = focused;
    }

    fn follow_settings(&mut self, ctx: &Context) {
        let Some(settings) = self.snap.as_ref().map(|s| &s.metadata.settings) else {
            return;
        };
        if self.applied.as_ref() == Some(settings) {
            return;
        }
        ctx.set_theme(match settings.theme {
            ThemeChoice::System => egui::ThemePreference::System,
            ThemeChoice::Light => egui::ThemePreference::Light,
            ThemeChoice::Dark => egui::ThemePreference::Dark,
        });
        ctx.set_zoom_factor(settings.text_scale.clamp(0.8, 2.0));
        let still = settings.reduce_motion || platform::reduce_motion();
        ctx.all_styles_mut(|s| s.animation_time = if still { 0.0 } else { 0.12 });
        self.applied = Some(settings.clone());
    }

    fn take_drop(&mut self, ctx: &Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_owned()).collect());
        match dropped.as_slice() {
            [] => {}
            [one] => self.actions.push_back(Action::Pick(one.clone())),
            _ => self.say(Note::Info, "Drop one app at a time.".to_owned()),
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        let p = palette(ui);
        Panel::top("top")
            .frame(Frame::new().fill(p.page).inner_margin(Margin::symmetric(16, 10)))
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    crate::icon::draw(ui, 26.0);
                    ui.label(theme::text("RunApart", theme::strong()).size(17.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::primary(ui, true, &format!("{}  Add", ph::PLUS)).clicked() {
                            self.actions.push_back(Action::Go(Page::Add));
                        }
                        ui.add_space(4.0);
                        let width = (ui.available_width() - 40.0).clamp(120.0, 340.0);
                        let search = ui.add(
                            TextEdit::singleline(&mut self.query)
                                .hint_text("Search profiles, apps and websites")
                                .prefix(ph::MAGNIFYING_GLASS)
                                .desired_width(width)
                                .margin(Margin::symmetric(10, 7)),
                        );
                        name(&search, Role::TextInput, "Search profiles, apps and websites");
                        if search.changed() && !self.query.is_empty() && !matches!(self.page, Page::Add) {
                            self.page = Page::Profiles;
                        }
                        let find = ui.input_mut(|i| {
                            i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::F))
                        });
                        if find {
                            search.request_focus();
                        }
                    });
                });
            });
    }

    fn side_bar(&mut self, ui: &mut Ui) {
        let p = palette(ui);
        let narrow = ui.available_width() < 720.0;
        Panel::left("side")
            .exact_size(if narrow { 56.0 } else { 176.0 })
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.page).inner_margin(Margin { left: 10, right: 6, top: 8, bottom: 12 }))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let items = [
                    (Page::Profiles, ph::STACK, "Profiles"),
                    (Page::Workspaces, ph::SQUARES_FOUR, "Workspaces"),
                    (Page::Compatibility, ph::LIST_CHECKS, "Compatibility"),
                    (Page::Settings, ph::GEAR_SIX, "Settings"),
                ];
                for (page, glyph, label) in items {
                    let here = match self.page {
                        Page::Add | Page::Review | Page::SignIn => Page::Profiles,
                        Page::EditWorkspace => Page::Workspaces,
                        other => other,
                    } == page;
                    let text = if narrow { glyph.to_owned() } else { format!("{glyph}   {label}") };
                    let fill = if here { p.raised } else { egui::Color32::TRANSPARENT };
                    let button =
                        theme::row_button(theme::text(text, egui::TextStyle::Button), "", 36.0, ui.available_width())
                            .fill(fill);
                    let response = ui.add(button);
                    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, here, label));
                    if narrow {
                        response.clone().on_hover_text(label);
                    }
                    if response.clicked() {
                        self.actions.push_back(Action::Go(page));
                    }
                }
            });
    }

    fn notice_bar(&mut self, ui: &mut Ui) {
        let Some((kind, text)) = self.notice.clone() else {
            return;
        };
        let page = palette(ui).page;
        Panel::bottom("notice")
            .frame(Frame::new().fill(page).inner_margin(Margin::symmetric(24, 10)))
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let width = ui.available_width() - 44.0;
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        theme::note(ui, kind, &text);
                    });
                    if theme::icon_button(ui, ph::X, "Dismiss message").clicked() {
                        self.notice = None;
                    }
                });
            });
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

pub(crate) fn subject_key(subject: &Subject) -> String {
    match subject {
        Subject::App(found) => found.adapter.map_or_else(String::new, |a| a.product.to_owned()),
        Subject::Record(entry) => adapter::get(&entry.id).map_or_else(|| entry.id.clone(), |a| a.product.to_owned()),
        Subject::Site { site, .. } => format!("site:{}", site.host),
    }
}

/// Gives a control its spoken name.
pub(crate) fn name(response: &egui::Response, role: Role, label: &str) {
    let enabled = response.enabled();
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(role);
        node.set_label(label);
        if !enabled {
            node.set_disabled();
        }
    });
}

pub(crate) fn count(n: usize, what: &str) -> String {
    if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") }
}

pub(crate) fn route_text(profile: &Profile) -> String {
    let adapter = adapter::get(profile.route.adapter()).map_or("an unknown app", |a| a.name);
    match profile.route {
        Route::Web { .. } => format!("Website in {adapter}"),
        Route::Desktop { .. } => "Desktop app".to_owned(),
        Route::Terminal { .. } => "Terminal tool".to_owned(),
    }
}

/// Whether the adapter has a check that can be run again.
pub(crate) fn checkable(id: &str) -> bool {
    adapter::get(id).is_some_and(|a| matches!(a.gate, Gate::BrowserCheck | Gate::LaunchCheck))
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
