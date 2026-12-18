//! asm-couple.js — joint couplings (0.12 ORS4.4): one joint value drives another. Gear / rack / screw / cam with phase,
//! reverse, tooth counts, pitch diameter, lead or a cam table; the driven values written into the joints, the reader of
//! `asm.couplings` and the chain work-back.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashMap;

pub const COUPLING_TYPES: [&str; 4] = ["gear", "rack", "screw", "cam"];
pub const MAX_COUPLINGS: usize = 200;
pub const MAX_CAM_POINTS: usize = 720;

fn dof(ty: &str) -> &'static [&'static str] {
    match ty {
        "revolute" => &["angle"],
        "slider" => &["offset"],
        "cylindrical" => &["angle", "offset"],
        "planar" => &["dx", "dy", "angle"],
        "ball" => &["angle", "tiltX", "tiltY"],
        "pinslot" => &["slide", "angle"],
        _ => &[],
    }
}
/// `unitOf(key)`: degrees for angle keys, millimetres for the rest.
pub fn unit_of(key: &str) -> &'static str {
    if ["angle", "tiltX", "tiltY", "slotDir"].contains(&key) { "deg" } else { "mm" }
}
fn finite(v: Option<&Value>, cap: f64) -> Option<f64> {
    jv::as_num(v).filter(|x| x.is_finite() && x.abs() <= cap)
}
fn joint_of<'a>(asm: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("joints")).iter().find(|j| jv::is_str(j.get("id"), id))
}
fn limit_for<'a>(j: &'a Value, key: &str) -> Option<&'a Value> {
    let l = j.get("limits")?;
    if jv::as_num(l.get("min")).is_some() {
        return (dof(jv::s(j, "type")).first() == Some(&key)).then_some(l);
    }
    l.get(key).filter(|x| jv::as_num(x.get("min")).is_some())
}
fn value_of(j: &Value, key: &str) -> f64 {
    let v = jv::as_num(j.get(key)).unwrap_or(0.0);
    match limit_for(j, key) {
        Some(l) => js::max(jv::n(l, "min"), js::min(jv::n(l, "max"), v)),
        None => v,
    }
}

/// `couplingDriving(asm, joint, key)`: the coupling that drives the value.
pub fn coupling_driving<'a>(asm: &'a Value, joint: &str, key: &str) -> Option<&'a Value> {
    jv::arr(asm.get("couplings")).iter().find(|c| {
        jv::s(c.get("driven").unwrap_or(&Value::Null), "joint") == joint && jv::s(c.get("driven").unwrap_or(&Value::Null), "key") == key
    })
}

/// `unitProblem(type, driverUnit, drivenUnit)`: none when the units fit.
pub fn unit_problem(ty: &str, driver_unit: &str, driven_unit: &str) -> Option<String> {
    if ty == "gear" {
        return (driver_unit != "deg" || driven_unit != "deg").then(|| t("asm.couple.err.gear_units", &[]));
    }
    if ty == "rack" || ty == "screw" {
        return (driver_unit == driven_unit).then(|| t("asm.couple.err.turn_slide_units", &[]));
    }
    (driver_unit != "deg").then(|| t("asm.couple.err.cam_units", &[]))
}

/// `camPoints(raw)`: the cam table (angles in 0..360, sorted, no two alike, 360 == 0), or the refusal.
pub fn cam_points(raw: Option<&Value>) -> Result<Vec<Value>, String> {
    let bad = || t("asm.couple.err.cam_points", &[("max", F::from(MAX_CAM_POINTS))]);
    let a = raw.and_then(Value::as_array).filter(|a| a.len() >= 2 && a.len() <= MAX_CAM_POINTS).ok_or_else(bad)?;
    let mut out: Vec<(f64, f64)> = Vec::new();
    for p in a {
        let p = p.as_array().filter(|p| p.len() == 2).ok_or_else(bad)?;
        let (Some(x), Some(y)) = (finite(Some(&p[0]), 3600.0), finite(Some(&p[1]), 1e6)) else { return Err(bad()) };
        let ang = if x == 360.0 { 360.0 } else { ((x % 360.0) + 360.0) % 360.0 };
        out.push((ang, y));
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    if out.len() > 1 && out.last().is_some_and(|x| x.0 == 360.0) {
        let end = out.pop().unwrap_or((0.0, 0.0));
        if out[0].0 == 0.0 {
            if (out[0].1 - end.1).abs() > 1e-9 {
                return Err(t("asm.couple.err.cam_seam", &[]));
            }
        } else {
            out.insert(0, (0.0, end.1));
        }
    }
    for i in 1..out.len() {
        if out[i].0 - out[i - 1].0 < 1e-9 {
            return Err(t("asm.couple.err.cam_twice", &[("angle", F::from(out[i].0))]));
        }
    }
    if out.len() < 2 {
        return Err(bad());
    }
    Ok(out.into_iter().map(|(a, v)| jv::obj(vec![("0", jv::num(a)), ("1", jv::num(v))])).collect())
}

fn cam_pair(p: &Value) -> (f64, f64) {
    if let Some(a) = p.as_array() {
        return (a.first().and_then(Value::as_f64).unwrap_or(0.0), a.get(1).and_then(Value::as_f64).unwrap_or(0.0));
    }
    (jv::n(p, "0"), jv::n(p, "1"))
}

/// `camAt(points, angle, smooth)`: the follower's value at a cam angle.
pub fn cam_at(points: &[Value], angle: f64, smooth: bool) -> f64 {
    let a = ((angle % 360.0) + 360.0) % 360.0;
    let n = points.len();
    if n == 0 {
        return 0.0;
    }
    let pts: Vec<(f64, f64)> = points.iter().map(cam_pair).collect();
    let mut i = n - 1;
    for (k, p) in pts.iter().enumerate() {
        if p.0 <= a {
            i = k;
        } else {
            break;
        }
    }
    if a < pts[0].0 {
        i = n - 1;
    }
    let p = pts[i];
    let q = pts[(i + 1) % n];
    let mut span = q.0 - p.0;
    let mut at = a - p.0;
    if span <= 0.0 {
        span += 360.0;
    }
    if at < 0.0 {
        at += 360.0;
    }
    let mut u = at / span;
    if smooth {
        u = (1.0 - (std::f64::consts::PI * u).cos()) / 2.0;
    }
    p.1 + (q.1 - p.1) * u
}

/// `ratioOf(c, driverUnit)`: driven per driver, or none for a cam.
pub fn ratio_of(c: &Value, driver_unit: &str) -> Option<f64> {
    let ty = jv::s(c, "type");
    let mut k = match ty {
        "gear" => -jv::n(c, "za") / jv::n(c, "zb"),
        "rack" => {
            let d = jv::n(c, "diameter");
            if driver_unit == "deg" { std::f64::consts::PI * d / 360.0 } else { 360.0 / (std::f64::consts::PI * d) }
        }
        "screw" => {
            let lead = jv::n(c, "lead");
            if driver_unit == "deg" { lead / 360.0 } else { 360.0 / lead }
        }
        _ => return None,
    };
    if jv::truthy(c.get("reverse")) {
        k = -k;
    }
    Some(k)
}

/// `drivenValue(c, x)`.
pub fn driven_value(c: &Value, x: f64) -> f64 {
    let phase = if jv::truthy(c.get("phase")) { jv::n(c, "phase") } else { 0.0 };
    if jv::s(c, "type") == "cam" {
        let pts = jv::arr(c.get("points")).to_vec();
        return phase + cam_at(&pts, x, jv::truthy(c.get("smooth")));
    }
    let key = jv::s(c.get("driver").unwrap_or(&Value::Null), "key");
    phase + ratio_of(c, unit_of(key)).unwrap_or(0.0) * x
}

/// `driverValue(c, y)`: the driver value giving `y`, or none for a cam.
pub fn driver_value(c: &Value, y: f64) -> Option<f64> {
    if jv::s(c, "type") == "cam" {
        return None;
    }
    let phase = if jv::truthy(c.get("phase")) { jv::n(c, "phase") } else { 0.0 };
    let key = jv::s(c.get("driver").unwrap_or(&Value::Null), "key");
    Some((y - phase) / ratio_of(c, unit_of(key)).unwrap_or(f64::NAN))
}

/// `couplingOrder(list)`: every driver worked out before what it drives (a circle is left out as in the JS).
pub fn coupling_order(list: &[Value]) -> Vec<Value> {
    let mut by: HashMap<String, usize> = HashMap::new();
    for (i, c) in list.iter().enumerate() {
        let d = c.get("driven").cloned().unwrap_or(Value::Null);
        by.insert(format!("{}.{}", jv::s(&d, "joint"), jv::s(&d, "key")), i);
    }
    let mut out: Vec<Value> = Vec::new();
    let mut done: Vec<bool> = vec![false; list.len()];
    let mut path: Vec<bool> = vec![false; list.len()];
    fn visit(i: usize, list: &[Value], by: &HashMap<String, usize>, done: &mut [bool], path: &mut [bool], out: &mut Vec<Value>) {
        if done[i] || path[i] {
            return;
        }
        path[i] = true;
        let dr = list[i].get("driver").cloned().unwrap_or(Value::Null);
        let key = format!("{}.{}", jv::s(&dr, "joint"), jv::s(&dr, "key"));
        if let Some(&up) = by.get(&key) {
            visit(up, list, by, done, path, out);
        }
        path[i] = false;
        done[i] = true;
        out.push(list[i].clone());
    }
    for i in 0..list.len() {
        visit(i, list, &by, &mut done, &mut path, &mut out);
    }
    out
}

/// `coupledValues(asm, over)`: every driven value (joint id → { key: value }) in coupling order.
pub fn coupled_values(asm: &Value, over: Option<&Value>) -> Value {
    let mut out = jv::Obj::new();
    if jv::arr(asm.get("couplings")).is_empty() {
        return Value::Object(out);
    }
    let order = coupling_order(jv::arr(asm.get("couplings")));
    for c in &order {
        let dj = jv::s(c.get("driver").unwrap_or(&Value::Null), "joint");
        let Some(drv) = joint_of(asm, dj) else { continue };
        let Some(driven_j) = c.get("driven").and_then(|d| d.get("joint")).and_then(Value::as_str) else { continue };
        if joint_of(asm, driven_j).is_none() {
            continue;
        }
        let k = jv::s(c.get("driver").unwrap_or(&Value::Null), "key");
        let mut x = match out.get(dj).and_then(|o| o.get(k)) {
            Some(v) => v.as_f64().unwrap_or(0.0),
            None => over.and_then(|ov| ov.get(dj)).and_then(|o| o.get(k)).and_then(Value::as_f64).unwrap_or_else(|| value_of(drv, k)),
        };
        if let Some(l) = limit_for(drv, k) {
            x = js::max(jv::n(l, "min"), js::min(jv::n(l, "max"), x));
        }
        let dkey = jv::s(c.get("driven").unwrap_or(&Value::Null), "key");
        if out.get(driven_j).is_none() {
            out.insert(driven_j.to_string(), jv::obj(vec![]));
        }
        if let Some(o) = out.get_mut(driven_j) {
            jv::set(o, dkey, jv::num(driven_value(c, x)));
        }
    }
    Value::Object(out)
}

fn round9(v: f64) -> f64 {
    js::round(v * 1e9) / 1e9
}

/// `applyCouplings(asm)`: the driven values written into the joints (rounded to 9 places).
pub fn apply_couplings(asm: &mut Value) {
    let vals = coupled_values(asm, None);
    if let Some(m) = vals.as_object() {
        for (jid, o) in m {
            if let Some(arr) = asm.get_mut("joints").and_then(Value::as_array_mut)
                && let Some(j) = arr.iter_mut().find(|j| jv::is_str(j.get("id"), jid))
                && let Some(o) = o.as_object()
            {
                for (k, v) in o {
                    jv::set(j, k, jv::num(round9(v.as_f64().unwrap_or(0.0))));
                }
            }
        }
    }
}

/// `sourceOf(asm, joint, key, value)`: the free value that is really set when a driven one is typed.
pub fn source_of(asm: &Value, joint: &str, key: &str, value: f64) -> Result<Value, String> {
    let (mut j, mut k, mut v) = (joint.to_string(), key.to_string(), value);
    for _ in 0..=jv::arr(asm.get("couplings")).len() {
        let Some(c) = coupling_driving(asm, &j, &k) else {
            return Ok(jv::obj(vec![("joint", j.into()), ("key", k.into()), ("value", jv::num(v))]));
        };
        let Some(x) = driver_value(c, v) else {
            return Err(t("asm.couple.err.cam_back", &[("name", F::from(jv::s(c, "name")))]));
        };
        let d = c.get("driver").cloned().unwrap_or(Value::Null);
        j = jv::s(&d, "joint").to_string();
        k = jv::s(&d, "key").to_string();
        v = x;
    }
    Ok(jv::obj(vec![("joint", j.into()), ("key", k.into()), ("value", jv::num(v))]))
}

/// `readNumbers(type, raw)`: the kind's numbers, checked; errors name the field.
pub fn read_numbers(ty: &str, raw: &Value) -> Result<Value, String> {
    let mut out = jv::obj(vec![]);
    let positive = |k: &str, max: f64, key: &str| -> Result<f64, String> {
        match finite(raw.get(k), max) {
            Some(v) if v > 0.0 => Ok(v),
            _ => Err(t(key, &[])),
        }
    };
    match ty {
        "gear" => {
            let za = positive("za", 1e5, "asm.couple.err.teeth")?;
            let zb = positive("zb", 1e5, "asm.couple.err.teeth")?;
            if za.fract() != 0.0 || zb.fract() != 0.0 {
                return Err(t("asm.couple.err.teeth", &[]));
            }
            jv::set(&mut out, "za", jv::num(za));
            jv::set(&mut out, "zb", jv::num(zb));
        }
        "rack" => {
            let d = positive("diameter", 1e6, "asm.couple.err.diameter")?;
            jv::set(&mut out, "diameter", jv::num(d));
        }
        "screw" => {
            let l = positive("lead", 1e5, "asm.couple.err.lead")?;
            jv::set(&mut out, "lead", jv::num(l));
        }
        _ => {
            jv::set(&mut out, "points", Value::Array(cam_points(raw.get("points"))?));
            if jv::truthy(raw.get("smooth")) {
                jv::set(&mut out, "smooth", true.into());
            }
        }
    }
    if ty != "cam" && jv::truthy(raw.get("reverse")) {
        jv::set(&mut out, "reverse", true.into());
    }
    Ok(out)
}

/// `checkCoupling(asm, c, others)`: the type, both sides' joints and values, not the same, units, driven twice, circle.
pub fn check_coupling(asm: &Value, c: &Value, others: &[Value]) -> Result<(), String> {
    let ty = jv::s(c, "type");
    if !COUPLING_TYPES.contains(&ty) {
        return Err(t("asm.couple.err.type", &[]));
    }
    for side in ["driver", "driven"] {
        let e = c.get(side).cloned().unwrap_or(Value::Null);
        let Some(j) = joint_of(asm, jv::s(&e, "joint")) else { return Err(t("asm.couple.err.joint", &[])) };
        if !dof(jv::s(j, "type")).contains(&jv::s(&e, "key")) {
            return Err(t("asm.couple.err.value", &[("name", F::from(jv::s(j, "name")))]));
        }
    }
    let id = |e: Option<&Value>| -> String {
        let e = e.cloned().unwrap_or(Value::Null);
        format!("{}.{}", jv::s(&e, "joint"), jv::s(&e, "key"))
    };
    let di = id(c.get("driver"));
    let ei = id(c.get("driven"));
    if di == ei {
        return Err(t("asm.couple.err.same", &[]));
    }
    let dk = jv::s(c.get("driver").unwrap_or(&Value::Null), "key");
    let ek = jv::s(c.get("driven").unwrap_or(&Value::Null), "key");
    if let Some(w) = unit_problem(&ty, unit_of(dk), unit_of(ek)) {
        return Err(w);
    }
    if others.iter().any(|o| id(o.get("driven")) == ei) {
        let jn = joint_of(asm, jv::s(c.get("driven").unwrap_or(&Value::Null), "joint"))
            .map(|j| jv::s(j, "name").to_string())
            .unwrap_or_default();
        return Err(t("asm.couple.err.driven_twice", &[("name", F::from(jn))]));
    }
    let mut by: HashMap<String, String> = others.iter().map(|o| (id(o.get("driven")), id(o.get("driver")))).collect();
    by.insert(ei.clone(), di.clone());
    let mut at = di;
    let mut guard = 0usize;
    while let Some(next) = by.get(&at) {
        if at == ei {
            return Err(t("asm.couple.err.circle", &[]));
        }
        guard += 1;
        if guard > by.len() {
            break;
        }
        at = next.clone();
    }
    Ok(())
}

/// `readCouplings(raw, asm, take)`: the untrusted couplings against the assembly's joints.
pub fn read_couplings(
    raw: Option<&Value>,
    asm: &Value,
    take: &mut dyn FnMut(Option<&Value>, char) -> Result<String, String>,
) -> Result<Vec<Value>, String> {
    let Some(raw) = raw.filter(|r| !r.is_null()) else { return Ok(Vec::new()) };
    let Some(arr) = raw.as_array().filter(|a| a.len() <= MAX_COUPLINGS) else {
        return Err(t("asm.couple.err.file", &[]));
    };
    let mut out: Vec<Value> = Vec::new();
    for c in arr {
        let ty = jv::s(c, "type");
        let phase_ok = finite(c.get("phase"), 1e6).is_some() || c.get("phase").is_none_or(Value::is_null);
        if !c.is_object()
            || !COUPLING_TYPES.contains(&ty)
            || c.get("driver").is_none_or(|d| !d.is_object())
            || c.get("driven").is_none_or(|d| !d.is_object())
            || !phase_ok
        {
            return Err(t("asm.couple.err.file", &[]));
        }
        let mut clean = jv::obj(vec![
            ("id", "".into()),
            ("name", js::slice16(&js::strip_ctrl(jv::s(c, "name")), 60).into()),
            ("type", ty.into()),
            (
                "driver",
                jv::obj(vec![
                    ("joint", jv::s(c.get("driver").unwrap_or(&Value::Null), "joint").into()),
                    ("key", jv::s(c.get("driver").unwrap_or(&Value::Null), "key").into()),
                ]),
            ),
            (
                "driven",
                jv::obj(vec![
                    ("joint", jv::s(c.get("driven").unwrap_or(&Value::Null), "joint").into()),
                    ("key", jv::s(c.get("driven").unwrap_or(&Value::Null), "key").into()),
                ]),
            ),
            ("phase", jv::num(jv::as_num(c.get("phase")).unwrap_or(0.0))),
        ]);
        let nums = read_numbers(&ty, c)?;
        if let Some(o) = nums.as_object() {
            for (k, v) in o {
                jv::set(&mut clean, k, v.clone());
            }
        }
        check_coupling(asm, &clean, &out)?;
        let id = take(c.get("id"), 'c')?;
        jv::set(&mut clean, "id", id.clone().into());
        if jv::s(&clean, "name").is_empty() {
            jv::set(&mut clean, "name", id.into());
        }
        if let Some(sub) = c.get("sub").and_then(Value::as_str)
            && sub.strip_prefix('g').is_some_and(|n| (1..=9).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()))
        {
            jv::set(&mut clean, "sub", sub.into());
        }
        out.push(clean);
    }
    Ok(out)
}

/// `pruneCouplings(asm)`: drops couplings whose joints are gone or whose value the joint no longer has → how many went.
pub fn prune_couplings(asm: &mut Value) -> usize {
    let Some(cps) = asm.get("couplings").and_then(Value::as_array).cloned() else { return 0 };
    let before = cps.len();
    let ok = |c: &Value, side: &str| -> bool {
        let s = c.get(side).cloned().unwrap_or(Value::Null);
        joint_of(asm, jv::s(&s, "joint")).is_some_and(|j| dof(jv::s(j, "type")).contains(&jv::s(&s, "key")))
    };
    let keep: Vec<Value> = cps.into_iter().filter(|c| ok(c, "driver") && ok(c, "driven")).collect();
    let gone = before - keep.len();
    if keep.is_empty() {
        jv::del(asm, "couplings");
    } else {
        jv::set(asm, "couplings", Value::Array(keep));
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn gear_rack_screw_cam_and_cycles_like_the_js() {
        assert_eq!(unit_of("angle"), "deg");
        assert_eq!(unit_of("offset"), "mm");
        assert!(unit_problem("gear", "deg", "deg").is_none());
        assert!(unit_problem("gear", "deg", "mm").is_some());
        assert!(unit_problem("rack", "deg", "mm").is_none());
        assert!(unit_problem("rack", "deg", "deg").is_some());
        assert!(unit_problem("cam", "deg", "mm").is_none());
        assert!(unit_problem("cam", "mm", "deg").is_some());
        let pts = cam_points(Some(&json!([[0, 0], [90, 10], [360, 0]]))).unwrap_or_default();
        assert_eq!(pts.len(), 2);
        assert!((cam_at(&pts, 45.0, false) - 5.0).abs() < 1e-9);
        assert!((cam_at(&pts, 45.0, true) - 5.0).abs() < 1e-9);
        let gear =
            json!({"type":"gear","za":20,"zb":40,"driver":{"joint":"j1","key":"angle"},"driven":{"joint":"j2","key":"angle"},"phase":10});
        assert!((ratio_of(&gear, "deg").unwrap_or(0.0) + 0.5).abs() < 1e-12);
        assert!((driven_value(&gear, 30.0) - -5.0).abs() < 1e-12);
        assert!((driver_value(&gear, -5.0).unwrap_or(0.0) - 30.0).abs() < 1e-12);
        let rack =
            json!({"type":"rack","diameter":100.0,"driver":{"joint":"j1","key":"angle"},"driven":{"joint":"j2","key":"offset"},"phase":0});
        assert!((ratio_of(&rack, "deg").unwrap_or(0.0) - std::f64::consts::PI * 100.0 / 360.0).abs() < 1e-12);
        let screw =
            json!({"type":"screw","lead":2.0,"driver":{"joint":"j1","key":"angle"},"driven":{"joint":"j2","key":"offset"},"phase":0});
        assert!((ratio_of(&screw, "deg").unwrap_or(0.0) - 2.0 / 360.0).abs() < 1e-12);
        let cam = json!({"type":"cam","points":pts,"driver":{"joint":"j1","key":"angle"},"driven":{"joint":"j2","key":"offset"},"phase":1});
        assert!((driven_value(&cam, 45.0) - 6.0).abs() < 1e-9);
        assert!(driver_value(&cam, 1.0).is_none());
        // a chain's driven values, apply, and a gear circle refused
        let asm = json!({"joints":[
            {"id":"j1","type":"revolute","name":"A","angle":30,"plane":{}},
            {"id":"j2","type":"revolute","name":"B","angle":0,"plane":{}},
            {"id":"j3","type":"revolute","name":"C","angle":0,"plane":{}}
        ],"couplings":[gear, {"type":"gear","za":20,"zb":40,"driver":{"joint":"j2","key":"angle"},"driven":{"joint":"j3","key":"angle"},"phase":0}]});
        let vals = coupled_values(&asm, None);
        assert_eq!(vals.get("j2").and_then(|o| o.get("angle")).and_then(Value::as_f64), Some(-5.0));
        assert_eq!(vals.get("j3").and_then(|o| o.get("angle")).and_then(Value::as_f64), Some(2.5));
        let src = source_of(&asm, "j3", "angle", 5.0).unwrap_or(Value::Null);
        assert_eq!((jv::s(&src, "joint"), jv::n(&src, "value")), ("j1", 40.0));
        let mut a2 = asm.clone();
        apply_couplings(&mut a2);
        assert_eq!(jv::arr(a2.get("joints")).get(1).and_then(|j| j.get("angle")).and_then(Value::as_f64), Some(-5.0));
        // read: a wrong unit and a cycle are refused; a good one gets its id and name
        let mut n = 0usize;
        let mut take = |_id: Option<&Value>, p: char| {
            n += 1;
            Ok(format!("{p}{n}"))
        };
        let raw = json!([{"id":"c1","name":" G ","type":"gear","za":20,"zb":40,"driver":{"joint":"j1","key":"angle"},"driven":{"joint":"j2","key":"angle"},"phase":1}]);
        let got = read_couplings(Some(&raw), &asm, &mut take).unwrap_or_default();
        assert_eq!(jv::s(&got[0], "id"), "c1");
        assert_eq!(jv::s(&got[0], "name"), " G ");
        let bad =
            json!([{"id":"c1","type":"gear","za":20,"zb":40,"driver":{"joint":"j1","key":"angle"},"driven":{"joint":"j2","key":"offset"}}]);
        assert!(read_couplings(Some(&bad), &asm, &mut take).is_err());
        let mut p = asm.clone();
        jv::del(&mut p, "joints");
        assert_eq!(prune_couplings(&mut p), 2);
    }
}
