use crate::{
    Document, Font,
    docx::{MAX, invalid},
};
use std::{fmt::Write, io};
impl Document {
    /// Serialize RTF with signed UTF-16 code units, e.g. `doc.rtf()?`.
    pub fn rtf(&self) -> io::Result<String> {
        let mut out =
            String::from(r"{\rtf1\ansi\ansicpg1252\uc1{\fonttbl{\f0 Arial;}}{\colortbl;}\deflang1036");
        for (i, s) in self.sections.iter().enumerate() {
            if i > 0 {
                out.push_str(r"\sect")
            }
            let p = &s.page;
            let [t, r, b, l] = p.margins;
            out.push_str(&format!(r"\sectd\pgwsxn{}\pghsxn{}\margtsxn{t}\margrsxn{r}\margbsxn{b}\marglsxn{l}\headery720\footery720\guttersxn0",p.width,p.height));
            for p in &s.paragraphs {
                out.push_str(r"\pard\nowidctlpar");
                if p.runs.len() > 1 {
                    out.push('{')
                }
                for r in &p.runs {
                    out.push_str(r"{\cf0\f0");
                    let f = &r.font;
                    if let Some(size) = f.size.filter(|v| (0.5..=819.).contains(v)) {
                        out.push_str(&format!(r"\fs{}", (size * 2.) as u16))
                    }
                    if f.bold == Some(true) {
                        out.push_str(r"\b")
                    }
                    if f.italic == Some(true) {
                        out.push_str(r"\i")
                    }
                    if f.strike == Some(true) {
                        out.push_str(r"\strike")
                    }
                    if f.underline.is_some() {
                        out.push_str(r"\ul")
                    }
                    out.push(' ');
                    for u in r.text.encode_utf16() {
                        match u {
                            92 | 123 | 125 => {
                                out.push('\\');
                                out.push(u as u8 as char)
                            }
                            10 => out.push_str(r"\line "),
                            9 => out.push_str(r"\tab "),
                            32..=126 => out.push(u as u8 as char),
                            _ => write!(out, r"\u{}?", u as i16).map_err(io::Error::other)?,
                        }
                        if out.len() > MAX {
                            return Err(invalid("RTF output limit"));
                        }
                    }
                    out.push('}');
                }
                if p.runs.len() > 1 {
                    out.push('}')
                }
                out.push_str(r"\par");
                if out.len() > MAX {
                    return Err(invalid("RTF output limit"));
                }
            }
        }
        out.push('}');
        Ok(out)
    }
    /// Import RTF groups, e.g. `Document::from_rtf(bytes)?`.
    pub fn from_rtf(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > 32 << 20 || !bytes.starts_with(br"{\rtf1") {
            return Err(invalid("invalid RTF"));
        }
        let mut reader = Reader::default();
        reader.doc.section().paragraph();
        reader.read(bytes)?;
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
    nodes: usize,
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
            let p = self
                .doc
                .sections
                .last_mut()
                .and_then(|s| s.paragraphs.last_mut())
                .ok_or_else(|| invalid("missing RTF paragraph"))?;
            p.push(&String::from_utf16_lossy(&self.units), self.state.font.clone());
            self.nodes += 1;
            self.units.clear()
        }
        Ok(())
    }
    fn read(&mut self, b: &[u8]) -> io::Result<()> {
        let mut i = 0;
        let mut stack = Vec::new();
        while i < b.len() {
            if self.nodes >= 1_000_000 {
                return Err(invalid("RTF node limit"));
            }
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
                    if stack.len() >= 128 {
                        return Err(invalid("RTF depth limit"));
                    }
                    self.flush()?;
                    self.fallback = 0;
                    stack.push(self.state.clone())
                }
                b'}' => {
                    self.flush()?;
                    self.fallback = 0;
                    self.state = stack.pop().ok_or_else(|| invalid("unmatched RTF group"))?
                }
                b'\r' | b'\n' => {}
                b'\\' => {
                    let sym = *b.get(i).ok_or_else(|| invalid("truncated control"))?;
                    i += 1;
                    match sym {
                        b'{' | b'}' | b'\\' => self.byte(sym),
                        b'*' => self.state.skip = true,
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
                            if self.state.skip {
                                continue;
                            }
                            match word {
                                b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"pict" | b"object"
                                | b"fldinst" | b"generator" | b"header" | b"footer" | b"listtable"
                                | b"listoverridetable" | b"datastore" | b"xmlnstbl" => {
                                    self.flush()?;
                                    self.state.skip = true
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
                                b"tab" | b"cell" => self.emit(9),
                                b"par" | b"row" | b"sect" => {
                                    self.flush()?;
                                    if word == b"sect" {
                                        self.doc.section();
                                    }
                                    self.doc
                                        .sections
                                        .last_mut()
                                        .ok_or_else(|| invalid("missing section"))?
                                        .paragraph();
                                    self.nodes += 1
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
        if !stack.is_empty() {
            return Err(invalid("unclosed RTF group"));
        }
        Ok(())
    }
}
