//! `collage-render`: Szene und Geometrie der Collage.
//!
//! Dieses Crate berechnet aus Format, Layout und Gestaltung eine [`Scene`]. Sie enthält alle Flächen,
//! Rahmen, Schatten, Bildlagen und Texte in Vielfachen der langen Kante. Die Vorschau (egui) zeichnet
//! die Szene direkt; der Export (Phase 5) rendert dieselbe Szene in voller Auflösung.
//!
//! Reine Mathematik, keine externen Abhängigkeiten.

pub mod fit;
pub mod geom;
pub mod scene;

pub use fit::{aspect_of, clamp_offset_fraction, resolve, ImageXform};
pub use geom::{
    clip_convex, gradient_corner_params, polygon_area, ring_triangles, rotate,
    rounded_rect_polygon, P,
};
pub use scene::{
    build, canvas_size, layout_area, Scene, SceneImage, SceneImageInput, SceneInput, SceneText,
    ShadowSpec,
};
