//! Ausweismodus: Die Zellen des Bogens müssen im Szenenmodell exakt die Millimetermaße behalten.

#![allow(clippy::field_reassign_with_default)]

use collage_core::{PassportSheet, Placement, Ratio, Style};
use collage_layout::NRect;
use collage_render::{build, SceneImageInput, SceneInput};

#[test]
fn sheet_cells_keep_exact_millimetres() {
    let sheet = PassportSheet::standard();
    let (pw, ph) = (sheet.page_w as f32, sheet.page_h as f32);
    let cells: Vec<NRect> = sheet
        .cells()
        .into_iter()
        .map(|(x, y, w, h)| NRect::new(x as f32 / pw, y as f32 / ph, w as f32 / pw, h as f32 / ph))
        .collect();
    let mut style = Style::default();
    style.border_width = 0.0;
    style.gap_x = 0.0;
    style.gap_y = 0.0;
    style.margin_linked = true;
    style.margin = [0.0; 4];
    style.shadow.enabled = false;
    let image = SceneImageInput {
        size: (3000, 4000),
        placement: Placement::default(),
        border: None,
        radius: None,
    };
    let scene = build(&SceneInput {
        canvas: Ratio::new(1000, 1500).unwrap(),
        style: &style,
        cells: &cells,
        images: &vec![image; cells.len()],
        texts: &[],
    });
    let mm = scene.height / 150.0;
    assert_eq!(scene.images.len(), 6);
    for image in &scene.images {
        assert!((image.inner.w / mm - 35.0).abs() < 0.001);
        assert!((image.inner.h / mm - 45.0).abs() < 0.001);
    }
    assert!((scene.images[0].inner.x / mm - 15.0).abs() < 0.001);
    assert!((scene.images[3].inner.x / mm - 50.0).abs() < 0.001);
}
