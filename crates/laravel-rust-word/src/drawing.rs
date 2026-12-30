use crate::{
    Frame, Picture,
    docx::{invalid, literal},
};
use std::{io, sync::Arc};
/// Optional VML stroke properties.
#[derive(Clone, Debug, Default)]
pub struct Outline {
    /// Weight in points.
    pub weight: f64,
    /// Hexadecimal colour.
    pub color: String,
    /// Dash pattern.
    pub dash: String,
    /// Single or compound line style.
    pub line: String,
    /// Line end shape.
    pub end_cap: String,
    /// Arrow at the starting point.
    pub start_arrow: String,
    /// Arrow at the end.
    pub end_arrow: String,
}
/// VML shape with optional effects.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    /// arc, curve, line, polyline, rect or oval.
    pub kind: String,
    /// Space-separated coordinate pairs.
    pub points: String,
    /// Size and placement.
    pub frame: Frame,
    /// Arc size for a rounded rectangle.
    pub roundness: u16,
    /// Fill colour.
    pub fill: String,
    /// Shadow colour.
    pub shadow: String,
    /// Shadow offset.
    pub offset: String,
    /// Parallel or perspective extrusion.
    pub extrusion: String,
    /// Extrusion colour.
    pub extrusion_color: String,
    /// Edge properties.
    pub outline: Option<Outline>,
    /// Use the Word straight line connector.
    pub connector: bool,
}
fn attr(x: &mut String, k: &str, v: &str) -> io::Result<()> {
    if !v.is_empty() {
        x.push_str(&format!(" {k}=\""));
        literal(x, v)?;
        x.push('"');
    }
    Ok(())
}
impl Shape {
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        let mut tag = match self.kind.as_str() {
            "rect" if self.roundness > 0 => "roundrect",
            kind @ ("rect" | "arc" | "line" | "curve" | "polyline" | "oval") => kind,
            _ => return Err(invalid("invalid shape")),
        };
        x.push_str("<w:p>");
        if self.connector {
            x.push_str("<w:pPr/>");
        }
        crate::picture::start(x);
        if self.connector {
            x.push_str(r##"<v:shapetype coordsize="21600,21600" filled="f" id="_x0000_t32" o:oned="t" o:spt="32" path="m,l21600,21600e"><v:path arrowok="t" fillok="f" o:connecttype="none"/><o:lock shapetype="t" v:ext="edit"/></v:shapetype><v:shape type="#_x0000_t32" style=""##);
            self.frame.write(x)?;
            tag = "shape";
        } else {
            x.push_str(&format!("<v:{tag} style=\""));
            self.frame.dimensions_xml(x)?;
            x.push('"');
            if !self.fill.is_empty() {
                attr(x, "on", "t")?;
                attr(x, "fillcolor", &self.fill)?;
            }
            if tag == "roundrect" {
                attr(x, "arcsize", &self.roundness.to_string())?;
            }
            let attrs: &[&str] = match tag {
                "line" => &["from", "to"],
                "curve" => &["from", "to", "control1", "control2"],
                "arc" => &["startAngle", "endAngle"],
                "polyline" => {
                    attr(x, "points", &self.points)?;
                    &[]
                }
                _ => &[],
            };
            for (k, v) in attrs.iter().zip(self.points.split_whitespace()) {
                attr(x, k, v)?;
            }
            x.push('>');
        }
        if let Some(o) = &self.outline {
            x.push_str("<v:stroke");
            if !self.connector {
                attr(x, "on", "t")?;
            }
            if o.weight > 0. {
                attr(x, "weight", &format!("{}pt", o.weight))?;
            }
            for (k, v) in [
                ("color", &o.color),
                ("dashstyle", &o.dash),
                ("linestyle", &o.line),
                ("endcap", &o.end_cap),
                ("startarrow", &o.start_arrow),
                ("endarrow", &o.end_arrow),
            ] {
                attr(x, k, v)?;
            }
            x.push_str("/>");
        }
        if !self.shadow.is_empty() || !self.offset.is_empty() {
            x.push_str(r#"<v:shadow on="t""#);
            attr(x, "color", &self.shadow)?;
            attr(x, "offset", &self.offset)?;
            x.push_str("/>");
        }
        if !self.extrusion.is_empty() {
            x.push_str(r#"<o:extrusion on="t""#);
            attr(x, "type", &self.extrusion)?;
            attr(x, "color", &self.extrusion_color)?;
            x.push_str("/>");
        }
        x.push_str(&format!("</v:{tag}></w:pict></w:r></w:p>"));
        Ok(())
    }
}
/// An opaque Office attachment with a caller-provided raster preview.
#[derive(Clone, Debug)]
pub struct Object {
    /// Extension identifying the file type, without a dot.
    pub extension: String,
    /// Uninterpreted file contents.
    pub data: Arc<[u8]>,
    /// Independent preview image.
    pub preview: Picture,
}
