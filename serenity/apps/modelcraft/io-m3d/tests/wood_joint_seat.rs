//! Ported from the findSeat part of `wood-joint.mjs` (0.13 MW.106 wood-joint.js). jointSolids is not ported yet.

use cc_io_m3d::gridbin_bool::ManifoldBool;
use cc_m3d::woodjoint::*;

type Tri = [[f64; 3]; 3];
fn box_tris(lo: [f64; 3], hi: [f64; 3], rot: f64, at: [f64; 3]) -> Vec<Tri> {
    let (c, s) = (rot.cos(), rot.sin());
    let p = |x: f64, y: f64, z: f64| -> [f64; 3] { [x * c - y * s + at[0], x * s + y * c + at[1], z + at[2]] };
    let (x0, y0, z0) = (lo[0], lo[1], lo[2]);
    let (x1, y1, z1) = (hi[0], hi[1], hi[2]);
    let v = [p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0), p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)];
    let q = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| -> [Tri; 2] { [[a, b, c], [a, c, d]] };
    let mut out = Vec::new();
    out.extend(q(v[0], v[3], v[2], v[1]));
    out.extend(q(v[4], v[5], v[6], v[7]));
    out.extend(q(v[0], v[1], v[5], v[4]));
    out.extend(q(v[2], v[3], v[7], v[6]));
    out.extend(q(v[1], v[2], v[6], v[5]));
    out.extend(q(v[3], v[0], v[4], v[7]));
    out
}
fn rail(ext_at: Option<[f64; 3]>) -> Vec<Tri> {
    let at = ext_at.unwrap_or([0.0; 3]);
    box_tris([-0.3, -0.02, 0.1], [0.0, 0.02, 0.19], 0.0, at)
}
fn leg() -> Vec<Tri> {
    box_tris([0.0, -0.045, 0.0], [0.09, 0.045, 0.7], 0.0, [0.0, 0.0, 0.0])
}
fn seat(a: &[Tri], b: &[Tri], swap: bool) -> Result<Seat, &'static str> {
    let mut mb = ManifoldBool;
    find_seat(a, b, &SeatOpts { swap, eps: None }, Some(&mut mb))
}

#[test]
fn wood_joint_seat_known_answers() {
    let r = rail(None);
    let l = leg();
    let s = seat(&r, &l, false).unwrap();
    assert!(s.tongue == 'a');
    assert!((s.area - 0.04 * 0.09).abs() <= 1e-9 && s.rect.is_some(), "seat: the 40 x 90 end, a rectangle");
    assert!(s.plane.n[0] > 0.999, "n points from the rail into the leg");
    assert!(s.plane.v[2] > 0.999, "v is up");
    assert!(seat(&r, &l, true).unwrap_err() == "no-swap", "swap when only one board can be the tongue");

    let e1 = box_tris([-0.2, 0.0, 0.0], [0.0, 0.05, 0.05], 0.0, [0.0; 3]);
    let e2 = box_tris([0.0, 0.0, 0.0], [0.2, 0.05, 0.05], 0.0, [0.0; 3]);
    let s1 = seat(&e1, &e2, false).unwrap();
    let s2 = seat(&e1, &e2, true).unwrap();
    assert!(s1.tongue != s2.tongue && s1.ambiguous, "equal boards: tie said, swap takes the other");

    let side = box_tris([0.0, 0.0, 0.0], [0.018, 0.3, 0.7], 0.0, [0.0; 3]);
    let shelf = box_tris([0.018, 0.02, 0.3], [0.318, 0.28, 0.318], 0.0, [0.0; 3]);
    let ss = seat(&shelf, &side, false).unwrap();
    assert!(ss.tongue == 'a', "shelf on a side: the shelf is the tongue");

    assert_eq!(seat(&rail(Some([-0.001, 0.0, 0.0])), &l, false).unwrap_err(), "apart", "boards 1 mm apart");
    assert_eq!(seat(&rail(Some([0.005, 0.0, 0.0])), &l, false).unwrap_err(), "overlap", "boards overlapping");
    let mut holed = l.clone();
    holed.drain(0..2);
    assert_eq!(seat(&r, &holed, false).unwrap_err(), "open", "a board that is not closed");

    let rot = core::f64::consts::PI / 6.0;
    let at = [1234.5, -987.25, 40.0];
    let ra = box_tris([-0.3, -0.02, 0.1], [0.0, 0.02, 0.19], rot, at);
    let lg = box_tris([0.0, -0.045, 0.0], [0.09, 0.045, 0.7], rot, at);
    let t = seat(&ra, &lg, false).unwrap();
    assert!(t.rect.is_some(), "turned 30 degrees and far from the origin: seat found, a rectangle");
}
