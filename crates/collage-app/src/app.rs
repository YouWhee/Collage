//! Anwendungszustand und Hauptschleife.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use collage_core::{
    today_text, tr, Asset, AssetId, AssetList, AssetStatus, Background, Design, Key, Language,
    PlatformPreset, TextKind,
};
use collage_imaging::{is_supported_path, SUPPORTED_EXTENSIONS};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

use crate::config;
use crate::export::ExportState;
use crate::folder::FolderState;
use crate::fonts::FontCatalog;
use crate::import::{ImportMessage, ImportWorker, PreviewMessage, THUMBNAIL_EDGE};
use crate::layout_state::LayoutState;
use crate::passport::PassportState;
use crate::project::ProjectState;
use crate::proxy::ProxyCache;
use crate::ui;
use crate::ui::sidebar::SidebarTab;
use crate::view::{Drag, ViewState};

/// Reservierte ID für das Hintergrundbild im Kanal der Vorschau-Aufträge (echte IDs zählen ab 1).
pub(crate) const BACKGROUND_ID: AssetId = AssetId::MAX;
/// Kantenlänge, in der das Hintergrundbild für die Vorschau geladen wird.
pub(crate) const BACKGROUND_EDGE: u32 = 2048;

/// Geladenes Hintergrundbild (nur für die Vorschau).
pub struct BgImage {
    pub texture: TextureHandle,
}

/// Ergebnis eines Datei-Dialogs (kommt aus einem eigenen Thread).
pub(crate) enum DialogResult {
    Add(Vec<PathBuf>),
    Replace(AssetId, PathBuf),
    Background(PathBuf),
    ProjectOpen(PathBuf),
    ProjectSave(PathBuf),
    Folder(PathBuf),
}

/// Meldung in der Statuszeile.
pub enum Status {
    /// Anzahl der beim Import ignorierten Dateien.
    Ignored(usize),
    Saved(String),
    /// Projekt geöffnet; `missing` Bilddateien wurden nicht gefunden.
    Opened {
        name: String,
        missing: usize,
    },
    /// Technische Fehlermeldung beim Speichern oder Öffnen.
    ProjectError(String),
}

pub struct CollageApp {
    pub lang: Language,
    pub assets: AssetList,
    /// Thumbnail-Texturen; die Pixeldaten liegen nur auf der GPU.
    pub textures: HashMap<AssetId, TextureHandle>,
    pub selected: Option<AssetId>,
    /// Bild, das gerade in der Seitenleiste per Drag & Drop verschoben wird.
    pub drag_from: Option<AssetId>,
    pub status: Option<Status>,
    /// Ausgabeformat und Layout.
    pub layout: LayoutState,
    /// Gestaltung: Rahmen, Abstände, Hintergrund, Zuschnitt je Bild und Texte.
    pub design: Design,
    pub view: ViewState,
    pub drag: Drag,
    pub fonts: FontCatalog,
    pub proxies: ProxyCache,
    pub bg_image: Option<BgImage>,
    pub selected_text: Option<u64>,
    /// Export: Einstellungen, laufender Auftrag, Ergebnis.
    pub export: ExportState,
    /// Zähler der gezeichneten Bilder (für Schriften und Proxy-Verdrängung).
    pub frame: u64,
    /// Rechtecke der Texte im letzten Bild (Bildschirmkoordinaten) für Mausauswahl.
    pub text_rects: Vec<(u64, egui::Rect)>,
    /// Hilfslinien, an denen ein gerade gezogener Text einrastet.
    pub text_snap: collage_core::TextSnap,
    /// Text, der gerade direkt in der Vorschau bearbeitet wird.
    pub editing_text: Option<u64>,
    /// Beim Start der Bearbeitung einmal Fokus setzen und alles markieren.
    pub edit_pending_focus: bool,
    /// Plattform-Vorlagen (eingebaut oder aus `~/.config/collage/presets.txt`).
    pub presets: Vec<PlatformPreset>,
    /// Anzahl fehlerhafter Zeilen in der Benutzerdatei mit Vorlagen.
    pub presets_skipped: usize,
    pub(crate) worker: ImportWorker,
    pub(crate) next_id: AssetId,
    pub(crate) dialog_rx: Option<Receiver<DialogResult>>,
    /// Projektdatei, Verlauf und Autosave.
    pub project: ProjectState,
    /// Fotoordner (bleibt bei „Neu“ und über Neustarts erhalten).
    pub folder: FolderState,
    pub sidebar_tab: SidebarTab,
    /// Ausweismodus (Passbilder auf einem Bogen).
    pub passport: PassportState,
}

impl CollageApp {
    pub fn new(initial: Option<PathBuf>) -> Self {
        let presets = config::load_presets();
        let mut app = Self {
            lang: Language::default(),
            assets: AssetList::new(),
            textures: HashMap::new(),
            selected: None,
            drag_from: None,
            status: None,
            layout: LayoutState::new(),
            design: Design::default(),
            view: ViewState::new(),
            drag: Drag::None,
            fonts: FontCatalog::scan(),
            proxies: ProxyCache::default(),
            bg_image: None,
            selected_text: None,
            export: ExportState::new(),
            frame: 0,
            text_rects: Vec::new(),
            text_snap: collage_core::TextSnap::default(),
            editing_text: None,
            edit_pending_focus: false,
            presets: presets.presets,
            presets_skipped: presets.skipped,
            worker: ImportWorker::new(),
            next_id: 1,
            dialog_rx: None,
            project: ProjectState::new(),
            folder: FolderState::new(),
            sidebar_tab: SidebarTab::Images,
            passport: PassportState::new(),
        };
        if let Some(path) = config::load_settings().last_folder {
            app.folder.open(path);
            app.sidebar_tab = SidebarTab::Folder;
        }
        if initial.is_some() {
            app.project.open_on_start = initial;
        } else {
            app.check_recovery();
        }
        app
    }

    // ---------------------------------------------------------------- Projekt

    pub fn new_project(&mut self) {
        self.assets.clear();
        self.textures.clear();
        self.selected = None;
        self.drag_from = None;
        self.status = None;
        self.layout = LayoutState::new();
        self.design = Design::default();
        self.passport = PassportState::new();
        self.view.reset();
        self.drag = Drag::None;
        self.proxies.clear();
        self.bg_image = None;
        self.selected_text = None;
        self.text_rects.clear();
        self.editing_text = None;
        // Noch laufende Importe liefern später unbekannte IDs (IDs werden nie wiederverwendet)
        // und werden deshalb ignoriert.
    }

    // ----------------------------------------------------------------- Import

    /// Fügt Dateien hinzu. Nicht unterstützte Einträge werden gezählt und gemeldet.
    pub fn add_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        let mut ignored = 0;
        for path in paths {
            if path.is_file() && is_supported_path(&path) {
                let id = self.next_id;
                self.next_id += 1;
                self.assets.push(Asset::placeholder(id, path.clone()));
                self.worker.submit(ctx, id, path);
            } else {
                ignored += 1;
            }
        }
        self.status = (ignored > 0).then_some(Status::Ignored(ignored));
    }

    /// Ersetzt die Datei eines vorhandenen Bildes; Position und ID bleiben erhalten.
    pub fn replace_asset(&mut self, ctx: &egui::Context, id: AssetId, path: PathBuf) {
        if !(path.is_file() && is_supported_path(&path)) {
            self.status = Some(Status::Ignored(1));
            return;
        }
        if let Some(asset) = self.assets.get_mut(id) {
            asset.reset_loading(path.clone());
            self.textures.remove(&id);
            self.proxies.remove(id);
            self.design.forget_asset(id);
            self.worker.submit(ctx, id, path);
        }
    }

    pub fn remove_asset(&mut self, id: AssetId) {
        self.assets.remove(id);
        self.textures.remove(&id);
        self.proxies.remove(id);
        self.design.forget_asset(id);
        if self.selected == Some(id) {
            self.selected = None;
        }
        if self.drag_from == Some(id) {
            self.drag_from = None;
        }
        self.drag = Drag::None;
    }

    // ------------------------------------------------------------- Gestaltung

    /// Tauscht zwei Bilder in der Reihenfolge; Zuschnitt und Einzelwerte bleiben beim Bild.
    pub fn swap_images(&mut self, a: usize, b: usize) {
        self.assets.swap_items(a, b);
    }

    /// Fügt ein Textelement hinzu und wählt es aus.
    pub fn add_text(&mut self, kind: TextKind) {
        let german = self.lang == Language::De;
        let text = match kind {
            TextKind::Title => tr(self.lang, Key::DefaultTitle).to_owned(),
            TextKind::Subtitle => tr(self.lang, Key::DefaultSubtitle).to_owned(),
            TextKind::Free => tr(self.lang, Key::DefaultFree).to_owned(),
            TextKind::Date => today_text(german),
            TextKind::Location => tr(self.lang, Key::DefaultLocation).to_owned(),
        };
        let id = self.design.add_text(kind, text);
        self.selected_text = Some(id);
    }

    pub fn remove_text(&mut self, id: u64) {
        self.design.remove_text(id);
        if self.editing_text == Some(id) {
            self.editing_text = None;
        }
        if self.selected_text == Some(id) {
            self.selected_text = None;
        }
    }

    /// Setzt das Hintergrundbild und startet das Laden der Vorschau.
    pub fn set_background_image(&mut self, ctx: &egui::Context, path: PathBuf) {
        if !(path.is_file() && is_supported_path(&path)) {
            self.status = Some(Status::Ignored(1));
            return;
        }
        self.design.background_image = Some(path.clone());
        self.design.style.background = Background::Image;
        self.bg_image = None;
        self.worker
            .submit_preview(ctx, BACKGROUND_ID, path, BACKGROUND_EDGE);
    }

    pub fn clear_background_image(&mut self) {
        self.design.background_image = None;
        self.bg_image = None;
        if self.design.style.background == Background::Image {
            self.design.style.background = Background::Solid(collage_core::Rgba::WHITE);
        }
    }

    /// Fordert bei Bedarf einen Vorschau-Proxy an, der `needed_px` Pixel an der langen Kante liefert.
    pub fn request_proxy(&mut self, ctx: &egui::Context, id: AssetId, needed_px: f32) {
        if needed_px <= THUMBNAIL_EDGE as f32 {
            return;
        }
        let level = ProxyCache::level_for(needed_px);
        if !self.proxies.needs_request(id, level) {
            return;
        }
        if let Some(asset) = self.assets.get(id) {
            if asset.is_ready() && asset.width.max(asset.height) > THUMBNAIL_EDGE {
                self.proxies.mark_pending(id, level);
                self.worker
                    .submit_preview(ctx, id, asset.path.clone(), level);
            }
        }
    }

    fn poll_previews(&mut self, ctx: &egui::Context) {
        while let Some(message) = self.worker.try_recv_preview() {
            self.apply_preview(ctx, message);
        }
    }

    fn apply_preview(&mut self, ctx: &egui::Context, message: PreviewMessage) {
        let PreviewMessage {
            id,
            edge,
            path,
            result,
        } = message;

        if id == BACKGROUND_ID {
            // Veraltetes Ergebnis (Bild wurde inzwischen gewechselt oder entfernt).
            if self.design.background_image.as_ref() != Some(&path) {
                return;
            }
            if let Ok(thumb) = result {
                let color =
                    ColorImage::from_rgba_unmultiplied([thumb.width, thumb.height], &thumb.rgba);
                let texture = ctx.load_texture("background", color, TextureOptions::LINEAR);
                self.bg_image = Some(BgImage { texture });
            }
            return;
        }

        let Some(asset) = self.assets.get(id) else {
            return;
        };
        if asset.path != path {
            return;
        }
        match result {
            Ok(thumb) => {
                let bytes = thumb.width * thumb.height * 4;
                let color =
                    ColorImage::from_rgba_unmultiplied([thumb.width, thumb.height], &thumb.rgba);
                let texture =
                    ctx.load_texture(format!("proxy-{id}-{edge}"), color, TextureOptions::LINEAR);
                self.proxies.insert(id, edge, texture, bytes, self.frame);
            }
            Err(_) => self.proxies.mark_failed(id),
        }
    }

    fn poll_imports(&mut self, ctx: &egui::Context) {
        while let Some(message) = self.worker.try_recv() {
            self.apply_import(ctx, message);
        }
    }

    fn apply_import(&mut self, ctx: &egui::Context, message: ImportMessage) {
        let ImportMessage { id, result } = message;
        // Bild wurde zwischenzeitlich entfernt oder das Projekt zurückgesetzt.
        let Some(asset) = self.assets.get_mut(id) else {
            return;
        };
        match result {
            Ok(img) => {
                asset.width = img.width;
                asset.height = img.height;
                asset.format = img.format;
                asset.file_size = img.file_size;
                asset.orientation = img.orientation;
                asset.status = AssetStatus::Ready;

                let thumb = img.thumbnail;
                let color =
                    ColorImage::from_rgba_unmultiplied([thumb.width, thumb.height], &thumb.rgba);
                let texture =
                    ctx.load_texture(format!("thumb-{id}"), color, TextureOptions::LINEAR);
                self.textures.insert(id, texture);
            }
            Err(error) => asset.status = AssetStatus::Failed(error),
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        let paths = dropped.into_iter().filter_map(|f| f.path).collect();
        self.add_paths(ctx, paths);
    }

    // ----------------------------------------------------------- Datei-Dialoge

    pub fn dialog_open(&self) -> bool {
        self.dialog_rx.is_some()
    }

    /// Merkt `path` als Fotoordner (auch für den nächsten Start).
    pub fn set_folder(&mut self, path: PathBuf) {
        self.folder.open(path.clone());
        self.sidebar_tab = SidebarTab::Folder;
        let settings = config::Settings {
            last_folder: Some(path),
        };
        // Kann der Ordner nicht gemerkt werden, ist das kein Grund, die Arbeit zu stören.
        let _ = config::save_settings(&settings);
    }

    pub fn open_folder_dialog(&mut self, ctx: &egui::Context) {
        if self.dialog_open() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog_rx = Some(rx);
        let ctx = ctx.clone();
        let lang = self.lang;
        let start = self.folder.path.clone().filter(|p| p.is_dir());
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().set_title(tr(lang, Key::DialogTitleFolder));
            if let Some(start) = start {
                dialog = dialog.set_directory(start);
            }
            if let Some(path) = dialog.pick_folder() {
                let _ = tx.send(DialogResult::Folder(path));
            }
            drop(tx);
            ctx.request_repaint();
        });
    }

    pub fn open_add_dialog(&mut self, ctx: &egui::Context) {
        if self.dialog_open() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog_rx = Some(rx);
        let ctx = ctx.clone();
        let lang = self.lang;
        // Der Dialog blockiert, daher in einem eigenen Thread.
        std::thread::spawn(move || {
            if let Some(paths) = image_dialog(lang, Key::DialogTitleAdd).pick_files() {
                let _ = tx.send(DialogResult::Add(paths));
            }
            drop(tx); // Sender vor dem Repaint schließen, damit auch "Abbrechen" erkannt wird.
            ctx.request_repaint();
        });
    }

    pub fn open_replace_dialog(&mut self, ctx: &egui::Context, id: AssetId) {
        if self.dialog_open() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog_rx = Some(rx);
        let ctx = ctx.clone();
        let lang = self.lang;
        std::thread::spawn(move || {
            if let Some(path) = image_dialog(lang, Key::DialogTitleReplace).pick_file() {
                let _ = tx.send(DialogResult::Replace(id, path));
            }
            drop(tx);
            ctx.request_repaint();
        });
    }

    pub fn open_background_dialog(&mut self, ctx: &egui::Context) {
        if self.dialog_open() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog_rx = Some(rx);
        let ctx = ctx.clone();
        let lang = self.lang;
        std::thread::spawn(move || {
            if let Some(path) = image_dialog(lang, Key::DialogTitleBackground).pick_file() {
                let _ = tx.send(DialogResult::Background(path));
            }
            drop(tx);
            ctx.request_repaint();
        });
    }

    fn poll_dialog(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.dialog_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.dialog_rx = None;
                match result {
                    DialogResult::Add(paths) => self.add_paths(ctx, paths),
                    DialogResult::Replace(id, path) => self.replace_asset(ctx, id, path),
                    DialogResult::Background(path) => self.set_background_image(ctx, path),
                    DialogResult::ProjectOpen(path) => self.open_project(ctx, path),
                    DialogResult::ProjectSave(path) => self.finish_save_dialog(ctx, path),
                    DialogResult::Folder(path) => self.set_folder(path),
                }
            }
            Err(TryRecvError::Empty) => {}
            // Dialog wurde abgebrochen.
            Err(TryRecvError::Disconnected) => {
                self.dialog_rx = None;
                self.project.after_save = None;
            }
        }
    }

    /// Text für die Statuszeile.
    pub fn status_text(&self) -> Option<String> {
        match self.status.as_ref()? {
            Status::Ignored(n) => {
                Some(tr(self.lang, Key::StatusIgnored).replace("{}", &n.to_string()))
            }
            Status::Saved(name) => Some(tr(self.lang, Key::StatusSaved).replace("{}", name)),
            Status::Opened { name, missing: 0 } => {
                Some(tr(self.lang, Key::StatusOpened).replace("{}", name))
            }
            Status::Opened { name, missing } => Some(
                tr(self.lang, Key::StatusOpenedMissing)
                    .replacen("{}", name, 1)
                    .replacen("{}", &missing.to_string(), 1),
            ),
            Status::ProjectError(message) => {
                Some(tr(self.lang, Key::StatusProjectError).replace("{}", message))
            }
        }
    }
}

fn image_dialog(lang: Language, title: Key) -> rfd::FileDialog {
    // Manche Portale unterscheiden Groß-/Kleinschreibung, daher beide Varianten.
    let mut extensions: Vec<String> = Vec::new();
    for ext in SUPPORTED_EXTENSIONS {
        extensions.push(ext.to_string());
        extensions.push(ext.to_uppercase());
    }
    rfd::FileDialog::new()
        .set_title(tr(lang, title))
        .add_filter(tr(lang, Key::DialogFilterImages), &extensions)
}

impl eframe::App for CollageApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame += 1;
        self.poll_imports(ctx);
        self.poll_previews(ctx);
        self.poll_dialog(ctx);
        self.poll_export(ctx);
        self.folder.poll(ctx);
        self.handle_dropped_files(ctx);

        ui::toolbar::show(ctx, self);
        ui::statusbar::show(ctx, self);
        ui::sidebar::show(ctx, self);

        // Das Layout wird nur neu berechnet, wenn sich Eingaben geändert haben.
        // Nach dem Inspektor nochmals, damit die Vorschau Änderungen sofort zeigt.
        self.layout.update(&self.assets);
        ui::inspector::show(ctx, self);
        self.layout.update(&self.assets);
        if self.passport.active {
            self.passport.settle();
        }
        ui::workspace::show(ctx, self);
        ui::export_dialog::show(ctx, self);
        crate::project::show_dialogs(ctx, self);
        self.project_tick(ctx);
        self.proxies.evict(self.frame);
    }
}
