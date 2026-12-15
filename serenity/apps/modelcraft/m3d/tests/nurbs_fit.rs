//! cc-nurbs fit (0.8 SU.747b): chords, averaging knots, interpolation through points (with/without end derivatives),
//! least squares and rebuild.

use cc_m3d::nurbs_curve::{MAX_CVS, MAX_DEG, clean_curve, point as cpoint};
use cc_m3d::nurbs_fit::*;

#[test]
fn fit_interpolation() {
    let q = [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, 0.0, 0.0]];
    let chord = params(&q, "chord");
    assert_eq!(chord.len(), 3);
    assert!((chord[1] - 0.5).abs() < 1e-12, "equal chords give 0, 0.5, 1");
    let uni = params(&q, "uniform");
    assert!((uni[1] - 0.5).abs() < 1e-12);
    let cen = params(&q, "centripetal");
    assert!((cen[2] - 1.0).abs() < 1e-12);
    // averaged knots for 5 controls of degree 2 with t = [0, 0, 0.5, 1, 1]
    let uk = averaged_knots(&[0.0, 0.0, 0.5, 1.0, 1.0], 2, 5);
    assert_eq!(uk, vec![0.0, 0.0, 0.0, 0.25, 0.75, 1.0, 1.0, 1.0]);
    // interpolate the three points with degree 2: passes through all of them
    let c = interpolate(&q, 2, "chord", None, None, None).unwrap();
    assert_eq!(c.deg, 2);
    for (i, pt) in q.iter().enumerate() {
        let u = chord[i];
        assert!((cpoint(&c, u)[0] - pt[0]).abs() < 1e-9 && (cpoint(&c, u)[1] - pt[1]).abs() < 1e-9, "passes point {i}");
    }
    // with end derivatives: the curve passes through the points with those start/end tangents
    let c2 = interpolate(&q, 2, "chord", None, Some([1.0, 2.0, 0.0]), Some([1.0, -2.0, 0.0])).unwrap();
    for (i, pt) in q.iter().enumerate() {
        let u = chord[i];
        assert!((cpoint(&c2, u)[0] - pt[0]).abs() < 1e-8 && (cpoint(&c2, u)[1] - pt[1]).abs() < 1e-8, "derivative fit point {i}");
    }
    let d = cc_m3d::nurbs_curve::derivs(&c2, 0.0, 1);
    assert!((d[1][0] - 1.0).abs() < 1e-7 && (d[1][1] - 2.0).abs() < 1e-7, "start tangent {:?}", d[1]);
    // approximate a straight line of 5 points with 2 control points: exact
    let line: Vec<[f64; 3]> = (0..5).map(|i| [i as f64, 0.0, 0.0]).collect();
    let a = approximate(&line, 1, 2, "chord", None, None).unwrap();
    assert_eq!(a.deg, 1);
    assert!((cpoint(&a, 0.5)[0] - 2.0).abs() < 1e-9, "the least-squares line's midpoint");
    let dev = deviation(&a, &line);
    assert!(dev.max < 1e-9 && dev.mean < 1e-9 && dev.at == 0);
    // rebuild the quadratic with 4 control points: same shape, small deviation
    let (r, rd) = rebuild(&c, 4, 2, None).unwrap();
    assert_eq!(r.deg, 2);
    assert!(rd.max < 1e-6, "rebuild deviation {}", rd.max);
    assert_eq!(clean_curve(1, &[0.0, 0.0, 1.0, 1.0], &[[0.0; 3], [1.0, 0.0, 0.0]], None, MAX_CVS, MAX_DEG).unwrap().deg, 1);
    assert_eq!(interpolate(&[[0.0; 3]], 2, "chord", None, None, None).err(), Some("nurbs.err.cv_count"));
}
