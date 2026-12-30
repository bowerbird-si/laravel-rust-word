//! Reopen the styled paragraph from the format cases.
use laravel_rust_word::{Document, Font};
#[test]
fn read_runs() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section()
        .paragraph()
        .push(
            "blue",
            Font {
                bold: Some(true),
                ..Font::default()
            },
        )
        .push(
            " hills",
            Font {
                italic: Some(true),
                size: Some(14.),
                colour: Some("0088AA".into()),
                ..Font::default()
            },
        );
    let read = Document::from_docx(&d.docx()?)?;
    let runs = &read.sections[0].paragraphs[0].runs;
    assert_eq!(runs[0].text, "blue");
    assert_eq!(runs[0].font.bold, Some(true));
    assert_eq!(runs[1].text, " hills");
    assert_eq!(runs[1].font.size, Some(14.));
    assert_eq!(runs[1].font.colour.as_deref(), Some("0088AA"));
    assert_eq!(runs[1].font.italic, Some(true));
    Ok(())
}
#[test]
fn run_flags() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().paragraph().push(
        "Ink",
        Font {
            rtl: true,
            hidden: true,
            no_proof: true,
            position: -2,
            scale: 125,
            ..Font::default()
        },
    );
    let out = Document::from_docx(&d.docx()?)?;
    let f = &out.sections[0].paragraphs[0].runs[0].font;
    assert!(f.rtl && f.hidden && f.no_proof);
    assert_eq!((f.position, f.scale), (-2, 125));
    Ok(())
}

#[test]
fn extract_variables() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.paragraph()
        .push("${na", Font::default())
        .push("me}", Font::default());
    s.text("${ a }");
    s.text("${a}");
    assert_eq!(Document::extract_variables(&d.docx()?)?, ["name", "a", "a"]);
    Ok(())
}
