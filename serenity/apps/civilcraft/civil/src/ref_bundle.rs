//! ref-bundle.js — an alignment referenced from another project file with that file's ground and the corridors on it
//! brought along (0.13 FX.803): referenceWithBundle / reloadWithBundle / emptyFile / groundSig / describeRef on top of
//! corridor-objects.js (`referenceAlignment`, `reloadReference`, `sourceOf`, `bundleNotes`, `groundOfProject`) and
//! extra-surfaces.js (`replaceRefSurfaces`). One undo step each way; the alignment, its corridors, the templates they
//! name and the source's ground / extra surfaces all come from the source file.

#![allow(
    clippy::too_many_lines,
    clippy::indexing_slicing,
    clippy::map_unwrap_or,
    clippy::collapsible_if,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use crate::corridor_objects as co;
use crate::js::arr;
use crate::project::Project;
use serde_json::{Value, json};
use std::cell::Cell;

/// `emptyFile(p)`: a new file with nothing in it yet (its units may be taken over from the first reference).
pub fn empty_file(p: &Project) -> bool {
    let s = &p.state;
    let no_tin = s.get("surface").and_then(|x| x.get("tin")).is_none_or(|t| t.is_null() || !crate::js::truthy(Some(t)));
    let no_bl = s.get("surface").and_then(|x| x.get("breaklines")).is_none_or(|b| arr(Some(b)).is_empty());
    let no_net = s.get("network").is_none_or(|n| n.is_null());
    p.points.is_empty()
        && no_tin
        && p.extra_list().is_empty()
        && arr(s.get("alignments")).is_empty()
        && arr(s.get("pads")).is_empty()
        && arr(s.get("features")).is_empty()
        && arr(s.get("parcels")).is_empty()
        && no_net
        && no_bl
}

fn grounds_of(source: &mut Project, file: &str, now: &str) -> Vec<Value> {
    co::ground_of_project(source)
        .into_iter()
        .map(|mut g| {
            let name = g.get("name").cloned().unwrap_or(json!(""));
            let role = g.get("role").cloned().unwrap_or(json!("extra"));
            if let Some(o) = g.as_object_mut() {
                o.insert("ref".into(), json!({ "file": file, "name": name, "at": now, "role": role }));
            }
            g
        })
        .collect()
}

fn next_gen(seq: &Cell<f64>) -> impl Fn(&str) -> String + '_ {
    move |prefix: &str| {
        let s = seq.get();
        seq.set(s + 1.0);
        format!("{prefix}{}", crate::js::num_to_string(s))
    }
}

/// `referenceWithBundle(project, sourceProject, srcId, file, { ground, corridor, adoptUnits, now })`.
pub fn reference_with_bundle(p: &mut Project, source: &mut Project, src_id: &str, file: &str, opts: &Value) -> Value {
    let now = opts.get("now").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| "1970-01-01T00:00:00Z".into());
    let other = source.state.clone();
    if !arr(other.get("alignments")).iter().any(|a| a.get("id").and_then(Value::as_str) == Some(src_id)) {
        return Value::Null;
    }
    let grounds = if crate::js::truthy(opts.get("ground")) { grounds_of(source, file, &now) } else { Vec::new() };
    let o = json!({ "corridor": crate::js::truthy(opts.get("corridor")), "ground": !grounds.is_empty() });
    let adopt = crate::js::truthy(opts.get("adoptUnits")) && empty_file(p) && other.get("units") != p.state.get("units");
    let seq = Cell::new(p.state.get("seq").and_then(Value::as_f64).unwrap_or(1.0));
    let mut id: Option<String> = None;
    let file_s = file.to_string();
    let now_s = now.clone();
    {
        let mut f = |st: &mut Value| {
            if adopt {
                if let Some(u) = other.get("units") {
                    st["units"] = u.clone();
                }
            }
            id = co::reference_alignment(st, &other, src_id, &file_s, &next_gen(&seq), &now_s, &o);
            st["seq"] = json!(seq.get());
        };
        let label = crate::i18n::t("co.undo.ref", &[]);
        if !grounds.is_empty() {
            p.replace_ref_surfaces(&label, file, &grounds, Some(&mut f));
        } else {
            p.change(&label, &mut f);
        }
    }
    match id {
        Some(id) => {
            json!({ "id": id, "ground": grounds.len(), "notes": co::bundle_notes(&other, src_id), "unitsAdopted": if adopt { other.get("units").cloned().unwrap_or(Value::Null) } else { Value::Null } })
        }
        None => Value::Null,
    }
}

/// `groundSig(p)`: a fingerprint of the referenced surfaces' triangles (names, sizes and corner values).
pub fn ground_sig(p: &Project) -> String {
    let mut h: u32 = 2_166_136_261;
    let mix = |v: f64, h: &mut u32| {
        let x = (v * 1e6).round() as i64;
        *h = h.wrapping_mul(16_777_619) ^ (x as u32);
        *h = h.wrapping_mul(16_777_619) ^ ((x >> 32) as u32);
    };
    for m in arr(p.state.get("surfaces")) {
        if m.get("ref").is_none_or(Value::is_null) {
            continue;
        }
        let Some(id) = m.get("id").and_then(Value::as_str) else { continue };
        let Some(tin) = p.xtins.get(id) else { continue };
        let pts = arr(tin.get("pts"));
        let faces = arr(tin.get("faces"));
        let (mut hp, mut hf) = (h, h);
        mix(pts.len() as f64, &mut hp);
        mix(faces.len() as f64, &mut hp);
        for q in pts {
            for k in ["x", "y", "z"] {
                mix(q.get(k).and_then(Value::as_f64).unwrap_or(0.0), &mut hp);
            }
        }
        for f in faces {
            for k in 0..3 {
                mix(arr(Some(f)).get(k).and_then(Value::as_f64).unwrap_or(0.0), &mut hf);
            }
        }
        h = hp ^ hf;
    }
    format!("{h:x}")
}

/// `reloadWithBundle(project, aid, sourceProject, file, { now })`.
pub fn reload_with_bundle(p: &mut Project, aid: &str, source: &mut Project, file: &str, opts: &Value) -> Value {
    let now = opts.get("now").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| "1970-01-01T00:00:00Z".into());
    let other = source.state.clone();
    let Some(a0) = arr(p.state.get("alignments")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(aid)).cloned() else {
        return json!({ "ok": false, "why": "notref" });
    };
    let Some(refv) = a0.get("ref").filter(|r| !r.is_null()) else { return json!({ "ok": false, "why": "notref" }) };
    if co::source_of(&a0, &other).is_none() {
        return json!({ "ok": false, "why": "missing" });
    }
    let old_file = refv.get("file").and_then(Value::as_str).unwrap_or("").to_string();
    let had_ground = refv.get("ground").and_then(Value::as_bool) == Some(true);
    let grounds = if had_ground { grounds_of(source, file, &now) } else { Vec::new() };
    let before = ground_sig(p);
    let seq = Cell::new(p.state.get("seq").and_then(Value::as_f64).unwrap_or(1.0));
    let mut r = Value::Null;
    let file_s = file.to_string();
    let now_s = now.clone();
    {
        let mut f = |st: &mut Value| {
            r = co::reload_reference(st, aid, &other, &now_s, Some(&next_gen(&seq)));
            st["seq"] = json!(seq.get());
            if r.get("ok").and_then(Value::as_bool) == Some(true)
                && let Some(b) = st
                    .get_mut("alignments")
                    .and_then(Value::as_array_mut)
                    .and_then(|as_| as_.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(aid)))
                && let Some(refm) = b.get_mut("ref").and_then(Value::as_object_mut)
            {
                if !file_s.is_empty() && refm.get("file").is_none() {
                    refm.insert("file".into(), json!(file_s.chars().take(200).collect::<String>()));
                }
                if had_ground && grounds.is_empty() {
                    refm.remove("ground");
                }
            }
        };
        let label = crate::i18n::t("co.undo.reload", &[]);
        if had_ground {
            p.replace_ref_surfaces(&label, &old_file, &grounds, Some(&mut f));
        } else {
            p.change(&label, &mut f);
        }
    }
    let mut out = r.as_object().cloned().unwrap_or_default();
    let changed = if had_ground && !grounds.is_empty() { before != ground_sig(p) } else { false };
    out.insert("groundChanged".into(), json!(changed));
    out.insert("ground".into(), json!(grounds.len()));
    Value::Object(out)
}

/// `describeRef(project, a, sourceNotes)`: what a reference holds, for the panel.
pub fn describe_ref(p: &Project, a: &Value, notes: Option<&Value>) -> Value {
    let Some(refv) = a.get("ref").filter(|r| r.is_object()) else { return Value::Null };
    let aid = a.get("id").and_then(Value::as_str).unwrap_or("");
    let file = refv.get("file").and_then(Value::as_str).unwrap_or("");
    let corridor = refv.get("corridor").and_then(Value::as_bool) == Some(true);
    let corridors = if corridor {
        co::corridor_objects(&p.state).iter().filter(|c| c.get("alignment").and_then(Value::as_str) == Some(aid)).count()
    } else {
        0
    };
    let surfaces: Vec<Value> = arr(p.state.get("surfaces")).iter().filter(|m| m.get("ref").and_then(|r| r.get("file")).and_then(Value::as_str) == Some(file))
        .map(|m| json!({ "id": m.get("id"), "name": m.get("name"), "role": m.get("ref").and_then(|r| r.get("role")), "nPts": m.get("nPts"), "nTris": m.get("nTris") })).collect();
    json!({ "file": refv.get("file"), "at": refv.get("at"), "name": refv.get("name"), "corridor": corridor,
        "ground": refv.get("ground").and_then(Value::as_bool) == Some(true), "corridors": corridors, "surfaces": surfaces,
        "ownGround": false, "notes": notes.cloned().unwrap_or(Value::Null) })
}
