//! The Node oracle for slice 2/5 of sheet-mesh.js (the solid builders and pickedEdge, with lineage.js and brep.js
//! findEdge/describeName): `tests/asm_sheet_mesh_solids_oracle.mjs` prints the FNV-1a 64 hash of each group compared
//! here. The solid builders run on manifold-3d 3.5.4 in Node and on cc-manifold here.

use cc_manifold::Manifold;
use cc_part::kernel::Ctx;
use cc_part::lineage;
use cc_part::meshfaces::EdgeRec;
use cc_part::sheet_mesh as SM;
use cc_part::{js, jv};
use serde_json::Value;
use std::collections::HashMap;

const PI: f64 = core::f64::consts::PI;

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
fn strings<const N: usize>(xs: [&str; N]) -> Value {
    arr(xs.iter().map(|x| s(x)).collect())
}
fn loop_json(l: &[[f64; 2]]) -> Value {
    arr(l.iter().map(|q| jv::pt2(*q)).collect())
}
fn p3_of(v: Option<&Value>) -> [f64; 3] {
    let a = jv::arr(v);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}
fn r6(x: f64) -> f64 {
    js::fixed_num(x, 6)
}
fn solid_json(m: &Manifold) -> Value {
    let (mn, mx) = m.bounding_box();
    obj(vec![
        ("vol", n(r6(m.volume()))),
        ("area", n(r6(m.surface_area()))),
        ("tri", n(m.num_tri() as f64)),
        ("vert", n(m.num_vert() as f64)),
        ("min", arr(mn.iter().map(|&x| n(r6(x))).collect())),
        ("max", arr(mx.iter().map(|&x| n(r6(x))).collect())),
    ])
}
fn err_val(e: &str) -> Value {
    obj(vec![("error", s(e))])
}
fn res(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => err_val(&e),
    }
}

fn sheet_v() -> Value {
    obj(vec![("id", s("b1")), ("t", n(2.0)), ("r", n(1.5)), ("k", n(0.44)), ("table", Value::Null)])
}
fn panel_v() -> Value {
    obj(vec![
        ("k", s("panel")),
        ("id", s("b1:0")),
        ("feat", s("b1")),
        ("o", jv::pt3([0.0, 0.0, 0.0])),
        ("x", jv::pt3([1.0, 0.0, 0.0])),
        ("y", jv::pt3([0.0, 1.0, 0.0])),
        ("nB", jv::pt3([0.0, 0.0, 1.0])),
        ("aUp", true.into()),
        ("region", arr(vec![loop_json(&[[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]])])),
        ("flat", obj(vec![("fo", jv::pt2([0.0, 0.0])), ("fx", jv::pt2([1.0, 0.0])), ("fy", jv::pt2([0.0, 1.0]))])),
    ])
}
fn arc_panel(nb: [f64; 3], a_up: bool) -> Value {
    obj(vec![
        ("k", s("panel")),
        ("id", s("b1:0")),
        ("feat", s("b1")),
        ("o", jv::pt3([0.0, 0.0, 0.0])),
        ("x", jv::pt3([1.0, 0.0, 0.0])),
        ("y", jv::pt3([0.0, 1.0, 0.0])),
        ("nB", jv::pt3(nb)),
        ("aUp", a_up.into()),
        ("region", arr(vec![loop_json(&[[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]])])),
        ("flat", obj(vec![("fo", jv::pt2([0.0, 0.0])), ("fx", jv::pt2([1.0, 0.0])), ("fy", jv::pt2([0.0, 1.0]))])),
    ])
}
fn f_attach() -> Value {
    obj(vec![("id", s("f2")), ("type", s("sheetflange")), ("name", s("EdgeFlange1"))])
}
fn new_edit(f: &Value) -> SM::Edit {
    let base = obj(vec![("id", s("b1"))]);
    let st = SM::new_state(&base, "plate", &sheet_v());
    SM::edit(&st, f)
}
fn opt_json(v: Option<&Value>) -> Option<[Option<String>; 2]> {
    let v = v.filter(|x| jv::truthy(Some(x)))?;
    let a = jv::arr(Some(v));
    let one = |i: usize| -> Option<String> { a.get(i).filter(|x| jv::truthy(Some(x))).map(|x| js::string_of(Some(x))) };
    Some([one(0), one(1)])
}
fn lines_out(l: Option<[Option<String>; 2]>) -> Value {
    match l {
        None => Value::Null,
        Some([a, b]) => arr(vec![a.map_or(Value::Null, Value::String), b.map_or(Value::Null, Value::String)]),
    }
}

#[test]
fn sheet_mesh_slice2_matches_the_js_under_node() {
    let mut out = serde_json::Map::new();

    // ---------------------------------------------------------------- lineage.js
    let line_cases: [(Option<&str>, Option<&str>); 11] = [
        (None, Some("f1.end/f2.side")),
        (Some("f1.end"), None),
        (Some("f1.end"), Some("f1.end")),
        (Some("f1.end/f2.side"), Some("f1.end/f2.side/f3.side")),
        (Some("f1.end/f2.side"), Some("f1.end/f2.side/f3.side/#2")),
        (Some("f1.end/f2.side/f3.side"), Some("f1.end/f2.side")),
        (Some("f1.end/f2.side"), Some("f1.end/f9.side")),
        (Some("f1.end/f2.side/#2"), Some("f1.end/f2.side")),
        (Some("f1.end/f2.side"), Some("f1.end/f2.side/#2")),
        (Some("f1.end/f2.side/#2"), Some("f1.end/f2.side/#2")),
        (Some(""), Some("f1.end")),
    ];
    out.insert("lineScore".into(), arr(line_cases.iter().map(|&(w, h)| n(lineage::line_score(w, h))).collect()));
    type ES = (Vec<String>, Option<[Option<String>; 2]>, Option<[Option<String>; 2]>);
    let es_cases: [ES; 9] = [
        (vec!["a".into(), "b".into()], None, None),
        (vec!["a".into(), "b".into()], Some([Some("a/x".into()), None]), None),
        (vec!["a".into(), "b".into()], Some([Some("a/x".into()), None]), Some([Some("a/x".into()), None])),
        (vec!["a".into(), "b".into()], Some([Some("a/x".into()), None]), Some([None, Some("a/x".into())])),
        (vec!["a".into(), "a".into()], Some([Some("a/x".into()), None]), Some([None, Some("a/x".into())])),
        (vec!["a".into(), "b".into()], Some([None, Some("b/y".into())]), Some([Some("b/y".into()), None])),
        (vec!["a".into(), "a".into()], Some([Some("a/x".into()), Some("a/y".into())]), Some([Some("a/y".into()), Some("a/x".into())])),
        (vec!["a".into(), "b".into()], Some([Some("a/x".into()), Some("b/y".into())]), Some([Some("a/x".into()), Some("b/y".into())])),
        (
            vec!["a".into(), "b".into()],
            Some([Some("a/x".into()), Some("b/y".into())]),
            Some([Some("a/x/f3/z".into()), Some("b/y/f3/z".into())]),
        ),
    ];
    out.insert(
        "edgeScore".into(),
        arr(es_cases.iter().map(|(faces, rl, hl)| n(lineage::edge_score(faces, rl.as_ref(), hl.as_ref()))).collect()),
    );
    let names_ab = ["a".to_string(), "b".to_string()];
    let names_aa = ["a".to_string(), "a".to_string()];
    out.insert(
        "edgeLines".into(),
        arr(vec![
            lines_out(lineage::edge_lines(Some("a"), None, Some("b"), None, &names_ab)),
            lines_out(lineage::edge_lines(Some("a"), Some("a/x"), Some("b"), None, &names_ab)),
            lines_out(lineage::edge_lines(Some("b"), Some("b/y"), Some("a"), Some("a/x"), &names_ab)),
            lines_out(lineage::edge_lines(Some("a"), Some("a/z"), Some("a"), Some("a/y"), &names_aa)),
            lines_out(lineage::edge_lines(Some("a"), Some("a/y"), Some("a"), Some("a/z"), &names_aa)),
        ]),
    );

    // ---------------------------------------------------------------- prism / sweep
    let part = serde_json::json!({
        "format": "partcraft", "version": 2, "name": "P", "resolution": 64,
        "features": [
            {"id": "f1", "type": "sheetbase", "name": "BaseFlange"},
            {"id": "f2", "type": "sheetflange", "name": "EdgeFlange1"}
        ]
    });
    let mut ctx = Ctx::new(&part);
    let prism_cases = [
        (
            vec![[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 2.0, 3.0],
            -2.0,
            4.0,
        ),
        (vec![[0.0, 0.0], [4.0, 0.0], [2.0, 3.0]], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [-5.0, 1.0, 2.0], 1.0, 3.0),
        (
            vec![[0.0, 0.0], [0.0, 4.0], [5.0, 4.0], [5.0, 0.0]],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, -1.0, 0.0],
            [2.0, 3.0, 4.0],
            0.0,
            5.0,
        ),
    ];
    out.insert(
        "prism".into(),
        arr(prism_cases
            .iter()
            .map(|(poly, x, y, w, o, z0, z1)| {
                let m = SM::prism(&mut ctx, poly, *x, *y, *w, *o, *z0, *z1);
                solid_json(&m)
            })
            .collect()),
    );
    let sec2: Vec<[f64; 2]> = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]];
    let sw1 = SM::sweep(&mut ctx, &sec2, 5.0, &|x, y, i| [x, y * 1.5, i * 2.0], false).map(|m| solid_json(&m));
    let sw2 = SM::sweep(&mut ctx, &sec2, 4.0, &|x, y, i| [x * 0.5 + i, y, i * 2.0 - x], true).map(|m| solid_json(&m));
    out.insert("sweep".into(), arr(vec![res(sw1), res(sw2)]));

    // ---------------------------------------------------------------- miterSolid
    let miter_edge = obj(vec![
        ("S0", jv::pt3([0.0, 0.0, 2.0])),
        ("e", jv::pt3([1.0, 0.0, 0.0])),
        ("u", jv::pt3([0.0, 1.0, 0.0])),
        ("v", jv::pt3([0.0, 0.0, 1.0])),
        ("run", n(40.0)),
    ]);
    let sizes = SM::Sizes { r3: 2.0, th: 1.5, theta: PI / 2.0, l: 10.0, nseg: 8, eps: 0.002, ba: 3.5 };
    let miter_case = |ctx: &mut Ctx, edge: &Value, sz: &SM::Sizes, miter: &SM::Miter| -> Value {
        match SM::miter_solid(ctx, edge, sz, Some(miter)) {
            Ok(r) => {
                obj(vec![("bounds", arr(r.bounds.iter().map(|b| arr(vec![n(b[0]), n(b[1])])).collect())), ("solid", solid_json(&r.solid))])
            }
            Err(e) => err_val(&e),
        }
    };
    let miter_sizes0 = SM::Sizes { l: 0.0, ..sizes };
    let edge_run0 = obj(vec![
        ("S0", jv::pt3([0.0, 0.0, 2.0])),
        ("e", jv::pt3([1.0, 0.0, 0.0])),
        ("u", jv::pt3([0.0, 1.0, 0.0])),
        ("v", jv::pt3([0.0, 0.0, 1.0])),
        ("run", n(0.0)),
    ]);
    out.insert(
        "miter".into(),
        arr(vec![
            miter_case(&mut ctx, &miter_edge, &sizes, &[None, None]),
            miter_case(&mut ctx, &miter_edge, &sizes, &[Some(SM::MiterEnd { tan: 1.0, off: 1.5 }), None]),
            miter_case(
                &mut ctx,
                &miter_edge,
                &sizes,
                &[Some(SM::MiterEnd { tan: -1.0, off: 0.0 }), Some(SM::MiterEnd { tan: 1.0, off: 2.0 })],
            ),
            {
                let m =
                    SM::miter_of(Some(&serde_json::json!([{"tan": 0.5, "off": -1}, {"tan": -0.5, "off": 0.5}]))).unwrap_or([None, None]);
                miter_case(&mut ctx, &miter_edge, &miter_sizes0, &m)
            },
            miter_case(&mut ctx, &edge_run0, &sizes, &[None, None]),
        ]),
    );

    // ---------------------------------------------------------------- attach
    let f = f_attach();
    let attach_edge = obj(vec![
        ("panel", panel_v()),
        ("S0", jv::pt3([0.0, 0.0, 2.0])),
        ("e", jv::pt3([1.0, 0.0, 0.0])),
        ("u", jv::pt3([0.0, 1.0, 0.0])),
        ("v", jv::pt3([0.0, 0.0, 1.0])),
        ("run", n(100.0)),
    ]);
    let attach_case = |ctx: &mut Ctx, opts: &SM::AttachOpts| -> Value {
        let mut ed = new_edit(&f);
        let mut warnings: Vec<String> = Vec::new();
        match SM::attach(ctx, &f, &mut ed, &attach_edge, opts, &mut warnings) {
            Ok(r) => {
                let leg_tool = match &r.leg_tool {
                    Some(lt) => {
                        obj(vec![("op", s(&lt.op)), ("surfs", lt.surfs.clone().unwrap_or(Value::Null)), ("solid", solid_json(&lt.m))])
                    }
                    None => Value::Null,
                };
                obj(vec![
                    ("bend", r.bend.clone()),
                    ("leg", r.leg.clone().unwrap_or(Value::Null)),
                    ("tip", r.tip.clone()),
                    ("ba", n(r.ba)),
                    ("toolOp", s(&r.tool.op)),
                    ("toolSurfs", r.tool.surfs.clone().unwrap_or(Value::Null)),
                    ("toolSolid", solid_json(&r.tool.m)),
                    ("legTool", leg_tool),
                    ("pieces", ed.plain().get("pieces").cloned().unwrap_or(Value::Null)),
                    ("warnings", arr(warnings.iter().map(|w| s(w)).collect())),
                ])
            }
            Err(e) => err_val(&e),
        }
    };
    let sk_outline = obj(vec![(
        "entities",
        arr(vec![
            obj(vec![("id", s("p1")), ("type", s("point")), ("x", n(1.0)), ("y", n(0.0))]),
            obj(vec![("id", s("p2")), ("type", s("point")), ("x", n(11.0)), ("y", n(0.0))]),
            obj(vec![("id", s("p3")), ("type", s("point")), ("x", n(11.0)), ("y", n(6.0))]),
            obj(vec![("id", s("p4")), ("type", s("point")), ("x", n(1.0)), ("y", n(6.0))]),
            obj(vec![("id", s("pc")), ("type", s("point")), ("x", n(5.0)), ("y", n(3.0))]),
            obj(vec![("id", s("ps")), ("type", s("point")), ("x", n(6.0)), ("y", n(3.0))]),
            obj(vec![("id", s("l1")), ("type", s("line")), ("p1", s("p3")), ("p2", s("p4"))]),
            obj(vec![("id", s("c1")), ("type", s("circle")), ("c", s("pc")), ("r", n(1.0))]),
            obj(vec![("id", s("a1")), ("type", s("arc")), ("c", s("pc")), ("s", s("ps"))]),
        ]),
    )]);
    let outline = obj(vec![
        ("sk", sk_outline),
        ("loops", arr(vec![loop_json(&[[1.0, 0.0], [11.0, 0.0], [11.0, 6.0], [1.0, 6.0]])])),
        (
            "curves",
            arr(vec![obj(vec![("id", s("l1"))]), obj(vec![("id", s("c1"))]), obj(vec![("id", s("a1"))]), obj(vec![("id", s("x9"))])]),
        ),
        ("x0", n(1.0)),
        ("height", n(6.0)),
    ]);
    let o1 = SM::AttachOpts::new(PI / 2.0, 1.5, 10.0);
    let a1 = attach_case(&mut ctx, &o1);
    let o2 = SM::AttachOpts::new(PI / 2.0, 1.5, 0.0);
    let a2 = attach_case(&mut ctx, &o2);
    let mut o3 = SM::AttachOpts::new(PI / 3.0, 1.5, 7.0);
    o3.tag = "2";
    o3.name = Some("EdgeFlange1 2".into());
    let a3 = attach_case(&mut ctx, &o3);
    let mut o4 = SM::AttachOpts::new(PI / 2.0, 1.5, 8.0);
    o4.miter = SM::miter_of(Some(&serde_json::json!([{"tan": 1, "off": 0.5}, {"tan": 1, "off": 0.5}])));
    let a4 = attach_case(&mut ctx, &o4);
    let mut o5 = SM::AttachOpts::new(PI / 2.0, 1.5, 0.0);
    o5.outline = Some(&outline);
    let a5 = attach_case(&mut ctx, &o5);
    out.insert("attach".into(), arr(vec![a1, a2, a3, a4, a5]));

    // ---------------------------------------------------------------- attachArc
    let arc_edge_a = obj(vec![
        ("panel", arc_panel([0.0, 0.0, -1.0], true)),
        ("c", jv::pt3([0.0, 0.0, 0.0])),
        ("a0", jv::pt3([1.0, 0.0, 0.0])),
        ("v", jv::pt3([0.0, 0.0, 1.0])),
        ("R", n(20.0)),
        ("sg", n(1.0)),
        ("phi", n(PI / 2.0)),
    ]);
    let arc_edge_b = obj(vec![
        ("panel", arc_panel([0.0, 0.0, 1.0], false)),
        ("c", jv::pt3([1.0, 2.0, 0.0])),
        ("a0", jv::pt3([0.0, 1.0, 0.0])),
        ("v", jv::pt3([0.0, 0.0, 1.0])),
        ("R", n(25.0)),
        ("sg", n(-1.0)),
        ("phi", n(2.0 * PI)),
    ]);
    let arc_case = |ctx: &mut Ctx, edge: &Value, theta: f64, r: f64, l: f64| -> Value {
        let mut ed = new_edit(&f);
        let mut warnings: Vec<String> = Vec::new();
        match SM::attach_arc(ctx, &f, &mut ed, edge, theta, r, l, &mut warnings) {
            Ok(res) => {
                let plain = ed.plain();
                obj(vec![
                    ("bend", res.bend.clone()),
                    ("pieces", plain.get("pieces").cloned().unwrap_or(Value::Null)),
                    ("notes", plain.get("notes").cloned().unwrap_or(Value::Null)),
                    ("warnings", arr(warnings.iter().map(|w| s(w)).collect())),
                    ("toolOp", s(&res.tool.op)),
                    ("toolSurfs", res.tool.surfs.clone().unwrap_or(Value::Null)),
                    ("toolSolid", solid_json(&res.tool.m)),
                ])
            }
            Err(e) => err_val(&e),
        }
    };
    let mut arc_r1 = arc_edge_a.clone();
    jv::set(&mut arc_r1, "R", n(1.0));
    let mut arc_r1_b = arc_r1.clone();
    jv::set(&mut arc_r1_b, "sg", n(-1.0));
    out.insert(
        "attachArc".into(),
        arr(vec![
            arc_case(&mut ctx, &arc_edge_a, PI / 2.0, 1.5, 5.0),
            arc_case(&mut ctx, &arc_edge_a, PI / 3.0, 1.5, 0.0),
            arc_case(&mut ctx, &arc_edge_b, PI / 2.0, 1.5, 2.0),
            arc_case(&mut ctx, &arc_r1, PI / 2.0, 1.5, 5.0),
            arc_case(&mut ctx, &arc_r1_b, PI / 2.0, 1.5, 0.0),
        ]),
    );

    // ---------------------------------------------------------------- relief / offsetRun / needBody
    let relief_ed = serde_json::json!({"A": [0, 2, 0], "e": [0, 0, 1], "u": [1, 0, 0], "v": [0, 1, 0]});
    let rf = obj(vec![("id", s("f2"))]);
    let rst = obj(vec![("t", n(2.0))]);
    let relief_case = |ctx: &mut Ctx, s0: f64, s1: f64, r: f64, i: usize| -> Value {
        match SM::relief(ctx, &rf, &rst, &relief_ed, s0, s1, r, i) {
            None => Value::Null,
            Some(t) => obj(vec![("op", s(&t.op)), ("surfs", t.surfs.clone().unwrap_or(Value::Null)), ("solid", solid_json(&t.m))]),
        }
    };
    out.insert(
        "relief".into(),
        arr(vec![
            relief_case(&mut ctx, 10.0, 12.0, 1.5, 0),
            relief_case(&mut ctx, 0.0, 0.0, 1.5, 1),
            relief_case(&mut ctx, 1.0, 1.0000001, 1.5, 2),
        ]),
    );
    let run_case = |offsets: Value, len: f64| -> Value {
        let f = obj(vec![("offsets", offsets)]);
        match SM::offset_run(&f, len) {
            Ok(r) => obj(vec![("o0", n(r.o0)), ("o1", n(r.o1)), ("run", n(r.run))]),
            Err(e) => err_val(&e),
        }
    };
    out.insert(
        "offsetRun".into(),
        arr(vec![
            run_case(serde_json::json!([5, 3]), 100.0),
            run_case(serde_json::json!([5, 3]), 8.0),
            run_case(serde_json::json!([0, 0]), 0.0001),
            run_case(serde_json::json!([2.5, 1.25]), 20.5),
        ]),
    );
    out.insert("needBody".into(), res(SM::need_body(&ctx).map(|_| Value::Null)));

    // ---------------------------------------------------------------- pickedEdge / describeName
    let mk_edge = |faces: [&str; 2], at: [f64; 3], lines: Option<[Option<&str>; 2]>, alt: Option<&[&str]>| -> Value {
        let mut pairs: Vec<(&str, Value)> = vec![
            ("faces", strings(faces)),
            ("key", s(&format!("{}|{}", faces[0], faces[1]))),
            ("at", jv::pt3(at)),
            ("a", jv::pt3([0.0, 0.0, 0.0])),
            ("b", jv::pt3([1.0, 0.0, 0.0])),
            ("len", n(1.0)),
            ("type", s("line")),
        ];
        if let Some(l) = lines {
            pairs.push(("lines", arr(vec![l[0].map_or(Value::Null, s), l[1].map_or(Value::Null, s)])));
        }
        if let Some(a) = alt {
            pairs.push(("alt", arr(a.iter().map(|x| s(x)).collect())));
        }
        obj(pairs)
    };
    let p_edges_v = vec![
        mk_edge(["f1.end", "f2.end"], [10.0, 0.0, 0.0], None, None),
        mk_edge(["f1.end", "f2.end"], [20.0, 0.0, 0.0], None, None),
        mk_edge(["f1.end", "f2.side:l1"], [5.0, 0.0, 0.0], None, None),
        mk_edge(["f1.end", "f3.end"], [30.0, 0.0, 0.0], None, Some(&["f1.end|f2.end"])),
        mk_edge(["f1.end", "f2.end"], [15.0, 0.0, 0.0], Some([Some("f1.end/f2.end"), None]), None),
    ];
    let parse_edge = |v: &Value| -> EdgeRec {
        let fs = jv::arr(v.get("faces"));
        let faces = [js::str_of(fs.first()), js::str_of(fs.get(1))];
        let lines = match v.get("lines") {
            Some(Value::Array(_)) => opt_json(v.get("lines")),
            _ => None,
        };
        let alt = v.get("alt").and_then(Value::as_array).map(|a| a.iter().map(|x| js::str_of(Some(x))).collect());
        EdgeRec {
            faces,
            at: p3_of(v.get("at")),
            a: p3_of(v.get("a")),
            b: p3_of(v.get("b")),
            len: jv::n(v, "len"),
            ty: "line",
            circ: None,
            lines,
            alt,
            pts: None,
        }
    };
    let p_edges: Vec<EdgeRec> = p_edges_v.iter().map(&parse_edge).collect();
    let p_part = serde_json::json!({
        "resolution": 64,
        "features": [
            {"id": "f1", "type": "sheetbase", "name": "BaseFlange"},
            {"id": "f2", "type": "sheetflange", "name": "EdgeFlange1"}
        ]
    });
    let pick = |r: Option<&Value>| -> Value {
        match SM::picked_edge(&p_part, &p_edges, r) {
            Ok(e) => e.to_json(),
            Err(e) => err_val(&e),
        }
    };
    let pick_refs: Vec<Option<Value>> = vec![
        None,
        Some(serde_json::json!({"faces": ["f2.end", "f1.end"], "at": [0, 0, 0]})),
        Some(serde_json::json!({"faces": ["f2.end", "f1.end"], "at": [19, 0, 0]})),
        Some(serde_json::json!({"faces": ["f2.end", "f1.end"], "at": [0, 0, 0], "lines": ["f1.end/f2.end", null]})),
        Some(serde_json::json!({"faces": ["f1.end", "f2.end"], "at": [0, 0, 0], "lines": [null, "f1.end/f2.end"]})),
        Some(serde_json::json!({"faces": ["f1.end", "f2.end"], "at": [15, 0, 0], "lines": ["f1.end/f2.end", null]})),
        Some(serde_json::json!({"faces": ["f1.end", "f2.side:l1"], "at": [0, 0, 0]})),
        Some(serde_json::json!({"faces": ["f1.end", "f9.end"], "at": [0, 0, 0]})),
        Some(serde_json::json!({"faces": ["f1.end", "f0.end"], "at": [0, 0, 0]})),
    ];
    out.insert("pickedEdge".into(), arr(pick_refs.iter().map(|r| pick(r.as_ref())).collect()));
    out.insert(
        "describeName".into(),
        arr(vec!["f1.end", "f2.side:l1", "f0.end", "garbage", "f1.end/f2.side"]
            .iter()
            .map(|nm| s(&SM::describe_name(&p_part, Some(&s(nm)))))
            .collect()),
    );

    let want: HashMap<&str, &str> = [
        ("lineScore", "2402b0bf86933357"),
        ("edgeScore", "cc8776cad61ef621"),
        ("edgeLines", "8e99aa87aa584a9d"),
        ("prism", "e7b03eb52047cfa1"),
        ("sweep", "c0e4cb987765c906"),
        ("miter", "a6a61d3b1a1ef686"),
        ("attach", "eb66904f5a7280c7"),
        ("attachArc", "e240d4b5335d3e28"),
        ("relief", "fd18a7eac129b7d9"),
        ("offsetRun", "b91f7eca5f37ea2c"),
        ("needBody", "091bfe5d7a426cfe"),
        ("pickedEdge", "8532fdf9a658da9a"),
        ("describeName", "880cf529eee96395"),
    ]
    .into_iter()
    .collect();
    let mut bad = Vec::new();
    for (k, h) in &want {
        if let Some(v) = out.get(*k) {
            check(&mut bad, k, v, h);
        } else {
            bad.push(format!("{k}: missing"));
        }
    }
    assert!(bad.is_empty(), "mismatches:\n{}", bad.join("\n"));
}
