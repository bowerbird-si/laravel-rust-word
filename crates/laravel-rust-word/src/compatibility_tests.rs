use crate::{
    Document,
    docx::{Parts, pack},
};
#[test]
fn office_variants() -> std::io::Result<()> {
    for mime in [
        "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml",
        "application/vnd.ms-word.document.macroEnabled.main+xml",
        "application/vnd.ms-word.template.macroEnabledTemplate.main+xml",
    ] {
        let mut data=pack(&Parts::from([
 ("[Content_Types].xml".into(),r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="MIME"/></Types>"#.replace("MIME",mime).into_bytes()),
 ("word/document.xml".into(),concat!("\u{feff}",r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
 xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
 xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"
 xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
<w:body><w:sdt><w:sdtContent><w:tbl><w:sdt><w:sdtContent><w:tr>
<w:sdt><w:sdtContent><w:customXml><w:tc><w:p><w:r><w:t>CellLabel</w:t></w:r></w:p></w:tc></w:customXml></w:sdtContent></w:sdt>
</w:tr></w:sdtContent></w:sdt></w:tbl></w:sdtContent></w:sdt>
<w:p><w:r><w:br w:type="page"/><w:t>BeforeBox</w:t><mc:AlternateContent>
<mc:Choice Requires="a"><w:drawing><a:graphic>
<w:txbxContent><w:p><w:r><w:t>LeftBox</w:t></w:r></w:p></w:txbxContent>
<w:txbxContent><w:p><w:r><w:t>RightBox</w:t></w:r></w:p></w:txbxContent>
</a:graphic></w:drawing></mc:Choice>
<mc:Fallback><w:t>Repeated</w:t></mc:Fallback></mc:AlternateContent></w:r></w:p>
<w:p><w:r><w:instrText>PAGE</w:instrText><w:t>StoredResult</w:t>
<w:footnoteReference w:id="7"/><w:drawing><a:blip r:embed="img"/></w:drawing></w:r>
<w:hyperlink r:id="contact"><w:r><w:t>ContactLink</w:t></w:r></w:hyperlink>
<w:hyperlink r:id="call"><w:r><w:t>PhoneLink</w:t></w:r></w:hyperlink>
<w:hyperlink r:id="other"><w:r><w:t>PlainLabel</w:t></w:r></w:hyperlink></w:p></w:body>
<w:body><mc:AlternateContent><mc:Fallback><w:p><w:r><w:t>LastBody</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent></w:body></w:document>"#).as_bytes().to_vec()),
 ("word/_rels/document.xml.rels".into(),br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="img" Target="media/broken.png" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"/>
<Relationship Id="note" Target="footnotes.xml" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes"/>
<Relationship Id="contact" Target="mailto:contact@example.invalid" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" TargetMode="External"/>
<Relationship Id="call" Target="tel:1234" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" TargetMode="External"/>
<Relationship Id="other" Target="unknown:42" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" TargetMode="External"/>
</Relationships>"#.to_vec()),
 ("word/media/broken.png".into(),b"bad".to_vec()),
 ("word/vbaProject.bin".into(),b"opaque".to_vec())
 ]))?;
        for _ in 0..2 {
            let d = Document::from_docx(&data)?;
            let h = d.html()?;
            for label in [
                "CellLabel",
                "BeforeBox",
                "LeftBox",
                "RightBox",
                "StoredResult",
                "ContactLink",
                "PhoneLink",
                "PlainLabel",
                "LastBody",
                "mailto:",
                "tel:1234",
            ] {
                assert_eq!(h.matches(label).count(), 1, "{label} {h}");
            }
            assert!(!h.contains("Repeated") && !h.contains("unknown:"));
            data = d.docx()?;
            assert!(!data.windows(14).any(|s| s == b"vbaProject.bin"));
        }
    }
    Ok(())
}

// The Unicode Path fields exchange extra.xml and word/document.xml.
// The main part uses a Default content type, without an Override.
#[test]
fn unicode_part_name() -> std::io::Result<()> {
    let mut b = include_bytes!("../tests/data/unicode-name.docx").to_vec();
    for _ in 0..2 {
        let d = Document::from_docx(&b)?;
        let h = d.html()?;
        assert!(
            h.contains("<h2>")
                && h.contains("font-weight:bold")
                && !h.contains("underline")
                && h.contains("text-align:right"),
            "{h}"
        );
        b = d.docx()?;
    }
    Ok(())
}

#[test]
fn writer_odt() -> std::io::Result<()> {
    let d = Document::from_odt(include_bytes!("../tests/data/writer.odt"))?;
    assert!(d.html()?.contains("Writer sample paragraph"));
    Ok(())
}
