use crate::docx::{MAX, invalid, literal};
use std::io;
const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
/// A Chart series, e.g. one month's rainfall.
#[derive(Clone, Debug, Default)]
pub struct Series {
    /// Display name.
    pub name: String,
    /// Labels or numeric X coordinates.
    pub categories: Vec<String>,
    /// Numeric Y values.
    pub values: Vec<f64>,
}
/// Series labels, with values and categories enabled by default.
#[derive(Clone, Debug, Default)]
pub struct DataLabels {
    /// Value labels.
    pub value: Option<bool>,
    /// Category labels.
    pub category: Option<bool>,
    /// Display legend keys.
    pub legend_key: bool,
    /// Display series names.
    pub series_name: bool,
    /// Display percentages.
    pub percent: bool,
    /// Display bubble sizes.
    pub bubble_size: bool,
    /// Connect labels to points.
    pub leader_lines: bool,
}
impl DataLabels {
    fn write(&self, x: &mut String) {
        x.push_str("<c:dLbls>");
        for (name, on) in [
            ("showLegendKey", self.legend_key),
            ("showVal", self.value.unwrap_or(true)),
            ("showCatName", self.category.unwrap_or(true)),
            ("showSerName", self.series_name),
            ("showPercent", self.percent),
            ("showBubbleSize", self.bubble_size),
            ("showLeaderLines", self.leader_lines),
        ] {
            x.push_str(&format!(r#"<c:{name} val="{}"/>"#, u8::from(on)));
        }
        x.push_str("</c:dLbls>");
    }
}
fn chart_title(x: &mut String, title: &str) -> io::Result<()> {
    if !title.is_empty() {
        x.push_str("<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:rPr/><a:t>");
        literal(x, title)?;
        x.push_str("</a:t></a:r><a:endParaRPr/></a:p></c:rich></c:tx></c:title>");
    }
    Ok(())
}
/// Inline chart. Set `kind` to `"line"` for a line chart.
#[derive(Clone, Debug, Default)]
pub struct Chart {
    /// Series data labels.
    pub labels: DataLabels,
    /// Category axis title.
    pub category_title: String,
    /// Value axis title.
    pub value_title: String,
    /// Major category grid lines.
    pub grid_x: bool,
    /// Major value grid lines.
    pub grid_y: bool,
    /// Show tick labels.
    pub show_axis_labels: bool,
    /// Major tick position.
    pub major_tick: String,
    /// Category tick label position.
    pub category_label_position: String,
    /// Value tick label position.
    pub value_label_position: String,
    /// Chart family.
    pub kind: String,
    /// Visible title.
    pub title: String,
    /// Legend position, empty to omit.
    pub legend: String,
    /// Data in plot order.
    pub series: Vec<Series>,
    /// Frame width in EMU, zero selects the default.
    pub width: u32,
    /// Frame height in EMU, zero selects the default.
    pub height: u32,
}
impl Chart {
    pub(crate) fn inline(&self, x: &mut String, id: usize) {
        let w = if self.width == 0 { 1000000 } else { self.width };
        let h = if self.height == 0 { 1000000 } else { self.height };
        x.push_str(&format!(r#"<w:r><w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="{DRAWING}" xmlns:c="{CHART}"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{id}" name="Chart {id}"/><a:graphic><a:graphicData uri="{CHART}"><c:chart r:id="chart{id}"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#))
    }
    pub(crate) fn xml(&self) -> io::Result<Vec<u8>> {
        let mut x = format!(r#"<c:chartSpace xmlns:c="{CHART}" xmlns:a="{DRAWING}"><c:chart>"#);
        chart_title(&mut x, &self.title)?;
        let (k, group) = if let Some(k) = self.kind.strip_prefix("percent_stacked_") {
            (k, "percentStacked")
        } else if let Some(k) = self.kind.strip_prefix("stacked_") {
            (k, "stacked")
        } else {
            (self.kind.as_str(), "clustered")
        };
        let (kind, extra) = match k {
            "bar" | "column" => (
                "bar",
                format!(
                    r#"<c:barDir val="{}"/><c:grouping val="{group}"/>"#,
                    if k == "bar" { "bar" } else { "col" }
                ),
            ),
            "scatter" => (k, r#"<c:scatterStyle val="marker"/>"#.into()),
            "radar" => (k, r#"<c:radarStyle val="standard"/>"#.into()),
            "line" | "area" => (k, r#"<c:grouping val="standard"/>"#.into()),
            "doughnut" => (k, String::new()),
            _ => ("pie", String::new()),
        };
        let axes = !matches!(kind, "pie" | "doughnut");
        x.push_str(&format!("<c:plotArea><c:layout/><c:{kind}Chart>{extra}"));
        x.push_str(&format!(r#"<c:varyColors val="{}"/>"#, u8::from(!axes)));
        if self.series.is_empty() {
            return Err(invalid("missing chart series"));
        }
        for (i, s) in self.series.iter().enumerate() {
            x.push_str(&format!(r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>"#));
            if !s.name.is_empty() {
                x.push_str("<c:tx><c:v>");
                literal(&mut x, &s.name)?;
                x.push_str("</c:v></c:tx>")
            }
            self.labels.write(&mut x);
            let (a, b, lit) = if kind == "scatter" {
                ("xVal", "yVal", "numLit")
            } else {
                ("cat", "val", "strLit")
            };
            x.push_str(&format!(
                r#"<c:{a}><c:{lit}><c:ptCount val="{}"/>"#,
                s.categories.len()
            ));
            for (j, v) in s.categories.iter().enumerate() {
                x.push_str(&format!(r#"<c:pt idx="{j}"><c:v>"#));
                if kind == "scatter" {
                    let n = v
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite())
                        .ok_or_else(|| invalid("scatter requires numeric coordinates"))?;
                    x.push_str(&n.to_string())
                } else {
                    literal(&mut x, v)?
                }
                x.push_str("</c:v></c:pt>");
                if x.len() > MAX {
                    return Err(invalid("chart limit"));
                }
            }
            x.push_str(&format!(
                r#"</c:{lit}></c:{a}><c:{b}><c:numLit><c:ptCount val="{}"/>"#,
                s.values.len()
            ));
            for (j, v) in s.values.iter().enumerate() {
                if !v.is_finite() || x.len() > MAX {
                    return Err(invalid("invalid chart value or chart limit"));
                }
                x.push_str(&format!(r#"<c:pt idx="{j}"><c:v>{v}</c:v></c:pt>"#))
            }
            x.push_str(&format!("</c:numLit></c:{b}></c:ser>"));
        }
        if kind == "doughnut" {
            x.push_str(r#"<c:holeSize val="75"/>"#)
        }
        if axes {
            x.push_str(r#"<c:axId val="1"/><c:axId val="2"/>"#)
        }
        x.push_str(&format!("</c:{kind}Chart>"));
        if axes {
            for (i, pos) in ["b", "l"].iter().enumerate() {
                let tag = if i == 0 && kind != "scatter" {
                    "catAx"
                } else {
                    "valAx"
                };
                x.push_str(&format!(r#"<c:{tag}><c:axId val="{}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>"#,i+1));
                if [self.grid_x, self.grid_y][i] {
                    x.push_str("<c:majorGridlines/>");
                }
                chart_title(&mut x, [&self.category_title, &self.value_title][i])?;
                let tick = match self.major_tick.as_str() {
                    t @ ("in" | "out" | "cross") => t,
                    _ => "none",
                };
                let label = if self.show_axis_labels {
                    match [&self.category_label_position, &self.value_label_position][i].as_str() {
                        l @ ("low" | "high") => l,
                        _ => "nextTo",
                    }
                } else {
                    "none"
                };
                x.push_str(&format!(r#"<c:majorTickMark val="{tick}"/><c:minorTickMark val="none"/><c:tickLblPos val="{label}"/><c:crossAx val="{}"/><c:crosses val="autoZero"/></c:{tag}>"#,2-i));
            }
        }
        x.push_str("</c:plotArea>");
        if matches!(self.legend.as_str(), "b" | "l" | "r" | "tr" | "t") {
            x.push_str(&format!(
                r#"<c:legend><c:legendPos val="{}"/></c:legend>"#,
                self.legend
            ))
        }
        x.push_str("</c:chart></c:chartSpace>");
        Ok(x.into_bytes())
    }
}
