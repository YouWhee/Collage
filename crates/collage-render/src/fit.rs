//! Zuschnitt-Mathematik: Wo liegt ein Bild in seiner Fläche?
//!
//! Das Bild hat die Höhe `s` und die Breite `s * aspect`, wird um seine Mitte gedreht und liegt
//! mit dem Mittelpunkt bei Flächenmitte plus Verschiebung. Es wird immer gleichmäßig skaliert,
//! also nie verzerrt.

use collage_core::{FitMode, Placement};
use collage_layout::NRect;

use crate::geom::{rotate, P};

/// Lage des Bildes in Längeneinheiten (oder nach [`ImageXform::scaled`] in Bildschirmpunkten).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageXform {
    pub center: P,
    /// Größe des ungedrehten Bildes.
    pub width: f32,
    pub height: f32,
    /// Drehung im Uhrzeigersinn in Grad.
    pub rotation: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl ImageXform {
    /// Eckpunkte des gedrehten Bildes: oben links, oben rechts, unten rechts, unten links.
    pub fn corners(&self) -> [P; 4] {
        let (hw, hh) = (self.width / 2.0, self.height / 2.0);
        [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)].map(|p| {
            let r = rotate(p, self.rotation);
            (self.center.0 + r.0, self.center.1 + r.1)
        })
    }

    /// Texturkoordinate (0..1) zu einem Punkt in derselben Einheit wie `center`.
    pub fn uv(&self, p: P) -> (f32, f32) {
        let local = rotate((p.0 - self.center.0, p.1 - self.center.1), -self.rotation);
        let mut u = local.0 / self.width.max(1e-9) + 0.5;
        let mut v = local.1 / self.height.max(1e-9) + 0.5;
        if self.flip_h {
            u = 1.0 - u;
        }
        if self.flip_v {
            v = 1.0 - v;
        }
        (u, v)
    }

    /// Wie `self`, aber mit `factor` multipliziert und um `origin` verschoben (Einheit wechseln).
    pub fn scaled(&self, factor: f32, origin: P) -> ImageXform {
        ImageXform {
            center: (
                origin.0 + self.center.0 * factor,
                origin.1 + self.center.1 * factor,
            ),
            width: self.width * factor,
            height: self.height * factor,
            ..*self
        }
    }
}

/// Seitenverhältnis (Breite / Höhe) eines Bildes; 1.0 bei unbekannter Größe.
pub fn aspect_of(width: u32, height: u32) -> f32 {
    if width == 0 || height == 0 {
        1.0
    } else {
        width as f32 / height as f32
    }
}

/// Kleinste Bildhöhe `s`, bei der das gedrehte und um `offset` verschobene Bild die Fläche
/// (Breite `iw`, Höhe `ih`, Mitte im Ursprung) vollständig bedeckt.
pub fn cover_scale(aspect: f32, iw: f32, ih: f32, rotation: f32, offset: P) -> f32 {
    let mut best = 0.0_f32;
    for corner in corners_of(iw, ih) {
        let d = (corner.0 - offset.0, corner.1 - offset.1);
        let (ux, uy) = axes(rotation);
        let along_x = (ux.0 * d.0 + ux.1 * d.1).abs();
        let along_y = (uy.0 * d.0 + uy.1 * d.1).abs();
        best = best
            .max(2.0 * along_x / aspect.max(1e-9))
            .max(2.0 * along_y);
    }
    best
}

/// Bildhöhe `s`, bei der das gedrehte Bild vollständig in die Fläche passt.
pub fn fit_scale(aspect: f32, iw: f32, ih: f32, rotation: f32) -> f32 {
    let (s, c) = rotation.to_radians().sin_cos();
    let (s, c) = (s.abs(), c.abs());
    let box_w = aspect * c + s; // Breite des gedrehten Bildes bei Höhe 1
    let box_h = aspect * s + c;
    (iw / box_w.max(1e-9)).min(ih / box_h.max(1e-9))
}

/// Einheitsvektoren der Bildachsen in Flächenkoordinaten (x-Achse, y-Achse).
fn axes(rotation: f32) -> (P, P) {
    let (s, c) = rotation.to_radians().sin_cos();
    ((c, s), (-s, c))
}

fn corners_of(iw: f32, ih: f32) -> [P; 4] {
    let (hw, hh) = (iw / 2.0, ih / 2.0);
    [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
}

/// Schiebt `offset` (Einheit der Fläche, Mitte im Ursprung) so zurecht, dass ein Bild der Höhe `s`
/// die Fläche weiterhin vollständig bedeckt. Gibt den korrigierten Wert zurück.
fn clamp_offset_cover(aspect: f32, s: f32, iw: f32, ih: f32, rotation: f32, offset: P) -> P {
    let (ux, uy) = axes(rotation);
    let half = [(ux, s * aspect / 2.0), (uy, s / 2.0)];
    let mut o = offset;
    for _ in 0..100 {
        let mut worst = 0.0_f32;
        for corner in corners_of(iw, ih) {
            for (u, h) in half {
                let value = u.0 * (corner.0 - o.0) + u.1 * (corner.1 - o.1);
                let excess = if value > h {
                    value - h
                } else if value < -h {
                    value + h
                } else {
                    continue;
                };
                // value - u·delta soll in [-h, h] liegen: o wandert um excess entlang u.
                o = (o.0 + u.0 * excess, o.1 + u.1 * excess);
                worst = worst.max(excess.abs());
            }
        }
        if worst < 1e-7 {
            break;
        }
    }
    o
}

/// Tatsächlich wirkende Verschiebung als Anteil der Flächengröße (nach Begrenzung).
pub fn clamp_offset_fraction(placement: &Placement, aspect: f32, inner: NRect) -> (f32, f32) {
    let offset = effective(placement, aspect, inner).1;
    if inner.w <= 0.0 || inner.h <= 0.0 {
        return (0.0, 0.0);
    }
    (offset.0 / inner.w, offset.1 / inner.h)
}

/// Gibt (Bildhöhe `s`, begrenzte Verschiebung in Flächeneinheiten) zurück.
fn effective(placement: &Placement, aspect: f32, inner: NRect) -> (f32, P) {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let wanted = (placement.offset_x * inner.w, placement.offset_y * inner.h);
    let rotation = placement.rotation;
    match placement.mode {
        FitMode::Fill => {
            let base = cover_scale(aspect, inner.w, inner.h, rotation, (0.0, 0.0));
            let s = base * placement.zoom.max(1.0);
            let offset = clamp_offset_cover(aspect, s, inner.w, inner.h, rotation, wanted);
            (s, offset)
        }
        FitMode::Fit => {
            let s = fit_scale(aspect, inner.w, inner.h, rotation) * placement.zoom;
            let offset = (
                wanted.0.clamp(-inner.w / 2.0, inner.w / 2.0),
                wanted.1.clamp(-inner.h / 2.0, inner.h / 2.0),
            );
            (s, offset)
        }
    }
}

/// Berechnet die Lage des Bildes in der Fläche `inner` (alle Werte in Längeneinheiten).
pub fn resolve(placement: &Placement, aspect: f32, inner: NRect) -> ImageXform {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let (s, offset) = effective(placement, aspect, inner);
    ImageXform {
        center: (
            inner.x + inner.w / 2.0 + offset.0,
            inner.y + inner.h / 2.0 + offset.1,
        ),
        width: s * aspect,
        height: s,
        rotation: placement.rotation,
        flip_h: placement.flip_h,
        flip_v: placement.flip_v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{clip_convex, polygon_area};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn inner(w: f32, h: f32) -> NRect {
        NRect::new(0.0, 0.0, w, h)
    }

    #[test]
    fn cover_without_rotation() {
        // Querformat-Bild in quadratischer Fläche: Höhe füllt, Breite steht über.
        assert!(close(cover_scale(1.5, 1.0, 1.0, 0.0, (0.0, 0.0)), 1.0));
        // Quadratisches Bild in 2:1-Fläche: Breite bestimmt.
        assert!(close(cover_scale(1.0, 2.0, 1.0, 0.0, (0.0, 0.0)), 2.0));
    }

    #[test]
    fn cover_with_quarter_turn_swaps_axes() {
        // Bild 1.5:1 um 90° gedreht in einer Fläche 1:1: Seiten tauschen.
        assert!(close(cover_scale(1.5, 1.0, 1.0, 90.0, (0.0, 0.0)), 1.0));
        // In einer 3:2-Fläche (1.5 x 1.0): gedrehtes Bild braucht Höhe s mit s >= 1.5 (screen x) und s*1.5 >= 1.0.
        assert!(close(cover_scale(1.5, 1.5, 1.0, 90.0, (0.0, 0.0)), 1.5));
    }

    #[test]
    fn fit_scale_keeps_whole_image_visible() {
        assert!(close(fit_scale(1.5, 1.0, 1.0, 0.0), 1.0 / 1.5));
        // Um 90° gedreht: ein Bild 1.5:1 hat dann Breite 1 und Höhe 1.5.
        assert!(close(fit_scale(1.5, 1.0, 1.0, 90.0), 1.0 / 1.5));
        assert!(close(fit_scale(1.5, 3.0, 1.0, 90.0), 1.0 / 1.5));
    }

    #[test]
    fn fill_never_leaves_gaps_for_any_rotation_and_offset() {
        let rect = inner(1.5, 1.0);
        for aspect in [0.4_f32, 1.0, 1.5, 3.0] {
            for rotation in [
                -180.0_f32, -135.0, -90.0, -33.0, 0.0, 17.0, 45.0, 90.0, 123.0, 180.0,
            ] {
                for (ox, oy) in [(0.0, 0.0), (5.0, 0.0), (0.0, -5.0), (-5.0, 5.0), (0.3, 0.2)] {
                    for zoom in [1.0, 1.7, 8.0] {
                        let p = Placement {
                            zoom,
                            offset_x: ox,
                            offset_y: oy,
                            rotation,
                            ..Placement::default()
                        };
                        let xf = resolve(&p, aspect, rect);
                        let area = polygon_area(&clip_convex(
                            &[(0.0, 0.0), (1.5, 0.0), (1.5, 1.0), (0.0, 1.0)],
                            &xf.corners(),
                        ));
                        assert!(
                            (area - 1.5).abs() < 1e-3,
                            "Lücke: aspect {aspect} rot {rotation} off ({ox},{oy}) zoom {zoom}: Fläche {area}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn offset_limits_without_rotation() {
        let rect = inner(1.0, 1.0);
        let p = Placement {
            offset_x: 9.0,
            offset_y: 9.0,
            ..Placement::default()
        };
        // Bild 1.5:1 in 1x1: horizontal 0.25 Spielraum, vertikal keiner.
        let (fx, fy) = clamp_offset_fraction(&p, 1.5, rect);
        assert!(close(fx, 0.25) && close(fy, 0.0), "{fx} {fy}");
        let q = Placement {
            offset_x: -9.0,
            ..Placement::default()
        };
        assert!(close(clamp_offset_fraction(&q, 1.5, rect).0, -0.25));
    }

    #[test]
    fn zoom_gives_more_room() {
        let p = Placement {
            zoom: 2.0,
            offset_x: 9.0,
            ..Placement::default()
        };
        // Bild 2x so groß: Breite 3.0, Höhe 2.0 in 1x1 -> Spielraum 1.0 horizontal.
        let (fx, _) = clamp_offset_fraction(&p, 1.5, inner(1.0, 1.0));
        assert!(close(fx, 1.0), "{fx}");
    }

    #[test]
    fn fit_mode_shows_whole_image_and_keeps_it_near_the_cell() {
        let p = Placement {
            mode: FitMode::Fit,
            offset_x: 9.0,
            ..Placement::default()
        };
        let xf = resolve(&p, 1.5, inner(1.0, 1.0));
        assert!(close(xf.width, 1.0) && close(xf.height, 1.0 / 1.5));
        assert!(close(xf.center.0, 1.0)); // höchstens um eine halbe Fläche versetzt
                                          // Ohne Verschiebung mittig:
        let c = resolve(
            &Placement {
                mode: FitMode::Fit,
                ..Placement::default()
            },
            1.5,
            inner(1.0, 1.0),
        );
        assert!(close(c.center.0, 0.5) && close(c.center.1, 0.5));
    }

    #[test]
    fn images_are_never_distorted() {
        for aspect in [0.5_f32, 1.0, 2.0] {
            for mode in [FitMode::Fill, FitMode::Fit] {
                let p = Placement {
                    mode,
                    rotation: 30.0,
                    zoom: 1.3,
                    ..Placement::default()
                };
                let xf = resolve(&p, aspect, inner(1.2, 0.7));
                assert!(close(xf.width / xf.height, aspect));
            }
        }
    }

    #[test]
    fn uv_mapping() {
        let xf = ImageXform {
            center: (10.0, 5.0),
            width: 4.0,
            height: 2.0,
            rotation: 0.0,
            flip_h: false,
            flip_v: false,
        };
        let (u, v) = xf.uv((10.0, 5.0));
        assert!(close(u, 0.5) && close(v, 0.5));
        let (u, v) = xf.uv((12.0, 4.0));
        assert!(close(u, 1.0) && close(v, 0.0));
        let flipped = ImageXform {
            flip_h: true,
            flip_v: true,
            ..xf
        };
        let (u, v) = flipped.uv((12.0, 4.0));
        assert!(close(u, 0.0) && close(v, 1.0));
        // Um 90° gedreht liegt die rechte Bildkante unten.
        let turned = ImageXform {
            rotation: 90.0,
            ..xf
        };
        let (u, v) = turned.uv((10.0, 7.0));
        assert!(close(u, 1.0) && close(v, 0.5), "{u} {v}");
    }

    #[test]
    fn corners_and_scaling() {
        let xf = ImageXform {
            center: (1.0, 1.0),
            width: 2.0,
            height: 2.0,
            rotation: 90.0,
            flip_h: false,
            flip_v: false,
        };
        let c = xf.corners();
        // Oben links (-1,-1) um 90° gedreht wird zu (1,-1) relativ zur Mitte.
        assert!(close(c[0].0, 2.0) && close(c[0].1, 0.0));
        let s = xf.scaled(10.0, (100.0, 200.0));
        assert!(close(s.center.0, 110.0) && close(s.center.1, 210.0) && close(s.width, 20.0));
    }
}
