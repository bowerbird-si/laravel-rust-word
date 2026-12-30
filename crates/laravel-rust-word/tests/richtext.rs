//! Check the visible RTF representation of structured content.
use laravel_rust_word::{Atom, Cell, Document, Font, Note, Paragraph, Table, TextBox};
#[test]
fn rich_content() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.paragraph().formula = vec![Atom::Fraction("a+b".into(), "2".into())];
    let mut inner = Paragraph::default();
    inner.push("Box", Font::default());
    s.paragraph().text_box = Some(Box::new(TextBox {
        content: vec![inner],
        ..Default::default()
    }));
    s.paragraph().table = Some(Box::new(Table {
        rows: vec![vec![Cell::text(1500, "Blue")]],
        ..Default::default()
    }));
    s.paragraph().link("https://example.org", "Visit", false);
    let mut note = Paragraph::default();
    note.push("Below", Font::default());
    s.text("").runs[0].note = Some(Box::new(Note {
        runs: note.runs,
        ..Default::default()
    }));
    let raw = d.rtf()?;
    for v in [
        "(a+b)/2",
        "Box",
        "Blue",
        r"\cellx1500",
        "HYPERLINK",
        "Visit",
        r"\footnote",
        "Below",
    ] {
        assert!(raw.contains(v), "{v}");
    }
    Ok(())
}

#[test]
fn list_markers() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("Item").list = Some(Box::new(laravel_rust_word::ListItem {
        preset: 9,
        level: 1,
        ..Default::default()
    }));
    let x = d.rtf()?;
    assert!(
        x.contains(r"\listtable")
            && x.contains(r"\listoverride\listid10\listoverridecount0\ls10")
            && x.contains(r"\ls10\ilvl1 {Item}\par")
    );
    Ok(())
}
