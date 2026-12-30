use crate::{
    Font, Page,
    docx::{invalid, literal},
};
use std::io;
/// Line numbers on the printed page.
#[derive(Clone, Debug, Default)]
pub struct LineNumbering {
    /// First visible line number.
    pub start: u32,
    /// Numbering interval.
    pub increment: u32,
    /// Distance to body text in twips.
    pub distance: u32,
    /// Restart mode.
    pub restart: String,
}
impl Page {
    /// Select portrait or landscape orientation without changing paper size.
    pub fn orientation(&mut self, orientation: &str) -> io::Result<()> {
        if !matches!(orientation, "portrait" | "landscape") {
            return Err(invalid("invalid orientation"));
        }
        self.landscape(orientation == "landscape");
        Ok(())
    }
    pub(crate) fn details(&self, x: &mut String) -> io::Result<()> {
        if !matches!(self.vertical.as_str(), "" | "top" | "center" | "bottom" | "both") {
            return Err(invalid("invalid vertical alignment"));
        }
        if let Some(size) = self.border_size {
            x.push_str(r#"<w:pgBorders w:offsetFrom="page">"#);
            for side in ["top", "left", "bottom", "right"] {
                x.push_str(&format!(r#"<w:{side} w:val="single" w:sz="{size}" w:space="24""#));
                if !self.border_color.is_empty() {
                    x.push_str(" w:color=\"");
                    literal(x, &self.border_color)?;
                    x.push('"');
                }
                x.push_str("/>");
            }
            x.push_str("</w:pgBorders>");
        }
        if let Some(l) = &self.line_numbering {
            x.push_str(&format!(
                r#"<w:lnNumType w:start="{}" w:countBy="{}" w:distance="{}""#,
                l.start.saturating_sub(1),
                l.increment.max(1),
                l.distance
            ));
            if !l.restart.is_empty() {
                x.push_str(" w:restart=\"");
                literal(x, &l.restart)?;
                x.push('"');
            }
            x.push_str("/>");
        }
        Ok(())
    }
}
impl Font {
    pub(crate) fn language(&self, x: &mut String) -> io::Result<()> {
        if let Some(s) = &self.shading {
            s.write(x)?;
        }
        if self.lang.is_empty() {
            return Ok(());
        }
        let mut lang = self.lang.replace('_', "-");
        match lang.as_str() {
            "und" => lang = "en-EN".into(),
            "zxx" => {}
            s if s.len() == 2 && s.is_ascii() => {
                lang = format!("{}-{}", s.to_ascii_lowercase(), s.to_ascii_uppercase())
            }
            s if !s.contains('-') => return Err(invalid("invalid language")),
            _ => {}
        }
        x.push_str("<w:lang w:val=\"");
        literal(x, &lang)?;
        if self.rtl {
            x.push_str("\" w:bidi=\"");
            literal(x, &lang)?;
        }
        x.push_str("\"/>");
        Ok(())
    }
}
