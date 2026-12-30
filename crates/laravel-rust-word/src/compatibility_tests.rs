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

#[test]
fn parsed_html_limits() -> std::io::Result<()> {
    for (wrap, item) in [
        ("ol", "<li>a"),
        ("div", "<p>b"),
        ("table", "<tr><td>a<td>b"),
        ("select", "<option>a"),
        ("dl", "<dt>a<dd>b"),
        ("textarea", "<div>"),
        ("script", "<div>"),
    ] {
        Document::from_html(&format!("<{wrap}>{}</{wrap}>", item.repeat(200)))?.docx()?;
    }
    let long = "a / ".repeat(6000);
    Document::from_html(&format!("<p title='{long}'>text<!--{long}-->"))?;
    let limits = PackageLimits::default().effective();
    let mut seed = 17u32;
    let pieces = [
        "<div/>",
        "</x>",
        "<p q=v' a=b>",
        "<li x='1'y='2'>",
        "<!--a--!>",
        "<table>",
        "<tr><td>",
        "<script><div></script>",
        "<textarea><b></textarea>",
        "<![CDATA[>",
        "<b>",
        "</b>",
        "<br>",
        "<i/a/b/c/d>",
        "</p>",
        "<div x\" a b>",
        "é",
    ];
    for _ in 0..1000 {
        let mut html = String::new();
        for _ in 0..24 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            html.push_str(pieces[seed as usize % pieces.len()]);
        }
        let reference = scraper::Html::parse_document(&html);
        let actual = crate::html::bounded(&html, limits)?;
        assert_eq!(actual.html(), reference.html());
        let elements = reference.tree.nodes().filter_map(scraper::ElementRef::wrap);
        let depth = elements.clone().map(|n| n.ancestors().count()).max().unwrap();
        let attrs = elements.map(|n| n.value().attrs().count()).max().unwrap();
        if attrs > 1 {
            assert!(
                crate::html::bounded(
                    &html,
                    PackageLimits {
                        attributes: attrs - 1,
                        ..limits
                    }
                )
                .is_err()
            );
        }
        assert!(
            crate::html::bounded(
                &html,
                PackageLimits {
                    depth: depth - 1,
                    ..limits
                }
            )
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn fragmented_ranges() -> std::io::Result<()> {
    for name in ["sp_comment", "sp_nested", "sp_toc", "sp_fmt"] {
        let d = Document::from_docx(&std::fs::read(format!("tests/data/{name}.docx"))?)?;
        let parts = unpack(&d.docx()?, Default::default())?;
        let xml = String::from_utf8_lossy(&parts["word/document.xml"]);
        assert!(!xml.contains("instrText"));
        match name {
            "sp_comment" => {
                let (_, tail) = xml.split_once("<w:commentRangeStart").unwrap();
                let (range, _) = tail.split_once("<w:commentRangeEnd").unwrap();
                assert!(range.contains("AAA") && range.contains("<w:pict") && range.contains("BBB"));
            }
            "sp_nested" => assert!(xml.contains("YRES") && !xml.contains(">3<")),
            "sp_toc" => assert!(["ENTRYA", "ENTRYB", ">4<", ">5<"].iter().all(|v| xml.contains(v))),
            _ => {
                assert_eq!(xml.matches("Quote").count(), 3);
                assert_eq!(xml.matches("center").count(), 3);
            }
        }
    }
    Ok(())
}
#[test]
fn list_instances() -> std::io::Result<()> {
    let d =
        Document::from_html("<ol><li>a<li>b</ol><ol><li>c</ol><ol start=5><li>d</ol><ol start=5><li>e</ol>")?;
    assert_eq!(d.numbering.len(), 2);
    let parts = unpack(&d.docx()?, Default::default())?;
    let numbering = String::from_utf8_lossy(&parts["word/numbering.xml"]);
    assert_eq!(numbering.matches("<w:startOverride").count(), 4);
    let parts = unpack(&d.odt()?, Default::default())?;
    let od = String::from_utf8_lossy(&parts["content.xml"]);
    assert_eq!(od.matches("<text:list ").count(), 4);
    assert_eq!(d.html()?.matches("<ol").count(), 4);
    Ok(())
}

#[test]
fn parsed_xml_limits() -> std::io::Result<()> {
    let mut seed = 987u32;
    for _ in 0..1000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let width = (seed % 15 + 2) as usize;
        let depth = ((seed >> 8) % 10 + 2) as usize;
        let mut xml = String::from("<?xml version='1.0'?><!--<ignored/>-->");
        for level in 0..depth {
            xml.push_str("<node");
            for i in 0..width {
                let q = if (level + i) % 2 == 0 { '\'' } else { '"' };
                xml.push_str(&format!("\na{i} = {q}x &amp; >{q}"));
            }
            xml.push('>');
        }
        xml.push_str("<![CDATA[<a b='c'/>]]>");
        xml.push_str(&"</node>".repeat(depth));
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let els = doc.descendants().filter(|n| n.is_element());
        let attrs = els.clone().map(|n| n.attributes().len()).max().unwrap();
        let height = els.map(|n| n.ancestors().count() - 1).max().unwrap();
        let limits = PackageLimits {
            attributes: attrs,
            depth: height,
            ..Default::default()
        }
        .effective();
        crate::limits::preflight(&xml, limits, false)?;
        assert!(
            crate::limits::preflight(
                &xml,
                PackageLimits {
                    attributes: attrs - 1,
                    ..limits
                },
                false
            )
            .is_err()
        );
        assert!(
            crate::limits::preflight(
                &xml,
                PackageLimits {
                    depth: height - 1,
                    ..limits
                },
                false
            )
            .is_err()
        );
    }
    Ok(())
}
#[test]
fn appended_lists() -> std::io::Result<()> {
    let mut d = Document::from_html("<ol><li>A</ol>")?;
    crate::HtmlImport::default().append(&mut d, 0, "<ol><li>B</ol><ol start=5><li>C</ol>")?;
    assert_eq!(d.numbering.len(), 2);
    let parts = unpack(&d.docx()?, Default::default())?;
    let numbering = String::from_utf8_lossy(&parts["word/numbering.xml"]);
    assert_eq!(numbering.matches("<w:num ").count(), 3);
    assert_eq!(numbering.matches("<w:startOverride").count(), 3);
    Ok(())
}
#[test]
fn picture_budgets() -> std::io::Result<()> {
    let b = include_bytes!("../tests/data/inline/picture.docx");
    let limits = PackageLimits {
        document_pixels: 64,
        ..Default::default()
    };
    Document::from_docx_with_limits(b, limits)?;
    let mut parts = unpack(b, Default::default())?;
    let pic = parts
        .iter()
        .find(|(k, _)| k.starts_with("word/media/"))
        .unwrap()
        .1
        .clone();
    parts.insert("word/media/copy.png".into(), pic);
    crate::Template::open_with_limits(&pack(&parts)?, limits)?;
    parts.insert(
        "word/media/tile.png".into(),
        include_bytes!("../../../conformance/assets/tile.png").to_vec(),
    );
    let failure = crate::Template::open_with_limits(&pack(&parts)?, limits)
        .err()
        .unwrap();
    let limit = failure
        .get_ref()
        .unwrap()
        .downcast_ref::<crate::LimitError>()
        .unwrap();
    assert_eq!((limit.resource, limit.threshold), ("document pixels", 64));
    let max = PackageLimits {
        nodes: usize::MAX,
        model_nodes: usize::MAX,
        ..Default::default()
    }
    .effective();
    assert_eq!((max.nodes, max.model_nodes), (4_000_000, 1_000_000));
    Ok(())
}

#[test]
fn table_cell_paragraphs_and_model_limit() -> std::io::Result<()> {
    let mut parts = unpack(
        include_bytes!("../tests/data/inline/field.docx"),
        Default::default(),
    )?;
    let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
        <w:body><w:tbl>
            <w:tr><w:tc/><w:tc><w:p/></w:tc><w:tc><w:p/><w:p/></w:tc></w:tr>
            <w:tr><w:tc><w:p/></w:tc><w:tc><w:p><w:r><w:t>Last</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl></w:body></w:document>"#;
    parts.insert("word/document.xml".into(), xml.as_bytes().to_vec());
    let bytes = pack(&parts)?;
    // One story, one table, five paragraphs and one text node.
    let read = |model_nodes| {
        Document::from_docx_with_limits(
            &bytes,
            PackageLimits {
                model_nodes,
                ..Default::default()
            },
        )
    };
    assert_eq!(read(7).unwrap_err().to_string(), "model nodes limit (7)");
    let doc = read(8)?;
    let rows = &doc.sections[0].paragraphs[0].table.as_ref().unwrap().rows;
    assert!(rows[0][0].content.is_empty());
    assert_eq!(rows[0][1].content.len(), 1);
    assert_eq!(rows[0][2].content.len(), 2);
    assert_eq!(rows[1][0].content.len(), 1);
    assert_eq!(rows[1][1].content[0].runs[0].text, "Last");
    for row in rows {
        assert_eq!(row.capacity(), row.len());
        for cell in row {
            if cell.content.len() == 1 {
                assert_eq!(cell.content.capacity(), 1);
            }
        }
    }
    Ok(())
}
