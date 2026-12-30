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
