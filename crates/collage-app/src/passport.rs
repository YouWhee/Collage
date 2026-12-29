//! Ausweismodus: Zustand und Szenen. Die Rechnung steckt in `collage_core::passport`.
//!
//! Das Passfoto ist ein normales Bild der Bilderliste (das in der Seitenleiste gewählte, sonst das
//! erste). Auf dem Bogen wird es in jeder Zelle mit demselben Ausschnitt gezeichnet.

use collage_core::{Background, CornerStyle, FitMode, PassportSheet, Ratio, Rgba, Shadow, Style};
use collage_layout::NRect;
use collage_render::{build, Scene, SceneImageInput, SceneInput};

use crate::app::CollageApp;

/// Ansicht im Ausweismodus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassportView {
    /// Einzelnes Foto mit Schablone ausrichten.
    Align,
    /// Fertiger Bogen (nur Ansicht).
    Sheet,
}

pub struct PassportState {
    pub active: bool,
    pub sheet: PassportSheet,
    pub view: PassportView,
    pub show_template: bool,
    /// Block nach jeder Änderung neu zentrieren.
    pub auto_center: bool,
}

impl PassportState {
    pub fn new() -> Self {
        Self {
            active: false,
            sheet: PassportSheet::standard(),
            view: PassportView::Align,
            show_template: true,
            auto_center: true,
        }
    }

    /// Übernimmt Einstellungen aus einem Projekt (`None` = Ausweismodus aus).
    pub fn restore(&mut self, sheet: Option<PassportSheet>) {
        match sheet {
            Some(sheet) => {
                let mut centered = sheet;
                centered.center();
                self.auto_center =
                    (centered.offset_x, centered.offset_y) == (sheet.offset_x, sheet.offset_y);
                self.sheet = sheet;
                self.active = true;
            }
            None => self.active = false,
        }
    }

    /// Nach einer Änderung: Werte bereinigen und ggf. zentrieren.
    pub fn settle(&mut self) {
        self.sheet.sanitize();
        if self.auto_center {
            self.sheet.center();
        }
    }
}

impl Default for PassportState {
    fn default() -> Self {
        Self::new()
    }
}

/// Stil ohne Rand (außer dünnem Rahmen von `outline_pct` Prozent der langen Kante), Abstand, Schatten und Rundung; Hintergrund weiß.
pub fn flat_style(outline_pct: f32) -> Style {
    let base = Style::default();
    Style {
        border_width: outline_pct,
        border_color: Rgba::rgb(128, 128, 128),
        corners: CornerStyle::Square,
        corner_radius: 0.0,
        gap_linked: true,
        gap_x: 0.0,
        gap_y: 0.0,
        margin_linked: true,
        margin: [0.0; 4],
        shadow: Shadow {
            enabled: false,
            ..base.shadow
        },
        background: Background::Solid(Rgba::WHITE),
    }
}

/// Zehntelmillimeter als Verhältnis für den Bogen oder das Einzelbild.
pub fn ratio_of(w: u32, h: u32) -> Ratio {
    Ratio::new(w.max(1), h.max(1)).unwrap_or_else(|| Ratio::new(1, 1).expect("1:1 ist gültig"))
}

/// Zellen des Bogens, normiert auf den Bogen.
pub fn normalized_cells(sheet: &PassportSheet) -> Vec<NRect> {
    let (pw, ph) = (sheet.page_w as f32, sheet.page_h as f32);
    sheet
        .cells()
        .into_iter()
        .map(|(x, y, w, h)| NRect::new(x as f32 / pw, y as f32 / ph, w as f32 / pw, h as f32 / ph))
        .collect()
}

impl CollageApp {
    /// Index des Passfotos in der Bilderliste: Auswahl, sonst das erste Bild.
    pub fn passport_photo(&self) -> Option<usize> {
        self.selected
            .and_then(|id| self.assets.index_of(id))
            .or(if self.assets.is_empty() {
                None
            } else {
                Some(0)
            })
    }

    /// Schaltet den Ausweismodus ein oder aus.
    pub fn set_passport_active(&mut self, active: bool) {
        self.passport.active = active;
        if active {
            self.passport.view = PassportView::Align;
            self.passport.settle();
            self.force_fill_mode();
            self.selected_text = None;
            self.editing_text = None;
            self.drag = crate::view::Drag::None;
        }
    }

    /// Bei Passbildern ist nur „Füllen“ sinnvoll (kein weißer Rand).
    pub fn force_fill_mode(&mut self) {
        if let Some(asset) = self
            .passport_photo()
            .and_then(|i| self.assets.items().get(i))
        {
            let id = asset.id;
            let mut placement = self.design.placement(id);
            if placement.mode != FitMode::Fill {
                placement.set_mode(FitMode::Fill);
                self.design.set_placement(id, placement);
            }
        }
    }

    /// Rahmenbreite für genau 1 Pixel im Export (Prozent der langen Kante); 0 ohne Rahmen.
    fn outline_pct(&self) -> f32 {
        let sheet = &self.passport.sheet;
        if sheet.outline {
            100.0 / sheet.long_edge_px(self.export.dpi.max(1)).max(1) as f32
        } else {
            0.0
        }
    }

    fn photo_input(&self) -> Option<SceneImageInput> {
        let asset = self.assets.items().get(self.passport_photo()?)?;
        Some(SceneImageInput {
            size: if asset.is_ready() {
                (asset.width, asset.height)
            } else {
                (0, 0)
            },
            placement: self.design.placement(asset.id),
            border: None,
            radius: None,
        })
    }

    /// Szene mit einem einzelnen Foto im Passbildformat (Ausrichtungsansicht).
    pub fn passport_align_scene(&self) -> Option<Scene> {
        let photo = self.photo_input()?;
        let sheet = &self.passport.sheet;
        Some(build(&SceneInput {
            canvas: ratio_of(sheet.photo_w, sheet.photo_h),
            style: &flat_style(0.0),
            cells: &[NRect::UNIT],
            images: &[photo],
            texts: &[],
        }))
    }

    /// Szene des ganzen Bogens: dasselbe Foto in jeder Zelle. Der Rahmen wird in der Vorschau
    /// von der Oberfläche als 1-Pixel-Linie gezeichnet (im Export echte 1 px des Ausgabebildes).
    pub fn passport_sheet_scene(&self) -> Option<Scene> {
        let photo = self.photo_input()?;
        let sheet = &self.passport.sheet;
        let cells = normalized_cells(sheet);
        let images = vec![photo; cells.len()];
        Some(build(&SceneInput {
            canvas: ratio_of(sheet.page_w, sheet.page_h),
            style: &flat_style(0.0),
            cells: &cells,
            images: &images,
            texts: &[],
        }))
    }

    /// Exportauftrag für den Bogen; `None`, wenn kein Foto da ist.
    pub fn passport_export_job(&self) -> Option<collage_export::ExportJob> {
        let asset = self.assets.items().get(self.passport_photo()?)?;
        let sheet = &self.passport.sheet;
        let cells = normalized_cells(sheet);
        let image = collage_export::JobImage {
            path: asset.path.clone(),
            size: if asset.is_ready() {
                (asset.width, asset.height)
            } else {
                (0, 0)
            },
            placement: self.design.placement(asset.id),
            border: None,
            radius: None,
        };
        Some(collage_export::ExportJob {
            ratio: ratio_of(sheet.page_w, sheet.page_h),
            style: flat_style(self.outline_pct()),
            images: vec![image; cells.len()],
            cells,
            texts: Vec::new(),
            background_image: None,
            default_font: None,
        })
    }
}
