//! Reopen a document containing several distinct stories.
use laravel_rust_word::{Atom, Cell, Document, Font, Note, Paragraph, Picture, ReadOptions, Table};
#[test]
fn read_structure() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    let mut header = Paragraph::default();
    header.push("Header", Font::default());
    s.header.push(header);
    s.paragraph().table = Some(Box::new(Table {
        rows: vec![vec![Cell::text(1500, "Lake & sea")]],
        ..Default::default()
    }));
    s.paragraph().formula = vec![Atom::Fraction("1".into(), "3".into())];
    let p = s
        .text("A")
        .line_break()
        .link("https://example.org", "site", false);
    let mut note = Paragraph::default();
    note.push("Below", Font::default());
    p.push("", Font::default());
    p.runs[3].note = Some(Box::new(Note {
        runs: note.runs,
        ..Default::default()
    }));
    p.runs[0].comment = Some(Box::new(laravel_rust_word::Comment {
        author: "Ada".into(),
        runs: note_runs(),
        span: 2,
        ..Default::default()
    }));
    s.paragraph().picture = Some(Box::new(Picture::new(
        include_bytes!("../../../conformance/assets/tile.png"),
        Default::default(),
    )?));
    let data = d.docx()?;
    let doc = Document::from_docx(&data)?;
    let s = &doc.sections[0];
    let ps = &s.paragraphs;
    assert_eq!(s.header[0].runs[0].text, "Header");
    assert!(
        ps[0]
            .table
            .as_ref()
            .is_some_and(|t| t.rows[0][0].content[0].runs[0].text == "Lake & sea")
    );
    assert!(matches!(&ps[1].formula[0],Atom::Fraction(a,b) if a=="1"&&b=="3"));
    assert!(ps[2].runs[1].line_break);
    assert!(
        ps[2].runs[2]
            .link
            .as_ref()
            .is_some_and(|l| l.target == "https://example.org")
    );
    assert!(
        ps[2].runs[3]
            .note
            .as_ref()
            .is_some_and(|n| n.runs[1].text == "Below")
    );
    assert!(ps[3].picture.is_some());
    assert!(
        ps[2].runs[0]
            .comment
            .as_ref()
            .is_some_and(|c| c.author == "Ada" && c.span == 2 && c.runs[0].text == "Review")
    );
    let skipped = ReadOptions {
        skip_images: true,
        ..Default::default()
    }
    .read_docx(&data)?;
    assert!(skipped.sections[0].paragraphs[3].skipped_image);
    Ok(())
}
fn note_runs() -> Vec<laravel_rust_word::Run> {
    let mut p = Paragraph::default();
    p.push("Review", Font::default());
    p.runs
}
