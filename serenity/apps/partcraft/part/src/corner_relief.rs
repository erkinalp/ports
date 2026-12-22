//! corner-relief.js — 0.13 MW.19: the Corner relief feature's data. `cornerrelief { faces: [FaceRef], from: featureId|null,
//! dia: mm, style: 'dogbone'|'tbone', side: 'long'|'short', clearance: mm }`. Built by the mesh kernel
//! (corner-relief-mesh.js, open).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use crate::readers::{self as rd, Ctx};
use serde_json::Value;

pub const RELIEF_STYLES: [&str; 2] = ["dogbone", "tbone"];
pub const RELIEF_SIDES: [&str; 2] = ["long", "short"];

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}

/// `reliefProblem(f)`: the one thing wrong with this feature's numbers and choices, as a language key, or None.
pub fn relief_problem(f: &Value) -> Option<&'static str> {
    if !fin(f.get("dia"), 0.0, 1000.0) || !jv::as_num(f.get("dia")).is_some_and(|x| x > 0.0) {
        return Some("corner.err.dia");
    }
    let style = f.get("style").and_then(Value::as_str).unwrap_or("");
    if !RELIEF_STYLES.contains(&style) {
        return Some("corner.err.style");
    }
    let side = f.get("side").and_then(Value::as_str).unwrap_or("");
    if !RELIEF_SIDES.contains(&side) {
        return Some("corner.err.side");
    }
    let dia = jv::as_num(f.get("dia")).unwrap_or(0.0);
    if !fin(f.get("clearance"), 0.0, 1e300) || !jv::as_num(f.get("clearance")).is_some_and(|c| c < dia / 2.0) {
        return Some("corner.err.clearance");
    }
    None
}

/// `readCornerRelief(f, g, c)`.
pub fn read_corner_relief(f: &Value, g: &mut Value, c: &Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let need = |ok: bool, key: &str| if ok { Ok(()) } else { Err(t(key, &[("name", F::S(gname.clone()))])) };
    need(jv::as_arr(f.get("faces")).is_some_and(|a| a.len() <= 500), "model.file.bad.its_face_list")?;
    let mut faces = Vec::new();
    for r in jv::arr(f.get("faces")) {
        let ok =
            jv::truthy(Some(r)) && rd::good_name(r.get("name")) && re::name_features(jv::s(r, "name")).iter().all(|x| c.ids.contains(x));
        need(ok, "model.file.bad.a_face_reference")?;
        need(r.get("at").is_none() || rd::vec3_abs(r.get("at")), "model.file.bad.a_face_position")?;
        let mut o = jv::obj(vec![("name", r.get("name").cloned().unwrap_or(Value::Null))]);
        if jv::truthy(r.get("at")) {
            jv::set(&mut o, "at", Value::Array(jv::arr(r.get("at")).to_vec()));
        }
        faces.push(o);
    }
    jv::set(g, "faces", Value::Array(faces));
    let from_ok = match f.get("from") {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => c.ids.contains(s),
        _ => false,
    };
    need(from_ok, "corner.file.bad.from")?;
    jv::set(g, "from", f.get("from").filter(|v| !v.is_null()).cloned().unwrap_or(Value::Null));
    for k in ["dia", "style", "side"] {
        if let Some(v) = f.get(k) {
            jv::set(g, k, v.clone());
        }
    }
    jv::set(g, "clearance", f.get("clearance").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| jv::num(0.0)));
    need(relief_problem(g).is_none(), "corner.file.bad.size")?;
    Ok(())
}

/// `usesCornerRelief(part)` (a Manufacture operation's reliefs option counts too).
pub fn uses_corner_relief(part: &Value) -> bool {
    if jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "cornerrelief") {
        return true;
    }
    let ops = part.get("studies").and_then(|s| s.get("manufacture")).and_then(|m| m.get("ops"));
    jv::arr(ops)
        .iter()
        .any(|o| o.get("params").is_some_and(|p| matches!(p.get("reliefs").and_then(Value::as_str), Some("dogbone") | Some("tbone"))))
}

/// `reliefDeps(f)`: feature ids a Corner relief depends on (its cut feature).
pub fn relief_deps(f: &Value) -> Vec<Value> {
    match (jv::s(f, "type"), f.get("from").and_then(Value::as_str)) {
        ("cornerrelief", Some(s)) => vec![Value::String(s.to_string())],
        _ => Vec::new(),
    }
}

/// `toolDiameters(part, starter)`: the tool diameters a part's Manufacture study offers, else the starter list.
pub fn tool_diameters(part: &Value, starter: &[Value]) -> Vec<f64> {
    let tools = part.get("studies").and_then(|s| s.get("manufacture")).and_then(|m| m.get("tools"));
    let list: Vec<Value> = match tools.and_then(Value::as_array) {
        Some(a) if !a.is_empty() => a.clone(),
        _ => starter.to_vec(),
    };
    let mut set: Vec<f64> = Vec::new();
    for tl in list {
        let d = tl.get("d").and_then(Value::as_f64);
        let kind = tl.get("kind").and_then(Value::as_str);
        if let Some(d) = d
            && tl.get("d").is_some_and(Value::is_number)
            && d.is_finite()
            && !matches!(kind, Some("drill") | Some("face") | Some("chamfer"))
            && d > 0.0
            && !set.contains(&d)
        {
            set.push(d);
        }
    }
    set.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    set
}
