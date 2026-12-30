//! Inspect list levels and other information missing in the reference output.
use laravel_rust_word::{Document, Font, ListItem, Note, Paragraph};
use std::io::{Cursor, Read};
#[test]
fn odt_content() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    for (text, preset, level) in [("one", 9, 0), ("two", 9, 1), ("star", 1, 0)] {
        s.text(text).list = Some(Box::new(ListItem {
            level,
            preset,
            ..Default::default()
        }));
    }
    let mut note = Paragraph::default();
    note.push("below", Font::default());
    let p = s.text("body");
    p.push("", Font::default());
    p.runs[1].note = Some(Box::new(Note {
        runs: note.runs,
        ..Default::default()
    }));
    s.text("a\nb");
    let mut z = zip::ZipArchive::new(Cursor::new(d.odt()?))?;
    let mut content = String::new();
    z.by_name("content.xml")?.read_to_string(&mut content)?;
    for want in [
        r#"text:list-style style:name="List9""#,
        r#"text:list-level-style-number text:level="2" style:num-format="a""#,
        r#"text:bullet-char="▪""#,
        r#"<text:list-item><text:list text:style-name="List9""#,
        "<text:note-body>",
        "below",
        "a<text:line-break/>b",
    ] {
        assert!(content.contains(want), "{want}");
    }
    Ok(())
}

#[test]
fn picture_description() -> std::io::Result<()> {
    let mut pic = laravel_rust_word::Picture::new(
        include_bytes!("../../../conformance/assets/tile.png"),
        Default::default(),
    )?;
    pic.alt = "Blue & <green>".into();
    let mut d = Document::default();
    d.section().paragraph().picture = Some(Box::new(pic));
    let doc = Document::from_odt(&d.odt()?)?;
    let p = &doc.sections[0].paragraphs[0];
    assert!(p.runs.is_empty() && p.picture.as_ref().is_some_and(|pic| pic.alt == "Blue & <green>"));
    Ok(())
}
