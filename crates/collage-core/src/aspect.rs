//! Seitenverhältnisse und die Berechnung der Ausgabegröße.

use std::fmt;

/// Seitenverhältnis Breite : Höhe, z. B. 3:2.
///
/// Die Werte werden so gespeichert, wie sie angegeben wurden (16:10 bleibt 16:10 und wird nicht zu 8:5 gekürzt).
/// Ob zwei Verhältnisse gleich geformt sind, prüft [`Ratio::same_shape`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ratio {
    w: u32,
    h: u32,
}

/// Die Standard-Seitenverhältnisse der Anwendung.
pub const STANDARD_RATIOS: [Ratio; 7] = [
    Ratio { w: 1, h: 1 },
    Ratio { w: 3, h: 2 },
    Ratio { w: 2, h: 3 },
    Ratio { w: 4, h: 3 },
    Ratio { w: 3, h: 4 },
    Ratio { w: 16, h: 10 },
    Ratio { w: 10, h: 16 },
];

impl Ratio {
    /// Erzeugt ein Verhältnis. `None`, wenn Breite oder Höhe 0 ist.
    pub fn new(w: u32, h: u32) -> Option<Self> {
        (w > 0 && h > 0).then_some(Self { w, h })
    }

    /// Wie [`Ratio::new`], kürzt aber (1200:630 wird 40:21). Für Pixelmaße gedacht.
    pub fn reduced(w: u32, h: u32) -> Option<Self> {
        let ratio = Self::new(w, h)?;
        let g = gcd(w, h);
        Some(Self {
            w: ratio.w / g,
            h: ratio.h / g,
        })
    }

    pub fn w(self) -> u32 {
        self.w
    }

    pub fn h(self) -> u32 {
        self.h
    }

    /// Breite geteilt durch Höhe.
    pub fn value(self) -> f32 {
        self.w as f32 / self.h as f32
    }

    /// Hoch- und Querformat vertauschen.
    pub fn swapped(self) -> Self {
        Self {
            w: self.h,
            h: self.w,
        }
    }

    /// `true`, wenn beide Verhältnisse dieselbe Form haben (8:5 und 16:10).
    pub fn same_shape(self, other: Ratio) -> bool {
        self.w as u64 * other.h as u64 == other.w as u64 * self.h as u64
    }

    /// Ausgabegröße in Pixeln. `long_edge` gilt immer für die **längere** Kante,
    /// die kürzere ergibt sich aus dem Verhältnis (kaufmännisch gerundet, mindestens 1).
    ///
    /// Beispiel: 16:10 bei 6000 px ergibt 6000 × 3750 px.
    pub fn output_size(self, long_edge: u32) -> (u32, u32) {
        let landscape = self.w >= self.h;
        let (long_part, short_part) = if landscape {
            (self.w, self.h)
        } else {
            (self.h, self.w)
        };
        let short = ((long_edge as f64 * short_part as f64) / long_part as f64).round() as u32;
        let short = short.max(1);
        if landscape {
            (long_edge, short)
        } else {
            (short, long_edge)
        }
    }
}

impl fmt::Display for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.w, self.h)
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(w: u32, h: u32, long_edge: u32) -> (u32, u32) {
        Ratio::new(w, h).unwrap().output_size(long_edge)
    }

    #[test]
    fn output_size_uses_long_edge() {
        assert_eq!(size(1, 1, 3000), (3000, 3000));
        assert_eq!(size(3, 2, 3000), (3000, 2000));
        assert_eq!(size(2, 3, 3000), (2000, 3000));
        assert_eq!(size(16, 10, 6000), (6000, 3750));
        assert_eq!(size(10, 16, 6000), (3750, 6000));
        assert_eq!(size(4, 3, 4000), (4000, 3000));
        assert_eq!(size(3, 4, 4000), (3000, 4000));
    }

    #[test]
    fn output_size_rounds_and_never_zero() {
        // 40:21 bei 1500 px: 1500 * 21 / 40 = 787.5 -> 788
        assert_eq!(size(40, 21, 1500), (1500, 788));
        assert_eq!(size(1000, 1, 10), (10, 1));
    }

    #[test]
    fn rejects_zero() {
        assert!(Ratio::new(0, 3).is_none());
        assert!(Ratio::new(3, 0).is_none());
        assert!(Ratio::reduced(0, 0).is_none());
    }

    #[test]
    fn reduced_and_same_shape() {
        let r = Ratio::reduced(1200, 630).unwrap();
        assert_eq!((r.w(), r.h()), (40, 21));
        let sixteen_ten = Ratio::new(16, 10).unwrap();
        assert_eq!(sixteen_ten.to_string(), "16:10");
        assert!(sixteen_ten.same_shape(Ratio::new(8, 5).unwrap()));
        assert!(!sixteen_ten.same_shape(Ratio::new(3, 2).unwrap()));
    }

    #[test]
    fn swapped_and_value() {
        let r = Ratio::new(3, 2).unwrap();
        assert_eq!(r.swapped(), Ratio::new(2, 3).unwrap());
        assert!((r.value() - 1.5).abs() < 1e-6);
    }

    #[test]
    fn standard_ratios_are_complete() {
        let names: Vec<String> = STANDARD_RATIOS.iter().map(|r| r.to_string()).collect();
        assert_eq!(names, ["1:1", "3:2", "2:3", "4:3", "3:4", "16:10", "10:16"]);
    }
}
