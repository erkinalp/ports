//! split08.mjs (0.8 SU.929): the grid that fits a bed and its planes, ported from print-split.js.

use cc_io_m3d::print_split::{grid_for_bed, grid_planes};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9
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
