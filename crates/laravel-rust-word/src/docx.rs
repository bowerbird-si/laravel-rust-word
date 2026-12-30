use crate::{Document, Font, Paragraph, parts::*};
use std::{
    collections::BTreeMap,
    io::{self, Cursor, Write},
};
pub(crate) const MAX: usize = 128 << 20;
pub(crate) fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
pub(crate) fn literal(x: &mut String, s: &str) -> io::Result<()> {
    for c in s.chars() {
        if x.len() > MAX - 6 {
            return Err(invalid("output exceeds 128 MiB"));
        }
        match c {
            '&' => x.push_str("&amp;"),
            '<' => x.push_str("&lt;"),
            '>' => x.push_str("&gt;"),
            '"' => x.push_str("&quot;"),
            '\r' => x.push_str("&#13;"),
            '\n' | '\t' => x.push(c),
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => return Err(invalid("invalid XML character")),
            _ => x.push(c),
        }
    }
    Ok(())
}
pub(crate) fn prop(x: &mut String, tag: &str, value: Option<&str>) -> io::Result<()> {
    if let Some(v) = value {
        x.push_str(&format!("<w:{tag} w:val=\""));
        literal(x, v)?;
        x.push_str("\"/>")
    }
    Ok(())
}
pub(crate) fn font(x: &mut String, f: &Font) -> io::Result<()> {
    x.push_str("<w:rPr>");
    prop(x, "rStyle", f.style.as_deref())?;
    if let Some(name) = &f.name {
        x.push_str("<w:rFonts");
        for attr in ["ascii", "hAnsi", "eastAsia", "cs"] {
            x.push_str(&format!(" w:{attr}=\""));
            literal(x, name)?;
            x.push('"')
        }
        x.push_str("/>")
    }
    prop(x, "color", f.colour.as_deref())?;
    if let Some(size) = f.size {
        if !(0.5..=819.).contains(&size) {
            return Err(invalid("invalid font size"));
        }
        let n = (size * 2.).round().to_string();
        prop(x, "sz", Some(&n))?;
        prop(x, "szCs", Some(&n))?
    }
    for (k, v) in [
        ("b", f.bold),
        ("bCs", f.bold),
        ("i", f.italic),
        ("iCs", f.italic),
        ("strike", f.strike),
        ("smallCaps", f.small_caps),
        ("caps", f.all_caps),
    ] {
        prop(x, k, v.map(|b| if b { "1" } else { "0" }))?
    }
    prop(
        x,
        "u",
        f.underline.as_deref().filter(|v| !v.is_empty() && *v != "none"),
    )?;
    if f.hidden {
        prop(x, "vanish", Some("1"))?;
    }
    if f.no_proof {
        prop(x, "noProof", Some("1"))?;
    }
    f.language(x)?;
    if f.rtl {
        x.push_str("<w:rtl/>");
    }
    if f.double_strike {
        prop(x, "dstrike", Some("1"))?;
    }
    prop(x, "vertAlign", f.vertical.as_deref())?;
    prop(x, "highlight", f.highlight.as_deref())?;
    for (tag, n) in [
        ("w", i32::from(f.scale)),
        ("spacing", i32::from(f.spacing)),
        ("kern", i32::from(f.kerning) * 2),
        ("position", i32::from(f.position)),
    ] {
        if n != 0 {
            prop(x, tag, Some(&n.to_string()))?;
        }
    }
    x.push_str("</w:rPr>");
    Ok(())
}
pub(crate) fn paragraphs(
    x: &mut String,
    ps: &[Paragraph],
    mut id: usize,
    depth: usize,
    story: &mut crate::link::Story,
) -> io::Result<()> {
    for p in ps {
        if x.len() > MAX {
            return Err(invalid("document limit"));
        }
        if let Some(r) = &p.ruby {
            r.write(x)?;
            continue;
        }
        if let Some(t) = &p.toc {
            t.write(x, &story.headings)?;
            continue;
        }
        if let Some(s) = &p.shape {
            s.write(x)?;
            continue;
        }
        if p.block(x, &mut story.bookmark, &mut story.title_index, &story.titles)? {
            continue;
        }
        if let Some(table) = &p.table {
            table.write(x, depth, story)?;
            if p.runs.is_empty() && p.formula.is_empty() && p.chart.is_none() {
                continue;
            }
        }
        if x.len() > MAX {
            return Err(invalid("output exceeds 128 MiB"));
        }
        if (p.chart.is_some() || !p.preserve.is_empty())
            && p.style.is_none()
            && *p.format == crate::ParagraphFormat::default()
            || p.picture.as_ref().is_some_and(|p| p.watermark)
            || p.runs.len() == 1
                && p.runs[0].link.is_some()
                && !p.runs[0].html_link
                && p.style.is_none()
                && p.list.is_none()
                && *p.format == crate::ParagraphFormat::default()
        {
            x.push_str("<w:p>");
        } else if !p.formula.is_empty() && p.style.is_none() {
            x.push_str("<w:p><w:r><w:rPr/></w:r>");
        } else {
            x.push_str("<w:p><w:pPr>");
            prop(x, "pStyle", p.style.as_deref())?;
            let list = p
                .list
                .as_ref()
                .map(|l| story.lists.resolve(l).map(|id| (id, l.level)))
                .transpose()?;
            if story.rtl {
                let mut format = p.format.clone();
                format.bidi = true;
                format.write(x, list)?;
            } else {
                p.format.write(x, list)?;
            }
            x.push_str("</w:pPr>");
        }
        if !p.preserve.is_empty() && p.runs.is_empty() && p.imported_fields.is_empty() {
            crate::preserve::preserve(x, &p.preserve)?;
        }
        if let Some(o) = &p.object {
            story.object(x, o)?;
        }
        if let Some(picture) = &p.picture {
            story.picture(x, picture)?;
        }
        if let Some(b) = &p.text_box {
            b.write(x, depth, story)?;
        }
        if let Some(f) = &p.form {
            f.write(x)?;
        }
        if let Some(c) = &p.control {
            c.write(x, &mut story.mark_id)?;
        }
        crate::math::write(x, &p.formula)?;
        if let Some(chart) = &p.chart {
            id += 1;
            chart.inline(x, id);
        }
        let mut pos = 0;
        for (start, end, code) in &p.imported_fields {
            if *start < pos || *end < *start || *end > p.runs.len() {
                continue;
            }
            story.runs(x, &p.runs[pos..*start])?;
            x.push_str(
                r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">"#,
            );
            literal(x, code)?;
            x.push_str(r#"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#);
            story.runs(x, &p.runs[*start..*end])?;
            x.push_str(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#);
            pos = *end;
        }
        story.runs(x, &p.runs[pos..])?;
        x.push_str("</w:p>")
    }
    Ok(())
}
fn relation(id: &str, role: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{RELNS}/{role}" Target="{target}"/>"#)
}
pub(crate) type Parts = BTreeMap<String, Vec<u8>>;
pub(crate) fn pack(parts: &Parts) -> io::Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut left = MAX;
    for (name, data) in parts {
        left = left
            .checked_sub(data.len())
            .ok_or_else(|| invalid("output exceeds 128 MiB"))?;
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(data)?;
    }
    let out = zip.finish()?.into_inner();
    if out.len() > MAX {
        return Err(invalid("output exceeds 128 MiB"));
    }
    Ok(out)
}
impl Document {
    /// Save a Word2007 package in memory, e.g. `let bytes = doc.docx()?;`.
    pub fn docx(&self) -> io::Result<Vec<u8>> {
        self.check_numbering()?;
        let mut parts = Parts::new();
        parts.insert(
            "_rels/.rels".into(),
            format!(
                "{RELSSTART}{}</Relationships>",
                relation("doc", "officeDocument", "word/document.xml")
            )
            .into_bytes(),
        );
        let mut types = TYPESSTART.to_owned();
        self.properties.write(&mut parts, &mut types)?;
        let mut rels = RELSSTART.to_owned() + &relation("styles", "styles", "styles.xml");
        rels.push_str(&relation("settings", "settings", "settings.xml"));
        types.push_str(&format!(
            r#"<Override PartName="/word/settings.xml" ContentType="{CONTENTTYPE}settings+xml"/>"#
        ));
        parts.insert(
            "word/settings.xml".into(),
            self.settings.xml(self.editing.as_deref())?,
        );
        let mut styles = self.write_styles()?;
        for (name, f) in &self.fonts {
            styles.push_str(r#"<w:style w:type="character" w:styleId=""#);
            literal(&mut styles, name)?;
            styles.push_str("\">");
            prop(&mut styles, "name", Some(name))?;
            font(&mut styles, f)?;
            styles.push_str("</w:style>");
            if styles.len() > MAX {
                return Err(invalid("styles too large"));
            }
        }
        styles.push_str("</w:styles>");
        let mut total = styles.len();
        parts.insert("word/styles.xml".into(), styles.into_bytes());
        let mut body = DOCSTART.to_owned();
        let mut charts = 0;
        let mut story_counts = [0usize; 2];
        let mut story = crate::link::Story::new(self.defaults.rtl == Some(true));
        story.titles = self
            .styles
            .iter()
            .filter_map(|s| s.heading.map(|h| (h, s.name.clone())))
            .collect();
        story.annotations = Some(Box::default());
        story.headings = self
            .sections
            .iter()
            .flat_map(|s| &s.paragraphs)
            .filter_map(|p| {
                p.heading.map(|depth| crate::toc::Heading {
                    depth,
                    text: p.runs.iter().map(|r| r.text.as_str()).collect(),
                    page: p.known_page,
                })
            })
            .collect();
        story.lists.defs.clone_from(&self.numbering);
        for (i, s) in self.sections.iter().enumerate() {
            paragraphs(&mut body, &s.paragraphs, charts, 0, &mut story)?;
            for chart in s.paragraphs.iter().filter_map(|p| p.chart.as_ref()) {
                charts += 1;
                if parts.len() >= 4093 {
                    return Err(invalid("too many charts"));
                }
                let b = chart.xml()?;
                total += b.len();
                if total > MAX {
                    return Err(invalid("chart output limit"));
                }
                let name = format!("charts/chart{charts}.xml");
                parts.insert(format!("word/{name}"), b);
                rels.push_str(&relation(&format!("chart{charts}"), "chart", &name));
                types.push_str(&format!(r#"<Override PartName="/word/{name}" ContentType="application/vnd.openxmlformats-officedocument.drawingml.chart+xml"/>"#));
            }
            let last = i + 1 == self.sections.len();
            if !last {
                body.push_str("<w:p><w:pPr>")
            }
            body.push_str("<w:sectPr>");
            for (kind, root, variant, ps) in [
                ("header", "hdr", "first", &s.first_header),
                ("header", "hdr", "even", &s.even_header),
                ("header", "hdr", "default", &s.header),
                ("footer", "ftr", "first", &s.first_footer),
                ("footer", "ftr", "even", &s.even_footer),
                ("footer", "ftr", "default", &s.footer),
            ] {
                if ps.is_empty() {
                    continue;
                }
                if parts.len() >= 4093 {
                    return Err(invalid("too many stories"));
                }
                let count = &mut story_counts[usize::from(kind == "footer")];
                *count += 1;
                let id = format!("{kind}{count}");
                let name = format!("{id}.xml");
                let mut x = format!(r#"<w:{root} xmlns:w="{WORDNS}">"#);
                if ps.iter().any(|p| p.chart.is_some()) {
                    return Err(invalid("chart in running story"));
                }
                let mut running = crate::link::Story::new(story.rtl);
                running.titles.clone_from(&story.titles);
                running.lists = std::mem::take(&mut story.lists);
                running.media = std::mem::take(&mut story.media);
                paragraphs(&mut x, ps, 0, 0, &mut running)?;
                story.media = running.media;
                story.lists = running.lists;
                if !running.rels.is_empty() {
                    total += running.rels.len();
                    parts.insert(
                        format!("word/_rels/{name}.rels"),
                        format!("{RELSSTART}{}</Relationships>", running.rels).into_bytes(),
                    );
                }
                x.push_str(&format!("</w:{root}>"));
                total += x.len();
                if total > MAX {
                    return Err(invalid("stories too large"));
                }
                parts.insert(format!("word/{name}"), x.into_bytes());
                rels.push_str(&relation(&id, kind, &name));
                types.push_str(&format!(
                    r#"<Override PartName="/word/{name}" ContentType="{CONTENTTYPE}{kind}+xml"/>"#
                ));
                body.push_str(&format!(r#"<w:{kind}Reference w:type="{variant}" r:id="{id}"/>"#));
            }
            if let Some(n) = &s.note_numbering {
                n.write(&mut body)?;
            }
            let p = &s.page;
            if p.width == 0 || p.height == 0 || p.columns == 0 {
                return Err(invalid("invalid page layout"));
            }
            let orientation = if p.width > p.height {
                "landscape"
            } else {
                "portrait"
            };
            let [t, r, b, l] = p.margins;
            if matches!(
                p.break_type.as_str(),
                "nextPage" | "continuous" | "nextColumn" | "evenPage" | "oddPage"
            ) {
                prop(&mut body, "type", Some(&p.break_type))?;
            }
            body.push_str(&format!(r#"<w:pgSz w:w="{}" w:h="{}" w:orient="{orientation}"/><w:pgMar w:top="{t}" w:right="{r}" w:bottom="{b}" w:left="{l}" w:header="{}" w:footer="{}" w:gutter="{}"/>"#,p.width,p.height,p.header_height,p.footer_height,p.gutter));
            p.details(&mut body)?;
            if let Some(start) = p.number_start {
                body.push_str(&format!(r#"<w:pgNumType w:start="{start}"/>"#));
            }
            body.push_str(&format!(r#"<w:cols w:num="{}" w:space="{}"/>"#, p.columns, p.gap));
            if matches!(p.vertical.as_str(), "top" | "center" | "both" | "bottom") {
                prop(&mut body, "vAlign", Some(&p.vertical))?;
            }
            if !s.first_header.is_empty() || !s.first_footer.is_empty() {
                body.push_str("<w:titlePg/>");
            }
            body.push_str("</w:sectPr>");
            if !last {
                body.push_str("</w:pPr></w:p>")
            }
            if body.len() > MAX {
                return Err(invalid("document too large"));
            }
        }
        parts.insert(
            "word/document.xml".into(),
            (body + "</w:body></w:document>").into_bytes(),
        );
        if !story.lists.defs.is_empty() {
            parts.insert("word/numbering.xml".into(), story.lists.xml()?);
            rels.push_str(&relation("numbering", "numbering", "numbering.xml"));
            types.push_str(&format!(
                r#"<Override PartName="/word/numbering.xml" ContentType="{CONTENTTYPE}numbering+xml"/>"#
            ));
        }
        if !story.comment_ends.is_empty() {
            return Err(invalid("invalid comment range"));
        }
        if let Some(a) = story.annotations {
            a.write(&mut parts, &mut rels, &mut types);
        }
        story.media.finish(&mut parts, &mut types, total)?;
        parts.insert("[Content_Types].xml".into(), (types + "</Types>").into_bytes());
        parts.insert(
            "word/_rels/document.xml.rels".into(),
            (rels + &story.rels + "</Relationships>").into_bytes(),
        );
        pack(&parts)
    }
}

pub(crate) fn run(x: &mut String, r: &crate::Run, story: &mut crate::link::Story) -> io::Result<()> {
    if r.line_break {
        x.push_str("<w:r><w:br/></w:r>");
        return Ok(());
    }
    if x.len() > MAX {
        return Err(invalid("output exceeds 128 MiB"));
    }
    let rev = r
        .revision
        .as_ref()
        .map(|edit| edit.begin(x, &mut story.mark_id))
        .transpose()?;
    if let Some(link) = &r.link {
        story.hyperlink(x, link)?;
    }
    x.push_str("<w:r>");
    if r.link.is_none() || r.html_link || *r.font != Font::default() {
        if story.rtl {
            let mut f = r.font.clone();
            f.rtl = true;
            font(x, &f)?;
        } else {
            font(x, &r.font)?;
        }
    }
    let tag = if rev == Some("del") { "delText" } else { "t" };
    x.push_str(&format!(r#"<w:{tag} xml:space="preserve">"#));
    literal(x, &r.text)?;
    x.push_str(&format!("</w:{tag}></w:r>"));
    if r.link.is_some() {
        x.push_str("</w:hyperlink>");
    }
    if let Some(tag) = rev {
        x.push_str(&format!("</w:{tag}>"));
    }
    Ok(())
}
