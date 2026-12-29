//! `collage-project`: Projektdatei (`.collage`), Rückgängig/Wiederholen und Autosave.
//!
//! Die Projektdatei ist ein einfacher, lesbarer Text (`schlüssel = wert`, Abschnitte in `[eckigen
//! Klammern]`). Bilder werden nur als Pfad gespeichert, nie eingebettet: absolut und zusätzlich relativ
//! zur Projektdatei. Unbekannte Schlüssel werden ignoriert, fehlende bekommen Standardwerte, und alle
//! Werte werden auf gültige Bereiche begrenzt, damit auch eine von Hand veränderte oder beschädigte
//! Datei die Anwendung nicht zum Absturz bringt.

mod codec;
mod history;
mod paths;

use std::fmt;
use std::path::{Path, PathBuf};

use collage_core::{Placement, Ratio, Style, TextItem};
use collage_layout::{LayoutKind, NRect};

pub use history::History;
pub use paths::{relative_path, resolve};

/// Aktuelle Version des Dateiformats.
pub const FORMAT_VERSION: u32 = 1;
/// Dateiendung der Projekte.
pub const EXTENSION: &str = "collage";
/// Größere Dateien werden nicht gelesen (ein Projekt ist nur wenige Kilobyte groß).
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Ein Bild im Projekt mit seinen Einzelwerten.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectImage {
    pub path: PathBuf,
    pub placement: Placement,
    pub border_width: Option<f32>,
    pub corner_radius: Option<f32>,
}

impl ProjectImage {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            placement: Placement::default(),
            border_width: None,
            corner_radius: None,
        }
    }
}

/// Alles, was ein Projekt ausmacht. Gleichheit (`==`) dient auch der Erkennung ungespeicherter
/// Änderungen.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub ratio: Ratio,
    pub layout: LayoutKind,
    pub seed: u64,
    /// Von Hand angepasste Aufteilung (Zelle `i` gehört zu Bild `i`); `None` = Layout unverändert.
    pub cells: Option<Vec<NRect>>,
    pub style: Style,
    pub texts: Vec<TextItem>,
    pub background_image: Option<PathBuf>,
    pub images: Vec<ProjectImage>,
    /// Ausweismodus: Bogen und Passbildformat; `None` = normale Collage.
    pub passport: Option<collage_core::PassportSheet>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            ratio: Ratio::new(3, 2).expect("3:2 ist gültig"),
            layout: LayoutKind::Grid,
            seed: 0,
            cells: None,
            style: Style::default(),
            texts: Vec::new(),
            background_image: None,
            images: Vec::new(),
            passport: None,
        }
    }
}

/// Fehler beim Lesen oder Schreiben eines Projekts (technische, englische Texte).
#[derive(Debug)]
pub enum ProjectError {
    Io(std::io::Error),
    /// Die Datei ist kein Collage-Projekt.
    NotAProject,
    /// Die Datei stammt aus einer neueren Programmversion.
    TooNew(u32),
    /// Zu große Datei.
    TooLarge(u64),
    /// Ungültiger Wert in Zeile `line`.
    Syntax {
        line: usize,
        message: String,
    },
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectError::Io(e) => write!(f, "cannot access file: {e}"),
            ProjectError::NotAProject => write!(f, "not a collage project file"),
            ProjectError::TooNew(v) => {
                write!(f, "project was saved by a newer version (format {v})")
            }
            ProjectError::TooLarge(n) => write!(f, "file is too large ({n} bytes)"),
            ProjectError::Syntax { line, message } => write!(f, "line {line}: {message}"),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<std::io::Error> for ProjectError {
    fn from(e: std::io::Error) -> Self {
        ProjectError::Io(e)
    }
}

/// Wandelt das Projekt in Text um. Mit `base` (Ordner der Projektdatei) werden zusätzlich relative
/// Bildpfade geschrieben.
pub fn to_text(project: &Project, base: Option<&Path>) -> String {
    codec::write(project, base)
}

/// Liest ein Projekt aus Text. Mit `base` werden Bildpfade, deren absolute Datei fehlt, über den
/// relativen Pfad gesucht.
pub fn from_text(text: &str, base: Option<&Path>) -> Result<Project, ProjectError> {
    codec::read(text, base)
}

/// Speichert das Projekt atomar (erst `.part`, dann umbenennen).
pub fn save(project: &Project, path: &Path) -> Result<(), ProjectError> {
    let base = path.parent().and_then(|p| std::fs::canonicalize(p).ok());
    let text = to_text(project, base.as_deref());
    write_atomic(path, text.as_bytes())?;
    Ok(())
}

/// Lädt ein Projekt.
pub fn load(path: &Path) -> Result<Project, ProjectError> {
    let size = std::fs::metadata(path)?.len();
    if size > MAX_FILE_BYTES {
        return Err(ProjectError::TooLarge(size));
    }
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8(bytes).map_err(|_| ProjectError::NotAProject)?;
    let base = path.parent().and_then(|p| std::fs::canonicalize(p).ok());
    from_text(&text, base.as_deref())
}

/// Schreibt Daten atomar: in `<name>.part`, danach umbenennen. Bei einem Fehler bleibt keine halbe
/// Datei zurück.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    let partial = path.with_file_name(name);
    if let Err(e) = std::fs::write(&partial, bytes) {
        let _ = std::fs::remove_file(&partial);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&partial, path) {
        let _ = std::fs::remove_file(&partial);
        return Err(e);
    }
    Ok(())
}

// ---------------------------------------------------------------------------- Autosave

/// Ort der Autosave-Datei: `$XDG_DATA_HOME/collage/autosave.collage` bzw.
/// `~/.local/share/collage/autosave.collage`.
pub fn autosave_path() -> Option<PathBuf> {
    let data = match std::env::var_os("XDG_DATA_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(std::env::var_os("HOME")?).join(".local/share"),
    };
    Some(data.join("collage").join("autosave.collage"))
}

/// Schreibt den Autosave nach `path` (legt den Ordner an).
pub fn write_autosave(project: &Project, path: &Path) -> Result<(), ProjectError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_atomic(path, to_text(project, None).as_bytes())?;
    Ok(())
}

/// Entfernt die Autosave-Datei; ein Fehler ist unwichtig (Datei evtl. nicht vorhanden).
pub fn remove_autosave(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests;
