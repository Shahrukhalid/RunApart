//! The menu at the top of the screen on a Mac.

use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};

use crate::tray::{ABOUT, SETTINGS, UPDATES};

/// Takes the place of the plain one that every window gets. It has to live as long as the program.
pub fn lay() -> Option<Menu> {
    let build = || -> tray_icon::menu::Result<Menu> {
        let line = PredefinedMenuItem::separator;
        let settings = Accelerator::new(Modifiers::META, Code::Comma);
        let app = Submenu::with_items(
            "RunApart",
            true,
            &[
                &MenuItem::with_id(ABOUT, "About RunApart", true, None),
                &MenuItem::with_id(UPDATES, "Check for Updates…", true, None),
                &line(),
                &MenuItem::with_id(SETTINGS, "Settings…", true, Some(settings)),
                &line(),
                &PredefinedMenuItem::services(None),
                &line(),
                &PredefinedMenuItem::hide(Some("Hide RunApart")),
                &PredefinedMenuItem::hide_others(None),
                &PredefinedMenuItem::show_all(None),
                &line(),
                &PredefinedMenuItem::quit(Some("Quit RunApart")),
            ],
        )?;
        let window = Submenu::with_items(
            "Window",
            true,
            &[&PredefinedMenuItem::minimize(None), &PredefinedMenuItem::close_window(None)],
        )?;
        let menu = Menu::with_items(&[&app, &window])?;
        window.set_as_windows_menu_for_nsapp();
        menu.init_for_nsapp();
        Ok(menu)
    };
    build().ok()
}
