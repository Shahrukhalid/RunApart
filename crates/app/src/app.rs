//! What the window knows and does. Screens only draw and queue actions; they are carried out here.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::symbols as ph;
use eframe::egui::{self, Context, Frame, Id, Key, Margin, Modifiers, Ui};
use runapart_core::adapter::{self, ADAPTERS, Adapter};
use runapart_core::added::Added;
use runapart_core::engine::Seen;
use runapart_core::engine::{Closed, Draft, Engine, Installed, Opened, Way};
use runapart_core::error::Recovery;
use runapart_core::handover::{Link, Receivers};
use runapart_core::model::{Profile, Separation, Settings, SignIn, ThemeChoice};
use runapart_core::platform;
use runapart_core::process::RunState;
use runapart_core::{Error, Result};
use uuid::Uuid;

use crate::glass::Ground;
use crate::jobs::{Event, Jobs, Message, Requests, Snapshot};
use crate::news::{News, Wish};
use crate::parts::{self, Art, Tone, number_in};
use crate::queue::{Pause, Queue};
use crate::theme::{self, colors};
use crate::views::LinkDialog;

/// New copies from one click. More than this is a slip of the finger; the next click adds more.
pub(crate) const MOST_COPIES: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Accounts,
    Settings,
}

/// Which profiles the workspace shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    /// A card for each app.
    #[default]
    Home,
    /// Every copy by itself.
    All,
    Running,
    Attention,
    Away,
}

impl Section {
    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "Profiles",
            Self::All => "All copies",
            Self::Running => "Running",
            Self::Attention => "Needs attention",
            Self::Away => "Put away",
        }
    }
    pub fn tag(self) -> &'static str {
        match self {
            Self::Home => "section.home",
            Self::All => "section.all",
            Self::Running => "section.running",
            Self::Attention => "section.attention",
            Self::Away => "section.away",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Home => ph::SQUARES_FOUR,
            Self::All => ph::STACK,
            Self::Running => ph::PLAY_CIRCLE,
            Self::Attention => ph::WARNING,
            Self::Away => ph::ARCHIVE,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    App,
    Recent,
}

pub struct RenameDialog {
    pub id: Uuid,
    pub draft: Draft,
    pub fresh: bool,
    /// The request on its way, and what it asked for.
    pub(crate) saving: Option<(u64, Draft)>,
    pub problem: Option<String>,
}

/// Which app, and how many new copies of it.
pub struct NewDialog {
    pub app: String,
    pub count: String,
    /// The chosen app was brought into sight once.
    pub(crate) seen: bool,
}

pub struct RemoveDialog {
    pub id: Uuid,
    pub bytes: Option<u64>,
    pub failed: Option<String>,
    /// The bin itself refused, so deleting for good is worth a question of its own.
    pub no_bin: bool,
    pub(crate) working: Option<u64>,
}

/// The separate question before something that cannot be undone.
pub struct EraseDialog {
    pub id: Uuid,
    pub bytes: Option<u64>,
    pub sure: bool,
    pub failed: Option<String>,
    pub(crate) working: Option<u64>,
}

pub struct DetailsDialog {
    pub id: Uuid,
    pub bytes: Option<u64>,
}

/// Something under a row that needs the person, with the way forward that fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    Failed(String),
    /// What was said about its account could not be saved.
    NotSaved(SignIn, String),
    /// Its folder is gone.
    Missing(String),
    /// It is open, but was not seen using its own folder.
    Unconfirmed,
    /// Its window is closed, but it goes on working.
    Background,
    /// It was not opened together with others, and why.
    Skipped(String),
    /// A second program turned up while its window was asked for.
    PerhapsTwice,
}

pub(crate) struct Toast {
    pub tone: Tone,
    pub words: String,
    /// When it was drawn first, on the clock of the window. A machine that stands still for a moment
    /// takes nothing away before anybody could read it.
    pub since: Option<f64>,
    /// A copy that was just put away and can come back.
    pub undo: Option<Uuid>,
}

/// What the window shows for a copy. Not knowing is never shown as "not open".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Checking,
    Open,
    Opening,
    Closed,
    Unknown(String),
}

/// Requested while drawing, carried out afterwards. Always names its target by id.
#[derive(Clone, Debug)]
pub enum Action {
    Go(Page),
    ShowSection(Section),
    /// Only this app, or all of them.
    ShowApp(Option<String>),
    /// New copies, as many as chosen, each with a login of its own. The first opens at once, the
    /// next when that one is signed in.
    New(&'static str),
    /// Exactly one, whatever number is set.
    NewOne(&'static str),
    /// The same as a question: which app, and how many.
    AskNew,
    /// Puts the cursor into the search.
    Find,
    Sort(Order),
    Quit,
    /// Which apps work with RunApart, and where to get them.
    AskApps,
    /// What RunApart is and who makes it.
    About,
    /// About a new version of RunApart itself.
    Update(Wish),
    ShowFile(PathBuf),
    /// A program or a shortcut that was dropped on the window.
    Dropped(PathBuf),
    Rename(Uuid),
    Save,
    /// Exactly these, because the person asked for each of them.
    Open(Vec<Uuid>),
    /// All that are ready, together. Each is checked again right before it starts.
    OpenTogether(Vec<Uuid>),
    /// The next new copy of this app, whatever keeps it waiting.
    NextNew(String),
    /// Opens those of an app that have to be looked at again, one after another.
    Review(&'static str),
    /// None of the waiting copies of this app open by themselves any more.
    CancelWaiting(String),
    /// The ones that were not opened for lack of memory.
    OpenHeld,
    ForgetHeld,
    /// Passes the link that was asked about on to this copy, or to the normal app.
    PassOn(Option<Uuid>),
    OpenLink(&'static str),
    /// The app the way it always was, without an account of RunApart.
    OpenNormal(&'static str),
    Close(Uuid),
    CloseAll(Vec<Uuid>),
    /// Its app is not there, or it is not wanted after all.
    LeaveMissing,
    /// Closes it, and then asks whether it should go for good.
    CloseAndRemove(Uuid),
    AskEnd(Uuid),
    End,
    SignedIn(Uuid, SignIn),
    Dismiss(Uuid),
    /// Takes a notice off the screen, by what it is about.
    Hide(String),
    /// An app beside the supported ones.
    AddApp(Added),
    TakeAppAway(&'static str),
    StartAfresh(Uuid),
    AskReset(Uuid),
    Reset,
    Shortcut(Uuid),
    Details(Uuid),
    CloseDetails,
    ShowFolder(Uuid),
    PutAway(Uuid),
    Restore(Uuid),
    AskRemove(Uuid),
    Remove,
    AskErase,
    Erase,
    /// Goes on with a removal that stopped halfway.
    FinishRemoval(Uuid),
    NoticesSeen,
    Recover {
        use_backup: bool,
    },
    Settings(Settings),
    OpenAtLogin(bool),
    CopyReport,
    LookAgain,
}

#[derive(Default)]
pub struct App {
    pub(crate) jobs: Option<Jobs>,
    pub(crate) snap: Option<Snapshot>,
    /// What was seen last. A copy that is not in here has not been looked at yet.
    states: HashMap<Uuid, RunState>,
    originals: HashMap<&'static str, RunState>,
    /// Why the list of programs could not be read, as long as that is so.
    blind: Option<String>,
    states_at: u64,
    loaded_at: u64,
    pub(crate) page: Page,
    requests: Requests,
    pub(crate) opening: HashMap<Uuid, u64>,
    opening_normal: HashMap<&'static str, u64>,
    pub(crate) closing: HashMap<Uuid, u64>,
    /// Shown under a row until it is dealt with.
    pub(crate) problems: HashMap<Uuid, Problem>,
    /// New copies that wait for the one before them to be signed in.
    pub(crate) queue: Queue,
    /// Copies from an earlier run were put into the line once.
    queued: bool,
    /// Answers about a sign-in that are on their way to the list: request, answer, and what the
    /// list says until then.
    answers: HashMap<Uuid, (u64, SignIn, SignIn)>,
    /// What is typed in the number box of each app: how many new copies to open.
    pub(crate) counts: HashMap<&'static str, String>,
    creating: HashMap<&'static str, u64>,
    /// Who was in the last list.
    known: HashSet<Uuid>,
    pub(crate) held: Option<(Vec<Uuid>, u64)>,
    pub(crate) search: String,
    pub(crate) section: Section,
    pub(crate) app: Option<String>,
    pub(crate) order: Order,
    pub(crate) room: Option<crate::views::Room>,
    /// Where a picture of the window goes, when the packaged program is tried out.
    pub picture: Option<PathBuf>,
    frames: u32,
    /// What the system gives for the ground of the window.
    pub ground: Ground,
    pub(crate) apps_open: bool,
    /// Apps on this computer that could be added. `None` until they were looked for.
    pub(crate) others: Option<Vec<Added>>,
    /// Notices that were taken off the screen.
    hidden: HashSet<String>,
    /// Closed because they should go for good.
    going: HashSet<Uuid>,
    pub(crate) about: bool,
    /// New versions of RunApart itself.
    pub news: News,
    #[cfg(target_os = "macos")]
    pub menu: Option<crate::menu::Bar>,
    wishes: Vec<Wish>,
    pub(crate) drawer_shown: bool,
    /// A link from the browser, and the question which copy it is for.
    pub asked: Option<LinkDialog>,
    /// Links that the system brings while the window is there.
    pub links: Option<std::sync::mpsc::Receiver<String>>,
    /// The window was opened for one link, and has nothing else in it.
    only_link: bool,
    /// What had the keyboard before a dialog opened. It gets it back.
    focus: Option<Id>,
    was_asking: bool,
    pub(crate) new: Option<NewDialog>,
    pub(crate) rename: Option<RenameDialog>,
    link: Option<&'static str>,
    pub(crate) remove: Option<RemoveDialog>,
    pub(crate) erase: Option<EraseDialog>,
    pub(crate) end: Option<Uuid>,
    /// A copy that was to open while its app is not installed.
    pub(crate) missing: Option<Uuid>,
    pub(crate) reset: Option<Uuid>,
    pub(crate) details: Option<DetailsDialog>,
    pub(crate) toast: Option<Toast>,
    pub(crate) failure: Option<String>,
    pub(crate) recovery: Option<Recovery>,
    pub(crate) recovering: bool,
    icons: HashMap<PathBuf, Option<parts::Icon>>,
    icons_wanted: Vec<PathBuf>,
    find: bool,
    /// The title bar of the window, where the system has one of its own.
    pub title: crate::glass::Title,
    /// Whose details were shown last. The menu goes for this one.
    pub(crate) looked_at_last: Option<Uuid>,
    quit: bool,
    /// Icons from the web, for services and for apps that are not here.
    logos: HashMap<&'static str, Option<parts::Icon>>,
    logos_wanted: Vec<&'static Adapter>,
    pub(crate) actions: VecDeque<Action>,
    settings_op: Option<u64>,
    /// What was sent to the engine. Tests use it to prove that nothing is sent twice.
    sent: Vec<(&'static str, u64)>,
    looked_at: Option<Instant>,
    /// The window is closed already, and only what was being opened is still finished.
    leaving: bool,
    /// Something went wrong meanwhile that a person has to see.
    trouble: bool,
    /// Said once: copies do not need RunApart.
    told_free: bool,
    /// Takes the window off the screen when the system ends the program without asking.
    pub hide: Option<Box<dyn Fn()>>,
    was_focused: bool,
    applied: Option<Settings>,
    placed: bool,
    #[cfg(any(target_os = "macos", windows))]
    tray: Option<crate::tray::Tray>,
}

impl App {
    /// `problem` is set when a shortcut could not open its account by itself.
    pub fn new(ctx: &Context, engine: Engine, problem: Option<(Uuid, Result<Opened>)>) -> Self {
        let mut app = Self { was_focused: true, looked_at: Some(Instant::now()), ..Self::default() };
        let metadata = engine.metadata();
        // Known before the first frame, so the window never flashes in the other theme.
        ctx.set_theme(theme_of(&metadata.as_ref().map(|m| m.settings.clone()).unwrap_or_default()));
        let jobs = Jobs::new(engine, ctx.clone());
        #[cfg(any(target_os = "macos", windows))]
        {
            crate::tray::listen(ctx, jobs.engine.clone(), jobs.reply());
            app.tray = crate::tray::Tray::new();
        }
        jobs.finish_interrupted_removals();
        jobs.load(0);
        jobs.watch();
        app.requests = jobs.reply().requests;
        app.jobs = Some(jobs);
        if let Some((id, result)) = problem {
            // A shortcut of a copy that is no longer in the list has no row to show this under.
            match (metadata.is_ok_and(|m| m.profile(id).is_some()), &result) {
                (false, Err(e)) => app.failure = Some(format!("The shortcut could not open its copy. {e}")),
                _ => app.opened(id, result),
            }
        }
        app
    }

    /// A small window with nothing but the question about one link.
    pub fn for_link(ctx: &Context, engine: Engine, asked: LinkDialog) -> Self {
        let metadata = engine.metadata().unwrap_or_default();
        ctx.set_theme(theme_of(&metadata.settings));
        let snap = Snapshot { metadata, ..Snapshot::default() };
        let jobs = Jobs::new(engine, ctx.clone());
        let requests = jobs.reply().requests;
        let (jobs, asked, snap) = (Some(jobs), Some(asked), Some(snap));
        Self { jobs, snap, asked, requests, only_link: true, was_focused: true, queued: true, ..Self::default() }
    }

    /// A window with made-up content and no engine, for tests.
    #[doc(hidden)]
    pub fn preview(snap: Snapshot, states: HashMap<Uuid, RunState>, originals: &[&'static str]) -> Self {
        let running = |id: &&'static str| (*id, RunState::Running(1));
        let mut all: HashMap<_, _> = snap.installed.iter().map(|i| (i.adapter.id, RunState::Stopped)).collect();
        all.extend(originals.iter().map(running));
        let section = Section::All;
        Self { snap: Some(snap), states, originals: all, was_focused: true, queued: true, section, ..Self::default() }
    }
    /// The same before its first list, as right after a start.
    #[doc(hidden)]
    pub fn starting() -> Self {
        Self { was_focused: true, ..Self::default() }
    }
    #[doc(hidden)]
    pub fn sent(&self) -> &[(&'static str, u64)] {
        &self.sent
    }
    #[doc(hidden)]
    pub fn line_up(&mut self, app: &str, ids: impl IntoIterator<Item = Uuid>) {
        self.queue.join(app, ids);
    }
    #[doc(hidden)]
    pub fn warns_about(&self, id: Uuid) -> bool {
        self.snap.iter().flat_map(|s| &s.metadata.profiles).any(|p| p.id == id && self.has_trouble(p))
    }
    #[doc(hidden)]
    pub fn act(&mut self, action: Action) {
        self.actions.push_back(action);
    }

    fn job(&mut self, what: &'static str, job: impl FnOnce(&Jobs, u64)) -> u64 {
        let op = self.requests.number();
        self.send(op, what, job);
        op
    }

    fn send(&mut self, op: u64, what: &'static str, job: impl FnOnce(&Jobs, u64)) {
        self.sent.push((what, op));
        if let Some(jobs) = &self.jobs {
            job(jobs, op);
        }
    }

    pub(crate) fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.snap.as_ref()?.metadata.profile(id)
    }

    pub(crate) fn accounts_of(&self, app: &str) -> Vec<Profile> {
        let all = self.snap.iter().flat_map(|s| &s.metadata.profiles);
        all.filter(|p| p.app == app).cloned().collect()
    }

    /// Everything that copies can be made of: the supported apps, and what the person added.
    pub(crate) fn adapters(&self) -> Vec<&'static Adapter> {
        self.snap.as_ref().map_or_else(|| ADAPTERS.iter().collect(), |s| s.metadata.apps())
    }

    pub(crate) fn app_of(&self, id: Uuid) -> Option<&'static Adapter> {
        adapter::get(&self.profile(id)?.app)
    }

    /// Only for an app that RunApart knows. For any other one there is nothing to get.
    pub(crate) fn app_is_missing(&self, id: Uuid) -> bool {
        self.app_of(id).is_some_and(|a| self.installed(a.id).is_none())
    }

    pub(crate) fn is_hidden(&self, notice: &str) -> bool {
        self.hidden.contains(notice)
    }

    pub(crate) fn installed(&self, app: &str) -> Option<&Installed> {
        self.snap.as_ref()?.installed.iter().find(|i| i.adapter.id == app)
    }

    pub(crate) fn shown(&self, id: Uuid) -> Shown {
        if self.opening.contains_key(&id) { Shown::Opening } else { self.shown_as(self.states.get(&id)) }
    }

    pub(crate) fn normal_shown(&self, app: &str) -> Shown {
        if self.opening_normal.contains_key(app) { Shown::Opening } else { self.shown_as(self.originals.get(app)) }
    }

    fn shown_as(&self, state: Option<&RunState>) -> Shown {
        match (&self.blind, state) {
            (Some(why), _) => Shown::Unknown(why.clone()),
            (None, None) => Shown::Checking,
            (None, Some(RunState::Running(_))) => Shown::Open,
            (None, Some(RunState::Stopped)) => Shown::Closed,
            (None, Some(RunState::Unknown(why))) => Shown::Unknown(why.clone()),
        }
    }

    /// The person's latest answer, also before it is saved.
    pub(crate) fn sign_in_of(&self, profile: &Profile) -> SignIn {
        self.answers.get(&profile.id).map_or(profile.sign_in, |(_, answer, _)| *answer)
    }

    /// Why this copy cannot start together with others, or nothing if it can. The engine asks the
    /// same again right before it starts.
    pub(crate) fn not_together(&self, profile: &Profile) -> Option<&'static str> {
        let Some(app) = self.installed(&profile.app).filter(|i| i.problem.is_none()) else {
            return Some("Its app is not available.");
        };
        if self.answers.contains_key(&profile.id) {
            return Some("Its account is not confirmed.");
        }
        // Known from the answer already, before the list was read again.
        if matches!(self.problems.get(&profile.id), Some(Problem::Unconfirmed | Problem::PerhapsTwice)) {
            return Some("It was not seen using its own folder last time.");
        }
        self.snap.as_ref()?.metadata.not_together(profile.id, app.adapter.revision, &app.build)
    }

    /// Closed ones of this app that were fine once and have to be looked at again after a change.
    pub(crate) fn to_review(&self, app: &str) -> Vec<Profile> {
        let Some(here) = self.installed(app).filter(|i| i.problem.is_none()) else { return Vec::new() };
        let (revision, build) = (here.adapter.revision, here.build.clone());
        let stale = |p: &Profile| match self.sign_in_of(p) {
            SignIn::LookAgain => true,
            SignIn::Confirmed => p.separation(revision, Some(&build)) == Separation::NeedsReview,
            _ => false,
        };
        let closed = |p: &Profile| self.shown(p.id) == Shown::Closed && !self.is_waiting(p);
        self.accounts_of(app).into_iter().filter(|p| stale(p) && closed(p)).collect()
    }

    /// Copies that can start together: closed for certain, seen in their own folder before, and with
    /// an account that the person confirmed.
    pub(crate) fn ready(&self, accounts: &[Profile]) -> Vec<Uuid> {
        let ready = |p: &&Profile| self.shown(p.id) == Shown::Closed && self.not_together(p).is_none();
        accounts.iter().filter(ready).map(|p| p.id).collect()
    }

    /// New copies of this app are being made.
    pub(crate) fn is_creating(&self, app: &str) -> bool {
        self.creating.contains_key(app)
    }

    pub(crate) fn is_waiting(&self, profile: &Profile) -> bool {
        self.queue.is_waiting(&profile.app, profile.id)
    }

    /// The app's own icon, once it was read.
    pub(crate) fn icon(&mut self, path: &Path) -> Option<Art> {
        match self.icons.get(path) {
            Some(icon) => icon.as_ref().map(parts::Icon::art),
            None => {
                self.icons.insert(path.to_owned(), None);
                self.icons_wanted.push(path.to_owned());
                None
            }
        }
    }

    fn may_look_online(&self) -> bool {
        self.snap.as_ref().is_some_and(|s| s.metadata.settings.logos)
    }

    pub(crate) fn art(&mut self, adapter: &'static Adapter, path: Option<&Path>) -> Art {
        // Its own icon, if it is here. Then the one its maker has on the web, and until that is there
        // its first letters.
        let own = path.filter(|_| adapter.web.is_none());
        if let Some(own) = own {
            match self.icon(own) {
                Some(icon) => return icon,
                None if self.icons_wanted.iter().any(|p| p == own) => return Art::Letter,
                None => {}
            }
        }
        match self.logos.get(adapter.id) {
            Some(Some(logo)) => return logo.art(),
            Some(None) => {}
            None => {
                self.logos.insert(adapter.id, None);
                self.logos_wanted.push(adapter);
            }
        }
        adapter.web.map_or(Art::Letter, |web| {
            let [r, g, b] = web.colour;
            Art::Tile(web.letters, egui::Color32::from_rgb(r, g, b))
        })
    }

    /// For an app by its id, wherever it is installed.
    pub(crate) fn art_of(&mut self, app: &str) -> Art {
        let path = self.installed(app).map(|i| i.path.clone());
        adapter::get(app).map_or(Art::Letter, |adapter| self.art(adapter, path.as_deref()))
    }

    // ---- Links from the browser ---------------------------------------------------------------

    /// What the system brought since the last look.
    fn take_links(&mut self, ctx: &Context) {
        let came: Vec<String> = self.links.iter().flat_map(|l| l.try_iter()).collect();
        for link in came.iter().filter_map(|text| Link::read(text)) {
            self.job("who", |j, op| j.receivers(op, link));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// With no copy open there is nothing to ask: it is for the normal app.
    fn link_came(&mut self, link: Link, who: Receivers) {
        let direct = who.copies.is_empty();
        self.asked = Some(LinkDialog { direct, ..LinkDialog::new(link, who) });
        if direct {
            self.pass_on(None);
        }
    }

    fn pass_on(&mut self, to: Option<Uuid>) {
        let Some(link) = self.asked.as_ref().filter(|a| a.working.is_none()).map(|a| a.link.clone()) else { return };
        let op = self.job("pass on", |j, op| j.pass_on(op, link, to));
        self.asked.iter_mut().for_each(|a| (a.working, a.failed) = (Some((op, to)), None));
    }

    fn passed_on(&mut self, op: u64, result: Result<()>) {
        let Some(asked) = self.asked.as_mut().filter(|a| a.working.is_some_and(|(by, _)| by == op)) else { return };
        let to = asked.working.take().and_then(|(_, to)| to);
        if let Err(e) = result {
            asked.failed = Some(e.to_string());
            return;
        }
        self.asked = None;
        let name = to.and_then(|id| self.profile(id)).map(|p| p.label.clone());
        self.say(Tone::Good, format!("Passed on to {}.", name.as_deref().unwrap_or("your normal app")));
    }

    // ---- Events -------------------------------------------------------------------------------

    fn receive(&mut self, ctx: &Context) {
        let messages: Vec<Message> = self.jobs.iter().flat_map(|j| j.receive.try_iter()).collect();
        for message in messages {
            self.take(ctx, message);
        }
    }

    /// Worker threads finish in any order. A list or a look at the programs that is older than the
    /// one on the screen is dropped.
    #[doc(hidden)]
    pub fn take(&mut self, ctx: &Context, message: Message) {
        let newest = match message.event {
            Event::Loaded(_) => &mut self.loaded_at,
            Event::States(_) => &mut self.states_at,
            _ => return self.handle(ctx, message.op, message.event),
        };
        if message.at >= *newest {
            *newest = message.at;
            self.handle(ctx, message.op, message.event);
        }
    }

    /// `op` is the request that is answered. What waits for another one is left alone.
    #[doc(hidden)]
    pub fn handle(&mut self, ctx: &Context, op: u64, event: Event) {
        match event {
            Event::Loaded(Ok(mut snap)) => {
                // A choice that is still being saved is newer than this list.
                if let (Some(_), Some(now)) = (self.settings_op, &self.snap) {
                    snap.metadata.settings = now.metadata.settings.clone();
                }
                // So is an answer about a sign-in.
                for (id, (_, answer, saved)) in &mut self.answers {
                    if let Some(p) = snap.metadata.profiles.iter_mut().find(|p| p.id == *id) {
                        (*saved, p.sign_in) = (p.sign_in, *answer);
                    }
                }
                self.snap = Some(*snap);
                self.follow_list();
                // It was installed meanwhile, so what was asked for goes on.
                if let Some(id) = self.missing.filter(|id| !self.app_is_missing(*id)) {
                    self.missing = None;
                    if self.profile(id).is_some() {
                        self.actions.push_back(Action::Open(vec![id]));
                    }
                }
                (self.recovery, self.recovering) = (None, false);
                self.refresh_tray();
            }
            Event::Loaded(Err(Error::Recover(recovery))) => {
                (self.recovery, self.recovering) = (Some(recovery), false);
            }
            Event::Loaded(Err(e)) => self.failure = Some(e.to_string()),
            Event::States(Ok(states)) => {
                (self.states, self.blind) = (states, None);
                self.advance_all();
                self.refresh_tray();
            }
            // Shown as unknown, never as "not open": a second copy could be started otherwise.
            Event::States(Err(e)) => {
                self.blind = Some(e.to_string());
                self.refresh_tray();
            }
            Event::LinkCame(link, Ok(who)) => self.link_came(link, who),
            Event::LinkCame(_, Err(e)) => self.say(Tone::Bad, e.to_string()),
            Event::PassedOn(result) => self.passed_on(op, result),
            Event::Originals(open) => self.originals = open,
            Event::Icon(path, picture) => {
                let icon = picture.map(|p| parts::Icon::new(ctx, &path.to_string_lossy(), &crate::icon::on_tile(p)));
                self.icons.insert(path, icon);
            }
            Event::Logo(app, picture) => {
                let icon = picture.map(|p| parts::Icon::new(ctx, app, &p));
                self.logos.insert(app, icon);
            }
            Event::Created(app, results) => {
                if self.creating.get(app) != Some(&op) {
                    return;
                }
                self.creating.remove(app);
                self.created(app, results);
            }
            Event::Renamed(result) => self.renamed(op, result),
            Event::Asked(action) => self.actions.push_back(*action),
            Event::Menu(tag) => self.actions.extend(self.menu_step(&tag)),
            Event::Opening(id) => drop(self.opening.insert(id, op)),
            Event::Opened(id, result) => {
                // Only the request that has this copy can say what became of it.
                if self.opening.get(&id) != Some(&op) {
                    return;
                }
                self.stop_opening(id, op);
                self.opened(id, result);
            }
            Event::Held(ids, free) => {
                for id in &ids {
                    if self.opening.get(id) == Some(&op) {
                        self.stop_opening(*id, op);
                    }
                }
                self.held = Some((ids, free));
                self.trouble = true;
            }
            Event::NormalOpened(app, result) => {
                if self.opening_normal.get(app) != Some(&op) {
                    return;
                }
                self.opening_normal.remove(app);
                match result {
                    Ok(Opened::NotShown | Opened::PerhapsTwice) => self.say(Tone::Info, NOT_SHOWN),
                    Ok(_) => {}
                    Err(e) => {
                        self.trouble = true;
                        self.say(Tone::Bad, e.to_string());
                    }
                }
            }
            Event::Closed(id, result) => {
                if self.closing.get(&id) != Some(&op) {
                    return;
                }
                self.closing.remove(&id);
                let going = self.going.remove(&id);
                match result {
                    Ok(Closed::Gone) => {
                        self.problems.remove(&id);
                        if going {
                            self.states.insert(id, RunState::Stopped);
                            self.actions.push_back(Action::AskRemove(id));
                        } else if let Some(name) = self.profile(id).map(|p| p.label.clone()) {
                            self.say(Tone::Good, format!("{name} is closed. Its login is kept."));
                        }
                    }
                    Ok(Closed::Waiting) => {
                        let name = self.profile(id).map_or_else(|| "It".to_owned(), |p| p.label.clone());
                        self.say(
                            Tone::Warn,
                            format!("{name} is still open. It may be waiting for an answer in its window."),
                        );
                    }
                    Ok(Closed::Background) => drop(self.problems.insert(id, Problem::Background)),
                    Err(e) => self.say(Tone::Warn, e.to_string()),
                }
            }
            Event::Ended(id, result) => {
                if self.closing.get(&id) != Some(&op) {
                    return;
                }
                self.closing.remove(&id);
                match result {
                    Ok(()) => drop(self.problems.remove(&id)),
                    Err(e) => drop(self.problems.insert(id, Problem::Failed(e.to_string()))),
                }
            }
            Event::SignInSaved(id, result) => {
                // A newer answer for the same copy is still on its way.
                let Some((_, answer, saved)) = self.answers.get(&id).copied().filter(|(by, ..)| *by == op) else {
                    return;
                };
                self.answers.remove(&id);
                let app = self.profile(id).map(|p| p.app.clone());
                match (result, app) {
                    // Only what is saved counts. The next one opens from here, not from the click.
                    (Ok(()), Some(app)) if answer == SignIn::Confirmed => {
                        self.queue.done(&app, id);
                        self.advance(&app);
                    }
                    (Ok(()), _) => {}
                    (Err(e), _) => {
                        if let Some(p) = self.profile_mut(id) {
                            p.sign_in = saved;
                        }
                        if matches!(e, Error::Outdated) {
                            let words = "Something about it changed since you answered. Look at its window once more.";
                            self.problems.insert(id, Problem::Failed(words.into()));
                            return;
                        }
                        self.problems.insert(id, Problem::NotSaved(answer, format!("Your answer was not saved. {e}")));
                    }
                }
            }
            Event::Others(found) => self.others = Some(found),
            Event::AppAdded(Ok(app)) => {
                self.apps_open = false;
                self.say(Tone::Good, format!("{} is on your home screen now.", app.name));
                self.actions.push_back(Action::ShowApp(Some(app.id.to_owned())));
            }
            Event::AppAdded(Err(e)) => self.say(Tone::Bad, e.to_string()),
            Event::Size(id, bytes) => {
                self.remove.iter_mut().filter(|d| d.id == id).for_each(|d| d.bytes = Some(bytes));
                self.erase.iter_mut().filter(|d| d.id == id).for_each(|d| d.bytes = Some(bytes));
                self.details.iter_mut().filter(|d| d.id == id).for_each(|d| d.bytes = Some(bytes));
            }
            Event::Removed(id, result) => self.removed(op, id, result),
            Event::PutAway(id, result) => match result {
                Ok(()) => {
                    self.forget(id);
                    self.say(Tone::Good, "Put away. Its login and data are kept.");
                    self.toast.iter_mut().for_each(|t| t.undo = Some(id));
                }
                Err(e) => self.say(Tone::Bad, e.to_string()),
            },
            Event::SettingsSaved(result) => {
                if self.settings_op == Some(op) {
                    self.settings_op = None;
                }
                if let Err(e) = result {
                    self.say(Tone::Bad, e.to_string());
                }
            }
            Event::Report(Ok(lines)) => {
                ctx.copy_text(lines.iter().map(|(k, v)| format!("{k}: {v}\n")).collect());
                self.say(Tone::Good, "Copied. It contains no names, folders or account details.");
            }
            Event::Report(Err(e)) | Event::Done(Err(e)) => {
                self.recovering = false;
                self.say(Tone::Bad, e.to_string());
            }
            Event::Done(Ok(message)) => {
                if !message.is_empty() {
                    self.say(Tone::Good, message);
                }
            }
        }
    }

    /// The copies that were made stay, whatever happened to the others.
    fn created(&mut self, app: &'static str, results: Vec<Result<Profile>>) {
        let mut made = VecDeque::new();
        self.trouble |= results.iter().any(Result::is_err);
        for result in results {
            match result {
                Ok(profile) => made.push_back(profile.id),
                Err(e) if made.is_empty() => self.say(Tone::Bad, e.to_string()),
                Err(e) => {
                    let words = format!(
                        "{} made. The next one failed: {e} Choose how many are missing and try again.",
                        crate::parts::count_copies(made.len())
                    );
                    self.say(Tone::Warn, words);
                }
            }
        }
        self.queue.join(app, made);
        self.advance(app);
    }

    /// Opens the next new copy of an app if nothing of that app is waiting for a login.
    fn advance(&mut self, app: &str) {
        let busy = self.accounts_of(app).iter().any(|p| {
            let open = matches!(self.shown(p.id), Shown::Open | Shown::Opening | Shown::Unknown(_));
            open && (self.sign_in_of(p) != SignIn::Confirmed || self.answers.contains_key(&p.id))
        });
        // Without the app they keep their places.
        if self.installed(app).is_some()
            && let Some(next) = self.queue.next(app, busy)
        {
            self.open(vec![next], Way::ByItself, false);
        }
    }

    /// The app that is chosen, or the first one that works, and one copy.
    pub(crate) fn first_choice(&self) -> Option<NewDialog> {
        let first = self.snap.as_ref()?.installed.iter().find(|i| i.problem.is_none() && i.adapter.web.is_none());
        // Not of a website from before: there are no new copies of those.
        let here = self.app.clone().filter(|a| adapter::get(a).is_some_and(|a| a.web.is_none()));
        let app = here.or(first.map(|i| i.adapter.id.to_owned()));
        self.choice_of(app.as_deref().unwrap_or(ADAPTERS[0].id))
    }

    pub(crate) fn choice_of(&self, app: &str) -> Option<NewDialog> {
        Some(NewDialog { app: app.to_owned(), count: "1".into(), seen: false })
    }

    /// Something changed that may have kept a line waiting.
    fn advance_all(&mut self) {
        let apps: Vec<String> = self.queue.lines().map(|(app, _)| app.to_owned()).collect();
        apps.iter().for_each(|app| self.advance(app));
    }

    /// After every new list: what left it is forgotten, and once at the start the copies that were
    /// still waiting get their places back. They stay closed until the person goes on.
    fn follow_list(&mut self) {
        let Some(snap) = &self.snap else { return };
        if !std::mem::replace(&mut self.queued, true) {
            let fresh = |p: &&Profile| p.last_opened.is_none() && p.sign_in == SignIn::Pending;
            // One alone needs no turn, and its own row says what is to do.
            let several =
                |p: &&Profile| snap.metadata.profiles.iter().filter(fresh).filter(|o| o.app == p.app).count() > 1;
            for p in snap.metadata.profiles.iter().filter(fresh).filter(several) {
                self.queue.join(&p.app, [p.id]);
                self.queue.pause_line(&p.app, Pause::Restart);
            }
        }
        let gone: Vec<Uuid> = self.queue.members().filter(|id| snap.metadata.profile(*id).is_none()).collect();
        // A copy that was just made may not be in an older list that arrives late.
        for id in gone.into_iter().filter(|id| self.known.contains(id)) {
            self.queue.forget(id);
        }
        self.known = snap.metadata.profiles.iter().map(|p| p.id).collect();
        self.held.iter_mut().for_each(|(ids, _)| ids.retain(|id| self.known.contains(id)));
        self.held = self.held.take().filter(|(ids, _)| !ids.is_empty());
        self.advance_all();
    }

    fn profile_mut(&mut self, id: Uuid) -> Option<&mut Profile> {
        self.snap.as_mut()?.metadata.profiles.iter_mut().find(|p| p.id == id)
    }

    fn stop_opening(&mut self, id: Uuid, op: u64) {
        self.opening.remove(&id);
        self.requests.release(id, op);
    }

    fn opened(&mut self, id: Uuid, result: Result<Opened>) {
        let problem = match result {
            Ok(Opened::Started(_) | Opened::AlreadyOpen) => None,
            Ok(Opened::NotShown) => return self.say(Tone::Info, NOT_SHOWN),
            Ok(Opened::Unconfirmed(_)) => Some(Problem::Unconfirmed),
            Ok(Opened::PerhapsTwice) => Some(Problem::PerhapsTwice),
            Err(Error::Skipped(why)) => Some(Problem::Skipped(why)),
            // From a shortcut on the desktop, or the app went away meanwhile.
            Err(e) if self.app_of(id).is_some_and(|a| a.missing() == e.to_string()) => {
                self.missing = Some(id);
                self.trouble = true;
                return;
            }
            Err(e @ Error::FolderMissing(_)) => Some(Problem::Missing(e.to_string())),
            Err(e) => Some(Problem::Failed(e.to_string())),
        };
        let app = self.profile(id).map(|p| p.app.clone());
        // What was said about it before may be said again.
        let about = id.to_string();
        self.hidden.retain(|notice| !notice.contains(&about));
        let Some(problem) = problem else {
            self.problems.remove(&id);
            if let Some(name) = self.profile(id).map(|p| p.label.clone())
                && !std::mem::replace(&mut self.told_free, true)
            {
                self.say(Tone::Good, format!("{name} is open. It stays open when you close RunApart."));
            }
            app.iter().for_each(|app| self.queue.fine(app, id));
            return;
        };
        self.problems.insert(id, problem);
        self.trouble = true;
        // Whatever went wrong would go wrong with the next new one too.
        if let Some(app) = app {
            self.queue.pause(&app, id, Pause::Trouble);
        }
    }

    fn renamed(&mut self, op: u64, result: Result<()>) {
        let ours = self.rename.as_mut().filter(|r| r.saving.as_ref().is_some_and(|(by, _)| *by == op));
        match (ours, result) {
            (Some(rename), Ok(())) => {
                // Typed on while it was being saved: that is not lost.
                let same = rename.saving.take().is_some_and(|(_, asked)| asked == rename.draft);
                if same {
                    self.rename = None;
                }
            }
            (Some(rename), Err(e)) => {
                rename.saving = None;
                rename.problem = Some(e.to_string());
            }
            // The dialog is gone or belongs to another copy.
            (None, Err(e)) => self.say(Tone::Bad, format!("The name was not changed. {e}")),
            (None, Ok(())) => {}
        }
    }

    fn removed(&mut self, op: u64, id: Uuid, result: Result<()>) {
        let asked = self.remove.as_mut().filter(|d| d.id == id && d.working == Some(op));
        let erased = self.erase.as_mut().filter(|d| d.id == id && d.working == Some(op));
        match result {
            Ok(()) => {
                if asked.is_some() {
                    self.remove = None;
                }
                if erased.is_some() {
                    self.erase = None;
                }
                self.forget(id);
                self.say(Tone::Good, "Copy removed from this computer.");
            }
            Err(e) => {
                let words = e.to_string();
                if let Some(dialog) = asked {
                    dialog.no_bin = matches!(e, Error::Bin(_));
                    (dialog.working, dialog.failed) = (None, Some(words));
                } else if let Some(dialog) = erased {
                    (dialog.working, dialog.sure, dialog.failed) = (None, false, Some(words));
                } else {
                    self.say(Tone::Bad, words);
                }
            }
        }
    }

    /// Nothing about a copy that left the list may turn up again.
    fn forget(&mut self, id: Uuid) {
        self.problems.remove(&id);
        self.answers.remove(&id);
        self.queue.forget(id);
        self.details = self.details.take().filter(|d| d.id != id);
    }

    pub(crate) fn say(&mut self, tone: Tone, words: impl Into<String>) {
        self.toast = Some(Toast { tone, words: words.into(), since: None, undo: None });
    }

    fn refresh_tray(&mut self) {
        #[cfg(any(target_os = "macos", windows))]
        if let (Some(tray), Some(snap)) = (&mut self.tray, &self.snap) {
            let blind = self.blind.clone().map(RunState::Unknown);
            tray.update(snap, |id| blind.clone().or_else(|| self.states.get(&id).cloned()));
        }
    }

    // ---- Actions ------------------------------------------------------------------------------

    fn carry_out(&mut self) {
        while let Some(action) = self.actions.pop_front() {
            self.apply(action);
        }
        if !self.icons_wanted.is_empty() {
            let paths = std::mem::take(&mut self.icons_wanted);
            self.job("icons", |j, op| j.icons(op, paths));
        }
        if !self.logos_wanted.is_empty() {
            let (apps, online) = (std::mem::take(&mut self.logos_wanted), self.may_look_online());
            self.job("logos", |j, op| j.logos(op, apps, online));
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Go(page) => self.page = page,
            Action::NewOne(id) => {
                self.counts.insert(id, "1".into());
                self.actions.push_front(Action::New(id));
            }
            Action::Find => (self.page, self.find) = (Page::Accounts, true),
            Action::Sort(order) => self.order = order,
            Action::Quit => self.quit = true,
            // One choice at a time: a view of everything, or one app.
            Action::ShowSection(section) => {
                (self.page, self.section, self.app) = (Page::Accounts, section, None);
                self.search.clear();
            }
            Action::ShowApp(app) => {
                let section = if app.is_some() { Section::All } else { Section::Home };
                (self.page, self.section, self.app) = (Page::Accounts, section, app);
                self.search.clear();
            }
            Action::PassOn(to) => self.pass_on(to),
            Action::OpenLink(url) => self.link = Some(url),
            Action::AskNew => self.new = self.first_choice(),
            Action::AskApps => {
                self.apps_open = true;
                self.job("others", Jobs::others);
            }
            Action::AddApp(app) => drop(self.job("add", |j, op| j.add_app(op, app))),
            Action::TakeAppAway(id) => {
                self.actions.push_back(Action::ShowSection(Section::Home));
                self.job("take away", |j, op| {
                    j.change(op, move |e| e.take_app_away(id).map(|()| "It is off the list.".into()));
                });
            }
            Action::Hide(notice) => drop(self.hidden.insert(notice)),
            Action::About => self.about = true,
            Action::Update(wish) => {
                // One dialog at a time.
                self.about = false;
                self.wishes.push(wish);
            }
            Action::ShowFile(file) => {
                self.job("file", |j, op| j.change(op, move |_| platform::reveal(&file).map(|()| String::new())));
            }
            Action::Dropped(path) => self.dropped(&path),
            Action::New(app) => {
                // A double click makes one copy. The next click adds one more to the line.
                if !self.is_creating(app) {
                    // Back to one, so a later click does not make many by surprise.
                    let count = self.counts.remove(app).map_or(1, |text| number_in(&text, MOST_COPIES));
                    let op = self.job("create", |j, op| j.create(op, app, count));
                    self.creating.insert(app, op);
                }
            }
            Action::Rename(id) => {
                let Some(p) = self.profile(id) else { return };
                let draft = Draft { label: p.label.clone(), color: p.color, icon: p.icon };
                self.rename = Some(RenameDialog { id, draft, fresh: true, saving: None, problem: None });
            }
            Action::Save => {
                let Some((id, draft)) =
                    self.rename.as_ref().filter(|r| r.saving.is_none()).map(|r| (r.id, r.draft.clone()))
                else {
                    return;
                };
                let (program, asked) = (std::env::current_exe().ok(), draft.clone());
                let op = self.job("rename", |j, op| j.rename(op, id, draft, program));
                if let Some(rename) = &mut self.rename {
                    (rename.saving, rename.problem) = (Some((op, asked)), None);
                }
            }
            Action::LeaveMissing => self.missing = None,
            // Nothing to try: it is said at once what has to be there first.
            Action::Open(ids) if ids.len() == 1 && self.app_is_missing(ids[0]) => self.missing = Some(ids[0]),
            Action::Open(ids) => {
                for id in &ids {
                    if let Some(app) = self.profile(*id).map(|p| p.app.clone()) {
                        self.queue.opened_by_hand(&app, *id);
                    }
                }
                self.open(ids, Way::ByItself, false);
            }
            Action::OpenTogether(ids) => self.open_together(ids, false),
            // Only the memory is overruled.
            Action::OpenHeld => {
                if let Some((ids, _)) = self.held.take() {
                    self.open_together(ids, true);
                }
            }
            // It stays in the line, and what is missing is said.
            Action::NextNew(app) if self.installed(&app).is_none() => {
                self.missing = self.queue.line(&app).and_then(|line| line.waiting.front().copied());
            }
            Action::NextNew(app) => {
                self.queue.go_on(&app);
                if let Some(next) = self.queue.next(&app, false) {
                    self.open(vec![next], Way::ByItself, false);
                }
            }
            Action::CancelWaiting(app) => self.queue.cancel(&app),
            Action::ForgetHeld => self.held = None,
            Action::OpenNormal(app) => {
                if !self.opening_normal.contains_key(app) {
                    let op = self.job("normal", |j, op| j.open_normal(op, app));
                    self.opening_normal.insert(app, op);
                }
            }
            Action::Close(id) => {
                if !self.closing.contains_key(&id) {
                    let op = self.job("close", |j, op| j.close(op, id));
                    self.closing.insert(id, op);
                }
            }
            Action::CloseAll(ids) => ids.into_iter().rev().for_each(|id| self.actions.push_front(Action::Close(id))),
            Action::CloseAndRemove(id) => {
                self.going.insert(id);
                self.actions.push_front(Action::Close(id));
            }
            Action::AskEnd(id) => self.end = Some(id),
            Action::End => {
                if let Some(id) = self.end.take().filter(|id| !self.closing.contains_key(id)) {
                    let op = self.job("end", |j, op| j.end(op, id));
                    self.closing.insert(id, op);
                }
            }
            Action::Review(app) => {
                let ids: Vec<Uuid> = self.to_review(app).iter().map(|p| p.id).collect();
                self.queue.join(app, ids);
                self.advance(app);
            }
            // Only somebody who sees its window can say that.
            Action::SignedIn(id, SignIn::Confirmed) if !self.is_open(id) => {
                self.say(Tone::Warn, "Open it first and look which account its window shows.");
            }
            Action::SignedIn(id, answer) => {
                let Some((app, before)) = self.profile(id).map(|p| (p.app.clone(), p.sign_in)) else { return };
                let saved = self.answers.get(&id).map_or(before, |(_, _, saved)| *saved);
                let Some(mut seen) = self.profile(id).map(Seen::of) else { return };
                seen.answers.push(saved);
                let op = self.job("sign-in", |j, op| j.sign_in(op, id, answer, seen));
                self.answers.insert(id, (op, answer, saved));
                self.profile_mut(id).into_iter().for_each(|p| p.sign_in = answer);
                self.problems.remove(&id);
                if answer == SignIn::WrongWindow {
                    self.queue.pause(&app, id, Pause::WrongAccount);
                }
            }
            Action::Dismiss(id) => drop(self.problems.remove(&id)),
            Action::StartAfresh(id) => {
                self.problems.remove(&id);
                self.job("afresh", |j, op| {
                    j.change(op, move |e| {
                        e.start_afresh(id).map(|()| "It has an empty folder now. Open it and sign in.".into())
                    });
                });
            }
            Action::AskReset(id) => self.reset = Some(id),
            Action::Reset => {
                if let Some(id) = self.reset.take() {
                    self.job("reset", |j, op| {
                        j.change(op, move |e| e.reset(id).map(|()| "It starts empty now. Open it and sign in.".into()));
                    });
                }
            }
            Action::Shortcut(id) => match (std::env::current_exe(), self.may_look_online()) {
                (Ok(program), online) => drop(self.job("shortcut", |j, op| {
                    j.shortcut(op, id, program, online);
                })),
                (Err(e), _) => self.say(Tone::Bad, e.to_string()),
            },
            Action::Details(id) => {
                self.looked_at_last = Some(id);
                self.details = Some(DetailsDialog { id, bytes: None });
                self.job("size", |j, op| j.size(op, id));
            }
            Action::CloseDetails => self.details = None,
            Action::ShowFolder(id) => drop(self.job("folder", |j, op| {
                j.change(op, move |e| platform::reveal(&e.folder_of(id)?).map(|()| String::new()));
            })),
            Action::PutAway(id) => drop(self.job("put away", |j, op| j.put_away(op, id))),
            Action::Restore(id) => {
                self.toast = None;
                self.job("restore", |j, op| {
                    j.change(op, move |e| e.restore(id).map(|p| format!("{} is back in the list.", p.label)));
                });
            }
            Action::AskRemove(id) => {
                self.remove = Some(RemoveDialog { id, bytes: None, failed: None, no_bin: false, working: None });
                self.job("size", |j, op| j.size(op, id));
            }
            Action::Remove => {
                let Some(id) = self.remove.as_ref().filter(|r| r.working.is_none()).map(|r| r.id) else { return };
                let op = self.job("remove", |j, op| j.remove(op, id, false));
                self.remove.iter_mut().for_each(|r| (r.working, r.failed) = (Some(op), None));
            }
            Action::AskErase => {
                if let Some(remove) = self.remove.take() {
                    let RemoveDialog { id, bytes, .. } = remove;
                    self.erase = Some(EraseDialog { id, bytes, sure: false, failed: None, working: None });
                }
            }
            Action::Erase => {
                let ready = self.erase.as_ref().filter(|r| r.sure && r.working.is_none());
                let Some(id) = ready.map(|r| r.id) else { return };
                let op = self.job("erase", |j, op| j.remove(op, id, true));
                self.erase.iter_mut().for_each(|r| (r.working, r.failed) = (Some(op), None));
            }
            Action::FinishRemoval(id) => drop(self.job("finish", |j, op| {
                j.change(op, move |e| e.finish_removal(id).map(|()| "What was left of it is deleted.".into()));
            })),
            Action::NoticesSeen => {
                if let Some(snap) = &mut self.snap {
                    snap.metadata.recovered = None;
                    snap.metadata.set_aside.iter_mut().for_each(|a| a.seen = true);
                }
                self.job("seen", |j, op| j.change(op, |e| e.notices_seen().map(|()| String::new())));
            }
            Action::Recover { use_backup } => {
                let Some(asked) = self.recovery.clone() else { return };
                if !std::mem::replace(&mut self.recovering, true) {
                    let answer = move |e: &Engine| e.recover_as_asked(use_backup, &asked).map(|()| String::new());
                    self.job("recover", |j, op| j.change(op, answer));
                }
            }
            Action::Settings(settings) => {
                // Shown at once; the saved list follows.
                let Some(snap) = &mut self.snap else { return };
                if settings.logos != snap.metadata.settings.logos {
                    self.logos.clear();
                }
                let before = std::mem::replace(&mut snap.metadata.settings, settings.clone());
                self.settings_op = Some(self.job("settings", |j, op| j.settings(op, before, settings)));
            }
            Action::OpenAtLogin(on) => match std::env::current_exe() {
                Ok(program) => drop(self.job("login", |j, op| {
                    j.change(op, move |_| platform::set_open_at_login(&program, on).map(|()| String::new()));
                })),
                Err(e) => self.say(Tone::Bad, e.to_string()),
            },
            Action::CopyReport => drop(self.job("report", Jobs::report)),
            Action::LookAgain => {
                self.failure = None;
                self.job("load", Jobs::load);
            }
        }
    }

    /// Whatever changed since the button was drawn is looked at again, here for the words on the screen
    /// and in the engine for certain.
    fn open_together(&mut self, ids: Vec<Uuid>, whatever_memory: bool) {
        let mut good = Vec::new();
        for id in ids {
            let Some(why) = self.profile(id).map(|p| self.not_together(p)) else { continue };
            match why {
                None => good.push(id),
                Some(why) => drop(self.problems.insert(id, Problem::Skipped(why.to_owned()))),
            }
        }
        self.open(good, Way::Together, whatever_memory);
    }

    /// Each account is asked for once, however often the button is pressed and from wherever.
    fn open(&mut self, ids: Vec<Uuid>, way: Way, whatever_memory: bool) {
        let op = self.requests.number();
        let free = |id: &Uuid| !self.opening.contains_key(id) && self.requests.take(*id, op);
        let ids: Vec<Uuid> = ids.into_iter().filter(free).collect();
        if ids.is_empty() {
            return;
        }
        for id in &ids {
            self.problems.remove(id);
            self.opening.insert(*id, op);
        }
        self.held.iter_mut().for_each(|(held, _)| held.retain(|id| !ids.contains(id)));
        self.held = self.held.take().filter(|(held, _)| !held.is_empty());
        self.send(op, "open", |j, op| j.open(op, ids, way, whatever_memory));
    }

    // ---- Leaving ------------------------------------------------------------------------------

    /// Open copies need nothing from RunApart, so closing its window is the end of it. Only what
    /// was asked for a moment ago and has not started yet is finished first, with the window gone.
    /// If that needs an answer, the window comes back.
    fn leave(&mut self, ctx: &Context) {
        let asked = ctx.input(|i| i.viewport().close_requested());
        if !self.leaving {
            if asked && self.is_starting() {
                (self.leaving, self.trouble) = (true, false);
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        } else if self.trouble {
            self.leaving = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else if !self.is_starting() {
            if !asked {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else if asked {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    fn is_starting(&self) -> bool {
        // New copies are made first and opened by an action after that.
        !(self.opening.is_empty()
            && self.opening_normal.is_empty()
            && self.creating.is_empty()
            && self.actions.is_empty())
    }

    /// Quit from the menu of a Mac ends the program without asking first.
    fn finish_starting(&mut self) {
        let Some(ctx) = self.jobs.as_ref().map(|jobs| jobs.reply().context().clone()) else { return };
        if !self.is_starting() {
            return;
        }
        if let Some(hide) = &self.hide {
            hide();
        }
        let begin = Instant::now();
        while self.is_starting() && begin.elapsed() < Duration::from_secs(40) {
            std::thread::sleep(Duration::from_millis(50));
            self.receive(&ctx);
            self.carry_out();
        }
    }

    // ---- Drawing ------------------------------------------------------------------------------

    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        if self.only_link {
            return self.show_link(ui);
        }
        self.take_links(&ctx);
        self.news.tick(&ctx);
        self.news_outcome();
        self.leave(&ctx);
        self.fit_on_screen(&ctx);
        self.follow_settings(&ctx);
        self.notice_updates(&ctx);
        self.shortcuts(&ctx);
        #[cfg(target_os = "macos")]
        if let Some(mut bar) = self.menu.take() {
            bar.follow(&self.menus());
            self.menu = Some(bar);
        }

        theme::follow(&ctx);
        self.title.follow();
        self.shell(ui);
        self.dialogs(&ctx);
        self.keep_focus(&ctx);
        self.show_toast(&ctx);
        self.watch_for_drops(&ctx);
        self.carry_out();
        for wish in std::mem::take(&mut self.wishes) {
            self.news.wish(wish, &ctx);
            if let Some(trouble) = self.news.trouble.take() {
                self.say(Tone::Bad, trouble);
            }
            ctx.request_repaint();
        }
        self.take_picture(&ctx);
        if std::mem::take(&mut self.quit) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if let Some(url) = self.link.take() {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
    }

    /// The small window. It goes when the link is on its way or nobody wants it.
    fn show_link(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.follow_settings(&ctx);
        theme::follow(&ctx);
        self.title.follow();
        self.link_window(ui);
        self.carry_out();
        if self.asked.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Once everything is on the screen: a picture of it, as the graphics card drew it, and the end.
    fn take_picture(&mut self, ctx: &Context) {
        let Some(path) = &self.picture else { return };
        ctx.request_repaint();
        if self.snap.is_some() || self.recovery.is_some() || self.failure.is_some() {
            self.frames += 1;
        }
        if self.frames == 30 {
            let path = path.clone();
            ctx.request_screenshot(move |image| {
                let saved = crate::icon::save_png(&path, image.resolution(), image.pixels());
                if let Err(e) = &saved {
                    eprintln!("{}: {e}", path.display());
                }
                std::process::exit(i32::from(saved.is_err()));
            });
        }
    }

    /// A question is open that has to be answered first.
    pub(crate) fn asking(&self) -> bool {
        self.is_asked()
            || self.new.is_some()
            || self.apps_open
            || self.about
            || self.news.open
            || self.rename.is_some()
            || self.remove.is_some()
            || self.erase.is_some()
            || self.end.is_some()
            || self.missing.is_some()
            || self.reset.is_some()
    }

    /// After a dialog the keyboard goes on where it was.
    fn keep_focus(&mut self, ctx: &Context) {
        let over = self.details.is_some() && self.room.is_some_and(|r| !r.side);
        let asking = self.asking() || over;
        if self.was_asking && !asking {
            self.focus.take().into_iter().for_each(|id| ctx.memory_mut(|m| m.request_focus(id)));
        } else if !asking && !ctx.any_popup_open() {
            self.focus = ctx.memory(|m| m.focused());
        }
        self.was_asking = asking;
    }

    /// Whether the system shows the menus, and listens to their keys.
    pub(crate) fn has_system_menus(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.menu.is_some();
        #[cfg(not(target_os = "macos"))]
        false
    }

    fn shortcuts(&mut self, ctx: &Context) {
        if self.asking() || ctx.any_popup_open() {
            return;
        }
        self.menu_keys(ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            self.actions.push_back(Action::Find);
        }
        if std::mem::take(&mut self.find) {
            ctx.memory_mut(|m| m.request_focus(search_id()));
        } else if self.details.is_some() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.details = None;
        } else if self.page == Page::Settings && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.page = Page::Accounts;
        }
    }

    fn show_toast(&mut self, ctx: &Context) {
        let Some(Toast { tone, words, since, undo }) = &mut self.toast else { return };
        let now = ctx.input(|i| i.time);
        let left = if undo.is_some() { 10.0 } else { 6.0 } - (now - *since.get_or_insert(now));
        if left <= 0.0 {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_secs_f64(left));
        let p = colors();
        let (glyph, tint) = tone.look(p);
        egui::Area::new(Id::unique("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -20.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.popup)
                    .stroke(egui::Stroke::new(1.0, p.rim))
                    .corner_radius(theme::PILL)
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(520.0_f32.min(ctx.content_rect().width() - 64.0));
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(glyph).size(15.0).color(tint));
                            ui.add(egui::Label::new(words.as_str()).wrap());
                            if let Some(id) = undo
                                && crate::parts::secondary(ui, true, "Undo").clicked()
                            {
                                self.actions.push_back(Action::Restore(*id));
                            }
                        });
                    });
            });
    }

    /// On a small screen the usual size would hide the lower part of the window.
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

    /// Coming back to the window after a while looks for new and updated apps.
    fn notice_updates(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.focused);
        // Somebody may have closed a copy meanwhile, so what is open is looked at right away.
        if focused && !self.was_focused {
            self.job("look", Jobs::look_now);
        }
        let waits = self.missing.is_some() || self.looked_at.is_none_or(|t| t.elapsed().as_secs() > 60);
        if focused && !self.was_focused && waits {
            self.looked_at = Some(Instant::now());
            self.job("load", Jobs::load);
        }
        self.was_focused = focused;
    }
}

const NOT_SHOWN: &str = "It is open, but its window could not be brought forward. Click its icon in the Dock, the taskbar or the notification area.";

pub(crate) fn search_id() -> Id {
    Id::unique("search copies")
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

impl eframe::App for App {
    /// Also called while the window is gone.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.leaving {
            self.receive(ctx);
            self.carry_out();
            self.leave(ctx);
        }
    }
    fn on_exit(&mut self) {
        self.finish_starting();
        if self.news.has_more() {
            if let Some(hide) = &self.hide {
                hide();
            }
            #[cfg(any(target_os = "macos", windows))]
            drop(self.tray.take());
            self.news.finish();
        }
    }
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        // Nothing where the system draws the ground.
        if self.ground == Ground::Glass { [0.0; 4] } else { theme::colors().base.to_normalized_gamma_f32() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2, vec2};

    #[test]
    fn the_window_fits_on_small_screens() {
        let usual = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(876.0, 739.0));
        for screen in [vec2(1366.0, 768.0), vec2(1024.0, 768.0), vec2(1280.0, 720.0)] {
            let (size, at) = placement(screen, usual(86.0, 78.0)).expect("moved");
            assert!(at.x >= 0.0 && at.x + size.x <= screen.x && at.y + size.y <= screen.y - 24.0, "{screen} {size}");
        }
        assert!(placement(vec2(1920.0, 1080.0), usual(86.0, 78.0)).is_none());
        // On a second screen its size is not known, so the window stays where the system put it.
        assert!(placement(vec2(1366.0, 768.0), usual(1500.0, 40.0)).is_none());
    }
}
