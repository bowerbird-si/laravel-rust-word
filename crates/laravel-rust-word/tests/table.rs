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
    p.table = Some(table);
    let mut t = Template::open(&d.docx()?)?;
    t.clone_row("x", 3)?;
    assert_eq!(t.variables()?.len(), 6);
    t.delete_row("x#2")?;
    assert_eq!(t.variables()?.len(), 4);
    Ok(())
}
