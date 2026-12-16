//! Anzeigenamen der Layout-Varianten in beiden Sprachen.
//!
//! Die `match`-Ausdrücke sind vollständig: Eine neue Variante oder Sprache
//! kompiliert erst, wenn alle Namen vorhanden sind.

use collage_core::{ColorPreset, GradientPreset, Language, StylePreset};
use collage_layout::LayoutKind;

pub fn layout_name(lang: Language, kind: LayoutKind) -> &'static str {
    match lang {
        Language::De => match kind {
            LayoutKind::Grid => "Raster",
            LayoutKind::HeroLeft => "Großes Bild links",
            LayoutKind::HeroTop => "Großes Bild oben",
            LayoutKind::JustifiedRows => "Bündige Zeilen",
            LayoutKind::JustifiedColumns => "Bündige Spalten",
            LayoutKind::FilmstripBottom => "Filmstreifen unten",
            LayoutKind::FilmstripRight => "Filmstreifen rechts",
            LayoutKind::HeroCenter => "Zentrales Bild",
            LayoutKind::Spiral => "Spirale",
            LayoutKind::BigMediumSmall => "Groß, mittel, klein",
            LayoutKind::Quadrants => "Vier Felder",
            LayoutKind::RandomGuillotine => "Zufällige Teilung",
            LayoutKind::AsymmetricMosaic => "Asymmetrisches Mosaik",
        },
        Language::En => match kind {
            LayoutKind::Grid => "Grid",
            LayoutKind::HeroLeft => "Hero left",
            LayoutKind::HeroTop => "Hero top",
            LayoutKind::JustifiedRows => "Justified rows",
            LayoutKind::JustifiedColumns => "Justified columns",
            LayoutKind::FilmstripBottom => "Filmstrip bottom",
            LayoutKind::FilmstripRight => "Filmstrip right",
            LayoutKind::HeroCenter => "Center focus",
            LayoutKind::Spiral => "Spiral",
            LayoutKind::BigMediumSmall => "Big, medium, small",
            LayoutKind::Quadrants => "Four fields",
            LayoutKind::RandomGuillotine => "Random split",
            LayoutKind::AsymmetricMosaic => "Asymmetric mosaic",
        },
    }
}

pub fn style_preset_name(lang: Language, preset: StylePreset) -> &'static str {
    match lang {
        Language::De => match preset {
            StylePreset::Clean => "Klar",
            StylePreset::Gallery => "Galerie",
            StylePreset::Rounded => "Abgerundet",
            StylePreset::Dark => "Dunkel",
            StylePreset::Borderless => "Randlos",
        },
        Language::En => match preset {
            StylePreset::Clean => "Clean",
            StylePreset::Gallery => "Gallery",
            StylePreset::Rounded => "Rounded",
            StylePreset::Dark => "Dark",
            StylePreset::Borderless => "Borderless",
        },
    }
}

pub fn color_preset_name(lang: Language, preset: ColorPreset) -> &'static str {
    match lang {
        Language::De => match preset {
            ColorPreset::White => "Weiß",
            ColorPreset::Black => "Schwarz",
            ColorPreset::Gray => "Grau",
            ColorPreset::Beige => "Beige",
        },
        Language::En => match preset {
            ColorPreset::White => "White",
            ColorPreset::Black => "Black",
            ColorPreset::Gray => "Gray",
            ColorPreset::Beige => "Beige",
        },
    }
}

pub fn gradient_preset_name(lang: Language, preset: GradientPreset) -> &'static str {
    match lang {
        Language::De => match preset {
            GradientPreset::Dusk => "Abendrot",
            GradientPreset::Ocean => "Ozean",
            GradientPreset::Graphite => "Graphit",
        },
        Language::En => match preset {
            GradientPreset::Dusk => "Dusk",
            GradientPreset::Ocean => "Ocean",
            GradientPreset::Graphite => "Graphite",
        },
    }
}
