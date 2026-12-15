//! cc-nurbs vec/analysis (0.8 SU.747b): the vector helpers, solve, the zebra stripe phase and ranges.

use cc_m3d::nurbs_analysis::{ranges, zebra, zebra_value};
use cc_m3d::nurbs_vec::*;

#[test]
fn vec_helpers() {
    let a = [1.0, 2.0, 3.0];
    let b = [4.0, 5.0, 6.0];
    assert_eq!(add(&a, &b), vec![5.0, 7.0, 9.0]);
    assert_eq!(sub(&b, &a), vec![3.0, 3.0, 3.0]);
    assert_eq!(mul(&a, 2.0), vec![2.0, 4.0, 6.0]);
    assert_eq!(dot(&a, &b), 32.0);
    assert!((len(&a) - 14.0_f64.sqrt()).abs() < 1e-12);
    assert_eq!(cross(a, b), [-3.0, 6.0, -3.0]);
    assert_eq!(lerp(&a, &b, 0.5), vec![2.5, 3.5, 4.5]);
    assert_eq!(comb(&a, 2.0, &b, 1.0), vec![6.0, 9.0, 12.0]);
    // a tiny angle stays accurate through atan2(|a×b|, a·b)
    let e = 1e-9_f64;
    let ang = angle(&[1.0, 0.0, 0.0], &[1.0, e, 0.0]);
    assert!((ang - e).abs() < 1e-15, "small angle {ang}");
    assert_eq!(angle(&[0.0; 3], &b), 0.0);
    let p = perp([0.0, 0.0, 1.0]);
    assert!(dot(&p, &[0.0, 0.0, 1.0]).abs() < 1e-12 && (len(&p) - 1.0).abs() < 1e-12);
    let m = [2.0, 0.0, 0.0, 1.0, 0.0, 2.0, 0.0, 2.0, 0.0, 0.0, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0];
    assert_eq!(xform(&m, [1.0, 1.0, 1.0], 1.0), [3.0, 4.0, 5.0]);
    assert_eq!(xform(&m, [1.0, 1.0, 1.0], 0.0), [2.0, 2.0, 2.0]);
    // solve A x = B
    let a_mat = vec![vec![2.0, 1.0], vec![1.0, 3.0]];
    let b_vec = vec![vec![5.0], vec![10.0]];
    let x = solve(&a_mat, &b_vec).unwrap();
    assert!((x[0][0] - 1.0).abs() < 1e-12 && (x[1][0] - 3.0).abs() < 1e-12, "{x:?}");
    assert!(solve(&[vec![1.0, 1.0], vec![2.0, 2.0]], &b_vec).is_none(), "singular");
    // zebra phase is in [0,1) and the band choice follows half
    let n = [0.0, 0.0, 1.0];
    let view = [0.0, 0.0, 1.0];
    let ph = zebra_value(n, view, [0.0, 0.0, 1.0], 12.0);
    assert!((0.0..1.0).contains(&ph), "phase {ph}");
    assert_eq!(zebra(n, view, [0.0, 0.0, 1.0], 12.0), if ph < 0.5 { 0 } else { 1 });
    assert_eq!(ranges(&[3.0, f64::NAN, -1.0, 2.0]), (-1.0, 3.0));
    assert_eq!(ranges(&[f64::NAN]), (0.0, 0.0));
}
