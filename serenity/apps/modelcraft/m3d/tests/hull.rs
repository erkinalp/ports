//! Ported from `modelcraft-v0.14.0/tests/tools/modelcraft-test/convex-hull.mjs` (Wrap, 0.13 MW.105).

use cc_m3d::hull::{MAX_POINTS, box_tris, hull_tris};
use cc_m3d::vec::P3;
use std::collections::HashMap;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}
fn key(p: P3) -> String {
    format!("{},{},{}", (p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64, (p[2] * 1e6).round() as i64)
}
fn closed(tris: &[[P3; 3]]) -> bool {
    let mut e: HashMap<String, i32> = HashMap::new();
    for t in tris {
        for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let k = format!("{}>{}", key(p), key(q));
            *e.entry(k).or_insert(0) += 1;
        }
    }
    for t in tris {
        for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let k1 = format!("{}>{}", key(p), key(q));
            let k2 = format!("{}>{}", key(q), key(p));
            if e.get(&k1).copied() != Some(1) || e.get(&k2).copied() != Some(1) {
                return false;
            }
        }
    }
    true
}
fn mulberry(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6D2B_79F5);
        let mut t = a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[test]
fn hull_and_box_known_answers() {
    let mut cube_corners: Vec<f64> = Vec::new();
    for x in [0.0, 2.0] {
        for y in [0.0, 2.0] {
            for z in [0.0, 2.0] {
                cube_corners.extend_from_slice(&[x, y, z]);
            }
        }
    }
    let mut cube = cube_corners.clone();
    cube.extend_from_slice(&[
        1.0, 1.0, 1.0, 0.5, 0.5, 0.5, 1.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.0,
        0.0, 0.0, 1.0, 0.0, 2.0, 2.0, 1.0, 0.3, 0.9, 2.0, 2.0, 2.0, 2.0,
    ]);
    let mut r = hull_tris(&cube, None);
    assert!(r.ok && r.tris.len() == 12 && r.stats.triangles == 12, "cube with extra points: 12 triangles");
    assert!(r.ok && r.stats.points_on_hull == 8, "cube: 8 corners ({})", r.stats.points_on_hull);
    assert!(r.ok && close(r.stats.volume, 8.0, 1e-9) && closed(&r.tris), "cube: volume 8, closed");
    assert!(r.ok && r.stats.size.iter().all(|v| close(*v, 2.0, 1e-12)), "cube: size 2 2 2");

    let mut edge_first = vec![1.0, 0.0, 0.0];
    edge_first.extend_from_slice(&cube_corners);
    r = hull_tris(&edge_first, None);
    assert!(r.ok && r.tris.len() == 12 && r.stats.points_on_hull == 8, "a point on an edge is not a corner");

    r = hull_tris(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], None);
    assert!(r.ok && r.tris.len() == 4 && close(r.stats.volume, 1.0 / 6.0, 1e-12) && closed(&r.tris), "tetrahedron");

    let mut rnd = mulberry(12345);
    let mut pts: Vec<f64> = Vec::new();
    for _ in 0..2000 {
        pts.extend_from_slice(&[rnd() * 10.0 - 5.0, rnd() * 6.0 - 3.0, rnd() * 4.0]);
    }
    r = hull_tris(&pts, None);
    assert!(r.ok && closed(&r.tris) && r.stats.volume > 0.0, "2000 random points: closed, positive volume");
    if r.ok {
        let mut inside = true;
        let eps = 1e-7 * 15.0;
        for tri in &r.tris {
            let a = tri[0];
            let u = [tri[1][0] - a[0], tri[1][1] - a[1], tri[1][2] - a[2]];
            let v = [tri[2][0] - a[0], tri[2][1] - a[1], tri[2][2] - a[2]];
            let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            n = [n[0] / l, n[1] / l, n[2] / l];
            let d = n[0] * a[0] + n[1] * a[1] + n[2] * a[2];
            let mut i = 0;
            while i + 2 < pts.len() {
                if n[0] * pts[i] + n[1] * pts[i + 1] + n[2] * pts[i + 2] - d > eps {
                    inside = false;
                    break;
                }
                i += 3;
            }
        }
        assert!(inside, "every input point inside or on the hull");
    }

    // sphere and cylinder
    let mut sp: Vec<f64> = Vec::new();
    let (n, m) = (24usize, 48usize);
    for i in 0..=n {
        for j in 0..m {
            let th = std::f64::consts::PI * (i as f64) / (n as f64);
            let ph = 2.0 * std::f64::consts::PI * (j as f64) / (m as f64);
            sp.extend_from_slice(&[th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos()]);
        }
    }
    r = hull_tris(&sp, None);
    assert!(r.ok && (r.stats.volume / (4.0 / 3.0 * std::f64::consts::PI) - 1.0).abs() < 0.01 && closed(&r.tris), "sphere volume within 1%");
    let mut cy: Vec<f64> = Vec::new();
    for j in 0..96 {
        let ph = 2.0 * std::f64::consts::PI * (j as f64) / 96.0;
        for z in [0.0, 3.0] {
            cy.extend_from_slice(&[2.0 * ph.cos(), 2.0 * ph.sin(), z]);
        }
    }
    cy.extend_from_slice(&[0.0, 0.0, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0, 1.0, 0.0, 0.0]);
    r = hull_tris(&cy, None);
    assert!(
        r.ok && (r.stats.volume / (std::f64::consts::PI * 4.0 * 3.0) - 1.0).abs() < 0.01 && closed(&r.tris),
        "cylinder volume within 1%"
    );
    assert!(r.ok && r.stats.triangles == 2 * 94 + 96 * 2, "cylinder: both ends one fan of 94, 192 for the side ({})", r.stats.triangles);
    let mut dome = cy.clone();
    for i in 0..=n {
        for j in 0..m {
            let th = std::f64::consts::PI * (i as f64) / (n as f64);
            let ph = 2.0 * std::f64::consts::PI * (j as f64) / (m as f64);
            dome.extend_from_slice(&[1.5 * th.sin() * ph.cos(), 1.5 * th.sin() * ph.sin(), 3.0 + 1.5 * th.cos()]);
        }
    }
    r = hull_tris(&dome, None);
    assert!(r.ok && r.stats.size[2] > 4.49 && r.stats.size[2] < 4.51 && closed(&r.tris), "sphere sunk in a cylinder: height 4.5");

    // refusals
    assert_eq!(hull_tris(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.5, 0.0], None).code, Some("flat"));
    assert_eq!(hull_tris(&[0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0], None).code, Some("line"));
    assert_eq!(hull_tris(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0], None).code, Some("point"));
    assert_eq!(hull_tris(&[], None).code, Some("empty"));
    let mut many = vec![0.0; 3 * (MAX_POINTS + 1)];
    for i in 0..=MAX_POINTS {
        if let Some(s) = many.get_mut(3 * i) {
            *s = i as f64;
        }
        if let Some(s) = many.get_mut(3 * i + 1) {
            *s = ((i * 7) % 13) as f64;
        }
        if let Some(s) = many.get_mut(3 * i + 2) {
            *s = ((i * 3) % 5) as f64;
        }
    }
    assert_eq!(hull_tris(&many, None).code, Some("too-many"), "over MAX_POINTS: too-many");

    // welding
    let mut dup = cube_corners.clone();
    dup.extend_from_slice(&cube_corners);
    dup.extend(cube_corners.iter().map(|v| v + 1e-12));
    r = hull_tris(&dup, None);
    assert!(r.ok && r.stats.points_welded == 8 && r.stats.points_in == 24, "equal points are welded (24 in, 8 kept)");

    // box
    let mut b = box_tris(&[0.0, 0.0, 0.0, 3.0, 1.0, 2.0, 1.0, 1.0, 1.0], 0.0);
    assert!(b.ok && b.tris.len() == 12 && close(b.stats.volume, 6.0, 1e-12) && closed(&b.tris), "box: 12 triangles, volume 6, closed");
    b = box_tris(&[0.0, 0.0, 0.0, 3.0, 1.0, 2.0], 2.0);
    assert!(
        b.ok && close(b.stats.size[0], 7.0, 1e-12)
            && close(b.stats.size[1], 5.0, 1e-12)
            && close(b.stats.size[2], 6.0, 1e-12)
            && close(b.stats.volume, 210.0, 1e-9),
        "box with margin 2"
    );
    assert_eq!(box_tris(&[0.0, 0.0, 0.0, 3.0, 1.0, 0.0], 0.0).code, Some("flat"));
    assert!(box_tris(&[0.0, 0.0, 0.0, 3.0, 1.0, 0.0], 1.0).ok);
}
