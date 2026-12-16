//! Konfigurierbare Plattform-Vorlagen (Instagram, Pinterest, ...).
//!
//! Die Vorlagen stehen in einer einfachen Textdatei (siehe `assets/presets.txt`),
//! damit sie ohne Neukompilieren angepasst werden können.

use crate::aspect::Ratio;
use crate::i18n::Language;

/// Eingebaute Standardliste (Inhalt von `assets/presets.txt`).
pub const DEFAULT_PRESETS: &str = include_str!("../../../assets/presets.txt");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformPreset {
    pub group: String,
    pub name_de: String,
    pub name_en: String,
    pub ratio: Ratio,
}

impl PlatformPreset {
    pub fn name(&self, lang: Language) -> &str {
        match lang {
            Language::De => &self.name_de,
            Language::En => &self.name_en,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ParsedPresets {
    pub presets: Vec<PlatformPreset>,
    /// Anzahl der fehlerhaften Zeilen, die übersprungen wurden.
    pub skipped: usize,
}

/// Liest Vorlagen aus Text. Fehlerhafte Zeilen werden übersprungen und gezählt.
pub fn parse_presets(text: &str) -> ParsedPresets {
    let mut parsed = ParsedPresets::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_line(line) {
            Some(preset) => parsed.presets.push(preset),
            None => parsed.skipped += 1,
        }
    }
    parsed
}

/// Die eingebauten Vorlagen.
pub fn default_presets() -> Vec<PlatformPreset> {
    parse_presets(DEFAULT_PRESETS).presets
}

fn parse_line(line: &str) -> Option<PlatformPreset> {
    let parts: Vec<&str> = line.split(';').map(str::trim).collect();
    if parts.len() != 5 || parts[..3].iter().any(|p| p.is_empty()) {
        return None;
    }
    let w = parts[3].parse::<u32>().ok()?;
    let h = parts[4].parse::<u32>().ok()?;
    Some(PlatformPreset {
        group: parts[0].to_owned(),
        name_de: parts[1].to_owned(),
        name_en: parts[2].to_owned(),
        ratio: Ratio::reduced(w, h)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_presets_parse_without_errors() {
        let parsed = parse_presets(DEFAULT_PRESETS);
        assert_eq!(parsed.skipped, 0);
        assert!(parsed.presets.len() >= 9);
        let groups: Vec<&str> = parsed.presets.iter().map(|p| p.group.as_str()).collect();
        for expected in ["Instagram", "Facebook", "Pinterest", "YouTube", "LinkedIn"] {
            assert!(groups.contains(&expected), "{expected} fehlt");
        }
    }

    #[test]
    fn known_ratios() {
        let presets = default_presets();
        let find = |group: &str, name: &str| {
            presets
                .iter()
                .find(|p| p.group == group && p.name_de == name)
                .unwrap()
                .ratio
        };
        assert_eq!(find("Instagram", "Quadrat").to_string(), "1:1");
        assert_eq!(find("Instagram", "Story").to_string(), "9:16");
        assert_eq!(find("Instagram", "Hochformat").to_string(), "4:5");
        assert_eq!(find("YouTube", "Thumbnail").to_string(), "16:9");
        assert_eq!(find("Pinterest", "Pin").to_string(), "2:3");
        assert_eq!(find("LinkedIn", "Titelbild").to_string(), "4:1");
    }

    #[test]
    fn skips_bad_lines_and_comments() {
        let text = "# Kommentar\n\nA;Eins;One;3;2\nkaputt\nB;Zwei;Two;0;5\nC;Drei;Three;x;4\nD;;Four;1;1\n";
        let parsed = parse_presets(text);
        assert_eq!(parsed.presets.len(), 1);
        assert_eq!(parsed.skipped, 4);
        assert_eq!(parsed.presets[0].name(Language::En), "One");
        assert_eq!(parsed.presets[0].name(Language::De), "Eins");
    }
}
