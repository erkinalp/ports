//! `prices.js` — price memory from your own jobs (TakeoffCraft 0.8 EG.68). A plain list: for each item name the rates of
//! up to the last 12 jobs. DOM-free, no model, no network: it reads the saved takeoffs (or a past takeoff file) and the
//! page keeps the list in this browser or Studio's storage next to the price Library.
//!
//! `empty_store` / `read_store` / `write_store`; `record_job` (the takeoff's priced, used items become this job's
//! observations; saving again replaces its own); `stats_of` (last, median, min, max); `find` (exact and similar names);
//! `plan` (what the memory would set on the takeoff's items, with units skipped and reported); `forget` / `clear` / `count`.

use crate::jv::{self, n, s};
use serde_json::{Map, Value};
use unicode_normalization::UnicodeNormalization;

pub const NAME_MAX: usize = 200;
pub const OBS_MAX: usize = 12;
pub const NAMES_MAX: usize = 2000;

/// `LIMIT`.
pub const LIMIT: (usize, usize) = (NAMES_MAX, OBS_MAX);

/// `num(v)`: a whole number in [0, 1e13], else 0.
fn num(v: Option<&Value>) -> f64 {
    match jv::int(v) {
        Some(x) if x >= 0.0 && x <= 1e13 => x,
        _ => 0.0,
    }
}

/// The JS string cleanup: control and bidi controls to space, runs of whitespace to one space, trimmed, cut to `max`.
pub(crate) fn clean(inp: &str, max: usize) -> String {
    let replaced: String = inp
        .chars()
        .map(|c| {
            let o = c as u32;
            if o <= 0x1f || (0x7f..=0x9f).contains(&o) || (0x202a..=0x202e).contains(&o) || (0x2066..=0x2069).contains(&o) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut out = String::new();
    let mut space = false;
    for c in replaced.chars() {
        if c.is_whitespace() {
            if !space {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(c);
            space = false;
        }
    }
    let t = cc_m3d::js::trim(&out);
    cc_m3d::js::slice16(t, max)
}

/// `String(v ?? '')`.
fn js_s(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(x)) => jv::num_str(x.as_f64().unwrap_or(f64::NAN)),
        _ => String::new(),
    }
}

/// `keyOf(name)`: lower case, NFKD, no combining marks, letters and digits only, one space between words.
pub fn key_of(name: &str) -> String {
    let lower = jv::lower(name);
    let nfkd: String = lower.nfkd().collect();
    let stripped: String = nfkd.chars().filter(|c| !(0x0300..=0x036f).contains(&(*c as u32))).collect();
    let mut out = String::new();
    let mut space = false;
    for c in stripped.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    cc_m3d::js::trim(&out).to_string()
}

/// `isJobKey`: `/^j[0-9a-f]{16}$/`.
fn job_ok(v: &str) -> bool {
    v.len() == 17 && v.starts_with('j') && v.bytes().skip(1).all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `emptyStore()`.
pub fn empty_store() -> Value {
    let mut m = Map::new();
    m.insert("v".into(), n(1.0));
    m.insert("off".into(), Value::Bool(false));
    m.insert("names".into(), Value::Object(Map::new()));
    Value::Object(m)
}

/// `writeStore(store)` = a deep copy.
pub fn write_store(store: &Value) -> Value {
    store.clone()
}

/// `readStore(json)`: validated both ways (untrusted storage).
pub fn read_store(json: &Value) -> Value {
    let mut out = empty_store();
    let Some(jo) = json.as_object() else { return out };
    if jo.get("v").and_then(Value::as_f64) != Some(1.0) {
        return out;
    }
    if let Some(o) = out.as_object_mut() {
        o.insert("off".into(), Value::Bool(jo.get("off") == Some(&Value::Bool(true))));
    }
    let mut names: Map<String, Value> = Map::new();
    let mut seen = 0usize;
    if let Some(Value::Object(in_names)) = jo.get("names") {
        for (k, r) in in_names {
            if seen >= NAMES_MAX {
                break;
            }
            let Some(ro) = r.as_object() else { continue };
            let name = clean(&js_s(ro.get("name")), NAME_MAX);
            let key = key_of(&name);
            let typ = ro.get("type").and_then(Value::as_str).unwrap_or("");
            if name.is_empty() || key.is_empty() || key != *k || !["linear", "area", "count", "fixed"].contains(&typ) {
                continue;
            }
            let Some(Value::Array(obs_in)) = ro.get("obs") else { continue };
            let start = obs_in.len().saturating_sub(OBS_MAX);
            let mut obs: Vec<Value> = Vec::new();
            for o in obs_in.iter().skip(start) {
                let Some(oo) = o.as_object() else { continue };
                let job = oo.get("job").and_then(Value::as_str).unwrap_or("");
                if !job_ok(job) {
                    continue;
                }
                let mat = num(oo.get("mat"));
                let lab = num(oo.get("lab"));
                if mat == 0.0 && lab == 0.0 {
                    continue;
                }
                let mut om = Map::new();
                om.insert("job".into(), s(job));
                om.insert("at".into(), s(oo.get("at").and_then(Value::as_str).map_or(String::new(), |a| cc_m3d::js::slice16(a, 24))));
                om.insert("mat".into(), n(mat));
                om.insert("lab".into(), n(lab));
                om.insert("waste".into(), n(num(oo.get("waste"))));
                om.insert("unit".into(), s(oo.get("unit").and_then(Value::as_str).map_or(String::new(), |a| cc_m3d::js::slice16(a, 8))));
                obs.push(Value::Object(om));
            }
            if obs.is_empty() {
                continue;
            }
            let unit = match ro.get("unit").and_then(Value::as_str) {
                Some(u) => cc_m3d::js::slice16(u, 8),
                None => obs.last().and_then(|x| x.get("unit")).and_then(Value::as_str).unwrap_or("").to_string(),
            };
            let mut rec = Map::new();
            rec.insert("name".into(), s(name));
            rec.insert("type".into(), s(typ));
            rec.insert("unit".into(), s(unit));
            rec.insert("obs".into(), Value::Array(obs));
            names.insert(k.clone(), Value::Object(rec));
            seen = seen.saturating_add(1);
        }
    }
    if let Some(o) = out.as_object_mut() {
        o.insert("names".into(), Value::Object(names));
    }
    out
}

/// `usedPriced(state)`: priced, and used (a mark, or a typed quantity above zero).
pub fn used_priced(state: &Value) -> Vec<Value> {
    let mut marked: Vec<String> = Vec::new();
    if let Some(Value::Array(marks)) = state.get("marks") {
        for m in marks {
            if let Some(item) = m.get("item").and_then(Value::as_str) {
                marked.push(item.to_string());
            }
        }
    }
    let mut out: Vec<Value> = Vec::new();
    if let Some(Value::Array(items)) = state.get("items") {
        for it in items {
            let mat = num(it.get("mat"));
            let lab = num(it.get("lab"));
            if mat <= 0.0 && lab <= 0.0 {
                continue;
            }
            let id = it.get("id").and_then(Value::as_str).unwrap_or("");
            let given = num(it.get("given"));
            let ty = it.get("type").and_then(Value::as_str).unwrap_or("");
            let qty = num(it.get("qty"));
            if marked.iter().any(|x| x == id) || given > 0.0 || (ty == "fixed" && qty > 0.0) {
                out.push(it.clone());
            }
        }
    }
    out
}

/// What `recordJob` did.
#[derive(Debug, Clone)]
pub struct JobResult {
    pub store: Value,
    pub seen: usize,
    pub changed: usize,
}

/// This takeoff (one job, `job_key` from learn.js: its plan files) becomes observations; saving it again replaces its
/// own. `at` = the time of the save (ISO).
pub fn record_job(store: &Value, state: &Value, job_key: &str, at: &str) -> JobResult {
    let mut out = read_store(&write_store(store));
    let off = out.get("off") == Some(&Value::Bool(true));
    if off || !job_ok(job_key) {
        return JobResult { store: out, seen: 0, changed: 0 };
    }
    let mut seen = 0usize;
    let mut changed = 0usize;
    for it in used_priced(state) {
        let name = js_s(it.get("name"));
        let key = key_of(&name);
        if key.is_empty() {
            continue;
        }
        let ty = js_s(it.get("type"));
        if !out.get("names").and_then(Value::as_object).is_some_and(|n| n.contains_key(&key)) {
            let count = out.get("names").and_then(Value::as_object).map_or(0, |n| n.len());
            if count >= NAMES_MAX {
                continue;
            }
            let mut rec = Map::new();
            rec.insert("name".into(), s(clean(&name, NAME_MAX)));
            rec.insert("type".into(), s(ty.clone()));
            rec.insert("unit".into(), s(js_s(it.get("unit"))));
            rec.insert("obs".into(), Value::Array(Vec::new()));
            if let Some(names) = out.get_mut("names").and_then(Value::as_object_mut) {
                names.insert(key.clone(), Value::Object(rec));
            }
        }
        let Some(rec0) = out.get("names").and_then(Value::as_object).and_then(|n| n.get(&key)).cloned() else { continue };
        if rec0.get("type").and_then(Value::as_str) != Some(ty.as_str()) {
            continue;
        }
        seen = seen.saturating_add(1);
        let mut o = Map::new();
        o.insert("job".into(), s(job_key));
        o.insert("at".into(), s(at));
        o.insert("mat".into(), n(num(it.get("mat"))));
        o.insert("lab".into(), n(num(it.get("lab"))));
        o.insert("waste".into(), n(num(it.get("waste"))));
        o.insert("unit".into(), s(js_s(it.get("unit"))));
        let o_val = Value::Object(o);
        let Some(obs) = out
            .get_mut("names")
            .and_then(Value::as_object_mut)
            .and_then(|n| n.get_mut(&key))
            .and_then(Value::as_object_mut)
            .and_then(|r| r.get_mut("obs"))
            .and_then(Value::as_array_mut)
        else {
            continue;
        };
        let idx = obs.iter().position(|x| x.get("job").and_then(Value::as_str) == Some(job_key));
        if let Some(i) = idx {
            let p = obs.get(i).cloned().unwrap_or(Value::Null);
            let same = ["mat", "lab", "waste", "unit"].iter().all(|k| p.get(*k) == o_val.get(*k));
            if same {
                continue;
            }
            if i < obs.len() {
                obs.remove(i);
            }
        }
        obs.push(o_val);
        changed = changed.saturating_add(1);
        obs.sort_by(|a, b| {
            let x = a.get("at").and_then(Value::as_str).unwrap_or("");
            let y = b.get("at").and_then(Value::as_str).unwrap_or("");
            x.cmp(y)
        });
        while obs.len() > OBS_MAX {
            obs.remove(0);
        }
        if let Some(r) = out.get_mut("names").and_then(Value::as_object_mut).and_then(|n| n.get_mut(&key)).and_then(Value::as_object_mut) {
            r.insert("name".into(), s(clean(&name, NAME_MAX)));
            r.insert("unit".into(), s(js_s(it.get("unit"))));
        }
    }
    JobResult { store: out, seen, changed }
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let m = xs.len() / 2;
    if xs.len() % 2 == 1 {
        xs.get(m).copied().unwrap_or(0.0)
    } else {
        let a = xs.get(m.saturating_sub(1)).copied().unwrap_or(0.0);
        let b = xs.get(m).copied().unwrap_or(0.0);
        cc_m3d::js::round((a + b) / 2.0)
    }
}

/// `statsOf(rec)`: last, median, min, max, jobs, at.
pub fn stats_of(rec: &Value) -> Value {
    let obs = rec.get("obs").and_then(Value::as_array).cloned().unwrap_or_default();
    let last = obs.last().cloned().unwrap_or(Value::Null);
    let mats: Vec<f64> = obs.iter().map(|o| num(o.get("mat"))).collect();
    let labs: Vec<f64> = obs.iter().map(|o| num(o.get("lab"))).collect();
    let wastes: Vec<f64> = obs.iter().map(|o| num(o.get("waste"))).collect();
    let tot: Vec<f64> = obs.iter().map(|o| num(o.get("mat")) + num(o.get("lab"))).collect();
    let min = tot.iter().copied().fold(f64::INFINITY, f64::min);
    let max = tot.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let (min, max) = if tot.is_empty() { (f64::INFINITY, f64::NEG_INFINITY) } else { (min, max) };
    let mut last_o = Map::new();
    last_o.insert("mat".into(), n(num(last.get("mat"))));
    last_o.insert("lab".into(), n(num(last.get("lab"))));
    last_o.insert("waste".into(), n(num(last.get("waste"))));
    last_o.insert("unit".into(), s(js_s(last.get("unit"))));
    let mut med = Map::new();
    med.insert("mat".into(), n(median(mats)));
    med.insert("lab".into(), n(median(labs)));
    med.insert("waste".into(), n(median(wastes)));
    let mut m = Map::new();
    m.insert("last".into(), Value::Object(last_o));
    m.insert("median".into(), Value::Object(med));
    m.insert("min".into(), n(min));
    m.insert("max".into(), n(max));
    m.insert("jobs".into(), n(obs.len() as f64));
    m.insert("at".into(), s(js_s(last.get("at"))));
    Value::Object(m)
}

/// The answer of `find`: the same name and type, and similar names (one name inside the other).
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub exact: Option<Value>,
    pub similar: Vec<Value>,
}

/// `find(store, item)`.
pub fn find(store: &Value, item: &Value) -> Found {
    let key = key_of(&js_s(item.get("name")));
    let names = store.get("names").and_then(Value::as_object);
    let ty = item.get("type").and_then(Value::as_str).unwrap_or("");
    let rec = names.and_then(|n| n.get(&key));
    let exact = rec.filter(|r| r.get("type").and_then(Value::as_str) == Some(ty)).cloned();
    let mut similar: Vec<Value> = Vec::new();
    if exact.is_none() && !key.is_empty() {
        let words: Vec<&str> = key.split(' ').filter(|w| !w.is_empty()).collect();
        if let Some(ns) = names {
            for (k, r) in ns {
                if r.get("type").and_then(Value::as_str) != Some(ty) || *k == key {
                    continue;
                }
                let w: Vec<&str> = k.split(' ').filter(|x| !x.is_empty()).collect();
                let a = words.iter().all(|x| w.contains(x));
                let b = w.iter().all(|x| words.contains(x));
                if (a || b) && words.len().min(w.len()) >= 1 {
                    similar.push(r.clone());
                }
                if similar.len() >= 3 {
                    break;
                }
            }
        }
    }
    Found { exact, similar }
}

/// One item the memory would change, and one it would skip.
#[derive(Debug, Clone)]
pub struct PlanEntry {
    pub id: String,
    pub name: String,
    pub from: String,
    pub exact: bool,
    pub patch: Value,
    pub jobs: f64,
}

/// An item skipped because the remembered unit differs.
#[derive(Debug, Clone)]
pub struct Skipped {
    pub id: String,
    pub name: String,
    pub why: &'static str,
    pub was: String,
    pub is: String,
}

/// `plan(store, items, { mode, only, similar })`: mode "last" | "median"; only "unpriced" | "all"; similar = also use a
/// similar name when there is no exact one.
pub fn plan(store: &Value, items: &[Value], mode: &str, only: &str, similar: bool) -> (Vec<PlanEntry>, Vec<Skipped>) {
    let mut out: Vec<PlanEntry> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();
    for it in items {
        let ty = it.get("type").and_then(Value::as_str).unwrap_or("");
        if ty == "fixed" {
            continue;
        }
        let mat = num(it.get("mat"));
        let lab = num(it.get("lab"));
        if only == "unpriced" && (mat > 0.0 || lab > 0.0) {
            continue;
        }
        let f = find(store, it);
        let rec = match (&f.exact, similar, f.similar.first()) {
            (Some(r), _, _) => Some(r.clone()),
            (None, true, Some(r)) => Some(r.clone()),
            _ => None,
        };
        let Some(rec) = rec else { continue };
        let st = stats_of(&rec);
        let pick = if mode == "median" {
            st.get("median").cloned().unwrap_or(Value::Null)
        } else {
            st.get("last").cloned().unwrap_or(Value::Null)
        };
        let pmat = num(pick.get("mat"));
        let plab = num(pick.get("lab"));
        let pwaste = num(pick.get("waste"));
        let last_unit = js_s(st.get("last").and_then(|x| x.get("unit")));
        let unit = js_s(it.get("unit"));
        if !last_unit.is_empty() && last_unit != unit {
            skipped.push(Skipped { id: js_s(it.get("id")), name: js_s(it.get("name")), why: "unit", was: last_unit, is: unit });
            continue;
        }
        let it_waste = num(it.get("waste"));
        let mut patch = Map::new();
        patch.insert("mat".into(), n(pmat));
        patch.insert("lab".into(), n(plab));
        if it_waste == 0.0 && pwaste > 0.0 {
            patch.insert("waste".into(), n(pwaste));
        }
        let adds_waste = it_waste == 0.0 && pwaste > 0.0;
        if pmat == mat && plab == lab && !adds_waste {
            continue;
        }
        out.push(PlanEntry {
            id: js_s(it.get("id")),
            name: js_s(it.get("name")),
            from: js_s(rec.get("name")),
            exact: f.exact.is_some(),
            patch: Value::Object(patch),
            jobs: st.get("jobs").and_then(Value::as_f64).unwrap_or(0.0),
        });
    }
    (out, skipped)
}

/// `forget(store, key)`.
pub fn forget(store: &Value, key: &str) -> Value {
    let mut out = read_store(&write_store(store));
    if let Some(names) = out.get_mut("names").and_then(Value::as_object_mut) {
        names.remove(key);
    }
    out
}

/// `clear(store)`: every name forgotten; the off switch stays.
pub fn clear(store: &Value) -> Value {
    let mut out = empty_store();
    if let Some(o) = out.as_object_mut() {
        o.insert("off".into(), Value::Bool(store.get("off") == Some(&Value::Bool(true))));
    }
    out
}

/// `count(store)`.
pub fn count(store: &Value) -> usize {
    store.get("names").and_then(Value::as_object).map_or(0, |n| n.len())
}
