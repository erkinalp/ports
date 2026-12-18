//! shapes-shelf.js (0.14 MW.445, lane 1) — the recipes behind the Shapes shelf: each is a pure function from sizes to
//! a closed solid standing on z = 0, centred on x = 0 and y = 0; sizes have defaults and limits; solidCheck says
//! whether a recipe's solid is closed, outward and finite. Ported from `modelcraft-v0.14.0/app/shapes-shelf.js`.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

pub const TAU: f64 = PI * 2.0;
const SEG: usize = 48;

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub k: &'static str,
    pub def: f64,
    pub min: f64,
    pub max: f64,
    pub int: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub pts: Vec<[f64; 3]>,
    pub faces: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bbox {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct SolidCheck {
    pub closed: bool,
    pub volume: f64,
    pub bbox: Bbox,
    pub errors: Vec<&'static str>,
}

fn l(k: &'static str, def: f64) -> Param {
    Param { k, def, min: 0.001, max: 1000.0, int: false }
}
fn n(k: &'static str, def: f64, min: f64, max: f64) -> Param {
    Param { k, def, min, max, int: true }
}
fn r(k: &'static str, def: f64, min: f64, max: f64) -> Param {
    Param { k, def, min, max, int: false }
}
fn lim(k: &'static str, def: f64, min: f64, max: f64) -> Param {
    Param { k, def, min, max, int: false }
}

/// The 42 recipes in shelf order: (id, group).
pub const SHAPES: &[(&str, &str)] = &[
    ("box", "basic"),
    ("cylinder", "basic"),
    ("cone", "basic"),
    ("sphere", "basic"),
    ("halfSphere", "basic"),
    ("pyramid", "basic"),
    ("wedge", "basic"),
    ("tube", "basic"),
    ("torus", "basic"),
    ("prism", "basic"),
    ("capsule", "basic"),
    ("frustum", "basic"),
    ("bipyramid", "basic"),
    ("bowl", "basic"),
    ("spindle", "basic"),
    ("star", "flat"),
    ("ring", "flat"),
    ("ovalRing", "flat"),
    ("heart", "flat"),
    ("arrow", "flat"),
    ("cross", "flat"),
    ("gear", "flat"),
    ("drop", "flat"),
    ("crescent", "flat"),
    ("bubble", "flat"),
    ("roundedRect", "flat"),
    ("ellipse", "flat"),
    ("semicircle", "flat"),
    ("trapezoid", "flat"),
    ("lShape", "flat"),
    ("tShape", "flat"),
    ("uShape", "flat"),
    ("chevron", "flat"),
    ("bolt", "flat"),
    ("diamond", "flat"),
    ("stairs", "building"),
    ("arch", "building"),
    ("roof", "building"),
    ("wallOpening", "building"),
    ("column", "building"),
    ("ziggurat", "building"),
    ("iBeam", "building"),
];
pub const GROUPS: &[&str] = &["basic", "flat", "building"];

pub fn shape_ids() -> Vec<&'static str> {
    SHAPES.iter().map(|(id, _)| *id).collect()
}

pub fn shape_sizes(id: &str) -> Option<Vec<Param>> {
    Some(match id {
        "box" | "wedge" => vec![l("width", 1.0), l("depth", 1.0), l("height", 1.0)],
        "cylinder" | "cone" => vec![l("radius", 0.5), l("height", 1.0)],
        "sphere" | "halfSphere" => vec![l("radius", 0.5)],
        "pyramid" => vec![l("width", 1.0), l("height", 1.0)],
        "tube" => vec![l("radius", 0.5), r("wall", 0.2, 0.02, 0.9), l("height", 1.0)],
        "torus" => vec![l("radius", 0.5), r("ratio", 0.25, 0.05, 0.95)],
        "prism" => vec![n("sides", 6.0, 3.0, 64.0), l("radius", 0.5), l("height", 1.0)],
        "capsule" => vec![l("radius", 0.25), lim("length", 1.0, 0.002, 1000.0)],
        "frustum" => vec![l("radius", 0.5), r("top", 0.5, 0.05, 0.95), l("height", 1.0)],
        "bipyramid" => vec![n("sides", 4.0, 3.0, 64.0), l("radius", 0.5), l("height", 1.0)],
        "bowl" => vec![l("radius", 0.5), r("wall", 0.1, 0.02, 0.5)],
        "spindle" => vec![l("radius", 0.3), l("height", 1.0)],
        "star" => vec![n("points", 5.0, 3.0, 24.0), l("size", 1.0), r("inner", 0.45, 0.15, 0.9), l("thickness", 0.2)],
        "ring" => vec![l("size", 1.0), r("wall", 0.25, 0.03, 0.9), l("thickness", 0.2)],
        "ovalRing" => vec![l("width", 1.4), l("height", 1.0), r("wall", 0.25, 0.03, 0.9), l("thickness", 0.2)],
        "heart" => vec![l("width", 1.0), l("height", 0.9), l("thickness", 0.2)],
        "arrow" => vec![l("width", 1.4), l("height", 0.8), r("shaft", 0.4, 0.1, 0.8), l("thickness", 0.2)],
        "cross" => vec![l("size", 1.0), r("arm", 0.33, 0.1, 0.8), l("thickness", 0.2)],
        "gear" => vec![n("teeth", 12.0, 6.0, 60.0), l("size", 1.0), r("tooth", 0.18, 0.05, 0.4), l("thickness", 0.2)],
        "drop" => vec![l("width", 0.7), l("height", 1.0), l("thickness", 0.2)],
        "crescent" => vec![l("size", 1.0), r("thickness_ratio", 0.55, 0.45, 0.9), l("thickness", 0.2)],
        "bubble" => vec![l("width", 1.2), l("height", 0.9), r("tail", 0.25, 0.1, 0.5), l("thickness", 0.2)],
        "roundedRect" => vec![l("width", 1.2), l("height", 0.8), r("corner", 0.25, 0.02, 0.5), l("thickness", 0.2)],
        "ellipse" => vec![l("width", 1.4), l("height", 1.0), l("thickness", 0.2)],
        "semicircle" => vec![l("width", 1.0), l("thickness", 0.2)],
        "trapezoid" => vec![l("width", 1.2), l("height", 0.7), r("top", 0.5, 0.05, 0.95), l("thickness", 0.2)],
        "lShape" => vec![l("width", 1.0), l("height", 1.0), r("arm", 0.35, 0.1, 0.9), l("thickness", 0.2)],
        "tShape" => vec![l("width", 1.0), l("height", 1.0), r("arm", 0.3, 0.1, 0.8), l("thickness", 0.2)],
        "uShape" => vec![l("width", 1.0), l("height", 1.0), r("arm", 0.3, 0.1, 0.45), l("thickness", 0.2)],
        "chevron" => vec![l("width", 1.0), l("height", 1.0), r("arm", 0.3, 0.1, 0.6), l("thickness", 0.2)],
        "bolt" => vec![l("width", 0.6), l("height", 1.0), l("thickness", 0.2)],
        "diamond" => vec![l("width", 0.8), l("height", 1.2), l("thickness", 0.2)],
        "stairs" => vec![n("steps", 5.0, 2.0, 40.0), l("width", 1.0), l("run", 2.0), l("height", 1.0)],
        "arch" => vec![l("width", 2.0), l("height", 2.5), l("depth", 0.4), r("opening", 0.5, 0.1, 0.9)],
        "roof" => vec![l("width", 2.0), l("length", 3.0), l("height", 1.0)],
        "wallOpening" => vec![l("width", 3.0), l("height", 2.5), l("depth", 0.2), r("opening", 0.35, 0.1, 0.8)],
        "column" => vec![l("radius", 0.25), l("height", 3.0)],
        "ziggurat" => vec![n("levels", 4.0, 2.0, 20.0), l("width", 2.0), l("height", 1.5)],
        "iBeam" => vec![l("width", 0.3), l("height", 0.5), l("length", 3.0), r("web", 0.2, 0.05, 0.6)],
        _ => return None,
    })
}

pub fn default_sizes(id: &str) -> Option<HashMap<String, f64>> {
    let p = shape_sizes(id)?;
    Some(p.into_iter().map(|q| (q.k.to_string(), q.def)).collect())
}

pub fn clamp_sizes(id: &str, sizes: Option<&HashMap<String, f64>>) -> Option<HashMap<String, f64>> {
    let params = shape_sizes(id)?;
    let mut out = HashMap::new();
    for q in params {
        let mut v = sizes.and_then(|s| s.get(q.k)).copied().unwrap_or(f64::NAN);
        if !v.is_finite() {
            v = q.def;
        }
        if q.int {
            v = v.round();
        }
        out.insert(q.k.to_string(), v.clamp(q.min, q.max));
    }
    Some(out)
}

pub fn make_shape(id: &str, sizes: Option<&HashMap<String, f64>>) -> Option<Shape> {
    let p = clamp_sizes(id, sizes)?;
    let g = |k: &str| p.get(k).copied().unwrap_or(f64::NAN);
    Some(build(id, &g)?)
}

// ---- 2D helpers ----

type P2 = [f64; 2];
fn area2(l: &[P2]) -> f64 {
    let mut a = 0.0;
    for i in 0..l.len() {
        let p = l[i];
        let q = l[(i + 1) % l.len()];
        a += p[0] * q[1] - q[0] * p[1];
    }
    a
}
fn ccw(l: &[P2]) -> Vec<P2> {
    let mut v = l.to_vec();
    if area2(&v) < 0.0 {
        v.reverse();
    }
    v
}
fn arc(cx: f64, cy: f64, rx: f64, ry: f64, a0: f64, a1: f64, n: usize) -> Vec<P2> {
    (0..=n)
        .map(|i| {
            let a = a0 + ((a1 - a0) * i as f64) / n as f64;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}
fn circle(r: f64, n: usize, phase: f64) -> Vec<P2> {
    (0..n)
        .map(|i| {
            let a = phase + TAU * i as f64 / n as f64;
            [r * a.cos(), r * a.sin()]
        })
        .collect()
}
fn fit(loop_: &[P2], w: f64, h: f64) -> Vec<P2> {
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for p in loop_ {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        y0 = y0.min(p[1]);
        y1 = y1.max(p[1]);
    }
    let sx = if (x1 - x0) != 0.0 { w / (x1 - x0) } else { w };
    let sy = if (y1 - y0) != 0.0 { h / (y1 - y0) } else { h };
    let cx = (x0 + x1) / 2.0;
    loop_.iter().map(|p| [(p[0] - cx) * sx, (p[1] - y0) * sy]).collect()
}

fn extrude(loop_: &[P2], h: f64) -> Shape {
    let p = ccw(loop_);
    let n = p.len();
    let mut pts = Vec::new();
    for q in &p {
        pts.push([q[0], q[1], 0.0]);
    }
    for q in &p {
        pts.push([q[0], q[1], h]);
    }
    let mut faces = Vec::new();
    faces.push((0..n).rev().collect());
    faces.push((0..n).map(|i| n + i).collect());
    for i in 0..n {
        let j = (i + 1) % n;
        faces.push(vec![i, j, n + j, n + i]);
    }
    Shape { pts, faces }
}
fn extrude_xz(loop_: &[P2], d: f64) -> Shape {
    let s = extrude(loop_, d);
    Shape {
        pts: s.pts.iter().map(|p| [p[0], p[2] - d / 2.0, p[1]]).collect(),
        faces: s.faces.iter().map(|f| f.iter().rev().copied().collect()).collect(),
    }
}
fn revolve(prof: &[P2], n: usize, closed: bool, phase: f64) -> Shape {
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut idx: Vec<usize> = Vec::new();
    for pr in prof {
        if pr[0] <= 1e-12 {
            idx.push(pts.len());
            pts.push([0.0, 0.0, pr[1]]);
        } else {
            let base = pts.len();
            for k in 0..n {
                pts.push([pr[0] * (phase + TAU * k as f64 / n as f64).cos(), pr[0] * (phase + TAU * k as f64 / n as f64).sin(), pr[1]]);
            }
            idx.push(base);
        }
    }
    let ring = |i: usize| prof.get(i).copied().unwrap_or([0.0, 0.0])[0] > 1e-12;
    let at = |i: usize, k: usize| -> usize {
        let base = idx.get(i).copied().unwrap_or(0);
        if ring(i) { base + (k % n) } else { base }
    };
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let mut seg = |a: usize, b: usize| {
        for k in 0..n {
            if ring(a) && ring(b) {
                faces.push(vec![at(a, k), at(a, k + 1), at(b, k + 1), at(b, k)]);
            } else if ring(a) {
                faces.push(vec![at(a, k), at(a, k + 1), at(b, 0)]);
            } else if ring(b) {
                faces.push(vec![at(a, 0), at(b, k + 1), at(b, k)]);
            }
        }
    };
    for i in 0..prof.len().saturating_sub(1) {
        seg(i, i + 1);
    }
    if closed {
        seg(prof.len().saturating_sub(1), 0);
    }
    Shape { pts, faces }
}
fn frame(outer: &[P2], inner: &[P2], h: f64) -> Shape {
    let o = ccw(outer);
    let ii = ccw(inner);
    let n = o.len();
    let mut pts = Vec::new();
    for q in &o {
        pts.push([q[0], q[1], 0.0]);
    }
    for q in &ii {
        pts.push([q[0], q[1], 0.0]);
    }
    for q in &o {
        pts.push([q[0], q[1], h]);
    }
    for q in &ii {
        pts.push([q[0], q[1], h]);
    }
    let (o0, i0, o1, i1) = (0usize, n, 2 * n, 3 * n);
    let mut faces = Vec::new();
    for k in 0..n {
        let j = (k + 1) % n;
        faces.push(vec![o1 + k, o1 + j, i1 + j, i1 + k]);
        faces.push(vec![o0 + k, i0 + k, i0 + j, o0 + j]);
        faces.push(vec![o0 + k, o0 + j, o1 + j, o1 + k]);
        faces.push(vec![i0 + j, i0 + k, i1 + k, i1 + j]);
    }
    Shape { pts, faces }
}
fn frame_xz(outer: &[P2], inner: &[P2], d: f64) -> Shape {
    let s = frame(outer, inner, d);
    Shape {
        pts: s.pts.iter().map(|p| [p[0], p[2] - d / 2.0, p[1]]).collect(),
        faces: s.faces.iter().map(|f| f.iter().rev().copied().collect()).collect(),
    }
}
fn rrect(w: f64, h: f64, r: f64, seg: usize) -> Vec<P2> {
    let r = r.min(w / 2.0).min(h / 2.0);
    if r <= 1e-9 {
        return vec![[-w / 2.0, 0.0], [w / 2.0, 0.0], [w / 2.0, h], [-w / 2.0, h]];
    }
    let mut v = Vec::new();
    v.extend(arc(w / 2.0 - r, r, r, r, -PI / 2.0, 0.0, seg));
    v.extend(arc(w / 2.0 - r, h - r, r, r, 0.0, PI / 2.0, seg));
    v.extend(arc(-w / 2.0 + r, h - r, r, r, PI / 2.0, PI, seg));
    v.extend(arc(-w / 2.0 + r, r, r, r, PI, 1.5 * PI, seg));
    v
}

fn stepped_pyramid(levels: usize, width: f64, height: f64) -> Shape {
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let dz = height / levels as f64;
    let inset = width / 2.0 / levels as f64;
    let ring = |z: f64, half: f64, pts: &mut Vec<[f64; 3]>| -> usize {
        let b = pts.len();
        for [x, y] in [[-half, -half], [half, -half], [half, half], [-half, half]] {
            pts.push([x, y, z]);
        }
        b
    };
    let mut rows: Vec<(usize, usize)> = Vec::new();
    for i in 0..levels {
        let half = width / 2.0 - i as f64 * inset;
        rows.push((ring(i as f64 * dz, half, &mut pts), ring((i + 1) as f64 * dz, half, &mut pts)));
    }
    if let Some((b0, _)) = rows.first() {
        faces.push(vec![b0 + 3, b0 + 2, b0 + 1, *b0]);
    }
    for i in 0..levels {
        let Some((b, t)) = rows.get(i).copied() else { continue };
        for k in 0..4 {
            faces.push(vec![b + k, b + (k + 1) % 4, t + (k + 1) % 4, t + k]);
        }
        if i + 1 < levels
            && let Some((nb, _)) = rows.get(i + 1).copied()
        {
            for k in 0..4 {
                faces.push(vec![t + k, t + (k + 1) % 4, nb + (k + 1) % 4, nb + k]);
            }
        }
    }
    if let Some((_, top)) = rows.last().copied() {
        faces.push(vec![top, top + 1, top + 2, top + 3]);
    }
    Shape { pts, faces }
}

fn build(id: &str, g: &dyn Fn(&str) -> f64) -> Option<Shape> {
    let flat = |loop_: Vec<P2>| extrude(&loop_, g("thickness"));
    Some(match id {
        "box" => extrude(
            &[
                [-g("width") / 2.0, -g("depth") / 2.0],
                [g("width") / 2.0, -g("depth") / 2.0],
                [g("width") / 2.0, g("depth") / 2.0],
                [-g("width") / 2.0, g("depth") / 2.0],
            ],
            g("height"),
        ),
        "cylinder" => revolve(&[[0.0, 0.0], [g("radius"), 0.0], [g("radius"), g("height")], [0.0, g("height")]], SEG, false, 0.0),
        "cone" => revolve(&[[0.0, 0.0], [g("radius"), 0.0], [0.0, g("height")]], SEG, false, 0.0),
        "sphere" => {
            let n = 24usize;
            let prof: Vec<P2> = arc(0.0, g("radius"), g("radius"), g("radius"), -PI / 2.0, PI / 2.0, n)
                .iter()
                .enumerate()
                .map(|(i, p)| if i == 0 || i == n { [0.0, p[1]] } else { *p })
                .collect();
            revolve(&prof, SEG, false, 0.0)
        }
        "halfSphere" => {
            let r = g("radius");
            let mut prof = vec![[0.0, 0.0]];
            let a = arc(0.0, 0.0, r, r, 0.0, PI / 2.0, 12);
            for (i, p) in a.iter().enumerate() {
                prof.push(if i + 1 == a.len() { [0.0, p[1]] } else { *p });
            }
            revolve(&prof, SEG, false, 0.0)
        }
        "pyramid" => revolve(&[[0.0, 0.0], [g("width") / 2.0_f64.sqrt(), 0.0], [0.0, g("height")]], 4, false, PI / 4.0),
        "wedge" => extrude_xz(&[[-g("width") / 2.0, 0.0], [g("width") / 2.0, 0.0], [g("width") / 2.0, g("height")]], g("depth")),
        "tube" => frame(&circle(g("radius"), SEG, 0.0), &circle(g("radius") * (1.0 - g("wall")), SEG, 0.0), g("height")),
        "torus" => {
            let r = g("radius") * g("ratio");
            let rr = g("radius") - r;
            let mut prof = arc(rr, r, r, r, -PI / 2.0, 1.5 * PI, 16);
            prof.pop();
            revolve(&prof, SEG, true, 0.0)
        }
        "prism" => extrude(&circle(g("radius"), g("sides") as usize, PI / 2.0), g("height")),
        "capsule" => {
            let r = g("radius");
            let len = g("length").max(2.0 * r + 1e-6);
            let a = arc(0.0, len - r, r, r, 0.0, PI / 2.0, 10);
            let top: Vec<P2> = a.iter().enumerate().map(|(i, p)| if i + 1 == a.len() { [0.0, p[1]] } else { *p }).collect();
            let b = arc(0.0, r, r, r, -PI / 2.0, 0.0, 10);
            let bot: Vec<P2> = b.iter().enumerate().map(|(i, p)| if i == 0 { [0.0, p[1]] } else { *p }).collect();
            let mut prof = bot;
            prof.extend(top);
            revolve(&prof, SEG, false, 0.0)
        }
        "frustum" => revolve(&[[0.0, 0.0], [g("radius"), 0.0], [g("radius") * g("top"), g("height")], [0.0, g("height")]], SEG, false, 0.0),
        "bipyramid" => revolve(&[[0.0, 0.0], [g("radius"), g("height") / 2.0], [0.0, g("height")]], g("sides") as usize, false, 0.0),
        "bowl" => {
            let ro = g("radius");
            let ri = ro * (1.0 - g("wall"));
            let outer = arc(0.0, ro, ro, ro, -PI / 2.0, 0.0, 12);
            let inner = arc(0.0, ro, ri, ri, 0.0, -PI / 2.0, 12);
            let mut prof = vec![[0.0, 0.0]];
            prof.extend(outer.iter().skip(1));
            prof.extend(inner.iter().take(inner.len().saturating_sub(1)));
            prof.push([0.0, ro - ri]);
            revolve(&prof, SEG, false, 0.0)
        }
        "spindle" => {
            let r = g("radius");
            let h = g("height");
            let mut prof = vec![[0.0, 0.0]];
            let a = arc(0.0, 0.0, r, h / 2.0, -PI / 2.0, PI / 2.0, 14);
            for p in a.iter().skip(1).take(a.len().saturating_sub(2)) {
                prof.push([p[0], p[1] + h / 2.0]);
            }
            prof.push([0.0, h]);
            revolve(&prof, SEG, false, 0.0)
        }
        "star" => {
            let mut pts: Vec<P2> = Vec::new();
            let r0 = g("size") / 2.0;
            let points = g("points") as usize;
            for i in 0..points * 2 {
                let a = PI / 2.0 + PI * i as f64 / points as f64;
                let r = if i % 2 == 1 { r0 * g("inner") } else { r0 };
                pts.push([r * a.cos(), r * a.sin()]);
            }
            flat(pts)
        }
        "ring" => frame(&circle(g("size") / 2.0, SEG, 0.0), &circle((g("size") / 2.0) * (1.0 - g("wall")), SEG, 0.0), g("thickness")),
        "ovalRing" => {
            let mut o = arc(0.0, 0.0, g("width") / 2.0, g("height") / 2.0, 0.0, TAU, SEG);
            o.pop();
            let mut ii = arc(0.0, 0.0, (g("width") / 2.0) * (1.0 - g("wall")), (g("height") / 2.0) * (1.0 - g("wall")), 0.0, TAU, SEG);
            ii.pop();
            frame(&o, &ii, g("thickness"))
        }
        "heart" => {
            let raw: Vec<P2> = (0..72)
                .map(|i| {
                    let t = TAU * i as f64 / 72.0;
                    [16.0 * t.sin().powi(3), 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()]
                })
                .collect();
            flat(fit(&raw, g("width"), g("height")))
        }
        "arrow" => {
            let w = g("width");
            let h = g("height");
            let s = h * g("shaft") / 2.0;
            let neck = w * 0.1;
            flat(fit(
                &[
                    [-w / 2.0, h / 2.0 - s],
                    [neck, h / 2.0 - s],
                    [neck, 0.0],
                    [w / 2.0, h / 2.0],
                    [neck, h],
                    [neck, h / 2.0 + s],
                    [-w / 2.0, h / 2.0 + s],
                ],
                w,
                h,
            ))
        }
        "cross" => {
            let a = g("size") * g("arm") / 2.0;
            let s = g("size") / 2.0;
            flat(vec![
                [-a, 0.0],
                [a, 0.0],
                [a, s - a],
                [s, s - a],
                [s, s + a],
                [a, s + a],
                [a, 2.0 * s],
                [-a, 2.0 * s],
                [-a, s + a],
                [-s, s + a],
                [-s, s - a],
                [-a, s - a],
            ])
        }
        "gear" => {
            let ro = g("size") / 2.0;
            let rr = ro * (1.0 - g("tooth"));
            let teeth = g("teeth") as usize;
            let pitch = TAU / teeth as f64;
            let mut pts: Vec<P2> = Vec::new();
            for i in 0..teeth {
                let a = i as f64 * pitch;
                for (f, r) in [(0.0, rr), (0.15, ro), (0.45, ro), (0.6, rr)] {
                    pts.push([r * (a + f * pitch).cos(), r * (a + f * pitch).sin()]);
                }
            }
            flat(pts)
        }
        "drop" => {
            let raw: Vec<P2> = (0..64)
                .map(|i| {
                    let t = TAU * i as f64 / 64.0;
                    [t.sin() * (t / 2.0).sin(), t.cos()]
                })
                .collect();
            flat(fit(&raw, g("width"), g("height")))
        }
        "crescent" => {
            let ro = 1.0;
            let rho = 0.8;
            let d = rho - ro * (1.0 - g("thickness_ratio"));
            let xs = (d * d + ro * ro - rho * rho) / (2.0 * d);
            let ys = (ro * ro - xs * xs).max(0.0).sqrt();
            let a0 = ys.atan2(xs);
            let pb = ys.atan2(xs - d);
            let pa = -pb;
            let outer = arc(0.0, 0.0, ro, ro, a0, TAU - a0, 40);
            let inner = arc(d, 0.0, rho, rho, pa, pb - TAU, 40);
            let mut raw: Vec<P2> = outer.iter().take(outer.len().saturating_sub(1)).copied().collect();
            raw.extend(inner.iter().take(inner.len().saturating_sub(1)));
            flat(fit(&raw, g("size"), g("size")))
        }
        "bubble" => {
            let th = g("height") * g("tail");
            let bh = g("height") - th;
            let body: Vec<P2> = rrect(g("width"), bh, bh * 0.3, 6).iter().map(|p| [p[0], p[1] + th]).collect();
            let bottom: Vec<P2> = body.iter().filter(|p| (p[1] - th).abs() < 1e-9).copied().collect();
            let xl = bottom.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
            let xr = bottom.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
            let t0 = xl + (xr - xl) * 0.18;
            let t1 = t0 + (xr - xl) * 0.16;
            let mut out: Vec<P2> = Vec::new();
            let mut done = false;
            for i in 0..body.len() {
                out.push(body[i]);
                let nx = body[(i + 1) % body.len()];
                if !done
                    && (body[i][1] - th).abs() < 1e-9
                    && (nx[1] - th).abs() < 1e-9
                    && nx[0] > body[i][0]
                    && body[i][0] <= t0
                    && nx[0] >= t1
                {
                    out.push([t0, th]);
                    out.push([t0 - (t1 - t0) * 0.2, 0.0]);
                    out.push([t1, th]);
                    done = true;
                }
            }
            flat(out)
        }
        "roundedRect" => flat(rrect(g("width"), g("height"), g("width").min(g("height")) * g("corner"), 8)),
        "ellipse" => {
            let mut v = arc(0.0, g("height") / 2.0, g("width") / 2.0, g("height") / 2.0, 0.0, TAU, SEG);
            v.pop();
            flat(v)
        }
        "semicircle" => flat(arc(0.0, 0.0, g("width") / 2.0, g("width") / 2.0, 0.0, PI, 32)),
        "trapezoid" => flat(vec![
            [-g("width") / 2.0, 0.0],
            [g("width") / 2.0, 0.0],
            [(g("width") * g("top")) / 2.0, g("height")],
            [(-g("width") * g("top")) / 2.0, g("height")],
        ]),
        "lShape" => {
            let a = g("width") * g("arm");
            let b = g("height") * g("arm");
            flat(vec![
                [-g("width") / 2.0, 0.0],
                [g("width") / 2.0, 0.0],
                [g("width") / 2.0, b],
                [-g("width") / 2.0 + a, b],
                [-g("width") / 2.0 + a, g("height")],
                [-g("width") / 2.0, g("height")],
            ])
        }
        "tShape" => {
            let a = g("width") * g("arm") / 2.0;
            let b = g("height") * g("arm");
            flat(vec![
                [-a, 0.0],
                [a, 0.0],
                [a, g("height") - b],
                [g("width") / 2.0, g("height") - b],
                [g("width") / 2.0, g("height")],
                [-g("width") / 2.0, g("height")],
                [-g("width") / 2.0, g("height") - b],
                [-a, g("height") - b],
            ])
        }
        "uShape" => {
            let a = g("width") * g("arm");
            let b = g("height") * g("arm");
            flat(vec![
                [-g("width") / 2.0, 0.0],
                [g("width") / 2.0, 0.0],
                [g("width") / 2.0, g("height")],
                [g("width") / 2.0 - a, g("height")],
                [g("width") / 2.0 - a, b],
                [-g("width") / 2.0 + a, b],
                [-g("width") / 2.0 + a, g("height")],
                [-g("width") / 2.0, g("height")],
            ])
        }
        "chevron" => {
            let a = g("height") * g("arm");
            flat(vec![
                [-g("width") / 2.0, 0.0],
                [0.0, g("height") - a],
                [g("width") / 2.0, 0.0],
                [g("width") / 2.0, a],
                [0.0, g("height")],
                [-g("width") / 2.0, a],
            ])
        }
        "bolt" => flat(fit(
            &[[0.1, 1.0], [-0.45, 0.1], [-0.05, 0.1], [-0.2, -1.0], [0.45, -0.05], [0.05, -0.05], [0.25, 1.0]],
            g("width"),
            g("height"),
        )),
        "diamond" => {
            flat(vec![[0.0, 0.0], [g("width") / 2.0, g("height") / 2.0], [0.0, g("height")], [-g("width") / 2.0, g("height") / 2.0]])
        }
        "stairs" => {
            let steps = g("steps") as usize;
            let run = g("run");
            let height = g("height");
            let mut loop_ = vec![[-run / 2.0, 0.0]];
            let dx = run / steps as f64;
            let dz = height / steps as f64;
            for i in 0..steps {
                loop_.push([-run / 2.0 + i as f64 * dx, (i + 1) as f64 * dz]);
                loop_.push([-run / 2.0 + (i + 1) as f64 * dx, (i + 1) as f64 * dz]);
            }
            loop_.push([run / 2.0, 0.0]);
            let mut clean: Vec<P2> = Vec::new();
            for (i, q) in loop_.iter().enumerate() {
                if i == 0 || (q[0] - loop_[i - 1][0]).hypot(q[1] - loop_[i - 1][1]) > 1e-12 {
                    clean.push(*q);
                }
            }
            extrude_xz(&clean, g("width"))
        }
        "arch" => {
            let width = g("width");
            let height = g("height");
            let wi = width * g("opening");
            let ri = wi / 2.0;
            let hs = (height * 0.8).min(height - 0.05 * height).max(0.0) - ri;
            let crown = hs + ri;
            let c = if crown >= height { height * 0.9 - ri } else { hs };
            let mut loop_ = vec![[-width / 2.0, 0.0], [-ri, 0.0], [-ri, c]];
            let a = arc(0.0, c, ri, ri, PI, 0.0, 20);
            loop_.extend(a.iter().skip(1).take(a.len().saturating_sub(2)));
            loop_.push([ri, c]);
            loop_.push([ri, 0.0]);
            loop_.push([width / 2.0, 0.0]);
            loop_.push([width / 2.0, height]);
            loop_.push([-width / 2.0, height]);
            extrude_xz(&loop_, g("depth"))
        }
        "roof" => extrude_xz(&[[-g("width") / 2.0, 0.0], [g("width") / 2.0, 0.0], [0.0, g("height")]], g("length")),
        "wallOpening" => {
            let ow = g("width") * g("opening");
            let oh = g("height") * 0.5;
            let ox0 = -ow / 2.0;
            let oz0 = g("height") * 0.3;
            frame_xz(
                &[[-g("width") / 2.0, 0.0], [g("width") / 2.0, 0.0], [g("width") / 2.0, g("height")], [-g("width") / 2.0, g("height")]],
                &[[ox0, oz0], [ox0 + ow, oz0], [ox0 + ow, oz0 + oh], [ox0, oz0 + oh]],
                g("depth"),
            )
        }
        "column" => {
            let r = g("radius");
            let h = g("height");
            let b = (h * 0.08).min(r);
            let c = (h * 0.08).min(r);
            revolve(
                &[[0.0, 0.0], [r * 1.5, 0.0], [r * 1.5, b], [r, b * 1.6], [r, h - c * 1.6], [r * 1.5, h - c], [r * 1.5, h], [0.0, h]],
                SEG,
                false,
                0.0,
            )
        }
        "ziggurat" => stepped_pyramid(g("levels") as usize, g("width"), g("height")),
        "iBeam" => {
            let f = g("height") * 0.12;
            let w = g("width") * g("web") / 2.0;
            extrude_xz(
                &[
                    [-g("width") / 2.0, 0.0],
                    [g("width") / 2.0, 0.0],
                    [g("width") / 2.0, f],
                    [w, f],
                    [w, g("height") - f],
                    [g("width") / 2.0, g("height") - f],
                    [g("width") / 2.0, g("height")],
                    [-g("width") / 2.0, g("height")],
                    [-g("width") / 2.0, g("height") - f],
                    [-w, g("height") - f],
                    [-w, f],
                    [-g("width") / 2.0, f],
                ],
                g("length"),
            )
        }
        _ => return None,
    })
}

/// Every edge shared by two faces in opposite directions, volume (outward positive), finite corners, no collapsed face.
pub fn solid_check(s: &Shape) -> SolidCheck {
    let mut errors: Vec<&'static str> = Vec::new();
    let mut edges: HashMap<(usize, usize), i32> = HashMap::new();
    for f in &s.faces {
        let uniq: HashSet<usize> = f.iter().copied().collect();
        if f.len() < 3 || uniq.len() != f.len() {
            errors.push("collapsedFace");
            continue;
        }
        for i in 0..f.len() {
            let a = f[i];
            let b = f[(i + 1) % f.len()];
            *edges.entry((a, b)).or_insert(0) += 1;
        }
    }
    let closed = edges.iter().all(|((a, b), n)| *n == 1 && edges.get(&(*b, *a)).copied() == Some(1));
    if !closed {
        errors.push("notClosed");
    }
    let mut vol = 0.0;
    for f in &s.faces {
        for i in 1..f.len().saturating_sub(1) {
            let a = s.pts.get(f[0]).copied().unwrap_or([0.0; 3]);
            let b = s.pts.get(f[i]).copied().unwrap_or([0.0; 3]);
            let c = s.pts.get(f[i + 1]).copied().unwrap_or([0.0; 3]);
            vol += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        }
    }
    if !(vol > 0.0) {
        errors.push("notOutward");
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in &s.pts {
        for a in 0..3 {
            if !p[a].is_finite() {
                errors.push("notFinite");
            }
            min[a] = min[a].min(p[a]);
            max[a] = max[a].max(p[a]);
        }
    }
    let mut uniq: Vec<&'static str> = Vec::new();
    for e in errors {
        if !uniq.contains(&e) {
            uniq.push(e);
        }
    }
    SolidCheck { closed, volume: vol, bbox: Bbox { min, max }, errors: uniq }
}
