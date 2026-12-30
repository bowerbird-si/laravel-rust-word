//! Named style ownership, linked titles, grid geometry and text options.
use laravel_rust_word::{Cell, Document, Font, Instruction, Shading, Style, Table, TableFormat};
use std::io::{Cursor, Read};
#[test]
fn layout() -> std::io::Result<()> {
    let mut d = Document::default();
    d.defaults.font_name = "Metro".into();
    d.defaults.font_size = 12.;
    d.defaults.paper = "A5".into();
    let heading = Style {
        name: "Heading2".into(),
        heading: Some(2),
        font: Some(Font {
            bold: Some(true),
            size: Some(14.),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(d.register_style(heading.clone()), 1);
    assert_eq!(d.register_style(heading), 1);
    assert_eq!(d.styles.len(), 1);
    d.register_style(Style {
        name: "Grid".into(),
        table: Some(TableFormat::default()),
        first_row: Some(Shading {
            fill: "AABBCC".into(),
            ..Default::default()
        }),
        ..Default::default()
    });
    let s = d.section();
    s.page.columns = 2;
    s.page.gap = 500;
    s.title("Lake", 2);
    s.paragraph().push(
        "one",
        Font {
            lang: "nl-BE".into(),
            bold: Some(true),
            italic: Some(true),
            size: Some(10.5),
            position: 2,
            kerning: 1,
            ..Default::default()
        },
    );
    let mut a = Cell::text(1800, "A");
    let mut b = Cell::text(1800, "B");
    a.merge = Some("restart".into());
    b.merge = Some("continue".into());
    a.span = 2;
    b.span = 2;
    s.paragraph().table = Some(Box::new(Table {
        rows: vec![vec![a], vec![b]],
        format: Some(TableFormat {
            name: "Grid".into(),
            border_color: "114477".into(),
            ..Default::default()
        }),
        border: Some(4),
        ..Default::default()
    }));
    s.paragraph().instruction = Some(Box::new(Instruction {
        kind: "DATE".into(),
        text: "today".into(),
        ..Default::default()
    }));
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    for (name, values) in [
        ("styles", vec!["Metro", "Heading2", "AABBCC"]),
        (
            "document",
            vec![
                "Heading2",
                "nl-BE",
                r#"w:num="2""#,
                r#"w:space="500""#,
                r#"<w:gridCol w:w="1800""#,
                r#"w:gridSpan w:val="2""#,
                r#"w:vMerge w:val="restart""#,
                r#"w:vMerge w:val="continue""#,
                "tblBorders",
                "114477",
                "today",
                "DATE",
                "w:kern",
            ],
        ),
    ] {
        let mut xml = String::new();
        zip.by_name(&format!("word/{name}.xml"))?
            .read_to_string(&mut xml)?;
        for v in values {
            assert!(xml.contains(v), "{name}: {v}");
        }
    }
    d.sections[0].paragraph().instruction = Some(Box::new(Instruction {
        kind: "BAD".into(),
        ..Default::default()
    }));
    assert!(d.docx().is_err());
    Ok(())
}
