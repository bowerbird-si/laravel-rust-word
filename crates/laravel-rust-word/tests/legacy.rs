//! Word 97 fixture text and character formatting.
use laravel_rust_word::Document;
#[test]
fn legacy() -> std::io::Result<()> {
    for (b, text) in [
        (
            include_bytes!("../../../conformance/cases/ink.doc").as_slice(),
            "Ink",
        ),
        (
            include_bytes!("../../../conformance/cases/lines.doc").as_slice(),
            "First line\nSecond line",
        ),
        (
            include_bytes!("../../../conformance/cases/lake.doc").as_slice(),
            "Quartz lake\nNorth 72",
        ),
    ] {
        let doc = Document::from_doc(b)?;
        let ps = &doc.sections[0].paragraphs;
        let result = ps
            .iter()
            .map(|p| p.runs.iter().map(|r| r.text.as_str()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(result, text);
        if text.starts_with("Quartz") {
            assert!(
                ps[0]
                    .runs
                    .iter()
                    .any(|r| r.text == "lake" && r.font.bold == Some(true))
            )
        }
    }
    assert!(Document::from_doc(b"invalid").is_err());
    Ok(())
}

#[test]
fn binary_controls() -> Result<(), Box<dyn std::error::Error>> {
    let mut b = include_bytes!("../../../conformance/cases/lines.doc").to_vec();
    // Reuse the compound container, replacing its story at equal length.
    let (pos, width) = if let Some(i) = b.windows(5).position(|w| w == b"First") {
        (i, 1)
    } else {
        (
            b.windows(10)
                .position(|w| w == b"F\0i\0r\0s\0t\0")
                .ok_or("story")?,
            2,
        )
    };
    for (i, v) in [
        19, b'x', 19, b'y', 20, b'z', 21, 20, b'A', 21, 7, 1, 2, 5, 8, 11, 30, 31, 12, 14, b'B',
    ]
    .into_iter()
    .enumerate()
    {
        b[pos + width * i] = v;
    }
    let off = u32::from_le_bytes(b[76..80].try_into()?) as usize * 512 + 1024;
    b[off - 1] = 0;
    let name = b.windows(8).position(|w| w == b"W\0o\0r\0d\0").ok_or("name")?;
    b[name..name + 8].copy_from_slice(b"W\0O\0R\0D\0");
    b.push(0);
    let d = Document::from_doc(&b)?;
    let h = d.html()?;
    assert!(
        h.contains(">A<")
            && h.contains("\u{2011}\u{ad}")
            && !h.contains("xyz")
            && h.contains("page-break-before"),
        "{h}"
    );
    d.docx()?;
    d.odt()?;
    d.rtf()?;
    Ok(())
}
