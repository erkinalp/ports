//! rc/mesh.js — welded mesh sheets laid in a slab or a wall (cc-rc, 0.14 MW.407). No DOM, no words. Millimetres. Our own
//! layout rule from the idea (sheets laid at the concrete cover, lapped, cut at the edges and round openings, listed to
//! order); the sheet's wires, pitches and sizes and the laps are TYPED, there is no table of standard sheets and no code
//! lap rule here (results are for an engineer to check).

#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap)]

use crate::js::{max, min, round, to_number, truthy};
use serde_json::{Map, Value, json};

pub const STEEL_DENSITY: f64 = 7850.0;
pub const MAX_SHEETS: usize = 5000;
const EPS: f64 = 1e-6;

fn text(v: Option<&Value>, max_n: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(v) => crate::js::to_js_string(v),
    };
    let cleaned: String = s.chars().filter(|c| !(*c <= '\u{1f}' || *c == '\u{7f}')).collect();
    crate::js::slice16(cleaned.trim(), max_n)
}
fn numv(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    let n = to_number(v?);
    (n.is_finite() && n >= lo && n <= hi).then_some(n)
}
fn bad(code: &str, vars: Value) -> Value {
    json!({ "ok": false, "code": code, "vars": vars })
}
/// `cleanSheetType(x)` → `{ ok, type }` or `{ ok: false, code, vars }`.
pub fn clean_sheet_type(x: &Value) -> Value {
    if !x.is_object() && !x.is_array() {
        return bad("mesh-type", json!({}));
    }
    let mut o = Map::new();
    o.insert("name".into(), json!(text(x.get("name"), 40)));
    for (k, lo, hi, d) in [
        ("dL", 2.0, 32.0, 8.0),
        ("dC", 2.0, 32.0, 8.0),
        ("pL", 25.0, 600.0, 200.0),
        ("pC", 25.0, 600.0, 200.0),
        ("length", 500.0, 20000.0, 4800.0),
        ("width", 500.0, 6000.0, 2400.0),
    ] {
        let raw = x.get(k);
        let val = if raw.is_none() || raw == Some(&Value::Null) { Some(d) } else { raw.and_then(|v| numv(Some(v), lo, hi)) };
        let Some(v) = val else {
            return bad(&format!("mesh-type-{}", k.to_lowercase()), json!({ "min": lo, "max": hi }));
        };
        o.insert(k.into(), json!(v));
    }
    for k in ["ohL0", "ohL1", "ohC0", "ohC1"] {
        let raw = x.get(k);
        let val = if raw.is_none() || raw == Some(&Value::Null) { Some(0.0) } else { raw.and_then(|v| numv(Some(v), 0.0, 1000.0)) };
        let Some(v) = val else {
            return bad("mesh-type-oh", json!({ "min": 0, "max": 1000 }));
        };
        o.insert(k.into(), json!(v));
    }
    let g = |k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    if g("ohL0") + g("ohL1") >= g("length") || g("ohC0") + g("ohC1") >= g("width") {
        return bad("mesh-type-oh", json!({ "min": 0, "max": 1000 }));
    }
    o.insert("outer".into(), json!(if x.get("outer").and_then(Value::as_str) == Some("C") { "C" } else { "L" }));
    json!({ "ok": true, "type": Value::Object(o) })
}
/// `cleanMesh(x)` → `{ ok, layer }` or `{ ok: false, code, vars }`.
pub fn clean_mesh(x: &Value) -> Value {
    // JS `typeof x !== 'object'`: an array is an object there, and its missing `type` is refused as mesh-type
    if !x.is_object() && !x.is_array() {
        return bad("mesh", json!({}));
    }
    let t = clean_sheet_type(x.get("type").unwrap_or(&Value::Null));
    if t.get("ok").and_then(Value::as_bool) != Some(true) {
        return t;
    }
    let t = t.get("type").cloned().unwrap_or(json!({}));
    let w = t.get("width").and_then(Value::as_f64).unwrap_or(0.0);
    let l = t.get("length").and_then(Value::as_f64).unwrap_or(0.0);
    let field_or = |k: &str, d: f64| x.get(k).filter(|v| !v.is_null()).map_or(Some(d), |v| numv(Some(v), 0.0, 1e9));
    let lap_side = field_or("lapSide", 250.0).filter(|v| *v <= w / 2.0);
    let lap_end = field_or("lapEnd", 250.0).filter(|v| *v <= l / 2.0);
    let (Some(lap_side), Some(lap_end)) = (lap_side, lap_end) else {
        return bad("mesh-lap", json!({ "sideMax": (w / 2.0).floor(), "endMax": (l / 2.0).floor() }));
    };
    let sc = round(to_number(x.get("startCorner").unwrap_or(&json!(0))));
    let sh: [f64; 2] = match x.get("shift").and_then(Value::as_array) {
        Some(a) if a.len() == 2 => match (numv(a.first(), -1e5, 1e5), numv(a.get(1), -1e5, 1e5)) {
            (Some(a), Some(b)) => [a, b],
            _ => return bad("mesh-shift", json!({})),
        },
        _ => [0.0, 0.0],
    };
    let mut removed: Vec<f64> = Vec::new();
    if let Some(a) = x.get("removed").and_then(Value::as_array) {
        for v in a {
            let n = to_number(v);
            if n.is_finite() && n.fract() == 0.0 && n >= 0.0 && (n as i64 as usize) < MAX_SHEETS && !removed.contains(&n) {
                removed.push(n);
            }
        }
    }
    removed.sort_by(|a, b| a.total_cmp(b));
    removed.truncate(MAX_SHEETS);
    let mut moved = Map::new();
    if let Some(m) = x.get("moved").and_then(Value::as_object) {
        for (k, v) in m.iter().take(MAX_SHEETS) {
            let i = to_number(&json!(k));
            if !i.is_finite() || i.fract() != 0.0 || i < 0.0 || i >= MAX_SHEETS as f64 {
                continue;
            }
            let Some(a) = v.as_array().filter(|a| a.len() == 2) else { continue };
            let (Some(dx), Some(dy)) = (numv(a.first(), -1e5, 1e5), numv(a.get(1), -1e5, 1e5)) else { continue };
            if dx == 0.0 && dy == 0.0 {
                continue;
            }
            moved.insert(crate::js::num_to_string(i), json!([dx, dy]));
        }
    }
    let sc_i = if (0.0..=3.0).contains(&sc) { sc } else { 0.0 };
    let _ = truthy(Some(&json!(true)));
    json!({ "ok": true, "layer": {
        "type": t, "lapSide": lap_side, "lapEnd": lap_end, "startCorner": sc_i as i64,
        "stagger": x.get("stagger").is_some_and(|v| truthy(Some(v))), "shift": sh,
        "removed": removed.into_iter().map(|v| v as i64).collect::<Vec<_>>(), "moved": Value::Object(moved)
    } })
}
/// `cleanMeshLayers(kind, m)`: layer by layer; a layer that is not a valid mesh is dropped.
pub fn clean_mesh_layers(kind: &str, m: &Value) -> Value {
    if !m.is_object() && !m.is_array() {
        return json!({ "mesh": Value::Null, "dropped": [] });
    }
    let keys: &[&str] = match kind {
        "slab" => &["bottom", "top"],
        "wall" => &["near", "far"],
        _ => &[],
    };
    let mut out = Map::new();
    let mut dropped = Vec::new();
    for key in keys {
        let Some(v) = m.get(*key) else { continue };
        if v.is_null() {
            continue;
        }
        let r = clean_mesh(v);
        if r.get("ok").and_then(Value::as_bool) == Some(true) {
            if let Some(l) = r.get("layer") {
                out.insert((*key).to_string(), l.clone());
            }
        } else {
            dropped.push(json!({ "layer": key, "code": r.get("code"), "vars": r.get("vars") }));
        }
    }
    json!({ "mesh": if out.is_empty() { Value::Null } else { Value::Object(out) }, "dropped": dropped })
}
fn rect_minus(a: [f64; 4], b: [f64; 4]) -> Vec<[f64; 4]> {
    if b[0] >= a[2] - EPS || b[2] <= a[0] + EPS || b[1] >= a[3] - EPS || b[3] <= a[1] + EPS {
        return vec![a];
    }
    let mut out = Vec::new();
    if b[0] > a[0] + EPS {
        out.push([a[0], a[1], b[0], a[3]]);
    }
    if b[2] < a[2] - EPS {
        out.push([b[2], a[1], a[2], a[3]]);
    }
    let x0 = max(a[0], b[0]);
    let x1 = min(a[2], b[2]);
    if b[1] > a[1] + EPS {
        out.push([x0, a[1], x1, b[1]]);
    }
    if b[3] < a[3] - EPS {
        out.push([x0, b[3], x1, a[3]]);
    }
    out
}
fn wires_in(t: &Value, r: [f64; 4]) -> (Vec<f64>, Vec<f64>) {
    let g = |k: &str| t.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let (mut bs, mut aa) = (Vec::new(), Vec::new());
    let mut k = 0.0;
    while g("ohC0") + k * g("pL") <= g("width") - g("ohC1") + EPS {
        let b = g("ohC0") + k * g("pL");
        if b >= r[1] - EPS && b <= r[3] + EPS {
            bs.push(b);
        }
        k += 1.0;
        if k > 1e7 {
            break;
        }
    }
    let mut j = 0.0;
    while g("ohL0") + j * g("pC") <= g("length") - g("ohL1") + EPS {
        let a = g("ohL0") + j * g("pC");
        if a >= r[0] - EPS && a <= r[2] + EPS {
            aa.push(a);
        }
        j += 1.0;
        if j > 1e7 {
            break;
        }
    }
    (bs, aa)
}
fn wire_area(d: f64) -> f64 {
    std::f64::consts::PI * d * d / 4.0
}
/// `layMesh(F, el, key)` where F is the panel frame JSON `{U,V,t,openings,O,eu,ev,en}`.
pub fn lay_mesh(f: &Value, el: &Value, key: &str) -> Value {
    let Some(m) = el.get("mesh").and_then(|x| x.get(key)) else { return Value::Null };
    let t = m.get("type").cloned().unwrap_or(json!({}));
    let face = match key {
        "bottom" | "near" => 0,
        _ => 1,
    };
    let wall = el.get("kind").and_then(Value::as_str) == Some("wall");
    let cover = if wall {
        el.get("cover").and_then(Value::as_f64).unwrap_or(0.0)
    } else if face == 0 {
        el.pointer("/cover/bot").and_then(Value::as_f64).unwrap_or(0.0)
    } else {
        el.pointer("/cover/top").and_then(Value::as_f64).unwrap_or(0.0)
    };
    let u_dim = f.get("U").and_then(Value::as_f64).unwrap_or(0.0);
    let v_dim = f.get("V").and_then(Value::as_f64).unwrap_or(0.0);
    let e = cover;
    let start_corner = m.get("startCorner").and_then(Value::as_i64).unwrap_or(0) as usize;
    let flip_u = start_corner & 1 == 1;
    let flip_v = start_corner & 2 == 2;
    let w = u_dim - 2.0 * e;
    let h = v_dim - 2.0 * e;
    let g = |obj: &Value, k: &str| obj.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let d_outer = if t.get("outer").and_then(Value::as_str) == Some("L") { g(&t, "dL") } else { g(&t, "dC") };
    let d_inner = if t.get("outer").and_then(Value::as_str) == Some("L") { g(&t, "dC") } else { g(&t, "dL") };
    let h_outer = cover + d_outer / 2.0;
    let h_inner = cover + d_outer + d_inner / 2.0;
    let ft = f.get("t").and_then(Value::as_f64).unwrap_or(0.0);
    let n_outer = if face == 0 { h_outer } else { ft - h_outer };
    let n_inner = if face == 0 { h_inner } else { ft - h_inner };
    let mut res = Map::new();
    res.insert("key".into(), json!(key));
    res.insert("face".into(), json!(face));
    res.insert("cover".into(), json!(cover));
    res.insert("type".into(), t.clone());
    res.insert("lapSide".into(), m.get("lapSide").cloned().unwrap_or(Value::Null));
    res.insert("lapEnd".into(), m.get("lapEnd").cloned().unwrap_or(Value::Null));
    res.insert("area".into(), json!([e, e, u_dim - e, v_dim - e]));
    res.insert("flip".into(), json!([flip_u, flip_v]));
    res.insert("pieces".into(), json!([]));
    res.insert("sheets".into(), json!(0));
    res.insert("removed".into(), json!(0));
    res.insert("dropped".into(), json!(0));
    res.insert("tooMany".into(), json!(false));
    res.insert("heights".into(), json!({ "outer": h_outer, "inner": h_inner }));
    res.insert("n".into(), json!({ "outer": n_outer, "inner": n_inner }));
    res.insert("areaLaid".into(), json!(0));
    res.insert("weight".into(), json!(0));
    if w <= 0.0 || h <= 0.0 {
        return Value::Object(res);
    }
    let to_local = |r: [f64; 4]| -> [f64; 4] {
        [
            if flip_u { u_dim - e - r[2] } else { r[0] - e },
            if flip_v { v_dim - e - r[3] } else { r[1] - e },
            if flip_u { u_dim - e - r[0] } else { r[2] - e },
            if flip_v { v_dim - e - r[1] } else { r[3] - e },
        ]
    };
    let to_panel = |r: [f64; 4]| -> [f64; 4] {
        [
            if flip_u { u_dim - e - r[2] } else { e + r[0] },
            if flip_v { v_dim - e - r[3] } else { e + r[1] },
            if flip_u { u_dim - e - r[0] } else { e + r[2] },
            if flip_v { v_dim - e - r[1] } else { e + r[3] },
        ]
    };
    let holes: Vec<[f64; 4]> = f
        .get("openings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|o| {
            let a = o.as_array()?;
            Some(to_local([a.first()?.as_f64()? - e, a.get(1)?.as_f64()? - e, a.get(2)?.as_f64()? + e, a.get(3)?.as_f64()? + e]))
        })
        .collect();
    let sx = if flip_u { -1.0 } else { 1.0 };
    let sy = if flip_v { -1.0 } else { 1.0 };
    let lap_side = g(m, "lapSide");
    let lap_end = g(m, "lapEnd");
    let step_b = g(&t, "width") - lap_side;
    let step_a = g(&t, "length") - lap_end;
    let shift = m.get("shift").and_then(Value::as_array).cloned().unwrap_or_default();
    let sh_a = shift.first().and_then(Value::as_f64).unwrap_or(0.0) * sx;
    let sh_b = shift.get(1).and_then(Value::as_f64).unwrap_or(0.0) * sy;
    let removed: Vec<i64> = m.get("removed").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
    let moved = m.get("moved").and_then(Value::as_object).cloned().unwrap_or_default();
    let tlen = g(&t, "length");
    let twid = g(&t, "width");
    let j0 = ((-twid - sh_b) / step_b).floor() as i64 - 1;
    let j1 = ((h - sh_b) / step_b).ceil() as i64 + 1;
    struct Cand {
        row: i64,
        col: i64,
        sa: f64,
        sb: f64,
    }
    let mut cand: Vec<Cand> = Vec::new();
    let stagger = m.get("stagger").is_some_and(|v| truthy(Some(v)));
    let mut too_many = false;
    let mut j = j0;
    while j <= j1 {
        let sb = sh_b + (j as f64) * step_b;
        if !(sb + twid <= EPS || sb >= h - EPS) && !(sb + step_b <= EPS || sb - step_b + twid >= h - EPS) {
            let half = if stagger && ((j % 2) + 2) % 2 == 1 { tlen / 2.0 } else { 0.0 };
            let i0 = ((-tlen - sh_a + half) / step_a).floor() as i64 - 1;
            let i1 = ((w - sh_a + half) / step_a).ceil() as i64 + 1;
            let mut i = i0;
            while i <= i1 {
                let sa = sh_a + (i as f64) * step_a - half;
                if !(sa + tlen <= EPS || sa >= w - EPS) && !(sa + step_a <= EPS || sa - step_a + tlen >= w - EPS) {
                    cand.push(Cand { row: j, col: i, sa, sb });
                }
                i += 1;
            }
            if cand.len() > MAX_SHEETS {
                too_many = true;
                break;
            }
        }
        j += 1;
    }
    if cand.len() > MAX_SHEETS {
        cand.truncate(MAX_SHEETS);
    }
    let mut pieces: Vec<Value> = Vec::new();
    let mut sheets = 0.0;
    let mut removed_n = 0.0;
    let mut dropped_n = 0.0;
    let mut area_laid = 0.0;
    let mut weight = 0.0;
    let area = [0.0, 0.0, w, h];
    for (k, c) in cand.iter().enumerate() {
        let mv = moved.get(&k.to_string()).and_then(Value::as_array);
        let sa = c.sa + mv.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0) * sx;
        let sb = c.sb + mv.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0) * sy;
        sheets += 1.0;
        if removed.contains(&(k as i64)) {
            removed_n += 1.0;
            continue;
        }
        let whole = [sa, sb, sa + tlen, sb + twid];
        let clip = [max(whole[0], area[0]), max(whole[1], area[1]), min(whole[2], area[2]), min(whole[3], area[3])];
        if clip[2] - clip[0] <= EPS || clip[3] - clip[1] <= EPS {
            continue;
        }
        let mut parts = vec![clip];
        for hh in &holes {
            parts = parts.into_iter().flat_map(|p| rect_minus(p, *hh)).collect();
        }
        let intact = parts.len() == 1
            && parts.first().is_some_and(|p| {
                (p[0] - whole[0]).abs() < EPS
                    && (p[1] - whole[1]).abs() < EPS
                    && (p[2] - whole[2]).abs() < EPS
                    && (p[3] - whole[3]).abs() < EPS
            });
        for p in parts {
            let len = p[2] - p[0];
            let wid = p[3] - p[1];
            if len < g(&t, "pC") - EPS || wid < g(&t, "pL") - EPS {
                dropped_n += 1.0;
                continue;
            }
            let local = [p[0] - sa, p[1] - sb, p[2] - sa, p[3] - sb];
            let (bs, ass) = wires_in(&t, local);
            if bs.is_empty() || ass.is_empty() {
                dropped_n += 1.0;
                continue;
            }
            let wire_length = (bs.len() as f64) * len + (ass.len() as f64) * wid;
            let wgt = ((bs.len() as f64) * len * wire_area(g(&t, "dL")) + (ass.len() as f64) * wid * wire_area(g(&t, "dC")))
                * STEEL_DENSITY
                * 1e-9;
            pieces.push(json!({
                "sheet": k, "row": c.row, "col": c.col, "rect": to_panel(p), "local": local,
                "length": len, "width": wid, "full": intact, "nL": bs.len(), "nC": ass.len(),
                "wireLength": wire_length, "weight": wgt, "mark": ""
            }));
            area_laid += len * wid;
            weight += wgt;
        }
    }
    res.insert("pieces".into(), Value::Array(pieces));
    res.insert("sheets".into(), json!(sheets));
    res.insert("removed".into(), json!(removed_n));
    res.insert("dropped".into(), json!(dropped_n));
    res.insert("tooMany".into(), json!(too_many));
    res.insert("areaLaid".into(), json!(area_laid));
    res.insert("weight".into(), json!(weight));
    Value::Object(res)
}
fn size_key(t: &Value) -> String {
    let g = |k: &str| t.get(k).map(crate::js::to_js_string).unwrap_or_default();
    format!(
        "{}/{}/{}/{}/{}/{}/{}/{}/{}/{}/{}",
        g("dL"),
        g("dC"),
        g("pL"),
        g("pC"),
        g("length"),
        g("width"),
        g("ohL0"),
        g("ohL1"),
        g("ohC0"),
        g("ohC1"),
        g("outer")
    )
}
fn letters(n: usize) -> String {
    let mut n = n + 1;
    let mut s = String::new();
    while n > 0 {
        let r = (n - 1) % 26;
        s = format!("{}{}", (b'a' + r as u8) as char, s);
        n = (n - 1) / 26;
    }
    s
}
/// `assignMarks(laids)`: marks M1, M2 for full sheets by type; M1a, M1b … for the cut sizes.
pub fn assign_marks(mut laids: Value) -> Value {
    let mut type_mark: Vec<(String, String)> = Vec::new();
    let mark_of = |t: &Value, tm: &mut Vec<(String, String)>| -> String {
        let k = size_key(t);
        if let Some((_, m)) = tm.iter().find(|(kk, _)| *kk == k) {
            return m.clone();
        }
        let m = format!("M{}", tm.len() + 1);
        tm.push((k, m.clone()));
        m
    };
    if let Some(arr) = laids.as_array_mut() {
        for l in arr.iter() {
            if !l.is_null()
                && let Some(t) = l.get("type")
            {
                mark_of(t, &mut type_mark);
            }
        }
        let mut cuts: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for l in arr.iter_mut() {
            if l.is_null() {
                continue;
            }
            let Some(t) = l.get("type").cloned() else { continue };
            let k = size_key(&t);
            let base = mark_of(&t, &mut type_mark);
            let idx = match cuts.iter().position(|(kk, _)| *kk == k) {
                Some(i) => i,
                None => {
                    cuts.push((k, Vec::new()));
                    cuts.len().saturating_sub(1)
                }
            };
            let Some((_, cm)) = cuts.get_mut(idx) else { continue };
            if let Some(ps) = l.get_mut("pieces").and_then(Value::as_array_mut) {
                for p in ps {
                    if p.get("full").and_then(Value::as_bool) == Some(true) {
                        if let Some(o) = p.as_object_mut() {
                            o.insert("mark".into(), json!(base));
                        }
                        continue;
                    }
                    let len = round(p.get("length").and_then(Value::as_f64).unwrap_or(0.0));
                    let wid = round(p.get("width").and_then(Value::as_f64).unwrap_or(0.0));
                    let ck = format!(
                        "{}x{}:{}/{}",
                        crate::js::num_to_string(len),
                        crate::js::num_to_string(wid),
                        p.get("nL").cloned().unwrap_or(json!(0)),
                        p.get("nC").cloned().unwrap_or(json!(0))
                    );
                    let m = if let Some((_, mm)) = cm.iter().find(|(kk, _)| *kk == ck) {
                        mm.clone()
                    } else {
                        let m = format!("{}{}", base, letters(cm.len()));
                        cm.push((ck, m.clone()));
                        m
                    };
                    if let Some(o) = p.as_object_mut() {
                        o.insert("mark".into(), json!(m));
                    }
                }
            }
        }
    }
    laids
}
/// `meshList(laids)`: rows per mark with size/counts/area/weight and totals.
pub fn mesh_list(laids: &Value) -> Value {
    let mut rows: Vec<Map<String, Value>> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for l in laids.as_array().into_iter().flatten() {
        if l.is_null() {
            continue;
        }
        let Some(t) = l.get("type") else { continue };
        let full = t.get("length").and_then(Value::as_f64).unwrap_or(0.0) * t.get("width").and_then(Value::as_f64).unwrap_or(0.0);
        for p in l.get("pieces").and_then(Value::as_array).into_iter().flatten() {
            let mark = p.get("mark").and_then(Value::as_str).unwrap_or("");
            let len = p.get("length").and_then(Value::as_f64).unwrap_or(0.0);
            let wid = p.get("width").and_then(Value::as_f64).unwrap_or(0.0);
            let key = format!(
                "{}|{}x{}|{}/{}",
                mark,
                crate::js::num_to_string(round(len)),
                crate::js::num_to_string(round(wid)),
                p.get("nL").cloned().unwrap_or(json!(0)),
                p.get("nC").cloned().unwrap_or(json!(0))
            );
            if let Some(i) = keys.iter().position(|k| *k == key) {
                if let Some(r) = rows.get_mut(i) {
                    let count = r.get("count").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                    let al = r.get("areaLaid").and_then(Value::as_f64).unwrap_or(0.0) + len * wid;
                    let ab = r.get("areaBought").and_then(Value::as_f64).unwrap_or(0.0) + full;
                    let wt =
                        r.get("weight").and_then(Value::as_f64).unwrap_or(0.0) + p.get("weight").and_then(Value::as_f64).unwrap_or(0.0);
                    r.insert("count".into(), json!(count));
                    r.insert("areaLaid".into(), json!(al));
                    r.insert("areaBought".into(), json!(ab));
                    r.insert("weight".into(), json!(wt));
                }
            } else {
                let mut r = Map::new();
                r.insert("mark".into(), json!(mark));
                r.insert("full".into(), p.get("full").cloned().unwrap_or(json!(false)));
                r.insert("type".into(), t.clone());
                r.insert("length".into(), json!(len));
                r.insert("width".into(), json!(wid));
                r.insert("nL".into(), p.get("nL").cloned().unwrap_or(json!(0)));
                r.insert("nC".into(), p.get("nC").cloned().unwrap_or(json!(0)));
                r.insert("count".into(), json!(1.0));
                r.insert("areaLaid".into(), json!(len * wid));
                r.insert("areaBought".into(), json!(full));
                r.insert("weight".into(), json!(p.get("weight").and_then(Value::as_f64).unwrap_or(0.0)));
                keys.push(key);
                rows.push(r);
            }
        }
    }
    rows.sort_by(|a, b| {
        let ma = a.get("mark").and_then(Value::as_str).unwrap_or("");
        let mb = b.get("mark").and_then(Value::as_str).unwrap_or("");
        crate::js::locale_compare_num(ma, mb).total_cmp(&0.0)
    });
    let mut tot = Map::new();
    let mut count = 0.0;
    let mut al = 0.0;
    let mut ab = 0.0;
    let mut wt = 0.0;
    for r in &rows {
        count += r.get("count").and_then(Value::as_f64).unwrap_or(0.0);
        al += r.get("areaLaid").and_then(Value::as_f64).unwrap_or(0.0);
        ab += r.get("areaBought").and_then(Value::as_f64).unwrap_or(0.0);
        wt += r.get("weight").and_then(Value::as_f64).unwrap_or(0.0);
    }
    tot.insert("count".into(), json!(count));
    tot.insert("areaLaid".into(), json!(al));
    tot.insert("areaBought".into(), json!(ab));
    tot.insert("weight".into(), json!(wt));
    json!({ "rows": rows.into_iter().map(Value::Object).collect::<Vec<_>>(), "totals": Value::Object(tot) })
}

/// `meshWires(F, L, piece)`: every wire of a piece as 3D end points `[p0, p1, d, "L"|"C", outer]`.
pub fn mesh_wires(f: &Value, l: &Value, piece: &Value) -> Vec<Value> {
    let t = l.get("type").cloned().unwrap_or(json!({}));
    let local_a = piece.get("local").and_then(Value::as_array).cloned().unwrap_or_default();
    let rect_a = piece.get("rect").and_then(Value::as_array).cloned().unwrap_or_default();
    let g = |a: &[Value], i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    let (a0, b0) = (g(&local_a, 0), g(&local_a, 1));
    let (u0, v0, u1, v1) = (g(&rect_a, 0), g(&rect_a, 1), g(&rect_a, 2), g(&rect_a, 3));
    let (bs, ass) = wires_in(&t, [a0, b0, g(&local_a, 2), g(&local_a, 3)]);
    let o = f.get("O").and_then(Value::as_array).cloned().unwrap_or_default();
    let eu = f.get("eu").and_then(Value::as_array).cloned().unwrap_or_default();
    let ev = f.get("ev").and_then(Value::as_array).cloned().unwrap_or_default();
    let en = f.get("en").and_then(Value::as_array).cloned().unwrap_or_default();
    let p = |u: f64, v: f64, n: f64| -> Value {
        json!([
            g(&o, 0) + g(&eu, 0) * u + g(&ev, 0) * v + g(&en, 0) * n,
            g(&o, 1) + g(&eu, 1) * u + g(&ev, 1) * v + g(&en, 1) * n,
            g(&o, 2) + g(&eu, 2) * u + g(&ev, 2) * v + g(&en, 2) * n
        ])
    };
    let outer_l = t.get("outer").and_then(Value::as_str) == Some("L");
    let n_l = if outer_l {
        l.pointer("/n/outer").and_then(Value::as_f64).unwrap_or(0.0)
    } else {
        l.pointer("/n/inner").and_then(Value::as_f64).unwrap_or(0.0)
    };
    let n_c = if outer_l {
        l.pointer("/n/inner").and_then(Value::as_f64).unwrap_or(0.0)
    } else {
        l.pointer("/n/outer").and_then(Value::as_f64).unwrap_or(0.0)
    };
    let flip = l.get("flip").and_then(Value::as_array).cloned().unwrap_or_default();
    let fu = flip.first().and_then(Value::as_bool).unwrap_or(false);
    let fv = flip.get(1).and_then(Value::as_bool).unwrap_or(false);
    let map_u = |a: f64| if fu { u1 - (a - a0) } else { u0 + (a - a0) };
    let map_v = |b: f64| if fv { v1 - (b - b0) } else { v0 + (b - b0) };
    let mut out = Vec::new();
    for b in bs {
        let m = map_v(b);
        out.push(json!([
            p(if fu { u1 } else { u0 }, m, n_l),
            p(if fu { u0 } else { u1 }, m, n_l),
            t.get("dL").cloned().unwrap_or(Value::Null),
            "L",
            outer_l
        ]));
    }
    for a in ass {
        let m = map_u(a);
        out.push(json!([
            p(m, if fv { v1 } else { v0 }, n_c),
            p(m, if fv { v0 } else { v1 }, n_c),
            t.get("dC").cloned().unwrap_or(Value::Null),
            "C",
            !outer_l
        ]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean_lay_marks_and_list() {
        let st = clean_sheet_type(&json!({ "name": "A", "dL": 8, "dC": 8, "pL": 200, "pC": 200, "length": 4800, "width": 2400 }));
        assert_eq!(st["ok"], json!(true));
        assert_eq!(st["type"]["outer"], json!("L"));
        assert_eq!(clean_sheet_type(&json!({ "length": 10 }))["code"], json!("mesh-type-length"));
        let m = clean_mesh(&json!({ "type": { "length": 4800, "width": 2400 }, "lapSide": 250, "lapEnd": 250 }));
        assert_eq!(m["ok"], json!(true));
        assert_eq!(clean_mesh(&json!({ "type": { "length": 4800, "width": 2400 }, "lapSide": 2000 }))["code"], json!("mesh-lap"));
        let layers = clean_mesh_layers(
            "slab",
            &json!({ "bottom": { "type": { "length": 4800, "width": 2400 } }, "top": { "type": { "length": 1 } } }),
        );
        assert!(layers["mesh"]["bottom"].is_object());
        assert_eq!(layers["dropped"][0]["layer"], json!("top"));
        let f = json!({ "U": 3000.0, "V": 6000.0, "t": 200.0, "openings": [], "O": [0.0, 0.0, 0.0], "eu": [1.0, 0.0, 0.0], "ev": [0.0, 1.0, 0.0], "en": [0.0, 0.0, 1.0] });
        let el = json!({ "kind": "slab", "cover": { "bot": 40.0, "top": 40.0 }, "mesh": { "bottom": m["layer"].clone() } });
        let laid = lay_mesh(&f, &el, "bottom");
        assert_eq!(laid["face"].as_f64(), Some(0.0));
        let pieces = laid["pieces"].as_array().map_or(0, Vec::len);
        assert!(pieces >= 2, "sheet pieces laid: {pieces}");
        assert!(laid["sheets"].as_f64().unwrap_or(0.0) >= pieces as f64);
        assert!(laid["areaLaid"].as_f64().unwrap_or(0.0) > 3000.0 * 5920.0);
        assert!(laid["heights"]["outer"].as_f64().unwrap_or(0.0) > 40.0);
        let mut laids = json!([laid]);
        let marked = assign_marks(laids.clone());
        assert!(marked[0]["pieces"][0]["mark"].as_str().is_some_and(|s| s.starts_with('M')));
        let list = mesh_list(&marked);
        assert!(list["totals"]["count"].as_f64().unwrap_or(0.0) >= 2.0);
        let wires = mesh_wires(&f, &laid, &marked[0]["pieces"][0]);
        assert_eq!(wires[0], json!([[40.0, 40.0, 44.0], [2960.0, 40.0, 44.0], 8.0, "L", true]));
        assert_eq!(wires[1], json!([[40.0, 240.0, 44.0], [2960.0, 240.0, 44.0], 8.0, "L", true]));
        assert_eq!(wires[2], json!([[40.0, 440.0, 44.0], [2960.0, 440.0, 44.0], 8.0, "L", true]));
        laids = marked;
        let _ = laids;
        let _ = max(1.0, 2.0);
        let _ = min(1.0, 2.0);
        let _: usize = 0;
        let _ = numv(Some(&json!(1.0)), 0.0, 2.0);
    }
}
