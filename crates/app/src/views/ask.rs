//! A link came from the browser, for example at the end of a sign-in. Only the person knows which
//! window it is for.

use crate::symbols as ph;
use eframe::egui::{self, Align2, Context, Rect, Role, Sense, Ui, pos2, vec2};
use runapart_core::handover::{Link, Receivers};
use runapart_core::model::SignIn;
use uuid::Uuid;

use super::{look, title_of};
use crate::app::{Action, App};
use crate::parts::{self, Tone, dialog, dialog_buttons};
use crate::theme::{self, colors, space};

/// The height of one answer.
const ROW: f32 = 46.0;

pub struct LinkDialog {
    pub link: Link,
    pub who: Receivers,
    pub(crate) fresh: bool,
    /// Nobody is asked, because there is only one it can be for. It shows up if that fails.
    pub(crate) direct: bool,
    /// The request on its way, and to whom.
    pub(crate) working: Option<(u64, Option<Uuid>)>,
    pub failed: Option<String>,
}

impl LinkDialog {
    pub fn new(link: Link, who: Receivers) -> Self {
        Self { link, who, fresh: true, direct: false, working: None, failed: None }
    }

    /// The window that shows only this question, on systems where the program is started for it.
    pub fn window(&self) -> egui::Vec2 {
        let rows = self.who.copies.len() + usize::from(self.who.normal.is_some());
        vec2(410.0, 178.0 + rows.min(6) as f32 * (ROW + 6.0))
    }
}

impl App {
    pub(crate) fn link_dialog(&mut self, ctx: &Context) {
        if !self.is_asked() {
            return;
        }
        let modal = dialog(ctx, "link").show(ctx, |ui| {
            ui.set_width(390.0_f32.min(ctx.content_rect().width() - 80.0));
            self.link_question(ui);
        });
        if modal.should_close() {
            self.forget_link();
        }
    }

    pub(crate) fn is_asked(&self) -> bool {
        self.asked.as_ref().is_some_and(|a| !a.direct || a.failed.is_some())
    }

    /// The whole window is this question.
    pub(crate) fn link_window(&mut self, ui: &mut Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0, colors().popup);
        egui::Frame::new().inner_margin(space::XL as i8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.link_question(ui);
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.forget_link();
        }
    }

    /// One that is on its way cannot be taken back.
    fn forget_link(&mut self) {
        self.asked = self.asked.take().filter(|a| a.working.is_some());
    }

    fn link_question(&mut self, ui: &mut Ui) {
        let Some(mut asked) = self.asked.take() else { return };
        let Some(adapter) = asked.link.adapter() else { return };
        let name = adapter.short_name();
        ui.add(egui::Label::new(theme::text(format!("Which {name} is this for?"), theme::section())).wrap());
        parts::muted(
            ui,
            format!(
                "Your browser sent something to {name}, most likely the end of a sign-in. Choose the window where you started it."
            ),
        );
        ui.add_space(space::S);
        let free = asked.working.is_none();
        let mut answer = None;
        egui::ScrollArea::vertical().id_salt("receivers").max_height(6.0 * (ROW + 6.0)).show(ui, |ui| {
            // Room for the outline of the one that has the keyboard.
            egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 4)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for id in &asked.who.copies {
                    let Some(p) = self.profile(*id).cloned() else { continue };
                    let waits = p.sign_in != SignIn::Confirmed;
                    let state = if waits { "Waiting for its sign-in" } else { "Open" };
                    let row =
                        receiver(ui, free, &title_of(&p), state, |ui, rect| parts::paint_mark(ui, rect, &look(&p)));
                    parts::tag(&row, format!("link.{id}"));
                    if std::mem::take(&mut asked.fresh) {
                        row.request_focus();
                    }
                    if row.clicked() {
                        answer = Some(Some(*id));
                    }
                }
                if let Some(path) = &asked.who.normal {
                    let art = self.art(adapter, Some(path));
                    let row = receiver(ui, free, &format!("My normal {name}"), "Outside RunApart", |ui, rect| {
                        parts::paint_app_icon(ui, rect, art, name);
                    });
                    parts::tag(&row, "link.normal");
                    if row.clicked() {
                        answer = Some(None);
                    }
                }
            });
        });
        if let Some(why) = &asked.failed {
            ui.add_space(space::S);
            parts::note(ui, Tone::Bad, why);
        }
        let mut close = false;
        dialog_buttons(ui, |ui| {
            close = parts::sized(ui, free, "Don't pass it on", vec2(0.0, 26.0)).clicked();
            if !free {
                ui.spinner();
            }
        });
        if !close {
            self.asked = Some(asked);
        }
        if let Some(to) = answer {
            self.actions.push_back(Action::PassOn(to));
        }
    }
}

/// One possible receiver, as wide as the question.
fn receiver(ui: &mut Ui, on: bool, title: &str, state: &str, icon: impl FnOnce(&Ui, Rect)) -> egui::Response {
    let p = colors();
    let sense = if on { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), sense);
    let edge = if response.hovered() && on { p.accent } else { p.control };
    let fill = if response.hovered() && on { p.hover } else { p.button };
    ui.painter().rect(rect, theme::CONTROL_RADIUS, fill, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    icon(ui, Rect::from_center_size(rect.left_center() + vec2(22.0, 0.0), vec2(24.0, 24.0)));
    let words =
        Rect::from_min_max(pos2(rect.left() + 48.0, rect.top() + 6.0), pos2(rect.right() - 40.0, rect.bottom()));
    parts::inside(ui, words, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.add(egui::Label::new(theme::text(title, theme::strong())).truncate());
        parts::small(ui, state);
    });
    let font = theme::font(13.0, egui::FontFamily::Proportional);
    let at = rect.right_center() - vec2(19.0, 0.0);
    ui.painter().text(at, Align2::CENTER_CENTER, ph::ARROW_SQUARE_OUT, font, p.muted);
    parts::ring(ui, &response, theme::CONTROL_RADIUS);
    let spoken = format!("{title}. {state}");
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, on, &spoken));
    parts::name(&response, Role::Button, &spoken);
    response
}
