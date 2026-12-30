//! Attachments remain byte-for-byte identical and have their own previews.
use laravel_rust_word::{Document, Frame, Object, Outline, Picture, Shape};
use std::io::{Cursor, Read};
#[test]
fn drawing() -> std::io::Result<()> {
    let raw = include_bytes!("../../../conformance/assets/tile.png");
    let preview = Picture::new(raw, Frame::default())?;
    let mut d = Document::default();
    let s = d.section();
    s.paragraph().shape = Some(Box::new(Shape {
        kind: "curve".into(),
        points: "0,0 1,1 2,3 4,5".into(),
        frame: Frame {
            width: 100.,
            height: 30.,
            ..Default::default()
        },
        outline: Some(Outline {
            weight: 2.,
            end_arrow: "block".into(),
            ..Default::default()
        }),
        ..Default::default()
    }));
    s.paragraph().object = Some(Box::new(Object {
        extension: "xlsx".into(),
        data: b"opaque".as_slice().into(),
        preview,
    }));
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut x = String::new();
    zip.by_name("word/document.xml")?.read_to_string(&mut x)?;
    assert!(x.contains(r#"control2="4,5""#));
    for (path, want) in [
        ("media/icon1.png", raw.as_slice()),
        ("embeddings/object1.bin", b"opaque".as_slice()),
    ] {
        let mut b = Vec::new();
        zip.by_name(&format!("word/{path}"))?.read_to_end(&mut b)?;
        assert_eq!(b, want);
    }
    if let Some(o) = d.sections[0].paragraphs[1].object.as_mut() {
        o.extension = "unknown".into();
    }
    assert!(d.docx().is_err());
    Ok(())
}
