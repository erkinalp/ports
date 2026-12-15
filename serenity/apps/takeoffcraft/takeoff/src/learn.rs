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
