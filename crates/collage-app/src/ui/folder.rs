//! Reiter „Ordner“ der Seitenleiste: Vorschaubilder der Fotos aus dem gemerkten Ordner.
//! Ein Klick fügt das Bild der Collage hinzu.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use collage_core::{tr, Key};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke};

use crate::app::CollageApp;
use crate::folder::FolderProblem;

const CELL: f32 = 88.0;
const NAME_HEIGHT: f32 = 16.0;
const GAP: f32 = 6.0;

pub fn show(ui: &mut egui::Ui, ctx: &egui::Context, app: &mut CollageApp) {
    let lang = app.lang;
    let mut add: Vec<PathBuf> = Vec::new();
    let mut open_dialog = false;
    let mut rescan = false;

    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                !app.dialog_open(),
                egui::Button::new(tr(lang, Key::FolderOpen)),
            )
            .clicked()
        {
            open_dialog = true;
        }
        if ui
            .add_enabled(
                app.folder.path.is_some(),
                egui::Button::new(tr(lang, Key::FolderRefresh)),
            )
            .clicked()
        {
            rescan = true;
        }
        let used: HashSet<&Path> = app
            .assets
            .items()
            .iter()
            .map(|a| a.path.as_path())
            .collect();
        let unused: Vec<PathBuf> = app
            .folder
            .files
            .iter()
            .filter(|p| !used.contains(p.as_path()))
            .cloned()
            .collect();
        let label = tr(lang, Key::FolderAddAll).replace("{}", &unused.len().to_string());
        if ui
            .add_enabled(!unused.is_empty(), egui::Button::new(label))
            .clicked()
        {
            add = unused;
        }
    });

    if let Some(path) = &app.folder.path {
        ui.add(egui::Label::new(egui::RichText::new(path.to_string_lossy()).weak()).truncate());
    }
    ui.separator();

    match &app.folder.problem {
        Some(FolderProblem::Missing) => {
            ui.colored_label(ui.visuals().error_fg_color, tr(lang, Key::FolderMissing));
        }
        Some(FolderProblem::Unreadable(error)) => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                tr(lang, Key::FolderUnreadable).replace("{}", error),
            );
        }
        None if app.folder.path.is_none() => {
            ui.weak(tr(lang, Key::FolderNone));
        }
        None if app.folder.files.is_empty() => {
            ui.weak(tr(lang, Key::FolderEmpty));
        }
        None => {
            if app.folder.truncated {
                ui.weak(
                    tr(lang, Key::FolderTruncated)
                        .replace("{}", &crate::folder::MAX_FILES.to_string()),
                );
            }
            grid(ui, ctx, app, &mut add);
        }
    }

    if rescan {
        app.folder.rescan();
    }
    if open_dialog {
        app.open_folder_dialog(ctx);
    }
    if !add.is_empty() {
        app.add_paths(ctx, add);
    }
}

fn grid(ui: &mut egui::Ui, ctx: &egui::Context, app: &mut CollageApp, add: &mut Vec<PathBuf>) {
    let lang = app.lang;
    let columns = (((ui.available_width() + GAP) / (CELL + GAP)).floor() as usize).max(1);
    let count = app.folder.files.len();
    let rows = count.div_ceil(columns);
    let row_height = CELL + NAME_HEIGHT;
    let used: HashSet<PathBuf> = app.assets.items().iter().map(|a| a.path.clone()).collect();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, row_height, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for index in row * columns..((row + 1) * columns).min(count) {
                        let path = app.folder.files[index].clone();
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(CELL, row_height), Sense::click());
                        let thumb_rect = Rect::from_min_size(rect.min, egui::vec2(CELL, CELL));
                        let painter = ui.painter();
                        let visuals = ui.visuals();
                        painter.rect_filled(thumb_rect, 4.0, visuals.extreme_bg_color);
                        if response.hovered() {
                            crate::ui::outline(
                                painter,
                                thumb_rect,
                                Stroke::new(2.0_f32, visuals.selection.stroke.color),
                            );
                        }
                        app.folder.request(ctx, index);
                        if let Some(texture) = app.folder.texture(index) {
                            let size = texture.size_vec2();
                            let scale = ((CELL - 6.0) / size.x).min((CELL - 6.0) / size.y);
                            painter.image(
                                texture.id(),
                                Rect::from_center_size(thumb_rect.center(), size * scale),
                                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else if app.folder.is_failed(index) {
                            painter.text(
                                thumb_rect.center(),
                                Align2::CENTER_CENTER,
                                "!",
                                FontId::proportional(26.0),
                                visuals.error_fg_color,
                            );
                        } else {
                            egui::Spinner::new().paint_at(ui, thumb_rect.shrink(30.0));
                        }
                        let painter = ui.painter();
                        if used.contains(&path) {
                            let badge = Rect::from_min_size(
                                thumb_rect.right_top() + egui::vec2(-20.0, 3.0),
                                egui::vec2(17.0, 17.0),
                            );
                            painter.rect_filled(badge, 8.5, Color32::from_rgb(40, 150, 80));
                            painter.text(
                                badge.center(),
                                Align2::CENTER_CENTER,
                                "✓",
                                FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                        }
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        painter.with_clip_rect(rect).text(
                            egui::pos2(rect.min.x + 2.0, thumb_rect.max.y + 2.0),
                            Align2::LEFT_TOP,
                            &name,
                            FontId::proportional(11.0),
                            ui.visuals().weak_text_color(),
                        );
                        let hint = if used.contains(&path) {
                            Key::FolderUsedHint
                        } else {
                            Key::FolderClickHint
                        };
                        if response
                            .on_hover_text(format!("{name}\n{}", tr(lang, hint)))
                            .clicked()
                        {
                            add.push(path);
                        }
                    }
                });
            }
        });
}
