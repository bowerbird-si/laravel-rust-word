use crate::{
    Frame, Paragraph,
    docx::{invalid, literal, paragraphs},
    link::Story,
};
use std::io;
/// A VML text box containing an ordered story.
#[derive(Clone, Debug, Default)]
pub struct TextBox {
    /// Placement and dimensions.
    pub frame: Frame,
    /// Border colour.
    pub border_color: String,
    /// Fill colour.
    pub background: String,
    /// Border thickness in points.
    pub border_size: Option<u16>,
    /// Insets clockwise from left.
    pub insets: Option<[u32; 4]>,
    /// Ordered paragraphs and tables.
    pub content: Vec<Paragraph>,
}
impl TextBox {
    pub(crate) fn write(&self, x: &mut String, depth: usize, story: &mut Story) -> io::Result<()> {
        if depth >= 30
            || self
                .content
                .iter()
                .any(|p| p.text_box.is_some() || p.chart.is_some())
        {
            return Err(invalid("invalid text box content"));
        }
        crate::picture::start(x);
        x.push_str(r##"<v:shape type="#_x0000_t0202""##);
        if self.background.is_empty() {
            x.push_str(r#" filled="f""#);
        } else {
            x.push_str(" fillcolor=\"");
            literal(x, &self.background)?;
            x.push('"');
        }
        if self.border_color.is_empty() {
            x.push_str(r#" strokecolor="white" stroked="f""#);
        } else {
            x.push_str(" strokecolor=\"");
            literal(x, &self.border_color)?;
            x.push('"');
        }
        x.push_str(" style=\"");
        self.frame.write(x)?;
        x.push_str("<v:stroke");
        if let Some(size) = self.border_size {
            x.push_str(&format!(r#" weight="{size}pt""#));
        }
        x.push_str("/><v:textbox");
        if let Some([l, t, r, b]) = self.insets {
            x.push_str(&format!(r#" inset="{l}, {t}, {r}, {b}""#));
        }
        x.push_str("><w:txbxContent>");
        paragraphs(x, &self.content, 0, depth + 1, story)?;
        x.push_str("</w:txbxContent></v:textbox></v:shape></w:pict></w:r>");
        Ok(())
    }
}
