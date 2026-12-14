//! Ported from `modelcraft-v0.14.0/tests/tools/modelcraft-test/shapes-shelf-test.mjs`, lane 1 (0.14 MW.445
//! shapes-shelf.js recipes).

use cc_m3d::shapeshelf::*;
use std::collections::HashMap;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * 1.0_f64.max(b.abs())
}
fn sizes(pairs: &[(&str, f64)]) -> HashMap<String, f64> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}
fn vol(id: &str, pairs: &[(&str, f64)]) -> f64 {
    solid_check(&make_shape(id, Some(&sizes(pairs))).unwrap()).volume
}

#[test]
fn shapes_shelf_recipes() {
    let ids = shape_ids();
    assert_eq!(ids.len(), 42, "42 recipes built");
    let mut uniq = ids.clone();
    uniq.sort();
    uniq.dedup();
    assert_eq!(uniq.len(), ids.len(), "recipe ids are unique");
    let groups: Vec<&str> = GROUPS.to_vec();
    assert!(groups.iter().all(|g| SHAPES.iter().any(|(_, g2)| g2 == g)), "every group has recipes");
    assert!(SHAPES.iter().all(|(_, g)| groups.contains(g)), "every recipe is in a known group");

    for (id, _) in SHAPES {
        let list = shape_sizes(id).unwrap();
        let def = default_sizes(id).unwrap();
        assert!(
            !list.is_empty() && list.iter().all(|q| q.min > 0.0 && q.min <= q.def && q.def <= q.max),
            "{id}: size list with default inside limits"
        );
        let cases: Vec<HashMap<String, f64>> = vec![
            def.clone(),
            list.iter().map(|q| (q.k.to_string(), q.min)).collect(),
            list.iter().map(|q| (q.k.to_string(), q.max)).collect(),
        ];
        for (n, sz) in cases.iter().enumerate() {
            let s = make_shape(id, Some(sz)).unwrap();
            let c = solid_check(&s);
            assert!(c.errors.is_empty(), "{id} case {n}: closed outward solid {:?}", c.errors);
            assert!(c.bbox.min[2].abs() < 1e-9, "{id} case {n}: stands on the ground (z min {})", c.bbox.min[2]);
        }
    }

    let v = |id: &str, pairs: &[(&str, f64)]| vol(id, pairs);
    assert!(close(v("box", &[("width", 2.0), ("depth", 3.0), ("height", 4.0)]), 24.0, 1e-9));
    assert!(close(v("wedge", &[("width", 2.0), ("depth", 3.0), ("height", 4.0)]), 12.0, 1e-9));
    assert!(close(v("roof", &[("width", 2.0), ("length", 3.0), ("height", 4.0)]), 12.0, 1e-9));
    assert!(close(v("pyramid", &[("width", 3.0), ("height", 2.0)]), 6.0, 1e-9));
    assert!(close(v("cylinder", &[("radius", 1.0), ("height", 1.0)]), (48.0 / 2.0) * (2.0 * std::f64::consts::PI / 48.0).sin(), 1e-9));
    assert!(close(v("sphere", &[("radius", 1.0)]), (4.0 / 3.0) * std::f64::consts::PI, 0.02));
    assert!(close(
        v("torus", &[("radius", 1.0), ("ratio", 0.25)]),
        2.0 * std::f64::consts::PI * std::f64::consts::PI * 0.75 * 0.25 * 0.25,
        0.03
    ));
    assert!(close(v("stairs", &[("steps", 4.0), ("width", 1.0), ("run", 4.0), ("height", 4.0)]), 10.0, 1e-9));

    let cl = clamp_sizes("star", Some(&sizes(&[("points", 7.4), ("size", -3.0), ("inner", f64::NAN)]))).unwrap();
    assert_eq!(cl.get("points").copied(), Some(7.0));
    assert_eq!(cl.get("size").copied(), Some(0.001));
    let def_inner = default_sizes("star").unwrap().get("inner").copied().unwrap();
    assert_eq!(cl.get("inner").copied(), Some(def_inner));
    let star = make_shape("star", Some(&sizes(&[("points", 7.0)]))).unwrap();
    assert_eq!(star.pts.len(), 28, "a star with 7 points has 7 tips and 7 notches, two layers");
    assert!(make_shape("nope", None).is_none() && shape_sizes("nope").is_none());
    let g1 = make_shape("gear", Some(&sizes(&[("teeth", 12.0)]))).unwrap();
    let g2 = make_shape("gear", Some(&sizes(&[("teeth", 12.0)]))).unwrap();
    assert_eq!(g1, g2, "a recipe is deterministic");
}
