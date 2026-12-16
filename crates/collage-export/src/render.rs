//! Zeichnet eine [`Scene`] in voller Auflösung in einen RGBA-Puffer.
//!
//! Reihenfolge wie in der Vorschau: Hintergrund, dann je Bild Schatten, Rahmen und Foto, zuletzt die
//! Texte. Alle Maße der Szene sind Längeneinheiten der langen Kante; `scale` rechnet sie in Pixel um.

use collage_core::{Background, Rgba};
use collage_layout::NRect;
use collage_render::{
    clip_convex, gradient_corner_params, rounded_rect_polygon, ImageXform, Scene, SceneImage,
    SceneText, P,
};

use crate::raster::{self, Bitmap, Canvas, Mask};

/// Grau, das anstelle eines fehlenden Hintergrundbildes gezeichnet wird (wie in der Vorschau).
const MISSING_BACKGROUND: [u8; 4] = [200, 200, 200, 255];

/// Ergebnis von [`render_scene`].
pub struct Rendered {
    pub canvas: Canvas,
    /// Indizes der Bilder, die nicht gezeichnet werden konnten (nicht geladen oder fehlerhaft).
    pub skipped: Vec<usize>,
}

/// Hilfsmittel, die das Rendern von außen bekommt.
pub struct RenderHooks<'a> {
    /// Lädt das Bild mit diesem Index; der zweite Wert ist die benötigte lange Kante in Pixeln.
    pub load_image: &'a mut dyn FnMut(usize, u32) -> Option<Bitmap>,
    /// Zeichnet einen Text; der zweite Wert ist die Pixelzahl je Längeneinheit.
    pub draw_text: &'a mut dyn FnMut(&mut Canvas, &SceneText, f32),
    /// Meldet den Fortschritt (0..=1). `false` bricht ab.
    pub progress: &'a mut dyn FnMut(f32) -> bool,
}

fn px(p: P, scale: f32) -> P {
    (p.0 * scale, p.1 * scale)
}

fn polygon_px(rect: NRect, radius: f32, scale: f32) -> Vec<P> {
    // Genug Segmente, damit große Radien glatt aussehen.
    let segments = ((radius * scale) / 3.0).ceil().clamp(8.0, 96.0) as usize;
    rounded_rect_polygon(rect, radius, segments)
        .into_iter()
        .map(|p| px(p, scale))
        .collect()
}

fn rgba(c: Rgba) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

/// Zeichnet die ganze Szene. Gibt `None` zurück, wenn der Fortschritts-Rückruf abgebrochen hat.
pub fn render_scene(
    scene: &Scene,
    width: u32,
    height: u32,
    background_image: Option<Bitmap>,
    hooks: &mut RenderHooks,
) -> Option<Rendered> {
    let scale = width as f32 / scene.width.max(1e-6);
    let mut canvas = draw_background(scene, width, height, background_image.as_ref());
    drop(background_image);
    let mut skipped = Vec::new();

    if !(hooks.progress)(0.02) {
        return None;
    }
    let steps = scene.images.len() + 1;
    for (done, image) in scene.images.iter().enumerate() {
        draw_shadow(&mut canvas, image, scale);
        draw_border(&mut canvas, image, scale);
        let drawn = match &image.xform {
            Some(xform) => draw_photo(&mut canvas, image, xform, scale, hooks),
            None => false,
        };
        if !drawn {
            skipped.push(image.index);
        }
        if !(hooks.progress)(0.02 + 0.93 * (done + 1) as f32 / steps as f32) {
            return None;
        }
    }
    for text in &scene.texts {
        (hooks.draw_text)(&mut canvas, text, scale);
    }
    if !(hooks.progress)(0.95) {
        return None;
    }
    Some(Rendered { canvas, skipped })
}

fn draw_background(scene: &Scene, width: u32, height: u32, image: Option<&Bitmap>) -> Canvas {
    match &scene.background {
        Background::Solid(color) => Canvas::new(width, height, rgba(*color)),
        Background::Transparent => Canvas::new(width, height, [0, 0, 0, 0]),
        Background::Gradient(gradient) => {
            let mut canvas = Canvas::new(width, height, [0, 0, 0, 255]);
            let t = gradient_corner_params(width as f32, height as f32, gradient.angle);
            let (w, h) = (width as f32, height as f32);
            // Der Verlauf ist eine Ebene: t(x, y) = t_oben_links + a * x + b * y.
            let (a, b) = ((t[1] - t[0]) / w, (t[3] - t[0]) / h);
            // Farben je Spalte/Zeile wären ungenau; wir rechnen pro Pixel.
            for y in 0..height {
                let row = y as usize * width as usize * 4;
                for x in 0..width {
                    let t = (t[0] + a * (x as f32 + 0.5) + b * (y as f32 + 0.5)).clamp(0.0, 1.0);
                    let c = gradient.from.lerp(gradient.to, t);
                    let i = row + x as usize * 4;
                    canvas.data[i..i + 4].copy_from_slice(&[c.r, c.g, c.b, c.a]);
                }
            }
            canvas
        }
        Background::Image => {
            let mut canvas = Canvas::new(width, height, MISSING_BACKGROUND);
            if let Some(bitmap) = image {
                fill_cover(&mut canvas, bitmap);
            }
            canvas
        }
    }
}

/// Füllt die Zeichenfläche mit einem zentrierten Zuschnitt des Bildes (ohne Verzerrung).
fn fill_cover(canvas: &mut Canvas, bitmap: &Bitmap) {
    if bitmap.width == 0 || bitmap.height == 0 {
        return;
    }
    let tex_aspect = bitmap.width as f32 / bitmap.height as f32;
    let target_aspect = canvas.width as f32 / canvas.height as f32;
    let (su, sv) = if tex_aspect > target_aspect {
        (target_aspect / tex_aspect, 1.0)
    } else {
        (1.0, tex_aspect / target_aspect)
    };
    let (u0, v0) = ((1.0 - su) / 2.0, (1.0 - sv) / 2.0);
    let (w, h) = (canvas.width, canvas.height);
    for y in 0..h {
        let v = v0 + sv * (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = u0 + su * (x as f32 + 0.5) / w as f32;
            let s = bitmap.sample(u, v);
            canvas.blend(x, y, [s[0], s[1], s[2]], s[3] as f32 / 255.0);
        }
    }
}

fn draw_shadow(canvas: &mut Canvas, image: &SceneImage, scale: f32) {
    let Some(shadow) = image.shadow else {
        return;
    };
    if shadow.color.a == 0 {
        return;
    }
    let shifted = NRect::new(
        image.outer.x + shadow.dx,
        image.outer.y + shadow.dy,
        image.outer.w,
        image.outer.h,
    );
    let poly = polygon_px(shifted, image.radius_outer, scale);
    let blur_px = shadow.blur * scale;
    if blur_px < 0.75 {
        raster::fill_solid(canvas, &[&poly], rgba(shadow.color));
        return;
    }
    let radius = (blur_px / 2.0).round().max(1.0) as u32;
    let pad = 3 * radius as i32 + 2;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &poly {
        min_x = min_x.min(p.0);
        max_x = max_x.max(p.0);
        min_y = min_y.min(p.1);
        max_y = max_y.max(p.1);
    }
    if !(min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite()) {
        return;
    }
    let x0 = (min_x.floor() as i32 - pad).max(-pad);
    let y0 = (min_y.floor() as i32 - pad).max(-pad);
    let x1 = (max_x.ceil() as i32 + pad).min(canvas.width as i32 + pad);
    let y1 = (max_y.ceil() as i32 + pad).min(canvas.height as i32 + pad);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let mut mask = Mask::from_paths(&[&poly], x0, y0, (x1 - x0) as u32, (y1 - y0) as u32);
    mask.blur(radius);
    mask.composite(canvas, rgba(shadow.color));
}

fn draw_border(canvas: &mut Canvas, image: &SceneImage, scale: f32) {
    if image.border <= 1e-6 || image.border_color.a == 0 {
        return;
    }
    let outer = polygon_px(image.outer, image.radius_outer, scale);
    let inner = polygon_px(image.inner, image.radius_inner, scale);
    raster::fill_solid(canvas, &[&outer, &inner], rgba(image.border_color));
}

fn draw_photo(
    canvas: &mut Canvas,
    image: &SceneImage,
    xform: &ImageXform,
    scale: f32,
    hooks: &mut RenderHooks,
) -> bool {
    let inner_px = polygon_px(image.inner, image.radius_inner, scale);
    let clip_px: Vec<P> = clip_convex(&xform.scaled(scale, (0.0, 0.0)).corners(), &inner_px);
    if clip_px.len() < 3 {
        return false;
    }
    let needed = (xform.width.max(xform.height) * scale).ceil().max(1.0) as u32;
    let Some(bitmap) = (hooks.load_image)(image.index, needed) else {
        return false;
    };
    if bitmap.width == 0 || bitmap.height == 0 {
        return false;
    }

    // Texturkoordinaten sind affin in den Pixelkoordinaten: drei Stützpunkte genügen.
    let unit = |x: f32, y: f32| xform.uv((x / scale, y / scale));
    let (u00, v00) = unit(0.5, 0.5);
    let (u10, v10) = unit(1.5, 0.5);
    let (u01, v01) = unit(0.5, 1.5);
    let (du_x, dv_x) = (u10 - u00, v10 - v00);
    let (du_y, dv_y) = (u01 - u00, v01 - v00);
    raster::fill_with(canvas, &[&clip_px], |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        bitmap.sample(u00 + du_x * fx + du_y * fy, v00 + dv_x * fx + dv_y * fy)
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use collage_core::{
        Background, Gradient, Placement, Ratio, Rgba, Style, StylePreset, TextAlign, TextItem,
    };
    use collage_render::{build, SceneImageInput, SceneInput};

    fn solid_bitmap(w: u32, h: u32, rgb: [u8; 3]) -> Bitmap {
        let mut rgba = Vec::new();
        for _ in 0..w * h {
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
        Bitmap {
            width: w,
            height: h,
            rgba,
        }
    }

    fn scene(style: &Style, placement: Placement, size: (u32, u32)) -> Scene {
        build(&SceneInput {
            canvas: Ratio::new(3, 2).unwrap(),
            style,
            cells: &[NRect::new(0.0, 0.0, 1.0, 1.0)],
            images: &[SceneImageInput {
                size,
                placement,
                border: None,
                radius: None,
            }],
            texts: &[],
        })
    }

    fn plain_style() -> Style {
        let mut style = Style::from_preset(StylePreset::Borderless);
        style.margin_linked = true;
        style.margin = [0.0; 4];
        style.shadow.enabled = false;
        style.background = Background::Solid(Rgba::rgb(10, 20, 30));
        style
    }

    fn run(scene: &Scene, w: u32, h: u32, bitmap: Option<Bitmap>) -> Rendered {
        let mut bitmap = bitmap;
        let mut load = |_: usize, _: u32| bitmap.take();
        let mut text = |_: &mut Canvas, _: &SceneText, _: f32| {};
        let mut progress = |_: f32| true;
        let mut hooks = RenderHooks {
            load_image: &mut load,
            draw_text: &mut text,
            progress: &mut progress,
        };
        render_scene(scene, w, h, None, &mut hooks).unwrap()
    }

    #[test]
    fn photo_fills_the_whole_canvas_without_margins() {
        let style = plain_style();
        let scene = scene(&style, Placement::default(), (300, 200));
        let out = run(&scene, 300, 200, Some(solid_bitmap(30, 20, [200, 0, 0])));
        assert!(out.skipped.is_empty());
        for (x, y) in [(0, 0), (299, 0), (0, 199), (299, 199), (150, 100)] {
            assert_eq!(out.canvas.pixel(x, y), [200, 0, 0, 255], "({x},{y})");
        }
    }

    #[test]
    fn margin_shows_the_background_and_border_is_drawn() {
        let mut style = plain_style();
        style.margin = [10.0; 4];
        style.border_width = 2.0;
        style.border_color = Rgba::rgb(255, 255, 255);
        let scene = scene(&style, Placement::default(), (300, 200));
        let out = run(&scene, 600, 400, Some(solid_bitmap(30, 20, [200, 0, 0])));
        // Außenrand 10 % der langen Kante = 60 px.
        assert_eq!(out.canvas.pixel(30, 200), [10, 20, 30, 255]);
        // Rahmen: 2 % = 12 px, direkt hinter dem Rand.
        assert_eq!(out.canvas.pixel(66, 200), [255, 255, 255, 255]);
        // Danach das Foto.
        assert_eq!(out.canvas.pixel(100, 200), [200, 0, 0, 255]);
        assert_eq!(out.canvas.pixel(300, 200), [200, 0, 0, 255]);
    }

    #[test]
    fn rounded_corners_cut_the_photo() {
        let mut style = plain_style();
        style.corners = collage_core::CornerStyle::Rounded;
        style.corner_radius = 10.0;
        let scene = scene(&style, Placement::default(), (300, 200));
        let out = run(&scene, 300, 200, Some(solid_bitmap(30, 20, [200, 0, 0])));
        assert_eq!(out.canvas.pixel(0, 0), [10, 20, 30, 255]);
        assert_eq!(out.canvas.pixel(150, 100), [200, 0, 0, 255]);
    }

    #[test]
    fn missing_or_unloaded_images_are_reported() {
        let style = plain_style();
        let unloaded = scene(&style, Placement::default(), (0, 0));
        let out = run(&unloaded, 60, 40, None);
        assert_eq!(out.skipped, vec![0]);
        assert_eq!(out.canvas.pixel(30, 20), [10, 20, 30, 255]);

        let loaded = scene(&style, Placement::default(), (300, 200));
        let out = run(&loaded, 60, 40, None); // Lader liefert nichts
        assert_eq!(out.skipped, vec![0]);
    }

    #[test]
    fn gradient_runs_from_one_color_to_the_other() {
        let mut style = plain_style();
        style.background = Background::Gradient(Gradient {
            from: Rgba::rgb(0, 0, 0),
            to: Rgba::rgb(255, 255, 255),
            angle: 0.0,
        });
        let scene = scene(&style, Placement::default(), (0, 0));
        let out = run(&scene, 300, 200, None);
        assert!(out.canvas.pixel(0, 100)[0] < 3);
        assert!(out.canvas.pixel(299, 100)[0] > 252);
        let mid = out.canvas.pixel(150, 100)[0] as i32;
        assert!((mid - 128).abs() < 3, "{mid}");
    }

    #[test]
    fn transparent_background_keeps_alpha() {
        let mut style = plain_style();
        style.background = Background::Transparent;
        let scene = scene(&style, Placement::default(), (0, 0));
        let out = run(&scene, 30, 20, None);
        assert_eq!(out.canvas.pixel(5, 5)[3], 0);
    }

    #[test]
    fn shadow_darkens_the_surroundings() {
        let mut style = plain_style();
        style.margin = [10.0; 4];
        style.background = Background::Solid(Rgba::rgb(255, 255, 255));
        style.shadow.enabled = true;
        style.shadow.offset_x = 1.0;
        style.shadow.offset_y = 1.0;
        style.shadow.blur = 1.5;
        style.shadow.opacity = 1.0;
        style.shadow.color = Rgba::rgb(0, 0, 0);
        let scene = scene(&style, Placement::default(), (300, 200));
        let out = run(&scene, 600, 400, Some(solid_bitmap(3, 2, [200, 0, 0])));
        // Rechts unterhalb des Bildes (Bild endet bei x=540, y=340) liegt Schatten, links oben nicht.
        let shadowed = out.canvas.pixel(548, 345)[0];
        let clean = out.canvas.pixel(20, 20)[0];
        assert!(shadowed < 230, "{shadowed}");
        assert_eq!(clean, 255);
    }

    #[test]
    fn rotation_by_ninety_degrees_still_fills_the_cell() {
        let style = plain_style();
        let mut placement = Placement::default();
        placement.rotate_by(90.0);
        let scene = scene(&style, placement, (300, 200));
        let out = run(&scene, 300, 200, Some(solid_bitmap(30, 20, [0, 200, 0])));
        for (x, y) in [(1, 1), (298, 1), (1, 198), (298, 198), (150, 100)] {
            assert_eq!(out.canvas.pixel(x, y), [0, 200, 0, 255], "({x},{y})");
        }
    }

    #[test]
    fn flip_mirrors_the_picture() {
        let style = plain_style();
        let placement = Placement {
            flip_h: true,
            ..Placement::default()
        };
        let scene = scene(&style, placement, (2, 1));
        // Linke Hälfte rot, rechte blau; gespiegelt ist es umgekehrt.
        let bitmap = Bitmap {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
        };
        let out = run(&scene, 300, 200, Some(bitmap));
        assert!(out.canvas.pixel(20, 100)[2] > 200);
        assert!(out.canvas.pixel(280, 100)[0] > 200);
    }

    #[test]
    fn progress_can_cancel() {
        let style = plain_style();
        let scene = scene(&style, Placement::default(), (300, 200));
        let mut load = |_: usize, _: u32| Some(solid_bitmap(3, 2, [1, 2, 3]));
        let mut text = |_: &mut Canvas, _: &SceneText, _: f32| {};
        let mut calls = 0;
        let mut progress = |_: f32| {
            calls += 1;
            calls < 2
        };
        let mut hooks = RenderHooks {
            load_image: &mut load,
            draw_text: &mut text,
            progress: &mut progress,
        };
        assert!(render_scene(&scene, 30, 20, None, &mut hooks).is_none());
    }

    #[test]
    fn texts_are_handed_to_the_text_hook() {
        let style = plain_style();
        let item = TextItem {
            align: TextAlign::Center,
            ..TextItem::from_kind(1, collage_core::TextKind::Title, "Hallo".into())
        };
        let scene = build(&SceneInput {
            canvas: Ratio::new(3, 2).unwrap(),
            style: &style,
            cells: &[],
            images: &[],
            texts: &[item],
        });
        let mut seen = Vec::new();
        let mut load = |_: usize, _: u32| None;
        let mut text = |_: &mut Canvas, t: &SceneText, s: f32| seen.push((t.text.clone(), s));
        let mut progress = |_: f32| true;
        let mut hooks = RenderHooks {
            load_image: &mut load,
            draw_text: &mut text,
            progress: &mut progress,
        };
        render_scene(&scene, 300, 200, None, &mut hooks).unwrap();
        assert_eq!(seen, vec![("Hallo".to_owned(), 300.0)]);
    }

    /// Zeitmessung; Aufruf: `cargo test --release -p collage-export -- --ignored --nocapture timing`.
    #[test]
    #[ignore]
    fn timing_large_export() {
        let mut style = plain_style();
        style.margin = [3.0; 4];
        style.gap_linked = true;
        style.gap_x = 2.0;
        style.border_width = 1.0;
        style.corners = collage_core::CornerStyle::Rounded;
        style.corner_radius = 2.0;
        style.shadow.enabled = true;
        let cells: Vec<NRect> = (0..6)
            .map(|i| NRect::new((i % 3) as f32 / 3.0, (i / 3) as f32 / 2.0, 1.0 / 3.0, 0.5))
            .collect();
        let inputs: Vec<SceneImageInput> = (0..6)
            .map(|_| SceneImageInput {
                size: (6000, 4000),
                placement: Placement::default(),
                border: None,
                radius: None,
            })
            .collect();
        let scene = build(&SceneInput {
            canvas: Ratio::new(3, 2).unwrap(),
            style: &style,
            cells: &cells,
            images: &inputs,
            texts: &[],
        });
        let source = solid_bitmap(2400, 1600, [120, 90, 60]);
        let mut load = |_: usize, _: u32| {
            Some(Bitmap {
                width: source.width,
                height: source.height,
                rgba: source.rgba.clone(),
            })
        };
        let mut text = |_: &mut Canvas, _: &SceneText, _: f32| {};
        let mut progress = |_: f32| true;
        let mut hooks = RenderHooks {
            load_image: &mut load,
            draw_text: &mut text,
            progress: &mut progress,
        };
        let start = std::time::Instant::now();
        let out = render_scene(&scene, 6000, 4000, None, &mut hooks).unwrap();
        eprintln!("6000x4000, 6 Bilder: {:?}", start.elapsed());
        assert!(out.skipped.is_empty());
    }
}
