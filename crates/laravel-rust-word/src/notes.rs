use crate::{
    Run,
    docx::{MAX, Parts, invalid, literal, prop},
    link::Story,
    parts::*,
};
use std::io;
/// Inline reference to an editable story.
#[derive(Clone, Debug, Default)]
pub struct Note {
    /// Endnote instead of a footnote.
    pub endnote: bool,
    /// Note content. Nesting notes is invalid.
    pub runs: Vec<Run>,
    /// Optional paragraph style.
    pub style: Option<String>,
}
impl Note {
    // The DOCX writer supplies its own space after the reference mark.
    pub(crate) fn content(&self) -> &[Run] {
        if self.runs.first().is_some_and(|r| r.text == " ") {
            &self.runs[1..]
        } else {
            &self.runs
        }
    }
}
/// Comment on a range of runs.
#[derive(Clone, Debug, Default)]
pub struct Comment {
    /// Display name.
    pub author: String,
    /// Author initials.
    pub initials: String,
    /// ISO date and time.
    pub date: Option<String>,
    /// Number of runs from this one, default one.
    pub span: usize,
    /// Comment text and formatting.
    pub runs: Vec<Run>,
}
/// Section-local footnote or endnote numbering.
#[derive(Clone, Debug, Default)]
pub struct NoteNumbering {
    /// pageBottom, beneathText, docEnd or sectEnd.
    pub position: String,
    /// Word number format.
    pub format: Option<String>,
    /// First number.
    pub start: Option<u16>,
    /// continuous, eachSect or eachPage.
    pub restart: Option<String>,
}
impl NoteNumbering {
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        let kind = match self.position.as_str() {
            "docEnd" | "sectEnd" => "endnote",
            "" | "pageBottom" | "beneathText" => "footnote",
            _ => return Err(invalid("invalid note position")),
        };
        x.push_str(&format!("<w:{kind}Pr>"));
        prop(
            x,
            "pos",
            (!self.position.is_empty()).then_some(self.position.as_str()),
        )?;
        prop(x, "numFmt", self.format.as_deref())?;
        prop(x, "numStart", self.start.map(|n| n.to_string()).as_deref())?;
        prop(x, "numRestart", self.restart.as_deref())?;
        x.push_str(&format!("</w:{kind}Pr>"));
        Ok(())
    }
}
#[derive(Default)]
pub(crate) struct Annotations {
    foot: Part,
    end: Part,
    comments: Part,
}
#[derive(Default)]
struct Part {
    body: String,
    story: Story,
    count: usize,
}
impl Part {
    fn start(&mut self, kind: &str) -> io::Result<usize> {
        if self.body.len() > MAX {
            return Err(invalid("annotation size"));
        }
        let i = self.count;
        self.count += 1;
        if i == 0 {
            self.body.push_str(&format!(r#"<w:{kind}s xmlns:w="{WORDNS}">"#));
            if kind != "comment" {
                for (id, k) in [(-1, "separator"), (0, "continuationSeparator")] {
                    self.body.push_str(&format!(
                        r#"<w:{kind} w:id="{id}" w:type="{k}"><w:p><w:r><w:{k}/></w:r></w:p></w:{kind}>"#
                    ));
                }
            }
        }
        Ok(i)
    }
}
impl Annotations {
    pub(crate) fn write(self, parts: &mut Parts, rels: &mut String, types: &mut String) {
        for (role, mut part) in [
            ("footnotes", self.foot),
            ("endnotes", self.end),
            ("comments", self.comments),
        ] {
            if part.count == 0 {
                continue;
            }
            part.body.push_str(&format!("</w:{role}>"));
            parts.insert(format!("word/{role}.xml"), part.body.into_bytes());
            if !part.story.rels.is_empty() {
                parts.insert(
                    format!("word/_rels/{role}.xml.rels"),
                    format!("{RELSSTART}{}</Relationships>", part.story.rels).into_bytes(),
                );
            }
            rels.push_str(&format!(
                r#"<Relationship Id="{role}" Type="{RELNS}/{role}" Target="{role}.xml"/>"#
            ));
            types.push_str(&format!(
                r#"<Override PartName="/word/{role}.xml" ContentType="{CONTENTTYPE}{role}+xml"/>"#
            ));
        }
    }
}
impl Story {
    pub(crate) fn runs(&mut self, x: &mut String, runs: &[Run]) -> io::Result<()> {
        for r in runs {
            let index = self.run_index;
            self.run_index += 1;
            if let Some(c) = &r.comment {
                if c.span > 1_000_000 {
                    return Err(invalid("invalid comment range"));
                }
                let part = &mut self
                    .annotations
                    .as_mut()
                    .ok_or_else(|| invalid("comment outside body"))?
                    .comments;
                let id = part.start("comment")?;
                self.comment_ends
                    .entry(index + c.span.max(1) - 1)
                    .or_default()
                    .push(id);
                x.push_str(&format!(r#"<w:commentRangeStart w:id="{id}"/>"#));
                let y = &mut part.body;
                y.push_str(&format!(r#"<w:comment w:id="{id}" w:author=""#));
                literal(y, &c.author)?;
                y.push_str(r#"" w:initials=""#);
                literal(y, &c.initials)?;
                if let Some(date) = &c.date {
                    y.push_str(r#"" w:date=""#);
                    literal(y, date)?;
                }
                y.push_str(r#""><w:p><w:pPr/>"#);
                part.story.runs(y, &c.runs)?;
                y.push_str("</w:p></w:comment>");
            }
            if let Some(n) = &r.note {
                let a = self
                    .annotations
                    .as_mut()
                    .ok_or_else(|| invalid("note outside body"))?;
                let (kind, style, part) = if n.endnote {
                    ("endnote", "Endnote", &mut a.end)
                } else {
                    ("footnote", "Footnote", &mut a.foot)
                };
                let id = part.start(kind)? + 1;
                x.push_str(&format!(r#"<w:r><w:rPr><w:rStyle w:val="{style}Reference"/></w:rPr><w:{kind}Reference w:id="{id}"/></w:r>"#));
                let y = &mut part.body;
                y.push_str(&format!(r#"<w:{kind} w:id="{id}"><w:p>"#));
                if let Some(p) = &n.style {
                    y.push_str("<w:pPr>");
                    prop(y, "pStyle", Some(p))?;
                    y.push_str("</w:pPr>");
                }
                y.push_str(&format!(r#"<w:r><w:rPr><w:rStyle w:val="{style}Reference"/></w:rPr><w:{kind}Ref/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r>"#));

                part.story.runs(y, n.content())?;
                y.push_str(&format!("</w:p></w:{kind}>"));
            } else {
                crate::docx::run(x, r, self)?;
            }
            for id in self.comment_ends.remove(&index).into_iter().flatten() {
                x.push_str(&format!(
                    r#"<w:commentRangeEnd w:id="{id}"/><w:r><w:commentReference w:id="{id}"/></w:r>"#
                ));
            }
        }
        Ok(())
    }
}
