//! Resource errors report the effective threshold.
use laravel_rust_word::{Document, LimitError, PackageLimits, Template};
#[test]
fn budgets() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("Ink");
    let b = d.docx()?;
    for limits in [
        PackageLimits {
            input_bytes: 1,
            ..Default::default()
        },
        PackageLimits {
            entry_bytes: 1,
            ..Default::default()
        },
        PackageLimits {
            expanded_bytes: 1,
            ..Default::default()
        },
        PackageLimits {
            entries: 1,
            ..Default::default()
        },
    ] {
        let Err(e) = Template::open_with_limits(&b, limits) else {
            panic!("budget ignored")
        };
        let limit = e
            .get_ref()
            .and_then(|e| e.downcast_ref::<LimitError>())
            .ok_or_else(|| std::io::Error::other("missing error details"))?;
        assert_eq!(limit.threshold, 1);
    }
    Ok(())
}
