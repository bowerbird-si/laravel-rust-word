use crate::{
    Template,
    complex::insert_xml,
    docx::{MAX, Parts, invalid, literal},
    parts::{RELNS, RELSSTART, WORDNS},
    template::parse,
};
use std::{
    collections::{HashMap, HashSet},
    io,
};
/// Optional SetImageValue overrides. `ImageOptions::default()` preserves the aspect ratio.
#[derive(Clone, Debug, Default)]
pub struct ImageOptions {
    /// Width including optional unit.
    pub width: Option<String>,
    /// Height including optional unit.
    pub height: Option<String>,
    /// Fit inside the requested box.
    pub ratio: Option<bool>,
    /// Maximum replacements per story. None replaces all.
    pub limit: Option<usize>,
}
fn size(raw: &str, default: f64) -> (f64, &str) {
    if raw == "auto" {
        return (0., "auto");
    }
    let end = raw
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(raw.len());
    let (number, unit) = raw.split_at(end);
    if matches!(
        unit,
        "" | "cm" | "mm" | "in" | "pt" | "pc" | "px" | "%" | "em" | "ex"
    ) && let Ok(n) = number.parse::<f64>()
        && n > 0.
        && n <= 1e6
    {
        return (n, if unit.is_empty() { "px" } else { unit });
    }
    (default, "px")
}
fn dim(n: f64, unit: &str) -> String {
    if unit == "auto" {
        "auto".into()
    } else {
        format!("{n}{unit}")
    }
}
impl ImageOptions {
    fn dimensions(&self, args: &str, native_width: u32, native_height: u32) -> String {
        let ratio = f64::from(native_width) / f64::from(native_height);
        let (mut width, mut height, mut fit) = ("", "", true);
        for (i, s) in args.split(':').enumerate() {
            let (k, v) = s.split_once('=').unwrap_or(("", s));
            match (k, i) {
                ("ratio", _) | ("", 2) => fit = !matches!(v, "" | "f" | "-" | "false"),
                ("size", _) | ("", 0) if v.contains('x') && !v.ends_with("px") => {
                    (width, height) = v.split_once('x').unwrap_or((v, ""))
                }
                ("width", _) | ("", 0) => width = v,
                ("height", _) | ("", 1) if height.is_empty() => height = v,
                _ => {}
            }
        }
        let width = self.width.as_deref().unwrap_or(width);
        let (mut w, mut u) = size(width, 115.);
        let height = self.height.as_deref().unwrap_or(height);
        let (mut h, mut v) = size(height, 70.);
        if args.contains(':') && (width.is_empty() || height.is_empty()) {
            match (width.is_empty(), height.is_empty()) {
                (true, true) => {
                    w = f64::from(native_width);
                    h = f64::from(native_height);
                }
                (true, false) if v != "auto" => {
                    w = h * ratio;
                    u = v;
                }
                (false, true) if u != "auto" => {
                    h = w / ratio;
                    v = u;
                }
                _ => {}
            }
        } else if self.ratio.unwrap_or(fit) && u == v && u != "auto" {
            if h * ratio > w {
                h = w / ratio
            } else {
                w = h * ratio
            }
        }
        format!("width:{};height:{}", dim(w, u), dim(h, v))
    }
}
fn add_rel(parts: &mut Parts, story: &str, target: &str, kind: &str) -> io::Result<String> {
    let (dir, leaf) = story
        .rsplit_once('/')
        .map_or((String::new(), story), |(d, n)| (format!("{d}/"), n));
    let path = format!("{dir}_rels/{leaf}.rels");
    let blank = format!("{RELSSTART}</Relationships>");
    let b = parts.get(&path).map_or(blank.as_bytes(), Vec::as_slice);
    let doc = parse(b)?;
    let ids: HashSet<_> = doc.descendants().filter_map(|n| n.attribute("Id")).collect();
    let id = (1..=100_000)
        .map(|i| format!("rId{i}"))
        .find(|k| !ids.contains(k.as_str()))
        .ok_or_else(|| invalid("relationship limit"))?;
    let rels = insert_xml(
        b,
        &format!(r#"<Relationship Id="{id}" Type="{RELNS}/{kind}" Target="{target}"/>"#),
    )?;
    parts.insert(path, rels);
    Ok(id)
}
impl Template {
    /// Insert a PNG, JPEG or GIF from a lazy supplier, e.g. `t.set_image("logo",options,||Ok(data))?`.
    pub fn set_image(
        &mut self,
        name: &str,
        options: ImageOptions,
        load: impl FnOnce() -> io::Result<Vec<u8>>,
    ) -> io::Result<()> {
        if options.limit == Some(0) {
            return Ok(());
        }
        let prefix = format!("{name}:");
        let matches = |k: &str| k == name || k.starts_with(&prefix);
        let variables = self.variables()?;
        if !variables.iter().any(|(k, _)| matches(k)) {
            return Ok(());
        }
        let image = load()?;
        let pic = crate::Picture::with_limits(&image, Default::default(), self.limits)?;
        let kind = pic.kind;
        let (w, h) = pic.dimensions();
        let (w, h) = (w as u32, h as u32);
        let mut next = self.parts.clone();
        let mut media = HashMap::new();
        let mut total: usize = next.values().map(Vec::len).sum();
        for story in &self.stories {
            let mut names = HashSet::new();
            self.scan(&self.parts[story], false, |k| {
                if matches(k) {
                    names.insert(k.to_owned());
                }
                None
            })?;
            if names.is_empty() {
                continue;
            }
            let dir = story
                .rsplit_once('/')
                .map_or(String::new(), |(d, _)| format!("{d}/"));
            let target = if let Some(v) = media.get(&dir) {
                String::clone(v)
            } else {
                let target = (1..=self.limits.entries + 1)
                    .map(|i| format!("media/image{i}.{kind}"))
                    .find(|n| !next.contains_key(&format!("{dir}{n}")))
                    .ok_or_else(|| invalid("media part limit"))?;
                total += image.len();
                if total > self.limits.expanded_bytes {
                    return Err(invalid("package limit"));
                }
                media.insert(dir.clone(), target.clone());
                next.insert(format!("{dir}{target}"), image.clone());
                let mut safe = String::new();
                literal(&mut safe, &format!("{dir}{target}"))?;
                let types = insert_xml(
                    &next["[Content_Types].xml"],
                    &format!(r#"<Override PartName="/{safe}" ContentType="image/{kind}"/>"#),
                )?;
                next.insert("[Content_Types].xml".into(), types);
                target
            };
            let id = add_rel(&mut next, story, &target, "image")?;
            let mut replacements = HashMap::new();
            for k in names {
                let style = options.dimensions(k.strip_prefix(&prefix).unwrap_or_default(), w, h);
                replacements.insert(k,format!(r##"<w:pict xmlns:w="{WORDNS}" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:r="{RELNS}"><v:shape type="#_x0000_t75" filled="f" stroked="f" style="{style}"><v:imagedata r:id="{id}" o:title=""/></v:shape></w:pict>"##));
            }
            let mut left = options.limit.unwrap_or(usize::MAX);
            if let Some(b) = self.scan(&self.parts[story], true, |key| {
                if left == 0 {
                    return None;
                }
                let v = replacements.get(key)?;
                left -= 1;
                Some(v.as_str())
            })? {
                total = total - self.parts[story].len() + b.len();
                if total > self.limits.expanded_bytes {
                    return Err(invalid("package limit"));
                }
                next.insert(story.clone(), b);
            }
        }
        crate::template::check_media(&next, self.limits)?;
        if next.len() > self.limits.entries
            || next.values().any(|b| b.len() > self.limits.entry_bytes)
            || next.values().map(Vec::len).sum::<usize>() > self.limits.expanded_bytes
        {
            return Err(invalid("package limit"));
        }
        self.parts = next;
        Ok(())
    }
}
impl Template {
    /// Replace one main-story paragraph with a chart, e.g. `t.set_chart("plot",&chart)?`.
    pub fn set_chart(&mut self, name: &str, chart: &crate::Chart) -> io::Result<()> {
        let main = self.stories[0].clone();
        let doc = parse(&self.parts[&main])?;
        let key = format!("{}{name}{}", self.left, self.right);
        let Some(range) = doc
            .descendants()
            .find(|n| n.has_tag_name((WORDNS, "t")) && n.text().is_some_and(|s| s.contains(&key)))
            .and_then(|n| n.ancestors().find(|n| n.has_tag_name((WORDNS, "p"))))
            .map(|n| n.range())
        else {
            return Ok(());
        };
        let ids: HashSet<_> = doc
            .descendants()
            .filter(|n| n.tag_name().name() == "docPr")
            .filter_map(|n| n.attribute("id")?.parse::<usize>().ok())
            .collect();
        let dir = main
            .rsplit_once('/')
            .map_or(String::new(), |(d, _)| format!("{d}/"));
        let id = (1..=ids.len() + self.parts.len() + 1)
            .find(|n| !ids.contains(n) && !self.parts.contains_key(&format!("{dir}charts/chart{n}.xml")))
            .ok_or_else(|| invalid("chart number"))?;
        let target = format!("charts/chart{id}.xml");
        let mut next = self.parts.clone();
        let rel = add_rel(&mut next, &main, &target, "chart")?;
        let mut safe = String::new();
        literal(&mut safe, &format!("{dir}{target}"))?;
        let types = insert_xml(
            &next["[Content_Types].xml"],
            &format!(
                r#"<Override PartName="/{safe}" ContentType="application/vnd.openxmlformats-officedocument.drawingml.chart+xml"/>"#
            ),
        )?;
        next.insert("[Content_Types].xml".into(), types);
        next.insert(format!("{dir}{target}"), chart.xml()?);
        let mut x = format!(r#"<w:p xmlns:w="{WORDNS}" xmlns:r="{RELNS}">"#);
        chart.inline(&mut x, id);
        x.push_str("</w:p>");
        let x = x.replace(&format!("r:id=\"chart{id}\""), &format!("r:id=\"{rel}\""));
        if next.len() > 4096 || next.values().map(Vec::len).sum::<usize>() + x.len() > MAX {
            return Err(invalid("chart limit"));
        }
        let mut tmp = Self {
            limits: self.limits,
            parts: next,
            stories: self.stories.clone(),
            left: self.left.clone(),
            right: self.right.clone(),
        };
        tmp.patch_main(range, &x)?;
        self.parts = tmp.parts;
        Ok(())
    }
}

impl Template {
    /// Replace several image names atomically. Source zero is the fallback
    /// when fewer option records than names are supplied. Load only matches.
    pub fn set_images(
        &mut self,
        names: &[&str],
        options: &[ImageOptions],
        mut load: impl FnMut(usize) -> io::Result<Vec<u8>>,
    ) -> io::Result<()> {
        if names.is_empty() {
            return Ok(());
        }
        if options.is_empty() {
            return Err(invalid("missing image options"));
        }
        let mut next = Self {
            parts: self.parts.clone(),
            stories: self.stories.clone(),
            left: self.left.clone(),
            right: self.right.clone(),
            limits: self.limits,
        };
        let mut work = 512usize << 20;
        let mut fallback = None;
        for (i, &name) in names.iter().enumerate() {
            let source = if i < options.len() { i } else { 0 };
            let cost = next.parts.values().map(Vec::len).sum::<usize>();
            work = work
                .checked_sub(cost)
                .ok_or_else(|| invalid("image batch limit"))?;
            next.set_image(name, options[source].clone(), || {
                if source != 0 {
                    return load(source);
                }
                if fallback.is_none() {
                    fallback = Some(load(0)?)
                }
                fallback.clone().ok_or_else(|| invalid("missing image"))
            })?;
        }
        self.parts = next.parts;
        Ok(())
    }
}
