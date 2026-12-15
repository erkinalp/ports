//! cc-nurbs surface evaluation (0.8 SU.747b): a flat bilinear patch, its forms/normal/curvature and iso-curves.
use cc_m3d::nurbs_curve::{MAX_CVS, MAX_DEG};

use cc_m3d::nurbs_surface::*;

fn close3(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    (a[0] - b[0]).abs() <= tol && (a[1] - b[1]).abs() <= tol && (a[2] - b[2]).abs() <= tol
}

#[test]
fn surface_core() {
    // flat unit square in z = 0: cvs[i][j], i along u (x), j along v (y)
    let cvs = vec![vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.0]], vec![[1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]];
    let s = clean_surface(1, 1, &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 1.0, 1.0], &cvs, None, MAX_CVS, MAX_DEG).unwrap();
    assert!(!s.knots_u.is_empty());
    assert_eq!(domain_u(&s), (0.0, 1.0));
    assert_eq!(domain_v(&s), (0.0, 1.0));
    assert!(close3(point(&s, 0.5, 0.25), [0.5, 0.25, 0.0], 1e-12));
    let d = derivs(&s, 0.5, 0.25, 2);
    assert!(close3(d[1][0], [1.0, 0.0, 0.0], 1e-12), "Su = X");
    assert!(close3(d[0][1], [0.0, 1.0, 0.0], 1e-12), "Sv = Y");
    let n = normal(&s, 0.5, 0.5);
    assert!(close3(n, [0.0, 0.0, 1.0], 1e-12));
    let f = forms(&s, 0.5, 0.5);
    assert_eq!((f.e, f.f, f.g), (1.0, 0.0, 1.0));
    assert_eq!((f.l, f.m, f.n), (0.0, 0.0, 0.0));
    let c = curvature(&s, 0.5, 0.5);
    assert_eq!((c.k, c.h, c.k1, c.k2), (0.0, 0.0, 0.0, 0.0));
    assert_eq!(normal_curvature(&s, 0.5, 0.5, [1.0, 0.0, 0.0]), 0.0);
    // iso-curves: u fixed 0.5 is the vertical line x = 0.5; v fixed 0.5 the horizontal line y = 0.5
    let cu = iso_curve(&s, 'u', 0.5);
    assert!(close3(cc_m3d::nurbs_curve::point(&cu, 0.0), [0.5, 0.0, 0.0], 1e-12));
    assert!(close3(cc_m3d::nurbs_curve::point(&cu, 1.0), [0.5, 1.0, 0.0], 1e-12));
    let cv = iso_curve(&s, 'v', 0.5);
    assert!(close3(cc_m3d::nurbs_curve::point(&cv, 0.0), [0.0, 0.5, 0.0], 1e-12));
    assert!(close3(cc_m3d::nurbs_curve::point(&cv, 1.0), [1.0, 0.5, 0.0], 1e-12));
    // homogeneous grid roundtrip
    let h = hgrid(&s);
    let s2 = from_h_grid(1, 1, &s.knots_u, &s.knots_v, &h);
    assert!(close3(point(&s2, 0.25, 0.75), [0.25, 0.75, 0.0], 1e-12));
    assert_eq!(clean_surface(0, 1, &[0.0; 3], &[0.0; 3], &cvs, None, MAX_CVS, MAX_DEG).err(), Some("nurbs.err.degree"));
    let bad = vec![vec![[0.0; 3]]];
    assert_eq!(
        clean_surface(1, 1, &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 1.0, 1.0], &bad, None, MAX_CVS, MAX_DEG).err(),
        Some("nurbs.err.cv_count")
    );
}
