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

#[test]
fn fit_many_and_surfaces() {
    // one interpolation for two homogeneous lists (weights one) through 3 parameters, degree 2
    let l1: Vec<[f64; 4]> = vec![[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 0.0, 1.0], [2.0, 0.0, 0.0, 1.0]];
    let l2: Vec<[f64; 4]> = vec![[0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0], [2.0, 0.0, 1.0, 1.0]];
    let t = [0.0, 0.5, 1.0];
    let r = interpolate_many(&[l1, l2], &t, 2, None, None).unwrap();
    assert_eq!(r.deg, 2);
    assert_eq!(r.rows.len(), 2);
    assert_eq!(r.rows[0].len(), 3);
    assert!(
        (r.rows[0][1][0] - 1.0).abs() < 1e-9 && (r.rows[0][1][1] - 2.0).abs() < 1e-9,
        "control point 1 is (1,2) so the curve passes (1,1) at t=0.5"
    );
    // fit a bilinear surface z = u*v exactly with degree 1 on 2x2 controls
    let tu = [0.0, 0.5, 1.0];
    let tv = [0.0, 0.5, 1.0];
    let q: Vec<Vec<[f64; 3]>> = tu.iter().map(|&u| tv.iter().map(|&v| [u, v, u * v]).collect()).collect();
    let ku = [0.0, 0.0, 1.0, 1.0];
    let kv = [0.0, 0.0, 1.0, 1.0];
    let s = fit_surface_grid(&q, &tu, &tv, 1, 1, &ku, &kv).unwrap();
    assert_eq!((s.deg_u, s.deg_v, s.cvs.len(), s.cvs[0].len()), (1, 1, 2, 2));
    let p = cc_m3d::nurbs_surface::point(&s, 0.25, 0.75);
    assert!((p[0] - 0.25).abs() < 1e-9 && (p[1] - 0.75).abs() < 1e-9 && (p[2] - 0.1875).abs() < 1e-9, "fit bilinear {p:?}");
    // fitSurfaceTo a bilinear function: within tol at 2x2
    let (s2, dev) = fit_surface_to(&|u, v| [u, v, u * v], 1, 1, 1e-9, 8, 4, None).unwrap();
    assert!(dev < 1e-9, "bilinear surface fit deviation {dev}");
    assert!((cc_m3d::nurbs_surface::point(&s2, 0.4, 0.6)[2] - 0.24).abs() < 1e-9);
    // fitTo a quadratic function: p=2 recovers it
    let (c, d) = fit_to(&|x| [x, x * x, 0.0], 2, 1e-9, 10, 4, None).unwrap();
    assert_eq!(c.deg, 2);
    assert!(d < 1e-9, "quadratic curve fit deviation {d}");
    assert!((cpoint(&c, 0.3)[1] - 0.09).abs() < 1e-9);
}

#[test]
fn fit_polyline() {
    // an L-shaped polyline: split at the 90° corner into two lines
    let pts = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]];
    let (c, dev) = curve_from_polyline(&pts, 1e-6, core::f64::consts::FRAC_PI_6).unwrap();
    assert!(dev < 1e-9, "L polyline deviation {dev}");
    assert_eq!(c.cvs.len(), 3, "two joined line pieces share the corner");
    assert!((cpoint(&c, 0.25)[0] - 0.5).abs() < 1e-6 && cpoint(&c, 0.25)[1].abs() < 1e-6);
    // collinear points become one line with zero deviation
    let line_pts = [[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [1.0, 0.0, 0.0]];
    let (l, d2) = curve_from_polyline(&line_pts, 1e-6, core::f64::consts::FRAC_PI_6).unwrap();
    assert_eq!(l.deg, 1);
    assert!(d2 < 1e-9, "straight run deviation {d2}");
    assert!((cpoint(&l, 0.5)[0] - 0.5).abs() < 1e-9);
    // a closed square comes back closed with the corner kept
    let sq = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]];
    let (s, d3) = curve_from_polyline(&sq, 1e-6, core::f64::consts::FRAC_PI_6).unwrap();
    assert!(d3 < 1e-9, "closed square deviation {d3}");
    let (a, b) = cc_m3d::nurbs_curve::domain(&s);
    assert!(cpoint(&s, a).iter().zip(cpoint(&s, b).iter()).all(|(x, y)| (x - y).abs() < 1e-9), "closed run starts and ends together");
    assert_eq!(curve_from_polyline(&[[0.0; 3]], 1e-6, 0.5).err(), Some("nurbs.err.cv_count"));
}

#[test]
fn fit_tolerance_oracle() {
    // oracle from node with app/nurbs/fit.js (modelcraft-v0.14.0): 16-point sine interpolated cubic, tol 0.01
    let pts: Vec<[f64; 3]> = (0..16)
        .map(|i| {
            let t = i as f64 / 15.0;
            [t, (t * core::f64::consts::PI * 1.5).sin() * 0.8, 0.0]
        })
        .collect();
    let c = interpolate(&pts, 3, "chord", None, None, None).unwrap();
    let r = rebuild_to_tolerance(&c, 0.01, 3, 50).unwrap().expect("the JS reduces it to 14 points");
    assert_eq!(r.points, 14, "JS points 14");
    assert_eq!(r.curve.cvs.len(), 14);
    assert!((r.max_deviation - 0.007406493764375389).abs() < 1e-9, "JS maxDeviation 0.007406493764375389, got {}", r.max_deviation);
    assert!((r.curve.cvs[0][0]).abs() < 1e-12 && (r.curve.cvs[0][1]).abs() < 1e-12);
    let last = r.curve.cvs[r.curve.cvs.len() - 1];
    assert!((last[0] - 1.0).abs() < 1e-9 && (last[1] + 0.8).abs() < 1e-9);
    // oracle from node: curveFromPolyline of q with corner pi/6, tol 1e-3
    let q = [[0.0, 0.0, 0.0], [0.5, 0.6, 0.0], [1.0, 0.9, 0.0], [1.5, 0.4, 0.0], [2.0, 0.0, 0.0]];
    let f = curve_from_polyline(&q, 1e-3, core::f64::consts::FRAC_PI_6).unwrap();
    assert_eq!(f.0.deg, 2, "JS deg 2");
    assert_eq!(f.0.cvs.len(), 5, "JS 5 control points");
    assert!(f.1.abs() < 1e-12, "JS maxDeviation 0");
    assert_eq!(f.0.cvs[0], [0.0, 0.0, 0.0]);
    assert!((f.0.knots[3] - 0.5041).abs() < 5e-4, "JS knot ~0.5041, got {}", f.0.knots[3]);
}
