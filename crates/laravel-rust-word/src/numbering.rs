use crate::{
    docx::{MAX, invalid, literal, prop},
    parts::WORDNS,
};
use std::io;

/// A named list or a built-in list preset, at a zero-based depth.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListItem {
    /// Nonzero for lists that restart independently of their shared definition.
    pub instance: usize,
    /// Registered sequence name.
    pub name: String,
    /// Legacy list type, zero for default bullets.
    pub preset: u8,
    /// Depth from zero through eight.
    pub level: u8,
}
/// A numbered or bulleted sequence with up to nine levels.
#[derive(Clone, Debug, Default)]
pub struct Numbering {
    /// Number of independent HTML sequences assigned this style.
    pub instances: usize,
    /// Document-local identifier.
    pub name: String,
    /// Word multilevel type.
    pub kind: String,
    /// Ordered marker definitions.
    pub levels: Vec<Level>,
}
/// Counter and layout for one list level.
#[derive(Clone, Debug, Default)]
pub struct Level {
    /// Counter format.
    pub format: String,
    /// Literal marker or template with numbered substitutions.
    pub text: String,
    /// Separator following the marker.
    pub suffix: String,
    /// Marker typeface.
    pub font: String,
    /// Initial counter, one by default.
    pub start: Option<u32>,
    /// Left indent in twips.
    pub left: u32,
    /// Hanging indent in twips.
    pub hanging: u32,
    /// Marker tab position in twips.
    pub tab_pos: u32,
}
pub(crate) fn preset(kind: u8) -> Numbering {
    let mut levels = Vec::new();
    for i in 0..9 {
        let (fmt, text) = match kind {
            1 => ("bullet", "▪".into()),
            5 => ("bullet", "○".into()),
            7 if i == 0 => ("decimal", "%1.".into()),
            8 => (
                "decimal",
                (1..=i + 1).map(|k| format!("%{k}")).collect::<Vec<_>>().join("."),
            ),
            9 => (
                ["decimal", "lowerLetter", "lowerRoman"][i % 3],
                format!("%{}.", i + 1),
            ),
            _ => ("bullet", "•".into()),
        };
        let left = (i as u32 + 1) * 720;
        levels.push(Level {
            format: fmt.into(),
            text,
            left,
            hanging: 360,
            tab_pos: left,
            ..Level::default()
        });
    }
    Numbering {
        instances: 0,
        name: String::new(),
        kind: if kind >= 8 {
            "multilevel"
        } else {
            "hybridMultilevel"
        }
        .into(),
        levels,
    }
}
#[derive(Default)]
pub(crate) struct Lists {
    instances: Instances,
    names: Option<std::collections::HashMap<String, usize>>,
    pub defs: Vec<Numbering>,
    ids: [usize; 10],
}
impl Lists {
    pub fn resolve(&mut self, item: &ListItem) -> io::Result<usize> {
        let depth = usize::from(item.level);
        if depth >= 9 {
            return Err(invalid("invalid list depth"));
        }
        if !item.name.is_empty() {
            let index = self.names.get_or_insert_with(|| {
                self.defs
                    .iter()
                    .enumerate()
                    .map(|(i, d)| (d.name.clone(), i))
                    .collect()
            });
            let id = index
                .get(&item.name)
                .copied()
                .filter(|i| depth < self.defs[*i].levels.len())
                .map(|i| i + 1)
                .ok_or_else(|| invalid("undefined numbering level"))?;
            return Ok(self.instances.resolve(item.instance, id));
        }
        if !matches!(item.preset, 0 | 1 | 3 | 5 | 7 | 8 | 9) {
            return Err(invalid("invalid numbering preset"));
        }
        if self.ids[0] == 0 {
            self.defs.push(preset(3));
            self.ids[0] = self.defs.len();
        }
        let id = &mut self.ids[usize::from(item.preset)];
        if *id == 0 {
            self.defs.push(preset(item.preset));
            *id = self.defs.len();
        }
        Ok(*id)
    }
    pub fn xml(&self) -> io::Result<Vec<u8>> {
        let mut x = format!(r#"<w:numbering xmlns:w="{WORDNS}">"#);
        for (i, d) in self.defs.iter().enumerate() {
            if d.levels.is_empty()
                || d.levels.len() > 9
                || !matches!(d.kind.as_str(), "multilevel" | "singleLevel" | "hybridMultilevel")
            {
                return Err(invalid("invalid list definition"));
            }
            x.push_str(&format!(r#"<w:abstractNum w:abstractNumId="{}">"#, i + 1));
            prop(&mut x, "multiLevelType", Some(&d.kind))?;
            for (j, l) in d.levels.iter().enumerate() {
                x.push_str(&format!(r#"<w:lvl w:ilvl="{j}">"#));
                prop(&mut x, "start", Some(&l.start.unwrap_or(1).to_string()))?;
                prop(&mut x, "numFmt", Some(&l.format))?;
                prop(
                    &mut x,
                    "suff",
                    Some(if l.suffix.is_empty() { "tab" } else { &l.suffix }),
                )?;
                prop(&mut x, "lvlText", Some(&l.text))?;
                x.push_str(&format!(
                    r#"<w:pPr><w:tabs><w:tab w:val="num" w:pos="{}"/></w:tabs><w:ind w:left="{}""#,
                    l.tab_pos, l.left
                ));
                if l.hanging != 0 {
                    x.push_str(&format!(r#" w:hanging="{}""#, l.hanging));
                }
                x.push_str("/></w:pPr><w:rPr><w:rFonts");
                if !l.font.is_empty() {
                    x.push_str(" w:ascii=\"");
                    literal(&mut x, &l.font)?;
                    x.push('"');
                }
                x.push_str("/></w:rPr></w:lvl>");
                if x.len() > MAX {
                    return Err(invalid("numbering limit"));
                }
            }
            x.push_str("</w:abstractNum>");
        }
        for i in 1..=self.defs.len() {
            if self.defs[i - 1].instances > 0 && !self.instances.ids.contains_key(&(0, i)) {
                continue;
            }
            x.push_str(&format!(
                r#"<w:num w:numId="{i}"><w:abstractNumId w:val="{i}"/></w:num>"#
            ));
        }
        for (i, &id) in self.instances.defs.iter().enumerate() {
            let start = self.defs[id - 1].levels[0].start.unwrap_or(1);
            x.push_str(&format!(r#"<w:num w:numId="{}"><w:abstractNumId w:val="{id}"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="{start}"/></w:lvlOverride></w:num>"#,i+5000));
            if x.len() > MAX {
                return Err(invalid("numbering limit"));
            }
        }
        x.push_str("</w:numbering>");
        Ok(x.into_bytes())
    }
}

pub(crate) fn index(numbers: &[Numbering]) -> std::collections::HashMap<&str, usize> {
    numbers
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.name.is_empty())
        .map(|(i, n)| (n.name.as_str(), i))
        .collect()
}

impl crate::Document {
    pub(crate) fn check_numbering(&self) -> io::Result<()> {
        if self.numbering.len() > 4096 {
            return Err(crate::limits::limit("numbering", 4096));
        }
        Ok(())
    }
}

/// Assign stable output ids above the 4096 named styles and built-in presets.
#[derive(Default)]
pub(crate) struct Instances {
    ids: std::collections::HashMap<(usize, usize), usize>,
    pub defs: Vec<usize>,
}
impl Instances {
    pub fn resolve(&mut self, instance: usize, id: usize) -> usize {
        if instance == 0 {
            self.ids.insert((0, id), id);
            return id;
        }
        *self.ids.entry((instance, id)).or_insert_with(|| {
            self.defs.push(id);
            4999 + self.defs.len()
        })
    }
}
