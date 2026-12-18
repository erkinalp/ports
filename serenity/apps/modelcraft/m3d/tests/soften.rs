//! Ported from `modelcraft-v0.14.0/tests/tools/modelcraft-test/soften-weld.mjs` (the Soften panel's face parts:
//! targets, prep, plan, preview copy, write and undo, smooth off, coplanar, selected faces).

use cc_m3d::Model;
use cc_m3d::ops::{Sel, add_polygon, push_pull};
use cc_m3d::soften::*;
use cc_m3d::vec::*;

fn ring(n: usize) -> Vec<P3> {
    (0..n)
        .map(|i| {
            let a = i as f64 * 2.0 * std::f64::consts::PI / n as f64;
            [a.cos(), a.sin(), 0.0]
        })
        .collect()
}
fn grouped(pts: &[P3]) -> (Model, f64) {
    let mut model = Model::new();
    model.units = "m".into();
    let iid = model
        .change("make", |m| {
            let d = m.root_mut().unwrap();
            add_polygon(d, pts, Some([0.0, 0.0, 1.0]))?;
            let f = d.faces.keys().next().unwrap();
            push_pull(d, f, 2.0);
            for e in d.edges.values_mut() {
                e.soft = false;
            }
            let sel: Vec<Sel> = d.faces.keys().map(|id| Sel::new("f", id)).chain(d.edges.keys().map(|id| Sel::new("e", id))).collect();
            m.make_group("root", &sel, "group", None)
        })
        .unwrap()
        .unwrap();
    (model, iid)
}
fn soft_n(d: &cc_m3d::def::Def) -> usize {
    d.edges.values().filter(|e| e.soft).count()
}
fn hidden_n(d: &cc_m3d::def::Def) -> usize {
    d.edges.values().filter(|e| e.hidden).count()
}
fn soften(model: &Model, path: &[f64], sel: &[Sel], deg: f64, smooth: bool, coplanar: bool) -> (Targets, Prep, Plan) {
    let t = soften_targets(model, path, sel);
    let p = soften_prep(model, &t);
    let pl = soften_plan(model, &p, deg, smooth, coplanar);
    (t, p, pl)
}

#[test]
fn soften_panel_counts_preview_write_and_undo() {
    let (mut cube, ci) = grouped(&[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 2.0, 0.0]]);
    for (deg, want) in [(0.0, 0), (20.0, 0), (90.0, 12), (180.0, 12)] {
        let (_, _, pl) = soften(&cube, &[], &[Sel::new("i", ci)], deg, true, true);
        assert_eq!(pl.soft, want, "cube at {deg}°");
    }
    let (mut cyl, yi) = grouped(&ring(24));
    let def_id = cyl.root().unwrap().insts.get(yi).unwrap().def.clone();
    let (_, prep, _) = soften(&cyl, &[], &[Sel::new("i", yi)], 0.0, true, true);
    assert_eq!(prep.edges, 72, "24-sided cylinder: 72 edges between two faces");
    for (deg, want) in [(0.0, 0), (14.9, 0), (15.0, 24), (20.0, 24), (89.9, 24), (90.0, 72), (180.0, 72)] {
        let (_, _, pl) = soften(&cyl, &[], &[Sel::new("i", yi)], deg, true, true);
        assert_eq!(pl.soft, want, "24-sided cylinder at {deg}°");
    }
    let before = cyl.to_json_string(false);
    let steps = cyl.undo_stack.len();
    let version = cyl.version();
    let (_, _, plan) = soften(&cyl, &[], &[Sel::new("i", yi)], 20.0, true, true);
    let shadows = shadow_defs(&cyl, &plan);
    let shadow = shadows.iter().find(|(id, _)| *id == def_id).map(|(_, d)| d).unwrap();
    assert_eq!(soft_n(shadow), 24, "preview copy has 24 soft edges");
    assert_eq!(soft_n(cyl.def(&def_id).unwrap()), 0, "the model has none");
    assert_eq!(cyl.to_json_string(false), before, "no change to the file form");
    assert_eq!(cyl.undo_stack.len(), steps);
    assert_eq!(cyl.version(), version);
    let _ = cyl.change("Soften edges", |m| Ok(write_soften(m, &plan) as f64));
    assert_eq!(soft_n(cyl.def(&def_id).unwrap()), 24, "Apply: 24 soft edges, one undo step");
    assert_eq!(cyl.undo_stack.len(), steps + 1);
    cyl.undo().unwrap();
    assert_eq!(soft_n(cyl.def(&def_id).unwrap()), 0, "one Undo restores them");
    assert_eq!(cyl.to_json_string(false), before);

    // smooth shading off: hidden edges, flat shading; smooth off at 0° hides none
    let (_, _, flat) = soften(&cyl, &[], &[Sel::new("i", yi)], 20.0, false, true);
    let _ = cyl.change("s", |m| Ok(write_soften(m, &flat) as f64));
    assert_eq!((hidden_n(cyl.def(&def_id).unwrap()), soft_n(cyl.def(&def_id).unwrap())), (24, 0), "smooth off: 24 hidden edges");
    let (_, _, back) = soften(&cyl, &[], &[Sel::new("i", yi)], 0.0, false, true);
    let _ = cyl.change("s", |m| Ok(write_soften(m, &back) as f64));
    assert_eq!(hidden_n(cyl.def(&def_id).unwrap()), 0, "smooth off at 0°: shown again");

    // two squares sharing a side: the middle edge lies in one plane
    let mut model = Model::new();
    model.units = "m".into();
    model
        .change("f", |m| {
            let d = m.root_mut().unwrap();
            add_polygon(d, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]], Some([0.0, 0.0, 1.0]))?;
            add_polygon(d, &[[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0], [1.0, 1.0, 0.0]], Some([0.0, 0.0, 1.0]))?;
            Ok(())
        })
        .unwrap();
    let faces: Vec<Sel> = model.root().unwrap().faces.keys().map(|id| Sel::new("f", id)).collect();
    let (_, prep, pl) = soften(&model, &[], &faces, 0.0, true, true);
    assert_eq!(prep.edges, 1, "two squares sharing a side: one candidate edge");
    assert_eq!(pl.soft, 1, "in one plane, box on: soft even at 0°");
    let (_, _, left) = soften(&model, &[], &faces, 90.0, true, false);
    assert!(left.soft == 0 && left.changed == 0, "in one plane, box off: left as it is");
}
