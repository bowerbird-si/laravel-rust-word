//! Image bytes, aspect ratio and relationship ownership.
use laravel_rust_word::{Document, Frame, Paragraph, Picture};
use std::io::{Cursor, Read};
#[test]
fn picture_stories() -> std::io::Result<()> {
    let raw = include_bytes!("../../../conformance/assets/tile.png");
    let picture = Picture::new(
        raw,
        Frame {
            width: 31.,
            ..Frame::default()
        },
    )?;
    assert!(Picture::new(&raw[..10], Frame::default()).is_err());
    let mut d = Document::default();
    let s = d.section();
    s.paragraph().picture = Some(Box::new(picture.clone()));
    s.header.push(Paragraph {
        picture: Some(Box::new(picture)),
        ..Paragraph::default()
    });
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    assert!(zip.by_name("word/media/picture2.png").is_err());
    for (name, i) in [("document", 1), ("header1", 1)] {
        let mut xml = String::new();
        zip.by_name(&format!("word/{name}.xml"))?
            .read_to_string(&mut xml)?;
        assert!(xml.contains("height:15.5pt;"));
        xml.clear();
        zip.by_name(&format!("word/_rels/{name}.xml.rels"))?
            .read_to_string(&mut xml)?;
        assert!(xml.contains(&format!("picture{i}.png")));
        let mut data = Vec::new();
        zip.by_name(&format!("word/media/picture{i}.png"))?
            .read_to_end(&mut data)?;
        assert_eq!(data, raw);
    }
    Ok(())
}
