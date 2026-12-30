use crate::{Document, Font, Paragraph, Section, Template, docx::invalid, parts::WORDNS, template::parse};
use std::io;
const MATH: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
fn on(v: Option<&str>) -> bool {
    !matches!(v, Some("0" | "off" | "false"))
}
fn read_font(run: roxmltree::Node<'_, '_>) -> Font {
    let mut f = Font::default();
    for p in run
        .children()
        .filter(|n| n.has_tag_name((WORDNS, "rPr")))
        .flat_map(|n| n.children())
        .filter(|n| n.tag_name().namespace() == Some(WORDNS))
    {
        let v = p.attribute((WORDNS, "val"));
        let n = v.and_then(|v| v.parse::<i16>().ok()).unwrap_or_default();
        match p.tag_name().name() {
            "rtl" => f.rtl = on(v),
            "vanish" => f.hidden = on(v),
            "noProof" => f.no_proof = on(v),
            "position" => f.position = n,
            "w" => f.scale = n,
            "spacing" => f.spacing = n,
            "kern" => f.kerning = n / 2,
            "dstrike" => f.double_strike = on(v),
            "smallCaps" => f.small_caps = Some(on(v)),
            "caps" => f.all_caps = Some(on(v)),
            "vertAlign" => f.vertical = v.map(str::to_owned),
            "highlight" => f.highlight = v.map(str::to_owned),
            "rStyle" => f.style = v.map(str::to_owned),
            "rFonts" => f.name = p.attribute((WORDNS, "ascii")).map(str::to_owned),
            "b" => f.bold = Some(on(v)),
            "i" => f.italic = Some(on(v)),
            "strike" => f.strike = Some(on(v)),
            "sz" => f.size = v.and_then(|s| s.parse::<u16>().ok()).map(|n| f64::from(n) / 2.),
            "color" => f.colour = v.map(str::to_owned),
            "u" => f.underline = v.map(str::to_owned),
            _ => {}
        }
    }
    f
}
fn read_paragraph(p: roxmltree::Node<'_, '_>) -> Paragraph {
    let mut para = Paragraph::default();
    for n in p.descendants().filter(|n| n.is_element()) {
        if n.ancestors().find(|x| x.has_tag_name((WORDNS, "p"))) != Some(p) {
            continue;
        }
        if n.has_tag_name((WORDNS, "pStyle")) {
            para.style = n.attribute((WORDNS, "val")).map(str::to_owned)
        }
        if !matches!(n.tag_name().namespace(), Some(WORDNS | MATH)) || n.tag_name().name() != "r" {
            continue;
        }
        let font = read_font(n);
        let mut text = String::new();
        for c in n
            .children()
            .filter(|c| matches!(c.tag_name().namespace(), Some(WORDNS | MATH)))
        {
            match c.tag_name().name() {
                "t" | "delText" | "instrText" => text.push_str(c.text().unwrap_or_default()),
                "br" | "cr" => text.push('\n'),
                "tab" => text.push('\t'),
                "noBreakHyphen" => text.push('\u{2011}'),
                "softHyphen" => text.push('\u{ad}'),
                _ => {}
            }
        }
        para.push(&text, font);
    }
    para
}
fn layout(s: &mut Section, n: roxmltree::Node<'_, '_>) {
    for p in n.children().filter(|c| c.tag_name().namespace() == Some(WORDNS)) {
        let value = |k: &str, default: u32| {
            p.attribute((WORDNS, k))
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        match p.tag_name().name() {
            "pgSz" => {
                s.page.width = value("w", s.page.width);
                s.page.height = value("h", s.page.height)
            }
            "pgMar" => {
                s.page.margins = ["top", "right", "bottom", "left"].map(|k| value(k, 1440));
                s.page.header_height = value("header", 720);
                s.page.footer_height = value("footer", 720);
                s.page.gutter = value("gutter", 0);
            }
            "type" => s.page.break_type = p.attribute((WORDNS, "val")).unwrap_or_default().into(),
            "vAlign" => s.page.vertical = p.attribute((WORDNS, "val")).unwrap_or_default().into(),
            "pgNumType" => s.page.number_start = p.attribute((WORDNS, "start")).and_then(|v| v.parse().ok()),
            "cols" => {
                s.page.columns = u16::try_from(value("num", 1)).unwrap_or(1);
                s.page.gap = value("space", 720)
            }
            _ => {}
        }
    }
}
impl Document {
    /// Read Word2007 paragraphs, e.g. `let doc = Document::from_docx(&bytes)?;`.
    pub fn from_docx(bytes: &[u8]) -> io::Result<Self> {
        Self::from_docx_with_limits(bytes, Default::default())
    }
    /// Read a Word2007 document with caller-selected package budgets.
    pub fn from_docx_with_limits(bytes: &[u8], limits: crate::PackageLimits) -> io::Result<Self> {
        let t = Template::open_package(bytes, false, limits)?;
        let mut d = Document::default();
        d.settings.read(t.parts.get("word/settings.xml"))?;
        d.properties.read(t.parts.get("docProps/core.xml"))?;
        d.properties.read(t.parts.get("docProps/app.xml"))?;
        let xml = parse(&t.parts[&t.stories[0]])?;
        let body = xml
            .root_element()
            .children()
            .find(|n| n.has_tag_name((WORDNS, "body")))
            .ok_or_else(|| invalid("missing body"))?;
        let mut s = Section::default();
        for n in body.descendants() {
            if n.has_tag_name((WORDNS, "p")) {
                let p = read_paragraph(n);
                if !p.runs.is_empty() || !n.descendants().any(|c| c.has_tag_name((WORDNS, "sectPr"))) {
                    s.paragraphs.push(p)
                }
            } else if n.has_tag_name((WORDNS, "sectPr")) {
                layout(&mut s, n);
                d.sections.push(std::mem::take(&mut s));
            }
        }
        if !s.paragraphs.is_empty() {
            d.sections.push(s)
        }
        Ok(d)
    }
}

impl Document {
    /// Extract trimmed default macros from direct body paragraphs, preserving duplicates.
    pub fn extract_variables(bytes: &[u8]) -> io::Result<Vec<String>> {
        let t = Template::open_package(bytes, false, Default::default())?;
        let doc = parse(&t.parts[&t.stories[0]])?;
        let body = doc
            .root_element()
            .children()
            .find(|n| n.has_tag_name((WORDNS, "body")))
            .ok_or_else(|| invalid("missing body"))?;
        let mut names = Vec::new();
        for p in body.children().filter(|n| n.has_tag_name((WORDNS, "p"))) {
            let text: String = p
                .children()
                .filter(|n| n.has_tag_name((WORDNS, "r")))
                .flat_map(|r| r.children())
                .filter(|n| n.has_tag_name((WORDNS, "t")))
                .filter_map(|n| n.text())
                .collect();
            let mut rest = text.as_str();
            while let Some((_, after)) = rest.split_once("${") {
                let Some((name, tail)) = after.split_once('}') else {
                    break;
                };
                if !name.is_empty() && !name.contains(['\n', '\r']) {
                    names.push(name.trim().to_owned());
                }
                rest = tail;
            }
        }
        Ok(names)
    }
}
