//! Projekt speichern/öffnen, Rückgängig/Wiederholen, Autosave und Sicherheitsabfragen.
//!
//! Der Zustand der Collage wird als Momentaufnahme (`Project`) betrachtet. Aus dem Vergleich von
//! Momentaufnahmen ergeben sich ungespeicherte Änderungen („dirty“) und die Schritte des Verlaufs.
//! Änderungen werden zu einem Schritt zusammengefasst, sobald die Maus losgelassen und kurz nichts
//! mehr geändert wurde (so ist ein Regler-Zug oder eine Texteingabe ein Schritt).

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use collage_core::{tr, Asset, AssetList, Design, ImageOverride, Key, STANDARD_RATIOS};
use collage_project::{
    autosave_path, load, remove_autosave, save, write_autosave, History, Project, ProjectImage,
    EXTENSION,
};
use eframe::egui;

use crate::app::{CollageApp, DialogResult, Status, BACKGROUND_EDGE, BACKGROUND_ID};
use crate::view::Drag;

/// Pause ohne Änderung, nach der ein Verlaufsschritt abgeschlossen wird.
const SETTLE_SECONDS: f64 = 0.4;
/// Abstand der automatischen Sicherung.
const AUTOSAVE_SECONDS: f64 = 60.0;
/// Maximale Tiefe von Rückgängig.
const HISTORY_DEPTH: usize = 100;

/// Aktion, die erst nach der Sicherheitsabfrage („Ungespeicherte Änderungen“) ausgeführt wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Quit,
    New,
    Open,
}

pub struct ProjectState {
    /// Datei des Projekts; `None` = noch nicht gespeichert.
    pub path: Option<PathBuf>,
    /// Zustand beim letzten Speichern/Öffnen.
    saved: Project,
    /// Zustand beim letzten abgeschlossenen Verlaufsschritt.
    committed: Project,
    /// Zustand im vorigen Bild, zur Erkennung von Änderungen.
    last_seen: Project,
    last_change: f64,
    last_autosave: f64,
    history: History<Project>,
    autosave_file: Option<PathBuf>,
    /// Gefundene Sicherung eines früheren, nicht gespeicherten Projekts.
    pub recovery: Option<Project>,
    /// Offene Sicherheitsabfrage.
    pub confirm: Option<Pending>,
    /// Aktion, die nach dem Speichern-Dialog noch folgt.
    pub after_save: Option<Pending>,
    /// Beim Beenden ist die Abfrage bereits beantwortet.
    allow_close: bool,
    /// Projekt, das beim Start geöffnet werden soll (Kommandozeile).
    pub open_on_start: Option<PathBuf>,
    last_title: String,
}

impl ProjectState {
    pub fn new() -> Self {
        Self {
            path: None,
            saved: Project::default(),
            committed: Project::default(),
            last_seen: Project::default(),
            last_change: 0.0,
            last_autosave: 0.0,
            history: History::new(HISTORY_DEPTH),
            autosave_file: autosave_path(),
            recovery: None,
            confirm: None,
            after_save: None,
            allow_close: false,
            open_on_start: None,
            last_title: String::new(),
        }
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo() || self.last_seen != self.committed
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn is_dirty(&self) -> bool {
        self.last_seen != self.saved
    }

    /// Setzt alle Zustände auf `snapshot` zurück (nach Neu/Öffnen).
    fn reset_to(&mut self, snapshot: Project) {
        self.saved = snapshot.clone();
        self.committed = snapshot.clone();
        self.last_seen = snapshot;
        self.history.clear();
    }
}

impl Default for ProjectState {
    fn default() -> Self {
        Self::new()
    }
}

impl CollageApp {
    // -------------------------------------------------------------- Momentaufnahme

    /// Aktueller Zustand als Projekt. Text-IDs sind nur Laufzeitwerte und werden auf 0 gesetzt, damit
    /// Vergleiche mit gespeicherten Projekten stimmen.
    pub fn snapshot(&self) -> Project {
        let images = self
            .assets
            .items()
            .iter()
            .map(|asset| {
                let own = self.design.override_of(asset.id);
                ProjectImage {
                    path: asset.path.clone(),
                    placement: self.design.placement(asset.id),
                    border_width: own.border_width,
                    corner_radius: own.corner_radius,
                }
            })
            .collect();
        let mut texts = self.design.texts.clone();
        for text in &mut texts {
            text.id = 0;
        }
        Project {
            ratio: self.layout.ratio,
            layout: self.layout.kind,
            seed: self.layout.seed,
            cells: self.layout.custom.clone(),
            style: self.design.style.clone(),
            texts,
            background_image: self.design.background_image.clone(),
            images,
            passport: self.passport.active.then_some(self.passport.sheet),
        }
    }

    /// Macht `project` zum aktuellen Zustand. Bilder, die schon geladen sind (gleicher Pfad), bleiben
    /// samt Vorschau erhalten; neue werden im Hintergrund importiert.
    pub fn apply_project(&mut self, ctx: &egui::Context, project: &Project) {
        match STANDARD_RATIOS.iter().position(|r| *r == project.ratio) {
            Some(index) => self.layout.set_standard(index),
            None => self.layout.set_custom(project.ratio.w(), project.ratio.h()),
        }
        self.layout.kind = project.layout;
        self.layout.seed = project.seed;
        self.layout
            .restore_custom(project.cells.clone(), project.images.len());

        let mut old: Vec<Asset> = self.assets.items().to_vec();
        let mut assets = AssetList::new();
        let mut design = Design::default();
        design.style = project.style.clone();
        design.background_image = project.background_image.clone();
        design.set_texts(project.texts.clone());

        for image in &project.images {
            let asset = match old.iter().position(|a| a.path == image.path) {
                Some(index) => old.remove(index),
                None => {
                    let id = self.next_id;
                    self.next_id += 1;
                    self.worker.submit(ctx, id, image.path.clone());
                    Asset::placeholder(id, image.path.clone())
                }
            };
            design.set_placement(asset.id, image.placement);
            design.set_override(
                asset.id,
                ImageOverride {
                    border_width: image.border_width,
                    corner_radius: image.corner_radius,
                },
            );
            assets.push(asset);
        }
        // Nicht mehr benötigte Bilder samt Texturen freigeben.
        for gone in &old {
            self.textures.remove(&gone.id);
            self.proxies.remove(gone.id);
        }

        let background_changed = self.design.background_image != design.background_image;
        self.assets = assets;
        self.design = design;
        self.passport.restore(project.passport);
        if background_changed {
            self.bg_image = None;
            if let Some(path) = self.design.background_image.clone() {
                self.worker
                    .submit_preview(ctx, BACKGROUND_ID, path, BACKGROUND_EDGE);
            }
        }
        if self
            .selected
            .is_some_and(|id| self.assets.get(id).is_none())
        {
            self.selected = None;
        }
        self.selected_text = None;
        self.drag_from = None;
        self.drag = Drag::None;
        self.text_rects.clear();
        self.editing_text = None;
    }

    // ---------------------------------------------------------- Neu, Öffnen, Speichern

    /// Neues, leeres Projekt (ohne Nachfrage).
    pub fn start_new_project(&mut self) {
        self.new_project();
        self.project.path = None;
        let snapshot = self.snapshot();
        self.project.reset_to(snapshot);
        self.discard_autosave();
    }

    fn discard_autosave(&self) {
        if let Some(file) = &self.project.autosave_file {
            remove_autosave(file);
        }
    }

    pub fn open_project(&mut self, ctx: &egui::Context, path: PathBuf) {
        match load(&path) {
            Ok(project) => {
                let missing = project.images.iter().filter(|i| !i.path.is_file()).count();
                self.new_project();
                self.apply_project(ctx, &project);
                self.project.path = Some(path.clone());
                let snapshot = self.snapshot();
                self.project.reset_to(snapshot);
                self.discard_autosave();
                self.status = Some(Status::Opened {
                    name: file_name(&path),
                    missing,
                });
            }
            Err(error) => self.status = Some(Status::ProjectError(error.to_string())),
        }
    }

    /// Speichert unter `path`. Gibt `true` zurück, wenn es geklappt hat.
    pub fn save_project(&mut self, path: PathBuf) -> bool {
        let path = with_project_extension(path);
        let snapshot = self.snapshot();
        match save(&snapshot, &path) {
            Ok(()) => {
                self.status = Some(Status::Saved(file_name(&path)));
                self.project.path = Some(path);
                self.project.saved = snapshot;
                self.discard_autosave();
                true
            }
            Err(error) => {
                self.status = Some(Status::ProjectError(error.to_string()));
                false
            }
        }
    }

    /// Strg + S: speichert, oder fragt nach dem Ort, wenn es noch keine Datei gibt.
    pub fn save_or_ask(&mut self, ctx: &egui::Context) {
        match self.project.path.clone() {
            Some(path) => {
                self.save_project(path);
            }
            None => self.open_save_dialog(ctx),
        }
    }

    pub fn open_save_dialog(&mut self, ctx: &egui::Context) {
        if self.dialog_open() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog_rx = Some(rx);
        let ctx = ctx.clone();
        let lang = self.lang;
        let dir = self
            .project
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf());
        let name = self
            .project
            .path
            .as_ref()
            .map(|p| file_name(p))
            .unwrap_or_else(|| format!("collage.{EXTENSION}"));
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr(lang, Key::DialogTitleSaveProject))
                .set_file_name(name)
                .add_filter(tr(lang, Key::DialogFilterProject), &[EXTENSION]);
            if let Some(dir) = dir {
                dialog = dialog.set_directory(dir);
            }
            if let Some(path) = dialog.save_file() {
                let _ = tx.send(DialogResult::ProjectSave(path));
            }
            drop(tx);
            ctx.request_repaint();
        });
    }

    fn open_open_dialog(&mut self, ctx: &egui::Context) {
        if self.dialog_open() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog_rx = Some(rx);
        let ctx = ctx.clone();
        let lang = self.lang;
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_title(tr(lang, Key::DialogTitleOpenProject))
                .add_filter(tr(lang, Key::DialogFilterProject), &[EXTENSION])
                .pick_file()
            {
                let _ = tx.send(DialogResult::ProjectOpen(path));
            }
            drop(tx);
            ctx.request_repaint();
        });
    }

    /// Führt `action` aus, fragt aber vorher nach, wenn es ungespeicherte Änderungen gibt.
    pub fn request(&mut self, ctx: &egui::Context, action: Pending) {
        if self.project.is_dirty() {
            self.project.confirm = Some(action);
        } else {
            self.perform(ctx, action);
        }
    }

    fn perform(&mut self, ctx: &egui::Context, action: Pending) {
        match action {
            Pending::Quit => {
                self.discard_autosave();
                self.project.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Pending::New => self.start_new_project(),
            Pending::Open => self.open_open_dialog(ctx),
        }
    }

    /// Wird nach dem Speichern-Dialog aufgerufen: speichert und führt eine wartende Aktion aus.
    pub fn finish_save_dialog(&mut self, ctx: &egui::Context, path: PathBuf) {
        let follow_up = self.project.after_save.take();
        if self.save_project(path) {
            if let Some(action) = follow_up {
                self.perform(ctx, action);
            }
        }
    }

    // ------------------------------------------------------- Rückgängig/Wiederholen

    /// Schließt wartende Änderungen sofort als Verlaufsschritt ab.
    fn flush_history(&mut self) {
        let current = self.snapshot();
        if current != self.project.committed {
            let previous = std::mem::replace(&mut self.project.committed, current.clone());
            self.project.history.commit(previous);
        }
        self.project.last_seen = current;
    }

    pub fn undo(&mut self, ctx: &egui::Context) {
        self.flush_history();
        let current = self.project.committed.clone();
        if let Some(previous) = self.project.history.undo(current) {
            self.apply_project(ctx, &previous);
            self.settle_after_history();
        }
    }

    pub fn redo(&mut self, ctx: &egui::Context) {
        self.flush_history();
        let current = self.project.committed.clone();
        if let Some(next) = self.project.history.redo(current) {
            self.apply_project(ctx, &next);
            self.settle_after_history();
        }
    }

    /// Nach Rückgängig/Wiederholen gilt der erreichte Zustand als abgeschlossen.
    fn settle_after_history(&mut self) {
        let snapshot = self.snapshot();
        self.project.committed = snapshot.clone();
        self.project.last_seen = snapshot;
    }

    // -------------------------------------------------------------------- Autosave

    /// Prüft beim Start, ob eine Sicherung eines nicht gespeicherten Projekts vorliegt.
    pub fn check_recovery(&mut self) {
        let Some(file) = self.project.autosave_file.clone() else {
            return;
        };
        if !file.is_file() {
            return;
        }
        match load(&file) {
            Ok(project) if !project.images.is_empty() || !project.texts.is_empty() => {
                self.project.recovery = Some(project);
            }
            // Leer oder unlesbar: nichts zu retten.
            _ => remove_autosave(&file),
        }
    }

    pub fn restore_recovery(&mut self, ctx: &egui::Context) {
        if let Some(project) = self.project.recovery.take() {
            self.apply_project(ctx, &project);
            // Wiederhergestelltes gilt als ungespeichert: Ausgangspunkt ist das leere Projekt.
            self.project.saved = Project::default();
            self.project.path = None;
            self.settle_after_history();
            self.project.history.clear();
        }
    }

    pub fn discard_recovery(&mut self) {
        self.project.recovery = None;
        self.discard_autosave();
    }

    // ----------------------------------------------------------------- Hauptschleife

    /// Wird in jedem Bild aufgerufen: Änderungen erkennen, Verlauf, Autosave, Fenstertitel,
    /// Tastenkürzel und Schließen-Abfrage.
    pub fn project_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);

        if let Some(path) = self.project.open_on_start.take() {
            self.open_project(ctx, path);
        }

        // Schließen abfangen, wenn es ungespeicherte Änderungen gibt.
        if ctx.input(|i| i.viewport().close_requested()) && !self.project.allow_close {
            if self.project.is_dirty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.project.confirm = Some(Pending::Quit);
            } else {
                self.discard_autosave();
            }
        }

        self.handle_shortcuts(ctx);

        // Änderungen erkennen.
        let current = self.snapshot();
        if current != self.project.last_seen {
            self.project.last_seen = current;
            self.project.last_change = now;
        }
        if self.project.last_seen != self.project.committed {
            let pointer_down = ctx.input(|i| i.pointer.any_down());
            if !pointer_down && now - self.project.last_change >= SETTLE_SECONDS {
                let current = self.project.last_seen.clone();
                let previous = std::mem::replace(&mut self.project.committed, current);
                self.project.history.commit(previous);
            } else {
                ctx.request_repaint_after(Duration::from_millis(450));
            }
        }

        // Automatische Sicherung.
        if self.project.is_dirty() {
            if now - self.project.last_autosave >= AUTOSAVE_SECONDS {
                if let Some(file) = &self.project.autosave_file {
                    // Ein Fehler beim Sichern darf die Arbeit nicht stören.
                    let _ = write_autosave(&self.project.last_seen, file);
                }
                self.project.last_autosave = now;
            }
            ctx.request_repaint_after(Duration::from_secs(AUTOSAVE_SECONDS as u64));
        }

        // Fenstertitel.
        let title = self.window_title();
        if title != self.project.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.project.last_title = title;
        }
    }

    fn window_title(&self) -> String {
        let name = self
            .project
            .path
            .as_ref()
            .map(|p| file_name(p))
            .unwrap_or_else(|| tr(self.lang, Key::TitleUntitled).to_owned());
        let mark = if self.project.is_dirty() { "* " } else { "" };
        format!("{mark}{name} – Collage")
    }

    /// Beginnt die Bearbeitung eines Textes direkt in der Vorschau.
    pub fn start_text_edit(&mut self, id: u64) {
        if self.design.texts.iter().any(|t| t.id == id) {
            self.selected_text = Some(id);
            self.editing_text = Some(id);
            self.edit_pending_focus = true;
        }
    }

    /// Entf: löscht den gewählten Text, sonst das gewählte Bild.
    fn delete_selection(&mut self) {
        if let Some(id) = self.selected_text {
            self.remove_text(id);
        } else if let Some(id) = self.selected {
            self.remove_asset(id);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // In Textfeldern gelten deren eigene Tastenkürzel.
        if ctx.wants_keyboard_input() {
            return;
        }
        use egui::{Key as K, Modifiers as M};
        // Spezifischere Kürzel (mit Umschalt) zuerst prüfen.
        let (redo, undo, redo_y, save_as, save_k, open_k) = ctx.input_mut(|i| {
            (
                i.consume_key(M::COMMAND | M::SHIFT, K::Z),
                i.consume_key(M::COMMAND, K::Z),
                i.consume_key(M::COMMAND, K::Y),
                i.consume_key(M::COMMAND | M::SHIFT, K::S),
                i.consume_key(M::COMMAND, K::S),
                i.consume_key(M::COMMAND, K::O),
            )
        });
        if redo || redo_y {
            self.redo(ctx);
        } else if undo {
            self.undo(ctx);
        }
        // Enter oder F2: den gewählten Text direkt in der Vorschau bearbeiten.
        let edit =
            ctx.input_mut(|i| i.consume_key(M::NONE, K::F2) || i.consume_key(M::NONE, K::Enter));
        if edit && self.project.confirm.is_none() && self.project.recovery.is_none() {
            if let Some(id) = self.selected_text {
                self.start_text_edit(id);
            }
        }
        if ctx.input_mut(|i| i.consume_key(M::NONE, K::Delete))
            && self.project.confirm.is_none()
            && self.project.recovery.is_none()
        {
            self.delete_selection();
        }
        if save_as {
            self.open_save_dialog(ctx);
        } else if save_k {
            self.save_or_ask(ctx);
        }
        if open_k {
            self.request(ctx, Pending::Open);
        }
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Hängt `.collage` an, wenn der Pfad keine Endung hat.
fn with_project_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension(EXTENSION)
    }
}

/// Dialoge für Sicherheitsabfrage und Wiederherstellung.
pub fn show_dialogs(ctx: &egui::Context, app: &mut CollageApp) {
    let lang = app.lang;

    if app.project.recovery.is_some() {
        egui::Window::new(tr(lang, Key::RecoverTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(tr(lang, Key::RecoverText));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, Key::RecoverRestore)).clicked() {
                        app.restore_recovery(ctx);
                    }
                    if ui.button(tr(lang, Key::RecoverDiscard)).clicked() {
                        app.discard_recovery();
                    }
                });
            });
        return;
    }

    let Some(pending) = app.project.confirm else {
        return;
    };
    egui::Window::new(tr(lang, Key::ConfirmTitle))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.label(tr(lang, Key::ConfirmText));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr(lang, Key::ConfirmSave)).clicked() {
                    app.project.confirm = None;
                    match app.project.path.clone() {
                        Some(path) => {
                            if app.save_project(path) {
                                app.perform(ctx, pending);
                            }
                        }
                        None => {
                            app.project.after_save = Some(pending);
                            app.open_save_dialog(ctx);
                        }
                    }
                }
                if ui.button(tr(lang, Key::ConfirmDiscard)).clicked() {
                    app.project.confirm = None;
                    // Ab jetzt zählt der Zustand als gespeichert, damit nichts erneut nachfragt.
                    app.project.saved = app.project.last_seen.clone();
                    app.perform(ctx, pending);
                }
                if ui.button(tr(lang, Key::ConfirmCancel)).clicked() {
                    app.project.confirm = None;
                }
            });
        });
}
