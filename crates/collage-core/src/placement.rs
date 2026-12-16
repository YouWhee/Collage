//! Bildausschnitt innerhalb einer Collagenfläche.
//!
//! Bilder werden nie verzerrt: Es gibt nur einen gleichmäßigen Zoom, eine Drehung, Spiegelung und
//! eine Verschiebung. Die Geometrie dazu steht im Crate `collage-render`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitMode {
    /// Die Fläche wird vollständig gefüllt, überstehende Bildteile werden abgeschnitten (Crop).
    Fill,
    /// Das ganze Bild ist sichtbar, es können Ränder entstehen (Fit).
    Fit,
}

pub const ZOOM_MAX: f32 = 8.0;
pub const ZOOM_MIN_FIT: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub mode: FitMode,
    /// Zusätzlicher Zoom auf die Grundgröße des Modus (Fill: mindestens 1.0).
    pub zoom: f32,
    /// Verschiebung in Anteilen der Flächenbreite bzw. -höhe.
    pub offset_x: f32,
    pub offset_y: f32,
    /// Drehung im Uhrzeigersinn in Grad, -180 bis 180.
    pub rotation: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            mode: FitMode::Fill,
            zoom: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            rotation: 0.0,
            flip_h: false,
            flip_v: false,
        }
    }
}

impl Placement {
    pub fn is_default(&self) -> bool {
        *self == Placement::default()
    }

    pub fn zoom_min(&self) -> f32 {
        match self.mode {
            FitMode::Fill => 1.0,
            FitMode::Fit => ZOOM_MIN_FIT,
        }
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = if zoom.is_finite() { zoom } else { 1.0 }.clamp(self.zoom_min(), ZOOM_MAX);
    }

    pub fn set_mode(&mut self, mode: FitMode) {
        self.mode = mode;
        self.set_zoom(self.zoom);
    }

    /// Dreht um `degrees` und hält den Winkel im Bereich -180 bis 180.
    pub fn rotate_by(&mut self, degrees: f32) {
        self.set_rotation(self.rotation + degrees);
    }

    pub fn set_rotation(&mut self, degrees: f32) {
        let d = if degrees.is_finite() { degrees } else { 0.0 };
        let mut wrapped = (d + 180.0).rem_euclid(360.0) - 180.0;
        if wrapped <= -180.0 {
            wrapped = 180.0;
        }
        self.rotation = wrapped;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_default() {
        assert!(Placement::default().is_default());
        let p = Placement {
            flip_h: true,
            ..Placement::default()
        };
        assert!(!p.is_default());
    }

    #[test]
    fn zoom_is_limited_by_mode() {
        let mut p = Placement::default();
        p.set_zoom(0.5);
        assert_eq!(p.zoom, 1.0);
        p.set_zoom(100.0);
        assert_eq!(p.zoom, ZOOM_MAX);
        p.set_mode(FitMode::Fit);
        p.set_zoom(0.01);
        assert_eq!(p.zoom, ZOOM_MIN_FIT);
        p.set_zoom(f32::NAN);
        assert_eq!(p.zoom, 1.0);
        // Zurück zu Fill hebt zu kleine Werte an.
        p.set_zoom(0.5);
        p.set_mode(FitMode::Fill);
        assert_eq!(p.zoom, 1.0);
    }

    #[test]
    fn rotation_wraps() {
        let mut p = Placement::default();
        p.rotate_by(90.0);
        assert_eq!(p.rotation, 90.0);
        p.rotate_by(90.0);
        assert_eq!(p.rotation, 180.0);
        p.rotate_by(90.0);
        assert_eq!(p.rotation, -90.0);
        p.set_rotation(-180.0);
        assert_eq!(p.rotation, 180.0);
        p.set_rotation(450.0);
        assert_eq!(p.rotation, 90.0);
        p.set_rotation(f32::INFINITY);
        assert_eq!(p.rotation, 0.0);
    }
}
