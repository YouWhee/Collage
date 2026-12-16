//! Bereiche des Inspektors für die Gestaltung: Rahmen und Abstände, Hintergrund,
//! Bildausschnitt des gewählten Bildes und Texte.

use collage_core::{
    tr, Background, ColorPreset, CornerStyle, FitMode, Gradient, GradientPreset, Key, Rgba, Style,
    StylePreset, TextAlign, TextKind, BORDER_MAX, GAP_MAX, MARGIN_MAX, RADIUS_MAX, SHADOW_BLUR_MAX,
    SHADOW_OFFSET_MAX, TEXT_BORDER_MAX, TEXT_PADDING_MAX, TEXT_SIZE_MAX, TEXT_SIZE_MIN, ZOOM_MAX,
};
use eframe::egui::{self, Color32};

use crate::app::CollageApp;
use crate::ui::names::{color_preset_name, gradient_preset_name, style_preset_name};

fn header(ui: &mut egui::Ui, title: &str) -> egui::CollapsingHeader {
    let _ = ui;
    egui::CollapsingHeader::new(egui::RichText::new(title).strong())
}

/// Farbwähler für eine [`Rgba`]-Farbe (ohne Transparenz). Gibt `true` zurück, wenn sie geändert wurde.
fn color_edit(ui: &mut egui::Ui, color: &mut Rgba) -> bool {
    let mut c32 = Color32::from_rgb(color.r, color.g, color.b);
    let changed = egui::color_picker::color_edit_button_srgba(
        ui,
        &mut c32,
        egui::color_picker::Alpha::Opaque,
    )
    .changed();
    if changed {
        *color = Rgba::rgb(c32.r(), c32.g(), c32.b()).with_alpha(color.a);
    }
    changed
}

/// Farbwähler mit Deckkraft (für Hintergründe mit Transparenz).
fn color_edit_alpha(ui: &mut egui::Ui, color: &mut Rgba) -> bool {
    let mut c32 = Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a);
    let changed = egui::color_picker::color_edit_button_srgba(
        ui,
        &mut c32,
        egui::color_picker::Alpha::OnlyBlend,
    )
    .changed();
    if changed {
        let [r, g, b, a] = c32.to_srgba_unmultiplied();
        *color = Rgba { r, g, b, a };
    }
    changed
}

/// Schieberegler in Prozent der langen Kante.
fn percent_slider(ui: &mut egui::Ui, label: &str, value: &mut f32, max: f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(
            egui::Slider::new(value, 0.0..=max)
                .suffix(" %")
                .max_decimals(1),
        );
    });
}

// ------------------------------------------------------------ Rahmen und Abstände

pub fn style_section(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    header(ui, tr(lang, Key::SectionStyle))
        .default_open(true)
        .show(ui, |ui| {
            ui.label(tr(lang, Key::StylePresetLabel));
            ui.horizontal_wrapped(|ui| {
                for preset in StylePreset::ALL {
                    if ui.button(style_preset_name(lang, preset)).clicked() {
                        let keep_image = app.design.style.background == Background::Image;
                        app.design.style = Style::from_preset(preset);
                        if keep_image && app.design.background_image.is_some() {
                            app.design.style.background = Background::Image;
                        }
                    }
                }
            });
            ui.separator();

            let style = &mut app.design.style;

            percent_slider(
                ui,
                tr(lang, Key::BorderWidth),
                &mut style.border_width,
                BORDER_MAX,
            );
            ui.horizontal(|ui| {
                ui.label(tr(lang, Key::BorderColor));
                color_edit(ui, &mut style.border_color);
            });

            ui.horizontal(|ui| {
                ui.label(tr(lang, Key::CornersLabel));
                if ui
                    .selectable_label(
                        style.corners == CornerStyle::Square,
                        tr(lang, Key::CornerSquare),
                    )
                    .clicked()
                {
                    style.corners = CornerStyle::Square;
                }
                if ui
                    .selectable_label(
                        style.corners == CornerStyle::Rounded,
                        tr(lang, Key::CornerRounded),
                    )
                    .clicked()
                {
                    style.corners = CornerStyle::Rounded;
                    if style.corner_radius <= 0.0 {
                        style.corner_radius = 2.0;
                    }
                }
            });
            if style.corners == CornerStyle::Rounded {
                percent_slider(
                    ui,
                    tr(lang, Key::CornerRadius),
                    &mut style.corner_radius,
                    RADIUS_MAX,
                );
            }

            ui.separator();
            ui.label(egui::RichText::new(tr(lang, Key::GapLabel)).strong());
            ui.checkbox(&mut style.gap_linked, tr(lang, Key::Uniform));
            if style.gap_linked {
                percent_slider(ui, "", &mut style.gap_x, GAP_MAX);
                style.gap_y = style.gap_x;
            } else {
                percent_slider(ui, tr(lang, Key::Horizontal), &mut style.gap_x, GAP_MAX);
                percent_slider(ui, tr(lang, Key::Vertical), &mut style.gap_y, GAP_MAX);
            }

            ui.separator();
            ui.label(egui::RichText::new(tr(lang, Key::MarginLabel)).strong());
            ui.checkbox(&mut style.margin_linked, tr(lang, Key::Uniform));
            if style.margin_linked {
                percent_slider(ui, "", &mut style.margin[0], MARGIN_MAX);
            } else {
                let labels = [
                    Key::MarginTop,
                    Key::MarginRight,
                    Key::MarginBottom,
                    Key::MarginLeft,
                ];
                for (value, key) in style.margin.iter_mut().zip(labels) {
                    percent_slider(ui, tr(lang, key), value, MARGIN_MAX);
                }
            }

            ui.separator();
            ui.checkbox(&mut style.shadow.enabled, tr(lang, Key::ShadowEnable));
            if style.shadow.enabled {
                let shadow = &mut style.shadow;
                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::ShadowOffsetX));
                    ui.add(
                        egui::Slider::new(
                            &mut shadow.offset_x,
                            -SHADOW_OFFSET_MAX..=SHADOW_OFFSET_MAX,
                        )
                        .max_decimals(1),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::ShadowOffsetY));
                    ui.add(
                        egui::Slider::new(
                            &mut shadow.offset_y,
                            -SHADOW_OFFSET_MAX..=SHADOW_OFFSET_MAX,
                        )
                        .max_decimals(1),
                    );
                });
                percent_slider(
                    ui,
                    tr(lang, Key::ShadowBlur),
                    &mut shadow.blur,
                    SHADOW_BLUR_MAX,
                );
                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::ShadowOpacity));
                    ui.add(egui::Slider::new(&mut shadow.opacity, 0.0..=1.0).max_decimals(2));
                });
                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::ColorLabel));
                    color_edit(ui, &mut shadow.color);
                });
            }
            ui.add_space(6.0);
        });
}

// -------------------------------------------------------------------- Hintergrund

pub fn background_section(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    header(ui, tr(lang, Key::SectionBackground))
        .default_open(false)
        .show(ui, |ui| {
            let current = app.design.style.background;
            let is_solid = matches!(current, Background::Solid(_));
            let is_gradient = matches!(current, Background::Gradient(_));
            let is_transparent = matches!(current, Background::Transparent);
            let is_image = matches!(current, Background::Image);

            let mut new_background: Option<Background> = None;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(is_solid, tr(lang, Key::BgSolid))
                    .clicked()
                    && !is_solid
                {
                    new_background = Some(Background::Solid(Rgba::WHITE));
                }
                if ui
                    .selectable_label(is_gradient, tr(lang, Key::BgGradient))
                    .clicked()
                    && !is_gradient
                {
                    new_background = Some(Background::Gradient(GradientPreset::Dusk.gradient()));
                }
                if ui
                    .selectable_label(is_transparent, tr(lang, Key::BgTransparent))
                    .clicked()
                {
                    new_background = Some(Background::Transparent);
                }
                if ui
                    .selectable_label(is_image, tr(lang, Key::BgImage))
                    .clicked()
                    && !is_image
                {
                    if app.design.background_image.is_some() {
                        new_background = Some(Background::Image);
                    } else {
                        app.open_background_dialog(&ui.ctx().clone());
                    }
                }
            });
            if let Some(background) = new_background {
                app.design.style.background = background;
            }

            match &mut app.design.style.background {
                Background::Solid(color) => {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, Key::ColorLabel));
                        color_edit(ui, color);
                    });
                    ui.label(tr(lang, Key::BgPresets));
                    ui.horizontal_wrapped(|ui| {
                        for preset in ColorPreset::ALL {
                            if ui.button(color_preset_name(lang, preset)).clicked() {
                                *color = preset.rgba();
                            }
                        }
                    });
                }
                Background::Gradient(gradient) => {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, Key::BgFrom));
                        color_edit(ui, &mut gradient.from);
                        ui.label(tr(lang, Key::BgTo));
                        color_edit(ui, &mut gradient.to);
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, Key::BgAngle));
                        ui.add(
                            egui::Slider::new(&mut gradient.angle, 0.0..=360.0)
                                .suffix(" °")
                                .max_decimals(0),
                        );
                    });
                    ui.label(tr(lang, Key::BgPresets));
                    ui.horizontal_wrapped(|ui| {
                        for preset in GradientPreset::ALL {
                            if ui.button(gradient_preset_name(lang, preset)).clicked() {
                                let Gradient { from, to, angle } = preset.gradient();
                                *gradient = Gradient { from, to, angle };
                            }
                        }
                    });
                }
                Background::Transparent => {
                    ui.weak(tr(lang, Key::BgTransparentHint));
                }
                Background::Image => {}
            }

            if matches!(app.design.style.background, Background::Image) {
                match &app.design.background_image {
                    Some(path) => {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        ui.add(egui::Label::new(name).wrap_mode(egui::TextWrapMode::Wrap));
                    }
                    None => {
                        ui.weak(tr(lang, Key::BgNoImage));
                    }
                }
                ui.horizontal(|ui| {
                    let choose = ui.add_enabled(
                        !app.dialog_open(),
                        egui::Button::new(tr(lang, Key::BgChooseImage)),
                    );
                    if choose.clicked() {
                        app.open_background_dialog(&ui.ctx().clone());
                    }
                    if ui.button(tr(lang, Key::BgRemoveImage)).clicked() {
                        app.clear_background_image();
                    }
                });
            }
            ui.add_space(6.0);
        });
}

// ----------------------------------------------------------------- Bildausschnitt

pub fn crop_section(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    header(ui, tr(lang, Key::SectionCrop))
        .default_open(true)
        .show(ui, |ui| {
            let Some(id) = app.selected.filter(|id| app.assets.get(*id).is_some()) else {
                ui.weak(tr(lang, Key::InspectorNoSelection));
                return;
            };

            let mut placement = app.design.placement(id);
            let before = placement;

            ui.horizontal(|ui| {
                ui.label(tr(lang, Key::CropMode));
                if ui
                    .selectable_label(placement.mode == FitMode::Fill, tr(lang, Key::FitFill))
                    .clicked()
                {
                    placement.set_mode(FitMode::Fill);
                }
                if ui
                    .selectable_label(placement.mode == FitMode::Fit, tr(lang, Key::FitFit))
                    .clicked()
                {
                    placement.set_mode(FitMode::Fit);
                }
            });

            ui.horizontal(|ui| {
                ui.label(tr(lang, Key::CropZoom));
                let mut zoom = placement.zoom;
                let range = placement.zoom_min()..=ZOOM_MAX;
                if ui
                    .add(
                        egui::Slider::new(&mut zoom, range)
                            .logarithmic(true)
                            .max_decimals(2),
                    )
                    .changed()
                {
                    placement.set_zoom(zoom);
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr(lang, Key::CropRotation));
                let mut rotation = placement.rotation;
                if ui
                    .add(
                        egui::Slider::new(&mut rotation, -180.0..=180.0)
                            .suffix(" °")
                            .max_decimals(1),
                    )
                    .changed()
                {
                    placement.set_rotation(rotation);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr(lang, Key::RotateLeft)).clicked() {
                    placement.rotate_by(-90.0);
                }
                if ui.button(tr(lang, Key::RotateRight)).clicked() {
                    placement.rotate_by(90.0);
                }
                if ui
                    .selectable_label(placement.flip_h, tr(lang, Key::FlipH))
                    .clicked()
                {
                    placement.flip_h = !placement.flip_h;
                }
                if ui
                    .selectable_label(placement.flip_v, tr(lang, Key::FlipV))
                    .clicked()
                {
                    placement.flip_v = !placement.flip_v;
                }
            });
            if ui
                .add_enabled(
                    !placement.is_default(),
                    egui::Button::new(tr(lang, Key::CropReset)),
                )
                .clicked()
            {
                placement = Default::default();
            }
            if placement != before {
                app.design.set_placement(id, placement);
            }

            // Position tauschen.
            if let Some(index) = app.assets.index_of(id) {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(index > 0, egui::Button::new(tr(lang, Key::SwapPrev)))
                        .clicked()
                    {
                        app.swap_images(index, index - 1);
                    }
                    let has_next = index + 1 < app.assets.len();
                    if ui
                        .add_enabled(has_next, egui::Button::new(tr(lang, Key::SwapNext)))
                        .clicked()
                    {
                        app.swap_images(index, index + 1);
                    }
                });
            }

            // Eigene Rahmenbreite und Eckenradius nur für dieses Bild.
            ui.separator();
            let mut own = app.design.override_of(id);
            let before_own = own;
            override_row(
                ui,
                tr(lang, Key::OwnBorder),
                &mut own.border_width,
                app.design.style.border_width,
                BORDER_MAX,
            );
            override_row(
                ui,
                tr(lang, Key::OwnRadius),
                &mut own.corner_radius,
                app.design.style.base_radius_l() * 100.0,
                RADIUS_MAX,
            );
            if own != before_own {
                app.design.set_override(id, own);
            }

            ui.add_space(4.0);
            ui.weak(tr(lang, Key::CropHint));
            ui.add_space(6.0);
        });
}

/// Zeile mit Kontrollkästchen und Regler für einen optionalen Einzelwert.
fn override_row(ui: &mut egui::Ui, label: &str, value: &mut Option<f32>, global: f32, max: f32) {
    ui.horizontal(|ui| {
        let mut enabled = value.is_some();
        if ui.checkbox(&mut enabled, label).changed() {
            *value = enabled.then_some(global.clamp(0.0, max));
        }
        if let Some(v) = value {
            ui.add(egui::Slider::new(v, 0.0..=max).suffix(" %").max_decimals(1));
        }
    });
}

// ------------------------------------------------------------------------- Texte

pub fn text_section(ui: &mut egui::Ui, app: &mut CollageApp) {
    let lang = app.lang;
    header(ui, tr(lang, Key::SectionTexts))
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (key, kind) in [
                    (Key::AddTitle, TextKind::Title),
                    (Key::AddSubtitle, TextKind::Subtitle),
                    (Key::AddFree, TextKind::Free),
                    (Key::AddDate, TextKind::Date),
                    (Key::AddLocation, TextKind::Location),
                ] {
                    if ui.button(tr(lang, key)).clicked() {
                        app.add_text(kind);
                    }
                }
            });

            if app.design.texts.is_empty() {
                ui.weak(tr(lang, Key::TextNone));
                return;
            }

            // Liste der Texte.
            let mut pick: Option<u64> = None;
            for item in &app.design.texts {
                let first_line = item.text.lines().next().unwrap_or("");
                let label: String = first_line.chars().take(28).collect();
                let label = if label.is_empty() {
                    "…".to_owned()
                } else {
                    label
                };
                if ui
                    .selectable_label(app.selected_text == Some(item.id), label)
                    .clicked()
                {
                    pick = Some(item.id);
                }
            }
            if pick.is_some() {
                app.selected_text = pick;
            }

            let Some(id) = app
                .selected_text
                .filter(|id| app.design.text(*id).is_some())
            else {
                return;
            };

            ui.separator();
            let mut remove = false;
            let fonts = &app.fonts;
            if let Some(item) = app.design.text_mut(id) {
                ui.label(tr(lang, Key::TextContent));
                ui.add(
                    egui::TextEdit::multiline(&mut item.text)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );

                ui.label(tr(lang, Key::TextFont));
                let selected_name = match &item.font {
                    Some(path) => fonts.display_name(path),
                    None => tr(lang, Key::TextFontDefault).to_owned(),
                };
                egui::ComboBox::from_id_salt("text_font")
                    .selected_text(selected_name)
                    .width(ui.available_width() - 8.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(item.font.is_none(), tr(lang, Key::TextFontDefault))
                            .clicked()
                        {
                            item.font = None;
                        }
                        for entry in &fonts.entries {
                            let selected = item.font.as_deref() == Some(entry.path.as_str());
                            if ui.selectable_label(selected, &entry.display).clicked() {
                                item.font = Some(entry.path.clone());
                            }
                        }
                    });

                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::TextSize));
                    ui.add(
                        egui::Slider::new(&mut item.size, TEXT_SIZE_MIN..=TEXT_SIZE_MAX)
                            .suffix(" %")
                            .max_decimals(1),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::ColorLabel));
                    color_edit(ui, &mut item.color);
                });
                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::TextPosX));
                    ui.add(egui::Slider::new(&mut item.x, 0.0..=1.0).max_decimals(2));
                });
                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::TextPosY));
                    ui.add(egui::Slider::new(&mut item.y, 0.0..=1.0).max_decimals(2));
                });
                ui.horizontal(|ui| {
                    ui.label(tr(lang, Key::TextAlignLabel));
                    for (key, align) in [
                        (Key::AlignLeft, TextAlign::Left),
                        (Key::AlignCenter, TextAlign::Center),
                        (Key::AlignRight, TextAlign::Right),
                    ] {
                        if ui
                            .selectable_label(item.align == align, tr(lang, key))
                            .clicked()
                        {
                            // Setzt Ausrichtung und Lage: links/rechts am Rand, Mitte zentriert.
                            item.align_to_canvas(align);
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut item.bg_on, tr(lang, Key::TextBackground));
                    if item.bg_on {
                        color_edit_alpha(ui, &mut item.bg_color);
                    }
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut item.border_on, tr(lang, Key::TextBorder));
                    if item.border_on {
                        color_edit(ui, &mut item.border_color);
                    }
                });
                if item.border_on {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, Key::TextBorderWidth));
                        ui.add(
                            egui::Slider::new(&mut item.border_width, 0.05..=TEXT_BORDER_MAX)
                                .suffix(" %")
                                .max_decimals(2),
                        );
                    });
                }
                if item.has_box() {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, Key::TextPadding));
                        ui.add(
                            egui::Slider::new(&mut item.padding, 0.0..=TEXT_PADDING_MAX)
                                .suffix(" %")
                                .max_decimals(1),
                        );
                    });
                }
                ui.separator();
                remove = ui.button(tr(lang, Key::TextRemove)).clicked();
            }
            if remove {
                app.remove_text(id);
            }

            ui.add_space(4.0);
            ui.weak(tr(lang, Key::TextHint));
            ui.add_space(6.0);
        });
}
