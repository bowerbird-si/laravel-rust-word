use crate::{
    Document, Field, Paragraph, Picture, Run,
    docx::{MAX, invalid},
};
use std::{fmt::Write, io};
struct RichWriter<'a> {
    names: std::collections::HashMap<&'a str, usize>,
    numbers: &'a [crate::Numbering],
    instances: crate::numbering::Instances,
    used: std::collections::BTreeMap<usize, (usize, u8)>,
    body: String,
    fonts: Vec<String>,
    colors: Vec<String>,
    reset: bool,
}
fn text(x: &mut String, s: &str) -> io::Result<()> {
    for c in s.chars() {
        if x.len() >= MAX {
            return Err(invalid("RTF output limit"));
        }
        match c {
            '{' | '}' | '\\' => {
                x.push('\\');
                x.push(c);
            }
            '\n' => x.push_str(r"{\line}"),
            '\t' => x.push_str(r"{\tab}"),
            ' '..='~' => x.push(c),
            _ => {
                for v in c.encode_utf16(&mut [0; 2]) {
                    write!(x, r"\u{}?", *v as i16).map_err(io::Error::other)?;
                }
            }
        }
    }
    Ok(())
}
fn index(table: &mut Vec<String>, value: &str) -> io::Result<usize> {
    if let Some(i) = table.iter().position(|v| v == value) {
        return Ok(i);
    }
    if table.len() >= 4096 {
        return Err(invalid("RTF style limit"));
    }
    table.push(value.to_owned());
    Ok(table.len() - 1)
}
impl Document {
    /// Serialize RTF with signed UTF-16 code units, e.g. `doc.rtf()?`.
    pub fn rtf(&self) -> io::Result<String> {
        self.check_numbering()?;
        let mut w = RichWriter {
            names: crate::numbering::index(&self.numbering),
            numbers: &self.numbering,
            instances: Default::default(),
            used: Default::default(),
            fonts: vec!["Arial".into()],
            colors: vec![String::new()],
            reset: true,
            body: String::new(),
        };
        // Only standalone body text registers a colour in the document palette.
        for p in self.sections.iter().flat_map(|s| &s.paragraphs) {
            if p.runs.len() == 1
                && p.list.is_none()
                && p.heading.is_none()
                && let Some(c) = p.runs[0].font.colour.as_ref().filter(|v| crate::html::rgb(v))
            {
                index(&mut w.colors, c)?;
            }
        }
        for (i, s) in self.sections.iter().enumerate() {
            if i > 0 {
                w.body.push_str(r"\sect")
            }
            let p = &s.page;
            let [t, r, b, l] = p.margins;
            w.body.push_str(&format!(r"\sectd\pgwsxn{}\pghsxn{}\margtsxn{t}\margrsxn{r}\margbsxn{b}\marglsxn{l}\headery{}\footery{}\guttersxn{}",p.width,p.height,p.header_height,p.footer_height,p.gutter));
            for (name, ps) in [
                ("header", &s.header),
                ("footer", &s.footer),
                ("headerf", &s.first_header),
                ("footerf", &s.first_footer),
                ("headerl", &s.even_header),
                ("footerl", &s.even_footer),
            ] {
                if !ps.is_empty() {
                    w.body.push_str("{\\");
                    w.body.push_str(name);
                    w.blocks(ps, false, 0)?;
                    w.body.push('}');
                }
            }
            w.blocks(&s.paragraphs, false, 0)?;
        }
        let mut out = String::from(r"{\rtf1\ansi\ansicpg1252\uc1{\fonttbl");
        for (i, f) in w.fonts.iter().enumerate() {
            out.push_str(&format!(r"{{\f{i} "));
            text(&mut out, f)?;
            out.push_str(";}");
        }
        out.push_str(r"}{\colortbl;");
        for v in w.colors.iter().skip(1) {
            let n = u32::from_str_radix(v, 16).map_err(|_| invalid("RTF colour"))?;
            out.push_str(&format!(
                r"\red{}\green{}\blue{};",
                n >> 16,
                n >> 8 & 255,
                n & 255
            ));
        }
        out.push_str(r"}\deflang1036\fs20{\info{\title ");
        text(&mut out, &self.properties.title)?;
        out.push_str("}}");
        w.list_table(&mut out)?;
        if out.len() + w.body.len() + 1 > MAX {
            return Err(invalid("RTF output limit"));
        }
        out.push_str(&w.body);
        out.push('}');
        Ok(out)
    }
}
impl RichWriter<'_> {
    fn picture(&mut self, p: &Picture) -> io::Result<()> {
        let (w, h) = p.dimensions();
        if !(0.0..1e6).contains(&w) || !(0.0..1e6).contains(&h) || self.body.len() + 2 * p.bytes().len() > MAX
        {
            return Err(invalid("RTF image limit"));
        }
        let kind = if p.kind == "jpeg" { "jpegblip" } else { "pngblip" };
        self.body.push_str(&format!(
            r"{{\*\shppict{{\pict\{kind}\picscalex100\picscaley100\picwgoal{}\pichgoal{} ",
            (w * 15.).round(),
            (h * 15.).round()
        ));
        for b in p.bytes() {
            write!(self.body, "{b:02x}").map_err(io::Error::other)?;
        }
        self.body.push_str("}}");
        if !p.alt.is_empty() {
            self.body.push('{');
            text(&mut self.body, &p.alt)?;
            self.body.push('}');
        }
        Ok(())
    }
    fn runs(&mut self, runs: &[Run], depth: usize) -> io::Result<()> {
        if depth > 30 {
            return Err(invalid("RTF nesting"));
        }
        for r in runs {
            if self.body.len() > MAX {
                return Err(invalid("RTF output limit"));
            }
            if r.line_break {
                self.body.push_str(r"\pard\par");
                continue;
            }
            if let Some(note) = &r.note {
                self.body.push_str(r"{\footnote ");
                self.runs(&note.runs, depth + 1)?;
                self.body.push('}');
                continue;
            }
            let x = &mut self.body;
            if let Some(link) = &r.link {
                let href = link.destination()?;
                if href.contains('"') {
                    return Err(invalid("RTF link"));
                }
                x.push_str(r#"{\field{\*\fldinst{HYPERLINK ""#);
                text(x, &href)?;
                x.push_str(r#""}}{\fldrslt{"#);
                text(x, &r.text)?;
                x.push_str("}}}");
                continue;
            }
            let f = &r.font;
            x.push('{');
            if f.rtl {
                x.push_str(r"\rtlch");
            }
            let color = if let Some(c) = f.colour.as_ref().filter(|v| crate::html::rgb(v)) {
                self.colors.iter().position(|v| v == c).unwrap_or_default()
            } else {
                0
            };
            let font = if let Some(name) = f.name.as_ref().filter(|v| !v.is_empty() && !v.contains(';')) {
                index(&mut self.fonts, name)?
            } else {
                0
            };
            x.push_str(&format!(r"\cf{color}\f{font}"));
            if let Some(v) = f.size.filter(|v| *v > 0. && *v <= 819.) {
                x.push_str(&format!(r"\fs{}", (v * 2.) as u32));
            }
            if f.bold == Some(true) {
                x.push_str(r"\b")
            }
            if f.italic == Some(true) {
                x.push_str(r"\i")
            }
            if f.strike == Some(true) {
                x.push_str(r"\strike")
            }
            if f.underline.is_some() {
                x.push_str(r"\ul")
            }
            x.push(' ');
            text(x, &r.text)?;
            x.push('}');
        }
        Ok(())
    }
    fn blocks(&mut self, ps: &[Paragraph], cell: bool, depth: usize) -> io::Result<()> {
        if depth > 30 {
            return Err(invalid("RTF nesting"));
        }
        for p in ps {
            if self.body.len() > MAX {
                return Err(invalid("RTF output limit"));
            }
            if let Some(t) = &p.table {
                if cell {
                    self.body.push_str(r"{\plain ");
                    for (i, row) in t.rows.iter().enumerate() {
                        if i > 0 {
                            self.body.push_str(r"\line ")
                        }
                        for (j, c) in row.iter().enumerate() {
                            if j > 0 {
                                self.body.push_str(r"\tab ")
                            }
                            self.blocks(&c.content, true, depth + 1)?;
                        }
                    }
                    self.body.push('}');
                    continue;
                }
                self.body.push_str(r"\pard");
                for row in &t.rows {
                    self.body.push_str(r"\trowd");
                    let mut right = 0u64;
                    for c in row {
                        if let Some(b) = t.border.filter(|v| *v > 0) {
                            for side in ["t", "l", "b", "r"] {
                                self.body.push_str(&format!(
                                    r"\clbrdr{side}\brdrs\brdrw{}\brdrcf0",
                                    u32::from(b) * 2 / 5
                                ));
                            }
                        }
                        right += u64::from(c.width);
                        self.body.push_str(&format!(r"\cellx{right}"));
                    }
                    for c in row {
                        self.body.push_str(r"\intbl");
                        self.blocks(&c.content, true, depth + 1)?;
                        self.body.push_str(r"\cell");
                    }
                    self.body.push_str(r"\row");
                }

                self.body.push_str(r"\pard");
                continue;
            }
            if let Some(b) = &p.text_box {
                self.body.push_str(r"{\plain ");
                let old = self.reset;
                self.blocks(&b.content, true, depth + 1)?;
                self.reset = old;
                self.body.push('}');
                continue;
            }
            if let Some(item) = &p.list {
                self.list_start(item)?;
            }
            let x = &mut self.body;
            if !p.bookmark.is_empty() {
                continue;
            }
            if p.page_break {
                x.push_str(r"\page");
                continue;
            }
            if p.text_break {
                self.reset = true;
                x.push_str(r"\pard");
            } else if let Some(pic) = &p.picture {
                self.picture(pic)?;
            } else if (p.heading.is_some() || p.list.is_some()) && !p.runs.iter().any(|r| r.note.is_some()) {
                x.push('{');
                for r in &p.runs {
                    text(x, &r.text)?;
                }
                x.push('}');
            } else if let Some(r) = &p.ruby {
                x.push('{');
                text(x, &format!("{} ({})", r.base, r.annotation))?;
                x.push('}');
            } else if !p.formula.is_empty() {
                x.push('{');
                text(x, &crate::export::linear(&p.formula))?;
                x.push('}');
            } else if let Some(f) = p.field {
                let v = match f {
                    Field::Page => "PAGE",
                    Field::Pages => "NUMPAGES",
                    Field::Date => "DATE",
                    Field::Filename => "FILENAME",
                };
                x.push_str(r"{\field{\*\fldinst ");
                x.push_str(v);
                x.push_str(r"}{\fldrslt}}");
            } else if let Some(v) = &p.instruction {
                x.push('{');
                text(x, &v.text)?;
                x.push('}');
            } else if p.runs.len() == 1 && p.runs[0].link.is_some() {
                if depth <= 1 {
                    self.reset = true;
                }
                self.runs(&p.runs, depth)?;
            } else {
                let align = match p.format.alignment.as_str() {
                    "start" | "left" => r"\ql",
                    "end" | "right" => r"\qr",
                    "center" => r"\qc",
                    "both" => r"\qj",
                    _ => "",
                };
                if !cell && (self.reset || !align.is_empty()) {
                    x.push_str(r"\pard\nowidctlpar");
                }
                if depth <= 1 {
                    self.reset = !align.is_empty() || p.runs.len() > 1 || !self.reset;
                }
                x.push_str(align);
                let group = p.runs.len() > 1;
                if group {
                    x.push('{');
                }
                self.runs(&p.runs, depth)?;
                if group {
                    self.body.push('}');
                }
            }
            self.body.push_str(r"\par");
            if p.list.is_some() {
                self.body.push('}');
            }
        }
        Ok(())
    }
}

impl RichWriter<'_> {
    fn list_start(&mut self, item: &crate::ListItem) -> io::Result<()> {
        if item.level > 8 || item.preset > 9 {
            return Err(invalid("invalid list options"));
        }
        let id = if item.name.is_empty() {
            usize::from(item.preset) + 1
        } else {
            11 + self
                .names
                .get(item.name.as_str())
                .copied()
                .ok_or_else(|| invalid("missing numbering style"))?
        };
        let template = id;
        let id = if item.name.is_empty() {
            id
        } else {
            self.instances.resolve(item.instance, id)
        };
        self.used
            .entry(id)
            .and_modify(|v| v.1 = v.1.max(item.level))
            .or_insert((template, item.level));
        self.body.push_str(&format!(r"{{\ls{id}\ilvl{} ", item.level));
        Ok(())
    }
    fn list_table(&self, out: &mut String) -> io::Result<()> {
        if self.used.is_empty() {
            return Ok(());
        }
        out.push_str(r"{\*\listtable");
        let mut overrides = String::from(r"{\*\listoverridetable");
        // Writer continues a sequence when overrides share a listid.
        // Reuse the template id and emit only the levels each instance uses.
        for (&sequence, &(id, depth)) in &self.used {
            if out.len() > MAX {
                return Err(invalid("RTF output limit"));
            }
            let preset;
            let levels = if id <= 10 {
                preset = crate::numbering::preset((id - 1) as u8);
                &preset.levels
            } else {
                &self.numbers[id - 11].levels
            };
            out.push_str(&format!(r"{{\list\listtemplateid{id}\listhybrid"));
            for i in 0..if sequence >= 5000 {
                usize::from(depth) + 1
            } else {
                9
            } {
                let level = levels.get(i);
                let code = match level.map(|v| v.format.as_str()) {
                    None | Some("bullet") => 23,
                    Some("upperRoman") => 1,
                    Some("lowerRoman") => 2,
                    Some("upperLetter") => 3,
                    Some("lowerLetter") => 4,
                    _ => 0,
                };
                let start = level.and_then(|v| v.start).unwrap_or(1);
                out.push_str(&format!(
                    r"{{\listlevel\levelnfc{code}\leveljc0\levelfollow0\levelstartat{start}"
                ));
                if code == 23 {
                    out.push_str(r"{\leveltext\'01\u8226?;}{\levelnumbers;}");
                } else {
                    out.push_str(&format!(r"{{\leveltext\'02\'{i:02x}.;}}{{\levelnumbers\'01;}}"));
                }
                out.push_str(&format!(r"\fi-360\li{}}}", 720 * (i + 1)));
            }
            out.push_str(&format!(r"\listid{sequence}}}"));
            if sequence == id {
                overrides.push_str(&format!(
                    r"{{\listoverride\listid{id}\listoverridecount0\ls{id}}}"
                ));
            } else {
                let start = levels.first().and_then(|v| v.start).unwrap_or(1);
                overrides.push_str(&format!(r"{{\listoverride\listid{sequence}\listoverridecount1{{\lfolevel\listoverridestartat\levelstartat{start}}}\ls{sequence}}}"));
            }
        }
        out.push('}');
        out.push_str(&overrides);
        out.push('}');
        Ok(())
    }
}
