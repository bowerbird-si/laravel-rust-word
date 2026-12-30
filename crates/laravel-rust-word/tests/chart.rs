//! Numeric scatter series and the relationship to the chart part.
use laravel_rust_word::{Chart, Document, Series};
use std::io::{Cursor, Read};
#[test]
fn scatter() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    d.section().paragraph().chart = Some(Chart {
        kind: "scatter".into(),
        title: "Water & ice".into(),
        series: vec![Series {
            name: "Rain".into(),
            categories: vec!["1".into(), "2".into()],
            values: vec![0., -4.],
        }],
        ..Chart::default()
    });
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut xml = String::new();
    zip.by_name("word/charts/chart1.xml")?.read_to_string(&mut xml)?;
    roxmltree::Document::parse(&xml)?;
    assert!(
        xml.contains("<c:xVal><c:numLit>")
            && xml.contains("Water &amp; ice")
            && xml.contains("<c:v>-4</c:v>")
    );
    Ok(())
}
