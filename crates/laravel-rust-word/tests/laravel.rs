//! Download metadata and filenames.
#![cfg(feature = "laravel")]
use laravel::http::IntoResponse;
use laravel_rust_word::{Document, WordConfig};
#[test]
fn download() -> std::io::Result<()> {
    let mut d = Document::default();
    d.section().text("Order");
    let cfg = WordConfig::default();
    assert!(cfg.download(&d, "bad\r\nname").is_err());
    let res = cfg.download(&d, "order")?.into_response();
    assert_eq!(res.status(), 200);
    assert_eq!(
        res.headers()["content-type"],
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
    );
    Ok(())
}
