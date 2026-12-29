//! Export-Zustand der Anwendung: Einstellungen, laufender Auftrag im Hintergrund-Thread, Ergebnis.
//!
//! Der Export arbeitet mit einer Momentaufnahme des Projekts (`ExportJob`). Während er läuft, kann
//! weiter bearbeitet werden, ohne dass sich die Datei ändert.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use collage_core::Key;
use collage_export::{
    run_export, with_extension, ExportError, ExportJob, ExportReport, ExportSettings, Format,
    JobImage,
};
use eframe::egui;

use crate::app::CollageApp;

/// Ergebnis des letzten Exports für die Anzeige im Dialog.
pub enum Outcome {
    Done {
        path: PathBuf,
        width: u32,
        height: u32,
        bytes: u64,
        skipped: usize,
        missing_fonts: usize,
    },
    Cancelled,
    OverwriteRefused,
    Failed(String),
}

enum Message {
    Progress(f32),
    Finished(Result<ExportReport, ExportError>),
}

struct Running {
    rx: Receiver<Message>,
    cancel: Arc<AtomicBool>,
}

pub struct ExportState {
    pub open: bool,
    pub format: Format,
    pub long_edge: u32,
    pub dpi: u32,
    pub quality: u8,
    pub progress: f32,
    pub outcome: Option<Outcome>,
    /// Ordner des letzten Exports, damit der Speichern-Dialog dort startet.
    last_dir: Option<PathBuf>,
    running: Option<Running>,
    save_rx: Option<Receiver<PathBuf>>,
}

impl ExportState {
    pub fn new() -> Self {
        Self {
            open: false,
            format: Format::Png,
            long_edge: 3000,
            dpi: 300,
            quality: 92,
            progress: 0.0,
            outcome: None,
            last_dir: None,
            running: None,
            save_rx: None,
        }
    }

    /// Läuft ein Export oder ist der Speichern-Dialog offen?
    pub fn busy(&self) -> bool {
        self.running.is_some() || self.save_rx.is_some()
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn request_cancel(&self) {
        if let Some(running) = &self.running {
            running.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn settings(&self, output: PathBuf) -> ExportSettings {
        ExportSettings {
            format: self.format,
            long_edge: self.long_edge,
            dpi: self.dpi as f32,
            jpeg_quality: self.quality,
            output,
        }
    }
}

impl Default for ExportState {
    fn default() -> Self {
        Self::new()
    }
}

/// Bytes der in egui eingebetteten Standardschrift (für Texte ohne gewählte Schrift).
fn default_font_bytes() -> Option<Vec<u8>> {
    let defs = egui::FontDefinitions::default();
    let name = defs
        .families
        .get(&egui::FontFamily::Proportional)?
        .first()?;
    Some(defs.font_data.get(name)?.font.to_vec())
}

impl CollageApp {
    /// Kann exportiert werden? `Err` liefert den Text, der dem Benutzer den Grund nennt.
    pub fn export_blocker(&self) -> Option<Key> {
        if self.assets.is_empty() {
            return Some(Key::ExportNoImages);
        }
        if self.passport.active {
            // Nur das Passfoto muss bereit sein.
            let ready = self
                .passport_photo()
                .and_then(|i| self.assets.items().get(i))
                .is_some_and(|a| a.is_ready());
            return (!ready).then_some(Key::ExportStillLoading);
        }
        if self
            .assets
            .items()
            .iter()
            .any(|a| a.status == collage_core::AssetStatus::Loading)
        {
            return Some(Key::ExportStillLoading);
        }
        None
    }

    fn build_export_job(&self) -> ExportJob {
        if self.passport.active {
            if let Some(job) = self.passport_export_job() {
                return job;
            }
        }
        let images = self
            .assets
            .items()
            .iter()
            .map(|asset| {
                let own = self.design.override_of(asset.id);
                JobImage {
                    path: asset.path.clone(),
                    size: if asset.is_ready() {
                        (asset.width, asset.height)
                    } else {
                        (0, 0)
                    },
                    placement: self.design.placement(asset.id),
                    border: own.border_width,
                    radius: own.corner_radius,
                }
            })
            .collect();
        ExportJob {
            ratio: self.layout.ratio,
            style: self.design.style.clone(),
            cells: self.layout.cells.clone(),
            images,
            texts: self.design.texts.clone(),
            background_image: self.design.background_image.clone(),
            default_font: default_font_bytes(),
        }
    }

    pub fn open_export_dialog(&mut self) {
        self.export.open = true;
        self.sync_passport_export();
    }

    /// Im Ausweismodus ergibt sich die Pixelgröße aus Bogenmaß und DPI.
    pub fn sync_passport_export(&mut self) {
        if self.passport.active {
            let edge = self.passport.sheet.long_edge_px(self.export.dpi.max(1));
            self.export.long_edge =
                edge.clamp(collage_export::MIN_LONG_EDGE, collage_export::MAX_LONG_EDGE);
        }
    }

    /// Öffnet den Speichern-Dialog; nach der Auswahl startet der Export.
    pub fn choose_export_target(&mut self, ctx: &egui::Context) {
        if self.export.busy() || self.export_blocker().is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.export.save_rx = Some(rx);
        let ctx = ctx.clone();
        let format = self.export.format;
        let title = collage_core::tr(self.lang, Key::ExportSaveTitle);
        let dir = self.export.last_dir.clone();
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .set_title(title)
                .set_file_name(format!("collage.{}", format.extension()))
                .add_filter(format.extension().to_uppercase(), &[format.extension()]);
            if let Some(dir) = dir {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.save_file() {
                let _ = tx.send(path);
            }
            drop(tx);
            ctx.request_repaint();
        });
    }

    fn start_export(&mut self, ctx: &egui::Context, chosen: PathBuf) {
        let output = with_extension(&chosen, self.export.format);
        self.export.last_dir = output.parent().map(|p| p.to_path_buf());
        let settings = self.export.settings(output);
        let job = self.build_export_job();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        self.export.running = Some(Running {
            rx,
            cancel: cancel.clone(),
        });
        self.export.progress = 0.0;
        self.export.outcome = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = {
                let tx = tx.clone();
                let ctx = ctx.clone();
                run_export(&job, &settings, &mut |fraction| {
                    let _ = tx.send(Message::Progress(fraction));
                    ctx.request_repaint();
                    !cancel.load(Ordering::Relaxed)
                })
            };
            let _ = tx.send(Message::Finished(result));
            ctx.request_repaint();
        });
    }

    /// Nimmt Meldungen des Export-Threads und des Speichern-Dialogs entgegen.
    pub fn poll_export(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.export.save_rx {
            match rx.try_recv() {
                Ok(path) => {
                    self.export.save_rx = None;
                    self.start_export(ctx, path);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.export.save_rx = None,
            }
        }

        let mut finished = None;
        if let Some(running) = &self.export.running {
            loop {
                match running.rx.try_recv() {
                    Ok(Message::Progress(f)) => self.export.progress = f.clamp(0.0, 1.0),
                    Ok(Message::Finished(result)) => {
                        finished = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finished = Some(Err(ExportError::Encode(
                            "export thread ended unexpectedly".to_owned(),
                        )));
                        break;
                    }
                }
            }
        }
        if let Some(result) = finished {
            self.export.running = None;
            self.export.outcome = Some(match result {
                Ok(report) => Outcome::Done {
                    path: report.output,
                    width: report.width,
                    height: report.height,
                    bytes: report.bytes,
                    skipped: report.skipped.len(),
                    missing_fonts: report.missing_fonts.len(),
                },
                Err(ExportError::Cancelled) => Outcome::Cancelled,
                Err(ExportError::OverwritesSource) => Outcome::OverwriteRefused,
                Err(other) => Outcome::Failed(other.to_string()),
            });
        }
    }
}
