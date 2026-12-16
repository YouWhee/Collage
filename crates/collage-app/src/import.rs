//! Bildverarbeitung im Hintergrund: Bilder werden in einem begrenzten Thread-Pool dekodiert,
//! der GUI-Thread bekommt nur fertige Ergebnisse.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use collage_core::AssetId;
use collage_imaging::{import_image, load_preview, ImportedImage, Thumbnail};
use eframe::egui;

/// Maximale Kantenlänge der Thumbnails in Pixeln.
pub const THUMBNAIL_EDGE: u32 = 200;

/// Ergebnis eines Import-Auftrags.
pub struct ImportMessage {
    pub id: AssetId,
    /// Fehler werden als technischer Text weitergereicht.
    pub result: Result<ImportedImage, String>,
}

/// Ergebnis eines Vorschau-Auftrags (größerer Proxy eines Bildes).
pub struct PreviewMessage {
    pub id: AssetId,
    /// Angeforderte Stufe (maximale Kantenlänge).
    pub edge: u32,
    /// Datei, aus der der Proxy stammt; so erkennt die App veraltete Ergebnisse nach einem Austausch.
    pub path: PathBuf,
    pub result: Result<Thumbnail, String>,
}

pub struct ImportWorker {
    pool: rayon::ThreadPool,
    tx: Sender<ImportMessage>,
    rx: Receiver<ImportMessage>,
    preview_tx: Sender<PreviewMessage>,
    preview_rx: Receiver<PreviewMessage>,
}

impl ImportWorker {
    pub fn new() -> Self {
        // Begrenzt, damit mehrere große Bilder gleichzeitig nicht den Arbeitsspeicher sprengen.
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2)
            .clamp(1, 4);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("import-{i}"))
            .build()
            .expect("Thread-Pool für den Bildimport konnte nicht erstellt werden");
        let (tx, rx) = mpsc::channel();
        let (preview_tx, preview_rx) = mpsc::channel();
        Self {
            pool,
            tx,
            rx,
            preview_tx,
            preview_rx,
        }
    }

    /// Startet den Import einer Datei. Nach Abschluss wird die GUI zum Neuzeichnen aufgefordert.
    pub fn submit(&self, ctx: &egui::Context, id: AssetId, path: PathBuf) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.pool.spawn(move || {
            let result = import_image(&path, THUMBNAIL_EDGE).map_err(|e| e.to_string());
            let _ = tx.send(ImportMessage { id, result });
            ctx.request_repaint();
        });
    }

    /// Lädt einen Vorschau-Proxy mit höchstens `edge` Pixeln an der längeren Kante.
    pub fn submit_preview(&self, ctx: &egui::Context, id: AssetId, path: PathBuf, edge: u32) {
        let tx = self.preview_tx.clone();
        let ctx = ctx.clone();
        self.pool.spawn(move || {
            let result = load_preview(&path, edge).map_err(|e| e.to_string());
            let _ = tx.send(PreviewMessage {
                id,
                edge,
                path,
                result,
            });
            ctx.request_repaint();
        });
    }

    /// Holt ein fertiges Ergebnis ab, falls vorhanden (nicht blockierend).
    pub fn try_recv(&self) -> Option<ImportMessage> {
        self.rx.try_recv().ok()
    }

    pub fn try_recv_preview(&self) -> Option<PreviewMessage> {
        self.preview_rx.try_recv().ok()
    }
}
