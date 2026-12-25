//! The Node oracle for slice PAR-009 (sheet-mesh 3/5): the rest of sheetmetal.js (the tables, limits and defaults, the
//! predicates, the segment plan and reliefs, flangeLengthTo/upToLength, the bend order, the bend table and CSV,
//! lineChain, bentProfile/flatOfProfile and readSheet for all thirteen sheet types): `tests/asm_sheetmetal_oracle.mjs`
//! prints the FNV-1a 64 hash of each group compared here.

use cc_part::jv;
use cc_part::part;
use cc_part::readers::{self, Ctx};
use cc_part::sheet_form as SF;
use cc_part::sheet_mesh as SMESH;
use cc_part::sheetmetal as SM;
use cc_part::spline::P2;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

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
    jv::strs(&xs)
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
fn opt(v: Option<Value>) -> Value {
    v.unwrap_or(Value::Null)
}
#[test]
fn sheetmetal_slice3_matches_the_js_under_node() {
    let mut out: Vec<(&str, Value)> = Vec::new();

    // ---------------------------------------------------------------- tables, limits and defaults
    let limits: Vec<(&str, Value)> =
        ["t", "r", "k", "depth", "angle", "length", "offset", "upOffset", "hemAngle", "gap", "jogOffset", "jogAngle", "bendAngle", "ownBa"]
            .iter()
            .map(|k| {
                let (lo, hi) = SM::limit(k);
                (*k, jv::nums(&[lo, hi]))
            })
            .collect();
    let defaults: Vec<(&str, Value)> = SM::SHEET_TYPE_LIST
        .iter()
        .map(|ty| {
            let d = part::defaults(ty).unwrap_or_default();
            (*ty, jv::obj(d))
        })
        .collect();
    out.push((
        "tables",
        obj(vec![
            ("types", strings(SM::SHEET_TYPE_LIST)),
            ("base", jv::obj(SM::SHEET_BASE.iter().map(|(k, v)| (*k, s(v))).collect())),
            ("exact", arr(Vec::new())),
            ("starts", strings(SMESH::SHEET_STARTS)),
            ("hems", strings(SM::HEMS)),
            ("corners", strings(SM::CORNERS)),
            ("segmentsMax", n(SM::SEGMENTS_MAX as f64)),
            ("seams", strings(SM::SEAMS)),
            ("seamReliefs", strings(SM::SEAM_RELIEFS)),
            ("tableKinds", strings(SM::TABLE_KINDS)),
            ("tableMaxRows", n(SM::TABLE_MAX_ROWS as f64)),
            ("reliefs", strings(SM::RELIEFS)),
            ("limits", obj(limits)),
            ("defaults", obj(defaults)),
        ]),
    ));

    // ---------------------------------------------------------------- predicates
    let p = |features: Vec<Value>| -> Value { obj(vec![("features", arr(features))]) };
    let parts = vec![
        p(vec![]),
        p(vec![
            json!({"type":"sheetbase"}),
            json!({"type":"sheetflange"}),
            json!({"type":"sheetflange","segments":[{"start":0,"width":10,"length":5,"angle":90}]}),
        ]),
        p(vec![
            json!({"type":"sheetcorner","corner":"trim"}),
            json!({"type":"sheetconvert","bendR":3}),
            json!({"type":"sheetflange","relief":"slit"}),
        ]),
        p(vec![
            json!({"type":"sheetflange","profile":"sk1"}),
            json!({"type":"sheetflange","unfold":"k","ownK":0.3}),
            json!({"type":"sheetflange","upTo":{"kind":"sketch"}}),
        ]),
        p(vec![json!({"type":"sheetform"}), json!({"type":"sheetjoin"}), json!({"type":"sheetflange","table":{"kind":"k","rows":[]}})]),
        p(vec![json!({"type":"sheetconvert"}), json!({"type":"sheethem"})]),
        p(vec![json!({"type":"extrude"}), json!({"type":"toString"})]),
    ];
    out.push((
        "predicates",
        arr(parts
            .iter()
            .map(|part| {
                obj(vec![
                    ("flangeSegments", SM::uses_flange_segments(part).into()),
                    ("rebend", SM::uses_rebend(part).into()),
                    ("slit", SM::uses_slit_relief(part).into()),
                    ("profile", SM::uses_flange_profile(part).into()),
                    ("ownBend", SM::uses_sheet_own_bend(part).into()),
                    ("upTo", SM::uses_flange_up_to(part).into()),
                    ("form", SM::uses_sheet_form(part).into()),
                    ("join", SM::uses_sheet_join(part).into()),
                    ("metal", SM::uses_sheet_metal(part).into()),
                    ("newer", SM::uses_sheet_newer(part).into()),
                ])
            })
            .collect()),
    ));

    // ---------------------------------------------------------------- segments on one edge
    let seg = |pairs: Vec<(&str, Value)>| -> Value { obj(pairs) };
    let sp = |segments: Vec<Value>, len: f64, gap: f64| -> Value {
        res(SM::segment_plan(&segments, len, gap).map(|o| arr(o.into_iter().map(|i| n(i as f64)).collect())))
    };
    out.push((
        "segmentPlan",
        arr(vec![
            sp(vec![], 100.0, 0.5),
            sp(vec![seg(vec![("start", n(0.0)), ("width", n(20.0))])], 100.0, 0.5),
            sp(
                vec![
                    seg(vec![("start", n(40.0)), ("width", n(20.0))]),
                    seg(vec![("start", n(0.0)), ("width", n(20.0))]),
                    seg(vec![("start", n(20.0)), ("width", n(20.0))]),
                ],
                100.0,
                0.5,
            ),
            sp(
                vec![
                    seg(vec![("start", n(40.0)), ("width", n(20.0))]),
                    seg(vec![("start", n(0.0)), ("width", n(20.0))]),
                    seg(vec![("start", n(19.0)), ("width", n(20.0))]),
                ],
                100.0,
                0.5,
            ),
            sp(
                vec![
                    seg(vec![("start", n(40.0)), ("width", n(20.0))]),
                    seg(vec![("start", n(0.0)), ("width", n(20.0))]),
                    seg(vec![("start", n(10.2)), ("width", n(20.0))]),
                ],
                100.0,
                0.5,
            ),
            sp(vec![seg(vec![("start", n(0.0)), ("width", n(20.0))]), seg(vec![("start", n(90.0)), ("width", n(20.0))])], 100.0, 0.5),
            sp(vec![seg(vec![("start", n(0.0)), ("width", n(20.0))]), seg(vec![("start", n(20.2)), ("width", n(20.0))])], 100.0, 0.5),
            sp(vec![seg(vec![("start", n(0.1)), ("width", n(99.9))])], 100.0, 0.5),
        ]),
    ));
    let reliefs = |segments: &[Value], order: &[usize], len: f64, w: f64| -> Value {
        arr(SM::segment_reliefs(segments, order, len, w).iter().map(|q| jv::nums(&[q[0], q[1]])).collect())
    };
    let sg = |start: f64, width: f64| -> Value { seg(vec![("start", n(start)), ("width", n(width))]) };
    out.push((
        "segmentReliefs",
        arr(vec![
            reliefs(&[sg(10.0, 20.0), sg(50.0, 20.0)], &[0, 1], 100.0, 2.0),
            reliefs(&[sg(20.0, 20.0), sg(0.0, 20.0), sg(40.0, 20.0)], &[1, 0, 2], 100.0, 3.0),
            reliefs(&[sg(0.0, 100.0)], &[0], 100.0, 2.0),
            reliefs(&[sg(10.0, 34.0), sg(46.0, 20.0)], &[0, 1], 100.0, 4.0),
            reliefs(&[sg(10.0, 10.0), sg(20.0, 10.0)], &[0, 1], 100.0, 4.0),
        ]),
    ));
    out.push((
        "freeSegment",
        arr(vec![
            opt(SM::free_segment(&[], 100.0, 1.0, 10.0, 90.0)),
            opt(SM::free_segment(&[sg(40.0, 20.0)], 100.0, 1.0, 10.0, 90.0)),
            opt(SM::free_segment(&[sg(0.0, 98.0)], 100.0, 2.0, 10.0, 90.0)),
            opt(SM::free_segment(&[sg(50.0, 10.0), sg(70.0, 10.0)], 100.0, 2.0, 10.0, 90.0)),
            opt(SM::free_segment(&[sg(0.0, 10.0), sg(20.0, 10.0)], 25.0, 1.0, 10.0, 45.0)),
        ]),
    ));

    // ---------------------------------------------------------------- the leg up to a point
    out.push((
        "flangeLengthTo",
        arr(vec![
            n(SM::flange_length_to([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [3.0, 10.0, 0.0], 0.0)),
            n(SM::flange_length_to([1.0, 2.0, 3.0], [1.0, 1.0, 0.0], [4.0, 6.0, 3.0], 1.5)),
            n(SM::flange_length_to([0.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [5.0, 0.0, 0.0], -2.0)),
        ]),
    ));
    let up_case = |f: Value, measure: Result<f64, String>| -> Value {
        let u = SM::up_to_length(&f, || measure);
        let mut pairs: Vec<(&str, Value)> = vec![("L", n(u.l))];
        if let Some(info) = u.info {
            pairs.push(("info", info));
        }
        if let Some(note) = u.note {
            pairs.push(("note", s(&note)));
        }
        obj(pairs)
    };
    out.push((
        "upToLength",
        arr(vec![
            up_case(json!({"length":20}), Ok(99.0)),
            up_case(json!({"upTo":{"kind":"sketch"},"length":20}), Ok(33.5)),
            up_case(json!({"upTo":{"kind":"sketch"},"length":20}), Ok(0.005)),
            up_case(json!({"upTo":{"kind":"sketch"},"length":20}), Ok(2e5)),
            up_case(json!({"upTo":{"kind":"sketch"},"length":20.123456}), Err("its point is gone".to_string())),
        ]),
    ));

    // ---------------------------------------------------------------- the bend order and the bend table
    let mut b_ids = vec![json!({"fid":"f1"}), json!({"fid":"f1"}), json!({"fid":"f2"}), json!({}), json!({"fid":""}), json!({"fid":"f3"})];
    SM::bend_ids(&mut b_ids, None);
    let mut b_ids_fids = vec![json!({"fid":"zz"}), json!({"fid":"zz"}), json!({"fid":"zz"})];
    let fids = json!(["g1", "g1", "g2"]);
    SM::bend_ids(&mut b_ids_fids, Some(jv::arr(Some(&fids))));
    let bends_order =
        vec![json!({"id":"a","name":"A","angle":90}), json!({"id":"b","name":"B","angle":45}), json!({"id":"c","name":"C","angle":30})];
    let ord_req = json!(["c", "x", "a", "c"]);
    let order_rest = vec![json!({"name":"A"}), json!({"id":"b","name":"B"})];
    let ord_rest = json!(["b"]);
    let many_ids: Vec<Value> = (0..5005).map(|i| Value::String(format!("i{i}"))).collect();
    let mv_bends = vec![json!({"id":"a"}), json!({"id":"b"}), json!({"id":"c"})];
    let mv_ord = json!(["a", "b", "c"]);
    let mv2_bends = vec![json!({"id":"a"}), json!({"id":"b"})];
    let mv2_ord = json!(["a", "b"]);
    out.push((
        "bendOrder",
        obj(vec![
            (
                "clean",
                arr(vec![
                    arr(vec![]),
                    arr(vec![]),
                    arr(vec![s("a"), s("b"), s("c")]),
                    n(SM::clean_bend_order(Some(&Value::Array(many_ids))).len() as f64),
                ]),
            ),
            ("ids", arr(b_ids)),
            ("idsFids", arr(b_ids_fids)),
            ("order", arr(SM::order_bends(&bends_order, Some(&ord_req)))),
            ("orderRest", arr(SM::order_bends(&order_rest, Some(&ord_rest)))),
            ("move", arr(SM::move_bend(&mv_bends, Some(&mv_ord), 1.0, -1.0))),
            ("moveOut", arr(SM::move_bend(&mv2_bends, Some(&mv2_ord), 0.0, -1.0))),
            (
                "note",
                arr(vec![
                    s(&SM::bend_note(&json!({"no":1,"up":true,"angle":90,"r":2}), ("UP", "DOWN"))),
                    s(&SM::bend_note(&json!({"up":false,"angle":45.555,"r":1.23456}), ("UP", "DOWN"))),
                    s(&SM::bend_note(&json!({"no":12,"up":true,"angle":180,"r":0}), ("UP", "DOWN"))),
                ]),
            ),
        ]),
    ));
    let head =
        json!({"no":"No","name":"Name","dir":"Dir","angle":"Angle","r":"R","ba":"BA","ded":"Deduction","t":"t","k":"k","table":"Table"});
    let bends_csv = vec![
        json!({"no":1,"name":"BaseFlange 1","up":true,"angle":90,"r":2,"ba":4.3,"deduction":1.7}),
        json!({"no":2,"name":"He, \"Q\"","up":false,"angle":180,"r":1.5,"ba":3.3,"deduction":null}),
    ];
    out.push((
        "bendTableCsv",
        arr(vec![
            s(&SM::bend_table_csv(&bends_csv, &json!({"t":2,"k":0.44}), &head, ("UP", "DOWN"))),
            s(&SM::bend_table_csv(&bends_csv, &json!({"t":2,"k":0.44,"table":{"kind":"allowance"}}), &head, ("UP", "DOWN"))),
            s(&SM::bend_table_csv(&[], &json!({"t":1.5,"k":0}), &head, ("UP", "DOWN"))),
        ]),
    ));

    // ---------------------------------------------------------------- the bend tables
    let ct = |v: Option<Value>| -> Value { opt(SM::clean_table(v.as_ref())) };
    let mut many: Vec<Value> = Vec::new();
    for _ in 0..501 {
        many.push(json!([1, 2, 90, 1]));
    }
    out.push((
        "cleanTable",
        arr(vec![
            ct(None),
            ct(Some(json!({}))),
            ct(Some(json!({"kind":"x","rows":[[1,2,3,4]]}))),
            ct(Some(json!({"kind":"k","rows":[[1,2,90,0.4],[2,3,45,0.5]]}))),
            ct(Some(json!({"kind":"k","rows":[[1,2,90,2]]}))),
            ct(Some(json!({"kind":"deduction","rows":[[1,2,180,0.5]]}))),
            ct(Some(json!({"kind":"deduction","rows":[[1,2,179.99,0.5]]}))),
            ct(Some(json!({"kind":"allowance","rows":[[0,2,90,1]]}))),
            ct(Some(json!({"kind":"allowance","rows":[[1,2,331,1]]}))),
            ct(Some(json!({"kind":"allowance","rows":[[1,2,90,1,5]]}))),
            ct(Some(json!({"kind":"allowance","rows":[[1,2,90,"1"]]}))),
            ct(Some(json!({"kind":"allowance","rows": many}))),
        ]),
    ));
    out.push((
        "parseTableText",
        arr(vec![
            SM::parse_table_text("", "k"),
            SM::parse_table_text("thickness, radius, angle, value\n1, 2, 90, 0.4\n2;3;45;0,5", "k"),
            SM::parse_table_text("1\t2\t90\t0,44\n", "k"),
            SM::parse_table_text("1,2,90", "k"),
            SM::parse_table_text("1,2,x,4", "k"),
            SM::parse_table_text("1,2,90,2", "k"),
            SM::parse_table_text("0,2,90,1", "allowance"),
            SM::parse_table_text("1,2,90,1\nabc def\n", "allowance"),
            SM::parse_table_text("1 2 90 0.5\n2 3 45 0.8", "deduction"),
        ]),
    ));
    out.push((
        "tableText",
        arr(vec![
            s(&SM::table_text(None)),
            s(&SM::table_text(Some(&json!({"rows":[[1,2,90,0.4],[2,3,45,0.5]]})))),
            s(&SM::table_text(Some(&json!({"rows":[]})))),
        ]),
    ));

    // ---------------------------------------------------------------- the chain and the bent profile
    let chain = |v: Value| -> Value {
        let mut segs: Vec<[[f64; 2]; 2]> = Vec::new();
        for sg in jv::arr(Some(&v)) {
            let a = jv::arr(Some(sg));
            let pt = |q: Option<&Value>| -> [f64; 2] {
                let p = jv::arr(q);
                [p.first().and_then(Value::as_f64).unwrap_or(f64::NAN), p.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN)]
            };
            segs.push([pt(a.first()), pt(a.get(1))]);
        }
        match SM::line_chain(&segs) {
            None => Value::Null,
            Some(ps) => arr(ps.iter().map(|q| jv::pt2(*q)).collect()),
        }
    };
    out.push((
        "lineChain",
        arr(vec![
            chain(json!([])),
            chain(json!([[[0, 0], [10, 0]]])),
            chain(json!([[[0, 0], [10, 0]], [[20, 0], [10, 0]], [[20, 0], [20, 5]]])),
            chain(json!([[[0, 0], [10, 0]], [[10, 0], [0, 0]]])),
            chain(json!([[[0, 0], [10, 0]], [[10, 0], [20, 0]], [[10, 0], [10, 5]]])),
            chain(json!([[[0, 0], [10, 0]], [[20, 0], [30, 0]]])),
            chain(json!([[[0, 0], [10, 0]], [[10, 0], [10, 5]], [[10, 5], [0, 5]], [[0, 5], [0, 0]]])),
        ]),
    ));
    let pts_of = |v: Value| -> Vec<P2> {
        jv::arr(Some(&v))
            .iter()
            .map(|p| {
                let q = jv::arr(Some(p));
                [q.first().and_then(Value::as_f64).unwrap_or(f64::NAN), q.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN)]
            })
            .collect()
    };
    let bp_case = |pts: Value, th: f64, r: f64, side: f64| -> Value { res(SM::bent_profile(&pts_of(pts), th, r, side)) };
    out.push((
        "bentProfile",
        arr(vec![
            bp_case(json!([[0, 0], [10, 0]]), 2.0, 2.0, 1.0),
            bp_case(json!([[0, 0], [10, 0], [10, 10]]), 2.0, 2.0, 1.0),
            bp_case(json!([[0, 0], [10, 0], [10, 10], [20, 10]]), 1.5, 1.0, -1.0),
            bp_case(json!([[0, 0], [10, 0], [0, 10]]), 2.0, 2.0, 1.0),
            bp_case(json!([[0, 0], [10, 0], [10, 0]]), 2.0, 2.0, 1.0),
            bp_case(json!([[0, 0], [10, 0], [20, 0]]), 2.0, 2.0, 1.0),
            bp_case(json!([[0, 0], [10, 0], [0, 0]]), 2.0, 2.0, 1.0),
            bp_case(json!([[0, 0], [2, 0], [2, 2]]), 2.0, 2.0, 1.0),
            bp_case(json!([[0, 0]]), 2.0, 2.0, 1.0),
        ]),
    ));
    let bpa = SM::bent_profile(&pts_of(json!([[0, 0], [10, 0], [10, 10]])), 2.0, 2.0, 1.0).unwrap_or(Value::Null);
    let bp3 = SM::bent_profile(&pts_of(json!([[0, 0], [10, 0], [10, 10], [20, 10]])), 1.5, 1.0, -1.0).unwrap_or(Value::Null);
    out.push((
        "flatOfProfile",
        arr(vec![SM::flat_of_profile(&bpa, 2.0, 0.44), SM::flat_of_profile(&bpa, 2.0, 0.0), SM::flat_of_profile(&bp3, 1.5, 0.3)]),
    ));

    // ---------------------------------------------------------------- readSheet for every sheet type
    let ids: HashSet<String> = ["sk1", "sk2", "p1", "e1", "f1", "f2"].iter().map(|s| s.to_string()).collect();
    let types: HashMap<String, String> =
        [("sk1", "sketch"), ("sk2", "sketch"), ("p1", "point"), ("e1", "extrude"), ("f1", "sheetbase"), ("f2", "sheetflange")]
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
    let c = Ctx { ids: &ids, types: &types, any_id: false };
    let rs = |f: Value| -> Value {
        let mut g = obj(vec![("name", s("F"))]);
        match readers::read_sheet(&f, &mut g, &c) {
            Ok(ok) => obj(vec![("ok", ok.into()), ("g", g)]),
            Err(e) => obj(vec![("error", s(&e)), ("g", g)]),
        }
    };
    let edge = json!({"faces":["f1.end","f1.start"],"at":[0,0,0]});
    let edge2 = json!({"faces":["f1.end","f1.start"]});
    let own_base = |shape: &str| -> Value {
        json!({"type":"sheetform","sketch":"sk1","face":null,"shape":shape,"diameter":8,"depth":1.5,"top":4,"length":20,"width":4,"height":3,"angle":0,"flip":false})
    };
    let mut own_case = own_base("own");
    for (k, v) in
        [("outline", Value::Null), ("form", s("o")), ("loops", json!([[[0, 0], [5, 0], [5, 5]]])), ("lean", n(30.0)), ("open", true.into())]
    {
        jv::set(&mut own_case, k, v);
    }
    let mut own_bad_loops = own_case.clone();
    jv::set(&mut own_bad_loops, "loops", json!([[[0, 0], [5, 0]]]));
    let rs_cases = vec![
        rs(
            json!({"type":"sheetbase","sketch":"sk1","t":2,"r":2,"k":0.44,"depth":50,"reverse":true,"table":{"kind":"k","rows":[[2,2,90,0.44]]},"bendOrder":["b1","b1","","x"]}),
        ),
        rs(json!({"type":"sheetbase","sketch":"sk2","t":2,"r":2,"k":0.44,"depth":50})),
        rs(
            json!({"type":"sheetflange","edge":edge,"angle":90,"length":20,"flip":false,"offsets":[0,0],"relief":"rect","reliefWidth":2,"profile":"sk1","unfold":"k","ownK":0.3}),
        ),
        rs(
            json!({"type":"sheetflange","edge":edge,"angle":90,"length":20,"flip":false,"offsets":[0,0],"relief":"rect","reliefWidth":2,"unfold":"allowance","ownBa":3.2,"upTo":{"kind":"sketch","sketch":"sk1","entity":"p1"},"upOffset":1}),
        ),
        rs(
            json!({"type":"sheetflange","edge":edge,"angle":90,"length":20,"offsets":[0,0],"relief":"rect","reliefWidth":2,"segments":[{"start":0,"width":10,"length":5,"angle":90},{"start":12,"width":8,"length":6,"angle":45}],"upTo":{"kind":"ref","feature":"p1"}}),
        ),
        rs(json!({"type":"sheetflange","edge":edge,"angle":90,"length":20,"offsets":[0,0],"relief":"slit","reliefWidth":2})),
        rs(json!({"type":"sheetflange","edge":edge,"angle":90,"length":20,"offsets":[0,0],"relief":"rect","reliefWidth":2,"profile":"e1"})),
        rs(
            json!({"type":"sheetflange","edge":edge,"angle":90,"length":20,"offsets":[0,0],"relief":"rect","reliefWidth":2,"unfold":"k","ownK":0.7}),
        ),
        rs(
            json!({"type":"sheetflange","edge":edge,"angle":90,"length":20,"offsets":[0,0],"relief":"rect","reliefWidth":2,"upTo":{"kind":"ref","feature":"gone"},"upOffset":0}),
        ),
        rs(json!({"type":"sheetcontour","edge":edge,"sketch":"sk1","flip":true,"offsets":[1,2]})),
        rs(json!({"type":"sheetcontour","edge":edge,"sketch":"sk2","flip":false,"offsets":[1,2,3]})),
        rs(json!({"type":"sheetmiter","edges":[edge,edge2],"angle":90,"length":20,"flip":true,"gap":0.5})),
        rs(json!({"type":"sheetmiter","edges":[],"angle":90,"length":20,"gap":0.5})),
        rs(json!({"type":"sheethem","edge":edge,"hem":"teardrop","length":10,"gap":1,"r":1,"angle":210,"flip":false,"offsets":[0.5,0.5]})),
        rs(json!({"type":"sheethem","edge":edge,"hem":"closed","length":10,"gap":1,"r":1,"angle":180,"offsets":[0,0]})),
        rs(json!({"type":"sheetjog","sketch":"sk1","offset":10,"angle":90,"r":null,"flip":false,"swap":true})),
        rs(json!({"type":"sheetjog","sketch":"sk1","offset":10,"angle":90,"r":2.5})),
        rs(json!({"type":"sheetbend","sketch":"sk1","angle":90,"r":null,"flip":true,"swap":false})),
        rs(json!({"type":"sheetbend","sketch":"sk1","angle":171,"r":2})),
        rs(json!({"type":"sheetcorner","flanges":["f1","f2"],"corner":"miter","gap":0.2})),
        rs(json!({"type":"sheetcorner","flanges":["f1","nope"],"corner":"miter","gap":0.2})),
        rs(json!({"type":"sheetcorner","flanges":[],"corner":"trim","gap":0.2})),
        rs(json!({"type":"sheetrip","edge":null,"sketch":"sk1","gap":null})),
        rs(json!({"type":"sheetrip","edge":edge,"sketch":null,"gap":0.5})),
        rs(json!({"type":"sheetrip","edge":edge,"sketch":"sk1","gap":101})),
        rs(
            json!({"type":"sheetform","sketch":"sk1","face":null,"shape":"dimple","diameter":8,"depth":1.5,"top":4,"length":20,"width":4,"height":3,"angle":0,"flip":false}),
        ),
        rs(
            json!({"type":"sheetform","sketch":"sk1","face":{"name":"f1.end","at":[0,0,0]},"shape":"knockout","diameter":20,"depth":1.5,"top":4,"length":20,"width":4,"height":3,"angle":0,"flip":false,"tabs":3,"tabWidth":2,"offset":0.5}),
        ),
        rs(own_case.clone()),
        rs(own_bad_loops),
        rs(own_base("nope")),
        rs(json!({"type":"sheetjoin","edges":[edge],"r":null})),
        rs(json!({"type":"sheetjoin","edges":[edge,edge2,edge2],"r":2})),
        rs(json!({"type":"sheetseam","edges":[edge],"seam":"second","gap":0.2,"relief":"round","size":4})),
        rs(json!({"type":"sheetseam","edges":[edge],"seam":"x","gap":0.2,"relief":"none","size":4})),
        rs(
            json!({"type":"sheetconvert","face":{"name":"f1.end","at":[0,0,0]},"r":2,"k":0.44,"table":{"kind":"allowance","rows":[[2,2,90,3]]},"bendOrder":["z"],"bendR":3.5,"bends":[{"at":edge,"r":2.5}]}),
        ),
        rs(json!({"type":"sheetconvert","face":null,"r":2,"k":0.44,"bends":[{"at":{"name":"f1.end"},"r":2.5}]})),
        rs(json!({"type":"sheetconvert","face":null,"r":2,"k":0.44,"bendR":1001})),
        rs(json!({"type":"sheetconvert","face":null,"r":2,"k":0.44})),
    ];
    out.push(("readSheet", arr(rs_cases)));

    // sheet-form.js's data checks used by the reader
    let _ = SF::form_numbers_ok(&own_base("dimple"));

    let want: HashMap<&str, &str> = [
        ("tables", "d6489e12b1a2adfe"),
        ("predicates", "b6429f2873bbdffe"),
        ("segmentPlan", "a185ca372933a60e"),
        ("segmentReliefs", "99676a3e4cf8fab1"),
        ("freeSegment", "4fd527711d61bfad"),
        ("flangeLengthTo", "c8c5bf8897b2e149"),
        ("upToLength", "ff602d44edeb608f"),
        ("bendOrder", "ce7ad150828d08a4"),
        ("bendTableCsv", "e022712a731da391"),
        ("cleanTable", "d88ce5df338dd441"),
        ("parseTableText", "5eb02ad4b1bce86c"),
        ("tableText", "82324830a232f834"),
        ("lineChain", "367e8f26d3d46989"),
        ("bentProfile", "68a677352446697e"),
        ("flatOfProfile", "e51a1a1cf97c1e63"),
        ("readSheet", "d783d03eeecbd811"),
    ]
    .into_iter()
    .collect();
    let mut bad = Vec::new();
    for (k, h) in &want {
        if let Some((_, v)) = out.iter().find(|(name, _)| name == k) {
            check(&mut bad, k, v, h);
        } else {
            bad.push(format!("{k}: missing"));
        }
    }
    assert!(bad.is_empty(), "mismatches:\n{}", bad.join("\n"));
}
