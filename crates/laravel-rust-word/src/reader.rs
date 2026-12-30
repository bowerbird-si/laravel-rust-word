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
        match p.tag_name().name() {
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
            "pgMar" => s.page.margins = ["top", "right", "bottom", "left"].map(|k| value(k, 1440)),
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
        let t = Template::open(bytes)?;
        let mut d = Document::default();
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
