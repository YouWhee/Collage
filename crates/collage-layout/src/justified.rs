//! Bündige Zeilen und Spalten: Die Bilder bestimmen die Zellformen.

use crate::rect::NRect;

/// Bündige Zeilen: Jede Zeile füllt die volle Breite, die Zellbreiten folgen den Bildverhältnissen
/// (Breite / Höhe). Die Zeilenhöhen werden so skaliert, dass alle Zeilen zusammen die ganze Höhe füllen.
pub fn justified_rows(aspects: &[f32], canvas_aspect: f32) -> Vec<NRect> {
    let n = aspects.len();
    if n == 0 {
        return Vec::new();
    }
    let a: Vec<f32> = aspects.iter().map(|v| v.clamp(0.25, 4.0)).collect();
    let total: f32 = a.iter().sum();

    // Zeilenzahl, bei der gleich breite Zeilen ungefähr die Collagenhöhe ergeben.
    let rows_wanted = ((total / canvas_aspect).sqrt().round() as usize).clamp(1, n);

    // Jedes Bild kommt anhand seiner Mittelposition in die passende Zeile (zusammenhängend und ausgewogen).
    let mut row_of = Vec::with_capacity(n);
    let mut before = 0.0;
    for &v in &a {
        let middle = before + v / 2.0;
        let row = ((middle / total) * rows_wanted as f32).floor() as usize;
        row_of.push(row.min(rows_wanted - 1));
        before += v;
    }

    // Zusammenhängende Gruppen (leere Zeilen entfallen).
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    for i in 1..=n {
        if i == n || row_of[i] != row_of[i - 1] {
            groups.push((start, i));
            start = i;
        }
    }

    // Zeilenhöhe ist umgekehrt proportional zur Summe der Verhältnisse der Zeile.
    let inverse_sums: Vec<f32> = groups
        .iter()
        .map(|&(s, e)| 1.0 / a[s..e].iter().sum::<f32>())
        .collect();
    let row_rects = NRect::UNIT.split_rows(&inverse_sums);

    groups
        .iter()
        .zip(row_rects)
        .flat_map(|(&(s, e), row_rect)| row_rect.split_cols(&a[s..e]))
        .collect()
}

/// Bündige Spalten: wie [`justified_rows`], aber um 90° gedreht.
pub fn justified_columns(aspects: &[f32], canvas_aspect: f32) -> Vec<NRect> {
    let inverted: Vec<f32> = aspects.iter().map(|v| 1.0 / v.max(0.01)).collect();
    justified_rows(&inverted, 1.0 / canvas_aspect)
        .into_iter()
        .map(NRect::transposed)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_row_for_two_landscapes() {
        let cells = justified_rows(&[1.5, 1.5], 1.5);
        assert_eq!(cells.len(), 2);
        assert!(cells.iter().all(|c| (c.h - 1.0).abs() < 1e-5));
        assert!((cells[0].w - 0.5).abs() < 1e-5);
    }

    #[test]
    fn widths_follow_aspects_inside_a_row() {
        let cells = justified_rows(&[2.0, 1.0], 3.0);
        // Eine Zeile: Breiten 2/3 und 1/3.
        assert!((cells[0].w - 2.0 / 3.0).abs() < 1e-5);
        assert!((cells[1].w - 1.0 / 3.0).abs() < 1e-5);
    }

    #[test]
    fn columns_are_transposed_rows() {
        let cells = justified_columns(&[0.5, 0.5], 0.5);
        assert_eq!(cells.len(), 2);
        assert!(cells.iter().all(|c| (c.w - 1.0).abs() < 1e-5 || c.h > 0.9));
    }
}
