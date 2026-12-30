//! Styled template values preserve surrounding text.
use laravel_rust_word::{Document, Font, Template};
#[test]
fn rich() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("before ${x} after");
    let mut t = Template::open(&d.docx()?)?;
    t.set_rich(
        "x",
        "Rich",
        Font {
            bold: Some(true),
            ..Font::default()
        },
    )?;
    let out = Document::from_docx(&t.save()?)?;
    let runs = &out.sections[0].paragraphs[0].runs;
    assert_eq!(runs[1].font.bold, Some(true));
    assert_eq!(runs[0].text, "before ");
    assert_eq!(runs[2].text, " after");
    Ok(())
}
#[test]
fn control() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{Cursor, Read};
    let mut d = Document::default();
    d.section().text("${flag}");
    let mut w = Template::open(&d.docx()?)?;
    w.set_checkbox("flag", true)?;
    assert_eq!(w.variables()?.len(), 1);
    w.set_update_fields(true)?;
    w.set_update_fields(false)?;
    let mut z = zip::ZipArchive::new(Cursor::new(w.save()?))?;
    let mut s = String::new();
    z.by_name("word/settings.xml")?.read_to_string(&mut s)?;
    assert!(s.contains("w:val=\"false\""));
    Ok(())
}

#[test]
fn checkbox() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("${placeholder}");
    for (checked, glyph) in [(true, "☒"), (false, "☐")] {
        let mut t = Template::open(&d.docx()?)?;
        t.replace_xml_block("placeholder","p",r#"<w:p xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"><w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val="0"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:t>${flag}</w:t></w:r></w:sdtContent></w:sdt></w:p>"#)?;
        t.set_checkbox("flag", checked)?;
        let out = Document::from_docx(&t.save()?)?;
        assert_eq!(out.sections[0].paragraphs[0].runs[0].text, glyph);
    }
    Ok(())
}
