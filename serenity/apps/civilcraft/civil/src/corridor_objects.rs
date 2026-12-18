//! corridor-objects.js — corridors as objects of their own, and alignments referenced from another project file (0.13 FX.780):
//! `alignment.corridor` is the alignment's first corridor (its id is the alignment's id), `alignment.corridors` holds the
//! others; each corridor has a name, the alignment it follows, a start / end station, a switch and its place in Merge and
//! clip. Across files an alignment `ref` marks a copy from another project (read-only geometry, reload from the source);
//! `ref.corridor` also brings the corridors and the templates they name, `ref.ground` brings the source's ground.
//!
//! Every function works on the project's state JSON (the object `Project::state`) and takes the id callback for the new
//! objects; the project model's own corridor building / grading is unchanged (a reader that does not know the keys
//! ignores them).

#![allow(
    clippy::too_many_lines,
    clippy::indexing_slicing,
    clippy::map_unwrap_or,
    clippy::collapsible_if,
    clippy::similar_names,
    clippy::too_many_arguments
)]

use serde_json::{Value, json};

pub const GEOM_KEYS: [&str; 8] = ["start", "pis", "pvis", "minR", "design", "roadStd", "rail", "profName"];
pub const CORR_KEYS: [&str; 2] = ["corridor", "corridors"];
pub const MAX_CORRIDORS: usize = 20;

fn fin(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}
fn val_fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}
fn s_of(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or("").to_string()
}
fn alignments(state: &Value) -> Vec<Value> {
    state.get("alignments").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn alignments_mut(state: &mut Value) -> Option<&mut Vec<Value>> {
    state.get_mut("alignments").and_then(Value::as_array_mut)
}

/// A found corridor: alignment index, whether it is the alignment's own (main), its index in `corridors`, and its key.
struct Found {
    a: usize,
    main: bool,
    i: usize,
}
fn find(state: &Value, key: &str) -> Option<Found> {
    for (a, al) in alignments(state).iter().enumerate() {
        if al.get("corridor").is_some_and(Value::is_object) && al.get("id").and_then(Value::as_str) == Some(key) {
            return Some(Found { a, main: true, i: 0 });
        }
        if let Some(cs) = al.get("corridors").and_then(Value::as_array) {
            for (i, c) in cs.iter().enumerate() {
                if c.get("id").and_then(Value::as_str) == Some(key) {
                    return Some(Found { a, main: false, i });
                }
            }
        }
    }
    None
}

/// `corridorObjects(state)` → every corridor as an object, alignment by alignment.
pub fn corridor_objects(state: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for a in alignments(state) {
        let aid = s_of(a.get("id"));
        let aname = s_of(a.get("name"));
        let aref = a.get("ref").cloned().unwrap_or(Value::Null);
        if let Some(c) = a.get("corridor").filter(|c| c.is_object()) {
            let n = s_of(c.get("name"));
            out.push(json!({ "key": aid, "alignment": aid, "alignmentName": aname, "name": if n.is_empty() { aname.clone() } else { n }, "main": true,
                "on": c.get("on").and_then(Value::as_bool).unwrap_or(false), "from": c.get("from").cloned().unwrap_or(Value::Null), "to": c.get("to").cloned().unwrap_or(Value::Null), "c": c.clone(), "ref": aref.clone() }));
        }
        if let Some(cs) = a.get("corridors").and_then(Value::as_array) {
            for c in cs {
                out.push(json!({ "key": c.get("id").cloned().unwrap_or(Value::Null), "alignment": aid, "alignmentName": aname, "name": s_of(c.get("name")), "main": false,
                    "on": c.get("on").and_then(Value::as_bool).unwrap_or(false), "from": c.get("from").cloned().unwrap_or(Value::Null), "to": c.get("to").cloned().unwrap_or(Value::Null), "c": c.clone(), "ref": aref.clone() }));
            }
        }
    }
    out
}

fn next_num(next_id: &dyn Fn(&str) -> String) -> String {
    let id = next_id("cr");
    let digits: String = id.chars().skip_while(|c| !c.is_ascii_digit()).collect();
    digits
}

/// `addCorridor(state, aid, nextId, opts)` → the new corridor's key.
pub fn add_corridor(state: &mut Value, aid: &str, next_id: &dyn Fn(&str) -> String, opts: &Value) -> Option<String> {
    let a_idx = alignments(state).iter().position(|a| a.get("id").and_then(Value::as_str) == Some(aid))?;
    let a = alignments(state).get(a_idx).cloned().unwrap_or(Value::Null);
    let main = a.get("corridor").filter(|c| c.is_object()).cloned();
    let more = a.get("corridors").and_then(Value::as_array).cloned().unwrap_or_default();
    if main.is_none() && more.is_empty() && !opts.get("assembly").is_some_and(Value::is_object) {
        return None;
    }
    let all: Vec<Value> = main.iter().cloned().chain(more.iter().cloned()).collect();
    if all.len() >= MAX_CORRIDORS {
        return None;
    }
    let end = val_fin(opts.get("end"));
    let mut from = val_fin(opts.get("from"));
    let mut to = val_fin(opts.get("to"));
    if from.is_none() {
        let last = all.iter().filter_map(|y| val_fin(y.get("to"))).fold(f64::NEG_INFINITY, f64::max);
        from = if last.is_finite() && (end.is_none() || last < end.unwrap_or(f64::INFINITY)) {
            Some(last)
        } else {
            Some(val_fin(a.get("start")).unwrap_or(0.0))
        };
    }
    if to.is_none() && end.is_some() {
        to = end;
    }
    let base = main.clone().or_else(|| opts.get("assembly").filter(|v| v.is_object()).cloned()).unwrap_or_else(|| json!({}));
    let regions = base.get("regions").and_then(Value::as_array).and_then(|r| r.last()).cloned().map(|r| {
        let mut r = r;
        if let Some(o) = r.as_object_mut() {
            o.insert("from".into(), json!(from.unwrap_or(0.0)));
        }
        vec![r]
    });
    let mut c = serde_json::Map::new();
    c.insert("on".into(), json!(true));
    c.insert("lane".into(), base.get("lane").cloned().unwrap_or(json!(12)));
    c.insert("laneSlope".into(), base.get("laneSlope").cloned().unwrap_or(json!(0.02)));
    c.insert("shoulder".into(), base.get("shoulder").cloned().unwrap_or(json!(4)));
    c.insert("shoulderSlope".into(), base.get("shoulderSlope").cloned().unwrap_or(json!(0.04)));
    c.insert("cut".into(), base.get("cut").cloned().unwrap_or(json!(2)));
    c.insert("fill".into(), base.get("fill").cloned().unwrap_or(json!(3)));
    c.insert("step".into(), base.get("step").cloned().unwrap_or(json!(10)));
    c.insert("from".into(), json!(from.unwrap_or(0.0)));
    if let Some(t) = to.filter(|t| t > &from.unwrap_or(0.0)) {
        c.insert("to".into(), json!(t));
    }
    if let Some(r) = regions {
        c.insert("regions".into(), Value::Array(r));
    }
    c.insert("name".into(), json!(s_of(opts.get("name"))));
    let id = format!("cr{}", next_num(next_id));
    c.insert("id".into(), json!(id));
    // a corridor with no end that is followed by one that starts inside it is closed at the new start
    if let Some(main_c) = main.as_ref() {
        if val_fin(main_c.get("to")).is_none() && from.is_some_and(|f| f > val_fin(main_c.get("from")).unwrap_or(f64::NEG_INFINITY)) {
            if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(a_idx)) {
                if let Some(o) = al.get_mut("corridor").and_then(Value::as_object_mut) {
                    o.insert("to".into(), json!(from.unwrap_or(0.0)));
                }
            }
        }
    }
    if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(a_idx)) {
        if let Some(o) = al.as_object_mut() {
            let arr = o.entry("corridors".to_string()).or_insert_with(|| json!([]));
            if let Some(cs) = arr.as_array_mut() {
                cs.push(Value::Object(c));
            }
        }
    }
    Some(id)
}

fn drop_merge(state: &mut Value, key: &str) {
    let Some(m) = state.get_mut("merge").and_then(Value::as_object_mut) else { return };
    if let Some(order) = m.get_mut("order").and_then(Value::as_object_mut) {
        order.remove(key);
    }
    if let Some(clips) = m.get_mut("clips").and_then(Value::as_array_mut) {
        for c in clips {
            if let Some(o) = c.as_object_mut() {
                if let Some(t) = o.get_mut("targets").and_then(Value::as_array_mut) {
                    t.retain(|x| x.as_str() != Some(key));
                    if t.is_empty() {
                        o.insert("targets".into(), Value::Null);
                    }
                }
            }
        }
    }
}

/// `removeCorridor(state, key)`: the alignment stays; its place in Merge and clip goes with it.
pub fn remove_corridor(state: &mut Value, key: &str) -> bool {
    let Some(f) = find(state, key) else { return false };
    if f.main {
        if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(f.a)).and_then(Value::as_object_mut) {
            al.insert("corridor".into(), Value::Null);
        }
    } else {
        let mut empty = false;
        if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(f.a)).and_then(Value::as_object_mut) {
            if let Some(cs) = al.get_mut("corridors").and_then(Value::as_array_mut) {
                if f.i < cs.len() {
                    cs.remove(f.i);
                }
                empty = cs.is_empty();
            }
            if empty {
                al.remove("corridors");
            }
        }
    }
    drop_merge(state, key);
    true
}

/// `renameCorridor(state, key, name)`: the main corridor's empty name goes back to the alignment's name.
pub fn rename_corridor(state: &mut Value, key: &str, name: &str) -> bool {
    let Some(f) = find(state, key) else { return false };
    let n: String = name.trim().chars().take(80).collect();
    let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(f.a)) else { return false };
    if f.main {
        let aname = s_of(al.get("name"));
        if let Some(o) = al.get_mut("corridor").and_then(Value::as_object_mut) {
            if !n.is_empty() && n != aname {
                o.insert("name".into(), json!(n));
            } else {
                o.remove("name");
            }
        }
    } else if let Some(cs) = al.get_mut("corridors").and_then(Value::as_array_mut) {
        if let Some(c) = cs.get_mut(f.i).and_then(Value::as_object_mut) {
            c.insert("name".into(), json!(if n.is_empty() { "Corridor".to_string() } else { n }));
        }
    }
    true
}

/// `setCorridorOn(state, key, on)`.
pub fn set_corridor_on(state: &mut Value, key: &str, on: bool) -> bool {
    let Some(f) = find(state, key) else { return false };
    let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(f.a)) else { return false };
    let c =
        if f.main { al.get_mut("corridor") } else { al.get_mut("corridors").and_then(Value::as_array_mut).and_then(|cs| cs.get_mut(f.i)) };
    if let Some(o) = c.and_then(Value::as_object_mut) {
        o.insert("on".into(), json!(on));
    }
    true
}

/// `setCorridorRange(state, key, from, to)`: false for an empty or backwards range; a missing end removes the key.
pub fn set_corridor_range(state: &mut Value, key: &str, from: Option<f64>, to: Option<f64>) -> bool {
    let Some(f) = find(state, key) else { return false };
    let from = fin(from);
    let to = fin(to);
    if let (Some(a), Some(b)) = (from, to) {
        if b <= a {
            return false;
        }
    }
    let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(f.a)) else { return false };
    let c =
        if f.main { al.get_mut("corridor") } else { al.get_mut("corridors").and_then(Value::as_array_mut).and_then(|cs| cs.get_mut(f.i)) };
    let Some(o) = c.and_then(Value::as_object_mut) else { return false };
    match from {
        Some(x) => {
            o.insert("from".into(), json!(x));
        }
        None => {
            o.remove("from");
        }
    }
    match to {
        Some(x) => {
            o.insert("to".into(), json!(x));
        }
        None => {
            o.remove("to");
        }
    }
    true
}

/// `moveCorridor(state, key, aid, nextId)`: a corridor linked to another alignment; the main one gets a new id and its
/// place in Merge and clip moves with it.
pub fn move_corridor(state: &mut Value, key: &str, aid: &str, next_id: &dyn Fn(&str) -> String) -> Option<String> {
    let f = find(state, key)?;
    let to_idx = alignments(state).iter().position(|a| a.get("id").and_then(Value::as_str) == Some(aid))?;
    if to_idx == f.a {
        return None;
    }
    let to = alignments(state).get(to_idx).cloned().unwrap_or(Value::Null);
    let count =
        usize::from(to.get("corridor").is_some_and(Value::is_object)) + to.get("corridors").and_then(Value::as_array).map_or(0, Vec::len);
    if count >= MAX_CORRIDORS {
        return None;
    }
    if !f.main {
        let c = {
            let al = alignments(state).get(f.a).cloned().unwrap_or(Value::Null);
            al.get("corridors").and_then(Value::as_array).and_then(|cs| cs.get(f.i)).cloned()?
        };
        if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(f.a)).and_then(Value::as_object_mut) {
            if let Some(cs) = al.get_mut("corridors").and_then(Value::as_array_mut) {
                cs.remove(f.i);
                if cs.is_empty() {
                    al.remove("corridors");
                }
            }
        }
        if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(to_idx)).and_then(Value::as_object_mut) {
            let arr = al.entry("corridors".to_string()).or_insert_with(|| json!([]));
            if let Some(cs) = arr.as_array_mut() {
                cs.push(c);
            }
        }
        return Some(key.to_string());
    }
    // the alignment's own corridor: a corridor of the other with a new id
    let old = alignments(state).get(f.a).cloned().unwrap_or(Value::Null);
    let mut c = old.get("corridor").cloned()?;
    let aname = s_of(old.get("name"));
    if s_of(c.get("name")).is_empty() {
        if let Some(o) = c.as_object_mut() {
            o.insert("name".into(), json!(aname));
        }
    }
    let id = format!("cr{}", next_num(next_id));
    if let Some(o) = c.as_object_mut() {
        o.insert("id".into(), json!(id));
    }
    if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(f.a)).and_then(Value::as_object_mut) {
        al.insert("corridor".into(), Value::Null);
    }
    if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(to_idx)).and_then(Value::as_object_mut) {
        let arr = al.entry("corridors".to_string()).or_insert_with(|| json!([]));
        if let Some(cs) = arr.as_array_mut() {
            cs.push(c);
        }
    }
    if let Some(m) = state.get_mut("merge").and_then(Value::as_object_mut) {
        if let Some(order) = m.get_mut("order").and_then(Value::as_object_mut) {
            if let Some(v) = order.remove(key) {
                order.insert(id.clone(), v);
            }
        }
        if let Some(clips) = m.get_mut("clips").and_then(Value::as_array_mut) {
            for k in clips {
                if let Some(t) = k.get_mut("targets").and_then(Value::as_array_mut) {
                    for x in t {
                        if x.as_str() == Some(key) {
                            *x = json!(id);
                        }
                    }
                }
            }
        }
    }
    Some(id)
}

// ------------------------------------------------------------------------------------------------ alignments from another file
/// `keysOf(a)`: the geometry keys, and the corridors when they were brought along.
pub fn keys_of(a: Option<&Value>) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = GEOM_KEYS.to_vec();
    if a.and_then(|a| a.get("ref")).and_then(|r| r.get("corridor")).and_then(Value::as_bool).unwrap_or(false) {
        v.extend(CORR_KEYS.iter().copied());
    }
    v
}

/// `orderedGeometry(a)`: the source keys in order, absent keys as null.
pub fn ordered_geometry(a: &Value) -> String {
    let ks: Vec<Value> = keys_of(Some(a)).iter().map(|k| a.get(*k).cloned().unwrap_or(Value::Null)).collect();
    Value::Array(ks).to_string()
}

/// `refSnapshot(state)`: (alignment id → (signature, geometry json, keys)) of every referenced alignment.
pub fn ref_snapshot(state: &Value) -> Vec<(String, String, Value)> {
    let mut out = Vec::new();
    for a in alignments(state) {
        if a.get("ref").is_some_and(|r| !r.is_null()) {
            let ks = keys_of(Some(&a));
            let geom: Vec<Value> = ks.iter().filter_map(|k| a.get(*k).map(|v| json!([k, v]))).collect();
            out.push((s_of(a.get("id")), ordered_geometry(&a), Value::Array(geom)));
        }
    }
    out
}

/// `refRestore(state, snap)`: put back any referenced alignment whose geometry an edit changed; the names put back.
pub fn ref_restore(state: &mut Value, snap: &[(String, String, Value)]) -> Vec<String> {
    let mut back = Vec::new();
    let ids = alignments(state)
        .iter()
        .enumerate()
        .map(|(i, a)| (i, s_of(a.get("id")), a.get("ref").is_some_and(|r| !r.is_null()), ordered_geometry(a)))
        .collect::<Vec<_>>();
    for (i, id, is_ref, sig) in ids {
        if !is_ref {
            continue;
        }
        let Some((_, s_sig, geom)) = snap.iter().find(|(k, _, _)| *k == id) else { continue };
        if *s_sig == sig {
            continue;
        }
        let name = s_of(alignments(state).get(i).and_then(|a| a.get("name")));
        if let Some(a) = alignments_mut(state).and_then(|a| a.get_mut(i)).and_then(Value::as_object_mut) {
            for k in keys_of(Some(&Value::Object(a.clone()))).iter() {
                a.remove(*k);
            }
            for pair in geom.as_array().into_iter().flatten() {
                if let Some(k) = pair.get(0).and_then(Value::as_str) {
                    if let Some(v) = pair.get(1) {
                        a.insert(k.to_string(), v.clone());
                    }
                }
            }
        }
        back.push(name);
    }
    back
}

/// `alignmentsOf(other)` → [{id, name, pis}].
pub fn alignments_of(other: &Value) -> Vec<Value> {
    alignments(other)
        .iter()
        .map(|a| json!({ "id": a.get("id"), "name": a.get("name"), "pis": a.get("pis").and_then(Value::as_array).map_or(0, Vec::len) }))
        .collect()
}

/// `bundleNotes(other, srcId)` → what the source's corridors use that stays in the source: targets and clips.
pub fn bundle_notes(other: &Value, src_id: &str) -> Value {
    let src = alignments(other).into_iter().find(|a| a.get("id").and_then(Value::as_str) == Some(src_id));
    let cs: Vec<Value> = src
        .iter()
        .flat_map(|s| {
            s.get("corridor")
                .filter(|c| c.is_object())
                .cloned()
                .into_iter()
                .chain(s.get("corridors").and_then(Value::as_array).cloned().unwrap_or_default())
                .collect::<Vec<_>>()
        })
        .collect();
    let mut targets = 0usize;
    for c in &cs {
        targets += c.get("targets").and_then(Value::as_array).map_or(0, Vec::len);
        if let Some(rs) = c.get("regions").and_then(Value::as_array) {
            for r in rs {
                for side in [r.get("L"), r.get("R")] {
                    let Some(side) = side else { continue };
                    let mut uses: Vec<&Value> = side.get("uses").and_then(Value::as_array).map(|u| u.iter().collect()).unwrap_or_default();
                    if let Some(e) = side.get("end") {
                        uses.push(e);
                    }
                    for u in uses {
                        targets += u.get("targets").and_then(Value::as_object).map_or(0, serde_json::Map::len);
                    }
                }
            }
        }
    }
    let clips = other.get("merge").and_then(|m| m.get("clips")).and_then(Value::as_array).map_or(0, |clips| {
        clips
            .iter()
            .filter(|k| {
                k.get("targets").and_then(Value::as_array).is_some_and(|ts| {
                    ts.iter().any(|x| {
                        cs.iter().any(|c| {
                            if src.as_ref().and_then(|s| s.get("corridor")) == Some(c) {
                                x.as_str() == Some(src_id)
                            } else {
                                x.as_str() == c.get("id").and_then(Value::as_str)
                            }
                        })
                    })
                })
            })
            .count()
    });
    json!({ "targets": targets, "clips": clips })
}

/// `sourceOf(a, other)`: the alignment the reference points at (same id and name, else same name, else same id).
pub fn source_of(a: &Value, other: &Value) -> Option<Value> {
    let r = a.get("ref")?;
    let rid = s_of(r.get("id"));
    let rname = s_of(r.get("name"));
    let list = alignments(other);
    list.iter()
        .find(|x| s_of(x.get("id")) == rid && s_of(x.get("name")) == rname)
        .or_else(|| list.iter().find(|x| s_of(x.get("name")) == rname))
        .or_else(|| list.iter().find(|x| s_of(x.get("id")) == rid))
        .cloned()
}

fn bring_corridors(state: &mut Value, other: &Value, src: &Value, next_id: &dyn Fn(&str) -> String) -> (Option<Value>, Vec<Value>) {
    let mut corridor = src.get("corridor").filter(|c| c.is_object()).cloned();
    let mut more: Vec<Value> = src
        .get("corridors")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut c| {
            if let Some(o) = c.as_object_mut() {
                o.insert("id".into(), json!(format!("cr{}", next_num(next_id))));
            }
            c
        })
        .collect();
    let tpls: Vec<Value> = other.get("templates").and_then(Value::as_array).cloned().unwrap_or_default();
    if state.get("templates").and_then(Value::as_array).is_none() {
        if let Some(o) = state.as_object_mut() {
            o.insert("templates".into(), json!([]));
        }
    }
    let mut remap: Vec<(String, String)> = Vec::new();
    let take = |c: &mut Value, state: &mut Value, remap: &mut Vec<(String, String)>| {
        walk_uses(c, &mut |u| {
            let Some(tplid) = u.get("tpl").and_then(Value::as_str).map(str::to_string) else { return };
            if let Some((_, to)) = remap.iter().find(|(k, _)| *k == tplid) {
                let to = to.clone();
                if let Some(o) = u.as_object_mut() {
                    o.insert("tpl".into(), json!(to));
                }
                return;
            }
            let t0 = tpls.iter().find(|t| t.get("id").and_then(Value::as_str) == Some(tplid.as_str())).cloned();
            let mapped = match t0 {
                None => tplid.clone(),
                Some(t0) => {
                    let same = state
                        .get("templates")
                        .and_then(Value::as_array)
                        .and_then(|m| m.iter().find(|x| s_of(x.get("id")) == tplid))
                        .cloned();
                    if same.is_none() {
                        if let Some(m) = state.get_mut("templates").and_then(Value::as_array_mut) {
                            m.push(t0.clone());
                        }
                        tplid.clone()
                    } else if normalized(&same.unwrap_or(Value::Null)) == normalized(&t0) {
                        tplid.clone()
                    } else {
                        let id = format!("tp{}", {
                            let id = next_id("tp");
                            id.chars().skip_while(|c| !c.is_ascii_digit()).collect::<String>()
                        });
                        let mut copy = t0.clone();
                        if let Some(o) = copy.as_object_mut() {
                            o.insert("id".into(), json!(id));
                        }
                        if let Some(m) = state.get_mut("templates").and_then(Value::as_array_mut) {
                            m.push(copy);
                        }
                        id
                    }
                }
            };
            remap.push((tplid, mapped.clone()));
            if let Some(o) = u.as_object_mut() {
                o.insert("tpl".into(), json!(mapped));
            }
        });
    };
    if let Some(c) = corridor.as_mut() {
        take(c, state, &mut remap);
    }
    for c in &mut more {
        take(c, state, &mut remap);
    }
    if state.get("templates").and_then(Value::as_array).is_some_and(Vec::is_empty) {
        if let Some(o) = state.as_object_mut() {
            o.remove("templates");
        }
    }
    let _ = &mut corridor;
    (corridor, more)
}
/// Every template use of a corridor's regions: `regions[].<L|R>.uses[]` and `.end`, visited mutably.
fn walk_uses(c: &mut Value, f: &mut dyn FnMut(&mut Value)) {
    if let Some(rs) = c.get_mut("regions").and_then(Value::as_array_mut) {
        for r in rs {
            for side in ["L", "R"] {
                if let Some(s) = r.get_mut(side) {
                    if let Some(us) = s.get_mut("uses").and_then(Value::as_array_mut) {
                        for u in us {
                            f(u);
                        }
                    }
                    if let Some(e) = s.get_mut("end") {
                        f(e);
                    }
                }
            }
        }
    }
}

/// The template comparison ignores `id` and `source` (the same content under another id is the same template).
fn normalized(t: &Value) -> Value {
    let mut o = t.as_object().cloned().unwrap_or_default();
    o.remove("id");
    o.remove("source");
    Value::Object(o)
}

/// `referenceAlignment(state, other, srcId, file, nextId, now, opts)`: copy the source alignment as a read-only reference.
pub fn reference_alignment(
    state: &mut Value,
    other: &Value,
    src_id: &str,
    file: &str,
    next_id: &dyn Fn(&str) -> String,
    now: &str,
    opts: &Value,
) -> Option<String> {
    let src = alignments(other).into_iter().find(|a| a.get("id").and_then(Value::as_str) == Some(src_id))?;
    let id = format!("a{}", {
        let id = next_id("a");
        id.chars().skip_while(|c| !c.is_ascii_digit()).collect::<String>()
    });
    let mut a = serde_json::Map::new();
    a.insert("id".into(), json!(id));
    a.insert("name".into(), src.get("name").cloned().unwrap_or(json!("")));
    for k in GEOM_KEYS {
        if let Some(v) = src.get(k) {
            if !v.is_null() {
                a.insert(k.to_string(), v.clone());
            }
        }
    }
    a.insert("corridor".into(), Value::Null);
    if let Some(s) = src.get("sampling") {
        a.insert("sampling".into(), s.clone());
    }
    let mut refo = serde_json::Map::new();
    refo.insert("file".into(), json!(file.chars().take(200).collect::<String>()));
    refo.insert("id".into(), src.get("id").cloned().unwrap_or(Value::Null));
    refo.insert("name".into(), src.get("name").cloned().unwrap_or(Value::Null));
    refo.insert("at".into(), json!(now));
    if opts.get("corridor").and_then(Value::as_bool).unwrap_or(false) {
        refo.insert("corridor".into(), json!(true));
    }
    if opts.get("ground").and_then(Value::as_bool).unwrap_or(false) {
        refo.insert("ground".into(), json!(true));
    }
    a.insert("ref".into(), Value::Object(refo));
    if a.get("start").is_none() {
        a.insert("start".into(), json!(0));
    }
    if opts.get("corridor").and_then(Value::as_bool).unwrap_or(false) {
        let (corridor, more) = bring_corridors(state, other, &src, next_id);
        a.insert("corridor".into(), corridor.unwrap_or(Value::Null));
        if !more.is_empty() {
            a.insert("corridors".into(), Value::Array(more));
        }
    }
    if let Some(als) = state.get_mut("alignments").and_then(Value::as_array_mut) {
        als.push(Value::Object(a));
    }
    Some(id)
}

/// `reloadReference(state, aid, other, now, nextId)`: replace the copy by the other file's alignment; the corridors stay
/// (or, when they were brought along, are replaced too). `{ok, changed, srcId}` or `{ok: false, why}`.
pub fn reload_reference(state: &mut Value, aid: &str, other: &Value, now: &str, next_id: Option<&dyn Fn(&str) -> String>) -> Value {
    let Some(a) = alignments(state).into_iter().find(|x| x.get("id").and_then(Value::as_str) == Some(aid)) else {
        return json!({ "ok": false, "why": "notref" });
    };
    if a.get("ref").is_none_or(|r| r.is_null()) {
        return json!({ "ok": false, "why": "notref" });
    }
    let Some(src) = source_of(&a, other) else { return json!({ "ok": false, "why": "missing" }) };
    let before = ordered_geometry(&a);
    let old_ids: Vec<String> = a
        .get("corridors")
        .and_then(Value::as_array)
        .map(|cs| cs.iter().filter_map(|c| c.get("id").and_then(Value::as_str).map(str::to_string)).collect())
        .unwrap_or_default();
    let a_idx = alignments(state).iter().position(|x| x.get("id").and_then(Value::as_str) == Some(aid)).unwrap_or(0);
    // keys removed / geometry copied
    let keys = keys_of(Some(&a));
    if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(a_idx)).and_then(Value::as_object_mut) {
        for k in &keys {
            al.remove(*k);
        }
        for k in GEOM_KEYS {
            if let Some(v) = src.get(k) {
                if !v.is_null() {
                    al.insert(k.to_string(), v.clone());
                }
            }
        }
        if al.get("start").is_none() {
            al.insert("start".into(), json!(0));
        }
    }
    let has_corr = a.get("ref").and_then(|r| r.get("corridor")).and_then(Value::as_bool).unwrap_or(false);
    if has_corr {
        let fallback = |p: &str| format!("{p}0");
        let nid: &dyn Fn(&str) -> String = match next_id {
            Some(f) => f,
            None => &fallback,
        };
        let (corridor, more) = bring_corridors(state, other, &src, nid);
        let mut more = more;
        for (i, c) in more.iter_mut().enumerate() {
            if let Some(old) = old_ids.get(i) {
                if let Some(o) = c.as_object_mut() {
                    o.insert("id".into(), json!(old));
                }
            }
        }
        if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(a_idx)).and_then(Value::as_object_mut) {
            al.insert("corridor".into(), corridor.unwrap_or(Value::Null));
            if !more.is_empty() {
                al.insert("corridors".into(), Value::Array(more));
            }
        }
    }
    let mut changed = false;
    if let Some(al) = alignments_mut(state).and_then(|a| a.get_mut(a_idx)) {
        changed = before != ordered_geometry(al);
        if let Some(r) = al.get_mut("ref").and_then(Value::as_object_mut) {
            r.insert("id".into(), src.get("id").cloned().unwrap_or(Value::Null));
            r.insert("name".into(), src.get("name").cloned().unwrap_or(Value::Null));
            r.insert("at".into(), json!(now));
        }
    }
    json!({ "ok": true, "changed": changed, "srcId": src.get("id").cloned().unwrap_or(Value::Null) })
}

/// `cleanRef(r)`: a reference read from a project file (untrusted).
pub fn clean_ref(r: Option<&Value>) -> Option<Value> {
    let r = r?;
    if !r.is_object() {
        return None;
    }
    let s = |k: &str, n: usize| -> String {
        let v = r.get(k).and_then(Value::as_str).unwrap_or("");
        let c: String = v.chars().map(|ch| if (ch as u32) < 0x20 { ' ' } else { ch }).collect();
        c.chars().take(n).collect()
    };
    let id = s("id", 40);
    let name = s("name", 120);
    if id.is_empty() && name.is_empty() {
        return None;
    }
    let mut o = serde_json::Map::new();
    o.insert("file".into(), json!(s("file", 200)));
    o.insert("id".into(), json!(id));
    o.insert("name".into(), json!(name));
    o.insert("at".into(), json!(s("at", 40)));
    if r.get("corridor").and_then(Value::as_bool).unwrap_or(false) {
        o.insert("corridor".into(), json!(true));
    }
    if r.get("ground").and_then(Value::as_bool).unwrap_or(false) {
        o.insert("ground".into(), json!(true));
    }
    Some(Value::Object(o))
}

/// `groundOfProject(project)`: the source's ground as TINs — its existing ground first (role 'ground'), then its extra
/// surfaces (role 'extra'): `[{ name, pts: [{x, y, z}], faces: [[a, b, c]], role }]`. A ground that cannot be worked out
/// brings none.
pub fn ground_of_project(project: &mut crate::project::Project) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let built = project.eg();
    if let Some(s) = built.surface.as_ref() {
        let (pts, faces) = s.to_faces();
        if pts.len() >= 3 && !faces.is_empty() {
            let name = project.state.get("surface").and_then(|s| s.get("name")).and_then(Value::as_str).unwrap_or("Existing ground");
            out.push(json!({ "name": name, "role": "ground",
                "pts": pts.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>(),
                "faces": faces.iter().map(|f| json!([f[0], f[1], f[2]])).collect::<Vec<_>>() }));
        }
    }
    let metas: Vec<(String, String)> = project
        .extra_list()
        .iter()
        .filter_map(|m| Some((m.get("id")?.as_str()?.to_string(), m.get("name").and_then(Value::as_str).unwrap_or("").to_string())))
        .collect();
    for (id, name) in metas {
        let Some(tin) = project.xtins.get(&id) else { continue };
        let pts: Vec<Value> = tin
            .get("pts")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|p| json!({ "x": p.get("x"), "y": p.get("y"), "z": p.get("z") })).collect())
            .unwrap_or_default();
        let faces: Vec<Value> = tin.get("faces").and_then(Value::as_array).map(|a| a.to_vec()).unwrap_or_default();
        out.push(json!({ "name": name, "pts": pts, "faces": faces, "role": "extra" }));
    }
    out
}

/// `corridorEntries()`: every corridor that is on, in alignment order (the alignment's own then its others): their id,
/// key, alignment id and whether they are the main one.
pub fn corridor_entries(state: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for a in alignments(state) {
        let aid = s_of(a.get("id"));
        if a.get("corridor").is_some_and(|c| c.get("on").is_some_and(|v| crate::js::truthy(Some(v)))) {
            out.push(json!({ "id": aid, "key": aid, "alignment": aid, "main": true }));
        }
        for c in a.get("corridors").and_then(Value::as_array).into_iter().flatten() {
            if c.get("on").is_some_and(|v| crate::js::truthy(Some(v))) {
                let id = s_of(c.get("id"));
                out.push(json!({ "id": id, "key": id, "alignment": aid, "main": false }));
            }
        }
    }
    out
}

/// The corridor-target ids a corridor uses (its `targets` list and every use's `targets` map with kind "corridor").
fn corridor_targets(c: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in c.get("targets").and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = t.get("id").and_then(Value::as_str).or_else(|| t.get("from").and_then(|f| f.get("id")).and_then(Value::as_str)) {
            out.push(id.to_string());
        }
    }
    if let Some(rs) = c.get("regions").and_then(Value::as_array) {
        for r in rs {
            for side in ["L", "R"] {
                let Some(sd) = r.get(side) else { continue };
                let mut uses: Vec<&Value> = sd.get("uses").and_then(Value::as_array).map(|u| u.iter().collect()).unwrap_or_default();
                if let Some(e) = sd.get("end") {
                    uses.push(e);
                }
                for u in uses {
                    for (_, t) in u.get("targets").and_then(Value::as_object).into_iter().flatten() {
                        if t.get("kind").and_then(Value::as_str) == Some("corridor") {
                            if let Some(id) = t.get("id").and_then(Value::as_str) {
                                out.push(id.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// `corridorOrder()`: the corridors in an order where every corridor comes after the corridors it targets and after the
/// major road of a junction it is the minor of; a target that would close a loop is marked in `loops`. `{order, loops}`.
pub fn corridor_order(state: &Value, junctions: &[Value]) -> Value {
    let entries = corridor_entries(state);
    let key_of = |id: &str| {
        entries.iter().find(|e| e.get("id").and_then(Value::as_str) == Some(id)).map_or_else(|| id.to_string(), |e| s_of(e.get("key")))
    };
    let c_of = |id: &str| {
        alignments(state).into_iter().find_map(|a| {
            if a.get("corridor").is_some_and(|c| c.get("on").is_some_and(|v| crate::js::truthy(Some(v)))) && s_of(a.get("id")) == id {
                return a.get("corridor").cloned();
            }
            a.get("corridors")
                .and_then(Value::as_array)
                .and_then(|cs| cs.iter().find(|c| s_of(c.get("id")) == id && c.get("on").is_some_and(|v| crate::js::truthy(Some(v)))))
                .cloned()
        })
    };
    let mut mark: Vec<(String, u8)> = Vec::new();
    let mut order: Vec<String> = Vec::new();
    let mut loops: Vec<(String, Vec<usize>)> = Vec::new();
    fn mget(mark: &[(String, u8)], k: &str) -> u8 {
        mark.iter().find(|(x, _)| x == k).map_or(0, |(_, v)| *v)
    }
    fn mset(mark: &mut Vec<(String, u8)>, k: &str, v: u8) {
        if let Some(x) = mark.iter_mut().find(|(x, _)| x == k) {
            x.1 = v;
        } else {
            mark.push((k.to_string(), v));
        }
    }
    fn visit(
        key: &str,
        entries: &[Value],
        junctions: &[Value],
        _state: &Value,
        key_of: &dyn Fn(&str) -> String,
        c_of: &dyn Fn(&str) -> Option<Value>,
        mark: &mut Vec<(String, u8)>,
        order: &mut Vec<String>,
        loops: &mut Vec<(String, Vec<usize>)>,
    ) {
        if mget(mark, key) == 2 {
            return;
        }
        mset(mark, key, 1);
        for j in junctions {
            if j.get("minor").and_then(Value::as_str) == Some(key) {
                if let Some(maj) = j.get("major").and_then(Value::as_str) {
                    let k = key_of(maj);
                    if entries.iter().any(|e| e.get("key").and_then(Value::as_str) == Some(k.as_str())) && mget(mark, &k) != 1 && k != key {
                        visit(&k, entries, junctions, _state, key_of, c_of, mark, order, loops);
                    }
                }
            }
        }
        if let Some(c) = c_of(key) {
            for (i, tid) in corridor_targets(&c).iter().enumerate() {
                let k = key_of(tid);
                if k == key || mget(mark, &k) == 1 {
                    if let Some(entry) = loops.iter_mut().find(|(x, _)| x == key) {
                        entry.1.push(i);
                    } else {
                        loops.push((key.to_string(), vec![i]));
                    }
                    continue;
                }
                if entries.iter().any(|e| e.get("key").and_then(Value::as_str) == Some(k.as_str())) {
                    visit(&k, entries, junctions, _state, key_of, c_of, mark, order, loops);
                }
            }
        }
        mset(mark, key, 2);
        if !order.iter().any(|x| x == key) {
            order.push(key.to_string());
        }
    }
    for e in &entries {
        if let Some(k) = e.get("key").and_then(Value::as_str) {
            visit(k, &entries, junctions, state, &key_of, &c_of, &mut mark, &mut order, &mut loops);
        }
    }
    let loops_v: Vec<Value> = loops.iter().map(|(k, ix)| json!({ "key": k, "targets": ix })).collect();
    json!({ "order": order, "loops": loops_v })
}

/// The corridor panel's data (the UI model over `corridorObjects` / `corridorEntries` / `corridorOrder`): each row is a
/// corridor object with its graded order index and its loop marks, plus the order and the loops of the graded corridors.
pub fn corridor_panel(state: &Value, junctions: &[Value]) -> Value {
    let objs = corridor_objects(state);
    let order = corridor_order(state, junctions);
    let ord: Vec<String> = order
        .get("order")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let loops: Value = order.get("loops").cloned().unwrap_or(json!([]));
    let rows: Vec<Value> = objs
        .iter()
        .map(|o| {
            let key = s_of(o.get("key"));
            let pos = ord.iter().position(|x| *x == key);
            let loop_ix: Vec<Value> = loops
                .as_array()
                .into_iter()
                .flatten()
                .find(|l| l.get("key").and_then(Value::as_str) == Some(key.as_str()))
                .and_then(|l| l.get("targets"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut m = o.as_object().cloned().unwrap_or_default();
            m.insert("order".into(), pos.map_or(Value::Null, |p| json!(p)));
            m.insert("loops".into(), Value::Array(loop_ix));
            Value::Object(m)
        })
        .collect();
    json!({ "rows": rows, "order": ord, "loops": loops })
}

/// The corridors another corridor may target (every other on-corridor's key, with its name and alignment).
pub fn corridor_target_options(state: &Value, key: &str) -> Vec<Value> {
    corridor_objects(state).into_iter().filter(|o| s_of(o.get("key")) != key).map(|o| json!({ "key": o.get("key"), "name": o.get("name"), "alignment": o.get("alignment"), "alignmentName": o.get("alignmentName") })).collect()
}
