//! Reopen a template and save over the original file.
use laravel_rust_word::{Document, Template};
#[test]
fn files() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("example.docx");
    let mut d = Document::default();
    d.section().text("${name}");
    Template::open(&d.docx()?)?.save_as(&path)?;
    let mut t = Template::open_file(&path)?;
    t.set_value("name", "Ada", -1)?;
    t.save_as(&path)?;
    let doc = Document::from_docx(&std::fs::read(path)?)?;
    assert_eq!(doc.sections[0].paragraphs[0].runs[0].text, "Ada");
    Ok(())
}
