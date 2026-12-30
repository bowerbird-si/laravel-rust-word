//! Advisory editing options, salt and spin count.
use laravel_rust_word::Document;
use std::io::{Cursor, Read};
#[test]
fn editing_password() -> Result<(), Box<dyn std::error::Error>> {
    let mut d = Document {
        editing: Some("forms".into()),
        ..Default::default()
    };
    d.section().text("Lake");
    assert!(d.settings.set_editing_password("", Some(b"short"), 0).is_err());
    let mut xml =
        |password: &str, salt: Option<&[u8]>, count: u32| -> Result<String, Box<dyn std::error::Error>> {
            d.settings.set_editing_password(password, salt, count)?;
            let mut zip = zip::ZipArchive::new(Cursor::new(d.docx()?))?;
            let mut s = String::new();
            zip.by_name("word/settings.xml")?.read_to_string(&mut s)?;
            Ok(s)
        };
    let first = xml("synthetic", None, 0)?;
    assert!(
        first != xml("synthetic", None, 0)?
            && !first.contains("synthetic")
            && first.contains(r#"w:cryptSpinCount="100000""#)
    );
    let salt = Some(&b"0123456789abcdef"[..]);
    let fixed = xml("synthetic", salt, 3)?;
    assert!(fixed == xml("synthetic", salt, 3)? && fixed != xml("synthetic", salt, 5)?);
    assert!(!xml("", None, 0)?.contains("w:hash"));
    Ok(())
}
