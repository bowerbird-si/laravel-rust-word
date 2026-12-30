//! Direct paragraph options and invalid multipliers.
use laravel_rust_word::{Document, Indentation, ParagraphFormat};
use std::io::{Cursor, Read};
#[test]
fn paragraph_format() -> std::io::Result<()> {
    let mut d = Document::default();
    let p = d.section().text("Ink");
    *p.format = ParagraphFormat {
        keep_next: true,
        alignment: "center".into(),
        line_height: Some(1.5),
        before: Some(33),
        indentation: Some(Indentation {
            left: 720,
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut z = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut xml = String::new();
    z.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    for want in [
        r#"<w:keepNext w:val="1"/>"#,
        r#"w:line="360""#,
        r#"w:before="33""#,
        r#"w:left="720""#,
        r#"<w:jc w:val="center"/>"#,
    ] {
        assert!(xml.contains(want));
    }
    d.sections[0].paragraphs[0].format.line_height = Some(0.);
    assert!(d.docx().is_err());
    Ok(())
}
