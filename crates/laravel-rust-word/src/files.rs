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

impl Template {
    /// Iterate over the member names in lexical order.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }
    /// Borrow an existing package member without following links.
    pub fn part(&self, name: &str) -> Option<&[u8]> {
        self.parts.get(name).map(Vec::as_slice)
    }
    /// Replace one trusted member. Commit only after reopening the package.
    pub fn replace_part(&mut self, name: &str, data: &[u8]) -> io::Result<()> {
        if !self.parts.contains_key(name) {
            return Err(crate::docx::invalid("missing part"));
        }
        if data.len() > self.limits.entry_bytes {
            return Err(crate::limits::limit("entry bytes", self.limits.entry_bytes));
        }
        let mut parts = self.parts.clone();
        parts.insert(name.to_owned(), data.to_vec());
        let next = Self::open_package(&crate::docx::pack(&parts)?, false, self.limits)?;
        self.parts = next.parts;
        self.stories = next.stories;
        Ok(())
    }
    /// Save a private DOCX. Dropping the returned file removes the temporary path.
    pub fn temporary_file(&self, dir: impl AsRef<Path>) -> io::Result<tempfile::NamedTempFile> {
        let mut file = tempfile::Builder::new().suffix(".docx").tempfile_in(dir)?;
        file.write_all(&self.save()?)?;
        std::io::Seek::rewind(&mut file)?;
        Ok(file)
    }
    /// Reject declared external relationships, macros, controls and embedded packages.
    /// This does not guarantee that an arbitrary template is safe to open.
    pub fn reject_active_content(&self) -> io::Result<()> {
        let reject = || crate::docx::invalid("disallowed template content");
        for (n, b) in &self.parts {
            let key = n.to_ascii_lowercase();
            if ["vbaproject", "/activex/", "/embeddings/"]
                .iter()
                .any(|k| key.contains(k))
            {
                return Err(reject());
            }
            if self.stories.contains(n) || key.starts_with("word/") && key.ends_with(".xml") {
                let mut instruction = String::new();
                for node in crate::template::parse(b)?.descendants().filter(|n| {
                    matches!(
                        n.tag_name().namespace(),
                        Some(crate::parts::WORDNS | "http://purl.oclc.org/ooxml/wordprocessingml/main")
                    )
                }) {
                    match node.tag_name().name() {
                        "altChunk" => return Err(reject()),
                        "fldSimple" => {
                            if restricted_field(
                                node.attribute((node.tag_name().namespace().unwrap_or_default(), "instr"))
                                    .unwrap_or_default(),
                            ) {
                                return Err(reject());
                            }
                        }
                        "instrText" => instruction.push_str(node.text().unwrap_or_default()),
                        "fldChar" | "p" => {
                            if restricted_field(&instruction) {
                                return Err(reject());
                            }
                            instruction.clear();
                        }
                        _ => {}
                    }
                }
                if restricted_field(&instruction) {
                    return Err(reject());
                }
            }
            if key != "[content_types].xml" && !key.ends_with(".rels") {
                continue;
            }
            for a in crate::template::parse(b)?
                .descendants()
                .flat_map(|n| n.attributes())
            {
                let v = a.value().to_ascii_lowercase();
                if (a.name() == "TargetMode" && v != "internal")
                    || (matches!(a.name(), "ContentType" | "Type")
                        && [
                            "vbaproject",
                            "macroenabled",
                            "activex",
                            "oleobject",
                            "/relationships/package",
                            "/relationships/control",
                        ]
                        .iter()
                        .any(|k| v.contains(k)))
                {
                    return Err(reject());
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn restricted_field(code: &str) -> bool {
    matches!(
        code.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\\'))
            .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\\'))
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase()
            .as_str(),
        "LINK" | "IMPORT" | "DATABASE" | "DDE" | "DDEAUTO" | "INCLUDE" | "INCLUDETEXT" | "INCLUDEPICTURE"
    )
}
