use crate::docx::{invalid, literal};
use std::io;
/// A trusted Word field. The writer emits cached text without evaluating instructions.
#[derive(Clone, Debug, Default)]
pub struct Instruction {
    /// Field type.
    pub kind: String,
    /// Text or cached result.
    pub text: String,
    /// Case or numbering format.
    pub format: String,
    /// Number picture.
    pub number_format: String,
    /// Date pattern.
    pub date_format: String,
    /// Bookmark for REF.
    pub name: String,
    /// Style name for STYLEREF.
    pub style: String,
    /// Name of the macro for MACROBUTTON.
    pub macro_name: String,
    /// Ordered field switches.
    pub options: Vec<String>,
}
impl Instruction {
    pub(crate) fn code(&self) -> io::Result<String> {
        let k = self.kind.as_str();
        let mut parts = vec![self.kind.clone()];
        let quote = |s: &str| format!("\"{}\"", s.replace('"', r#"\""#));
        if !self.text.is_empty() && !matches!(k, "REF" | "MACROBUTTON") {
            parts.push(quote(&self.text));
        }
        if !self.format.is_empty() && !matches!(k, "PAGE" | "NUMPAGES" | "FILENAME")
            || !self.number_format.is_empty() && k != "NUMPAGES"
            || !self.date_format.is_empty() && k != "DATE"
            || !self.name.is_empty() && k != "REF"
            || !self.style.is_empty() && k != "STYLEREF"
            || !self.macro_name.is_empty() && k != "MACROBUTTON"
        {
            return Err(invalid("invalid instruction"));
        }
        match k {
            "PAGE" | "NUMPAGES" | "FILENAME" => {
                if !self.format.is_empty() {
                    parts.extend([r"\*".into(), self.format.clone()]);
                }
                if !self.number_format.is_empty() {
                    parts.extend([r"\#".into(), self.number_format.clone()]);
                }
            }
            "DATE" => {
                if !self.date_format.is_empty() {
                    parts.extend([r"\@".into(), quote(&self.date_format)]);
                }
            }
            "XE" | "INDEX" => {}
            "STYLEREF" => parts.push(quote(&self.style)),
            "MACROBUTTON" => parts.extend([self.macro_name.clone(), self.text.clone()]),
            "REF" => parts.push(self.name.clone()),
            _ => return Err(invalid("invalid instruction")),
        }
        for opt in &self.options {
            let code = match opt.as_str() {
                "PreserveFormat" => r"\* MERGEFORMAT",
                "CreateHyperLink" | "LunarCalendar" => r"\h",
                "SakaEraCalendar" => r"\s",
                "LastUsedFormat" => r"\l",
                "Bold" => r"\b",
                "Italic" => r"\i",
                "Path" => r"\p",
                _ => return Err(invalid("invalid instruction")),
            };
            parts.push(code.into());
        }
        Ok(format!(" {} ", parts.join(" ")))
    }
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        x.push_str(
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">"#,
        );
        literal(x, &self.code()?)?;
        x.push_str("</w:instrText></w:r>");
        if self.kind != "MACROBUTTON" {
            x.push_str(r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:rPr><w:noProof/></w:rPr><w:t xml:space="preserve">"#);
            literal(x, if self.text.is_empty() { "1" } else { &self.text })?;
            x.push_str("</w:t></w:r>");
        }
        x.push_str(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#);
        Ok(())
    }
}
