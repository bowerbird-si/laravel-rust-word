//! Check automatic size, selection, reading order and change tracking.
use laravel_rust_word::{Control, Document, Font, FormField, Revision, Ruby};
use std::io::{Cursor, Read};
#[test]
fn controls() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.paragraph().form = Some(Box::new(FormField {
        kind: "checkbox".into(),
        name: "A&B".into(),
        default: "1".into(),
        value: "0".into(),
        ..Default::default()
    }));
    s.paragraph().form = Some(Box::new(FormField {
        kind: "dropdown".into(),
        entries: vec!["one".into(), "two".into()],
        default: "1".into(),
        ..Default::default()
    }));
    for _ in 0..2 {
        s.paragraph().control = Some(Box::new(Control {
            choices: vec![("key".into(), "a<b".into())],
            value: "a<b".into(),
            ..Default::default()
        }));
    }
    s.paragraph().ruby = Some(Box::new(Ruby {
        base: "海".into(),
        annotation: "うみ".into(),
        alignment: "center".into(),
        ..Default::default()
    }));
    let p = s.text("old").push("new", Font::default());
    p.runs[0].revision = Some(Box::new(Revision {
        author: "A&B".into(),
        deleted: true,
        ..Default::default()
    }));
    p.runs[1].revision = Some(Box::new(Revision {
        author: "C".into(),
        ..Default::default()
    }));
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")?.read_to_string(&mut xml)?;
    for want in [
        "<w:sizeAuto/>",
        r#"<w:checked w:val="0"/>"#,
        r#"<w:result w:val="1"/>"#,
        r#"w:displayText="a&lt;b" w:value="key""#,
        r#"<w:id w:val="1"/>"#,
        r#"<w:id w:val="2"/>"#,
        r#"<w:rubyAlign w:val="center"/>"#,
        ">うみ<",
        ">海<",
        r#"w:author="A&amp;B""#,
        ">old</w:delText>",
        "<w:ins ",
    ] {
        assert!(xml.contains(want), "{want}");
    }
    d.sections[0].paragraph().form = Some(Box::new(FormField {
        kind: "dropdown".into(),
        value: "5".into(),
        ..Default::default()
    }));
    assert!(d.docx().is_err());
    Ok(())
}
