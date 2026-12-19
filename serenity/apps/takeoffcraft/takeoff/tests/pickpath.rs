//! The "Pick linework to measure" section of TakeoffCraft 0.14.0's `tests/bin/test-takeoffcraft.mjs` (0.8 SU.880:
//! pickpath.js), ported: the connected path, gaps, junctions, undo per segment, candidates, loops and the limits.

use cc_takeoff::geom::P;
use cc_takeoff::pickpath::*;
use cc_takeoff::snap::{Linework, SnapIndex};
use std::f64::consts::PI;

fn mk(segs: &[[f64; 4]]) -> SnapIndex {
    let mut flat: Vec<f64> = Vec::new();
    for s in segs {
        flat.extend_from_slice(s);
    }
    let lw = Linework { segs: flat, curve: vec![], n: segs.len(), truncated: false };
    SnapIndex::new(&lw)
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}
fn pt(x: f64, y: f64) -> P {
    P::new(x, y)
}

#[test]
fn connected_paths_and_loops() {
    let rect =
        [[100.0, 0.0, 100.0, 50.0], [0.0, 0.0, 0.0, 50.0], [100.0, 0.0, 0.0, 0.0], [0.0, 50.0, 100.0, 50.0], [300.0, 300.0, 400.0, 300.0]];
    let ix = mk(&rect);
    let c = chain_from(&ix, 0, 1.5);
    assert_eq!(c.segs.len(), 4, "the whole connected path: four sides, not the stray line");
    assert!(c.closed, "a rectangle closes");
    assert!(near(path_length(&c, &ix), 300.0), "its length is the perimeter (300)");
    assert!(near(path_area(&c, &ix), 5000.0), "its area is 100 x 50");
    assert_eq!(path_points(&c, &ix).len(), 4, "four vertices, the first not repeated");

    let l = mk(&[[0.0, 0.0, 100.0, 0.0], [101.0, 0.0, 101.0, 60.0]]);
    let joined = chain_from(&l, 0, 1.5);
    let apart = chain_from(&l, 0, 0.5);
    assert_eq!(joined.segs.len(), 2, "a gap smaller than the tolerance is bridged");
    assert_eq!(joined.gaps.len(), 1);
    assert!(near(joined.gaps[0].d, 1.0), "the bridged gap is reported (1 unit)");
    assert!(!joined.closed, "an open run is not closed");
    assert_eq!(apart.segs.len(), 1, "a gap larger than the tolerance stops the path");

    let t = mk(&[[0.0, 0.0, 50.0, 0.0], [50.0, 0.0, 100.0, 0.0], [50.0, 0.0, 50.0, 40.0]]);
    let t1 = chain_from(&t, 0, 1.5);
    assert!(t1.segs.len() == 2 && near(path_length(&t1, &t), 100.0), "at a T the path goes straight on and leaves the branch");

    let tr = trim_last(&joined, &l);
    assert_eq!(tr.as_ref().map(|p| p.segs.len()), Some(1), "Backspace takes the last segment off");
    assert!(tr.as_ref().and_then(|p| trim_last(p, &l)).is_none(), "the last segment left goes with the path");
    let tr2 = trim_last(&c, &ix).unwrap();
    let e = c.segs.last().unwrap().s;
    let (ax, ay, bx, by) = ix.seg_at(e);
    assert!(!tr2.closed && tr2.segs.len() == 3 && near(path_length(&tr2, &ix) + (bx - ax).hypot(by - ay), 300.0));

    let two = mk(&[[0.0, 0.0, 100.0, 0.0], [0.0, 1.0, 100.0, 1.0], [0.0, 0.0, 0.0, 1.0]]);
    assert!(!candidates_at(&two, pt(50.0, 0.5), 1.0, 1.5, 6).is_empty(), "a pick near lines gives candidates");
    assert!(candidates_at(&ix, pt(200.0, 200.0), 3.0, 1.5, 6).is_empty(), "a click on blank paper picks no line");
    let loops = loops_around(&ix, pt(50.0, 25.0), 1.5, 6);
    assert!(loops.len() == 1 && near(path_area(&loops[0], &ix), 5000.0), "a click inside the rectangle finds its loop");
    assert!(loops_around(&ix, pt(350.0, 100.0), 1.5, 6).is_empty(), "a click outside any closed path finds none");

    let nest = mk(&[
        [0.0, 0.0, 100.0, 0.0],
        [100.0, 0.0, 100.0, 100.0],
        [100.0, 100.0, 0.0, 100.0],
        [0.0, 100.0, 0.0, 0.0],
        [30.0, 30.0, 70.0, 30.0],
        [70.0, 30.0, 70.0, 70.0],
        [70.0, 70.0, 30.0, 70.0],
        [30.0, 70.0, 30.0, 30.0],
    ]);
    let nl = loops_around(&nest, pt(50.0, 50.0), 1.5, 6);
    assert!(
        nl.len() == 2 && path_area(&nl[0], &nest) < path_area(&nl[1], &nest) && near(path_area(&nl[0], &nest), 1600.0),
        "nested loops: the inner one first"
    );
    assert!(near(step_gap(1.5, 1.0), 2.25));
    assert_eq!(step_gap(GAP_MAX, 1.0), GAP_MAX);
    assert_eq!(step_gap(GAP_MIN, -1.0), GAP_MIN);
}

#[test]
fn a_long_run_and_small_gaps() {
    let mut big: Vec<[f64; 4]> = Vec::new();
    for i in 0..2000 {
        big.push([i as f64, 0.0, (i + 1) as f64, 0.0]);
    }
    let idx = mk(&big);
    let bc = chain_from(&idx, 1000, 1.5);
    assert_eq!(bc.segs.len(), 2000, "a 2,000-segment run chains to its ends");
    assert!(!bc.closed);
    assert!(near(path_length(&bc, &idx), 2000.0));
    let _ = PI;
}
