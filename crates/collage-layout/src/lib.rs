//! `collage-layout`: die Layout-Engine.
//!
//! Berechnet aus Bildanzahl, Seitenverhältnis der Collage und den Bildverhältnissen normierte
//! Rechtecke (0.0 bis 1.0), die die Collagenfläche **lückenlos und überlappungsfrei** füllen.
//! Abstände, Rahmen und Ränder werden erst beim Rendern angewendet (Phase 4).
//!
//! Das Crate ist reine Mathematik: keine GUI, keine Bilder, keine Abhängigkeiten.
//!
//! Zelle `i` gehört zum `i`-ten Bild der Liste. Bei Layouts mit einem "großen" Bild ist das Zelle 0.

mod compose;
mod grid;
mod justified;
mod kind;
mod random;
mod rect;
mod rng;
mod splitter;

pub use kind::{available_kinds, LayoutKind};
pub use rect::NRect;
pub use rng::Rng;
pub use splitter::{find_splitters, move_splitter, splitter_at, Splitter};

/// Eingaben für die Layout-Berechnung.
#[derive(Debug, Clone, Copy)]
pub struct LayoutRequest<'a> {
    /// Anzahl der Bilder (= Anzahl der Zellen).
    pub count: usize,
    /// Seitenverhältnis der Collage (Breite / Höhe).
    pub canvas_aspect: f32,
    /// Seitenverhältnis (Breite / Höhe) jedes Bildes; fehlende Einträge zählen als 1.0.
    pub image_aspects: &'a [f32],
    /// Seed für Zufallslayouts und Spiegelung. Seed 0 ist die unveränderte Grundform.
    pub seed: u64,
}

/// Berechnet die Zellen für `kind`. Ist die Variante für diese Bildanzahl nicht verfügbar,
/// wird stattdessen das Raster verwendet. Das Ergebnis hat immer genau `req.count` Zellen.
pub fn generate(kind: LayoutKind, req: &LayoutRequest) -> Vec<NRect> {
    let n = req.count;
    if n == 0 {
        return Vec::new();
    }
    let canvas = sanitize_aspect(req.canvas_aspect);
    let kind = if kind.is_available(n, canvas) {
        kind
    } else {
        LayoutKind::Grid
    };

    let aspects: Vec<f32> = (0..n)
        .map(|i| {
            req.image_aspects
                .get(i)
                .copied()
                .filter(|a| a.is_finite() && *a > 0.0)
                .unwrap_or(1.0)
        })
        .collect();
    let target = (aspects.iter().sum::<f32>() / n as f32).clamp(0.6, 1.7);

    let mut cells = match kind {
        LayoutKind::Grid => grid::grid_in_rect(NRect::UNIT, n, canvas, target),
        LayoutKind::HeroLeft => compose::hero_left(n, canvas, target),
        LayoutKind::HeroTop => compose::hero_top(n, canvas, target),
        LayoutKind::JustifiedRows => justified::justified_rows(&aspects, canvas),
        LayoutKind::JustifiedColumns => justified::justified_columns(&aspects, canvas),
        LayoutKind::FilmstripBottom => compose::filmstrip_bottom(n),
        LayoutKind::FilmstripRight => compose::filmstrip_right(n),
        LayoutKind::HeroCenter => compose::hero_center(n),
        LayoutKind::Spiral => compose::spiral(n),
        LayoutKind::BigMediumSmall => compose::big_medium_small(n, canvas, target),
        LayoutKind::Quadrants => compose::quadrants(n, canvas, target),
        LayoutKind::RandomGuillotine => random::random_guillotine(n, canvas, req.seed),
        LayoutKind::AsymmetricMosaic => random::asymmetric_mosaic(n, canvas, req.seed),
    };

    if kind.supports_mirror() && req.seed != 0 {
        let bits = Rng::new(req.seed).next_u64();
        for cell in &mut cells {
            if bits & 1 == 1 {
                *cell = cell.mirrored_x();
            }
            if bits & 2 == 2 {
                *cell = cell.mirrored_y();
            }
        }
    }
    cells
}

fn sanitize_aspect(aspect: f32) -> f32 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect.clamp(0.05, 20.0)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gängige Collagenformate (Breite / Höhe).
    const CANVASES: [f32; 8] = [1.0, 1.5, 0.6667, 0.5625, 1.3333, 1.6, 1.7778, 0.75];
    /// Extreme Formate: nur Gültigkeit der Aufteilung wird geprüft.
    const EXTREME: [f32; 4] = [4.0, 0.25, 2.4, 0.1];
    const SEEDS: [u64; 6] = [0, 1, 2, 3, 99, 12345];

    fn aspects(n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| [1.5, 0.667, 1.0, 1.333, 0.75][i % 5])
            .collect()
    }

    /// Prüft: richtige Anzahl, innerhalb der Fläche, Flächensumme 1, keine Überlappung.
    fn assert_valid_tiling(cells: &[NRect], n: usize, label: &str) {
        assert_eq!(cells.len(), n, "{label}: falsche Zellenzahl");
        let eps = 1e-3;
        let mut area = 0.0;
        for (i, c) in cells.iter().enumerate() {
            assert!(
                c.w > 0.0 && c.h > 0.0,
                "{label}: Zelle {i} hat keine Fläche: {c:?}"
            );
            assert!(
                c.x >= -eps && c.y >= -eps && c.right() <= 1.0 + eps && c.bottom() <= 1.0 + eps,
                "{label}: Zelle {i} liegt außerhalb: {c:?}"
            );
            area += c.area();
        }
        assert!(
            (area - 1.0).abs() < 2e-3,
            "{label}: Flächensumme {area} statt 1"
        );
        for i in 0..cells.len() {
            for j in (i + 1)..cells.len() {
                let (a, b) = (cells[i], cells[j]);
                let ow = a.right().min(b.right()) - a.x.max(b.x);
                let oh = a.bottom().min(b.bottom()) - a.y.max(b.y);
                assert!(
                    ow <= 1e-4 || oh <= 1e-4,
                    "{label}: Zellen {i} und {j} überlappen: {a:?} {b:?}"
                );
            }
        }
    }

    #[test]
    fn every_available_kind_tiles_perfectly() {
        let sizes: Vec<usize> = (1..=45).chain([60, 100, 257]).collect();
        for &canvas in CANVASES.iter().chain(EXTREME.iter()) {
            for &n in &sizes {
                let asp = aspects(n);
                for &seed in &SEEDS {
                    let req = LayoutRequest {
                        count: n,
                        canvas_aspect: canvas,
                        image_aspects: &asp,
                        seed,
                    };
                    for kind in LayoutKind::ALL {
                        // Auch nicht verfügbare Varianten müssen gültig zurückfallen.
                        let cells = generate(kind, &req);
                        let label = format!("{} n={n} canvas={canvas} seed={seed}", kind.id());
                        assert_valid_tiling(&cells, n, &label);
                    }
                }
            }
        }
    }

    #[test]
    fn cells_have_reasonable_shapes_on_common_canvases() {
        for &canvas in &CANVASES {
            for n in 1..=40 {
                let asp = aspects(n);
                for &seed in &SEEDS {
                    let req = LayoutRequest {
                        count: n,
                        canvas_aspect: canvas,
                        image_aspects: &asp,
                        seed,
                    };
                    for kind in available_kinds(n, canvas) {
                        for (i, c) in generate(kind, &req).iter().enumerate() {
                            let shape = c.physical_aspect(canvas);
                            assert!(
                                (0.2..=5.0).contains(&shape),
                                "{} n={n} canvas={canvas} seed={seed}: Zelle {i} hat Verhältnis {shape}",
                                kind.id()
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn same_request_gives_same_layout() {
        let asp = aspects(11);
        let req = LayoutRequest {
            count: 11,
            canvas_aspect: 1.5,
            image_aspects: &asp,
            seed: 77,
        };
        for kind in LayoutKind::ALL {
            assert_eq!(generate(kind, &req), generate(kind, &req), "{}", kind.id());
        }
    }

    #[test]
    fn new_seed_changes_layouts() {
        let asp = aspects(8);
        let make = |kind, seed| {
            generate(
                kind,
                &LayoutRequest {
                    count: 8,
                    canvas_aspect: 1.5,
                    image_aspects: &asp,
                    seed,
                },
            )
        };
        // Seedabhängige Varianten ändern sich, Raster bleibt gleich.
        assert_ne!(
            make(LayoutKind::RandomGuillotine, 1),
            make(LayoutKind::RandomGuillotine, 2)
        );
        assert_ne!(
            make(LayoutKind::AsymmetricMosaic, 1),
            make(LayoutKind::AsymmetricMosaic, 2)
        );
        assert_eq!(make(LayoutKind::Grid, 1), make(LayoutKind::Grid, 2));
        // Gespiegelte Varianten unterscheiden sich für mindestens einen Seed von der Grundform.
        assert!((1..20).any(|s| make(LayoutKind::HeroLeft, s) != make(LayoutKind::HeroLeft, 0)));
    }

    #[test]
    fn hero_cell_stays_first_after_mirroring() {
        let asp = aspects(7);
        for seed in 0..16 {
            let cells = generate(
                LayoutKind::HeroLeft,
                &LayoutRequest {
                    count: 7,
                    canvas_aspect: 1.5,
                    image_aspects: &asp,
                    seed,
                },
            );
            let biggest = cells
                .iter()
                .map(|c| c.area())
                .fold(0.0_f32, |a, b| a.max(b));
            assert!((cells[0].area() - biggest).abs() < 1e-5);
        }
    }

    #[test]
    fn many_images_stay_fast_and_valid() {
        let n = 3000;
        let asp = aspects(n);
        let req = LayoutRequest {
            count: n,
            canvas_aspect: 1.5,
            image_aspects: &asp,
            seed: 5,
        };
        for kind in available_kinds(n, 1.5) {
            let cells = generate(kind, &req);
            assert_eq!(cells.len(), n, "{}", kind.id());
            let area: f32 = cells.iter().map(|c| c.area()).sum();
            assert!((area - 1.0).abs() < 2e-3, "{} Fläche {area}", kind.id());
        }
    }

    #[test]
    fn broken_input_is_tolerated() {
        let req = LayoutRequest {
            count: 5,
            canvas_aspect: f32::NAN,
            image_aspects: &[f32::INFINITY, -1.0, 0.0],
            seed: 0,
        };
        for kind in LayoutKind::ALL {
            assert_valid_tiling(&generate(kind, &req), 5, kind.id());
        }
        assert!(generate(
            LayoutKind::Grid,
            &LayoutRequest {
                count: 0,
                canvas_aspect: 1.0,
                image_aspects: &[],
                seed: 0
            }
        )
        .is_empty());
    }
}
