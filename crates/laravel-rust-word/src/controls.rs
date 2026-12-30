use crate::docx::{invalid, literal, prop};
use std::io;
/// A legacy input, checkbox or dropdown, as in FORMTEXT.
#[derive(Clone, Debug, Default)]
pub struct FormField {
    /// textinput (the default), checkbox or dropdown.
    pub kind: String,
    /// Machine name.
    pub name: String,
    /// Initial text, boolean or zero-based choice index.
    pub default: String,
    /// Current value. Empty uses the default.
    pub value: String,
    /// Labels in index order.
    pub entries: Vec<String>,
    /// Compact checkbox followed by a label in the paragraph's runs.
    pub labelled: bool,
}
/// Structured document tag with a displayed value.
#[derive(Clone, Debug, Default)]
pub struct Control {
    /// plainText, comboBox (the default), dropDownList or date.
    pub kind: String,
    /// Display name.
    pub alias: String,
    /// Machine name.
    pub tag: String,
    /// Displayed text.
    pub value: String,
    /// Stored key and visible label in presentation order.
    pub choices: Vec<(String, String)>,
}
/// Base text and phonetic reading.
#[derive(Clone, Debug, Default)]
pub struct Ruby {
    /// Text to annotate.
    pub base: String,
    /// Pronunciation.
    pub annotation: String,
    /// Defaults to distributeSpace.
    pub alignment: String,
    /// Language code, defaults to ja-JP.
    pub language: String,
    /// Annotation size in half-points.
    pub size: u16,
    /// Distance above base in half-points.
    pub raise: u16,
    /// Base size in half-points.
    pub base_size: u16,
}
/// An insertion or deletion of a run.
#[derive(Clone, Debug, Default)]
pub struct Revision {
    /// Editor's name.
    pub author: String,
    /// Optional ISO timestamp.
    pub date: Option<String>,
    /// Treat this edit as a deletion.
    pub deleted: bool,
}
impl Revision {
    pub(crate) fn begin(&self, x: &mut String, id: &mut usize) -> io::Result<&'static str> {
        *id += 1;
        let tag = if self.deleted { "del" } else { "ins" };
        x.push_str(&format!(r#"<w:{tag} w:id="{id}" w:author=""#));
        literal(x, &self.author)?;
        if let Some(date) = &self.date {
            x.push_str(r#"" w:date=""#);
            literal(x, date)?;
        }
        x.push_str("\">");
        Ok(tag)
    }
}
impl Ruby {
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        let align = match self.alignment.as_str() {
            "" => "distributeSpace",
            a @ ("center" | "distributeSpace" | "distributeLetter" | "left" | "right" | "rightVertical") => a,
            _ => return Err(invalid("invalid ruby alignment")),
        };
        x.push_str("<w:p><w:r><w:ruby><w:rubyPr>");
        prop(x, "rubyAlign", Some(align))?;
        for (tag, n, d) in [
            ("hps", self.size, 12),
            ("hpsRaise", self.raise, 22),
            ("hpsBaseText", self.base_size, 24),
        ] {
            prop(x, tag, Some(&if n == 0 { d } else { n }.to_string()))?;
        }
        prop(
            x,
            "lid",
            Some(if self.language.is_empty() {
                "ja-JP"
            } else {
                &self.language
            }),
        )?;
        x.push_str("</w:rubyPr><w:rt><w:r><w:rPr/><w:t>");
        literal(x, &self.annotation)?;
        x.push_str("</w:t></w:r></w:rt><w:rubyBase><w:r><w:rPr/><w:t>");
        literal(x, &self.base)?;
        x.push_str("</w:t></w:r></w:rubyBase></w:ruby></w:r></w:p>");
        Ok(())
    }
}
impl Control {
    pub(crate) fn write(&self, x: &mut String, id: &mut usize) -> io::Result<()> {
        *id += 1;
        x.push_str("<w:sdt><w:sdtPr>");
        prop(
            x,
            "alias",
            (!self.alias.is_empty()).then_some(self.alias.as_str()),
        )?;
        prop(x, "tag", (!self.tag.is_empty()).then_some(self.tag.as_str()))?;
        prop(x, "id", Some(&id.to_string()))?;
        prop(x, "lock", Some("sdtLocked"))?;
        let kind = if self.kind.is_empty() {
            "comboBox"
        } else {
            &self.kind
        };
        match kind{
 "plainText"=>x.push_str("<w:text/>"),
 "date"=>x.push_str(r#"<w:date><w:dateFormat w:val="d/M/yyyy"/><w:lid w:val="en-US"/><w:storeMappedDataAs w:val="dateTime"/><w:calendar w:val="gregorian"/></w:date>"#),
 "comboBox"|"dropDownList"=>{
 x.push_str(&format!("<w:{kind}>"));
 for (key,label) in &self.choices{x.push_str(r#"<w:listItem w:displayText=""#);literal(x,label)?;x.push_str(r#"" w:value=""#);literal(x,key)?;x.push_str("\"/>");}
 x.push_str(&format!("</w:{kind}>"));
 }
 _=>return Err(invalid("invalid control"))
 }
        x.push_str(r#"</w:sdtPr><w:sdtContent><w:r><w:t xml:space="preserve">"#);
        literal(x, &self.value)?;
        x.push_str("</w:t></w:r></w:sdtContent></w:sdt>");
        Ok(())
    }
}
impl FormField {
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        x.push_str(r#"<w:r><w:fldChar w:fldCharType="begin"><w:ffData>"#);
        let pr = if self.labelled {
            ""
        } else {
            prop(x, "enabled", Some("1"))?;
            "<w:rPr/>"
        };
        prop(x, "name", (!self.name.is_empty()).then_some(self.name.as_str()))?;
        prop(x, "calcOnExit", Some("0"))?;
        let value = if self.value.is_empty() {
            &self.default
        } else {
            &self.value
        };
        let instruction = match self.kind.as_str() {
            "" | "textinput" => {
                x.push_str("<w:textInput>");
                prop(
                    x,
                    "default",
                    (!self.default.is_empty()).then_some(self.default.as_str()),
                )?;
                x.push_str("</w:textInput>");
                "FORMTEXT"
            }
            "checkbox" => {
                x.push_str("<w:checkBox><w:sizeAuto/>");
                let flag = |s: &str| if matches!(s, "" | "0" | "false") { "0" } else { "1" };
                prop(x, "default", Some(flag(&self.default)))?;
                if !self.labelled {
                    prop(x, "checked", Some(flag(value)))?;
                }
                x.push_str("</w:checkBox>");
                if self.labelled {
                    " FORMCHECKBOX "
                } else {
                    "FORMCHECKBOX"
                }
            }
            "dropdown" => {
                x.push_str("<w:ddList>");
                for (name, s) in [("result", value), ("default", &self.default)] {
                    if !s.is_empty() {
                        if !s.parse::<usize>().is_ok_and(|n| n < self.entries.len()) {
                            return Err(invalid("invalid choice index"));
                        }
                        prop(x, name, Some(s))?;
                    }
                }
                for entry in &self.entries {
                    prop(x, "listEntry", Some(entry))?;
                }
                x.push_str("</w:ddList>");
                "FORMDROPDOWN"
            }
            _ => return Err(invalid("invalid control")),
        };
        x.push_str(&format!(r#"</w:ffData></w:fldChar></w:r><w:r>{pr}<w:instrText xml:space="preserve">{instruction}</w:instrText></w:r><w:r>{pr}<w:fldChar w:fldCharType="separate"/></w:r>"#));
        if !self.labelled {
            x.push_str(r#"<w:r><w:rPr/><w:t xml:space="preserve">"#);
            literal(x, value)?;
            x.push_str("</w:t></w:r>");
        }
        x.push_str(&format!(r#"<w:r>{pr}<w:fldChar w:fldCharType="end"/></w:r>"#));
        Ok(())
    }
}
