//! Exercise HTML5 parsing, inheritance and caller-supplied image resolution.
use laravel_rust_word::{Document, HtmlImport};
#[test]
fn import_fragment() -> std::io::Result<()> {
    let d = Document::from_html(
        r#"<style>.lead {font-weight:bold}</style><p class="lead">One<p>Two<img src="local" alt="drawing"><ol><li>Three<li>Four</ol><table><tr><td>A</td></tr></table>"#,
    )?;
    let ps = &d.sections[0].paragraphs;
    assert_eq!(ps.len(), 5);
    assert_eq!(ps[0].runs[0].font.bold, Some(true));
    assert_eq!(ps[1].runs[1].text, "drawing");
    assert!(ps[2].list.is_some() && ps[3].list.is_some());
    assert!(
        ps[4]
            .table
            .as_ref()
            .is_some_and(|t| t.rows[0][0].content[0].runs[0].text == "A")
    );
    let resolve = |src: &str| {
        assert_eq!(src, "tile");
        Ok(include_bytes!("../../../conformance/assets/tile.png").to_vec())
    };
    let img = HtmlImport {
        resolve: Some(&resolve),
        ..Default::default()
    }
    .read(r#"<p><img src="tile" alt="Blue"></p>"#)?;
    assert!(
        img.sections[0].paragraphs[0]
            .picture
            .as_ref()
            .is_some_and(|p| p.alt == "Blue")
    );
    Ok(())
}
