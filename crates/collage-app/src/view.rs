//! Ansicht der Arbeitsfläche (Zoom, Verschiebung) und laufende Maus-Aktionen.
//!
//! Dieses Modul kennt kein egui und ist deshalb eigenständig testbar.

pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 32.0;

/// Zoom und Verschiebung der Collage in der Arbeitsfläche. Zoom 1.0 passt die Collage ein.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewState {
    pub zoom: f32,
    /// Verschiebung der Collagenmitte gegenüber der Mitte der Arbeitsfläche in Bildschirmpunkten.
    pub pan: (f32, f32),
}

impl ViewState {
    pub fn new() -> Self {
        Self {
            zoom: 1.0,
            pan: (0.0, 0.0),
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Zoomt um `factor`, sodass der Punkt `about` (Bildschirmkoordinaten) an seiner Stelle bleibt.
    /// `center` ist die Mitte der Arbeitsfläche.
    pub fn zoom_by(&mut self, factor: f32, about: (f32, f32), center: (f32, f32)) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let new_zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        let f = new_zoom / self.zoom;
        let canvas_center = (center.0 + self.pan.0, center.1 + self.pan.1);
        let moved = (
            about.0 - (about.0 - canvas_center.0) * f,
            about.1 - (about.1 - canvas_center.1) * f,
        );
        self.pan = (moved.0 - center.0, moved.1 - center.1);
        self.zoom = new_zoom;
    }

    /// Zoom in Prozent für die Anzeige.
    pub fn percent(&self) -> u32 {
        (self.zoom * 100.0).round() as u32
    }
}

impl Default for ViewState {
    fn default() -> Self {
        Self::new()
    }
}

/// Aktion, die mit gedrückter Maustaste in der Arbeitsfläche läuft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    None,
    /// Bildausschnitt des Bildes mit diesem Index verschieben.
    Crop {
        index: usize,
    },
    /// Bild `from` auf die Fläche `over` ziehen, um die Positionen zu tauschen.
    Swap {
        from: usize,
        over: Option<usize>,
    },
    /// Text mit dieser ID verschieben; `raw` ist die ungefangene Position (Anteile der Collage).
    Text {
        id: u64,
        raw: (f32, f32),
    },
    /// Trennlinie zwischen Bildern verschieben (die Position wird laufend nachgeführt).
    Split {
        splitter: collage_layout::Splitter,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_about_the_center_keeps_pan() {
        let mut view = ViewState::new();
        view.zoom_by(2.0, (500.0, 300.0), (500.0, 300.0));
        assert_eq!(view.zoom, 2.0);
        assert_eq!(view.pan, (0.0, 0.0));
        assert_eq!(view.percent(), 200);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let mut view = ViewState {
            zoom: 1.5,
            pan: (40.0, -10.0),
        };
        let (center, about) = ((500.0, 300.0), (620.0, 250.0));
        // Punkt der Collage unter dem Zeiger, gemessen in Collagenkoordinaten (vor dem Zoom).
        let before = (
            (about.0 - (center.0 + view.pan.0)) / view.zoom,
            (about.1 - (center.1 + view.pan.1)) / view.zoom,
        );
        view.zoom_by(1.7, about, center);
        let after = (
            (about.0 - (center.0 + view.pan.0)) / view.zoom,
            (about.1 - (center.1 + view.pan.1)) / view.zoom,
        );
        assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3);
    }

    #[test]
    fn zoom_is_limited_and_ignores_garbage() {
        let mut view = ViewState::new();
        view.zoom_by(1000.0, (0.0, 0.0), (0.0, 0.0));
        assert_eq!(view.zoom, ZOOM_MAX);
        view.zoom_by(f32::NAN, (0.0, 0.0), (0.0, 0.0));
        view.zoom_by(-2.0, (0.0, 0.0), (0.0, 0.0));
        assert_eq!(view.zoom, ZOOM_MAX);
        view.zoom_by(1e-9, (0.0, 0.0), (0.0, 0.0));
        assert_eq!(view.zoom, ZOOM_MIN);
        view.reset();
        assert_eq!(view, ViewState::new());
    }
}
