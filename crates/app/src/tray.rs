//! Menu bar (macOS) and notification area (Windows): open or show a profile without the window.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use eframe::egui::{Context, ViewportCommand};
use runapart_core::engine::Engine;
use runapart_core::model::{Metadata, RouteKind};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use uuid::Uuid;

const SHOW: &str = "show";
const QUIT: &str = "quit";
/// Long menus are hard to use; the window has the full list.
const MOST: usize = 12;

pub struct Tray {
    icon: TrayIcon,
    shown: Vec<(Uuid, String)>,
}

impl Tray {
    pub fn new(ctx: &Context, engine: Engine) -> Option<Self> {
        let pixels = crate::icon::pixels(64);
        let icon = TrayIconBuilder::new()
            .with_tooltip("RunApart")
            .with_icon(Icon::from_rgba(pixels, 64, 64).ok()?)
            .with_menu(Box::new(menu(&[]).ok()?))
            .build()
            .ok()?;
        let ctx = ctx.clone();
        let busy: Arc<Mutex<HashMap<Uuid, ()>>> = Arc::default();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            match event.id.0.as_str() {
                SHOW => show(&ctx),
                QUIT => ctx.send_viewport_cmd(ViewportCommand::Close),
                id => {
                    let Ok(id) = id.parse::<Uuid>() else { return };
                    let (engine, ctx, busy) = (engine.clone(), ctx.clone(), Arc::clone(&busy));
                    if busy.lock().is_ok_and(|mut b| b.insert(id, ()).is_some()) {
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
            }
        })));
        Some(Self { icon, shown: Vec::new() })
    }

    /// Rebuilds the menu when the list of profiles changed.
    pub fn update(&mut self, metadata: &Metadata) {
        let mut profiles: Vec<_> = metadata
            .profiles
            .iter()
            .filter(|p| p.archived_at.is_none() && p.route.kind() != RouteKind::Terminal)
            .map(|p| (p.last_opened, p.id, format!("{} {}", metadata.app_name(&p.app), p.label)))
            .collect();
        profiles.sort_by_key(|(opened, ..)| std::cmp::Reverse(*opened));
        let list: Vec<_> = profiles.into_iter().take(MOST).map(|(_, id, label)| (id, label)).collect();
        if list != self.shown
            && let Ok(menu) = menu(&list)
        {
            self.icon.set_menu(Some(Box::new(menu)));
            self.shown = list;
        }
    }
}

fn show(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}

fn menu(profiles: &[(Uuid, String)]) -> tray_icon::menu::Result<Menu> {
    let menu = Menu::new();
    for (id, label) in profiles {
        // `&` marks a shortcut letter in menus, so a real one is written twice.
        menu.append(&MenuItem::with_id(id.to_string(), label.replace('&', "&&"), true, None))?;
    }
    if !profiles.is_empty() {
        menu.append(&PredefinedMenuItem::separator())?;
    }
    menu.append(&MenuItem::with_id(SHOW, "Show RunApart", true, None))?;
    menu.append(&MenuItem::with_id(QUIT, "Quit RunApart", true, None))?;
    Ok(menu)
}
