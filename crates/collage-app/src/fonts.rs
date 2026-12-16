//! Systemschriften für die Textelemente der Collage.
//!
//! Es werden nur die auf dem Rechner vorhandenen Schriften verwendet, nichts wird installiert.
//! Beim Start werden die Schriftverzeichnisse nur aufgelistet (schnell). Eine Schriftdatei wird erst
//! geladen, wenn der Benutzer sie für einen Text auswählt.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

pub struct FontEntry {
    /// Anzeigename, abgeleitet vom Dateinamen (`DejaVuSans-Bold.ttf` wird `DejaVuSans Bold`).
    pub display: String,
    pub path: String,
}

pub struct FontCatalog {
    pub entries: Vec<FontEntry>,
    defs: FontDefinitions,
    /// Pfad der Schrift -> Bildnummer, in der sie an egui übergeben wurde (`u64::MAX` = unbrauchbar).
    loaded: HashMap<String, u64>,
}

/// Schriftschnitte, die in der Auswahl ausgeblendet werden, damit die Liste überschaubar bleibt.
const HIDDEN_STYLES: [&str; 14] = [
    "italic",
    "oblique",
    "thin",
    "light",
    "medium",
    "semi",
    "extra",
    "black",
    "heavy",
    "hairline",
    "condensed",
    "narrow",
    "variable",
    "demi",
];

const MAX_DEPTH: usize = 6;

impl FontCatalog {
    pub fn scan() -> Self {
        let mut roots: Vec<PathBuf> = vec![
            PathBuf::from("/usr/share/fonts"),
            PathBuf::from("/usr/local/share/fonts"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            roots.push(home.join(".fonts"));
            roots.push(home.join(".local/share/fonts"));
        }

        let mut entries = Vec::new();
        for root in &roots {
            scan_dir(root, 0, &mut entries);
        }
        entries.sort_by_key(|e| e.display.to_lowercase());
        entries.dedup_by(|a, b| a.display == b.display);

        Self {
            entries,
            defs: FontDefinitions::default(),
            loaded: HashMap::new(),
        }
    }

    /// Anzeigename zu einem Schriftpfad.
    pub fn display_name(&self, path: &str) -> String {
        self.entries
            .iter()
            .find(|e| e.path == path)
            .map(|e| e.display.clone())
            .unwrap_or_else(|| display_from_path(Path::new(path)))
    }

    /// Schriftfamilie für `path`, sofern sie bereits in egui verfügbar ist.
    /// egui übernimmt neue Schriften erst im folgenden Bild, daher `frame > geladen`.
    pub fn family(&self, path: &str, frame: u64) -> Option<FontFamily> {
        let loaded_at = *self.loaded.get(path)?;
        (frame > loaded_at).then(|| FontFamily::Name(family_key(path).into()))
    }

    /// Lädt die Schrift, falls noch nicht geschehen. Unbrauchbare Dateien werden gemerkt und nicht
    /// erneut versucht.
    pub fn ensure_loaded(&mut self, ctx: &egui::Context, path: &str, frame: u64) {
        if self.loaded.contains_key(path) {
            return;
        }
        let bytes = match std::fs::read(path) {
            // Vor der Übergabe prüfen: egui bricht bei einer defekten Schrift ab.
            Ok(bytes) if looks_like_font(&bytes) => bytes,
            _ => {
                self.loaded.insert(path.to_owned(), u64::MAX);
                return;
            }
        };
        let key = family_key(path);
        self.defs
            .font_data
            .insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
        // Danach folgen die Standardschriften, damit fehlende Zeichen nicht leer bleiben.
        let mut chain = vec![key.clone()];
        chain.extend(
            self.defs
                .families
                .get(&FontFamily::Proportional)
                .cloned()
                .unwrap_or_default(),
        );
        self.defs
            .families
            .insert(FontFamily::Name(key.as_str().into()), chain);
        ctx.set_fonts(self.defs.clone());
        self.loaded.insert(path.to_owned(), frame);
    }
}

/// Einfache Prüfung der Dateikennung (TrueType, OpenType/CFF). Sammlungen (.ttc) werden abgelehnt.
fn looks_like_font(bytes: &[u8]) -> bool {
    matches!(
        bytes.get(..4),
        Some([0, 1, 0, 0]) | Some(b"OTTO") | Some(b"true")
    )
}

fn family_key(path: &str) -> String {
    format!("sys:{path}")
}

fn display_from_path(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().replace(['-', '_'], " "))
        .unwrap_or_default()
}

fn scan_dir(dir: &Path, depth: usize, out: &mut Vec<FontEntry>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir(&path, depth + 1, out);
            continue;
        }
        let is_font = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf"))
            .unwrap_or(false);
        if !is_font {
            continue;
        }
        let display = display_from_path(&path);
        if display.is_empty() || is_hidden_style(&display) {
            continue;
        }
        out.push(FontEntry {
            display,
            path: path.to_string_lossy().into_owned(),
        });
    }
}

fn is_hidden_style(display: &str) -> bool {
    let lower = display.to_lowercase();
    HIDDEN_STYLES.iter().any(|style| lower.contains(style))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names_from_file_names() {
        assert_eq!(
            display_from_path(Path::new("/x/DejaVuSans-Bold.ttf")),
            "DejaVuSans Bold"
        );
        assert_eq!(
            display_from_path(Path::new("Liberation_Serif.otf")),
            "Liberation Serif"
        );
    }

    #[test]
    fn font_magic_numbers() {
        assert!(looks_like_font(&[0, 1, 0, 0, 9]));
        assert!(looks_like_font(b"OTTO...."));
        assert!(!looks_like_font(b"ttcf...."));
        assert!(!looks_like_font(b"ab"));
    }

    #[test]
    fn hidden_styles_are_filtered() {
        assert!(is_hidden_style("Roboto Light Italic"));
        assert!(is_hidden_style("NotoSans Condensed"));
        assert!(!is_hidden_style("DejaVuSans Bold"));
        assert!(!is_hidden_style("Ubuntu Regular"));
    }

    #[test]
    fn family_is_unavailable_until_the_next_frame() {
        let mut catalog = FontCatalog {
            entries: Vec::new(),
            defs: FontDefinitions::default(),
            loaded: HashMap::new(),
        };
        assert!(catalog.family("/a.ttf", 5).is_none());
        catalog.loaded.insert("/a.ttf".into(), 5);
        assert!(catalog.family("/a.ttf", 5).is_none());
        assert!(catalog.family("/a.ttf", 6).is_some());
        // Unbrauchbare Schriften werden nie angeboten.
        catalog.loaded.insert("/kaputt.ttf".into(), u64::MAX);
        assert!(catalog.family("/kaputt.ttf", u64::MAX - 1).is_none());
    }
}
