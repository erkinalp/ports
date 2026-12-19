//! `hazop-marks.js` — a P&ID's HAZOP nodes as markers on a printed sheet (MarkupCraft 0.8 CH.14, the MarkupCraft half). No
//! DOM. The file is what CadCraft's P&ID add-on writes with Export › HAZOP node boxes: `cadcraft-hazop-markers` version 1,
//!   { format, version, sheet, unit: 'mm', note, nodes: [{ id, name, box: [x0, y0, x1, y1] (mm, y up), equipment, lines }] }.
//! Each node becomes a rectangle markup on the open sheet with the node's number and name, its equipment and lines in the
//! text, subject "HAZOP", status Open. A printed sheet is the drawing's mm × (72 / 25.4) PDF points, × scale when it was
//! printed at another scale. A node whose box falls outside the page is not drawn, and is counted.
//!
//!   markers_from_json(text) → { nodes, sheet, bad }
//!   hazop_markers(nodes, { sheet, view, scale, author, words }) → { fields, outside }

use crate::js::{num_to_string, slice16, to_js_string};
use serde_json::{Map, Value, json};

const MM: f64 = 72.0 / 25.4;

fn plain(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => num_to_string(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => to_js_string(x),
    }
}

/// `str(v, n)`: control characters to space, trimmed, cut to n.
fn str_of(v: Option<&Value>, n: usize) -> String {
    let s = plain(v);
    let replaced: String = s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).collect();
    slice16(replaced.trim(), n)
}

fn fin(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(x)) => x.as_f64().filter(|x| x.is_finite()),
        _ => None,
    }
}

fn truthy(v: Option<&Value>) -> bool {
    crate::js::truthy(v)
}

fn list_of(v: Option<&Value>) -> Vec<Value> {
    match v {
        Some(Value::Array(a)) => a.iter().take(60).map(|x| str_of(Some(x), 40)).filter(|s| !s.is_empty()).map(Value::from).collect(),
        _ => Vec::new(),
    }
}

/// `markersFromJson(text)`: the nodes, cleaned field by field; a wrong file → nodes [].
pub fn markers_from_json(text: &str) -> Value {
    let err = || json!({ "nodes": [], "sheet": "", "bad": 1 });
    let Ok(j) = serde_json::from_str::<Value>(text) else { return err() };
    let Some(o) = j.as_object() else { return err() };
    if o.get("format").and_then(Value::as_str) != Some("cadcraft-hazop-markers") || o.get("version").and_then(Value::as_f64) != Some(1.0) {
        return err();
    }
    let Some(list) = o.get("nodes").and_then(Value::as_array) else { return err() };
    let mut nodes: Vec<Value> = Vec::new();
    let mut bad = 0usize;
    for n in list.iter().take(500) {
        let Some(no) = n.as_object() else {
            bad = bad.saturating_add(1);
            continue;
        };
        let b = no.get("box").and_then(Value::as_array);
        let box_ok = b.filter(|b| b.len() == 4 && b.iter().all(|v| fin(Some(v)).is_some())).is_some_and(|b| {
            b[2].as_f64().unwrap_or(0.0) > b[0].as_f64().unwrap_or(0.0) && b[3].as_f64().unwrap_or(0.0) > b[1].as_f64().unwrap_or(0.0)
        });
        if !box_ok || str_of(no.get("name"), 80).is_empty() {
            bad = bad.saturating_add(1);
            continue;
        }
        let b: Vec<Value> = b.cloned().unwrap_or_default();
        let mut m = Map::new();
        m.insert("id".into(), Value::from(str_of(no.get("id"), 20)));
        m.insert("name".into(), Value::from(str_of(no.get("name"), 80)));
        m.insert("box".into(), Value::Array(b.iter().map(|v| Value::from(v.as_f64().unwrap_or(0.0))).collect()));
        m.insert("equipment".into(), Value::Array(list_of(no.get("equipment"))));
        m.insert("lines".into(), Value::Array(list_of(no.get("lines"))));
        nodes.push(Value::Object(m));
    }
    json!({ "nodes": nodes, "sheet": str_of(o.get("sheet"), 120), "bad": bad })
}

/// `hazopMarkers(nodes, { sheet, view, scale, author, words })`: the rectangle fields, and how many fell outside the page.
/// `words` = { node, equipment, lines, subject } (English by default).
#[allow(clippy::too_many_arguments)]
pub fn hazop_markers(
    nodes: &[Value],
    sheet: Option<&str>,
    view: Option<[f64; 4]>,
    scale: f64,
    author: &str,
    words: Option<&Value>,
) -> Value {
    let mut w: Vec<(&str, String)> =
        vec![("node", "HAZOP node".into()), ("equipment", "equipment".into()), ("lines", "lines".into()), ("subject", "HAZOP".into())];
    if let Some(wo) = words.and_then(Value::as_object) {
        for (k, v) in wo {
            if let Some(slot) = w.iter_mut().find(|(key, _)| key == k) {
                slot.1 = plain(Some(v));
            }
        }
    }
    let wv = |k: &str| -> String { w.iter().find(|(key, _)| *key == k).map(|(_, v)| v.clone()).unwrap_or_default() };
    let [vx0, vy0, vx1, vy1] = view.unwrap_or([0.0, 0.0, 612.0, 792.0]);
    let k = MM * if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let mut fields: Vec<Value> = Vec::new();
    let mut outside = 0usize;
    for n in nodes {
        let b = n.get("box").and_then(Value::as_array).cloned().unwrap_or_default();
        let g = |i: usize| b.get(i).and_then(Value::as_f64).unwrap_or(0.0);
        let r = [vx0 + g(0) * k, vy0 + g(1) * k, vx0 + g(2) * k, vy0 + g(3) * k];
        if r[2] < vx0 || r[0] > vx1 || r[3] < vy0 || r[1] > vy1 {
            outside = outside.saturating_add(1);
            continue;
        }
        let rect = [vx0.max(r[0]), vy0.max(r[1]), vx1.min(r[2]), vy1.min(r[3])];
        let id = n.get("id").and_then(Value::as_str).unwrap_or("");
        let name = n.get("name").and_then(Value::as_str).unwrap_or("");
        let eq: Vec<String> = n
            .get("equipment")
            .and_then(Value::as_array)
            .map(|l| l.iter().map(|x| plain(Some(x))).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        let ln: Vec<String> = n
            .get("lines")
            .and_then(Value::as_array)
            .map(|l| l.iter().map(|x| plain(Some(x))).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        let parts: Vec<String> = [
            format!("{}{}: {}", wv("node"), if id.is_empty() { String::new() } else { format!(" {id}") }, name),
            if eq.is_empty() { String::new() } else { format!("{} {}", wv("equipment"), eq.join(", ")) },
            if ln.is_empty() { String::new() } else { format!("{} {}", wv("lines"), ln.join(", ")) },
        ]
        .into_iter()
        .filter(|x| truthy(Some(&Value::String(x.clone()))))
        .collect();
        let mut m = Map::new();
        m.insert("sheet".into(), sheet.map_or(Value::Null, Value::from));
        m.insert("type".into(), Value::from("rect"));
        m.insert("rect".into(), json!(rect));
        m.insert("author".into(), Value::from(author));
        m.insert("text".into(), Value::from(parts.join(". ")));
        m.insert("subject".into(), Value::from(wv("subject")));
        m.insert("status".into(), Value::from("Open"));
        fields.push(Value::Object(m));
    }
    json!({ "fields": fields, "outside": outside })
}
