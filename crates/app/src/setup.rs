//! The windows of the Windows installer: what it is, where it goes, how far it is, and what to do
//! next. They belong to the program, because that has everything to draw them. The installer unpacks
//! it for a moment, and does all the work itself when it is told to.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Label, Layout, Rect, Role, Sense, Stroke, Ui, pos2, vec2};
use runapart_core::links;

use crate::glass::Ground;
use crate::parts::{self, Tone};
use crate::symbols as ph;
use crate::theme::{self, colors, space};

pub const SIZE: egui::Vec2 = vec2(720.0, 480.0);
/// How long the bar is seen at least. The work itself often takes less than a second, and a window
/// that only flashes says nothing.
const SEEN: Duration = Duration::from_millis(1200);

/// What the installer knows already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub version: String,
    pub folder: PathBuf,
    /// There is one already, and it is replaced.
    pub update: bool,
}

/// What the person decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub folder: PathBuf,
    pub desktop: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Welcome,
    Options,
    Working,
    Ready,
}

/// How it ended, for the installer that waits for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Cancelled,
    Installed {
        open: bool,
    },
}

type Install = Box<dyn Fn(&Choice) -> Result<(), String> + Send + Sync>;

pub struct Setup {
    start: Start,
    pub step: Step,
    pub choice: Choice,
    open: bool,
    failed: Option<String>,
    install: std::sync::Arc<Install>,
    working: Option<(Receiver<Result<(), String>>, Instant)>,
    result: Option<Result<(), String>>,
    /// Told to whoever opened the window.
    outcome: std::sync::Arc<std::sync::Mutex<Outcome>>,
    pub ground: Ground,
    /// The main button of this step was given the keyboard.
    focused: Option<Step>,
}

impl Setup {
    pub fn new(start: Start, install: Install) -> Self {
        let choice = Choice { folder: start.folder.clone(), desktop: true };
        Self {
            start,
            step: Step::Welcome,
            choice,
            open: true,
            failed: None,
            install: std::sync::Arc::new(install),
            working: None,
            result: None,
            outcome: std::sync::Arc::default(),
            ground: Ground::Solid,
            focused: None,
        }
    }

    pub fn outcome(&self) -> std::sync::Arc<std::sync::Mutex<Outcome>> {
        self.outcome.clone()
    }

    fn note_outcome(&self) {
        if let Ok(mut outcome) = self.outcome.lock() {
            let done = self.step == Step::Ready;
            *outcome = if done { Outcome::Installed { open: self.open } } else { Outcome::Cancelled };
        }
    }

    fn begin(&mut self, ctx: &egui::Context) {
        let (send, receive) = channel();
        let (install, choice, ctx) = (self.install.clone(), self.choice.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(install(&choice));
            ctx.request_repaint();
        });
        (self.step, self.failed, self.working) = (Step::Working, None, Some((receive, Instant::now())));
    }

    fn follow(&mut self, ctx: &egui::Context) {
        let Some((receive, since)) = &self.working else { return };
        if self.result.is_none() {
            self.result = match receive.try_recv() {
                Ok(result) => Some(result),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err("The installer stopped. Nothing was changed for certain, so try again.".into())),
            };
        }
        ctx.request_repaint_after(Duration::from_millis(30));
        if since.elapsed() < SEEN {
            return;
        }
        if let Some(result) = self.result.take() {
            self.working = None;
            match result {
                Ok(()) => self.step = Step::Ready,
                Err(why) => (self.step, self.failed) = (Step::Options, Some(why)),
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        theme::follow(&ctx);
        self.follow(&ctx);
        // Files are being changed right now, so the window stays until that is over.
        if self.step == Step::Working && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let whole = ui.max_rect();
        crate::glass::ground(ui.painter(), whole, self.ground);
        let rail = Rect::from_min_size(whole.min, vec2(212.0, whole.height())).shrink(theme::INSET);
        let page = Rect::from_min_max(pos2(rail.right() + theme::INSET, rail.top()), whole.max - vec2(10.0, 10.0));
        crate::glass::sheet(ui.painter(), rail, theme::PANEL_RADIUS, colors().panel);
        crate::glass::sheet(ui.painter(), page, theme::PANEL_RADIUS, colors().panel);
        parts::inside(ui, rail.shrink2(vec2(18.0, 20.0)), Layout::top_down(Align::Min), |ui| self.rail(ui));
        let page = page.shrink2(vec2(26.0, 22.0));
        let foot = Rect::from_min_max(pos2(page.left(), page.bottom() - 38.0), page.max);
        let body = Rect::from_min_max(page.min, pos2(page.right(), foot.top() - space::M));
        parts::inside(ui, body, Layout::top_down(Align::Min), |ui| match self.step {
            Step::Welcome => self.welcome(ui),
            Step::Options => self.options(ui),
            Step::Working => self.progress(ui),
            Step::Ready => self.ready(ui),
        });
        parts::inside(ui, foot, Layout::right_to_left(Align::Center), |ui| self.buttons(ui));
        self.note_outcome();
    }

    /// Where we are. The steps follow one another, so they are a list with a mark for each.
    fn rail(&self, ui: &mut Ui) {
        crate::icon::draw(ui, 54.0);
        ui.add_space(space::S);
        ui.label(theme::text("RunApart", theme::section()));
        parts::small(ui, format!("Version {}", self.start.version));
        ui.add_space(space::XL);
        let steps = [
            (Step::Welcome, "Welcome"),
            (Step::Options, "Options"),
            (Step::Working, "Installing"),
            (Step::Ready, "Ready"),
        ];
        let at = steps.iter().position(|(step, _)| *step == self.step).unwrap_or(0);
        for (n, (_, words)) in steps.into_iter().enumerate() {
            let p = colors();
            let done = n < at || self.step == Step::Ready;
            let (glyph, tint) = match (done, n == at) {
                (true, _) => (ph::CHECK_CIRCLE, p.success),
                (_, true) => (ph::PLAY_CIRCLE, p.accent_ink),
                _ => (ph::CIRCLE_DASHED, p.muted),
            };
            ui.horizontal(|ui| {
                ui.set_height(28.0);
                ui.label(egui::RichText::new(glyph).size(18.0).color(tint));
                let ink = if n == at { p.ink } else { p.muted };
                let style = if n == at { theme::strong() } else { egui::TextStyle::Body };
                ui.label(theme::text(words, style).color(ink));
            });
        }
    }

    fn welcome(&self, ui: &mut Ui) {
        let title = if self.start.update {
            format!("Update RunApart to {}", self.start.version)
        } else {
            "Welcome to RunApart".to_owned()
        };
        ui.add(Label::new(theme::text(title, theme::title())).wrap());
        ui.add_space(space::S);
        parts::muted(ui, "Open several copies of one app side by side, each signed in to its own account.");
        ui.add_space(space::L);
        for (glyph, words) in [
            (ph::USER, "It is installed only for you. No administrator password is needed."),
            (ph::APP_WINDOW, "It brings no other apps along. You need the official app of each one you want to use."),
            (ph::FOLDER_SIMPLE, "Profiles that you already have stay as they are."),
        ] {
            fact(ui, glyph, words);
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                parts::small(ui, "RunApart is free. By installing it you accept the");
                ui.hyperlink_to(egui::RichText::new("MIT licence").small(), links::LICENCE);
            });
        });
    }

    fn options(&mut self, ui: &mut Ui) {
        ui.add(Label::new(theme::text("How do you want it?", theme::title())).wrap());
        ui.add_space(space::L);
        parts::group(ui, |ui| {
            let place = self.choice.folder.display().to_string();
            crate::views::setting(ui, "Folder", &place, |ui| {
                let change = parts::secondary(ui, true, "Change…");
                parts::name(&change, Role::Button, "Change the folder");
                parts::tag(&change, "setup.folder");
                if change.clicked()
                    && let Some(folder) = rfd::FileDialog::new().set_title("Where RunApart goes").pick_folder()
                {
                    // A folder of its own in any case, never loose files among others.
                    let own = folder.file_name().is_some_and(|n| n.eq_ignore_ascii_case("RunApart"));
                    self.choice.folder = if own { folder } else { folder.join("RunApart") };
                }
            });
            parts::divider(ui);
            crate::views::setting(ui, "Desktop shortcut", "An icon on your desktop that opens RunApart", |ui| {
                let desktop = parts::switch(ui, &mut self.choice.desktop, "Desktop shortcut");
                parts::tag(&desktop, "setup.desktop");
            });
        });
        ui.add_space(space::S);
        parts::small(ui, "You also find RunApart in the Start menu, and can remove it in the settings of Windows.");
        if let Some(why) = &self.failed {
            ui.add_space(space::M);
            parts::note(ui, Tone::Bad, &format!("RunApart was not installed. {why}"));
        }
    }

    fn progress(&self, ui: &mut Ui) {
        ui.add(Label::new(theme::text("Installing RunApart", theme::title())).wrap());
        ui.add_space(space::S);
        parts::muted(ui, format!("Into {}", self.choice.folder.display()));
        ui.add_space(space::XL);
        let p = colors();
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
        let since = self.working.as_ref().map_or(1.0, |(_, since)| since.elapsed().as_secs_f32());
        // How far it is in time, not in files. It only gets to the end when all is done.
        let part = (since / SEEN.as_secs_f32()).min(1.0) * 0.94;
        ui.painter().rect(rect, 5, p.button, Stroke::new(1.0, p.control), egui::StrokeKind::Inside);
        let bar = Rect::from_min_size(rect.min, vec2(rect.width() * part.max(0.04), rect.height()));
        ui.painter().rect_filled(bar, 5, p.accent);
        response.widget_info(|| egui::WidgetInfo::labeled(Role::ProgressIndicator, true, "Installing"));
    }

    fn ready(&mut self, ui: &mut Ui) {
        ui.add(Label::new(theme::text("RunApart is ready", theme::title())).wrap());
        ui.add_space(space::S);
        parts::muted(ui, "This is how you get a second account:");
        ui.add_space(space::M);
        for (n, words) in [
            "Install the official app first, for example Claude or ChatGPT.",
            "In RunApart click New profile. Choose the app and how many copies you want.",
            "Sign in to each new window with its own account. When your browser is done, RunApart asks which window it is for.",
        ]
        .into_iter()
        .enumerate()
        {
            let p = colors();
            ui.horizontal_top(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                ui.painter().circle(dot.center(), 12.0, p.button, Stroke::new(1.0, p.control));
                let font = theme::font(13.0, theme::semibold());
                ui.painter().text(dot.center(), egui::Align2::CENTER_CENTER, (n + 1).to_string(), font, p.ink);
                ui.add_space(space::XS);
                ui.vertical(|ui| {
                    ui.add_space(3.0);
                    ui.add(Label::new(words).wrap());
                });
            });
            ui.add_space(space::S);
        }
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            let open = parts::switch(ui, &mut self.open, "Open RunApart now");
            parts::tag(&open, "setup.open");
            ui.add_space(space::XS);
            ui.label("Open RunApart now");
        });
    }

    fn buttons(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let close = || ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        let main = match self.step {
            Step::Welcome => "Next",
            Step::Options if self.start.update => "Update",
            Step::Options => "Install",
            Step::Working => return,
            Step::Ready => "Finish",
        };
        let button = parts::filled(ui, true, main, vec2(112.0, 36.0));
        parts::tag(&button, "setup.next");
        if self.focused != Some(self.step) {
            self.focused = Some(self.step);
            button.request_focus();
        }
        if button.clicked() {
            match self.step {
                Step::Welcome => self.step = Step::Options,
                Step::Options => self.begin(&ctx),
                Step::Working => {}
                Step::Ready => close(),
            }
            return;
        }
        if self.step == Step::Options && parts::sized(ui, true, "Back", vec2(84.0, 36.0)).clicked() {
            self.step = Step::Welcome;
        }
        if self.step != Step::Ready && parts::quiet(ui, "Cancel").clicked() {
            close();
        }
    }
}

fn fact(ui: &mut Ui, glyph: &str, words: &str) {
    ui.horizontal_top(|ui| {
        ui.label(egui::RichText::new(glyph).size(19.0).color(colors().accent_ink));
        ui.add_space(space::XS);
        ui.add(Label::new(words).wrap());
    });
    ui.add_space(space::S);
}

impl eframe::App for Setup {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        if self.ground == Ground::Glass { [0.0; 4] } else { colors().base.to_normalized_gamma_f32() }
    }
}
