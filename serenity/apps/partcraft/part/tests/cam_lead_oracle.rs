//! The Node oracle for cam-offset.js's prim core, cam-lead.js, cam-tabs.js and the side/pin helpers of cam.js (slice
//! PAR-005): `tests/asm_cam_lead_oracle.mjs` prints the FNV-1a 64 hash of each group compared here.

use cc_part::cam as C;
use cc_part::cam_lead as LEAD;
use cc_part::cam_offset as O;
use cc_part::cam_tabs as TABS;
use cc_part::js;
use cc_part::jv;
use serde_json::Value;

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
fn opt(v: Option<Value>) -> Value {
    v.unwrap_or(Value::Null)
}
fn code(v: Option<&'static str>) -> Value {
    match v {
        Some(x) => s(x),
        None => Value::Null,
    }
}
fn code_msg(v: Option<String>) -> Value {
    match v {
        Some(x) => s(&x),
        None => Value::Null,
    }
}

fn prim_k(p: &Value) -> &str {
    p.get("k").and_then(Value::as_str).unwrap_or("")
}
fn prim_pt(p: &Value, k: &str, i: usize) -> f64 {
    p.get(k).and_then(Value::as_array).and_then(|a| a.get(i)).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN)
}
fn prim_num(p: &Value, k: &str) -> f64 {
    jv::n(p, k)
}

#[test]
fn prims_lead_tabs_sides() {
    let mut bad = Vec::new();

    // ---------------------------------------------------------------- prim core
    let l1 = O::line([0.0, 14.0], [10.0, 25.0]);
    let a1 = O::arc([0.0, 0.0], 5.0, 0.3, 1.2, None, None);
    let a2 =
        O::arc([0.0, 0.0], 5.0, 0.3, 1.2, Some([5.0 * js::cos(0.3), 5.0 * js::sin(0.3)]), Some([5.0 * js::cos(1.5), 5.0 * js::sin(1.5)]));
    let c1 = O::circle([2.0, -1.0], 3.5, true, 0.7);
    let c2 = O::circle([2.0, -1.0], 3.5, false, 0.0);
    let prims = || vec![l1.clone(), a2.clone(), c1.clone(), c2.clone()];

    let ctor = arr(vec![l1.clone(), a1.clone(), a2.clone(), c1.clone(), c2.clone(), O::circle([1.0, 2.0], 4.0, true, 0.0)]);
    let len = arr(prims().iter().map(|p| jv::num(O::length_of(p))).collect());
    let at_ths = [-1.0, 0.0, 0.25, 0.5, 1.0, 1.5, 0.999];
    let at = arr(prims().iter().map(|p| arr(at_ths.iter().map(|&t| jv::pt2(O::point_at(p, t))).collect())).collect());
    let tan = arr([l1.clone(), a2.clone(), c2.clone()]
        .iter()
        .map(|p| arr([0.0, 0.25, 0.5, 1.0].iter().map(|&t| jv::pt2(O::tangent_at(p, t))).collect()))
        .collect());
    let rev = arr(prims().iter().map(O::reverse_prim).collect());
    let rev_loop = arr(O::reverse_loop(&[l1.clone(), a2.clone()]));
    let loop_len = jv::num(O::loop_length(&[l1.clone(), a2.clone(), c1.clone()]));
    let sub = arr(vec![
        O::sub_prim(&l1, 0.2, 0.7, None, None),
        O::sub_prim(&a2, 0.1, 0.6, None, None),
        O::sub_prim(&a2, 0.0, 1.0, Some([0.0, 1.0]), Some([2.0, 3.0])),
    ]);
    let tau = O::TAU;
    let arc_param_cases: [(Value, f64); 11] = [
        (a2.clone(), 0.3),
        (a2.clone(), 1.5),
        (a2.clone(), 0.0),
        (a2.clone(), 5.0),
        (a2.clone(), -1.0),
        (a1.clone(), -0.9),
        (a1.clone(), 1.2),
        (c2.clone(), 0.0),
        (c2.clone(), 2.0 * tau),
        (c2.clone(), 2.0 * tau + 0.5),
        (c2.clone(), -0.5),
    ];
    let arc_param = arr(arc_param_cases.iter().map(|(p, a)| jv::num(O::arc_param(p, *a, O::EPS))).collect());
    let eps_cases: [(Value, f64, f64); 5] = [
        (a2.clone(), 0.3, 1e-12),
        (a2.clone(), 5.0, 1e-12),
        (c1.clone(), 0.7, 1e-12),
        (a2.clone(), 1.5 + 5e-10, 1e-9),
        (a2.clone(), 1.5 + 5e-10, 1e-12),
    ];
    let arc_param_eps = arr(eps_cases.iter().map(|(p, a, e)| jv::num(O::arc_param(p, *a, *e))).collect());
    let dist_cases: [(Value, [f64; 2]); 8] = [
        (l1.clone(), [3.0, 4.0]),
        (a1.clone(), [3.0, 4.0]),
        (a2.clone(), [3.0, 4.0]),
        (c1.clone(), [0.0, 0.0]),
        (a2.clone(), [0.0, -5.0]),
        (l1.clone(), [-7.0, 9.0]),
        (c1.clone(), [0.0, 1.0]),
        (c2.clone(), [20.0, 20.0]),
    ];
    let dist = arr(dist_cases.iter().map(|(p, q)| jv::num(O::dist_to_prim(*q, p))).collect());
    let closest_cases: [(Value, [f64; 2]); 7] = [
        (l1.clone(), [3.0, 4.0]),
        (a1.clone(), [3.0, 4.0]),
        (a2.clone(), [3.0, 4.0]),
        (c1.clone(), [0.0, 0.0]),
        (a2.clone(), [0.0, -5.0]),
        (l1.clone(), [-7.0, 9.0]),
        (c1.clone(), [0.0, 1.0]),
    ];
    let closest = arr(closest_cases.iter().map(|(p, q)| O::closest_on_prim(*q, p)).collect());
    let split_cuts = [0.0, 2.0, 2.0, 5.0, 100.0, O::loop_length(&[l1.clone(), a2.clone()])];
    let split = arr(O::split_at_lengths(&[l1.clone(), a2.clone()], &split_cuts).into_iter().map(arr).collect());
    let split_none = arr(O::split_at_lengths(&[l1.clone(), a2.clone()], &[]).into_iter().map(arr).collect());
    let c1_len = O::length_of(&c1);
    let split_circle = arr(O::split_at_lengths(&[c1.clone()], &[c1_len / 3.0, 2.0 * c1_len / 3.0]).into_iter().map(arr).collect());
    let split_edge = arr(O::split_at_lengths(&[O::line([0.0, 0.0], [10.0, 0.0])], &[0.000005, 3.0, 6.999995, 10.0 - 0.000005])
        .into_iter()
        .map(arr)
        .collect());

    let prims_out = obj(vec![
        ("ctor", ctor),
        ("len", len),
        ("at", at),
        ("tan", tan),
        ("rev", rev),
        ("revLoop", rev_loop),
        ("loopLen", loop_len),
        ("sub", sub),
        ("arcParam", arc_param),
        ("arcParamEps", arc_param_eps),
        ("dist", dist),
        ("closest", closest),
        ("split", split),
        ("splitNone", split_none),
        ("splitCircle", split_circle),
        ("splitEdge", split_edge),
    ]);
    check(&mut bad, "prims", &prims_out, "3840876367dd1fcd");

    // ---------------------------------------------------------------- lead
    let p0 = [2.0, 3.0];
    let t0 = [js::cos(0.6), js::sin(0.6)];
    let lead_cases = |clear: &dyn Fn(&Value) -> bool| -> Value {
        let mut res = Vec::new();
        for end in ["in", "out"] {
            for kind in LEAD::LEAD_KINDS {
                for size in [0.0, 0.005, 4.0, 8.0] {
                    for sides in [vec![1.0], vec![-1.0], vec![1.0, -1.0], vec![], vec![-1.0, 1.0]] {
                        res.push(opt(LEAD::lead_prim(end, kind, p0, t0, size, &sides, clear)));
                    }
                }
            }
        }
        arr(res)
    };
    let clear_all = |_: &Value| true;
    let clear_none = |_: &Value| false;
    let clear_a = |prim: &Value| {
        if prim_k(prim) == "L" { prim_pt(prim, "e", 0) >= prim_pt(prim, "s", 0) } else { prim_num(prim, "sw") > 0.0 }
    };
    let clear_b = |prim: &Value| {
        if prim_k(prim) == "L" { prim_pt(prim, "s", 1) < prim_pt(prim, "e", 1) } else { prim_num(prim, "r") < 3.0 }
    };
    let new_lead_inputs = vec![
        obj(vec![]),
        obj(vec![("leadIn", s("arc"))]),
        obj(vec![("leadOut", s("none"))]),
        obj(vec![("startAt", arr(vec![jv::pt2([0.0, 0.5])]))]),
        obj(vec![("startAt", arr(vec![]))]),
        obj(vec![("leadIn", s(""))]),
    ];
    let new_lead = arr(new_lead_inputs.iter().map(|p| Value::Bool(LEAD::new_lead(p))).collect());

    let wall_lin = |q: [f64; 2]| 3.0 - q[1];
    let wall_rect = |q: [f64; 2]| {
        let dx = js::max(-5.0 - q[0], q[0] - 5.0);
        let dy = js::max(-5.0 - q[1], q[1] - 5.0);
        js::max(dx, dy)
    };
    let height_rect = |x: f64, y: f64| if x >= 0.0 && x <= 10.0 && y >= 0.0 && y <= 10.0 { 5.0 } else { f64::NEG_INFINITY };
    let height_disc = |x: f64, y: f64| if x * x + y * y <= 25.0 { 5.0 } else { f64::NEG_INFINITY };
    let height_none = |_x: f64, _y: f64| f64::NEG_INFINITY;
    let lc =
        |prim: &Value, wall: &dyn Fn([f64; 2]) -> f64, min: f64, height: &dyn Fn(f64, f64) -> f64, r: f64, floor: f64, tol: f64| -> Value {
            Value::Bool(LEAD::lead_clear(prim, &LEAD::LeadClear { wall, min, height, r, floor, tol }))
        };
    let lead_prims = [
        O::line([0.0, 0.0], [8.0, 0.0]),
        O::arc([0.0, 0.0], 5.0, 0.0, 1.2, None, None),
        O::line([8.0, 0.0], [8.0, 4.0]),
        O::arc([4.0, 4.0], 2.0, 0.0, std::f64::consts::FRAC_PI_2, None, None),
        O::circle([4.0, 4.0], 3.0, true, 0.0),
        O::line([0.0, 0.0], [0.01, 0.0]),
    ];
    let mut clear_out = Vec::new();
    for prim in &lead_prims {
        clear_out.push(lc(prim, &wall_lin, 0.0, &height_rect, 6.0, 5.0, 0.002));
        clear_out.push(lc(prim, &wall_lin, 2.0, &height_rect, 6.0, 5.0, 0.002));
        clear_out.push(lc(prim, &wall_lin, 2.5, &height_rect, 6.0, 4.9, 0.002));
        clear_out.push(lc(prim, &wall_rect, 0.0, &height_disc, 3.0, 5.0, 0.05));
        clear_out.push(lc(prim, &wall_rect, -1.0, &height_disc, 1.5, 5.0, 0.002));
        clear_out.push(lc(prim, &wall_rect, 0.0, &height_rect, 0.5, 5.0, 0.002));
    }
    clear_out.push(lc(&O::line([0.0, 6.0], [10.0, 6.0]), &wall_lin, 1.0, &height_none, 10.0, 0.0, 0.002));
    clear_out.push(lc(&O::line([0.0, 0.0], [10.0, 0.0]), &wall_rect, 0.0, &height_rect, 20.0, 4.0, 0.01));
    clear_out.push(lc(&O::arc([0.0, 0.0], 5.0, 0.0, std::f64::consts::PI, None, None), &wall_lin, -1.0, &height_disc, 2.0, 5.0, 0.002));
    let rect_ref: &dyn Fn(f64, f64) -> f64 = &height_rect;
    let disc_ref: &dyn Fn(f64, f64) -> f64 = &height_disc;
    let mut heights = Vec::new();
    for (x, y) in [(0.0, 0.0), (5.0, 5.0), (10.0, 10.0), (10.1, 5.0), (0.1, 9.9), (-0.01, 0.0)] {
        let h = if x < 5.0 { rect_ref } else { disc_ref };
        let rs: Vec<Value> = [0.0, 1.5, 3.0, 6.0, 10.0].iter().map(|&r| jv::num(LEAD::height_under(h, [x, y], r))).collect();
        heights.push(arr(vec![jv::num(x), jv::num(y), arr(rs)]));
    }
    let lead_out = obj(vec![
        ("consts", arr(vec![jv::strs(&LEAD::LEAD_KINDS), jv::num(LEAD::LEAD_LENGTH)])),
        ("newLead", new_lead),
        (
            "prim",
            obj(vec![
                ("all", lead_cases(&clear_all)),
                ("none", lead_cases(&clear_none)),
                ("a", lead_cases(&clear_a)),
                ("b", lead_cases(&clear_b)),
            ]),
        ),
        ("clear", arr(clear_out)),
        ("heights", arr(heights)),
    ]);
    check(&mut bad, "lead", &lead_out, "d90200c4d7936753");

    // ---------------------------------------------------------------- tabs
    let loop_a = vec![
        O::line([0.0, 0.0], [10.0, 0.0]),
        O::arc([10.0, 2.0], 2.0, -std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2, None, None),
        O::line([12.0, 2.0], [12.0, 8.0]),
        O::arc([10.0, 8.0], 2.0, 0.0, std::f64::consts::FRAC_PI_2, None, None),
        O::line([10.0, 10.0], [0.0, 10.0]),
        O::line([0.0, 10.0], [0.0, 0.0]),
    ];
    let loop_b = vec![
        O::line([0.0, 0.0], [4.0, 0.0]),
        O::arc([4.0, 2.0], 2.0, -std::f64::consts::FRAC_PI_2, std::f64::consts::PI, None, None),
        O::line([6.0, 4.0], [0.0, 4.0]),
        O::line([0.0, 4.0], [0.0, 0.0]),
    ];
    let loop_c = vec![O::circle([0.0, 0.0], 4.0, true, 0.0)];
    let loop_d = vec![O::line([0.0, 0.0], [10.0, 0.0]), O::line([10.0, 0.0], [10.0, 10.0]), O::line([10.0, 10.0], [0.0, 0.0])];
    let loops: [(&str, &Vec<Value>); 4] = [("A", &loop_a), ("B", &loop_b), ("C", &loop_c), ("D", &loop_d)];
    let share_pts_s = [-0.1, 0.0, 0.1, 0.25, 0.5, 0.75, 0.999, 1.0, 1.3, 2.5];
    let near_pts = [[3.0, 0.0], [5.0, 0.2], [12.0, 5.0], [11.0, 9.0], [0.0, 5.0], [6.0, 6.0], [10.0, 0.0], [11.9, 1.9], [25.0, 25.0]];
    let point_at_share =
        obj(loops.iter().map(|(k, lp)| (*k, arr(share_pts_s.iter().map(|&sv| jv::pt2(TABS::point_at_share(lp, sv))).collect()))).collect());
    let share_of_point =
        obj(loops.iter().map(|(k, lp)| (*k, arr(near_pts.iter().map(|&q| jv::num(TABS::share_of_point(lp, q))).collect()))).collect());
    let arc_of = obj(loops.iter().map(|(k, lp)| (*k, arr(near_pts.iter().map(|&q| jv::num(TABS::arc_of(lp, q))).collect()))).collect());
    let corners = obj(loops
        .iter()
        .map(|(k, lp)| {
            let degs = [30.0, 0.0, 30.0, 60.0, 90.0, 179.0];
            (*k, arr(degs.iter().map(|&d| arr(TABS::corner_spans(lp, d).iter().map(|sp| jv::pt2(*sp)).collect())).collect()))
        })
        .collect());
    let la = O::loop_length(&loop_a);
    let spans_a = TABS::corner_spans(&loop_a, 30.0);
    let zones_a = TABS::zones_of(&[2.0, 15.0, 30.0], 4.0, la);
    let check_share_cases: Vec<(f64, &[[f64; 2]], f64, f64, Vec<f64>)> = vec![
        (la, &spans_a, 0.5, 4.0, vec![]),
        (la, &spans_a, 0.5, 4.0, vec![0.52]),
        (la, &spans_a, 0.5, 4.0, vec![0.9]),
        (la, &spans_a, 0.25, 2.0, vec![]),
        (la, &spans_a, 0.0, 2.0, vec![]),
        (la, &spans_a, 0.97, 3.0, vec![]),
        (la, &spans_a, 0.5, la, vec![]),
        (la, &spans_a, 0.5, la + 1.0, vec![]),
        (0.0, &[], 0.5, 1.0, vec![]),
        (la, &spans_a, -0.25, 2.0, vec![0.5]),
        (la, &spans_a, 1.5, 2.0, vec![0.489]),
        (la, &spans_a, 0.5, 0.001, vec![0.5]),
    ];
    let check_share =
        arr(check_share_cases.iter().map(|(l, sp, sv, w, others)| code(TABS::check_share(*l, sp, *sv, *w, others))).collect());
    let check_tab_cases: Vec<(&Vec<Value>, f64, f64, Vec<f64>)> = vec![
        (&loop_a, 0.5, 4.0, vec![]),
        (&loop_a, 0.5, 4.0, vec![0.52]),
        (&loop_a, 0.25, 10.0, vec![]),
        (&loop_a, 0.25, 100.0, vec![]),
        (&loop_c, 0.5, 4.0, vec![]),
        (&loop_d, 0.5, 2.0, vec![]),
        (&loop_d, 0.999, 2.0, vec![]),
    ];
    let check_tab = arr(check_tab_cases.iter().map(|(lp, sv, w, others)| code(TABS::check_tab(lp, *sv, *w, others))).collect());
    let zones = arr(vec![
        arr(TABS::zones_of(&[1.0, 5.0, 12.5], 3.0, 20.0)),
        arr(TABS::zones_of(&[0.0, 20.0], 2.0, 20.0)),
        arr(TABS::zones_of(&[], 2.0, 10.0)),
        arr(TABS::zones_of(&[2.0, 1.0, 2.0], 1.0, 10.0)),
        arr(TABS::zones_of(&[19.5, 0.5, 10.0], 2.0, 20.0)),
    ]);
    let lc_len = O::loop_length(&loop_c);
    let pieces = arr(vec![
        arr(TABS::tab_pieces(&loop_a, &zones_a)),
        arr(TABS::tab_pieces(&loop_a, &[])),
        arr(TABS::tab_pieces(&loop_c, &TABS::zones_of(&[1.0, 20.0], 4.0, lc_len))),
        arr(TABS::tab_pieces(&loop_a, &TABS::zones_of(&[0.0, la], 4.0, la))),
    ]);
    let tabs_out = obj(vec![
        ("consts", arr(vec![jv::num(O::TAU), jv::num(O::EPS)])),
        ("pointAtShare", point_at_share),
        ("shareOfPoint", share_of_point),
        ("arcOf", arc_of),
        ("corners", corners),
        ("checkShare", check_share),
        ("checkTab", check_tab),
        ("zones", zones),
        ("pieces", pieces),
    ]);
    check(&mut bad, "tabs", &tabs_out, "2483161b57ee2f3b");

    // ---------------------------------------------------------------- sides and pins
    let sd0 = obj(vec![("about", s("x")), ("split", Value::Null), ("overlap", jv::num(0.5))]);
    let sd1 = obj(vec![("about", s("x")), ("split", jv::num(2.0)), ("overlap", jv::num(0.0))]);
    let sd2 = obj(vec![("about", s("y")), ("split", jv::num(3.5)), ("overlap", jv::num(1.0))]);
    let sd3 = obj(vec![("about", s("y")), ("overlap", jv::num(0.25))]);
    let sd4 = obj(vec![("about", s("x")), ("split", jv::num(100.0)), ("overlap", jv::num(2.0))]);
    let side_defs = vec![sd0, sd1, sd2, sd3, sd4];
    let model = || {
        obj(vec![
            ("box", obj(vec![("min", jv::nums(&[-5.0, -3.0, 0.0])), ("max", jv::nums(&[5.0, 3.0, 8.0]))])),
            (
                "stock0",
                obj(vec![
                    ("kind", s("box")),
                    ("min", jv::nums(&[-8.0, -6.0, -1.0])),
                    ("max", jv::nums(&[8.0, 6.0, 9.0])),
                    ("c", Value::Null),
                    ("r", Value::Null),
                ]),
            ),
        ])
    };
    let m_r = model();
    let m_c = model();
    let m_n = model();
    let limits =
        arr(side_defs.iter().map(|sd| arr(vec![C::side_limits(&m_r, sd), C::side_limits(&m_c, sd), C::side_limits(&m_n, sd)])).collect());
    let lb1 = obj(vec![
        ("box", obj(vec![("min", jv::nums(&[0.0, 0.0, -2.0])), ("max", jv::nums(&[10.0, 20.0, 6.0]))])),
        ("stock0", obj(vec![("min", jv::nums(&[-1.0, -1.0, -5.0])), ("max", jv::nums(&[11.0, 21.0, 7.0]))])),
    ]);
    let lb2 = obj(vec![
        ("box", obj(vec![("min", jv::nums(&[100.0, 100.0, 100.0])), ("max", jv::nums(&[100.0, 100.0, 100.0]))])),
        ("stock0", obj(vec![("min", jv::nums(&[0.0, 0.0, 0.0])), ("max", jv::nums(&[0.0, 0.0, 0.0]))])),
    ]);
    let limits_box = arr([&lb1, &lb2]
        .iter()
        .map(|m| {
            arr(vec![
                C::side_limits(m, &obj(vec![("about", s("x")), ("split", jv::num(1.0)), ("overlap", jv::num(0.5))])),
                C::side_limits(m, &obj(vec![("about", s("y")), ("overlap", jv::num(1.0))])),
            ])
        })
        .collect());
    let turn = arr(side_defs.iter().map(|sd| C::turn_line(&m_r, sd)).collect());
    let t1 = obj(vec![
        ("box", obj(vec![("min", jv::nums(&[-5.0, -3.0, 0.0])), ("max", jv::nums(&[5.0, 3.0, 8.0]))])),
        ("stock0", obj(vec![("min", jv::nums(&[-8.0, -6.0, -1.0])), ("max", jv::nums(&[8.0, 10.0, 9.0]))])),
    ]);
    let t2 = obj(vec![
        ("box", obj(vec![("min", jv::nums(&[-5.0, -3.0, 0.0])), ("max", jv::nums(&[5.0, 3.0, 8.0]))])),
        ("stock0", obj(vec![("min", jv::nums(&[-8.0, 1.0, -1.0])), ("max", jv::nums(&[14.0, 6.0, 9.0]))])),
    ]);
    let mut turn2 = Vec::new();
    for m in [&t1, &t2] {
        for sd in [obj(vec![("about", s("x")), ("overlap", jv::num(0.5))]), obj(vec![("about", s("y")), ("overlap", jv::num(0.5))])] {
            turn2.push(C::turn_line(m, &sd));
        }
    }
    let pin_dia_cases: Vec<(Value, Option<Value>)> = vec![
        (obj(vec![("pinDia", jv::num(5.0))]), Some(obj(vec![("d", jv::num(8.0))]))),
        (obj(vec![]), Some(obj(vec![("d", jv::num(8.0))]))),
        (obj(vec![("pinDia", Value::Null)]), Some(obj(vec![("d", jv::num(8.0))]))),
        (obj(vec![]), None),
        (obj(vec![]), Some(obj(vec![("d", jv::num(0.5))]))),
        (obj(vec![("pinDia", jv::num(2.5))]), None),
        (obj(vec![("pinDia", s("5"))]), Some(obj(vec![("d", jv::num(8.0))]))),
    ];
    let pin_dia = arr(pin_dia_cases.iter().map(|(sd, tool)| jv::num(C::pin_dia_of(sd, tool.as_ref()))).collect());
    let tool_r_pin_d = [(0.0, 0.0), (3.0, 6.0), (10.0, 6.0), (0.0, 20.0), (1.0, 2.0)];
    let mut propose = Vec::new();
    for sd in side_defs.iter().take(4) {
        for (tool_r, pin_d) in tool_r_pin_d {
            propose.push(C::propose_pins(&m_r, sd, tool_r, pin_d));
        }
    }
    let p1 = obj(vec![
        ("box", obj(vec![("min", jv::nums(&[-2.0, -1.0, 0.0])), ("max", jv::nums(&[2.0, 1.0, 5.0]))])),
        ("stock0", obj(vec![("min", jv::nums(&[-3.0, -2.0, 0.0])), ("max", jv::nums(&[3.0, 2.0, 5.0]))])),
    ]);
    let p2 = obj(vec![
        ("box", obj(vec![("min", jv::nums(&[0.0, 0.0, 0.0])), ("max", jv::nums(&[200.0, 200.0, 5.0]))])),
        ("stock0", obj(vec![("min", jv::nums(&[-10.0, -10.0, 0.0])), ("max", jv::nums(&[10.0, 10.0, 5.0]))])),
    ]);
    let p3 = obj(vec![
        ("box", obj(vec![("min", jv::nums(&[-100.0, -100.0, 0.0])), ("max", jv::nums(&[100.0, 100.0, 5.0]))])),
        ("stock0", obj(vec![("min", jv::nums(&[-10.0, -10.0, 0.0])), ("max", jv::nums(&[10.0, 10.0, 5.0]))])),
    ]);
    let sx = obj(vec![("about", s("x")), ("overlap", jv::num(0.5))]);
    let sy = obj(vec![("about", s("y")), ("overlap", jv::num(0.5))]);
    let propose2 = arr(vec![C::propose_pins(&p1, &sy, 0.0, 0.0), C::propose_pins(&p2, &sx, 0.0, 0.0), C::propose_pins(&p3, &sy, 0.0, 0.0)]);
    let twin_pts = [[0.0, 0.0], [0.0, 2.0], [0.0, -2.0], [0.0, 0.009], [0.0, 0.01], [0.0, -0.01], [5.0, 3.0]];
    let mut twin = Vec::new();
    for p in twin_pts {
        twin.push(opt(C::pin_twin(&m_r, &sx, &p)));
        twin.push(opt(C::pin_twin(&m_r, &sy, &p)));
    }
    twin.push(opt(C::pin_twin(&m_r, &side_defs[2], &[1.0, 3.5])));
    twin.push(opt(C::pin_twin(&m_r, &side_defs[2], &[1.0, 0.0])));
    twin.push(opt(C::pin_twin(&m_r, &side_defs[2], &[1.0, 10.0])));
    let problem_pts = [
        [0.0, 0.0],
        [0.0, 4.0],
        [8.0, 0.0],
        [7.5, 0.0],
        [7.0, 0.0],
        [-7.0, 0.0],
        [-7.0, 5.0],
        [0.0, 6.0],
        [0.0, 5.5],
        [5.0, 3.0],
        [5.5, 3.0],
    ];
    let problem_cases = [(0.0, 6.0), (2.0, 6.0), (0.0, 2.0), (3.0, 2.0), (0.5, 0.5)];
    let side_x = obj(vec![("about", s("x"))]);
    let sides_height_rect = |x: f64, y: f64| if x >= -5.0 && x <= 5.0 && y >= -3.0 && y <= 3.0 { 4.0 } else { f64::NEG_INFINITY };
    let sides_height_circ = |x: f64, y: f64| if x * x + (y - 1.0) * (y - 1.0) <= 9.0 { 2.5 } else { f64::NEG_INFINITY };
    let mut problem = Vec::new();
    for p in problem_pts {
        for (tool_r, pin_d) in problem_cases {
            problem.push(arr(vec![
                code_msg(C::pin_problem(&m_r, &side_x, &p, tool_r, pin_d, &sides_height_rect)),
                code_msg(C::pin_problem(&m_c, &side_x, &p, tool_r, pin_d, &sides_height_circ)),
                code_msg(C::pin_problem(&m_n, &side_x, &p, tool_r, pin_d, &height_none)),
            ]));
        }
    }
    let pin_sets: Vec<Vec<[f64; 2]>> = vec![
        vec![],
        vec![[0.0, 0.0]],
        vec![[0.0, 2.0], [0.0, -2.0]],
        vec![[0.0, 2.0]],
        vec![[3.0, 2.0], [3.0, -2.0], [0.0, 0.0]],
        vec![[0.0, 0.005], [0.0, -0.005]],
        vec![[-7.0, 5.0], [-7.0, -5.0]],
        vec![[1.0, 1.0]],
    ];
    let sides_with = |sd: &Value, pins: &[[f64; 2]]| -> Value {
        let mut o = sd.clone();
        let about = jv::s(sd, "about").to_string();
        let mut pairs: Vec<(&str, Value)> = vec![("about", s(&about))];
        if let Some(v) = sd.get("split") {
            pairs.push(("split", v.clone()));
        }
        pairs.push(("overlap", sd.get("overlap").cloned().unwrap_or(Value::Null)));
        pairs.push(("pins", arr(pins.iter().map(|p| jv::pt2(*p)).collect())));
        o = obj(pairs);
        o
    };
    let sx_ov = obj(vec![("about", s("x")), ("overlap", jv::num(0.5))]);
    let sy_ov = obj(vec![("about", s("y")), ("overlap", jv::num(0.5))]);
    let mut missing = Vec::new();
    for pins in &pin_sets {
        missing.push(C::pins_missing_twin(&m_r, &sides_with(&sx_ov, pins)));
        missing.push(C::pins_missing_twin(&m_r, &sides_with(&sy_ov, pins)));
    }
    let missing_no_pins = arr(vec![C::pins_missing_twin(&m_r, &sx_ov)]);

    let sides_out = obj(vec![
        ("limits", limits),
        ("limitsBox", limits_box),
        ("turn", turn),
        ("turn2", arr(turn2)),
        ("pinDia", pin_dia),
        ("propose", arr(propose)),
        ("propose2", propose2),
        ("twin", arr(twin)),
        ("problem", arr(problem)),
        ("missing", arr(missing)),
        ("missingNoPins", missing_no_pins),
    ]);
    check(&mut bad, "sides", &sides_out, "0f9b8e6df069b933");

    if !bad.is_empty() {
        panic!("oracle mismatch:\n{}", bad.join("\n"));
    }
}
