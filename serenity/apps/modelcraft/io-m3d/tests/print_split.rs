//! Print-split tests: the bed grid (split08.mjs, 0.8 SU.929) and slice 1/3 of the 0.16.0 module (connector specs and
//! sizes, the cut-section sampling grid, bed orientation). Expected values are from running
//! `modelcraft-v0.16.0/app/print-split.js` under Node (v26); the non-exported functions were read through a copy of
//! the module with them exported.

use cc_io_m3d::print_split::*;
use cc_io_m3d::print3d::Mesh;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9
}

fn close_all(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "lengths differ");
    for (i, (a, b)) in got.iter().zip(want).enumerate() {
        assert!(close(*a, *b), "index {i}: got {a}, want {b}");
    }
}

#[test]
fn bed_grid_cases() {
    let g = grid_for_bed([300.0, 300.0, 300.0], [220.0, 220.0, 250.0], 6.0, 32).unwrap();
    assert!(g.pieces == 8 && g.counts == [2, 2, 2], "300 cube on 220x220x250: 2x2x2");
    assert!(g.cell.iter().all(|c| close(*c, 150.0)), "cells of 150 mm");
    let one = grid_for_bed([300.0, 300.0, 300.0], [300.0, 300.0, 400.0], 6.0, 32).unwrap();
    assert!(one.pieces == 1, "on a 300x300x400 bed it fits whole");
    let rod = grid_for_bed([500.0, 50.0, 50.0], [220.0, 220.0, 250.0], 6.0, 32).unwrap();
    assert!(rod.pieces == 3 && rod.counts == [3, 1, 1], "a 500 mm rod: 3 pieces (250+6 over 250): {:?}", rod.counts);
    let flat = grid_for_bed([240.0, 100.0, 20.0], [220.0, 220.0, 250.0], 6.0, 32).unwrap();
    assert!(flat.pieces == 1 && flat.perm == [2, 0, 1], "a 240 mm plank fits turned on its end (perm 2,0,1): {:?}", flat.perm);
    assert!(grid_for_bed([300.0, 300.0, 300.0], [0.0, 220.0, 250.0], 6.0, 32).is_none(), "no bed size, no grid");
    let pl = grid_planes([0.0, 0.0, 0.0], [300.0, 300.0, 300.0], [2, 2, 2]);
    assert_eq!(pl.len(), 3);
    assert!(pl.iter().all(|p| close(p.d, 150.0)));
    let axes: Vec<usize> = pl.iter().map(|p| p.axis).collect();
    assert_eq!(axes, vec![0, 1, 2], "three planes at 150 mm, one per axis");
}

#[test]
fn connector_specs_and_sizes_match_reference() {
    let d = SplitOpts::default();
    assert_eq!(d.connector, Connector::Peg);
    assert_eq!(d.clearance, 0.2);
    assert_eq!(d.wall, 2.0);
    assert_eq!(d.per_face, 2);
    assert_eq!(CONNECTORS, ["peg", "key", "dovetail", "dowel", "magnet", "jigsaw", "teeth", "none"]);
    assert_eq!(Connector::parse("key"), Connector::Key);
    assert_eq!(Connector::parse("bogus"), Connector::None);
    assert_eq!(TeethShape::parse("saw"), TeethShape::Saw);
    assert_eq!(TeethShape::parse("square"), TeethShape::Square);
    assert_eq!(TeethDir::parse("2"), TeethDir::Axis(2));
    assert_eq!(TeethDir::parse("auto"), TeethDir::Auto);
    assert_eq!(TeethDir::parse("3"), TeethDir::Auto);

    let spec = |c: Connector| {
        let o = SplitOpts { connector: c, ..SplitOpts::default() };
        conn_spec(&o)
    };
    let peg = spec(Connector::Peg).unwrap();
    assert_eq!((peg.kind, peg.lateral, peg.depth_a, peg.depth_b), (Connector::Peg, 4.7, 0.0, 6.2));
    let key = spec(Connector::Key).unwrap();
    assert!(close(key.lateral, 5.735_533_905_932_738) && close(key.depth_b, 6.2) && key.depth_a == 0.0);
    let dove = spec(Connector::Dovetail).unwrap();
    assert!(close(dove.lateral, 6.271_796_769_724_491) && close(dove.w1, 8.143_593_539_448_982) && close(dove.depth_b, 4.2));
    let dowel = spec(Connector::Dowel).unwrap();
    assert!(close(dowel.lateral, 4.7) && close(dowel.depth_a, 10.2) && close(dowel.depth_b, 10.2));
    let magn = spec(Connector::Magnet).unwrap();
    assert!(close(magn.lateral, 5.2) && close(magn.depth_a, 3.2) && close(magn.depth_b, 3.2));
    let jig = spec(Connector::Jigsaw).unwrap();
    assert!(close(jig.lateral, 6.2) && close(jig.depth_b, 12.6) && close(jig.head, 8.0) && close(jig.neck, 4.4) && close(jig.len, 12.4));
    let teeth = spec(Connector::Teeth).unwrap();
    assert!(teeth.lateral == 0.0 && close(teeth.depth_a, 3.2) && close(teeth.depth_b, 3.2) && close(teeth.half, 3.0));
    assert!(spec(Connector::None).is_none());

    // custom options
    let o = SplitOpts { connector: Connector::Peg, peg_d: 8.0, peg_l: 10.0, clearance: 0.3, wall: 2.5, ..SplitOpts::default() };
    let p = conn_spec(&o).unwrap();
    assert!(close(p.lateral, 6.8) && close(p.depth_b, 10.3));
    let o = SplitOpts { connector: Connector::Key, key_w: 6.0, key_l: 8.0, ..SplitOpts::default() };
    let k = conn_spec(&o).unwrap();
    assert!(close(k.lateral, 6.442_640_687_119_286) && close(k.depth_b, 8.2));
    let o = SplitOpts { connector: Connector::Dovetail, dovetail_w: 8.0, dovetail_h: 5.0, dovetail_angle: 20.0, ..SplitOpts::default() };
    let dv = conn_spec(&o).unwrap();
    assert!(close(dv.lateral, 8.019_851_171_331_013) && close(dv.depth_b, 5.2) && close(dv.w1, 11.639_702_342_662_023));
    let o = SplitOpts { connector: Connector::Jigsaw, jigsaw_w: 10.0, jigsaw_neck: 4.0, jigsaw_l: 14.0, ..SplitOpts::default() };
    let j = conn_spec(&o).unwrap();
    assert!(close(j.lateral, 7.2) && close(j.depth_b, 14.2) && close(j.head, 10.0) && close(j.neck, 4.0) && close(j.len, 14.0));
    let o = SplitOpts { connector: Connector::Teeth, teeth_d: 8.0, clearance: 0.25, ..SplitOpts::default() };
    let t = conn_spec(&o).unwrap();
    assert!(t.lateral == 0.0 && close(t.depth_a, 4.25) && close(t.depth_b, 4.25) && close(t.half, 4.0));

    // teethSizes
    let ts = |o: SplitOpts, len: f64| teeth_sizes(&o, len);
    let t = ts(SplitOpts::default(), 60.0);
    assert_eq!(t.n, 6);
    assert!(close(t.pitch, 20.0) && close(t.w, 10.0) && close(t.depth, 6.0));
    let t = ts(SplitOpts { teeth_w: 8.0, ..SplitOpts::default() }, 60.0);
    assert_eq!(t.n, 7);
    assert!(close(t.pitch, 17.142_857_142_857_142) && close(t.w, 8.571_428_571_428_571));
    let t = ts(SplitOpts { teeth_n: 5.0, ..SplitOpts::default() }, 60.0);
    assert_eq!((t.n, t.pitch, t.w), (5, 24.0, 12.0));
    let t = ts(SplitOpts { teeth_n: 3.9, teeth_d: 4.0, ..SplitOpts::default() }, 60.0);
    assert_eq!((t.n, t.w, t.depth), (3, 20.0, 4.0));
    let t = ts(SplitOpts { teeth_w: 0.0, teeth_d: 0.0, ..SplitOpts::default() }, 10.0);
    assert_eq!((t.n, t.pitch, t.w, t.depth), (2, 10.0, 5.0, 6.0));
    let t = ts(SplitOpts { teeth_w: 20.0, ..SplitOpts::default() }, 15.0);
    assert_eq!((t.n, t.w), (2, 7.5));
    let t = ts(SplitOpts { teeth_n: 1.0, ..SplitOpts::default() }, 60.0);
    assert_eq!((t.n, t.pitch, t.w), (1, 120.0, 60.0));

    // jigsawSizes
    let js = |o: SplitOpts| jigsaw_sizes(&o);
    let j = js(SplitOpts::default());
    assert!(close(j.head, 8.0) && close(j.neck, 4.4) && close(j.len, 12.4));
    let j = js(SplitOpts { jigsaw_w: 10.0, ..SplitOpts::default() });
    assert!(close(j.head, 10.0) && close(j.neck, 5.5) && close(j.len, 15.5));
    let j = js(SplitOpts { jigsaw_w: 10.0, jigsaw_neck: 9.0, ..SplitOpts::default() });
    assert!(close(j.head, 10.0) && close(j.neck, 9.0) && close(j.len, 19.0));
    let j = js(SplitOpts { jigsaw_neck: 2.0, ..SplitOpts::default() });
    assert!(close(j.neck, 2.0) && close(j.len, 10.0));
    let j = js(SplitOpts { jigsaw_w: 6.0, jigsaw_l: 20.0, ..SplitOpts::default() });
    assert!(close(j.head, 6.0) && close(j.neck, 3.300_000_000_000_000_3) && close(j.len, 20.0));
    let j = js(SplitOpts { jigsaw_l: 4.0, ..SplitOpts::default() });
    assert!(close(j.len, 7.840_658_617_698_013));
}

#[test]
fn plane_basis_matches_reference() {
    let checks: [([f64; 3], [f64; 3], [f64; 3]); 6] = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        (
            [1.0, 2.0, 3.0],
            [0.428_571_428_571_428_6, 0.0, -0.142_857_142_857_142_85],
            [-0.285_714_285_714_285_7, -0.428_571_428_571_428_55, -0.857_142_857_142_857_1],
        ),
        (
            [0.3, -0.7, 0.2],
            [0.720_158_511_105_504_3, 0.308_639_361_902_359, 0.0],
            [-0.061_727_872_380_471_81, 0.144_031_702_221_100_87, 0.987_645_958_087_549],
        ),
    ];
    for (n, u, v) in checks {
        let b = plane_basis(n);
        close_all(&b.u, &u);
        close_all(&b.v, &v);
    }
}

fn box_tris(lo: [f64; 3], hi: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
    let (x0, y0, z0) = (lo[0], lo[1], lo[2]);
    let (x1, y1, z1) = (hi[0], hi[1], hi[2]);
    let v = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]];
    let f = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
    let mut tris = Vec::new();
    for [a, b, c, d] in f {
        tris.push([v[a], v[b], v[c]]);
        tris.push([v[a], v[c], v[d]]);
    }
    tris
}

#[test]
fn section_samples_match_reference() {
    let tris = box_tris([-40.0, -25.0, -15.0], [40.0, 25.0, 15.0]);
    let bb = bbox(&tris);
    assert_eq!(bb.lo, [-40.0, -25.0, -15.0]);
    assert_eq!(bb.hi, [40.0, 25.0, 15.0]);

    // plane x = 10: 80 x 50 x 30 box
    let n = [1.0, 0.0, 0.0];
    let b = plane_basis(n);
    let segs = section_segments(&tris, n, 10.0, &b);
    let want_segs: Vec<[[f64; 2]; 2]> = vec![
        [[25.0, -15.0], [6.25, -15.0]],
        [[6.25, -15.0], [-25.0, -15.0]],
        [[-25.0, 15.0], [6.25, 15.0]],
        [[6.25, 15.0], [25.0, 15.0]],
        [[-25.0, -15.0], [-25.0, 3.75]],
        [[-25.0, 3.75], [-25.0, 15.0]],
        [[25.0, -15.0], [25.0, -3.75]],
        [[25.0, -3.75], [25.0, 15.0]],
    ];
    assert_eq!(segs.len(), want_segs.len(), "eight segments around the 50 x 30 rectangle");
    for (a, w) in segs.iter().zip(&want_segs) {
        assert!(close(a[0][0], w[0][0]) && close(a[0][1], w[0][1]) && close(a[1][0], w[1][0]) && close(a[1][1], w[1][1]), "{a:?} != {w:?}");
    }
    let s = sample_section(&segs, 16.0).unwrap();
    assert_eq!((s.nu, s.nv), (16, 10), "16 x 10 grid");
    assert!(close(s.u0, -25.0) && close(s.v0, -15.0) && close(s.step, 3.125));
    assert!(s.inside.iter().all(|&x| x == 1), "every sample is inside the box section");
    let want_dist = [
        1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625, 1.5625,
        1.5625, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 4.6875, 1.5625,
        1.5625, 4.6875, 7.8125, 7.8125, 7.8125, 7.8125, 7.8125, 7.8125, 7.8125, 7.8125, 7.8125, 7.8125, 7.8125, 7.8125, 4.6875, 1.5625,
        1.5625, 4.6875, 7.8125, 10.9375, 10.9375, 10.9375, 10.9375, 10.9375, 10.9375, 10.9375, 10.9375, 10.9375, 10.9375, 7.8125, 4.6875,
        1.5625, 1.5625, 4.6875, 7.8125, 10.9375, 14.0625, 14.0625, 14.0625, 14.0625, 14.0625, 14.0625, 14.0625, 14.0625, 10.9375, 7.8125,
        4.6875, 1.5625, 1.5625, 4.6875, 7.8125, 10.9375, 12.8125, 12.8125, 12.8125, 12.8125, 12.8125, 12.8125, 12.8125, 12.8125, 10.9375,
        7.8125, 4.6875, 1.5625, 1.5625, 4.6875, 7.8125, 9.6875, 9.6875, 9.6875, 9.6875, 9.6875, 9.6875, 9.6875, 9.6875, 9.6875, 9.6875,
        7.8125, 4.6875, 1.5625, 1.5625, 4.6875, 6.5625, 6.5625, 6.5625, 6.5625, 6.5625, 6.5625, 6.5625, 6.5625, 6.5625, 6.5625, 6.5625,
        6.5625, 4.6875, 1.5625, 1.5625, 3.4375, 3.4375, 3.4375, 3.4375, 3.4375, 3.4375, 3.4375, 3.4375, 3.4375, 3.4375, 3.4375, 3.4375,
        3.4375, 3.4375, 1.5625, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125, 0.3125,
        0.3125, 0.3125, 0.3125,
    ];
    close_all(&s.dist, &want_dist);

    // coarser samples: minimum step 0.2 does not apply here; 8 samples over the 50 mm side -> step 6.25
    let segs = section_segments(&tris, n, 0.0, &b);
    assert_eq!(segs.len(), 8);
    let s = sample_section(&segs, 8.0).unwrap();
    assert_eq!((s.nu, s.nv), (8, 5));
    assert!(close(s.step, 6.25));
    assert!(s.inside.iter().all(|&x| x == 1));
    close_all(
        &s.dist,
        &[
            3.125, 3.125, 3.125, 3.125, 3.125, 3.125, 3.125, 3.125, 3.125, 9.375, 9.375, 9.375, 9.375, 9.375, 9.375, 3.125, 3.125, 9.375,
            14.375, 14.375, 14.375, 14.375, 9.375, 3.125, 3.125, 8.125, 8.125, 8.125, 8.125, 8.125, 8.125, 3.125, 1.875, 1.875, 1.875,
            1.875, 1.875, 1.875, 1.875, 1.875,
        ],
    );

    // no crossing and no segment
    let none = section_segments(&tris, n, 100.0, &b);
    assert!(none.is_empty());
    assert!(sample_section(&none, 8.0).is_none());

    // diagonal plane through the box
    let l = 2.0f64.sqrt();
    let nd = [1.0 / l, 1.0 / l, 0.0];
    let bd = plane_basis(nd);
    close_all(&bd.u, &[-1.0 / l, 1.0 / l, 0.0]);
    close_all(&bd.v, &[0.0, 0.0, 1.0]);
    let segs = section_segments(&tris, nd, 0.0, &bd);
    assert_eq!(segs.len(), 8, "the diagonal cut also meets the box in 8 segments");
    let s = sample_section(&segs, 12.0).unwrap();
    assert_eq!((s.nu, s.nv), (12, 6));
    assert!(close(s.u0, -35.355_339_059_327_37) && close(s.v0, -15.0) && close(s.step, 5.892_556_509_887_895));
    let want_inside: Vec<u8> = (0..72).map(|i| if i < 60 { 1 } else { 0 }).collect();
    assert_eq!(s.inside, want_inside, "the corner samples fall outside the diagonal section");
    let want_diag = [
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        2.946278254943948,
        8.838834764831843,
        8.838834764831843,
        8.838834764831843,
        8.838834764831843,
        8.838834764831843,
        8.838834764831843,
        8.838834764831843,
        8.838834764831843,
        8.838834764831843,
        8.838834764831837,
        2.946278254943948,
        2.946278254943948,
        8.838834764831844,
        14.731391274719739,
        14.731391274719739,
        14.731391274719739,
        14.731391274719739,
        14.731391274719739,
        14.731391274719739,
        14.731391274719739,
        14.731391274719734,
        8.838834764831837,
        2.946278254943948,
        2.946278254943948,
        8.838834764831844,
        9.376052215392367,
        9.376052215392367,
        9.376052215392367,
        9.376052215392367,
        9.376052215392367,
        9.376052215392367,
        9.376052215392367,
        9.376052215392367,
        8.838834764831837,
        2.946278254943948,
        2.946278254943948,
        3.4834957055044704,
        3.4834957055044704,
        3.4834957055044704,
        3.4834957055044704,
        3.4834957055044704,
        3.4834957055044704,
        3.4834957055044704,
        3.4834957055044704,
        3.4834957055044704,
        3.4834957055044704,
        2.946278254943948,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    close_all(&s.dist, &want_diag);
}

#[test]
fn bed_orientation_matches_reference() {
    assert_eq!(parity_of([0, 1, 2]), 1.0);
    assert_eq!(parity_of([0, 2, 1]), -1.0);
    assert_eq!(parity_of([1, 0, 2]), -1.0);
    assert_eq!(parity_of([1, 2, 0]), 1.0);
    assert_eq!(parity_of([2, 0, 1]), 1.0);
    assert_eq!(parity_of([2, 1, 0]), -1.0);
    assert_eq!(orient_perm([-120.0, -50.0, -10.0], [120.0, 50.0, 10.0], [220.0, 220.0, 250.0]), Some([2, 0, 1]));
    assert_eq!(orient_perm([0.0, 0.0, 0.0], [300.0, 300.0, 300.0], [220.0, 220.0, 250.0]), None);
    assert_eq!(orient_perm([0.0, 0.0, 0.0], [10.0, 240.0, 100.0], [220.0, 220.0, 250.0]), Some([0, 2, 1]));

    // a mesh straight from the box's triangles (the oracle's meshOf, no weld)
    let mesh_of = |tris: &[[[f64; 3]; 3]]| -> Mesh {
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        for (ti, t) in tris.iter().enumerate() {
            for (k, p) in t.iter().enumerate() {
                positions.extend_from_slice(p);
                indices.push((ti * 3 + k) as u32);
            }
        }
        Mesh { positions, indices, colors: None, degenerate: 0.0 }
    };
    let m = mesh_of(&box_tris([-40.0, -25.0, -15.0], [40.0, 25.0, 15.0]));
    // bed [40, 90, 60]: the 80 x 50 x 30 box only fits as perm [1,2,0] (odd -> z flipped)
    let o = orient_for_bed(&m, Some([40.0, 90.0, 60.0]));
    assert_eq!(o.perm, [1, 2, 0]);
    assert!(o.fits);
    let want = [
        0.0, 0.0, 0.0, 0.0, 0.0, 50.0, 0.0, 80.0, 50.0, 0.0, 0.0, 0.0, 0.0, 80.0, 50.0, 0.0, 80.0, 0.0, 30.0, 0.0, 0.0, 30.0, 80.0, 0.0,
        30.0, 80.0, 50.0, 30.0, 0.0, 0.0, 30.0, 80.0, 50.0, 30.0, 0.0, 50.0, 0.0, 0.0, 0.0, 0.0, 80.0, 0.0, 30.0, 80.0, 0.0, 0.0, 0.0, 0.0,
        30.0, 80.0, 0.0, 30.0, 0.0, 0.0, 0.0, 80.0, 0.0, 0.0, 80.0, 50.0, 30.0, 80.0, 50.0, 0.0, 80.0, 0.0, 30.0, 80.0, 50.0, 30.0, 80.0,
        0.0, 0.0, 80.0, 50.0, 0.0, 0.0, 50.0, 30.0, 0.0, 50.0, 0.0, 80.0, 50.0, 30.0, 0.0, 50.0, 30.0, 80.0, 50.0, 0.0, 0.0, 50.0, 0.0,
        0.0, 0.0, 30.0, 0.0, 0.0, 0.0, 0.0, 50.0, 30.0, 0.0, 0.0, 30.0, 0.0, 50.0,
    ];
    close_all(&o.mesh.positions, &want);
    assert_eq!(o.mesh.indices, m.indices);
    // bed [100, 100, 100]: unturned, still moved onto z = 0 and x, y >= 0
    let o = orient_for_bed(&m, Some([100.0, 100.0, 100.0]));
    assert_eq!(o.perm, [0, 1, 2]);
    assert!(o.fits);
    assert!(o.mesh.positions.iter().cloned().fold(f64::INFINITY, f64::min) == 0.0);
    assert!(close(o.mesh.positions[0], 0.0) && close(o.mesh.positions[1], 0.0) && close(o.mesh.positions[2], 0.0));
    // no bed: unturned and fitted to the origin
    let off = mesh_of(&box_tris([10.0, 20.0, 30.0], [50.0, 70.0, 60.0]));
    let o = orient_for_bed(&off, None);
    assert_eq!(o.perm, [0, 1, 2]);
    assert!(o.fits);
    let want_off = [
        0.0, 0.0, 0.0, 0.0, 50.0, 0.0, 40.0, 50.0, 0.0, 0.0, 0.0, 0.0, 40.0, 50.0, 0.0, 40.0, 0.0, 0.0, 0.0, 0.0, 30.0, 40.0, 0.0, 30.0,
        40.0, 50.0, 30.0, 0.0, 0.0, 30.0, 40.0, 50.0, 30.0, 0.0, 50.0, 30.0, 0.0, 0.0, 0.0, 40.0, 0.0, 0.0, 40.0, 0.0, 30.0, 0.0, 0.0, 0.0,
        40.0, 0.0, 30.0, 0.0, 0.0, 30.0, 40.0, 0.0, 0.0, 40.0, 50.0, 0.0, 40.0, 50.0, 30.0, 40.0, 0.0, 0.0, 40.0, 50.0, 30.0, 40.0, 0.0,
        30.0, 40.0, 50.0, 0.0, 0.0, 50.0, 0.0, 0.0, 50.0, 30.0, 40.0, 50.0, 0.0, 0.0, 50.0, 30.0, 40.0, 50.0, 30.0, 0.0, 50.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 30.0, 0.0, 50.0, 0.0, 0.0, 0.0, 30.0, 0.0, 50.0, 30.0,
    ];
    close_all(&o.mesh.positions, &want_off);
    // too small a bed: not fitted, still unturned and moved to the origin
    let o = orient_for_bed(&m, Some([10.0, 10.0, 10.0]));
    assert_eq!(o.perm, [0, 1, 2]);
    assert!(!o.fits);
    assert_eq!(o.mesh.positions.iter().cloned().fold(f64::INFINITY, f64::min), 0.0);
}
