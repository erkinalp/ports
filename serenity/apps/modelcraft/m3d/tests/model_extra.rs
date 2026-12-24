//! JS-oracle tests for the 0.7–0.16 additions in `cc_m3d::model_extra` (model.js at tag modelcraft-v0.16.0, run under
//! Node v26): the divide cluster (dividePlan / divideEdges / resegmentCurve / curveRun), multi-face Follow me
//! (followMeMany, 0.14 MW.312), invertHidden (0.15 MW.720) and wholeScope / clearOwnColors. Expected values are the
//! Node output.

use cc_m3d::Model;
use cc_m3d::def::{Def, Inst};
use cc_m3d::edges::{EdgeOpts, add_edge};
use cc_m3d::i18n::t;
use cc_m3d::model_extra::*;
use cc_m3d::ops::{arc_pts, curve_edges, tag_curve};
use cc_m3d::paint::paint_faces;
use cc_m3d::vec::{P3, cross, dot, ident};

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}
fn p3(a: P3, b: P3) -> bool {
    close(a[0], b[0], 1e-9) && close(a[1], b[1], 1e-9) && close(a[2], b[2], 1e-9)
}

fn new_face(d: &mut Def, pts: &[P3], hint: P3) -> f64 {
    let before: Vec<f64> = d.faces.keys().collect();
    cc_m3d::ops::add_polygon(d, pts, Some(hint)).unwrap();
    d.faces.keys().find(|id| !before.contains(id)).unwrap()
}

fn rect_pts(p: P3, u: P3, v: P3, w: f64, h: f64) -> Vec<P3> {
    vec![
        p,
        [p[0] + u[0] * w, p[1] + u[1] * w, p[2] + u[2] * w],
        [p[0] + u[0] * w + v[0] * h, p[1] + u[1] * w + v[1] * h, p[2] + u[2] * w + v[2] * h],
        [p[0] + v[0] * h, p[1] + v[1] * h, p[2] + v[2] * h],
    ]
}

// ---------------------------------------------------------------------------------------------------- divide

#[test]
fn divide_straight_edge() {
    let d = &mut Def::new("root", "root", "Model");
    let eid = add_edge(d, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], EdgeOpts { no_faces: true, hint: None })[0];
    let plan = divide_plan(d, &DivideWhat::Edge(eid), 4).unwrap().unwrap();
    assert!(!plan.resegment && close(plan.length, 1.0, 1e-12));
    assert_eq!(plan.points.len(), 3);
    for (i, want) in [[0.25, 0.0, 0.0], [0.5, 0.0, 0.0], [0.75, 0.0, 0.0]].into_iter().enumerate() {
        assert!(p3(plan.points[i], want), "edge plan point {i}");
    }
    let res = divide_edges(d, &DivideWhat::Edge(eid), 4).unwrap();
    assert_eq!(res.verts.len(), 3);
    for (i, v) in res.verts.iter().enumerate() {
        assert!(p3(d.v(*v), [[0.25, 0.0, 0.0], [0.5, 0.0, 0.0], [0.75, 0.0, 0.0]][i]), "divided corner {i}");
    }
    assert_eq!(res.edges.len(), 4);
    assert_eq!(d.edges.len(), 4);
    assert_eq!(d.verts.len(), 5);
}

#[test]
fn divide_resegments_an_arc() {
    let d = &mut Def::new("root", "root", "Model");
    let pts = arc_pts([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 1.0, std::f64::consts::FRAC_PI_2, 4.0);
    for w in pts.windows(2) {
        add_edge(d, w[0], w[1], EdgeOpts { no_faces: true, hint: None });
    }
    let cid = tag_curve(d, &pts, "arc", false);
    let what = DivideWhat::Curve { curve: cid.clone(), edge: None };
    let plan = divide_plan(d, &what, 3).unwrap().unwrap();
    assert!(plan.resegment);
    assert!(close(plan.length, 1.570796326795, 1e-9), "arc plan length");
    let want = [[1.0, 0.0, 0.0], [0.866025403784, 0.5, 0.0], [0.5, 0.866025403784, 0.0], [0.0, 1.0, 0.0]];
    assert_eq!(plan.points.len(), 4);
    for (i, w) in want.into_iter().enumerate() {
        assert!(p3(plan.points[i], w), "arc plan point {i}");
    }
    let ci = plan.curve.as_ref().unwrap();
    assert_eq!((ci.edges.len(), ci.verts.len(), ci.kind.as_str(), ci.round), (4, 5, "arc", true));
    let res = divide_edges(d, &what, 3).unwrap();
    assert_eq!(res.verts.len(), 2);
    assert!(p3(d.v(res.verts[0]), [0.866025403784, 0.5, 0.0]));
    assert!(p3(d.v(res.verts[1]), [0.5, 0.866025403784, 0.0]));
    assert_eq!(res.edges.len(), 3);
    assert_eq!((d.edges.len(), d.verts.len()), (3, 4));
    assert_eq!(curve_edges(d, &cid).len(), 3);
    assert_eq!(d.edges.values().filter(|e| e.soft).count(), 0);
}

#[test]
fn divide_resegments_a_closed_circle() {
    let d = &mut Def::new("root", "root", "Model");
    let mut pts = arc_pts([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 2.0, std::f64::consts::TAU, 8.0);
    pts.pop();
    for i in 0..pts.len() {
        add_edge(d, pts[i], pts[(i + 1) % pts.len()], EdgeOpts { no_faces: true, hint: None });
    }
    let cid = tag_curve(d, &pts, "circle", true);
    let what = DivideWhat::Curve { curve: cid.clone(), edge: None };
    let plan = divide_plan(d, &what, 6).unwrap().unwrap();
    assert!(plan.resegment && close(plan.length, 12.566370614359, 1e-9));
    assert_eq!(plan.points.len(), 6);
    for (i, w) in [
        [2.0, 0.0, 0.0],
        [1.0, 1.732050807569, 0.0],
        [-1.0, 1.732050807569, 0.0],
        [-2.0, 0.0, 0.0],
        [-1.0, -1.732050807569, 0.0],
        [1.0, -1.732050807569, 0.0],
    ]
    .into_iter()
    .enumerate()
    {
        assert!(p3(plan.points[i], w), "circle plan point {i}");
    }
    assert!(plan.curve.as_ref().unwrap().closed);
    let res = divide_edges(d, &what, 6).unwrap();
    assert_eq!((res.verts.len(), res.edges.len()), (5, 6));
    assert_eq!((d.edges.len(), curve_edges(d, &cid).len()), (6, 6));
}

#[test]
fn divide_any_curve_by_equal_lengths() {
    let d = &mut Def::new("root", "root", "Model");
    add_edge(d, [0.0, 0.0, 0.0], [3.0, 0.0, 0.0], EdgeOpts { no_faces: true, hint: None });
    add_edge(d, [3.0, 0.0, 0.0], [3.0, 4.0, 0.0], EdgeOpts { no_faces: true, hint: None });
    let cid = tag_curve(d, &[[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 4.0, 0.0]], "curve", false);
    let what = DivideWhat::Curve { curve: cid.clone(), edge: None };
    let plan = divide_plan(d, &what, 2).unwrap().unwrap();
    assert!(!plan.resegment && close(plan.length, 7.0, 1e-12));
    assert_eq!(plan.points.len(), 1);
    assert!(p3(plan.points[0], [3.0, 0.5, 0.0]));
    let res = divide_edges(d, &what, 2).unwrap();
    assert_eq!(res.verts.len(), 1);
    assert!(p3(d.v(res.verts[0]), [3.0, 0.5, 0.0]));
    assert_eq!((res.edges.len(), d.edges.len(), d.verts.len()), (3, 3, 4));
}

#[test]
fn divide_errors() {
    let d = &mut Def::new("root", "root", "Model");
    let eid = add_edge(d, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], EdgeOpts { no_faces: true, hint: None })[0];
    assert_eq!(divide_edges(d, &DivideWhat::Edge(999.0), 2).unwrap_err().to_string(), t("m3d.model.divide_gone", &[]));
    assert_eq!(divide_plan(d, &DivideWhat::Edge(eid), 1).unwrap_err().to_string(), "Type a number of parts from 2 to 1000.");
    assert_eq!(divide_plan(d, &DivideWhat::Edge(eid), 1001).unwrap_err().to_string(), "Type a number of parts from 2 to 1000.");
}

// ---------------------------------------------------------------------------------------------------- follow me many

#[test]
fn follow_me_many_two_adjacent_faces_straight() {
    let d = &mut Def::new("root", "root", "Model");
    let f_a = new_face(d, &rect_pts([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0), [0.0, 0.0, 1.0]);
    let f_b = new_face(d, &rect_pts([1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0), [0.0, 0.0, 1.0]);
    let path = add_edge(d, [0.5, 0.5, 1.0], [0.5, 0.5, 2.0], EdgeOpts { no_faces: true, hint: None });
    let res = follow_me_many(d, &[f_a, f_b], &path).unwrap();
    assert_eq!(res.faces.len(), 8, "3 outline walls + 1 cap per face");
    assert!(!res.closed);
    assert_eq!(res.swept.len(), 2);
    assert!(res.skipped.is_empty());
    assert_eq!(d.faces.len(), 10);
    assert_eq!(d.verts.len(), 14);
    assert_eq!(d.edges.len(), 21);
    let mut vol = 0.0;
    for (_, f) in d.faces.iter() {
        for [a, b, c] in cc_m3d::def::face_tris(d, f) {
            vol += dot(d.v(a), cross(d.v(b), d.v(c))) / 6.0;
        }
    }
    assert!(close(vol, 3.333333333333, 1e-9), "volume {vol}");
    assert!(d.faces.values().all(|f| f.loops[0].len() == 4), "every face is a quad");
}

#[test]
fn follow_me_many_skips_a_face_along_the_path() {
    let d = &mut Def::new("root", "root", "Model");
    let good = new_face(d, &rect_pts([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0), [0.0, 0.0, 1.0]);
    let bad = new_face(d, &rect_pts([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 1.0, 1.0), [0.0, 1.0, 0.0]);
    let path = add_edge(d, [0.5, 0.5, 1.0], [0.5, 0.5, 2.0], EdgeOpts { no_faces: true, hint: None });
    let res = follow_me_many(d, &[good, bad], &path).unwrap();
    assert_eq!(res.swept, vec![good]);
    assert_eq!(res.skipped.len(), 1);
    assert_eq!(res.skipped[0].fid, bad);
    assert_eq!(res.skipped[0].why, t("m3d.model.the_face_lies_along_the_path", &[]));
    assert_eq!(res.faces.len(), 5);
    assert_eq!(d.faces.len(), 7);
}

#[test]
fn follow_me_many_errors_when_no_face_can_go() {
    let d = &mut Def::new("root", "root", "Model");
    let bad = new_face(d, &rect_pts([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 1.0, 1.0), [0.0, 1.0, 0.0]);
    let path = add_edge(d, [0.5, 0.5, 1.0], [0.5, 0.5, 2.0], EdgeOpts { no_faces: true, hint: None });
    assert_eq!(follow_me_many(d, &[bad], &path).unwrap_err().to_string(), t("m3d.model.the_face_lies_along_the_path", &[]));
    assert_eq!(follow_me_many(d, &[999.0], &path).unwrap_err().to_string(), t("m3d.model.choose_the_face_to_sweep", &[]));
}

#[test]
fn follow_me_many_closed_path_coplanar_faces() {
    let d = &mut Def::new("root", "root", "Model");
    let a = new_face(d, &rect_pts([0.5, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.5, 1.0), [1.0, 0.0, 0.0]);
    let b = new_face(d, &rect_pts([0.5, 0.5, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.5, 1.0), [1.0, 0.0, 0.0]);
    let c = new_face(d, &rect_pts([0.6, 0.25, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.5, 0.5), [1.0, 0.0, 0.0]);
    let pp = [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]];
    let mut path = Vec::new();
    for i in 0..4 {
        path.extend(add_edge(d, pp[i], pp[(i + 1) % 4], EdgeOpts { no_faces: true, hint: None }));
    }
    let res = follow_me_many(d, &[a, b, c], &path).unwrap();
    assert_eq!(res.swept, vec![a, b]);
    assert_eq!(res.skipped.len(), 1);
    assert_eq!(res.skipped[0].fid, c);
    assert_eq!(res.skipped[0].why, t("fm.not_same_plane", &[]));
    assert_eq!(res.faces.len(), 36);
    assert!(res.closed);
    assert_eq!(d.faces.len(), 37);
    assert_eq!(d.verts.len(), 44);
}

// ---------------------------------------------------------------------------------------------------- invert hidden

#[test]
fn invert_hidden_swaps_faces_instances_and_keeps_shared_edges() {
    let d = &mut Def::new("root", "root", "Model");
    let f1 = new_face(d, &rect_pts([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0), [0.0, 0.0, 1.0]);
    let f2 = new_face(d, &rect_pts([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0), [0.0, 0.0, 1.0]);
    d.faces.get_mut(f2).unwrap().hidden = true;
    let e0 = d.edges.keys().next().unwrap();
    d.edges.get_mut(e0).unwrap().hidden = true;
    let loose = add_edge(d, [5.0, 5.0, 5.0], [6.0, 6.0, 6.0], EdgeOpts { no_faces: true, hint: None })[0];
    d.insts.set(7.0, Inst::new("x".into(), ident()));
    let edge_h = |d: &Def| -> Vec<bool> { d.edges.values().map(|e| e.hidden).collect() };
    assert_eq!(edge_h(d), vec![true, false, false, false, false, false, false, false, false]);
    let r1 = invert_hidden(d).unwrap();
    assert_eq!((r1.shown, r1.hidden), (1.0, 3.0));
    assert!(d.faces.get(f1).unwrap().hidden && !d.faces.get(f2).unwrap().hidden);
    assert!(d.insts.get(7.0).unwrap().hidden);
    assert_eq!(edge_h(d), vec![false, true, true, true, false, false, false, false, true]);
    assert!(d.edges.get(loose).unwrap().hidden);
    let r2 = invert_hidden(d).unwrap();
    assert_eq!((r2.shown, r2.hidden), (3.0, 1.0));
    assert!(!d.faces.get(f1).unwrap().hidden && d.faces.get(f2).unwrap().hidden);
    assert!(!d.insts.get(7.0).unwrap().hidden);
    assert_eq!(edge_h(d), vec![true, false, false, false, true, true, true, true, false]);
    assert!(!d.edges.get(loose).unwrap().hidden);
    assert!(invert_hidden(&mut Def::new("root", "root", "Model")).is_none());
}

// ---------------------------------------------------------------------------------------------------- whole-object colour

#[test]
fn whole_scope_and_clear_own_colours() {
    let mut m = Model::new();
    let d1 = m.new_def("group", Some("G1"));
    let d2 = m.new_def("component", Some("C2"));
    let d3 = m.new_def("group", Some("G3"));
    for (id, color) in [(&d1, Some("#ff0000")), (&d2, Some("#00ff00")), (&d3, None)] {
        let d = m.def_mut(id).unwrap();
        let f = new_face(d, &rect_pts([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0), [0.0, 0.0, 1.0]);
        paint_faces(d, &[f], color).unwrap();
    }
    let i1 = cc_m3d::model::place(m.root_mut().unwrap(), &d1, &ident());
    let i2 = cc_m3d::model::place(m.root_mut().unwrap(), &d2, &ident());
    let i3 = cc_m3d::model::place(m.root_mut().unwrap(), &d2, &ident());
    let i4 = cc_m3d::model::place(m.root_mut().unwrap(), &d3, &ident());
    let scope = whole_scope(&m, m.root().unwrap(), &[i1, i2, i3, i4]);
    assert_eq!(scope, vec![d1.clone()]);
    clear_own_colors(&mut m, &scope);
    assert!(m.def(&d1).unwrap().faces.values().all(|f| f.color.is_none()));
    assert!(m.def(&d2).unwrap().faces.values().all(|f| f.color.as_deref() == Some("#00ff00")));
}

// ---------------------------------------------------------------------------------------------------- 0.14–0.16 def/inst fields

use cc_m3d::file::{Fail, clean_scene, def_from_json, def_value};
use cc_m3d::json::Out;
use serde_json::{Value, json};

fn value_text(v: &Value) -> String {
    let mut o = Out::new(false);
    cc_m3d::json::out_value(&mut o, v);
    o.s
}

#[test]
fn clean_photo_keeps_a_matched_scene_photo() {
    let scene = |photo: Value| clean_scene(&json!({"name":"S","cam":{"eye":[0,0,5],"target":[0,0,0]},"photo":photo}));
    let base = json!({"data":"data:image/png;base64,AAAA","iw":100,"ih":50,"opacity":0.5});
    let ph = scene(base.clone()).unwrap().photo.unwrap();
    assert_eq!((ph.data.as_str(), ph.iw, ph.ih, ph.opacity), ("data:image/png;base64,AAAA", 100.0, 50.0, 0.5));
    assert!(ph.match_.is_none());
    let mut with_match = base.clone();
    with_match["match"] = json!({"a":1,"b":[2,3],"s":"x"});
    let ph = scene(with_match).unwrap().photo.unwrap();
    assert_eq!(value_text(ph.match_.as_ref().unwrap()), r#"{"a":1,"b":[2,3],"s":"x"}"#);
    for bad in [
        json!({"data":"data:image/gif;base64,AAAA","iw":100,"ih":50}),
        json!({"data":"data:image/png;base64,AA!!","iw":100,"ih":50}),
        json!({"data":"data:image/png;base64,AAAA","iw":0,"ih":50}),
        json!({"data":"data:image/png;base64,AAAA","iw":16385,"ih":50}),
        json!({"data":"data:image/png;base64,AAAA","iw":1.5,"ih":50}),
    ] {
        assert!(scene(bad).unwrap().photo.is_none(), "bad photo dropped");
    }
    assert_eq!(scene(json!({"data":"data:image/png;base64,AAAA","iw":100,"ih":50,"opacity":2})).unwrap().photo.unwrap().opacity, 1.0);
    assert_eq!(scene(json!({"data":"data:image/png;base64,AAAA","iw":100,"ih":50,"opacity":-1})).unwrap().photo.unwrap().opacity, 0.0);
    assert_eq!(scene(json!({"data":"data:image/jpeg;base64,AAAA","iw":1,"ih":1})).unwrap().photo.unwrap().opacity, 1.0);
    assert_eq!(scene(json!({"data":"data:image/webp;base64,AAAA","iw":1,"ih":1,"opacity":"0.2"})).unwrap().photo.unwrap().opacity, 1.0);
    let long = format!("{{\"s\":\"{}\"}}", "x".repeat(20000));
    let ph = scene(
        json!({"data":"data:image/png;base64,AAAA","iw":100,"ih":50,"opacity":0.5,"match": serde_json::from_str::<Value>(&long).unwrap()}),
    )
    .unwrap()
    .photo
    .unwrap();
    assert!(ph.match_.is_none(), "a match over 20,000 characters is left out");
    let ph = scene(json!({"data":"data:image/png;base64,AAAA","iw":100,"ih":50,"opacity":0.5,"match":5})).unwrap().photo.unwrap();
    assert!(ph.match_.is_none(), "a match that is not an object is left out");
}

#[test]
fn clean_ifc_data_round_trips_a_placement() {
    let base = json!({"verts":[],"edges":[],"faces":[],"insts":[{
        "id":5,"def":"d1","m":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],
        "ifc":{"cls":"IfcWall","type":"Standard","mark":" M-1 ","guid":"G","level":"L1","layer":"A-WALL",
               "materials":["c",5,"m"],"props":[["k","v"],["x",3],["a","b"]],"extra":"drop"}}]});
    let mut d = Def::new("root", "root", "Model");
    def_from_json(&mut d, &base, Fail::Plain).unwrap();
    let v = def_value(&d);
    assert_eq!(
        value_text(&v["insts"][0]),
        r#"{"id":5,"def":"d1","m":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],"ifc":{"cls":"IfcWall","type":"Standard","mark":"M-1","guid":"G","level":"L1","layer":"A-WALL","materials":["c","m"],"props":[["k","v"],["a","b"]]}}"#
    );
    let load = |ifc: Value| {
        let mut d = Def::new("root", "root", "Model");
        def_from_json(
            &mut d,
            &json!({"verts":[],"edges":[],"faces":[],"insts":[{"id":5,"def":"d1","m":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],"ifc":ifc}]}),
            Fail::Plain,
        )
        .unwrap();
        value_text(&def_value(&d)["insts"][0])
    };
    assert_eq!(load(json!({"type":"x"})), r#"{"id":5,"def":"d1","m":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]}"#, "no cls, no ifc");
    assert_eq!(
        load(json!({"cls":"IfcDoor","materials":[],"props":[]})),
        r#"{"id":5,"def":"d1","m":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],"ifc":{"cls":"IfcDoor","materials":[],"props":[]}}"#
    );
    assert_eq!(
        load(json!({"cls":"  IfcDoor  ","type":"","mark":"  "})),
        r#"{"id":5,"def":"d1","m":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],"ifc":{"cls":"IfcDoor","mark":""}}"#
    );
}

#[test]
fn group_mods_round_trip_and_validate() {
    let load = |mods: Value| {
        let mut d = Def::new("d2", "group", "G");
        def_from_json(&mut d, &json!({"mods":mods,"verts":[],"edges":[],"faces":[],"insts":[]}), Fail::Plain).unwrap();
        (is_stacked(&d), value_text(&def_value(&d)))
    };
    let (stacked, text) = load(json!({"src":"d1","ops":[{"type":"scale","k":2},{"type":"array","n":3}]}));
    assert!(stacked);
    assert_eq!(
        text,
        r#"{"id":"d2","kind":"group","name":"G","next":1,"mods":{"src":"d1","ops":[{"type":"scale","k":2},{"type":"array","n":3}]},"verts":[],"edges":[],"faces":[],"insts":[]}"#
    );
    let plain = r#"{"id":"d2","kind":"group","name":"G","next":1,"verts":[],"edges":[],"faces":[],"insts":[]}"#;
    for bad in [
        json!({"src":"x12","ops":[]}),
        json!({"src":"d12345678901234567","ops":[]}),
        json!({"src":"d1","ops":(0..33).map(|_| json!({})).collect::<Vec<Value>>()}),
        json!({"src":"d1","ops":{}}),
        json!({"src":"d1"}),
        json!([1, 2]),
    ] {
        let (stacked, text) = load(bad);
        assert!(!stacked && text == plain, "mods dropped: {text}");
    }
    assert!(group_mods_of(&json!({"src":"d1234567890123456","ops":[]})).is_some(), "16 digits is allowed");
}

#[test]
fn maps_of_keeps_baked_maps() {
    let m = maps_of(&json!({"maps":{"normal":"n1","occlusion":"o2","set":"uv.1","other":"x"}})).unwrap();
    assert_eq!((m.normal.as_deref(), m.occlusion.as_deref(), m.set.as_deref()), (Some("n1"), Some("o2"), Some("uv.1")));
    let m = maps_of(&json!({"maps":{"normal":"BAD","occlusion":"o2","set":"uv.1"}})).unwrap();
    assert_eq!((m.normal, m.occlusion.as_deref(), m.set.as_deref()), (None, Some("o2"), Some("uv.1")));
    let m = maps_of(&json!({"maps":{"occlusion":"o2","set":"uv.2"}})).unwrap();
    assert_eq!((m.occlusion.as_deref(), m.set), (Some("o2"), None));
    assert!(maps_of(&json!({"maps":{"normal":"BAD"}})).is_none());
    assert!(maps_of(&json!({})).is_none());
    assert!(mods_of(&json!({"mods":[{"type":"scale"}]})).is_empty());
    assert!(grow_of(&json!({"grow":{"n":2}})).is_none());
}

// ---------------------------------------------------------------------------------------------------- mesh-definition interop

use cc_m3d::mesh_def::{geometry_from_mesh, mesh_from_geometry, mesh_geometry};
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_ws::FL_SHARP;
use cc_m3d::vec::{M4, apply, mmul, translation};

#[test]
fn geometry_from_mesh_reads_a_cube() {
    let cube = make_primitive("cube", &PrimOpts::default()).unwrap();
    let mut d = Def::new("mesh", "group", "");
    let r = geometry_from_mesh(&cube, &mut d).unwrap();
    assert_eq!((r.faces, r.split), (6, 0));
    assert_eq!(d.verts.len(), 8);
    for (i, want) in [
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
        [-1.0, -1.0, 2.0],
        [1.0, -1.0, 2.0],
        [1.0, 1.0, 2.0],
        [-1.0, 1.0, 2.0],
    ]
    .into_iter()
    .enumerate()
    {
        assert!(p3(d.v(i as f64 + 1.0), want), "cube vertex {}", i + 1);
    }
    assert_eq!(d.faces.len(), 6);
    assert!(d.faces.values().all(|f| f.loops.len() == 1 && f.loops[0].len() == 4));
    assert_eq!(d.edges.len(), 12);
    assert_eq!(d.edges.values().filter(|e| e.soft).count(), 0, "the cube's 12 edges are hard");
    assert_eq!(d.edges.values().filter(|e| !e.hidden).count(), 12);
    // meshGeometry gives the same push/pull geometry
    let g = mesh_geometry(&cube).unwrap();
    assert_eq!((g.verts.len(), g.edges.len(), g.faces.len()), (8, 12, 6));
    assert_eq!(g.edges.values().filter(|e| e.soft).count(), 0);
}

#[test]
fn mesh_from_geometry_builds_paint_uv_and_sharp() {
    let mk_def = || {
        let mut g = Def::new("mesh", "group", "");
        let vs = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.2],
            [0.0, 1.0, 1.0],
        ];
        for (i, p) in vs.iter().enumerate() {
            g.verts.set(i as f64 + 1.0, *p);
        }
        cc_m3d::def::f_add(&mut g, vec![vec![1.0, 2.0, 3.0, 4.0]], Some("#ff0000".into()), None, false);
        cc_m3d::def::f_add(&mut g, vec![vec![5.0, 6.0, 7.0, 8.0]], Some("img:ab|1,0,0,0,0,1,0,0|#00ff00".into()), None, false);
        cc_m3d::def::f_add(&mut g, vec![vec![1.0, 1.0, 5.0]], None, None, false);
        cc_m3d::def::e_add(&mut g, 1.0, 6.0, true, None, true);
        assert_eq!((g.verts.len(), g.edges.len(), g.faces.len()), (8, 10, 3));
        assert_eq!(g.edges.values().filter(|e| !e.soft).count(), 9);
        g
    };
    let g = mk_def();
    let r = mesh_from_geometry(&g, None).unwrap();
    assert_eq!((r.loose, r.dropped), (1, 1));
    assert_eq!((r.mesh.nv, r.mesh.nf, r.mesh.nh), (8, 2, 8));
    assert_eq!(r.mesh.paints, vec!["#ff0000", "img:ab|1,0,0,0,0,1,0,0|#00ff00"]);
    assert_eq!((r.mesh.face_mat_index(0), r.mesh.face_mat_index(1)), (0, 1));
    assert!(r.mesh.has_attr("uv"));
    let uv = r.mesh.attr_array("uv").unwrap();
    let want = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
    assert_eq!(&uv[..16], &want);
    let sharp: String = (0..r.mesh.nh as i32).map(|h| if r.mesh.half_edge_flag(h) & FL_SHARP != 0 { '1' } else { '0' }).collect();
    assert_eq!(sharp, "00000000", "isolated faces share no edge, so nothing is sharp");
    // mirrored: the ring runs the other way
    let mm: M4 = mmul(&translation([0.0, 0.0, 10.0]), &[1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    let rm = mesh_from_geometry(&g, Some(&mm)).unwrap();
    let fv = rm.mesh.face_verts(0);
    let pos: Vec<[f64; 3]> = fv.iter().map(|&v| rm.mesh.pos(v)).collect();
    let want = [[0.0, -1.0, 10.0], [1.0, -1.0, 10.0], [1.0, 0.0, 10.0], [0.0, 0.0, 10.0]];
    for (i, w) in want.into_iter().enumerate() {
        assert!(p3(pos[i], w), "mirrored corner {i}");
    }
    let _ = apply;
}

#[test]
fn mesh_from_geometry_round_trips_a_cube() {
    let cube = make_primitive("cube", &PrimOpts::default()).unwrap();
    let d = mesh_geometry(&cube).unwrap();
    let r = mesh_from_geometry(&d, None).unwrap();
    assert_eq!((r.loose, r.dropped), (0, 0));
    assert_eq!((r.mesh.nv, r.mesh.nf, r.mesh.nh), (8, 6, 24));
    assert_eq!((0..r.mesh.nh as i32).filter(|&h| r.mesh.half_edge_flag(h) & FL_SHARP != 0).count(), 24);
    assert!(r.mesh.paints.is_empty() && !r.mesh.has_attr("uv"));
}
