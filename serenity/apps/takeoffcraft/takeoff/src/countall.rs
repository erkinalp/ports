//! `countall.js` (the pure parts) — "Count everything" (TakeoffCraft 0.8 EG.67): the counts for a match level, what
//! accepting adds and the per-sheet links. The run itself (`runCountAll`, with rasterize / search callbacks and the
//! legend blanking) is the page's and the worker's.
//!
//!   decide(hits, th) → { kept, mixed, tally }   the kept finds at a threshold (a function of the entry or a number)
//!   without(kept, off)                          the kept finds without the ones a person turned off
//!   plan_items(entries, kept, existing, marks, near) → [{ entry, name, item, marks, already }]
//!   sheet_links(entryId, tally, order, titleOf) → [{ sheet, title, n }]
//! Open: `runCountAll` (the async run with rasterize/search/unit callbacks), `blank`, `renderScales`'s caller.

use serde_json::{Value, json};

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => crate::jv::to_string(Some(x)),
    }
}

/// `decide(hits, th)`: the finds at the threshold (`th(entry)` per symbol), mix-ups settled by `legend::keep_best`.
pub fn decide(hits: &[Value], th: &dyn Fn(&str) -> f64) -> Value {
    let filtered: Vec<Value> = hits.iter().filter(|h| num(h, "score") >= th(&text(h.get("entry")))).cloned().collect();
    let kb = crate::legend::keep_best(&filtered, th);
    let kept = kb.get("kept").and_then(Value::as_array).cloned().unwrap_or_default();
    let tal = crate::legend::tally(&kept);
    json!({ "kept": Value::Array(kept), "mixed": kb.get("mixed").cloned().unwrap_or_else(|| json!([])), "tally": tal })
}

/// `without(kept, off)`: the kept finds without those at the indices a person turned off.
pub fn without(kept: &[Value], off: &[usize]) -> Vec<Value> {
    kept.iter().enumerate().filter(|(i, _)| !off.contains(i)).map(|(_, h)| h.clone()).collect()
}

/// `planItems(entries, kept, existing, marks, near)`: what accepting adds — a symbol whose name is an existing COUNT
/// item goes onto it, else a new count item named after the symbol; a hand mark near a find on the same sheet is not
/// added twice.
pub fn plan_items(entries: &[Value], kept: &[Value], existing: &[Value], marks: &[Value], near: f64) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for e in entries {
        if e.get("on").is_some_and(|v| *v == Value::Bool(false)) || e.get("problem").is_some_and(|v| crate::jv::truthy(Some(v))) {
            continue;
        }
        let id = text(e.get("id"));
        let mine: Vec<&Value> = kept.iter().filter(|h| text(h.get("entry")) == id).collect();
        if mine.is_empty() {
            continue;
        }
        let name0 = text(e.get("name")).trim().to_string();
        let name = if name0.is_empty() { format!("Symbol {id}") } else { name0 };
        let it = existing
            .iter()
            .find(|x| x.get("type").and_then(Value::as_str) == Some("count") && text(x.get("name")).to_lowercase() == name.to_lowercase());
        let it_id = it.map(|x| text(x.get("id"))).unwrap_or_default();
        let it_name = it.map(|x| text(x.get("name"))).unwrap_or_else(|| name.clone());
        let have: Vec<&Value> = if it.is_some() {
            marks
                .iter()
                .filter(|m| text(m.get("item")) == it_id && m.get("pts").and_then(Value::as_array).is_some_and(|a| !a.is_empty()))
                .collect()
        } else {
            Vec::new()
        };
        let mut dup = 0.0f64;
        let mut list: Vec<Value> = Vec::new();
        for h in &mine {
            let (hx, hy, hw, hh) = (num(h, "x"), num(h, "y"), num(h, "w"), num(h, "h"));
            let hit = have.iter().any(|m| {
                if text(m.get("sheet")) != text(h.get("sheet")) {
                    return false;
                }
                let p = m.get("pts").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_array);
                let (px, py) = (
                    p.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(f64::NAN),
                    p.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(f64::NAN),
                );
                px >= hx - near && px <= hx + hw + near && py >= hy - near && py <= hy + hh + near
            });
            if hit {
                dup += 1.0;
                continue;
            }
            list.push(json!({ "sheet": h.get("sheet").cloned().unwrap_or(Value::Null), "pts": [h.get("center").cloned().unwrap_or(Value::Null)] }));
        }
        out.push(json!({
            "entry": e.get("id").cloned().unwrap_or(Value::Null),
            "name": if it.is_some() { it_name } else { name },
            "item": if it.is_some() { Value::from(it_id) } else { Value::Null },
            "marks": list,
            "already": dup,
        }));
    }
    out
}

/// `sheetLinks(entryId, tally, order, titleOf)`: a symbol's counts by sheet, in the order the sheets are open.
pub fn sheet_links(entry_id: &str, tal: &Value, order: &[String], title_of: &dyn Fn(&str) -> String) -> Vec<Value> {
    let by = tal.get("bySheet").and_then(|b| b.get(entry_id)).and_then(Value::as_object).cloned().unwrap_or_default();
    order
        .iter()
        .filter(|k| by.get(*k).is_some_and(|v| crate::jv::truthy(Some(v))))
        .map(|k| json!({ "sheet": k, "title": title_of(k), "n": by.get(k).cloned().unwrap_or(Value::Null) }))
        .collect()
}
