use crate::{Document, Font, Paragraph, Section, Template, docx::invalid, parts::WORDNS, template::parse};
use std::io;
// Clean text decoded from non-XML sources before it enters the model.
pub(crate) fn clean_text(mut s: String) -> String {
    s.retain(|c| matches!(c, '\t' | '\n' | '\r') || c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}'));
    s
}
const MATH: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
fn on(v: Option<&str>) -> bool {
    !matches!(v, Some("0" | "off" | "false"))
}
fn read_font(run: roxmltree::Node<'_, '_>) -> Font {
    let mut f = Font::default();
    for p in run
        .children()
        .filter(|n| n.has_tag_name((WORDNS, "rPr")))
        .flat_map(|n| n.children())
        .filter(|n| n.tag_name().namespace() == Some(WORDNS))
    {
        let v = p.attribute((WORDNS, "val"));
        let n = v.and_then(|v| v.parse::<i16>().ok()).unwrap_or_default();
        match p.tag_name().name() {
            "lang" => f.lang = v.unwrap_or_default().into(),
            "rtl" => f.rtl = on(v),
            "vanish" => f.hidden = on(v),
            "noProof" => f.no_proof = on(v),
            "position" => f.position = n,
            "w" => f.scale = n,
            "spacing" => f.spacing = n,
            "kern" => f.kerning = n / 2,
            "dstrike" => f.double_strike = on(v),
            "smallCaps" => f.small_caps = Some(on(v)),
            "caps" => f.all_caps = Some(on(v)),
            "vertAlign" => f.vertical = v.map(str::to_owned),
            "highlight" => f.highlight = v.map(str::to_owned),
            "rStyle" => f.style = v.map(str::to_owned),
            "rFonts" => f.name = p.attribute((WORDNS, "ascii")).map(str::to_owned),
            "b" => f.bold = Some(on(v)),
            "i" => f.italic = Some(on(v)),
            "strike" => f.strike = Some(on(v)),
            "sz" => f.size = v.and_then(|s| s.parse::<u16>().ok()).map(|n| f64::from(n) / 2.),
            "color" => f.colour = v.map(str::to_owned),
            "u" => f.underline = v.filter(|s| !s.is_empty() && *s != "none").map(str::to_owned),
            _ => {}
        }
    }
    f
}
fn layout(s: &mut Section, n: roxmltree::Node<'_, '_>) {
    for p in n.children().filter(|c| c.tag_name().namespace() == Some(WORDNS)) {
        let value = |k: &str, default: u32| {
            p.attribute((WORDNS, k))
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        match p.tag_name().name() {
            "pgSz" => {
                s.page.width = value("w", s.page.width);
                s.page.height = value("h", s.page.height)
            }
            "pgMar" => {
                s.page.margins = ["top", "right", "bottom", "left"].map(|k| value(k, 1440));
                s.page.header_height = value("header", 720);
                s.page.footer_height = value("footer", 720);
                s.page.gutter = value("gutter", 0);
            }
            "type" => s.page.break_type = p.attribute((WORDNS, "val")).unwrap_or_default().into(),
            "vAlign" => s.page.vertical = p.attribute((WORDNS, "val")).unwrap_or_default().into(),
            "pgNumType" => s.page.number_start = p.attribute((WORDNS, "start")).and_then(|v| v.parse().ok()),
            "cols" => {
                s.page.columns = u16::try_from(value("num", 1)).unwrap_or(1);
                s.page.gap = value("space", 720)
            }
            _ => {}
        }
    }
}
impl Document {
    /// Read Word2007 paragraphs, e.g. `let doc = Document::from_docx(&bytes)?;`.
    pub fn from_docx(bytes: &[u8]) -> io::Result<Self> {
        Self::from_docx_with_limits(bytes, Default::default())
    }
    /// Read a Word2007 document with caller-selected package budgets.
    pub fn from_docx_with_limits(bytes: &[u8], limits: crate::PackageLimits) -> io::Result<Self> {
        ReadOptions {
            limits,
            skip_images: false,
        }
        .read_docx(bytes)
    }
}
impl Document {
    /// Extract trimmed default macros from direct body paragraphs, preserving duplicates.
    pub fn extract_variables(bytes: &[u8]) -> io::Result<Vec<String>> {
        let t = Template::open_package(bytes, false, Default::default())?;
        let doc = parse(&t.parts[&t.stories[0]])?;
        let body = doc
            .root_element()
            .children()
            .find(|n| n.has_tag_name((WORDNS, "body")))
            .ok_or_else(|| invalid("missing body"))?;
        let mut names = Vec::new();
        for p in body.children().filter(|n| n.has_tag_name((WORDNS, "p"))) {
            let text: String = p
                .children()
                .filter(|n| n.has_tag_name((WORDNS, "r")))
                .flat_map(|r| r.children())
                .filter(|n| n.has_tag_name((WORDNS, "t")))
                .filter_map(|n| n.text())
                .collect();
            let mut rest = text.as_str();
            while let Some((_, after)) = rest.split_once("${") {
                let Some((name, tail)) = after.split_once('}') else {
                    break;
                };
                if !name.is_empty() && !name.contains(['\n', '\r']) {
                    names.push(name.trim().to_owned());
                }
                rest = tail;
            }
        }
        Ok(names)
    }
}
use crate::{Atom, Cell, Frame, Link, Note, Revision, Ruby, Table, TextBox, parts::RELNS};
use roxmltree::Node;
use std::collections::HashMap;
/// Read options for a Word2007 package.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReadOptions {
    /// Leave embedded pictures unloaded.
    pub skip_images: bool,
    /// Byte and entry limits.
    pub limits: crate::PackageLimits,
}
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
// Transparent controls can enclose blocks, rows, cells, or individual runs.
fn children<'a, 'b>(n: Node<'a, 'b>) -> Vec<Node<'a, 'b>> {
    let mut out = Vec::new();
    for c in n.children().filter(Node::is_element) {
        if c.has_tag_name((MC, "AlternateContent")) {
            if let Some(branch) = c
                .children()
                .find(|x| x.has_tag_name((MC, "Choice")))
                .or_else(|| c.children().find(|x| x.has_tag_name((MC, "Fallback"))))
            {
                out.extend(children(branch));
            }
        } else if c.tag_name().namespace() == Some(WORDNS)
            && matches!(c.tag_name().name(), "sdt" | "sdtContent" | "customXml")
        {
            out.extend(children(c));
        } else if !c.has_tag_name((WORDNS, "sdtPr")) {
            out.push(c);
        }
    }
    out
}
fn collect<'a, 'b>(n: Node<'a, 'b>, stop: &[&str], out: &mut Vec<Node<'a, 'b>>) {
    for c in children(n) {
        out.push(c);
        if c.tag_name().namespace() != Some(WORDNS) || !stop.contains(&c.tag_name().name()) {
            collect(c, stop, out);
        }
    }
}
fn child<'a, 'b>(n: Node<'a, 'b>, k: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name((WORDNS, k)))
}
fn content(n: Node<'_, '_>, ns: &str) -> String {
    n.descendants()
        .filter(|v| v.has_tag_name((ns, "t")))
        .filter_map(|v| v.text())
        .collect()
}
fn value<'a>(n: Node<'a, '_>, k: &str) -> &'a str {
    n.attribute((WORDNS, k)).unwrap_or_default()
}
struct Ref {
    target: String,
    kind: String,
    external: bool,
}
type Refs = HashMap<String, Ref>;
#[derive(Default)]
struct FieldState {
    result: bool,
    hidden: bool,
}
struct Input<'a> {
    fields: Vec<FieldState>,
    t: &'a Template,
    skip: bool,
    budget: crate::limits::Budget,
    comments: HashMap<String, crate::Comment>,
    notes: HashMap<(String, String), Vec<crate::Run>>,
}
impl<'a> Input<'a> {
    fn charge(&mut self, n: usize) -> io::Result<()> {
        self.budget.charge(0, n)
    }
    fn part(&mut self, name: &str) -> io::Result<(roxmltree::Document<'a>, Refs)> {
        let data = self.t.parts.get(name).ok_or_else(|| invalid("missing story"))?;
        self.budget.charge(1, 0)?;
        let doc = parse(data)?;
        let mut refs = HashMap::new();
        let (dir, leaf) = name
            .rsplit_once('/')
            .map_or((String::new(), name), |(d, n)| (format!("{d}/"), n));
        if let Some(b) = self.t.parts.get(&format!("{dir}_rels/{leaf}.rels")) {
            self.charge(b.len())?;
            let rels = parse(b)?;
            for n in rels
                .root_element()
                .children()
                .filter(|v| v.tag_name().name() == "Relationship")
            {
                let id = n.attribute("Id").unwrap_or_default().to_owned();
                let kind = n
                    .attribute("Type")
                    .unwrap_or_default()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let external = n.attribute("TargetMode") == Some("External");
                let target = n.attribute("Target").unwrap_or_default();
                let target = if external {
                    target.to_owned()
                } else {
                    let mut segments: Vec<&str> = if target.starts_with('/') {
                        Vec::new()
                    } else {
                        dir.split('/').filter(|v| !v.is_empty()).collect()
                    };
                    for item in target.split('/') {
                        match item {
                            "" | "." => {}
                            ".." => {
                                segments.pop().ok_or_else(|| invalid("invalid part reference"))?;
                            }
                            s => segments.push(s),
                        }
                    }
                    segments.join("/")
                };
                if refs
                    .insert(
                        id,
                        Ref {
                            target,
                            kind,
                            external,
                        },
                    )
                    .is_some()
                {
                    return Err(invalid("duplicate relationship"));
                }
            }
        }
        Ok((doc, refs))
    }
    fn auxiliary(&mut self, refs: &Refs) -> io::Result<()> {
        for rel in refs.values().filter(|r| !r.external) {
            let kind = match rel.kind.as_str() {
                "footnotes" => "footnote",
                "endnotes" => "endnote",
                "comments" => "comment",
                _ => continue,
            };
            if !self.t.parts.contains_key(&rel.target) {
                continue;
            }
            self.fields.clear();
            let (doc, links) = self.part(&rel.target)?;
            for n in doc
                .root_element()
                .children()
                .filter(|n| n.has_tag_name((WORDNS, kind)) && matches!(value(*n, "type"), "" | "normal"))
            {
                self.budget.charge(
                    1,
                    value(n, "id").len()
                        + value(n, "author").len()
                        + value(n, "date").len()
                        + value(n, "initials").len(),
                )?;
                let mut runs = Vec::new();
                for p in n.children().filter(|v| v.has_tag_name((WORDNS, "p"))) {
                    runs.extend(self.paragraph(p, &links, false)?.runs);
                }
                if kind == "comment" {
                    self.comments.insert(
                        value(n, "id").into(),
                        crate::Comment {
                            author: value(n, "author").into(),
                            initials: value(n, "initials").into(),
                            date: n.attribute((WORDNS, "date")).map(String::from),
                            span: 0,
                            runs,
                        },
                    );
                } else {
                    self.notes.insert((kind.into(), value(n, "id").into()), runs);
                }
            }
        }
        Ok(())
    }
    fn blocks(&mut self, root: Node<'_, '_>, refs: &Refs) -> io::Result<Vec<Paragraph>> {
        let mut out = Vec::new();
        for n in children(root)
            .into_iter()
            .filter(|n| n.tag_name().namespace() == Some(WORDNS))
        {
            self.block(n, refs, &mut out)?;
        }
        Ok(out)
    }
    fn block(&mut self, n: Node<'_, '_>, refs: &Refs, out: &mut Vec<Paragraph>) -> io::Result<()> {
        self.budget.charge(1, 0)?;
        match n.tag_name().name() {
            "p" => {
                let p = self.paragraph(n, refs, true)?;
                if !p.runs.is_empty()
                    || p.text_box.is_some()
                    || p.picture.is_some()
                    || child(n, "bookmarkStart").is_none()
                        && child(n, "pPr").and_then(|pr| child(pr, "sectPr")).is_none()
                {
                    // Most cells contain a single paragraph. Avoid the four
                    // Paragraph slots Vec would allocate on the first push.
                    if out.is_empty() {
                        out.reserve_exact(1);
                    }
                    p.append_to(out, &mut self.budget)?;
                }
            }
            "tbl" => {
                let mut table = Table::default();
                let mut blanks = Vec::new();
                for tr in children(n).into_iter().filter(|v| v.has_tag_name((WORDNS, "tr"))) {
                    let mut nodes = children(tr);
                    nodes.retain(|v| v.has_tag_name((WORDNS, "tc")));
                    let mut cells = Vec::with_capacity(nodes.len());
                    for tc in nodes {
                        let prop = |key: &str| child(tc, "tcPr").and_then(|p| child(p, key));
                        // Charge a lone empty paragraph in document order, but
                        // defer allocating it and its format until the table fits.
                        let content = if let Some(p) = tc.first_child()
                            && p.has_tag_name((WORDNS, "p"))
                            && p.next_sibling().is_none()
                            && !p.has_children()
                        {
                            self.budget.charge(1, 0)?;
                            blanks.push((table.rows.len(), cells.len()));
                            Vec::new()
                        } else {
                            self.blocks(tc, refs)?
                        };
                        cells.push(Cell {
                            width: prop("tcW")
                                .and_then(|n| value(n, "w").parse().ok())
                                .unwrap_or_default(),
                            span: prop("gridSpan")
                                .and_then(|n| value(n, "val").parse().ok())
                                .unwrap_or_default(),
                            merge: prop("vMerge")
                                .map(|n| n.attribute((WORDNS, "val")).unwrap_or("continue").to_owned()),
                            content,
                            ..Default::default()
                        });
                    }
                    table.rows.push(cells);
                }
                for (row, col) in blanks {
                    table.rows[row][col].content = vec![Paragraph::default()];
                }
                out.push(Paragraph {
                    table: Some(Box::new(table)),
                    ..Default::default()
                });
            }
            "ins" | "del" => out.extend(self.blocks(n, refs)?),
            _ => {}
        }
        Ok(())
    }
    fn paragraph(&mut self, n: Node<'_, '_>, refs: &Refs, allow_notes: bool) -> io::Result<Paragraph> {
        let mut p = Paragraph::default();
        if let Some(pr) = child(n, "pPr") {
            formatting(&mut p, pr);
        }
        let mut starts = HashMap::new();
        let mut field = String::new();
        let mut flat = !self.fields.is_empty();
        let mut field_start = 0;
        let mut simple_end = 0;
        let mut items = Vec::new();
        collect(n, &["r", "p", "ruby", "txbxContent", "pPr"], &mut items);
        for item in items {
            if simple_end != 0 && item.range().start >= simple_end {
                p.finish_field(&mut field, field_start);
                simple_end = 0;
            }
            if item.has_tag_name((WORDNS, "fldSimple")) {
                if !self.fields.is_empty() || simple_end != 0 {
                    flat = true;
                    field.clear();
                    simple_end = simple_end.max(item.range().end);
                    continue;
                }
                flat = false;
                field_start = p.runs.len();
                simple_end = item.range().end;
                let code = value(item, "instr");
                self.charge(code.len())?;
                field.push_str(code);
                continue;
            }

            if allow_notes && item.has_tag_name((WORDNS, "commentRangeStart")) {
                starts.insert(value(item, "id"), p.runs.len());
                continue;
            }
            if allow_notes && item.has_tag_name((WORDNS, "commentRangeEnd")) {
                let id = value(item, "id");
                if let Some(start) = starts.remove(id)
                    && start < p.runs.len()
                    && let Some(mut c) = self.comments.remove(id)
                {
                    c.span = p.runs.len() - start;
                    p.runs[start].comment = Some(Box::new(c));
                }
                continue;
            }
            if item.has_tag_name((MATH, "f")) {
                let text = |tag: &str| {
                    item.children()
                        .find(|v| v.has_tag_name((MATH, tag)))
                        .map(|c| content(c, MATH))
                        .unwrap_or_default()
                };
                if p.formula.is_empty() || p.item_at != p.runs.len() {
                    p.mark_item();
                }
                p.formula.push(Atom::Fraction(text("num"), text("den")));
                continue;
            }
            if item.has_tag_name((MATH, "t")) && !item.ancestors().any(|a| a.has_tag_name((MATH, "f"))) {
                if p.formula.is_empty() || p.item_at != p.runs.len() {
                    p.mark_item();
                }
                p.formula
                    .push(Atom::Identifier(item.text().unwrap_or_default().into()));
                continue;
            }
            if !item.has_tag_name((WORDNS, "r")) {
                continue;
            }
            let f = read_font(item);
            let names = font_strings(&f);
            if names.iter().any(|s| s.chars().count() > 255) {
                return Err(crate::limits::limit("format name", 255));
            }
            let cost = names.iter().map(|s| s.len()).sum::<usize>();
            let link = item.ancestors().find(|v| v.has_tag_name((WORDNS, "hyperlink")));
            let rev = item
                .ancestors()
                .find(|v| matches!(v.tag_name().name(), "ins" | "del"));
            for c in children(item)
                .into_iter()
                .filter(|v| v.tag_name().namespace() == Some(WORDNS))
            {
                self.budget.charge(1, cost + c.text().map_or(0, str::len))?;
                let text = match c.tag_name().name() {
                    "t" | "delText" => c.text().unwrap_or_default(),
                    "tab" => "\t",
                    "softHyphen" => "\u{ad}",
                    "noBreakHyphen" => "\u{2011}",
                    "br" | "cr" => {
                        if value(c, "type") == "page" {
                            p.mark_item();
                            p.page_break = true;
                        } else {
                            p.line_break();
                        }
                        continue;
                    }
                    "fldChar" => {
                        match value(c, "fldCharType") {
                            "begin" => {
                                flat = !self.fields.is_empty() || simple_end != 0;
                                if flat {
                                    field.clear();
                                }
                                let hidden = self.fields.last().is_some_and(|s| s.hidden || !s.result);
                                self.fields.push(FieldState {
                                    hidden,
                                    result: false,
                                });
                            }
                            "separate" => {
                                if let Some(v) = self.fields.last_mut() {
                                    v.result = true;
                                }
                            }
                            "end" => {
                                self.fields.pop();
                                if self.fields.is_empty() {
                                    p.finish_field(&mut field, field_start);
                                }
                            }
                            _ => {}
                        }
                        continue;
                    }
                    "instrText" => {
                        if flat && !self.fields.is_empty() {
                            continue;
                        }
                        if field.is_empty() {
                            field_start = p.runs.len();
                        }
                        field.push_str(c.text().unwrap_or_default());
                        continue;
                    }
                    "ruby" => {
                        let text = |tag: &str| child(c, tag).map(|v| content(v, WORDNS)).unwrap_or_default();
                        p.mark_item();
                        p.ruby = Some(Box::new(Ruby {
                            base: text("rubyBase"),
                            annotation: text("rt"),
                            alignment: child(c, "rubyPr")
                                .and_then(|v| child(v, "rubyAlign"))
                                .map(|v| value(v, "val").into())
                                .unwrap_or_default(),
                            ..Default::default()
                        }));
                        continue;
                    }
                    "footnoteReference" | "endnoteReference" if allow_notes => {
                        let kind = c.tag_name().name().trim_end_matches("Reference");
                        let Some(runs) = self.notes.get(&(kind.into(), value(c, "id").into())) else {
                            continue;
                        };
                        p.push("", Font::default());
                        if let Some(r) = p.runs.last_mut() {
                            self.budget.charge(
                                runs.len(),
                                runs.iter()
                                    .map(|r| {
                                        r.text.len()
                                            + r.link.as_ref().map_or(0, |l| l.target.len())
                                            + font_strings(&r.font).iter().map(|s| s.len()).sum::<usize>()
                                            + r.revision.as_ref().map_or(0, |v| {
                                                v.author.len() + v.date.as_ref().map_or(0, String::len)
                                            })
                                    })
                                    .sum(),
                            )?;
                            r.note = Some(Box::new(Note {
                                endnote: kind == "endnote",
                                runs: runs.clone(),
                                style: None,
                            }));
                        }
                        continue;
                    }
                    "pict" | "drawing" if allow_notes => {
                        let mut inner = Vec::new();
                        collect(c, &["txbxContent"], &mut inner);
                        let mut found = false;
                        for b in inner.iter().filter(|v| v.has_tag_name((WORDNS, "txbxContent"))) {
                            if !found {
                                p.mark_item();
                            }
                            found = true;
                            let bx = p.text_box.get_or_insert_with(|| {
                                Box::new(TextBox {
                                    frame: Frame {
                                        width: 140.,
                                        height: 90.,
                                        ..Default::default()
                                    },
                                    content: Vec::new(),
                                    ..Default::default()
                                })
                            });
                            bx.content.extend(self.blocks(*b, refs)?);
                        }
                        if found {
                            continue;
                        }
                        if self.skip {
                            p.skipped_image = true;
                            continue;
                        }
                        if let Some(rel) = c
                            .descendants()
                            .find_map(|v| match v.tag_name().name() {
                                "imagedata" => v.attribute((RELNS, "id")),
                                "blip" => v.attribute((RELNS, "embed")),
                                _ => None,
                            })
                            .and_then(|id| refs.get(id))
                            .filter(|r| !r.external && r.kind == "image")
                        {
                            let Some(raw) = self.t.parts.get(&rel.target) else {
                                continue;
                            };

                            let Some(mut pic) = self.budget.picture(raw, Frame::default(), true)? else {
                                p.skipped_image = true;
                                continue;
                            };
                            pic.alt = c
                                .descendants()
                                .find_map(|el| match el.tag_name().name() {
                                    "shape" => el.attribute("alt"),
                                    "docPr" => el.attribute("descr"),
                                    _ => None,
                                })
                                .unwrap_or_default()
                                .into();
                            self.charge(pic.alt.len())?;
                            p.mark_item();
                            p.picture = Some(Box::new(pic));
                        }
                        continue;
                    }
                    _ => continue,
                };
                if self
                    .fields
                    .last()
                    .is_some_and(|v| v.hidden || !v.result && simple_end != 0)
                {
                    continue;
                }
                p.push(text, f.clone());
                if let Some(r) = p.runs.last_mut() {
                    if let Some(l) = link {
                        if let Some(dest) = l.attribute((WORDNS, "anchor")) {
                            self.charge(dest.len())?;
                            r.link = Some(Box::new(Link {
                                target: dest.into(),
                                internal: true,
                            }));
                        } else if let Some(rel) = l
                            .attribute((RELNS, "id"))
                            .and_then(|id| refs.get(id))
                            .filter(|r| r.kind == "hyperlink" && r.external)
                        {
                            self.charge(rel.target.len())?;
                            r.link = Some(Box::new(Link {
                                target: rel.target.clone(),
                                internal: false,
                            }));
                        }
                    }
                    r.link = r.link.take().filter(|l| l.destination().is_ok());
                    if let Some(v) = rev {
                        self.charge(value(v, "author").len() + value(v, "date").len())?;
                        r.revision = Some(Box::new(Revision {
                            author: value(v, "author").into(),
                            date: v.attribute((WORDNS, "date")).map(String::from),
                            deleted: v.tag_name().name() == "del",
                        }));
                    }
                }
            }
        }
        if self.fields.is_empty() && !field.is_empty() {
            p.finish_field(&mut field, field_start);
        }
        Ok(p)
    }
}
fn formatting(p: &mut Paragraph, pr: Node<'_, '_>) {
    let f = &mut p.format;
    for c in pr.children().filter(|v| v.is_element()) {
        let v = value(c, "val");
        let int = |k: &str| value(c, k).parse::<i32>().ok();
        match c.tag_name().name() {
            "pStyle" => {
                p.style = Some(v.into());
                p.heading = if v == "Title" {
                    Some(0)
                } else {
                    v.strip_prefix("Heading")
                        .filter(|s| s.len() == 1)
                        .and_then(|s| s.parse().ok())
                };
            }
            "numPr" => {
                p.list = Some(Box::new(crate::ListItem {
                    level: child(c, "ilvl")
                        .and_then(|v| value(v, "val").parse().ok())
                        .unwrap_or_default(),
                    ..Default::default()
                }))
            }
            "jc" => f.alignment = v.into(),
            "textAlignment" => f.text_alignment = v.into(),
            "bidi" => f.bidi = on(Some(v)),
            "keepNext" => f.keep_next = on(Some(v)),
            "keepLines" => f.keep_lines = on(Some(v)),
            "pageBreakBefore" => f.page_break_before = on(Some(v)),
            "widowControl" => f.widow_control = Some(on(Some(v))),
            "contextualSpacing" => f.contextual_spacing = on(Some(v)),
            "shd" => f.fill = value(c, "fill").into(),
            "spacing" => {
                f.before = int("before");
                f.after = int("after");
                f.spacing = int("line");
                f.line_rule = value(c, "lineRule").into();
            }
            "ind" => {
                f.indentation = Some(crate::Indentation {
                    left: int("left").unwrap_or_default(),
                    right: int("right").unwrap_or_default(),
                    first_line: int("firstLine").unwrap_or_default(),
                    hanging: int("hanging").unwrap_or_default(),
                    first_line_chars: int("firstLineChars").unwrap_or_default(),
                })
            }
            _ => {}
        }
    }
}
impl ReadOptions {
    /// Load a package using these options without accessing external relationships.
    pub fn read_docx(self, bytes: &[u8]) -> io::Result<Document> {
        let t = Template::open_package(bytes, false, self.limits)?;
        let mut d = Document::default();
        d.settings.read(t.parts.get("word/settings.xml"))?;
        d.properties.read(t.parts.get("docProps/core.xml"))?;
        d.properties.read(t.parts.get("docProps/app.xml"))?;
        let mut source = Input {
            fields: Vec::new(),
            t: &t,
            budget: crate::limits::Budget::new(self.limits),
            skip: self.skip_images,
            comments: HashMap::new(),
            notes: HashMap::new(),
        };
        let (doc, refs) = source.part(&t.stories[0])?;
        child(doc.root_element(), "body").ok_or_else(|| invalid("missing body"))?;
        source.auxiliary(&refs)?;
        let mut s = Section::default();
        for block in doc
            .root_element()
            .children()
            .filter(|v| v.has_tag_name((WORDNS, "body")))
            .flat_map(children)
            .filter(|v| v.tag_name().namespace() == Some(WORDNS))
        {
            source.block(block, &refs, &mut s.paragraphs)?;
            let sect = if block.has_tag_name((WORDNS, "sectPr")) {
                Some(block)
            } else {
                child(block, "pPr").and_then(|p| child(p, "sectPr"))
            };
            if let Some(n) = sect {
                layout(&mut s, n);
                for item in n
                    .children()
                    .filter(|v| matches!(v.tag_name().name(), "headerReference" | "footerReference"))
                {
                    if let Some(rel) = item
                        .attribute((RELNS, "id"))
                        .and_then(|id| refs.get(id))
                        .filter(|r| !r.external)
                    {
                        let saved = std::mem::take(&mut source.fields);
                        let (part, rels) = source.part(&rel.target)?;
                        s.set_story(
                            item.tag_name().name() == "footerReference",
                            match value(item, "type") {
                                "odd" => "default",
                                v => v,
                            },
                            source.blocks(part.root_element(), &rels)?,
                        )?;
                        source.fields = saved;
                    }
                }
                d.sections.push(std::mem::take(&mut s));
            }
        }
        if !s.paragraphs.is_empty() {
            d.sections.push(s);
        }
        Ok(d)
    }
}

impl Paragraph {
    fn has_item(&self) -> bool {
        self.page_break
            || self.picture.is_some()
            || self.ruby.is_some()
            || self.field.is_some()
            || self.text_box.is_some()
            || !self.formula.is_empty()
    }
    fn take_item(&mut self) -> Self {
        Self {
            page_break: std::mem::take(&mut self.page_break),
            picture: self.picture.take(),
            ruby: self.ruby.take(),
            field: self.field.take(),
            text_box: self.text_box.take(),
            formula: std::mem::take(&mut self.formula),
            ..Default::default()
        }
    }
    pub(crate) fn mark_item(&mut self) {
        if self.has_item() {
            let item = self.take_item();
            self.pending.push((self.item_at, item));
        }
        self.item_at = self.runs.len();
    }
    // Writers represent these items as blocks. Move runs once, in source order.
    pub(crate) fn append_to(
        mut self,
        out: &mut Vec<Self>,
        budget: &mut crate::limits::Budget,
    ) -> io::Result<()> {
        if self.pending.is_empty() && (!self.has_item() || self.runs.is_empty()) {
            self.item_at = 0;
            out.push(self);
            return Ok(());
        }
        self.mark_item();
        // The source paragraph already accounts for one output block.
        budget.charge(self.pending.len() - 1, 0)?;
        let mut fields = std::mem::take(&mut self.imported_fields).into_iter().peekable();
        self.preserve.clear();
        let mut set_fields = |p: &mut Self, offset: usize| {
            while fields
                .peek()
                .is_some_and(|(_, end, _)| *end <= offset + p.runs.len())
            {
                if let Some((start, end, code)) = fields.next()
                    && start >= offset
                {
                    if p.preserve.is_empty() {
                        p.preserve = format!("{{{code}}}");
                    }
                    p.imported_fields.push((start - offset, end - offset, code));
                }
            }
        };
        let format = self.format.clone();
        let style = self.style.clone();
        let copied = style.as_ref().map_or(0, String::len)
            + format.alignment.len()
            + format.text_alignment.len()
            + format.line_rule.len()
            + format.fill.len()
            + format.border_bottom_color.len();
        budget.charge(0, copied.saturating_mul(self.pending.len() * 2))?;
        let fragment = || {
            let mut p = Self {
                style: style.clone(),
                format: format.clone(),
                ..Default::default()
            };
            p.format.page_break_before = false;
            p
        };
        let mut runs = std::mem::take(&mut self.runs).into_iter();
        let mut start = 0;
        for (at, mut item) in std::mem::take(&mut self.pending) {
            if at > start {
                budget.charge(1, 0)?;
                self.runs = runs.by_ref().take(at - start).collect();
                set_fields(&mut self, start);
                out.push(std::mem::replace(&mut self, fragment()));
            }
            item.style = style.clone();
            item.format = self.format.clone();
            if at == 0 && start == 0 {
                item.list = self.list.take();
                item.bookmark = std::mem::take(&mut self.bookmark);
                self.format.page_break_before = false;
            }
            out.push(item);
            start = at;
        }
        if runs.len() > 0 {
            budget.charge(1, 0)?;
            self.runs = runs.collect();
            set_fields(&mut self, start);
            out.push(self);
        }
        Ok(())
    }
    pub(crate) fn split_items(ps: &mut Vec<Self>, budget: &mut crate::limits::Budget) -> io::Result<()> {
        if ps
            .iter()
            .any(|p| !p.pending.is_empty() || p.has_item() && !p.runs.is_empty())
        {
            for p in std::mem::take(ps) {
                p.append_to(ps, budget)?;
            }
        }
        Ok(())
    }
}

fn live_field(code: &str) -> bool {
    if crate::files::restricted_field(code) || code.contains(['{', '}']) {
        return false;
    }
    let mut words = code.split_whitespace();
    match words.next().unwrap_or_default().to_ascii_uppercase().as_str() {
        "PAGE" | "NUMPAGES" | "SECTIONPAGES" | "DATE" | "TIME" | "SEQ" | "TOC" | "STYLEREF" => true,
        "HYPERLINK" => {
            let Some(raw) = words.next() else { return false };
            let target = raw
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(raw);
            Link {
                target: target.into(),
                internal: false,
            }
            .destination()
            .is_ok()
        }
        _ => false,
    }
}
impl Paragraph {
    fn finish_field(&mut self, code: &mut String, start: usize) {
        let trimmed = code.trim();
        if live_field(trimmed) {
            if self.preserve.is_empty() {
                self.preserve = format!("{{{trimmed}}}");
            }
            self.imported_fields
                .push((start, self.runs.len(), trimmed.into()));
        }
        code.clear();
    }
}

fn font_strings(f: &Font) -> [&str; 7] {
    [
        f.style.as_deref().unwrap_or_default(),
        f.name.as_deref().unwrap_or_default(),
        &f.lang,
        f.vertical.as_deref().unwrap_or_default(),
        f.highlight.as_deref().unwrap_or_default(),
        f.underline.as_deref().unwrap_or_default(),
        f.colour.as_deref().unwrap_or_default(),
    ]
}
