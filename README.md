# Collage

Native Linux-Desktop-Anwendung (Rust, egui) zum Erstellen, Bearbeiten und Exportieren von Fotocollagen.
Alle Bilder werden ausschließlich lokal verarbeitet: keine Cloud, keine Benutzerkonten, keine Telemetrie.
Die Originaldateien werden nie verändert.

Zielsysteme: **Ubuntu 24.04** und **Linux Mint 22**.

## Entwicklungsstand

| Phase | Inhalt | Stand |
|---|---|---|
| 1 | Architektur | abgeschlossen |
| 2 | Grundanwendung: GUI, Drag & Drop, Datei-Dialog, Import, Thumbnails | abgeschlossen |
| 3 | Layout-Engine, Seitenverhältnisse, Plattform-Vorlagen | abgeschlossen |
| 4 | Rahmen, Abstände, Hintergrund, Bildausschnitt, Texte | abgeschlossen |
| 5 | Export (PNG, JPEG, WebP verlustfrei, PDF) | abgeschlossen |
| 6 | Projekte, Undo/Redo, Autosave, .deb und AppImage | **aktuell** |

### Was Phase 2 kann

- Bilder per Drag & Drop in das Fenster ziehen oder über „Bilder hinzufügen …“ auswählen (Mehrfachauswahl).
- Formate: JPG/JPEG, PNG, WebP, TIFF, BMP.
- Thumbnail-Liste mit Dateiname, Abmessungen, Format und Dateigröße.
- Reihenfolge per Drag & Drop ändern, Bilder entfernen oder austauschen.
- EXIF-Ausrichtung wird berücksichtigt.
- Beschädigte oder nicht unterstützte Dateien werden markiert, ohne die Anwendung zu blockieren.
- Oberfläche umschaltbar zwischen Deutsch und Englisch (Auswahlfeld oben rechts).

### Was Phase 3 kann

- **Layout-Vorschläge:** 13 Varianten, abhängig von der Bildanzahl gefiltert (ab 2 Bildern mehrere, bei sehr vielen
  Bildern bleiben Raster und bündige Zeilen/Spalten). Im rechten Bereich „Layout“ als Miniaturen, ein Klick wechselt
  das Layout, ohne dass Bilder neu importiert werden.
  Raster, Großes Bild links/oben, Bündige Zeilen/Spalten, Filmstreifen unten/rechts, Zentrales Bild, Spirale,
  Groß-mittel-klein, Vier Felder, Zufällige Teilung, Asymmetrisches Mosaik.
- **„Neues Layout“:** würfelt Seed und Variante neu. Gleicher Seed ergibt immer dasselbe Layout.
- **Seitenverhältnisse:** 1:1, 3:2, 2:3, 4:3, 3:4, 16:10, 10:16, benutzerdefiniert, dazu Plattform-Vorlagen und
  ein Knopf zum Tauschen von Hoch- und Querformat.
- **Plattform-Vorlagen:** Instagram, Facebook, Pinterest, YouTube, LinkedIn, konfigurierbar (siehe unten).
- **Vorschau:** Die Mitte zeigt die Collage mit dem gewählten Layout. Ein Klick auf eine Fläche wählt das Bild aus.
  Die Reihenfolge der Bilder (linke Liste) bestimmt, welches Bild in welche Fläche kommt.
- Die Ausgabegröße wird nach der Regel „Pixel gelten für die längere Kante“ berechnet (Beispiel im Inspektor,
  16:10 bei 6000 px ergibt 6000 × 3750 px). Der Export selbst folgt in Phase 5.

### Was Phase 4 kann

Alle Längen (Rahmen, Abstände, Radien, Schriftgrößen) sind Prozent der **langen Kante** der Collage und skalieren
dadurch mit der Ausgabegröße.

- **Rahmen & Abstände:** Rahmenbreite und -farbe, eckige oder abgerundete Ecken (Radius), Abstand zwischen den Bildern
  und Außenrand (einheitlich oder einzeln), Schlagschatten (Versatz, Weichheit, Deckkraft, Farbe) und fünf
  Stilvorlagen (Klar, Galerie, Abgerundet, Dunkel, Randlos).
- **Hintergrund:** Farbe (mit Vorgaben Weiß, Schwarz, Grau, Beige), Farbverlauf (mit Winkel und Vorgaben),
  transparent (Schachbrett in der Vorschau) oder ein eigenes Hintergrundbild.
- **Bildausschnitt je Bild:** Verschieben (Ziehen), Zoomen, Drehen (frei und in 90°-Schritten), Spiegeln,
  Zurücksetzen, „Füllen“ (keine Lücken) oder „Einpassen“ (ganzes Bild sichtbar), nie verzerrt. Eigene Rahmenbreite und
  eigener Eckenradius pro Bild sind möglich. Bilder lassen sich tauschen (Ziehen in der Vorschau, Umschalt + Ziehen oder Knöpfe im Inspektor).
- **Texte:** Titel, Untertitel, freier Text, Datum, Ort; Schrift (aus den Systemschriften), Größe, Farbe, Ausrichtung
  und Position (Schieberegler oder in der Vorschau ziehen).
- **Vorschau:** Größere Vorschau-Proxys (512/1024/2048 px) werden bei Bedarf im Hintergrund geladen; Zoom der Ansicht
  per Mausrad, Verschieben mit der mittleren Maustaste, Zoom-Knöpfe in der Statuszeile.

### Was Phase 5 kann

Schaltfläche **Exportieren** (oder Strg + E) öffnet das Exportfenster:

- **Formate:** PNG (verlustfrei, mit sRGB-Kennung und DPI), JPEG (Qualität einstellbar, DPI), WebP (nur verlustfrei,
  reines Rust) und PDF (eine Seite in der Größe aus Pixeln und DPI, Bild als JPEG eingebettet).
- **Größe:** Pixel an der **längeren Kante** (16 bis 12000), dazu Anzeige der Ergebnisgröße und der Druckgröße in cm.
- **Auflösung:** DPI frei wählbar (Vorgaben 72, 150, 300, 600).
- **Qualität:** Der Export rendert die Collage neu aus den **Originaldateien** in voller Auflösung (nicht aus der
  Vorschau), mit Kantenglättung, Schatten, Rahmen, Ausschnitt, Hintergrund und Texten.
- **Transparenz:** PNG und WebP behalten sie; JPEG und PDF füllen transparente Bereiche weiß (Hinweis im Fenster).
- **Fortschritt und Abbruch:** Der Export läuft im Hintergrund; es wird ein Fortschrittsbalken angezeigt und es kann
  abgebrochen werden. Die Datei wird erst als `.part` geschrieben und nach Erfolg umbenannt, bei Abbruch oder Fehler bleibt
  nichts Halbes zurück.
- **Sicherheit:** Eine Zieldatei, die ein Originalbild wäre, wird abgelehnt. Originale werden nie verändert.
- **Farben:** Alle Pixel sind sRGB. Nur das PNG trägt die sRGB-Kennung; JPEG und WebP haben kein eingebettetes Profil
  und gelten als sRGB (üblicher Standard).

### Bedienung in der Vorschau

- **Auswählen:** Klick auf ein Bild oder einen Text. Ein Klick ins Leere (auch neben die Collage) hebt die Auswahl auf.
- **Löschen:** **Entf** löscht den gewählten Text, sonst das gewählte Bild (nicht, solange ein Textfeld aktiv ist).
- **Platz neu verteilen:** Mit dem Zeiger auf die Trennlinie zwischen zwei Bildern gehen (der Zeiger wird zum
  Doppelpfeil), klicken, halten und ziehen: Das eine Bild wird größer, das andere kleiner. Bei Layouts mit
  versetzten Linien bewegt sich genau die zusammenhängende Linie. Jede Fläche behält eine Mindestgröße. Die Anpassung
  wird im Projekt gespeichert und lässt sich mit Strg + Z zurücknehmen. Sie gilt, bis Layout, Seitenverhältnis oder
  Bildanzahl wechseln; „Aufteilung zurücksetzen“ im Inspektor (oder ein Klick auf das gewählte Layout) stellt die
  Grundaufteilung wieder her.

### Texte positionieren

Beim Verschieben rasten Texte an Hilfslinien ein: waagerecht am linken Rand, an der Mitte und am rechten Rand
(Blockkante bzw. Blockmitte), senkrecht oben, Mitte und unten, zusätzlich die Mitte bei einem Drittel und zwei Dritteln.
Die Mittellinien erscheinen beim Ziehen schwach, eine aktive Hilfslinie kräftig. Mit gedrückter **Alt**-Taste wird
frei verschoben. **Links / Mitte / Rechts** setzen den Text an den linken Rand, waagerecht in die Mitte bzw. an den
rechten Rand (die senkrechte Lage bleibt) und richten mehrzeilige Texte entsprechend aus.

### Textfeld und direkte Texteingabe

Jeder Text kann einen **Hintergrund** (Farbe mit Deckkraft, also auch halbtransparent) und einen **Rahmen** (Farbe und
Stärke) bekommen; der **Innenabstand** gilt für beides. Das Textfeld wird in Vorschau und Export gleich gezeichnet, und
„Links / Mitte / Rechts“ sowie das Einrasten beziehen sich auf den Rand des Feldes. Text direkt in der Vorschau
schreiben: **Doppelklick** auf den Text (oder **Enter / F2** bei gewähltem Text). Der Text ist dann markiert, Tippen
ersetzt ihn; **Esc**, **Strg + Enter** oder ein Klick daneben beendet die Eingabe. Wird der Text leer gelassen, wird das
Element entfernt. Die Werte stehen im Projekt (`padding`, `background`, `border_color`, `border_width`).

### Fotoordner

Die Seitenleiste hat zwei Reiter: **Bilder (n)** (die Bilder der Collage) und **Ordner**. Mit **Ordner öffnen …** wählst
du einen Ordner mit Fotos (ohne Unterordner); seine Bilder erscheinen als Vorschaubilder, die bei Bedarf im
Hintergrund geladen werden. Ein Klick fügt ein Bild der Collage hinzu, **Alle hinzufügen** übernimmt alle noch nicht
verwendeten; ein grünes Häkchen zeigt Bilder, die schon in der Collage sind. Der Ordner wird in
`~/.config/collage/settings.txt` gemerkt und steht nach „Neu“, „Öffnen“ und einem Neustart sofort wieder bereit.
Ist der Ordner nicht erreichbar (z. B. Datenträger fehlt), steht ein Hinweis da und „Aktualisieren“ versucht es erneut.

### Ausweismodus (Passbilder)

Schalter **Ausweisfoto** in der Werkzeugleiste. Das in der Seitenleiste gewählte Foto (sonst das erste) wird verwendet.

- **Ausrichten:** Das Foto erscheint im Passbildformat mit Schablone (größter und kleinster zulässiger Kopf, Augenbereich, Mittelachse). Ziehen verschiebt, Mausrad zoomt, Schieberegler für Zoom und leichte Drehung.
- **Bogen:** Ansicht des fertigen Bogens (nur Vorschau). Einstellungen rechts: Bogengröße (z. B. 10 × 15 cm), Bildformat (z. B. 35 × 45 mm), Spalten/Zeilen (Standard: so viele wie passen), Abstände waagerecht/senkrecht und Position, jeweils in 0,1 mm. Angezeigt werden Block, Restplatz und Ränder.
- **Export:** Pixelgröße = Bogenmaß × DPI (z. B. 10 × 15 cm bei 600 dpi = 3543 × 2362 px). Auf ganze Pixel gerundet, Abweichung bei 600 dpi unter 0,05 mm. PDF enthält das exakte Papiermaß.
- Einstellungen werden in der `.collage`-Datei gespeichert (Schlüssel `passport`).
- Option **Dünner Rahmen**: 1 Pixel breiter grauer Rahmen um jedes Bild (im Export genau 1 px, liegt innerhalb der Bildzelle, Bildmaß bleibt exakt).
- Grenzen: nur „Füllen“ (Foto muss den Ausschnitt ausfüllen), keine Schnittmarken, Abstände bleiben weiß, überall dasselbe Foto.
- Die Schablonenmaße (35 × 45 mm: Kopf 32–36 mm, Augenband 13,1–22,5 mm von oben) sind aus der amtlichen Zeichnung abgeleitet und als Konstanten in `collage-core/src/passport.rs` dokumentiert; bitte gegen das amtliche PDF prüfen.

### Was Phase 6 kann

- **Projekte:** *Speichern* (Strg + S), *Speichern unter* (Strg + Umschalt + S) und *Öffnen* (Strg + O). Das Projekt ist
  eine lesbare Textdatei mit der Endung `.collage` (Format `collage-project 1`). Bilder werden **nur als Pfad**
  referenziert (absolut und relativ zur Projektdatei), nie eingebettet. Fehlende Bilder werden als fehlend markiert und
  können mit „Ersetzen“ neu zugewiesen werden. Unbekannte Einträge späterer Versionen werden ignoriert, zu neue
  Dateiversionen mit klarer Meldung abgelehnt. Als Kommandozeilenargument kann eine Projektdatei geöffnet werden:
  `collage mein.collage`.
- **Rückgängig / Wiederholen:** Strg + Z, Strg + Umschalt + Z oder Strg + Y (100 Schritte). Ein Regler-Zug oder eine
  Texteingabe zählt als ein Schritt. In Textfeldern gelten deren eigene Tastenkürzel.
- **Sicherheit:** Fenstertitel zeigt `*` bei ungespeicherten Änderungen; vor Neu, Öffnen und Beenden wird nachgefragt.
- **Autosave:** Bei ungespeicherten Änderungen alle 60 s nach `~/.local/share/collage/autosave.collage`. Nach einem
  Absturz bietet der nächste Start die Wiederherstellung an. Die Sicherung wird nach Speichern, Verwerfen oder
  normalem Beenden gelöscht.
- **Performance (Messung, Release, ein Kern, ohne Dekodieren/Kodieren):** Render von 6000 × 4000 px mit 6 Bildern,
  Rahmen, runden Ecken und Schatten ca. 2,9 s. Messung wiederholen:
  `cargo test --release -p collage-export -- --ignored --nocapture timing`.

## Pakete bauen (.deb und AppImage)

Die Skripte laufen auf dem eigenen Rechner (Ubuntu 24.04 / Mint 22):

```bash
cargo install cargo-deb                 # einmalig
./packaging/build-deb.sh                # -> target/debian/collage_0.1.0-1_amd64.deb
sudo apt install ./target/debian/collage_*.deb

# AppImage: appimagetool von https://github.com/AppImage/appimagetool/releases als "appimagetool" im PATH ablegen
./packaging/build-appimage.sh           # -> target/Collage-x86_64.AppImage
```

Das .deb installiert Programm, Startmenü-Eintrag, Icon und den MIME-Typ `.collage`. Zur Laufzeit wird `libgl1`
benötigt. Das AppImage bringt keine Systembibliotheken mit (OpenGL, X11/Wayland, Portal) und nutzt die des Systems.

## Plattform-Vorlagen anpassen

Die Standardvorlagen stehen in `assets/presets.txt` (eingebaut). Zum Anpassen die Datei nach
`~/.config/collage/presets.txt` kopieren und dort ändern. Eine brauchbare Benutzerdatei ersetzt die eingebaute Liste
vollständig. Format, eine Vorlage pro Zeile:

```
Gruppe;Name (Deutsch);Name (Englisch);Breite;Höhe
Instagram;Quadrat;Square;1080;1080
```

Es zählt nur das Verhältnis (Pixelmaße werden gekürzt). Fehlerhafte Zeilen werden übersprungen und in der Statuszeile
gemeldet. Die Maße der Plattformen ändern sich gelegentlich, die mitgelieferten Werte sind Richtwerte.

## Bauen

### Voraussetzungen

Rust über **rustup** installieren (die Paketversion von Ubuntu 24.04 ist zu alt):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Systempakete zum Bauen:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libgl1-mesa-dev
```

Zur Laufzeit wird für den Datei-Öffnen-Dialog ein laufendes **xdg-desktop-portal** mit passendem Backend benötigt.
Auf Ubuntu und Linux Mint ist das normalerweise vorinstalliert. Es wird **kein GTK** benötigt.

### Kompilieren, testen, starten

```bash
cargo build
cargo test --workspace
cargo run -p collage-app            # Debug-Build
cargo run -p collage-app --release  # empfohlen für große Bilder
```

Vor einem Commit zusätzlich:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Projektstruktur

```
crates/
├─ collage-core/      Datenmodell (Bilderliste), Seitenverhältnisse, Plattform-Vorlagen, Zweisprachigkeit.
│                     Keine Abhängigkeiten.
├─ collage-layout/    Layout-Engine: berechnet normierte Bildflächen (reine Mathematik, keine Abhängigkeiten)
├─ collage-render/    Szene: Rahmen, Abstände, Schatten, Bildausschnitt, Texte als Geometrie (reine Mathematik,
│                     keine Abhängigkeiten). Vorschau und späterer Export zeichnen dieselbe Szene.
├─ collage-export/    Export: Rasterizer, Szene in Pixel zeichnen, Texte, PNG/JPEG/WebP/PDF, Auftrag mit Fortschritt
├─ collage-imaging/   Bildimport: Dekodieren, EXIF-Ausrichtung, Thumbnails, Vorschau-Proxys
└─ collage-app/       egui-Anwendung (Binary "collage")
   ├─ src/layout_state.rs   Format- und Layoutzustand mit Zwischenspeicher (ohne egui, testbar)
   ├─ src/config.rs         Benutzer-Vorlagen aus ~/.config/collage/presets.txt
   ├─ src/export.rs         Export-Zustand und Hintergrund-Thread
   ├─ src/view.rs           Zoom/Verschiebung der Ansicht und Maus-Aktionen (ohne egui, testbar)
   ├─ src/proxy.rs          Zwischenspeicher für Vorschau-Proxys (Budget, Verdrängung)
   ├─ src/fonts.rs          Systemschriften suchen, bei Bedarf laden
   └─ src/ui/               toolbar, sidebar, inspector, panels, workspace, canvas, export_dialog, statusbar, names
assets/
└─ presets.txt        Standard-Plattformvorlagen (in das Programm eingebaut)
```

Geplant: `collage-project` (siehe `AGENTS.md`).

## Schriftarten

Die Oberfläche verwendet die in egui eingebettete Schrift (sie wird nicht installiert). Für die Text-Funktion der
Collage werden die auf dem Rechner vorhandenen Systemschriften verwendet (`/usr/share/fonts`, `~/.fonts`,
`~/.local/share/fonts`); es wird nichts installiert.

## Bedienung

1. Bilder in das Fenster ziehen oder „Bilder hinzufügen …“ wählen.
2. Ein Bild in der linken Liste anklicken, um rechts seine Eigenschaften zu sehen.
3. Zeilen mit der Maus verschieben, um die Reihenfolge zu ändern. Die blaue Linie zeigt die Einfügeposition.
   Die Vorschau folgt sofort.
4. „Austauschen“ ersetzt die Datei an derselben Position, „Entfernen“ nimmt das Bild aus der Liste (die Datei bleibt unberührt).
5. Rechts unter „Ausgabeformat“ das Seitenverhältnis wählen, unter „Layout“ eine der Aufteilungen anklicken.
6. „Neues Layout“ in der Werkzeugleiste probiert zufällig eine andere Aufteilung aus.
7. „Neues Projekt“ leert die Liste und setzt Format und Layout zurück.
8. Rechts gibt es die Bereiche „Rahmen & Abstände“, „Hintergrund“, „Bildausschnitt“ (für das gewählte Bild) und „Texte“.
9. In der Vorschau: Ziehen tauscht zwei Bilder (bei gezoomtem Bild verschiebt es den Ausschnitt), Strg + Ziehen verschiebt immer den Ausschnitt, Umschalt + Ziehen tauscht immer, Alt + Mausrad
   zoomt den Ausschnitt, Mausrad zoomt die Ansicht, mittlere Maustaste verschiebt sie. Texte lassen sich ziehen.
10. Export: Schaltfläche „Exportieren“ (Strg + E), Format, Größe und DPI wählen, Zielort bestimmen; der Fortschritt
    erscheint im Fenster und der Export lässt sich abbrechen.
