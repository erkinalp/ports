//! Fuel-gas pipe sizing from appliance loads by the longest-length method, zone by zone behind each regulator
//! (`app/mep/gas.js`). DOM-free, no IFC; the graph and tree come from `mep_network` (`network.js`).
//!
//! THE EQUATIONS (the empirical fuel-gas flow equations; US customary units):
//!   low pressure  (zone start under 10 kPa ≈ 1.5 psi):   Q = 2313 · D^2.623 · ( ΔH / (Cr · L) )^0.541
//!   higher pressure (10 kPa and over):                    Q = 2237 · D^2.623 · ( (P1² − P2²) / (Cr · L) )^0.541
//!   Q in cubic feet per hour (cfh) · D inside diameter in inches · L length in feet · ΔH drop in inches of water
//!   column · P1, P2 absolute pressures in psi · Cr a gas factor: 0.6094 for natural gas (relative density 0.60), 1.2462
//!   for propane (1.52); for another relative density S the factor is interpolated Cr = 0.6094 · (S / 0.60)^0.7704.
//!   Solved for the drop: ΔH = Cr · L · (Q / (2313 D^2.623))^(1/0.541); P1² − P2² = Cr · L · (Q / (2237 D^2.623))^(1/0.541).
//!   Flow from the appliance input: Q (m³/h) = kW · 3.6 / heating value (MJ/m³); 1 m³ = 35.3147 ft³.
//!
//! THE METHOD (longest length): the load on a pipe is the sum of the appliance inputs downstream of it; ONE length is
//! used for every pipe of a zone — the longest run from the zone's start (the source or a regulator) to its farthest
//! terminal (an appliance or the next regulator) — plus a fittings allowance in percent. Each pipe takes the smallest
//! nominal size of its material whose drop over that length is within the zone's allowed drop; the pressure at each
//! appliance is then worked down the real path (real lengths plus the same allowance).

use std::collections::BTreeMap;

use serde_json::Value as J;

use crate::mep_network::{Seg, Tree, accumulate, build_tree};

/// Under this a zone is "low pressure" (about 1.5 psi).
pub const LOW_LIMIT_KPA: f64 = 10.0;
pub const ATM_KPA: f64 = 101.325;
const KPA_PSI: f64 = 6.894757293168361;
const KPA_INWC: f64 = 0.249088908333;
const FT: f64 = 0.3048;
const IN: f64 = 25.4;
const FT3: f64 = 35.3146667;
const CR_NG: f64 = 0.6094;
const CR_PROPANE: f64 = 1.2462;

/// A gas preset: relative density and heating value (MJ/m³).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GasPreset {
    pub key: &'static str,
    pub rd: f64,
    pub hv: f64,
}

/// `GAS_PRESETS`: natural gas and propane (marked typical; the caller may edit them).
pub const GAS_PRESETS: [GasPreset; 2] =
    [GasPreset { key: "natural", rd: 0.60, hv: 37.3 }, GasPreset { key: "propane", rd: 1.52, hv: 93.2 }];

/// `gasPreset(key)`: the preset's relative density, heating value and gas factor (an unknown key is natural gas).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GasPresetOut {
    pub key: &'static str,
    pub rd: f64,
    pub hv: f64,
    pub cr: f64,
}

/// `gasPreset(key)`: natural gas when the key is not propane.
pub fn gas_preset(key: &str) -> GasPresetOut {
    let p = GAS_PRESETS.iter().find(|p| p.key == key).copied().unwrap_or(GAS_PRESETS[0]);
    GasPresetOut { key: p.key, rd: p.rd, hv: p.hv, cr: cr_for(p.rd) }
}

/// `crFor(rd)`: the gas factor — the two published values at 0.60 and 1.52, interpolated elsewhere.
pub fn cr_for(rd: f64) -> f64 {
    if (rd - 0.60).abs() < 1e-9 {
        CR_NG
    } else if (rd - 1.52).abs() < 1e-9 {
        CR_PROPANE
    } else {
        let exp = (CR_PROPANE / CR_NG).ln() / (1.52_f64 / 0.60).ln();
        CR_NG * (rd / 0.60).powf(exp)
    }
}

/// A typical appliance: input (kW) and least inlet pressure (kPa) — starting values, replaced by the nameplate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typical {
    pub key: &'static str,
    pub kw: f64,
    pub min_kpa: f64,
}

/// `TYPICAL`: usual appliances.
pub const TYPICAL: [Typical; 9] = [
    Typical { key: "cooktop", kw: 10.0, min_kpa: 1.0 },
    Typical { key: "range", kw: 18.0, min_kpa: 1.0 },
    Typical { key: "dryer", kw: 7.0, min_kpa: 1.0 },
    Typical { key: "wh-storage", kw: 12.0, min_kpa: 1.0 },
    Typical { key: "wh-tankless", kw: 29.0, min_kpa: 1.0 },
    Typical { key: "furnace", kw: 22.0, min_kpa: 1.0 },
    Typical { key: "boiler", kw: 29.0, min_kpa: 1.0 },
    Typical { key: "fireplace", kw: 15.0, min_kpa: 1.0 },
    Typical { key: "kitchen-range", kw: 35.0, min_kpa: 1.0 },
];

/// `flowCfh(kw, hv)`: gas flow in cubic feet per hour from an appliance input.
pub fn flow_cfh(kw: f64, hv: f64) -> f64 {
    kw * 3.6 / hv * FT3
}

/// `dropLow(cfh, dIn, lFt, cr)`: drop in inches w.c. through an inside diameter (in) over a length (ft), low pressure.
pub fn drop_low(cfh: f64, d_in: f64, l_ft: f64, cr: f64) -> f64 {
    if cfh <= 0.0 { 0.0 } else { cr * l_ft * (cfh / (2313.0 * d_in.powf(2.623))).powf(1.0 / 0.541) }
}

/// `dropHigh(cfh, dIn, lFt, cr, p1)`: the absolute pressure (psi) left at the end from p1 psia, higher pressure.
pub fn drop_high(cfh: f64, d_in: f64, l_ft: f64, cr: f64, p1: f64) -> f64 {
    if cfh <= 0.0 {
        return p1;
    }
    let d2 = cr * l_ft * (cfh / (2237.0 * d_in.powf(2.623))).powf(1.0 / 0.541);
    crate::js::max(0.0, p1 * p1 - d2).sqrt()
}

fn low_kpa(cfh: f64, id_mm: f64, l_m: f64, crv: f64) -> f64 {
    drop_low(cfh, id_mm / IN, l_m / FT, crv) * KPA_INWC
}

/// `pipeDrop(cfh, idMm, lM, crv, pKpa)`: the pressure lost over a length at the zone's starting pressure (kPa).
fn pipe_drop(cfh: f64, id_mm: f64, l_m: f64, crv: f64, p_kpa: f64) -> f64 {
    if p_kpa < LOW_LIMIT_KPA {
        return low_kpa(cfh, id_mm, l_m, crv);
    }
    let p1 = (p_kpa + ATM_KPA) / KPA_PSI;
    let p2 = drop_high(cfh, id_mm / IN, l_m / FT, crv, p1);
    p_kpa - (p2 * KPA_PSI - ATM_KPA)
}

/// A size a run's material is made in: its key and its inside diameter (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasSize {
    pub key: String,
    pub id_mm: f64,
}

/// What the gas sizing reads of a run: its material, its sizes (smallest first), its label and its current size.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasRunAttrs {
    pub mat: String,
    pub sizes: Vec<GasSize>,
    pub label: String,
    pub current: Option<String>,
}

/// An appliance: its key, the graph node it sits at, its input (kW), the least inlet pressure it takes (kPa) and its
/// label.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasAppliance {
    pub key: String,
    pub node: Option<String>,
    pub kw: f64,
    pub min_kpa: f64,
    pub label: String,
}

/// A regulator: its key, the graph node it sits at, its outlet pressure (kPa) and its label.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasRegulator {
    pub key: String,
    pub node: Option<String>,
    pub kpa: f64,
    pub label: String,
}

/// The gas being sized: relative density, heating value (MJ/m³) and, when given, the gas factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GasSpec {
    pub rd: f64,
    pub hv: f64,
    pub cr: Option<f64>,
}

/// `sizeGas`'s options: fittings allowance (%), the gas, the low-pressure allowed drop (kPa) and the high-pressure
/// allowed drop (per cent of the zone's start pressure).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GasOpts {
    pub fit_pct: Option<f64>,
    pub gas: Option<GasSpec>,
    pub low_drop_kpa: Option<f64>,
    pub high_drop_pct: Option<f64>,
}

/// The inputs of `sizeGas`: the graph's segments, the source, the appliances and regulators, the run attributes and the
/// options.
#[derive(Clone, Copy)]
pub struct GasInput<'a> {
    pub segs: &'a [Seg],
    pub source: &'a str,
    pub source_kpa: f64,
    pub appliances: &'a [GasAppliance],
    pub regulators: &'a [GasRegulator],
    pub run_attrs: &'a BTreeMap<String, GasRunAttrs>,
    pub opts: GasOpts,
}

/// A zone: the segment behind a source or a regulator, its start pressure, its longest run (with the allowance) and
/// the drop it allows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasZoneRow {
    pub id: usize,
    pub label: String,
    pub reg_key: Option<String>,
    pub start_kpa: f64,
    pub low: bool,
    pub longest_m: f64,
    pub allowed_kpa: f64,
    pub segs: Vec<String>,
    pub parent_zone: Option<usize>,
}

/// A segment's sizing row: its load, flow, real length, the zone's used length, its chosen size and drop, its status
/// (`ok` | `noload` | `nosizes` | `toosmall`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasSegRow {
    pub id: String,
    pub run: String,
    pub zone: usize,
    pub kw: f64,
    pub cfh: f64,
    pub length_m: f64,
    pub used_m: f64,
    pub label: String,
    pub size: Option<String>,
    pub id_mm: Option<f64>,
    pub drop_kpa: Option<f64>,
    pub drop_over_used: Option<f64>,
    pub status: &'static str,
    pub from: String,
    pub to: String,
}

/// An appliance's row: its zone, load, least pressure, the pressure it gets and whether that is enough.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasAppRow {
    pub key: String,
    pub label: String,
    pub zone: Option<usize>,
    pub kw: f64,
    pub min_kpa: f64,
    pub kpa: f64,
    pub ok: bool,
}

/// `sizeGas`'s parameters as used.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasParams {
    pub rd: f64,
    pub hv: f64,
    pub cr: f64,
    pub fit_pct: f64,
    pub low_drop_kpa: f64,
    pub high_drop_pct: f64,
}

/// A run whose size the sizing would change: the run's GlobalId and the size its largest piece needs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GasProposal {
    pub guid: String,
    pub size: String,
}

/// `sizeGas`'s answer: the pressure at each node, the zones, the segment rows, the appliances, the problems (plain
/// `{ code, ... }` objects), the proposals, the regulators' inlet pressures, the tree, the parameters and each node's
/// zone.
#[derive(Debug, Clone, PartialEq)]
pub struct GasResult {
    pub ok: bool,
    pub pressure_at: BTreeMap<String, f64>,
    pub zones: Vec<GasZoneRow>,
    pub segs: Vec<GasSegRow>,
    pub apps: Vec<GasAppRow>,
    pub problems: Vec<J>,
    pub proposals: Vec<GasProposal>,
    pub reg_in: BTreeMap<String, f64>,
    pub tree: Tree,
    pub params: GasParams,
    pub node_zone: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
struct Terminal {
    node: String,
    reg: Option<usize>,
    app: Option<usize>,
    len: f64,
}

#[derive(Debug, Clone)]
struct Zone {
    id: usize,
    kpa: f64,
    label: String,
    reg_key: Option<String>,
    segs: Vec<String>,
    terminals: Vec<Terminal>,
    parent_zone: Option<usize>,
}

fn or0(v: f64) -> f64 {
    if v.is_finite() && v != 0.0 { v } else { 0.0 }
}

/// `sizeGas({ graph, source, sourceKpa, appliances, regulators, runAttrs, opts })`: the longest-length sizing with the
/// zones behind each regulator, the pressure worked down the real paths, and the proposals (a run whose current size is
/// not the one its largest piece needs).
pub fn size_gas(o: &GasInput) -> GasResult {
    let op = o.opts;
    let fit = 1.0 + crate::js::max(0.0, op.fit_pct.unwrap_or(20.0)) / 100.0;
    let nat = GAS_PRESETS[0];
    let rd = op.gas.map_or(nat.rd, |g| g.rd);
    let hv = op.gas.map_or(nat.hv, |g| g.hv);
    let cr = op.gas.and_then(|g| g.cr).unwrap_or_else(|| cr_for(rd));
    let low_drop = op.low_drop_kpa.unwrap_or(0.125);
    let high_pct = op.high_drop_pct.unwrap_or(10.0);
    let mut problems: Vec<J> = Vec::new();
    let tree = build_tree(o.segs, o.source);
    let mut reg_at: BTreeMap<String, usize> = BTreeMap::new();
    for (i, r) in o.regulators.iter().enumerate() {
        if let Some(n) = &r.node {
            reg_at.insert(n.clone(), i);
        }
    }
    let mut app_at: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, a) in o.appliances.iter().enumerate() {
        if let Some(n) = &a.node {
            match app_at.iter_mut().find(|(k, _)| k == n) {
                Some((_, v)) => v.push(i),
                None => app_at.push((n.clone(), vec![i])),
            }
        }
    }
    for a in o.appliances {
        if a.node.is_none() {
            problems.push(serde_json::json!({"code": "gas.off", "key": a.key, "label": a.label}));
        }
    }
    for r in o.regulators {
        if r.node.is_none() {
            problems.push(serde_json::json!({"code": "gas.regoff", "key": r.key, "label": r.label}));
        }
    }
    for a in o.appliances {
        if a.node.is_some() && !(a.kw > 0.0) {
            problems.push(serde_json::json!({"code": "gas.noload", "key": a.key, "label": a.label}));
        }
    }
    // zones, top-down: a segment is in the zone of its upper node; a regulator node ends that zone and starts a new one
    let mut zones: Vec<Zone> = vec![Zone {
        id: 0,
        kpa: o.source_kpa,
        label: "source".into(),
        reg_key: None,
        segs: Vec::new(),
        terminals: Vec::new(),
        parent_zone: None,
    }];
    let mut zone_of_node: BTreeMap<String, usize> = BTreeMap::new();
    let mut within: BTreeMap<String, f64> = BTreeMap::new();
    zone_of_node.insert(o.source.to_string(), 0);
    within.insert(o.source.to_string(), 0.0);
    for id in &tree.order {
        let Some(s) = tree.seg_of.get(id) else { continue };
        let z = zone_of_node.get(&s.a).copied().unwrap_or(0);
        let l = within.get(&s.a).copied().unwrap_or(0.0) + s.length * fit;
        zones[z].segs.push(id.clone());
        if let Some(&ri) = reg_at.get(&s.b).filter(|_| s.b != o.source) {
            let rg = &o.regulators[ri];
            let nz = zones.len();
            zones.push(Zone {
                id: nz,
                kpa: rg.kpa,
                label: rg.label.clone(),
                reg_key: Some(rg.key.clone()),
                segs: Vec::new(),
                terminals: Vec::new(),
                parent_zone: Some(z),
            });
            zone_of_node.insert(s.b.clone(), nz);
            within.insert(s.b.clone(), 0.0);
            zones[z].terminals.push(Terminal { node: s.b.clone(), reg: Some(nz), app: None, len: l });
        } else {
            zone_of_node.insert(s.b.clone(), z);
            within.insert(s.b.clone(), l);
        }
    }
    for (node, list) in &app_at {
        let z = zone_of_node.get(node).copied();
        for &ai in list {
            let a = &o.appliances[ai];
            match z {
                Some(z) => zones[z].terminals.push(Terminal {
                    node: node.clone(),
                    reg: None,
                    app: Some(ai),
                    len: within.get(node).copied().unwrap_or(0.0),
                }),
                None => problems.push(serde_json::json!({"code": "gas.unreached", "key": a.key, "label": a.label})),
            }
        }
    }
    // loads: kW at nodes → downstream sum per segment, in cfh
    let mut kw_at: BTreeMap<String, f64> = BTreeMap::new();
    for a in o.appliances {
        if let Some(n) = &a.node
            && a.kw > 0.0
        {
            *kw_at.entry(n.clone()).or_insert(0.0) += a.kw;
        }
    }
    let kw_below = accumulate(&tree, &kw_at);
    let mut seg_rows: Vec<GasSegRow> = Vec::new();
    let mut seg_index: BTreeMap<String, usize> = BTreeMap::new();
    let mut zone_rows: Vec<GasZoneRow> = Vec::new();
    for z in &zones {
        let start_kpa = z.kpa;
        if !(start_kpa > 0.0) {
            problems.push(serde_json::json!({"code": "gas.nopressure", "zone": z.id, "label": z.label}));
        }
        let ends: Vec<&Terminal> = z
            .terminals
            .iter()
            .filter(|t| match t.reg {
                Some(_) => tree.parent.get(&t.node).and_then(|sid| kw_below.get(sid)).copied().unwrap_or(0.0) > 0.0,
                None => t.app.map_or(false, |ai| o.appliances[ai].kw > 0.0),
            })
            .collect();
        let l = ends.iter().fold(0.0_f64, |m, t| crate::js::max(m, t.len));
        let mut min_need = 0.0_f64;
        for t in &ends {
            if let Some(ai) = t.app {
                min_need = crate::js::max(min_need, or0(o.appliances[ai].min_kpa));
            }
            if let Some(rid) = t.reg {
                min_need = crate::js::max(min_need, or0(zones[rid].kpa));
            }
        }
        let mut allowed =
            if start_kpa < LOW_LIMIT_KPA { crate::js::min(low_drop, start_kpa - min_need) } else { start_kpa * high_pct / 100.0 };
        if start_kpa < LOW_LIMIT_KPA && allowed <= 0.0 {
            if !ends.is_empty() {
                problems
                    .push(serde_json::json!({"code": "gas.nodrop", "zone": z.id, "label": z.label, "need": min_need, "kpa": start_kpa}));
            }
            allowed = crate::js::max(allowed, 0.001);
        }
        zone_rows.push(GasZoneRow {
            id: z.id,
            label: z.label.clone(),
            reg_key: z.reg_key.clone(),
            start_kpa,
            low: start_kpa < LOW_LIMIT_KPA,
            longest_m: l,
            allowed_kpa: allowed,
            segs: Vec::new(),
            parent_zone: z.parent_zone,
        });
        for id in &z.segs {
            let Some(s) = tree.seg_of.get(id) else { continue };
            let kw = kw_below.get(id).copied().unwrap_or(0.0);
            let at = o.run_attrs.get(&s.run);
            let mut row = GasSegRow {
                id: id.clone(),
                run: s.run.clone(),
                zone: z.id,
                kw,
                cfh: flow_cfh(kw, hv),
                length_m: s.length * fit,
                used_m: l,
                label: at.map(|a| a.label.clone()).unwrap_or_default(),
                size: None,
                id_mm: None,
                drop_kpa: None,
                drop_over_used: None,
                status: "ok",
                from: s.a.clone(),
                to: s.b.clone(),
            };
            seg_index.insert(id.clone(), seg_rows.len());
            seg_rows.push(row.clone());
            zone_rows[z.id].segs.push(id.clone());
            if !(kw > 0.0) || at.is_none() || !(l > 0.0) {
                row.status = if !(kw > 0.0) { "noload" } else { "nosizes" };
                let idx = seg_rows.len() - 1;
                seg_rows[idx] = row;
                continue;
            }
            let at = at.unwrap();
            let mut pick: Option<GasSize> = None;
            for sz in &at.sizes {
                if pipe_drop(row.cfh, sz.id_mm, l, cr, start_kpa) <= allowed + 1e-12 {
                    pick = Some(sz.clone());
                    break;
                }
            }
            if pick.is_none() {
                pick = at.sizes.last().cloned();
                row.status = "toosmall";
                problems.push(serde_json::json!({"code": "gas.big", "run": s.run, "zone": z.id, "label": at.label}));
            }
            if let Some(p) = pick {
                row.size = Some(p.key.clone());
                row.id_mm = Some(p.id_mm);
                row.drop_over_used = Some(pipe_drop(row.cfh, p.id_mm, l, cr, start_kpa));
            }
            let idx = seg_rows.len() - 1;
            seg_rows[idx] = row;
        }
    }
    // pressure down the real paths with the chosen sizes (a regulator holds its outlet while its inlet allows it)
    let mut p_at: BTreeMap<String, f64> = BTreeMap::new();
    p_at.insert(o.source.to_string(), o.source_kpa);
    let mut reg_in: BTreeMap<String, f64> = BTreeMap::new();
    for id in &tree.order {
        let Some(s) = tree.seg_of.get(id) else { continue };
        let pin = p_at.get(&s.a).copied().unwrap_or(f64::NAN);
        let mut pout = pin;
        if let Some(&ri) = seg_index.get(id)
            && let Some(id_mm) = seg_rows[ri].id_mm
        {
            let d = pipe_drop(seg_rows[ri].cfh, id_mm, s.length * fit, cr, pin);
            seg_rows[ri].drop_kpa = Some(d);
            pout = pin - d;
        }
        if let Some(&rgi) = reg_at.get(&s.b) {
            let rg = &o.regulators[rgi];
            reg_in.insert(rg.key.clone(), pout);
            if pout < rg.kpa {
                problems.push(serde_json::json!({"code": "gas.reginlow", "key": rg.key, "label": rg.label, "have": pout, "want": rg.kpa}));
            }
            p_at.insert(s.b.clone(), crate::js::min(rg.kpa, pout));
        } else {
            p_at.insert(s.b.clone(), pout);
        }
    }
    let mut apps: Vec<GasAppRow> = Vec::new();
    for a in o.appliances {
        let Some(node) = &a.node else { continue };
        let Some(&z) = zone_of_node.get(node) else { continue };
        let p = p_at.get(node).copied().unwrap_or(f64::NAN);
        let ok = !(a.min_kpa > 0.0) || p >= a.min_kpa - 1e-9;
        apps.push(GasAppRow { key: a.key.clone(), label: a.label.clone(), zone: Some(z), kw: a.kw, min_kpa: or0(a.min_kpa), kpa: p, ok });
        if !ok && a.kw > 0.0 {
            problems.push(serde_json::json!({"code": "gas.low", "key": a.key, "label": a.label, "have": p, "want": a.min_kpa}));
        }
    }
    for id in &tree.cycles {
        let mut m = serde_json::Map::new();
        m.insert("code".into(), J::String("gas.loop".into()));
        m.insert("seg".into(), J::String(id.clone()));
        if let Some(r) = o.segs.iter().find(|x| &x.id == id).map(|x| x.run.clone()) {
            m.insert("run".into(), J::String(r));
        }
        problems.push(J::Object(m));
    }
    for id in &tree.unreached {
        let mut m = serde_json::Map::new();
        m.insert("code".into(), J::String("gas.nosource".into()));
        m.insert("seg".into(), J::String(id.clone()));
        if let Some(r) = o.segs.iter().find(|x| &x.id == id).map(|x| x.run.clone()) {
            m.insert("run".into(), J::String(r));
        }
        problems.push(J::Object(m));
    }
    // per run: the largest size any of its pieces needs
    let mut need: Vec<(String, (i64, String))> = Vec::new();
    for row in &seg_rows {
        let Some(size) = &row.size else { continue };
        let Some(at) = o.run_attrs.get(&row.run) else { continue };
        let i = at.sizes.iter().position(|x| &x.key == size).map_or(-1, |i| i as i64);
        match need.iter_mut().find(|(run, _)| run.as_str() == row.run.as_str()) {
            Some((_, v)) => {
                if i > v.0 {
                    *v = (i, size.clone());
                }
            }
            None => need.push((row.run.clone(), (i, size.clone()))),
        }
    }
    let proposals: Vec<GasProposal> = need
        .iter()
        .filter(|(run, v)| o.run_attrs.get(run).and_then(|a| a.current.as_deref()) != Some(v.1.as_str()))
        .map(|(guid, v)| GasProposal { guid: guid.clone(), size: v.1.clone() })
        .collect();
    GasResult {
        ok: true,
        pressure_at: p_at,
        zones: zone_rows,
        segs: seg_rows,
        apps,
        problems,
        proposals,
        reg_in,
        tree,
        params: GasParams { rd, hv, cr, fit_pct: op.fit_pct.unwrap_or(20.0), low_drop_kpa: low_drop, high_drop_pct: high_pct },
        node_zone: zone_of_node,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    fn seg(id: &str, run: &str, a: &str, b: &str, len: f64) -> Seg {
        Seg {
            id: id.into(),
            run: run.into(),
            a: a.into(),
            b: b.into(),
            verts: vec![[0.0, 0.0, 0.0], [len * 1000.0, 0.0, 0.0]],
            length: len,
            dz: 0.0,
            bends: vec![],
            valves: vec![],
        }
    }

    fn sizes(list: &[(&str, f64)]) -> Vec<GasSize> {
        list.iter().map(|(k, d)| GasSize { key: (*k).into(), id_mm: *d }).collect()
    }

    #[test]
    fn gas_equations_presets_and_size_gas_as_the_js() {
        // the equations, against hand arithmetic
        close(drop_low(0.0, 0.5, 30.0, 0.6094), 0.0);
        let hand = 0.6094 * 30.0 * (100.0 / (2313.0 * 0.5_f64.powf(2.623))).powf(1.0 / 0.541);
        close(drop_low(100.0, 0.5, 30.0, 0.6094), hand);
        let d2 = 0.6094 * 30.0 * (100.0 / (2237.0 * 0.5_f64.powf(2.623))).powf(1.0 / 0.541);
        close(drop_high(100.0, 0.5, 30.0, 0.6094, 20.0), (400.0 - d2).max(0.0).sqrt());
        close(drop_high(0.0, 0.5, 30.0, 0.6094, 20.0), 20.0);
        close(cr_for(0.60), 0.6094);
        close(cr_for(1.52), 1.2462);
        let exp = (1.2462_f64 / 0.6094).ln() / (1.52_f64 / 0.60).ln();
        close(cr_for(0.70), 0.6094 * (0.70 / 0.60_f64).powf(exp));
        close(flow_cfh(10.0, 37.3), 10.0 * 3.6 / 37.3 * 35.3146667);
        let nat = gas_preset("natural");
        assert_eq!((nat.key, nat.rd, nat.hv, nat.cr), ("natural", 0.60, 37.3, 0.6094));
        let pro = gas_preset("propane");
        assert_eq!((pro.key, pro.rd, pro.hv, pro.cr), ("propane", 1.52, 93.2, 1.2462));
        assert_eq!(gas_preset("zzz").key, "natural");
        assert_eq!(TYPICAL.len(), 9);
        assert_eq!((TYPICAL[0].key, TYPICAL[0].kw, TYPICAL[0].min_kpa), ("cooktop", 10.0, 1.0));
        assert_eq!((TYPICAL[8].key, TYPICAL[8].kw, TYPICAL[8].min_kpa), ("kitchen-range", 35.0, 1.0));

        // one low-pressure zone: source 2 kPa → R1 (10 m) → R2 (20 m) → cooktop 10 kW; 20 % allowance, 0.125 kPa allowed
        let segs = vec![seg("s1", "R1", "SRC", "N1", 10.0), seg("s2", "R2", "N1", "N2", 20.0)];
        let mut attrs: BTreeMap<String, GasRunAttrs> = BTreeMap::new();
        for run in ["R1", "R2"] {
            attrs.insert(
                run.into(),
                GasRunAttrs {
                    mat: "steel".into(),
                    sizes: sizes(&[("3/4", 20.9), ("1", 26.6), ("1-1/4", 35.0)]),
                    label: run.into(),
                    current: None,
                },
            );
        }
        let apps = vec![GasAppliance { key: "cooktop".into(), node: Some("N2".into()), kw: 10.0, min_kpa: 1.0, label: "Cooktop".into() }];
        let input = GasInput {
            segs: &segs,
            source: "SRC",
            source_kpa: 2.0,
            appliances: &apps,
            regulators: &[],
            run_attrs: &attrs,
            opts: GasOpts::default(),
        };
        let res = size_gas(&input);
        assert!(res.ok);
        assert!(res.problems.is_empty(), "{:?}", res.problems);
        assert_eq!(res.zones.len(), 1);
        let z = &res.zones[0];
        assert_eq!((z.id, z.label.as_str(), z.reg_key.as_deref(), z.parent_zone), (0, "source", None, None));
        assert!(z.low);
        close(z.start_kpa, 2.0);
        close(z.longest_m, 36.0); // 30 m + 20 %
        close(z.allowed_kpa, 0.125);
        assert_eq!(z.segs, vec!["s1".to_string(), "s2".to_string()]);
        assert_eq!(res.segs.len(), 2);
        let cfh = flow_cfh(10.0, 37.3);
        let kpa_inwc = 0.249088908333;
        let s1 = &res.segs[0];
        assert_eq!((s1.id.as_str(), s1.run.as_str(), s1.from.as_str(), s1.to.as_str(), s1.status), ("s1", "R1", "SRC", "N1", "ok"));
        close(s1.kw, 10.0);
        close(s1.cfh, cfh);
        close(s1.length_m, 12.0);
        close(s1.used_m, 36.0);
        assert_eq!(s1.size.as_deref(), Some("3/4"));
        assert_eq!(s1.id_mm, Some(20.9));
        close(s1.drop_kpa.unwrap(), drop_low(cfh, 20.9 / 25.4, 12.0 / 0.3048, 0.6094) * kpa_inwc);
        close(s1.drop_over_used.unwrap(), drop_low(cfh, 20.9 / 25.4, 36.0 / 0.3048, 0.6094) * kpa_inwc);
        let s2 = &res.segs[1];
        close(s2.length_m, 24.0);
        assert_eq!(s2.size.as_deref(), Some("3/4"));
        let pn2 = 2.0 - s1.drop_kpa.unwrap() - s2.drop_kpa.unwrap();
        assert_eq!(res.apps.len(), 1);
        let app = &res.apps[0];
        assert_eq!((app.key.as_str(), app.zone, app.ok, app.min_kpa), ("cooktop", Some(0), true, 1.0));
        close(app.kpa, pn2);
        close(res.pressure_at["N2"], pn2);
        assert_eq!(res.node_zone.get("N2"), Some(&0));
        assert_eq!(res.proposals.len(), 2);
        assert_eq!((res.proposals[0].guid.as_str(), res.proposals[0].size.as_str()), ("R1", "3/4"));
        assert_eq!((res.proposals[1].guid.as_str(), res.proposals[1].size.as_str()), ("R2", "3/4"));
        assert_eq!((res.params.fit_pct, res.params.low_drop_kpa, res.params.high_drop_pct), (20.0, 0.125, 10.0));
        close(res.params.rd, 0.60);
        close(res.params.hv, 37.3);
        close(res.params.cr, 0.6094);
        assert_eq!(res.tree.order, vec!["s1".to_string(), "s2".to_string()]);
        // a run already at its size proposes nothing
        let mut attrs2 = attrs.clone();
        attrs2.get_mut("R1").unwrap().current = Some("3/4".into());
        let res2 = size_gas(&GasInput { run_attrs: &attrs2, ..input });
        assert_eq!(res2.proposals.len(), 1);
        assert_eq!(res2.proposals[0].guid, "R2");

        // a regulator ends the source's zone and starts its own: the source's zone is sized to the regulator
        let segs = vec![seg("r0", "R0", "SRC", "REG", 10.0), seg("r1", "R1", "REG", "N2", 10.0)];
        let mut attrs3: BTreeMap<String, GasRunAttrs> = BTreeMap::new();
        for run in ["R0", "R1"] {
            attrs3.insert(
                run.into(),
                GasRunAttrs { mat: "steel".into(), sizes: sizes(&[("3/4", 20.9), ("1", 26.6)]), label: run.into(), current: None },
            );
        }
        let regs = vec![GasRegulator { key: "reg1".into(), node: Some("REG".into()), kpa: 2.0, label: "Regulator".into() }];
        let res = size_gas(&GasInput {
            segs: &segs,
            source: "SRC",
            source_kpa: 5.0,
            appliances: &apps,
            regulators: &regs,
            run_attrs: &attrs3,
            opts: GasOpts::default(),
        });
        assert!(res.problems.is_empty(), "{:?}", res.problems);
        assert_eq!(res.zones.len(), 2);
        let z0 = &res.zones[0];
        assert_eq!((z0.id, z0.reg_key.as_deref(), z0.parent_zone), (0, None, None));
        close(z0.longest_m, 12.0);
        assert_eq!(z0.segs, vec!["r0".to_string()]);
        let z1 = &res.zones[1];
        assert_eq!((z1.id, z1.label.as_str(), z1.reg_key.as_deref(), z1.parent_zone), (1, "Regulator", Some("reg1"), Some(0)));
        assert!(z1.low);
        close(z1.start_kpa, 2.0);
        close(z1.longest_m, 12.0);
        assert_eq!(z1.segs, vec!["r1".to_string()]);
        let d0 = drop_low(cfh, 20.9 / 25.4, 12.0 / 0.3048, 0.6094) * kpa_inwc;
        close(res.reg_in["reg1"], 5.0 - d0);
        close(res.apps[0].kpa, 2.0 - d0);
        assert!(res.apps[0].ok);

        // problems: off appliances and regulators, no load, too small a size, too low a pressure, no source
        let segs = vec![seg("t1", "T1", "S2", "E1", 100.0), seg("u1", "U1", "X", "Y", 5.0)];
        let attrs4: BTreeMap<String, GasRunAttrs> = [
            ("T1".to_string(), GasRunAttrs { mat: "steel".into(), sizes: sizes(&[("1/4", 5.0)]), label: "T1".into(), current: None }),
            ("U1".to_string(), GasRunAttrs { mat: "steel".into(), sizes: sizes(&[("1/2", 15.0)]), label: "U1".into(), current: None }),
        ]
        .into_iter()
        .collect();
        let apps2 = vec![
            GasAppliance { key: "big".into(), node: Some("E1".into()), kw: 30.0, min_kpa: 1.0, label: "Big".into() },
            GasAppliance { key: "off".into(), node: None, kw: 10.0, min_kpa: 1.0, label: "Off".into() },
            GasAppliance { key: "zero".into(), node: Some("E1".into()), kw: 0.0, min_kpa: 1.0, label: "Zero".into() },
        ];
        let regs = vec![GasRegulator { key: "roff".into(), node: None, kpa: 2.0, label: "Orphan".into() }];
        let res = size_gas(&GasInput {
            segs: &segs,
            source: "S2",
            source_kpa: 2.0,
            appliances: &apps2,
            regulators: &regs,
            run_attrs: &attrs4,
            opts: GasOpts::default(),
        });
        let codes: Vec<&str> = res.problems.iter().filter_map(|p| p["code"].as_str()).collect();
        for c in ["gas.off", "gas.regoff", "gas.noload", "gas.big", "gas.low", "gas.nosource"] {
            assert!(codes.contains(&c), "{c} missing from {codes:?}");
        }
        assert_eq!(res.segs.len(), 1); // the unreached segment is not in a zone
        let big = &res.segs[0];
        assert_eq!((big.id.as_str(), big.status, big.size.as_deref()), ("t1", "toosmall", Some("1/4")));
        assert!(big.drop_over_used.unwrap() > 0.125);
        let p_off = res.problems.iter().find(|p| p["code"] == "gas.off").unwrap();
        assert_eq!((p_off["key"].as_str(), p_off["label"].as_str()), (Some("off"), Some("Off")));
        let p_big = res.problems.iter().find(|p| p["code"] == "gas.big").unwrap();
        assert_eq!((p_big["run"].as_str(), p_big["zone"].as_u64(), p_big["label"].as_str()), (Some("T1"), Some(0), Some("T1")));
        let p_low = res.problems.iter().find(|p| p["code"] == "gas.low").unwrap();
        assert_eq!((p_low["key"].as_str(), p_low["want"].as_f64()), (Some("big"), Some(1.0)));
        let p_ns = res.problems.iter().find(|p| p["code"] == "gas.nosource").unwrap();
        assert_eq!((p_ns["seg"].as_str(), p_ns["run"].as_str()), (Some("u1"), Some("U1")));
        // a cycle segment, no pressure at the source, no drop left for the appliance
        let cyc = vec![seg("c1", "C1", "S2", "A", 5.0), seg("c2", "C2", "A", "B", 5.0), seg("c3", "C3", "B", "A", 5.0)];
        let attrs6: BTreeMap<String, GasRunAttrs> = ["C1", "C2", "C3"]
            .iter()
            .map(|r| {
                (r.to_string(), GasRunAttrs { mat: "steel".into(), sizes: sizes(&[("3/4", 20.9)]), label: r.to_string(), current: None })
            })
            .collect();
        let res = size_gas(&GasInput {
            segs: &cyc,
            source: "S2",
            source_kpa: 2.0,
            appliances: &[],
            regulators: &[],
            run_attrs: &attrs6,
            opts: GasOpts::default(),
        });
        let p_loop = res.problems.iter().find(|p| p["code"] == "gas.loop").unwrap();
        assert_eq!((p_loop["seg"].as_str(), p_loop["run"].as_str()), (Some("c3"), Some("C3")));
        let segs3 = vec![seg("t1", "T1", "S2", "E1", 10.0)];
        let attrs5: BTreeMap<String, GasRunAttrs> =
            [("T1".to_string(), GasRunAttrs { mat: "steel".into(), sizes: sizes(&[("3/4", 20.9)]), label: "T1".into(), current: None })]
                .into_iter()
                .collect();
        let apps3 = vec![GasAppliance { key: "a".into(), node: Some("E1".into()), kw: 10.0, min_kpa: 1.0, label: "A".into() }];
        let zero = size_gas(&GasInput {
            segs: &segs3,
            source: "S2",
            source_kpa: 0.0,
            appliances: &apps3,
            regulators: &[],
            run_attrs: &attrs5,
            opts: GasOpts::default(),
        });
        assert!(zero.problems.iter().any(|p| p["code"] == "gas.nopressure" && p["zone"].as_u64() == Some(0)));
        let nodrop = size_gas(&GasInput {
            segs: &segs3,
            source: "S2",
            source_kpa: 1.0,
            appliances: &apps3,
            regulators: &[],
            run_attrs: &attrs5,
            opts: GasOpts::default(),
        });
        let nd = nodrop.problems.iter().find(|p| p["code"] == "gas.nodrop").unwrap();
        assert_eq!((nd["zone"].as_u64(), nd["need"].as_f64(), nd["kpa"].as_f64()), (Some(0), Some(1.0), Some(1.0)));
        close(nodrop.zones[0].allowed_kpa, 0.001);
    }
}
