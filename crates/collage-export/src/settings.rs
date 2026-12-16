//! Einstellungen und Prüfungen für einen Export (ohne Abhängigkeiten, testbar).

use std::path::{Path, PathBuf};

/// Größte erlaubte Kantenlänge in Pixeln (RGBA-Puffer, daher begrenzt: 12000 x 8000 = ca. 380 MB).
pub const MAX_LONG_EDGE: u32 = 12_000;
pub const MIN_LONG_EDGE: u32 = 16;
pub const MAX_DPI: f32 = 2400.0;

/// Ausgabeformat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    /// Verlustfreies WebP (reines Rust).
    WebpLossless,
    Pdf,
}

impl Format {
    pub const ALL: [Format; 4] = [Format::Png, Format::Jpeg, Format::WebpLossless, Format::Pdf];

    pub fn extension(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpg",
            Format::WebpLossless => "webp",
            Format::Pdf => "pdf",
        }
    }

    /// Kann das Format Transparenz speichern?
    pub fn has_alpha(self) -> bool {
        matches!(self, Format::Png | Format::WebpLossless)
    }

    /// Hat das Format einen Qualitätsregler (JPEG-Qualität)?
    pub fn uses_quality(self) -> bool {
        matches!(self, Format::Jpeg | Format::Pdf)
    }
}

#[derive(Debug, Clone)]
pub struct ExportSettings {
    pub format: Format,
    /// Pixel an der **längeren** Kante.
    pub long_edge: u32,
    pub dpi: f32,
    /// JPEG-Qualität 1..=100 (JPEG und PDF).
    pub jpeg_quality: u8,
    pub output: PathBuf,
}

impl ExportSettings {
    /// Prüft die Werte. Der Fehlertext ist technisch (englisch).
    pub fn validate(&self) -> Result<(), String> {
        if !(MIN_LONG_EDGE..=MAX_LONG_EDGE).contains(&self.long_edge) {
            return Err(format!(
                "size must be between {MIN_LONG_EDGE} and {MAX_LONG_EDGE} px"
            ));
        }
        if !self.dpi.is_finite() || self.dpi < 1.0 || self.dpi > MAX_DPI {
            return Err(format!("dpi must be between 1 and {MAX_DPI}"));
        }
        if !(1..=100).contains(&self.jpeg_quality) {
            return Err("quality must be between 1 and 100".to_owned());
        }
        if self.output.file_name().is_none() {
            return Err("no output file name".to_owned());
        }
        Ok(())
    }
}

/// Geschätzter Arbeitsspeicher für den Zeichenpuffer in Megabyte (RGBA, 4 Byte je Pixel; der Encoder
/// braucht zusätzlich etwa nochmal so viel).
pub fn estimated_memory_mb(width: u32, height: u32) -> u64 {
    width as u64 * height as u64 * 4 / (1024 * 1024)
}

/// Druckgröße in Zentimetern bei `dpi`.
pub fn print_size_cm(width: u32, height: u32, dpi: f32) -> (f32, f32) {
    let dpi = dpi.max(1.0);
    (width as f32 / dpi * 2.54, height as f32 / dpi * 2.54)
}

/// Hängt die zum Format passende Endung an, wenn der Pfad keine passende hat.
/// `foto` wird zu `foto.png`, `foto.JPEG` bleibt bei JPEG erhalten.
pub fn with_extension(path: &Path, format: Format) -> PathBuf {
    let wanted = format.extension();
    let matches = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            let e = e.to_ascii_lowercase();
            e == wanted || (format == Format::Jpeg && e == "jpeg")
        })
        .unwrap_or(false);
    if matches {
        return path.to_path_buf();
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(wanted);
    path.with_file_name(name)
}

/// Dateiname für die Zwischendatei, die erst nach erfolgreichem Schreiben umbenannt wird.
pub fn partial_path(output: &Path) -> PathBuf {
    let mut name = output.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    output.with_file_name(name)
}

/// Ist `output` dieselbe Datei wie eine der Quelldateien? Originale dürfen nie überschrieben werden.
pub fn overwrites_source<'a>(
    output: &Path,
    sources: impl IntoIterator<Item = &'a PathBuf>,
) -> bool {
    let Some(target) = canonical_target(output) else {
        return false;
    };
    sources
        .into_iter()
        .any(|source| std::fs::canonicalize(source).is_ok_and(|s| s == target))
}

/// Kanonischer Pfad der Ausgabedatei, auch wenn sie noch nicht existiert (Ordner wird aufgelöst).
fn canonical_target(output: &Path) -> Option<PathBuf> {
    if let Ok(path) = std::fs::canonicalize(output) {
        return Some(path);
    }
    let name = output.file_name()?;
    let parent = match output.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    Some(std::fs::canonicalize(parent).ok()?.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> ExportSettings {
        ExportSettings {
            format: Format::Png,
            long_edge: 3000,
            dpi: 300.0,
            jpeg_quality: 90,
            output: PathBuf::from("/tmp/x.png"),
        }
    }

    #[test]
    fn valid_settings_pass() {
        assert!(valid().validate().is_ok());
    }

    #[test]
    fn invalid_values_are_rejected() {
        for bad in [
            ExportSettings {
                long_edge: 1,
                ..valid()
            },
            ExportSettings {
                long_edge: MAX_LONG_EDGE + 1,
                ..valid()
            },
            ExportSettings {
                dpi: 0.0,
                ..valid()
            },
            ExportSettings {
                dpi: f32::NAN,
                ..valid()
            },
            ExportSettings {
                dpi: 99_999.0,
                ..valid()
            },
            ExportSettings {
                jpeg_quality: 0,
                ..valid()
            },
            ExportSettings {
                jpeg_quality: 101,
                ..valid()
            },
            ExportSettings {
                output: PathBuf::from("/"),
                ..valid()
            },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn format_properties() {
        assert_eq!(Format::Jpeg.extension(), "jpg");
        assert!(Format::Png.has_alpha() && Format::WebpLossless.has_alpha());
        assert!(!Format::Jpeg.has_alpha() && !Format::Pdf.has_alpha());
        assert!(Format::Pdf.uses_quality() && !Format::Png.uses_quality());
        assert_eq!(Format::ALL.len(), 4);
    }

    #[test]
    fn partial_path_keeps_the_directory() {
        assert_eq!(
            partial_path(Path::new("/a/b/collage.png")),
            PathBuf::from("/a/b/collage.png.part")
        );
    }

    #[test]
    fn extensions_are_added_when_missing() {
        let p = |s: &str, f| with_extension(Path::new(s), f);
        assert_eq!(p("/a/foto", Format::Png), PathBuf::from("/a/foto.png"));
        assert_eq!(p("/a/foto.PNG", Format::Png), PathBuf::from("/a/foto.PNG"));
        assert_eq!(
            p("/a/foto.jpeg", Format::Jpeg),
            PathBuf::from("/a/foto.jpeg")
        );
        assert_eq!(
            p("/a/foto.png", Format::Pdf),
            PathBuf::from("/a/foto.png.pdf")
        );
        assert_eq!(
            p("/a/v1.2", Format::WebpLossless),
            PathBuf::from("/a/v1.2.webp")
        );
    }

    #[test]
    fn print_size() {
        let (w, h) = print_size_cm(3000, 2000, 300.0);
        assert!((w - 25.4).abs() < 0.01 && (h - 16.93).abs() < 0.01);
        assert!(print_size_cm(100, 100, 0.0).0.is_finite());
    }

    #[test]
    fn memory_estimate() {
        assert_eq!(estimated_memory_mb(12_000, 8_000), 366);
    }

    #[test]
    fn source_files_are_protected() {
        let dir = std::env::temp_dir().join(format!("collage-export-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("foto.png");
        std::fs::write(&source, b"x").unwrap();
        let other = dir.join("collage.png");
        let sources = vec![source.clone()];

        assert!(overwrites_source(&source, &sources));
        // Auch über einen Umweg im Pfad.
        assert!(overwrites_source(&dir.join(".").join("foto.png"), &sources));
        assert!(!overwrites_source(&other, &sources));
        // Ordner existiert nicht: kein Treffer, kein Absturz.
        assert!(!overwrites_source(
            Path::new("/nonexistent-dir-xyz/a.png"),
            &sources
        ));
        std::fs::remove_dir_all(&dir).ok();
    }
}
