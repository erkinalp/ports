//! picture-frame-solid.js (0.14 MW.463) — a frame for a picture of a typed size: a moulding section (nine profiles, five
//! outer edges) swept round an outline (rectangle, rounded rectangle, arch, oval) with a rabbet at the back for glass,
//! mat and backing. Lengths in millimetres, z up, the back on z = 0. Ported from `modelcraft-v0.14.0`; the tabs, the
//! hanging slot and splitFrame need the join/cut booleans and are left for a later slice (refused with code cut).

use crate::error::{Error, Res};

pub const MAX_TRIS: usize = 100_000;
pub const GROUP_MAX_TRIS: usize = 8000;
pub const PROFILES: &[&str] = &["flat", "bevel", "cove", "ogee", "round", "step", "scoop", "reverse", "bead2"];
pub const EDGES: &[&str] = &["square", "chamfer", "round", "bead", "step"];
pub const OUTLINES: &[&str] = &["rect", "rounded", "arch", "oval"];
pub const LIP_T: f64 = 1.2;
const TAU: f64 = core::f64::consts::TAU;
type P2 = [f64; 2];
type Tri = [[f64; 3]; 3];

fn refuse(code: &str, msg: &str) -> Error {
    Error::Msg(format!("{code}: {msg}"))
}

pub fn paper_size(name: &str) -> Option<[f64; 2]> {
    Some(match name {
        "A6" => [105.0, 148.0],
        "A5" => [148.0, 210.0],
        "A4" => [210.0, 297.0],
        "A3" => [297.0, 420.0],
        "4x6" => [101.6, 152.4],
        "5x7" => [127.0, 177.8],
        "8x10" => [203.2, 254.0],
        _ => return None,
    })
}

fn arc(cx: f64, cy: f64, r: f64, a0: f64, a1: f64, n: usize) -> Vec<P2> {
    (0..=n)
        .map(|i| {
            let a = ((a0 + (a1 - a0) * i as f64 / n as f64) * core::f64::consts::PI) / 180.0;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}
fn f_curve(f: impl Fn(f64) -> f64, n: usize) -> Vec<P2> {
    (0..=n)
        .map(|i| {
            let x = i as f64 / n as f64;
            [x, f(x)]
        })
        .collect()
}

/// The nine profiles: polylines in a unit box, x = 0 at the window going out to 1, y = 0 low to 1 high.
pub fn profile_unit(kind: &str) -> Res<Vec<P2>> {
    Ok(match kind {
        "flat" => vec![[0.0, 1.0], [1.0, 1.0]],
        "bevel" => vec![[0.0, 0.0], [1.0, 1.0]],
        "reverse" => vec![[0.0, 1.0], [1.0, 0.15]],
        "cove" => f_curve(|x| 1.0 - (1.0 - x * x).max(0.0).sqrt(), 16).into_iter().map(|[x, y]| [x, y.min(1.0)]).collect(),
        "ogee" => f_curve(|x| x * x * (3.0 - 2.0 * x), 16),
        "round" => f_curve(|x| 0.15 + 0.85 * (1.0 - (2.0 * x - 1.0) * (2.0 * x - 1.0)).max(0.0).sqrt(), 20),
        "step" => vec![[0.0, 0.35], [0.33, 0.35], [0.33, 0.7], [0.66, 0.7], [0.66, 1.0], [1.0, 1.0]],
        "scoop" => vec![
            [0.0, 0.75],
            [0.07, 0.35],
            [0.2, 0.1],
            [0.4, 0.08],
            [0.55, 0.2],
            [0.66, 0.5],
            [0.7, 0.8],
            [0.6, 0.9],
            [0.74, 1.0],
            [1.0, 1.0],
        ],
        "bead2" => {
            let b1 = arc(0.25, 0.45, 0.23, 200.0, -20.0, 14);
            let b2 = arc(0.75, 0.45, 0.23, 200.0, -20.0, 14);
            let mut raw: Vec<P2> = vec![[0.0, 0.3]];
            raw.extend(b1.iter().take(15).map(|p| [p[0], p[1] + 0.3]));
            raw.push([0.5, 0.3]);
            raw.extend(b2.iter().take(15).map(|p| [p[0], p[1] + 0.3]));
            raw.push([1.0, 0.3]);
            let mut out: Vec<P2> = Vec::new();
            for p in raw {
                if out.last().is_none_or(|q| (p[0] - q[0]).hypot(p[1] - q[1]) > 1e-9) {
                    out.push(p);
                }
            }
            out
        }
        _ => return Err(refuse("profile", &format!("unknown profile {kind}"))),
    })
}

fn seg_len(a: P2, b: P2) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
fn trim_end(path: &[P2], c: f64) -> Vec<P2> {
    let mut left = c;
    let mut out = path.to_vec();
    while out.len() > 1 {
        let Some(a) = out.get(out.len() - 2).copied() else { break };
        let Some(b) = out.last().copied() else { break };
        let l = seg_len(a, b);
        if l > left + 1e-9 {
            let k = left / l;
            if let Some(last) = out.last_mut() {
                *last = [b[0] + (a[0] - b[0]) * k, b[1] + (a[1] - b[1]) * k];
            }
            return out;
        }
        left -= l;
        out.pop();
    }
    out
}
fn seg_cross(p1: P2, p2: P2, p3: P2, p4: P2) -> bool {
    let d = |a: P2, b: P2, c: P2| (c[0] - a[0]) * (b[1] - a[1]) - (c[1] - a[1]) * (b[0] - a[0]);
    let (d1, d2, d3, d4, e) = (d(p3, p4, p1), d(p3, p4, p2), d(p1, p2, p3), d(p1, p2, p4), 1e-9);
    ((d1 > e && d2 < -e) || (d1 < -e && d2 > e)) && ((d3 > e && d4 < -e) || (d3 < -e && d4 > e))
}
pub fn simple_polygon(p: &[P2]) -> bool {
    let n = p.len();
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if seg_cross(p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]) {
                return false;
            }
        }
    }
    true
}

#[derive(Clone, Debug)]
pub struct FrameOpts {
    pub pic_w: f64,
    pub pic_h: f64,
    pub mould_w: f64,
    pub mould_h: f64,
    pub glass_t: f64,
    pub mat_t: f64,
    pub back_t: f64,
    pub lip: f64,
    pub clear: f64,
    pub max_overhang: f64,
    pub profile: String,
    pub edge: String,
    pub outline: String,
    pub corner_r: f64,
    pub n: usize,
    pub tabs: f64,
    pub hang: bool,
}
impl Default for FrameOpts {
    fn default() -> Self {
        FrameOpts {
            pic_w: 100.0,
            pic_h: 150.0,
            mould_w: 20.0,
            mould_h: 12.0,
            glass_t: 2.0,
            mat_t: 0.0,
            back_t: 3.0,
            lip: 5.0,
            clear: 0.5,
            max_overhang: 45.0,
            profile: "ogee".into(),
            edge: "round".into(),
            outline: "rect".into(),
            corner_r: 10.0,
            n: 12,
            tabs: 0.0,
            hang: false,
        }
    }
}

fn check(o: &FrameOpts) -> Res<()> {
    if !(o.pic_w >= 10.0 && o.pic_w <= 1000.0 && o.pic_h >= 10.0 && o.pic_h <= 1000.0) {
        return Err(refuse("size", "the picture must be 10 to 1000 mm each way"));
    }
    if !(o.mould_w > 0.0) || !(o.mould_h > 0.0) {
        return Err(refuse("profile", "the moulding width and height must be above zero"));
    }
    if !PROFILES.contains(&o.profile.as_str()) {
        return Err(refuse("profile", &format!("unknown profile {}", o.profile)));
    }
    if !EDGES.contains(&o.edge.as_str()) {
        return Err(refuse("profile", &format!("unknown edge {}", o.edge)));
    }
    if !OUTLINES.contains(&o.outline.as_str()) {
        return Err(refuse("outline", &format!("unknown outline {}", o.outline)));
    }
    for (name, v) in [("glassT", o.glass_t), ("matT", o.mat_t), ("backT", o.back_t), ("lip", o.lip), ("clear", o.clear)] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(refuse("rabbet", &format!("the {name} must be zero or more")));
        }
    }
    if !(o.lip >= 1.0) {
        return Err(refuse("rabbet", "the lip must be at least 1 mm"));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub pts: Vec<P2>,
    pub depth: f64,
    pub sr: f64,
    pub z0: f64,
    pub flattened: bool,
    pub overhang: f64,
    pub bridge: f64,
}

/// The closed section in (s, z) turned counter-clockwise, ready to be swept.
pub fn section_of(o: &FrameOpts) -> Res<Section> {
    check(o)?;
    let (lip, clear, w, h, max_o) = (o.lip, o.clear, o.mould_w, o.mould_h, o.max_overhang.min(85.0).max(5.0));
    let depth = o.glass_t + o.mat_t + o.back_t + 1.0;
    let sr = lip + clear;
    let z0 = depth + LIP_T;
    if !(w >= sr + 3.0) {
        return Err(refuse("rabbet", "the moulding is too narrow"));
    }
    if !(h >= z0 + 0.6) {
        return Err(refuse("rabbet", "the moulding is too low for the glass, mat and backing"));
    }
    let mut front: Vec<P2> = profile_unit(&o.profile)?.iter().map(|[x, y]| [x * w, z0 + y * (h - z0)]).collect();
    let mut flattened = false;
    let tan_m = (max_o * core::f64::consts::PI / 180.0).tan();
    let mut fixed: Vec<P2> = Vec::new();
    if let Some(p0) = front.first().copied() {
        fixed.push(p0);
    }
    for i in 1..front.len() {
        let prev = front[i - 1];
        let cur = front[i];
        let mut ds = cur[0] - prev[0];
        let dz = cur[1] - prev[1];
        if ds < -1e-9 {
            let ang = (-ds).atan2(dz.abs());
            if ang > (max_o * core::f64::consts::PI / 180.0) + 1e-9 {
                let nd = dz.abs() * tan_m;
                ds = -nd;
                flattened = true;
            }
        }
        let x = fixed.last().map_or(0.0, |q| q[0]) + ds;
        fixed.push([x, cur[1]]);
    }
    front = fixed;
    let end = front.last().map_or(w, |p| p[0]);
    if flattened && (end - w).abs() > 1e-9 {
        let k = w / end;
        front = front.iter().map(|[s, z]| [s * k, *z]).collect();
    }
    let z_end = front.last().map_or(z0, |p| p[1]);
    let head: Vec<P2>;
    let c = if o.edge == "square" { 0.0 } else { 2.5_f64.min(w * 0.3).min((z_end - 0.4) * 0.6) };
    if o.edge != "square" && c >= 0.3 {
        let v = [w, z_end];
        let q = [w, z_end - c];
        let cut_c = trim_end(&front, c);
        let p = cut_c.last().copied().unwrap_or(v);
        let mut hd = if o.edge == "bead" {
            let ga = trim_end(&front, c * 2.0);
            let gb = trim_end(&front, c * 1.2);
            let a = ga.last().copied().unwrap_or(p);
            let bp = gb.last().copied().unwrap_or(p);
            let mut vv = ga;
            vv.push([(a[0] + bp[0]) / 2.0, (a[1] + bp[1]) / 2.0 - c * 0.45]);
            vv.push(bp);
            vv.push(p);
            vv
        } else {
            cut_c
        };
        if o.edge == "chamfer" {
            hd.push(q);
        } else if o.edge == "round" || o.edge == "bead" {
            for i in 1..=8 {
                let t = i as f64 / 8.0;
                let x = (1.0 - t) * (1.0 - t) * p[0] + 2.0 * t * (1.0 - t) * v[0] + t * t * q[0];
                let y = (1.0 - t) * (1.0 - t) * p[1] + 2.0 * t * (1.0 - t) * v[1] + t * t * q[1];
                hd.push([x, y]);
            }
        } else {
            let zz = p[1] - c * 0.5;
            hd.push([p[0], zz]);
            hd.push([w, zz]);
        }
        head = hd;
    } else {
        head = front;
    }
    let mut raw: Vec<P2> = vec![[sr, 0.0], [w, 0.0]];
    raw.extend(head.iter().rev().copied());
    raw.push([0.0, depth]);
    raw.push([sr, depth]);
    let mut pts: Vec<P2> = Vec::new();
    for i in 0..raw.len() {
        let p = raw[i];
        let q = raw[(i + raw.len() - 1) % raw.len()];
        if (p[0] - q[0]).hypot(p[1] - q[1]) > 1e-7 {
            pts.push(p);
        }
    }
    if !simple_polygon(&pts) {
        return Err(refuse("profile", "this profile and edge cross themselves at this size"));
    }
    let mut overhang = 0.0f64;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        let (ds, dz) = (b[0] - a[0], b[1] - a[1]);
        let flat_at = |z: f64| (a[1] - z).abs() < 1e-9 && (b[1] - z).abs() < 1e-9;
        if ds > 1e-9 && !flat_at(0.0) && !flat_at(depth) {
            overhang = overhang.max(ds.atan2(dz.abs()) * 180.0 / core::f64::consts::PI);
        }
    }
    Ok(Section { pts, depth, sr, z0, flattened, overhang, bridge: sr })
}

#[derive(Clone, Debug)]
pub struct Geom {
    pub kind: &'static str,
    pub a: f64,
    pub b: f64,
    pub r: f64,
    pub yc: f64,
}

fn geom(o: &FrameOpts) -> Res<Geom> {
    let a = o.pic_w / 2.0;
    let b = o.pic_h / 2.0;
    let lip = o.lip;
    match o.outline.as_str() {
        "rect" => {
            if !(a - lip >= 1.0 && b - lip >= 1.0) {
                return Err(refuse("size", "the lip is wider than the picture allows"));
            }
            Ok(Geom { kind: "rect", a, b, r: 0.0, yc: 0.0 })
        }
        "rounded" => {
            let r = o.corner_r;
            if !(r > lip + 0.3) {
                return Err(refuse("radius", "the corner radius must be more than the lip"));
            }
            if !(r <= a.min(b) - 0.1) {
                return Err(refuse("radius", "the corner radius is too big for the picture"));
            }
            Ok(Geom { kind: "rounded", a, b, r, yc: 0.0 })
        }
        "arch" => {
            if !(o.pic_h - a >= 2.0) {
                return Err(refuse("size", "an arch must be at least half as high as it is wide plus 2 mm"));
            }
            if !(a - lip > 0.3) {
                return Err(refuse("radius", "the lip is wider than the arch allows"));
            }
            Ok(Geom { kind: "arch", a, b, r: 0.0, yc: b - a })
        }
        _ => {
            let rmin = if a >= b { b * b / a } else { a * a / b };
            if !(rmin - lip > 0.3) {
                return Err(refuse("radius", "the oval turns too tightly for this lip"));
            }
            Ok(Geom { kind: "oval", a, b, r: 0.0, yc: 0.0 })
        }
    }
}

/// Points of the outline offset by t (negative inside the picture's edge); the same count for every t.
pub fn ring_at(g: &Geom, t: f64, n: usize) -> Vec<P2> {
    let (a, b) = (g.a, g.b);
    let mut p: Vec<P2> = Vec::new();
    if g.kind == "rect" {
        return vec![[a + t, -(b + t)], [a + t, b + t], [-(a + t), b + t], [-(a + t), -(b + t)]];
    }
    if g.kind == "rounded" {
        let r = g.r + t;
        let cx = a - g.r;
        let cy = b - g.r;
        let mut corner = |sx: f64, sy: f64, a0: f64| {
            for i in 0..=n {
                let ph = ((a0 + 90.0 * i as f64 / n as f64) * core::f64::consts::PI) / 180.0;
                p.push([sx * cx + r * ph.cos(), sy * cy + r * ph.sin()]);
            }
        };
        corner(1.0, -1.0, -90.0);
        corner(1.0, 1.0, 0.0);
        corner(-1.0, 1.0, 90.0);
        corner(-1.0, -1.0, 180.0);
        return p;
    }
    if g.kind == "arch" {
        let r = a + t;
        let m = 8usize.max(n * 3);
        p.push([r, -(b + t)]);
        for i in 0..=m {
            let ph = core::f64::consts::PI * i as f64 / m as f64;
            p.push([r * ph.cos(), g.yc + r * ph.sin()]);
        }
        p.push([-r, -(b + t)]);
        return p;
    }
    let m = 24usize.max(n * 8);
    for j in 0..m {
        let th = TAU * j as f64 / m as f64;
        let (c, s) = (th.cos(), th.sin());
        let l = (b * c).hypot(a * s);
        p.push([a * c + (t * b * c) / l, b * s + (t * a * s) / l]);
    }
    p
}

struct Builder {
    v: Vec<[f64; 3]>,
    tris: Vec<[usize; 3]>,
}
impl Builder {
    fn new() -> Builder {
        Builder { v: Vec::new(), tris: Vec::new() }
    }
    fn add(&mut self, pts: &[P2], z: f64) -> Vec<usize> {
        pts.iter()
            .map(|p| {
                self.v.push([p[0], p[1], z]);
                self.v.len() - 1
            })
            .collect()
    }
    fn t(&mut self, a: usize, b: usize, c: usize) {
        if a != b && b != c && a != c {
            self.tris.push([a, b, c]);
        }
    }
    fn strip(&mut self, a: &[usize], b: &[usize]) {
        let n = a.len();
        for j in 0..n {
            let j1 = (j + 1) % n;
            if let (Some(&a0), Some(&a1), Some(&b0), Some(&b1)) = (a.get(j), a.get(j1), b.get(j1), b.get(j)) {
                self.t(a0, a1, b0);
                self.t(a0, b0, b1);
            }
        }
    }
    fn out(&self) -> Vec<Tri> {
        let mut r: Vec<Tri> =
            self.tris.iter().filter_map(|[a, b, c]| Some([*self.v.get(*a)?, *self.v.get(*b)?, *self.v.get(*c)?])).collect();
        if volume(&r) < 0.0 {
            r = r.into_iter().map(|[a, b, c]| [a, c, b]).collect();
        }
        r
    }
}
pub fn volume(tris: &[Tri]) -> f64 {
    let mut v = 0.0;
    for [a, b, c] in tris {
        v += (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
    }
    v
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameStats {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub triangles: usize,
    pub volume: f64,
    pub flattened: bool,
    pub overhang: f64,
    pub bridge: f64,
    pub rabbet_depth: f64,
    pub rabbet_w: f64,
    pub rabbet_h: f64,
    pub window_w: f64,
    pub window_h: f64,
    pub back_w: f64,
    pub mesh: bool,
}
#[derive(Clone, Debug)]
pub struct FrameRings {
    pub geom: Geom,
    pub sec: Section,
    pub outer: Vec<P2>,
    pub opts: FrameOpts,
}
#[derive(Clone, Debug)]
pub struct Frame {
    pub tris: Vec<Tri>,
    pub stats: FrameStats,
    pub rings: FrameRings,
}

/// `frameSolid(o)`: one closed skin (the tabs and the hang slot need the join/cut booleans; refused here).
pub fn frame_solid(o: &FrameOpts) -> Res<Frame> {
    let sec = section_of(o)?;
    let g = geom(o)?;
    let n = o.n;
    if o.tabs > 0.0 || o.hang {
        return Err(refuse("cut", "the tabs and the hanging slot need the solid library"));
    }
    let mut b = Builder::new();
    let mut ids: Vec<Vec<usize>> = Vec::new();
    for [s, z] in &sec.pts {
        ids.push(b.add(&ring_at(&g, *s - o.lip, n), *z));
    }
    for k in 0..ids.len() {
        let a = ids.get(k).cloned().unwrap_or_default();
        let c = ids.get((k + 1) % ids.len()).cloned().unwrap_or_default();
        b.strip(&a, &c);
    }
    let tris = b.out();
    if tris.len() > MAX_TRIS {
        return Err(refuse("size", "this makes more triangles than allowed"));
    }
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in &tris {
        for p in t {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let back_w = o.mould_w - sec.sr;
    let stats = FrameStats {
        width: hi[0] - lo[0],
        depth: hi[1] - lo[1],
        height: hi[2] - lo[2],
        triangles: tris.len(),
        volume: volume(&tris) / 1000.0,
        flattened: sec.flattened,
        overhang: sec.overhang,
        bridge: sec.bridge,
        rabbet_depth: sec.depth,
        rabbet_w: o.pic_w + 2.0 * o.clear,
        rabbet_h: o.pic_h + 2.0 * o.clear,
        window_w: o.pic_w - 2.0 * o.lip,
        window_h: o.pic_h - 2.0 * o.lip,
        back_w,
        mesh: tris.len() > GROUP_MAX_TRIS,
    };
    let outer = ring_at(&g, o.mould_w - o.lip, n);
    Ok(Frame { tris, stats, rings: FrameRings { geom: g, sec, outer, opts: o.clone() } })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paper_sizes() {
        assert_eq!(paper_size("A4"), Some([210.0, 297.0]));
        assert_eq!(paper_size("8x10"), Some([203.2, 254.0]));
        assert_eq!(paper_size("nope"), None);
    }
}
