//! Range filtering preserves the original bookmark sequence.
use laravel_rust_word::{Document, Toc};
use std::io::{Cursor, Read};
#[test]
fn contents() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.paragraph().toc = Some(Box::new(Toc {
        min: 2,
        max: Some(2),
        ..Default::default()
    }));
    s.title("One", 1);
    s.title("Two", 2).known_page = 42;
    s.title("Three", 3);
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut x = String::new();
    zip.by_name("word/document.xml")?.read_to_string(&mut x)?;
    assert!(
        x.contains(r#"w:anchor="_Toc1""#)
            && x.matches("<w:hyperlink").count() == 1
            && x.contains(">42</w:t>")
    );
    Ok(())
}
