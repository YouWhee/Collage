//! Linke Seitenleiste: Bilderliste mit Thumbnails, Neuordnung per Drag & Drop,
//! Entfernen und Austauschen.

use collage_core::{format_bytes, tr, AssetId, AssetStatus, Key};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke};

use crate::app::CollageApp;

const ROW_HEIGHT: f32 = 68.0;
const THUMB_SIZE: f32 = 56.0;
const BUTTON_COLUMN: f32 = 90.0;

/// Aktionen werden während des Zeichnens gesammelt und danach angewendet,
/// damit die Liste beim Zeichnen nicht verändert wird.
enum RowAction {
    Select(AssetId),
    Remove(AssetId),
    Replace(AssetId),
    StartDrag(AssetId),
}

/// Reiter der Seitenleiste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Images,
    Folder,
}

pub fn show(ctx: &egui::Context, app: &mut CollageApp) {
    let lang = app.lang;
    egui::SidePanel::left("images_panel")
        .resizable(true)
        .default_width(310.0)
        .width_range(250.0..=560.0)
        .show(ctx, |ui| {
            ui.add_space(6.0);
            let image_count = app.assets.len();
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut app.sidebar_tab,
                    SidebarTab::Images,
                    format!("{} ({image_count})", tr(lang, Key::SidebarImages)),
                );
                ui.selectable_value(
                    &mut app.sidebar_tab,
                    SidebarTab::Folder,
                    tr(lang, Key::SidebarFolder),
                );
            });
            ui.separator();
            if app.sidebar_tab == SidebarTab::Folder {
                crate::ui::folder::show(ui, ctx, app);
                return;
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !app.dialog_open(),
                        egui::Button::new(tr(lang, Key::ToolAddImages)),
                    )
                    .clicked()
                {
                    app.open_add_dialog(ctx);
                }
                if ui
                    .add_enabled(
                        !app.dialog_open(),
                        egui::Button::new(tr(lang, Key::FolderOpen)),
                    )
                    .clicked()
                {
                    app.open_folder_dialog(ctx);
                }
            });
            ui.separator();

            if app.assets.is_empty() {
                ui.weak(tr(lang, Key::SidebarEmpty));
                return;
            }

            let dragging = app.drag_from;
            let dialog_open = app.dialog_open();
            let pointer = ctx.input(|i| i.pointer.hover_pos());
            let mut actions: Vec<RowAction> = Vec::new();
            let mut drop_target: Option<usize> = None;

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, asset) in app.assets.items().iter().enumerate() {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), ROW_HEIGHT),
                            Sense::hover(),
                        );
                        let main_rect = Rect::from_min_max(
                            rect.min,
                            egui::pos2(rect.max.x - BUTTON_COLUMN, rect.max.y),
                        );
                        let response = ui.interact(
                            main_rect,
                            ui.id().with(("asset_row", asset.id)),
                            Sense::click_and_drag(),
                        );

                        if response.clicked() {
                            actions.push(RowAction::Select(asset.id));
                        }
                        if response.drag_started() {
                            actions.push(RowAction::StartDrag(asset.id));
                        }
                        if dragging.is_some() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        } else if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }

                        let visuals = ui.visuals().clone();
                        let painter = ui.painter().clone();

                        // Hintergrund
                        if dragging == Some(asset.id) {
                            painter.rect_filled(rect, 4.0, visuals.widgets.active.weak_bg_fill);
                        } else if app.selected == Some(asset.id) {
                            painter.rect_filled(rect, 4.0, visuals.selection.bg_fill);
                        } else if response.hovered() {
                            painter.rect_filled(rect, 4.0, visuals.widgets.hovered.weak_bg_fill);
                        }

                        // Thumbnail
                        let thumb_rect = Rect::from_min_size(
                            rect.min + egui::vec2(4.0, 6.0),
                            egui::vec2(THUMB_SIZE, THUMB_SIZE),
                        );
                        match (&asset.status, app.textures.get(&asset.id)) {
                            (AssetStatus::Ready, Some(texture)) => {
                                let size = texture.size_vec2();
                                let scale = (THUMB_SIZE / size.x).min(THUMB_SIZE / size.y);
                                let image_rect =
                                    Rect::from_center_size(thumb_rect.center(), size * scale);
                                painter.image(
                                    texture.id(),
                                    image_rect,
                                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            (AssetStatus::Failed(_), _) => {
                                painter.text(
                                    thumb_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "!",
                                    FontId::proportional(28.0),
                                    visuals.error_fg_color,
                                );
                            }
                            _ => {
                                egui::Spinner::new().paint_at(ui, thumb_rect.shrink(14.0));
                            }
                        }

                        // Texte (an der Zeilenbreite abgeschnitten)
                        let text_painter = painter.with_clip_rect(main_rect);
                        let text_x = thumb_rect.max.x + 10.0;
                        let weak = visuals.weak_text_color();
                        text_painter.text(
                            egui::pos2(text_x, rect.min.y + 8.0),
                            Align2::LEFT_TOP,
                            &asset.file_name,
                            FontId::proportional(14.0),
                            visuals.text_color(),
                        );
                        let (line2, line2_color) = match &asset.status {
                            AssetStatus::Ready => (
                                format!("{} × {} px · {}", asset.width, asset.height, asset.format),
                                weak,
                            ),
                            AssetStatus::Loading => (tr(lang, Key::StateLoading).to_owned(), weak),
                            AssetStatus::Failed(error) => (
                                format!("{}: {error}", tr(lang, Key::StateError)),
                                visuals.error_fg_color,
                            ),
                        };
                        text_painter.text(
                            egui::pos2(text_x, rect.min.y + 28.0),
                            Align2::LEFT_TOP,
                            line2,
                            FontId::proportional(12.0),
                            line2_color,
                        );
                        if asset.is_ready() {
                            text_painter.text(
                                egui::pos2(text_x, rect.min.y + 44.0),
                                Align2::LEFT_TOP,
                                format_bytes(asset.file_size),
                                FontId::proportional(12.0),
                                weak,
                            );
                        }

                        // Schaltflächen rechts (von Hand gezeichnet, damit der Layout-Cursor unberührt bleibt)
                        let button_rect = Rect::from_min_size(
                            egui::pos2(rect.max.x - BUTTON_COLUMN + 4.0, rect.min.y + 6.0),
                            egui::vec2(BUTTON_COLUMN - 8.0, 26.0),
                        );
                        if small_button(
                            ui,
                            button_rect,
                            ("replace", asset.id),
                            tr(lang, Key::BtnReplace),
                            !dialog_open,
                        ) {
                            actions.push(RowAction::Replace(asset.id));
                        }
                        if small_button(
                            ui,
                            button_rect.translate(egui::vec2(0.0, 30.0)),
                            ("remove", asset.id),
                            tr(lang, Key::BtnRemove),
                            true,
                        ) {
                            actions.push(RowAction::Remove(asset.id));
                        }

                        // Einfügemarke beim Verschieben
                        if dragging.is_some() {
                            if let Some(pos) = pointer.filter(|p| rect.contains(*p)) {
                                let (target, y) = if pos.y < rect.center().y {
                                    (index, rect.top())
                                } else {
                                    (index + 1, rect.bottom())
                                };
                                drop_target = Some(target);
                                painter.hline(
                                    rect.x_range(),
                                    y,
                                    Stroke::new(2.0_f32, visuals.selection.stroke.color),
                                );
                            }
                        }
                    }
                });

            for action in actions {
                match action {
                    RowAction::Select(id) => app.selected = Some(id),
                    RowAction::Remove(id) => app.remove_asset(id),
                    RowAction::Replace(id) => app.open_replace_dialog(ctx, id),
                    RowAction::StartDrag(id) => app.drag_from = Some(id),
                }
            }

            if let Some(from_id) = app.drag_from {
                if ctx.input(|i| i.pointer.any_released()) {
                    if let (Some(to), Some(from)) = (drop_target, app.assets.index_of(from_id)) {
                        app.assets.move_item(from, to);
                    }
                    app.drag_from = None;
                }
            }
        });
}

/// Kleine Schaltfläche an fester Position. Gibt `true` zurück, wenn sie geklickt wurde.
fn small_button(
    ui: &egui::Ui,
    rect: Rect,
    id_source: (&str, AssetId),
    label: &str,
    enabled: bool,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.id().with(id_source), sense);
    let style = ui.visuals().widgets.style(&response);
    let text_color = if enabled {
        style.fg_stroke.color
    } else {
        ui.visuals().weak_text_color()
    };
    ui.painter().rect_filled(rect, 4.0, style.weak_bg_fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.0),
        text_color,
    );
    enabled && response.clicked()
}
