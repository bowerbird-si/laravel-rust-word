//! Exercise row groups and indexed variables.
use laravel_rust_word::{Cell, Document, Table, Template};
#[test]
fn rows() -> std::io::Result<()> {
    let mut d = Document::default();
    let p = d.section().paragraph();
    let mut table = Table::default();
    table
        .rows
        .push(vec![Cell::text(1600, "${x}"), Cell::text(1600, "${y}")]);
    p.table = Some(Box::new(table));
    let mut t = Template::open(&d.docx()?)?;
    t.clone_row("x", 3)?;
    assert_eq!(t.variables()?.len(), 6);
    t.delete_row("x#2")?;
    assert_eq!(t.variables()?.len(), 4);
    Ok(())
}

#[test]
fn required_table_properties() -> std::io::Result<()> {
    use std::io::{Cursor, Read};
    let mut d = Document::default();
    let mut table = Table::default();
    table.rows.push(vec![Cell::text(1200, "a")]);
    d.section().paragraph().table = Some(Box::new(table));
    let mut archive = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
    let mut body = String::new();
    archive.by_name("word/document.xml")?.read_to_string(&mut body)?;
    assert!(body.contains("<w:tblPr/><w:tblGrid>"));
    Ok(())
}

#[test]
fn fill_rows() -> std::io::Result<()> {
    let mut d = Document::default();
    let mut table = Table::default();
    table
        .rows
        .push(vec![Cell::text(900, "${x}"), Cell::text(900, "${y}")]);
    d.section().paragraph().table = Some(Box::new(table));
    let mut t = Template::open(&d.docx()?)?;
    t.fill_rows("x", &[&[("x", "A"), ("y", "B")], &[("x", "C")]])?;
    assert_eq!(t.variables()?, vec![("y#2".into(), 1)]);
    Ok(())
}
