pub(crate) const WORDNS: &str = r#"http://schemas.openxmlformats.org/wordprocessingml/2006/main"#;
pub(crate) const RELNS: &str = r#"http://schemas.openxmlformats.org/officeDocument/2006/relationships"#;
pub(crate) const TYPESSTART: &str = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>"#;
pub(crate) const RELSSTART: &str =
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
pub(crate) const DOCSTART: &str = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>"#;
pub(crate) const CONTENTTYPE: &str = r#"application/vnd.openxmlformats-officedocument.wordprocessingml."#;
