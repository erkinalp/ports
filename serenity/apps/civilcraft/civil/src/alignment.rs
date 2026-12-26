//! alignment.js — horizontal alignments by PIs with circular curves and transitions (spirals).
//!
//! Without a spiral the curve facts follow the usual arc-definition formulas: T = R·tan(Δ/2), L = R·Δ,
//! E = R(sec(Δ/2) − 1), M = R(1 − cos(Δ/2)), chord = 2R·sin(Δ/2). With spirals (Ls, R, θs = Ls / 2R):
//! Xc = Ls(1 − θs²/10 + θs⁴/216 − …), Yc = Ls(θs/3 − θs³/42 + …), the shift p = Yc − R(1 − cos θs) and the
//! offset k = Xc − R·sin θs; the circle's end sits k along the tangent from the spiral's foot.
//!
//! 0.7.1 71.26 (rail transitions): a PI may carry `tr` = one of TRANSITIONS (default 'clothoid'); both ends of
//! the curve use it. Each kind's curvature shape f(u) (κ = f / R) and its integral F(u) (θ = Ls·F / R):
//!   cubic      y = x³ / 6RLs, θ = atan(x² / 2RLs)                 (its true length is longer than its Ls)
//!   bloss      f = 3u² − 2u³, F = u³ − u⁴/2                       (Bloss transition)
//!   helmert    f = 2u² … 1 − 2(1 − u)², F piecewise              (biquadratic / Schramm)
//!   sinehalf   κ = (1 − cos πu) / (2R)                            (the sine half-wave / cosine transition)
//!   sine       κ = (u − sin(2πu) / 2π) / R                        (Klein's sine transition)
//!
//! 0.11 SU.1944: a PI may carry `lsc`, the length of a spiral joining its curve to the NEXT PI's curve
//! (compound or reverse); the pair is one block (`compound_block`) and the spiral takes the place of the
//! tangent between them.

use crate::geo::{P2, p2};
use crate::js::{G, J, JsMath, Obj, hypot, max, min, to_fixed};
use crate::tr;
use serde_json::Value;
use std::f64::consts::PI;

const TAU: f64 = PI * 2.0;
/// `normAng(a)` into (−π, π].
pub fn norm_ang(a: f64) -> f64 {
    let mut a = a % TAU;
    if a <= -PI {
        a += TAU;
    }
    if a > PI {
        a -= TAU;
    }
    a
}

/// A PI `{x, y, r, ls1?, ls2?, ls?, lsc?, tr?, cant?}` (r: radius, 0 / missing = an angle point).
#[derive(Clone, Copy, Debug)]
pub struct Pi {
    pub x: f64,
    pub y: f64,
    /// `Number(r) || 0` is what the builder uses
    pub r: f64,
    /// `pi.ls1` / `pi.ls2`: the as-typed transition lengths at the curve's in / out ends
    pub ls1: f64,
    pub ls2: f64,
    /// `pi.ls`: the legacy transition length (used for either end when ls1 / ls2 is absent)
    pub ls: f64,
    /// `pi.lsc`: the length of the spiral joining this curve to the next one's (compound / reverse)
    pub lsc: f64,
    /// `pi.tr`: one of `TRANSITIONS` (the builder's `trOf`, default `clothoid`)
    pub tr: &'static str,
    /// `pi.cant`: the applied cant in mm (`fin(pi.cant) ? pi.cant : 0`)
    pub cant: f64,
}
impl Default for Pi {
    fn default() -> Pi {
        Pi { x: 0.0, y: 0.0, r: 0.0, ls1: 0.0, ls2: 0.0, ls: 0.0, lsc: 0.0, tr: "clothoid", cant: 0.0 }
    }
}
/// `TRANSITIONS`: the transition kinds alignment.js knows.
pub const TRANSITIONS: [&str; 6] = ["clothoid", "cubic", "bloss", "helmert", "sinehalf", "sine"];
/// `trOf(v)`: a transition kind, or `clothoid` for anything else.
pub fn tr_of_str(v: Option<&str>) -> &'static str {
    match v {
        Some("cubic") => "cubic",
        Some("bloss") => "bloss",
        Some("helmert") => "helmert",
        Some("sinehalf") => "sinehalf",
        Some("sine") => "sine",
        _ => "clothoid",
    }
}
impl J for Pi {
    fn j(&self) -> Value {
        let mut o = Obj::new().set("x", self.x).set("y", self.y).set("r", self.r);
        if self.ls1 > 0.0 {
            o = o.set("ls1", self.ls1);
        }
        if self.ls2 > 0.0 {
            o = o.set("ls2", self.ls2);
        }
        if self.ls > 0.0 {
            o = o.set("ls", self.ls);
        }
        if self.lsc > 0.0 {
            o = o.set("lsc", self.lsc);
        }
        if self.tr != "clothoid" {
            o = o.set("tr", self.tr);
        }
        if self.cant != 0.0 {
            o = o.set("cant", self.cant);
        }
        o.done()
    }
}
/// `finPos(v)`: a positive finite number, else 0.
fn fin_pos(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x > 0.0).unwrap_or(0.0)
}
/// A PI from JSON: `r` as `Number(q.r) || 0` reads it; transition lengths through `finPos`, `tr` through
/// `trOf` and a finite `cant` (else 0).
pub fn read_pi(v: &Value) -> Pi {
    Pi {
        x: crate::js::numf(v.get("x")),
        y: crate::js::numf(v.get("y")),
        r: crate::js::number_or0(v.get("r")),
        ls1: fin_pos(v.get("ls1")),
        ls2: fin_pos(v.get("ls2")),
        ls: fin_pos(v.get("ls")),
        lsc: fin_pos(v.get("lsc")),
        tr: tr_of_str(v.get("tr").and_then(Value::as_str)),
        cant: v.get("cant").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(0.0),
    }
}

// ---- the transition model --------------------------------------------------------------------------------------

/// A clothoid from zero curvature: at distance l along a spiral of length Ls that ends at radius R, the point
/// (x along the starting tangent, y toward the turn) and the turn so far th = l² / (2·R·Ls).
pub fn clothoid(l: f64, r: f64, ls: f64) -> (f64, f64, f64) {
    let th = (l * l) / (2.0 * r * ls);
    let t2 = th * th;
    let (mut x, mut y, mut fx, mut fy) = (0.0f64, 0.0f64, 1.0f64, th);
    for n in 0..24 {
        #[allow(clippy::cast_precision_loss)]
        let dn = n as f64;
        #[allow(clippy::arithmetic_side_effects)]
        {
            x += fx / (4.0 * dn + 1.0);
            y += fy / (4.0 * dn + 3.0);
            fx *= -t2 / ((2.0 * dn + 1.0) * (2.0 * dn + 2.0));
            fy *= -t2 / ((2.0 * dn + 2.0) * (2.0 * dn + 3.0));
        }
    }
    (l * x, l * y, th)
}
const GX: [f64; 8] = [
    -0.960_289_856_497_536_3,
    -0.796_666_477_413_626_7,
    -0.525_532_409_916_329,
    -0.183_434_642_495_649_8,
    0.183_434_642_495_649_8,
    0.525_532_409_916_329,
    0.796_666_477_413_626_7,
    0.960_289_856_497_536_3,
];
const GW: [f64; 8] = [
    0.101_228_536_290_376_3,
    0.222_381_034_453_374_5,
    0.313_706_645_877_887_3,
    0.362_683_783_378_362,
    0.362_683_783_378_362,
    0.313_706_645_877_887_3,
    0.222_381_034_453_374_5,
    0.101_228_536_290_376_3,
];
/// 8-point Gauss–Legendre over `panels` equal panels of [a, b].
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn gauss(f: impl Fn(f64) -> f64, a: f64, b: f64, panels: usize) -> f64 {
    let mut s = 0.0;
    let h = (b - a) / (panels as f64);
    for p in 0..panels {
        let m = a + h * (p as f64 + 0.5);
        for k in 0..8 {
            s += GW[k] * f(m + (h / 2.0) * GX[k]);
        }
    }
    (s * h) / 2.0
}
/// Curvature shape `f(u)` (κ = f / R) of an integrated transition kind.
pub fn transition_shape(kind: &str, u: f64) -> f64 {
    match kind {
        "bloss" => u * u * (3.0 - 2.0 * u),
        "helmert" => {
            if u <= 0.5 {
                2.0 * u * u
            } else {
                1.0 - 2.0 * (1.0 - u) * (1.0 - u)
            }
        }
        "sinehalf" => (1.0 - (PI * u).jcos()) / 2.0,
        "sine" => u - (2.0 * PI * u).jsin() / (2.0 * PI),
        _ => u,
    }
}
/// Its integral `F(u)` (θ = Ls·F / R).
fn shape_f(kind: &str, u: f64) -> f64 {
    match kind {
        "bloss" => u * u * u - (u * u * u * u) / 2.0,
        "helmert" => {
            if u <= 0.5 {
                (2.0 * u * u * u) / 3.0
            } else {
                u - 0.5 + (2.0 / 3.0) * (1.0 - u) * (1.0 - u) * (1.0 - u)
            }
        }
        "sinehalf" => u / 2.0 - (PI * u).jsin() / (2.0 * PI),
        "sine" => (u * u) / 2.0 + ((2.0 * PI * u).jcos() - 1.0) / (4.0 * PI * PI),
        _ => (u * u) / 2.0,
    }
}
/// The cubic parabola's length along the curve from x = 0 to x (y' = x² / 2RLs).
fn cubic_arc(x: f64, r: f64, ls: f64) -> f64 {
    #[allow(clippy::arithmetic_side_effects)]
    gauss(|v| hypot(1.0, (v * v) / (2.0 * r * ls)), 0.0, x, 4)
}
/// The true length of a transition of kind with parameter Ls (the cubic's is longer than its Ls; the rest are Ls).
pub fn transition_length(kind: &str, r: f64, ls: f64) -> f64 {
    if kind == "cubic" && r > 0.0 && ls > 0.0 { cubic_arc(ls, r, ls) } else { ls }
}
/// The cubic parabola's Ls (length along the tangent) whose curve is `len` long.
#[allow(clippy::arithmetic_side_effects)]
pub fn cubic_param_for(r: f64, len: f64) -> f64 {
    let mut l = len;
    for _ in 0..30 {
        let d = cubic_arc(l, r, l) - len;
        if d.abs() < 1e-12 * max(1.0, len) {
            break;
        }
        l -= d / hypot(1.0, l / (2.0 * r));
    }
    l
}
/// A transition of `kind` from zero curvature: at distance l along it (its true length), the point (x along the
/// starting tangent, y toward the turn) and the turn so far th.
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn transition_at(kind: &str, l: f64, r: f64, ls: f64) -> (f64, f64, f64) {
    if kind == "cubic" {
        // the x whose arc length is l (Newton on s(x) − l, ds/dx = √(1 + y'²))
        let mut x = l;
        for _ in 0..30 {
            let d = cubic_arc(x, r, ls) - l;
            if d.abs() < 1e-13 * max(1.0, l) {
                break;
            }
            x -= d / hypot(1.0, (x * x) / (2.0 * r * ls));
        }
        return (x, (x * x * x) / (6.0 * r * ls), ((x * x) / (2.0 * r * ls)).jatan2(1.0));
    }
    if !matches!(kind, "bloss" | "helmert" | "sinehalf" | "sine") {
        return clothoid(l, r, ls);
    }
    let th = |s: f64| (ls * shape_f(kind, min(1.0, max(0.0, s / ls)))) / r;
    if !(l > 0.0) {
        return (0.0, 0.0, 0.0);
    }
    let n = crate::js::usize_of(max(4.0, (16.0 * (l / ls)).ceil())).unwrap_or(4).max(4);
    (gauss(|s| th(s).jcos(), 0.0, l, n), gauss(|s| th(s).jsin(), 0.0, l, n), th(l))
}
/// The spiral's constants for radius R and length Ls: θs, Xc, Yc (the end's offsets), the shift p and the
/// offset k (and `len`, its true length: Ls except for the cubic parabola).
#[derive(Clone, Copy, Debug, Default)]
pub struct SpiralConstants {
    pub th: f64,
    pub xc: f64,
    pub yc: f64,
    pub p: f64,
    pub k: f64,
    pub len: f64,
}
pub fn spiral_constants(r: f64, ls: f64, kind: &str) -> SpiralConstants {
    if !(ls > 0.0) || !(r > 0.0) {
        return SpiralConstants::default();
    }
    let len = transition_length(kind, r, ls);
    let (x, y, th) = transition_at(kind, len, r, ls);
    SpiralConstants { th, xc: x, yc: y, p: y - r * (1.0 - th.jcos()), k: x - r * th.jsin(), len }
}

// ---- the elements ----------------------------------------------------------------------------------------------

/// One curve record of `al.curves` (`buildAlignment`'s `records`): the PI's curve as the rail and cant code reads it.
#[derive(Clone, Copy, Debug)]
pub struct CurveRec {
    pub pi_index: usize,
    pub r: f64,
    pub ccw: bool,
    pub d: f64,
    pub ls1: f64,
    pub ls2: f64,
    pub lp1: f64,
    pub lp2: f64,
    pub theta1: f64,
    pub theta2: f64,
    pub tr: &'static str,
    pub t1: f64,
    pub t2: f64,
    pub es: f64,
    pub lc: f64,
    pub ts: f64,
    pub sc: f64,
    pub cs: f64,
    pub st: f64,
    pub lsc: f64,
    pub compound_with: Option<usize>,
}
impl Default for CurveRec {
    fn default() -> CurveRec {
        CurveRec {
            pi_index: 0,
            r: 0.0,
            ccw: false,
            d: 0.0,
            ls1: 0.0,
            ls2: 0.0,
            lp1: 0.0,
            lp2: 0.0,
            theta1: 0.0,
            theta2: 0.0,
            tr: "clothoid",
            t1: 0.0,
            t2: 0.0,
            es: 0.0,
            lc: 0.0,
            ts: 0.0,
            sc: 0.0,
            cs: 0.0,
            st: 0.0,
            lsc: 0.0,
            compound_with: None,
        }
    }
}
impl J for CurveRec {
    fn j(&self) -> Value {
        let mut o = Obj::new()
            .set("piIndex", self.pi_index)
            .set("r", self.r)
            .set("ccw", self.ccw)
            .set("d", self.d)
            .set("ls1", self.ls1)
            .set("ls2", self.ls2)
            .set("lp1", self.lp1)
            .set("lp2", self.lp2)
            .set("theta1", self.theta1)
            .set("theta2", self.theta2)
            .set("tr", self.tr)
            .set("T1", self.t1)
            .set("T2", self.t2)
            .set("Es", self.es)
            .set("Lc", self.lc)
            .set("ts", self.ts)
            .set("sc", self.sc)
            .set("cs", self.cs)
            .set("st", self.st);
        if self.lsc > 0.0 {
            o = o.set("lsc", self.lsc);
        }
        if let Some(c) = self.compound_with {
            o = o.set("compoundWith", c);
        }
        o.done()
    }
}

/// A transition element: 'in' (tangent → curve), 'out' (curve → tangent) or 'cs' (between two curves).
#[derive(Clone, Debug)]
pub struct Spiral {
    pub io: &'static str,
    pub ccw: bool,
    pub r: f64,
    pub r1: f64,
    pub r2: f64,
    pub k1: f64,
    pub k2: f64,
    pub ls: f64,
    pub lp: f64,
    pub tr: &'static str,
    pub len: f64,
    pub sta: f64,
    pub pi_index: usize,
    pub theta: f64,
    pub delta: f64,
    pub xc: f64,
    pub yc: f64,
    pub p: f64,
    pub k: f64,
    pub p0: P2,
    pub p1: P2,
    pub dir0: f64,
    pub dir1: f64,
    pub dir_in: f64,
    pub tan_long: f64,
    pub tan_short: f64,
    pub pi: P2,
}
/// One element: a tangent line, a circular arc or a transition (spiral).
#[derive(Clone, Debug)]
pub enum Element {
    Line { p0: P2, p1: P2, dir: f64, sta: f64, len: f64 },
    Arc(Arc),
    Spiral(Spiral),
}
#[derive(Clone, Debug)]
pub struct Arc {
    pub p0: P2,
    pub p1: P2,
    pub c: P2,
    pub r: f64,
    pub ccw: bool,
    pub delta: f64,
    pub a0: f64,
    pub sta: f64,
    pub len: f64,
    pub pi: P2,
    pub pi_index: usize,
    pub t: f64,
    pub e: f64,
    pub m: f64,
    pub chord: f64,
    pub dir_in: f64,
    pub dir_out: f64,
    /// the adjacent transition lengths of an arc between spirals (`spIn` / `spOut`; absent on a plain arc)
    pub sp_in: Option<f64>,
    pub sp_out: Option<f64>,
}
impl Element {
    pub fn sta(&self) -> f64 {
        match self {
            Element::Line { sta, .. } => *sta,
            Element::Arc(a) => a.sta,
            Element::Spiral(s) => s.sta,
        }
    }
    pub fn len(&self) -> f64 {
        match self {
            Element::Line { len, .. } => *len,
            Element::Arc(a) => a.len,
            Element::Spiral(s) => s.len,
        }
    }
    pub fn p0(&self) -> P2 {
        match self {
            Element::Line { p0, .. } => *p0,
            Element::Arc(a) => a.p0,
            Element::Spiral(s) => s.p0,
        }
    }
    pub fn p1(&self) -> P2 {
        match self {
            Element::Line { p1, .. } => *p1,
            Element::Arc(a) => a.p1,
            Element::Spiral(s) => s.p1,
        }
    }
    pub fn is_arc(&self) -> bool {
        matches!(self, Element::Arc(_))
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Element::Line { .. } => "line",
            Element::Arc(_) => "arc",
            Element::Spiral(_) => "spiral",
        }
    }
    pub fn ccw(&self) -> bool {
        match self {
            Element::Arc(a) => a.ccw,
            Element::Spiral(s) => s.ccw,
            Element::Line { .. } => false,
        }
    }
    pub fn r(&self) -> Option<f64> {
        match self {
            Element::Arc(a) => Some(a.r),
            Element::Spiral(s) => Some(s.r),
            Element::Line { .. } => None,
        }
    }
    pub fn spiral(&self) -> Option<&Spiral> {
        if let Element::Spiral(s) = self { Some(s) } else { None }
    }
}
impl J for Element {
    fn j(&self) -> Value {
        match self {
            Element::Line { p0, p1, dir, sta, len } => {
                crate::jo! { "type" => "line", "p0" => *p0, "p1" => *p1, "dir" => *dir, "sta" => *sta, "len" => *len }
            }
            Element::Arc(a) => {
                let mut o = Obj::new()
                    .set("type", "arc")
                    .set("p0", a.p0)
                    .set("p1", a.p1)
                    .set("c", a.c)
                    .set("r", a.r)
                    .set("ccw", a.ccw)
                    .set("delta", a.delta)
                    .set("a0", a.a0)
                    .set("sta", a.sta)
                    .set("len", a.len)
                    .set("pi", a.pi)
                    .set("piIndex", a.pi_index)
                    .set("T", a.t)
                    .set("E", a.e)
                    .set("M", a.m)
                    .set("chord", a.chord)
                    .set("dirIn", a.dir_in)
                    .set("dirOut", a.dir_out);
                if let Some(v) = a.sp_in {
                    o = o.set("spIn", v);
                }
                if let Some(v) = a.sp_out {
                    o = o.set("spOut", v);
                }
                o.done()
            }
            Element::Spiral(s) => {
                let mut o = Obj::new().set("type", "spiral").set("io", s.io).set("ccw", s.ccw).set("r", s.r);
                if s.io == "cs" {
                    o = o.set("r1", s.r1).set("r2", s.r2).set("k1", s.k1).set("k2", s.k2);
                }
                o = o.set("Ls", s.ls).set("Lp", s.lp).set("tr", s.tr).set("len", s.len).set("sta", s.sta).set("piIndex", s.pi_index);
                if s.io != "cs" {
                    o = o.set("theta", s.theta).set("delta", s.delta).set("Xc", s.xc).set("Yc", s.yc).set("p", s.p).set("k", s.k);
                } else {
                    o = o.set("delta", s.delta).set("theta", s.theta);
                }
                o = o.set("p0", s.p0).set("p1", s.p1).set("dir0", s.dir0).set("dir1", s.dir1).set("dirIn", s.dir_in);
                if s.io != "cs" {
                    o = o.set("tanLong", s.tan_long).set("tanShort", s.tan_short).set("pi", s.pi);
                }
                o.done()
            }
        }
    }
}

/// A point on the alignment with its forward direction.
#[derive(Clone, Copy, Debug)]
pub struct At {
    pub x: f64,
    pub y: f64,
    pub dir: f64,
}
impl J for At {
    fn j(&self) -> Value {
        crate::jo! { "x" => self.x, "y" => self.y, "dir" => self.dir }
    }
}
/// `stationOffset(x, y)`.
#[derive(Clone, Copy, Debug)]
pub struct StaOff {
    pub sta: f64,
    pub off: f64,
    pub x: f64,
    pub y: f64,
    pub outside: bool,
    pub dist: f64,
}
impl J for StaOff {
    fn j(&self) -> Value {
        crate::jo! { "sta" => self.sta, "off" => self.off, "x" => self.x, "y" => self.y, "outside" => self.outside, "dist" => self.dist }
    }
}

/// An alignment.
#[derive(Clone, Debug)]
pub struct Alignment {
    pub elements: Vec<Element>,
    pub start: f64,
    pub errors: Vec<String>,
    pub pis: Vec<Pi>,
    /// `al.curves`: the curve records in alignment order
    pub records: Vec<CurveRec>,
    pub length: f64,
    pub end: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Curve {
    r: f64,
    d: f64,
    t: f64,
    t1: f64,
    t2: f64,
    a1: f64,
    a2: f64,
    ls1: f64,
    ls2: f64,
    lp1: f64,
    lp2: f64,
    s1: SpiralConstants,
    s2: SpiralConstants,
    cx: f64,
    cy: f64,
    es: Option<f64>,
    tr: &'static str,
    has_spiral: bool,
}

/// `spiralElement(io, {p0, dir0, p1, dir1, r, Ls, ccw, sta, piIndex, tr})`.
#[allow(clippy::too_many_arguments, clippy::arithmetic_side_effects)]
fn spiral_element(
    io: &'static str,
    p0: P2,
    dir0: f64,
    p1: P2,
    dir1: f64,
    r: f64,
    ls: f64,
    ccw: bool,
    sta: f64,
    pi_index: usize,
    tr: &'static str,
) -> Spiral {
    let sg = if ccw { 1.0 } else { -1.0 };
    let k = spiral_constants(r, ls, tr);
    let mut e = Spiral {
        io,
        ccw,
        r,
        r1: 0.0,
        r2: 0.0,
        k1: 0.0,
        k2: 0.0,
        ls,
        lp: ls,
        tr,
        len: k.len,
        sta,
        pi_index,
        theta: k.th,
        delta: k.th,
        xc: k.xc,
        yc: k.yc,
        p: k.p,
        k: k.k,
        p0,
        p1,
        dir0,
        dir1,
        dir_in: 0.0,
        tan_long: 0.0,
        tan_short: 0.0,
        pi: P2 { x: 0.0, y: 0.0 },
    };
    if io == "in" {
        e.p0 = p0;
        e.dir0 = dir0;
        e.dir_in = dir0;
        e.dir1 = dir0 + sg * k.th;
    } else {
        e.p1 = p1;
        e.dir1 = dir1;
        e.dir0 = dir1 - sg * k.th;
        e.dir_in = e.dir0;
    }
    if io == "in" {
        let q = spiral_at(&e, e.len);
        e.p1 = P2 { x: q.x, y: q.y };
    } else {
        let q = spiral_at(&e, 0.0);
        e.p0 = P2 { x: q.x, y: q.y };
    }
    // the spiral's own PI: where its two end tangents meet (tanLong from the tangent point, tanShort to the curve end)
    let tl = k.xc - k.yc / k.th.jtan();
    let ts = k.yc / k.th.jsin();
    e.tan_long = tl;
    e.tan_short = ts;
    e.pi = if io == "in" {
        p2(e.p0.x + e.dir0.jcos() * tl, e.p0.y + e.dir0.jsin() * tl)
    } else {
        p2(e.p1.x - e.dir1.jcos() * tl, e.p1.y - e.dir1.jsin() * tl)
    };
    e
}

/// A spiral whose curvature runs linearly from k1 to k2 over length L, starting at p with heading h.
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn linear_curvature_at(p: P2, h: f64, k1: f64, k2: f64, l: f64, s: f64) -> At {
    let th = |u: f64| h + k1 * u + ((k2 - k1) * u * u) / (2.0 * l);
    let panels = crate::js::usize_of(max(8.0, ((th(s) - h).abs() * 8.0 + 1.0).ceil())).unwrap_or(8);
    At { x: p.x + gauss(|u| th(u).jcos(), 0.0, s, panels), y: p.y + gauss(|u| th(u).jsin(), 0.0, s, panels), dir: th(s) }
}

/// The spiral-out of a curve forward from its start (curvature sg/r at heading h, to 0 over Ls of kind tr):
/// point and heading at its end.
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]
fn out_end(p: P2, h: f64, r: f64, ls: f64, sg: f64, tr: &str) -> (P2, f64, f64, f64) {
    let k = spiral_constants(r, ls, tr);
    let th = |s: f64| h + sg * (k.th - transition_at(tr, max(0.0, k.len - s), r, ls).2);
    let panels = crate::js::usize_of(max(8.0, (k.th * 8.0 + 1.0).ceil())).unwrap_or(8);
    (p2(p.x + gauss(|u| th(u).jcos(), 0.0, k.len, panels), p.y + gauss(|u| th(u).jsin(), 0.0, k.len, panels)), h + sg * k.th, k.len, k.th)
}

/// `spiralAt(e, s)`: the point and forward direction on a spiral element at distance s from its start.
#[allow(clippy::arithmetic_side_effects)]
pub fn spiral_at(e: &Spiral, s: f64) -> At {
    let sg = if e.ccw { 1.0 } else { -1.0 };
    if e.io == "cs" {
        return linear_curvature_at(e.p0, e.dir0, e.k1, e.k2, e.len, s);
    }
    if e.io == "in" {
        let (cx, cy, cth) = transition_at(e.tr, s, e.r, e.lp);
        let co = e.dir0.jcos();
        let si = e.dir0.jsin();
        return At { x: e.p0.x + cx * co - sg * cy * si, y: e.p0.y + cx * si + sg * cy * co, dir: e.dir0 + sg * cth };
    }
    // 'out': walked backwards from its end it is an 'in' spiral turning the other way
    let l = max(0.0, e.len - s);
    let (cx, cy, cth) = transition_at(e.tr, l, e.r, e.lp);
    let db = e.dir1 + PI;
    let co = db.jcos();
    let si = db.jsin();
    At { x: e.p1.x + cx * co + sg * cy * si, y: e.p1.y + cx * si - sg * cy * co, dir: e.dir1 - sg * cth }
}

/// An arc element of the compound block (`arcEl`).
#[allow(clippy::too_many_arguments, clippy::arithmetic_side_effects)]
fn arc_el(p: P2, h: f64, r: f64, sg: f64, m: f64, sta: f64, pi_index: usize) -> Arc {
    let ccw = sg > 0.0;
    let (nx, ny) = if ccw { (-h.jsin(), h.jcos()) } else { (h.jsin(), -h.jcos()) };
    let ctr = p2(p.x + nx * r, p.y + ny * r);
    let a0 = (p.y - ctr.y).jatan2(p.x - ctr.x);
    let a1 = a0 + sg * m;
    let p1 = p2(ctr.x + a1.jcos() * r, ctr.y + a1.jsin() * r);
    let dir_out = h + sg * m;
    let tc = r * (m / 2.0).jtan();
    Arc {
        p0: p,
        p1,
        c: ctr,
        r,
        ccw,
        delta: m,
        a0,
        sta,
        len: r * m,
        pi: p2(p.x + h.jcos() * tc, p.y + h.jsin() * tc),
        pi_index,
        t: tc,
        e: r * (1.0 / (m / 2.0).jcos() - 1.0),
        m: r * (1.0 - (m / 2.0).jcos()),
        chord: 2.0 * r * (m / 2.0).jsin(),
        dir_in: h,
        dir_out,
        sp_in: None,
        sp_out: None,
    }
}

struct CompRun {
    els: Vec<Element>,
    end: P2,
    h: f64,
    s: f64,
    arc1: Arc,
    cs: Spiral,
    arc2: Arc,
    out: Option<(P2, f64, f64)>,
}
struct CompBlock {
    elements: Vec<Element>,
    records: Vec<CurveRec>,
    end: P2,
    sta: f64,
}

/// Curve 1 (PI i), the spiral of length lsc, curve 2 (PI i+1) as one run between the tangent lines before
/// PI i and after PI i+1.
#[allow(clippy::too_many_arguments, clippy::arithmetic_side_effects, clippy::similar_names)]
fn compound_block(
    start: P2,
    a1: f64,
    c1: &Curve,
    c2: &Curve,
    q2: P2,
    lsc: f64,
    tr: &'static str,
    tr2: &'static str,
    sta: f64,
    i: usize,
) -> Result<CompBlock, String> {
    let sg1 = if c1.d > 0.0 { 1.0 } else { -1.0 };
    let sg2 = if c2.d > 0.0 { 1.0 } else { -1.0 };
    let (r1, r2) = (c1.r, c2.r);
    let (k1, k2) = (sg1 / r1, sg2 / r2);
    let d = c1.d + c2.d;
    let a3 = a1 + d;
    let th_c = ((k1 + k2) / 2.0) * lsc;
    let s1 = if c1.ls1 > 0.0 { spiral_constants(r1, c1.ls1, tr) } else { SpiralConstants::default() };
    let s2 = if c2.ls2 > 0.0 { spiral_constants(r2, c2.ls2, tr2) } else { SpiralConstants::default() };
    let u3 = P2 { x: a3.jcos(), y: a3.jsin() };
    let run = |m1: f64, build: bool| -> Option<CompRun> {
        let mut els: Vec<Element> = Vec::new();
        let (mut p, mut h, mut s) = (start, a1, sta);
        let mut push = |els: &mut Vec<Element>, e: Element, len: f64, p1: P2, h1: f64, p: &mut P2, h: &mut f64, s: &mut f64| {
            if build {
                els.push(e);
            }
            *p = p1;
            *h = h1;
            *s += len;
        };
        if c1.ls1 > 0.0 {
            let sp = spiral_element("in", p, h, p2(0.0, 0.0), 0.0, r1, c1.ls1, sg1 > 0.0, s, i, tr);
            let (p1, d1, l) = (sp.p1, sp.dir1, sp.len);
            push(&mut els, Element::Spiral(sp), l, p1, d1, &mut p, &mut h, &mut s);
        }
        let m2 = sg2 * (d - sg1 * (s1.th + m1) - th_c - sg2 * s2.th);
        if !(m1 >= -1e-12) || !(m2 >= -1e-12) {
            return None;
        }
        let a = arc_el(p, h, r1, sg1, max(0.0, m1), s, i);
        let (p1, d1, l) = (a.p1, a.dir_out, a.len);
        let arc1 = a.clone();
        push(&mut els, Element::Arc(a), l, p1, d1, &mut p, &mut h, &mut s);
        let mut cs = Spiral {
            io: "cs",
            ccw: sg1 > 0.0,
            r: r1,
            r1,
            r2,
            k1,
            k2,
            ls: lsc,
            lp: lsc,
            tr: "clothoid",
            len: lsc,
            sta: s,
            pi_index: i,
            theta: th_c.abs(),
            delta: th_c.abs(),
            xc: 0.0,
            yc: 0.0,
            p: 0.0,
            k: 0.0,
            p0: p,
            p1: p,
            dir0: h,
            dir1: h,
            dir_in: h,
            tan_long: 0.0,
            tan_short: 0.0,
            pi: p,
        };
        let e1 = linear_curvature_at(p, h, k1, k2, lsc, lsc);
        cs.p1 = p2(e1.x, e1.y);
        cs.dir1 = e1.dir;
        let (cs_p1, cs_d1) = (cs.p1, cs.dir1);
        push(&mut els, Element::Spiral(cs.clone()), lsc, cs_p1, cs_d1, &mut p, &mut h, &mut s);
        let b = arc_el(p, h, r2, sg2, max(0.0, m2), s, i + 1);
        let (p1, d1, l) = (b.p1, b.dir_out, b.len);
        let arc2 = b.clone();
        push(&mut els, Element::Arc(b), l, p1, d1, &mut p, &mut h, &mut s);
        let mut out = None;
        if c2.ls2 > 0.0 {
            let q = out_end(p, h, r2, c2.ls2, sg2, tr2);
            out = Some((p, h, q.2));
            p = q.0;
            h = q.1;
            s += q.2;
        }
        Some(CompRun { els, end: p, h, s, arc1, cs, arc2, out })
    };
    let f = |m1: f64| -> f64 {
        match run(m1, false) {
            Some(q) => (q.end.x - q2.x) * u3.y - (q.end.y - q2.y) * u3.x,
            None => f64::NAN,
        }
    };
    let same = sg1 == sg2;
    let lo = if same { 0.0 } else { max(0.0, s2.th - s1.th - sg2 * (d - th_c)) };
    let hi = if same { sg1 * (d - th_c) - s1.th - s2.th } else { lo + PI };
    let guess = max(0.0, c1.d.abs() - s1.th);
    const N: usize = 2000;
    let mut best: Option<(f64, f64, f64)> = None;
    let mut prev: Option<(f64, f64)> = None;
    let sgn = |x: f64| -> f64 {
        if x > 0.0 {
            1.0
        } else if x < 0.0 {
            -1.0
        } else {
            0.0
        }
    };
    for k in 0..=N {
        #[allow(clippy::cast_precision_loss)]
        let m = lo + ((hi - lo) * (k as f64)) / (N as f64);
        let v = f(m);
        if v.is_finite() {
            if let Some((pm, pv)) = prev
                && sgn(pv) != sgn(v)
            {
                let root = (pm, m, pv);
                let closer = match best {
                    None => true,
                    Some((a, b, _)) => (((root.0 + root.1) / 2.0) - guess).abs() < (((a + b) / 2.0) - guess).abs(),
                };
                if closer {
                    best = Some(root);
                }
            }
            prev = Some((m, v));
        } else {
            prev = None;
        }
    }
    let Some((mut a, mut b, mut va)) = best else {
        return Err(tr!("al.err.comp.none", a = i + 1, b = i + 2));
    };
    for _ in 0..80 {
        let m = (a + b) / 2.0;
        let v = f(m);
        if sgn(v) == sgn(va) {
            a = m;
            va = v;
        } else {
            b = m;
        }
    }
    let Some(q) = run((a + b) / 2.0, true) else {
        return Err(tr!("al.err.comp.none", a = i + 1, b = i + 2));
    };
    let mut els = q.els;
    let th1 = if c1.ls1 > 0.0 { s1.th } else { 0.0 };
    let rec1 = CurveRec {
        pi_index: i,
        r: r1,
        ccw: sg1 > 0.0,
        d: c1.d,
        ls1: c1.ls1,
        ls2: 0.0,
        lp1: c1.ls1,
        lp2: 0.0,
        theta1: th1,
        theta2: 0.0,
        tr,
        t1: c1.t1,
        t2: c1.t2,
        es: 0.0,
        lc: q.arc1.len,
        ts: sta,
        sc: q.arc1.sta,
        cs: q.arc1.sta + q.arc1.len,
        st: q.arc1.sta + q.arc1.len,
        lsc,
        compound_with: None,
    };
    let rec2 = CurveRec {
        pi_index: i + 1,
        r: r2,
        ccw: sg2 > 0.0,
        d: c2.d,
        ls1: 0.0,
        ls2: c2.ls2,
        lp1: 0.0,
        lp2: c2.ls2,
        theta1: 0.0,
        theta2: if c2.ls2 > 0.0 { s2.th } else { 0.0 },
        tr: tr2,
        t1: c2.t1,
        t2: c2.t2,
        es: 0.0,
        lc: q.arc2.len,
        ts: q.arc2.sta,
        sc: q.arc2.sta,
        cs: q.arc2.sta + q.arc2.len,
        st: q.s,
        lsc,
        compound_with: Some(i),
    };
    if q.out.is_some() {
        let so = spiral_element("out", p2(0.0, 0.0), 0.0, q.end, a3, r2, c2.ls2, sg2 > 0.0, q.arc2.sta + q.arc2.len, i + 1, tr2);
        els.push(Element::Spiral(so));
    }
    Ok(CompBlock { elements: els, records: vec![rec1, rec2], end: q.end, sta: q.s })
}

/// `buildAlignment({ pis, start })`.
#[allow(clippy::arithmetic_side_effects, clippy::too_many_lines, clippy::similar_names)]
pub fn build_alignment(pis: &[Pi], start: f64) -> Alignment {
    let mut errors = Vec::new();
    let mut elements = Vec::new();
    let mut records: Vec<CurveRec> = Vec::new();
    let p: Vec<Pi> = pis.iter().filter(|p| p.x.is_finite() && p.y.is_finite()).copied().collect();
    // drop repeated PIs
    let q: Vec<Pi> = p
        .iter()
        .enumerate()
        .filter(|(i, pp)| *i == 0 || p.get(i.wrapping_sub(1)).is_some_and(|b| hypot(pp.x - b.x, pp.y - b.y) > 1e-9))
        .map(|(_, pp)| *pp)
        .collect();
    if q.len() < 2 {
        return Alignment::new(Vec::new(), start, vec![tr!("al.err.two")], Vec::new());
    }
    let n = q.len();
    // 0.11 SU.1944: a PI may carry `lsc`, the length of a spiral joining its curve to the NEXT PI's curve
    let mut comp_next = vec![false; n];
    for i in 1..n.saturating_sub(2) {
        comp_next[i] = q.g(i).lsc > 0.0 && q.g(i).r > 0.0 && q.g(i + 1).r > 0.0;
    }
    let mut curves: Vec<Option<Curve>> = vec![None; n];
    for i in 1..n.saturating_sub(1) {
        let (a, b, c) = (q.g(i - 1), q.g(i), q.g(i + 1));
        let rv = b.r;
        let r = if rv != 0.0 && !rv.is_nan() { rv } else { 0.0 };
        let a1 = (b.y - a.y).jatan2(b.x - a.x);
        let a2 = (c.y - b.y).jatan2(c.x - b.x);
        let d = norm_ang(a2 - a1);
        if r <= 0.0 || d.abs() < 1e-9 {
            curves.s(i, Some(Curve { r: 0.0, d, t: 0.0, t1: 0.0, t2: 0.0, a1, a2, tr: "clothoid", ..Default::default() }));
            continue;
        }
        if (d.abs() - PI).abs() < 1e-6 {
            errors.push(tr!("al.err.back", pi = i + 1));
            curves.s(i, Some(Curve { r: 0.0, d, t: 0.0, t1: 0.0, t2: 0.0, a1, a2, tr: "clothoid", ..Default::default() }));
            continue;
        }
        let ls1 = if comp_next.get(i.wrapping_sub(1)).copied().unwrap_or(false) {
            0.0
        } else if b.ls1 > 0.0 {
            b.ls1
        } else {
            b.ls
        };
        let ls2 = if comp_next[i] {
            0.0
        } else if b.ls2 > 0.0 {
            b.ls2
        } else {
            b.ls
        };
        if !(ls1 > 0.0) && !(ls2 > 0.0) {
            let t = r * (d.abs() / 2.0).jtan();
            curves.s(i, Some(Curve { r, d, t, t1: t, t2: t, a1, a2, ls1: 0.0, ls2: 0.0, tr: "clothoid", ..Default::default() }));
            continue;
        }
        // 0.7 D7.35: spirals. The circle's centre sits (r + p) from each tangent, on the inside; the spiral's
        // end is k along the tangent from the foot.
        let tr = tr_of_str(Some(b.tr));
        let s1 = spiral_constants(r, ls1, tr);
        let s2 = spiral_constants(r, ls2, tr);
        if s1.th + s2.th > d.abs() + 1e-12 {
            errors.push(tr!("al.err.spiral", pi = i + 1, ls = to_fixed(ls1 + ls2, 2)));
            curves.s(i, Some(Curve { r: 0.0, d, t: 0.0, t1: 0.0, t2: 0.0, a1, a2, tr, ..Default::default() }));
            continue;
        }
        let sg = if d > 0.0 { 1.0 } else { -1.0 };
        let u1 = P2 { x: a1.jcos(), y: a1.jsin() };
        let u2 = P2 { x: a2.jcos(), y: a2.jsin() };
        let n1 = P2 { x: -sg * u1.y, y: sg * u1.x };
        let n2 = P2 { x: -sg * u2.y, y: sg * u2.x };
        let det = n1.x * n2.y - n1.y * n2.x;
        let (b1, b2) = (r + s1.p, r + s2.p);
        let cx = (b1 * n2.y - n1.y * b2) / det;
        let cy = (n1.x * b2 - b1 * n2.x) / det; // the centre, relative to the PI
        let t1 = s1.k - (u1.x * cx + u1.y * cy);
        let t2 = u2.x * cx + u2.y * cy + s2.k;
        curves.s(
            i,
            Some(Curve {
                r,
                d,
                t: max(t1, t2),
                t1,
                t2,
                a1,
                a2,
                ls1,
                ls2,
                lp1: ls1,
                lp2: ls2,
                s1,
                s2,
                cx,
                cy,
                es: Some(hypot(cx, cy) - r),
                tr,
                has_spiral: true,
            }),
        );
    }
    // tangents must fit
    for i in 0..n - 1 {
        let (a, b) = (q.g(i), q.g(i + 1));
        let l = hypot(b.x - a.x, b.y - a.y);
        let c2 = |c: Option<Curve>| c.map_or(0.0, |c| if c.t2 != 0.0 && !c.t2.is_nan() { c.t2 } else { 0.0 });
        let c1 = |c: Option<Curve>| c.map_or(0.0, |c| if c.t1 != 0.0 && !c.t1.is_nan() { c.t1 } else { 0.0 });
        let need = c2(curves.g(i)) + c1(curves.g(i + 1));
        if comp_next.get(i).copied().unwrap_or(false) {
            if !(curves.g(i).is_some_and(|c| c.r > 0.0) && curves.g(i + 1).is_some_and(|c| c.r > 0.0)) {
                errors.push(tr!("al.err.comp.pair", a = i + 1, b = i + 2));
            }
            continue; // the spiral takes the tangent's place
        }
        if need > l + 1e-9 {
            errors.push(tr!("al.err.overlap", a = i + 1, b = i + 2, need = to_fixed(need, 2), dist = to_fixed(l, 2)));
        }
    }
    if !errors.is_empty() {
        return Alignment::new(Vec::new(), start, errors, q);
    }

    let mut sta = start;
    let mut cur = p2(q.g(0).x, q.g(0).y);
    let mut after_comp = false;
    let mut i = 1usize;
    while i < n {
        let c = if i < n - 1 { curves.g(i) } else { None };
        let (pa, pb) = (q.g(i - 1), q.g(i));
        let dir = (pb.y - pa.y).jatan2(pb.x - pa.x);
        let ux = dir.jcos();
        let uy = dir.jsin();
        let t = c.map_or(0.0, |c| if c.t1 != 0.0 && !c.t1.is_nan() { c.t1 } else { 0.0 });
        let end = p2(pb.x - ux * t, pb.y - uy * t); // PC / TS (or the PI / last point)
        if after_comp && (end.x - cur.x) * ux + (end.y - cur.y) * uy < -1e-6 {
            errors.push(tr!("al.err.comp.fit", a = i, b = i + 1));
            break;
        }
        after_comp = false;
        let len = hypot(end.x - cur.x, end.y - cur.y);
        if len > 1e-9 {
            elements.push(Element::Line { p0: cur, p1: end, dir, sta, len });
            sta += len;
        }
        if comp_next.get(i).copied().unwrap_or(false)
            && let (Some(c1), Some(c2)) = (c, curves.g(i + 1))
        {
            // 0.11 SU.1944: this curve, the spiral between, and the next curve, as one block
            let block = match compound_block(
                end,
                dir,
                &c1,
                &c2,
                p2(q.g(i + 1).x, q.g(i + 1).y),
                q.g(i).lsc,
                tr_of_str(Some(q.g(i).tr)),
                tr_of_str(Some(q.g(i + 1).tr)),
                sta,
                i,
            ) {
                Ok(b) => b,
                Err(e) => {
                    errors.push(e);
                    break;
                }
            };
            elements.extend(block.elements);
            records.extend(block.records);
            sta = block.sta;
            cur = block.end;
            i += 2;
            after_comp = true;
            continue;
        }
        match c {
            Some(c) if c.r > 0.0 && !c.has_spiral => {
                let ccw = c.d > 0.0;
                let r = c.r;
                let delta = c.d.abs();
                let nx = if ccw { -uy } else { uy };
                let ny = if ccw { ux } else { -ux }; // toward the centre
                let ctr = p2(end.x + nx * r, end.y + ny * r);
                let dir2 = c.a2;
                let pt = p2(pb.x + dir2.jcos() * t, pb.y + dir2.jsin() * t);
                let a0 = (end.y - ctr.y).jatan2(end.x - ctr.x);
                let l = r * delta;
                elements.push(Element::Arc(Arc {
                    p0: end,
                    p1: pt,
                    c: ctr,
                    r,
                    ccw,
                    delta,
                    a0,
                    sta,
                    len: l,
                    pi: p2(pb.x, pb.y),
                    pi_index: i,
                    t,
                    e: r * (1.0 / (delta / 2.0).jcos() - 1.0),
                    m: r * (1.0 - (delta / 2.0).jcos()),
                    chord: 2.0 * r * (delta / 2.0).jsin(),
                    dir_in: dir,
                    dir_out: dir2,
                    sp_in: None,
                    sp_out: None,
                }));
                records.push(CurveRec {
                    pi_index: i,
                    r,
                    ccw,
                    d: c.d,
                    ls1: 0.0,
                    ls2: 0.0,
                    tr: "clothoid",
                    t1: t,
                    t2: t,
                    es: r * (1.0 / (delta / 2.0).jcos() - 1.0),
                    lc: l,
                    ts: sta,
                    sc: sta,
                    cs: sta + l,
                    st: sta + l,
                    ..Default::default()
                });
                sta += l;
                cur = pt;
            }
            Some(c) if c.r > 0.0 => {
                // 0.7 D7.35: tangent - spiral - curve - spiral - tangent
                let ccw = c.d > 0.0;
                let sg = if ccw { 1.0 } else { -1.0 };
                let r = c.r;
                let ts = sta;
                let st = p2(pb.x + c.a2.jcos() * c.t2, pb.y + c.a2.jsin() * c.t2);
                let mut rec = CurveRec {
                    pi_index: i,
                    r,
                    ccw,
                    d: c.d,
                    ls1: c.s1.len,
                    ls2: c.s2.len,
                    lp1: c.ls1,
                    lp2: c.ls2,
                    theta1: c.s1.th,
                    theta2: c.s2.th,
                    tr: c.tr,
                    t1: c.t1,
                    t2: c.t2,
                    es: hypot(c.cx, c.cy) - r,
                    lc: 0.0,
                    ts: sta,
                    sc: sta,
                    cs: sta,
                    st: sta,
                    ..Default::default()
                };
                let mut p = end;
                let mut dir_now = dir;
                if c.ls1 > 0.0 {
                    let sp = spiral_element("in", end, dir, p2(0.0, 0.0), 0.0, r, c.ls1, ccw, sta, i, c.tr);
                    let (sp_len, sp_p1, sp_dir1) = (sp.len, sp.p1, sp.dir1);
                    elements.push(Element::Spiral(sp));
                    sta += sp_len;
                    p = sp_p1;
                    dir_now = sp_dir1;
                }
                let delta = c.d.abs() - c.s1.th - c.s2.th;
                rec.sc = sta;
                if delta > 1e-12 {
                    let (nx, ny) = if ccw { (-dir_now.jsin(), dir_now.jcos()) } else { (dir_now.jsin(), -dir_now.jcos()) };
                    let ctr = p2(p.x + nx * r, p.y + ny * r);
                    let a0 = (p.y - ctr.y).jatan2(p.x - ctr.x);
                    let l = r * delta;
                    let a1 = a0 + sg * delta;
                    let pe = p2(ctr.x + a1.jcos() * r, ctr.y + a1.jsin() * r);
                    let dir_out = dir_now + sg * delta;
                    let tc = r * (delta / 2.0).jtan();
                    elements.push(Element::Arc(Arc {
                        p0: p,
                        p1: pe,
                        c: ctr,
                        r,
                        ccw,
                        delta,
                        a0,
                        sta,
                        len: l,
                        pi: p2(p.x + dir_now.jcos() * tc, p.y + dir_now.jsin() * tc),
                        pi_index: i,
                        t: tc,
                        e: r * (1.0 / (delta / 2.0).jcos() - 1.0),
                        m: r * (1.0 - (delta / 2.0).jcos()),
                        chord: 2.0 * r * (delta / 2.0).jsin(),
                        dir_in: dir_now,
                        dir_out,
                        sp_in: Some(c.ls1),
                        sp_out: Some(c.ls2),
                    }));
                    sta += l;
                }
                rec.lc = max(0.0, delta) * r;
                rec.cs = sta;
                if c.ls2 > 0.0 {
                    let so = spiral_element("out", p2(0.0, 0.0), 0.0, st, c.a2, r, c.ls2, ccw, sta, i, c.tr);
                    let so_len = so.len;
                    elements.push(Element::Spiral(so));
                    sta += so_len;
                }
                rec.st = sta;
                records.push(rec);
                cur = st;
            }
            _ => cur = p2(pb.x, pb.y),
        }
        i += 1;
    }
    if !errors.is_empty() {
        return Alignment::new(Vec::new(), start, errors, q);
    }
    let mut al = Alignment::new(elements, start, Vec::new(), q);
    al.records = records;
    al
}

impl Alignment {
    pub fn new(elements: Vec<Element>, start: f64, errors: Vec<String>, pis: Vec<Pi>) -> Alignment {
        let length = elements.iter().fold(0.0, |s, e| s + e.len());
        // `new Alignment`: a plain constructor has no records until `buildAlignment` fills them
        Alignment { elements, start, errors, pis, records: Vec::new(), length, end: start + length }
    }
    pub fn ok(&self) -> bool {
        !self.elements.is_empty() && self.errors.is_empty()
    }

    pub fn element_at(&self, sta: f64) -> Option<&Element> {
        let els = &self.elements;
        for e in els {
            if sta <= e.sta() + e.len() + 1e-9 {
                return Some(e);
            }
        }
        els.last()
    }

    /// `al.curves`: the curve records in alignment order. An `Alignment::new` built outside `build_alignment`
    /// derives the plain arc records; `build_alignment` sets the records itself.
    pub fn curves(&self) -> Vec<CurveRec> {
        if !self.records.is_empty() {
            return self.records.clone();
        }
        let mut out = Vec::new();
        for e in &self.elements {
            if let Element::Arc(a) = e {
                let delta = a.delta;
                out.push(CurveRec {
                    pi_index: a.pi_index,
                    r: a.r,
                    ccw: a.ccw,
                    d: if a.ccw { delta } else { -delta },
                    ls1: 0.0,
                    ls2: 0.0,
                    tr: "clothoid",
                    t1: a.t,
                    t2: a.t,
                    es: a.e,
                    lc: a.len,
                    ts: a.sta,
                    sc: a.sta,
                    cs: a.sta + a.len,
                    st: a.sta + a.len,
                    ..Default::default()
                });
            }
        }
        out
    }

    #[allow(clippy::arithmetic_side_effects)]
    pub fn point_at(&self, sta: f64) -> Option<At> {
        let e = self.element_at(sta)?;
        let s = sta - e.sta();
        Some(match e {
            Element::Line { p0, dir, .. } => At { x: p0.x + dir.jcos() * s, y: p0.y + dir.jsin() * s, dir: *dir },
            Element::Spiral(sp) => spiral_at(sp, min(sp.len, max(0.0, s))),
            Element::Arc(a) => {
                let sw = (if a.ccw { 1.0 } else { -1.0 }) * s / a.r;
                let ang = a.a0 + sw;
                At { x: a.c.x + ang.jcos() * a.r, y: a.c.y + ang.jsin() * a.r, dir: ang + if a.ccw { PI / 2.0 } else { -PI / 2.0 } }
            }
        })
    }

    /// Nearest station and offset (right = +). `outside` when the point is beyond either end.
    #[allow(clippy::arithmetic_side_effects)]
    pub fn station_offset(&self, x: f64, y: f64) -> Option<StaOff> {
        struct Best {
            d: f64,
            sta: f64,
            off: f64,
            x: f64,
            y: f64,
        }
        let mut best: Option<Best> = None;
        for e in &self.elements {
            let (s, px, py, dir);
            match e {
                Element::Line { p0, dir: d, len, .. } => {
                    let ux = d.jcos();
                    let uy = d.jsin();
                    s = max(0.0, min(*len, (x - p0.x) * ux + (y - p0.y) * uy));
                    px = p0.x + ux * s;
                    py = p0.y + uy * s;
                    dir = *d;
                }
                Element::Spiral(sp) => {
                    let q = spiral_nearest(sp, x, y);
                    s = q.0;
                    px = q.1.x;
                    py = q.1.y;
                    dir = q.1.dir;
                }
                Element::Arc(a) => {
                    let ang = (y - a.c.y).jatan2(x - a.c.x);
                    let mut sw = ((ang - a.a0) * if a.ccw { 1.0 } else { -1.0 }) % TAU;
                    if sw < 0.0 {
                        sw += TAU;
                    }
                    if sw > a.delta {
                        sw = if sw - a.delta < TAU - sw { a.delta } else { 0.0 }; // off the arc: its nearer end
                    }
                    s = sw * a.r;
                    let aa = a.a0 + if a.ccw { sw } else { -sw };
                    px = a.c.x + aa.jcos() * a.r;
                    py = a.c.y + aa.jsin() * a.r;
                    dir = aa + if a.ccw { PI / 2.0 } else { -PI / 2.0 };
                }
            }
            let d = hypot(x - px, y - py);
            if best.as_ref().is_none_or(|b| d < b.d - 1e-12) {
                let off = (x - px) * dir.jsin() - (y - py) * dir.jcos(); // + to the right
                best = Some(Best { d, sta: e.sta() + s, off, x: px, y: py });
            }
        }
        let best = best?;
        // beyond the ends: the projection is not perpendicular
        let along = |p: &At| (x - p.x) * p.dir.jcos() + (y - p.y) * p.dir.jsin();
        let p0 = self.point_at(self.start)?;
        let p1 = self.point_at(self.end)?;
        let outside = (best.sta <= self.start + 1e-9 && along(&p0) < -1e-9) || (best.sta >= self.end - 1e-9 && along(&p1) > 1e-9);
        Some(StaOff { sta: best.sta, off: best.off, x: best.x, y: best.y, outside, dist: best.d })
    }

    /// `polyline(maxSeg, maxTurn)` → [{x, y, sta}].
    #[allow(clippy::arithmetic_side_effects)]
    pub fn polyline(&self, max_seg: f64, max_turn: f64) -> Vec<(f64, f64, f64)> {
        let mut out = Vec::new();
        for e in &self.elements {
            if out.is_empty() {
                let p = e.p0();
                out.push((p.x, p.y, e.sta()));
            }
            match e {
                Element::Line { p1, sta, len, .. } => out.push((p1.x, p1.y, sta + len)),
                Element::Arc(a) => {
                    let n = max(max(1.0, (a.delta / max_turn).ceil()), if max_seg.is_finite() { (a.len / max_seg).ceil() } else { 1.0 });
                    let mut k = 1.0;
                    while k <= n {
                        let s = a.sta + (a.len * k) / n;
                        if let Some(p) = self.point_at(s) {
                            out.push((p.x, p.y, s));
                        }
                        k += 1.0;
                    }
                }
                Element::Spiral(sp) => {
                    let n = max(
                        max(max(1.0, (sp.delta / max_turn).ceil()), 4.0),
                        if max_seg.is_finite() { (sp.len / max_seg).ceil() } else { 1.0 },
                    );
                    let mut k = 1.0;
                    while k <= n {
                        let s = sp.sta + (sp.len * k) / n;
                        if let Some(p) = self.point_at(s) {
                            out.push((p.x, p.y, s));
                        }
                        k += 1.0;
                    }
                }
            }
        }
        out
    }

    /// `ticks(step)` → [{sta, x, y, dir}] at every whole multiple of step.
    pub fn ticks(&self, step: f64) -> Vec<(f64, At)> {
        if !(step > 0.0) || self.elements.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let k0 = (self.start / step - 1e-9).ceil();
        let k1 = (self.end / step + 1e-9).floor();
        if k1 - k0 > 20000.0 {
            return Vec::new();
        }
        let mut k = k0;
        while k <= k1 {
            let sta = k * step;
            if let Some(p) = self.point_at(sta) {
                out.push((sta, p));
            }
            k += 1.0;
        }
        out
    }

    /// `keyStations`: start, TS / SC / CS / ST of a curve with spirals, PC / PT of a plain one, end.
    pub fn key_stations(&self) -> Vec<(f64, &'static str)> {
        let mut out = vec![(self.start, "Start")];
        for c in self.curves() {
            if c.ls1 != 0.0 || c.ls2 != 0.0 {
                out.push((c.ts, if c.ls1 != 0.0 { "TS" } else { "PC" }));
                if c.ls1 != 0.0 {
                    out.push((c.sc, "SC"));
                }
                if c.ls2 != 0.0 {
                    out.push((c.cs, "CS"));
                }
                out.push((c.st, if c.ls2 != 0.0 { "ST" } else { "PT" }));
            } else {
                out.push((c.ts, "PC"));
                out.push((c.st, "PT"));
            }
        }
        out.push((self.end, "End"));
        out
    }
}

/// Nearest point on a spiral element to (x, y): `{ s, x, y, dir }` (`spiralNearest`).
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn spiral_nearest(e: &Spiral, x: f64, y: f64) -> (f64, At) {
    const N: usize = 32;
    let mut best = f64::INFINITY;
    let mut k = 0usize;
    for i in 0..=N {
        #[allow(clippy::cast_precision_loss)]
        let q = spiral_at(e, (e.len * (i as f64)) / (N as f64));
        let d = (q.x - x) * (q.x - x) + (q.y - y) * (q.y - y);
        if d < best {
            best = d;
            k = i;
        }
    }
    let g = |s: f64| -> f64 {
        let q = spiral_at(e, s);
        (q.x - x) * q.dir.jcos() + (q.y - y) * q.dir.jsin()
    };
    let mut lo = (e.len * (k.saturating_sub(1) as f64)) / (N as f64);
    let mut hi = (e.len * (core::cmp::min(N, k.saturating_add(1)) as f64)) / (N as f64);
    let (glo, ghi) = (g(lo), g(hi));
    let s = if glo >= 0.0 {
        lo
    } else if ghi <= 0.0 {
        hi
    } else {
        for _ in 0..70 {
            let m = (lo + hi) / 2.0;
            if g(m) < 0.0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        (lo + hi) / 2.0
    };
    (s, spiral_at(e, s))
}

impl J for Alignment {
    fn j(&self) -> Value {
        crate::jo! {
            "elements" => self.elements, "start" => self.start, "errors" => self.errors, "pis" => self.pis,
            "length" => self.length, "end" => self.end, "ok" => self.ok(),
        }
    }
}

crate::und_default!(Pi, Curve);
