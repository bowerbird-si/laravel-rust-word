//! Optional local measurements on synthetic documents.
use laravel_rust_word::{Document, Template};
use std::time::Instant;
#[test]
#[ignore]
fn measure() -> std::io::Result<()> {
    for n in [2500, 5000, 10000] {
        let mut d = Document::default();
        let s = d.section();
        for i in 0..n {
            s.text(&format!("Row {i} — ${{item}}"));
        }
        let start = Instant::now();
        let doc = d.docx()?;
        let generated = start.elapsed();
        let start = Instant::now();
        let mut t = Template::open(&doc)?;
        t.set_value("item", "Lake & sky", -1)?;
        let filled = t.save()?;
        let elapsed = start.elapsed();
        let start = Instant::now();
        let read = Document::from_docx(&filled)?;
        assert_eq!(read.sections[0].paragraphs.len(), n);
        println!(
            "MEASURE Rust rows={n} bytes={} generate={generated:?} fill={elapsed:?} read={:?}",
            doc.len(),
            start.elapsed()
        );
    }
    Ok(())
}
