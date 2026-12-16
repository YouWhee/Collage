//! Normierte Rechtecke: Koordinaten und Größen als Anteil der Collagenfläche (0.0 bis 1.0).

/// Rechteck in normierten Koordinaten. `x`/`w` beziehen sich auf die Breite,
/// `y`/`h` auf die Höhe der Collage. Der Ursprung liegt links oben.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Untergrenze für Gewichte, damit nie durch 0 geteilt wird.
const MIN_WEIGHT: f32 = 1e-3;

impl NRect {
    /// Die gesamte Collagenfläche.
    pub const UNIT: NRect = NRect::new(0.0, 0.0, 1.0, 1.0);

    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn area(self) -> f32 {
        self.w * self.h
    }

    /// Seitenverhältnis (Breite / Höhe) der Fläche, wenn die Collage das Verhältnis `canvas_aspect` hat.
    pub fn physical_aspect(self, canvas_aspect: f32) -> f32 {
        self.w * canvas_aspect / self.h
    }

    pub fn mirrored_x(self) -> Self {
        Self {
            x: 1.0 - self.x - self.w,
            ..self
        }
    }

    pub fn mirrored_y(self) -> Self {
        Self {
            y: 1.0 - self.y - self.h,
            ..self
        }
    }

    /// Vertauscht die Achsen (Spiegelung an der Diagonalen).
    pub fn transposed(self) -> Self {
        Self {
            x: self.y,
            y: self.x,
            w: self.h,
            h: self.w,
        }
    }

    /// Teilt die Fläche nebeneinander (Spalten) im Verhältnis der Gewichte.
    pub fn split_cols(self, weights: &[f32]) -> Vec<NRect> {
        let edges = edges(self.x, self.w, weights);
        (0..weights.len())
            .map(|i| NRect::new(edges[i], self.y, edges[i + 1] - edges[i], self.h))
            .collect()
    }

    /// Teilt die Fläche übereinander (Zeilen) im Verhältnis der Gewichte.
    pub fn split_rows(self, weights: &[f32]) -> Vec<NRect> {
        let edges = edges(self.y, self.h, weights);
        (0..weights.len())
            .map(|i| NRect::new(self.x, edges[i], self.w, edges[i + 1] - edges[i]))
            .collect()
    }

    pub fn split_cols_equal(self, count: usize) -> Vec<NRect> {
        self.split_cols(&vec![1.0; count])
    }

    pub fn split_rows_equal(self, count: usize) -> Vec<NRect> {
        self.split_rows(&vec![1.0; count])
    }
}

/// Grenzen der Teilstücke. Die letzte Grenze ist exakt das Ende der Strecke,
/// damit durch Rundung keine Lücken entstehen.
fn edges(start: f32, length: f32, weights: &[f32]) -> Vec<f32> {
    let total: f32 = weights.iter().map(|w| w.max(MIN_WEIGHT)).sum();
    let mut out = Vec::with_capacity(weights.len() + 1);
    out.push(start);
    let mut cumulative = 0.0;
    for (i, weight) in weights.iter().enumerate() {
        cumulative += weight.max(MIN_WEIGHT);
        out.push(if i + 1 == weights.len() {
            start + length
        } else {
            start + length * cumulative / total
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_cover_the_rect() {
        let rect = NRect::new(0.1, 0.2, 0.6, 0.5);
        let cols = rect.split_cols(&[1.0, 2.0, 1.0]);
        assert_eq!(cols.len(), 3);
        assert!((cols[0].w - 0.15).abs() < 1e-6);
        assert!((cols[1].w - 0.3).abs() < 1e-6);
        assert!((cols[2].right() - rect.right()).abs() < 1e-6);
        let rows = rect.split_rows_equal(4);
        assert!((rows[3].bottom() - rect.bottom()).abs() < 1e-6);
        assert!(rows.iter().all(|r| (r.h - 0.125).abs() < 1e-6));
    }

    #[test]
    fn mirror_and_transpose() {
        let r = NRect::new(0.1, 0.2, 0.3, 0.4);
        let m = r.mirrored_x();
        assert!((m.x - 0.6).abs() < 1e-6 && (m.w - 0.3).abs() < 1e-6);
        let m = r.mirrored_y();
        assert!((m.y - 0.4).abs() < 1e-6 && (m.h - 0.4).abs() < 1e-6);
        let t = r.transposed();
        assert_eq!((t.x, t.y, t.w, t.h), (0.2, 0.1, 0.4, 0.3));
    }

    #[test]
    fn empty_split_is_empty() {
        assert!(NRect::UNIT.split_cols(&[]).is_empty());
    }
}
