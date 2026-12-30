//! Exercise format selection with and without a writable staging directory.
use laravel_rust_word::{Document, Format, Writer};
#[test]
fn writer() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("Lake");
    let dir = tempfile::tempdir()?;
    let mut w = Writer {
        directory: Some(dir.path().into()),
        use_disk_caching: true,
        ..Default::default()
    };
    for format in [Format::Word2007, Format::ODText, Format::Html, Format::Rtf] {
        w.format = format;
        let mut buf = Vec::new();
        w.write(&d, &mut buf)?;
        format.read(buf.as_slice())?;
    }
    assert_eq!(dir.path().read_dir()?.count(), 0);
    w.directory = Some(dir.path().join("missing"));
    assert!(w.write(&d, Vec::new()).is_err());
    w.format = Format::MsDoc;
    assert!(w.write(&d, Vec::new()).is_err());
    assert!("unknown".parse::<Format>().is_err());
    Ok(())
}
