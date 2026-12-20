//! The Connections check (`app/mep/connections.js`): what is not joined up, as drawn — connections and sizes, never
//! flows or pressures.
//!
//! Issues: `open-port` (a port of a piece of equipment nothing is connected to, warn), `open-end` (a run ending with
//! nothing on its end, warn; a run left open by a move of equipment says why in its key `mep.chk.open-end.<why>`),
//! `kind` (a pipe joined to a duct, error), `size` (joined ports of different sizes, error), `system` (joined ports of
//! different systems, error), `fixed-gone` (a run end fixed to a port that is no longer in the model, error), `no-source`
//! (a run whose connected network has no equipment port that supplies it, warn; drains, storm and vents are not checked —
//! their water comes from fixtures), `spec-fitting` (a tee or reducer on a run whose pipe spec says it has none, warn),
//! `family-size` (a manufacturer's family on a run of another size: drawn at its own size, never stretched, warn),
//! `family-gone` (a run names a family no longer in the model, error), `ufh-loose` (an underfloor heating loop not
//! connected to its manifold at both ends, warn), `flex-long` (a flexible duct longer than the
//! model's limit, warn) and `loose` (elbows, tees and reducers joined to nothing: one line, warn).

use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::W;
use crate::mep_equipment::{KINDS, ReadEquipment, ports_at, read_equipment_ifc};
use crate::mep_model::{Run, read_runs, section_of, system_drain};
use crate::mep_oem::{FitSection, OemRegistry, size_fits};
use crate::mep_ports::{CheckIssue, Port, read_ports, size_mismatch};
use crate::pipe_specs::SpecRegistry;
use crate::wapi::P;

/// `checkConnections(w)`'s answer: the issues (errors first, each group in the order found), their counts, how many
/// ports were read and how many connections were found.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectionsReport {
    pub issues: Vec<CheckIssue>,
    pub errors: usize,
    pub warns: usize,
    pub ports: usize,
    pub connections: usize,
}

fn run_fill(r: &Run) -> HashMap<String, String> {
    let mut fill = HashMap::new();
    fill.insert("kind".into(), r.kind.clone());
    fill.insert("system".into(), r.system.clone());
    fill.insert("size".into(), if r.kind == "pipe" { r.size.clone() } else { "null".into() });
    fill.insert("guid".into(), r.guid.clone());
    fill
}

fn el_key(id: Id) -> String {
    format!("el:{}", crate::js::num_str(id))
}

fn find(parent: &mut HashMap<String, String>, x: &str) -> String {
    let mut cur = x.to_string();
    loop {
        let Some(p) = parent.get(&cur).cloned() else { break };
        if p == cur {
            break;
        }
        let gp = parent.get(&p).cloned().unwrap_or_else(|| p.clone());
        parent.insert(cur.clone(), gp.clone());
        cur = gp;
    }
    cur
}

fn join(parent: &mut HashMap<String, String>, a: &str, b: &str) {
    let ra = find(parent, a);
    let rb = find(parent, b);
    if ra != rb {
        parent.insert(ra, rb);
    }
}

fn node(parent: &mut HashMap<String, String>, x: &str) {
    parent.entry(x.to_string()).or_insert_with(|| x.to_string());
}

/// A section as `sizeFits` reads it: the pipe's size name/label, or the duct's sides.
fn fit_section(sec: &crate::mep_model::Section, r: &Run, reg: Option<&SpecRegistry>) -> FitSection {
    let p = if sec.kind == "pipe" { crate::mep_pipes::pipe_size(&r.mat, &r.cls, &r.size, reg) } else { None };
    FitSection {
        kind: sec.kind.to_string(),
        od: sec.od.unwrap_or(0.0),
        w: sec.w,
        h: sec.h,
        round: sec.round,
        p_nominal: p.as_ref().map(|p| p.size.clone()).unwrap_or_default(),
        p_size: p.as_ref().map(|p| p.size.clone()).unwrap_or_default(),
        label: sec.label.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn push_issue(
    issues: &mut Vec<CheckIssue>,
    code: &'static str,
    level: &'static str,
    fill: HashMap<String, String>,
    ids: Vec<Id>,
    at: Option<[f64; 3]>,
    storey: Option<Id>,
) {
    issues.push(CheckIssue { code, level, key: format!("mep.chk.{code}"), fill, ids, at, storey });
}

/// `checkConnections(w)`: the ports (`mep_ports::read_ports`), the runs (`read_runs`) and the equipment
/// (`read_equipment_ifc`) checked against each other. See the module's notes for the issues.
pub fn check_connections(w: &mut W, reg: Option<&SpecRegistry>, oems: Option<&OemRegistry>) -> R<ConnectionsReport> {
    let ports = read_ports(w, reg)?;
    let runs = read_runs(w)?;
    let eqs = read_equipment_ifc(w)?;
    let by_id: HashMap<u64, &Port> = ports.iter().map(|p| (p.id as u64, p)).collect();
    let eq_by_id: HashMap<u64, &ReadEquipment> = eqs.iter().map(|e| (e.id as u64, e)).collect();
    let eq_by_guid: HashMap<&str, &ReadEquipment> = eqs.iter().map(|e| (e.guid.as_str(), e)).collect();
    let run_by_guid: HashMap<&str, &Run> = runs.iter().map(|r| (r.guid.as_str(), r)).collect();
    let mut issues: Vec<CheckIssue> = Vec::new();
    let mut connections = 0usize;
    for p in &ports {
        if p.connected_to.is_none() {
            if p.role == "equipment"
                && let Some(owner) = p.owner
                && let Some(e) = eq_by_id.get(&(owner as u64))
            {
                let mut fill = HashMap::new();
                fill.insert("kind".into(), e.kind.clone());
                fill.insert("tag".into(), e.tag.clone());
                let port = p.port_name.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| p.name.clone());
                fill.insert("port".into(), port);
                push_issue(&mut issues, "open-port", "warn", fill, vec![owner], p.at, p.storey);
            } else if p.role == "run"
                && let Some(r) = p.run.as_deref().and_then(|g| run_by_guid.get(g).copied())
            {
                push_issue(&mut issues, "open-end", "warn", run_fill(r), p.owner.into_iter().collect(), p.at, p.storey);
                if !r.open_why.is_empty()
                    && let Some(last) = issues.last_mut()
                {
                    last.key = format!("mep.chk.open-end.{}", r.open_why);
                }
            }
            continue;
        }
        let Some(q) = p.connected_to.and_then(|c| by_id.get(&(c as u64)).copied()) else { continue };
        if q.id < p.id {
            continue; // each connection once
        }
        connections += 1;
        let ids: Vec<Id> = [p.owner, q.owner].into_iter().flatten().collect();
        if let (Some(a), Some(b)) = (&p.kind, &q.kind)
            && a != b
        {
            let mut fill = HashMap::new();
            fill.insert("a".into(), a.clone());
            fill.insert("b".into(), b.clone());
            push_issue(&mut issues, "kind", "error", fill, ids, p.at, p.storey);
            continue;
        }
        if let (Some(a), Some(b)) = (&p.system, &q.system)
            && a != b
        {
            let mut fill = HashMap::new();
            fill.insert("a".into(), a.clone());
            fill.insert("b".into(), b.clone());
            fill.insert("kind".into(), p.kind.clone().or_else(|| q.kind.clone()).unwrap_or_default());
            push_issue(&mut issues, "system", "error", fill, ids.clone(), p.at, p.storey);
        }
        if let Some((a, b)) = size_mismatch(p, q) {
            let mut fill = HashMap::new();
            fill.insert("a".into(), a);
            fill.insert("b".into(), b);
            push_issue(&mut issues, "size", "error", fill, ids, p.at, p.storey);
        }
    }
    // fixed ends whose port is gone
    for r in &runs {
        for k in 0..2 {
            let Some(f) = &r.ends[k] else { continue };
            let ok = match eq_by_guid.get(f.eq.as_str()).copied() {
                Some(e) if KINDS.contains(&e.kind.as_str()) => match ports_at(&e.kind, &e.values, 0.0, 0.0, 0.0, 0.0) {
                    Ok(ps) => ps.iter().any(|p| p.port.name == f.port),
                    Err(_) => false,
                },
                _ => false,
            };
            if !ok {
                let mut fill = run_fill(r);
                fill.insert("end".into(), if k == 1 { "end".into() } else { "start".into() });
                fill.insert("port".into(), f.port.clone());
                let i = if k == 1 { r.points.len().saturating_sub(1) } else { 0 };
                push_issue(
                    &mut issues,
                    "fixed-gone",
                    "error",
                    fill,
                    r.parts.iter().take(1).copied().collect(),
                    r.points.get(i).copied(),
                    r.storey,
                );
            }
        }
    }
    // an underfloor loop whose ends are no longer on its manifold (the manifold was moved, changed or deleted)
    for l in crate::mep_ufh_model::read_loops(w)? {
        let mut on = 0usize;
        for p in &ports {
            if p.owner != Some(l.id) {
                continue;
            }
            let Some(pn) = p.port_name.clone() else { continue };
            let Some(q) = p.connected_to.and_then(|c| by_id.get(&(c as u64)).copied()) else { continue };
            if q.port_name.as_deref() == Some(format!("{pn}-{}", crate::js::num_str(l.outlet)).as_str())
                && q.owner_guid.as_deref() == Some(l.manifold.as_str())
            {
                on += 1;
            }
        }
        if on < 2 {
            let mut fill = HashMap::new();
            fill.insert("n".into(), crate::js::num_str(l.number));
            fill.insert("room".into(), l.room_name.clone());
            push_issue(&mut issues, "ufh-loose", "warn", fill, vec![l.id], l.points.first().copied(), l.storey);
        }
    }
    // a flexible duct longer than the model's limit (flex.js)
    let longest = crate::mep_flex::flex_max(w)?;
    if longest > 0.0 {
        for r in &runs {
            if r.kind != "duct" || !r.flex {
                continue;
            }
            let len = crate::mep_write::run_length(r);
            if len > longest + 0.5 {
                let mut fill = HashMap::new();
                fill.insert("len".into(), crate::js::num_str(len));
                fill.insert("max".into(), crate::js::num_str(longest));
                push_issue(&mut issues, "flex-long", "warn", fill, r.parts.clone(), r.points.first().copied(), r.storey);
            }
        }
    }
    // what a run's pipe spec does not make, and families that are not the run's size
    for r in &runs {
        let sp = if r.kind == "pipe" { reg.and_then(|g| g.spec_of_material(&r.mat)).cloned() } else { None };
        if let Some(sp) = &sp
            && (!sp.tees || !sp.reducers)
        {
            for &id in &r.parts {
                let f = w.read_pset(id, "CadCraft_MepFitting")?;
                let k = f.as_ref().and_then(|f| f.get("Kind")).filter(|v| v.truthy()).map(P::string).unwrap_or_default();
                if (k == "tee" && !sp.tees) || (k == "reducer" && !sp.reducers) {
                    let mut fill = HashMap::new();
                    fill.insert("name".into(), sp.name.clone());
                    fill.insert("what".into(), k);
                    fill.insert(
                        "size".into(),
                        f.as_ref().and_then(|f| f.get("Size")).filter(|v| v.truthy()).map(P::string).unwrap_or_default(),
                    );
                    push_issue(&mut issues, "spec-fitting", "warn", fill, vec![id], r.points.first().copied(), r.storey);
                }
            }
        }
        for v in &r.valves {
            let Some(fam_id) = v.fam.as_ref().filter(|s| !s.is_empty()) else { continue };
            let Some(fam) = oems.and_then(|g| g.family_by_id(fam_id)) else {
                let mut fill = run_fill(r);
                fill.insert("family".into(), fam_id.clone());
                push_issue(
                    &mut issues,
                    "family-gone",
                    "error",
                    fill,
                    r.parts.iter().take(1).copied().collect(),
                    r.points.first().copied(),
                    r.storey,
                );
                continue;
            };
            if let Some(sec) = section_of(r, reg) {
                let fit = size_fits(fam, &fit_section(&sec, r, reg));
                if !fit.ok {
                    let mut fill = HashMap::new();
                    fill.insert("name".into(), fam.name.clone());
                    let have =
                        fit.nominal.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| crate::js::num_str(fit.have.unwrap_or(f64::NAN)));
                    fill.insert("have".into(), have);
                    fill.insert("want".into(), sec.label.clone());
                    let mut ids: Vec<Id> = Vec::new();
                    for &id in &r.parts {
                        if let Some(ps) = w.read_pset(id, "CadCraft_Valve")?
                            && ps.get("FamilyId").map(P::string).as_deref() == Some(fam.id.as_str())
                        {
                            ids.push(id);
                        }
                    }
                    push_issue(&mut issues, "family-size", "warn", fill, ids, r.points.first().copied(), r.storey);
                }
            }
        }
    }
    // networks: elements joined through their ports (a run's parts are one); a run with no supplying equipment port
    let mut parent: HashMap<String, String> = HashMap::new();
    let mut part_run: HashMap<u64, String> = HashMap::new();
    for r in &runs {
        let rk = format!("run:{}", r.guid);
        node(&mut parent, &rk);
        for &id in &r.parts {
            part_run.insert(id as u64, r.guid.clone());
            let ek = el_key(id);
            node(&mut parent, &ek);
            join(&mut parent, &ek, &rk);
        }
    }
    for p in &ports {
        let Some(owner) = p.owner else { continue };
        let ek = el_key(owner);
        node(&mut parent, &ek);
        if let Some(q) = p.connected_to.and_then(|c| by_id.get(&(c as u64)).copied())
            && let Some(qo) = q.owner
        {
            let qk = el_key(qo);
            node(&mut parent, &qk);
            join(&mut parent, &ek, &qk);
        }
    }
    let mut supplied: HashSet<String> = HashSet::new();
    for p in &ports {
        let Some(owner) = p.owner else { continue };
        if part_run.contains_key(&(owner as u64)) {
            continue; // a run's own ports never supply it
        }
        if p.flow == "SOURCE" || p.flow == "SOURCEANDSINK" {
            let root = find(&mut parent, &el_key(owner));
            supplied.insert(root);
        }
    }
    for r in &runs {
        if r.kind == "pipe" && (matches!(r.system.as_str(), "san" | "storm" | "vent") || system_drain(&r.system)) {
            continue;
        }
        let root = find(&mut parent, &format!("run:{}", r.guid));
        if !supplied.contains(&root) {
            push_issue(&mut issues, "no-source", "warn", run_fill(r), r.parts.clone(), r.points.first().copied(), r.storey);
        }
    }
    // MW.533: elbows, tees and reducers left behind (a line only when there are some)
    let loose = crate::mep_loose::read_loose(w, reg)?;
    if !loose.is_empty() {
        let mut kinds: Vec<(String, usize)> = Vec::new();
        for f in &loose {
            match kinds.iter_mut().find(|(k, _)| *k == f.kind) {
                Some((_, c)) => *c += 1,
                None => kinds.push((f.kind.clone(), 1)),
            }
        }
        let kinds_text = kinds
            .iter()
            .map(|(n, c)| format!("{} ×{}", crate::draw::tr::t(&format!("mep.loose.kind.{}", n.to_lowercase()), &[]), c))
            .collect::<Vec<_>>()
            .join(", ");
        let mut fill = HashMap::new();
        fill.insert("n".into(), loose.len().to_string());
        fill.insert("kinds".into(), kinds_text);
        push_issue(&mut issues, "loose", "warn", fill, loose.iter().map(|f| f.id).collect(), loose[0].at, loose[0].storey);
    }
    let errors = issues.iter().filter(|i| i.level == "error").count();
    let warns = issues.iter().filter(|i| i.level == "warn").count();
    issues.sort_by_key(|i| if i.level == "error" { 0 } else { 1 });
    Ok(ConnectionsReport { issues, errors, warns, ports: ports.len(), connections })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::mep_model::{RunEnd, RunValve, read_runs, write_def};
    use crate::mep_oem::{OemRegistry, clean_family};
    use crate::mep_write::{WriteCtx, place_run_in, port_at, ports_of_parts};
    use crate::pipe_specs::{SpecRegistry, clean_spec, spec_value, starter_spec};
    use crate::wapi::JV;
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn check_connections_reports_run_side_issues_as_the_js() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
        let spec_of = |system: &str, mat: &str, cls: &str, size: &str, y: f64| -> serde_json::Value {
            json!({"kind": "pipe", "system": system, "mat": mat, "cls": cls, "size": size, "shape": "round",
                "points": [[0, y, 0], [1000, y, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]})
        };
        let p1 = place_run_in(&mut w, &mut ctx, &spec_of("cw", "copper", "L", "3/4", 5000.0), None, None).unwrap();
        let p2 = place_run_in(&mut w, &mut ctx, &spec_of("cw", "copper", "L", "3/4", 7000.0), None, None).unwrap();
        let p3 = place_run_in(&mut w, &mut ctx, &spec_of("cw", "copper", "L", "3/4", 9000.0), None, None).unwrap();
        let p4 = place_run_in(&mut w, &mut ctx, &spec_of("chw", "copper", "L", "1-1/2", 11000.0), None, None).unwrap();
        let p5 = place_run_in(&mut w, &mut ctx, &spec_of("cw", "copper", "L", "3/4", 12000.0), None, None).unwrap();
        let find = |w: &mut W, guid: &str| -> Run { read_runs(w).unwrap().into_iter().find(|r| r.guid == guid).unwrap() };
        // run1: left open by a move of equipment: its open ends say why
        let mut r1 = find(&mut w, &p1.guid);
        r1.open_why = "no-route".into();
        r1.open_why_set = true;
        write_def(&mut w, r1.id, &r1, None).unwrap();
        // run2: its start fixed to a port of equipment that is gone
        let mut r2 = find(&mut w, &p2.guid);
        r2.ends[0] = Some(RunEnd { eq: "GONE".into(), port: "in".into() });
        write_def(&mut w, r2.id, &r2, None).unwrap();
        // run3: a family that is gone
        let mut r3 = find(&mut w, &p3.guid);
        r3.valves = vec![RunValve { s: 500.0, kind: "oem".into(), fam: Some("nope".into()), kpa: None }];
        write_def(&mut w, r3.id, &r3, None).unwrap();
        // run4: a family of another size (ports 50 mm / nominal 2 on a 1-1/2" copper run)
        let fam = clean_family(&json!({
            "name": "My Valve", "maker": "ACME", "id": "my-valve", "base": "valve",
            "body": { "positions": [0, 0, 0, 100, 0, 0, 100, 0, 20, 0, 0, 20], "indices": [0, 1, 2, 0, 2, 3] },
            "ports": [
                {"name": "in", "kind": "pipe", "system": "chw", "direction": "in", "size": 50, "nominal": "2", "x": 0, "y": 0, "z": 0, "axis": [-1, 0, 0]},
                {"name": "out", "kind": "pipe", "system": "chw", "direction": "out", "size": 50, "nominal": "2", "x": 100, "y": 0, "z": 0, "axis": [1, 0, 0]}
            ]
        }))
        .unwrap();
        let mut oems = OemRegistry::default();
        oems.set_model_families(&[fam.clone()]);
        let mut r4 = find(&mut w, &p4.guid);
        r4.valves = vec![RunValve { s: 500.0, kind: "oem".into(), fam: Some("my-valve".into()), kpa: None }];
        write_def(&mut w, r4.id, &r4, None).unwrap();
        // a spec run: tees not made by the spec, but a branch tees into it
        let mut raw = starter_spec("asme-bpe-tube").unwrap();
        {
            let o = raw.as_object_mut().unwrap();
            o.insert("id".into(), serde_json::Value::String("site-tube-a".into()));
            o.insert("name".into(), serde_json::Value::String("Site tube A".into()));
            o.insert("builtin".into(), serde_json::Value::String(String::new()));
            o.insert("colour".into(), serde_json::Value::String(String::new()));
            o.insert("tees".into(), serde_json::Value::Bool(false));
        }
        let spec = clean_spec(&raw).unwrap();
        let mut sreg = SpecRegistry::new();
        sreg.set_model_specs(&[spec_value(&spec)]);
        let host = place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "pipe", "system": "chw", "mat": "spec:site-tube-a", "cls": "", "size": "1\"", "shape": "round",
                "points": [[0, -3000, 0], [4000, -3000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            Some(&sreg),
            None,
        )
        .unwrap();
        place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "pipe", "system": "chw", "mat": "spec:site-tube-a", "cls": "", "size": "1\"", "shape": "round",
                "points": [[2000, -1000, 0], [2000, -3000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            Some(&sreg),
            None,
        )
        .unwrap();
        // run5: its start port joined to a SOURCE port of another element, so its network is supplied
        {
            let g = w.guid();
            let oh = w.owner_history();
            let pl = w.place_at(Some(lp), 0.0, 0.0, 0.0, 0.0).unwrap();
            let n = w.l("Pump");
            let ot = w.l("Pump");
            let stub =
                w.make("IFCELEMENTASSEMBLY", vec![g, oh, n, JV::Null, ot, JV::H(pl), JV::Null, JV::Null, JV::e("USERDEFINED")]).unwrap();
            w.contain(stub, storey).unwrap();
            let fr = w.axis_frame([0.0, 12000.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]).unwrap();
            let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(lp), JV::H(fr)]).unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            let nm = w.l("Port");
            let sp = w
                .make(
                    "IFCDISTRIBUTIONPORT",
                    vec![g, oh, nm, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e("SOURCE"), JV::e("PIPE"), JV::e("DOMESTICCOLDWATER")],
                )
                .unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            w.make("IFCRELCONNECTSPORTTOELEMENT", vec![g, oh, JV::Null, JV::Null, JV::H(sp), JV::H(stub)]).unwrap();
            let r5 = find(&mut w, &p5.guid);
            let rports = ports_of_parts(&mut w, &r5.parts).unwrap();
            let start = rports.iter().copied().find(|&id| port_at(&mut w, id).unwrap() == Some([0.0, 12000.0, 0.0])).unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            w.make("IFCRELCONNECTSPORTS", vec![g, oh, JV::Null, JV::Null, JV::H(start), JV::H(sp), JV::Null]).unwrap();
        }
        // the parts now (later regens rewrote the runs whose valves changed their fingerprint)
        let part2 = find(&mut w, &p2.guid).parts[0];
        let part3 = find(&mut w, &p3.guid).parts[0];
        let rep = check_connections(&mut w, Some(&sreg), Some(&oems)).unwrap();
        // errors first, then warns; counts agree; the one join we made
        assert_eq!(rep.errors, 2, "{:?}", rep.issues.iter().map(|i| (i.code, i.level)).collect::<Vec<_>>());
        assert_eq!(rep.errors + rep.warns, rep.issues.len());
        assert_eq!(rep.issues.first().map(|i| i.level), Some("error"));
        assert_eq!(rep.issues.last().map(|i| i.level), Some("warn"));
        // the stub join plus the touching ports of the tee's parts and the branch end (regen's connectPorts)
        assert!(rep.connections >= 1, "connections: {}", rep.connections);
        // fixed-gone
        let fg = rep.issues.iter().find(|i| i.code == "fixed-gone").unwrap();
        assert_eq!(fg.key, "mep.chk.fixed-gone");
        assert_eq!(
            (
                fg.fill.get("kind").map(String::as_str),
                fg.fill.get("system").map(String::as_str),
                fg.fill.get("size").map(String::as_str),
                fg.fill.get("end").map(String::as_str),
                fg.fill.get("port").map(String::as_str)
            ),
            (Some("pipe"), Some("cw"), Some("3/4"), Some("start"), Some("in"))
        );
        assert_eq!(fg.ids, vec![part2]);
        // family-gone
        let fgn = rep.issues.iter().find(|i| i.code == "family-gone").unwrap();
        assert_eq!(fgn.fill.get("family").map(String::as_str), Some("nope"));
        assert_eq!(fgn.ids, vec![part3]);
        // family-size
        let fs = rep.issues.iter().find(|i| i.code == "family-size").unwrap();
        assert_eq!(
            (fs.fill.get("name").map(String::as_str), fs.fill.get("have").map(String::as_str), fs.fill.get("want").map(String::as_str)),
            (Some("My Valve"), Some("2"), Some("1-1/2\""))
        );
        // spec-fitting: the tee on the host run, with its size text
        let host_run = find(&mut w, &host.guid);
        let sf_issues: Vec<_> = rep.issues.iter().filter(|i| i.code == "spec-fitting").collect();
        assert_eq!(sf_issues.len(), 1, "{:?}", rep.issues.iter().map(|i| i.code).collect::<Vec<_>>());
        let sf = sf_issues[0];
        assert_eq!((sf.fill.get("name").map(String::as_str), sf.fill.get("what").map(String::as_str)), (Some("Site tube A"), Some("tee")));
        assert_eq!(sf.fill.get("size").map(String::as_str), Some("1\"")); // same main and branch size: the tee's size text
        assert!(host_run.parts.contains(&sf.ids[0]));
        // the run left open by a move says why in its key; run5 has one open end and no no-source
        let r1_opens: Vec<_> = rep
            .issues
            .iter()
            .filter(|i| i.code == "open-end" && i.fill.get("guid").map(String::as_str) == Some(p1.guid.as_str()))
            .collect();
        assert_eq!(r1_opens.len(), 2);
        assert!(r1_opens.iter().all(|i| i.key == "mep.chk.open-end.no-route"));
        let r5_opens =
            rep.issues.iter().filter(|i| i.code == "open-end" && i.fill.get("guid").map(String::as_str) == Some(p5.guid.as_str())).count();
        assert_eq!(r5_opens, 1);
        assert!(rep.issues.iter().all(|i| !(i.code == "no-source" && i.fill.get("guid").map(String::as_str) == Some(p5.guid.as_str()))));
        let ns =
            rep.issues.iter().find(|i| i.code == "no-source" && i.fill.get("guid").map(String::as_str) == Some(p1.guid.as_str())).unwrap();
        assert_eq!((ns.level, ns.ids.len(), ns.at), ("warn", 1, Some([0.0, 5000.0, 0.0])));
    }
    #[test]
    fn check_connections_reports_flex_long_and_loose_as_the_js() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
        // a flexible round duct 3 m long; the model's limit is the 1500 mm default for a mm file
        let pr = place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "duct", "system": "supply", "shape": "round", "w": 250, "h": 250, "flex": true,
                "points": [[0, -12000, 0], [3000, -12000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            None,
            None,
        )
        .unwrap();
        let r = read_runs(&mut w).unwrap().into_iter().find(|r| r.guid == pr.guid).unwrap();
        assert!(r.flex && r.kind == "duct");
        // a loose elbow standing alone (no ports, nothing near it)
        let fr = w.axis_frame([20000.0, 20000.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap();
        let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(lp), JV::H(fr)]).unwrap();
        let g = w.guid();
        let oh = w.owner_history();
        let n = w.l("Fitting");
        let ot = w.l("Elbow");
        let fit = w.make("IFCPIPEFITTING", vec![g, oh, n, JV::Null, ot, JV::H(plp), JV::Null, JV::Null, JV::e("BEND")]).unwrap();
        w.contain(fit, storey).unwrap();
        let rep = check_connections(&mut w, None, None).unwrap();
        assert_eq!(rep.errors, 0, "{:?}", rep.issues.iter().map(|i| (i.code, i.level)).collect::<Vec<_>>());
        // flex-long: the length and the limit in mm
        let fl = rep.issues.iter().find(|i| i.code == "flex-long").unwrap();
        assert_eq!(
            (fl.level, fl.fill.get("len").map(String::as_str), fl.fill.get("max").map(String::as_str)),
            ("warn", Some("3000"), Some("1500"))
        );
        assert_eq!(fl.ids, r.parts);
        assert_eq!((fl.at, fl.storey), (Some([0.0, -12000.0, 0.0]), Some(storey)));
        // loose: one line for the fittings left behind, its kinds counted and named
        let lo = rep.issues.iter().find(|i| i.code == "loose").unwrap();
        assert_eq!(
            (lo.level, lo.fill.get("n").map(String::as_str), lo.fill.get("kinds").map(String::as_str)),
            ("warn", Some("1"), Some("bend ×1"))
        );
        assert_eq!(lo.ids, vec![fit]);
        assert_eq!(lo.storey, Some(storey));
        let m = w.api.world(plp).unwrap();
        let k = w.unit_mm;
        assert_eq!(lo.at, Some([m[12] * k, m[13] * k, m[14] * k]));
    }
    #[test]
    fn ufh_loose_loop_check_as_the_js() {
        use crate::wapi::JV;
        use crate::draw::editor::Editor;
        use crate::draw::place::Placer;
        use crate::mep_equipment::{PORT_PSET, PortWrite, ports_of_element, write_ports};
        use crate::wapi::Api;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let storey = ed.api.ids("IFCBUILDINGSTOREY", false)[0];
        let storey_guid = ed.api.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        // a manifold with its four outlet pairs
        let mf = {
            let mut pl = Placer::new(&mut ed.api).unwrap();
            pl.place_equipment_item(&serde_json::json!({
                "kind": "manifold", "storey": storey_guid, "x": 1000, "y": 2000, "z": 0, "rot": 0, "tag": "MF-1",
                "values": {"outlets": "4", "pitch": 50, "main": "1", "size": "1/2", "system": "hhw"}
            }))
            .unwrap()
        };
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mf_guid = w.line(mf.id).unwrap().unwrap().a("GlobalId").val().string();
        // the manifold's flow-1 and return-1 ports
        let mut man_ports: Vec<(u64, String)> = Vec::new();
        for pid in ports_of_element(&mut w, mf.id).unwrap() {
            let pn = w.read_pset(pid, PORT_PSET).unwrap().and_then(|ps| ps.get("PortName").map(|p| p.string())).unwrap_or_default();
            man_ports.push((pid as u64, pn));
        }
        let port_of = |name: &str| man_ports.iter().find(|(_, n)| n == name).map(|(id, _)| *id).unwrap_or_else(|| panic!("no port {name}"));
        let mf_flow1 = port_of("flow-1");
        let mf_ret1 = port_of("return-1");
        // a loop on outlet 1 with its two ports
        let st_lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href();
        let lp = w.place_at(st_lp, 1000.0, 2000.0, 0.0, 0.0).unwrap();
        let g = w.guid();
        let oh = w.owner_history();
        let nm = w.l("UFH loop");
        let loop_id = w
            .make("IFCPIPESEGMENT", vec![g, oh, nm, JV::Null, JV::Null, JV::H(lp), JV::Null, JV::Null, JV::e("FLEXIBLESEGMENT")])
            .unwrap();
        let rows: Vec<(String, String, P)> = vec![
            ("PointsMm".into(), "IFCTEXT".into(), P::s("[[1000,2000,40],[2000,2000,40]]")),
            ("Manifold".into(), "IFCLABEL".into(), P::s(&mf_guid)),
            ("Outlet".into(), "IFCINTEGER".into(), P::Num(1.0)),
            ("Number".into(), "IFCINTEGER".into(), P::Num(1.0)),
            ("Room".into(), "IFCLABEL".into(), P::s("r1")),
            ("RoomName".into(), "IFCLABEL".into(), P::s("Kitchen")),
        ];
        w.upsert_pset(loop_id, "CadCraft_UfhLoop", &rows).unwrap();
        let od = crate::mep_equipment::nps_od("1/2").unwrap();
        let port_w = |name: &str, dir: &str| PortWrite {
            name: name.into(),
            kind: Some("pipe".into()),
            system: "hhw".into(),
            direction: dir.into(),
            shape: "round".into(),
            size: od,
            h: None,
            nominal: Some("1/2".into()),
            at: Some([1000.0, 2000.0, 40.0]),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            axis: Some([1.0, 0.0, 0.0]),
            label: None,
        };
        let made = write_ports(&mut w, loop_id, &[port_w("flow", "in"), port_w("return", "out")], "Port").unwrap();
        w.contain(loop_id, storey).unwrap();
        let lp_flow = made[0].0 as u64;
        let lp_ret = made[1].0 as u64;
        // nothing connected yet: the loop is loose on both ends
        let rep = check_connections(&mut w, None, None).unwrap();
        let ul: Vec<_> = rep.issues.iter().filter(|i| i.code == "ufh-loose").collect();
        assert_eq!(ul.len(), 1, "{:?}", rep.issues.iter().map(|i| i.code.clone()).collect::<Vec<_>>());
        assert_eq!(ul[0].level, "warn");
        assert_eq!(ul[0].fill.get("n").map(String::as_str), Some("1"));
        assert_eq!(ul[0].fill.get("room").map(String::as_str), Some("Kitchen"));
        assert_eq!(ul[0].ids, vec![loop_id]);
        assert_eq!(ul[0].at, Some([1000.0, 2000.0, 40.0]));
        assert_eq!(ul[0].storey, Some(storey));
        // one end on the manifold's flow-1: still loose
        let g = w.guid();
        let oh = w.owner_history();
        w.make("IFCRELCONNECTSPORTS", vec![g, oh, JV::Null, JV::Null, JV::H(lp_flow as f64), JV::H(mf_flow1 as f64), JV::Null]).unwrap();
        let rep = check_connections(&mut w, None, None).unwrap();
        assert_eq!(rep.issues.iter().filter(|i| i.code == "ufh-loose").count(), 1);
        // both ends on flow-1 and return-1: no ufh-loose
        let g = w.guid();
        let oh = w.owner_history();
        w.make("IFCRELCONNECTSPORTS", vec![g, oh, JV::Null, JV::Null, JV::H(lp_ret as f64), JV::H(mf_ret1 as f64), JV::Null]).unwrap();
        let rep = check_connections(&mut w, None, None).unwrap();
        assert_eq!(
            rep.issues.iter().filter(|i| i.code == "ufh-loose").count(),
            0,
            "{:?}",
            rep.issues.iter().map(|i| (i.code.clone(), i.fill.clone())).collect::<Vec<_>>()
        );
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
