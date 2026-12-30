//! Exercise ODT constructs which would otherwise collapse to plain text.
use laravel_rust_word::{Atom, Cell, Document, Font, ListItem, Note, Paragraph, Table};
#[test]
fn odt_structure() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.paragraph().table = Some(Box::new(Table {
        rows: vec![vec![Cell::text(1400, "Lake")]],
        ..Default::default()
    }));
    s.text("nest").list = Some(Box::new(ListItem {
        level: 2,
        ..Default::default()
    }));
    s.paragraph().link("https://example.org", "Blue", false);
    s.paragraph().formula = vec![Atom::Fraction("3".into(), "5".into())];
    let mut note = Paragraph::default();
    note.push("Below", Font::default());
    s.text("").runs[0].note = Some(Box::new(Note {
        runs: note.runs,
        ..Default::default()
    }));
    let doc = Document::from_odt(&d.odt()?)?;
    let ps = &doc.sections[0].paragraphs;
    assert!(
        ps[0]
            .table
            .as_ref()
            .is_some_and(|t| t.rows[0][0].content[0].runs[0].text == "Lake")
    );
    assert!(ps[1].list.as_ref().is_some_and(|l| l.level == 2));
    assert!(
        ps[2].runs[0]
            .link
            .as_ref()
            .is_some_and(|l| l.target == "https://example.org")
    );
    assert!(matches!(&ps[3].formula[0],Atom::Fraction(a,b) if a=="3"&&b=="5"));
    assert!(
        ps[4].runs[0]
            .note
            .as_ref()
            .is_some_and(|n| n.runs[0].text == "Below")
    );
    Ok(())
}
