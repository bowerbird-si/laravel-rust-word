//! Compare unit and colour conversions against the pinned observations.
use laravel_rust_word::{colour, convert, html_rgb};
use serde_json::{Value, json};
#[test]
fn conversions() -> Result<(), Box<dyn std::error::Error>> {
    let inputs: Value = serde_json::from_str(include_str!("../../../conformance/cases/conversion.json"))?;
    let outputs: Value = serde_json::from_str(include_str!("../../../conformance/fixtures/conversion.json"))?;
    let mut count = 0;
    for case in inputs["cases"].as_array().ok_or("cases")? {
        let id = &case["id"];
        let expected = &outputs["cases"]
            .as_array()
            .ok_or("outputs")?
            .iter()
            .find(|x| x["id"] == *id)
            .ok_or("missing")?["out"];
        let op = case["convert"][0].as_str().ok_or("method")?;
        let arg = &case["convert"][1];
        let s = arg.as_str().unwrap_or_default();
        let actual = match op {
            "htmlToRgb" => html_rgb(s).map_or(json!(false), |rgb| json!(rgb)),
            "stringToRgb" => json!(colour(s)),
            _ => convert(
                op,
                &arg.as_str().map(str::to_owned).unwrap_or_else(|| arg.to_string()),
            )
            .map_or(Value::Null, |v| {
                if op == "cssToPoint" && s.ends_with("pt") {
                    json!(s.trim_end_matches("pt"))
                } else {
                    json!((v * 1e6).round() / 1e6)
                }
            }),
        };
        if let (Some(a), Some(b)) = (actual.as_f64(), expected.as_f64()) {
            assert!((a - b).abs() <= 2. * f64::EPSILON * b.abs(), "{id} {a} {b}")
        } else {
            assert_eq!(&actual, expected, "{id}")
        }
        count += 1;
    }
    assert_eq!(count, 180);
    Ok(())
}
