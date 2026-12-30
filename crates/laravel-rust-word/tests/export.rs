//! Exercise the additional HTML content and opt-in running stories.
use laravel_rust_word::{Atom, Document, Field, Font, HtmlOptions, Instruction, Paragraph, TextBox};
#[test]
fn html_stories() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    let text = |v: &str| {
        let mut p = Paragraph::default();
        p.push(v, Font::default());
        p
    };
    s.header.push(text("running title"));
    s.footer.push(text("end marker"));
    s.paragraph().formula = vec![Atom::Fraction("a+b".into(), "2".into())];
    s.paragraph().text_box = Some(Box::new(TextBox {
        content: vec![text("Box & text")],
        ..Default::default()
    }));
    s.field(Field::Page);
    s.paragraph().instruction = Some(Box::new(Instruction {
        kind: "DATE".into(),
        text: "today".into(),
        ..Default::default()
    }));
    s.text("0");
    let body = d.html()?;
    for v in ["running title", "end marker", "PAGE", "DATE"] {
        assert!(!body.contains(v), "{v}");
    }
    for v in [
        r#"alttext="(a+b)/2""#,
        "<mfrac>",
        "Box &amp; text",
        "today",
        ">0</p>",
    ] {
        assert!(body.contains(v), "{v}");
    }
    let full = d.html_with(&HtmlOptions {
        include_headers_and_footers: true,
        ..Default::default()
    })?;
    assert!(full.contains("<header><p>running title") && full.contains("<footer><p>end marker"));
    Ok(())
}
