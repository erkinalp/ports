//! cc-civil's `ground-classify.js` against the frozen 0.14.0 test `tests/bin/test-civilcraft-ground.mjs` (the small
//! cloud's maxObject values, the empty cloud and the refused cell count) and a node-oracle run of the filter on an
//! 8 × 6 cloud with a raised block and a stray low point.

use cc_civil::geo::P3;
use cc_civil::ground_classify as gc;

fn cloud() -> Vec<P3> {
    let mut pts = Vec::new();
    for j in 0..6 {
        for i in 0..8 {
            let mut z = 0.1 * i as f64 + 0.05 * j as f64;
            if (3..=5).contains(&i) && (2..=4).contains(&j) {
                z += 6.0;
            }
            if i == 1 && j == 1 {
                z -= 2.0;
            }
            pts.push(P3 { x: i as f64 * 2.0, y: j as f64 * 2.0, z });
        }
    }
    pts
}

#[test]
fn the_filter_counts_and_keeps_the_lowest_points() {
    let mut o = gc::GroundOpts::new(2.0);
    o.max_object = Some(6.0);
    o.slope = Some(0.3);
    o.initial_height = Some(0.4);
    o.max_height = Some(3.0);
    let r = gc::classify_ground(&cloud(), &o).expect("classified");
    assert_eq!(r.counts.points, 48);
    assert_eq!(r.counts.cells, 48);
    assert_eq!(r.counts.ground, 44, "44 ground cells");
    assert_eq!(r.counts.objects, 3, "the raised block has 3 cells taken out");
    assert_eq!(r.counts.low_noise, 1, "the stray low point is dropped");
    assert_eq!(r.counts.filled, 0);
    assert_eq!(r.windows, vec![3]);
    assert_eq!(r.settings["cell"], serde_json::json!(2.0));
    assert_eq!(r.settings["lowNoise"], serde_json::json!(3.0));
    assert_eq!(r.ground.len(), 44);
    assert_eq!((r.ground[0].x, r.ground[0].y), (4.0, 0.0), "the first kept point is the cell (2, 0) at x = 4");
    assert!((r.ground[0].z - 0.2).abs() < 1e-12);
    assert!((r.ground[1].z - 0.3).abs() < 1e-12, "z of the second kept point");
}

#[test]
fn limits_and_what_is_left_out() {
    // the JS test's 20 × 20 cloud with a 4 × 4 raised block: maxObject sets what is taken out
    let block: Vec<P3> = (0..400)
        .map(|i| {
            let x = (i % 20) as f64 * 2.0;
            let y = (i / 20) as f64 * 2.0;
            let (ix, iy) = (i % 20, i / 20);
            let z = if (8..=11).contains(&ix) && (8..=11).contains(&iy) { 8.0 } else { 0.0 };
            P3 { x, y, z }
        })
        .collect();
    let mut small = gc::GroundOpts::new(2.0);
    small.max_object = Some(4.0);
    small.slope = Some(0.3);
    small.initial_height = Some(0.4);
    let small = gc::classify_ground(&block, &small).expect("classified");
    let mut big = gc::GroundOpts::new(2.0);
    big.max_object = Some(20.0);
    big.slope = Some(0.3);
    big.initial_height = Some(0.4);
    let big = gc::classify_ground(&block, &big).expect("classified");
    assert_eq!(small.counts.objects, 0, "a 4 × 4 block: 0 removed with maxObject 4");
    assert_eq!(big.counts.objects, 16, "a 4 × 4 block: 16 removed with maxObject 20");
    assert!(gc::classify_ground(&[], &gc::GroundOpts::new(1.0)).expect("empty").ground.is_empty(), "an empty cloud gives nothing");
    let far = vec![P3 { x: 0.0, y: 0.0, z: 0.0 }, P3 { x: 1e9, y: 1e9, z: 0.0 }];
    let e = gc::classify_ground(&far, &gc::GroundOpts::new(1.0)).expect_err("too many cells");
    assert_eq!(e.code(), "cells", "a cell size that would need more cells than allowed is refused with a code");
    assert_eq!(gc::classify_ground(&[], &gc::GroundOpts::new(0.0)).expect_err("cell").code(), "cell");
    // defaults: slope 0.3, maxObject 20 cells, initial height 0.3 cell, max height 6 cells
    let r = gc::classify_ground(&cloud(), &gc::GroundOpts::new(2.0)).expect("classified");
    assert_eq!(r.settings["slope"], serde_json::json!(0.3));
    assert_eq!(r.settings["maxObject"], serde_json::json!(40.0));
    assert_eq!(r.settings["initialHeight"], serde_json::json!(0.6));
    assert_eq!(r.settings["maxHeight"], serde_json::json!(12.0));
}
