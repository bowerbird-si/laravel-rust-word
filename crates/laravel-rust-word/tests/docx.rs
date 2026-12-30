//! Inspect serialized WordprocessingML, including text from the plain fixture.
use laravel_rust_word::Document;
use std::io::{Cursor, Read};
#[test]
fn plain() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    let s = d.section();
    s.text("Quartz");
    s.text("<& Ω");
    let data = d.docx()?;
    let mut z = zip::ZipArchive::new(Cursor::new(data))?;
    let mut xml = String::new();
    z.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    let doc = roxmltree::Document::parse(&xml)?;
    let texts: Vec<_> = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "t")
        .map(|n| n.text())
        .collect();
    assert_eq!(texts, [Some("Quartz"), Some("<& Ω")]);
    for name in [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/_rels/document.xml.rels",
        "word/styles.xml",
    ] {
        xml.clear();
        z.by_name(name)?.read_to_string(&mut xml)?;
        roxmltree::Document::parse(&xml)?;
    }
    Ok(())
}
