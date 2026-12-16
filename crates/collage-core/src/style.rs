//! Gestaltung der Collage: Rahmen, Abstände, Ecken, Schatten und Hintergrund.
//!
//! Alle Längen sind **Prozent der langen Kante** der Collage. Dadurch skaliert die Gestaltung
//! mit der Ausgabegröße, und Vorschau und Export sehen gleich aus.

use crate::color::Rgba;

pub const BORDER_MAX: f32 = 5.0;
pub const RADIUS_MAX: f32 = 10.0;
pub const GAP_MAX: f32 = 6.0;
pub const MARGIN_MAX: f32 = 15.0;
pub const SHADOW_OFFSET_MAX: f32 = 3.0;
pub const SHADOW_BLUR_MAX: f32 = 4.0;

/// Linearer Farbverlauf. Winkel 0° läuft von links nach rechts, 90° von oben nach unten.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gradient {
    pub from: Rgba,
    pub to: Rgba,
    pub angle: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Background {
    Solid(Rgba),
    Gradient(Gradient),
    Transparent,
    /// Das Hintergrundbild aus [`crate::Design::background_image`].
    Image,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerStyle {
    /// Rechte Winkel (90°).
    Square,
    Rounded,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub enabled: bool,
    /// Versatz nach rechts bzw. unten in Prozent der langen Kante.
    pub offset_x: f32,
    pub offset_y: f32,
    /// Weichzeichnung (Ausdehnung des Schattenrands).
    pub blur: f32,
    /// Deckkraft 0.0 bis 1.0.
    pub opacity: f32,
    pub color: Rgba,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub border_width: f32,
    pub border_color: Rgba,
    pub corners: CornerStyle,
    pub corner_radius: f32,
    /// `true`: `gap_x` gilt für beide Richtungen.
    pub gap_linked: bool,
    pub gap_x: f32,
    pub gap_y: f32,
    /// `true`: `margin[0]` gilt für alle vier Seiten.
    pub margin_linked: bool,
    /// Außenrand: oben, rechts, unten, links.
    pub margin: [f32; 4],
    pub shadow: Shadow,
    pub background: Background,
}

/// Fertige Stilvorlagen für den schnellen Einstieg.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StylePreset {
    Clean,
    Gallery,
    Rounded,
    Dark,
    Borderless,
}

impl StylePreset {
    pub const ALL: [StylePreset; 5] = [
        StylePreset::Clean,
        StylePreset::Gallery,
        StylePreset::Rounded,
        StylePreset::Dark,
        StylePreset::Borderless,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorPreset {
    White,
    Black,
    Gray,
    Beige,
}

impl ColorPreset {
    pub const ALL: [ColorPreset; 4] = [
        ColorPreset::White,
        ColorPreset::Black,
        ColorPreset::Gray,
        ColorPreset::Beige,
    ];

    pub fn rgba(self) -> Rgba {
        match self {
            ColorPreset::White => Rgba::WHITE,
            ColorPreset::Black => Rgba::BLACK,
            ColorPreset::Gray => Rgba::rgb(128, 128, 128),
            ColorPreset::Beige => Rgba::rgb(240, 230, 210),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientPreset {
    Dusk,
    Ocean,
    Graphite,
}

impl GradientPreset {
    pub const ALL: [GradientPreset; 3] = [
        GradientPreset::Dusk,
        GradientPreset::Ocean,
        GradientPreset::Graphite,
    ];

    pub fn gradient(self) -> Gradient {
        match self {
            GradientPreset::Dusk => Gradient {
                from: Rgba::rgb(255, 183, 120),
                to: Rgba::rgb(120, 80, 160),
                angle: 90.0,
            },
            GradientPreset::Ocean => Gradient {
                from: Rgba::rgb(190, 230, 245),
                to: Rgba::rgb(30, 90, 150),
                angle: 90.0,
            },
            GradientPreset::Graphite => Gradient {
                from: Rgba::rgb(70, 72, 78),
                to: Rgba::rgb(20, 20, 24),
                angle: 45.0,
            },
        }
    }
}

impl Style {
    pub fn from_preset(preset: StylePreset) -> Style {
        let base = Style {
            border_width: 0.0,
            border_color: Rgba::WHITE,
            corners: CornerStyle::Square,
            corner_radius: 1.5,
            gap_linked: true,
            gap_x: 1.0,
            gap_y: 1.0,
            margin_linked: true,
            margin: [2.0; 4],
            shadow: Shadow {
                enabled: false,
                offset_x: 0.3,
                offset_y: 0.4,
                blur: 1.0,
                opacity: 0.35,
                color: Rgba::BLACK,
            },
            background: Background::Solid(Rgba::WHITE),
        };
        match preset {
            StylePreset::Clean => base,
            StylePreset::Gallery => Style {
                border_width: 0.6,
                gap_x: 2.0,
                gap_y: 2.0,
                margin: [4.0; 4],
                shadow: Shadow {
                    enabled: true,
                    ..base.shadow
                },
                background: Background::Solid(ColorPreset::Beige.rgba()),
                ..base
            },
            StylePreset::Rounded => Style {
                corners: CornerStyle::Rounded,
                corner_radius: 2.0,
                gap_x: 1.2,
                gap_y: 1.2,
                margin: [2.5; 4],
                background: Background::Solid(Rgba::rgb(236, 236, 238)),
                ..base
            },
            StylePreset::Dark => Style {
                corners: CornerStyle::Rounded,
                corner_radius: 0.5,
                background: Background::Solid(Rgba::rgb(24, 24, 27)),
                ..base
            },
            StylePreset::Borderless => Style {
                gap_x: 0.0,
                gap_y: 0.0,
                margin: [0.0; 4],
                ..base
            },
        }
    }

    /// Abstand zwischen den Bildern (horizontal, vertikal) in Längeneinheiten der langen Kante.
    pub fn gap_l(&self) -> (f32, f32) {
        let x = self.gap_x / 100.0;
        let y = if self.gap_linked {
            x
        } else {
            self.gap_y / 100.0
        };
        (x, y)
    }

    /// Außenrand (oben, rechts, unten, links) in Längeneinheiten der langen Kante.
    pub fn margins_l(&self) -> [f32; 4] {
        if self.margin_linked {
            [self.margin[0] / 100.0; 4]
        } else {
            self.margin.map(|m| m / 100.0)
        }
    }

    /// Eckenradius ohne Einzelüberschreibung in Längeneinheiten der langen Kante.
    pub fn base_radius_l(&self) -> f32 {
        match self.corners {
            CornerStyle::Square => 0.0,
            CornerStyle::Rounded => self.corner_radius / 100.0,
        }
    }
}

impl Default for Style {
    fn default() -> Self {
        Style::from_preset(StylePreset::Clean)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_stay_inside_ui_ranges() {
        for preset in StylePreset::ALL {
            let s = Style::from_preset(preset);
            assert!((0.0..=BORDER_MAX).contains(&s.border_width));
            assert!((0.0..=RADIUS_MAX).contains(&s.corner_radius));
            assert!((0.0..=GAP_MAX).contains(&s.gap_x) && (0.0..=GAP_MAX).contains(&s.gap_y));
            assert!(s.margin.iter().all(|m| (0.0..=MARGIN_MAX).contains(m)));
            assert!((0.0..=SHADOW_BLUR_MAX).contains(&s.shadow.blur));
            assert!((0.0..=1.0).contains(&s.shadow.opacity));
        }
    }

    #[test]
    fn presets_differ() {
        let all: Vec<Style> = StylePreset::ALL
            .iter()
            .map(|p| Style::from_preset(*p))
            .collect();
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                assert_ne!(all[i], all[j], "Vorlagen {i} und {j} sind gleich");
            }
        }
        assert_eq!(Style::default(), Style::from_preset(StylePreset::Clean));
    }

    #[test]
    fn linked_values_win() {
        let mut s = Style {
            gap_x: 2.0,
            gap_y: 5.0,
            ..Style::default()
        };
        assert_eq!(s.gap_l(), (0.02, 0.02));
        s.gap_linked = false;
        assert_eq!(s.gap_l(), (0.02, 0.05));

        s.margin = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(s.margins_l(), [0.01; 4]);
        s.margin_linked = false;
        assert_eq!(s.margins_l(), [0.01, 0.02, 0.03, 0.04]);
    }

    #[test]
    fn square_corners_have_no_radius() {
        let mut s = Style {
            corner_radius: 4.0,
            ..Style::default()
        };
        assert_eq!(s.base_radius_l(), 0.0);
        s.corners = CornerStyle::Rounded;
        assert_eq!(s.base_radius_l(), 0.04);
    }

    #[test]
    fn gradient_presets_are_distinct() {
        let g: Vec<Gradient> = GradientPreset::ALL.iter().map(|p| p.gradient()).collect();
        assert_ne!(g[0], g[1]);
        assert_ne!(g[1], g[2]);
        assert_eq!(ColorPreset::White.rgba(), Rgba::WHITE);
    }
}
