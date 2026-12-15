//! sides.js — 0.7.1 71.22: the side settings of a pad (per-side cut/fill slopes, vertical retaining walls), what comes
//! out of them (walls, their quantities, plan symbols and solids) and their warnings.

use crate::i18n::{F, t};
use crate::js::{JsMath, arr, fin, hypot};
use crate::re;
use serde_json::{Map, Value, json};

pub const MAX_SLOPE_H: f64 = 100.0;

fn side_defaults_j(units: &str) -> Value {
    let m = units == "m";
    json!({ "wallT": if m { 0.3 } else { 1.0 }, "wallLimit": if m { 1.0 } else { 3.3 }, "maxSlope": null })
}

/// `sideDefaults(units)`.
pub fn side_defaults(units: &str) -> Value {
    side_defaults_j(units)
}

fn h_slope(v: Option<&Value>) -> Option<f64> {
    fin(v).filter(|x| *x > 0.0 && *x <= MAX_SLOPE_H)
}

/// `cleanSides(obj, units, nSides)` (untrusted) → sides | null.
pub fn clean_sides(o: Option<&Value>, units: &str, n_sides: usize) -> Option<Value> {
    let o = o.filter(|o| o.is_object())?;
    let d = side_defaults_j(units);
    let n = n_sides.min(10000);
    let mut edges: Vec<Value> = Vec::new();
    for e in arr(o.get("edges")).iter().take(n) {
        if !e.is_object() {
            edges.push(Value::Null);
            continue;
        }
        if crate::js::truthy(e.get("wall")) {
            edges.push(json!({ "wall": true }));
            continue;
        }
        let c = h_slope(e.get("cut"));
        let f = h_slope(e.get("fill"));
        if c.is_some() || f.is_some() {
            let mut m = Map::new();
            if let Some(c) = c {
                m.insert("cut".into(), json!(c));
            }
            if let Some(f) = f {
                m.insert("fill".into(), json!(f));
            }
            edges.push(Value::Object(m));
        } else {
            edges.push(Value::Null);
        }
    }
    while edges.last() == Some(&Value::Null) {
        edges.pop();
    }
    let wall_t = o
        .get("wallT")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v > 0.0 && *v <= 100.0)
        .unwrap_or_else(|| d.get("wallT").and_then(Value::as_f64).unwrap_or(1.0));
    let wall_limit = o
        .get("wallLimit")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v > 0.0 && *v <= 1000.0)
        .unwrap_or_else(|| d.get("wallLimit").and_then(Value::as_f64).unwrap_or(3.3));
    let max_slope = h_slope(o.get("maxSlope")).map(Value::from).unwrap_or(Value::Null);
    let plain = edges.is_empty()
        && max_slope.is_null()
        && (wall_t - d.get("wallT").and_then(Value::as_f64).unwrap_or(0.0)).abs() < 1e-12
        && (wall_limit - d.get("wallLimit").and_then(Value::as_f64).unwrap_or(0.0)).abs() < 1e-12;
    if plain {
        return None;
    }
    Some(
        json!({ "edges": edges, "wallT": wall_t, "wallLimit": wall_limit, "maxSlope": max_slope, "u": if units == "m" { "m" } else { "ft" } }),
    )
}

/// `setSide(sides, k, patch, n, units)`.
pub fn set_side(sides: Option<&Value>, k: &Value, patch: &Value, n: usize, units: &str) -> Option<Value> {
    let d = side_defaults_j(units);
    let mut s = Map::new();
    if let Some(o) = d.as_object() {
        for (kk, v) in o {
            s.insert(kk.clone(), v.clone());
        }
    }
    if let Some(o) = sides.and_then(Value::as_object) {
        for (kk, v) in o {
            s.insert(kk.clone(), v.clone());
        }
    }
    let mut edges: Vec<Value> = arr(sides.and_then(|v| v.get("edges"))).to_vec();
    while edges.len() < n {
        edges.push(Value::Null);
    }
    let keys: Vec<usize> = if k.as_str() == Some("all") {
        (0..edges.len()).collect()
    } else {
        k.as_f64().filter(|v| *v >= 0.0).and_then(crate::js::usize_of).into_iter().collect()
    };
    for i in keys {
        let Some(slot) = edges.get_mut(i) else { continue };
        if patch.is_null() {
            *slot = Value::Null;
        } else if crate::js::truthy(patch.get("wall")) {
            *slot = json!({ "wall": true });
        } else {
            let mut e: Map<String, Value> = if !slot.is_null() && !crate::js::truthy(slot.get("wall")) {
                slot.as_object().cloned().unwrap_or_default()
            } else {
                Map::new()
            };
            for key in ["cut", "fill"] {
                if let Some(pv) = patch.get(key) {
                    let pv = pv.as_f64().unwrap_or(f64::NAN);
                    if pv > 0.0 {
                        e.insert(key.into(), json!(pv));
                    } else {
                        e.shift_remove(key);
                    }
                }
            }
            *slot = if e.is_empty() { Value::Null } else { Value::Object(e) };
        }
    }
    s.insert("edges".into(), Value::Array(edges));
    clean_sides(Some(&Value::Object(s)), units, n)
}

/// `sides-ui.js`'s change of one top-level setting (wallT, wallLimit, maxSlope), kept as stored (cleanSides).
pub fn set_prop(sides: Option<&Value>, key: &str, value: &Value, n: usize, units: &str) -> Option<Value> {
    let d = side_defaults_j(units);
    let mut base: Map<String, Value> = sides.and_then(Value::as_object).cloned().unwrap_or_default();
    if let Some(o) = d.as_object() {
        for (k, v) in o {
            if !base.contains_key(k) {
                base.insert(k.clone(), v.clone());
            }
        }
    }
    match key {
        "wallT" => {
            let x = fin(Some(value)).filter(|x| *x > 0.0 && *x <= 100.0)?;
            base.insert("wallT".into(), json!(x));
        }
        "wallLimit" => {
            let x = fin(Some(value)).filter(|x| *x > 0.0 && *x <= 1000.0)?;
            base.insert("wallLimit".into(), json!(x));
        }
        "maxSlope" => {
            if value.is_null() {
                base.insert("maxSlope".into(), Value::Null);
            } else {
                let x = fin(Some(value)).filter(|x| *x > 0.0 && *x <= MAX_SLOPE_H)?;
                base.insert("maxSlope".into(), json!(x));
            }
        }
        _ => return None,
    }
    clean_sides(Some(&Value::Object(base)), units, n)
}

/// `parseSlope(text)` → H per 1 V, or null.
pub fn parse_slope(text: &str) -> Option<f64> {
    let s = text.trim().to_lowercase().replace(',', ".");
    if s.is_empty() {
        return None;
    }
    if crate::js::test(re!(r"^(vertical|wall|vert)$"), &s) {
        return Some(0.0);
    }
    if let Some(m) = crate::js::exec(re!(r"^([\d.]+)\s*%$"), &s) {
        let p: f64 = m.get(1).and_then(|x| x.as_deref()).unwrap_or("").parse().ok()?;
        return if p > 0.0 { Some(100.0 / p) } else { None };
    }
    if let Some(m) = crate::js::exec(re!(r"^([\d.]+)\s*(°|deg|degrees?)$"), &s) {
        let a: f64 = m.get(1).and_then(|x| x.as_deref()).unwrap_or("").parse().ok()?;
        if a > 0.0 && a < 90.0 {
            return Some(1.0 / (a * std::f64::consts::PI / 180.0).tan());
        }
        return if a >= 90.0 { Some(0.0) } else { None };
    }
    if let Some(m) = crate::js::exec(re!(r"^([\d.]+)\s*:\s*([\d.]+)$"), &s) {
        let h: f64 = m.get(1).and_then(|x| x.as_deref()).unwrap_or("").parse().ok()?;
        let v: f64 = m.get(2).and_then(|x| x.as_deref()).unwrap_or("").parse().ok()?;
        return if h > 0.0 && v > 0.0 { Some(h / v) } else { None };
    }
    let h: f64 = s.parse().ok()?;
    (h.is_finite() && h > 0.0).then_some(h)
}

/// `slopeLabel(H)`.
pub fn slope_label(h: f64) -> String {
    if !(h > 0.0) {
        return t("sides.vertical", &[]);
    }
    t(
        "sides.slope",
        &[
            ("h", F::from(crate::js::to_fixed(h, 2))),
            ("pct", F::from(crate::js::to_fixed(100.0 / h, 1))),
            ("deg", F::from(crate::js::to_fixed((1.0f64 / h).atan() * 180.0 / std::f64::consts::PI, 1))),
        ],
    )
}

fn same_k(a: &Value, b: &Value) -> bool {
    a.as_f64().zip(b.as_f64()).is_some_and(|(x, y)| (x - y).abs() < 1e-12) || a == b
}

/// `wallRuns(rays)`: consecutive wall rays as runs, a run round the first corner joined up.
pub fn wall_runs(rays: &[Value]) -> Vec<Value> {
    let mut runs: Vec<Value> = Vec::new();
    let mut cur: Option<usize> = None;
    for r in rays {
        if r.get("kind").and_then(Value::as_str) != Some("wall") {
            cur = None;
            continue;
        }
        let idx = match cur {
            Some(i) => i,
            None => {
                runs.push(json!({ "k": [], "pts": [] }));
                cur = Some(runs.len() - 1);
                runs.len() - 1
            }
        };
        let Some(run) = runs.get_mut(idx).and_then(Value::as_object_mut) else { continue };
        let k = r.get("k").cloned().unwrap_or(Value::Null);
        if let Some(ks) = run.get_mut("k").and_then(Value::as_array_mut)
            && !ks.iter().any(|x| same_k(x, &k))
        {
            ks.push(k);
        }
        let z_pad = r.get("z0").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let z_ground = r.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
        if let Some(pts) = run.get_mut("pts").and_then(Value::as_array_mut) {
            pts.push(json!({ "x": r.get("x0").cloned().unwrap_or(Value::Null), "y": r.get("y0").cloned().unwrap_or(Value::Null),
                "ox": r.get("x").cloned().unwrap_or(Value::Null), "oy": r.get("y").cloned().unwrap_or(Value::Null),
                "zPad": z_pad, "zGround": z_ground, "top": z_pad.max(z_ground), "bottom": z_pad.min(z_ground), "h": (z_pad - z_ground).abs() }));
        }
    }
    let all_wall = !rays.is_empty() && rays.iter().all(|r| r.get("kind").and_then(Value::as_str) == Some("wall"));
    if runs.len() > 1 && all_wall {
        let first = runs.remove(0);
        if let Some(last) = runs.last_mut().and_then(Value::as_object_mut) {
            let fpts = first.get("pts").and_then(Value::as_array).cloned().unwrap_or_default();
            if let Some(lpts) = last.get_mut("pts").and_then(Value::as_array_mut) {
                lpts.extend(fpts);
            }
            let fks = first.get("k").and_then(Value::as_array).cloned().unwrap_or_default();
            if let Some(lks) = last.get_mut("k").and_then(Value::as_array_mut) {
                for k in fks {
                    if !lks.iter().any(|x| same_k(x, &k)) {
                        lks.push(k);
                    }
                }
            }
        }
    } else if runs.len() == 1
        && all_wall
        && let Some(o) = runs.first_mut().and_then(Value::as_object_mut)
    {
        o.insert("closed".into(), Value::Bool(true));
    }
    runs
}

/// `wallQuantities(walls)`.
pub fn wall_quantities(walls: &[Value]) -> Value {
    let mut length = 0.0;
    let mut face = 0.0;
    let mut max_h: f64 = 0.0;
    for w in walls {
        let pts = arr(w.get("pts"));
        let n = pts.len();
        let closed = w.get("closed") == Some(&Value::Bool(true));
        let m = if closed { n } else { n.saturating_sub(1) };
        for i in 0..m {
            let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % n.max(1))) else { continue };
            let l = hypot(
                b.get("x").and_then(Value::as_f64).unwrap_or(0.0) - a.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                b.get("y").and_then(Value::as_f64).unwrap_or(0.0) - a.get("y").and_then(Value::as_f64).unwrap_or(0.0),
            );
            length += l;
            let ha = a.get("h").and_then(Value::as_f64).unwrap_or(0.0);
            let hb = b.get("h").and_then(Value::as_f64).unwrap_or(0.0);
            face += l * (ha + hb) / 2.0;
        }
        for p in pts {
            max_h = max_h.max(p.get("h").and_then(Value::as_f64).unwrap_or(0.0));
        }
    }
    json!({ "n": walls.len(), "length": length, "faceArea": face, "maxH": max_h, "avgH": if length > 0.0 { face / length } else { 0.0 } })
}

/// `sideWarnings(dl, pad)`.
pub fn side_warnings(dl: &Value, pad: &Value) -> Vec<Value> {
    let Some(s) = pad.get("sides").filter(|s| s.is_object()) else { return Vec::new() };
    let u = s.get("u").and_then(Value::as_str).unwrap_or("ft").to_string();
    let name = pad.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or(&t("scene.pad.default", &[])[..]).to_string();
    let r = pad.get("id").cloned().unwrap_or(Value::Null);
    let about = pad.get("about").cloned().unwrap_or(Value::Null);
    let limit = s.get("wallLimit").and_then(Value::as_f64).unwrap_or(0.0);
    let mut out: Vec<Value> = Vec::new();
    for w in arr(dl.get("walls")) {
        let h = arr(w.get("pts")).iter().map(|p| p.get("h").and_then(Value::as_f64).unwrap_or(0.0)).fold(0.0f64, f64::max);
        if h > limit + 1e-9 {
            let vars = json!({ "name": name, "h": crate::js::to_fixed(h, 2), "limit": crate::js::to_fixed(limit, 2), "u": u });
            out.push(json!({ "code": "grade.wall.tall", "text": t("sides.w.tall", &[("name", name.clone().into()), ("h", crate::js::to_fixed(h, 2).into()), ("limit", crate::js::to_fixed(limit, 2).into()), ("u", u.clone().into())]),
                "hard": false, "severity": "warning", "msg": { "key": "sides.w.tall", "vars": vars }, "ref": r, "about": about, "k": w.get("k").cloned().unwrap_or(Value::Null), "h": h, "limit": limit }));
        }
    }
    if s.get("maxSlope").and_then(Value::as_f64).is_some_and(|m| m > 0.0) {
        let max_slope = s.get("maxSlope").and_then(Value::as_f64).unwrap_or(0.0);
        let mut steep: Vec<(String, Value)> = Vec::new();
        for ray in arr(dl.get("rays")) {
            let kind = ray.get("kind").and_then(Value::as_str).unwrap_or("");
            if (kind != "cut" && kind != "fill")
                || !ray.get("k").and_then(Value::as_f64).is_some_and(|k| k >= 0.0)
                || !ray.get("d").and_then(Value::as_f64).is_some_and(|d| d > 1e-6)
            {
                continue;
            }
            let k = ray.get("k").and_then(Value::as_f64).unwrap_or(0.0);
            let e = arr(s.get("edges")).get(crate::js::usize_of(k).unwrap_or(usize::MAX)).cloned().unwrap_or(Value::Null);
            let fallback = if kind == "cut" {
                pad.get("cut").and_then(Value::as_f64).unwrap_or(f64::NAN)
            } else {
                pad.get("fill").and_then(Value::as_f64).unwrap_or(f64::NAN)
            };
            let hv = e.get(kind).and_then(Value::as_f64).filter(|v| *v > 0.0).unwrap_or(fallback);
            let key = format!("{k}{kind}");
            if hv < max_slope - 1e-9 && !steep.iter().any(|(kk, _)| *kk == key) {
                steep.push((key, json!({ "k": k, "kind": kind, "H": hv })));
            }
        }
        for (_, sx) in steep {
            let k = sx.get("k").and_then(Value::as_f64).unwrap_or(0.0);
            let kind = sx.get("kind").and_then(Value::as_str).unwrap_or("");
            let hv = sx.get("H").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let side = k + 1.0;
            let vars = json!({ "name": name, "side": side, "h": crate::js::to_fixed(hv, 2), "max": crate::js::to_fixed(max_slope, 2) });
            let key = format!("sides.w.steep.{kind}");
            out.push(json!({ "code": "grade.slope.steep",
                "text": t(&key, &[("name", name.clone().into()), ("side", crate::js::num_to_string(side).into()), ("h", crate::js::to_fixed(hv, 2).into()), ("max", crate::js::to_fixed(max_slope, 2).into())]),
                "hard": false, "severity": "warning", "msg": { "key": key, "vars": vars }, "ref": r, "about": about, "k": [k], "kind": kind, "H": hv, "limit": max_slope }));
        }
    }
    out
}

/// `wallSceneItems(walls, { layer, unitPerMm, fixed })`: plan items (outer face, ends, ticks, heights).
pub fn wall_scene_items(walls: &[Value], layer: &str, unit_per_mm: f64, fixed: impl Fn(f64) -> String) -> Vec<Value> {
    let mut items: Vec<Value> = Vec::new();
    for w in walls {
        let pts = arr(w.get("pts"));
        if pts.len() < 2 {
            continue;
        }
        let outer: Vec<Value> = pts
            .iter()
            .map(|p| json!({ "x": p.get("ox").cloned().unwrap_or(Value::Null), "y": p.get("oy").cloned().unwrap_or(Value::Null) }))
            .collect();
        let closed = w.get("closed") == Some(&Value::Bool(true));
        items.push(json!({ "layer": layer, "kind": "poly", "pts": outer, "closed": closed }));
        if !closed {
            for p in [pts.first(), pts.last()].into_iter().flatten() {
                items.push(json!({ "layer": layer, "kind": "poly", "pts": [{ "x": p.get("x").cloned().unwrap_or(Value::Null), "y": p.get("y").cloned().unwrap_or(Value::Null) },
                    { "x": p.get("ox").cloned().unwrap_or(Value::Null), "y": p.get("oy").cloned().unwrap_or(Value::Null) }] }));
            }
        }
        let step = 3.0 * unit_per_mm;
        let mut carry = 0.0;
        for i in 0..pts.len().saturating_sub(1) {
            let (Some(a), Some(b)) = (pts.get(i), pts.get(i + 1)) else { continue };
            let l = hypot(
                b.get("x").and_then(Value::as_f64).unwrap_or(0.0) - a.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                b.get("y").and_then(Value::as_f64).unwrap_or(0.0) - a.get("y").and_then(Value::as_f64).unwrap_or(0.0),
            );
            if step > 0.0 {
                let mut s = carry;
                while s < l {
                    let f = if l > 0.0 { s / l } else { 0.0 };
                    let at = |from: &Value, to: &Value, key: &str| -> f64 {
                        let p = from.get(key).and_then(Value::as_f64).unwrap_or(0.0);
                        let q = to.get(key).and_then(Value::as_f64).unwrap_or(0.0);
                        p + (q - p) * f
                    };
                    items.push(json!({ "layer": layer, "kind": "poly", "pts": [
                        { "x": at(a, b, "x"), "y": at(a, b, "y") },
                        { "x": at(a, b, "ox"), "y": at(a, b, "oy") }] }));
                    s += step;
                }
                carry = (carry - l).rem_euclid(step);
            }
        }
        let mut max_i = 0usize;
        for (i, p) in pts.iter().enumerate() {
            let h = p.get("h").and_then(Value::as_f64).unwrap_or(0.0);
            let hmax = pts.get(max_i).and_then(|q| q.get("h")).and_then(Value::as_f64).unwrap_or(0.0);
            if h > hmax {
                max_i = i;
            }
        }
        let marks: Vec<usize> = if closed {
            vec![max_i]
        } else {
            let mut m: Vec<usize> = Vec::new();
            for i in [0usize, pts.len() - 1, max_i] {
                if !m.contains(&i) {
                    m.push(i);
                }
            }
            m
        };
        for i in marks {
            let Some(p) = pts.get(i) else { continue };
            let (x, ox) = (p.get("x").and_then(Value::as_f64).unwrap_or(0.0), p.get("ox").and_then(Value::as_f64).unwrap_or(0.0));
            let (y, oy) = (p.get("y").and_then(Value::as_f64).unwrap_or(0.0), p.get("oy").and_then(Value::as_f64).unwrap_or(0.0));
            let d = ox - x;
            let sgn = if d < 0.0 { -1.0 } else { 1.0 };
            items.push(json!({ "layer": layer, "kind": "text", "x": ox + d * 0.5 + 1.0 * unit_per_mm * sgn, "y": oy + (oy - y) * 0.5,
                "mm": 1.8, "rot": 0, "align": "center", "middle": true, "text": t("sides.wall.h", &[("h", fixed(p.get("h").and_then(Value::as_f64).unwrap_or(0.0)).into())]) }));
        }
    }
    items
}

/// `wallSolids(walls)`: the solids for the 3D view (one run each).
pub fn wall_solids(walls: &[Value]) -> Vec<Value> {
    walls
        .iter()
        .filter(|w| arr(w.get("pts")).len() >= 2)
        .map(|w| {
            let pts = arr(w.get("pts"));
            json!({ "closed": w.get("closed") == Some(&Value::Bool(true)),
                "inner": pts.iter().map(|p| json!({ "x": p.get("x").cloned().unwrap_or(Value::Null), "y": p.get("y").cloned().unwrap_or(Value::Null) })).collect::<Vec<_>>(),
                "outer": pts.iter().map(|p| json!({ "x": p.get("ox").cloned().unwrap_or(Value::Null), "y": p.get("oy").cloned().unwrap_or(Value::Null) })).collect::<Vec<_>>(),
                "top": pts.iter().map(|p| p.get("top").cloned().unwrap_or(Value::Null)).collect::<Vec<_>>(),
                "bottom": pts.iter().map(|p| p.get("bottom").cloned().unwrap_or(Value::Null)).collect::<Vec<_>>() })
        })
        .collect()
}

#[allow(dead_code)]
fn _unused(v: f64) -> f64 {
    100.0 / v + v.jcos()
}
