//! The jointSolids part of `wood-joint.mjs` (0.13 MW.106): tenon, housing, through, gap, too-big/too-long/bad,
//! split, turned and far, with the manifold kernel.

use cc_io_m3d::gridbin_bool::ManifoldBool;
use cc_io_m3d::woodjoint_solid::{JointOpts, joint_solids};
use cc_m3d::woodjoint::SeatOps;
use cc_m3d::woodjoint::{SeatOpts, find_seat};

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
fn rail() -> Vec<Tri> {
    box_tris([-0.3, -0.02, 0.1], [0.0, 0.02, 0.19], 0.0, [0.0; 3])
}
fn leg() -> Vec<Tri> {
    box_tris([0.0, -0.045, 0.0], [0.09, 0.045, 0.7], 0.0, [0.0; 3])
}
fn vol(tris: &[Tri]) -> f64 {
    let mut v = 0.0;
    for [a, b, c] in tris {
        v += (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
    }
    v
}
fn closed(tris: &[Tri]) -> bool {
    use std::collections::HashMap;
    let key = |p: [f64; 3]| format!("{:.6},{:.6},{:.6}", p[0], p[1], p[2]);
    let mut e: HashMap<(String, String), i32> = HashMap::new();
    for [a, b, c] in tris {
        for (p, q) in [(a, b), (b, c), (c, a)] {
            *e.entry((key(*p), key(*q))).or_insert(0) += 1;
        }
    }
    e.iter().all(|((p, q), n)| *n == 1 && e.get(&(q.clone(), p.clone())).copied() == Some(1))
}
fn seat_of(a: &[Tri], b: &[Tri]) -> cc_m3d::woodjoint::Seat {
    let mut mb = ManifoldBool;
    find_seat(a, b, &SeatOpts::default(), Some(&mut mb)).unwrap()
}

#[test]
fn wood_joint_solids_tenon_and_housing() {
    let rv = 0.3 * 0.04 * 0.09;
    let lv = 0.09 * 0.09 * 0.7;
    let r = rail();
    let l = leg();
    let s = seat_of(&r, &l);
    let o = JointOpts { kind: "tenon".into(), shoulders: [0.01; 4], length: Some(0.03), ..JointOpts::default() };
    let j = joint_solids(&r, &l, &s, &o).unwrap();
    let t = 0.02 * 0.07 * 0.03;
    assert!((vol(&j.a) - (rv + t)).abs() <= 1e-9 && (j.stats.added - t).abs() <= 1e-9, "tenon: rail grows by 20 x 70 x 30");
    assert!((vol(&j.b) - (lv - t)).abs() <= 1e-9 && (j.stats.removed - t).abs() <= 1e-9, "tenon: leg falls by the same");
    assert!(closed(&j.a) && closed(&j.b) && vol(&j.a) > 0.0 && vol(&j.b) > 0.0, "tenon: both results closed and positive");
    assert!((j.stats.tongue_width - 0.02).abs() <= 1e-9 || (j.stats.tongue_height - 0.02).abs() <= 1e-9);
    assert!((j.stats.length - 0.03).abs() <= 1e-9 && (j.stats.pocket_depth - 0.03).abs() <= 1e-9 && (j.stats.through - 0.09).abs() <= 1e-6);

    let og = JointOpts { kind: "tenon".into(), shoulders: [0.01; 4], length: Some(0.03), gap: 0.0002, ..JointOpts::default() };
    let jg = joint_solids(&r, &l, &s, &og).unwrap();
    assert!(
        (vol(&jg.b) - (lv - 0.0204 * 0.0704 * 0.03)).abs() <= 1e-9 && (vol(&jg.a) - (rv + t)).abs() <= 1e-9,
        "gap 0.2: leg falls by 20.4 x 70.4 x 30"
    );
    assert!(closed(&jg.a) && closed(&jg.b));

    let ob = JointOpts { kind: "tenon".into(), shoulders: [0.01; 4], length: Some(0.03), bottom_gap: 0.002, ..JointOpts::default() };
    let jb = joint_solids(&r, &l, &s, &ob).unwrap();
    assert!((vol(&jb.b) - (lv - 0.02 * 0.07 * 0.032)).abs() <= 1e-9 && (jb.stats.pocket_depth - 0.032).abs() <= 1e-9);

    let ot = JointOpts { kind: "tenon".into(), shoulders: [0.01; 4], through: true, ..JointOpts::default() };
    let jt = joint_solids(&r, &l, &s, &ot).unwrap();
    assert!(
        (vol(&jt.a) - (rv + 0.02 * 0.07 * 0.09)).abs() <= 1e-9
            && (vol(&jt.b) - (lv - 0.02 * 0.07 * 0.09)).abs() <= 1e-9
            && closed(&jt.a)
            && closed(&jt.b),
        "through: tenon 90 long, flush"
    );
    let maxx = jt.a.iter().flatten().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    assert!(maxx > 0.0899 && maxx < 0.0901, "through: the tenon tip is on the far face");

    assert!(joint_solids(&r, &l, &s, &JointOpts { shoulders: [0.02; 4], length: Some(0.03), ..JointOpts::default() }).is_err());
    assert!(joint_solids(&r, &l, &s, &JointOpts { shoulders: [0.01; 4], length: Some(0.095), ..JointOpts::default() }).is_err());
    assert!(joint_solids(&r, &l, &s, &JointOpts { shoulders: [0.01; 4], length: Some(-1.0), ..JointOpts::default() }).is_err());

    // turned 30 degrees and far away: the same volumes
    let rot = core::f64::consts::PI / 6.0;
    let at = [1234.5, -987.25, 40.0];
    let ra = box_tris([-0.3, -0.02, 0.1], [0.0, 0.02, 0.19], rot, at);
    let lg = box_tris([0.0, -0.045, 0.0], [0.09, 0.045, 0.7], rot, at);
    let st = seat_of(&ra, &lg);
    let jr = joint_solids(&ra, &lg, &st, &o).unwrap();
    assert!(
        (vol(&jr.a) - (rv + t)).abs() <= 1e-6 && (vol(&jr.b) - (lv - t)).abs() <= 1e-6 && closed(&jr.a) && closed(&jr.b),
        "turned and far: the same volumes"
    );

    // a shelf into a side: housing 6 deep
    let side = box_tris([0.0, 0.0, 0.0], [0.018, 0.3, 0.7], 0.0, [0.0; 3]);
    let shelf = box_tris([0.018, 0.02, 0.3], [0.318, 0.28, 0.318], 0.0, [0.0; 3]);
    let shs = seat_of(&shelf, &side);
    let hv = 0.018 * 0.26 * 0.006;
    let sv = 0.018 * 0.3 * 0.7;
    let jh = joint_solids(&shelf, &side, &shs, &JointOpts { kind: "housing".into(), length: Some(0.006), ..JointOpts::default() }).unwrap();
    assert!(
        (vol(&jh.a) - (0.3 * 0.26 * 0.018 + hv)).abs() <= 1e-9 && (vol(&jh.b) - (sv - hv)).abs() <= 1e-9 && closed(&jh.a) && closed(&jh.b),
        "housing 6 deep: shelf 6 longer, side loses the groove"
    );
    let not_edge = joint_solids(&shelf, &side, &shs, &JointOpts { kind: "rebate".into(), length: Some(0.006), ..JointOpts::default() });
    assert_eq!(not_edge.unwrap_err(), "not-edge", "rebate in the middle of the side");

    // splits: a through slot across the whole width of a thin board
    let strip = box_tris([0.0, -0.1, 0.0], [0.01, 0.1, 0.1], 0.0, [0.0; 3]);
    let pegs = box_tris([-0.2, -0.1, 0.03], [0.0, 0.1, 0.07], 0.0, [0.0; 3]);
    let sts = seat_of(&pegs, &strip);
    let sp = joint_solids(&pegs, &strip, &sts, &JointOpts { through: true, ..JointOpts::default() });
    assert_eq!(sp.unwrap_err(), "splits", "a through slot across the whole board");
    let _ = SeatOps::overlap_volume(&mut ManifoldBool, &r, &l);
}
