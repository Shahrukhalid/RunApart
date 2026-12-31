//! What can be done, as menus. A Mac shows them at the top of the screen, Windows at the top of the
//! window. Both come from the one list in here, with the same words and keys.

use eframe::egui::{Key, KeyboardShortcut, Modifiers};
use runapart_core::adapter;
use runapart_core::links;
use runapart_core::model::{Settings, ThemeChoice};

use crate::app::{Action, App, Order, Page, Shown};
use crate::news::Wish;

/// The steps of the text size, also for the settings.
pub(crate) const SIZES: [f32; 7] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0];

#[derive(Clone, Debug)]
pub struct Menu {
    pub name: &'static str,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug)]
pub enum Item {
    /// Between two groups.
    Line,
    /// Only to read.
    Words(String),
    More(&'static str, Vec<Item>),
    Do(Step),
}

#[derive(Clone, Debug)]
pub struct Step {
    /// Its name for tests and for the menu of a Mac.
    pub tag: String,
    pub words: String,
    pub keys: Option<KeyboardShortcut>,
    pub works: bool,
    /// One of several, and whether it is the one that is on.
    pub on: Option<bool>,
    pub action: Action,
}

impl Step {
    fn new(tag: impl Into<String>, words: impl Into<String>, action: Action) -> Self {
        Self { tag: tag.into(), words: words.into(), keys: None, works: true, on: None, action }
    }
    fn keys(mut self, key: Key) -> Self {
        self.keys = Some(KeyboardShortcut::new(Modifiers::COMMAND, key));
        self
    }
    fn when(mut self, works: bool) -> Self {
        self.works = works;
        self
    }
    fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }
    fn item(self) -> Item {
        Item::Do(self)
    }
}

/// Every step in a list, also those further in.
pub fn steps(items: &[Item]) -> Vec<&Step> {
    let mut all = Vec::new();
    for item in items {
        match item {
            Item::Do(step) => all.push(step),
            Item::More(_, more) => all.extend(steps(more)),
            Item::Line | Item::Words(_) => {}
        }
    }
    all
}

impl App {
    /// The menus as they are right now. Before the list is there, only what always works.
    pub fn menus(&self) -> Vec<Menu> {
        let Some(snap) = &self.snap else {
            return vec![Menu { name: "Help", items: self.help() }];
        };
        vec![
            Menu { name: "File", items: self.file() },
            Menu { name: "Profile", items: self.chosen() },
            Menu { name: "View", items: self.view(&snap.metadata.settings) },
            Menu { name: "Apps", items: self.apps_menu() },
            Menu { name: "Help", items: self.help() },
        ]
    }

    fn file(&self) -> Vec<Item> {
        let usable = self.snap.iter().flat_map(|s| &s.installed).filter(|i| i.problem.is_none());
        let new: Vec<Item> = usable
            .filter(|i| i.adapter.web.is_none() || !self.accounts_of(i.adapter.id).is_empty())
            .map(|i| i.adapter)
            .map(|a| Step::new(format!("bar.new.{}", a.id), a.short_name(), Action::NewOne(a.id)).item())
            .collect();
        let ready = self.ready_here();
        let mut items = vec![Step::new("bar.new", "New profile…", Action::AskNew).keys(Key::N).item()];
        if !new.is_empty() {
            items.push(Item::More("New copy of", new));
        }
        items.extend([
            Step::new("bar.add", "Add app…", Action::AskApps).item(),
            Item::Line,
            Step::new("bar.open-ready", "Open all that are ready", Action::OpenTogether(ready.clone()))
                .when(!ready.is_empty())
                .item(),
            Step::new("bar.look", "Look for apps again", Action::LookAgain).keys(Key::R).item(),
        ]);
        items.extend([
            Item::Line,
            Step::new("bar.settings", "Settings", Action::Go(Page::Settings)).keys(Key::Comma).item(),
        ]);
        // A Mac has this in the menu with the name of the app.
        if !cfg!(target_os = "macos") {
            items.extend([Item::Line, Step::new("bar.exit", "Exit", Action::Quit).item()]);
        }
        items
    }

    /// What goes for one profile: the one that was looked at last, or else the one used last. The menu
    /// says which.
    fn chosen(&self) -> Vec<Item> {
        let find = Step::new("bar.find", "Find a profile…", Action::Find).keys(Key::K).item();
        let used = || self.snap.as_ref()?.metadata.profiles.iter().max_by_key(|p| p.last_opened);
        let chosen = self.looked_at_last.and_then(|id| self.profile(id)).or_else(used);
        let Some(profile) = chosen else {
            return vec![find, Item::Line, Item::Words("No profiles yet".into())];
        };
        let (id, shown) = (profile.id, self.shown(profile.id));
        let (open, closed) = (shown == Shown::Open, shown == Shown::Closed);
        let title = crate::views::title_of(profile);
        let has_shortcut = profile.shortcut.as_ref().is_some_and(|s| s.exists());
        vec![
            find,
            Item::Line,
            Item::Words(title),
            Step::new("bar.open", if open { "Show" } else { "Open" }, Action::Open(vec![id]))
                .keys(Key::O)
                .when(open || closed)
                .item(),
            Step::new("bar.close", "Close", Action::Close(id)).when(open).item(),
            Step::new("bar.close-all", "Close all that are running", Action::CloseAll(self.running()))
                .when(!self.running().is_empty())
                .item(),
            Item::Line,
            Step::new("bar.rename", "Name and colour…", Action::Rename(id)).item(),
            Step::new("bar.shortcut", "Create desktop shortcut", Action::Shortcut(id)).when(!has_shortcut).item(),
            Step::new("bar.folder", "Show folder", Action::ShowFolder(id)).item(),
            Item::Line,
            Step::new("bar.put-away", "Put away", Action::PutAway(id)).when(closed).item(),
            Step::new(
                "bar.remove",
                if open { "Close and remove…" } else { "Remove…" },
                if open { Action::CloseAndRemove(id) } else { Action::AskRemove(id) },
            )
            .when(open || closed)
            .item(),
        ]
    }

    fn view(&self, settings: &Settings) -> Vec<Item> {
        let here = self.page == Page::Accounts && self.app.is_none();
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        let mut items: Vec<Item> = self
            .sections()
            .into_iter()
            .zip(keys)
            .map(|((section, _), key)| {
                Step::new(format!("bar.{}", section.tag()), section.name(), Action::ShowSection(section))
                    .keys(key)
                    .on(here && self.section == section)
                    .item()
            })
            .collect();
        items.push(Item::Line);
        for (order, words, tag) in
            [(Order::App, "Sort by app", "bar.sort.app"), (Order::Recent, "Sort by last use", "bar.sort.recent")]
        {
            items.push(Step::new(tag, words, Action::Sort(order)).on(self.order == order).item());
        }
        items.push(Item::Line);
        let with = |change: &dyn Fn(&mut Settings)| {
            let mut settings = settings.clone();
            change(&mut settings);
            Action::Settings(settings)
        };
        let theme = [(ThemeChoice::System, "System"), (ThemeChoice::Light, "Light"), (ThemeChoice::Dark, "Dark")];
        let theme = theme.into_iter().map(|(theme, words)| {
            Step::new(format!("bar.theme.{}", words.to_lowercase()), words, with(&|s| s.theme = theme))
                .on(settings.theme == theme)
                .item()
        });
        items.push(Item::More("Theme", theme.collect()));
        let at = SIZES.iter().position(|s| (s - settings.text_scale).abs() < 0.01).unwrap_or(2);
        let size = |tag: &str, words: &str, to: Option<&f32>, key| {
            let new = to.copied().unwrap_or(settings.text_scale);
            Step::new(tag, words, with(&|s| s.text_scale = new)).keys(key).when(new != settings.text_scale).item()
        };
        items.extend([
            size("bar.larger", "Larger text", SIZES.get(at + 1), Key::Equals),
            size("bar.smaller", "Smaller text", at.checked_sub(1).and_then(|n| SIZES.get(n)), Key::Minus),
            size("bar.normal-size", "Normal text size", Some(&1.0), Key::Num0),
        ]);
        items
    }

    /// The apps as they are without RunApart, and where to get those that are missing.
    fn apps_menu(&self) -> Vec<Item> {
        let mut items = vec![Item::Words("Your normal apps, outside RunApart".into())];
        for app in self.snap.iter().flat_map(|s| &s.installed).filter(|i| i.adapter.web.is_none()) {
            let (id, name) = (app.adapter.id, app.adapter.short_name());
            let shown = self.normal_shown(id);
            let word = if shown == Shown::Open { "Show" } else { "Open" };
            let works = app.problem.is_none() && shown != Shown::Opening;
            items.push(
                Step::new(format!("bar.normal.{id}"), format!("{word} {name}"), Action::OpenNormal(id))
                    .when(works)
                    .item(),
            );
        }
        if items.len() == 1 {
            items = vec![Item::Words("No apps found yet".into())];
        }
        let missing: Vec<Item> = adapter::ADAPTERS
            .iter()
            .filter(|a| a.web.is_none() && self.installed(a.id).is_none())
            .map(|a| Step::new(format!("bar.get.{}", a.id), a.short_name(), Action::OpenLink(a.get_it())).item())
            .collect();
        items.push(Item::Line);
        if !missing.is_empty() {
            items.push(Item::More("Get an official app", missing));
        }
        items.push(Step::new("bar.apps", "Add another app…", Action::AskApps).item());
        items
    }

    fn help(&self) -> Vec<Item> {
        let link = |tag: &str, words: &str, to| Step::new(tag, words, Action::OpenLink(to)).item();
        vec![
            link("bar.guide", "How to use RunApart", links::GUIDE),
            link("bar.releases", "What is new", links::RELEASES),
            Item::Line,
            link("bar.problem", "Report a problem", links::PROBLEM),
            link("bar.request", "Ask for an app", links::REQUEST_APP),
            Step::new("bar.report", "Copy support summary", Action::CopyReport).item(),
            Item::Line,
            Step::new("bar.updates", "Check for updates", Action::Update(Wish::Show)).item(),
            Step::new("bar.about", "About RunApart", Action::About).item(),
        ]
    }

    /// What stands behind a line in the menu, if it can be done now.
    pub(crate) fn menu_step(&self, tag: &str) -> Option<Action> {
        let menus = self.menus();
        let step = menus.iter().flat_map(|m| steps(&m.items)).find(|s| s.tag == tag && s.works)?;
        Some(step.action.clone())
    }
}

/// The menus at the top of the screen of a Mac. They have to live as long as the program.
#[cfg(target_os = "macos")]
pub struct Bar {
    menu: tray_icon::menu::Menu,
    shown: String,
}

#[cfg(target_os = "macos")]
impl Bar {
    pub fn lay() -> Option<Self> {
        let menu = build(&[]).ok()?;
        menu.init_for_nsapp();
        Some(Self { menu, shown: String::new() })
    }

    /// Lays them anew when something in them changed.
    pub(crate) fn follow(&mut self, menus: &[Menu]) {
        let now =
            menus.iter().flat_map(|m| steps(&m.items)).map(|s| format!("{}{}{:?}{}|", s.tag, s.words, s.on, s.works));
        let now: String = now.collect();
        if now == self.shown {
            return;
        }
        self.shown = now;
        if let Ok(menu) = build(menus) {
            menu.init_for_nsapp();
            self.menu = menu;
        }
    }

    pub fn menu(&self) -> &tray_icon::menu::Menu {
        &self.menu
    }
}

#[cfg(target_os = "macos")]
fn build(menus: &[Menu]) -> tray_icon::menu::Result<tray_icon::menu::Menu> {
    use crate::tray::{ABOUT, SETTINGS, UPDATES};
    use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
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
    let bar = Menu::new();
    bar.append(&app)?;
    let window = Submenu::with_items(
        "Window",
        true,
        &[&PredefinedMenuItem::minimize(None), &PredefinedMenuItem::close_window(None)],
    )?;
    for menu in menus {
        // Help comes last, as in every app.
        if menu.name == "Help" {
            bar.append(&window)?;
        }
        let part = Submenu::new(menu.name, true);
        fill(&part, &menu.items)?;
        bar.append(&part)?;
        if menu.name == "Help" {
            part.set_as_help_menu_for_nsapp();
        }
    }
    if menus.is_empty() {
        bar.append(&window)?;
    }
    window.set_as_windows_menu_for_nsapp();
    Ok(bar)
}

#[cfg(target_os = "macos")]
fn fill(into: &tray_icon::menu::Submenu, items: &[Item]) -> tray_icon::menu::Result<()> {
    use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
    use tray_icon::menu::{CheckMenuItem, MenuItem, PredefinedMenuItem, Submenu};
    let code = |keys: &KeyboardShortcut| {
        let code = match keys.logical_key {
            Key::N => Code::KeyN,
            Key::K => Code::KeyK,
            Key::O => Code::KeyO,
            Key::R => Code::KeyR,
            Key::Num0 => Code::Digit0,
            Key::Num1 => Code::Digit1,
            Key::Num2 => Code::Digit2,
            Key::Num3 => Code::Digit3,
            Key::Num4 => Code::Digit4,
            Key::Num5 => Code::Digit5,
            Key::Equals => Code::Equal,
            Key::Minus => Code::Minus,
            _ => return None,
        };
        Some(Accelerator::new(Modifiers::META, code))
    };
    // `&` marks a letter in menus, so a real one is written twice.
    let plain = |words: &str| words.replace('&', "&&");
    for item in items {
        match item {
            Item::Line => into.append(&PredefinedMenuItem::separator())?,
            Item::Words(words) => into.append(&MenuItem::new(plain(words), false, None))?,
            Item::More(words, more) => {
                let part = Submenu::new(*words, true);
                fill(&part, more)?;
                into.append(&part)?;
            }
            Item::Do(step) => {
                let (words, keys) = (plain(&step.words), step.keys.as_ref().and_then(code));
                match step.on {
                    Some(on) => into.append(&CheckMenuItem::with_id(step.tag.as_str(), words, step.works, on, keys))?,
                    None => into.append(&MenuItem::with_id(step.tag.as_str(), words, step.works, keys))?,
                }
            }
        }
    }
    Ok(())
}
