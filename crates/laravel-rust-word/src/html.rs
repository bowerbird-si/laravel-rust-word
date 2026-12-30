use crate::{Document, Font, Section, convert, docx::invalid};
use ego_tree::NodeRef;
use scraper::{Html, Node};
use std::io;
pub(crate) fn rgb(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn style(f: &mut Font, s: &str) {
    for declaration in s.split(';') {
        let Some((key, value)) = declaration.split_once(':') else {
            continue;
        };
        let v = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "font-weight" => f.bold = Some(v.contains("bold")),
            "font-style" => f.italic = Some(matches!(v, "italic" | "oblique")),
            "font-size" => f.size = convert("cssToPoint", v).filter(|n| (0.5..=819.).contains(n)),
            "color" => {
                let hex = v.strip_prefix('#').unwrap_or(v);
                if rgb(hex) {
                    f.colour = Some(hex.into())
                }
            }
            "text-decoration" => {
                if v.contains("underline") {
                    f.underline = Some("single".into())
                }
                if v.contains("line-through") {
                    f.strike = Some(true)
                }
            }
            _ => {}
        }
    }
}
fn twips(s: &str) -> i32 {
    convert("cssToPoint", s)
        .filter(|n| n.abs() <= 100000.)
        .map(|n| (n * 20.).round() as i32)
        .unwrap_or_default()
}
fn html_style(mut p: Option<&mut crate::Paragraph>, f: &mut Font, css: &str) {
    style(f, css);
    for decl in css.split(';') {
        let Some((key, value)) = decl.split_once(':') else {
            continue;
        };
        let k = key.trim().to_ascii_lowercase();
        let v = value.trim();
        match k.as_str() {
            "font-family" => {
                f.name = v
                    .split(',')
                    .next()
                    .map(|n| n.trim_matches([' ', '\'', '"']).into())
            }
            "font-variant" if v == "small-caps" => {
                f.small_caps = Some(true);
                f.all_caps = Some(false);
            }
            "background-color" => {
                let col = v.trim_start_matches('#');
                if rgb(col) {
                    f.shading = Some(crate::Shading {
                        fill: col.into(),
                        ..Default::default()
                    });
                }
            }
            "letter-spacing" => f.spacing = i16::try_from(twips(v)).unwrap_or_default(),
            "direction" => f.rtl = v == "rtl",
            "display" => f.hidden = v == "none",
            _ => {}
        }
        let Some(block) = p.as_deref_mut() else { continue };
        let a = &mut block.format;
        match k.as_str() {
            "direction" => a.bidi = v == "rtl",
            "text-indent" => {
                a.indentation = Some(crate::Indentation {
                    first_line: twips(v),
                    ..Default::default()
                })
            }
            "text-align" => a.alignment = if v == "justify" { "both" } else { v }.into(),
            "line-height" => {
                if let Ok(mut n) = v.trim_end_matches('%').parse::<f64>() {
                    if v.ends_with('%') {
                        n /= 100.;
                    }
                    if n > 0. && n <= 100. {
                        a.line_height = Some(n);
                    }
                }
            }
            "margin" => {
                a.before = Some(twips(v));
                a.after = a.before;
            }
            "margin-top" => a.before = Some(twips(v)),
            "margin-bottom" => a.after = Some(twips(v)),
            _ => {}
        }
    }
}
use crate::{Cell, FormField, Frame, ListItem, Paragraph, RowFormat, Table, TableFormat};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use scraper::ElementRef;
use std::collections::HashMap;
/// Resource resolver supplied by an importing application.
pub type HtmlResolver<'a> = dyn Fn(&str) -> io::Result<Vec<u8>> + 'a;
/// HTML import controls. No file or network resources are loaded by default.
#[derive(Default)]
pub struct HtmlImport<'a> {
    /// Resolve external image references explicitly.
    pub resolve: Option<&'a HtmlResolver<'a>>,
    /// Skip inter-element blank text.
    pub trim_blank_nodes: bool,
    /// Optional literal substitution in image sources.
    pub substitute: Option<(&'a str, &'a str)>,
}
struct Import<'a, 'b> {
    options: &'a HtmlImport<'b>,
    rules: HashMap<String, String>,
    numbers: Vec<crate::Numbering>,
    lists: HashMap<(String, Option<u32>), usize>,
    checks: usize,
    budget: crate::limits::Budget,
    pub(crate) limits: crate::PackageLimits,
}
fn collect(n: NodeRef<'_, Node>) -> String {
    n.descendants()
        .filter_map(|v| v.value().as_text().map(|t| t.text.as_ref()))
        .collect()
}
fn ensure<'a>(s: &'a mut Section, at: &mut Option<usize>) -> &'a mut Paragraph {
    let i = *at.get_or_insert_with(|| {
        s.paragraph();
        s.paragraphs.len() - 1
    });
    &mut s.paragraphs[i]
}
fn width(v: Option<&str>, default: u32) -> u32 {
    match v {
        None => default,
        Some(s) => {
            if let Some(n) = s.strip_suffix('%') {
                n.parse::<u32>().unwrap_or_default().saturating_mul(50)
            } else {
                s.parse::<u32>().unwrap_or_default().saturating_mul(15)
            }
        }
    }
}
impl Document {
    /// Parse HTML with scripting and external resources disabled.
    pub fn from_html(source: &str) -> io::Result<Self> {
        HtmlImport::default().read(source)
    }
}
impl HtmlImport<'_> {
    /// Read a complete document or fragment using the HTML5 parser.
    pub fn read(&self, source: &str) -> io::Result<Document> {
        self.read_with_limits(source, Default::default())
    }
    /// Apply input, traversal and image budgets to an HTML fragment.
    pub fn read_with_limits(&self, source: &str, limits: crate::PackageLimits) -> io::Result<Document> {
        self.fragment(source, limits, Vec::new())
    }
    fn fragment(
        &self,
        source: &str,
        limits: crate::PackageLimits,
        numbers: Vec<crate::Numbering>,
    ) -> io::Result<Document> {
        let limits = limits.effective();
        if source.len() > limits.input_bytes {
            return Err(crate::limits::limit("input bytes", limits.input_bytes));
        }
        let dom = bounded(source, limits)?;
        let root = dom.root_element();
        let mut state = Import {
            options: self,
            rules: HashMap::new(),
            lists: numbers
                .iter()
                .enumerate()
                .filter(|(_, n)| n.instances > 0)
                .filter_map(|(i, n)| n.levels.first().map(|l| ((l.format.clone(), l.start), i + 1)))
                .collect(),
            numbers,
            checks: 0,
            budget: crate::limits::Budget::new(limits),
            limits,
        };
        for node in root
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|n| n.value().name() == "style")
        {
            for rule in collect(*node).split('}') {
                if let Some((selector, css)) = rule.split_once('{') {
                    state.rules.insert(selector.trim().into(), css.into());
                }
            }
        }
        let mut d = Document::default();
        state.visit(*root, d.section(), &mut None, Font::default(), 0, None)?;
        for s in &mut d.sections {
            crate::Paragraph::split_items(&mut s.paragraphs, &mut state.budget)?;
        }
        d.numbering = state.numbers;
        Ok(d)
    }
    /// Append a fragment to an existing section by index.
    pub fn append(&self, d: &mut Document, index: usize, source: &str) -> io::Result<()> {
        let doc = self.fragment(source, Default::default(), d.numbering.clone())?;
        let s = d
            .sections
            .get_mut(index)
            .ok_or_else(|| invalid("missing import target"))?;
        d.numbering = doc.numbering;
        for section in doc.sections {
            s.paragraphs.extend(section.paragraphs);
        }
        Ok(())
    }
}
impl Import<'_, '_> {
    fn charge(&mut self, cost: usize) -> io::Result<()> {
        self.budget.charge(0, cost)
    }
    fn image(&mut self, el: ElementRef<'_>, css: &str, p: &mut Paragraph) -> io::Result<()> {
        let mut src = el.attr("src").unwrap_or_default().to_owned();
        if let Some((find, repl)) = self.options.substitute.filter(|v| !v.0.is_empty()) {
            self.charge(src.matches(find).count().saturating_mul(repl.len()))?;
            src = src.replace(find, repl);
        }
        let data = if src.starts_with("data:image/") {
            let (prefix, data) = src
                .split_once(',')
                .filter(|(k, v)| k.ends_with(";base64") && v.len() <= 24 << 20)
                .ok_or_else(|| invalid("invalid image data"))?;
            let _ = prefix;
            STANDARD.decode(data).map_err(|_| invalid("invalid image data"))?
        } else if let Some(resolve) = self.options.resolve {
            resolve(&src)?
        } else {
            if let Some(alt) = el.attr("alt") {
                self.charge(alt.len())?;
                p.push(alt, Font::default());
            }
            return Ok(());
        };

        let size = |k: &str| {
            let v = el.attr(k).unwrap_or_default();
            if let Some(n) = v.strip_suffix("pt") {
                n.parse::<f64>().unwrap_or_default() * 4. / 3.
            } else {
                v.trim_end_matches("px").parse::<f64>().unwrap_or_default()
            }
        };
        let (w, h) = (size("width"), size("height"));
        let mut frame = Frame {
            width: w,
            height: h,
            pixels: w > 0. || h > 0.,
            ..Default::default()
        };
        for decl in css.split(';') {
            if let Some((k, v)) = decl.split_once(':')
                && k.trim() == "float"
                && matches!(v.trim(), "left" | "right")
            {
                frame.positioning = "relative".into();
                frame.wrap = "tight".into();
                frame.float = v.trim().into();
            }
        }
        let mut pic = self
            .budget
            .picture(&data, frame, false)?
            .ok_or_else(|| invalid("missing image"))?;
        self.charge(el.attr("alt").map_or(0, str::len))?;
        pic.alt = el.attr("alt").unwrap_or_default().into();
        p.mark_item();
        p.picture = Some(Box::new(pic));
        Ok(())
    }
    fn visit(
        &mut self,
        n: NodeRef<'_, Node>,
        s: &mut Section,
        at: &mut Option<usize>,
        mut f: Font,
        depth: usize,
        mut list: Option<(usize, u8, usize)>,
    ) -> io::Result<()> {
        if depth > self.limits.depth {
            return Err(crate::limits::limit("depth", self.limits.depth));
        }
        self.budget.charge(1, 0)?;
        if let Node::Text(text) = n.value() {
            if (at.is_none()
                && !n
                    .parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| p.value().name() == "h0")
                || self.options.trim_blank_nodes)
                && text.text.trim().is_empty()
            {
                return Ok(());
            }
            self.charge(text.text.len() + f.lang.len() + f.name.as_ref().map_or(0, String::len))?;
            if text.text.as_ref() == "\n"
                && n.prev_sibling()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|v| v.value().name() == "br")
            {
                return Ok(());
            }
            if at.is_none() {
                ensure(s, at).plain_text = true;
            }
            ensure(s, at).push(&crate::reader::clean_text(text.text.to_string()), f);
            return Ok(());
        }
        let mut block = false;
        let mut page_after = false;
        if let Some(el) = ElementRef::wrap(n) {
            if el.value().attrs().count() > self.limits.attributes {
                return Err(crate::limits::limit("attributes", self.limits.attributes));
            }
            let tag = el.value().name();
            let mut css = String::new();
            for selector in std::iter::once(tag.to_owned())
                .chain(el.value().classes().map(|c| format!(".{c}")))
                .chain(el.attr("id").map(|id| format!("#{id}")))
            {
                if let Some(v) = self.rules.get(&selector) {
                    if css.len() + v.len() > self.budget.text_left {
                        return Err(invalid("HTML style limit"));
                    }
                    css.push_str(v);
                    css.push(';');
                }
            }
            css.push_str(el.attr("style").unwrap_or_default());
            self.charge(css.len())?;
            if let Some(lang) = el.attr("lang") {
                f.lang = lang.into();
            }
            match tag {
                "head" | "script" | "style" | "template" | "iframe" | "object" => return Ok(()),
                "li" if n.children().take(2).count() == 1
                    && n.first_child()
                        .and_then(ElementRef::wrap)
                        .is_some_and(|c| matches!(c.value().name(), "ol" | "ul")) =>
                {
                    block = true;
                    *at = None;
                }
                "p" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    if css.replace(' ', "").contains("page-break-after:always") {
                        page_after = true;
                    }
                    block = true;
                    let reuse = tag == "p"
                        && n.prev_sibling().is_none()
                        && n.parent()
                            .and_then(ElementRef::wrap)
                            .is_some_and(|c| c.value().name() == "li");
                    if !reuse {
                        *at = None;
                    }
                    let p = ensure(s, at);
                    if let Some(num) = tag.strip_prefix('h') {
                        p.style = Some(format!("Heading{num}"));
                    }
                    if tag == "li"
                        && let Some((id, level, instance)) = list
                    {
                        p.list = Some(Box::new(ListItem {
                            name: self.numbers[id - 1].name.clone(),
                            instance,
                            level,
                            ..Default::default()
                        }));
                    }
                }
                "div" | "section" | "blockquote" | "header" | "footer" => {
                    block = true;
                    *at = None;
                }
                "ol" | "ul" => {
                    block = true;
                    *at = None;
                    if let Some((id, level, instance)) = list {
                        if level >= 8 {
                            return Err(invalid("list depth"));
                        }
                        list = Some((id, level + 1, instance));
                    } else {
                        let id = self.numbers.len() + 1;
                        let mut a = crate::numbering::preset(if tag == "ol" { 9 } else { 3 });
                        if tag == "ol" {
                            a.levels[0].format = match el.attr("type") {
                                Some("a") => "lowerLetter",
                                Some("A") => "upperLetter",
                                Some("i") => "lowerRoman",
                                Some("I") => "upperRoman",
                                _ => "decimal",
                            }
                            .into();
                            a.levels[0].start =
                                el.attr("start").and_then(|v| v.parse().ok()).filter(|v| *v > 0);
                        }
                        let key = (a.levels[0].format.clone(), a.levels[0].start);
                        let id = if let Some(&known) = self.lists.get(&key) {
                            known
                        } else {
                            if id > 4096 {
                                return Err(crate::limits::limit("numbering", 4096));
                            }
                            self.lists.insert(key, id);
                            a.name = format!("HTML{id}");
                            while self.numbers.iter().any(|d| d.name == a.name) {
                                a.name.push('_');
                            }
                            self.numbers.push(a);
                            id
                        };
                        let count = &mut self.numbers[id - 1].instances;
                        *count = count.saturating_add(1);
                        list = Some((id, 0, *count));
                    }
                }
                "table" => {
                    *at = None;
                    for c in el
                        .children()
                        .filter_map(ElementRef::wrap)
                        .filter(|c| c.value().name() == "caption")
                    {
                        let text = crate::reader::clean_text(collect(*c));
                        self.budget.charge(2, text.len())?;
                        s.text(&text);
                    }
                    return self.table(el, s, f, depth);
                }
                "img" => return self.image(el, &css, ensure(s, at)),
                "input" => {
                    if el.attr("type") == Some("checkbox") {
                        if at.is_some() {
                            return Err(invalid("inline checkbox"));
                        }
                        s.paragraph().form = Some(Box::new(FormField {
                            kind: "checkbox".into(),
                            name: format!("checkbox{}", self.checks),
                            value: if el.attr("checked") == Some("true") {
                                "1"
                            } else {
                                ""
                            }
                            .into(),
                            ..Default::default()
                        }));
                        self.checks += 1;
                    }
                    return Ok(());
                }
                "br" => {
                    ensure(s, at).line_break();
                    return Ok(());
                }
                "hr" => {
                    *at = None;
                    let p = s.paragraph();
                    *p.format = crate::ParagraphFormat {
                        before: Some(120),
                        after: Some(120),
                        line_height: Some(1.),
                        border_bottom_size: 1,
                        border_bottom_color: "000000".into(),
                        ..Default::default()
                    };
                    p.push(
                        "",
                        Font {
                            size: Some(3.),
                            ..Default::default()
                        },
                    );
                    return Ok(());
                }
                "b" | "strong" => f.bold = Some(true),
                "i" | "em" => f.italic = Some(true),
                "sup" => f.vertical = Some("superscript".into()),
                "sub" => f.vertical = Some("subscript".into()),
                "u" => f.underline = Some("single".into()),
                "ruby" => {
                    let mut r = crate::Ruby::default();
                    for c in n.children() {
                        match c.value().as_element().map(|v| v.name()) {
                            Some("rt") => r.annotation = collect(c),
                            Some("rp") => {}
                            _ => r.base.push_str(&collect(c)),
                        }
                    }
                    self.charge(r.annotation.len() + r.base.len())?;
                    ensure(s, at).mark_item();
                    ensure(s, at).ruby = Some(Box::new(r));
                    return Ok(());
                }
                "a" => {
                    let href = el.attr("href").filter(|v| !v.is_empty()).unwrap_or("#");
                    let internal = href.starts_with('#') && href.len() > 1;
                    let l = crate::Link {
                        target: if internal { &href[1..] } else { href }.into(),
                        internal,
                    };
                    html_style(None, &mut f, &css);
                    let p = ensure(s, at);
                    let text = crate::reader::clean_text(collect(n));
                    self.charge(
                        text.len() + href.len() + f.lang.len() + f.name.as_ref().map_or(0, String::len),
                    )?;
                    p.push(&text, f);
                    if l.destination().is_ok()
                        && let Some(r) = p.runs.last_mut()
                    {
                        r.link = Some(Box::new(l));
                        r.html_link = true;
                    }
                    return Ok(());
                }
                _ => {}
            }
            html_style(at.and_then(|i| s.paragraphs.get_mut(i)), &mut f, &css);
        }
        for c in n.children() {
            self.visit(c, s, at, f.clone(), depth + 1, list)?;
        }
        if page_after {
            s.page_break();
        }
        if block {
            *at = None;
        }
        Ok(())
    }
    fn table(&mut self, el: ElementRef<'_>, s: &mut Section, f: Font, depth: usize) -> io::Result<()> {
        let pct = el.attr("width").is_some_and(|v| v.ends_with('%'));
        let w = width(el.attr("width"), 0);
        let mut t = Table {
            format: Some(TableFormat {
                width: w,
                unit: if pct { "pct" } else { "dxa" }.into(),
                layout: "autofit".into(),
                cell_spacing: el.attr("cellspacing").map(|v| width(Some(v), 0)),
                ..Default::default()
            }),
            ..Default::default()
        };
        for row in el
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|v| v.value().name() == "tr")
        {
            if row
                .ancestors()
                .filter_map(ElementRef::wrap)
                .find(|v| v.value().name() == "table")
                != Some(el)
            {
                continue;
            }
            let mut cells = Vec::new();
            for c in row
                .child_elements()
                .filter(|v| matches!(v.value().name(), "td" | "th"))
            {
                let mut cell = Cell {
                    width: width(c.attr("width"), w),
                    percent: pct,
                    span: c.attr("colspan").and_then(|v| v.parse().ok()).unwrap_or_default(),
                    ..Default::default()
                };
                cell.format.vertical = c.attr("valign").unwrap_or_default().into();
                if let Some(bg) = c
                    .attr("bgcolor")
                    .map(|s| s.trim_start_matches('#'))
                    .filter(|v| rgb(v))
                {
                    cell.format.shading = Some(crate::Shading {
                        fill: bg.into(),
                        ..Default::default()
                    });
                }
                for decl in c.attr("style").unwrap_or_default().split(';') {
                    if let Some((k, v)) = decl.split_once(':')
                        && k.trim() == "padding"
                    {
                        cell.format.padding = [u32::try_from(twips(v.trim())).ok(); 4];
                    }
                }
                let mut cell_font = f.clone();
                if let Some(bg) = &cell.format.shading {
                    cell_font.shading = Some(bg.clone());
                }
                let mut tmp = Section::default();
                let mut at = None;
                for v in c.children() {
                    self.visit(v, &mut tmp, &mut at, cell_font.clone(), depth + 1, None)?;
                }
                crate::Paragraph::split_items(&mut tmp.paragraphs, &mut self.budget)?;
                cell.content = tmp.paragraphs;
                cells.push(cell);
            }
            t.rows.push(cells);
            t.row_formats.push(RowFormat {
                header: row
                    .parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| p.value().name() == "thead"),
                ..Default::default()
            });
        }
        s.paragraph().table = Some(Box::new(t));
        Ok(())
    }
}

// Use the same tokenizer and tree builder as Html::parse_document. Inspect new
// nodes in bounded batches, including implied elements and reparented nodes.
pub(crate) fn bounded(source: &str, limits: crate::PackageLimits) -> io::Result<Html> {
    use html5ever::{
        TokenizerResult,
        tokenizer::{BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer},
        tree_builder::TreeBuilder,
    };
    use std::cell::Cell;
    struct Sink<'a> {
        queue: &'a BufferQueue,
        remaining: Cell<Option<usize>>,
        builder: TreeBuilder<ego_tree::NodeId, scraper::HtmlTreeSink>,

        attrs: Cell<usize>,
    }
    impl TokenSink for Sink<'_> {
        type Handle = ego_tree::NodeId;
        fn process_token(&self, t: Token, line: u64) -> TokenSinkResult<Self::Handle> {
            if !matches!(t, Token::ParseError(_)) {
                self.remaining
                    .set(Some(self.queue.peek_front_chunk_mut().map_or(0, |s| s.len())));
            }
            if let Token::TagToken(tag) = &t {
                self.attrs.set(self.attrs.get().max(tag.attrs.len()));
            }
            self.builder.process_token(t, line)
        }
        fn end(&self) {
            self.builder.end()
        }
        fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
            self.builder
                .adjusted_current_node_present_but_not_in_html_namespace()
        }
    }
    let queue = BufferQueue::default();
    let sink = Sink {
        queue: &queue,
        remaining: Cell::new(None),
        builder: TreeBuilder::new(
            scraper::HtmlTreeSink::new(Html::new_document()),
            Default::default(),
        ),

        attrs: Cell::new(0),
    };
    let tokenizer = Tokenizer::new(sink, Default::default());

    let mut checked = 0;
    let mut rest = source;
    let mut pending = 0;
    let mut next_check = 4096;
    // html5ever checks duplicate attribute names before emitting a tag.
    // For an unfinished token, close each possible quote state in an
    // independent tokenizer. Double the interval for long values or comments.
    struct Probe(Cell<usize>);
    impl TokenSink for Probe {
        type Handle = ();
        fn process_token(&self, t: Token, _: u64) -> TokenSinkResult<()> {
            if let Token::TagToken(tag) = t {
                self.0.set(self.0.get().max(tag.attrs.len()));
            }
            TokenSinkResult::Continue
        }
    }

    loop {
        let stop = rest.is_empty();
        if stop {
            tokenizer.end()
        } else {
            let mut n = rest.len().min(1024);
            while !rest.is_char_boundary(n) {
                n -= 1
            }
            let chunk = &rest[..n];
            rest = &rest[n..];
            queue.push_back(chunk.into());
            while let TokenizerResult::Script(_) = tokenizer.feed(&queue) {}
            let end = source.len() - rest.len();
            if let Some(tail) = tokenizer.sink.remaining.take() {
                pending = source.floor_char_boundary(end.saturating_sub(tail));
                next_check = 4096;
            }
            if end - pending >= next_check {
                let probe = Tokenizer::new(Probe(Cell::new(0)), Default::default());
                let buffer = BufferQueue::default();
                buffer.push_back(source[pending..end].into());
                buffer.push_back(">\"'>'\">".into());
                let _ = probe.feed(&buffer);
                if probe.sink.0.get() > limits.attributes {
                    return Err(crate::limits::limit("attributes", limits.attributes));
                }
                next_check *= 2;
            }
        }
        if tokenizer.sink.attrs.get() > limits.attributes {
            return Err(crate::limits::limit("attributes", limits.attributes));
        }
        let dom = tokenizer.sink.builder.sink.0.borrow();
        let size = dom.tree.nodes().len();
        if size > limits.nodes {
            return Err(crate::limits::limit("nodes", limits.nodes));
        }
        for node in dom.tree.nodes().rev().take(size - checked) {
            if node.value().is_element() && node.ancestors().nth(limits.depth).is_some() {
                return Err(crate::limits::limit("depth", limits.depth));
            }
        }
        checked = size;
        if stop {
            break;
        }
    }
    let dom = tokenizer.sink.builder.sink.0.into_inner();
    // Adoption and merged root attributes can change existing elements.
    for node in dom.tree.nodes() {
        if let Some(el) = ElementRef::wrap(node) {
            if el.value().attrs().count() > limits.attributes {
                return Err(crate::limits::limit("attributes", limits.attributes));
            }
            if node.ancestors().nth(limits.depth).is_some() {
                return Err(crate::limits::limit("depth", limits.depth));
            }
        }
    }
    Ok(dom)
}
