//! `viewports-takeoffcraft.js`'s pane size, boxes, seeds and state.

use cc_takeoff::viewports::*;

#[test]
fn geometry_and_seeds_follow_the_js() {
    let (w, h) = pane_size(800.0, 600.0);
    assert_eq!((w, h), (398.0, 298.0));
    let r = pane_rects(800.0, 600.0);
    assert_eq!(r[0], (0.0, 0.0, 398.0, 298.0));
    assert_eq!(r[3], (402.0, 302.0, 398.0, 298.0));
    let (w, h) = pane_size(1.0, 1.0);
    assert_eq!((w, h), (1.0, 1.0));
    let a = seed(0, 398.0, 298.0, 100.0, 80.0);
    assert!((a[0] - 3.325).abs() < 1e-9 && (a[1] - 32.75).abs() < 1e-9 && (a[2] - 16.0).abs() < 1e-9);
}
