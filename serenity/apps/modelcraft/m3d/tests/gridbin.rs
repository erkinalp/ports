//! Ported from the pure-layout part of `grid-bin-solid.mjs` (0.13 MW.102 grid-bin-solid.js): the table, fit, rings,
//! levels and clearances (binSolid/baseplateSolids need the join/cut booleans and are not ported yet).

use cc_m3d::gridbin::*;
use serde_json::json;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn grid_bin_table_fit_rings_and_clearances() {
    assert!(close(foot_height(), 4.75, 1e-9) && close(socket_height(), 4.65, 1e-9) && close(lip_height(), 4.4, 1e-9));
    let fit = Fit::default();
    let lv = foot_levels(&fit);
    assert_eq!(lv.len(), 4);
    assert!(
        close(lv[0].1 * 2.0, 35.6, 1e-9)
            && close(lv[1].1 * 2.0, 37.2, 1e-9)
            && close(lv[2].1 * 2.0, 37.2, 1e-9)
            && close(lv[3].1 * 2.0, 41.5, 1e-9)
    );
    assert!(close(lv[0].2, 0.8, 1e-9) && close(lv[1].2, 1.6, 1e-9) && close(lv[3].2, 3.75, 1e-9));
    assert!(close(lv[1].0, 0.8, 1e-9) && close(lv[2].0, 2.6, 1e-9) && close(lv[3].0, 4.75, 1e-9));
    let sl = socket_levels();
    assert!(
        close(sl[0].1 * 2.0, 36.3, 1e-9)
            && close(sl[1].1 * 2.0, 37.7, 1e-9)
            && close(sl[3].1 * 2.0, 42.0, 1e-9)
            && close(sl[3].2, 4.0, 1e-9)
            && close(sl[3].0, 4.65, 1e-9)
    );
    let n0 = foot_ring(0, &fit, 0.0, 0.0).1.len();
    assert!(
        [0, 1, 2, 3].iter().all(|k| foot_ring(*k, &fit, 0.0, 0.0).1.len() == n0 && socket_ring(*k, 0.0, 0.0).1.len() == n0),
        "the same number of points ({n0}) at every level"
    );
    let f2 = clean_fit(&json!({"clearance": 9, "magnetD": "x", "screwH": -3}));
    assert!(f2.clearance == 1.0 && f2.magnet_d == 6.5 && f2.screw_h == 1.0, "cleanFit clamps and falls back");
    let cs = fit_clearances(&fit, "socket");
    let cmin = cs.iter().map(|x| x.c).fold(f64::INFINITY, f64::min);
    assert!(cmin >= 0.25 - 1e-9);
    assert!(cs.iter().filter(|x| x.h >= 0.1).all(|x| close(x.c, 0.25, 1e-9)), "0.25 clearance from 0.1 up");
    let cl = fit_clearances(&fit, "lip");
    let all_min = cl.iter().map(|x| x.c).fold(f64::INFINITY, f64::min);
    let up_min = cl.iter().filter(|x| x.q.unwrap_or(0.0) <= 3.9).map(|x| x.c).fold(f64::INFINITY, f64::min);
    assert!(all_min >= 0.0 && up_min >= 0.25 - 1e-9, "bin on lip clearances");
    // loft/volume/extent: a 10 x 10 x 2 box as one skin, volume 200
    let ring = ring_pts(0.0, 0.0, 5.0, 5.0, [0.0, 0.0, 0.0, 0.0]);
    let tris = loft(&[(0.0, ring.clone()), (2.0, ring.clone())]);
    let e = extent(&tris);
    assert!(close(volume(&tris), 200.0, 1e-6) && close(e.width, 10.0, 1e-9) && close(e.depth, 10.0, 1e-9) && close(e.height, 2.0, 1e-9));
}
