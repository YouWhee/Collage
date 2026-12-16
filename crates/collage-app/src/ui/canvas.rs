//! Zeichnen der Szene mit egui: Hintergrund, Schatten, Rahmen, Bilder und Texte.
//!
//! Die Szene (`collage_render::Scene`) liegt in Längeneinheiten der langen Kante. [`Mapper`] rechnet
//! sie in Bildschirmpunkte um. Dieses Modul enthält nur Zeichenlogik, keine Interaktion.

use collage_core::{Background, Rgba, TextAlign};
use collage_layout::NRect;
use collage_render::{
    clip_convex, gradient_corner_params, ring_triangles, rounded_rect_polygon, ImageXform, Scene,
    SceneImage, SceneText, P,
};
use eframe::egui::{
    self,
    epaint::{Mesh, Vertex},
    Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, TextureId,
};

use crate::fonts::FontCatalog;

/// Segmente pro abgerundeter Ecke.
const CORNER_SEGMENTS: usize = 8;
/// Anzahl der Schichten, aus denen der weiche Schatten besteht.
const SHADOW_LAYERS: usize = 6;
/// Kantenlänge der Schachbrett-Felder für transparenten Hintergrund (Bildschirmpunkte).
const CHECKER: f32 = 12.0;

/// Umrechnung von Längeneinheiten der Szene in Bildschirmkoordinaten.
#[derive(Debug, Clone, Copy)]
pub struct Mapper {
    pub origin: Pos2,
    /// Bildschirmpunkte pro Längeneinheit.
    pub scale: f32,
}

impl Mapper {
    pub fn pos(&self, p: P) -> Pos2 {
        Pos2::new(
            self.origin.x + p.0 * self.scale,
            self.origin.y + p.1 * self.scale,
        )
    }

    /// Umkehrung: Bildschirmposition in Längeneinheiten.
    pub fn unit(&self, pos: Pos2) -> P {
        (
            (pos.x - self.origin.x) / self.scale,
            (pos.y - self.origin.y) / self.scale,
        )
    }

    pub fn rect(&self, r: NRect) -> Rect {
        Rect::from_min_max(self.pos((r.x, r.y)), self.pos((r.x + r.w, r.y + r.h)))
    }
}

pub fn color32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Texturen und Hilfsmittel, die das Zeichnen braucht.
pub struct DrawResources<'a> {
    pub fonts: &'a mut FontCatalog,
    pub ctx: &'a egui::Context,
    pub frame: u64,
}

// ------------------------------------------------------------------ Hintergrund

pub fn draw_background(
    painter: &Painter,
    canvas: Rect,
    background: &Background,
    bg_texture: Option<(TextureId, egui::Vec2)>,
) {
    match background {
        Background::Solid(color) => {
            painter.rect_filled(canvas, 0.0, color32(*color));
        }
        Background::Transparent => draw_checkerboard(painter, canvas),
        Background::Gradient(gradient) => {
            let t = gradient_corner_params(canvas.width(), canvas.height(), gradient.angle);
            let corners = [
                canvas.left_top(),
                canvas.right_top(),
                canvas.right_bottom(),
                canvas.left_bottom(),
            ];
            let mut mesh = Mesh::default();
            for (pos, t) in corners.iter().zip(t) {
                mesh.colored_vertex(*pos, color32(gradient.from.lerp(gradient.to, t)));
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(Shape::mesh(mesh));
        }
        Background::Image => match bg_texture {
            Some((texture, size)) => {
                painter.rect_filled(canvas, 0.0, Color32::from_gray(200));
                painter.image(
                    texture,
                    canvas,
                    cover_uv(size, canvas.size()),
                    Color32::WHITE,
                );
            }
            None => {
                painter.rect_filled(canvas, 0.0, Color32::from_gray(200));
            }
        },
    }
}

fn draw_checkerboard(painter: &Painter, canvas: Rect) {
    painter.rect_filled(canvas, 0.0, Color32::from_gray(235));
    let dark = Color32::from_gray(205);
    let columns = (canvas.width() / CHECKER).ceil() as i32;
    let rows = (canvas.height() / CHECKER).ceil() as i32;
    // Bei extremem Zoom nicht Millionen Felder zeichnen.
    if columns * rows > 20_000 {
        return;
    }
    for row in 0..rows {
        for column in 0..columns {
            if (row + column) % 2 == 0 {
                continue;
            }
            let min = Pos2::new(
                canvas.min.x + column as f32 * CHECKER,
                canvas.min.y + row as f32 * CHECKER,
            );
            let cell = Rect::from_min_size(min, egui::vec2(CHECKER, CHECKER)).intersect(canvas);
            painter.rect_filled(cell, 0.0, dark);
        }
    }
}

/// Texturausschnitt, der `target` vollständig füllt (zentrierter Zuschnitt, ohne Verzerrung).
pub fn cover_uv(texture: egui::Vec2, target: egui::Vec2) -> Rect {
    let full = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
    if texture.y <= 0.0 || target.y <= 0.0 || target.x <= 0.0 {
        return full;
    }
    let texture_aspect = texture.x / texture.y;
    let target_aspect = target.x / target.y;
    if texture_aspect > target_aspect {
        let width = target_aspect / texture_aspect;
        let x0 = (1.0 - width) / 2.0;
        Rect::from_min_max(Pos2::new(x0, 0.0), Pos2::new(x0 + width, 1.0))
    } else {
        let height = texture_aspect / target_aspect;
        let y0 = (1.0 - height) / 2.0;
        Rect::from_min_max(Pos2::new(0.0, y0), Pos2::new(1.0, y0 + height))
    }
}

// ------------------------------------------------------------------ Hilfsfunktionen

fn polygon_screen(m: &Mapper, poly: &[P]) -> Vec<Pos2> {
    poly.iter().map(|p| m.pos(*p)).collect()
}

fn fill_convex(painter: &Painter, points: Vec<Pos2>, color: Color32) {
    if points.len() >= 3 && color.a() > 0 {
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }
}

fn expand(rect: NRect, by: f32) -> NRect {
    NRect::new(
        rect.x - by,
        rect.y - by,
        (rect.w + 2.0 * by).max(1e-6),
        (rect.h + 2.0 * by).max(1e-6),
    )
}

// ---------------------------------------------------------------------- Bilder

/// Sichtbarer Bereich einer Fläche in Bildschirmpunkten (für das Auslassen unsichtbarer Bilder).
pub fn is_visible(m: &Mapper, image: &SceneImage, clip: Rect) -> bool {
    let margin = image
        .shadow
        .map(|s| s.blur + s.dx.abs().max(s.dy.abs()))
        .unwrap_or(0.0);
    m.rect(expand(image.outer, margin)).intersects(clip)
}

pub fn draw_shadow(painter: &Painter, m: &Mapper, image: &SceneImage) {
    let Some(shadow) = image.shadow else {
        return;
    };
    let layers = if shadow.blur > 1e-6 { SHADOW_LAYERS } else { 1 };
    let base = NRect::new(
        image.outer.x + shadow.dx,
        image.outer.y + shadow.dy,
        image.outer.w,
        image.outer.h,
    );
    let alpha_total = shadow.color.a as f32 / 255.0;
    // Jede Schicht trägt einen Teil der Deckkraft; innen überlagern sich alle Schichten.
    let alpha_layer = 1.0 - (1.0 - alpha_total).powf(1.0 / layers as f32);
    for layer in 0..layers {
        let grow = if layers == 1 {
            0.0
        } else {
            shadow.blur * (1.0 - layer as f32 / layers as f32)
        };
        let rect = expand(base, grow);
        let poly = rounded_rect_polygon(rect, image.radius_outer + grow, CORNER_SEGMENTS);
        let color = shadow
            .color
            .with_alpha((alpha_layer * 255.0).round().clamp(0.0, 255.0) as u8);
        fill_convex(painter, polygon_screen(m, &poly), color32(color));
    }
}

pub fn draw_border(painter: &Painter, m: &Mapper, image: &SceneImage) {
    if image.border <= 1e-6 || image.border_color.a == 0 {
        return;
    }
    let outer = rounded_rect_polygon(image.outer, image.radius_outer, CORNER_SEGMENTS);
    let inner = rounded_rect_polygon(image.inner, image.radius_inner, CORNER_SEGMENTS);
    let n = outer.len();
    let color = color32(image.border_color);
    let mut mesh = Mesh::default();
    for p in outer.iter().chain(inner.iter()) {
        mesh.colored_vertex(m.pos(*p), color);
    }
    for [a, b, c] in ring_triangles(n) {
        mesh.add_triangle(a, b, c);
    }
    painter.add(Shape::mesh(mesh));
}

/// Zeichnet das Bild innerhalb seiner (ggf. abgerundeten) Fläche. Gibt `false` zurück,
/// wenn nichts gezeichnet werden konnte.
pub fn draw_photo(
    painter: &Painter,
    m: &Mapper,
    image: &SceneImage,
    xform: &ImageXform,
    texture: TextureId,
) -> bool {
    let inner = rounded_rect_polygon(image.inner, image.radius_inner, CORNER_SEGMENTS);
    let clipped = clip_convex(&xform.corners(), &inner);
    if clipped.len() < 3 {
        return false;
    }
    let mut mesh = Mesh::with_texture(texture);
    for p in &clipped {
        let (u, v) = xform.uv(*p);
        mesh.vertices.push(Vertex {
            pos: m.pos(*p),
            uv: Pos2::new(u.clamp(0.0, 1.0), v.clamp(0.0, 1.0)),
            color: Color32::WHITE,
        });
    }
    for i in 1..clipped.len() as u32 - 1 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
    true
}

/// Platzhalter für Bilder, die noch laden oder fehlerhaft sind.
pub fn draw_placeholder(
    painter: &Painter,
    m: &Mapper,
    image: &SceneImage,
    failed: bool,
    error_color: Color32,
) {
    let inner = rounded_rect_polygon(image.inner, image.radius_inner, CORNER_SEGMENTS);
    let (fill, text, color) = if failed {
        (Color32::from_rgb(70, 35, 35), "!", error_color)
    } else {
        (Color32::from_gray(200), "…", Color32::from_gray(90))
    };
    fill_convex(painter, polygon_screen(m, &inner), fill);
    painter.text(
        m.rect(image.inner).center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(24.0),
        color,
    );
}

// ------------------------------------------------------------------------ Texte

/// Schrift (Familie und Größe in Bildschirmpunkten) für einen Text; `None` bei zu kleiner Schrift.
pub fn text_font(text: &SceneText, m: &Mapper, res: &mut DrawResources) -> Option<FontId> {
    let size = (text.size * m.scale).min(600.0);
    if size < 2.0 {
        return None;
    }
    let family = match &text.font {
        Some(path) => {
            res.fonts.ensure_loaded(res.ctx, path, res.frame);
            res.fonts
                .family(path, res.frame)
                .unwrap_or(FontFamily::Proportional)
        }
        None => FontFamily::Proportional,
    };
    Some(FontId::new(size, family))
}

/// Zeichnet einen Text und gibt sein Rechteck (Bildschirmpunkte) zurück, `None` bei zu kleiner Schrift.
pub fn draw_text(
    painter: &Painter,
    m: &Mapper,
    text: &SceneText,
    res: &mut DrawResources,
) -> Option<Rect> {
    if text.text.is_empty() {
        return None;
    }
    let font = text_font(text, m, res)?;
    let color = color32(text.color);

    // Jede Zeile einzeln, damit Links/Mitte/Rechts auch bei mehreren Zeilen stimmt.
    let galleys: Vec<_> = text
        .text
        .lines()
        .map(|line| {
            let content = if line.is_empty() { " " } else { line };
            painter.layout_no_wrap(content.to_owned(), font.clone(), color)
        })
        .collect();
    if galleys.is_empty() {
        return None;
    }
    let block_width = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let block_height: f32 = galleys.iter().map(|g| g.size().y).sum();

    // Das Textfeld (Innenabstand eingerechnet) liegt mit seiner Kante am Anker, der Text darin ist
    // um den Innenabstand eingerückt.
    let pad = text.padding * m.scale;
    let total = egui::vec2(block_width + 2.0 * pad, block_height + 2.0 * pad);
    let anchor = m.pos(text.anchor);
    let box_left = match text.align {
        TextAlign::Left => anchor.x,
        TextAlign::Center => anchor.x - total.x / 2.0,
        TextAlign::Right => anchor.x - total.x,
    };
    let full = Rect::from_min_size(Pos2::new(box_left, anchor.y - total.y / 2.0), total);
    if let Some(background) = text.background {
        painter.rect_filled(full, 0.0, color32(background));
    }
    if let Some((width, border)) = text.border {
        let w = (width * m.scale).min(total.x.min(total.y) / 2.0);
        if w > 0.0 {
            let c = color32(border);
            let (l, t, r, b) = (full.min.x, full.min.y, full.max.x, full.max.y);
            let strip = |x0: f32, y0: f32, x1: f32, y1: f32| {
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)),
                    0.0,
                    c,
                );
            };
            strip(l, t, r, t + w);
            strip(l, b - w, r, b);
            strip(l, t + w, l + w, b - w);
            strip(r - w, t + w, r, b - w);
        }
    }
    let left = box_left + pad;
    let mut y = anchor.y - block_height / 2.0;
    for galley in galleys {
        let width = galley.size().x;
        let height = galley.size().y;
        let x = match text.align {
            TextAlign::Left => left,
            TextAlign::Center => left + (block_width - width) / 2.0,
            TextAlign::Right => left + block_width - width,
        };
        painter.galley(Pos2::new(x, y), galley, color);
        y += height;
    }
    Some(full)
}

/// Zeichnet die Szene ohne Bilder-Texturen-Logik; Bilder liefert `photo`.
///
/// `photo(index, xform)` gibt die Textur für das Bild zurück (oder `None`, wenn es nicht bereit ist).
pub fn draw_scene(
    painter: &Painter,
    m: &Mapper,
    scene: &Scene,
    res: &mut DrawResources,
    error_color: Color32,
    mut photo: impl FnMut(&SceneImage, &ImageXform) -> Option<TextureId>,
    failed: impl Fn(usize) -> bool,
) -> Vec<(u64, Rect)> {
    let clip = painter.clip_rect();
    for image in &scene.images {
        if !is_visible(m, image, clip) {
            continue;
        }
        draw_shadow(painter, m, image);
        draw_border(painter, m, image);
        let drawn = match &image.xform {
            Some(xform) => match photo(image, xform) {
                Some(texture) => draw_photo(painter, m, image, xform, texture),
                None => false,
            },
            None => false,
        };
        if !drawn {
            draw_placeholder(painter, m, image, failed(image.index), error_color);
        }
    }
    let mut rects = Vec::new();
    for text in &scene.texts {
        if let Some(rect) = draw_text(painter, m, text, res) {
            rects.push((text.id, rect));
        }
    }
    rects
}
