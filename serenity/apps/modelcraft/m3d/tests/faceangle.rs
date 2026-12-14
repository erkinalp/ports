//! Ported from `modelcraft-v0.14.0/tests/tools/modelcraft-test/face-angle-test.mjs` (0.14 MW.505 face-angle.js).

use cc_m3d::Model;
use cc_m3d::def::{Def, e_add, f_add, face_normal, v_add};
use cc_m3d::faceangle::*;
use cc_m3d::ops::{add_polygon, push_pull};
use cc_m3d::solids::solid_info;
use cc_m3d::vec::*;
use std::collections::HashMap;

struct House {
    d: Model,
    id: HashMap<&'static str, f64>,
    fid: HashMap<&'static str, f64>,
}
fn house() -> House {
    let mut m = Model::new();
    let mut id: HashMap<&'static str, f64> = HashMap::new();
    let mut fid: HashMap<&'static str, f64> = HashMap::new();
    m.change("house", |mm| {
        let d = mm.root_mut().unwrap();
        let pts: [(&str, P3); 10] = [
            ("a", [0.0, 0.0, 0.0]),
            ("b", [4.0, 0.0, 0.0]),
            ("c", [4.0, 6.0, 0.0]),
            ("e", [0.0, 6.0, 0.0]),
            ("a2", [0.0, 0.0, 3.0]),
            ("b2", [4.0, 0.0, 3.0]),
            ("c2", [4.0, 6.0, 3.0]),
            ("e2", [0.0, 6.0, 3.0]),
            ("r1", [2.0, 0.0, 5.0]),
            ("r2", [2.0, 6.0, 5.0]),
        ];
        for (k, p) in pts {
            id.insert(k, v_add(d, p));
        }
        let faces: [(&str, Vec<&str>); 7] = [
            ("floor", vec!["a", "e", "c", "b"]),
            ("front", vec!["a", "b", "b2", "r1", "a2"]),
            ("right", vec!["b", "c", "c2", "b2"]),
            ("back", vec!["c", "e", "e2", "r2", "c2"]),
            ("left", vec!["e", "a", "a2", "e2"]),
            ("slopeL", vec!["a2", "r1", "r2", "e2"]),
            ("slopeR", vec!["b2", "c2", "r2", "r1"]),
        ];
        for (k, names) in faces {
            let l: Vec<f64> = names.iter().map(|n| id.get(n).copied().unwrap_or(f64::NAN)).collect();
            for i in 0..l.len() {
                let a = l[i];
                let b = l[(i + 1) % l.len()];
                if d.edges.iter().all(|(_, e)| !((e.a == a && e.b == b) || (e.a == b && e.b == a))) {
                    e_add(d, a, b, false, None, false);
                }
            }
            fid.insert(k, f_add(d, vec![l], None, None, false));
        }
        Ok(())
    })
    .unwrap();
    // make every face point out (positive volume)
    let flip = m.root().and_then(|d| solid_info(d).volume).is_some_and(|v| v < 0.0);
    if flip {
        let _ = m.change("flip", |mm| {
            for f in mm.root_mut().unwrap().faces.values_mut() {
                for l in f.loops.iter_mut() {
                    l.reverse();
                }
            }
            Ok(())
        });
    }
    House { d: m, id, fid }
}
fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}
fn edge_of(d: &Def, a: f64, b: f64) -> Option<f64> {
    let k = cc_m3d::def::key(a, b);
    d.edges.iter().find(|(_, e)| cc_m3d::def::key(e.a, e.b) == k).map(|(id, _)| id)
}
fn face_closed_flat(d: &Def) -> bool {
    let flat = d.faces.values().all(|f| {
        let n = face_normal(d, f);
        let p0 = d.v(f.loops[0][0]);
        f.loops.iter().all(|l| l.iter().all(|&v| dot(n, sub(d.v(v), p0)).abs() <= 1e-8))
    });
    flat && solid_info(d).closed
}

#[test]
fn face_angle_house_box_and_refusals() {
    let mut h = house();
    let (d, id, fid) = (&h.d, &h.id, &h.fid);
    let root = d.root().unwrap();
    assert!(solid_info(root).closed && close(solid_info(root).volume.unwrap_or(0.0), 96.0, 1e-9));
    let slope_l = *fid.get("slopeL").unwrap();
    let slope_r = *fid.get("slopeR").unwrap();
    assert!(close(angle_from_level(root, slope_l), 45.0, 1e-9));
    let a2 = *id.get("a2").unwrap();
    let e2 = *id.get("e2").unwrap();
    let r1 = *id.get("r1").unwrap();
    let r2 = *id.get("r2").unwrap();
    let eave = edge_of(root, a2, e2);
    assert_eq!(hinge_offer(root, slope_l), eave);

    let pa = parse_angle;
    assert_eq!(pa("45").map(|s| (s.mode, close(s.deg, 45.0, 1e-12))), Some(("abs", true)));
    assert!(close(pa("30°").unwrap().deg, 30.0, 1e-12));
    assert!(close(pa("6 in 12").unwrap().deg, (0.5_f64).atan() / (std::f64::consts::PI / 180.0), 1e-12));
    assert!(close(pa("1:3").unwrap().deg, (1.0_f64 / 3.0).atan() / (std::f64::consts::PI / 180.0), 1e-12));
    assert!(close(pa("25%").unwrap().deg, 0.25_f64.atan() / (std::f64::consts::PI / 180.0), 1e-12));
    assert!(close(pa("4 in 12").unwrap().deg, 18.434948822922, 1e-9));
    assert_eq!(pa("+5").map(|s| s.mode), Some("rel"));
    assert_eq!(pa("-5°").map(|s| close(s.deg, -5.0, 1e-12)), Some(true));
    assert!(pa("abc").is_none() && pa("1 in 0").is_none());

    // 30 degrees about the eave
    let t30 = (std::f64::consts::PI / 6.0).tan();
    let p = face_angle_plan(root, slope_l, eave.unwrap(), &AngleSpec::abs(30.0)).unwrap();
    let rx = 4.0 / (1.0 + t30);
    let rz = 3.0 + rx * t30;
    let m1 = p.moves.iter().find(|(v, _)| *v == r1).unwrap().1;
    let m2 = p.moves.iter().find(|(v, _)| *v == r2).unwrap().1;
    assert!(close(m1[0], rx, 1e-9) && close(m1[2], rz, 1e-9) && close(m1[1], 0.0, 1e-12) && close(m2[1], 6.0, 1e-12));
    assert_eq!(root.v(r1)[0], 2.0, "planning changes nothing");
    set_face_angle(&mut h.d.root_mut().unwrap(), slope_l, eave.unwrap(), &AngleSpec::abs(30.0)).unwrap();
    let root = h.d.root().unwrap();
    assert!(close(angle_from_level(root, slope_l), 30.0, 1e-9));
    assert!(close(angle_from_level(root, slope_r), 45.0, 1e-9));
    assert!(close(face_normal(root, root.faces.get(*fid.get("front").unwrap()).unwrap())[1], -1.0, 1e-12));
    assert!(close(face_normal(root, root.faces.get(*fid.get("back").unwrap()).unwrap())[1], 1.0, 1e-12));
    assert!(face_closed_flat(root) && root.faces.len() == 7 && root.edges.len() == 15 && root.verts.len() == 10);
    assert!(close(dist(root.v(a2), [0.0, 0.0, 3.0]), 0.0, 1e-12));

    // 6 in 12 and relative changes
    let mut h = house();
    let root = h.d.root().unwrap();
    let eave2 = edge_of(root, *h.id.get("a2").unwrap(), *h.id.get("e2").unwrap()).unwrap();
    let sl = *h.fid.get("slopeL").unwrap();
    set_face_angle(&mut h.d.root_mut().unwrap(), sl, eave2, &parse_angle("6 in 12").unwrap()).unwrap();
    assert!(close(angle_from_level(h.d.root().unwrap(), sl), 26.565051177078, 1e-9));
    set_face_angle(&mut h.d.root_mut().unwrap(), sl, eave2, &parse_angle("+5").unwrap()).unwrap();
    assert!(close(angle_from_level(h.d.root().unwrap(), sl), 31.565051177078, 1e-9));
    set_face_angle(&mut h.d.root_mut().unwrap(), sl, eave2, &parse_angle("-5").unwrap()).unwrap();
    assert!(close(angle_from_level(h.d.root().unwrap(), sl), 26.565051177078, 1e-9));

    // refusals leave the house as it was
    let mut h = house();
    let before = h.d.to_json_string(false);
    let root = h.d.root().unwrap();
    let eave3 = edge_of(root, *h.id.get("a2").unwrap(), *h.id.get("e2").unwrap()).unwrap();
    let sl = *h.fid.get("slopeL").unwrap();
    assert!(face_angle_plan(root, sl, eave3, &AngleSpec::abs(120.0)).is_err());
    let msg = face_angle_plan(root, sl, eave3, &AngleSpec::abs(0.0)).unwrap_err().to_string();
    assert!(msg.contains("shrink to nothing") || msg.contains("vanish"), "{msg}");
    assert!(msg.contains("face"), "{msg}");
    assert_eq!(h.d.to_json_string(false), before, "nothing changes when refused");

    // a plain box: lean a side
    let mut m = Model::new();
    let (side, low, top_f) = m
        .change("box", |mm| {
            let d = mm.root_mut().unwrap();
            add_polygon(d, &[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 2.0, 0.0]], Some([0.0, 0.0, 1.0]))?;
            let top0 = d.faces.keys().next().unwrap();
            push_pull(d, top0, 2.0);
            let side = d.faces.iter().find(|(_, f)| face_normal(d, f)[1] < -0.99).map(|(id, _)| id).unwrap();
            let low = hinge_offer(d, side).unwrap();
            let lv: Vec<f64> = [d.edges.get(low).unwrap().a, d.edges.get(low).unwrap().b].iter().map(|v| d.v(*v)[2]).collect();
            assert!(lv.iter().all(|z| *z == 0.0));
            assert!(close(angle_from_level(d, side), 90.0, 1e-12));
            let top_f = d.faces.iter().find(|(_, f)| face_normal(d, f)[2] > 0.99).map(|(id, _)| id).unwrap();
            Ok((side, low, top_f))
        })
        .unwrap();
    set_face_angle(&mut m.root_mut().unwrap(), side, low, &AngleSpec::abs(80.0)).unwrap();
    let root = m.root().unwrap();
    assert!(close(angle_from_level(root, side), 80.0, 1e-9));
    let top = root.faces.get(top_f).unwrap();
    let zs: Vec<f64> = top.loops[0].iter().map(|v| root.v(*v)[2]).collect();
    assert!(zs.iter().all(|z| close(*z, 2.0, 1e-9)));
    let tops: Vec<f64> = top.loops[0].iter().map(|v| root.v(*v)[1]).collect();
    let depth = tops.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b)) - tops.iter().fold(f64::INFINITY, |a, &b| a.min(b));
    let want = 2.0 - 2.0 / (80.0_f64.to_radians()).tan();
    assert!(close(depth, want, 1e-9) || close(depth, 2.0 + 2.0 / (80.0_f64.to_radians()).tan(), 1e-9), "{depth} vs {want}");
    assert!(depth < 2.0 && depth > 0.0 && face_closed_flat(root));
    let res = face_angle_plan(root, side, low, &AngleSpec::abs(45.0));
    assert!(res.is_err(), "to 45 the top just vanishes: refused");
    assert!(solid_info(m.root().unwrap()).closed && close(angle_from_level(m.root().unwrap(), side), 80.0, 1e-9));
}
