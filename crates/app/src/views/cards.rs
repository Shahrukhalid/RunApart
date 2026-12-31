//! The cards. One for each app: its icon, how many new copies, and the copies there are. They stand
//! behind the card as sheets of a stack, and a higher number lets more of them rise. And one for
//! each profile.

use crate::symbols as ph;
use eframe::egui::{
    self, Align, Align2, Color32, Label, Layout, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use runapart_core::adapter;
use runapart_core::model::Profile;

use super::home::Entry;
use super::list::state_dot;
use super::{look, short_name, title_of};
use crate::app::{Action, App, MOST_COPIES, Order, Shown};
use crate::glass;
use crate::parts;
use crate::theme::{self, colors};

/// How many cards fit beside each other, and how wide each is then.
fn columns(width: f32) -> (usize, f32) {
    let gap = theme::GAP;
    let many = (((width + gap) / (theme::CARD + gap)) as usize).clamp(1, 5);
    (many, ((width - gap * (many - 1) as f32) / many as f32).floor())
}

/// The sheets behind a card. `there` are copies that exist, `new` are those that a click would make:
/// they come up in the colour of the button that makes them.
fn sheets(ui: &Ui, id: egui::Id, card: Rect, there: usize, new: usize, warm: f32) {
    const MOST: usize = 3;
    let p = colors();
    for n in (0..MOST).rev() {
        let (exists, comes) = (n < there, n >= there && n < there + new);
        let time = ui.style().animation_time * 1.6;
        let up = ui.ctx().animate_bool_with_time(id.with(("sheet", n)), exists || comes, time);
        if up <= 0.0 {
            continue;
        }
        let ink = ui.ctx().animate_bool_with_time(id.with(("ink", n)), comes, time);
        let step = (n + 1) as f32;
        let height = step * (5.0 + 1.2 * warm) * up;
        let side = 10.0 * step;
        let sheet = Rect::from_min_max(
            pos2(card.left() + side, card.top() - height),
            pos2(card.right() - side, card.top() + 30.0),
        );
        // Further back is further from the light.
        let back = p.card.lerp_to_gamma(p.page, 0.22 * step).lerp_to_gamma(p.accent, ink * (1.0 - 0.16 * n as f32));
        let edge = if p.dark { p.rim } else { Color32::from_black_alpha(20) };
        ui.painter().rect(sheet, theme::PANEL_RADIUS - 3, back, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
}

impl App {
    fn grid(
        &mut self,
        ui: &mut Ui,
        count: usize,
        height: f32,
        above: f32,
        mut draw: impl FnMut(&mut Self, &mut Ui, usize, Rect),
    ) {
        let (many, wide) = columns(ui.available_width());
        let mut n = 0;
        while n < count {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), above + height), Sense::hover());
            for column in 0..many.min(count - n) {
                let left = row.left() + column as f32 * (wide + theme::GAP);
                let card = Rect::from_min_size(pos2(left, row.top() + above), vec2(wide, height));
                draw(self, ui, n + column, card);
            }
            n += many;
            ui.add_space((theme::GAP - ui.spacing().item_spacing.y).max(0.0));
        }
    }

    // ---- Apps ----------------------------------------------------------------------------------

    /// Every app that is here, and one card more to add another.
    pub(crate) fn app_cards(&mut self, ui: &mut Ui) {
        let mut apps = self.entries();
        if self.order == Order::Recent {
            let last = |e: &Entry| self.accounts_of(&e.id).iter().filter_map(|p| p.last_opened).max();
            apps.sort_by_key(|e| std::cmp::Reverse(last(e)));
        }
        let above = theme::SHEETS - ui.spacing().item_spacing.y;
        self.grid(ui, apps.len() + 1, theme::APP_CARD, above, |app, ui, n, rect| match apps.get(n) {
            Some(entry) => app.app_card(ui, rect, entry),
            None => app.add_card(ui, rect),
        });
    }

    fn app_card(&mut self, ui: &mut Ui, rect: Rect, entry: &Entry) {
        let p = colors();
        let id = ui.scope_id().with(("app card", &entry.id));
        let response = ui.interact(rect, id, Sense::click());
        // The pointer on a button of the card is still on the card.
        let near = entry.works && ui.rect_contains_pointer(rect) || response.has_focus();
        let warm = ui.ctx().animate_bool_with_time(id.with("near"), near, ui.style().animation_time);
        let known = adapter::get(&entry.id);
        let copies = self.accounts_of(&entry.id);
        let typed = known.map_or(1, |a| self.counts.get(a.id).map_or(1, |t| parts::number_in(t, MOST_COPIES)));
        let coming = if !entry.works {
            0
        } else if typed > 1 {
            typed
        } else {
            usize::from(near)
        };
        let rect = glass::lift(rect, warm);
        sheets(ui, id, rect, copies.len(), coming, warm);
        glass::card(ui.painter(), rect, warm);
        parts::ring(ui, &parts::smaller(&response, 1.0), theme::PANEL_RADIUS);
        let running = copies.iter().filter(|c| self.is_open(c.id)).count();
        let state = match (entry.works, copies.len(), running) {
            (false, ..) if self.installed(&entry.id).is_some() => "Needs review".to_owned(),
            (false, ..) => "Not installed".to_owned(),
            (_, 0, _) => "No copies yet".to_owned(),
            (_, n, 0) => parts::count_copies_short(n),
            (_, n, r) if n == r => format!("{} running", parts::count_copies_short(n)),
            (_, n, r) => format!("{n} copies, {r} running"),
        };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(Role::Button, true, format!("Profiles of {}. {state}", entry.name))
        });
        parts::tag(&response, format!("card.{}", entry.id));
        if response.clicked() {
            self.actions.push_back(Action::ShowApp(Some(entry.id.clone())));
        }

        let inner = rect.shrink(16.0);
        let art = self.art_of(&entry.id);
        let icon = Rect::from_min_size(inner.min - vec2(2.0, 2.0), vec2(54.0, 54.0));
        if entry.works {
            glass::under_icon(ui.painter(), icon, self.tone_of(&entry.id), warm);
        }
        parts::paint_app_icon(ui, icon, art, &entry.name);
        let people = Rect::from_min_max(pos2(icon.right() + 8.0, inner.top()), pos2(inner.right(), inner.top() + 28.0));
        self.people(ui, people, entry, &copies);

        let words =
            Rect::from_min_max(pos2(inner.left(), icon.bottom() + 9.0), pos2(inner.right(), icon.bottom() + 51.0));
        parts::inside(ui, words, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 1.0);
            ui.horizontal(|ui| {
                ui.add(Label::new(theme::text(&entry.name, theme::section())).truncate());
                // Not apps of their own: they come inside, one in each copy.
                let inside = match entry.id.as_str() {
                    "claude-desktop" => "with Claude Code",
                    "chatgpt-desktop" => "with Codex",
                    _ => return,
                };
                ui.add(Label::new(RichText::new(inside).small().color(p.muted)).truncate());
            });
            ui.add(Label::new(RichText::new(&state).size(12.5).color(p.muted)).truncate());
        });

        // One control: how many, and the step itself.
        let line = Rect::from_min_max(pos2(inner.left() - 4.0, inner.bottom() - 32.0), inner.max + vec2(4.0, 4.0));
        ui.painter().rect_filled(line, theme::CONTROL_RADIUS + 2, p.well);
        parts::inside(ui, line.shrink(2.0), Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let height = ui.available_height();
            let Some(known) = known else { return };
            if !entry.works {
                let here = self.installed(&entry.id).is_some();
                let label = if here { "What is wrong?" } else { "Get the official app" };
                let near = ui.ctx().animate_bool(id.with("over"), ui.rect_contains_pointer(rect));
                let get = parts::stepping(ui, true, label, vec2(ui.available_width(), height), near);
                parts::name(&get, Role::Button, &format!("{label} {}", entry.name));
                parts::tag(&get, format!("card.fix.{}", entry.id));
                if get.clicked() {
                    let show = Action::ShowApp(Some(entry.id.clone()));
                    self.actions.push_back(if here { show } else { Action::OpenLink(known.get_it()) });
                }
                return;
            }
            let creating = self.is_creating(known.id);
            let text = self.counts.entry(known.id).or_insert_with(|| "1".into());
            let mut go = parts::number_box(ui, text, MOST_COPIES, &format!("Copies of {}", known.name), 62.0);
            let count = parts::number_in(text, MOST_COPIES);
            let label = match count {
                _ if creating => "Making…".to_owned(),
                1 => "New copy".to_owned(),
                n => format!("{n} new copies"),
            };
            let button = parts::stepping(ui, !creating, &label, vec2(ui.available_width(), height), warm);
            parts::name(&button, Role::Button, &format!("Open {} of {}", label.to_lowercase(), known.name));
            parts::tag(&button, format!("new.{}", known.id));
            go |= button.clicked();
            if go && !creating {
                self.actions.push_back(Action::New(known.id));
            }
        });
    }

    /// The copies of an app as their marks, one over the other. A click opens one, or brings it
    /// forward.
    fn people(&mut self, ui: &mut Ui, rect: Rect, entry: &Entry, copies: &[Profile]) {
        const SIZE: f32 = 26.0;
        const STEP: f32 = 23.0;
        let p = colors();
        let room = (((rect.width() - SIZE) / STEP) as usize + 1).clamp(1, 5);
        let most = if copies.len() > room { room - 1 } else { copies.len() };
        let places = most + usize::from(most < copies.len());
        let place = |n: usize| {
            let left = rect.right() - SIZE - STEP * (places - 1 - n) as f32;
            Rect::from_min_size(pos2(left, rect.top()), vec2(SIZE, SIZE))
        };
        let mut drawn = Vec::new();
        for (n, copy) in copies[..most].iter().enumerate() {
            let shown = self.shown(copy.id);
            let response = ui.interact(place(n), ui.scope_id().with(("mark", copy.id)), Sense::click());
            let dot = match shown {
                Shown::Open => Some(p.success),
                Shown::Opening => Some(p.focus),
                Shown::Unknown(_) => Some(p.warning),
                _ if self.needs_attention(copy) => Some(p.warning),
                _ => None,
            };
            let word = if shown == Shown::Open { "Show" } else { "Open" };
            let title = title_of(copy);
            response
                .widget_info(|| egui::WidgetInfo::labeled(Role::Button, entry.works, format!("{word} {title} now")));
            parts::tag(&response, format!("mark.{}", copy.id));
            if response.clicked() && entry.works {
                self.actions.push_back(Action::Open(vec![copy.id]));
            }
            let words = format!("{word} {}. {}", copy.label, self.state_word(copy, &shown));
            drawn.push((response.clone(), look(copy), dot));
            response.on_hover_text(words);
        }
        if most < copies.len() {
            let more = place(most);
            ui.painter().circle_filled(more.center(), SIZE / 2.0 + 2.0, p.card);
            ui.painter().circle_filled(more.center(), SIZE / 2.0, p.well);
            let font = theme::font(11.0, theme::semibold());
            let words = format!("+{}", copies.len() - most);
            ui.painter().text(more.center() + vec2(1.5, 0.0), Align2::CENTER_CENTER, words, font, p.muted);
        }
        // From the last to the first, so each covers the one after it and its dot stays free.
        for (response, look, dot) in drawn.iter().rev() {
            let mark = response.rect.translate(vec2(0.0, -1.5 * glass::warmth(ui, response)));
            ui.painter().circle_filled(mark.center(), SIZE / 2.0 + 2.0, p.card);
            parts::paint_mark(ui, mark, look);
            if let Some(dot) = dot {
                ui.painter().circle(mark.right_bottom() - vec2(4.0, 3.0), 5.0, *dot, Stroke::new(2.0, p.card));
            }
            parts::ring(ui, response, 13);
        }
    }

    /// An empty place in the row, for the next app.
    fn add_card(&mut self, ui: &mut Ui, rect: Rect) {
        let p = colors();
        let response = ui.interact(rect, ui.scope_id().with("add card"), Sense::click());
        let warm = glass::warmth(ui, &response);
        let edge = Stroke::new(1.2, p.control.gamma_multiply(0.45 + 0.55 * warm));
        ui.painter().rect_filled(rect, theme::PANEL_RADIUS, p.hover.gamma_multiply(warm));
        dashed(ui, rect.shrink(0.6), f32::from(theme::PANEL_RADIUS), edge);
        let middle = rect.center();
        let font = theme::font(22.0, egui::FontFamily::Proportional);
        ui.painter().text(middle - vec2(0.0, 15.0), Align2::CENTER_CENTER, ph::PLUS, font, p.ink);
        let font = theme::font(13.5, theme::semibold());
        ui.painter().text(middle + vec2(0.0, 11.0), Align2::CENTER_CENTER, "Add app", font, p.ink);
        let font = theme::font(12.0, egui::FontFamily::Proportional);
        let words = "DeepSeek, Grok, Kimi and more";
        ui.painter().text(middle + vec2(0.0, 30.0), Align2::CENTER_CENTER, words, font, p.muted);
        parts::ring(ui, &parts::smaller(&response, 1.0), theme::PANEL_RADIUS);
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, "Add another app"));
        parts::tag(&response, "card.add");
        if response.clicked() {
            self.actions.push_back(Action::AskApps);
        }
    }

    // ---- Profiles ------------------------------------------------------------------------------

    pub(crate) fn profile_cards(&mut self, ui: &mut Ui, list: &[Profile]) {
        self.grid(ui, list.len(), theme::PROFILE_CARD, 0.0, |app, ui, n, rect| app.profile_card(ui, rect, &list[n]));
    }

    fn profile_card(&mut self, ui: &mut Ui, rect: Rect, profile: &Profile) {
        let p = colors();
        let title = title_of(profile);
        let shown = self.shown(profile.id);
        let id = ui.scope_id().with(("profile card", profile.id));
        let response = ui.interact(rect, id, Sense::click());
        let near = ui.rect_contains_pointer(rect) || response.has_focus();
        let warm = ui.ctx().animate_bool_with_time(id.with("near"), near, ui.style().animation_time);
        let rect = glass::lift(rect, warm);
        glass::card(ui.painter(), rect, warm);
        if self.is_chosen(profile.id) {
            let edge = Stroke::new(2.0, p.accent_ink);
            ui.painter().rect_stroke(rect, theme::PANEL_RADIUS, edge, StrokeKind::Inside);
        }
        self.choose(ui, rect.shrink(1.0), &response, profile, &title);

        let inner = rect.shrink(16.0);
        let mark = Rect::from_min_size(inner.min, vec2(42.0, 42.0));
        parts::paint_mark(ui, mark, &look(profile));
        // Which app it is, in the corner of its mark.
        let art = self.art_of(&profile.app);
        let badge = Rect::from_center_size(mark.right_bottom() - vec2(4.0, 4.0), vec2(20.0, 20.0));
        ui.painter().rect_filled(badge.expand(2.0), 7, p.card);
        parts::paint_app_icon(ui, badge, art, short_name(profile));
        let known = adapter::get(&profile.app).is_some();
        let words = Rect::from_min_max(
            pos2(mark.right() + 13.0, mark.top() + 2.0),
            pos2(inner.right() - if known { 24.0 } else { 0.0 }, inner.top() + 44.0),
        );
        parts::inside(ui, words, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(Label::new(theme::text(&profile.label, theme::identity())).truncate()).on_hover_text(&profile.label);
            let app = short_name(profile);
            let words = self.remark(profile, &shown).unwrap_or_else(|| app.to_owned());
            ui.add(Label::new(RichText::new(&words).small().color(p.muted)).truncate()).on_hover_text(words);
        });
        if known {
            let place = Rect::from_min_size(pos2(inner.right() - 22.0, inner.top() - 4.0), vec2(28.0, 28.0));
            parts::inside(ui, place, Layout::top_down(Align::Min), |ui| self.more_button(ui, &title, profile, &shown));
        }
        let line = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 30.0), inner.max + vec2(2.0, 2.0));
        parts::inside(ui, line, Layout::right_to_left(Align::Center), |ui| {
            if known {
                self.open_button(ui, profile, &shown, &title, vec2(72.0, 32.0), warm);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                state_dot(ui, &shown);
                ui.add(Label::new(self.state_word(profile, &shown)).truncate());
            });
        });
    }
}

/// A line of dashes around a place, also around its corners.
fn dashed(ui: &Ui, rect: Rect, radius: f32, stroke: Stroke) {
    let corner = |center: egui::Pos2, from: f32| {
        (0..=8).map(move |n| {
            let a = (from + 90.0 * n as f32 / 8.0).to_radians();
            center + radius * vec2(a.cos(), a.sin())
        })
    };
    let inner = rect.shrink(radius);
    let mut points: Vec<egui::Pos2> = corner(inner.left_top(), 180.0)
        .chain(corner(inner.right_top(), 270.0))
        .chain(corner(inner.right_bottom(), 0.0))
        .chain(corner(inner.left_bottom(), 90.0))
        .collect();
    points.push(points[0]);
    ui.painter().extend(egui::Shape::dashed_line(&points, stroke, 5.0, 4.0));
}
