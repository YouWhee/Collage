//! Text-Codec der Projektdatei.

use std::path::{Path, PathBuf};

use collage_core::{
    Background, CornerStyle, FitMode, Gradient, Placement, Ratio, Rgba, Style, TextAlign, TextItem,
    TextKind, BORDER_MAX, GAP_MAX, MARGIN_MAX, RADIUS_MAX, SHADOW_BLUR_MAX, SHADOW_OFFSET_MAX,
    TEXT_BORDER_MAX, TEXT_PADDING_MAX, TEXT_SIZE_MAX, TEXT_SIZE_MIN,
};
use collage_layout::{LayoutKind, NRect};

use crate::paths::{relative_path, resolve};
use crate::{Project, ProjectError, ProjectImage, FORMAT_VERSION};

const MAGIC: &str = "collage-project";

// ------------------------------------------------------------------------- Maskierung

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

// --------------------------------------------------------------------------- Schreiben

struct Writer {
    out: String,
}

impl Writer {
    fn section(&mut self, name: &str) {
        self.out.push('\n');
        self.out.push('[');
        self.out.push_str(name);
        self.out.push_str("]\n");
    }

    fn kv(&mut self, key: &str, value: impl std::fmt::Display) {
        self.out
            .push_str(&format!("{key} = {}\n", escape(&value.to_string())));
    }

    fn path(&mut self, key: &str, path: &Path, base: Option<&Path>) {
        self.kv(key, path.display());
        if let Some(rel) = base.and_then(|b| relative_path(path, b)) {
            self.kv(&format!("{key}_rel"), rel.display());
        }
    }
}

fn color_text(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
}

fn background_text(background: &Background) -> String {
    match background {
        Background::Solid(c) => format!("solid {}", color_text(*c)),
        Background::Gradient(g) => format!(
            "gradient {} {} {}",
            color_text(g.from),
            color_text(g.to),
            g.angle
        ),
        Background::Transparent => "transparent".to_owned(),
        Background::Image => "image".to_owned(),
    }
}

pub fn write(project: &Project, base: Option<&Path>) -> String {
    let mut w = Writer {
        out: format!("{MAGIC} {FORMAT_VERSION}\n"),
    };
    w.kv(
        "ratio",
        format!("{}:{}", project.ratio.w(), project.ratio.h()),
    );
    w.kv("layout", project.layout.id());
    w.kv("seed", project.seed);
    if let Some(cells) = &project.cells {
        let text: Vec<String> = cells
            .iter()
            .map(|c| format!("{},{},{},{}", c.x, c.y, c.w, c.h))
            .collect();
        w.kv("cells", text.join(";"));
    }
    if let Some(sheet) = &project.passport {
        w.kv("passport", sheet.to_text());
    }

    let s = &project.style;
    w.section("style");
    w.kv("border_width", s.border_width);
    w.kv("border_color", color_text(s.border_color));
    w.kv(
        "corners",
        match s.corners {
            CornerStyle::Square => "square",
            CornerStyle::Rounded => "rounded",
        },
    );
    w.kv("corner_radius", s.corner_radius);
    w.kv("gap_linked", s.gap_linked);
    w.kv("gap_x", s.gap_x);
    w.kv("gap_y", s.gap_y);
    w.kv("margin_linked", s.margin_linked);
    w.kv(
        "margin",
        format!(
            "{} {} {} {}",
            s.margin[0], s.margin[1], s.margin[2], s.margin[3]
        ),
    );
    w.kv("shadow", s.shadow.enabled);
    w.kv("shadow_offset_x", s.shadow.offset_x);
    w.kv("shadow_offset_y", s.shadow.offset_y);
    w.kv("shadow_blur", s.shadow.blur);
    w.kv("shadow_opacity", s.shadow.opacity);
    w.kv("shadow_color", color_text(s.shadow.color));
    w.kv("background", background_text(&s.background));
    if let Some(path) = &project.background_image {
        w.path("background_image", path, base);
    }

    for image in &project.images {
        w.section("image");
        w.path("path", &image.path, base);
        let p = &image.placement;
        w.kv(
            "mode",
            match p.mode {
                FitMode::Fill => "fill",
                FitMode::Fit => "fit",
            },
        );
        w.kv("zoom", p.zoom);
        w.kv("offset_x", p.offset_x);
        w.kv("offset_y", p.offset_y);
        w.kv("rotation", p.rotation);
        w.kv("flip_h", p.flip_h);
        w.kv("flip_v", p.flip_v);
        if let Some(v) = image.border_width {
            w.kv("border_width", v);
        }
        if let Some(v) = image.corner_radius {
            w.kv("corner_radius", v);
        }
    }

    for text in &project.texts {
        w.section("text");
        w.kv("text", &text.text);
        if let Some(font) = &text.font {
            w.kv("font", font);
        }
        w.kv("size", text.size);
        w.kv("color", color_text(text.color));
        w.kv("x", text.x);
        w.kv("y", text.y);
        w.kv(
            "align",
            match text.align {
                TextAlign::Left => "left",
                TextAlign::Center => "center",
                TextAlign::Right => "right",
            },
        );
        w.kv("padding", text.padding);
        if text.bg_on {
            w.kv("background", color_text(text.bg_color));
        }
        if text.border_on {
            w.kv("border_color", color_text(text.border_color));
            w.kv("border_width", text.border_width);
        }
    }
    w.out
}

// ---------------------------------------------------------------------------- Lesen

/// Liest `x,y,w,h;x,y,w,h;…`. Werte werden auf 0..=1 begrenzt; ungültige Größen sind ein Fehler.
fn parse_cells(value: &str) -> Option<Vec<NRect>> {
    let mut cells = Vec::new();
    for part in value.split(';').filter(|p| !p.trim().is_empty()) {
        let numbers: Vec<f32> = part
            .split(',')
            .map(|n| n.trim().parse::<f32>().ok().filter(|n| n.is_finite()))
            .collect::<Option<_>>()?;
        let [x, y, w, h] = numbers[..] else {
            return None;
        };
        let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        let (w, h) = (w.clamp(0.0, 1.0 - x), h.clamp(0.0, 1.0 - y));
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        cells.push(NRect::new(x, y, w, h));
    }
    (!cells.is_empty()).then_some(cells)
}

struct Section {
    name: String,
    line: usize,
    entries: Vec<(String, String)>,
}

impl Section {
    fn get(&self, key: &str) -> Option<&str> {
        // Bei doppelten Schlüsseln gilt der letzte.
        self.entries
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Zeilennummern der Einträge werden nicht einzeln gespeichert; der Abschnittsanfang genügt.
    fn err(&self, key: &str, what: &str) -> ProjectError {
        ProjectError::Syntax {
            line: self.line,
            message: format!("invalid {what} for '{key}'"),
        }
    }

    fn number(&self, key: &str) -> Result<Option<f32>, ProjectError> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => v
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|n| n.is_finite())
                .map(Some)
                .ok_or_else(|| self.err(key, "number")),
        }
    }

    fn flag(&self, key: &str) -> Result<Option<bool>, ProjectError> {
        match self.get(key).map(str::trim) {
            None => Ok(None),
            Some("true") => Ok(Some(true)),
            Some("false") => Ok(Some(false)),
            Some(_) => Err(self.err(key, "yes/no value")),
        }
    }

    fn color(&self, key: &str) -> Result<Option<Rgba>, ProjectError> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => parse_color(v.trim())
                .map(Some)
                .ok_or_else(|| self.err(key, "color")),
        }
    }
}

fn parse_color(text: &str) -> Option<Rgba> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 8 || !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(Rgba {
        r: byte(0)?,
        g: byte(2)?,
        b: byte(4)?,
        a: byte(6)?,
    })
}

fn parse_sections(text: &str) -> Result<Vec<Section>, ProjectError> {
    let mut lines = text.lines().enumerate();
    let header = lines
        .by_ref()
        .map(|(n, l)| (n + 1, l.trim()))
        .find(|(_, l)| !l.is_empty())
        .ok_or(ProjectError::NotAProject)?
        .1;
    let version: u32 = header
        .strip_prefix(MAGIC)
        .map(str::trim)
        .and_then(|v| v.parse().ok())
        .ok_or(ProjectError::NotAProject)?;
    if version > FORMAT_VERSION {
        return Err(ProjectError::TooNew(version));
    }

    let mut sections = vec![Section {
        name: String::new(),
        line: 1,
        entries: Vec::new(),
    }];
    for (index, raw) in lines {
        let number = index + 1;
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(name) = trimmed.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            sections.push(Section {
                name: name.trim().to_owned(),
                line: number,
                entries: Vec::new(),
            });
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(ProjectError::Syntax {
                line: number,
                message: "expected 'key = value'".to_owned(),
            });
        };
        let value = value.strip_prefix(' ').unwrap_or(value);
        if let Some(section) = sections.last_mut() {
            section
                .entries
                .push((key.trim().to_owned(), unescape(value)));
        }
    }
    Ok(sections)
}

fn parse_style(section: &Section) -> Result<Style, ProjectError> {
    let mut s = Style::default();
    if let Some(v) = section.number("border_width")? {
        s.border_width = v.clamp(0.0, BORDER_MAX);
    }
    if let Some(v) = section.color("border_color")? {
        s.border_color = v;
    }
    match section.get("corners").map(str::trim) {
        Some("square") => s.corners = CornerStyle::Square,
        Some("rounded") => s.corners = CornerStyle::Rounded,
        Some(_) => return Err(section.err("corners", "value")),
        None => {}
    }
    if let Some(v) = section.number("corner_radius")? {
        s.corner_radius = v.clamp(0.0, RADIUS_MAX);
    }
    if let Some(v) = section.flag("gap_linked")? {
        s.gap_linked = v;
    }
    if let Some(v) = section.number("gap_x")? {
        s.gap_x = v.clamp(0.0, GAP_MAX);
    }
    if let Some(v) = section.number("gap_y")? {
        s.gap_y = v.clamp(0.0, GAP_MAX);
    }
    if let Some(v) = section.flag("margin_linked")? {
        s.margin_linked = v;
    }
    if let Some(v) = section.get("margin") {
        let parts: Vec<f32> = v
            .split_whitespace()
            .filter_map(|p| p.parse::<f32>().ok())
            .filter(|n| n.is_finite())
            .collect();
        if parts.len() != 4 {
            return Err(section.err("margin", "list of four numbers"));
        }
        for (slot, value) in s.margin.iter_mut().zip(parts) {
            *slot = value.clamp(0.0, MARGIN_MAX);
        }
    }
    if let Some(v) = section.flag("shadow")? {
        s.shadow.enabled = v;
    }
    if let Some(v) = section.number("shadow_offset_x")? {
        s.shadow.offset_x = v.clamp(-SHADOW_OFFSET_MAX, SHADOW_OFFSET_MAX);
    }
    if let Some(v) = section.number("shadow_offset_y")? {
        s.shadow.offset_y = v.clamp(-SHADOW_OFFSET_MAX, SHADOW_OFFSET_MAX);
    }
    if let Some(v) = section.number("shadow_blur")? {
        s.shadow.blur = v.clamp(0.0, SHADOW_BLUR_MAX);
    }
    if let Some(v) = section.number("shadow_opacity")? {
        s.shadow.opacity = v.clamp(0.0, 1.0);
    }
    if let Some(v) = section.color("shadow_color")? {
        s.shadow.color = v;
    }
    if let Some(v) = section.get("background") {
        s.background =
            parse_background(v.trim()).ok_or_else(|| section.err("background", "value"))?;
    }
    Ok(s)
}

fn parse_background(text: &str) -> Option<Background> {
    let mut parts = text.split_whitespace();
    match parts.next()? {
        "solid" => Some(Background::Solid(parse_color(parts.next()?)?)),
        "gradient" => {
            let from = parse_color(parts.next()?)?;
            let to = parse_color(parts.next()?)?;
            let angle: f32 = parts.next()?.parse().ok().filter(|a: &f32| a.is_finite())?;
            Some(Background::Gradient(Gradient {
                from,
                to,
                angle: angle.rem_euclid(360.0),
            }))
        }
        "transparent" => Some(Background::Transparent),
        "image" => Some(Background::Image),
        _ => None,
    }
}

fn read_path(section: &Section, key: &str, base: Option<&Path>) -> Option<PathBuf> {
    let absolute = PathBuf::from(section.get(key)?);
    let relative = section.get(&format!("{key}_rel")).map(PathBuf::from);
    Some(resolve(&absolute, relative.as_deref(), base))
}

fn parse_image(
    section: &Section,
    base: Option<&Path>,
) -> Result<Option<ProjectImage>, ProjectError> {
    let Some(path) = read_path(section, "path", base) else {
        // Ein Bild ohne Pfad kann nicht wiederhergestellt werden.
        return Ok(None);
    };
    let mut p = Placement::default();
    match section.get("mode").map(str::trim) {
        Some("fit") => p.set_mode(FitMode::Fit),
        Some("fill") | None => {}
        Some(_) => return Err(section.err("mode", "value")),
    }
    if let Some(v) = section.number("zoom")? {
        p.set_zoom(v);
    }
    if let Some(v) = section.number("offset_x")? {
        p.offset_x = v.clamp(-2.0, 2.0);
    }
    if let Some(v) = section.number("offset_y")? {
        p.offset_y = v.clamp(-2.0, 2.0);
    }
    if let Some(v) = section.number("rotation")? {
        p.set_rotation(v);
    }
    p.flip_h = section.flag("flip_h")?.unwrap_or(false);
    p.flip_v = section.flag("flip_v")?.unwrap_or(false);
    Ok(Some(ProjectImage {
        path,
        placement: p,
        border_width: section
            .number("border_width")?
            .map(|v| v.clamp(0.0, BORDER_MAX)),
        corner_radius: section
            .number("corner_radius")?
            .map(|v| v.clamp(0.0, RADIUS_MAX)),
    }))
}

fn parse_text(section: &Section) -> Result<TextItem, ProjectError> {
    let mut t = TextItem::from_kind(
        0,
        TextKind::Free,
        section.get("text").unwrap_or("").to_owned(),
    );
    t.font = section
        .get("font")
        .filter(|f| !f.is_empty())
        .map(str::to_owned);
    if let Some(v) = section.number("size")? {
        t.size = v.clamp(TEXT_SIZE_MIN, TEXT_SIZE_MAX);
    }
    if let Some(v) = section.color("color")? {
        t.color = v;
    }
    if let Some(v) = section.number("x")? {
        t.x = v.clamp(0.0, 1.0);
    }
    if let Some(v) = section.number("y")? {
        t.y = v.clamp(0.0, 1.0);
    }
    match section.get("align").map(str::trim) {
        Some("left") => t.align = TextAlign::Left,
        Some("center") => t.align = TextAlign::Center,
        Some("right") => t.align = TextAlign::Right,
        Some(_) => return Err(section.err("align", "value")),
        None => {}
    }
    if let Some(v) = section.number("padding")? {
        t.padding = v.clamp(0.0, TEXT_PADDING_MAX);
    }
    if let Some(v) = section.color("background")? {
        t.bg_on = true;
        t.bg_color = v;
    }
    if let Some(v) = section.color("border_color")? {
        t.border_on = true;
        t.border_color = v;
    }
    if let Some(v) = section.number("border_width")? {
        t.border_width = v.clamp(0.0, TEXT_BORDER_MAX);
    }
    Ok(t)
}

pub fn read(text: &str, base: Option<&Path>) -> Result<Project, ProjectError> {
    let sections = parse_sections(text)?;
    let mut project = Project::default();

    let global = &sections[0];
    if let Some(v) = global.get("ratio") {
        let parsed = v
            .split_once(':')
            .and_then(|(w, h)| Ratio::new(w.trim().parse().ok()?, h.trim().parse().ok()?));
        project.ratio = parsed.ok_or_else(|| global.err("ratio", "value"))?;
    }
    if let Some(v) = global.get("layout") {
        // Unbekannte Varianten (z. B. aus einer anderen Version) fallen auf das Raster zurück.
        project.layout = LayoutKind::from_id(v.trim()).unwrap_or(LayoutKind::Grid);
    }
    if let Some(v) = global.get("seed") {
        project.seed = v.trim().parse().map_err(|_| global.err("seed", "number"))?;
    }

    if let Some(v) = global.get("cells") {
        project.cells = Some(parse_cells(v).ok_or_else(|| global.err("cells", "cell list"))?);
    }

    if let Some(v) = global.get("passport") {
        project.passport = Some(
            collage_core::PassportSheet::from_text(v)
                .ok_or_else(|| global.err("passport", "passport settings"))?,
        );
    }

    for section in &sections[1..] {
        match section.name.as_str() {
            "style" => {
                project.style = parse_style(section)?;
                project.background_image = read_path(section, "background_image", base);
            }
            "image" => {
                if let Some(image) = parse_image(section, base)? {
                    project.images.push(image);
                }
            }
            "text" => project.texts.push(parse_text(section)?),
            _ => {}
        }
    }
    Ok(project)
}
