//! river-structures.js — culverts, bridges and junctions in the 1D steady river model (0.8 SU.957 rest, round 3
//! civil_PART_3). No DOM, no strings: notes come back as codes the UI words (`river.struct.<code>`). Every result
//! is a design aid that needs an engineer's review. Clean room: published hydraulics only, no coefficient table is
//! copied; the defaults below are typed round numbers, marked as such, and every one can be changed.
//!
//! CULVERT (a barrel or several equal barrels under a road; `culvert_headwater`)
//!   Inlet control. Free surface at the entrance: weir flow Q = Cw·B·HW^1.5 (B = box span or the diameter; Cw 1.7 SI,
//!   3.1 US). Entrance submerged: orifice flow Q = Cd·A·√(2g(HW − D/2)) (Cd 0.6, a square edge). Between HW/D = 1 and
//!   1.5 the two are blended (the transition zone the usual design charts draw). The charts' fitted polynomials are
//!   NOT used. Outlet control (energy): HW = H + ho − L·S0, H = (1 + Ke + Kf)·V²/2g, Kf = 2g·n²·L / (k²·R^(4/3))
//!   for the full barrel, ho = the higher of the tailwater and (dc + D)/2 above the outlet invert (dc = critical
//!   depth in the barrel). Headwater = the larger of the two (the control). Water over the road: weir flow
//!   Q = Cr·Lr·(HW − crest)^1.5, shared with the barrels so that the barrels' flow + the road's = Q. HW is the
//!   depth above the upstream invert, taken as the energy level at the entrance.
//!
//! BRIDGE (`bridge_upstream`; the energy method through the opening, then pressure and weir flow)
//!   The opening is the downstream section clipped to the abutments, with each pier as an area that carries no
//!   flow. Water surface at the opening from the section below it (energy, expansion coefficient ce), then up to
//!   the section above (energy, contraction cc). If the opening cannot pass Q at the tailwater the opening runs at
//!   critical depth and the upstream surface is found from the energy there (`choked`). If the upstream surface
//!   passes the low chord: pressure flow, sluice type Q = Cd·An·√(2g(EGLu − (zb + Z/2))) while the tailwater is
//!   below the low chord, drowned Q = Cd·An·√(2g(EGLu − WSd)) above it; water above the deck top adds weir flow
//!   Q = Cw·L·(EGLu − deck)^1.5. The upstream surface is the one at which the two add up to Q (never lower than the
//!   energy answer).
//!
//! JUNCTION (`solve_network`; reaches that join, a tree flowing to one outlet)
//!   Flows add. The water surface at the head of the downstream reach is carried up to the ends of the reaches
//!   that join it (the equal-water-surface method, the simple one: no angle, no momentum). Fine at low Froude
//!   numbers; flagged `junction`.
//!
//!   structures in the model: `River.structures` (`Structure`: `Culvert` | `Bridge`, `river::clean_structures`)
//!   STRUCT_DEFAULTS(units) → `{ culvert, bridge }` (`struct_defaults`)
//!   culvertHeadwater(c, q, tw, units) → `{ hw, control: 'inlet'|'outlet', qCulvert, qRoad, hwIn, hwOut, dc, v, flags }`
//!   openingSection(secD, b) → section
//!   bridgeUpstream(b, secD, secU, q, wsD, units) → `{ wsU, wsB, egl, mode: 'low'|'pressure'|'weir', qPress, qWeir, choked, flags, openingArea }`
//!   solveStructures(model) → `{ units, issues, profiles: [{ name, regime, rows, flags, structures }] }`
//!   solveNetwork({ reaches: [{ id, model, to }] }) → `{ order, reaches: { id → { issues, profiles } }, junctions, issues }`
//!   networkOf(rivers, id) → `{ ids, reaches: [{ id, model, to }], issues } | null`
//!
//! The Barrel record is the JS `barrel(c)` closure pair: flow area and top width of one barrel at depth y and the
//! full-barrel hydraulic radius. `opening_section` is `openingSection` and `state_at` is the JS `stateAt`.

use crate::js::{J, JsMath, Obj, max, min, pow, sort_by};
use crate::river::{Bridge, Culvert, Issue, River, Section, Structure, flow_at, n_zones_for, ordered, unit_const};
use crate::river_solve::{Brent, Geo, Hyd, Row, TOL, brent, critical_ws, geometry, hydraulics, solve_profile};
use crate::sections::OZ;
use serde_json::{Map, Value};

/// Gravity of the units (`G(units)` in river-structures.js).
fn g_of(units: &str) -> f64 {
    unit_const(if units == "ft" { "ft" } else { "m" }).g
}

/// Manning constant of the units (`KC(units)` in river-structures.js).
fn k_of(units: &str) -> f64 {
    unit_const(if units == "ft" { "ft" } else { "m" }).k
}

/// `clamp(v, a, b)`: `Math.max(a, Math.min(b, v))`.
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    max(a, min(b, v))
}

/// An issue record from these functions (`{ code, id? }`): the code and the optional structure / reach id.
fn issue(code: &'static str, id: Option<&str>) -> Issue {
    Issue { code, id: id.map(str::to_string), rs: None, profile: None }
}

/// The river station of a structure (culvert or bridge).
fn structure_rs(s: &Structure) -> f64 {
    match s {
        Structure::Culvert(c) => c.rs,
        Structure::Bridge(b) => b.rs,
    }
}

/// The id of a structure (culvert or bridge).
fn structure_id(s: &Structure) -> &str {
    match s {
        Structure::Culvert(c) => c.id.as_str(),
        Structure::Bridge(b) => b.id.as_str(),
    }
}

/// The counts of each flag over a solved profile's rows (`flags` in the JS result).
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

// ---------------------------------------------------------------------------------------------------------------
// Defaults

/// The culvert placeholders of `STRUCT_DEFAULTS(units).culvert`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CulvertDefaults {
    pub shape: &'static str,
    pub rise: f64,
    pub span: f64,
    pub barrels: i32,
    pub length: f64,
    pub n: f64,
    pub ke: f64,
    pub cd: f64,
    pub cw: f64,
    pub road_cw: f64,
    pub road_length: f64,
}
impl J for CulvertDefaults {
    fn j(&self) -> Value {
        crate::jo! {
            "shape" => self.shape, "rise" => self.rise, "span" => self.span, "barrels" => self.barrels,
            "length" => self.length, "n" => self.n, "ke" => self.ke, "cd" => self.cd, "cw" => self.cw,
            "roadCw" => self.road_cw, "roadLength" => self.road_length,
        }
    }
}

/// The bridge placeholders of `STRUCT_DEFAULTS(units).bridge`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BridgeDefaults {
    pub cd: f64,
    pub cw: f64,
    pub cc: f64,
    pub ce: f64,
    pub deck_width: f64,
}
impl J for BridgeDefaults {
    fn j(&self) -> Value {
        crate::jo! {
            "cd" => self.cd, "cw" => self.cw, "cc" => self.cc, "ce" => self.ce, "deckWidth" => self.deck_width,
        }
    }
}

/// `STRUCT_DEFAULTS(units)` → `{ culvert, bridge }`: the placeholders to start from (SI or US).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StructDefaults {
    pub culvert: CulvertDefaults,
    pub bridge: BridgeDefaults,
}
impl J for StructDefaults {
    fn j(&self) -> Value {
        crate::jo! { "culvert" => &self.culvert, "bridge" => &self.bridge }
    }
}

/// `STRUCT_DEFAULTS(units)`: the culvert and bridge placeholders (unknown units read as 'm').
pub fn struct_defaults(units: &str) -> StructDefaults {
    let ft = units == "ft";
    StructDefaults {
        culvert: CulvertDefaults {
            shape: "box",
            rise: if ft { 4.0 } else { 1.2 },
            span: if ft { 6.0 } else { 1.8 },
            barrels: 1,
            length: if ft { 60.0 } else { 18.0 },
            n: 0.013,
            ke: 0.5,
            cd: 0.6,
            cw: if ft { 3.1 } else { 1.7 },
            road_cw: if ft { 3.1 } else { 1.7 },
            road_length: if ft { 100.0 } else { 30.0 },
        },
        bridge: BridgeDefaults { cd: 0.8, cw: if ft { 3.1 } else { 1.7 }, cc: 0.3, ce: 0.5, deck_width: if ft { 30.0 } else { 9.0 } },
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Culvert

/// One barrel's geometry: `D` the rise, `B` the top width (box span or the diameter), the full-barrel area and
/// hydraulic radius, and the flow area / top width at a depth `y`.
#[derive(Clone, Copy, Debug)]
struct Barrel {
    d: f64,
    b: f64,
    full: f64,
    r: f64,
    circle: bool,
}
impl Barrel {
    /// `barrel(c)`: flow area, top width and the full-barrel hydraulic radius of one barrel.
    fn new(c: &Culvert) -> Self {
        let d = c.rise;
        if c.shape == "circle" {
            let r = d / 2.0;
            Barrel { d, b: d, full: std::f64::consts::PI * r * r, r: d / 4.0, circle: true }
        } else {
            let b = c.span;
            Barrel { d, b, full: b * d, r: (b * d) / (2.0 * (b + d)), circle: false }
        }
    }
    /// `area(y)`: the flow area at depth y.
    fn area(&self, y: f64) -> f64 {
        if self.circle {
            if y <= 0.0 {
                0.0
            } else if y >= self.d {
                std::f64::consts::PI * (self.d / 2.0) * (self.d / 2.0)
            } else {
                let r = self.d / 2.0;
                let th = 2.0 * ((r - y) / r).jacos();
                (r * r * (th - th.jsin())) / 2.0
            }
        } else {
            self.b * clamp(y, 0.0, self.d)
        }
    }
    /// `top(y)`: the top width at depth y.
    fn top(&self, y: f64) -> f64 {
        if self.circle {
            if y <= 0.0 || y >= self.d { 0.0 } else { 2.0 * max(0.0, y * (self.d - y)).sqrt() }
        } else if y > 0.0 && y < self.d {
            self.b
        } else {
            0.0
        }
    }
}

/// `barrelCritical(br, qb, g)`: critical depth in one barrel for flow qb (Q²T = gA³; capped at the rise).
fn barrel_critical(br: &Barrel, qb: f64, g: f64) -> f64 {
    let f = |y: f64| qb * qb * br.top(y) - g * pow(br.area(y), 3.0);
    let hi = br.d * 0.999;
    if f(hi) > 0.0 {
        return br.d; // still supercritical at the crown: the barrel runs full
    }
    let r = brent(f, 1e-9 * br.d, hi, 1e-9 * br.d, 200);
    if r.ok { r.x } else { br.d }
}

/// The barrel's headwater at flow qb: the inlet (weir / orifice blend) and outlet (energy) controls and the
/// controlling one (`hwOfBarrelFlow`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct BarrelFlow {
    hw_in: f64,
    hw_out: f64,
    dc: f64,
    v: f64,
    hw: f64,
    control: &'static str,
}

fn hw_of_barrel_flow(c: &Culvert, br: &Barrel, qb: f64, tw: f64, units: &str) -> BarrelFlow {
    let g = g_of(units);
    let k = k_of(units);
    let d = br.d;
    let s0 = (c.inv_up - c.inv_down) / c.length;
    // inlet control
    let hw_w = pow(qb / (c.cw * br.b), 2.0 / 3.0);
    let hw_o = (qb * qb) / (c.cd * c.cd * br.full * br.full * 2.0 * g) + d / 2.0;
    let phi = clamp((hw_o / d - 1.0) / 0.5, 0.0, 1.0);
    let hw_in = (1.0 - phi) * hw_w + phi * hw_o;
    // outlet control
    let dc = barrel_critical(br, qb, g);
    let ho = max(tw, (dc + d) / 2.0);
    let v = qb / br.full;
    let kf = (2.0 * g * c.n * c.n * c.length) / (k * k * pow(br.r, 4.0 / 3.0));
    let hw_out = (1.0 + c.ke + kf) * (v * v) / (2.0 * g) + ho - c.length * s0;
    BarrelFlow { hw_in, hw_out, dc, v, hw: max(hw_in, hw_out), control: if hw_in >= hw_out { "inlet" } else { "outlet" } }
}

/// The headwater of a culvert (`culvertHeadwater`): `{ hw, control, qCulvert, qRoad, hwIn, hwOut, dc, v, flags }`.
#[derive(Clone, Debug, PartialEq)]
pub struct CulvertHeadwater {
    pub hw: f64,
    pub control: &'static str,
    pub q_culvert: f64,
    pub q_road: f64,
    pub hw_in: f64,
    pub hw_out: f64,
    pub dc: f64,
    pub v: f64,
    pub flags: Vec<&'static str>,
}
impl J for CulvertHeadwater {
    fn j(&self) -> Value {
        crate::jo! {
            "hw" => self.hw, "control" => self.control, "qCulvert" => self.q_culvert, "qRoad" => self.q_road,
            "hwIn" => self.hw_in, "hwOut" => self.hw_out, "dc" => self.dc, "v" => self.v, "flags" => &self.flags,
        }
    }
}

/// `culvertHeadwater(c, q, tw, units)`: the culvert's headwater (inlet and outlet control), how the flow splits
/// between the barrels and the road, and the flags (overtop, submerged, fast).
pub fn culvert_headwater(c: &Culvert, q: f64, tw: f64, units: &str) -> CulvertHeadwater {
    let br = Barrel::new(c);
    let nb = i32::max(1, c.barrels) as f64;
    let mut flags: Vec<&'static str> = Vec::new();
    let road_crest = c.road_crest.filter(|x| x.is_finite());
    // water over the road: a weir above the crest
    let road_q = |hw: f64| -> f64 {
        match road_crest {
            Some(crest) => {
                let over = c.inv_up + hw - crest;
                if over > 0.0 { c.road_cw * c.road_length * pow(over, 1.5) } else { 0.0 }
            }
            None => 0.0,
        }
    };
    // barrel flow for a headwater: invert hwOfBarrelFlow by bisection (it grows with the flow)
    let qb_of = |hw: f64| -> f64 {
        let mut lo = 0.0;
        let mut hi = max(1e-6, q / nb);
        let mut i = 0;
        while i < 80 && hw_of_barrel_flow(c, &br, hi, tw, units).hw < hw {
            hi *= 2.0;
            i += 1;
        }
        for _ in 0..70 {
            let m = (lo + hi) / 2.0;
            if hw_of_barrel_flow(c, &br, m, tw, units).hw < hw {
                lo = m;
            } else {
                hi = m;
            }
        }
        (lo + hi) / 2.0
    };
    let total = |hw: f64| -> f64 { nb * qb_of(hw) + road_q(hw) };
    let mut lo = 0.0;
    let mut hi = br.d;
    let mut i = 0;
    while i < 60 && total(hi) < q {
        hi *= 2.0;
        i += 1;
    }
    for _ in 0..60 {
        let m = (lo + hi) / 2.0;
        if total(m) < q {
            lo = m;
        } else {
            hi = m;
        }
    }
    let hw = (lo + hi) / 2.0;
    let q_road = road_q(hw);
    let q_culvert = max(0.0, q - q_road);
    let at = hw_of_barrel_flow(c, &br, q_culvert / nb, tw, units);
    if q_road > 1e-9 {
        flags.push("overtop");
    }
    if hw > 1.5 * br.d {
        flags.push("submerged");
    }
    if at.v > (if units == "ft" { 15.0 } else { 4.5 }) {
        flags.push("fast"); // a typical scour limit: a hint, not a rule
    }
    CulvertHeadwater { hw, control: at.control, q_culvert, q_road, hw_in: at.hw_in, hw_out: at.hw_out, dc: at.dc, v: at.v, flags }
}

// ---------------------------------------------------------------------------------------------------------------
// Bridge

/// `openingSection(secD, b)`: the downstream section clipped to the abutments, piers as areas that carry no flow.
pub fn opening_section(sec_d: &Section, b: &Bridge) -> Section {
    let pts = &sec_d.pts;
    let first_o = pts.first().map(|p| p.o).unwrap_or(0.0);
    let last_o = pts.last().map(|p| p.o).unwrap_or(0.0);
    let lo = max(first_o, b.abut_l);
    let hi = min(last_o, b.abut_r);
    let z_at = |o: f64| -> f64 {
        for i in 1..pts.len() {
            let p0 = pts[i - 1];
            let p1 = pts[i];
            if o <= p1.o + 1e-12 && p1.o > p0.o {
                let f = (o - p0.o) / (p1.o - p0.o);
                return p0.z + f * (p1.z - p0.z);
            }
        }
        pts.last().map(|p| p.z).unwrap_or(0.0)
    };
    let mut new_pts: Vec<OZ> = Vec::new();
    new_pts.push(OZ { o: lo, z: z_at(lo) });
    for p in pts {
        if p.o > lo + 1e-9 && p.o < hi - 1e-9 {
            new_pts.push(*p);
        }
    }
    new_pts.push(OZ { o: hi, z: z_at(hi) });
    let bl = max(lo, min(hi, sec_d.banks[0]));
    let br = max(lo, min(hi, sec_d.banks[1]));
    let banks = if br > bl { [bl, br] } else { [lo, hi] };
    let ineff: Vec<crate::river::Ineff> = b
        .piers
        .iter()
        .map(|p| crate::river::Ineff { o0: max(lo, p.o - p.w / 2.0), o1: min(hi, p.o + p.w / 2.0), trigger: None })
        .filter(|r| r.o1 > r.o0)
        .collect();
    let n: Vec<crate::river::NZ> =
        n_zones_for(sec_d).into_iter().map(|z| crate::river::NZ { o: max(lo, z.o0), n: z.n }).filter(|z| z.o < hi).collect();
    let n = if n.is_empty() { vec![crate::river::NZ { o: lo, n: 0.035 }] } else { n };
    let mut out = sec_d.clone();
    out.id = format!("{}-bridge", sec_d.id);
    out.pts = new_pts;
    out.banks = banks;
    out.n = n;
    out.ineff = ineff;
    out.levees = None;
    out.alpha = None;
    out
}

/// The section state at a water surface: the hydraulics and the velocity head `vh` (`stateAt`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct State {
    h: Hyd,
    ws: f64,
    vh: f64,
}

fn state_at(geo: &Geo, ws: f64, q: f64, units: &str) -> State {
    let h = hydraulics(geo, ws, units);
    let g = g_of(units);
    let vh = if h.a > 0.0 { (h.alpha * q * q) / (2.0 * g * h.a * h.a) } else { f64::INFINITY };
    State { h, ws, vh }
}

/// The upstream answer of a bridge (`bridgeUpstream`): `{ wsU, wsB, egl, mode, qPress, qWeir, choked, flags,
/// openingArea }`.
#[derive(Clone, Debug, PartialEq)]
pub struct BridgeResult {
    pub ws_u: f64,
    pub ws_b: f64,
    pub egl: f64,
    pub mode: &'static str,
    pub q_press: f64,
    pub q_weir: f64,
    pub choked: bool,
    pub flags: Vec<&'static str>,
    pub opening_area: f64,
}
impl J for BridgeResult {
    fn j(&self) -> Value {
        crate::jo! {
            "wsU" => self.ws_u, "wsB" => self.ws_b, "egl" => self.egl, "mode" => self.mode,
            "qPress" => self.q_press, "qWeir" => self.q_weir, "choked" => self.choked, "flags" => &self.flags,
            "openingArea" => self.opening_area,
        }
    }
}

/// `bridgeUpstream(b, secD, secU, q, wsD, units)`: the upstream water surface by the energy method through the
/// opening (stations rsD = secD.rs, rsB = b.rs, rsU = secU.rs), then pressure and weir flow.
pub fn bridge_upstream(b: &Bridge, sec_d: &Section, sec_u: &Section, q: f64, ws_d: f64, units: &str) -> BridgeResult {
    let g = g_of(units);
    let mut flags: Vec<&'static str> = Vec::new();
    let geo_d = geometry(sec_d);
    let geo_u = geometry(sec_u);
    let opening = opening_section(sec_d, b);
    let geo_b = geometry(&opening);
    let dn = state_at(&geo_d, ws_d, q, units);
    let e_d = dn.ws + dn.vh;
    let crit_b = critical_ws(&geo_b, q, units);
    let crit_u = critical_ws(&geo_u, q, units);
    let lb = max(1e-6, b.rs - sec_d.rs);
    let lu = max(1e-6, sec_u.rs - b.rs);
    // opening, from the tailwater (expansion on the way out)
    let f_b = |w: f64| -> f64 {
        let s = state_at(&geo_b, w, q, units);
        let sf = pow(q / (0.5 * (s.h.k + dn.h.k)), 2.0);
        s.ws + s.vh - (e_d + lb * sf + b.ce * max(0.0, s.vh - dn.vh))
    };
    let mut ws_b;
    let mut choked = false;
    if !(f_b(crit_b) < 0.0) {
        ws_b = crit_b;
        choked = true;
        flags.push("choked");
    } else {
        let mut hi = max(crit_b, e_d) + max(1e-3, e_d - geo_b.min_z);
        let mut k = 0;
        while k < 60 && !(f_b(hi) > 0.0) {
            hi = crit_b + (hi - crit_b) * 2.0;
            k += 1;
        }
        let r = brent(&f_b, crit_b, hi, TOL, 200);
        ws_b = if r.ok { r.x } else { crit_b };
        if !r.ok {
            flags.push("noconv");
        }
    }
    let s_b = state_at(&geo_b, ws_b, q, units);
    let e_b = s_b.ws + s_b.vh;
    // upstream section (contraction on the way in)
    let f_u = |w: f64| -> f64 {
        let s = state_at(&geo_u, w, q, units);
        let sf = pow(q / (0.5 * (s.h.k + s_b.h.k)), 2.0);
        s.ws + s.vh - (e_b + lu * sf + b.cc * max(0.0, s_b.vh - s.vh))
    };
    let mut hi = max(crit_u, e_b) + max(1e-3, e_b - geo_u.min_z);
    let mut k = 0;
    while k < 60 && !(f_u(hi) > 0.0) {
        hi = crit_u + (hi - crit_u) * 2.0;
        k += 1;
    }
    let r_u = if f_u(crit_u) < 0.0 { brent(&f_u, crit_u, hi, TOL, 200) } else { Brent { x: crit_u, ok: true, iter: 0 } };
    let mut ws_u = if r_u.ok { r_u.x } else { crit_u };
    let mut mode: &'static str = "low";
    let mut q_press = q;
    let mut q_weir = 0.0;
    if ws_u > b.low_chord {
        // pressure (and weir) flow
        let an = hydraulics(&geo_b, b.low_chord, units).a;
        let zb = geo_b.min_z;
        let z = b.low_chord - zb;
        let lw = match b.weir_length.filter(|x| x.is_finite()) {
            Some(l) => l,
            None => sec_u.pts.last().map(|p| p.o).unwrap_or(0.0) - sec_u.pts.first().map(|p| p.o).unwrap_or(0.0),
        };
        let flow_at2 = |w: f64| -> (f64, f64) {
            let s = state_at(&geo_u, w, q, units);
            let egl = s.ws + s.vh;
            let head = if ws_d >= b.low_chord { egl - ws_d } else { egl - (zb + z / 2.0) };
            let qp = if head > 0.0 { b.cd * an * (2.0 * g * head).sqrt() } else { 0.0 };
            let qw = if egl > b.deck_top { b.cw * lw * pow(egl - b.deck_top, 1.5) } else { 0.0 };
            (qp, qw)
        };
        let f = |w: f64| -> f64 {
            let r = flow_at2(w);
            r.0 + r.1 - q
        };
        let mut top = max(ws_u, b.low_chord) + 1.0;
        let mut k = 0;
        while k < 60 && !(f(top) > 0.0) {
            top = b.low_chord + (top - b.low_chord) * 2.0;
            k += 1;
        }
        let r = if f(b.low_chord) < 0.0 { brent(&f, b.low_chord, top, TOL, 200) } else { Brent { x: b.low_chord, ok: true, iter: 0 } };
        if r.ok && r.x > ws_u {
            ws_u = r.x;
        }
        let fl = flow_at2(ws_u);
        q_press = fl.0;
        q_weir = fl.1;
        mode = if q_weir > 1e-9 { "weir" } else { "pressure" };
        flags.push(if mode == "weir" { "overtop" } else { "pressure" });
        if !r.ok {
            flags.push("noconv");
        }
    }
    let s_u = state_at(&geo_u, ws_u, q, units);
    let opening_area = hydraulics(&geo_b, min(ws_b, b.low_chord), units).a;
    BridgeResult { ws_u, ws_b, egl: s_u.ws + s_u.vh, mode, q_press, q_weir, choked, flags, opening_area }
}

// ---------------------------------------------------------------------------------------------------------------
// A model with structures

/// The section index below a structure (`between(secs, rs)`): the section just below the structure (the last with
/// rs < the structure's rs) when the next section is above it; None when there is no such pair.
fn between(secs: &[&Section], rs: f64) -> Option<usize> {
    let mut d: Option<usize> = None;
    for (i, s) in secs.iter().enumerate() {
        if s.rs < rs {
            d = Some(i);
        }
    }
    let d = d?;
    if d + 1 < secs.len() && secs[d + 1].rs > rs { Some(d) } else { None }
}

/// One structure in a solved profile (`structures` of a `solveStructures` profile).
#[derive(Clone, Debug, PartialEq)]
pub struct StructureResult {
    pub id: String,
    pub kind: &'static str,
    pub rs: f64,
    pub q: f64,
    pub tw: f64,
    pub hw_wse: f64,
    pub control: &'static str,
    pub q_culvert: f64,
    pub q_road: f64,
    pub v: f64,
    pub dc: f64,
    pub flags: Vec<&'static str>,
}
impl J for StructureResult {
    fn j(&self) -> Value {
        crate::jo! {
            "id" => self.id.as_str(), "kind" => self.kind, "rs" => self.rs, "q" => self.q, "tw" => self.tw,
            "hwWse" => self.hw_wse, "control" => self.control, "qCulvert" => self.q_culvert,
            "qRoad" => self.q_road, "v" => self.v, "dc" => self.dc, "flags" => &self.flags,
        }
    }
}

/// A solved flow profile with its structures (`profiles` of `solveStructures`).
#[derive(Clone, Debug, PartialEq)]
pub struct StructProfile {
    pub name: String,
    pub regime: &'static str,
    pub rows: Vec<Row>,
    pub flags: Value,
    pub structures: Vec<StructureResult>,
}
impl J for StructProfile {
    fn j(&self) -> Value {
        crate::jo! {
            "name" => self.name.as_str(), "regime" => self.regime, "rows" => &self.rows,
            "flags" => &self.flags, "structures" => &self.structures,
        }
    }
}

/// The answer of `solveStructures`: `{ units, issues, profiles }`.
#[derive(Clone, Debug, PartialEq)]
pub struct StructuresSolved {
    pub units: &'static str,
    pub issues: Vec<Issue>,
    pub profiles: Vec<StructProfile>,
}
impl J for StructuresSolved {
    fn j(&self) -> Value {
        crate::jo! { "units" => self.units, "issues" => &self.issues, "profiles" => &self.profiles }
    }
}

/// `solveStructures(model)`: standard-step profiles with the structures in the way (subcritical, downstream to
/// upstream). Each reach between structures is solved on its own, the structure carries the water surface up to
/// the next reach, and the profile's rows are the reaches' rows in order.
pub fn solve_structures(model: &River) -> StructuresSolved {
    let units: &'static str = if model.units == "ft" { "ft" } else { "m" };
    let mut issues: Vec<Issue> = Vec::new();
    let mut structs: Vec<&Structure> = model.structures.iter().collect();
    sort_by(&mut structs, |a, b| structure_rs(a) - structure_rs(b));
    let secs = ordered(model);
    let mut profiles: Vec<StructProfile> = Vec::new();
    if !model.regime.is_empty() && model.regime != "sub" {
        issues.push(issue("structsub", None));
    }
    let mut cuts: Vec<(&Structure, usize)> = Vec::new();
    for s in &structs {
        match between(&secs, structure_rs(s)) {
            Some(d) => cuts.push((*s, d)),
            None => issues.push(issue("structplace", Some(structure_id(s)))),
        }
    }
    // sections per reach: reach j = sections between cut j-1 and cut j (downstream first)
    let mut reaches: Vec<Vec<&Section>> = Vec::new();
    let mut from = 0usize;
    for (_, d) in &cuts {
        reaches.push(secs.get(from..=*d).map(|s| s.to_vec()).unwrap_or_default());
        from = d + 1;
    }
    reaches.push(secs.get(from..).map(|s| s.to_vec()).unwrap_or_default());
    if reaches.iter().any(|r| r.len() < 2) {
        issues.push(issue("structreach", None));
        return StructuresSolved { units, issues, profiles: Vec::new() };
    }
    for profile in &model.profiles {
        let mut down = profile.down;
        let mut rows: Vec<Row> = Vec::new();
        let mut out: Vec<StructureResult> = Vec::new();
        for (j, reach) in reaches.iter().enumerate() {
            let mut sub = model.clone();
            sub.regime = "sub";
            sub.sections = reach.iter().map(|s| (*s).clone()).collect();
            sub.structures.clear();
            let mut p = profile.clone();
            p.down = down;
            let res = solve_profile(&sub, &p);
            let d_row = res.rows.last().cloned();
            rows.extend(res.rows.into_iter());
            if j >= cuts.len() {
                break;
            }
            let (s, d) = cuts[j];
            let Some(d_row) = d_row else { continue };
            let (Some(sec_d), Some(sec_u)) = (secs.get(d), secs.get(d + 1)) else { continue };
            let q = flow_at(profile, structure_rs(s));
            let ws_d = d_row.wse;
            let (ws_u, info) = match s {
                Structure::Culvert(c) => {
                    let tw = max(0.0, ws_d - c.inv_down);
                    let r = culvert_headwater(c, q, tw, units);
                    let ws_u = c.inv_up + r.hw;
                    let info = StructureResult {
                        id: c.id.clone(),
                        kind: "culvert",
                        rs: c.rs,
                        q,
                        tw: ws_d,
                        hw_wse: ws_u,
                        control: r.control,
                        q_culvert: r.q_culvert,
                        q_road: r.q_road,
                        v: r.v,
                        dc: r.dc,
                        flags: r.flags,
                    };
                    (ws_u, info)
                }
                Structure::Bridge(b) => {
                    let r = bridge_upstream(b, sec_d, sec_u, q, ws_d, units);
                    let ws_u = r.ws_u;
                    let info = StructureResult {
                        id: b.id.clone(),
                        kind: "bridge",
                        rs: b.rs,
                        q,
                        tw: ws_d,
                        hw_wse: ws_u,
                        control: r.mode,
                        q_culvert: r.q_press,
                        q_road: r.q_weir,
                        v: 0.0,
                        dc: r.ws_b,
                        flags: r.flags,
                    };
                    (ws_u, info)
                }
            };
            out.push(info);
            down = Some(crate::river::Boundary::Ws { wse: ws_u });
        }
        let fl = flag_counts(&rows);
        profiles.push(StructProfile { name: profile.name.clone(), regime: "sub", rows, flags: fl, structures: out });
    }
    StructuresSolved { units, issues, profiles }
}

// ---------------------------------------------------------------------------------------------------------------
// Junctions

/// A reach of a river network: its id, its cleaned river model and the id of the reach it flows into (None = the
/// outlet).
#[derive(Clone, Debug, PartialEq)]
pub struct NetworkReach {
    pub id: String,
    pub model: River,
    pub to: Option<String>,
}
impl J for NetworkReach {
    fn j(&self) -> Value {
        crate::jo! { "id" => self.id.as_str(), "model" => &self.model, "to" => &self.to }
    }
}

/// A network of reaches that join (`solveNetwork`'s input).
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub reaches: Vec<NetworkReach>,
}
impl J for Network {
    fn j(&self) -> Value {
        crate::jo! { "reaches" => &self.reaches }
    }
}

/// A solved flow profile of one reach: the fields of `solveProfile`, plus `structures` only when the reach has
/// structures (the `solveStructures` branch).
#[derive(Clone, Debug, PartialEq)]
pub struct ReachProfile {
    pub name: String,
    pub regime: &'static str,
    pub rows: Vec<Row>,
    pub flags: Value,
    pub structures: Option<Vec<StructureResult>>,
}
impl J for ReachProfile {
    fn j(&self) -> Value {
        let mut o = Obj::new().set("name", self.name.as_str()).set("regime", self.regime).set("rows", &self.rows).set("flags", &self.flags);
        if let Some(s) = &self.structures {
            o.put("structures", s);
        }
        o.done()
    }
}

/// The answer for one reach of a network: `{ units, issues, profiles }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ReachResult {
    pub units: &'static str,
    pub issues: Vec<Issue>,
    pub profiles: Vec<ReachProfile>,
}
impl J for ReachResult {
    fn j(&self) -> Value {
        crate::jo! { "units" => self.units, "issues" => &self.issues, "profiles" => &self.profiles }
    }
}

/// One profile's head at a junction.
#[derive(Clone, Debug, PartialEq)]
pub struct JunctionProfile {
    pub name: String,
    pub q: f64,
    pub wse: f64,
    pub parts: Vec<f64>,
}
impl J for JunctionProfile {
    fn j(&self) -> Value {
        crate::jo! { "name" => self.name.as_str(), "q" => self.q, "wse" => self.wse, "parts" => &self.parts }
    }
}

/// A junction: the reach it flows into (`into`), the reaches that join (`ups`) and each profile's head.
#[derive(Clone, Debug, PartialEq)]
pub struct Junction {
    pub into: String,
    pub ups: Vec<String>,
    pub profiles: Vec<JunctionProfile>,
}
impl J for Junction {
    fn j(&self) -> Value {
        crate::jo! { "into" => self.into.as_str(), "ups" => &self.ups, "profiles" => &self.profiles }
    }
}

/// The answer of `solveNetwork`: `{ order, reaches, junctions, issues }` (`reaches` in the order solved).
#[derive(Clone, Debug, PartialEq)]
pub struct NetworkSolved {
    pub order: Vec<String>,
    pub reaches: Vec<(String, ReachResult)>,
    pub junctions: Vec<Junction>,
    pub issues: Vec<Issue>,
}
impl NetworkSolved {
    /// The answer for one reach id, if it was solved.
    pub fn reach(&self, id: &str) -> Option<&ReachResult> {
        self.reaches.iter().find(|(k, _)| k == id).map(|(_, v)| v)
    }
}
impl J for NetworkSolved {
    fn j(&self) -> Value {
        let mut m = Map::new();
        for (id, res) in &self.reaches {
            m.insert(id.clone(), res.j());
        }
        Obj::new()
            .set("order", &self.order)
            .set("reaches", Value::Object(m))
            .set("junctions", &self.junctions)
            .set("issues", &self.issues)
            .done()
    }
}

/// The flow of profile index `pi` at the head of reach `id` (the sum of the ones joining it).
fn q_of(id: &str, pi: usize, reaches: &[(String, NetworkReach)], kids: &[(String, Vec<String>)]) -> f64 {
    let k = kids.iter().find(|(k, _)| k == id).map(|(_, v)| v.as_slice()).unwrap_or(&[]);
    if !k.is_empty() {
        let mut s = 0.0;
        for c in k {
            s += q_of(c, pi, reaches, kids);
        }
        return s;
    }
    reaches.iter().find(|(rid, _)| rid == id).and_then(|(_, r)| r.model.profiles.get(pi)).map(|p| p.q).unwrap_or(0.0)
}

/// Run one reach of the network: replace each profile's q with the summed flow, clear its changes when reaches
/// join it, solve it (with structures when it has them), record the junction and recurse into the reaches that
/// join it with the head water surface as their downstream boundary.
fn run_reach(
    id: &str,
    downs: &[Option<crate::river::Boundary>],
    reaches: &[(String, NetworkReach)],
    kids: &[(String, Vec<String>)],
    out: &mut Vec<(String, ReachResult)>,
    junctions: &mut Vec<Junction>,
    order: &mut Vec<String>,
) {
    let Some((_, r)) = reaches.iter().find(|(rid, _)| rid == id) else { return };
    let kids_of: Vec<String> = kids.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone()).unwrap_or_default();
    let profiles: Vec<crate::river::Profile> = r
        .model
        .profiles
        .iter()
        .enumerate()
        .map(|(pi, p)| {
            let mut np = p.clone();
            np.q = q_of(id, pi, reaches, kids);
            if !kids_of.is_empty() {
                np.changes.clear();
            }
            np.down = downs.get(pi).copied().flatten();
            np
        })
        .collect();
    let mut m = r.model.clone();
    m.profiles = profiles;
    let has_struct = !m.structures.is_empty();
    let res: ReachResult = if has_struct {
        let s = solve_structures(&m);
        ReachResult {
            units: s.units,
            issues: s.issues,
            profiles: s
                .profiles
                .into_iter()
                .map(|p| ReachProfile { name: p.name, regime: p.regime, rows: p.rows, flags: p.flags, structures: Some(p.structures) })
                .collect(),
        }
    } else {
        let units = m.units;
        let profiles: Vec<ReachProfile> = m
            .profiles
            .iter()
            .map(|p| {
                let sp = solve_profile(&m, p);
                ReachProfile { name: sp.name, regime: sp.regime, rows: sp.rows, flags: sp.flags, structures: None }
            })
            .collect();
        ReachResult { units, issues: Vec::new(), profiles }
    };
    let heads: Vec<Option<Row>> = res.profiles.iter().map(|p| p.rows.last().cloned()).collect();
    out.push((id.to_string(), res));
    order.push(id.to_string());
    if !kids_of.is_empty() {
        let jprofiles: Vec<JunctionProfile> = m
            .profiles
            .iter()
            .enumerate()
            .map(|(pi, mp)| {
                let head = heads.get(pi).cloned().flatten();
                JunctionProfile {
                    name: mp.name.clone(),
                    q: head.as_ref().map(|h| h.q).unwrap_or(0.0),
                    wse: head.as_ref().map(|h| h.wse).unwrap_or(f64::NAN),
                    parts: kids_of.iter().map(|c| q_of(c, pi, reaches, kids)).collect(),
                }
            })
            .collect();
        junctions.push(Junction { into: id.to_string(), ups: kids_of.clone(), profiles: jprofiles });
        for c in &kids_of {
            let downs: Vec<Option<crate::river::Boundary>> =
                heads.iter().map(|h| h.as_ref().map(|r| crate::river::Boundary::Ws { wse: r.wse })).collect();
            run_reach(c, &downs, reaches, kids, out, junctions, order);
        }
    }
}

/// `solveNetwork({ reaches: [{ id, model, to }] })`: reaches that join, a tree flowing to one outlet. Flows add;
/// the water surface at the head of the downstream reach is carried up to the reaches that join it.
pub fn solve_network(net: &Network) -> NetworkSolved {
    // the reaches as a JS Map: last value wins, first insertion position kept
    let mut reaches: Vec<(String, NetworkReach)> = Vec::new();
    for r in &net.reaches {
        if let Some(e) = reaches.iter_mut().find(|(id, _)| *id == r.id) {
            e.1 = r.clone();
        } else {
            reaches.push((r.id.clone(), r.clone()));
        }
    }
    let mut issues: Vec<Issue> = Vec::new();
    let mut kids: Vec<(String, Vec<String>)> = Vec::new();
    for (_, r) in &reaches {
        if let Some(to) = &r.to {
            if !reaches.iter().any(|(id, _)| id == to) {
                issues.push(issue("joinmissing", Some(&r.id)));
                continue;
            }
            match kids.iter_mut().find(|(k, _)| k == to) {
                Some((_, v)) => v.push(r.id.clone()),
                None => kids.push((to.clone(), vec![r.id.clone()])),
            }
        }
    }
    let outlets: Vec<&NetworkReach> = reaches.iter().filter(|(_, r)| r.to.is_none()).map(|(_, r)| r).collect();
    if outlets.len() != 1 {
        issues.push(issue("oneoutlet", None));
    }
    // a cycle never reaches an outlet
    let n_reaches = reaches.len();
    for (_, r) in &reaches {
        let mut x: Option<&NetworkReach> = Some(r);
        let mut n = 0usize;
        while let Some(cur) = x {
            let Some(to) = &cur.to else { break };
            if !(n < n_reaches + 1) {
                break;
            }
            x = reaches.iter().find(|(id, _)| id == to).map(|(_, rr)| rr);
            n += 1;
        }
        if n > n_reaches {
            issues.push(issue("joincycle", Some(&r.id)));
            break;
        }
    }
    if !issues.is_empty() {
        return NetworkSolved { order: Vec::new(), reaches: Vec::new(), junctions: Vec::new(), issues };
    }
    let mut out: Vec<(String, ReachResult)> = Vec::new();
    let mut junctions: Vec<Junction> = Vec::new();
    let mut order: Vec<String> = Vec::new();
    let root = outlets[0];
    let root_id = root.id.clone();
    let root_downs: Vec<Option<crate::river::Boundary>> = root.model.profiles.iter().map(|p| p.down).collect();
    run_reach(&root_id, &root_downs, &reaches, &kids, &mut out, &mut junctions, &mut order);
    NetworkSolved { order, reaches: out, junctions, issues }
}

/// The rivers joined to river `id` through `joinsTo` (both ways, a tree), as `solveNetwork` wants them (`networkOf`).
#[derive(Clone, Debug, PartialEq)]
pub struct NetworkOf {
    pub ids: Vec<String>,
    pub reaches: Vec<NetworkReach>,
    pub issues: Vec<Issue>,
}
impl NetworkOf {
    /// The `solveNetwork` input of this group.
    pub fn network(&self) -> Network {
        Network { reaches: self.reaches.clone() }
    }
}
impl J for NetworkOf {
    fn j(&self) -> Value {
        crate::jo! { "ids" => &self.ids, "reaches" => &self.reaches, "issues" => &self.issues }
    }
}

/// `networkOf(rivers, id)`: the rivers joined to river `id` through `joinsTo` (both ways, a tree), as
/// `solveNetwork` wants them; None when `id` joins nothing and nothing joins it. Every river in the group must
/// have the same number of profiles (profile 1 of each is the same event); the flows of the ones that join are
/// added into the one they join.
pub fn network_of(rivers: &[River], id: &str) -> Option<NetworkOf> {
    // the rivers as a JS Map: last value wins, first insertion position kept
    let mut by: Vec<(&str, &River)> = Vec::new();
    for r in rivers {
        if let Some(e) = by.iter_mut().find(|(k, _)| *k == r.id.as_str()) {
            e.1 = r;
        } else {
            by.push((r.id.as_str(), r));
        }
    }
    if !by.iter().any(|(k, _)| *k == id) {
        return None;
    }
    let mut group: Vec<String> = vec![id.to_string()];
    let mut grew = true;
    while grew {
        grew = false;
        for r in rivers {
            let j: Option<&str> = match &r.joins_to {
                Some(j) if !j.is_empty() && by.iter().any(|(k, _)| *k == j.as_str()) => Some(j.as_str()),
                _ => None,
            };
            if let Some(j) = j {
                let has_r = group.iter().any(|g| g == &r.id);
                let has_j = group.iter().any(|g| g == j);
                if has_r != has_j {
                    if !has_r {
                        group.push(r.id.clone());
                    }
                    if !has_j {
                        group.push(j.to_string());
                    }
                    grew = true;
                }
            }
        }
    }
    if group.len() < 2 {
        return None;
    }
    let mut reaches: Vec<NetworkReach> = Vec::new();
    for rid in &group {
        let Some((_, r)) = by.iter().find(|(k, _)| *k == rid.as_str()) else { continue };
        let to = match &r.joins_to {
            Some(j) if !j.is_empty() && group.iter().any(|g| g == j) => Some(j.clone()),
            _ => None,
        };
        reaches.push(NetworkReach { id: rid.clone(), model: (*r).clone(), to });
    }
    let mut issues: Vec<Issue> = Vec::new();
    let n = reaches.first().map(|r| r.model.profiles.len()).unwrap_or(0);
    for r in &reaches {
        if r.model.profiles.len() != n {
            issues.push(issue("profilecount", Some(&r.id)));
        }
    }
    Some(NetworkOf { ids: group, reaches, issues })
}
