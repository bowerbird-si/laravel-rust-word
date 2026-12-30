//! Literal delimiters and names, mixed case, story isolation and formatting.
use laravel_rust_word::{Document, Font, Paragraph, Template};
use std::io::{Cursor, Read};
#[test]
fn literal_block() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    let mut h = Paragraph::default();
    h.push("[[a.(]]", Font::default());
    s.header.push(h);
    s.text("[[A.(]]");
    s.paragraph().push(
        "[[x]]",
        Font {
            bold: Some(true),
            ..Font::default()
        },
    );
    s.text("[[/a.(]]");
    let raw = d.docx()?;
    let mut t = Template::open(&raw)?;
    t.delimiters("[[", "]]")?;
    assert!(!t.clone_block("aX(", 2, true)?);
    assert!(t.clone_block("a.(", 2, true)?);
    let mut before = zip::ZipArchive::new(Cursor::new(raw))?;
    let mut after = zip::ZipArchive::new(Cursor::new(t.save()?))?;
    let mut a = String::new();
    let mut b = String::new();
    before.by_name("word/header1.xml")?.read_to_string(&mut a)?;
    after.by_name("word/header1.xml")?.read_to_string(&mut b)?;
    assert_eq!(a, b);
    b.clear();
    after.by_name("word/document.xml")?.read_to_string(&mut b)?;
    assert!(b.contains("[[x#1]]") && b.contains("[[x#2]]"));
    assert_eq!(b.matches(r#"<w:b w:val="1""#).count(), 2);
    Ok(())
}
