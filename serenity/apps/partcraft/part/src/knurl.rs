//! knurl.js — 0.13 MW.18: the Knurl feature's data. `knurl { faces: [FaceRef], style: 'straight'|'diamond', pitch (mm),
//! depth (mm), helix (° from the axis, diamond only), chamfer (mm) }`. The groove count is `round(π d / pitch)`.
//! Built by the mesh kernel (knurl-mesh.js, open).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use crate::readers::{self as rd, Ctx};
use serde_json::Value;

pub const KNURL_STYLES: [&str; 2] = ["straight", "diamond"];

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}

/// `knurlProblem(f)`: the one thing wrong with the numbers, as a language key, or None.
pub fn knurl_problem(f: &Value) -> Option<&'static str> {
    let style = f.get("style").and_then(Value::as_str).unwrap_or("");
    if !KNURL_STYLES.contains(&style) {
        return Some("knurl.err.style");
    }
    if !fin(f.get("pitch"), 1e-3, 1e3) {
        return Some("knurl.err.pitch");
    }
    if !fin(f.get("depth"), 1e-4, 1e3) {
        return Some("knurl.err.depth");
    }
    if style == "diamond" && !fin(f.get("helix"), 5.0, 75.0) {
        return Some("knurl.err.helix");
    }
    let ch = match f.get("chamfer") {
        None | Some(Value::Null) => Some(0.0),
        Some(v) => jv::as_num(Some(v)),
    };
    if !ch.is_some_and(|c| c.is_finite() && (0.0..=1e3).contains(&c)) {
        return Some("knurl.err.chamfer");
    }
    None
}

/// `grooveCount(d, pitch)`: the groove count and the pitch really cut on a face of diameter d.
pub fn groove_count(d: f64, pitch: f64) -> f64 {
    js::max(3.0, js::round(std::f64::consts::PI * d / pitch))
}

/// `readKnurl(f, g, c)`.
pub fn read_knurl(f: &Value, g: &mut Value, c: &Ctx) -> Result<(), String> {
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
    for k in ["style", "pitch", "depth"] {
        if let Some(v) = f.get(k) {
            jv::set(g, k, v.clone());
        }
    }
    jv::set(g, "helix", f.get("helix").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| jv::num(30.0)));
    jv::set(g, "chamfer", f.get("chamfer").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| jv::num(0.0)));
    need(knurl_problem(g).is_none(), "knurl.file.bad.size")?;
    Ok(())
}

/// `usesKnurl(part)`.
pub fn uses_knurl(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "knurl")
}
