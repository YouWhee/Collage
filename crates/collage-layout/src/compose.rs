//! Komponierte Layouts mit festen Mustern. In der Regel ist Zelle 0 das "große" Bild.

use crate::grid::grid_in_rect;
use crate::kind::STRIP;
use crate::rect::NRect;

/// Verteilt `total` Stück gleichmäßig auf `parts` Gruppen (die ersten Gruppen bekommen den Rest).
fn distribute(total: usize, parts: usize) -> Vec<usize> {
    let base = total / parts;
    let extra = total % parts;
    (0..parts).map(|i| base + usize::from(i < extra)).collect()
}

/// Großes Bild links, die übrigen als Raster rechts (ab 3 Bildern).
pub fn hero_left(n: usize, canvas: f32, target: f32) -> Vec<NRect> {
    // Das große Bild darf auch auf Hochformaten nicht zu schmal werden.
    let share = hero_share(n).max(0.4 / canvas).min(0.75);
    let mut cells = vec![NRect::new(0.0, 0.0, share, 1.0)];
    let rest = NRect::new(share, 0.0, 1.0 - share, 1.0);
    cells.extend(grid_in_rect(rest, n - 1, canvas, target));
    cells
}

/// Großes Bild oben, die übrigen als Raster darunter (ab 3 Bildern).
pub fn hero_top(n: usize, canvas: f32, target: f32) -> Vec<NRect> {
    // Das große Bild darf auch auf Breitformaten nicht zu flach werden.
    let share = hero_share(n).max(canvas / 4.0).min(0.75);
    let mut cells = vec![NRect::new(0.0, 0.0, 1.0, share)];
    let rest = NRect::new(0.0, share, 1.0, 1.0 - share);
    cells.extend(grid_in_rect(rest, n - 1, canvas, target));
    cells
}

/// Anteil des großen Bildes; bei vielen Bildern schrumpft er, damit der Rest nicht winzig wird.
fn hero_share(n: usize) -> f32 {
    (0.62 - n.saturating_sub(3) as f32 * 0.01).max(0.34)
}

/// Großes Bild und darunter ein Filmstreifen aus allen übrigen.
pub fn filmstrip_bottom(n: usize) -> Vec<NRect> {
    let mut cells = vec![NRect::new(0.0, 0.0, 1.0, 1.0 - STRIP)];
    cells.extend(NRect::new(0.0, 1.0 - STRIP, 1.0, STRIP).split_cols_equal(n - 1));
    cells
}

/// Großes Bild und rechts daneben ein senkrechter Filmstreifen.
pub fn filmstrip_right(n: usize) -> Vec<NRect> {
    let mut cells = vec![NRect::new(0.0, 0.0, 1.0 - STRIP, 1.0)];
    cells.extend(NRect::new(1.0 - STRIP, 0.0, STRIP, 1.0).split_rows_equal(n - 1));
    cells
}

/// Zentrales Bild mit einem Kranz aus den übrigen Bildern (im Uhrzeigersinn ab oben links).
pub fn hero_center(n: usize) -> Vec<NRect> {
    const BAND_H: f32 = 0.25;
    const BAND_W: f32 = 0.2;
    // Ober- und Unterkante laufen über die volle Breite und bekommen deshalb mehr Bilder als die Seiten.
    let ring = n - 1;
    let side = ((ring as f32 * 0.2).round() as usize).max(1);
    let top = (ring - 2 * side).div_ceil(2);
    let bottom = ring - 2 * side - top;
    let counts = [top, side, bottom, side]; // oben, rechts, unten, links

    let mut cells = vec![NRect::new(
        BAND_W,
        BAND_H,
        1.0 - 2.0 * BAND_W,
        1.0 - 2.0 * BAND_H,
    )];
    cells.extend(NRect::new(0.0, 0.0, 1.0, BAND_H).split_cols_equal(counts[0]));
    cells.extend(
        NRect::new(1.0 - BAND_W, BAND_H, BAND_W, 1.0 - 2.0 * BAND_H).split_rows_equal(counts[1]),
    );
    let mut bottom = NRect::new(0.0, 1.0 - BAND_H, 1.0, BAND_H).split_cols_equal(counts[2]);
    bottom.reverse();
    cells.extend(bottom);
    let mut left = NRect::new(0.0, BAND_H, BAND_W, 1.0 - 2.0 * BAND_H).split_rows_equal(counts[3]);
    left.reverse();
    cells.extend(left);
    cells
}

/// Anteil, den jede Spiralfläche von der Restfläche bekommt.
const SPIRAL_SHARE: f32 = 0.4;
/// Größte Bildanzahl, für die die Spirale angeboten wird.
pub const SPIRAL_MAX: usize = 8;

/// Spirale: Die Flächen werden abwechselnd links, oben, rechts und unten abgeschnitten.
/// Jede Fläche nimmt einen festen Anteil der verbleibenden Restfläche (erstes Bild am größten).
/// Ein fester Anteil hält die Zellen auch bei mehreren Bildern gut proportioniert; dafür
/// schrumpfen die letzten Flächen, weshalb die Variante nur bis [`SPIRAL_MAX`] Bilder angeboten wird.
pub fn spiral(n: usize) -> Vec<NRect> {
    let mut current = NRect::UNIT;
    let mut cells = Vec::with_capacity(n);
    for k in 0..n {
        if k + 1 == n {
            cells.push(current);
            break;
        }
        let share = SPIRAL_SHARE;
        let cell;
        match k % 4 {
            0 => {
                cell = NRect::new(current.x, current.y, current.w * share, current.h);
                current = NRect::new(cell.right(), current.y, current.w - cell.w, current.h);
            }
            1 => {
                cell = NRect::new(current.x, current.y, current.w, current.h * share);
                current = NRect::new(current.x, cell.bottom(), current.w, current.h - cell.h);
            }
            2 => {
                let w = current.w * share;
                cell = NRect::new(current.right() - w, current.y, w, current.h);
                current = NRect::new(current.x, current.y, current.w - w, current.h);
            }
            _ => {
                let h = current.h * share;
                cell = NRect::new(current.x, current.bottom() - h, current.w, h);
                current = NRect::new(current.x, current.y, current.w, current.h - h);
            }
        }
        cells.push(cell);
    }
    cells
}

/// Ein großes, zwei mittlere und der Rest als Raster unten (ab 4 Bildern).
pub fn big_medium_small(n: usize, canvas: f32, target: f32) -> Vec<NRect> {
    const TOP_H: f32 = 0.58;
    const HERO_W: f32 = 0.6;
    let mut cells = vec![NRect::new(0.0, 0.0, HERO_W, TOP_H)];
    cells.extend(NRect::new(HERO_W, 0.0, 1.0 - HERO_W, TOP_H).split_rows_equal(2));
    let bottom = NRect::new(0.0, TOP_H, 1.0, 1.0 - TOP_H);
    cells.extend(grid_in_rect(bottom, n - 3, canvas, target));
    cells
}

/// Vier ungleich große Felder; das erste enthält genau ein Bild, die übrigen teilen sich den Rest.
pub fn quadrants(n: usize, canvas: f32, target: f32) -> Vec<NRect> {
    const CUT_X: f32 = 0.58;
    const CUT_Y: f32 = 0.55;
    let fields = [
        NRect::new(0.0, 0.0, CUT_X, CUT_Y),
        NRect::new(CUT_X, 0.0, 1.0 - CUT_X, CUT_Y),
        NRect::new(0.0, CUT_Y, CUT_X, 1.0 - CUT_Y),
        NRect::new(CUT_X, CUT_Y, 1.0 - CUT_X, 1.0 - CUT_Y),
    ];
    let mut counts = vec![1];
    counts.extend(distribute(n - 1, 3));
    fields
        .iter()
        .zip(counts)
        .flat_map(|(&field, count)| grid_in_rect(field, count, canvas, target))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distribute_gives_rest_to_first_parts() {
        assert_eq!(distribute(10, 4), vec![3, 3, 2, 2]);
        assert_eq!(distribute(4, 4), vec![1, 1, 1, 1]);
    }

    #[test]
    fn hero_center_has_exact_count() {
        for n in 7..=25 {
            assert_eq!(hero_center(n).len(), n);
        }
    }

    #[test]
    fn spiral_first_cell_is_largest() {
        for n in 3..=12 {
            let cells = spiral(n);
            assert_eq!(cells.len(), n);
            let first = cells[0].area();
            assert!(cells.iter().skip(1).all(|c| c.area() <= first + 1e-5));
        }
    }

    #[test]
    fn quadrants_first_field_holds_one_image() {
        let cells = quadrants(9, 1.5, 1.0);
        assert_eq!(cells.len(), 9);
        assert!((cells[0].w - 0.58).abs() < 1e-5);
    }
}
