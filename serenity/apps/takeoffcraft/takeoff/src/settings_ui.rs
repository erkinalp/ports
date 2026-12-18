//! `settings-ui.js`'s pure display choices: how lengths and temperatures read (TakeoffCraft's choice or Follow
//! Global), the unit a typed length field uses, the text and hint of that field, a length or an area for the screen in
//! the language's own units. The settings dialog and its storage are the UI's.

use crate::units::{self, M_PER_FT, SQM_PER_SQFT};

fn metric_or_ftin(m: Option<&str>) -> &'static str {
    match m {
        Some("m") => "m",
        Some("cm") => "cm",
        Some("mm") => "mm",
        _ => "ftin",
    }
}

/// `lenMode()`: TakeoffCraft's choice, or (Follow Global) the starred metric length; else feet-inches.
pub fn len_mode(len_show: &str, global_length: Option<&str>) -> &'static str {
    let m = if len_show == "follow" { global_length } else { Some(len_show) };
    metric_or_ftin(m)
}

/// `tempMode()`: TakeoffCraft's choice, or (Follow Global) the starred temperature; else °C when lengths show metric,
/// °F otherwise.
pub fn temp_mode(temp_show: &str, global_temp: Option<&str>, len_mode: &str) -> &'static str {
    let m = if temp_show == "follow" { global_temp } else { Some(temp_show) };
    match m {
        Some("degc") => "degc",
        Some("degf") => "degf",
        _ if len_mode != "ftin" => "degc",
        _ => "degf",
    }
}

/// `fieldUnit(lu)`: the display unit when it is metric, else the item's own (m for a metric item, ft otherwise).
pub fn field_unit(len_mode: &str, item_unit: &str) -> &'static str {
    match len_mode {
        "m" => "m",
        "cm" => "cm",
        "mm" => "mm",
        _ if item_unit == "m" => "m",
        _ => "ft",
    }
}

/// The number part of a typed length field: `toFixed(digits)` then `Number(...)`, so trailing zeros go.
fn metric_text(v: f64, digits: i32) -> String {
    let f = 10f64.powi(digits);
    crate::jv::num_str((v * f).round() / f)
}

/// `lenField(ft, u)`: the text of a length field in unit u (`ft` = feet-inches to the picked fraction; metric as plain
/// numbers, no thousands commas, so it parses back).
pub fn len_field(ft: f64, u: &str, denom: f64) -> String {
    if u == "ft" {
        return units::format_ft_in(ft, denom);
    }
    let (k, d) = match u {
        "m" => (1.0, 3),
        "cm" => (100.0, 1),
        _ => (1000.0, 0),
    };
    format!("{} {u}", metric_text(ft * M_PER_FT * k, d))
}

/// `lenHint(u, kind)` for a typed length field (kind: `height` | `thick` | `head` | `base`).
pub fn len_hint(u: &str, kind: &str) -> Option<&'static str> {
    match (u, kind) {
        ("ft", "height") => Some("9'-0\""),
        ("ft", "thick") => Some("0'-6\""),
        ("ft", "head") => Some("7'-0\""),
        ("ft", "base") => Some("0'-0\""),
        ("m", "height") => Some("3.0 m"),
        ("m", "thick") => Some("0.2 m"),
        ("m", "head") => Some("2.1 m"),
        ("m", "base") => Some("0 m"),
        ("cm", "height") => Some("300 cm"),
        ("cm", "thick") => Some("20 cm"),
        ("cm", "head") => Some("210 cm"),
        ("cm", "base") => Some("0 cm"),
        ("mm", "height") => Some("3000 mm"),
        ("mm", "thick") => Some("200 mm"),
        ("mm", "head") => Some("2100 mm"),
        ("mm", "base") => Some("0 mm"),
        _ => None,
    }
}

/// `ftIn(ft)`: a length for the screen — meters / cm / mm, or feet-inches to the picked fraction. Quantities are never
/// rounded.
pub fn ft_in(ft: f64, len_mode: &str, denom: f64) -> String {
    match len_mode {
        "ftin" => units::format_ft_in(ft, denom),
        "cm" if ft.is_finite() => format!("{} cm", units::fixed(ft * M_PER_FT * 100.0, 1)),
        "m" if ft.is_finite() => units::format_length(ft, "m", 2),
        "mm" if ft.is_finite() => units::format_length(ft, "mm", 2),
        m if ft.is_finite() => units::format_length(ft, m, 2),
        _ => String::new(),
    }
}

/// `areaShow(sqft, it)`: m² when lengths show metric or the item is priced in metric, else SF. Quantities are never
/// rounded.
pub fn area_show(sqft: f64, len_mode: &str, item_unit: Option<&str>) -> String {
    let metric = len_mode != "ftin" || item_unit.and_then(units::unit).is_some_and(|u| u.system == "metric");
    if metric { format!("{} m²", units::fixed(sqft * SQM_PER_SQFT, 2)) } else { format!("{} SF", units::fixed(sqft, 2)) }
}
