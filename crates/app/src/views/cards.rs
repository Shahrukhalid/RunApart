//! The cards. One for each app: its icon, how many new copies, and the copies there are. They stand
//! behind the card as sheets of a stack, and a higher number lets more of them rise. And one for
//! each profile.

use crate::symbols as ph;
use eframe::egui::{
    self, Align, Align2, Label, Layout, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use runapart_core::adapter;
use runapart_core::model::Profile;

use super::home::{Entry, Group};
use super::list::state_dot;
use super::{look, short_name, title_of};
use crate::app::{Action, App, MOST_COPIES, Order, Shown};
use crate::glass;
use crate::parts;
use crate::theme::{self, colors, space};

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
        let height = step * (3.2 + 0.8 * warm) * up;
        let side = 8.0 * step;
        let sheet = Rect::from_min_max(
            pos2(card.left() + side, card.top() - height),
            pos2(card.right() - side, card.top() + 20.0),
        );
        // Further back is further from the light.
        let back = p.card.lerp_to_gamma(p.page, 0.22 * step).lerp_to_gamma(p.accent, ink * (0.9 - 0.18 * n as f32));
        let edge = p.rim;
        ui.painter().rect(sheet, theme::PANEL_RADIUS - 2, back, Stroke::new(1.0, edge), StrokeKind::Inside);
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

    /// Every app that copies can be made of: those that are here, and those to get. Websites from
    /// before only where somebody has copies of them. `words` leaves only the ones with that name. At the end one card more to add another.
    pub(crate) fn app_cards(&mut self, ui: &mut Ui, words: &str) {
        let mut apps = self.all_entries();
        apps.retain(|e| e.name.to_lowercase().contains(words));
        if self.order == Order::Recent {
            let last = |e: &Entry| self.accounts_of(&e.id).iter().filter_map(|p| p.last_opened).max();
            apps.sort_by_key(|e| std::cmp::Reverse(last(e)));
        }
        let above = theme::SHEETS - ui.spacing().item_spacing.y;
        let last = words.is_empty();
        for (group, title) in [
            (Group::Desktop, "On this computer"),
            (Group::Web, "Websites from before. Your copies still open, there are no new ones"),
            (Group::Missing, "Not installed yet"),
        ] {
            let these: Vec<&Entry> = apps.iter().filter(|e| e.group == group).collect();
            let more = usize::from(last && group == Group::Desktop);
            if these.len() + more == 0 {
                continue;
            }
            if words.is_empty() {
                parts::small(ui, title);
            }
            self.grid(ui, these.len() + more, theme::APP_CARD, above, |app, ui, n, rect| match these.get(n) {
                Some(entry) => app.app_card(ui, rect, entry),
                None => app.add_card(ui, rect),
            });
            ui.add_space(space::S);
        }
    }

    /// What is open right now. One click shows a window, the X closes it.
    pub(crate) fn running_now(&mut self, ui: &mut Ui) {
        const HEIGHT: f32 = 28.0;
        let running = self.running();
        if running.is_empty() {
            return;
        }
        let p = colors();
        parts::small(ui, "Running now");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for id in &running {
                let Some(copy) = self.profile(*id).cloned() else { continue };
                let (title, closing) = (title_of(&copy), self.closing.contains_key(id));
                let font = theme::font(12.0, theme::semibold());
                let words = if closing { "Closing…".to_owned() } else { title.clone() };
                let mut job = egui::text::LayoutJob::simple_singleline(words, font, p.ink);
                job.wrap = egui::text::TextWrapping::truncate_at_width(150.0);
                let words = ui.painter().layout_job(job);
                let size = vec2(30.0 + words.size().x + 30.0, HEIGHT);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                glass::card(ui.painter(), rect, glass::warmth(ui, &response));
                let art = self.art_of(&copy.app);
                let icon = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(18.0, 18.0));
                parts::paint_app_icon(ui, icon, art, short_name(&copy));
                ui.painter().circle(icon.right_bottom() - vec2(1.0, 1.0), 3.5, p.success, Stroke::new(1.5, p.card));
                ui.painter().galley(pos2(rect.left() + 30.0, rect.center().y - words.size().y / 2.0), words, p.ink);
                parts::ring(ui, &response, theme::PANEL_RADIUS);
                let does = if closing { "Closing…" } else { "Show the window of" };
                parts::name(&response, Role::Button, &format!("{does} {title}"));
                parts::tag(&response, format!("show.{id}"));
                if response.on_hover_text(format!("Show {title}")).clicked() {
                    self.actions.push_back(Action::Open(vec![*id]));
                }
                let place = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), vec2(24.0, 24.0));
                parts::inside(ui, place, Layout::top_down(Align::Min), |ui| self.close_button(ui, *id, &title));
            }
        });
        ui.add_space(space::S);
    }

    fn close_button(&mut self, ui: &mut Ui, id: uuid::Uuid, title: &str) {
        let close = parts::icon_button(ui, ph::X, &format!("Close {title}. Its login is kept"));
        parts::tag(&close, format!("close.{id}"));
        if close.clicked() {
            self.actions.push_back(Action::Close(id));
        }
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
        let coming = if entry.works && typed > 1 { typed } else { 0 };
        sheets(ui, id, rect, copies.len(), coming, warm);
        glass::card(ui.painter(), rect, warm);
        parts::ring(ui, &parts::smaller(&response, 1.0), theme::PANEL_RADIUS);
        let running = copies.iter().filter(|c| self.is_open(c.id)).count();
        let state = match (entry.works, copies.len(), running) {
            (false, ..) if self.installed(&entry.id).is_some() => "Needs review".to_owned(),
            (false, ..) if entry.group == Group::Web => "Needs Chrome or Edge".to_owned(),
            (false, ..) => "Not installed".to_owned(),
            // Not apps of their own: they come inside, one in each copy.
            (_, 0, _) if entry.id == "claude-desktop" => "With Claude Code".to_owned(),
            (_, 0, _) if entry.id == "chatgpt-desktop" => "With Codex".to_owned(),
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

        let inner = rect.shrink(12.0);
        let art = self.art_of(&entry.id);
        // Icons have a free edge of their own.
        let icon = Rect::from_min_size(inner.min - vec2(2.0, 2.0), vec2(38.0, 38.0));
        parts::paint_app_icon(ui, icon, art, &entry.name);
        let left = icon.right() + 8.0;
        let people = Rect::from_min_max(pos2(left + 40.0, inner.top()), pos2(inner.right(), inner.top() + 18.0));
        let taken = self.people(ui, people, entry, &copies);
        let words = Rect::from_min_max(pos2(left, inner.top() + 1.0), pos2(inner.right(), inner.top() + 38.0));
        parts::inside(ui, words, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.scope(|ui| {
                ui.set_max_width((words.width() - taken).max(30.0));
                ui.add(Label::new(theme::text(&entry.name, theme::identity())).truncate());
            });
            ui.add(Label::new(RichText::new(&state).small().color(p.muted)).truncate());
        });

        let line = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 24.0), inner.max);
        parts::inside(ui, line, Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let height = ui.available_height();
            let Some(known) = known else { return };
            if entry.works && known.web.is_some() {
                let show = parts::stepping(ui, true, "Show copies", vec2(0.0, height), 0.0);
                parts::name(&show, Role::Button, &format!("Show the copies of {}", known.name));
                parts::tag(&show, format!("card.show.{}", entry.id));
                if show.clicked() {
                    self.actions.push_back(Action::ShowApp(Some(entry.id.clone())));
                }
                return;
            }
            if !entry.works {
                let here = self.installed(&entry.id).is_some();
                let label = match entry.group {
                    _ if here => "What is wrong?",
                    Group::Web => "Get a browser",
                    _ if known.is_added() => "Look again",
                    _ => "Get the official app",
                };
                let get = parts::stepping(ui, true, label, vec2(0.0, height), 0.0);
                parts::name(&get, Role::Button, &format!("{label}: {}", entry.name));
                parts::tag(&get, format!("card.fix.{}", entry.id));
                if get.clicked() {
                    let show = Action::ShowApp(Some(entry.id.clone()));
                    self.actions.push_back(match label {
                        _ if here => show,
                        "Look again" => Action::LookAgain,
                        _ => Action::OpenLink(known.get_it()),
                    });
                }
                return;
            }
            let creating = self.is_creating(known.id);
            let text = self.counts.entry(known.id).or_insert_with(|| "1".into());
            let mut go = parts::number_box(ui, text, MOST_COPIES, &format!("Copies of {}", known.name), 42.0);
            let count = parts::number_in(text, MOST_COPIES);
            let label = match count {
                _ if creating => "Making…".to_owned(),
                1 => "New copy".to_owned(),
                n => format!("{n} new copies"),
            };
            // At the other end, and full once a number was chosen: then it is the next step.
            let lit = ui.ctx().animate_bool_with_time(id.with("lit"), count > 1, ui.style().animation_time);
            let button = ui
                .with_layout(Layout::right_to_left(Align::Center), |ui| {
                    parts::stepping(ui, !creating, &label, vec2(0.0, height), lit)
                })
                .inner;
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
    fn people(&mut self, ui: &mut Ui, rect: Rect, entry: &Entry, copies: &[Profile]) -> f32 {
        const SIZE: f32 = 18.0;
        const STEP: f32 = 14.0;
        let p = colors();
        let room = (((rect.width() - SIZE) / STEP) as usize + 1).clamp(1, 4);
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
                // A closed copy that nobody signed in to is no trouble. A dot would look as if it ran.
                _ if self.has_trouble(copy) => Some(p.warning),
                _ => None,
            };
            let word = if shown == Shown::Open { "Show" } else { "Open" };
            let title = title_of(copy);
            response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, format!("{word} {title} now")));
            parts::tag(&response, format!("mark.{}", copy.id));
            if response.clicked() && (entry.works || self.app_is_missing(copy.id)) {
                self.actions.push_back(Action::Open(vec![copy.id]));
            }
            let words = format!("{word} {}. {}", copy.label, self.state_word(copy, &shown));
            drawn.push((response.clone(), look(copy), dot));
            response.on_hover_text(words);
        }
        if most < copies.len() {
            let more = place(most);
            ui.painter().circle_filled(more.center(), SIZE / 2.0 + 1.5, p.card);
            ui.painter().circle_filled(more.center(), SIZE / 2.0, p.well);
            let font = theme::font(9.5, theme::semibold());
            let words = format!("+{}", copies.len() - most);
            ui.painter().text(more.center() + vec2(0.5, 0.0), Align2::CENTER_CENTER, words, font, p.muted);
        }
        // From the last to the first, so each covers the one after it and its dot stays free.
        for (response, look, dot) in drawn.iter().rev() {
            let mark = response.rect.translate(vec2(0.0, -glass::warmth(ui, response)));
            ui.painter().circle_filled(mark.center(), SIZE / 2.0 + 1.5, p.card);
            parts::paint_mark(ui, mark, look);
            if let Some(dot) = dot {
                ui.painter().circle(mark.right_bottom() - vec2(2.0, 2.0), 3.5, *dot, Stroke::new(1.5, p.card));
            }
            parts::ring(ui, response, 9);
        }
        if places == 0 { 0.0 } else { SIZE + STEP * (places - 1) as f32 + 6.0 }
    }

    /// An empty place in the row, for the next app.
    fn add_card(&mut self, ui: &mut Ui, rect: Rect) {
        let p = colors();
        let response = ui.interact(rect, ui.scope_id().with("add card"), Sense::click());
        let warm = glass::warmth(ui, &response);
        let edge = Stroke::new(1.0, p.control.gamma_multiply(0.4 + 0.5 * warm));
        ui.painter().rect_filled(rect, theme::PANEL_RADIUS, p.hover.gamma_multiply(warm));
        dashed(ui, rect.shrink(0.6), f32::from(theme::PANEL_RADIUS), edge);
        let ink = p.muted.lerp_to_gamma(p.ink, warm);
        let font = theme::font(15.0, egui::FontFamily::Proportional);
        ui.painter().text(rect.center() - vec2(0.0, 9.0), Align2::CENTER_CENTER, ph::PLUS, font, ink);
        let font = theme::font(12.0, egui::FontFamily::Proportional);
        ui.painter().text(rect.center() + vec2(0.0, 11.0), Align2::CENTER_CENTER, "Add app", font, ink);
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
        glass::card(ui.painter(), rect, warm);
        if self.is_chosen(profile.id) {
            let edge = Stroke::new(1.5, p.ink);
            ui.painter().rect_stroke(rect, theme::PANEL_RADIUS, edge, StrokeKind::Inside);
        }
        self.choose(ui, rect.shrink(1.0), &response, profile, &title);

        let inner = rect.shrink(12.0);
        let mark = Rect::from_min_size(inner.min, vec2(30.0, 30.0));
        parts::paint_mark(ui, mark, &look(profile));
        // Which app it is, in the corner of its mark.
        let art = self.art_of(&profile.app);
        let badge = Rect::from_center_size(mark.right_bottom() - vec2(3.0, 3.0), vec2(16.0, 16.0));
        ui.painter().rect_filled(badge.expand(1.0), 5, p.card);
        parts::paint_app_icon(ui, badge, art, short_name(profile));
        let known = adapter::get(&profile.app).is_some();
        let words = Rect::from_min_max(
            pos2(mark.right() + 10.0, mark.top()),
            pos2(inner.right() - if known { 24.0 } else { 0.0 }, inner.top() + 36.0),
        );
        parts::inside(ui, words, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(Label::new(theme::text(&profile.label, theme::identity())).truncate()).on_hover_text(&profile.label);
            let app = short_name(profile);
            let words = self.remark(profile, &shown).unwrap_or_else(|| app.to_owned());
            ui.add(Label::new(RichText::new(&words).small().color(p.muted)).truncate()).on_hover_text(words);
        });
        if known {
            let place = Rect::from_min_size(pos2(inner.right() - 20.0, inner.top() - 4.0), vec2(24.0, 24.0));
            parts::inside(ui, place, Layout::top_down(Align::Min), |ui| self.more_button(ui, &title, profile, &shown));
        }
        let line = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 24.0), inner.max);
        parts::inside(ui, line, Layout::right_to_left(Align::Center), |ui| {
            if known {
                ui.spacing_mut().item_spacing.x = 2.0;
                self.open_button(ui, profile, &shown, &title, vec2(0.0, 24.0), 0.0);
                match shown {
                    Shown::Open => self.close_button(ui, profile.id, &title),
                    Shown::Closed => {
                        let remove = parts::icon_button(ui, ph::TRASH, &format!("Remove {title}"));
                        parts::tag(&remove, format!("remove.{}", profile.id));
                        if remove.clicked() {
                            self.actions.push_back(Action::AskRemove(profile.id));
                        }
                    }
                    _ => {}
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                state_dot(ui, &shown);
                ui.add(
                    Label::new(RichText::new(self.state_word(profile, &shown)).size(11.5).color(p.muted)).truncate(),
                );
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
