//! Oberfläche: ein Modul pro Bereich. Die Module zeichnen nur und melden Aktionen
//! an [`crate::app::CollageApp`]; Logik gehört nicht hierher.

use collage_layout::NRect;
use eframe::egui::{self, Color32, Painter, Rect, Stroke};

pub mod canvas;
pub mod export_dialog;
pub mod folder;
pub mod inspector;
pub mod names;
pub mod panels;
pub mod passport;
pub mod sidebar;
pub mod statusbar;
pub mod toolbar;
pub mod workspace;

/// Größtes Rechteck mit dem Seitenverhältnis `aspect` (Breite / Höhe), das mittig in `area` passt.
pub fn fit_rect(area: Rect, aspect: f32) -> Rect {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let mut width = area.width().max(1.0);
    let mut height = area.height().max(1.0);
    if width / height > aspect {
        width = height * aspect;
    } else {
        height = width / aspect;
    }
    Rect::from_center_size(area.center(), egui::vec2(width, height))
}

/// Rechnet eine normierte Zelle in Bildschirmkoordinaten um.
pub fn cell_rect(canvas: Rect, cell: &NRect) -> Rect {
    Rect::from_min_size(
        egui::pos2(
            canvas.min.x + cell.x * canvas.width(),
            canvas.min.y + cell.y * canvas.height(),
        ),
        egui::vec2(cell.w * canvas.width(), cell.h * canvas.height()),
    )
}

/// Zeichnet einen Rahmen (innen bündig) aus vier Linien.
pub fn outline(painter: &Painter, rect: Rect, stroke: Stroke) {
    let half = stroke.width / 2.0;
    let rect = rect.shrink(half);
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for (from, to) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
        painter.line_segment([corners[from], corners[to]], stroke);
    }
}

/// Farbe der Platzhalterflächen in Miniaturen.
pub const MINI_CELL_COLOR: Color32 = Color32::from_rgb(118, 148, 190);
