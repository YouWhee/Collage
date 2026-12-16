//! Minimaler PDF-Schreiber: eine Seite mit einem JPEG-Bild in voller Seitengröße.
//!
//! Das JPEG wird unverändert eingebettet (`DCTDecode`), dadurch sind keine Kompressionsbibliotheken
//! nötig. Die Seitengröße ergibt sich aus Pixelmaßen und DPI (1 pt = 1/72 Zoll). Der Farbraum ist
//! `DeviceRGB`, die Pixel gelten als sRGB.

/// Baut ein PDF mit einer Seite. `jpeg` sind die Bytes einer RGB-JPEG-Datei mit `width` x `height` Pixeln.
pub fn build_pdf(jpeg: &[u8], width: u32, height: u32, dpi: f32) -> Vec<u8> {
    let dpi = if dpi.is_finite() && dpi >= 1.0 {
        dpi
    } else {
        72.0
    };
    let page_w = width as f32 * 72.0 / dpi;
    let page_h = height as f32 * 72.0 / dpi;
    let content = format!("q {page_w:.3} 0 0 {page_h:.3} 0 0 cm /Im0 Do Q\n");

    let mut out: Vec<u8> = Vec::with_capacity(jpeg.len() + 1024);
    let mut offsets: Vec<usize> = Vec::new();

    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut object = |out: &mut Vec<u8>, number: usize, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };

    object(&mut out, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut out, 2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    object(
        &mut out,
        3,
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.3} {page_h:.3}] \
             /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>"
        )
        .as_bytes(),
    );

    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
         /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
        jpeg.len()
    )
    .into_bytes();
    image.extend_from_slice(jpeg);
    image.extend_from_slice(b"\nendstream");
    object(&mut out, 4, &image);

    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content.as_bytes());
    stream.extend_from_slice(b"endstream");
    object(&mut out, 5, &stream);

    let xref_at = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack.windows(needle.len()).position(|w| w == needle)
    }

    #[test]
    fn structure_and_offsets_are_consistent() {
        let jpeg = [0xFF, 0xD8, 1, 2, 3, 0xFF, 0xD9];
        let pdf = build_pdf(&jpeg, 3000, 2000, 300.0);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));

        // startxref zeigt auf "xref".
        let start = find(&pdf, b"startxref\n").unwrap() + "startxref\n".len();
        let end = start + pdf[start..].iter().position(|b| *b == b'\n').unwrap();
        let xref_at: usize = std::str::from_utf8(&pdf[start..end])
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(&pdf[xref_at..xref_at + 4], b"xref");

        // Jeder Eintrag zeigt auf "N 0 obj".
        let table = &pdf[xref_at..];
        let text = String::from_utf8_lossy(table);
        let entries: Vec<&str> = text.lines().skip(3).take(5).collect();
        for (i, entry) in entries.iter().enumerate() {
            let offset: usize = entry[..10].parse().unwrap();
            let expected = format!("{} 0 obj", i + 1);
            assert_eq!(&pdf[offset..offset + expected.len()], expected.as_bytes());
        }
    }

    #[test]
    fn page_size_follows_dpi() {
        let pdf = build_pdf(&[0xFF, 0xD8, 0xFF, 0xD9], 3000, 2000, 300.0);
        let text = String::from_utf8_lossy(&pdf);
        // 3000 px bei 300 dpi = 10 Zoll = 720 pt.
        assert!(text.contains("/MediaBox [0 0 720.000 480.000]"));
        assert!(text.contains("/Width 3000 /Height 2000"));
    }

    #[test]
    fn jpeg_is_embedded_unchanged_and_length_matches() {
        let jpeg: Vec<u8> = (0..=255u8).collect();
        let pdf = build_pdf(&jpeg, 16, 16, 72.0);
        let at = find(&pdf, &jpeg).expect("JPEG-Bytes fehlen");
        assert_eq!(&pdf[at..at + jpeg.len()], jpeg.as_slice());
        assert!(String::from_utf8_lossy(&pdf).contains("/Length 256 >>"));
    }

    #[test]
    fn invalid_dpi_falls_back() {
        let pdf = build_pdf(&[0xFF, 0xD8], 144, 72, f32::NAN);
        assert!(String::from_utf8_lossy(&pdf).contains("[0 0 144.000 72.000]"));
    }
}
