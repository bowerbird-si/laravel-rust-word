//! Check the ODF package layout and text boundaries.
use laravel_rust_word::{Document, Font};
#[test]
fn odt() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document::default();
    d.section()
        .paragraph()
        .push(
            "blue",
            Font {
                bold: Some(true),
                ..Font::default()
            },
        )
        .push(" hills  Ω\t<&\n", Font::default());
    let b = d.odt()?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&b))?;
    let first = zip.by_index(0)?;
    assert_eq!(first.name()?, "mimetype");
    assert_eq!(first.compression(), zip::CompressionMethod::Stored);
    let out = Document::from_odt(&b)?;
    let runs = &out.sections[0].paragraphs[0].runs;
    assert_eq!(runs[0].font.bold, Some(true));
    assert_eq!(
        runs.iter().map(|r| r.text.as_str()).collect::<String>(),
        "blue hills  Ω\t<&\n"
    );
    Ok(())
}
