//! `collage-export`: rendert die Collage in voller Auflösung und schreibt PNG, JPEG, verlustfreies
//! WebP oder PDF.
//!
//! Der Export zeichnet dieselbe [`collage_render::Scene`] wie die Vorschau, aber in Pixeln der
//! gewünschten Ausgabegröße und mit den Originaldateien. Die Originale werden nur gelesen.
//!
//! * `raster`: Software-Rasterizer mit Kantenglättung (nur Standardbibliothek)
//! * `render`: Szene in einen Pixelpuffer zeichnen
//! * `text`: Texte mit Systemschriften (`ab_glyph`)
//! * `encode`, `pdf`, `pngmeta`: Dateiformate, DPI und sRGB-Kennzeichnung
//! * `job`: kompletter Ablauf mit Fortschritt und Abbruch

pub mod encode;
pub mod error;
pub mod job;
pub mod pdf;
pub mod pngmeta;
pub mod raster;
pub mod render;
pub mod settings;
pub mod text;

pub use error::ExportError;
pub use job::{run_export, ExportJob, ExportReport, JobImage};
pub use settings::{
    estimated_memory_mb, print_size_cm, with_extension, ExportSettings, Format, MAX_DPI,
    MAX_LONG_EDGE, MIN_LONG_EDGE,
};
