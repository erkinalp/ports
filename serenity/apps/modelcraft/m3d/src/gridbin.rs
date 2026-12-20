//! grid-bin-solid.js (0.13 MW.102) — the 42 mm grid's table, fit values, ring profiles, levels, loft skins, volume and
//! extent (the pure layout half; binSolid / baseplateSolids take the app's join/cut and are not here yet).

use serde_json::Value;

use crate::error::{Error, Res};

pub const MAX_TRIS: usize = 100_000;
pub const GROUP_MAX_TRIS: usize = 8000;
pub const MAX_BIN_UNITS: i64 = 8;
pub const MAX_PLATE_UNITS: i64 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub clearance: f64,
    pub magnet_d: f64,
    pub magnet_h: f64,
    pub screw_d: f64,
    pub screw_h: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub pitch: f64,
    pub unit: f64,
    pub clearance: f64,
    pub bin_r: f64,
    pub plate_r: f64,
    pub foot_c1: f64,
    pub foot_s: f64,
    pub foot_c2: f64,
    pub socket_c1: f64,
    pub socket_s: f64,
    pub socket_c2: f64,
    pub lip_c1: f64,
    pub lip_s: f64,
    pub lip_c2: f64,
    pub hole_spacing: f64,
    pub magnet_d: f64,
    pub magnet_h: f64,
    pub screw_d: f64,
    pub screw_h: f64,
    pub wall: f64,
    pub divider: f64,
    pub floor: f64,
    pub scoop_max: f64,
    pub shelf_depth: f64,
    pub margin: f64,
    pub plate_floor: f64,
    pub tab_gap: f64,
    pub seat: f64,
    pub stack_seat: f64,
    pub min_wall: f64,
    pub min_hole_material: f64,
    pub lip_edge: f64,
    pub rib: f64,
    pub tab_depth: f64,
    pub tab_height: f64,
    pub tab_neck: f64,
    pub tab_end: f64,
}

pub const GRID: Grid = Grid {
    pitch: 42.0,
    unit: 7.0,
    clearance: 0.25,
    bin_r: 3.75,
    plate_r: 4.0,
    foot_c1: 0.8,
    foot_s: 1.8,
    foot_c2: 2.15,
    socket_c1: 0.7,
    socket_s: 1.8,
    socket_c2: 2.15,
    lip_c1: 0.7,
    lip_s: 1.8,
    lip_c2: 1.9,
    hole_spacing: 13.0,
    magnet_d: 6.5,
    magnet_h: 2.4,
    screw_d: 3.0,
    screw_h: 6.0,
    wall: 1.2,
    divider: 1.2,
    floor: 7.0,
    scoop_max: 12.0,
    shelf_depth: 12.0,
    margin: 0.0,
    plate_floor: 3.4,
    tab_gap: 0.15,
    seat: 0.1,
    stack_seat: 0.1,
    min_wall: 0.4,
    min_hole_material: 0.6,
    lip_edge: 0.4,
    rib: 0.4,
    tab_depth: 1.6,
    tab_height: 2.0,
    tab_neck: 3.0,
    tab_end: 5.0,
};

pub fn foot_height() -> f64 {
    GRID.foot_c1 + GRID.foot_s + GRID.foot_c2
}
pub fn socket_height() -> f64 {
    GRID.socket_c1 + GRID.socket_s + GRID.socket_c2
}
pub fn lip_height() -> f64 {
    GRID.lip_c1 + GRID.lip_s + GRID.lip_c2
}

const QN: usize = 5;
const HOLE_SIDES: usize = 24;
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.min(hi).max(lo)
}
fn num(v: Option<&Value>, d: f64) -> f64 {
    match v {
        Some(Value::Number(x)) => x.as_f64().filter(|x| x.is_finite()).unwrap_or(d),
        Some(Value::String(s)) => s.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(d),
        _ => d,
    }
}

/// Clamped copies of the values a person may type over on the Fit page (a non-number takes the default).
pub fn clean_fit(u: &Value) -> Fit {
    let o = u.as_object();
    let get = |k: &str| o.and_then(|o| o.get(k));
    Fit {
        clearance: clamp(num(get("clearance"), GRID.clearance), 0.0, 1.0),
        magnet_d: clamp(num(get("magnetD"), GRID.magnet_d), 2.0, 12.0),
        magnet_h: clamp(num(get("magnetH"), GRID.magnet_h), 0.5, 6.0),
        screw_d: clamp(num(get("screwD"), GRID.screw_d), 1.5, 6.0),
        screw_h: clamp(num(get("screwH"), GRID.screw_h), 1.0, 12.0),
    }
}
impl Default for Fit {
    fn default() -> Self {
        clean_fit(&Value::Null)
    }
}

pub type P2 = [f64; 2];

/// A rounded rectangle outline, counter-clockwise from above: QN + 1 points on every corner that has a radius.
pub fn ring_pts(cx: f64, cy: f64, hw: f64, hd: f64, rad: [f64; 4]) -> Vec<P2> {
    let mut out: Vec<P2> = Vec::new();
    let corners = [(1.0, 1.0, 0.0), (-1.0, 1.0, 90.0), (-1.0, -1.0, 180.0), (1.0, -1.0, 270.0)];
    for (k, (sx, sy, a0)) in corners.iter().enumerate() {
        let r = rad.get(k).copied().unwrap_or(0.0).min(hw).min(hd);
        if r < 1e-9 {
            out.push([cx + sx * hw, cy + sy * hd]);
            continue;
        }
        let (ox, oy) = (cx + sx * (hw - r), cy + sy * (hd - r));
        for j in 0..=QN {
            let a = (*a0 + (90.0 * j as f64) / QN as f64) * core::f64::consts::PI / 180.0;
            out.push([ox + r * a.cos(), oy + r * a.sin()]);
        }
    }
    out
}
pub fn circle_pts(cx: f64, cy: f64, r: f64) -> Vec<P2> {
    (0..HOLE_SIDES)
        .map(|j| {
            let a = (j as f64 / HOLE_SIDES as f64) * core::f64::consts::TAU;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}

/// Closed skin through rings [[z, pts]…] (bottom first, same number of points, counter-clockwise).
pub fn loft(rings: &[(f64, Vec<P2>)]) -> Vec<[[f64; 3]; 3]> {
    let mut tris: Vec<[[f64; 3]; 3]> = Vec::new();
    let Some(first) = rings.first() else { return tris };
    let n = first.1.len();
    let p = |r: &(f64, Vec<P2>), j: usize| -> [f64; 3] {
        let q = r.1.get(j % n).copied().unwrap_or([0.0, 0.0]);
        [q[0], q[1], r.0]
    };
    let cen = |r: &(f64, Vec<P2>)| -> [f64; 3] {
        let mut x = 0.0;
        let mut y = 0.0;
        for q in &r.1 {
            x += q[0];
            y += q[1];
        }
        [x / n as f64, y / n as f64, r.0]
    };
    for i in 0..rings.len().saturating_sub(1) {
        let a = &rings[i];
        let b = &rings[i + 1];
        if a.0 == b.0 && a.1.iter().zip(&b.1).all(|(p, q)| p[0] == q[0] && p[1] == q[1]) {
            continue;
        }
        for j in 0..n {
            let p1 = p(a, j);
            let q1 = p(a, j + 1);
            let r1 = p(b, j + 1);
            let s1 = p(b, j);
            if a.0 == b.0 && a.1.get(j).zip(b.1.get(j)).is_some_and(|(x, y)| x[0] == y[0] && x[1] == y[1]) {
                tris.push([p1, q1, r1]);
                continue;
            }
            tris.push([p1, q1, r1]);
            tris.push([p1, r1, s1]);
        }
    }
    let c0 = cen(first);
    let c1 = rings.last().map(cen).unwrap_or([0.0; 3]);
    let last = rings.last().unwrap_or(first);
    for j in 0..n {
        tris.push([c0, p(first, j + 1), p(first, j)]);
        tris.push([c1, p(last, j), p(last, j + 1)]);
    }
    tris
}

pub fn volume(tris: &[[[f64; 3]; 3]]) -> f64 {
    let mut v = 0.0;
    for [a, b, c] in tris {
        v += (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
    }
    v
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub width: f64,
    pub depth: f64,
    pub height: f64,
}
pub fn extent(tris: &[[[f64; 3]; 3]]) -> Extent {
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
    Extent { lo, hi, width: hi[0] - lo[0], depth: hi[1] - lo[1], height: hi[2] - lo[2] }
}

/// Half width and corner radius of a foot at height h (0 … 4.75), clearance c.
pub fn foot_half(h: f64, fit: &Fit) -> f64 {
    let top = GRID.pitch / 2.0 - fit.clearance;
    let drop = if h <= GRID.foot_c1 {
        (GRID.foot_c1 - h) + GRID.foot_c2
    } else if h <= GRID.foot_c1 + GRID.foot_s {
        GRID.foot_c2
    } else {
        (foot_height() - h).max(0.0)
    };
    top - drop
}
/// The four levels of a foot, bottom first: [z, half width, radius].
pub fn foot_levels(fit: &Fit) -> Vec<(f64, f64, f64)> {
    let zs = [0.0, GRID.foot_c1, GRID.foot_c1 + GRID.foot_s, foot_height()];
    zs.iter()
        .map(|z| {
            let hw = foot_half(*z, fit);
            (*z, hw, (hw - (GRID.pitch / 2.0 - fit.clearance - GRID.bin_r)).max(0.3))
        })
        .collect()
}
/// A foot's outline at a level 0…3, centred on cx, cy.
pub fn foot_ring(level: usize, fit: &Fit, cx: f64, cy: f64) -> (f64, Vec<P2>) {
    let (z, hw, r) = foot_levels(fit).get(level).copied().unwrap_or((0.0, 0.0, 0.0));
    (z, ring_pts(cx, cy, hw, hw, [r, r, r, r]))
}
/// Half width of a baseplate socket at height g above its bottom (0 … 4.65).
pub fn socket_half(g: f64) -> f64 {
    let top = GRID.pitch / 2.0;
    let drop = if g <= GRID.socket_c1 {
        (GRID.socket_c1 - g) + GRID.socket_c2
    } else if g <= GRID.socket_c1 + GRID.socket_s {
        GRID.socket_c2
    } else {
        (socket_height() - g).max(0.0)
    };
    top - drop
}
/// The levels of a socket, bottom first: [g, half width, radius].
pub fn socket_levels() -> Vec<(f64, f64, f64)> {
    let gs = [0.0, GRID.socket_c1, GRID.socket_c1 + GRID.socket_s, socket_height()];
    gs.iter()
        .map(|g| {
            let hw = socket_half(*g);
            (*g, hw, hw - (GRID.pitch / 2.0 - GRID.plate_r))
        })
        .collect()
}
pub fn socket_ring(level: usize, cx: f64, cy: f64) -> (f64, Vec<P2>) {
    let (g, hw, r) = socket_levels().get(level).copied().unwrap_or((0.0, 0.0, 0.0));
    (g, ring_pts(cx, cy, hw, hw, [r, r, r, r]))
}
/// Half width of the opening of a bin's stacking lip at height q above the rim's base (0 … 4.4).
pub fn lip_half(q: f64, fit: &Fit) -> f64 {
    socket_half(clamp(q, 0.0, socket_height())).min(GRID.pitch / 2.0 - fit.clearance - GRID.lip_edge)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clearance {
    pub h: f64,
    pub c: f64,
    pub q: Option<f64>,
}
/// The horizontal clearance between a foot and a socket (seated GRID.seat below the plate's bottom) or a lip (seated
/// GRID.stack_seat above the rim's base) at every level of the foot; q is the level on the lip (only up to 4.4 counts).
pub fn fit_clearances(fit: &Fit, kind: &str) -> Vec<Clearance> {
    let mut out = Vec::new();
    for k in 0..=95 {
        let h = (k as f64 / 95.0) * foot_height();
        if kind == "socket" {
            out.push(Clearance { h, c: socket_half(clamp(h - GRID.seat, 0.0, socket_height())) - foot_half(h, fit), q: None });
        } else if h + GRID.stack_seat <= lip_height() + 1e-9 {
            let q = h + GRID.stack_seat;
            out.push(Clearance { h, c: lip_half(q, fit) - foot_half(h, fit), q: Some(q) });
        }
    }
    out
}

/// The cells of one axis split to fit the bed: [[first cell, count]…] (the fewest pieces). None when no bed.
pub fn split_cells(total: i64, m_lo: f64, m_hi: f64, bed: Option<f64>, tabs: bool) -> Res<Vec<(i64, i64)>> {
    let Some(bed) = bed.filter(|b| *b > 0.0) else { return Ok(vec![(0, total)]) };
    let p = GRID.pitch;
    for k in 1..=total {
        let mut caps: Vec<i64> = Vec::new();
        for i in 0..k {
            let m = (if i == 0 { m_lo } else { 0.0 }) + (if i == k - 1 { m_hi } else { 0.0 });
            let allow = if tabs && i < k - 1 { GRID.tab_depth } else { 0.0 };
            caps.push(((bed - m - allow) / p + 1e-9).floor() as i64);
        }
        if caps.iter().any(|c| *c < 1) {
            continue;
        }
        let mut rest = total;
        let mut out: Vec<(i64, i64)> = Vec::new();
        let mut at = 0i64;
        for i in 0..k {
            let c = caps.get(i as usize).copied().unwrap_or(0).min(((rest as f64) / ((k - i) as f64)).ceil() as i64);
            out.push((at, c));
            at += c;
            rest -= c;
        }
        if rest == 0 {
            return Ok(out);
        }
    }
    Err(Error::Msg(format!("bed: the bed is too small for a piece of one unit (min {})", p + if tabs { GRID.tab_depth } else { 0.0 })))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margin {
    pub l: f64,
    pub r: f64,
    pub f: f64,
    pub b: f64,
}
/// The margins around a baseplate: a number for all four, or {l, r, f, b}; each 0 … 30.
pub fn margin_of(m: &Value) -> Res<Margin> {
    let numv = |v: Option<&Value>| -> f64 {
        match v {
            Some(Value::Number(x)) => x.as_f64().unwrap_or(f64::NAN),
            Some(Value::String(s)) => s.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(f64::NAN),
            _ => 0.0,
        }
    };
    let m = match m {
        Value::Number(x) => {
            let v = x.as_f64().unwrap_or(f64::NAN);
            Margin { l: v, r: v, f: v, b: v }
        }
        Value::Object(o) => Margin { l: numv(o.get("l")), r: numv(o.get("r")), f: numv(o.get("f")), b: numv(o.get("b")) },
        _ => Margin { l: 0.0, r: 0.0, f: 0.0, b: 0.0 },
    };
    for v in [m.l, m.r, m.f, m.b] {
        if !(0.0..=30.0).contains(&v) {
            return Err(Error::Msg("margin: a margin must be 0 to 30".into()));
        }
    }
    Ok(m)
}

/// A polygon in the (y, z) plane (counter-clockwise, a fan from its first point stays inside), run along x from x0 to x1.
pub fn prism_yz(poly: &[P2], x0: f64, x1: f64) -> Vec<[[f64; 3]; 3]> {
    let mut tris: Vec<[[f64; 3]; 3]> = Vec::new();
    let n = poly.len();
    let a = |x: f64, p: P2| -> [f64; 3] { [x, p[0], p[1]] };
    for i in 1..n.saturating_sub(1) {
        let p0 = poly[0];
        let pi = poly[i];
        let pj = poly[(i + 1) % n];
        tris.push([a(x1, p0), a(x1, pi), a(x1, pj)]);
        tris.push([a(x0, p0), a(x0, pj), a(x0, pi)]);
    }
    for i in 0..n {
        let p = poly[i];
        let q = poly[(i + 1) % n];
        tris.push([a(x0, p), a(x0, q), a(x1, q)]);
        tris.push([a(x0, p), a(x1, q), a(x1, p)]);
    }
    tris
}

/// A hole going up from z0: magnet (wide, magnetH deep), screw (narrow, screwH deep) or both stepped; base = the z the
/// depth is counted from (0 on a bin's bottom, the floor of a plate's sockets).
pub fn hole_skin(x: f64, y: f64, z0: f64, kind: &str, fit: &Fit, base: f64) -> Vec<[[f64; 3]; 3]> {
    let rm = fit.magnet_d / 2.0;
    let rs = fit.screw_d / 2.0;
    if kind == "magnet" {
        return loft(&[(z0, circle_pts(x, y, rm)), (base + fit.magnet_h, circle_pts(x, y, rm))]);
    }
    if kind == "screw" {
        return loft(&[(z0, circle_pts(x, y, rs)), (base + fit.screw_h, circle_pts(x, y, rs))]);
    }
    let zm = base + fit.magnet_h;
    let zs = base + fit.screw_h;
    if zs <= zm {
        return loft(&[(z0, circle_pts(x, y, rm)), (zm, circle_pts(x, y, rm))]);
    }
    loft(&[(z0, circle_pts(x, y, rm)), (zm, circle_pts(x, y, rm)), (zm, circle_pts(x, y, rs)), (zs, circle_pts(x, y, rs))])
}

/// A plan trapezoid from the cut line (at 0) out to depth, neck narrow at the line, wide at the end; a tab (grow 0) or a
/// socket (grow the gap), standing from z0 to z1, along x or y.
#[allow(clippy::too_many_arguments)]
pub fn dove(cx: f64, cy: f64, dir: f64, grow: f64, z0: f64, z1: f64, along_x: bool) -> Vec<[[f64; 3]; 3]> {
    let dep = GRID.tab_depth + grow;
    let nk = GRID.tab_neck / 2.0 + grow;
    let en = GRID.tab_end / 2.0 + grow;
    let back = 0.3 + if grow != 0.0 { 0.3 } else { 0.0 };
    let poly = [[-back, -nk], [0.0, -nk], [dep, -en], [dep, en], [0.0, nk], [-back, nk]];
    let map = |p: P2| -> P2 { if along_x { [cx + dir * p[0], cy + p[1]] } else { [cx + p[1], cy + dir * p[0]] } };
    let mut ring: Vec<P2> = poly.iter().map(|p| map(*p)).collect();
    let mut a = 0.0;
    for i in 0..ring.len() {
        let p = ring[i];
        let q = ring[(i + 1) % ring.len()];
        a += p[0] * q[1] - q[0] * p[1];
    }
    if a < 0.0 {
        ring.reverse();
    }
    loft(&[(z0, ring.clone()), (z1, ring)])
}

/// A hole in a plate: magnet holes go down from the socket's floor, a screw hole goes through when it is as deep as the floor.
pub fn plate_hole(x: f64, y: f64, kind: &str, fit: &Fit, f: f64) -> Vec<[[f64; 3]; 3]> {
    let rm = fit.magnet_d / 2.0;
    let rs = fit.screw_d / 2.0;
    let up = f + 0.3;
    let screw_through = fit.screw_h >= f;
    let sz = if screw_through { -1.0 } else { f - fit.screw_h };
    if kind == "magnet" {
        return loft(&[(f - fit.magnet_h, circle_pts(x, y, rm)), (up, circle_pts(x, y, rm))]);
    }
    if kind == "screw" {
        return loft(&[(sz, circle_pts(x, y, rs)), (up, circle_pts(x, y, rs))]);
    }
    let zm = f - fit.magnet_h;
    if sz >= zm {
        return loft(&[(zm, circle_pts(x, y, rm)), (up, circle_pts(x, y, rm))]);
    }
    loft(&[(sz, circle_pts(x, y, rs)), (zm, circle_pts(x, y, rs)), (zm, circle_pts(x, y, rm)), (up, circle_pts(x, y, rm))])
}

/// The cutter of one baseplate cell's socket: the socket profile capped by the cell's rib, from the floor F up.
pub fn cell_cut(cx: f64, cy: f64, f: f64) -> Vec<[[f64; 3]; 3]> {
    let sock = socket_levels();
    let mut rings: Vec<(f64, Vec<P2>)> = Vec::new();
    if f == 0.0 {
        let (_, hw, r) = sock.first().copied().unwrap_or((0.0, 0.0, 0.0));
        rings.push((-1.0, ring_pts(cx, cy, hw, hw, [r, r, r, r])));
    }
    let p = GRID.pitch;
    let lim = p / 2.0 - GRID.rib / 2.0;
    let pick = |g: f64, hw: f64, r: f64, cx: f64, cy: f64| -> (f64, Vec<P2>) { (f + g, ring_pts(cx, cy, hw, hw, [r, r, r, r])) };
    for (g, hw, r) in sock.iter().take(3) {
        rings.push(pick(*g, *hw, *r, cx, cy));
    }
    let gc = GRID.socket_c1 + GRID.socket_s + (lim - socket_half(GRID.socket_c1 + GRID.socket_s));
    let rl = lim - (p / 2.0 - GRID.plate_r);
    rings.push(pick(gc, lim, rl, cx, cy));
    rings.push(pick(socket_height(), lim, rl, cx, cy));
    rings.push(pick(socket_height() + 1.0, lim, rl, cx, cy));
    loft(&rings)
}

/// A triangle mesh boolean pair the caller supplies (the JS passes print-solid.js's cut/join; in Rust the app's
/// manifold wrapper does it). `join` unions the lists; `cut` subtracts the cutter triangles from keep.
pub trait BoolOps {
    fn join(&mut self, parts: &[Vec<[[f64; 3]; 3]>]) -> Res<Vec<[[f64; 3]; 3]>>;
    fn cut(&mut self, keep: &[[[f64; 3]; 3]], cutters: &[[[f64; 3]; 3]]) -> Res<Vec<[[f64; 3]; 3]>>;
    /// `boolean(op, a, b)`: the Boolean modifier's union / difference / intersect of two triangle lists. A wrapper that
    /// can only join and cut uses those; intersect falls back to an error.
    fn boolean(&mut self, op: &str, a: &[[[f64; 3]; 3]], b: &[[[f64; 3]; 3]]) -> Res<Vec<[[f64; 3]; 3]>> {
        match op {
            "union" => self.join(&[a.to_vec(), b.to_vec()]),
            "difference" => self.cut(a, b),
            _ => Err(Error::Msg("boolean: intersect not supported".into())),
        }
    }
}

fn refuse(code: &str, msg: &str) -> Error {
    Error::Msg(format!("{code}: {msg}"))
}
fn num_at(o: &Value, k: &str, d: f64) -> f64 {
    match o.get(k) {
        Some(Value::Number(x)) => x.as_f64().filter(|x| x.is_finite()).unwrap_or(d),
        Some(Value::String(s)) => s.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(d),
        _ => d,
    }
}
fn int_at(o: &Value, k: &str, d: f64, lo: i64, hi: i64, what: &str) -> Res<i64> {
    let n = num_at(o, k, d).round();
    let n = if n.is_finite() { n as i64 } else { i64::MIN };
    if n < lo || n > hi {
        return Err(refuse("units", &format!("{what} must be {lo} to {hi}")));
    }
    Ok(n)
}
fn bool_at(o: &Value, k: &str, d: bool) -> bool {
    o.get(k).and_then(Value::as_bool).unwrap_or(d)
}
fn holes_at(o: &Value) -> &'static str {
    match o.get("holes").and_then(Value::as_str) {
        Some("magnet") => "magnet",
        Some("screw") => "screw",
        Some("both") => "both",
        _ => "none",
    }
}
fn flat(parts: &[Vec<[[f64; 3]; 3]>]) -> Vec<[[f64; 3]; 3]> {
    parts.iter().flatten().copied().collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct BinSolid {
    pub tris: Vec<[[f64; 3]; 3]>,
    pub stats: BinStats,
}
#[derive(Clone, Debug, PartialEq)]
pub struct BinStats {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub size: [f64; 3],
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub triangles: usize,
    pub volume: f64,
    pub pieces: i64,
    pub kind: &'static str,
    pub units: [i64; 2],
    pub inside: [f64; 2],
    pub lip_on: bool,
    pub holes: i64,
}

/// `binSolid(o)`: a bin (or an open box) on the 42 mm grid. `o` is the JS options object; `ops` is the join/cut pair.
pub fn bin_solid(o: &Value, ops: Option<&mut dyn BoolOps>) -> Res<BinSolid> {
    let Some(ops) = ops else { return Err(refuse("cut", "the solid library is needed for this")) };
    let fit = clean_fit(o.get("fit").unwrap_or(&Value::Null));
    let kind = if o.get("kind").and_then(Value::as_str) == Some("open") { "open" } else { "bin" };
    let u = int_at(o, "u", 1.0, 1, MAX_BIN_UNITS, "width")?;
    let v = int_at(o, "v", 1.0, 1, MAX_BIN_UNITS, "depth")?;
    let wall = num_at(o, "wall", GRID.wall);
    let div = num_at(o, "divider", GRID.divider);
    let floor = num_at(o, "floor", GRID.floor);
    let nx = int_at(o, "nx", 1.0, 1, 12, "compartments")?;
    let ny = int_at(o, "ny", 1.0, 1, 12, "compartments")?;
    let holes = holes_at(o);
    let lip = kind == "bin" && bool_at(o, "lip", true);
    let scoop = kind == "bin" && bool_at(o, "scoop", false);
    let shelf = kind == "bin" && bool_at(o, "shelf", false);
    let n_units = if kind == "bin" { int_at(o, "n", 3.0, 1, 20, "height")? } else { 0 };
    let h = if kind == "bin" { n_units as f64 * GRID.unit } else { num_at(o, "height", 30.0) };
    if !(wall >= GRID.min_wall) {
        return Err(refuse("wall", "wall under 0.4"));
    }
    if kind == "bin" && nx * ny > 1 && !(div >= GRID.min_wall) {
        return Err(refuse("wall", "divider under 0.4"));
    }
    if kind == "open" && (nx > 1 || ny > 1) {
        return Err(refuse("compartment", "an open box has no dividers"));
    }
    if !(floor >= foot_height() + 0.6) || floor > 40.0 {
        return Err(refuse("floor", "floor under 5.35"));
    }
    if kind == "open" && !(h >= floor + 1.0) {
        return Err(refuse("height", "height under floor + 1"));
    }
    if kind == "open" && h > 300.0 {
        return Err(refuse("height", "height over 300"));
    }
    if kind == "bin" && n_units < 2 && lip && scoop {
        return Err(refuse("height", "a lip and a scoop need 2 units or more"));
    }
    if kind == "bin" && n_units < 2 && nx * ny > 1 {
        return Err(refuse("height", "compartments need 2 units or more"));
    }
    let has_cavity = h - floor >= 0.5;
    if !has_cavity && !lip {
        return Err(refuse("height", "too low for a hollow"));
    }
    let w = GRID.pitch * u as f64 - 2.0 * fit.clearance;
    let d = GRID.pitch * v as f64 - 2.0 * fit.clearance;
    let cw = (w - 2.0 * wall - (nx - 1) as f64 * div) / nx as f64;
    let cd = (d - 2.0 * wall - (ny - 1) as f64 * div) / ny as f64;
    if cw < 2.0 * wall || cd < 2.0 * wall {
        return Err(refuse("compartment", "a compartment thinner than twice the wall"));
    }
    let deep = if holes == "none" {
        0.0
    } else if holes == "magnet" {
        fit.magnet_h
    } else if holes == "screw" {
        fit.screw_h
    } else {
        fit.magnet_h.max(fit.screw_h)
    };
    if holes != "none" && floor - deep < GRID.min_hole_material {
        return Err(refuse("holes", "holes leave under 0.6 of material"));
    }
    if holes != "none" && (holes == "magnet" || holes == "both") && fit.magnet_d > GRID.pitch / 2.0 - GRID.hole_spacing - 1.0 {
        return Err(refuse("holes", "the magnet hole does not fit in the foot"));
    }
    let mut feet: Vec<Vec<[[f64; 3]; 3]>> = Vec::new();
    let top_half = GRID.pitch / 2.0 - fit.clearance;
    for i in 0..u {
        for j in 0..v {
            let cx = (i as f64 - (u - 1) as f64 / 2.0) * GRID.pitch;
            let cy = (j as f64 - (v - 1) as f64 / 2.0) * GRID.pitch;
            let rings: Vec<(f64, Vec<P2>)> =
                foot_levels(&fit).iter().map(|(z, hw, r)| (*z, ring_pts(cx, cy, *hw, *hw, [*r, *r, *r, *r]))).collect();
            feet.push(loft(&rings));
        }
    }
    let top = h + if lip { lip_height() } else { 0.0 };
    let r_o = GRID.bin_r;
    let body = loft(&[
        (foot_height(), ring_pts(0.0, 0.0, w / 2.0, d / 2.0, [r_o, r_o, r_o, r_o])),
        (top, ring_pts(0.0, 0.0, w / 2.0, d / 2.0, [r_o, r_o, r_o, r_o])),
    ]);
    let mut parts = feet;
    parts.push(body);
    let mut tris = ops.join(&parts)?;

    if lip {
        let outer = top_half;
        let q_star = GRID.lip_c1 + GRID.lip_s + (outer - GRID.lip_edge - socket_half(GRID.lip_c1 + GRID.lip_s));
        let mut qs = vec![0.0, GRID.lip_c1, GRID.lip_c1 + GRID.lip_s];
        if q_star > GRID.lip_c1 + GRID.lip_s + 1e-6 && q_star < lip_height() - 1e-6 {
            qs.push(q_star);
        }
        qs.push(lip_height());
        let mut rings: Vec<(f64, Vec<P2>)> = qs
            .iter()
            .map(|q| {
                let dd = outer - lip_half(*q, &fit);
                (h + *q, ring_pts(0.0, 0.0, w / 2.0 - dd, d / 2.0 - dd, [(r_o - dd).max(0.5); 4]))
            })
            .collect();
        if let Some(last) = rings.last().cloned() {
            rings.push((last.0 + 1.0, last.1));
        }
        tris = ops.cut(&tris, &loft(&rings))?;
    }
    let mut cutters: Vec<Vec<[[f64; 3]; 3]>> = Vec::new();
    let xl0 = -w / 2.0 + wall;
    let yl0 = -d / 2.0 + wall;
    let rc = 1.5f64.min(cw / 2.0 - 0.01).min(cd / 2.0 - 0.01);
    if has_cavity {
        for ix in 0..nx {
            for iy in 0..ny {
                let xl = xl0 + ix as f64 * (cw + div);
                let yl = yl0 + iy as f64 * (cd + div);
                let zt = if lip { h } else { h + 1.0 };
                cutters.push(loft(&[
                    (floor, ring_pts(xl + cw / 2.0, yl + cd / 2.0, cw / 2.0, cd / 2.0, [rc; 4])),
                    (zt, ring_pts(xl + cw / 2.0, yl + cd / 2.0, cw / 2.0, cd / 2.0, [rc; 4])),
                ]));
            }
        }
        tris = ops.cut(&tris, &flat(&cutters))?;
    }
    let mut fills: Vec<Vec<[[f64; 3]; 3]>> = Vec::new();
    if has_cavity && (scoop || shelf) {
        let inner = h - floor;
        let r = GRID.scoop_max.min(inner / 2.0).clamp(1.0, cd / 2.0);
        let dd = GRID.shelf_depth.min((inner - 1.0).max(2.0)).min(cd * 0.6);
        for ix in 0..nx {
            for iy in 0..ny {
                let xl = xl0 + ix as f64 * (cw + div);
                let yl = yl0 + iy as f64 * (cd + div);
                let yr = yl + cd;
                if scoop {
                    let mut poly: Vec<P2> = vec![[yl - 0.2, floor - 0.2], [yl + r, floor - 0.2], [yl + r, floor]];
                    for k in 1..10 {
                        let a = (-90.0 - 90.0 * k as f64 / 10.0) * core::f64::consts::PI / 180.0;
                        poly.push([yl + r + r * a.cos(), floor + r + r * a.sin()]);
                    }
                    poly.push([yl, floor + r]);
                    poly.push([yl - 0.2, floor + r]);
                    fills.push(prism_yz(&poly, xl - 0.2, xl + cw + 0.2));
                }
                if shelf && iy == ny - 1 {
                    fills.push(prism_yz(&[[yr - dd, h], [yr + 0.2, h - dd - 0.2], [yr + 0.2, h]], xl - 0.2, xl + cw + 0.2));
                }
            }
        }
        if !fills.is_empty() {
            let mut all = vec![tris];
            all.extend(fills);
            tris = ops.join(&all)?;
        }
    }
    if holes != "none" {
        let mut hs: Vec<Vec<[[f64; 3]; 3]>> = Vec::new();
        for i in 0..u {
            for j in 0..v {
                let cx = (i as f64 - (u - 1) as f64 / 2.0) * GRID.pitch;
                let cy = (j as f64 - (v - 1) as f64 / 2.0) * GRID.pitch;
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        hs.push(hole_skin(cx + sx * GRID.hole_spacing, cy + sy * GRID.hole_spacing, -1.0, holes, &fit, 0.0));
                    }
                }
            }
        }
        tris = ops.cut(&tris, &flat(&hs))?;
    }
    if tris.len() > MAX_TRIS {
        return Err(refuse("size", "this makes more triangles than allowed"));
    }
    let e = extent(&tris);
    Ok(BinSolid {
        stats: BinStats {
            width: e.width,
            depth: e.depth,
            height: e.height,
            size: [e.width, e.depth, e.height],
            lo: e.lo,
            hi: e.hi,
            triangles: tris.len(),
            volume: volume(&tris) / 1000.0,
            pieces: 1,
            kind,
            units: [u, v],
            inside: [cw, cd],
            lip_on: lip,
            holes: if holes == "none" { 0 } else { 4 * u * v },
        },
        tris,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlatePiece {
    pub tris: Vec<[[f64; 3]; 3]>,
    pub at: [f64; 2],
    pub index: [i64; 2],
    pub cells: [i64; 2],
    pub stats: PlateStats,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PlateStats {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub size: [f64; 3],
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub triangles: usize,
    pub volume: f64,
    pub pieces: i64,
    pub cells: [i64; 2],
}

/// `baseplateSolids(o)`: baseplate pieces on the 42 mm grid, split to fit a bed when one is given; one `.at` and
/// `.index` (piece grid cell) and `.cells` (cells in each axis) per piece.
pub fn baseplate_solids(o: &Value, ops: Option<&mut dyn BoolOps>) -> Res<Vec<PlatePiece>> {
    let Some(ops) = ops else { return Err(refuse("cut", "the solid library is needed for this")) };
    let fit = clean_fit(o.get("fit").unwrap_or(&Value::Null));
    let u = int_at(o, "u", 3.0, 1, MAX_PLATE_UNITS, "width")?;
    let v = int_at(o, "v", 2.0, 1, MAX_PLATE_UNITS, "depth")?;
    let m = margin_of(o.get("margin").unwrap_or(&Value::Null))?;
    let f = num_at(o, "floor", 0.0);
    let holes = holes_at(o);
    let gap = num_at(o, "tabGap", GRID.tab_gap).clamp(0.05, 0.6);
    if !(0.0..=12.0).contains(&f) {
        return Err(refuse("floor", "floor must be 0 to 12"));
    }
    if f == 0.0 && holes != "none" {
        return Err(refuse("holes", "holes need a floor under the sockets"));
    }
    if f > 0.0 && f < 0.8 {
        return Err(refuse("floor", "floor under 0.8"));
    }
    if (holes == "magnet" || holes == "both") && f - fit.magnet_h < GRID.min_hole_material {
        return Err(refuse("holes", "holes leave under 0.6 of material"));
    }
    if holes != "none" && fit.magnet_d > GRID.pitch / 2.0 - GRID.hole_spacing - 1.0 && holes != "screw" {
        return Err(refuse("holes", "the magnet hole does not fit in the cell"));
    }
    let bed = o.get("bed").and_then(|b| {
        let w = b.get("w").and_then(Value::as_f64).unwrap_or(0.0);
        let d = b.get("d").and_then(Value::as_f64).unwrap_or(0.0);
        if w > 0.0 { Some((w, d)) } else { None }
    });
    let tabs = bool_at(o, "tabs", false);
    let xs = split_cells(u, m.l, m.r, bed.map(|b| b.0), tabs)?;
    let ys = split_cells(v, m.f, m.b, bed.map(|b| b.1), tabs)?;
    let p = GRID.pitch;
    let z = f + socket_height();
    let rib_at_tab = p / 2.0 - socket_half(GRID.tab_height) - (GRID.tab_depth + gap);
    if tabs && (xs.len() > 1 || ys.len() > 1) && !(rib_at_tab >= 0.3) {
        return Err(refuse("tabs", "tabs need the floor or a wider rib"));
    }
    let mut out: Vec<PlatePiece> = Vec::new();
    for (ix, (i0, ni)) in xs.iter().enumerate() {
        for (iy, (j0, nj)) in ys.iter().enumerate() {
            let (i0, ni, j0, nj) = (*i0, *ni, *j0, *nj);
            let xlo = if i0 == 0 { 0.0 } else { m.l + p * i0 as f64 };
            let xhi = if i0 + ni == u { m.l + p * u as f64 + m.r } else { m.l + p * (i0 + ni) as f64 };
            let ylo = if j0 == 0 { 0.0 } else { m.f + p * j0 as f64 };
            let yhi = if j0 + nj == v { m.f + p * v as f64 + m.b } else { m.f + p * (j0 + nj) as f64 };
            let rad = [
                if i0 + ni == u && j0 + nj == v { GRID.plate_r } else { 0.0 },
                if i0 == 0 && j0 + nj == v { GRID.plate_r } else { 0.0 },
                if i0 == 0 && j0 == 0 { GRID.plate_r } else { 0.0 },
                if i0 + ni == u && j0 == 0 { GRID.plate_r } else { 0.0 },
            ];
            let ring = ring_pts((xlo + xhi) / 2.0, (ylo + yhi) / 2.0, (xhi - xlo) / 2.0, (yhi - ylo) / 2.0, rad);
            let mut tris = loft(&[(0.0, ring.clone()), (z, ring)]);
            let mut cuts: Vec<Vec<[[f64; 3]; 3]>> = Vec::new();
            for i in i0..i0 + ni {
                for j in j0..j0 + nj {
                    cuts.push(cell_cut(m.l + p * (i as f64 + 0.5), m.f + p * (j as f64 + 0.5), f));
                }
            }
            if !cuts.is_empty() {
                tris = ops.cut(&tris, &flat(&cuts))?;
            }
            if holes != "none" {
                let mut hs: Vec<Vec<[[f64; 3]; 3]>> = Vec::new();
                for i in i0..i0 + ni {
                    for j in j0..j0 + nj {
                        let cx = m.l + p * (i as f64 + 0.5);
                        let cy = m.f + p * (j as f64 + 0.5);
                        for sx in [-1.0, 1.0] {
                            for sy in [-1.0, 1.0] {
                                hs.push(plate_hole(cx + sx * GRID.hole_spacing, cy + sy * GRID.hole_spacing, holes, &fit, f));
                            }
                        }
                    }
                }
                tris = ops.cut(&tris, &flat(&hs))?;
            }
            let mut tabs_on: Vec<Vec<[[f64; 3]; 3]>> = Vec::new();
            let mut sockets: Vec<Vec<[[f64; 3]; 3]>> = Vec::new();
            if tabs {
                let th = GRID.tab_height;
                if ix + 1 < xs.len() {
                    for j in j0..j0 + nj {
                        tabs_on.push(dove(xhi, m.f + p * (j as f64 + 0.5), 1.0, 0.0, 0.0, th, true));
                    }
                }
                if iy + 1 < ys.len() {
                    for i in i0..i0 + ni {
                        tabs_on.push(dove(m.l + p * (i as f64 + 0.5), yhi, 1.0, 0.0, 0.0, th, false));
                    }
                }
                if ix > 0 {
                    for j in j0..j0 + nj {
                        sockets.push(dove(xlo, m.f + p * (j as f64 + 0.5), 1.0, gap, -0.5, th + gap, true));
                    }
                }
                if iy > 0 {
                    for i in i0..i0 + ni {
                        sockets.push(dove(m.l + p * (i as f64 + 0.5), ylo, 1.0, gap, -0.5, th + gap, false));
                    }
                }
            }
            if !sockets.is_empty() {
                tris = ops.cut(&tris, &flat(&sockets))?;
            }
            if !tabs_on.is_empty() {
                let mut all = vec![tris];
                all.extend(tabs_on);
                tris = ops.join(&all)?;
            }
            if tris.len() > MAX_TRIS {
                return Err(refuse("size", "a piece makes more triangles than allowed"));
            }
            let e = extent(&tris);
            out.push(PlatePiece {
                at: [xlo, ylo],
                index: [ix as i64, iy as i64],
                cells: [ni, nj],
                stats: PlateStats {
                    width: e.width,
                    depth: e.depth,
                    height: e.height,
                    size: [e.width, e.depth, e.height],
                    lo: e.lo,
                    hi: e.hi,
                    triangles: tris.len(),
                    volume: volume(&tris) / 1000.0,
                    pieces: 1,
                    cells: [ni, nj],
                },
                tris,
            });
        }
    }
    let n = out.len() as i64;
    for p in out.iter_mut() {
        p.stats.pieces = n;
    }
    Ok(out)
}
