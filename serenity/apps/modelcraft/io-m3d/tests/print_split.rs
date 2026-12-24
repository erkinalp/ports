//! Print-split tests: the bed grid (split08.mjs, 0.8 SU.929) and slice 1/3 of the 0.16.0 module (connector specs and
//! sizes, the cut-section sampling grid, bed orientation). Expected values are from running
//! `modelcraft-v0.16.0/app/print-split.js` under Node (v26); the non-exported functions were read through a copy of
//! the module with them exported.

#![allow(clippy::type_complexity)]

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

// ---- slice 2/3 oracle: expected values from running modelcraft-v0.16.0/app/print-split.js and print-geom.js under
// Node (v26) with the manifold-3d 3.5.4 wasm; the non-exported functions were read through a copy of the module with
// them exported.

fn close_rel(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-4 + 1e-6 * b.abs()
}

fn close_all_t(got: &[f64], want: &[f64], tol: f64) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() <= tol)
}

#[test]
fn print_geom_matches_reference() {
    use cc_io_m3d::print_geom::*;
    use cc_io_m3d::print3d::{Tri, mesh_from_triangles, weld};
    fn oracle_box_tris(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) -> Vec<Tri> {
        let p = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]];
        let f = [
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        f.iter().map(|&[a, b, c]| Tri { p: [p[a], p[b], p[c]], color: None }).collect()
    }
    let mut tris = oracle_box_tris(-5.0, 5.0, -4.0, 4.0, -3.0, 3.0);
    tris.extend(oracle_box_tris(6.0, 9.0, 1.0, 3.0, 0.0, 2.0));
    let mesh = weld(&mesh_from_triangles(&tris), 1e-4);
    let t = tri_mesh(&mesh);
    assert_eq!(t.nt, 24);
    assert!(close_all_t(&t.size, &[14.0, 8.0, 6.0], 1e-12));
    assert!(close_all_t(&t.lo, &[-5.0, -4.0, -3.0], 1e-12));
    assert!(close_all_t(&t.hi, &[9.0, 4.0, 3.0], 1e-12));
    let rays: [([f64; 3], [f64; 3], f64, f64, i64, f64, i64, bool); 9] = [
        ([-10.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.0, 1000000000.0, -1, 5.0, 10, false),
        ([-10.0, 0.5, 0.5], [1.0, 0.01, 0.0], 0.0, 1000000000.0, -1, 5.0, 11, false),
        ([10.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 0.0, 1000000000.0, -1, 5.0, 7, false),
        ([0.0, 0.0, 0.0], [0.3613, 0.4817, 0.7983], 0.0, 1000000000.0, -1, 3.7579857196542648, 3, true),
        ([-10.0, -3.0, -2.0], [0.6, 0.3, 0.25], 0.0, 1000000000.0, -1, 8.333333333333334, 10, false),
        ([-10.0, -3.0, -2.0], [0.6, 0.3, 0.25], 0.0, 6.0, -1, -1.0, -1, false),
        ([-10.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.0, 1000000000.0, 0, 5.0, 10, false),
        ([20.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 0.0, 1000000000.0, -1, 15.0, 7, false),
        ([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.0, 1000000000.0, -1, 3.0, 2, true),
    ];
    for (o, d, tmin, tmax, skip, want, want_tri, want_back) in rays {
        let mut hit = RayHit { tri: -1, back: false };
        let got = ray_nearest(&t, o, d, tmin, tmax, if skip < 0 { None } else { Some(skip as usize) }, Some(&mut hit));
        assert!(close(got, want), "ray {o:?} {d:?}: got {got}, want {want}");
        assert_eq!(hit.tri as i64, want_tri, "ray tri {o:?} {d:?}");
        assert_eq!(hit.back, want_back, "ray back {o:?} {d:?}");
    }
    let nearest: [([f64; 3], f64, f64); 7] = [
        ([-10.0, 0.0, 0.0], 20.0, 5.0),
        ([-6.0, 0.0, 0.0], 20.0, 1.0),
        ([-4.0, 0.0, 0.0], 1.0, 1.0),
        ([-4.5, 0.5, 0.5], 5.0, 0.5),
        ([7.5, 2.0, 1.0], 30.0, 1.0),
        ([0.0, 0.0, 0.0], 1000000000.0, 3.0),
        ([20.0, 20.0, 20.0], 5.0, f64::INFINITY),
    ];
    for (p, r, want) in nearest {
        let got = nearest_dist(&t, p[0], p[1], p[2], r);
        assert!((got.is_infinite() && want.is_infinite()) || close(got, want), "nearest {p:?} r {r}: got {got}, want {want}");
    }
    let tpd2: [([f64; 3], usize, f64); 5] = [
        ([0.0, 0.0, 0.0], 0, 9.0),
        ([0.0, -4.0, 3.0], 1, 45.75609756097561),
        ([7.5, 2.0, 1.0], 5, 46.25),
        ([12.0, 0.0, 0.0], 9, 65.0),
        ([-5.0, -4.0, -3.0], 0, 0.0),
    ];
    for (p, tri, want) in tpd2 {
        let got = tri_point_dist2(&t, tri, p[0], p[1], p[2]);
        assert!(close(got, want), "triPointDist2 {p:?} tri {tri}: got {got}, want {want}");
    }
}

#[test]
fn spread_picks_and_dovetail_run_match_reference() {
    let (nu, nv) = (20usize, 12usize);
    let (step, u0, v0) = (0.5, -5.0, -3.0);
    let mut inside = vec![0u8; nu * nv];
    let mut dist = vec![0.0f64; nu * nv];
    let mut dpl = vec![0.0f64; nu * nv];
    for j in 0..nv {
        for i in 0..nu {
            let id = j * nu + i;
            let ins = (2..18).contains(&i) && (2..10).contains(&j);
            inside[id] = u8::from(ins);
            dist[id] = if ins { (i - 2).min(17 - i).min(j - 2).min(9 - j) as f64 * 0.5 + 0.1 } else { 0.0 };
            dpl[id] = 4.5 - 0.1 * i as f64;
        }
    }
    let s = SectionSample { u0, v0, step, nu, nv, inside: inside.clone(), dist: dist.clone() };
    let q: Vec<usize> = (0..nu * nv).filter(|&id| inside[id] != 0 && dist[id] >= 1.2 && dpl[id] >= 2.7).collect();
    assert_eq!(q.len(), 20);
    let d_max = 1.5;
    let lat = 1.2;
    let room = |id: usize| dist[id].min(dpl[id] - d_max);
    let both = spread_picks(&q, &s, room, 2, lat, |_| true);
    assert_eq!(both, vec![106, 113]);
    let filt = spread_picks(&q, &s, room, 3, lat, |id| id % 3 != 0);
    assert_eq!(filt, vec![125, 110]);
    let reg: Vec<usize> = (0..nu * nv).filter(|&id| inside[id] != 0).collect();
    let spec = ConnSpec { kind: Connector::Dovetail, lateral: lat, ..ConnSpec::default() };
    let got = dovetail_run(&s, &reg, &dpl, 125, &spec, 2.0, d_max).unwrap();
    assert_eq!((got.along_u, got.len, got.open, got.span), (false, [-5.25, 4.75], 2, 10.0));
    let got = dovetail_run(&s, &reg, &dpl, 105, &spec, 2.0, d_max).unwrap();
    assert_eq!((got.along_u, got.len, got.open, got.span), (false, [-4.75, 5.25], 2, 10.0));
    let got = dovetail_run(&s, &reg, &dpl, 134, &spec, 2.0, d_max).unwrap();
    assert_eq!((got.along_u, got.len, got.open, got.span), (false, [-5.25, 4.75], 2, 10.0));
    let got = dovetail_run(&s, &reg, &dpl, 65, &spec, 2.0, d_max).unwrap();
    assert_eq!((got.along_u, got.len, got.open, got.span), (false, [-3.75, 6.25], 2, 10.0));
    let (tw, th) = text_box("1-2", 5.0);
    assert!(close(tw, 10.144444444444444) && close(th, 5.7));
    let (tw, th) = text_box("12-34", 3.5);
    assert!(close(tw, 12.655555555555555) && close(th, 4.1));
}

#[derive(Clone, Debug)]
struct Case {
    name: &'static str,
    tris: Vec<[[f64; 3]; 3]>,
    opts: SplitOpts,
    ok: bool,
    counts: Option<[i64; 3]>,
    volume: f64,
    size: [f64; 3],
    notes: Vec<&'static str>,
    pieces: Vec<(usize, f64, [f64; 3], [f64; 3], bool, bool, Vec<usize>)>,
    pins: Vec<(usize, usize, bool)>,
    joints: Vec<JointExpect>,
}
#[derive(Clone, Debug)]
struct JointExpect {
    id: usize,
    a: usize,
    b: usize,
    label: &'static str,
    plane: usize,
    area: f64,
    connectors: Vec<(Connector, [f64; 3], [f64; 3], Option<[f64; 3]>, Option<i32>)>,
    labels: Vec<([f64; 3], f64)>,
    notes: Vec<&'static str>,
}
fn oracle_box_tris(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) -> Vec<[[f64; 3]; 3]> {
    let p = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]];
    let f = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    f.iter().map(|&[a, b, c]| [p[a], p[b], p[c]]).collect()
}
fn pl(n: [f64; 3], d: f64) -> PlaneSpec {
    PlaneSpec { n, d }
}
fn conn(c: &str) -> Connector {
    match c {
        "peg" => Connector::Peg,
        "key" => Connector::Key,
        "dovetail" => Connector::Dovetail,
        "dowel" => Connector::Dowel,
        "magnet" => Connector::Magnet,
        _ => Connector::None,
    }
}
fn run_case(c: &Case) {
    let r = split_for_print(&c.tris, &c.opts).unwrap_or_else(|e| panic!("{}: {e}", c.name));
    assert_eq!(r.ok, c.ok, "{}: ok", c.name);
    assert_eq!(r.counts, c.counts, "{}: counts", c.name);
    assert!(close_rel(r.volume, c.volume), "{}: volume {} vs {}", c.name, r.volume, c.volume);
    assert!(close_all_t(&r.size, &c.size, 1e-9), "{}: size", c.name);
    assert_eq!(r.notes, c.notes, "{}: notes", c.name);
    assert_eq!(r.pieces.len(), c.pieces.len(), "{}: piece count", c.name);
    for (p, e) in r.pieces.iter().zip(&c.pieces) {
        assert_eq!(p.number, e.0, "{}: piece number", c.name);
        assert!(close_rel(p.volume, e.1), "{}: piece {} volume {} vs {}", c.name, e.0, p.volume, e.1);
        assert!(close_all_t(&p.lo, &e.2, 5e-3), "{}: piece {} lo {:?} vs {:?}", c.name, e.0, p.lo, e.2);
        assert!(close_all_t(&p.hi, &e.3, 5e-3), "{}: piece {} hi {:?} vs {:?}", c.name, e.0, p.hi, e.3);
        assert_eq!(p.fits, e.4, "{}: piece {} fits", c.name, e.0);
        assert_eq!(p.check.ok, e.5, "{}: piece {} print check", c.name, e.0);
        assert_eq!(p.joints, e.6, "{}: piece {} joints", c.name, e.0);
    }
    assert_eq!(r.pins.len(), c.pins.len(), "{}: pin count", c.name);
    for (p, e) in r.pins.iter().zip(&c.pins) {
        assert_eq!((p.number, p.joint, p.check.ok), *e, "{}: pin", c.name);
    }
    assert_eq!(r.joints.len(), c.joints.len(), "{}: joint count", c.name);
    for (j, e) in r.joints.iter().zip(&c.joints) {
        assert_eq!((j.id, j.a, j.b, j.label.as_str(), j.plane), (e.id, e.a, e.b, e.label, e.plane), "{}: joint", c.name);
        assert!(close_rel(j.area, e.area), "{}: joint {} area {} vs {}", c.name, j.id, j.area, e.area);
        assert_eq!(j.connectors.len(), e.connectors.len(), "{}: joint {} connectors", c.name, j.id);
        for (c1, c2) in j.connectors.iter().zip(&e.connectors) {
            assert_eq!(c1.kind, c2.0, "{}: joint {} connector kind", c.name, j.id);
            assert!(close_all_t(&c1.at, &c2.1, 1e-4), "{}: joint {} connector at {:?} vs {:?}", c.name, j.id, c1.at, c2.1);
            assert!(close_all_t(&c1.n, &c2.2, 1e-9), "{}: joint {} connector n", c.name, j.id);
            match (c1.dir, c2.3) {
                (Some(a), Some(b)) => assert!(close_all_t(&a, &b, 1e-9), "{}: joint {} connector dir", c.name, j.id),
                (None, None) => {}
                _ => panic!("{}: joint {} connector dir mismatch", c.name, j.id),
            }
            assert_eq!(c1.open, c2.4, "{}: joint {} connector open", c.name, j.id);
        }
        assert_eq!(j.labels.len(), e.labels.len(), "{}: joint {} labels", c.name, j.id);
        for (l, el) in j.labels.iter().zip(&e.labels) {
            assert!(close_all_t(&l.at, &el.0, 1e-4), "{}: joint {} label at {:?} vs {:?}", c.name, j.id, l.at, el.0);
            assert!(close(l.h, el.1), "{}: joint {} label h", c.name, j.id);
        }
        assert_eq!(j.notes, e.notes, "{}: joint {} notes", c.name, j.id);
    }
}

#[test]
fn split_for_print_matches_reference() {
    let cases = vec![
        Case {
            name: "peg",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts { planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 36220.549187, [-30.0, -20.0, -15.0], [6.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35705.179162, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![
                    (conn("peg"), [0.0, -9.6875, -0.3125], [1.0, 0.0, 0.0], None, None),
                    (conn("peg"), [0.0, 9.6875, -0.3125], [1.0, 0.0, 0.0], None, None),
                ],
                labels: vec![([0.0, -0.3125, 6.5625], 5.0)],
                notes: vec![],
            }],
        },
        Case {
            name: "key",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: conn("key"),
                numbers: false,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 36300.0, [-30.0, -20.0, -15.0], [6.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35638.416, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![
                    (conn("key"), [0.0, -9.6875, -0.3125], [1.0, 0.0, 0.0], None, None),
                    (conn("key"), [0.0, 9.6875, -0.3125], [1.0, 0.0, 0.0], None, None),
                ],
                labels: vec![],
                notes: vec![],
            }],
        },
        Case {
            name: "dovetail",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts { connector: conn("dovetail"), planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 36838.698099, [-30.0, -20.0, -15.0], [4.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35041.883774, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![(conn("dovetail"), [0.0, -5.3125, -0.3125], [1.0, 0.0, 0.0], Some([0.0, 0.0, 1.0]), Some(2))],
                labels: vec![([0.0, 7.8125, -2.8125], 5.0)],
                notes: vec![],
            }],
        },
        Case {
            name: "dowel",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: conn("dowel"),
                numbers: false,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 35531.288079, [-30.0, -20.0, -15.0], [0.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35531.288079, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![(1, 1, true), (2, 1, true)],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![
                    (conn("dowel"), [0.0, -9.6875, -0.3125], [1.0, 0.0, 0.0], None, None),
                    (conn("dowel"), [0.0, 9.6875, -0.3125], [1.0, 0.0, 0.0], None, None),
                ],
                labels: vec![],
                notes: vec![],
            }],
        },
        Case {
            name: "magnet",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: conn("magnet"),
                numbers: false,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 35793.448556, [-30.0, -20.0, -15.0], [0.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35793.448556, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![
                    (conn("magnet"), [0.0, -9.6875, -0.3125], [1.0, 0.0, 0.0], None, None),
                    (conn("magnet"), [0.0, 9.6875, -0.3125], [1.0, 0.0, 0.0], None, None),
                ],
                labels: vec![],
                notes: vec![],
            }],
        },
        Case {
            name: "none",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts { connector: conn("none"), planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 35990.082487, [-30.0, -20.0, -15.0], [0.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35990.082487, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![],
                labels: vec![([0.0, -5.3125, -0.3125], 5.0)],
                notes: vec![],
            }],
        },
        Case {
            name: "two",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: conn("dowel"),
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0), pl([0.0, 1.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 17526.73697, [-30.0, -20.0, -15.0], [0.0, 0.0, 15.0], true, true, vec![2, 4]),
                (2, 17526.73697, [0.0, -20.0, -15.0], [30.0, 0.0, 15.0], true, true, vec![2, 3]),
                (3, 17526.286287, [-30.0, 0.0, -15.0], [0.0, 20.0, 15.0], true, true, vec![1, 4]),
                (4, 17526.286287, [0.0, 0.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1, 3]),
            ],
            pins: vec![(1, 3, true), (2, 3, true), (3, 4, true), (4, 4, true)],
            joints: vec![
                JointExpect {
                    id: 1,
                    a: 3,
                    b: 4,
                    label: "3-4",
                    plane: 0,
                    area: 600.0,
                    connectors: vec![],
                    labels: vec![([0.0, 15.9375, -10.9375], 2.5)],
                    notes: vec!["small"],
                },
                JointExpect {
                    id: 2,
                    a: 1,
                    b: 2,
                    label: "1-2",
                    plane: 0,
                    area: 600.0,
                    connectors: vec![],
                    labels: vec![([0.0, -15.3125, -10.3125], 2.5)],
                    notes: vec!["small"],
                },
                JointExpect {
                    id: 3,
                    a: 2,
                    b: 4,
                    label: "2-4",
                    plane: 1,
                    area: 900.0,
                    connectors: vec![
                        (conn("dowel"), [20.15625, 0.0, -7.03125], [0.0, 1.0, 0.0], None, None),
                        (conn("dowel"), [20.15625, 0.0, 7.03125], [0.0, 1.0, 0.0], None, None),
                    ],
                    labels: vec![],
                    notes: vec!["no-label"],
                },
                JointExpect {
                    id: 4,
                    a: 1,
                    b: 3,
                    label: "1-3",
                    plane: 1,
                    area: 900.0,
                    connectors: vec![
                        (conn("dowel"), [-20.15625, 0.0, -7.03125], [0.0, 1.0, 0.0], None, None),
                        (conn("dowel"), [-20.15625, 0.0, 7.03125], [0.0, 1.0, 0.0], None, None),
                    ],
                    labels: vec![],
                    notes: vec!["no-label"],
                },
            ],
        },
        Case {
            name: "bed",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts { bed: Some([50.0, 30.0, 25.0]), ..SplitOpts::default() },
            ok: true,
            counts: Some([4, 1, 1]),
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 17990.082487, [-30.0, -20.0, -15.0], [-15.0, 20.0, 15.0], true, true, vec![1]),
                (2, 17978.649576, [-15.0, -20.0, -15.0], [0.0, 20.0, 15.0], true, true, vec![1, 2]),
                (3, 18207.887266, [0.0, -20.0, -15.0], [21.0, 20.0, 15.0], true, true, vec![2, 3]),
                (4, 17703.950152, [15.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![3]),
            ],
            pins: vec![],
            joints: vec![
                JointExpect {
                    id: 1,
                    a: 1,
                    b: 2,
                    label: "1-2",
                    plane: 0,
                    area: 1200.0,
                    connectors: vec![],
                    labels: vec![([-15.0, -5.1, -0.1], 5.0)],
                    notes: vec!["small"],
                },
                JointExpect {
                    id: 2,
                    a: 2,
                    b: 3,
                    label: "2-3",
                    plane: 1,
                    area: 1200.0,
                    connectors: vec![],
                    labels: vec![([0.0, -5.1, -0.1], 5.0)],
                    notes: vec!["small"],
                },
                JointExpect {
                    id: 3,
                    a: 3,
                    b: 4,
                    label: "3-4",
                    plane: 2,
                    area: 1200.0,
                    connectors: vec![
                        (conn("peg"), [15.0, -9.9, -0.1], [1.0, 0.0, 0.0], None, None),
                        (conn("peg"), [15.0, 9.9, -0.1], [1.0, 0.0, 0.0], None, None),
                    ],
                    labels: vec![([15.0, -0.1, 6.5], 5.0)],
                    notes: vec![],
                },
            ],
        },
        Case {
            name: "placed",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                place: Some([("1-2".to_string(), vec![[0.0, 5.0, 0.0], [0.0, 19.0, 14.0]])].into_iter().collect()),
                ..SplitOpts::default()
            },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 36105.315837, [-30.0, -20.0, -15.0], [6.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35847.630825, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![(conn("peg"), [0.0, 5.0, 0.0], [1.0, 0.0, 0.0], None, None)],
                labels: vec![([0.0, -6.5625, -1.5625], 5.0)],
                notes: vec!["placed-misfit"],
            }],
        },
        Case {
            name: "small",
            tris: oracle_box_tris(-6.0, 6.0, -4.0, 4.0, -3.0, 3.0),
            opts: SplitOpts { planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            counts: None,
            volume: 576.0,
            size: [12.0, 8.0, 6.0],
            notes: vec![],
            pieces: vec![
                (1, 288.0, [-6.0, -4.0, -3.0], [0.0, 4.0, 3.0], true, true, vec![1]),
                (2, 288.0, [0.0, -4.0, -3.0], [6.0, 4.0, 3.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 48.0,
                connectors: vec![],
                labels: vec![],
                notes: vec!["small", "no-label"],
            }],
        },
        Case {
            name: "slant",
            tris: oracle_box_tris(-20.0, 20.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts { connector: conn("key"), planes: Some(vec![pl([0.6, 0.8, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            counts: None,
            volume: 48000.0,
            size: [40.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 24290.082487, [-20.0, -20.0, -15.0], [20.0, 15.0, 15.0], true, true, vec![1]),
                (2, 23628.498487, [-20.0, -15.0, -15.0], [20.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1484.375,
                connectors: vec![
                    (conn("key"), [9.6875, -7.265625, -0.546875], [0.6, 0.8, 0.0], None, None),
                    (conn("key"), [-9.6875, 7.265625, -0.546875], [0.6, 0.8, 0.0], None, None),
                ],
                labels: vec![([0.3125, -0.234375, 4.140625], 5.0)],
                notes: vec![],
            }],
        },
        Case {
            name: "dovetwo",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: conn("dovetail"),
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0), pl([0.0, 1.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            counts: None,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec!["dovetail-directions"],
            pieces: vec![
                (1, 19697.231225, [-30.0, -20.0, -15.0], [4.0, 4.0, 15.0], true, true, vec![2, 4]),
                (2, 17900.4169, [0.0, -20.0, -15.0], [30.0, 4.0, 15.0], true, true, vec![2, 3]),
                (3, 17900.4169, [-30.0, 0.0, -15.0], [4.0, 20.0, 15.0], true, true, vec![1, 4]),
                (4, 16103.602575, [0.0, 0.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1, 3]),
            ],
            pins: vec![],
            joints: vec![
                JointExpect {
                    id: 1,
                    a: 3,
                    b: 4,
                    label: "3-4",
                    plane: 0,
                    area: 600.0,
                    connectors: vec![(conn("dovetail"), [0.0, 12.1875, -7.1875], [1.0, 0.0, 0.0], Some([0.0, 0.0, 1.0]), Some(2))],
                    labels: vec![],
                    notes: vec!["no-label"],
                },
                JointExpect {
                    id: 2,
                    a: 1,
                    b: 2,
                    label: "1-2",
                    plane: 0,
                    area: 600.0,
                    connectors: vec![(conn("dovetail"), [0.0, -12.1875, -7.1875], [1.0, 0.0, 0.0], Some([0.0, 0.0, 1.0]), Some(2))],
                    labels: vec![],
                    notes: vec!["no-label"],
                },
                JointExpect {
                    id: 3,
                    a: 2,
                    b: 4,
                    label: "2-4",
                    plane: 1,
                    area: 900.0,
                    connectors: vec![(conn("dovetail"), [17.34375, 0.0, -2.34375], [0.0, 1.0, 0.0], Some([0.0, 0.0, 1.0]), Some(2))],
                    labels: vec![],
                    notes: vec!["no-label"],
                },
                JointExpect {
                    id: 4,
                    a: 1,
                    b: 3,
                    label: "1-3",
                    plane: 1,
                    area: 900.0,
                    connectors: vec![(conn("dovetail"), [-17.34375, 0.0, -2.34375], [0.0, 1.0, 0.0], Some([0.0, 0.0, 1.0]), Some(2))],
                    labels: vec![],
                    notes: vec!["no-label"],
                },
            ],
        },
        Case {
            name: "thin",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -4.0, 4.0),
            opts: SplitOpts { connector: conn("none"), planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            counts: None,
            volume: 19200.0,
            size: [60.0, 40.0, 8.0],
            notes: vec![],
            pieces: vec![
                (1, 9595.448891, [-30.0, -20.0, -4.0], [0.0, 20.0, 4.0], true, true, vec![1]),
                (2, 9595.448891, [0.0, -20.0, -4.0], [30.0, 20.0, 4.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 325.0,
                connectors: vec![],
                labels: vec![([0.0, -15.9375, 0.0625], 2.5)],
                notes: vec![],
            }],
        },
    ];
    for c in &cases {
        run_case(c);
    }
}

#[test]
fn split_for_print_errors() {
    let cube = oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0);
    let o = SplitOpts { planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() };
    assert_eq!(split_for_print(&[], &o).unwrap_err().to_string(), "empty");
    let o = SplitOpts { bed: Some([0.0, 0.0, 0.0]), ..SplitOpts::default() };
    assert_eq!(split_for_print(&cube, &o).unwrap_err().to_string(), "bed");
    let o = SplitOpts { connector: Connector::Teeth, planes: Some(vec![pl([0.6, 0.8, 0.0], 0.0)]), ..SplitOpts::default() };
    assert_eq!(split_for_print(&cube, &o).unwrap_err().to_string(), "teeth-slant");
}

// ---- slice 3/3 oracle: expected values from running modelcraft-v0.16.0/app/print-split.js under Node (v26) with
// the manifold-3d 3.5.4 wasm and the 0.16.0 en.json strings (i18n.init), the non-exported functions read through a
// copy of the module with them exported.

#[test]
fn teeth_and_jigsaw_helpers_match_reference() {
    let p = teeth_profile(TeethShape::Square, 0.0, 60.0, 6, 6.0, 1.0, 20.0);
    close_all(
        &p.pts.iter().flatten().copied().collect::<Vec<f64>>(),
        &[
            -1.0, -20.0, 61.0, -20.0, 61.0, 0.0, 60.0, 0.0, 60.0, -3.0, 50.0, -3.0, 50.0, 3.0, 40.0, 3.0, 40.0, -3.0, 30.0, -3.0, 30.0,
            3.0, 20.0, 3.0, 20.0, -3.0, 10.0, -3.0, 10.0, 3.0, 0.0, 3.0, 0.0, 0.0, -1.0, 0.0,
        ],
    );
    assert_eq!(
        p.flats,
        vec![
            Flat { c: 5.0, w: 10.0, hi: true },
            Flat { c: 15.0, w: 10.0, hi: false },
            Flat { c: 25.0, w: 10.0, hi: true },
            Flat { c: 35.0, w: 10.0, hi: false },
            Flat { c: 45.0, w: 10.0, hi: true },
            Flat { c: 55.0, w: 10.0, hi: false }
        ]
    );
    let p = teeth_profile(TeethShape::Saw, 0.0, 60.0, 6, 6.0, 1.0, 20.0);
    close_all(
        &p.pts.iter().flatten().copied().collect::<Vec<f64>>(),
        &[
            -1.0, -20.0, 61.0, -20.0, 61.0, 0.0, 60.0, 0.0, 60.0, -3.0, 54.8, -3.0, 45.2, 3.0, 44.8, 3.0, 35.2, -3.0, 34.8, -3.0, 25.2,
            3.0, 24.8, 3.0, 15.2, -3.0, 14.8, -3.0, 5.2, 3.0, 0.0, 3.0, 0.0, 0.0, -1.0, 0.0,
        ],
    );
    assert_eq!(
        p.flats,
        vec![
            Flat { c: 2.6, w: 5.2, hi: true },
            Flat { c: 15.0, w: 0.4, hi: false },
            Flat { c: 25.0, w: 0.4, hi: true },
            Flat { c: 35.0, w: 0.4, hi: false },
            Flat { c: 45.0, w: 0.4, hi: true },
            Flat { c: 57.4, w: 5.2, hi: false }
        ]
    );
    let p = teeth_profile(TeethShape::Saw, 0.0, 30.0, 3, 4.0, 1.0, 12.0);
    close_all(
        &p.pts.iter().flatten().copied().collect::<Vec<f64>>(),
        &[
            -1.0, -12.0, 31.0, -12.0, 31.0, 0.0, 30.0, 0.0, 30.0, 2.0, 24.8, 2.0, 15.2, -2.0, 14.8, -2.0, 5.2, 2.0, 0.0, 2.0, 0.0, 0.0,
            -1.0, 0.0,
        ],
    );
    assert_eq!(p.flats, vec![Flat { c: 2.6, w: 5.2, hi: true }, Flat { c: 15.0, w: 0.4, hi: false }, Flat { c: 27.4, w: 5.2, hi: true }]);
    let p = teeth_profile(TeethShape::Saw, 0.0, 20.0, 1, 6.0, 1.0, 12.0);
    close_all(
        &p.pts.iter().flatten().copied().collect::<Vec<f64>>(),
        &[-1.0, -12.0, 21.0, -12.0, 21.0, 0.0, 20.0, 0.0, 20.0, 3.0, 10.2, 3.0, 0.0, 3.0, 0.0, 0.0, -1.0, 0.0],
    );
    assert_eq!(p.flats, vec![Flat { c: 5.1, w: 10.2, hi: true }]);
    let ss: Vec<(Vec<[f64; 3]>, Option<[f64; 3]>)> = vec![
        (vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]], None),
        (vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], Some([0.0, 0.0, 1.0])),
        (vec![[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], Some([1.0, 0.0, 0.0])),
        (vec![[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]], Some([0.0, 0.0, 1.0])),
        (vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], None),
        (vec![[0.6, 0.8, 0.0], [-0.8, 0.6, 0.0]], Some([0.0, 0.0, 1.0])),
    ];
    for (normals, want) in ss {
        let got = shared_slide(&normals);
        match (got, want) {
            (None, None) => {}
            (Some(a), Some(b)) => assert!(close_all_t(&a, &b, 1e-9), "{a:?} vs {b:?}"),
            (a, b) => panic!("shared_slide: {a:?} vs {b:?}"),
        }
    }
    let spec = conn_spec(&SplitOpts { connector: Connector::Jigsaw, ..SplitOpts::default() }).unwrap();
    let t = tab_outline(&spec, 0.2, 1.0);
    assert_eq!(t.len(), 37);
    close_all(
        &t.iter().flatten().copied().collect::<Vec<f64>>(),
        &[
            4.2,
            8.4,
            4.119298177693568,
            9.219379352467739,
            3.8802940365474043,
            10.007270415933377,
            3.4921723716706903,
            10.73339497868233,
            2.9698484809835,
            11.3698484809835,
            2.3333949786823296,
            11.892172371670691,
            1.6072704159333775,
            12.280294036547405,
            0.8193793524677391,
            12.519298177693567,
            2.571758278209442e-16,
            12.600000000000001,
            -0.8193793524677384,
            12.519298177693567,
            -1.6072704159333768,
            12.280294036547405,
            -2.3333949786823283,
            11.892172371670691,
            -2.9698484809834995,
            11.3698484809835,
            -3.4921723716706907,
            10.73339497868233,
            -3.8802940365474043,
            10.007270415933379,
            -4.119298177693568,
            9.21937935246774,
            -4.2,
            8.4,
            -4.119298177693568,
            7.580620647532261,
            -3.880294036547405,
            6.792729584066624,
            -3.492172371670691,
            6.066605021317672,
            -2.9698484809835004,
            5.430151519016501,
            2.969848480983499,
            5.4301515190164995,
            3.4921723716706903,
            6.066605021317671,
            3.8802940365474035,
            6.79272958406662,
            4.119298177693567,
            7.5806206475322595,
            2.4000000000000004,
            0.05,
            -2.4000000000000004,
            0.05,
            2.4000000000000004,
            1.05,
            -2.4000000000000004,
            1.05,
            2.4000000000000004,
            2.05,
            -2.4000000000000004,
            2.05,
            2.4000000000000004,
            3.05,
            -2.4000000000000004,
            3.05,
            2.4000000000000004,
            4.05,
            -2.4000000000000004,
            4.05,
            2.4000000000000004,
            4.9532624120771835,
            -2.4000000000000004,
            4.9532624120771835,
        ],
    );
    let spec = conn_spec(&SplitOpts { connector: Connector::Jigsaw, ..SplitOpts::default() }).unwrap();
    let t = tab_outline(&spec, 0.5, 1.0);
    assert_eq!(t.len(), 37);
    close_all(
        &t.iter().flatten().copied().collect::<Vec<f64>>(),
        &[
            4.5,
            8.4,
            4.413533761814537,
            9.277906449072578,
            4.15745789630079,
            10.122075445642905,
            3.7416132553614534,
            10.90006604858821,
            3.1819805153394642,
            11.581980515339463,
            2.5000660485882102,
            12.141613255361454,
            1.7220754456429042,
            12.55745789630079,
            0.8779064490725775,
            12.813533761814536,
            2.755455298081545e-16,
            12.9,
            -0.8779064490725769,
            12.813533761814536,
            -1.7220754456429037,
            12.55745789630079,
            -2.500066048588209,
            12.141613255361454,
            -3.181980515339464,
            11.581980515339465,
            -3.741613255361454,
            10.90006604858821,
            -4.15745789630079,
            10.122075445642905,
            -4.413533761814537,
            9.27790644907258,
            -4.5,
            8.4,
            -4.413533761814537,
            7.522093550927423,
            -4.157457896300791,
            6.677924554357097,
            -3.7416132553614547,
            5.899933951411791,
            -3.1819805153394647,
            5.2180194846605366,
            3.181980515339463,
            5.218019484660536,
            3.7416132553614534,
            5.899933951411791,
            4.157457896300789,
            6.6779245543570935,
            4.413533761814536,
            7.522093550927421,
            2.7,
            0.05,
            -2.7,
            0.05,
            2.7,
            1.05,
            -2.7,
            1.05,
            2.7,
            2.05,
            -2.7,
            2.05,
            2.7,
            3.05,
            -2.7,
            3.05,
            2.7,
            4.05,
            -2.7,
            4.05,
            2.7,
            4.800000000000001,
            -2.7,
            4.800000000000001,
        ],
    );
    assert!(in_tab(&spec, 0.0, 0.0));
    assert!(in_tab(&spec, 2.2, 8.4));
    assert!(in_tab(&spec, 2.2, 8.5));
    assert!(!in_tab(&spec, 4.0, 12.4));
    assert!(in_tab(&spec, 0.0, 12.4));
    assert!(!in_tab(&spec, 2.3, 0.0));
    assert!(in_tab(&spec, -2.2, 5.0));
    assert!(!in_tab(&spec, 3.0, 5.0));
}

#[derive(Clone, Debug)]
struct ConnExpect3 {
    kind: Connector,
    at: [f64; 3],
    n: [f64; 3],
    dir: Option<[f64; 3]>,
    open: Option<i32>,
    shape: Option<TeethShape>,
    count: Option<i64>,
    w: Option<f64>,
    depth: Option<f64>,
    lines_len: usize,
    lines: Vec<Vec<[f64; 3]>>,
}
#[derive(Clone, Debug)]
struct JointExpect3 {
    id: usize,
    a: usize,
    b: usize,
    label: &'static str,
    plane: usize,
    area: f64,
    connectors: Vec<ConnExpect3>,
    labels: Vec<([f64; 3], f64)>,
    notes: Vec<&'static str>,
}
#[derive(Clone, Debug)]
struct Case3 {
    name: &'static str,
    tris: Vec<[[f64; 3]; 3]>,
    opts: SplitOpts,
    ok: bool,
    volume: f64,
    size: [f64; 3],
    notes: Vec<&'static str>,
    pieces: Vec<(usize, f64, [f64; 3], [f64; 3], bool, bool, Vec<usize>)>,
    pins: Vec<(usize, usize, bool)>,
    joints: Vec<JointExpect3>,
}
fn run_case3(c: &Case3) {
    let r = split_for_print(&c.tris, &c.opts).unwrap_or_else(|e| panic!("{}: {e}", c.name));
    assert_eq!(r.ok, c.ok, "{}: ok", c.name);
    assert!(close_rel(r.volume, c.volume), "{}: volume {} vs {}", c.name, r.volume, c.volume);
    assert!(close_all_t(&r.size, &c.size, 1e-9), "{}: size", c.name);
    assert_eq!(r.notes, c.notes, "{}: notes", c.name);
    assert_eq!(r.pieces.len(), c.pieces.len(), "{}: piece count", c.name);
    for (p, e) in r.pieces.iter().zip(&c.pieces) {
        assert_eq!(p.number, e.0, "{}: piece number", c.name);
        assert!(close_rel(p.volume, e.1), "{}: piece {} volume {} vs {}", c.name, e.0, p.volume, e.1);
        assert!(close_all_t(&p.lo, &e.2, 5e-3), "{}: piece {} lo {:?} vs {:?}", c.name, e.0, p.lo, e.2);
        assert!(close_all_t(&p.hi, &e.3, 5e-3), "{}: piece {} hi {:?} vs {:?}", c.name, e.0, p.hi, e.3);
        assert_eq!(p.fits, e.4, "{}: piece {} fits", c.name, e.0);
        assert_eq!(p.check.ok, e.5, "{}: piece {} print check", c.name, e.0);
        assert_eq!(p.joints, e.6, "{}: piece {} joints", c.name, e.0);
    }
    assert_eq!(r.pins.len(), c.pins.len(), "{}: pin count", c.name);
    for (p, e) in r.pins.iter().zip(&c.pins) {
        assert_eq!((p.number, p.joint, p.check.ok), *e, "{}: pin", c.name);
    }
    assert_eq!(r.joints.len(), c.joints.len(), "{}: joint count", c.name);
    for (j, e) in r.joints.iter().zip(&c.joints) {
        assert_eq!((j.id, j.a, j.b, j.label.as_str(), j.plane), (e.id, e.a, e.b, e.label, e.plane), "{}: joint", c.name);
        assert!(close_rel(j.area, e.area), "{}: joint {} area {} vs {}", c.name, j.id, j.area, e.area);
        assert_eq!(j.connectors.len(), e.connectors.len(), "{}: joint {} connectors", c.name, j.id);
        for (c1, c2) in j.connectors.iter().zip(&e.connectors) {
            assert_eq!(c1.kind, c2.kind, "{}: joint {} connector kind", c.name, j.id);
            assert!(close_all_t(&c1.at, &c2.at, 1e-4), "{}: joint {} connector at {:?} vs {:?}", c.name, j.id, c1.at, c2.at);
            assert!(close_all_t(&c1.n, &c2.n, 1e-9), "{}: joint {} connector n", c.name, j.id);
            match (c1.dir, c2.dir) {
                (Some(a), Some(b)) => assert!(close_all_t(&a, &b, 1e-6), "{}: joint {} connector dir", c.name, j.id),
                (None, None) => {}
                _ => panic!("{}: joint {} connector dir mismatch", c.name, j.id),
            }
            assert_eq!(c1.open, c2.open, "{}: joint {} connector open", c.name, j.id);
            assert_eq!(c1.shape, c2.shape, "{}: joint {} connector shape", c.name, j.id);
            assert_eq!(c1.count, c2.count, "{}: joint {} connector count", c.name, j.id);
            match (c1.w, c2.w, c1.depth, c2.depth) {
                (Some(a), Some(b), Some(d1), Some(d2)) => assert!(close(a, b) && close(d1, d2)),
                (None, None, None, None) => {}
                _ => panic!("{}: joint {} connector w/depth mismatch", c.name, j.id),
            }
            assert_eq!(c1.lines.len(), c2.lines_len, "{}: joint {} connector lines", c.name, j.id);
            if !c2.lines.is_empty() {
                for (l1, l2) in c1.lines.iter().zip(&c2.lines) {
                    assert_eq!(l1.len(), l2.len(), "{}: joint {} connector line length", c.name, j.id);
                    for (a, b) in l1.iter().zip(l2) {
                        assert!(close_all_t(a, b, 1e-4), "{}: joint {} connector line {a:?} vs {b:?}", c.name, j.id);
                    }
                }
            }
        }
        assert_eq!(j.labels.len(), e.labels.len(), "{}: joint {} labels", c.name, j.id);
        for (l, el) in j.labels.iter().zip(&e.labels) {
            assert!(close_all_t(&l.at, &el.0, 1e-4), "{}: joint {} label at {:?} vs {:?}", c.name, j.id, l.at, el.0);
            assert!(close(l.h, el.1), "{}: joint {} label h", c.name, j.id);
        }
        assert_eq!(j.notes, e.notes, "{}: joint {} notes", c.name, j.id);
    }
}

#[test]
fn split_for_print_teeth_and_jigsaw_match_reference() {
    let cases = vec![
        Case3 {
            name: "jigsaw",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts { connector: Connector::Jigsaw, planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 40219.63843, [-30.0, -20.0, -15.0], [12.4, 20.0, 15.0], true, true, vec![1]),
                (2, 31389.931386, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![
                    ConnExpect3 {
                        kind: Connector::Jigsaw,
                        at: [0.0, 10.0, 0.0],
                        n: [1.0, 0.0, 0.0],
                        dir: Some([0.0, 0.0, 1.0]),
                        open: Some(2),
                        shape: None,
                        count: None,
                        w: None,
                        depth: None,
                        lines_len: 0,
                        lines: vec![],
                    },
                    ConnExpect3 {
                        kind: Connector::Jigsaw,
                        at: [0.0, -10.0, 0.0],
                        n: [1.0, 0.0, 0.0],
                        dir: Some([0.0, 0.0, 1.0]),
                        open: Some(2),
                        shape: None,
                        count: None,
                        w: None,
                        depth: None,
                        lines_len: 0,
                        lines: vec![],
                    },
                ],
                labels: vec![([0.0, -0.3125, -0.3125], 5.0)],
                notes: vec![],
            }],
        },
        Case3 {
            name: "jigsaw_nonum",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: Connector::Jigsaw,
                numbers: false,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 40229.555943, [-30.0, -20.0, -15.0], [12.4, 20.0, 15.0], true, true, vec![1]),
                (2, 31399.848899, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![
                    ConnExpect3 {
                        kind: Connector::Jigsaw,
                        at: [0.0, 10.0, 0.0],
                        n: [1.0, 0.0, 0.0],
                        dir: Some([0.0, 0.0, 1.0]),
                        open: Some(2),
                        shape: None,
                        count: None,
                        w: None,
                        depth: None,
                        lines_len: 0,
                        lines: vec![],
                    },
                    ConnExpect3 {
                        kind: Connector::Jigsaw,
                        at: [0.0, -10.0, 0.0],
                        n: [1.0, 0.0, 0.0],
                        dir: Some([0.0, 0.0, 1.0]),
                        open: Some(2),
                        shape: None,
                        count: None,
                        w: None,
                        depth: None,
                        lines_len: 0,
                        lines: vec![],
                    },
                ],
                labels: vec![],
                notes: vec![],
            }],
        },
        Case3 {
            name: "jigsaw_perface1",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: Connector::Jigsaw,
                per_face: 1,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 38104.860458, [-30.0, -20.0, -15.0], [12.4, 20.0, 15.0], true, true, vec![1]),
                (2, 33690.006936, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![ConnExpect3 {
                    kind: Connector::Jigsaw,
                    at: [0.0, 0.0, 0.0],
                    n: [1.0, 0.0, 0.0],
                    dir: Some([0.0, 0.0, 1.0]),
                    open: Some(2),
                    shape: None,
                    count: None,
                    w: None,
                    depth: None,
                    lines_len: 0,
                    lines: vec![],
                }],
                labels: vec![([0.0, -9.6875, -4.6875], 5.0)],
                notes: vec![],
            }],
        },
        Case3 {
            name: "jigsaw_placed",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: Connector::Jigsaw,
                place: Some(vec![("1-2".to_string(), vec![[0.0, 0.0, 0.0], [0.0, 5.0, 15.0]])].into_iter().collect()),
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 38104.860458, [-30.0, -20.0, -15.0], [12.4, 20.0, 15.0], true, true, vec![1]),
                (2, 33690.006936, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![ConnExpect3 {
                    kind: Connector::Jigsaw,
                    at: [0.0, 0.0, 0.0],
                    n: [1.0, 0.0, 0.0],
                    dir: Some([0.0, 0.0, 1.0]),
                    open: Some(2),
                    shape: None,
                    count: None,
                    w: None,
                    depth: None,
                    lines_len: 0,
                    lines: vec![],
                }],
                labels: vec![([0.0, -9.6875, -4.6875], 5.0)],
                notes: vec![],
            }],
        },
        Case3 {
            name: "jigsaw_h5",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: Connector::Jigsaw,
                jigsaw_h: 5.0,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 36695.008477, [-30.0, -20.0, -15.0], [12.4, 20.0, 15.0], true, true, vec![1]),
                (2, 35192.722963, [0.0, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![
                    ConnExpect3 {
                        kind: Connector::Jigsaw,
                        at: [0.0, 10.0, 0.0],
                        n: [1.0, 0.0, 0.0],
                        dir: Some([0.0, 0.0, 1.0]),
                        open: Some(1),
                        shape: None,
                        count: None,
                        w: None,
                        depth: None,
                        lines_len: 0,
                        lines: vec![],
                    },
                    ConnExpect3 {
                        kind: Connector::Jigsaw,
                        at: [0.0, -10.0, 0.0],
                        n: [1.0, 0.0, 0.0],
                        dir: Some([0.0, 0.0, 1.0]),
                        open: Some(1),
                        shape: None,
                        count: None,
                        w: None,
                        depth: None,
                        lines_len: 0,
                        lines: vec![],
                    },
                ],
                labels: vec![([0.0, -0.3125, -0.3125], 5.0)],
                notes: vec![],
            }],
        },
        Case3 {
            name: "teeth_square",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts { connector: Connector::Teeth, planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 35993.153881, [-30.0, -20.0, -15.0], [3.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35629.435921, [-2.8, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![ConnExpect3 {
                    kind: Connector::Teeth,
                    at: [0.0, 0.0, 0.0],
                    n: [1.0, 0.0, 0.0],
                    dir: Some([0.0, 0.0, -1.0]),
                    open: None,
                    shape: Some(TeethShape::Square),
                    count: Some(4),
                    w: Some(10.0),
                    depth: Some(6.0),
                    lines_len: 2,
                    lines: vec![
                        vec![
                            [0.0, -20.0, 15.0],
                            [3.0, -20.0, 15.0],
                            [3.0, -10.0, 15.0],
                            [-3.0, -10.0, 15.0],
                            [-3.0, 0.0, 15.0],
                            [3.0, 0.0, 15.0],
                            [3.0, 10.0, 15.0],
                            [-3.0, 10.0, 15.0],
                            [-3.0, 20.0, 15.0],
                            [0.0, 20.0, 15.0],
                        ],
                        vec![
                            [0.0, -20.0, -15.0],
                            [3.0, -20.0, -15.0],
                            [3.0, -10.0, -15.0],
                            [-3.0, -10.0, -15.0],
                            [-3.0, 0.0, -15.0],
                            [3.0, 0.0, -15.0],
                            [3.0, 10.0, -15.0],
                            [-3.0, 10.0, -15.0],
                            [-3.0, 20.0, -15.0],
                            [0.0, 20.0, -15.0],
                        ],
                    ],
                }],
                labels: vec![([0.0, -15.0, 0.0], 4.0)],
                notes: vec![],
            }],
        },
        Case3 {
            name: "teeth_saw",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: Connector::Teeth,
                teeth_shape: TeethShape::Saw,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 36000.0, [-30.0, -20.0, -15.0], [3.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35711.026005, [-2.8, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![ConnExpect3 {
                    kind: Connector::Teeth,
                    at: [0.0, 0.0, 0.0],
                    n: [1.0, 0.0, 0.0],
                    dir: Some([0.0, 0.0, -1.0]),
                    open: None,
                    shape: Some(TeethShape::Saw),
                    count: Some(4),
                    w: Some(10.0),
                    depth: Some(6.0),
                    lines_len: 2,
                    lines: vec![],
                }],
                labels: vec![],
                notes: vec!["no-label"],
            }],
        },
        Case3 {
            name: "teeth_saw_nonum",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: Connector::Teeth,
                teeth_shape: TeethShape::Saw,
                numbers: false,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 36000.0, [-30.0, -20.0, -15.0], [3.0, 20.0, 15.0], true, true, vec![1]),
                (2, 35711.026005, [-2.8, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![ConnExpect3 {
                    kind: Connector::Teeth,
                    at: [0.0, 0.0, 0.0],
                    n: [1.0, 0.0, 0.0],
                    dir: Some([0.0, 0.0, -1.0]),
                    open: None,
                    shape: Some(TeethShape::Saw),
                    count: Some(4),
                    w: Some(10.0),
                    depth: Some(6.0),
                    lines_len: 2,
                    lines: vec![],
                }],
                labels: vec![],
                notes: vec![],
            }],
        },
        Case3 {
            name: "teeth_two",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: Connector::Teeth,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0), pl([0.0, 1.0, 0.0], 0.0)]),
                ..SplitOpts::default()
            },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 17984.834413, [-30.0, -20.0, -15.0], [3.0, 3.0, 15.0], true, true, vec![2, 4]),
                (2, 17828.416147, [-2.8, -20.0, -15.0], [30.0, 3.0, 15.0], true, true, vec![2, 3]),
                (3, 17771.648324, [-30.0, -2.8, -15.0], [3.0, 20.0, 15.0], true, true, vec![1, 4]),
                (4, 17579.879075, [-2.8, -2.8, -15.0], [30.0, 20.0, 15.0], true, true, vec![1, 3]),
            ],
            pins: vec![],
            joints: vec![
                JointExpect3 {
                    id: 1,
                    a: 3,
                    b: 4,
                    label: "3-4",
                    plane: 0,
                    area: 600.0,
                    connectors: vec![ConnExpect3 {
                        kind: Connector::Teeth,
                        at: [0.0, 12.03125, 0.0],
                        n: [1.0, 0.0, 0.0],
                        dir: Some([0.0, 0.0, -1.0]),
                        open: None,
                        shape: Some(TeethShape::Square),
                        count: Some(2),
                        w: Some(7.96875),
                        depth: Some(6.0),
                        lines_len: 2,
                        lines: vec![],
                    }],
                    labels: vec![([0.0, 8.046875, 0.0], 3.0)],
                    notes: vec![],
                },
                JointExpect3 {
                    id: 2,
                    a: 1,
                    b: 2,
                    label: "1-2",
                    plane: 0,
                    area: 600.0,
                    connectors: vec![ConnExpect3 {
                        kind: Connector::Teeth,
                        at: [0.0, -12.03125, 0.0],
                        n: [1.0, 0.0, 0.0],
                        dir: Some([0.0, 0.0, -1.0]),
                        open: None,
                        shape: Some(TeethShape::Square),
                        count: Some(2),
                        w: Some(7.96875),
                        depth: Some(6.0),
                        lines_len: 2,
                        lines: vec![],
                    }],
                    labels: vec![([0.0, -16.015625, 0.0], 3.0)],
                    notes: vec![],
                },
                JointExpect3 {
                    id: 3,
                    a: 2,
                    b: 4,
                    label: "2-4",
                    plane: 1,
                    area: 900.0,
                    connectors: vec![ConnExpect3 {
                        kind: Connector::Teeth,
                        at: [17.109375, 0.0, 0.0],
                        n: [0.0, 1.0, 0.0],
                        dir: Some([0.0, 0.0, 1.0]),
                        open: None,
                        shape: Some(TeethShape::Square),
                        count: Some(2),
                        w: Some(12.890625),
                        depth: Some(6.0),
                        lines_len: 2,
                        lines: vec![],
                    }],
                    labels: vec![([10.664063, 0.0, 0.0], 5.0)],
                    notes: vec![],
                },
                JointExpect3 {
                    id: 4,
                    a: 1,
                    b: 3,
                    label: "1-3",
                    plane: 1,
                    area: 900.0,
                    connectors: vec![ConnExpect3 {
                        kind: Connector::Teeth,
                        at: [-17.109375, 0.0, 0.0],
                        n: [0.0, 1.0, 0.0],
                        dir: Some([0.0, 0.0, 1.0]),
                        open: None,
                        shape: Some(TeethShape::Square),
                        count: Some(2),
                        w: Some(12.890625),
                        depth: Some(6.0),
                        lines_len: 2,
                        lines: vec![],
                    }],
                    labels: vec![([-23.554688, 0.0, 0.0], 5.0)],
                    notes: vec![],
                },
            ],
        },
        Case3 {
            name: "teeth_dir2",
            tris: oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0),
            opts: SplitOpts {
                connector: Connector::Teeth,
                planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]),
                teeth_dir: TeethDir::Axis(2),
                ..SplitOpts::default()
            },
            ok: true,
            volume: 72000.0,
            size: [60.0, 40.0, 30.0],
            notes: vec![],
            pieces: vec![
                (1, 37193.153881, [-30.0, -20.0, -15.0], [3.0, 20.0, 15.0], true, true, vec![1]),
                (2, 34459.435921, [-2.8, -20.0, -15.0], [30.0, 20.0, 15.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 1200.0,
                connectors: vec![ConnExpect3 {
                    kind: Connector::Teeth,
                    at: [0.0, 0.0, 0.0],
                    n: [1.0, 0.0, 0.0],
                    dir: Some([0.0, 1.0, 0.0]),
                    open: None,
                    shape: Some(TeethShape::Square),
                    count: Some(3),
                    w: Some(10.0),
                    depth: Some(6.0),
                    lines_len: 2,
                    lines: vec![],
                }],
                labels: vec![([0.0, 0.0, -10.0], 4.0)],
                notes: vec![],
            }],
        },
        Case3 {
            name: "teeth_small",
            tris: oracle_box_tris(-12.0, 12.0, -8.0, 8.0, -6.0, 6.0),
            opts: SplitOpts { connector: Connector::Teeth, planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() },
            ok: true,
            volume: 4608.0,
            size: [24.0, 16.0, 12.0],
            notes: vec![],
            pieces: vec![
                (1, 2298.683758, [-12.0, -8.0, -6.0], [3.0, 8.0, 6.0], true, true, vec![1]),
                (2, 2240.455839, [-2.8, -8.0, -6.0], [12.0, 8.0, 6.0], true, true, vec![1]),
            ],
            pins: vec![],
            joints: vec![JointExpect3 {
                id: 1,
                a: 1,
                b: 2,
                label: "1-2",
                plane: 0,
                area: 192.0,
                connectors: vec![ConnExpect3 {
                    kind: Connector::Teeth,
                    at: [0.0, 0.0, 0.0],
                    n: [1.0, 0.0, 0.0],
                    dir: Some([0.0, 0.0, -1.0]),
                    open: None,
                    shape: Some(TeethShape::Square),
                    count: Some(2),
                    w: Some(8.0),
                    depth: Some(6.0),
                    lines_len: 2,
                    lines: vec![],
                }],
                labels: vec![([0.0, -4.0, 0.0], 3.0)],
                notes: vec![],
            }],
        },
    ];
    for c in &cases {
        run_case3(c);
    }
}

#[test]
fn assembly_sheet_and_split_files_match_reference() {
    let cube = oracle_box_tris(-30.0, 30.0, -20.0, 20.0, -15.0, 15.0);
    let o = SplitOpts { connector: Connector::Jigsaw, planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0)]), ..SplitOpts::default() };
    let rjig = split_for_print(&cube, &o).unwrap();
    let o = SplitOpts {
        connector: Connector::Teeth,
        planes: Some(vec![pl([1.0, 0.0, 0.0], 0.0), pl([0.0, 1.0, 0.0], 0.0)]),
        ..SplitOpts::default()
    };
    let rteeth = split_for_print(&cube, &o).unwrap();

    // the rows: reference strings from the 0.16.0 en.json catalog (i18n.init)
    assert_eq!(
        sheet_rows(&rjig),
        vec![
            "Piece 1: 42.4 × 40 × 30 mm, 40.2 cm³",
            "Piece 2: 30 × 40 × 30 mm, 31.4 cm³",
            "Pieces 1 and 2 (number 1-2 on both faces): 2 jigsaw tabs"
        ]
    );
    assert_eq!(
        sheet_rows(&rteeth),
        vec![
            "Piece 1: 33 × 23 × 30 mm, 18 cm³",
            "Piece 2: 32.8 × 23 × 30 mm, 17.8 cm³",
            "Piece 3: 33 × 22.8 × 30 mm, 17.8 cm³",
            "Piece 4: 32.8 × 22.8 × 30 mm, 17.6 cm³",
            "Pieces 1 and 2 (number 1-2 on both faces): 2 teeth",
            "Pieces 1 and 3 (number 1-3 on both faces): 2 teeth",
            "Pieces 2 and 4 (number 2-4 on both faces): 2 teeth",
            "Pieces 3 and 4 (number 3-4 on both faces): 2 teeth",
        ]
    );

    let files = split_files(&rjig, &SplitFilesOpts::default());
    assert_eq!(files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["model-01.stl", "model-02.stl", "assembly.svg", "assembly.txt"]);
    // STL: the 80-byte header names the piece and the triangles follow (50 bytes each). The reference's pieces have 972
    // and 956 triangles here; the port's boolean triangulation can add a few sliver triangles while the piece's
    // volume and bounds agree (checked in split_for_print_teeth_and_jigsaw_match_reference).
    for (i, f) in files[..2].iter().enumerate() {
        let nt = (f.data.len() - 84) / 50;
        assert_eq!(f.data.len(), 84 + 50 * nt, "STL {i} length");
        assert!(f.data.starts_with(format!("model-0{}", i + 1).as_bytes()), "STL {i} header");
        let want = if i == 0 { 972i64 } else { 956 };
        assert!((nt as i64 - want).abs() <= 8, "STL {i}: {nt} triangles vs {want}");
    }
    let svg = String::from_utf8(files[2].data.clone()).unwrap();
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""), "svg opens");
    assert!(svg.ends_with("</g></svg>"), "svg closes");
    // the reference SVG is 69545 bytes for this split; the port's few extra sliver triangles move a handful of pixels
    assert!((svg.len() as i64 - 69545).abs() <= 695, "svg length {} vs 69545", svg.len());
    assert!(svg.contains("Assembly: 2 pieces"), "svg title");
    for row in sheet_rows(&rjig) {
        let esc = row.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        assert!(svg.contains(&esc), "svg row missing: {row}");
    }
    assert_eq!(
        String::from_utf8(files[3].data.clone()).unwrap(),
        "Assembly: 2 pieces\n\nPiece 1: 42.4 × 40 × 30 mm, 40.2 cm³\nPiece 2: 30 × 40 × 30 mm, 31.4 cm³\nPieces 1 and 2 (number 1-2 on both faces): 2 jigsaw tabs\n\nEach joint carries the same number on both faces. Lay the pieces face down on a flat table and slide each jigsaw tab into its pocket from the face.\n"
    );
    assert_eq!(files[3].data.len(), 304);

    // 3MF files in a stored zip, with the name made safe for a file name
    let opts = SplitFilesOpts { format: SplitFormat::ThreeMf, name: "My Model! <1>".into(), sheet: true, ..SplitFilesOpts::default() };
    let files = split_files(&rteeth, &opts);
    assert_eq!(
        files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["My Model_ _1_-01.3mf", "My Model_ _1_-02.3mf", "My Model_ _1_-03.3mf", "My Model_ _1_-04.3mf", "assembly.svg", "assembly.txt"]
    );
    for f in &files[..4] {
        assert!(f.data.starts_with(b"PK\x03\x04"), "{} is a zip", f.name);
    }
    // the reference 3MFs are 104560, 78536, 129731 and 105886 bytes (the port's triangulation differs slightly)
    for (f, want) in files[..4].iter().zip([104560i64, 78536, 129731, 105886]) {
        assert!((f.data.len() as i64 - want).abs() <= want / 20, "{}: {} vs {want}", f.name, f.data.len());
    }
    let svg = String::from_utf8(files[4].data.clone()).unwrap();
    assert!(svg.contains("Assembly: 4 pieces"), "svg title");
    assert!((svg.len() as i64 - 228490).abs() <= 2285, "svg length {} vs 228490", svg.len());
    let txt = String::from_utf8(files[5].data.clone()).unwrap();
    assert!(txt.starts_with("Assembly: 4 pieces\n\nPiece 1: 33 × 23 × 30 mm, 18 cm³\n"));
    assert!(txt.ends_with("Each joint carries the same number on both faces. Lay the pieces flat and slide them together along the teeth, or press them straight in from the side.\n"));

    // the stored zip: names inside, the end-of-central-directory record, and the reference's sizes
    let z = split_zip(&rjig, &SplitFilesOpts::default());
    assert!(z.starts_with(b"PK\x03\x04"));
    assert!(z.windows(4).any(|w| w == [0x50, 0x4b, 0x05, 0x06]), "end of central directory");
    for name in ["model-01.stl", "model-02.stl", "assembly.svg", "assembly.txt"] {
        assert!(z.windows(name.len()).any(|w| w == name.as_bytes()), "zip entry {name}");
    }
    assert!((z.len() as i64 - 166839).abs() <= 1668, "zip length {} vs 166839", z.len());
    let z = split_zip(&rjig, &SplitFilesOpts { sheet: false, name: "x/y".into(), ..SplitFilesOpts::default() });
    assert!(z.windows(10).any(|w| w == b"x_y-01.stl"), "zip entry x_y-01.stl");
    assert!(!z.windows(12).any(|w| w == b"assembly.svg"), "no sheet when sheet is false");
    assert!((z.len() as i64 - 96782).abs() <= 967, "zip length {} vs 96782", z.len());
}
