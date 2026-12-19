//! `quantities/typedata.js` — the typed data a takeoff type carries: its masonry unit size, joint and waste; the mortar
//! joint and extra; and its rate (amount, currency, basis). The limits and the cleaning are the file's own; the rate's
//! quantity and texts are here so the prices and the quantity engines agree. (BK.40 / BK.42.)
//!
//!   RATE_BASES · MASONRY_BASES · ALL_BASES · BASIS_LABEL · LIMITS
//!   clean_type_data(input) → { data, errors }      untrusted → the cleaned data (null on errors) and the error codes
//!   rate_quantity(basis, net_area, length, count, units, mortar) → the quantity a rate multiplies (in the basis's unit)
//!   money(v) · rate_amount(rate, measured) → the amount to the cent (null without a valid rate)
//!   unit_text / mortar_text / rate_text / amount_text — the words for the panels

use crate::jv;
use crate::worksheet::js_to_fixed;
use serde_json::{Map, Value, json};

pub const RATE_BASES: [&str; 5] = ["m2", "ft2", "m", "ft", "each"];
pub const MASONRY_BASES: [&str; 3] = ["unit", "k", "m3"];
pub const ALL_BASES: [&str; 8] = ["m2", "ft2", "m", "ft", "each", "unit", "k", "m3"];
pub const LIMITS_NAME: usize = 100;
pub const LIMITS_SIZE: f64 = 5000.0;
pub const LIMITS_JOINT: f64 = 100.0;
pub const LIMITS_AMOUNT: f64 = 1e9;
pub const LIMITS_WASTE: f64 = 100.0;
pub const LIMITS_EXTRA: f64 = 300.0;
const FT: f64 = 304.8;

/// `BASIS_LABEL`: what each basis is called in the words.
pub fn basis_label(basis: &str) -> Option<&'static str> {
    match basis {
        "m2" => Some("m²"),
        "ft2" => Some("ft²"),
        "m" => Some("m"),
        "ft" => Some("ft"),
        "each" => Some("each"),
        "unit" => Some("unit"),
        "k" => Some("1000 units"),
        "m3" => Some("m³ mortar"),
        _ => None,
    }
}

pub fn basis_label_json() -> Value {
    let mut m = Map::new();
    for b in ALL_BASES {
        m.insert(b.to_string(), Value::from(basis_label(b).unwrap_or("")));
    }
    Value::Object(m)
}

fn text(v: Option<&Value>) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    };
    let r: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    r.trim().to_string()
}

fn blank(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty(),
        _ => false,
    }
}

fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// `cleanTypeData(input)` → { data, errors }: untrusted → the cleaned data (null when anything is wrong) and the codes
/// (format, unit, unit_name, unit_size, unit_waste, mortar, mortar_name, mortar_joint, mortar_extra, rate, rate_amount,
/// rate_currency, rate_basis).
pub fn clean_type_data(input: &Value) -> Value {
    let mut errors: Vec<String> = Vec::new();
    let mut data: Vec<(&str, Value)> = Vec::new();
    if input.is_null() {
        return json!({ "data": Value::Null, "errors": [] });
    }
    if !input.is_object() {
        return json!({ "data": Value::Null, "errors": ["format"] });
    }
    // unit
    if let Some(u) = input.get("unit").filter(|v| !v.is_null()) {
        if !u.is_object() {
            errors.push("unit".into());
        } else {
            let name = text(u.get("name"));
            let sizes = ["length", "height", "width"].map(|k| u.get(k).cloned());
            let any = !name.is_empty() || sizes.iter().any(|v| !blank(v.as_ref())) || !blank(u.get("waste"));
            if any {
                if name.is_empty() || name.chars().count() > LIMITS_NAME {
                    errors.push("unit_name".into());
                }
                let mut o = Map::new();
                o.insert("name".into(), Value::from(name));
                for (k, v) in ["length", "height", "width"].iter().zip(sizes.iter()) {
                    if blank(v.as_ref()) {
                        continue;
                    }
                    match finite(v.as_ref()) {
                        Some(x) if x > 0.0 && x <= LIMITS_SIZE => {
                            o.insert((*k).to_string(), Value::from(x));
                        }
                        _ => errors.push("unit_size".into()),
                    }
                }
                if !blank(u.get("waste")) {
                    match finite(u.get("waste")) {
                        Some(x) if (0.0..=LIMITS_WASTE).contains(&x) => {
                            o.insert("waste".into(), Value::from(x));
                        }
                        _ => errors.push("unit_waste".into()),
                    }
                }
                data.push(("unit", Value::Object(o)));
            }
        }
    }
    // mortar
    if let Some(m) = input.get("mortar").filter(|v| !v.is_null()) {
        if !m.is_object() {
            errors.push("mortar".into());
        } else {
            let name = text(m.get("name"));
            if !name.is_empty() || !blank(m.get("joint")) || !blank(m.get("extra")) {
                if name.is_empty() || name.chars().count() > LIMITS_NAME {
                    errors.push("mortar_name".into());
                }
                let mut o = Map::new();
                o.insert("name".into(), Value::from(name));
                if !blank(m.get("joint")) {
                    match finite(m.get("joint")) {
                        Some(x) if (0.0..=LIMITS_JOINT).contains(&x) => {
                            if x > 0.0 {
                                o.insert("joint".into(), Value::from(x));
                            }
                        }
                        _ => errors.push("mortar_joint".into()),
                    }
                }
                if !blank(m.get("extra")) {
                    match finite(m.get("extra")) {
                        Some(x) if (0.0..=LIMITS_EXTRA).contains(&x) => {
                            if x > 0.0 {
                                o.insert("extra".into(), Value::from(x));
                            }
                        }
                        _ => errors.push("mortar_extra".into()),
                    }
                }
                data.push(("mortar", Value::Object(o)));
            }
        }
    }
    // rate
    if let Some(r) = input.get("rate").filter(|v| !v.is_null()) {
        if !r.is_object() {
            errors.push("rate".into());
        } else if !blank(r.get("amount")) || !text(r.get("currency")).is_empty() {
            let currency = text(r.get("currency")).to_uppercase();
            let amount_ok = finite(r.get("amount")).is_some_and(|x| (0.0..=LIMITS_AMOUNT).contains(&x));
            if !amount_ok {
                errors.push("rate_amount".into());
            }
            if !(currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase())) {
                errors.push("rate_currency".into());
            }
            let basis = r.get("basis").cloned().unwrap_or(Value::Null);
            if !basis.as_str().is_some_and(|b| ALL_BASES.contains(&b)) {
                errors.push("rate_basis".into());
            }
            let mut o = Map::new();
            o.insert("amount".into(), r.get("amount").cloned().unwrap_or(Value::Null));
            o.insert("currency".into(), Value::from(currency));
            o.insert("basis".into(), basis);
            data.push(("rate", Value::Object(o)));
        }
    }
    let mut uniq: Vec<String> = Vec::new();
    for e in errors {
        if !uniq.contains(&e) {
            uniq.push(e);
        }
    }
    if !uniq.is_empty() {
        return json!({ "data": Value::Null, "errors": uniq });
    }
    if data.is_empty() {
        return json!({ "data": Value::Null, "errors": [] });
    }
    let mut dm = Map::new();
    for (k, v) in data {
        dm.insert(k.to_string(), v);
    }
    json!({ "data": Value::Object(dm), "errors": [] })
}

/// `rateQuantity(basis, measured)`: the quantity a rate multiplies, in the unit of its basis (measured in mm² / mm / count).
pub fn rate_quantity(basis: &str, net_area: f64, length: f64, count: f64, units: f64, mortar: f64) -> f64 {
    match basis {
        "unit" => units,
        "k" => units / 1000.0,
        "m3" => mortar / 1e9,
        "m2" => net_area / 1e6,
        "ft2" => net_area / (FT * FT),
        "m" => length / 1000.0,
        "ft" => length / FT,
        "each" => count,
        _ => 0.0,
    }
}

/// `money(v)`: to the cent (the EPSILON nudge so exact halves round the JS way).
pub fn money(v: f64) -> f64 {
    cc_m3d::js::round((v + f64::EPSILON * v.signum()) * 100.0) / 100.0
}

/// `rateAmount(rate, measured)`: rate × the measured quantity, to the cent; null without a valid rate.
pub fn rate_amount(rate: &Value, net_area: f64, length: f64, count: f64, units: f64, mortar: f64) -> Value {
    let Some(amount) = finite(rate.get("amount")) else {
        return Value::Null;
    };
    let Some(basis) = rate.get("basis").and_then(Value::as_str).filter(|b| ALL_BASES.contains(b)) else {
        return Value::Null;
    };
    if rate.is_null() {
        return Value::Null;
    }
    Value::from(money(amount * rate_quantity(basis, net_area, length, count, units, mortar)))
}

fn fix2(v: f64) -> String {
    js_to_fixed(cc_m3d::js::round(v * 100.0) / 100.0, 2)
}

fn default_len(mm: f64) -> String {
    format!("{} mm", jv::num_str(mm))
}

/// `unitText(data, fmtLen)`: "Brick, 215 mm x 65 mm x 102.5 mm" (the lengths above zero; the name alone without sizes).
pub fn unit_text(data: &Value, fmt_len: &dyn Fn(f64) -> String) -> String {
    let Some(u) = data.get("unit").filter(|v| jv::truthy(Some(v))) else {
        return String::new();
    };
    let name = text(u.get("name"));
    let parts: Vec<String> =
        ["length", "height", "width"].iter().filter_map(|k| u.get(*k).and_then(Value::as_f64).filter(|x| *x > 0.0)).map(fmt_len).collect();
    if parts.is_empty() { name } else { format!("{}, {}", name, parts.join(" x ")) }
}

/// The default `unitText`: the sizes as "<n> mm".
pub fn unit_text_default(data: &Value) -> String {
    unit_text(data, &default_len)
}

/// `mortarText(data, fmtLen)`: "Mortar, 10 mm" (the joint when above zero).
pub fn mortar_text(data: &Value, fmt_len: &dyn Fn(f64) -> String) -> String {
    let Some(m) = data.get("mortar").filter(|v| jv::truthy(Some(v))) else {
        return String::new();
    };
    let name = text(m.get("name"));
    match m.get("joint").and_then(Value::as_f64).filter(|x| *x > 0.0) {
        Some(j) => format!("{}, {}", name, fmt_len(j)),
        None => name,
    }
}

/// The default `mortarText`: the joint as "<n> mm".
pub fn mortar_text_default(data: &Value) -> String {
    mortar_text(data, &default_len)
}

/// `rateText(rate)`: "12.50 EUR / m²", or empty without a rate.
pub fn rate_text(rate: &Value) -> String {
    if !jv::truthy(Some(rate)) {
        return String::new();
    }
    let amount = rate.get("amount").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let currency = text(rate.get("currency"));
    let label = rate.get("basis").and_then(Value::as_str).and_then(basis_label).unwrap_or("");
    format!("{} {} / {}", fix2(amount), currency, label)
}

/// `amountText(amount, currency)`: "3.50 USD", or empty when there is no amount.
pub fn amount_text(amount: Option<f64>, currency: &str) -> String {
    match amount {
        Some(v) => format!("{} {}", fix2(v), currency),
        None => String::new(),
    }
}
