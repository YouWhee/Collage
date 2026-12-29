use std::path::PathBuf;

use collage_core::{
    Background, CornerStyle, FitMode, Gradient, Placement, Ratio, Rgba, TextAlign, TextItem,
    TextKind,
};
use collage_layout::{LayoutKind, NRect};

use super::*;

fn sample() -> Project {
    let mut project = Project {
        ratio: Ratio::new(4, 5).unwrap(),
        layout: LayoutKind::HeroLeft,
        seed: 18_446_744_073_709_551_615,
        cells: Some(vec![
            NRect::new(0.0, 0.0, 0.37, 1.0),
            NRect::new(0.37, 0.0, 0.63, 1.0),
        ]),
        passport: Some(collage_core::PassportSheet::standard()),
        ..Project::default()
    };
    project.style.border_width = 1.25;
    project.style.corners = CornerStyle::Rounded;
    project.style.corner_radius = 2.5;
    project.style.gap_linked = false;
    project.style.gap_x = 0.7;
    project.style.gap_y = 1.1;
    project.style.margin_linked = false;
    project.style.margin = [1.0, 2.0, 3.0, 4.0];
    project.style.shadow.enabled = true;
    project.style.shadow.opacity = 0.35;
    project.style.background = Background::Gradient(Gradient {
        from: Rgba::rgb(10, 20, 30),
        to: Rgba::rgb(200, 210, 220),
        angle: 123.5,
    });
    project.background_image = Some(PathBuf::from("/fotos/hinten grund.jpg"));
    project.images = vec![
        ProjectImage::new(PathBuf::from("/fotos/a.jpg")),
        ProjectImage {
            path: PathBuf::from("/fotos/mit = Gleich und \\ Backslash.png"),
            placement: {
                let mut p = Placement::default();
                p.set_mode(FitMode::Fit);
                p.set_zoom(0.6);
                p.set_rotation(-90.0);
                p.offset_x = 0.25;
                p.flip_h = true;
                p
            },
            border_width: Some(0.5),
            corner_radius: Some(3.0),
        },
    ];
    let mut title = TextItem::from_kind(1, TextKind::Title, "Urlaub\nzweite Zeile = ok \\n".into());
    title.font = Some("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into());
    title.color = Rgba::rgb(1, 2, 3).with_alpha(200);
    title.padding = 2.5;
    title.bg_on = true;
    title.bg_color = Rgba::rgb(250, 240, 230).with_alpha(120);
    title.border_on = true;
    title.border_width = 0.75;
    title.border_color = Rgba::rgb(10, 20, 30);
    let mut date = TextItem::from_kind(2, TextKind::Date, "  24.11.2026  ".into());
    date.align = TextAlign::Left;
    project.texts = vec![title, date];
    project
}

fn with_ids(mut p: Project) -> Project {
    // Die Datei speichert keine Text-IDs; nach dem Lesen sind sie 0.
    for t in &mut p.texts {
        t.id = 0;
    }
    p
}

#[test]
fn round_trip_keeps_everything() {
    let project = sample();
    let text = to_text(&project, None);
    let back = from_text(&text, None).unwrap();
    assert_eq!(back, with_ids(project));
}

#[test]
fn default_project_round_trips() {
    let text = to_text(&Project::default(), None);
    assert_eq!(from_text(&text, None).unwrap(), Project::default());
}

#[test]
fn file_is_readable_text() {
    let text = to_text(&sample(), None);
    assert!(text.starts_with("collage-project 1\n"));
    assert!(text.contains("ratio = 4:5"));
    assert!(text.contains("layout = hero_left"));
    assert!(text.contains("[image]"));
    // Zeilenumbrüche im Text werden maskiert, damit eine Zeile ein Wert bleibt.
    assert!(text.contains("text = Urlaub\\nzweite Zeile"));
}

#[test]
fn unknown_keys_sections_and_layouts_are_tolerated() {
    let text = "collage-project 1\nratio = 3:2\nlayout = from_the_future\nzukunft = 1\n\n[neu]\nx = 1\n\n[style]\nmystery = 5\nborder_width = 2\n";
    let p = from_text(text, None).unwrap();
    assert_eq!(p.layout, LayoutKind::Grid);
    assert_eq!(p.style.border_width, 2.0);
}

#[test]
fn comments_blank_lines_and_crlf_are_fine() {
    let text =
        "collage-project 1\r\n# Kommentar\r\n\r\nratio = 16:9\r\n[style]\r\nshadow = true\r\n";
    let p = from_text(text, None).unwrap();
    assert_eq!((p.ratio.w(), p.ratio.h()), (16, 9));
    assert!(p.style.shadow.enabled);
}

#[test]
fn newer_versions_and_foreign_files_are_rejected() {
    assert!(matches!(
        from_text("collage-project 99\n", None),
        Err(ProjectError::TooNew(99))
    ));
    for bad in [
        "",
        "\n\n",
        "hello world",
        "PK\u{3}\u{4}",
        "collage-project x",
    ] {
        assert!(
            matches!(from_text(bad, None), Err(ProjectError::NotAProject)),
            "{bad:?}"
        );
    }
}

#[test]
fn malformed_values_report_a_line() {
    let cases = [
        "collage-project 1\nratio = abc\n",
        "collage-project 1\nratio = 0:5\n",
        "collage-project 1\nseed = -1\n",
        "collage-project 1\n[style]\nborder_width = NaN\n",
        "collage-project 1\n[style]\nborder_color = rot\n",
        "collage-project 1\n[style]\nmargin = 1 2 3\n",
        "collage-project 1\n[style]\nbackground = wirbel\n",
        "collage-project 1\n[image]\npath = /a.jpg\nmode = quer\n",
        "collage-project 1\n[text]\nalign = oben\n",
        "collage-project 1\nkeine gleichung\n",
    ];
    for case in cases {
        match from_text(case, None) {
            Err(ProjectError::Syntax { line, .. }) => assert!(line >= 1, "{case:?}"),
            other => panic!("{case:?} -> {other:?}"),
        }
    }
}

#[test]
fn out_of_range_values_are_clamped() {
    let text = "collage-project 1\n[style]\nborder_width = 999\ncorner_radius = -5\nshadow_opacity = 7\nmargin = 100 100 100 100\nbackground = gradient #00000000 #ffffffff 725\n\n[image]\npath = /a.jpg\nzoom = 1000\noffset_x = -50\nrotation = 540\n\n[text]\nsize = 0\nx = 9\ny = -9\n";
    let p = from_text(text, None).unwrap();
    assert_eq!(p.style.border_width, collage_core::BORDER_MAX);
    assert_eq!(p.style.corner_radius, 0.0);
    assert_eq!(p.style.shadow.opacity, 1.0);
    assert_eq!(p.style.margin, [collage_core::MARGIN_MAX; 4]);
    match p.style.background {
        Background::Gradient(g) => assert_eq!(g.angle, 5.0),
        other => panic!("{other:?}"),
    }
    let image = &p.images[0].placement;
    assert_eq!(image.zoom, collage_core::ZOOM_MAX);
    assert_eq!(image.offset_x, -2.0);
    assert_eq!(image.rotation, 180.0);
    assert_eq!(p.texts[0].size, collage_core::TEXT_SIZE_MIN);
    assert_eq!((p.texts[0].x, p.texts[0].y), (1.0, 0.0));
}

#[test]
fn images_without_a_path_are_dropped() {
    let p = from_text(
        "collage-project 1\n[image]\nzoom = 2\n\n[image]\npath = /b.jpg\n",
        None,
    )
    .unwrap();
    assert_eq!(p.images.len(), 1);
    assert_eq!(p.images[0].path, PathBuf::from("/b.jpg"));
}

#[test]
fn save_and_load_use_the_file_system_atomically() {
    let dir = std::env::temp_dir().join(format!("collage-project-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("test.collage");
    let project = sample();
    save(&project, &file).unwrap();
    assert!(!dir.join("test.collage.part").exists());
    assert_eq!(load(&file).unwrap(), with_ids(project));
    // Eine fremde Datei wird abgelehnt.
    std::fs::write(dir.join("fremd.collage"), b"\xff\xfe\x00 binaer").unwrap();
    assert!(matches!(
        load(&dir.join("fremd.collage")),
        Err(ProjectError::NotAProject)
    ));
    assert!(matches!(
        load(&dir.join("fehlt.collage")),
        Err(ProjectError::Io(_))
    ));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn moved_folders_are_found_through_relative_paths() {
    let root = std::env::temp_dir().join(format!("collage-move-{}", std::process::id()));
    let old = root.join("alt");
    std::fs::create_dir_all(old.join("fotos")).unwrap();
    std::fs::write(old.join("fotos/a.jpg"), b"x").unwrap();
    let mut project = Project::default();
    project
        .images
        .push(ProjectImage::new(old.join("fotos/a.jpg")));
    save(&project, &old.join("p.collage")).unwrap();

    // Ganzen Ordner verschieben.
    let new = root.join("neu");
    std::fs::rename(&old, &new).unwrap();
    let loaded = load(&new.join("p.collage")).unwrap();
    assert_eq!(
        loaded.images[0].path,
        std::fs::canonicalize(new.join("fotos/a.jpg")).unwrap()
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn autosave_round_trip_and_cleanup() {
    let dir = std::env::temp_dir().join(format!("collage-auto-{}", std::process::id()));
    let file = dir.join("sub").join("autosave.collage");
    write_autosave(&sample(), &file).unwrap();
    assert_eq!(load(&file).unwrap(), with_ids(sample()));
    remove_autosave(&file);
    assert!(!file.exists());
    // Doppeltes Entfernen ist harmlos.
    remove_autosave(&file);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn equality_detects_changes() {
    let a = sample();
    let mut b = sample();
    assert_eq!(a, b);
    b.images[0].placement.flip_v = true;
    assert_ne!(a, b);
}

#[test]
fn cells_round_trip_and_bad_cells_are_rejected() {
    let text = to_text(&sample(), None);
    assert!(text.contains("cells = 0,0,0.37,1;0.37,0,0.63,1"));
    assert_eq!(from_text(&text, None).unwrap().cells, sample().cells);

    // Ohne Eintrag bleibt das Layout unverändert.
    let plain = from_text("collage-project 1\nseed = 3\n", None).unwrap();
    assert_eq!(plain.cells, None);

    // Werte außerhalb werden begrenzt, unbrauchbare Zellen sind ein Fehler mit Zeilennummer.
    let clamped = from_text("collage-project 1\ncells = -1,0,2,1\n", None).unwrap();
    assert_eq!(clamped.cells, Some(vec![NRect::new(0.0, 0.0, 1.0, 1.0)]));
    for bad in ["1,2,3", "a,b,c,d", "0,0,0,1", "0,0,nan,1", ";"] {
        let text = format!("collage-project 1\ncells = {bad}\n");
        assert!(
            matches!(
                from_text(&text, None),
                Err(ProjectError::Syntax { line, .. }) if line >= 1
            ),
            "{bad}"
        );
    }
}

#[test]
fn text_box_is_off_unless_saved_and_values_are_limited() {
    let plain = from_text("collage-project 1\n[text]\ntext = a\n", None).unwrap();
    let t = &plain.texts[0];
    assert!(!t.bg_on && !t.border_on);

    let text = "collage-project 1\n[text]\ntext = a\npadding = 99\nbackground = #ffffff80\nborder_color = #000000ff\nborder_width = 50\n";
    let t = &from_text(text, None).unwrap().texts[0];
    assert_eq!(t.padding, collage_core::TEXT_PADDING_MAX);
    assert!(t.bg_on && t.bg_color.a == 0x80);
    assert!(t.border_on && t.border_width == collage_core::TEXT_BORDER_MAX);

    // Nur eine Rahmenstärke ohne Farbe schaltet den Rahmen nicht ein.
    let width_only = "collage-project 1\n[text]\ntext = a\nborder_width = 1\n";
    assert!(!from_text(width_only, None).unwrap().texts[0].border_on);
}

#[test]
fn passport_round_trip_and_bad_value() {
    let text = to_text(&sample(), None);
    assert!(text.contains("passport = 1000,1500,350,450,2,3,0,0,150,75,1"));
    assert_eq!(from_text(&text, None).unwrap().passport, sample().passport);
    assert_eq!(
        from_text("collage-project 1\n", None).unwrap().passport,
        None
    );
    assert!(matches!(
        from_text("collage-project 1\npassport = 1,2\n", None),
        Err(ProjectError::Syntax { line, .. }) if line >= 1
    ));
}
