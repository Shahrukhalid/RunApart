//! Everything slow happens on worker threads, so the window never freezes. Results come back as
//! events that the window handles in order.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use eframe::egui::Context;
use runapart_core::adapter::ADAPTERS;
use runapart_core::engine::{BrowserOption, Draft, Engine, Inspection, Opened, Preview, Readiness, Source};
use runapart_core::icon_file::Picture;
use runapart_core::model::{Evidence, Metadata, Profile, SignIn, WorkspaceItem};
use runapart_core::platform::InstalledApp;
use runapart_core::process::RunState;
use runapart_core::{Error, Result};
use uuid::Uuid;

/// Everything the window draws from. Replaced as a whole.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub metadata: Metadata,
    pub browsers: Vec<BrowserOption>,
    pub readiness: HashMap<String, Readiness>,
    /// Where the installed app of a product is, for its icon.
    pub app_paths: HashMap<String, PathBuf>,
    /// `None` where the system has no such setting.
    pub opens_at_login: Option<bool>,
}

pub enum Event {
    Loaded(Result<Box<Snapshot>>),
    States {
        states: Result<HashMap<Uuid, RunState>>,
        originals: HashSet<String>,
    },
    Installed(Vec<InstalledApp>),
    /// The number tells a late answer from the one that was asked for last.
    Inspected(u64, Result<Box<Inspection>>),
    Icon(PathBuf, Option<Picture>),
    Archived(Uuid, Result<()>),
    Created(Result<Vec<Profile>>),
    Opened {
        id: Uuid,
        result: Result<Opened>,
    },
    CheckStep(String),
    Checked(Result<Evidence>),
    Size {
        id: Uuid,
        bytes: u64,
    },
    Removed(Result<()>, Uuid),
    Preview(Uuid, Result<Preview>),
    WorkspaceItem {
        id: Uuid,
        result: Result<Opened>,
    },
    WorkspaceDone,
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
        self.run(|engine, emit| emit(Event::Loaded(snapshot(engine).map(Box::new))));
    }

    /// Watches which profiles are open. Slower while the window is in the background.
    pub fn watch(&self) {
        let ctx = self.ctx.clone();
        self.run(move |engine, emit| {
            loop {
                emit(states(engine));
                let focused = ctx.input(|i| i.focused);
                std::thread::sleep(Duration::from_secs(if focused { 3 } else { 12 }));
            }
        });
    }

    pub fn states(&self) {
        self.run(|engine, emit| emit(states(engine)));
    }

    pub fn list_installed(&self) {
        self.run(|_, emit| emit(Event::Installed(runapart_core::platform::installed_apps())));
    }

    pub fn inspect(&self, asked: u64, path: PathBuf) {
        self.run(move |engine, emit| emit(Event::Inspected(asked, engine.inspect(&path).map(Box::new))));
    }

    /// Icons are read one after another in the background; the letter shows until then.
    pub fn icons(&self, paths: Vec<PathBuf>) {
        self.run(move |_, emit| {
            for path in paths {
                let picture = runapart_core::platform::app_icon(&path);
                emit(Event::Icon(path, picture));
            }
        });
    }

    pub fn create(&self, source: Source, drafts: Vec<Draft>) {
        self.run(move |engine, emit| {
            let created = engine.create(&source, &drafts);
            emit(Event::Loaded(snapshot(engine).map(Box::new)));
            emit(Event::Created(created));
        });
    }

    pub fn open(&self, id: Uuid) {
        self.run(move |engine, emit| {
            let result = engine.open(id, None);
            emit(Event::Opened { id, result });
            emit(states(engine));
        });
    }

    pub fn check(&self, adapter: String) {
        let (send, ctx) = (self.send.clone(), self.ctx.clone());
        let send = std::sync::Mutex::new(send);
        self.run(move |engine, emit| {
            let step = |text: &str| {
                if let Ok(send) = send.lock() {
                    let _ = send.send(Event::CheckStep(text.to_owned()));
                }
                ctx.request_repaint();
            };
            let result = engine.check(&adapter, 2, &step);
            emit(Event::Loaded(snapshot(engine).map(Box::new)));
            emit(Event::Checked(result));
        });
    }

    pub fn size(&self, id: Uuid) {
        self.run(move |engine, emit| {
            if let Ok(bytes) = engine.size_of(id) {
                emit(Event::Size { id, bytes });
            }
        });
    }

    pub fn remove(&self, id: Uuid, permanently: bool) {
        self.run(move |engine, emit| {
            let result = engine.remove(id, permanently);
            emit(Event::Loaded(snapshot(engine).map(Box::new)));
            emit(Event::Removed(result, id));
        });
    }

    pub fn preview(&self, id: Uuid) {
        self.run(move |engine, emit| emit(Event::Preview(id, engine.preview_workspace(id))));
    }

    pub fn open_workspace(&self, id: Uuid, only: Option<Vec<Uuid>>) {
        self.run(move |engine, emit| {
            let outcome = engine.open_workspace(id, only.as_deref(), |item, result| {
                let result = match result {
                    Ok(opened) => Ok(opened.clone()),
                    Err(e) => Err(Error::Launch(e.to_string())),
                };
                emit(Event::WorkspaceItem { id: item.profile.id, result });
                emit(states(engine));
            });
            if let Err(e) = outcome {
                emit(Event::Done(Err(e)));
            }
            emit(Event::WorkspaceDone);
        });
    }

    pub fn doctor(&self) {
        self.run(|engine, emit| emit(Event::Report(engine.doctor())));
    }

    /// A quick change to the saved list, followed by a fresh view of it.
    fn change(&self, message: String, job: impl FnOnce(&Engine) -> Result<()> + Send + 'static) {
        self.run(move |engine, emit| {
            let result = job(engine);
            emit(Event::Loaded(snapshot(engine).map(Box::new)));
            emit(Event::Done(result.map(|()| message)));
        });
    }

    pub fn edit(&self, id: Uuid, draft: Draft) {
        self.change(format!("Saved {}.", draft.label.trim()), move |e| e.edit(id, &draft));
    }
    pub fn archive(&self, id: Uuid) {
        self.run(move |engine, emit| {
            let result = engine.archive(id);
            emit(Event::Loaded(snapshot(engine).map(Box::new)));
            emit(Event::Archived(id, result));
        });
    }
    pub fn favorite(&self, id: Uuid, on: bool) {
        self.change(String::new(), move |e| e.set_favorite(id, on));
    }
    pub fn open_at_login(&self, program: PathBuf, on: bool) {
        self.change(String::new(), move |_| runapart_core::platform::set_open_at_login(&program, on));
    }
    pub fn restore(&self, id: Uuid, label: &str) {
        self.change(format!("Restored {label}."), move |e| e.restore(id));
    }
    pub fn sign_in(&self, id: Uuid, answer: SignIn) {
        self.change(String::new(), move |e| e.report_sign_in(id, answer));
    }
    pub fn save_workspace(&self, id: Option<Uuid>, name: String, items: Vec<WorkspaceItem>) {
        self.change(format!("Saved {}.", name.trim()), move |e| e.save_workspace(id, &name, items).map(|_| ()));
    }
    pub fn delete_workspace(&self, id: Uuid) {
        self.change("Workspace deleted. Its profiles are kept.".into(), move |e| e.delete_workspace(id));
    }
    pub fn settings(&self, change: impl FnOnce(&mut runapart_core::model::Settings) + Send + 'static) {
        self.change(String::new(), move |e| e.update_settings(change));
    }
    pub fn shortcut(&self, id: Uuid, program: PathBuf) {
        self.run(move |engine, emit| {
            let result = engine.create_shortcut(id, &program);
            emit(Event::Loaded(snapshot(engine).map(Box::new)));
            emit(Event::Done(result.map(|path| format!("Shortcut created: {}", path.display()))));
        });
    }

    /// Native dialogs run beside the window, not inside its drawing code.
    pub fn choose_app(&self, asked: u64) {
        let (engine, send, ctx) = (self.engine.clone(), self.send.clone(), self.ctx.clone());
        let mut dialog = rfd::AsyncFileDialog::new().set_title("Choose an app");
        if cfg!(target_os = "macos") {
            dialog = dialog.add_filter("Apps", &["app"]).set_directory("/Applications");
        } else if cfg!(windows) {
            dialog = dialog.add_filter("Apps", &["exe", "lnk"]);
        }
        let picked = dialog.pick_file();
        std::thread::spawn(move || {
            if let Some(file) = block_on(picked) {
                let _ = send.send(Event::Inspected(asked, engine.inspect(file.path()).map(Box::new)));
                ctx.request_repaint();
            }
        });
    }

    pub fn choose_folder(&self, done: impl FnOnce(PathBuf) + Send + 'static) {
        let ctx = self.ctx.clone();
        let picked = rfd::AsyncFileDialog::new().set_title("Choose a project folder").pick_folder();
        std::thread::spawn(move || {
            if let Some(folder) = block_on(picked) {
                done(folder.path().to_owned());
                ctx.request_repaint();
            }
        });
    }
}

fn states(engine: &Engine) -> Event {
    Event::States { states: engine.states(), originals: engine.originals_running().unwrap_or_default() }
}

pub fn snapshot(engine: &Engine) -> Result<Snapshot> {
    Ok(Snapshot {
        metadata: engine.metadata()?,
        browsers: engine.browsers()?,
        app_paths: ADAPTERS
            .iter()
            .filter_map(|a| Some((a.product.to_owned(), runapart_core::platform::find_installed(a)?)))
            .collect(),
        opens_at_login: runapart_core::platform::opens_at_login(),
        readiness: ADAPTERS.iter().map(|a| Ok((a.id.to_owned(), engine.readiness_of(a)?))).collect::<Result<_>>()?,
    })
}

/// Waits for one future on this thread. The dialogs need nothing more.
fn block_on<F: Future>(future: F) -> F::Output {
    struct Unpark(std::thread::Thread);
    impl std::task::Wake for Unpark {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = std::sync::Arc::new(Unpark(std::thread::current())).into();
    let mut context = std::task::Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            std::task::Poll::Ready(value) => return value,
            std::task::Poll::Pending => std::thread::park(),
        }
    }
}
