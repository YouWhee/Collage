//! Export-Auftrag: baut die Szene, rendert sie in voller Auflösung und schreibt die Datei.
//!
//! Läuft im Hintergrund-Thread der Anwendung. Originale werden nur gelesen. Geschrieben wird zuerst in
//! eine `.part`-Datei, die nach Erfolg umbenannt wird, damit nie eine halbe Datei zurückbleibt.

use std::path::PathBuf;

use collage_core::{Placement, Ratio, Style, TextItem};
use collage_layout::NRect;
use collage_render::{build, SceneImageInput, SceneInput};

use crate::encode::encode;
use crate::error::ExportError;
use crate::raster::Bitmap;
use crate::render::{render_scene, RenderHooks};
use crate::settings::{overwrites_source, partial_path, ExportSettings};
use crate::text::TextEngine;

/// Ein Bild des Exports.
#[derive(Debug, Clone)]
pub struct JobImage {
    pub path: PathBuf,
    /// Abmessungen nach EXIF-Ausrichtung; (0, 0), wenn das Bild nicht geladen werden konnte.
    pub size: (u32, u32),
    pub placement: Placement,
    pub border: Option<f32>,
    pub radius: Option<f32>,
}

/// Alles, was der Export vom Projekt braucht (eine Momentaufnahme).
#[derive(Debug, Clone)]
pub struct ExportJob {
    pub ratio: Ratio,
    pub style: Style,
    pub cells: Vec<NRect>,
    pub images: Vec<JobImage>,
    pub texts: Vec<TextItem>,
    pub background_image: Option<PathBuf>,
    /// Bytes der Standardschrift der Anwendung, für Texte ohne gewählte Schrift.
    pub default_font: Option<Vec<u8>>,
}

/// Ergebnis eines erfolgreichen Exports.
#[derive(Debug, Clone)]
pub struct ExportReport {
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    /// Indizes der Bilder, die nicht gezeichnet werden konnten.
    pub skipped: Vec<usize>,
    /// Schriftdateien, die nicht geladen werden konnten (der Text nutzt dann die Standardschrift).
    pub missing_fonts: Vec<String>,
}

/// Führt den Export aus. `progress(anteil)` wird regelmäßig aufgerufen; gibt es `false` zurück,
/// wird mit [`ExportError::Cancelled`] abgebrochen.
pub fn run_export(
    job: &ExportJob,
    settings: &ExportSettings,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<ExportReport, ExportError> {
    settings.validate().map_err(ExportError::Invalid)?;
    let sources = job
        .images
        .iter()
        .map(|i| &i.path)
        .chain(job.background_image.iter());
    if overwrites_source(&settings.output, sources) {
        return Err(ExportError::OverwritesSource);
    }

    let (width, height) = job.ratio.output_size(settings.long_edge);
    let inputs: Vec<SceneImageInput> = job
        .images
        .iter()
        .map(|i| SceneImageInput {
            size: i.size,
            placement: i.placement,
            border: i.border,
            radius: i.radius,
        })
        .collect();
    let scene = build(&SceneInput {
        canvas: job.ratio,
        style: &job.style,
        cells: &job.cells,
        images: &inputs,
        texts: &job.texts,
    });

    let background = match (&job.style.background, &job.background_image) {
        (collage_core::Background::Image, Some(path)) => load_bitmap(path, width.max(height)),
        _ => None,
    };

    let mut engine = TextEngine::new(job.default_font.clone());
    let mut cancelled = false;
    let rendered = {
        let mut load_image = |index: usize, needed: u32| {
            let path = &job.images.get(index)?.path;
            load_bitmap(path, needed)
        };
        let mut draw_text =
            |canvas: &mut crate::raster::Canvas, text: &collage_render::SceneText, scale: f32| {
                engine.draw(canvas, text, scale)
            };
        let mut report = |fraction: f32| {
            let keep_going = progress(fraction);
            cancelled |= !keep_going;
            keep_going
        };
        let mut hooks = RenderHooks {
            load_image: &mut load_image,
            draw_text: &mut draw_text,
            progress: &mut report,
        };
        render_scene(&scene, width, height, background, &mut hooks)
    };
    let Some(rendered) = rendered else {
        return Err(ExportError::Cancelled);
    };
    if cancelled {
        return Err(ExportError::Cancelled);
    }

    let skipped = rendered.skipped;
    let bytes = encode(rendered.canvas, settings)?;
    if !progress(0.98) {
        return Err(ExportError::Cancelled);
    }

    let partial = partial_path(&settings.output);
    if let Err(e) = std::fs::write(&partial, &bytes) {
        let _ = std::fs::remove_file(&partial);
        return Err(e.into());
    }
    if let Err(e) = std::fs::rename(&partial, &settings.output) {
        let _ = std::fs::remove_file(&partial);
        return Err(e.into());
    }
    progress(1.0);

    Ok(ExportReport {
        output: settings.output.clone(),
        width,
        height,
        bytes: bytes.len() as u64,
        skipped,
        missing_fonts: engine.missing,
    })
}

/// Lädt ein Bild (korrekt ausgerichtet) und verkleinert es auf höchstens `needed` Pixel an der langen
/// Kante, wenn es größer ist. Kleinere Bilder bleiben unverändert.
fn load_bitmap(path: &std::path::Path, needed: u32) -> Option<Bitmap> {
    let edge = needed.clamp(16, 30_000);
    let thumb = collage_imaging::load_preview(path, edge).ok()?;
    Some(Bitmap {
        width: thumb.width as u32,
        height: thumb.height as u32,
        rgba: thumb.rgba,
    })
}
