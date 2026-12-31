//! Everything the person sees of a new version of RunApart: a line above the profiles, the dialog,
//! and the switches in the settings.

use crate::symbols as ph;
use eframe::egui::{self, Align, Context, Layout, Rect, RichText, Sense, Ui, pos2, vec2};
use runapart_core::engine::human_size;
use runapart_core::links;
use runapart_update::{Offer, Outcome, state};

use crate::app::{Action, App};
use crate::news::{Step, Wish, unfit};
use crate::parts::{self, Tone, dialog};
use crate::theme::{self, colors, space};

impl App {
    fn wish(&mut self, wish: Wish) {
        self.actions.push_back(Action::Update(wish));
    }

    // ---- A quiet line above the profiles -----------------------------------------------------------

    pub(crate) fn news_line(&mut self, ui: &mut Ui) {
        let words = match &self.news.step {
            _ if !self.news.may_tell() => return,
            Step::Found(offer) => format!("RunApart {} is here.", offer.version),
            Step::Ready(offer) => format!("RunApart {} is downloaded and checked.", offer.version),
            _ => return,
        };
        let hide = parts::note_closable(ui, Tone::Info, &words, "update.close", |ui| {
            let look = parts::secondary(ui, true, "See what is new");
            parts::tag(&look, "update.show");
            if look.clicked() {
                self.wish(Wish::Show);
            }
            if parts::quiet(ui, "Remind me later").clicked() {
                self.wish(Wish::Later);
            }
        });
        if hide {
            self.wish(Wish::Later);
        }
        ui.add_space(space::S);
    }

    /// What came of the last change, said once at the start.
    pub(crate) fn news_outcome(&mut self) {
        match self.news.outcome.take() {
            Some(Outcome::Updated { .. }) => {
                self.say(Tone::Good, format!("RunApart is updated to {}.", runapart_update::version()));
            }
            Some(Outcome::WentBack { from }) => self.say(
                Tone::Warn,
                format!(
                    "RunApart {from} did not start, so the version from before is back. Your profiles are as they were."
                ),
            ),
            None => {}
        }
    }

    // ---- The dialog --------------------------------------------------------------------------------

    pub(crate) fn update_dialog(&mut self, ctx: &Context) {
        if !self.news.open {
            return;
        }
        let busy = matches!(self.news.step, Step::Installing(_) | Step::Restarting);
        let mut close = false;
        let modal = dialog(ctx, "update").show(ctx, |ui| {
            ui.set_width(390.0_f32.min(ctx.content_rect().width() - 80.0));
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !busy {
                        close = parts::icon_button(ui, ph::X, "Close").clicked();
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(theme::text(self.update_title(), theme::section())).truncate());
                    });
                });
            });
            ui.add_space(space::XS);
            self.update_body(ui);
        });
        if close || (modal.should_close() && !busy) {
            self.wish(Wish::Hide);
        }
    }

    fn update_title(&self) -> String {
        if !self.news.is_on() {
            return "New versions".into();
        }
        match &self.news.step {
            Step::Idle | Step::Checking => "Looking for a new version".into(),
            Step::Newest => "You have the newest version".into(),
            Step::Found(o) | Step::Loading(o, _) => format!("RunApart {} is here", o.version),
            Step::Ready(o) => format!("RunApart {} is ready", o.version),
            Step::Installing(o) => format!("Installing RunApart {}", o.version),
            Step::Restarting => "Starting the new version".into(),
            Step::Wrong(wrong, _) => wrong.words().0.into(),
        }
    }

    fn update_body(&mut self, ui: &mut Ui) {
        let mine = runapart_update::version();
        if !self.news.is_on() {
            ui.label(format!("This is RunApart {mine}. It does not look for new versions by itself yet."));
            parts::dialog_buttons(ui, |ui| self.page_button(ui, true));
            return;
        }
        match self.news.step.clone() {
            Step::Idle | Step::Checking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    parts::muted(ui, format!("You have RunApart {mine}."));
                });
            }
            Step::Newest => {
                ui.label(format!("RunApart {mine} is up to date."));
                parts::small(ui, self.last_check());
                parts::dialog_buttons(ui, |ui| {
                    if parts::secondary(ui, true, "Look again").clicked() {
                        self.wish(Wish::Check);
                    }
                    self.update_settings_link(ui);
                });
            }
            Step::Found(offer) => {
                self.about_offer(ui, &offer);
                let by_hand = self.news.unfit();
                if let Some(why) = by_hand {
                    ui.add_space(space::S);
                    parts::note(ui, Tone::Warn, unfit(why));
                }
                parts::dialog_buttons(ui, |ui| {
                    if by_hand.is_some() {
                        self.page_button(ui, true);
                    } else {
                        let go = parts::primary(ui, true, "Update now");
                        parts::tag(&go, "update.go");
                        if go.clicked() {
                            self.wish(Wish::Download);
                        }
                    }
                    self.not_now(ui);
                });
            }
            Step::Loading(offer, have) => {
                self.about_offer(ui, &offer);
                ui.add_space(space::M);
                let all = offer.package.size.max(1);
                let words = if have >= all {
                    "Checking that it is the real one".to_owned()
                } else {
                    format!("{} of {}", human_size(have), human_size(all))
                };
                progress(ui, have as f32 / all as f32, &words);
                parts::dialog_buttons(ui, |ui| {
                    if parts::secondary(ui, true, "Stop").clicked() {
                        self.wish(Wish::Stop);
                    }
                    parts::small(ui, "You can close this and go on working.");
                });
            }
            Step::Ready(offer) => {
                self.about_offer(ui, &offer);
                ui.add_space(space::S);
                parts::small(
                    ui,
                    "RunApart closes for a moment. The apps it opened stay open, and your profiles stay as they are.",
                );
                parts::dialog_buttons(ui, |ui| {
                    let go = parts::primary(ui, true, "Restart and update");
                    parts::tag(&go, "update.install");
                    if go.clicked() {
                        self.wish(Wish::Install);
                    }
                    self.not_now(ui);
                });
            }
            Step::Installing(_) | Step::Restarting => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    parts::muted(ui, "Your open apps are not touched. If anything fails, the version you have stays.");
                });
            }
            Step::Wrong(wrong, _) => {
                ui.label(wrong.words().1);
                parts::small(ui, self.last_check());
                parts::dialog_buttons(ui, |ui| {
                    if wrong.may_help() {
                        let again = parts::primary(ui, true, "Try again");
                        parts::tag(&again, "update.again");
                        if again.clicked() {
                            // From the beginning: what was announced may have changed meanwhile.
                            self.wish(Wish::Check);
                        }
                    }
                    self.page_button(ui, !wrong.may_help());
                });
            }
        }
    }

    fn about_offer(&mut self, ui: &mut Ui, offer: &Offer) {
        parts::muted(
            ui,
            format!(
                "You have {}. Published {}, {} to download.",
                runapart_update::version(),
                date(offer.published),
                human_size(offer.package.size)
            ),
        );
        ui.add_space(space::S);
        parts::group(ui, |ui| {
            let most = (ui.ctx().content_rect().height() - 330.0).clamp(80.0, 240.0);
            egui::ScrollArea::vertical().id_salt("update notes").max_height(most).show(ui, |ui| {
                ui.set_width(ui.available_width());
                notes(ui, &offer.notes);
            });
        });
    }

    fn not_now(&mut self, ui: &mut Ui) {
        let later = parts::secondary(ui, true, "Remind me later");
        parts::tag(&later, "update.later");
        if later.clicked() {
            self.wish(Wish::Later);
        }
        if parts::quiet(ui, "Skip this version").clicked() {
            self.wish(Wish::Skip);
        }
    }

    fn page_button(&mut self, ui: &mut Ui, main: bool) {
        let words = "Downloads page";
        let button = if main { parts::primary(ui, true, words) } else { parts::secondary(ui, true, words) };
        if button.clicked() {
            self.actions.push_back(Action::OpenLink(links::RELEASES));
        }
    }

    fn update_settings_link(&mut self, ui: &mut Ui) {
        if parts::quiet(ui, "Settings for this").clicked() {
            self.wish(Wish::Hide);
            self.actions.push_back(Action::Go(crate::app::Page::Settings));
        }
    }

    fn last_check(&self) -> String {
        match self.news.memory.checked {
            Some(at) => format!("Last checked {}.", runapart_core::text::ago(at as i64, state::now() as i64)),
            None => "Never checked with success.".into(),
        }
    }

    // ---- Settings -----------------------------------------------------------------------------------

    pub(crate) fn update_settings(&mut self, ui: &mut Ui) {
        ui.add_space(space::L);
        if runapart_core::platform::is_from_store() {
            parts::heading(ui, "New versions");
            parts::muted(ui, "The Microsoft Store keeps RunApart up to date.");
            return;
        }
        parts::heading(ui, "New versions");
        parts::group(ui, |ui| {
            let before = self.news.memory.wishes;
            let mut wishes = before;
            let detail = if self.news.is_on() {
                self.last_check()
            } else {
                "This version does not look for new ones by itself yet".to_owned()
            };
            super::settings::setting(ui, &format!("RunApart {}", runapart_update::version()), &detail, |ui| {
                let button = parts::secondary(ui, true, "Check for updates");
                parts::tag(&button, "update.check");
                if button.clicked() {
                    self.wish(Wish::Show);
                }
            });
            if !self.news.is_on() {
                return;
            }
            for (tag, name, detail, on, works) in [
                ("look", "Look by itself", "Once a day, on GitHub. Nothing about you is sent", &mut wishes.check, true),
                (
                    "download",
                    "Download by itself",
                    "In the background, so it is ready when you are",
                    &mut wishes.download,
                    before.check,
                ),
                (
                    "on-close",
                    "Install when I close RunApart",
                    "Otherwise you are asked each time",
                    &mut wishes.install,
                    before.check && before.download,
                ),
            ] {
                parts::divider(ui);
                ui.add_enabled_ui(works, |ui| {
                    super::settings::setting(ui, name, detail, |ui| {
                        let switch = parts::switch(ui, on, name);
                        parts::tag(&switch, format!("update.{tag}"));
                    });
                });
            }
            if wishes != before {
                self.wish(Wish::Set(wishes));
            }
        });
    }
}

fn progress(ui: &mut Ui, part: f32, words: &str) {
    let p = colors();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    let part = part.clamp(0.0, 1.0);
    ui.painter().rect_filled(rect, 4, p.divider);
    let done = Rect::from_min_max(rect.min, pos2(rect.left() + (rect.width() * part).max(8.0), rect.bottom()));
    ui.painter().rect_filled(done, 4, if p.dark { p.ink } else { p.accent });
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, "Download");
        info.value = Some(f64::from((part * 100.0).round()));
        info
    });
    parts::small(ui, words);
}

/// The notes are written like the change log. Its few signs are turned into looks here.
fn notes(ui: &mut Ui, text: &str) {
    ui.spacing_mut().item_spacing.y = 6.0;
    for line in text.lines().map(str::trim_end).filter(|l| !l.is_empty()).take(200) {
        let plain = line.replace("**", "").replace('`', "");
        if let Some(point) = plain.trim_start().strip_prefix("- ") {
            ui.horizontal_top(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
                ui.painter().circle_filled(pos2(dot.left() + 3.0, dot.center().y), 2.0, colors().muted);
                ui.add(egui::Label::new(point).wrap());
            });
        } else {
            let line = plain.trim_start_matches('#').trim();
            ui.add(egui::Label::new(RichText::new(line).text_style(theme::strong())).wrap());
        }
    }
}

/// A day in words, from seconds since 1970.
fn date(at: u64) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut day = at / 86_400;
    let mut year = 1970;
    let leap = |y: u64| (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
    while day >= 365 + u64::from(leap(year)) {
        day -= 365 + u64::from(leap(year));
        year += 1;
    }
    let lengths = [31, 28 + u64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 0;
    while day >= lengths[month] {
        day -= lengths[month];
        month += 1;
    }
    format!("{} {} {year}", day + 1, MONTHS[month])
}

#[cfg(test)]
mod tests {
    #[test]
    fn days_are_named_right() {
        for (at, words) in [
            (0, "1 January 1970"),
            (951_782_400, "29 February 2000"),
            (1_798_675_199, "30 December 2026"),
            (1_798_675_200, "31 December 2026"),
            (1_798_761_600, "1 January 2027"),
        ] {
            assert_eq!(super::date(at), words);
        }
    }
}
