//! asm-place.js — the geometry of placing a part on a face or a plane and of a grid of positions (0.14 MW.281; DOM-free).
//! Ported so far: `readGrids(raw, insts, readPlane, take)` → the clean list kept on an assembly (`asm.grids`), with
//! `MAX_POSITIONS` 2000 and `MAX_GRIDS` 100. The rest of asm-place.js (`flatFaces`, `baseOf`, `poseOn`, …) is still open.

use crate::js;
use crate::jv;
use crate::readers::{self, Ctx};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const MAX_POSITIONS: usize = 2000;
pub const MAX_GRIDS: usize = 100;

fn num(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    v.and_then(Value::as_f64).is_some_and(|x| x.is_finite() && x >= lo && x <= hi)
}

fn vec3(v: Option<&Value>, lim: f64) -> bool {
    v.and_then(Value::as_array).is_some_and(|a| a.len() == 3 && a.iter().all(|x| num(Some(x), -lim, lim)))
}

fn int(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0 && *x >= 1.0 && *x <= MAX_POSITIONS as f64)
}

fn strip_low_ctrl(s: &str) -> String {
    s.chars().filter(|c| (*c as u32) >= 0x20).collect()
}

/// `readGrids(raw, insts, readPlane, take)`: the grids of an untrusted file; a bad grid is left out.
pub fn read_grids(
    raw: Option<&Value>,
    inst_ids: &HashSet<String>,
    take: &mut dyn FnMut(Option<&Value>, char) -> Result<String, String>,
) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Some(arr) = raw.and_then(Value::as_array) else { return out };
    let empty_ids: HashSet<String> = HashSet::new();
    let empty_types: HashMap<String, String> = HashMap::new();
    let ctx = Ctx { ids: &empty_ids, types: &empty_types, any_id: true };
    for g in arr.iter().take(MAX_GRIDS) {
        if !g.is_object() {
            continue;
        }
        let Some(id) = g.get("id").and_then(Value::as_str).filter(|s| crate::re::prefixed_id(s, 'g')) else { continue };
        let Some(inst) = g.get("inst").and_then(Value::as_str).filter(|s| inst_ids.contains(*s)) else { continue };
        if !vec3(g.get("o"), 1e9)
            || !vec3(g.get("x"), 1.000001)
            || !vec3(g.get("y"), 1.000001)
            || !num(g.get("sx"), 1e-3, 1e6)
            || !num(g.get("sy"), 1e-3, 1e6)
        {
            continue;
        }
        let (Some(nx), Some(ny)) = (int(g.get("nx")), int(g.get("ny"))) else { continue };
        if nx * ny > MAX_POSITIONS as f64 {
            continue;
        }
        let Ok(plane) = readers::read_plane(g.get("plane"), &ctx, false) else { continue };
        if take(g.get("id"), 'g').is_err() {
            continue;
        }
        let name = match g.get("name").and_then(Value::as_str) {
            Some(s) => js::slice16(&strip_low_ctrl(s), 60),
            None => String::new(),
        };
        let arr3 = |k: &str| Value::Array(jv::arr(g.get(k)).to_vec());
        let mut o = jv::obj(vec![
            ("id", g.get("id").cloned().unwrap_or(Value::Null)),
            ("name", if name.is_empty() { id.into() } else { name.into() }),
            ("inst", g.get("inst").cloned().unwrap_or(Value::Null)),
            ("plane", plane),
            ("o", arr3("o")),
            ("x", arr3("x")),
            ("y", arr3("y")),
            ("sx", g.get("sx").cloned().unwrap_or(Value::Null)),
            ("sy", g.get("sy").cloned().unwrap_or(Value::Null)),
            ("nx", g.get("nx").cloned().unwrap_or(Value::Null)),
            ("ny", g.get("ny").cloned().unwrap_or(Value::Null)),
        ]);
        if matches!(g.get("read"), Some(Value::Bool(true))) {
            jv::set(&mut o, "read", true.into());
        }
        out.push(o);
    }
    out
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

    fn base(extra: Value) -> Value {
        let mut m = json!({"id": "g1", "name": "Grid A", "inst": "i1", "plane": {"kind": "base", "name": "top"},
            "o": [0, 0, 0], "x": [1, 0, 0], "y": [0, 0, 1], "sx": 10, "sy": 20, "nx": 3, "ny": 2})
        .as_object()
        .unwrap()
        .clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }

    fn run(raw: Value, insts: &HashSet<String>) -> Value {
        let mut seen: HashSet<String> = HashSet::new();
        let mut take = |id: Option<&Value>, re: char| -> Result<String, String> {
            match id.and_then(Value::as_str) {
                Some(s) if crate::re::prefixed_id(s, re) && !seen.contains(s) => {
                    seen.insert(s.to_string());
                    Ok(s.to_string())
                }
                _ => Err("bad id".into()),
            }
        };
        Value::Array(read_grids(Some(&raw), insts, &mut take))
    }

    #[test]
    fn grids_match_the_js_under_node() {
        // the hashes of `node tests/asm_grids_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let insts: HashSet<String> = ["i1".to_string(), "i2".to_string()].into_iter().collect();
        check("consts", &jv::obj(vec![("MAX_POSITIONS", jv::unum(MAX_POSITIONS)), ("MAX_GRIDS", jv::unum(MAX_GRIDS))]), "7ea3cd905dd1dbe1");
        check("empty", &Value::Array(vec![run(Value::Null, &insts), run(json!({}), &insts), run(json!([]), &insts)]), "ac331af5ddcf98c5");
        let valid = run(
            json!([
                base(json!({})),
                base(json!({"id": "g2", "name": "", "plane": {"kind": "face", "feature": "f1", "face": "start"}, "o": [1.5, -2, 3],
                    "x": [0.7071067811865476, 0, -0.7071067811865476], "y": [0, 1, 0], "sx": 12.5, "sy": 0.001, "nx": 1, "ny": 2000, "read": true})),
                base(
                    json!({"id": "g3", "name": "a\u{1}b\u{7f}c", "inst": "i2", "plane": {"kind": "base", "name": "front"}, "read": false})
                ),
                base(json!({"id": "g4", "name": "n".repeat(100), "plane": {"kind": "base", "name": "right"}})),
                base(json!({"id": "g6", "plane": {"kind": "face", "feature": "f1234567890", "face": "start"}})),
            ]),
            &insts,
        );
        check("valid", &valid, "2d26afd4a3f486d7");
        let invalid = run(
            json!([
                base(json!({"id": "g9", "inst": "i9"})),
                base(json!({"id": "x1"})),
                base(json!({"id": "g01"})),
                base(json!({"id": "g10", "o": [1e10, 0, 0]})),
                base(json!({"id": "g11", "x": [1.1, 0, 0]})),
                base(json!({"id": "g12", "y": [0, 1.0000011, 0]})),
                base(json!({"id": "g13", "sx": 0.0001})),
                base(json!({"id": "g14", "sy": 2e6})),
                base(json!({"id": "g15", "nx": 1.5})),
                base(json!({"id": "g16", "ny": 0})),
                base(json!({"id": "g17", "nx": 100, "ny": 21})),
                base(json!({"id": "g18", "plane": {"kind": "bad"}})),
                base(json!({"id": "g19", "plane": {"kind": "base", "name": "side"}})),
                base(json!({"id": "g1"})),
                json!("notobj"),
                base(json!({"id": "g5", "plane": {"kind": "face", "feature": "f12345678901234567", "face": "start"}})),
            ]),
            &insts,
        );
        check("invalid", &invalid, "72f7fc3807012a33");
        check("dup", &run(json!([base(json!({})), base(json!({"id": "g1"}))]), &insts), "8ed3cd4d5aea8817");
        check(
            "bounds",
            &run(
                json!([base(json!({"id": "g20", "x": [-1.000001, 0, 0], "y": [0, 0, 1.000001], "sx": 1e6, "sy": 1e6,
                    "nx": 1, "ny": 1, "o": [-1e9, 1e9, 0]}))]),
                &insts,
            ),
            "d8267e06f81a13a4",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }
}
