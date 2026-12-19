//! `countall.js` (the pure parts) — "Count everything" (TakeoffCraft 0.8 EG.67): the counts for a match level, what
//! accepting adds and the per-sheet links. The run itself (`runCountAll`, with rasterize / search callbacks and the
//! legend blanking) is the page's and the worker's.
//!
//!   decide(hits, th) → { kept, mixed, tally }   the kept finds at a threshold (a function of the entry or a number)
//!   without(kept, off)                          the kept finds without the ones a person turned off
//!   plan_items(entries, kept, existing, marks, near) → [{ entry, name, item, marks, already }]
//!   sheet_links(entryId, tally, order, titleOf) → [{ sheet, title, n }]
//! Open: `runCountAll` (the async run with rasterize/search/unit callbacks), `blank`, `renderScales`'s caller.

use crate::legend::distinct_turns;
use crate::matchbox::Raster;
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

// ---- the run over the plan set ----

pub const FLOOR: f64 = 0.5;
pub const MAX_PIXELS: f64 = 40e6;

/// Blank the legend's own box on its sheet (its symbols are the templates, not finds); a little paper around it too.
pub fn blank(img: &mut Raster, box_: &Value, pad: f64) {
    let x0 = (box_.get("x").and_then(Value::as_f64).unwrap_or(0.0) - pad).floor().max(0.0) as usize;
    let y0 = (box_.get("y").and_then(Value::as_f64).unwrap_or(0.0) - pad).floor().max(0.0) as usize;
    let x1 = (box_.get("x").and_then(Value::as_f64).unwrap_or(0.0) + box_.get("w").and_then(Value::as_f64).unwrap_or(0.0) + pad)
        .ceil()
        .min(img.w as f64) as usize;
    let y1 = (box_.get("y").and_then(Value::as_f64).unwrap_or(0.0) + box_.get("h").and_then(Value::as_f64).unwrap_or(0.0) + pad)
        .ceil()
        .min(img.h as f64) as usize;
    for y in y0..y1 {
        for x in x0..x1 {
            if let Some(v) = img.data.get_mut(y * img.w + x) {
                *v = 0.0;
            }
        }
    }
}

fn raster_of(v: &Value) -> Raster {
    let w = v.get("w").and_then(Value::as_u64).unwrap_or(0) as usize;
    let h = v.get("h").and_then(Value::as_u64).unwrap_or(0) as usize;
    let data: Vec<f64> =
        v.get("data").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
    Raster { w, h, data }
}

/// The callback bundle of `runCountAll` (the async `Promise.race` parallel pool becomes a sequential loop here; the
/// callers' rasterize/search are synchronous in this port).
pub struct CountAll<'a> {
    pub sheets: &'a [Value],
    pub entries: &'a [Value],
    pub w: f64,
    pub legend: Option<&'a Value>,
    pub ft_of: &'a dyn Fn(&str) -> Option<f64>,
    pub rasterize: &'a dyn Fn(&Value, f64) -> Raster,
    pub unit: &'a dyn Fn(&Value, f64, f64, f64) -> (f64, f64),
    pub search: &'a dyn Fn(&Raster, &[Value]) -> Value,
    pub on_progress: &'a dyn Fn(f64, &str),
    pub stop: &'a dyn Fn() -> bool,
    pub any_angle: bool,
    pub now_ms: &'a dyn Fn() -> f64,
    pub parallel: usize,
}

/// `runCountAll(...)`: every symbol of `entries` on every sheet → `{ hits, skipped, searched, ms, stopped }`.
pub fn run_count_all(c: &CountAll<'_>) -> Value {
    let t0 = (c.now_ms)();
    let use_: Vec<&Value> = c
        .entries
        .iter()
        .filter(|e| {
            !e.get("on").is_some_and(|v| matches!(v, Value::Bool(false))) && !e.get("problem").is_some_and(|v| crate::jv::truthy(Some(v)))
        })
        .collect();
    let jobs: Vec<Value> = use_
        .iter()
        .map(|e| {
            let tpl = e.get("tpl").cloned().unwrap_or(Value::Null);
            let turns = match e.get("turns").and_then(Value::as_array) {
                Some(t) => Value::Array(t.clone()),
                None => json!(distinct_turns(&raster_of(&tpl), c.any_angle)),
            };
            json!({"key": e.get("id").cloned().unwrap_or(Value::Null), "tpl": tpl, "floor": FLOOR, "turns": turns})
        })
        .collect::<Vec<_>>();
    let src_ft = c.legend.and_then(|l| l.get("key")).map(|k| (c.ft_of)(&crate::jv::to_string(Some(k)))).unwrap_or(None);
    let mut hits: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    let mut done = 0usize;
    let mut searched = 0usize;
    let _ = c.parallel;
    'outer: for sh in c.sheets {
        if (c.stop)() {
            break;
        }
        let key = sh.get("key").map(|v| crate::jv::to_string(Some(v))).unwrap_or_default();
        let tgt_ft = (c.ft_of)(&key);
        for wt in crate::legend::render_scales(c.w, src_ft.unwrap_or(0.0), tgt_ft.unwrap_or(0.0)) {
            if num(sh, "width") * num(sh, "height") * wt * wt > MAX_PIXELS {
                skipped.push(json!({"key": key, "why": "large"}));
                continue;
            }
            let mut img = (c.rasterize)(sh, wt);
            if (c.stop)() {
                break 'outer;
            }
            if let Some(lg) = c.legend {
                let lk = lg.get("key").map(|v| crate::jv::to_string(Some(v))).unwrap_or_default();
                if lk == key && wt == c.w {
                    if let Some(b) = lg.get("box") {
                        blank(&mut img, b, 3.0);
                    }
                }
            }
            let res = (c.search)(&img, &jobs);
            searched += 1;
            for j in &jobs {
                let jk = j.get("key").cloned().unwrap_or(Value::Null);
                let Some(list) = res.get(&crate::jv::to_string(Some(&jk))).and_then(Value::as_array) else {
                    continue;
                };
                for f in list {
                    let (cx, cy) = (num(f, "x"), num(f, "y"));
                    let (cw, ch) = (num(f, "w"), num(f, "h"));
                    let a = (c.unit)(sh, wt, cx, cy);
                    let b = (c.unit)(sh, wt, cx + cw, cy + ch);
                    let cc = (c.unit)(sh, wt, cx + cw / 2.0, cy + ch / 2.0);
                    hits.push(json!({
                        "entry": jk,
                        "sheet": key,
                        "x": a.0.min(b.0),
                        "y": a.1.min(b.1),
                        "w": (b.0 - a.0).abs(),
                        "h": (b.1 - a.1).abs(),
                        "score": f.get("score").cloned().unwrap_or(Value::Null),
                        "rot": f.get("rot").cloned().unwrap_or(Value::Null),
                        "center": [cc.0, cc.1],
                    }));
                }
            }
            done += 1;
            let denom = c.sheets.len().max(1) as f64;
            (c.on_progress)(done as f64 / denom, &key);
        }
    }
    json!({
        "hits": hits,
        "skipped": skipped,
        "searched": searched,
        "ms": (c.now_ms)() - t0,
        "stopped": (c.stop)(),
    })
}
