use crate::{
    Font, Table, Template,
    docx::{MAX, font, invalid, literal},
    parts::WORDNS,
    template::parse,
};
use std::io;
use std::ops::Range;
fn run(x: &mut String, text: &str, props: &str) -> io::Result<()> {
    x.push_str("<w:r>");
    x.push_str(props);
    x.push_str(r#"<w:t xml:space="preserve">"#);
    literal(x, text)?;
    x.push_str("</w:t></w:r>");
    Ok(())
}
impl Template {
    pub(crate) fn patch_main(&mut self, range: Range<usize>, fragment: &str) -> io::Result<()> {
        let key = &self.stories[0];
        let src = &self.parts[key];
        if src.len() - range.len() + fragment.len() > self.limits.entry_bytes
            || self.parts.values().map(Vec::len).sum::<usize>() - range.len() + fragment.len() > MAX
        {
            return Err(invalid("replacement limit"));
        }
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&src[..range.start]);
        bytes.extend_from_slice(fragment.as_bytes());
        bytes.extend_from_slice(&src[range.end..]);
        parse(&bytes)?;
        self.parts.insert(key.clone(), bytes);
        Ok(())
    }
    /// Replace a single-run macro with formatted text, e.g. `t.set_rich("x","Rich",font)?`.
    pub fn set_rich(&mut self, name: &str, text: &str, style: Font) -> io::Result<()> {
        let xml = parse(&self.parts[&self.stories[0]])?;
        let marker = format!("{}{name}{}", self.left, self.right);
        for n in xml.descendants().filter(|n| n.has_tag_name((WORDNS, "t"))) {
            let Some((before, after)) = n.text().unwrap_or_default().split_once(&marker) else {
                continue;
            };
            let parent = n
                .parent()
                .filter(|p| p.has_tag_name((WORDNS, "r")))
                .ok_or_else(|| invalid("missing run"))?;
            if parent
                .children()
                .filter(|c| c.is_element() && !c.has_tag_name((WORDNS, "rPr")))
                .count()
                != 1
            {
                return Err(invalid("use a separate run for rich values"));
            }
            let original = parent
                .children()
                .find(|c| c.has_tag_name((WORDNS, "rPr")))
                .map(|p| &xml.input_text()[p.range()])
                .unwrap_or_default();
            let mut x = String::new();
            if !before.is_empty() {
                run(&mut x, before, original)?
            }
            let mut props = String::new();
            font(&mut props, &style)?;
            run(&mut x, text, &props)?;
            if !after.is_empty() {
                run(
                    &mut x,
                    after,
                    if matches!(original, "<w:rPr></w:rPr>" | "<w:rPr/>") {
                        ""
                    } else {
                        original
                    },
                )?
            }
            let range = parent.range();
            return self.patch_main(range, &x);
        }
        Ok(())
    }
    /// Replace a macro paragraph with a table, e.g. `t.set_table("lines",&table)?`.
    pub fn set_table(&mut self, name: &str, table: &Table) -> io::Result<()> {
        let xml = parse(&self.parts[&self.stories[0]])?;
        let marker = format!("{}{name}{}", self.left, self.right);
        let range = xml
            .descendants()
            .find(|n| n.has_tag_name((WORDNS, "t")) && n.text().is_some_and(|s| s.contains(&marker)))
            .and_then(|n| n.ancestors().find(|p| p.has_tag_name((WORDNS, "p"))))
            .map(|p| p.range());
        if let Some(range) = range {
            let mut x = String::new();
            let mut story = crate::link::Story::default();
            table.write(&mut x, 0, &mut story)?;
            if !story.rels.is_empty() {
                return Err(invalid("external links need a story relationship part"));
            }
            self.patch_main(range, &x)?
        }
        Ok(())
    }
}
const CHECK: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
pub(crate) fn insert_xml(bytes: &[u8], fragment: &str) -> io::Result<Vec<u8>> {
    let doc = parse(bytes)?;
    let root = doc.root_element();
    let s = doc.input_text();
    let end = root.range().end;
    let value = if s[..end].ends_with("/>") {
        let tag = s[root.range().start + 1..end - 2]
            .split_whitespace()
            .next()
            .ok_or_else(|| invalid("missing element"))?;
        format!("{}>{fragment}</{tag}>{}", &s[..end - 2], &s[end..])
    } else {
        let pos = s[..end]
            .rfind("</")
            .ok_or_else(|| invalid("missing closing element"))?;
        format!("{}{fragment}{}", &s[..pos], &s[pos..])
    };
    if value.len() > 32 << 20 {
        return Err(invalid("part limit"));
    }
    parse(value.as_bytes())?;
    Ok(value.into_bytes())
}
impl Template {
    /// Toggle an existing Word 2010 checkbox, e.g. `t.set_checkbox("flag",true)?`.
    pub fn set_checkbox(&mut self, name: &str, checked: bool) -> io::Result<()> {
        let xml = parse(&self.parts[&self.stories[0]])?;
        let marker = format!("{}{name}{}", self.left, self.right);
        for n in xml
            .descendants()
            .filter(|n| n.has_tag_name((WORDNS, "t")) && n.text() == Some(marker.as_str()))
        {
            let Some(sdt) = n.ancestors().find(|a| a.has_tag_name((WORDNS, "sdt"))) else {
                continue;
            };
            let Some(flag) = sdt.descendants().find(|c| c.has_tag_name((CHECK, "checked"))) else {
                continue;
            };
            if flag.range().end > n.range().start {
                return Err(invalid("checkbox order"));
            }
            let (v, glyph) = if checked { ("1", "☒") } else { ("0", "☐") };
            let replacement = format!(
                r#"<w14:checked xmlns:w14="{CHECK}" w14:val="{v}"/>{}<w:t xmlns:w="{WORDNS}">{glyph}</w:t>"#,
                &xml.input_text()[flag.range().end..n.range().start]
            );
            let range = flag.range().start..n.range().end;
            return self.patch_main(range, &replacement);
        }
        Ok(())
    }
    /// Request field refresh on open, e.g. `t.set_update_fields(true)?`.
    pub fn set_update_fields(&mut self, enabled: bool) -> io::Result<()> {
        use crate::parts::{CONTENTTYPE, RELNS, RELSSTART};
        let main = &self.stories[0];
        let (dir, leaf) = main
            .rsplit_once('/')
            .map_or((String::new(), main.as_str()), |(d, n)| (format!("{d}/"), n));
        let path = format!("{dir}settings.xml");
        let rel_path = format!("{dir}_rels/{leaf}.rels");
        let field = format!(r#"<w:updateFields xmlns:w="{WORDNS}" w:val="{enabled}"/>"#);
        if let Some(b) = self.parts.get(&path) {
            let xml = parse(b)?;
            let changed = if let Some(n) = xml
                .root_element()
                .children()
                .find(|n| n.has_tag_name((WORDNS, "updateFields")))
            {
                let r = n.range();
                let mut x = b.clone();
                x.splice(r, field.bytes());
                parse(&x)?;
                x
            } else if let Some(n) = xml.root_element().children().find(|n| {
                n.is_element()
                    && matches!(
                        n.tag_name().name(),
                        "hdrShapeDefaults"
                            | "footnotePr"
                            | "endnotePr"
                            | "compat"
                            | "docVars"
                            | "rsids"
                            | "mathPr"
                            | "attachedSchema"
                            | "themeFontLang"
                            | "clrSchemeMapping"
                            | "doNotIncludeSubdocsInStats"
                            | "doNotAutoCompressPictures"
                            | "forceUpgrade"
                            | "captions"
                            | "readModeInkLockDown"
                            | "smartTagType"
                            | "schemaLibrary"
                            | "shapeDefaults"
                            | "doNotEmbedSmartTags"
                            | "decimalSymbol"
                            | "listSeparator"
                    )
            }) {
                let mut x = b.clone();
                let at = n.range().start;
                x.splice(at..at, field.bytes());
                parse(&x)?;
                x
            } else {
                insert_xml(b, &field)?
            };
            self.parts.insert(path, changed);
            return Ok(());
        }
        let mut safe = String::new();
        literal(&mut safe, &path)?;
        let types = insert_xml(
            &self.parts["[Content_Types].xml"],
            &format!(r#"<Override PartName="/{safe}" ContentType="{CONTENTTYPE}settings+xml"/>"#),
        )?;
        let blank = format!("{RELSSTART}</Relationships>");
        let rels = self.parts.get(&rel_path).map_or(blank.as_bytes(), Vec::as_slice);
        let xml = parse(rels)?;
        let ids: std::collections::HashSet<_> = xml.descendants().filter_map(|n| n.attribute("Id")).collect();
        let id = (1..=ids.len() + 1)
            .map(|i| format!("settings{i}"))
            .find(|id| !ids.contains(id.as_str()))
            .ok_or_else(|| invalid("no relationship id"))?;
        let rels = insert_xml(
            rels,
            &format!(r#"<Relationship Id="{id}" Type="{RELNS}/settings" Target="settings.xml"/>"#),
        )?;
        self.parts.insert(rel_path, rels);
        self.parts.insert("[Content_Types].xml".into(), types);
        self.parts.insert(
            path,
            format!(r#"<w:settings xmlns:w="{WORDNS}">{field}</w:settings>"#).into_bytes(),
        );
        Ok(())
    }
}

impl Template {
    /// Replace the closest matching Word ancestor with trusted application XML.
    /// Use an empty ancestor for a paragraph or a local name such as "r" or "tr".
    pub fn replace_xml_block(&mut self, name: &str, ancestor: &str, trusted_xml: &str) -> io::Result<()> {
        let ancestor = if ancestor.is_empty() { "p" } else { ancestor };
        let doc = parse(&self.parts[&self.stories[0]])?;
        let marker = format!("{}{name}{}", self.left, self.right);
        if let Some(n) = doc
            .descendants()
            .find(|n| n.has_tag_name((WORDNS, "t")) && n.text().is_some_and(|s| s.contains(&marker)))
            && let Some(target) = n.ancestors().find(|n| n.has_tag_name((WORDNS, ancestor)))
        {
            return self.patch_main(target.range(), trusted_xml);
        }
        Ok(())
    }
}
