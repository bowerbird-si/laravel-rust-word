use crate::{
    Document, Font, ParagraphFormat, Shading, TableFormat,
    docx::{MAX, font, invalid, literal, prop},
    parts::WORDNS,
};
use std::io;
/// Document-local default typography, paper and reading direction.
#[derive(Clone, Debug, Default)]
pub struct Defaults {
    /// Western typeface.
    pub font_name: String,
    /// East Asian typeface.
    pub asian_font_name: String,
    /// Colour as RGB hex.
    pub font_color: String,
    /// Default paper name.
    pub paper: String,
    /// Point size, zero selects the standard ten points.
    pub font_size: f64,
    /// Default reading direction.
    pub rtl: Option<bool>,
}
/// Named character, paragraph, title or table style.
#[derive(Clone, Debug, Default)]
pub struct Style {
    /// Style ID.
    pub name: String,
    /// Parent style ID.
    pub based_on: String,
    /// Style for the following paragraph.
    pub next: String,
    /// Heading depth or zero for a document title.
    pub heading: Option<u8>,
    /// Run properties.
    pub font: Option<Font>,
    /// Paragraph properties.
    pub paragraph: Option<ParagraphFormat>,
    /// Table properties.
    pub table: Option<TableFormat>,
    /// Table border width.
    pub border: Option<u16>,
    /// First-row shading.
    pub first_row: Option<Shading>,
}
impl Document {
    /// Register a named style once. Return its one-based index.
    pub fn register_style(&mut self, style: Style) -> usize {
        if let Some(i) = self.styles.iter().position(|v| v.name == style.name) {
            return i + 1;
        }
        self.styles.push(style);
        self.styles.len()
    }
    pub(crate) fn write_styles(&self) -> io::Result<String> {
        let f = &self.defaults;
        let size = if f.font_size == 0. { 10. } else { f.font_size };
        if !(1.0..=819.0).contains(&size) {
            return Err(invalid("invalid default size"));
        }
        let mut x = format!(r#"<w:styles xmlns:w="{WORDNS}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts"#);
        for k in ["ascii", "hAnsi", "cs", "eastAsia"] {
            x.push_str(&format!(" w:{k}=\""));
            let name = if k == "eastAsia" {
                &f.asian_font_name
            } else {
                &f.font_name
            };
            literal(&mut x, if name.is_empty() { "Arial" } else { name })?;
            x.push('"');
        }
        x.push_str("/>");
        prop(
            &mut x,
            "color",
            Some(if f.font_color.is_empty() {
                "000000"
            } else {
                &f.font_color
            }),
        )?;
        let n = (2. * size).round().to_string();
        prop(&mut x, "sz", Some(&n))?;
        prop(&mut x, "szCs", Some(&n))?;
        prop(&mut x, "lang", Some("en-US"))?;
        x.push_str(r#"</w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/>"#);
        if let Some(p) = &self.normal {
            x.push_str("<w:pPr>");
            p.write(&mut x, None)?;
            x.push_str("</w:pPr>");
        }
        x.push_str("</w:style>");
        for v in &self.styles {
            if x.len() > MAX {
                return Err(invalid("style limit"));
            }
            let kind = if v.table.is_some() {
                "table"
            } else if v.paragraph.is_some() || v.heading.is_some() {
                "paragraph"
            } else {
                "character"
            };
            x.push_str(&format!(r#"<w:style w:type="{kind}" w:styleId=""#));
            literal(&mut x, &v.name)?;
            x.push('"');
            if kind != "character" && v.heading.is_none() {
                x.push_str(r#" w:customStyle="1""#);
            }
            x.push('>');
            let (display, link) = match v.heading {
                Some(0) => ("title".into(), Some("titleChar".to_owned())),
                Some(n) => (format!("heading {n}"), Some(format!("{}Char", v.name))),
                None => (v.name.clone(), None),
            };
            prop(&mut x, "name", Some(&display))?;
            if !v.based_on.is_empty() {
                prop(&mut x, "basedOn", Some(&v.based_on))?;
            } else if kind == "paragraph" {
                prop(&mut x, "basedOn", Some("Normal"))?;
            }
            if !v.next.is_empty() {
                prop(&mut x, "next", Some(&v.next))?;
            }
            prop(&mut x, "link", link.as_deref())?;
            if let Some(p) = &v.paragraph {
                x.push_str("<w:pPr>");
                p.write(&mut x, None)?;
                x.push_str("</w:pPr>");
            }
            if let Some(f) = &v.font {
                font(&mut x, f)?;
            }
            if let Some(t) = &v.table {
                prop(&mut x, "uiPriority", Some("99"))?;
                t.write(&mut x, v.border)?;
                if let Some(s) = &v.first_row {
                    x.push_str(r#"<w:tblStylePr w:type="firstRow"><w:tcPr>"#);
                    s.write(&mut x)?;
                    x.push_str("</w:tcPr></w:tblStylePr>");
                }
            }
            x.push_str("</w:style>");
        }
        Ok(x)
    }
}
