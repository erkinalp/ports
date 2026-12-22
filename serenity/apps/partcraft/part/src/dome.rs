//! dome.js — 0.13 MW.43: the Dome feature's data and height law. `dome { faces: [FaceRef], height (mm, signed), shape:
//! 'round' | 'flat', crown (0 … 0.9) }`. The height over a point is `height · f(s)`, `s = min(1, t / (1 − crown))`,
//! `t = d(p) / dmax`, `f(s) = sqrt(1 − (1 − s)²)` (a quarter ellipse). Built by the mesh kernel (dome-mesh.js, open).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use crate::readers::{self as rd, Ctx};
use serde_json::Value;

pub const DOME_SHAPES: [&str; 2] = ["round", "flat"];

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}

/// `domeProblem(f)`: the one thing wrong with the numbers, as a language key, or None.
pub fn dome_problem(f: &Value) -> Option<&'static str> {
    let shape = f.get("shape").and_then(Value::as_str).unwrap_or("");
    if !DOME_SHAPES.contains(&shape) {
        return Some("dome.err.shape");
    }
    if !fin(f.get("height"), -1e5, 1e5) {
        return Some("dome.err.height");
    }
    if jv::as_num(f.get("height")) == Some(0.0) {
        return Some("dome.err.zero");
    }
    let crown = match f.get("crown") {
        None | Some(Value::Null) => Some(0.0),
        Some(v) => jv::as_num(Some(v)),
    };
    if !crown.is_some_and(|c| c.is_finite() && (0.0..=0.9).contains(&c)) {
        return Some("dome.err.crown");
    }
    None
}

/// `domeProfile(s)`: the profile f(s), 0..1 → 0..1 (a quarter ellipse: vertical at the edge, level at the top).
pub fn dome_profile(s: f64) -> f64 {
    let u = 1.0 - js::max(0.0, js::min(1.0, s));
    js::max(0.0, 1.0 - u * u).sqrt()
}

/// `domeShare(shape, crown, tt)`: the height share at distance share t for a shape and crown.
pub fn dome_share(shape: &str, crown: Option<f64>, tt: f64) -> f64 {
    let c = crown.filter(|c| *c != 0.0 && !c.is_nan()).unwrap_or(0.0);
    let s = if shape == "flat" { tt / (1.0 - c) } else { tt };
    dome_profile(s)
}

/// `readDome(f, g, c)`.
pub fn read_dome(f: &Value, g: &mut Value, c: &Ctx) -> Result<(), String> {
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
    for k in ["height", "shape"] {
        if let Some(v) = f.get(k) {
            jv::set(g, k, v.clone());
        }
    }
    jv::set(g, "crown", f.get("crown").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| jv::num(0.0)));
    need(dome_problem(g).is_none(), "dome.file.bad.size")?;
    Ok(())
}

/// `usesDome(part)`.
pub fn uses_dome(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "dome")
}
