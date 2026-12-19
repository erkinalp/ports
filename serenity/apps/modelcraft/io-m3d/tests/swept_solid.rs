//! swept-solid.mjs (0.14 MW.122): the straight slide of a closed solid, ported from the JS test.

use cc_io_m3d::swept::{is_closed, slide_solid, turn_solid, turn_steps};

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

#[test]
fn turn_solid_cases() {
    let cube = box_tris([0.0, 0.0, 0.0], [20.0 * MM, 20.0 * MM, 20.0 * MM]);
    let want = 20.0 * (400.0 + 200.0 * core::f64::consts::PI);
    let r = turn_solid(&cube, [0.0; 3], [0.0, 0.0, 1.0], 90.0, 1e-4).unwrap();
    assert!(is_closed(&r.tris), "turn 90: closed");
    let rmax = 20.0 * core::f64::consts::SQRT_2;
    let n = ((core::f64::consts::FRAC_PI_2) / (2.0 * (1.0 - 0.1 / rmax).acos())).ceil() as usize;
    assert!(r.steps == n && n == 10, "turn 90: {} steps by the sagitta rule ({n})", r.steps);
    let gap_mm = r.gap / MM;
    assert!(gap_mm <= 0.1 && gap_mm > 0.05, "turn 90: gap reached {gap_mm} mm");
    let v_mm3 = r.volume / (MM * MM * MM);
    assert!((v_mm3 - want).abs() < want * 0.01 && v_mm3 < want, "turn 90: {v_mm3} mm3, hand value {want}");
    let f = turn_solid(&cube, [0.0; 3], [0.0, 0.0, 1.0], 90.0, 0.01 * MM).unwrap();
    assert!(
        f.steps > r.steps
            && f.gap <= 0.01 * MM
            && (f.volume / (MM * MM * MM) - want).abs() < (v_mm3 - want).abs() / 5.0
            && is_closed(&f.tris),
        "gap 0.01: {} steps",
        f.steps
    );
    let neg = turn_solid(&cube, [0.0; 3], [0.0, 0.0, 1.0], -90.0, 1e-4).unwrap();
    assert!((neg.volume - r.volume).abs() < 1.0 * MM * MM * MM, "turn -90: same volume");
    for dir in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        let q = turn_solid(&cube, [0.0; 3], dir, 90.0, 1e-4).unwrap();
        assert!(is_closed(&q.tris) && (q.volume - r.volume).abs() < 1.0 * MM * MM * MM, "turn about {dir:?}: same volume");
    }
    // a full turn: a ring
    let board = box_tris([20.0 * MM, -10.0 * MM, 0.0], [40.0 * MM, 10.0 * MM, 20.0 * MM]);
    let full = turn_solid(&board, [0.0; 3], [0.0, 0.0, 1.0], 360.0, 1e-4).unwrap();
    let r1 = (40.0_f64 * 40.0 + 10.0 * 10.0).sqrt();
    let ring = core::f64::consts::PI * ((r1 * MM) * (r1 * MM) - (20.0 * MM) * (20.0 * MM)) * 20.0 * MM;
    assert!(is_closed(&full.tris) && (full.volume - ring).abs() < ring * 0.01, "turn 360: ring {}, hand value {ring}", full.volume);
    // step rule
    let cap = turn_steps(10.0, 360.0, 1e-9);
    assert!(
        cap.steps == 360 && cap.gap > 1e-9 && (cap.gap - 10.0 * (1.0 - (core::f64::consts::PI / 360.0).cos())).abs() < 1e-12,
        "steps capped at 360"
    );
    assert!(turn_steps(0.01, 90.0, 1.0).steps == 2, "a very loose gap still steps at most 45 degrees");
    // guards
    assert_eq!(turn_solid(&cube, [0.0; 3], [0.0, 0.0, 1.0], 0.0, 1e-4).err(), Some("zero-turn"));
    assert_eq!(turn_solid(&cube, [0.0; 3], [0.0; 3], 90.0, 1e-4).err(), Some("axis"));
    assert_eq!(turn_solid(&cube[2..], [0.0; 3], [0.0, 0.0, 1.0], 90.0, 1e-4).err(), Some("not-solid"));
}

#[test]
fn sweep_tidy_helpers() {
    // widen opens a flat triangle by moving its middle corner
    let mut q = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 0.0, 0.0]];
    cc_io_m3d::swept::widen(&mut q, &[[0, 1, 2]]);
    let a = q[0];
    let b = q[1];
    let c = q[2];
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let area2 = (u[1] * v[2] - u[2] * v[1]).powi(2) + (u[2] * v[0] - u[0] * v[2]).powi(2) + (u[0] * v[1] - u[1] * v[0]).powi(2);
    assert!(area2.sqrt() > 3e-12, "widen gives the flat triangle area");
    // solid_shells drops a shell thinner than a micrometre
    let mut p: Vec<[f64; 3]> = Vec::new();
    let mut t: Vec<[usize; 3]> = Vec::new();
    let push_cube = |p: &mut Vec<[f64; 3]>, t: &mut Vec<[usize; 3]>, s: f64, off: f64| {
        let base = p.len();
        let sy = if off > 0.0 { 1e-12 } else { s };
        p.extend([
            [off, 0.0, 0.0],
            [off + s, 0.0, 0.0],
            [off + s, sy, 0.0],
            [off, sy, 0.0],
            [off, 0.0, s],
            [off + s, 0.0, s],
            [off + s, sy, s],
            [off, sy, s],
        ]);
        let b = base;
        for tri in [
            [0, 3, 2],
            [0, 2, 1],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [2, 3, 7],
            [2, 7, 6],
            [1, 2, 6],
            [1, 6, 5],
            [3, 0, 4],
            [3, 4, 7],
        ] {
            t.push([b + tri[0], b + tri[1], b + tri[2]]);
        }
    };
    push_cube(&mut p, &mut t, 0.02, 0.0);
    push_cube(&mut p, &mut t, 0.02, 1e-12);
    assert_eq!(t.len(), 24);
    let kept = cc_io_m3d::swept::solid_shells(&p, &t);
    assert_eq!(kept.len(), 12, "the very thin duplicate shell is dropped");
    // tidy leaves a clean cube's triangles alone (12)
    let tidy = cc_io_m3d::swept::tidy(&p[..8], &t[..12]);
    assert_eq!(tidy.len(), 12, "tidy keeps a clean box");
}
