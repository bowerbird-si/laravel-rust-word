use std::{borrow::Cow, fmt::Write};
/// Convert a legacy Drawing measurement. Use convert for ordinary document dimensions.
pub fn drawing(method: &str, value: f64) -> Option<f64> {
    let name = match method {
        "pixelsToPoints" => return Some(value * 0.67777777),
        "pointsToPixels" => return Some(value * 1.333333333),
        "centimetersToTwips" => return Some(value * 566.928),
        "twipsToCentimeters" => return Some(value / 566.928),
        "twipsToPixels" => return Some((value / 15.873984).round()),
        "pixelsToEmu" => "pixelToEmu",
        "emuToPixels" => "emuToPixel",
        "pointsToCentimeters" => "pointToCm",
        "pixelsToCentimeters" => "pixelToCm",
        "centimetersToPixels" => "cmToPixel",
        "degreesToAngle" => "degreeToAngle",
        "angleToDegrees" => "angleToDegree",
        "inchesToTwips" => "inchToTwip",
        "twipsToInches" => "twipToInch",
        _ => return None,
    };
    crate::convert(name, &value.to_string())
}
/// Interpret valid UTF-8 directly, falling back to Latin-1.
pub fn utf8(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(s) => Cow::Borrowed(s),
        Err(_) => Cow::Owned(bytes.iter().map(|b| char::from(*b)).collect()),
    }
}
/// Encode or decode OOXML markers for the legacy control range.
pub fn control_escapes(text: &str, decode: bool) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if decode
            && c == '_'
            && let Some(s) = chars.as_str().get(..6)
            && s.starts_with('x')
            && s.ends_with('_')
            && let Ok(n) = u8::from_str_radix(&s[1..5], 16)
            && n < 20
            && !matches!(n, 9 | 10 | 13)
        {
            out.push(n.into());
            chars = chars.as_str()[6..].chars();
            continue;
        }
        if !decode && (c as u32) < 20 && !matches!(c, '\t' | '\r' | '\n') {
            let _ = write!(out, "_x{:04X}_", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}
/// Emit non-ASCII characters in the legacy helper's scalar notation.
pub fn unicode_controls(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let _ = write!(out, "\\uc0{{\\u{}}}", c as u32);
        }
    }
    out
}
/// Format a finite decimal value with ties rounded away from zero.
pub fn decimal(value: f64, places: u8) -> Option<String> {
    if places > 15 {
        return None;
    }
    let scale = 10f64.powi(i32::from(places));
    let n = (value * scale).round() / scale;
    n.is_finite().then(|| format!("{n:.*}", usize::from(places)))
}
