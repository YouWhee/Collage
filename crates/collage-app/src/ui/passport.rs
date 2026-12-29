//! Ausweismodus: Ausrichten des Fotos mit Schablone, Ansicht des Bogens und Einstellungen.

use collage_core::passport::{
    mm_text, GRID_MAX, PAGE_PRESETS, PHOTO_PRESETS, SIZE_MAX, SIZE_MIN, SPACE_MAX,
};
use collage_core::{tr, AssetStatus, Key, Language, PassportTemplate, ZOOM_MAX};
use collage_render::{aspect_of, clamp_offset_fraction, Scene};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};

use crate::app::CollageApp;
use crate::passport::{ratio_of, PassportView};
use crate::ui::canvas::{self, DrawResources, Mapper};
use crate::ui::{fit_rect, outline};

/// Zehntelmillimeter (auch negativ) als Text mit Komma bzw. Punkt.
fn mm(lang: Language, tenths: i32) -> String {
    let text = format!("{:.1}", tenths as f32 / 10.0);
    match lang {
        Language::De => text.replace('.', ","),
        _ => text,
    }
}

// ------------------------------------------------------------------ Arbeitsbereich

pub fn show_central(ui: &mut egui::Ui, ctx: &egui::Context, app: &mut CollageApp) {
    let lang = app.lang;
    app.force_fill_mode();
    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut app.passport.view,
            PassportView::Align,
            tr(lang, Key::PassViewAlign),
        );
        ui.selectable_value(
            &mut app.passport.view,
            PassportView::Sheet,
            tr(lang, Key::PassViewSheet),
        );
        if app.passport.view == PassportView::Align {
            ui.weak(tr(lang, Key::PassHintAlign));
        }
    });
    ui.separator();

    let view = app.passport.view;
    let scene = match view {
        PassportView::Align => app.passport_align_scene(),
        PassportView::Sheet => app.passport_sheet_scene(),
    };
    let Some(scene) = scene else {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new(tr(lang, Key::PassNoPhoto))
                    .size(20.0)
                    .color(ui.visuals().weak_text_color()),
            );
        });
        return;
    };

    let area = ui.available_rect_before_wrap();
    let response = ui.interact(area, ui.id().with("passport_canvas"), Sense::drag());
    let visuals = ui.visuals().clone();
    let canvas_rect = fit_rect(area.shrink(24.0), scene.width / scene.height.max(1e-6));
    let mapper = Mapper {
        origin: canvas_rect.min,
        scale: canvas_rect.width() / scene.width.max(1e-6),
    };

    // ----------------------------------------------------------- Zeichnen
    let painter = ui.painter_at(canvas_rect.intersect(area));
    let overlay = ui.painter_at(area);
    canvas::draw_background(&painter, canvas_rect, &scene.background, None);

    let photo = app.passport_photo().and_then(|i| app.assets.items().get(i));
    let photo_id = photo.map(|a| a.id);
    let failed = photo.is_some_and(|a| matches!(a.status, AssetStatus::Failed(_)));
    let pixels_per_point = ctx.pixels_per_point();
    let frame = app.frame;
    let mut requests: Vec<(collage_core::AssetId, f32)> = Vec::new();
    {
        let mut res = DrawResources {
            fonts: &mut app.fonts,
            ctx,
            frame,
        };
        let textures = &app.textures;
        let proxies = &mut app.proxies;
        canvas::draw_scene(
            &painter,
            &mapper,
            &scene,
            &mut res,
            visuals.error_fg_color,
            |_, xform| {
                let id = photo_id?;
                let needed = xform.width.max(xform.height) * mapper.scale * pixels_per_point;
                requests.push((id, needed));
                if let Some(proxy) = proxies.texture(id, frame) {
                    return Some(proxy.id());
                }
                textures.get(&id).map(|t| t.id())
            },
            |_| failed,
        );
    }
    for (id, needed) in requests {
        app.request_proxy(ctx, id, needed);
    }

    match view {
        PassportView::Align => {
            if app.passport.show_template {
                let sheet = app.passport.sheet;
                let tpl = PassportTemplate::for_photo(sheet.photo_w, sheet.photo_h);
                draw_template(&overlay, canvas_rect, &tpl, lang);
            }
            align_input(ctx, app, &response, &scene, &mapper);
        }
        PassportView::Sheet if app.passport.sheet.outline => {
            // Vorschau des Rahmens: immer 1 Bildschirmpixel, unabhängig vom Zoom.
            let line = Stroke::new(1.0_f32, Color32::from_gray(160));
            for image in &scene.images {
                outline(&overlay, mapper.rect(image.outer), line);
            }
        }
        PassportView::Sheet => {}
    }
    outline(
        &overlay,
        canvas_rect,
        Stroke::new(1.0_f32, visuals.widgets.noninteractive.bg_stroke.color),
    );
}

/// Ziehen verschiebt das Foto, Mausrad bzw. Zoomgeste zoomt.
fn align_input(
    ctx: &egui::Context,
    app: &mut CollageApp,
    response: &egui::Response,
    scene: &Scene,
    m: &Mapper,
) {
    let Some(asset) = app.passport_photo().and_then(|i| app.assets.items().get(i)) else {
        return;
    };
    let (id, aspect) = (asset.id, aspect_of(asset.width, asset.height));
    let Some(image) = scene.images.first() else {
        return;
    };
    let inner = image.inner;
    let mut placement = app.design.placement(id);
    let before = placement;

    if response.dragged_by(egui::PointerButton::Primary) {
        let delta = response.drag_delta();
        let (w, h) = (inner.w * m.scale, inner.h * m.scale);
        if w > 0.0 && h > 0.0 {
            let (x, y) = clamp_offset_fraction(&placement, aspect, inner);
            placement.offset_x = x + delta.x / w;
            placement.offset_y = y + delta.y / h;
            let (x, y) = clamp_offset_fraction(&placement, aspect, inner);
            placement.offset_x = x;
            placement.offset_y = y;
        }
    }
    if response.hovered() {
        let (scroll, pinch) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = (scroll * 0.002).exp() * pinch;
        if (factor - 1.0).abs() > 1e-6 {
            placement.set_zoom(placement.zoom * factor);
            let (x, y) = clamp_offset_fraction(&placement, aspect, inner);
            placement.offset_x = x;
            placement.offset_y = y;
        }
    }
    if placement != before {
        app.design.set_placement(id, placement);
    }
}

fn ellipse(center: Pos2, rx: f32, ry: f32) -> Vec<Pos2> {
    const N: usize = 72;
    (0..N)
        .map(|i| {
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            Pos2::new(center.x + rx * a.cos(), center.y + ry * a.sin())
        })
        .collect()
}

fn label(painter: &egui::Painter, pos: Pos2, align: Align2, text: &str, color: Color32) {
    let font = FontId::proportional(13.0);
    painter.text(
        pos + Vec2::new(1.0, 1.0),
        align,
        text,
        font.clone(),
        Color32::from_black_alpha(200),
    );
    painter.text(pos, align, text, font, color);
}

/// Zeichnet die Schablone über das Foto (`rect` ist die Bildfläche).
fn draw_template(painter: &egui::Painter, rect: Rect, tpl: &PassportTemplate, lang: Language) {
    let k = rect.width() / tpl.photo_w.max(1e-3);
    let at = |x: f32, y: f32| Pos2::new(rect.min.x + x * k, rect.min.y + y * k);
    let head = Color32::from_rgb(235, 45, 120);
    let eyes = Color32::from_rgb(255, 200, 0);
    let axis = Color32::from_white_alpha(170);

    // Augenbereich.
    let band = Rect::from_min_max(at(0.0, tpl.eyes_top), at(tpl.photo_w, tpl.eyes_bottom));
    painter.rect_filled(band, 0.0, eyes.gamma_multiply(0.22));
    painter.line_segment(
        [band.left_top(), band.right_top()],
        Stroke::new(1.5_f32, eyes),
    );
    painter.line_segment(
        [band.left_bottom(), band.right_bottom()],
        Stroke::new(1.5_f32, eyes),
    );
    label(
        painter,
        band.left_top() + Vec2::new(6.0, -3.0),
        Align2::LEFT_BOTTOM,
        tr(lang, Key::PassTplEyes),
        eyes,
    );

    // Mittelachse und waagerechte Mittellinie.
    painter.line_segment(
        [at(tpl.center_x(), 0.0), at(tpl.center_x(), tpl.photo_h)],
        Stroke::new(1.0_f32, axis),
    );
    painter.line_segment(
        [at(0.0, tpl.middle_y()), at(tpl.photo_w, tpl.middle_y())],
        Stroke::new(1.0_f32, axis.gamma_multiply(0.6)),
    );

    // Größter und kleinster zulässiger Kopf.
    let center = at(tpl.center_x(), tpl.head_center_y());
    for (height, width) in [(tpl.head_max, 2.0_f32), (tpl.head_min, 1.2_f32)] {
        let (rx, ry) = tpl.head_radii(height);
        painter.add(Shape::closed_line(
            ellipse(center, rx * k, ry * k),
            Stroke::new(width, head),
        ));
    }

    // Kinnlinien (größter und kleinster Kopf).
    let chin_max = tpl.head_top + tpl.head_max;
    let chin_min = tpl.head_center_y() + tpl.head_min / 2.0;
    for y in [chin_max, chin_min] {
        painter.line_segment(
            [at(0.0, y), at(tpl.photo_w, y)],
            Stroke::new(1.0_f32, head.gamma_multiply(0.8)),
        );
    }

    // Beschriftungen rechtsbündig: Gesichtshöhen oben, Kinn unten.
    let tenths = |v: f32| mm_text((v * 10.0).round() as u32);
    let right = |y: f32| at(tpl.photo_w - 1.5, y);
    let max_text = tr(lang, Key::PassTplHeadMax).replacen("{}", &tenths(tpl.head_max), 1);
    let min_text = tr(lang, Key::PassTplHeadMin).replacen("{}", &tenths(tpl.head_min), 1);
    let chin_text = tr(lang, Key::PassTplChin)
        .replacen("{}", &tenths(chin_min), 1)
        .replacen("{}", &tenths(chin_max), 1);
    label(painter, right(1.0), Align2::RIGHT_TOP, &max_text, head);
    label(
        painter,
        right(1.0) + Vec2::new(0.0, 18.0),
        Align2::RIGHT_TOP,
        &min_text,
        head,
    );
    label(
        painter,
        right(tpl.photo_h - 1.0),
        Align2::RIGHT_BOTTOM,
        &chin_text,
        head,
    );
}

// ------------------------------------------------------------------ Seitenleiste

/// Eingabefeld für Zehntelmillimeter; `true`, wenn der Wert geändert wurde.
fn mm_drag(ui: &mut egui::Ui, value: &mut u32, min: u32, max: u32) -> bool {
    let mut v = *value as f64 / 10.0;
    let response = ui.add(
        egui::DragValue::new(&mut v)
            .speed(0.1)
            .range(min as f64 / 10.0..=max as f64 / 10.0)
            .fixed_decimals(1)
            .suffix(" mm"),
    );
    if response.changed() {
        *value = (v * 10.0).round().max(0.0) as u32;
        true
    } else {
        false
    }
}

pub fn show_panel(ctx: &egui::Context, app: &mut CollageApp) {
    let lang = app.lang;
    egui::SidePanel::right("passport_panel")
        .resizable(true)
        .default_width(330.0)
        .width_range(270.0..=480.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(6.0);
                ui.heading(tr(lang, Key::PassTitle));
                ui.separator();
                photo_section(ui, app);
                ui.add_space(8.0);
                sheet_section(ui, app);
            });
        });
}

fn photo_section(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    ui.label(egui::RichText::new(tr(lang, Key::PassPhoto)).strong());
    let Some(asset) = app.passport_photo().and_then(|i| app.assets.items().get(i)) else {
        ui.weak(tr(lang, Key::PassNoPhoto));
        return;
    };
    let id = asset.id;
    let name = asset
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    ui.label(name);

    let mut placement = app.design.placement(id);
    let before = placement;
    let mut zoom = placement.zoom;
    if ui
        .add(
            egui::Slider::new(&mut zoom, 1.0..=ZOOM_MAX)
                .logarithmic(true)
                .text(tr(lang, Key::PassZoom)),
        )
        .changed()
    {
        placement.set_zoom(zoom);
    }
    let mut rotation = placement.rotation;
    if ui
        .add(
            egui::Slider::new(&mut rotation, -30.0..=30.0)
                .fixed_decimals(1)
                .suffix("°")
                .text(tr(lang, Key::PassRotation)),
        )
        .changed()
    {
        placement.set_rotation(rotation);
    }
    if placement != before {
        app.design.set_placement(id, placement);
    }
    ui.horizontal(|ui| {
        if ui.button(tr(lang, Key::PassResetPhoto)).clicked() {
            app.design.reset_placement(id);
        }
        ui.checkbox(
            &mut app.passport.show_template,
            tr(lang, Key::PassShowTemplate),
        );
    });
    ui.weak(tr(lang, Key::PassTplNote));
}

fn sheet_section(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    let mut sheet = app.passport.sheet;
    let mut auto_center = app.passport.auto_center;
    let mut changed = false;
    let mut resized = false;

    // ---- Bogen
    ui.label(egui::RichText::new(tr(lang, Key::PassSheetSection)).strong());
    egui::ComboBox::from_id_salt("passport_page_preset")
        .selected_text(tr(lang, Key::PassPageSize))
        .show_ui(ui, |ui| {
            for (name, w, h) in PAGE_PRESETS {
                if ui.selectable_label(false, name).clicked() {
                    let landscape = sheet.page_w > sheet.page_h;
                    (sheet.page_w, sheet.page_h) = if landscape { (h, w) } else { (w, h) };
                    resized = true;
                }
            }
        });
    ui.horizontal(|ui| {
        resized |= mm_drag(ui, &mut sheet.page_w, SIZE_MIN, SIZE_MAX);
        ui.label("×");
        resized |= mm_drag(ui, &mut sheet.page_h, SIZE_MIN, SIZE_MAX);
    });
    if ui.button(tr(lang, Key::PassRotatePage)).clicked() {
        sheet.rotate_page();
        changed = true;
    }

    // ---- Passbildformat
    ui.add_space(8.0);
    ui.label(egui::RichText::new(tr(lang, Key::PassPhotoSection)).strong());
    egui::ComboBox::from_id_salt("passport_photo_preset")
        .selected_text(tr(lang, Key::PassPhotoSize))
        .show_ui(ui, |ui| {
            for (name, w, h) in PHOTO_PRESETS {
                if ui.selectable_label(false, name).clicked() {
                    (sheet.photo_w, sheet.photo_h) = (w, h);
                    resized = true;
                }
            }
        });
    ui.horizontal(|ui| {
        resized |= mm_drag(ui, &mut sheet.photo_w, SIZE_MIN, SIZE_MAX);
        ui.label("×");
        resized |= mm_drag(ui, &mut sheet.photo_h, SIZE_MIN, SIZE_MAX);
    });

    // ---- Anordnung
    ui.add_space(8.0);
    ui.label(egui::RichText::new(tr(lang, Key::PassArrangeSection)).strong());
    ui.horizontal(|ui| {
        ui.label(tr(lang, Key::PassColumns));
        changed |= ui
            .add(egui::DragValue::new(&mut sheet.cols).range(1..=GRID_MAX))
            .changed();
        ui.label(tr(lang, Key::PassRows));
        changed |= ui
            .add(egui::DragValue::new(&mut sheet.rows).range(1..=GRID_MAX))
            .changed();
        if ui.button(tr(lang, Key::PassMax)).clicked() {
            sheet.fill_max();
            changed = true;
        }
    });
    ui.label(tr(lang, Key::PassGap));
    ui.horizontal(|ui| {
        changed |= mm_drag(ui, &mut sheet.gap_x, 0, SPACE_MAX);
        ui.label("/");
        changed |= mm_drag(ui, &mut sheet.gap_y, 0, SPACE_MAX);
    });
    ui.checkbox(&mut auto_center, tr(lang, Key::PassAutoCenter));
    ui.add_enabled_ui(!auto_center, |ui| {
        ui.label(tr(lang, Key::PassOffset));
        ui.horizontal(|ui| {
            changed |= mm_drag(ui, &mut sheet.offset_x, 0, SIZE_MAX);
            ui.label("/");
            changed |= mm_drag(ui, &mut sheet.offset_y, 0, SIZE_MAX);
        });
        if ui.button(tr(lang, Key::PassCenter)).clicked() {
            sheet.center();
            changed = true;
        }
    });

    // Änderungen übernehmen.
    if auto_center != app.passport.auto_center {
        app.passport.auto_center = auto_center;
        changed = true;
    }
    if resized {
        sheet.fill_max();
        changed = true;
    }
    app.passport.sheet = sheet;
    if changed {
        app.passport.settle();
    }

    // ---- Kennzahlen
    let sheet = app.passport.sheet;
    let (bw, bh) = sheet.grid_size();
    let (fw, fh) = sheet.free_space();
    ui.add_space(8.0);
    ui.label(tr(lang, Key::PassCount).replacen("{}", &sheet.count().to_string(), 1));
    ui.label(
        tr(lang, Key::PassBlock)
            .replacen("{}", &mm(lang, bw as i32), 1)
            .replacen("{}", &mm(lang, bh as i32), 1),
    );
    ui.label(
        tr(lang, Key::PassFree)
            .replacen("{}", &mm(lang, fw), 1)
            .replacen("{}", &mm(lang, fh), 1),
    );
    let right = sheet.page_w as i32 - (sheet.offset_x + bw) as i32;
    let bottom = sheet.page_h as i32 - (sheet.offset_y + bh) as i32;
    ui.label(
        tr(lang, Key::PassMargins)
            .replacen("{}", &mm(lang, sheet.offset_x as i32), 1)
            .replacen("{}", &mm(lang, right), 1)
            .replacen("{}", &mm(lang, sheet.offset_y as i32), 1)
            .replacen("{}", &mm(lang, bottom), 1),
    );
    if !sheet.fits() {
        ui.colored_label(ui.visuals().error_fg_color, tr(lang, Key::PassNoFit));
    }
    ui.checkbox(&mut app.passport.sheet.outline, tr(lang, Key::PassOutline));
    ui.weak(tr(lang, Key::PassCutNote));

    // ---- Export
    ui.add_space(8.0);
    let dpi = app.export.dpi.max(1);
    let (px_w, px_h) = ratio_of(sheet.page_w, sheet.page_h).output_size(sheet.long_edge_px(dpi));
    ui.label(
        tr(lang, Key::PassExportInfo)
            .replacen("{}", &px_w.to_string(), 1)
            .replacen("{}", &px_h.to_string(), 1)
            .replacen("{}", &dpi.to_string(), 1)
            .replacen("{}", &mm(lang, sheet.page_w as i32), 1)
            .replacen("{}", &mm(lang, sheet.page_h as i32), 1),
    );
    let can_export = app.export_blocker().is_none() && sheet.fits();
    if ui
        .add_enabled(can_export, egui::Button::new(tr(lang, Key::ToolExport)))
        .clicked()
    {
        app.open_export_dialog();
    }
}
