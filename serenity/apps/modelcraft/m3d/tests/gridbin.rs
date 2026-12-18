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

    // the pure half of the baseplate: split counts and margins
    assert!(split_cells(5, 0.0, 0.0, Some(220.0), false).unwrap().len() == 1);
    assert!(split_cells(6, 0.0, 0.0, Some(220.0), false).unwrap().len() == 2);
    assert!(split_cells(10, 0.0, 0.0, Some(220.0), false).unwrap().len() == 2);
    let five = split_cells(5, 0.0, 0.0, Some(100.0), false).unwrap();
    assert!(five.len() == 3 || five.iter().map(|(_, c)| *c).collect::<Vec<_>>() == vec![2, 2, 1], "5 cells on a 100 bed: 3 pieces");
    assert!(split_cells(3, 0.0, 0.0, Some(30.0), false).is_err(), "a bed under one unit refused");
    assert!(split_cells(3, 0.0, 0.0, None, false).unwrap() == vec![(0, 3)]);
    let m = margin_of(&json!(3)).unwrap();
    assert!(m == Margin { l: 3.0, r: 3.0, f: 3.0, b: 3.0 });
    assert!(margin_of(&json!(-1)).is_err(), "a negative margin refused");
    assert!(margin_of(&json!({"l": 1, "r": 2, "f": 3, "b": 4})).unwrap() == Margin { l: 1.0, r: 2.0, f: 3.0, b: 4.0 });
    // the cutter skins are closed solids
    let closed = |t: &[[[f64; 3]; 3]]| -> bool {
        let mut e: std::collections::HashMap<(String, String), i32> = std::collections::HashMap::new();
        let key = |p: [f64; 3]| format!("{:.6},{:.6},{:.6}", p[0], p[1], p[2]);
        for [a, b, c] in t {
            for (p, q) in [(a, b), (b, c), (c, a)] {
                *e.entry((key(*p), key(*q))).or_insert(0) += 1;
            }
        }
        e.iter().all(|((a, b), n)| *n == 1 && e.get(&(b.clone(), a.clone())).copied() == Some(1))
    };
    for t in [
        hole_skin(0.0, 0.0, 0.0, "magnet", &fit, 0.0),
        hole_skin(0.0, 0.0, -1.0, "screw", &fit, 0.0),
        plate_hole(0.0, 0.0, "both", &fit, 3.4),
        cell_cut(0.0, 0.0, 0.0),
        dove(0.0, 0.0, 1.0, 0.0, 0.0, 2.0, true),
    ] {
        assert!(closed(&t), "cutter skin is closed");
    }
}
