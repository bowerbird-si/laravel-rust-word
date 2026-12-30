//! Opting into pre-escaped text never accepts elements.
use laravel_rust_word::{Document, Font, Template, TextEncoding};
#[test]
fn escaping() -> std::io::Result<()> {
    let mut d = Document::default();
    let p = d.section().text("${x}");
    p.push_encoded("A &amp; B", Font::default(), TextEncoding::PreEscapedXml)?;
    assert!(
        p.push_encoded("<br/>", Font::default(), TextEncoding::PreEscapedXml)
            .is_err()
    );
    let mut t = Template::open(&d.docx()?)?;
    t.set_encoded_value("x", "&lt;ok&gt;", -1, TextEncoding::PreEscapedXml)?;
    let out = Document::from_docx(&t.save()?)?;
    let runs = &out.sections[0].paragraphs[0].runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text, "<ok>");
    assert_eq!(runs[1].text, "A & B");
    Ok(())
}
