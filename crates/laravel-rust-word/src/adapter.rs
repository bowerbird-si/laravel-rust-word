use crate::{Document, docx::invalid};
use laravel::{config::Env, http::Download, storage::Disk};
use std::io;
/// Scoped writer configuration. `WordConfig::default()` selects Word2007.
#[derive(Clone, Debug, Default)]
pub struct WordConfig {
    /// Word2007, ODText, HTML or RTF.
    pub format: String,
}
impl WordConfig {
    /// Load WORD_FORMAT, e.g. `WordConfig::from_env(env)`.
    pub fn from_env(env: &Env) -> Self {
        Self {
            format: env.get("WORD_FORMAT").unwrap_or_default(),
        }
    }
    fn render(&self, d: &Document) -> io::Result<(Vec<u8>, &'static str, &'static str)> {
        Ok(match self.format.as_str() {
            "" | "Word2007" => (
                d.docx()?,
                "docx",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            ),
            "ODText" => (d.odt()?, "odt", "application/vnd.oasis.opendocument.text"),
            "HTML" => (d.html()?.into_bytes(), "html", "text/html; charset=utf-8"),
            "RTF" => (d.rtf()?.into_bytes(), "rtf", "application/rtf"),
            _ => return Err(invalid("unknown writer")),
        })
    }
    /// Return a Laravel attachment, e.g. `cfg.download(&doc,"order")?`.
    pub fn download(&self, d: &Document, stem: &str) -> io::Result<Download> {
        if stem.is_empty()
            || stem.len() > 150
            || !stem
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(invalid(
                "use letters, digits, hyphens or underscores for the filename stem",
            ));
        }
        let (bytes, ext, mime) = self.render(d)?;
        Ok(Download::new(format!("{stem}.{ext}"), bytes)
            .content_type(mime)
            .with_header("cache-control", "private, must-revalidate")
            .with_header("content-transfer-encoding", "binary"))
    }
    /// Write to a Laravel disk, e.g. `cfg.store(&disk,"order.docx",&doc).await?`.
    pub async fn store(&self, disk: &Disk, path: &str, d: &Document) -> laravel::Result<()> {
        let (bytes, _, _) = self.render(d)?;
        disk.put(path, bytes).await
    }
}
