//! Kleiner Software-Rasterizer mit Kantenglättung: füllt Polygone (Even-Odd) in einen RGBA-Puffer,
//! zeichnet Bitmaps mit bilinearer Abtastung und weiche Schatten (Box-Blur-Maske).
//!
//! Dieses Modul benötigt nur die Standardbibliothek. Koordinaten sind Pixel (Pixelmitte bei +0.5).

pub type P = (f32, f32);

/// Vertikale Teilzeilen pro Pixelzeile für die Kantenglättung.
const SUBSAMPLES: usize = 4;

/// RGBA-Puffer (nicht vormultipliziert, 8 Bit je Kanal).
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, fill: [u8; 4]) -> Self {
        let count = width as usize * height as usize;
        let mut data = Vec::with_capacity(count * 4);
        for _ in 0..count {
            data.extend_from_slice(&fill);
        }
        Self {
            width,
            height,
            data,
        }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ]
    }

    /// Legt `rgb` mit der Deckkraft `alpha` (0..=1) über den vorhandenen Pixel.
    pub fn blend(&mut self, x: u32, y: u32, rgb: [u8; 3], alpha: f32) {
        if alpha <= 0.0 || x >= self.width || y >= self.height {
            return;
        }
        let sa = alpha.min(1.0);
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let da = self.data[i + 3] as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        if oa <= 0.0 {
            return;
        }
        for (k, src) in rgb.iter().enumerate() {
            let dst = self.data[i + k] as f32;
            let out = (*src as f32 * sa + dst * da * (1.0 - sa)) / oa;
            self.data[i + k] = out.round().clamp(0.0, 255.0) as u8;
        }
        self.data[i + 3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    /// Setzt alle Pixel mit Deckkraft unter 255 auf `color` auf (Transparenz einebnen).
    pub fn flatten_on(&mut self, color: [u8; 3]) {
        for px in self.data.chunks_exact_mut(4) {
            let a = px[3] as f32 / 255.0;
            for (k, c) in color.iter().enumerate() {
                let v = px[k] as f32 * a + *c as f32 * (1.0 - a);
                px[k] = v.round().clamp(0.0, 255.0) as u8;
            }
            px[3] = 255;
        }
    }
}

/// Bild als RGBA8 (nicht vormultipliziert), zum Abtasten.
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    /// Bilineare Abtastung bei `(u, v)` in 0..=1 (außerhalb wird begrenzt). Gibt RGBA zurück.
    pub fn sample(&self, u: f32, v: f32) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [0; 4];
        }
        let fx = (u * self.width as f32 - 0.5).clamp(0.0, (self.width - 1) as f32);
        let fy = (v * self.height as f32 - 0.5).clamp(0.0, (self.height - 1) as f32);
        let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let texel = |x: u32, y: u32| {
            let i = (y as usize * self.width as usize + x as usize) * 4;
            let a = self.rgba[i + 3] as f32;
            // Vormultipliziert mischen, damit transparente Ränder keine Farbsäume erzeugen.
            [
                self.rgba[i] as f32 * a,
                self.rgba[i + 1] as f32 * a,
                self.rgba[i + 2] as f32 * a,
                a,
            ]
        };
        let (a, b, c, d) = (texel(x0, y0), texel(x1, y0), texel(x0, y1), texel(x1, y1));
        let mut mixed = [0.0_f32; 4];
        for k in 0..4 {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bottom = c[k] + (d[k] - c[k]) * tx;
            mixed[k] = top + (bottom - top) * ty;
        }
        let alpha = mixed[3];
        if alpha <= 0.0 {
            return [0; 4];
        }
        [
            (mixed[0] / alpha).round().clamp(0.0, 255.0) as u8,
            (mixed[1] / alpha).round().clamp(0.0, 255.0) as u8,
            (mixed[2] / alpha).round().clamp(0.0, 255.0) as u8,
            alpha.round().clamp(0.0, 255.0) as u8,
        ]
    }
}

/// Berechnet die Abdeckung (0..=1) der Pfade pro Pixel nach der Even-Odd-Regel.
///
/// `emit(y, x0, coverage)` wird für jede Pixelzeile mit Abdeckung aufgerufen; `coverage[i]` gehört
/// zum Pixel `x0 + i`. Alles außerhalb von `width` x `height` wird abgeschnitten.
pub fn coverage_rows(
    paths: &[&[P]],
    width: u32,
    height: u32,
    mut emit: impl FnMut(u32, u32, &[f32]),
) {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in paths.iter().flat_map(|path| path.iter()) {
        if !p.0.is_finite() || !p.1.is_finite() {
            return;
        }
        min_x = min_x.min(p.0);
        max_x = max_x.max(p.0);
        min_y = min_y.min(p.1);
        max_y = max_y.max(p.1);
    }
    if min_x > max_x {
        return;
    }
    let x0 = min_x.floor().max(0.0) as i64;
    let x1 = (max_x.ceil() as i64).min(width as i64);
    let y0 = min_y.floor().max(0.0) as i64;
    let y1 = (max_y.ceil() as i64).min(height as i64);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let span = (x1 - x0) as usize;
    let (fx0, fx1) = (x0 as f32, x1 as f32);
    let weight = 1.0 / SUBSAMPLES as f32;
    let mut acc = vec![0.0_f32; span];
    let mut crossings: Vec<f32> = Vec::new();

    for y in y0..y1 {
        acc.iter_mut().for_each(|v| *v = 0.0);
        let mut touched = false;
        for s in 0..SUBSAMPLES {
            let sy = y as f32 + (s as f32 + 0.5) / SUBSAMPLES as f32;
            crossings.clear();
            for path in paths {
                let n = path.len();
                for i in 0..n {
                    let (a, b) = (path[i], path[(i + 1) % n]);
                    if (a.1 <= sy && b.1 > sy) || (b.1 <= sy && a.1 > sy) {
                        crossings.push(a.0 + (sy - a.1) * (b.0 - a.0) / (b.1 - a.1));
                    }
                }
            }
            crossings.sort_by(|a, b| a.total_cmp(b));
            for pair in crossings.chunks_exact(2) {
                let xa = pair[0].clamp(fx0, fx1);
                let xb = pair[1].clamp(fx0, fx1);
                if xb <= xa {
                    continue;
                }
                touched = true;
                let ia = (xa.floor() as i64 - x0) as usize;
                let ib = (((xb.ceil() as i64) - x0) as usize).min(span);
                for (i, cell) in acc.iter_mut().enumerate().take(ib).skip(ia) {
                    let left = (x0 as f32 + i as f32).max(xa);
                    let right = (x0 as f32 + i as f32 + 1.0).min(xb);
                    if right > left {
                        *cell += (right - left) * weight;
                    }
                }
            }
        }
        if touched {
            emit(y as u32, x0 as u32, &acc);
        }
    }
}

/// Füllt die Pfade mit einer Farbe (RGBA, Deckkraft im vierten Wert).
pub fn fill_solid(canvas: &mut Canvas, paths: &[&[P]], color: [u8; 4]) {
    if color[3] == 0 {
        return;
    }
    let rgb = [color[0], color[1], color[2]];
    let alpha = color[3] as f32 / 255.0;
    let (w, h) = (canvas.width, canvas.height);
    coverage_rows(paths, w, h, |y, x0, cov| {
        for (i, c) in cov.iter().enumerate() {
            if *c > 0.0 {
                canvas.blend(x0 + i as u32, y, rgb, alpha * c.min(1.0));
            }
        }
    });
}

/// Füllt die Pfade mit einem Muster: `paint(x, y)` liefert die Quellfarbe (RGBA) für ein Pixel.
pub fn fill_with(canvas: &mut Canvas, paths: &[&[P]], mut paint: impl FnMut(u32, u32) -> [u8; 4]) {
    let (w, h) = (canvas.width, canvas.height);
    coverage_rows(paths, w, h, |y, x0, cov| {
        for (i, c) in cov.iter().enumerate() {
            if *c <= 0.0 {
                continue;
            }
            let x = x0 + i as u32;
            let src = paint(x, y);
            if src[3] > 0 {
                canvas.blend(
                    x,
                    y,
                    [src[0], src[1], src[2]],
                    c.min(1.0) * src[3] as f32 / 255.0,
                );
            }
        }
    });
}

/// Abdeckungsmaske für Schatten: Rechteck `width` x `height` ab `(origin_x, origin_y)`.
pub struct Mask {
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
}

impl Mask {
    pub fn from_paths(
        paths: &[&[P]],
        origin_x: i32,
        origin_y: i32,
        width: u32,
        height: u32,
    ) -> Self {
        let shifted: Vec<Vec<P>> = paths
            .iter()
            .map(|path| {
                path.iter()
                    .map(|p| (p.0 - origin_x as f32, p.1 - origin_y as f32))
                    .collect()
            })
            .collect();
        let refs: Vec<&[P]> = shifted.iter().map(|v| v.as_slice()).collect();
        let mut data = vec![0.0_f32; width as usize * height as usize];
        coverage_rows(&refs, width, height, |y, x0, cov| {
            let row = y as usize * width as usize + x0 as usize;
            for (i, c) in cov.iter().enumerate() {
                data[row + i] = c.min(1.0);
            }
        });
        Self {
            origin_x,
            origin_y,
            width,
            height,
            data,
        }
    }

    /// Weichzeichnen mit drei Box-Filtern (nähert einen Gauß-Filter an).
    pub fn blur(&mut self, radius: u32) {
        if radius == 0 {
            return;
        }
        for _ in 0..3 {
            blur_axis(
                &mut self.data,
                self.width as usize,
                self.height as usize,
                radius as usize,
                true,
            );
            blur_axis(
                &mut self.data,
                self.width as usize,
                self.height as usize,
                radius as usize,
                false,
            );
        }
    }

    /// Legt die Maske in `color` (Deckkraft im vierten Wert) auf die Zeichenfläche.
    pub fn composite(&self, canvas: &mut Canvas, color: [u8; 4]) {
        let rgb = [color[0], color[1], color[2]];
        let alpha = color[3] as f32 / 255.0;
        for my in 0..self.height as i32 {
            let y = my + self.origin_y;
            if y < 0 || y >= canvas.height as i32 {
                continue;
            }
            for mx in 0..self.width as i32 {
                let x = mx + self.origin_x;
                if x < 0 || x >= canvas.width as i32 {
                    continue;
                }
                let c = self.data[my as usize * self.width as usize + mx as usize];
                if c > 0.0 {
                    canvas.blend(x as u32, y as u32, rgb, alpha * c.min(1.0));
                }
            }
        }
    }
}

/// Ein Box-Filter mit Radius `r` entlang einer Achse (Ränder zählen als 0).
fn blur_axis(data: &mut [f32], w: usize, h: usize, r: usize, horizontal: bool) {
    let (lines, len) = if horizontal { (h, w) } else { (w, h) };
    let norm = 1.0 / (2 * r + 1) as f64;
    let mut prefix = vec![0.0_f64; len + 1];
    let mut out = vec![0.0_f32; len];
    for line in 0..lines {
        let index = |i: usize| {
            if horizontal {
                line * w + i
            } else {
                i * w + line
            }
        };
        for i in 0..len {
            prefix[i + 1] = prefix[i] + data[index(i)] as f64;
        }
        for (i, o) in out.iter_mut().enumerate() {
            let lo = i.saturating_sub(r);
            let hi = (i + r + 1).min(len);
            *o = ((prefix[hi] - prefix[lo]) * norm) as f32;
        }
        for (i, o) in out.iter().enumerate() {
            data[index(i)] = *o;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f32, y: f32, s: f32) -> Vec<P> {
        vec![(x, y), (x + s, y), (x + s, y + s), (x, y + s)]
    }

    #[test]
    fn blend_over_transparent_and_opaque() {
        let mut c = Canvas::new(2, 1, [0, 0, 0, 0]);
        c.blend(0, 0, [255, 0, 0], 0.5);
        assert_eq!(c.pixel(0, 0), [255, 0, 0, 128]);
        let mut c = Canvas::new(1, 1, [0, 0, 255, 255]);
        c.blend(0, 0, [255, 0, 0], 0.5);
        assert_eq!(c.pixel(0, 0), [128, 0, 128, 255]);
        // Außerhalb passiert nichts.
        c.blend(5, 5, [1, 2, 3], 1.0);
    }

    #[test]
    fn aligned_square_has_exact_coverage() {
        let mut c = Canvas::new(8, 8, [0, 0, 0, 255]);
        fill_solid(&mut c, &[&square(2.0, 2.0, 4.0)], [255, 255, 255, 255]);
        assert_eq!(c.pixel(2, 2), [255, 255, 255, 255]);
        assert_eq!(c.pixel(5, 5), [255, 255, 255, 255]);
        assert_eq!(c.pixel(1, 2), [0, 0, 0, 255]);
        assert_eq!(c.pixel(6, 5), [0, 0, 0, 255]);
    }

    #[test]
    fn fractional_edges_are_antialiased() {
        let mut c = Canvas::new(6, 4, [0, 0, 0, 255]);
        fill_solid(&mut c, &[&square(1.5, 0.0, 3.0)], [255, 255, 255, 255]);
        // Halbe Abdeckung an den senkrechten Kanten.
        let left = c.pixel(1, 1)[0] as i32;
        let right = c.pixel(4, 1)[0] as i32;
        assert!((left - 128).abs() <= 2, "{left}");
        assert!((right - 128).abs() <= 2, "{right}");
        assert_eq!(c.pixel(2, 1)[0], 255);
    }

    #[test]
    fn total_coverage_equals_polygon_area() {
        // Dreieck mit bekannter Fläche 0.5 * 20 * 10 = 100.
        let tri = vec![(3.3, 2.2), (23.3, 2.2), (13.3, 12.2)];
        let mut sum = 0.0_f64;
        coverage_rows(&[&tri], 40, 20, |_, _, cov| {
            sum += cov.iter().map(|c| *c as f64).sum::<f64>();
        });
        assert!((sum - 100.0).abs() < 2.0, "{sum}");
    }

    #[test]
    fn even_odd_makes_a_hole() {
        let outer = square(0.0, 0.0, 10.0);
        let inner = square(3.0, 3.0, 4.0);
        let mut c = Canvas::new(10, 10, [0, 0, 0, 255]);
        fill_solid(&mut c, &[&outer, &inner], [255, 255, 255, 255]);
        assert_eq!(c.pixel(1, 1)[0], 255);
        assert_eq!(c.pixel(5, 5)[0], 0);
    }

    #[test]
    fn clipping_to_the_canvas_and_garbage_input() {
        let mut c = Canvas::new(4, 4, [0, 0, 0, 255]);
        fill_solid(&mut c, &[&square(-10.0, -10.0, 100.0)], [9, 9, 9, 255]);
        assert_eq!(c.pixel(3, 3)[0], 9);
        let bad = vec![(f32::NAN, 0.0), (1.0, 1.0), (0.0, 1.0)];
        fill_solid(&mut c, &[&bad], [200, 0, 0, 255]);
        assert_eq!(c.pixel(0, 0)[0], 9);
        fill_solid(&mut c, &[&[]], [200, 0, 0, 255]);
    }

    #[test]
    fn bilinear_sampling() {
        let bmp = Bitmap {
            width: 2,
            height: 1,
            rgba: vec![0, 0, 0, 255, 200, 100, 50, 255],
        };
        assert_eq!(bmp.sample(0.0, 0.5), [0, 0, 0, 255]);
        assert_eq!(bmp.sample(1.0, 0.5), [200, 100, 50, 255]);
        assert_eq!(bmp.sample(0.5, 0.5), [100, 50, 25, 255]);
        // Transparente Pixel liefern keine Farbsäume.
        let ghost = Bitmap {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 0, 0, 0, 255, 255],
        };
        assert_eq!(ghost.sample(0.5, 0.5), [0, 0, 255, 128]);
    }

    #[test]
    fn pattern_fill_uses_coverage() {
        let mut c = Canvas::new(4, 4, [0, 0, 0, 0]);
        fill_with(&mut c, &[&square(0.0, 0.0, 4.0)], |x, _| {
            [x as u8 * 10, 0, 0, 255]
        });
        assert_eq!(c.pixel(3, 0), [30, 0, 0, 255]);
    }

    #[test]
    fn blur_keeps_the_total_and_spreads() {
        let mut mask = Mask::from_paths(&[&square(10.0, 10.0, 4.0)], 0, 0, 24, 24);
        let before: f32 = mask.data.iter().sum();
        mask.blur(2);
        let after: f32 = mask.data.iter().sum();
        assert!((before - after).abs() < 0.01 * before, "{before} {after}");
        // Außerhalb des Quadrats ist nun etwas Schatten, in der Mitte weniger als 1.
        assert!(mask.data[12 * 24 + 7] > 0.0);
        assert!(mask.data[12 * 24 + 12] < 1.0);
    }

    #[test]
    fn mask_composite_respects_origin_and_bounds() {
        let mask = Mask::from_paths(&[&square(0.0, 0.0, 4.0)], -2, -2, 4, 4);
        let mut c = Canvas::new(3, 3, [255, 255, 255, 255]);
        mask.composite(&mut c, [0, 0, 0, 255]);
        // Maske deckt (-2..2) ab: Pixel (0,0) und (1,1) liegen darin.
        assert_eq!(c.pixel(0, 0)[0], 0);
        assert_eq!(c.pixel(1, 1)[0], 0);
        assert_eq!(c.pixel(2, 2)[0], 255);
    }

    #[test]
    fn flatten_on_white() {
        let mut c = Canvas::new(1, 1, [0, 0, 0, 0]);
        c.flatten_on([255, 255, 255]);
        assert_eq!(c.pixel(0, 0), [255, 255, 255, 255]);
    }
}
