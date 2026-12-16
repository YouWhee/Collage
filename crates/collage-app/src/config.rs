//! Benutzerkonfiguration: Plattform-Vorlagen aus `~/.config/collage/presets.txt` und
//! gemerkte Einstellungen in `~/.config/collage/settings.txt`.

use std::path::PathBuf;

use collage_core::{default_presets, parse_presets, PlatformPreset};

pub struct LoadedPresets {
    pub presets: Vec<PlatformPreset>,
    /// Anzahl fehlerhafter Zeilen in der Benutzerdatei.
    pub skipped: usize,
}

/// Konfigurationsverzeichnis (nach XDG-Konvention).
fn config_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("collage"))
}

/// Pfad der Vorlagen-Datei des Benutzers.
fn user_presets_path() -> Option<PathBuf> {
    Some(config_dir()?.join("presets.txt"))
}

/// Vom Programm gemerkte Einstellungen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// Zuletzt geöffneter Fotoordner.
    pub last_folder: Option<PathBuf>,
}

/// Liest Einstellungen aus dem Text (`schlüssel = wert`, `#` beginnt einen Kommentar). Unbekannte Zeilen
/// werden ignoriert.
pub fn parse_settings(text: &str) -> Settings {
    let mut settings = Settings::default();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim_start().starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let value = value.strip_prefix(' ').unwrap_or(value);
            if key.trim() == "last_folder" && !value.is_empty() {
                settings.last_folder = Some(PathBuf::from(value));
            }
        }
    }
    settings
}

pub fn format_settings(settings: &Settings) -> String {
    let mut text = String::from("# Collage: gemerkte Einstellungen\n");
    if let Some(folder) = &settings.last_folder {
        // Pfade mit Zeilenumbruch können in dieser Zeilenform nicht gespeichert werden.
        let value = folder.to_string_lossy();
        if !value.contains(['\n', '\r']) {
            text.push_str(&format!("last_folder = {value}\n"));
        }
    }
    text
}

pub fn load_settings() -> Settings {
    config_dir()
        .and_then(|dir| std::fs::read_to_string(dir.join("settings.txt")).ok())
        .map(|text| parse_settings(&text))
        .unwrap_or_default()
}

/// Speichert die Einstellungen. Fehler (z. B. schreibgeschütztes Home) werden zurückgegeben, die
/// Anwendung läuft aber auch ohne gemerkte Einstellungen weiter.
pub fn save_settings(settings: &Settings) -> std::io::Result<()> {
    let dir =
        config_dir().ok_or_else(|| std::io::Error::other("kein Konfigurationsverzeichnis"))?;
    std::fs::create_dir_all(&dir)?;
    let target = dir.join("settings.txt");
    let temp = dir.join("settings.txt.part");
    std::fs::write(&temp, format_settings(settings))?;
    std::fs::rename(&temp, &target)
}

/// Lädt die Vorlagen: Eine vorhandene, brauchbare Benutzerdatei ersetzt die eingebaute Liste.
pub fn load_presets() -> LoadedPresets {
    let text = user_presets_path().and_then(|path| std::fs::read_to_string(path).ok());
    choose_presets(text.as_deref())
}

fn choose_presets(user_text: Option<&str>) -> LoadedPresets {
    if let Some(text) = user_text {
        let parsed = parse_presets(text);
        if !parsed.presets.is_empty() {
            return LoadedPresets {
                presets: parsed.presets,
                skipped: parsed.skipped,
            };
        }
        // Datei ohne brauchbare Zeile: eingebaute Liste verwenden, Fehler trotzdem melden.
        return LoadedPresets {
            presets: default_presets(),
            skipped: parsed.skipped,
        };
    }
    LoadedPresets {
        presets: default_presets(),
        skipped: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_with_special_paths() {
        let settings = Settings {
            last_folder: Some(PathBuf::from("/home/uwe/Bilder/Urlaub = schön äöüß")),
        };
        assert_eq!(parse_settings(&format_settings(&settings)), settings);
    }

    #[test]
    fn settings_ignore_comments_and_garbage() {
        let parsed = parse_settings("# x\nunsinn\nlast_folder = /a/b\r\nandere = 1\n");
        assert_eq!(parsed.last_folder, Some(PathBuf::from("/a/b")));
        assert_eq!(parse_settings("last_folder =\n"), Settings::default());
        assert_eq!(parse_settings(""), Settings::default());
    }

    #[test]
    fn without_user_file_defaults_are_used() {
        let loaded = choose_presets(None);
        assert!(loaded.presets.len() >= 9);
        assert_eq!(loaded.skipped, 0);
    }

    #[test]
    fn user_file_replaces_defaults() {
        let loaded = choose_presets(Some("Eigene;Breit;Wide;21;9\nkaputt\n"));
        assert_eq!(loaded.presets.len(), 1);
        // Pixelmaße werden gekürzt: 21:9 ist 7:3.
        assert_eq!(loaded.presets[0].ratio.to_string(), "7:3");
        assert_eq!(loaded.skipped, 1);
    }

    #[test]
    fn unusable_user_file_falls_back() {
        let loaded = choose_presets(Some("nur Unsinn\n"));
        assert!(loaded.presets.len() >= 9);
        assert_eq!(loaded.skipped, 1);
    }
}
