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

#[test]
fn surface_operations_and_edges() {
    let cvs = vec![vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.0]], vec![[1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]];
    let s = clean_surface(1, 1, &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 1.0, 1.0], &cvs, None, MAX_CVS, MAX_DEG).unwrap();
    // insert a knot along u: same shape, with a knot at 0.5
    let k = insert_knot(&s, 'u', 0.5, 1).unwrap();
    assert!(k.knots_u.contains(&0.5));
    assert!(close3(point(&k, 0.25, 0.25), [0.25, 0.25, 0.0], 1e-12));
    let r = refine(&s, 'v', &[0.25, 0.75]).unwrap();
    assert!(close3(point(&r, 0.6, 0.3), [0.6, 0.3, 0.0], 1e-12));
    let e = elevate(&s, 'u', 1).unwrap();
    assert_eq!(e.deg_u, 2);
    assert!(close3(point(&e, 0.3, 0.7), [0.3, 0.7, 0.0], 1e-12));
    // reverse u: u=0.25 now reads the point that was at 0.75
    let rv = reverse(&s, 'u').unwrap();
    assert!(close3(point(&rv, 0.25, 0.25), [0.75, 0.25, 0.0], 1e-12));
    // swap: u and v exchange
    let sw = swap(&s);
    assert_eq!((sw.deg_u, sw.deg_v), (1, 1));
    assert!(close3(point(&sw, 0.25, 0.75), [0.75, 0.25, 0.0], 1e-12));
    // split at u = 0.5
    let (a, b) = split(&s, 'u', 0.5).unwrap();
    assert!(close3(point(&a, 0.25, 0.25), [0.25, 0.25, 0.0], 1e-12));
    assert!(close3(point(&b, 0.75, 0.25), [0.75, 0.25, 0.0], 1e-12));
    // reparam, transform, bbox, size, area
    let rp = reparam(&s, (2.0, 4.0), (10.0, 20.0));
    assert_eq!(domain_u(&rp), (2.0, 4.0));
    assert_eq!(domain_v(&rp), (10.0, 20.0));
    assert!(close3(point(&rp, 3.0, 15.0), [0.5, 0.5, 0.0], 1e-12));
    let m = [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0, 3.0, 0.0, 0.0, 0.0, 1.0];
    let tr = transform(&s, &m);
    assert!(close3(point(&tr, 0.25, 0.75), [1.25, 2.75, 3.0], 1e-12));
    let (lo, hi) = bbox(&s);
    assert_eq!(lo, [0.0, 0.0, 0.0]);
    assert_eq!(hi, [1.0, 1.0, 0.0]);
    assert!((size(&s) - 2.0_f64.sqrt()).abs() < 1e-12);
    assert!((area(&s) - 1.0).abs() < 1e-9, "flat unit square area 1");
    // edges
    let ep = edge_params(&s, "u0").unwrap();
    assert_eq!((ep.dir, ep.fixed, ep.a, ep.b, ep.inward), ('u', 0.0, 0.0, 1.0, 1));
    assert_eq!(edge_uv(&s, "v1", 0.25).unwrap(), (0.25, 1.0));
    let c = edge_curve(&s, "u0").unwrap();
    assert!(close3(cc_m3d::nurbs_curve::point(&c, 0.5), [0.0, 0.5, 0.0], 1e-12), "u0 runs along v at x=0");
    assert_eq!(edge_params(&s, "x").err(), Some("nurbs.err.edge"));
}

#[test]
fn surface_closest_and_tessellate() {
    let cvs = vec![vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.0]], vec![[1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]];
    let s = clean_surface(1, 1, &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 1.0, 1.0], &cvs, None, MAX_CVS, MAX_DEG).unwrap();
    let (u, v, q, d) = closest_point(&s, [0.3, 0.4, 5.0], None);
    assert!((u - 0.3).abs() < 1e-6 && (v - 0.4).abs() < 1e-6, "closest uv ({u},{v})");
    assert!(close3(q, [0.3, 0.4, 0.0], 1e-6) && (d - 5.0).abs() < 1e-6);
    let (u2, v2, _, _) = closest_point(&s, [-1.0, -1.0, 0.0], None);
    assert!(u2.abs() < 1e-9 && v2.abs() < 1e-9, "outside the patch clamps to the corner");
    let t = tessellate(&s, 0.01, 64, true);
    assert_eq!((t.nu, t.nv), (2, 2), "a bilinear patch is two by two");
    assert_eq!(t.positions.len(), 4);
    assert_eq!(t.indices, vec![0, 2, 3, 0, 3, 1]);
    assert!(close3(t.normals[0], [0.0, 0.0, 1.0], 1e-12));
    assert_eq!(t.uvs[3], [1.0, 1.0]);
    assert!(t.k.as_ref().is_some_and(|k| k.iter().all(|x| x.abs() < 1e-12)), "zero K on a plane");
    assert!(t.h.as_ref().is_some_and(|h| h.iter().all(|x| x.abs() < 1e-12)), "zero H on a plane");
}

#[test]
fn surface_closest_at_a_pole() {
    // a cone: profile line (u,0,u) revolved about Z; the apex at u=0 is a pole where every v gives the same point
    use cc_m3d::nurbs_construct::revolve;
    let prof = cc_m3d::nurbs_curve::line([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]);
    let cone = revolve(&prof, [0.0; 3], [0.0, 0.0, 1.0], core::f64::consts::TAU).unwrap();
    let (u, v, q, d) = closest_point(&cone, [0.0, 0.0, 0.5], None);
    let want = (0.125_f64).sqrt();
    assert!((d - want).abs() < 1e-5, "axis point at z=0.5 is sqrt(0.125) from the cone: d={d} u={u} v={v} q={q:?}");
    assert!((q[0] * q[0] + q[1] * q[1]).sqrt() - 0.25 < 1e-5 && (q[2] - 0.25).abs() < 1e-5);
    // a point on the surface itself is found at distance 0
    let (_, _, _, d2) = closest_point(&cone, [0.5, 0.0, 0.5], None);
    assert!(d2 < 1e-9, "on-surface point d={d2}");
}
