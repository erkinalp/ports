//! mep/route-systems.js — BimCraft's adapter for the three siblings of MEP.1 (0.10): no DOM. The engines are shared
//! (`mep_route_gravity`, `mep_route_water`, `mep_route_refrigerant`); this module reads the model for them (fixture
//! connectors, equipment ports, the tables of the plumbing standard in force) and draws what they find as ordinary runs
//! (specs the run model's `place_run` takes), so fittings, ports, systems and IfcRelConnectsPorts are the run model's own.
//!
//!   `plan_drain(w, o)`        MEP.2 sanitary drainage by gravity — sizes by the fixture units of `mep_fixtures` under
//!                             `std` (IPC DFU for 'us', NBR 8160 UHC for 'br'); slopes by `mep_pipes::drain_slope`;
//!                             capacities by `mep_drainage::capacity`
//!   `plan_water_systems(w, o)` MEP.3 cold and hot water (`mep_route_water`), the hot supply beside the cold
//!                             (`boxes_of_runs(cold, 25, 100)`, `snap: 100`, `relax: true`), a fixture's own hot
//!                             connector when its family has one (`hot_ports`), else `hot_from` (100 mm); a loop to a
//!                             real 'hwr' port exact, any other port 150 mm short and open (never a wrong connection)
//!   `plan_refrigerant(w, o)`  MEP.4 split / multi-split / VRF (`mep_route_refrigerant`): the branch kits are
//!                             equipment (a refnet joint on each line) and every run end is fixed to the port it stands
//!                             on; optional condensate drains (`plan_drainage`, capacity ∞: the unit's own drain size
//!                             is the floor)
//! A drafting aid: no code compliance is claimed; the person checks the design.

use std::collections::BTreeMap;

use serde_json::{Map, Value as J};

use crate::api::{JsErr, R};
use crate::draw::writer::W;
use crate::mep_drainage::capacity as drainage_capacity;
use crate::mep_equipment::{ReadEquipment, ports_at, read_equipment_ifc};
use crate::mep_fixtures::fixture_of;
use crate::mep_flow::{Curve, default_curve, default_wsfu, demand_for, hazen_williams, hw_c, pipe_k};
use crate::mep_hvac::{CAPACITIES, line_set_for, od_choice};
use crate::mep_layout::{LayRun, mep_layout, run_vertices};
use crate::mep_model::{Run, read_runs, run_defaults, section_of};
use crate::mep_pipes::{drain_slope, pipe_size, sizes_for};
use crate::mep_route::Box3;
use crate::mep_route_gravity::{
    DrainFailed, DrainFixture, DrainJunction, DrainOpt, DrainOutlet, DrainPlan, DrainRules, DrainSize, DrainStackIn, DrainVent, VentCheck,
    plan_drainage,
};
use crate::mep_route_refrigerant::{
    RefEnd, RefKit, RefLimits, RefOpt, RefOutdoor, RefPart, RefPlan, RefRules, RefSize, RefUnit, plan_refrigerant as plan_pairs,
};
use crate::mep_route_water::{
    WaterFailed, WaterFixture, WaterK, WaterLoopOpt, WaterLoopTo, WaterOpt, WaterPlan, WaterPressure, WaterRules, WaterRun, WaterSize,
    boxes_of_runs, hot_from, plan_water,
};
use crate::mep_write::read_fixture_ports;
use crate::pipe_specs::SpecRegistry;
use cc_io_ifc::model::Id;

fn err(key: &str) -> JsErr {
    JsErr(key.to_string())
}

/// `axisOf(d, fb)`: the dominant axis of a direction as a unit vector, else the fallback, else +Z.
pub fn axis_of(d: Option<[f64; 3]>, fb: Option<[f64; 3]>) -> [f64; 3] {
    let src = d.or(fb).unwrap_or([0.0, 0.0, 1.0]);
    let a = [
        if src[0].abs() > 0.9 { src[0].signum() } else { 0.0 },
        if src[1].abs() > 0.9 { src[1].signum() } else { 0.0 },
        if src[2].abs() > 0.9 { src[2].signum() } else { 0.0 },
    ];
    if a.iter().any(|v| *v != 0.0) { a } else { fb.unwrap_or([0.0, 0.0, 1.0]) }
}

/// `"1-1/4"` → 1.25 (a nominal pipe size name in inches).
pub fn eval_nps(s: &str) -> f64 {
    s.split('-')
        .map(|part| match part.split_once('/') {
            Some((a, b)) => a.parse::<f64>().unwrap_or(0.0) / b.parse::<f64>().unwrap_or(0.0),
            None => part.parse::<f64>().unwrap_or(0.0),
        })
        .sum()
}

/// One row of the size table: key, nominal (mm for metric, inch for NPS), outside and inside diameter (mm), drain slope.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PipeSizeRow {
    pub key: String,
    pub nominal: f64,
    pub od: f64,
    pub id: f64,
    pub slope: Option<f64>,
}

fn pipe_run(kind: &'static str, mat: &str, cls: &str, size: &str) -> Run {
    Run {
        id: 0.0,
        guid: String::new(),
        storey: None,
        kind: kind.to_string(),
        system: String::new(),
        points: Vec::new(),
        mat: mat.to_string(),
        cls: cls.to_string(),
        size: size.to_string(),
        shape: "round".into(),
        flex: false,
        w: 0.0,
        h: 0.0,
        slope: 0.0,
        flow: 0.0,
        role: String::new(),
        junction: None,
        valves: Vec::new(),
        ends: [None, None],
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

/// `sizeTable(mat, cls)`: the sizes of a material and class with their nominal, od, id and drain slope.
pub fn size_table(mat: &str, cls: &str, reg: Option<&SpecRegistry>) -> Vec<PipeSizeRow> {
    let mut out: Vec<PipeSizeRow> = Vec::new();
    for key in sizes_for(mat, cls, reg) {
        let Some(p) = pipe_size(mat, cls, &key, reg) else { continue };
        let Some(sec) = section_of(&pipe_run("pipe", mat, cls, &key), reg) else { continue };
        out.push(PipeSizeRow {
            key,
            nominal: if p.dn.is_some() { p.dn.unwrap_or(0.0) } else { p.nps },
            od: sec.od.unwrap_or(0.0),
            id: sec.id.unwrap_or(0.0),
            slope: drain_slope(&p),
        });
    }
    out
}

/// `runDefaults('pipe', system, null, std)`: the mat and cls of a system under a standard.
fn defaults_of(system: &str, std: &str) -> (String, String) {
    let d = run_defaults("pipe", system, "", std, None);
    let g = |k: &str| d.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    (g("mat"), g("cls"))
}

// ------------------------------------------------------------------------------------------------------------ MEP.2

/// One drain fixture read from the model: its connector, units and smallest drain under `std`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainFixtureOut {
    pub id: String,
    pub kind: String,
    pub p: [f64; 3],
    pub dir: [f64; 3],
    pub units: f64,
    pub dn: f64,
}

/// `drainFixtures(w, storeyId, std)`: the sanitary drains (`san`, flow out) of the storey's fixtures.
pub fn drain_fixtures(w: &mut W, storey: Id, std: &str) -> R<Vec<DrainFixtureOut>> {
    let mut out: Vec<DrainFixtureOut> = Vec::new();
    for q in read_fixture_ports(w)? {
        if q.storey != Some(storey) || q.domain != "pipe" || q.system != "san" || q.flow != "out" {
            continue;
        }
        let Some(k) = fixture_of(&q.fixture) else { continue };
        out.push(DrainFixtureOut {
            id: crate::js::num_str(q.id),
            kind: q.fixture.clone(),
            p: q.p,
            dir: axis_of(Some(q.dir), Some([0.0, 0.0, -1.0])),
            units: if std == "br" { k.uhc } else { k.dfu },
            dn: if std == "br" { k.dn_min } else { k.trap_in },
        });
    }
    Ok(out)
}

/// `planDrain`'s options.
#[derive(Debug, Clone, Default)]
pub struct DrainSpecOpt {
    pub storey: Option<String>,
    pub storeys: Option<Vec<String>>,
    /// "own" | "stack"
    pub vent: Option<String>,
    /// a host table (mm) by trap nominal and slope
    pub vent_limit_of: Option<fn(Option<f64>, Option<f64>) -> Option<f64>>,
    pub vent_limit: Option<f64>,
    pub outlet: DrainOutlet,
    pub stacks: Vec<DrainStackIn>,
    pub obstacles: Vec<Box3>,
    pub std: Option<String>,
    pub mat: Option<String>,
    pub min_tail: Option<f64>,
    pub vent_size: Option<f64>,
    pub clearance: Option<f64>,
}

/// `planDrain`'s answer: the run specs, the plan and its failures.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainSpecOut {
    pub ok: bool,
    pub specs: Vec<Spec>,
    pub plan: DrainPlan,
    pub failed: Vec<DrainFailed>,
    pub std: String,
    pub fixtures: usize,
    pub note: Vec<&'static str>,
    pub vent_checks: Vec<VentCheck>,
    pub junctions: Vec<DrainJunction>,
    pub storeys: usize,
}

/// One end of a run: the equipment (guid) and the port name it is fixed to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpecEnd {
    pub eq: String,
    pub port: String,
}

/// A run spec for the run model: storey, system, size, slope, points and whatever else the system adds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spec {
    pub storey: String,
    pub kind: &'static str,
    pub system: String,
    pub mat: String,
    pub cls: String,
    pub size: String,
    pub slope: f64,
    pub role: Option<String>,
    pub junction: Option<String>,
    pub points: Vec<[f64; 3]>,
    pub flow: Option<f64>,
    pub ends: Option<[Option<SpecEnd>; 2]>,
}

/// `planDrain(w, o)`: MEP.2 sanitary drainage by gravity.
pub fn plan_drain(w: &mut W, o: &DrainSpecOpt) -> R<DrainSpecOut> {
    let std = o.std.clone().unwrap_or_else(|| "us".to_string());
    let (d_mat, cls) = defaults_of("san", &std);
    let mat = o.mat.clone().unwrap_or(d_mat);
    // `storeys: [guid, …]` routes several storeys in one go; `storey` is the one-level form
    let guids: Vec<String> = match &o.storeys {
        Some(v) if !v.is_empty() => v.clone(),
        _ => vec![o.storey.clone().unwrap_or_default()],
    };
    let mut ids: Vec<Option<Id>> = Vec::new();
    for g in &guids {
        ids.push(w.by_guid(g)?);
    }
    if ids.is_empty() || ids.iter().any(|x| x.is_none()) {
        return Err(err("model.err.nolevel"));
    }
    let sizes = size_table(&mat, &cls, None);
    let slope_of_row = |n: f64| -> Option<f64> { sizes.iter().find(|s| s.nominal == n).and_then(|s| s.slope) };
    let drules_sizes: Vec<DrainSize> = sizes.iter().map(|s| DrainSize { key: s.key.clone(), nominal: s.nominal, od: s.od }).collect();
    let slope_fn = move |n: f64| -> Option<f64> { slope_of_row(n) };
    let std_cap = std.clone();
    let cap_fn = move |n: f64, s: f64, role: &str| -> f64 { drainage_capacity(&std_cap, n, s, role) };
    let rules = DrainRules { sizes: drules_sizes, slope_of: &slope_fn, capacity: &cap_fn, vent_limit: None };
    let mut fixtures: Vec<DrainFixture> = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        let id = id.unwrap_or(0.0);
        for f in drain_fixtures(w, id, &std)? {
            fixtures.push(DrainFixture {
                id: f.id,
                p: f.p,
                dir: Some(f.dir),
                units: f.units,
                dn: Some(f.dn),
                stack: None,
                storey: Some(guids[i].clone()),
            });
        }
    }
    let n_fixtures = fixtures.len();
    let plan = plan_drainage(
        &DrainOpt {
            fixtures,
            outlet: o.outlet.clone(),
            stacks: o.stacks.clone(),
            obstacles: o.obstacles.clone(),
            min_tail: Some(o.min_tail.unwrap_or(100.0)),
            foot_below: None,
            clearance: Some(o.clearance.unwrap_or(25.0)),
            vent_length: None,
            wye: None,
            stack_above: None,
            vent: o.vent.clone(),
            vent_limit: o.vent_limit,
            z_ref: None,
        },
        &rules,
    );
    if plan.runs.is_empty() {
        return Ok(DrainSpecOut {
            ok: false,
            specs: Vec::new(),
            failed: plan.failed.clone(),
            plan,
            std,
            fixtures: n_fixtures,
            ..DrainSpecOut::default()
        });
    }
    let first_storey = guids.first().cloned().unwrap_or_default();
    let mut specs: Vec<Spec> = plan
        .runs
        .iter()
        .map(|r| Spec {
            storey: r.storey.clone().unwrap_or_else(|| first_storey.clone()),
            kind: "pipe",
            system: "san".into(),
            mat: mat.clone(),
            cls: cls.clone(),
            size: r.size.clone(),
            slope: r.slope,
            role: Some(if r.role == "main" { "main".to_string() } else { r.role.to_string() }),
            junction: if r.wye { Some("wye".to_string()) } else { None },
            points: r.points.clone(),
            flow: Some(0.0),
            ends: None,
        })
        .collect();
    // vent stubs: the smallest size at least as big as the ventSize asked (a drafting default 1-1/4 in or DN 40)
    let (vd_mat, vd_cls) = defaults_of("vent", &std);
    let vs = size_table(&vd_mat, &vd_cls, None);
    let want = o.vent_size.unwrap_or(if std == "br" { 40.0 } else { 1.25 });
    let vsize = vs.iter().find(|s| s.nominal + 1e-9 >= want).or_else(|| vs.last());
    if let Some(vsize) = vsize {
        for v in &plan.vents {
            specs.push(Spec {
                storey: v.storey.clone().unwrap_or_else(|| first_storey.clone()),
                kind: "pipe",
                system: "vent".into(),
                mat: vd_mat.clone(),
                cls: vd_cls.clone(),
                size: vsize.key.clone(),
                slope: 0.0,
                points: vec![[v.at[0], v.at[1], v.at[2] + v.up], v.at],
                ..Spec::default()
            });
        }
    }
    Ok(DrainSpecOut {
        ok: plan.ok,
        specs,
        failed: plan.failed.clone(),
        note: plan.notes.clone(),
        vent_checks: plan.vent_checks.clone(),
        junctions: plan.junctions.clone(),
        storeys: guids.len(),
        plan,
        std,
        fixtures: n_fixtures,
    })
}

// ------------------------------------------------------------------------------------------------------------ MEP.3

const GPM_LS: f64 = 3.785411784 / 60.0;

fn water_rules<'a>(
    sizes: Vec<WaterSize>,
    mat: &str,
    demand: &'a dyn Fn(f64) -> f64,
    friction: &'a dyn Fn(f64, f64, f64) -> f64,
) -> WaterRules<'a> {
    WaterRules {
        sizes,
        demand,
        friction,
        c: Some(hw_c(mat)),
        k: Some(WaterK { elbow: pipe_k("elbow90"), tee_run: 0.0, tee_branch: pipe_k("tee_branch"), reducer: pipe_k("reducer") }),
        vmax: 2.4,
        rho: None,
    }
}

/// One fixture of the cold water: its kind, connector and supply units.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterFx {
    pub id: String,
    pub kind: String,
    pub p: [f64; 3],
    pub out: [f64; 3],
    pub units: f64,
}

impl WaterFx {
    fn fixture(&self) -> WaterFixture {
        WaterFixture { id: self.id.clone(), p: self.p, out: self.out, units: self.units }
    }
}

/// `waterFixtures(w, storeyId, wsfu)`: the cold-water inlets (`cw`, flow in) of the storey's fixtures with their units.
pub fn water_fixtures(w: &mut W, storey: Id, wsfu: Option<&BTreeMap<String, f64>>) -> R<Vec<WaterFx>> {
    let mut out: Vec<WaterFx> = Vec::new();
    for q in read_fixture_ports(w)? {
        if q.storey != Some(storey) || q.domain != "pipe" || q.system != "cw" || q.flow != "in" || q.fixture.is_empty() {
            continue;
        }
        let u = wsfu.and_then(|m| m.get(&q.fixture).copied()).unwrap_or_else(|| default_wsfu(&q.fixture));
        let units = if u != 0.0 { u } else { 1.0 };
        out.push(WaterFx {
            id: crate::js::num_str(q.id),
            kind: q.fixture.clone(),
            p: q.p,
            out: axis_of(Some(q.dir), Some([0.0, 1.0, 0.0])),
            units,
        });
    }
    Ok(out)
}

/// `hotPorts(w, storeyId)`: a fixture's own hot connector (`hw`, flow in) by the owner of its cold one.
pub fn hot_ports(w: &mut W, storey: Id) -> R<BTreeMap<u64, ([f64; 3], [f64; 3])>> {
    let mut out: BTreeMap<u64, ([f64; 3], [f64; 3])> = BTreeMap::new();
    for q in read_fixture_ports(w)? {
        if q.storey == Some(storey) && q.domain == "pipe" && q.system == "hw" && q.flow == "in" && !q.fixture.is_empty() {
            out.insert(q.owner as u64, (q.p, axis_of(Some(q.dir), Some([0.0, 1.0, 0.0]))));
        }
    }
    Ok(out)
}

/// A port reference: the equipment (by guid) and the port name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PortRef {
    pub eq: String,
    pub port: String,
}

/// The hot water supply's own options: the source port, the fixtures (`None`: all but a wc without a hot connector),
/// the offset of a connector a family has no hot one for and the return loop.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HotSpec {
    pub source: PortRef,
    pub fixtures: Option<Vec<String>>,
    pub offset: Option<f64>,
    pub loop_port: Option<PortRef>,
    pub loop_size: Option<String>,
}

/// `planWaterSystems`'s options.
#[derive(Debug, Clone, Default)]
pub struct WaterSystemsOpt {
    pub storey: String,
    pub source: PortRef,
    pub hot: Option<HotSpec>,
    pub pressure: Option<WaterPressure>,
    pub curve: Option<Curve>,
    pub wsfu: Option<BTreeMap<String, f64>>,
    pub std: Option<String>,
    pub only: Option<Vec<String>>,
    pub obstacles: Vec<Box3>,
    pub clearance: Option<f64>,
}

/// A failure of one of the two supplies, with its system.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterFailedOut {
    pub id: Option<String>,
    pub error: String,
    pub short: Option<f64>,
    pub system: &'static str,
}

/// `planWaterSystems`'s answer: the specs and both supplies' plans.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterSystemsOut {
    pub ok: bool,
    pub specs: Vec<Spec>,
    pub cold: WaterPlan,
    pub hot: Option<WaterPlan>,
    pub failed: Vec<WaterFailedOut>,
    pub own_hot: usize,
}

fn spec_of(storey: &str, system: &str, mat: &str, cls: &str, r: &WaterRun) -> Spec {
    Spec {
        storey: storey.to_string(),
        kind: "pipe",
        system: system.to_string(),
        mat: mat.to_string(),
        cls: cls.to_string(),
        size: r.size.clone(),
        slope: 0.0,
        points: r.points.clone(),
        ..Spec::default()
    }
}

/// `planWaterSystems(w, o)`: MEP.3 cold and hot water.
pub fn plan_water_systems(w: &mut W, o: &WaterSystemsOpt) -> R<WaterSystemsOut> {
    let Some(storey_id) = w.by_guid(&o.storey)? else { return Err(err("model.err.nolevel")) };
    let std = o.std.clone().unwrap_or_else(|| "us".to_string());
    let eqs: Vec<ReadEquipment> = read_equipment_ifc(w)?;
    let curve = o.curve.clone().unwrap_or_else(default_curve);
    let (dc_mat, dc_cls) = defaults_of("cw", &std);
    let (dh_mat, dh_cls) = defaults_of("hw", &std);
    let wsfu = o.wsfu.clone();
    let mut fx: Vec<WaterFx> = water_fixtures(w, storey_id, wsfu.as_ref())?;
    if let Some(only) = &o.only {
        fx.retain(|f| only.contains(&f.id));
    }
    // the source port of an equipment
    let port_of = |reference: &PortRef| -> R<([f64; 3], [f64; 3], String)> {
        let Some(eq) = eqs.iter().find(|e| e.guid == reference.eq) else { return Err(err("mep.route.err.source")) };
        let ps = ports_at(&eq.kind, &eq.values, eq.x, eq.y, eq.z, eq.rot).map_err(|e| JsErr(e.key.to_string()))?;
        let Some(p) = ps.iter().find(|x| x.port.name == reference.port) else { return Err(err("mep.route.err.source")) };
        Ok((p.at, p.axis, p.port.system.clone()))
    };
    let (sp_at, sp_ax, _) = port_of(&o.source)?;
    let fx_wf: Vec<WaterFixture> = fx.iter().map(|f| f.fixture()).collect();
    let sizes_cw: Vec<WaterSize> = size_table(&dc_mat, &dc_cls, None)
        .into_iter()
        .filter(|s| s.od >= 12.0)
        .map(|s| WaterSize { key: s.key, od: s.od, id: s.id })
        .collect();
    let demand_cw = |units: f64| -> f64 { demand_for(units, &curve).q };
    let friction = |q: f64, d: f64, c: f64| -> f64 { hazen_williams(q, d, c) };
    let clear = o.clearance.unwrap_or(25.0);
    let rules_cw = water_rules(sizes_cw, &dc_mat, &demand_cw, &friction);
    let cold = plan_water(&WaterOpt {
        source: crate::mep_route_water::WaterSource { p: sp_at, out: axis_of(Some(sp_ax), None), section: None },
        fixtures: fx_wf,
        obstacles: o.obstacles.clone(),
        pressure: o.pressure.clone(),
        relax: None,
        loop_opt: None,
        system: Some("cw".into()),
        clearance: Some(clear),
        levels: Vec::new(),
        snap: None,
        loop_system: None,
        rules: &rules_cw,
    });
    let mut failed: Vec<WaterFailedOut> =
        cold.failed.iter().map(|f| WaterFailedOut { id: f.id.clone(), error: f.error.clone(), short: f.short, system: "cw" }).collect();
    let mut specs: Vec<Spec> = cold.runs.iter().map(|r| spec_of(&o.storey, "cw", &dc_mat, &dc_cls, r)).collect();
    let mut hot_out: Option<WaterPlan> = None;
    let mut own_hot = 0usize;
    if let Some(hs) = &o.hot {
        let (hp_at, hp_ax, _) = port_of(&hs.source)?;
        let real = hot_ports(w, storey_id)?;
        let owners: BTreeMap<String, u64> = {
            let mut m: BTreeMap<String, u64> = BTreeMap::new();
            for q in read_fixture_ports(w)? {
                if q.system == "cw" {
                    m.insert(crate::js::num_str(q.id), q.owner as u64);
                }
            }
            m
        };
        // a toilet takes cold only, unless its family has a hot connector
        let hf: Vec<WaterFixture> = fx
            .iter()
            .filter(|f| match &hs.fixtures {
                Some(list) => list.contains(&f.id),
                None => f.kind != "wc" || owners.get(&f.id).and_then(|ow| real.get(ow)).is_some(),
            })
            .map(|f| {
                let h = owners.get(&f.id).and_then(|ow| real.get(ow));
                if let Some((p, out)) = h {
                    own_hot += 1;
                    let mut wf = f.fixture();
                    wf.p = *p;
                    wf.out = *out;
                    wf
                } else {
                    let mut wf = f.fixture();
                    wf.p = hot_from(f.p, Some(hs.offset.unwrap_or(100.0)));
                    wf
                }
            })
            .collect();
        let sizes_hw: Vec<WaterSize> = size_table(&dh_mat, &dh_cls, None)
            .into_iter()
            .filter(|s| s.od >= 12.0)
            .map(|s| WaterSize { key: s.key, od: s.od, id: s.id })
            .collect();
        let demand_hw = |units: f64| -> f64 { demand_for(units, &curve).q };
        let mut obs_hot: Vec<Box3> = o.obstacles.clone();
        obs_hot.extend(boxes_of_runs(&cold.runs.iter().map(|r| (&r.points[..], r.od)).collect::<Vec<_>>(), 25.0, 100.0));
        let rules_hw = water_rules(sizes_hw, &dh_mat, &demand_hw, &friction);
        // the return loop's end: a real 'hwr' port is taken exactly, any other port ends 150 mm short, open
        let loop_spec: Option<([f64; 3], [f64; 3], String)> = match (&hs.loop_port, &hs.loop_size) {
            (Some(port), Some(size)) => {
                let (lp_at, lp_ax, lp_sys) = port_of(port)?;
                let ax = axis_of(Some(lp_ax), None);
                let to_p =
                    if lp_sys == "hwr" { lp_at } else { [lp_at[0] + ax[0] * 150.0, lp_at[1] + ax[1] * 150.0, lp_at[2] + ax[2] * 150.0] };
                Some((to_p, ax, size.clone()))
            }
            _ => None,
        };
        // the runs already drawn on the storey (plan_water is pure: they do not change during the call)
        let mut existing: Vec<LayRun> = Vec::new();
        if loop_spec.is_some() {
            for r in read_runs(w)?.iter().filter(|r| r.storey == Some(storey_id)) {
                existing.push(LayRun {
                    guid: r.guid.clone(),
                    kind: r.kind.clone(),
                    sec: section_of(r, None),
                    verts: run_vertices(r),
                    valves: Vec::new(),
                    junction: None,
                    ends: [r.ends[0].is_some(), r.ends[1].is_some()],
                    weld_cuts: Vec::new(),
                });
            }
        }
        let specs_so_far: Vec<Spec> = specs.clone();
        let storey_name = o.storey.clone();
        let check_fn = |hot_runs: &[WaterRun]| -> bool {
            let mut all: Vec<LayRun> = Vec::new();
            let mut next: Vec<Spec> = specs_so_far.clone();
            for r in hot_runs {
                next.push(spec_of(&storey_name, &r.system, &dh_mat, &dh_cls, r));
            }
            for (i, s) in next.iter().enumerate() {
                let mut run = pipe_run(s.kind, &s.mat, &s.cls, &s.size);
                run.system = s.system.clone();
                run.points = s.points.clone();
                run.slope = s.slope;
                run.guid = format!("new{i:04}");
                all.push(LayRun {
                    guid: run.guid.clone(),
                    kind: run.kind.clone(),
                    sec: section_of(&run, None),
                    verts: run_vertices(&run),
                    valves: Vec::new(),
                    junction: None,
                    ends: [false, false],
                    weld_cuts: Vec::new(),
                });
            }
            all.extend(existing.iter().cloned());
            mep_layout(&all, None).error.is_none()
        };
        let loop_opt: Option<WaterLoopOpt> = match &loop_spec {
            Some((to_p, ax, size)) => {
                Some(WaterLoopOpt { to: WaterLoopTo { p: *to_p, out: *ax }, size: size.clone(), check: Some(&check_fn) })
            }
            None => None,
        };
        let rules_hw_ref = &rules_hw;
        let hot = plan_water(&WaterOpt {
            source: crate::mep_route_water::WaterSource { p: hp_at, out: axis_of(Some(hp_ax), None), section: None },
            fixtures: hf,
            obstacles: obs_hot,
            pressure: o.pressure.clone(),
            relax: Some(true),
            loop_opt,
            system: Some("hw".into()),
            clearance: Some(clear),
            levels: Vec::new(),
            snap: Some(100.0),
            loop_system: None,
            rules: rules_hw_ref,
        });
        for f in &hot.failed {
            failed.push(WaterFailedOut { id: f.id.clone(), error: f.error.clone(), short: f.short, system: "hw" });
        }
        for r in &hot.runs {
            specs.push(spec_of(&o.storey, "hw", &dh_mat, &dh_cls, r));
        }
        if let Some(lp) = &hot.loop_out {
            specs.push(spec_of(&o.storey, "hwr", &dh_mat, &dh_cls, &lp.run));
        }
        hot_out = Some(hot);
    }
    Ok(WaterSystemsOut { ok: failed.is_empty(), specs, cold, hot: hot_out, failed, own_hot })
}

// ------------------------------------------------------------------------------------------------------------ MEP.4

const ACR_CLASSES: [&str; 2] = ["coil", "drawn"];

fn acr_class_for(size: &str) -> &'static str {
    if crate::mep_pipes::acr_sizes_for("coil").iter().any(|s| s == size) { ACR_CLASSES[0] } else { ACR_CLASSES[1] }
}

fn acr_od_of(key: &str) -> f64 {
    section_of(&pipe_run("pipe", "acr", "coil", key), None).and_then(|s| s.od).unwrap_or(0.0)
}

fn r3(v: f64) -> f64 {
    crate::js::round(v * 1000.0) / 1000.0
}

/// A fresh GlobalId as text (`w.guid()` gives the attribute value; the adapter wants the string).
fn new_guid(w: &mut W) -> String {
    match w.guid() {
        crate::wapi::JV::T(tv) => tv.v.string(),
        crate::wapi::JV::Str(s) => s.lossy().into_owned(),
        _ => String::new(),
    }
}

fn jn(v: f64) -> J {
    match serde_json::Number::from_f64(v) {
        Some(n) => J::Number(n),
        None => J::Null,
    }
}

/// `jointSpec(k, part)`: the refnet equipment that has exactly the kit's ends: its values and where it sits.
pub fn joint_spec(k: &RefKit, part: &RefPart) -> (BTreeMap<String, J>, f64, f64, f64, f64) {
    let f = [crate::js::round(k.f[0]), crate::js::round(k.f[1]), crate::js::round(k.f[2])];
    let o = [crate::js::round(k.o[0]), crate::js::round(k.o[1]), crate::js::round(k.o[2])];
    let level = f[2] == 0.0;
    // level: turned to the trunk's heading; on a riser: turned so that "left" faces the way the side outlet goes
    let rot = if level { f[1].atan2(f[0]) * 180.0 / std::f64::consts::PI } else { (-o[0]).atan2(o[1]) * 180.0 / std::f64::consts::PI };
    let branch = if !level {
        "left"
    } else if o[2] != 0.0 {
        if o[2] > 0.0 { "over" } else { "under" }
    } else if o[0] * -f[1] + o[1] * f[0] > 0.0 {
        "left"
    } else {
        "right"
    };
    let kw = |v: f64| -> &'static str {
        CAPACITIES.iter().copied().find(|c| c.parse::<f64>().unwrap_or(0.0) >= v - 1e-9).unwrap_or(CAPACITIES[CAPACITIES.len() - 1])
    };
    let od = |s: &RefSize| -> String {
        match od_choice(&s.key) {
            Some(mm) => mm,
            None => "auto".to_string(),
        }
    };
    let mut values: BTreeMap<String, J> = BTreeMap::new();
    let mut m = Map::new();
    m.insert("line".into(), J::String(if part.line == "liquid" { "liquid".into() } else { "gasline".into() }));
    m.insert("loada".into(), J::String(kw(k.through).to_string()));
    m.insert("loadb".into(), J::String(kw(k.capacity).to_string()));
    m.insert("insize".into(), J::String(od(&part.input)));
    m.insert("asize".into(), J::String(od(&part.a)));
    m.insert("bsize".into(), J::String(od(&part.b)));
    m.insert("length".into(), jn(k.length));
    m.insert(
        "flow".into(),
        J::String(if level {
            "level".into()
        } else if f[2] > 0.0 {
            "rising".into()
        } else {
            "falling".into()
        }),
    );
    m.insert("branch".into(), J::String(branch.to_string()));
    m.insert("offset".into(), jn(k.offset));
    for (key, v) in m {
        values.insert(key, v);
    }
    (values, r3(part.at[0]), r3(part.at[1]), r3(part.at[2]), r3(rot))
}

/// One indoor unit the refrigerant plan takes: the equipment (guid) and its capacity (kW).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefUnitIn {
    pub eq: String,
    pub capacity: Option<f64>,
}

/// The typed equivalent lengths (mm): a bend and a kit.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RefEquivalent {
    pub bend: Option<f64>,
    pub kit: Option<f64>,
}

/// A branch kit placed as equipment: a refnet joint on one line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefEquipmentOut {
    pub storey: String,
    pub guid: String,
    pub tag: String,
    pub kind: &'static str,
    pub values: BTreeMap<String, J>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rot: f64,
}

/// `planRefrigerant`'s options.
#[derive(Debug, Clone, Default)]
pub struct RefSystemsOpt {
    pub storey: String,
    pub outdoor: String,
    pub indoors: Vec<RefUnitIn>,
    pub limits: Option<RefLimits>,
    pub equivalent: Option<RefEquivalent>,
    pub obstacles: Vec<Box3>,
    pub condensate: Option<DrainOutlet>,
    pub std: Option<String>,
    pub gap: Option<f64>,
    pub min_leg: Option<f64>,
    pub clearance: Option<f64>,
}

/// A failure of the refrigerant plan or of its condensate drains (the two engines' failures share one list here).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SystemsFailed {
    pub id: Option<String>,
    pub error: String,
    pub short: Option<f64>,
    pub over: Option<f64>,
}

/// `planRefrigerant`'s answer: the specs, the kit equipment and the plan.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefSystemsOut {
    pub ok: bool,
    pub specs: Vec<Spec>,
    pub equipment: Vec<RefEquipmentOut>,
    pub plan: RefPlan,
    pub condensate: Option<DrainPlan>,
    pub failed: Vec<SystemsFailed>,
}

fn sys_of(line: &str) -> &'static str {
    if line == "liquid" { "refl" } else { "refg" }
}

struct PairInfo {
    p: [f64; 3],
    ports: crate::mep_route_refrigerant::RefPorts,
    out: [f64; 3],
    liquid: RefSize,
    gas: RefSize,
    drain: Option<crate::mep_equipment::Port>,
    drain_at: [f64; 3],
    drain_axis: [f64; 3],
}

fn pair_of(eq: &ReadEquipment) -> R<PairInfo> {
    let ps = ports_at(&eq.kind, &eq.values, eq.x, eq.y, eq.z, eq.rot).map_err(|e| JsErr(e.key.to_string()))?;
    let l = ps.iter().find(|p| p.port.system == "refl");
    let g = ps.iter().find(|p| p.port.system == "refg");
    let (Some(l), Some(g)) = (l, g) else { return Err(err("mep.route.err.port")) };
    let mid = [(l.at[0] + g.at[0]) / 2.0, (l.at[1] + g.at[1]) / 2.0, (l.at[2] + g.at[2]) / 2.0];
    let ln = l.port.nominal.clone().unwrap_or_default();
    let gn = g.port.nominal.clone().unwrap_or_default();
    let drain = ps.iter().find(|p| p.port.system == "cond").cloned();
    let (drain_at, drain_axis) = drain.as_ref().map(|d| (d.at, d.axis)).unwrap_or(([0.0; 3], [0.0; 3]));
    Ok(PairInfo {
        p: mid,
        ports: crate::mep_route_refrigerant::RefPorts { liquid: l.at, gas: g.at },
        out: axis_of(Some(l.axis), None),
        liquid: RefSize { key: ln.clone(), od: acr_od_of(&ln) },
        gas: RefSize { key: gn.clone(), od: acr_od_of(&gn) },
        drain: drain.map(|d| d.port),
        drain_at,
        drain_axis,
    })
}

/// `planRefrigerant(w, o)`: MEP.4 split / multi-split / VRF refrigerant lines.
pub fn plan_refrigerant(w: &mut W, o: &RefSystemsOpt) -> R<RefSystemsOut> {
    let Some(_storey_id) = w.by_guid(&o.storey)? else { return Err(err("model.err.nolevel")) };
    let eqs: Vec<ReadEquipment> = read_equipment_ifc(w)?;
    let eq_of = |g: &str| -> R<&ReadEquipment> { eqs.iter().find(|e| e.guid == g).ok_or_else(|| err("mep.route.err.source")) };
    let out_eq = eq_of(&o.outdoor)?;
    let out = pair_of(out_eq)?;
    let mut indoors: Vec<RefUnit> = Vec::new();
    let mut indoor_pairs: Vec<PairInfo> = Vec::new();
    for x in &o.indoors {
        let e = eq_of(&x.eq)?;
        let q = pair_of(e)?;
        let cap_val = e
            .values
            .get("capacity")
            .and_then(|v| match v {
                J::String(s) => s.parse::<f64>().ok(),
                J::Number(n) => Some(n.as_f64().unwrap_or(0.0)),
                _ => None,
            })
            .unwrap_or(0.0);
        let cap = match x.capacity {
            Some(c) if c != 0.0 && c.is_finite() => c,
            _ => {
                if cap_val != 0.0 && cap_val.is_finite() {
                    cap_val
                } else {
                    1.0
                }
            }
        };
        indoors.push(RefUnit {
            id: e.guid.clone(),
            p: q.p,
            out: q.out,
            capacity: Some(cap),
            liquid: Some(q.liquid.clone()),
            gas: Some(q.gas.clone()),
            ports: Some(q.ports.clone()),
        });
        indoor_pairs.push(q);
    }
    let line_set = |kw: f64| -> Option<crate::mep_route_refrigerant::RefPair> {
        let t = line_set_for(kw, None);
        Some(crate::mep_route_refrigerant::RefPair {
            liquid: RefSize { key: t.liquid.clone(), od: acr_od_of(&t.liquid) },
            gas: RefSize { key: t.gas.clone(), od: acr_od_of(&t.gas) },
        })
    };
    let min_leg_of_fn = |od: f64| -> f64 { 2.0 * od + 4.0 };
    let equiv = o.equivalent;
    let eq_fn = move |kind: &str, _line: &str, _key: &str| -> f64 {
        match kind {
            "bend" => equiv.and_then(|e| e.bend).unwrap_or(0.0),
            _ => equiv.and_then(|e| e.kit).unwrap_or(0.0),
        }
    };
    let rules = RefRules {
        line_set: Some(&line_set),
        gap: Some(o.gap.unwrap_or(25.0)),
        min_leg: o.min_leg,
        min_leg_of: if o.min_leg.is_some() { None } else { Some(&min_leg_of_fn) },
        kit_length: None,
        kit_offset: None,
        kit_lead: None,
        equivalent: if o.equivalent.is_some() { Some(&eq_fn) } else { None },
    };
    let ropt = RefOpt {
        outdoor: RefOutdoor {
            p: out.p,
            out: out.out,
            liquid: Some(out.liquid.clone()),
            gas: Some(out.gas.clone()),
            ports: Some(out.ports.clone()),
        },
        indoors,
        obstacles: o.obstacles.clone(),
        rules: &rules,
        limits: o.limits,
        clearance: Some(o.clearance.unwrap_or(25.0)),
    };
    let plan = plan_pairs(&ropt);
    // the branch kits are equipment (a refnet joint on each line), and every run end is fixed to the port it stands on
    let mut equipment: Vec<RefEquipmentOut> = Vec::new();
    let mut kit_guids: Vec<BTreeMap<&'static str, String>> = Vec::new();
    for (n, k) in plan.kits.iter().enumerate() {
        let mut m: BTreeMap<&'static str, String> = BTreeMap::new();
        for part in &k.parts {
            let guid = new_guid(w);
            let (values, x, y, z, rot) = joint_spec(k, part);
            equipment.push(RefEquipmentOut {
                storey: o.storey.clone(),
                guid: guid.clone(),
                tag: format!("BK{}{}", n + 1, if part.line == "liquid" { "-L" } else { "-G" }),
                kind: "refnet",
                values,
                x,
                y,
                z,
                rot,
            });
            m.insert(if part.line == "liquid" { "liquid" } else { "gas" }, guid);
        }
        kit_guids.push(m);
    }
    let end_of = |r: &Option<RefEnd>, line: &str, w: &mut W| -> R<Option<SpecEnd>> {
        let Some(r) = r else { return Ok(None) };
        match r {
            RefEnd::Kit { index, port } => {
                let Some(guid) = kit_guids.get(*index).and_then(|m| m.get(if line == "liquid" { "liquid" } else { "gas" })) else {
                    return Ok(None);
                };
                Ok(Some(SpecEnd { eq: guid.clone(), port: (*port).to_string() }))
            }
            RefEnd::Outdoor | RefEnd::Unit(_) => {
                let g = match r {
                    RefEnd::Outdoor => o.outdoor.clone(),
                    RefEnd::Unit(id) => id.clone(),
                    _ => unreachable!(),
                };
                let Some(e) = eqs.iter().find(|e| e.guid == g) else { return Ok(None) };
                let ps = ports_at(&e.kind, &e.values, e.x, e.y, e.z, e.rot).map_err(|er| JsErr(er.key.to_string()))?;
                let p = ps.iter().find(|p| p.port.system == sys_of(line) && p.port.name != "ref-hpgas");
                let _ = w;
                Ok(p.map(|p| SpecEnd { eq: e.guid.clone(), port: p.port.name.clone() }))
            }
        }
    };
    let mut specs: Vec<Spec> = Vec::new();
    for r in &plan.runs {
        let from = end_of(&r.from, r.line, w)?;
        let to = end_of(&r.to, r.line, w)?;
        specs.push(Spec {
            storey: o.storey.clone(),
            kind: "pipe",
            system: sys_of(r.line).to_string(),
            mat: "acr".into(),
            cls: acr_class_for(&r.size).to_string(),
            size: r.size.clone(),
            slope: 0.0,
            points: r
                .points
                .iter()
                .map(|q| {
                    [
                        crate::js::round(q[0] * 1000.0) / 1000.0,
                        crate::js::round(q[1] * 1000.0) / 1000.0,
                        crate::js::round(q[2] * 1000.0) / 1000.0,
                    ]
                })
                .collect(),
            ends: Some([from, to]),
            ..Spec::default()
        });
    }
    let mut condensate_out: Option<DrainPlan> = None;
    let std = o.std.clone().unwrap_or_else(|| "us".to_string());
    if let Some(outlet) = &o.condensate {
        let (d_mat, d_cls) = defaults_of("cond", &std);
        let sizes = size_table(&d_mat, &d_cls, None);
        let slope_of_row = |n: f64| -> Option<f64> { sizes.iter().find(|s| s.nominal == n).and_then(|s| s.slope) };
        let drules_sizes: Vec<DrainSize> = sizes.iter().map(|s| DrainSize { key: s.key.clone(), nominal: s.nominal, od: s.od }).collect();
        let slope_fn = move |n: f64| -> Option<f64> { slope_of_row(n) };
        let cap_fn = |_n: f64, _s: f64, _role: &str| -> f64 { f64::INFINITY };
        let rules = DrainRules { sizes: drules_sizes, slope_of: &slope_fn, capacity: &cap_fn, vent_limit: None };
        // condensate carries no fixture units: the unit's own drain size is the floor
        let mut fixtures: Vec<DrainFixture> = Vec::new();
        for (i, u) in o.indoors.iter().enumerate() {
            let Some(q) = indoor_pairs.get(i) else { continue };
            let Some(drain) = &q.drain else { continue };
            let dn = if std == "br" {
                drain.size.round()
            } else {
                match &drain.nominal {
                    Some(nm) if !nm.is_empty() => eval_nps(nm),
                    _ => 0.0,
                }
            };
            fixtures.push(DrainFixture {
                id: u.eq.clone(),
                p: q.drain_at,
                dir: Some(axis_of(Some(q.drain_axis), Some([0.0, 0.0, -1.0]))),
                units: 0.0,
                dn: Some(dn),
                stack: None,
                storey: None,
            });
        }
        let c = plan_drainage(
            &DrainOpt {
                fixtures,
                outlet: outlet.clone(),
                stacks: Vec::new(),
                obstacles: o.obstacles.clone(),
                min_tail: Some(50.0),
                foot_below: None,
                clearance: Some(o.clearance.unwrap_or(25.0)),
                vent_length: None,
                wye: None,
                stack_above: None,
                vent: None,
                vent_limit: None,
                z_ref: None,
            },
            &rules,
        );
        for r in &c.runs {
            specs.push(Spec {
                storey: o.storey.clone(),
                kind: "pipe",
                system: "cond".into(),
                mat: d_mat.clone(),
                cls: d_cls.clone(),
                size: r.size.clone(),
                slope: r.slope,
                role: Some(if r.role == "main" { "main".to_string() } else { r.role.to_string() }),
                points: r.points.clone(),
                ..Spec::default()
            });
        }
        condensate_out = Some(c);
    }
    let mut failed: Vec<SystemsFailed> =
        plan.failed.iter().map(|f| SystemsFailed { id: f.id.clone(), error: f.error.clone(), short: None, over: f.over }).collect();
    if let Some(c) = &condensate_out {
        failed.extend(c.failed.iter().map(|f| SystemsFailed { id: f.id.clone(), error: f.error.clone(), short: f.short, over: f.over }));
    }
    let ok = plan.ok && condensate_out.as_ref().is_none_or(|c| c.ok);
    Ok(RefSystemsOut { ok, specs, equipment, plan, condensate: condensate_out, failed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::draw::place::Placer;
    use crate::wapi::{JV, P};
    use Id;
    use std::sync::Arc;

    fn open() -> Editor {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap()
    }

    fn guid_of(w: &mut W, id: Id) -> String {
        w.line(id).unwrap().unwrap().a("GlobalId").val().string()
    }

    /// A fixture connector of the family kind: an IFCDISTRIBUTIONPORT on `asm` with its CadCraft_Connector row set.
    #[allow(clippy::too_many_arguments)]
    fn add_port(w: &mut W, storey_lp: Id, asm: Id, system: &str, flow: &str, fixture: &str, size: f64, at: [f64; 3]) -> Id {
        let fr = w.axis_frame(at, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap();
        let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(storey_lp), JV::H(fr)]).unwrap();
        let g = w.guid();
        let oh = w.owner_history();
        let nm = w.l("Port");
        let fp = w
            .make(
                "IFCDISTRIBUTIONPORT",
                vec![g, oh, nm, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e("SOURCE"), JV::e("PIPE"), JV::e("DOMESTICCOLDWATER")],
            )
            .unwrap();
        let g = w.guid();
        let oh = w.owner_history();
        w.make("IFCRELCONNECTSPORTTOELEMENT", vec![g, oh, JV::Null, JV::Null, JV::H(fp), JV::H(asm)]).unwrap();
        let rows: Vec<(String, String, P)> = vec![
            ("Domain".into(), "IFCLABEL".into(), P::s("pipe")),
            ("System".into(), "IFCLABEL".into(), P::s(system)),
            ("Size".into(), "IFCREAL".into(), P::Num(size)),
            ("Flow".into(), "IFCLABEL".into(), P::s(flow)),
            ("Key".into(), "IFCLABEL".into(), P::s("k")),
            ("Fixture".into(), "IFCLABEL".into(), P::s(fixture)),
        ];
        w.upsert_pset(fp, crate::mep_write::CONNECTOR_PSET, &rows).unwrap();
        fp
    }

    #[test]
    fn route_systems_helpers_and_the_house_model() {
        // axisOf / evalNps / acrClassFor
        assert_eq!(axis_of(Some([0.0, 0.0, -1.0]), None), [0.0, 0.0, -1.0]);
        assert_eq!(axis_of(Some([0.99, 0.0, 0.0]), None), [1.0, 0.0, 0.0]);
        assert_eq!(axis_of(None, None), [0.0, 0.0, 1.0]);
        assert_eq!(axis_of(Some([0.1, 0.1, 0.1]), None), [0.0, 0.0, 1.0]);
        assert_eq!(axis_of(Some([0.1, 0.1, 0.1]), Some([0.0, 1.0, 0.0])), [0.0, 1.0, 0.0]);
        assert!((eval_nps("1-1/4") - 1.25).abs() < 1e-12);
        assert!((eval_nps("3/4") - 0.75).abs() < 1e-12);
        assert!((eval_nps("2") - 2.0).abs() < 1e-12);
        // the size table of the default sanitary material and class: od > id > 0, a nominal and a drain slope
        let (san_mat, san_cls) = defaults_of("san", "us");
        let tab = size_table(&san_mat, &san_cls, None);
        assert!(!tab.is_empty(), "{san_mat}/{san_cls}");
        for r in &tab {
            assert!(r.od > r.id && r.id > 0.0 && r.nominal > 0.0, "{r:?}");
            assert!(r.slope.is_some(), "{r:?}");
        }
        assert_eq!(acr_class_for("3/8"), "coil");
        assert_eq!(acr_class_for("bogus"), "drawn");
        assert!(acr_od_of("3/8") > 0.0);
        // a joint spec: a level kit running +x, the side outlet down (o = -y): turned to the trunk's heading (rot 0)
        let sz = |key: &str, od: f64| RefSize { key: key.into(), od };
        let kit = RefKit {
            at: [0.0, 0.0, 0.0],
            branch: "U1".into(),
            capacity: 3.0,
            through: 5.0,
            length: 200.0,
            offset: 80.0,
            f: [1.0, 0.0, 0.0],
            o: [0.0, -1.0, 0.0],
            parts: vec![
                RefPart { line: "gas", at: [1740.0, 950.0, 2386.45875], input: sz("1/2", 12.7), a: sz("1/2", 12.7), b: sz("3/8", 9.52) },
                RefPart {
                    line: "liquid",
                    at: [1740.0, 1050.0, 2286.45875],
                    input: sz("1/4", 6.35),
                    a: sz("1/4", 6.35),
                    b: sz("1/4", 6.35),
                },
            ],
        };
        let (values, x, y, z, rot) = joint_spec(&kit, &kit.parts[0]);
        assert_eq!(x, 1740.0);
        assert_eq!(y, 950.0);
        assert!((z - 2386.459).abs() < 1e-6);
        assert_eq!(rot, 0.0);
        let g = |k: &str| values.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        assert_eq!(g("line"), "gasline");
        assert_eq!(g("insize"), "12.7");
        assert_eq!(g("asize"), "12.7");
        assert_eq!(g("bsize"), "9.52");
        assert_eq!(g("flow"), "level");
        assert_eq!(g("branch"), "right");
        assert_eq!(values.get("length").and_then(|v| v.as_f64()), Some(200.0));
        assert_eq!(values.get("offset").and_then(|v| v.as_f64()), Some(80.0));
        let cap = |v: f64| {
            CAPACITIES
                .iter()
                .copied()
                .find(|c| c.parse::<f64>().unwrap_or(0.0) >= v - 1e-9)
                .unwrap_or(CAPACITIES[CAPACITIES.len() - 1])
                .to_string()
        };
        assert_eq!(g("loada"), cap(5.0));
        assert_eq!(g("loadb"), cap(3.0));
        let (values2, ..) = joint_spec(&kit, &kit.parts[1]);
        assert_eq!(values2.get("line").and_then(|v| v.as_str()), Some("liquid"));
        // a rising kit: flow 'rising', the branch 'left' (the side outlet faces left of "up")
        let mut rising = kit.clone();
        rising.f = [0.0, 0.0, 1.0];
        rising.o = [1.0, 0.0, 0.0];
        let (vr, _, _, _, rot_r) = joint_spec(&rising, &rising.parts[0]);
        assert_eq!(vr.get("flow").and_then(|v| v.as_str()), Some("rising"));
        assert_eq!(vr.get("branch").and_then(|v| v.as_str()), Some("left"));
        assert_eq!(rot_r, (-1.0_f64).atan2(0.0) * 180.0 / std::f64::consts::PI);

        // ---- the house model ----
        let mut ed = open();
        let storey = ed.api.ids("IFCBUILDINGSTOREY", false)[0];
        let storey_guid = ed.api.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let place = |ed: &mut Editor, spec: serde_json::Value| -> Id {
            let mut pl = Placer::new(&mut ed.api).unwrap();
            pl.place_equipment_item(&spec).unwrap().id
        };
        let tank = place(
            &mut ed,
            serde_json::json!({"kind": "heater", "storey": storey_guid, "x": 0, "y": 0, "z": 0, "rot": 0, "tag": "H-1", "values": {}}),
        );
        let outdoor = place(
            &mut ed,
            serde_json::json!({"kind": "split-outdoor", "storey": storey_guid, "x": 0, "y": 3000, "z": 0, "rot": 0, "tag": "OU-1", "values": {"capacity": "7.1"}}),
        );
        let wall1 = place(
            &mut ed,
            serde_json::json!({"kind": "split-wall", "storey": storey_guid, "x": 3000, "y": 3000, "z": 2500, "rot": 0, "tag": "W-1", "values": {"capacity": "3.5"}}),
        );
        let wall2 = place(
            &mut ed,
            serde_json::json!({"kind": "split-wall", "storey": storey_guid, "x": 3000, "y": 5000, "z": 2500, "rot": 0, "tag": "W-2", "values": {"capacity": "3.5"}}),
        );
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let tank_guid = guid_of(&mut w, tank);
        let ou_guid = guid_of(&mut w, outdoor);
        let w1_guid = guid_of(&mut w, wall1);
        let w2_guid = guid_of(&mut w, wall2);
        // a fixture assembly with its san and cw connectors: a wc and a lav
        let st_lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap_or(0.0);
        let fr = w.axis_frame([1000.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap();
        let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(st_lp), JV::H(fr)]).unwrap();
        let g = w.guid();
        let oh = w.owner_history();
        let nm = w.l("Fixture");
        let asm =
            w.make("IFCSANITARYTERMINAL", vec![g, oh, nm, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::Null, JV::e("TOILETPAN")]).unwrap();
        w.contain(asm, storey).unwrap();
        add_port(&mut w, st_lp, asm, "san", "out", "wc", 100.0, [1000.0, 0.0, -100.0]);
        add_port(&mut w, st_lp, asm, "cw", "in", "wc", 25.0, [1000.0, 0.0, -50.0]);
        add_port(&mut w, st_lp, asm, "san", "out", "lav", 40.0, [2500.0, 0.0, -100.0]);
        add_port(&mut w, st_lp, asm, "cw", "in", "lav", 20.0, [2500.0, 0.0, -50.0]);

        // MEP.2: the drain fixtures under the two standards, and the gravity plan
        let fx = drain_fixtures(&mut w, storey, "us").unwrap();
        assert_eq!(fx.len(), 2);
        assert_eq!((fx[0].kind.as_str(), fx[0].units, fx[0].dn), ("wc", 3.0, 3.0));
        assert_eq!((fx[1].kind.as_str(), fx[1].units, fx[1].dn), ("lav", 1.0, 1.25));
        assert_eq!(fx[0].dir, [0.0, 0.0, 1.0]);
        let fx_br = drain_fixtures(&mut w, storey, "br").unwrap();
        assert_eq!((fx_br[0].units, fx_br[0].dn), (6.0, 100.0));
        assert_eq!((fx_br[1].units, fx_br[1].dn), (1.0, 40.0));
        let dr = plan_drain(
            &mut w,
            &DrainSpecOpt {
                storey: Some(storey_guid.clone()),
                outlet: DrainOutlet { p: [0.0, 0.0, 0.0], out: [-1.0, 0.0, 0.0], z: None },
                std: Some("us".into()),
                min_tail: Some(100.0),
                clearance: Some(25.0),
                ..DrainSpecOpt::default()
            },
        )
        .unwrap();
        assert_eq!((dr.std.as_str(), dr.fixtures, dr.storeys), ("us", 2, 1));
        assert!(dr.ok, "{:?}", dr.failed);
        let san: Vec<&Spec> = dr.specs.iter().filter(|s| s.system == "san").collect();
        assert!(!san.is_empty());
        assert!(san.iter().all(|s| s.kind == "pipe"
            && s.mat == san_mat
            && s.cls == san_cls
            && s.slope > 0.0
            && s.points.len() >= 2
            && s.flow == Some(0.0)
            && s.role.is_some()));
        assert!(san.iter().all(|s| s.storey == storey_guid));
        assert!(san.iter().any(|s| s.role.as_deref() == Some("main")) && san.iter().any(|s| s.role.as_deref() == Some("branch")));
        let vent: Vec<&Spec> = dr.specs.iter().filter(|s| s.system == "vent").collect();
        assert_eq!(vent.len(), 2);
        for v in &vent {
            assert_eq!(v.slope, 0.0);
            assert_eq!(v.points.len(), 2);
            assert!(v.points[0][2] > v.points[1][2]);
        }
        assert_eq!(dr.vent_checks.len(), 2);
        assert_eq!(dr.note, dr.plan.notes);

        // MEP.3: the cold-water fixtures and the plan (a heater's cold-in as the source)
        let wf = water_fixtures(&mut w, storey, None).unwrap();
        assert_eq!(wf.len(), 2);
        assert_eq!((wf[0].kind.as_str(), wf[0].units, wf[0].out), ("wc", default_wsfu("wc"), [0.0, 0.0, 1.0]));
        assert_eq!((wf[1].kind.as_str(), wf[1].units), ("lav", default_wsfu("lav")));
        assert!(hot_ports(&mut w, storey).unwrap().is_empty());
        let ws = plan_water_systems(
            &mut w,
            &WaterSystemsOpt {
                storey: storey_guid.clone(),
                source: PortRef { eq: tank_guid.clone(), port: "cold-in".into() },
                std: Some("us".into()),
                clearance: Some(25.0),
                ..WaterSystemsOpt::default()
            },
        )
        .unwrap();
        assert!(ws.ok, "{:?}", ws.failed);
        assert!(!ws.specs.is_empty());
        assert!(ws.specs.iter().all(|s| s.system == "cw"
            && s.kind == "pipe"
            && s.slope == 0.0
            && s.points.len() >= 2
            && s.storey == storey_guid));
        assert!(ws.specs.iter().all(|s| s.role.is_none() && s.ends.is_none()));
        assert!(ws.hot.is_none() && ws.own_hot == 0);
        // a source the model does not have: the refusal key
        let bad = plan_water_systems(
            &mut w,
            &WaterSystemsOpt {
                storey: storey_guid.clone(),
                source: PortRef { eq: "nope".into(), port: "cold-in".into() },
                ..WaterSystemsOpt::default()
            },
        );
        assert!(bad.is_err());

        // MEP.4: the refrigerant lines (an outdoor unit and two wall units): runs, ends on ports, the kits as equipment
        let rs = plan_refrigerant(
            &mut w,
            &RefSystemsOpt {
                storey: storey_guid.clone(),
                outdoor: ou_guid.clone(),
                indoors: vec![
                    RefUnitIn { eq: w1_guid.clone(), capacity: Some(3.5) },
                    RefUnitIn { eq: w2_guid.clone(), capacity: Some(3.5) },
                ],
                clearance: Some(25.0),
                ..RefSystemsOpt::default()
            },
        )
        .unwrap();
        assert!(rs.ok, "{:?}", rs.failed);
        assert!(rs.plan.runs.len() >= 4);
        assert!(rs.specs.len() == rs.plan.runs.len());
        assert!(rs.specs.iter().all(|s| s.mat == "acr"
            && (s.system == "refl" || s.system == "refg")
            && s.cls == acr_class_for(&s.size)
            && s.slope == 0.0
            && s.ends.is_some()));
        for s in &rs.specs {
            for e in s.ends.as_ref().unwrap().iter().flatten() {
                assert!(!e.eq.is_empty() && !e.port.is_empty());
            }
        }
        // every line ends gas-to-gas or liquid-to-liquid on its unit's port
        for s in &rs.specs {
            let want = if s.system == "refl" { "ref-liquid" } else { "ref-gas" };
            for e in s.ends.as_ref().unwrap().iter().flatten() {
                if e.eq == ou_guid || e.eq == w1_guid || e.eq == w2_guid {
                    assert_eq!(e.port, want);
                }
            }
        }
        assert!(rs.specs.iter().any(|s| s.ends.as_ref().unwrap().iter().flatten().any(|e| e.eq == ou_guid)));
        assert!(rs.specs.iter().any(|s| s.ends.as_ref().unwrap().iter().flatten().any(|e| e.eq == w1_guid || e.eq == w2_guid)));
        // the kit: a refnet joint on each line, tagged BK1-L and BK1-G
        assert_eq!(rs.equipment.len(), 2);
        assert!(rs.equipment.iter().all(|e| e.kind == "refnet" && e.storey == storey_guid && e.guid.len() > 0));
        let kit_l = rs.equipment.iter().find(|e| e.tag == "BK1-L").unwrap();
        let kit_g = rs.equipment.iter().find(|e| e.tag == "BK1-G").unwrap();
        assert_eq!(kit_l.values.get("line").and_then(|v| v.as_str()), Some("liquid"));
        assert_eq!(kit_g.values.get("line").and_then(|v| v.as_str()), Some("gasline"));
        for e in [kit_l, kit_g] {
            assert_eq!(e.values.get("length").and_then(|v| v.as_f64()), Some(200.0));
            assert_eq!(e.values.get("offset").and_then(|v| v.as_f64()), Some(80.0));
            assert!(e.values.get("branch").and_then(|v| v.as_str()).is_some());
            assert!(e.values.get("flow").and_then(|v| v.as_str()).is_some());
        }
        // an end on a kit is fixed to the joint's guid and one of its ports
        let kit_guids: Vec<&str> = rs.equipment.iter().map(|e| e.guid.as_str()).collect();
        for s in &rs.specs {
            for e in s.ends.as_ref().unwrap().iter().flatten() {
                if kit_guids.contains(&e.eq.as_str()) {
                    assert!(e.port == "inlet" || e.port == "branch-a" || e.port == "branch-b", "{}", e.port);
                }
            }
        }
    }
}
