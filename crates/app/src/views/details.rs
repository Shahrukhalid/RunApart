use eframe::egui::{self, Align, Frame, Id, Layout, Margin, Panel, RichText, ScrollArea, Sense, Stroke, Ui, vec2};
use egui_phosphor::regular as ph;
use runapart_core::adapter::{self, AREAS, Adapter, Boundary};
use runapart_core::engine::Readiness;
use runapart_core::model::{Profile, Route, RouteKind, SignIn, date_text};
use runapart_core::process::RunState;

use super::profiles::look;
use crate::app::{Action, App, checkable, padded, route_words};
use crate::parts::{self, Tone};
use crate::row::{RowAction, Status};
use crate::theme::{self, palette, space};

impl App {
    pub(crate) fn details_panel(&mut self, ui: &mut Ui, open: bool) {
        let p = palette(ui);
        let mut open = open;
        Panel::right("details")
            .exact_size(theme::DETAILS)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.panel))
            .show_collapsible(ui, &mut open, |ui| {
                let left = ui.max_rect().left() + 0.5;
                ui.painter().vline(left, ui.clip_rect().y_range(), Stroke::new(1.0, p.divider));
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    Frame::new().inner_margin(Margin { left: 20, right: 20, top: 14, bottom: 24 }).show(ui, |ui| {
                        self.details_content(ui);
                    });
                });
            });
    }

    pub(crate) fn details_page(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.add_space(space::S);
            padded(ui, 720.0, |ui| {
                let back = parts::quiet(ui, format!("{}  Profiles", ph::ARROW_LEFT));
                parts::name(&back, egui::Role::Button, "Back to profiles");
                if back.clicked() {
                    self.actions.push_back(Action::Details(false));
                }
                ui.add_space(space::S);
                self.details_content(ui);
            });
        });
    }

    fn details_content(&mut self, ui: &mut Ui) {
        let Some(profile) = self.selected.and_then(|id| self.profile(id)).cloned() else { return };
        let id = profile.id;
        let app = self.app_name(&profile);
        let view = self.row_view(&profile);
        let p = palette(ui);

        ui.horizontal(|ui| {
            parts::mark(ui, &look(&profile), 44.0);
            ui.add_space(space::XS);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(2.0);
                ui.add(egui::Label::new(theme::text(&profile.label, egui::TextStyle::Heading).size(18.0)).wrap());
                parts::small(ui, route_words(&app, &profile));
            });
        });
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            // Showing details is pointless here, so the button says what else can be done.
            let shown =
                matches!(view.action, RowAction::ShowDetails | RowAction::ViewLimitation | RowAction::ReviewProblem);
            if !shown {
                let button = parts::primary(ui, view.action != RowAction::Opening, view.action.label());
                parts::name(&button, egui::Role::Button, &format!("{} {app}, {}", view.action.label(), profile.label));
                if button.clicked() {
                    self.actions.push_back(Action::Activate(id));
                }
            }
            if parts::sized(ui, true, "Rename", vec2(0.0, 36.0)).clicked() {
                self.actions.push_back(Action::Rename(id));
            }
            if view.status == Status::Closed && parts::sized(ui, true, "Archive", vec2(0.0, 36.0)).clicked() {
                self.actions.push_back(Action::Archive(id));
            }
        });

        if let Some(problem) = self.problems.get(&id).cloned() {
            parts::note(ui, Tone::Bad, &problem);
        }
        if let Some(RunState::Unknown(why)) = self.states.get(&id) {
            parts::note(ui, Tone::Warn, why);
        }
        let Some(adapter) = adapter::get(profile.route.adapter()) else {
            parts::note(
                ui,
                Tone::Bad,
                "This profile uses a launch method that this version of RunApart does not have.",
            );
            return;
        };
        let readiness = self.snap.as_ref().and_then(|s| s.readiness.get(adapter.id)).cloned();
        if let Some(Readiness::Held(why) | Readiness::NeedsCheck { previous: Some(why) }) = &readiness {
            let text = match &readiness {
                Some(Readiness::Held(_)) => why.clone(),
                _ => format!(
                    "{} was updated since version {why} was checked. Check it again before opening.",
                    adapter.name
                ),
            };
            parts::note(ui, Tone::Warn, &text);
        }

        ui.add_space(space::M);
        self.facts(ui, &profile, adapter, readiness.as_ref());
        section(ui, "What stays separate?");
        separation(ui, adapter, "details");
        section(ui, "Troubleshoot");
        parts::muted(
            ui,
            match adapter.route {
                RouteKind::Terminal => {
                    "If the wrong account appears, sign out in the tool while this profile is in use, then sign in again."
                }
                RouteKind::Web => {
                    "If the wrong account appears, sign out inside this profile's window. Other profiles stay signed in."
                }
                RouteKind::Desktop => {
                    "If the wrong account appears, close every window of the app, open only this profile and sign in again."
                }
            },
        );
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add_space(space::XS);
        let mut chosen = None;
        // Out by the padding of a menu line, so its icon lines up with the text above.
        let out = Margin { left: -12, right: -12, top: 0, bottom: 0 };
        Frame::new().outer_margin(out).show(ui, |ui| {
            let mut item = |ui: &mut Ui, glyph: &str, label: &str, action: Action| {
                if parts::menu_item(ui, true, glyph, label, false).clicked() {
                    chosen = Some(action);
                }
            };
            if adapter.route != RouteKind::Terminal {
                item(ui, ph::SIGN_IN, "Sign-in help", Action::Guide(vec![id]));
            }
            if checkable(adapter.id) {
                let action = Action::AskCheck { adapter: adapter.id.to_owned(), open_after: None };
                item(ui, ph::SHIELD_CHECK, "Run the check again", action);
            }
            if adapter.route != RouteKind::Terminal && profile.shortcut.as_ref().is_none_or(|s| !s.exists()) {
                item(ui, ph::ARROW_SQUARE_OUT, "Create shortcut", Action::Shortcut(id));
            }
            item(ui, ph::COPY, "Copy support summary", Action::CopyReport);
        });
        self.actions.extend(chosen);
        ui.add_space(space::S);
        ui.hyperlink_to(RichText::new("Where this information comes from").small().color(p.accent), adapter.source)
            .on_hover_text(adapter.source);
    }

    fn facts(&self, ui: &mut Ui, profile: &Profile, adapter: &Adapter, readiness: Option<&Readiness>) {
        let mut rows: Vec<(&str, String)> = Vec::new();
        if let Route::Web { url, .. } = &profile.route {
            rows.push(("Address", url.trim_start_matches("https://").trim_end_matches('/').to_owned()));
        }
        match readiness {
            Some(Readiness::Ready(e)) => {
                rows.push(("Version", format!("{} {}", adapter.name, e.app_version)));
                rows.push(("Checked", format!("{}. {}", date_text(e.at), e.method.label())));
            }
            Some(Readiness::Failed(e)) => {
                rows.push(("Version", format!("{} {}", adapter.name, e.app_version)));
                rows.push(("Check failed", format!("{}. {}", date_text(e.at), e.detail)));
            }
            Some(other) if !matches!(other, Readiness::Held(_)) => rows.push(("Check", other.summary())),
            _ => {}
        }
        let sign_in = match profile.sign_in {
            SignIn::Confirmed => "You confirmed it. RunApart does not read the account.",
            SignIn::NotConfirmed => "Not confirmed yet",
            SignIn::WrongWindow => "You reported that it arrived in another window",
        };
        rows.push(("Sign-in", sign_in.to_owned()));
        if let Some(at) = profile.last_opened {
            rows.push(("Last opened", date_text(at)));
        }
        let p = palette(ui);
        ui.spacing_mut().item_spacing.y = 6.0;
        for (name, value) in rows {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().interact_size.y = 18.0;
                ui.allocate_ui_with_layout(vec2(88.0, 18.0), Layout::left_to_right(Align::TOP), |ui| {
                    ui.set_min_width(88.0);
                    ui.label(RichText::new(name).small().color(p.muted));
                });
                ui.vertical(|ui| ui.add(egui::Label::new(RichText::new(value).small().color(p.ink)).wrap()));
            });
        }
        ui.spacing_mut().item_spacing.y = space::S;
    }
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(space::L);
    parts::divider(ui);
    ui.add_space(space::S);
    parts::heading(ui, title);
}

/// Every area with its state in words. The reason opens below it.
pub(crate) fn separation(ui: &mut Ui, adapter: &Adapter, salt: &str) {
    let p = palette(ui);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (area, (boundary, why)) in AREAS.iter().zip(adapter.boundaries) {
            let (glyph, tint) = match boundary {
                Boundary::Separate => (ph::CHECK, p.success),
                Boundary::Shared => (ph::ARROWS_MERGE, p.warning),
                Boundary::Unknown => (ph::QUESTION, p.muted),
                Boundary::NotApplicable => (ph::MINUS, p.muted),
            };
            let id = Id::unique(("area", salt, adapter.id, *area));
            let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(rect.expand2(vec2(8.0, 0.0)), 6, p.hover);
            }
            parts::ring(ui, &response, 6);
            if response.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(id, open));
            }
            response.widget_info(|| {
                let role = egui::Role::Button;
                egui::WidgetInfo::selected(role, true, open, format!("{area}: {}. {why}", boundary.label()))
            });
            let font = |size| theme::font(size, egui::FontFamily::Proportional);
            let painter = ui.painter();
            painter.text(rect.left_center(), egui::Align2::LEFT_CENTER, *area, font(14.0), p.ink);
            let caret = if open { ph::CARET_UP } else { ph::CARET_DOWN };
            painter.text(rect.right_center(), egui::Align2::RIGHT_CENTER, caret, font(12.0), p.muted);
            let state = painter.text(
                rect.right_center() - vec2(20.0, 0.0),
                egui::Align2::RIGHT_CENTER,
                boundary.label(),
                font(13.0),
                tint,
            );
            painter.text(state.left_center() - vec2(6.0, 0.0), egui::Align2::RIGHT_CENTER, glyph, font(14.0), tint);
            if open {
                parts::small(ui, why);
                ui.add_space(space::S);
            }
        }
    });
}
