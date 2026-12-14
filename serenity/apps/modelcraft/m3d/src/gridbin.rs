//! grid-bin-solid.js (0.13 MW.102) — the 42 mm grid's table, fit values, ring profiles, levels, loft skins, volume and
//! extent (the pure layout half; binSolid / baseplateSolids take the app's join/cut and are not here yet).

use serde_json::Value;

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
