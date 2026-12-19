//! Ported from `modelcraft-v0.14.0/tests/bin/test-modelcraft-freehand.mjs` (Freehand fitting, 0.14 MW.347).

use cc_m3d::freehand::*;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn freehand_fitting() {
    let mut seed: u64 = 12345;
    let mut rnd = || {
        seed = (seed.wrapping_mul(1664525).wrapping_add(1013904223)) % 4294967296;
        (seed as f64) / 4294967296.0 - 0.5
    };
    let mpp = 0.01;
    let mut shake = |p: [f64; 2], px: f64| -> [f64; 2] { [p[0] + rnd() * px * mpp, p[1] + rnd() * px * mpp] };
    let tol5 = smoothing_tol(5.0, mpp);
    let tol1 = smoothing_tol(1.0, mpp);
    let tol10 = smoothing_tol(10.0, mpp);
    assert!(tol1 < tol5 && tol5 < tol10 && (tol1 - 0.015).abs() < 1e-12 && (tol10 - 0.12).abs() < 1e-9);
    assert_eq!(smoothing_tol(99.0, mpp), tol10);
    assert_eq!(smoothing_tol(-3.0, mpp), tol1);
    assert_eq!(smoothing_tol(f64::NAN, mpp), tol5);

    let s_stroke: Vec<[f64; 2]> = (0..400)
        .map(|i| {
            let t = i as f64 / 399.0;
            shake([t * 2.0, (t * std::f64::consts::TAU).sin() * 0.4], 1.2)
        })
        .collect();
    let fs = fit_stroke(&s_stroke, tol5, None, true).expect("an S stroke fits");
    assert_eq!(fs.kind(), "curve");
    assert!(!fs.closed(), "an S stroke is an open curve");
    let fsp = fs.pts();
    assert!(fsp.len() >= 5 && fsp.len() <= 30, "400 became {}", fsp.len());
    assert!(stroke_error(&s_stroke, &fs, None) <= tol5 * 1.5 + 1e-12);
    assert!((fsp[0][0] - s_stroke[0][0]).hypot(fsp[0][1] - s_stroke[0][1]) < tol5 * 2.0);
    let last = *fsp.last().unwrap();
    let slast = *s_stroke.last().unwrap();
    assert!((last[0] - slast[0]).hypot(last[1] - slast[1]) < tol5 * 2.0);

    let lo = fit_stroke(&s_stroke, tol1, None, false).unwrap();
    let hi = fit_stroke(&s_stroke, tol10, None, false).unwrap();
    assert!(lo.pts().len() > fsp.len() && fsp.len() >= hi.pts().len() && lo.pts().len() > hi.pts().len());
    assert!(stroke_error(&s_stroke, &lo, None) < stroke_error(&s_stroke, &hi, None) + 1e-12);

    let l_stroke: Vec<[f64; 2]> = (0..120)
        .map(|i| {
            let t = i as f64 / 119.0;
            shake([t * 3.0, t], 1.2)
        })
        .collect();
    assert_eq!(fit_stroke(&l_stroke, tol5, None, true).unwrap().kind(), "line");
    let l2 = fit_stroke(&l_stroke, tol5, None, true).unwrap();
    let lp = l2.pts();
    assert_eq!(lp.len(), 2);
    assert!((lp[1][0] - 3.0).hypot(lp[1][1] - 1.0) < tol5 * 2.0);
    assert_eq!(fit_stroke(&l_stroke, tol5, None, false).unwrap().kind(), "curve");
    let bent: Vec<[f64; 2]> = (0..120)
        .map(|i| {
            let t = i as f64 / 119.0;
            shake([t * 3.0, if t < 0.5 { 0.0 } else { (t - 0.5) * 3.0 }], 1.2)
        })
        .collect();
    assert_eq!(fit_stroke(&bent, tol5, None, true).unwrap().kind(), "curve");

    let blob: Vec<[f64; 2]> = (0..300)
        .map(|i| {
            let a = (i as f64 / 300.0) * std::f64::consts::TAU;
            shake([a.cos() + 0.25 * (3.0 * a).cos(), a.sin() * 0.6 + 0.12 * (2.0 * a).sin()], 1.2)
        })
        .collect();
    let mut blob_closed = blob.clone();
    blob_closed.push(blob[0]);
    let fb = fit_stroke(&blob_closed, tol5, Some(0.14), true).unwrap();
    assert_eq!(fb.kind(), "curve");
    assert!(fb.closed(), "a stroke that ends at its start is a closed curve");
    assert!(fb.pts().len() >= 4 && fb.pts().len() <= 40);
    assert!(stroke_error(&blob, &fb, None) <= tol5 * 1.5 + 1e-12);
    let near_end = &blob[..290];
    let fe = fit_stroke(near_end, tol5, Some(0.35), false).unwrap();
    assert!(fe.closed(), "ending near the start closes it");
    let far = fit_stroke(&blob[..150], tol5, Some(0.14), false).unwrap();
    assert!(!far.closed(), "ending far does not");
    let round: Vec<[f64; 2]> = (0..200)
        .map(|i| {
            let a = (i as f64 / 200.0) * std::f64::consts::TAU;
            shake([0.8 + 0.5 * a.cos(), 0.3 + 0.5 * a.sin()], 1.2)
        })
        .collect();
    let mut round_closed = round.clone();
    round_closed.push(round[0]);
    let fr = fit_stroke(&round_closed, tol5, Some(0.14), true).unwrap();
    assert_eq!(fr.kind(), "circle");
    if let Fit::Circle { c, r } = fr {
        assert!((r - 0.5).abs() < 0.02 && (c[0] - 0.8).hypot(c[1] - 0.3) < 0.02);
    }
    assert_eq!(fit_stroke(&round_closed, tol5, Some(0.14), false).unwrap().kind(), "curve");
    let ellipse: Vec<[f64; 2]> = (0..200)
        .map(|i| {
            let a = (i as f64 / 200.0) * std::f64::consts::TAU;
            shake([0.8 + 0.8 * a.cos(), 0.3 + 0.35 * a.sin()], 1.2)
        })
        .collect();
    let mut ellipse_closed = ellipse.clone();
    ellipse_closed.push(ellipse[0]);
    assert_eq!(fit_stroke(&ellipse_closed, tol5, Some(0.14), true).unwrap().kind(), "curve");

    assert!(fit_stroke(&[], 0.01, None, true).is_none());
    assert!(fit_stroke(&[[0.0, 0.0]], 0.01, None, true).is_none());
    assert!(fit_stroke(&[[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]], 0.01, None, true).is_none());
    assert!(fit_stroke(&[[0.0, 0.0], [0.001, 0.0], [0.002, 0.001]], tol5, None, true).is_none());
    assert!(fit_stroke(&[[0.0, 0.0], [f64::NAN, 1.0], [1.0, 1.0], [2.0, 0.0]], 0.01, None, false).is_some());
    let huge: Vec<[f64; 2]> = (0..100_000).map(|i| [i as f64 * 0.001, (i as f64 / 3000.0).sin()]).collect();
    let fh = fit_stroke(&huge, 0.01, None, false).unwrap();
    assert!(fh.pts().len() < 300, "a stroke of 100,000 points is reduced ({})", fh.pts().len());

    let (u, v) = plane_basis([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    assert_eq!(u, [1.0, 0.0, 0.0]);
    assert_eq!(v, [0.0, 1.0, 0.0]);
    let (u2, v2) = plane_basis([1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    assert!(u2[0].abs() < 1e-12 && ((u2[0] * u2[0] + u2[1] * u2[1] + u2[2] * u2[2]).sqrt() - 1.0).abs() < 1e-12);
    assert!((u2[0] * v2[0] + u2[1] * v2[1] + u2[2] * v2[2]).abs() < 1e-12);
    let cf = fit_circle(&(0..50).map(|i| [3.0 + 2.0 * (i as f64).cos(), -1.0 + 2.0 * (i as f64).sin()]).collect::<Vec<_>>()).unwrap();
    assert!((cf.1 - 2.0).abs() < 1e-9 && (cf.0[0] - 3.0).abs() < 1e-9 && (cf.0[1] + 1.0).abs() < 1e-9);
    assert!(fit_circle(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0], [3.0, 3.0]]).is_none());
    let lshape = vec![vec![[0.0, 0.0], [4.0, 0.0], [4.0, 1.0], [1.0, 1.0], [1.0, 4.0], [0.0, 4.0]]];
    let ip = interior_point(&lshape);
    assert!((ip[0] > 0.0 && ip[0] < 1.0 && ip[1] > 0.0 && ip[1] < 4.0) || (ip[1] > 0.0 && ip[1] < 1.0 && ip[0] > 0.0 && ip[0] < 4.0));
    let ring =
        interior_point(&[vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], vec![[3.0, 3.0], [7.0, 3.0], [7.0, 7.0], [3.0, 7.0]]]);
    assert!(!(ring[0] > 3.0 && ring[0] < 7.0 && ring[1] > 3.0 && ring[1] < 7.0));

    assert_eq!(clean_settings(&serde_json::Value::Null), Settings { smoothing: 5, pull_up: false, snap: true });
    assert_eq!(
        clean_settings(&serde_json::json!({"smoothing": 9, "pullUp": true, "snap": false, "extra": 1})),
        Settings { smoothing: 9, pull_up: true, snap: false }
    );
    let bad = clean_settings(&serde_json::json!({"smoothing": 99, "pullUp": "yes", "snap": 0}));
    assert_eq!(bad, Settings::default());
    assert_eq!(clean_settings(&serde_json::json!([1, 2])), Settings::default());
    let _ = close;
}
