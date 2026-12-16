//! Kodiert den fertigen Zeichenpuffer als PNG, JPEG, verlustfreies WebP oder PDF.
//!
//! Alle Pixel sind sRGB. PNG erhält die Chunks `sRGB` und `pHYs`, JPEG die DPI-Angabe (JFIF) und das
//! PDF die Seitengröße aus den DPI. JPEG und PDF kennen keine Transparenz: sie wird auf Weiß eingeebnet.

use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder};

use crate::error::ExportError;
use crate::pdf::build_pdf;
use crate::pngmeta::add_srgb_and_dpi;
use crate::raster::Canvas;
use crate::settings::{ExportSettings, Format};

/// Kodiert die Zeichenfläche. Der Puffer wird dabei verbraucht, um Speicher zu sparen.
pub fn encode(mut canvas: Canvas, settings: &ExportSettings) -> Result<Vec<u8>, ExportError> {
    match settings.format {
        Format::Png => encode_png(canvas, settings.dpi),
        Format::WebpLossless => encode_webp(canvas),
        Format::Jpeg => {
            canvas.flatten_on([255, 255, 255]);
            let (w, h) = (canvas.width, canvas.height);
            jpeg_bytes(canvas, settings.jpeg_quality, settings.dpi, w, h)
        }
        Format::Pdf => {
            canvas.flatten_on([255, 255, 255]);
            let (w, h) = (canvas.width, canvas.height);
            let jpeg = jpeg_bytes(canvas, settings.jpeg_quality, settings.dpi, w, h)?;
            Ok(build_pdf(&jpeg, w, h, settings.dpi))
        }
    }
}

fn is_opaque(canvas: &Canvas) -> bool {
    canvas.data.chunks_exact(4).all(|px| px[3] == 255)
}

/// Pixeldaten ohne Alphakanal (RGB), wenn nichts transparent ist; sonst RGBA.
fn pixels(canvas: Canvas) -> (Vec<u8>, ExtendedColorType) {
    if is_opaque(&canvas) {
        let mut rgb = Vec::with_capacity(canvas.data.len() / 4 * 3);
        for px in canvas.data.chunks_exact(4) {
            rgb.extend_from_slice(&px[..3]);
        }
        (rgb, ExtendedColorType::Rgb8)
    } else {
        (canvas.data, ExtendedColorType::Rgba8)
    }
}

fn encode_err(e: image::ImageError) -> ExportError {
    ExportError::Encode(e.to_string())
}

fn encode_png(canvas: Canvas, dpi: f32) -> Result<Vec<u8>, ExportError> {
    let (w, h) = (canvas.width, canvas.height);
    let (data, color) = pixels(canvas);
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Default, FilterType::Adaptive)
        .write_image(&data, w, h, color)
        .map_err(encode_err)?;
    drop(data);
    // Ungültige Eingabe kann nicht vorkommen; sollte es doch geschehen, bleibt das PNG ohne Zusatz.
    Ok(add_srgb_and_dpi(&out, dpi).unwrap_or(out))
}

fn encode_webp(canvas: Canvas) -> Result<Vec<u8>, ExportError> {
    let (w, h) = (canvas.width, canvas.height);
    let (data, color) = pixels(canvas);
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .write_image(&data, w, h, color)
        .map_err(encode_err)?;
    Ok(out)
}

/// `canvas` muss bereits auf Weiß eingeebnet sein.
fn jpeg_bytes(
    canvas: Canvas,
    quality: u8,
    dpi: f32,
    w: u32,
    h: u32,
) -> Result<Vec<u8>, ExportError> {
    let mut rgb = Vec::with_capacity(canvas.data.len() / 4 * 3);
    for px in canvas.data.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    drop(canvas);
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
    encoder.set_pixel_density(PixelDensity::dpi(dpi.round().clamp(1.0, 65_535.0) as u16));
    encoder
        .write_image(&rgb, w, h, ExtendedColorType::Rgb8)
        .map_err(encode_err)?;
    Ok(out)
}
