//! cc-nurbs curve evaluation (0.8 SU.747b): line and quadratic Bézier values, derivatives, tangent, curvature and
//! curvature vector, homogeneous roundtrip and cleanCurve's codes.

use cc_m3d::nurbs_curve::*;

fn close3(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    (a[0] - b[0]).abs() <= tol && (a[1] - b[1]).abs() <= tol && (a[2] - b[2]).abs() <= tol
}

#[test]
fn curve_evaluation() {
    let l = line([0.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
    assert_eq!(domain(&l), (0.0, 1.0));
    assert!(!is_rational(&l));
    assert!(close3(point(&l, 0.25), [0.5, 0.0, 0.0], 1e-12));
    assert!(close3(point(&l, -5.0), [0.0, 0.0, 0.0], 1e-12), "clamped below the domain");
    let d = derivs(&l, 0.5, 2);
    assert!(close3(d[0], [1.0, 0.0, 0.0], 1e-12) && close3(d[1], [2.0, 0.0, 0.0], 1e-12) && close3(d[2], [0.0; 3], 1e-12));
    assert!(close3(tangent(&l, 0.5), [1.0, 0.0, 0.0], 1e-12));
    assert_eq!(curvature(&l, 0.5), 0.0);
    assert_eq!(torsion(&l, 0.5), 0.0);
    // quadratic Bézier (0,0)-(1,1)-(2,0) at its apex: C=(1,0.5), C'=(2,0), C''=(0,-4), curvature 1, centre below
    let q = clean_curve(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, 0.0, 0.0]], None, MAX_CVS, MAX_DEG)
        .unwrap();
    assert!(close3(point(&q, 0.5), [1.0, 0.5, 0.0], 1e-12));
    assert!(close3(tangent(&q, 0.5), [1.0, 0.0, 0.0], 1e-12));
    assert!((curvature(&q, 0.5) - 1.0).abs() < 1e-12, "parabola apex curvature {}", curvature(&q, 0.5));
    assert!(close3(curvature_vector(&q, 0.5), [0.0, -1.0, 0.0], 1e-12));
    assert!((torsion(&q, 0.5)).abs() < 1e-12);
    // homogeneous
    let pw = [[1.0, 0.0, 0.0, 1.0], [1.0, 1.0, 0.0, 2.0], [0.0, 1.0, 0.0, 1.0]];
    let hc = from_h(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &pw);
    assert!(is_rational(&hc));
    assert!(close3(hc.cvs[1], [0.5, 0.5, 0.0], 1e-12));
    assert_eq!(hc.w, Some(vec![1.0, 2.0, 1.0]));
    let c = hcvs(&hc);
    assert_eq!(c[1], [1.0, 1.0, 0.0, 2.0]);
    // cleanCurve codes
    assert_eq!(clean_curve(0, &[0.0, 0.0, 1.0, 1.0], &[[0.0; 3], [1.0, 0.0, 0.0]], None, MAX_CVS, MAX_DEG).err(), Some("nurbs.err.degree"));
    assert_eq!(clean_curve(1, &[0.0, 0.0, 1.0, 1.0], &[[0.0; 3]], None, MAX_CVS, MAX_DEG).err(), Some("nurbs.err.cv_count"));
    assert_eq!(
        clean_curve(1, &[0.0, 1.0, 0.0, 1.0], &[[0.0; 3], [1.0, 0.0, 0.0]], None, MAX_CVS, MAX_DEG).err(),
        Some("nurbs.err.knots_order")
    );
    assert_eq!(
        clean_curve(1, &[0.0, 0.0, 1.0, 1.0], &[[0.0; 3], [1.0, 0.0, 0.0]], Some(&[1.0, 0.0]), MAX_CVS, MAX_DEG).err(),
        Some("nurbs.err.weights")
    );
    let ok = clean_curve(1, &[0.0, 0.0, 1.0, 1.0], &[[0.0; 3], [1.0, 0.0, 0.0]], Some(&[1.0, 1.0]), MAX_CVS, MAX_DEG).unwrap();
    assert!(ok.w.is_none(), "all weights one is polynomial");
}

#[test]
fn curve_operations() {
    let l = line([0.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
    // insert a knot: the line is still the same line, with a knot at 0.25
    let k = insert_knot(&l, 0.25, 1).unwrap();
    assert_ne!(k.knots, l.knots);
    assert!(close3(point(&k, 0.25), [0.5, 0.0, 0.0], 1e-12));
    let r = refine(&l, &[0.25, 0.75]).unwrap();
    assert!(close3(point(&r, 0.6), [1.2, 0.0, 0.0], 1e-12));
    assert_eq!(insert_knot(&l, 0.0, 1).err(), Some("nurbs.err.knot_outside"), "a knot at an end is outside");
    let (a, b) = split(&l, 0.5).unwrap();
    assert!(close3(point(&a, 0.25), [0.5, 0.0, 0.0], 1e-12) && close3(point(&b, 0.75), [1.5, 0.0, 0.0], 1e-12));
    let seg = segment(&l, 0.25, 0.75).unwrap();
    assert!(close3(point(&seg, domain(&seg).0), [0.5, 0.0, 0.0], 1e-12) && close3(point(&seg, domain(&seg).1), [1.5, 0.0, 0.0], 1e-12));
    let rv = reverse(&l);
    assert!(close3(point(&rv, 0.0), [2.0, 0.0, 0.0], 1e-12) && close3(point(&rv, 1.0), [0.0, 0.0, 0.0], 1e-12));
    let rp = reparam(&l, 2.0, 4.0);
    assert_eq!(domain(&rp), (2.0, 4.0));
    assert!(close3(point(&rp, 3.0), [1.0, 0.0, 0.0], 1e-12));
    let m = [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0, 3.0, 0.0, 0.0, 0.0, 1.0];
    let tr = transform(&l, &m);
    assert!(close3(point(&tr, 0.0), [1.0, 2.0, 3.0], 1e-12) && close3(point(&tr, 1.0), [3.0, 2.0, 3.0], 1e-12));
    let (e0, e1) = ends_of(&l);
    assert!(close3(e0, [0.0, 0.0, 0.0], 1e-12) && close3(e1, [2.0, 0.0, 0.0], 1e-12));
    let (lo, hi) = bbox(&l);
    assert_eq!(lo, [0.0, 0.0, 0.0]);
    assert_eq!(hi, [2.0, 0.0, 0.0]);
    assert!((arc_length(&l, None, None) - 2.0).abs() < 1e-12, "straight line length 2");
    assert!((param_at_length(&l, 0.5) - 0.25).abs() < 1e-9, "half a unit along is u=0.25");
    let t = tessellate(&l, 0.01, 64);
    assert!(t.points.len() >= 2 && close3(t.points[0], [0.0, 0.0, 0.0], 1e-12));
}
