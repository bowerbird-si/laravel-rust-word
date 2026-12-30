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
use crate::{Format, PackageLimits, template::unpack};
#[test]
fn inline_items() -> std::io::Result<()> {
    let mut count = 0;
    for entry in std::fs::read_dir("tests/data/inline")? {
        count += 1;
        let file = entry?.path();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let fmt = match file.extension().unwrap_or_default().to_str() {
            Some("odt") => Format::ODText,
            Some("html") => Format::Html,
            Some("rtf") => Format::Rtf,
            _ => Format::Word2007,
        };
        let d = fmt.read(std::fs::File::open(&file)?)?;
        let doc = unpack(&d.docx()?, Default::default())?;
        let od = unpack(&d.odt()?, Default::default())?;
        let xml = String::from_utf8_lossy(&doc["word/document.xml"]);
        let content = String::from_utf8_lossy(&od["content.xml"]);
        for (writer, out) in [
            ("html", d.html()?),
            ("rtf", d.rtf()?),
            ("docx", xml.to_string()),
            ("odt", content.to_string()),
        ] {
            assert!(
                out.matches("BEFORE").count() == 1
                    && out.matches("AFTER").count() == 1
                    && out.find("BEFORE") < out.find("AFTER"),
                "{name} -> {writer}"
            );
            if name.starts_with("box.") {
                assert!(out.contains("BOXED"), "{name} -> {writer}");
            }
            if name == "picture.docx" {
                assert!(out.contains("MIDDLE"), "{writer}");
            }
            if name == "notes.docx" && writer != "docx" {
                assert_eq!(out.matches("NOTETEXT").count(), 2, "{writer}");
            }
        }
        if name == "notes.docx" {
            let rt = d.rtf()?;
            assert!(rt.contains(r"\listtable"));
            assert_eq!(rt.matches('{').count(), rt.matches('}').count());
            assert_eq!(
                String::from_utf8_lossy(&doc["word/footnotes.xml"])
                    .matches("NOTETEXT")
                    .count(),
                2
            );
        }
        if name == "field.docx" || name == "simple.docx" {
            assert!(xml.contains("instrText") && xml.matches("STORED").count() == 1);
        }
    }
    assert!(count >= 19);
    Ok(())
}
#[test]
fn import_text() -> std::io::Result<()> {
    let h = Document::from_odt(include_bytes!("../tests/data/wrappers.odt"))?.html()?;
    for s in ["HEADER", "GROUP", "ROWS", "NUMBERED", "CONTENTS"] {
        assert!(h.contains(s), "{s}");
    }
    let h = Document::from_html("<table><caption>TITLE</caption><tr><td>Cell</td></tr></table>")?.html()?;
    assert!(h.contains("TITLE"));
    let d = Document::from_rtf(br"{\rtf1\rquote\lquote\ldblquote\rdblquote\emdash\endash\bullet\_}")?;
    assert_eq!(d.sections[0].paragraphs[0].runs[0].text, "’‘“”—–•‑");
    Ok(())
}
#[test]
fn document_limits() -> std::io::Result<()> {
    for (file, fmt) in [
        ("../../conformance/cases/lines.doc", Format::MsDoc),
        ("tests/data/inline/field.docx", Format::Word2007),
        ("tests/data/writer.odt", Format::ODText),
        ("tests/data/inline/field.rtf", Format::Rtf),
        ("tests/data/inline/ruby.html", Format::Html),
    ] {
        let err = fmt
            .read_with_limits(
                std::fs::File::open(file)?,
                PackageLimits {
                    text_bytes: 2,
                    ..Default::default()
                },
            )
            .err();
        assert!(
            err.and_then(|e| e.into_inner())
                .is_some_and(|e| e.is::<crate::LimitError>()),
            "{file}"
        );
    }
    let b = include_bytes!("../tests/data/inline/picture.docx");
    assert!(
        Document::from_docx_with_limits(
            b,
            PackageLimits {
                pixels: 63,
                ..Default::default()
            }
        )
        .is_err()
    );
    Ok(())
}
#[test]
fn imported_fields() -> std::io::Result<()> {
    let mut parts = unpack(
        include_bytes!("../tests/data/inline/field.docx"),
        Default::default(),
    )?;
    let key = "word/document.xml";
    let orig = String::from_utf8_lossy(&parts[key]).into_owned();
    for code in [
        "PAGE",
        "NUMPAGES",
        "SECTIONPAGES",
        "DATE",
        "TIME",
        "REF x",
        "PAGEREF x",
        "SEQ n",
        "TOC",
        "STYLEREF x",
        "HYPERLINK https://example.org",
        "HYPERLINK file:example",
        "FILENAME",
        "CUSTOM",
        "DDE",
        "INCLUDETEXT",
        "INCLUDEPICTURE",
    ] {
        parts.insert(key.into(), orig.replacen("PAGE", code, 1).into_bytes());
        let data = pack(&parts)?;
        let d = Document::from_docx(&data)?;
        let written = unpack(&d.docx()?, Default::default())?;
        let out = String::from_utf8_lossy(&written[key]);
        let active = code == "DDE" || code.starts_with("INCLUDE");
        let keep = !active
            && !matches!(
                code,
                "REF x" | "PAGEREF x" | "CUSTOM" | "FILENAME" | "HYPERLINK file:example"
            );
        assert_eq!(out.contains("instrText"), keep, "{code}");
        assert_eq!(out.matches("STORED").count(), 1);
        assert_eq!(
            crate::Template::open(&data)?.reject_active_content().is_err(),
            active,
            "{code}"
        );
    }
    for part in [
        "<w:altChunk/>",
        "<w:instrText>IMPORT path</w:instrText>",
        "<w:instrText>DATABASE</w:instrText>",
        "<w:instrText>LINK</w:instrText>",
        "<w:instrText>\"DDEAUTO\"</w:instrText>",
        "<w:instrText>DDEAUTO\\* MERGEFORMAT</w:instrText>",
        "<s:fldSimple xmlns:s=\"http://purl.oclc.org/ooxml/wordprocessingml/main\" s:instr=\"LINK\"/>",
        r#"<w:fldSimple w:instr="DDEAUTO"/>"#,
        "<w:instrText>INCLUDE</w:instrText><w:instrText>TEXT</w:instrText>",
    ] {
        parts.insert(
            key.into(),
            orig.replacen("<w:p>", &format!("<w:p>{part}"), 1).into_bytes(),
        );
        assert!(
            crate::Template::open(&pack(&parts)?)?
                .reject_active_content()
                .is_err(),
            "{part}"
        );
    }
    Ok(())
}
#[test]
fn opaque_parts() -> std::io::Result<()> {
    let mut parts = unpack(
        include_bytes!("../tests/data/inline/field.docx"),
        Default::default(),
    )?;
    let key = "customXml/item1.xml";
    for raw in [
        b"<?item value?><root/>".as_slice(),
        &[255, 254, 60, 0, 97, 0, 47, 0, 62, 0],
    ] {
        parts.insert(key.into(), raw.to_vec());
        let data = pack(&parts)?;
        Document::from_docx(&data)?;
        let saved = crate::Template::open(&data)?.save()?;
        assert_eq!(unpack(&saved, Default::default())?[key], raw);
    }
    parts.insert("customXml/item2.xml".into(), vec![]);
    let mut dup = pack(&parts)?;
    while let Some(i) = dup.windows(9).position(|w| w == b"item2.xml") {
        dup[i + 4] = b'1';
    }
    assert!(unpack(&dup, Default::default()).is_err());
    Ok(())
}
#[test]
fn opening_tags() -> std::io::Result<()> {
    let limits = PackageLimits {
        attributes: 2,
        depth: 2,
        ..Default::default()
    }
    .effective();
    crate::limits::preflight(
        r#"<a xmlns:x="urn:a" b='>'><!-- <c> --><![CDATA[<e>]]><x:f /></a>"#,
        limits,
        false,
    )?;
    assert!(
        crate::limits::preflight(r#"<a xmlns:x="urn:a" xmlns:y="urn:b" b="x"/>"#, limits, false).is_err()
    );
    assert!(crate::limits::preflight("<div><div><div>", limits, true).is_err());
    Ok(())
}

#[test]
fn repeated_parts() -> std::io::Result<()> {
    let d = Document::from_html(&"<ol><li>ink</li></ol>".repeat(100))?;
    assert_eq!(d.numbering.len(), 1);
    let rtf = d.rtf()?;
    assert!(rtf.len() < 40_000);
    assert_eq!(rtf.matches(r"\listoverridecount1").count(), 100);
    let b = include_bytes!("../tests/data/inline/field.docx");
    let mut parts = unpack(b, Default::default())?;
    let key = "word/document.xml";
    let xml = String::from_utf8_lossy(&parts[key]).into_owned();
    for len in [255, 256] {
        let run = format!(r#"<w:r><w:rPr><w:rStyle w:val="{}"/></w:rPr>"#, "文".repeat(len));
        parts.insert(key.into(), xml.replacen("<w:r>", &run, 1).into_bytes());
        assert_eq!(Document::from_docx(&pack(&parts)?).is_ok(), len == 255);
    }
    let doc = include_bytes!("../../../conformance/cases/lines.doc");
    assert!(
        Document::from_doc_with_limits(
            doc,
            PackageLimits {
                nodes: 2,
                ..Default::default()
            }
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn field_after_break() -> std::io::Result<()> {
    let mut parts = unpack(
        include_bytes!("../tests/data/inline/field.docx"),
        Default::default(),
    )?;
    let key = "word/document.xml";
    let xml = String::from_utf8_lossy(&parts[key]).replacen(
        "<w:fldChar ",
        r#"<w:br w:type="page"/><w:fldChar "#,
        1,
    );
    parts.insert(key.into(), xml.into_bytes());
    let d = Document::from_docx(&pack(&parts)?)?;
    let written = unpack(&d.docx()?, Default::default())?;
    let out = String::from_utf8_lossy(&written[key]);
    assert!(out.find("instrText") > out.find("<w:br"));
    assert_eq!(out.matches("STORED").count(), 1);
    Ok(())
}
