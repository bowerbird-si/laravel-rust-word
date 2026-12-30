use crate::{
    Document,
    docx::{MAX, invalid},
};
use std::{
    fs::File,
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};
/// Document format. Word 97 is read only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// Office Open XML.
    #[default]
    Word2007,
    /// OpenDocument text.
    ODText,
    /// HTML.
    Html,
    /// Rich text.
    Rtf,
    /// Legacy binary Word.
    MsDoc,
}
impl std::str::FromStr for Format {
    type Err = io::Error;
    fn from_str(name: &str) -> io::Result<Self> {
        match name {
            "" | "Word2007" => Ok(Self::Word2007),
            "ODText" => Ok(Self::ODText),
            "HTML" => Ok(Self::Html),
            "RTF" => Ok(Self::Rtf),
            "MsDoc" => Ok(Self::MsDoc),
            _ => Err(invalid("unknown format")),
        }
    }
}
impl Format {
    /// Read a bounded byte stream.
    pub fn read(self, src: impl Read) -> io::Result<Document> {
        let mut data = Vec::new();
        src.take(MAX as u64 + 1).read_to_end(&mut data)?;
        if data.len() > MAX {
            return Err(crate::limits::limit("input bytes", MAX));
        }
        match self {
            Self::Word2007 => Document::from_docx(&data),
            Self::ODText => Document::from_odt(&data),
            Self::MsDoc => Document::from_doc(&data),
            Self::Rtf => Document::from_rtf(&data),
            Self::Html => {
                Document::from_html(std::str::from_utf8(&data).map_err(|_| invalid("invalid HTML encoding"))?)
            }
        }
    }
    /// Open an application-selected file.
    pub fn open(self, path: impl AsRef<Path>) -> io::Result<Document> {
        self.read(File::open(path)?)
    }
}
/// Reusable writer. Caching stages the completed file on disk before delivery.
#[derive(Default, Debug, Clone)]
pub struct Writer {
    /// Options when writing HTML.
    pub html: crate::HtmlOptions,
    /// Output format.
    pub format: Format,
    /// Use temporary storage during delivery.
    pub use_disk_caching: bool,
    /// Existing directory for disk caching. Defaults to the system temporary directory.
    pub directory: Option<PathBuf>,
}
impl Writer {
    /// Serialize to a stream and report any delivery error.
    pub fn write(&self, d: &Document, mut dst: impl Write) -> io::Result<()> {
        d.validate()?;
        let data = match self.format {
            Format::Word2007 => d.docx()?,
            Format::ODText => d.odt()?,
            Format::Html => d.html_with(&self.html)?.into_bytes(),
            Format::Rtf => d.rtf()?.into_bytes(),
            Format::MsDoc => return Err(invalid("read-only format")),
        };
        if !self.use_disk_caching {
            return dst.write_all(&data);
        }
        let mut file = if let Some(dir) = &self.directory {
            tempfile::tempfile_in(dir)?
        } else {
            tempfile::tempfile()?
        };
        file.write_all(&data)?;
        drop(data);
        file.rewind()?;
        io::copy(&mut file, &mut dst)?;
        Ok(())
    }
    /// Write a complete document to an application-selected file.
    pub fn save(&self, d: &Document, path: impl AsRef<Path>) -> io::Result<()> {
        let path = path.as_ref();
        let parent = path
            .parent()
            .filter(|v| !v.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        self.write(d, &mut file)?;
        file.persist(path)?;
        Ok(())
    }
}
impl Document {
    /// Validate common options before selecting an output format.
    pub fn validate(&self) -> io::Result<()> {
        for p in self.sections.iter().flat_map(|s| &s.paragraphs) {
            if p.format.line_height.is_some_and(|v| v <= 0.) {
                return Err(invalid("invalid line height"));
            }
            if let Some(f) = &p.instruction {
                f.code()?;
            }
            if p.shape.as_ref().is_some_and(|s| {
                !matches!(
                    s.kind.as_str(),
                    "rect" | "oval" | "curve" | "line" | "arc" | "polyline"
                )
            }) {
                return Err(invalid("invalid shape"));
            }
        }
        Ok(())
    }
}
