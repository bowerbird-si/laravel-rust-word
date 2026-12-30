use crate::{Font, Paragraph, Template, docx::invalid, template::parse};
use std::borrow::Cow;
use std::io;
/// Interpret text at the point of insertion, before conversion to the output format.
#[derive(Clone, Copy, Debug, Default)]
pub enum TextEncoding {
    /// Escape ordinary text at serialization time.
    #[default]
    Literal,
    /// Accept XML character references supplied by the application.
    PreEscapedXml,
}
impl TextEncoding {
    fn decode(self, text: &str) -> io::Result<Cow<'_, str>> {
        if matches!(self, Self::Literal) {
            return Ok(Cow::Borrowed(text));
        }
        if text.len() > 32 << 20 || text.contains('<') {
            return Err(invalid("expected escaped XML text"));
        }
        let wrapped = format!("<text>{text}</text>");
        let doc = parse(wrapped.as_bytes())?;
        Ok(Cow::Owned(doc.root_element().text().unwrap_or_default().into()))
    }
}
impl Paragraph {
    /// Append literal or pre-escaped text. This method never accepts XML elements.
    pub fn push_encoded(&mut self, text: &str, font: Font, mode: TextEncoding) -> io::Result<&mut Self> {
        Ok(self.push(&mode.decode(text)?, font))
    }
}
impl Template {
    /// Select escaping per substitution. Use `TextEncoding::Literal` for user input.
    pub fn set_encoded_value(
        &mut self,
        name: &str,
        text: &str,
        limit: i64,
        mode: TextEncoding,
    ) -> io::Result<()> {
        self.set_value(name, &mode.decode(text)?, limit)
    }
}
