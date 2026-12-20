//! mep/manifold.js — pipe a heating manifold's zone (0.14): the generator (boiler or heat pump) to the manifold's inlet
//! pair, and one flow and one return pipe from the manifold to each radiator. DOM-free. The pipes are ordinary runs
//! fixed to the ports (`mep_write::place_run_in`), so Properties, schedules, the Connections check and the IFC port
//! connections are the existing ones.
//!
//!   `radiators_for(w, manifold_guid)` → the radiators and convectors of the manifold's level whose two connections are
//!       still free (`run.ends` and the underfloor loops' manifold outlets count as used)
//!   `generators_for(w, manifold_guid)` → the equipment of that level with a free heating-water outlet and inlet
//!   `plan_manifold(w, o)` → { outlets, change, specs, pairs, failed, mains }
//!       outlets: a manifold with nothing on its outlets gets exactly one pair per radiator (at least 2, the kind's
//!       minimum); one that is already piped keeps its count and uses its free pairs. A manifold with nothing on its
//!       inlet takes the generator's connection size (`change` = the values to give `change_equipment`).
//!       The routes are a first draft: right-angle legs just above the level (flow at z, return 50 mm higher), each
//!       pipe in its own lane in front of the manifold (u = along the bars, v = out from the wall). Walls and other
//!       services are NOT avoided, and no flow, pressure or balancing is worked out. Each pipe must lay out
//!       (`mep_write::plan_layout`); one that does not is left for the person and named in `failed`.
//!
//! `connectManifold(plan, manifoldGuid)` (the model op / journal layer: `op`, `merge_journals`, `place_run`,
//! `change_equipment`) waits on the model-ops layer and is not ported here yet.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value as J;

use crate::api::R;
use crate::draw::writer::W;
use crate::mep_equipment::{ReadEquipment, equipment_values, ports_at, read_equipment_ifc};
use crate::mep_model::{Run, RunEnd, read_runs, run_defaults};
use crate::mep_pipes::sizes_for;
use crate::mep_ufh_model::read_loops;
use crate::mep_write::{plan_layout, plan_run};

/// A manifold has 2–12 outlet pairs (`MANIFOLD_MAX`).
pub const MANIFOLD_MAX: usize = 12;

/// `refuse(key, fill)`'s error: the language key and the numbers its message fills.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifoldErr {
    pub key: &'static str,
    pub fill: BTreeMap<String, f64>,
}

impl std::fmt::Display for ManifoldErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.key)
    }
}

fn refuse(key: &'static str, fill: &[(&str, f64)]) -> ManifoldErr {
    ManifoldErr { key, fill: fill.iter().map(|(k, v)| ((*k).to_string(), *v)).collect() }
}

fn equip_err(e: crate::mep_equipment::EquipError) -> ManifoldErr {
    ManifoldErr { key: e.key, fill: BTreeMap::new() }
}

fn j_num(v: Option<&J>) -> f64 {
    match v {
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

/// `r.ends` ports used by the runs, plus the underfloor loops' manifold outlets (FX.889).
fn used_ports(w: &mut W) -> R<BTreeSet<String>> {
    let mut used: BTreeSet<String> = BTreeSet::new();
    for r in read_runs(w)? {
        for e in r.ends.iter().flatten() {
            used.insert(format!("{}#{}", e.eq, e.port));
        }
    }
    for l in read_loops(w)? {
        used.insert(format!("{}#flow-{}", l.manifold, l.outlet));
        used.insert(format!("{}#return-{}", l.manifold, l.outlet));
    }
    Ok(used)
}

fn is_heater(kind: &str) -> bool {
    kind == "radiator" || kind == "convector"
}

fn ports_of(eq: &ReadEquipment) -> Result<Vec<crate::mep_equipment::PlacedPort>, ManifoldErr> {
    ports_at(&eq.kind, &eq.values, eq.x, eq.y, eq.z, eq.rot).map_err(equip_err)
}

/// The free heating-water connections of a piece: `flow` (a pipe out of it) and `ret` (a pipe into it).
fn heat_ports(
    eq: &ReadEquipment,
    used: &BTreeSet<String>,
) -> Result<(Option<crate::mep_equipment::PlacedPort>, Option<crate::mep_equipment::PlacedPort>), ManifoldErr> {
    let free: Vec<crate::mep_equipment::PlacedPort> = ports_of(eq)?
        .into_iter()
        .filter(|p| p.port.kind == "pipe" && p.port.system == "hhw" && !used.contains(&format!("{}#{}", eq.guid, p.port.name)))
        .collect();
    let flow = free.iter().find(|p| p.port.direction == "out").cloned();
    let ret = free.iter().find(|p| p.port.direction == "in").cloned();
    Ok((flow, ret))
}

struct Ctx {
    eqs: Vec<ReadEquipment>,
    mf: ReadEquipment,
    used: BTreeSet<String>,
}

fn context(w: &mut W, guid: &str) -> Result<Ctx, ManifoldErr> {
    let eqs = read_equipment_ifc(w).map_err(|_| refuse("mep.err.none", &[]))?;
    let mf = eqs.iter().find(|e| e.guid == guid && e.kind == "manifold").cloned().ok_or_else(|| refuse("mep.err.none", &[]))?;
    let used = used_ports(w).map_err(|_| refuse("mep.err.none", &[]))?;
    Ok(Ctx { eqs, mf, used })
}

/// `radiatorsFor(w, manifoldGuid)`: the radiators and convectors of the manifold's level whose two connections are free.
pub fn radiators_for(w: &mut W, manifold_guid: &str) -> Result<Vec<ReadEquipment>, ManifoldErr> {
    let c = context(w, manifold_guid)?;
    Ok(c.eqs
        .into_iter()
        .filter(|e| {
            is_heater(&e.kind)
                && e.storey == c.mf.storey
                && ["flow", "return"].iter().all(|n| !c.used.contains(&format!("{}#{}", e.guid, n)))
        })
        .collect())
}

/// `generatorsFor(w, manifoldGuid)`: the equipment of that level with a free heating-water outlet and inlet.
pub fn generators_for(w: &mut W, manifold_guid: &str) -> Result<Vec<ReadEquipment>, ManifoldErr> {
    let c = context(w, manifold_guid)?;
    let mut out: Vec<ReadEquipment> = Vec::new();
    for e in c.eqs.iter().filter(|e| e.guid != c.mf.guid && e.kind != "manifold" && !is_heater(&e.kind) && e.storey == c.mf.storey) {
        let (flow, ret) = heat_ports(e, &c.used)?;
        if flow.is_some() && ret.is_some() {
            out.push(e.clone());
        }
    }
    Ok(out)
}

/// One end of a pipe: the equipment (guid) and the port name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifoldEnd {
    pub eq: String,
    pub port: String,
}

/// A pipe spec for the run model (`place_run` takes these).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifoldSpec {
    pub storey: String,
    pub kind: &'static str,
    pub system: String,
    pub mat: String,
    pub cls: String,
    pub size: String,
    pub slope: f64,
    pub flow: f64,
    pub points: Vec<[f64; 3]>,
    /// [start, end]: flow pipes leave the manifold and end on the radiator; return pipes the other way round.
    pub ends: [ManifoldEnd; 2],
}

/// What a pipe that does not lay out was for: the piece (guid) and which end (`flow` / `return` / `main-flow` …).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifoldWhat {
    pub guid: String,
    pub end: String,
}

/// One radiator on one outlet pair.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifoldPair {
    pub radiator: String,
    pub outlet: usize,
}

/// `changeEquipment`'s values: what the manifold's own values must be changed to (outlets, main).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifoldChange {
    pub values: BTreeMap<String, String>,
}

/// `planManifold`'s answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifoldPlan {
    pub outlets: usize,
    pub change: Option<ManifoldChange>,
    pub specs: Vec<ManifoldSpec>,
    pub pairs: Vec<ManifoldPair>,
    pub failed: Vec<ManifoldWhat>,
    pub mains: i64,
}

/// `planManifold`'s options.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ManifoldOpt {
    pub manifold: String,
    pub radiators: Vec<String>,
    pub generator: Option<String>,
    /// the pipe height above the level (None = 40)
    pub z: Option<f64>,
    /// the storey's guid the specs are for
    pub storey_guid: String,
}

fn local(p: [f64; 3], mf: &ReadEquipment) -> [f64; 2] {
    let a = mf.rot * std::f64::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    [(p[0] - mf.x) * c + (p[1] - mf.y) * s, -(p[0] - mf.x) * s + (p[1] - mf.y) * c]
}

fn world(u: f64, v: f64, h: f64, mf: &ReadEquipment) -> [f64; 3] {
    let a = mf.rot * std::f64::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    [mf.x + u * c - v * s, mf.y + u * s + v * c, h]
}

/// Rounded to 0.001, a point closer than 2 mm to the previous one dropped, and a point in the middle of a straight line
/// dropped.
fn tidy(pts: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for p in pts {
        let q =
            [crate::js::round(p[0] * 1000.0) / 1000.0, crate::js::round(p[1] * 1000.0) / 1000.0, crate::js::round(p[2] * 1000.0) / 1000.0];
        if let Some(a) = out.last() {
            let d = (q[0] - a[0]).hypot(q[1] - a[1]).hypot(q[2] - a[2]);
            if d < 2.0 {
                continue;
            }
            if let Some(b) = out.get(out.len().wrapping_sub(2)) {
                let u = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                let v = [q[0] - a[0], q[1] - a[1], q[2] - a[2]];
                let cross = (u[1] * v[2] - u[2] * v[1]).hypot(u[2] * v[0] - u[0] * v[2]).hypot(u[0] * v[1] - u[1] * v[0]);
                let lu = u[0].hypot(u[1]).hypot(u[2]);
                let lv = v[0].hypot(v[1]).hypot(v[2]);
                if cross < 1e-3 * lu * lv && u[0] * v[0] + u[1] * v[1] + u[2] * v[2] > 0.0 {
                    out.pop();
                }
            }
        }
        out.push(q);
    }
    out
}

fn pipe_run_for_layout(spec: &ManifoldSpec) -> Run {
    Run {
        id: 0.0,
        guid: "x".into(),
        storey: None,
        kind: spec.kind.to_string(),
        system: spec.system.clone(),
        points: spec.points.clone(),
        mat: spec.mat.clone(),
        cls: spec.cls.clone(),
        size: spec.size.clone(),
        shape: "round".into(),
        flex: false,
        w: 0.0,
        h: 0.0,
        slope: spec.slope,
        flow: spec.flow,
        role: String::new(),
        junction: None,
        valves: Vec::new(),
        ends: [
            Some(RunEnd { eq: spec.ends[0].eq.clone(), port: spec.ends[0].port.clone() }),
            Some(RunEnd { eq: spec.ends[1].eq.clone(), port: spec.ends[1].port.clone() }),
        ],
        instruments: Vec::new(),
        instruments_set: false,
        insulation: 0.0,
        spool_max: 0.0,
        line: String::new(),
        open_why: String::new(),
        open_why_set: false,
        field_welds: Vec::new(),
        parts: Vec::new(),
    }
}

struct Pending {
    spec: ManifoldSpec,
    what: ManifoldWhat,
}

/// `planManifold(w, o)`: the generator → manifold mains and the manifold → radiator pairs.
pub fn plan_manifold(w: &mut W, o: &ManifoldOpt) -> Result<ManifoldPlan, ManifoldErr> {
    let c = context(w, &o.manifold)?;
    let mf = c.mf.clone();
    let used = c.used;
    let z = o.z.filter(|v| v.is_finite()).unwrap_or(40.0);
    let by_guid: BTreeMap<String, usize> = c.eqs.iter().enumerate().map(|(i, e)| (e.guid.clone(), i)).collect();
    let rads: Vec<usize> = o
        .radiators
        .iter()
        .filter_map(|g| by_guid.get(g).copied())
        .filter(|&i| {
            let e = &c.eqs[i];
            is_heater(&e.kind) && e.storey == mf.storey && ["flow", "return"].iter().all(|n| !used.contains(&format!("{}#{}", e.guid, n)))
        })
        .collect();
    if rads.is_empty() && o.generator.is_none() {
        return Err(refuse("mep.mf.err.nothing", &[]));
    }
    // ---- one pair of outlets for each radiator
    let have = j_num(mf.values.get("outlets"));
    let have_n = if have.is_finite() && have > 0.0 { have as usize } else { 0 };
    let piped =
        (1..=have_n).any(|i| used.contains(&format!("{}#flow-{}", mf.guid, i)) || used.contains(&format!("{}#return-{}", mf.guid, i)));
    let mut outlets = have_n;
    if !piped && !rads.is_empty() {
        outlets = std::cmp::max(2, rads.len());
    }
    if outlets > MANIFOLD_MAX {
        return Err(refuse("mep.mf.err.toomany", &[("n", rads.len() as f64), ("max", MANIFOLD_MAX as f64)]));
    }
    let free: Vec<usize> = (1..=outlets)
        .filter(|i| !used.contains(&format!("{}#flow-{}", mf.guid, i)) && !used.contains(&format!("{}#return-{}", mf.guid, i)))
        .collect();
    if rads.len() > free.len() {
        return Err(refuse("mep.mf.err.full", &[("n", rads.len() as f64), ("free", free.len() as f64)]));
    }
    let gen_i: Option<usize> = o.generator.as_ref().and_then(|g| by_guid.get(g).copied());
    let gp = match gen_i {
        Some(gi) => Some(heat_ports(&c.eqs[gi], &used)?),
        None => None,
    };
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    if outlets != have_n {
        values.insert("outlets".into(), outlets.to_string());
    }
    let inlet_free = !used.contains(&format!("{}#main-flow", mf.guid)) && !used.contains(&format!("{}#main-return", mf.guid));
    let gp_flow = gp.as_ref().and_then(|(f, _)| f.clone());
    if inlet_free
        && let Some(f) = &gp_flow
        && let Some(nominal) = f.port.nominal.as_deref()
        && !nominal.is_empty()
        && Some(nominal) != mf.values.get("main").and_then(|v| v.as_str())
    {
        // the inlet takes the generator's size, so the joint is not a size mismatch
        values.insert("main".into(), nominal.to_string());
    }
    let change = if values.is_empty() { None } else { Some(ManifoldChange { values: values.clone() }) };
    let mut given: BTreeMap<String, J> = mf.values.clone();
    for (k, v) in &values {
        given.insert(k.clone(), J::String(v.clone()));
    }
    let new_values = equipment_values("manifold", &given).map_err(equip_err)?;
    let eq = ReadEquipment { values: new_values, ..mf.clone() };
    let mports: BTreeMap<String, crate::mep_equipment::PlacedPort> = ports_at(&eq.kind, &eq.values, eq.x, eq.y, eq.z, eq.rot)
        .map_err(equip_err)?
        .into_iter()
        .map(|p| (p.port.name.clone(), p))
        .collect();
    let main_flow = mports.get("main-flow").cloned().ok_or_else(|| refuse("mep.err.none", &[]))?;
    let storey = o.storey_guid.clone();
    let base = run_defaults("pipe", "hhw", "", "us", None);
    let bmat = base.get("mat").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let bcls = base.get("cls").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let bsize = base.get("size").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let sizes = sizes_for(&bmat, &bcls, None);
    let pipe = |nominal: &str, system: &str| -> ManifoldSpec {
        ManifoldSpec {
            storey: storey.clone(),
            kind: "pipe",
            system: system.to_string(),
            mat: bmat.clone(),
            cls: bcls.clone(),
            size: if sizes.iter().any(|s| s == nominal) { nominal.to_string() } else { bsize.clone() },
            slope: 0.0,
            flow: 0.0,
            points: Vec::new(),
            ends: [ManifoldEnd::default(), ManifoldEnd::default()],
        }
    };
    let mut pending: Vec<Pending> = Vec::new();
    let mut pairs: Vec<ManifoldPair> = Vec::new();

    // ---- manifold → radiators, in the order of the radiators along the manifold's bars
    let mut order: Vec<(usize, f64)> = rads.iter().map(|&ri| (ri, local([c.eqs[ri].x, c.eqs[ri].y, 0.0], &mf)[0])).collect();
    order.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut lane = 0i64;
    for (k, &(ri, _)) in order.iter().enumerate() {
        let r = &c.eqs[ri];
        let i = free[k];
        let rports: BTreeMap<String, crate::mep_equipment::PlacedPort> =
            ports_of(r)?.into_iter().map(|p| (p.port.name.clone(), p)).collect();
        pairs.push(ManifoldPair { radiator: r.guid.clone(), outlet: i });
        for side in ["flow", "return"] {
            let out = mports.get(&format!("{side}-{i}")).cloned().ok_or_else(|| refuse("mep.err.none", &[]))?;
            let to = rports.get(side).cloned().ok_or_else(|| refuse("mep.err.none", &[]))?;
            let mut h = if side == "flow" { z } else { z + 50.0 };
            if (to.at[2] - h).abs() > 2.0 && (to.at[2] - h).abs() < 100.0 {
                // the riser at the radiator needs room for its two elbows
                h = to.at[2] - 100.0;
            }
            let stub = [to.at[0] + to.axis[0] * 120.0, to.at[1] + to.axis[1] * 120.0, to.at[2] + to.axis[2] * 120.0];
            let [ou, ov] = local(out.at, &mf);
            let [eu, ev] = local(stub, &mf);
            let d = 300.0 + 45.0 * lane as f64;
            lane += 1;
            let mut path: Vec<[f64; 3]> = vec![out.at, world(ou, ov, h, &mf)];
            if (eu - ou).abs() < 150.0 {
                path.push(world(ou, ev, h, &mf));
            } else {
                path.push(world(ou, d, h, &mf));
                path.push(world(eu, d, h, &mf));
            }
            path.push(world(eu, ev, h, &mf));
            path.push([stub[0], stub[1], to.at[2]]);
            path.push(to.at);
            let ends = [
                ManifoldEnd { eq: mf.guid.clone(), port: format!("{side}-{i}") },
                ManifoldEnd { eq: r.guid.clone(), port: side.to_string() },
            ];
            let pts = tidy(&path);
            let mut spec = pipe(to.port.nominal.as_deref().unwrap_or(""), &main_flow.port.system);
            spec.points = if side == "flow" { pts.clone() } else { pts.iter().rev().copied().collect() };
            spec.ends = if side == "flow" { ends } else { [ends[1].clone(), ends[0].clone()] };
            pending.push(Pending { spec, what: ManifoldWhat { guid: r.guid.clone(), end: side.to_string() } });
        }
    }

    // ---- generator → manifold
    let mut mains = 0i64;
    if let Some((gp_flow, gp_ret)) = &gp {
        let gi = gen_i.unwrap_or(0);
        let gen_eq = &c.eqs[gi];
        for side in ["flow", "return"] {
            let from = if side == "flow" { gp_flow.clone() } else { gp_ret.clone() };
            let name = format!("main-{side}");
            let to = mports.get(&name).cloned().ok_or_else(|| refuse("mep.err.none", &[]))?;
            let Some(from) = from else { continue };
            if used.contains(&format!("{}#{name}", mf.guid)) {
                continue;
            }
            let stub = if side == "flow" { 180.0 } else { 330.0 };
            let z_main = if side == "flow" { to.at[2] } else { to.at[2] - 150.0 };
            let first: Vec<[f64; 3]> = if from.axis[2].abs() > 0.9 {
                vec![[
                    from.at[0],
                    from.at[1],
                    if from.axis[2] < 0.0 {
                        crate::js::min(from.at[2] - 120.0, z_main)
                    } else {
                        crate::js::max(from.at[2] + 120.0, z_main)
                    },
                ]]
            } else {
                let q = [from.at[0] + from.axis[0] * 150.0, from.at[1] + from.axis[1] * 150.0, from.at[2] + from.axis[2] * 150.0];
                vec![q, [q[0], q[1], z_main]]
            };
            let last = *first.last().unwrap_or(&from.at);
            let run = last[2];
            let [pu, pv] = local(last, &mf);
            let [mu, mv] = local(to.at, &mf);
            let su = mu - stub;
            // nearly in line with the inlet, or beyond it: round in front, so no leg is too short for its elbows
            let across: Vec<[f64; 3]> = if (pv - mv).abs() < 150.0 || pu > su {
                vec![world(pu, mv + 350.0, run, &mf), world(su, mv + 350.0, run, &mf)]
            } else {
                vec![world(su, pv, run, &mf)]
            };
            let mut path: Vec<[f64; 3]> = vec![from.at];
            path.extend(first.iter().copied());
            path.extend(across.iter().copied());
            path.push(world(su, mv, run, &mf));
            path.push(world(su, mv, to.at[2], &mf));
            path.push(to.at);
            let ends = [
                ManifoldEnd { eq: gen_eq.guid.clone(), port: from.port.name.clone() },
                ManifoldEnd { eq: mf.guid.clone(), port: name.clone() },
            ];
            let pts = tidy(&path);
            let mut spec = pipe(to.port.nominal.as_deref().unwrap_or(""), &main_flow.port.system);
            spec.points = if side == "flow" { pts.clone() } else { pts.iter().rev().copied().collect() };
            spec.ends = if side == "flow" { ends } else { [ends[1].clone(), ends[0].clone()] };
            pending.push(Pending { spec, what: ManifoldWhat { guid: gen_eq.guid.clone(), end: name } });
            mains += 1;
        }
    }

    // each pipe must lay out; one that does not is left for the person and named
    let mut failed: Vec<ManifoldWhat> = Vec::new();
    let mut specs: Vec<ManifoldSpec> = Vec::new();
    for p in pending {
        let run = pipe_run_for_layout(&p.spec);
        let mut prs = vec![plan_run(&run, None)];
        match plan_layout(&mut prs) {
            Ok(_) => specs.push(p.spec),
            Err(_) => failed.push(p.what),
        }
    }
    let failed_mains = failed.iter().filter(|f| f.end.starts_with("main-")).count() as i64;
    Ok(ManifoldPlan { outlets, change, specs, pairs, failed, mains: mains - failed_mains })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::draw::place::Placer;
    use std::sync::Arc;

    fn open() -> Editor {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap()
    }

    fn guid_of(w: &mut W, id: cc_io_ifc::model::Id) -> String {
        w.line(id).unwrap().unwrap().a("GlobalId").val().string()
    }

    #[test]
    fn manifold_plan_on_the_house_model() {
        assert_eq!(MANIFOLD_MAX, 12);
        let mut ed = open();
        let storey = ed.api.ids("IFCBUILDINGSTOREY", false)[0];
        let storey_guid = ed.api.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let place = |ed: &mut Editor, spec: serde_json::Value| -> cc_io_ifc::model::Id {
            let mut pl = Placer::new(&mut ed.api).unwrap();
            pl.place_equipment_item(&spec).unwrap().id
        };
        let mf = place(
            &mut ed,
            serde_json::json!({"kind": "manifold", "storey": storey_guid, "x": 0, "y": 0, "z": 0, "rot": 0, "tag": "MF-1",
                "values": {"outlets": "4", "pitch": 50, "main": "1", "size": "1/2", "system": "hhw"}}),
        );
        let r1 = place(
            &mut ed,
            serde_json::json!({"kind": "radiator", "storey": storey_guid, "x": 1000, "y": 0, "z": 0, "rot": 0, "tag": "R-1", "values": {}}),
        );
        let r2 = place(
            &mut ed,
            serde_json::json!({"kind": "radiator", "storey": storey_guid, "x": 3000, "y": 0, "z": 0, "rot": 0, "tag": "R-2", "values": {}}),
        );
        let boiler = place(
            &mut ed,
            serde_json::json!({"kind": "boiler", "storey": storey_guid, "x": 2000, "y": 2000, "z": 0, "rot": 0, "tag": "B-1", "values": {}}),
        );
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mf_guid = guid_of(&mut w, mf);
        let r1_guid = guid_of(&mut w, r1);
        let r2_guid = guid_of(&mut w, r2);
        let b_guid = guid_of(&mut w, boiler);

        // the pieces around the manifold: two radiators and a boiler (a generator)
        let rads = radiators_for(&mut w, &mf_guid).unwrap();
        assert_eq!(rads.len(), 2);
        assert!(rads.iter().all(|e| e.kind == "radiator"));
        let gens = generators_for(&mut w, &mf_guid).unwrap();
        assert_eq!(gens.len(), 1);
        assert_eq!(gens[0].guid, b_guid);
        // an unknown manifold: no piece
        assert_eq!(radiators_for(&mut w, "nope").unwrap_err().key, "mep.err.none");

        // nothing to pipe: the refusal
        let e = plan_manifold(
            &mut w,
            &ManifoldOpt { manifold: mf_guid.clone(), radiators: Vec::new(), generator: None, z: None, storey_guid: storey_guid.clone() },
        )
        .unwrap_err();
        assert_eq!(e.key, "mep.mf.err.nothing");
        // a piece that is not a heater is not a radiator
        let e = plan_manifold(
            &mut w,
            &ManifoldOpt {
                manifold: mf_guid.clone(),
                radiators: vec![b_guid.clone()],
                generator: None,
                z: None,
                storey_guid: storey_guid.clone(),
            },
        )
        .unwrap_err();
        assert_eq!(e.key, "mep.mf.err.nothing");

        // the plan: the radiators and the boiler
        let plan = plan_manifold(
            &mut w,
            &ManifoldOpt {
                manifold: mf_guid.clone(),
                radiators: vec![r2_guid.clone(), r1_guid.clone()],
                generator: Some(b_guid.clone()),
                z: Some(40.0),
                storey_guid: storey_guid.clone(),
            },
        )
        .unwrap();
        // a manifold with nothing on its outlets takes one pair per radiator (at least 2)
        assert_eq!(plan.outlets, 2);
        let ch = plan.change.as_ref().expect("the manifold's values change");
        assert_eq!(ch.values.get("outlets").map(String::as_str), Some("2"));
        // the inlet takes the generator's connection size (the boiler's 1-1/2 in)
        assert_eq!(ch.values.get("main").map(String::as_str), Some("1-1/2"));
        assert_eq!(plan.pairs.len(), 2);
        assert_eq!((plan.pairs[0].radiator.as_str(), plan.pairs[0].outlet), (r1_guid.as_str(), 1));
        assert_eq!((plan.pairs[1].radiator.as_str(), plan.pairs[1].outlet), (r2_guid.as_str(), 2));
        assert_eq!(plan.specs.len(), 6, "2 radiators × 2 + 2 mains: {:?}", plan.failed);
        assert!(plan.failed.is_empty(), "{:?}", plan.failed);
        assert_eq!(plan.mains, 2);
        let base = run_defaults("pipe", "hhw", "", "us", None);
        let bmat = base.get("mat").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let bcls = base.get("cls").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let bsize = base.get("size").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let sizes = sizes_for(&bmat, &bcls, None);
        for s in &plan.specs {
            assert_eq!(
                (s.kind, s.system.as_str(), s.mat.as_str(), s.cls.as_str(), s.slope, s.flow),
                ("pipe", "hhw", bmat.as_str(), bcls.as_str(), 0.0, 0.0)
            );
            assert_eq!(s.storey, storey_guid);
            assert!(s.points.len() >= 2);
            let nominal = s.ends.iter().find(|e| e.eq != mf_guid && e.eq != b_guid).map(|_| ()).is_some();
            let _ = nominal;
            assert!(s.size == bsize || sizes.contains(&s.size), "{} not in the table and not the default", s.size);
        }
        // the flow pipes leave the manifold and end on the radiator; the return pipes the other way round
        let rad_pipe = |rad: &str, side: &str| -> &ManifoldSpec {
            plan.specs
                .iter()
                .find(|s| s.ends.iter().any(|e| e.eq == rad && e.port == side))
                .unwrap_or_else(|| panic!("no {side} pipe to {rad}"))
        };
        for (rad, outlet, side) in [
            (r1_guid.as_str(), 1usize, "flow"),
            (r1_guid.as_str(), 1, "return"),
            (r2_guid.as_str(), 2, "flow"),
            (r2_guid.as_str(), 2, "return"),
        ] {
            let s = rad_pipe(rad, side);
            let mf_port = format!("{side}-{outlet}");
            if side == "flow" {
                assert_eq!((s.ends[0].eq.as_str(), s.ends[0].port.as_str()), (mf_guid.as_str(), mf_port.as_str()));
                assert_eq!((s.ends[1].eq.as_str(), s.ends[1].port.as_str()), (rad, side));
            } else {
                assert_eq!((s.ends[0].eq.as_str(), s.ends[0].port.as_str()), (rad, side));
                assert_eq!((s.ends[1].eq.as_str(), s.ends[1].port.as_str()), (mf_guid.as_str(), mf_port.as_str()));
            }
        }
        // the mains run from the boiler's supply/return to the manifold's main-flow/main-return
        let m_flow = plan.specs.iter().find(|s| s.ends[1].port == "main-flow").expect("main-flow");
        assert_eq!(
            (m_flow.ends[0].eq.as_str(), m_flow.ends[0].port.as_str(), m_flow.ends[1].eq.as_str()),
            (b_guid.as_str(), "supply", mf_guid.as_str())
        );
        let m_ret = plan.specs.iter().find(|s| s.ends[0].port == "main-return").expect("main-return");
        assert_eq!(
            (m_ret.ends[0].eq.as_str(), m_ret.ends[1].eq.as_str(), m_ret.ends[1].port.as_str()),
            (mf_guid.as_str(), b_guid.as_str(), "return")
        );
    }
}
