//! Menu bar (macOS) and notification area (Windows): the favourites and what is open.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use eframe::egui::{Context, ViewportCommand};
use runapart_core::engine::Engine;
use runapart_core::model::{Metadata, RouteKind};
use runapart_core::process::RunState;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use uuid::Uuid;

const SHOW: &str = "show";
const QUIT: &str = "quit";
/// Long menus are hard to use; the window has the full list.
const MOST: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Lines {
    open: Vec<(Uuid, String)>,
    others: Vec<(Uuid, String)>,
}

pub struct Tray {
    icon: TrayIcon,
    shown: Lines,
}

impl Tray {
    pub fn new(ctx: &Context, engine: Engine) -> Option<Self> {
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
        let ctx = ctx.clone();
        let busy: Arc<Mutex<HashSet<Uuid>>> = Arc::default();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| match event.id.0.as_str() {
            SHOW => show(&ctx),
            QUIT => ctx.send_viewport_cmd(ViewportCommand::Close),
            id => {
                let Ok(id) = id.parse::<Uuid>() else { return };
                let (engine, ctx, busy) = (engine.clone(), ctx.clone(), Arc::clone(&busy));
                if busy.lock().is_ok_and(|mut b| !b.insert(id)) {
                    return;
                }
                std::thread::spawn(move || {
                    // Anything that needs an answer is handled in the window.
                    if engine.open(id, None).is_err() {
                        show(&ctx);
                    }
                    if let Ok(mut busy) = busy.lock() {
                        busy.remove(&id);
                    }
                    ctx.request_repaint();
                });
            }
        })));
        Some(Self { icon, shown: Lines::default() })
    }

    /// Rebuilds the menu when something in it changed.
    pub fn update(&mut self, metadata: &Metadata, states: &HashMap<Uuid, RunState>) {
        let mut profiles: Vec<_> = metadata
            .profiles
            .iter()
            .filter(|p| p.archived_at.is_none() && p.route.kind() != RouteKind::Terminal)
            .collect();
        profiles.sort_by_key(|p| (!p.favorite, std::cmp::Reverse(p.last_opened)));
        let mut lines = Lines::default();
        for p in profiles {
            let line = (p.id, format!("{}, {}", metadata.app_name(&p.app), p.label));
            if matches!(states.get(&p.id), Some(RunState::Running(_))) {
                lines.open.push(line);
            } else if lines.others.len() < MOST {
                lines.others.push(line);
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

fn show(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}

fn menu(lines: &Lines) -> tray_icon::menu::Result<Menu> {
    let menu = Menu::new();
    for (title, list) in [("Open now", &lines.open), ("Open a profile", &lines.others)] {
        if list.is_empty() {
            continue;
        }
        menu.append(&MenuItem::new(title, false, None))?;
        for (id, label) in list {
            // `&` marks a shortcut letter in menus, so a real one is written twice.
            menu.append(&MenuItem::with_id(id.to_string(), label.replace('&', "&&"), true, None))?;
        }
        menu.append(&PredefinedMenuItem::separator())?;
    }
    menu.append(&MenuItem::with_id(SHOW, "Show RunApart", true, None))?;
    menu.append(&MenuItem::with_id(QUIT, "Quit RunApart", true, None))?;
    Ok(menu)
}
