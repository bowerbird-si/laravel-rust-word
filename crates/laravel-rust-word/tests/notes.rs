//! Check independent story references and range boundaries.
use laravel_rust_word::{Comment, Document, Font, Note, NoteNumbering, Paragraph};
use std::io::{Cursor, Read};
#[test]
fn annotations() -> std::io::Result<()> {
    let mut d = Document::default();
    let s = d.section();
    s.note_numbering = Some(NoteNumbering {
        position: "pageBottom".into(),
        start: Some(3),
        ..Default::default()
    });
    let p = s.text("Lake").push(" end", Font::default());
    let mut comment = Paragraph::default();
    comment.push("check", Font::default());
    p.runs[0].comment = Some(Box::new(Comment {
        author: "E".into(),
        span: 2,
        runs: comment.runs,
        ..Default::default()
    }));
    let mut foot = Paragraph::default();
    foot.link("https://example.org", "Site", false);
    let mut end = Paragraph::default();
    end.push("last", Font::default());
    for (endnote, runs) in [(false, foot.runs), (true, end.runs)] {
        p.push("", Font::default());
        let i = p.runs.len() - 1;
        p.runs[i].note = Some(Box::new(Note {
            endnote,
            runs,
            style: None,
        }));
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    for (path, want) in [
        ("document.xml", r#"<w:numStart w:val="3"/>"#),
        ("comments.xml", "check"),
        ("footnotes.xml", "Site"),
        ("endnotes.xml", "last"),
        ("_rels/footnotes.xml.rels", "https://example.org"),
    ] {
        let mut xml = String::new();
        zip.by_name(&format!("word/{path}"))?.read_to_string(&mut xml)?;
        assert!(xml.contains(want), "{path}");
        if path == "document.xml" {
            assert!(xml.contains("commentRangeStart") && xml.find("commentRangeEnd") > xml.find(" end"));
        }
    }
    if let Some(c) = d.sections[0].paragraphs[0].runs[0].comment.as_mut() {
        c.runs[0].comment = Some(Box::default());
    }
    assert!(d.docx().is_err());
    Ok(())
}
