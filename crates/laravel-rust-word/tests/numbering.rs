//! Reuse a list across plain paragraphs and reject invalid depths.
use laravel_rust_word::{Document, ListItem};
use std::io::{Cursor, Read};
#[test]
fn numbering() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.text("first").list = Some(Box::new(ListItem {
        preset: 9,
        ..ListItem::default()
    }));
    s.text("pause");
    s.text("second").list = Some(Box::new(ListItem {
        preset: 9,
        level: 2,
        ..ListItem::default()
    }));
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    assert_eq!(xml.matches(r#"<w:numId w:val="2"/>"#).count(), 2);
    xml.clear();
    zip.by_name("word/numbering.xml")?.read_to_string(&mut xml)?;
    assert!(xml.contains(r#"w:val="lowerRoman""#));
    d.section().text("invalid").list = Some(Box::new(ListItem {
        level: 9,
        ..ListItem::default()
    }));
    assert!(d.docx().is_err());
    Ok(())
}
