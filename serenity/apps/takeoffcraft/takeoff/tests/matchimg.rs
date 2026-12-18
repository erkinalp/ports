//! The image parts of `match.js` (toInk, crop, rot90, rotate, blur, trim, templateProblem, integrals, nccPeaks,
//! findSymbol) against values from the JS module run under node.

use cc_takeoff::matchbox::*;

fn r(w: usize, h: usize, data: &[f64]) -> Raster {
    Raster { w, h, data: data.to_vec() }
}
fn close(a: &[f64], b: &[f64], eps: f64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= eps * 1.0f64.max(x.abs()).max(y.abs()))
}

#[test]
fn match_image_helpers_follow_the_js() {
    let rgba = [0u8, 0, 0, 255, 255, 255, 255, 255, 128, 128, 128, 255, 0, 0, 0, 0];
    let ink = to_ink(&rgba, 2, 2);
    assert!(close(&ink.data, &[1.0, 0.0, 0.49803921580314636, 0.0], 1e-12));
    let img = r(5, 5, &[0., 0., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 1., 1., 0., 0., 0., 1., 0., 0., 0., 0., 0., 0., 0.]);
    let tpl = r(3, 3, &[0., 0., 0., 0., 1., 0., 0., 1., 1.]);
    let c = crop(&img, 1.0, 1.0, 3.0, 2.0);
    assert_eq!((c.w, c.h), (3, 2));
    assert_eq!(c.data, vec![1., 0., 0., 1., 1., 1.]);
    let rr = rot90(&tpl);
    assert_eq!((rr.w, rr.h), (3, 3));
    assert_eq!(rr.data, vec![0., 0., 0., 1., 1., 0., 1., 0., 0.]);
    let r45 = rotate(&tpl, 45.0);
    assert_eq!((r45.w, r45.h), (5, 5));
    assert!(close(
        &r45.data,
        &[
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.08578643947839737,
            0.,
            0.,
            0.,
            0.2928932309150696,
            1.0,
            0.08578643947839737,
            0.,
            0.,
            0.5857864618301392,
            0.7928932309150696,
            0.,
            0.,
            0.,
            0.,
            0.3431457579135895,
            0.,
            0.
        ],
        1e-6
    ));
    let b = blur(&img, 1);
    assert!(close(
        &b.data,
        &[
            0.0625, 0.125, 0.0625, 0., 0., 0.1875, 0.4375, 0.375, 0.1875, 0.0625, 0.1875, 0.5625, 0.6875, 0.4375, 0.125, 0.0625, 0.3125,
            0.5, 0.3125, 0.0625, 0., 0.0625, 0.125, 0.0625, 0.
        ],
        1e-12
    ));
    let (tr, ox, oy) = trim(&img, 0.08);
    assert_eq!((tr.w, tr.h, ox, oy), (5, 5, 0, 0));
    assert_eq!(template_problem(&r(2, 2, &[1., 1., 1., 1.])), Some("That box is too small. Draw it around the whole symbol.".into()));
    assert_eq!(template_problem(&r(4, 4, &[0.; 16])), Some("That box is almost empty. Draw it around a symbol.".into()));
    assert_eq!(template_problem(&tpl), Some("That box is too small. Draw it around the whole symbol.".into()));
    assert_eq!(template_problem(&r(4, 4, &[0., 0., 0., 0., 0., 1., 0., 0., 0., 1., 1., 0., 0., 0., 0., 0.])), None);
    let ints = integrals(&img);
    assert_eq!(ints.w, 6);
    assert_eq!(ints.s[35], 5.0);
    assert_eq!(ints.s2[35], 5.0);
    let peaks = ncc_peaks(&img, &tpl, 0.5, 0.02, None, None);
    assert_eq!(peaks.len(), 1);
    assert_eq!((peaks[0].x, peaks[0].y), (0, 0));
    assert!(close(&[peaks[0].score], &[1.0], 1e-9));
    let found = find_symbol(&img, &tpl, &[0.0, 90.0], 0.5, 0, None, None).unwrap_or_default();
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].x, found[0].y, found[0].w, found[0].h, found[0].rot), (0, 0, 3, 3, 0.0));
    assert_eq!((found[1].x, found[1].y, found[1].rot), (2, 1, 90.0));
    assert!(close(&[found[0].score, found[1].score], &[1.0, 1.0], 1e-9));
}
