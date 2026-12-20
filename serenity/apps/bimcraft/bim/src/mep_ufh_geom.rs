//! Underfloor heating loop geometry (`app/mep/ufh-geom.js`, FX.889). Pure: no IFC, no DOM; millimeters, in the
//! MANIFOLD'S OWN plan axes: u (x) along its bars, v (y) out from its wall, z above the level.
//!
//! This module is the geometry core the planner stands on:
//!
//! - [`in_poly`], [`seg_dist`] / [`edge_dist`], [`poly_area`], [`room_area`], [`box_of`], [`rect_seg_dist`],
//!   [`clip_band`] / [`band_area`]: the plane and the quick area test.
//! - [`tidy_path`]: drop repeated points and points in the middle of a straight line.
//! - [`bends_of`] / [`fillet_path`]: the corners of a path with their arcs (tangent points, centre, midpoint, angle) and
//!   the path with a straight leg joined by an arc of the bend radius — with what is wrong (a leg too short for its two
//!   tangents, a turn back on itself) so nothing is returned half made.
//! - [`path_clash`]: whether two tessellated paths come closer than a distance (a path against itself leaves its own
//!   neighbours along the pipe out).
//!
//! The planner ([`crate::mep_ufh_geom`]'s `plan_ufh`) builds on these in the next slice.

/// mm between lead pipes
pub const LEAD: f64 = 50.0;
/// a supply / return pair takes one cell
pub const CELL: f64 = 2.0 * LEAD;
/// how far in front of a coil's edge a lead may turn into it
pub const JOIN: [f64; 2] = [60.0, 330.0];

/// A room (or a target area): its outline and holes (plan mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhArea {
    pub id: String,
    pub poly: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
}

/// `inPoly(x, y, p)`: whether the point is inside the polygon.
pub fn in_poly(x: f64, y: f64, p: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = p.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = p[i];
        let b = p[j];
        if ((a[1] > y) != (b[1] > y)) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

/// Distance from (x, y) to the segment a–b.
pub fn seg_dist(x: f64, y: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l = dx * dx + dy * dy;
    let t = if l != 0.0 { crate::js::max(0.0, crate::js::min(1.0, ((x - a[0]) * dx + (y - a[1]) * dy) / l)) } else { 0.0 };
    (x - a[0] - dx * t).hypot(y - a[1] - dy * t)
}

/// Distance from (x, y) to the nearest edge of the polygon.
pub fn edge_dist(x: f64, y: f64, p: &[[f64; 2]]) -> f64 {
    let mut d = f64::INFINITY;
    let n = p.len();
    for i in 0..n {
        d = crate::js::min(d, seg_dist(x, y, p[i], p[(i + 1) % n]));
    }
    d
}

/// `polyArea(p)`: the signed area of a polygon ({x, y} pairs).
pub fn poly_area(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = p.len();
    for i in 0..n {
        let a = p[i];
        let b = p[(i + 1) % n];
        s += a[0] * b[1] - a[1] * b[0];
    }
    s / 2.0
}

/// `roomArea(r)`: the outline's area less its holes'.
pub fn room_area(r: &UfhArea) -> f64 {
    poly_area(&r.poly).abs() - r.holes.iter().map(|h| poly_area(h).abs()).sum::<f64>()
}

/// `boxOf(pts)`: [min x, min y, max x, max y].
pub fn box_of(pts: impl IntoIterator<Item = [f64; 2]>) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for q in pts {
        b[0] = crate::js::min(b[0], q[0]);
        b[1] = crate::js::min(b[1], q[1]);
        b[2] = crate::js::max(b[2], q[0]);
        b[3] = crate::js::max(b[3], q[1]);
    }
    b
}

/// Distance from an axis rectangle [x0, y0, x1, y1] to the segment ab (0 when they meet).
pub fn rect_seg_dist(r: [f64; 4], a: [f64; 2], b: [f64; 2]) -> f64 {
    // clip the segment to the rectangle: any piece left = they meet
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let mut out = false;
    let d = [b[0] - a[0], b[1] - a[1]];
    for (p, q) in [(-d[0], a[0] - r[0]), (d[0], r[2] - a[0]), (-d[1], a[1] - r[1]), (d[1], r[3] - a[1])] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                out = true;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = crate::js::max(t0, t);
            } else {
                t1 = crate::js::min(t1, t);
            }
        }
    }
    if !out && t0 <= t1 {
        return 0.0;
    }
    let pr = |x: f64, y: f64| crate::js::max(r[0] - x, 0.0).max(x - r[2]).hypot(crate::js::max(r[1] - y, 0.0).max(y - r[3]));
    crate::js::min(
        crate::js::min(pr(a[0], a[1]), pr(b[0], b[1])),
        crate::js::min(
            crate::js::min(seg_dist(r[0], r[1], a, b), seg_dist(r[2], r[1], a, b)),
            crate::js::min(seg_dist(r[2], r[3], a, b), seg_dist(r[0], r[3], a, b)),
        ),
    )
}

/// Clip a polygon to lo ≤ coordinate[axis] ≤ hi (for areas).
pub fn clip_band(p: &[[f64; 2]], axis: usize, lo: f64, hi: f64) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = p.to_vec();
    for (limit, sign) in [(lo, 1.0_f64), (hi, -1.0_f64)] {
        let mut next: Vec<[f64; 2]> = Vec::new();
        let n = out.len();
        for i in 0..n {
            let a = out[i];
            let b = out[(i + 1) % n];
            let ia = sign * (a[axis] - limit) >= 0.0;
            let ib = sign * (b[axis] - limit) >= 0.0;
            if ia {
                next.push(a);
            }
            if ia != ib {
                let t = (limit - a[axis]) / (b[axis] - a[axis]);
                next.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        out = next;
        if out.is_empty() {
            break;
        }
    }
    out
}

/// `bandArea(room, axis, lo, hi)`: the room's area within a band, holes taken off.
pub fn band_area(room: &UfhArea, axis: usize, lo: f64, hi: f64) -> f64 {
    poly_area(&clip_band(&room.poly, axis, lo, hi)).abs()
        - room.holes.iter().map(|h| poly_area(&clip_band(h, axis, lo, hi)).abs()).sum::<f64>()
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul3(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len3(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn unit3(a: [f64; 3]) -> [f64; 3] {
    let l = len3(a);
    mul3(a, 1.0 / if l == 0.0 { 1.0 } else { l })
}

/// `tidyPath(points)`: drop repeated points and points in the middle of a straight line.
pub fn tidy_path(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for &p in points {
        if let Some(&a) = out.last() {
            if len3(sub3(p, a)) < 0.5 {
                continue;
            }
            if let Some(&b) = out.get(out.len().wrapping_sub(2)) {
                let u = unit3(sub3(a, b));
                let v = unit3(sub3(p, a));
                if dot3(u, v) > 1.0 - 1e-9 {
                    out.pop();
                }
            }
        }
        out.push(p);
    }
    out
}

/// A corner of a path with its arc (the bend at points[i]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bend {
    pub i: usize,
    pub p0: [f64; 3],
    pub p1: [f64; 3],
    pub mid: [f64; 3],
    pub center: [f64; 3],
    pub n: [f64; 3],
    pub d1: [f64; 3],
    pub angle: f64,
    pub t: f64,
}

/// What is wrong with a path's bends: a turn back on itself (`back`), or a leg too short for its two tangents (`leg`,
/// `have`, `need`), and where.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Short {
    pub back: bool,
    pub leg: Option<usize>,
    pub at: Option<[f64; 3]>,
    pub have: f64,
    pub need: f64,
}

/// `bendsOf(points, radius)`: the corners of a path with their arcs and whether every leg holds its two tangents.
pub fn bends_of(points: &[[f64; 3]], radius: f64) -> (Vec<Bend>, Option<Short>) {
    let mut bends: Vec<Bend> = Vec::new();
    let mut short: Option<Short> = None;
    let mut t: Vec<f64> = vec![0.0; points.len()];
    for i in 1..points.len().saturating_sub(1) {
        let d1 = unit3(sub3(points[i], points[i - 1]));
        let d2 = unit3(sub3(points[i + 1], points[i]));
        let c = crate::js::max(-1.0, crate::js::min(1.0, dot3(d1, d2)));
        let th = c.acos();
        if th < 1e-4 {
            continue;
        }
        if th > std::f64::consts::PI * 0.97 {
            if short.is_none() {
                short = Some(Short { back: true, leg: None, at: Some(points[i]), have: 0.0, need: 0.0 });
            }
            continue;
        }
        let tt = radius * (th / 2.0).tan();
        let n = unit3(sub3(d2, mul3(d1, c)));
        t[i] = tt;
        let p0 = sub3(points[i], mul3(d1, tt));
        let p1 = add3(points[i], mul3(d2, tt));
        let center = add3(p0, mul3(n, radius));
        let mid = add3(add3(center, mul3(n, -radius * (th / 2.0).cos())), mul3(d1, radius * (th / 2.0).sin()));
        bends.push(Bend { i, p0, p1, mid, center, n, d1, angle: th, t: tt });
    }
    for i in 1..points.len() {
        let l = len3(sub3(points[i], points[i - 1]));
        if l + 0.05 < t[i - 1] + t[i] && short.is_none() {
            short = Some(Short { back: false, leg: Some(i - 1), at: Some(points[i]), have: l, need: t[i - 1] + t[i] });
        }
    }
    (bends, short)
}

/// One bend of a filleted path: its radius and angle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FilletBend {
    pub radius: f64,
    pub angle: f64,
}

/// `filletPath`'s answer: the tessellated points, the path's length, the bends, whether every leg held its tangents, and
/// what was wrong when not.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FilletResult {
    pub pts: Vec<[f64; 3]>,
    pub length: f64,
    pub bends: Vec<FilletBend>,
    pub ok: bool,
    pub short: Option<Short>,
}

/// `filletPath(points, radius, step)`: straight legs joined by arcs of `radius`.
pub fn fillet_path(points: &[[f64; 3]], radius: f64, step: f64) -> FilletResult {
    let (bends, short) = bends_of(points, radius);
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut length = 0.0_f64;
    let push = |pts: &mut Vec<[f64; 3]>, p: [f64; 3]| {
        if let Some(&l) = pts.last() {
            if len3(sub3(p, l)) > 0.05 {
                pts.push(p);
            }
        } else {
            pts.push(p);
        }
    };
    if let Some(&first) = points.first() {
        pts.push(first);
    }
    let mut from = points.first().copied().unwrap_or_default();
    for b in &bends {
        length += len3(sub3(b.p0, from));
        push(&mut pts, b.p0);
        let k = crate::js::max(2.0, (b.angle / step).ceil());
        let ki = k as usize;
        for j in 1..=ki {
            let a = b.angle * j as f64 / k;
            push(&mut pts, add3(add3(b.center, mul3(b.n, -radius * a.cos())), mul3(b.d1, radius * a.sin())));
        }
        length += radius * b.angle;
        from = b.p1;
    }
    let end = points.last().copied().unwrap_or_default();
    length += len3(sub3(end, from));
    push(&mut pts, end);
    FilletResult { pts, length, bends: bends.iter().map(|b| FilletBend { radius, angle: b.angle }).collect(), ok: short.is_none(), short }
}

fn clamp01(x: f64) -> f64 {
    crate::js::max(0.0, crate::js::min(1.0, x))
}

/// Shortest distance between two segments in space.
fn seg_seg(p1: [f64; 3], q1: [f64; 3], p2: [f64; 3], q2: [f64; 3]) -> f64 {
    let d1 = sub3(q1, p1);
    let d2 = sub3(q2, p2);
    let r = sub3(p1, p2);
    let (a, e) = (dot3(d1, d1), dot3(d2, d2));
    let f = dot3(d2, r);
    let c = dot3(d1, r);
    let b = dot3(d1, d2);
    let (mut s, mut t) = (0.0_f64, 0.0_f64);
    let den = a * e - b * b;
    if a > 1e-12 && e > 1e-12 {
        s = if den > 1e-9 { clamp01((b * f - c * e) / den) } else { 0.0 };
        t = (b * s + f) / e;
        if t < 0.0 {
            t = 0.0;
            s = clamp01(-c / a);
        } else if t > 1.0 {
            t = 1.0;
            s = clamp01((b - c) / a);
        }
    } else if a > 1e-12 {
        s = clamp01(-c / a);
    } else if e > 1e-12 {
        t = clamp01(f / e);
    }
    len3(sub3(add3(p1, mul3(d1, s)), add3(p2, mul3(d2, t))))
}

/// `pathClash(a, b, min)`: whether two tessellated paths come closer than `min` (b === a: itself — neighbours along the
/// pipe are left out, so only pieces far enough apart along it count).
pub fn path_clash(a: &[[f64; 3]], b: &[[f64; 3]], min: f64) -> bool {
    const G: f64 = 200.0;
    let same = a.as_ptr() == b.as_ptr() && a.len() == b.len();
    let mut along: Vec<f64> = vec![0.0; a.len()];
    for i in 1..a.len() {
        along[i] = along[i - 1] + len3(sub3(a[i], a[i - 1]));
    }
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
    let keys = |p: [f64; 3], q: [f64; 3]| -> Vec<(i64, i64)> {
        let mut out = Vec::new();
        let x0 = ((crate::js::min(p[0], q[0]) - min) / G).floor() as i64;
        let x1 = ((crate::js::max(p[0], q[0]) + min) / G).floor() as i64;
        let y0 = ((crate::js::min(p[1], q[1]) - min) / G).floor() as i64;
        let y1 = ((crate::js::max(p[1], q[1]) + min) / G).floor() as i64;
        for x in x0..=x1 {
            for y in y0..=y1 {
                out.push((x, y));
            }
        }
        out
    };
    for i in 0..b.len().saturating_sub(1) {
        for k in keys(b[i], b[i + 1]) {
            grid.entry(k).or_default().push(i);
        }
    }
    for i in 0..a.len().saturating_sub(1) {
        for k in keys(a[i], a[i + 1]) {
            if let Some(list) = grid.get(&k) {
                for &j in list {
                    if same && (j <= i || along[j] - along[i + 1] < min * 2.0) {
                        continue;
                    }
                    if seg_seg(a[i], a[i + 1], b[j], b[j + 1]) < min {
                        return true;
                    }
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    #[test]
    fn ufh_geom_areas_bends_fillet_and_clash_as_the_js() {
        // the plane
        let sq = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert!(in_poly(5.0, 5.0, &sq));
        assert!(!in_poly(15.0, 5.0, &sq));
        assert!(in_poly(5.0, 5.0, &sq[..] as &[[f64; 2]]));
        close(seg_dist(5.0, 5.0, [0.0, 0.0], [10.0, 0.0]), 5.0);
        close(edge_dist(5.0, 5.0, &sq), 5.0);
        close(edge_dist(15.0, 5.0, &sq), 5.0);
        close(poly_area(&sq), 100.0);
        close(poly_area(&sq.iter().rev().copied().collect::<Vec<_>>()), -100.0);
        // a room with a hole
        let room = UfhArea {
            id: "r".into(),
            poly: vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
            holes: vec![vec![[5.0, 5.0], [10.0, 5.0], [10.0, 10.0], [5.0, 10.0]]],
        };
        close(room_area(&room), 400.0 - 25.0);
        assert_eq!(box_of([[1.0, 2.0], [3.0, 0.0]]), [1.0, 0.0, 3.0, 2.0]);
        // rectSegDist: apart, meeting, crossing
        close(rect_seg_dist([0.0, 0.0, 10.0, 10.0], [12.0, 5.0], [15.0, 5.0]), 2.0);
        close(rect_seg_dist([0.0, 0.0, 10.0, 10.0], [5.0, -1.0], [5.0, 11.0]), 0.0);
        close(rect_seg_dist([0.0, 0.0, 10.0, 10.0], [20.0, 20.0], [30.0, 20.0]), (10.0_f64).hypot(10.0));
        // clipBand / bandArea: the room cut to x in [2, 8] is 6 × 10 thick (less the hole if it lies inside)
        let room2 = UfhArea { id: "r2".into(), poly: vec![[2.0, 2.0], [8.0, 2.0], [8.0, 12.0], [2.0, 12.0]], holes: Vec::new() };
        close(band_area(&room2, 0, 2.0, 8.0), 60.0);
        close(band_area(&room, 0, 0.0, 12.0), 240.0 - 25.0);
        assert_eq!(clip_band(&sq, 0, 2.0, 8.0).len(), 4);

        // tidyPath: repeated points and straight middles dropped
        let tidy = tidy_path(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0]]);
        assert_eq!(tidy, vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0]]);
        assert_eq!(tidy_path(&[[0.0, 0.0, 0.0], [0.2, 0.0, 0.0]]).len(), 1);

        // bendsOf: a right-angle corner at 1 m, radius 80
        let l = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
        let (bends, short) = bends_of(&l, 80.0);
        assert!(short.is_none(), "{short:?}");
        assert_eq!(bends.len(), 1);
        let b = &bends[0];
        assert_eq!(b.i, 1);
        close(b.angle, std::f64::consts::FRAC_PI_2);
        close(b.t, 80.0);
        assert_eq!(b.p0, [920.0, 0.0, 0.0]);
        close(b.p1[0], 1000.0);
        close(b.p1[1], 80.0);
        close(b.n[1], 1.0);
        close(b.center[0], 920.0);
        close(b.center[1], 80.0);
        close(b.mid[0], 920.0 + 80.0 * (std::f64::consts::FRAC_PI_4).sin());
        close(b.mid[1], 80.0 - 80.0 * (std::f64::consts::FRAC_PI_4).cos());
        // a leg too short for its two tangents
        let (_, short) = bends_of(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 50.0, 0.0]], 80.0);
        let s = short.unwrap();
        assert!(!s.back);
        assert_eq!((s.leg, s.at), (Some(1), Some([1000.0, 50.0, 0.0])));
        close(s.have, 50.0);
        close(s.need, 80.0);
        // a turn back on itself
        let (bends, short) = bends_of(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [0.0, 0.0, 0.0]], 80.0);
        assert!(bends.is_empty());
        let s = short.unwrap();
        assert!(s.back);
        assert_eq!(s.at, Some([1000.0, 0.0, 0.0]));

        // filletPath on the right angle: the leg, six arc steps (π/12), the leg
        let f = fillet_path(&l, 80.0, std::f64::consts::PI / 12.0);
        assert!(f.ok, "{:?}", f.short);
        assert_eq!(f.bends.len(), 1);
        close(f.bends[0].angle, std::f64::consts::FRAC_PI_2);
        close(f.bends[0].radius, 80.0);
        assert_eq!(f.pts.first(), Some(&[0.0, 0.0, 0.0]));
        assert_eq!(f.pts.last(), Some(&[1000.0, 1000.0, 0.0]));
        assert_eq!(f.pts.len(), 9, "start, the corner, six arc points and the end");
        close(f.length, 920.0 + 80.0 * std::f64::consts::FRAC_PI_2 + 920.0);
        close(f.pts[1][0], 920.0);
        close(f.pts[7][0], 1000.0);
        close(f.pts[7][1], 80.0);
        // a short leg: not ok, with what was wrong
        let fs = fillet_path(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 50.0, 0.0]], 80.0, std::f64::consts::PI / 12.0);
        assert!(!fs.ok);
        assert_eq!(fs.short.unwrap().leg, Some(1));

        // pathClash: crossing paths clash, far ones do not; a path against itself leaves neighbours out; a U touching
        // itself clashes
        let pa = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1800.0, 0.0, 0.0]];
        let cross = vec![[700.0, -100.0, 0.0], [700.0, 100.0, 0.0]];
        assert!(path_clash(&pa, &cross, 18.0));
        let far = vec![[0.0, 500.0, 0.0], [1000.0, 500.0, 0.0]];
        assert!(!path_clash(&pa, &far, 18.0));
        assert!(!path_clash(&pa, &pa, 18.0), "a straight path never clashes with itself");
        let closed = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0], [0.0, 1000.0, 0.0], [0.0, 0.0, 0.0]];
        assert!(path_clash(&closed, &closed, 18.0), "a closed path comes back to its start");
    }
}
