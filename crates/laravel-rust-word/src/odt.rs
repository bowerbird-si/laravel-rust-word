use crate::{
    Document, Font, convert,
    docx::invalid,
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
        self.check_numbering()?;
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
            OdReader {
                parts: &parts,
                styles: &styles,
                budget: crate::limits::Budget::new(limits),
            }
            .read(xml.root_element(), &mut d)?;
        }
        Ok(d)
    }
}
use crate::{Atom, Cell, Field, Link, ListItem, Note, Paragraph, Section, Table, docx::Parts};
use roxmltree::Node;
const OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const TABLE: &str = "urn:oasis:names:tc:opendocument:xmlns:table:1.0";
const DRAW: &str = "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0";
const XLINK: &str = "http://www.w3.org/1999/xlink";
struct OdReader<'a> {
    styles: &'a HashMap<String, Font>,
    parts: &'a Parts,
    budget: crate::limits::Budget,
}
impl OdReader<'_> {
    fn read(&mut self, root: Node<'_, '_>, d: &mut Document) -> io::Result<()> {
        let body = root
            .descendants()
            .find(|n| n.has_tag_name((OFFICE, "text")))
            .ok_or_else(|| invalid("missing office:text"))?;
        for c in body.children().filter(|n| n.is_element()) {
            if c.has_tag_name((TEXTNS, "section")) {
                self.blocks(c, d.section(), None)?;
                continue;
            }
            if c.has_tag_name((TEXTNS, "tracked-changes")) {
                continue;
            }
            if d.sections.is_empty() {
                d.section();
            }
            self.block(
                c,
                d.sections.last_mut().ok_or_else(|| invalid("missing section"))?,
                None,
            )?;
        }
        if d.sections.is_empty() {
            d.section();
        }
        Ok(())
    }
    fn blocks(&mut self, n: Node<'_, '_>, s: &mut Section, level: Option<u8>) -> io::Result<()> {
        for c in n.children().filter(|c| c.is_element()) {
            self.block(c, s, level)?;
        }
        Ok(())
    }
    fn block(&mut self, n: Node<'_, '_>, s: &mut Section, level: Option<u8>) -> io::Result<()> {
        self.budget.charge(1, 0)?;
        if n.has_tag_name((TABLE, "table")) {
            let mut table = Table::default();
            fn rows<'a, 'b>(n: Node<'a, 'b>, out: &mut Vec<Node<'a, 'b>>) {
                for c in n.children().filter(|c| c.tag_name().namespace() == Some(TABLE)) {
                    match c.tag_name().name() {
                        "table-row" => out.push(c),
                        "table-header-rows" | "table-row-group" | "table-rows" => rows(c, out),
                        _ => {}
                    }
                }
            }
            let mut all = Vec::new();
            rows(n, &mut all);
            for row in all {
                let mut cells = Vec::new();
                for c in row.children().filter(|v| v.has_tag_name((TABLE, "table-cell"))) {
                    let mut tmp = Section::default();
                    self.blocks(c, &mut tmp, None)?;
                    cells.push(Cell {
                        content: tmp.paragraphs,
                        span: c
                            .attribute((TABLE, "number-columns-spanned"))
                            .and_then(|v| v.parse().ok())
                            .unwrap_or_default(),
                        ..Default::default()
                    });
                }
                table.rows.push(cells);
            }
            s.paragraph().table = Some(Box::new(table));
            return Ok(());
        }
        if n.tag_name().namespace() != Some(TEXTNS) {
            return Ok(());
        }
        match n.tag_name().name() {
            "section" | "table-of-content" | "index-body" | "index-title" | "numbered-paragraph"
            | "list-item" | "list-header" => self.blocks(n, s, level)?,
            "list" => {
                let l = level.map_or(0, |v| v + 1);
                if l > 8 {
                    return Err(invalid("ODT list depth"));
                }
                self.blocks(n, s, Some(l))?;
            }
            "p" | "h" => {
                let name = n.attribute((TEXTNS, "style-name")).unwrap_or_default();
                if name.starts_with("SB") && !n.has_children() {
                    return Ok(());
                }
                let p = s.paragraph();
                p.plain_text = !n.has_children() || n.children().all(|c| c.is_text());
                if n.has_tag_name((TEXTNS, "h")) {
                    p.heading = Some(
                        n.attribute((TEXTNS, "outline-level"))
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(1),
                    );
                }
                p.page_break = name == "PB";
                p.list = level
                    .map(|level| ListItem {
                        level,
                        ..Default::default()
                    })
                    .map(Box::new);
                self.inline(n, p, &Font::default(), None)?;
                if let Some(p) = s.paragraphs.pop() {
                    p.append_to(&mut s.paragraphs, &mut self.budget)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn push(&mut self, p: &mut Paragraph, f: &Font, l: Option<&Link>, text: &str) -> io::Result<()> {
        self.budget.charge(
            1,
            text.len()
                + f.name.as_ref().map_or(0, String::len)
                + f.lang.len()
                + l.map_or(0, |v| v.target.len()),
        )?;
        p.push(text, f.clone());
        if let Some(r) = p.runs.last_mut() {
            r.link = l.cloned().map(Box::new);
        }
        Ok(())
    }
    fn inline(&mut self, n: Node<'_, '_>, p: &mut Paragraph, f: &Font, l: Option<&Link>) -> io::Result<()> {
        if n.is_text() {
            return self.push(p, f, l, n.text().unwrap_or_default());
        }
        let mut font = f;
        let link;
        let mut target = l;
        if n.tag_name().namespace() == Some(TEXTNS) {
            if matches!(n.tag_name().name(), "page-number" | "page-count" | "date") {
                p.mark_item();
            }
            match n.tag_name().name() {
                "s" => {
                    let count = n
                        .attribute((TEXTNS, "c"))
                        .unwrap_or("1")
                        .parse::<usize>()
                        .map_err(|_| invalid("ODT spaces"))?;
                    if count == 0 || count > 1 << 20 || count > self.budget.text_left {
                        return Err(invalid("ODT space limit"));
                    }
                    return self.push(p, f, l, &" ".repeat(count));
                }
                "tab" => return self.push(p, f, l, "\t"),
                "line-break" => {
                    self.budget.charge(1, 0)?;
                    p.line_break();
                    return Ok(());
                }
                "span" => {
                    if let Some(v) = n
                        .attribute((TEXTNS, "style-name"))
                        .and_then(|k| self.styles.get(k))
                    {
                        font = v;
                    }
                    if !n.has_children() {
                        return self.push(p, font, l, "");
                    }
                }
                "a" => {
                    let v = n.attribute((XLINK, "href")).unwrap_or_default();
                    link = Link {
                        internal: v.starts_with('#'),
                        target: v.strip_prefix('#').unwrap_or(v).into(),
                    };
                    target = link.destination().is_ok().then_some(&link);
                    if !n.has_children() {
                        return self.push(p, f, target, "");
                    }
                }
                "note" => {
                    if let Some(b) = n.children().find(|v| v.has_tag_name((TEXTNS, "note-body"))) {
                        let mut tmp = Paragraph::default();
                        self.inline(b, &mut tmp, &Font::default(), None)?;
                        self.budget.charge(1, 0)?;
                        p.push("", Font::default());
                        if let Some(r) = p.runs.last_mut() {
                            r.note = Some(Box::new(Note {
                                endnote: n.attribute((TEXTNS, "note-class")) == Some("endnote"),
                                runs: tmp.runs,
                                ..Default::default()
                            }));
                        }
                    }
                    return Ok(());
                }
                "page-number" => p.field = Some(Field::Page),
                "page-count" => p.field = Some(Field::Pages),
                "date" => p.field = Some(Field::Date),

                _ => {}
            }
        } else if n.tag_name().namespace() == Some(DRAW) {
            let href = n.attribute((XLINK, "href")).unwrap_or_default();
            let key = href.strip_prefix("./").unwrap_or(href);
            if n.has_tag_name((DRAW, "image"))
                && let Some(b) = self.parts.get(key)
            {
                p.mark_item();
                p.picture = self.budget.picture(b, Default::default(), true)?.map(Box::new);
            }
            if n.has_tag_name((DRAW, "object"))
                && let Some(b) = self.parts.get(&format!("{key}/content.xml"))
            {
                self.budget.charge(1, b.len())?;
                p.mark_item();
                od_math(parse(b)?.root_element(), p);
            }
        }
        let mut description = None;
        for c in n.children() {
            if n.has_tag_name((DRAW, "frame"))
                && c.has_tag_name(("urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0", "desc"))
            {
                description = c.text();
                continue;
            }
            self.inline(c, p, font, target)?;
        }
        if let Some(alt) = description {
            self.budget.charge(0, alt.len())?;
            if let Some(pic) = &mut p.picture {
                pic.alt = alt.into();
            } else {
                p.push(alt, font.clone());
            }
        }
        Ok(())
    }
}
fn od_math(n: Node<'_, '_>, p: &mut Paragraph) {
    if n.tag_name().namespace() == Some("http://www.w3.org/1998/Math/MathML") {
        let children = || {
            n.children()
                .filter(|c| c.is_element())
                .filter_map(|c| c.text())
                .map(String::from)
        };
        let name = n.tag_name().name();
        let atom = match name {
            "mfrac" | "msup" => {
                let mut items = children();
                items.next().zip(items.next()).map(|(a, b)| {
                    if name == "mfrac" {
                        Atom::Fraction(a, b)
                    } else {
                        Atom::Power(a, b)
                    }
                })
            }
            "mi" => n.text().map(|s| Atom::Identifier(s.into())),
            "mn" => n.text().map(|s| Atom::Number(s.into())),
            "mo" => n.text().map(|s| Atom::Operator(s.into())),
            _ => None,
        };
        if let Some(a) = atom {
            p.formula.push(a);
            return;
        }
    }
    for c in n.children().filter(|v| v.is_element()) {
        od_math(c, p);
    }
}
