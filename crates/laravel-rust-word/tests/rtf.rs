//! Exercise the RTF text and Unicode profiles.
use laravel_rust_word::Document;
#[test]
fn rtf() -> std::io::Result<()> {
    let d = Document::from_rtf(br"{\rtf1\ansi alpha\par beta}")?;
    assert_eq!(d.sections[0].paragraphs[1].runs[0].text, "beta");
    let mut d = Document::default();
    let text = "a{\\} Ω📄é";
    d.section().text(text);
    let r = d.rtf()?;
    assert!(r.is_ascii());
    let back = Document::from_rtf(r.as_bytes())?;
    assert_eq!(
        back.sections[0].paragraphs[0]
            .runs
            .iter()
            .map(|r| r.text.as_str())
            .collect::<String>(),
        text
    );
    for b in [r"{\rtf1", r"{\rtf1\bin20 x}", r"{\rtf1\'xx}"] {
        assert!(Document::from_rtf(b.as_bytes()).is_err())
    }
    Ok(())
}
