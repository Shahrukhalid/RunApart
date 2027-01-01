//! Menu bar (macOS) and notification area (Windows): what is open, and the accounts used last.

use std::sync::Arc;

use eframe::egui::{Context, ViewportCommand};
use runapart_core::adapter;
use runapart_core::engine::{Engine, Opened};
use runapart_core::process::RunState;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use uuid::Uuid;

use crate::app::{Action, Page};
use crate::jobs::{Event, Reply, Snapshot};
use crate::news::Wish;

const SHOW: &str = "show";
const QUIT: &str = "quit";
pub(crate) const ABOUT: &str = "about";
pub(crate) const UPDATES: &str = "updates";
pub(crate) const SETTINGS: &str = "settings";
/// Long menus are hard to use; the window has the full list.
const MOST: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Lines {
    open: Vec<Line>,
    others: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    id: Uuid,
    words: String,
    /// False when its app is not there.
    works: bool,
}

pub struct Tray {
    icon: TrayIcon,
    shown: Lines,
}

impl Tray {
    pub fn new() -> Option<Self> {
        let mac = cfg!(target_os = "macos");
        let pixels = if mac { crate::icon::template_pixels(36) } else { crate::icon::pixels(32) };
        let edge = if mac { 36 } else { 32 };
        let picture = Icon::from_rgba(pixels, edge, edge).ok()?;
        let tray = TrayIconBuilder::new().with_tooltip("RunApart").with_menu(Box::new(menu(&Lines::default()).ok()?));
        // A template follows the colour of the menu bar.
        #[cfg(target_os = "macos")]
        let tray = tray.with_icon_templated(picture);
        #[cfg(not(target_os = "macos"))]
        let tray = tray.with_icon(picture);
        let icon = tray.build().ok()?;
        Some(Self { icon, shown: Lines::default() })
    }

    /// Rebuilds the menu when something in it changed.
    pub fn update(&mut self, snap: &Snapshot, state: impl Fn(Uuid) -> Option<RunState>) {
        let mut accounts: Vec<_> = snap.metadata.profiles.iter().collect();
        accounts.sort_by_key(|p| std::cmp::Reverse(p.last_opened));
        let mut lines = Lines::default();
        for p in accounts {
            let words = adapter::get(&p.app).map_or_else(|| p.label.clone(), |a| a.title(&p.label));
            let works = snap.installed.iter().any(|i| i.adapter.id == p.app && i.problem.is_none());
            match state(p.id) {
                Some(RunState::Running(_)) => lines.open.push(Line { id: p.id, words, works: true }),
                Some(RunState::Unknown(_)) => {
                    lines.others.push(Line { id: p.id, words: format!("{words} (not sure if open)"), works });
                }
                _ if lines.others.len() < MOST => lines.others.push(Line { id: p.id, words, works }),
                _ => {}
            }
        }
        if lines != self.shown
            && let Ok(menu) = menu(&lines)
        {
            self.icon.set_menu(Some(Box::new(menu)));
            self.shown = lines;
        }
    }
}

/// What the menus do: the one in the menu bar or the notification area, and the one of the app.
pub fn listen(ctx: &Context, engine: Engine, reply: Reply) {
    let ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| match event.id.0.as_str() {
        SHOW => show(&ctx),
        QUIT => ctx.send_viewport_cmd(ViewportCommand::Close),
        ABOUT | UPDATES | SETTINGS => {
            let action = match event.id.0.as_str() {
                ABOUT => Action::About,
                UPDATES => Action::Update(Wish::Look),
                _ => Action::Go(Page::Settings),
            };
            reply.for_request(0).tell(Event::Asked(Box::new(action)));
            show(&ctx);
        }
        id if id.starts_with("bar.") => {
            reply.for_request(0).tell(Event::Menu(id.to_owned()));
            show(&ctx);
        }
        id => {
            let Ok(id) = id.parse::<Uuid>() else { return };
            let op = reply.requests.number();
            // Being opened already, from here or from the window. That request has the answer.
            if !reply.requests.take(id, op) {
                return;
            }
            let (engine, ctx, reply) = (engine.clone(), ctx.clone(), reply.for_request(op));
            reply.tell(Event::Opening(id));
            std::thread::spawn(move || {
                let result = engine.open(id);
                // Anything that needs an answer is handled in the window, which says why.
                let fine = matches!(result, Ok(Opened::Started(_) | Opened::AlreadyOpen));
                reply.loaded(&engine);
                reply.look(&engine);
                reply.requests.release(id, op);
                reply.tell(Event::Opened(id, result));
                if !fine {
                    show(&ctx);
                }
            });
        }
    })));
}

fn show(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}

fn menu(lines: &Lines) -> tray_icon::menu::Result<Menu> {
    let menu = Menu::new();
    for (title, list) in [("Open now", &lines.open), ("Open a copy", &lines.others)] {
        if list.is_empty() {
            continue;
        }
        menu.append(&MenuItem::new(title, false, None))?;
        for Line { id, words, works } in list {
            // `&` marks a shortcut letter in menus, so a real one is written twice.
            menu.append(&MenuItem::with_id(id.to_string(), words.replace('&', "&&"), *works, None))?;
        }
        menu.append(&PredefinedMenuItem::separator())?;
    }
    menu.append(&MenuItem::with_id(SHOW, "Show RunApart", true, None))?;
    // A Mac has these in the menu of the app.
    if cfg!(windows) {
        menu.append(&MenuItem::with_id(SETTINGS, "Settings", true, None))?;
        menu.append(&MenuItem::with_id(UPDATES, "Check for updates", true, None))?;
        menu.append(&MenuItem::with_id(ABOUT, "About RunApart", true, None))?;
        menu.append(&PredefinedMenuItem::separator())?;
    }
    menu.append(&MenuItem::with_id(QUIT, "Quit RunApart", true, None))?;
    Ok(menu)
}
