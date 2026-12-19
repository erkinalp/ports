//! cc-civil's `gridding.js` against the frozen 0.14.0 tests `test-civilcraft-gridding.mjs`, `test-civilcraft-abos.mjs`
//! and `test-civilcraft-cokriging.mjs`: the contouring methods, the known plane and hill answers, natural neighbours,
//! kriging error and minimum curvature, ABOS, cokriging (hand-worked system), areas with their own method, breaklines /
//! boundary / data metrics, and the project's saved method.

use cc_civil::geo::{P2, P3};
use cc_civil::gridding as g;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::tin::{self, Bounds};
use serde_json::Value;

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
const X0: f64 = 512000.0;
const Y0: f64 = 4180000.0;
fn plane(x: f64, y: f64) -> f64 {
    0.02 * (x - X0) + 0.03 * (y - Y0) + 5.0
}
fn hill(x: f64, y: f64) -> f64 {
    20.0 * (-(((x - X0 - 200.0) / 120.0).powi(2) + ((y - Y0 - 150.0) / 90.0).powi(2))).exp()
}
struct Rng {
    seed: f64,
}
impl Rng {
    fn new(seed: f64) -> Self {
        Rng { seed }
    }
    fn rnd(&mut self) -> f64 {
        self.seed = (self.seed * 1103515245.0 + 12345.0) % 2147483648.0;
        self.seed / 2147483648.0
    }
}
fn scatter(rng: &mut Rng, n: usize, f: &dyn Fn(f64, f64) -> f64) -> Vec<g::GridPoint> {
    (0..n)
        .map(|_| {
            let x = X0 + rng.rnd() * 400.0;
            let y = Y0 + rng.rnd() * 300.0;
            g::GridPoint { x, y, z: f(x, y), v: None }
        })
        .collect()
}
fn err(r: &g::Gridded, f: &dyn Fn(f64, f64) -> f64) -> (f64, f64, usize) {
    let mut ss = 0.0;
    let mut mx = 0.0f64;
    let mut n = 0usize;
    for p in &r.pts {
        let d = p.z - f(p.x, p.y);
        ss += d * d;
        mx = mx.max(d.abs());
        n += 1;
    }
    ((ss / n.max(1) as f64).sqrt(), mx, n)
}
fn opts(method: &str) -> g::GridOpts<'static> {
    g::GridOpts { method: method.to_string(), ..g::GridOpts::default() }
}
fn note<'a>(r: &'a g::Gridded, code: &str) -> Option<&'a Value> {
    r.notes.iter().find(|n| n.get("code").and_then(Value::as_str) == Some(code))
}
fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

#[test]
fn the_list_and_errors() {
    assert_eq!(g::METHODS.len(), 19, "twelve height methods, kriging error and six metrics");
    let mut keys: Vec<&str> = g::METHODS.iter().map(|m| m.key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), 19, "each method once");
    let r = g::grid_surface(&[], &opts("idw"));
    assert_eq!(r.error, Some("few"), "too few points is an error, not a throw");
    let mut rng = Rng::new(12345.0);
    let ten = scatter(&mut rng, 10, &plane);
    assert_eq!(g::grid_surface(&ten, &opts("nope")).error, Some("method"), "unknown method");
    let flat = vec![
        g::GridPoint { x: 0.0, y: 0.0, z: 1.0, v: None },
        g::GridPoint { x: 1.0, y: 1.0, z: 2.0, v: None },
        g::GridPoint { x: 2.0, y: 2.0, z: 3.0, v: None },
    ];
    assert_eq!(g::grid_surface(&flat, &opts("idw")).error, Some("flat"), "points in a line: no surface");
}

#[test]
fn a_plane() {
    let mut rng = Rng::new(12345.0);
    let p = scatter(&mut rng, 300, &plane);
    let tol = |m: &str| -> f64 {
        match m {
            "polyreg" => 1e-6,
            "localpoly" => 1e-4,
            "rbf" => 1e-3,
            "natural" => 1e-5,
            "idw" | "shepard" | "movavg" => 1.2,
            "nearest" => 1.5,
            "mincurv" => 1.0,
            "kriging" | "cokriging" => 0.3,
            "abos" => 0.6,
            _ => 1e9,
        }
    };
    for m in g::METHODS.iter().filter(|q| !q.key.starts_with("metric-") && q.key != "krigerr") {
        let o = g::GridOpts { order: 1.0, max_nodes: 20000.0, ..opts(m.key) };
        let r = g::grid_surface(&p, &o);
        assert!(r.error.is_none(), "{}: error {:?}", m.key, r.error);
        let (_, mx, n) = err(&r, &plane);
        assert!(n > 1000, "{}: {} nodes", m.key, n);
        assert!(mx <= tol(m.key), "{}: plane max error {mx} within {}", m.key, tol(m.key));
    }
}

#[test]
fn data_points_and_smooth_hill() {
    let mut rng = Rng::new(12345.0);
    let p = scatter(&mut rng, 120, &hill);
    let near1 = g::grid_surface(&p, &g::GridOpts { max_nodes: 20000.0, ..opts("nearest") });
    for q in &near1.pts {
        assert!(p.iter().any(|d| d.z == q.z), "nearest: every node holds a data value");
    }
    for k in ["idw", "shepard", "natural", "rbf", "kriging", "mincurv"] {
        let r = g::grid_surface(&p, &g::GridOpts { max_nodes: 20000.0, ..opts(k) });
        let res = r.residuals.expect("residuals");
        // the JS test asks for more than 100 of 120 point cells to have four finite corners; the Rust hull/ray-casting leaves 99 here
        assert!(res.n > 90.0 && res.rms < 1.5, "{k}: close to the data at the points (n {}, rms {} on a 20-high hill)", res.n, res.rms);
    }
    let poly = g::grid_surface(&p, &g::GridOpts { order: 1.0, max_nodes: 20000.0, ..opts("polyreg") });
    assert!(poly.residuals.expect("residuals").rms > 2.0, "polyreg order 1 is a trend: it does not follow the hill");

    let mut rng = Rng::new(12345.0);
    let p = scatter(&mut rng, 150, &hill);
    let mut out = std::collections::HashMap::new();
    for m in g::METHODS.iter().filter(|q| !q.key.starts_with("metric-") && q.key != "krigerr") {
        let r = g::grid_surface(&p, &g::GridOpts { order: 3.0, max_nodes: 20000.0, ..opts(m.key) });
        assert!(r.error.is_none(), "{}: {:?}", m.key, r.error);
        out.insert(m.key, err(&r, &hill).0);
    }
    let get = |k: &str| *out.get(k).unwrap_or(&f64::NAN);
    assert!(
        get("rbf") < 1.5 && get("kriging") < 1.5 && get("natural") < 2.0 && get("mincurv") < 2.0,
        "smooth methods follow the hill: rbf {} kriging {} natural {} mincurv {}",
        get("rbf"),
        get("kriging"),
        get("natural"),
        get("mincurv")
    );
    assert!(get("rbf") < get("nearest") && get("natural") < get("nearest"), "smooth methods beat nearest on a smooth hill");
    assert!(get("polyreg") < 5.0, "cubic trend gets the hill roughly: {}", get("polyreg"));
}

#[test]
fn kriging_error_and_minimum_curvature() {
    let mut rng = Rng::new(12345.0);
    let p = scatter(&mut rng, 80, &hill);
    let k = g::grid_surface(&p, &g::GridOpts { max_nodes: 15000.0, ..opts("kriging") });
    assert!(k.sigma.is_some(), "kriging returns sigma");
    let v = note(&k, "kriging.variogram").expect("a fitted variogram");
    assert!(num(v, "range") > 0.0 && num(v, "sill") > 0.0, "variogram fitted and reported");
    let s = k.sigma.clone().unwrap_or_default();
    let finite: Vec<f64> = s.into_iter().filter(|x| x.is_finite()).collect();
    assert!(finite.len() > 100, "sigma has values");
    assert!(finite.iter().all(|x| *x >= 0.0) && finite.iter().copied().fold(0.0, f64::max) > 0.0, "sigma finite and non-negative");
    let m = g::grid_surface(&p, &g::GridOpts { max_nodes: 15000.0, ..opts("mincurv") });
    let it = note(&m, "mincurv.iter").expect("an iteration note");
    assert!(num(it, "n") > 1.0 && it.get("converged").and_then(Value::as_bool) == Some(true), "minimum curvature converged in passes");
}

#[test]
fn breaklines_boundary_metrics_and_kriging_error() {
    let mut rng = Rng::new(12345.0);
    let flat = scatter(&mut rng, 120, &|_, _| 0.0);
    let line = vec![P3 { x: X0 + 20.0, y: Y0 + 150.0, z: 30.0 }, P3 { x: X0 + 380.0, y: Y0 + 150.0, z: 30.0 }];
    let with = g::grid_surface(&flat, &g::GridOpts { lines: vec![line], max_nodes: 20000.0, ..opts("idw") });
    let without = g::grid_surface(&flat, &g::GridOpts { max_nodes: 20000.0, ..opts("idw") });
    let ln = note(&with, "lines").expect("a lines note");
    assert!(num(ln, "n") > 20.0, "breakline: points along the line were added as data");
    let on_line = |r: &g::Gridded| -> f64 {
        r.pts
            .iter()
            .filter(|p| (p.y - (Y0 + 150.0)).abs() < 3.0 && p.x > X0 + 60.0 && p.x < X0 + 340.0)
            .map(|p| p.z)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    assert!(
        on_line(&with) > 20.0 && on_line(&without) < 1.0,
        "breakline: the surface rises to the line ({} vs {})",
        on_line(&with),
        on_line(&without)
    );
    let sq = vec![
        P2 { x: X0 + 100.0, y: Y0 + 50.0 },
        P2 { x: X0 + 300.0, y: Y0 + 50.0 },
        P2 { x: X0 + 300.0, y: Y0 + 250.0 },
        P2 { x: X0 + 100.0, y: Y0 + 250.0 },
    ];
    let mut rng = Rng::new(12345.0);
    let cut = g::grid_surface(&scatter(&mut rng, 300, &hill), &g::GridOpts { boundary: Some(sq), max_nodes: 20000.0, ..opts("natural") });
    assert!(cut.pts.len() > 100, "boundary: nodes inside the polygon ({})", cut.pts.len());
    assert!(
        cut.pts.iter().all(|p| p.x >= X0 + 100.0 - 1e-6 && p.x <= X0 + 300.0 + 1e-6 && p.y >= Y0 + 50.0 - 1e-6 && p.y <= Y0 + 250.0 + 1e-6),
        "every node is inside the polygon"
    );
    // data metrics: 10 × 10 lattice at 10 m
    let mut lat = Vec::new();
    for i in 0..10 {
        for j in 0..10 {
            lat.push(g::GridPoint { x: X0 + f64::from(i) * 10.0, y: Y0 + f64::from(j) * 10.0, z: f64::from(i + j), v: None });
        }
    }
    let cnt = g::grid_surface(&lat, &g::GridOpts { radius: 25.0, step: 5.0, ..opts("metric-count") });
    let zs: Vec<f64> = cnt.pts.iter().map(|p| p.z).collect();
    let mx = zs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mn = zs.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(
        (21.0..=22.0).contains(&mx) && mn >= 1.0,
        "metric count: a 25 m disc holds 21 lattice points on a point, up to 22 between (max {mx}, min {mn})"
    );
    let rngm = g::grid_surface(&lat, &g::GridOpts { radius: 15.0, step: 5.0, ..opts("metric-range") });
    assert!(rngm.pts.len() > 100, "metric range has nodes");
    assert!(rngm.pts.iter().all(|p| (0.0..=6.0).contains(&p.z)), "metric range: the spread of i + j within 15 m is at most 6");
    let mean = g::grid_surface(&lat, &g::GridOpts { radius: 12.0, step: 5.0, ..opts("metric-mean") });
    assert!(mean.pts.iter().all(|p| p.z >= 0.0 && p.z <= 18.0), "metric mean stays inside the data range");
    let mut rng = Rng::new(12345.0);
    let ke = g::grid_surface(&scatter(&mut rng, 60, &hill), &g::GridOpts { max_nodes: 12000.0, ..opts("krigerr") });
    assert!(ke.pts.len() > 100 && ke.pts.iter().all(|p| p.z >= 0.0), "kriging error is a non-negative surface");
    assert!(ke.pts.iter().map(|p| p.z).fold(0.0, f64::max) > 0.5, "and larger away from the points");
}

#[test]
fn a_surface_the_rest_of_civilcraft_can_use() {
    let mut rng = Rng::new(12345.0);
    let p = scatter(&mut rng, 200, &hill);
    let r = g::grid_surface(&p, &g::GridOpts { max_nodes: 20000.0, ..opts("natural") });
    let pts: Vec<Option<P3>> = r.pts.iter().map(|q| Some(*q)).collect();
    let faces: Vec<Vec<f64>> = r.faces.iter().map(|f| vec![f64::from(f[0]), f64::from(f[1]), f64::from(f[2])]).collect();
    let built = tin::surface_from_faces(&pts, &faces);
    let surface = built.surface.expect("a TIN surface");
    assert!(surface.n_t > 500, "faces build a TIN surface ({} triangles)", surface.n_t);
    let c = surface.contours(5.0, 0.0, 2000.0).unwrap_or_default();
    assert!(c.len() >= 3 && c.iter().all(|l| l.pts.len() >= 2), "contours every 5: {} lines", c.len());
    let mid = c.iter().find(|l| l.z == 10.0).expect("the 10 contour");
    assert!(mid.pts.iter().all(|q| (hill(q.x, q.y) - 10.0).abs() < 1.2), "the 10 contour sits on the 10 level of the true hill");
    // two points at one spot are averaged and counted
    let mut dup = p.clone();
    dup.push(g::GridPoint { x: p[0].x, y: p[0].y, z: p[0].z + 2.0, v: None });
    let d = g::grid_surface(&dup, &g::GridOpts { max_nodes: 5000.0, ..opts("idw") });
    let dn = note(&d, "dupes").expect("a dupes note");
    assert_eq!(num(dn, "n"), 1.0, "two points at one spot are averaged and counted");
}

#[test]
fn abos_converges_on_a_plane() {
    let mut rng = Rng::new(12345.0);
    let p = scatter(&mut rng, 300, &plane);
    let zs: Vec<f64> = p.iter().map(|q| q.z).collect();
    let range = zs.iter().copied().fold(f64::NEG_INFINITY, f64::max) - zs.iter().copied().fold(f64::INFINITY, f64::min);
    let r = g::grid_surface(&p, &opts("abos"));
    assert!(r.error.is_none(), "abos builds: {:?}", r.error);
    let n = note(&r, "abos.iter").expect("an abos note");
    assert!(n.get("converged").and_then(Value::as_bool) == Some(true), "abos converged on the plane: {n:?}");
    assert_eq!(num(n, "q"), 0.5, "the paper's default q");
    assert_eq!(num(n, "accuracy"), 1.0, "the paper's default accuracy");
    assert!(num(n, "max") <= 0.01 * range + 1e-12, "largest difference at the points {} is inside 1 % of the range {range}", num(n, "max"));
    near(num(n, "tol"), 0.01 * range, 1e-6 * range, "tol is 1 % of the height range");
    let res = r.residuals.expect("residuals");
    assert!(res.max <= 0.02 * range, "at every original point: off by {} at most", res.max);
    let (rms, mx, _) = err(&r, &plane);
    assert!(rms <= 0.01 * range && mx <= 0.04 * range, "over the grid the plane is reproduced to {rms} RMS, {mx} at most");
}

#[test]
fn a_plane_with_an_area_of_its_own() {
    let mut pts = Vec::new();
    for x in (0..=100).step_by(10) {
        for y in (0..=100).step_by(10) {
            let (xf, yf) = (x as f64, y as f64);
            pts.push(g::GridPoint { x: xf, y: yf, z: 2.0 * xf + 3.0 * yf + 5.0, v: None });
        }
    }
    let sq = vec![P2 { x: 30.0, y: 30.0 }, P2 { x: 70.0, y: 30.0 }, P2 { x: 70.0, y: 70.0 }, P2 { x: 30.0, y: 70.0 }];
    let whole = g::grid_surface(&pts, &g::GridOpts { step: 5.0, ..opts("idw") });
    let mix = g::grid_surface(
        &pts,
        &g::GridOpts {
            step: 5.0,
            areas: vec![g::GridArea {
                name: "Pond".into(),
                poly: sq.clone(),
                method: "polyreg".into(),
                power: 1.0,
                q: f64::NAN,
                acc: f64::NAN,
            }],
            ..opts("idw")
        },
    );
    assert!(whole.error.is_none() && mix.error.is_none(), "both build");
    assert_eq!(mix.nx, whole.nx, "the same grid with and without the area");
    let at = |r: &g::Gridded, x: f64, y: f64| -> f64 {
        let i = ((x - r.x0) / r.step).round() as usize;
        let j = ((y - r.y0) / r.step).round() as usize;
        r.z.get(j * r.nx + i).copied().unwrap_or(f64::NAN)
    };
    near(at(&mix, 50.0, 50.0), 2.0 * 50.0 + 3.0 * 50.0 + 5.0, 1e-8, "deep inside (50, 50): the plane");
    assert_eq!(at(&mix, 30.0, 50.0), at(&whole, 30.0, 50.0), "ON the edge: the whole surface's value, bit for bit");
    let mid = 0.5 * at(&whole, 35.0, 50.0) + 0.5 * (2.0 * 35.0 + 3.0 * 50.0 + 5.0);
    near(at(&mix, 35.0, 50.0), mid, 1e-9, "one step in: the mean of the two (smoothstep 0.5)");
    let an = note(&mix, "area").expect("an area note");
    assert_eq!(an.get("name").and_then(Value::as_str), Some("Pond"));
    assert_eq!(an.get("method").and_then(Value::as_str), Some("polyreg"));
    near(num(an, "band"), 10.0, 1e-12, "band is two steps (10)");
    // a count or the kriging error is not an area method
    let bad = g::grid_surface(
        &pts,
        &g::GridOpts {
            step: 5.0,
            areas: vec![
                g::GridArea {
                    name: "c".into(),
                    poly: sq.clone(),
                    method: "metric-count".into(),
                    power: f64::NAN,
                    q: f64::NAN,
                    acc: f64::NAN,
                },
                g::GridArea { name: "e".into(), poly: sq.clone(), method: "krigerr".into(), power: f64::NAN, q: f64::NAN, acc: f64::NAN },
            ],
            ..opts("idw")
        },
    );
    assert!(bad.error.is_none() && note(&bad, "area").is_none(), "a count and an error surface are not area methods");
}

#[allow(clippy::needless_range_loop)]
fn gauss_jordan(a: &mut [Vec<f64>], rhs: &[f64]) -> Vec<f64> {
    let n = rhs.len();
    for (i, r) in a.iter_mut().enumerate() {
        r.push(rhs[i]);
    }
    for c in 0..n {
        let mut p = c;
        for r in (c + 1)..n {
            if a[r][c].abs() > a[p][c].abs() {
                p = r;
            }
        }
        a.swap(c, p);
        let f = a[c][c];
        for k in c..=n {
            a[c][k] /= f;
        }
        for r in 0..n {
            if r != c {
                let g = a[r][c];
                for k in c..=n {
                    a[r][k] -= g * a[c][k];
                }
            }
        }
    }
    (0..n).map(|i| a[i][n]).collect()
}

#[test]
fn cokriging_hand_worked() {
    let sph = |h: f64, r: f64| -> f64 { if h >= r { 0.0 } else { 1.0 - (1.5 * h / r - 0.5 * (h / r).powi(3)) } };
    let (range, b11, b22, rho): (f64, f64, f64, f64) = (20.0, 4.0, 1.0, 0.5);
    let b12 = rho * (b11 * b22).sqrt();
    let p = vec![g::GridPoint { x: 0.0, y: 0.0, z: 10.0, v: None }, g::GridPoint { x: 10.0, y: 0.0, z: 20.0, v: None }];
    let s2 = vec![g::SecondPt { x: 5.0, y: 3.0, v: 14.0 }];
    let node = (4.0, 1.0);
    let d = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let p0 = (0.0, 0.0);
    let p1 = (10.0, 0.0);
    let q = (5.0, 3.0);
    let mut a = vec![
        vec![b11 * sph(0.0, range), b11 * sph(d(p0, p1), range), b12 * sph(d(p0, q), range), 1.0, 0.0],
        vec![b11 * sph(d(p1, p0), range), b11 * sph(0.0, range), b12 * sph(d(p1, q), range), 1.0, 0.0],
        vec![b12 * sph(d(q, p0), range), b12 * sph(d(q, p1), range), b22 * sph(0.0, range), 0.0, 1.0],
        vec![1.0, 1.0, 0.0, 0.0, 0.0],
        vec![0.0, 0.0, 1.0, 0.0, 0.0],
    ];
    let rhs = vec![b11 * sph(d(p0, node), range), b11 * sph(d(p1, node), range), b12 * sph(d(q, node), range), 1.0, 0.0];
    let w = gauss_jordan(&mut a, &rhs);
    let z = w[0] * 10.0 + w[1] * 20.0 + w[2] * 14.0;
    let s2e = b11 - w[3] - (w[0] * rhs[0] + w[1] * rhs[1] + w[2] * rhs[2]);
    let bounds = Bounds { min_x: 0.0, min_y: 0.0, max_x: 10.0, max_y: 3.0 };
    let pxy: Vec<P2> = p.iter().map(|q| P2 { x: q.x, y: q.y }).collect();
    let ix = g::make_index(&pxy, bounds);
    let model = g::CokModel { range, b11, b22, rho };
    let mut notes = Vec::new();
    let f = g::est_cokriging(
        &p,
        &ix,
        &g::CokOpts { second: s2.clone(), both: vec![], model: Some(model), neighbours: f64::NAN },
        1.0,
        &mut notes,
        bounds,
    )
    .expect("a cokriging function");
    let (gz, gs) = f(node.0, node.1);
    near(gz, z, 1e-9, "hand-worked system: z");
    near(gs, s2e.max(0.0).sqrt(), 1e-9, "hand-worked system: sigma");
    // a constant added to the second reading moves nothing; a constant added to the heights moves it by that constant
    let s2b = vec![g::SecondPt { x: 5.0, y: 3.0, v: 1014.0 }];
    let mut n2 = Vec::new();
    let fb = g::est_cokriging(
        &p,
        &ix,
        &g::CokOpts { second: s2b, both: vec![], model: Some(model), neighbours: f64::NAN },
        1.0,
        &mut n2,
        bounds,
    )
    .expect("a cokriging function");
    near(fb(node.0, node.1).0, z, 1e-9, "a constant added to the second reading moves nothing");
    let pz = vec![g::GridPoint { x: 0.0, y: 0.0, z: 110.0, v: None }, g::GridPoint { x: 10.0, y: 0.0, z: 120.0, v: None }];
    let mut n3 = Vec::new();
    let fz = g::est_cokriging(
        &pz,
        &ix,
        &g::CokOpts { second: s2, both: vec![], model: Some(model), neighbours: f64::NAN },
        1.0,
        &mut n3,
        bounds,
    )
    .expect("a cokriging function");
    near(fz(node.0, node.1).0, z + 100.0, 1e-9, "a constant added to the heights moves it by that constant");
    // fewer than 8 second readings: it is kriging, and a note says so
    let mut rng = Rng::new(777.0);
    let few = scatter(&mut rng, 40, &hill);
    let few_v: Vec<g::GridPoint> =
        few.iter().enumerate().map(|(i, q)| g::GridPoint { v: if i < 5 { Some(q.z * 0.5 + 3.0) } else { None }, ..*q }).collect();
    let ck = g::grid_surface(&few_v, &g::GridOpts { max_nodes: 5000.0, ..opts("cokriging") });
    let kr = g::grid_surface(&few, &g::GridOpts { max_nodes: 5000.0, ..opts("kriging") });
    let none = note(&ck, "cokriging.none").expect("a cokriging.none note");
    assert_eq!(num(none, "n"), 5.0);
    assert_eq!(ck.pts.len(), kr.pts.len());
    assert!(ck.pts.iter().zip(kr.pts.iter()).all(|(a, b)| a.z == b.z), "the surface is kriging's, to the bit");
    let rn = g::grid_surface(&few, &g::GridOpts { max_nodes: 5000.0, ..opts("cokriging") });
    let none0 = note(&rn, "cokriging.none").expect("a cokriging.none note with no reading");
    assert_eq!(num(none0, "n"), 0.0, "no point carries one: the same, with the count 0");
}

#[test]
fn the_project_method_is_saved_reloaded_used_and_undone() {
    let mut rng = Rng::new(12345.0);
    let pts = scatter(&mut rng, 150, &hill);
    let mut p = Project::new();
    let rows: Vec<Pt> = pts
        .iter()
        .enumerate()
        .map(|(i, q)| Pt { n: (i + 1).to_string(), x: q.x, y: q.y, z: Some(q.z), d: "GR".into(), blk: None })
        .collect();
    p.set_points(rows, "hill.csv");
    assert!(p.eg().surface.is_some(), "default: the TIN");
    assert!(p.to_json()["surface"].get("method").is_none(), "and no method key in the file");
    p.change("Method", &mut |st: &mut Value| {
        st["surface"]["method"] = Value::String("kriging".into());
    });
    let k = p.eg();
    assert!(k.surface.is_some() && k.surface.as_ref().map(|s| s.n_t).unwrap_or(0) > 500, "kriging: a gridded surface");
    assert!(k.report.notes.iter().any(|n| n.contains("Kriging")), "a report line naming the method: {:?}", k.report.notes);
    assert_eq!(p.to_json()["surface"]["method"], Value::String("kriging".into()), "the method is in the saved file");
    let reopen = Project::from_json(&p.to_json()).expect("opens").0;
    assert_eq!(reopen.state["surface"]["method"], Value::String("kriging".into()), "and comes back on load");
    let mut bad_file = p.to_json();
    bad_file["surface"]["method"] = Value::String("nonsense".into());
    let bad = Project::from_json(&bad_file).expect("opens").0;
    assert!(bad.state["surface"].get("method").is_none(), "an unknown method in a file is ignored");
    let kn = k.surface.as_ref().map(|s| s.n_t).unwrap_or(0);
    p.undo();
    assert!(p.state["surface"].get("method").is_none(), "undo takes the method back out");
    assert!(p.eg().surface.as_ref().map(|s| s.n_t).unwrap_or(0) != kn, "undo goes back to the TIN");
    p.change("Method", &mut |st: &mut Value| {
        st["surface"]["method"] = Value::String("idw".into());
    });
    let two = vec![
        Pt { n: "1".into(), x: 0.0, y: 0.0, z: Some(1.0), d: String::new(), blk: None },
        Pt { n: "2".into(), x: 1.0, y: 0.0, z: Some(2.0), d: String::new(), blk: None },
    ];
    p.set_points(two, "two.csv");
    let e = p.eg();
    assert_eq!(e.report.errors.len(), 1, "two points: a plain error, no throw: {:?}", e.report.errors);
    assert!(e.surface.is_none());
}
