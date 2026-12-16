//! Importierte Bilder ("Assets") und ihre Reihenfolge.
//!
//! Ein [`Asset`] ist nur eine *Referenz* auf eine Originaldatei plus Metadaten.
//! Die Originaldatei wird nie verändert oder kopiert.

use std::path::PathBuf;

/// Stabile, innerhalb einer Sitzung eindeutige Kennung eines Bildes.
pub type AssetId = u64;

/// Ladezustand eines Bildes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetStatus {
    /// Wird gerade im Hintergrund geladen.
    Loading,
    /// Erfolgreich geladen, Metadaten sind gültig.
    Ready,
    /// Beschädigt oder nicht unterstützt (technische Fehlermeldung).
    Failed(String),
}

/// Ein importiertes Bild.
#[derive(Debug, Clone)]
pub struct Asset {
    pub id: AssetId,
    pub path: PathBuf,
    pub file_name: String,
    pub status: AssetStatus,
    /// Breite in Pixeln, **nach** Anwendung der EXIF-Ausrichtung.
    pub width: u32,
    /// Höhe in Pixeln, **nach** Anwendung der EXIF-Ausrichtung.
    pub height: u32,
    /// Anzeigename des Formats, z. B. "JPEG".
    pub format: String,
    /// Dateigröße in Bytes.
    pub file_size: u64,
    /// EXIF-Orientierung (1..=8), 1 = unverändert.
    pub orientation: u8,
}

impl Asset {
    /// Platzhalter für ein Bild, das noch geladen wird.
    pub fn placeholder(id: AssetId, path: PathBuf) -> Self {
        let mut asset = Self {
            id,
            file_name: String::new(),
            path: PathBuf::new(),
            status: AssetStatus::Loading,
            width: 0,
            height: 0,
            format: String::new(),
            file_size: 0,
            orientation: 1,
        };
        asset.reset_loading(path);
        asset
    }

    /// Setzt das Bild auf eine neue Datei zurück (für "Austauschen"); die `id` bleibt erhalten.
    pub fn reset_loading(&mut self, path: PathBuf) {
        self.file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.path = path;
        self.status = AssetStatus::Loading;
        self.width = 0;
        self.height = 0;
        self.format.clear();
        self.file_size = 0;
        self.orientation = 1;
    }

    pub fn is_ready(&self) -> bool {
        self.status == AssetStatus::Ready
    }
}

/// Geordnete Liste aller importierten Bilder.
#[derive(Debug, Default, Clone)]
pub struct AssetList {
    items: Vec<Asset>,
}

impl AssetList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[Asset] {
        &self.items
    }

    /// Anzahl der Bilder, die erfolgreich geladen wurden.
    pub fn ready_count(&self) -> usize {
        self.items.iter().filter(|a| a.is_ready()).count()
    }

    pub fn push(&mut self, asset: Asset) {
        self.items.push(asset);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn index_of(&self, id: AssetId) -> Option<usize> {
        self.items.iter().position(|a| a.id == id)
    }

    pub fn get(&self, id: AssetId) -> Option<&Asset> {
        self.items.iter().find(|a| a.id == id)
    }

    pub fn get_mut(&mut self, id: AssetId) -> Option<&mut Asset> {
        self.items.iter_mut().find(|a| a.id == id)
    }

    pub fn remove(&mut self, id: AssetId) -> Option<Asset> {
        let index = self.index_of(id)?;
        Some(self.items.remove(index))
    }

    /// Verschiebt das Element an Position `from` so, dass es **vor** der (ursprünglichen)
    /// Position `to` landet. `to == len` bedeutet "ans Ende".
    ///
    /// Gibt `true` zurück, wenn sich die Reihenfolge geändert hat.
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        let len = self.items.len();
        if from >= len || to > len {
            return false;
        }
        // Vor sich selbst oder direkt dahinter einsortieren ändert nichts.
        if to == from || to == from + 1 {
            return false;
        }
        let item = self.items.remove(from);
        let dest = if to > from { to - 1 } else { to };
        self.items.insert(dest, item);
        true
    }

    /// Tauscht zwei Bilder gegeneinander. `true`, wenn sich etwas geändert hat.
    pub fn swap_items(&mut self, a: usize, b: usize) -> bool {
        if a == b || a >= self.items.len() || b >= self.items.len() {
            return false;
        }
        self.items.swap(a, b);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(n: u64) -> AssetList {
        let mut l = AssetList::new();
        for id in 0..n {
            l.push(Asset::placeholder(
                id,
                PathBuf::from(format!("/tmp/{id}.jpg")),
            ));
        }
        l
    }

    fn ids(l: &AssetList) -> Vec<AssetId> {
        l.items().iter().map(|a| a.id).collect()
    }

    #[test]
    fn placeholder_uses_file_name() {
        let a = Asset::placeholder(7, PathBuf::from("/photos/urlaub/strand.jpg"));
        assert_eq!(a.file_name, "strand.jpg");
        assert_eq!(a.status, AssetStatus::Loading);
        assert!(!a.is_ready());
    }

    #[test]
    fn move_forward_and_backward() {
        let mut l = list(4);
        assert!(l.move_item(0, 3));
        assert_eq!(ids(&l), vec![1, 2, 0, 3]);

        let mut l = list(4);
        assert!(l.move_item(3, 0));
        assert_eq!(ids(&l), vec![3, 0, 1, 2]);

        let mut l = list(4);
        assert!(l.move_item(0, 4));
        assert_eq!(ids(&l), vec![1, 2, 3, 0]);
    }

    #[test]
    fn move_noops_and_bounds() {
        let mut l = list(4);
        assert!(!l.move_item(1, 1));
        assert!(!l.move_item(1, 2));
        assert!(!l.move_item(4, 0));
        assert!(!l.move_item(0, 5));
        assert_eq!(ids(&l), vec![0, 1, 2, 3]);
    }

    #[test]
    fn swap_items_exchanges_positions() {
        let mut l = list(4);
        assert!(l.swap_items(0, 3));
        assert_eq!(ids(&l), vec![3, 1, 2, 0]);
        assert!(!l.swap_items(2, 2));
        assert!(!l.swap_items(0, 4));
        assert_eq!(ids(&l), vec![3, 1, 2, 0]);
    }

    #[test]
    fn remove_and_lookup() {
        let mut l = list(3);
        assert_eq!(l.index_of(2), Some(2));
        assert!(l.remove(1).is_some());
        assert!(l.remove(1).is_none());
        assert_eq!(ids(&l), vec![0, 2]);
        assert_eq!(l.index_of(2), Some(1));
    }

    #[test]
    fn replace_keeps_id() {
        let mut l = list(2);
        let a = l.get_mut(1).unwrap();
        a.status = AssetStatus::Ready;
        a.width = 100;
        a.reset_loading(PathBuf::from("/neu/bild.png"));
        let a = l.get(1).unwrap();
        assert_eq!(a.id, 1);
        assert_eq!(a.file_name, "bild.png");
        assert_eq!(a.width, 0);
        assert_eq!(a.status, AssetStatus::Loading);
        assert_eq!(l.ready_count(), 0);
    }
}
