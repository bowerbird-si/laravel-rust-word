//! Numeric scatter series and the relationship to the chart part.
use laravel_rust_word::{Chart, Document, Series};
use std::io::{Cursor, Read};
#[test]
fn scatter() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    d.section().paragraph().chart = Some(Box::new(Chart {
        kind: "scatter".into(),
        grid_y: true,
        value_title: "Rainfall".into(),
        labels: laravel_rust_word::DataLabels {
            percent: true,
            ..Default::default()
        },
        title: "Water & ice".into(),
        series: vec![Series {
            name: "Rain".into(),
            categories: vec!["1".into(), "2".into()],
            values: vec![0., -4.],
        }],
        ..Chart::default()
    }));
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut xml = String::new();
    zip.by_name("word/charts/chart1.xml")?.read_to_string(&mut xml)?;
    roxmltree::Document::parse(&xml)?;
    assert!(
        xml.contains("<c:majorGridlines/>")
            && xml.contains("Rainfall")
            && xml.contains(r#"<c:showPercent val="1"/>"#)
    );
    assert!(
        xml.contains("<c:xVal><c:numLit>")
            && xml.contains("Water &amp; ice")
            && xml.contains("<c:v>-4</c:v>")
    );
    Ok(())
}
#[test]
fn template_chart() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("${plot}");
    let mut t = laravel_rust_word::Template::open(&d.docx()?)?;
    let c = Chart {
        kind: "line".into(),
        series: vec![Series {
            name: String::new(),
            categories: vec!["A".into(), "B".into()],
            values: vec![3., 7.],
        }],
        ..Chart::default()
    };
    t.set_chart("plot", &c)?;
    assert!(t.variables()?.is_empty());
    let mut z = zip::ZipArchive::new(Cursor::new(t.save()?))?;
    z.by_name("word/charts/chart1.xml")?;
    Ok(())
}

#[test]
fn palette() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    let mut c = Chart {
        kind: "pie".into(),
        three_d: true,
        colors: vec!["123456".into(), "abcdef".into()],
        series: vec![Series {
            name: String::new(),
            categories: vec!["X".into(), "Y".into(), "Z".into()],
            values: vec![1., 2., 3.],
        }],
        ..Default::default()
    };
    d.section().paragraph().chart = Some(Box::new(c.clone()));
    let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut x = String::new();
    zip.by_name("word/charts/chart1.xml")?.read_to_string(&mut x)?;
    assert!(
        x.contains("<c:pie3DChart>") && x.matches("123456").count() == 2 && x.matches("abcdef").count() == 1
    );
    c.colors = vec!["invalid".into()];
    d.section().paragraph().chart = Some(Box::new(c));
    assert!(d.docx().is_err());
    Ok(())
}
