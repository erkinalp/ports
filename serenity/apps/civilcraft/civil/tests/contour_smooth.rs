//! cc-civil's `contour-smooth.js`: none is exactly the traced lines; light / strong keep every triangle-edge corner
//! in order, add points along the curves, keep every point on the surface within the band, and flatten the mean turn.
//! No node oracle is used because tin.js needs the delaunator package that is not installed in the JS checkout; the
//! guarantees of the JS test (test-civilcraft-contour-smooth.mjs) are checked on a synthetic curved TIN instead.

use cc_civil::contour_smooth as cs;
use cc_civil::tin::{Contour, ZPt, build_surface};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}

fn curved() -> cc_civil::tin::Surface {
    let mut pts = Vec::new();
    for j in 0..=10 {
        for i in 0..=10 {
            let x = i as f64 * 10.0;
            let y = j as f64 * 10.0;
            pts.push(ZPt { x, y, z: Some(100.0 + 0.002 * x * x + 0.001 * x * y + 0.05 * y) });
        }
    }
    build_surface(&pts, &[], None, 0.0).surface.expect("surface")
}

fn same(a: &Contour, b: &Contour) -> bool {
    a.z == b.z
        && a.closed == b.closed
        && a.pts.len() == b.pts.len()
        && a.pts.iter().zip(b.pts.iter()).all(|(p, q)| p.x == q.x && p.y == q.y)
}

fn turning(lines: &[Contour]) -> (f64, usize) {
    let mut sum = 0.0;
    let mut n = 0usize;
    for l in lines {
        for w in l.pts.windows(3) {
            let [a, b, c] = w else { continue };
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            let (vx, vy) = (c.x - b.x, c.y - b.y);
            if ux.hypot(uy) < 1e-6 || vx.hypot(vy) < 1e-6 {
                continue;
            }
            sum += (ux * vy - uy * vx).atan2(ux * vx + uy * vy).abs();
            n += 1;
        }
    }
    (if n > 0 { sum / n as f64 } else { 0.0 }, n)
}

#[test]
fn levels_and_none() {
    assert!(cs::level_of("none").is_none());
    assert!(cs::level_of("toString").is_none());
    let l = cs::level_of("light").expect("light");
    let s = cs::level_of("strong").expect("strong");
    near(l.handle, 1.0 / 6.0, 1e-15, "light handle");
    near(l.band, 0.10, 1e-15, "light band");
    near(s.handle, 1.0 / 3.0, 1e-15, "strong handle");
    near(s.band, 0.25, 1e-15, "strong band");
    assert!(l.band < 0.5 && s.band < 0.5);
    let surf = curved();
    let raw = surf.contours(1.0, 0.0, 2000.0).expect("contours");
    assert!(raw.len() > 5, "{} lines", raw.len());
    let none = cs::smooth_contours(&surf, 1.0, "none", 0.0, 2000.0).expect("contours");
    assert!(none.len() == raw.len() && none.iter().zip(raw.iter()).all(|(a, b)| same(a, b)), "none is exactly the traced lines");
    let unknown = cs::smooth_contours(&surf, 1.0, "toString", 0.0, 2000.0).expect("contours");
    assert!(unknown.iter().zip(raw.iter()).all(|(a, b)| same(a, b)), "an unknown level is none");
    let default = cs::smooth_contours(&surf, 1.0, "", 0.0, 2000.0).expect("contours");
    assert!(default.iter().zip(raw.iter()).all(|(a, b)| same(a, b)), "no level is none");
}

#[test]
fn light_and_strong_keep_the_guarantees() {
    let surf = curved();
    let raw = surf.contours(1.0, 0.0, 2000.0).expect("contours");
    let (raw_turn, raw_n) = turning(&raw);
    assert!(raw_n > 0);
    for (level, band) in [("light", 0.10), ("strong", 0.25)] {
        let sm = cs::smooth_contours(&surf, 1.0, level, 0.0, 2000.0).expect("contours");
        assert_eq!(sm.len(), raw.len(), "{level}: same lines");
        let mut added = 0usize;
        for (l, r) in sm.iter().zip(raw.iter()) {
            assert_eq!(l.z, r.z, "{level}: same elevation");
            assert_eq!(l.closed, r.closed, "{level}: same closed flag");
            // every corner on a triangle edge is still there, in order
            let mut k = 0usize;
            for p in &l.pts {
                if let Some(q) = r.pts.get(k)
                    && (p.x - q.x).abs() < 1e-9
                    && (p.y - q.y).abs() < 1e-9
                {
                    k += 1;
                }
            }
            assert_eq!(k, r.pts.len(), "{level}: every corner kept in order");
            added += l.pts.len().saturating_sub(r.pts.len());
            for p in &l.pts {
                let z = surf.elevation_at(p.x, p.y, 1e-6).unwrap_or(f64::NAN);
                assert!(z.is_finite(), "{level}: a smoothed point is on the surface");
                assert!((z - l.z).abs() / 1.0 <= band + 1e-6, "{level}: within {band} of the interval of its contour (dz {})", z - l.z);
            }
        }
        assert!(added > 0, "{level}: points added along the curves ({added})");
        let (turn, _) = turning(&sm);
        assert!(turn < raw_turn, "{level}: smoother: mean turn {turn:.5} against {raw_turn:.5}");
    }
    // a straight plane has straight contours: no handle is inside a triangle off the line, so nothing is added
    let mut flat = Vec::new();
    for j in 0..=10 {
        for i in 0..=10 {
            flat.push(ZPt { x: i as f64 * 10.0, y: j as f64 * 10.0, z: Some(100.0 + 0.1 * i as f64 + 0.05 * j as f64) });
        }
    }
    let s2 = build_surface(&flat, &[], None, 0.0).surface.expect("plane");
    let r2 = s2.contours(1.0, 0.0, 2000.0).expect("contours");
    let sm2 = cs::smooth_contours(&s2, 1.0, "strong", 0.0, 2000.0).expect("contours");
    assert!(sm2.iter().zip(r2.iter()).all(|(a, b)| a.pts.len() == b.pts.len()), "straight contours stay straight");
}
