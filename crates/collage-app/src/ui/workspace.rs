//! Zentraler Arbeitsbereich: Vorschau der Collage mit Rahmen, Abständen, Hintergrund und Texten.
//!
//! Die Vorschau zeichnet dieselbe Szene, die später der Export rendert (`collage-render`).
//! Bedienung: Ziehen verschiebt den Bildausschnitt, Umschalt + Ziehen tauscht Bilder, Texte lassen sich
//! ziehen, Mausrad zoomt die Ansicht, Alt + Mausrad zoomt den Bildausschnitt, mittlere Maustaste
//! verschiebt die Ansicht.

use collage_core::{tr, AssetId, AssetStatus, Key, TextAlign};
use collage_layout::{find_splitters, splitter_at, Splitter};
use collage_render::{
    aspect_of, build, clamp_offset_fraction, layout_area, Scene, SceneImageInput, SceneInput,
};
use eframe::egui::{self, Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::CollageApp;
use crate::ui::canvas::{self, DrawResources, Mapper};
use crate::ui::{fit_rect, outline};
use crate::view::Drag;

/// Was liegt unter dem Mauszeiger?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Text(u64),
    Image(usize),
    Nothing,
}

fn build_scene(app: &CollageApp) -> Scene {
    let images: Vec<SceneImageInput> = app
        .assets
        .items()
        .iter()
        .map(|asset| {
            let own = app.design.override_of(asset.id);
            SceneImageInput {
                size: if asset.is_ready() {
                    (asset.width, asset.height)
                } else {
                    (0, 0)
                },
                placement: app.design.placement(asset.id),
                border: own.border_width,
                radius: own.corner_radius,
            }
        })
        .collect();
    build(&SceneInput {
        canvas: app.layout.ratio,
        style: &app.design.style,
        cells: &app.layout.cells,
        images: &images,
        texts: &app.design.texts,
    })
}

/// Mindestgröße einer Fläche beim Verschieben einer Trennlinie (Anteil der Collagenbreite bzw. -höhe).
const MIN_CELL: f32 = 0.06;
/// Greifbereich einer Trennlinie in Bildschirmpunkten (zu jeder Seite).
const SPLIT_GRAB: f32 = 6.0;
/// Fangbereich der Hilfslinien beim Verschieben von Texten in Bildschirmpunkten.
const SNAP_PX: f32 = 7.0;

/// Position in den normierten Layout-Koordinaten (0..1 über die Fläche innerhalb des Außenrandes).
fn normalized(app: &CollageApp, m: &Mapper, pos: Pos2) -> (f32, f32) {
    let area = layout_area(app.layout.ratio, &app.design.style);
    let u = m.unit(pos);
    ((u.0 - area.x) / area.w, (u.1 - area.y) / area.h)
}

/// Trennlinie unter dem Zeiger (Texte haben Vorrang und werden vorher geprüft).
fn splitter_under(
    app: &CollageApp,
    m: &Mapper,
    splitters: &[Splitter],
    pos: Pos2,
) -> Option<usize> {
    let area = layout_area(app.layout.ratio, &app.design.style);
    let (nx, ny) = normalized(app, m, pos);
    let tol_x = SPLIT_GRAB / (area.w * m.scale).max(1.0);
    let tol_y = SPLIT_GRAB / (area.h * m.scale).max(1.0);
    splitter_at(splitters, nx, ny, tol_x, tol_y)
}

/// Bildschirmstrecke einer Trennlinie.
fn splitter_line(app: &CollageApp, m: &Mapper, s: &Splitter) -> [Pos2; 2] {
    let area = layout_area(app.layout.ratio, &app.design.style);
    if s.vertical {
        let x = area.x + s.pos * area.w;
        [
            m.pos((x, area.y + s.from * area.h)),
            m.pos((x, area.y + s.to * area.h)),
        ]
    } else {
        let y = area.y + s.pos * area.h;
        [
            m.pos((area.x + s.from * area.w, y)),
            m.pos((area.x + s.to * area.w, y)),
        ]
    }
}

fn hit_test(app: &CollageApp, scene: &Scene, m: &Mapper, pos: Pos2) -> Hit {
    // Texte liegen über den Bildern.
    if let Some((id, _)) = app
        .text_rects
        .iter()
        .rev()
        .find(|(_, rect)| rect.expand(3.0).contains(pos))
    {
        return Hit::Text(*id);
    }
    match scene.cell_at(m.unit(pos)) {
        Some(index) => Hit::Image(index),
        None => Hit::Nothing,
    }
}

pub fn show(ctx: &egui::Context, app: &mut CollageApp) {
    let lang = app.lang;
    egui::CentralPanel::default().show(ctx, |ui| {
        if app.assets.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new(tr(lang, Key::CentralDropHint))
                        .size(24.0)
                        .color(ui.visuals().weak_text_color()),
                );
            });
            return;
        }

        if app.passport.active {
            crate::ui::passport::show_central(ui, ctx, app);
            return;
        }

        let area = ui.available_rect_before_wrap();
        let response = ui.interact(area, ui.id().with("canvas"), Sense::click_and_drag());
        let visuals = ui.visuals().clone();

        // Lage der Collage in der Arbeitsfläche.
        let base = fit_rect(area.shrink(24.0), app.layout.ratio.value());
        let center = base.center() + Vec2::new(app.view.pan.0, app.view.pan.1);
        let canvas_rect = Rect::from_center_size(center, base.size() * app.view.zoom);

        let scene = build_scene(app);
        let mapper = Mapper {
            origin: canvas_rect.min,
            scale: canvas_rect.width() / scene.width.max(1e-6),
        };

        // ----------------------------------------------------------- Zeichnen
        let clip = canvas_rect.intersect(area);
        let painter = ui.painter_at(clip);
        let overlay = ui.painter_at(area);

        let bg_texture = app
            .bg_image
            .as_ref()
            .map(|bg| (bg.texture.id(), bg.texture.size_vec2()));
        canvas::draw_background(&painter, canvas_rect, &scene.background, bg_texture);

        let ids: Vec<AssetId> = app.assets.items().iter().map(|a| a.id).collect();
        let pixels_per_point = ctx.pixels_per_point();
        let frame = app.frame;
        let mut requests: Vec<(AssetId, f32)> = Vec::new();
        let rects = {
            let mut res = DrawResources {
                fonts: &mut app.fonts,
                ctx,
                frame,
            };
            let textures = &app.textures;
            let proxies = &mut app.proxies;
            let assets = &app.assets;
            canvas::draw_scene(
                &painter,
                &mapper,
                &scene,
                &mut res,
                visuals.error_fg_color,
                |image, xform| {
                    let id = *ids.get(image.index)?;
                    let needed = xform.width.max(xform.height) * mapper.scale * pixels_per_point;
                    requests.push((id, needed));
                    if let Some(proxy) = proxies.texture(id, frame) {
                        return Some(proxy.id());
                    }
                    textures.get(&id).map(|t| t.id())
                },
                |index| {
                    matches!(
                        assets.items().get(index).map(|a| &a.status),
                        Some(AssetStatus::Failed(_))
                    )
                },
            )
        };
        app.text_rects = rects;
        for (id, needed) in requests {
            app.request_proxy(ctx, id, needed);
        }

        outline(
            &overlay,
            canvas_rect,
            Stroke::new(1.0_f32, visuals.widgets.noninteractive.bg_stroke.color),
        );

        // ----------------------------------------------------------- Auswahl
        let selection = Stroke::new(3.0_f32, visuals.selection.stroke.color);
        if let Some(index) = app.selected.and_then(|id| app.assets.index_of(id)) {
            if let Some(image) = scene.images.iter().find(|i| i.index == index) {
                outline(&overlay, mapper.rect(image.outer), selection);
            }
        }
        if let Some(id) = app.selected_text {
            if let Some((_, rect)) = app.text_rects.iter().find(|(tid, _)| *tid == id) {
                outline(
                    &overlay,
                    rect.expand(4.0),
                    Stroke::new(1.5_f32, visuals.selection.stroke.color),
                );
            }
        }
        if let Drag::Swap { from, over } = app.drag {
            let swap_color = Color32::from_rgb(255, 170, 40);
            if let Some(image) = scene.images.iter().find(|i| i.index == from) {
                outline(
                    &overlay,
                    mapper.rect(image.outer),
                    Stroke::new(3.0_f32, swap_color.gamma_multiply(0.6)),
                );
            }
            if let Some(image) = over.and_then(|o| scene.images.iter().find(|i| i.index == o)) {
                outline(
                    &overlay,
                    mapper.rect(image.outer),
                    Stroke::new(4.0_f32, swap_color),
                );
            }
        }

        // Hilfslinien beim Verschieben eines Textes: Mitte immer schwach, aktive Linie kräftig.
        if matches!(app.drag, Drag::Text { .. }) {
            let weak = Stroke::new(1.0_f32, visuals.weak_text_color().gamma_multiply(0.6));
            let strong = Stroke::new(1.5_f32, visuals.selection.stroke.color);
            let snap = app.text_snap;
            let vertical = |nx: f32| {
                [
                    mapper.pos((nx * scene.width, 0.0)),
                    mapper.pos((nx * scene.width, scene.height)),
                ]
            };
            let horizontal = |ny: f32| {
                [
                    mapper.pos((0.0, ny * scene.height)),
                    mapper.pos((scene.width, ny * scene.height)),
                ]
            };
            if snap.x != Some(0.5) {
                painter.line_segment(vertical(0.5), weak);
            }
            if snap.y != Some(0.5) {
                painter.line_segment(horizontal(0.5), weak);
            }
            if let Some(x) = snap.x {
                painter.line_segment(vertical(x), strong);
            }
            if let Some(y) = snap.y {
                painter.line_segment(horizontal(y), strong);
            }
        }

        // Trennlinie hervorheben (beim Überfahren und beim Ziehen).
        if app.assets.len() > 1 {
            let hovered_line = match app.drag {
                Drag::Split { splitter } => Some(splitter),
                Drag::None => response
                    .hover_pos()
                    .filter(|pos| !matches!(hit_test(app, &scene, &mapper, *pos), Hit::Text(_)))
                    .and_then(|pos| {
                        let lines = find_splitters(&app.layout.cells);
                        splitter_under(app, &mapper, &lines, pos).map(|i| lines[i])
                    }),
                _ => None,
            };
            if let Some(line) = hovered_line {
                overlay.line_segment(
                    splitter_line(app, &mapper, &line),
                    Stroke::new(3.0_f32, visuals.selection.stroke.color),
                );
            }
        }

        // ------------------------------------------------------ Interaktion
        handle_input(ctx, app, &response, &scene, &mapper, area);
        edit_overlay(ui, ctx, app, &scene, &mapper);
    });

    // Overlay über dem gesamten Fenster, solange Dateien darüber gezogen werden.
    if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("drop_overlay"),
        ));
        let screen = ctx.screen_rect();
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha(170));
        painter.text(
            screen.center(),
            Align2::CENTER_CENTER,
            tr(lang, Key::CentralDropOverlay),
            FontId::proportional(30.0),
            Color32::WHITE,
        );
    }
}

fn select_hit(app: &mut CollageApp, hit: Hit) {
    match hit {
        Hit::Text(id) => app.selected_text = Some(id),
        Hit::Image(index) => {
            if let Some(asset) = app.assets.items().get(index) {
                app.selected = Some(asset.id);
                app.selected_text = None;
            }
        }
        Hit::Nothing => {
            // Ein Klick ins Leere (auch neben die Collage) hebt die Auswahl auf.
            app.selected = None;
            app.selected_text = None;
        }
    }
}

/// Bearbeitung eines Textes direkt in der Vorschau (Doppelklick, Enter oder F2). Beenden mit Esc,
/// Strg + Enter oder Klick außerhalb. Ein leer gelassener Text wird entfernt.
fn edit_overlay(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    app: &mut CollageApp,
    scene: &Scene,
    m: &Mapper,
) {
    let Some(id) = app.editing_text else {
        return;
    };
    let Some(scene_text) = scene.texts.iter().find(|t| t.id == id) else {
        app.editing_text = None;
        return;
    };
    let frame = app.frame;
    let font = {
        let mut res = DrawResources {
            fonts: &mut app.fonts,
            ctx,
            frame,
        };
        canvas::text_font(scene_text, m, &mut res).unwrap_or_else(|| FontId::proportional(16.0))
    };
    // Rechteck des Textes im letzten Bild; bei leerem Text ein kleines Rechteck am Anker.
    let rect = app
        .text_rects
        .iter()
        .find(|(tid, _)| *tid == id)
        .map(|(_, r)| *r)
        .unwrap_or_else(|| {
            Rect::from_center_size(m.pos(scene_text.anchor), Vec2::new(40.0, font.size * 1.4))
        });
    let width = (rect.width() + 32.0).max(200.0);
    let height = (rect.height() + 12.0).max(font.size * 1.6);
    let left = match scene_text.align {
        TextAlign::Left => rect.min.x - 6.0,
        TextAlign::Center => rect.center().x - width / 2.0,
        TextAlign::Right => rect.max.x + 6.0 - width,
    };
    let edit_rect = Rect::from_min_size(
        Pos2::new(left, rect.center().y - height / 2.0),
        Vec2::new(width, height),
    );
    let halign = match scene_text.align {
        TextAlign::Left => egui::Align::LEFT,
        TextAlign::Center => egui::Align::Center,
        TextAlign::Right => egui::Align::RIGHT,
    };
    let edit_id = egui::Id::new(("text-edit", id));

    let first = std::mem::take(&mut app.edit_pending_focus);
    let Some(item) = app.design.text_mut(id) else {
        app.editing_text = None;
        return;
    };
    if first {
        // Fokus setzen und den ganzen Text markieren, damit Tippen ihn ersetzt.
        let mut state = egui::TextEdit::load_state(ctx, edit_id).unwrap_or_default();
        let end = item.text.chars().count();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(end),
            )));
        state.store(ctx, edit_id);
        ctx.memory_mut(|mem| mem.request_focus(edit_id));
    }
    let response = ui.put(
        edit_rect,
        egui::TextEdit::multiline(&mut item.text)
            .id(edit_id)
            .font(font)
            .desired_width(width)
            .desired_rows(1)
            .horizontal_align(halign),
    );
    let finish = !first
        && (response.lost_focus()
            || ctx.input(|i| {
                i.key_pressed(egui::Key::Escape)
                    || (i.modifiers.command && i.key_pressed(egui::Key::Enter))
            }));
    if finish {
        item.text = item.text.trim_end_matches(['\n', '\r']).to_owned();
        let empty = item.text.trim().is_empty();
        app.editing_text = None;
        ctx.memory_mut(|mem| mem.surrender_focus(edit_id));
        if empty {
            app.remove_text(id);
        }
    }
}

fn handle_input(
    ctx: &egui::Context,
    app: &mut CollageApp,
    response: &egui::Response,
    scene: &Scene,
    m: &Mapper,
    area: Rect,
) {
    let hover = response.hover_pos();
    let pointer = response.interact_pointer_pos().or(hover);

    // Doppelklick auf einen Text: direkt in der Vorschau bearbeiten.
    if response.double_clicked_by(PointerButton::Primary) {
        if let Some(pos) = pointer {
            if let Hit::Text(id) = hit_test(app, scene, m, pos) {
                app.start_text_edit(id);
            }
        }
    }
    let shift = ctx.input(|i| i.modifiers.shift);
    let alt = ctx.input(|i| i.modifiers.alt);
    let ctrl = ctx.input(|i| i.modifiers.command);

    // --- Ansicht verschieben (mittlere Maustaste)
    if response.dragged_by(PointerButton::Middle) {
        let delta = response.drag_delta();
        app.view.pan.0 += delta.x;
        app.view.pan.1 += delta.y;
    }

    // --- Mausrad: Ansicht zoomen oder (mit Alt) Bildausschnitt zoomen
    if response.hovered() {
        let (scroll, pinch) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        if let Some(pos) = hover {
            if alt && scroll != 0.0 {
                if let Hit::Image(index) = hit_test(app, scene, m, pos) {
                    if let Some(id) = app.assets.items().get(index).map(|a| a.id) {
                        let mut placement = app.design.placement(id);
                        placement.set_zoom(placement.zoom * (scroll * 0.002).exp());
                        app.design.set_placement(id, placement);
                        app.selected = Some(id);
                    }
                }
            } else {
                let factor = (scroll * 0.0015).exp() * pinch;
                if (factor - 1.0).abs() > 1e-6 {
                    let center = area.center();
                    app.view
                        .zoom_by(factor, (pos.x, pos.y), (center.x, center.y));
                }
            }
        }
    }

    // --- Linke Maustaste: Auswahl und Ziehen
    if response.drag_started_by(PointerButton::Primary) {
        if let Some(pos) = pointer {
            let hit = hit_test(app, scene, m, pos);
            let lines = if matches!(hit, Hit::Text(_)) || app.assets.len() < 2 {
                Vec::new()
            } else {
                find_splitters(&app.layout.cells)
            };
            // Der Zeiger hat sich beim Start des Ziehens schon etwas bewegt: vom Druckpunkt aus prüfen.
            let origin = ctx.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            if let Some(index) = splitter_under(app, m, &lines, origin) {
                // Trennlinie ziehen: Auswahl bleibt unverändert.
                app.drag = Drag::Split {
                    splitter: lines[index],
                };
            } else {
                select_hit(app, hit);
                app.drag = match hit {
                    Hit::Text(id) => {
                        let raw = app
                            .design
                            .texts
                            .iter()
                            .find(|t| t.id == id)
                            .map_or((0.5, 0.5), |t| (t.x, t.y));
                        Drag::Text { id, raw }
                    }
                    Hit::Image(index) => {
                        let has_photo = scene
                            .images
                            .iter()
                            .any(|i| i.index == index && i.xform.is_some());
                        let adjusted = app.assets.items().get(index).is_some_and(|asset| {
                            let p = app.design.placement(asset.id);
                            p.zoom > 1.001 || p.offset_x != 0.0 || p.offset_y != 0.0
                        });
                        // Umschalt: immer tauschen, Strg: immer Ausschnitt verschieben. Sonst
                        // verschiebt Ziehen den Ausschnitt nur bei gezoomten/verschobenen Bildern.
                        if shift || !has_photo || (!ctrl && !adjusted) {
                            Drag::Swap {
                                from: index,
                                over: Some(index),
                            }
                        } else {
                            Drag::Crop { index }
                        }
                    }
                    Hit::Nothing => Drag::None,
                };
            }
        }
    } else if response.clicked_by(PointerButton::Primary) {
        if let Some(pos) = pointer {
            let hit = hit_test(app, scene, m, pos);
            select_hit(app, hit);
        }
    }

    if response.dragged_by(PointerButton::Primary) {
        let delta = response.drag_delta();
        match app.drag {
            Drag::Crop { index } => {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                drag_crop(app, scene, m, index, delta);
            }
            Drag::Text { id, raw } => {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                let size =
                    Vec2::new(scene.width * m.scale, scene.height * m.scale).max(Vec2::splat(1.0));
                let raw = (
                    (raw.0 + delta.x / size.x).clamp(0.0, 1.0),
                    (raw.1 + delta.y / size.y).clamp(0.0, 1.0),
                );
                // Größe des Textblocks aus dem letzten Bild, um dessen Ränder und Mitte zu fangen.
                let block = app
                    .text_rects
                    .iter()
                    .find(|(tid, _)| *tid == id)
                    .map(|(_, r)| (r.width() / size.x, r.height() / size.y));
                let align = app
                    .design
                    .texts
                    .iter()
                    .find(|t| t.id == id)
                    .map(|t| t.align);
                let (pos, snap) = match (block, align) {
                    // Alt gedrückt: freies Verschieben ohne Einrasten.
                    (Some(block), Some(align)) if !alt => collage_core::snap_text(
                        raw,
                        align,
                        block,
                        (SNAP_PX / size.x, SNAP_PX / size.y),
                    ),
                    _ => (raw, collage_core::TextSnap::default()),
                };
                if let Some(item) = app.design.text_mut(id) {
                    item.x = pos.0.clamp(0.0, 1.0);
                    item.y = pos.1.clamp(0.0, 1.0);
                }
                app.text_snap = snap;
                app.drag = Drag::Text { id, raw };
            }
            Drag::Split { splitter } => {
                ctx.set_cursor_icon(if splitter.vertical {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                });
                if let Some(pos) = pointer {
                    let (nx, ny) = normalized(app, m, pos);
                    let target = if splitter.vertical { nx } else { ny };
                    let at = app.layout.move_split(&splitter, target, MIN_CELL);
                    app.drag = Drag::Split {
                        splitter: Splitter {
                            pos: at,
                            ..splitter
                        },
                    };
                }
            }
            Drag::Swap { from, .. } => {
                ctx.set_cursor_icon(egui::CursorIcon::Move);
                let over = pointer.and_then(|pos| scene.cell_at(m.unit(pos)));
                app.drag = Drag::Swap { from, over };
            }
            Drag::None => {}
        }
    } else if let Some(pos) = hover {
        // Hinweis durch den Mauszeiger, wenn nichts gezogen wird.
        let hit = hit_test(app, scene, m, pos);
        let line = if !matches!(hit, Hit::Text(_)) && app.assets.len() > 1 {
            let lines = find_splitters(&app.layout.cells);
            splitter_under(app, m, &lines, pos).map(|index| lines[index])
        } else {
            None
        };
        if let Some(line) = line {
            ctx.set_cursor_icon(if line.vertical {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::ResizeVertical
            });
        } else if matches!(hit, Hit::Text(_) | Hit::Image(_)) {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
    }

    if response.drag_stopped() {
        if let Drag::Swap {
            from,
            over: Some(over),
        } = app.drag
        {
            if over != from {
                app.swap_images(from, over);
            }
        }
        app.drag = Drag::None;
        app.text_snap = collage_core::TextSnap::default();
    }
}

/// Verschiebt den Bildausschnitt um `delta` Bildschirmpunkte.
fn drag_crop(app: &mut CollageApp, scene: &Scene, m: &Mapper, index: usize, delta: Vec2) {
    let Some(asset) = app.assets.items().get(index) else {
        return;
    };
    let Some(image) = scene.images.iter().find(|i| i.index == index) else {
        return;
    };
    let (id, aspect) = (asset.id, aspect_of(asset.width, asset.height));
    let inner = image.inner;
    let (w, h) = (inner.w * m.scale, inner.h * m.scale);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let mut placement = app.design.placement(id);
    // Ausgangspunkt ist die tatsächlich wirkende (begrenzte) Verschiebung.
    let (x, y) = clamp_offset_fraction(&placement, aspect, inner);
    placement.offset_x = x + delta.x / w;
    placement.offset_y = y + delta.y / h;
    let (x, y) = clamp_offset_fraction(&placement, aspect, inner);
    placement.offset_x = x;
    placement.offset_y = y;
    app.design.set_placement(id, placement);
}
