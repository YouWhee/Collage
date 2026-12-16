//! Geometrie-Helfer: Drehung, abgerundete Rechtecke, Polygon-Beschneidung, Verlaufsparameter.
//!
//! Koordinaten: x nach rechts, y nach unten (wie auf dem Bildschirm). Positive Winkel drehen
//! im Uhrzeigersinn.

use std::f32::consts::{FRAC_PI_2, PI};

use collage_layout::NRect;

pub type P = (f32, f32);

/// Dreht `p` um den Ursprung um `deg` Grad (im Uhrzeigersinn).
pub fn rotate(p: P, deg: f32) -> P {
    let (s, c) = deg.to_radians().sin_cos();
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c)
}

/// Rechteck mit abgerundeten Ecken als Polygon (im Uhrzeigersinn, beginnend an der linken Seite der
/// linken oberen Ecke). Jede Ecke besteht aus `segs + 1` Punkten, auch bei Radius 0. Dadurch haben
/// Polygone mit gleichem `segs` immer gleich viele Punkte, was für Rahmenringe nötig ist.
pub fn rounded_rect_polygon(rect: NRect, radius: f32, segs: usize) -> Vec<P> {
    let segs = segs.max(1);
    let r = radius.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0);
    let corners = [
        (rect.x + r, rect.y + r, PI),
        (rect.right() - r, rect.y + r, 1.5 * PI),
        (rect.right() - r, rect.bottom() - r, 0.0),
        (rect.x + r, rect.bottom() - r, FRAC_PI_2),
    ];
    let mut out = Vec::with_capacity(4 * (segs + 1));
    for (cx, cy, start) in corners {
        for i in 0..=segs {
            let a = start + (i as f32 / segs as f32) * FRAC_PI_2;
            out.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    out
}

/// Vorzeichenbehaftete Fläche (positiv bei Umlauf im Uhrzeigersinn auf dem Bildschirm).
pub fn polygon_area(poly: &[P]) -> f32 {
    let n = poly.len();
    let mut sum = 0.0;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        sum += a.0 * b.1 - b.0 * a.1;
    }
    sum / 2.0
}

/// Beschneidet das konvexe Polygon `subject` mit dem konvexen Polygon `clip`
/// (Sutherland-Hodgman). Das Ergebnis ist leer, wenn sich beide nicht überlappen.
pub fn clip_convex(subject: &[P], clip: &[P]) -> Vec<P> {
    if subject.len() < 3 || clip.len() < 3 {
        return Vec::new();
    }
    let sign = if polygon_area(clip) >= 0.0 { 1.0 } else { -1.0 };
    let mut output = subject.to_vec();
    for i in 0..clip.len() {
        if output.is_empty() {
            break;
        }
        let a = clip[i];
        let b = clip[(i + 1) % clip.len()];
        let inside = |p: P| sign * ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) >= 0.0;

        let input = std::mem::take(&mut output);
        let n = input.len();
        for j in 0..n {
            let cur = input[j];
            let prev = input[(j + n - 1) % n];
            match (inside(cur), inside(prev)) {
                (true, true) => output.push(cur),
                (true, false) => {
                    output.push(intersect(prev, cur, a, b));
                    output.push(cur);
                }
                (false, true) => output.push(intersect(prev, cur, a, b)),
                (false, false) => {}
            }
        }
    }
    output
}

/// Schnittpunkt der Geraden p-q mit der Geraden a-b.
fn intersect(p: P, q: P, a: P, b: P) -> P {
    let d1 = (q.0 - p.0, q.1 - p.1);
    let d2 = (b.0 - a.0, b.1 - a.1);
    let denom = d1.0 * d2.1 - d1.1 * d2.0;
    if denom.abs() < 1e-12 {
        return q;
    }
    let t = ((a.0 - p.0) * d2.1 - (a.1 - p.1) * d2.0) / denom;
    (p.0 + d1.0 * t, p.1 + d1.1 * t)
}

/// Dreiecke für einen Ring zwischen zwei Polygonen mit je `n` Punkten (außen `0..n`, innen `n..2n`).
pub fn ring_triangles(n: usize) -> Vec<[u32; 3]> {
    let mut out = Vec::with_capacity(2 * n);
    for i in 0..n {
        let j = (i + 1) % n;
        let (i, j, n) = (i as u32, j as u32, n as u32);
        out.push([i, j, n + i]);
        out.push([j, n + j, n + i]);
    }
    out
}

/// Verlaufsposition (0.0 bis 1.0) an den vier Ecken eines Rechtecks: oben links, oben rechts,
/// unten rechts, unten links. Winkel 0° läuft von links nach rechts, 90° von oben nach unten.
///
/// Ein linearer Verlauf lässt sich exakt durch Farben an den Ecken darstellen,
/// weil Farben auf Dreiecken linear interpoliert werden.
pub fn gradient_corner_params(width: f32, height: f32, angle_deg: f32) -> [f32; 4] {
    let (s, c) = angle_deg.to_radians().sin_cos();
    let corners = [
        (-width / 2.0, -height / 2.0),
        (width / 2.0, -height / 2.0),
        (width / 2.0, height / 2.0),
        (-width / 2.0, height / 2.0),
    ];
    let t = corners.map(|p| p.0 * c + p.1 * s);
    let min = t.iter().cloned().fold(f32::MAX, f32::min);
    let max = t.iter().cloned().fold(f32::MIN, f32::max);
    let span = (max - min).max(1e-9);
    t.map(|v| (v - min) / span)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f32, y: f32, s: f32) -> Vec<P> {
        vec![(x, y), (x + s, y), (x + s, y + s), (x, y + s)]
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn rotation_is_clockwise_on_screen() {
        let p = rotate((1.0, 0.0), 90.0);
        assert!(close(p.0, 0.0) && close(p.1, 1.0)); // nach rechts wird nach unten
    }

    #[test]
    fn rounded_polygon_has_fixed_point_count_and_area() {
        let rect = NRect::new(0.0, 0.0, 4.0, 2.0);
        let sharp = rounded_rect_polygon(rect, 0.0, 6);
        let round = rounded_rect_polygon(rect, 0.5, 6);
        assert_eq!(sharp.len(), 4 * 7);
        assert_eq!(round.len(), sharp.len());
        assert!(close(polygon_area(&sharp), 8.0));
        // Abgerundet fehlt pro Ecke (1 - pi/4) * r^2 (Annäherung durch Segmente leicht darunter).
        let missing = 4.0 * (1.0 - std::f32::consts::FRAC_PI_4) * 0.25;
        let area = polygon_area(&round);
        assert!(area < 8.0 && area > 8.0 - missing - 0.05, "Fläche {area}");
    }

    #[test]
    fn radius_is_limited_to_half_the_short_side() {
        let poly = rounded_rect_polygon(NRect::new(0.0, 0.0, 2.0, 1.0), 99.0, 8);
        // Ergibt eine Kapsel: Breite 2, Höhe 1.
        let min_y = poly.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        let max_y = poly.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        assert!(close(min_y, 0.0) && close(max_y, 1.0));
    }

    #[test]
    fn clipping_two_squares() {
        let subject = square(0.0, 0.0, 2.0);
        let clip = square(1.0, 1.0, 2.0);
        let result = clip_convex(&subject, &clip);
        assert!(close(polygon_area(&result), 1.0));
        // Vollständig enthalten
        let inner = clip_convex(&square(0.5, 0.5, 1.0), &square(0.0, 0.0, 3.0));
        assert!(close(polygon_area(&inner), 1.0));
        // Getrennt
        assert!(clip_convex(&square(0.0, 0.0, 1.0), &square(5.0, 5.0, 1.0)).is_empty());
    }

    #[test]
    fn clipping_with_rotated_quad_and_either_orientation() {
        // Auf der Spitze stehendes Quadrat mit Diagonale 2 (Fläche 2) um den Ursprung.
        let diamond = vec![(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
        let big = square(-5.0, -5.0, 10.0);
        assert!(close(polygon_area(&clip_convex(&big, &diamond)), 2.0));
        let mut reversed = diamond.clone();
        reversed.reverse();
        assert!(close(
            polygon_area(&clip_convex(&big, &reversed)).abs(),
            2.0
        ));
    }

    #[test]
    fn ring_covers_the_difference() {
        let outer = rounded_rect_polygon(NRect::new(0.0, 0.0, 4.0, 4.0), 1.0, 5);
        let inner = rounded_rect_polygon(NRect::new(0.5, 0.5, 3.0, 3.0), 0.5, 5);
        let n = outer.len();
        let tris = ring_triangles(n);
        assert_eq!(tris.len(), 2 * n);
        let all: Vec<P> = outer.iter().chain(inner.iter()).cloned().collect();
        let area: f32 = tris
            .iter()
            .map(|t| {
                polygon_area(&[all[t[0] as usize], all[t[1] as usize], all[t[2] as usize]]).abs()
            })
            .sum();
        let expected = polygon_area(&outer) - polygon_area(&inner);
        assert!((area - expected).abs() < 0.05, "{area} vs {expected}");
    }

    #[test]
    fn gradient_parameters() {
        let h = gradient_corner_params(4.0, 2.0, 0.0);
        assert_eq!(h.map(|v| (v * 100.0).round() / 100.0), [0.0, 1.0, 1.0, 0.0]);
        let v = gradient_corner_params(4.0, 2.0, 90.0);
        assert_eq!(v.map(|x| (x * 100.0).round() / 100.0), [0.0, 0.0, 1.0, 1.0]);
        let d = gradient_corner_params(2.0, 2.0, 45.0);
        assert!(close(d[0], 0.0) && close(d[2], 1.0) && close(d[1], 0.5));
    }
}
