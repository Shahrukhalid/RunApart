use eframe::egui::{
    self, Align, Frame, Layout, Margin, Rect, RichText, Role, Sense, Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, vec2,
};
use egui_phosphor::regular as ph;
use runapart_core::catalog::Surface;
use runapart_core::engine::{Draft, MAX_BATCH};
use runapart_core::model::{Packaging, RouteKind};
use runapart_core::text::looks_alike;

use crate::app::{Action, AddFilter, App, Page, RouteOption, Subject};
use crate::parts::{self, Tone, count};
use crate::theme::{self, palette, space};

/// Above this many, ask once more: each open profile is a whole browser or app.
const MANY: usize = 6;

/// What stops "Create", in words for the person.
fn obstacle(drafts: &[Draft], existing: &[String]) -> Option<String> {
    let names: Vec<String> = drafts.iter().map(|d| d.label.trim().to_lowercase()).collect();
    if names.iter().any(String::is_empty) {
        return Some("Give every profile a name.".to_owned());
    }
    if let Some(i) = (0..names.len()).find(|&i| names[..i].contains(&names[i])) {
        return Some(format!("Two profiles are called {}. Change one of them.", drafts[i].label.trim()));
    }
    if let Some(i) = names.iter().position(|n| existing.iter().any(|e| e.to_lowercase() == *n)) {
        return Some(format!("You already have a profile called {}. Choose another name.", drafts[i].label.trim()));
    }
    None
}

fn alike(drafts: &[Draft], existing: &[String]) -> Option<(String, String)> {
    let all: Vec<&str> = drafts.iter().map(|d| d.label.trim()).chain(existing.iter().map(String::as_str)).collect();
    (0..drafts.len()).find_map(|i| {
        let other = all[i + 1..].iter().find(|b| looks_alike(all[i], b))?;
        Some((all[i].to_owned(), (*other).to_owned()))
    })
}

impl App {
    fn existing_names(&self) -> Vec<String> {
        let (Some(review), Some(snap)) = (&self.review, &self.snap) else { return Vec::new() };
        let key = review.subject.key();
        snap.metadata.profiles.iter().filter(|p| p.app == key).map(|p| p.label.clone()).collect()
    }

    pub(crate) fn review_page(&mut self, ui: &mut Ui) {
        let Some(review) = &self.review else {
            self.page = Page::Add;
            return;
        };
        let subject = review.subject.clone();
        let routes = self.routes(&subject);
        let existing = self.existing_names();
        let two_columns = ui.available_width() >= 760.0;
        let any = routes.iter().any(|r| r.available);

        self.subject_heading(ui, &subject);
        ui.add_space(space::M);
        if let Some(problem) = self.review.as_ref().and_then(|r| r.problem.clone()) {
            parts::note(ui, Tone::Bad, &problem);
        }
        if two_columns && any {
            let gap = 32.0;
            let right = 320.0;
            let left = ui.available_width() - right - gap;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.x = space::S;
                    ui.set_width(left);
                    self.review_form(ui, &routes, &existing);
                });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.x = space::S;
                    ui.set_width(right);
                    self.review_preview(ui, &subject, &routes);
                });
            });
        } else {
            self.review_form(ui, &routes, &existing);
            if any {
                ui.add_space(space::L);
                self.review_preview(ui, &subject, &routes);
            }
        }
    }

    fn subject_heading(&mut self, ui: &mut Ui, subject: &Subject) {
        let p = palette(ui);
        let path = match subject {
            Subject::App(found) => Some(found.app.path.clone()),
            _ => self.snap.as_ref().and_then(|s| s.app_paths.get(&subject.key()).cloned()),
        };
        let picture = self.icon(path.as_deref());
        ui.horizontal(|ui| {
            parts::app_icon(ui, picture, subject.name(), 48.0);
            ui.add_space(space::S);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(3.0);
                ui.label(theme::text(subject.name(), egui::TextStyle::Heading).size(18.0));
                match subject {
                    Subject::App(found) => {
                        let by = match (&found.app.signer, found.app.packaging) {
                            (Some(team), Packaging::MacBundle) => format!("signed by Apple developer team {team}"),
                            (Some(maker), _) => format!("signed by {maker}"),
                            (None, _) => "no valid signature".to_owned(),
                        };
                        parts::small(ui, format!("Version {}, {by}", found.app.version));
                        let place = found.app.path.display().to_string();
                        ui.add(egui::Label::new(RichText::new(&place).small().color(p.muted)).truncate())
                            .on_hover_text(place);
                    }
                    Subject::Record(e) => {
                        let host = e.candidate_url.as_deref().filter(|_| e.surface == Surface::Web);
                        parts::small(ui, host.map_or(e.surface.label(), |u| u.trim_start_matches("https://")));
                    }
                    Subject::Site { site, .. } => {
                        parts::small(ui, site.url.trim_start_matches("https://").trim_end_matches('/'));
                    }
                }
            });
        });
        if let Subject::Site { site, .. } = subject {
            ui.add_space(space::S);
            parts::note(
                ui,
                Tone::Info,
                &format!("Every profile will open {}. Make sure this is the site you mean.", site.host),
            );
            for notice in &site.notices {
                parts::note(ui, Tone::Warn, notice);
            }
            if let Some(Subject::Site { name, .. }) = self.review.as_mut().map(|r| &mut r.subject) {
                ui.horizontal(|ui| {
                    let label = ui.label("Name in the list");
                    ui.add(
                        TextEdit::singleline(name).char_limit(40).desired_width(220.0).margin(Margin::symmetric(10, 8)),
                    )
                    .labelled_by(label.id);
                });
            }
        }
    }

    fn review_form(&mut self, ui: &mut Ui, routes: &[RouteOption], existing: &[String]) {
        parts::heading(ui, "How it opens");
        let Some(review) = &mut self.review else { return };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (i, route) in routes.iter().enumerate() {
                if route_choice(ui, route, review.route == i && route.available).clicked() && route.available {
                    review.route = i;
                }
            }
        });
        if !routes.iter().any(|r| r.available) {
            ui.add_space(space::S);
            parts::note_with(
                ui,
                Tone::Info,
                "RunApart cannot keep accounts apart for this one. If it has a website, you can add that instead.",
                |ui| {
                    if parts::secondary(ui, true, "Add website").clicked() {
                        self.actions.push_back(Action::Add(AddFilter::Websites));
                    }
                },
            );
            return;
        }

        ui.add_space(space::L);
        ui.horizontal(|ui| {
            parts::heading(ui, "Profiles");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let n = review.drafts.len();
                let more = parts::sized(ui, n < MAX_BATCH, ph::PLUS, vec2(36.0, 32.0));
                parts::name(&more, Role::Button, "One profile more");
                if more.clicked() {
                    let mut next = Draft::suggestions(n + 1).remove(n);
                    let mut number = n + 1;
                    while review.drafts.iter().any(|d| d.label == next.label) {
                        number += 1;
                        next.label = format!("Profile {number}");
                    }
                    review.drafts.push(next);
                }
                ui.add_sized(vec2(32.0, 20.0), egui::Label::new(theme::text(n.to_string(), theme::identity())));
                let less = parts::sized(ui, n > 1, ph::MINUS, vec2(36.0, 32.0));
                parts::name(&less, Role::Button, "One profile fewer");
                if less.clicked() {
                    review.drafts.pop();
                }
            });
        });
        let mut gone = None;
        let only_one = review.drafts.len() == 1;
        for (i, draft) in review.drafts.iter_mut().enumerate() {
            ui.push_id(("draft", i), |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(42.0);
                    parts::mark_picker(ui, draft, 34.0);
                    ui.add_space(space::S);
                    let width = (ui.available_width() - 38.0).clamp(80.0, 480.0);
                    let font = theme::field_font(&draft.label);
                    let field = ui.add(
                        TextEdit::singleline(&mut draft.label)
                            .font(font)
                            .char_limit(runapart_core::text::MAX_LABEL_CHARS)
                            .hint_text("Name")
                            .desired_width(width)
                            .margin(Margin::symmetric(10, 8)),
                    );
                    parts::name(&field, Role::TextInput, &format!("Name of profile {}", i + 1));
                    if !only_one
                        && parts::icon_button(ui, ph::X, &format!("Remove profile {} from this list", i + 1)).clicked()
                    {
                        gone = Some(i);
                    }
                });
            });
        }
        if let Some(i) = gone {
            review.drafts.remove(i);
        }
        if let Some(why) = obstacle(&review.drafts, existing) {
            parts::note(ui, Tone::Warn, &why);
        } else if let Some((a, b)) = alike(&review.drafts, existing) {
            parts::note(
                ui,
                Tone::Warn,
                &format!("“{a}” and “{b}” are easy to mix up. A clearer name helps you open the right one."),
            );
            ui.checkbox(&mut review.alike_ok, "Keep these names");
        }
        let n = review.drafts.len();
        if n > MANY {
            ui.checkbox(
                &mut review.many_ok,
                format!("Create {n} profiles. Opening them all together needs a lot of memory."),
            );
        }
    }

    /// Exactly what the list will show afterwards.
    fn review_preview(&mut self, ui: &mut Ui, subject: &Subject, routes: &[RouteOption]) {
        let Some(review) = &self.review else { return };
        let p = palette(ui);
        let Some(route) = routes.get(review.route).filter(|r| r.available) else { return };
        let name = match (&review.subject, subject) {
            (Subject::Site { name, .. }, _) => name.clone(),
            (_, s) => s.name().to_owned(),
        };
        let words = match route.kind {
            RouteKind::Desktop => "Desktop app".to_owned(),
            RouteKind::Terminal => "In your terminal".to_owned(),
            RouteKind::Web => route.title.clone(),
        };
        Frame::new().fill(p.canvas).corner_radius(theme::PANEL_RADIUS).inner_margin(16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            parts::small(ui, "Preview");
            ui.add_space(space::XS);
            parts::heading(ui, &name);
            for draft in review.drafts.iter().take(8) {
                ui.horizontal(|ui| {
                    ui.set_height(40.0);
                    parts::mark(ui, draft, 30.0);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.spacing_mut().interact_size.y = 16.0;
                        ui.add_space(3.0);
                        let label = if draft.label.trim().is_empty() { "No name yet" } else { draft.label.trim() };
                        ui.add(egui::Label::new(theme::text(label, theme::identity()).size(14.0)).truncate());
                        ui.add(egui::Label::new(RichText::new(&words).small().color(p.muted)).truncate());
                    });
                });
            }
            if review.drafts.len() > 8 {
                parts::small(ui, format!("and {} more", review.drafts.len() - 8));
            }
            ui.add_space(space::S);
            parts::divider(ui);
            ui.add_space(space::S);
            parts::small(
                ui,
                match route.kind {
                    RouteKind::Desktop => "Your original app stays where it is. Each new profile starts signed out.",
                    RouteKind::Web => "Your normal browser is not touched. Each new profile starts signed out.",
                    RouteKind::Terminal => "Your normal setup is not touched. Each new profile starts signed out.",
                },
            );
        });
    }

    pub(crate) fn review_footer(&mut self, ui: &mut Ui) {
        let Some(review) = &self.review else { return };
        let existing = self.existing_names();
        let routes = self.routes(&review.subject);
        // Without a usable route there is nothing to create, so only the way back is offered.
        if !routes.iter().any(|r| r.available) {
            if parts::sized(ui, true, "Back", vec2(0.0, 36.0)).clicked() {
                self.page = Page::Add;
            }
            return;
        }
        let route_ok = routes.get(review.route).is_some_and(|r| r.available);
        let n = review.drafts.len();
        let ready = route_ok
            && !review.creating
            && obstacle(&review.drafts, &existing).is_none()
            && (review.alike_ok || alike(&review.drafts, &existing).is_none())
            && (n <= MANY || review.many_ok);
        let label = if review.creating { "Creating…".to_owned() } else { format!("Create {}", count(n, "profile")) };
        if parts::primary(ui, ready, &label).clicked() {
            self.actions.push_back(Action::Create);
        }
        if parts::sized(ui, true, "Back", vec2(0.0, 36.0)).clicked() {
            self.page = Page::Add;
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if ui.available_width() > 180.0 {
                parts::small(ui, "Nothing opens yet.");
            }
        });
    }
}

/// One way to open it, with the reason when it cannot be used.
fn route_choice(ui: &mut Ui, route: &RouteOption, on: bool) -> egui::Response {
    let p = palette(ui);
    let width = ui.available_width();
    let text = ui.painter().layout(
        route.detail.clone(),
        theme::font(13.0, egui::FontFamily::Proportional),
        p.muted,
        width - 62.0,
    );
    let height = 38.0 + text.size().y;
    let sense = if route.available { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let fill = if on {
        p.selected
    } else if response.hovered() && route.available {
        p.hover
    } else {
        p.panel
    };
    let edge = if on { Stroke::new(1.5, p.accent) } else { Stroke::new(1.0, p.divider) };
    ui.painter().rect(rect, 10, fill, edge, StrokeKind::Inside);
    let dot = rect.left_top() + vec2(20.0, 19.0);
    ui.painter().circle(dot, 7.0, p.panel, Stroke::new(1.5, if route.available { p.control } else { p.divider }));
    if on {
        ui.painter().circle(dot, 7.0, p.accent, Stroke::NONE);
        ui.painter().circle_filled(dot, 3.0, p.on_accent);
    }
    let inside = Rect::from_min_max(rect.min + vec2(38.0, 8.0), rect.max - vec2(12.0, 6.0));
    parts::inside(ui, inside, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let ink = if route.available { p.ink } else { p.muted };
        ui.label(theme::text(&route.title, theme::strong()).color(ink));
        ui.painter().galley(ui.cursor().min, text, p.muted);
    });
    parts::ring(ui, &response, 10);
    response.widget_info(|| {
        WidgetInfo::selected(Role::RadioButton, route.available, on, format!("{}. {}", route.title, route.detail))
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drafts(names: &[&str]) -> Vec<Draft> {
        names.iter().map(|n| Draft { label: (*n).into(), ..Draft::suggestions(1).remove(0) }).collect()
    }

    #[test]
    fn says_what_is_wrong_with_names() {
        let have = vec!["Work".to_owned()];
        assert!(obstacle(&drafts(&["A", " "]), &[]).unwrap().contains("a name"));
        assert!(obstacle(&drafts(&["A", "a "]), &[]).unwrap().contains("Two profiles"));
        assert!(obstacle(&drafts(&["work"]), &have).unwrap().contains("already"));
        assert_eq!(obstacle(&drafts(&["Personal", "José", "فاطمہ"]), &have), None);
        assert!(alike(&drafts(&["Client 1", "Client l"]), &[]).is_some());
        assert!(alike(&drafts(&["W0rk"]), &have).is_some());
        assert_eq!(alike(&drafts(&["Client A", "Client B"]), &have), None);
    }
}
