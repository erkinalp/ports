//! rail-standard.js (0.8 CV.1): which railway standard a CivilCraft rail setup cites. No number from any standard is
//! built in — the limits in `rail` stay placeholders the person sets, and this names the documents a European project
//! cites so a report can say what the numbers are placeholders for. Clause numbers are never guessed.

use crate::js::{slice16_range, truthy};
use serde_json::{Map, Value, json};

/// `CITE_KEYS`: the limits that take a clause.
pub const CITE_KEYS: [&str; 12] = [
    "cant", "deficiency", "excess", "gradient", "rate", "turnout", "gauge", "grade", "vertical", "radius", "element", "defrate",
];

/// `STANDARDS`: `{ none, eu }` → `{ id, docs: [{ key, ref, title, for }] }` (document names only).
pub fn standards() -> Value {
    json!({
        "none": { "id": "none", "docs": [] },
        "eu": {
            "id": "eu",
            "docs": [
                { "key": "alignment", "ref": "EN 13803", "title": "Railway applications — Track — Track alignment design parameters — Track gauges 1435 mm and wider",
                  "for": ["cant", "deficiency", "excess", "gradient", "rate", "grade", "vertical", "radius", "element", "defrate"] },
                { "key": "switches", "ref": "EN 13232", "title": "Railway applications — Track — Switches and crossings for Vignole rails", "for": ["turnout"] },
                { "key": "gauges", "ref": "EN 15273", "title": "Railway applications — Gauges", "for": ["gauge"] },
                { "key": "geometry", "ref": "EN 13848", "title": "Railway applications — Track — Track geometry quality", "for": [] }
            ]
        }
    })
}

/// `cleanStd(v)` → `'none' | 'eu'`.
pub fn clean_std(v: Option<&Value>) -> &'static str {
    match v {
        Some(Value::String(s)) if s == "eu" => "eu",
        _ => "none",
    }
}

/// `cleanCites(o)`: `{ key: text ≤ 120 }` for the string clauses that are not blank (untrusted object), else `{}`.
pub fn clean_cites(o: Option<&Value>) -> Value {
    let mut out = Map::new();
    if let Some(Value::Object(m)) = o.filter(|v| v.is_object() || v.is_array()) {
        for k in CITE_KEYS {
            if let Some(Value::String(s)) = m.get(k) {
                let t = s.trim();
                if !t.is_empty() {
                    out.insert(k.to_string(), Value::String(slice16_range(t, 0, Some(120))));
                }
            }
        }
    }
    Value::Object(out)
}

/// `citeOf(rail, key)` → `{ std, clause, placeholder: true }`.
pub fn cite_of(rail: Option<&Value>, key: &str) -> Value {
    let std = clean_std(rail.and_then(|r| r.get("std")));
    let clause = rail
        .and_then(|r| r.get("cites"))
        .and_then(|c| c.get(key))
        .filter(|v| truthy(Some(v)))
        .cloned()
        .unwrap_or_else(|| json!(""));
    json!({ "std": std, "clause": clause, "placeholder": true })
}
