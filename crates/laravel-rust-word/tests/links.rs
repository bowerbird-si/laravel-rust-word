//! Hyperlink destinations remain local to the source story.
use laravel_rust_word::{Document, Paragraph};
use std::io::{Cursor, Read};
#[test]
fn links() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.paragraph()
        .link("https://example.org/a?x=3&y=4", "Site", false)
        .link("chapter", "Chapter", true);
    let mut header = Paragraph::default();
    header.link("https://example.org/", "Header", false);
    s.header.push(header);
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut xml = String::new();
    zip.by_name("word/_rels/header1.xml.rels")?
        .read_to_string(&mut xml)?;
    assert!(xml.contains(r#"TargetMode="External""#));
    xml.clear();
    zip.by_name("word/_rels/document.xml.rels")?
        .read_to_string(&mut xml)?;
    assert!(xml.contains("&amp;y=4"));
    d.sections[0].paragraph().link("file:///local", "No", false);
    assert!(d.docx().is_err());
    Ok(())
}
