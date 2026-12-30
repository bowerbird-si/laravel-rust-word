//! Package-scoped limits. Zero selects defaults. Larger values stop at the hard ceilings.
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
/// Package budgets in bytes and entry count. Zero uses the default.
#[derive(Clone, Copy, Debug, Default)]
pub struct PackageLimits {
    /// Maximum nesting depth (ceiling 128).
    pub depth: usize,
    /// Maximum attributes per element (ceiling 256).
    pub attributes: usize,
    /// Maximum relationships per package (ceiling 400_000).
    pub relationships: usize,
    /// Maximum nodes (one million XML nodes by default).
    pub nodes: usize,
    /// Maximum imported model nodes.
    pub model_nodes: usize,
    /// Total pixels across unique images.
    pub document_pixels: usize,
    /// Imported text and copied metadata (ceiling 128 MiB).
    pub text_bytes: usize,
    /// Maximum bytes per image (ceiling 64 << 20).
    pub image_bytes: usize,
    /// Maximum pixels per image.
    pub pixels: usize,
    /// Maximum serialized output bytes (ceiling 128 << 20).
    pub output_bytes: usize,
    /// Input stream size, at most 128 MiB.
    pub input_bytes: usize,
    /// Maximum expanded bytes in one entry, at most 128 MiB.
    pub entry_bytes: usize,
    /// Cumulative expanded bytes, at most 512 MiB.
    pub expanded_bytes: usize,
    /// Directory entry count, at most 16384.
    pub entries: usize,
}
impl PackageLimits {
    pub(crate) fn effective(self) -> Self {
        let choose = |v: usize, d: usize, m: usize| if v == 0 { d } else { v.min(m) };
        let cap = |v: usize, max: usize| if v == 0 { max } else { v.min(max) };
        Self {
            input_bytes: choose(self.input_bytes, 32 << 20, 128 << 20),
            entry_bytes: choose(self.entry_bytes, 32 << 20, 128 << 20),
            expanded_bytes: choose(self.expanded_bytes, 128 << 20, 512 << 20),
            entries: choose(self.entries, 4096, 16384),
            depth: cap(self.depth, 128),
            attributes: cap(self.attributes, 256),
            relationships: choose(self.relationships, 100_000, 400000),
            nodes: choose(self.nodes, 1_000_000, 4_000_000),
            model_nodes: choose(self.model_nodes, 300_000, 1_000_000)
                .min(choose(self.nodes, 1_000_000, 4_000_000)),
            document_pixels: choose(self.document_pixels, 250_000_000, 500_000_000),
            text_bytes: choose(self.text_bytes, 32 << 20, 128 << 20),
            image_bytes: choose(self.image_bytes, 16 << 20, 64 << 20),
            pixels: choose(self.pixels, 50_000_000, 100_000_000),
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
        let limits = limits.effective();
        Self {
            limits,
            text_left: limits.text_bytes,
            ..Default::default()
        }
    }
    pub fn charge(&mut self, nodes: usize, text: usize) -> io::Result<()> {
        if nodes > self.limits.model_nodes - self.nodes {
            return Err(limit("model nodes", self.limits.model_nodes));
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
        self.charge(1, 0)?;
        let pic = if let Some(v) = self.images.get(raw) {
            v.clone()
        } else {
            let l = self.limits;
            let pic = match crate::Picture::with_limits(raw, Default::default(), l) {
                Ok(pic) => Some(pic),
                Err(e) if !optional || e.get_ref().is_some_and(|e| e.is::<LimitError>()) => return Err(e),
                Err(_) => None,
            };
            if let Some(p) = &pic {
                if p.pixels() > l.document_pixels - self.pixels {
                    return Err(limit("document pixels", l.document_pixels));
                }
                self.pixels += p.pixels();
            }
            self.images.insert(raw.to_vec(), pic.clone());
            pic
        };
        if let Some(mut pic) = pic {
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
