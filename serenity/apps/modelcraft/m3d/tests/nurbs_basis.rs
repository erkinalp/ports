//! cc-nurbs basis (0.8 SU.747b) — the B-spline basis and knot vector checks (Piegl & Tiller A2.1–A2.3).

use cc_m3d::nurbs_basis::*;

#[test]
fn basis_and_knots() {
    let knots = clamped_uniform(5, 2, 0.0, 1.0);
    assert_eq!(knots, vec![0.0, 0.0, 0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0, 1.0, 1.0]);
    let (n, p) = (4usize, 2usize);
    assert_eq!(find_span(n, p, 0.0, &knots), 2);
    assert_eq!(find_span(n, p, 1.0, &knots), 4);
    // partition of unity and non-negative partition over the domain
    for u in [0.0, 0.1, 0.3333333, 0.5, 0.9, 1.0] {
        let i = find_span(n, p, u, &knots);
        let b = basis_funs(i, u, p, &knots);
        let sum: f64 = b.iter().sum();
        assert!((sum - 1.0).abs() < 1e-12, "basis sums to 1 at {u}");
        assert!(b.iter().all(|x| *x >= -1e-12), "non-negative basis at {u}");
    }
    // derivatives: first derivative sums to zero; a degree-1 basis step is flat
    let i = find_span(n, p, 0.5, &knots);
    let d = ders_basis_funs(i, 0.5, p, 2, &knots);
    let s0: f64 = d[0].iter().sum();
    assert!((s0 - 1.0).abs() < 1e-9, "the basis sums to 1");
    for k in 1..=2 {
        let s: f64 = d[k].iter().sum();
        assert!(s.abs() < 1e-9, "derivative {k} sums to 0");
    }
    assert_eq!(multiplicity(&knots, 0.0, KTOL), 3);
    let dk = distinct_knots(&knots, KTOL);
    assert_eq!(dk, vec![(0.0, 3), (1.0 / 3.0, 1), (2.0 / 3.0, 1), (1.0, 3)]);
    let gv = greville(&knots, p, 5);
    for (a, b) in gv.iter().zip([0.0, 1.0 / 6.0, 0.5, 5.0 / 6.0, 1.0]) {
        assert!((a - b).abs() < 1e-12, "greville {gv:?}");
    }
    assert_eq!(knot_problem(&knots, p, 5), None);
    assert_eq!(knot_problem(&knots[..7], p, 5), Some("nurbs.err.knots_count"));
    let mut bad = knots.clone();
    bad[3] = 0.5;
    bad[4] = 0.25;
    assert_eq!(knot_problem(&bad, p, 5), Some("nurbs.err.knots_order"));
    let mut unclamped = knots.clone();
    unclamped[2] = 0.01;
    assert_eq!(knot_problem(&unclamped, p, 5), Some("nurbs.err.knots_clamp"));
    assert_eq!(binomial(5, 2), 10.0);
    assert_eq!(binomial(5, -1), 0.0);
    assert_eq!(binomial(3, 4), 0.0);
}
