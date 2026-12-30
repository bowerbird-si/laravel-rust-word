use crate::{
    Font, Paragraph,
    docx::{MAX, invalid},
};
use std::io;
/// An ordered Word table. Append a vector of cells to `table.rows`.
#[derive(Default, Debug, Clone)]
pub struct Table {
    /// Direct table properties.
    pub format: Option<crate::TableFormat>,
    /// Row properties by physical index.
    pub row_formats: Vec<crate::RowFormat>,
    /// Physical rows in reading order.
    pub rows: Vec<Vec<Cell>>,
    /// Optional border width in eighths of a point.
    pub border: Option<u16>,
}
/// A single table cell, e.g. `Cell::text(1600, "Item")`.
#[derive(Default, Debug, Clone)]
pub struct Cell {
    /// Interpret the width in fiftieths of a percent.
    pub percent: bool,
    /// Direct properties.
    pub format: crate::CellFormat,
    /// Width in twips.
    pub width: u32,
    /// Number of grid columns occupied.
    pub span: u16,
    /// Vertical merge marker, restart or continue.
    pub merge: Option<String>,
    /// Paragraphs and nested tables.
    pub content: Vec<Paragraph>,
}
impl Cell {
    /// Create a cell containing one paragraph, e.g. `Cell::text(1200,"Price")`.
    pub fn text(width: u32, text: &str) -> Self {
        let mut p = Paragraph::default();
        p.push(text, Font::default());
        Self {
            width,
            content: vec![p],
            ..Self::default()
        }
    }
}
impl Table {
    pub(crate) fn write(
        &self,
        x: &mut String,
        depth: usize,
        bookmark: &mut crate::link::Story,
    ) -> io::Result<()> {
        if depth > 30 {
            return Err(invalid("table depth"));
        }
        x.push_str("<w:tbl>");
        if self.format.is_none() && self.border.is_none() {
            x.push_str("<w:tblPr/>");
        } else {
            self.format
                .as_ref()
                .unwrap_or(&crate::TableFormat::default())
                .write(x, self.border)?;
        }
        x.push_str("<w:tblGrid>");
        let mut grid = &[][..];
        for row in &self.rows {
            if row.len() > grid.len() {
                grid = row.as_slice()
            }
        }
        for cell in grid {
            x.push_str(&format!(r#"<w:gridCol w:w="{}"/>"#, cell.width))
        }
        x.push_str("</w:tblGrid>");
        for (i, row) in self.rows.iter().enumerate() {
            x.push_str("<w:tr>");
            if let Some(f) = self.row_formats.get(i) {
                f.write(x);
            } else {
                x.push_str("<w:trPr/>");
            }
            for c in row {
                if x.len() > MAX {
                    return Err(invalid("table limit"));
                }
                x.push_str(&format!(
                    r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="{}"/>"#,
                    c.width,
                    if c.percent { "pct" } else { "dxa" }
                ));
                if c.span > 1 {
                    x.push_str(&format!(r#"<w:gridSpan w:val="{}"/>"#, c.span))
                }
                if let Some(m) = &c.merge {
                    if !matches!(m.as_str(), "restart" | "continue") {
                        return Err(invalid("invalid cell merge"));
                    }
                    x.push_str(&format!(r#"<w:vMerge w:val="{m}"/>"#))
                }
                c.format.write(x)?;
                x.push_str("</w:tcPr>");
                if c.content.iter().any(|p| p.chart.is_some()) {
                    return Err(invalid("nested chart unsupported"));
                }
                crate::docx::paragraphs(x, &c.content, 0, depth + 1, bookmark)?;
                if c.content.last().is_none_or(|p| p.table.is_some()) {
                    x.push_str("<w:p/>")
                }
                x.push_str("</w:tc>")
            }
            x.push_str("</w:tr>")
        }
        x.push_str("</w:tbl>");
        Ok(())
    }
}
