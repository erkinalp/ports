//! cam-pattern.js — the same part at more places (0.15 MW.727, "Pattern of the setup"), the part slice PAR-003 needs:
//! the setup's pattern table
//! `{kind 'grid' | 'list', nx, ny, dx, dy, list [[x, y]…], order 'op' | 'place', off [index…]}` (absent = one place),
//! its untrusted reader [`clean_pattern`] and [`places_of`]. Offsets are in the setup's work plane (X and Y of the
//! program, square to the tool axis); the first place is always the part where it stands (0, 0). The program copier
//! (`parsePlaces`, `shiftMove`, `placeSections`, `placeProblems`, `placedModel`, `placedCell`) remains for a later slice.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;

/// Limits: grid count per axis, places in all, span in mm, cells for the simulation grid.
pub const PATTERN_LIMITS: (f64, f64, f64, f64) = (50.0, 200.0, 5000.0, 1e6);

fn range(what: &str) -> String {
    t("mfg.study.range", &[("what", F::S(what.to_string()))])
}
fn num(v: Option<&Value>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match v.and_then(|x| jv::as_num(Some(x))) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        _ => Err(range(what)),
    }
}
fn nullish_or(j: &Value, k: &str, default: f64) -> Value {
    match j.get(k) {
        None | Some(Value::Null) => jv::num(default),
        Some(v) => v.clone(),
    }
}

/// `cleanPattern(j)`: a setup's pattern from untrusted data → the cleaned pattern (throws with words out of range).
pub fn clean_pattern(j: Option<&Value>) -> Result<Value, String> {
    let Some(j) = j.filter(|v| jv::is_obj_like(Some(v))) else { return Err(range("pattern")) };
    let list = j.get("list");
    let nx = num(Some(&nullish_or(j, "nx", 1.0)), 1.0, PATTERN_LIMITS.0, "pattern.nx")?;
    let ny = num(Some(&nullish_or(j, "ny", 1.0)), 1.0, PATTERN_LIMITS.0, "pattern.ny")?;
    let dx = num(Some(&nullish_or(j, "dx", 0.0)), -PATTERN_LIMITS.2, PATTERN_LIMITS.2, "pattern.dx")?;
    let dy = num(Some(&nullish_or(j, "dy", 0.0)), -PATTERN_LIMITS.2, PATTERN_LIMITS.2, "pattern.dy")?;
    let kind = if jv::is_str(j.get("kind"), "list") { "list" } else { "grid" };
    let order = if jv::is_str(j.get("order"), "place") { "place" } else { "op" };
    if !js::is_integer(nx) || !js::is_integer(ny) {
        return Err(range("pattern.count"));
    }
    let mut places: Vec<Value> = Vec::new();
    if let Some(lv) = list {
        let Some(arr) = lv.as_array().filter(|a| js::f(a.len()) <= PATTERN_LIMITS.1) else {
            return Err(t("mfg.pattern.err.many", &[("n", F::N(PATTERN_LIMITS.1))]));
        };
        for q in arr {
            let Some(pair) = q.as_array().filter(|p| p.len() == 2) else { return Err(range("pattern.list")) };
            let x = num(Some(&pair[0]), -PATTERN_LIMITS.2, PATTERN_LIMITS.2, "pattern.list")?;
            let y = num(Some(&pair[1]), -PATTERN_LIMITS.2, PATTERN_LIMITS.2, "pattern.list")?;
            places.push(jv::pt2([x, y]));
        }
    }
    let mut out = jv::obj(vec![
        ("kind", kind.into()),
        ("nx", jv::num(nx)),
        ("ny", jv::num(ny)),
        ("dx", jv::num(dx)),
        ("dy", jv::num(dy)),
        ("list", Value::Array(places)),
        ("order", order.into()),
        ("off", Value::Array(vec![])),
    ]);
    if kind == "grid" {
        if nx * ny > PATTERN_LIMITS.1 {
            return Err(t("mfg.pattern.err.many", &[("n", F::N(PATTERN_LIMITS.1))]));
        }
        if (nx > 1.0 && dx == 0.0) || (ny > 1.0 && dy == 0.0) {
            return Err(t("mfg.pattern.err.zero", &[]));
        }
        if ((nx - 1.0) * dx).abs() > PATTERN_LIMITS.2 || ((ny - 1.0) * dy).abs() > PATTERN_LIMITS.2 {
            return Err(t("mfg.pattern.err.span", &[("n", F::N(PATTERN_LIMITS.2))]));
        }
    }
    let n = offsets_of(&out).len();
    if js::f(n) > PATTERN_LIMITS.1 {
        return Err(t("mfg.pattern.err.many", &[("n", F::N(PATTERN_LIMITS.1))]));
    }
    if let Some(off) = j.get("off").and_then(Value::as_array) {
        let mut seen: Vec<usize> = Vec::new();
        for i in off {
            if let Some(v) = i.as_f64()
                && js::is_integer(v)
                && v >= 0.0
                && js::f(n) > v
            {
                let idx = js::i64_of(v) as usize;
                if !seen.contains(&idx) {
                    seen.push(idx);
                }
            }
        }
        seen.sort_unstable();
        if seen.len() >= n {
            seen.retain(|i| *i != 0);
        }
        jv::set(&mut out, "off", Value::Array(seen.into_iter().map(Value::from).collect()));
    }
    Ok(out)
}

/// Every place's offset, the first (0, 0) always first; a typed place given twice counts once.
fn offsets_of(p: &Value) -> Vec<[f64; 2]> {
    if jv::is_str(p.get("kind"), "grid") {
        let nx = jv::n(p, "nx");
        let ny = jv::n(p, "ny");
        let dx = jv::n(p, "dx");
        let dy = jv::n(p, "dy");
        let mut out = Vec::new();
        let mut j = 0.0;
        while j < ny {
            let mut i = 0.0;
            while i < nx {
                out.push([i * dx + 0.0, j * dy + 0.0]);
                i += 1.0;
            }
            j += 1.0;
        }
        return out;
    }
    let mut out = vec![[0.0, 0.0]];
    let mut seen: Vec<String> = vec!["0,0".to_string()];
    for q in jv::arr(p.get("list")) {
        let Some(pair) = q.as_array().filter(|a| a.len() == 2) else { continue };
        let (Some(x), Some(y)) = (pair[0].as_f64(), pair[1].as_f64()) else { continue };
        let (x, y) = (x + 0.0, y + 0.0);
        let key = format!("{},{}", js::num_str(x), js::num_str(y));
        if !seen.contains(&key) {
            seen.push(key);
            out.push([x, y]);
        }
    }
    out
}

/// `placesOf(pattern)`: `[{n (1-based), x, y, on}]`.
pub fn places_of(pattern: &Value) -> Vec<Value> {
    let off: Vec<usize> = jv::arr(pattern.get("off")).iter().filter_map(|v| v.as_f64().and_then(|x| js::idx(x))).collect();
    offsets_of(pattern)
        .iter()
        .enumerate()
        .map(|(i, [x, y])| {
            jv::obj(vec![("n", jv::num(js::f(i + 1))), ("x", jv::num(*x)), ("y", jv::num(*y)), ("on", Value::Bool(!off.contains(&i)))])
        })
        .collect()
}
