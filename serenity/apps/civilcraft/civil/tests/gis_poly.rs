//! cc-civil's `gis-poly.js` against the frozen 0.14.0 test `tests/bin/test-civilcraft-gisanalysis.mjs` (polygon
//! booleans, random identities, buffers) plus the `sections.js` surfaceSection exactness section (0.4 V13).

use cc_civil::gis_poly as g;
use cc_civil::gis_poly::{Multi, Ring};
use cc_civil::gis_state::Pos;
use cc_civil::js::{JsMath, hypot};
use cc_civil::sections;
use cc_civil::tin::{self, ZPt};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn sq(x: f64, y: f64, w: f64, h: f64) -> Multi {
    let ring: Ring = vec![vec![x, y], vec![x + w, y], vec![x + w, y + h], vec![x, y + h], vec![x, y]];
    vec![vec![ring]]
}
fn ngon(n: f64, r: f64) -> f64 {
    (n / 2.0) * r * r * (2.0 * std::f64::consts::PI / n).jsin()
}
struct Rng {
    seed: u32,
}
impl Rng {
    fn rnd(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(self.seed) / 4294967296.0
    }
}
fn blob(cx: f64, cy: f64, r: f64, n: usize, rng: &mut Rng) -> Ring {
    let mut pts: Ring = Vec::new();
    for i in 0..n {
        let a = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
        let rr = r * (0.5 + rng.rnd() * 0.5);
        pts.push(vec![cx + rr * a.jcos(), cy + rr * a.jsin()]);
    }
    if let Some(p) = pts.first().cloned() {
        pts.push(p);
    }
    pts
}

#[test]
fn polygon_booleans_by_hand() {
    let a = sq(0.0, 0.0, 10.0, 10.0);
    let b = sq(5.0, 5.0, 10.0, 10.0);
    near(g::area(&g::intersect(&a, &b)), 25.0, 1e-9, "two 10-squares offset by 5: intersection 5 x 5 = 25");
    near(g::area(&g::union(&a, &b)), 175.0, 1e-9, "union 100 + 100 - 25 = 175");
    near(g::area(&g::difference(&a, &b)), 75.0, 1e-9, "difference 100 - 25 = 75");
    near(g::area(&g::union(&a, &a)), 100.0, 1e-9, "a polygon with itself: union 100");
    near(g::area(&g::intersect(&a, &a)), 100.0, 1e-9, "intersection 100");
    assert!(g::difference(&a, &a).is_empty(), "difference nothing");
    let touch = g::union(&a, &sq(10.0, 0.0, 10.0, 10.0));
    near(g::area(&touch), 200.0, 1e-9, "squares sharing an edge: union 200");
    assert!(touch.len() == 1 && touch[0].len() == 1, "one polygon, no hole (the shared edge vanishes)");
    near(g::perimeter(&touch), 60.0, 1e-9, "perimeter 2 x (20 + 10) = 60");
    assert!(g::intersect(&a, &sq(10.0, 0.0, 10.0, 10.0)).is_empty(), "squares that only touch: empty intersection");
    let holed = g::difference(&a, &sq(2.0, 2.0, 4.0, 4.0));
    near(g::area(&holed), 84.0, 1e-9, "a 4-square cut out of the middle: area 84");
    assert!(holed.len() == 1 && holed[0].len() == 2, "one polygon with one hole");
    near(g::area(&g::union(&holed, &sq(3.0, 3.0, 2.0, 2.0))), 88.0, 1e-9, "a 2-square put back inside the hole: 84 + 4 = 88");
    let donut = g::difference(&sq(0.0, 0.0, 30.0, 30.0), &sq(10.0, 10.0, 10.0, 10.0));
    near(g::area(&g::intersect(&donut, &sq(5.0, 5.0, 10.0, 10.0))), 75.0, 1e-9, "a donut and a square over its inner corner: 75");
    near(
        g::area(&g::intersect(&sq(6e6, 2e6, 10.0, 10.0), &sq(6e6 + 5.0, 2e6 + 5.0, 10.0, 10.0))),
        25.0,
        1e-6,
        "state-plane coordinates: intersection still 25",
    );
    let l = g::union(&sq(0.0, 0.0, 2.0, 2.0), &sq(0.0, 0.0, 1.0, 4.0));
    near(g::area(&l), 6.0, 1e-9, "overlapping rectangles sharing a corner: union 6");
}

#[test]
fn random_polygon_identities_and_probes() {
    let mut rng = Rng { seed: 12345 };
    let mut worst_area = 0.0f64;
    let mut probe_miss = 0usize;
    let mut probes = 0usize;
    for k in 0..60usize {
        let a: Multi = vec![vec![blob(0.0, 0.0, 50.0, 7 + (k % 9), &mut rng)]];
        let bx = 20.0 + rng.rnd() * 40.0;
        let by = rng.rnd() * 40.0 - 20.0;
        let b: Multi = vec![vec![blob(bx, by, 40.0, 6 + (k % 7), &mut rng)]];
        let i = g::intersect(&a, &b);
        let u = g::union(&a, &b);
        let d = g::difference(&a, &b);
        let d2 = g::difference(&b, &a);
        let aa = g::area(&a);
        let ab = g::area(&b);
        let ai = g::area(&i);
        worst_area =
            worst_area.max((g::area(&u) - (aa + ab - ai)).abs()).max((g::area(&d) - (aa - ai)).abs()).max((g::area(&d2) - (ab - ai)).abs());
        let mut x = -90.0;
        while x <= 110.0 {
            let mut y = -90.0;
            while y <= 90.0 {
                let ia = g::point_in(&a, x, y);
                let ib = g::point_in(&b, x, y);
                if !g::on_boundary(&a, x, y, 1e-6) && !g::on_boundary(&b, x, y, 1e-6) {
                    probes += 1;
                    if g::point_in(&i, x, y) != (ia && ib) || g::point_in(&u, x, y) != (ia || ib) || g::point_in(&d, x, y) != (ia && !ib) {
                        probe_miss += 1;
                    }
                }
                y += 6.1;
            }
            x += 7.3;
        }
    }
    assert!(worst_area < 1e-6, "60 random pairs: inclusion-exclusion holds (worst error {worst_area:e})");
    assert!(probe_miss == 0, "{probes} probe points agree with ray casting on A and B ({probe_miss} misses)");
}

#[test]
fn buffers_by_the_ngon_formula() {
    let c64 = g::buffer_point(&vec![0.0, 0.0], 100.0, 16);
    near(g::area(&c64), ngon(64.0, 100.0), 1e-6, "point buffer, radius 100, 64 pieces");
    let ac = g::area(&c64);
    assert!(ac / (std::f64::consts::PI * 1e4) > 0.998 && ac < std::f64::consts::PI * 1e4, "within 0.2 % of π r² and never over it");
    let line = g::buffer_line(&[vec![vec![0.0, 0.0], vec![1000.0, 0.0]]], 10.0, 16);
    near(g::area(&line), 20000.0 + ngon(64.0, 10.0), 1e-6, "line buffer 1000 long, distance 10");
    let straight = g::buffer_line(&[vec![vec![0.0, 0.0], vec![50.0, 0.0], vec![100.0, 0.0]]], 10.0, 16);
    near(g::area(&straight), 2000.0 + ngon(64.0, 10.0), 1e-6, "a line with a vertex in the middle buffers like the straight one");
    let bend = g::buffer_line(&[vec![vec![0.0, 0.0], vec![100.0, 0.0], vec![100.0, 100.0]]], 10.0, 16);
    let exact = 4000.0 - 100.0 + 100.0 * std::f64::consts::PI * (0.5 + 0.5 + 0.25);
    let ab = g::area(&bend);
    assert!(ab <= exact && exact - ab < 1.0, "L-shaped line, distance 10: {ab} against the exact outline {exact}");
    let sqr = sq(0.0, 0.0, 100.0, 100.0);
    near(g::area(&g::buffer_multi(&sqr, 2.0, 16)), 10000.0 + 4.0 * 100.0 * 2.0 + ngon(64.0, 2.0), 1e-6, "100-square grown by 2");
    near(g::area(&g::buffer_multi(&sqr, -5.0, 16)), 8100.0, 1e-6, "the same square shrunk by 5: 90 x 90");
    assert!(g::buffer_multi(&sqr, -60.0, 8).is_empty(), "shrunk by 60: nothing left");
    let with_hole = g::difference(&sqr, &sq(40.0, 40.0, 20.0, 20.0));
    near(
        g::area(&g::buffer_multi(&with_hole, -5.0, 16)),
        8100.0 - (400.0 + 4.0 * 20.0 * 5.0 + ngon(64.0, 5.0)),
        1e-6,
        "a square with a 20-square hole, shrunk by 5",
    );
    let two = g::union_all(&[g::buffer_point(&vec![0.0, 0.0], 10.0, 16), g::buffer_point(&vec![100.0, 0.0], 10.0, 16)]);
    assert!(two.len() == 2, "two circles 100 apart stay two shapes");
    near(g::area(&two), 2.0 * ngon(64.0, 10.0), 1e-6, "and their areas add");
}

#[test]
fn line_clip_and_small_helpers() {
    let multi = sq(0.0, 0.0, 10.0, 10.0);
    let parts: Vec<Vec<Pos>> = vec![vec![vec![-10.0, 5.0], vec![20.0, 5.0]]];
    let c = g::clip_line(&parts, &multi);
    assert_eq!(c.inside.len(), 1, "one piece inside");
    near(c.inside[0][0][0], 0.0, 1e-12, "cut at x = 0");
    near(c.inside[0][1][0], 10.0, 1e-12, "cut at x = 10");
    assert_eq!(c.outside.len(), 2, "two pieces outside");
    near(c.outside[0][1][0], 0.0, 1e-12, "first outside piece ends at 0");
    near(c.outside[1][0][0], 10.0, 1e-12, "second outside piece starts at 10");
    assert!(g::point_in(&multi, 5.0, 5.0) && !g::point_in(&multi, 15.0, 5.0));
    assert!(g::on_boundary(&multi, 0.0, 5.0, 1e-9) && !g::on_boundary(&multi, 5.0, 5.0, 1e-9));
    near(g::pt_seg_dist(&vec![5.0, 5.0], &vec![0.0, 0.0], &vec![10.0, 0.0]), 5.0, 1e-12, "point to segment");
    assert!(g::segs_cross(&vec![0.0, 0.0], &vec![10.0, 10.0], &vec![0.0, 10.0], &vec![10.0, 0.0]));
    near(g::seg_dist(&vec![0.0, 5.0], &vec![1.0, 5.0], &vec![0.0, 0.0], &vec![0.0, 10.0]), 0.0, 1e-12, "touching segments");
    near(g::seg_dist(&vec![0.0, 5.0], &vec![1.0, 5.0], &vec![2.0, 0.0], &vec![2.0, 10.0]), 1.0, 1e-12, "segment to segment");
    let ring = g::circle(0.0, 0.0, 10.0, 8);
    assert_eq!(ring.len(), 33, "32 pieces and the closing point");
    near(g::ring_area(&ring).abs(), ngon(32.0, 10.0), 1e-9, "ring area of a 32-gon");
    let bb = g::bbox(&multi);
    near(bb.min_x, 0.0, 0.0, "bbox min x");
    near(bb.max_y, 10.0, 0.0, "bbox max y");
    let cap = g::capsule(&vec![0.0, 0.0], &vec![10.0, 0.0], 2.0, 8);
    near(g::area(&vec![vec![cap]]), 40.0 + ngon(32.0, 2.0), 1e-6, "capsule area: 2 r L + a 32-gon of radius r");
}

#[test]
fn surface_section_is_exact() {
    let mut pts: Vec<ZPt> = Vec::new();
    for i in 0..400usize {
        let x = (i as f64 * 37.3) % 200.0;
        let y = (i as f64 * 91.7) % 200.0;
        let z = 50.0 + (x / 23.0).jsin() * 7.0 + (y / 17.0).jcos() * 5.0;
        pts.push(ZPt { x, y, z: Some(z) });
    }
    let sf = tin::build_surface(&pts, &[], None, 0.0).surface.expect("a surface");
    let a = cc_civil::geo::P2 { x: 10.0, y: 15.0 };
    let b = cc_civil::geo::P2 { x: 190.0, y: 170.0 };
    let runs = sections::surface_section(Some(&sf), a, b, -100.0, 100.0);
    assert!(!runs.is_empty(), "one run or more");
    let mut worst = 0.0f64;
    let mut n = 0usize;
    for k in 0..=2000 {
        let tt = k as f64 / 2000.0;
        let z = sf.z_at(a.x + (b.x - a.x) * tt, a.y + (b.y - a.y) * tt);
        let zs = sections::z_at(&runs, -100.0 + 200.0 * tt);
        if let (Some(z), Some(zs)) = (z, zs) {
            n += 1;
            worst = worst.max((z - zs).abs());
        }
    }
    assert!(n > 1500 && worst < 1e-9, "linear between the vertices: worst {worst:e} over {n} samples");
    let outside = sections::surface_section(
        Some(&sf),
        cc_civil::geo::P2 { x: -500.0, y: -500.0 },
        cc_civil::geo::P2 { x: -400.0, y: -400.0 },
        0.0,
        100.0,
    );
    assert!(outside.is_empty(), "a line off the surface: no section");
    let half = sections::surface_section(
        Some(&sf),
        cc_civil::geo::P2 { x: -100.0, y: 100.0 },
        cc_civil::geo::P2 { x: 100.0, y: 100.0 },
        0.0,
        200.0,
    );
    assert!(
        half.len() == 1 && half[0].first().map(|p| p.o).unwrap_or(0.0) > 99.0,
        "a line starting off the surface starts where the surface does"
    );
    let _ = hypot;
}
