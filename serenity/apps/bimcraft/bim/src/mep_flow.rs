//! mep/flow.js — sizing and pressure drop for supply pipes (fixture units) and duct networks (0.8 round 2; the
//! JavaScript 0.14.0 `app/mep/flow.js`). DOM-free, SI inside (m, m³/s, Pa): Darcy–Weisbach/Colebrook or
//! Hazen–Williams, fitting loss coefficients, Hunter-curve demand, equal-friction or velocity duct sizing.
//! Every default (K values, roughness, C factors, velocity limits, curves) is a labelled default for professional review.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]

use std::collections::BTreeMap;

use crate::js::{max, min};
use crate::mep_network::{Graph, Tree, accumulate, build_tree, path_to};
use crate::mep_sizing::{RHO as AIR_RHO, colebrook, roughness, round_loss, section_loss};

pub const G: f64 = 9.80665;
pub const WATER_RHO: f64 = 998.2;
pub const WATER_NU: f64 = 1.004e-6;
pub const GPM: f64 = 0.003785411784 / 60.0;
pub const KPA_PSI: f64 = 6.894757;

/// Hazen–Williams C by material (labelled defaults; default 130).
pub fn hw_c(mat: &str) -> f64 {
    match mat {
        "copper" => 140.0,
        "steel" => 120.0,
        "pvc" => 150.0,
        "pex" => 150.0,
        "acr" => 140.0,
        _ => 130.0,
    }
}

/// Hazen–Williams friction loss, Pa/m, for Q (m³/s) in D (m).
pub fn hazen_williams(q: f64, d: f64, c: f64) -> f64 {
    if !(q > 0.0) || !(d > 0.0) {
        return 0.0;
    }
    (10.67 * q.powf(1.852) / (c.powf(1.852) * d.powf(4.871))) * WATER_RHO * G
}

/// Darcy–Weisbach friction loss for water, Pa/m (eps in m).
pub fn darcy_water(q: f64, d: f64, eps: f64) -> f64 {
    if !(q > 0.0) || !(d > 0.0) {
        return 0.0;
    }
    let v = q / (std::f64::consts::PI * d * d / 4.0);
    let re = v * d / WATER_NU;
    (colebrook(re, eps / d) / d) * WATER_RHO * v * v / 2.0
}

pub fn velocity(q: f64, d: f64) -> f64 {
    if d > 0.0 { q / (std::f64::consts::PI * d * d / 4.0) } else { 0.0 }
}

/// A fixture-units → flow curve (`points` [fu, gpm|lps]).
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    pub key: Option<String>,
    pub label: String,
    /// "gpm" or "lps"
    pub unit: String,
    pub example: bool,
    pub points: Vec<[f64; 2]>,
}

pub fn default_curve() -> Curve {
    Curve {
        key: Some("example".into()),
        label: "Example curve (shape of Hunter 1940, flush tanks) — not a code table; type yours".into(),
        unit: "gpm".into(),
        example: true,
        points: vec![
            [1.0, 3.0],
            [2.0, 5.0],
            [3.0, 6.5],
            [5.0, 9.4],
            [10.0, 14.6],
            [20.0, 19.6],
            [40.0, 26.3],
            [60.0, 32.0],
            [100.0, 43.5],
            [200.0, 65.0],
        ],
    }
}

pub fn hunter_1940_valves() -> Curve {
    Curve {
        key: Some("hunter-1940-valves".into()),
        label: "Hunter 1940, curve 1 (flush valves): NBS BMS65 Table 9, 10 fixture units a valve".into(),
        unit: "gpm".into(),
        example: false,
        points: vec![
            [20.0, 36.0],
            [40.0, 47.0],
            [80.0, 64.0],
            [120.0, 70.0],
            [160.0, 82.0],
            [240.0, 98.0],
            [400.0, 125.0],
            [500.0, 140.0],
            [800.0, 182.0],
            [1000.0, 205.0],
            [1500.0, 269.0],
            [2000.0, 327.0],
            [3000.0, 435.0],
        ],
    }
}

pub fn curves() -> [Curve; 2] {
    [default_curve(), hunter_1940_valves()]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurveError {
    pub error: &'static str,
    pub line: Option<usize>,
}

fn parse_num(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(f64::NAN)
}

/// `cleanCurve(c)`: positive points sorted by units, strictly rising units and never falling demand; at least two.
pub fn clean_curve(c: Option<&Curve>) -> Option<Curve> {
    let c = c?;
    let mut pts: Vec<[f64; 2]> =
        c.points.iter().map(|p| [p[0], p[1]]).filter(|p| p[0].is_finite() && p[1].is_finite() && p[0] > 0.0 && p[1] > 0.0).collect();
    pts.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
    for i in 1..pts.len() {
        let (Some(a), Some(b)) = (pts.get(i - 1), pts.get(i)) else { continue };
        if a[0] == b[0] || b[1] < a[1] {
            return None;
        }
    }
    if pts.len() < 2 {
        return None;
    }
    Some(Curve {
        key: c.key.clone().filter(|k| k == "example" || k == "hunter-1940-valves"),
        label: {
            let l = if c.label.is_empty() { "Typed curve".to_string() } else { c.label.clone() };
            l.chars().take(120).collect()
        },
        unit: if c.unit == "lps" { "lps".into() } else { "gpm".into() },
        example: c.example,
        points: pts,
    })
}

/// `parseCurveText(text, unit, label)`: one "fixture units, flow" pair a line; blank/#/letter lines skipped.
pub fn parse_curve_text(text: &str, unit: &str, label: &str) -> Result<Curve, CurveError> {
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let rx = regex::Regex::new(r"^([\d.]+)\s*[,;\t ]\s*([\d.]+)\s*$").ok();
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    for (i, raw) in lines.iter().take(200).enumerate() {
        let s = raw.trim();
        if s.is_empty() || s.starts_with('#') || s.starts_with('/') || s.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        let caps = rx.as_ref().and_then(|r| r.captures(s));
        let Some(c) = caps else { return Err(CurveError { error: "calc.curve.line", line: Some(i + 1) }) };
        let x = c.get(1).map_or(f64::NAN, |m| parse_num(m.as_str()));
        let y = c.get(2).map_or(f64::NAN, |m| parse_num(m.as_str()));
        pts.push([x, y]);
    }
    if pts.len() < 2 {
        return Err(CurveError { error: "calc.curve.few", line: None });
    }
    let c = Curve { key: None, label: label.to_string(), unit: unit.to_string(), example: false, points: pts };
    clean_curve(Some(&c)).ok_or(CurveError { error: "calc.curve.order", line: None })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Demand {
    /// m³/s
    pub q: f64,
    pub beyond: bool,
}

/// `demandFor(fu, curve)`: log–log interpolation; below the first point in proportion; above the last by its slope.
pub fn demand_for(fu: f64, curve: &Curve) -> Demand {
    let c = clean_curve(Some(curve)).unwrap_or_else(default_curve);
    let k = if c.unit == "lps" { 0.001 } else { GPM };
    if !(fu > 0.0) {
        return Demand { q: 0.0, beyond: false };
    }
    let (Some(&p0), Some(&p_first)) = (c.points.first(), c.points.first()) else { return Demand { q: 0.0, beyond: false } };
    let _ = p_first;
    if fu <= p0[0] {
        return Demand { q: p0[1] * k * (fu / p0[0]), beyond: false };
    }
    let found = c.points.iter().position(|p| p[0] >= fu);
    let beyond = found.is_none();
    let i = found.unwrap_or_else(|| c.points.len().saturating_sub(1));
    let Some(x1) = c.points.get(i) else { return Demand { q: 0.0, beyond } };
    let Some(x0) = i.checked_sub(1).and_then(|j| c.points.get(j)) else { return Demand { q: 0.0, beyond } };
    let s = (x1[1] / x0[1]).ln() / (x1[0] / x0[0]).ln();
    Demand { q: x0[1] * (fu / x0[0]).powf(s) * k, beyond }
}

pub fn pipe_k(kind: &str) -> f64 {
    match kind {
        "elbow90" => 0.9,
        "tee_run" => 0.6,
        "tee_branch" => 1.8,
        "gate" => 0.2,
        "ball" => 0.1,
        "globe" => 10.0,
        "check" => 2.5,
        "reducer" => 0.3,
        _ => 0.0,
    }
}

fn duct_c(kind: &str, over: Option<&BTreeMap<String, f64>>) -> f64 {
    if let Some(v) = over.and_then(|m| m.get(kind)) {
        return *v;
    }
    match kind {
        "elbow90" => 0.25,
        "elbow90_round" => 0.2,
        "tee_run" => 0.1,
        "tee_branch" => 0.8,
        "transition" => 0.15,
        _ => 0.0,
    }
}

/// Water-supply fixture units per fixture kind (labelled example defaults).
pub fn default_wsfu(kind: &str) -> f64 {
    match kind {
        "wc" => 2.5,
        "lav" => 1.0,
        "sink" => 1.5,
        "shower" => 2.0,
        "laundry" => 4.0,
        "bath" => 4.0,
        "dishwasher" => 1.5,
        _ => 0.0,
    }
}

fn bend_k(k90: f64, deg: f64) -> f64 {
    k90 * min(1.5, max(0.0, deg / 90.0))
}

fn fitting_loss_pipe(seg: &crate::mep_network::Seg, v: f64, rho: f64, branch_of: Option<&str>) -> f64 {
    let mut k = 0.0;
    for a in &seg.bends {
        if *a > 15.0 {
            k += bend_k(pipe_k("elbow90"), *a);
        }
    }
    for val in &seg.valves {
        k += pipe_k(val);
    }
    if let Some(b) = branch_of {
        k += if b == "branch" { pipe_k("tee_branch") } else { pipe_k("tee_run") };
    }
    k * rho * v * v / 2.0
}

fn fitting_loss_duct(
    seg: &crate::mep_network::Seg,
    v: f64,
    rho: f64,
    over: Option<&BTreeMap<String, f64>>,
    round: bool,
    branch_of: Option<&str>,
) -> f64 {
    let mut k = 0.0;
    for a in &seg.bends {
        if *a > 15.0 {
            k += bend_k(if round { duct_c("elbow90_round", over) } else { duct_c("elbow90", over) }, *a);
        }
    }
    for val in &seg.valves {
        k += duct_c(val, over);
    }
    if let Some(b) = branch_of {
        k += if b == "branch" { duct_c("tee_branch", over) } else { duct_c("tee_run", over) };
    }
    k * rho * v * v / 2.0
}

/// For each segment: "run" | "branch" — at a junction the child carrying the most is the run.
fn junctions(tree: &Tree, flow: &BTreeMap<String, f64>) -> BTreeMap<String, &'static str> {
    let mut out: BTreeMap<String, &'static str> = BTreeMap::new();
    for (node, kids) in &tree.children {
        let _ = node;
        if kids.len() < 2 {
            continue;
        }
        let mut big = kids.first().cloned().unwrap_or_default();
        for id in kids {
            let f = flow.get(id).copied().unwrap_or(0.0);
            if f > flow.get(&big).copied().unwrap_or(0.0) {
                big = id.clone();
            }
        }
        for id in kids {
            out.insert(id.clone(), if *id == big { "run" } else { "branch" });
        }
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PipeSize {
    pub key: String,
    pub id_mm: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PipeRunAttrs {
    pub mat: String,
    pub id_mm: f64,
    pub od: f64,
    pub sizes: Vec<PipeSize>,
    pub label: String,
    pub eps_mm: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PipeLoad {
    pub key: String,
    pub node: String,
    pub fu: f64,
    pub lps: Option<f64>,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PipeOpts {
    pub vmax: f64,
    pub rate_max: f64,
    pub c: Option<BTreeMap<String, f64>>,
    pub avail_kpa: Option<f64>,
    pub min_kpa: Option<f64>,
}

impl PipeOpts {
    pub fn new() -> PipeOpts {
        PipeOpts { vmax: 2.4, rate_max: 0.0, c: None, avail_kpa: None, min_kpa: None }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeSegOut {
    pub id: String,
    pub run: String,
    pub a: String,
    pub b: String,
    pub length: f64,
    pub dz: f64,
    pub fu: f64,
    pub flow: f64,
    pub v: f64,
    pub rate: f64,
    pub c: f64,
    pub d: f64,
    pub method: &'static str,
    pub eps_mm: Option<f64>,
    pub friction: f64,
    pub fittings: f64,
    pub static_p: f64,
    pub dp: f64,
    pub size: String,
    pub need: Option<String>,
    pub need_mm: Option<f64>,
    pub status: &'static str,
    pub beyond: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeLoadOut {
    pub key: String,
    pub node: String,
    pub label: String,
    pub reached: bool,
    pub path: Vec<String>,
    pub dp_kpa: Option<f64>,
    pub left_kpa: Option<f64>,
    pub short: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeAnalysis {
    pub tree: Tree,
    pub segs: Vec<PipeSegOut>,
    pub loads: Vec<PipeLoadOut>,
    pub worst: Option<usize>,
    pub cycles: Vec<String>,
    pub unreached: Vec<String>,
    pub curve: Curve,
}

/// `analyzePipes({ graph, source, loads, runAttrs, curve, opts })`
pub fn analyze_pipes(
    graph: &Graph,
    source: &str,
    loads: &[PipeLoad],
    run_attrs: &BTreeMap<String, PipeRunAttrs>,
    curve: &Curve,
    opts: &PipeOpts,
) -> PipeAnalysis {
    let o = if opts == &PipeOpts::default() { PipeOpts::new() } else { opts.clone() };
    let tree = build_tree(&graph.segs, source);
    let mut fu_at: BTreeMap<String, f64> = BTreeMap::new();
    let mut fixed_at: BTreeMap<String, f64> = BTreeMap::new();
    for l in loads {
        if l.fu > 0.0 {
            *fu_at.entry(l.node.clone()).or_insert(0.0) += l.fu;
        }
        if let Some(lps) = l.lps.filter(|v| *v > 0.0) {
            *fixed_at.entry(l.node.clone()).or_insert(0.0) += lps / 1000.0;
        }
    }
    let fu = accumulate(&tree, &fu_at);
    let fixed = accumulate(&tree, &fixed_at);
    let mut flow: BTreeMap<String, f64> = BTreeMap::new();
    let mut beyond: Vec<String> = Vec::new();
    for id in &tree.order {
        let d = demand_for(fu.get(id).copied().unwrap_or(0.0), curve);
        flow.insert(id.clone(), d.q + fixed.get(id).copied().unwrap_or(0.0));
        if d.beyond {
            beyond.push(id.clone());
        }
    }
    let jn = junctions(&tree, &flow);
    let mut segs_map: BTreeMap<String, PipeSegOut> = BTreeMap::new();
    for id in &tree.order {
        let Some(s) = tree.seg_of.get(id) else { continue };
        let a = run_attrs.get(&s.run).cloned().unwrap_or_default();
        let q = flow.get(id).copied().unwrap_or(0.0);
        let c = o.c.as_ref().and_then(|m| m.get(&a.mat)).copied().unwrap_or_else(|| hw_c(&a.mat));
        let d = if a.id_mm > 0.0 { a.id_mm } else { 0.0 } / 1000.0;
        let eps = a.eps_mm.filter(|e| e.is_finite()).map(|e| e / 1000.0);
        let rate_of = |qq: f64, dd: f64| if let Some(e) = eps { darcy_water(qq, dd, e) } else { hazen_williams(qq, dd, c) };
        let v = velocity(q, d);
        let rate = rate_of(q, d);
        let mut need: Option<&PipeSize> = None;
        for z in &a.sizes {
            let zd = z.id_mm / 1000.0;
            if velocity(q, zd) <= o.vmax + 1e-9 && (!(o.rate_max > 0.0) || rate_of(q, zd) / 1000.0 <= o.rate_max + 1e-12) {
                need = Some(z);
                break;
            }
        }
        let fit = if d > 0.0 { fitting_loss_pipe(s, v, WATER_RHO, jn.get(id).copied()) } else { 0.0 };
        let dp = rate * s.length + fit + WATER_RHO * G * s.dz;
        let status = if !(d > 0.0) {
            "nosize"
        } else if need.is_none() {
            "toobig"
        } else if need.is_some_and(|z| z.id_mm > a.id_mm + 1e-9) {
            "small"
        } else {
            "ok"
        };
        segs_map.insert(
            id.clone(),
            PipeSegOut {
                id: id.clone(),
                run: s.run.clone(),
                a: s.a.clone(),
                b: s.b.clone(),
                length: s.length,
                dz: s.dz,
                fu: fu.get(id).copied().unwrap_or(0.0),
                flow: q,
                v,
                rate,
                c,
                d,
                method: if eps.is_some() { "darcy" } else { "hazen-williams" },
                eps_mm: if eps.is_some() { a.eps_mm } else { None },
                friction: rate * s.length,
                fittings: fit,
                static_p: WATER_RHO * G * s.dz,
                dp,
                size: a.label.clone(),
                need: need.map(|z| z.key.clone()),
                need_mm: need.map(|z| z.id_mm),
                status,
                beyond: beyond.contains(id),
            },
        );
    }
    let mut out: Vec<PipeLoadOut> = Vec::new();
    let mut worst: Option<usize> = None;
    for l in loads {
        let path = path_to(&tree, &l.node);
        if path.is_empty() && l.node != source {
            out.push(PipeLoadOut {
                key: l.key.clone(),
                node: l.node.clone(),
                label: l.label.clone(),
                reached: false,
                path,
                dp_kpa: None,
                left_kpa: None,
                short: false,
            });
            continue;
        }
        let mut dp = 0.0;
        for id in &path {
            dp += segs_map.get(id).map_or(0.0, |s| s.dp);
        }
        let left = o.avail_kpa.map(|a| a - dp / 1000.0);
        let short = match (o.min_kpa, left) {
            (Some(m), Some(l)) => l < m,
            _ => false,
        };
        let idx = out.len();
        if worst.is_none_or(|w| out.get(w).and_then(|x| x.dp_kpa).unwrap_or(f64::NEG_INFINITY) < dp / 1000.0) {
            worst = Some(idx);
        }
        out.push(PipeLoadOut {
            key: l.key.clone(),
            node: l.node.clone(),
            label: l.label.clone(),
            reached: true,
            path,
            dp_kpa: Some(dp / 1000.0),
            left_kpa: left,
            short,
        });
    }
    let segs: Vec<PipeSegOut> = tree.order.iter().filter_map(|id| segs_map.remove(id)).collect();
    let cycles = tree.cycles.clone();
    let unreached = tree.unreached.clone();
    PipeAnalysis { tree, segs, loads: out, worst, cycles, unreached, curve: clean_curve(Some(curve)).unwrap_or_else(default_curve) }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DuctRunAttrs {
    pub shape: String,
    pub w_mm: f64,
    pub h_mm: f64,
    pub mat: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Terminal {
    pub key: String,
    pub node: String,
    pub lps: f64,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DuctOpts {
    /// "friction" | "velocity"
    pub method: String,
    pub rate: f64,
    pub vmax: f64,
    pub equip_dp: f64,
    pub c: Option<BTreeMap<String, f64>>,
    pub max_aspect: f64,
}

impl DuctOpts {
    pub fn new() -> DuctOpts {
        DuctOpts { method: "friction".into(), rate: 0.8, vmax: 7.5, equip_dp: 0.0, c: None, max_aspect: 4.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuctSegOut {
    pub id: String,
    pub run: String,
    pub a: String,
    pub b: String,
    pub length: f64,
    pub flow: f64,
    pub v: f64,
    pub rate: f64,
    pub de: f64,
    pub friction: f64,
    pub fittings: f64,
    pub dp: f64,
    pub size: String,
    pub need_de_mm: Option<f64>,
    pub aspect: f64,
    pub status: &'static str,
    pub aspect_high: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuctTermOut {
    pub key: String,
    pub node: String,
    pub label: String,
    pub reached: bool,
    pub path: Vec<String>,
    pub dp: Option<f64>,
    pub damper_pa: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuctAnalysis {
    pub tree: Tree,
    pub segs: Vec<DuctSegOut>,
    pub terminals: Vec<DuctTermOut>,
    pub critical: Option<usize>,
    pub fan_pa: f64,
    pub cycles: Vec<String>,
    pub unreached: Vec<String>,
}

fn diameter_at_rate(q: f64, rate: f64, eps: f64) -> Option<f64> {
    let mut lo = (0.01_f64).ln();
    let mut hi = (5_f64).ln();
    if round_loss(q, 5.0, eps).rate > rate {
        return None;
    }
    for _ in 0..100 {
        let m = (lo + hi) / 2.0;
        if round_loss(q, m.exp(), eps).rate > rate {
            lo = m;
        } else {
            hi = m;
        }
    }
    Some(hi.exp())
}

/// `analyzeDucts({ graph, source, terminals, runAttrs, opts })`
pub fn analyze_ducts(
    graph: &Graph,
    source: &str,
    terminals: &[Terminal],
    run_attrs: &BTreeMap<String, DuctRunAttrs>,
    opts: &DuctOpts,
) -> DuctAnalysis {
    let o = if opts == &DuctOpts::default() { DuctOpts::new() } else { opts.clone() };
    let tree = build_tree(&graph.segs, source);
    let mut load_at: BTreeMap<String, f64> = BTreeMap::new();
    for t in terminals {
        *load_at.entry(t.node.clone()).or_insert(0.0) += t.lps / 1000.0;
    }
    let flow = accumulate(&tree, &load_at);
    let jn = junctions(&tree, &flow);
    let mut segs_map: BTreeMap<String, DuctSegOut> = BTreeMap::new();
    for id in &tree.order {
        let Some(s) = tree.seg_of.get(id) else { continue };
        let a = run_attrs.get(&s.run).cloned().unwrap_or_default();
        let q = flow.get(id).copied().unwrap_or(0.0);
        let mat = if a.mat.is_empty() { "galv".to_string() } else { a.mat.clone() };
        let w = if a.w_mm > 0.0 { a.w_mm } else { 0.0 } / 1000.0;
        let h = if a.shape == "round" {
            a.w_mm
        } else if a.h_mm > 0.0 {
            a.h_mm
        } else {
            0.0
        } / 1000.0;
        let (mut v, mut rate, mut de) = (0.0, 0.0, 0.0);
        if w > 0.0 && h > 0.0 && q > 0.0 {
            let shape = if a.shape.is_empty() { "rect" } else { a.shape.as_str() };
            let l = section_loss(q * 1000.0, shape, w * 1000.0, h * 1000.0, "mm", &mat);
            v = l.v;
            rate = l.rate;
            de = l.de / 1000.0;
        }
        let round = a.shape == "round";
        let fit = if v > 0.0 { fitting_loss_duct(s, v, AIR_RHO, o.c.as_ref(), round, jn.get(id).copied()) } else { 0.0 };
        let need_de = if q > 0.0 {
            if o.method == "velocity" {
                Some((4.0 * q / (std::f64::consts::PI * o.vmax)).sqrt())
            } else {
                diameter_at_rate(q, o.rate, roughness(&mat))
            }
        } else {
            None
        };
        let aspect = if round || !(w > 0.0 && h > 0.0) { 1.0 } else { max(w, h) / min(w, h) };
        let dp = rate * s.length + fit;
        let status = if !(w > 0.0) {
            "nosize"
        } else if q <= 0.0 {
            "noflow"
        } else if need_de.is_some_and(|n| de < n * 0.98) {
            "small"
        } else if if o.method == "velocity" { v > o.vmax * 1.02 } else { rate > o.rate * 1.1 } {
            "fast"
        } else {
            "ok"
        };
        segs_map.insert(
            id.clone(),
            DuctSegOut {
                id: id.clone(),
                run: s.run.clone(),
                a: s.a.clone(),
                b: s.b.clone(),
                length: s.length,
                flow: q,
                v,
                rate,
                de,
                friction: rate * s.length,
                fittings: fit,
                dp,
                size: a.label.clone(),
                need_de_mm: need_de.map(|n| n * 1000.0),
                aspect,
                status,
                aspect_high: aspect > o.max_aspect,
            },
        );
    }
    let mut res: Vec<DuctTermOut> = Vec::new();
    for t in terminals {
        let path = path_to(&tree, &t.node);
        if path.is_empty() && t.node != source {
            res.push(DuctTermOut {
                key: t.key.clone(),
                node: t.node.clone(),
                label: t.label.clone(),
                reached: false,
                path,
                dp: None,
                damper_pa: None,
            });
            continue;
        }
        let mut dp = 0.0;
        for id in &path {
            dp += segs_map.get(id).map_or(0.0, |s| s.dp);
        }
        res.push(DuctTermOut {
            key: t.key.clone(),
            node: t.node.clone(),
            label: t.label.clone(),
            reached: true,
            path,
            dp: Some(dp),
            damper_pa: None,
        });
    }
    let mut crit: Option<usize> = None;
    for (i, r) in res.iter().enumerate() {
        if r.reached && crit.is_none_or(|c| res.get(c).and_then(|x| x.dp).unwrap_or(f64::NEG_INFINITY) < r.dp.unwrap_or(f64::NEG_INFINITY))
        {
            crit = Some(i);
        }
    }
    if let Some(c) = crit {
        let cdp = res.get(c).and_then(|x| x.dp).unwrap_or(0.0);
        for r in &mut res {
            if r.reached {
                r.damper_pa = r.dp.map(|d| cdp - d);
            }
        }
    }
    let fan_pa = crit.and_then(|c| res.get(c)).and_then(|r| r.dp).map_or(0.0, |d| d + o.equip_dp);
    let segs: Vec<DuctSegOut> = tree.order.iter().filter_map(|id| segs_map.remove(id)).collect();
    let cycles = tree.cycles.clone();
    let unreached = tree.unreached.clone();
    DuctAnalysis { tree, segs, terminals: res, critical: crit, fan_pa, cycles, unreached }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mep_network::{PointIn, RunIn, graph_from_runs};

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9, "{a} != {b}");
    }

    fn graph() -> Graph {
        let runs = vec![
            RunIn { id: "M".into(), verts: vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]], valves: Vec::new() },
            RunIn { id: "B".into(), verts: vec![[4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]], valves: Vec::new() },
        ];
        let pts = vec![
            PointIn { key: "src".into(), p: [0.0, 0.0, 0.0] },
            PointIn { key: "f1".into(), p: [10000.0, 0.0, 0.0] },
            PointIn { key: "f2".into(), p: [4000.0, 3000.0, 0.0] },
        ];
        graph_from_runs(&runs, &pts, 40.0)
    }

    #[test]
    fn friction_curves_and_pipes_as_the_js() {
        near(hazen_williams(0.01, 0.05, 130.0), 5460.050769377902);
        near(darcy_water(0.01, 0.05, 0.0000015), 3938.828510484858);
        near(velocity(0.01, 0.05), 5.09295817894065);
        let c = clean_curve(Some(&Curve {
            key: None,
            label: "T".into(),
            unit: "gpm".into(),
            example: false,
            points: vec![[10.0, 20.0], [1.0, 3.0], [2.0, 5.0]],
        }))
        .unwrap();
        assert_eq!(c.points, vec![[1.0, 3.0], [2.0, 5.0], [10.0, 20.0]]);
        assert_eq!(demand_for(60.0, &default_curve()).q, 0.0020188862848);
        assert_eq!(demand_for(3.0, &default_curve()).q, 0.0004100862766);
        let d = demand_for(0.0, &default_curve());
        assert_eq!((d.q, d.beyond), (0.0, false));
        let parsed = parse_curve_text("1, 3\n2, 5\n", "gpm", "Typed table").unwrap();
        assert_eq!(parsed.points, vec![[1.0, 3.0], [2.0, 5.0]]);
        assert_eq!(parse_curve_text("x\n1, 5\n", "gpm", "T").unwrap_err().error, "calc.curve.few");
        assert_eq!(parse_curve_text("1,3\n1,5\n", "gpm", "T").unwrap_err().error, "calc.curve.order");
        assert_eq!(parse_curve_text("1,2\n1;2;3\n", "gpm", "T").unwrap_err(), CurveError { error: "calc.curve.line", line: Some(2) });

        let g = graph();
        let n = |k: &str| g.node_of.get(k).cloned().unwrap_or_default();
        let attrs = BTreeMap::from([
            (
                "M".to_string(),
                PipeRunAttrs {
                    mat: "copper".into(),
                    id_mm: 40.0,
                    od: 50.0,
                    sizes: vec![
                        PipeSize { key: "1".into(), id_mm: 32.0 },
                        PipeSize { key: "2".into(), id_mm: 40.0 },
                        PipeSize { key: "3".into(), id_mm: 50.0 },
                    ],
                    label: "DN40".into(),
                    eps_mm: None,
                },
            ),
            (
                "B".to_string(),
                PipeRunAttrs {
                    mat: "copper".into(),
                    id_mm: 25.0,
                    od: 32.0,
                    sizes: vec![
                        PipeSize { key: "1".into(), id_mm: 20.0 },
                        PipeSize { key: "2".into(), id_mm: 25.0 },
                        PipeSize { key: "3".into(), id_mm: 32.0 },
                    ],
                    label: "DN25".into(),
                    eps_mm: None,
                },
            ),
        ]);
        let loads = vec![
            PipeLoad { key: "bath".into(), node: n("f2"), fu: 8.0, lps: None, label: "Bath".into() },
            PipeLoad { key: "fixed".into(), node: n("f1"), fu: 0.0, lps: Some(0.2), label: "Fixed".into() },
        ];
        let p = analyze_pipes(
            &g,
            &n("src"),
            &loads,
            &attrs,
            &default_curve(),
            &PipeOpts { avail_kpa: Some(300.0), min_kpa: Some(50.0), ..PipeOpts::new() },
        );
        assert_eq!(p.segs.len(), 3);
        let s0 = &p.segs[0];
        assert_eq!((s0.run.as_str(), s0.fu, s0.status, s0.need.as_deref(), s0.beyond), ("M", 8.0, "ok", Some("1"), false));
        near(s0.flow, 0.0009993813919443482);
        near(s0.v, 0.7952824428100094);
        near(s0.rate, 198.21732549756405);
        near(s0.dp, 792.8693019902562);
        assert_eq!(s0.method, "hazen-williams");
        let s1 = &p.segs[1];
        assert_eq!((s1.run.as_str(), s1.fu), ("M", 0.0));
        near(s1.flow, 0.0002);
        near(s1.fittings, 22.75623124015085);
        let s2 = &p.segs[2];
        near(s2.flow, 0.0007993813919443482);
        near(s2.v, 1.628486399278372);
        near(s2.fittings, 794.1583230959685);
        assert_eq!((s2.status, s2.need.as_deref()), ("ok", Some("2")));
        near(s2.dp, 4675.031787548511);
        let bath = p.loads.iter().find(|l| l.key == "bath").unwrap();
        assert!(bath.reached && !bath.short);
        near(bath.dp_kpa.unwrap(), 5.467901089538767);
        near(bath.left_kpa.unwrap(), 294.53209891046123);
        assert_eq!(bath.path, vec!["M:0", "B:0"]);
        let fixed = p.loads.iter().find(|l| l.key == "fixed").unwrap();
        near(fixed.dp_kpa.unwrap(), 0.8760618686775448);
        assert_eq!(p.worst.and_then(|i| p.loads.get(i)).map(|l| l.key.as_str()), Some("bath"));
    }

    #[test]
    fn ducts_as_the_js() {
        let g = graph();
        let n = |k: &str| g.node_of.get(k).cloned().unwrap_or_default();
        let attrs = BTreeMap::from([
            ("M".to_string(), DuctRunAttrs { shape: "rect".into(), w_mm: 400.0, h_mm: 300.0, mat: "galv".into(), label: "400x300".into() }),
            ("B".to_string(), DuctRunAttrs { shape: "round".into(), w_mm: 250.0, h_mm: 0.0, mat: "galv".into(), label: "DN250".into() }),
        ]);
        let terms = vec![
            Terminal { key: "t2".into(), node: n("f2"), lps: 100.0, label: "Room 2".into() },
            Terminal { key: "t1".into(), node: n("f1"), lps: 50.0, label: "Room 1".into() },
        ];
        let d = analyze_ducts(&g, &n("src"), &terms, &attrs, &DuctOpts::new());
        assert_eq!(d.segs.len(), 3);
        let s0 = &d.segs[0];
        assert_eq!((s0.run.as_str(), s0.status, s0.aspect_high), ("M", "ok", false));
        near(s0.flow, 0.15);
        near(s0.v, 1.2500000000000002);
        near(s0.rate, 0.06729602541389705);
        near(s0.de, 0.3777088154663357);
        near(s0.dp, 0.2691841016555882);
        near(s0.need_de_mm.unwrap(), 226.70190990285272);
        near(s0.aspect, 1.3333333333333335);
        let s1 = &d.segs[1];
        near(s1.flow, 0.05);
        near(s1.dp, 0.14147715038873251);
        near(s1.need_de_mm.unwrap(), 150.54606279004693);
        let s2 = &d.segs[2];
        near(s2.flow, 0.1);
        near(s2.v, 2.0371832715762603);
        near(s2.dp, 0.9650408356184661);
        near(s2.need_de_mm.unwrap(), 194.85640559928083);
        let t2 = d.terminals.iter().find(|t| t.key == "t2").unwrap();
        near(t2.dp.unwrap(), 1.2342249372740544);
        near(t2.damper_pa.unwrap(), 0.0);
        let t1 = d.terminals.iter().find(|t| t.key == "t1").unwrap();
        near(t1.dp.unwrap(), 0.4106612520443207);
        near(t1.damper_pa.unwrap(), 0.8235636852297337);
        assert_eq!(d.critical.and_then(|i| d.terminals.get(i)).map(|t| t.key.as_str()), Some("t2"));
        near(d.fan_pa, 1.2342249372740544);
    }
}
