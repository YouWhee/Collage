//! Pfade in Projektdateien: absolut gespeichert, zusätzlich relativ zur Projektdatei, damit ein
//! verschobener Ordner (Projekt samt Bildern) weiter funktioniert.

use std::path::{Component, Path, PathBuf};

/// Relativer Pfad von `base` (Ordner) nach `path`; `None`, wenn einer der Pfade nicht absolut ist
/// oder die Wurzeln verschieden sind.
pub fn relative_path(path: &Path, base: &Path) -> Option<PathBuf> {
    if !path.is_absolute() || !base.is_absolute() {
        return None;
    }
    let p: Vec<Component> = path.components().collect();
    let b: Vec<Component> = base.components().collect();
    let common = p.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return None;
    }
    let mut out = PathBuf::new();
    for _ in common..b.len() {
        out.push("..");
    }
    for part in &p[common..] {
        out.push(part.as_os_str());
    }
    Some(out)
}

/// Wählt den Pfad, unter dem die Datei tatsächlich liegt: zuerst der absolute, dann der relative.
/// Existiert keiner, bleibt es beim absoluten Pfad (das Bild gilt dann als fehlend).
pub fn resolve(absolute: &Path, relative: Option<&Path>, base: Option<&Path>) -> PathBuf {
    if absolute.exists() {
        return absolute.to_path_buf();
    }
    if let (Some(rel), Some(base)) = (relative, base) {
        let joined = base.join(rel);
        if let Ok(canonical) = std::fs::canonicalize(&joined) {
            return canonical;
        }
    }
    absolute.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths() {
        let r = |p: &str, b: &str| relative_path(Path::new(p), Path::new(b));
        assert_eq!(r("/a/b/c.jpg", "/a/b"), Some(PathBuf::from("c.jpg")));
        assert_eq!(
            r("/a/b/c.jpg", "/a/x/y"),
            Some(PathBuf::from("../../b/c.jpg"))
        );
        assert_eq!(r("/a/c.jpg", "/a/b"), Some(PathBuf::from("../c.jpg")));
        assert_eq!(r("c.jpg", "/a"), None);
        assert_eq!(r("/a/b", "x"), None);
    }

    #[test]
    fn resolve_prefers_existing_absolute_then_relative() {
        let dir = std::env::temp_dir().join(format!("collage-paths-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("fotos")).unwrap();
        let photo = dir.join("fotos").join("a.jpg");
        std::fs::write(&photo, b"x").unwrap();

        // Absoluter Pfad existiert.
        assert_eq!(resolve(&photo, None, None), photo);
        // Absoluter Pfad fehlt (Ordner verschoben), relativer führt zum Bild.
        let moved = Path::new("/nonexistent-old-place/fotos/a.jpg");
        let found = resolve(moved, Some(Path::new("fotos/a.jpg")), Some(&dir));
        assert_eq!(found, std::fs::canonicalize(&photo).unwrap());
        // Nichts findet sich: der absolute Pfad bleibt.
        assert_eq!(
            resolve(moved, Some(Path::new("nope.jpg")), Some(&dir)),
            moved
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
