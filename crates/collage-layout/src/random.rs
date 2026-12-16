//! Seedabhängige Zufallslayouts. Gleicher Seed ergibt dasselbe Layout.
//!
//! Reiner Zufall erzeugt gelegentlich sehr langgestreckte Zellen. Deshalb wird pro Seed
//! eine feste Anzahl Versuche gemacht und der ausgewogenste genommen (weiterhin deterministisch).

use crate::rect::NRect;
use crate::rng::Rng;

/// Anzahl der Versuche pro Seed.
const ATTEMPTS: u64 = 24;
/// Bis zu diesem Streckungsfaktor (längste Seite / kürzeste Seite einer Zelle) gilt ein Ergebnis als gut genug.
const ACCEPTABLE_STRETCH: f32 = 2.6;

/// Zufällige Teilung: Die Fläche wird rekursiv geteilt, die Bilder haben unterschiedliche Gewichte
/// und damit unterschiedliche Flächengrößen. Meist wird entlang der längeren Seite geteilt.
pub fn random_guillotine(n: usize, canvas_aspect: f32, seed: u64) -> Vec<NRect> {
    best_of(canvas_aspect, seed, |attempt_seed| {
        let mut rng = Rng::new(attempt_seed ^ 0x5151_5151);
        let weights: Vec<f32> = (0..n)
            .map(|_| {
                if rng.chance(0.2) {
                    rng.range_f32(2.2, 3.2)
                } else {
                    rng.range_f32(1.0, 2.0)
                }
            })
            .collect();
        let mut cells = Vec::with_capacity(n);
        split(NRect::UNIT, &weights, canvas_aspect, &mut rng, &mut cells);
        cells
    })
}

fn split(rect: NRect, weights: &[f32], canvas_aspect: f32, rng: &mut Rng, out: &mut Vec<NRect>) {
    let n = weights.len();
    if n == 1 {
        out.push(rect);
        return;
    }
    // Teilpunkt nahe der Mitte, damit der Baum flach bleibt (auch bei sehr vielen Bildern).
    let lo = (n / 3).max(1);
    let hi = (2 * n).div_ceil(3).min(n - 1);
    let k = rng.range_usize(lo, hi);

    let left: f32 = weights[..k].iter().sum();
    let right: f32 = weights[k..].iter().sum();

    // Geteilt wird längs der längeren Seite. Nur bei annähernd quadratischen Flächen
    // darf der Zufall die Richtung umkehren, sonst entstehen schmale Streifen.
    let shape = rect.physical_aspect(canvas_aspect);
    let flip = (0.75..=1.35).contains(&shape) && rng.chance(0.4);
    let split_columns = (shape >= 1.0) != flip;
    let parts = if split_columns {
        rect.split_cols(&[left, right])
    } else {
        rect.split_rows(&[left, right])
    };
    split(parts[0], &weights[..k], canvas_aspect, rng, out);
    split(parts[1], &weights[k..], canvas_aspect, rng, out);
}

/// Asymmetrisches Mosaik: Zeilen mit unterschiedlicher Höhe, unterschiedlich vielen Bildern
/// und unterschiedlich breiten Zellen.
pub fn asymmetric_mosaic(n: usize, canvas_aspect: f32, seed: u64) -> Vec<NRect> {
    best_of(canvas_aspect, seed, |attempt_seed| {
        let mut rng = Rng::new(attempt_seed ^ 0xA5A5_A5A5);
        let rows = ((n as f32 / canvas_aspect).sqrt().round() as usize).clamp(1, n);
        let base = n / rows;
        let mut counts: Vec<usize> = (0..rows)
            .map(|i| base + usize::from(i < n % rows))
            .collect();

        // Ein paar Bilder zwischen Zeilen verschieben (jede Zeile behält mindestens eins).
        for _ in 0..rows {
            let from = rng.range_usize(0, rows - 1);
            let to = rng.range_usize(0, rows - 1);
            if from != to && counts[from] > 1 && counts[to] <= base + 1 {
                counts[from] -= 1;
                counts[to] += 1;
            }
        }

        let row_weights: Vec<f32> = (0..rows).map(|_| rng.range_f32(0.75, 1.45)).collect();
        NRect::UNIT
            .split_rows(&row_weights)
            .into_iter()
            .zip(counts)
            .flat_map(|(row, count)| {
                let cell_weights: Vec<f32> = (0..count).map(|_| rng.range_f32(1.0, 2.2)).collect();
                row.split_cols(&cell_weights)
            })
            .collect()
    })
}

/// Führt `make` mit abgeleiteten Seeds aus und liefert das Ergebnis mit den am wenigsten
/// verzerrten Zellen. Versuch 0 verwendet den Seed unverändert.
fn best_of(canvas_aspect: f32, seed: u64, make: impl Fn(u64) -> Vec<NRect>) -> Vec<NRect> {
    let mut best: Vec<NRect> = Vec::new();
    let mut best_stretch = f32::MAX;
    for attempt in 0..ATTEMPTS {
        let cells = make(seed ^ attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let stretch = worst_stretch(&cells, canvas_aspect);
        if stretch < best_stretch {
            best_stretch = stretch;
            best = cells;
        }
        if best_stretch <= ACCEPTABLE_STRETCH {
            break;
        }
    }
    best
}

/// Größte Verzerrung aller Zellen: für jede Zelle max(Verhältnis, 1 / Verhältnis).
fn worst_stretch(cells: &[NRect], canvas_aspect: f32) -> f32 {
    cells
        .iter()
        .map(|c| {
            let aspect = c.physical_aspect(canvas_aspect);
            aspect.max(1.0 / aspect)
        })
        .fold(1.0_f32, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_per_seed() {
        assert_eq!(random_guillotine(9, 1.5, 5), random_guillotine(9, 1.5, 5));
        assert_ne!(random_guillotine(9, 1.5, 5), random_guillotine(9, 1.5, 6));
        assert_eq!(asymmetric_mosaic(9, 1.5, 5), asymmetric_mosaic(9, 1.5, 5));
        assert_ne!(asymmetric_mosaic(9, 1.5, 5), asymmetric_mosaic(9, 1.5, 6));
    }

    #[test]
    fn counts_are_exact() {
        for n in 1..=50 {
            assert_eq!(random_guillotine(n, 1.0, 3).len(), n);
            assert_eq!(asymmetric_mosaic(n, 1.0, 3).len(), n);
        }
    }

    #[test]
    fn small_counts_avoid_extreme_shapes() {
        for n in 2..=12 {
            for seed in 0..30 {
                assert!(worst_stretch(&random_guillotine(n, 1.5, seed), 1.5) < 5.0);
                assert!(worst_stretch(&asymmetric_mosaic(n, 1.5, seed), 1.5) < 5.0);
            }
        }
    }
}
