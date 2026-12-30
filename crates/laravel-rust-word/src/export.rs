use crate::{
    Atom, Document, Note, Paragraph, Run,
    docx::{MAX, invalid, literal},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::io;
/// Options for HTML output. By default only the body and its notes are included.
#[derive(Clone, Debug, Default)]
pub struct HtmlOptions {
    /// Include each section's default header and footer.
    pub include_headers_and_footers: bool,
    /// Optional CSS generic font family.
    pub generic_font: String,
    /// Optional CSS white-space policy.
    pub white_space: String,
}
impl Document {
    /// Write the body as a complete, escaped HTML document.
    pub fn html(&self) -> io::Result<String> {
        self.html_with(&HtmlOptions::default())
    }
    /// Write HTML with an explicit whitespace policy or running stories.
    pub fn html_with(&self, o: &HtmlOptions) -> io::Result<String> {
        self.check_numbering()?;
        self.validate()?;
        let mut x = String::from(r#"<!doctype html><html><head><meta charset="utf-8"/><title>"#);
        literal(&mut x, &self.properties.title)?;
        x.push_str("</title><style>body{");
        if matches!(
            o.generic_font.as_str(),
            "serif"
                | "sans-serif"
                | "monospace"
                | "cursive"
                | "fantasy"
                | "system-ui"
                | "math"
                | "emoji"
                | "fangsong"
        ) {
            x.push_str(&format!("font-family:{};", o.generic_font));
        }
        if matches!(
            o.white_space.as_str(),
            "normal" | "nowrap" | "pre" | "pre-line" | "pre-wrap" | "initial" | "inherit"
        ) {
            x.push_str(&format!("white-space:{};", o.white_space));
        }
        x.push_str("}</style></head><body>");
        let mut notes = Vec::new();
        let index = crate::numbering::index(&self.numbering);
        for (i, s) in self.sections.iter().enumerate() {
            x.push_str(&format!(r#"<div style="page:page{}">"#, i + 1));
            if o.include_headers_and_footers && !s.header.is_empty() {
                x.push_str("<header>");
                blocks(&mut x, &s.header, &mut notes, &self.numbering, &index, 0)?;
                x.push_str("</header>");
            }
            blocks(&mut x, &s.paragraphs, &mut notes, &self.numbering, &index, 0)?;
            if o.include_headers_and_footers && !s.footer.is_empty() {
                x.push_str("<footer>");
                blocks(&mut x, &s.footer, &mut notes, &self.numbering, &index, 0)?;
                x.push_str("</footer>");
            }
            x.push_str("</div>");
        }
        if !notes.is_empty() {
            x.push_str("<hr/>");
        }
        for (i, n) in notes.into_iter().enumerate() {
            x.push_str(&format!(r#"<p id="note-{}">"#, i + 1));
            // The DOCX note separator is already implicit in the HTML paragraph.

            inline(&mut x, n.content(), None)?;
            x.push_str("</p>");
        }
        x.push_str("</body></html>");
        if x.len() > MAX {
            return Err(invalid("HTML limit"));
        }
        Ok(x)
    }
    /// Pass a completed document through an application-supplied HTML editor.
    pub fn edit_html(
        &self,
        o: &HtmlOptions,
        edit: impl FnOnce(String) -> io::Result<String>,
    ) -> io::Result<String> {
        edit(self.html_with(o)?)
    }
}
fn blocks<'a>(
    x: &mut String,
    ps: &'a [Paragraph],
    notes: &mut Vec<&'a Note>,
    numbers: &[crate::Numbering],
    index: &std::collections::HashMap<&str, usize>,
    depth: usize,
) -> io::Result<()> {
    if depth > 30 {
        return Err(invalid("HTML depth"));
    }
    let mut tags = Vec::new();
    let mut previous = None;
    for p in ps {
        if p.field.is_some() && p.runs.is_empty() {
            continue;
        }
        let item = p.list.as_ref();
        let key = item.map(|v| (v.preset, v.name.as_str(), v.instance));
        let target = item.map_or(0, |v| usize::from(v.level) + 1);
        if target > 9 {
            return Err(invalid("invalid list depth"));
        }
        let keep = if previous == key { target } else { 0 };
        while tags.len() > keep {
            if let Some(tag) = tags.pop() {
                x.push_str(&format!("</li></{tag}>"));
            }
        }
        if let Some(item) = item {
            if target == tags.len() {
                x.push_str("</li><li>");
            }
            let fallback = crate::numbering::preset(item.preset);
            let named = index.get(item.name.as_str()).map(|&i| &numbers[i]);
            while tags.len() < target {
                let i = tags.len();
                let level = named.and_then(|n| n.levels.get(i)).unwrap_or(&fallback.levels[i]);
                let tag = if level.format == "bullet" { "ul" } else { "ol" };
                tags.push(tag);
                x.push_str(&format!("<{tag}"));
                if tag == "ol" {
                    let marker = match level.format.as_str() {
                        "upperLetter" => "A",
                        "lowerLetter" => "a",
                        "upperRoman" => "I",
                        "lowerRoman" => "i",
                        _ => "",
                    };
                    if !marker.is_empty() {
                        x.push_str(&format!(r#" type="{marker}""#));
                    }
                    if let Some(start) = level.start
                        && start != 1
                    {
                        x.push_str(&format!(r#" start="{start}""#));
                    }
                }
                x.push_str("><li>");
            }
        }
        previous = key;
        if x.len() > MAX {
            return Err(invalid("HTML limit"));
        }
        if let Some(b) = &p.text_box {
            x.push_str("<div>");
            blocks(x, &b.content, notes, numbers, index, depth + 1)?;
            x.push_str("</div>");
            continue;
        }
        if let Some(t) = &p.table {
            x.push_str("<table");
            if let Some(w) = t.border {
                x.push_str(" style=\"table-layout:auto");
                for side in ["top", "right", "bottom", "left"] {
                    x.push_str(&format!(";border-{side}-width:{}pt", f64::from(w) / 20.));
                }
                x.push('"');
            }
            x.push('>');
            for row in &t.rows {
                x.push_str("<tr>");
                for cell in row {
                    x.push_str("<td");
                    if cell.span > 1 {
                        x.push_str(&format!(" colspan=\"{}\"", cell.span));
                    }
                    x.push('>');
                    blocks(x, &cell.content, notes, numbers, index, depth + 1)?;
                    x.push_str("</td>");
                }
                x.push_str("</tr>");
            }
            x.push_str("</table>");
            continue;
        }
        if p.page_break {
            x.push_str(r#"<div style="height:0;margin:0;overflow:hidden;padding:0;page-break-before:always">&#160;</div>"#);
            continue;
        }
        if p.text_break {
            x.push_str("<p>&#160;</p>");
            continue;
        }
        if let Some(f) = &p.instruction {
            if !f.text.is_empty() {
                x.push_str("<p>");
                literal(x, &f.text)?;
                x.push_str("</p>");
            }
            continue;
        }
        if !p.formula.is_empty() {
            let xml = crate::math::mathml(&p.formula)?;
            x.push_str("<math alttext=\"");
            literal(x, &linear(&p.formula))?;
            x.push('"');
            x.push_str(xml.trim_start_matches("<math"));
            continue;
        }
        if let Some(r) = &p.ruby {
            let align = match r.alignment.as_str() {
                "center" => "center",
                "left" => "start",
                "distributeLetter" => "space-around",
                _ => "space-between",
            };
            let base = if r.base_size == 0 { 24 } else { r.base_size };
            let size = if r.size == 0 { 12 } else { r.size };
            x.push_str("<ruby lang=\"");
            literal(
                x,
                if r.language.is_empty() {
                    "ja-JP"
                } else {
                    &r.language
                },
            )?;
            x.push_str(&format!(r#"" style="font-size:{base}pt;ruby-align:{align}">"#));
            literal(x, &r.base)?;
            x.push_str(&format!(r#" <rp>(</rp><rt style="font-size:{size}pt">"#));
            literal(x, &r.annotation)?;
            x.push_str("</rt><rp>)</rp></ruby>");
            continue;
        }
        let level = p.heading.or_else(|| {
            p.style
                .as_deref()?
                .strip_prefix("Heading")?
                .parse::<u8>()
                .ok()
                .filter(|n| (1..=6).contains(n))
        });
        let tag = level.map_or_else(|| "p".to_owned(), |n| format!("h{n}"));
        x.push_str(&format!("<{tag}"));
        let align = match p.format.alignment.as_str() {
            "start" | "left" => "left",
            "end" | "right" => "right",
            "center" => "center",
            "both" => "justify",
            _ => "",
        };
        if !align.is_empty() {
            x.push_str(&format!(r#" style="text-align:{align}""#));
        }
        x.push('>');
        if !p.bookmark.is_empty() {
            x.push_str("<a name=\"");
            literal(x, &p.bookmark)?;
            x.push_str("\"></a>");
        }
        if let Some(pic) = &p.picture {
            let (w, h) = pic.dimensions();
            if pic.bytes().len() * 4 / 3 + x.len() > MAX {
                return Err(invalid("HTML image limit"));
            }
            x.push_str(r#"<img border="0""#);
            if !pic.alt.is_empty() {
                x.push_str(r#" alt=""#);
                literal(x, &pic.alt)?;
                x.push('"');
            }
            x.push_str(&format!(
                r#" style="width:{w}px;height:{h}px" src="data:image/{};base64,"#,
                pic.kind
            ));
            STANDARD.encode_string(pic.bytes(), x);
            x.push_str("\"/>");
        }
        inline(x, &p.runs, Some(notes))?;
        x.push_str(&format!("</{tag}>"));
    }
    for tag in tags.into_iter().rev() {
        x.push_str(&format!("</li></{tag}>"));
    }
    Ok(())
}
fn inline<'a>(x: &mut String, runs: &'a [Run], mut notes: Option<&mut Vec<&'a Note>>) -> io::Result<()> {
    for r in runs {
        if r.line_break {
            x.push_str("<br/>\n");
            continue;
        }
        if let Some(n) = &r.note {
            let list = notes.as_deref_mut().ok_or_else(|| invalid("nested note"))?;
            let i = list.len();
            list.push(n);
            let kind = if n.endnote { "endnote" } else { "footnote" };
            x.push_str(&format!(
                r##"<a name="{kind}-{i}"></a><a class="NoteRef" href="#note-{0}"><sup>{0}</sup></a>"##,
                i + 1
            ));
            continue;
        }
        if let Some(l) = &r.link {
            x.push_str("<a href=\"");
            literal(x, &l.destination()?)?;
            x.push_str("\">");
        }
        let tag = if r.revision.as_ref().is_some_and(|v| v.deleted) {
            "del"
        } else {
            "ins"
        };
        if let Some(rev) = &r.revision {
            x.push_str(&format!("<{tag} data-phpword-prop=\""));
            literal(
                x,
                &serde_json::json!({"changed":{"author":rev.author}}).to_string(),
            )?;
            x.push_str("\" title=\"");
            literal(x, &rev.author)?;
            if let Some(date) = &rev.date {
                x.push_str(" - ");
                literal(x, &date.trim_end_matches('Z').replace('T', " "))?;
            }
            x.push_str("\">");
        }
        let f = &r.font;
        let mut css = Vec::new();
        if f.bold == Some(true) {
            css.push("font-weight:bold".to_owned());
        }
        if f.italic == Some(true) {
            css.push("font-style:italic".to_owned());
        }
        if f.hidden {
            css.push("display:none".to_owned());
        }
        if f.rtl {
            css.push("direction:rtl".to_owned());
        } else if f.ltr {
            css.push("direction:ltr".to_owned());
        }
        if let Some(n) = f.size.filter(|v| *v > 0. && *v <= 819.) {
            css.push(format!("font-size:{n}pt"));
        }
        if let Some(v) = f.colour.as_ref().filter(|v| crate::html::rgb(v)) {
            css.push(format!("color:#{v}"));
        }
        if f.underline.is_some() {
            css.push("text-decoration:underline".into());
        }
        if f.strike == Some(true) {
            css.push("text-decoration:line-through".into());
        }
        if let Some(v) = f
            .name
            .as_deref()
            .filter(|s| !s.is_empty() && !s.contains([';', '\'', '\\', '\r', '\n', '{', '}']))
        {
            css.push(format!("font-family:'{v}'"));
        }
        if !css.is_empty() {
            x.push_str("<span style=\"");
            literal(x, &css.join(";"))?;
            x.push_str("\">");
        }
        if r.text.is_empty() && !css.is_empty() && runs.len() == 1 {
            x.push_str("&#160;");
        } else {
            literal(x, &r.text)?;
        }
        if !css.is_empty() {
            x.push_str("</span>");
        }
        if r.revision.is_some() {
            x.push_str(&format!("</{tag}>"));
        }
        if r.link.is_some() {
            x.push_str("</a>");
        }
    }
    Ok(())
}
pub(crate) fn linear(atoms: &[Atom]) -> String {
    let group = |v: &str| {
        if v.contains(['+', '-', '*', '/', ' ']) {
            format!("({v})")
        } else {
            v.into()
        }
    };
    let mut x = String::new();
    for a in atoms {
        match a {
            Atom::Fraction(n, d) => x.push_str(&format!("{}/{}", group(n), group(d))),
            Atom::Power(n, d) => x.push_str(&format!("{}^{}", group(n), group(d))),
            Atom::Identifier(s) | Atom::Number(s) | Atom::Operator(s) => x.push_str(s),
        }
    }
    x
}
