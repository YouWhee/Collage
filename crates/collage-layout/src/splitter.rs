//! Trennlinien zwischen den Zellen eines Layouts. Sie lassen sich verschieben, um den vorhandenen Platz
//! zwischen angrenzenden Bildern neu aufzuteilen. Die Fläche bleibt lückenlos und überlappungsfrei.

use crate::NRect;

/// Toleranz beim Vergleich von Kanten (die Layouts rechnen mit `f32`).
const EPS: f32 = 1e-3;

/// Gerades Stück einer Trennlinie (in normierten Koordinaten).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Splitter {
    /// `true`: senkrechte Linie bei `x = pos` (trennt links und rechts); sonst waagerecht bei `y = pos`.
    pub vertical: bool,
    pub pos: f32,
    /// Ausdehnung entlang der Linie.
    pub from: f32,
    pub to: f32,
}

/// Alle inneren Trennlinien. Aneinandergrenzende Stücke auf derselben Geraden bilden eine Linie.
pub fn find_splitters(cells: &[NRect]) -> Vec<Splitter> {
    let mut all = vertical_splitters(cells);
    let transposed: Vec<NRect> = cells.iter().map(|c| c.transposed()).collect();
    all.extend(
        vertical_splitters(&transposed)
            .into_iter()
            .map(|s| Splitter {
                vertical: false,
                ..s
            }),
    );
    all
}

fn vertical_splitters(cells: &[NRect]) -> Vec<Splitter> {
    let mut pieces: Vec<(f32, f32, f32)> = Vec::new();
    for (i, a) in cells.iter().enumerate() {
        for (j, b) in cells.iter().enumerate() {
            if i == j || (a.right() - b.x).abs() > EPS {
                continue;
            }
            let from = a.y.max(b.y);
            let to = a.bottom().min(b.bottom());
            if to - from > EPS {
                pieces.push(((a.right() + b.x) / 2.0, from, to));
            }
        }
    }
    pieces.sort_by(|p, q| p.0.total_cmp(&q.0));

    // Stücke auf derselben Geraden zusammenfassen (Gruppen nach Position, dann nach Anfang sortiert).
    let mut out: Vec<Splitter> = Vec::new();
    let mut start = 0;
    while start < pieces.len() {
        let pos = pieces[start].0;
        let mut end = start;
        while end < pieces.len() && (pieces[end].0 - pos).abs() <= EPS {
            end += 1;
        }
        let group = &mut pieces[start..end];
        group.sort_by(|p, q| p.1.total_cmp(&q.1));
        let first_index = out.len();
        for &(_, from, to) in group.iter() {
            match out[first_index..].last_mut() {
                Some(last) if from <= last.to + EPS => last.to = last.to.max(to),
                _ => out.push(Splitter {
                    vertical: true,
                    pos,
                    from,
                    to,
                }),
            }
        }
        start = end;
    }
    out
}

/// Verschiebt `splitter` nach `target`. Jede betroffene Zelle behält mindestens `min_size`
/// (oder ihre bisherige Größe, falls sie schon kleiner ist). Gibt die tatsächliche Position zurück.
pub fn move_splitter(cells: &mut [NRect], splitter: &Splitter, target: f32, min_size: f32) -> f32 {
    if !target.is_finite() {
        return splitter.pos;
    }
    if splitter.vertical {
        move_vertical(cells, splitter, target, min_size)
    } else {
        for cell in cells.iter_mut() {
            *cell = cell.transposed();
        }
        let result = move_vertical(
            cells,
            &Splitter {
                vertical: true,
                ..*splitter
            },
            target,
            min_size,
        );
        for cell in cells.iter_mut() {
            *cell = cell.transposed();
        }
        result
    }
}

fn move_vertical(cells: &mut [NRect], s: &Splitter, target: f32, min_size: f32) -> f32 {
    let touches = |c: &NRect| c.bottom().min(s.to) - c.y.max(s.from) > EPS;
    let mut lower = f32::NEG_INFINITY;
    let mut upper = f32::INFINITY;
    let mut left = Vec::new();
    let mut right = Vec::new();
    for (i, c) in cells.iter().enumerate() {
        if !touches(c) {
            continue;
        }
        if (c.right() - s.pos).abs() <= EPS {
            lower = lower.max(c.x + min_size.min(c.w));
            left.push(i);
        } else if (c.x - s.pos).abs() <= EPS {
            upper = upper.min(c.right() - min_size.min(c.w));
            right.push(i);
        }
    }
    if left.is_empty() || right.is_empty() || lower > upper {
        return s.pos;
    }
    let target = target.clamp(lower, upper);
    for i in left {
        cells[i].w = target - cells[i].x;
    }
    for i in right {
        let end = cells[i].right();
        cells[i].x = target;
        cells[i].w = end - target;
    }
    target
}

/// Index der Trennlinie, die dem Punkt `(x, y)` am nächsten liegt, solange der Abstand
/// quer zur Linie höchstens `tolerance` beträgt und der Punkt im Bereich der Linie liegt.
/// `tolerance_x`/`tolerance_y` sind getrennt, weil die Achsen verschieden skaliert sind.
pub fn splitter_at(
    splitters: &[Splitter],
    x: f32,
    y: f32,
    tolerance_x: f32,
    tolerance_y: f32,
) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (index, s) in splitters.iter().enumerate() {
        let (across, along, tolerance, along_tol) = if s.vertical {
            (x - s.pos, y, tolerance_x, tolerance_y)
        } else {
            (y - s.pos, x, tolerance_y, tolerance_x)
        };
        if along < s.from - along_tol || along > s.to + along_tol {
            continue;
        }
        let distance = across.abs() / tolerance.max(1e-6);
        if distance <= 1.0 && best.is_none_or(|(_, d)| distance < d) {
            best = Some((index, distance));
        }
    }
    best.map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_2x2() -> Vec<NRect> {
        vec![
            NRect::new(0.0, 0.0, 0.5, 0.5),
            NRect::new(0.5, 0.0, 0.5, 0.5),
            NRect::new(0.0, 0.5, 0.5, 0.5),
            NRect::new(0.5, 0.5, 0.5, 0.5),
        ]
    }

    fn assert_tiles(cells: &[NRect]) {
        let area: f32 = cells.iter().map(|c| c.area()).sum();
        assert!((area - 1.0).abs() < 1e-4, "Fläche {area}");
        for (i, a) in cells.iter().enumerate() {
            assert!(a.w > 0.0 && a.h > 0.0);
            for b in &cells[i + 1..] {
                let ox = a.right().min(b.right()) - a.x.max(b.x);
                let oy = a.bottom().min(b.bottom()) - a.y.max(b.y);
                assert!(ox <= 1e-4 || oy <= 1e-4, "Überlappung {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn grid_has_one_line_per_direction() {
        let lines = find_splitters(&grid_2x2());
        assert_eq!(lines.len(), 2);
        let v = lines.iter().find(|s| s.vertical).unwrap();
        assert!((v.pos - 0.5).abs() < 1e-4 && v.from < 1e-4 && (v.to - 1.0).abs() < 1e-4);
        assert!(lines.iter().any(|s| !s.vertical));
    }

    #[test]
    fn single_cell_has_no_lines() {
        assert!(find_splitters(&[NRect::UNIT]).is_empty());
        assert!(find_splitters(&[]).is_empty());
    }

    #[test]
    fn moving_a_line_resizes_both_sides_and_keeps_the_tiling() {
        let mut cells = grid_2x2();
        let line = *find_splitters(&cells).iter().find(|s| s.vertical).unwrap();
        let at = move_splitter(&mut cells, &line, 0.7, 0.1);
        assert!((at - 0.7).abs() < 1e-6);
        assert!((cells[0].w - 0.7).abs() < 1e-6 && (cells[2].w - 0.7).abs() < 1e-6);
        assert!((cells[1].x - 0.7).abs() < 1e-6 && (cells[3].w - 0.3).abs() < 1e-6);
        assert_tiles(&cells);
    }

    #[test]
    fn horizontal_lines_move_too() {
        let mut cells = grid_2x2();
        let line = *find_splitters(&cells).iter().find(|s| !s.vertical).unwrap();
        move_splitter(&mut cells, &line, 0.25, 0.1);
        assert!((cells[0].h - 0.25).abs() < 1e-6 && (cells[1].h - 0.25).abs() < 1e-6);
        assert!((cells[2].y - 0.25).abs() < 1e-6 && (cells[3].h - 0.75).abs() < 1e-6);
        assert_tiles(&cells);
    }

    #[test]
    fn minimum_size_limits_the_movement() {
        let mut cells = grid_2x2();
        let line = *find_splitters(&cells).iter().find(|s| s.vertical).unwrap();
        let at = move_splitter(&mut cells, &line, 5.0, 0.1);
        assert!((at - 0.9).abs() < 1e-6);
        let at = move_splitter(&mut cells, &Splitter { pos: at, ..line }, -3.0, 0.1);
        assert!((at - 0.1).abs() < 1e-6);
        assert_tiles(&cells);
        // Ungültige Eingabe ändert nichts.
        let before = cells.clone();
        move_splitter(&mut cells, &Splitter { pos: at, ..line }, f32::NAN, 0.1);
        assert_eq!(before, cells);
    }

    #[test]
    fn t_junction_lines_move_independently() {
        // Links ein hohes Bild, rechts zwei übereinander.
        let mut cells = vec![
            NRect::new(0.0, 0.0, 0.5, 1.0),
            NRect::new(0.5, 0.0, 0.5, 0.5),
            NRect::new(0.5, 0.5, 0.5, 0.5),
        ];
        let lines = find_splitters(&cells);
        assert_eq!(lines.len(), 2);
        let horizontal = *lines.iter().find(|s| !s.vertical).unwrap();
        assert!((horizontal.from - 0.5).abs() < 1e-4 && (horizontal.to - 1.0).abs() < 1e-4);
        move_splitter(&mut cells, &horizontal, 0.3, 0.1);
        assert!(
            (cells[0].h - 1.0).abs() < 1e-6,
            "linkes Bild bleibt unverändert"
        );
        assert!((cells[1].h - 0.3).abs() < 1e-6 && (cells[2].y - 0.3).abs() < 1e-6);
        assert_tiles(&cells);
    }

    #[test]
    fn staggered_lines_are_separate() {
        // Oben Teilung bei 0.5, unten bei 0.3: zwei getrennte senkrechte Linien.
        let cells = vec![
            NRect::new(0.0, 0.0, 0.5, 0.5),
            NRect::new(0.5, 0.0, 0.5, 0.5),
            NRect::new(0.0, 0.5, 0.3, 0.5),
            NRect::new(0.3, 0.5, 0.7, 0.5),
        ];
        let vertical: Vec<_> = find_splitters(&cells)
            .into_iter()
            .filter(|s| s.vertical)
            .collect();
        assert_eq!(vertical.len(), 2);
    }

    #[test]
    fn hit_test_uses_tolerance_and_range() {
        let lines = find_splitters(&grid_2x2());
        let v = lines.iter().position(|s| s.vertical).unwrap();
        assert_eq!(splitter_at(&lines, 0.51, 0.2, 0.02, 0.02), Some(v));
        assert_eq!(splitter_at(&lines, 0.6, 0.2, 0.02, 0.02), None);
        // Am Kreuzungspunkt gewinnt die näher liegende Linie.
        let h = lines.iter().position(|s| !s.vertical).unwrap();
        assert_eq!(splitter_at(&lines, 0.515, 0.5, 0.02, 0.02), Some(h));
    }

    #[test]
    fn every_real_layout_stays_tiled_when_lines_move() {
        use crate::{available_kinds, generate, LayoutRequest};
        for count in 2..=13 {
            for seed in [0_u64, 1, 7] {
                for canvas in [1.5_f32, 0.75, 1.0] {
                    for kind in available_kinds(count, canvas) {
                        let aspects: Vec<f32> =
                            (0..count).map(|i| 0.7 + 0.15 * (i % 5) as f32).collect();
                        let request = LayoutRequest {
                            count,
                            canvas_aspect: canvas,
                            image_aspects: &aspects,
                            seed,
                        };
                        let mut cells = generate(kind, &request);
                        assert_tiles(&cells);
                        let lines = find_splitters(&cells);
                        for line in lines {
                            for delta in [0.06_f32, -0.06] {
                                // Die Linie hat sich durch frühere Verschiebungen evtl. bewegt: neu suchen.
                                let now = find_splitters(&cells);
                                let Some(current) = now.iter().find(|s| {
                                    s.vertical == line.vertical
                                        && (s.from - line.from).abs() < 1e-3
                                        && (s.to - line.to).abs() < 1e-3
                                }) else {
                                    continue;
                                };
                                move_splitter(&mut cells, current, current.pos + delta, 0.05);
                                assert_tiles(&cells);
                            }
                        }
                    }
                }
            }
        }
    }
}
