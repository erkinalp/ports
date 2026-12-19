//! `markupcraft.js`'s Settings › MarkupCraft model (`SET_DEFAULTS` and `cleanSettings`): the stored settings object
//! cleaned to the values the app accepts. The Settings dialog DOM is the UI's.

use serde_json::{Map, Value, json};

pub const SEL_DRAG: [&str; 3] = ["box", "ellipse", "lasso"];
pub const WEIGHTS: [(&str, f64); 3] = [("thin", 0.5), ("normal", 1.0), ("heavy", 1.5)];
pub const CONTRAST: [(&str, &str); 3] =
    [("normal", ""), ("stronger", "contrast(1.35) brightness(0.92)"), ("strongest", "contrast(1.8) brightness(0.8)")];
pub const DEFAULTS: [(&str, &str); 9] = [
    ("markColor", ""),
    ("weight", "normal"),
    ("pasteAt", "pointer"),
    ("selDrag", "box"),
    ("unit", "ft-in"),
    ("posUnit", "in"),
    ("contrast", "normal"),
    ("pageMode", "tabs"),
    ("arcMethod", "3P"),
];

fn hex_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}

/// `cleanSettings(v, {units, defaultUnit, arcMethods})`: starts from the defaults, keeps only values the app accepts.
/// `units` are the length unit ids offered; `fallback_unit` is the starred default when a stored unit is invalid.
pub fn clean_settings(v: Option<&Value>, units: &[String], fallback_unit: Option<&str>, arc_methods: &[&str]) -> Value {
    let src = v.and_then(Value::as_object);
    let mut out = Map::new();
    out.insert("styles".into(), src.and_then(|o| o.get("styles")).filter(|x| x.is_object()).cloned().unwrap_or_else(|| json!({})));
    out.insert(
        "stamp".into(),
        src.and_then(|o| o.get("stamp")).filter(|x| x.is_string()).cloned().unwrap_or_else(|| json!(crate::model::STAMPS[0])),
    );
    for (k, d) in DEFAULTS {
        out.insert(k.into(), json!(d));
    }
    let Some(o) = src else { return Value::Object(out) };
    if let Some(c) = o.get("markColor").and_then(Value::as_str).filter(|s| hex_color(s)) {
        let c = c.to_ascii_lowercase();
        out.insert("markColor".into(), json!(if c == "#d0021b" { String::new() } else { c }));
    }
    if let Some(w) = o.get("weight").and_then(Value::as_str).filter(|w| WEIGHTS.iter().any(|(k, _)| k == w)) {
        out.insert("weight".into(), json!(w));
    }
    if matches!(o.get("pasteAt").and_then(Value::as_str), Some("pointer" | "offset")) {
        out.insert("pasteAt".into(), o.get("pasteAt").cloned().unwrap_or(Value::Null));
    }
    if let Some(s) = o.get("selDrag").and_then(Value::as_str).filter(|s| SEL_DRAG.contains(s)) {
        out.insert("selDrag".into(), json!(s));
    }
    let unit = o.get("unit").and_then(Value::as_str).filter(|u| units.iter().any(|x| x == u));
    out.insert("unit".into(), json!(unit.or(fallback_unit).unwrap_or("ft-in")));
    if matches!(o.get("posUnit").and_then(Value::as_str), Some("in" | "mm")) {
        out.insert("posUnit".into(), o.get("posUnit").cloned().unwrap_or(Value::Null));
    }
    if let Some(c) = o.get("contrast").and_then(Value::as_str).filter(|c| CONTRAST.iter().any(|(k, _)| k == c)) {
        out.insert("contrast".into(), json!(c));
    }
    if matches!(o.get("pageMode").and_then(Value::as_str), Some("tabs" | "scroll")) {
        out.insert("pageMode".into(), o.get("pageMode").cloned().unwrap_or(Value::Null));
    }
    if let Some(m) = o.get("arcMethod").and_then(Value::as_str).filter(|m| arc_methods.contains(m)) {
        out.insert("arcMethod".into(), json!(m));
    }
    Value::Object(out)
}

/// `CONTRAST[settings.contrast]`'s CSS filter (the empty string for normal).
pub fn contrast_css(name: &str) -> &'static str {
    CONTRAST.iter().find(|(k, _)| *k == name).map_or("", |(_, v)| v)
}

/// `WEIGHTS[settings.weight]`, defaulting to 1.
pub fn weight_scale(name: &str) -> f64 {
    WEIGHTS.iter().find(|(k, _)| *k == name).map_or(1.0, |(_, v)| *v)
}

/// `useAccount`/the name box: control characters to spaces, trimmed, at most 80 characters (the JS `.slice(0,80)`).
pub fn clean_author_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).collect();
    crate::js::slice16(cleaned.trim(), 80).to_string()
}
