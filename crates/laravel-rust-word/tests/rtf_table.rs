//! Exercise code page decoding and boundaries between stories and cells.
use laravel_rust_word::Document;
#[test]
fn rtf_structure() -> std::io::Result<()> {
    let d=Document::from_rtf(br"{\rtf1\ansi\ansicpg1252{\header Above\par}{\footer Below\par}\trowd\cellx800\cellx2000\intbl A\cell\intbl B\cell\row\pard Caf\'e9{\footnote Help}}")?;
    let s = &d.sections[0];
    let ps = &s.paragraphs;
    assert_eq!(s.header[0].runs[0].text, "Above");
    assert_eq!(s.footer[0].runs[0].text, "Below");
    assert!(
        ps[0]
            .table
            .as_ref()
            .is_some_and(|t| t.rows[0][1].width == 1200 && t.rows[0][0].content[0].runs[0].text == "A")
    );
    assert_eq!(ps[1].runs[0].text, "Café");
    assert!(
        ps[1].runs[1]
            .note
            .as_ref()
            .is_some_and(|n| n.runs[0].text == "Help")
    );
    Ok(())
}
