//! Everything slow happens on worker threads, so the window never freezes. Results come back as
//! events that the window handles in order.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use eframe::egui::Context;
use runapart_core::Result;
use runapart_core::engine::{Draft, Engine, Installed, Opened};
use runapart_core::icon_file::Picture;
use runapart_core::model::{Metadata, Profile, Settings};
use runapart_core::platform;
use runapart_core::process::RunState;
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
    /// Apps that are open in the normal way.
    Originals(HashSet<&'static str>),
    Icon(PathBuf, Option<Picture>),
    Created(&'static str, Result<Vec<Profile>>),
    Renamed(Result<()>),
    Opened(Uuid, Result<Opened>),
    /// The normal app was asked to open.
    NormalOpened(&'static str, Result<()>),
    Closed(Uuid, Result<()>),
    Size(Uuid, u64),
    Removed(Uuid, Result<()>),
    Report(Result<Vec<(String, String)>>),
    /// A finished action with a short message, or what went wrong.
    Done(Result<String>),
}

pub struct Jobs {
    pub engine: Engine,
    ctx: Context,
    send: Sender<Event>,
    pub receive: Receiver<Event>,
}

impl Jobs {
    pub fn new(engine: Engine, ctx: Context) -> Self {
        let (send, receive) = channel();
        Self { engine, ctx, send, receive }
    }

    fn run(&self, job: impl FnOnce(&Engine, &dyn Fn(Event)) + Send + 'static) {
        let (engine, send, ctx) = (self.engine.clone(), self.send.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            job(&engine, &|event| {
                let _ = send.send(event);
                ctx.request_repaint();
            });
        });
    }

    pub fn load(&self) {
        self.run(|engine, emit| emit(loaded(engine)));
    }

    /// Watches what is open. Slower while the window is in the background.
    pub fn watch(&self) {
        let ctx = self.ctx.clone();
        self.run(move |engine, emit| {
            let (mut apps, mut round) = (Vec::new(), 0_u32);
            loop {
                // Looking for installed apps checks their signatures, so it happens rarely.
                if round.is_multiple_of(20) {
                    apps = engine.installed();
                }
                emit(Event::States(engine.states()));
                emit(Event::Originals(engine.originals_running(&apps).unwrap_or_default()));
                round = round.wrapping_add(1);
                let focused = ctx.input(|i| i.focused);
                std::thread::sleep(Duration::from_secs(if focused { 3 } else { 12 }));
            }
        });
    }

    /// Icons are read one after another in the background; a letter shows until then.
    pub fn icons(&self, paths: Vec<PathBuf>) {
        self.run(move |_, emit| {
            for path in paths {
                let picture = platform::app_icon(&path);
                emit(Event::Icon(path, picture));
            }
        });
    }

    pub fn create(&self, app: &'static str, count: usize) {
        self.run(move |engine, emit| {
            let created = (0..count).map(|_| engine.create_next(app)).collect();
            emit(loaded(engine));
            emit(Event::Created(app, created));
        });
    }

    pub fn rename(&self, id: Uuid, draft: Draft) {
        self.run(move |engine, emit| {
            let result = engine.edit(id, &draft);
            emit(loaded(engine));
            emit(Event::Renamed(result));
        });
    }

    /// One after another, so the computer is not hit by all of them at once.
    pub fn open(&self, ids: Vec<Uuid>) {
        self.run(move |engine, emit| {
            for id in ids {
                let result = engine.open(id);
                emit(Event::States(engine.states()));
                emit(Event::Opened(id, result));
            }
            emit(loaded(engine));
        });
    }

    pub fn open_normal(&self, app: &'static str) {
        self.run(move |engine, emit| emit(Event::NormalOpened(app, engine.open_normal(app))));
    }

    pub fn close(&self, id: Uuid) {
        self.run(move |engine, emit| {
            let result = engine.close(id);
            emit(Event::States(engine.states()));
            emit(Event::Closed(id, result));
        });
    }

    pub fn size(&self, id: Uuid) {
        self.run(move |engine, emit| {
            if let Ok(bytes) = engine.size_of(id) {
                emit(Event::Size(id, bytes));
            }
        });
    }

    pub fn remove(&self, id: Uuid, permanently: bool) {
        self.run(move |engine, emit| {
            let result = engine.remove(id, permanently);
            emit(loaded(engine));
            emit(Event::Removed(id, result));
        });
    }

    pub fn shortcut(&self, id: Uuid, program: PathBuf) {
        self.change(move |engine| {
            let path = engine.create_shortcut(id, &program)?;
            Ok(format!("Shortcut created: {}", path.display()))
        });
    }

    pub fn settings(&self, settings: Settings) {
        self.change(move |engine| engine.update_settings(settings).map(|()| String::new()));
    }

    pub fn open_at_login(&self, program: PathBuf, on: bool) {
        self.change(move |_| platform::set_open_at_login(&program, on).map(|()| String::new()));
    }

    pub fn report(&self) {
        self.run(|engine, emit| emit(Event::Report(engine.report())));
    }

    fn change(&self, job: impl FnOnce(&Engine) -> Result<String> + Send + 'static) {
        self.run(move |engine, emit| {
            let result = job(engine);
            emit(loaded(engine));
            emit(Event::Done(result));
        });
    }
}

fn loaded(engine: &Engine) -> Event {
    Event::Loaded(engine.metadata().map(|metadata| {
        let (installed, opens_at_login) = (engine.installed(), platform::opens_at_login());
        Box::new(Snapshot { metadata, installed, opens_at_login })
    }))
}
