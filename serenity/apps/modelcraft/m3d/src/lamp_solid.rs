//! lamp-solid.js (0.15 MW.806) — the two other things the vase dialog makes: a lamp shade (a vase body, open at both
//! ends, with a fitter ring on spokes) and a night light (a base with a pocket and a cable notch, and a shade closed at
//! the top that sits on the base's lip). The body, cross-section, twist, pattern and wall are the vase's own
//! (`vase-solid.js`). Millimetres, z up, on z = 0. Ported from `modelcraft-v0.16.0/app/lamp-solid.js`.
//!
//!   [`shade_solid`]   `shadeSolid(o)` → [`ShadeSolid`]: one closed solid, open at both ends; `o.ring {at, hole,
//!                     width, thick}`, `o.spokes {count, width}`, and the union of the wall, the ring and the spokes
//!                     through the supplied [`BoolOps`] (`print-solid.js` booleanTris 'union')
//!   [`night_solids`]  `nightSolids(o)` → [`NightSolids`]: the closed shade and the base (a pocket and a cable notch
//!                     cut out of it) through [`BoolOps::cut`]
//!   [`bulb_shape`]    `bulbShape(b)` → `[[radius, distance from its base] …]` of the plain bulb drawn for clearance
//!   [`bulb_gap`]      `bulbGap(tris, b)` → the smallest signed distance from the surfaces to that bulb (negative:
//!                     they overlap); `b {dia, length, z0, dir}` with `dir` +1 up, −1 down
//!   [`lamp_rows`]     `lampRows(height)`: the body's rows (20 to 80)
//!   `skin` (private)  the vase's wall on its own, open at the foot and open or closed (with the wall's thickness) at
//!                     the top; the 0.15 straight pieces (`footStraight` / `mouthStraight`) are read here
//!
//! Refusals carry the JS `Error.code` as the message prefix (`hole`, `ringsize`, `spokecount`, `spokethin`, `spoke-
//! reach`, `bighole`, `bigring`, `spokes`, `cut`, `gap`, `lip`, `pocketsmall`, `pocket`, `depth`, `notchwide`,
//! `notch`, `notchlip`, `bulb`, `profile`, `wall`, `twist`, `straight`, `section`, `outline`, `size`).

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::Value;

use crate::error::{Error, Res};
use crate::gridbin::BoolOps;
use crate::js as v8;
use crate::jsmath::JsMath;
use crate::vase::{BodyOpts, GROUP_MAX_TRIS, MAX_TRIS, MIN_WALL, VBuilder, controls, monotone, offset_ring, section, volume_tris};

type P2 = [f64; 2];
type P3 = [f64; 3];
/// A triangle: three corners, counter-clockwise seen from outside.
pub type Tri = [P3; 3];

const TAU: f64 = core::f64::consts::TAU;
const RING_N: usize = 96;

fn refuse(code: &str, msg: &str) -> Error {
    Error::Msg(format!("{code}: {msg}"))
}

/// `lampRows(height)`: the rows of a lamp body, 20 to 80 in steps of 20.
pub fn lamp_rows(height: f64) -> f64 {
    let r = v8::round((height / 3.0) / 20.0) * 20.0;
    v8::max(20.0, v8::min(80.0, r))
}

// ---------------------------------------------------------------- options

/// The vase body settings a lamp shade or night light is built from (the `o` of the JS `skin`).
#[derive(Clone, Debug, PartialEq)]
pub struct LampBody {
    /// `'straight' | 'cone' | 'barrel' | 'belly' | 'tulip' | 'bottle' | 'drawn'` (empty is belly)
    pub body: String,
    /// The widest diameter (mm); must be above zero
    pub width: f64,
    /// The height (mm); must be above zero
    pub height: f64,
    /// The foot diameter (mm), default `width * 0.6`
    pub foot_w: Option<f64>,
    /// The mouth diameter (mm), default `width * 0.6`
    pub mouth_w: Option<f64>,
    /// The wall thickness (mm), at least 0.4
    pub wall: f64,
    /// The body rows; `None` = [`lamp_rows`] of the height
    pub rows: Option<f64>,
    /// The points round the ring; `None` = 96
    pub n: Option<f64>,
    /// `'round' | 'polygon' | 'star' | 'wave' | 'outline'` (empty is round)
    pub section: String,
    /// The cross-section settings (`sides`/`rounding`, `points`/`depth`, `count`/`depth`, or `points`); null = the body
    /// options themselves, as the JS `o.sectionOpt || o`
    pub section_opt: Value,
    /// The top cross-section: `'same'` or a section; empty is the same
    pub top: String,
    /// The top cross-section settings; null = `{}`
    pub top_opt: Value,
    /// Twist in degrees (at most 720)
    pub twist: f64,
    /// `'none' | 'ribs' | 'rings' | 'diamond'` (empty is none)
    pub pattern: String,
    /// The pattern count, default 12
    pub pat_count: f64,
    /// The pattern depth (mm), default 0
    pub pat_depth: f64,
    /// `footStraight` (mm, default 0): a straight piece at the foot
    pub foot_straight: f64,
    /// `mouthStraight` (mm, default 0): a straight piece at the mouth
    pub mouth_straight: f64,
    /// `o.foot.height` (mm) when a foot is given; the lamp dialog deletes `o.foot`, so default none
    pub foot_h: Option<f64>,
    /// The drawn body profile `[[height fraction, radius] …]` (3 to 12 points)
    pub points: Vec<P2>,
}

impl Default for LampBody {
    fn default() -> Self {
        LampBody {
            body: "belly".into(),
            // width and height carry no default in the JS: missing means 0 here, which `skin` refuses as `profile`
            width: 0.0,
            height: 0.0,
            foot_w: None,
            mouth_w: None,
            wall: 2.0,
            rows: None,
            n: None,
            section: "round".into(),
            section_opt: Value::Null,
            top: "same".into(),
            top_opt: Value::Null,
            twist: 0.0,
            pattern: "none".into(),
            pat_count: 12.0,
            pat_depth: 0.0,
            foot_straight: 0.0,
            mouth_straight: 0.0,
            foot_h: None,
            points: Vec::new(),
        }
    }
}

/// The shade's fitter ring: where it sits, the hole (mm diameter, required) and its section (width and thickness).
#[derive(Clone, Debug, PartialEq)]
pub struct ShadeRing {
    /// `'top' | 'bottom'`; anything else is top
    pub at: String,
    /// The hole diameter (mm); `None` = not given, refused `hole`
    pub hole: Option<f64>,
    /// The ring width (mm), default 6
    pub width: f64,
    /// The ring thickness (mm), default 3
    pub thick: f64,
}

impl Default for ShadeRing {
    fn default() -> Self {
        ShadeRing { at: "top".into(), hole: None, width: 6.0, thick: 3.0 }
    }
}

/// The spokes round the ring: their count (3 to 8, an integer) and width (mm).
#[derive(Clone, Debug, PartialEq)]
pub struct Spokes {
    /// The count, default 4; 3 to 8 and an integer
    pub count: f64,
    /// The width (mm), default 4
    pub width: f64,
}

impl Default for Spokes {
    fn default() -> Self {
        Spokes { count: 4.0, width: 4.0 }
    }
}

/// `o` of `shadeSolid(o)`: the body, the fitter ring and the spokes. The union is the caller's [`BoolOps`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShadeOpts {
    pub body: LampBody,
    pub ring: ShadeRing,
    pub spokes: Spokes,
}

/// `o.base` of `nightSolids(o)`: the base's height, its lip, the gap at the lip, and the pocket and cable notch.
#[derive(Clone, Debug, PartialEq)]
pub struct BaseOpts {
    /// The base height (mm), default 12
    pub height: f64,
    /// The lip height (mm), default 4
    pub lip: f64,
    /// The gap between the lip and the shade (mm), default 0.3
    pub gap: f64,
    /// The pocket diameter (mm), default 30
    pub pocket: f64,
    /// The pocket depth (mm), default 8
    pub depth: f64,
    /// The cable notch's width (mm), default 5
    pub notch_w: f64,
    /// The cable notch's height (mm), default 6
    pub notch_h: f64,
}

impl Default for BaseOpts {
    fn default() -> Self {
        BaseOpts { height: 12.0, lip: 4.0, gap: 0.3, pocket: 30.0, depth: 8.0, notch_w: 5.0, notch_h: 6.0 }
    }
}

/// `o` of `nightSolids(o)`: the body and the base. The cut is the caller's [`BoolOps`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NightOpts {
    pub body: LampBody,
    pub base: BaseOpts,
}

/// `b` of `bulbShape(b)` and `bulbGap(tris, b)`: the clearance bulb.
#[derive(Clone, Debug, PartialEq)]
pub struct Bulb {
    /// The bulb's diameter (mm)
    pub dia: f64,
    /// The bulb's length (mm)
    pub length: f64,
    /// The height of the bulb's base (mm)
    pub z0: f64,
    /// +1 pointing up, −1 pointing down
    pub dir: f64,
}

impl Default for Bulb {
    fn default() -> Self {
        Bulb { dia: 0.0, length: 0.0, z0: 0.0, dir: 1.0 }
    }
}

// ---------------------------------------------------------------- results

/// The figures of a shade (the JS `statsOf`): size, volume, the thinnest wall, the overhang, and for `shadeSolid` the
/// ring's inner diameter, its place and the spoke count.
#[derive(Clone, Debug, PartialEq)]
pub struct ShadeStats {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub triangles: usize,
    /// cm³ (mm³ / 1000)
    pub volume: f64,
    pub thinnest: f64,
    pub overhang: f64,
    pub held: bool,
    pub rows: f64,
    pub n: usize,
    /// above [`GROUP_MAX_TRIS`]: the result goes straight to a mesh
    pub mesh: bool,
    /// the narrowest inside of the shade over the ring's thickness (mm diameter); None for the night light's shade
    pub inner: Option<f64>,
    /// `'top' | 'bottom'`
    pub ring_at: Option<String>,
    pub ring_z: Option<[f64; 2]>,
    /// the spoke count
    pub spokes: Option<f64>,
}

/// The pieces the shade was unioned from.
#[derive(Clone, Debug, PartialEq)]
pub struct ShadeParts {
    pub wall: Vec<Tri>,
    pub ring: Vec<Tri>,
    pub spokes: Vec<Vec<Tri>>,
}

/// `shadeSolid`'s result: the closed solid, its stats, the inside surface (with the spokes past the ring) for the bulb
/// clearance, and the pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct ShadeSolid {
    pub tris: Vec<Tri>,
    pub stats: ShadeStats,
    pub inside: Vec<Tri>,
    pub parts: ShadeParts,
}

/// The figures of the base: size, volume, the seat height, the pocket and notch and the gap measured at the lip.
#[derive(Clone, Debug, PartialEq)]
pub struct BaseStats {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub triangles: usize,
    pub volume: f64,
    pub mesh: bool,
    /// the base height (`o.base.height`)
    pub seat: f64,
    pub pocket: f64,
    pub pocket_depth: f64,
    /// the base wall round the pocket (mm)
    pub wall: f64,
    /// the gap measured between the lip's outline and the inside of the shade over the lip's height (mm)
    pub gap: f64,
    pub notch_w: f64,
    pub notch_h: f64,
}

/// The closed shade of the night light.
#[derive(Clone, Debug, PartialEq)]
pub struct NightShade {
    pub tris: Vec<Tri>,
    pub stats: ShadeStats,
}

/// The base of the night light.
#[derive(Clone, Debug, PartialEq)]
pub struct NightBase {
    pub tris: Vec<Tri>,
    pub stats: BaseStats,
}

/// `nightSolids`'s result: the shade and the base.
#[derive(Clone, Debug, PartialEq)]
pub struct NightSolids {
    pub shade: NightShade,
    pub base: NightBase,
}

// ---------------------------------------------------------------- small geometry helpers

fn smooth(s: f64) -> f64 {
    s * s * (3.0 - 2.0 * s)
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `segDist(p, a, b)` of vase-solid.js, with V8's `Math.hypot` of three arguments.
fn seg_dist(p: P3, a: P3, b: P3) -> f64 {
    let (abx, aby, abz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let l = abx * abx + aby * aby + abz * abz;
    let t = if l > 0.0 { (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby + (p[2] - a[2]) * abz) / l).clamp(0.0, 1.0) } else { 0.0 };
    v8::hypot3(p[0] - a[0] - t * abx, p[1] - a[1] - t * aby, p[2] - a[2] - t * abz)
}

/// `extent(tris)`: the width, depth and height of the bounds.
fn extent(tris: &[Tri]) -> (f64, f64, f64) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in tris {
        for p in t {
            for k in 0..3 {
                if p[k] < lo[k] {
                    lo[k] = p[k];
                }
                if p[k] > hi[k] {
                    hi[k] = p[k];
                }
            }
        }
    }
    (hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2])
}

/// `RING_N` points round the origin.
fn circle(r: f64) -> Vec<P2> {
    (0..RING_N)
        .map(|j| {
            let a = TAU * j as f64 / RING_N as f64;
            [r * a.jcos(), r * a.jsin()]
        })
        .collect()
}

/// The distance from the axis to a ring of plan points along the direction a (the nearest crossing).
fn radius_at(ring: &[P2], a: f64) -> f64 {
    let dx = a.jcos();
    let dy = a.jsin();
    let mut best = f64::INFINITY;
    let len = ring.len();
    for i in 0..len {
        let p = ring[i];
        let q = ring[(i + 1) % len];
        let s1 = dx * p[1] - dy * p[0];
        let s2 = dx * q[1] - dy * q[0];
        if (s1 <= 0.0 && s2 > 0.0) || (s1 > 0.0 && s2 <= 0.0) {
            let t = s1 / (s1 - s2);
            let d = (p[0] + t * (q[0] - p[0])) * dx + (p[1] + t * (q[1] - p[1])) * dy;
            if d > 0.0 && d < best {
                best = d;
            }
        }
    }
    best
}

/// The smallest distance from the plan origin to a ring's edges.
fn in_radius(ring: &[P2]) -> f64 {
    let mut r = f64::INFINITY;
    let len = ring.len();
    for i in 0..len {
        let a = ring[i];
        let b = ring[(i + 1) % len];
        r = v8::min(r, seg_dist([0.0, 0.0, 0.0], [a[0], a[1], 0.0], [b[0], b[1], 0.0]));
    }
    r
}

// ---------------------------------------------------------------- the body (vase-solid.js's profileFn / levelsOf / makeRing, with the 0.15 straight pieces)

/// The height fraction of the body (0 foot, 1 mouth) remapped round the two straight pieces, as `straightParts(o)`.
#[derive(Clone, Debug)]
struct Parts {
    a: f64,
    b: f64,
    cuts: Vec<f64>,
    lo: f64,
    hi: f64,
    span: f64,
}

impl Parts {
    fn identity() -> Parts {
        Parts { a: 0.0, b: 0.0, cuts: Vec::new(), lo: 0.0, hi: 1.0, span: 1.0 }
    }
    fn low(&self, f: f64) -> bool {
        self.a > 0.0 && f <= self.lo + 1e-9
    }
    fn high(&self, f: f64) -> bool {
        self.b > 0.0 && f >= self.hi - 1e-9
    }
    fn u(&self, f: f64) -> f64 {
        if self.low(f) {
            0.0
        } else if self.high(f) {
            1.0
        } else {
            (f - self.lo) / self.span
        }
    }
    fn at(&self, u: f64) -> f64 {
        self.lo + u * self.span
    }
    fn flat(&self, f: f64) -> bool {
        self.low(f) || self.high(f)
    }
}

fn straight_parts(o: &LampBody) -> Res<Parts> {
    let a = v8::max(0.0, v8::or(o.foot_straight, 0.0));
    let b = v8::max(0.0, v8::or(o.mouth_straight, 0.0));
    if !(a > 0.0 || b > 0.0) {
        return Ok(Parts::identity());
    }
    let h = o.height;
    let foot_h = o.foot_h.map(|v| v8::max(0.0, v8::or(v, 0.0))).unwrap_or(0.0);
    let max = v8::max(0.0, h - foot_h - v8::max(h / 5.0, 5.0));
    if !(a + b <= max + 1e-9) {
        return Err(refuse("straight", &format!("the two straight pieces together can be at most {max} mm at this height")));
    }
    let body_h = h - foot_h;
    let fa = a / body_h;
    let fb = b / body_h;
    let lo = fa;
    let hi = 1.0 - fb;
    let span = hi - lo;
    let mut cuts = Vec::new();
    if a > 0.0 {
        cuts.push(lo);
    }
    if b > 0.0 {
        cuts.push(hi);
    }
    Ok(Parts { a, b, cuts, lo, hi, span })
}

struct Prof {
    g: Rc<dyn Fn(f64) -> f64>,
    c: Vec<P2>,
    part: Parts,
    held: bool,
    min_r: f64,
}

fn profile_fn(o: &LampBody, wall: f64) -> Res<Prof> {
    let bo =
        BodyOpts { body: o.body.clone(), width: o.width, foot_w: o.foot_w, mouth_w: o.mouth_w, wall, rows: 0, points: o.points.clone() };
    let c = controls(&bo)?;
    let min_r = wall + 1.0;
    let xs: Vec<f64> = c.iter().map(|q| q[0]).collect();
    let ys: Vec<f64> = c.iter().map(|q| q[1]).collect();
    let g: Rc<dyn Fn(f64) -> f64> = Rc::from(monotone(&xs, &ys));
    let part = straight_parts(o)?;
    let held = c.iter().any(|q| q[1] < min_r);
    Ok(Prof { g, c, part, held, min_r })
}

fn piece_levels(part: &Parts, rows: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for &x in &part.cuts {
        let next = if part.flat(x - 1e-6) { x + 1.0 / rows } else { x - 1.0 / rows };
        out.push(x);
        if !part.flat(next) {
            out.push(next);
        }
    }
    out
}

fn with_pieces(fs: Vec<f64>, part: &Parts, rows: f64) -> Vec<f64> {
    if part.cuts.is_empty() {
        return fs;
    }
    let keys = piece_levels(part, rows);
    let (Some(&lo), Some(&hi)) = (fs.first(), fs.last()) else {
        return fs;
    };
    let near = 0.5 / rows - 1e-9;
    let last = fs.len() - 1;
    let mut out: Vec<f64> = fs
        .iter()
        .enumerate()
        .filter(|(k, f)| *k == 0 || *k == last || !keys.iter().any(|x| (x - **f).abs() < near))
        .map(|(_, f)| *f)
        .collect();
    for x in keys {
        if x > lo + 1e-6 && x < hi - 1e-6 {
            out.push(x);
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    out
}

fn levels_of(rows: f64, c: &[P2], part: &Parts) -> Vec<f64> {
    let count = if rows >= 0.0 && rows.is_finite() { rows.floor() as i64 + 1 } else { 0 };
    let mut fs: Vec<f64> = (0..count).map(|k| k as f64 / rows).collect();
    fs = with_pieces(fs, part, rows);
    let mut top = c.first().copied().unwrap_or([0.0, f64::NEG_INFINITY]);
    for q in c {
        if q[1] > top[1] + 1e-9 {
            top = *q;
        }
    }
    let wide = part.at(top[0]);
    if !fs.iter().any(|f| (f - wide).abs() < 1e-6) {
        fs.push(wide);
        fs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    }
    fs
}

/// The plan ring of the outer skin at height fraction f (`makeRing`), with the straight pieces, twist and pattern.
struct RingMaker {
    n: usize,
    twist: f64,
    depth: f64,
    cnt: f64,
    pat: String,
    sec_a: Vec<f64>,
    sec_b: Vec<f64>,
    min_r: f64,
    part: Parts,
    g: Rc<dyn Fn(f64) -> f64>,
    held: Cell<bool>,
}

impl RingMaker {
    /// `pf.r(f)`: the body radius at f, held at wall + 1.
    fn r(&self, f: f64) -> f64 {
        let v = (self.g)(self.part.u(f));
        if v < self.min_r {
            self.held.set(true);
            self.min_r
        } else {
            v
        }
    }
    /// `mk.ring(f, shrink)`.
    fn ring(&self, f: f64, shrink: f64) -> Vec<P2> {
        let u = self.part.u(f);
        let bare = self.part.flat(f);
        let r = self.r(f);
        let s = smooth(v8::min(1.0, v8::max(0.0, u)));
        let ta = self.twist * u;
        let (ca, sa) = (ta.jcos(), ta.jsin());
        let mut pts = Vec::with_capacity(self.n);
        for j in 0..self.n {
            let th = TAU * j as f64 / self.n as f64;
            let p = if bare {
                0.0
            } else if self.pat == "ribs" {
                (1.0 + (self.cnt * th).jcos()) / 2.0
            } else if self.pat == "rings" {
                (1.0 + (TAU * self.cnt * u).jcos()) / 2.0
            } else if self.pat == "diamond" {
                let ph = core::f64::consts::PI * self.cnt * u * 0.5;
                ((1.0 + (self.cnt * th + ph).jcos()) / 2.0) * ((1.0 + (self.cnt * th - ph).jcos()) / 2.0)
            } else {
                0.0
            };
            let a = self.sec_a.get(j).copied().unwrap_or(1.0);
            let b = self.sec_b.get(j).copied().unwrap_or(1.0);
            let mut rho = r * (a * (1.0 - s) + b * s) - self.depth * p - shrink;
            if rho < self.min_r {
                rho = self.min_r;
                self.held.set(true);
            }
            let (ct, st) = (th.jcos(), th.jsin());
            pts.push([rho * ct * ca - rho * st * sa, rho * ct * sa + rho * st * ca]);
        }
        pts
    }
    /// `slope(f)`: the wall's slope at f (1 on a straight piece).
    fn slope(&self, f: f64, h: f64) -> f64 {
        if self.part.flat(f) {
            return 1.0;
        }
        let e = 1e-3;
        let hi = v8::min(1.0, f + e);
        let lo = v8::max(0.0, f - e);
        let d = (self.r(hi) - self.r(lo)) / (hi - lo) / h;
        1.0 / (1.0 + d * d).sqrt()
    }
    /// `insetRing(f, k)`: the outer ring at f offset inwards by the wall over the slope.
    fn inset_ring(&self, f: f64, k: f64, h: f64, wall: f64) -> Vec<P2> {
        let ring = self.ring(f, 0.0);
        let sl = self.slope(f, h);
        offset_ring(&ring, (-wall * k) / v8::max(0.5, sl))
    }
}

/// `skin(o, closedTop)`: the vase's wall on its own, open at the foot and open or closed (with the wall's thickness) at
/// the top.
struct Skin {
    tris: Vec<Tri>,
    inside: Vec<Tri>,
    thinnest: f64,
    overhang: f64,
    held: bool,
    rows: f64,
    n: usize,
    h: f64,
    wall: f64,
    mk: RingMaker,
}

impl Skin {
    fn ring(&self, f: f64) -> Vec<P2> {
        self.mk.ring(f, 0.0)
    }
    fn inset_ring(&self, f: f64) -> Vec<P2> {
        self.mk.inset_ring(f, 1.0, self.h, self.wall)
    }
    fn inset_ring_k(&self, f: f64, k: f64) -> Vec<P2> {
        self.mk.inset_ring(f, k, self.h, self.wall)
    }
}

fn section_arg(o: &LampBody) -> Value {
    if js_truthy(&o.section_opt) {
        return o.section_opt.clone();
    }
    // `o.sectionOpt || o`: only `points` (the drawn profile) is read from the body options by `section`
    let mut m = serde_json::Map::new();
    if !o.points.is_empty() {
        let pts: Vec<Value> = o.points.iter().map(|p| Value::Array(vec![Value::from(p[0]), Value::from(p[1])])).collect();
        m.insert("points".into(), Value::Array(pts));
    }
    Value::Object(m)
}

fn js_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|x| x != 0.0 && !x.is_nan()).unwrap_or(false),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn skin(o: &LampBody, closed_top: bool) -> Res<Skin> {
    let wall = v8::or(o.wall, 2.0);
    let h = o.height;
    let n_in = o.n.unwrap_or(96.0);
    let n_f = v8::max(24.0, v8::round(n_in / 4.0) * 4.0);
    let n = if n_f.is_finite() && n_f >= 1.0 { n_f as usize } else { 24 };
    // checkCommon({ ...o, hollow: true, wall })
    if !(wall >= MIN_WALL) {
        return Err(refuse("wall", "the wall must be at least 0.4 mm"));
    }
    if !(v8::or(o.twist, 0.0).abs() <= 720.0) {
        return Err(refuse("twist", "the twist must be 720 degrees or less"));
    }
    if !(h > 0.0) || !(o.width > 0.0) {
        return Err(refuse("profile", "the height and width must be above zero"));
    }
    let rows = match o.rows {
        Some(r) => r,
        None => lamp_rows(h),
    };
    let prof = profile_fn(o, wall)?;
    let lv = levels_of(rows, &prof.c, &prof.part);
    let sec_a = section(if o.section.is_empty() { "round" } else { &o.section }, n, &section_arg(o))?;
    let sec_b = if !o.top.is_empty() && o.top != "same" {
        let arg = if js_truthy(&o.top_opt) { o.top_opt.clone() } else { Value::Object(serde_json::Map::new()) };
        section(&o.top, n, &arg)?
    } else {
        sec_a.clone()
    };
    let mk = RingMaker {
        n,
        twist: v8::or(o.twist, 0.0) * core::f64::consts::PI / 180.0,
        depth: v8::max(0.0, v8::or(o.pat_depth, 0.0)),
        cnt: v8::max(1.0, v8::round(v8::or(o.pat_count, 12.0))),
        pat: if o.pattern.is_empty() { "none".into() } else { o.pattern.clone() },
        sec_a,
        sec_b,
        min_r: prof.min_r,
        part: prof.part.clone(),
        g: prof.g.clone(),
        held: Cell::new(prof.held),
    };
    let f_top = if closed_top { (h - wall) / h } else { 1.0 };
    if !(f_top > 0.1) {
        return Err(refuse("wall", "the wall is too thick for this height"));
    }
    let in_rows = if closed_top { v8::max(2.0, v8::round(rows * f_top)) } else { lv.len() as f64 - 1.0 };
    let mut f_in = lv.clone();
    if closed_top {
        let count = if in_rows.is_finite() && in_rows >= 0.0 { in_rows as usize } else { 2 };
        f_in = (0..=count).map(|m| (f_top * m as f64) / in_rows).collect();
        f_in = with_pieces(f_in, &prof.part, rows);
    }
    let mut b = VBuilder::new();
    let outer: Vec<Vec<usize>> = lv.iter().map(|&f| b.add(&mk.ring(f, 0.0), f * h)).collect();
    let inner_pts: Vec<Vec<P2>> = f_in.iter().map(|&f| mk.inset_ring(f, 1.0, h, wall)).collect();
    let mut inner: Vec<Vec<usize>> = Vec::new();
    for (m, &f) in f_in.iter().enumerate() {
        let pts: &[P2] = inner_pts.get(m).map(Vec::as_slice).unwrap_or(&[]);
        inner.push(b.add(pts, f * h));
    }
    for k in 0..outer.len().saturating_sub(1) {
        b.strip(&outer[k], &outer[k + 1]);
    }
    for m in 0..inner.len().saturating_sub(1) {
        b.strip(&inner[m + 1], &inner[m]);
    }
    if let (Some(i0), Some(o0)) = (inner.first(), outer.first()) {
        b.strip(i0, o0);
    }
    let o_t = outer.last().cloned().unwrap_or_default();
    let i_t = inner.last().cloned().unwrap_or_default();
    if closed_top {
        let c = b.centre(&o_t, h);
        b.fan(c, &o_t, true);
        let c = b.centre(&i_t, f_top * h);
        b.fan(c, &i_t, false);
    } else {
        b.strip(&o_t, &i_t);
    }
    let tris = b.out();
    let verts = b.v.clone();
    let vp = |i: usize| verts.get(i).copied().unwrap_or([f64::NAN; 3]);
    // the inside surface by itself, for the bulb
    let mut inside: Vec<Tri> = Vec::new();
    for m in 0..inner.len().saturating_sub(1) {
        let (Some(im), Some(im1)) = (inner.get(m), inner.get(m + 1)) else { continue };
        for j in 0..n {
            let j1 = (j + 1) % n;
            let (Some(&a0), Some(&a1), Some(&b1), Some(&b0)) = (im.get(j), im.get(j1), im1.get(j1), im1.get(j)) else { continue };
            inside.push([vp(a0), vp(a1), vp(b1)]);
            inside.push([vp(a0), vp(b1), vp(b0)]);
        }
    }
    // the thinnest wall, measured: inner points against the outer rings and their vertical edges near the same height
    let mut thinnest = f64::INFINITY;
    let step = if inner.is_empty() { 1 } else { v8::max(1.0, ((inner.len() as f64 - 1.0) / 30.0).floor()) as usize };
    let step = step.max(1);
    let mut m = 0usize;
    while m < inner.len() {
        let z = f_in.get(m).copied().unwrap_or(f64::NAN) * h;
        let mut k0 = 0usize;
        while k0 + 1 < lv.len() && lv[k0 + 1] * h < z {
            k0 += 1;
        }
        if let Some(im) = inner.get(m) {
            for &id in im {
                let p = vp(id);
                let k_from = k0.saturating_sub(2);
                let k_to = lv.len().saturating_sub(1).min(k0 + 3);
                for k in k_from..=k_to {
                    let Some(ok) = outer.get(k) else { continue };
                    for j in 0..n {
                        let (Some(&ja), Some(&jb)) = (ok.get(j), ok.get((j + 1) % n)) else { continue };
                        let d = seg_dist(p, vp(ja), vp(jb));
                        if d < thinnest {
                            thinnest = d;
                        }
                        if k + 1 < lv.len() {
                            if let Some(&up) = outer.get(k + 1).and_then(|r| r.get(j)) {
                                let d2 = seg_dist(p, vp(ja), vp(up));
                                if d2 < thinnest {
                                    thinnest = d2;
                                }
                            }
                        }
                    }
                }
            }
        }
        m += step;
    }
    let mut over = 0.0f64;
    for k in 0..outer.len().saturating_sub(1) {
        for j in 0..n {
            let (Some(&ja), Some(&jb)) = (outer[k].get(j), outer[k + 1].get(j)) else { continue };
            let p = vp(ja);
            let q = vp(jb);
            let dz = q[2] - p[2];
            if dz <= 1e-9 {
                continue;
            }
            let rad = v8::hypot2(p[0], p[1]);
            let den = if v8::truthy(rad) { rad } else { 1.0 };
            let d = ((q[0] - p[0]) * p[0] + (q[1] - p[1]) * p[1]) / den;
            if d > 0.0 {
                over = v8::max(over, (d.jatan2(dz) * 180.0) / core::f64::consts::PI);
            }
        }
    }
    let held = mk.held.get();
    Ok(Skin { tris, inside, thinnest, overhang: over, held, rows, n, h, wall, mk })
}

fn stats_of(tris: &[Tri], s: &Skin, extra: Option<(f64, &str, [f64; 2], f64)>) -> Res<ShadeStats> {
    if tris.len() > MAX_TRIS {
        return Err(refuse("size", &format!("this makes {} triangles, more than {} allowed", tris.len(), MAX_TRIS)));
    }
    let (width, depth, height) = extent(tris);
    let (inner, ring_at, ring_z, spokes) = match extra {
        Some((inner, at, rz, sp)) => (Some(inner), Some(at.to_string()), Some(rz), Some(sp)),
        None => (None, None, None, None),
    };
    Ok(ShadeStats {
        width,
        depth,
        height,
        triangles: tris.len(),
        volume: volume_tris(tris) / 1000.0,
        thinnest: s.thinnest,
        overhang: s.overhang,
        held: s.held,
        rows: s.rows,
        n: s.n,
        mesh: tris.len() > GROUP_MAX_TRIS,
        inner,
        ring_at,
        ring_z,
        spokes,
    })
}

// ---------------------------------------------------------------- exact coordinates after a union or a cut

#[derive(Clone)]
struct Face {
    t: Tri,
    n: P3,
}

/// The solid library answers in 32-bit coordinates, which leaves flat facets very slightly uneven (the print check can
/// read that as a part passing through itself). Each corner of the answer goes back to the 64-bit corner it came from;
/// a new corner (where two parts meet) goes onto the planes of the input triangles it lies on.
fn exact(parts: &[Vec<Tri>], tris: &[Tri]) -> Vec<Tri> {
    let mut corners: HashMap<String, Vec<P3>> = HashMap::new();
    let mut planes: HashMap<String, Vec<Face>> = HashMap::new();
    let mut memo: HashMap<String, P3> = HashMap::new();
    let cell = |p: P3, d: f64| -> [f64; 3] { [(p[0] / d).floor(), (p[1] / d).floor(), (p[2] / d).floor()] };
    let ckey = |c: [f64; 3]| format!("{},{},{}", v8::num_str(c[0]), v8::num_str(c[1]), v8::num_str(c[2]));
    let pkey = |p: P3| format!("{},{},{}", v8::num_str(p[0]), v8::num_str(p[1]), v8::num_str(p[2]));
    let irange = |lo: f64, hi: f64| -> Vec<i64> {
        if lo.is_finite() && hi.is_finite() && lo <= hi { ((lo as i64)..=(hi as i64)).collect() } else { Vec::new() }
    };
    for part in parts {
        for t in part {
            for p in t {
                corners.entry(ckey(cell(*p, 0.5))).or_default().push(*p);
            }
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let l = v8::hypot3(n[0], n[1], n[2]);
            if !(l > 0.0) {
                continue;
            }
            let face = Face { t: *t, n: [n[0] / l, n[1] / l, n[2] / l] };
            let lo = cell(
                [
                    v8::min(v8::min(t[0][0], t[1][0]), t[2][0]) - 1e-3,
                    v8::min(v8::min(t[0][1], t[1][1]), t[2][1]) - 1e-3,
                    v8::min(v8::min(t[0][2], t[1][2]), t[2][2]) - 1e-3,
                ],
                4.0,
            );
            let hi = cell(
                [
                    v8::max(v8::max(t[0][0], t[1][0]), t[2][0]) + 1e-3,
                    v8::max(v8::max(t[0][1], t[1][1]), t[2][1]) + 1e-3,
                    v8::max(v8::max(t[0][2], t[1][2]), t[2][2]) + 1e-3,
                ],
                4.0,
            );
            for x in irange(lo[0], hi[0]) {
                for y in irange(lo[1], hi[1]) {
                    for z in irange(lo[2], hi[2]) {
                        planes.entry(format!("{x},{y},{z}")).or_default().push(face.clone());
                    }
                }
            }
        }
    }
    let on = |face: &Face, p: P3| -> bool {
        if dot(sub(p, face.t[0]), face.n).abs() > 1e-4 {
            return false;
        }
        for i in 0..3 {
            let u = face.t[i];
            let e = sub(face.t[(i + 1) % 3], u);
            if dot(cross(e, sub(p, u)), face.n) < -1e-4 * v8::hypot3(e[0], e[1], e[2]) {
                return false;
            }
        }
        true
    };
    let mut fix = |p: P3| -> P3 {
        let id = pkey(p);
        if let Some(r) = memo.get(&id) {
            return *r;
        }
        let c = cell(p, 0.5);
        let mut near = 2e-4;
        let mut best: Option<P3> = None;
        for x in -1..=1i64 {
            for y in -1..=1i64 {
                for z in -1..=1i64 {
                    let k = ckey([c[0] + x as f64, c[1] + y as f64, c[2] + z as f64]);
                    if let Some(list) = corners.get(&k) {
                        for q in list {
                            let d = v8::hypot3(p[0] - q[0], p[1] - q[1], p[2] - q[2]);
                            if d < near {
                                near = d;
                                best = Some(*q);
                            }
                        }
                    }
                }
            }
        }
        let r = match best {
            Some(q) => q,
            None => {
                let mut rr = p;
                let under: Vec<&Face> =
                    planes.get(&ckey(cell(p, 4.0))).map(|list| list.iter().filter(|f| on(f, p)).collect()).unwrap_or_default();
                for _ in 0..20 {
                    for face in &under {
                        let d = dot(sub(rr, face.t[0]), face.n);
                        rr = [rr[0] - d * face.n[0], rr[1] - d * face.n[1], rr[2] - d * face.n[2]];
                    }
                }
                rr
            }
        };
        memo.insert(id, r);
        r
    };
    tris.iter().map(|t| [fix(t[0]), fix(t[1]), fix(t[2])]).collect()
}

// ---------------------------------------------------------------- the lamp shade

/// An annular prism between the radii ri and ro from z0 to z1.
fn annulus(ri: f64, ro: f64, z0: f64, z1: f64) -> Vec<Tri> {
    let mut b = VBuilder::new();
    let o = circle(ro);
    let i = circle(ri);
    let o0 = b.add(&o, z0);
    let o1 = b.add(&o, z1);
    let i0 = b.add(&i, z0);
    let i1 = b.add(&i, z1);
    b.strip(&o0, &o1);
    b.strip(&i1, &i0);
    b.strip(&o1, &i1);
    b.strip(&i0, &o0);
    b.out()
}

/// One spoke along the angle a: from x0 out to where `end(z)` (plan ring) is met, `width` wide, from z0 to z1.
fn spoke(a: f64, x0: f64, width: f64, z0: f64, z1: f64, end: &dyn Fn(f64) -> Vec<P2>) -> Res<Vec<Tri>> {
    const K: usize = 8;
    const Z: usize = 4;
    let ca = a.jcos();
    let sa = a.jsin();
    let mut b = VBuilder::new();
    let mut levels: Vec<Vec<usize>> = Vec::new();
    for k in 0..=Z {
        let z = z0 + ((z1 - z0) * k as f64) / Z as f64;
        // the wall ring turned so that the spoke points along +x
        let ring: Vec<P2> = end(z).into_iter().map(|[x, y]| [x * ca + y * sa, -x * sa + y * ca]).collect();
        if ring.is_empty() {
            return Err(refuse("spokereach", "a spoke does not reach the wall: use narrower spokes or a narrower ring"));
        }
        let mut e: Vec<P2> = Vec::new();
        let mut s: Vec<P2> = Vec::new();
        for i in 0..=K {
            let v = -width / 2.0 + (width * i as f64) / K as f64;
            let mut xmax = f64::INFINITY;
            for j in 0..ring.len() {
                let p = ring[j];
                let q = ring[(j + 1) % ring.len()];
                if (p[1] <= v && q[1] > v) || (p[1] > v && q[1] <= v) {
                    let x = p[0] + ((v - p[1]) / (q[1] - p[1])) * (q[0] - p[0]);
                    if x > 0.0 && x < xmax {
                        xmax = x;
                    }
                }
            }
            if !(xmax > x0 + 0.05) || xmax == f64::INFINITY {
                return Err(refuse("spokereach", "a spoke does not reach the wall: use narrower spokes or a narrower ring"));
            }
            e.push([xmax * ca - v * sa, xmax * sa + v * ca]);
            s.push([x0 * ca - v * sa, x0 * sa + v * ca]);
        }
        let mut pts = e;
        pts.extend(s.iter().rev().copied());
        levels.push(b.add(&pts, z));
    }
    for k in 0..Z {
        b.strip(&levels[k], &levels[k + 1]);
    }
    let last = 2 * K + 1; // loop index of the start point beside end point i is last − i
    for (ids, up) in [(levels[0].clone(), false), (levels[Z].clone(), true)] {
        for i in 0..K {
            let (s0, e0, e1, s1) = (ids[last - i], ids[i], ids[i + 1], ids[last - i - 1]);
            if up {
                b.t(s0, e0, e1);
                b.t(s0, e1, s1);
            } else {
                b.t(s0, e1, e0);
                b.t(s0, s1, e1);
            }
        }
    }
    Ok(b.out())
}

/// `shadeSolid(o)`: a lamp shade — the vase's wall, open at both ends, with a fitter ring on spokes, unioned into one
/// closed solid through the supplied [`BoolOps::join`]. The `inside` is the inside surface (and the spokes past the
/// ring) for the bulb clearance.
pub fn shade_solid(o: &ShadeOpts, mut ops: Option<&mut dyn BoolOps>) -> Res<ShadeSolid> {
    let hole = o.ring.hole.unwrap_or(f64::NAN);
    let rw = o.ring.width;
    let th = o.ring.thick;
    let count = o.spokes.count;
    let sw = o.spokes.width;
    let at = if o.ring.at == "bottom" { "bottom" } else { "top" };
    let h = o.body.height;
    if !(hole >= 2.0) {
        return Err(refuse("hole", "the hole must be at least 2 mm"));
    }
    if !(rw >= MIN_WALL && th >= MIN_WALL && th <= h / 4.0) {
        return Err(refuse(
            "ringsize",
            &format!("the ring width and thickness must be at least {MIN_WALL} mm, and the ring no thicker than a quarter of the height"),
        ));
    }
    if !(v8::is_integer(count) && count >= 3.0 && count <= 8.0) {
        return Err(refuse("spokecount", "there are 3 to 8 spokes"));
    }
    if !(sw >= MIN_WALL) {
        return Err(refuse("spokethin", &format!("the spokes must be at least {MIN_WALL} mm wide")));
    }
    let s = skin(&o.body, false)?;
    let z0 = if at == "top" { h - th } else { 0.0 };
    let z1 = if at == "top" { h } else { th };
    // the narrowest inside of the shade over the thickness of the ring
    let mut inner = f64::INFINITY;
    for k in 0..=4 {
        inner = v8::min(inner, in_radius(&s.inset_ring((z0 + (th * k as f64) / 4.0) / h)));
    }
    let rh = hole / 2.0;
    let ro = rh + rw;
    if rh >= inner {
        return Err(refuse("bighole", "the hole is wider than the shade at the ring"));
    }
    if ro > inner - 0.5 {
        return Err(refuse("bigring", "the ring does not fit inside the shade at the ring"));
    }
    let fit = 2.0 * ro * (core::f64::consts::PI / count).jsin();
    if !(sw < fit) {
        return Err(refuse("spokes", "the spokes are wider than fit round the ring"));
    }
    let Some(ops) = ops.as_deref_mut() else {
        return Err(refuse("cut", "the shade needs the solid library"));
    };
    let mid = |z: f64| -> Vec<P2> { s.inset_ring_k(v8::min(1.0, v8::max(0.0, z / h)), 0.5) };
    let count_i = count as usize;
    let mut spokes: Vec<Vec<Tri>> = Vec::new();
    let mut outer_spokes: Vec<Vec<Tri>> = Vec::new();
    for i in 0..count_i {
        let a = TAU * i as f64 / count;
        spokes.push(spoke(a, rh + rw / 2.0, sw, z0, z1, &mid)?);
        outer_spokes.push(spoke(a, ro, sw, z0, z1, &mid)?); // the part past the ring, measured against the bulb
    }
    let ring_tris = annulus(rh, ro, z0, z1);
    let mut solids: Vec<Vec<Tri>> = Vec::new();
    solids.push(s.tris.clone());
    solids.push(ring_tris.clone());
    solids.extend(spokes.iter().cloned());
    let union = ops.join(&solids)?;
    let tris = exact(&solids, &union);
    let stats = stats_of(&tris, &s, Some((2.0 * inner, at, [z0, z1], count)))?;
    let mut inside = s.inside.clone();
    for list in &outer_spokes {
        inside.extend(list.iter().copied());
    }
    Ok(ShadeSolid { tris, stats, inside, parts: ShadeParts { wall: s.tris, ring: ring_tris, spokes } })
}

// ---------------------------------------------------------------- the night light

/// `nightSolids(o)`: the night light — the closed shade and the base (a base disc with a lip that sits in the shade's
/// mouth, a pocket and a cable notch cut out of it through [`BoolOps::cut`]).
pub fn night_solids(o: &NightOpts, mut ops: Option<&mut dyn BoolOps>) -> Res<NightSolids> {
    let b = &o.base;
    let hb = b.height;
    let lip = b.lip;
    let gap = b.gap;
    let pocket = b.pocket;
    let depth = b.depth;
    let nw = b.notch_w;
    let nh = b.notch_h;
    if !(gap >= 0.1) {
        return Err(refuse("gap", "the gap at the lip must be at least 0.1 mm"));
    }
    if !(lip >= 1.0 && hb >= 2.0) {
        return Err(refuse("lip", "the base must be at least 2 mm high and the lip at least 1 mm"));
    }
    let s = skin(&o.body, true)?;
    let h = s.h;
    let n = s.n;
    if !(lip < h / 2.0) {
        return Err(refuse("lip", "the lip is too high for the shade"));
    }
    let foot = s.ring(0.0);
    // the lip fits inside the shade over its whole height: the narrowest inside in each direction, then set in by the gap
    let levels: Vec<Vec<P2>> = (0..9).map(|k| s.inset_ring((lip * k as f64) / 8.0 / h)).collect();
    let env: Vec<P2> = foot
        .iter()
        .map(|p| {
            let a = p[1].jatan2(p[0]);
            let mut r = f64::INFINITY;
            for q in &levels {
                r = v8::min(r, radius_at(q, a));
            }
            [r * a.jcos(), r * a.jsin()]
        })
        .collect();
    let lip_ring = offset_ring(&env, -gap);
    let lip_in = in_radius(&lip_ring);
    let wall_min = v8::max(s.wall, MIN_WALL);
    let top = hb + lip;
    if !(pocket >= 2.0) {
        return Err(refuse("pocketsmall", "the pocket must be at least 2 mm across"));
    }
    if !(pocket / 2.0 <= lip_in - wall_min) {
        return Err(refuse("pocket", "the pocket is wider than the base less the walls"));
    }
    if !(depth >= 1.0 && depth <= top - MIN_WALL) {
        return Err(refuse("depth", "the pocket is deeper than the base"));
    }
    if !(nw >= 1.0 && nw <= pocket) {
        return Err(refuse("notchwide", "the notch must be 1 mm or more and no wider than the pocket"));
    }
    if !(nh <= top - MIN_WALL) {
        return Err(refuse("notch", "the notch is taller than the base"));
    }
    if !(nh >= lip + 1.0) {
        return Err(refuse("notchlip", "the notch is not taller than the lip, so the shade closes it"));
    }
    let Some(ops) = ops.as_deref_mut() else {
        return Err(refuse("cut", "the base needs the solid library"));
    };
    let mut bld = VBuilder::new();
    let o0 = bld.add(&foot, 0.0);
    let o1 = bld.add(&foot, hb);
    let l0 = bld.add(&lip_ring, hb);
    let l1 = bld.add(&lip_ring, top);
    let c0 = bld.centre(&o0, 0.0);
    bld.fan(c0, &o0, false);
    bld.strip(&o0, &o1);
    bld.strip(&o1, &l0);
    bld.strip(&l0, &l1);
    let c1 = bld.centre(&l1, top);
    bld.fan(c1, &l1, true);
    let puck = bld.out();
    let prism = |ring: &[P2], za: f64, zb: f64| -> Vec<Tri> {
        let mut c = VBuilder::new();
        let lo = c.add(ring, za);
        let hi = c.add(ring, zb);
        c.strip(&lo, &hi);
        let clo = c.centre(&lo, za);
        c.fan(clo, &lo, false);
        let chi = c.centre(&hi, zb);
        c.fan(chi, &hi, true);
        c.out()
    };
    let mut far = 0.0f64;
    for p in &foot {
        far = v8::max(far, v8::hypot2(p[0], p[1]));
    }
    // towards the front (−y)
    let notch = [[-nw / 2.0, -(far + 2.0)], [nw / 2.0, -(far + 2.0)], [nw / 2.0, 0.0], [-nw / 2.0, 0.0]];
    let hole = prism(&circle(pocket / 2.0), top - depth, top + 1.0);
    let slot = prism(&notch, top - nh, top + 1.0);
    let cut_hole = ops.cut(&puck, &hole)?;
    let cut_slot = ops.cut(&cut_hole, &slot)?;
    let parts = vec![puck, hole, slot];
    let base = exact(&parts, &cut_slot);
    // the gap as made: the lip's outline against the inside of the shade over the lip's height
    let mut got = f64::INFINITY;
    for j in 0..n {
        let (Some(a), Some(c)) = (lip_ring.get(j), lip_ring.get((j + 1) % n)) else { continue };
        let mid = [(a[0] + c[0]) / 2.0, (a[1] + c[1]) / 2.0];
        for p in [*a, mid] {
            for q in &levels {
                for k in 0..q.len() {
                    let q0 = q[k];
                    let q1 = q[(k + 1) % q.len()];
                    got = v8::min(got, seg_dist([p[0], p[1], 0.0], [q0[0], q0[1], 0.0], [q1[0], q1[1], 0.0]));
                }
            }
        }
    }
    let (width, depth_, height) = extent(&base);
    if base.len() > MAX_TRIS {
        return Err(refuse("size", "too many triangles"));
    }
    let shade_stats = stats_of(&s.tris, &s, None)?;
    let base_stats = BaseStats {
        width,
        depth: depth_,
        height,
        triangles: base.len(),
        volume: volume_tris(&base) / 1000.0,
        mesh: base.len() > GROUP_MAX_TRIS,
        seat: hb,
        pocket,
        pocket_depth: depth,
        wall: lip_in - pocket / 2.0,
        gap: got,
        notch_w: nw,
        notch_h: nh,
    };
    Ok(NightSolids { shade: NightShade { tris: s.tris, stats: shade_stats }, base: NightBase { tris: base, stats: base_stats } })
}

// ---------------------------------------------------------------- the bulb, for clearance only

/// `bulbShape(b)`: `[[radius, distance from its base] …]` of the plain bulb drawn for clearance (never made).
pub fn bulb_shape(b: &Bulb) -> Res<Vec<P2>> {
    let r = b.dia / 2.0;
    let l = b.length;
    let mut pts: Vec<P2> = Vec::new();
    if !(r > 0.0 && l > 0.0) {
        return Err(refuse("bulb", "the bulb diameter and length must be above zero"));
    }
    const N: usize = 40;
    if l >= b.dia {
        let rn = 0.45 * r;
        let neck = l - r;
        for i in 0..=N {
            let u = i as f64 / N as f64;
            pts.push([rn + (r - rn) * u * u * (3.0 - 2.0 * u), neck * u]);
        }
        for i in 1..=N {
            let a = (core::f64::consts::PI / 2.0) * (i as f64 / N as f64);
            pts.push([r * a.jcos(), neck + r * a.jsin()]);
        }
        if let Some(last) = pts.last_mut() {
            last[0] = 0.0;
        }
        pts.insert(0, [0.0, 0.0]);
    } else {
        for i in 0..=2 * N {
            let a = -core::f64::consts::PI / 2.0 + (core::f64::consts::PI * i as f64) / (2 * N) as f64;
            pts.push([if i == 0 || i == 2 * N { 0.0 } else { r * a.jcos() }, (l / 2.0) * (1.0 + a.jsin())]);
        }
    }
    Ok(pts)
}

/// Signed distance from (radius, distance along the axis from the base) to the bulb: negative inside it. The round end
/// of a bulb at least as long as it is wide is measured as the circle it is; the neck (and a squat bulb) as short
/// straight pieces.
fn bulb_distance(b: &Bulb) -> Res<impl Fn(f64, f64) -> f64> {
    let shape = bulb_shape(b)?;
    let l = b.length;
    let r = b.dia / 2.0;
    let round = l >= b.dia;
    let c = l - r;
    let line: Vec<P2> = if round { shape.iter().copied().filter(|p| p[1] <= c + 1e-12).collect() } else { shape };
    Ok(move |rho: f64, t: f64| -> f64 {
        let mut best = f64::INFINITY;
        let mut r_at = 0.0f64;
        for i in 0..line.len().saturating_sub(1) {
            let (r0, t0) = (line[i][0], line[i][1]);
            let dr = line[i + 1][0] - r0;
            let dt = line[i + 1][1] - t0;
            let l2 = dr * dr + dt * dt;
            let mut u = if l2 > 0.0 { ((rho - r0) * dr + (t - t0) * dt) / l2 } else { 0.0 };
            u = v8::max(0.0, v8::min(1.0, u));
            let x = rho - r0 - u * dr;
            let y = t - t0 - u * dt;
            let d = x * x + y * y;
            if d < best {
                best = d;
            }
            if dt > 0.0 && t >= t0 && t <= t0 + dt {
                r_at = v8::max(r_at, r0 + (dr * (t - t0)) / dt);
            }
        }
        best = best.sqrt();
        if round && t >= c {
            best = v8::min(best, (v8::hypot2(rho, t - c) - r).abs());
            if t <= l {
                r_at = v8::max(0.0, r * r - (t - c) * (t - c)).sqrt();
            }
        }
        if t >= 0.0 && t <= l && rho < r_at { -best } else { best }
    })
}

/// `bulbGap(tris, b)`: the smallest signed distance from the surfaces to the bulb (negative: they overlap).
pub fn bulb_gap(tris: &[Tri], b: &Bulb) -> Res<f64> {
    let dist = bulb_distance(b)?;
    let dir = if b.dir < 0.0 { -1.0 } else { 1.0 };
    let at = |p: P3| -> f64 { dist(v8::hypot2(p[0], p[1]), dir * (p[2] - b.z0)) };
    let mut best = f64::INFINITY;
    for t in tris {
        for p in t {
            let d = at(*p);
            if d < best {
                best = d;
            }
        }
    }
    // the distance changes no faster than the point moves, so a triangle whose centre is far enough cannot hold a smaller one
    let mid = |p: P3, q: P3| -> P3 { [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, (p[2] + q[2]) / 2.0] };
    let mut stack: Vec<Tri> = tris.to_vec();
    while let Some([a, c, e]) = stack.pop() {
        let m = [(a[0] + c[0] + e[0]) / 3.0, (a[1] + c[1] + e[1]) / 3.0, (a[2] + c[2] + e[2]) / 3.0];
        let d2 = |p: P3| (p[0] - m[0]) * (p[0] - m[0]) + (p[1] - m[1]) * (p[1] - m[1]) + (p[2] - m[2]) * (p[2] - m[2]);
        let h = v8::max(v8::max(d2(a), d2(c)), d2(e)).sqrt();
        let d = at(m);
        if d < best {
            best = d;
        }
        if d - h >= best - 0.005 || h < 0.4 {
            continue;
        }
        let ac = mid(a, c);
        let ce = mid(c, e);
        let ea = mid(e, a);
        for p in [ac, ce, ea] {
            let dp = at(p);
            if dp < best {
                best = dp;
            }
        }
        stack.push([a, ac, ea]);
        stack.push([ac, c, ce]);
        stack.push([ea, ce, e]);
        stack.push([ac, ce, ea]);
    }
    Ok(best)
}
