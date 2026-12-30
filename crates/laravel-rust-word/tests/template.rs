//! Exercise split macros, literal replacement and per-story limits.
use laravel_rust_word::{Document, Font, Paragraph, Template};
#[test]
fn split() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    let s = d.section();
    s.paragraph()
        .push("a $", Font::default())
        .push("{na", Font::default())
        .push("me} b", Font::default());
    s.text("${name}");
    let mut h = Paragraph::default();
    h.push("${name}", Font::default());
    s.header.push(h);
    let mut t = Template::open(&d.docx()?)?;
    assert_eq!(t.variables()?, vec![("name".to_owned(), 3)]);
    t.set_value("name", "<x>&\r\nΩ", 1)?;
    assert_eq!(t.variables()?, vec![("name".to_owned(), 1)]);
    let bytes = t.save()?;
    let u = Template::open(&bytes)?;
    assert_eq!(u.variables()?, t.variables()?);
    Ok(())
}
#[test]
fn values() -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::Value;
    use std::io::{Cursor, Read};
    let cases: Value = serde_json::from_str(include_str!("../../../conformance/cases/templates.json"))?;
    let fixtures: Value = serde_json::from_str(include_str!("../../../conformance/fixtures/templates.json"))?;
    let mut checked = 0;
    for case in cases["cases"].as_array().ok_or("cases")? {
        let id = case["id"].as_str().ok_or("id")?;
        if !id.starts_with("values-replace-") {
            continue;
        }
        let out = &fixtures["cases"]
            .as_array()
            .ok_or("fixtures")?
            .iter()
            .find(|f| f["id"] == id)
            .ok_or("fixture")?["out"];
        let mut d = Document::default();
        d.section()
            .text(case["nodes"][0][2][0][1][0].as_str().ok_or("input")?);
        let mut t = Template::open(&d.docx()?)?;
        let call = &case["template"][0];
        assert_eq!(t.variables()?, vec![("x".into(), 1)]);
        t.set_value(
            call[1].as_str().ok_or("name")?,
            call[2].as_str().ok_or("value")?,
            -1,
        )?;
        assert!(t.variables()?.is_empty());
        let mut xml = String::new();
        zip::ZipArchive::new(Cursor::new(t.save()?))?
            .by_name("word/document.xml")?
            .read_to_string(&mut xml)?;
        let doc = roxmltree::Document::parse(&xml)?;
        let actual: Vec<_> = doc
            .descendants()
            .filter_map(|n| match n.tag_name().name() {
                "t" => Some(n.text().unwrap_or_default()),
                "br" => Some("\n"),
                _ => None,
            })
            .collect();
        let expected: Vec<_> = out["parts"]["word/document.xml"][1][2][3]
            .as_array()
            .ok_or("run")?
            .iter()
            .skip(3)
            .map(|n| {
                if n[0] == "w:br" {
                    "\n"
                } else {
                    n[2].as_str().unwrap_or_default()
                }
            })
            .collect();
        assert_eq!(actual, expected, "{id}");
        checked += 1;
    }
    assert_eq!(checked, 15);
    Ok(())
}
#[test]
fn failed_edits_preserve_values() -> Result<(), Box<dyn std::error::Error>> {
    assert!(Template::open(b"not a package").is_err());
    let mut d = Document::default();
    let s = d.section();
    s.text("${g}");
    s.text("${x}");
    s.text("${/g}");
    let mut t = Template::open(&d.docx()?)?;
    let before = t.save()?;
    assert!(t.delimiters("", "}").is_err());
    assert!(t.clone_block("g", usize::MAX, true).is_err());
    assert!(t.set_value("x", "\0", -1).is_err());
    assert!(t.delete_row("x").is_err());
    assert_eq!(before, t.save()?);
    Ok(())
}
#[test]
fn single_pass() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("${x} ${y}");
    let mut w = Template::open(&d.docx()?)?;
    w.set_values(&[("x", "${y}"), ("y", "done")])?;
    let doc = Document::from_docx(&w.save()?)?;
    assert_eq!(doc.sections[0].paragraphs[0].runs[0].text, "${y} done");
    Ok(())
}

#[test]
fn scoped_block_values() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    let s = d.section();
    for x in ["${x}", "${group}", "${x} ${y}", "${/group}"] {
        s.text(x);
    }
    let mut t = Template::open(&d.docx()?)?;
    assert!(t.block_xml("group")?.ok_or("block")?.contains("${x}"));
    assert!(t.replace_block_xml("group", "<w:p>").is_err());
    t.fill_block("group", &[&[("x", "A&B")], &[("x", "B"), ("y", "C")]])?;
    assert_eq!(t.variables()?, vec![("x".into(), 1), ("y".into(), 1)]);
    assert!(t.block_xml("group")?.is_none());
    Ok(())
}

#[test]
fn repair_at_open() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section()
        .paragraph()
        .push("a $", Font::default())
        .push(
            "{na",
            Font {
                italic: Some(true),
                ..Font::default()
            },
        )
        .push("me} b", Font::default());
    let mut t = Template::open(&d.docx()?)?;
    t.set_rich(
        "name",
        "Ridge",
        Font {
            bold: Some(true),
            ..Font::default()
        },
    )?;
    assert!(t.variables()?.is_empty());
    Ok(())
}

#[test]
fn parallel_values() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("[[a]]/[[b]]/[[c]]");
    let mut t = Template::open(&d.docx()?)?;
    t.delimiters("[[", "]]")?;
    t.set_parallel(&["a", "b", "c"], &["[[b]]", "ok"])?;
    let out = Document::from_docx(&t.save()?)?;
    assert_eq!(out.sections[0].paragraphs[0].runs[0].text, "[[b]]/ok/");
    Ok(())
}
