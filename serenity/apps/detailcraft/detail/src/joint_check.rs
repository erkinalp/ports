//! joint-check.js — DetailCraft's EN 1993-1-8 connection-check adapter. This first slice ports the design settings,
//! the typed forces and the "Use EN values" params; the engine (frame-joint-en.js) and connection descriptions follow.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::collapsible_if,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use crate::frame_design::clean_design;
use crate::js::num;
use serde_json::{Map, Value, json};

pub const EN_BOLT: &str = "8.8";
pub const EN_PLATE: &str = "S355";
fn is_en(g: &str) -> bool {
    matches!(g, "S235" | "S275" | "355" | "S355" | "S450")
}
/// `designOf(state)`: the cleaned design settings of the model's analysis.
pub fn design_of(state: &Value) -> Value {
    clean_design(state.pointer("/analysis/design"))
}
/// `typedForces(conn)`: the person's typed forces VEd/NEd/MEd (kN, kN, kN·m).
pub fn typed_forces(conn: &Value) -> Value {
    let p = conn.get("params").unwrap_or(&Value::Null);
    let v = num(p.get("forceV"));
    let n = num(p.get("forceN"));
    let nc = num(p.get("forceNc"));
    let m = num(p.get("forceM"));
    json!({ "VEd": if v == 0.0 || v.is_nan() { 0.0 } else { v }, "NEd": (if nc != 0.0 && !nc.is_nan() { -1.0 } else { 1.0 }) * if n == 0.0 || n.is_nan() { 0.0 } else { n }, "MEd": if m == 0.0 || m.is_nan() { 0.0 } else { m } })
}
/// `enValues(state)`: params that turn a connection into an EN one.
pub fn en_values(state: &Value) -> Value {
    let d = design_of(state);
    let code = d.get("code").and_then(Value::as_str).unwrap_or("none");
    let grade = d.get("grade").and_then(Value::as_str).unwrap_or("");
    let plate = if code == "en" && is_en(grade) { grade } else { EN_PLATE };
    json!({ "boltClass": EN_BOLT, "grade": EN_BOLT, "plateGrade": plate })
}

fn need(why: &str, extra: Option<Value>) -> Value {
    let mut o = json!({ "skip": "needsEN", "why": why });
    if let Some(Value::Object(e)) = extra
        && let Some(dst) = o.as_object_mut()
    {
        for (k, v) in e {
            dst.insert(k, v);
        }
    }
    o
}
fn geom(why: &str) -> Value {
    json!({ "skip": "geometry", "why": why })
}
fn member_by_id<'a>(state: &'a Value, id: &str) -> Option<&'a Value> {
    state.get("members")?.as_array()?.iter().find(|m| m.get("id").and_then(Value::as_str) == Some(id))
}
fn section_of(state: &Value, m: Option<&Value>) -> Option<crate::profiles::P> {
    let m = m?;
    let name = m.get("profile").and_then(Value::as_str)?;
    let custom: Vec<Value> = state.get("profiles").and_then(Value::as_array).cloned().unwrap_or_default();
    crate::profiles::get_profile_str(name, &custom)
}
fn grade_of(state: &Value, m: Option<&Value>) -> Value {
    let mat = m.and_then(|m| m.get("material")).and_then(Value::as_str).unwrap_or("");
    if is_en(mat) {
        return json!({ "grade": mat, "from": "member" });
    }
    let d = design_of(state);
    let code = d.get("code").and_then(Value::as_str).unwrap_or("none");
    let g = d.get("grade").and_then(Value::as_str).unwrap_or("");
    if code == "en" && is_en(g) {
        return json!({ "grade": g, "from": "project" });
    }
    json!({ "grade": mat, "from": "none" })
}
fn pnum(p: &Value, k: &str) -> f64 {
    crate::js::num(p.get(k))
}
/// `jointDesc(state, conn, built)`: the connection as the EN engine's plain numbers, or why it cannot be checked.
pub fn joint_desc(state: &Value, conn: &Value, built: Option<&crate::build::Built>) -> Value {
    let p = conn.get("params").cloned().unwrap_or(json!({}));
    let d = design_of(state);
    let ty = conn.get("type").and_then(Value::as_str).unwrap_or("");
    let bc = if p.get("boltClass").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
        p.get("boltClass").and_then(Value::as_str).unwrap_or("").to_string()
    } else if d.get("code").and_then(Value::as_str) == Some("en") {
        EN_BOLT.to_string()
    } else {
        String::new()
    };
    let mut note: Vec<Value> = Vec::new();
    if p.get("boltClass").is_none_or(|v| v.as_str().is_none_or(str::is_empty)) && !bc.is_empty() {
        note.push(json!("boltClassFromProject"));
    }
    if !["sheartab", "endplate", "baseplate", "gusset"].contains(&ty) {
        return json!({ "desc": { "type": ty }, "note": note });
    }
    if crate::frame_joint_en::bolt_class(&bc).is_none() && !(ty == "baseplate" && pnum(&p, "anchorFuk") > 0.0) {
        return need("boltClass", None);
    }
    let plate_grade = p.get("plateGrade").and_then(Value::as_str).unwrap_or("");
    if !is_en(plate_grade) {
        return need("plateGrade", None);
    }
    let (big_d, d0) = if ty == "baseplate" { (pnum(&p, "rodD"), pnum(&p, "hole")) } else { (pnum(&p, "boltD"), pnum(&p, "hole")) };
    let common = json!({ "boltClass": bc, "d": big_d, "d0": d0 });
    if ty == "sheartab" {
        let b_m = conn.get("beam").and_then(Value::as_str).and_then(|id| member_by_id(state, id));
        let bp = section_of(state, b_m);
        let g = grade_of(state, b_m);
        let Some(bp) = bp else { return geom("beamSection") };
        if bp.kind != "I" {
            return geom("beamSection");
        }
        if !is_en(g.get("grade").and_then(Value::as_str).unwrap_or("")) {
            return need("memberGrade", None);
        }
        if g.get("from").and_then(Value::as_str) != Some("member") {
            note.push(json!("memberGradeFromProject"));
        }
        let n = pnum(&p, "rows").round().max(1.0);
        let h = (n - 1.0) * pnum(&p, "pitch") + 2.0 * pnum(&p, "edge");
        let clear_half = bp.d() / 2.0 - bp.tf();
        let e1w = clear_half - (pnum(&p, "ev").abs() + (n - 1.0) * pnum(&p, "pitch") / 2.0);
        let e2w = pnum(&p, "eh") - pnum(&p, "gap");
        if !(e1w > 0.0) || !(e2w > 0.0) || !(pnum(&p, "width") - pnum(&p, "eh") > 0.0) {
            return geom("edges");
        }
        let mut desc = common.as_object().cloned().unwrap_or_default();
        desc.insert("type".into(), json!("sheartab"));
        desc.insert("n".into(), json!(n));
        desc.insert("p1".into(), json!(pnum(&p, "pitch")));
        desc.insert(
            "plate".into(),
            json!({
                "t": pnum(&p, "tp"), "h": h, "e": pnum(&p, "eh"), "e1": pnum(&p, "edge"),
                "e2": pnum(&p, "width") - pnum(&p, "eh"), "grade": plate_grade, "a": pnum(&p, "weld") / std::f64::consts::SQRT_2
            }),
        );
        desc.insert("web".into(), json!({ "t": bp.tw(), "e1": e1w, "e2": e2w, "grade": g["grade"] }));
        return json!({ "note": note, "desc": Value::Object(desc) });
    }
    if ty == "endplate" {
        let b_m = conn.get("beam").and_then(Value::as_str).and_then(|id| member_by_id(state, id));
        let c_m = conn.get("column").and_then(Value::as_str).and_then(|id| member_by_id(state, id));
        let (bp, cp) = (section_of(state, b_m), section_of(state, c_m));
        let g = grade_of(state, b_m);
        let gc = grade_of(state, c_m);
        let (Some(bp), Some(cp)) = (bp, cp) else { return geom("beamSection") };
        if bp.kind != "I" || cp.kind != "I" {
            return geom("beamSection");
        }
        if !is_en(g.get("grade").and_then(Value::as_str).unwrap_or("")) || !is_en(gc.get("grade").and_then(Value::as_str).unwrap_or("")) {
            return need("memberGrade", None);
        }
        if g.get("from").and_then(Value::as_str) != Some("member") || gc.get("from").and_then(Value::as_str) != Some("member") {
            note.push(json!("memberGradeFromProject"));
        }
        let rows = pnum(&p, "rows").round().max(1.0);
        let n = 2.0 * rows;
        let plate_len = built.and_then(|b| b.get(&format!("{}.plate", crate::js::string_of(conn.get("id"))))).map(|p2| p2.length);
        let h = plate_len.unwrap_or(bp.d() + pnum(&p, "extTop") + pnum(&p, "extBottom"));
        let e1 = (h - (rows - 1.0) * pnum(&p, "pitch")) / 2.0;
        let e2 = (pnum(&p, "width") - pnum(&p, "gauge")) / 2.0;
        if !(e1 > 0.0) || !(e2 > 0.0) {
            return geom("edges");
        }
        let ms: Vec<crate::state::Mem> =
            state.get("members").and_then(Value::as_array).into_iter().flatten().map(crate::state::Mem::from_value).collect();
        let joints = crate::connections::find_joints(&ms);
        let end = conn.get("end").and_then(Value::as_str).unwrap_or("end");
        let beam_id = crate::js::string_of(conn.get("beam"));
        let face = joints.iter().find(|j| j.beam == beam_id && j.end == end).map(|j| j.face).unwrap_or("");
        let t_sup = if face == "web" { cp.tw() } else { cp.tf() };
        let hw = bp.d() - 2.0 * bp.tf() - 2.0 * bp.r();
        let mut desc = common.as_object().cloned().unwrap_or_default();
        desc.insert("type".into(), json!("endplate"));
        desc.insert("n".into(), json!(n));
        desc.insert("p1".into(), json!(pnum(&p, "pitch")));
        desc.insert("p2".into(), json!(pnum(&p, "gauge")));
        desc.insert("plate".into(), json!({ "t": pnum(&p, "tp"), "h": h, "e1": e1, "e2": e2, "grade": plate_grade }));
        desc.insert("beamWeb".into(), json!({ "t": bp.tw(), "grade": g["grade"], "hShear": h.min(bp.d() - 2.0 * bp.tf()) }));
        desc.insert("support".into(), json!({ "t": t_sup, "grade": gc["grade"] }));
        desc.insert("weld".into(), json!({ "a": pnum(&p, "weld") / std::f64::consts::SQRT_2, "L": hw, "n": 2.0 }));
        return json!({ "note": note, "desc": Value::Object(desc) });
    }
    if ty == "baseplate" {
        let c_m = conn.get("column").and_then(Value::as_str).and_then(|id| member_by_id(state, id));
        let cp = section_of(state, c_m);
        let g = grade_of(state, c_m);
        let Some(cp) = cp else { return geom("columnSection") };
        if cp.kind != "I" {
            return geom("columnSection");
        }
        if !is_en(g.get("grade").and_then(Value::as_str).unwrap_or("")) {
            return need("memberGrade", None);
        }
        if g.get("from").and_then(Value::as_str) != Some("member") {
            note.push(json!("memberGradeFromProject"));
        }
        let conc = if p.get("concrete").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
            p.get("concrete").and_then(Value::as_str).unwrap_or("").to_string()
        } else if d.get("code").and_then(Value::as_str) == Some("en") {
            "C25/30".to_string()
        } else {
            String::new()
        };
        if conc.is_empty() {
            return need("concrete", None);
        }
        if p.get("concrete").is_none_or(|v| v.as_str().is_none_or(str::is_empty)) {
            note.push(json!("concreteFromProject"));
        }
        let ec = pnum(&p, "sx") / 2.0 - cp.d() / 2.0;
        let ea = (pnum(&p, "length") - pnum(&p, "sx")) / 2.0;
        let eb = (pnum(&p, "width") - pnum(&p, "sy")) / 2.0;
        if !(ec > 0.0) || !(ea > 0.0) || !(eb > 0.0) {
            return geom("edges");
        }
        let mut desc = Map::new();
        desc.insert("type".into(), json!("baseplate"));
        desc.insert("boltClass".into(), json!(bc));
        desc.insert("d".into(), json!(big_d));
        desc.insert("d0".into(), json!(d0));
        desc.insert(
            "column".into(),
            json!({ "hc": cp.d(), "bc": cp.bf(), "tf": cp.tf(), "tw": cp.tw(), "A": cp.area, "grade": g["grade"] }),
        );
        desc.insert("plate".into(), json!({ "t": pnum(&p, "tp"), "a": pnum(&p, "length"), "b": pnum(&p, "width"), "grade": plate_grade }));
        desc.insert(
            "concrete".into(),
            json!({ "class": conc, "ar": pnum(&p, "concMargin"), "br": pnum(&p, "concMargin"), "h": pnum(&p, "concDepth") }),
        );
        let rod = pnum(&p, "rodD");
        desc.insert(
            "anchor".into(),
            json!({
                "d": rod, "n": 4, "fuk": pnum(&p, "anchorFuk"), "As": crate::frame_joint_en::bolt_stress_area(rod),
                "ec": ec, "ea": ea, "eb": eb, "p": pnum(&p, "sy")
            }),
        );
        desc.insert("weldThroat".into(), json!(pnum(&p, "weld") / std::f64::consts::SQRT_2));
        return json!({ "note": note, "desc": Value::Object(desc) });
    }
    // gusset
    let b_m = conn.get("brace").and_then(Value::as_str).and_then(|id| member_by_id(state, id));
    let bp = section_of(state, b_m);
    let g = grade_of(state, b_m);
    let Some(bp) = bp else { return geom("braceSection") };
    let tube = bp.kind == "RHS" || bp.kind == "CHS";
    if !tube && bp.kind != "L" && bp.kind != "PL" {
        let mut desc = common.as_object().cloned().unwrap_or_default();
        desc.insert("type".into(), json!("gusset"));
        desc.insert("n".into(), json!(0));
        desc.insert("brace".into(), json!({}));
        desc.insert("gusset".into(), json!({}));
        return json!({ "desc": Value::Object(desc), "note": note });
    }
    if !is_en(g.get("grade").and_then(Value::as_str).unwrap_or("")) {
        return need("memberGrade", None);
    }
    if g.get("from").and_then(Value::as_str) != Some("member") {
        note.push(json!("memberGradeFromProject"));
    }
    let support_id = conn.get("support").and_then(Value::as_str).unwrap_or("");
    let brace_id = conn.get("brace").and_then(Value::as_str).unwrap_or("");
    let conn_id = crate::js::string_of(conn.get("id"));
    let weld_len = |id: &str| -> Option<f64> {
        built.and_then(|b| {
            b.welds
                .iter()
                .find(|w| w.conn.as_deref() == Some(conn_id.as_str()) && w.between.first().map(String::as_str) == Some(id))
                .map(|w| w.length)
        })
    };
    let w_sup = weld_len(support_id);
    let w_knife = weld_len(brace_id);
    let a = pnum(&p, "weld") / std::f64::consts::SQRT_2;
    let sup = w_sup.map(|l| json!({ "a": a, "L": l })).unwrap_or(Value::Null);
    let mut desc = common.as_object().cloned().unwrap_or_default();
    desc.insert("type".into(), json!("gusset"));
    if tube {
        let tw = bp.t();
        if !(tw > 0.0) {
            return geom("braceSection");
        }
        desc.insert("n".into(), json!(0));
        desc.insert("brace".into(), json!({ "A": bp.area, "t": tw, "grade": g["grade"], "tube": true }));
        desc.insert("gusset".into(), json!({ "t": pnum(&p, "tp"), "grade": plate_grade }));
        desc.insert("knife".into(), json!({ "a": a, "L": w_knife.unwrap_or(4.0 * pnum(&p, "lap")) }));
        desc.insert("weld".into(), sup);
        return json!({ "note": note, "desc": Value::Object(desc) });
    }
    let n = pnum(&p, "bolts").round().max(1.0);
    let b_gauge = pnum(&p, "braceGauge");
    let e2 = if b_gauge > 0.0 { b_gauge } else { bp.b() / 2.0 };
    desc.insert("n".into(), json!(n));
    desc.insert("p1".into(), json!(pnum(&p, "bracePitch")));
    desc.insert("e1".into(), json!(pnum(&p, "braceEdge")));
    desc.insert("e2".into(), json!(e2));
    desc.insert("brace".into(), json!({ "A": bp.area, "t": bp.t(), "grade": g["grade"] }));
    desc.insert("gusset".into(), json!({ "t": pnum(&p, "tp"), "grade": plate_grade, "e1": pnum(&p, "braceEdge") }));
    desc.insert("weld".into(), sup);
    json!({ "note": note, "desc": Value::Object(desc) })
}
/// `checkOne(state, conn, built, forces, na)`: one connection with forces in kN / kN tension + / kNm.
pub fn check_one(state: &Value, conn: &Value, built: Option<&crate::build::Built>, forces: &Value, na: Option<&Value>) -> Value {
    let j = joint_desc(state, conn, built);
    let d = design_of(state);
    let na_use = na.cloned().unwrap_or_else(|| d.pointer("/na/steel").cloned().unwrap_or(json!({})));
    if let Some(skip) = j.get("skip").and_then(Value::as_str) {
        return json!({
            "ok": true, "checked": false, "rows": [], "governing": Value::Null,
            "notes": [if skip == "needsEN" { "needsEN" } else { "geometry" }],
            "needsEN": skip == "needsEN", "why": j.get("why"), "skip": skip
        });
    }
    let nmm = |k: &str| crate::js::num(forces.get(k)) * 1000.0;
    let mut f = json!({ "VEd": nmm("VEd"), "NEd": nmm("NEd"), "MEd": nmm("MEd") });
    if conn.get("type").and_then(Value::as_str) == Some("baseplate") {
        f["NEd"] = json!(-nmm("NEd"));
    }
    let mut r = crate::frame_joint_en::check_connection(j.get("desc").unwrap_or(&Value::Null), &f, Some(&na_use));
    if let Some(notes) = r.get_mut("notes").and_then(Value::as_array_mut) {
        for k in j.get("note").and_then(Value::as_array).into_iter().flatten() {
            if let Some(s) = k.as_str() {
                notes.push(json!(format!("info.{s}")));
            }
        }
    }
    r["type"] = conn.get("type").cloned().unwrap_or(Value::Null);
    r
}
/// `endOf(state, frame, conn)` (frame as JSON: `parts` map id → [{ k, ... }]).
pub fn end_of(state: &Value, frame: &Value, conn: &Value) -> Value {
    let ty = conn.get("type").and_then(Value::as_str).unwrap_or("");
    let piece = |id: &str, which: &str| -> Value {
        let Some(list) = frame.pointer(&format!("/parts/{id}")).and_then(Value::as_array).filter(|a| !a.is_empty()) else {
            return Value::Null;
        };
        let q = if which == "start" { list.first() } else { list.last() }.cloned().unwrap_or(Value::Null);
        json!({ "k": q.get("k"), "end": if which == "start" { "i" } else { "j" } })
    };
    if ty == "sheartab" || ty == "endplate" {
        return piece(
            &crate::js::string_of(conn.get("beam")),
            if conn.get("end").and_then(Value::as_str) == Some("start") { "start" } else { "end" },
        );
    }
    if ty == "gusset" {
        return piece(
            &crate::js::string_of(conn.get("brace")),
            if conn.get("end").and_then(Value::as_str) == Some("start") { "start" } else { "end" },
        );
    }
    if ty == "baseplate" {
        let cid = crate::js::string_of(conn.get("column"));
        let Some(m) = member_by_id(state, &cid) else { return Value::Null };
        let z0 = m.pointer("/start/2").and_then(Value::as_f64).unwrap_or(0.0);
        let z1 = m.pointer("/end/2").and_then(Value::as_f64).unwrap_or(0.0);
        return piece(&cid, if z0 <= z1 { "start" } else { "end" });
    }
    Value::Null
}
/// `endForces(sol, comboId, at)`: forces at a member end (kN, kN tension +, kNm).
pub fn end_forces(sol: &Value, combo_id: &str, at: &Value) -> Value {
    let r = sol.pointer(&format!("/results/combo:{combo_id}"));
    let Some(r) = r else { return Value::Null };
    let ends = r.get("ends").and_then(Value::as_array).cloned().unwrap_or_default();
    let k = at.get("k").and_then(Value::as_u64).unwrap_or(0) as usize;
    let j_end = at.get("end").and_then(Value::as_str) == Some("j");
    let base = 12 * k + if j_end { 6 } else { 0 };
    let e: Vec<f64> = (0..6).map(|i| ends.get(base + i).and_then(Value::as_f64).unwrap_or(0.0)).collect();
    let nt = if j_end { e[0] } else { -e[0] };
    json!({ "VEd": (e[1] * e[1] + e[2] * e[2]).sqrt() / 1000.0, "NEd": nt / 1000.0, "MEd": (e[4] * e[4] + e[5] * e[5]).sqrt() / 1e6 })
}
/// `checkAll(state, built, frame, sol, na)`: every connection against each strength combination (worst kept).
pub fn check_all(state: &Value, built: Option<&crate::build::Built>, frame: &Value, sol: &Value, na: Option<&Value>) -> Vec<Value> {
    if sol.get("ok").and_then(Value::as_bool) != Some(true) {
        return vec![];
    }
    let strength: Vec<Value> = frame
        .get("model")
        .and_then(|m| m.get("combos"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|c| {
            c.get("limit").and_then(Value::as_str) == Some("strength")
                && sol.pointer(&format!("/results/combo:{}", crate::js::string_of(c.get("id")))).is_some()
        })
        .cloned()
        .collect();
    let mut out = Vec::new();
    for conn in state.get("connections").and_then(Value::as_array).into_iter().flatten() {
        let ty = conn.get("type").and_then(Value::as_str).unwrap_or("");
        let mut row = json!({
            "conn": conn.get("id"), "type": ty, "status": "not-checked", "util": Value::Null, "combo": "",
            "comboName": "", "forces": Value::Null, "result": Value::Null, "notes": []
        });
        let at = end_of(state, frame, conn);
        if at.is_null() || strength.is_empty() {
            let r = check_one(state, conn, built, &json!({ "VEd": 0.0 }), na);
            row["result"] = r.clone();
            row["notes"] = r.get("notes").cloned().unwrap_or(json!([]));
            row["status"] = json!(if r.get("needsEN").and_then(Value::as_bool) == Some(true) { "needs-en" } else { "not-checked" });
            if at.is_null() {
                if let Some(a) = row.get_mut("notes").and_then(Value::as_array_mut) {
                    a.push(json!("notInAnalysis"));
                }
            }
            out.push(row);
            continue;
        }
        let mut worst: Option<(Value, Value, Value, f64)> = None;
        for cb in &strength {
            let cb_id = crate::js::string_of(cb.get("id"));
            let ff = end_forces(sol, &cb_id, &at);
            if ff.is_null() {
                continue;
            }
            let v = ff["VEd"].as_f64().unwrap_or(0.0);
            let n = ff["NEd"].as_f64().unwrap_or(0.0);
            let m = ff["MEd"].as_f64().unwrap_or(0.0);
            let f = if ty == "sheartab" {
                json!({ "VEd": v, "NEd": 0.0, "MEd": 0.0 })
            } else if ty == "endplate" {
                json!({ "VEd": v, "NEd": 0.0, "MEd": if m * 1e6 > 1e5 { m } else { 0.0 } })
            } else if ty == "baseplate" {
                json!({ "VEd": v, "NEd": n, "MEd": m })
            } else {
                json!({ "VEd": 0.0, "NEd": n, "MEd": 0.0 })
            };
            let r = check_one(state, conn, built, &f, na);
            if r.get("checked").and_then(Value::as_bool) != Some(true) {
                worst = Some((r, f, cb.clone(), 0.0));
                break;
            }
            let u = r.pointer("/governing/ratio").and_then(Value::as_f64).unwrap_or(0.0);
            if worst.as_ref().is_none_or(|w| u > w.3) {
                worst = Some((r, f, cb.clone(), u));
            }
        }
        let Some((r, f, cb, u)) = worst else {
            out.push(row);
            continue;
        };
        row["result"] = r.clone();
        row["notes"] = r.get("notes").cloned().unwrap_or(json!([]));
        row["forces"] = f;
        row["combo"] = cb.get("id").cloned().unwrap_or(json!(""));
        row["comboName"] = cb.get("name").cloned().unwrap_or(json!(""));
        if r.get("checked").and_then(Value::as_bool) == Some(true) {
            row["util"] = json!(u);
            row["status"] = json!(if u > 1.0 { "fail" } else { "ok" });
        } else {
            row["status"] = json!(if r.get("needsEN").and_then(Value::as_bool) == Some(true) { "needs-en" } else { "not-checked" });
        }
        out.push(row);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn joint_check_helpers() {
        let f = typed_forces(&json!({ "params": { "forceV": "10", "forceN": "5", "forceNc": 0, "forceM": "2" } }));
        assert_eq!(f["VEd"].as_f64(), Some(10.0));
        assert_eq!(f["NEd"].as_f64(), Some(5.0));
        assert_eq!(f["MEd"].as_f64(), Some(2.0));
        let f = typed_forces(&json!({ "params": { "forceV": 10, "forceN": 5, "forceNc": 1, "forceM": 2 } }));
        assert_eq!(f["NEd"].as_f64(), Some(-5.0));
        let ev = en_values(&json!({ "analysis": { "design": { "code": "en", "grade": "S355" } } }));
        assert_eq!(ev["boltClass"], json!("8.8"));
        assert_eq!(ev["grade"], json!("8.8"));
        assert_eq!(ev["plateGrade"], json!("S355"));
        let ev = en_values(&json!({}));
        assert_eq!(ev["plateGrade"], json!("S355"));
        let d = design_of(&json!({ "analysis": { "design": { "code": "asce-aisc", "grade": "A992" } } }));
        assert_eq!(d["code"], json!("asce-aisc"));
        assert_eq!(d["grade"], json!("A992"));
        assert_eq!(d["ky"].as_f64(), Some(1.0));
        assert_eq!(d["deflLimit"].as_f64(), Some(360.0));
        assert_eq!(d["torsionFree"], json!(true));
        assert_eq!(d["na"]["steel"]["gammaM2"].as_f64(), Some(1.25));
        let state = json!({
            "members": [{ "id": "m1", "type": "beam", "profile": "W16x26", "material": "S355", "start": [0,0,0], "end": [4000,0,0] }],
            "profiles": [], "analysis": { "design": { "code": "en", "grade": "S355" } }
        });
        let conn = json!({
            "id": "j1", "type": "sheartab", "beam": "m1", "end": "end",
            "params": {
                "boltClass": "8.8", "plateGrade": "S355", "boltD": 20, "hole": 22, "rows": 2, "pitch": 60,
                "edge": 40, "ev": 0, "eh": 100, "gap": 50, "width": 120, "tp": 10, "weld": 6
            }
        });
        let jd = joint_desc(&state, &conn, None);
        assert_eq!(jd["note"], json!([]));
        assert_eq!(jd["desc"]["type"], json!("sheartab"));
        assert_eq!(jd["desc"]["boltClass"], json!("8.8"));
        assert_eq!(jd["desc"]["d"].as_f64(), Some(20.0));
        assert_eq!(jd["desc"]["d0"].as_f64(), Some(22.0));
        assert_eq!(jd["desc"]["n"].as_f64(), Some(2.0));
        assert_eq!(jd["desc"]["p1"].as_f64(), Some(60.0));
        assert_eq!(jd["desc"]["plate"]["t"].as_f64(), Some(10.0));
        assert_eq!(jd["desc"]["plate"]["h"].as_f64(), Some(140.0));
        assert_eq!(jd["desc"]["plate"]["e"].as_f64(), Some(100.0));
        assert_eq!(jd["desc"]["plate"]["e1"].as_f64(), Some(40.0));
        assert_eq!(jd["desc"]["plate"]["e2"].as_f64(), Some(20.0));
        assert!((jd["desc"]["plate"]["a"].as_f64().unwrap_or(0.0) - 4.242640687119285).abs() < 1e-12);
        assert_eq!(jd["desc"]["web"]["t"].as_f64(), Some(6.35));
        assert!((jd["desc"]["web"]["e1"].as_f64().unwrap_or(0.0) - 160.62699999999998).abs() < 1e-9);
        assert_eq!(jd["desc"]["web"]["e2"].as_f64(), Some(50.0));
        assert_eq!(jd["desc"]["web"]["grade"], json!("S355"));
        let r = check_one(&state, &conn, None, &json!({ "VEd": 100.0, "NEd": 0.0, "MEd": 0.0 }), None);
        assert_eq!(r["type"], json!("sheartab"));
        assert_eq!(r["checked"], json!(true));
        assert_eq!(r["ok"], json!(false));
        assert_eq!(r["rows"].as_array().map_or(0, Vec::len), 9);
        assert_eq!(r["rows"][0]["id"], json!("boltShear"));
    }
}
