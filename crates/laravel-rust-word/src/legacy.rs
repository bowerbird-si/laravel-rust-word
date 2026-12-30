use crate::{Document, Font, docx::invalid};
use std::io::{self, Cursor, Read};
fn bytes(b: &[u8], start: usize, len: usize) -> io::Result<&[u8]> {
    b.get(start..)
        .and_then(|v| v.get(..len))
        .ok_or_else(|| invalid("invalid Word stream range"))
}
fn short(b: &[u8], o: usize) -> io::Result<u16> {
    let v = bytes(b, o, 2)?;
    Ok(u16::from_le_bytes([v[0], v[1]]))
}
fn long(b: &[u8], o: usize) -> io::Result<usize> {
    let v = bytes(b, o, 4)?;
    Ok(u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as usize)
}
fn table_range<'a>(word: &[u8], table: &'a [u8], o: usize) -> io::Result<&'a [u8]> {
    bytes(table, long(word, o)?, long(word, o + 4)?)
}
fn bold_ranges(word: &[u8], table: &[u8]) -> io::Result<Vec<(usize, usize)>> {
    let bte = table_range(word, table, 250)?;
    if bte.is_empty() {
        return Ok(vec![]);
    }
    if bte.len() % 8 != 4 {
        return Err(invalid("invalid character table"));
    }
    let count = bte.len() / 8;
    if count > word.len() / 512 {
        return Err(invalid("too many format pages"));
    }
    let mut ranges = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for i in 0..count {
        let page = long(bte, 4 * (count + 1 + i))? & 0x3fffff;
        if !seen.insert(page) {
            return Err(invalid("duplicate format page"));
        }
        let fkp = bytes(word, page * 512, 512)?;
        let n = fkp[511] as usize;
        if 5 * n + 4 > 511 {
            return Err(invalid("format run count"));
        }
        for j in 0..n {
            let a = long(fkp, j * 4)?;
            let b = long(fkp, j * 4 + 4)?;
            let pos = usize::from(fkp[4 * (n + 1) + j]) * 2;
            if pos == 0 {
                continue;
            }
            let props = bytes(fkp, pos + 1, usize::from(fkp[pos]))?;
            let mut k = 0;
            while k < props.len() {
                let op = short(props, k)?;
                k += 2;
                let size = match op >> 13 {
                    0 | 1 => 1,
                    2 | 4 | 5 => 2,
                    3 => 4,
                    6 => 1 + usize::from(bytes(props, k, 1)?[0]),
                    _ => 3,
                };
                let arg = bytes(props, k, size)?;
                if op == 0x0835 && arg[0] == 1 {
                    if a > b || b > word.len() || ranges.len() >= 1_000_000 {
                        return Err(invalid("format range"));
                    }
                    ranges.push((a, b))
                }
                k += size
            }
        }
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|p| p[0].1 > p[1].0) {
        return Err(invalid("overlapping format ranges"));
    }
    Ok(ranges)
}
impl Document {
    /// Import the main story from a Word 97 compound document, e.g. `Document::from_doc(bytes)?`.
    pub fn from_doc(data: &[u8]) -> io::Result<Self> {
        Self::from_doc_with_limits(data, Default::default())
    }
    /// Import Word 97 using caller-selected limits.
    pub fn from_doc_with_limits(data: &[u8], limits: crate::PackageLimits) -> io::Result<Self> {
        let mut budget = crate::limits::Budget::new(limits);
        if data.len() > budget.limits.input_bytes {
            return Err(crate::limits::limit("input bytes", budget.limits.input_bytes));
        }
        // Bound sector counts in the MS-CFB header before opening any stream.
        let sector_size = match (short(data, 26)?, short(data, 30)?) {
            (3, 9) => 512,
            (4, 12) => 4096,
            _ => return Err(invalid("invalid sector size")),
        };
        if short(data, 28)? != 0xfffe || short(data, 32)? != 6 || data.len() < sector_size {
            return Err(invalid("invalid compound header"));
        }
        let data = &data[..data.len() / sector_size * sector_size];
        let sectors = data.len() / sector_size - 1;
        for offset in [40, 44, 64, 72] {
            if long(data, offset)? > sectors {
                return Err(invalid("invalid sector count"));
            }
        }
        // Some producers leave garbage in unused FAT slots. Only normalize
        // slots beyond the physical file in a directly indexed, final FAT.
        let mut data = std::borrow::Cow::Borrowed(data);
        let per = sector_size / 4;
        let count = long(&data, 44)?;
        if count > 0 && count <= 109 && count == sectors.div_ceil(per) && !sectors.is_multiple_of(per) {
            let id = long(&data, 76 + 4 * (count - 1))?;
            if id < sectors {
                let start = (id + 1) * sector_size;
                let spare = start + (sectors % per) * 4..start + sector_size;
                if data[spare.clone()].iter().any(|b| *b != 255) {
                    data.to_mut()[spare].fill(255);
                }
            }
        }
        let mut file = cfb::CompoundFile::open(Cursor::new(data.as_ref()))?;
        let mut stream = |name: &str| -> io::Result<Vec<u8>> {
            let f = file.open_stream(name)?;
            if f.len() > data.len() as u64 {
                return Err(invalid("DOC stream length"));
            }
            let mut b = Vec::new();
            f.take(data.len() as u64 + 1).read_to_end(&mut b)?;
            Ok(b)
        };
        let word = stream("WordDocument")?;
        if short(&word, 0)? == 0xa5dc || short(&word, 2)? < 0xc1 {
            return Err(invalid("Word 6/95 is unsupported"));
        }
        if short(&word, 0)? != 0xa5ec {
            return Err(invalid("expected Word 97"));
        }
        let flags = short(&word, 10)?;
        if flags & 0x8100 != 0 {
            return Err(invalid("encrypted document"));
        }
        let table = stream(if flags & 0x200 == 0 { "0Table" } else { "1Table" })?;
        let end = long(&word, 76)?;
        if end > word.len() {
            return Err(invalid("DOC text length"));
        }
        let bold = bold_ranges(&word, &table)?;
        let mut clx = table_range(&word, &table, 418)?;
        while clx.first() == Some(&1) {
            let len = usize::from(short(clx, 1)?);
            clx = clx.get(3 + len..).ok_or_else(|| invalid("short property run"))?
        }
        if clx.first() != Some(&2) {
            return Err(invalid("missing piece table"));
        }
        let pieces = bytes(clx, 5, long(clx, 1)?)?;
        let n = pieces.len() / 12;
        if pieces.len() % 12 != 4 || n > 1_000_000 || long(pieces, 0)? != 0 || long(pieces, n * 4)? < end {
            return Err(invalid("invalid piece table"));
        }
        let mut d = Document::default();
        let s = d.section();
        let mut line = Vec::new();
        let mut weight = false;
        let mut fields = Vec::new();
        let mut hidden = 0usize;

        for i in 0..n {
            let a = long(pieces, i * 4)?;
            let b = long(pieces, i * 4 + 4)?.min(end);
            if a >= end {
                break;
            }
            if b <= a {
                return Err(invalid("piece order"));
            }
            let fc = long(pieces, 4 * (n + 1) + 8 * i + 2)?;
            let compressed = fc & 0x40000000 != 0;
            let width = if compressed { 1 } else { 2 };
            let offset = if compressed { (fc & 0x3fffffff) / 2 } else { fc };
            let raw = bytes(&word, offset, (b - a) * width)?;
            for (j, chunk) in raw.chunks_exact(width).enumerate() {
                let pos = offset + j * width;
                let unit = if compressed {
                    let (text, _) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(chunk);
                    text.encode_utf16().next().unwrap_or(0xfffd)
                } else {
                    short(chunk, 0)?
                };
                if i == 0 && j == 0 {
                    budget.charge(1, 0)?;
                    s.paragraph();
                }
                // MS-DOC 2.4.1. Field instructions may cross pieces or contain fields.
                let unit = match unit {
                    19 => {
                        fields.push(true);
                        hidden += 1;
                        continue;
                    }
                    20 | 21 => {
                        if let Some(instruction) = fields.last_mut() {
                            if *instruction {
                                hidden -= 1;
                                *instruction = false;
                            }
                            if unit == 21 {
                                fields.pop();
                            }
                        }
                        continue;
                    }
                    7 | 14 => 13,
                    30 => 0x2011,
                    31 => 0xad,
                    _ => unit,
                };
                if hidden != 0 {
                    continue;
                }
                let is_bold = bold
                    .get(bold.partition_point(|r| r.1 <= pos))
                    .is_some_and(|r| r.0 <= pos);

                if matches!(unit, 11..=13) || is_bold != weight {
                    if !line.is_empty() {
                        let text = crate::reader::clean_text(String::from_utf16_lossy(&line));
                        budget.charge(1, text.len())?;
                        let p = s.paragraphs.last_mut().ok_or_else(|| invalid("paragraph"))?;
                        p.push(
                            &text,
                            Font {
                                bold: weight.then_some(true),
                                ..Font::default()
                            },
                        );
                        line.clear();
                    }
                    weight = is_bold;
                    if unit == 11 {
                        budget.charge(1, 0)?;
                        s.paragraphs
                            .last_mut()
                            .ok_or_else(|| invalid("paragraph"))?
                            .line_break();

                        continue;
                    }
                    if unit == 12 {
                        budget.charge(1, 0)?;
                        s.page_break();
                    }
                    if unit == 13 || unit == 12 {
                        if a + j + 1 < end {
                            budget.charge(1, 0)?;
                            s.paragraph();
                        }
                        continue;
                    }
                }

                line.push(unit)
            }
        }
        if !line.is_empty() {
            let text = crate::reader::clean_text(String::from_utf16_lossy(&line));
            budget.charge(1, text.len())?;
            s.paragraphs.last_mut().ok_or_else(|| invalid("paragraph"))?.push(
                &text,
                Font {
                    bold: weight.then_some(true),
                    ..Font::default()
                },
            );
        }
        Ok(d)
    }
}
