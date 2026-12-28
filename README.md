# Collage  
## Erstellen, Bearbeiten und Exportieren von Fotocollagen.
  
Native Linux-Desktop-Anwendung (Rust, egui) zum Erstellen, Bearbeiten und Exportieren von Fotocollagen. Alle Bilder werden ausschließlich lokal verarbeitet: keine Cloud, keine Benutzerkonten, keine Telemetrie. Die Originaldateien werden nie verändert.

Zielsysteme: **Ubuntu 24.04** und **Linux Mint 22**.
  
<div align=center>
<img width="150" height="150" alt="collage-project" src="https://github.com/user-attachments/assets/e7ff96a7-3bdf-4edf-a829-674fe6723a95" /> 
</div>  
<br>
Screenshots
<br> 

|  |  |  |
|:-------- |:--------:| --------:|
| <img width="1208" height="824" alt="Screenshot_2026-11-27_22-07-18" src="https://github.com/user-attachments/assets/3795ab41-a3d4-444c-86e9-ca0b99aecf34" /> | <img width="1208" height="824" alt="Screenshot_2026-11-27_22-11-06" src="https://github.com/user-attachments/assets/a81d85f1-93c6-434a-8b31-7613abbd723a" /> | <img width="1208" height="824" alt="Screenshot_2026-11-27_22-12-48" src="https://github.com/user-attachments/assets/264da4ce-b2b0-4a34-9b44-87c376674d91" /> |
|  <img width="1208" height="824" alt="Screenshot_2026-11-27_22-13-39" src="https://github.com/user-attachments/assets/3e2ddfb4-264f-4088-b912-a0f6a949a428" />  |  <img width="1208" height="824" alt="Screenshot_2026-11-27_22-14-34" src="https://github.com/user-attachments/assets/e338cbe5-403c-4737-b83b-4d5e50410509" />  |  <img width="1208" height="824" alt="Screenshot_2026-11-27_22-15-48" src="https://github.com/user-attachments/assets/74fed0d9-f21a-4592-a0dc-4ebf6a94d6e9" />  |   
|  <img width="1208" height="824" alt="Screenshot_2026-11-27_22-17-21" src="https://github.com/user-attachments/assets/74834664-c6e8-4d84-93cb-56201efe0655" />  |  <img width="1209" height="826" alt="Screenshot_2026-11-27_22-19-27" src="https://github.com/user-attachments/assets/682647b9-ec53-4401-8cd7-850fc1d58351" />   |  <img width="1109" height="480" alt="Screenshot_2026-11-27_22-20-58" src="https://github.com/user-attachments/assets/1add5843-95ed-450f-9d99-bc6f44102aea" />  |   



## Exportieren / Ausgabeformate:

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


**Benutzerdefiniert**  oder Schnellauswahl:  
1:1, 2:3 / 3:2, 3:4 / 4:3, 16:10 / 10:16, 16:9 / 9:16  
Instagram (Quadrat 1:1, Hochformat Beitrag 4:5, Story 9:16)  
Facebook (Beitrag 40:21, Titelbild 205:78)  
Pinterest (2:3)  
Youtube (Thumbnail 16:9)  
LinkedIn (Beitrag 400:209, Titelbild 4;1)  
Vorlage frei Konfigurierbar, siehe <a href="https://github.com/YouWhee/Collage/blob/main/presets.txt">presets.txt</a> 

## Fotoordner

Die Seitenleiste hat zwei Reiter: **Bilder (n)** (die Bilder der Collage) und **Ordner**. Mit **Ordner öffnen …** wählst
du einen Ordner mit Fotos (ohne Unterordner); seine Bilder erscheinen als Vorschaubilder, die bei Bedarf im
Hintergrund geladen werden. Ein Klick fügt ein Bild der Collage hinzu, **Alle hinzufügen** übernimmt alle noch nicht
verwendeten; ein grünes Häkchen zeigt Bilder, die schon in der Collage sind. Der Ordner wird in
`~/.config/collage/settings.txt` gemerkt und steht nach „Neu“, „Öffnen“ und einem Neustart sofort wieder bereit.
Ist der Ordner nicht erreichbar (z. B. Datenträger fehlt), steht ein Hinweis da und „Aktualisieren“ versucht es erneut.


## Bedienung in der Vorschau

- **Auswählen:** Klick auf ein Bild oder einen Text. Ein Klick ins Leere (auch neben die Collage) hebt die Auswahl auf.
- **Löschen:** **Entf** löscht den gewählten Text, sonst das gewählte Bild (nicht, solange ein Textfeld aktiv ist).
- **Platz neu verteilen:** Mit dem Zeiger auf die Trennlinie zwischen zwei Bildern gehen (der Zeiger wird zum
  Doppelpfeil), klicken, halten und ziehen: Das eine Bild wird größer, das andere kleiner. Bei Layouts mit
  versetzten Linien bewegt sich genau die zusammenhängende Linie. Jede Fläche behält eine Mindestgröße. Die Anpassung
  wird im Projekt gespeichert und lässt sich mit Strg + Z zurücknehmen. Sie gilt, bis Layout, Seitenverhältnis oder
  Bildanzahl wechseln; „Aufteilung zurücksetzen“ im Inspektor (oder ein Klick auf das gewählte Layout) stellt die
  Grundaufteilung wieder her.

## Layout:  
12 individuell anpassbare Foto-Raster inkl. Reset-Funktion  

| z.B. für KITA oder Schulfotografie | oder Comics |  
|:-------- | --------:|
| <img width="1208" height="824" alt="Screenshot_2026-11-27_22-54-12" src="https://github.com/user-attachments/assets/5e86e8a2-9c28-43a3-8213-2a30ed649290" /> | <img width="1250" height="824" alt="Screenshot_2026-11-27_23-07-17" src="https://github.com/user-attachments/assets/5b1fdfb4-7f44-43c7-8bf1-28e683a04fb6" /> |  

## Ausweismodus (Passbilder) ab Version 1.3

Schalter **Ausweisfoto** in der Werkzeugleiste. Das in der Seitenleiste gewählte Foto (sonst das erste) wird verwendet.

- **Ausrichten:** Das Foto erscheint im Passbildformat mit Schablone (größter und kleinster zulässiger Kopf, Augenbereich, Mittelachse). Ziehen verschiebt, Mausrad zoomt, Schieberegler für Zoom und leichte Drehung.
- **Bogen:** Ansicht des fertigen Bogens (nur Vorschau). Einstellungen rechts: Bogengröße (z. B. 10 × 15 cm), Bildformat (z. B. 35 × 45 mm), Spalten/Zeilen (Standard: so viele wie passen), Abstände waagerecht/senkrecht und Position, jeweils in 0,1 mm. Angezeigt werden Block, Restplatz und Ränder.
- **Export:** Pixelgröße = Bogenmaß × DPI (z. B. 10 × 15 cm bei 600 dpi = 3543 × 2362 px). Auf ganze Pixel gerundet, Abweichung bei 600 dpi unter 0,05 mm. PDF enthält das exakte Papiermaß.
- Einstellungen werden in der `.collage`-Datei gespeichert (Schlüssel `passport`).
- Option **Dünner Rahmen**: 1 Pixel breiter grauer Rahmen um jedes Bild (im Export genau 1 px, liegt innerhalb der Bildzelle, Bildmaß bleibt exakt).
- Grenzen: nur „Füllen“ (Foto muss den Ausschnitt ausfüllen), keine Schnittmarken, Abstände bleiben weiß, überall dasselbe Foto.
- **Die Schablonenmaße (35 × 45 mm: Kopf 32–36 mm, Augenband 13,1–22,5 mm von oben) sind aus der amtlichen Zeichnung abgeleitet und als Konstanten in `collage-core/src/passport.rs` dokumentiert; bitte gegen das amtliche PDF auf Änderungen vor Nutzung prüfen.**  

| Biometrisches Bild ausrichten | Druckbogen finalisieren und exportieren |  
|:-------- | --------:|
| <img width="1360" height="888" alt="Screenshot_2026-12-28_21-20-27" src="https://github.com/user-attachments/assets/81dc292a-3203-4912-9b46-b1a85963db62" />  | <img width="1360" height="888" alt="Screenshot_2026-12-28_21-20-30" src="https://github.com/user-attachments/assets/b489920b-0ad3-44a7-a6c8-4c47955a3f57" /> |  

## Rahmen und Abstände
- Stilvorlagen: Klar, Galerie, Abgerundet, Dunkel, Randlos  
- Rahmenbreite und Farbe einstellbar
- Ecken oder runde Ecken ;)
- Abstand zwischen den Bilder (Umschaltbar: Gleichmäßig / jede Seite individuell)
- Abstand zum Außenrand  (Umschaltbar: Gleichmäßig / jede Seite individuell)
- Schatten (Versatz, Weichheit, Deckkraft, Farbe)

## Hintergrund
- Einfarbig (Farbe frei wählbar)
- Verlauf  (Farben frei wählbar)
- Transparent (bei PNG und WebP, sonst weiß)
- Bild als Hintergrund verwenden

## Auschnitt & Anordnung
- Füllen oder Einpassen
- Zoom ins Bild
- freihes dreheen des Bild-Inhaltes, alternativ 90° links/rechts
- Horizontal / Vertikal spiegeln
- Eigene Rahmenbreite
- Eigener Eckenradius

## Maus- und Tastaturgesten (Bedienung)
- Ziehen: Bilder tauschen (bei gezoomtem Bild: Ausschnitt verschieben). 
- Strg + Ziehen: Ausschnitt im Bild verändern
- Umschalt + Ziehen: tauschen mit anderem Bild
- Alt + Mausrad: Zoomt in das Bild hinein

## Texte positionieren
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

### Schriftarten
Die Oberfläche verwendet die in egui eingebettete Schrift (sie wird nicht installiert). Für die Text-Funktion der Collage werden die auf dem Rechner vorhandenen Systemschriften verwendet (`/usr/share/fonts`, `~/.fonts`, `~/.local/share/fonts`); es wird nichts installiert.
  
## Bedienung

1. Bilder in das Fenster ziehen oder „Bilder hinzufügen …“ wählen.
2. Ein Bild in der linken Liste anklicken, um rechts seine Eigenschaften zu sehen.
3. Zeilen mit der Maus verschieben, um die Reihenfolge zu ändern. Die blaue Linie zeigt die Einfügeposition. Die Vorschau folgt sofort.
4. „Austauschen“ ersetzt die Datei an derselben Position, „Entfernen“ nimmt das Bild aus der Liste (die Datei bleibt unberührt).
5. Rechts unter „Ausgabeformat“ das Seitenverhältnis wählen, unter „Layout“ eine der Aufteilungen anklicken.
6. „Neues Layout“ in der Werkzeugleiste probiert zufällig eine andere Aufteilung aus.
7. „Neues Projekt“ leert die Liste und setzt Format und Layout zurück.
8. Rechts gibt es die Bereiche „Rahmen & Abstände“, „Hintergrund“, „Bildausschnitt“ (für das gewählte Bild) und „Texte“.
9. In der Vorschau: Ziehen tauscht zwei Bilder (bei gezoomtem Bild verschiebt es den Ausschnitt), Strg + Ziehen verschiebt immer den Ausschnitt, Umschalt + Ziehen tauscht immer, Alt + Mausrad
   zoomt den Ausschnitt, Mausrad zoomt die Ansicht, mittlere Maustaste verschiebt sie. Texte lassen sich ziehen.
10. Export: Schaltfläche „Exportieren“ (Strg + E), Format, Größe und DPI wählen, Zielort bestimmen; der Fortschritt
    erscheint im Fenster und der Export lässt sich abbrechen.  


## Dateiformat .collage
*Speichern* (Strg + S), *Speichern unter* (Strg + Umschalt + S) und *Öffnen* (Strg + O). Das Projekt ist eine lesbare Textdatei mit der Endung `.collage` (Format `collage-project 1`). Bilder werden **nur als Pfad** referenziert (absolut und relativ zur Projektdatei), nie eingebettet. Fehlende Bilder werden als fehlend markiert und   können mit „Ersetzen“ neu zugewiesen werden. Unbekannte Einträge späterer Versionen werden ignoriert, zu neue Dateiversionen mit klarer Meldung abgelehnt.

## Software testen und kompilieren

### Voraussetzungen

Rust über **rustup** installieren (die Paketversion von Ubuntu 24.04 ist zu alt):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Erforderliche Systempakete:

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

## Pakete bauen (.deb und AppImage)

Die Skripte laufen auf dem eigenen Rechner (Ubuntu 24.04 / Mint 22):

```bash
cargo install cargo-deb                 # einmalig
chmod +x ./packaging/build-deb.sh       # Datei ausführbar machen
./packaging/build-deb.sh                # -> target/debian/collage_0.1.0-1_amd64.deb

# Anschließend lokal installieren
sudo apt install ./target/debian/collage_*.deb

# AppImage: appimagetool von https://github.com/AppImage/appimagetool/releases als "appimagetool" im PATH ablegen
./packaging/build-appimage.sh           # -> target/Collage-x86_64.AppImage

#### appimagetool Hinweismeldungen ausblenden
sed -i 's|ARCH=x86_64 appimagetool "\$APPDIR"|ARCH=x86_64 appimagetool --no-appstream "$APPDIR"|' packaging/build-appimage.sh
grep -n appimagetool packaging/build-appimage.sh
./packaging/build-appimage.sh
```

Das .deb installiert Programm, Startmenü-Eintrag, Icon und den MIME-Typ `.collage`. Zur Laufzeit wird `libgl1`
benötigt. Das AppImage bringt keine Systembibliotheken mit (OpenGL, X11/Wayland, Portal) und nutzt die des Systems.

## Download
### .deb
**[download](https://github.com/YouWhee/Collage/releases/tag/Collage_1.2deb)**
### .AppImage
**[download](https://github.com/YouWhee/Collage/releases/tag/Collage_1.2.AppImage)**


## Entwicklungsstand: Abgeschlossen

| Phase | Inhalt | Stand |
|---|---|---|
| 1 | Architektur | abgeschlossen |
| 2 | Grundanwendung: GUI, Drag & Drop, Datei-Dialog, Import, Thumbnails | abgeschlossen |
| 3 | Layout-Engine, Seitenverhältnisse, Plattform-Vorlagen | abgeschlossen |
| 4 | Rahmen, Abstände, Hintergrund, Bildausschnitt, Texte | abgeschlossen |
| 5 | Export (PNG, JPEG, WebP verlustfrei, PDF) | abgeschlossen |
| 6 | Projekte, Undo/Redo, Autosave, .deb und AppImage | Abgeschlossen |


# AI Disclosure

## Zusammenfassung

Dieses Repository wurde primär durch Vibe Coding mit Claude Code
(Anthropic, Sonnet 5.5) entwickelt.

## Was Claude gemacht hat
- Code-Implementierung (Backend, Frontend, Tests)
- Grundlage für Dokumentation und Konfiguration
- Bug-Fixes auf Anfrage und Hinweise

## Was ich gemacht habe
- Grundlage zum gesamten Funktionensumfang
- Anforderung an Spezifikationen der einzelnen Werkzeuge formuliert
- Alle Outputs geprüft, angepasst und freigegeben
- Releases getestet freigegeben
