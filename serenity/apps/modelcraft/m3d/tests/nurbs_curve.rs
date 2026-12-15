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

#[test]
fn curve_closest_and_constructors() {
    let l = line([0.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
    let (u, q, d) = closest_param(&l, [0.5, 1.0, 0.0], None);
    assert!((u - 0.25).abs() < 1e-9 && close3(q, [0.5, 0.0, 0.0], 1e-9) && (d - 1.0).abs() < 1e-9);
    let (_, _, d0) = closest_param(&l, [0.5, 1.0, 0.0], Some(0.9));
    assert!(d0 > 0.5, "the starting guess is improved");
    let pl = polyline(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]).unwrap();
    assert_eq!(pl.deg, 1);
    assert_eq!(domain(&pl), (0.0, 1.0));
    assert!(close3(point(&pl, 0.25), [0.5, 0.0, 0.0], 1e-9));
    assert!(close3(point(&pl, 0.75), [1.0, 0.5, 0.0], 1e-9));
    // quarter circle: endpoints on X and Y, the middle at 45 degrees, length pi/2
    let qarc = arc([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0, core::f64::consts::FRAC_PI_2).unwrap();
    let (a, b) = domain(&qarc);
    assert!(close3(point(&qarc, a), [1.0, 0.0, 0.0], 1e-12));
    assert!(close3(point(&qarc, b), [0.0, 1.0, 0.0], 1e-9));
    let mid = point(&qarc, (a + b) / 2.0);
    assert!(close3(mid, [core::f64::consts::FRAC_1_SQRT_2, core::f64::consts::FRAC_1_SQRT_2, 0.0], 1e-9), "quarter arc midpoint {mid:?}");
    let len = arc_length(&qarc, None, None);
    assert!((len - core::f64::consts::FRAC_PI_2).abs() < 1e-3, "arc length {len}");
    let c = circle([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], 2.0).unwrap();
    assert!(is_rational(&c));
    assert_eq!(c.knots.iter().filter(|x| **x == 0.0).count(), 3);
    let p0 = point(&c, domain(&c).0);
    assert!(
        ((p0[0] - 1.0).powi(2) + (p0[1] - 2.0).powi(2)).sqrt() - 2.0 < 1e-9 && (p0[2] - 3.0).abs() < 1e-12,
        "circle starts on its radius"
    );
    assert!(same_curve(&l, &l, 1e-9, 16));
    assert!(same_curve(&l, &reverse(&l), 1e-9, 16), "a curve and its reverse are the same curve");
}

#[test]
fn curve_degree_ops() {
    let q = clean_curve(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, 0.0, 0.0]], None, MAX_CVS, MAX_DEG)
        .unwrap();
    let pieces = decompose(&q).unwrap();
    assert_eq!(pieces.len(), 1, "a Bézier curve is one piece");
    assert_eq!(pieces[0].deg, 2);
    // degree elevation keeps the curve's points (no knot removal yet, but the shape is the same)
    let e = elevate(&q, 1).unwrap();
    assert_eq!(e.deg, 3);
    for u in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert!(close3(point(&e, u), point(&q, u), 1e-12), "elevated point at {u}");
    }
    // reducing the elevated cubic recovers the quadratic's points
    let (r, err) = reduce(&e, 1e-9).expect("a raised quadratic reduces back");
    assert_eq!(r.deg, 2);
    assert!(err < 1e-12);
    for u in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert!(close3(point(&r, u), point(&q, u), 1e-9), "reduced point at {u}");
    }
    assert!(reduce(&q, 1e-12).is_none(), "a real quadratic does not reduce to a straight line");
    assert_eq!(elevate(&q, 14).err(), Some("nurbs.err.degree"), "above MAX_DEG");
}

#[test]
fn curve_remove_knot() {
    let l = line([0.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
    let k = insert_knot(&l, 0.25, 1).unwrap();
    assert!(k.knots.contains(&0.25));
    let r = remove_knot(&k, 0.25, 1, 1e-9);
    assert_eq!(r.removed, 1);
    assert!(!r.curve.knots.contains(&0.25), "the interior knot is gone");
    for u in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert!(close3(point(&r.curve, u), point(&l, u), 1e-12), "same line at {u}");
    }
    let none = remove_knot(&l, 0.5, 1, 1e-9);
    assert_eq!(none.removed, 0, "no knot at 0.5 to remove");
    // a multi-span quadratic raised and reduced: the post-pass restores the simple knot vector
    let q = clean_curve(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, 0.0, 0.0]], None, MAX_CVS, MAX_DEG)
        .unwrap();
    let q2 = insert_knot(&q, 0.5, 1).unwrap();
    let e = elevate(&q2, 1).unwrap();
    let mult = e.knots.iter().filter(|x| (**x - 0.5).abs() < 1e-12).count();
    assert_eq!(mult, 2, "degree 3, continuity C1: one knot copy removed after elevation");
    for u in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert!(close3(point(&e, u), point(&q, u), 1e-12));
    }
}

#[test]
fn curve_join() {
    let a = line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let b = line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
    let j = join(&[a.clone(), b.clone()], 1e-6).unwrap();
    assert_eq!(j.deg, 1);
    assert!((arc_length(&j, None, None) - 2.0).abs() < 1e-9, "joined length 2");
    let (a0, a1) = ends_of(&j);
    assert!(close3(a0, [0.0, 0.0, 0.0], 1e-9) && close3(a1, [2.0, 0.0, 0.0], 1e-9));
    // a reversed second piece is turned round to meet the first
    let r = reverse(&b);
    let j2 = join(&[a.clone(), r], 1e-6).unwrap();
    let (_, e2) = ends_of(&j2);
    assert!(close3(e2, [2.0, 0.0, 0.0], 1e-9), "reversed piece joined end to start");
    // a gap is refused
    let gap = line([3.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
    assert_eq!(join(&[a, gap], 1e-6).err(), Some("nurbs.err.join_gap"));
    assert_eq!(join(&[], 1e-6).err(), Some("nurbs.err.cv_count"));
}

#[test]
fn curve_curve_closest() {
    let a = line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let b = line([0.0, 1.0, 0.0], [1.0, 1.0, 0.0]);
    let r = curve_curve(&a, &b);
    assert!((r.d - 1.0).abs() < 1e-9, "parallel lines 1 apart, got {}", r.d);
    assert!((0.0..=1.0).contains(&r.s) && (0.0..=1.0).contains(&r.t));
    // crossing lines: the vertical line at x=0.5 meets the x-axis
    let v = line([0.5, -1.0, 0.0], [0.5, 1.0, 0.0]);
    let r2 = curve_curve(&a, &v);
    assert!(r2.d < 1e-9, "crossing lines distance {}", r2.d);
    assert!((r2.s - 0.5).abs() < 1e-9, "s at the crossing {}", r2.s);
    // a gap to segments that do not overlap in parameter
    let far = line([2.0, 0.0, 0.0], [3.0, 0.0, 0.0]);
    let r3 = curve_curve(&a, &far);
    assert!((r3.d - 1.0).abs() < 1e-9 && (r3.s - 1.0).abs() < 1e-9 && r3.t.abs() < 1e-9);
}
