use crate::{
    docx::{MAX, Parts, invalid, literal, pack},
    parts::*,
};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Cursor, Read},
    ops::Range,
};

pub(crate) fn unpack(data: &[u8], limits: crate::PackageLimits) -> io::Result<Parts> {
    use crate::limits::limit;
    let limits = limits.effective();
    if data.len() > limits.input_bytes {
        return Err(limit("input bytes", limits.input_bytes));
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(data))?;
    if zip.len() > limits.entries {
        return Err(limit("entries", limits.entries));
    }
    // The ZIP index merges duplicate names. Walk the physical central records too.
    let mut pos = zip.central_directory_start() as usize;
    let mut count = 0;
    while let Some(h) = data
        .get(pos..)
        .and_then(|b| b.get(..46))
        .filter(|b| b.starts_with(b"PK\x01\x02"))
    {
        count += 1;
        if count > zip.len() {
            return Err(invalid("duplicate ZIP entry"));
        }
        pos += 46
            + [28, 30, 32]
                .into_iter()
                .map(|i| usize::from(u16::from_le_bytes([h[i], h[i + 1]])))
                .sum::<usize>();
    }
    let mut parts = Parts::new();
    let mut seen = HashSet::new();
    let mut left = limits.expanded_bytes;

    let (mut nodes, mut rels) = (0, 0);
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let raw = f.name()?;
        let name = raw.strip_suffix('/').unwrap_or(&raw).to_owned();
        if name.contains(['\\', ':', '\0', '%'])
            || name.split('/').any(|s| matches!(s, "" | "." | ".."))
            || !seen.insert(name.to_lowercase())
            || f.encrypted()
            || f.unix_mode()
                .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o100000 | 0o040000))
        {
            return Err(invalid("invalid ZIP entry"));
        }
        if f.is_dir() {
            continue;
        }
        if f.size() > limits.entry_bytes as u64 {
            return Err(limit("entry bytes", limits.entry_bytes));
        }
        if f.size() > left as u64 {
            return Err(limit("expanded bytes", limits.expanded_bytes));
        }
        let size = f.size() as usize;
        let mut buf = Vec::new();
        f.by_ref().take(size as u64 + 1).read_to_end(&mut buf)?;
        if buf.len() != size {
            return Err(invalid("ZIP size mismatch"));
        }
        left -= size;
        let key = name.to_ascii_lowercase();
        if (key.ends_with(".xml") || key.ends_with(".rels")) && !key.starts_with("customxml/") {
            crate::limits::preflight(
                std::str::from_utf8(&buf).map_err(|_| invalid("expected UTF-8 XML"))?,
                limits,
                false,
            )?;
            let doc = parse(&buf)?;
            for n in doc.descendants().skip(1) {
                nodes += 1;
                if nodes > limits.nodes {
                    return Err(limit("nodes", limits.nodes));
                }
                if n.is_element() {
                    if n.ancestors().nth(limits.depth + 1).is_some() {
                        return Err(limit("depth", limits.depth));
                    }
                    if n.attributes().len() > limits.attributes {
                        return Err(limit("attributes", limits.attributes));
                    }
                    if key.ends_with(".rels") && n.tag_name().name() == "Relationship" {
                        rels += 1;
                        if rels > limits.relationships {
                            return Err(limit("relationships", limits.relationships));
                        }
                    }
                }
            }
        }
        parts.insert(name, buf);
    }
    check_media(&parts, limits)?;
    Ok(parts)
}

pub(crate) fn check_media(parts: &Parts, limits: crate::PackageLimits) -> io::Result<()> {
    use crate::limits::limit;
    let mut pixels = 0;
    let mut media = HashSet::new();
    for (name, buf) in parts {
        let key = name.to_ascii_lowercase();
        if key.starts_with("word/media/") || key.starts_with("pictures/") {
            if buf.len() > limits.image_bytes {
                return Err(limit("image bytes", limits.image_bytes));
            }
            if media.insert(buf.as_slice())
                && let Ok((w, h)) = image::ImageReader::new(std::io::Cursor::new(buf))
                    .with_guessed_format()?
                    .into_dimensions()
            {
                let size = u64::from(w) * u64::from(h);
                if size > limits.pixels as u64 {
                    return Err(limit("pixels", limits.pixels));
                }
                if size as usize > limits.document_pixels - pixels {
                    return Err(limit("document pixels", limits.document_pixels));
                }
                pixels += size as usize;
            }
        }
    }
    Ok(())
}
pub(crate) fn parse(b: &[u8]) -> io::Result<roxmltree::Document<'_>> {
    let s = std::str::from_utf8(b).map_err(|_| invalid("expected UTF-8 XML"))?;
    crate::limits::preflight(
        s,
        crate::PackageLimits {
            nodes: 4_000_000,
            ..Default::default()
        }
        .effective(),
        false,
    )?;
    let doc = roxmltree::Document::parse_with_options(
        s,
        roxmltree::ParsingOptions {
            nodes_limit: 4_000_001,
            ..Default::default()
        },
    )
    .map_err(|_| invalid("invalid XML"))?;
    for n in doc.descendants() {
        if n.is_pi() {
            return Err(invalid("XML processing instruction"));
        }
        if n.attributes().len() > 256 {
            return Err(crate::limits::limit("attributes", 256));
        }
        if n.is_element() && n.ancestors().nth(129).is_some() {
            return Err(crate::limits::limit("depth", 128));
        }
    }
    Ok(doc)
}
/// TemplateProcessor working copy. Preserved parts may include active content.
pub struct Template {
    pub(crate) limits: crate::PackageLimits,
    pub(crate) parts: Parts,
    pub(crate) stories: Vec<String>,
    pub(crate) left: String,
    pub(crate) right: String,
}
struct Span<'a> {
    range: Range<usize>,
    text: &'a str,
    group: usize,
    prefix: &'a str,
}
fn append(max: usize, out: &mut String, s: &str) -> io::Result<()> {
    if s.len() > max.saturating_sub(out.len()) {
        return Err(crate::limits::limit("entry bytes", max));
    }
    out.push_str(s);
    Ok(())
}
impl Template {
    /// Load an in-memory Word2007 document, e.g. `Template::open(&bytes)?`.
    pub fn open(data: &[u8]) -> io::Result<Self> {
        Self::open_with_limits(data, Default::default())
    }
    /// Load a template using caller-selected package budgets.
    pub fn open_with_limits(data: &[u8], limits: crate::PackageLimits) -> io::Result<Self> {
        Self::open_package(data, true, limits)
    }
    pub(crate) fn open_package(data: &[u8], repair: bool, limits: crate::PackageLimits) -> io::Result<Self> {
        let mut parts = unpack(data, limits)?;
        let types = parse(
            parts
                .get("[Content_Types].xml")
                .ok_or_else(|| invalid("missing content types"))?,
        )?;
        let mut main = None;
        let mut headers = Vec::new();
        let mut footers = Vec::new();
        let mut seen = HashSet::new();
        for n in types.descendants().filter(|n| {
            n.has_tag_name((
                "http://schemas.openxmlformats.org/package/2006/content-types",
                "Override",
            ))
        }) {
            let name = n
                .attribute("PartName")
                .unwrap_or_default()
                .trim_start_matches('/');
            if !seen.insert(name) {
                return Err(invalid("duplicate override"));
            }
            let mime = n.attribute("ContentType").unwrap_or_default();
            let kind = match mime {
                "application/vnd.ms-word.document.macroEnabled.main+xml"
                | "application/vnd.ms-word.template.macroEnabledTemplate.main+xml" => "document.main+xml",
                _ => mime.strip_prefix(CONTENTTYPE).unwrap_or_default(),
            };
            match kind {
                "document.main+xml" | "template.main+xml" => {
                    if main.replace(name.to_owned()).is_some() {
                        return Err(invalid("ambiguous document"));
                    }
                }
                "header+xml" => headers.push(name.to_owned()),
                "footer+xml" => footers.push(name.to_owned()),
                _ => {}
            }
        }
        let default_main = types.descendants().any(|n| {
            n.has_tag_name((
                "http://schemas.openxmlformats.org/package/2006/content-types",
                "Default",
            )) && n.attribute("Extension") == Some("xml")
                && n.attribute("ContentType")
                    == Some(
                        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
                    )
        });
        if main.is_none()
            && default_main
            && !seen.contains("word/document.xml")
            && parts.contains_key("word/document.xml")
        {
            main = Some("word/document.xml".into());
        }
        let mut stories = vec![main.ok_or_else(|| invalid("missing document"))?];
        headers.sort();
        footers.sort();
        stories.extend(headers);
        stories.extend(footers);
        for n in &stories {
            parse(parts.get(n).ok_or_else(|| invalid("missing story"))?)?;
            if repair && let Some(bytes) = crate::repair::repair(&parts[n])? {
                parts.insert(n.clone(), bytes);
            }
        }
        Ok(Self {
            limits: limits.effective(),
            parts,
            stories,
            left: "${".into(),
            right: "}".into(),
        })
    }
    /// Change delimiters, e.g. `t.delimiters("[[", "]]")?`.
    pub fn delimiters(&mut self, left: &str, right: &str) -> io::Result<()> {
        if left.is_empty() || right.is_empty() {
            return Err(invalid("empty delimiters"));
        }
        self.left = left.into();
        self.right = right.into();
        Ok(())
    }
    pub(crate) fn scan<'v>(
        &self,
        data: &[u8],
        picture: bool,
        mut visit: impl FnMut(&str) -> Option<&'v str>,
    ) -> io::Result<Option<Vec<u8>>> {
        let doc = parse(data)?;
        let xml = doc.input_text();
        let mut group = 0;
        let mut spans = Vec::new();
        let split = self.left == "${" && self.right == "}";
        if self.left.contains(['<', '>']) || self.right.contains(['<', '>']) {
            return Ok(None);
        }
        for n in doc.descendants() {
            if n.tag_name().namespace() != Some(WORDNS) {
                continue;
            }
            match n.tag_name().name() {
                "p" | "br" | "tab" | "cr" => group += 1,
                "t" => {
                    if n.children().any(|c| c.is_element()) {
                        return Err(invalid("nested text element"));
                    }
                    if !split {
                        group += 1
                    }
                    let raw = &xml[n.range()];
                    let tag = raw[1..]
                        .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                        .next()
                        .unwrap_or_default();
                    let prefix = tag.strip_suffix('t').unwrap_or_default();
                    for child in n.children().filter(|c| c.is_text()) {
                        let range = child.range();
                        let text = child.text().unwrap_or_default();
                        spans.push(Span {
                            range,
                            text,
                            group,
                            prefix,
                        });
                    }
                }
                _ => {}
            }
        }
        let mut output = String::new();
        let mut source = 0;
        for nodes in spans.chunk_by(|a, b| a.group == b.group) {
            let text: String = nodes.iter().map(|n| n.text).collect();
            let (mut at, mut k, mut base, mut cursor) = (0, 0, 0, 0);
            let mut changed = false;
            while let Some(offset) = text[at..].find(&self.left) {
                let a = at + offset;
                let inner = a + self.left.len();
                let Some(size) = text[inner..].find(&self.right) else {
                    break;
                };
                let b = inner + size;
                at = b + self.right.len();
                let name = &text[inner..b];
                if name.contains(['\n', '\r']) {
                    continue;
                }
                let Some(value) = visit(name) else { continue };
                if value.len() > self.limits.entry_bytes {
                    return Err(invalid("replacement too large"));
                }
                while base + nodes[k].text.len() <= a {
                    if changed {
                        literal(&mut output, &nodes[k].text[cursor..])?;
                        changed = false
                    }
                    base += nodes[k].text.len();
                    k += 1;
                    cursor = 0
                }
                if !changed {
                    append(
                        self.limits.entry_bytes,
                        &mut output,
                        &xml[source..nodes[k].range.start],
                    )?;
                    source = nodes[k].range.end;
                    changed = true
                }
                literal(&mut output, &nodes[k].text[cursor..a - base])?;
                let prefix = nodes[k].prefix;
                if picture {
                    append(
                        self.limits.entry_bytes,
                        &mut output,
                        &format!(r#"</{prefix}t>{value}<{prefix}t xml:space="preserve">"#),
                    )?;
                } else {
                    for (i, line) in value
                        .replace("\r\n", "\n")
                        .replace('\r', "\n")
                        .split('\n')
                        .enumerate()
                    {
                        if i > 0 {
                            append(
                                self.limits.entry_bytes,
                                &mut output,
                                &format!(r#"</{prefix}t><{prefix}br/><{prefix}t xml:space="preserve">"#),
                            )?
                        }
                        literal(&mut output, line)?;
                        if output.len() > self.limits.entry_bytes {
                            return Err(crate::limits::limit("entry bytes", self.limits.entry_bytes));
                        }
                    }
                }
                while base + nodes[k].text.len() < at {
                    base += nodes[k].text.len();
                    k += 1;
                    append(
                        self.limits.entry_bytes,
                        &mut output,
                        &xml[source..nodes[k].range.start],
                    )?;
                    source = nodes[k].range.end;
                }
                cursor = at - base;
            }
            if changed {
                literal(&mut output, &nodes[k].text[cursor..])?
            }
        }
        if source == 0 {
            return Ok(None);
        }
        append(self.limits.entry_bytes, &mut output, &xml[source..])?;
        parse(output.as_bytes())?;
        Ok(Some(output.into_bytes()))
    }
    /// Discover exact names in story order, e.g. `t.variables()?`.
    pub fn variables(&self) -> io::Result<Vec<(String, usize)>> {
        let mut out: Vec<(String, usize)> = Vec::new();
        let mut index = HashMap::new();
        for n in &self.stories {
            let mut record = |name: &str| {
                let i = *index.entry(name.to_owned()).or_insert_with(|| {
                    out.push((name.into(), 0));
                    out.len() - 1
                });
                out[i].1 += 1;
            };
            if self.left != "${" || self.right != "}" {
                if self.left.contains(['<', '>']) || self.right.contains(['<', '>']) {
                    continue;
                }
                let mut text = std::str::from_utf8(&self.parts[n]).map_err(|_| invalid("invalid story"))?;
                let mut found = 0;
                while let Some((_, rest)) = text.split_once(&self.left) {
                    let Some((key, tail)) = rest.split_once(&self.right) else {
                        break;
                    };
                    text = tail;
                    if !key.contains(['\n', '\r']) {
                        record(key);
                        found += 1;
                        if found > 1_000_000 {
                            return Err(invalid("variable limit"));
                        }
                    }
                }
            } else {
                self.scan(&self.parts[n], false, |name| {
                    record(name);
                    None
                })?;
            }
        }
        Ok(out)
    }
    /// Set a literal value per story. Use `t.set_value("x", "value", -1)?` for all occurrences.
    pub fn set_value(&mut self, name: &str, value: &str, limit: i64) -> io::Result<()> {
        if limit < -1 {
            return Err(invalid("invalid replacement limit"));
        }
        let key = name
            .strip_prefix(&self.left)
            .and_then(|s| s.strip_suffix(&self.right))
            .unwrap_or(name);
        let expanded;
        let value = if limit > 0 {
            expanded = finite_value(
                self.limits.entry_bytes,
                value,
                &format!("{}{key}{}", self.left, self.right),
            )?;
            &expanded
        } else {
            value
        };
        let mut edits = Vec::new();
        let mut total: usize = self.parts.values().map(Vec::len).sum();
        for n in &self.stories {
            let mut count = 0;
            if let Some(bytes) = self.scan(&self.parts[n], false, |s| {
                if s == key && (limit < 0 || count < limit) {
                    count += 1;
                    Some(value)
                } else {
                    None
                }
            })? {
                total = total - self.parts[n].len() + bytes.len();
                if total > MAX {
                    return Err(invalid("archive exceeds 128 MiB"));
                }
                edits.push((n.clone(), bytes));
            }
        }
        self.parts.extend(edits);
        Ok(())
    }
    /// Finish a copy of the package, e.g. `let bytes=t.save()?;`.
    pub fn save(&self) -> io::Result<Vec<u8>> {
        let data = pack(&self.parts)?;
        if data.len() > self.limits.output_bytes {
            return Err(crate::limits::limit("output bytes", self.limits.output_bytes));
        }
        Ok(data)
    }
}
impl Template {
    fn repeat(
        &mut self,
        outer: Range<usize>,
        inner: Range<usize>,
        count: usize,
        index: bool,
    ) -> io::Result<()> {
        let key = &self.stories[0];
        let data = &self.parts[key];
        let doc = parse(data)?;
        let xml = doc.input_text();
        let unit = &xml[inner.clone()];
        let remaining = self.limits.entry_bytes.saturating_sub(data.len() - outer.len());
        if count > 1_000_000 || unit.len().saturating_mul(count) > remaining {
            return Err(invalid("clone expansion limit"));
        }
        let mut positions = Vec::new();
        let mut nodes = 0usize;
        for n in doc
            .descendants()
            .filter(|n| n.range().start >= inner.start && n.range().end <= inner.end)
        {
            nodes += 1;
            if !index || !n.is_text() || !n.parent().is_some_and(|p| p.has_tag_name((WORDNS, "t"))) {
                continue;
            }
            let raw = &xml[n.range()];
            let mut at = 0;
            while let Some(a) = raw[at..].find(&self.left) {
                let begin = at + a + self.left.len();
                let Some(size) = raw[begin..].find(&self.right) else {
                    break;
                };
                let end = begin + size;
                at = end + self.right.len();
                let pos = begin + raw[begin..end].find(':').unwrap_or(size);
                positions.push(n.range().start - inner.start + pos)
            }
        }
        if nodes.saturating_mul(count) > 1_000_000 {
            return Err(invalid("clone node limit"));
        }
        let mut result = String::new();
        append(self.limits.entry_bytes, &mut result, &xml[..outer.start])?;
        if !unit.is_empty() {
            for i in 1..=count {
                let mut start = 0;
                let suffix = format!("#{i}");
                for &pos in &positions {
                    append(self.limits.entry_bytes, &mut result, &unit[start..pos])?;
                    append(self.limits.entry_bytes, &mut result, &suffix)?;
                    start = pos
                }
                append(self.limits.entry_bytes, &mut result, &unit[start..])?
            }
        }
        append(self.limits.entry_bytes, &mut result, &xml[outer.end..])?;
        parse(result.as_bytes())?;
        self.parts.insert(key.clone(), result.into_bytes());
        Ok(())
    }
    /// Repeat a paragraph block, returning whether it was found, e.g. `t.clone_block("group",2,true)?`.
    pub fn clone_block(&mut self, name: &str, count: usize, index: bool) -> io::Result<bool> {
        if let Some((outer, inner)) = self.block_ranges(name)? {
            self.repeat(outer, inner, count, index)?;
            return Ok(true);
        }
        Ok(false)
    }
    fn block_ranges(&self, name: &str) -> io::Result<Option<(Range<usize>, Range<usize>)>> {
        let doc = parse(&self.parts[&self.stories[0]])?;
        let close = format!("/{name}");
        let mut first: Option<roxmltree::Node<'_, '_>> = None;
        for p in doc.descendants().filter(|p| p.has_tag_name((WORDNS, "p"))) {
            let text = paragraph_text(p);
            let Some(inner) = text
                .strip_prefix(&self.left)
                .and_then(|v| v.strip_suffix(&self.right))
            else {
                continue;
            };
            if inner.eq_ignore_ascii_case(name) {
                if first.replace(p).is_some() {
                    return Err(invalid("nested block markers"));
                }
            } else if inner.eq_ignore_ascii_case(&close) {
                let f = first.ok_or_else(|| invalid("missing block start"))?;
                if f.parent() != p.parent() || f.range().end > p.range().start {
                    return Err(invalid("invalid block markers"));
                }
                let outer = f.range().start..p.range().end;
                let inner = f.range().end..p.range().start;
                return Ok(Some((outer, inner)));
            }
        }
        if first.is_some() {
            return Err(invalid("unclosed block"));
        }
        Ok(None)
    }

    /// Return the original interior XML without removing the marker paragraphs.
    pub fn block_xml(&self, name: &str) -> io::Result<Option<&str>> {
        let Some((_, inner)) = self.block_ranges(name)? else {
            return Ok(None);
        };
        std::str::from_utf8(&self.parts[&self.stories[0]][inner])
            .map(Some)
            .map_err(|_| invalid("invalid block"))
    }
    /// Replace a block and both markers with application-supplied trusted Word XML.
    pub fn replace_block_xml(&mut self, name: &str, trusted_xml: &str) -> io::Result<()> {
        if let Some((outer, _)) = self.block_ranges(name)? {
            self.patch_main(outer, trusted_xml)?;
        }
        Ok(())
    }
    /// Render one block per set of literal values. Unspecified names remain in each copy.
    pub fn fill_block(&mut self, name: &str, rows: &[&[(&str, &str)]]) -> io::Result<()> {
        let Some((outer, inner)) = self.block_ranges(name)? else {
            return Ok(());
        };
        let data = &self.parts[&self.stories[0]];
        if rows.len() > 1_000_000 || inner.len().saturating_mul(rows.len()) > self.limits.entry_bytes {
            return Err(invalid("block expansion limit"));
        }
        let doc = parse(data)?;
        let parent = doc
            .descendants()
            .find(|el| el.range().start == outer.start && el.has_tag_name((WORDNS, "p")))
            .and_then(|el| el.parent())
            .ok_or_else(|| invalid("block parent"))?;
        let mut start = String::from("<block");
        for ns in parent.namespaces() {
            start.push_str(" xmlns");
            if let Some(prefix) = ns.name() {
                start.push(':');
                start.push_str(prefix);
            }
            start.push_str("=\"");
            literal(&mut start, ns.uri())?;
            start.push('"');
        }
        start.push('>');
        let end = "</block>";
        let unit = format!("{start}{}{end}", &doc.input_text()[inner]);
        if unit.len().saturating_mul(rows.len()) > 128 << 20 {
            return Err(invalid("block work limit"));
        }
        let mut result = String::new();
        for row in rows {
            let values: HashMap<_, _> = row.iter().copied().collect();
            let rendered = self.scan(unit.as_bytes(), false, |k| values.get(k).copied())?;
            let copy = rendered.as_deref().unwrap_or(unit.as_bytes());
            let xml = std::str::from_utf8(copy).map_err(|_| invalid("invalid block"))?;
            append(
                self.limits.entry_bytes,
                &mut result,
                &xml[start.len()..xml.len() - end.len()],
            )?;
        }
        self.patch_main(outer, &result)
    }
    /// Clone a row and its vertical continuations, e.g. `t.clone_row("x",3)?`.
    pub fn clone_row(&mut self, name: &str, count: usize) -> io::Result<()> {
        self.rows(name, count, false)
    }
    /// Delete a row and implicit continuations, retaining the grid for a row with properties, e.g. `t.delete_row("x")?`.
    pub fn delete_row(&mut self, name: &str) -> io::Result<()> {
        self.rows(name, 0, true)
    }
    fn rows(&mut self, name: &str, count: usize, remove: bool) -> io::Result<()> {
        let doc = parse(&self.parts[&self.stories[0]])?;
        let marker = format!("{}{name}{}", self.left, self.right);
        let row = doc
            .descendants()
            .find(|p| p.has_tag_name((WORDNS, "p")) && paragraph_text(*p).contains(&marker))
            .and_then(|p| p.ancestors().find(|r| r.has_tag_name((WORDNS, "tr"))))
            .ok_or_else(|| invalid("no matching table row"))?;
        let table = row
            .parent()
            .filter(|p| p.has_tag_name((WORDNS, "tbl")))
            .ok_or_else(|| invalid("no enclosing table"))?;
        let mut range = row.range();
        let mut others = false;
        let merge = |r: roxmltree::Node<'_, '_>, restart: bool| {
            r.children()
                .filter(|c| c.has_tag_name((WORDNS, "tc")))
                .flat_map(|c| c.children())
                .filter(|p| p.has_tag_name((WORDNS, "tcPr")))
                .flat_map(|p| p.children())
                .any(|m| {
                    m.has_tag_name((WORDNS, "vMerge"))
                        && (m.attribute((WORDNS, "val")) == Some("restart")) == restart
                        && (restart || !remove || m.attribute((WORDNS, "val")).is_none())
                })
        };
        let restart = merge(row, true);
        for r in table.children().filter(|n| n.has_tag_name((WORDNS, "tr"))) {
            if r == row {
                continue;
            }
            if r.range().start > range.start {
                if restart && merge(r, false) {
                    range.end = r.range().end;
                    continue;
                }
                others = true;
                break;
            }
            others = true
        }
        if remove && !others && !row.children().any(|n| n.has_tag_name((WORDNS, "trPr"))) {
            let full = table.range();
            return self.repeat(full, 0..0, 0, false);
        }
        self.repeat(range.clone(), range, count, true)
    }
}
fn paragraph_text(p: roxmltree::Node<'_, '_>) -> String {
    p.descendants()
        .filter(|c| {
            c.has_tag_name((WORDNS, "t")) && c.ancestors().find(|a| a.has_tag_name((WORDNS, "p"))) == Some(p)
        })
        .filter_map(|c| c.text())
        .collect()
}
impl Template {
    /// Apply replacements in one pass atomically, e.g. `t.set_values(&[("city", "Paris")])?`.
    pub fn set_values(&mut self, values: &[(&str, &str)]) -> io::Result<()> {
        let mut pairs = std::collections::HashMap::new();
        for &(name, value) in values {
            let key = name
                .strip_prefix(&self.left)
                .and_then(|s| s.strip_suffix(&self.right))
                .unwrap_or(name);
            pairs.insert(key, value);
        }
        let mut edits = Vec::new();
        let mut total: usize = self.parts.values().map(Vec::len).sum();
        for n in &self.stories {
            if let Some(bytes) = self.scan(&self.parts[n], false, |key| pairs.get(key).copied())? {
                total = total - self.parts[n].len() + bytes.len();
                if total > MAX {
                    return Err(invalid("archive exceeds 128 MiB"));
                }
                edits.push((n.clone(), bytes));
            }
        }
        self.parts.extend(edits);
        Ok(())
    }
}

impl Template {
    /// Apply a trusted transformer to each story atomically. Capture stylesheet and parameters
    /// in the closure. Disable external resources and extensions in the application's engine.
    pub fn transform_stories(
        &mut self,
        mut transform: impl FnMut(&str) -> io::Result<String>,
    ) -> io::Result<()> {
        let mut size = self.parts.values().map(Vec::len).sum::<usize>();
        let mut edits = Vec::new();
        for name in &self.stories {
            let src = &self.parts[name];
            let doc = parse(src)?;
            let result = transform(doc.input_text())?;
            if result.len() > self.limits.entry_bytes {
                return Err(invalid("transformed part limit"));
            }
            size = size - src.len() + result.len();
            if size > MAX {
                return Err(invalid("transformed archive limit"));
            }
            if parse(result.as_bytes())?.root_element().tag_name() != doc.root_element().tag_name() {
                return Err(invalid("transformed story has a different root"));
            }
            edits.push((name.clone(), result.into_bytes()));
        }
        self.parts.extend(edits);
        Ok(())
    }
}

fn finite_value(max: usize, value: &str, marker: &str) -> io::Result<String> {
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if out.len() >= max {
            return Err(invalid("finite value limit"));
        }
        if c != '\\' && c != '$' {
            out.push(c);
            continue;
        }
        if c == '\\'
            && let Some(ch) = chars.next_if(|v| matches!(v, '\\' | '$'))
        {
            out.push(ch);
            continue;
        }
        let mut rest = chars.clone();
        let braced = c == '$' && rest.next_if_eq(&'{').is_some();
        let Some(first) = rest.next_if(char::is_ascii_digit) else {
            out.push(c);
            continue;
        };
        let second = rest.next_if(char::is_ascii_digit);
        if braced && rest.next_if_eq(&'}').is_none() {
            out.push(c);
            continue;
        }
        chars = rest;
        if first == '0' && second.unwrap_or('0') == '0' {
            append(max, &mut out, marker)?;
        }
    }
    Ok(out)
}

impl Template {
    /// Substitute names in one pass. Missing values become empty strings.
    pub fn set_parallel(&mut self, names: &[&str], values: &[&str]) -> io::Result<()> {
        if names.len() > 1_000_000 {
            return Err(invalid("replacement count"));
        }
        let pairs: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, &k)| (k, values.get(i).copied().unwrap_or_default()))
            .collect();
        self.set_values(&pairs)
    }
    /// Apply the same literal value to every name.
    pub fn set_common(&mut self, names: &[&str], value: &str) -> io::Result<()> {
        if names.len() > 1_000_000 {
            return Err(invalid("replacement count"));
        }
        let pairs: Vec<_> = names.iter().map(|&k| (k, value)).collect();
        self.set_values(&pairs)
    }
}

impl Template {
    /// Clone a row group per record and fill its indexed placeholders in one pass.
    /// Missing fields keep their indexed names. Replacement text is literal.
    pub fn fill_rows(&mut self, name: &str, rows: &[&[(&str, &str)]]) -> io::Result<()> {
        let mut next = Self {
            limits: self.limits,
            parts: self.parts.clone(),
            stories: self.stories.clone(),
            left: self.left.clone(),
            right: self.right.clone(),
        };
        next.clone_row(name, rows.len())?;
        let mut fields = 0usize;
        let mut values = Vec::new();
        for row in rows {
            fields = fields.saturating_add(row.len());
            if fields > 1_000_000 {
                return Err(invalid("row field limit"));
            }
            values.push(row.iter().copied().collect::<HashMap<_, _>>());
        }
        let mut size = next.parts.values().map(Vec::len).sum::<usize>();
        for part in &next.stories {
            let src = &next.parts[part];
            if let Some(out) = next.scan(src, false, |key| {
                let (key, suffix) = key.rsplit_once('#')?;
                if suffix.starts_with(['0', '+']) {
                    return None;
                }
                let n = suffix.parse::<usize>().ok()?.checked_sub(1)?;
                values.get(n)?.get(key).copied()
            })? {
                size = size - src.len() + out.len();
                if size > MAX {
                    return Err(invalid("row output limit"));
                }
                next.parts.insert(part.clone(), out);
            }
        }
        self.parts = next.parts;
        Ok(())
    }
}
