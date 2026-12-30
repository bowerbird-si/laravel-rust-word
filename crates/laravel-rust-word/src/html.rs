use crate::{
    Document, Font, Section, convert,
    docx::{MAX, invalid, literal},
};
use ego_tree::NodeRef;
use scraper::{Html, Node};
use std::io;
fn rgb(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn style(f: &mut Font, s: &str) {
    for declaration in s.split(';') {
        let Some((key, value)) = declaration.split_once(':') else {
            continue;
        };
        let v = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "font-weight" => f.bold = Some(v.contains("bold")),
            "font-style" => f.italic = Some(matches!(v, "italic" | "oblique")),
            "font-size" => f.size = convert("cssToPoint", v).filter(|n| (0.5..=819.).contains(n)),
            "color" => {
                let hex = v.strip_prefix('#').unwrap_or(v);
                if rgb(hex) {
                    f.colour = Some(hex.into())
                }
            }
            "text-decoration" => {
                if v.contains("underline") {
                    f.underline = Some("single".into())
                }
                if v.contains("line-through") {
                    f.strike = Some(true)
                }
            }
            _ => {}
        }
    }
}
fn visit(
    n: NodeRef<'_, Node>,
    section: &mut Section,
    current: &mut Option<usize>,
    mut font: Font,
    depth: usize,
    budget: &mut usize,
) -> io::Result<()> {
    if depth > 128 || *budget == 0 {
        return Err(invalid("HTML complexity limit"));
    }
    *budget -= 1;
    let mut block = false;
    let mut value = None;
    match n.value() {
        Node::Text(s) => value = Some(s.text.as_ref()),
        Node::Element(el) => {
            if el.attrs().count() > 256 {
                return Err(invalid("HTML attributes limit"));
            }
            let tag = el.name();
            match tag {
                "script" | "style" | "head" | "template" | "iframe" | "object" => return Ok(()),
                "b" | "strong" => font.bold = Some(true),
                "i" | "em" => font.italic = Some(true),
                "u" => font.underline = Some("single".into()),
                "del" | "s" | "strike" => font.strike = Some(true),
                "br" => value = Some("\n"),
                "p" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "td" | "th" => {
                    block = true;
                    *current = Some(section.paragraphs.len());
                    let p = section.paragraph();
                    if let Some(depth) = tag.strip_prefix('h') {
                        p.style = Some(format!("Heading{depth}"))
                    }
                }
                "div" | "section" => {
                    block = true;
                    *current = None
                }
                _ => {}
            }
            if let Some(css) = el.attr("style") {
                style(&mut font, css)
            }
        }
        _ => {}
    }
    if let Some(text) = value {
        if current.is_none() && text.trim().is_empty() {
            return Ok(());
        }
        let i = *current.get_or_insert_with(|| {
            section.paragraph();
            section.paragraphs.len() - 1
        });
        section.paragraphs[i].push(text, font);
        return Ok(());
    }
    for child in n.children() {
        visit(child, section, current, font.clone(), depth + 1, budget)?
    }
    if block {
        *current = None
    }
    Ok(())
}
impl Document {
    /// Import HTML5, e.g. `Document::from_html("<p>Hello<br>World")?`.
    pub fn from_html(source: &str) -> io::Result<Self> {
        if source.len() > 32 << 20 || source.matches('<').count() > 500_000 {
            return Err(invalid("HTML input limit"));
        }
        let dom = Html::parse_document(source);
        let mut d = Self::default();
        let s = d.section();
        let mut budget = 1_000_000;
        visit(*dom.root_element(), s, &mut None, Font::default(), 0, &mut budget)?;
        Ok(d)
    }
    /// Write escaped HTML, e.g. `let html=doc.html()?;`.
    pub fn html(&self) -> io::Result<String> {
        let mut out = String::from("<!doctype html><html><head><meta charset=\"utf-8\"></head><body>");
        for (i, s) in self.sections.iter().enumerate() {
            out.push_str(&format!("<div style=\"page:page{}\">", i + 1));
            for p in &s.paragraphs {
                let tag = match p.style.as_deref() {
                    Some("Heading1") => "h1",
                    Some("Heading2") => "h2",
                    Some("Heading3") => "h3",
                    Some("Heading4") => "h4",
                    Some("Heading5") => "h5",
                    Some("Heading6") => "h6",
                    _ => "p",
                };
                let tag = match p.heading {
                    Some(1) => "h1",
                    Some(2) => "h2",
                    Some(3) => "h3",
                    Some(4) => "h4",
                    Some(5) => "h5",
                    Some(6) => "h6",
                    _ => tag,
                };
                out.push_str(&format!("<{tag}>"));
                for r in &p.runs {
                    if let Some(link) = &r.link {
                        out.push_str(r#"<a href=""#);
                        literal(&mut out, &link.destination()?)?;
                        out.push_str(r#"">"#);
                    }
                    let f = &r.font;
                    let mut css = Vec::new();
                    if f.bold == Some(true) {
                        css.push("font-weight:bold".to_owned())
                    }
                    if f.italic == Some(true) {
                        css.push("font-style:italic".to_owned())
                    }
                    if let Some(n) = f.size.filter(|v| v.is_finite() && *v > 0.) {
                        css.push(format!("font-size:{n}pt"))
                    }
                    if let Some(c) = f.colour.as_ref().filter(|c| rgb(c)) {
                        css.push(format!("color:#{c}"))
                    }
                    if f.underline.is_some() {
                        css.push("text-decoration:underline".into())
                    }
                    if f.strike == Some(true) {
                        css.push("text-decoration:line-through".into())
                    }
                    if !css.is_empty() {
                        out.push_str(&format!("<span style=\"{}\">", css.join(";")))
                    }
                    for (j, line) in r.text.split('\n').enumerate() {
                        if j > 0 {
                            out.push_str("<br>")
                        }
                        literal(&mut out, line)?
                    }
                    if !css.is_empty() {
                        out.push_str("</span>")
                    }
                    if r.link.is_some() {
                        out.push_str("</a>");
                    }
                    if out.len() > MAX {
                        return Err(invalid("HTML output limit"));
                    }
                }
                out.push_str(&format!("</{tag}>"));
            }
            out.push_str("</div>");
        }
        out.push_str("</body></html>");
        if out.len() > MAX {
            return Err(invalid("HTML output limit"));
        }
        Ok(out)
    }
}
