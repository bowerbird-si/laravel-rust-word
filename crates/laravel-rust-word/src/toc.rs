use crate::{
    Font,
    docx::{MAX, font, invalid, literal},
};
use std::io;
/// A table of contents populated at serialization time from the document's headings.
#[derive(Clone, Debug, Default)]
pub struct Toc {
    /// Entry font.
    pub font: Font,
    /// First included heading depth. Defaults to one.
    pub min: u8,
    /// Last included depth. None defaults to nine, zero removes the cap.
    pub max: Option<u8>,
    /// Right tab position in twips. Zero selects 9062.
    pub tab_pos: u16,
    /// Indentation per level in twips. Zero selects 200.
    pub indent: u16,
    /// Tab leader, defaults to dot.
    pub tab_leader: String,
}
pub(crate) struct Heading {
    pub depth: u8,
    pub text: String,
    pub page: u32,
}
impl Toc {
    pub(crate) fn write(&self, x: &mut String, headings: &[Heading]) -> io::Result<()> {
        let min = self.min.max(1);
        let max = self.max.unwrap_or(9);
        let pos = if self.tab_pos == 0 { 9062 } else { self.tab_pos };
        let step = if self.indent == 0 { 200 } else { self.indent };
        let leader = match self.tab_leader.as_str() {
            "" => "dot",
            s @ ("none" | "dot" | "hyphen" | "underscore" | "heavy" | "middleDot") => s,
            _ => return Err(invalid("invalid tab leader")),
        };
        let mut first = true;
        for (index, h) in headings.iter().enumerate() {
            if h.depth < min || max > 0 && h.depth > max {
                continue;
            }
            if x.len() > MAX {
                return Err(invalid("contents limit"));
            }
            x.push_str(&format!(
                r#"<w:p><w:pPr><w:tabs><w:tab w:leader="{leader}" w:pos="{pos}" w:val="right"/></w:tabs>"#
            ));
            if h.depth > 1 {
                x.push_str(&format!(
                    r#"<w:ind w:left="{}"/>"#,
                    u32::from(h.depth - 1) * u32::from(step)
                ));
            }
            x.push_str("</w:pPr>");
            if first {
                x.push_str(&format!(r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>TOC \o {min}-{max} \h \z \u</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#));
                first = false;
            }
            x.push_str(&format!(
                r#"<w:hyperlink w:anchor="_Toc{index}" w:history="1"><w:r>"#
            ));
            font(x, &self.font)?;
            x.push_str(r#"<w:t xml:space="preserve">"#);
            literal(x, &h.text)?;
            x.push_str(&format!(r#"</w:t></w:r><w:r><w:tab/></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGEREF {index} \h</w:instrText></w:r>"#));
            if h.page != 0 {
                x.push_str(&format!(
                    r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>{}</w:t></w:r>"#,
                    h.page
                ));
            }
            x.push_str(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:hyperlink></w:p>"#);
        }
        if !first {
            x.push_str(r#"<w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#);
        }
        Ok(())
    }
}
