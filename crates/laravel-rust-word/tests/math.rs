//! Word math and advisory editing settings.
use laravel_rust_word::{Atom, Document};
use std::io::{Cursor, Read};
#[test]
fn fraction() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    d.section().paragraph().formula = vec![Atom::Fraction("2".into(), "7".into())];
    d.editing = Some("readOnly".into());
    let mut z = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut s = String::new();
    z.by_name("word/document.xml")?.read_to_string(&mut s)?;
    assert!(s.contains("<m:f><m:num>") && s.contains("<m:t>7</m:t>"));
    s.clear();
    z.by_name("word/settings.xml")?.read_to_string(&mut s)?;
    assert!(s.contains("w:edit=\"readOnly\""));
    d.sections[0].paragraphs[0].formula = vec![Atom::Power("y".into(), "2".into())];
    assert!(d.docx().is_err());
    Ok(())
}
