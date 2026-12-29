//! Obere Werkzeugleiste.

use collage_core::{tr, Key, Language};
use eframe::egui;

use crate::app::CollageApp;
use crate::project::Pending;

pub fn show(ctx: &egui::Context, app: &mut CollageApp) {
    let lang = app.lang;
    // Tastenkürzel Strg + E öffnet den Export.
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::E))
        && !app.assets.is_empty()
    {
        app.open_export_dialog();
    }
    egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(tr(lang, Key::ToolNew)).clicked() {
                app.request(ctx, Pending::New);
            }
            let add = ui.add_enabled(
                !app.dialog_open(),
                egui::Button::new(tr(lang, Key::ToolAddImages)),
            );
            if add.clicked() {
                app.open_add_dialog(ctx);
            }

            ui.separator();

            let idle = !app.dialog_open();
            if ui
                .add_enabled(idle, egui::Button::new(tr(lang, Key::ToolOpen)))
                .clicked()
            {
                app.request(ctx, Pending::Open);
            }
            if ui
                .add_enabled(idle, egui::Button::new(tr(lang, Key::ToolSave)))
                .clicked()
            {
                app.save_or_ask(ctx);
            }
            if ui
                .add_enabled(idle, egui::Button::new(tr(lang, Key::ToolSaveAs)))
                .clicked()
            {
                app.open_save_dialog(ctx);
            }
            if ui
                .add_enabled(
                    app.project.can_undo(),
                    egui::Button::new(tr(lang, Key::ToolUndo)),
                )
                .clicked()
            {
                app.undo(ctx);
            }
            if ui
                .add_enabled(
                    app.project.can_redo(),
                    egui::Button::new(tr(lang, Key::ToolRedo)),
                )
                .clicked()
            {
                app.redo(ctx);
            }

            ui.separator();

            let mut passport_on = app.passport.active;
            if ui
                .toggle_value(&mut passport_on, tr(lang, Key::PassToolbar))
                .changed()
            {
                app.set_passport_active(passport_on);
            }

            ui.separator();

            // Neues Layout lohnt sich erst, wenn es Alternativen gibt.
            let has_alternatives = app.layout.available.len() > 1;
            let new_layout = ui.add_enabled(
                has_alternatives && !app.passport.active,
                egui::Button::new(tr(lang, Key::ToolNewLayout)),
            );
            if new_layout.clicked() {
                app.layout.randomize();
            }

            let export = ui.add_enabled(
                !app.assets.is_empty(),
                egui::Button::new(tr(lang, Key::ToolExport)),
            );
            if export.clicked() {
                app.open_export_dialog();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("language")
                    .selected_text(app.lang.label())
                    .show_ui(ui, |ui| {
                        for language in Language::ALL {
                            ui.selectable_value(&mut app.lang, language, language.label());
                        }
                    });
                ui.label(tr(lang, Key::LanguageLabel));
            });
        });
        ui.add_space(4.0);
    });
}
