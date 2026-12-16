//! Zustand von Ausgabeformat und Layout, inklusive Zwischenspeicher der berechneten Zellen.
//!
//! Dieses Modul kennt kein egui und ist deshalb eigenständig testbar.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

use collage_core::{AssetList, Ratio, STANDARD_RATIOS};
use collage_layout::{
    available_kinds, generate, move_splitter, LayoutKind, LayoutRequest, NRect, Rng, Splitter,
};

/// Welche Auswahl im Seitenverhältnis-Menü aktiv ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioChoice {
    /// Index in [`STANDARD_RATIOS`].
    Standard(usize),
    /// Index in der Liste der Plattform-Vorlagen.
    Preset(usize),
    Custom,
}

pub struct LayoutState {
    pub choice: RatioChoice,
    pub ratio: Ratio,
    pub custom_w: u32,
    pub custom_h: u32,
    /// Vom Benutzer gewählte Variante (kann für die aktuelle Bildanzahl nicht verfügbar sein).
    pub kind: LayoutKind,
    /// Seed 0 ist die unveränderte Grundform.
    pub seed: u64,
    /// Für die aktuelle Bildanzahl verfügbare Varianten.
    pub available: Vec<LayoutKind>,
    /// Zellen der aktuellen Variante, Zelle `i` gehört zum `i`-ten Bild.
    pub cells: Vec<NRect>,
    /// Miniaturen aller verfügbaren Varianten (für die Vorschläge).
    pub previews: Vec<(LayoutKind, Vec<NRect>)>,
    /// Von Hand angepasste Aufteilung; gilt nur, solange Anzahl, Format, Variante und Seed gleich bleiben.
    pub custom: Option<Vec<NRect>>,
    custom_key: Option<u64>,
    rng_state: u64,
    key: Option<u64>,
}

impl LayoutState {
    pub fn new() -> Self {
        let rng_state = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        Self::with_rng_state(rng_state)
    }

    fn with_rng_state(rng_state: u64) -> Self {
        let standard = 1; // 3:2
        Self {
            choice: RatioChoice::Standard(standard),
            ratio: STANDARD_RATIOS[standard],
            custom_w: 3,
            custom_h: 2,
            kind: LayoutKind::Grid,
            seed: 0,
            available: Vec::new(),
            cells: Vec::new(),
            previews: Vec::new(),
            custom: None,
            custom_key: None,
            rng_state,
            key: None,
        }
    }

    // --------------------------------------------------------- Seitenverhältnis

    pub fn set_standard(&mut self, index: usize) {
        if let Some(&ratio) = STANDARD_RATIOS.get(index) {
            self.choice = RatioChoice::Standard(index);
            self.ratio = ratio;
        }
    }

    pub fn set_preset(&mut self, index: usize, ratio: Ratio) {
        self.choice = RatioChoice::Preset(index);
        self.ratio = ratio;
    }

    pub fn set_custom(&mut self, w: u32, h: u32) {
        if let Some(ratio) = Ratio::new(w, h) {
            self.custom_w = w;
            self.custom_h = h;
            self.choice = RatioChoice::Custom;
            self.ratio = ratio;
        }
    }

    /// Vertauscht Hoch- und Querformat.
    pub fn swap_orientation(&mut self) {
        let swapped = self.ratio.swapped();
        match STANDARD_RATIOS.iter().position(|r| *r == swapped) {
            Some(index) => self.set_standard(index),
            None => self.set_custom(swapped.w(), swapped.h()),
        }
    }

    // ------------------------------------------------------------------ Layout

    /// Die tatsächlich verwendete Variante: Ist die gewählte nicht verfügbar, gilt das Raster.
    pub fn effective_kind(&self) -> LayoutKind {
        if self.available.contains(&self.kind) {
            self.kind
        } else {
            LayoutKind::Grid
        }
    }

    /// Würfelt ein neues Layout: neuer Seed und, wenn möglich, eine andere Variante.
    pub fn randomize(&mut self) {
        let mut rng = Rng::new(self.rng_state);
        self.rng_state = rng.next_u64();
        self.seed = rng.next_u64() | 1; // nie 0, damit auch Raster-ähnliche Varianten gespiegelt werden können

        let current = self.effective_kind();
        let others: Vec<LayoutKind> = self
            .available
            .iter()
            .copied()
            .filter(|kind| *kind != current)
            .collect();
        if !others.is_empty() {
            self.kind = others[rng.range_usize(0, others.len() - 1)];
        }
    }

    /// Berechnet die Zellen neu, falls sich Eingaben geändert haben. Sonst passiert nichts.
    pub fn update(&mut self, assets: &AssetList) {
        let aspects: Vec<f32> = assets
            .items()
            .iter()
            .map(|a| {
                if a.is_ready() && a.height > 0 {
                    a.width as f32 / a.height as f32
                } else {
                    1.0
                }
            })
            .collect();

        let key = self.compute_key(&aspects);
        if self.key == Some(key) {
            return;
        }

        let count = aspects.len();
        // Eine angepasste Aufteilung gilt nur für die Form, für die sie gemacht wurde (nicht für die
        // Bildverhältnisse, die sich beim Laden noch ändern).
        if self.custom_key != Some(self.shape_key(count)) {
            self.custom = None;
            self.custom_key = None;
        }
        let canvas = self.ratio.value();
        self.available = available_kinds(count, canvas);
        let request = LayoutRequest {
            count,
            canvas_aspect: canvas,
            image_aspects: &aspects,
            seed: self.seed,
        };
        self.cells = generate(self.effective_kind(), &request);
        if let Some(custom) = &self.custom {
            if custom.len() == count {
                self.cells = custom.clone();
            } else {
                self.custom = None;
                self.custom_key = None;
            }
        }
        self.previews = self
            .available
            .iter()
            .map(|&kind| (kind, generate(kind, &request)))
            .collect();
        self.key = Some(key);
    }

    /// Schlüssel der Form (ohne Bildverhältnisse), für die eine angepasste Aufteilung gilt.
    fn shape_key(&self, count: usize) -> u64 {
        let mut hasher = DefaultHasher::new();
        count.hash(&mut hasher);
        self.ratio.hash(&mut hasher);
        self.kind.hash(&mut hasher);
        self.seed.hash(&mut hasher);
        hasher.finish()
    }

    /// Verschiebt eine Trennlinie und merkt die Aufteilung als angepasst. Gibt die tatsächliche
    /// Position zurück (begrenzt durch die Mindestgröße der Nachbarn).
    pub fn move_split(&mut self, splitter: &Splitter, target: f32, min_size: f32) -> f32 {
        let at = move_splitter(&mut self.cells, splitter, target, min_size);
        self.custom_key = Some(self.shape_key(self.cells.len()));
        self.custom = Some(self.cells.clone());
        at
    }

    /// Übernimmt eine gespeicherte Aufteilung für `count` Bilder (nur wenn sie passt).
    pub fn restore_custom(&mut self, cells: Option<Vec<NRect>>, count: usize) {
        self.custom = cells.filter(|c| c.len() == count);
        self.custom_key = self.custom.as_ref().map(|_| self.shape_key(count));
        self.key = None;
    }

    /// Verwirft die Anpassung; das Layout wird beim nächsten `update` neu berechnet.
    pub fn reset_custom(&mut self) {
        self.custom = None;
        self.custom_key = None;
        self.key = None;
    }

    fn compute_key(&self, aspects: &[f32]) -> u64 {
        let mut hasher = DefaultHasher::new();
        aspects.len().hash(&mut hasher);
        self.ratio.hash(&mut hasher);
        self.kind.hash(&mut hasher);
        self.seed.hash(&mut hasher);
        for aspect in aspects {
            aspect.to_bits().hash(&mut hasher);
        }
        hasher.finish()
    }
}

impl Default for LayoutState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use collage_core::{Asset, AssetStatus};
    use std::path::PathBuf;

    fn assets(count: u64) -> AssetList {
        let mut list = AssetList::new();
        for id in 0..count {
            let mut asset = Asset::placeholder(id, PathBuf::from(format!("/tmp/{id}.jpg")));
            asset.status = AssetStatus::Ready;
            asset.width = 1500;
            asset.height = 1000;
            list.push(asset);
        }
        list
    }

    #[test]
    fn starts_with_three_to_two() {
        let state = LayoutState::with_rng_state(1);
        assert_eq!(state.ratio.to_string(), "3:2");
        assert_eq!(state.choice, RatioChoice::Standard(1));
    }

    #[test]
    fn swap_prefers_standard_ratios() {
        let mut state = LayoutState::with_rng_state(1);
        state.swap_orientation();
        assert_eq!(state.choice, RatioChoice::Standard(2)); // 2:3
        state.set_custom(16, 9);
        state.swap_orientation();
        assert_eq!(state.choice, RatioChoice::Custom);
        assert_eq!(state.ratio.to_string(), "9:16");
        assert_eq!((state.custom_w, state.custom_h), (9, 16));
    }

    #[test]
    fn custom_rejects_zero() {
        let mut state = LayoutState::with_rng_state(1);
        state.set_custom(0, 5);
        assert_eq!(state.choice, RatioChoice::Standard(1));
    }

    #[test]
    fn update_fills_cells_and_previews() {
        let mut state = LayoutState::with_rng_state(1);
        state.update(&assets(7));
        assert_eq!(state.cells.len(), 7);
        assert!(state.available.len() >= 5);
        assert_eq!(state.previews.len(), state.available.len());
        assert!(state.previews.iter().all(|(_, cells)| cells.len() == 7));
    }

    #[test]
    fn update_follows_changes() {
        let mut state = LayoutState::with_rng_state(1);
        state.update(&assets(4));
        assert_eq!(state.cells.len(), 4);
        state.update(&assets(9));
        assert_eq!(state.cells.len(), 9);
        state.update(&AssetList::new());
        assert!(state.cells.is_empty() && state.available.is_empty());
    }

    #[test]
    fn dragging_a_line_survives_image_changes_but_not_layout_changes() {
        let mut state = LayoutState::with_rng_state(1);
        let mut list = assets(4);
        state.update(&list);
        let lines = collage_layout::find_splitters(&state.cells);
        let line = *lines.iter().find(|s| s.vertical).unwrap();
        let at = state.move_split(&line, line.pos + 0.1, 0.05);
        assert!(at > line.pos);
        let moved = state.cells.clone();
        assert!(state.custom.is_some());

        // Andere Bildverhältnisse (z. B. Bild fertig geladen) ändern die Aufteilung nicht.
        list.get_mut(0).unwrap().width = 900;
        state.update(&list);
        assert_eq!(state.cells, moved);

        // Neues Layout, anderes Format oder andere Bildanzahl verwerfen sie.
        state.seed = 99;
        state.update(&list);
        assert!(state.custom.is_none());
        assert_ne!(state.cells, moved);
    }

    #[test]
    fn restored_cells_are_used_only_when_they_fit() {
        let mut state = LayoutState::with_rng_state(1);
        let cells = vec![
            NRect::new(0.0, 0.0, 0.3, 1.0),
            NRect::new(0.3, 0.0, 0.7, 1.0),
        ];
        state.restore_custom(Some(cells.clone()), 2);
        state.update(&assets(2));
        assert_eq!(state.cells, cells);
        state.reset_custom();
        state.update(&assets(2));
        assert_ne!(state.cells, cells);
        // Falsche Anzahl wird ignoriert.
        state.restore_custom(Some(cells), 3);
        assert!(state.custom.is_none());
    }

    #[test]
    fn unavailable_kind_falls_back_to_grid() {
        let mut state = LayoutState::with_rng_state(1);
        state.kind = LayoutKind::HeroCenter; // ab 7 Bildern
        state.update(&assets(3));
        assert_eq!(state.effective_kind(), LayoutKind::Grid);
        assert_eq!(state.cells.len(), 3);
        // Mit genug Bildern gilt die Wahl wieder.
        state.update(&assets(9));
        assert_eq!(state.effective_kind(), LayoutKind::HeroCenter);
    }

    #[test]
    fn ratio_change_recomputes() {
        let mut state = LayoutState::with_rng_state(1);
        state.update(&assets(6));
        let before = state.cells.clone();
        state.set_standard(0); // 1:1
        state.update(&assets(6));
        assert_ne!(state.cells, before);
    }

    #[test]
    fn randomize_changes_seed_and_kind() {
        let mut state = LayoutState::with_rng_state(42);
        state.update(&assets(8));
        let (seed, kind) = (state.seed, state.effective_kind());
        state.randomize();
        assert_ne!(state.seed, seed);
        assert_ne!(state.seed, 0);
        assert_ne!(state.kind, kind);
        assert!(state.available.contains(&state.kind));
        // Aufeinanderfolgende Aufrufe liefern unterschiedliche Seeds.
        let first = state.seed;
        state.randomize();
        assert_ne!(state.seed, first);
    }

    #[test]
    fn randomize_without_alternatives_keeps_kind() {
        let mut state = LayoutState::with_rng_state(42);
        state.update(&assets(1)); // nur das Raster ist verfügbar
        state.randomize();
        assert_eq!(state.effective_kind(), LayoutKind::Grid);
    }
}
