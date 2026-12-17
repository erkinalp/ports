//! `viewports-markupcraft.js`'s pane seed views.

use cc_markup::viewports::*;

#[test]
fn seeds_fit_and_close_ups() {
    let (w, h, vpw, vph) = (800.0, 600.0, 100.0, 80.0);
    let a = seed(0, w, h, vpw, vph);
    assert!((a[0] - 7.1).abs() < 1e-9 && (a[1] - 45.0).abs() < 1e-9 && (a[2] - 16.0).abs() < 1e-9);
    let b = seed(1, w, h, vpw, vph);
    assert!((b[0] - 14.2).abs() < 1e-9 && (b[1] + 665.0).abs() < 1e-9 && (b[2] - 16.0).abs() < 1e-9);
    let r = reseed(2, w, h, vpw, vph);
    assert!(r[2].is_none() && r[0].is_some() && r[3].is_some());
    // a tiny box does not make the fit negative or zero
    let s = seed(0, 10.0, 10.0, vpw, vph);
    assert!(s[0] >= 0.01);
}
