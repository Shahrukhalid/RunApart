//! The menus at the top of the window. A Mac has them at the top of the screen instead.

use crate::symbols as ph;
use eframe::egui::containers::menu::SubMenu;
use eframe::egui::{self, Align, Align2, Key, Layout, Modifiers, Popup, Rect, Role, Sense, Ui, pos2, vec2};

use crate::app::App;
use crate::menu::{Item, Step};
use crate::parts;
use crate::theme::{self, colors};

impl App {
    pub(crate) fn menu_bar(&mut self, ui: &mut Ui, rect: Rect) {
        let menus = self.menus();
        let mut chosen = None;
        parts::inside(ui, rect.shrink2(vec2(6.0, 2.0)), Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            let titles: Vec<_> = menus.iter().map(|m| title(ui, m.name)).collect();
            let places: Vec<_> = titles.iter().map(Popup::default_response_id).collect();
            let open = places.iter().position(|id| Popup::is_id_open(ui.ctx(), *id));
            // With Alt and the first letter, as everywhere on Windows, and F10 for the first one.
            let mut next = ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::F10) {
                    return Some(0);
                }
                let letters =
                    [("File", Key::F), ("Profile", Key::P), ("View", Key::V), ("Apps", Key::A), ("Help", Key::H)];
                let mut pressed = letters.into_iter().filter(|(_, key)| i.consume_key(Modifiers::ALT, *key));
                pressed.next().and_then(|(name, _)| menus.iter().position(|m| m.name == name))
            });
            if let Some(open) = open {
                // One is open, so its neighbours open as soon as the pointer or an arrow key is on them.
                let over = titles.iter().position(|t| t.contains_pointer());
                let (left, right) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
                let count = titles.len();
                next = next.or(over.filter(|n| *n != open));
                if left || right {
                    next = Some((open + if right { 1 } else { count - 1 }) % count);
                }
            }
            if let Some(next) = next {
                Popup::open_id(ui.ctx(), places[next]);
                // A menu needs a second look to know its size before it can be seen.
                ui.ctx().request_repaint();
            }
            for (menu, title) in menus.iter().zip(&titles) {
                Popup::menu(title).gap(4.0).accessible_name(menu.name).show(|ui| {
                    ui.set_width(218.0);
                    lines(ui, &menu.items, &mut chosen);
                });
            }
        });
        if let Some(step) = chosen {
            self.actions.push_back(step.action);
        }
    }

    /// The keys of the menus. On a Mac the system does it.
    pub(crate) fn menu_keys(&mut self, ctx: &egui::Context) {
        if self.has_system_menus() {
            return;
        }
        let menus = self.menus();
        for step in menus.iter().flat_map(|m| crate::menu::steps(&m.items)) {
            if step.works && step.keys.is_some_and(|keys| ctx.input_mut(|i| i.consume_shortcut(&keys))) {
                self.actions.push_back(step.action.clone());
            }
        }
    }
}

fn title(ui: &mut Ui, name: &str) -> egui::Response {
    let p = colors();
    let font = theme::font(12.0, egui::FontFamily::Proportional);
    let words = ui.painter().layout_no_wrap(name.to_owned(), font, p.ink);
    let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + 14.0, ui.available_height()), Sense::click());
    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
    let warm = crate::glass::warmth(ui, &response);
    let ground = if open { p.selected } else { p.hover.gamma_multiply(warm) };
    ui.painter().rect_filled(rect, 5, ground);
    ui.painter().galley(rect.center() - words.size() / 2.0, words, p.ink);
    parts::ring(ui, &parts::smaller(&response, 2.0), 5);
    response.widget_info(|| egui::WidgetInfo::selected(Role::MenuItem, true, open, name));
    parts::tag(&response, format!("menu.{}", name.to_lowercase()));
    response
}

fn lines(ui: &mut Ui, items: &[Item], chosen: &mut Option<Step>) {
    ui.spacing_mut().item_spacing.y = 1.0;
    for item in items {
        match item {
            Item::Line => parts::menu_line(ui),
            Item::Words(words) => {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
                let place = Rect::from_min_max(pos2(rect.left() + 25.0, rect.top()), rect.max);
                parts::inside(ui, place, Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(words).small().color(colors().muted)).truncate());
                });
            }
            Item::More(words, more) => {
                let response = line(ui, words, None, "", true, true);
                parts::tag(&response, format!("menu.more.{}", words.to_lowercase().replace(' ', "-")));
                SubMenu::new().show(ui, &response, |ui| {
                    ui.set_width(150.0);
                    lines(ui, more, chosen);
                });
            }
            Item::Do(step) => {
                let keys = step.keys.map(|k| ui.ctx().format_shortcut(&k)).unwrap_or_default();
                // As they are printed on the keys.
                let keys = keys.replace("Comma", ",").replace("Equals", "+").replace("Minus", "-");
                let response = line(ui, &step.words, step.on, &keys, step.works, false);
                parts::tag(&response, step.tag.clone());
                if response.clicked() {
                    *chosen = Some(step.clone());
                    ui.close();
                }
            }
        }
    }
}

/// A line in a menu: a tick when it is on, what it does, and its keys or a sign for more at the end.
fn line(ui: &mut Ui, words: &str, on: Option<bool>, keys: &str, works: bool, more: bool) -> egui::Response {
    let p = colors();
    let sense = if works { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), sense);
    if works && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(rect, 5, p.selected);
    }
    let ink = if works { p.ink } else { p.muted.gamma_multiply(0.6) };
    let font = |size| theme::font(size, egui::FontFamily::Proportional);
    let at = |x: f32| pos2(rect.left() + x, rect.center().y);
    if on == Some(true) {
        ui.painter().text(at(13.0), Align2::CENTER_CENTER, ph::CHECK, font(12.5), p.ink);
    }
    ui.painter().text(at(25.0), Align2::LEFT_CENTER, words, font(12.0), ink);
    let end = pos2(rect.right() - 10.0, rect.center().y);
    let (sign, size) = if more { (ph::CARET_RIGHT, 11.5) } else { (keys, 11.0) };
    ui.painter().text(end, Align2::RIGHT_CENTER, sign, font(size), p.muted);
    response.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(Role::MenuItemRadio, works, on, words),
        None => egui::WidgetInfo::labeled(Role::MenuItem, works, words),
    });
    if !works {
        response.ctx.accesskit_node_builder(response.id, |node| node.set_disabled());
    }
    response
}
