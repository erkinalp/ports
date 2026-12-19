//! gis-symbology.js — symbology by attribute: class breaks (equal interval, quantile, Jenks natural breaks), colour ramps
//! readable with colour blindness, point sizes, the compiled classes for the plan and the cleaned project symbology.

#![allow(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::collapsible_if,
    clippy::redundant_closure,
    clippy::redundant_closure_for_method_calls,
    clippy::map_unwrap_or,
    clippy::only_used_in_recursion,
    clippy::needless_pass_by_ref_mut,
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::nonminimal_bool,
    clippy::manual_range_contains,
    clippy::unnecessary_map_or,
    clippy::option_if_let_else,
    clippy::needless_range_loop,
    clippy::comparison_chain,
    clippy::manual_find,
    clippy::manual_contains,
    clippy::let_and_return,
    clippy::needless_return,
    clippy::match_like_matches_macro,
    clippy::bool_comparison,
    clippy::len_zero
)]

use crate::js::{arr, numf};
use serde_json::{Map, Value, json};

pub const MODES: [&str; 3] = ["single", "categorized", "graduated"];
pub const METHODS: [&str; 3] = ["equal", "quantile", "natural"];
pub const MAX_CLASSES: usize = 9;
pub const MAX_CATEGORIES: usize = 12;
pub const NO_VALUE: &str = "#8c8c8c";
pub const OTHER: &str = "#6e6e6e";
const NATURAL_CAP: usize = 1500;

pub const RAMPS: [(&str, &str, &[&str]); 5] = [
    ("viridis", "seq", &["#440154", "#3b528b", "#21918c", "#5ec962", "#fde725"]),
    ("cividis", "seq", &["#00204d", "#414d6b", "#7c7b78", "#bcaf6f", "#ffea46"]),
    ("blues", "seq", &["#eff3ff", "#bdd7e7", "#6baed6", "#3182bd", "#08519c"]),
    ("rdbu", "div", &["#b2182b", "#ef8a62", "#f7f7f7", "#67a9cf", "#2166ac"]),
    ("okabe", "cat", &["#0072b2", "#e69f00", "#009e73", "#cc79a7", "#56b4e9", "#d55e00", "#f0e442", "#000000"]),
];
pub fn ramp_ids() -> Vec<&'static str> {
    RAMPS.iter().map(|r| r.0).collect()
}
fn ramp_of(id: &str) -> (&'static str, &'static [&'static str]) {
    RAMPS.iter().find(|r| r.0 == id).map_or((RAMPS[0].1, RAMPS[0].2), |r| (r.1, r.2))
}
fn hex(h: &str) -> [f64; 3] {
    let s = h.trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return [0.0, 0.0, 0.0];
    }
    let n = u32::from_str_radix(s, 16).unwrap_or(0);
    [f64::from((n >> 16) & 255), f64::from((n >> 8) & 255), f64::from(n & 255)]
}
fn to_hex(c: [f64; 3]) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        c[0].round().clamp(0.0, 255.0) as u32,
        c[1].round().clamp(0.0, 255.0) as u32,
        c[2].round().clamp(0.0, 255.0) as u32
    )
}
pub fn lerp_hex(a: &str, b: &str, t: f64) -> String {
    let (x, y) = (hex(a), hex(b));
    to_hex([x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t, x[2] + (y[2] - x[2]) * t])
}
fn along(stops: &[&str], t: f64) -> String {
    let p = t.clamp(0.0, 1.0) * (stops.len() as f64 - 1.0);
    let i = ((stops.len() as f64 - 2.0).min(p.floor()) as usize).min(stops.len().saturating_sub(2));
    lerp_hex(stops.get(i).copied().unwrap_or("#000000"), stops.get(i + 1).copied().unwrap_or("#000000"), p - i as f64)
}
/// `rampColors(id, n, reverse)`.
pub fn ramp_colors(id: &str, n: usize, reverse: bool) -> Vec<String> {
    let (kind, stops) = ramp_of(id);
    let mut out: Vec<String> = if kind == "cat" {
        (0..n).map(|i| stops[i % stops.len()].to_string()).collect()
    } else {
        (0..n).map(|i| if n == 1 { along(stops, 0.5) } else { along(stops, i as f64 / (n - 1) as f64) }).collect()
    };
    if reverse {
        out.reverse();
    }
    out
}
fn lin(v: f64) -> f64 {
    let x = v / 255.0;
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}
fn gam(v: f64) -> f64 {
    let x = v.clamp(0.0, 1.0);
    255.0 * if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}
pub fn luminance(h: &str) -> f64 {
    let c = hex(h);
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}
pub const CVD_KINDS: [&str; 3] = ["protan", "deutan", "tritan"];
const CVD: [[[f64; 3]; 3]; 3] = [
    [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
    [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
    [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
];
pub fn cvd_simulate(h: &str, kind: &str) -> String {
    let Some(idx) = CVD_KINDS.iter().position(|k| *k == kind) else { return to_hex(hex(h)) };
    let m = CVD[idx];
    let c = [lin(hex(h)[0]), lin(hex(h)[1]), lin(hex(h)[2])];
    to_hex([
        gam(m[0][0] * c[0] + m[0][1] * c[1] + m[0][2] * c[2]),
        gam(m[1][0] * c[0] + m[1][1] * c[1] + m[1][2] * c[2]),
        gam(m[2][0] * c[0] + m[2][1] * c[1] + m[2][2] * c[2]),
    ])
}

/// The finite numbers of a value list.
fn finite(values: &[Value]) -> Vec<f64> {
    values.iter().filter_map(|v| v.as_f64().filter(|x| x.is_finite())).collect()
}
pub fn equal_interval(values: &[Value], k: usize) -> Vec<f64> {
    let v = finite(values);
    if v.is_empty() {
        return Vec::new();
    }
    let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if lo == hi {
        return vec![lo, hi];
    }
    let k = k.max(1);
    (0..=k).map(|i| if i == k { hi } else { lo + (hi - lo) * i as f64 / k as f64 }).collect()
}
pub fn quantile(values: &[Value], k: usize) -> Vec<f64> {
    let mut s = finite(values);
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len();
    if n == 0 {
        return Vec::new();
    }
    let k = k.max(1);
    let mut out = vec![s[0]];
    for i in 1..k {
        let p = (i as f64 / k as f64) * (n as f64 - 1.0);
        let lo = p.floor() as usize;
        let f = p - lo as f64;
        out.push(if lo + 1 < n { s[lo] + (s[lo + 1] - s[lo]) * f } else { s[lo.min(n - 1)] });
    }
    out.push(s[n - 1]);
    let mut dedup: Vec<f64> = Vec::new();
    for x in out {
        if dedup.last().is_none_or(|p| x > *p) {
            dedup.push(x);
        }
    }
    dedup
}
/// `naturalBreaks(values, k)` → (breaks, approx).
pub fn natural_breaks(values: &[Value], k: usize) -> (Vec<f64>, bool) {
    let mut s = finite(values);
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if s.is_empty() {
        return (Vec::new(), false);
    }
    let mut uniq: Vec<f64> = Vec::new();
    for x in &s {
        if uniq.last().is_none_or(|p| (*p - *x).abs() > 1e-12) {
            uniq.push(*x);
        }
    }
    if uniq.len() <= k.max(1) {
        return if uniq.len() == 1 { (vec![uniq[0], uniq[0]], false) } else { (uniq, false) };
    }
    let mut approx = false;
    if s.len() > NATURAL_CAP {
        let keep: Vec<f64> =
            (0..NATURAL_CAP).map(|i| s[((i * (s.len() - 1)) as f64 / (NATURAL_CAP - 1) as f64).round() as usize]).collect();
        s = keep;
        approx = true;
    }
    let n = s.len();
    let mut pre = vec![0.0; n + 1];
    let mut pre2 = vec![0.0; n + 1];
    for i in 0..n {
        pre[i + 1] = pre[i] + s[i];
        pre2[i + 1] = pre2[i] + s[i] * s[i];
    }
    let cost = |i: usize, j: usize| -> f64 {
        let c = (j - i + 1) as f64;
        let sum = pre.get(j + 1).copied().unwrap_or(0.0) - pre.get(i).copied().unwrap_or(0.0);
        pre2.get(j + 1).copied().unwrap_or(0.0) - pre2.get(i).copied().unwrap_or(0.0) - (sum * sum) / c
    };
    let kk = k.max(1).min(uniq.len());
    let mut prev: Vec<f64> = (0..n).map(|j| cost(0, j)).collect();
    let mut cut: Vec<Vec<usize>> = Vec::new();
    for c in 2..=kk {
        let mut cur = vec![f64::INFINITY; n];
        let mut at = vec![0usize; n];
        for j in c - 1..n {
            for i in c - 1..=j {
                let pv = prev.get(i.wrapping_sub(1)).copied().unwrap_or(f64::INFINITY);
                let v = pv + cost(i, j);
                if v < cur[j] {
                    cur[j] = v;
                    at[j] = i;
                }
            }
        }
        cut.push(at);
        prev = cur;
    }
    let mut ub: Vec<f64> = Vec::new();
    let mut j = n - 1;
    for c in (1..=kk).rev() {
        ub.push(s[j]);
        if c > 1 {
            let at = cut.get(c - 2);
            let ni = at.and_then(|a| a.get(j)).copied().unwrap_or(1);
            j = ni.saturating_sub(1);
        }
    }
    ub.reverse();
    let mut out = vec![s[0]];
    out.extend(ub);
    let mut dedup: Vec<f64> = Vec::new();
    for x in out {
        if dedup.last().is_none_or(|p| x > *p) {
            dedup.push(x);
        }
    }
    (dedup, approx)
}
pub fn classify(values: &[Value], method: &str, k: usize) -> (Vec<f64>, bool) {
    let k = if k == 0 { 5 } else { k }.clamp(2, MAX_CLASSES);
    match method {
        "natural" => natural_breaks(values, k),
        "quantile" => (quantile(values, k), false),
        _ => (equal_interval(values, k), false),
    }
}
pub fn class_index(v: Option<f64>, breaks: &[f64]) -> i32 {
    let Some(v) = v.filter(|x| x.is_finite()) else { return -1 };
    if breaks.len() < 2 || v < breaks[0] || v > breaks[breaks.len() - 1] {
        return -1;
    }
    let (mut lo, mut hi) = (1usize, breaks.len() - 1);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if v <= breaks[mid] { hi = mid } else { lo = mid + 1 }
    }
    i32::try_from(lo - 1).unwrap_or(-1)
}
pub fn defaults() -> Value {
    json!({ "mode": "single", "field": "", "ramp": "viridis", "method": "quantile", "classes": 5, "reverse": false, "sizeField": "", "sizeMin": 0.6, "sizeMax": 3, "fill": false, "legend": true })
}
pub fn fmt(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    let a = v.abs();
    if a >= 1e6 || (a != 0.0 && a < 1e-4) {
        return format!("{v:.3e}");
    }
    if v == 0.0 {
        return "0".into();
    }
    let exp = a.log10().floor() as i32;
    let dec = (5 - exp).max(0) as usize;
    let s = format!("{:.*}", dec, v);
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
fn key_of(v: Option<&Value>) -> Option<String> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()).map(|_| n.to_string()),
        Some(v) => Some(crate::js::to_js_string(v)),
    }
}
fn field_of<'a>(fields: &'a Value, name: &str) -> Option<&'a Value> {
    arr(Some(fields)).iter().find(|f| f.get("name").and_then(Value::as_str) == Some(name))
}

/// `compile(layer, features, base)` → the per-feature class numbers, the classes, sizes and the base colour.
pub fn compile(layer: &Value, features: &[Value], base: &str) -> Value {
    let sym = layer.get("symbology").filter(|s| s.is_object()).cloned().unwrap_or(Value::Null);
    let pick = |k: &str| sym.get(k).cloned().unwrap_or_else(|| defaults().get(k).cloned().unwrap_or(Value::Null));
    let n = features.len();
    let fields = layer.get("fields").cloned().unwrap_or(Value::Array(Vec::new()));
    let geom = layer.get("geom").and_then(Value::as_str).unwrap_or("");
    let sym_field = crate::js::string_of(Some(&pick("field")));
    let field = field_of(&fields, &sym_field).cloned();
    let mut class_of = vec![-1i64; n];
    let mut size: Option<Vec<f64>> = None;
    let mut size_range: Option<Value> = None;
    let mut classes: Vec<Value> = Vec::new();
    let mut mode = "single".to_string();
    let mut out_field = String::new();
    let mut note = String::new();
    let mut breaks_out: Option<Vec<f64>> = None;
    // point size by a number field
    let sf_name = crate::js::string_of(Some(&pick("sizeField")));
    let sf = if geom == "pt" && !sf_name.is_empty() {
        fields
            .as_array()
            .and_then(|a| {
                a.iter().find(|f| {
                    f.get("name").and_then(Value::as_str) == Some(sf_name.as_str())
                        && f.get("type").and_then(Value::as_str) == Some("number")
                })
            })
            .cloned()
    } else {
        None
    };
    if let Some(sf) = sf {
        let name = crate::js::string_of(sf.get("name"));
        let vals: Vec<Option<f64>> =
            features.iter().map(|f| f.get("p").and_then(|p| p.get(&name)).and_then(Value::as_f64).filter(|x| x.is_finite())).collect();
        let lo = vals.iter().flatten().copied().fold(f64::INFINITY, f64::min);
        let hi = vals.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
        let smin = numf(Some(&pick("sizeMin")));
        let smax = numf(Some(&pick("sizeMax")));
        let sizes: Vec<f64> = vals
            .iter()
            .map(|v| match v {
                Some(x) if hi > lo => smin + (smax - smin) * (*x - lo) / (hi - lo),
                Some(_) => (smin + smax) / 2.0,
                None => smin,
            })
            .collect();
        size = Some(sizes);
        size_range = Some(json!({ "field": name, "min": crate::js::jnum(lo), "max": crate::js::jnum(hi) }));
    }
    let mode_in = crate::js::string_of(Some(&pick("mode")));
    let ramp_in = crate::js::string_of(Some(&pick("ramp")));
    let reverse = pick("reverse") == Value::Bool(true);
    if mode_in == "categorized"
        && let Some(fd) = &field
    {
        let fname = crate::js::string_of(fd.get("name"));
        let mut count: Vec<(String, usize)> = Vec::new();
        for f in features {
            if let Some(k) = key_of(f.get("p").and_then(|p| p.get(&fname))) {
                match count.iter_mut().find(|(kk, _)| *kk == k) {
                    Some((_, c)) => *c += 1,
                    None => count.push((k, 1)),
                }
            }
        }
        let mut ranked = count;
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let (kind, stops) = ramp_of(&ramp_in);
        let room = if kind == "cat" { stops.len() } else { MAX_CATEGORIES };
        let hidden = ranked.len().saturating_sub(if ranked.len() > room { room.saturating_sub(1) } else { ranked.len() });
        if ranked.len() > room {
            ranked.truncate(room.saturating_sub(1));
        }
        let is_num = fd.get("type").and_then(Value::as_str) == Some("number");
        ranked.sort_by(|a, b| {
            if is_num {
                crate::js::numf(Some(&Value::String(a.0.clone())))
                    .partial_cmp(&crate::js::numf(Some(&Value::String(b.0.clone()))))
                    .unwrap_or(std::cmp::Ordering::Equal)
            } else {
                a.0.cmp(&b.0)
            }
        });
        let colors = ramp_colors(&ramp_in, ranked.len(), reverse);
        let mut other: Option<usize> = None;
        let mut none_idx: Option<usize> = None;
        for (k, c) in &ranked {
            let j = classes.len();
            classes.push(json!({ "label": k, "color": colors.get(j).cloned().unwrap_or_default(), "count": c }));
            let fname_ref = fname.clone();
            for (i, f) in features.iter().enumerate() {
                if key_of(f.get("p").and_then(|p| p.get(&fname_ref))) == Some(k.clone()) {
                    class_of[i] = j as i64;
                }
            }
        }
        for (i, f) in features.iter().enumerate() {
            let key = key_of(f.get("p").and_then(|p| p.get(&fname)));
            if key.is_none() {
                let idx = *none_idx.get_or_insert_with(|| {
                    let j = classes.len();
                    classes.push(json!({ "label": "", "color": NO_VALUE, "count": 0, "kind": "none" }));
                    j
                });
                if let Some(c) = classes.get_mut(idx) {
                    let old = c.get("count").and_then(Value::as_u64).unwrap_or(0);
                    c["count"] = json!(old + 1);
                }
                class_of[i] = idx as i64;
            } else if class_of[i] < 0 {
                let idx = *other.get_or_insert_with(|| {
                    let j = classes.len();
                    classes.push(json!({ "label": "", "color": OTHER, "count": 0, "kind": "other", "n": hidden }));
                    j
                });
                if let Some(c) = classes.get_mut(idx) {
                    let old = c.get("count").and_then(Value::as_u64).unwrap_or(0);
                    c["count"] = json!(old + 1);
                }
                class_of[i] = idx as i64;
            }
        }
        mode = "categorized".into();
        out_field = fname;
        if hidden > 0 {
            note = "other".into();
        }
    } else if mode_in == "graduated"
        && let Some(fd) = &field
        && fd.get("type").and_then(Value::as_str) == Some("number")
    {
        let fname = crate::js::string_of(fd.get("name"));
        let vals: Vec<Value> = features.iter().filter_map(|f| f.get("p").and_then(|p| p.get(&fname)).cloned()).collect();
        let method = crate::js::string_of(Some(&pick("method")));
        let k = usize::try_from(pick("classes").as_f64().unwrap_or(5.0).round().clamp(2.0, MAX_CLASSES as f64) as i64).unwrap_or(5);
        let (breaks, approx) = classify(&vals, &method, k);
        if breaks.len() >= 2 {
            let kk = breaks.len() - 1;
            let colors = ramp_colors(&ramp_in, kk, reverse);
            for j in 0..kk {
                classes.push(json!({ "label": "", "lo": crate::js::jnum(breaks[j]), "hi": crate::js::jnum(breaks[j + 1]), "color": colors.get(j).cloned().unwrap_or_default(), "count": 0 }));
            }
            let mut none_idx: Option<usize> = None;
            for (i, f) in features.iter().enumerate() {
                let v = f.get("p").and_then(|p| p.get(&fname)).and_then(Value::as_f64);
                let j = class_index(v, &breaks);
                if j < 0 {
                    let idx = *none_idx.get_or_insert_with(|| {
                        let j = classes.len();
                        classes.push(json!({ "label": "", "color": NO_VALUE, "count": 0, "kind": "none" }));
                        j
                    });
                    if let Some(c) = classes.get_mut(idx) {
                        let old = c.get("count").and_then(Value::as_u64).unwrap_or(0);
                        c["count"] = json!(old + 1);
                    }
                    class_of[i] = idx as i64;
                } else {
                    let idx = usize::try_from(j).unwrap_or(0);
                    if let Some(c) = classes.get_mut(idx) {
                        let old = c.get("count").and_then(Value::as_u64).unwrap_or(0);
                        c["count"] = json!(old + 1);
                    }
                    class_of[i] = j as i64;
                }
            }
            for j in 0..kk {
                let label = format!("{} – {}", fmt(breaks[j]), fmt(breaks[j + 1]));
                if let Some(c) = classes.get_mut(j) {
                    c["label"] = json!(label);
                }
            }
            mode = "graduated".into();
            out_field = fname;
            breaks_out = Some(breaks);
            if approx {
                note = "approx".into();
            }
        }
    }
    let fill = pick("fill") == Value::Bool(true) && geom == "pg";
    let legend = pick("legend") != Value::Bool(false);
    let mut out = Map::new();
    out.insert("mode".into(), Value::String(mode.clone()));
    out.insert("classes".into(), if mode == "single" { json!([]) } else { Value::Array(classes) });
    out.insert("classOf".into(), json!(if mode == "single" { vec![-1i64; n] } else { class_of }));
    out.insert("size".into(), size.map(|s| json!(s)).unwrap_or(Value::Null));
    if let Some(r) = size_range {
        out.insert("sizeRange".into(), r);
    }
    out.insert("fill".into(), Value::Bool(fill));
    out.insert("legend".into(), Value::Bool(legend));
    out.insert("field".into(), Value::String(out_field));
    out.insert("note".into(), Value::String(note));
    if let Some(b) = breaks_out {
        out.insert("breaks".into(), json!(b));
    }
    out.insert("base".into(), Value::String(base.into()));
    Value::Object(out)
}

/// `cleanSymbology(raw, fields)` → the checked object | null.
pub fn clean_symbology(raw: Option<&Value>, fields: &Value) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object() && !r.is_array())?;
    let d = defaults();
    let mut out = Map::new();
    let find = |name: &str| field_of(fields, name).cloned();
    let mode_in = raw.get("mode").and_then(Value::as_str).filter(|m| MODES.contains(m)).unwrap_or("single");
    let f = raw.get("field").and_then(Value::as_str).and_then(find);
    let mode = if mode_in == "categorized" && f.is_some() {
        "categorized"
    } else if mode_in == "graduated" && f.as_ref().and_then(|f| f.get("type")).and_then(Value::as_str) == Some("number") {
        "graduated"
    } else {
        "single"
    };
    out.insert("mode".into(), Value::String(mode.into()));
    out.insert(
        "field".into(),
        Value::String(if mode == "single" {
            String::new()
        } else {
            f.as_ref().and_then(|f| f.get("name")).and_then(Value::as_str).unwrap_or("").to_string()
        }),
    );
    let ramp = raw
        .get("ramp")
        .and_then(Value::as_str)
        .filter(|r| ramp_ids().contains(r))
        .map(str::to_string)
        .unwrap_or_else(|| if mode == "categorized" { "okabe".into() } else { "viridis".into() });
    out.insert("ramp".into(), Value::String(ramp));
    let method = raw.get("method").and_then(Value::as_str).filter(|m| METHODS.contains(m)).unwrap_or("quantile");
    out.insert("method".into(), Value::String(method.into()));
    let num =
        |v: Option<&Value>, lo: f64, hi: f64, dv: f64| v.and_then(Value::as_f64).filter(|x| x.is_finite()).map_or(dv, |x| x.clamp(lo, hi));
    out.insert("classes".into(), json!(num(raw.get("classes"), 2.0, MAX_CLASSES as f64, 5.0).trunc()));
    out.insert("reverse".into(), Value::Bool(raw.get("reverse") == Some(&Value::Bool(true))));
    let sz =
        raw.get("sizeField").and_then(Value::as_str).and_then(find).filter(|f| f.get("type").and_then(Value::as_str) == Some("number"));
    out.insert(
        "sizeField".into(),
        Value::String(sz.as_ref().and_then(|f| f.get("name")).and_then(Value::as_str).unwrap_or("").to_string()),
    );
    let smin = num(raw.get("sizeMin"), 0.2, 6.0, 0.6);
    let mut smax = num(raw.get("sizeMax"), 0.2, 10.0, 3.0);
    if smax < smin {
        smax = smin;
    }
    out.insert("sizeMin".into(), crate::js::jnum(smin));
    out.insert("sizeMax".into(), crate::js::jnum(smax));
    out.insert("fill".into(), Value::Bool(raw.get("fill") == Some(&Value::Bool(true))));
    out.insert("legend".into(), Value::Bool(raw.get("legend") != Some(&Value::Bool(false))));
    if mode == "single"
        && out.get("sizeField").and_then(Value::as_str).unwrap_or("").is_empty()
        && out.get("fill") != Some(&Value::Bool(true))
    {
        return None;
    }
    let _ = d;
    Some(Value::Object(out))
}
