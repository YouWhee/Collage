//! Fotoordner: Liste der Bilder eines Ordners mit Vorschaubildern, die bei Bedarf im Hintergrund
//! geladen werden. Der Ordner wird gemerkt (siehe `config`) und steht in jedem Projekt wieder bereit.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use collage_imaging::{is_supported_path, load_preview, Thumbnail};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

/// Kantenlänge der Vorschaubilder in Pixeln.
pub const FOLDER_THUMB_EDGE: u32 = 160;
/// Obergrenze der angezeigten Dateien, damit riesige Ordner die Oberfläche nicht ausbremsen.
pub const MAX_FILES: usize = 5000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderProblem {
    /// Der Ordner existiert nicht mehr (z. B. Datenträger nicht eingebunden).
    Missing,
    /// Der Ordner kann nicht gelesen werden.
    Unreadable(String),
}

struct ThumbMessage {
    generation: u64,
    index: usize,
    result: Result<Thumbnail, String>,
}

pub struct FolderState {
    pub path: Option<PathBuf>,
    pub files: Vec<PathBuf>,
    pub problem: Option<FolderProblem>,
    /// `true`, wenn es mehr als [`MAX_FILES`] Bilder gibt.
    pub truncated: bool,
    textures: HashMap<usize, TextureHandle>,
    requested: HashSet<usize>,
    failed: HashSet<usize>,
    /// Wird bei jedem (neuen) Einlesen erhöht, damit späte Ergebnisse alter Ordner verworfen werden.
    generation: u64,
    pool: rayon::ThreadPool,
    tx: Sender<ThumbMessage>,
    rx: Receiver<ThumbMessage>,
}

impl FolderState {
    pub fn new() -> Self {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .thread_name(|i| format!("folder-{i}"))
            .build()
            .expect("Thread-Pool für den Fotoordner konnte nicht erstellt werden");
        let (tx, rx) = mpsc::channel();
        Self {
            path: None,
            files: Vec::new(),
            problem: None,
            truncated: false,
            textures: HashMap::new(),
            requested: HashSet::new(),
            failed: HashSet::new(),
            generation: 0,
            pool,
            tx,
            rx,
        }
    }

    /// Wählt `path` als Ordner und liest ihn ein.
    pub fn open(&mut self, path: PathBuf) {
        self.path = Some(path);
        self.rescan();
    }

    /// Liest den aktuellen Ordner neu ein (neue oder gelöschte Dateien).
    pub fn rescan(&mut self) {
        self.generation += 1;
        self.textures.clear();
        self.requested.clear();
        self.failed.clear();
        self.files.clear();
        self.problem = None;
        self.truncated = false;
        let Some(path) = self.path.clone() else {
            return;
        };
        if !path.is_dir() {
            self.problem = Some(FolderProblem::Missing);
            return;
        }
        match list_images(&path) {
            Ok((files, truncated)) => {
                self.files = files;
                self.truncated = truncated;
            }
            Err(error) => self.problem = Some(FolderProblem::Unreadable(error.to_string())),
        }
    }

    pub fn texture(&self, index: usize) -> Option<&TextureHandle> {
        self.textures.get(&index)
    }

    pub fn is_failed(&self, index: usize) -> bool {
        self.failed.contains(&index)
    }

    /// Fordert das Vorschaubild an, falls noch nicht geschehen.
    pub fn request(&mut self, ctx: &egui::Context, index: usize) {
        let Some(path) = self.files.get(index).cloned() else {
            return;
        };
        if !self.requested.insert(index) {
            return;
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let generation = self.generation;
        self.pool.spawn(move || {
            let result = load_preview(&path, FOLDER_THUMB_EDGE).map_err(|e| e.to_string());
            let _ = tx.send(ThumbMessage {
                generation,
                index,
                result,
            });
            ctx.request_repaint();
        });
    }

    /// Übernimmt fertige Vorschaubilder.
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.rx.try_recv() {
            if message.generation != self.generation {
                continue;
            }
            match message.result {
                Ok(thumb) => {
                    let color = ColorImage::from_rgba_unmultiplied(
                        [thumb.width, thumb.height],
                        &thumb.rgba,
                    );
                    let texture = ctx.load_texture(
                        format!("folder-{}-{}", message.generation, message.index),
                        color,
                        TextureOptions::LINEAR,
                    );
                    self.textures.insert(message.index, texture);
                }
                Err(_) => {
                    self.failed.insert(message.index);
                }
            }
        }
    }
}

impl Default for FolderState {
    fn default() -> Self {
        Self::new()
    }
}

/// Unterstützte Bilddateien direkt in `dir` (ohne Unterordner), nach Dateiname sortiert.
/// Der zweite Wert zeigt an, dass auf [`MAX_FILES`] gekürzt wurde.
pub fn list_images(dir: &Path) -> std::io::Result<(Vec<PathBuf>, bool)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_supported_path(path))
        .collect();
    files.sort_by_cached_key(|path| {
        path.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    let truncated = files.len() > MAX_FILES;
    files.truncate(MAX_FILES);
    Ok((files, truncated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_supported_images_sorted_without_subfolders() {
        let dir = std::env::temp_dir().join(format!("collage-folder-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("unter.jpg")).unwrap();
        for name in ["b.JPG", "A.png", "notiz.txt", "c.webp"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let (files, truncated) = list_images(&dir).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["A.png", "b.JPG", "c.webp"]);
        assert!(!truncated);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_folder_is_reported() {
        let mut state = FolderState::new();
        state.open(PathBuf::from("/gibt/es/nicht/collage"));
        assert_eq!(state.problem, Some(FolderProblem::Missing));
        assert!(state.files.is_empty());
        // Der Pfad bleibt erhalten, damit der Ordner nach dem Einbinden wieder nutzbar ist.
        assert!(state.path.is_some());
    }
}
