use crate::{
    Document, Font, convert,
    docx::{MAX, invalid},
    odparts::*,
    template::{parse, unpack},
};
use std::{
    collections::HashMap,
    io::{self, Cursor, Write},
};
impl Document {
    /// Save OpenDocument text as in ODText, e.g. `doc.odt()?`.
    pub fn odt(&self) -> io::Result<Vec<u8>> {
        let w = crate::odwrite::Odf::render(self)?;
        let (styles, body, mut manifest, objects) = (w.styles, w.body, w.manifest, w.objects);
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(
            "mimetype",
            options.compression_method(zip::CompressionMethod::Stored),
        )?;
        zip.write_all(ODMIME.as_bytes())?;
        zip.start_file("META-INF/manifest.xml", options)?;
        manifest.push_str("</manifest:manifest>");
        zip.write_all(manifest.as_bytes())?;
        for (i, xml) in objects.iter().enumerate() {
            zip.start_file(format!("Formula{i}/content.xml"), options)?;
            zip.write_all(xml.as_bytes())?;
        }
        for (i, p) in w.pictures.iter().enumerate() {
            zip.start_file(format!("Pictures/section_image{}.{}", i + 1, p.kind), options)?;
            zip.write_all(p.bytes())?;
        }
        zip.start_file("content.xml", options)?;
        zip.write_all(styles.as_bytes())?;
        zip.write_all(body.as_bytes())?;
        zip.start_file("meta.xml", options)?;
        zip.write_all(self.properties.core(true)?.as_bytes())?;
        for n in ["styles", "settings"] {
            zip.start_file(format!("{n}.xml"), options)?;
            write!(
                zip,
                "<office:document-{n} {ODNS}><office:{n}/></office:document-{n}>"
            )?
        }
        Ok(zip.finish()?.into_inner())
    }
    /// Import OpenDocument text, e.g. `Document::from_odt(&bytes)?`.
    pub fn from_odt(data: &[u8]) -> io::Result<Self> {
        Self::from_odt_with_limits(data, Default::default())
    }
    /// Read OpenDocument text with caller-selected package budgets.
    pub fn from_odt_with_limits(data: &[u8], limits: crate::PackageLimits) -> io::Result<Self> {
        let parts = unpack(data, limits)?;
        if parts.get("mimetype").map(Vec::as_slice) != Some(ODMIME.as_bytes()) {
            return Err(invalid("expected ODT"));
        }
        let mut styles = HashMap::new();
        let mut d = Document::default();
        d.properties.read(parts.get("meta.xml"))?;
        let mut left = MAX;
        for key in ["styles.xml", "content.xml"] {
            let Some(bytes) = parts.get(key) else {
                if key == "content.xml" {
                    return Err(invalid("missing content.xml"));
                }
                continue;
            };
            let xml = parse(bytes)?;
            for n in xml.descendants().filter(|n| n.has_tag_name((STYLENS, "style"))) {
                let Some(name) = n.attribute((STYLENS, "name")) else {
                    continue;
                };
                if let Some(f) = n
                    .children()
                    .find(|c| c.has_tag_name((STYLENS, "text-properties")))
                {
                    styles.insert(
                        name.to_owned(),
                        Font {
                            bold: f.attribute((FONS, "font-weight")).map(|v| v == "bold"),
                            italic: f.attribute((FONS, "font-style")).map(|v| v == "italic"),
                            size: f
                                .attribute((FONS, "font-size"))
                                .and_then(|v| convert("cssToPoint", v)),
                            colour: f
                                .attribute((FONS, "color"))
                                .and_then(|v| v.strip_prefix('#'))
                                .filter(|c| c.len() == 6)
                                .map(str::to_owned),
                            ..Font::default()
                        },
                    );
                }
            }
            if key == "styles.xml" {
                continue;
            }
            for n in xml.descendants() {
                if n.has_tag_name((TEXTNS, "section")) {
                    d.section();
                    continue;
                }
                if !n.has_tag_name((TEXTNS, "p")) && !n.has_tag_name((TEXTNS, "h")) {
                    continue;
                }
                if d.sections.is_empty() {
                    d.section();
                }
                if !n.has_children()
                    && n.attribute((TEXTNS, "style-name"))
                        .is_some_and(|s| s.starts_with("SB"))
                {
                    continue;
                }
                let p = d
                    .sections
                    .last_mut()
                    .ok_or_else(|| invalid("missing section"))?
                    .paragraph();
                if n.has_tag_name((TEXTNS, "h")) {
                    p.style = Some(format!(
                        "Heading{}",
                        n.attribute((TEXTNS, "outline-level")).unwrap_or("1")
                    ))
                }
                for c in n.descendants() {
                    if c.ancestors()
                        .find(|a| a.has_tag_name((TEXTNS, "p")) || a.has_tag_name((TEXTNS, "h")))
                        != Some(n)
                    {
                        continue;
                    }
                    let spaces;
                    let text = if c.is_text() {
                        c.text().unwrap_or_default()
                    } else if c.has_tag_name((TEXTNS, "s")) {
                        let count = c
                            .attribute((TEXTNS, "c"))
                            .unwrap_or("1")
                            .parse::<usize>()
                            .map_err(|_| invalid("invalid space count"))?;
                        if count == 0 || count > left {
                            return Err(invalid("ODT space limit"));
                        }
                        spaces = " ".repeat(count);
                        &spaces
                    } else if c.has_tag_name((TEXTNS, "tab")) {
                        "\t"
                    } else if c.has_tag_name((TEXTNS, "line-break")) {
                        "\n"
                    } else {
                        continue;
                    };
                    left = left
                        .checked_sub(text.len())
                        .ok_or_else(|| invalid("ODT text limit"))?;
                    let font = c
                        .ancestors()
                        .filter_map(|a| a.attribute((TEXTNS, "style-name")))
                        .find_map(|k| styles.get(k))
                        .cloned()
                        .unwrap_or_default();
                    p.push(text, font);
                }
            }
        }
        Ok(d)
    }
}
