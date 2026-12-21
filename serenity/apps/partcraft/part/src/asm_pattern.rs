//! asm-pattern.js — component patterns in an assembly (0.13 MW.9; 0.14 MW.232 path patterns; 0.14 MW.557 rows):
//! one source part repeated along a line (with an optional second direction and left-out grid places), around an axis
//! or along a path; the copies are ordinary instances marked `pat`, each placed from the source. Ported: `patternOf`,
//! `patternQty`, `stepOf`, `otherAxis`, `rowsOf`, `gridTotal`, `cellsOf`, `pathFit`, `pathAt`, `patternMatrix`,
//! `addPattern`, `editPattern`, `syncPathPatterns`, `breakPattern`, `deletePattern`, `patternDrop`, `placePatterns`,
//! `readPatterns` and `isCopy`.

use crate::asm;
use crate::asm_path::{self, WorldPath};
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::vec::{self as v, M4, V3};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

pub const MAX_COUNT: f64 = 500.0;
pub const MAX_PATTERNS: usize = 200;

const IDENT: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

pub fn axes() -> Value {
    jv::obj(vec![
        ("x", jv::nums(&[1.0, 0.0, 0.0])),
        ("y", jv::nums(&[0.0, 1.0, 0.0])),
        ("z", jv::nums(&[0.0, 0.0, 1.0])),
        ("-x", jv::nums(&[-1.0, 0.0, 0.0])),
        ("-y", jv::nums(&[0.0, -1.0, 0.0])),
        ("-z", jv::nums(&[0.0, 0.0, -1.0])),
    ])
}

fn fnum(v: Option<&Value>) -> bool {
    jv::finite(v).is_some_and(|x| x.abs() < 1e9)
}

fn is_vec(v: Option<&Value>) -> bool {
    v.and_then(Value::as_array).is_some_and(|a| a.len() == 3 && a.iter().all(|x| fnum(Some(x))))
}

fn as_vec3(v: Option<&Value>) -> V3 {
    let a = jv::arr(v);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}

fn unit(d: V3) -> Option<V3> {
    let l = js::hypot3(d[0], d[1], d[2]);
    if l > 0.0 { Some([d[0] / l, d[1] / l, d[2] / l]) } else { None }
}

fn clean(v: Option<&Value>, max: usize) -> String {
    js::slice16(&js::trim(&js::strip_ctrl(&js::str_of(v))), max)
}

fn by_id<'a>(asm: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("instances")).iter().find(|i| i.get("id").and_then(Value::as_str) == Some(id))
}

fn m4_from(v: Option<&Value>) -> M4 {
    let a = jv::arr(v);
    let mut m = [f64::NAN; 16];
    for (i, x) in m.iter_mut().enumerate() {
        *x = jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    }
    m
}

fn next_seq(asm: &mut Value) -> f64 {
    let n = jv::as_num(asm.get("seq")).unwrap_or(f64::NAN);
    jv::set(asm, "seq", jv::num(n + 1.0));
    n
}

fn same_value_zero(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
            x == y || (x.is_nan() && y.is_nan())
        }
        _ => jv::strict_eq(Some(a), Some(b)),
    }
}

fn dedupe_values(xs: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for x in xs {
        if !out.iter().any(|y| same_value_zero(x, y)) {
            out.push(x.clone());
        }
    }
    out
}

fn num_cmp(a: &Value, b: &Value) -> Ordering {
    let d = cc_cad::js::to_number_opt(Some(a)) - cc_cad::js::to_number_opt(Some(b));
    if d.is_nan() {
        Ordering::Equal
    } else if d < 0.0 {
        Ordering::Less
    } else if d > 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

fn pattern_index_of_instance(asm: &Value, inst_id: &str) -> Option<usize> {
    jv::arr(asm.get("patterns")).iter().position(|p| {
        p.get("source").and_then(Value::as_str) == Some(inst_id) || jv::arr(p.get("copies")).iter().any(|c| c.as_str() == Some(inst_id))
    })
}

fn pattern_index_of_id(asm: &Value, id: &str) -> Option<usize> {
    jv::arr(asm.get("patterns")).iter().position(|p| p.get("id").and_then(Value::as_str) == Some(id))
}

/// `patternOf(asm, instId)`: the pattern whose source or copy is this instance, or null.
pub fn pattern_of(asm: &Value, inst_id: &str) -> Value {
    pattern_index_of_instance(asm, inst_id).and_then(|i| jv::arr(asm.get("patterns")).get(i).cloned()).unwrap_or(Value::Null)
}

/// `patternQty(asm, pid)`: how many instances of a part are copies of a pattern.
pub fn pattern_qty(asm: &Value, pid: &str) -> usize {
    jv::arr(asm.get("instances")).iter().filter(|i| i.get("part").and_then(Value::as_str) == Some(pid) && jv::truthy(i.get("pat"))).count()
}

/// `stepOf(p)`: step between neighbours of a circular pattern, in degrees.
pub fn step_of(p: &Value) -> f64 {
    let angle = jv::as_num(p.get("angle")).unwrap_or(f64::NAN);
    let count = jv::as_num(p.get("count")).unwrap_or(f64::NAN);
    if angle >= 360.0 { 360.0 / count } else { angle / (count - 1.0) }
}

/// `otherAxis(dir)`: the assembly axis (Z, Y, X) that turns furthest from the given direction.
pub fn other_axis(dir: Option<&Value>) -> V3 {
    let u = dir.and_then(|d| if is_vec(Some(d)) { unit(as_vec3(Some(d))) } else { None }).unwrap_or([1.0, 0.0, 0.0]);
    let mut list: Vec<(V3, f64)> = vec![
        ([0.0, 0.0, 1.0], v::dot([0.0, 0.0, 1.0], u).abs()),
        ([0.0, 1.0, 0.0], v::dot([0.0, 1.0, 0.0], u).abs()),
        ([1.0, 0.0, 0.0], v::dot([1.0, 0.0, 0.0], u).abs()),
    ];
    list.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal));
    list.first().map_or([0.0, 0.0, 1.0], |(a, _)| *a)
}

/// `rowsOf(p)`: rows of a linear pattern (1 without a second direction).
pub fn rows_of(p: &Value) -> f64 {
    if jv::is_str(p.get("kind"), "linear")
        && let Some(c) = jv::int(p.get("count2"))
        && c > 1.0
    {
        return c;
    }
    1.0
}

/// `gridTotal(p)`: grid positions of a pattern, the source (0) counted.
pub fn grid_total(p: &Value) -> f64 {
    jv::as_num(p.get("count")).unwrap_or(f64::NAN) * rows_of(p)
}

/// `cellsOf(p)`: the grid positions that have a copy, in order.
pub fn cells_of(p: &Value) -> Vec<f64> {
    let skip: Vec<f64> = if jv::is_str(p.get("kind"), "linear") {
        jv::arr(p.get("skip")).iter().filter_map(|x| jv::as_num(Some(x))).collect()
    } else {
        Vec::new()
    };
    let mut out = Vec::new();
    let total = grid_total(p);
    let mut k = 1.0f64;
    while k < total {
        if !skip.iter().any(|s| *s == k) {
            out.push(k);
        }
        k += 1.0;
    }
    out
}

/// `pathFit(p, L, closed)`: how many parts a path pattern really lays on a path of that length.
pub fn path_fit(p: &Value, l: f64, closed: bool) -> f64 {
    let count = jv::as_num(p.get("count")).unwrap_or(f64::NAN);
    if jv::is_str(p.get("mode"), "spacing") {
        js::min(count, asm_path::fit_count(l, jv::as_num(p.get("spacing")).unwrap_or(f64::NAN), closed))
    } else {
        count
    }
}

fn path_stations(l: f64, closed: bool, count: f64, spacing_distance: bool, d: f64) -> Option<Vec<f64>> {
    if count < 2.0 {
        return Some(if spacing_distance { Vec::new() } else { vec![0.0] });
    }
    let room = l;
    let step = if spacing_distance {
        if !(d > 0.0) || !d.is_finite() {
            return None;
        }
        let tol = 1e-9 * js::max(1.0, l);
        if closed {
            if d > l + tol || d >= l - tol {
                return None;
            }
        } else if d > room + tol {
            return None;
        }
        d
    } else {
        if !closed && room <= 1e-9 * js::max(1.0, l) {
            return None;
        }
        if closed { l / count } else { room / (count - 1.0) }
    };
    let mut out = Vec::new();
    let mut i = 0.0f64;
    while i < count {
        let mut s = step * i;
        if closed {
            let r = s % l;
            s = (r + l) % l;
        }
        out.push(s);
        i += 1.0;
    }
    Some(out)
}

/// `pathAt(p, wp)`: the arc lengths of a path pattern's parts, measured from its start.
pub fn path_at(p: &Value, wp: &WorldPath) -> Vec<f64> {
    let n = path_fit(p, wp.l, wp.closed);
    if n < 2.0 {
        return vec![0.0];
    }
    let spacing = jv::is_str(p.get("mode"), "spacing");
    let sp = jv::as_num(p.get("spacing")).unwrap_or(f64::NAN);
    let d = if spacing { js::min(sp, wp.l / (n - 1.0)) } else { 0.0 };
    path_stations(wp.l, wp.closed, n, spacing, d).unwrap_or_else(|| vec![0.0])
}

/// `patternMatrix(p, k, wp, at)`: the transform of copy k (k = 0 is the source: identity).
pub fn pattern_matrix(p: &Value, k: f64, wp: Option<&WorldPath>, at: Option<&[f64]>) -> M4 {
    if k == 0.0 {
        return IDENT;
    }
    if jv::is_str(p.get("kind"), "path") {
        let Some(wp) = wp else { return IDENT };
        let computed;
        let s: &[f64] = match at {
            Some(a) => a,
            None => {
                computed = path_at(p, wp);
                &computed
            }
        };
        if !(k >= 0.0 && k.fract() == 0.0) {
            return IDENT;
        }
        let Some(&sk) = s.get(k as usize) else { return IDENT };
        let rev = jv::truthy(p.get("reverse"));
        let on = |x: f64| if rev { wp.l - x } else { x };
        let a = wp.at(on(s[0]));
        let b = wp.at(on(sk));
        let move_m = v::translation(v::sub(b.0, a.0));
        if !jv::truthy(p.get("turn")) {
            return move_m;
        }
        let sg = if rev { -1.0 } else { 1.0 };
        return v::mat_mul(&move_m, &v::rotation_about(a.0, wp.n, asm_path::turn_between(wp.n, v::mul(a.1, sg), v::mul(b.1, sg))));
    }
    if jv::is_str(p.get("kind"), "linear") {
        let count = jv::as_num(p.get("count")).unwrap_or(f64::NAN);
        let i = k % count;
        let j = (k / count).floor();
        let dir = unit(as_vec3(p.get("dir"))).unwrap_or([0.0; 3]);
        let spacing = jv::as_num(p.get("spacing")).unwrap_or(f64::NAN);
        let d = v::mul(dir, spacing * i);
        if j != 0.0 && !j.is_nan() {
            let dir2 = unit(as_vec3(p.get("dir2"))).unwrap_or([0.0; 3]);
            let spacing2 = jv::as_num(p.get("spacing2")).unwrap_or(f64::NAN);
            return v::translation(v::add(d, v::mul(dir2, spacing2 * j)));
        }
        return v::translation(d);
    }
    v::rotation_about(as_vec3(p.get("axisPoint")), as_vec3(p.get("axisDir")), step_of(p) * k)
}

fn check(asm: &Value, p: &Value, source: Option<&Value>) -> Result<(), String> {
    let count = p.get("count").and_then(|v| jv::int(Some(v)));
    if !count.is_some_and(|c| (2.0..=MAX_COUNT).contains(&c)) {
        return Err(t("mw9.err_count", &[("max", F::N(MAX_COUNT))]));
    }
    if jv::is_str(p.get("kind"), "linear") {
        if !is_vec(p.get("dir")) || unit(as_vec3(p.get("dir"))).is_none() {
            return Err(t("mw9.err_dir", &[]));
        }
        let sp = jv::as_num(p.get("spacing")).filter(|_| fnum(p.get("spacing")));
        if sp.is_none_or(|x| x == 0.0) {
            return Err(t("mw9.err_spacing", &[]));
        }
        if p.get("count2").is_some() || p.get("dir2").is_some() || p.get("spacing2").is_some() {
            let c2 = p.get("count2").and_then(|v| jv::int(Some(v)));
            let c = count.unwrap_or(f64::NAN);
            if !c2.is_some_and(|x| (1.0..=MAX_COUNT).contains(&x) && c * x <= MAX_COUNT) {
                return Err(t("mw9.err_count", &[("max", F::N(MAX_COUNT))]));
            }
            if c2.unwrap_or(0.0) > 1.0 {
                if !is_vec(p.get("dir2")) || unit(as_vec3(p.get("dir2"))).is_none() {
                    return Err(t("mw9.err_dir", &[]));
                }
                let sp2 = jv::as_num(p.get("spacing2")).filter(|_| fnum(p.get("spacing2")));
                if sp2.is_none_or(|x| x == 0.0) {
                    return Err(t("mw9.err_spacing", &[]));
                }
                let u1 = unit(as_vec3(p.get("dir"))).unwrap_or([0.0; 3]);
                let u2 = unit(as_vec3(p.get("dir2"))).unwrap_or([0.0; 3]);
                let cr = v::cross(u1, u2);
                if js::hypot3(cr[0], cr[1], cr[2]) < 1e-6 {
                    return Err(t("mw557.err_parallel", &[]));
                }
            }
        }
        if p.get("skip").is_some() {
            let arr = p.get("skip").and_then(Value::as_array);
            let total = grid_total(p);
            let ok = arr.is_some_and(|a| {
                a.len() <= MAX_COUNT as usize && a.iter().all(|k| jv::int(Some(k)).is_some_and(|x| x >= 1.0 && x < total))
            });
            if !ok {
                return Err(t("mw557.err_skip", &[]));
            }
            if cells_of(p).is_empty() {
                return Err(t("mw557.err_skip_all", &[]));
            }
        }
    } else if jv::is_str(p.get("kind"), "circular") {
        if !is_vec(p.get("axisDir")) || unit(as_vec3(p.get("axisDir"))).is_none() || !is_vec(p.get("axisPoint")) {
            return Err(t("mw9.err_axis", &[]));
        }
        let angle = jv::as_num(p.get("angle")).filter(|_| fnum(p.get("angle")));
        if !angle.is_some_and(|a| a > 0.0 && a <= 360.0) {
            return Err(t("mw9.err_angle", &[]));
        }
        if let Some(source) = source {
            let o = v::apply_mat(&m4_from(source.get("place")), [0.0, 0.0, 0.0]);
            let d = unit(as_vec3(p.get("axisDir"))).unwrap_or([0.0; 3]);
            let r = v::sub(o, as_vec3(p.get("axisPoint")));
            let perp = v::sub(r, v::mul(d, v::dot(r, d)));
            if js::hypot3(perp[0], perp[1], perp[2]) < 1e-6 {
                return Err(t("mw9.err_on_axis", &[("name", F::S(js::string_of(source.get("name"))))]));
            }
        }
    } else if jv::is_str(p.get("kind"), "path") {
        let path = p.get("path");
        let ok_path =
            path.is_some_and(|x| x.get("inst").and_then(Value::as_str).is_some() && x.get("sketch").and_then(Value::as_str).is_some());
        if !ok_path {
            return Err(t("mw232.path.err_none", &[]));
        }
        if !jv::is_str(p.get("mode"), "equal") && !jv::is_str(p.get("mode"), "spacing") {
            return Err(t("mw9.err_kind", &[]));
        }
        if jv::is_str(p.get("mode"), "spacing") {
            let sp = jv::as_num(p.get("spacing")).filter(|_| fnum(p.get("spacing")));
            if !sp.is_some_and(|x| x > 0.0) {
                return Err(t("mw9.err_spacing", &[]));
            }
        }
        let on = path.and_then(|x| x.get("inst")).and_then(Value::as_str).and_then(|id| by_id(asm, id));
        if let Some(source) = source {
            let Some(on) = on else { return Err(t("mw232.path.err_none", &[])) };
            let on_id = on.get("id").and_then(Value::as_str).unwrap_or("");
            let src_id = source.get("id").and_then(Value::as_str).unwrap_or("");
            let in_copies = jv::arr(p.get("copies")).iter().any(|c| c.as_str() == Some(on_id));
            if on_id == src_id || in_copies {
                return Err(t("mw232.path.err_own", &[]));
            }
        }
    } else {
        return Err(t("mw9.err_kind", &[]));
    }
    Ok(())
}

fn add_copies(asm: &mut Value, p: &mut Value, source: &Value, from: usize, to: usize) {
    let cells = cells_of(p);
    for n in from..to {
        let k = cells.get(n).copied().unwrap_or(f64::NAN);
        let seq = next_seq(asm);
        let id = format!("i{}", js::num_str(seq));
        let part = source.get("part").cloned().unwrap_or(Value::Null);
        let name = format!("{} #{}", clean(source.get("name"), 70), js::num_str(k + 1.0));
        let place = v::mat_mul(&pattern_matrix(p, k, None, None), &m4_from(source.get("place")));
        let mut copy = jv::obj(vec![
            ("id", id.as_str().into()),
            ("part", part),
            ("name", name.into()),
            ("place", jv::nums(&place)),
            ("pat", p.get("id").cloned().unwrap_or(Value::Null)),
        ]);
        if jv::truthy(source.get("hidden")) {
            jv::set(&mut copy, "hidden", true.into());
        }
        if jv::truthy(source.get("color")) {
            jv::set(&mut copy, "color", source.get("color").cloned().unwrap_or(Value::Null));
        }
        if let Some(a) = asm.get_mut("instances").and_then(Value::as_array_mut) {
            a.push(copy);
        }
        if let Some(a) = p.get_mut("copies").and_then(Value::as_array_mut) {
            a.push(Value::String(id));
        }
    }
}

fn truthy_array_clone(v: Option<&Value>, default: &[f64; 3]) -> Value {
    match v.filter(|x| jv::truthy(Some(x))) {
        Some(Value::Array(a)) => Value::Array(a.clone()),
        _ => jv::nums(default),
    }
}

/// `addPattern(asm, sourceId, o)` → the pattern (the copies are added to the assembly).
pub fn add_pattern(asm: &mut Value, source_id: &str, o: Option<&Value>) -> Result<Value, String> {
    let source = by_id(asm, source_id).cloned().ok_or_else(|| t("mw9.err_source", &[]))?;
    let sname = || F::S(js::string_of(source.get("name")));
    if jv::truthy(source.get("pat")) {
        return Err(t("mw9.err_source_copy", &[("name", sname())]));
    }
    if jv::truthy(source.get("mir")) || jv::truthy(source.get("hs")) {
        return Err(t("mw232.err_source_derived", &[("name", sname())]));
    }
    if jv::truthy(source.get("sub")) {
        return Err(t("mw9.err_source_sub", &[("name", sname())]));
    }
    if pattern_index_of_instance(asm, source_id).is_some() {
        return Err(t("mw9.err_source_has", &[("name", sname())]));
    }
    if jv::arr(asm.get("patterns")).len() >= MAX_PATTERNS {
        return Err(t("mw9.err_too_many", &[("max", F::N(MAX_PATTERNS as f64))]));
    }
    let o = o.unwrap_or(&Value::Null);
    let kind_v = o.get("kind").cloned().unwrap_or(Value::Null);
    let seq = next_seq(asm);
    let id = format!("a{}", js::num_str(seq));
    let mut p = jv::obj(vec![
        ("id", id.into()),
        ("name", Value::String(String::new())),
        ("source", source_id.into()),
        ("kind", kind_v),
        ("count", o.get("count").cloned().unwrap_or(Value::Null)),
        ("copies", Value::Array(Vec::new())),
    ]);
    if jv::is_str(o.get("kind"), "linear") {
        let dir = truthy_array_clone(o.get("dir"), &[1.0, 0.0, 0.0]);
        jv::set(&mut p, "dir", dir);
        if let Some(sp) = o.get("spacing") {
            jv::set(&mut p, "spacing", sp.clone());
        }
        let c2 = cc_cad::js::to_number_opt(o.get("count2"));
        if c2 > 1.0 {
            jv::set(&mut p, "count2", o.get("count2").cloned().unwrap_or(Value::Null));
            let dir2 = match o.get("dir2").filter(|x| jv::truthy(Some(x))) {
                Some(Value::Array(a)) => Value::Array(a.clone()),
                _ => jv::pt3(other_axis(p.get("dir"))),
            };
            jv::set(&mut p, "dir2", dir2);
            let sp2 = match o.get("spacing2") {
                Some(x) if !x.is_null() => x.clone(),
                _ => o.get("spacing").cloned().unwrap_or(Value::Null),
            };
            jv::set(&mut p, "spacing2", sp2);
        }
        if let Some(a) = o.get("skip").and_then(Value::as_array).filter(|a| !a.is_empty()) {
            let mut uniq = dedupe_values(a);
            uniq.sort_by(num_cmp);
            jv::set(&mut p, "skip", Value::Array(uniq));
        }
    } else if jv::is_str(o.get("kind"), "path") {
        let path_v = match o.get("path").filter(|x| jv::truthy(Some(x))) {
            Some(rp) => jv::obj(vec![
                ("inst", rp.get("inst").cloned().unwrap_or(Value::Null)),
                ("sketch", rp.get("sketch").cloned().unwrap_or(Value::Null)),
            ]),
            None => Value::Null,
        };
        jv::set(&mut p, "path", path_v);
        let mode = match o.get("mode").filter(|x| jv::truthy(Some(x))) {
            Some(m) => m.clone(),
            None => "equal".into(),
        };
        jv::set(&mut p, "mode", mode);
        let sp = match o.get("spacing") {
            Some(x) if !x.is_null() => x.clone(),
            _ => jv::num(50.0),
        };
        jv::set(&mut p, "spacing", sp);
        jv::set(&mut p, "turn", (!matches!(o.get("turn"), Some(Value::Bool(false)))).into());
        jv::set(&mut p, "reverse", matches!(o.get("reverse"), Some(Value::Bool(true))).into());
    } else {
        jv::set(&mut p, "axisPoint", truthy_array_clone(o.get("axisPoint"), &[0.0, 0.0, 0.0]));
        jv::set(&mut p, "axisDir", truthy_array_clone(o.get("axisDir"), &[0.0, 1.0, 0.0]));
        let angle = match o.get("angle") {
            Some(x) if !x.is_null() => x.clone(),
            _ => jv::num(360.0),
        };
        jv::set(&mut p, "angle", angle);
    }
    check(asm, &p, Some(&source))?;
    let nm = clean(o.get("name"), 60);
    let name = if nm.is_empty() {
        let key = if jv::is_str(p.get("kind"), "linear") {
            "mw9.default_linear"
        } else if jv::is_str(p.get("kind"), "path") {
            "mw232.path.default_name"
        } else {
            "mw9.default_circular"
        };
        t(key, &[("name", F::S(js::string_of(source.get("name"))))])
    } else {
        nm
    };
    jv::set(&mut p, "name", name.into());
    let want = if jv::is_str(p.get("kind"), "path") {
        let w = jv::as_num(p.get("count")).unwrap_or(f64::NAN) - 1.0;
        if w.is_finite() && w > 0.0 { w as usize } else { 0 }
    } else {
        cells_of(&p).len()
    };
    add_copies(asm, &mut p, &source, 0, want);
    if let Some(a) = asm.get_mut("patterns").and_then(Value::as_array_mut) {
        a.push(p.clone());
    } else {
        jv::set(asm, "patterns", Value::Array(vec![p.clone()]));
    }
    Ok(p)
}

fn set_copies(asm: &mut Value, idx: usize, source: Option<&Value>, want: usize) -> Result<(), String> {
    let len = jv::arr(asm.get("patterns").and_then(|p| p.get(idx)).and_then(|p| p.get("copies"))).len();
    if len > want {
        let removed: Vec<Value> = {
            let copies = asm
                .get_mut("patterns")
                .and_then(Value::as_array_mut)
                .and_then(|a| a.get_mut(idx))
                .and_then(|p| p.get_mut("copies"))
                .and_then(Value::as_array_mut);
            copies.map(|c| c.split_off(want)).unwrap_or_default()
        };
        for c in removed {
            let cid = js::string_of(Some(&c));
            asm::remove_instance(asm, &cid);
        }
    } else if len < want {
        let mut p = asm.get("patterns").and_then(|p| p.get(idx)).cloned().unwrap_or(Value::Null);
        let src = source.ok_or_else(|| "Cannot read properties of null (reading 'part')".to_string())?;
        add_copies(asm, &mut p, src, len, want);
        if let Some(a) = asm.get_mut("patterns").and_then(Value::as_array_mut)
            && idx < a.len()
        {
            a[idx] = p;
        }
    }
    Ok(())
}

/// `editPattern(asm, id, changes)` → the pattern (copies added or removed at the end).
pub fn edit_pattern(asm: &mut Value, id: &str, ch: Option<&Value>) -> Result<Value, String> {
    let idx = pattern_index_of_id(asm, id).ok_or_else(|| t("mw9.err_missing", &[]))?;
    let old = asm.get("patterns").and_then(|p| p.get(idx)).cloned().unwrap_or(Value::Null);
    let source = old.get("source").and_then(Value::as_str).and_then(|s| by_id(asm, s)).map(Value::clone);
    let mut next = old.clone();
    let ch_obj = ch.and_then(Value::as_object);
    if let Some(o) = ch_obj {
        for (k, x) in o {
            jv::set(&mut next, k, x.clone());
        }
    }
    let ch_has = |k: &str| ch_obj.is_some_and(|o| o.contains_key(k));
    if jv::is_str(next.get("kind"), "linear") {
        let c2 = cc_cad::js::to_number_opt(next.get("count2"));
        if next.get("count2").is_some() && !(c2 > 1.0) {
            jv::del(&mut next, "count2");
            jv::del(&mut next, "dir2");
            jv::del(&mut next, "spacing2");
        } else if c2 > 1.0 {
            if !jv::truthy(next.get("dir2")) {
                let oa = jv::pt3(other_axis(next.get("dir")));
                jv::set(&mut next, "dir2", oa);
            }
            if next.get("spacing2").is_none_or(|x| x.is_null())
                && let Some(sp) = next.get("spacing").cloned()
            {
                jv::set(&mut next, "spacing2", sp);
            }
        }
        if next.get("skip").is_some_and(|x| jv::truthy(Some(x))) {
            let list: Vec<Value> = if ch_has("skip") {
                let arr = next.get("skip").and_then(Value::as_array).cloned().unwrap_or_default();
                dedupe_values(&arr)
            } else {
                let gt = grid_total(&next);
                let arr = next.get("skip").and_then(Value::as_array).cloned().unwrap_or_default();
                arr.into_iter().filter(|k| cc_cad::js::to_number_opt(Some(k)) < gt).collect()
            };
            if list.is_empty() {
                jv::del(&mut next, "skip");
            } else {
                let mut sorted = list;
                sorted.sort_by(num_cmp);
                jv::set(&mut next, "skip", Value::Array(sorted));
            }
        }
    }
    if ch_has("name") {
        let n = clean(next.get("name"), 60);
        if n.is_empty() {
            return Err(t("mw9.err_name_empty", &[]));
        }
        jv::set(&mut next, "name", n.into());
    }
    check(asm, &next, source.as_ref())?;
    if let Some(a) = asm.get_mut("patterns").and_then(Value::as_array_mut)
        && idx < a.len()
    {
        a[idx] = next.clone();
    }
    let kind = jv::s(&next, "kind").to_string();
    let want = if kind == "path" {
        let w = jv::as_num(next.get("count")).unwrap_or(f64::NAN) - 1.0;
        if w.is_finite() && w > 0.0 { w as usize } else { 0 }
    } else {
        cells_of(&next).len()
    };
    set_copies(asm, idx, source.as_ref(), want)?;
    if kind != "path" {
        let p2 = asm.get("patterns").and_then(|p| p.get(idx)).cloned().unwrap_or(Value::Null);
        let cells = cells_of(&p2);
        let copies: Vec<String> = jv::arr(p2.get("copies")).iter().map(|c| js::string_of(Some(c))).collect();
        let src = source.as_ref().cloned().unwrap_or(Value::Null);
        for (n, c) in copies.iter().enumerate() {
            let k = cells.get(n).copied().unwrap_or(f64::NAN);
            let place = v::mat_mul(&pattern_matrix(&p2, k, None, None), &m4_from(src.get("place")));
            let nm = format!("{} #{}", clean(src.get("name"), 70), js::num_str(k + 1.0));
            if let Some(inst) = asm
                .get_mut("instances")
                .and_then(Value::as_array_mut)
                .and_then(|a| a.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(c.as_str())))
            {
                jv::set(inst, "place", jv::nums(&place));
                jv::set(inst, "name", nm.into());
            }
        }
    }
    Ok(asm.get("patterns").and_then(|p| p.get(idx)).cloned().unwrap_or(Value::Null))
}

/// `syncPathPatterns(asm, builds, world)`: after a rebuild a spaced path pattern has as many copies as fit today.
pub fn sync_path_patterns(asm: &mut Value, builds: &Value, world: Option<&[(String, M4)]>) -> bool {
    let mut changed = false;
    let n = jv::arr(asm.get("patterns")).len();
    for idx in 0..n {
        let p = jv::arr(asm.get("patterns")).get(idx).cloned().unwrap_or(Value::Null);
        if !jv::is_str(p.get("kind"), "path") {
            continue;
        }
        let getw = |id: &str| world.and_then(|w| w.iter().find(|(k, _)| k == id).map(|(_, m)| *m));
        let wp = asm_path::world_path_lookup(asm, builds, &getw, p.get("path"));
        let source = p.get("source").and_then(Value::as_str).and_then(|s| by_id(asm, s)).map(Value::clone);
        let (Some(wp), Some(source)) = (wp, source) else { continue };
        let want = js::max(0.0, path_fit(&p, wp.l, wp.closed) - 1.0);
        let copies_len = jv::arr(p.get("copies")).len();
        if want != copies_len as f64 {
            let w = if want >= 0.0 { want as usize } else { 0 };
            let _ = set_copies(asm, idx, Some(&source), w);
            changed = true;
        }
    }
    changed
}

fn forget_pattern(asm: &mut Value, idx: usize) {
    let empty = if let Some(a) = asm.get_mut("patterns").and_then(Value::as_array_mut) {
        if idx < a.len() {
            a.remove(idx);
        }
        a.is_empty()
    } else {
        false
    };
    if empty {
        jv::del(asm, "patterns");
    }
}

/// `breakPattern(asm, id)` → the copies as plain instances (they stay where they are).
pub fn break_pattern(asm: &mut Value, id: &str) -> Result<Value, String> {
    let idx = pattern_index_of_id(asm, id).ok_or_else(|| t("mw9.err_missing", &[]))?;
    let p = jv::arr(asm.get("patterns")).get(idx).cloned().unwrap_or(Value::Null);
    let copies: Vec<Value> = jv::arr(p.get("copies")).to_vec();
    let mut out: Vec<Value> = Vec::new();
    for c in &copies {
        let cid = c.as_str().unwrap_or("");
        let mut found: Option<Value> = None;
        if let Some(a) = asm.get_mut("instances").and_then(Value::as_array_mut)
            && let Some(inst) = a.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(cid))
        {
            jv::del(inst, "pat");
            found = Some(inst.clone());
        }
        if let Some(f) = found {
            out.push(f);
        }
    }
    forget_pattern(asm, idx);
    Ok(Value::Array(out))
}

/// `deletePattern(asm, id)`: the copies are removed, the source stays.
pub fn delete_pattern(asm: &mut Value, id: &str) -> Result<(), String> {
    let idx = pattern_index_of_id(asm, id).ok_or_else(|| t("mw9.err_missing", &[]))?;
    let p = jv::arr(asm.get("patterns")).get(idx).cloned().unwrap_or(Value::Null);
    let copies: Vec<String> = jv::arr(p.get("copies")).iter().map(|c| js::string_of(Some(c))).collect();
    forget_pattern(asm, idx);
    for c in copies {
        asm::remove_instance(asm, &c);
    }
    Ok(())
}

/// `patternDrop(asm, instId)`: called by removeInstance — the source takes its copies with it; a copy leaves its pattern.
pub fn pattern_drop(asm: &mut Value, inst_id: &str) -> Vec<String> {
    let Some(idx) = pattern_index_of_instance(asm, inst_id) else { return Vec::new() };
    let p = jv::arr(asm.get("patterns")).get(idx).cloned().unwrap_or(Value::Null);
    if p.get("source").and_then(Value::as_str) == Some(inst_id) {
        let copies: Vec<String> = jv::arr(p.get("copies")).iter().map(|c| js::string_of(Some(c))).collect();
        forget_pattern(asm, idx);
        return copies;
    }
    if jv::is_str(p.get("kind"), "linear") && rows_of(&p) > 1.0 {
        let copies: Vec<Value> = jv::arr(p.get("copies")).to_vec();
        let pos = copies.iter().position(|c| c.as_str() == Some(inst_id));
        let k = pos.and_then(|n| cells_of(&p).get(n).copied()).unwrap_or(f64::NAN);
        let new_copies: Vec<Value> = copies.into_iter().filter(|c| c.as_str() != Some(inst_id)).collect();
        let mut skips: Vec<Value> = jv::arr(p.get("skip")).to_vec();
        skips.push(jv::num(k));
        let mut uniq = dedupe_values(&skips);
        uniq.sort_by(num_cmp);
        let empty = new_copies.is_empty();
        if let Some(pp) = asm.get_mut("patterns").and_then(Value::as_array_mut).and_then(|a| a.get_mut(idx)) {
            jv::set(pp, "copies", Value::Array(new_copies));
            jv::set(pp, "skip", Value::Array(uniq));
        }
        if empty {
            forget_pattern(asm, idx);
        }
        return Vec::new();
    }
    let copies: Vec<Value> = jv::arr(p.get("copies")).iter().filter(|c| c.as_str() != Some(inst_id)).cloned().collect();
    if let Some(pp) = asm.get_mut("patterns").and_then(Value::as_array_mut).and_then(|a| a.get_mut(idx)) {
        jv::set(pp, "copies", Value::Array(copies.clone()));
    }
    if jv::is_str(p.get("kind"), "path") && jv::is_str(p.get("mode"), "spacing") {
        return Vec::new();
    }
    let count = copies.len() as f64 + 1.0;
    let empty = copies.is_empty();
    if let Some(pp) = asm.get_mut("patterns").and_then(Value::as_array_mut).and_then(|a| a.get_mut(idx)) {
        jv::set(pp, "count", jv::num(count));
    }
    if empty {
        forget_pattern(asm, idx);
    }
    Vec::new()
}

fn inst_index(asm: &Value, id: &str) -> Option<usize> {
    jv::arr(asm.get("instances")).iter().position(|i| i.get("id").and_then(Value::as_str) == Some(id))
}

fn world_get(world: &[(String, M4)], id: &str) -> Option<M4> {
    world.iter().find(|(k, _)| k == id).map(|(_, m)| *m)
}

fn world_set(world: &mut Vec<(String, M4)>, id: &str, m: M4) {
    if let Some(e) = world.iter_mut().find(|(k, _)| k == id) {
        e.1 = m;
    } else {
        world.push((id.to_string(), m));
    }
}

/// `placePatterns(asm, world, builds)`: every copy sits at the pattern's transform of where its source sits.
pub fn place_patterns(asm: &mut Value, world: &mut Vec<(String, M4)>, builds: Option<&Value>) {
    let npat = jv::arr(asm.get("patterns")).len();
    if npat == 0 {
        return;
    }
    for idx in 0..npat {
        let p = jv::arr(asm.get("patterns")).get(idx).cloned().unwrap_or(Value::Null);
        let Some(si) = p.get("source").and_then(Value::as_str).and_then(|s| inst_index(asm, s)) else { continue };
        let src_place = m4_from(asm.get("instances").and_then(|i| i.get(si)).and_then(|i| i.get("place")));
        let sid = jv::s(&p, "source").to_string();
        let w = world_get(world, &sid).unwrap_or(src_place);
        let kind_path = jv::is_str(p.get("kind"), "path");
        let wp: Option<WorldPath> = if kind_path {
            let builds_v = builds.unwrap_or(&Value::Null);
            let getw = |id: &str| world_get(world, id);
            asm_path::world_path_lookup(asm, builds_v, &getw, p.get("path"))
        } else {
            None
        };
        let copies: Vec<String> = jv::arr(p.get("copies")).iter().map(|c| js::string_of(Some(c))).collect();
        if kind_path && wp.is_none() {
            for c in copies {
                let Some(ci) = inst_index(asm, &c) else { continue };
                let place = m4_from(asm.get("instances").and_then(|i| i.get(ci)).and_then(|i| i.get("place")));
                world_set(world, &c, place);
            }
            continue;
        }
        let at = wp.as_ref().map(|w| path_at(&p, w));
        let cells = cells_of(&p);
        for (n, c) in copies.iter().enumerate() {
            let k = cells.get(n).copied().unwrap_or(f64::NAN);
            let wx = v::mat_mul(&pattern_matrix(&p, k, wp.as_ref(), at.as_deref()), &w);
            world_set(world, c, wx);
            if let Some(ci) = inst_index(asm, c)
                && let Some(inst) = asm.get_mut("instances").and_then(Value::as_array_mut).and_then(|a| a.get_mut(ci))
            {
                jv::set(inst, "place", jv::nums(&wx));
            }
        }
    }
}

/// `readPatterns(raw, asm, take, notes)`: the patterns of an untrusted file; marks the copies (`pat`); unknown kinds
/// are left out and counted in `notes`.
pub fn read_patterns(
    raw: Option<&Value>,
    asm: &mut Value,
    take: &mut dyn FnMut(Option<&Value>, char) -> Result<String, String>,
    notes: Option<&mut usize>,
) -> Result<Vec<Value>, String> {
    let Some(raw) = raw.filter(|r| !r.is_null()) else { return Ok(Vec::new()) };
    let arr = match raw {
        Value::Array(a) if a.len() <= MAX_PATTERNS => a,
        _ => return Err(t("mw9.err_file", &[])),
    };
    let instances_snapshot: Vec<Value> = jv::arr(asm.get("instances")).to_vec();
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, inst) in instances_snapshot.iter().enumerate() {
        index.insert(js::str_of(inst.get("id")), i);
    }
    let mut used: HashSet<String> = HashSet::new();
    let mut notes = notes;
    let mut known: Vec<&Value> = Vec::new();
    for r in arr {
        let ok = !jv::truthy(Some(r))
            || !matches!(r, Value::Object(_) | Value::Array(_))
            || matches!(r.get("kind").and_then(Value::as_str), Some("linear" | "circular" | "path"));
        if !ok {
            if let Some(n) = notes.as_mut() {
                **n += 1;
            }
            continue;
        }
        known.push(r);
    }
    let file = || t("mw9.err_file", &[]);
    let mut out: Vec<Value> = Vec::new();
    for r in known {
        if !r.is_object() || !r.get("copies").is_some_and(Value::is_array) {
            return Err(file());
        }
        let pid = take(r.get("id"), 'a')?;
        let nm = clean(r.get("name"), 60);
        let name = if nm.is_empty() { t("mw9.name_fallback", &[]) } else { nm };
        let source_v = r.get("source").cloned().unwrap_or(Value::Null);
        let copies: Vec<Value> = jv::arr(r.get("copies")).to_vec();
        let mut p = jv::obj(vec![
            ("id", pid.into()),
            ("name", name.into()),
            ("source", source_v.clone()),
            ("kind", r.get("kind").cloned().unwrap_or(Value::Null)),
            ("count", r.get("count").cloned().unwrap_or(Value::Null)),
            ("copies", Value::Array(copies.clone())),
        ]);
        if jv::is_str(r.get("kind"), "path") {
            let path_v = match r.get("path") {
                Some(rp)
                    if rp.is_object()
                        && rp.get("inst").and_then(Value::as_str).is_some_and(|s| crate::re::prefixed_id(s, 'i'))
                        && rp.get("sketch").and_then(Value::as_str).is_some_and(|s| crate::re::prefixed_id(s, 'f')) =>
                {
                    jv::obj(vec![
                        ("inst", rp.get("inst").cloned().unwrap_or(Value::Null)),
                        ("sketch", rp.get("sketch").cloned().unwrap_or(Value::Null)),
                    ])
                }
                _ => Value::Null,
            };
            jv::set(&mut p, "path", path_v);
            jv::set(&mut p, "mode", r.get("mode").cloned().unwrap_or(Value::Null));
            let sp = if r.get("spacing").is_some_and(|x| fnum(Some(x))) {
                r.get("spacing").cloned().unwrap_or(Value::Null)
            } else {
                jv::num(50.0)
            };
            jv::set(&mut p, "spacing", sp);
            jv::set(&mut p, "turn", matches!(r.get("turn"), Some(Value::Bool(true))).into());
            jv::set(&mut p, "reverse", matches!(r.get("reverse"), Some(Value::Bool(true))).into());
        } else if jv::is_str(r.get("kind"), "linear") {
            jv::set(&mut p, "dir", r.get("dir").cloned().unwrap_or(Value::Null));
            jv::set(&mut p, "spacing", r.get("spacing").cloned().unwrap_or(Value::Null));
            if r.get("count2").is_some() {
                jv::set(&mut p, "count2", r.get("count2").cloned().unwrap_or(Value::Null));
                jv::set(&mut p, "dir2", r.get("dir2").cloned().unwrap_or(Value::Null));
                jv::set(&mut p, "spacing2", r.get("spacing2").cloned().unwrap_or(Value::Null));
            }
            if r.get("skip").is_some() {
                jv::set(&mut p, "skip", r.get("skip").cloned().unwrap_or(Value::Null));
            }
        } else {
            jv::set(&mut p, "axisPoint", r.get("axisPoint").cloned().unwrap_or(Value::Null));
            jv::set(&mut p, "axisDir", r.get("axisDir").cloned().unwrap_or(Value::Null));
            jv::set(&mut p, "angle", r.get("angle").cloned().unwrap_or(Value::Null));
        }
        let Some(&src_i) = p.get("source").and_then(Value::as_str).and_then(|s| index.get(s)) else { return Err(file()) };
        let src = &instances_snapshot[src_i];
        let source_str = p.get("source").and_then(Value::as_str).unwrap_or("").to_string();
        if jv::truthy(src.get("sub")) || used.contains(&source_str) {
            return Err(file());
        }
        if check(asm, &p, None).is_err() {
            return Err(file());
        }
        let count = jv::as_num(p.get("count")).unwrap_or(f64::NAN);
        let p_path = jv::is_str(p.get("kind"), "path");
        if p_path && jv::is_str(p.get("mode"), "spacing") {
            if copies.len() as f64 > count - 1.0 {
                return Err(file());
            }
        } else {
            let expected = if p_path || jv::is_str(p.get("kind"), "circular") { count - 1.0 } else { cells_of(&p).len() as f64 };
            if copies.len() as f64 != expected {
                return Err(file());
            }
        }
        used.insert(source_str.clone());
        for c in &copies {
            let Some(cid) = c.as_str() else { return Err(file()) };
            let Some(&ci) = index.get(cid) else { return Err(file()) };
            let inst = &instances_snapshot[ci];
            if !jv::strict_eq(inst.get("part"), src.get("part")) || used.contains(cid) || cid == source_str {
                return Err(file());
            }
            used.insert(cid.to_string());
        }
        out.push(p);
    }
    for p in &out {
        let pid = js::str_of(p.get("id"));
        for c in jv::arr(p.get("copies")) {
            if let Some(cid) = c.as_str()
                && let Some(inst) = asm
                    .get_mut("instances")
                    .and_then(Value::as_array_mut)
                    .and_then(|a| a.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(cid)))
            {
                jv::set(inst, "pat", pid.clone().into());
            }
        }
    }
    if let Some(a) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        for inst in a.iter_mut() {
            let stale = inst
                .get("pat")
                .filter(|p| jv::truthy(Some(p)))
                .is_some_and(|pat| !out.iter().any(|p| jv::strict_eq(p.get("id"), Some(pat))));
            if stale {
                jv::del(inst, "pat");
            }
        }
    }
    for p in &out {
        let source_str = p.get("source").and_then(Value::as_str).unwrap_or("");
        let marked = asm
            .get("instances")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|i| i.get("id").and_then(Value::as_str) == Some(source_str)))
            .and_then(|i| i.get("pat"))
            .is_some_and(|p| jv::truthy(Some(p)));
        if marked {
            return Err(file());
        }
    }
    Ok(out)
}

/// `isCopy(asm, id)`: whether the instance is a pattern copy.
pub fn is_copy(asm: &Value, id: &str) -> bool {
    by_id(asm, id).is_some_and(|i| jv::truthy(i.get("pat")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    fn ident() -> M4 {
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
    }
    fn tr(x: f64, y: f64, z: f64) -> M4 {
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
    }
    fn sk_line() -> Value {
        json!({"entities": [
            {"id": "p1", "type": "point", "x": 0, "y": 0}, {"id": "p2", "type": "point", "x": 10, "y": 0},
            {"id": "l1", "type": "line", "p1": "p1", "p2": "p2"}
        ]})
    }
    fn frame() -> Value {
        json!({"o": [0, 0, 0], "x": [1, 0, 0], "y": [0, 1, 0], "n": [0, 0, 1]})
    }
    fn asm_base() -> Value {
        json!({
            "seq": 20,
            "parts": {
                "p1": {"name": "Bolt", "part": {"name": "Bolt", "features": []}},
                "p2": {"name": "PathPart", "part": {"name": "PathPart", "features": [{"id": "f1", "name": "Sketch1", "type": "sketch", "sketch": sk_line()}] }},
                "p3": {"name": "Other", "part": {"name": "Other", "features": []}}
            },
            "instances": [
                {"id": "i1", "part": "p1", "name": "Bolt<1>", "place": jv::nums(&tr(5.0, 6.0, 7.0))},
                {"id": "i2", "part": "p2", "name": "PathPart<1>", "place": jv::nums(&tr(0.0, 0.0, 0.0))}
            ],
            "joints": []
        })
    }
    fn builds_path() -> Value {
        json!({"p2": {"frames": {"f1": frame()}}})
    }
    fn world_norm(asm: &Value, world: &[(String, M4)]) -> Value {
        let mut entries: Vec<(String, M4)> = world.to_vec();
        entries.sort_by(|a, b| js::cmp16(&a.0, &b.0));
        let w: Vec<Value> = entries.iter().map(|(k, m)| Value::Array(vec![Value::String(k.clone()), jv::nums(m)])).collect();
        jv::obj(vec![("world", Value::Array(w)), ("instances", asm.get("instances").cloned().unwrap_or(Value::Null))])
    }
    fn try_ok(r: Result<Value, String>) -> Value {
        match r {
            Ok(_) => Value::String("ok".into()),
            Err(e) => Value::String(e),
        }
    }

    #[test]
    fn pattern_matches_the_js_under_node() {
        // the hashes of `node tests/asm_pattern_oracle.mjs <js-apps>/partcraft/app/asm-pattern.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check_h = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let helpers = jv::obj(vec![
            (
                "step",
                Value::Array(vec![
                    jv::num(step_of(&json!({"angle": 360, "count": 4}))),
                    jv::num(step_of(&json!({"angle": 90, "count": 4}))),
                    jv::num(step_of(&json!({"angle": 180, "count": 2}))),
                ]),
            ),
            (
                "otherAxis",
                Value::Array(
                    [vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0], vec![0.0, 0.0, 1.0], vec![0.0, 0.0, 0.0], vec![-1.0, 0.0, 0.0]]
                        .iter()
                        .map(|d| jv::nums(&other_axis(Some(&jv::nums(d)))))
                        .collect(),
                ),
            ),
            (
                "rows",
                Value::Array(vec![
                    jv::num(rows_of(&json!({"kind": "linear", "count2": 3}))),
                    jv::num(rows_of(&json!({"kind": "linear"}))),
                    jv::num(rows_of(&json!({"kind": "circular", "count2": 3}))),
                    jv::num(rows_of(&json!({"kind": "linear", "count2": 1}))),
                ]),
            ),
            (
                "grid",
                Value::Array(vec![
                    jv::num(grid_total(&json!({"kind": "linear", "count": 3, "count2": 2}))),
                    jv::num(grid_total(&json!({"kind": "linear", "count": 4}))),
                    jv::num(grid_total(&json!({"kind": "circular", "count": 5}))),
                ]),
            ),
            (
                "cells",
                Value::Array(vec![
                    Value::Array(cells_of(&json!({"kind": "linear", "count": 3})).into_iter().map(jv::num).collect()),
                    Value::Array(cells_of(&json!({"kind": "linear", "count": 3, "count2": 2})).into_iter().map(jv::num).collect()),
                    Value::Array(
                        cells_of(&json!({"kind": "linear", "count": 3, "count2": 2, "skip": [2, 4]})).into_iter().map(jv::num).collect(),
                    ),
                    Value::Array(cells_of(&json!({"kind": "circular", "count": 4})).into_iter().map(jv::num).collect()),
                ]),
            ),
            (
                "pathFit",
                Value::Array(vec![
                    jv::num(path_fit(&json!({"mode": "equal", "count": 5}), 25.0, false)),
                    jv::num(path_fit(&json!({"mode": "spacing", "count": 5, "spacing": 10}), 25.0, false)),
                    jv::num(path_fit(&json!({"mode": "spacing", "count": 5, "spacing": 10}), 25.0, true)),
                ]),
            ),
            (
                "matrix",
                Value::Array(vec![
                    jv::nums(&pattern_matrix(&json!({"kind": "linear", "count": 3, "dir": [1, 0, 0], "spacing": 10}), 0.0, None, None)),
                    jv::nums(&pattern_matrix(&json!({"kind": "linear", "count": 3, "dir": [0, 1, 0], "spacing": 10}), 2.0, None, None)),
                    jv::nums(&pattern_matrix(
                        &json!({"kind": "linear", "count": 3, "dir": [1, 0, 0], "spacing": 10, "count2": 2, "dir2": [0, 0, 1], "spacing2": 20}),
                        4.0,
                        None,
                        None,
                    )),
                    jv::nums(&pattern_matrix(
                        &json!({"kind": "circular", "count": 4, "axisPoint": [0, 0, 0], "axisDir": [0, 0, 1], "angle": 360}),
                        1.0,
                        None,
                        None,
                    )),
                    jv::nums(&pattern_matrix(
                        &json!({"kind": "circular", "count": 4, "axisPoint": [1, 2, 3], "axisDir": [0, 0, 1], "angle": 90}),
                        3.0,
                        None,
                        None,
                    )),
                    jv::nums(&pattern_matrix(
                        &json!({"kind": "path", "count": 3, "path": {"inst": "i2", "sketch": "f1"}, "mode": "equal"}),
                        2.0,
                        None,
                        None,
                    )),
                ]),
            ),
        ]);
        check_h("helpers", &helpers, "05aa60a9f156a3d7");

        let mut a = asm_base();
        let p =
            add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0], "name": ""}))).unwrap();
        check_h("addLinear", &jv::obj(vec![("p", p), ("asm", a.clone())]), "e54f0d617a70785b");

        let mut a = asm_base();
        let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0], "count2": 2, "spacing2": 20, "dir2": [0, 0, 1], "skip": [4, 2, 2], "name": "Row grid"}))).unwrap();
        check_h("addGrid", &jv::obj(vec![("p", p), ("asm", a.clone())]), "5ed46e67e55c4307");

        let mut a = asm_base();
        jv::set(a.get_mut("instances").and_then(Value::as_array_mut).unwrap().get_mut(0).unwrap(), "place", jv::nums(&tr(10.0, 0.0, 0.0)));
        let p = add_pattern(
            &mut a,
            "i1",
            Some(&json!({"kind": "circular", "count": 4, "axisPoint": [0, 0, 0], "axisDir": [0, 0, 1], "angle": 360, "name": ""})),
        )
        .unwrap();
        check_h("addCircular", &jv::obj(vec![("p", p), ("asm", a.clone())]), "26c5c647b8b5d6b1");

        let mut a = asm_base();
        let p = add_pattern(
            &mut a,
            "i1",
            Some(&json!({"kind": "path", "count": 3, "path": {"inst": "i2", "sketch": "f1"}, "mode": "equal", "name": ""})),
        )
        .unwrap();
        check_h("addPath", &jv::obj(vec![("p", p), ("asm", a.clone())]), "6c6c176ce8f68cb4");

        let errs = Value::Array(vec![
            try_ok(add_pattern(&mut asm_base(), "i9", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]})))),
            {
                let mut a = asm_base();
                add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))).unwrap();
                try_ok(add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))))
            },
            {
                let mut a = asm_base();
                let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))).unwrap();
                let cid = js::str_of(Some(jv::arr(p.get("copies")).get(0).unwrap()));
                try_ok(add_pattern(&mut a, &cid, Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))))
            },
            {
                let mut a = asm_base();
                a.get_mut("instances")
                    .and_then(Value::as_array_mut)
                    .unwrap()
                    .push(json!({"id": "i3", "part": "p1", "name": "M", "place": jv::nums(&ident()), "mir": "m1"}));
                try_ok(add_pattern(&mut a, "i3", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))))
            },
            {
                let mut a = asm_base();
                a.get_mut("instances")
                    .and_then(Value::as_array_mut)
                    .unwrap()
                    .push(json!({"id": "i3", "part": "p1", "name": "H", "place": jv::nums(&ident()), "hs": "h1"}));
                try_ok(add_pattern(&mut a, "i3", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))))
            },
            {
                let mut a = asm_base();
                a.get_mut("instances")
                    .and_then(Value::as_array_mut)
                    .unwrap()
                    .push(json!({"id": "i3", "part": "p1", "name": "S", "place": jv::nums(&ident()), "sub": "g1"}));
                try_ok(add_pattern(&mut a, "i3", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))))
            },
            try_ok(add_pattern(&mut asm_base(), "i1", Some(&json!({"kind": "linear", "count": 1, "spacing": 1, "dir": [1, 0, 0]})))),
            try_ok(add_pattern(&mut asm_base(), "i1", Some(&json!({"kind": "spiral", "count": 2})))),
            try_ok(add_pattern(&mut asm_base(), "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [0, 0, 0]})))),
            try_ok(add_pattern(&mut asm_base(), "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 0, "dir": [1, 0, 0]})))),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0], "count2": 2, "spacing2": 5, "dir2": [2, 0, 0]})),
            )),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0], "skip": [1]})),
            )),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "circular", "count": 3, "axisPoint": [5, 6, 7], "axisDir": [0, 0, 1], "angle": 360})),
            )),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "circular", "count": 3, "axisPoint": [0, 0, 0], "axisDir": [0, 0, 1], "angle": 0})),
            )),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "circular", "count": 3, "axisPoint": [0, 0, 0], "axisDir": [0, 0, 0], "angle": 90})),
            )),
            try_ok(add_pattern(&mut asm_base(), "i1", Some(&json!({"kind": "path", "count": 3, "path": null, "mode": "equal"})))),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "path", "count": 3, "path": {"inst": "i1", "sketch": "f1"}, "mode": "equal"})),
            )),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "path", "count": 3, "path": {"inst": "i9", "sketch": "f1"}, "mode": "equal"})),
            )),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "path", "count": 3, "path": {"inst": "i2", "sketch": "f1"}, "mode": "spacing", "spacing": 0})),
            )),
            try_ok(add_pattern(
                &mut asm_base(),
                "i1",
                Some(&json!({"kind": "path", "count": 3, "path": {"inst": "i2", "sketch": "f1"}, "mode": "odd"})),
            )),
        ]);
        check_h("addErrors", &errs, "6ee7fc46f5c8f295");

        let mut a = asm_base();
        let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 10, "dir": [1, 0, 0], "name": "First"})))
            .unwrap();
        let id = js::str_of(p.get("id"));
        let e = edit_pattern(&mut a, &id, Some(&json!({"count": 4, "spacing": 5, "name": "Longer"}))).unwrap();
        check_h("editLinear", &jv::obj(vec![("e", e), ("asm", a.clone())]), "e233045f3a63e9c6");

        let mut a = asm_base();
        let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0], "count2": 2, "spacing2": 20, "dir2": [0, 0, 1], "skip": [4], "name": "Grid"}))).unwrap();
        let id = js::str_of(p.get("id"));
        let e = edit_pattern(&mut a, &id, Some(&json!({"count": 2, "spacing": 8, "skip": []}))).unwrap();
        check_h("editGrid", &jv::obj(vec![("e", e), ("asm", a.clone())]), "0d639573e3e1ba14");

        let mut a = asm_base();
        let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0], "count2": 2, "spacing2": 20, "dir2": [0, 0, 1], "name": "Grid"}))).unwrap();
        let id = js::str_of(p.get("id"));
        let e = edit_pattern(&mut a, &id, Some(&json!({"count2": 1}))).unwrap();
        check_h("editDropCount2", &jv::obj(vec![("e", e), ("asm", a.clone())]), "faf159571d3ef532");

        let edit_errs = Value::Array(vec![
            try_ok(edit_pattern(&mut asm_base(), "a99", Some(&json!({"count": 3})))),
            {
                let mut a = asm_base();
                let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))).unwrap();
                let id = js::str_of(p.get("id"));
                try_ok(edit_pattern(&mut a, &id, Some(&json!({"name": ""}))))
            },
            {
                let mut a = asm_base();
                let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))).unwrap();
                let id = js::str_of(p.get("id"));
                try_ok(edit_pattern(&mut a, &id, Some(&json!({"name": "  "}))))
            },
            {
                let mut a = asm_base();
                let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))).unwrap();
                let id = js::str_of(p.get("id"));
                try_ok(edit_pattern(&mut a, &id, Some(&json!({"count": 1}))))
            },
            {
                let mut a = asm_base();
                let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 2, "spacing": 1, "dir": [1, 0, 0]}))).unwrap();
                let id = js::str_of(p.get("id"));
                try_ok(edit_pattern(&mut a, &id, Some(&json!({"skip": [1]}))))
            },
        ]);
        check_h("editErrors", &edit_errs, "5ddc84c0e21c1340");

        // breakDelete
        let a1 = {
            let mut a = asm_base();
            let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0]}))).unwrap();
            let id = js::str_of(p.get("id"));
            let broken = break_pattern(&mut a, &id).unwrap();
            (broken, a)
        };
        let a2 = {
            let mut a = asm_base();
            let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0]}))).unwrap();
            let id = js::str_of(p.get("id"));
            delete_pattern(&mut a, &id).unwrap();
            a
        };
        check_h("breakDelete", &jv::obj(vec![("broken", a1.0), ("a1", a1.1), ("a2", a2)]), "3a26117b53d371e4");

        // drops
        let mut drops: Vec<Value> = Vec::new();
        {
            let mut a = asm_base();
            add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0]}))).unwrap();
            let got: Vec<Value> = pattern_drop(&mut a, "i1").into_iter().map(Value::String).collect();
            drops.push(jv::obj(vec![("got", Value::Array(got)), ("asm", a.clone())]));
        }
        {
            let mut a = asm_base();
            let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 4, "spacing": 10, "dir": [1, 0, 0]}))).unwrap();
            let cid = js::str_of(Some(jv::arr(p.get("copies")).get(1).unwrap()));
            let got: Vec<Value> = pattern_drop(&mut a, &cid).into_iter().map(Value::String).collect();
            drops.push(jv::obj(vec![("got", Value::Array(got)), ("asm", a.clone())]));
        }
        {
            let mut a = asm_base();
            let p = add_pattern(
                &mut a,
                "i1",
                Some(
                    &json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0], "count2": 2, "spacing2": 20, "dir2": [0, 0, 1]}),
                ),
            )
            .unwrap();
            let cid = js::str_of(Some(jv::arr(p.get("copies")).get(2).unwrap()));
            let got: Vec<Value> = pattern_drop(&mut a, &cid).into_iter().map(Value::String).collect();
            drops.push(jv::obj(vec![("got", Value::Array(got)), ("asm", a.clone())]));
        }
        {
            let mut a = asm_base();
            let p = add_pattern(
                &mut a,
                "i1",
                Some(&json!({"kind": "circular", "count": 4, "axisPoint": [0, 0, 0], "axisDir": [0, 0, 1], "angle": 360})),
            )
            .unwrap();
            let cid = js::str_of(Some(jv::arr(p.get("copies")).get(0).unwrap()));
            let got: Vec<Value> = pattern_drop(&mut a, &cid).into_iter().map(Value::String).collect();
            drops.push(jv::obj(vec![("got", Value::Array(got)), ("asm", a.clone())]));
        }
        {
            let mut a = asm_base();
            let p = add_pattern(
                &mut a,
                "i1",
                Some(&json!({"kind": "path", "count": 4, "path": {"inst": "i2", "sketch": "f1"}, "mode": "spacing", "spacing": 5})),
            )
            .unwrap();
            let cid = js::str_of(Some(jv::arr(p.get("copies")).get(0).unwrap()));
            let got: Vec<Value> = pattern_drop(&mut a, &cid).into_iter().map(Value::String).collect();
            drops.push(jv::obj(vec![("got", Value::Array(got)), ("asm", a.clone())]));
        }
        {
            let mut a = asm_base();
            let p = add_pattern(
                &mut a,
                "i1",
                Some(&json!({"kind": "path", "count": 2, "path": {"inst": "i2", "sketch": "f1"}, "mode": "equal"})),
            )
            .unwrap();
            let cid = js::str_of(Some(jv::arr(p.get("copies")).get(0).unwrap()));
            let got: Vec<Value> = pattern_drop(&mut a, &cid).into_iter().map(Value::String).collect();
            drops.push(jv::obj(vec![("got", Value::Array(got)), ("asm", a.clone())]));
        }
        check_h("drops", &Value::Array(drops), "788ba46262804931");

        // place
        let mut a = asm_base();
        jv::set(a.get_mut("instances").and_then(Value::as_array_mut).unwrap().get_mut(1).unwrap(), "place", jv::nums(&tr(20.0, 0.0, 0.0)));
        add_pattern(&mut a, "i1", Some(&json!({"kind": "linear", "count": 3, "spacing": 10, "dir": [1, 0, 0]}))).unwrap();
        add_pattern(
            &mut a,
            "i2",
            Some(&json!({"kind": "circular", "count": 3, "axisPoint": [0, 0, 0], "axisDir": [0, 0, 1], "angle": 180})),
        )
        .unwrap();
        let mut world = vec![("i1".to_string(), tr(1.0, 2.0, 3.0)), ("i2".to_string(), tr(20.0, 0.0, 0.0))];
        place_patterns(&mut a, &mut world, None);
        check_h("place", &world_norm(&a, &world), "51c18cefa3fa0a71");

        let mut a = asm_base();
        let p = add_pattern(&mut a, "i1", Some(&json!({"kind": "path", "count": 3, "path": {"inst": "i2", "sketch": "f1"}, "mode": "equal", "turn": true, "reverse": false, "name": "Along"}))).unwrap();
        let mut world = vec![("i1".to_string(), tr(5.0, 0.0, 0.0)), ("i2".to_string(), tr(0.0, 0.0, 0.0))];
        place_patterns(&mut a, &mut world, Some(&builds_path()));
        check_h("placePath", &jv::obj(vec![("p", p), ("norm", world_norm(&a, &world))]), "b6e715726ed745a5");

        let mut a = asm_base();
        add_pattern(&mut a, "i1", Some(&json!({"kind": "path", "count": 3, "path": {"inst": "i2", "sketch": "f1"}, "mode": "spacing", "spacing": 6, "turn": false, "reverse": true}))).unwrap();
        let mut world = vec![("i1".to_string(), tr(5.0, 0.0, 0.0)), ("i2".to_string(), tr(0.0, 0.0, 0.0))];
        place_patterns(&mut a, &mut world, Some(&builds_path()));
        check_h("placePathPlain", &world_norm(&a, &world), "5884bb07f0bea28d");

        let mut a = asm_base();
        add_pattern(&mut a, "i1", Some(&json!({"kind": "path", "count": 3, "path": {"inst": "i2", "sketch": "f1"}, "mode": "equal"})))
            .unwrap();
        jv::set(a.get_mut("instances").and_then(Value::as_array_mut).unwrap().get_mut(2).unwrap(), "place", jv::nums(&tr(100.0, 0.0, 0.0)));
        let mut world = vec![("i1".to_string(), tr(5.0, 0.0, 0.0)), ("i2".to_string(), tr(0.0, 0.0, 0.0))];
        place_patterns(&mut a, &mut world, None);
        check_h("placePathGone", &world_norm(&a, &world), "ce77491b2599f7bd");

        let mut a = asm_base();
        add_pattern(
            &mut a,
            "i1",
            Some(&json!({"kind": "path", "count": 5, "path": {"inst": "i2", "sketch": "f1"}, "mode": "spacing", "spacing": 10})),
        )
        .unwrap();
        let world = vec![("i1".to_string(), tr(5.0, 0.0, 0.0)), ("i2".to_string(), tr(0.0, 0.0, 0.0))];
        let first = sync_path_patterns(&mut a, &builds_path(), Some(&world));
        let second = sync_path_patterns(&mut a, &builds_path(), Some(&world));
        // the JS keeps `p` live in asm.patterns, so its copies show the synced list
        let p = a.get("patterns").and_then(|p| p.get(0)).cloned().unwrap_or(Value::Null);
        check_h(
            "syncPath",
            &jv::obj(vec![("first", first.into()), ("second", second.into()), ("p", p), ("asm", a.clone())]),
            "ff2111d2ff7d0c0e",
        );

        // read
        let read_asm = json!({
            "seq": 30,
            "parts": {"p1": {"name": "Bolt", "part": {"name": "Bolt", "features": []}}, "p2": {"name": "PathPart", "part": {"name": "PathPart", "features": []}}},
            "instances": [
                {"id": "i1", "part": "p1", "name": "A", "place": jv::nums(&ident())}, {"id": "i2", "part": "p1", "name": "B", "place": jv::nums(&ident())},
                {"id": "i3", "part": "p1", "name": "C", "place": jv::nums(&ident())}, {"id": "i4", "part": "p1", "name": "D", "place": jv::nums(&ident())},
                {"id": "i5", "part": "p1", "name": "E", "place": jv::nums(&ident())}, {"id": "i6", "part": "p1", "name": "F", "place": jv::nums(&ident())},
                {"id": "i7", "part": "p1", "name": "G", "place": jv::nums(&ident())}, {"id": "i8", "part": "p2", "name": "Path", "place": jv::nums(&ident())},
                {"id": "i9", "part": "p1", "name": "H", "place": jv::nums(&ident())}, {"id": "i10", "part": "p1", "name": "Plain", "place": jv::nums(&ident()), "pat": "gone"}
            ]
        });
        let raw = json!([
            {"id": "a1", "name": "Line", "source": "i1", "kind": "linear", "count": 3, "dir": [1, 0, 0], "spacing": 10, "copies": ["i2", "i3"]},
            {"id": "a2", "name": "", "source": "i4", "kind": "circular", "count": 3, "axisPoint": [0, 0, 0], "axisDir": [0, 0, 1], "angle": 360, "copies": ["i5", "i6"]},
            {"id": "a3", "name": "Path", "source": "i7", "kind": "path", "count": 2, "path": {"inst": "i8", "sketch": "f1"}, "mode": "equal", "spacing": 50, "turn": true, "reverse": false, "copies": ["i9"]},
            {"id": "a4", "kind": "helix", "copies": []}
        ]);
        let mut asm_r = read_asm.clone();
        let mut ids: HashSet<String> = HashSet::new();
        let mut take = |id: Option<&Value>, re: char| -> Result<String, String> {
            let Some(s) = id.and_then(Value::as_str) else { return Err("bad id".into()) };
            if !crate::re::prefixed_id(s, re) || ids.contains(s) {
                return Err("bad id".into());
            }
            ids.insert(s.to_string());
            Ok(s.to_string())
        };
        let mut notes = 0usize;
        let pts = read_patterns(Some(&raw), &mut asm_r, &mut take, Some(&mut notes)).unwrap();
        let is_copy: Vec<Value> = read_asm
            .get("instances")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .map(|i| {
                let id = js::str_of(i.get("id"));
                Value::Array(vec![Value::String(id.clone()), is_copy(&asm_r, &id).into()])
            })
            .collect();
        let of = Value::Array(vec![pattern_of(&asm_r, "i1"), pattern_of(&asm_r, "i2"), pattern_of(&asm_r, "i10")]);
        check_h(
            "read",
            &jv::obj(vec![
                ("pts", Value::Array(pts)),
                ("notes", jv::obj(vec![("dropped", jv::unum(notes))])),
                ("asm", asm_r.clone()),
                ("isCopy", Value::Array(is_copy)),
                ("of", of),
                ("qty", jv::unum(pattern_qty(&asm_r, "p1"))),
            ]),
            "91f08683e71411bf",
        );

        let base_read_asm = || {
            json!({
                "seq": 30,
                "parts": {"p1": {"name": "B", "part": {"name": "B", "features": []}}, "p2": {"name": "Q", "part": {"name": "Q", "features": []}}},
                "instances": [
                    {"id": "i1", "part": "p1", "name": "A", "place": jv::nums(&ident())}, {"id": "i2", "part": "p1", "name": "B", "place": jv::nums(&ident())},
                    {"id": "i3", "part": "p2", "name": "Q", "place": jv::nums(&ident())}, {"id": "i4", "part": "p1", "name": "D", "place": jv::nums(&ident()), "sub": "g1"}
                ]
            })
        };
        let read_err = |raw: Option<Value>| -> String {
            let mut a = base_read_asm();
            let mut ids: HashSet<String> = HashSet::new();
            let mut take = |id: Option<&Value>, re: char| -> Result<String, String> {
                let Some(s) = id.and_then(Value::as_str) else { return Err("bad id".into()) };
                if !crate::re::prefixed_id(s, re) || ids.contains(s) {
                    return Err("bad id".into());
                }
                ids.insert(s.to_string());
                Ok(s.to_string())
            };
            let mut notes = 0usize;
            let r = read_patterns(raw.as_ref(), &mut a, &mut take, Some(&mut notes));
            match r {
                Ok(_) => "ok".to_string(),
                Err(e) => format!("{e}|dropped={notes}"),
            }
        };
        let huge: Value = Value::Array(
            (0..201)
                .map(|n| json!({"id": format!("a{}", n + 1), "source": "i1", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": []}))
                .collect(),
        );
        let read_errs = Value::Array(vec![
            read_err(None).into(),
            read_err(Some(json!({}))).into(),
            read_err(Some(json!([1]))).into(),
            read_err(Some(json!([null]))).into(),
            read_err(Some(
                json!([{"id": "a1", "source": "i1", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": []}]),
            ))
            .into(),
            read_err(Some(
                json!([{"id": "a1", "source": "i1", "kind": "linear", "count": 3, "dir": [1, 0, 0], "spacing": 1, "copies": ["i2"]}]),
            ))
            .into(),
            read_err(Some(
                json!([{"id": "a1", "source": "i1", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": ["i2", "i3"]}]),
            ))
            .into(),
            read_err(Some(
                json!([{"id": "a1", "source": "i9", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": ["i2"]}]),
            ))
            .into(),
            read_err(Some(
                json!([{"id": "a1", "source": "i4", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": ["i2"]}]),
            ))
            .into(),
            read_err(Some(json!([
                {"id": "a1", "source": "i1", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": ["i2"]},
                {"id": "a2", "source": "i1", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": ["i3"]}
            ])))
            .into(),
            read_err(Some(
                json!([{"id": "x1", "source": "i1", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": ["i2"]}]),
            ))
            .into(),
            read_err(Some(
                json!([{"id": "a1", "source": "i1", "kind": "linear", "count": 2, "dir": [0, 0, 0], "spacing": 1, "copies": ["i2"]}]),
            ))
            .into(),
            read_err(Some(
                json!([{"id": "a1", "source": "i1", "kind": "linear", "count": 2, "dir": [1, 0, 0], "spacing": 1, "copies": ["i1"]}]),
            ))
            .into(),
            read_err(Some(huge)).into(),
        ]);
        check_h("readErrors", &read_errs, "2999701d3b6ae110");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
