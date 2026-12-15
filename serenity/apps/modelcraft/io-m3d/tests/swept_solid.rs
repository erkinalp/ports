//! swept-solid.mjs (0.14 MW.122): the straight slide of a closed solid, ported from the JS test.

use cc_io_m3d::swept::{is_closed, slide_solid};

type Tri = [[f64; 3]; 3];
const MM: f64 = 0.001;

fn box_tris(lo: [f64; 3], hi: [f64; 3]) -> Vec<Tri> {
    let v = |x: f64, y: f64, z: f64| [x, y, z];
    let vtx = [
        v(lo[0], lo[1], lo[2]),
        v(hi[0], lo[1], lo[2]),
        v(hi[0], hi[1], lo[2]),
        v(lo[0], hi[1], lo[2]),
        v(lo[0], lo[1], hi[2]),
        v(hi[0], lo[1], hi[2]),
        v(hi[0], hi[1], hi[2]),
        v(lo[0], hi[1], hi[2]),
    ];
    let q = |a: usize, b: usize, c: usize, d: usize| vec![[vtx[a], vtx[b], vtx[c]], [vtx[a], vtx[c], vtx[d]]];
    let mut t = Vec::new();
    t.extend(q(0, 3, 2, 1));
    t.extend(q(4, 5, 6, 7));
    t.extend(q(0, 1, 5, 4));
    t.extend(q(2, 3, 7, 6));
    t.extend(q(1, 2, 6, 5));
    t.extend(q(3, 0, 4, 7));
    t
}

fn size(tris: &[Tri]) -> [f64; 3] {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in tris {
        for p in t {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    [0, 1, 2].map(|k| (hi[k] - lo[k]) / MM)
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn slide_solid_cases() {
    let cube = box_tris([0.0, 0.0, 0.0], [20.0 * MM, 20.0 * MM, 20.0 * MM]);
    // 1: slid 30 along X
    let r = slide_solid(&cube, [30.0 * MM, 0.0, 0.0]).unwrap();
    assert!(is_closed(&r.tris), "slide 30 X: closed");
    let s = size(&r.tris);
    assert!(close(s[0], 50.0, 1.0) && close(s[1], 20.0, 1.0) && close(s[2], 20.0, 1.0), "slide 30 X: 50 x 20 x 20, {s:?}");
    assert!(close(r.volume / (MM * MM * MM), 20000.0, 1.0), "slide 30 X volume");
    // 2: slid by (30, 30, 0): a six-sided prism
    let r = slide_solid(&cube, [30.0 * MM, 30.0 * MM, 0.0]).unwrap();
    assert!(is_closed(&r.tris) && close(r.volume / (MM * MM * MM), 32000.0, 1.0), "slide (30, 30, 0) volume");
    let corners: Vec<String> = r
        .tris
        .iter()
        .flat_map(|t| t.iter())
        .filter(|p| p[2].abs() < 1e-6)
        .map(|p| format!("{},{},{}", (p[0] / MM).round() as i64, (p[1] / MM).round() as i64, (p[2] / MM).round() as i64))
        .collect();
    for k in ["0,0,0", "20,0,0", "50,30,0", "50,50,0", "30,50,0", "0,20,0"] {
        assert!(corners.iter().any(|c| c == k), "slide (30, 30, 0): corner {k}");
    }
    assert!(!corners.iter().any(|c| c == "50,0,0" || c == "0,50,0"), "not the bounding box");
    // a negative and a slanted slide
    let r = slide_solid(&cube, [-30.0 * MM, 0.0, 0.0]).unwrap();
    assert!(close(r.volume / (MM * MM * MM), 20000.0, 1.0), "slide -30 X: same volume");
    let r = slide_solid(&cube, [10.0 * MM, 20.0 * MM, 30.0 * MM]).unwrap();
    assert!(is_closed(&r.tris) && close(r.volume / (MM * MM * MM), 8000.0 + 400.0 * 60.0, 1.0), "slide (10, 20, 30)");
    // short slide (overlapping ends)
    let r = slide_solid(&cube, [5.0 * MM, 0.0, 0.0]).unwrap();
    assert!(close(r.volume / (MM * MM * MM), 10000.0, 1.0), "slide 5 X: 25 x 20 x 20");
    // 3: an L (prism over the L outline) slid along X: the notch stays
    let prism = |pts: &[[f64; 2]], h: f64| -> Vec<Tri> {
        let mut out: Vec<Tri> = Vec::new();
        let p = |q: [f64; 2], z: f64| [q[0] * MM, q[1] * MM, z * MM];
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            out.push([p(a, 0.0), p(b, 0.0), p(b, h)]);
            out.push([p(a, 0.0), p(b, h), p(a, h)]);
        }
        for i in 1..pts.len() - 1 {
            out.push([p(pts[0], h), p(pts[i], h), p(pts[i + 1], h)]);
            out.push([p(pts[0], 0.0), p(pts[i + 1], 0.0), p(pts[i], 0.0)]);
        }
        out
    };
    let l = prism(&[[0.0, 0.0], [40.0, 0.0], [40.0, 10.0], [10.0, 10.0], [10.0, 40.0], [0.0, 40.0]], 5.0);
    let r = slide_solid(&l, [10.0 * MM, 0.0, 0.0]).unwrap();
    let want = (700.0 + 40.0 * 10.0) * 5.0;
    assert!(is_closed(&r.tris) && close(r.volume / (MM * MM * MM), want, 1.0), "L slid 10: {}, want {want}", r.volume / (MM * MM * MM));
    assert!(r.volume / (MM * MM * MM) < 50.0 * 40.0 * 5.0 - 1000.0, "L slid 10: not the bounding box");
    // guards
    assert_eq!(slide_solid(&cube, [0.0, 0.0, 0.0]).err(), Some("zero-slide"));
    assert_eq!(slide_solid(&cube[2..], [0.03, 0.0, 0.0]).err(), Some("not-solid"));
    let mut many = Vec::new();
    for _ in 0..60001 {
        many.extend(cube.iter().copied());
    }
    assert_eq!(slide_solid(&many, [0.03, 0.0, 0.0]).err(), Some("too-fine"));
    // an inside-out copy comes right
    let flipped: Vec<Tri> = cube.iter().map(|t| [t[0], t[2], t[1]]).collect();
    let r = slide_solid(&flipped, [30.0 * MM, 0.0, 0.0]).unwrap();
    assert!(is_closed(&r.tris) && close(r.volume / (MM * MM * MM), 20000.0, 1.0), "inside-out cube slid");
}
