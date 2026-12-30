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
    /// Maximum nodes (ceiling 1_000_000).
    pub nodes: usize,
    /// Maximum bytes per image (ceiling 16 << 20).
    pub image_bytes: usize,
    /// Maximum pixels per image (ceiling 32_000_000).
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
            nodes: cap(self.nodes, 1_000_000),
            image_bytes: cap(self.image_bytes, 16 << 20),
            pixels: cap(self.pixels, 32_000_000),
            output_bytes: cap(self.output_bytes, 128 << 20),
        }
    }
}
