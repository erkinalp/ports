//! Oracle from node with app/mesh/curve.js, app/mesh/inflate.js and app/mesh.js at modelcraft-v0.14.0: cleanCurve,
//! newCurve, handles, sample, curveMesh, curveLines, insertAfter, addPoint, fromPoints, reverse, toType, cleanInflate,
//! outlineProblem, inflateOutline, curveOutlines, effectiveCurve and inflateCurve.
use cc_m3d::mesh_curve::{
    add_point, clean_curve, curve_lines, curve_mesh, from_points, handles, insert_after, new_curve, reverse, sample, to_type,
};
use cc_m3d::mesh_inflate::{PROFILES, clean_inflate, curve_outlines, effective_curve, inflate_curve, inflate_outline, outline_problem};
use cc_m3d::mesh_ws::Mesh;
use serde_json::{Value, json};

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-5 * (1.0 + b.abs())
}
fn f(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(|x| x.as_f64()).unwrap_or(f64::NAN)
}
fn v3(v: &Value, k: &str) -> [f64; 3] {
    let a = v.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default();
    [
        a.first().and_then(|x| x.as_f64()).unwrap_or(0.0),
        a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0),
        a.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0),
    ]
}
fn pn(got: [f64; 3], want: [f64; 3], what: &str) {
    assert!(near(got[0], want[0]) && near(got[1], want[1]) && near(got[2], want[2]), "{what}: got {got:?}, want {want:?}");
}
fn shp(m: &Mesh) -> (usize, usize, usize, usize) {
    let i = m.info();
    (i.verts, i.faces, i.edges, i.tris)
}
fn av(m: &Mesh) -> (f64, Option<f64>) {
    let i = m.info();
    (i.area, i.volume)
}
fn check_mesh(m: &Mesh, counts: (usize, usize, usize, usize), area: f64, vol: Option<f64>, what: &str) {
    assert_eq!(shp(m), counts, "{what} counts");
    let (a, v) = av(m);
    assert!(near(a, area), "{what} area {a} vs {area}");
    match vol {
        Some(w) => assert!(near(v.unwrap_or(f64::NAN), w), "{what} volume {v:?} vs {w}"),
        None => assert!(v.is_none(), "{what} volume none {v:?}"),
    }
}

#[test]
fn curve_oracle() {
    let messy = json!({
        "dim": "2d", "fill": 1, "extrude": -1, "caps": false, "taper": [0.5, "x", 2, -3],
        "bevel": {"depth": 9, "resolution": 99},
        "text": {"string": "Hi\u{0001}there\nline", "height": 0.5, "weight": 2},
        "inflate": {"height": 9, "profile": "nope", "detail": 0.001},
        "splines": [
            {"type": "bezier", "cyclic": 1, "resolution": 0.2, "order": 9, "points": [
                {"p": [0, 0, 0], "h": "vector", "w": 0, "radius": -1, "tilt": 1000000000},
                {"p": [1, 0, 0], "hl": "bad"}, {"p": "x"}, {"p": [1000000000, 0, 0]}
            ]},
            {"type": "nope", "points": [{"p": [0, 0, 0]}, {"p": [1, 0, 0]}]},
            {"type": "poly", "points": [{"p": [0, 0, 0]}]},
            {"type": "nurbs", "cyclic": false, "order": 1, "resolution": 100, "points": [
                {"p": [2, 0, 0]},
                {"p": [3, 0, 0], "hl": [2.5, 0, 0], "hr": [3.5, 0, 0], "h": "free", "w": 3, "radius": 2, "tilt": 0.5}
            ]}
        ]
    });
    let c = clean_curve(&messy).unwrap();
    assert_eq!(c["dim"], "2d", "JS clean dim");
    assert_eq!(c["fill"], true, "JS clean fill");
    assert!(near(f(&c, "extrude"), 0.0) && c["caps"] == false, "JS clean extrude/caps");
    let taper: Vec<f64> = c["taper"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    assert_eq!(taper, vec![0.5, 1.0, 2.0, 0.0], "JS clean taper");
    assert_eq!((f(&c["bevel"], "depth"), f(&c["bevel"], "resolution")), (9.0, 16.0), "JS clean bevel");
    assert_eq!(c["text"]["string"], "Hi there\nline", "JS clean text");
    assert!(near(f(&c["text"], "height"), 0.5) && near(f(&c["text"], "weight"), 0.5), "JS clean text numbers");
    assert_eq!(c["inflate"]["profile"], "round", "JS clean inflate profile");
    assert!(near(f(&c["inflate"], "height"), 9.0) && f(&c["inflate"], "detail") == 0.001, "JS clean inflate numbers");
    assert_eq!(c["inflate"]["heightMode"], "length", "JS clean inflate mode");
    assert_eq!(c["inflate"]["src"], Value::Null, "JS clean inflate src");
    let sp = c["splines"].as_array().unwrap();
    assert_eq!(sp.len(), 2, "JS clean splines kept");
    assert_eq!(
        (sp[0]["type"].as_str(), sp[0]["cyclic"].as_bool(), f(&sp[0], "resolution"), f(&sp[0], "order")),
        (Some("bezier"), Some(true), 1.0, 6.0),
        "JS clean spline 0"
    );
    assert_eq!(sp[0]["points"].as_array().unwrap().len(), 2, "JS clean spline 0 points");
    let p0 = &sp[0]["points"][0];
    assert_eq!((p0["h"].as_str(), f(p0, "w"), f(p0, "radius"), f(p0, "tilt")), (Some("vector"), 1e-6, 0.0, 0.0), "JS clean point 0");
    pn(v3(p0, "hl"), [0.0, 0.0, 0.0], "JS clean point 0 hl fallback");
    pn(v3(&sp[0]["points"][1], "p"), [1.0, 0.0, 0.0], "JS clean point 1 p");
    assert_eq!(
        (sp[1]["type"].as_str(), sp[1]["cyclic"].as_bool(), f(&sp[1], "resolution"), f(&sp[1], "order")),
        (Some("nurbs"), Some(false), 64.0, 2.0),
        "JS clean spline 1"
    );
    assert_eq!(sp[1]["points"][1]["hl"], json!([2.5, 0.0, 0.0]), "JS clean spline 1 hl");
    assert_eq!(sp[1]["points"][1]["hr"], json!([3.5, 0.0, 0.0]), "JS clean spline 1 hr");
    assert!(clean_curve(&Value::Null).is_none() && clean_curve(&json!({})).is_none(), "JS cleanNull");
    assert!(clean_curve(&json!({"splines": [{"type": "poly", "points": [{"p": [0, 0, 0]}]}]})).is_none(), "JS clean one-point spline");

    // newCurve
    for (kind, ty, cyclic, dim, n, p0, pl) in [
        ("bezier", "bezier", false, "3d", 4, [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ("nurbs", "nurbs", false, "3d", 4, [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ("bezier-circle", "bezier", true, "2d", 4, [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        ("nurbs-circle", "nurbs", true, "2d", 8, [1.080614, 0.0, 0.0], [0.764109, -0.764109, 0.0]),
        ("path", "nurbs", false, "3d", 5, [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
    ] {
        let c = new_curve(kind, 2.0);
        assert_eq!(c["dim"], dim, "JS new_{kind} dim");
        assert_eq!(c["fill"], false);
        assert_eq!((f(&c["bevel"], "depth"), f(&c["bevel"], "resolution")), (0.05, 4.0), "JS new_{kind} bevel");
        assert_eq!(c["caps"].as_bool(), Some(true), "JS new_{kind} caps");
        assert_eq!(c["taper"], json!([1.0]), "JS new_{kind} taper");
        let s = &c["splines"][0];
        assert_eq!((s["type"].as_str(), s["cyclic"].as_bool()), (Some(ty), Some(cyclic)), "JS new_{kind} spline type");
        assert_eq!(s["points"].as_array().unwrap().len(), n, "JS new_{kind} points");
        pn(v3(&s["points"][0], "p"), p0, &format!("JS new_{kind} p0"));
        pn(v3(&s["points"][n - 1], "p"), pl, &format!("JS new_{kind} pl"));
        if kind == "bezier-circle" {
            pn(v3(&s["points"][0], "hl"), [1.0, -0.552285, 0.0], "JS new bezier-circle hl");
            pn(v3(&s["points"][0], "hr"), [1.0, 0.552285, 0.0], "JS new bezier-circle hr");
            assert_eq!(s["points"][0]["h"], "free", "JS new bezier-circle h free");
            pn(v3(&s["points"][3], "hl"), [-0.552285, -1.0, 0.0], "JS new bezier-circle pl hl");
        }
        if kind == "nurbs-circle" {
            assert_eq!(f(s, "order"), 3.0, "JS new nurbs-circle order");
        }
    }

    // handles and sample
    let spb = json!({"type": "bezier", "cyclic": false, "resolution": 4, "order": 4, "points": [
        {"p": [0, 0, 0], "hl": [0, 0, 0], "hr": [0, 0, 0], "h": "auto", "w": 1, "radius": 1, "tilt": 0},
        {"p": [1, 1, 0], "hl": [0.5, 0.5, 0], "hr": [1.5, 1.5, 0], "h": "free", "w": 1, "radius": 2, "tilt": 0.2},
        {"p": [2, 0, 0], "hl": [1.8, 0.2, 0], "hr": [2.2, -0.2, 0], "h": "vector", "w": 1, "radius": 1, "tilt": 0.5}
    ]});
    let h = handles(&spb);
    let hpts = h["points"].as_array().unwrap();
    assert_eq!(hpts[0]["h"], "auto");
    pn(v3(&hpts[0], "hl"), [0.0, 0.0, 0.0], "JS handles p0 hl");
    pn(v3(&hpts[0], "hr"), [0.333333, 0.333333, 0.0], "JS handles p0 hr");
    pn(v3(&hpts[1], "hl"), [0.5, 0.5, 0.0], "JS handles p1 hl free kept");
    pn(v3(&hpts[1], "hr"), [1.5, 1.5, 0.0], "JS handles p1 hr free kept");
    pn(v3(&hpts[2], "hl"), [1.666667, 0.333333, 0.0], "JS handles p2 hl vector");
    pn(v3(&hpts[2], "hr"), [2.0, 0.0, 0.0], "JS handles p2 hr");
    let s = sample(&spb);
    assert_eq!((s.closed, s.pts.len()), (false, 9), "JS sampleBez counts");
    assert!(near(s.length, 3.051556), "JS sampleBez length {}", s.length);
    let first: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [0.226563, 0.226563, 0.0], [0.4375, 0.4375, 0.0], [0.679688, 0.679688, 0.0]];
    let ss: [f64; 4] = [0.0, 0.104998, 0.202755, 0.314994];
    let rad: [f64; 4] = [1.0, 1.25, 1.5, 1.75];
    let til: [f64; 4] = [0.0, 0.05, 0.1, 0.15];
    for i in 0..4 {
        let q = &s.pts[i];
        pn(q.p, first[i], &format!("JS sampleBez p{i}"));
        pn(q.t, [0.707107, 0.707107, 0.0], &format!("JS sampleBez t{i}"));
        assert!(near(q.s, ss[i]) && near(q.radius, rad[i]) && near(q.tilt, til[i]), "JS sampleBez attrs {i}");
    }
    assert!(near(s.pts[8].s, 1.0) && near(s.pts[8].p[0], 2.0), "JS sampleBez last");
    let nspc_pts: Vec<Value> = (0..5)
        .map(|i| {
            let a = i as f64 * 1.2;
            let (c, s) = (a.cos(), a.sin());
            json!({"p": [c, s, 0], "hl": [0, 0, 0], "hr": [0, 0, 0], "h": "auto", "w": 1 + (i % 2), "radius": 1, "tilt": 0})
        })
        .collect();
    let nspc = json!({"type": "nurbs", "cyclic": true, "resolution": 3, "order": 3, "points": nspc_pts});
    let cs = sample(&nspc);
    assert_eq!((cs.closed, cs.pts.len()), (true, 15), "JS sampleNurbsClosed counts");
    assert!(near(cs.length, 5.045202), "JS sampleNurbsClosed length {}", cs.length);
    pn(cs.pts[0].p, [0.574905, 0.621359, 0.0], "JS sampleNurbsClosed p0");
    pn(cs.pts[0].t, [-0.528603, 0.848869, 0.0], "JS sampleNurbsClosed t0");
    pn(cs.pts[1].p, [0.409158, 0.803499, 0.0], "JS sampleNurbsClosed p1");
    assert!(near(cs.pts[1].s, 0.048812), "JS sampleNurbsClosed s1");
    let psp_pts: Vec<Value> = [[0, 0, 0], [1, 0, 0], [1, 1, 0]]
        .iter()
        .map(|p| json!({"p": p, "hl": p, "hr": p, "h": "auto", "w": 1, "radius": 1.5, "tilt": 0.1}))
        .collect();
    let psp = json!({"type": "poly", "cyclic": true, "resolution": 12, "order": 4, "points": psp_pts});
    let ps = sample(&psp);
    assert_eq!((ps.closed, ps.pts.len()), (true, 3), "JS samplePoly counts");
    assert!(near(ps.length, 3.414214), "JS samplePoly length");
    pn(ps.pts[0].t, [0.0, -1.0, 0.0], "JS samplePoly t0");
    assert!(near(ps.pts[1].s, 0.292893) && near(ps.pts[2].s, 0.585786), "JS samplePoly s");
    let nsp = new_curve("nurbs", 1.0);
    let ns = sample(&nsp["splines"][0]);
    assert_eq!((ns.closed, ns.pts.len()), (false, 37), "JS sampleNurbs counts");
    assert!(near(ns.length, 1.053156), "JS sampleNurbs length");
    pn(ns.pts[0].p, [-0.5, 0.0, 0.0], "JS sampleNurbs p0");
    pn(ns.pts[1].p, [-0.472222, 0.019129, 0.0], "JS sampleNurbs p1");
    assert!(near(ns.pts[1].s, 0.032025), "JS sampleNurbs s1");

    // curveMesh shapes
    let mb = curve_mesh(&new_curve("bezier", 1.0)).unwrap();
    check_mesh(&mb, (740, 722, 1460, 1476), 0.237989, Some(0.002886), "JS meshBez");
    pn(mb.pos(0), [-0.5, 0.0, 0.025], "JS meshBez p0");
    pn(mb.pos(1), [-0.49499, -0.005881, 0.023776], "JS meshBez p1");
    let mn = curve_mesh(&new_curve("nurbs", 1.0)).unwrap();
    check_mesh(&mn, (740, 722, 1460, 1476), 0.168573, Some(0.002033), "JS meshNurbs");
    pn(mn.pos(1), [-0.495618, -0.006363, 0.023776], "JS meshNurbs p1");
    let mp = curve_mesh(&new_curve("path", 2.0)).unwrap();
    check_mesh(&mp, (980, 962, 1940, 1956), 0.641189, Some(0.015451), "JS meshPath");
    pn(mp.pos(0), [-1.0, 0.0, -0.05], "JS meshPath p0");
    pn(mp.pos(1), [-1.0, 0.015451, -0.047553], "JS meshPath p1");
    let path_splines = new_curve("path", 2.0)["splines"].clone();
    let rib = clean_curve(&json!({"splines": path_splines, "extrude": 0.2, "bevel": {"depth": 0, "resolution": 4}, "caps": true})).unwrap();
    let mr = curve_mesh(&rib).unwrap();
    check_mesh(&mr, (98, 48, 145, 96), 0.8, None, "JS meshRibbon");
    pn(mr.pos(0), [-1.0, -0.2, 0.0], "JS meshRibbon p0");
    let mut circ = new_curve("bezier-circle", 2.0);
    circ["fill"] = json!(true);
    let mc = curve_mesh(&circ).unwrap();
    check_mesh(&mc, (528, 572, 1098, 1052), 7.280401, Some(0.338117), "JS meshCircleFill");
    pn(mc.pos(0), [1.0, 0.0, -0.05], "JS meshCircleFill p0");
    pn(mc.pos(1), [0.990871, 0.135694, -0.05], "JS meshCircleFill p1");
    let poly = |pts: &[[f64; 2]]| -> Value {
        let points: Vec<Value> = pts
            .iter()
            .map(|p| json!({"p": [p[0], p[1], 0], "hl": [p[0], p[1], 0], "hr": [p[0], p[1], 0], "h": "auto", "w": 1, "radius": 1, "tilt": 0}))
            .collect();
        json!({"type": "poly", "cyclic": true, "resolution": 12, "order": 4, "points": points})
    };
    let outer = poly(&[[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]);
    let hole = poly(&[[-0.4, -0.4], [-0.4, 0.4], [0.4, 0.4], [0.4, -0.4]]);
    let wh = clean_curve(&json!({"dim": "2d", "fill": true, "extrude": 0.2, "bevel": {"depth": 0.05, "resolution": 2}, "splines": [outer.clone(), hole.clone()]})).unwrap();
    let mh = curve_mesh(&wh).unwrap();
    check_mesh(&mh, (64, 72, 136, 128), 12.939264, Some(1.946), "JS meshHole");
    pn(mh.pos(0), [-1.0, -1.0, -0.25], "JS meshHole p0");
    pn(mh.pos(1), [1.0, -1.0, -0.25], "JS meshHole p1");
    let fh =
        clean_curve(&json!({"dim": "2d", "fill": true, "extrude": 0, "bevel": {"depth": 0, "resolution": 4}, "splines": [outer, hole]}))
            .unwrap();
    let mfh = curve_mesh(&fh).unwrap();
    check_mesh(&mfh, (8, 8, 16, 8), 3.36, None, "JS meshFlatHole");
    pn(mfh.pos(0), [-1.0, -1.0, 0.0], "JS meshFlatHole p0");
    let taper_curve = clean_curve(&json!({"dim": "3d", "taper": [0.5, 1.5, 0.8], "bevel": {"depth": 0.1, "resolution": 2}, "extrude": 0, "splines": [{"type": "poly", "cyclic": false, "resolution": 12, "order": 4, "points": [{"p": [0, 0, 0], "radius": 1, "tilt": 0}, {"p": [1, 0, 0.5], "radius": 2, "tilt": 0.3}, {"p": [1, 1, 1], "radius": 0.5, "tilt": 0.8}]}]})).unwrap();
    let mt = curve_mesh(&taper_curve).unwrap();
    check_mesh(&mt, (36, 26, 60, 68), 2.229864, Some(0.187839), "JS meshTapered");
    pn(mt.pos(0), [0.0, -0.05, 0.0], "JS meshTapered p0");
    pn(mt.pos(1), [0.01118, -0.043301, -0.022361], "JS meshTapered p1");
    let open_curve = clean_curve(&json!({"splines": [{"type": "poly", "cyclic": false, "resolution": 12, "order": 4, "points": [{"p": [0, 0, 0]}, {"p": [1, 0, 0]}, {"p": [1, 1, 0]}]}], "bevel": {"depth": 0.05, "resolution": 2}})).unwrap();
    let mo = curve_mesh(&open_curve).unwrap();
    check_mesh(&mo, (36, 26, 60, 68), 0.592663, Some(0.012803), "JS meshOpenPoly");
    pn(mo.pos(0), [0.0, 0.0, -0.05], "JS meshOpenPoly p0");
    pn(mo.pos(1), [0.0, 0.025, -0.043301], "JS meshOpenPoly p1");

    // curveLines and editing helpers
    let lines = curve_lines(&new_curve("bezier", 1.0));
    assert_eq!(lines.len(), 216, "JS lines count");
    let want_lines = [-0.5_f32, 0.0, 0.0, -0.472584, 0.023356, 0.0, -0.472584, 0.023356, 0.0];
    for (i, w) in want_lines.iter().enumerate() {
        assert!((lines[i] - w).abs() < 1e-5, "JS lines[{i}] = {} vs {w}", lines[i]);
    }
    let sp1 = &new_curve("bezier", 1.0)["splines"][0];
    let ins = insert_after(sp1, 0);
    assert_eq!(ins["points"].as_array().unwrap().len(), 5, "JS insertAfter n");
    assert_eq!(ins["points"][0]["h"], "free", "JS insertAfter h0 free");
    pn(v3(&ins["points"][0], "hr"), [-0.444444, 0.041667, 0.0], "JS insertAfter hr0");
    pn(v3(&ins["points"][4], "hl"), [0.388889, -0.083333, 0.0], "JS insertAfter pl hl");
    assert_eq!(insert_after(sp1, 3), *sp1, "JS insertAfter end returns the spline");
    let poly_sp = json!({"type": "poly", "cyclic": true, "resolution": 12, "order": 4, "points": [{"p": [0, 0, 0], "hl": [0, 0, 0], "hr": [0, 0, 0], "h": "auto", "w": 1, "radius": 1, "tilt": 0}, {"p": [2, 0, 0], "hl": [2, 0, 0], "hr": [2, 0, 0], "h": "auto", "w": 3, "radius": 2, "tilt": 0.4}]});
    let insp = insert_after(&poly_sp, 0);
    assert_eq!(insp["points"].as_array().unwrap().len(), 3, "JS insertAfterPoly n");
    pn(v3(&insp["points"][2], "p"), [2.0, 0.0, 0.0], "JS insertAfterPoly pl");
    pn(v3(&insp["points"][1], "p"), [1.0, 0.0, 0.0], "JS insertAfterPoly mid");
    assert!(near(f(&insp["points"][1], "w"), 2.0) && near(f(&insp["points"][1], "radius"), 1.5), "JS insertAfterPoly w/radius");
    let np = json!({"p": [0.5, 0.5, 0], "hl": [0, 0, 0], "hr": [0, 0, 0], "h": "auto", "w": 1, "radius": 1, "tilt": 0});
    let apv = add_point(sp1, 1, &np, true, Some([0.4, 0.6, 0.0]), true);
    assert_eq!(apv["points"].as_array().unwrap().len(), 5, "JS addPoint n");
    pn(v3(&apv["points"][1], "p"), [0.5, 0.5, 0.0], "JS addPoint at1 p");
    pn(v3(&apv["points"][1], "hl"), [0.4, 0.6, 0.0], "JS addPoint at1 hl (drag in front)");
    pn(v3(&apv["points"][1], "hr"), [0.689867, 0.6424, 0.0], "JS addPoint at1 hr");
    assert_eq!(apv["points"][1]["h"], "free", "JS addPoint at1 free");
    pn(v3(&apv["points"][0], "hr"), [-0.5, 0.0, 0.0], "JS addPoint h0");
    pn(v3(&apv["points"][2], "hl"), [-0.166667, 0.25, 0.0], "JS addPoint h2");
    // JS addPoint mutates the point object it is given (the inserted point becomes `at`), so a second call with the same
    // `np` sees the first call's handles; the Rust port clones it, matching a fresh point: smooth handles from the placed
    // point, then the drag on the chosen side
    let apv2 = add_point(sp1, 1, &np, true, None, false);
    pn(v3(&apv2["points"][1], "hl"), [0.201858, 0.276393, 0.0], "JS addPoint no-drag hl from the smooth point");
    pn(v3(&apv2["points"][1], "hr"), [0.689867, 0.6424, 0.0], "JS addPoint no-drag hr");
    let apv_out = add_point(sp1, 1, &np, true, Some([0.4, 0.6, 0.0]), false);
    pn(v3(&apv_out["points"][1], "hl"), [0.201858, 0.276393, 0.0], "JS addPoint drag-out hl");
    pn(v3(&apv_out["points"][1], "hr"), [0.4, 0.6, 0.0], "JS addPoint drag-out hr");
    // the JS addPoint mutates the passed point object; the Rust port clones it, so a poly spline keeps the point as given
    let apv3 = add_point(&poly_sp, 1, &np, true, Some([0.4, 0.6, 0.0]), true);
    assert_eq!(apv3["points"][1]["h"], "auto", "poly addPoint leaves the point smooth");
    pn(v3(&apv3["points"][1], "hl"), [0.0, 0.0, 0.0], "poly addPoint keeps hl");
    let fp = from_points(&[[0.0, 0.0, 0.0], [1.0, 2.0, 0.0], [2.0, 0.0, 0.0]], true);
    assert_eq!(
        (fp["type"].as_str(), fp["cyclic"].as_bool(), fp["points"].as_array().unwrap().len()),
        (Some("bezier"), Some(true), 3),
        "JS fromPoints"
    );
    pn(v3(&fp["points"][0], "p"), [0.0, 0.0, 0.0], "JS fromPoints p0");
    let rev = reverse(sp1);
    assert_eq!(rev["points"].as_array().unwrap().len(), 4, "JS reverse n");
    pn(v3(&rev["points"][0], "p"), [0.5, 0.0, 0.0], "JS reverse p0");
    let tt = to_type(sp1, "nurbs");
    assert_eq!((tt["type"].as_str(), f(&tt, "order")), (Some("nurbs"), 4.0), "JS toType");
    let mut spf = sp1.clone();
    spf["type"] = json!("poly");
    for q in spf["points"].as_array_mut().unwrap() {
        q["h"] = json!("free");
    }
    let tbz = to_type(&spf, "bezier");
    assert_eq!(tbz["type"], "bezier", "JS toTypeBez type");
    assert!(tbz["points"].as_array().unwrap().iter().all(|q| q["h"] == "auto"), "JS toTypeBez free becomes auto");

    // ---- inflate ----
    assert_eq!(PROFILES.to_vec(), vec!["round", "flat", "pointed"], "JS PROFILES");
    let ci = clean_inflate(
        &json!({"height": 9999999, "heightMode": "share", "profile": "flat", "sides": "one", "detail": 0, "follow": false, "src": "d12"}),
    )
    .unwrap();
    assert_eq!(
        (ci["heightMode"].as_str(), ci["profile"].as_str(), ci["sides"].as_str(), ci["follow"].as_bool(), ci["src"].as_str()),
        (Some("share"), Some("flat"), Some("one"), Some(false), Some("d12")),
        "JS cleanInflate"
    );
    assert!(near(f(&ci, "height"), 1000000.0) && near(f(&ci, "detail"), 1e-6), "JS cleanInflate numbers");
    assert!(clean_inflate(&Value::Null).is_none() && clean_inflate(&json!("x")).is_none(), "JS cleanInflate bad");
    let ci2 = clean_inflate(&json!({"height": "a"})).unwrap();
    assert!(
        near(f(&ci2, "height"), 0.25)
            && ci2["heightMode"] == "length"
            && ci2["profile"] == "round"
            && ci2["sides"] == "both"
            && ci2["follow"] == true
            && ci2["src"] == Value::Null,
        "JS cleanInflate defaults"
    );
    let long_src = "x".repeat(80);
    assert_eq!(clean_inflate(&json!({"src": long_src})).unwrap()["src"], Value::Null, "JS cleanInflate long src");
    let sq = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let sqo = vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let hole_l = vec![[-0.4, -0.4], [-0.4, 0.4], [0.4, 0.4], [0.4, -0.4]];
    assert_eq!(outline_problem(&[sq.clone()]), None, "JS problems ok");
    assert_eq!(outline_problem(&[sqo.clone(), hole_l.clone()]), None, "JS problems hole");
    assert_eq!(outline_problem(&[vec![[0.0, 0.0], [1.0, 0.0]]]), Some("empty"), "JS problems small");
    assert_eq!(outline_problem(&[]), Some("empty"), "JS problems empty");
    assert_eq!(outline_problem(&[vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]]]), Some("crossing"), "JS problems bowtie");
    assert_eq!(outline_problem(&[vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]]), Some("empty"), "JS problems collinear");
    let m = inflate_outline(&[sq.clone()], &json!({"detail": 0.25, "height": 0.2})).unwrap();
    check_mesh(&m, (40, 64, 96, 64), 2.106892, Some(0.106144), "JS sqRound");
    pn(m.pos(0), [0.0, 0.0, 0.0], "JS sqRound p0");
    pn(m.pos(1), [0.25, 0.0, 0.0], "JS sqRound p1");
    pn(m.pos(39), [0.0, 0.25, 0.0], "JS sqRound plast");
    let m = inflate_outline(&[sq.clone()], &json!({"detail": 0.25, "height": 0.2, "profile": "flat"})).unwrap();
    check_mesh(&m, (40, 64, 96, 64), 2.134446, Some(0.119924), "JS sqFlat");
    let m = inflate_outline(&[sq.clone()], &json!({"detail": 0.25, "height": 0.2, "profile": "pointed", "sides": "one"})).unwrap();
    check_mesh(&m, (40, 64, 96, 64), 2.02341, Some(0.034249), "JS sqPointed");
    let m = inflate_outline(&[sq.clone()], &json!({"detail": 0.25, "height": 0.2, "heightMode": "share", "z": 5})).unwrap();
    check_mesh(&m, (40, 64, 96, 64), 2.106892, Some(0.106144), "JS sqShare");
    pn(m.pos(0), [0.0, 0.0, 5.0], "JS sqShare p0");
    let b = m.bounds().unwrap();
    assert!(near(b.min[2], 4.852858) && near(b.max[2], 5.147142), "JS sqShare bbox");
    let m = inflate_outline(&[sqo.clone(), hole_l.clone()], &json!({"detail": 0.25, "height": 0.15})).unwrap();
    check_mesh(&m, (106, 208, 312, 208), 6.94467, Some(0.240958), "JS holeRound");
    pn(m.pos(0), [-1.0, -1.0, 0.0], "JS holeRound p0");
    pn(m.pos(1), [-0.75, -1.0, 0.0], "JS holeRound p1");
    pn(m.pos(105), [-1.0, -0.75, 0.0], "JS holeRound plast");
    assert_eq!(inflate_outline(&[sq.clone()], &json!({"detail": 2})).err(), Some("thin"), "JS thin");
    assert_eq!(inflate_outline(&[sq.clone()], &json!({"detail": 0.001})).err(), Some("toomany"), "JS toomany");
    assert_eq!(
        inflate_outline(&[vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]]], &json!({"detail": 0.25})).err(),
        Some("crossing"),
        "JS bowtie"
    );
    let mp = |pts: &[[f64; 2]], z: f64| -> Value {
        let points: Vec<Value> = pts
            .iter()
            .map(|p| json!({"p": [p[0], p[1], z], "hl": [p[0], p[1], z], "hr": [p[0], p[1], z], "h": "auto", "w": 1, "radius": 1, "tilt": 0}))
            .collect();
        json!({"type": "poly", "cyclic": true, "resolution": 12, "order": 4, "points": points})
    };
    let curve = json!({"dim": "2d", "fill": false, "extrude": 0, "bevel": {"depth": 0.02, "resolution": 2}, "caps": true, "taper": [1], "splines": [mp(&sq, 2.0)]});
    let (loops, z) = curve_outlines(&curve).unwrap();
    assert_eq!(loops.len(), 1, "JS curveOutlines loops");
    assert_eq!(loops[0], sq, "JS curveOutlines points");
    assert!(near(z, 2.0), "JS curveOutlines z");
    let open_c = json!({"splines": [{"type": "poly", "cyclic": false, "resolution": 12, "order": 4, "points": [{"p": [0, 0, 0]}, {"p": [1, 0, 0]}, {"p": [1, 1, 0]}]}]});
    assert_eq!(curve_outlines(&open_c).err(), Some("open"), "JS openErr");
    let tilt_c = json!({"splines": [{"type": "poly", "cyclic": true, "resolution": 12, "order": 4, "points": [{"p": [0, 0, 0]}, {"p": [1, 0, 0.5]}, {"p": [1, 1, 0]}]}]});
    assert_eq!(curve_outlines(&tilt_c).err(), Some("notflat"), "JS notflatErr");
    assert_eq!(curve_outlines(&json!({"splines": []})).err(), Some("empty"), "JS emptyErr");
    let m = inflate_curve(&curve, &json!({"height": 0.2, "profile": "round", "detail": 0.25, "sides": "both"})).unwrap();
    check_mesh(&m, (40, 64, 96, 64), 2.106892, Some(0.106144), "JS inflateCurve");
    pn(m.pos(0), [0.0, 0.0, 2.0], "JS inflateCurve p0");
    pn(m.pos(1), [0.25, 0.0, 2.0], "JS inflateCurve p1");
    let src_curve = json!({"splines": [mp(&[[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]], 0.0)]});
    let mut defs = std::collections::HashMap::new();
    defs.insert("d3".to_string(), json!({"curve": src_curve}));
    let sq_sp = mp(&sq, 0.0);
    let fol = json!({"splines": [sq_sp.clone()], "inflate": {"height": 0.1, "follow": true, "src": "d3", "detail": 0.25}});
    let eff = effective_curve(&defs, &fol);
    assert_eq!(eff["splines"][0]["points"].as_array().unwrap().len(), 4, "JS effective n");
    pn(v3(&eff["splines"][0]["points"][2], "p"), [2.0, 2.0, 0.0], "JS effective p2");
    let not_fol = json!({"splines": [sq_sp.clone()], "inflate": {"height": 0.1, "follow": false, "src": "d3"}});
    let eff2 = effective_curve(&defs, &not_fol);
    assert_eq!(eff2["splines"][0]["points"].as_array().unwrap().len(), 4, "JS effectiveNo n");
    pn(v3(&eff2["splines"][0]["points"][2], "p"), [1.0, 1.0, 0.0], "JS effectiveNo keeps its own splines");
    let inflated_curve = json!({"dim": "2d", "fill": false, "extrude": 0, "bevel": {"depth": 0.02, "resolution": 2}, "caps": true, "taper": [1], "splines": [sq_sp.clone()], "inflate": {"height": 0.2, "profile": "round", "detail": 0.25, "sides": "both", "follow": false}});
    let mi = curve_mesh(&inflated_curve).unwrap();
    check_mesh(&mi, (40, 64, 96, 64), 2.106892, Some(0.106144), "JS meshInflated");
    pn(mi.pos(0), [0.0, 0.0, 0.0], "JS meshInflated p0");
    let open_spline = open_c["splines"][0].clone();
    let bad_inflated = json!({"dim": "2d", "fill": false, "extrude": 0, "bevel": {"depth": 0.02, "resolution": 2}, "caps": true, "taper": [1], "splines": [open_spline], "inflate": {"height": 0.2, "profile": "round", "detail": 0.25, "sides": "both", "follow": false}});
    let mb = curve_mesh(&bad_inflated).unwrap();
    assert_eq!(shp(&mb), (0, 0, 0, 0), "JS meshInflatedBad is empty");
}
