use crate::docx::{MAX, invalid, literal, prop};
use std::io;
/// Direct paragraph indentation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Indentation {
    /// Left indent in twips.
    pub left: i32,
    /// Right indent in twips.
    pub right: i32,
    /// Additional first line inset.
    pub first_line: i32,
    /// Hanging indent.
    pub hanging: i32,
    /// First line in hundredths of a character.
    pub first_line_chars: i32,
}
/// Ordered tab stop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabStop {
    /// Tab type.
    pub kind: String,
    /// Leader style.
    pub leader: String,
    /// Position in twips.
    pub position: i32,
}
/// Direct paragraph properties. Omitted distances inherit the enclosing style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphFormat {
    /// Horizontal alignment.
    pub alignment: String,
    /// Vertical glyph alignment.
    pub text_alignment: String,
    /// Keep this paragraph with the following one.
    pub keep_next: bool,
    /// Prevent page breaks inside the paragraph.
    pub keep_lines: bool,
    /// Start a new page.
    pub page_break_before: bool,
    /// Override orphan and widow prevention.
    pub widow_control: Option<bool>,
    /// Collapse spacing between similar paragraphs.
    pub contextual_spacing: bool,
    /// Skip automatic hyphenation.
    pub suppress_auto_hyphens: bool,
    /// Bidirectional layout.
    pub bidi: bool,
    /// Space before in twips.
    pub before: Option<i32>,
    /// Space after in twips.
    pub after: Option<i32>,
    /// Additional line spacing.
    pub spacing: Option<i32>,
    /// Line height multiplier.
    pub line_height: Option<f64>,
    /// Auto, exact or atLeast.
    pub line_rule: String,
    /// Optional indentation.
    pub indentation: Option<Indentation>,
    /// Ordered tab stops.
    pub tabs: Vec<TabStop>,
    /// Background fill colour.
    pub fill: String,
    /// Bottom border in eighths of a point.
    pub border_bottom_size: u16,
    /// Optional six-digit bottom border colour.
    pub border_bottom_color: String,
}
impl ParagraphFormat {
    pub(crate) fn write(&self, x: &mut String, list: Option<(usize, u8)>) -> io::Result<()> {
        for (tag, on) in [
            ("keepNext", self.keep_next),
            ("keepLines", self.keep_lines),
            ("pageBreakBefore", self.page_break_before),
        ] {
            if on {
                prop(x, tag, Some("1"))?;
            }
        }
        if self.widow_control == Some(false) {
            prop(x, "widowControl", Some("0"))?;
        }
        if let Some((id, level)) = list {
            x.push_str(&format!(
                r#"<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{id}"/></w:numPr>"#
            ));
        }
        if self.border_bottom_size != 0 {
            x.push_str("<w:pBdr><w:bottom");
            if crate::html::rgb(&self.border_bottom_color) {
                x.push_str(&format!(r#" w:color="{}""#, self.border_bottom_color));
            }
            x.push_str(&format!(
                r#" w:val="single" w:sz="{}"/></w:pBdr>"#,
                self.border_bottom_size
            ));
        }
        if !self.fill.is_empty() {
            x.push_str(r#"<w:shd w:val="clear" w:fill=""#);
            literal(x, &self.fill)?;
            x.push_str(r#""/>"#);
        }
        if !self.tabs.is_empty() {
            x.push_str("<w:tabs>");
            for t in &self.tabs {
                if x.len() > MAX {
                    return Err(invalid("tab output limit"));
                }
                x.push_str(r#"<w:tab w:val=""#);
                literal(x, &t.kind)?;
                x.push_str(r#"" w:leader=""#);
                literal(x, &t.leader)?;
                x.push_str(&format!(r#"" w:pos="{}"/>"#, t.position));
            }
            x.push_str("</w:tabs>");
        }
        if self.suppress_auto_hyphens {
            x.push_str("<w:suppressAutoHyphens/>");
        }
        if self.bidi {
            x.push_str("<w:bidi/>");
        }
        if self.before.is_some()
            || self.after.is_some()
            || self.spacing.is_some()
            || self.line_height.is_some()
            || !self.line_rule.is_empty()
        {
            x.push_str("<w:spacing");
            for (tag, n) in [("before", self.before), ("after", self.after)] {
                if let Some(v) = n {
                    x.push_str(&format!(r#" w:{tag}="{v}""#));
                }
            }
            if let Some(h) = self.line_height {
                if !h.is_finite() || h <= 0. || h > 1_000_000. {
                    return Err(invalid("invalid line height"));
                }
                x.push_str(&format!(r#" w:line="{}" w:lineRule="auto""#, (240. * h).round()));
            } else if let Some(n) = self.spacing {
                let (line, rule) = match self.line_rule.as_str() {
                    r @ ("exact" | "atLeast") => (i64::from(n), r),
                    _ => (240 + i64::from(n), "auto"),
                };
                x.push_str(&format!(r#" w:line="{line}" w:lineRule="{rule}""#));
            }
            x.push_str("/>");
        }
        if let Some(v) = &self.indentation {
            x.push_str(&format!(
                r#"<w:ind w:left="{}" w:right="{}" w:firstLine="{}" w:hanging="{}""#,
                v.left, v.right, v.first_line, v.hanging
            ));
            if v.first_line_chars != 0 {
                x.push_str(&format!(r#" w:firstLineChars="{}""#, v.first_line_chars));
            }
            x.push_str("/>");
        }
        if self.contextual_spacing {
            x.push_str("<w:contextualSpacing/>");
        }
        match self.alignment.as_str() {
            a @ ("start" | "end" | "left" | "right" | "center" | "both" | "distribute" | "numTab"
            | "lowKashida" | "mediumKashida" | "highKashida" | "thaiDistribute") => prop(x, "jc", Some(a))?,
            "justify" => prop(x, "jc", Some("both"))?,
            _ => {}
        }
        if matches!(
            self.text_alignment.as_str(),
            "auto" | "top" | "center" | "baseline" | "bottom"
        ) {
            prop(x, "textAlignment", Some(&self.text_alignment))?;
        }
        Ok(())
    }
}
