# AGENTS.md

Hinweise für KI-Agenten und Entwickler, die an diesem Projekt arbeiten.

## Projekt

Native Linux-Collagen-Anwendung in Rust mit egui (eframe, Backend glow). Ziel: Ubuntu 24.04 / Linux Mint 22.
Lokale Verarbeitung, keine Cloud, keine Konten, keine Telemetrie. Originalbilder werden nur gelesen.

Die Sprache der Dokumentation und Kommentare ist Deutsch, Bezeichner im Code sind Englisch.

## Befehle

```bash
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p collage-app --release
```

Nach jeder Änderung müssen Build, Tests, `fmt` und `clippy` fehlerfrei durchlaufen.

## Architekturregeln

- Abhängigkeiten zeigen nur nach unten, keine Zyklen:
  `app -> project, export, render, imaging, layout, core`; `export -> render, core`; `render -> imaging, core`;
  `layout -> core`; `project -> core, layout`.
- `collage-core` und `collage-layout` haben **keine** GUI- und keine Bild-Abhängigkeiten.
- GUI-Module (`collage-app/src/ui/`) zeichnen nur und melden Aktionen; Logik gehört in die Bibliotheks-Crates
  oder in `app.rs`.
- Rechenintensive Arbeit (Dekodieren, Skalieren, Rendern, Export) läuft **nie** im GUI-Thread. Ergebnisse
  kommen über Kanäle; nach Abschluss wird `ctx.request_repaint()` aufgerufen.
- Vorschau und Export nutzen später denselben Render-Pfad, nur mit anderer Auflösung.
- Maße im Projektmodell (Rahmen, Abstände, Radien) sind auflösungsunabhängig, relativ zur langen Kante.
- Der Export arbeitet mit den Originaldateien, die Vorschau mit verkleinerten Proxys.
- Keine unnötigen Kopien großer Bilddaten. Thumbnails liegen nach dem Upload nur als GPU-Textur vor.

## Konventionen

- Alle sichtbaren Texte laufen über `collage_core::i18n` (`Key` + `tr`). Neue Texte immer in **beiden** Sprachen anlegen.
- Fehler in Bibliotheken: `thiserror`. Keine `unwrap()`/`expect()` auf Benutzereingaben oder Dateien.
- Neue Abhängigkeiten nur, wenn nötig, stabil und gepflegt; Versionen zentral in `[workspace.dependencies]`.
- Keine GTK-Abhängigkeit (Datei-Dialog über `rfd` mit XDG-Portal).
- WebP-Export nur verlustfrei (reines Rust, keine C-Bibliothek).
- Bildfilter und Farbkorrekturen sind bewusst **nicht** vorgesehen.
- Oberfläche verwendet egui-Standardschrift; Schriften für Collage-Texte kommen aus den Systemschriften.
- Layout-Varianten: Neue Variante = `LayoutKind` (kind.rs) + Generator + Eintrag in `generate()` (lib.rs) + Namen in
  `collage-app/src/ui/names.rs` (beide Sprachen). Jede Variante muss lückenlos und überlappungsfrei aufteilen; der
  Test `every_available_kind_tiles_perfectly` prüft das für alle Formate, Bildanzahlen und Seeds.
- Layouts sind deterministisch: gleicher Seed, gleiche Eingaben, gleiches Ergebnis (eigener Zufallsgenerator in
  `collage-layout/src/rng.rs`, keine `rand`-Abhängigkeit).
- Plattform-Vorlagen stehen in `assets/presets.txt` und nicht im Code. Ausgabegröße: Pixel gelten immer für die
  **längere** Kante (`Ratio::output_size`).
- Gestaltung: Datenmodell in `collage-core` (`style`, `placement`, `text`, `design`), Geometrie in `collage-render`
  (`Scene` in Längeneinheiten, lange Kante = 1.0). Die GUI zeichnet nur die Szene (`ui/canvas.rs`); keine
  eigene Geometrie in der GUI. Der Export (Phase 5) muss dieselbe `Scene` rendern.
- Der Bildausschnitt (`Placement`) füllt im Modus „Füllen“ die Fläche immer lückenlos (Test in `collage-render/fit.rs`).
- Systemschriften: Dateien werden erst beim Auswählen geladen; neue egui-Schriftfamilien sind erst im folgenden Bild
  nutzbar (`FontCatalog::family`).
- Projekt (`collage-project`): Textformat `.collage`, `Project`-Momentaufnahme, `History<T>`; keine externen Abhängigkeiten.
  Die App vergleicht Momentaufnahmen für Undo/Redo und „ungespeichert“ (`collage-app/src/project.rs`). Bilder nur als Pfad.
- Export (`collage-export`): rendert dieselbe `Scene` wie die Vorschau in Pixeln; `raster`/`render`/`pdf`/`pngmeta`/
  `settings` nutzen nur die Standardbibliothek (und Core/Render) und sind testbar, Encoder (`image`) und Text (`ab_glyph`)
  liegen getrennt. Der Export lädt Originale über `collage-imaging::load_preview` (verkleinert nur, vergrößert nie),
  schreibt zuerst `.part`, überschreibt nie Quelldateien und meldet Fortschritt/Abbruch über einen Rückruf.
- Abhängigkeitsrichtung: app → export → (render, imaging, core); Export-Crate kennt kein egui.
- Änderungen an der Projektstruktur in README.md und dieser Datei nachführen.

## Entwicklungsphasen

1. Architektur (abgeschlossen)
2. Grundanwendung: GUI, Import, Thumbnails (abgeschlossen)
3. Layout-Engine (`collage-layout`), Seitenverhältnisse und Presets (abgeschlossen)
4. Rahmen, Abstände, Hintergrund, Bildausschnitt, Texte (`collage-render`) (abgeschlossen)
5. Export PNG/JPEG/WebP (lossless)/PDF (`collage-export`) (fertig)
6. Projekte (`collage-project`), Undo/Redo, Autosave, Pakete (aktuell)

Eine Phase gilt erst als fertig, wenn alles kompiliert, Tests grün sind und frühere Funktionen erhalten bleiben.
