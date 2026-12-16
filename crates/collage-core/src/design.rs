//! Alles, was die Optik einer Collage bestimmt, abgesehen von Bildern, Format und Layout.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::asset::AssetId;
use crate::placement::Placement;
use crate::style::Style;
use crate::text::{TextItem, TextKind};

/// Einzelüberschreibungen pro Bild (optional).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ImageOverride {
    /// Rahmenbreite in Prozent der langen Kante.
    pub border_width: Option<f32>,
    /// Eckenradius in Prozent der langen Kante.
    pub corner_radius: Option<f32>,
}

impl ImageOverride {
    pub fn is_empty(&self) -> bool {
        self.border_width.is_none() && self.corner_radius.is_none()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Design {
    pub style: Style,
    pub texts: Vec<TextItem>,
    /// Hintergrundbild (wird nur verwendet, wenn der Hintergrund auf "Bild" steht).
    pub background_image: Option<PathBuf>,
    placements: HashMap<AssetId, Placement>,
    overrides: HashMap<AssetId, ImageOverride>,
    next_text_id: u64,
}

impl Design {
    pub fn placement(&self, id: AssetId) -> Placement {
        self.placements.get(&id).copied().unwrap_or_default()
    }

    /// Speichert den Ausschnitt; Standardwerte werden nicht gespeichert.
    pub fn set_placement(&mut self, id: AssetId, placement: Placement) {
        if placement.is_default() {
            self.placements.remove(&id);
        } else {
            self.placements.insert(id, placement);
        }
    }

    pub fn reset_placement(&mut self, id: AssetId) {
        self.placements.remove(&id);
    }

    pub fn override_of(&self, id: AssetId) -> ImageOverride {
        self.overrides.get(&id).copied().unwrap_or_default()
    }

    pub fn set_override(&mut self, id: AssetId, value: ImageOverride) {
        if value.is_empty() {
            self.overrides.remove(&id);
        } else {
            self.overrides.insert(id, value);
        }
    }

    /// Vergisst alle Einstellungen zu einem Bild (z. B. nach dem Entfernen oder Austauschen).
    pub fn forget_asset(&mut self, id: AssetId) {
        self.placements.remove(&id);
        self.overrides.remove(&id);
    }

    /// Anzahl gespeicherter Einzeleinstellungen (für Tests und Diagnose).
    pub fn stored_asset_settings(&self) -> usize {
        self.placements.len() + self.overrides.len()
    }

    pub fn add_text(&mut self, kind: TextKind, text: String) -> u64 {
        self.next_text_id += 1;
        let id = self.next_text_id;
        self.texts.push(TextItem::from_kind(id, kind, text));
        id
    }

    /// Ersetzt alle Texte (z. B. beim Öffnen eines Projekts). Die IDs werden neu vergeben, 1 bis n.
    pub fn set_texts(&mut self, texts: Vec<TextItem>) {
        self.texts = texts;
        for (index, item) in self.texts.iter_mut().enumerate() {
            item.id = index as u64 + 1;
        }
        self.next_text_id = self.texts.len() as u64;
    }

    pub fn remove_text(&mut self, id: u64) {
        self.texts.retain(|t| t.id != id);
    }

    pub fn text(&self, id: u64) -> Option<&TextItem> {
        self.texts.iter().find(|t| t.id == id)
    }

    pub fn text_mut(&mut self, id: u64) -> Option<&mut TextItem> {
        self.texts.iter_mut().find(|t| t.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_placement_is_not_stored() {
        let mut d = Design::default();
        let p = Placement {
            flip_h: true,
            ..Placement::default()
        };
        d.set_placement(7, p);
        assert_eq!(d.stored_asset_settings(), 1);
        assert_eq!(d.placement(7), p);
        d.set_placement(7, Placement::default());
        assert_eq!(d.stored_asset_settings(), 0);
        assert_eq!(d.placement(99), Placement::default());
    }

    #[test]
    fn set_texts_renumbers_and_continues() {
        let mut d = Design::default();
        let a = TextItem::from_kind(40, TextKind::Title, "A".into());
        let b = TextItem::from_kind(7, TextKind::Free, "B".into());
        d.set_texts(vec![a, b]);
        assert_eq!(d.texts.iter().map(|t| t.id).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(d.add_text(TextKind::Date, "C".into()), 3);
    }

    #[test]
    fn overrides_and_forget() {
        let mut d = Design::default();
        d.set_override(
            3,
            ImageOverride {
                border_width: Some(1.0),
                corner_radius: None,
            },
        );
        d.set_placement(
            3,
            Placement {
                rotation: 90.0,
                ..Placement::default()
            },
        );
        assert_eq!(d.override_of(3).border_width, Some(1.0));
        d.forget_asset(3);
        assert_eq!(d.stored_asset_settings(), 0);
        d.set_override(3, ImageOverride::default());
        assert_eq!(d.stored_asset_settings(), 0);
    }

    #[test]
    fn texts_get_unique_ids() {
        let mut d = Design::default();
        let a = d.add_text(TextKind::Title, "A".into());
        let b = d.add_text(TextKind::Date, "B".into());
        assert_ne!(a, b);
        d.remove_text(a);
        // IDs werden nicht wiederverwendet.
        let c = d.add_text(TextKind::Free, "C".into());
        assert!(c != a && c != b);
        assert_eq!(d.texts.len(), 2);
        d.text_mut(c).unwrap().text = "geändert".into();
        assert_eq!(d.text(c).unwrap().text, "geändert");
        assert!(d.text(a).is_none());
    }
}
