//! What stands in for the list when there is none to show.

use eframe::egui::{Ui, vec2};
use runapart_core::adapter::ADAPTERS;
use runapart_core::error::Recovery;
use runapart_core::model::now;
use runapart_core::text::ago;

use super::list_of;
use crate::app::{Action, App};
use crate::parts;
use crate::theme::{self, space};

impl App {
    pub(crate) fn recovery_page(&mut self, ui: &mut Ui, recovery: &Recovery) {
        ui.add_space(space::XL);
        let (title, what) = if recovery.damaged {
            ("Your list of profiles is damaged", "The file with their names cannot be read.")
        } else {
            (
                "Your list of profiles is missing",
                "RunApart was used on this computer before, but the file with the names of your profiles is gone.",
            )
        };
        ui.add(eframe::egui::Label::new(theme::text(title, theme::title())).wrap());
        ui.add_space(space::XS);
        ui.scope(|ui| {
            ui.set_max_width(620.0);
            let kept = "The profiles themselves, with their logins and chats, are still in their folders.";
            parts::muted(ui, format!("{what} {kept}"));
            ui.add_space(space::M);
            if let Some((at, copies)) = recovery.backup {
                let words = format!(
                    "There is a complete backup from {} with {}. A change made after that may be missing.",
                    ago(at, now()),
                    parts::count(copies, "profile")
                );
                parts::muted(ui, words);
                ui.add_space(space::S);
            }
        });
        let busy = self.recovering;
        ui.horizontal_wrapped(|ui| {
            if recovery.backup.is_some() {
                let backup = parts::primary(ui, !busy, "Use the backup");
                parts::tag(&backup, "recover.backup");
                if backup.clicked() {
                    self.actions.push_back(Action::Recover { use_backup: true });
                }
            }
            let empty = parts::sized(ui, !busy, "Start with an empty list", vec2(0.0, 36.0));
            parts::tag(&empty, "recover.empty");
            if empty.clicked() {
                self.actions.push_back(Action::Recover { use_backup: false });
            }
            if parts::quiet(ui, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
        ui.add_space(space::S);
        parts::small(ui, "Nothing is deleted either way.");
        if let Some(jobs) = &self.jobs {
            parts::small(ui, format!("Data folder: {}", jobs.engine.data().root().display()));
        }
    }

    pub(crate) fn nothing_installed(&mut self, ui: &mut Ui) {
        ui.add_space(72.0);
        ui.vertical_centered(|ui| {
            ui.label(theme::text("No supported app found", theme::section()));
            let names: Vec<&str> = ADAPTERS.iter().filter(|a| a.paused.is_none()).map(|a| a.name).collect();
            parts::muted(ui, format!("Install one of these first: {}.", list_of(&names)));
            ui.add_space(space::M);
            if parts::primary(ui, true, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
    }
}
