//! Rechte Seitenleiste: Ausgabeformat, Layout-Vorschläge und Eigenschaften des gewählten Bildes.
//! Die Gestaltungsbereiche (Rahmen, Hintergrund, Ausschnitt, Texte) stehen in `panels.rs`.

use collage_core::{format_bytes, tr, AssetStatus, Key, STANDARD_RATIOS};
use collage_layout::LayoutKind;
use eframe::egui::{self, Align2, Color32, FontId, Sense};

use crate::app::CollageApp;
use crate::layout_state::RatioChoice;
use crate::ui::names::layout_name;
use crate::ui::panels;
use crate::ui::{cell_rect, fit_rect, MINI_CELL_COLOR};

/// Auswahl im Seitenverhältnis-Menü.
enum RatioPick {
    Standard(usize),
    Preset(usize),
    Custom,
}

pub fn show(ctx: &egui::Context, app: &mut CollageApp) {
    if app.passport.active {
        crate::ui::passport::show_panel(ctx, app);
        return;
    }
    let lang = app.lang;
    egui::SidePanel::right("inspector")
        .resizable(true)
        .default_width(300.0)
        .width_range(240.0..=480.0)
        .show(ctx, |ui| {
            ui.add_space(6.0);
            ui.heading(tr(lang, Key::InspectorTitle));
            ui.separator();

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    format_section(ui, app);
                    layout_section(ui, app);
                    panels::style_section(ui, app);
                    panels::background_section(ui, app);
                    panels::crop_section(ui, app);
                    panels::text_section(ui, app);
                    image_section(ui, app);

                    ui.add_space(16.0);
                    ui.separator();
                    ui.weak(tr(lang, Key::InspectorLater));
                });
        });
}

// ------------------------------------------------------------------ Ausgabeformat

fn ratio_label(app: &CollageApp) -> String {
    let lang = app.lang;
    match app.layout.choice {
        RatioChoice::Standard(_) => app.layout.ratio.to_string(),
        RatioChoice::Preset(index) => match app.presets.get(index) {
            Some(preset) => format!(
                "{} {} ({})",
                preset.group,
                preset.name(lang),
                app.layout.ratio
            ),
            None => app.layout.ratio.to_string(),
        },
        RatioChoice::Custom => format!("{} ({})", tr(lang, Key::RatioCustom), app.layout.ratio),
    }
}

fn format_section(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    egui::CollapsingHeader::new(egui::RichText::new(tr(lang, Key::SectionFormat)).strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.label(tr(lang, Key::LabelRatio));

            let mut pick: Option<RatioPick> = None;
            egui::ComboBox::from_id_salt("ratio_combo")
                .selected_text(ratio_label(app))
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    for (index, ratio) in STANDARD_RATIOS.iter().enumerate() {
                        let selected = app.layout.choice == RatioChoice::Standard(index);
                        if ui.selectable_label(selected, ratio.to_string()).clicked() {
                            pick = Some(RatioPick::Standard(index));
                        }
                    }

                    let mut group: &str = "";
                    for (index, preset) in app.presets.iter().enumerate() {
                        if preset.group != group {
                            group = preset.group.as_str();
                            ui.separator();
                            ui.weak(group);
                        }
                        let selected = app.layout.choice == RatioChoice::Preset(index);
                        let text = format!("{} ({})", preset.name(lang), preset.ratio);
                        if ui.selectable_label(selected, text).clicked() {
                            pick = Some(RatioPick::Preset(index));
                        }
                    }

                    ui.separator();
                    let selected = app.layout.choice == RatioChoice::Custom;
                    if ui
                        .selectable_label(selected, tr(lang, Key::RatioCustom))
                        .clicked()
                    {
                        pick = Some(RatioPick::Custom);
                    }
                });

            match pick {
                Some(RatioPick::Standard(index)) => app.layout.set_standard(index),
                Some(RatioPick::Preset(index)) => {
                    if let Some(preset) = app.presets.get(index) {
                        let ratio = preset.ratio;
                        app.layout.set_preset(index, ratio);
                    }
                }
                Some(RatioPick::Custom) => {
                    let (w, h) = (app.layout.custom_w, app.layout.custom_h);
                    app.layout.set_custom(w, h);
                }
                None => {}
            }

            if app.layout.choice == RatioChoice::Custom {
                ui.horizontal(|ui| {
                    let (mut w, mut h) = (app.layout.custom_w, app.layout.custom_h);
                    let width_changed = ui
                        .add(egui::DragValue::new(&mut w).range(1..=10_000))
                        .changed();
                    ui.label(":");
                    let height_changed = ui
                        .add(egui::DragValue::new(&mut h).range(1..=10_000))
                        .changed();
                    if width_changed || height_changed {
                        app.layout.set_custom(w, h);
                    }
                });
            }

            if ui.button(tr(lang, Key::BtnSwapOrientation)).clicked() {
                app.layout.swap_orientation();
            }

            let (w, h) = app.layout.ratio.output_size(3000);
            ui.weak(tr(lang, Key::LabelExample).replace("{}", &format!("{w} × {h}")));
            ui.add_space(6.0);
        });
}

// ----------------------------------------------------------------- Layoutvorschläge

fn layout_section(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    egui::CollapsingHeader::new(egui::RichText::new(tr(lang, Key::SectionLayout)).strong())
        .default_open(true)
        .show(ui, |ui| {
            if app.assets.is_empty() {
                ui.weak(tr(lang, Key::LayoutNeedImages));
                return;
            }

            let spacing = ui.spacing().item_spacing.x;
            let card_width = ((ui.available_width() - spacing) / 2.0).floor().max(90.0);
            let inner_width = card_width - 12.0;
            let preview_height = (inner_width * 0.72).floor();
            let card_height = preview_height + 32.0;
            let canvas_aspect = app.layout.ratio.value();
            let current = app.layout.effective_kind();
            let visuals = ui.visuals().clone();

            let mut clicked: Option<LayoutKind> = None;
            for pair in app.layout.previews.chunks(2) {
                ui.horizontal(|ui| {
                    for (kind, cells) in pair {
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(card_width, card_height),
                            Sense::click(),
                        );
                        let painter = ui.painter_at(rect);

                        let background = if *kind == current {
                            visuals.selection.bg_fill
                        } else if response.hovered() {
                            visuals.widgets.hovered.weak_bg_fill
                        } else {
                            visuals.widgets.inactive.weak_bg_fill
                        };
                        painter.rect_filled(rect, 4.0, background);

                        let preview_area = egui::Rect::from_min_size(
                            rect.min + egui::vec2(6.0, 6.0),
                            egui::vec2(inner_width, preview_height),
                        );
                        let canvas = fit_rect(preview_area, canvas_aspect);
                        painter.rect_filled(canvas, 0.0, Color32::WHITE);
                        for cell in cells {
                            let full = cell_rect(canvas, cell);
                            let inset = (full.width().min(full.height()) * 0.15).min(1.0);
                            painter.rect_filled(full.shrink(inset), 0.0, MINI_CELL_COLOR);
                        }

                        painter.text(
                            egui::pos2(rect.center().x, rect.max.y - 5.0),
                            Align2::CENTER_BOTTOM,
                            layout_name(lang, *kind),
                            FontId::proportional(11.5),
                            visuals.text_color(),
                        );

                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() {
                            clicked = Some(*kind);
                        }
                    }
                });
            }
            if let Some(kind) = clicked {
                if kind == app.layout.kind {
                    // Ein Klick auf das gewählte Layout stellt die Grundaufteilung wieder her.
                    app.layout.reset_custom();
                }
                app.layout.kind = kind;
            }

            ui.add_space(4.0);
            if ui
                .add_enabled(
                    app.layout.custom.is_some(),
                    egui::Button::new(tr(lang, Key::LayoutResetSplit)),
                )
                .clicked()
            {
                app.layout.reset_custom();
            }
            ui.weak(tr(lang, Key::LayoutHint));
            ui.add_space(6.0);
        });
}

// ------------------------------------------------------------------ Gewähltes Bild

fn image_section(ui: &mut egui::Ui, app: &CollageApp) {
    let lang = app.lang;
    egui::CollapsingHeader::new(egui::RichText::new(tr(lang, Key::SectionImage)).strong())
        .default_open(true)
        .show(ui, |ui| {
            let Some(asset) = app.selected.and_then(|id| app.assets.get(id)) else {
                ui.weak(tr(lang, Key::InspectorNoSelection));
                return;
            };
            egui::Grid::new("asset_info")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tr(lang, Key::FieldFile));
                    ui.add(egui::Label::new(&asset.file_name).wrap_mode(egui::TextWrapMode::Wrap));
                    ui.end_row();

                    ui.label(tr(lang, Key::FieldPath));
                    ui.add(
                        egui::Label::new(asset.path.display().to_string())
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                    ui.end_row();

                    match &asset.status {
                        AssetStatus::Ready => {
                            ui.label(tr(lang, Key::FieldSize));
                            ui.label(format!("{} × {} px", asset.width, asset.height));
                            ui.end_row();

                            ui.label(tr(lang, Key::FieldFormat));
                            ui.label(&asset.format);
                            ui.end_row();

                            ui.label(tr(lang, Key::FieldFileSize));
                            ui.label(format_bytes(asset.file_size));
                            ui.end_row();

                            ui.label(tr(lang, Key::FieldOrientation));
                            ui.label(asset.orientation.to_string());
                            ui.end_row();
                        }
                        AssetStatus::Loading => {
                            ui.label("");
                            ui.weak(tr(lang, Key::StateLoading));
                            ui.end_row();
                        }
                        AssetStatus::Failed(error) => {
                            ui.label(tr(lang, Key::StateError));
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(error).color(ui.visuals().error_fg_color),
                                )
                                .wrap_mode(egui::TextWrapMode::Wrap),
                            );
                            ui.end_row();
                        }
                    }
                });
        });
}
