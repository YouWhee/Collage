//! Ausweismodus: Passbilder millimetergenau auf einem Druckbogen anordnen.
//!
//! Alle Längen sind **ganzzahlige Zehntelmillimeter** (`u32`, 350 = 35,0 mm). So entstehen keine
//! Rundungsfehler beim Summieren von Bildbreiten und Abständen. Das Modul kennt weder GUI noch
//! Bildverarbeitung und ist vollständig getestet.

/// Ein Zehntelmillimeter-Wert für 1 mm.
pub const MM: u32 = 10;
/// Kleinste Bogen- oder Fotoabmessung (2 mm).
pub const SIZE_MIN: u32 = 20;
/// Größte Bogen- oder Fotoabmessung (1000 mm).
pub const SIZE_MAX: u32 = 10_000;
/// Größter Abstand bzw. Versatz (100 mm).
pub const SPACE_MAX: u32 = 1_000;
/// Höchstzahl Spalten bzw. Zeilen.
pub const GRID_MAX: u32 = 20;

/// Eine Zelle des Bogens in Zehntelmillimetern: `(x, y, Breite, Höhe)`.
pub type CellMm = (u32, u32, u32, u32);

/// Bogen, Passbildformat und Anordnung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassportSheet {
    pub page_w: u32,
    pub page_h: u32,
    pub photo_w: u32,
    pub photo_h: u32,
    pub cols: u32,
    pub rows: u32,
    /// Abstand zwischen den Bildern (Zehntelmillimeter).
    pub gap_x: u32,
    pub gap_y: u32,
    /// Lage der linken oberen Ecke des Bilderblocks auf dem Bogen.
    pub offset_x: u32,
    pub offset_y: u32,
    /// Dünner (1 Pixel) Rahmen um jedes Bild, damit sich weiße Bilder auf weißem Bogen abheben.
    pub outline: bool,
}

/// Voreingestellte Bogengrößen (Breite, Höhe) im Hochformat, in Zehntelmillimetern.
pub const PAGE_PRESETS: [(&str, u32, u32); 4] = [
    ("10 × 15 cm", 1000, 1500),
    ("13 × 18 cm", 1300, 1800),
    ("9 × 13 cm", 900, 1300),
    ("A6", 1050, 1480),
];

/// Voreingestellte Bildformate (Breite, Höhe) in Zehntelmillimetern.
pub const PHOTO_PRESETS: [(&str, u32, u32); 3] = [
    ("35 × 45 mm", 350, 450),
    ("40 × 50 mm", 400, 500),
    ("51 × 51 mm", 510, 510),
];

impl PassportSheet {
    /// Standard: 35 × 45 mm auf 10 × 15 cm, so viele Bilder wie passen, zentriert.
    pub fn standard() -> Self {
        let mut s = Self {
            page_w: 1000,
            page_h: 1500,
            photo_w: 350,
            photo_h: 450,
            cols: 1,
            rows: 1,
            gap_x: 0,
            gap_y: 0,
            offset_x: 0,
            offset_y: 0,
            outline: true,
        };
        s.fill_max();
        s.center();
        s
    }

    /// Wie viele Bilder der Breite `size` mit Abstand `gap` passen in `room`?
    fn fit_count(room: u32, size: u32, gap: u32) -> u32 {
        if size == 0 || room < size {
            return 0;
        }
        ((room - size) / (size + gap) + 1).min(GRID_MAX)
    }

    /// Größtmögliche Anzahl (Spalten, Zeilen) bei den aktuellen Abständen (mindestens 0).
    pub fn max_grid(&self) -> (u32, u32) {
        (
            Self::fit_count(self.page_w, self.photo_w, self.gap_x),
            Self::fit_count(self.page_h, self.photo_h, self.gap_y),
        )
    }

    /// Setzt Spalten und Zeilen auf das Maximum (mindestens 1 × 1).
    pub fn fill_max(&mut self) {
        let (c, r) = self.max_grid();
        self.cols = c.max(1);
        self.rows = r.max(1);
    }

    pub fn count(&self) -> usize {
        (self.cols * self.rows) as usize
    }

    /// Größe des Bilderblocks (Breite, Höhe).
    pub fn grid_size(&self) -> (u32, u32) {
        (
            self.cols * self.photo_w + self.cols.saturating_sub(1) * self.gap_x,
            self.rows * self.photo_h + self.rows.saturating_sub(1) * self.gap_y,
        )
    }

    /// Restplatz um den Block (Breite, Höhe); negativ, wenn der Block nicht passt.
    pub fn free_space(&self) -> (i32, i32) {
        let (w, h) = self.grid_size();
        (self.page_w as i32 - w as i32, self.page_h as i32 - h as i32)
    }

    /// Passt der Block samt Versatz vollständig auf den Bogen?
    pub fn fits(&self) -> bool {
        let (w, h) = self.grid_size();
        self.offset_x + w <= self.page_w && self.offset_y + h <= self.page_h
    }

    /// Zentriert den Block auf dem Bogen (Versatz auf halben Restplatz, auf 0,1 mm gerundet).
    pub fn center(&mut self) {
        let (fw, fh) = self.free_space();
        self.offset_x = (fw.max(0) / 2) as u32;
        self.offset_y = (fh.max(0) / 2) as u32;
    }

    /// Bringt alle Werte in gültige Bereiche; der Block wird, wenn nötig, verkleinert und verschoben.
    pub fn sanitize(&mut self) {
        self.page_w = self.page_w.clamp(SIZE_MIN, SIZE_MAX);
        self.page_h = self.page_h.clamp(SIZE_MIN, SIZE_MAX);
        self.photo_w = self.photo_w.clamp(SIZE_MIN, SIZE_MAX);
        self.photo_h = self.photo_h.clamp(SIZE_MIN, SIZE_MAX);
        self.gap_x = self.gap_x.min(SPACE_MAX);
        self.gap_y = self.gap_y.min(SPACE_MAX);
        self.cols = self.cols.clamp(1, GRID_MAX);
        self.rows = self.rows.clamp(1, GRID_MAX);
        let (mc, mr) = self.max_grid();
        // Passt nicht einmal ein Bild, bleibt es bei 1 × 1 (wird als „passt nicht“ angezeigt).
        self.cols = self.cols.min(mc.max(1));
        self.rows = self.rows.min(mr.max(1));
        let (w, h) = self.grid_size();
        self.offset_x = self.offset_x.min(self.page_w.saturating_sub(w));
        self.offset_y = self.offset_y.min(self.page_h.saturating_sub(h));
    }

    /// Alle Zellen zeilenweise von links oben, in Zehntelmillimetern.
    pub fn cells(&self) -> Vec<CellMm> {
        let mut out = Vec::with_capacity(self.count());
        for r in 0..self.rows {
            for c in 0..self.cols {
                out.push((
                    self.offset_x + c * (self.photo_w + self.gap_x),
                    self.offset_y + r * (self.photo_h + self.gap_y),
                    self.photo_w,
                    self.photo_h,
                ));
            }
        }
        out
    }

    /// Bogen als Seitenverhältnis in ganzen Zehntelmillimetern (Breite, Höhe).
    pub fn page_size(&self) -> (u32, u32) {
        (self.page_w, self.page_h)
    }

    /// Pixel der langen Bogenkante bei `dpi` (1 Zoll = 25,4 mm).
    pub fn long_edge_px(&self, dpi: u32) -> u32 {
        let long = self.page_w.max(self.page_h) as u64;
        ((long * dpi as u64 * 2 + 254) / 508) as u32
    }

    /// Dreht Bogen (Hoch-/Querformat). Der Block wird neu zentriert, die Anzahl bleibt, soweit sie passt.
    pub fn rotate_page(&mut self) {
        std::mem::swap(&mut self.page_w, &mut self.page_h);
        self.sanitize();
        self.center();
    }

    /// Text für die Projektdatei.
    pub fn to_text(&self) -> String {
        format!(
            "{},{},{},{},{},{},{},{},{},{},{}",
            self.page_w,
            self.page_h,
            self.photo_w,
            self.photo_h,
            self.cols,
            self.rows,
            self.gap_x,
            self.gap_y,
            self.offset_x,
            self.offset_y,
            u8::from(self.outline)
        )
    }

    /// Gegenstück zu [`Self::to_text`]; liefert `None` bei ungültigem Text. Werte werden bereinigt.
    pub fn from_text(text: &str) -> Option<Self> {
        let v: Vec<u32> = text
            .split(',')
            .map(|p| p.trim().parse::<u32>().ok())
            .collect::<Option<_>>()?;
        if v.len() != 10 && v.len() != 11 {
            return None;
        }
        let mut s = Self {
            page_w: v[0],
            page_h: v[1],
            photo_w: v[2],
            photo_h: v[3],
            cols: v[4],
            rows: v[5],
            gap_x: v[6],
            gap_y: v[7],
            offset_x: v[8],
            offset_y: v[9],
            outline: v.get(10).is_none_or(|o| *o != 0),
        };
        s.sanitize();
        Some(s)
    }
}

impl Default for PassportSheet {
    fn default() -> Self {
        Self::standard()
    }
}

/// Zehntelmillimeter als Text in Millimetern („35“, „3,5“).
pub fn mm_text(tenths: u32) -> String {
    if tenths / 10 * 10 == tenths {
        format!("{}", tenths / 10)
    } else {
        format!("{},{}", tenths / 10, tenths % 10)
    }
}

// ------------------------------------------------------------------ Schablone

/// Schablone für ein biometrisches Passbild, in Millimetern ab der linken oberen Bildecke.
///
/// Die Maße stammen aus der veröffentlichten Schablone für 35 × 45 mm (Gesichtshöhe 32–36 mm,
/// Augen auf oder über der waagerechten Mittellinie, Kopf mittig). Die genauen Lagen des
/// Augenbereichs sind aus der Zeichnung der Schablone abgelesen und sollen gegen das amtliche
/// PDF geprüft werden. Für andere Formate wird proportional zur Höhe skaliert; das ist dann nur
/// eine Orientierung.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Template {
    pub photo_w: f32,
    pub photo_h: f32,
    /// Oberkante des größtmöglichen Kopfes.
    pub head_top: f32,
    /// Höhe des größtmöglichen Kopfes (Scheitel bis Kinn).
    pub head_max: f32,
    /// Höhe des kleinsten zulässigen Kopfes.
    pub head_min: f32,
    /// Breite der Kopfellipse im Verhältnis zur Kopfhöhe.
    pub head_aspect: f32,
    /// Augenbereich (oben, unten).
    pub eyes_top: f32,
    pub eyes_bottom: f32,
}

/// Referenzmaße der Schablone (35 × 45 mm).
pub const REF_W: f32 = 35.0;
pub const REF_H: f32 = 45.0;
pub const REF_HEAD_TOP: f32 = 3.0;
pub const REF_HEAD_MAX: f32 = 36.0;
pub const REF_HEAD_MIN: f32 = 32.0;
pub const REF_EYES_TOP: f32 = 13.1;
pub const REF_EYES_BOTTOM: f32 = 22.5;
pub const HEAD_ASPECT: f32 = 0.72;

impl Template {
    /// Schablone für ein Bild von `w` × `h` Zehntelmillimetern.
    pub fn for_photo(w: u32, h: u32) -> Self {
        let k = h as f32 / 10.0 / REF_H;
        Self {
            photo_w: w as f32 / 10.0,
            photo_h: h as f32 / 10.0,
            head_top: REF_HEAD_TOP * k,
            head_max: REF_HEAD_MAX * k,
            head_min: REF_HEAD_MIN * k,
            head_aspect: HEAD_ASPECT,
            eyes_top: REF_EYES_TOP * k,
            eyes_bottom: REF_EYES_BOTTOM * k,
        }
    }

    /// Senkrechte Mittelachse.
    pub fn center_x(&self) -> f32 {
        self.photo_w / 2.0
    }

    /// Mittelpunkt der Kopfellipsen.
    pub fn head_center_y(&self) -> f32 {
        self.head_top + self.head_max / 2.0
    }

    /// Halbachsen (x, y) der Kopfellipse für die Kopfhöhe `height`.
    pub fn head_radii(&self, height: f32) -> (f32, f32) {
        (height * self.head_aspect / 2.0, height / 2.0)
    }

    /// Waagerechte Mittellinie des Bildes.
    pub fn middle_y(&self) -> f32 {
        self.photo_h / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_is_two_by_three_centered() {
        let s = PassportSheet::standard();
        assert_eq!((s.cols, s.rows), (2, 3));
        assert_eq!(s.count(), 6);
        assert_eq!(s.grid_size(), (700, 1350));
        assert_eq!(s.free_space(), (300, 150));
        assert_eq!((s.offset_x, s.offset_y), (150, 75));
        assert!(s.fits());
    }

    #[test]
    fn two_by_two_leaves_room() {
        let mut s = PassportSheet::standard();
        s.rows = 2;
        s.center();
        assert_eq!(s.grid_size(), (700, 900));
        assert_eq!(s.free_space(), (300, 600));
        assert_eq!(s.cells().len(), 4);
    }

    #[test]
    fn cells_are_exact_and_respect_gaps() {
        let mut s = PassportSheet::standard();
        s.gap_x = 20;
        s.gap_y = 15;
        s.center();
        let cells = s.cells();
        assert_eq!(cells.len(), 6);
        assert!(cells.iter().all(|c| c.2 == 350 && c.3 == 450));
        assert_eq!(cells[1].0 - cells[0].0, 370);
        assert_eq!(cells[2].1 - cells[0].1, 465);
        assert_eq!(s.grid_size(), (720, 1380));
        assert!(s.fits());
    }

    #[test]
    fn max_grid_depends_on_gap() {
        let mut s = PassportSheet::standard();
        // 3 Spalten: 1050 > 1000, nie.
        assert_eq!(s.max_grid(), (2, 3));
        s.gap_y = 150;
        // 4 * 450 + 3*150 > 1500; 3 * 450 + 2*150 = 1650 > 1500; 2 passen.
        assert_eq!(s.max_grid().1, 2);
        s.photo_w = 0;
        assert_eq!(s.max_grid().0, 0);
    }

    #[test]
    fn sanitize_shrinks_and_clamps() {
        let mut s = PassportSheet::standard();
        s.cols = 5;
        s.rows = 9;
        s.offset_x = 5000;
        s.offset_y = 5000;
        s.gap_x = 99_999;
        s.sanitize();
        assert!(s.gap_x <= SPACE_MAX);
        assert!(s.fits());
        assert_eq!(s.cols, 1);
        let mut t = PassportSheet::standard();
        t.rows = 9;
        t.offset_y = 5000;
        t.sanitize();
        assert_eq!(t.rows, 3);
        assert!(t.fits());
    }

    #[test]
    fn photo_larger_than_page_stays_one_by_one_and_does_not_fit() {
        let mut s = PassportSheet::standard();
        s.photo_w = 2000;
        s.sanitize();
        assert_eq!(s.cols, 1);
        assert!(!s.fits());
        assert!(s.free_space().0 < 0);
    }

    #[test]
    fn long_edge_pixels() {
        let s = PassportSheet::standard();
        assert_eq!(s.long_edge_px(300), 1772); // 150 mm = 5,9055 Zoll
        assert_eq!(s.long_edge_px(600), 3543);
        // 35 mm bei 600 dpi = 826,77 px; Abweichung unter 0,05 mm.
        let err_mm = (826.77_f32.round() - 826.77).abs() / 600.0 * 25.4;
        assert!(err_mm < 0.05);
    }

    #[test]
    fn rotate_swaps_and_recenters() {
        let mut s = PassportSheet::standard();
        s.rotate_page();
        assert_eq!((s.page_w, s.page_h), (1500, 1000));
        assert!(s.fits());
        assert_eq!(s.cols, 2);
        assert_eq!(s.rows, 2); // 3 Zeilen passen im Querformat nicht mehr
    }

    #[test]
    fn text_round_trip_and_rejects_garbage() {
        let mut s = PassportSheet::standard();
        s.gap_x = 25;
        s.center();
        assert_eq!(PassportSheet::from_text(&s.to_text()), Some(s));
        assert_eq!(PassportSheet::from_text("1,2,3"), None);
        let old = PassportSheet::from_text("1000,1500,350,450,2,3,0,0,150,75").unwrap();
        assert!(old.outline);
        assert_eq!(PassportSheet::from_text("a,1,1,1,1,1,1,1,1,1"), None);
        let clamped = PassportSheet::from_text("5,5,5,5,0,0,0,0,0,0").unwrap();
        assert_eq!(clamped.page_w, SIZE_MIN);
        assert_eq!(clamped.cols, 1);
    }

    #[test]
    fn mm_text_formats() {
        assert_eq!(mm_text(350), "35");
        assert_eq!(mm_text(35), "3,5");
    }

    #[test]
    fn template_reference_values() {
        let t = Template::for_photo(350, 450);
        assert_eq!(t.center_x(), 17.5);
        assert_eq!(t.middle_y(), 22.5);
        assert_eq!(t.eyes_bottom, t.middle_y());
        assert!((t.head_center_y() - 21.0).abs() < 1e-4);
        let big = Template::for_photo(400, 500);
        assert!((big.head_max - 40.0).abs() < 1e-3);
    }
}
