//! defeature-model.js — 0.13 MW.14: the Defeature feature's data. `defeature { faces: [FaceRef], find: bool, limit: mm,
//! holes, bosses, fillets, chamfers: bool }`. Built by the mesh kernel (defeature-mesh.js, open).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use crate::readers::{self as rd, Ctx};
use serde_json::Value;

pub const DEFEATURE_KINDS: [&str; 4] = ["holes", "bosses", "fillets", "chamfers"];

/// The inline `defeature` case of part.js's feature reader.
pub fn read_defeature(f: &Value, g: &mut Value, c: &Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let need = |ok: bool, key: &str| if ok { Ok(()) } else { Err(t(key, &[("name", F::S(gname.clone()))])) };
    need(jv::as_arr(f.get("faces")).is_some_and(|a| a.len() <= 500), "model.file.bad.its_face_list")?;
    let mut faces = Vec::new();
    for r in jv::arr(f.get("faces")) {
        let ok =
            jv::truthy(Some(r)) && rd::good_name(r.get("name")) && re::name_features(jv::s(r, "name")).iter().all(|x| c.ids.contains(x));
        need(ok, "model.file.bad.a_face_reference")?;
        need(r.get("at").is_none() || rd::vec3(r.get("at")), "model.file.bad.a_face_position")?;
        let mut o = jv::obj(vec![("name", r.get("name").cloned().unwrap_or(Value::Null))]);
        if jv::truthy(r.get("at")) {
            jv::set(&mut o, "at", Value::Array(jv::arr(r.get("at")).to_vec()));
        }
        faces.push(o);
    }
    jv::set(g, "faces", Value::Array(faces));
    need(jv::finite(f.get("limit")).is_some_and(|x| (1e-6..=1e5).contains(&x)), "model.file.bad.the_size")?;
    jv::set(g, "find", matches!(f.get("find"), Some(Value::Bool(true))).into());
    jv::set(g, "limit", f.get("limit").cloned().unwrap_or(Value::Null));
    for k in ["holes", "bosses", "fillets", "chamfers"] {
        jv::set(g, k, (!matches!(f.get(k), Some(Value::Bool(false)))).into());
    }
    Ok(())
}

/// `usesDefeature(part)`.
pub fn uses_defeature(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "defeature")
}
