//! cc-nurbs construct (0.8 SU.747b): compatible, extrude, ruled, revolve and planarPatch.

use cc_m3d::nurbs_construct::*;
use cc_m3d::nurbs_curve::{arc, arc_length, line, point as cpoint};
use cc_m3d::nurbs_surface::{area, point as spoint};

fn close3(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    (a[0] - b[0]).abs() <= tol && (a[1] - b[1]).abs() <= tol && (a[2] - b[2]).abs() <= tol
}

#[test]
fn construct_exact() {
    // extrude a unit line along Y: the unit square
    let l = line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let s = extrude(&l, [0.0, 1.0, 0.0]);
    assert_eq!((s.deg_u, s.deg_v), (1, 1));
    assert!(close3(spoint(&s, 0.5, 0.5), [0.5, 0.5, 0.0], 1e-12));
    assert!((area(&s) - 1.0).abs() < 1e-9, "unit square area");
    // ruled between a line and a shifted, taller line
    let b = line([0.0, 0.0, 1.0], [1.0, 0.0, 1.0]);
    let r = ruled(&l, &b).unwrap();
    assert!(close3(spoint(&r, 0.25, 0.5), [0.25, 0.0, 0.5], 1e-12));
    // compatible brings curves of different degree/knots to one knot vector, shape kept
    let q = cc_m3d::nurbs_curve::clean_curve(
        2,
        &[0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0],
        &[[0.0, 0.0, 0.0], [0.25, 0.5, 0.0], [0.5, 0.0, 0.0], [0.75, 0.5, 0.0], [1.0, 0.0, 0.0]],
        None,
        100000,
        15,
    )
    .unwrap();
    let cs = compatible(&[l.clone(), q.clone()]).unwrap();
    assert_eq!(cs[0].deg, 2);
    assert_eq!(cs[1].deg, 2);
    assert_eq!(cs[0].knots, cs[1].knots);
    assert!(close3(cpoint(&cs[0], 0.0), [0.0, 0.0, 0.0], 1e-12));
    assert!(close3(cpoint(&cs[0], 1.0), [1.0, 0.0, 0.0], 1e-12));
    // revolve a vertical profile at radius 1 about Z by a quarter turn: a quarter cylinder
    let prof = line([1.0, 0.0, 0.0], [1.0, 0.0, 1.0]);
    let rev = revolve(&prof, [0.0; 3], [0.0, 0.0, 1.0], core::f64::consts::FRAC_PI_2).unwrap();
    assert_eq!(rev.deg_u, 1);
    assert_eq!(rev.deg_v, 2);
    assert!(close3(spoint(&rev, 0.0, 0.0), [1.0, 0.0, 0.0], 1e-12));
    assert!(close3(spoint(&rev, 0.0, 1.0), [0.0, 1.0, 0.0], 1e-9));
    let mid = spoint(&rev, 0.5, 0.5);
    assert!(
        (mid[0] - core::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9
            && (mid[1] - core::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9
            && (mid[2] - 0.5).abs() < 1e-12,
        "quarter cylinder midpoint {mid:?}"
    );
    assert!((area(&rev) - core::f64::consts::FRAC_PI_2).abs() < 1e-3, "quarter cylinder area {}", area(&rev));
    assert_eq!(revolve(&line([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0; 3], [0.0, 0.0, 1.0], 1.0).err(), Some("nurbs.err.on_axis"));
    assert_eq!(revolve(&prof, [0.0; 3], [0.0; 3], 1.0).err(), Some("nurbs.err.axis"));
    // planarPatch of four corners
    let pp = planar_patch([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0], [0.0, 1.0, 0.0]);
    assert!(close3(spoint(&pp, 0.5, 0.5), [1.0, 0.5, 0.0], 1e-12));
    assert!((area(&pp) - 2.0).abs() < 1e-9);
    let _ = (arc_length(&l, None, None), arc([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0, 1.0));
}

#[test]
fn construct_loft() {
    // two parallel unit lines at z=0 and z=1, lofted with degree 1: the unit vertical square
    let a = line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let b = line([0.0, 0.0, 1.0], [1.0, 0.0, 1.0]);
    let l = loft(&[a.clone(), b.clone()], 1, None, "chord", None, None).unwrap();
    assert_eq!((l.surface.deg_u, l.surface.deg_v), (1, 1));
    assert!(close3(spoint(&l.surface, 0.5, 0.5), [0.5, 0.0, 0.5], 1e-12));
    assert!((area(&l.surface) - 1.0).abs() < 1e-9, "lofted square area {}", area(&l.surface));
    // three sections (a middle line pushed out in y) with degree 2: the surface passes the middle section at t=0.5
    let m = line([0.0, 1.0, 0.5], [1.0, 1.0, 0.5]);
    let l2 = loft(&[a, m, b], 2, None, "chord", None, None).unwrap();
    assert_eq!(l2.surface.deg_v, 2);
    let mid = spoint(&l2.surface, 0.5, 0.5);
    assert!((mid[0] - 0.5).abs() < 1e-9 && (mid[1] - 1.0).abs() < 1e-9 && (mid[2] - 0.5).abs() < 1e-9, "middle section at t=0.5: {mid:?}");
    assert_eq!(loft(&[line([0.0; 3], [1.0, 0.0, 0.0])], 1, None, "chord", None, None).err(), Some("nurbs.err.sections"));
    assert_eq!(
        loft(&[line([0.0; 3], [1.0, 0.0, 0.0]), line([0.0, 0.0, 1.0], [1.0, 0.0, 1.0])], 1, Some(&[0.5, 0.25]), "chord", None, None).err(),
        Some("nurbs.err.sections_order")
    );
}
