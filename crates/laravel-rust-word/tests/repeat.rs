//! Block indexing includes image arguments.
use laravel_rust_word::{Document, Template};
#[test]
fn repeat() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    let s = d.section();
    for line in [
        "before",
        "${group}",
        "Line ${x} ${pic:60x40}",
        "${/group}",
        "after",
    ] {
        s.text(line);
    }
    let mut t = Template::open(&d.docx()?)?;
    t.clone_block("group", 2, true)?;
    let vars = t.variables()?;
    assert_eq!(vars.len(), 4);
    assert_eq!(vars[0].0, "x#1");
    assert_eq!(vars[3].0, "pic#2:60x40");
    Ok(())
}
