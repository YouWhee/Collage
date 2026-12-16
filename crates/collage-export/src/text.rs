//! Textzeichnen für den Export mit `ab_glyph`.
//!
//! Verwendet die Systemschrift, die der Benutzer gewählt hat, und als Rückfall die Standardschrift der
//! Anwendung (für Zeichen, die in der gewählten Schrift fehlen). Layout wie in der Vorschau: jede Zeile
//! einzeln ausgerichtet, der Block liegt vertikal mittig am Ankerpunkt.

use std::collections::HashMap;

use ab_glyph::{point, Font, FontVec, GlyphId, PxScale, ScaleFont};
use collage_core::{Rgba, TextAlign};
use collage_render::SceneText;

use crate::raster::Canvas;

/// Linke Kante einer Zeile, abhängig von Ausrichtung, Anker und Blockbreite.
pub fn line_left(align: TextAlign, anchor_x: f32, block_width: f32, line_width: f32) -> f32 {
    let block_left = match align {
        TextAlign::Left => anchor_x,
        TextAlign::Center => anchor_x - block_width / 2.0,
        TextAlign::Right => anchor_x - block_width,
    };
    match align {
        TextAlign::Left => block_left,
        TextAlign::Center => block_left + (block_width - line_width) / 2.0,
        TextAlign::Right => block_left + block_width - line_width,
    }
}

/// Rechteck des Textfeldes `(links, oben, rechts, unten)` samt Innenabstand und der Anker für den
/// Text darin. Der Anker liegt am Rand des Feldes (Links/Rechts) bzw. in der Mitte, das Feld ist
/// senkrecht um den Ankerpunkt zentriert.
pub fn box_rect(
    align: TextAlign,
    anchor: (f32, f32),
    block: (f32, f32),
    pad: f32,
) -> ((f32, f32, f32, f32), f32) {
    let (total_w, total_h) = (block.0 + 2.0 * pad, block.1 + 2.0 * pad);
    let left = line_left(align, anchor.0, total_w, total_w);
    let top = anchor.1 - total_h / 2.0;
    let inner_anchor_x = anchor.0
        + match align {
            TextAlign::Left => pad,
            TextAlign::Center => 0.0,
            TextAlign::Right => -pad,
        };
    ((left, top, left + total_w, top + total_h), inner_anchor_x)
}

/// Füllt ein Rechteck mit gebrochenen Kanten (Deckung je Randpixel) in `color`.
pub fn fill_rect(canvas: &mut Canvas, rect: (f32, f32, f32, f32), color: Rgba) {
    let (l, t, r, b) = rect;
    if color.a == 0 || r <= l || b <= t {
        return;
    }
    let rgb = [color.r, color.g, color.b];
    let alpha = color.a as f32 / 255.0;
    let x0 = l.floor().max(0.0) as u32;
    let y0 = t.floor().max(0.0) as u32;
    let x1 = (r.ceil().max(0.0) as u32).min(canvas.width);
    let y1 = (b.ceil().max(0.0) as u32).min(canvas.height);
    for y in y0..y1 {
        let cy = (y as f32 + 1.0).min(b) - (y as f32).max(t);
        for x in x0..x1 {
            let cx = (x as f32 + 1.0).min(r) - (x as f32).max(l);
            let coverage = cx.clamp(0.0, 1.0) * cy.clamp(0.0, 1.0);
            canvas.blend(x, y, rgb, alpha * coverage);
        }
    }
}

/// Zeichnet Hintergrund und Rahmen (Rahmen innen am Rand, ohne Überlappung der vier Streifen).
fn draw_box(canvas: &mut Canvas, text: &SceneText, rect: (f32, f32, f32, f32), scale: f32) {
    if let Some(color) = text.background {
        fill_rect(canvas, rect, color);
    }
    if let Some((width, color)) = text.border {
        let (l, t, r, b) = rect;
        let w = (width * scale).min((r - l).min(b - t) / 2.0);
        if w > 0.0 {
            fill_rect(canvas, (l, t, r, t + w), color);
            fill_rect(canvas, (l, b - w, r, b), color);
            fill_rect(canvas, (l, t + w, l + w, b - w), color);
            fill_rect(canvas, (r - w, t + w, r, b - w), color);
        }
    }
}

pub struct TextEngine {
    default_font: Option<FontVec>,
    loaded: HashMap<String, Option<FontVec>>,
    /// Schriftdateien, die nicht geladen werden konnten.
    pub missing: Vec<String>,
}

struct Glyph {
    font: usize,
    id: GlyphId,
    x: f32,
}

impl TextEngine {
    pub fn new(default_font_bytes: Option<Vec<u8>>) -> Self {
        Self {
            default_font: default_font_bytes.and_then(|b| FontVec::try_from_vec(b).ok()),
            loaded: HashMap::new(),
            missing: Vec::new(),
        }
    }

    fn ensure(&mut self, path: &str) {
        if self.loaded.contains_key(path) {
            return;
        }
        let font = std::fs::read(path)
            .ok()
            .and_then(|bytes| FontVec::try_from_vec(bytes).ok());
        if font.is_none() {
            self.missing.push(path.to_owned());
        }
        self.loaded.insert(path.to_owned(), font);
    }

    /// Zeichnet `text` auf die Zeichenfläche. `scale` ist die Pixelzahl je Längeneinheit.
    pub fn draw(&mut self, canvas: &mut Canvas, text: &SceneText, scale: f32) {
        let size_px = text.size * scale;
        let has_box = text.background.is_some() || text.border.is_some();
        if size_px < 1.0 || text.text.is_empty() || (text.color.a == 0 && !has_box) {
            return;
        }
        if let Some(path) = &text.font {
            self.ensure(path);
        }
        let primary = text
            .font
            .as_ref()
            .and_then(|p| self.loaded.get(p))
            .and_then(|f| f.as_ref());
        let fonts: Vec<&FontVec> = [primary, self.default_font.as_ref()]
            .into_iter()
            .flatten()
            .collect();
        if fonts.is_empty() {
            return;
        }
        // `PxScale` bezieht sich auf die Zeilenhöhe; die Schriftgröße ist aber die Em-Größe.
        let scales: Vec<PxScale> = fonts
            .iter()
            .map(|f| match f.units_per_em() {
                Some(upm) if upm > 0.0 => PxScale::from(size_px * f.height_unscaled() / upm),
                _ => PxScale::from(size_px),
            })
            .collect();

        let main = fonts[0].as_scaled(scales[0]);
        let line_height = main.height() + main.line_gap();
        let ascent = main.ascent();

        // Zeilen setzen.
        let mut lines: Vec<(Vec<Glyph>, f32)> = Vec::new();
        for line in text.text.lines() {
            let mut glyphs = Vec::new();
            let mut x = 0.0_f32;
            let mut previous: Option<(usize, GlyphId)> = None;
            for ch in line.chars() {
                let ch = if ch == '\t' { ' ' } else { ch };
                let (font, id) = fonts
                    .iter()
                    .enumerate()
                    .map(|(i, f)| (i, f.glyph_id(ch)))
                    .find(|(_, id)| id.0 != 0)
                    .unwrap_or((0, GlyphId(0)));
                let scaled = fonts[font].as_scaled(scales[font]);
                if let Some((pf, pid)) = previous {
                    if pf == font {
                        x += scaled.kern(pid, id);
                    }
                }
                glyphs.push(Glyph { font, id, x });
                x += scaled.h_advance(id);
                previous = Some((font, id));
            }
            lines.push((glyphs, x));
        }
        if lines.is_empty() {
            return;
        }
        let block_width = lines.iter().map(|l| l.1).fold(0.0, f32::max);
        let block_height = line_height * lines.len() as f32;
        let anchor = (text.anchor.0 * scale, text.anchor.1 * scale);
        let pad = text.padding * scale;
        let (rect, inner_anchor_x) = box_rect(text.align, anchor, (block_width, block_height), pad);
        draw_box(canvas, text, rect, scale);
        let top = anchor.1 - block_height / 2.0;
        let rgb = [text.color.r, text.color.g, text.color.b];
        let alpha = text.color.a as f32 / 255.0;

        for (row, (glyphs, width)) in lines.iter().enumerate() {
            let left = line_left(text.align, inner_anchor_x, block_width, *width);
            let baseline = top + row as f32 * line_height + ascent;
            for glyph in glyphs {
                let font = fonts[glyph.font];
                let positioned = glyph
                    .id
                    .with_scale_and_position(scales[glyph.font], point(left + glyph.x, baseline));
                let Some(outlined) = font.outline_glyph(positioned) else {
                    continue;
                };
                let bounds = outlined.px_bounds();
                let (ox, oy) = (bounds.min.x as i32, bounds.min.y as i32);
                outlined.draw(|gx, gy, coverage| {
                    let (x, y) = (ox + gx as i32, oy + gy as i32);
                    if x >= 0 && y >= 0 && coverage > 0.0 {
                        canvas.blend(x as u32, y as u32, rgb, coverage.min(1.0) * alpha);
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_edges_follow_alignment() {
        // Block 100 breit, Zeile 60 breit, Anker bei 500.
        assert_eq!(line_left(TextAlign::Left, 500.0, 100.0, 60.0), 500.0);
        assert_eq!(line_left(TextAlign::Center, 500.0, 100.0, 60.0), 470.0);
        assert_eq!(line_left(TextAlign::Right, 500.0, 100.0, 60.0), 440.0);
        // Die längste Zeile füllt den Block genau.
        assert_eq!(line_left(TextAlign::Center, 500.0, 100.0, 100.0), 450.0);
        assert_eq!(line_left(TextAlign::Right, 500.0, 100.0, 100.0), 400.0);
    }

    #[test]
    fn box_follows_alignment_and_keeps_text_inside() {
        // Links: Feldkante am Anker, Text um den Innenabstand eingerückt.
        let (rect, inner) = box_rect(TextAlign::Left, (100.0, 50.0), (80.0, 20.0), 5.0);
        assert_eq!(rect, (100.0, 35.0, 190.0, 65.0));
        assert_eq!(inner, 105.0);
        let (rect, inner) = box_rect(TextAlign::Right, (100.0, 50.0), (80.0, 20.0), 5.0);
        assert_eq!(rect, (10.0, 35.0, 100.0, 65.0));
        assert_eq!(inner, 95.0);
        let (rect, inner) = box_rect(TextAlign::Center, (100.0, 50.0), (80.0, 20.0), 5.0);
        assert_eq!(rect, (55.0, 35.0, 145.0, 65.0));
        assert_eq!(inner, 100.0);
    }

    #[test]
    fn fill_rect_blends_fractional_edges_and_clips() {
        let mut canvas = Canvas::new(4, 2, [0, 0, 0, 255]);
        fill_rect(&mut canvas, (0.5, 0.0, 2.0, 1.0), Rgba::WHITE);
        assert_eq!(canvas.pixel(0, 0), [128, 128, 128, 255]);
        assert_eq!(canvas.pixel(1, 0), [255, 255, 255, 255]);
        assert_eq!(canvas.pixel(2, 0), [0, 0, 0, 255]);
        assert_eq!(canvas.pixel(1, 1), [0, 0, 0, 255]);
        // Außerhalb und halbtransparent: kein Absturz, richtige Mischung.
        fill_rect(
            &mut canvas,
            (-5.0, -5.0, 50.0, 50.0),
            Rgba::rgb(255, 0, 0).with_alpha(0),
        );
        assert_eq!(canvas.pixel(3, 1), [0, 0, 0, 255]);
        fill_rect(
            &mut canvas,
            (3.0, 1.0, 40.0, 40.0),
            Rgba::rgb(255, 0, 0).with_alpha(128),
        );
        assert_eq!(canvas.pixel(3, 1), [128, 0, 0, 255]);
    }

    #[test]
    fn border_strips_do_not_overlap() {
        let mut canvas = Canvas::new(10, 10, [0, 0, 0, 255]);
        let text = SceneText {
            id: 1,
            text: "A".into(),
            font: None,
            size: 0.1,
            color: Rgba::WHITE,
            anchor: (0.5, 0.5),
            align: TextAlign::Center,
            padding: 0.0,
            background: None,
            border: Some((0.2, Rgba::rgb(100, 0, 0).with_alpha(128))),
        };
        draw_box(&mut canvas, &text, (1.0, 1.0, 9.0, 9.0), 10.0);
        // Rahmenstärke 2 px: Ecke und Rand gleich stark gemischt (keine doppelte Deckung), Innen leer.
        assert_eq!(canvas.pixel(1, 1), canvas.pixel(5, 1));
        assert_eq!(canvas.pixel(1, 1), canvas.pixel(1, 5));
        assert_eq!(canvas.pixel(5, 5), [0, 0, 0, 255]);
    }

    #[test]
    fn engine_without_any_font_draws_nothing() {
        let mut engine = TextEngine::new(None);
        let mut canvas = Canvas::new(4, 4, [0, 0, 0, 255]);
        let text = SceneText {
            id: 1,
            text: "A".into(),
            font: None,
            size: 0.1,
            color: collage_core::Rgba::WHITE,
            anchor: (0.5, 0.5),
            align: TextAlign::Center,
            padding: 0.0,
            background: None,
            border: None,
        };
        engine.draw(&mut canvas, &text, 40.0);
        assert!(canvas.data.chunks(4).all(|p| p == [0, 0, 0, 255]));
    }

    #[test]
    fn unreadable_font_files_are_reported_once() {
        let mut engine = TextEngine::new(None);
        engine.ensure("/nonexistent/font.ttf");
        engine.ensure("/nonexistent/font.ttf");
        assert_eq!(engine.missing, vec!["/nonexistent/font.ttf".to_owned()]);
    }
}
