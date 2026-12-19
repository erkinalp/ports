//! frame/loads-asce7.js and frame/combos-asce7.js — ASCE/SEI 7 seismic loads by the equivalent lateral force procedure,
//! the storey-drift check and the LRFD/ASD load combinations (the JavaScript 0.14.0 modules). DOM-free, imports nothing.
//! An aid until an engineer has reviewed it; the constants are the published 7-16 forms the reference documents.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::{BTreeMap, HashSet};

use crate::js::{max, min, round};

pub const EDITION: &str = "ASCE/SEI 7-22";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeriodSystem {
    pub ct: f64,
    pub x: f64,
}

pub fn period_system(system: &str) -> PeriodSystem {
    match system {
        "steel-mf" => PeriodSystem { ct: 0.028, x: 0.8 },
        "concrete-mf" => PeriodSystem { ct: 0.016, x: 0.9 },
        "steel-ebf" => PeriodSystem { ct: 0.03, x: 0.75 },
        _ => PeriodSystem { ct: 0.02, x: 0.75 },
    }
}

pub fn drift_limit(risk: &str) -> Option<f64> {
    match risk {
        "I" | "II" => Some(0.020),
        "III" => Some(0.015),
        "IV" => Some(0.010),
        _ => None,
    }
}

/// `approxPeriod(system, hn_mm)` in seconds (Table 12.8-2, US units; hn/304.8 ft).
pub fn approx_period(system: &str, hn_mm: f64) -> f64 {
    let s = period_system(system);
    s.ct * (hn_mm / 304.8).powf(s.x)
}

/// `cuFactor(SD1)`: Table 12.8-1, straight lines between.
pub fn cu_factor(sd1: f64) -> f64 {
    let t = [(0.1, 1.7), (0.15, 1.6), (0.2, 1.5), (0.3, 1.4), (0.4, 1.4)];
    let (first_x, first_c) = t.first().copied().unwrap_or((0.1, 1.7));
    let (last_x, _) = t.get(4).copied().unwrap_or((0.4, 1.4));
    if sd1 <= first_x {
        return first_c;
    }
    if sd1 >= last_x {
        return 1.4;
    }
    for k in 1..t.len() {
        let Some(&(b, cb)) = t.get(k) else { continue };
        if sd1 <= b {
            let Some(&(a, ca)) = t.get(k.saturating_sub(1)) else { continue };
            return ca + (cb - ca) * (sd1 - a) / (b - a);
        }
    }
    1.4
}

/// `periodUsed({ T, Ta, SD1 })`
pub fn period_used(t: Option<f64>, ta: f64, sd1: f64) -> f64 {
    match t {
        Some(t) if t > 0.0 => min(t, cu_factor(sd1) * ta),
        _ => ta,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeismicCs {
    pub cs: f64,
    pub eq: &'static str,
    pub raw: f64,
    pub max: f64,
    pub min: f64,
}

/// `seismicCs({ SDS, SD1, S1, R, Ie, T, TL })`
pub fn seismic_cs(sds: f64, sd1: f64, s1: f64, r: f64, ie: f64, t: f64, tl: f64) -> SeismicCs {
    let ri = r / ie;
    let raw = sds / ri;
    let mx = if t <= tl { sd1 / (t * ri) } else { sd1 * tl / (t * t * ri) };
    let mut mn = max(0.044 * sds * ie, 0.01);
    let mut min_eq = "12.8-5";
    if s1 >= 0.6 && 0.5 * s1 / ri > mn {
        mn = 0.5 * s1 / ri;
        min_eq = "12.8-6";
    }
    let mut cs = raw;
    let mut eq = "12.8-2";
    if mx < cs {
        cs = mx;
        eq = if t <= tl { "12.8-3" } else { "12.8-4" };
    }
    if mn > cs {
        cs = mn;
        eq = min_eq;
    }
    SeismicCs { cs, eq, raw, max: mx, min: mn }
}

/// `exponentK(T)`
pub fn exponent_k(t: f64) -> f64 {
    if t <= 0.5 {
        1.0
    } else if t >= 2.5 {
        2.0
    } else {
        1.0 + (t - 0.5) / 2.0
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LevelIn {
    pub id: String,
    /// mm
    pub z: f64,
    /// N
    pub w: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LevelOut {
    pub id: String,
    pub z: f64,
    pub hx: f64,
    pub w: f64,
    pub cvx: f64,
    pub fx: f64,
    pub vx: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Elf {
    pub v: f64,
    pub w: f64,
    pub cs: f64,
    pub cs_eq: &'static str,
    pub cs_struct: SeismicCs,
    pub t: f64,
    pub ta: f64,
    pub cu: f64,
    pub k: f64,
    pub hn: f64,
    pub levels: Vec<LevelOut>,
    pub clauses: Vec<&'static str>,
}

/// `elf({ levels, base, SDS, SD1, S1, R, Ie, T, TL, system })`
#[allow(clippy::too_many_arguments)]
pub fn elf(levels: &[LevelIn], base: f64, sds: f64, sd1: f64, s1: f64, r: f64, ie: f64, t: Option<f64>, tl: f64, system: &str) -> Elf {
    let mut lv: Vec<&LevelIn> = levels.iter().collect();
    lv.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));
    let hn = lv.last().map_or(0.0, |l| l.z) - base;
    let ta = approx_period(system, hn);
    let tu = period_used(t, ta, sd1);
    let cs = seismic_cs(sds, sd1, s1, r, ie, tu, tl);
    let w: f64 = lv.iter().map(|l| l.w).sum();
    let v = cs.cs * w;
    let k = exponent_k(tu);
    let sum: f64 = lv.iter().map(|l| l.w * ((l.z - base) / 1000.0).powf(k)).sum();
    let mut out: Vec<LevelOut> = lv
        .iter()
        .map(|l| {
            let cvx = if sum != 0.0 { l.w * ((l.z - base) / 1000.0).powf(k) / sum } else { 0.0 };
            LevelOut { id: l.id.clone(), z: l.z, hx: l.z - base, w: l.w, cvx, fx: cvx * v, vx: 0.0 }
        })
        .collect();
    let mut shear = 0.0;
    for i in (0..out.len()).rev() {
        if let Some(l) = out.get_mut(i) {
            shear += l.fx;
            l.vx = shear;
        }
    }
    let eq = cs.eq;
    let clause2 = match cs.eq {
        "12.8-2" => "ASCE/SEI 7-22 12.8.1.1 (12.8-2)",
        "12.8-3" => "ASCE/SEI 7-22 12.8.1.1 (12.8-3)",
        "12.8-4" => "ASCE/SEI 7-22 12.8.1.1 (12.8-4)",
        "12.8-5" => "ASCE/SEI 7-22 12.8.1.1 (12.8-5)",
        _ => "ASCE/SEI 7-22 12.8.1.1 (12.8-6)",
    };
    Elf {
        v,
        w,
        cs: cs.cs,
        cs_eq: eq,
        cs_struct: cs,
        t: tu,
        ta,
        cu: cu_factor(sd1),
        k,
        hn,
        levels: out,
        clauses: vec!["ASCE/SEI 7-22 12.8.1", clause2, "ASCE/SEI 7-22 12.8.2.1 (12.8-8, Table 12.8-2)", "ASCE/SEI 7-22 12.8.3"],
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameNode {
    pub id: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Support {
    pub node: String,
    pub fix: [bool; 6],
    pub k: Option<[f64; 6]>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Diaphragm {
    pub id: String,
    pub nodes: Vec<String>,
    pub master: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameModel {
    pub nodes: Vec<FrameNode>,
    pub supports: Vec<Support>,
    pub diaphragms: Vec<Diaphragm>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloorCaseOpts {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub dir: String,
    pub forces: BTreeMap<String, f64>,
    pub ecc: f64,
    pub sign: f64,
}

impl Default for FloorCaseOpts {
    fn default() -> Self {
        FloorCaseOpts {
            id: String::new(),
            name: String::new(),
            kind: "seismic".into(),
            dir: "X".into(),
            forces: BTreeMap::new(),
            ecc: 0.05,
            sign: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloorLoad {
    pub type_: &'static str,
    pub node: String,
    pub f: [f64; 6],
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloorCase {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub self_weight: f64,
    pub loads: Vec<FloorLoad>,
}

/// `floorCase(model, { id, name, kind, dir, forces, ecc, sign })`
pub fn floor_case(model: &FrameModel, o: &FloorCaseOpts) -> FloorCase {
    let at: BTreeMap<&str, &FrameNode> = model.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let held: HashSet<&str> = model
        .supports
        .iter()
        .filter(|s| {
            s.fix[0]
                || s.fix[1]
                || s.fix[5]
                || s.k.as_ref().is_some_and(|k| {
                    k.first().copied().unwrap_or(0.0) != 0.0
                        || k.get(1).copied().unwrap_or(0.0) != 0.0
                        || k.get(5).copied().unwrap_or(0.0) != 0.0
                })
        })
        .map(|s| s.node.as_str())
        .collect();
    let mut loads: Vec<FloorLoad> = Vec::new();
    for d in &model.diaphragms {
        let Some(&f) = o.forces.get(&d.id) else { continue };
        if f == 0.0 || f.is_nan() {
            continue;
        }
        let nodes: Vec<&FrameNode> =
            d.nodes.iter().filter(|n| !held.contains(n.as_str())).filter_map(|n| at.get(n.as_str()).copied()).collect();
        if nodes.is_empty() {
            continue;
        }
        let xm = d.master.map_or_else(|| nodes.iter().map(|n| n.x).sum::<f64>() / nodes.len() as f64, |m| m[0]);
        let ym = d.master.map_or_else(|| nodes.iter().map(|n| n.y).sum::<f64>() / nodes.len() as f64, |m| m[1]);
        let xs: Vec<f64> = nodes.iter().map(|n| n.x).collect();
        let ys: Vec<f64> = nodes.iter().map(|n| n.y).collect();
        let across = if o.dir == "X" {
            ys.iter().copied().fold(f64::NEG_INFINITY, max) - ys.iter().copied().fold(f64::INFINITY, min)
        } else {
            xs.iter().copied().fold(f64::NEG_INFINITY, max) - xs.iter().copied().fold(f64::INFINITY, min)
        };
        let Some(&n0) = nodes.first() else { continue };
        let fx = if o.dir == "X" { f } else { 0.0 };
        let fy = if o.dir == "Y" { f } else { 0.0 };
        let mz = -((n0.x - xm) * fy - (n0.y - ym) * fx) + o.sign * o.ecc * across * f;
        loads.push(FloorLoad { type_: "node", node: n0.id.clone(), f: [fx, fy, 0.0, 0.0, 0.0, mz] });
    }
    FloorCase {
        id: o.id.clone(),
        name: if o.name.is_empty() { o.id.clone() } else { o.name.clone() },
        kind: o.kind.clone(),
        self_weight: 0.0,
        loads,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DriftMax {
    pub value: f64,
    pub node: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DriftIn {
    pub id: String,
    pub name: String,
    pub h: f64,
    pub max_x: DriftMax,
    pub max_y: DriftMax,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftOut {
    pub id: String,
    pub name: String,
    pub h: f64,
    pub elastic: f64,
    pub design: f64,
    pub allowed: f64,
    pub ratio: f64,
    pub node: String,
    pub clauses: Vec<&'static str>,
}

/// `driftCheck(drifts, { Cd, Ie, risk, limit, dir })`
pub fn drift_check(drifts: &[DriftIn], cd: f64, ie: f64, risk: &str, limit: Option<f64>, dir: &str) -> Vec<DriftOut> {
    let ratio = limit.or_else(|| drift_limit(risk)).unwrap_or(0.02);
    drifts
        .iter()
        .map(|d| {
            let (m, elastic) = if dir == "X" { (&d.max_x, d.max_x.value.abs()) } else { (&d.max_y, d.max_y.value.abs()) };
            let design = cd * elastic / ie;
            let allowed = ratio * d.h;
            DriftOut {
                id: d.id.clone(),
                name: d.name.clone(),
                h: d.h,
                elastic,
                design,
                allowed,
                ratio: design / allowed,
                node: m.node.clone(),
                clauses: vec!["ASCE/SEI 7-22 12.8.6 (12.8-15)", "ASCE/SEI 7-22 Table 12.12-1"],
            }
        })
        .collect()
}

// ---------------------------------------------------------------- combos-asce7.js

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoadCase {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComboOpts {
    pub method: String,
    pub sds: f64,
    pub rho: f64,
    pub omega0: Option<f64>,
    pub vertical: bool,
    pub prefix: String,
}

impl Default for ComboOpts {
    fn default() -> Self {
        ComboOpts { method: "lrfd".into(), sds: 0.0, rho: 1.0, omega0: None, vertical: true, prefix: "A7-".into() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComboFactor {
    pub case: String,
    pub f: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Combo {
    pub id: String,
    pub name: String,
    pub factors: Vec<ComboFactor>,
    pub limit: Option<&'static str>,
    pub clause: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComboWarn {
    pub code: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Combos {
    pub combos: Vec<Combo>,
    pub warnings: Vec<ComboWarn>,
}

fn r6(v: f64) -> f64 {
    round(v * 1_000_000.0) / 1_000_000.0
}

type ComboRow = (String, Option<&'static str>, Vec<(String, f64)>, Vec<String>);

struct Builder {
    rows: Vec<ComboRow>,
    seen: HashSet<String>,
}

impl Builder {
    fn push(&mut self, clause: &str, limit: Option<&'static str>, terms: &[(String, f64)], names: &[String]) {
        let mut t: Vec<(String, f64)> = Vec::new();
        for (c, f) in terms {
            let v = r6(*f);
            if v != 0.0 {
                t.push((c.clone(), v));
            }
        }
        if t.is_empty() {
            return;
        }
        let mut sortable: Vec<String> = t.iter().map(|(c, f)| format!("{c}*{f}")).collect();
        sortable.sort();
        let key = format!("{}|{}|{}", limit.unwrap_or("null"), clause, sortable.join("+"));
        if !self.seen.insert(key) {
            return;
        }
        self.rows.push((clause.to_string(), limit, t, names.to_vec()));
    }
}

fn of<'a>(cases: &'a [LoadCase], kind: &str) -> Vec<&'a LoadCase> {
    cases.iter().filter(|c| c.kind == kind).collect()
}

/// `asce7Combos(cases, { method, SDS, rho, Omega0, vertical, prefix })`
pub fn asce7_combos(cases: &[LoadCase], o: &ComboOpts) -> Combos {
    let mut warnings: Vec<ComboWarn> = Vec::new();
    let d = of(cases, "dead");
    let l = of(cases, "live");
    let mut lrs_cases = of(cases, "roof");
    lrs_cases.extend(of(cases, "snow"));
    let s_terms = of(cases, "snow");
    let w_cases = of(cases, "wind");
    let e_cases = of(cases, "seismic");
    if cases.iter().any(|c| c.kind == "other") {
        warnings.push(ComboWarn { code: "other-skipped" });
    }
    if d.is_empty() {
        warnings.push(ComboWarn { code: "no-dead" });
    }
    if !e_cases.is_empty() && !(o.sds > 0.0) && o.vertical {
        warnings.push(ComboWarn { code: "no-sds" });
    }
    let mut b = Builder { rows: Vec::new(), seen: HashSet::new() };
    let ev = if o.vertical { 0.2 * o.sds } else { 0.0 };
    let dead = |f: f64| -> Vec<(String, f64)> { d.iter().map(|c| (c.id.clone(), f)).collect() };
    let live = |f: f64| -> Vec<(String, f64)> { l.iter().map(|c| (c.id.clone(), f)).collect() };
    let lrs = |c: &LoadCase, f: f64| -> Vec<(String, f64)> { vec![(c.id.clone(), f)] };
    let std_clause = if o.method == "lrfd" { "ASCE 7 2.3.1" } else { "ASCE 7 2.4.1" };
    // a seismic family: dead coeff, seismic coeff, extra terms, limit, clause; then + and − signs
    macro_rules! seismic {
        ($dfac:expr, $efac:expr, $extra:expr, $lim:expr, $clause:expr) => {{
            for e in &e_cases {
                for sg in [1.0_f64, -1.0_f64] {
                    let mut terms: Vec<(String, f64)> = dead($dfac);
                    terms.push((e.id.clone(), sg * $efac));
                    terms.extend($extra.iter().cloned());
                    let mut names: Vec<String> = Vec::new();
                    names.push(format!("{}{}", e.name, if sg > 0.0 { " +" } else { " −" }));
                    b.push($clause, $lim, &terms, &names);
                }
            }
        }};
    }
    if o.method == "lrfd" {
        b.push(&format!("{std_clause} (1)"), Some("strength"), &dead(1.4), &[]);
        b.push(&format!("{std_clause} (2)"), Some("strength"), &[dead(1.2), live(1.6)].concat(), &[]);
        let lrs_pick: Vec<Option<&LoadCase>> = if lrs_cases.is_empty() { vec![None] } else { lrs_cases.iter().map(|c| Some(*c)).collect() };
        for x in lrs_pick {
            let mut terms = [dead(1.2), live(1.6)].concat();
            if let Some(x) = x {
                terms = [terms, lrs(x, 0.5)].concat();
            }
            let names: Vec<String> = x.iter().map(|c| c.name.clone()).collect();
            b.push(&format!("{std_clause} (2)"), Some("strength"), &terms, &names);
            if let Some(x) = x {
                b.push(
                    &format!("{std_clause} (3)"),
                    Some("strength"),
                    &[dead(1.2), lrs(x, 1.6), live(1.0)].concat(),
                    std::slice::from_ref(&x.name),
                );
                for w in &w_cases {
                    b.push(
                        &format!("{std_clause} (3)"),
                        Some("strength"),
                        &[dead(1.2), lrs(x, 1.6), vec![(w.id.clone(), 0.5)]].concat(),
                        &[x.name.clone(), w.name.clone()],
                    );
                }
                for w in &w_cases {
                    let names = [w.name.clone(), x.name.clone()];
                    b.push(
                        &format!("{std_clause} (4)"),
                        Some("strength"),
                        &[dead(1.2), vec![(w.id.clone(), 1.0)], live(1.0), lrs(x, 0.5)].concat(),
                        &names,
                    );
                }
            }
        }
        for w in &w_cases {
            b.push(
                &format!("{std_clause} (4)"),
                Some("strength"),
                &[dead(1.2), vec![(w.id.clone(), 1.0)], live(1.0)].concat(),
                std::slice::from_ref(&w.name),
            );
            b.push(
                &format!("{std_clause} (6)"),
                Some("strength"),
                &[dead(0.9), vec![(w.id.clone(), 1.0)]].concat(),
                std::slice::from_ref(&w.name),
            );
        }
        let s_list: Vec<Option<&LoadCase>> = if s_terms.is_empty() { vec![None] } else { s_terms.iter().map(|c| Some(*c)).collect() };
        for s in s_list {
            let mut ex = live(1.0);
            if let Some(s) = s {
                ex.push((s.id.clone(), 0.2));
            }
            seismic!(1.2 + ev, o.rho, &ex, Some("strength"), "ASCE 7 2.3.6 (5) 1.2D + Ev + Eh + L + 0.2S");
            if let Some(om) = o.omega0 {
                seismic!(1.2 + ev, om, &ex, None, "ASCE 7 overstrength (5) 1.2D + Ev + Em + L + 0.2S");
            }
        }
        seismic!(0.9 - ev, o.rho, &[], Some("strength"), "ASCE 7 2.3.6 (7) 0.9D − Ev + Eh");
        if let Some(om) = o.omega0 {
            seismic!(0.9 - ev, om, &[], None, "ASCE 7 overstrength (7) 0.9D − Ev + Em");
        }
    } else {
        b.push(&format!("{std_clause} (1)"), None, &dead(1.0), &[]);
        b.push(&format!("{std_clause} (2)"), None, &[dead(1.0), live(1.0)].concat(), &[]);
        for x in &lrs_cases {
            b.push(&format!("{std_clause} (3)"), None, &[dead(1.0), lrs(x, 1.0)].concat(), std::slice::from_ref(&x.name));
            b.push(&format!("{std_clause} (4)"), None, &[dead(1.0), live(0.75), lrs(x, 0.75)].concat(), std::slice::from_ref(&x.name));
            for w in &w_cases {
                let names = [w.name.clone(), x.name.clone()];
                b.push(
                    &format!("{std_clause} (6a)"),
                    None,
                    &[dead(1.0), live(0.75), vec![(w.id.clone(), 0.75 * 0.6)], lrs(x, 0.75)].concat(),
                    &names,
                );
            }
        }
        b.push(&format!("{std_clause} (4)"), None, &[dead(1.0), live(0.75)].concat(), &[]);
        for w in &w_cases {
            b.push(&format!("{std_clause} (5)"), None, &[dead(1.0), vec![(w.id.clone(), 0.6)]].concat(), std::slice::from_ref(&w.name));
            b.push(
                &format!("{std_clause} (6a)"),
                None,
                &[dead(1.0), live(0.75), vec![(w.id.clone(), 0.75 * 0.6)]].concat(),
                std::slice::from_ref(&w.name),
            );
            b.push(&format!("{std_clause} (7)"), None, &[dead(0.6), vec![(w.id.clone(), 0.6)]].concat(), std::slice::from_ref(&w.name));
        }
        seismic!(1.0 + 0.7 * ev, 0.7 * o.rho, &[], None, "ASCE 7 2.4.5 (5) D + 0.7 Ev + 0.7 Eh");
        let s_list: Vec<Option<&LoadCase>> = if s_terms.is_empty() { vec![None] } else { s_terms.iter().map(|c| Some(*c)).collect() };
        for s in s_list {
            let mut ex = live(0.75);
            if let Some(s) = s {
                ex.push((s.id.clone(), 0.75));
            }
            seismic!(1.0 + 0.75 * 0.7 * ev, 0.75 * 0.7 * o.rho, &ex, None, "ASCE 7 2.4.5 (6b) D + 0.75 L + 0.75 (0.7 E) + 0.75 S");
        }
        seismic!(0.6 - 0.7 * ev, 0.7 * o.rho, &[], None, "ASCE 7 2.4.5 (8) 0.6D − 0.7 Ev + 0.7 Eh");
        if let Some(om) = o.omega0 {
            seismic!(1.0 + 0.7 * ev, 0.7 * om, &[], None, "ASCE 7 overstrength D + 0.7 Ev + 0.7 Em");
            seismic!(0.6 - 0.7 * ev, 0.7 * om, &[], None, "ASCE 7 overstrength 0.6D − 0.7 Ev + 0.7 Em");
        }
    }
    let tag = if o.method == "lrfd" { "LRFD" } else { "ASD" };
    let rx = regex::Regex::new(r"\((\w+)\)").ok();
    let combos = b
        .rows
        .iter()
        .enumerate()
        .map(|(i, (clause, limit, terms, names))| {
            let paren = rx.as_ref().and_then(|rx| rx.find(clause)).map(|m| m.as_str().to_string()).filter(|s| !s.is_empty());
            let omega = if clause.contains("overstrength") { " Ω0" } else { "" };
            let extra = if names.is_empty() { String::new() } else { format!(" · {}", names.join(" + ")) };
            let name = format!("{tag}{omega}{}{extra}", paren.map_or(String::new(), |p| format!(" {p}")));
            Combo {
                id: format!("{}{}", o.prefix, i + 1),
                name,
                factors: terms.iter().map(|(c, f)| ComboFactor { case: c.clone(), f: *f }).collect(),
                limit: *limit,
                clause: clause.clone(),
            }
        })
        .collect();
    Combos { combos, warnings }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn loads_and_drift_as_the_js() {
        near(approx_period("steel-mf", 12000.0), 0.5287995270435245);
        near(approx_period("other", 6000.0), 0.1869098596818897);
        assert_eq!(
            [cu_factor(0.05), cu_factor(0.1), cu_factor(0.125), cu_factor(0.2), cu_factor(0.3), cu_factor(0.5)],
            [1.7, 1.7, 1.65, 1.5, 1.4, 1.4]
        );
        assert_eq!(period_used(Some(0.8), 0.5, 0.2), 0.75);
        assert_eq!(period_used(None, 0.5, 0.2), 0.5);
        let cs = seismic_cs(1.0, 0.5, 0.2, 5.0, 1.0, 0.5, 8.0);
        assert_eq!((cs.cs, cs.eq, cs.raw), (0.2, "12.8-2", 0.2));
        near(cs.max, 0.2);
        near(cs.min, 0.044);
        let cs = seismic_cs(1.0, 0.8, 0.7, 4.0, 1.5, 0.4, 8.0);
        assert_eq!((cs.cs, cs.eq, cs.raw), (0.375, "12.8-2", 0.375));
        near(cs.max, 0.75);
        near(cs.min, 0.13125);
        assert_eq!([0.4, 0.5, 1.0, 2.5, 3.0].map(exponent_k), [1.0, 1.0, 1.25, 2.0, 2.0]);
        let lv = vec![LevelIn { id: "L1".into(), z: 3000.0, w: 500_000.0 }, LevelIn { id: "L2".into(), z: 6000.0, w: 400_000.0 }];
        let e = elf(&lv, 0.0, 1.0, 0.5, 0.2, 5.0, 1.0, Some(0.5), 8.0, "steel-mf");
        near(e.v, 180_000.0);
        near(e.w, 900_000.0);
        near(e.cs, 0.2);
        near(e.t, 0.4252018027866747);
        near(e.ta, 0.30371557341905336);
        near(e.cu, 1.4);
        near(e.k, 1.0);
        near(e.hn, 6000.0);
        assert_eq!(e.levels.len(), 2);
        near(e.levels[0].cvx, 0.38461538461538464);
        near(e.levels[0].fx, 69230.76923076923);
        near(e.levels[0].vx, 180_000.0);
        near(e.levels[1].fx, 110769.23076923078);
        near(e.levels[1].vx, 110769.23076923078);
        let model = FrameModel {
            nodes: vec![FrameNode { id: "n1".into(), x: 0.0, y: 0.0 }, FrameNode { id: "n2".into(), x: 4000.0, y: 0.0 }],
            supports: vec![Support { node: "n1".into(), fix: [true, true, false, false, false, true], k: None }],
            diaphragms: vec![Diaphragm { id: "d1".into(), nodes: vec!["n1".into(), "n2".into()], master: None }],
        };
        let fc = floor_case(
            &model,
            &FloorCaseOpts {
                id: "c1".into(),
                name: "X".into(),
                forces: BTreeMap::from([("d1".into(), 1000.0)]),
                ..FloorCaseOpts::default()
            },
        );
        assert_eq!((fc.id.as_str(), fc.name.as_str(), fc.kind.as_str(), fc.self_weight), ("c1", "X", "seismic", 0.0));
        assert_eq!(fc.loads.len(), 1);
        assert_eq!((fc.loads[0].type_, fc.loads[0].node.as_str(), fc.loads[0].f), ("node", "n2", [1000.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        let dr = drift_check(
            &[DriftIn {
                id: "s1".into(),
                name: "L1".into(),
                h: 3000.0,
                max_x: DriftMax { value: 5.0, node: "n1".into() },
                max_y: DriftMax { value: 3.0, node: "n2".into() },
            }],
            5.0,
            1.0,
            "II",
            None,
            "X",
        );
        assert_eq!((dr[0].elastic, dr[0].design, dr[0].allowed), (5.0, 25.0, 60.0));
        near(dr[0].ratio, 0.4166666666666667);
        assert_eq!(dr[0].node, "n1");
    }

    #[test]
    fn combinations_as_the_js() {
        let cases = vec![
            LoadCase { id: "D1".into(), name: "Dead".into(), kind: "dead".into() },
            LoadCase { id: "L1".into(), name: "Live".into(), kind: "live".into() },
            LoadCase { id: "W1".into(), name: "Wind".into(), kind: "wind".into() },
            LoadCase { id: "E1".into(), name: "EQ".into(), kind: "seismic".into() },
        ];
        let lrfd =
            asce7_combos(&cases, &ComboOpts { method: "lrfd".into(), sds: 1.0, rho: 1.3, omega0: Some(2.5), ..ComboOpts::default() });
        assert_eq!(lrfd.combos.len(), 12);
        let c0 = lrfd.combos.first().unwrap();
        assert_eq!(
            (c0.id.as_str(), c0.name.as_str(), c0.clause.as_str(), c0.limit),
            ("A7-1", "LRFD (1)", "ASCE 7 2.3.1 (1)", Some("strength"))
        );
        assert_eq!(c0.factors, vec![ComboFactor { case: "D1".into(), f: 1.4 }]);
        let c5 = lrfd.combos.iter().find(|c| c.clause.contains("2.3.6")).unwrap();
        assert_eq!((c5.id.as_str(), c5.name.as_str()), ("A7-5", "LRFD (5) · EQ +"));
        assert_eq!(
            c5.factors,
            vec![
                ComboFactor { case: "D1".into(), f: 1.4 },
                ComboFactor { case: "E1".into(), f: 1.3 },
                ComboFactor { case: "L1".into(), f: 1.0 }
            ]
        );
        assert!(lrfd.warnings.is_empty());
        let asd = asce7_combos(&cases, &ComboOpts { method: "asd".into(), sds: 1.0, ..ComboOpts::default() });
        assert_eq!(asd.combos.len(), 12);
        assert_eq!((asd.combos[0].id.as_str(), asd.combos[0].name.as_str(), asd.combos[0].limit), ("A7-1", "ASD (1)", None));
        let e = asd.combos.iter().find(|c| c.clause.contains("2.4.5")).unwrap();
        assert_eq!((e.id.as_str(), e.name.as_str()), ("A7-7", "ASD (5) · EQ +"));
        assert_eq!(e.factors, vec![ComboFactor { case: "D1".into(), f: 1.14 }, ComboFactor { case: "E1".into(), f: 0.7 }]);
        let warn = asce7_combos(&[LoadCase { id: "O".into(), name: "Other".into(), kind: "other".into() }], &ComboOpts::default());
        assert_eq!(warn.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), vec!["other-skipped", "no-dead"]);
    }
}
