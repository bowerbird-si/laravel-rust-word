use crate::{parts::WORDNS, template::parse};
use std::io;
use std::ops::Range;

struct Fragment<'a> {
    run: Range<usize>,
    text: Range<usize>,
    value: &'a str,
}
fn boundaries(group: &[Fragment<'_>], cuts: &mut Vec<Range<usize>>) {
    if group.len() < 2 {
        return;
    }
    let text: String = group.iter().map(|f| f.value).collect();
    let mut at = 0;
    let mut i = 1;
    let mut boundary = group[0].value.len();
    while let Some(a) = text[at..].find("${") {
        let start = at + a;
        let Some(b) = text[start + 2..].find('}') else {
            break;
        };
        let end = start + 2 + b;
        at = end + 1;
        if text[start..end].contains(['\r', '\n']) {
            continue;
        }
        while i < group.len() && boundary <= end {
            if boundary > start {
                cuts.push(group[i - 1].text.end..group[i].text.start);
            }
            boundary += group[i].value.len();
            i += 1;
        }
    }
}
/// Join simple adjacent runs only, retaining the first fragment's character properties.
pub(crate) fn repair(data: &[u8]) -> io::Result<Option<Vec<u8>>> {
    if !data.contains(&b'$') {
        return Ok(None);
    }
    let doc = parse(data)?;
    let xml = doc.input_text();
    let mut cuts = Vec::new();
    for p in doc.descendants().filter(|n| n.has_tag_name((WORDNS, "p"))) {
        let mut group: Vec<Fragment<'_>> = Vec::new();
        for r in p.children().filter(|n| n.has_tag_name((WORDNS, "r"))) {
            let mut children = r
                .children()
                .filter(|n| n.is_element() && !n.has_tag_name((WORDNS, "rPr")));
            let Some(t) = children.next().filter(|n| n.has_tag_name((WORDNS, "t"))) else {
                continue;
            };
            if children.next().is_some() || t.children().count() != 1 {
                continue;
            }
            let Some(text) = t.first_child().filter(|c| c.is_text()) else {
                continue;
            };
            if let Some(last) = group.last()
                && !xml[last.run.end..r.range().start].trim().is_empty()
            {
                boundaries(&group, &mut cuts);
                group.clear();
            }
            group.push(Fragment {
                run: r.range(),
                text: text.range(),
                value: text.text().unwrap_or_default(),
            });
        }
        boundaries(&group, &mut cuts);
    }
    if cuts.is_empty() {
        return Ok(None);
    }
    cuts.sort_unstable_by_key(|r| r.start);
    let mut result = Vec::new();
    let mut cursor = 0;
    for cut in cuts {
        if cursor > cut.start {
            return Err(crate::docx::invalid("overlapping split macros"));
        }
        result.extend_from_slice(&data[cursor..cut.start]);
        cursor = cut.end;
    }
    result.extend_from_slice(&data[cursor..]);
    parse(&result)?;
    Ok(Some(result))
}
