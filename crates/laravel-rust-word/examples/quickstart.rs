//! Fill a DOCX template in memory.
use laravel_rust_word::{Document, Template};

fn main() -> std::io::Result<()> {
    let mut doc = Document::default();
    doc.section().text("Order ${number}");
    let mut template = Template::open(&doc.docx()?)?;
    template.set_value("number", "A-42", -1)?;
    let bytes = template.save()?;
    println!("Created {} bytes", bytes.len());
    Ok(())
}
