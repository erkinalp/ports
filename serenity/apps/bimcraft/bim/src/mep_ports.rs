//! mep/ports.js + the port-level part of mep/connections.js — every distribution port in the open model read once (owner,
//! run/equipment role, storey placement, flow/kind/system, section size, nominal, connected port, fitting) and the
//! connected element pairs; plus the port-join checks (open ports/ends, kind, system, size mismatch). The run/network,
//! spec/family, flex and loose-fittings sides of checkConnections wait on the run half.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::{BTreeSet, HashMap};

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::W;
use crate::js::round;
use crate::mep_equipment::{PORT_PSET, ReadEquipment};
use crate::mep_pipes::{MepSize, pipe_size};
use crate::pipe_specs::SpecRegistry;
use crate::wapi::P;

pub const RUN_PSET: &str = "CadCraft_MepRun";
type PsetMap = HashMap<String, P>;
type PsetText = (Option<String>, Option<String>, Option<String>);
type AtOut = (Option<[f64; 3]>, Option<[f64; 3]>);
const FITTING_PSET: &str = "CadCraft_MepFitting";

fn enum_of(line: &crate::wapi::Line, name: &str) -> Option<String> {
    let v = line.a(name);
    if v.truthy() {
        let s = v.val().string();
        if s.is_empty() { None } else { Some(s) }
    } else {
        None
    }
}
fn pstr(ps: &HashMap<String, P>, key: &str) -> String {
    ps.get(key).filter(|p| p.truthy()).map(|p| p.string()).unwrap_or_default()
}
fn pnum(ps: &HashMap<String, P>, key: &str) -> f64 {
    ps.get(key).map(|p| p.number()).filter(|v| v.is_finite()).unwrap_or(0.0)
}
fn opt_str(s: String) -> Option<String> {
    if s.is_empty() { None } else { Some(s) }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub id: Id,
    pub guid: String,
    pub name: String,
    pub owner: Option<Id>,
    pub owner_guid: Option<String>,
    pub owner_class: Option<String>,
    /// "run" | "equipment" | "other"
    pub role: String,
    pub run: Option<String>,
    pub storey: Option<Id>,
    pub at: Option<[f64; 3]>,
    pub out: Option<[f64; 3]>,
    pub flow: String,
    pub kind: Option<String>,
    pub system: Option<String>,
    pub system_type: Option<String>,
    pub shape: Option<String>,
    pub size: Option<f64>,
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub nominal: Option<String>,
    pub connected_to: Option<Id>,
    pub fitting: Option<String>,
    pub port_name: Option<String>,
}

/// The section a run is drawn with (mm) as `sectionOf(r)` gives it, or None when the size is not made.
#[derive(Debug, Clone, PartialEq)]
pub struct RunSection {
    pub kind: &'static str,
    pub round: bool,
    pub shape: &'static str,
    pub od: Option<f64>,
    pub wall: Option<f64>,
    pub id: Option<f64>,
    pub nps: Option<f64>,
    pub w: f64,
    pub h: f64,
    pub bend_r: Option<f64>,
    pub label: String,
}

/// `sectionOf` for a pipe or a duct (the run reader's shape).
pub fn section_of(
    kind: &str,
    mat: &str,
    cls: &str,
    size: &str,
    shape: &str,
    w: f64,
    h: f64,
    reg: Option<&SpecRegistry>,
) -> Option<RunSection> {
    if kind == "pipe" {
        let p: MepSize = pipe_size(mat, cls, size, reg)?;
        let od_mm = p.od * 25.4;
        let bend = crate::mep_pipes::bend_radius(&p, reg) * 25.4;
        let label = if p.label.is_empty() { format!("{size}\"") } else { p.label.clone() };
        return Some(RunSection {
            kind: "pipe",
            round: true,
            shape: "round",
            od: Some(od_mm),
            wall: Some(p.wall * 25.4),
            id: Some(p.id * 25.4),
            nps: Some(p.nps),
            w: od_mm,
            h: od_mm,
            bend_r: Some(bend),
            label,
        });
    }
    let ww = w;
    let hh = if shape == "round" { w } else { h };
    let min_dim = 50.0;
    if !(ww >= min_dim) || !(hh >= min_dim) || !["round", "rect", "oval"].contains(&shape) {
        return None;
    }
    if shape == "oval" && !(ww > hh) {
        return None;
    }
    let label = if shape == "round" { format!("Ø{}", round(w)) } else { format!("{}×{}", round(ww), round(hh)) };
    Some(RunSection {
        kind: "duct",
        round: shape == "round",
        shape: Box::leak(shape.to_string().into_boxed_str()),
        od: if shape == "round" { Some(w) } else { None },
        wall: None,
        id: None,
        nps: None,
        w: ww,
        h: hh,
        bend_r: None,
        label,
    })
}

fn place_of(w: &mut W, line: &crate::wapi::Line, storey_lp: Option<Id>) -> R<AtOut> {
    let Some(lp) = line.a("ObjectPlacement").href() else { return Ok((None, None)) };
    let m = if let Some(st) = storey_lp {
        w.rel_matrix(st, lp)?
    } else {
        let mut m = w.api.world(lp)?;
        m[12] *= w.unit_mm;
        m[13] *= w.unit_mm;
        m[14] *= w.unit_mm;
        m
    };
    let r3 = |x: f64| round(x * 1000.0) / 1000.0;
    let l = m[8].hypot(m[9]).hypot(m[10]);
    let l = if l == 0.0 { 1.0 } else { l };
    let r9 = |x: f64| round(x * 1e9) / 1e9;
    Ok((Some([r3(m[12]), r3(m[13]), r3(m[14])]), Some([r9(m[8] / l), r9(m[9] / l), r9(m[10] / l)])))
}

/// `readPorts(w)`: every IfcDistributionPort with its owner, role, run, storey, placement, flow/kind/system, section size,
/// nominal, connected port and fitting; fittings' ports joined to another run take that run's size/system.
pub fn read_ports(w: &mut W, reg: Option<&SpecRegistry>) -> R<Vec<Port>> {
    let port_ids = w.api.ids("IFCDISTRIBUTIONPORT", false);
    if port_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut owner: HashMap<u64, Id> = HashMap::new();
    for rid in w.api.ids("IFCRELNESTS", false) {
        if let Some(r) = w.line(rid)?
            && let Some(rel) = r.a("RelatingObject").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                owner.insert(h as u64, rel);
            }
        }
    }
    for rid in w.api.ids("IFCRELCONNECTSPORTTOELEMENT", false) {
        if let Some(r) = w.line(rid)?
            && let (Some(a), Some(b)) = (r.a("RelatingPort").href(), r.a("RelatedElement").href())
        {
            owner.insert(a as u64, b);
        }
    }
    let mut conn: HashMap<u64, Id> = HashMap::new();
    for rid in w.api.ids("IFCRELCONNECTSPORTS", false) {
        if let Some(r) = w.line(rid)?
            && let (Some(a), Some(b)) = (r.a("RelatingPort").href(), r.a("RelatedPort").href())
        {
            conn.insert(a as u64, b);
            conn.insert(b as u64, a);
        }
    }
    let mut run_of: HashMap<u64, Id> = HashMap::new();
    for rid in w.api.ids("IFCRELAGGREGATES", false) {
        if let Some(r) = w.line(rid)?
            && let Some(a) = r.a("RelatingObject").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                run_of.insert(h as u64, a);
            }
        }
    }
    let so = w.storey_of()?;
    let mut run_def: HashMap<u64, Option<PsetMap>> = HashMap::new();
    let mut def_of = |w: &mut W, aid: Id| -> R<Option<PsetMap>> {
        if let Some(d) = run_def.get(&(aid as u64)) {
            return Ok(d.clone());
        }
        let d = w.read_pset(aid, RUN_PSET)?;
        run_def.insert(aid as u64, d.clone());
        Ok(d)
    };
    let mut storey_lp: HashMap<u64, Option<Id>> = HashMap::new();
    let mut lp_of = |w: &mut W, st: Id| -> R<Option<Id>> {
        if let Some(v) = storey_lp.get(&(st as u64)) {
            return Ok(*v);
        }
        let v = w.line(st)?.and_then(|l| l.a("ObjectPlacement").href());
        storey_lp.insert(st as u64, v);
        Ok(v)
    };
    let mut out: Vec<Port> = Vec::new();
    for id in port_ids {
        let Some(p) = w.line(id)? else { continue };
        let el = owner.get(&(id as u64)).copied();
        let el_line = match el {
            Some(e) => w.line(e)?,
            None => None,
        };
        let run_id = match el {
            Some(e) if run_of.contains_key(&(e as u64)) => {
                let a = run_of[&(e as u64)];
                if def_of(w, a)?.is_some() { Some(a) } else { None }
            }
            _ => None,
        };
        let storey = el
            .and_then(|e| so.get(&cc_io_ifc::model::id_key(e)).copied())
            .or_else(|| run_id.and_then(|r| so.get(&cc_io_ifc::model::id_key(r)).copied()));
        let st_lp = match storey {
            Some(st) => lp_of(w, st)?,
            None => None,
        };
        let (at, outv) = place_of(w, &p, st_lp)?;
        let flow = enum_of(&p, "FlowDirection").unwrap_or_else(|| "NOTDEFINED".into());
        let system_type = enum_of(&p, "SystemType");
        let owner_guid = el_line.as_ref().and_then(|l| if l.a("GlobalId").truthy() { Some(l.a("GlobalId").val().string()) } else { None });
        let owner_class = el_line.as_ref().map(|l| l.class.to_uppercase());
        let mut port = Port {
            id,
            guid: if p.a("GlobalId").truthy() { p.a("GlobalId").val().string() } else { String::new() },
            name: if p.a("Name").truthy() { p.a("Name").val().string() } else { String::new() },
            owner: el,
            owner_guid,
            owner_class,
            role: "other".into(),
            run: None,
            storey,
            at,
            out: outv,
            flow,
            kind: None,
            system: None,
            system_type,
            shape: None,
            size: None,
            w: None,
            h: None,
            nominal: None,
            connected_to: conn.get(&(id as u64)).copied(),
            fitting: None,
            port_name: None,
        };
        let typ = enum_of(&p, "PredefinedType");
        if typ.as_deref() == Some("PIPE") {
            port.kind = Some("pipe".into());
        } else if typ.as_deref() == Some("DUCT") {
            port.kind = Some("duct".into());
        }
        let own = w.read_pset(id, PORT_PSET)?;
        if let Some(rid) = run_id {
            let d = def_of(w, rid)?.unwrap_or_default();
            port.role = "run".into();
            port.run = w.line(rid)?.and_then(|l| if l.a("GlobalId").truthy() { Some(l.a("GlobalId").val().string()) } else { None });
            let kind = if pstr(&d, "Kind") == "duct" { "duct" } else { "pipe" };
            port.kind = Some(kind.into());
            port.system = opt_str(pstr(&d, "System"));
            let sec = section_of(
                kind,
                &pstr(&d, "Material"),
                &pstr(&d, "Class"),
                &pstr(&d, "Size"),
                &pstr(&d, "Shape"),
                pnum(&d, "Width") * w.unit_mm,
                pnum(&d, "Height") * w.unit_mm,
                reg,
            );
            if let Some(sec) = sec {
                port.shape = Some(sec.shape.to_string());
                port.w = Some(sec.w);
                port.h = Some(sec.h);
                port.size = Some(sec.w);
                if kind == "pipe" {
                    port.nominal = opt_str(pstr(&d, "Size"));
                }
            }
            if let Some(fit) = w.read_pset(el.unwrap_or(0.0), FITTING_PSET)? {
                port.fitting = Some(pstr(&fit, "Kind"));
            }
        } else if let Some(own) = own {
            port.role = "equipment".into();
            if pstr(&own, "Kind") == "duct" {
                port.kind = Some("duct".into());
            } else if pstr(&own, "Kind") == "pipe" {
                port.kind = Some("pipe".into());
            }
            port.system = opt_str(pstr(&own, "System"));
            let shape = match pstr(&own, "Shape").as_str() {
                "rect" => "rect",
                "oval" => "oval",
                _ => "round",
            };
            port.shape = Some(shape.into());
            let ww = pnum(&own, "Width") * w.unit_mm;
            port.w = if ww != 0.0 { Some(ww) } else { None };
            port.h = if shape == "round" {
                port.w
            } else {
                let hh = pnum(&own, "Height") * w.unit_mm;
                if hh != 0.0 { Some(hh) } else { None }
            };
            port.size = port.w;
            port.nominal = opt_str(pstr(&own, "NominalSize"));
            port.port_name = opt_str(pstr(&own, "PortName"));
        }
        if port.system.is_none()
            && let Some(st) = &port.system_type
        {
            let pipe = [
                ("DOMESTICCOLDWATER", "cw"),
                ("DOMESTICHOTWATER", "hw"),
                ("SEWAGE", "san"),
                ("VENT", "vent"),
                ("STORMWATER", "storm"),
                ("CHILLEDWATER", "chw"),
                ("HEATING", "hhw"),
                ("CONDENSERWATER", "cdw"),
                ("GAS", "gas"),
                ("FIREPROTECTION", "fire"),
            ];
            let duct = [("AIRCONDITIONING", "supply"), ("VENTILATION", "return"), ("EXHAUST", "exhaust")];
            let table = if port.kind.as_deref() == Some("duct") { &duct[..] } else { &pipe[..] };
            if let Some((_, key)) = table.iter().find(|(k, _)| k == st) {
                port.system = Some((*key).to_string());
            }
        }
        out.push(port);
    }
    // fittings' ports joined to a part of another run take that run's size and system (snapshot before any change)
    let keys = ["shape", "size", "w", "h", "nominal", "system"];
    let _ = keys;
    let meta: HashMap<u64, (String, Option<String>, Option<String>)> =
        out.iter().map(|p| (p.id as u64, (p.role.clone(), p.fitting.clone(), p.run.clone()))).collect();
    let numeric = |p: &Port, k: &str| -> Option<f64> {
        match k {
            "size" => p.size,
            "w" => p.w,
            "h" => p.h,
            _ => None,
        }
    };
    let snap_num: HashMap<u64, [Option<f64>; 3]> = out.iter().map(|p| (p.id as u64, [p.size, p.w, p.h])).collect();
    let snap_txt: HashMap<u64, PsetText> =
        out.iter().map(|p| (p.id as u64, (p.shape.clone(), p.nominal.clone(), p.system.clone()))).collect();
    for p in &mut out {
        let Some(fit) = p.fitting.clone() else { continue };
        let Some(qid) = p.connected_to else { continue };
        let _ = &fit;
        let Some((q_role, q_fitting, q_run)) = meta.get(&(qid as u64)) else { continue };
        let q_fit_bend = q_fitting.as_deref() == Some("bend");
        let p_fit_bend = p.fitting.as_deref() == Some("bend");
        if q_role == "run" && (q_fitting.is_none() || q_fit_bend) && *q_run != p.run && !(q_fit_bend && p_fit_bend) {
            let (sh, nom, sys) = snap_txt[&(qid as u64)].clone();
            let nums = snap_num[&(qid as u64)];
            p.shape = sh;
            p.nominal = nom;
            p.system = sys;
            p.size = nums[0];
            p.w = nums[1];
            p.h = nums[2];
        }
        let _ = numeric;
    }
    Ok(out)
}

/// `portSets(w)`: the same list keyed by port id.
pub fn port_sets(w: &mut W, reg: Option<&SpecRegistry>) -> R<HashMap<u64, Port>> {
    Ok(read_ports(w, reg)?.into_iter().map(|p| (p.id as u64, p)).collect())
}

/// `connectedPairs(w)`: element id → set of element ids whose ports are joined (IfcRelConnectsPorts), each pair both ways.
/// Reads the relations only (ports owned by IFCRELNESTS/IFCRECONNECTSPORTTOELEMENT; elements in the same relation ignored).
pub fn connected_pairs(w: &mut W) -> R<HashMap<u64, BTreeSet<u64>>> {
    let mut port_owner: HashMap<u64, Id> = HashMap::new();
    for rid in w.api.ids("IFCRELNESTS", false) {
        if let Some(r) = w.line(rid)?
            && let Some(o) = r.a("RelatingObject").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                port_owner.insert(h as u64, o);
            }
        }
    }
    for rid in w.api.ids("IFCRELCONNECTSPORTTOELEMENT", false) {
        if let Some(r) = w.line(rid)?
            && let (Some(a), Some(b)) = (r.a("RelatingPort").href(), r.a("RelatedElement").href())
        {
            port_owner.insert(a as u64, b);
        }
    }
    let mut out: HashMap<u64, BTreeSet<u64>> = HashMap::new();
    for rid in w.api.ids("IFCRELCONNECTSPORTS", false) {
        if let Some(r) = w.line(rid)?
            && let (Some(a), Some(b)) = (r.a("RelatingPort").href(), r.a("RelatedPort").href())
            && let (Some(oa), Some(ob)) = (port_owner.get(&(a as u64)).copied(), port_owner.get(&(b as u64)).copied())
            && oa != ob
        {
            out.entry(oa as u64).or_default().insert(ob as u64);
            out.entry(ob as u64).or_default().insert(oa as u64);
        }
    }
    Ok(out)
}

/// `sizeMismatch(p, q)`: the two joined ports' labels (mm or nominal) when their sizes differ, else None.
pub fn size_mismatch(p: &Port, q: &Port) -> Option<(String, String)> {
    if p.kind.as_deref() == Some("pipe") || q.kind.as_deref() == Some("pipe") {
        if let (Some(a), Some(b)) = (&p.nominal, &q.nominal) {
            return if a == b { None } else { Some((format!("{a}\""), format!("{b}\""))) };
        }
        if let (Some(a), Some(b)) = (p.size, q.size)
            && a > 0.0
            && b > 0.0
            && (a - b).abs() > 1.0
        {
            return Some((mm_label(p), mm_label(q)));
        }
        return None;
    }
    if !(p.w.unwrap_or(0.0) > 0.0) || !(q.w.unwrap_or(0.0) > 0.0) {
        return None;
    }
    let ps = p.shape.clone().unwrap_or_else(|| "rect".into());
    let qs = q.shape.clone().unwrap_or_else(|| "rect".into());
    let pw = p.w.unwrap_or(0.0);
    let qw = q.w.unwrap_or(0.0);
    let ph = p.h.unwrap_or(pw);
    let qh = q.h.unwrap_or(qw);
    if ps == qs && (pw - qw).abs() <= 1.0 && (ph - qh).abs() <= 1.0 { None } else { Some((mm_label(p), mm_label(q))) }
}

fn mm_label(p: &Port) -> String {
    if p.shape.as_deref() == Some("round") || p.kind.as_deref() == Some("pipe") {
        format!("Ø{}", round(p.size.or(p.w).unwrap_or(0.0)))
    } else {
        format!("{}×{}", round(p.w.unwrap_or(0.0)), round(p.h.or(p.w).unwrap_or(0.0)))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckIssue {
    pub code: &'static str,
    pub level: &'static str,
    pub key: String,
    pub fill: HashMap<String, String>,
    pub ids: Vec<Id>,
    pub at: Option<[f64; 3]>,
    pub storey: Option<Id>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortCheck {
    pub issues: Vec<CheckIssue>,
    pub errors: usize,
    pub warns: usize,
    pub ports: usize,
    pub connections: usize,
}

/// The port-level part of `checkConnections`: open equipment ports (warn), open run ends (warn), joined ports of different
/// kinds (error), systems (error) or sizes (error). Runs' sources, fixed ends, specs/families, loops/flex/loose fittings
/// wait on the run half.
pub fn check_connections_ports(ports: &[Port], equipment: &[ReadEquipment]) -> PortCheck {
    let by_id: HashMap<u64, &Port> = ports.iter().map(|p| (p.id as u64, p)).collect();
    let eq_by_id: HashMap<u64, &ReadEquipment> = equipment.iter().map(|e| (e.id as u64, e)).collect();
    let mut issues: Vec<CheckIssue> = Vec::new();
    let mut push =
        |code: &'static str, level: &'static str, fill: HashMap<String, String>, ids: Vec<Id>, at: Option<[f64; 3]>, storey: Option<Id>| {
            issues.push(CheckIssue { code, level, key: format!("mep.chk.{code}"), fill, ids, at, storey });
        };
    let mut connections = 0usize;
    for p in ports {
        if p.connected_to.is_none() {
            if p.role == "equipment"
                && let Some(owner) = p.owner
                && let Some(e) = eq_by_id.get(&(owner as u64))
            {
                let mut fill = HashMap::new();
                fill.insert("kind".into(), e.kind.clone());
                fill.insert("tag".into(), e.tag.clone());
                fill.insert(
                    "port".into(),
                    p.port_name.clone().or_else(|| if p.name.is_empty() { None } else { Some(p.name.clone()) }).unwrap_or_default(),
                );
                push("open-port", "warn", fill, vec![owner], p.at, p.storey);
            } else if p.role == "run"
                && let Some(owner) = p.owner
            {
                let mut fill = HashMap::new();
                fill.insert("kind".into(), p.kind.clone().unwrap_or_default());
                fill.insert("system".into(), p.system.clone().unwrap_or_default());
                fill.insert("size".into(), p.nominal.clone().unwrap_or_default());
                fill.insert("guid".into(), p.run.clone().unwrap_or_default());
                push("open-end", "warn", fill, vec![owner], p.at, p.storey);
            }
            continue;
        }
        let Some(q) = p.connected_to.and_then(|c| by_id.get(&(c as u64)).copied()) else { continue };
        if q.id < p.id {
            continue;
        }
        connections += 1;
        let ids: Vec<Id> = [p.owner, q.owner].into_iter().flatten().collect();
        if let (Some(a), Some(b)) = (&p.kind, &q.kind)
            && a != b
        {
            let mut fill = HashMap::new();
            fill.insert("a".into(), a.clone());
            fill.insert("b".into(), b.clone());
            push("kind", "error", fill, ids, p.at, p.storey);
            continue;
        }
        if let (Some(a), Some(b)) = (&p.system, &q.system)
            && a != b
        {
            let mut fill = HashMap::new();
            fill.insert("a".into(), a.clone());
            fill.insert("b".into(), b.clone());
            fill.insert("kind".into(), p.kind.clone().or_else(|| q.kind.clone()).unwrap_or_default());
            push("system", "error", fill, ids.clone(), p.at, p.storey);
        }
        if let Some((a, b)) = size_mismatch(p, q) {
            let mut fill = HashMap::new();
            fill.insert("a".into(), a);
            fill.insert("b".into(), b);
            push("size", "error", fill, ids, p.at, p.storey);
        }
    }
    let errors = issues.iter().filter(|i| i.level == "error").count();
    let warns = issues.iter().filter(|i| i.level == "warn").count();
    PortCheck { issues, errors, warns, ports: ports.len(), connections }
}

/// A light equipment map from `ReadEquipment` (the `equipmentValues` check already done when read).
pub fn equipment_lookup(eqs: &[ReadEquipment]) -> HashMap<u64, ReadEquipment> {
    eqs.iter().map(|e| (e.id as u64, e.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::mep_equipment::{PortWrite, write_ports};
    use crate::wapi::{Api, JV};
    use std::sync::Arc;

    fn port(id: f64, kind: &str, system: &str, nominal: Option<&str>, size: f64, w: f64, h: f64) -> Port {
        Port {
            id,
            guid: String::new(),
            name: String::new(),
            owner: Some(id),
            owner_guid: None,
            owner_class: None,
            role: "equipment".into(),
            run: None,
            storey: Some(1.0),
            at: Some([0.0, 0.0, 0.0]),
            out: Some([1.0, 0.0, 0.0]),
            flow: "NOTDEFINED".into(),
            kind: Some(kind.into()),
            system: Some(system.into()),
            system_type: None,
            shape: Some(if kind == "pipe" { "round".into() } else { "rect".into() }),
            size: Some(size),
            w: Some(w),
            h: Some(h),
            nominal: nominal.map(str::to_string),
            connected_to: None,
            fitting: None,
            port_name: None,
        }
    }

    #[test]
    fn ports_read_connected_pairs_and_checks() {
        let a = port(10.0, "pipe", "chw", Some("2"), 60.3, 60.3, 60.3);
        let b = port(11.0, "pipe", "chw", Some("2-1/2"), 73.0, 73.0, 73.0);
        assert_eq!(size_mismatch(&a, &b), Some(("2\"".into(), "2-1/2\"".into())));
        let c = port(12.0, "duct", "supply", None, 400.0, 400.0, 300.0);
        let d = port(13.0, "duct", "supply", None, 500.0, 500.0, 300.0);
        assert_eq!(size_mismatch(&c, &d), Some(("400×300".into(), "500×300".into())));
        let e = port(14.0, "duct", "exhaust", None, 400.0, 400.0, 400.0);
        assert!(size_mismatch(&c, &e).is_some());
        let same = port(15.0, "pipe", "chw", Some("2"), 60.3, 60.3, 60.3);
        assert_eq!(size_mismatch(&a, &same), None);

        let mut p = port(20.0, "pipe", "chw", Some("2"), 60.3, 60.3, 60.3);
        p.connected_to = Some(21.0);
        let mut q = port(21.0, "pipe", "hw", Some("2"), 60.3, 60.3, 60.3);
        q.owner = Some(99.0);
        q.connected_to = Some(20.0);
        let mut r = port(22.0, "pipe", "chw", Some("2"), 60.3, 60.3, 60.3);
        r.owner = Some(7.0);
        r.port_name = Some("out".into());
        let eq = ReadEquipment {
            id: 7.0,
            guid: "g".into(),
            storey: Some(1.0),
            kind: "pump".into(),
            values: std::collections::BTreeMap::new(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            rot: 0.0,
            tag: "P1".into(),
        };
        let chk = check_connections_ports(&[p.clone(), q.clone(), r], &[eq]);
        assert_eq!((chk.errors, chk.warns, chk.connections, chk.ports), (1, 1, 1, 3));
        assert!(chk.issues.iter().any(|i| i.code == "system"));
        assert!(chk.issues.iter().any(|i| i.code == "open-port" && i.level == "warn"));
        let mut p2 = port(30.0, "pipe", "chw", Some("2"), 60.3, 60.3, 60.3);
        p2.connected_to = Some(31.0);
        let mut q2 = port(31.0, "duct", "supply", None, 400.0, 400.0, 300.0);
        q2.owner = Some(98.0);
        q2.connected_to = Some(30.0);
        let chk = check_connections_ports(&[p2, q2], &[]);
        assert!(chk.issues.iter().any(|i| i.code == "kind" && i.level == "error"));

        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            assert!(read_ports(&mut w, None).unwrap().is_empty());
            assert!(connected_pairs(&mut w).unwrap().is_empty());
            let wall = w.api.ids("IFCWALL", false)[0];
            let writes = vec![
                PortWrite {
                    name: "a".into(),
                    kind: Some("pipe".into()),
                    system: "chw".into(),
                    direction: "out".into(),
                    shape: "round".into(),
                    size: 48.26,
                    h: None,
                    nominal: Some("1-1/2".into()),
                    at: Some([100.0, 200.0, 300.0]),
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    axis: Some([1.0, 0.0, 0.0]),
                    label: None,
                },
                PortWrite {
                    name: "b".into(),
                    kind: Some("pipe".into()),
                    system: "chw".into(),
                    direction: "in".into(),
                    shape: "round".into(),
                    size: 48.26,
                    h: None,
                    nominal: Some("1-1/2".into()),
                    at: Some([500.0, 200.0, 300.0]),
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    axis: Some([-1.0, 0.0, 0.0]),
                    label: None,
                },
            ];
            w.begin();
            let made = write_ports(&mut w, wall, &writes, "Port").unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            w.make("IFCRELCONNECTSPORTS", vec![g, oh, JV::Null, JV::Null, JV::H(made[0].0), JV::H(made[1].0), JV::Null]).unwrap();
            let ps = read_ports(&mut w, None).unwrap();
            assert_eq!(ps.len(), 2);
            let pa = ps.iter().find(|p| p.name == "a").unwrap();
            assert_eq!(pa.owner, Some(wall));
            assert_eq!(pa.role, "equipment");
            assert_eq!(pa.kind.as_deref(), Some("pipe"));
            assert_eq!(pa.system.as_deref(), Some("chw"));
            assert_eq!(pa.nominal.as_deref(), Some("1-1/2"));
            assert_eq!(pa.shape.as_deref(), Some("round"));
            assert!(pa.size.unwrap() > 48.0);
            assert_eq!(pa.flow.as_str(), "SOURCE");
            assert_eq!(pa.connected_to, Some(made[1].0));
            assert!(pa.at.is_some() && pa.out.is_some());
            let pairs = connected_pairs(&mut w).unwrap();
            assert!(!pairs.contains_key(&(wall as u64)), "one owner on both ports is not a pair");
            let chk = check_connections_ports(&ps, &[]);
            assert_eq!(chk.connections, 1);
            assert_eq!(chk.errors, 0);
        }
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
