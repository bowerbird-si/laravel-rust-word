use crate::{Document, Font, docx::invalid};
use std::io;
impl Document {
    /// Import RTF groups, e.g. `Document::from_rtf(bytes)?`.
    pub fn from_rtf(bytes: &[u8]) -> io::Result<Self> {
        Self::from_rtf_with_limits(bytes, Default::default())
    }
    /// Read RTF with custom input and group-depth ceilings.
    pub fn from_rtf_with_limits(bytes: &[u8], limits: crate::PackageLimits) -> io::Result<Self> {
        let limits = limits.effective();
        if bytes.len() > limits.input_bytes {
            return Err(crate::limits::limit("input bytes", limits.input_bytes));
        }
        if !bytes.starts_with(br"{\rtf1") {
            if let Ok(v) = std::str::from_utf8(bytes)
                && !v.contains(['{', '}', '\\', '\0'])
            {
                let mut d = Document::default();
                crate::limits::Budget::new(limits).charge(2, v.len())?;
                d.section().text(v);
                return Ok(d);
            }
            return Err(invalid("invalid RTF"));
        }
        let mut reader = Reader {
            budget: crate::limits::Budget::new(limits),
            ..Default::default()
        };
        reader.budget.charge(1, 0)?;
        reader.doc.section().paragraph();
        reader.read(bytes, limits.depth)?;
        Ok(reader.doc)
    }
}
#[derive(Clone)]
struct State {
    font: Font,
    skip: bool,
    uc: usize,
    encoding: &'static encoding_rs::Encoding,
}
impl Default for State {
    fn default() -> Self {
        Self {
            font: Font::default(),
            skip: false,
            uc: 1,
            encoding: encoding_rs::WINDOWS_1252,
        }
    }
}
#[derive(Default)]
struct Reader {
    doc: Document,
    state: State,
    units: Vec<u16>,
    fallback: usize,
    budget: crate::limits::Budget,
}
impl Reader {
    fn emit(&mut self, c: u16) {
        if self.state.skip {
            return;
        }
        if self.fallback > 0 {
            self.fallback -= 1
        } else {
            self.units.push(c)
        }
    }
    fn byte(&mut self, b: u8) {
        if b < 128 {
            self.emit(u16::from(b))
        } else {
            let buf = [b];
            let (text, _) = self.state.encoding.decode_without_bom_handling(&buf);
            for u in text.encode_utf16() {
                self.emit(u)
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        if !self.units.is_empty() {
            let text = crate::reader::clean_text(String::from_utf16_lossy(&self.units));
            self.budget.charge(1, text.len())?;
            let p = self
                .doc
                .sections
                .last_mut()
                .and_then(|s| s.paragraphs.last_mut())
                .ok_or_else(|| invalid("missing RTF paragraph"))?;
            p.push(&text, self.state.font.clone());
            self.units.clear()
        }
        Ok(())
    }
    fn read(&mut self, b: &[u8], depth: usize) -> io::Result<()> {
        let mut i = 0;
        let mut stack = Vec::new();
        let mut row: Option<RtfRow> = None;
        let mut story: Option<RtfStory> = None;
        while i < b.len() {
            let c = b[i];
            i += 1;
            if i > 1 && stack.is_empty() {
                if c.is_ascii_whitespace() {
                    continue;
                }
                return Err(invalid("trailing RTF content"));
            }
            match c {
                b'{' => {
                    if stack.len() >= depth {
                        return Err(crate::limits::limit("depth", depth));
                    }
                    self.flush()?;
                    self.fallback = 0;
                    stack.push(self.state.clone())
                }
                b'}' => {
                    self.flush()?;
                    self.fallback = 0;
                    if story.as_ref().is_some_and(|s| s.depth == stack.len())
                        && let Some(s) = story.take()
                    {
                        if row.is_some() {
                            return Err(invalid("unfinished RTF row"));
                        }
                        s.end(
                            self.doc
                                .sections
                                .last_mut()
                                .ok_or_else(|| invalid("missing story"))?,
                        )?;
                    }
                    self.state = stack.pop().ok_or_else(|| invalid("unmatched RTF group"))?
                }
                b'\r' | b'\n' => {}
                b'\\' => {
                    let sym = *b.get(i).ok_or_else(|| invalid("truncated control"))?;
                    i += 1;
                    match sym {
                        b'{' | b'}' | b'\\' => self.byte(sym),
                        b'*' => self.state.skip = true,
                        b'_' => self.emit(0x2011),
                        b'~' => self.emit(160),
                        b'\'' => {
                            let v = b
                                .get(i..i + 2)
                                .and_then(|s| std::str::from_utf8(s).ok())
                                .and_then(|s| u8::from_str_radix(s, 16).ok())
                                .ok_or_else(|| invalid("invalid RTF hex"))?;
                            i += 2;
                            self.byte(v)
                        }
                        _ if sym.is_ascii_alphabetic() => {
                            let start = i - 1;
                            while b.get(i).is_some_and(u8::is_ascii_alphabetic) {
                                i += 1
                            }
                            if i - start > 32 {
                                return Err(invalid("RTF control length"));
                            }
                            let word = &b[start..i];
                            let start = i;
                            if b.get(i) == Some(&b'-') {
                                i += 1
                            }
                            while b.get(i).is_some_and(u8::is_ascii_digit) {
                                i += 1
                            }
                            if i - start > 11 {
                                return Err(invalid("RTF number length"));
                            }
                            let has = i > start;
                            let n = if has {
                                std::str::from_utf8(&b[start..i])
                                    .ok()
                                    .and_then(|s| s.parse::<i32>().ok())
                                    .ok_or_else(|| invalid("RTF number"))?
                            } else {
                                1
                            };
                            if b.get(i) == Some(&b' ') {
                                i += 1
                            }
                            if word == b"bin" {
                                if !has || n < 0 || n as usize > b.len() - i {
                                    return Err(invalid("RTF binary length"));
                                }
                                i += n as usize;
                                continue;
                            }
                            if word == b"shptxt" {
                                self.state.skip = false;
                            }
                            if self.state.skip {
                                continue;
                            }
                            match word {
                                b"rquote" => self.emit(0x2019),
                                b"lquote" => self.emit(0x2018),
                                b"ldblquote" => self.emit(0x201c),
                                b"rdblquote" => self.emit(0x201d),
                                b"emdash" => self.emit(0x2014),
                                b"endash" => self.emit(0x2013),
                                b"bullet" => self.emit(0x2022),
                                b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"pict" | b"object"
                                | b"fldinst" | b"generator" | b"listtable" | b"listoverridetable"
                                | b"datastore" | b"xmlnstbl" => {
                                    self.flush()?;
                                    self.state.skip = true
                                }
                                b"header" | b"footer" | b"headerf" | b"footerf" | b"headerl" | b"footerl"
                                | b"footnote" => {
                                    if story.is_some() || row.is_some() {
                                        return Err(invalid("nested RTF story"));
                                    }
                                    self.flush()?;
                                    let s = self
                                        .doc
                                        .sections
                                        .last_mut()
                                        .ok_or_else(|| invalid("missing RTF section"))?;
                                    story = Some(RtfStory {
                                        kind: String::from_utf8_lossy(word).into_owned(),
                                        depth: stack.len(),
                                        start: s.paragraphs.len(),
                                    });
                                    s.paragraph();
                                    self.budget.charge(1, 0)?;
                                }
                                b"trowd" => {
                                    self.flush()?;
                                    if row.is_some() {
                                        return Err(invalid("nested RTF table"));
                                    }
                                    let s = self
                                        .doc
                                        .sections
                                        .last_mut()
                                        .ok_or_else(|| invalid("missing RTF section"))?;
                                    if s.paragraphs.last().is_none_or(|p| !p.runs.is_empty()) {
                                        s.paragraph();
                                    }
                                    row = Some(RtfRow {
                                        start: s.paragraphs.len() - 1,
                                        ..Default::default()
                                    });
                                    self.budget.charge(1, 0)?;
                                }
                                b"cellx" => {
                                    if let Some(row) = &mut row {
                                        if n < 0 || row.widths.len() > 65535 {
                                            return Err(invalid("RTF row width"));
                                        }
                                        let right = n as u32;
                                        row.widths.push(right.saturating_sub(row.right));
                                        row.right = right;
                                        self.budget.charge(1, 0)?;
                                    }
                                }
                                b"cell" => {
                                    self.flush()?;
                                    if let Some(row) = &mut row {
                                        row.cell(
                                            self.doc
                                                .sections
                                                .last_mut()
                                                .ok_or_else(|| invalid("missing RTF section"))?,
                                        )?;
                                        self.budget.charge(1, 0)?;
                                    } else {
                                        self.emit(9);
                                    }
                                }
                                b"row" => {
                                    self.flush()?;
                                    let s = self
                                        .doc
                                        .sections
                                        .last_mut()
                                        .ok_or_else(|| invalid("missing RTF section"))?;
                                    if let Some(row) = row.take() {
                                        row.finish(s)?;
                                    } else {
                                        s.paragraph();
                                    }
                                    self.budget.charge(1, 0)?;
                                }
                                b"qc" | b"sa" => {
                                    let p = self
                                        .doc
                                        .sections
                                        .last_mut()
                                        .and_then(|s| s.paragraphs.last_mut())
                                        .ok_or_else(|| invalid("missing RTF paragraph"))?;
                                    if word == b"qc" {
                                        p.format.alignment = "center".into();
                                    } else {
                                        p.format.after = Some(n);
                                    }
                                }
                                b"ansicpg" => {
                                    if !(1250..=1258).contains(&n) {
                                        return Err(invalid("unsupported RTF code page"));
                                    }
                                    self.state.encoding =
                                        encoding_rs::Encoding::for_label(format!("windows-{n}").as_bytes())
                                            .ok_or_else(|| invalid("invalid code page"))?
                                }
                                b"uc" => {
                                    if !has || !(0..=32767).contains(&n) {
                                        return Err(invalid("invalid fallback count"));
                                    }
                                    self.state.uc = n as usize
                                }
                                b"u" => {
                                    if !has || !(-32768..=65535).contains(&n) {
                                        return Err(invalid("invalid Unicode unit"));
                                    }
                                    self.fallback = 0;
                                    self.emit(n as u16);
                                    self.fallback = self.state.uc
                                }
                                b"line" => self.emit(10),
                                b"tab" => self.emit(9),
                                b"par" | b"sect" => {
                                    self.flush()?;
                                    if word == b"sect" {
                                        if story.is_some() || row.is_some() {
                                            return Err(invalid("unfinished RTF story"));
                                        }
                                        self.doc.section();
                                    }
                                    self.doc
                                        .sections
                                        .last_mut()
                                        .ok_or_else(|| invalid("missing section"))?
                                        .paragraph();
                                    self.budget.charge(1, 0)?
                                }
                                b"plain" | b"b" | b"i" | b"strike" | b"ul" | b"ulnone" | b"fs" => {
                                    self.flush()?;
                                    let f = &mut self.state.font;
                                    match word {
                                        b"plain" => *f = Font::default(),
                                        b"b" => f.bold = Some(n != 0),
                                        b"i" => f.italic = Some(n != 0),
                                        b"strike" => f.strike = Some(n != 0),
                                        b"fs" => f.size = Some(f64::from(n) / 2.),
                                        _ => f.underline = (word == b"ul" && n != 0).then(|| "single".into()),
                                    }
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
                _ => self.byte(c),
            }
        }
        if !stack.is_empty() || row.is_some() || story.is_some() {
            return Err(invalid("unclosed RTF group"));
        }
        Ok(())
    }
}

#[derive(Default)]
struct RtfRow {
    start: usize,
    widths: Vec<u32>,
    right: u32,
    cells: Vec<crate::Cell>,
}
impl RtfRow {
    fn cell(&mut self, s: &mut crate::Section) -> io::Result<()> {
        if self.start > s.paragraphs.len() || self.cells.len() > 65535 {
            return Err(invalid("RTF cell limit"));
        }
        let mut content = s.paragraphs.split_off(self.start);
        if content.len() > 1 && content.last().is_some_and(|p| p.runs.is_empty()) {
            content.pop();
        }
        self.cells.push(crate::Cell {
            content,
            width: self.widths.get(self.cells.len()).copied().unwrap_or_default(),
            ..Default::default()
        });
        s.paragraph();
        Ok(())
    }
    fn finish(mut self, s: &mut crate::Section) -> io::Result<()> {
        if self.start >= s.paragraphs.len() {
            return Err(invalid("missing RTF table"));
        }
        if s.paragraphs.len() > self.start + 1 || !s.paragraphs[self.start].runs.is_empty() {
            self.cell(s)?;
        }
        s.paragraphs.truncate(self.start);
        if s.paragraphs.last().is_none_or(|p| p.table.is_none()) {
            s.paragraph().table = Some(Box::default());
        }
        s.paragraphs
            .last_mut()
            .and_then(|p| p.table.as_mut())
            .ok_or_else(|| invalid("missing table"))?
            .rows
            .push(self.cells);
        s.paragraph();
        Ok(())
    }
}
struct RtfStory {
    kind: String,
    depth: usize,
    start: usize,
}
impl RtfStory {
    fn end(self, s: &mut crate::Section) -> io::Result<()> {
        if self.start == 0 || self.start > s.paragraphs.len() {
            return Err(invalid("invalid RTF story"));
        }
        let mut content = s.paragraphs.split_off(self.start);
        if content.len() > 1 && content.last().is_some_and(|p| p.runs.is_empty()) {
            content.pop();
        }
        match self.kind.as_str() {
            "header" => s.header.extend(content),
            "footer" => s.footer.extend(content),
            "headerf" => s.first_header.extend(content),
            "footerf" => s.first_footer.extend(content),
            "headerl" => s.even_header.extend(content),
            "footerl" => s.even_footer.extend(content),
            "footnote" => {
                let mut note = crate::Paragraph::default();
                for (i, p) in content.into_iter().enumerate() {
                    if i > 0 {
                        note.line_break();
                    }
                    note.runs.extend(p.runs);
                }
                let p = s.paragraphs.last_mut().ok_or_else(|| invalid("RTF note"))?;
                p.push("", Font::default());
                if let Some(r) = p.runs.last_mut() {
                    r.note = Some(Box::new(crate::Note {
                        runs: note.runs,
                        ..Default::default()
                    }));
                }
            }
            _ => {}
        }
        Ok(())
    }
}
