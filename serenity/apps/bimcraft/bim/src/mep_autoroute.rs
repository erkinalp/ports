//! mep/autoroute.js — BimCraft's adapter for the 3D MEP router (0.10 MEP.1). No DOM. The engine is shared (`mep_route_network`);
//! this module only reads the model for it and produces specs the run model's `place_run` takes, so the fittings, ports,
//! systems and IfcRelConnectsPorts come from the run model exactly as for a run a person draws.
//!
//!   `obstacle_classes()`              walls, slabs, beams, columns, the MEP classes, equipment and existing pipes and ducts
//!                                     (the IFC4 and IFC2X3 names)
//!   `obstacles_from(batches, class_of, to_plan, classes?, skip?)` → the box of each element of those classes in the
//!       loaded model (viewer metres → `to_plan` → the storey's plan mm); `skip(id)` leaves one out
//!   `to_plan_of(C, storey_world)`     the viewer's metres of ONE loaded model (web-ifc's coordination matrix C, no layer
//!                                     matrix) → a storey's plan mm (storeyWorld = `ModelWriter.storeyWorld(storey)`,
//!                                     building mm): the inverse of structure-ui.js's toViewer
//!   `plan_ducts(w, o)`                the supply network: the source and each terminal are duct ports of equipment
//!                                     (`mep.route.err.source`, `.terminal`, `.port`); the source's section, the main's
//!                                     fixed height (`h`, else the source's rectangular h); `size_for(q)` by equal
//!                                     friction (`mep_sizing::size_section`, rate typed or 0.8 Pa/m / 0.08 in. w.g./100 ft,
//!                                     unit `u` 'mm' or 'in'); `route_network`; the run specs (kind duct, system, shape,
//!                                     w, h, flow, role, points, ends fixed to the source's and its terminal's ports);
//!                                     `mep.route.err.none` when there is no route; failed terminals with the terminal
//!   `loads_of(terminals, flows, imperial)` → the typed airflow of each terminal in L/s (cfm → L/s, rounded to 0.001)
//!   `CFM_TO_LPS` 0.47194745
//!
//! `place_network(specs, loads, equipment)` (one model op: `place_equipment` → `place_run` → `set_calc_props`, one undo
//! step via `merge_journals`) waits on the model-ops/journal layer and is not ported here yet.

use std::collections::BTreeMap;

use cc_io_ifc::model::Id;
use serde_json::Value as J;

use crate::api::{JsErr, R};
use crate::draw::writer::W;
use crate::mep_equipment::{PlacedPort, Port, ReadEquipment, ports_at, read_equipment_ifc};
use crate::mep_route::Box3;
use crate::mep_route_network::{NetworkOpts, NetworkResult, NetworkRun, NetworkSource, NetworkTerminal, Section, route_network};
use crate::mep_route_systems::SpecEnd;
use crate::mep_sizing::{SizeRequest, size_section};
use crate::mep_structure::{MEP_CLASSES, set_members};
use crate::model::Batch;

/// `CFM_TO_LPS`: the typed unit's factor to L/s.
pub const CFM_TO_LPS: f64 = 0.47194745;

/// `OBSTACLE_CLASSES`: the structure sets, the MEP classes and the equipment / pipe / duct classes.
pub fn obstacle_classes() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    if let Some(st) = set_members("structure") {
        out.extend(st);
    }
    out.extend(MEP_CLASSES);
    out.extend([
        "IfcUnitaryEquipment",
        "IfcAirTerminal",
        "IfcAirTerminalBox",
        "IfcFan",
        "IfcPump",
        "IfcBoiler",
        "IfcTank",
        "IfcEnergyConversionDevice",
        "IfcFlowMovingDevice",
        "IfcFlowController",
        "IfcFlowTerminal",
        "IfcFlowStorageDevice",
        "IfcBuildingElementProxy",
    ]);
    out
}

/// One obstacle: its box in plan mm, the element it is and its class.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Obstacle {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub id: u32,
    pub cls: String,
}

/// `obstaclesFrom(batches, classOf, toPlan, { classes, skip })`: the box of each element of those classes, in plan mm.
pub fn obstacles_from(
    batches: &[&Batch],
    class_of: &BTreeMap<u32, String>,
    to_plan: &dyn Fn([f64; 3]) -> [f64; 3],
    classes: Option<&[&str]>,
    skip: Option<&dyn Fn(u32) -> bool>,
) -> Vec<Obstacle> {
    let want: Vec<&str> = match classes {
        Some(c) => c.to_vec(),
        None => obstacle_classes(),
    };
    // the boxes in the batches' metres, keyed by element id in first-seen order (JS Map's insertion order)
    let mut boxes: Vec<(u32, [f64; 6])> = Vec::new();
    let mut index: BTreeMap<u32, usize> = BTreeMap::new();
    for b in batches {
        let p = &b.positions;
        let e = &b.elems;
        for r in 0..e.ids.len() {
            let k = e.ids[r];
            let Some(cls) = class_of.get(&k) else { continue };
            if !want.iter().any(|w| w == cls) {
                continue;
            }
            if let Some(s) = skip
                && s(k)
            {
                continue;
            }
            let bi = match index.get(&k).copied() {
                Some(i) => i,
                None => {
                    boxes.push((k, [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY]));
                    index.insert(k, boxes.len() - 1);
                    boxes.len() - 1
                }
            };
            let bb = &mut boxes[bi].1;
            let v0 = e.v0[r] as usize * 3;
            let vend = (e.v0[r] + e.vn[r]) as usize * 3;
            let mut v = v0;
            while v < vend {
                for q in 0..3 {
                    let x = p.get(v + q).copied().unwrap_or(0.0) as f64;
                    if x < bb[q] {
                        bb[q] = x;
                    }
                    if x > bb[q + 3] {
                        bb[q + 3] = x;
                    }
                }
                v += 3;
            }
        }
    }
    let mut out: Vec<Obstacle> = Vec::new();
    for (id, bb) in &boxes {
        if !(bb[0] <= bb[3]) {
            continue;
        }
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for c in 0..8 {
            let src = [bb[if c & 1 != 0 { 3 } else { 0 }], bb[if c & 2 != 0 { 4 } else { 1 }], bb[if c & 4 != 0 { 5 } else { 2 }]];
            let q = to_plan(src);
            for j in 0..3 {
                if q[j] < min[j] {
                    min[j] = q[j];
                }
                if q[j] > max[j] {
                    max[j] = q[j];
                }
            }
        }
        out.push(Obstacle { min, max, id: *id, cls: class_of.get(id).cloned().unwrap_or_default() });
    }
    out
}

/// `ap(M, v)`: a column-major 4 × 4 applied to a point.
fn ap(m: [f64; 16], v: [f64; 3]) -> [f64; 3] {
    [
        m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12],
        m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13],
        m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14],
    ]
}

/// A rigid 4 × 4 (column-major) turned round: rotation transposed, translation brought back.
fn inv_rigid(m: [f64; 16]) -> [f64; 16] {
    let mut o = [m[0], m[4], m[8], 0.0, m[1], m[5], m[9], 0.0, m[2], m[6], m[10], 0.0, 0.0, 0.0, 0.0, 1.0];
    let t = ap(o, [m[12], m[13], m[14]]);
    o[12] = -t[0];
    o[13] = -t[1];
    o[14] = -t[2];
    o
}

/// `toPlanOf(C, storeyWorld)`: the viewer's metres of one loaded model → the storey's plan mm.
pub fn to_plan_of(c: [f64; 16], storey_world: [f64; 16]) -> impl Fn([f64; 3]) -> [f64; 3] {
    let ci = inv_rigid(c);
    let si = inv_rigid(storey_world);
    move |v: [f64; 3]| {
        let q = ap(ci, v);
        ap(si, [q[0] * 1000.0, -q[2] * 1000.0, q[1] * 1000.0])
    }
}

/// A duct port reference: the equipment (guid) and the port name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DuctPortRef {
    pub eq: String,
    pub port: String,
}

/// A terminal of the duct network: its equipment, port and airflow (L/s or cfm, in the typed unit).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DuctTerminalIn {
    pub eq: String,
    pub port: String,
    pub flow: f64,
}

/// `planDucts`'s options.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DuctOpt {
    pub storey: String,
    pub source: DuctPortRef,
    pub terminals: Vec<DuctTerminalIn>,
    pub obstacles: Vec<Box3>,
    /// default "supply"
    pub system: Option<String>,
    /// default 25
    pub clearance: Option<f64>,
    /// the friction rate typed (in. w.g./100 ft or Pa/m)
    pub rate: Option<f64>,
    /// the main's fixed height (typed unit); None: the source port's rectangular h
    pub h: Option<f64>,
    /// "mm" (default) | "in"
    pub u: Option<String>,
}

/// One duct run spec for the run model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DuctSpec {
    pub storey: String,
    pub kind: &'static str,
    pub system: String,
    pub shape: String,
    pub w: f64,
    pub h: f64,
    pub flow: f64,
    pub role: &'static str,
    pub points: Vec<[f64; 3]>,
    /// [start, end]: where the run leaves the source and where it ends on its terminal (None where it ends on a tee).
    pub ends: [Option<SpecEnd>; 2],
}

/// A terminal the network could not reach, with the terminal it was for.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DuctFailed {
    pub id: Option<String>,
    pub error: String,
    pub terminal: Option<DuctTerminalIn>,
}

/// `planDucts`'s answer.
#[derive(Debug, Clone, PartialEq)]
pub struct DuctPlan {
    pub ok: bool,
    /// `mep.route.err.none` when there is no route
    pub error: Option<&'static str>,
    pub net: NetworkResult,
    pub specs: Vec<DuctSpec>,
    pub failed: Vec<DuctFailed>,
}

fn section_of_port(p: &Port) -> Section {
    if p.shape == "round" {
        Section { shape: "round".into(), w: p.size, h: p.size }
    } else {
        Section { shape: if p.shape.is_empty() { "rect".into() } else { p.shape.to_string() }, w: p.size, h: p.h.unwrap_or(0.0) }
    }
}

/// `planDucts(w, o)`: the supply network from the source's duct port to the terminals' duct ports.
pub fn plan_ducts(w: &mut W, o: &DuctOpt) -> R<DuctPlan> {
    let eqs: Vec<ReadEquipment> = read_equipment_ifc(w)?;
    let port_of = |eqs: &[ReadEquipment], reference: &DuctPortRef, err: &'static str| -> R<(String, PlacedPort)> {
        let Some(eq) = eqs.iter().find(|e| Some(&e.guid) == Some(&reference.eq)) else { return Err(JsErr(err.to_string())) };
        let ps = ports_at(&eq.kind, &eq.values, eq.x, eq.y, eq.z, eq.rot).map_err(|e| JsErr(e.key.to_string()))?;
        let Some(p) = ps.into_iter().find(|x| x.port.name == reference.port) else { return Err(JsErr(err.to_string())) };
        if p.port.kind != "duct" {
            return Err(JsErr("mep.route.err.port".into()));
        }
        Ok((eq.guid.clone(), p))
    };
    let (src_guid, src_port) = port_of(&eqs, &o.source, "mep.route.err.source")?;
    let mut terms: Vec<(String, PlacedPort, DuctTerminalIn)> = Vec::new();
    for t in &o.terminals {
        let (g, p) = port_of(&eqs, &DuctPortRef { eq: t.eq.clone(), port: t.port.clone() }, "mep.route.err.terminal")?;
        terms.push((g, p, t.clone()));
    }
    let src_sec = section_of_port(&src_port.port);
    let h_opt = o.h.filter(|v| *v > 0.0);
    let fixed_h: Option<f64> = match h_opt {
        Some(h) => Some(h),
        None => {
            if src_sec.shape == "round" {
                None
            } else {
                Some(src_sec.h)
            }
        }
    };
    let u = o.u.clone().unwrap_or_else(|| "mm".to_string());
    let r8 = o.rate.filter(|v| *v > 0.0).unwrap_or(if u == "in" { 0.08 } else { 0.8 });
    // a common equal-friction starting point; the person types their own
    let shape = if fixed_h.is_some() { "rect" } else { "round" };
    let size_for = |q: f64| -> Section {
        let req = SizeRequest { q, rate: r8, shape: shape.into(), h: fixed_h, unit: u.clone(), mat: "galv".into(), max_aspect: 4.0 };
        match size_section(&req) {
            Some(d) => Section { shape: shape.into(), w: d.w, h: if fixed_h.is_some() { d.h } else { d.w } },
            None => src_sec.clone(),
        }
    };
    let net_terms: Vec<NetworkTerminal> = terms
        .iter()
        .enumerate()
        .map(|(i, (_, p, t))| NetworkTerminal {
            id: i.to_string(),
            p: p.at,
            out: p.axis,
            flow: t.flow,
            section: Some(section_of_port(&p.port)),
        })
        .collect();
    let mut opts = NetworkOpts::new(
        NetworkSource { p: src_port.at, out: src_port.axis, section: Some(src_sec.clone()) },
        net_terms,
        o.obstacles.clone(),
    );
    opts.clearance = Some(o.clearance.unwrap_or(25.0));
    let net = route_network(&opts, &size_for);
    let failed_of = |net: &NetworkResult| -> Vec<DuctFailed> {
        net.failed
            .iter()
            .map(|f| {
                let terminal = f.id.as_ref().and_then(|id| id.parse::<usize>().ok()).and_then(|i| terms.get(i).map(|(_, _, t)| t.clone()));
                DuctFailed { id: f.id.clone(), error: f.error.clone(), terminal }
            })
            .collect()
    };
    if !net.ok {
        let failed = failed_of(&net);
        return Ok(DuctPlan { ok: false, error: Some("mep.route.err.none"), net, specs: Vec::new(), failed });
    }
    let system = o.system.clone().unwrap_or_else(|| "supply".to_string());
    let specs: Vec<DuctSpec> = net
        .runs
        .iter()
        .map(|r: &NetworkRun| {
            let t = r.terminal.as_ref().and_then(|id| id.parse::<usize>().ok()).and_then(|i| terms.get(i));
            let end_of = |t: &(String, PlacedPort, DuctTerminalIn)| -> SpecEnd { SpecEnd { eq: t.0.clone(), port: t.1.port.name.clone() } };
            DuctSpec {
                storey: o.storey.clone(),
                kind: "duct",
                system: system.clone(),
                shape: r.section.shape.clone(),
                w: r.section.w,
                h: r.section.h,
                flow: r.flow,
                role: r.role,
                points: r.points.clone(),
                ends: [
                    if r.start == "source" { Some(SpecEnd { eq: src_guid.clone(), port: src_port.port.name.clone() }) } else { None },
                    t.map(end_of),
                ],
            }
        })
        .collect();
    let failed = failed_of(&net);
    Ok(DuctPlan { ok: true, error: None, net, specs, failed })
}

/// One terminal's airflow to keep on the terminal (CadCraft_MepCalc AirflowLps, L/s).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DuctLoad {
    pub guid: String,
    pub airflow_lps: f64,
}

/// `loadsOf(terminals, flows, imperial)`: each terminal's typed airflow in L/s (cfm → L/s), to 0.001.
pub fn loads_of(terminals: &[DuctTerminalIn], flows: &[f64], imperial: bool) -> Vec<DuctLoad> {
    terminals
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let f = flows.get(i).copied().unwrap_or(f64::NAN);
            DuctLoad { guid: t.eq.clone(), airflow_lps: crate::js::round(f * if imperial { CFM_TO_LPS } else { 1.0 } * 1000.0) / 1000.0 }
        })
        .collect()
}

#[allow(dead_code)]
fn _unused(_: Id, _: J) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::draw::place::Placer;
    use crate::model::Runs;
    use std::sync::Arc;

    fn open() -> Editor {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap()
    }

    fn guid_of(w: &mut W, id: Id) -> String {
        w.line(id).unwrap().unwrap().a("GlobalId").val().string()
    }

    #[test]
    fn autoroute_planes_obstacles_and_duct_plan() {
        // the obstacle classes: structure + MEP + equipment and pipe classes
        let oc = obstacle_classes();
        assert!(oc.contains(&"IfcWall") && oc.contains(&"IfcPipeSegment") && oc.contains(&"IfcBuildingElementProxy"));
        assert_eq!(oc.len(), 9 + 7 + 13);
        // toPlanOf: identity C and storey world → metres to plan mm (x, -z, y)
        let id4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let tp = to_plan_of(id4, id4);
        assert_eq!(tp([1.0, 2.0, 3.0]), [1000.0, -3000.0, 2000.0]);
        let tp0 = to_plan_of(id4, id4);
        // a translation brought back by invRigid: C moves x by +5 m, the plan sees it at (1000 - 5000)
        let mut c = id4;
        c[12] = 5.0;
        let tp = to_plan_of(c, id4);
        assert_eq!(tp([6.0, 0.0, 0.0]), [1000.0, 0.0, 0.0]);
        // obstaclesFrom: one triangle of class IfcWall becomes a box in plan mm; another class is left out
        let positions: Vec<f32> = vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let batch = Batch {
            storey: 0.0,
            space: false,
            color: [0.0; 4],
            positions,
            normals: Vec::new(),
            indices: Vec::new(),
            tri_ids: Vec::new(),
            elems: Runs { ids: vec![7, 8], t0: vec![0, 0], tn: vec![0, 0], v0: vec![0, 3], vn: vec![3, 3] },
        };
        let mut class_of: BTreeMap<u32, String> = BTreeMap::new();
        class_of.insert(7, "IfcWall".into());
        class_of.insert(8, "IfcSpace".into());
        let obs = obstacles_from(&[&batch], &class_of, &tp0, None, None);
        assert_eq!(obs.len(), 1);
        assert_eq!(obs[0].id, 7);
        assert_eq!(obs[0].cls, "IfcWall");
        // the triangle is in the z = 0 plane: plan x 0..1000, plan y 0, plan z 0..1000
        assert_eq!(obs[0].min, [0.0, 0.0, 0.0]);
        assert_eq!(obs[0].max, [1000.0, 0.0, 1000.0]);
        let skipped = obstacles_from(&[&batch], &class_of, &tp0, None, Some(&|id| id == 7));
        assert!(skipped.is_empty());
        // loadsOf: L/s as typed, cfm to L/s
        let terms = vec![
            DuctTerminalIn { eq: "A".into(), port: "neck".into(), flow: 50.0 },
            DuctTerminalIn { eq: "B".into(), port: "neck".into(), flow: 40.0 },
        ];
        let l = loads_of(&terms, &[50.0, 40.0], false);
        assert_eq!(l[0], DuctLoad { guid: "A".into(), airflow_lps: 50.0 });
        assert_eq!(l[1], DuctLoad { guid: "B".into(), airflow_lps: 40.0 });
        let li = loads_of(&terms, &[100.0, 200.0], true);
        assert_eq!(li[0].airflow_lps, 47.195);
        assert_eq!(li[1].airflow_lps, 94.389);

        // the house model: a terminal's duct outlet as the source and two round diffusers' necks as the terminals
        let mut ed = open();
        let storey = ed.api.ids("IFCBUILDINGSTOREY", false)[0];
        let storey_guid = ed.api.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let place = |ed: &mut Editor, spec: serde_json::Value| -> Id {
            let mut pl = Placer::new(&mut ed.api).unwrap();
            pl.place_equipment_item(&spec).unwrap().id
        };
        let src = place(
            &mut ed,
            serde_json::json!({"kind": "terminal", "storey": storey_guid, "x": 0, "y": 0, "z": 0, "rot": 0, "tag": "T-1", "values": {}}),
        );
        let d1 = place(
            &mut ed,
            serde_json::json!({"kind": "diffuser_round", "storey": storey_guid, "x": 2000, "y": 0, "z": 0, "rot": 0, "tag": "D-1", "values": {}}),
        );
        let d2 = place(
            &mut ed,
            serde_json::json!({"kind": "diffuser_round", "storey": storey_guid, "x": 4000, "y": 1000, "z": 0, "rot": 0, "tag": "D-2", "values": {}}),
        );
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let src_guid = guid_of(&mut w, src);
        let d1_guid = guid_of(&mut w, d1);
        let d2_guid = guid_of(&mut w, d2);
        let o = DuctOpt {
            storey: storey_guid.clone(),
            source: DuctPortRef { eq: src_guid.clone(), port: "outlet".into() },
            terminals: vec![
                DuctTerminalIn { eq: d1_guid.clone(), port: "neck".into(), flow: 50.0 },
                DuctTerminalIn { eq: d2_guid.clone(), port: "neck".into(), flow: 40.0 },
            ],
            system: None,
            clearance: Some(25.0),
            u: Some("mm".into()),
            ..DuctOpt::default()
        };
        let plan = plan_ducts(&mut w, &o).unwrap();
        assert!(plan.ok, "error={:?} failed={:?} net_failed={:?} notes={:?}", plan.error, plan.failed, plan.net.failed, plan.net.notes);
        assert!(plan.error.is_none());
        assert!(plan.net.ok);
        assert!(plan.failed.is_empty());
        for s in &plan.specs {
            assert_eq!((s.kind, s.system.as_str(), s.storey.as_str()), ("duct", "supply", storey_guid.as_str()));
            assert!(s.w > 0.0 && s.h > 0.0, "{}×{}", s.w, s.h);
            assert!(s.points.len() >= 2);
        }
        // the JS oracle's network (node, app/mep-route/network.js routeNetwork on the same input): one tee on the
        // main's riser at [1695,0,1180], the main to the far diffuser, the branch to the near one, three runs
        assert_eq!(plan.net.tees.len(), 1);
        assert_eq!((plan.net.tees[0].at, plan.net.tees[0].leg), ([1695.0, 0.0, 1180.0], 1));
        assert_eq!(
            plan.net.paths[0].points,
            vec![
                [500.0, 0.0, 175.0],
                [1695.0, 0.0, 175.0],
                [1695.0, 0.0, 1810.0],
                [4000.0, 0.0, 1810.0],
                [4000.0, 1000.0, 1810.0],
                [4000.0, 1000.0, 175.0]
            ]
        );
        assert_eq!(
            plan.net.paths[1].points,
            vec![[1695.0, 0.0, 1180.0], [2960.0, 0.0, 1180.0], [2960.0, 0.0, 465.0], [2000.0, 0.0, 465.0], [2000.0, 0.0, 175.0]]
        );
        assert_eq!(plan.specs.len(), 3);
        // the main's first piece: the source's own section (rect 400×300), flow 90, leaving the outlet, ending on a joint
        let s0 = &plan.specs[0];
        assert_eq!((s0.role, s0.shape.as_str(), s0.w, s0.h, s0.flow), ("main", "rect", 400.0, 300.0, 90.0));
        assert_eq!(s0.points, vec![[500.0, 0.0, 175.0], [1695.0, 0.0, 175.0], [1695.0, 0.0, 1810.0]]);
        assert_eq!(
            (s0.ends[0].as_ref().unwrap().eq.as_str(), s0.ends[0].as_ref().unwrap().port.as_str(), s0.ends[1].is_none()),
            (src_guid.as_str(), "outlet", true)
        );
        // the main's last piece: the far diffuser's neck (round 160), flow 40, ending on its neck
        let s1 = &plan.specs[1];
        assert_eq!((s1.role, s1.shape.as_str(), s1.w, s1.flow), ("main", "round", 160.0, 40.0));
        assert_eq!(s1.points, vec![[1695.0, 0.0, 1810.0], [4000.0, 0.0, 1810.0], [4000.0, 1000.0, 1810.0], [4000.0, 1000.0, 175.0]]);
        assert_eq!(
            (s1.ends[0].is_none(), s1.ends[1].as_ref().unwrap().eq.as_str(), s1.ends[1].as_ref().unwrap().port.as_str()),
            (true, d2_guid.as_str(), "neck")
        );
        // the branch: round 160, flow 50, from the tee to the near diffuser's neck
        let s2 = &plan.specs[2];
        assert_eq!((s2.role, s2.shape.as_str(), s2.w, s2.flow), ("branch", "round", 160.0, 50.0));
        assert_eq!(
            s2.points,
            vec![[1695.0, 0.0, 1180.0], [2960.0, 0.0, 1180.0], [2960.0, 0.0, 465.0], [2000.0, 0.0, 465.0], [2000.0, 0.0, 175.0]]
        );
        assert_eq!(
            (s2.ends[0].is_none(), s2.ends[1].as_ref().unwrap().eq.as_str(), s2.ends[1].as_ref().unwrap().port.as_str()),
            (true, d1_guid.as_str(), "neck")
        );
        // a source port that is not a duct port: the refusal key
        let e =
            plan_ducts(&mut w, &DuctOpt { source: DuctPortRef { eq: src_guid.clone(), port: "nope".into() }, ..o.clone() }).unwrap_err();
        assert_eq!(e.0, "mep.route.err.source");
        let e = plan_ducts(
            &mut w,
            &DuctOpt { terminals: vec![DuctTerminalIn { eq: "nope".into(), port: "neck".into(), flow: 10.0 }], ..o.clone() },
        )
        .unwrap_err();
        assert_eq!(e.0, "mep.route.err.terminal");
    }
}
