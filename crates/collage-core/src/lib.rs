//! `collage-core`: Datenmodell und Hilfsfunktionen.
//!
//! Dieses Crate hat bewusst **keine** Abhängigkeiten (weder GUI noch Bildverarbeitung),
//! damit es schnell kompiliert und leicht testbar bleibt.

pub mod aspect;
pub mod asset;
pub mod color;
pub mod design;
pub mod i18n;
pub mod passport;
pub mod placement;
pub mod presets;
pub mod style;
pub mod text;
pub mod util;

pub use aspect::{Ratio, STANDARD_RATIOS};
pub use asset::{Asset, AssetId, AssetList, AssetStatus};
pub use color::Rgba;
pub use design::{Design, ImageOverride};
pub use i18n::{tr, Key, Language};
pub use passport::{PassportSheet, Template as PassportTemplate};
pub use placement::{FitMode, Placement, ZOOM_MAX, ZOOM_MIN_FIT};
pub use presets::{default_presets, parse_presets, ParsedPresets, PlatformPreset};
pub use style::{
    Background, ColorPreset, CornerStyle, Gradient, GradientPreset, Shadow, Style, StylePreset,
    BORDER_MAX, GAP_MAX, MARGIN_MAX, RADIUS_MAX, SHADOW_BLUR_MAX, SHADOW_OFFSET_MAX,
};
pub use text::{
    snap_text, TextAlign, TextItem, TextKind, TextSnap, TEXT_BORDER_MAX, TEXT_EDGE,
    TEXT_PADDING_MAX, TEXT_SIZE_MAX, TEXT_SIZE_MIN,
};
pub use util::{format_bytes, today_text};
