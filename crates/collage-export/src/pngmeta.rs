//! Ergänzt eine PNG-Datei um die Chunks `sRGB` und `pHYs` (Auflösung in DPI).
//!
//! Der PNG-Encoder der `image`-Bibliothek schreibt diese Angaben nicht. Wir fügen sie direkt nach dem
//! IHDR-Chunk ein, ohne die Bilddaten anzufassen.

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// CRC-32 (IEEE) wie von PNG verlangt.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
    out
}

/// Fügt `sRGB` (wahrnehmungsorientiert) und `pHYs` ein. Gibt `None` zurück, wenn `png` kein
/// gültiger PNG-Anfang ist (dann bleibt die Datei unverändert).
pub fn add_srgb_and_dpi(png: &[u8], dpi: f32) -> Option<Vec<u8>> {
    if png.len() < 33 || png[..8] != SIGNATURE || &png[12..16] != b"IHDR" {
        return None;
    }
    let ihdr_len = u32::from_be_bytes(png[8..12].try_into().ok()?) as usize;
    let after_ihdr = 8 + 12 + ihdr_len;
    if png.len() < after_ihdr {
        return None;
    }
    let dpi = if dpi.is_finite() && dpi > 0.0 {
        dpi
    } else {
        72.0
    };
    // Pixel pro Meter.
    let ppm = (dpi as f64 / 0.0254).round() as u32;
    let mut phys = Vec::with_capacity(9);
    phys.extend_from_slice(&ppm.to_be_bytes());
    phys.extend_from_slice(&ppm.to_be_bytes());
    phys.push(1);

    let mut out = Vec::with_capacity(png.len() + 25);
    out.extend_from_slice(&png[..after_ihdr]);
    out.extend_from_slice(&chunk(b"sRGB", &[0]));
    out.extend_from_slice(&chunk(b"pHYs", &phys));
    out.extend_from_slice(&png[after_ihdr..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kleinste gültige PNG-Datei (1x1, grau) mit korrekten CRCs.
    fn tiny_png() -> Vec<u8> {
        let mut png = SIGNATURE.to_vec();
        png.extend_from_slice(&chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]));
        png.extend_from_slice(&chunk(
            b"IDAT",
            &[0x78, 0x01, 0x62, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01],
        ));
        png.extend_from_slice(&chunk(b"IEND", &[]));
        png
    }

    #[test]
    fn crc_matches_known_value() {
        // Standard-Testvektor: CRC-32 von "123456789".
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        // Bekannter CRC des IEND-Chunks.
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn chunks_are_inserted_after_ihdr() {
        let png = tiny_png();
        let out = add_srgb_and_dpi(&png, 300.0).unwrap();
        assert_eq!(out.len(), png.len() + 13 + 21);
        assert_eq!(&out[33 + 4..33 + 8], b"sRGB");
        assert_eq!(&out[46 + 4..46 + 8], b"pHYs");
        // 300 dpi = 11811 Pixel pro Meter.
        assert_eq!(
            u32::from_be_bytes(out[50 + 4 - 4 + 4..][..4].try_into().unwrap()),
            11811
        );
        // Die restlichen Chunks bleiben unverändert.
        assert_eq!(&out[out.len() - 12..], &png[png.len() - 12..]);
    }

    #[test]
    fn every_chunk_has_a_valid_crc() {
        let out = add_srgb_and_dpi(&tiny_png(), 150.0).unwrap();
        let mut at = 8;
        let mut kinds = Vec::new();
        while at < out.len() {
            let len = u32::from_be_bytes(out[at..at + 4].try_into().unwrap()) as usize;
            let body = &out[at + 4..at + 8 + len];
            let crc = u32::from_be_bytes(out[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(crc32(body), crc);
            kinds.push(String::from_utf8_lossy(&body[..4]).into_owned());
            at += 12 + len;
        }
        assert_eq!(kinds, ["IHDR", "sRGB", "pHYs", "IDAT", "IEND"]);
    }

    #[test]
    fn rejects_non_png() {
        assert!(add_srgb_and_dpi(b"GIF89a....................................", 72.0).is_none());
        assert!(add_srgb_and_dpi(&[], 72.0).is_none());
    }
}
