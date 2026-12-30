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

#[test]
fn package_view() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("Ink");
    let mut t = Template::open(&d.docx()?)?;
    t.reject_active_content()?;
    let key = "word/document.xml";
    assert!(t.parts().any(|v| v == key));
    let original = t.part(key).unwrap_or_default().to_vec();
    assert!(t.replace_part(key, b"<").is_err());
    assert_eq!(t.part(key), Some(original.as_slice()));
    t.replace_part(key, &original)?;
    let dir = tempfile::tempdir()?;
    let file = t.temporary_file(dir.path())?;
    let path = file.path().to_owned();
    Template::open_file(&path)?;
    drop(file);
    assert!(!path.exists());
    d.section().paragraph().link("https://example.org", "Blue", false);
    assert!(Template::open(&d.docx()?)?.reject_active_content().is_err());
    Ok(())
}
