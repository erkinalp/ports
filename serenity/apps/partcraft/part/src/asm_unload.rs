//! asm-unload.js — 0.14 MW.575: unload parts of a big assembly. An unloaded copy stays in the file as
//! `instance.unloaded = true`: it is not built, sits at its last solved place (frozen), and is drawn as a box from
//! `asm.parts[pid].box` (its last build's bounding box). No file version change: an older PartCraft ignores both keys
//! and opens everything loaded (the box is dropped when it saves).

use crate::jv;
use serde_json::Value;
use std::collections::HashMap;

pub const COPIES_OFFER: usize = 200;

fn by_id<'a>(asm: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("instances")).iter().find(|i| jv::is_str(i.get("id"), id))
}
fn by_id_mut<'a>(asm: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    asm.get_mut("instances").and_then(Value::as_array_mut)?.iter_mut().find(|i| jv::is_str(i.get("id"), id))
}
fn id_set(ids: &[String]) -> std::collections::HashSet<String> {
    ids.iter().cloned().collect()
}
fn frozen_ok(m: Option<&Value>) -> Option<Vec<f64>> {
    let a = m?.as_array()?;
    if a.len() != 16 {
        return None;
    }
    let mut out = Vec::with_capacity(16);
    for v in a {
        let n = jv::as_num(Some(v))?;
        if !n.is_finite() {
            return None;
        }
        out.push(n);
    }
    Some(out)
}

/// `unload(asm, ids, world)`: n copies newly unloaded; `world` freezes each place from its matrix.
pub fn unload(asm: &mut Value, ids: &[String], world: Option<&HashMap<String, Vec<f64>>>) -> usize {
    let want = id_set(ids);
    let mut n = 0;
    if let Some(arr) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        for i in arr.iter_mut() {
            if !want.contains(jv::s(i, "id")) || jv::truthy(i.get("unloaded")) {
                continue;
            }
            if let Some(w) = world.and_then(|w| w.get(jv::s(i, "id"))).filter(|w| w.len() == 16 && w.iter().all(|v| v.is_finite())) {
                jv::set(i, "place", jv::nums(w));
            }
            jv::set(i, "unloaded", true.into());
            n += 1;
        }
    }
    n
}

/// `load(asm, ids)`: n copies newly loaded.
pub fn load(asm: &mut Value, ids: &[String]) -> usize {
    let want = id_set(ids);
    let mut n = 0;
    if let Some(arr) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        for i in arr.iter_mut() {
            if want.contains(jv::s(i, "id")) && jv::truthy(i.get("unloaded")) {
                jv::del(i, "unloaded");
                n += 1;
            }
        }
    }
    n
}

/// `unloadAllBut(asm, ids, world)`.
pub fn unload_all_but(asm: &mut Value, ids: &[String], world: Option<&HashMap<String, Vec<f64>>>) -> usize {
    let keep = id_set(ids);
    load(asm, ids);
    let rest: Vec<String> =
        jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).filter(|id| !keep.contains(id)).collect();
    unload(asm, &rest, world)
}

/// `loadAll(asm)`.
pub fn load_all(asm: &mut Value) -> usize {
    let ids: Vec<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    load(asm, &ids)
}

/// `isUnloaded(asm, id)`.
pub fn is_unloaded(asm: &Value, id: &str) -> bool {
    by_id(asm, id).is_some_and(|i| jv::truthy(i.get("unloaded")))
}

/// `unloadedCount(asm)`.
pub fn unloaded_count(asm: &Value) -> usize {
    jv::arr(asm.get("instances")).iter().filter(|i| jv::truthy(i.get("unloaded"))).count()
}

/// `skipsPart(asm, pid)`: true only when every copy of the part is unloaded.
pub fn skips_part(asm: &Value, pid: &str) -> bool {
    let mut any = false;
    for i in jv::arr(asm.get("instances")) {
        if jv::s(i, "part") == pid {
            if !jv::truthy(i.get("unloaded")) {
                return false;
            }
            any = true;
        }
    }
    any
}

/// `jointWaits(asm, joint)`.
pub fn joint_waits(asm: &Value, j: &Value) -> bool {
    let end = |k: &str| j.get(k).map(|e| jv::s(e, "inst").to_string()).is_some_and(|id| is_unloaded(asm, &id));
    end("a") || end("b")
}

/// `waitingJoints(asm)`.
pub fn waiting_joints(asm: &Value) -> usize {
    jv::arr(asm.get("joints")).iter().filter(|j| joint_waits(asm, j)).count()
}

/// `offerOpen(asm)`: a big file or any unloaded mark.
pub fn offer_open(asm: &Value) -> bool {
    jv::arr(asm.get("instances")).len() > COPIES_OFFER || unloaded_count(asm) > 0
}

/// `recordBox(asm, pid, build)`: keeps the box of a build on the part; false when the build has no usable bbox.
pub fn record_box(asm: &mut Value, pid: &str, build: &Value) -> bool {
    let b = build.get("stats").and_then(|s| s.get("bbox"));
    let (Some(min), Some(max)) =
        (b.and_then(|b| b.get("min")).and_then(Value::as_array), b.and_then(|b| b.get("max")).and_then(Value::as_array))
    else {
        return false;
    };
    let mut boxv: Vec<f64> = Vec::new();
    for a in [min, max] {
        for x in a {
            let Some(n) = jv::as_num(Some(x)).filter(|n| n.is_finite()) else { return false };
            boxv.push(n);
        }
    }
    if boxv.len() != 6 {
        return false;
    }
    let p = asm.get_mut("parts").and_then(|p| p.get_mut(pid));
    let Some(p) = p else { return false };
    jv::set(p, "box", jv::nums(&boxv));
    true
}

/// `readBox(raw)`: six finite numbers under 1e9 with min ≤ max, or none.
pub fn read_box(raw: Option<&Value>) -> Option<Vec<f64>> {
    let a = raw?.as_array()?;
    if a.len() != 6 {
        return None;
    }
    let mut out = Vec::with_capacity(6);
    for v in a {
        let n = jv::as_num(Some(v))?;
        if !n.is_finite() || n.abs() >= 1e9 {
            return None;
        }
        out.push(n);
    }
    if out[0] <= out[3] && out[1] <= out[4] && out[2] <= out[5] { Some(out) } else { None }
}

/// `worldBox(box, m)`: `[min, max]` of the box's corners moved by a matrix.
pub fn world_box(b: &[f64], m: &[f64]) -> [[f64; 3]; 2] {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for x in [b[0], b[3]] {
        for y in [b[1], b[4]] {
            for z in [b[2], b[5]] {
                let p = [
                    m[0] * x + m[4] * y + m[8] * z + m[12],
                    m[1] * x + m[5] * y + m[9] * z + m[13],
                    m[2] * x + m[6] * y + m[10] * z + m[14],
                ];
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
    }
    [lo, hi]
}

/// `boxOf(asm, id, world)`: the copy's box in the world, or none when its part never had a build (never a zero box).
pub fn box_of(asm: &Value, id: &str, world: Option<&HashMap<String, Vec<f64>>>) -> Option<Value> {
    let i = by_id(asm, id)?;
    let b = read_box(asm.get("parts").and_then(|p| p.get(jv::s(i, "part"))).and_then(|p| p.get("box")))?;
    let place: Vec<f64> = world
        .and_then(|w| w.get(id))
        .cloned()
        .or_else(|| i.get("place").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()))
        .unwrap_or_default();
    if place.len() != 16 {
        return None;
    }
    let [lo, hi] = world_box(&b, &place);
    Some(jv::obj(vec![("name", jv::s(i, "name").into()), ("min", jv::nums(&lo)), ("max", jv::nums(&hi))]))
}

/// `unloadSaving(report, asm)`: what unloading the heaviest still-loaded parts would save.
pub fn unload_saving(report: &Value, asm: &Value) -> Value {
    let rows: Vec<&Value> =
        jv::arr(report.get("rows")).iter().filter(|r| jv::truthy(r.get("heavy")) && !skips_part(asm, jv::s(r, "id"))).collect();
    let sum = |k: &str| -> f64 { rows.iter().map(|r| jv::as_num(r.get(k)).unwrap_or(0.0)).sum() };
    jv::obj(vec![
        ("parts", jv::strs(&rows.iter().map(|r| jv::s(r, "id").to_string()).collect::<Vec<_>>())),
        ("ms", jv::num(sum("buildMs"))),
        ("tris", jv::num(sum("trisAll"))),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unload_load_and_boxes_like_the_js() {
        let mut asm = json!({
            "parts": {"p1": {"name": "a", "part": {}, "box": [0,0,0,10,20,30]}, "p2": {"name": "b", "part": {}}},
            "instances": [
                {"id":"i1","part":"p1","name":"a","place":[1,0,0,0,0,1,0,0,0,0,1,0,5,0,0,1]},
                {"id":"i2","part":"p1","name":"a","place":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]},
                {"id":"i3","part":"p2","name":"b","place":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]}
            ],
            "joints": [{"id":"j1","a":{"inst":"i1"},"b":{"inst":"i2"}}]
        });
        assert_eq!(unload(&mut asm, &["i1".to_string(), "i3".to_string()], None), 2);
        assert!(is_unloaded(&asm, "i1") && is_unloaded(&asm, "i3") && !is_unloaded(&asm, "i2"));
        assert_eq!(unloaded_count(&asm), 2);
        assert!(!skips_part(&asm, "p1") && skips_part(&asm, "p2"));
        assert!(joint_waits(&asm, jv::arr(asm.get("joints")).first().unwrap_or(&Value::Null)) && waiting_joints(&asm) == 1);
        assert!(offer_open(&asm));
        assert_eq!(unload(&mut asm, &["i1".into(), "i2".into(), "i3".into()], None), 1);
        assert!(skips_part(&asm, "p1"));
        assert_eq!(load_all(&mut asm), 3);
        assert!(!offer_open(&asm));
        // box: world -> [min,max] of the corners; a missing box gives none, never zeros
        assert_eq!(read_box(Some(&json!([0, 0, 0, 10, 20, 30]))), Some(vec![0.0, 0.0, 0.0, 10.0, 20.0, 30.0]));
        assert_eq!(read_box(Some(&json!([1, 0, 0, 0, 0, 0]))), None);
        let b = box_of(&asm, "i1", None).unwrap_or(Value::Null);
        assert_eq!(b, json!({"name":"a","min":[5.0,0.0,0.0],"max":[15.0,20.0,30.0]}));
        assert!(box_of(&asm, "i3", None).is_none());
        assert!(record_box(&mut asm, "p2", &json!({"stats":{"bbox":{"min":[0,0,0],"max":[1,2,3]}}})));
        assert_eq!(asm.get("parts").and_then(|p| p.get("p2")).and_then(|p| p.get("box")), Some(&json!([0.0, 0.0, 0.0, 1.0, 2.0, 3.0])));
        assert!(!record_box(&mut asm, "p2", &json!({"stats":{}})));
        let save = unload_saving(
            &json!({"rows":[{"id":"p1","heavy":true,"buildMs":3,"trisAll":10},{"id":"p2","heavy":true,"buildMs":2,"trisAll":5},{"id":"p3","heavy":false,"buildMs":9,"trisAll":9}]}),
            &asm,
        );
        assert_eq!(save, json!({"parts":["p1","p2"],"ms":5.0,"tris":15.0}));
    }
}
