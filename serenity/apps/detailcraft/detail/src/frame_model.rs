//! frame-model.js — analytical section properties from a section outline (0.6 LC.4): polygon area/centroid/moments
//! (`polySection`), the catalogue torsion constant (`torsionJ`) and `sectionOf` (principal-axis handling for angles).

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]
use crate::profiles::Profile;
use crate::sections::Loop;
use serde_json::{Value, json};

/// `polySection(loops)`: area, centroid and second moments of an outline in (u, v).
pub fn poly_section(loops: &[Loop]) -> Value {
    let mut a: f64 = 0.0;
    let mut su: f64 = 0.0;
    let mut sv: f64 = 0.0;
    let mut iuu: f64 = 0.0;
    let mut ivv: f64 = 0.0;
    let mut iuv: f64 = 0.0;
    for (k, lp) in loops.iter().enumerate() {
        let n = lp.len();
        let (mut aa, mut s1, mut s2, mut i1, mut i2, mut i12): (f64, f64, f64, f64, f64, f64) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for i in 0..n {
            let u0: f64 = lp[i][0];
            let v0: f64 = lp[i][1];
            let u1: f64 = lp[(i + 1) % n][0];
            let v1: f64 = lp[(i + 1) % n][1];
            let c = u0 * v1 - u1 * v0;
            aa += c;
            s1 += (u0 + u1) * c;
            s2 += (v0 + v1) * c;
            i2 += (u0 * u0 + u0 * u1 + u1 * u1) * c;
            i1 += (v0 * v0 + v0 * v1 + v1 * v1) * c;
            i12 += (u0 * v1 + 2.0 * u0 * v0 + 2.0 * u1 * v1 + u1 * v0) * c;
        }
        let sign = (if k == 0 { 1.0 } else { -1.0 }) * if aa == 0.0 { 1.0 } else { aa.signum() };
        a += sign * aa / 2.0;
        su += sign * s1 / 6.0;
        sv += sign * s2 / 6.0;
        ivv += sign * i2 / 12.0;
        iuu += sign * i1 / 12.0;
        iuv += sign * i12 / 24.0;
    }
    let cu = su / a;
    let cv = sv / a;
    let iyy = iuu - a * cv * cv;
    let izz = ivv - a * cu * cu;
    let iyz = iuv - a * cu * cv;
    let m = (iyy + izz) / 2.0;
    let r = ((iyy - izz) / 2.0).hypot(iyz);
    let angle = 0.5 * (-2.0 * iyz).atan2(iyy - izz) * 180.0 / std::f64::consts::PI;
    json!({
        "A": a, "cu": cu, "cv": cv, "Iyy": iyy, "Izz": izz, "Iyz": iyz,
        "I1": m + r, "I2": m - r,
        "angle": if iyz.abs() < 1e-9 * (iyy + izz) { 0.0 } else { angle }
    })
}
/// `torsionJ(p)` for a catalogue-style section.
pub fn torsion_j(p: &ShapeFields) -> f64 {
    let kind = p.kind.as_str();
    match kind {
        "I" => {
            if p.r > 0.0 {
                let (b, t_f, d, t_w, r) = (p.bf, p.tf, p.d, p.tw, p.r);
                let a = -0.042 + 0.2204 * t_w / t_f + 0.1355 * r / t_f - 0.0865 * r * t_w / (t_f * t_f) - 0.0725 * t_w * t_w / (t_f * t_f);
                let d1 = ((t_f + r).powi(2) + (r + t_w / 4.0) * t_w) / (2.0 * r + t_f);
                return 2.0 / 3.0 * b * t_f.powi(3) + (d - 2.0 * t_f) * t_w.powi(3) / 3.0 + 2.0 * a * d1.powi(4) - 0.420 * t_f.powi(4);
            }
            (2.0 * p.bf * p.tf.powi(3) + (p.d - p.tf) * p.tw.powi(3)) / 3.0
        }
        "C" => (2.0 * p.bf * p.tf.powi(3) + (p.d - p.tf) * p.tw.powi(3)) / 3.0,
        "L" => {
            let h = if p.h > 0.0 { p.h } else { p.b };
            ((p.b - p.t / 2.0) + (h - p.t / 2.0)) * p.t.powi(3) / 3.0
        }
        "RHS" => {
            let t = p.t;
            let am = (p.h - t) * (p.b - t);
            let per = 2.0 * ((p.h - t) + (p.b - t));
            4.0 * am * am * t / per
        }
        "CHS" => std::f64::consts::PI * (p.dd.powi(4) - (p.dd - 2.0 * p.t).powi(4)) / 32.0,
        "PL" => {
            let b = p.b.max(p.t);
            let t = p.b.min(p.t);
            b * t.powi(3) * (1.0 / 3.0 - 0.21 * (t / b) * (1.0 - t.powi(4) / (12.0 * b.powi(4))))
        }
        "T" => (p.bf * p.tf.powi(3) + (p.d - p.tf / 2.0) * p.tw.powi(3)) / 3.0,
        _ => f64::NAN,
    }
}
/// The shape fields `torsionJ` reads (all in mm).
pub struct ShapeFields {
    pub kind: String,
    pub bf: f64,
    pub tf: f64,
    pub d: f64,
    pub tw: f64,
    pub r: f64,
    pub b: f64,
    pub t: f64,
    pub h: f64,
    pub dd: f64,
}
fn fields(p: &Profile) -> ShapeFields {
    let s = &p.s;
    let f = |v: Option<f64>| v.unwrap_or(f64::NAN);
    ShapeFields {
        kind: s.kind.clone(),
        bf: f(s.bf),
        tf: f(s.tf),
        d: f(s.d),
        tw: f(s.tw),
        r: s.r.unwrap_or(0.0),
        b: f(s.b),
        t: f(s.t),
        h: s.h.unwrap_or(f(s.b)),
        dd: f(s.dd),
    }
}
/// `sectionOf(p, name)` (name defaults to p.name): area, Iy/Iz (principal for a rolled angle) and J.
pub fn section_of(p: &Profile, name: Option<&str>) -> Value {
    let loops = crate::sections::outline(&p.s, 16);
    let s = poly_section(&loops);
    let j = torsion_j(&fields(p));
    let a = if p.area.is_finite() && p.area > 0.0 { p.area } else { s["A"].as_f64().unwrap_or(0.0) };
    let angle = s["angle"].as_f64().unwrap_or(0.0);
    let nm = name.map(str::to_string).unwrap_or_else(|| p.name.clone());
    if angle == 0.0 {
        json!({ "name": nm, "A": a, "Iy": s["Iyy"], "Iz": s["Izz"], "J": j, "roll": 0.0 })
    } else {
        json!({ "name": nm, "A": a, "Iy": s["I1"], "Iz": s["I2"], "J": j, "roll": angle })
    }
}

pub const FORMAT: &str = "cadcraft-frame";
pub const VERSION: i64 = 1;
pub const G_ACC: f64 = 9.80665;
/// `RELEASES` presets.
pub fn releases() -> Value {
    json!({
        "rigid": [false, false, false, false, false, false],
        "pinned": [false, false, false, false, true, true],
        "truss": [false, false, false, true, true, true]
    })
}
pub const LOAD_DIRS: [&str; 6] = ["X", "Y", "Z", "x", "y", "z"];
pub const CASE_KINDS: [&str; 7] = ["dead", "live", "roof", "wind", "snow", "seismic", "other"];
pub const SHARES: [&str; 2] = ["length", "equal"];
pub const TOTAL_DIRS: [&str; 3] = ["X", "Y", "Z"];
fn text_of(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(max).collect()
}
fn fin(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    let n = crate::js::num(v);
    if n.is_finite() && n >= lo && n <= hi { Some(n) } else { None }
}
fn bools6(v: Option<&Value>) -> Option<Vec<bool>> {
    let a = v?.as_array()?;
    if a.len() != 6 {
        return None;
    }
    Some(a.iter().map(|x| x == &json!(true) || x == &json!(1)).collect())
}
/// `cleanShape(sh)`: I, RHS or CHS shape read by the design checks, or null.
pub fn clean_shape(sh: &Value) -> Option<Value> {
    let v = |k: &str, lo: f64, hi: f64| sh.get(k).and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= lo && *x <= hi);
    let kind = sh.get("kind").and_then(Value::as_str)?;
    if kind == "RHS" {
        let (h, b, t) = (v("h", 1.0, 5000.0)?, v("b", 1.0, 5000.0)?, v("t", 0.1, 500.0)?);
        let ro = sh.get("ro").and_then(Value::as_f64).unwrap_or(2.0 * t);
        if !(0.0..=1000.0).contains(&ro) || 2.0 * t + 1.0 >= h.min(b) {
            return None;
        }
        let mut o = json!({ "kind": "RHS", "h": h, "b": b, "t": t, "ro": ro });
        if sh.get("hot").and_then(Value::as_bool) == Some(true) {
            o["hot"] = json!(true);
        }
        return Some(o);
    }
    if kind == "CHS" {
        let (d, t) = (v("D", 1.0, 5000.0)?, v("t", 0.1, 500.0)?);
        if 2.0 * t + 1.0 >= d {
            return None;
        }
        let mut o = json!({ "kind": "CHS", "D": d, "t": t });
        if sh.get("hot").and_then(Value::as_bool) == Some(true) {
            o["hot"] = json!(true);
        }
        return Some(o);
    }
    if kind != "I" {
        return None;
    }
    let (d, bf, tw, tf) = (v("d", 1.0, 5000.0)?, v("bf", 1.0, 2000.0)?, v("tw", 0.1, 500.0)?, v("tf", 0.1, 500.0)?);
    let r = sh.get("r").and_then(Value::as_f64).unwrap_or(0.0);
    if !(0.0..=200.0).contains(&r) || 2.0 * tf + 1.0 >= d || tw >= bf {
        return None;
    }
    let mut o = json!({ "kind": "I", "d": d, "bf": bf, "tw": tw, "tf": tf, "r": r });
    if sh.get("welded").and_then(Value::as_bool) == Some(true) {
        o["welded"] = json!(true);
    }
    Some(o)
}
fn clean_load(l: &Value, node_ids: &[String], mem_ids: &[String]) -> Option<Value> {
    if !l.is_object() {
        return None;
    }
    let ty = l.get("type").and_then(Value::as_str)?;
    if ty == "node" {
        let node = text_of(l.get("node"), 40);
        let f = l.get("F").and_then(Value::as_array).filter(|a| a.len() == 6)?;
        let fv: Option<Vec<f64>> = f.iter().map(|x| fin(Some(x), -1e12, 1e12)).collect();
        let fv = fv?;
        if !node_ids.contains(&node) {
            return None;
        }
        return Some(json!({ "type": "node", "node": node, "F": fv }));
    }
    if ty == "total" {
        let f = fin(l.get("F"), -1e12, 1e12)?;
        let members: Vec<String> = l
            .get("members")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(50000)
            .map(|m| text_of(Some(m), 40))
            .filter(|m| mem_ids.contains(m))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let dir = l.get("dir").and_then(Value::as_str).unwrap_or("");
        let share = l.get("share").and_then(Value::as_str).unwrap_or("");
        if !TOTAL_DIRS.contains(&dir) || !SHARES.contains(&share) || members.is_empty() {
            return None;
        }
        return Some(json!({ "type": "total", "members": members, "dir": dir, "F": f, "share": share }));
    }
    let member = text_of(l.get("member"), 40);
    let dir = l.get("dir").and_then(Value::as_str).unwrap_or("");
    if !mem_ids.contains(&member) || !LOAD_DIRS.contains(&dir) {
        return None;
    }
    if ty == "udl" {
        let w = fin(l.get("w"), -1e12, 1e12)?;
        let w2 = match l.get("w2") {
            None | Some(Value::Null) => None,
            v => Some(fin(v, -1e12, 1e12)?),
        };
        let a = match l.get("a") {
            None | Some(Value::Null) => None,
            v => Some(fin(v, 0.0, 1e12)?),
        };
        let b = match l.get("b") {
            None | Some(Value::Null) => None,
            v => Some(fin(v, 0.0, 1e12)?),
        };
        if let (Some(a), Some(b)) = (a, b)
            && b <= a
        {
            return None;
        }
        let mut o = json!({ "type": "udl", "member": member, "dir": dir, "w": w });
        if let Some(w2) = w2
            && w2 != w
        {
            o["w2"] = json!(w2);
        }
        if let Some(a) = a {
            o["a"] = json!(a);
        }
        if let Some(b) = b {
            o["b"] = json!(b);
        }
        return Some(o);
    }
    if ty == "point" {
        let p = fin(l.get("P"), -1e12, 1e12)?;
        let a = fin(l.get("a"), 0.0, 1e12)?;
        return Some(json!({ "type": "point", "member": member, "dir": dir, "P": p, "a": a }));
    }
    None
}
fn unit3(a: [f64; 3]) -> [f64; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}
/// `axesOf(pi, pj, rollDeg)`: member local axes ex/ey/ez and length.
pub fn axes_of(pi: [f64; 3], pj: [f64; 3], roll_deg: f64) -> Value {
    let d = [pj[0] - pi[0], pj[1] - pi[1], pj[2] - pi[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let ex = [d[0] / l, d[1] / l, d[2] / l];
    let mut ez = if ex[2].abs() > 0.999999 { [1.0, 0.0, 0.0] } else { unit3([-ex[2] * ex[0], -ex[2] * ex[1], 1.0 - ex[2] * ex[2]]) };
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let mut ey = cross(ez, ex);
    if roll_deg != 0.0 {
        let r = roll_deg * std::f64::consts::PI / 180.0;
        let (c, s) = (r.cos(), r.sin());
        let y2 = [c * ey[0] + s * ez[0], c * ey[1] + s * ez[1], c * ey[2] + s * ez[2]];
        let z2 = [-s * ey[0] + c * ez[0], -s * ey[1] + c * ez[1], -s * ey[2] + c * ez[2]];
        ey = y2;
        ez = z2;
    }
    json!({ "L": l, "ex": ex, "ey": ey, "ez": ez })
}
/// `memberAxes(model, m)`: local axes of a model member from its nodes.
pub fn member_axes(model: &Value, m: &Value) -> Value {
    let node = |id: &str| -> [f64; 3] {
        let n =
            model.get("nodes").and_then(Value::as_array).into_iter().flatten().find(|n| n.get("id").and_then(Value::as_str) == Some(id));
        [
            n.and_then(|n| n.get("x")).and_then(Value::as_f64).unwrap_or(0.0),
            n.and_then(|n| n.get("y")).and_then(Value::as_f64).unwrap_or(0.0),
            n.and_then(|n| n.get("z")).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    };
    let pi = node(m.get("i").and_then(Value::as_str).unwrap_or(""));
    let pj = node(m.get("j").and_then(Value::as_str).unwrap_or(""));
    axes_of(pi, pj, m.get("roll").and_then(Value::as_f64).unwrap_or(0.0))
}
/// `totalRows(load, lengthOf)`: shares of a total load by length or equal.
pub fn total_rows(load: &Value, length_of: &dyn Fn(&str) -> f64) -> Vec<Value> {
    let f = load.get("F").and_then(Value::as_f64).unwrap_or(0.0);
    let share = load.get("share").and_then(Value::as_str).unwrap_or("length");
    let list: Vec<(String, f64)> = load
        .get("members")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| m.as_str().map(str::to_string))
        .map(|id| {
            let l = length_of(&id);
            (id, l)
        })
        .filter(|(_, l)| *l > 0.0)
        .collect();
    let n = list.len() as f64;
    let sum: f64 = list.iter().map(|(_, l)| *l).sum();
    list.into_iter()
        .map(|(member, l)| {
            json!({
                "member": member, "L": l,
                "F": if share == "equal" { f / n } else { f * (l / sum) },
                "w": if share == "equal" { f / (n * l) } else { f / sum }
            })
        })
        .collect()
}
/// `totalLines(loads, lengthOf)`.
pub fn total_lines(loads: &[Value], length_of: &dyn Fn(&str) -> f64) -> Vec<Value> {
    let mut out = Vec::new();
    for l in loads {
        if l.get("type").and_then(Value::as_str) == Some("total") {
            for r in total_rows(l, length_of) {
                out.push(json!({ "type": "udl", "member": r["member"], "dir": l.get("dir"), "w": r["w"] }));
            }
        } else {
            out.push(l.clone());
        }
    }
    out
}
/// `expandTotals(model)`: replace total loads by equivalent udls (no-op when there are none).
pub fn expand_totals(model: &Value) -> Value {
    let has = model.get("cases").and_then(Value::as_array).into_iter().flatten().any(|c| {
        c.get("loads").and_then(Value::as_array).into_iter().flatten().any(|l| l.get("type").and_then(Value::as_str) == Some("total"))
    });
    if !has {
        return model.clone();
    }
    let nodes = model.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut lens: Vec<(String, f64)> = Vec::new();
    for m in model.get("members").and_then(Value::as_array).into_iter().flatten() {
        let a = member_axes(&json!({ "nodes": nodes, "members": [] }), m);
        if let Some(id) = m.get("id").and_then(Value::as_str) {
            lens.push((id.to_string(), a["L"].as_f64().unwrap_or(0.0)));
        }
    }
    let length_of = |id: &str| lens.iter().find(|(k, _)| k == id).map(|(_, l)| *l).unwrap_or(0.0);
    let mut out = model.clone();
    if let Some(cases) = out.get_mut("cases").and_then(Value::as_array_mut) {
        for c in cases {
            if let Some(loads) = c.get("loads").and_then(Value::as_array).cloned() {
                c["loads"] = json!(total_lines(&loads, &length_of));
            }
        }
    }
    out
}
/// `totalsOf(cases, lengthOf)`: every total load with its shares and the count of missing members.
pub fn totals_of(cases: &Value, length_of: &dyn Fn(&str) -> f64) -> Vec<Value> {
    let mut out = Vec::new();
    for c in cases.as_array().into_iter().flatten() {
        for l in c.get("loads").and_then(Value::as_array).into_iter().flatten() {
            if l.get("type").and_then(Value::as_str) != Some("total") {
                continue;
            }
            let rows = total_rows(l, length_of);
            let missing = l.get("members").and_then(Value::as_array).map_or(0, |a| a.len()) as i64 - rows.len() as i64;
            let mut rows: Vec<Value> = rows;
            for r in &mut rows {
                r["label"] = r["member"].clone();
            }
            out.push(json!({
                "case": c.get("id"), "name": c.get("name"), "dir": l.get("dir"), "F": l.get("F"),
                "share": l.get("share"), "rows": rows, "missing": missing
            }));
        }
    }
    out
}
/// `totalNotes(totals)`: notes for missing members/no rows.
pub fn total_notes(totals: &[Value]) -> Vec<Value> {
    let lost: i64 = totals
        .iter()
        .map(|t| {
            if t.get("rows").and_then(Value::as_array).is_some_and(|r| !r.is_empty()) {
                t.get("missing").and_then(Value::as_i64).unwrap_or(0)
            } else {
                0
            }
        })
        .sum();
    let none = totals.iter().filter(|t| t.get("rows").and_then(Value::as_array).is_none_or(Vec::is_empty)).count();
    let mut out = Vec::new();
    if lost > 0 {
        out.push(json!({ "key": "frame.note.total-missing", "n": lost }));
    }
    if none > 0 {
        out.push(json!({ "key": "frame.note.total-none", "n": none }));
    }
    out
}

fn uniq_warn(list: Vec<Value>, kind: &str, warnings: &mut Vec<Value>) -> Vec<Value> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for x in list {
        let id = x.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        if seen.contains(&id) {
            warnings.push(json!({ "code": "duplicate", "kind": kind, "id": id }));
            continue;
        }
        seen.push(id);
        out.push(x);
    }
    out
}
/// `cleanFrame(obj)`: untrusted frame model → a clean model + warnings. Plates/diaphragms and total-load expansion
/// are left to their own slices; frame-only inputs behave as the JS.
pub fn clean_frame(obj: &Value) -> Result<Value, Value> {
    let j =
        if let Some(s) = obj.as_str() { serde_json::from_str::<Value>(s).map_err(|_| json!({ "code": "not-json" }))? } else { obj.clone() };
    if !j.is_object() || j.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(json!({ "code": "not-frame" }));
    }
    let ver = j.get("version").and_then(Value::as_i64);
    let Some(ver) = ver.filter(|v| *v >= 1) else { return Err(json!({ "code": "no-version" })) };
    if ver > VERSION {
        return Err(json!({ "code": "newer", "version": ver }));
    }
    let mut warnings: Vec<Value> = Vec::new();
    let arr = |k: &str, max: usize| -> Vec<Value> { j.get(k).and_then(Value::as_array).into_iter().flatten().take(max).cloned().collect() };
    let mut nodes = Vec::new();
    for n in arr("nodes", 50000) {
        let (x, y, z) = (fin(n.get("x"), -1e12, 1e12), fin(n.get("y"), -1e12, 1e12), fin(n.get("z"), -1e12, 1e12));
        let id = text_of(n.get("id"), 40);
        if id.is_empty() || x.is_none() || y.is_none() || z.is_none() {
            warnings.push(json!({ "code": "bad-node" }));
            continue;
        }
        nodes.push(json!({ "id": id, "x": x, "y": y, "z": z }));
    }
    let nodes = uniq_warn(nodes, "node", &mut warnings);
    let node_ids: Vec<String> = nodes.iter().filter_map(|n| n.get("id").and_then(Value::as_str).map(str::to_string)).collect();
    let mut materials = Vec::new();
    for m in arr("materials", 1000) {
        let (e, g) = (fin(m.get("E"), 1e-6, 1e12), fin(m.get("G"), 1e-6, 1e12));
        let rho = fin(m.get("rho"), 0.0, 1e12).or(Some(0.0));
        let id = text_of(m.get("id"), 40);
        if id.is_empty() || e.is_none() || g.is_none() || rho.is_none() {
            warnings.push(json!({ "code": "bad-material" }));
            continue;
        }
        let name = {
            let t = text_of(m.get("name"), 80);
            if t.is_empty() { id.clone() } else { t }
        };
        materials.push(json!({ "id": id, "name": name, "E": e, "G": g, "rho": rho }));
    }
    let materials = uniq_warn(materials, "material", &mut warnings);
    let mat_ids: Vec<String> = materials.iter().filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_string)).collect();
    let mut sections = Vec::new();
    for s in arr("sections", 5000) {
        let (a, iy, iz, jt) =
            (fin(s.get("A"), 1e-9, 1e12), fin(s.get("Iy"), 1e-9, 1e12), fin(s.get("Iz"), 1e-9, 1e12), fin(s.get("J"), 1e-9, 1e12));
        let id = text_of(s.get("id"), 40);
        if id.is_empty() || a.is_none() || iy.is_none() || iz.is_none() || jt.is_none() {
            warnings.push(json!({ "code": "bad-section" }));
            continue;
        }
        let name = {
            let t = text_of(s.get("name"), 80);
            if t.is_empty() { id.clone() } else { t }
        };
        let mut o = json!({ "id": id, "name": name, "A": a, "Iy": iy, "Iz": iz, "J": jt });
        if let Some(sh) = clean_shape(s.get("shape").unwrap_or(&Value::Null)) {
            o["shape"] = sh;
        }
        sections.push(o);
    }
    let sections = uniq_warn(sections, "section", &mut warnings);
    let sec_ids: Vec<String> = sections.iter().filter_map(|s| s.get("id").and_then(Value::as_str).map(str::to_string)).collect();
    let mut members = Vec::new();
    for m in arr("members", 50000) {
        let id = text_of(m.get("id"), 40);
        let i = text_of(m.get("i"), 40);
        let jj = text_of(m.get("j"), 40);
        let sec = text_of(m.get("section"), 40);
        let mat = text_of(m.get("material"), 40);
        if id.is_empty()
            || !node_ids.contains(&i)
            || !node_ids.contains(&jj)
            || i == jj
            || !sec_ids.contains(&sec)
            || !mat_ids.contains(&mat)
        {
            warnings.push(json!({ "code": "bad-member", "id": id }));
            continue;
        }
        let roll = fin(m.get("roll"), -3600.0, 3600.0).unwrap_or(0.0);
        let ri = bools6(m.pointer("/rel/i")).unwrap_or_else(|| vec![false; 6]);
        let rj = bools6(m.pointer("/rel/j")).unwrap_or_else(|| vec![false; 6]);
        let mut o = json!({ "id": id, "i": i, "j": jj, "section": sec, "material": mat, "roll": roll, "rel": { "i": ri, "j": rj } });
        if let Some(fr) = m.get("from")
            && fr.is_object()
        {
            o["from"] = json!({ "app": text_of(fr.get("app"), 20), "ref": text_of(fr.get("ref"), 60) });
        }
        members.push(o);
    }
    let members = uniq_warn(members, "member", &mut warnings);
    // zero-length members cannot be analysed
    let at = |id: &str| nodes.iter().find(|n| n.get("id").and_then(Value::as_str) == Some(id));
    let mut kept = Vec::new();
    for m in members {
        let i = m.get("i").and_then(Value::as_str).unwrap_or("");
        let jj = m.get("j").and_then(Value::as_str).unwrap_or("");
        if let (Some(a), Some(b)) = (at(i), at(jj)) {
            let d = ((b["x"].as_f64().unwrap_or(0.0) - a["x"].as_f64().unwrap_or(0.0)).powi(2)
                + (b["y"].as_f64().unwrap_or(0.0) - a["y"].as_f64().unwrap_or(0.0)).powi(2)
                + (b["z"].as_f64().unwrap_or(0.0) - a["z"].as_f64().unwrap_or(0.0)).powi(2))
            .sqrt();
            if d < 1e-6 {
                warnings.push(json!({ "code": "zero-length", "id": m.get("id") }));
                continue;
            }
        }
        kept.push(m);
    }
    let members = kept;
    let mem_ids: Vec<String> = members.iter().filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_string)).collect();
    let mut supports = Vec::new();
    let mut sup_nodes: Vec<String> = Vec::new();
    for s in arr("supports", 50000) {
        let node = text_of(s.get("node"), 40);
        let fix = bools6(s.get("fix"));
        if !node_ids.contains(&node) || fix.is_none() || sup_nodes.contains(&node) {
            warnings.push(json!({ "code": "bad-support" }));
            continue;
        }
        let mut o = json!({ "node": node, "fix": fix });
        if let Some(k) = s.get("k").and_then(Value::as_array).filter(|a| a.len() == 6) {
            let kv: Vec<f64> = k.iter().map(|x| fin(Some(x), 0.0, 1e12).unwrap_or(0.0)).collect();
            if kv.iter().any(|v| *v > 0.0) {
                o["k"] = json!(kv);
            }
        }
        sup_nodes.push(node);
        supports.push(o);
    }
    let node_at: Vec<(String, [f64; 3])> = nodes
        .iter()
        .filter_map(|n| {
            let id = n.get("id").and_then(Value::as_str).map(str::to_string)?;
            Some((
                id,
                [
                    n.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                    n.get("y").and_then(Value::as_f64).unwrap_or(0.0),
                    n.get("z").and_then(Value::as_f64).unwrap_or(0.0),
                ],
            ))
        })
        .collect();
    let at3 = |id: &str| node_at.iter().find(|(k, _)| k == id).map(|(_, p)| *p);
    let plates = if j.get("plates").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        crate::plate_model::clean_plates(j.get("plates").unwrap_or(&Value::Null), &node_ids, &mat_ids, &at3, &mut warnings)
    } else {
        Vec::new()
    };
    let plate_ids: Vec<String> = plates.iter().filter_map(|p| p.get("id").and_then(Value::as_str).map(str::to_string)).collect();
    let node_z: Vec<(String, f64)> = node_at.iter().map(|(n, p)| (n.clone(), p[2])).collect();
    let diaphragms = if j.get("diaphragms").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        crate::plate_model::clean_diaphragms(j.get("diaphragms").unwrap_or(&Value::Null), &node_ids, &node_z, &mut warnings)
    } else {
        Vec::new()
    };
    let mut cases = Vec::new();
    for c in arr("cases", 100) {
        let id = text_of(c.get("id"), 40);
        if id.is_empty() {
            warnings.push(json!({ "code": "bad-case" }));
            continue;
        }
        let mut loads = Vec::new();
        for l in c.get("loads").and_then(Value::as_array).into_iter().flatten().take(100000) {
            if let Some(cl) = clean_load(l, &node_ids, &mem_ids).or_else(|| crate::plate_model::clean_area_load(l, &plate_ids)) {
                loads.push(cl);
            } else {
                warnings.push(json!({ "code": "bad-load", "case": id }));
            }
        }
        let name = {
            let t = text_of(c.get("name"), 80);
            if t.is_empty() { id.clone() } else { t }
        };
        let kind = c.get("kind").and_then(Value::as_str).unwrap_or("");
        let kind = if CASE_KINDS.contains(&kind) { kind } else { "other" };
        let sw = fin(c.get("selfWeight"), -100.0, 100.0).unwrap_or(0.0);
        cases.push(json!({ "id": id, "name": name, "kind": kind, "selfWeight": sw, "loads": loads }));
    }
    let cases = uniq_warn(cases, "case", &mut warnings);
    let case_ids: Vec<String> = cases.iter().filter_map(|c| c.get("id").and_then(Value::as_str).map(str::to_string)).collect();
    let mut combos = Vec::new();
    for c in arr("combos", 200) {
        let id = text_of(c.get("id"), 40);
        if id.is_empty() {
            warnings.push(json!({ "code": "bad-combo" }));
            continue;
        }
        let factors: Vec<Value> = c
            .get("factors")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(100)
            .filter_map(|x| {
                let case = text_of(x.get("case"), 40);
                let f = fin(x.get("f"), -1e3, 1e3)?;
                if case_ids.contains(&case) { Some(json!({ "case": case, "f": f })) } else { None }
            })
            .collect();
        let name = {
            let t = text_of(c.get("name"), 80);
            if t.is_empty() { id.clone() } else { t }
        };
        let mut o = json!({ "id": id, "name": name, "factors": factors });
        if let Some(lim) = c.get("limit").and_then(Value::as_str)
            && (lim == "strength" || lim == "service")
        {
            o["limit"] = json!(lim);
            o["clause"] = json!(text_of(c.get("clause"), 120));
        }
        combos.push(o);
    }
    let combos = uniq_warn(combos, "combo", &mut warnings);
    let name = text_of(j.get("name"), 80);
    let mut model = json!({
        "format": FORMAT, "version": VERSION, "name": name, "nodes": nodes, "materials": materials, "sections": sections,
        "members": members, "supports": supports, "cases": cases, "combos": combos
    });
    if !plates.is_empty() {
        model["plates"] = json!(plates);
    }
    if !diaphragms.is_empty() {
        model["diaphragms"] = json!(diaphragms);
    }
    Ok(json!({ "model": expand_totals(&model), "warnings": warnings }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::get_profile_str;
    use serde_json::json as _j;
    #[test]
    fn section_properties() {
        let p = get_profile_str("W16x26", &[]).expect("W16x26");
        let s = section_of(&p, None);
        assert_eq!(s["name"], _j!("W16x26"));
        assert!((s["A"].as_f64().unwrap_or(0.0) - 4958.843024751711).abs() < 1e-3);
        assert!((s["Iy"].as_f64().unwrap_or(0.0) - 125641944.51380448).abs() < 1e-2);
        assert!((s["Iz"].as_f64().unwrap_or(0.0) - 3993061.024293942).abs() < 1e-2);
        assert_eq!(s["roll"].as_f64(), Some(0.0));
        assert!(s["J"].as_f64().unwrap_or(0.0) > 0.0);
        let j = _j!({
            "format": "cadcraft-frame", "version": 1, "name": "test",
            "nodes": [{ "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 1000, "y": 0, "z": 0 }],
            "materials": [{ "id": "m1", "E": 200000, "G": 77000, "rho": 7850, "name": "steel" }],
            "sections": [{ "id": "s1", "name": "W", "A": 9000, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6, "shape": { "kind": "I", "d": 400, "bf": 200, "tw": 10, "tf": 16 } }],
            "members": [{ "id": "e1", "i": "n1", "j": "n2", "section": "s1", "material": "m1", "from": { "app": "x", "ref": "e1" } }],
            "supports": [{ "node": "n1", "fix": [true, true, true, true, true, true] }],
            "cases": [{ "id": "c1", "name": "Dead", "kind": "dead", "loads": [{ "type": "node", "node": "n2", "F": [0, 0, -1000, 0, 0, 0] }] }],
            "combos": [{ "id": "u1", "name": "U1", "factors": [{ "case": "c1", "f": 1.2 }], "limit": "strength", "clause": "test" }]
        });
        let r = clean_frame(&j).expect("clean frame");
        assert_eq!(r["warnings"], _j!([]));
        assert_eq!(r["model"]["format"], _j!("cadcraft-frame"));
        assert_eq!(r["model"]["name"], _j!("test"));
        assert_eq!(r["model"]["nodes"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(r["model"]["materials"][0]["name"], _j!("steel"));
        assert_eq!(r["model"]["sections"][0]["shape"]["r"].as_f64(), Some(0.0));
        assert_eq!(r["model"]["members"][0]["rel"]["i"], _j!([false, false, false, false, false, false]));
        assert_eq!(r["model"]["members"][0]["roll"].as_f64(), Some(0.0));
        assert_eq!(r["model"]["members"][0]["from"]["app"], _j!("x"));
        assert_eq!(r["model"]["supports"][0]["fix"].as_array().map_or(0, Vec::len), 6);
        assert_eq!(r["model"]["cases"][0]["selfWeight"].as_f64(), Some(0.0));
        assert_eq!(r["model"]["cases"][0]["loads"][0]["F"][2].as_f64(), Some(-1000.0));
        assert_eq!(r["model"]["combos"][0]["factors"][0]["f"].as_f64(), Some(1.2));
        assert_eq!(r["model"]["combos"][0]["limit"], _j!("strength"));
        assert_eq!(clean_frame(&_j!({ "format": "bad" })).err().map(|e| e["code"].clone()), Some(_j!("not-frame")));
        let len = |id: &str| if id == "e1" { 1000.0 } else { 3000.0 };
        let load = _j!({ "type": "total", "members": ["e1", "e2"], "dir": "Z", "F": -10000.0, "share": "length" });
        let rows = total_rows(&load, &len);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["member"], _j!("e1"));
        assert_eq!(rows[0]["F"].as_f64(), Some(-2500.0));
        assert_eq!(rows[0]["w"].as_f64(), Some(-2.5));
        assert_eq!(rows[1]["F"].as_f64(), Some(-7500.0));
        let lines = total_lines(&[load.clone()], &len);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["type"], _j!("udl"));
        assert_eq!(lines[0]["w"].as_f64(), Some(-2.5));
        let totals = totals_of(&_j!([{ "id": "c1", "name": "Dead", "loads": [load] }]), &len);
        assert_eq!(totals[0]["missing"].as_i64(), Some(0));
        assert_eq!(totals[0]["rows"][0]["label"], _j!("e1"));
        let tot = _j!([{ "missing": 1, "rows": [{}] }]);
        let notes = total_notes(tot.as_array().map(Vec::as_slice).unwrap_or(&[]));
        assert_eq!(notes[0]["key"], _j!("frame.note.total-missing"));
        assert_eq!(notes[0]["n"].as_i64(), Some(1));
        let j2 = _j!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [{ "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 1000, "y": 0, "z": 0 }, { "id": "n3", "x": 1000, "y": 3000, "z": 0 }],
            "materials": [{ "id": "m1", "E": 200000, "G": 77000 }],
            "sections": [{ "id": "s1", "A": 9000.0, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6 }],
            "members": [{ "id": "e1", "i": "n1", "j": "n2", "section": "s1", "material": "m1" }, { "id": "e2", "i": "n2", "j": "n3", "section": "s1", "material": "m1" }],
            "supports": [], "cases": [{ "id": "c1", "name": "Dead", "kind": "dead", "loads": [load] }], "combos": []
        });
        let r2 = clean_frame(&j2).expect("clean frame totals");
        let l0 = &r2["model"]["cases"][0]["loads"][0];
        assert_eq!(l0["type"], _j!("udl"));
        assert_eq!(l0["w"].as_f64(), Some(-2.5));
        let ax = member_axes(&r2["model"], &r2["model"]["members"][0]);
        assert_eq!(ax["L"].as_f64(), Some(1000.0));
        assert_eq!(ax["ex"], _j!([1.0, 0.0, 0.0]));
        assert_eq!(ax["ey"], _j!([0.0, 1.0, 0.0]));
        assert_eq!(ax["ez"], _j!([0.0, 0.0, 1.0]));
    }
    #[test]
    fn clean_frame_plates_diaphragms() {
        let j = _j!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [{ "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 1000, "y": 0, "z": 0 }, { "id": "n3", "x": 1000, "y": 1000, "z": 0 }, { "id": "n4", "x": 0, "y": 1000, "z": 0 }],
            "materials": [{ "id": "m1", "E": 200000, "G": 77000 }], "sections": [], "members": [], "supports": [],
            "plates": [{ "id": "p1", "nodes": ["n1", "n2", "n3", "n4"], "t": 150, "material": "m1", "from": { "app": "x", "ref": "p1" } }],
            "diaphragms": [{ "id": "d1", "name": "Floor", "z": 0 }],
            "cases": [{ "id": "c1", "name": "Live", "kind": "live", "loads": [{ "type": "area", "plate": "p1", "dir": "Z", "p": -5 }] }], "combos": []
        });
        let r = clean_frame(&j).expect("plates");
        assert_eq!(r["warnings"], _j!([]));
        assert_eq!(r["model"]["plates"][0]["id"], _j!("p1"));
        assert_eq!(r["model"]["plates"][0]["t"].as_f64(), Some(150.0));
        assert_eq!(r["model"]["plates"][0]["from"]["app"], _j!("x"));
        assert_eq!(r["model"]["diaphragms"][0]["name"], _j!("Floor"));
        assert_eq!(r["model"]["diaphragms"][0]["z"].as_f64(), Some(0.0));
        assert_eq!(r["model"]["diaphragms"][0]["nodes"].as_array().map_or(0, Vec::len), 4);
        assert_eq!(r["model"]["cases"][0]["loads"][0], _j!({ "type": "area", "plate": "p1", "dir": "Z", "p": -5.0 }));
    }
}
