//! Exercise the plain and styled paragraphs from formats.json.
use laravel_rust_word::{Document, Font};
#[test]
fn paragraphs() {
    let mut d = Document::default();
    let section = d.section();
    section.text("Quartz");
    section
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
    assert_eq!(section.paragraphs.len(), 2);
    assert_eq!(section.paragraphs[1].runs[1].text, " hills");
    assert_eq!(section.page.width, 11906);
}
