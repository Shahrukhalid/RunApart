//! Everything slow happens on worker threads, so the window never freezes. Results come back as
//! messages. Each names the request it answers, and how fresh it is, so a late answer never undoes
//! what happened since.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use eframe::egui::Context;
use runapart_core::adapter::{self, Adapter};
use runapart_core::added::Added;
use runapart_core::engine::{Closed, Draft, Engine, Installed, Look, Opened, Seen, Way, memory_is_short};
use runapart_core::handover::{Link, Receivers};
use runapart_core::icon_file::{self, Picture};
use runapart_core::model::{Metadata, Profile, Settings, SignIn};
use runapart_core::platform;
use runapart_core::process::RunState;
use runapart_core::{Error, Result};
use uuid::Uuid;

/// Everything the window draws from. Replaced as a whole.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub metadata: Metadata,
    pub installed: Vec<Installed>,
    /// `None` where the system has no such setting.
    pub opens_at_login: Option<bool>,
}

pub enum Event {
    Loaded(Result<Box<Snapshot>>),
    States(Result<HashMap<Uuid, RunState>>),
    /// The apps as the person always uses them.
    Originals(HashMap<&'static str, RunState>),
    Icon(PathBuf, Option<Picture>),
    /// The icon of an app from its maker's page.
    Logo(&'static str, Option<Picture>),
    /// Apps on this computer that could be added.
    Others(Vec<Added>),
    AppAdded(Result<&'static Adapter>),
    /// One answer per copy that was asked for.
    Created(&'static str, Vec<Result<Profile>>),
    Renamed(Result<()>),
    /// Asked for outside the window, from the menu bar.
    Opening(Uuid),
    /// A line in the menus of the system.
    Menu(String),
    Asked(Box<crate::app::Action>),
    Opened(Uuid, Result<Opened>),
    /// Not opened, because there is too little memory left: which ones, and how much there is.
    Held(Vec<Uuid>, u64),
    NormalOpened(&'static str, Result<Opened>),
    /// A link from the browser, and who could be meant by it.
    LinkCame(Link, Result<Receivers>),
    PassedOn(Result<()>),
    Closed(Uuid, Result<Closed>),
    Ended(Uuid, Result<()>),
    SignInSaved(Uuid, Result<()>),
    Size(Uuid, u64),
    Removed(Uuid, Result<()>),
    PutAway(Uuid, Result<()>),
    SettingsSaved(Result<()>),
    Report(Result<Vec<(String, String)>>),
    /// A finished action with a short message, or what went wrong.
    Done(Result<String>),
}

pub struct Message {
    /// The request this answers. Zero for what comes by itself. No two requests share a number,
    /// wherever they were made.
    pub op: u64,
    /// When the facts in it were looked up. Only the order counts.
    pub at: u64,
    pub event: Event,
}

/// Numbers for requests, and which copy is being opened by which of them. The window and the menu
/// bar share one, so a copy is only ever being opened once and each answer has one owner.
#[derive(Clone, Default)]
pub struct Requests(Arc<Counters>);

#[derive(Default)]
struct Counters {
    last: AtomicU64,
    opening: Mutex<HashMap<Uuid, u64>>,
}

impl Requests {
    pub fn number(&self) -> u64 {
        self.0.last.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Takes the copy for this request. False if another one has it.
    pub fn take(&self, id: Uuid, op: u64) -> bool {
        let mut opening = self.0.opening.lock().unwrap_or_else(PoisonError::into_inner);
        *opening.entry(id).or_insert(op) == op
    }

    pub fn release(&self, id: Uuid, op: u64) {
        let mut opening = self.0.opening.lock().unwrap_or_else(PoisonError::into_inner);
        if opening.get(&id) == Some(&op) {
            opening.remove(&id);
        }
    }
}

/// When the window was told last about what is open, and what.
type Told = (u64, Option<std::result::Result<Look, String>>);

/// The way back to the window, for one request.
#[derive(Clone)]
pub struct Reply {
    op: u64,
    pub requests: Requests,
    ctx: Context,
    send: Sender<Message>,
    clock: Arc<AtomicU64>,
    /// What the window was told last about what is open.
    told: Arc<Mutex<Told>>,
}

impl Reply {
    fn send(&self, at: u64, event: Event) {
        let _ = self.send.send(Message { op: self.op, at, event });
        self.ctx.request_repaint();
    }

    pub fn tell(&self, event: Event) {
        self.send(self.tick(), event);
    }

    fn tick(&self) -> u64 {
        self.clock.fetch_add(1, Ordering::Relaxed)
    }

    pub fn context(&self) -> &Context {
        &self.ctx
    }

    /// The same way back, for another request.
    pub fn for_request(&self, op: u64) -> Self {
        Self { op, ..self.clone() }
    }

    /// The list and the apps, read again.
    pub fn loaded(&self, engine: &Engine) {
        let at = self.tick();
        let snapshot = engine.metadata().map(|metadata| {
            let (installed, opens_at_login) = (engine.installed(), platform::opens_at_login());
            Box::new(Snapshot { metadata, installed, opens_at_login })
        });
        self.send(at, Event::Loaded(snapshot));
    }

    /// The programs that were open at the last look.
    fn open_ones(&self) -> Vec<u32> {
        let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(Ok(look)) = &told.1 else { return Vec::new() };
        let pid = |state: &RunState| if let RunState::Running(pid) = state { Some(*pid) } else { None };
        look.copies.values().chain(look.originals.values()).filter_map(pid).collect()
    }

    /// One look at the running programs, for everything that wants to know. The window only hears
    /// of it, and only draws again, when something is different.
    pub fn look(&self, engine: &Engine) {
        let at = self.tick();
        let look = engine.look();
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if at < told.0 {
            return;
        }
        let news = look.as_ref().map(Clone::clone).map_err(ToString::to_string);
        let same = told.1.as_ref() == Some(&news);
        *told = (at, Some(news));
        if same {
            return;
        }
        match look {
            Ok(look) => {
                self.send(at, Event::States(Ok(look.copies)));
                self.send(at, Event::Originals(look.originals));
            }
            Err(e) => self.send(at, Event::States(Err(e))),
        }
    }
}

pub struct Jobs {
    pub engine: Engine,
    reply: Reply,
    pub receive: Receiver<Message>,
}

impl Jobs {
    pub fn new(engine: Engine, ctx: Context) -> Self {
        let (send, receive) = channel();
        let requests = Requests::default();
        let reply = Reply { op: 0, requests, ctx, send, clock: Arc::new(AtomicU64::new(1)), told: Arc::default() };
        Self { engine, reply, receive }
    }

    /// For what starts outside the window, such as a click in the menu bar.
    pub fn reply(&self) -> Reply {
        self.reply.clone()
    }

    fn run(&self, op: u64, job: impl FnOnce(&Engine, &Reply) + Send + 'static) {
        let (engine, reply) = (self.engine.clone(), self.reply.for_request(op));
        std::thread::spawn(move || job(&engine, &reply));
    }

    pub fn load(&self, op: u64) {
        self.run(op, |engine, reply| reply.loaded(engine));
    }

    pub fn look_now(&self, op: u64) {
        self.run(op, |engine, reply| reply.look(engine));
    }

    pub fn others(&self, op: u64) {
        self.run(op, |engine, reply| reply.tell(Event::Others(engine.others())));
    }

    pub fn add_app(&self, op: u64, app: Added) {
        self.run(op, move |engine, reply| {
            let result = engine.add_app(app);
            reply.loaded(engine);
            reply.tell(Event::AppAdded(result));
        });
    }

    /// Watches what is open. Slower while the window is in the background, but the end of a copy is
    /// noticed within a second.
    pub fn watch(&self) {
        self.run(0, |engine, reply| {
            loop {
                reply.look(engine);
                // An app that was started meanwhile has taken its links back.
                let _ = engine.tend_links();
                let focused = reply.ctx.input(|i| i.focused);
                engine.wait_for_an_end(&reply.open_ones(), Duration::from_secs(if focused { 3 } else { 12 }));
            }
        });
    }

    pub fn finish_interrupted_removals(&self) {
        self.run(0, |engine, reply| {
            let result = engine.finish_interrupted_removals();
            if let Ok(program) = std::env::current_exe() {
                engine.renew_shortcuts(&program);
            }
            reply.loaded(engine);
            if let Err(e) = result {
                reply.tell(Event::Done(Err(e)));
            }
        });
    }

    /// Icons are read one after another in the background; a letter shows until then.
    pub fn icons(&self, op: u64, paths: Vec<PathBuf>) {
        self.run(op, move |_, reply| {
            for path in paths {
                let picture = platform::app_icon(&path);
                reply.tell(Event::Icon(path, picture));
            }
        });
    }

    /// Icons of services, and of apps that are not here. What was found is kept, so each is asked for
    /// once in two months.
    pub fn logos(&self, op: u64, apps: Vec<&'static Adapter>, online: bool) {
        self.run(op, move |engine, reply| {
            for app in apps {
                reply.tell(Event::Logo(app.id, logo(engine, app, online)));
            }
            if let Ok(program) = std::env::current_exe() {
                engine.renew_shortcuts(&program);
            }
        });
    }

    /// A shortcut wears the icon of its app, so for a service that is looked for first.
    pub fn shortcut(&self, op: u64, id: Uuid, program: PathBuf, online: bool) {
        self.run(op, move |engine, reply| {
            let app = engine.metadata().ok().and_then(|m| adapter::get(&m.profile(id)?.app));
            if let Some(app) = app.filter(|a| a.web.is_some()) {
                logo(engine, app, online);
            }
            let result = engine.create_shortcut(id, &program);
            reply.loaded(engine);
            let place = if cfg!(target_os = "macos") {
                "The shortcut is on your desktop and in Applications, RunApart."
            } else {
                "The shortcut is on your desktop."
            };
            reply.tell(Event::Done(result.map(|_| place.to_owned())));
        });
    }

    pub fn create(&self, op: u64, app: &'static str, count: usize) {
        self.run(op, move |engine, reply| {
            let mut made = Vec::new();
            for _ in 0..count {
                made.push(engine.create_next(app));
                // What stops one, such as a full disk, stops the next too.
                if made.last().is_some_and(Result::is_err) {
                    break;
                }
            }
            reply.loaded(engine);
            reply.look(engine);
            reply.tell(Event::Created(app, made));
        });
    }

    /// A shortcut gets the new name too. The copy is renamed even if that does not work.
    pub fn rename(&self, op: u64, id: Uuid, draft: Draft, program: Option<PathBuf>) {
        self.run(op, move |engine, reply| {
            let result = engine.edit(id, &draft);
            let renamed = result.is_ok();
            reply.loaded(engine);
            reply.tell(Event::Renamed(result));
            if let Some(program) = program.filter(|_| renamed) {
                let result = engine.rename_shortcut(id, &program);
                reply.loaded(engine);
                if result.is_err() {
                    reply.tell(Event::Done(result.map(|()| String::new())));
                }
            }
        });
    }

    /// One after another, so each is seen in its own folder before the next one starts and the
    /// computer is not hit by all of them at once. When a copy of an app did not keep to its
    /// folder, no other copies of that app follow.
    ///
    /// The way goes down to the engine for each one, however many are left: after a pause for lack
    /// of memory only the memory is no longer asked about, everything else still is.
    pub fn open(&self, op: u64, ids: Vec<Uuid>, way: Way, whatever_memory: bool) {
        self.run(op, move |engine, reply| {
            let several = way == Way::Together;
            let mut stopped = HashSet::new();
            for (n, id) in ids.iter().copied().enumerate() {
                if several
                    && !whatever_memory
                    && let Some((free, all)) = platform::memory()
                    && memory_is_short(free, all)
                {
                    ids[n..].iter().for_each(|id| reply.requests.release(*id, op));
                    reply.tell(Event::Held(ids[n..].to_vec(), free));
                    break;
                }
                let app = engine.metadata().ok().and_then(|m| m.profile(id).map(|p| p.app.clone())).unwrap_or_default();
                let result = if stopped.contains(&app) {
                    Err(Error::blocked(
                        "Not opened, because another copy of this app did not keep to its own folder. Open this one by itself if you want to try.",
                    ))
                } else {
                    engine.open_as(id, way)
                };
                if matches!(result, Err(Error::NotSeparate(_)) | Ok(Opened::Unconfirmed(_))) {
                    stopped.insert(app);
                }
                reply.loaded(engine);
                reply.look(engine);
                reply.requests.release(id, op);
                reply.tell(Event::Opened(id, result));
            }
        });
    }

    pub fn open_normal(&self, op: u64, app: &'static str) {
        self.run(op, move |engine, reply| {
            let result = engine.open_normal(app);
            reply.look(engine);
            reply.tell(Event::NormalOpened(app, result));
        });
    }

    pub fn receivers(&self, op: u64, link: Link) {
        self.run(op, move |engine, reply| {
            let who = engine.receivers(&link);
            reply.tell(Event::LinkCame(link, who));
        });
    }

    pub fn pass_on(&self, op: u64, link: Link, to: Option<Uuid>) {
        self.run(op, move |engine, reply| reply.tell(Event::PassedOn(engine.pass_on(&link, to))));
    }

    pub fn close(&self, op: u64, id: Uuid) {
        self.run(op, move |engine, reply| {
            let result = engine.quit(id);
            reply.look(engine);
            reply.tell(Event::Closed(id, result));
        });
    }

    pub fn end(&self, op: u64, id: Uuid) {
        self.run(op, move |engine, reply| {
            let result = engine.end(id);
            reply.look(engine);
            reply.tell(Event::Ended(id, result));
        });
    }

    pub fn sign_in(&self, op: u64, id: Uuid, answer: SignIn, seen: Seen) {
        self.run(op, move |engine, reply| {
            let result = engine.set_sign_in(id, answer, &seen);
            reply.loaded(engine);
            reply.tell(Event::SignInSaved(id, result));
        });
    }

    pub fn size(&self, op: u64, id: Uuid) {
        self.run(op, move |engine, reply| {
            if let Ok(bytes) = engine.size_of(id) {
                reply.tell(Event::Size(id, bytes));
            }
        });
    }

    pub fn remove(&self, op: u64, id: Uuid, permanently: bool) {
        self.run(op, move |engine, reply| {
            let result = engine.remove(id, permanently);
            reply.loaded(engine);
            reply.look(engine);
            reply.tell(Event::Removed(id, result));
        });
    }

    pub fn put_away(&self, op: u64, id: Uuid) {
        self.run(op, move |engine, reply| {
            let result = engine.put_away(id);
            reply.loaded(engine);
            reply.tell(Event::PutAway(id, result));
        });
    }

    pub fn settings(&self, op: u64, before: Settings, after: Settings) {
        self.run(op, move |engine, reply| {
            let result = engine.change_settings(&before, &after);
            // First, so the list that follows is no longer overruled by what was asked for.
            reply.tell(Event::SettingsSaved(result));
            reply.loaded(engine);
            let _ = engine.tend_links();
        });
    }

    pub fn report(&self, op: u64) {
        self.run(op, |engine, reply| reply.tell(Event::Report(engine.report())));
    }

    /// Any other change: do it, read the list again and say what came of it.
    pub fn change(&self, op: u64, job: impl FnOnce(&Engine) -> Result<String> + Send + 'static) {
        self.run(op, move |engine, reply| {
            let result = job(engine);
            reply.loaded(engine);
            reply.look(engine);
            reply.tell(Event::Done(result));
        });
    }
}

/// The icon of an app from its maker, as it was kept or as it is there now.
fn logo(engine: &Engine, app: &Adapter, online: bool) -> Option<Picture> {
    let file = engine.logo_file(app.id);
    let kept = || icon_file::read(&std::fs::read(&file).ok()?);
    let age = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    let fresh = age.is_some_and(|age| age < Duration::from_secs(60 * 86_400));
    if !online || fresh {
        return kept();
    }
    let new = runapart_update::fetch::icon(&app.logo()).and_then(|bytes| icon_file::read(&bytes));
    let Some(new) = new.map(crate::icon::as_icon) else { return kept() };
    if let Some(png) = new.png() {
        let _ = std::fs::write(&file, png);
    }
    Some(new)
}
