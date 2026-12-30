use eframe::egui::text::CCursorRange;
use eframe::egui::{self, Context, Key, Margin, Role, TextEdit, vec2};
use runapart_core::adapter;
use runapart_core::engine::human_size;
use runapart_core::model::{Profile, Separation, SignIn, now};
use runapart_core::text::{MAX_LABEL_CHARS, ago};
use uuid::Uuid;

use super::accounts::{look, title_of};
use crate::app::{Action, App};
use crate::parts::{self, Tone, dialog, dialog_buttons};
use crate::theme::{self, space};

fn width(ctx: &Context) -> f32 {
    440.0_f32.min(ctx.content_rect().width() - 80.0)
}

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &Context) {
        self.rename_dialog(ctx);
        self.remove_dialog(ctx);
        self.erase_dialog(ctx);
        self.end_dialog(ctx);
        self.details_dialog(ctx);
    }

    fn rename_dialog(&mut self, ctx: &Context) {
        let Some(rename) = &mut self.rename else { return };
        let (mut save, mut close) = (false, false);
        let modal = dialog(ctx, "rename").show(ctx, |ui| {
            ui.set_width(width(ctx));
            ui.label(theme::text("Name and mark", egui::TextStyle::Heading).size(18.0));
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                parts::mark_picker(ui, &mut rename.draft, 38.0);
                ui.add_space(space::S);
                let font = theme::field_font(&rename.draft.label);
                let mut edit = TextEdit::singleline(&mut rename.draft.label)
                    .font(font)
                    .char_limit(MAX_LABEL_CHARS)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(10, 9))
                    .show(ui);
                let field = edit.response.response.clone();
                parts::name(&field, Role::TextInput, "Name of this copy");
                if std::mem::take(&mut rename.fresh) {
                    field.request_focus();
                    // Typing replaces the automatic name.
                    let all = CCursorRange::select_all(&edit.galley);
                    edit.state.cursor.set_char_range(Some(all));
                    edit.state.store(ui.ctx(), field.id);
                }
                save = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            });
            if let Some(problem) = &rename.problem {
                parts::note(ui, Tone::Bad, problem);
            }
            dialog_buttons(ui, |ui| {
                let good = !rename.draft.label.trim().is_empty() && rename.saving.is_none();
                save |= parts::primary(ui, good, "Save").clicked();
                save &= good;
                close = parts::sized(ui, true, "Cancel", vec2(0.0, 36.0)).clicked();
            });
        });
        if save {
            self.actions.push_back(Action::Save);
        } else if close || modal.should_close() {
            self.rename = None;
        }
    }

    /// In the list or put away.
    fn any(&self, id: Uuid) -> Option<Profile> {
        self.snap.as_ref()?.metadata.any(id).cloned()
    }

    fn remove_dialog(&mut self, ctx: &Context) {
        let Some(remove) = &self.remove else { return };
        let Some(account) = self.any(remove.id) else {
            self.remove = None;
            return;
        };
        let app = app_name(&account);
        let bin = if ctx.os().is_mac() { "Trash" } else { "Recycle Bin" };
        let working = remove.working.is_some();
        let (mut close, mut go, mut erase) = (false, false, false);
        let modal = dialog(ctx, "remove").show(ctx, |ui| {
            ui.set_width(width(ctx));
            title(ui, &account, &format!("Remove {}?", title_of(&account)));
            let size = remove.bytes.map_or_else(|| "Its data".to_owned(), |b| format!("Its {} of data", human_size(b)));
            ui.label(format!("{size}, including the login on this computer, moves to the {bin}."));
            parts::muted(ui, format!("Your account itself and your normal {app} are not affected."));
            if let Some(why) = &remove.failed {
                ui.add_space(space::XS);
                parts::note(ui, Tone::Bad, why);
                if remove.no_bin && parts::quiet(ui, "Remove it without the bin…").clicked() {
                    erase = true;
                }
            }
            dialog_buttons(ui, |ui| {
                let again = if remove.failed.is_some() { "Try again" } else { &format!("Move to {bin}") };
                go = parts::primary(ui, !working, again).clicked();
                close = parts::sized(ui, !working, "Keep it", vec2(0.0, 36.0)).clicked();
                if working {
                    ui.spinner();
                }
            });
        });
        if erase {
            self.actions.push_back(Action::AskErase);
        } else if go {
            self.actions.push_back(Action::Remove);
        } else if (close || modal.should_close()) && !working {
            self.remove = None;
        }
    }

    /// Never reached by one click too many: it opens from a quiet line, names the copy, its app and
    /// its size, and the button works only after the box is ticked.
    fn erase_dialog(&mut self, ctx: &Context) {
        let Some(id) = self.erase.as_ref().map(|e| e.id) else { return };
        let Some(account) = self.any(id) else {
            self.erase = None;
            return;
        };
        let Some(erase) = &mut self.erase else { return };
        let working = erase.working.is_some();
        let (mut close, mut go) = (false, false);
        let modal = dialog(ctx, "erase").show(ctx, |ui| {
            ui.set_width(width(ctx));
            title(ui, &account, &format!("Delete {} for good?", account.label));
            let size = erase.bytes.map_or_else(|| "All data".to_owned(), human_size);
            ui.label(format!(
                "{size} of this {} copy is deleted at once: its login, chats and settings on this computer. It does not go to a bin and cannot be brought back.",
                app_name(&account)
            ));
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                parts::switch(ui, &mut erase.sure, "I understand that this cannot be undone");
                ui.add_space(space::XS);
                ui.add(egui::Label::new("I understand that this cannot be undone").wrap());
            });
            if let Some(why) = &erase.failed {
                ui.add_space(space::XS);
                parts::note(ui, Tone::Bad, why);
            }
            dialog_buttons(ui, |ui| {
                go = parts::danger(ui, erase.sure && !working, "Delete for good").clicked();
                close = parts::sized(ui, !working, "Keep it", vec2(0.0, 36.0)).clicked();
                if working {
                    ui.spinner();
                }
            });
        });
        if go {
            self.actions.push_back(Action::Erase);
        } else if (close || modal.should_close()) && !working {
            self.erase = None;
        }
    }

    fn end_dialog(&mut self, ctx: &Context) {
        let Some(id) = self.end else { return };
        let Some(account) = self.any(id) else {
            self.end = None;
            return;
        };
        let (mut close, mut go) = (false, false);
        let modal = dialog(ctx, "end").show(ctx, |ui| {
            ui.set_width(width(ctx));
            title(ui, &account, &format!("End {}?", title_of(&account)));
            ui.label("Anything it is still working on stops, and what it has not saved is lost. Its login and saved chats stay.");
            dialog_buttons(ui, |ui| {
                go = parts::danger(ui, true, "End it").clicked();
                close = parts::sized(ui, true, "Let it run", vec2(0.0, 36.0)).clicked();
            });
        });
        if go {
            self.actions.push_back(Action::End);
        } else if close || modal.should_close() {
            self.end = None;
        }
    }

    fn details_dialog(&mut self, ctx: &Context) {
        let Some(details) = &self.details else { return };
        let Some(account) = self.any(details.id) else {
            self.details = None;
            return;
        };
        let version = self.installed(&account.app).map(|i| i.version.clone());
        let adapter = adapter::get(&account.app);
        let separation = account.separation(adapter.map_or(0, |a| a.revision), version.as_deref());
        let checked = account.check.as_ref().map(|c| format!("version {}, {}", c.app_version, ago(c.at, now())));
        let folder = match (separation, checked) {
            (Separation::Verified, Some(c)) => format!("Seen in use with {c}"),
            (Separation::NeedsReview, Some(c)) => format!("Seen in use with {c}. Checked again when it opens"),
            (Separation::Failed, Some(c)) => format!("Not confirmed with {c}"),
            _ => "Not checked yet. That happens when it opens".into(),
        };
        let sign_in = match self.sign_in_of(&account) {
            SignIn::Confirmed => "Confirmed by you. RunApart does not read it",
            SignIn::Pending => "Not confirmed yet",
            SignIn::WrongWindow => "You reported the wrong account here",
        };
        let size = details.bytes.map_or_else(|| "Adding up…".into(), human_size);
        let used = account.last_opened.map_or_else(|| "Never".into(), |at| ago(at, now()));
        let (mut close, mut show) = (false, false);
        let modal = dialog(ctx, "details").show(ctx, |ui| {
            ui.set_width(width(ctx));
            title(ui, &account, &title_of(&account));
            let app = version.map_or_else(|| "Not found on this computer".into(), |v| format!("Version {v}"));
            for (what, words) in [
                (app_name(&account), app.as_str()),
                ("Own folder", folder.as_str()),
                ("Account", sign_in),
                ("Last opened", used.as_str()),
                ("Size", size.as_str()),
                ("Shared", adapter.map_or("", |a| a.shared)),
            ] {
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(104.0, 20.0), egui::Sense::hover());
                    let layout = egui::Layout::left_to_right(egui::Align::Center);
                    parts::inside(ui, rect, layout, |ui| parts::muted(ui, what));
                    ui.add(egui::Label::new(words).wrap());
                });
            }
            dialog_buttons(ui, |ui| {
                close = parts::primary(ui, true, "Done").clicked();
                show = parts::sized(ui, true, "Show folder", vec2(0.0, 36.0)).clicked();
            });
        });
        if show {
            self.actions.push_back(Action::ShowFolder(account.id));
        }
        if close || modal.should_close() {
            self.details = None;
        }
    }
}

fn app_name(account: &Profile) -> &str {
    adapter::get(&account.app).map_or(&account.app, |a| a.name)
}

fn title(ui: &mut egui::Ui, account: &Profile, words: &str) {
    ui.horizontal(|ui| {
        parts::mark(ui, &look(account), 36.0);
        ui.add_space(space::XS);
        ui.add(egui::Label::new(theme::text(words, egui::TextStyle::Heading).size(18.0)).wrap());
    });
    ui.add_space(space::XS);
}
