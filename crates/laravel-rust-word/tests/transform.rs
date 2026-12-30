//! Finite replacement references and all-story rollback.
use laravel_rust_word::{Document, Font, Paragraph, Template};
#[test]
fn finite_and_transform() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    let s = d.section();
    s.text("${x} ${x}");
    let mut h = Paragraph::default();
    h.push("header", Font::default());
    s.header.push(h);
    let mut t = Template::open(&d.docx()?)?;
    t.set_value("x", r"$0/\0/$1/${99}", 1)?;
    let mut calls = 0;
    let result = t.transform_stories(|xml| {
        calls += 1;
        if calls == 2 {
            return Err(std::io::Error::other("transform"));
        }
        assert!(xml.contains("${x}/${x}// ${x}"));
        Ok(xml.replace("${x}", "edited"))
    });
    assert!(result.is_err());
    assert_eq!(calls, 2);
    assert_eq!(t.variables()?, vec![("x".into(), 3)]);
    Ok(())
}

#[test]
fn replace_xml_block() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("old ${x}");
    let mut t = Template::open(&d.docx()?)?;
    assert!(t.replace_xml_block("x", "p", "<w:p>").is_err());
    t.replace_xml_block("x", "", "<w:p><w:r><w:t>Cloud</w:t></w:r></w:p>")?;
    let doc = Document::from_docx(&t.save()?)?;
    assert_eq!(doc.sections[0].paragraphs[0].runs[0].text, "Cloud");
    Ok(())
}
