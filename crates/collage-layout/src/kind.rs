//! Die Layout-Varianten und ihre Verfügbarkeit.

/// Alle Layout-Varianten. Die Reihenfolge von [`LayoutKind::ALL`] ist die Anzeigereihenfolge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutKind {
    /// Gleichmäßiges Raster (symmetrisch).
    Grid,
    /// Ein großes Bild links, die übrigen als Raster rechts.
    HeroLeft,
    /// Ein großes Bild oben, die übrigen als Raster darunter.
    HeroTop,
    /// Bündige Zeilen: jede Zeile füllt die Breite, Bilder nach Seitenverhältnis.
    JustifiedRows,
    /// Bündige Spalten: jede Spalte füllt die Höhe.
    JustifiedColumns,
    /// Ein großes Bild und darunter ein Filmstreifen aus allen übrigen.
    FilmstripBottom,
    /// Ein großes Bild und rechts daneben ein senkrechter Filmstreifen.
    FilmstripRight,
    /// Zentrales Bild, umgeben von einem Kranz kleinerer Bilder.
    HeroCenter,
    /// Spirale mit nach innen kleiner werdenden Flächen.
    Spiral,
    /// Ein großes, zwei mittlere und der Rest als kleine Bilder.
    BigMediumSmall,
    /// Vier ungleich große Felder, das erste mit genau einem Bild.
    Quadrants,
    /// Zufällige Teilung (seedabhängig).
    RandomGuillotine,
    /// Asymmetrisches Mosaik aus unterschiedlich hohen Zeilen (seedabhängig).
    AsymmetricMosaic,
}

impl LayoutKind {
    pub const ALL: [LayoutKind; 13] = [
        LayoutKind::Grid,
        LayoutKind::HeroLeft,
        LayoutKind::HeroTop,
        LayoutKind::JustifiedRows,
        LayoutKind::JustifiedColumns,
        LayoutKind::FilmstripBottom,
        LayoutKind::FilmstripRight,
        LayoutKind::HeroCenter,
        LayoutKind::Spiral,
        LayoutKind::BigMediumSmall,
        LayoutKind::Quadrants,
        LayoutKind::RandomGuillotine,
        LayoutKind::AsymmetricMosaic,
    ];

    /// Ist die Variante für `count` Bilder auf einer Collage mit dem Seitenverhältnis `canvas_aspect`
    /// (Breite / Höhe) sinnvoll?
    pub fn is_available(self, count: usize, canvas_aspect: f32) -> bool {
        let others = count.saturating_sub(1) as f32;
        match self {
            LayoutKind::Grid => count >= 1,
            LayoutKind::HeroLeft | LayoutKind::HeroTop => (3..=60).contains(&count),
            LayoutKind::JustifiedRows | LayoutKind::JustifiedColumns => count >= 2,
            // Streifenfelder dürfen nicht zu schmal oder zu breit werden.
            LayoutKind::FilmstripBottom => {
                (3..=12).contains(&count) && within(canvas_aspect / others / STRIP, 0.4, 4.0)
            }
            LayoutKind::FilmstripRight => {
                (3..=12).contains(&count) && within(STRIP * canvas_aspect * others, 0.4, 4.0)
            }
            LayoutKind::HeroCenter => (7..=25).contains(&count) && within(canvas_aspect, 0.6, 1.9),
            LayoutKind::Spiral => (3..=crate::compose::SPIRAL_MAX).contains(&count),
            LayoutKind::BigMediumSmall | LayoutKind::Quadrants => (4..=40).contains(&count),
            LayoutKind::RandomGuillotine | LayoutKind::AsymmetricMosaic => count >= 2,
        }
    }

    /// Darf das Layout seedabhängig gespiegelt werden? Bei Raster und bündigen Zeilen/Spalten nicht,
    /// weil sonst die Lesereihenfolge der Bilder umgedreht würde.
    pub fn supports_mirror(self) -> bool {
        !matches!(
            self,
            LayoutKind::Grid | LayoutKind::JustifiedRows | LayoutKind::JustifiedColumns
        )
    }

    /// Stabile, sprachunabhängige Kennung (für Projektdateien und Tests).
    pub fn id(self) -> &'static str {
        match self {
            LayoutKind::Grid => "grid",
            LayoutKind::HeroLeft => "hero_left",
            LayoutKind::HeroTop => "hero_top",
            LayoutKind::JustifiedRows => "justified_rows",
            LayoutKind::JustifiedColumns => "justified_columns",
            LayoutKind::FilmstripBottom => "filmstrip_bottom",
            LayoutKind::FilmstripRight => "filmstrip_right",
            LayoutKind::HeroCenter => "hero_center",
            LayoutKind::Spiral => "spiral",
            LayoutKind::BigMediumSmall => "big_medium_small",
            LayoutKind::Quadrants => "quadrants",
            LayoutKind::RandomGuillotine => "random_guillotine",
            LayoutKind::AsymmetricMosaic => "asymmetric_mosaic",
        }
    }

    pub fn from_id(id: &str) -> Option<LayoutKind> {
        LayoutKind::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// Anteil des Filmstreifens an der Collage.
pub(crate) const STRIP: f32 = 0.24;

fn within(value: f32, lo: f32, hi: f32) -> bool {
    value.is_finite() && value >= lo && value <= hi
}

/// Alle Varianten, die für `count` Bilder angeboten werden (in Anzeigereihenfolge).
pub fn available_kinds(count: usize, canvas_aspect: f32) -> Vec<LayoutKind> {
    LayoutKind::ALL
        .into_iter()
        .filter(|k| k.is_available(count, canvas_aspect))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_least_ten_kinds_exist() {
        assert!(LayoutKind::ALL.len() >= 10);
    }

    #[test]
    fn ids_are_unique_and_round_trip() {
        for kind in LayoutKind::ALL {
            assert_eq!(LayoutKind::from_id(kind.id()), Some(kind));
        }
        assert_eq!(LayoutKind::from_id("gibt_es_nicht"), None);
    }

    #[test]
    fn availability_by_count() {
        assert!(available_kinds(0, 1.5).is_empty());
        assert_eq!(available_kinds(1, 1.5), vec![LayoutKind::Grid]);
        // Mehrere Vorschläge ab 2 Bildern.
        assert!(available_kinds(2, 1.5).len() >= 3);
        for n in 3..=40 {
            assert!(
                available_kinds(n, 1.5).len() >= 5,
                "zu wenige Vorschläge für {n} Bilder"
            );
        }
        // Auch bei sehr vielen Bildern bleiben bedienbare Varianten.
        let many = available_kinds(5000, 1.5);
        assert!(many.contains(&LayoutKind::Grid));
        assert!(many.contains(&LayoutKind::JustifiedRows));
        assert!(!many.contains(&LayoutKind::HeroCenter));
    }
}
