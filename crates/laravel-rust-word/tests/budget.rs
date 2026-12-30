//! Resource errors report the effective threshold.
use laravel_rust_word::{Document, LimitError, PackageLimits, Template};
#[test]
fn budgets() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("Ink");
    let b = d.docx()?;
    for limits in [
        PackageLimits {
            depth: 1,
            ..Default::default()
        },
        PackageLimits {
            attributes: 1,
            ..Default::default()
        },
        PackageLimits {
            relationships: 1,
            ..Default::default()
        },
        PackageLimits {
            nodes: 1,
            ..Default::default()
        },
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

#[test]
fn stream_budgets() -> std::io::Result<()> {
    fn check<T>(r: std::io::Result<T>) {
        let Err(e) = r else { panic!("ignored budget") };
        assert!(
            e.get_ref()
                .and_then(|e| e.downcast_ref::<LimitError>())
                .is_some_and(|e| e.threshold == 1)
        );
    }
    let mut d = Document::default();
    d.section().text("Ink");
    let small = PackageLimits {
        output_bytes: 1,
        ..Default::default()
    };
    let t = Template::open_with_limits(&d.docx()?, small)?;
    check(t.save());
    let mut out = Vec::new();
    check(
        laravel_rust_word::Writer {
            limits: small,
            ..Default::default()
        }
        .write(&d, &mut out),
    );
    assert!(out.is_empty());
    check(Document::from_rtf_with_limits(
        br"{\rtf1{\b Ink}}",
        PackageLimits {
            depth: 1,
            ..Default::default()
        },
    ));
    check(laravel_rust_word::Format::Html.read_with_limits(
        "<p>Ink</p><p>Sky</p>".as_bytes(),
        PackageLimits {
            nodes: 1,
            ..Default::default()
        },
    ));
    let tile = include_bytes!("../../../conformance/assets/tile.png");
    for l in [
        PackageLimits {
            image_bytes: 1,
            ..Default::default()
        },
        PackageLimits {
            pixels: 1,
            ..Default::default()
        },
    ] {
        check(laravel_rust_word::Picture::with_limits(
            tile,
            Default::default(),
            l,
        ));
    }
    Ok(())
}
