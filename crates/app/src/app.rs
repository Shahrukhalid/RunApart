//! What the window knows and does. Screens only draw and queue actions; they are carried out here.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{self, Context, Frame, Id, Key, Margin, Modifiers, TextureHandle, TextureId, Ui};
use runapart_core::Error;
use runapart_core::engine::{Draft, Engine, Opened};
use runapart_core::model::{Profile, Settings, ThemeChoice};
use runapart_core::platform;
use runapart_core::process::RunState;
use uuid::Uuid;

use crate::jobs::{Event, Jobs, Snapshot};
use crate::parts::{Tone, number_in};
use crate::theme::{self, palette};

/// New copies from one click. More than this is a slip of the finger; the next click adds more.
pub(crate) const MOST_COPIES: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Accounts,
    Settings,
}

pub struct RenameDialog {
    pub id: Uuid,
    pub draft: Draft,
    pub fresh: bool,
    pub saving: bool,
    pub problem: Option<String>,
}

pub struct RemoveDialog {
    pub id: Uuid,
    pub bytes: Option<u64>,
    pub failed: Option<String>,
    pub working: bool,
}

/// Requested while drawing, carried out afterwards. Always names its target by id.
#[derive(Clone, Debug)]
pub enum Action {
    Go(Page),
    /// New copies, as many as chosen, each with a login of its own. They open at once.
    New(&'static str),
    Rename(Uuid),
    Save,
    Open(Vec<Uuid>),
    /// The app the way it always was, without an account of RunApart.
    OpenNormal(&'static str),
    Close(Uuid),
    Dismiss(Uuid),
    Shortcut(Uuid),
    AskRemove(Uuid),
    Remove {
        permanently: bool,
    },
    Settings(Settings),
    OpenAtLogin(bool),
    CopyReport,
    LookAgain,
}

pub struct App {
    pub(crate) jobs: Option<Jobs>,
    pub(crate) snap: Option<Snapshot>,
    pub(crate) states: HashMap<Uuid, RunState>,
    pub(crate) originals: HashSet<&'static str>,
    pub(crate) page: Page,
    pub(crate) opening: HashSet<Uuid>,
    pub(crate) opening_normal: HashSet<&'static str>,
    pub(crate) closing: HashSet<Uuid>,
    /// What went wrong with an account, shown under its row until it is dealt with.
    pub(crate) problems: HashMap<Uuid, String>,
    /// Accounts that were just opened for the first time and still need a login.
    pub(crate) hints: HashSet<Uuid>,
    /// What is typed in the number box of each app: how many new copies to open.
    pub(crate) counts: HashMap<&'static str, String>,
    pub(crate) creating: HashSet<&'static str>,
    pub(crate) rename: Option<RenameDialog>,
    pub(crate) remove: Option<RemoveDialog>,
    pub(crate) toast: Option<(Tone, String, Instant)>,
    pub(crate) failure: Option<String>,
    icons: HashMap<PathBuf, Option<TextureHandle>>,
    icons_wanted: Vec<PathBuf>,
    copy_report: bool,
    pub(crate) actions: VecDeque<Action>,
    /// Counts what was sent to the engine. Tests use it to prove that nothing is sent twice.
    sent: Vec<&'static str>,
    looked_at: Instant,
    was_focused: bool,
    applied: Option<Settings>,
    placed: bool,
    #[cfg(any(target_os = "macos", windows))]
    tray: Option<crate::tray::Tray>,
}

impl App {
    fn blank() -> Self {
        Self {
            jobs: None,
            snap: None,
            states: HashMap::new(),
            originals: HashSet::new(),
            page: Page::Accounts,
            opening: HashSet::new(),
            opening_normal: HashSet::new(),
            closing: HashSet::new(),
            problems: HashMap::new(),
            hints: HashSet::new(),
            counts: HashMap::new(),
            creating: HashSet::new(),
            rename: None,
            remove: None,
            toast: None,
            failure: None,
            icons: HashMap::new(),
            icons_wanted: Vec::new(),
            copy_report: false,
            actions: VecDeque::new(),
            sent: Vec::new(),
            looked_at: Instant::now(),
            was_focused: true,
            applied: None,
            placed: false,
            #[cfg(any(target_os = "macos", windows))]
            tray: None,
        }
    }

    /// `problem` is set when a shortcut could not open its account by itself.
    pub fn new(ctx: &Context, engine: Engine, problem: Option<(Uuid, Error)>) -> Self {
        let mut app = Self::blank();
        // Known before the first frame, so the window never flashes in the other theme.
        ctx.set_theme(theme_of(&engine.metadata().map(|m| m.settings).unwrap_or_default()));
        #[cfg(any(target_os = "macos", windows))]
        {
            app.tray = crate::tray::Tray::new(ctx, engine.clone());
        }
        let jobs = Jobs::new(engine, ctx.clone());
        jobs.load();
        jobs.watch();
        app.jobs = Some(jobs);
        app.problems.extend(problem.map(|(id, error)| (id, error.to_string())));
        app
    }

    /// A window with made-up content and no engine, for tests.
    #[doc(hidden)]
    pub fn preview(snap: Snapshot, states: HashMap<Uuid, RunState>, originals: &[&'static str]) -> Self {
        Self { snap: Some(snap), states, originals: originals.iter().copied().collect(), ..Self::blank() }
    }
    #[doc(hidden)]
    pub fn sent(&self) -> &[&'static str] {
        &self.sent
    }
    #[doc(hidden)]
    pub fn act(&mut self, action: Action) {
        self.actions.push_back(action);
    }

    fn job(&mut self, what: &'static str, job: impl FnOnce(&Jobs)) {
        self.sent.push(what);
        if let Some(jobs) = &self.jobs {
            job(jobs);
        }
    }

    pub(crate) fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.snap.as_ref()?.metadata.profile(id)
    }

    pub(crate) fn accounts_of(&self, app: &str) -> Vec<Profile> {
        let all = self.snap.iter().flat_map(|s| &s.metadata.profiles);
        all.filter(|p| p.app == app).cloned().collect()
    }

    pub(crate) fn is_open(&self, id: Uuid) -> bool {
        matches!(self.states.get(&id), Some(RunState::Running(_)))
    }

    /// A new copy of this app is on its way.
    pub(crate) fn is_starting(&self, app: &str) -> bool {
        let first = |id: &Uuid| self.profile(*id).is_some_and(|p| p.app == app && p.last_opened.is_none());
        self.creating.contains(app) || self.opening.iter().any(first)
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
        let events: Vec<Event> = self.jobs.iter().flat_map(|j| j.receive.try_iter()).collect();
        for event in events {
            self.handle(ctx, event);
        }
    }

    #[doc(hidden)]
    pub fn handle(&mut self, ctx: &Context, event: Event) {
        match event {
            Event::Loaded(Ok(snap)) => {
                self.snap = Some(*snap);
                self.failure = None;
                self.refresh_tray();
            }
            Event::Loaded(Err(e)) => self.failure = Some(e.to_string()),
            Event::States(Ok(states)) => {
                self.states = states;
                self.refresh_tray();
            }
            // Shown as unknown, never as "not open": a second copy could be started otherwise.
            Event::States(Err(e)) => {
                let why = e.to_string();
                self.states.values_mut().for_each(|s| *s = RunState::Unknown(why.clone()));
            }
            Event::Originals(open) => self.originals = open,
            Event::Icon(path, picture) => {
                let texture = picture.map(|p| {
                    let image = egui::ColorImage::from_rgba_unmultiplied([p.width, p.height], &p.rgba);
                    ctx.load_texture(path.to_string_lossy(), image, egui::TextureOptions::LINEAR)
                });
                self.icons.insert(path, texture);
            }
            Event::Created(app, result) => {
                self.creating.remove(app);
                match result {
                    Ok(copies) => self.actions.push_back(Action::Open(copies.iter().map(|p| p.id).collect())),
                    Err(e) => self.say(Tone::Bad, e.to_string()),
                }
            }
            Event::Renamed(Ok(())) => self.rename = None,
            Event::Renamed(Err(e)) => {
                if let Some(rename) = &mut self.rename {
                    rename.saving = false;
                    rename.problem = Some(e.to_string());
                }
            }
            Event::Opened(id, result) => {
                self.opening.remove(&id);
                match result {
                    Ok(Opened::Started(pid)) => {
                        if self.profile(id).is_some_and(|p| p.last_opened.is_none()) {
                            self.hints.insert(id);
                        }
                        self.states.insert(id, RunState::Running(pid));
                    }
                    Ok(Opened::AlreadyOpen) => {}
                    Err(e) => {
                        self.problems.insert(id, e.to_string());
                    }
                }
            }
            Event::NormalOpened(app, result) => {
                self.opening_normal.remove(app);
                match result {
                    Ok(()) => drop(self.originals.insert(app)),
                    Err(e) => self.say(Tone::Bad, e.to_string()),
                }
            }
            Event::Closed(id, result) => {
                self.closing.remove(&id);
                if let Err(e) = result {
                    self.say(Tone::Warn, e.to_string());
                }
            }
            Event::Size(id, bytes) => {
                if let Some(remove) = self.remove.as_mut().filter(|r| r.id == id) {
                    remove.bytes = Some(bytes);
                }
            }
            Event::Removed(id, Ok(())) => {
                self.remove = None;
                self.problems.remove(&id);
                self.hints.remove(&id);
                self.say(Tone::Good, "Copy removed from this computer.");
            }
            Event::Removed(_, Err(e)) => {
                if let Some(remove) = &mut self.remove {
                    remove.working = false;
                    remove.failed = Some(e.to_string());
                }
            }
            Event::Report(Ok(lines)) => {
                ctx.copy_text(lines.iter().map(|(k, v)| format!("{k}: {v}\n")).collect());
                self.say(Tone::Good, "Copied. It contains no names, folders or account details.");
            }
            Event::Report(Err(e)) | Event::Done(Err(e)) => self.say(Tone::Bad, e.to_string()),
            Event::Done(Ok(message)) => {
                if !message.is_empty() {
                    self.say(Tone::Good, message);
                }
            }
        }
    }

    fn say(&mut self, tone: Tone, message: impl Into<String>) {
        self.toast = Some((tone, message.into(), Instant::now()));
    }

    fn refresh_tray(&mut self) {
        #[cfg(any(target_os = "macos", windows))]
        if let (Some(tray), Some(snap)) = (&mut self.tray, &self.snap) {
            tray.update(&snap.metadata, &self.states);
        }
    }

    // ---- Actions ------------------------------------------------------------------------------

    fn carry_out(&mut self) {
        while let Some(action) = self.actions.pop_front() {
            self.apply(action);
        }
        if !self.icons_wanted.is_empty() {
            let paths = std::mem::take(&mut self.icons_wanted);
            self.job("icons", |j| j.icons(paths));
        }
        if std::mem::take(&mut self.copy_report) {
            self.job("report", Jobs::report);
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Go(page) => self.page = page,
            Action::New(app) => {
                // A double click makes one copy. The next one can follow as soon as this one is up.
                if !self.is_starting(app) && self.creating.insert(app) {
                    // Back to one, so a later click does not make many by surprise.
                    let count = self.counts.remove(app).map_or(1, |text| number_in(&text, MOST_COPIES));
                    self.job("create", |j| j.create(app, count));
                }
            }
            Action::Rename(id) => {
                let Some(p) = self.profile(id) else { return };
                let draft = Draft { label: p.label.clone(), color: p.color, icon: p.icon };
                self.rename = Some(RenameDialog { id, draft, fresh: true, saving: false, problem: None });
            }
            Action::Save => {
                let Some(rename) = self.rename.as_mut().filter(|r| !r.saving) else { return };
                rename.saving = true;
                rename.problem = None;
                let (id, draft) = (rename.id, rename.draft.clone());
                self.job("rename", |j| j.rename(id, draft));
            }
            Action::Open(ids) => {
                // Each account is asked for once, however often the button is pressed.
                let ids: Vec<Uuid> = ids.into_iter().filter(|id| self.opening.insert(*id)).collect();
                ids.iter().for_each(|id| drop(self.problems.remove(id)));
                if !ids.is_empty() {
                    self.job("open", |j| j.open(ids));
                }
            }
            Action::OpenNormal(app) => {
                if self.opening_normal.insert(app) {
                    self.job("normal", |j| j.open_normal(app));
                }
            }
            Action::Close(id) => {
                if self.closing.insert(id) {
                    self.job("close", |j| j.close(id));
                }
            }
            Action::Dismiss(id) => {
                self.problems.remove(&id);
                self.hints.remove(&id);
            }
            Action::Shortcut(id) => match std::env::current_exe() {
                Ok(program) => self.job("shortcut", |j| j.shortcut(id, program)),
                Err(e) => self.say(Tone::Bad, e.to_string()),
            },
            Action::AskRemove(id) => {
                self.remove = Some(RemoveDialog { id, bytes: None, failed: None, working: false });
                self.job("size", |j| j.size(id));
            }
            Action::Remove { permanently } => {
                let Some(remove) = self.remove.as_mut().filter(|r| !r.working) else { return };
                remove.working = true;
                let id = remove.id;
                self.job("remove", |j| j.remove(id, permanently));
            }
            Action::Settings(settings) => {
                // Shown at once; the saved list follows.
                if let Some(snap) = &mut self.snap {
                    snap.metadata.settings = settings.clone();
                }
                self.job("settings", |j| j.settings(settings));
            }
            Action::OpenAtLogin(on) => match std::env::current_exe() {
                Ok(program) => self.job("login", |j| j.open_at_login(program, on)),
                Err(e) => self.say(Tone::Bad, e.to_string()),
            },
            Action::CopyReport => self.copy_report = true,
            Action::LookAgain => self.job("load", Jobs::load),
        }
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
        if let Some(why) = self.failure.clone() {
            crate::parts::note(ui, Tone::Bad, &why);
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
        if self.rename.is_some() || self.remove.is_some() || ctx.any_popup_open() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Comma)) {
            self.page = Page::Settings;
        } else if self.page == Page::Settings && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.page = Page::Accounts;
        }
    }

    fn show_toast(&mut self, ctx: &Context) {
        let Some((tone, message, since)) = &self.toast else { return };
        let left = Duration::from_secs(6).saturating_sub(since.elapsed());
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
                            ui.add(egui::Label::new(message).wrap());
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
        if focused && !self.was_focused && self.looked_at.elapsed().as_secs() > 60 {
            self.looked_at = Instant::now();
            self.job("load", Jobs::load);
        }
        self.was_focused = focused;
    }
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
