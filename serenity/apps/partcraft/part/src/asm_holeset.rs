//! asm-holeset-read.js — the light half of hole sets (0.14 MW.232): placing the screws, dropping and reading them.
//! `asm.holeSets` records are marked on their fastener instances (`hs`); the finding of the holes and the stacks is
//! `asm-holeset.js`. A file with a hole set is assembly file version 12, with a repeated part version 16.

use crate::js;
use crate::jv;
use crate::vec::{self as v, M4};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const MAX_HOLESETS: usize = 200;
pub const MAX_HOLES: usize = 500;

fn is_num(v: Option<&Value>) -> bool {
    jv::as_num(v).is_some_and(|x| x.is_finite() && x.abs() < 1e9)
}

fn nums(v: Option<&Value>, n: usize) -> bool {
    v.and_then(Value::as_array).is_some_and(|a| a.len() == n && a.iter().all(|x| is_num(Some(x))))
}

/// `word(v, n)`: a string without control characters, cut to `n` UTF-16 units, else "".
pub fn word(v: Option<&Value>, n: usize) -> String {
    match v {
        Some(Value::String(s)) => {
            let t: String = s.chars().filter(|c| !((*c as u32) < 0x20 || *c as u32 == 0x7f)).collect();
            js::slice16(&t, n)
        }
        _ => String::new(),
    }
}

fn treal(v: Option<&Value>) -> Option<f64> {
    jv::as_num(v).filter(|x| x.is_finite() && x.abs() < 1e9)
}

/// `readOpts(o)`: the fastening choices, cleaned.
pub fn read_opts(o: Option<&Value>) -> Value {
    let o = o.filter(|v| v.is_object() || v.is_array());
    let g = |k: &str| o.and_then(|x| x.get(k));
    let series = if g("series").and_then(Value::as_str) == Some("inch") { "inch" } else { "metric" };
    let w = |k: &str, n: usize| {
        let s = word(g(k), n);
        if s.is_empty() { Value::Null } else { Value::String(s) }
    };
    let length = match treal(g("length")) {
        Some(x) if x > 0.0 => jv::num(x),
        _ => Value::Null,
    };
    let head_washer = !matches!(g("headWasher"), Some(Value::Bool(false)));
    let nut_washer = !matches!(g("nutWasher"), Some(Value::Bool(false)));
    let past = treal(g("past")).map(jv::num).unwrap_or_else(|| jv::num(2.0));
    let engage = treal(g("engage")).map(jv::num).unwrap_or_else(|| jv::num(1.0));
    let thread = matches!(g("thread"), Some(Value::Bool(true)));
    let clearance = treal(g("clearance")).map(jv::num).unwrap_or_else(|| jv::num(0.2));
    jv::obj(vec![
        ("series", series.into()),
        ("screw", w("screw", 40)),
        ("size", w("size", 40)),
        ("length", length),
        ("headWasher", head_washer.into()),
        ("nutWasher", nut_washer.into()),
        ("past", past),
        ("engage", engage),
        ("thread", thread.into()),
        ("clearance", clearance),
    ])
}

/// `holeSetOf(asm, instId)`: the set one of whose items holds the instance.
pub fn hole_set_of(asm: &Value, inst_id: &str) -> Option<Value> {
    jv::arr(asm.get("holeSets"))
        .iter()
        .find(|s| jv::arr(s.get("items")).iter().any(|i| jv::arr(i.get("insts")).iter().any(|x| x.as_str() == Some(inst_id))))
        .cloned()
}

fn forget_at(asm: &mut Value, si: usize) {
    let Some(sets) = asm.get_mut("holeSets").and_then(Value::as_array_mut) else { return };
    if si >= sets.len() {
        return;
    }
    let removed = sets.remove(si);
    let sid = removed.get("id").cloned().unwrap_or(Value::Null);
    if sets.is_empty() {
        jv::del(asm, "holeSets");
    }
    if let Some(ins) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        for i in ins.iter_mut() {
            if i.get("hs").is_some_and(|h| *h == sid) {
                jv::del(i, "hs");
            }
        }
    }
}

/// `forgetHoleSet(asm, set)`: the record goes and its parts are plain again.
pub fn forget_hole_set(asm: &mut Value, set: &Value) {
    let Some(si) = jv::arr(asm.get("holeSets")).iter().position(|s| s == set) else { return };
    forget_at(asm, si);
}

/// `holeSetDrop(asm, instId)`: the part with the holes takes its screws with it; a screw removed alone leaves the set.
/// Returns the instance ids to remove too (the JS caller recurses `removeInstance` on them).
pub fn hole_set_drop(asm: &mut Value, inst_id: &str) -> Vec<String> {
    let sets: Vec<Value> = jv::arr(asm.get("holeSets")).to_vec();
    let mut out: Vec<String> = Vec::new();
    let mut removed_ids: Vec<Value> = Vec::new();
    let mut removed_idx: Vec<usize> = Vec::new();
    for (si, s) in sets.iter().enumerate() {
        let host = s.get("inst").and_then(Value::as_str) == Some(inst_id);
        let source = s.get("repeat").and_then(|r| r.get("source")).and_then(Value::as_str) == Some(inst_id);
        if host || source {
            for item in jv::arr(s.get("items")) {
                for id in jv::arr(item.get("insts")) {
                    if let Some(id) = id.as_str() {
                        out.push(id.to_string());
                    }
                }
            }
            removed_ids.push(s.get("id").cloned().unwrap_or(Value::Null));
            removed_idx.push(si);
            continue;
        }
        // an item that names the instance: drop it from the item (the item's signature no longer holds)
        if let Some(set) = asm.get_mut("holeSets").and_then(Value::as_array_mut).and_then(|a| a.get_mut(si))
            && let Some(items) = set.get_mut("items").and_then(Value::as_array_mut)
        {
            for item in items.iter_mut() {
                let k = item.get("insts").and_then(Value::as_array).and_then(|a| a.iter().position(|x| x.as_str() == Some(inst_id)));
                if let Some(k) = k {
                    if let Some(a) = item.get_mut("insts").and_then(Value::as_array_mut) {
                        a.remove(k);
                    }
                    if let Some(a) = item.get_mut("rel").and_then(Value::as_array_mut) {
                        if k < a.len() {
                            a.remove(k);
                        }
                    }
                    jv::set(item, "sig", "".into());
                }
            }
        }
    }
    if !removed_idx.is_empty() {
        let keep: Vec<Value> = sets.iter().enumerate().filter(|(si, _)| !removed_idx.contains(si)).map(|(_, s)| s.clone()).collect();
        if keep.is_empty() {
            jv::del(asm, "holeSets");
        } else {
            jv::set(asm, "holeSets", Value::Array(keep));
        }
        if let Some(ins) = asm.get_mut("instances").and_then(Value::as_array_mut) {
            for i in ins.iter_mut() {
                if let Some(h) = i.get("hs")
                    && removed_ids.contains(h)
                {
                    jv::del(i, "hs");
                }
            }
        }
    }
    out
}

/// `readHoleSets(raw, asm, take, notes)`: the clean list for an untrusted file, marking its parts (`hs`). A set that
/// cannot be read is left out (its parts are plain); the count of left-out records is returned beside the list.
pub fn read_hole_sets<F>(raw: Option<&Value>, asm: &mut Value, take: &mut F) -> (Vec<Value>, usize)
where
    F: FnMut(Option<&Value>, char) -> Result<String, String>,
{
    let Some(raw) = raw.and_then(Value::as_array) else { return (Vec::new(), 0) };
    let index: HashMap<String, usize> = jv::arr(asm.get("instances"))
        .iter()
        .enumerate()
        .filter_map(|(k, i)| i.get("id").and_then(Value::as_str).map(|s| (s.to_string(), k)))
        .collect();
    let mut used: HashSet<String> = HashSet::new();
    let mut out: Vec<Value> = Vec::new();
    let mut dropped = 0usize;
    for r in raw.iter().take(MAX_HOLESETS) {
        let mut mine: Vec<String> = Vec::new();
        let mut marks: Vec<usize> = Vec::new();
        let step: Result<Value, String> = (|| {
            fn field<'a>(x: Option<&'a Value>, k: &str) -> Option<&'a Value> {
                x.and_then(|o| o.get(k))
            }
            let host_id = field(Some(r), "inst").and_then(Value::as_str);
            let host_ix = host_id.and_then(|id| index.get(id).copied());
            let seed = field(Some(r), "seed").filter(|s| jv::truthy(Some(s)));
            let holes = field(Some(r), "holes").and_then(Value::as_str);
            let items_raw = field(Some(r), "items").and_then(Value::as_array);
            if host_ix.is_none()
                || !seed.is_some_and(|s| !s.is_null())
                || !nums(field(seed, "at"), 3)
                || !nums(field(seed, "n"), 3)
                || !matches!(holes, Some("pattern") | Some("face"))
                || !items_raw.is_some_and(|a| a.len() <= MAX_HOLES)
            {
                return Err("bad".into());
            }
            let seed = seed.cloned().unwrap_or(Value::Null);
            let mut items: Vec<Value> = Vec::new();
            for i in items_raw.unwrap_or(&Vec::new()) {
                let ii = i.get("insts").and_then(Value::as_array);
                let rr = i.get("rel").and_then(Value::as_array);
                let (ii, rr) = match (ii, rr) {
                    (Some(a), Some(b)) if a.len() == b.len() && a.len() <= 8 && b.iter().all(|m| nums(Some(m), 16)) => (a, b),
                    _ => return Err("bad".into()),
                };
                for idv in ii {
                    let Some(id) = idv.as_str() else { return Err("bad".into()) };
                    let Some(ix) = index.get(id).copied() else { return Err("bad".into()) };
                    let live = jv::arr(asm.get("instances")).get(ix).cloned().unwrap_or(Value::Null);
                    let x = &live;
                    if host_id == Some(id)
                        || jv::truthy(x.get("pat"))
                        || jv::truthy(x.get("mir"))
                        || used.contains(id)
                        || mine.iter().any(|m| m == id)
                    {
                        return Err("bad".into());
                    }
                    mine.push(id.to_string());
                    marks.push(ix);
                }
                let rel: Vec<Value> = rr.iter().map(|m| Value::Array(jv::arr(Some(m)).to_vec())).collect();
                items.push(jv::obj(vec![
                    ("key", word(i.get("key"), 200).into()),
                    ("sig", word(i.get("sig"), 600).into()),
                    ("insts", Value::Array(ii.clone())),
                    ("rel", Value::Array(rel)),
                ]));
            }
            let id = take(field(Some(r), "id"), 'h')?;
            let name = {
                let w = word(field(Some(r), "name"), 60);
                if w.is_empty() { id.clone() } else { w }
            };
            let n_raw: Vec<f64> = jv::arr(field(Some(&seed), "n")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(0.0)).collect();
            let nv = v::norm([
                n_raw.first().copied().unwrap_or(0.0),
                n_raw.get(1).copied().unwrap_or(0.0),
                n_raw.get(2).copied().unwrap_or(0.0),
            ]);
            let off: Vec<Value> = field(Some(r), "off")
                .and_then(Value::as_array)
                .map(|a| a.iter().take(MAX_HOLES).map(|k| word(Some(k), 200)).filter(|s| !s.is_empty()).map(Value::String).collect())
                .unwrap_or_default();
            let mut set = jv::obj(vec![
                ("id", id.as_str().into()),
                ("name", name.as_str().into()),
                ("inst", host_id.unwrap_or("").into()),
                (
                    "seed",
                    jv::obj(vec![
                        ("key", word(seed.get("key"), 200).into()),
                        ("at", Value::Array(jv::arr(seed.get("at")).to_vec())),
                        ("n", jv::nums(&nv)),
                    ]),
                ),
                ("holes", holes.unwrap_or("").into()),
                ("off", Value::Array(off)),
                ("opts", read_opts(field(Some(r), "opts"))),
                ("items", Value::Array(items)),
            ]);
            if let Some(rep) = r.get("repeat") {
                let src = if rep.is_object() || rep.is_array() {
                    rep.get("source").and_then(Value::as_str).and_then(|id| index.get(id).map(|ix| (id, *ix)))
                } else {
                    None
                };
                let ok = match src {
                    Some((sid, _)) => {
                        let sx = jv::arr(asm.get("instances")).get(index.get(sid).copied().unwrap_or(0)).cloned().unwrap_or(Value::Null);
                        let sx = &sx;
                        sid != host_id.unwrap_or("")
                            && !mine.iter().any(|m| m == sid)
                            && !jv::truthy(sx.get("pat"))
                            && !jv::truthy(sx.get("mir"))
                            && !jv::truthy(sx.get("hs"))
                            && jv::arr(set.get("items")).iter().all(|i| jv::arr(i.get("insts")).len() == 1)
                    }
                    None => false,
                };
                if !ok {
                    return Err("bad".into());
                }
                if let Some((sid, _)) = src {
                    jv::set(&mut set, "repeat", jv::obj(vec![("source", sid.into())]));
                }
            }
            Ok(set)
        })();
        match step {
            Ok(set) => {
                let sid = jv::s(&set, "id").to_string();
                for m in &mine {
                    used.insert(m.clone());
                }
                if let Some(ins) = asm.get_mut("instances").and_then(Value::as_array_mut) {
                    for ix in &marks {
                        if let Some(inst) = ins.get_mut(*ix) {
                            jv::set(inst, "hs", sid.as_str().into());
                        }
                    }
                }
                out.push(set);
            }
            Err(_) => dropped = dropped.saturating_add(1),
        }
    }
    (out, dropped)
}

fn wget(world: &[(String, M4)], id: &str) -> Option<M4> {
    world.iter().find(|(k, _)| k == id).map(|(_, m)| *m)
}

fn wset(world: &mut Vec<(String, M4)>, id: &str, m: M4) {
    if let Some((_, old)) = world.iter_mut().find(|(k, _)| k == id) {
        *old = m;
    } else {
        world.push((id.to_string(), m));
    }
}

fn m4(v: Option<&Value>) -> M4 {
    let mut out = [0.0f64; 16];
    let a = v.and_then(Value::as_array);
    for (i, x) in out.iter_mut().enumerate() {
        *x = a.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(if i % 5 == 0 { 1.0 } else { 0.0 });
    }
    out
}

fn run_sets(asm: &Value, world: &mut Vec<(String, M4)>) -> Vec<(usize, String, M4)> {
    let mut changed: Vec<(usize, String, M4)> = Vec::new();
    let insts = jv::arr(asm.get("instances"));
    let sets = jv::arr(asm.get("holeSets"));
    if sets.is_empty() {
        return changed;
    }
    let index: HashMap<&str, usize> =
        insts.iter().enumerate().filter_map(|(k, i)| i.get("id").and_then(Value::as_str).map(|s| (s, k))).collect();
    for s in sets {
        let Some(onix) = s.get("inst").and_then(Value::as_str).and_then(|id| index.get(id).copied()) else { continue };
        let on = &insts[onix];
        let onid = js::str_of(on.get("id"));
        let wcur = wget(world, &onid).unwrap_or_else(|| m4(on.get("place")));
        for item in jv::arr(s.get("items")) {
            for (k, idv) in jv::arr(item.get("insts")).iter().enumerate() {
                let Some(id) = idv.as_str() else { continue };
                let Some(ix) = index.get(id).copied() else { continue };
                let rel = match jv::arr(item.get("rel")).get(k) {
                    Some(Value::Array(a)) => m4(Some(&Value::Array(a.clone()))),
                    _ => continue,
                };
                let w = v::mat_mul(&wcur, &rel);
                wset(world, id, w);
                changed.push((ix, id.to_string(), w));
            }
        }
    }
    changed
}

/// `placeHoleSets(asm, world)`: each item follows the part with the holes (world map and the instance's place).
pub fn place_hole_sets(asm: &mut Value, world: &mut Vec<(String, M4)>) {
    let ups = run_sets(asm, world);
    if let Some(ins) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        for (ix, _, w) in ups {
            if let Some(inst) = ins.get_mut(ix) {
                jv::set(inst, "place", jv::nums(&w));
            }
        }
    }
}

/// `placeHoleSets` without writing the instances' stored places (the assembly's placement step).
pub fn place_hole_sets_world(asm: &Value, world: &mut Vec<(String, M4)>) {
    let _ = run_sets(asm, world);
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

    fn ident() -> Value {
        json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1])
    }
    fn tr(x: f64, y: f64, z: f64) -> Value {
        json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1])
    }

    fn fixture() -> Value {
        let mut insts = Vec::new();
        for n in 1..=9 {
            insts.push(json!({"id": format!("i{n}"), "part": "p1", "name": format!("P{n}"), "place": tr((n * 10) as f64, 0.0, 0.0)}));
        }
        insts[3]["pat"] = json!("a1");
        insts[4]["mir"] = json!("m1");
        json!({"parts": {"p1": {"name": "P", "part": {}}}, "instances": insts, "joints": []})
    }

    fn raw() -> Value {
        json!([
          {
            "id": "h1", "name": "Screws", "inst": "i1", "seed": {"key": "f1.hole", "at": [1, 2, 3], "n": [0, 0, 2]}, "holes": "pattern", "off": ["a", "", 5, "b"],
            "opts": {"series": "inch", "screw": " M3\u{0001} ", "size": "", "length": 10, "headWasher": false, "nutWasher": true, "past": 0, "engage": 2, "thread": true, "clearance": 0.3},
            "items": [{"key": "k1", "sig": "s1", "insts": ["i2"], "rel": [tr(1.0, 2.0, 3.0)]}, {"key": "k2", "sig": "s2", "insts": ["i3", "i6"], "rel": [tr(0.0, 1.0, 0.0), ident()]}]
          },
          {
            "id": "h2", "name": "", "inst": "i7", "seed": {"key": "", "at": [0, 0, 0], "n": [1, 0, 0]}, "holes": "face", "off": [],
            "opts": {"series": "metric", "past": -1, "engage": 0, "clearance": 0.5, "length": -2},
            "items": [{"key": "r", "sig": "repeat", "insts": ["i8"], "rel": [ident()]}], "repeat": {"source": "i9"}
          },
          {"id": "h3", "name": "Bad", "inst": "i99", "seed": {"key": "k", "at": [0, 0, 0], "n": [0, 1, 0]}, "holes": "face", "items": []},
          {"id": "h4", "name": "Bad", "inst": "i1", "seed": {"key": "k", "at": [0, 0, 0], "n": [0, 1, 0]}, "holes": "face", "items": [{"key": "k", "sig": "s", "insts": ["i2"], "rel": [ident()]}]},
          {"id": "x5", "name": "Bad", "inst": "i1", "seed": {"key": "k", "at": [0, 0, 0], "n": [0, 1, 0]}, "holes": "face", "items": []},
          {"id": "h6", "name": "Bad", "inst": "i1", "seed": {"key": "k", "at": [0, 0, 0], "n": [0, 1, 0]}, "holes": "face", "items": []},
          {"id": "h7", "name": "Bad", "inst": "i1", "seed": {"key": "k", "at": [0, 0, 0], "n": [0, 1, 0]}, "holes": "face", "items": [{"key": "k", "sig": "s", "insts": ["i6"], "rel": [ident()]}], "repeat": {"source": "i4"}},
          {"id": "h8", "name": "Bad", "inst": "i1", "seed": {"key": "k", "at": [0, 0, 0], "n": [0, 1, 0]}, "holes": "face", "items": [{"key": "k", "sig": "s", "insts": ["i2", "i3"], "rel": [ident(), ident()]}], "repeat": {"source": "i6"}}
        ])
    }

    #[test]
    fn holeset_reads_like_the_js() {
        // the hashes of `node tests/asm_holeset_oracle.mjs <js-apps>/partcraft/app/asm-holeset-read.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, s: &str, want: &str| {
            let got = fnv(s);
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let mut asm = fixture();
        let raw = raw();
        let mut take = |v: Option<&Value>, _p: char| -> Result<String, String> {
            match v.and_then(Value::as_str) {
                Some(s) if crate::re::prefixed_id(s, 'h') => Ok(s.to_string()),
                _ => Err("bad id".into()),
            }
        };
        let (sets, dropped) = read_hole_sets(Some(&raw), &mut asm, &mut take);
        check("sets", &jv::stringify(&Value::Array(sets.clone())), "c71cb98f882a6f5c");
        check("notes", &jv::stringify(&json!({"dropped": dropped})), "2cfe1c4738ab0a40");
        let marks: Vec<Value> = jv::arr(asm.get("instances")).iter().map(|i| i.get("hs").cloned().unwrap_or(Value::Null)).collect();
        check("marks", &jv::stringify(&Value::Array(marks)), "bcb164e4c872f47d");
        let opts = json!([
            read_opts(None),
            read_opts(Some(&json!("x"))),
            read_opts(Some(&json!({}))),
            read_opts(raw.get(0).and_then(|r| r.get("opts"))),
            read_opts(raw.get(1).and_then(|r| r.get("opts"))),
            read_opts(Some(&json!({"headWasher": 0, "nutWasher": null, "thread": 1, "screw": "M4", "size": "M4x10", "length": 0})))
        ]);
        check("opts", &jv::stringify(&opts), "683af4319000e2eb");
        if !sets.is_empty() {
            jv::set(&mut asm, "holeSets", Value::Array(sets.clone()));
        }
        let of = json!([
            hole_set_of(&asm, "i2").and_then(|s| s.get("id").cloned()).unwrap_or(Value::Null),
            hole_set_of(&asm, "i9").and_then(|s| s.get("id").cloned()).unwrap_or(Value::Null),
            hole_set_of(&asm, "i8").and_then(|s| s.get("id").cloned()).unwrap_or(Value::Null)
        ]);
        check("of", &jv::stringify(&of), "d275e2c6ce00cf89");

        // placeHoleSets
        let mut world: Vec<(String, M4)> =
            jv::arr(asm.get("instances")).iter().map(|i| (js::str_of(i.get("id")), m4(i.get("place")))).collect();
        place_hole_sets(&mut asm, &mut world);
        let wm = Value::Array(world.iter().map(|(k, m)| Value::Array(vec![k.as_str().into(), jv::nums(m)])).collect());
        let places: Vec<Value> = jv::arr(asm.get("instances")).iter().map(|i| i.get("place").cloned().unwrap_or(Value::Null)).collect();
        check("placed", &jv::stringify(&json!({"world": wm, "places": places})), "7301d78581b3ab8b");

        // drop_item: a screw removed alone leaves the set
        let mut a2 = asm.clone();
        let d1: Vec<Value> = hole_set_drop(&mut a2, "i3").into_iter().map(Value::String).collect();
        let marks2: Vec<Value> = jv::arr(a2.get("instances")).iter().map(|i| i.get("hs").cloned().unwrap_or(Value::Null)).collect();
        check(
            "drop_item",
            &jv::stringify(&json!({"out": d1, "sets": a2.get("holeSets").cloned().unwrap_or(Value::Null), "marks": marks2})),
            "69a3057d05748449",
        );
        // drop_host: the part with the holes takes its screws with it
        let mut a3 = asm.clone();
        let d2: Vec<Value> = hole_set_drop(&mut a3, "i1").into_iter().map(Value::String).collect();
        let marks3: Vec<Value> = jv::arr(a3.get("instances")).iter().map(|i| i.get("hs").cloned().unwrap_or(Value::Null)).collect();
        check(
            "drop_host",
            &jv::stringify(&json!({"out": d2, "sets": a3.get("holeSets").cloned().unwrap_or(Value::Null), "marks": marks3})),
            "a88cee2c6ccb66c6",
        );
        // drop_repeat_source: a repeated part's source takes its copies too
        let mut a4 = asm.clone();
        let d3: Vec<Value> = hole_set_drop(&mut a4, "i9").into_iter().map(Value::String).collect();
        let marks4: Vec<Value> = jv::arr(a4.get("instances")).iter().map(|i| i.get("hs").cloned().unwrap_or(Value::Null)).collect();
        let rep = a4.get("holeSets").and_then(|h| h.get(0)).and_then(|s| s.get("repeat")).cloned().unwrap_or(Value::Null);
        check(
            "drop_repeat_source",
            &jv::stringify(&json!({"out": d3, "sets": a4.get("holeSets").cloned().unwrap_or(Value::Null), "marks": marks4, "repeat": rep})),
            "794b5c075ef539c5",
        );
        // forget: one set forgotten, its parts plain
        let mut a5 = asm.clone();
        let first = a5.get("holeSets").and_then(|h| h.get(0)).cloned().unwrap_or(Value::Null);
        forget_hole_set(&mut a5, &first);
        let marks5: Vec<Value> = jv::arr(a5.get("instances")).iter().map(|i| i.get("hs").cloned().unwrap_or(Value::Null)).collect();
        check(
            "forget",
            &jv::stringify(&json!({"sets": a5.get("holeSets").cloned().unwrap_or(Value::Null), "marks": marks5})),
            "b2451124e09e46bc",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn hole_sets_read_from_an_assembly_file() {
        let pt = crate::part::new_part("Plate");
        let mut a = crate::asm::new_assembly("A");
        let i1 = crate::asm::insert_part(&mut a, Some(&pt), None, None).expect("inserted");
        let pid = js::str_of(i1.get("part"));
        let i2 = crate::asm::insert_part(&mut a, None, None, Some(&pid)).expect("second");
        let ident = jv::nums(&v::translation([0.0, 0.0, 0.0]));
        jv::set(
            &mut a,
            "holeSets",
            json!([{
              "id": "h1", "name": "M3 screws", "inst": js::str_of(i1.get("id")), "seed": {"key": "f1.hole", "at": [0, 0, 10], "n": [0, 0, 1]}, "holes": "pattern",
              "items": [{"key": "k", "sig": "s", "insts": [js::str_of(i2.get("id"))], "rel": [ident]}]
            }]),
        );
        let back = crate::asm::read_assembly(&Value::String(crate::asm::to_json(&a))).expect("reads back");
        assert_eq!(jv::arr(back.get("holeSets")).len(), 1);
        let hs = back.get("instances").and_then(|i| i.get(1)).and_then(|i| i.get("hs")).and_then(Value::as_str);
        assert_eq!(hs, Some("h1"));
        assert_eq!(crate::asm::file_version(&back), 12.0);
        // the host leaving takes its screw with it (removeInstance recursion)
        let mut a2 = back.clone();
        let host = js::str_of(a2.get("instances").and_then(|i| i.get(0)).and_then(|i| i.get("id")));
        crate::asm::remove_instance(&mut a2, &host);
        assert!(jv::arr(a2.get("instances")).is_empty());
        assert!(a2.get("holeSets").is_none());
    }
}
