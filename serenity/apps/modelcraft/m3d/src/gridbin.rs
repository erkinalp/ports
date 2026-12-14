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
