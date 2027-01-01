//! Everything about one profile, beside the list or over it. With none chosen, whose turn it is.

use crate::symbols as ph;
use eframe::egui::{self, Align, Context, Frame, Label, Layout, Margin, Rect, RichText, Role, Sense, Stroke, Ui, vec2};
use runapart_core::adapter;
use runapart_core::engine::human_size;
use runapart_core::model::{Build, Profile, Separation, SignIn, now};
use runapart_core::text::ago;

use super::{app_name, look, short_name, title_of};
use crate::app::{Action, App, Page, Shown};
use crate::parts;
use crate::theme::{self, colors, space};

impl App {
    /// Where there is no room beside the list, the details lie over it until they are closed.
    pub(crate) fn drawer(&mut self, ctx: &Context) {
        let beside = self.room.is_none_or(|r| r.side) && self.page == Page::Accounts;
        if self.details.is_none() || beside || self.asking() {
            self.drawer_shown = false;
            return;
        }
        let screen = ctx.content_rect();
        let width = 290.0_f32.min(screen.width() - 32.0);
        // It comes in from the side, and stands still where motion is not wanted.
        let time = ctx.global_style().animation_time * 1.4;
        let first = !std::mem::replace(&mut self.drawer_shown, true);
        let way = egui::Id::unique("drawer way");
        if first {
            ctx.animate_value_with_time(way, 0.0, 0.0);
        }
        let near = ctx.animate_value_with_time(way, 1.0, time);
        let area = egui::Area::new(egui::Id::unique("details"))
            .kind(egui::UiKind::Modal)
            .sense(egui::Sense::hover())
            .anchor(egui::Align2::RIGHT_TOP, vec2(-theme::INSET + (1.0 - near) * 40.0, theme::INSET))
            .order(egui::Order::Foreground)
            .interactable(true);
        let frame = Frame::new()
            .fill(colors().popup)
            .stroke(Stroke::new(1.0, colors().rim))
            .corner_radius(theme::PANEL_RADIUS)
            .inner_margin(Margin::same(18))
            .shadow(ctx.global_style().visuals.window_shadow);
        let backdrop = colors().veil.gamma_multiply(near);
        let modal = egui::Modal::new(egui::Id::unique("details")).area(area).frame(frame).backdrop_color(backdrop);
        let shown = modal.show(ctx, |ui| {
            ui.set_width(width - 36.0);
            ui.set_height(screen.height() - 36.0 - 2.0 * theme::INSET);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.details(ui));
        });
        if shown.should_close() {
            self.actions.push_back(Action::CloseDetails);
        }
    }

    pub(crate) fn details(&mut self, ui: &mut Ui) {
        let Some((id, bytes)) = self.details.as_ref().map(|d| (d.id, d.bytes)) else { return };
        let Some(profile) = self.snap.as_ref().and_then(|s| s.metadata.any(id)).cloned() else {
            self.actions.push_back(Action::CloseDetails);
            return;
        };
        let active = self.profile(id).is_some();
        let (shown, title) = (self.shown(id), title_of(&profile));
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = parts::icon_button(ui, ph::X, "Close details");
                parts::tag(&close, "details.close");
                if close.clicked() {
                    self.actions.push_back(Action::CloseDetails);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(theme::text("Profile details", theme::section())).truncate());
                });
            });
        });
        ui.add_space(space::XS);

        // The profile's own mark, with its app in the corner.
        let art = self.art_of(&profile.app);
        let (mark, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        parts::paint_mark(ui, mark, &look(&profile));
        let badge = Rect::from_center_size(mark.right_bottom() - vec2(3.0, 3.0), vec2(18.0, 18.0));
        ui.painter().rect_filled(badge.expand(1.5), 7, colors().popup);
        parts::paint_app_icon(ui, badge, art, app_name(&profile));
        ui.add_space(space::S);

        ui.horizontal(|ui| {
            let room = ui.available_width() - 36.0;
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(Label::new(theme::text(&profile.label, theme::title()).size(14.0)).truncate())
                    .on_hover_text(&profile.label);
            });
            if active {
                let rename = parts::icon_button(ui, ph::PENCIL_SIMPLE, &format!("Rename {title}"));
                parts::tag(&rename, "details.rename");
                if rename.clicked() {
                    self.actions.push_back(Action::Rename(id));
                }
            }
        });
        let build = self.installed(&profile.app).map(|i| i.build.clone());
        ui.horizontal(|ui| {
            let app = build
                .as_ref()
                .map_or_else(|| short_name(&profile).to_owned(), |b| format!("{} {}", short_name(&profile), b.version));
            ui.label(app.trim_end());
            if active {
                ui.add_space(2.0);
                super::list::state_dot(ui, &shown);
                ui.label(self.state_word(&profile, &shown));
            }
        });
        if build.is_none() {
            parts::small(ui, "Its app was not found on this computer.");
        }
        ui.add_space(space::S);
        if active {
            self.main_button(ui, &profile, &shown, &title);
        } else {
            let restore = parts::filled(ui, true, "Restore", vec2(ui.available_width(), 28.0));
            parts::name(&restore, Role::Button, &format!("Restore {title}, from its details"));
            if restore.clicked() {
                self.actions.push_back(Action::Restore(id));
            }
        }

        section(ui, "Profile checks");
        self.checks(ui, &profile, build.as_ref(), active);
        section(ui, "Actions");
        self.steps(ui, &profile, &shown, active, &title);
        section(ui, "On this computer");
        let used = profile.last_opened.map_or_else(|| "Never".into(), |at| ago(at, now()));
        let size = bytes.map_or_else(|| "Adding up…".into(), human_size);
        for (what, words) in [("Last opened", used), ("Size", size)] {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(words);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| parts::muted(ui, what));
                });
            });
        }
        let shared = adapter::get(&profile.app).map_or("", |a| a.shared);
        if !shared.is_empty() {
            ui.add_space(space::XS);
            parts::small(ui, shared);
        }
    }

    fn main_button(&mut self, ui: &mut Ui, profile: &Profile, shown: &Shown, title: &str) {
        let works = self.installed(&profile.app).is_some_and(|i| i.problem.is_none()) && *shown != Shown::Opening;
        let (glyph, label) = match shown {
            Shown::Opening => (ph::CIRCLE_DASHED, "Opening…"),
            Shown::Open => (ph::APP_WINDOW, "Show window"),
            _ => (ph::PLAY, "Open"),
        };
        let button = parts::filled(ui, works, &format!("{glyph}  {label}"), vec2(ui.available_width(), 28.0));
        parts::name(&button, Role::Button, &format!("{label} {title}, from its details"));
        parts::tag(&button, "details.open");
        if button.clicked() {
            self.actions.push_back(Action::Open(vec![profile.id]));
        }
    }

    /// Two separate facts: what RunApart saw, and what the person said.
    fn checks(&mut self, ui: &mut Ui, profile: &Profile, build: Option<&Build>, active: bool) {
        let p = colors();
        let revision = adapter::get(&profile.app).map_or(0, |a| a.revision);
        let checked = profile.check.as_ref().map(|c| match c.app_version.as_str() {
            "" => format!("In a browser window, {}.", ago(c.at, now())),
            version => format!("Version {version}, {}.", ago(c.at, now())),
        });
        let checked = checked.unwrap_or_default();
        let folder = match profile.separation(revision, build) {
            Separation::Verified => {
                (ph::CHECK_CIRCLE, p.success, "Folder checked", format!("Seen using its own folder. {checked}"))
            }
            Separation::NeedsReview => (
                ph::ARROWS_CLOCKWISE,
                p.warning,
                "Folder to be checked again",
                format!("The app or the system changed. {checked}"),
            ),
            Separation::Failed => {
                (ph::WARNING, p.warning, "Folder not confirmed", format!("Not seen using its own folder. {checked}"))
            }
            Separation::Unverified => {
                (ph::CIRCLE_DASHED, p.muted, "Folder not checked yet", "That happens when it opens.".into())
            }
        };
        let account = match self.sign_in_of(profile) {
            SignIn::Confirmed => (
                ph::CHECK_CIRCLE,
                p.success,
                "Account confirmed by you",
                "RunApart cannot see which account it is.".to_owned(),
            ),
            SignIn::Pending => {
                (ph::CIRCLE_DASHED, p.muted, "Account not confirmed", "Open it, look at the account and say so.".into())
            }
            SignIn::LookAgain => (
                ph::ARROWS_CLOCKWISE,
                p.warning,
                "Account to be looked at again",
                "Something changed since you confirmed it.".into(),
            ),
            SignIn::WrongWindow => {
                (ph::WARNING, p.warning, "Wrong account reported", "Sign out in its window, then sign in again.".into())
            }
        };
        for (glyph, ink, words, more) in [folder, account] {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(glyph).size(14.0).color(ink));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(Label::new(words).wrap());
                    parts::small(ui, more);
                });
            });
        }
        if !active {
            return;
        }
        let (id, answer) = (profile.id, self.sign_in_of(profile));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding.x = 6.0;
            let link = |ui: &mut Ui, words: &str| parts::quiet(ui, RichText::new(words).color(p.accent_ink)).clicked();
            if answer == SignIn::Confirmed && link(ui, "Check account again") {
                self.actions.push_back(Action::SignedIn(id, SignIn::LookAgain));
            }
            if answer != SignIn::Confirmed {
                // With its window closed nobody can see which account it is.
                if self.is_open(id) {
                    if link(ui, "The account is right") {
                        self.actions.push_back(Action::SignedIn(id, SignIn::Confirmed));
                    }
                } else if link(ui, "Open to check") {
                    self.actions.push_back(Action::Open(vec![id]));
                }
            }
            if answer != SignIn::WrongWindow && link(ui, "Wrong account") {
                self.actions.push_back(Action::SignedIn(id, SignIn::WrongWindow));
            }
        });
    }

    /// The same steps as in the menu of the row, in words and always in reach.
    fn steps(&mut self, ui: &mut Ui, profile: &Profile, shown: &Shown, active: bool, title: &str) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let id = profile.id;
        let shortcut = !profile.shortcut.as_ref().is_some_and(|s| s.exists());
        let (open, closed) = (*shown == Shown::Open, *shown == Shown::Closed);
        let mut steps = vec![(true, ph::FOLDER_SIMPLE, "Show folder", false, Action::ShowFolder(id))];
        if active {
            let words = if shortcut { "Create shortcut" } else { "Shortcut exists" };
            steps.push((shortcut, ph::ARROW_SQUARE_OUT, words, false, Action::Shortcut(id)));
            if open {
                steps.push((!self.closing.contains_key(&id), ph::X_CIRCLE, "Close window", false, Action::Close(id)));
            } else {
                steps.push((closed, ph::ARCHIVE, "Put away", false, Action::PutAway(id)));
            }
        }
        if closed || !active {
            steps.push((true, ph::TRASH, "Remove…", true, Action::AskRemove(id)));
        }
        for (on, glyph, words, danger, action) in steps {
            let item = parts::menu_item(ui, on, glyph, words, danger);
            parts::name(&item, Role::Button, &format!("{words} {title}, from its details"));
            if item.clicked() {
                self.actions.push_back(action);
            }
        }
        ui.spacing_mut().item_spacing.y = space::S;
    }
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(space::M);
    parts::divider(ui);
    ui.add_space(space::XS);
    ui.label(theme::text(title, egui::TextStyle::Heading));
}
