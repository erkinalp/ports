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

#[test]
fn construct_sweeps() {
    // sweep1: a vertical unit profile (z 0..1) along the unit X rail -> unit square in x/z
    let prof = line([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let rail = line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let (s, dev) = sweep1(&prof, &rail, 0.001, "rmf", None, None, None, 64).unwrap();
    assert!(dev < 1e-9, "sweep1 deviation {dev}");
    let mid = spoint(&s, 0.5, 0.5);
    assert!(close3(mid, [0.5, 0.0, 0.5], 1e-6), "sweep1 midpoint {mid:?}");
    assert!((area(&s) - 1.0).abs() < 1e-4, "sweep1 area {}", area(&s));
    // sweep2: two parallel X rails 1 apart, profile across them -> unit square
    let rail1 = line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let rail2 = line([0.0, 1.0, 0.0], [1.0, 1.0, 0.0]);
    let prof2 = line([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let (s2, dev2) = sweep2(&prof2, &rail1, &rail2, 0.001, false, 64).unwrap();
    assert!(dev2 < 1e-9, "sweep2 deviation {dev2}");
    let m2 = spoint(&s2, 0.5, 0.5);
    assert!(close3(m2, [0.5, 0.5, 0.0], 1e-6), "sweep2 midpoint {m2:?}");
    assert!((area(&s2) - 1.0).abs() < 1e-4, "sweep2 area {}", area(&s2));
    // a profile off the rails is refused
    let prof3 = line([0.0, 0.0, 1.0], [0.0, 1.0, 1.0]);
    assert_eq!(sweep2(&prof3, &rail1, &rail2, 0.001, false, 64).err(), Some("nurbs.err.profile_off_rails"));
}

#[test]
fn construct_coons() {
    let bottom = line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let top = line([0.0, 1.0, 0.0], [1.0, 1.0, 0.0]);
    let left = line([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let right = line([1.0, 0.0, 0.0], [1.0, 1.0, 0.0]);
    let r = coons(&bottom, &top, &left, &right, 1e-6).unwrap();
    assert_eq!((r.surface.deg_u, r.surface.deg_v), (1, 1));
    assert!(r.corner_gap < 1e-12, "the corners meet");
    assert!(close3(spoint(&r.surface, 0.5, 0.5), [0.5, 0.5, 0.0], 1e-12));
    assert!((area(&r.surface) - 1.0).abs() < 1e-9, "unit square Coons patch area {}", area(&r.surface));
    // one boundary off its corner is refused
    let bad = line([0.5, 0.0, 0.0], [1.0, 1.0, 0.0]);
    assert_eq!(coons(&bottom, &top, &bad, &right, 1e-6).err(), Some("nurbs.err.corners"));
    // a polynomial curve comes back as itself
    let (p, d) = polynomial(&bottom, 1e-9).unwrap();
    assert_eq!(d, 0.0);
    assert_eq!(p.deg, 1);
}

#[test]
fn construct_offset_and_rebuild() {
    let sq = planar_patch([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]);
    // offset along the +Z normal by 1: the square moves to z = 1
    let (o, dev) = offset(&sq, 1.0, 1e-9, 60).unwrap();
    assert!(dev < 1e-7, "offset deviation {dev}");
    let p = spoint(&o, 0.5, 0.5);
    assert!(close3(p, [0.5, 0.5, 1.0], 1e-6), "offset midpoint {p:?}");
    assert!((area(&o) - 1.0).abs() < 1e-4, "offset area {}", area(&o));
    let (o0, _) = offset(&sq, 0.0, 1e-9, 60).unwrap();
    assert!(close3(spoint(&o0, 0.25, 0.75), [0.25, 0.75, 0.0], 1e-6));
    // rebuild the square with 2x2 degree-1 controls: exact
    let (r, rdev) = rebuild_surface(&sq, 2, 2, 1, 1).unwrap();
    assert_eq!((r.deg_u, r.deg_v, r.cvs.len(), r.cvs[0].len()), (1, 1, 2, 2));
    assert!(rdev < 1e-9, "rebuild deviation {rdev}");
    assert!(close3(spoint(&r, 0.3, 0.6), [0.3, 0.6, 0.0], 1e-9));
    assert!((area(&r) - 1.0).abs() < 1e-9);
}

#[test]
fn construct_network() {
    // two horizontal profiles (y=0, y=1) and two vertical guides (x=0, x=1): the unit square
    let p1 = line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let p2 = line([0.0, 1.0, 0.0], [1.0, 1.0, 0.0]);
    let g1 = line([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let g2 = line([1.0, 0.0, 0.0], [1.0, 1.0, 0.0]);
    let n = network(&[p1.clone(), p2.clone()], &[g1.clone(), g2.clone()], 1e-6, None).unwrap();
    assert_eq!((n.profiles, n.guides), (2, 2));
    assert!(n.gap < 1e-12 && n.deviation < 1e-5, "network deviation {} gap {}", n.deviation, n.gap);
    assert!(close3(spoint(&n.surface, 0.5, 0.5), [0.5, 0.5, 0.0], 1e-6), "network midpoint {:?}", spoint(&n.surface, 0.5, 0.5));
    assert!((area(&n.surface) - 1.0).abs() < 1e-4, "network area {}", area(&n.surface));
    // too few curves / a gap between guide and profile are refused
    assert_eq!(network(&[p1.clone()], &[g1.clone(), g2.clone()], 1e-6, None).err(), Some("nurbs.err.network_size"));
    let off = line([0.0, 0.2, 0.0], [0.0, 1.0, 0.0]);
    assert_eq!(network(&[p1, p2], &[off, g2], 1e-6, None).err(), Some("nurbs.err.network_gap"));
}

#[test]
fn construct_extend() {
    let sq = planar_patch([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]);
    // extend past the u1 edge by 1: a 2 x 1 rectangle
    let (e, len, joint) = extend(&sq, "u1", 1.0).unwrap();
    assert!((len - 1.0).abs() < 1e-9, "extended length {len}");
    assert!(joint > 0.0 && joint < 1.0, "joint at {joint}");
    assert!(close3(spoint(&e, 0.0, 0.5), [0.0, 0.5, 0.0], 1e-9));
    assert!(close3(spoint(&e, 1.0, 0.5), [2.0, 0.5, 0.0], 1e-6), "new far end {:?}", spoint(&e, 1.0, 0.5));
    assert!((area(&e) - 2.0).abs() < 1e-4, "extended area {}", area(&e));
    // extend past the u0 edge (flip) by 1: x from -1 to 1
    let (e2, len2, _) = extend(&sq, "u0", 1.0).unwrap();
    assert!((len2 - 1.0).abs() < 1e-9);
    assert!(close3(spoint(&e2, 0.0, 0.5), [-1.0, 0.5, 0.0], 1e-6), "flipped far end {:?}", spoint(&e2, 0.0, 0.5));
    assert!((area(&e2) - 2.0).abs() < 1e-4);
    // extend along v by 1: 1 x 2
    let (e3, len3, _) = extend(&sq, "v1", 1.0).unwrap();
    assert!((len3 - 1.0).abs() < 1e-9);
    assert!(close3(spoint(&e3, 0.5, 1.0), [0.5, 2.0, 0.0], 1e-6), "v extension end {:?}", spoint(&e3, 0.5, 1.0));
    assert!((area(&e3) - 2.0).abs() < 1e-4);
    // refused inputs
    assert_eq!(extend(&sq, "u1", 0.0).err(), Some("nurbs.err.length"));
    assert_eq!(extend(&sq, "x", 1.0).err(), Some("nurbs.err.edge"));
}
