use crate::{
    Document, Field, Paragraph, Picture, Run,
    docx::{MAX, invalid, literal},
    odparts::*,
};
use std::io;
const EXTRA: &str = r#" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/""#;
#[derive(Default)]
pub(crate) struct Odf<'a> {
    names: std::collections::HashMap<&'a str, usize>,
    numbers: &'a [crate::Numbering],
    used: std::collections::HashSet<String>,
    pub styles: String,
    pub body: String,
    pub manifest: String,
    pub pictures: Vec<&'a Picture>,
    pub objects: Vec<String>,
    changes: String,
    index: usize,
    para: usize,
    note: usize,
    table: usize,
    edits: usize,
    size: usize,
}
fn od_text(x: &mut String, mut text: &str) -> io::Result<()> {
    while let Some(i) = text.find([' ', '\t', '\n']) {
        literal(x, &text[..i])?;
        text = &text[i..];
        match text.as_bytes()[0] {
            b'\t' => {
                x.push_str("<text:tab/>");
                text = &text[1..];
            }
            b'\n' => {
                x.push_str("<text:line-break/>");
                text = &text[1..];
            }
            _ => {
                let rest = text.trim_start_matches(' ');
                let count = text.len() - rest.len();
                if count > 1 {
                    x.push_str(&format!(r#"<text:s text:c="{count}"/>"#));
                } else if i == 0 || rest.is_empty() {
                    x.push_str("<text:s/>");
                } else {
                    x.push(' ');
                }
                text = rest;
            }
        }
    }
    literal(x, text)
}
fn cm(px: f64) -> String {
    let n = px * 2.54 / 96.;
    let digits = if n > 0. && n.is_finite() {
        (13. - n.log10().floor()).clamp(0., 20.) as usize
    } else {
        0
    };
    let s = format!("{n:.digits$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        s
    }
}
impl<'a> Odf<'a> {
    pub fn render(d: &'a Document) -> io::Result<Self> {
        let mut w = Self {
            names: crate::numbering::index(&d.numbering),
            numbers: &d.numbering,
            styles: format!("<office:document-content {ODNS}{EXTRA}><office:automatic-styles>"),
            manifest: ODMANIFEST.trim_end_matches("</manifest:manifest>").into(),
            ..Default::default()
        };
        w.styles.push_str(r#"<style:style style:name="PB" style:family="paragraph"><style:paragraph-properties fo:break-before="page"/></style:style>"#);
        for (i, s) in d.sections.iter().enumerate() {
            let n = i + 1;
            w.body.push_str(&format!(r#"<text:section text:name="Section{n}" text:style-name="Section{n}"><text:p text:style-name="SB{n}"/>"#));
            w.styles.push_str(&format!(r#"<style:style style:name="Section{n}" style:family="section"/><style:style style:name="SB{n}" style:family="paragraph"/>"#));
            w.blocks(&s.paragraphs, false, 0)?;
            w.body.push_str("</text:section>");
        }
        w.check()?;
        w.styles
            .push_str("</office:automatic-styles><office:body><office:text><text:tracked-changes>");
        w.styles.push_str(&w.changes);
        w.styles.push_str("</text:tracked-changes>");
        w.body
            .push_str("</office:text></office:body></office:document-content>");
        Ok(w)
    }
    fn check(&self) -> io::Result<()> {
        if self.size + self.styles.len() + self.body.len() + self.manifest.len() + self.changes.len() > MAX
            || self.objects.len() + self.pictures.len() > 4080
        {
            return Err(invalid("ODT output limit"));
        }
        Ok(())
    }
    fn picture(&mut self, p: &'a Picture) -> io::Result<()> {
        let id = if let Some(i) = self.pictures.iter().position(|v| v.bytes() == p.bytes()) {
            i + 1
        } else {
            self.size += p.bytes().len();
            self.pictures.push(p);
            self.check()?;
            let i = self.pictures.len();
            self.manifest.push_str(&format!(r#"<manifest:file-entry manifest:full-path="Pictures/section_image{i}.{}" manifest:media-type="image/{}"/>"#,p.kind,p.kind));
            self.styles.push_str(&format!(r#"<style:style style:name="IM{i}" style:family="paragraph"/><style:style style:name="fr{i}" style:family="graphic"/>"#));
            i
        };
        let (w, h) = p.dimensions();
        self.body.push_str(&format!(r#"<text:p text:style-name="IM{id}"><draw:frame draw:style-name="fr{id}" draw:z-index="{id}" svg:height="{}cm" svg:width="{}cm" text:anchor-type="as-char"><draw:image xlink:href="Pictures/section_image{id}.{}" xlink:actuate="onLoad" xlink:show="embed" xlink:type="simple"/>"#,cm(h),cm(w),p.kind));
        if !p.alt.is_empty() {
            self.body.push_str("<svg:desc>");
            literal(&mut self.body, &p.alt)?;
            self.body.push_str("</svg:desc>");
        }
        self.body.push_str("</draw:frame></text:p>");
        Ok(())
    }
    fn runs(&mut self, runs: &[Run], cell: bool, depth: usize) -> io::Result<()> {
        if depth > 30 {
            return Err(invalid("nested ODT notes"));
        }
        for r in runs {
            self.check()?;
            if r.line_break {
                self.body.push_str("<text:line-break/>");
                continue;
            }
            if let Some(n) = &r.note {
                self.note += 1;
                let i = self.note;
                let kind = if n.endnote { "endnote" } else { "footnote" };
                self.body.push_str(&format!(r#"<text:note text:id="n{i}" text:note-class="{kind}"><text:note-citation>{i}</text:note-citation><text:note-body><text:p>"#));
                self.runs(&n.runs, true, depth + 1)?;
                self.body.push_str("</text:p></text:note-body></text:note>");
                continue;
            }
            let x = &mut self.body;
            if let Some(link) = &r.link {
                x.push_str(r#"<text:a xlink:type="simple" xlink:href=""#);
                literal(x, &link.destination()?)?;
                x.push_str("\">");
                od_text(x, &r.text)?;
                x.push_str("</text:a>");
                continue;
            }
            if cell {
                x.push_str("<text:span>");
            } else {
                self.index += 1;
                let i = self.index;
                let f = &r.font;
                self.styles.push_str(&format!(
                    r#"<style:style style:name="T{i}" style:family="text"><style:text-properties"#
                ));
                if f.bold == Some(true) {
                    self.styles.push_str(r#" fo:font-weight="bold""#);
                }
                if f.italic == Some(true) {
                    self.styles.push_str(r#" fo:font-style="italic""#);
                }
                if let Some(size) = f.size.filter(|v| (0.5..=819.).contains(v)) {
                    self.styles.push_str(&format!(" fo:font-size=\"{size}pt\""));
                }
                if let Some(c) = f.colour.as_ref().filter(|v| crate::html::rgb(v)) {
                    self.styles.push_str(&format!(" fo:color=\"#{c}\""));
                }
                self.styles.push_str("/></style:style>");
                x.push_str(&format!(r#"<text:span text:style-name="T{i}">"#));
            }
            if let Some(v) = &r.revision {
                self.edits += 1;
                let i = self.edits;
                let op = if v.deleted { "deletion" } else { "insertion" };
                self.changes.push_str(&format!(r#"<text:changed-region text:id="c{i}" xml:id="c{i}"><text:{op}><office:change-info><dc:creator>"#));
                literal(&mut self.changes, &v.author)?;
                self.changes.push_str(&format!(
                    "</dc:creator></office:change-info></text:{op}></text:changed-region>"
                ));
                x.push_str(&format!(r#"<text:change-start text:change-id="c{i}"/>"#));
            }
            od_text(x, &r.text)?;
            if r.revision.is_some() {
                x.push_str(&format!(r#"<text:change-end text:change-id="c{}"/>"#, self.edits));
            }
            x.push_str("</text:span>");
        }
        Ok(())
    }
    fn list_style(&mut self, l: &crate::ListItem) -> io::Result<String> {
        let named = self.names.get(l.name.as_str()).map(|&i| (i, &self.numbers[i]));
        let name = if let Some((i, _)) = named {
            format!("NamedList{}", i + 1)
        } else if l.preset == 0 {
            "List".into()
        } else {
            format!("List{}", l.preset)
        };
        if !self.used.insert(name.clone()) {
            return Ok(name);
        }
        let fallback = crate::numbering::preset(l.preset);
        let levels = named
            .map(|(_, v)| &v.levels)
            .filter(|v| !v.is_empty())
            .unwrap_or(&fallback.levels);
        self.styles
            .push_str(&format!(r#"<text:list-style style:name="{name}">"#));
        for (index, level) in levels.iter().take(9).enumerate() {
            let i = index + 1;
            if level.format == "bullet" {
                self.styles.push_str(&format!(
                    r#"<text:list-level-style-bullet text:level="{i}" text:bullet-char=""#
                ));
                literal(&mut self.styles, &level.text)?;
                self.styles.push_str(r#""/>"#);
            } else {
                let format = match level.format.as_str() {
                    "upperLetter" => "A",
                    "lowerLetter" => "a",
                    "upperRoman" => "I",
                    "lowerRoman" => "i",
                    _ => "1",
                };
                self.styles.push_str(&format!(r#"<text:list-level-style-number text:level="{i}" style:num-format="{format}" style:num-suffix="." text:start-value="{}"/>"#,level.start.unwrap_or(1)));
            }
        }
        self.styles.push_str("</text:list-style>");
        Ok(name)
    }
    fn blocks(&mut self, ps: &'a [Paragraph], cell: bool, depth: usize) -> io::Result<()> {
        if depth > 30 {
            return Err(invalid("ODT block depth"));
        }
        for (i, p) in ps.iter().enumerate() {
            self.check()?;
            if let Some(img) = &p.picture {
                self.picture(img)?;
                continue;
            }
            if let Some(b) = &p.text_box {
                self.table += 1;
                self.body
                    .push_str(&format!(r#"<text:section text:name="Frame{}">"#, self.table));
                self.blocks(&b.content, true, depth + 1)?;
                self.body.push_str("</text:section>");
                continue;
            }
            if let Some(t) = &p.table {
                self.table += 1;
                let id = self.table;
                self.body
                    .push_str(&format!(r#"<table:table table:name="Table{id}">"#));
                if let Some(row) = t.rows.iter().rev().max_by_key(|row| row.len()) {
                    for (col, c) in row.iter().enumerate() {
                        self.styles.push_str(&format!(r#"<style:style style:name="Col{id}_{col}" style:family="table-column"><style:table-column-properties style:column-width="{}pt"/></style:style>"#,f64::from(c.width)/20.));
                        self.body.push_str(&format!(
                            r#"<table:table-column table:style-name="Col{id}_{col}"/>"#
                        ));
                    }
                }
                for row in &t.rows {
                    self.body.push_str("<table:table-row>");
                    for c in row {
                        self.body
                            .push_str(r#"<table:table-cell office:value-type="string">"#);
                        self.blocks(&c.content, true, depth + 1)?;
                        if c.content.last().is_some_and(|p| p.table.is_some()) {
                            self.body.push_str(r#"<text:p text:style-name="Standard"/>"#);
                        }
                        self.body.push_str("</table:table-cell>");
                    }
                    self.body.push_str("</table:table-row>");
                }
                self.body.push_str("</table:table>");
                continue;
            }
            if let Some(l) = &p.list {
                if l.level > 8 {
                    return Err(invalid("ODT list depth"));
                }
                let same = |p: &Paragraph| l.level == 0 && p.list.as_ref() == Some(l);
                if i > 0 && same(&ps[i - 1]) {
                    self.body.push_str("<text:list-item>");
                } else {
                    let name = self.list_style(l)?;
                    for _ in 0..=l.level {
                        self.body.push_str(&format!(
                            r#"<text:list text:style-name="{name}"><text:list-item>"#
                        ));
                    }
                }
                self.body.push_str("<text:p>");
                self.runs(&p.runs, true, depth + 1)?;
                self.body.push_str("</text:p>");
                if ps.get(i + 1).is_some_and(same) {
                    self.body.push_str("</text:list-item>");
                    continue;
                }
                for _ in 0..=l.level {
                    self.body.push_str("</text:list-item></text:list>");
                }
                continue;
            }
            if !p.formula.is_empty() {
                let id = self.objects.len();
                let xml = crate::math::mathml(&p.formula)?;
                self.size += xml.len();
                self.objects.push(xml);
                self.manifest.push_str(&format!(r#"<manifest:file-entry manifest:full-path="Formula{id}/" manifest:media-type="application/vnd.oasis.opendocument.formula"/><manifest:file-entry manifest:full-path="Formula{id}/content.xml" manifest:media-type="text/xml"/>"#));
                self.styles.push_str(&format!(
                    r#"<style:style style:name="OB{id}" style:family="paragraph"/>"#
                ));
                self.body.push_str(&format!(r#"<text:p text:style-name="OB{id}"><draw:frame text:anchor-type="as-char"><draw:object xlink:href="Formula{id}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/></draw:frame></text:p>"#));
                continue;
            }
            let x = &mut self.body;
            if let Some(n) = p.heading {
                let style = if i == 0 && !cell { "HE" } else { "HD" };
                let name = if n == 0 {
                    "Title".to_owned()
                } else {
                    format!("Heading_{n}")
                };
                x.push_str(&format!(r#"<text:h text:outline-level="{n}" text:style-name="{style}{n}"><text:span text:style-name="{name}">"#));
                if p.runs.iter().any(|r| r.note.is_some()) {
                    self.runs(&p.runs, cell, depth)?;
                } else {
                    for r in &p.runs {
                        od_text(x, &r.text)?;
                    }
                }
                self.body.push_str("</text:span></text:h>");
                continue;
            }
            if !p.bookmark.is_empty() {
                continue;
            }
            if p.page_break {
                x.push_str(r#"<text:p text:style-name="PB"/>"#);
                continue;
            }
            if p.text_break {
                x.push_str(r#"<text:p text:style-name="Standard"/>"#);
                continue;
            }
            if let Some(r) = &p.ruby {
                x.push_str("<text:p>");
                literal(x, &format!("{} ({})", r.base, r.annotation))?;
                x.push_str("</text:p>");
                continue;
            }
            if let Some(field) = p.field {
                let el = match field {
                    Field::Page => r#"<text:page-number text:fixed="false"/>"#,
                    Field::Pages => "<text:page-count/>",
                    Field::Date => r#"<text:date text:fixed="false"/>"#,
                    Field::Filename => r#"<text:file-name text:fixed="false" text:display="name"/>"#,
                };
                x.push_str(&format!("<text:p><text:span>{el}</text:span></text:p>"));
                continue;
            }
            let rich = !p.format.alignment.is_empty();
            x.push_str("<text:p");
            if cell {
                if rich {
                    x.push_str(r#" text:style-name="Normal""#);
                }
            } else if !p.runs.first().is_some_and(|r| r.link.is_some()) {
                self.para += 1;
                let j = self.para;
                x.push_str(&format!(r#" text:style-name="P{j}""#));
                self.styles.push_str(&format!(
                    r#"<style:style style:name="P{j}" style:family="paragraph"/>"#
                ));
            }
            x.push('>');
            self.runs(&p.runs, cell, depth)?;
            self.body.push_str("</text:p>");
            if rich {
                let count = p.runs.iter().filter(|r| !r.line_break).count();
                if !cell {
                    self.para += count;
                }
            }
        }
        Ok(())
    }
}
