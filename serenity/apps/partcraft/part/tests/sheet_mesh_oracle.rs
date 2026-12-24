//! The Node oracle for slice 1/5 of sheet-mesh.js (the maps, clipping, section polygons, the sheet state and the edge
//! finders): `tests/asm_sheet_mesh_oracle.mjs` prints the FNV-1a 64 hash of each group compared here.

use cc_part::sheet_mesh as SM;
use cc_part::spline::P2;
use cc_part::{js, jv};
use serde_json::Value;
use std::collections::HashMap;

fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}
fn check(bad: &mut Vec<String>, name: &str, v: &Value, want: &str) {
    let got = fnv(&jv::stringify(v));
    if got != want {
        bad.push(format!("{name}: {got} != {want}"));
    }
}
fn obj(pairs: Vec<(&str, Value)>) -> Value {
    jv::obj(pairs)
}
fn arr(items: Vec<Value>) -> Value {
    Value::Array(items)
}
fn s(x: &str) -> Value {
    Value::String(x.to_string())
}
fn n(x: f64) -> Value {
    jv::num(x)
}
fn loop_json(l: &[P2]) -> Value {
    arr(l.iter().map(|q| jv::pt2(*q)).collect())
}
fn loops_json(loops: &[Vec<P2>]) -> Value {
    arr(loops.iter().map(|l| loop_json(l)).collect())
}
fn res(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => obj(vec![("error", s(&e))]),
    }
}
fn strings(xs: &[&str]) -> Value {
    arr(xs.iter().map(|x| s(x)).collect())
}

const PI: f64 = core::f64::consts::PI;

fn mk_st(pieces: Vec<Value>) -> Value {
    obj(vec![
        ("baseId", s("b1")),
        ("kind", s("plate")),
        ("t", n(2.0)),
        ("r", n(1.5)),
        ("k", n(0.44)),
        ("table", Value::Null),
        ("pieces", arr(pieces)),
        ("flanges", obj(vec![])),
        ("notes", arr(vec![])),
    ])
}

fn panel_p() -> Value {
    obj(vec![
        ("k", s("panel")),
        ("id", s("p0")),
        ("feat", s("b1")),
        ("o", jv::pt3([0.0, 0.0, 0.0])),
        ("x", jv::pt3([1.0, 0.0, 0.0])),
        ("y", jv::pt3([0.0, 1.0, 0.0])),
        ("nB", jv::pt3([0.0, 0.0, 1.0])),
        ("aUp", Value::Bool(true)),
        ("region", loops_json(&[vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]]])),
        ("flat", obj(vec![("fo", jv::pt2([0.0, 0.0])), ("fx", jv::pt2([1.0, 0.0])), ("fy", jv::pt2([0.0, 1.0]))])),
    ])
}

fn panel_p_with(o: [f64; 3], n_b: [f64; 3]) -> Value {
    let mut p = panel_p();
    jv::set(&mut p, "o", jv::pt3(o));
    jv::set(&mut p, "nB", jv::pt3(n_b));
    p
}

#[test]
fn sheet_mesh_slice1_matches_the_js_under_node() {
    let mut out = serde_json::Map::new();

    // ---------------------------------------------------------------- the maps
    let p1 = serde_json::json!({"o": [1, 2, 3], "x": [1, 0, 0], "y": [0, 1, 0], "nB": [0, 0, 1], "flat": {"fo": [0.5, -1], "fx": [1, 0], "fy": [0, 1]}});
    let p2 = serde_json::json!({"o": [-2, 0.5, 4], "x": [0, 1, 0], "y": [0, 0, 1], "nB": [1, 0, 0], "flat": {"fo": [10, 20], "fx": [0, -1], "fy": [1, 0]}});
    let maps = obj(vec![
        ("rmin", n(SM::RMIN)),
        ("minGap", arr(vec![0.5, 1.0, 2.0, 10.0, 0.01].iter().map(|&th| n(SM::min_gap(th))).collect())),
        (
            "panelLocal",
            arr(vec![
                jv::pt3(SM::panel_local(&p1, [2.0, 4.0, 5.0])),
                jv::pt3(SM::panel_local(&p2, [0.0, 2.0, 6.0])),
                jv::pt3(SM::panel_local(&p1, [1.0, 2.0, 3.0])),
                jv::pt3(SM::panel_local(&p2, [-2.0, 0.5, 4.0])),
            ]),
        ),
        (
            "panelPoint",
            arr(vec![
                jv::pt3(SM::panel_point(&p1, 1.5, -2.5, 0.0)),
                jv::pt3(SM::panel_point(&p1, 1.0, 2.0, 3.0)),
                jv::pt3(SM::panel_point(&p2, 2.0, 3.0, 4.0)),
                jv::pt3(SM::panel_point(&p2, 0.0, 0.0, 0.0)),
            ]),
        ),
        (
            "panelFlat",
            arr(vec![
                jv::pt2(SM::panel_flat(&p1, 1.5, -2.5)),
                jv::pt2(SM::panel_flat(&p2, 2.0, 3.0)),
                jv::pt2(SM::panel_flat(&p1, 0.0, 0.0)),
            ]),
        ),
        ("flatOf", arr(vec![jv::pt2(SM::flat_of(&p1, [2.0, 4.0, 5.0])), jv::pt2(SM::flat_of(&p2, [0.0, 2.0, 6.0]))])),
        (
            "linOf",
            arr(vec![
                jv::pt2(SM::lin_of(&p1, [1.0, 0.0, 0.0])),
                jv::pt2(SM::lin_of(&p1, [0.0, 1.0, 0.0])),
                jv::pt2(SM::lin_of(&p2, [0.0, 0.0, 1.0])),
                jv::pt2(SM::lin_of(&p2, [1.0, 0.0, 0.0])),
            ]),
        ),
        (
            "secOfStraight",
            arr(vec![
                jv::pt3(SM::sec_of(&serde_json::json!({"o": [0, 0, 0], "e": [1, 0, 0], "u": [0, 1, 0], "v": [0, 0, 1]}), [3.0, 4.0, 5.0])),
                jv::pt3(SM::sec_of(
                    &serde_json::json!({"o": [1, -1, 2], "e": [0, 0, 1], "u": [1, 0, 0], "v": [0, -1, 0]}),
                    [5.0, 2.0, 9.0],
                )),
            ]),
        ),
        (
            "secOfArc",
            arr(vec![
                jv::pt3(SM::sec_of(
                    &serde_json::json!({"arc": true, "o": [0, 0, 0], "v": [0, 0, 1], "a0": [1, 0, 0], "R": 5, "sg": 1}),
                    [5.0 * js::cos(0.5), 5.0 * js::sin(0.5), 2.0],
                )),
                jv::pt3(SM::sec_of(
                    &serde_json::json!({"arc": true, "o": [0, 0, 0], "v": [0, 0, 1], "a0": [1, 0, 0], "R": 5, "sg": 1}),
                    [3.0, 0.0, 0.0],
                )),
                jv::pt3(SM::sec_of(
                    &serde_json::json!({"arc": true, "o": [0, 0, 0], "v": [0, 0, 1], "a0": [1, 0, 0], "R": 5, "sg": -1}),
                    [7.0 * js::cos(-0.2), 7.0 * js::sin(-0.2), -1.5],
                )),
                jv::pt3(SM::sec_of(
                    &serde_json::json!({"arc": true, "o": [1, 2, 3], "v": [0, 1, 0], "a0": [0, 0, 1], "R": 4, "sg": 1}),
                    [1.0 + 3.0 * js::sin(1.1), 2.0 + 1.0, 3.0 + 3.0 * js::cos(1.1)],
                )),
            ]),
        ),
        ("secDirs", {
            let dir = |sec: Value, t: f64| {
                let (u, v) = SM::sec_dirs(&sec, t);
                arr(vec![jv::pt3(u), jv::pt3(v)])
            };
            arr(vec![
                dir(serde_json::json!({"o": [0, 0, 0], "e": [1, 0, 0], "u": [0, 1, 0], "v": [0, 0, 1]}), 1.5),
                dir(serde_json::json!({"arc": true, "o": [0, 0, 0], "v": [0, 0, 1], "a0": [1, 0, 0], "R": 5, "sg": 1}), 0.5),
                dir(serde_json::json!({"arc": true, "o": [0, 0, 0], "v": [0, 0, 1], "a0": [1, 0, 0], "R": 5, "sg": 1}), 0.0),
                dir(serde_json::json!({"arc": true, "o": [1, 2, 3], "v": [0, 1, 0], "a0": [0, 0, 1], "R": 4, "sg": -1}), 1.1),
            ])
        }),
        (
            "bendFlat",
            arr(vec![
                jv::pt2(SM::bend_flat(&serde_json::json!({"fo": [1, 2], "fs": [1, 0], "fd": [0, 1]}), 3.0, -4.0)),
                jv::pt2(SM::bend_flat(&serde_json::json!({"fo": [1, 2], "fs": [0, 1], "fd": [-1, 0]}), 0.5, 2.5)),
                jv::pt2(SM::bend_flat(
                    &serde_json::json!({"arc": true, "fc": [0, 0], "fa0": [1, 0], "fa1": [0, 1], "R": 5, "sg": -1}),
                    0.5,
                    1.5,
                )),
                jv::pt2(SM::bend_flat(
                    &serde_json::json!({"arc": true, "fc": [10, -2], "fa0": [0, 1], "fa1": [-1, 0], "R": 3, "sg": 1}),
                    1.2,
                    -0.5,
                )),
            ]),
        ),
        (
            "faceARadius",
            arr(vec![
                n(SM::face_a_radius(&serde_json::json!({"r3": 2, "aIsV": true}), 1.5)),
                n(SM::face_a_radius(&serde_json::json!({"r3": 2, "aIsV": false}), 1.5)),
                n(SM::face_a_radius(&serde_json::json!({"r3": 2.4, "aIsV": true}), 2.0)),
                n(SM::face_a_radius(&serde_json::json!({"r3": 0, "aIsV": false}), 0.4)),
            ]),
        ),
    ]);
    out.insert("maps".into(), maps);

    // ---------------------------------------------------------------- the small geometry
    let sq: Vec<P2> = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let cw: Vec<P2> = vec![[0.0, 0.0], [0.0, 10.0], [10.0, 10.0], [10.0, 0.0]];
    let tri: Vec<P2> = vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
    let inner: Vec<P2> = vec![[3.0, 3.0], [7.0, 3.0], [7.0, 7.0], [3.0, 7.0]];
    let rev = |l: &[P2]| -> Vec<P2> { l.iter().rev().copied().collect() };
    let clip = obj(vec![
        (
            "signedArea",
            arr(vec![
                n(SM::signed_area(&sq)),
                n(SM::signed_area(&cw)),
                n(SM::signed_area(&tri)),
                n(SM::signed_area(&[[0.0, 0.0], [1.0, 1.0]])),
                n(SM::signed_area(&[])),
            ]),
        ),
        ("ccw", arr(vec![loop_json(&SM::ccw(&sq)), loop_json(&SM::ccw(&cw)), loop_json(&SM::ccw(&tri))])),
        ("areaOfLoop", arr(vec![n(SM::area_of_loop(&sq)), n(SM::area_of_loop(&cw)), n(SM::area_of_loop(&[[0.0, 0.0], [1.0, 1.0]]))])),
        (
            "areaOf",
            arr(vec![
                n(SM::area_of(&[sq.clone()])),
                n(SM::area_of(&[cw.clone()])),
                n(SM::area_of(&[sq.clone(), inner.clone()])),
                n(SM::area_of(&[inner.clone()])),
                n(SM::area_of(&[rev(&sq), rev(&inner)])),
            ]),
        ),
        (
            "clipLoops",
            arr(vec![
                loops_json(&SM::clip_loops(&[sq.clone()], 1.0, 0.0, 5.0)),
                loops_json(&SM::clip_loops(&[sq.clone()], 0.0, 1.0, 5.0)),
                loops_json(&SM::clip_loops(&[sq.clone()], 1.0, 1.0, 10.0)),
                loops_json(&SM::clip_loops(&[sq.clone()], -1.0, 0.0, -2.0)),
                loops_json(&SM::clip_loops(&[sq.clone()], 1.0, 0.0, 20.0)),
                loops_json(&SM::clip_loops(&[sq.clone()], 1.0, 0.0, -5.0)),
                loops_json(&SM::clip_loops(&[tri.clone(), cw.clone()], 1.0, 0.0, 2.0)),
                loops_json(&SM::clip_loops(&[sq.clone(), inner.clone()], 0.0, 1.0, 5.0)),
                loops_json(&SM::clip_loops(&[sq.clone()], 1.0, -1.0, 0.0)),
                loops_json(&SM::clip_loops(&[], 1.0, 0.0, 5.0)),
            ]),
        ),
        ("clipKeep", {
            let cl = |pairs: Vec<(&str, f64)>| -> Value {
                let mut o = jv::obj(vec![]);
                for (k, x) in pairs {
                    jv::set(&mut o, k, n(x));
                }
                o
            };
            arr(vec![
                loops_json(&SM::clip_keep(&[sq.clone()], &cl(vec![("na", 1.0), ("nb", 0.0), ("c", 5.0)]))),
                loops_json(&SM::clip_keep(&[sq.clone()], &cl(vec![("na", 0.0), ("nb", 1.0), ("c", 3.0)]))),
                loops_json(&SM::clip_keep(
                    &[sq.clone()],
                    &cl(vec![("na", 1.0), ("nb", 0.0), ("c", 2.0), ("ta", 0.0), ("tb", 1.0), ("t0", 3.0), ("t1", 7.0), ("w", 2.0)]),
                )),
                loops_json(&SM::clip_keep(
                    &[sq.clone()],
                    &cl(vec![("na", 1.0), ("nb", 0.0), ("c", 2.0), ("ta", 0.0), ("tb", 1.0), ("t0", 3.0), ("t1", 7.0), ("w", 0.0)]),
                )),
                loops_json(&SM::clip_keep(
                    &[sq.clone()],
                    &cl(vec![("na", 0.0), ("nb", 1.0), ("c", 4.0), ("ta", 1.0), ("tb", 0.0), ("t0", 2.0), ("t1", 6.0), ("w", 1.5)]),
                )),
                loops_json(&SM::clip_keep(
                    &[tri.clone()],
                    &cl(vec![("na", 1.0), ("nb", 1.0), ("c", 10.0), ("ta", 1.0), ("tb", -1.0), ("t0", 0.0), ("t1", 5.0), ("w", 2.0)]),
                )),
                loops_json(&SM::clip_keep(
                    &[sq.clone()],
                    &cl(vec![("na", 1.0), ("nb", 0.0), ("c", 0.0), ("ta", 0.0), ("tb", 1.0), ("t0", 0.0), ("t1", 10.0), ("w", 100.0)]),
                )),
            ])
        }),
        (
            "nearLoops",
            arr(vec![
                Value::Bool(SM::near_loops(&[sq.clone()], [5.0, 0.0], 1e-6)),
                Value::Bool(SM::near_loops(&[sq.clone()], [5.0, 0.001], 0.01)),
                Value::Bool(SM::near_loops(&[sq.clone()], [5.0, 0.001], 1e-4)),
                Value::Bool(SM::near_loops(&[sq.clone()], [5.0, 5.0], 1.0)),
                Value::Bool(SM::near_loops(&[sq.clone()], [10.0, 10.0], 1e-9)),
                Value::Bool(SM::near_loops(&[sq.clone()], [-1.0, 0.0], 1.5)),
                Value::Bool(SM::near_loops(&[sq.clone(), tri.clone()], [1.0, 9.0], 0.5)),
                Value::Bool(SM::near_loops(&[], [0.0, 0.0], 1.0)),
            ]),
        ),
        ("rect", arr(vec![loops_json(&SM::rect(0.0, 2.0, 3.0, 5.0)), loops_json(&SM::rect(-1.0, 1.0, -2.0, 2.0))])),
    ]);
    out.insert("clip".into(), clip);

    // ---------------------------------------------------------------- the section polygons
    let sections = obj(vec![
        (
            "segCount",
            arr(vec![
                n(SM::seg_count(0.5, 64.0)),
                n(SM::seg_count(PI, 64.0)),
                n(SM::seg_count(2.0 * PI, 64.0)),
                n(SM::seg_count(PI, 8.0)),
                n(SM::seg_count(-1.2, 64.0)),
                n(SM::seg_count(0.0, 64.0)),
                n(SM::seg_count(8.0 * PI, 120.0)),
            ]),
        ),
        (
            "cutSection",
            arr(vec![
                loop_json(&SM::cut_section(2.0, 1.5, 1.2, 10.0, 6, 1.0)),
                loop_json(&SM::cut_section(2.0, 1.5, PI / 2.0, 0.0, 4, 0.5)),
                loop_json(&SM::cut_section(0.5, 2.0, 2.4, 5.0, 8, 2.0)),
            ]),
        ),
        (
            "sectionPoly",
            arr(vec![
                loop_json(&SM::section_poly(2.0, 1.5, 1.2, 10.0, 6, 0.002)),
                loop_json(&SM::section_poly(2.0, 1.5, PI / 2.0, 0.0, 4, 0.002)),
                loop_json(&SM::section_poly(0.5, 2.0, 2.4, 5.0, 8, 0.001)),
                loop_json(&SM::section_poly(2.0, 1.5, -0.4, 3.0, 0, 0.002)),
            ]),
        ),
    ]);
    out.insert("sections".into(), sections);

    // ---------------------------------------------------------------- the state
    let feat = |id: &str, ty: &str| serde_json::json!({"id": id, "type": ty, "name": id});
    let f_base = feat("b1", "sheetbase");
    let sheet_feature = serde_json::json!({"id": "b1", "t": 2, "r": 1.5, "k": 0.44, "table": null});
    let new_state = arr(vec![
        SM::new_state(&f_base, "plate", &sheet_feature),
        SM::new_state(&f_base, "bent", &serde_json::json!({"id": "b1", "t": 2, "r": 1.5, "k": 0.44, "table": {"kind": "k", "rows": []}})),
        SM::new_state(&f_base, "converted", &serde_json::json!({"t": 1, "r": 0, "k": 0})),
    ]);
    out.insert("newState".into(), new_state);

    let f0 = feat("sk", "sketch");
    let b1 = feat("b1", "sheetbase");
    let x1 = feat("x1", "extrude");
    let fl1 = feat("fl1", "sheetflange");
    let b2 = feat("b2", "sheetbase");
    let fl2 = feat("fl2", "sheetflange");
    let part1 = serde_json::json!({"features": [f0.clone(), b1.clone(), x1.clone(), fl1.clone(), b2.clone(), fl2.clone()]});
    let st1 = SM::new_state(&b1, "plate", &sheet_feature);
    let st_other = SM::new_state(&b2, "plate", &sheet_feature);
    let mut st_abs = st_other.clone();
    jv::set(&mut st_abs, "baseId", s("zz"));
    jv::set(&mut st_abs, "absorbed", arr(vec![s("b1"), s("b2")]));
    let m = |pairs: Vec<(&str, Value)>| -> HashMap<String, Value> { pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect() };
    let ok = |status: &str| obj(vec![("status", s(status))]);
    let sm_a = m(vec![("b1", st1.clone()), ("fl1", st1.clone()), ("b2", st_other.clone()), ("fl2", st_abs.clone())]);
    let rs_a = m(vec![("b1", ok("ok")), ("fl1", ok("ok")), ("b2", ok("ok")), ("fl2", ok("ok"))]);
    let sm_err = m(vec![("b1", st1.clone()), ("fl1", st1.clone())]);
    let rs_err = m(vec![("b1", ok("error")), ("fl1", ok("ok"))]);
    let sm_nost = m(vec![("b2", st_other.clone())]);
    let rs_nost = m(vec![("b1", ok("ok")), ("b2", ok("ok")), ("fl2", ok("ok"))]);
    let sm_supp = m(vec![("b1", st1.clone())]);
    let rs_supp = m(vec![("b1", ok("ok"))]);
    let sm_empty = m(vec![("b1", st1.clone()), ("fl1", st1.clone())]);
    let rs_empty = m(vec![("b1", ok("ok")), ("fl1", ok("ok"))]);
    let part_supp = serde_json::json!({"features": [serde_json::json!({"id": "b1", "type": "sheetbase", "name": "b1", "suppressed": true}), fl1.clone()]});
    let state_for = arr(vec![
        res(SM::state_for(&part1, &sm_a, &rs_a, &fl1)),
        res(SM::state_for(&part1, &sm_a, &rs_a, &fl2)),
        res(SM::state_for(&part1, &sm_a, &rs_a, &b2)),
        res(SM::state_for(&part1, &sm_a, &rs_a, &f0)),
        res(SM::state_for(&part1, &sm_err, &rs_err, &fl1)),
        res(SM::state_for(&part1, &sm_err, &rs_err, &b1)),
        res(SM::state_for(&part1, &sm_nost, &rs_nost, &fl1)),
        res(SM::state_for(&part1, &sm_nost, &rs_nost, &fl2)),
        res(SM::state_for(&part_supp, &sm_supp, &rs_supp, &fl1)),
        res(SM::state_for(&part_supp, &sm_empty, &rs_empty, &fl1)),
        res(SM::state_for(&part1, &sm_a, &rs_a, &feat("nope", "sheetflange"))),
    ]);
    out.insert("stateFor".into(), state_for);

    // edit: copies, add ids, note dedupe
    let st_e = serde_json::json!({"baseId": "b1", "kind": "plate", "t": 2, "r": 1.5, "k": 0.44, "table": null,
        "pieces": [{"id": "b1:0", "k": "panel"}], "flanges": {}, "notes": ["x"]});
    let f_e = serde_json::json!({"id": "fl9", "type": "sheetflange", "name": "F"});
    let mut e1 = SM::edit(&st_e, &f_e);
    let pc0 = e1.add(&serde_json::json!({"k": "panel", "o": [0, 0, 0]}));
    let pc1 = e1.add(&serde_json::json!({"k": "bend", "r": 2, "id": "kept"}));
    e1.note("curved");
    e1.note("curved");
    e1.note("x");
    e1.note("straight");
    let mut e2 = SM::edit(&st_e, &serde_json::json!({"id": "z", "type": "sheetflange"}));
    e2.add(&serde_json::json!({"k": "panel"}));
    e2.add(&serde_json::json!({"k": "panel"}));
    let mut keys: Vec<Value> = e1.st.as_object().map(|o| o.keys().map(|k| s(k)).collect()).unwrap_or_default();
    keys.push(s("add"));
    keys.push(s("note"));
    let st_sub = obj(vec![
        ("baseId", e1.st.get("baseId").cloned().unwrap_or(Value::Null)),
        ("kind", e1.st.get("kind").cloned().unwrap_or(Value::Null)),
        ("t", e1.st.get("t").cloned().unwrap_or(Value::Null)),
        ("r", e1.st.get("r").cloned().unwrap_or(Value::Null)),
        ("k", e1.st.get("k").cloned().unwrap_or(Value::Null)),
        ("table", e1.st.get("table").cloned().unwrap_or(Value::Null)),
    ]);
    let edit_out = obj(vec![
        ("keys", arr(keys)),
        ("st", st_sub),
        ("pieces", e1.st.get("pieces").cloned().unwrap_or(Value::Null)),
        ("flanges", e1.st.get("flanges").cloned().unwrap_or(Value::Null)),
        ("notes", e1.st.get("notes").cloned().unwrap_or(Value::Null)),
        ("pc0", pc0),
        ("pc1", pc1),
        (
            "other",
            obj(vec![
                ("pieces", e2.st.get("pieces").cloned().unwrap_or(Value::Null)),
                ("notes", e2.st.get("notes").cloned().unwrap_or(Value::Null)),
            ]),
        ),
        ("orig", st_e.clone()),
    ]);
    out.insert("edit".into(), edit_out);

    // store: the plain state in the map, warnings joined once
    let mut sm_s: HashMap<String, Value> = HashMap::new();
    let mut st_s = SM::edit(&st_e, &f_e);
    st_s.add(&serde_json::json!({"k": "panel"}));
    st_s.note("n1");
    let opt_s = |o: Option<String>| -> Value { o.map_or(Value::Null, Value::String) };
    let stored0 = opt_s(SM::store(&mut sm_s, &f_e, &st_s, &[]));
    let stored = sm_s.get("fl9").cloned().unwrap_or(Value::Null);
    let stored_keys: Vec<Value> = stored.as_object().map(|o| o.keys().map(|k| s(k)).collect()).unwrap_or_default();
    let store_out = arr(vec![
        stored0,
        stored,
        arr(stored_keys),
        opt_s(SM::store(&mut sm_s, &f_e, &st_s, &["a".to_string(), "b".to_string(), "a".to_string()])),
        opt_s(SM::store(&mut sm_s, &serde_json::json!({"id": "q", "type": "sheetflange"}), &st_s, &["x".to_string()])),
        opt_s(SM::store(&mut sm_s, &serde_json::json!({"id": "r", "type": "sheetflange"}), &st_s, &[])),
    ]);
    out.insert("store".into(), store_out);

    // allowance: k factor, own k, own ba, a table hit, a table row missing
    let st_k = serde_json::json!({"t": 2, "r": 1.5, "k": 0.44, "table": null});
    let st_tbl = serde_json::json!({"t": 2, "r": 1.5, "k": 0.44, "table": {"kind": "allowance", "rows": [[2, 1.5, 90, 3.5], [2, 1.5, 45, 1.8], [2, 1.5, 135, 5.1], [3, 1.5, 90, 4.9]]}});
    let st_ded =
        serde_json::json!({"t": 2, "r": 1.5, "k": 0.44, "table": {"kind": "deduction", "rows": [[2, 1.5, 90, 2.2], [2, 1.5, 60, 1.1]]}});
    let st_kk = serde_json::json!({"t": 2, "r": 1.5, "k": 0.44, "table": {"kind": "k", "rows": [[2, 1.5, 90, 0.5]]}});
    let st_kno = serde_json::json!({"t": 2, "r": 1.5, "k": 0.44, "table": {"kind": "k", "rows": [[2, 1.5, 10, 0.5]]}});
    let al = |st: &Value, theta: f64, r: f64, own: Option<Value>| -> Value {
        let mut w: Vec<String> = Vec::new();
        let b = SM::allowance(st, theta, r, &mut w, own.as_ref());
        obj(vec![("b", b), ("w", arr(w.into_iter().map(Value::String).collect()))])
    };
    let allowance_out = arr(vec![
        al(&st_k, PI / 2.0, 1.5, None),
        al(&st_k, PI, 1.5, None),
        al(&st_k, 0.4, 0.4, None),
        al(&st_k, PI / 2.0, 1.5, Some(serde_json::json!({"k": 0.5}))),
        al(&st_k, PI / 2.0, 1.5, Some(serde_json::json!({"ba": 2.4}))),
        al(&st_k, PI / 2.0, 1.5, Some(serde_json::json!({"k": null}))),
        al(&st_k, PI / 2.0, 1.5, None),
        al(&st_tbl, PI / 2.0, 1.5, None),
        al(&st_tbl, 45.0 * PI / 180.0, 1.5, None),
        al(&st_tbl, 100.0 * PI / 180.0, 1.5, None),
        al(&st_tbl, 0.1, 1.5, None),
        al(&st_tbl, 150.0 * PI / 180.0, 1.5, None),
        al(&st_ded, PI / 2.0, 1.5, None),
        al(&st_ded, 60.0 * PI / 180.0, 1.5, None),
        al(&st_ded, PI, 1.5, None),
        al(&st_kk, PI / 2.0, 1.5, None),
        al(&st_kno, PI / 2.0, 1.5, None),
        al(&serde_json::json!({"t": 1.25, "r": 0.5, "k": 0.33, "table": {"kind": "allowance", "rows": []}}), 1.2345, 0.75, None),
    ]);
    out.insert("allowance".into(), allowance_out);

    // ---------------------------------------------------------------- the edges
    let bendy = serde_json::json!({"k": "bend", "id": "b1:1", "parent": "p0", "o": [0, 0, 0], "nB": [0, 0, 1],
        "region": [[[0, 0], [200, 0], [200, 200], [0, 200]]]});
    let st_edges = mk_st(vec![bendy.clone(), panel_p()]);
    let small = |region: Vec<Vec<P2>>| -> Value {
        let mut p = panel_p();
        jv::set(&mut p, "region", loops_json(&region));
        mk_st(vec![p])
    };
    let size_of = arr(vec![
        n(SM::size_of(&st_edges)),
        n(SM::size_of(&mk_st(vec![]))),
        n(SM::size_of(&small(vec![vec![[0.0, 0.0], [0.3, 0.0], [0.3, 0.4], [0.0, 0.4]]]))),
        n(SM::size_of(&small(vec![vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0], [0.0, 1000.0]]]))),
        n(SM::size_of(&small(vec![]))),
        n(SM::size_of(&small(vec![vec![[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]]]))),
    ]);
    out.insert("sizeOf".into(), size_of);

    // panelAt
    let pa = |st: &Value, a: [f64; 3], b: [f64; 3], vv: [f64; 3], uu: [f64; 3]| -> Value {
        match SM::panel_at(st, a, b, vv, uu) {
            Some(r) => obj(vec![("id", r.get("id").cloned().unwrap_or(Value::Null))]),
            None => Value::Null,
        }
    };
    let st_p1 = mk_st(vec![panel_p_with([0.0, 0.0, 10.0], [0.0, 0.0, 1.0])]);
    let st_off = mk_st(vec![panel_p_with([5.0, 5.0, 5.0], [0.0, 0.0, 1.0])]);
    let st_top = mk_st(vec![panel_p_with([0.0, 0.0, 2.0], [0.0, 0.0, -1.0])]);
    let st_down = mk_st(vec![panel_p_with([0.0, 0.0, 0.0], [0.0, 0.0, -1.0])]);
    let st_two = mk_st(vec![panel_p_with([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), panel_p_with([0.0, 0.0, 10.0], [0.0, 0.0, 1.0])]);
    let panel_at_out = arr(vec![
        pa(&st_edges, [20.0, 0.0, 0.0], [80.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
        pa(&st_edges, [20.0, 0.0, 2.0], [80.0, 0.0, 2.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
        pa(&st_edges, [20.0, 0.0, 1.0], [80.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
        pa(&st_edges, [20.0, 10.0, 0.0], [80.0, 10.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
        pa(&st_edges, [20.0, 0.0, 0.0], [80.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
        pa(&st_edges, [20.0, 0.0, 0.0], [80.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        pa(&st_edges, [20.0, 50.0, 0.0], [80.0, 50.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        pa(&st_edges, [20.0, 0.0, 0.0], [80.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        pa(&st_off, [20.0, 5.0, 5.0], [80.0, 5.0, 5.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
        pa(&st_top, [20.0, 0.0, 2.0], [80.0, 0.0, 2.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
        pa(&st_down, [20.0, 0.0, 0.0], [80.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
        pa(&st_two, [20.0, 0.0, 10.0], [80.0, 0.0, 10.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
    ]);
    out.insert("panelAt".into(), panel_at_out);

    // straightEdge
    let face = |name: &str, o: [f64; 3], nn: [f64; 3]| -> Value {
        obj(vec![("name", s(name)), ("type", s("plane")), ("o", jv::pt3(o)), ("n", jv::pt3(nn))])
    };
    let bfaces = arr(vec![
        face("fA", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        face("fB", [0.0, 0.0, 2.0], [0.0, 0.0, 1.0]),
        face("s0", [0.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        face("s1", [0.0, 50.0, 0.0], [0.0, 1.0, 0.0]),
        face("sx", [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        face("sl", [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        obj(vec![("name", s("cyl")), ("type", s("cylinder")), ("o", jv::pt3([0.0, 0.0, 0.0])), ("n", jv::pt3([0.0, 0.0, 1.0]))]),
    ]);
    let b1v = obj(vec![("faces", bfaces.clone()), ("edges", arr(vec![]))]);
    let er_edge = |faces: Vec<&str>, a: [f64; 3], b: [f64; 3]| -> Value {
        let at = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
        obj(vec![("faces", strings(&faces)), ("a", jv::pt3(a)), ("b", jv::pt3(b)), ("at", jv::pt3(at))])
    };
    let short = |r: Result<Value, String>| -> Value {
        match r {
            Ok(mut v) => {
                let id = v.get("panel").and_then(|p| p.get("id")).cloned().unwrap_or(Value::Null);
                jv::set(&mut v, "panel", obj(vec![("id", id)]));
                v
            }
            Err(e) => obj(vec![("error", s(&e))]),
        }
    };
    let st_t = mk_st(vec![panel_p()]);
    let b_no_s0 = obj(vec![
        ("faces", arr(jv::arr(Some(&bfaces)).iter().filter(|f| !jv::is_str(f.get("name"), "s0")).cloned().collect())),
        ("edges", arr(vec![])),
    ]);
    let straight_edge_out = arr(vec![
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fA", "s0"], [20.0, 0.0, 0.0], [80.0, 0.0, 0.0]), false)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fA", "s0"], [20.0, 0.0, 0.0], [80.0, 0.0, 0.0]), true)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fB", "s0"], [20.0, 0.0, 2.0], [80.0, 0.0, 2.0]), false)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fB", "s0"], [20.0, 0.0, 2.0], [80.0, 0.0, 2.0]), true)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["s0", "sx"], [0.0, 10.0, 0.0], [0.0, 40.0, 0.0]), false)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fA", "s1"], [20.0, 50.0, 0.0], [80.0, 50.0, 0.0]), false)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fA", "sl"], [20.0, 0.0, 0.0], [80.0, 0.0, 0.0]), false)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fA", "s0"], [20.0, 0.0, 0.0], [80.0, 0.0, 1.0]), false)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fA", "cyl"], [20.0, 0.0, 0.0], [80.0, 0.0, 0.0]), false)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["nope", "s0"], [20.0, 0.0, 0.0], [80.0, 0.0, 0.0]), false)),
        short(SM::straight_edge(&st_t, &b_no_s0, &er_edge(vec!["fA", "s0"], [20.0, 0.0, 0.0], [80.0, 0.0, 0.0]), false)),
        short(SM::straight_edge(&st_t, &b1v, &er_edge(vec!["fA", "s0"], [20.0, 5.0, 0.0], [80.0, 5.0, 0.0]), false)),
        short(SM::straight_edge(
            &mk_st(vec![panel_p_with([0.0, 0.0, 2.0], [0.0, 0.0, -1.0])]),
            &b1v,
            &er_edge(vec!["fA", "s0"], [20.0, 0.0, 0.0], [80.0, 0.0, 0.0]),
            false,
        )),
    ]);
    out.insert("straightEdge".into(), straight_edge_out);

    // arcEdge
    let ring: Vec<P2> = (0..48)
        .map(|i| {
            let a = 2.0 * PI * (i as f64) / 48.0;
            [10.0 * js::cos(a), 10.0 * js::sin(a)]
        })
        .collect();
    let ring_rev: Vec<P2> = ring.iter().rev().copied().collect();
    let outer: Vec<P2> = vec![[-30.0, -30.0], [30.0, -30.0], [30.0, 30.0], [-30.0, 30.0]];
    let round_piece = |n_b: [f64; 3], o: [f64; 3], region: Vec<Vec<P2>>| -> Value {
        let mut v = obj(vec![
            ("k", s("panel")),
            ("id", s("rp")),
            ("feat", s("b1")),
            ("o", jv::pt3(o)),
            ("x", jv::pt3([1.0, 0.0, 0.0])),
            ("y", jv::pt3([0.0, 1.0, 0.0])),
            ("nB", jv::pt3(n_b)),
            ("aUp", Value::Bool(true)),
            ("flat", obj(vec![("fo", jv::pt2([0.0, 0.0])), ("fx", jv::pt2([1.0, 0.0])), ("fy", jv::pt2([0.0, 1.0]))])),
        ]);
        jv::set(&mut v, "region", loops_json(&region));
        v
    };
    let st_round = mk_st(vec![round_piece([0.0, 0.0, 1.0], [0.0, 0.0, 0.0], vec![outer.clone(), ring_rev.clone()])]);
    let er_arc = |c: [f64; 3], nn: [f64; 3], r: f64, a: [f64; 3], b: [f64; 3], at: [f64; 3]| -> Value {
        obj(vec![
            ("faces", strings(&["rp"])),
            ("a", jv::pt3(a)),
            ("b", jv::pt3(b)),
            ("circ", obj(vec![("c", jv::pt3(c)), ("n", jv::pt3(nn)), ("r", n(r))])),
            ("at", jv::pt3(at)),
        ])
    };
    let pt_on = |r: f64, a: f64| -> [f64; 3] { [r * js::cos(a), r * js::sin(a), 0.0] };
    let c0 = [0.0, 0.0, 0.0];
    let n0 = [0.0, 0.0, 1.0];
    let ae = |st: &Value, er: &Value, flip: bool| -> Value {
        match SM::arc_edge(st, er, flip) {
            Ok(mut v) => {
                let id = v.get("panel").and_then(|p| p.get("id")).cloned().unwrap_or(Value::Null);
                jv::set(&mut v, "panel", obj(vec![("id", id)]));
                v
            }
            Err(e) => obj(vec![("error", s(&e))]),
        }
    };
    let c12 = [1.0, 2.0, 0.0];
    let st_top_round = mk_st(vec![round_piece([0.0, 0.0, -1.0], [0.0, 0.0, 2.0], vec![outer.clone(), ring_rev.clone()])]);
    let st_outer = mk_st(vec![round_piece([0.0, 0.0, 1.0], [0.0, 0.0, 0.0], vec![outer.clone()])]);
    let st_ring_ccw = mk_st(vec![round_piece([0.0, 0.0, 1.0], [0.0, 0.0, 0.0], vec![outer.clone(), ring.clone()])]);
    let arc_edge_out = arr(vec![
        ae(&st_round, &er_arc(c0, n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 0.0), pt_on(10.0, 0.3)), false),
        ae(&st_round, &er_arc(c0, n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 1.0), pt_on(10.0, 0.3)), false),
        ae(&st_round, &er_arc(c0, n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 1.0), pt_on(10.0, 0.3)), true),
        ae(&st_round, &er_arc(c0, n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 4.0), pt_on(10.0, 0.3)), false),
        ae(
            &st_round,
            &er_arc(
                c12,
                n0,
                10.0,
                [1.0 + 10.0 * js::cos(0.0), 2.0 + 10.0 * js::sin(0.0), 0.0],
                [1.0 + 10.0 * js::cos(1.0), 2.0 + 10.0 * js::sin(1.0), 0.0],
                [1.0 + 10.0 * js::cos(0.3), 2.0 + 10.0 * js::sin(0.3), 0.0],
            ),
            false,
        ),
        ae(&st_round, &er_arc(c0, n0, 5.0, pt_on(5.0, 0.0), pt_on(5.0, 1.0), pt_on(5.0, 0.3)), false),
        ae(
            &st_round,
            &er_arc(
                c0,
                n0,
                15.0,
                [15.0, 0.0, 0.0],
                [15.0 * js::cos(1.0), 15.0 * js::sin(1.0), 0.0],
                [15.0 * js::cos(0.3), 15.0 * js::sin(0.3), 0.0],
            ),
            false,
        ),
        ae(&st_round, &er_arc(c0, n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 1.0), pt_on(10.0, 0.3)), false),
        ae(&st_top_round, &er_arc(c0, n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 1.0), pt_on(10.0, 0.3)), false),
        ae(&st_outer, &er_arc(c0, n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 1.0), pt_on(10.0, 0.3)), false),
        ae(&st_ring_ccw, &er_arc(c0, n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 1.0), pt_on(10.0, 0.3)), true),
        ae(&st_round, &er_arc([0.0, 0.0, 2.0], n0, 10.0, pt_on(10.0, 0.0), pt_on(10.0, 1.0), pt_on(10.0, 0.3)), false),
    ]);
    out.insert("arcEdge".into(), arc_edge_out);

    // every group compared
    let mut bad = Vec::new();
    for (name, want) in [
        ("maps", "8cb2f1fe1f50db5e"),
        ("clip", "e2a6188c81ab5f34"),
        ("sections", "3c7e9738ea0c5e83"),
        ("newState", "57b85a94ab87ea65"),
        ("stateFor", "2880eb440fa93b63"),
        ("edit", "00b34374b9b76399"),
        ("store", "28cdaca3e74e83a8"),
        ("allowance", "b234c1606dbf78a8"),
        ("sizeOf", "1711608a9df121de"),
        ("panelAt", "0e51434107d22bbd"),
        ("straightEdge", "6c3c344c9c930ab3"),
        ("arcEdge", "0ab8af440f082564"),
    ] {
        if let Some(v) = out.get(name) {
            check(&mut bad, name, v, want);
        }
    }
    assert!(bad.is_empty(), "sheet_mesh oracle mismatches: {bad:?}");
}
