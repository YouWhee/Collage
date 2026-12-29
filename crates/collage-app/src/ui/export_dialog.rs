//! Fenster „Exportieren“: Format, Größe, DPI, Qualität, Fortschritt und Ergebnis.

use collage_core::{format_bytes, tr, Background, Key};
use collage_export::{
    estimated_memory_mb, print_size_cm, Format, MAX_DPI, MAX_LONG_EDGE, MIN_LONG_EDGE,
};
use eframe::egui;

use crate::app::CollageApp;
use crate::export::Outcome;

/// Typische Größen für die längere Kante.
const SIZE_PRESETS: [u32; 5] = [1080, 2048, 3840, 6000, 8000];
const DPI_PRESETS: [u32; 4] = [72, 150, 300, 600];

fn format_name(lang: collage_core::Language, format: Format) -> &'static str {
    tr(
        lang,
        match format {
            Format::Png => Key::ExportFormatPng,
            Format::Jpeg => Key::ExportFormatJpeg,
            Format::WebpLossless => Key::ExportFormatWebp,
            Format::Pdf => Key::ExportFormatPdf,
        },
    )
}

pub fn show(ctx: &egui::Context, app: &mut CollageApp) {
    if !app.export.open {
        return;
    }
    let lang = app.lang;
    let mut open = true;
    egui::Window::new(tr(lang, Key::ExportTitle))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let running = app.export.is_running();
            ui.add_enabled_ui(!running, |ui| settings(ui, app));

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            if running {
                ui.label(tr(lang, Key::ExportRunning));
                ui.add(egui::ProgressBar::new(app.export.progress).show_percentage());
                if ui.button(tr(lang, Key::ExportCancel)).clicked() {
                    app.export.request_cancel();
                }
            } else {
                let blocker = app.export_blocker();
                if let Some(reason) = blocker {
                    ui.colored_label(ui.visuals().warn_fg_color, tr(lang, reason));
                }
                ui.horizontal(|ui| {
                    let start = ui.add_enabled(
                        blocker.is_none() && !app.export.busy(),
                        egui::Button::new(tr(lang, Key::ExportStart)),
                    );
                    if start.clicked() {
                        app.choose_export_target(ctx);
                    }
                    if ui.button(tr(lang, Key::ExportClose)).clicked() {
                        app.export.open = false;
                    }
                });
                outcome(ui, app);
            }
        });
    if !open {
        app.export.open = false;
    }
}

fn settings(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    ui.label(egui::RichText::new(tr(lang, Key::ExportFormat)).strong());
    ui.horizontal_wrapped(|ui| {
        for format in Format::ALL {
            if ui
                .selectable_label(app.export.format == format, format_name(lang, format))
                .clicked()
            {
                app.export.format = format;
            }
        }
    });

    let passport = app.passport.active;
    if passport {
        app.sync_passport_export();
    }
    ui.add_space(6.0);
    ui.label(egui::RichText::new(tr(lang, Key::ExportSize)).strong());
    if passport {
        ui.weak(tr(lang, Key::PassExportLocked));
    } else {
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut app.export.long_edge)
                    .range(MIN_LONG_EDGE..=MAX_LONG_EDGE)
                    .speed(10.0)
                    .suffix(" px"),
            );
            for preset in SIZE_PRESETS {
                if ui.small_button(preset.to_string()).clicked() {
                    app.export.long_edge = preset;
                }
            }
        });
    }
    let ratio = if passport {
        let sheet = &app.passport.sheet;
        crate::passport::ratio_of(sheet.page_w, sheet.page_h)
    } else {
        app.layout.ratio
    };
    let (width, height) = ratio.output_size(app.export.long_edge);
    ui.label(
        tr(lang, Key::ExportResultSize)
            .replacen("{}", &width.to_string(), 1)
            .replacen("{}", &height.to_string(), 1),
    );

    ui.add_space(6.0);
    ui.label(egui::RichText::new(tr(lang, Key::ExportDpi)).strong());
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut app.export.dpi).range(1..=MAX_DPI as u32));
        for preset in DPI_PRESETS {
            if ui.small_button(preset.to_string()).clicked() {
                app.export.dpi = preset;
            }
        }
    });
    if passport {
        ui.weak(tr(lang, Key::PassExportRound));
    }
    let (cm_w, cm_h) = print_size_cm(width, height, app.export.dpi as f32);
    ui.label(
        tr(lang, Key::ExportPrintSize)
            .replacen("{}", &format!("{cm_w:.1}"), 1)
            .replacen("{}", &format!("{cm_h:.1}"), 1),
    );

    if app.export.format.uses_quality() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(tr(lang, Key::ExportQuality));
            ui.add(egui::Slider::new(&mut app.export.quality, 50..=100));
        });
    }

    ui.add_space(6.0);
    let warn = ui.visuals().warn_fg_color;
    if !passport
        && matches!(app.design.style.background, Background::Transparent)
        && !app.export.format.has_alpha()
    {
        ui.colored_label(warn, tr(lang, Key::ExportAlphaWarning));
    }
    let memory = estimated_memory_mb(width, height);
    if memory > 1000 {
        ui.colored_label(
            warn,
            tr(lang, Key::ExportMemoryWarning).replacen("{}", &(memory * 2).to_string(), 1),
        );
    }
    ui.weak(tr(lang, Key::ExportColorNote));
}

fn outcome(ui: &mut egui::Ui, app: &CollageApp) {
    let lang = app.lang;
    let Some(outcome) = &app.export.outcome else {
        return;
    };
    ui.add_space(6.0);
    let warn = ui.visuals().warn_fg_color;
    match outcome {
        Outcome::Done {
            path,
            width,
            height,
            bytes,
            skipped,
            missing_fonts,
        } => {
            ui.label(tr(lang, Key::ExportDone).replacen("{}", &path.display().to_string(), 1));
            ui.label(
                tr(lang, Key::ExportDoneDetails)
                    .replacen("{}", &width.to_string(), 1)
                    .replacen("{}", &height.to_string(), 1)
                    .replacen("{}", &format_bytes(*bytes), 1),
            );
            if *skipped > 0 {
                ui.colored_label(
                    warn,
                    tr(lang, Key::ExportSkipped).replacen("{}", &skipped.to_string(), 1),
                );
            }
            if *missing_fonts > 0 {
                ui.colored_label(
                    warn,
                    tr(lang, Key::ExportFontsMissing).replacen("{}", &missing_fonts.to_string(), 1),
                );
            }
        }
        Outcome::Cancelled => {
            ui.label(tr(lang, Key::ExportCancelled));
        }
        Outcome::OverwriteRefused => {
            ui.colored_label(ui.visuals().error_fg_color, tr(lang, Key::ExportOverwrite));
        }
        Outcome::Failed(message) => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                tr(lang, Key::ExportFailed).replacen("{}", message, 1),
            );
        }
    }
}
