//! Rückgängig/Wiederholen für beliebige Zustände (Momentaufnahmen).

/// Verlauf mit begrenzter Tiefe. Der aktuelle Zustand gehört dem Aufrufer; der Verlauf speichert nur
/// die früheren (`undo`) und die rückgängig gemachten (`redo`) Zustände.
#[derive(Debug, Clone)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    limit: usize,
}

impl<T> History<T> {
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: limit.max(1),
        }
    }

    /// Eine Änderung wurde abgeschlossen; `previous` ist der Zustand davor.
    /// Löscht die Wiederholen-Liste.
    pub fn commit(&mut self, previous: T) {
        self.undo.push(previous);
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Geht einen Schritt zurück. `current` ist der Zustand jetzt und wird für „Wiederholen“ gemerkt.
    pub fn undo(&mut self, current: T) -> Option<T> {
        let previous = self.undo.pop()?;
        self.redo.push(current);
        Some(previous)
    }

    pub fn redo(&mut self, current: T) -> Option<T> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_through_the_states() {
        let mut h = History::new(10);
        // Zustände 1 -> 2 -> 3
        h.commit(1);
        h.commit(2);
        assert!(h.can_undo() && !h.can_redo());
        assert_eq!(h.undo(3), Some(2));
        assert_eq!(h.undo(2), Some(1));
        assert_eq!(h.undo(1), None);
        assert!(h.can_redo());
        assert_eq!(h.redo(1), Some(2));
        assert_eq!(h.redo(2), Some(3));
        assert_eq!(h.redo(3), None);
    }

    #[test]
    fn a_new_change_clears_redo() {
        let mut h = History::new(10);
        h.commit(1);
        assert_eq!(h.undo(2), Some(1));
        assert!(h.can_redo());
        h.commit(1);
        assert!(!h.can_redo());
    }

    #[test]
    fn depth_is_limited_and_oldest_dropped() {
        let mut h = History::new(3);
        for i in 0..10 {
            h.commit(i);
        }
        assert_eq!(h.undo(10), Some(9));
        assert_eq!(h.undo(9), Some(8));
        assert_eq!(h.undo(8), Some(7));
        assert_eq!(h.undo(7), None);
    }

    #[test]
    fn clear_empties_both_lists() {
        let mut h = History::new(3);
        h.commit(1);
        h.undo(2);
        h.clear();
        assert!(!h.can_undo() && !h.can_redo());
    }
}
