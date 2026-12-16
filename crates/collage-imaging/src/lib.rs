//! `collage-imaging`: Import von Bilddateien.
//!
//! Die Originaldateien werden ausschließlich **gelesen**, nie verändert.
//!
//! [`import_image`] liefert Metadaten und ein kleines Thumbnail, [`load_preview`] größere
//! Vorschau-Proxys. Der Festplatten-Cache für Proxys folgt in Phase 6.

use std::io::Cursor;
use std::path::Path;

use image::{DynamicImage, ImageFormat, ImageReader};

/// Dateiendungen (klein geschrieben), die importiert werden dürfen.
pub const SUPPORTED_EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp"];

/// Fehler beim Import einer Bilddatei.
#[derive(Debug, thiserror::Error)]
pub enum ImagingError {
    #[error("cannot read file: {0}")]
    Io(#[from] std::io::Error),
    #[error("cannot decode image: {0}")]
    Decode(#[from] image::ImageError),
    #[error("unknown or unsupported image format")]
    UnsupportedFormat,
}

/// Thumbnail als RGBA8-Pixelpuffer (nicht vormultipliziert), bereits korrekt ausgerichtet.
#[derive(Debug, Clone)]
pub struct Thumbnail {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Ergebnis eines erfolgreichen Imports.
#[derive(Debug, Clone)]
pub struct ImportedImage {
    /// Breite nach Anwendung der EXIF-Ausrichtung.
    pub width: u32,
    /// Höhe nach Anwendung der EXIF-Ausrichtung.
    pub height: u32,
    pub format: String,
    pub file_size: u64,
    /// EXIF-Orientierung (1..=8).
    pub orientation: u8,
    pub thumbnail: Thumbnail,
}

/// Prüft anhand der Dateiendung, ob die Datei ein unterstütztes Bildformat sein könnte.
pub fn is_supported_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| SUPPORTED_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Liest, dekodiert und verkleinert ein Bild. `thumb_edge` ist die maximale Kantenlänge des Thumbnails.
///
/// Diese Funktion ist rechenintensiv und gehört in einen Worker-Thread.
pub fn import_image(path: &Path, thumb_edge: u32) -> Result<ImportedImage, ImagingError> {
    let bytes = std::fs::read(path)?;
    let file_size = bytes.len() as u64;

    let orientation = read_exif_orientation(&bytes);

    let reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
    let format = match reader.format() {
        Some(ImageFormat::Jpeg) => "JPEG",
        Some(ImageFormat::Png) => "PNG",
        Some(ImageFormat::WebP) => "WebP",
        Some(ImageFormat::Tiff) => "TIFF",
        Some(ImageFormat::Bmp) => "BMP",
        _ => return Err(ImagingError::UnsupportedFormat),
    };
    let decoded = reader.decode()?;

    let (width, height) = oriented_dimensions(decoded.width(), decoded.height(), orientation);

    // Erst verkleinern, dann drehen: spart Rechenzeit bei großen Bildern.
    let small = decoded.thumbnail(thumb_edge, thumb_edge);
    drop(decoded);
    let oriented = apply_orientation(small, orientation).to_rgba8();

    Ok(ImportedImage {
        width,
        height,
        format: format.to_string(),
        file_size,
        orientation,
        thumbnail: Thumbnail {
            width: oriented.width() as usize,
            height: oriented.height() as usize,
            rgba: oriented.into_raw(),
        },
    })
}

/// Lädt ein Bild als Vorschau-Proxy: korrekt ausgerichtet und auf höchstens `max_edge` Pixel
/// an der längeren Kante verkleinert. Kleinere Bilder werden nicht vergrößert.
///
/// Die Vorschau arbeitet mit diesen Proxys, der Export später mit der Originaldatei.
/// Diese Funktion ist rechenintensiv und gehört in einen Worker-Thread.
pub fn load_preview(path: &Path, max_edge: u32) -> Result<Thumbnail, ImagingError> {
    let bytes = std::fs::read(path)?;
    let orientation = read_exif_orientation(&bytes);
    let reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
    if reader.format().is_none() {
        return Err(ImagingError::UnsupportedFormat);
    }
    let decoded = reader.decode()?;
    drop(bytes);

    let scaled = if decoded.width().max(decoded.height()) > max_edge {
        decoded.thumbnail(max_edge, max_edge)
    } else {
        decoded
    };
    let oriented = apply_orientation(scaled, orientation).to_rgba8();
    Ok(Thumbnail {
        width: oriented.width() as usize,
        height: oriented.height() as usize,
        rgba: oriented.into_raw(),
    })
}

/// Liest die EXIF-Orientierung. Liefert 1 (unverändert), wenn keine gültige Angabe vorhanden ist.
fn read_exif_orientation(bytes: &[u8]) -> u8 {
    let Ok(exif) = exif::Reader::new().read_from_container(&mut Cursor::new(bytes)) else {
        return 1;
    };
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|field| field.value.get_uint(0))
        .filter(|v| (1..=8).contains(v))
        .map(|v| v as u8)
        .unwrap_or(1)
}

/// Abmessungen nach der EXIF-Ausrichtung (Werte 5..=8 vertauschen Breite und Höhe).
fn oriented_dimensions(width: u32, height: u32, orientation: u8) -> (u32, u32) {
    if (5..=8).contains(&orientation) {
        (height, width)
    } else {
        (width, height)
    }
}

/// Wendet die EXIF-Orientierung (1..=8) auf das Bild an.
fn apply_orientation(img: DynamicImage, orientation: u8) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};
    use std::path::PathBuf;

    fn temp_png(name: &str, w: u32, h: u32) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "collage-imaging-test-{}-{name}",
            std::process::id()
        ));
        RgbImage::from_pixel(w, h, Rgb([10, 20, 30]))
            .save_with_format(&path, ImageFormat::Png)
            .unwrap();
        path
    }

    #[test]
    fn supported_extensions_are_case_insensitive() {
        assert!(is_supported_path(Path::new("a/b/foto.JPG")));
        assert!(is_supported_path(Path::new("foto.tiff")));
        assert!(is_supported_path(Path::new("foto.WebP")));
        assert!(!is_supported_path(Path::new("dokument.pdf")));
        assert!(!is_supported_path(Path::new("ohne_endung")));
    }

    #[test]
    fn orientation_swaps_dimensions_for_5_to_8() {
        assert_eq!(oriented_dimensions(400, 200, 1), (400, 200));
        assert_eq!(oriented_dimensions(400, 200, 3), (400, 200));
        assert_eq!(oriented_dimensions(400, 200, 6), (200, 400));
        assert_eq!(oriented_dimensions(400, 200, 8), (200, 400));
    }

    #[test]
    fn apply_orientation_matches_dimensions() {
        for o in 1..=8u8 {
            let img = DynamicImage::ImageRgb8(RgbImage::new(4, 2));
            let out = apply_orientation(img, o);
            assert_eq!(
                (out.width(), out.height()),
                oriented_dimensions(4, 2, o),
                "orientation {o}"
            );
        }
    }

    #[test]
    fn imports_png_with_thumbnail() {
        let path = temp_png("import.png", 400, 200);
        let imported = import_image(&path, 100).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!((imported.width, imported.height), (400, 200));
        assert_eq!(imported.format, "PNG");
        assert_eq!(imported.orientation, 1);
        let t = &imported.thumbnail;
        assert!(t.width <= 100 && t.height <= 100);
        assert_eq!(t.rgba.len(), t.width * t.height * 4);
    }

    #[test]
    fn broken_file_is_an_error() {
        let path = std::env::temp_dir().join(format!(
            "collage-imaging-test-{}-broken.jpg",
            std::process::id()
        ));
        std::fs::write(&path, b"das ist kein bild").unwrap();
        let result = import_image(&path, 100);
        let preview = load_preview(&path, 100);
        std::fs::remove_file(&path).ok();
        assert!(result.is_err());
        assert!(preview.is_err());
    }

    #[test]
    fn preview_is_scaled_down_but_never_up() {
        let path = temp_png("preview.png", 400, 200);
        let big = load_preview(&path, 100).unwrap();
        let small = load_preview(&path, 1000).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!((big.width, big.height), (100, 50));
        assert_eq!(big.rgba.len(), big.width * big.height * 4);
        // Kleiner als die Grenze: Originalgröße bleibt.
        assert_eq!((small.width, small.height), (400, 200));
    }
}
