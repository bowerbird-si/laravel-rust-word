//! Package-scoped limits. Callers may lower the built-in ceilings.
use std::{fmt, io};
/// A threshold exceeded while loading a package. Inspect the inner error of an I/O failure.
#[derive(Debug)]
pub struct LimitError {
    /// Name of the constrained resource.
    pub resource: &'static str,
    /// Effective maximum.
    pub threshold: usize,
}
impl fmt::Display for LimitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} limit ({})", self.resource, self.threshold)
    }
}
impl std::error::Error for LimitError {}
pub(crate) fn limit(resource: &'static str, threshold: usize) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, LimitError { resource, threshold })
}
/// Package budgets in bytes and entry count. Zero uses the built-in ceiling.
#[derive(Clone, Copy, Debug, Default)]
pub struct PackageLimits {
    /// Maximum nesting depth (ceiling 128).
    pub depth: usize,
    /// Maximum attributes per element (ceiling 256).
    pub attributes: usize,
    /// Maximum relationships per package (ceiling 100_000).
    pub relationships: usize,
    /// Maximum nodes (500,000 in XML and 150,000 in the document model).
    pub nodes: usize,
    /// Imported text and copied metadata (ceiling 32 MiB).
    pub text_bytes: usize,
    /// Maximum bytes per image (ceiling 16 << 20).
    pub image_bytes: usize,
    /// Maximum pixels per document (ceiling 32_000_000).
    pub pixels: usize,
    /// Maximum serialized output bytes (ceiling 128 << 20).
    pub output_bytes: usize,
    /// Input stream size, at most 32 MiB.
    pub input_bytes: usize,
    /// Maximum expanded bytes in one entry, at most 32 MiB.
    pub entry_bytes: usize,
    /// Cumulative expanded bytes, at most 128 MiB.
    pub expanded_bytes: usize,
    /// Directory entry count, at most 4096.
    pub entries: usize,
}
impl PackageLimits {
    pub(crate) fn effective(self) -> Self {
        let cap = |v: usize, max: usize| if v == 0 { max } else { v.min(max) };
        Self {
            input_bytes: cap(self.input_bytes, 32 << 20),
            entry_bytes: cap(self.entry_bytes, 32 << 20),
            expanded_bytes: cap(self.expanded_bytes, 128 << 20),
            entries: cap(self.entries, 4096),
            depth: cap(self.depth, 128),
            attributes: cap(self.attributes, 256),
            relationships: cap(self.relationships, 100_000),
            nodes: cap(self.nodes, 500_000),
            text_bytes: cap(self.text_bytes, 32 << 20),
            image_bytes: cap(self.image_bytes, 16 << 20),
            pixels: cap(self.pixels, 32_000_000),
            output_bytes: cap(self.output_bytes, 128 << 20),
        }
    }
}

#[derive(Default)]
pub(crate) struct Budget {
    pub limits: PackageLimits,
    nodes: usize,
    pub text_left: usize,
    pixels: usize,
    images: std::collections::HashMap<Vec<u8>, Option<crate::Picture>>,
}
impl Budget {
    pub fn new(limits: PackageLimits) -> Self {
        let mut limits = limits.effective();
        limits.nodes = limits.nodes.min(150_000);
        Self {
            limits,
            text_left: limits.text_bytes,
            ..Default::default()
        }
    }
    pub fn charge(&mut self, nodes: usize, text: usize) -> io::Result<()> {
        if nodes > self.limits.nodes - self.nodes {
            return Err(limit("nodes", self.limits.nodes));
        }
        self.text_left = self
            .text_left
            .checked_sub(text)
            .ok_or_else(|| limit("text bytes", self.limits.text_bytes))?;
        self.nodes += nodes;
        Ok(())
    }
    pub fn picture(
        &mut self,
        raw: &[u8],
        frame: crate::Frame,
        optional: bool,
    ) -> io::Result<Option<crate::Picture>> {
        self.charge(1, raw.len())?;
        let pic = if let Some(v) = self.images.get(raw) {
            v.clone()
        } else {
            let mut l = self.limits;
            if self.pixels >= l.pixels {
                return Err(limit("pixels", l.pixels));
            }
            l.pixels -= self.pixels;
            let pic = match crate::Picture::with_limits(raw, Default::default(), l) {
                Ok(pic) => Some(pic),
                Err(e) if !optional || e.get_ref().is_some_and(|e| e.is::<LimitError>()) => return Err(e),
                Err(_) => None,
            };
            self.images.insert(raw.to_vec(), pic.clone());
            pic
        };
        if let Some(mut pic) = pic {
            self.pixels += pic.pixels();
            if self.pixels > self.limits.pixels {
                return Err(limit("pixels", self.limits.pixels));
            }
            pic.frame = frame;
            Ok(Some(pic))
        } else {
            Ok(None)
        }
    }
}

// Bound opening tags before allocating a DOM. The parser still validates syntax.
pub(crate) fn preflight(s: &str, limits: PackageLimits, html: bool) -> io::Result<()> {
    let mut rest = s;
    let mut depth = 0usize;
    let mut nodes = 0;
    while let Some((_, tail)) = rest.split_once('<') {
        rest = tail;
        nodes += 1;
        if nodes > limits.nodes.saturating_mul(2) {
            return Err(limit("nodes", limits.nodes));
        }
        let end = if rest.starts_with("!--") {
            Some("-->")
        } else if rest.starts_with("![CDATA[") {
            Some("]]>")
        } else if rest.starts_with('?') && !html {
            Some("?>")
        } else {
            None
        };
        if let Some(end) = end {
            rest = rest.split_once(end).map_or("", |v| v.1);
            continue;
        }
        if rest.starts_with('/') {
            depth = depth.saturating_sub(1);
            continue;
        }
        if !rest
            .as_bytes()
            .first()
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_' || *c >= 128)
        {
            continue;
        }
        let mut quote = 0;
        let mut space = false;
        let mut after_equals = false;
        let mut attrs = 0;
        let mut stop = None;
        for (i, c) in rest.bytes().enumerate() {
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
                continue;
            }
            if c == b'>' {
                stop = Some(i);
                break;
            }
            if matches!(c, b'\'' | b'"') {
                quote = c;
                after_equals = false;
                space = false;
                continue;
            }
            if c.is_ascii_whitespace() {
                space = true;
                continue;
            }
            if space && !after_equals && c != b'/' && c != b'=' {
                attrs += 1;
                if attrs > limits.attributes {
                    return Err(limit("attributes", limits.attributes));
                }
            }
            after_equals = c == b'=';
            space = false;
        }
        let Some(i) = stop else {
            break;
        };
        let tag = &rest[..i];
        rest = &rest[i + 1..];
        let name = tag.split_ascii_whitespace().next().unwrap_or_default();
        let void = html
            && [
                "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param",
                "source", "track", "wbr",
            ]
            .iter()
            .any(|v| name.eq_ignore_ascii_case(v));
        if depth >= limits.depth {
            return Err(limit("depth", limits.depth));
        }
        if !tag.ends_with('/') && !void {
            depth += 1;
        }
    }
    Ok(())
}
