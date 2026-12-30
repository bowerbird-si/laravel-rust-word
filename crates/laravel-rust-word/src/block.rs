use crate::{
    Paragraph, Run, Section,
    docx::{MAX, invalid, literal},
};
use std::io;
/// Simple Word fields. Values are cached, never evaluated by the writer.
#[derive(Clone, Copy, Debug)]
pub enum Field {
    /// Current page.
    Page,
    /// Total pages.
    Pages,
    /// Document date.
    Date,
    /// File name.
    Filename,
}
impl Section {
    /// Append a heading. Depth zero denotes a document title.
    pub fn title(&mut self, text: &str, depth: u8) -> &mut Paragraph {
        let p = self.text(text);
        p.heading = Some(depth);
        p
    }
    /// Insert a simple Word field, e.g. `section.field(Field::Page)`.
    pub fn field(&mut self, field: Field) {
        self.paragraph().field = Some(field);
    }
    /// Start a new page in the same section.
    pub fn page_break(&mut self) {
        self.paragraph().page_break = true;
    }
    /// Append a blank paragraph.
    pub fn text_break(&mut self) {
        self.paragraph().text_break = true;
    }
}
impl Paragraph {
    /// Insert a soft break between text runs.
    pub fn line_break(&mut self) -> &mut Self {
        self.runs.push(Run {
            html_link: false,
            note: None,
            comment: None,
            revision: None,
            link: None,
            text: "\n".into(),
            font: Box::default(),
            line_break: true,
        });
        self
    }
    pub(crate) fn block(
        &self,
        x: &mut String,
        bookmark: &mut usize,
        title_index: &mut usize,
        titles: &std::collections::BTreeMap<u8, String>,
    ) -> io::Result<bool> {
        if let Some(field) = &self.instruction {
            field.write(x)?;
        } else if !self.bookmark.is_empty() {
            x.push_str(&format!(r#"<w:bookmarkStart w:id="{bookmark}" w:name=""#));
            literal(x, &self.bookmark)?;
            x.push_str(&format!(r#""/><w:bookmarkEnd w:id="{bookmark}"/>"#));
            *bookmark += 1;
        } else if self.page_break {
            x.push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#);
        } else if self.text_break {
            x.push_str("<w:p/>");
        } else if let Some(field) = self.field {
            let kind = match field {
                Field::Page => "PAGE",
                Field::Pages => "NUMPAGES",
                Field::Date => "DATE",
                Field::Filename => "FILENAME",
            };
            x.push_str(&format!(r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {kind} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:rPr><w:noProof/></w:rPr><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#));
        } else if let Some(depth) = self
            .heading
            .filter(|_| self.style.is_none() && !self.runs.iter().any(|r| r.note.is_some()))
        {
            x.push_str("<w:p>");
            if let Some(name) = titles.get(&depth) {
                x.push_str("<w:pPr>");
                crate::docx::prop(x, "pStyle", Some(name))?;
                x.push_str("</w:pPr>");
            }
            if depth != 0 {
                x.push_str(&format!(
                    r#"<w:bookmarkStart w:id="{bookmark}" w:name="_Toc{title_index}"/>"#
                ));
            }
            for run in &self.runs {
                if x.len() > MAX {
                    return Err(invalid("heading limit"));
                }
                x.push_str(r#"<w:r><w:t xml:space="preserve">"#);
                literal(x, &run.text)?;
                x.push_str("</w:t></w:r>");
            }
            if depth != 0 {
                x.push_str(&format!(r#"<w:bookmarkEnd w:id="{bookmark}"/>"#));
                *bookmark += 1;
            }
            *title_index += 1;
            x.push_str("</w:p>");
        } else {
            return Ok(false);
        }
        Ok(true)
    }
}
