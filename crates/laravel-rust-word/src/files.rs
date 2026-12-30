use crate::Template;
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
};
impl Template {
    /// Open a DOCX from an application-selected path, e.g. `Template::open_file("order.docx")?`.
    pub fn open_file(path: impl AsRef<Path>) -> io::Result<Self> {
        let mut bytes = Vec::new();
        File::open(path)?.take((32 << 20) + 1).read_to_end(&mut bytes)?;
        Self::open(&bytes)
    }
    /// Write to a private file beside the destination, then rename it into place.
    pub fn save_as(&self, path: impl AsRef<Path>) -> io::Result<()> {
        let path = path.as_ref();
        let data = self.save()?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&data)?;
        file.as_file().sync_all()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}
