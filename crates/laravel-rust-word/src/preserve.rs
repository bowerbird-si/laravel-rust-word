use crate::docx::literal;
use std::io;

pub(crate) fn preserve(x: &mut String, mut text: &str) -> io::Result<()> {
    x.push_str("<w:p>");
    while !text.is_empty() {
        let field = text
            .split_once('{')
            .and_then(|(before, rest)| rest.split_once('}').map(|(code, after)| (before, code, after)));
        let before = field.map_or(text, |v| v.0);
        if !before.is_empty() {
            x.push_str(r#"<w:r><w:t xml:space="preserve">"#);
            literal(x, before)?;
            x.push_str("</w:t></w:r>");
        }
        let Some((_, code, after)) = field else { break };
        x.push_str(r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">"#);
        literal(x, code)?;
        x.push_str(r#"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#);
        text = after;
    }
    x.push_str("</w:p>");
    Ok(())
}
impl crate::Section {
    /// Replace a default, first or even header or footer.
    pub fn set_story(&mut self, footer: bool, variant: &str, body: Vec<crate::Paragraph>) -> io::Result<()> {
        let target = match (footer, variant) {
            (false, "default") => &mut self.header,
            (true, "default") => &mut self.footer,
            (false, "first") => &mut self.first_header,
            (true, "first") => &mut self.first_footer,
            (false, "even") => &mut self.even_header,
            (true, "even") => &mut self.even_footer,
            _ => return Err(crate::docx::invalid("invalid story type")),
        };
        *target = body;
        Ok(())
    }
}
