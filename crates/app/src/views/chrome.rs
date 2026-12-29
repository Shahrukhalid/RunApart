//! The frame around every page: sidebar, toolbar and the footer of the setup pages.

use eframe::egui::{
    self, Align, Align2, Color32, Frame, Key, Layout, Margin, Panel, RichText, Role, Sense, Stroke, TextEdit,
    TextStyle, Ui, WidgetInfo, vec2,
};
use egui_phosphor::regular as ph;

use crate::app::{Action, AddFilter, App, Page};
use crate::parts;
use crate::theme::{self, palette, space};

impl App {
    pub(crate) fn side_bar(&mut self, ui: &mut Ui, wide: bool) {
        let p = palette(ui);
        Panel::left("side")
            .exact_size(if wide { theme::SIDEBAR } else { theme::RAIL })
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.canvas).inner_margin(Margin::symmetric(10, 12)))
            .show(ui, |ui| {
                let edge = ui.max_rect().right() + 9.5;
                ui.painter().vline(edge, ui.clip_rect().y_range(), Stroke::new(1.0, p.divider));
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.set_height(32.0);
                    ui.add_space(if wide { 8.0 } else { 6.0 });
                    crate::icon::draw(ui, 26.0);
                    if wide {
                        ui.add_space(2.0);
                        ui.label(theme::text("RunApart", theme::identity()).size(16.0));
                    }
                });
                ui.add_space(space::M);
                for (page, glyph, label) in [
                    (Page::Profiles, ph::STACK, "Profiles"),
                    (Page::Workspaces, ph::SQUARES_FOUR, "Workspaces"),
                    (Page::Compatibility, ph::SHIELD_CHECK, "Compatibility"),
                ] {
                    self.nav_item(ui, wide, page, glyph, label);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    self.nav_item(ui, wide, Page::Settings, ph::GEAR_SIX, "Settings");
                });
            });
    }

    fn nav_item(&mut self, ui: &mut Ui, wide: bool, page: Page, glyph: &str, label: &str) {
        let p = palette(ui);
        let here = page
            == match self.page {
                Page::Add | Page::Review | Page::SignIn => Page::Profiles,
                Page::EditWorkspace => Page::Workspaces,
                other => other,
            };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
        let fill = if here {
            p.selected
        } else if response.hovered() {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, theme::CONTROL_RADIUS, fill);
        let (ink, soft) = if here { (p.ink, p.accent) } else { (p.ink, p.muted) };
        let icon = theme::font(19.0, egui::FontFamily::Proportional);
        if wide {
            ui.painter().text(rect.left_center() + vec2(21.0, 0.0), Align2::CENTER_CENTER, glyph, icon, soft);
            let family = if here { theme::semibold() } else { egui::FontFamily::Proportional };
            ui.painter().text(
                rect.left_center() + vec2(40.0, 0.0),
                Align2::LEFT_CENTER,
                label,
                theme::font(14.0, family),
                ink,
            );
        } else {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, icon, soft);
        }
        parts::ring(ui, &response, theme::CONTROL_RADIUS);
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, here, label));
        parts::chosen(&response, here);
        let response = if wide { response } else { response.on_hover_text(label) };
        if response.clicked() {
            self.actions.push_back(Action::Go(page));
        }
    }

    pub(crate) fn toolbar(&mut self, ui: &mut Ui) {
        let p = palette(ui);
        Panel::top("toolbar")
            .exact_size(theme::TOOLBAR)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(24, 10)))
            .show(ui, |ui| {
                let mut rect = ui.max_rect();
                rect.set_width(rect.width().min(theme::WIDEST));
                parts::inside(ui, rect, Layout::left_to_right(Align::Center), |ui| {
                    let back = match self.page {
                        Page::Add | Page::SignIn => Some(Page::Profiles),
                        Page::Review => Some(Page::Add),
                        Page::EditWorkspace => Some(Page::Workspaces),
                        _ => None,
                    };
                    if let Some(page) = back
                        && parts::icon_button(ui, ph::ARROW_LEFT, "Back").clicked()
                    {
                        // Setup input is kept, so Back never loses work.
                        self.page = page;
                    }
                    let title = match self.page {
                        Page::Profiles => "Profiles",
                        Page::Add => "Add app or website",
                        Page::Review => "New profiles",
                        Page::SignIn => "Sign in",
                        Page::Workspaces => "Workspaces",
                        Page::EditWorkspace if self.workspace.id.is_some() => "Edit workspace",
                        Page::EditWorkspace => "New workspace",
                        Page::Compatibility => "Compatibility",
                        Page::Settings => "Settings",
                    };
                    ui.label(theme::text(title, theme::title()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.toolbar_end(ui));
                });
            });
    }

    fn toolbar_end(&mut self, ui: &mut Ui) {
        match self.page {
            Page::Profiles => {
                let has_any =
                    self.snap.as_ref().is_some_and(|s| s.metadata.profiles.iter().any(|p| p.archived_at.is_none()));
                if !has_any {
                    return;
                }
                let tip = format!("Add app ({})", parts::keys(ui, "N"));
                if parts::primary(ui, true, &format!("{}  Add app", ph::PLUS)).on_hover_text(tip).clicked() {
                    self.actions.push_back(Action::Add(AddFilter::All));
                }
                if self.selected.is_some() {
                    let label = if self.details { "Hide details" } else { "Show details" };
                    if parts::icon_button(ui, ph::INFO, label).clicked() {
                        self.actions.push_back(Action::Details(!self.details));
                    }
                }
                let width = (ui.available_width() - 8.0).clamp(96.0, 280.0);
                let mut query = std::mem::take(&mut self.query);
                let field = self.search_field(ui, &mut query, "Search profiles", width);
                self.query = query;
                if field.has_focus() || field.lost_focus() {
                    // Moves into the list. It never opens anything from here.
                    let into = ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::Enter));
                    if into && let Some(first) = self.visible_profiles().first() {
                        self.selected = Some(*first);
                        self.focus_row = true;
                    }
                }
            }
            Page::Workspaces if self.snap.as_ref().is_some_and(|s| !s.metadata.workspaces.is_empty()) => {
                if parts::primary(ui, true, &format!("{}  New workspace", ph::PLUS)).clicked() {
                    self.actions.push_back(Action::EditWorkspace(None));
                }
            }
            Page::Compatibility => {
                let width = (ui.available_width() - 8.0).clamp(96.0, 280.0);
                let mut query = std::mem::take(&mut self.catalog_query);
                self.search_field(ui, &mut query, "Search apps and tools", width);
                self.catalog_query = query;
            }
            _ => {}
        }
    }

    pub(crate) fn search_field(&mut self, ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> egui::Response {
        let p = palette(ui);
        let hint_keys = parts::keys(ui, "K");
        let field = ui.add(
            TextEdit::singleline(text)
                .hint_text(RichText::new(hint).color(p.muted))
                .prefix(RichText::new(ph::MAGNIFYING_GLASS).color(p.muted))
                .desired_width(width)
                .margin(Margin::symmetric(10, 8)),
        );
        parts::name(&field, Role::SearchInput, hint);
        if text.is_empty() && width > 200.0 {
            let at = field.rect.right_center() - vec2(12.0, 0.0);
            ui.painter().text(at, Align2::RIGHT_CENTER, hint_keys, TextStyle::Small.resolve(ui.style()), p.muted);
        }
        if std::mem::take(&mut self.focus_search) {
            field.request_focus();
        }
        field
    }

    pub(crate) fn footer_height(&self) -> f32 {
        if matches!(self.page, Page::Review | Page::EditWorkspace) { 65.0 } else { 0.0 }
    }

    /// Setup pages keep their main button in view, however long the page is.
    pub(crate) fn page_footer(&mut self, ui: &mut Ui) {
        if self.footer_height() == 0.0 {
            return;
        }
        let p = palette(ui);
        Panel::bottom("footer")
            .exact_size(self.footer_height())
            .show_separator_line(false)
            .frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(24, 14)))
            .show(ui, |ui| {
                let line = ui.max_rect().top() - 13.5;
                ui.painter().hline(ui.max_rect().x_range().expand(24.0), line, Stroke::new(1.0, p.divider));
                let mut rect = ui.max_rect();
                rect.set_width(rect.width().min(self.page_width()));
                parts::inside(ui, rect, Layout::right_to_left(Align::Center), |ui| {
                    if self.page == Page::Review {
                        self.review_footer(ui);
                    } else {
                        self.workspace_footer(ui);
                    }
                });
            });
    }
}

/// A calm message in the middle of an otherwise empty page.
pub(crate) fn centered<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let side = ((ui.available_width() - width) / 2.0).max(0.0);
    Frame::new()
        .inner_margin(Margin { left: side as i8, right: 0, top: 0, bottom: 0 })
        .show(ui, |ui| {
            ui.set_width(width.min(ui.available_width()));
            add(ui)
        })
        .inner
}

/// A full-width row that acts as one button. Its contents are drawn by the caller.
pub(crate) fn choice_row(ui: &mut Ui, height: f32, label: &str, paint: impl FnOnce(&mut Ui)) -> egui::Response {
    let p = palette(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, theme::CONTROL_RADIUS, p.hover);
    }
    parts::ring(ui, &response, theme::CONTROL_RADIUS);
    parts::inside(ui, rect.shrink2(vec2(12.0, 4.0)), Layout::left_to_right(Align::Center), paint);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response
}
