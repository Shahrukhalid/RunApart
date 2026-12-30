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
use runapart_core::engine::{Closed, Draft, Engine, Installed, Look, Opened, memory_is_short};
use runapart_core::icon_file::Picture;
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
    /// One answer per copy that was asked for.
    Created(&'static str, Vec<Result<Profile>>),
    Renamed(Result<()>),
    Opened(Uuid, Result<Opened>),
    /// Not opened, because there is too little memory left: which ones, and how much there is.
    Held(Vec<Uuid>, u64),
    NormalOpened(&'static str, Result<Opened>),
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
    /// The request this answers. Zero for what comes by itself.
    pub op: u64,
    /// When the facts in it were looked up. Only the order counts.
    pub at: u64,
    pub event: Event,
}

/// When the window was told last about what is open, and what.
type Told = (u64, Option<std::result::Result<Look, String>>);

/// The way back to the window, for one request.
#[derive(Clone)]
pub struct Reply {
    op: u64,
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

    fn loaded(&self, engine: &Engine) {
        let at = self.tick();
        let snapshot = engine.metadata().map(|metadata| {
            let (installed, opens_at_login) = (engine.installed(), platform::opens_at_login());
            Box::new(Snapshot { metadata, installed, opens_at_login })
        });
        self.send(at, Event::Loaded(snapshot));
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
        let reply = Reply { op: 0, ctx, send, clock: Arc::new(AtomicU64::new(1)), told: Arc::default() };
        Self { engine, reply, receive }
    }

    /// For what starts outside the window, such as a click in the menu bar.
    pub fn reply(&self) -> Reply {
        self.reply.clone()
    }

    fn run(&self, op: u64, job: impl FnOnce(&Engine, &Reply) + Send + 'static) {
        let (engine, reply) = (self.engine.clone(), Reply { op, ..self.reply.clone() });
        std::thread::spawn(move || job(&engine, &reply));
    }

    pub fn load(&self, op: u64) {
        self.run(op, |engine, reply| reply.loaded(engine));
    }

    /// Watches what is open. Slower while the window is in the background.
    pub fn watch(&self) {
        self.run(0, |engine, reply| {
            loop {
                reply.look(engine);
                let focused = reply.ctx.input(|i| i.focused);
                std::thread::sleep(Duration::from_secs(if focused { 3 } else { 12 }));
            }
        });
    }

    pub fn finish_interrupted_removals(&self) {
        self.run(0, |engine, _| drop(engine.finish_interrupted_removals()));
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
    pub fn open(&self, op: u64, ids: Vec<Uuid>, whatever_memory: bool) {
        self.run(op, move |engine, reply| {
            let several = ids.len() > 1;
            let mut stopped = HashSet::new();
            for (n, id) in ids.iter().copied().enumerate() {
                if several
                    && !whatever_memory
                    && let Some((free, all)) = platform::memory()
                    && memory_is_short(free, all)
                {
                    reply.tell(Event::Held(ids[n..].to_vec(), free));
                    break;
                }
                let app = engine.metadata().ok().and_then(|m| m.profile(id).map(|p| p.app.clone())).unwrap_or_default();
                let result = if stopped.contains(&app) {
                    Err(Error::blocked(
                        "Not opened, because another copy of this app did not keep to its own folder. Open this one by itself if you want to try.",
                    ))
                } else {
                    engine.open(id)
                };
                if matches!(result, Err(Error::NotSeparate(_)) | Ok(Opened::Unconfirmed(_))) {
                    stopped.insert(app);
                }
                reply.loaded(engine);
                reply.look(engine);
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

    pub fn close(&self, op: u64, id: Uuid) {
        self.run(op, move |engine, reply| {
            let result = engine.close(id);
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

    pub fn sign_in(&self, op: u64, id: Uuid, answer: SignIn) {
        self.run(op, move |engine, reply| {
            let result = engine.set_sign_in(id, answer);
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

    pub fn settings(&self, op: u64, settings: Settings) {
        self.run(op, move |engine, reply| {
            let result = engine.update_settings(settings);
            // First, so the list that follows is no longer overruled by what was asked for.
            reply.tell(Event::SettingsSaved(result));
            reply.loaded(engine);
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
