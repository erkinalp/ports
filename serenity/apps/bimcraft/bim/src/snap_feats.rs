//! snap-feats.js — the points the elements of a level offer to every plan tool (0.12.2 FX.718; the JavaScript 0.14.0
//! `app/snap-feats.js`, over the `wallGeom` of `app/model-arcs.js`): column centres and corners, door and window edges
//! and centres, drafting-line ends and middles (and arc/circle ends, middle and centre), beam ends and middles, floor
//! corners and edge middles. Plan millimetres. The snap settings (`snap_core`) decide which of these are used; this
//! only lists them.

#![allow(clippy::arithmetic_side_effects)]

use crate::js::{max, min};

const DEG: f64 = std::f64::consts::PI / 180.0;

/// A wall with its centre line `a → b` and bulge (0 or absent = straight).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wall {
    pub guid: String,
    pub storey: f64,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub t: f64,
    pub bulge: f64,
}

/// A door or window on a wall: its near edge `offset` along the wall and its `width`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opening {
    pub wall_guid: String,
    pub offset: f64,
    pub width: f64,
}

/// A column: its centre, rectangle size and rotation (degrees), or `shape: "round"`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Column {
    pub storey: f64,
    pub at: [f64; 2],
    pub width: f64,
    pub depth: f64,
    pub angle: f64,
    pub shape: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Beam {
    pub storey: f64,
    pub a: [f64; 2],
    pub b: [f64; 2],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Floor {
    pub storey: f64,
    pub points: Vec<[f64; 2]>,
}

/// A drafting line: an open or closed polyline, or (with `center` and `radius > 0`) a circle or arc from `a0` to `a1`
/// degrees.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DraftLine {
    pub storey: f64,
    pub pts: Vec<[f64; 2]>,
    pub closed: bool,
    pub center: Option<[f64; 2]>,
    pub radius: f64,
    /// "circle" or anything else for an arc
    pub kind: String,
    pub a0: f64,
    pub a1: f64,
}

/// The elements of the plan a snap list is made from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SnapData {
    pub walls: Vec<Wall>,
    pub openings: Vec<Opening>,
    pub columns: Vec<Column>,
    pub beams: Vec<Beam>,
    pub floors: Vec<Floor>,
    pub lines: Vec<DraftLine>,
}

/// One snap point an element offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Feature {
    pub p: [f64; 2],
    /// "end", "mid", "centre" or "edge"
    pub kind: &'static str,
    /// "column", "opening", "beam", "floor", "line" or "arc"
    pub what: &'static str,
}

fn ok(p: &[f64; 2]) -> bool {
    p[0].is_finite() && p[1].is_finite()
}

fn mid(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

/// `columnPts(c)`: [centre, four corners] (a round column: the four quadrant points).
pub fn column_pts(c: &Column) -> Vec<[f64; 2]> {
    let a = c.angle * DEG;
    let (ca, sa) = (a.cos(), a.sin());
    let hw = c.width / 2.0;
    let depth = if c.depth != 0.0 { c.depth } else { c.width };
    let hd = depth / 2.0;
    let at = |x: f64, y: f64| [c.at[0] + x * ca - y * sa, c.at[1] + x * sa + y * ca];
    if c.shape == "round" {
        vec![c.at, at(hw, 0.0), at(0.0, hw), at(-hw, 0.0), at(0.0, -hw)]
    } else {
        vec![c.at, at(-hw, -hd), at(hw, -hd), at(hw, hd), at(-hw, hd)]
    }
}

/// The arc of a wall (bulge = tan(theta/4), + anticlockwise).
struct Arc {
    c: [f64; 2],
    r: f64,
    theta: f64,
    sg: f64,
    a0: f64,
}

fn arc_of(a: [f64; 2], b: [f64; 2], bulge: f64) -> Option<Arc> {
    let bg = if bulge.is_finite() { bulge } else { 0.0 };
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let c = dx.hypot(dy);
    if !(bg.abs() > 1e-9) || c < 1e-9 {
        return None;
    }
    let theta = 4.0 * bg.atan();
    let nl = [-dy / c, dx / c];
    let h = bg * c / 2.0;
    let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let midp = [m[0] - nl[0] * h, m[1] - nl[1] * h];
    let r = ((c / 2.0) * (c / 2.0) + h * h) / (2.0 * h.abs());
    let sg = if theta < 0.0 { -1.0 } else { 1.0 };
    let cpt = [midp[0] + nl[0] * r * sg, midp[1] + nl[1] * r * sg];
    let a0 = (a[1] - cpt[1]).atan2(a[0] - cpt[0]);
    Some(Arc { c: cpt, r, theta, sg, a0 })
}

/// A wall's centre line geometry: `at(s, off)` (s along the centre line from a; off to the left of the way the wall
/// runs), for straight and curved walls.
pub struct WallGeom {
    arc: Option<Arc>,
    a: [f64; 2],
    u: [f64; 2],
    n: [f64; 2],
    l: f64,
}

impl WallGeom {
    pub fn at(&self, s: f64, off: f64) -> [f64; 2] {
        if let Some(k) = &self.arc {
            let f = k.a0 + k.sg * s / k.r;
            let r = k.r - off * k.sg;
            [k.c[0] + r * f.cos(), k.c[1] + r * f.sin()]
        } else {
            [self.a[0] + self.u[0] * s + self.n[0] * off, self.a[1] + self.u[1] * s + self.n[1] * off]
        }
    }
    pub fn length(&self) -> f64 {
        self.l
    }
}

/// `wallGeom(wall)`
pub fn wall_geom(wall: &Wall) -> WallGeom {
    let a = wall.a;
    let b = wall.b;
    if let Some(k) = arc_of(a, b, wall.bulge) {
        let l = k.r * k.theta.abs();
        return WallGeom { arc: Some(k), a, u: [0.0, 0.0], n: [0.0, 0.0], l };
    }
    let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
    let l = if dist == 0.0 { 1e-9 } else { dist };
    let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    let n = [-u[1], u[0]];
    WallGeom { arc: None, a, u, n, l }
}

/// `featPoints({ walls, openings, columns, beams, floors, lines }, storey)`.
pub fn feat_points(data: &SnapData, storey: f64) -> Vec<Feature> {
    let mut out: Vec<Feature> = Vec::new();
    let mut add = |p: [f64; 2], kind: &'static str, what: &'static str| {
        if ok(&p) {
            out.push(Feature { p, kind, what });
        }
    };
    for c in &data.columns {
        if c.storey != storey || !ok(&c.at) {
            continue;
        }
        let pts = column_pts(c);
        if let Some(first) = pts.first() {
            add(*first, "centre", "column");
        }
        for q in pts.iter().skip(1) {
            add(*q, "end", "column");
        }
    }
    for o in &data.openings {
        let Some(w) = data.walls.iter().find(|w| w.guid == o.wall_guid) else { continue };
        if w.storey != storey || !(o.width > 0.0) {
            continue;
        }
        let g = wall_geom(w);
        let half = w.t / 2.0;
        let offs: Vec<f64> = if half > 0.0 { vec![-half, half] } else { vec![0.0] };
        for s in [o.offset, o.offset + o.width] {
            for off in &offs {
                add(g.at(s, *off), "edge", "opening");
            }
        }
        add(g.at(o.offset + o.width / 2.0, 0.0), "centre", "opening");
    }
    for b in &data.beams {
        if b.storey != storey {
            continue;
        }
        add(b.a, "end", "beam");
        add(b.b, "end", "beam");
        if ok(&b.a) && ok(&b.b) {
            add(mid(b.a, b.b), "mid", "beam");
        }
    }
    let ring = |pts: &[[f64; 2]], closed: bool, what: &'static str, add: &mut dyn FnMut([f64; 2], &'static str, &'static str)| {
        let n = pts.len();
        for (i, p) in pts.iter().enumerate() {
            add(*p, "end", what);
            if (i + 1 < n || closed)
                && let Some(q) = pts.get((i + 1) % n)
            {
                add(mid(*p, *q), "mid", what);
            }
        }
    };
    for f in &data.floors {
        if f.storey == storey && f.points.len() >= 3 {
            ring(&f.points, true, "floor", &mut add);
        }
    }
    for d in &data.lines {
        if d.storey != storey || d.pts.len() < 2 {
            continue;
        }
        if let Some(center) = d.center
            && d.radius > 0.0
        {
            let at = |a: f64| {
                let ar = a * std::f64::consts::PI / 180.0;
                [center[0] + d.radius * ar.cos(), center[1] + d.radius * ar.sin()]
            };
            add(center, "centre", "arc");
            if d.kind == "circle" {
                for a in [0.0, 90.0, 180.0, 270.0] {
                    add(at(a), "end", "arc");
                }
            } else {
                add(at(d.a0), "end", "arc");
                add(at(d.a1), "end", "arc");
                add(at((d.a0 + d.a1) / 2.0), "mid", "arc");
            }
            continue;
        }
        ring(&d.pts, d.closed, "line", &mut add);
    }
    out
}

/// A helper the snap core may want to clamp an opening's projection: `(left, right)` bounds of a group of windows.
pub fn span_bounds(windows: &[Opening]) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for w in windows {
        lo = min(lo, w.offset);
        hi = max(hi, w.offset + w.width);
    }
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by<'a>(list: &'a [Feature], kind: &str, what: &str) -> Vec<&'a Feature> {
        list.iter().filter(|f| f.kind == kind && f.what == what).collect()
    }

    #[test]
    fn feature_points_as_the_js() {
        let data = SnapData {
            walls: vec![Wall { guid: "w".into(), storey: 1.0, a: [0.0, 0.0], b: [6000.0, 0.0], t: 200.0, bulge: 0.0 }],
            openings: vec![Opening { wall_guid: "w".into(), offset: 1000.0, width: 900.0 }],
            columns: vec![Column { storey: 1.0, at: [1000.0, 1000.0], width: 400.0, depth: 400.0, angle: 0.0, shape: String::new() }],
            beams: vec![Beam { storey: 1.0, a: [0.0, 0.0], b: [4000.0, 0.0] }],
            floors: vec![Floor { storey: 1.0, points: vec![[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]] }],
            lines: vec![
                DraftLine { storey: 1.0, pts: vec![[0.0, 0.0], [100.0, 100.0]], closed: false, ..DraftLine::default() },
                DraftLine { storey: 2.0, pts: vec![[0.0, 0.0], [9.0, 9.0]], closed: false, ..DraftLine::default() },
            ],
        };
        let list = feat_points(&data, 1.0);
        assert_eq!(by(&list, "centre", "column").len(), 1);
        assert_eq!(by(&list, "end", "column").len(), 4);
        assert_eq!(by(&list, "edge", "opening").len(), 4);
        assert_eq!(by(&list, "centre", "opening").len(), 1);
        let c = by(&list, "centre", "opening")[0].p;
        assert!((c[0] - 1450.0).abs() < 1e-9 && c[1].abs() < 1e-9);
        assert_eq!(by(&list, "end", "beam").len(), 2);
        assert_eq!(by(&list, "mid", "beam").len(), 1);
        assert_eq!(by(&list, "end", "floor").len(), 4);
        assert_eq!(by(&list, "mid", "floor").len(), 4);
        assert_eq!(by(&list, "end", "line").len(), 2);
        assert_eq!(by(&list, "mid", "line").len(), 1);
        assert!(!list.iter().any(|f| f.p[0] == 9.0));
    }

    #[test]
    fn curved_wall_columns_and_arcs() {
        let data = SnapData {
            walls: vec![Wall { guid: "w".into(), storey: 1.0, a: [0.0, 0.0], b: [6000.0, 0.0], t: 200.0, bulge: 0.2 }],
            openings: vec![Opening { wall_guid: "w".into(), offset: 1000.0, width: 900.0 }],
            ..SnapData::default()
        };
        let ps = feat_points(&data, 1.0);
        assert_eq!(ps.len(), 5);
        let p0 = ps.first().unwrap().p;
        assert!((p0[0] - 918.8274238077538).abs() < 1e-6 && (p0[1] + 420.9396210772684).abs() < 1e-6, "{p0:?}");
        let ring = column_pts(&Column { at: [0.0, 0.0], width: 400.0, shape: "round".into(), ..Column::default() });
        assert_eq!(ring.len(), 5);
        assert_eq!(ring.get(2), Some(&[0.0, 200.0]));
        let rot = column_pts(&Column { at: [1000.0, 1000.0], width: 400.0, depth: 200.0, angle: 30.0, ..Column::default() });
        assert!((rot.get(1).unwrap()[0] - 876.7949192431122).abs() < 1e-9);
        let line_data = SnapData {
            lines: vec![
                DraftLine {
                    storey: 1.0,
                    pts: vec![[0.0, 0.0], [1.0, 1.0]],
                    center: Some([0.0, 0.0]),
                    radius: 1000.0,
                    kind: "circle".into(),
                    ..DraftLine::default()
                },
                DraftLine {
                    storey: 1.0,
                    pts: vec![[0.0, 0.0], [1.0, 1.0]],
                    center: Some([0.0, 0.0]),
                    radius: 1000.0,
                    a0: 0.0,
                    a1: 90.0,
                    ..DraftLine::default()
                },
            ],
            ..SnapData::default()
        };
        let lf = feat_points(&line_data, 1.0);
        assert_eq!(by(&lf, "centre", "arc").len(), 2);
        assert_eq!(by(&lf, "end", "arc").len(), 6);
        assert_eq!(by(&lf, "mid", "arc").len(), 1);
        let m = by(&lf, "mid", "arc")[0].p;
        assert!((m[0] - 707.1067811865476).abs() < 1e-9 && (m[1] - 707.1067811865474).abs() < 1e-9);
        assert_eq!(span_bounds(&[Opening { offset: 100.0, width: 50.0, ..Opening::default() }]), (100.0, 150.0));
    }
}
