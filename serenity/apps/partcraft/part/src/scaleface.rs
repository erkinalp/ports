//! scaleface.js — 0.14 MW.400: the Scale face feature's data and checks. `scaleface { faces: [FaceRef] (exactly one),
//! mode: 'uniform' | 'one', factor (> 0), factor2 (> 0, mode 'one'), dir: 'x'|'y'|'z'|[x,y,z], about?: [x,y,z] }`.
//! Built by the mesh kernel (scaleface-mesh.js, open).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use crate::readers::{self as rd, Ctx};
use serde_json::Value;

pub const SCALEFACE_MODES: [&str; 2] = ["uniform", "one"];
pub const SCALEFACE_AXES: [&str; 3] = ["x", "y", "z"];

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}

fn vec3_abs(a: Option<&Value>) -> bool {
    rd::vec3_abs(a)
}

/// `scalefaceProblem(f)`: the one thing wrong with the numbers, as a language key, or None.
pub fn scaleface_problem(f: &Value) -> Option<&'static str> {
    let mode = f.get("mode").and_then(Value::as_str).unwrap_or("");
    if !SCALEFACE_MODES.contains(&mode) {
        return Some("scaleface.err.mode");
    }
    let factor_ok = fin(f.get("factor"), 0.0, 1e4) && jv::as_num(f.get("factor")).is_some_and(|x| x > 0.0);
    if !factor_ok {
        return Some("scaleface.err.factor");
    }
    if mode == "one" {
        let f2 = match f.get("factor2") {
            None | Some(Value::Null) => Some(1.0),
            Some(v) => jv::as_num(Some(v)),
        };
        if !(f2.is_some_and(|x| x.is_finite() && (0.0..=1e4).contains(&x) && x > 0.0)) {
            return Some("scaleface.err.factor");
        }
        let dir_ok = match f.get("dir") {
            Some(Value::String(s)) => SCALEFACE_AXES.contains(&s.as_str()),
            Some(v @ Value::Array(_)) => {
                vec3_abs(Some(v))
                    && js::hypot3(
                        v.get(0).and_then(Value::as_f64).unwrap_or(0.0),
                        v.get(1).and_then(Value::as_f64).unwrap_or(0.0),
                        v.get(2).and_then(Value::as_f64).unwrap_or(0.0),
                    ) > 0.0
            }
            _ => false,
        };
        if !dir_ok {
            return Some("scaleface.err.dir");
        }
    }
    if let Some(ab) = f.get("about").filter(|v| !v.is_null())
        && !vec3_abs(Some(ab))
    {
        return Some("scaleface.err.about");
    }
    None
}

/// `readScaleface(f, g, c)`.
pub fn read_scaleface(f: &Value, g: &mut Value, c: &Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let need = |ok: bool, key: &str| if ok { Ok(()) } else { Err(t(key, &[("name", F::S(gname.clone()))])) };
    need(jv::as_arr(f.get("faces")).is_some_and(|a| a.len() <= 1), "model.file.bad.its_face_list")?;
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
    for k in ["mode", "factor"] {
        if let Some(v) = f.get(k) {
            jv::set(g, k, v.clone());
        }
    }
    jv::set(g, "factor2", f.get("factor2").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| jv::num(1.0)));
    jv::set(
        g,
        "dir",
        match f.get("dir") {
            Some(Value::Null) | None => Value::String("x".into()),
            Some(Value::Array(a)) => Value::Array(a.clone()),
            Some(v) => v.clone(),
        },
    );
    if let Some(ab) = f.get("about").filter(|v| jv::truthy(Some(v))) {
        if let Some(a) = ab.as_array() {
            jv::set(g, "about", Value::Array(a.clone()));
        } else {
            jv::set(g, "about", ab.clone());
        }
    }
    need(scaleface_problem(g).is_none(), "scaleface.file.bad.size")?;
    Ok(())
}

/// `usesScaleface(part)`.
pub fn uses_scaleface(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "scaleface")
}
