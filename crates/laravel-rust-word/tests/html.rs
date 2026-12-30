//! Exercise real HTML and the formatted runs from formats.json.
use laravel_rust_word::Document;
#[test]
fn html() -> std::io::Result<()> {
    let doc = Document::from_html(
        "<p><b>blue</b><i style='font-size:14pt;color:#0088AA'> hills</i><p>&lt;Lake&gt;<br>Ω<script>ignored</script>",
    )?;
    let p = &doc.sections[0].paragraphs;
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].runs[0].font.bold, Some(true));
    assert_eq!(p[0].runs[1].font.size, Some(14.));
    let html = doc.html()?;
    assert!(
        html.contains("font-weight:bold")
            && html.contains("#0088AA")
            && html.contains("&lt;Lake&gt;")
            && !html.contains("ignored")
    );
    Ok(())
}
