//! Textelemente (Überschrift, Untertitel, freie Texte, Datum, Ort).

use crate::color::Rgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    Title,
    Subtitle,
    Free,
    Date,
    Location,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextItem {
    pub id: u64,
    /// Inhalt, Zeilenumbrüche sind erlaubt.
    pub text: String,
    /// Pfad der Schriftdatei; `None` = Standardschrift der Anwendung.
    pub font: Option<String>,
    /// Schriftgröße in Prozent der langen Kante.
    pub size: f32,
    pub color: Rgba,
    /// Ankerpunkt relativ zur Collage (0.0 bis 1.0). Links/Mitte/Rechts bestimmt, ob der Anker
    /// am linken Rand, in der Mitte oder am rechten Rand des Textblocks liegt; vertikal ist es die Mitte.
    pub x: f32,
    pub y: f32,
    pub align: TextAlign,
    /// Innenabstand zwischen Text und Rand des Textfeldes in Prozent der langen Kante (wirkt nur mit
    /// Hintergrund oder Rahmen).
    pub padding: f32,
    /// Hintergrund des Textfeldes; die Deckkraft steckt in `bg_color.a`.
    pub bg_on: bool,
    pub bg_color: Rgba,
    pub border_on: bool,
    /// Rahmenstärke in Prozent der langen Kante.
    pub border_width: f32,
    pub border_color: Rgba,
}

/// Abstand zum Rand der Collage für links, rechts, oben und unten ausgerichtete Texte (Anteil).
pub const TEXT_EDGE: f32 = 0.04;

/// Obergrenzen für Innenabstand und Rahmenstärke (Prozent der langen Kante).
pub const TEXT_PADDING_MAX: f32 = 8.0;
pub const TEXT_BORDER_MAX: f32 = 3.0;

pub const TEXT_SIZE_MIN: f32 = 0.5;
pub const TEXT_SIZE_MAX: f32 = 20.0;

impl TextItem {
    /// Richtet den Text an der Collage aus: Links = Textblock am linken Rand, Mitte = waagerecht zentriert,
    /// Rechts = Textblock am rechten Rand. Die senkrechte Lage bleibt unverändert.
    pub fn align_to_canvas(&mut self, align: TextAlign) {
        self.align = align;
        self.x = match align {
            TextAlign::Left => TEXT_EDGE,
            TextAlign::Center => 0.5,
            TextAlign::Right => 1.0 - TEXT_EDGE,
        };
    }

    /// Neuer Text mit sinnvoller Größe und Position für die Art des Elements.
    pub fn from_kind(id: u64, kind: TextKind, text: String) -> Self {
        let (size, x, y, align) = match kind {
            TextKind::Title => (6.0, 0.5, 0.07, TextAlign::Center),
            TextKind::Subtitle => (3.2, 0.5, 0.14, TextAlign::Center),
            TextKind::Free => (3.0, 0.5, 0.5, TextAlign::Center),
            TextKind::Date => (2.2, 1.0 - TEXT_EDGE, 1.0 - TEXT_EDGE, TextAlign::Right),
            TextKind::Location => (2.2, TEXT_EDGE, 1.0 - TEXT_EDGE, TextAlign::Left),
        };
        Self {
            id,
            text,
            font: None,
            size,
            color: Rgba::rgb(32, 32, 32),
            x,
            y,
            align,
            padding: 1.2,
            bg_on: false,
            bg_color: Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 200,
            },
            border_on: false,
            border_width: 0.3,
            border_color: Rgba::rgb(32, 32, 32),
        }
    }

    /// Hat das Textfeld einen sichtbaren Hintergrund oder Rahmen?
    pub fn has_box(&self) -> bool {
        self.bg_on || self.border_on
    }

    /// Innenabstand, der tatsächlich gilt (0 ohne Hintergrund und Rahmen).
    pub fn effective_padding(&self) -> f32 {
        if self.has_box() {
            self.padding.clamp(0.0, TEXT_PADDING_MAX)
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_texts_have_no_box_and_padding_only_counts_with_one() {
        let mut item = TextItem::from_kind(1, TextKind::Free, "x".into());
        assert!(!item.has_box());
        assert_eq!(item.effective_padding(), 0.0);
        item.bg_on = true;
        assert!(item.has_box());
        assert!(item.effective_padding() > 0.0);
        item.padding = 99.0;
        assert_eq!(item.effective_padding(), TEXT_PADDING_MAX);
    }

    #[test]
    fn defaults_are_inside_canvas() {
        for kind in [
            TextKind::Title,
            TextKind::Subtitle,
            TextKind::Free,
            TextKind::Date,
            TextKind::Location,
        ] {
            let t = TextItem::from_kind(1, kind, "x".into());
            assert!((0.0..=1.0).contains(&t.x) && (0.0..=1.0).contains(&t.y));
            assert!((TEXT_SIZE_MIN..=TEXT_SIZE_MAX).contains(&t.size));
            assert!(t.font.is_none());
        }
    }

    #[test]
    fn date_and_location_sit_in_opposite_corners() {
        let date = TextItem::from_kind(1, TextKind::Date, String::new());
        let place = TextItem::from_kind(2, TextKind::Location, String::new());
        assert!(date.x > 0.5 && place.x < 0.5);
        assert_eq!(date.align, TextAlign::Right);
        assert_eq!(place.align, TextAlign::Left);
    }
}

/// Hilfslinien, an denen ein Text beim Verschieben gerade einrastet (Anteile der Collage).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextSnap {
    pub x: Option<f32>,
    pub y: Option<f32>,
}

/// Fangt die Lage eines Textblocks an Hilfslinien: linker Rand, Mitte und rechter Rand an Rand/Mitte/Rand,
/// ebenso oben, Mitte, unten; zusätzlich die Mitte bei einem Drittel und zwei Dritteln.
///
/// * `raw`: gewünschte Ankerposition (ungefangen, Anteile 0..1),
/// * `block`: Breite und Höhe des Textblocks als Anteil der Collage,
/// * `threshold`: Fangbereich je Achse als Anteil.
///
/// Gibt die (gefangene) Ankerposition und die aktiven Hilfslinien zurück.
pub fn snap_text(
    raw: (f32, f32),
    align: TextAlign,
    block: (f32, f32),
    threshold: (f32, f32),
) -> ((f32, f32), TextSnap) {
    // Wo der Anker im Block liegt: links 0, Mitte 0.5, rechts 1 (senkrecht ist es immer die Mitte).
    let anchor_x = match align {
        TextAlign::Left => 0.0,
        TextAlign::Center => 0.5,
        TextAlign::Right => 1.0,
    };
    let (x, guide_x) = snap_axis(raw.0, anchor_x, block.0, threshold.0);
    let (y, guide_y) = snap_axis(raw.1, 0.5, block.1, threshold.1);
    (
        (x, y),
        TextSnap {
            x: guide_x,
            y: guide_y,
        },
    )
}

fn snap_axis(raw: f32, anchor: f32, size: f32, threshold: f32) -> (f32, Option<f32>) {
    let third = 1.0 / 3.0;
    // (Bezugspunkt im Block, Hilfslinien dafür)
    let targets: [(f32, &[f32]); 3] = [
        (0.0, &[TEXT_EDGE]),
        (0.5, &[third, 0.5, 2.0 * third]),
        (1.0, &[1.0 - TEXT_EDGE]),
    ];
    let mut best: Option<(f32, f32, f32)> = None; // (Abstand, Hilfslinie, neuer Anker)
    for (reference, guides) in targets {
        let point = raw + (reference - anchor) * size;
        for &guide in guides {
            let distance = (point - guide).abs();
            if distance <= threshold && best.is_none_or(|(d, _, _)| distance < d) {
                best = Some((distance, guide, guide - (reference - anchor) * size));
            }
        }
    }
    match best {
        Some((_, guide, snapped)) => (snapped, Some(guide)),
        None => (raw, None),
    }
}

#[cfg(test)]
mod snap_tests {
    use super::*;

    #[test]
    fn centered_block_snaps_its_center_to_the_middle() {
        let ((x, y), snap) = snap_text(
            (0.505, 0.49),
            TextAlign::Center,
            (0.3, 0.05),
            (0.015, 0.015),
        );
        assert!((x - 0.5).abs() < 1e-6 && (y - 0.5).abs() < 1e-6);
        assert_eq!(snap.x, Some(0.5));
        assert_eq!(snap.y, Some(0.5));
    }

    #[test]
    fn left_aligned_block_snaps_by_its_left_edge() {
        // Anker = linker Rand; er rastet am Rand (0.04) ein.
        let ((x, _), snap) = snap_text((0.05, 0.2), TextAlign::Left, (0.3, 0.05), (0.015, 0.015));
        assert!((x - TEXT_EDGE).abs() < 1e-6);
        assert_eq!(snap.x, Some(TEXT_EDGE));
        assert_eq!(snap.y, None);
    }

    #[test]
    fn block_center_snaps_even_when_anchored_left() {
        // Blockmitte bei 0.1 + 0.2 = 0.3 -> Drittel (0.3333) ist nah genug; der Anker rutscht entsprechend.
        let ((x, _), snap) = snap_text((0.1, 0.2), TextAlign::Left, (0.4, 0.05), (0.04, 0.01));
        assert!((x - (1.0 / 3.0 - 0.2)).abs() < 1e-6, "{x}");
        assert_eq!(snap.x, Some(1.0 / 3.0));
    }

    #[test]
    fn right_edge_snaps_to_the_right_margin() {
        let ((x, _), snap) = snap_text((0.95, 0.2), TextAlign::Right, (0.2, 0.05), (0.015, 0.015));
        assert!((x - (1.0 - TEXT_EDGE)).abs() < 1e-6);
        assert_eq!(snap.x, Some(1.0 - TEXT_EDGE));
    }

    #[test]
    fn far_away_positions_are_left_alone() {
        let raw = (0.2, 0.2);
        let (pos, snap) = snap_text(raw, TextAlign::Center, (0.1, 0.05), (0.01, 0.01));
        assert_eq!(pos, raw);
        assert_eq!(snap, TextSnap::default());
    }

    #[test]
    fn alignment_buttons_place_the_block_at_the_canvas() {
        let mut item = TextItem::from_kind(1, TextKind::Free, "x".into());
        item.x = 0.37;
        item.align_to_canvas(TextAlign::Left);
        assert_eq!((item.align, item.x), (TextAlign::Left, TEXT_EDGE));
        item.align_to_canvas(TextAlign::Right);
        assert_eq!(item.x, 1.0 - TEXT_EDGE);
        item.align_to_canvas(TextAlign::Center);
        assert_eq!(item.x, 0.5);
    }
}
