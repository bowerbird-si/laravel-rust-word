//! Independent assertions on story ownership, numbering and metadata.
use laravel_rust_word::{
    Cell, Document, Font, Frame, Paragraph, Picture, Property, Table, Template, TextBox,
};
use std::io::{Cursor, Read};
#[test]
fn running_content() -> std::io::Result<()> {
    let raw = include_bytes!("../../../conformance/assets/tile.png");
    let mut pic = Picture::new(
        raw,
        Frame {
            width: 100.,
            ..Frame::default()
        },
    )?;
    pic.watermark = true;
    let mut d = Document::default();
    let s = d.section();
    s.first_header.push(Paragraph {
        picture: Some(Box::new(pic)),
        ..Paragraph::default()
    });
    s.even_header.push(Paragraph {
        preserve: "Page {PAGE}".into(),
        ..Paragraph::default()
    });
    let mut regular = Paragraph::default();
    regular.push("regular", Font::default());
    s.header.push(regular);
    s.footer.push(Paragraph {
        preserve: "{NUMPAGES}".into(),
        ..Paragraph::default()
    });
    let mut inner = Paragraph::default();
    inner.push("frame", Font::default());
    s.text("Lake").text_box = Some(Box::new(TextBox {
        frame: Frame {
            width: 140.,
            height: 90.,
            ..Frame::default()
        },
        content: vec![inner],
        ..TextBox::default()
    }));
    d.settings.even_and_odd_headers = true;
    d.settings.zoom = 125;
    d.settings.auto_hyphenation = Some(true);
    d.properties.title = "Sea & sky".into();
    d.properties
        .custom
        .push(("Created".into(), Property::Date(946684800)));
    let bytes = d.docx()?;
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes))?;
    for (path, text) in [
        ("word/document.xml", "<w:titlePg/>"),
        ("word/document.xml", "frame"),
        ("word/header1.xml", "position:absolute"),
        ("word/header2.xml", "PAGE"),
        ("word/header3.xml", "regular"),
        ("word/footer1.xml", "NUMPAGES"),
        ("word/settings.xml", r#"evenAndOddHeaders w:val="true""#),
        ("docProps/custom.xml", "2000-01-01T00:00:00+00:00"),
    ] {
        let mut value = String::new();
        zip.by_name(path)?.read_to_string(&mut value)?;
        assert!(value.contains(text), "{path}");
    }
    let doc = Document::from_docx(&bytes)?;
    assert_eq!(doc.properties.title, d.properties.title);
    assert_eq!(doc.settings.zoom, 125);
    Ok(())
}
#[test]
fn merged_row_deletion() -> std::io::Result<()> {
    let mut a = Cell::text(1600, "${x}");
    a.merge = Some("restart".into());
    let mut b = Cell::text(1600, "${y}");
    b.merge = Some("continue".into());
    let mut d = Document::default();
    d.section().paragraph().table = Some(Box::new(Table {
        rows: vec![vec![a], vec![b]],
        ..Table::default()
    }));
    let mut t = Template::open(&d.docx()?)?;
    t.clone_row("x", 2)?;
    t.delete_row("x#1")?;
    let v = t.variables()?;
    assert_eq!(v.len(), 3);
    assert_eq!(v[0].0, "y#1");
    Ok(())
}
#[test]
fn legacy_helpers() {
    use laravel_rust_word::{control_escapes, decimal, drawing, unicode_controls, utf8};
    assert_eq!(drawing("pixelsToEmu", 96.), Some(914400.));
    assert_eq!(decimal(23.455, 2).as_deref(), Some("23.46"));
    assert_eq!(
        control_escapes(&control_escapes("\x01\t\x0b", false), true),
        "\x01\t\x0b"
    );
    assert_eq!(utf8(&[0xe9]), "é");
    assert_eq!(unicode_controls("AΩ"), r"A\uc0{\u937}");
}
