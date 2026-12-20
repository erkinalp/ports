//! asm-drag-solve.js — the drag solve of an assembly (0.12 ORS4.16 / 0.14 MW.455; DOM-free).
//! Ported so far: the limits, `readPins(raw, jointIds)`, `isPinned`, `setPinned` and `pathJoints(asm, builds, world, inst)`.
//! The solve itself (`solveDrag`, `movePointTo`, `applyDragValues`) waits on the loop solver of `placeAll`.

use crate::asm::{self, Builds};
use crate::js;
use crate::jv;
use crate::vec::M4;
use serde_json::Value;
use std::collections::HashSet;

pub const DRAG_TOL: f64 = 1e-4;
pub const DRAG_MAX_ITER: usize = 60;
pub const DRAG_MAX_MS: f64 = 60.0;

fn js_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::Null), Some(Value::Null)) => true,
        (None, None) => true,
        _ => false,
    }
}

/// `readPins(raw, jointIds)`: the joint ids left out of a drag's solve, in order, once each.
pub fn read_pins(raw: Option<&Value>, joint_ids: &HashSet<String>) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    for id in arr {
        let Some(s) = id.as_str() else { continue };
        if joint_ids.contains(s) && !out.iter().any(|x| x.as_str() == Some(s)) {
            out.push(id.clone());
        }
    }
    out
}

fn includes_pin(pins: Option<&Value>, id: &Value) -> bool {
    jv::arr(pins).iter().any(|x| js_eq(Some(x), Some(id)))
}

/// `isPinned(asm, id)`.
pub fn is_pinned(asm: &Value, id: &Value) -> bool {
    includes_pin(asm.get("pins"), id)
}

/// `setPinned(asm, id, on)`: add or remove a pin; the key goes when the last pin does.
pub fn set_pinned(asm: &mut Value, id: &Value, on: bool) {
    let had = is_pinned(asm, id);
    if on && !had {
        let mut pins = jv::arr(asm.get("pins")).to_vec();
        pins.push(id.clone());
        jv::set(asm, "pins", Value::Array(pins));
    } else if !on && had {
        let pins: Vec<Value> = jv::arr(asm.get("pins")).iter().filter(|x| !js_eq(Some(x), Some(id))).cloned().collect();
        if pins.is_empty() {
            jv::del(asm, "pins");
        } else {
            jv::set(asm, "pins", Value::Array(pins));
        }
    }
}

/// `pathJoints(asm, builds, world, inst)`: the joints from the grounded part to `inst` (parents first), or null.
pub fn path_joints(asm: &Value, builds: &Builds, world: &[(String, M4)], inst: &str) -> Value {
    let tree = asm::joint_tree(asm, builds, world);
    let mut by_child: Vec<(String, Value)> = Vec::new();
    for x in &tree {
        let child = js::str_of(x.get("child"));
        if let Some(e) = by_child.iter_mut().find(|(c, _)| *c == child) {
            e.1 = x.clone();
        } else {
            by_child.push((child, x.clone()));
        }
    }
    let mut out: Vec<Value> = Vec::new();
    let mut at: Option<String> = Some(inst.to_string());
    let mut guard = 0usize;
    while let Some(cur) = at.clone() {
        let Some((_, x)) = by_child.iter().find(|(c, _)| *c == cur) else { break };
        if guard >= 10000 {
            break;
        }
        guard += 1;
        let jid = x.get("joint").cloned().unwrap_or(Value::Null);
        let j = jv::arr(asm.get("joints")).iter().find(|j| js_eq(j.get("id"), Some(&jid))).cloned().unwrap_or(Value::Null);
        out.insert(0, j);
        at = x.get("parent").and_then(Value::as_str).map(str::to_string);
    }
    let first_id = jv::arr(asm.get("instances")).first().and_then(|i| i.get("id")).cloned();
    let same = match (&at, &first_id) {
        (None, None) => true,
        (Some(a), Some(Value::String(b))) => a == b,
        _ => false,
    };
    if same { Value::Array(out) } else { Value::Null }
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
    fn clone(v: &Value) -> Value {
        v.clone()
    }

    #[test]
    fn drag_pins_match_the_js_under_node() {
        // the hashes of `node tests/asm_drag_pins_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check(
            "consts",
            &jv::obj(vec![
                ("DRAG_TOL", jv::num(DRAG_TOL)),
                ("DRAG_MAX_ITER", jv::unum(DRAG_MAX_ITER)),
                ("DRAG_MAX_MS", jv::num(DRAG_MAX_MS)),
            ]),
            "fa8863f0e83bc9e0",
        );
        let jids: HashSet<String> = ["j1".to_string(), "j2".to_string()].into_iter().collect();
        let rp = |raw: Value, ids: &HashSet<String>| Value::Array(read_pins(Some(&raw), ids));
        let none: HashSet<String> = HashSet::new();
        check(
            "readPins",
            &Value::Array(vec![
                Value::Array(read_pins(None, &jids)),
                rp(json!({}), &jids),
                rp(json!([]), &jids),
                rp(json!(["j1", "j2", "j1", "j9", 5, null, "j2"]), &jids),
                rp(json!(["j1"]), &none),
            ]),
            "bc8d271a5ee6c8fc",
        );
        let mut p = json!({"id": "a"});
        let was0 = is_pinned(&p, &json!("j1"));
        set_pinned(&mut p, &json!("j1"), true);
        let p1 = clone(&p);
        let was1 = is_pinned(&p, &json!("j1"));
        set_pinned(&mut p, &json!("j1"), true);
        let p2 = clone(&p);
        set_pinned(&mut p, &json!("j2"), true);
        let p3 = clone(&p);
        set_pinned(&mut p, &json!("j1"), false);
        let p4 = clone(&p);
        set_pinned(&mut p, &json!("j2"), false);
        let p5 = clone(&p);
        let mut empty_pin = json!({"pins": []});
        set_pinned(&mut empty_pin, &json!("j1"), false);
        let p6 = clone(&empty_pin);
        let mut p7 = json!({"pins": ["j1"]});
        set_pinned(&mut p7, &json!("j1"), true);
        check(
            "pinned",
            &jv::obj(vec![
                ("was0", was0.into()),
                ("was1", was1.into()),
                ("p1", p1),
                ("p2", p2),
                ("p3", p3),
                ("p4", p4),
                ("p5", p5),
                ("p6", p6),
                ("p7", p7.clone()),
            ]),
            "063e2290614cad05",
        );

        let asm = json!({
            "parts": {"p1": {"name": "A", "part": {"name": "A", "features": []}}, "p2": {"name": "B", "part": {"name": "B", "features": []}}},
            "instances": [
                {"id": "i1", "part": "p1", "name": "A<1>", "place": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]},
                {"id": "i2", "part": "p2", "name": "B<1>", "place": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]},
                {"id": "i3", "part": "p2", "name": "B<2>", "place": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]},
                {"id": "i4", "part": "p2", "name": "B<3>", "place": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]}
            ],
            "joints": [
                {"id": "j1", "type": "revolute", "name": "J1", "a": {"inst": "i1", "plane": {"kind": "base", "name": "top"}}, "b": {"inst": "i2", "plane": {"kind": "base", "name": "top"}}, "angle": 0},
                {"id": "j2", "type": "revolute", "name": "J2", "a": {"inst": "i2", "plane": {"kind": "base", "name": "top"}}, "b": {"inst": "i3", "plane": {"kind": "base", "name": "top"}}, "angle": 0},
                {"id": "j3", "type": "revolute", "name": "J3", "a": {"inst": "i1", "plane": {"kind": "base", "name": "top"}}, "b": {"inst": "i3", "plane": {"kind": "base", "name": "top"}}, "angle": 0}
            ],
            "seq": 20
        });
        let builds = Builds::new();
        let ident: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let world: Vec<(String, M4)> = vec![("i1".into(), ident), ("i2".into(), ident), ("i3".into(), ident), ("i4".into(), ident)];
        let pj = |a: &Value, inst: &str| -> Value {
            let r = path_joints(a, &builds, &world, inst);
            if r.is_null() {
                Value::Null
            } else {
                Value::Array(jv::arr(Some(&r)).iter().map(|j| j.get("id").cloned().unwrap_or(Value::Null)).collect())
            }
        };
        let empty = json!({"parts": {}, "instances": [], "joints": [], "seq": 1});
        let paths = Value::Array(vec![pj(&asm, "i1"), pj(&asm, "i2"), pj(&asm, "i3"), pj(&asm, "i4"), pj(&asm, "i9"), {
            let r = path_joints(&empty, &Builds::new(), &[], "i1");
            if r.is_null() { Value::Null } else { Value::Array(jv::arr(Some(&r)).to_vec()) }
        }]);
        check("paths", &paths, "36bf1a9ac93ccf68");
        check("asm", &asm, "36d8fa2635a77371");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
