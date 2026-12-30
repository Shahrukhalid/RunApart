use eframe::egui::text::CCursorRange;
use eframe::egui::{self, Context, Key, Margin, Role, TextEdit, vec2};
use runapart_core::engine::human_size;
use runapart_core::text::MAX_LABEL_CHARS;

use super::accounts::look;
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
                let good = !rename.draft.label.trim().is_empty() && !rename.saving;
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

    fn remove_dialog(&mut self, ctx: &Context) {
        let Some(remove) = &self.remove else { return };
        let Some(account) = self.profile(remove.id).cloned() else { return };
        let Some(adapter) = runapart_core::adapter::get(&account.app) else { return };
        let app = adapter.name;
        let bin = if ctx.os().is_mac() { "Trash" } else { "Recycle Bin" };
        let working = remove.working;
        let mut close = false;
        let mut permanently = None;
        let modal = dialog(ctx, "remove").show(ctx, |ui| {
            ui.set_width(width(ctx));
            ui.horizontal(|ui| {
                parts::mark(ui, &look(&account), 36.0);
                ui.add_space(space::XS);
                let title = format!("Remove {}?", adapter.title(&account.label));
                ui.label(theme::text(title, egui::TextStyle::Heading).size(18.0));
            });
            ui.add_space(space::XS);
            let size = remove.bytes.map_or_else(|| "Its data".to_owned(), |b| format!("Its {} of data", human_size(b)));
            ui.label(format!("{size}, including the login on this computer, moves to the {bin}."));
            parts::muted(ui, format!("Your account itself and your normal {app} are not affected."));
            if let Some(why) = &remove.failed {
                parts::note(ui, Tone::Bad, why);
            }
            dialog_buttons(ui, |ui| {
                if remove.failed.is_some() {
                    if parts::primary(ui, !working, "Delete permanently").clicked() {
                        permanently = Some(true);
                    }
                } else if parts::primary(ui, !working, &format!("Move to {bin}")).clicked() {
                    permanently = Some(false);
                }
                close = parts::sized(ui, !working, "Keep it", vec2(0.0, 36.0)).clicked();
                if working {
                    ui.spinner();
                }
            });
        });
        if let Some(permanently) = permanently {
            self.actions.push_back(Action::Remove { permanently });
        } else if (close || modal.should_close()) && !working {
            self.remove = None;
        }
    }
}
