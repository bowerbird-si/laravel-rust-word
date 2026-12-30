fn scale(unit: &str) -> Option<f64> {
    Some(match unit {
        "cm" => 2.54,
        "mm" => 25.4,
        "inch" | "in" => 1.,
        "pixel" | "px" => 96.,
        "point" | "pt" => 72.,
        "pica" | "pc" => 6.,
        "twip" => 1440.,
        "emu" => 914400.,
        _ => return None,
    })
}
/// Converter length and angle methods, e.g. `convert("inchToTwip","1")`.
pub fn convert(method: &str, value: &str) -> Option<f64> {
    let (from, to) = method.split_once("To")?;
    let to = to.to_ascii_lowercase();
    let result = if from == "css" {
        if value == "0" {
            return scale(&to).map(|_| 0.);
        }
        let s = value.strip_prefix(['+', '-']).unwrap_or(value);
        let (n, u) = s.split_at_checked(s.len().saturating_sub(2)).unwrap_or(("", ""));
        if !matches!(u, "px" | "pt" | "pc" | "mm" | "cm" | "in")
            || !n.starts_with(|c: char| c.is_ascii_digit())
            || n.matches('.').count() > 1
            || n.ends_with('.')
            || !n.bytes().all(|c| c.is_ascii_digit() || c == b'.')
        {
            return if to == "point" {
                None
            } else {
                scale(&to).map(|_| 0.)
            };
        }
        n.parse::<f64>().ok()? / scale(u)? * scale(&to)?
    } else {
        let n = value.parse::<f64>().ok()?;
        match (from, to.as_str()) {
            ("angle", "degree") => (n / 60000.).round(),
            ("degree", "angle") => (n * 60000.).round(),
            _ => n / scale(from)? * scale(&to)?,
        }
    };
    result
        .is_finite()
        .then_some(if to == "emu" || from == "emu" && to == "pixel" {
            result.round()
        } else {
            result
        })
}
/// Resolve a Word highlight name, e.g. `colour("green")`.
pub fn colour(name: &str) -> &str {
    match name {
        "black" => "000000",
        "blue" => "0000FF",
        "cyan" => "00FFFF",
        "green" => "90EE90",
        "magenta" => "FF00FF",
        "red" => "FF0000",
        "yellow" => "FFFF00",
        "white" => "FFFFFF",
        "darkBlue" => "00008B",
        "darkCyan" => "008B8B",
        "darkGreen" => "006400",
        "darkMagenta" => "8B008B",
        "darkRed" => "8B0000",
        "darkYellow" => "8B8B00",
        "darkGray" => "A9A9A9",
        "lightGray" => "D3D3D3",
        _ => name,
    }
}
/// Converter HTML colour, e.g. `html_rgb("#abc")`.
pub fn html_rgb(input: &str) -> Option<[u8; 3]> {
    let s = input.strip_prefix('#').unwrap_or_else(|| colour(input));
    if !matches!(s.len(), 3 | 6) {
        return None;
    }
    let mut rgb = [0; 3];
    for (channel, pair) in rgb.iter_mut().zip(s.as_bytes().chunks_exact(s.len() / 3)) {
        *channel = std::str::from_utf8(pair)
            .ok()
            .and_then(|v| u8::from_str_radix(v, 16).ok())
            .unwrap_or_default()
            * if s.len() == 3 { 17 } else { 1 };
    }
    Some(rgb)
}
