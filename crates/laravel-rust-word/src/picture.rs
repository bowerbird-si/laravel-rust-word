use crate::{
    docx::{MAX, Parts, invalid},
    link::Story,
    parts::RELNS,
};
use image::{ImageFormat, ImageReader};
use std::{
    io::{self, Cursor},
    sync::Arc,
};

/// Placement of a picture or text box, in points by default.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// Display width, or zero for automatic sizing.
    pub width: f64,
    /// Display height, or zero for automatic sizing.
    pub height: f64,
    /// Horizontal offset.
    pub left: f64,
    /// Vertical offset.
    pub top: f64,
    /// Relative, absolute or empty for inline placement.
    pub positioning: String,
    /// Text wrapping style.
    pub wrap: String,
    /// Interpret offsets and dimensions as pixels.
    pub pixels: bool,
}
/// Encoded raster image with a validated first frame.
#[derive(Clone, Debug)]
pub struct Picture {
    /// Display properties.
    pub frame: Frame,
    /// Use absolute placement in a header.
    pub watermark: bool,
    data: Arc<[u8]>,
    kind: &'static str,
    width: u32,
    height: u32,
}
impl Picture {
    /// Read an encoded image from memory without following external references.
    pub fn new(data: &[u8], frame: Frame) -> io::Result<Self> {
        if data.len() > 16 << 20 {
            return Err(invalid("image too large"));
        }
        let reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        let kind = match reader.format() {
            Some(ImageFormat::Png) => "png",
            Some(ImageFormat::Jpeg) => "jpeg",
            Some(ImageFormat::Gif) => "gif",
            _ => return Err(invalid("invalid image format")),
        };
        let (width, height) = reader.into_dimensions().map_err(|_| invalid("invalid image"))?;
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 32_000_000 {
            return Err(invalid("image dimension limit"));
        }
        let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(256 << 20);
        reader.limits(limits);
        reader.decode().map_err(|_| invalid("invalid image data"))?;
        Ok(Self {
            frame,
            watermark: false,
            data: data.into(),
            kind,
            width,
            height,
        })
    }
    /// Original image data.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
    /// Display size after resolving unspecified dimensions.
    pub fn dimensions(&self) -> (f64, f64) {
        let (w, h) = (self.frame.width, self.frame.height);
        let (sw, sh) = (f64::from(self.width), f64::from(self.height));
        if w == 0. && h == 0. {
            (sw, sh)
        } else if w == 0. {
            (h * sw / sh, h)
        } else if h == 0. {
            (w, w * sh / sw)
        } else {
            (w, h)
        }
    }
}
pub(crate) fn start(x: &mut String) {
    x.push_str(&format!(r#"<w:r><w:pict xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:w10="urn:schemas-microsoft-com:office:word" xmlns:r="{RELNS}">"#));
}
impl Frame {
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        let u = if self.pixels { "px" } else { "pt" };
        let (w, h, l, t) = (self.width, self.height, self.left, self.top);
        if w <= 0. || h <= 0. || [w, h, l, t].iter().any(|n| !n.is_finite() || n.abs() > 1e6) {
            return Err(invalid("invalid frame dimensions"));
        }
        x.push_str(&format!(
            "width:{w}{u}; height:{h}{u}; margin-left:{l}{u}; margin-top:{t}{u};"
        ));
        match self.positioning.as_str() {
            p @ ("absolute" | "relative") => x.push_str(&format!(" position:{p};")),
            "" => {}
            _ => return Err(invalid("invalid position")),
        }
        x.push_str(" mso-position-horizontal:left; mso-position-vertical:top; mso-position-horizontal-relative:char; mso-position-vertical-relative:line;");
        match self.wrap.as_str() {
            "behind" => x.push_str(" z-index:-2147483647;\">"),
            "infront" => x.push_str(" z-index:2147483647;\">"),
            mode @ ("" | "inline" | "square" | "through" | "tight" | "topAndBottom") => {
                let wrap = if mode.is_empty() { "inline" } else { mode };
                x.push_str(&format!(r#""><w10:wrap type="{wrap}""#));
                if self.positioning == "absolute" {
                    x.push_str(r#" anchorx="page" anchory="page""#);
                }
                x.push_str("/>");
            }
            _ => return Err(invalid("invalid wrapping")),
        }
        Ok(())
    }
}
#[derive(Default)]
pub(crate) struct Media {
    index: usize,
    bytes: usize,
    items: Vec<(String, Picture)>,
}
impl Story {
    pub fn picture(&mut self, x: &mut String, p: &Picture) -> io::Result<()> {
        let media = &mut self.media;
        if media.index >= 4090 || p.data.len() > MAX - media.bytes {
            return Err(invalid("media limit"));
        }
        media.index += 1;
        media.bytes += p.data.len();
        let id = format!("picture{}", media.index);
        let target = format!("media/{id}.{}", p.kind);
        self.rels.push_str(&format!(
            r#"<Relationship Id="{id}" Type="{RELNS}/image" Target="{target}"/>"#
        ));
        media.items.push((target, p.clone()));
        let mut frame = p.frame.clone();
        (frame.width, frame.height) = p.dimensions();
        if p.watermark {
            frame.positioning = "absolute".into();
        }
        start(x);
        x.push_str(r##"<v:shape type="#_x0000_t75" stroked="f" style=""##);
        frame.write(x)?;
        x.push_str(&format!(
            r#"<v:imagedata r:id="{id}" o:title=""/></v:shape></w:pict></w:r>"#
        ));
        Ok(())
    }
}
impl Media {
    pub fn finish(self, parts: &mut Parts, types: &mut String, total: usize) -> io::Result<()> {
        if parts.len() + self.items.len() > 4093 || total + self.bytes > MAX {
            return Err(invalid("media limit"));
        }
        for (target, image) in self.items {
            types.push_str(&format!(
                r#"<Override PartName="/word/{target}" ContentType="image/{}"/>"#,
                image.kind
            ));
            parts.insert(format!("word/{target}"), image.data.to_vec());
        }
        Ok(())
    }
}
