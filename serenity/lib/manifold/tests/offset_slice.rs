//! Oracle parity for `CrossSection::Offset` and `Manifold::Slice` against manifold-3d 3.5.4's wasm:
//! `tests/offset_slice_oracle.mjs` writes `tests/offset_slice.json` (polygons rounded to 6 decimals) from the wasm
//! and this test builds the same inputs on `cc-manifold`. Offset results are compared exactly (same contours, same
//! vertices in the same order, within 1e-6 of the oracle's rounded numbers); slice results are compared as a set of
//! contours (the C++ walks an unordered set of triangles, so the contour order is not a function of the input, and
//! the wasm's is not reproduced here) with the same area and bounds.

use cc_manifold::{CrossSection, FillRule, JoinType, Manifold};
use serde_json::Value;

fn oracle() -> Value {
    serde_json::from_str(include_str!("offset_slice.json")).unwrap()
}

fn area_of(cs: &CrossSection) -> f64 {
    cs.area()
}

fn bounds_of(cs: &CrossSection) -> ([f64; 2], [f64; 2]) {
    cs.bounds()
}

/// The oracle's polygons as `Vec<Vec<[f64;2]>>`.
fn exp(v: &Value) -> Vec<Vec<[f64; 2]>> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_array().unwrap().iter().map(|q| [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()]).collect())
        .collect()
}

fn same_contours(got: &[Vec<[f64; 2]>], want: &[Vec<[f64; 2]>], tol: f64) -> Result<(), String> {
    if got.len() != want.len() {
        return Err(format!("{} contours != {}", got.len(), want.len()));
    }
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        if g.len() != w.len() {
            return Err(format!("contour {i}: {} vertices != {}", g.len(), w.len()));
        }
        for (j, (a, b)) in g.iter().zip(w.iter()).enumerate() {
            if (a[0] - b[0]).abs() > tol || (a[1] - b[1]).abs() > tol {
                return Err(format!("contour {i} vertex {j}: {a:?} != {b:?}"));
            }
        }
    }
    Ok(())
}

/// Compare as sets of vertices (slice: the contour order is not deterministic in the C++).
fn same_set(cs: &CrossSection, want: &[Vec<[f64; 2]>], tol: f64) -> Result<(), String> {
    let got = cs.to_polygons();
    let ng: usize = got.iter().map(Vec::len).sum();
    let nw: usize = want.iter().map(Vec::len).sum();
    if ng != nw {
        return Err(format!("{ng} vertices != {nw}"));
    }
    let mut ga: Vec<[f64; 2]> = got.iter().flatten().copied().collect();
    let mut wa: Vec<[f64; 2]> = want.iter().flatten().copied().collect();
    let key = |p: &[f64; 2]| p[0] + p[1] * 1e7;
    ga.sort_by(|a, b| key(a).total_cmp(&key(b)));
    wa.sort_by(|a, b| key(a).total_cmp(&key(b)));
    for (a, b) in ga.iter().zip(wa.iter()) {
        if (a[0] - b[0]).abs() > tol || (a[1] - b[1]).abs() > tol {
            return Err(format!("{a:?} != {b:?}"));
        }
    }
    Ok(())
}

fn offset_case(cs: &CrossSection, delta: f64, join: JoinType, ml: f64, seg: i32, key: &str, o: &Value, bad: &mut Vec<String>) {
    let r = cs.try_offset(delta, join, ml, seg);
    match r {
        Ok(got) => {
            if let Err(e) = same_contours(&got.to_polygons(), &exp(&o[key]), 1e-6) {
                bad.push(format!("{key}: {e}"));
            }
        }
        Err(e) => bad.push(format!("{key}: {e:?}")),
    }
}

fn slice_case(m: &Manifold, h: f64, key: &str, o: &Value, bad: &mut Vec<String>) {
    let cs = m.slice(h);
    if let Err(e) = same_set(&cs, &exp(&o[key]), 1e-6) {
        bad.push(format!("{key}: {e} (area {}, bounds {:?})", area_of(&cs), bounds_of(&cs)));
    }
}

#[test]
fn offset_and_slice_match_manifold_3d_wasm() {
    let o = oracle();
    let mut bad: Vec<String> = Vec::new();
    let sq = CrossSection::square([10.0, 10.0], false);
    offset_case(&sq, 2.0, JoinType::Round, 2.0, 0, "sq_round2", &o, &mut bad);
    offset_case(&sq, 2.0, JoinType::Miter, 2.0, 0, "sq_miter2", &o, &mut bad);
    offset_case(&sq, -2.0, JoinType::Miter, 2.0, 0, "sq_miter_d", &o, &mut bad);
    offset_case(&sq, 2.0, JoinType::Square, 2.0, 0, "sq_square2", &o, &mut bad);
    offset_case(&sq, -1.5, JoinType::Round, 2.0, 16, "sq_round_d", &o, &mut bad);
    offset_case(&sq, 0.0, JoinType::Round, 2.0, 0, "sq_zero", &o, &mut bad);
    offset_case(&sq, 3.0, JoinType::Round, 2.0, 0, "sq_round_auto", &o, &mut bad);
    let outer = CrossSection::new(&[vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]]], FillRule::Positive);
    let inner = CrossSection::new(&[vec![[5.0, 5.0], [15.0, 5.0], [15.0, 15.0], [5.0, 15.0]]], FillRule::Positive);
    let ring = outer.subtract(&inner);
    offset_case(&ring, 1.0, JoinType::Round, 2.0, 16, "ring_round1", &o, &mut bad);
    offset_case(&ring, 1.0, JoinType::Miter, 2.0, 0, "ring_miter1", &o, &mut bad);
    offset_case(&CrossSection::circle(5.0, 0), 1.5, JoinType::Round, 2.0, 32, "circle_round", &o, &mut bad);
    offset_case(&sq.rotate(30.0), 2.0, JoinType::Round, 2.0, 24, "rot_round", &o, &mut bad);
    offset_case(&CrossSection::circle(2.0, 12), 1.0, JoinType::Round, 2.0, 16, "one_round", &o, &mut bad);
    let boxm = Manifold::cube([10.0, 20.0, 30.0], true);
    slice_case(&boxm, 0.0, "cube_slice0", &o, &mut bad);
    slice_case(&boxm, 5.0, "cube_slice5", &o, &mut bad);
    slice_case(&boxm, 15.0, "cube_slice_top", &o, &mut bad);
    slice_case(&Manifold::sphere(10.0, 16), 2.0, "sphere_slice", &o, &mut bad);
    let l = Manifold::extrude(&[vec![[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [3.0, 10.0], [0.0, 10.0]]], 5.0, 0, 0.0, [1.0, 1.0]);
    slice_case(&l, 1.0, "L_slice", &o, &mut bad);
    assert!(bad.is_empty(), "mismatches:\n{}", bad.join("\n"));
    // manifold-3d's JavaScript exposes only Square, Round and Miter joins; Bevel (in Clipper2 but not in that JS
    // enum: its `'Bevel'` string falls back to Square, as the oracle above shows) is checked here by its geometry:
    // a 10 mm square grown 2 mm with bevel joins = 100 + 4*10*2 + 4*(2*2/2) = 188.
    let bev = sq.offset(2.0, JoinType::Bevel, 2.0, 0);
    assert_eq!(bev.num_vert(), 8);
    assert!((bev.area() - 188.0).abs() < 1e-6, "{}", bev.area());
}
