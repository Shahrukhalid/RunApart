use crate::symbols as ph;
use eframe::egui::{self, Align, Layout, Ui, vec2};
use runapart_core::model::ThemeChoice;

use crate::app::{Action, App};
use crate::menu::SIZES;
use crate::parts;
use crate::theme::{self, space};

impl App {
    pub(crate) fn settings_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let before = snap.metadata.settings.clone();
        let mut settings = before.clone();
        let login = snap.opens_at_login;
        let retired = snap.metadata.retired.len();

        parts::heading(ui, "Display");
        parts::group(ui, |ui| {
            setting(ui, "Appearance", "System follows your computer", |ui| {
                let choices =
                    [(ThemeChoice::System, "System"), (ThemeChoice::Light, "Light"), (ThemeChoice::Dark, "Dark")];
                parts::segmented(ui, "Appearance", &mut settings.theme, &choices);
            });
            parts::divider(ui);
            // Only a Mac has glass.
            if cfg!(target_os = "macos") {
                setting(ui, "Less transparency", "A plain colour instead of glass at the side", |ui| {
                    parts::switch(ui, &mut settings.solid, "Less transparency");
                });
                parts::divider(ui);
            }
            setting(ui, "Official icons", "Gets the icons of services from their makers", |ui| {
                let logos = parts::switch(ui, &mut settings.logos, "Official icons");
                parts::tag(&logos, "logos");
            });
            parts::divider(ui);
            setting(ui, "Text size", "Makes everything larger or smaller", |ui| {
                let at = SIZES.iter().position(|s| (s - settings.text_scale).abs() < 0.01).unwrap_or(2);
                let more = parts::sized(ui, at + 1 < SIZES.len(), ph::PLUS, vec2(26.0, 24.0));
                parts::name(&more, egui::Role::Button, "Larger text");
                let percent = format!("{:.0}%", settings.text_scale * 100.0);
                ui.add_sized(vec2(42.0, 18.0), egui::Label::new(theme::text(percent, theme::strong())));
                let less = parts::sized(ui, at > 0, ph::MINUS, vec2(26.0, 24.0));
                parts::name(&less, egui::Role::Button, "Smaller text");
                if more.clicked() {
                    settings.text_scale = SIZES[at + 1];
                }
                if less.clicked() {
                    settings.text_scale = SIZES[at - 1];
                }
            });
            parts::divider(ui);
            setting(ui, "Reduce motion", "Panels and switches change at once", |ui| {
                parts::switch(ui, &mut settings.reduce_motion, "Reduce motion");
            });
        });
        ui.add_space(space::L);
        parts::heading(ui, "Signing in");
        parts::group(ui, |ui| {
            setting(
                ui,
                "Ask which profile a link is for",
                "At the end of a sign-in your browser calls the app",
                |ui| {
                    let ask = parts::switch(ui, &mut settings.ask_links, "Ask which profile a link is for");
                    parts::tag(&ask, "ask-links");
                },
            );
        });
        if let Some(on) = login {
            ui.add_space(space::L);
            parts::heading(ui, "Startup");
            parts::group(ui, |ui| {
                setting(ui, "Open RunApart when you sign in to this computer", "It opens no copies by itself", |ui| {
                    let mut wanted = on;
                    if parts::switch(ui, &mut wanted, "Open RunApart at login").changed() {
                        self.actions.push_back(Action::OpenAtLogin(wanted));
                    }
                });
            });
        }
        if settings != before {
            self.actions.push_back(Action::Settings(settings));
        }
        self.update_settings(ui);

        ui.add_space(space::L);
        parts::heading(ui, "Keyboard");
        parts::group(ui, |ui| {
            let keys = |key| {
                ui.ctx()
                    .format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key))
                    .replace("Comma", ",")
            };
            let lines = [
                (keys(egui::Key::K), "Find a profile"),
                (keys(egui::Key::Comma), "Settings"),
                ("Tab".into(), "Next control"),
                ("Esc".into(), "Close what is in front"),
            ];
            for (keys, what) in lines {
                ui.horizontal(|ui| {
                    ui.set_height(24.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(theme::text(keys, theme::strong()));
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| parts::muted(ui, what));
                    });
                });
            }
        });

        ui.add_space(space::L);
        parts::heading(ui, "Privacy and support");
        parts::group(ui, |ui| {
            ui.add_space(space::XS);
            parts::muted(ui, "RunApart has no account of its own and never reads your logins.");
            let online = self.news.is_on() && self.news.memory.wishes.check;
            parts::muted(
                ui,
                if online {
                    "The only thing it does on the internet is look on GitHub for a newer version of itself."
                } else {
                    "It does nothing on the internet by itself."
                },
            );
            parts::muted(
                ui,
                "Each profile keeps its data in its own folder. That keeps accounts from getting mixed up, but it is not a security barrier: any program you run can read files that belong to you.",
            );
            if retired > 0 {
                parts::muted(
                    ui,
                    format!(
                        "{} from an earlier version, for websites or the terminal, are no longer used. Their folders are still in the data folder.",
                        parts::count(retired, "profile")
                    ),
                );
            }
            if let Some(jobs) = &self.jobs {
                parts::small(ui, format!("Data folder: {}", jobs.engine.data().root().display()));
            }
            ui.add_space(space::XS);
            ui.horizontal_wrapped(|ui| {
                if parts::secondary(ui, true, "Copy support summary").clicked() {
                    self.actions.push_back(Action::CopyReport);
                }
                ui.hyperlink_to("Request an app", runapart_core::links::REQUEST_APP);
                ui.hyperlink_to("Project page", runapart_core::links::PROJECT);
            });
            ui.add_space(space::XS);
        });
        ui.add_space(space::M);
        ui.horizontal_wrapped(|ui| {
            parts::small(ui, format!("RunApart {} by Nexonic Technologies", runapart_core::VERSION));
            let about = parts::quiet(ui, "About RunApart");
            parts::tag(&about, "about");
            if about.clicked() {
                self.actions.push_back(Action::About);
            }
        });
    }
}

/// A line with words on the left and one control on the right.
pub(crate) fn setting(ui: &mut Ui, name: &str, detail: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_height(if detail.is_empty() { 36.0 } else { 44.0 });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            control(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add_space(if detail.is_empty() { 10.0 } else { 5.0 });
                    ui.add(egui::Label::new(name).wrap());
                    if !detail.is_empty() {
                        parts::small(ui, detail);
                    }
                });
            });
        });
    });
}
