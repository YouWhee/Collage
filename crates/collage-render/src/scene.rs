//! Aus Format, Layout und Gestaltung wird eine Szene: fertig berechnete Flächen, Rahmen, Schatten,
//! Bildlagen und Texte. Alle Längen sind Vielfache der **langen Kante** der Collage (lange Kante = 1.0).
//!
//! Vorschau (egui) und später der Export zeichnen dieselbe Szene, nur mit unterschiedlicher Auflösung.

use collage_core::{
    Background, Placement, Ratio, Rgba, Style, TextAlign, TextItem, TEXT_BORDER_MAX,
};
use collage_layout::NRect;

use crate::fit::{aspect_of, resolve, ImageXform};
use crate::geom::P;

/// Größe der Collage in Längeneinheiten der langen Kante: (Breite, Höhe).
pub fn canvas_size(ratio: Ratio) -> (f32, f32) {
    let (w, h) = (ratio.w() as f32, ratio.h() as f32);
    if w >= h {
        (1.0, h / w)
    } else {
        (w / h, 1.0)
    }
}

/// Angaben zu einem Bild für die Szene.
#[derive(Debug, Clone, Copy)]
pub struct SceneImageInput {
    /// Abmessungen nach EXIF-Ausrichtung; (0, 0), solange das Bild nicht geladen ist.
    pub size: (u32, u32),
    pub placement: Placement,
    /// Einzelne Rahmenbreite in Prozent der langen Kante.
    pub border: Option<f32>,
    /// Einzelner Eckenradius in Prozent der langen Kante.
    pub radius: Option<f32>,
}

pub struct SceneInput<'a> {
    pub canvas: Ratio,
    pub style: &'a Style,
    /// Normierte Zellen aus der Layout-Engine; Zelle `i` gehört zu Bild `i`.
    pub cells: &'a [NRect],
    pub images: &'a [SceneImageInput],
    pub texts: &'a [TextItem],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSpec {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    /// Farbe inklusive Deckkraft im Alphakanal.
    pub color: Rgba,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneImage {
    pub index: usize,
    /// Fläche samt Rahmen.
    pub outer: NRect,
    /// Fläche innerhalb des Rahmens, in der das Bild liegt.
    pub inner: NRect,
    pub border: f32,
    pub border_color: Rgba,
    pub radius_outer: f32,
    pub radius_inner: f32,
    pub shadow: Option<ShadowSpec>,
    /// Lage des Bildes; `None`, solange es nicht geladen ist.
    pub xform: Option<ImageXform>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneText {
    pub id: u64,
    pub text: String,
    pub font: Option<String>,
    pub size: f32,
    pub color: Rgba,
    /// Ankerpunkt in Längeneinheiten.
    pub anchor: P,
    pub align: TextAlign,
    /// Innenabstand in Längeneinheiten (0 ohne Hintergrund und Rahmen).
    pub padding: f32,
    pub background: Option<Rgba>,
    /// Rahmenstärke in Längeneinheiten und Farbe.
    pub border: Option<(f32, Rgba)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub width: f32,
    pub height: f32,
    pub background: Background,
    pub images: Vec<SceneImage>,
    pub texts: Vec<SceneText>,
}

impl Scene {
    /// Index des Bildes, dessen Fläche den Punkt `p` (Längeneinheiten) enthält.
    pub fn cell_at(&self, p: P) -> Option<usize> {
        self.images
            .iter()
            .rev()
            .find(|img| {
                let o = img.outer;
                p.0 >= o.x && p.0 <= o.right() && p.1 >= o.y && p.1 <= o.bottom()
            })
            .map(|img| img.index)
    }
}

/// Fläche (in Längeneinheiten) innerhalb des Außenrandes, auf die sich die normierten Zellen beziehen.
/// Der Rand ist so begrenzt, dass immer Platz für die Bilder bleibt.
pub fn layout_area(canvas: Ratio, style: &Style) -> NRect {
    let (cw, ch) = canvas_size(canvas);
    let m = style.margins_l();
    let (mt, mr, mb, ml) = (
        m[0].clamp(0.0, ch * 0.4),
        m[1].clamp(0.0, cw * 0.4),
        m[2].clamp(0.0, ch * 0.4),
        m[3].clamp(0.0, cw * 0.4),
    );
    NRect::new(ml, mt, (cw - ml - mr).max(1e-3), (ch - mt - mb).max(1e-3))
}

/// Berechnet die Szene.
pub fn build(input: &SceneInput) -> Scene {
    let (cw, ch) = canvas_size(input.canvas);
    let style = input.style;
    let area = layout_area(input.canvas, style);
    let (gap_x, gap_y) = style.gap_l();

    let shadow = style.shadow.enabled.then(|| ShadowSpec {
        dx: style.shadow.offset_x / 100.0,
        dy: style.shadow.offset_y / 100.0,
        blur: style.shadow.blur / 100.0,
        color: style
            .shadow
            .color
            .with_alpha((style.shadow.opacity.clamp(0.0, 1.0) * 255.0).round() as u8),
    });

    const EDGE: f32 = 1e-4;
    let images = input
        .cells
        .iter()
        .zip(input.images)
        .enumerate()
        .map(|(index, (cell, image))| {
            let x0 = area.x + cell.x * area.w;
            let y0 = area.y + cell.y * area.h;
            let (w, h) = (cell.w * area.w, cell.h * area.h);

            // Der Abstand wird zwischen den Nachbarn geteilt; an der Außenkante gilt nur der Rand.
            let mut left = if cell.x <= EDGE { 0.0 } else { gap_x / 2.0 };
            let mut right = if cell.right() >= 1.0 - EDGE {
                0.0
            } else {
                gap_x / 2.0
            };
            let mut top = if cell.y <= EDGE { 0.0 } else { gap_y / 2.0 };
            let mut bottom = if cell.bottom() >= 1.0 - EDGE {
                0.0
            } else {
                gap_y / 2.0
            };
            shrink_insets(&mut left, &mut right, w);
            shrink_insets(&mut top, &mut bottom, h);
            let outer = NRect::new(x0 + left, y0 + top, w - left - right, h - top - bottom);

            let short = outer.w.min(outer.h);
            let border =
                (image.border.unwrap_or(style.border_width) / 100.0).clamp(0.0, short * 0.45);
            let inner = NRect::new(
                outer.x + border,
                outer.y + border,
                outer.w - 2.0 * border,
                outer.h - 2.0 * border,
            );
            let radius_outer = image
                .radius
                .map(|r| r / 100.0)
                .unwrap_or_else(|| style.base_radius_l())
                .clamp(0.0, short / 2.0);
            let radius_inner = (radius_outer - border)
                .max(0.0)
                .min(inner.w.min(inner.h) / 2.0);

            let xform = (image.size.0 > 0 && image.size.1 > 0).then(|| {
                resolve(
                    &image.placement,
                    aspect_of(image.size.0, image.size.1),
                    inner,
                )
            });

            SceneImage {
                index,
                outer,
                inner,
                border,
                border_color: style.border_color,
                radius_outer,
                radius_inner,
                shadow,
                xform,
            }
        })
        .collect();

    let texts = input
        .texts
        .iter()
        .map(|t| SceneText {
            id: t.id,
            text: t.text.clone(),
            font: t.font.clone(),
            size: t.size / 100.0,
            color: t.color,
            anchor: (t.x.clamp(0.0, 1.0) * cw, t.y.clamp(0.0, 1.0) * ch),
            align: t.align,
            padding: t.effective_padding() / 100.0,
            background: t.bg_on.then_some(t.bg_color),
            border: t.border_on.then(|| {
                (
                    t.border_width.clamp(0.0, TEXT_BORDER_MAX) / 100.0,
                    t.border_color,
                )
            }),
        })
        .collect();

    Scene {
        width: cw,
        height: ch,
        background: style.background,
        images,
        texts,
    }
}

/// Begrenzt die Summe zweier Abstände auf 80 % der Fläche.
fn shrink_insets(a: &mut f32, b: &mut f32, length: f32) {
    let limit = length * 0.8;
    let sum = *a + *b;
    if sum > limit && sum > 0.0 {
        let k = limit / sum;
        *a *= k;
        *b *= k;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use collage_core::{CornerStyle, FitMode, Style, StylePreset, TextKind};
    use collage_layout::{generate, LayoutKind, LayoutRequest};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn inputs(n: usize) -> Vec<SceneImageInput> {
        (0..n)
            .map(|_| SceneImageInput {
                size: (1500, 1000),
                placement: Placement::default(),
                border: None,
                radius: None,
            })
            .collect()
    }

    fn scene_for(ratio: Ratio, style: &Style, kind: LayoutKind, n: usize) -> Scene {
        let cells = generate(
            kind,
            &LayoutRequest {
                count: n,
                canvas_aspect: ratio.value(),
                image_aspects: &[],
                seed: 0,
            },
        );
        build(&SceneInput {
            canvas: ratio,
            style,
            cells: &cells,
            images: &inputs(n),
            texts: &[],
        })
    }

    #[test]
    fn canvas_size_follows_long_edge() {
        assert_eq!(canvas_size(Ratio::new(1, 1).unwrap()), (1.0, 1.0));
        assert_eq!(canvas_size(Ratio::new(3, 2).unwrap()), (1.0, 2.0 / 3.0));
        assert_eq!(canvas_size(Ratio::new(2, 3).unwrap()), (2.0 / 3.0, 1.0));
    }

    #[test]
    fn margin_and_gap_are_exact() {
        let mut style = Style::from_preset(StylePreset::Clean);
        style.margin = [3.0, 3.0, 3.0, 3.0];
        style.gap_x = 2.0;
        style.gap_y = 2.0;
        let ratio = Ratio::new(3, 2).unwrap();
        // Zwei Spalten
        let cells = vec![
            NRect::new(0.0, 0.0, 0.5, 1.0),
            NRect::new(0.5, 0.0, 0.5, 1.0),
        ];
        let scene = build(&SceneInput {
            canvas: ratio,
            style: &style,
            cells: &cells,
            images: &inputs(2),
            texts: &[],
        });
        let (a, b) = (&scene.images[0].outer, &scene.images[1].outer);
        assert!(close(a.x, 0.03), "linker Rand {}", a.x);
        assert!(close(b.x - a.right(), 0.02), "Abstand {}", b.x - a.right());
        assert!(close(scene.width - b.right(), 0.03));
        assert!(close(a.y, 0.03) && close(scene.height - a.bottom(), 0.03));
    }

    #[test]
    fn zero_spacing_tiles_the_canvas() {
        let style = Style::from_preset(StylePreset::Borderless);
        let ratio = Ratio::new(4, 3).unwrap();
        for kind in LayoutKind::ALL {
            let n = 9;
            let scene = scene_for(ratio, &style, kind, n);
            let area: f32 = scene.images.iter().map(|i| i.outer.area()).sum();
            assert!(
                close(area, scene.width * scene.height),
                "{}: Fläche {area}",
                kind.id()
            );
        }
    }

    #[test]
    fn gaps_never_overlap_cells() {
        let mut style = Style::from_preset(StylePreset::Gallery);
        style.gap_x = 6.0;
        style.gap_y = 6.0;
        style.margin = [15.0; 4];
        for kind in LayoutKind::ALL {
            let scene = scene_for(Ratio::new(1, 1).unwrap(), &style, kind, 14);
            for (i, a) in scene.images.iter().enumerate() {
                assert!(
                    a.outer.w > 0.0 && a.outer.h > 0.0,
                    "{} Zelle {i}",
                    kind.id()
                );
                for b in scene.images.iter().skip(i + 1) {
                    let ow = a.outer.right().min(b.outer.right()) - a.outer.x.max(b.outer.x);
                    let oh = a.outer.bottom().min(b.outer.bottom()) - a.outer.y.max(b.outer.y);
                    assert!(ow <= 1e-5 || oh <= 1e-5, "{} überlappt", kind.id());
                }
            }
        }
    }

    #[test]
    fn border_and_radius() {
        let style = Style {
            border_width: 1.0,
            corners: CornerStyle::Rounded,
            corner_radius: 3.0,
            ..Style::default()
        };
        let cells = vec![NRect::UNIT];
        let mut images = inputs(1);
        let scene = build(&SceneInput {
            canvas: Ratio::new(1, 1).unwrap(),
            style: &style,
            cells: &cells,
            images: &images,
            texts: &[],
        });
        let img = &scene.images[0];
        assert!(close(img.border, 0.01));
        assert!(close(img.inner.w, img.outer.w - 0.02));
        assert!(close(img.radius_outer, 0.03) && close(img.radius_inner, 0.02));

        // Einzelwerte überschreiben die Vorgaben.
        images[0].border = Some(0.0);
        images[0].radius = Some(0.0);
        let scene = build(&SceneInput {
            canvas: Ratio::new(1, 1).unwrap(),
            style: &style,
            cells: &cells,
            images: &images,
            texts: &[],
        });
        assert!(close(scene.images[0].border, 0.0) && close(scene.images[0].radius_outer, 0.0));
    }

    #[test]
    fn huge_border_and_radius_are_limited() {
        let style = Style {
            border_width: 5.0,
            corners: CornerStyle::Rounded,
            corner_radius: 10.0,
            ..Style::default()
        };
        let cells = vec![NRect::new(0.0, 0.0, 0.01, 0.01)];
        let scene = build(&SceneInput {
            canvas: Ratio::new(1, 1).unwrap(),
            style: &style,
            cells: &cells,
            images: &inputs(1),
            texts: &[],
        });
        let img = &scene.images[0];
        assert!(img.inner.w > 0.0 && img.inner.h > 0.0);
        assert!(img.radius_outer <= img.outer.w.min(img.outer.h) / 2.0 + 1e-6);
        assert!(img.radius_inner <= img.inner.w.min(img.inner.h) / 2.0 + 1e-6);
    }

    #[test]
    fn extreme_margins_leave_room() {
        let style = Style {
            margin_linked: false,
            margin: [15.0; 4],
            ..Style::default()
        };
        let scene = scene_for(Ratio::new(10, 16).unwrap(), &style, LayoutKind::Grid, 4);
        assert!(scene
            .images
            .iter()
            .all(|i| i.outer.w > 0.0 && i.outer.h > 0.0));
    }

    #[test]
    fn unloaded_images_have_no_transform() {
        let style = Style::default();
        let cells = vec![NRect::UNIT];
        let images = vec![SceneImageInput {
            size: (0, 0),
            placement: Placement::default(),
            border: None,
            radius: None,
        }];
        let scene = build(&SceneInput {
            canvas: Ratio::new(3, 2).unwrap(),
            style: &style,
            cells: &cells,
            images: &images,
            texts: &[],
        });
        assert!(scene.images[0].xform.is_none());
    }

    #[test]
    fn fit_mode_transform_stays_in_cell() {
        let style = Style::from_preset(StylePreset::Borderless);
        let cells = vec![NRect::UNIT];
        let mut images = inputs(1);
        images[0].placement.mode = FitMode::Fit;
        let scene = build(&SceneInput {
            canvas: Ratio::new(1, 1).unwrap(),
            style: &style,
            cells: &cells,
            images: &images,
            texts: &[],
        });
        let xf = scene.images[0].xform.unwrap();
        assert!(xf.width <= 1.0 + 1e-5 && xf.height <= 1.0 + 1e-5);
    }

    #[test]
    fn shadow_and_texts() {
        let mut style = Style::default();
        style.shadow.enabled = true;
        style.shadow.opacity = 0.5;
        style.shadow.offset_x = 1.0;
        let text = TextItem::from_kind(5, TextKind::Title, "Hallo".into());
        let cells = vec![NRect::UNIT];
        let scene = build(&SceneInput {
            canvas: Ratio::new(3, 2).unwrap(),
            style: &style,
            cells: &cells,
            images: &inputs(1),
            texts: &[text],
        });
        let shadow = scene.images[0].shadow.unwrap();
        assert!(close(shadow.dx, 0.01) && shadow.color.a == 128);
        let t = &scene.texts[0];
        assert!(close(t.size, 0.06));
        assert!(close(t.anchor.0, 0.5) && close(t.anchor.1, 0.07 * (2.0 / 3.0)));
    }

    #[test]
    fn hit_testing_finds_the_right_cell() {
        let style = Style::from_preset(StylePreset::Borderless);
        let scene = scene_for(Ratio::new(1, 1).unwrap(), &style, LayoutKind::Grid, 4);
        assert_eq!(scene.cell_at((0.25, 0.25)), Some(0));
        assert_eq!(scene.cell_at((0.75, 0.25)), Some(1));
        assert_eq!(scene.cell_at((0.25, 0.75)), Some(2));
        assert_eq!(scene.cell_at((0.75, 0.75)), Some(3));
        assert_eq!(scene.cell_at((2.0, 2.0)), None);
    }
}
