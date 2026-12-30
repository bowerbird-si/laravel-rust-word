//! Test section layout.
use laravel_rust_word::Document;
use std::io::{Cursor, Read};
#[test]
fn paper() -> std::io::Result<()> {
    let mut d = Document::default();
    let page = &mut d.section().page;
    page.paper("Legal")?;
    page.landscape(true);
    page.landscape(true);
    page.gutter = 125;
    page.vertical = "center".into();
    let mut z = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut xml = String::new();
    z.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    for want in [
        r#"w:w="20160""#,
        r#"w:h="12240""#,
        r#"w:gutter="125""#,
        r#"<w:vAlign w:val="center"/>"#,
    ] {
        assert!(xml.contains(want));
    }
    Ok(())
}
