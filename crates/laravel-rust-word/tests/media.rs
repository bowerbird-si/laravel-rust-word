//! Test literal image arguments and lazy image loading.
use laravel_rust_word::{Document, ImageOptions, Template};
use std::io::{Cursor, Read};
#[test]
fn picture() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    d.section().text("left ${logo:50x20} right");
    let mut t = Template::open(&d.docx()?)?;
    t.set_image("absent", ImageOptions::default(), || panic!("called supplier"))?;
    t.set_image("logo", ImageOptions::default(), || {
        Ok(include_bytes!("../../../conformance/assets/tile.png").to_vec())
    })?;
    let mut z = zip::ZipArchive::new(Cursor::new(t.save()?))?;
    let mut xml = String::new();
    z.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    assert!(xml.contains("width:40px;height:20px"));
    assert!(t.variables()?.is_empty());
    Ok(())
}
