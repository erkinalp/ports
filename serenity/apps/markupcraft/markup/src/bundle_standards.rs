//! `bundle/standards.js` — the template standards a project bundle carries (layers, layer combinations, line types, pen
//! sets) turned into the plain shapes a drawing app loads (MarkupCraft 0.8 DF.12b). Input is a manifest already checked
//! by `readManifest()`; no DOM, no app imports.
//!
//!   standards_summary(manifest) → [{ key, n }] for the rows that are not empty
//!   layers_for(manifest, combination) → { layers: [{ name, on, locked, frozen }], notes: [{ code, name? }] }
//!   line_types_for(manifest) → { lineTypes: [{ name, description, pattern }], notes: [{ code, name }] }
//!   pen_sets_for(manifest) → [{ name, pens: [{ index, color, weight }] }]

use crate::js::truthy;
use serde_json::{Value, json};

fn standards(m: &Value) -> Option<&serde_json::Map<String, Value>> {
    m.get("standards").and_then(Value::as_object)
}

fn arr_of<'a>(v: Option<&'a Value>) -> &'a [Value] {
    v.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// The standards a bundle holds, counted: [{ key, n }] for the rows that are not empty.
pub fn standards_summary(manifest: &Value) -> Vec<Value> {
    let s = standards(manifest);
    let keys = ["layers", "layer_combinations", "pen_sets", "line_types", "fills", "surfaces", "composites", "materials"];
    let mut out: Vec<Value> = Vec::new();
    for key in keys {
        let n = s.map_or(0, |o| arr_of(o.get(key)).len());
        if n > 0 {
            out.push(json!({ "key": key, "n": n }));
        }
    }
    out
}

/// Layers for a drawing app. `combination` (a layer combination's name) applies that combination's hidden/locked flags on
/// top of the plain layer flags; an unknown name is noted and ignored. → { layers, notes }.
pub fn layers_for(manifest: &Value, combination: Option<&str>) -> Value {
    let s = standards(manifest);
    let mut notes: Vec<Value> = Vec::new();
    let combo = combination.and_then(|name| {
        s.map(|o| arr_of(o.get("layer_combinations")))
            .unwrap_or(&[])
            .iter()
            .find(|c| c.get("name").and_then(Value::as_str) == Some(name))
            .cloned()
    });
    if let Some(name) = combination
        && combo.is_none()
    {
        notes.push(json!({ "code": "combination", "name": name }));
    }
    let mut layers: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for l in s.map(|o| arr_of(o.get("layers"))).unwrap_or(&[]) {
        let Some(lo) = l.as_object() else { continue };
        let Some(name) = lo.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) else { continue };
        if seen.iter().any(|x| x == name) {
            continue;
        }
        seen.push(name.to_string());
        let c = combo
            .as_ref()
            .and_then(|c| c.get("layers"))
            .and_then(Value::as_object)
            .and_then(|ls| ls.get(name))
            .filter(|v| truthy(Some(v)) && v.is_object());
        let (hidden, locked) = match c {
            Some(c) => (truthy(c.get("hidden")), truthy(c.get("locked"))),
            None => (truthy(lo.get("hidden")), truthy(lo.get("locked"))),
        };
        layers.push(json!({ "name": name, "on": !hidden, "locked": locked, "frozen": false }));
    }
    json!({ "layers": layers, "notes": notes })
}

/// Line types as dash patterns in millimetres: `+dash, -gap, 0 = dot`. Solid types are left out silently; "symbol"
/// types and patterns of the wrong length are noted.
pub fn line_types_for(manifest: &Value) -> Value {
    let s = standards(manifest);
    let mut line_types: Vec<Value> = Vec::new();
    let mut notes: Vec<Value> = Vec::new();
    for t in s.map(|o| arr_of(o.get("line_types"))).unwrap_or(&[]) {
        let Some(to) = t.as_object() else { continue };
        let Some(name) = to.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) else { continue };
        match to.get("kind").and_then(Value::as_str) {
            Some("solid") => continue,
            Some("symbol") => {
                notes.push(json!({ "code": "symbol", "name": name }));
                continue;
            }
            _ => {}
        }
        let p: Vec<f64> = arr_of(to.get("pattern")).iter().filter_map(|v| v.as_f64().filter(|x| x.is_finite() && *x >= 0.0)).collect();
        if p.len() < 2 || p.len() > 64 {
            notes.push(json!({ "code": "nopattern", "name": name }));
            continue;
        }
        let pattern: Vec<f64> = p.iter().enumerate().map(|(i, v)| if i % 2 == 0 { *v } else { -*v }).collect();
        line_types.push(json!({ "name": name, "description": "", "pattern": pattern }));
    }
    json!({ "lineTypes": line_types, "notes": notes })
}

/// Pen sets as { name, pens: [{ index, color, weight (mm) }] }, trimmed to what the apps' plot styles take (index 1–255,
/// #rrggbb, 0–5 mm).
pub fn pen_sets_for(manifest: &Value) -> Vec<Value> {
    let s = standards(manifest);
    arr_of(s.and_then(|o| o.get("pen_sets")))
        .iter()
        .filter(|p| p.get("name").is_some_and(|n| n.is_string()))
        .map(|p| {
            let pens: Vec<Value> = arr_of(p.get("pens"))
                .iter()
                .filter(|x| x.get("index").and_then(Value::as_f64).is_some_and(|i| i.fract() == 0.0 && (1.0..=255.0).contains(&i)))
                .map(|x| {
                    let index = x.get("index").and_then(Value::as_f64).unwrap_or(0.0) as i64;
                    let color = x
                        .get("color")
                        .and_then(Value::as_str)
                        .filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit()))
                        .map(str::to_lowercase);
                    let weight = x.get("weight").and_then(Value::as_f64).filter(|w| w.is_finite() && (0.0..=5.0).contains(w));
                    let mut mo = serde_json::Map::new();
                    mo.insert("index".into(), json!(index));
                    mo.insert("color".into(), color.map_or(Value::Null, Value::from));
                    mo.insert("weight".into(), weight.map_or(Value::Null, Value::from));
                    Value::Object(mo)
                })
                .collect();
            json!({ "name": p.get("name").cloned().unwrap_or(Value::Null), "pens": pens })
        })
        .collect()
}
