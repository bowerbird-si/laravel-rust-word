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
    /// Left or right margin for floating images.
    pub float: String,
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
    /// Alternative text for this image.
    pub alt: String,
    /// Display properties.
    pub frame: Frame,
    /// Use absolute placement in a header.
    pub watermark: bool,
    data: Arc<[u8]>,
    pub(crate) kind: &'static str,
    width: u32,
    height: u32,
}
impl Picture {
    pub(crate) fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }
    /// Read an encoded image from memory without following external references.
    pub fn new(data: &[u8], frame: Frame) -> io::Result<Self> {
        Self::with_limits(data, frame, Default::default())
    }
    /// Validate a picture with configurable byte and pixel ceilings.
    pub fn with_limits(data: &[u8], frame: Frame, limits: crate::PackageLimits) -> io::Result<Self> {
        let limits = limits.effective();
        if data.len() > limits.image_bytes {
            return Err(crate::limits::limit("image bytes", limits.image_bytes));
        }
        let reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        let kind = match reader.format() {
            Some(ImageFormat::Png) => "png",
            Some(ImageFormat::Jpeg) => "jpeg",
            Some(ImageFormat::Gif) => "gif",
            _ => return Err(invalid("invalid image format")),
        };
        let (width, height) = reader.into_dimensions().map_err(|_| invalid("invalid image"))?;
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > limits.pixels as u64 {
            return Err(crate::limits::limit("pixels", limits.pixels));
        }
        let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_alloc = Some((256 << 20).max(8 * u64::from(width) * u64::from(height)));
        reader.limits(limits);
        reader.decode().map_err(|_| invalid("invalid image data"))?;
        Ok(Self {
            frame,
            watermark: false,
            alt: String::new(),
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
    pub(crate) fn dimensions_xml(&self, x: &mut String) -> io::Result<()> {
        let u = if self.pixels { "px" } else { "pt" };
        let (w, h, l, t) = (self.width, self.height, self.left, self.top);
        if w <= 0. || h <= 0. || [w, h, l, t].iter().any(|n| !n.is_finite() || n.abs() > 1e6) {
            return Err(invalid("invalid frame dimensions"));
        }
        x.push_str(&format!(
            "width:{w}{u}; height:{h}{u}; margin-left:{l}{u}; margin-top:{t}{u};"
        ));
        Ok(())
    }
    pub(crate) fn write(&self, x: &mut String) -> io::Result<()> {
        self.dimensions_xml(x)?;
        match self.positioning.as_str() {
            p @ ("absolute" | "relative") => x.push_str(&format!(" position:{p};")),
            "" => {}
            _ => return Err(invalid("invalid position")),
        }
        if matches!(self.float.as_str(), "left" | "right") {
            x.push_str(&format!(" mso-position-horizontal:{}; mso-position-vertical:top; mso-position-horizontal-relative:margin; mso-position-vertical-relative:line;",self.float));
        } else {
            x.push_str(" mso-position-horizontal:left; mso-position-vertical:top; mso-position-horizontal-relative:char; mso-position-vertical-relative:line;");
        }
        match self.wrap.as_str() {
            "behind" => x.push_str(" z-index:-2147483647;\">"),
            "infront" => x.push_str(" z-index:2147483647;\">"),
            mode @ ("" | "inline" | "square" | "through" | "tight" | "topAndBottom") => {
                let wrap = if mode.is_empty() { "inline" } else { mode };
                x.push_str(&format!(r#""><w10:wrap type="{wrap}""#));
                if matches!(self.float.as_str(), "left" | "right") {
                    x.push_str(r#" anchorx="margin""#);
                } else if self.positioning == "absolute" {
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
    objects: Vec<(String, Arc<[u8]>)>,
    index: usize,
    bytes: usize,
    items: Vec<(String, Picture)>,
    targets: std::collections::HashMap<Arc<[u8]>, String>,
}
impl Story {
    pub fn picture(&mut self, x: &mut String, p: &Picture) -> io::Result<()> {
        let media = &mut self.media;
        if media.index >= 300000 {
            return Err(invalid("media limit"));
        }
        media.index += 1;

        let id = format!("picture{}", media.index);
        let target = if let Some(target) = media.targets.get(&p.data) {
            target.clone()
        } else {
            if p.data.len() > MAX - media.bytes {
                return Err(invalid("media limit"));
            }
            media.bytes += p.data.len();
            let target = format!("media/{id}.{}", p.kind);
            media.targets.insert(p.data.clone(), target.clone());
            media.items.push((target.clone(), p.clone()));
            target
        };
        self.rels.push_str(&format!(
            r#"<Relationship Id="{id}" Type="{RELNS}/image" Target="{target}"/>"#
        ));

        let mut frame = p.frame.clone();
        (frame.width, frame.height) = p.dimensions();
        if p.watermark {
            frame.positioning = "absolute".into();
        }
        start(x);
        x.push_str(r##"<v:shape type="#_x0000_t75" stroked="f""##);
        if !p.alt.is_empty() {
            x.push_str(r#" alt=""#);
            crate::docx::literal(x, &p.alt)?;
            x.push('"');
        }
        x.push_str(r#" style=""#);
        frame.write(x)?;
        x.push_str(&format!(
            r#"<v:imagedata r:id="{id}" o:title=""/></v:shape></w:pict></w:r>"#
        ));
        Ok(())
    }
}
impl Media {
    pub fn finish(self, parts: &mut Parts, types: &mut String, total: usize) -> io::Result<()> {
        if parts.len() + self.objects.len() + self.items.len() > 4093 || total + self.bytes > MAX {
            return Err(invalid("media limit"));
        }
        for (target, data) in self.objects {
            types.push_str(&format!(r#"<Override PartName="/word/{target}" ContentType="application/vnd.openxmlformats-officedocument.oleObject"/>"#));
            parts.insert(format!("word/{target}"), data.to_vec());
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
impl Story {
    pub(crate) fn object(&mut self, x: &mut String, o: &crate::Object) -> io::Result<()> {
        if !matches!(
            o.extension.to_ascii_lowercase().as_str(),
            "doc" | "xls" | "ppt" | "docx" | "xlsx" | "pptx"
        ) || o.data.is_empty()
        {
            return Err(invalid("invalid object"));
        }
        let m = &mut self.media;
        let len = o.data.len() + o.preview.data.len();
        if m.index >= 4090 || o.data.len() > 32 << 20 || len > MAX - m.bytes {
            return Err(invalid("object limit"));
        }
        m.index += 1;
        m.bytes += len;
        let i = m.index;
        let file = format!("embeddings/object{i}.bin");
        let icon = format!("media/icon{i}.{}", o.preview.kind);
        self.rels.push_str(&format!(r#"<Relationship Id="object{i}" Type="{RELNS}/oleObject" Target="{file}"/><Relationship Id="icon{i}" Type="{RELNS}/image" Target="{icon}"/>"#));
        m.objects.push((file, o.data.clone()));
        m.items.push((icon, o.preview.clone()));
        x.push_str(&format!(r##"<w:r><w:object xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:r="{RELNS}" w:dxaOrig="249" w:dyaOrig="160"><v:shape id="object{i}" type="#_x0000_t75" style="width:104px;height:67px" o:ole=""><v:imagedata o:title="" r:id="icon{i}"/></v:shape><o:OLEObject DrawAspect="Icon" ProgID="Package" Type="Embed" ShapeID="object{i}" ObjectID="_{i}" r:id="object{i}"/></w:object></w:r>"##));
        Ok(())
    }
}
