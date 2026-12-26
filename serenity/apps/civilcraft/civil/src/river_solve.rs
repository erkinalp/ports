//! river-solve.js — steady 1D water surface profiles by the standard step method (0.8 SU.957). No DOM, no strings:
//! warnings are codes the UI words (`river.flag.<code>`).
//!
//! The method (as in the usual 1D river programs' hydraulic reference; Chow 1959 ch. 10; Brunner, HEC-RAS Hydraulic
//! Reference Manual ch. 2):
//!   - Energy between a section (2, upstream) and the next one downstream (1):
//!     WS2 + α2·V2²/2g = WS1 + α1·V1²/2g + he
//!     he = L·Sf + C·|α2·V2²/2g − α1·V1²/2g|
//!   - L = discharge-weighted reach length `(Llob·Qlob + Lch·Qch + Lrob·Qrob) / (Qlob + Qch + Qrob)`, flows averaged
//!     over the two sections.
//!   - `Sf = ((Q1 + Q2) / (K1 + K2))²` (average conveyance).
//!   - C = the upstream section's contraction coefficient when the velocity head grows downstream, else its expansion
//!     one.
//!   - K = conveyance by subdivision: each overbank is split at its Manning n changes, `K = Σ (k/n)·A·R^(2/3)`; the
//!     main channel is one piece with a composite n `(Σ Pi·ni^1.5 / P)^(2/3)` when its n changes (k = 1 SI, 1.486 US).
//!   - α = `At²·Σ(Ki³/Ai²) / Kt³` over LOB, channel, ROB (unless the section fixes α).
//!   - Critical water surface = the minimum of the specific energy `WS + α·Q²/(2g·A²)` (a scan, then golden-section
//!     refinement).
//!   - The water surface above a section's ends is held by vertical walls there (flagged `walls`).
//!
//! Each unknown water surface is solved with Brent's method on a bracket (subcritical: above critical; supercritical:
//! below it), to 1e-6 of a unit, so there is no first-guess trouble. No bracket = the section is set to critical depth
//! (flag `critical`), as the usual programs do.
//!
//! Regimes: `sub` runs upstream from the downstream boundary; `super` runs downstream from the upstream boundary;
//! `mixed` (a preview) runs both and keeps, at each section, the one with the larger specific force `Q²/(gA) + A·ȳ`,
//! flagging a hydraulic jump (`jump`) between sections where it changes from super to sub. Where the jump sits between
//! the two sections is not located.
//!
//!   `geometry(section)` → `geo`                      prepared once per section
//!   `hydraulics(geo, ws, units)` → `{ A, P, T, K, alpha, M1, walls, reg }`
//!   `critical_ws(geo, q, units)` → ws
//!   `normal_ws(geo, q, slope, units)` → ws | None
//!   `brent(f, a, b, tol, maxIter)` → `{ x, ok, iter }`
//!   `solve_profile(model, profile)` → `{ name, regime, rows, flags }`
//!   `solve(model)` → `{ units, issues, profiles }`
//!   rows: `{ id, rs, q, wse, crit, egl, minZ, depth, alpha, area, top, v, vch, froude, frCh, qLob, qCh, qRob, sf, k,
//!           specificForce, length, hf, hce, regime ('sub'|'super'|'crit'), flags: [code] }`
//!   Flag codes: critical (set to critical depth), walls (water above the section's ends), froude (Fr > 1 in a
//!   subcritical answer, or < 1 in a supercritical one), kratio (conveyance ratio of the reach outside 0.7–1.4: add
//!   sections), noconv (the energy balance did not close), jump (mixed: a hydraulic jump between this section and the
//!   next downstream).
//!
//! Ineffective areas and levees (`river::ineffective_of`): a segment whose middle lies in an active ineffective range
//! (water surface below its trigger, or no trigger) adds nothing to A, P, T, K or the specific force; the walls at the
//! section's ends are not added there either.

use crate::js::{J, Obj, hypot, max, min, pow};
use crate::river::{Boundary, Ineff, Issue, Profile, River, Section, check, flow_at, ineffective_of, n_zones_for, ordered, unit_const};
use crate::sections::OZ;
use serde_json::{Map, Value};

/// The convergence tolerance of the root finder and the minimiser (one unit of length).
pub const TOL: f64 = 1e-6;
/// The issue codes that stop a solve before any profile runs.
pub const BLOCKING: [&str; 8] = ["nomodel", "fewsections", "noprofile", "samers", "banks", "nodown", "noup", "reach"];

/// Gravity of the units (`G(units)` in river-solve.js).
fn g_of(units: &str) -> f64 {
    unit_const(if units == "ft" { "ft" } else { "m" }).g
}

// ---------------------------------------------------------------------------------------------------------------
// Section geometry

/// The region a piece of the section belongs to: left overbank, main channel or right overbank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reg {
    Lob,
    Ch,
    Rob,
}
impl Reg {
    pub fn as_str(self) -> &'static str {
        match self {
            Reg::Lob => "lob",
            Reg::Ch => "ch",
            Reg::Rob => "rob",
        }
    }
}

/// An element of the section between two consecutive boundaries `[o0, o1]` with its Manning n and region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elem {
    pub o0: f64,
    pub o1: f64,
    pub n: f64,
    pub reg: Reg,
}
impl J for Elem {
    fn j(&self) -> Value {
        crate::jo! { "o0" => self.o0, "o1" => self.o1, "n" => self.n, "reg" => self.reg.as_str() }
    }
}

/// A piece between two consecutive points with the element it belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg {
    pub a: OZ,
    pub b: OZ,
    pub k: usize,
}
impl J for Seg {
    fn j(&self) -> Value {
        crate::jo! { "a" => &self.a, "b" => &self.b, "k" => self.k }
    }
}

/// A prepared section: the points with the zone, bank and ineffective boundaries inserted (the elements between
/// them), the points with their element, the ineffective ranges and the height limits.
#[derive(Clone, Debug, PartialEq)]
pub struct Geo {
    pub sec: Section,
    pub pts: Vec<OZ>,
    pub elems: Vec<Elem>,
    pub segs: Vec<Seg>,
    pub ineff: Vec<Ineff>,
    pub min_z: f64,
    pub max_z: f64,
    pub z_l: f64,
    pub z_r: f64,
    pub alpha_fix: Option<f64>,
}
impl J for Geo {
    fn j(&self) -> Value {
        let mut o = Obj::new()
            .set("sec", &self.sec)
            .set("pts", &self.pts)
            .set("elems", &self.elems)
            .set("segs", &self.segs)
            .set("ineff", &self.ineff)
            .set("minZ", self.min_z)
            .set("maxZ", self.max_z)
            .set("zL", self.z_l)
            .set("zR", self.z_r);
        o.put("alphaFix", self.alpha_fix);
        o.done()
    }
}

/// The water surface column `ws` over one piece of the section.
fn cut_of(geo: &Geo, ws: f64, o: f64) -> bool {
    geo.ineff.iter().any(|r| o > r.o0 - 1e-12 && o < r.o1 + 1e-12 && (r.trigger.is_none() || ws < r.trigger.unwrap_or(f64::INFINITY)))
}

/// The piece's mid offset, taking a vertical wall to the piece whose bed it bounds (going down → the piece to its
/// right, going up → to its left).
fn seg_mid(a: OZ, b: OZ) -> f64 {
    if b.o > a.o {
        (a.o + b.o) / 2.0
    } else if b.z < a.z {
        a.o + 1e-9
    } else {
        a.o - 1e-9
    }
}

/// `geometry(section)` → geo: the points with the zone edges, banks and ineffective boundaries inserted, the
/// elements between them and the point pieces bound to their element.
pub fn geometry(sec: &Section) -> Geo {
    let zones = n_zones_for(sec);
    let [b_l, b_r] = sec.banks;
    let mut cuts: Vec<f64> = vec![b_l, b_r];
    for z in &zones {
        cuts.push(z.o0);
        cuts.push(z.o1);
    }
    let ineff = ineffective_of(sec);
    for r in &ineff {
        cuts.push(r.o0);
        cuts.push(r.o1);
    }
    let (Some(first), Some(last)) = (sec.pts.first(), sec.pts.last()) else {
        return Geo {
            sec: sec.clone(),
            pts: Vec::new(),
            elems: Vec::new(),
            segs: Vec::new(),
            ineff,
            min_z: f64::INFINITY,
            max_z: f64::NEG_INFINITY,
            z_l: 0.0,
            z_r: 0.0,
            alpha_fix: sec.alpha,
        };
    };
    let lo = first.o;
    let hi = last.o;
    let mut cuts: Vec<f64> = cuts.into_iter().filter(|o| *o >= lo && *o <= hi).collect();
    cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    cuts.dedup_by(|a, b| *a == *b);
    let edges = cuts;
    // points with the element boundaries inserted
    let z_at_o = |o: f64| -> Option<f64> {
        for i in 1..sec.pts.len() {
            let p = sec.pts[i - 1];
            let q = sec.pts[i];
            if o >= p.o - 1e-12 && o <= q.o + 1e-12 {
                return Some(if q.o > p.o { p.z + ((q.z - p.z) * (o - p.o)) / (q.o - p.o) } else { q.z });
            }
        }
        None
    };
    let mut pts: Vec<OZ> = Vec::new();
    let mut e: usize = 0;
    for i in 0..sec.pts.len() {
        let p = sec.pts[i];
        while e < edges.len() && edges[e] < p.o - 1e-12 {
            if i > 0 && edges[e] > sec.pts[i - 1].o + 1e-12 {
                if let Some(z) = z_at_o(edges[e]) {
                    pts.push(OZ { o: edges[e], z });
                }
            }
            e += 1;
        }
        while e < edges.len() && (edges[e] - p.o).abs() <= 1e-12 {
            e += 1;
        }
        pts.push(p);
    }
    // elements: [o0, o1] with region and n
    let mut elems: Vec<Elem> = Vec::new();
    for i in 1..edges.len() {
        let o0 = edges[i - 1];
        let o1 = edges[i];
        let mid = (o0 + o1) / 2.0;
        if !(o1 > o0) {
            continue;
        }
        let zone = zones.iter().find(|z| mid >= z.o0 && mid <= z.o1).or_else(|| zones.last()).copied();
        let Some(zone) = zone else { continue };
        let reg = if mid < b_l {
            Reg::Lob
        } else if mid > b_r {
            Reg::Rob
        } else {
            Reg::Ch
        };
        elems.push(Elem { o0, o1, n: zone.n, reg });
    }
    // each segment with its element index
    let mut segs: Vec<Seg> = Vec::new();
    for i in 1..pts.len() {
        let a = pts[i - 1];
        let b = pts[i];
        let mid = seg_mid(a, b);
        let mut k = elems.iter().position(|el| mid >= el.o0 - 1e-12 && mid <= el.o1 + 1e-12);
        if k.is_none() {
            k = Some(if mid < b_l { 0 } else { elems.len().saturating_sub(1) });
        }
        segs.push(Seg { a, b, k: k.unwrap_or(0) });
    }
    let zs: Vec<f64> = pts.iter().map(|p| p.z).collect();
    let min_z = zs.iter().copied().fold(f64::INFINITY, |a, z| min(a, z));
    let max_z = zs.iter().copied().fold(f64::NEG_INFINITY, |a, z| max(a, z));
    let z_l = pts.first().map(|p| p.z).unwrap_or(0.0);
    let z_r = pts.last().map(|p| p.z).unwrap_or(0.0);
    Geo { sec: sec.clone(), pts, elems, segs, ineff, min_z, max_z, z_l, z_r, alpha_fix: sec.alpha }
}

/// The wetted column of one region: area, wetted perimeter, top width, conveyance (and its composite n).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RegFlow {
    pub a: f64,
    pub p: f64,
    pub t: f64,
    pub k: f64,
    pub n: Option<f64>,
}
impl J for RegFlow {
    fn j(&self) -> Value {
        let mut o = Obj::new().set("A", self.a).set("P", self.p).set("T", self.t).set("K", self.k);
        if let Some(n) = self.n {
            o.put("n", n);
        }
        o.done()
    }
}

/// The three regions' columns.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Regs {
    pub lob: RegFlow,
    pub ch: RegFlow,
    pub rob: RegFlow,
}
impl J for Regs {
    fn j(&self) -> Value {
        crate::jo! { "lob" => &self.lob, "ch" => &self.ch, "rob" => &self.rob }
    }
}

/// The section's hydraulics at a water surface `ws`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hyd {
    pub a: f64,
    pub p: f64,
    pub t: f64,
    pub k: f64,
    pub alpha: f64,
    pub m1: f64,
    pub walls: bool,
    pub reg: Regs,
}
impl J for Hyd {
    fn j(&self) -> Value {
        crate::jo! { "A" => self.a, "P" => self.p, "T" => self.t, "K" => self.k, "alpha" => self.alpha,
        "M1" => self.m1, "walls" => self.walls, "reg" => &self.reg }
    }
}

/// `hydraulics(geo, ws, units)`: the wetted area, perimeter, top width, conveyance, velocity-head coefficient,
/// first moment of area (`M1` = A·ȳ), walls and the three regions' columns at water surface `ws`.
pub fn hydraulics(geo: &Geo, ws: f64, units: &str) -> Hyd {
    let k_const = unit_const(if units == "ft" { "ft" } else { "m" }).k;
    let mut el: Vec<[f64; 3]> = vec![[0.0; 3]; geo.elems.len()]; // A, P, T per element
    let mut m1 = 0.0;
    for seg in &geo.segs {
        let (a, b) = (seg.a, seg.b);
        let Some(e) = el.get_mut(seg.k) else { continue };
        let da = ws - a.z;
        let db = ws - b.z;
        let dx = b.o - a.o;
        if da <= 0.0 && db <= 0.0 {
            continue;
        }
        if cut_of(geo, ws, seg_mid(a, b)) {
            continue;
        }
        if da >= 0.0 && db >= 0.0 {
            e[0] += ((da + db) / 2.0) * dx;
            e[1] += hypot(dx, b.z - a.z);
            e[2] += dx;
            m1 += (dx * (da * da + da * db + db * db)) / 6.0;
        } else {
            let dp = max(da, db);
            let dn = min(da, db);
            let f = dp / (dp - dn);
            let w = f * dx;
            e[0] += (dp * w) / 2.0;
            e[1] += hypot(w, dp);
            e[2] += w;
            m1 += (dp * dp * w) / 6.0;
        }
    }
    let mut walls = false;
    if ws > geo.z_l && !el.is_empty() {
        if let Some(p0) = geo.pts.first() {
            if !cut_of(geo, ws, p0.o + 1e-9) {
                el[0][1] += ws - geo.z_l;
                walls = true;
            }
        }
    }
    if ws > geo.z_r && !el.is_empty() {
        if let Some(pl) = geo.pts.last() {
            if !cut_of(geo, ws, pl.o - 1e-9) {
                let last = el.len() - 1;
                el[last][1] += ws - geo.z_r;
                walls = true;
            }
        }
    }
    let mut reg = Regs::default();
    let mut ch_pn = 0.0;
    for (i, e) in el.iter().enumerate() {
        let Some(elem) = geo.elems.get(i) else { continue };
        let n = elem.n;
        match elem.reg {
            Reg::Ch => {
                reg.ch.a += e[0];
                reg.ch.p += e[1];
                reg.ch.t += e[2];
                ch_pn += e[1] * pow(n, 1.5);
            }
            Reg::Lob => {
                reg.lob.a += e[0];
                reg.lob.p += e[1];
                reg.lob.t += e[2];
                if e[0] > 0.0 && e[1] > 0.0 {
                    reg.lob.k += (k_const / n) * e[0] * pow(e[0] / e[1], 2.0 / 3.0);
                }
            }
            Reg::Rob => {
                reg.rob.a += e[0];
                reg.rob.p += e[1];
                reg.rob.t += e[2];
                if e[0] > 0.0 && e[1] > 0.0 {
                    reg.rob.k += (k_const / n) * e[0] * pow(e[0] / e[1], 2.0 / 3.0);
                }
            }
        }
    }
    if reg.ch.a > 0.0 && reg.ch.p > 0.0 {
        let nc = pow(ch_pn / reg.ch.p, 2.0 / 3.0);
        reg.ch.k = (k_const / nc) * reg.ch.a * pow(reg.ch.a / reg.ch.p, 2.0 / 3.0);
        reg.ch.n = Some(nc);
    }
    let a = reg.lob.a + reg.ch.a + reg.rob.a;
    let k = reg.lob.k + reg.ch.k + reg.rob.k;
    let alpha = if let Some(af) = geo.alpha_fix {
        af
    } else if k > 0.0 {
        let mut s = 0.0;
        for r in [reg.lob, reg.ch, reg.rob] {
            if r.a > 0.0 {
                s += (r.k * r.k * r.k) / (r.a * r.a);
            }
        }
        max(1.0, (a * a * s) / (k * k * k))
    } else {
        1.0
    };
    Hyd { a, p: reg.lob.p + reg.ch.p + reg.rob.p, t: reg.lob.t + reg.ch.t + reg.rob.t, k, alpha, m1, walls, reg }
}

// ---------------------------------------------------------------------------------------------------------------
// Root finding and minimising

/// What Brent's method returns: the root, whether it converged and the iterations used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brent {
    pub x: f64,
    pub ok: bool,
    pub iter: usize,
}
impl J for Brent {
    fn j(&self) -> Value {
        crate::jo! { "x" => self.x, "ok" => self.ok, "iter" => self.iter }
    }
}

/// `brent(f, a, b, tol, maxIter)`: Brent's method on `[a, b]` with `f(a)·f(b) ≤ 0`.
pub fn brent<F: Fn(f64) -> f64>(f: F, a: f64, b: f64, tol: f64, max_iter: usize) -> Brent {
    let mut a = a;
    let mut b = b;
    let mut fa = f(a);
    let mut fb = f(b);
    if fa == 0.0 {
        return Brent { x: a, ok: true, iter: 0 };
    }
    if fb == 0.0 {
        return Brent { x: b, ok: true, iter: 0 };
    }
    if fa * fb > 0.0 {
        return Brent { x: f64::NAN, ok: false, iter: 0 };
    }
    let mut c = a;
    let mut fc = fa;
    let mut d = b - a;
    let mut e = d;
    for it in 1..=max_iter {
        if fb * fc > 0.0 {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol1 = 2.0 * f64::EPSILON * b.abs() + tol / 2.0;
        let xm = (c - b) / 2.0;
        if xm.abs() <= tol1 || fb == 0.0 {
            return Brent { x: b, ok: true, iter: it };
        }
        if e.abs() >= tol1 && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q);
            if a == c {
                p = 2.0 * xm * s;
                q = 1.0 - s;
            } else {
                let qq = fa / fc;
                let r = fb / fc;
                p = s * (2.0 * xm * qq * (qq - r) - (b - a) * (r - 1.0));
                q = (qq - 1.0) * (r - 1.0) * (s - 1.0);
            }
            if p > 0.0 {
                q = -q;
            } else {
                p = -p;
            }
            if 2.0 * p < min(3.0 * xm * q - (tol1 * q).abs(), (e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = xm;
                e = d;
            }
        } else {
            d = xm;
            e = d;
        }
        a = b;
        fa = fb;
        b += if d.abs() > tol1 {
            d
        } else if xm > 0.0 {
            tol1
        } else {
            -tol1
        };
        fb = f(b);
    }
    Brent { x: b, ok: false, iter: max_iter }
}

/// Golden-section minimisation on `[a, b]` (the refinement after `critical_ws`'s scan).
fn golden<F: Fn(f64) -> f64>(f: F, a: f64, b: f64, tol: f64) -> f64 {
    let r = (5f64.sqrt() - 1.0) / 2.0;
    let mut a = a;
    let mut b = b;
    let mut c = b - r * (b - a);
    let mut d = a + r * (b - a);
    let mut fc = f(c);
    let mut fd = f(d);
    for _ in 0..200 {
        if !((b - a).abs() > tol) {
            break;
        }
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - r * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + r * (b - a);
            fd = f(d);
        }
    }
    (a + b) / 2.0
}

/// Specific energy above the datum at water surface `ws`.
fn energy(geo: &Geo, ws: f64, q: f64, units: &str) -> f64 {
    let h = hydraulics(geo, ws, units);
    if h.a > 0.0 { ws + (h.alpha * q * q) / (2.0 * g_of(units) * h.a * h.a) } else { f64::INFINITY }
}

/// `criticalWs(geo, q, units)`: the water surface of minimum specific energy (a scan, then golden-section).
pub fn critical_ws(geo: &Geo, q: f64, units: &str) -> f64 {
    let e = |ws: f64| energy(geo, ws, q, units);
    let lo = geo.min_z;
    let mut hi = max(geo.max_z, lo + 1e-3);
    for _grow in 0..40 {
        let n = 200usize;
        let step = (hi - lo) / n as f64;
        let mut bi = 1usize;
        let mut be = f64::INFINITY;
        for i in 1..=n {
            let v = e(lo + i as f64 * step);
            if v < be {
                be = v;
                bi = i;
            }
        }
        if bi < n {
            return golden(&e, lo + (bi.saturating_sub(1)) as f64 * step + 1e-12, lo + (bi + 1) as f64 * step, TOL / 10.0);
        }
        hi = lo + (hi - lo) * 2.0; // the minimum is above the section: walls carry it
    }
    hi
}

/// `normalWs(geo, q, slope, units)`: the water surface where conveyance carries `q` at `slope`, or None.
pub fn normal_ws(geo: &Geo, q: f64, slope: f64, units: &str) -> Option<f64> {
    if !(slope > 0.0) {
        return None;
    }
    let target = q / slope.sqrt();
    let f = |ws: f64| hydraulics(geo, ws, units).k - target;
    let mut hi = max(geo.max_z, geo.min_z + 1e-3);
    let mut i = 0;
    while i < 60 && f(hi) < 0.0 {
        hi = geo.min_z + (hi - geo.min_z) * 2.0;
        i += 1;
    }
    let r = brent(f, geo.min_z + 1e-12, hi, TOL, 200);
    if r.ok { Some(r.x) } else { None }
}

// ---------------------------------------------------------------------------------------------------------------
// The standard step

#[derive(Clone, Copy, Debug)]
struct State {
    ws: f64,
    h: Hyd,
    hv: f64,
    h_energy: f64,
    q_lob: f64,
    q_ch: f64,
    q_rob: f64,
    q: f64,
}

fn state(geo: &Geo, ws: f64, q: f64, units: &str) -> State {
    let h = hydraulics(geo, ws, units);
    let hv = if h.a > 0.0 { (h.alpha * q * q) / (2.0 * g_of(units) * h.a * h.a) } else { f64::INFINITY };
    let split = |k: f64| if h.k > 0.0 { (q * k) / h.k } else { 0.0 };
    State { ws, h, hv, h_energy: ws + hv, q_lob: split(h.reg.lob.k), q_ch: split(h.reg.ch.k), q_rob: split(h.reg.rob.k), q }
}

#[derive(Clone, Copy, Debug)]
struct Loss {
    l: f64,
    sf: f64,
    hf: f64,
    hce: f64,
    he: f64,
}

/// Loss from `u` (upstream, at the section that owns the reach) to `d` (downstream).
fn loss(up: &Section, u: &State, d: &State) -> Loss {
    let r = &up.reach;
    let ql = (u.q_lob + d.q_lob) / 2.0;
    let qc = (u.q_ch + d.q_ch) / 2.0;
    let qr = (u.q_rob + d.q_rob) / 2.0;
    let qt = ql + qc + qr;
    let l = if qt > 0.0 {
        let ll = r.lob.or(r.ch).unwrap_or(0.0);
        let lc = r.ch.unwrap_or(0.0);
        let lr = r.rob.or(r.ch).unwrap_or(0.0);
        (ll * ql + lc * qc + lr * qr) / qt
    } else {
        r.ch.unwrap_or(0.0)
    };
    let ks = u.h.k + d.h.k;
    let sf = if ks > 0.0 { pow((u.q + d.q) / ks, 2.0) } else { f64::INFINITY };
    let c = if d.hv > u.hv { up.cc } else { up.ce };
    let hf = l * sf;
    let hce = c * (u.hv - d.hv).abs();
    Loss { l, sf, hf, hce, he: hf + hce }
}

fn boundary_ws(b: Option<&Boundary>, geo: &Geo, q: f64, units: &str) -> Option<f64> {
    let b = b?;
    match b {
        Boundary::Ws { wse } => Some(*wse),
        Boundary::Critical => Some(critical_ws(geo, q, units)),
        Boundary::Normal { slope } => normal_ws(geo, q, *slope, units),
    }
}

/// A row of a solved profile (one section).
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub rs: f64,
    pub q: f64,
    pub wse: f64,
    pub crit: f64,
    pub egl: f64,
    pub min_z: f64,
    pub depth: f64,
    pub alpha: f64,
    pub area: f64,
    pub top: f64,
    pub v: f64,
    pub vch: f64,
    pub froude: f64,
    pub fr_ch: f64,
    pub q_lob: f64,
    pub q_ch: f64,
    pub q_rob: f64,
    pub sf: f64,
    pub k: f64,
    pub specific_force: f64,
    pub length: f64,
    pub hf: f64,
    pub hce: f64,
    pub regime: &'static str,
    pub flags: Vec<&'static str>,
}
impl J for Row {
    fn j(&self) -> Value {
        crate::jo! {
            "id" => self.id.as_str(), "rs" => self.rs, "q" => self.q, "wse" => self.wse, "crit" => self.crit,
            "egl" => self.egl, "minZ" => self.min_z, "depth" => self.depth, "alpha" => self.alpha,
            "area" => self.area, "top" => self.top, "v" => self.v, "vch" => self.vch, "froude" => self.froude,
            "frCh" => self.fr_ch, "qLob" => self.q_lob, "qCh" => self.q_ch, "qRob" => self.q_rob,
            "sf" => self.sf, "k" => self.k, "specificForce" => self.specific_force, "length" => self.length,
            "hf" => self.hf, "hce" => self.hce, "regime" => self.regime, "flags" => &self.flags,
        }
    }
}

fn make_row(sec: &Section, geo: &Geo, st: &State, crit: f64, units: &str) -> Row {
    let g = g_of(units);
    let h = &st.h;
    let vch = if h.reg.ch.a > 0.0 { st.q_ch / h.reg.ch.a } else { 0.0 };
    let fr_ch = if h.reg.ch.a > 0.0 && h.reg.ch.t > 0.0 { vch / ((g * h.reg.ch.a) / h.reg.ch.t).sqrt() } else { 0.0 };
    let v = if h.a > 0.0 { st.q / h.a } else { 0.0 };
    let fr = if h.a > 0.0 && h.t > 0.0 { v / ((g * h.a) / h.t).sqrt() } else { 0.0 };
    Row {
        id: sec.id.clone(),
        rs: sec.rs,
        q: st.q,
        wse: st.ws,
        crit,
        egl: st.h_energy,
        min_z: geo.min_z,
        depth: st.ws - geo.min_z,
        alpha: h.alpha,
        area: h.a,
        top: h.t,
        v,
        vch,
        froude: fr,
        fr_ch,
        q_lob: st.q_lob,
        q_ch: st.q_ch,
        q_rob: st.q_rob,
        sf: if h.k > 0.0 { pow(st.q / h.k, 2.0) } else { f64::INFINITY },
        k: h.k,
        specific_force: (st.q * st.q) / (g * h.a) + h.m1,
        length: 0.0,
        hf: 0.0,
        hce: 0.0,
        regime: "sub",
        flags: if h.walls { vec!["walls"] } else { Vec::new() },
    }
}

fn run_sub(secs: &[&Section], geos: &[Geo], profile: &Profile, units: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::with_capacity(secs.len());
    let mut prev: Option<State> = None;
    for i in 0..secs.len() {
        let sec = secs[i];
        let geo = &geos[i];
        let q = flow_at(profile, sec.rs);
        let crit = critical_ws(geo, q, units);
        let mut flags: Vec<&'static str> = Vec::new();
        let ws: f64;
        if i == 0 {
            let b = boundary_ws(profile.down.as_ref(), geo, q, units);
            match b {
                Some(w) if w >= crit => ws = w,
                _ => {
                    flags.push("critical");
                    ws = crit;
                }
            }
        } else if let Some(prev_ref) = prev.as_ref() {
            let f = |w: f64| {
                let u = state(geo, w, q, units);
                u.h_energy - (prev_ref.h_energy + loss(sec, &u, prev_ref).he)
            };
            let fc = f(crit);
            if !(fc < 0.0) {
                ws = crit;
                flags.push("critical");
            } else {
                let mut hi = max(crit, prev_ref.h_energy) + max(1e-3, prev_ref.h_energy - geo.min_z);
                let mut k = 0;
                while k < 60 && !(f(hi) > 0.0) {
                    hi = crit + (hi - crit) * 2.0;
                    k += 1;
                }
                let r = brent(f, crit, hi, TOL, 200);
                ws = if r.ok { r.x } else { crit };
                if !r.ok {
                    flags.push("noconv");
                }
            }
        } else {
            ws = crit;
            flags.push("critical");
        }
        let st = state(geo, ws, q, units);
        let loss_info = prev.as_ref().map(|p| loss(sec, &st, p));
        let mut row = make_row(sec, geo, &st, crit, units);
        if let Some(li) = loss_info {
            row.length = li.l;
            row.hf = li.hf;
            row.hce = li.hce;
        }
        row.flags.extend(flags.iter().copied());
        row.regime = if flags.contains(&"critical") { "crit" } else { "sub" };
        if row.regime == "sub" && row.fr_ch > 1.0 + 1e-6 {
            row.flags.push("froude");
        }
        if let Some(p) = &prev {
            if p.h.k > 0.0 {
                let kr = st.h.k / p.h.k;
                if kr < 0.7 || kr > 1.4 {
                    row.flags.push("kratio");
                }
            }
        }
        rows.push(row);
        prev = Some(st);
    }
    rows
}

fn run_super(secs: &[&Section], geos: &[Geo], profile: &Profile, units: &str) -> Vec<Row> {
    let n = secs.len();
    let mut rows: Vec<Option<Row>> = (0..n).map(|_| None).collect();
    let mut prev: Option<State> = None; // upstream state
    for i in (0..n).rev() {
        let sec = secs[i];
        let geo = &geos[i];
        let q = flow_at(profile, sec.rs);
        let crit = critical_ws(geo, q, units);
        let mut flags: Vec<&'static str> = Vec::new();
        let ws: f64;
        if i == n - 1 {
            let b = boundary_ws(profile.up.as_ref(), geo, q, units);
            match b {
                Some(w) if w <= crit => ws = w,
                _ => {
                    flags.push("critical");
                    ws = crit;
                }
            }
        } else if let Some(prev_ref) = prev.as_ref() {
            let up = secs[i + 1];
            let f = |w: f64| {
                let d = state(geo, w, q, units);
                d.h_energy + loss(up, prev_ref, &d).he - prev_ref.h_energy
            };
            let fc = f(crit);
            if !(fc < 0.0) {
                ws = crit;
                flags.push("critical");
            } else {
                let mut lo = geo.min_z + max(1e-9, (crit - geo.min_z) * 1e-3);
                let mut k = 0;
                while k < 60 && !(f(lo) > 0.0) {
                    lo = geo.min_z + (lo - geo.min_z) / 4.0;
                    k += 1;
                }
                let r = brent(f, lo, crit, TOL, 200);
                ws = if r.ok { r.x } else { crit };
                if !r.ok {
                    flags.push("noconv");
                }
            }
        } else {
            ws = crit;
            flags.push("critical");
        }
        let st = state(geo, ws, q, units);
        let mut row = make_row(sec, geo, &st, crit, units);
        row.flags.extend(flags.iter().copied());
        row.regime = if flags.contains(&"critical") { "crit" } else { "super" };
        if row.regime == "super" && row.fr_ch < 1.0 - 1e-6 {
            row.flags.push("froude");
        }
        if let Some(p) = &prev {
            let li = loss(secs[i + 1], p, &st);
            if let Some(r) = rows[i + 1].as_mut() {
                r.length = li.l;
                r.hf = li.hf;
                r.hce = li.hce;
            }
            if p.h.k > 0.0 {
                let kr = p.h.k / st.h.k;
                if kr < 0.7 || kr > 1.4 {
                    if let Some(r) = rows[i + 1].as_mut() {
                        r.flags.push("kratio");
                    }
                }
            }
        }
        rows[i] = Some(row);
        prev = Some(st);
    }
    rows.into_iter().flatten().collect()
}

fn run_mixed(secs: &[&Section], geos: &[Geo], profile: &Profile, units: &str) -> Vec<Row> {
    let sub = run_sub(secs, geos, profile, units);
    let sup = run_super(secs, geos, profile, units);
    let mut rows: Vec<Row> = sub
        .into_iter()
        .zip(sup)
        .map(|(r, s)| {
            let pick_super = s.regime == "super" && (r.regime == "crit" || s.specific_force > r.specific_force);
            if pick_super { s } else { r }
        })
        .collect();
    for i in 1..rows.len() {
        if rows[i].regime == "super" && rows[i - 1].regime != "super" {
            rows[i].flags.push("jump");
        }
    }
    rows
}

/// A solved flow profile: its name, regime, rows downstream first and the counts of each flag.
#[derive(Clone, Debug, PartialEq)]
pub struct SolvedProfile {
    pub name: String,
    pub regime: &'static str,
    pub rows: Vec<Row>,
    pub flags: Value,
}
impl J for SolvedProfile {
    fn j(&self) -> Value {
        crate::jo! { "name" => self.name.as_str(), "regime" => self.regime, "rows" => &self.rows, "flags" => &self.flags }
    }
}

fn flag_counts(rows: &[Row]) -> Value {
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    for r in rows {
        for f in &r.flags {
            if let Some(e) = counts.iter_mut().find(|(k, _)| k == f) {
                e.1 += 1;
            } else {
                counts.push((f, 1));
            }
        }
    }
    let mut m = Map::new();
    for (k, v) in counts {
        m.insert(k.to_string(), Value::from(v as u64));
    }
    Value::Object(m)
}

/// `solveProfile(model, profile)`: the standard-step run of one profile over the model's sections.
pub fn solve_profile(model: &River, profile: &Profile) -> SolvedProfile {
    let units = if model.units == "ft" { "ft" } else { "m" };
    let secs = ordered(model);
    let geos: Vec<Geo> = secs.iter().map(|s| geometry(s)).collect();
    let regime = if model.regime.is_empty() { "sub" } else { model.regime };
    let rows = if regime == "super" {
        run_super(&secs, &geos, profile, units)
    } else if regime == "mixed" {
        run_mixed(&secs, &geos, profile, units)
    } else {
        run_sub(&secs, &geos, profile, units)
    };
    let flags = flag_counts(&rows);
    SolvedProfile { name: profile.name.clone(), regime, rows, flags }
}

/// The whole solve: the units, the issues found and one solved profile per flow profile.
#[derive(Clone, Debug, PartialEq)]
pub struct Solved {
    pub units: &'static str,
    pub issues: Vec<Issue>,
    pub profiles: Vec<SolvedProfile>,
}
impl J for Solved {
    fn j(&self) -> Value {
        crate::jo! { "units" => self.units, "issues" => &self.issues, "profiles" => &self.profiles }
    }
}

/// `solve(model)`: check the model first; a blocking issue leaves `profiles` empty.
pub fn solve(model: Option<&River>) -> Solved {
    let issues = check(model);
    let units = if model.is_some_and(|m| m.units == "ft") { "ft" } else { "m" };
    if issues.iter().any(|i| BLOCKING.contains(&i.code)) {
        return Solved { units, issues, profiles: Vec::new() };
    }
    let Some(m) = model else { return Solved { units, issues, profiles: Vec::new() } };
    let profiles = m.profiles.iter().map(|p| solve_profile(m, p)).collect();
    Solved { units, issues, profiles }
}
