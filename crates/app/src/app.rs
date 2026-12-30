//! What the window knows and does. Screens only draw and queue actions; they are carried out here.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{self, Context, Frame, Id, Key, Margin, Modifiers, TextureHandle, TextureId, Ui};
use runapart_core::engine::{Closed, Draft, Engine, Installed, Opened};
use runapart_core::error::Recovery;
use runapart_core::model::{Profile, Settings, SignIn, ThemeChoice};
use runapart_core::platform;
use runapart_core::process::RunState;
use runapart_core::{Error, Result};
use uuid::Uuid;

use crate::jobs::{Event, Jobs, Message, Snapshot};
use crate::parts::{Tone, number_in};
use crate::theme::{self, palette};

/// New copies from one click. More than this is a slip of the finger; the next click adds more.
pub(crate) const MOST_COPIES: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Accounts,
    Settings,
}

/// Which copies the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Open,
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
    /// Its folder is gone.
    Missing(String),
    /// It is open, but was not seen using its own folder.
    Unconfirmed,
    /// Its window is closed, but it goes on working.
    Background,
}

pub(crate) struct Toast {
    pub tone: Tone,
    pub words: String,
    pub since: Instant,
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
    /// New copies, as many as chosen, each with a login of its own. The first opens at once, the
    /// next when that one is signed in.
    New(&'static str),
    Rename(Uuid),
    Save,
    Open(Vec<Uuid>),
    /// The ones that were not opened for lack of memory.
    OpenHeld,
    ForgetHeld,
    /// The app the way it always was, without an account of RunApart.
    OpenNormal(&'static str),
    Close(Uuid),
    AskEnd(Uuid),
    End,
    SignedIn(Uuid, SignIn),
    Dismiss(Uuid),
    StartAfresh(Uuid),
    Shortcut(Uuid),
    Details(Uuid),
    ShowFolder(Uuid),
    PutAway(Uuid),
    Restore(Uuid),
    AskRemove(Uuid),
    Remove,
    AskErase,
    Erase,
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
    pub(crate) opening: HashMap<Uuid, u64>,
    opening_normal: HashMap<&'static str, u64>,
    pub(crate) closing: HashMap<Uuid, u64>,
    /// Shown under a row until it is dealt with.
    pub(crate) problems: HashMap<Uuid, Problem>,
    /// New copies that wait for the one before them to be signed in, per app.
    pub(crate) waiting: HashMap<String, VecDeque<Uuid>>,
    /// Apps whose waiting copies stay closed, because one showed the wrong account.
    pub(crate) halted: HashSet<String>,
    /// Answers about a sign-in that are on their way to the list.
    answers: HashMap<Uuid, (u64, SignIn)>,
    /// What is typed in the number box of each app: how many new copies to open.
    pub(crate) counts: HashMap<&'static str, String>,
    creating: HashMap<&'static str, u64>,
    pub(crate) held: Option<(Vec<Uuid>, u64)>,
    pub(crate) search: String,
    pub(crate) filter: Filter,
    pub(crate) show_put_away: bool,
    pub(crate) rename: Option<RenameDialog>,
    pub(crate) remove: Option<RemoveDialog>,
    pub(crate) erase: Option<EraseDialog>,
    pub(crate) end: Option<Uuid>,
    pub(crate) details: Option<DetailsDialog>,
    pub(crate) toast: Option<Toast>,
    pub(crate) failure: Option<String>,
    pub(crate) recovery: Option<Recovery>,
    pub(crate) recovering: bool,
    icons: HashMap<PathBuf, Option<TextureHandle>>,
    icons_wanted: Vec<PathBuf>,
    pub(crate) actions: VecDeque<Action>,
    settings_op: Option<u64>,
    /// Counts requests. Every answer carries the number of its request.
    ops: u64,
    /// What was sent to the engine. Tests use it to prove that nothing is sent twice.
    sent: Vec<(&'static str, u64)>,
    looked_at: Option<Instant>,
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
        // Known before the first frame, so the window never flashes in the other theme.
        let metadata = engine.metadata();
        ctx.set_theme(theme_of(&metadata.as_ref().map(|m| m.settings.clone()).unwrap_or_default()));
        let jobs = Jobs::new(engine, ctx.clone());
        #[cfg(any(target_os = "macos", windows))]
        {
            app.tray = crate::tray::Tray::new(ctx, jobs.engine.clone(), jobs.reply());
        }
        jobs.finish_interrupted_removals();
        jobs.load(0);
        jobs.watch();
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

    /// A window with made-up content and no engine, for tests.
    #[doc(hidden)]
    pub fn preview(snap: Snapshot, states: HashMap<Uuid, RunState>, originals: &[&'static str]) -> Self {
        let running = |id: &&'static str| (*id, RunState::Running(1));
        let mut all: HashMap<_, _> = snap.installed.iter().map(|i| (i.adapter.id, RunState::Stopped)).collect();
        all.extend(originals.iter().map(running));
        Self { snap: Some(snap), states, originals: all, was_focused: true, ..Self::default() }
    }
    #[doc(hidden)]
    pub fn sent(&self) -> &[(&'static str, u64)] {
        &self.sent
    }
    #[doc(hidden)]
    pub fn act(&mut self, action: Action) {
        self.actions.push_back(action);
    }

    fn job(&mut self, what: &'static str, job: impl FnOnce(&Jobs, u64)) -> u64 {
        self.ops += 1;
        self.sent.push((what, self.ops));
        if let Some(jobs) = &self.jobs {
            job(jobs, self.ops);
        }
        self.ops
    }

    pub(crate) fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.snap.as_ref()?.metadata.profile(id)
    }

    pub(crate) fn accounts_of(&self, app: &str) -> Vec<Profile> {
        let all = self.snap.iter().flat_map(|s| &s.metadata.profiles);
        all.filter(|p| p.app == app).cloned().collect()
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
        self.answers.get(&profile.id).map_or(profile.sign_in, |(_, answer)| *answer)
    }

    /// Copies that can start together: closed for certain, seen in their own folder before, and with
    /// an account that the person confirmed.
    pub(crate) fn ready(&self, accounts: &[Profile]) -> Vec<Uuid> {
        let ready = |p: &&Profile| {
            let answered = Profile { sign_in: self.sign_in_of(p), ..(*p).clone() };
            answered.may_open_with_others() && self.shown(p.id) == Shown::Closed
        };
        accounts.iter().filter(ready).map(|p| p.id).collect()
    }

    /// A new copy of this app is on its way.
    pub(crate) fn is_starting(&self, app: &str) -> bool {
        let first = |id: &Uuid| self.profile(*id).is_some_and(|p| p.app == app && p.last_opened.is_none());
        self.creating.contains_key(app) || self.opening.keys().any(first)
    }

    pub(crate) fn is_waiting(&self, profile: &Profile) -> bool {
        self.waiting.get(&profile.app).is_some_and(|w| w.contains(&profile.id))
    }

    /// The app's own icon, once it was read.
    pub(crate) fn icon(&mut self, path: &Path) -> Option<TextureId> {
        match self.icons.get(path) {
            Some(icon) => icon.as_ref().map(TextureHandle::id),
            None => {
                self.icons.insert(path.to_owned(), None);
                self.icons_wanted.push(path.to_owned());
                None
            }
        }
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
                self.snap = Some(*snap);
                (self.recovery, self.recovering) = (None, false);
                self.refresh_tray();
            }
            Event::Loaded(Err(Error::Recover(recovery))) => {
                (self.recovery, self.recovering) = (Some(recovery), false);
            }
            Event::Loaded(Err(e)) => self.failure = Some(e.to_string()),
            Event::States(Ok(states)) => {
                (self.states, self.blind) = (states, None);
                self.refresh_tray();
            }
            // Shown as unknown, never as "not open": a second copy could be started otherwise.
            Event::States(Err(e)) => {
                self.blind = Some(e.to_string());
                self.refresh_tray();
            }
            Event::Originals(open) => self.originals = open,
            Event::Icon(path, picture) => {
                let texture = picture.map(|p| {
                    let image = egui::ColorImage::from_rgba_unmultiplied([p.width, p.height], &p.rgba);
                    ctx.load_texture(path.to_string_lossy(), image, egui::TextureOptions::LINEAR)
                });
                self.icons.insert(path, texture);
            }
            Event::Created(app, results) => {
                if self.creating.get(app) != Some(&op) {
                    return;
                }
                self.creating.remove(app);
                self.created(app, results);
            }
            Event::Renamed(result) => self.renamed(op, result),
            Event::Opened(id, result) => {
                // Zero: opened from the menu bar.
                if op != 0 && self.opening.get(&id) != Some(&op) {
                    return;
                }
                self.opening.remove(&id);
                self.opened(id, result);
            }
            Event::Held(ids, free) => {
                self.opening.retain(|id, by| *by != op || !ids.contains(id));
                self.held = Some((ids, free));
            }
            Event::NormalOpened(app, result) => {
                if self.opening_normal.get(app) != Some(&op) {
                    return;
                }
                self.opening_normal.remove(app);
                match result {
                    Ok(Opened::NotShown) => self.say(Tone::Info, NOT_SHOWN),
                    Ok(_) => {}
                    Err(e) => self.say(Tone::Bad, e.to_string()),
                }
            }
            Event::Closed(id, result) => {
                if self.closing.get(&id) != Some(&op) {
                    return;
                }
                self.closing.remove(&id);
                match result {
                    Ok(Closed::Gone) => drop(self.problems.remove(&id)),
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
                if self.answers.get(&id).is_some_and(|(by, _)| *by == op) {
                    self.answers.remove(&id);
                }
                if let Err(e) = result {
                    self.say(Tone::Bad, e.to_string());
                }
            }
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
        // The click asked for a window, so the first opens now. The others take turns.
        if let Some(first) = made.pop_front() {
            self.actions.push_back(Action::Open(vec![first]));
        }
        if !made.is_empty() {
            self.waiting.entry(app.to_owned()).or_default().extend(made);
        }
    }

    /// Signing in works best one after another, so the next new copy opens when none of that app is
    /// waiting for a login.
    fn next_new(&mut self, app: &str) {
        let busy = self.accounts_of(app).iter().any(|p| {
            let open = matches!(self.shown(p.id), Shown::Open | Shown::Opening);
            open && self.sign_in_of(p) != SignIn::Confirmed
        });
        if busy {
            return;
        }
        if let Some(next) = self.waiting.get_mut(app).and_then(VecDeque::pop_front) {
            self.actions.push_back(Action::Open(vec![next]));
        }
        self.waiting.retain(|_, w| !w.is_empty());
    }

    fn opened(&mut self, id: Uuid, result: Result<Opened>) {
        let problem = match result {
            Ok(Opened::Started(_) | Opened::AlreadyOpen) => None,
            Ok(Opened::NotShown) => return self.say(Tone::Info, NOT_SHOWN),
            Ok(Opened::Unconfirmed(_)) => Some(Problem::Unconfirmed),
            Err(e @ Error::FolderMissing(_)) => Some(Problem::Missing(e.to_string())),
            Err(e) => Some(Problem::Failed(e.to_string())),
        };
        let Some(problem) = problem else { return drop(self.problems.remove(&id)) };
        self.problems.insert(id, problem);
        // Whatever went wrong would go wrong with the next new one too.
        if let Some(app) = self.profile(id).map(|p| p.app.clone()) {
            self.waiting.remove(&app);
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
        self.waiting.values_mut().for_each(|w| w.retain(|i| *i != id));
    }

    fn say(&mut self, tone: Tone, words: impl Into<String>) {
        self.toast = Some(Toast { tone, words: words.into(), since: Instant::now(), undo: None });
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
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Go(page) => self.page = page,
            Action::New(app) => {
                // A double click makes one copy. The next one can follow as soon as this one is up.
                if !self.is_starting(app) {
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
            Action::Open(ids) => self.open(ids, false),
            Action::OpenHeld => {
                if let Some((ids, _)) = self.held.take() {
                    self.open(ids, true);
                }
            }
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
            Action::AskEnd(id) => self.end = Some(id),
            Action::End => {
                if let Some(id) = self.end.take().filter(|id| !self.closing.contains_key(id)) {
                    let op = self.job("end", |j, op| j.end(op, id));
                    self.closing.insert(id, op);
                }
            }
            Action::SignedIn(id, answer) => {
                let op = self.job("sign-in", |j, op| j.sign_in(op, id, answer));
                self.answers.insert(id, (op, answer));
                self.problems.remove(&id);
                let Some(app) = self.profile(id).map(|p| p.app.clone()) else { return };
                if answer == SignIn::Confirmed {
                    self.halted.remove(&app);
                    self.next_new(&app);
                } else if self.waiting.remove(&app).is_some() {
                    self.halted.insert(app);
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
            Action::Shortcut(id) => match std::env::current_exe() {
                Ok(program) => drop(self.job("shortcut", |j, op| {
                    j.change(op, move |e| {
                        e.create_shortcut(id, &program).map(|path| format!("Shortcut created: {}", path.display()))
                    });
                })),
                Err(e) => self.say(Tone::Bad, e.to_string()),
            },
            Action::Details(id) => {
                self.details = Some(DetailsDialog { id, bytes: None });
                self.job("size", |j, op| j.size(op, id));
            }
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
            Action::NoticesSeen => {
                if let Some(snap) = &mut self.snap {
                    snap.metadata.recovered = None;
                    snap.metadata.set_aside.iter_mut().for_each(|a| a.seen = true);
                }
                self.job("seen", |j, op| j.change(op, |e| e.notices_seen().map(|()| String::new())));
            }
            Action::Recover { use_backup } => {
                if !std::mem::replace(&mut self.recovering, true) {
                    self.job("recover", |j, op| j.change(op, move |e| e.recover(use_backup).map(|()| String::new())));
                }
            }
            Action::Settings(settings) => {
                // Shown at once; the saved list follows.
                if let Some(snap) = &mut self.snap {
                    snap.metadata.settings = settings.clone();
                }
                self.settings_op = Some(self.job("settings", |j, op| j.settings(op, settings)));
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

    /// Each account is asked for once, however often the button is pressed.
    fn open(&mut self, ids: Vec<Uuid>, whatever_memory: bool) {
        let ids: Vec<Uuid> = ids.into_iter().filter(|id| !self.opening.contains_key(id)).collect();
        if ids.is_empty() {
            return;
        }
        for id in &ids {
            self.problems.remove(id);
            self.waiting.values_mut().for_each(|w| w.retain(|i| i != id));
        }
        let list = ids.clone();
        let op = self.job("open", |j, op| j.open(op, list, whatever_memory));
        self.opening.extend(ids.into_iter().map(|id| (id, op)));
    }

    // ---- Drawing ------------------------------------------------------------------------------

    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        self.fit_on_screen(&ctx);
        self.follow_settings(&ctx);
        self.notice_updates(&ctx);
        self.shortcuts(&ctx);

        let p = palette(ui);
        self.toolbar(ui);
        egui::CentralPanel::default().frame(Frame::new().fill(p.panel)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                // One comfortable column, in the middle of a wide window.
                let mut rect = ui.available_rect_before_wrap();
                let side = ((rect.width() - theme::COLUMN) / 2.0).max(theme::INSET);
                rect = rect.shrink2(egui::vec2(side, 4.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| self.page_content(ui));
                ui.add_space(theme::INSET);
            });
        });
        self.dialogs(&ctx);
        self.show_toast(&ctx);
        self.carry_out();
    }

    fn page_content(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        if let Some(recovery) = self.recovery.clone() {
            return self.recovery_page(ui, &recovery);
        }
        if let Some(why) = self.failure.clone() {
            crate::parts::note_with(ui, Tone::Bad, &why, |ui| {
                if crate::parts::secondary(ui, true, "Look again").clicked() {
                    self.actions.push_back(Action::LookAgain);
                }
            });
            ui.add_space(theme::space::M);
        }
        if self.snap.is_none() {
            if self.failure.is_none() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    crate::parts::muted(ui, "Looking for your apps");
                });
            }
            return;
        }
        match self.page {
            Page::Accounts => self.accounts_page(ui),
            Page::Settings => self.settings_page(ui),
        }
    }

    fn shortcuts(&mut self, ctx: &Context) {
        let asking = self.rename.is_some() || self.remove.is_some() || self.erase.is_some();
        if asking || self.end.is_some() || self.details.is_some() || ctx.any_popup_open() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Comma)) {
            self.page = Page::Settings;
        } else if self.page == Page::Accounts && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            ctx.memory_mut(|m| m.request_focus(search_id()));
        } else if self.page == Page::Settings && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.page = Page::Accounts;
        }
    }

    fn show_toast(&mut self, ctx: &Context) {
        let Some(Toast { tone, words, since, undo }) = &self.toast else { return };
        let left = Duration::from_secs(if undo.is_some() { 10 } else { 6 }).saturating_sub(since.elapsed());
        if left.is_zero() {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(left);
        let p = theme::palette_of(ctx);
        let (glyph, tint) = tone.look(p);
        egui::Area::new(Id::unique("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -20.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.0, p.control))
                    .corner_radius(theme::PANEL_RADIUS)
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(520.0_f32.min(ctx.content_rect().width() - 64.0));
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(glyph).size(18.0).color(tint));
                            ui.add(egui::Label::new(words).wrap());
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
        if focused && !self.was_focused && self.looked_at.is_none_or(|t| t.elapsed().as_secs() > 60) {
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
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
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
