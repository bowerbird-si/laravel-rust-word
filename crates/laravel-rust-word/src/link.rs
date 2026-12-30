use crate::{
    Paragraph, Run,
    docx::{invalid, literal},
    parts::RELNS,
};
use std::io;
/// A web address or a bookmark in this document.
#[derive(Clone, Debug)]
pub struct Link {
    /// Target supplied by the application.
    pub target: String,
    /// Interpret the target as a bookmark.
    pub internal: bool,
}
impl Paragraph {
    /// Add a hyperlink, preserving the supplied display text.
    pub fn link(&mut self, target: &str, display: &str, internal: bool) -> &mut Self {
        self.runs.push(Run {
            html_link: false,
            note: None,
            comment: None,
            revision: None,
            text: display.into(),
            font: Box::default(),
            line_break: false,
            link: Some(Box::new(Link {
                target: target.into(),
                internal,
            })),
        });
        self
    }
}
impl Link {
    pub(crate) fn destination(&self) -> io::Result<String> {
        if self.target.is_empty() || self.target.contains(['"', '\n', '\r', '\t', '\\', '\0']) {
            return Err(invalid("invalid link"));
        }
        if self.target == "#" {
            return Ok("#".into());
        }
        if self.internal {
            return Ok(format!("#{}", self.target));
        }
        if let Some((scheme, rest)) = self.target.split_once(':')
            && !rest.is_empty()
            && (scheme.eq_ignore_ascii_case("mailto") || scheme.eq_ignore_ascii_case("tel"))
        {
            return Ok(self.target.clone());
        }
        if let Some((scheme, rest)) = self.target.split_once("://")
            && (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            && !rest.is_empty()
            && !rest.starts_with('/')
        {
            return Ok(self.target.clone());
        }
        Err(invalid("unsupported link"))
    }
}
#[derive(Default)]
pub(crate) struct Story {
    pub run_index: usize,
    pub comment_ends: std::collections::HashMap<usize, Vec<usize>>,
    pub headings: Vec<crate::toc::Heading>,
    pub annotations: Option<Box<crate::notes::Annotations>>,
    pub mark_id: usize,
    pub titles: std::collections::BTreeMap<u8, String>,
    pub rtl: bool,
    pub lists: crate::numbering::Lists,
    pub media: crate::picture::Media,
    pub bookmark: usize,
    pub title_index: usize,
    pub rels: String,
    count: usize,
}
impl Story {
    pub fn new(rtl: bool) -> Self {
        Self {
            rtl,
            ..Self::default()
        }
    }

    pub fn hyperlink(&mut self, x: &mut String, link: &Link) -> io::Result<()> {
        let dest = link.destination()?;
        if link.internal {
            x.push_str(r#"<w:hyperlink w:anchor=""#);
            literal(x, &link.target)?;
            x.push_str(r#"" w:history="1">"#);
        } else {
            self.count += 1;
            if self.count > 100_000 {
                return Err(invalid("link limit"));
            }
            let id = self.count;
            self.rels.push_str(&format!(
                r#"<Relationship Id="link{id}" Type="{RELNS}/hyperlink" TargetMode="External" Target=""#
            ));
            literal(&mut self.rels, &dest)?;
            self.rels.push_str(r#""/>"#);
            x.push_str(&format!(
                r#"<w:hyperlink xmlns:r="{RELNS}" r:id="link{id}" w:history="1">"#
            ));
        }
        Ok(())
    }
}
