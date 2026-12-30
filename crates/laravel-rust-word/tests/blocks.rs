//! Word paragraph types.
use laravel_rust_word::{Document, Field, Font};
use std::io::{Cursor, Read};
#[test]
fn document_blocks() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.title("Waves", 1);
    s.paragraph()
        .push("one", Font::default())
        .line_break()
        .push("two", Font::default());
    s.page_break();
    s.title("Lake", 2);
    s.field(Field::Page);
    let mut z = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut xml = String::new();
    z.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    for want in [
        r#"w:name="_Toc0""#,
        r#"w:name="_Toc1""#,
        r#"<w:br/>"#,
        r#"<w:br w:type="page"/>"#,
        r#"<w:instrText xml:space="preserve"> PAGE </w:instrText>"#,
    ] {
        assert!(xml.contains(want));
    }
    Ok(())
}
