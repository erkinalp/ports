//! `learn.js` — what TakeoffCraft learns from the person's own takes: symbol templates, condition sets, assemblies and
//! repeat patterns (K.3, "Price memory" and the learning store). Host-free; no DOM.
//!
//!   emptyLearn() · learnedCount(l) · LEARN_VERSION · LEARN_LIMITS · SAME_SYMBOL · toBase64 / fromBase64
//!   packTemplate(tpl) → { w, h, ink: base64 } · unpackTemplate(p) → { data: [0..1], w, h } | null
//!   templateNcc(a, b) → normalized cross-correlation over the common overlap (0 when one is blank)
//!   setItem(it) → the fields of an item a condition set keeps · setPlan(set, items) → { add, have }
//!   jobKey(state) (FNV-1a 64 of the plan files' hashes) · usedAssemblies(state) · withJob(asm, state, at)
//!   rankAssemblies(learn, { type, q, state, limit }, at) · learnedRows(learn) · asmId(a) · searchScales(sym, targetFt)
//!   repeatUsed(learn, id, at)
//!
//! This slice is the deterministic half: learnSymbol / saveSet / saveRepeat (which mint ids with Math.random and read
//! the clock) and the file read/merge (cleanLearn / writeLearn / mergeLearn) stay open.

use crate::jv;
use serde_json::{Map, Value, json};

pub const LEARN_VERSION: f64 = 1.0;
pub const SAME_SYMBOL: f64 = 0.9;
pub const KINDS: [&str; 4] = ["symbols", "sets", "asm", "repeats"];

pub const LIM_SYMBOLS: usize = 100;
pub const LIM_SETS: usize = 50;
pub const LIM_SET_ITEMS: usize = 500;
pub const LIM_ASM: usize = 500;
pub const LIM_JOBS: usize = 200;
pub const LIM_REPEATS: usize = 50;
pub const LIM_REPEAT_MARKS: usize = 2000;
pub const LIM_REPEAT_BYTES: usize = 512 * 1024;
pub const LIM_TPL_MAX: usize = 160;
pub const LIM_TPL_MIN: usize = 4;
pub const LIM_NAME: usize = 200;

fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

fn str_of(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    };
    let rep: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    cc_m3d::js::slice16(rep.trim(), max)
}

fn str_n(v: Option<&Value>) -> String {
    str_of(v, LIM_NAME)
}

fn int_in(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    v.and_then(Value::as_f64).is_some_and(|x| x.is_finite() && x.fract() == 0.0 && x >= lo && x <= hi)
}

fn num_in(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    v.and_then(Value::as_f64).is_some_and(|x| x.is_finite() && x >= lo && x <= hi)
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// `emptyLearn()`.
pub fn empty_learn() -> Value {
    json!({ "v": LEARN_VERSION, "symbols": [], "sets": [], "asm": [], "repeats": [] })
}

/// `learnedCount(l)`: how many things are learned.
pub fn learned_count(l: &Value) -> f64 {
    if !truthy(Some(l)) {
        return 0.0;
    }
    ["symbols", "sets", "asm", "repeats"].iter().map(|k| l.get(*k).and_then(Value::as_array).map(|a| a.len()).unwrap_or(0)).sum::<usize>()
        as f64
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `toBase64(bytes)`.
pub fn to_base64(bytes: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let a = bytes[i] as u32;
        let b = bytes.get(i + 1).copied();
        let c = bytes.get(i + 2).copied();
        s.push(B64[(a >> 2) as usize] as char);
        s.push(B64[(((a & 3) << 4) | ((b.unwrap_or(0) as u32) >> 4)) as usize] as char);
        match b {
            None => s.push('='),
            Some(b) => s.push(B64[(((b as u32 & 15) << 2) | ((c.unwrap_or(0) as u32) >> 6)) as usize] as char),
        }
        match c {
            None => s.push('='),
            Some(c) => s.push(B64[(c as u32 & 63) as usize] as char),
        }
        i += 3;
    }
    s
}

/// `fromBase64(s)` → bytes or None (an invalid string).
pub fn from_base64(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if b.len() % 4 != 0 {
        return None;
    }
    let base_len = b.iter().rposition(|c| *c != b'=').map(|i| i + 1).unwrap_or(b.len());
    let pads = b.len() - base_len;
    if pads > 2 {
        return None;
    }
    if b[..base_len].iter().any(|c| !(c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/')) || b[base_len..].iter().any(|c| *c != b'=') {
        return None;
    }
    let pad = if s.ends_with("==") {
        2
    } else if s.ends_with('=') {
        1
    } else {
        0
    };
    let out_len = b.len() / 4 * 3 - pad;
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let val = |c: u8| -> i32 { B64.iter().position(|x| *x == c).map(|i| i as i32).unwrap_or(-1) };
    let mut i = 0usize;
    while i < b.len() {
        let n = (val(b[i]) << 18)
            | (val(b[i + 1]) << 12)
            | ((if b[i + 2] == b'=' { 0 } else { val(b[i + 2]) }) << 6)
            | (if b[i + 3] == b'=' { 0 } else { val(b[i + 3]) });
        if out.len() < out_len {
            out.push(((n >> 16) & 255) as u8);
        }
        if out.len() < out_len {
            out.push(((n >> 8) & 255) as u8);
        }
        if out.len() < out_len {
            out.push((n & 255) as u8);
        }
        i += 4;
    }
    Some(out)
}

/// `packTemplate(tpl)`: { data: 0…1 ink, w, h } → { w, h, ink: base64 of 0…255 }.
pub fn pack_template(tpl: &Value) -> Value {
    let w = tpl.get("w").and_then(Value::as_f64).unwrap_or(0.0);
    let h = tpl.get("h").and_then(Value::as_f64).unwrap_or(0.0);
    let n = (w * h) as usize;
    let data = tpl.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut bytes: Vec<u8> = Vec::with_capacity(n);
    for i in 0..n {
        let v = data.get(i).and_then(Value::as_f64).filter(|x| *x != 0.0).unwrap_or(0.0);
        bytes.push(cc_m3d::js::round(v * 255.0).max(0.0).min(255.0) as u8);
    }
    json!({ "w": w, "h": h, "ink": to_base64(&bytes) })
}

/// `unpackTemplate(p)` → { data: Float32Array 0…1, w, h } or null when damaged.
pub fn unpack_template(p: &Value) -> Value {
    if !truthy(Some(p)) {
        return Value::Null;
    }
    if !int_in(p.get("w"), LIM_TPL_MIN as f64, LIM_TPL_MAX as f64) || !int_in(p.get("h"), LIM_TPL_MIN as f64, LIM_TPL_MAX as f64) {
        return Value::Null;
    }
    let w = p.get("w").and_then(Value::as_f64).unwrap_or(0.0);
    let h = p.get("h").and_then(Value::as_f64).unwrap_or(0.0);
    let Some(b) = p.get("ink").and_then(Value::as_str).and_then(from_base64) else { return Value::Null };
    if b.len() as f64 != w * h {
        return Value::Null;
    }
    let data: Vec<Value> = b.iter().map(|x| Value::from(*x as f64 / 255.0)).collect();
    json!({ "data": data, "w": w, "h": h })
}

fn tpl_data(t: &Value) -> (Vec<f64>, f64, f64) {
    let w = t.get("w").and_then(Value::as_f64).unwrap_or(0.0);
    let h = t.get("h").and_then(Value::as_f64).unwrap_or(0.0);
    let data: Vec<f64> =
        t.get("data").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|v| v.as_f64().unwrap_or(0.0)).collect();
    (data, w, h)
}

/// Normalized cross-correlation of two templates over their common top-left overlap.
pub fn template_ncc(a: &Value, b: &Value) -> f64 {
    let (da, wa, _ha) = tpl_data(a);
    let (db, wb, _hb) = tpl_data(b);
    let w = wa.min(wb) as i64;
    let h = a.get("h").and_then(Value::as_f64).unwrap_or(0.0).min(b.get("h").and_then(Value::as_f64).unwrap_or(0.0)) as i64;
    let n = (w * h) as f64;
    if n <= 0.0 {
        return 0.0;
    }
    let mut sa = 0.0;
    let mut sb = 0.0;
    for y in 0..h {
        for x in 0..w {
            sa += da.get((y * wa as i64 + x) as usize).copied().unwrap_or(0.0);
            sb += db.get((y * wb as i64 + x) as usize).copied().unwrap_or(0.0);
        }
    }
    let ma = sa / n;
    let mb = sb / n;
    let mut num = 0.0;
    let mut d1 = 0.0;
    let mut d2 = 0.0;
    for y in 0..h {
        for x in 0..w {
            let p = da.get((y * wa as i64 + x) as usize).copied().unwrap_or(0.0) - ma;
            let q = db.get((y * wb as i64 + x) as usize).copied().unwrap_or(0.0) - mb;
            num += p * q;
            d1 += p * p;
            d2 += q * q;
        }
    }
    if d1 > 1e-9 && d2 > 1e-9 { num / (d1 * d2).sqrt() } else { 0.0 }
}

/// The fields of an item worth keeping in a set (no id, no marks).
pub fn set_item(it: &Value) -> Value {
    let zero = |k: &str| -> Value {
        match it.get(k).and_then(Value::as_f64).filter(|x| *x != 0.0) {
            Some(x) => Value::from(x),
            None => Value::from(0),
        }
    };
    let mut o = Map::new();
    for k in ["name", "type", "color", "unit"] {
        if let Some(v) = it.get(k) {
            o.insert(k.into(), v.clone());
        }
    }
    o.insert("heightFt".into(), zero("heightFt"));
    o.insert("waste".into(), zero("waste"));
    o.insert("mat".into(), zero("mat"));
    o.insert("lab".into(), zero("lab"));
    for k in ["conds", "crew", "csi", "pitch", "slope", "thickFt", "baseFt", "headFt", "backout"] {
        if let Some(v) = it.get(k) {
            o.insert(k.into(), v.clone());
        }
    }
    let comps: Vec<Value> = it
        .get("components")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(i, c)| json!({ "id": format!("c{}", i + 1), "name": c.get("name").cloned().unwrap_or(Value::Null), "unit": c.get("unit").cloned().unwrap_or(Value::Null), "formula": c.get("formula").cloned().unwrap_or(Value::Null), "waste": c.get("waste").cloned().unwrap_or(Value::Null), "mat": c.get("mat").cloned().unwrap_or(Value::Null), "lab": c.get("lab").cloned().unwrap_or(Value::Null) }))
        .collect();
    o.insert("components".into(), Value::Array(comps));
    Value::Object(o)
}

/// `setPlan(set, items)`: which of a set's items a takeoff does not have yet.
pub fn set_plan(set: &Value, items: &Value) -> Value {
    let list = items.as_array().cloned().unwrap_or_default();
    let set_items = set.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let has = |f: &Value| -> bool {
        list.iter().any(|i| i.get("type") == f.get("type") && same_name(&jv::to_string(i.get("name")), &jv::to_string(f.get("name"))))
    };
    let add: Vec<Value> = set_items.iter().filter(|f| !has(f)).cloned().collect();
    let have: Vec<Value> = set_items.iter().filter(|f| has(f)).map(|f| f.get("name").cloned().unwrap_or(Value::Null)).collect();
    json!({ "add": add, "have": have })
}

/// `jobKey(state)`: the plan files' content hashes (any order), FNV-1a 64, hex; '' without plans.
pub fn job_key(state: &Value) -> String {
    let mut hs: Vec<String> = state
        .get("files")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|f| f.get("hash").and_then(Value::as_str).map(|s| s.to_string()))
        .collect();
    hs.sort();
    if hs.is_empty() {
        return String::new();
    }
    let mut h1: u32 = 0x811c_9dc5;
    let mut h2: u32 = 0xcbf2_9ce4;
    for ch in hs.join("|").chars() {
        let c = ch as u32;
        h1 = (h1 ^ c).wrapping_mul(0x0100_0193);
        h2 = (h2 ^ c).wrapping_mul(0x0100_0193 ^ 0x5bd1_e995);
    }
    format!("j{h1:08x}{h2:08x}")
}

/// `usedAssemblies(state)`: items with parts that are marked, given a quantity, or a typed fixed quantity.
pub fn used_assemblies(state: &Value) -> Vec<Value> {
    let marked: Vec<Value> = state
        .get("marks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|m| m.get("item").cloned().unwrap_or(Value::Null))
        .collect();
    state
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|it| {
            let has_parts = it.get("components").and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false);
            if !has_parts {
                return false;
            }
            let is_marked = it.get("id").is_some_and(|id| marked.contains(id));
            let given = it.get("given").and_then(Value::as_f64).unwrap_or(0.0) > 0.0;
            let fixed =
                it.get("type").and_then(Value::as_str) == Some("fixed") && it.get("qty").and_then(Value::as_f64).unwrap_or(0.0) > 0.0;
            is_marked || given || fixed
        })
        .collect()
}

/// `withJob(asm, state, at)`: the assembly list with this takeoff counted (a new list; the stored item copy becomes this one).
pub fn with_job(asm: &Value, state: &Value, at: &str) -> Vec<Value> {
    let mut out: Vec<Value> = asm
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|a| {
            let mut m = a.as_object().cloned().unwrap_or_default();
            let jobs = m.get("jobs").and_then(Value::as_array).cloned().unwrap_or_default();
            m.insert("jobs".into(), Value::Array(jobs));
            Value::Object(m)
        })
        .collect();
    let key = job_key(state);
    if key.is_empty() {
        return out;
    }
    for it in used_assemblies(state) {
        let itype = it.get("type").cloned().unwrap_or(Value::Null);
        let iname = str_n(it.get("name"));
        let idx = out.iter().position(|x| x.get("type") == Some(&itype) && same_name(&jv::to_string(x.get("name")), &iname));
        let idx = match idx {
            Some(i) => i,
            None => {
                if out.len() >= LIM_ASM {
                    continue;
                }
                out.push(json!({ "name": iname, "type": itype, "uses": 0, "jobs": [], "last": at, "item": set_item(&it) }));
                out.len() - 1
            }
        };
        let item = set_item(&it);
        if let Some(Value::Object(a)) = out.get_mut(idx) {
            a.insert("item".into(), item);
            let mut jobs: Vec<Value> = a.get("jobs").and_then(Value::as_array).cloned().unwrap_or_default();
            if !jobs.iter().any(|j| j.as_str() == Some(key.as_str())) {
                let uses = a.get("uses").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                a.insert("uses".into(), Value::from(uses));
                a.insert("last".into(), Value::from(at));
                jobs.push(Value::from(key.clone()));
                if jobs.len() > LIM_JOBS {
                    let skip = jobs.len() - LIM_JOBS;
                    jobs = jobs.into_iter().skip(skip).collect();
                }
                a.insert("jobs".into(), Value::Array(jobs));
            }
        }
    }
    out
}

/// `rankAssemblies(learn, { type, q, state, limit }, at)`: most used first, then the most recent.
pub fn rank_assemblies(learn: &Value, opts: &Value, at: &str) -> Vec<Value> {
    if !truthy(Some(learn)) {
        return Vec::new();
    }
    let state = opts.get("state").filter(|s| truthy(Some(s))).cloned();
    let off = learn.get("off") == Some(&Value::Bool(true));
    let mut list: Vec<Value> = if off || state.is_none() {
        learn.get("asm").and_then(Value::as_array).cloned().unwrap_or_default()
    } else {
        with_job(learn.get("asm").unwrap_or(&Value::Null), state.as_ref().unwrap_or(&Value::Null), at)
    };
    let type_f = opts.get("type").and_then(Value::as_str).filter(|t| !t.is_empty()).map(|t| t.to_string());
    let qs = str_n(opts.get("q")).to_lowercase();
    let words: Vec<&str> = qs.split_whitespace().collect();
    let st_items: Vec<Value> = state.as_ref().and_then(|s| s.get("items")).and_then(Value::as_array).cloned().unwrap_or_default();
    list.retain(|a| {
        if let Some(t) = &type_f {
            if a.get("type").and_then(Value::as_str) != Some(t.as_str()) {
                return false;
            }
        }
        let name = a.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase();
        if !words.iter().all(|w| name.contains(w)) {
            return false;
        }
        if state.is_some()
            && st_items
                .iter()
                .any(|i| i.get("type") == a.get("type") && same_name(&jv::to_string(i.get("name")), &jv::to_string(a.get("name"))))
        {
            return false;
        }
        true
    });
    list.sort_by(|a, b| {
        let ua = a.get("uses").and_then(Value::as_f64).unwrap_or(0.0);
        let ub = b.get("uses").and_then(Value::as_f64).unwrap_or(0.0);
        let la = a.get("last").and_then(Value::as_str).unwrap_or("");
        let lb = b.get("last").and_then(Value::as_str).unwrap_or("");
        let na = a.get("name").and_then(Value::as_str).unwrap_or("");
        let nb = b.get("name").and_then(Value::as_str).unwrap_or("");
        let c = ub.partial_cmp(&ua).unwrap_or(std::cmp::Ordering::Equal);
        if c != std::cmp::Ordering::Equal {
            return c;
        }
        let l = if la < lb {
            std::cmp::Ordering::Greater
        } else if la > lb {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        };
        if l != std::cmp::Ordering::Equal {
            return l;
        }
        na.cmp(nb)
    });
    let limit = opts.get("limit").and_then(Value::as_f64).filter(|x| *x >= 0.0).map(|x| x as usize).unwrap_or(50);
    list.truncate(limit);
    list
}

/// `asmId(a)`.
pub fn asm_id(a: &Value) -> String {
    format!("{}:{}", a.get("type").and_then(Value::as_str).unwrap_or(""), jv::to_string(a.get("name")).to_lowercase())
}

/// Everything learned, as rows for the "What it learned" list.
pub fn learned_rows(learn: &Value) -> Vec<Value> {
    if !truthy(Some(learn)) {
        return Vec::new();
    }
    let mut rows: Vec<Value> = Vec::new();
    for s in learn.get("symbols").and_then(Value::as_array).cloned().unwrap_or_default() {
        let th = s.get("th").and_then(Value::as_f64).unwrap_or(0.0);
        rows.push(json!({ "kind": "symbols", "id": s.get("id").cloned().unwrap_or(Value::Null), "name": s.get("item").and_then(|i| i.get("name")).cloned().unwrap_or(Value::Null), "detail": { "found": s.get("found").cloned().unwrap_or(Value::Null), "runs": s.get("runs").cloned().unwrap_or(Value::Null), "th": cc_m3d::js::round(th * 100.0), "at": s.get("at").cloned().unwrap_or(Value::Null), "last": s.get("last").cloned().unwrap_or(Value::Null) } }));
    }
    for s in learn.get("sets").and_then(Value::as_array).cloned().unwrap_or_default() {
        rows.push(json!({ "kind": "sets", "id": s.get("id").cloned().unwrap_or(Value::Null), "name": s.get("name").cloned().unwrap_or(Value::Null), "detail": { "n": s.get("items").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0), "at": s.get("at").cloned().unwrap_or(Value::Null) } }));
    }
    for a in learn.get("asm").and_then(Value::as_array).cloned().unwrap_or_default() {
        rows.push(json!({ "kind": "asm", "id": asm_id(&a), "name": a.get("name").cloned().unwrap_or(Value::Null), "detail": { "uses": a.get("uses").cloned().unwrap_or(Value::Null), "type": a.get("type").cloned().unwrap_or(Value::Null), "parts": a.get("item").and_then(|i| i.get("components")).and_then(Value::as_array).map(|c| c.len()).unwrap_or(0), "last": a.get("last").cloned().unwrap_or(Value::Null) } }));
    }
    for r in learn.get("repeats").and_then(Value::as_array).cloned().unwrap_or_default() {
        rows.push(json!({ "kind": "repeats", "id": r.get("id").cloned().unwrap_or(Value::Null), "name": r.get("name").cloned().unwrap_or(Value::Null), "detail": { "n": r.get("clip").and_then(|c| c.get("marks")).and_then(Value::as_array).map(|a| a.len()).unwrap_or(0), "uses": r.get("uses").cloned().unwrap_or(Value::Null), "at": r.get("at").cloned().unwrap_or(Value::Null) } }));
    }
    rows
}

/// `searchScales(sym, targetFt)`: the pixel sizes to search a sheet at so a learned symbol keeps its size.
pub fn search_scales(sym: &Value, target_ft: f64) -> Vec<f64> {
    let px = sym.get("px").and_then(Value::as_f64).unwrap_or(0.0);
    let ft = sym.get("ft").and_then(Value::as_f64).unwrap_or(0.0);
    if ft > 0.0 && target_ft > 0.0 && (target_ft / ft - 1.0).abs() > 0.01 { vec![px * target_ft / ft, px] } else { vec![px] }
}

/// `repeatUsed(learn, id, at)`: count a repeat used again. Mutates `learn`.
pub fn repeat_used(learn: &mut Value, id: &str, at: &str) -> bool {
    let Some(repeats) = learn.get_mut("repeats").and_then(Value::as_array_mut) else { return false };
    let Some(r) = repeats.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id)) else { return false };
    if let Some(m) = r.as_object_mut() {
        let uses = m.get("uses").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
        m.insert("uses".into(), Value::from(uses));
        m.insert("at".into(), Value::from(at));
    }
    true
}

// ---- the second half: minting, merging and the file ----

use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn base36(mut n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    const DIG: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out: Vec<u8> = Vec::new();
    while n > 0 {
        out.push(DIG[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8_lossy(&out).to_string()
}

fn new_id(prefix: &str, list: &Value, rnd: &mut dyn FnMut() -> f64) -> String {
    let used: Vec<String> = list
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|x| x.get("id").and_then(Value::as_str).map(|s| s.to_string()))
        .collect();
    loop {
        let n = SEQ.fetch_add(1, Ordering::SeqCst) + 1;
        let r = (rnd() * 1296.0).floor().max(0.0) as u64;
        let id = format!("{prefix}{}{}", base36(n), base36(r));
        if !used.contains(&id) {
            return id;
        }
    }
}

fn iso_ok(v: Option<&Value>) -> bool {
    let Some(s) = v.and_then(Value::as_str) else { return false };
    if s.encode_utf16().count() > 40 {
        return false;
    }
    let b = s.as_bytes();
    // ^\d{4}-\d{2}-\d{2}T[\d:.]+Z$
    b.len() >= 20
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5].is_ascii_digit()
        && b[6].is_ascii_digit()
        && b[7] == b'-'
        && b[8].is_ascii_digit()
        && b[9].is_ascii_digit()
        && b[10] == b'T'
        && b[b.len() - 1] == b'Z'
        && b[11..b.len() - 1].iter().all(|c| c.is_ascii_digit() || *c == b':' || *c == b'.')
        && b[11..b.len() - 1].iter().any(|c| c.is_ascii_digit() || *c == b':' || *c == b'.')
        && b.len() > 12
}

fn id_ok(v: Option<&Value>) -> bool {
    let Some(s) = v.and_then(Value::as_str) else { return false };
    let b: Vec<char> = s.chars().collect();
    (1..=40).contains(&b.len()) && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
}

fn color_ok(v: Option<&Value>) -> bool {
    let Some(s) = v.and_then(Value::as_str) else { return false };
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

fn item_of(f: &Value) -> Value {
    let mut m = f.as_object().cloned().unwrap_or_default();
    m.insert("id".into(), Value::from("x"));
    let comps: Vec<Value> = f
        .get("components")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .take(50)
        .filter(|c| c.is_object())
        .enumerate()
        .map(|(i, c)| {
            let mut cm = c.as_object().cloned().unwrap_or_default();
            cm.insert("id".into(), Value::from(format!("c{}", i + 1)));
            Value::Object(cm)
        })
        .collect();
    m.insert("components".into(), Value::Array(comps));
    let it = crate::model::normal_item(&m);
    let mut it = it;
    it.remove("id");
    Value::Object(it)
}

/// Remember a symbol the person just accepted from an automatic count. Mutates `learn`.
pub fn learn_symbol(learn: &mut Value, run: &Value, now: &str, rnd: &mut dyn FnMut() -> f64) -> Value {
    let off = learn.get("off") == Some(&Value::Bool(true));
    if !learn.is_object()
        || off
        || !(run.get("n").and_then(Value::as_f64).unwrap_or(0.0) > 0.0)
        || run.get("tpl").is_none()
        || str_n(run.get("item").and_then(|i| i.get("name"))).is_empty()
    {
        return Value::Null;
    }
    let tpl = run.get("tpl").cloned().unwrap_or(Value::Null);
    if !int_in(tpl.get("w"), LIM_TPL_MIN as f64, LIM_TPL_MAX as f64) || !int_in(tpl.get("h"), LIM_TPL_MIN as f64, LIM_TPL_MAX as f64) {
        return Value::Null;
    }
    let at = match run.get("at").and_then(Value::as_str) {
        Some(s) if iso_ok(Some(&Value::from(s))) => s.to_string(),
        _ => now.to_string(),
    };
    let th = if num_in(run.get("th"), 0.5, 0.99) {
        cc_m3d::js::round(run.get("th").and_then(Value::as_f64).unwrap_or(0.0) * 100.0) / 100.0
    } else {
        0.75
    };
    let n = run.get("n").and_then(Value::as_f64).unwrap_or(0.0);
    let run_name = run.get("item").and_then(|i| i.get("name")).cloned().unwrap_or(Value::Null);
    let run_name_s = jv::to_string(Some(&run_name));
    let syms = learn.get("symbols").and_then(Value::as_array).cloned().unwrap_or_default();
    let tw = tpl.get("w").and_then(Value::as_f64).unwrap_or(0.0);
    let th2 = tpl.get("h").and_then(Value::as_f64).unwrap_or(0.0);
    for (i, s) in syms.iter().enumerate() {
        let sn = s.get("item").and_then(|it| it.get("name")).map(|v| jv::to_string(Some(v))).unwrap_or_default();
        if !same_name(&sn, &run_name_s) {
            continue;
        }
        let sw = s.get("tpl").and_then(|t| t.get("w")).and_then(Value::as_f64).unwrap_or(0.0);
        let sh = s.get("tpl").and_then(|t| t.get("h")).and_then(Value::as_f64).unwrap_or(0.0);
        if (sw - tw).abs() > 2.0 || (sh - th2).abs() > 2.0 {
            continue;
        }
        let known = s.get("tpl").map(unpack_template).unwrap_or(Value::Null);
        if !known.is_object() || template_ncc(&known, &tpl) < SAME_SYMBOL {
            continue;
        }
        if let Some(Value::Object(sm)) = learn.get_mut("symbols").and_then(Value::as_array_mut).and_then(|a| a.get_mut(i)) {
            let found = sm.get("found").and_then(Value::as_f64).unwrap_or(0.0) + n;
            let runs = sm.get("runs").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
            sm.insert("found".into(), Value::from(found));
            sm.insert("runs".into(), Value::from(runs));
            sm.insert("th".into(), Value::from(th));
            sm.insert("last".into(), Value::from(at));
            let id = sm.get("id").cloned().unwrap_or(Value::Null);
            return json!({ "id": id, "merged": true });
        }
    }
    let name = str_n(Some(&run_name));
    let color = match run.get("item").and_then(|i| i.get("color")) {
        Some(c) if color_ok(Some(c)) => jv::to_string(Some(c)).to_uppercase(),
        _ => "#1F77B4".to_string(),
    };
    let unit_s = str_of(run.get("item").and_then(|i| i.get("unit")), 20);
    let unit = if unit_s.is_empty() { "EA".to_string() } else { unit_s };
    let px = if num_in(run.get("px"), 0.01, 100.0) { run.get("px").cloned().unwrap_or(Value::from(1)) } else { Value::from(1) };
    let ft = if num_in(run.get("ft"), 1e-9, 1e6) { run.get("ft").cloned().unwrap_or(Value::Null) } else { Value::Null };
    let id = {
        let list = learn.get("symbols").cloned().unwrap_or(Value::Array(Vec::new()));
        new_id("s", &list, rnd)
    };
    let sym = json!({
        "id": id,
        "item": { "name": name, "color": color, "unit": unit },
        "tpl": pack_template(&tpl),
        "px": px,
        "ft": ft,
        "th": th,
        "found": run.get("n").cloned().unwrap_or(Value::from(0)),
        "runs": 1,
        "at": at,
        "last": at,
    });
    if let Some(arr) = learn.get_mut("symbols").and_then(Value::as_array_mut) {
        arr.push(sym.clone());
        if arr.len() > LIM_SYMBOLS {
            let mut low = 0usize;
            for (i, s) in arr.iter().enumerate() {
                if s.get("found").and_then(Value::as_f64).unwrap_or(0.0) < arr[low].get("found").and_then(Value::as_f64).unwrap_or(0.0) {
                    low = i;
                }
            }
            arr.remove(low);
        }
    }
    json!({ "id": sym.get("id").cloned().unwrap_or(Value::Null), "merged": false })
}

/// A learned symbol's search was accepted again: count it. Mutates.
pub fn symbol_used(learn: &mut Value, id: &str, n: f64, th: &Value, at: Option<&str>, now: &str) -> bool {
    let off = learn.get("off") == Some(&Value::Bool(true));
    if !(n > 0.0) || off {
        return false;
    }
    let Some(arr) = learn.get_mut("symbols").and_then(Value::as_array_mut) else { return false };
    let Some(s) = arr.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id)) else { return false };
    if let Some(m) = s.as_object_mut() {
        let found = m.get("found").and_then(Value::as_f64).unwrap_or(0.0) + n;
        let runs = m.get("runs").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
        m.insert("found".into(), Value::from(found));
        m.insert("runs".into(), Value::from(runs));
        let at_s = match at {
            Some(a) if iso_ok(Some(&Value::from(a))) => a.to_string(),
            _ => now.to_string(),
        };
        m.insert("last".into(), Value::from(at_s));
        if num_in(Some(th), 0.5, 0.99) {
            m.insert("th".into(), Value::from(cc_m3d::js::round(th.as_f64().unwrap_or(0.0) * 100.0) / 100.0));
        }
    }
    true
}

/// Save these items as a named set (a set of the same name is replaced in place).
pub fn save_set(learn: &mut Value, name: &Value, items: &Value, at: &str, rnd: &mut dyn FnMut() -> f64) -> Value {
    let n = str_n(Some(name));
    let list: Vec<Value> = items
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|i| i.is_object() && truthy(i.get("type")))
        .take(LIM_SET_ITEMS)
        .map(set_item)
        .collect();
    if !learn.is_object() || n.is_empty() || list.is_empty() {
        return Value::Null;
    }
    let cur = learn.get("sets").and_then(Value::as_array).cloned().unwrap_or_default();
    if let Some(old) = cur.iter().find(|s| same_name(&jv::to_string(s.get("name")), &n)) {
        let oid = old.get("id").cloned().unwrap_or(Value::Null);
        if let Some(arr) = learn.get_mut("sets").and_then(Value::as_array_mut) {
            if let Some(s) = arr.iter_mut().find(|s| same_name(&jv::to_string(s.get("name")), &n)) {
                if let Some(m) = s.as_object_mut() {
                    m.insert("items".into(), Value::Array(list));
                    m.insert("at".into(), Value::from(at));
                    m.insert("name".into(), Value::from(n));
                }
            }
        }
        return oid;
    }
    if cur.len() >= LIM_SETS {
        return Value::Null;
    }
    let id = new_id("k", &Value::Array(cur), rnd);
    if let Some(arr) = learn.get_mut("sets").and_then(Value::as_array_mut) {
        arr.push(json!({ "id": id, "name": n, "at": at, "items": list }));
    }
    Value::from(id)
}

/// Remember a pattern (a clipboard.js copy of marks) that was repeated.
pub fn save_repeat(learn: &mut Value, name: &Value, clip: &Value, at: &str, rnd: &mut dyn FnMut() -> f64) -> Value {
    let n = str_n(Some(name));
    let marks_len = clip.get("marks").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    if !learn.is_object() || n.is_empty() || marks_len == 0 || marks_len > LIM_REPEAT_MARKS {
        return Value::Null;
    }
    if crate::jv::stringify(clip).encode_utf16().count() > LIM_REPEAT_BYTES {
        return Value::Null;
    }
    let cur = learn.get("repeats").and_then(Value::as_array).cloned().unwrap_or_default();
    if let Some(old) = cur.iter().find(|r| same_name(&jv::to_string(r.get("name")), &n)) {
        let oid = old.get("id").cloned().unwrap_or(Value::Null);
        if let Some(arr) = learn.get_mut("repeats").and_then(Value::as_array_mut) {
            if let Some(r) = arr.iter_mut().find(|r| same_name(&jv::to_string(r.get("name")), &n)) {
                if let Some(m) = r.as_object_mut() {
                    m.insert("clip".into(), clip.clone());
                    let uses = m.get("uses").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                    m.insert("uses".into(), Value::from(uses));
                    m.insert("at".into(), Value::from(at));
                }
            }
        }
        return oid;
    }
    if cur.len() >= LIM_REPEATS {
        return Value::Null;
    }
    let id = new_id("r", &Value::Array(cur), rnd);
    if let Some(arr) = learn.get_mut("repeats").and_then(Value::as_array_mut) {
        arr.push(json!({ "id": id, "name": n, "clip": clip, "uses": 1, "at": at }));
    }
    Value::from(id)
}

/// Delete one learned thing. Mutates. → true when something went.
pub fn forget(learn: &mut Value, kind: &str, id: &str) -> bool {
    if !learn.is_object() || !KINDS.contains(&kind) {
        return false;
    }
    let Some(arr) = learn.get_mut(kind).and_then(Value::as_array_mut) else { return false };
    let idx = arr.iter().position(|x| if kind == "asm" { asm_id(x) == id } else { x.get("id").and_then(Value::as_str) == Some(id) });
    match idx {
        Some(i) => {
            arr.remove(i);
            true
        }
        None => false,
    }
}

/// Clear all: everything learned goes (the off switch stays as it is). → how many went.
pub fn forget_all(learn: &mut Value) -> f64 {
    if !learn.is_object() {
        return 0.0;
    }
    let n = learned_count(learn);
    for k in KINDS {
        if let Some(m) = learn.as_object_mut() {
            m.insert(k.into(), Value::Array(Vec::new()));
        }
    }
    n
}

/// Bring in what another takeoff learned: symbols and repeats not had (by id, then by name), sets by name, assemblies merged.
pub fn merge_learn(learn: &mut Value, other: &Value) -> Value {
    let mut ns = 0u32;
    let mut nk = 0u32;
    let mut na = 0u32;
    let mut nr = 0u32;
    if !learn.is_object() || !truthy(Some(other)) {
        return json!({ "symbols": 0, "sets": 0, "asm": 0, "repeats": 0 });
    }
    // symbols
    for s in other.get("symbols").and_then(Value::as_array).cloned().unwrap_or_default() {
        let len = learn.get("symbols").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        if len >= LIM_SYMBOLS {
            break;
        }
        let sid = s.get("id").cloned().unwrap_or(Value::Null);
        let name_s = jv::to_string(s.get("item").and_then(|i| i.get("name")));
        let ink = s.get("tpl").and_then(|t| t.get("ink")).cloned().unwrap_or(Value::Null);
        let dup = learn.get("symbols").and_then(Value::as_array).cloned().unwrap_or_default().iter().any(|x| {
            x.get("id") == Some(&sid)
                || (same_name(&jv::to_string(x.get("item").and_then(|i| i.get("name"))), &name_s)
                    && x.get("tpl").and_then(|t| t.get("ink")) == Some(&ink))
        });
        if dup {
            continue;
        }
        if let Some(arr) = learn.get_mut("symbols").and_then(Value::as_array_mut) {
            arr.push(s.clone());
        }
        ns += 1;
    }
    // sets
    for s in other.get("sets").and_then(Value::as_array).cloned().unwrap_or_default() {
        let len = learn.get("sets").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        let nm = jv::to_string(s.get("name"));
        if len >= LIM_SETS
            || learn
                .get("sets")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .any(|x| same_name(&jv::to_string(x.get("name")), &nm))
        {
            continue;
        }
        if let Some(arr) = learn.get_mut("sets").and_then(Value::as_array_mut) {
            arr.push(s.clone());
        }
        nk += 1;
    }
    // assemblies
    for a in other.get("asm").and_then(Value::as_array).cloned().unwrap_or_default() {
        let anm = jv::to_string(a.get("name"));
        let aty = a.get("type").cloned().unwrap_or(Value::Null);
        let mine = learn
            .get("asm")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .position(|x| x.get("type") == Some(&aty) && same_name(&jv::to_string(x.get("name")), &anm));
        match mine {
            Some(i) => {
                if let Some(Value::Object(m)) = learn.get_mut("asm").and_then(Value::as_array_mut).and_then(|a2| a2.get_mut(i)) {
                    let mut jobs: Vec<Value> = m.get("jobs").and_then(Value::as_array).cloned().unwrap_or_default();
                    for j in a.get("jobs").and_then(Value::as_array).cloned().unwrap_or_default() {
                        if !jobs.contains(&j) {
                            jobs.push(j);
                        }
                    }
                    if jobs.len() > LIM_JOBS {
                        let skip = jobs.len() - LIM_JOBS;
                        jobs = jobs.into_iter().skip(skip).collect();
                    }
                    let mine_uses = m.get("uses").and_then(Value::as_f64).unwrap_or(0.0);
                    let a_uses = a.get("uses").and_then(Value::as_f64).unwrap_or(0.0);
                    let uses = mine_uses.max(a_uses).max(jobs.len() as f64);
                    m.insert("uses".into(), Value::from(uses));
                    m.insert("jobs".into(), Value::Array(jobs));
                    let a_last = jv::to_string(a.get("last"));
                    let mine_last = jv::to_string(m.get("last"));
                    if a_last > mine_last {
                        m.insert("last".into(), Value::from(a_last));
                        m.insert("item".into(), a.get("item").cloned().unwrap_or(Value::Null));
                    }
                }
            }
            None => {
                let len = learn.get("asm").and_then(Value::as_array).map(|a2| a2.len()).unwrap_or(0);
                if len < LIM_ASM {
                    if let Some(arr) = learn.get_mut("asm").and_then(Value::as_array_mut) {
                        arr.push(a.clone());
                    }
                    na += 1;
                }
            }
        }
    }
    // repeats
    for r in other.get("repeats").and_then(Value::as_array).cloned().unwrap_or_default() {
        let len = learn.get("repeats").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        let nm = jv::to_string(r.get("name"));
        if len >= LIM_REPEATS
            || learn
                .get("repeats")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .any(|x| same_name(&jv::to_string(x.get("name")), &nm))
        {
            continue;
        }
        if let Some(arr) = learn.get_mut("repeats").and_then(Value::as_array_mut) {
            arr.push(r.clone());
        }
        nr += 1;
    }
    json!({ "symbols": ns, "sets": nk, "asm": na, "repeats": nr })
}

/// Validate an untrusted `learn` section → { learn, warnings } (learn null when there is none or it is unusable).
pub fn read_learn(raw: &Value) -> Value {
    let warnings: Vec<Value> = Vec::new();
    if raw.is_null() {
        return json!({ "learn": Value::Null, "warnings": warnings });
    }
    if !raw.is_object() || !int_in(raw.get("v"), 1.0, 1e6) {
        return json!({ "learn": Value::Null, "warnings": [crate::i18n::t("sx.su811.file.bad")] });
    }
    if raw.get("v").and_then(Value::as_f64).unwrap_or(0.0) > LEARN_VERSION {
        return json!({ "learn": Value::Null, "warnings": [crate::i18n::t("sx.su811.file.newer")] });
    }
    let mut dropped = 0u32;
    let arr = |v: Option<&Value>, max: usize| -> Vec<Value> {
        v.and_then(Value::as_array).cloned().unwrap_or_default().into_iter().take(max).collect()
    };
    let mut out = Map::new();
    out.insert("v".into(), Value::from(LEARN_VERSION));
    // symbols
    let mut syms: Vec<Value> = Vec::new();
    for s in arr(raw.get("symbols"), LIM_SYMBOLS) {
        let tpl = if truthy(Some(&s)) { s.get("tpl").map(unpack_template).unwrap_or(Value::Null) } else { Value::Null };
        let sid = s.get("id").cloned().unwrap_or(Value::Null);
        let item_name_ok = !str_of(s.get("item").and_then(|i| i.get("name")), LIM_NAME).is_empty();
        if !tpl.is_object()
            || !id_ok(s.get("id"))
            || syms.iter().any(|x| x.get("id") == Some(&sid))
            || !item_name_ok
            || !num_in(s.get("px"), 0.01, 100.0)
        {
            dropped += 1;
            continue;
        }
        let iname = str_of(s.get("item").and_then(|i| i.get("name")), LIM_NAME);
        let icol = match s.get("item").and_then(|i| i.get("color")) {
            Some(c) if color_ok(Some(c)) => jv::to_string(Some(c)).to_uppercase(),
            _ => "#1F77B4".to_string(),
        };
        let iunit = {
            let u = str_of(s.get("item").and_then(|i| i.get("unit")), 20);
            if u.is_empty() { "EA".to_string() } else { u }
        };
        syms.push(json!({
            "id": sid,
            "item": { "name": iname, "color": icol, "unit": iunit },
            "tpl": { "w": tpl.get("w").cloned().unwrap_or(Value::Null), "h": tpl.get("h").cloned().unwrap_or(Value::Null), "ink": s.get("tpl").and_then(|t| t.get("ink")).cloned().unwrap_or(Value::Null) },
            "px": s.get("px").cloned().unwrap_or(Value::Null),
            "ft": if num_in(s.get("ft"), 1e-9, 1e6) { s.get("ft").cloned().unwrap_or(Value::Null) } else { Value::Null },
            "th": if num_in(s.get("th"), 0.5, 0.99) { s.get("th").cloned().unwrap_or(Value::Null) } else { Value::from(0.75) },
            "found": if int_in(s.get("found"), 0.0, 1e9) { s.get("found").cloned().unwrap_or(Value::from(0)) } else { Value::from(0) },
            "runs": if int_in(s.get("runs"), 0.0, 1e9) { s.get("runs").cloned().unwrap_or(Value::from(0)) } else { Value::from(0) },
            "at": if iso_ok(s.get("at")) { s.get("at").cloned().unwrap_or(Value::from("")) } else { Value::from("") },
            "last": if iso_ok(s.get("last")) { s.get("last").cloned().unwrap_or(Value::from("")) } else { Value::from("") },
        }));
    }
    out.insert("symbols".into(), Value::Array(syms));
    // sets
    let mut sets: Vec<Value> = Vec::new();
    for s in arr(raw.get("sets"), LIM_SETS) {
        let sid = s.get("id").cloned().unwrap_or(Value::Null);
        let sname = str_of(s.get("name"), LIM_NAME);
        if !truthy(Some(&s)) || !id_ok(s.get("id")) || sets.iter().any(|x| x.get("id") == Some(&sid)) || sname.is_empty() {
            dropped += 1;
            continue;
        }
        let items: Vec<Value> = arr(s.get("items"), LIM_SET_ITEMS)
            .into_iter()
            .filter(|f| f.is_object() && f.get("type").is_some_and(Value::is_string))
            .map(|f| item_of(&f))
            .filter(|it| it.is_object())
            .map(|it| set_item(&it))
            .collect();
        if items.is_empty() {
            dropped += 1;
            continue;
        }
        sets.push(json!({ "id": sid, "name": sname, "at": if iso_ok(s.get("at")) { s.get("at").cloned().unwrap_or(Value::from("")) } else { Value::from("") }, "items": items }));
    }
    out.insert("sets".into(), Value::Array(sets));
    // asm
    let mut asm: Vec<Value> = Vec::new();
    for a in arr(raw.get("asm"), LIM_ASM) {
        let it = if a.get("item").is_some_and(Value::is_object) { item_of(a.get("item").unwrap_or(&Value::Null)) } else { Value::Null };
        let comps_len = it.get("components").and_then(Value::as_array).map(|c| c.len()).unwrap_or(0);
        let dup =
            asm.iter().any(|x| x.get("type") == it.get("type") && same_name(&jv::to_string(x.get("name")), &jv::to_string(it.get("name"))));
        if !it.is_object() || comps_len == 0 || dup {
            dropped += 1;
            continue;
        }
        let jobs: Vec<Value> = arr(a.get("jobs"), LIM_JOBS)
            .into_iter()
            .filter(|j| {
                j.as_str().is_some_and(|s| {
                    s.len() == 17 && s.starts_with('j') && s[1..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                })
            })
            .collect();
        let mut uniq: Vec<Value> = Vec::new();
        for j in jobs {
            if !uniq.contains(&j) {
                uniq.push(j);
            }
        }
        let uses = if int_in(a.get("uses"), 0.0, 1e9) {
            a.get("uses").and_then(Value::as_f64).unwrap_or(0.0).max(uniq.len() as f64)
        } else {
            uniq.len() as f64
        };
        asm.push(json!({ "name": it.get("name").cloned().unwrap_or(Value::Null), "type": it.get("type").cloned().unwrap_or(Value::Null), "uses": uses, "jobs": uniq, "last": if iso_ok(a.get("last")) { a.get("last").cloned().unwrap_or(Value::from("")) } else { Value::from("") }, "item": set_item(&it) }));
    }
    out.insert("asm".into(), Value::Array(asm));
    // repeats
    let mut reps: Vec<Value> = Vec::new();
    for r in arr(raw.get("repeats"), LIM_REPEATS) {
        let marks_len = r.get("clip").and_then(|c| c.get("marks")).and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        let items_ok = r.get("clip").and_then(|c| c.get("items")).is_some_and(Value::is_array);
        let ok = truthy(Some(&r))
            && id_ok(r.get("id"))
            && !reps.iter().any(|x| x.get("id") == r.get("id"))
            && !str_of(r.get("name"), LIM_NAME).is_empty()
            && r.get("clip").is_some_and(Value::is_object)
            && marks_len > 0
            && marks_len <= LIM_REPEAT_MARKS
            && items_ok;
        let size = if ok { crate::jv::stringify(r.get("clip").unwrap_or(&Value::Null)).encode_utf16().count() } else { usize::MAX };
        if !ok || size > LIM_REPEAT_BYTES {
            dropped += 1;
            continue;
        }
        reps.push(json!({ "id": r.get("id").cloned().unwrap_or(Value::Null), "name": str_of(r.get("name"), LIM_NAME), "clip": r.get("clip").cloned().unwrap_or(Value::Null), "uses": if int_in(r.get("uses"), 0.0, 1e9) { r.get("uses").cloned().unwrap_or(Value::from(0)) } else { Value::from(0) }, "at": if iso_ok(r.get("at")) { r.get("at").cloned().unwrap_or(Value::from("")) } else { Value::from("") } }));
    }
    out.insert("repeats".into(), Value::Array(reps));
    if raw.get("off") == Some(&Value::Bool(true)) {
        out.insert("off".into(), Value::Bool(true));
    }
    let mut w: Vec<Value> = Vec::new();
    if dropped > 0 {
        w.push(Value::from(crate::i18n::tn("sx.su811.file.dropped", dropped as f64)));
    }
    json!({ "learn": Value::Object(out), "warnings": w })
}

/// The section as the file keeps it; `state` = the takeoff, so this job's assemblies are counted (not when learning is off).
pub fn write_learn(learn: &Value, state: &Value, at: &str) -> Value {
    let mut out = Map::new();
    out.insert("v".into(), Value::from(LEARN_VERSION));
    if learn.get("off") == Some(&Value::Bool(true)) {
        out.insert("off".into(), Value::Bool(true));
    }
    let syms: Vec<Value> = learn
        .get("symbols")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|s| {
            let mut m = s.as_object().cloned().unwrap_or_default();
            let item = m.get("item").and_then(Value::as_object).cloned().unwrap_or_default();
            let tpl = m.get("tpl").and_then(Value::as_object).cloned().unwrap_or_default();
            m.insert("item".into(), Value::Object(item));
            m.insert("tpl".into(), Value::Object(tpl));
            Value::Object(m)
        })
        .collect();
    out.insert("symbols".into(), Value::Array(syms));
    out.insert("sets".into(), learn.get("sets").cloned().unwrap_or(Value::Array(Vec::new())));
    let asm = if learn.get("off") == Some(&Value::Bool(true)) || !truthy(Some(state)) {
        learn.get("asm").cloned().unwrap_or(Value::Array(Vec::new()))
    } else {
        Value::Array(with_job(learn.get("asm").unwrap_or(&Value::Null), state, at))
    };
    out.insert("asm".into(), asm);
    out.insert("repeats".into(), learn.get("repeats").cloned().unwrap_or(Value::Array(Vec::new())));
    Value::Object(out)
}
