use crate::docx::{invalid, literal, prop};
use std::io;
/// Direct table layout.
#[derive(Clone, Debug, Default)]
pub struct TableFormat {
    /// Named table style.
    pub name: String,
    /// Unit for width, auto by default.
    pub unit: String,
    /// Width in the selected unit.
    pub width: u32,
    /// Autofit or fixed.
    pub layout: String,
    /// Horizontal alignment.
    pub alignment: String,
    /// Fill colour.
    pub background: String,
    /// Border colour.
    pub border_color: String,
    /// Reverse visual order.
    pub bidi_visual: bool,
    /// Default cell inset in twips.
    pub cell_margin: Option<u32>,
    /// Between-cell space in twips.
    pub cell_spacing: Option<u32>,
    /// Inside horizontal rule width.
    pub inside_h: Option<u16>,
    /// Value and unit.
    pub indent: Option<(i32, String)>,
    /// Floating table options.
    pub position: Option<TablePosition>,
}
/// Floating table placement relative to page, margin or text.
#[derive(Clone, Debug, Default)]
pub struct TablePosition {
    /// Horizontal origin.
    pub horizontal: String,
    /// Vertical origin.
    pub vertical: String,
    /// Horizontal offset in twips.
    pub x: Option<i32>,
    /// Vertical offset in twips.
    pub y: Option<i32>,
}
/// Height and pagination of a row.
#[derive(Clone, Debug, Default)]
pub struct RowFormat {
    /// Minimum height in twips.
    pub height: Option<u32>,
    /// Use an exact height.
    pub exact: bool,
    /// Repeat as a header on each page.
    pub header: bool,
    /// Keep the row together.
    pub cant_split: bool,
}
/// Pattern and colours for shading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shading {
    /// Pattern name, clear by default.
    pub pattern: String,
    /// Background colour.
    pub fill: String,
    /// Foreground colour.
    pub color: String,
}
/// Direct cell formatting. Arrays use top, left, bottom, right order.
#[derive(Clone, Debug, Default)]
pub struct CellFormat {
    /// Vertical alignment.
    pub vertical: String,
    /// Text direction.
    pub direction: String,
    /// Prevent text wrapping by default.
    pub no_wrap: Option<bool>,
    /// Background and pattern.
    pub shading: Option<Shading>,
    /// Insets in twips.
    pub padding: [Option<u32>; 4],
    /// Border widths and colours.
    pub borders: [Option<(u16, String)>; 4],
}
fn attr(x: &mut String, k: &str, v: &str) -> io::Result<()> {
    if !v.is_empty() {
        x.push_str(&format!(" w:{k}=\""));
        literal(x, v)?;
        x.push('"');
    }
    Ok(())
}
fn edge(x: &mut String, k: &str, n: u16, color: &str) -> io::Result<()> {
    x.push_str(&format!(r#"<w:{k} w:val="single" w:sz="{n}""#));
    attr(x, "color", color)?;
    x.push_str("/>");
    Ok(())
}
impl Shading {
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        let pattern = match self.pattern.as_str() {
            "" => "clear",
            p @ ("clear" | "solid" | "horzStripe" | "vertStripe" | "diagStripe" | "horzCross"
            | "diagCross") => p,
            _ => return Err(invalid("invalid shading pattern")),
        };
        x.push_str(&format!(r#"<w:shd w:val="{pattern}""#));
        attr(x, "fill", &self.fill)?;
        attr(x, "color", &self.color)?;
        x.push_str("/>");
        Ok(())
    }
}
impl TableFormat {
    pub(crate) fn write(&self, x: &mut String, border: Option<u16>) -> io::Result<()> {
        x.push_str("<w:tblPr>");
        prop(
            x,
            "tblStyle",
            (!self.name.is_empty()).then_some(self.name.as_str()),
        )?;
        if let Some(p) = &self.position {
            x.push_str("<w:tblpPr");
            attr(x, "horzAnchor", &p.horizontal)?;
            attr(x, "vertAnchor", &p.vertical)?;
            if let Some(v) = p.x {
                x.push_str(&format!(r#" w:tblpX="{v}""#));
            }
            if let Some(v) = p.y {
                x.push_str(&format!(r#" w:tblpY="{v}""#));
            }
            x.push_str("/>");
        }
        if self.bidi_visual {
            prop(x, "bidiVisual", Some("1"))?;
        }
        if self.name.is_empty() && self.unit != "nil" {
            x.push_str(&format!(r#"<w:tblW w:w="{}""#, self.width));
            attr(x, "type", if self.unit.is_empty() { "auto" } else { &self.unit })?;
            x.push_str("/>");
        }
        prop(
            x,
            "jc",
            (!self.alignment.is_empty()).then_some(self.alignment.as_str()),
        )?;
        if let Some(n) = self.cell_spacing {
            x.push_str(&format!(r#"<w:tblCellSpacing w:type="dxa" w:w="{n}"/>"#));
        }
        if let Some((n, u)) = &self.indent {
            x.push_str(&format!(r#"<w:tblInd w:w="{n}""#));
            attr(x, "type", if u.is_empty() { "dxa" } else { u })?;
            x.push_str("/>");
        }
        if border.is_some() || self.inside_h.is_some() {
            x.push_str("<w:tblBorders>");
            for k in ["top", "left", "bottom", "right", "insideH", "insideV"] {
                if let Some(n) = if k == "insideH" {
                    self.inside_h.or(border)
                } else {
                    border
                } {
                    edge(x, k, n, &self.border_color)?;
                }
            }
            x.push_str("</w:tblBorders>");
        }
        if !self.background.is_empty() {
            Shading {
                fill: self.background.clone(),
                ..Shading::default()
            }
            .write(x)?;
        }
        if self.name.is_empty() {
            x.push_str("<w:tblLayout");
            attr(
                x,
                "type",
                if self.layout.is_empty() {
                    "autofit"
                } else {
                    &self.layout
                },
            )?;
            x.push_str("/>");
        }
        if let Some(n) = self.cell_margin {
            x.push_str("<w:tblCellMar>");
            for k in ["top", "left", "bottom", "right"] {
                x.push_str(&format!(r#"<w:{k} w:type="dxa" w:w="{n}"/>"#));
            }
            x.push_str("</w:tblCellMar>");
        }
        x.push_str("</w:tblPr>");
        Ok(())
    }
}
impl RowFormat {
    pub(crate) fn write(&self, x: &mut String) {
        x.push_str("<w:trPr>");
        if let Some(h) = self.height {
            x.push_str(&format!(r#"<w:trHeight w:val="{h}""#));
            if self.exact {
                x.push_str(r#" w:hRule="exact""#);
            }
            x.push_str("/>");
        }
        if self.header {
            x.push_str(r#"<w:tblHeader w:val="1"/>"#);
        }
        if self.cant_split {
            x.push_str(r#"<w:cantSplit w:val="1"/>"#);
        }
        x.push_str("</w:trPr>");
    }
}
impl CellFormat {
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        if self.borders.iter().any(Option::is_some) {
            x.push_str("<w:tcBorders>");
            for (k, v) in ["top", "left", "bottom", "right"].into_iter().zip(&self.borders) {
                if let Some((n, c)) = v {
                    edge(x, k, *n, if c.is_empty() { "000000" } else { c })?;
                }
            }
            x.push_str("</w:tcBorders>");
        }
        if let Some(s) = &self.shading {
            s.write(x)?;
        }
        if self.no_wrap.unwrap_or(true) {
            x.push_str("<w:noWrap/>");
        }
        if self.padding.iter().any(Option::is_some) {
            x.push_str("<w:tcMar>");
            for (k, v) in ["top", "start", "bottom", "end"].into_iter().zip(self.padding) {
                if let Some(n) = v {
                    x.push_str(&format!(r#"<w:{k} w:type="dxa" w:w="{n}"/>"#));
                }
            }
            x.push_str("</w:tcMar>");
        }
        prop(
            x,
            "textDirection",
            (!self.direction.is_empty()).then_some(self.direction.as_str()),
        )?;
        prop(
            x,
            "vAlign",
            (!self.vertical.is_empty()).then_some(self.vertical.as_str()),
        )
    }
}
