//! fastener-check.js — 0.14 MW.569: for a screw, the preload, the tightening torque and the thread a tapped hole needs.
//! Ported so far: the constants (`CLASSES`, `CONDITIONS`, `SHARE`, `PROOF_OF_YIELD`, `WRENCH`, `MIN_ENGAGE_D`, `SHEAR`,
//! `KSI`, `TAPS`), `defaultClass`, `seriesOfClass`, `classData`, `stressArea` and `cleanCheck`. `checkScrew` is open.

use crate::i18n::t;
use crate::jv;
use serde_json::Value;

pub const CLASSES_METRIC: [&str; 6] = ["4.6", "8.8", "10.9", "12.9", "A2-70", "A4-80"];
pub const CLASSES_INCH: [&str; 2] = ["sae5", "sae8"];
pub const CONDITIONS: [(&str, f64); 3] = [("dry", 0.20), ("oiled", 0.15), ("coated", 0.12)];
pub const SHARE_DEF: f64 = 0.75;
pub const SHARE_MIN: f64 = 0.5;
pub const SHARE_MAX: f64 = 0.9;
pub const PROOF_OF_YIELD: f64 = 0.9;
pub const WRENCH: f64 = 0.25;
pub const MIN_ENGAGE_D: f64 = 0.8;
pub const SHEAR: f64 = 0.6;
pub const KSI: f64 = 6.894757;
pub const TAPS: [&str; 3] = ["steel", "aluminium", "plastic"];

fn inch(cls: &str) -> Option<(f64, f64)> {
    match cls {
        "sae5" => Some((120.0, 85.0)),
        "sae8" => Some((150.0, 120.0)),
        _ => None,
    }
}

/// `defaultClass(series)`.
pub fn default_class(series: &str) -> &'static str {
    if series == "inch" { "sae5" } else { "8.8" }
}

/// `seriesOfClass(cls)`.
pub fn series_of_class(cls: &str) -> &'static str {
    if inch(cls).is_some() { "inch" } else { "metric" }
}

/// `classData(cls)`: `{ cls, series, tensile, yield, proof, proofRule }` (MPa), or null for an unknown class.
pub fn class_data(cls: &str) -> Value {
    if let Some((tensile, proof)) = inch(cls) {
        return jv::obj(vec![
            ("cls", cls.into()),
            ("series", "inch".into()),
            ("tensile", jv::num(tensile * KSI)),
            ("yield", Value::Null),
            ("proof", jv::num(proof * KSI)),
            ("proofRule", "published".into()),
        ]);
    }
    if CLASSES_METRIC.contains(&cls) {
        // /^([1-9]|1[0-2])\.([1-9])$/
        if let Some((a, b)) = cls.split_once('.')
            && !a.is_empty()
            && a.len() <= 2
            && a.bytes().all(|c| c.is_ascii_digit())
            && b.len() == 1
            && b.bytes().all(|c| c.is_ascii_digit())
        {
            let first = a.parse::<f64>().unwrap_or(0.0);
            let second = b.parse::<f64>().unwrap_or(0.0);
            if (1.0..=12.0).contains(&first) && (1.0..=9.0).contains(&second) {
                let tensile = first * 100.0;
                let y = tensile * second / 10.0;
                return jv::obj(vec![
                    ("cls", cls.into()),
                    ("series", "metric".into()),
                    ("tensile", jv::num(tensile)),
                    ("yield", jv::num(y)),
                    ("proof", jv::num(PROOF_OF_YIELD * y)),
                    ("proofRule", "yield".into()),
                ]);
            }
        }
        if let Some(rest) = cls.strip_prefix("A2-").or_else(|| cls.strip_prefix("A4-")) {
            if !rest.is_empty() && rest.bytes().all(|c| c.is_ascii_digit()) {
                if let Ok(n) = rest.parse::<f64>() {
                    return jv::obj(vec![
                        ("cls", cls.into()),
                        ("series", "metric".into()),
                        ("tensile", jv::num(n * 10.0)),
                        ("yield", Value::Null),
                        ("proof", Value::Null),
                        ("proofRule", "none".into()),
                    ]);
                }
            }
        }
    }
    Value::Null
}

/// `stressArea(d, P)`: As = π/4 (d − 0.9382 P)².
pub fn stress_area(d: f64, p: f64) -> f64 {
    std::f64::consts::PI / 4.0 * (d - 0.9382 * p).powi(2)
}

fn num(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    v.and_then(Value::as_f64).is_some_and(|x| x.is_finite() && x >= lo && x <= hi)
}

/// `cleanCheck(raw)`: what a file may carry for one screw — `{ cls?, cond?, share?, tap? }`, or null.
pub fn clean_check(raw: Option<&Value>) -> Value {
    let Some(raw) = raw.filter(|r| r.is_object()) else { return Value::Null };
    let mut out = jv::Obj::new();
    if let Some(cls) = raw.get("cls").and_then(Value::as_str)
        && !class_data(cls).is_null()
    {
        out.insert("cls".into(), cls.into());
    }
    if let Some(cond) = raw.get("cond").and_then(Value::as_str)
        && CONDITIONS.iter().any(|(k, _)| *k == cond)
    {
        out.insert("cond".into(), cond.into());
    }
    if num(raw.get("share"), SHARE_MIN, SHARE_MAX) {
        out.insert("share".into(), raw.get("share").cloned().unwrap_or(Value::Null));
    }
    if let Some(tap) = raw.get("tap").and_then(Value::as_str)
        && TAPS.contains(&tap)
    {
        out.insert("tap".into(), tap.into());
    }
    let _ = t("fcheck.note.size", &[]);
    if out.is_empty() { Value::Null } else { Value::Object(out) }
}
