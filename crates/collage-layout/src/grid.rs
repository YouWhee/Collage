//! Gleichmäßiges Raster.

use crate::rect::NRect;

/// Verteilt `n` Zellen als Raster in `rect`.
///
/// Die Zeilenzahl wird so gewählt, dass die Zellen dem Zielverhältnis `target` (Breite / Höhe,
/// meist das mittlere Bildverhältnis) möglichst nahekommen. Die Zellen werden gleichmäßig auf die
/// Zeilen verteilt (z. B. 10 Bilder in 3 Zeilen: 4 + 3 + 3), jede Zeile füllt die volle Breite.
pub fn grid_in_rect(rect: NRect, n: usize, canvas_aspect: f32, target: f32) -> Vec<NRect> {
    if n == 0 {
        return Vec::new();
    }
    let rows = best_row_count(n, rect.physical_aspect(canvas_aspect), target);
    let base = n / rows;
    let extra = n % rows;
    rect.split_rows_equal(rows)
        .into_iter()
        .enumerate()
        .flat_map(|(row, row_rect)| {
            let count = base + usize::from(row < extra);
            row_rect.split_cols_equal(count)
        })
        .collect()
}

/// Anzahl der Zeilen, bei der die Zellen am ehesten das Zielverhältnis haben.
fn best_row_count(n: usize, rect_aspect: f32, target: f32) -> usize {
    let mut best = 1;
    let mut best_cost = f32::MAX;
    for rows in 1..=n {
        // Mittleres Zellverhältnis bei `rows` Zeilen und n/rows Zellen pro Zeile.
        let cell_aspect = rect_aspect * (rows * rows) as f32 / n as f32;
        let cost = (cell_aspect / target).ln().abs();
        if cost < best_cost - 1e-6 {
            best = rows;
            best_cost = cost;
        } else if cell_aspect > target {
            // Das Zellverhältnis wächst mit der Zeilenzahl: ab hier wird es nur noch schlechter.
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_images_on_square_make_two_by_two() {
        let cells = grid_in_rect(NRect::UNIT, 4, 1.0, 1.0);
        assert_eq!(cells.len(), 4);
        assert!(cells
            .iter()
            .all(|c| (c.w - 0.5).abs() < 1e-5 && (c.h - 0.5).abs() < 1e-5));
    }

    #[test]
    fn two_images_on_landscape_go_side_by_side() {
        let cells = grid_in_rect(NRect::UNIT, 2, 1.5, 1.0);
        assert!((cells[0].w - 0.5).abs() < 1e-5 && (cells[0].h - 1.0).abs() < 1e-5);
    }

    #[test]
    fn rows_are_balanced() {
        // 10 Bilder: Zeilen mit 4, 3, 3 Zellen.
        let cells = grid_in_rect(NRect::UNIT, 10, 1.0, 1.0);
        assert_eq!(cells.len(), 10);
        let in_first_row = cells.iter().filter(|c| c.y < 1e-6).count();
        assert!((3..=4).contains(&in_first_row));
    }

    #[test]
    fn zero_and_one() {
        assert!(grid_in_rect(NRect::UNIT, 0, 1.0, 1.0).is_empty());
        let one = grid_in_rect(NRect::UNIT, 1, 1.0, 1.0);
        assert_eq!(one, vec![NRect::UNIT]);
    }
}
