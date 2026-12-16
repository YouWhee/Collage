//! Zwischenspeicher für Vorschau-Proxys.
//!
//! Das Thumbnail (200 px) reicht für die Seitenleiste und kleine Flächen. Wird ein Bild in der
//! Vorschau größer dargestellt, lädt ein Worker einen Proxy in Stufen (512, 1024, 2048 px).
//! Proxys liegen als GPU-Textur; überschreitet ihre Summe das Budget, werden die am längsten
//! nicht benutzten verworfen (und bei Bedarf neu geladen). Der Export nutzt immer das Original.

use std::collections::HashMap;

use collage_core::AssetId;
use eframe::egui::TextureHandle;

/// Verfügbare Proxy-Stufen (maximale Kantenlänge in Pixeln).
pub const LEVELS: [u32; 3] = [512, 1024, 2048];

/// Obergrenze für die Summe aller Proxy-Texturen (RGBA, 4 Byte pro Pixel).
const BUDGET_BYTES: usize = 384 * 1024 * 1024;

struct Proxy {
    texture: TextureHandle,
    level: u32,
    bytes: usize,
    last_used: u64,
}

#[derive(Default)]
pub struct ProxyCache {
    entries: HashMap<AssetId, Proxy>,
    /// Angeforderte, noch nicht angekommene Stufen. `u32::MAX` markiert einen Fehlschlag.
    pending: HashMap<AssetId, u32>,
}

impl ProxyCache {
    /// Kleinste Stufe, die `needed_px` Pixel liefert (sonst die größte).
    pub fn level_for(needed_px: f32) -> u32 {
        LEVELS
            .iter()
            .copied()
            .find(|level| *level as f32 >= needed_px)
            .unwrap_or(LEVELS[LEVELS.len() - 1])
    }

    /// Gibt die vorhandene Textur zurück und merkt sich die Benutzung für die Verdrängung.
    pub fn texture(&mut self, id: AssetId, frame: u64) -> Option<TextureHandle> {
        let entry = self.entries.get_mut(&id)?;
        entry.last_used = frame;
        Some(entry.texture.clone())
    }

    /// Muss die Stufe `level` noch angefordert werden?
    pub fn needs_request(&self, id: AssetId, level: u32) -> bool {
        let have = self.entries.get(&id).map_or(0, |e| e.level);
        let waiting = self.pending.get(&id).copied().unwrap_or(0);
        have < level && waiting < level
    }

    pub fn mark_pending(&mut self, id: AssetId, level: u32) {
        self.pending.insert(id, level);
    }

    /// Das Laden ist fehlgeschlagen; es wird nicht erneut versucht.
    pub fn mark_failed(&mut self, id: AssetId) {
        self.pending.insert(id, u32::MAX);
    }

    pub fn insert(
        &mut self,
        id: AssetId,
        level: u32,
        texture: TextureHandle,
        bytes: usize,
        frame: u64,
    ) {
        if self.pending.get(&id).is_some_and(|p| *p <= level) {
            self.pending.remove(&id);
        }
        // Eine spät eintreffende kleinere Stufe ersetzt keine bessere.
        if self.entries.get(&id).is_some_and(|e| e.level > level) {
            return;
        }
        self.entries.insert(
            id,
            Proxy {
                texture,
                level,
                bytes,
                last_used: frame,
            },
        );
    }

    pub fn remove(&mut self, id: AssetId) {
        self.entries.remove(&id);
        self.pending.remove(&id);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.pending.clear();
    }

    /// Verwirft die am längsten nicht benutzten Proxys, bis das Budget eingehalten ist.
    /// Proxys, die im aktuellen Bild gezeichnet wurden, bleiben erhalten.
    pub fn evict(&mut self, frame: u64) {
        let mut total: usize = self.entries.values().map(|e| e.bytes).sum();
        if total <= BUDGET_BYTES {
            return;
        }
        let mut order: Vec<(u64, AssetId)> = self
            .entries
            .iter()
            .filter(|(_, e)| e.last_used < frame)
            .map(|(id, e)| (e.last_used, *id))
            .collect();
        order.sort_unstable();
        for (_, id) in order {
            if total <= BUDGET_BYTES {
                break;
            }
            if let Some(entry) = self.entries.remove(&id) {
                total -= entry.bytes;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_selection() {
        assert_eq!(ProxyCache::level_for(100.0), 512);
        assert_eq!(ProxyCache::level_for(512.0), 512);
        assert_eq!(ProxyCache::level_for(513.0), 1024);
        assert_eq!(ProxyCache::level_for(2048.0), 2048);
        assert_eq!(ProxyCache::level_for(9000.0), 2048);
    }

    #[test]
    fn request_bookkeeping() {
        let mut cache = ProxyCache::default();
        assert!(cache.needs_request(1, 512));
        cache.mark_pending(1, 512);
        assert!(!cache.needs_request(1, 512));
        // Eine höhere Stufe darf zusätzlich angefordert werden.
        assert!(cache.needs_request(1, 1024));
        cache.mark_failed(1);
        assert!(!cache.needs_request(1, 2048));
        cache.remove(1);
        assert!(cache.needs_request(1, 512));
    }
}
