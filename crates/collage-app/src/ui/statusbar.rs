//! Statuszeile am unteren Rand mit Zoom der Ansicht.

use collage_core::{tr, Key};
use eframe::egui;

use crate::app::CollageApp;
use crate::view::{ZOOM_MAX, ZOOM_MIN};

pub fn show(ctx: &egui::Context, app: &mut CollageApp) {
    let lang = app.lang;
    egui::TopBottomPanel::bottom("statusbar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let count = tr(lang, Key::StatusImages).replace("{}", &app.assets.len().to_string());
            ui.label(count);
            if let Some(text) = app.status_text() {
                ui.separator();
                ui.colored_label(ui.visuals().warn_fg_color, text);
            }
            if app.presets_skipped > 0 {
                ui.separator();
                let text = tr(lang, Key::StatusPresetsSkipped)
                    .replace("{}", &app.presets_skipped.to_string());
                ui.colored_label(ui.visuals().warn_fg_color, text);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Von rechts nach links: Einpassen, Plus, Prozent, Minus.
                if ui.button(tr(lang, Key::ZoomFit)).clicked() {
                    app.view.reset();
                }
                if ui.button("+").clicked() {
                    zoom_step(app, 1.25);
                }
                ui.label(format!("{} %", app.view.percent()));
                if ui.button("−").clicked() {
                    zoom_step(app, 0.8);
                }
            })
            .response
            .on_hover_text(tr(lang, Key::ZoomHint));
        });
    });
}

/// Zoomt um die Mitte der Arbeitsfläche.
fn zoom_step(app: &mut CollageApp, factor: f32) {
    let zoom = (app.view.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
    // Verschiebung skaliert mit, damit die Bildmitte der Ansicht fest bleibt.
    let f = zoom / app.view.zoom;
    app.view.pan = (app.view.pan.0 * f, app.view.pan.1 * f);
    app.view.zoom = zoom;
}
