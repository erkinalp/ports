//! Elbows, tees and reducers an opened model carries that nothing is joined to (`app/mep/loose-fittings.js`).
//!
//! A fitting is loose when (a) none of its ports is connected in the file, and (b) no anchor of another element lies
//! within the fitting's own largest size of any of its ports (a fitting without ports: of its placement point). With no
//! connection at all in the model only (b) decides, so a model exported without port links is not emptied (a is then
//! true for every fitting).
//!
//! Left out: fittings of runs drawn here (they are rebuilt with their run), manifolds, valves, caps and any other class.
//! Not checked: a fitting's real shape (a portless fitting is judged at its placement point, at the default size).

use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::W;
use crate::mep_equipment::read_equipment_ifc;
use crate::mep_model::read_runs;
use crate::mep_ports::read_ports;
use crate::pipe_specs::SpecRegistry;

/// The classes whose fittings are looked at.
pub const LOOSE_CLASSES: [&str; 2] = ["IFCPIPEFITTING", "IFCDUCTFITTING"];
/// The predefined types that are elbows, tees and reducers.
pub const LOOSE_TYPES: [&str; 3] = ["BEND", "JUNCTION", "TRANSITION"];
/// mm: the reach of a fitting whose size the file does not give.
pub const DEFAULT_SIZE: f64 = 100.0;

fn or0(v: f64) -> f64 {
    if v.is_finite() && v != 0.0 { v } else { 0.0 }
}

/// A fitting's port for `find_loose`: where it is, its size and whether it is connected.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoosePort {
    pub at: Option<[f64; 3]>,
    pub size: f64,
    pub connected: bool,
}

/// A fitting for `find_loose`: its id, storey, where it is, its size and its ports (empty: `at` stands for the box).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LooseItem {
    pub id: Id,
    pub storey: Option<Id>,
    pub ports: Vec<LoosePort>,
    pub at: Option<[f64; 3]>,
    pub size: f64,
}

/// An anchor: every port of another element (run ends, equipment ports, other fittings' ports).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LooseAnchor {
    pub owner: Option<Id>,
    pub storey: Option<Id>,
    pub at: Option<[f64; 3]>,
}

/// `findLoose(fittings, anchors)`: the ids of the loose fittings — none of its ports connected and no anchor of another
/// element of the same storey within the fitting's reach (its own largest size of any port, or 100 mm).
pub fn find_loose(fittings: &[LooseItem], anchors: &[LooseAnchor]) -> Vec<Id> {
    let mut out: Vec<Id> = Vec::new();
    for f in fittings {
        if f.ports.iter().any(|p| p.connected) {
            continue;
        }
        let pts: Vec<(Option<[f64; 3]>, f64)> =
            if !f.ports.is_empty() { f.ports.iter().map(|p| (p.at, p.size)).collect() } else { vec![(f.at, f.size)] };
        let mut all: Vec<f64> = vec![or0(f.size)];
        all.extend(pts.iter().map(|(_, s)| or0(*s)));
        let m = all.iter().copied().fold(f64::NAN, |a, b| crate::js::max(a, b));
        let reach = if m.is_finite() && m != 0.0 { m } else { DEFAULT_SIZE };
        let mut touched = false;
        for (pat, _) in &pts {
            let Some(pa) = pat else { continue };
            for a in anchors {
                if a.owner == Some(f.id) || a.at.is_none() || a.storey != f.storey {
                    continue;
                }
                let Some(aa) = a.at else { continue };
                let d = (aa[0] - pa[0]).hypot(aa[1] - pa[1]).hypot(or0(aa[2]) - or0(pa[2]));
                if d <= reach {
                    touched = true;
                    break;
                }
            }
            if touched {
                break;
            }
        }
        if !touched {
            out.push(f.id);
        }
    }
    out
}

/// A loose fitting as `readLoose` lists it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LooseFitting {
    pub id: Id,
    pub guid: String,
    pub cls: &'static str,
    pub kind: String,
    pub storey: Option<Id>,
    pub at: Option<[f64; 3]>,
}

fn origin_of(w: &mut W, l: &crate::wapi::Line) -> Option<[f64; 3]> {
    let lp = l.a("ObjectPlacement").href()?;
    let m = w.api.world(lp).ok()?;
    let k = w.unit_mm;
    Some([m[12] * k, m[13] * k, m[14] * k])
}

/// `readLoose(w)`: the elbows, tees and reducers of the `IfcPipeFitting`/`IfcDuctFitting` classes that are not parts of
/// the model's runs or equipment, are not manifolds, and are joined to nothing — the loose ones, with what `findLoose`
/// says (an item's place is its first port's, or its placement's origin when it has no ports).
pub fn read_loose(w: &mut W, reg: Option<&SpecRegistry>) -> R<Vec<LooseFitting>> {
    let ports = read_ports(w, reg)?;
    let drawn: HashSet<u64> = read_runs(w)?.iter().flat_map(|r| r.parts.iter().map(|i| *i as u64)).collect();
    let eq: HashSet<u64> = read_equipment_ifc(w)?.iter().map(|e| e.id as u64).collect();
    let so = w.storey_of()?;
    let mut by_owner: HashMap<u64, Vec<usize>> = HashMap::new();
    for (i, p) in ports.iter().enumerate() {
        if let Some(o) = p.owner {
            by_owner.entry(o as u64).or_default().push(i);
        }
    }
    let mut items: Vec<(LooseItem, String)> = Vec::new();
    for cls in LOOSE_CLASSES {
        let list = w.ids(cls);
        for id in list {
            if drawn.contains(&(id as u64)) || eq.contains(&(id as u64)) {
                continue;
            }
            let Some(l) = w.line(id)? else { continue };
            let t = l.a("PredefinedType");
            let t = if t.truthy() { t.val().string() } else { String::new() };
            if !LOOSE_TYPES.contains(&t.as_str()) {
                continue;
            }
            let ot = l.a("ObjectType");
            let ots = if ot.truthy() { ot.val().string() } else { String::new() };
            if ots.to_lowercase().contains("manifold") {
                continue;
            }
            let mine = by_owner.get(&(id as u64)).cloned().unwrap_or_default();
            let storey = so.get(&cc_io_ifc::model::id_key(id)).copied().or_else(|| mine.first().and_then(|i| ports[*i].storey));
            let mut at: Option<[f64; 3]> = mine.iter().find_map(|i| ports[*i].at);
            if mine.is_empty() {
                at = origin_of(w, &l);
            }
            let mp: Vec<LoosePort> = mine
                .iter()
                .map(|i| {
                    let p = &ports[*i];
                    LoosePort {
                        at: p.at,
                        size: crate::js::max(or0(p.w.unwrap_or(0.0)), or0(p.h.unwrap_or(0.0))),
                        connected: p.connected_to.is_some(),
                    }
                })
                .collect();
            let guid = if l.a("GlobalId").truthy() { l.a("GlobalId").val().string() } else { String::new() };
            items.push((LooseItem { id, storey, ports: mp, at, size: 0.0 }, format!("{guid}\u{1}{cls}\u{1}{t}")));
        }
    }
    let anchors: Vec<LooseAnchor> =
        ports.iter().filter(|p| p.at.is_some()).map(|p| LooseAnchor { owner: p.owner, storey: p.storey, at: p.at }).collect();
    let pure_items: Vec<LooseItem> = items.iter().map(|(it, _)| it.clone()).collect();
    let bad: HashSet<u64> = find_loose(&pure_items, &anchors).into_iter().map(|id| id as u64).collect();
    let mut out: Vec<LooseFitting> = Vec::new();
    for (it, meta) in &items {
        if !bad.contains(&(it.id as u64)) {
            continue;
        }
        let mut parts = meta.split('\u{1}');
        let guid = parts.next().unwrap_or("").to_string();
        let cls = LOOSE_CLASSES.iter().find(|c| **c == parts.next().unwrap_or("")).copied().unwrap_or(LOOSE_CLASSES[0]);
        let kind = parts.next().unwrap_or("").to_string();
        out.push(LooseFitting { id: it.id, guid, cls, kind, storey: it.storey, at: it.at });
    }
    Ok(out)
}

/// `removeLoose(ids)` (the writer given): the loose fittings among `want` deleted with their ports, in one go; fittings
/// of drawn runs and manifolds are refused silently. Returns the ids deleted.
pub fn remove_loose(w: &mut W, want: &[Id], reg: Option<&SpecRegistry>) -> R<Vec<Id>> {
    let ok: HashSet<u64> = read_loose(w, reg)?.iter().map(|f| f.id as u64).collect();
    let list: Vec<Id> = want.iter().copied().filter(|id| ok.contains(&(*id as u64))).collect();
    let all = read_ports(w, reg)?;
    let mut drop_ids: Vec<Id> = Vec::new();
    for &id in &list {
        drop_ids.push(id);
        for p in &all {
            if p.owner == Some(id) {
                drop_ids.push(p.id);
            }
        }
    }
    let mut seen: HashSet<u64> = HashSet::new();
    drop_ids.retain(|id| seen.insert(*id as u64));
    if !drop_ids.is_empty() {
        w.drop_product(&drop_ids)?;
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::mep_write::{WriteCtx, place_run_in};
    use crate::wapi::JV;
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn find_loose_and_read_loose_as_the_js() {
        // the pure check: connected ports never loose; an anchor of another element of the same storey within the reach
        // (its largest port size, or 100 mm when none) touches a fitting
        let p = |at: [f64; 3], size: f64, connected: bool| LoosePort { at: Some(at), size, connected };
        let f =
            |id: Id, storey: Option<Id>, ports: Vec<LoosePort>, at: Option<[f64; 3]>, size: f64| LooseItem { id, storey, ports, at, size };
        let a = |owner: Option<Id>, storey: Option<Id>, at: [f64; 3]| LooseAnchor { owner, storey, at: Some(at) };
        let fits = vec![
            f(11.0, Some(1.0), vec![p([0.0, 0.0, 0.0], 50.0, false), p([100.0, 0.0, 0.0], 50.0, false)], None, 0.0),
            f(12.0, Some(1.0), vec![p([0.0, 0.0, 0.0], 50.0, true)], None, 0.0),
            f(13.0, Some(1.0), vec![], Some([5000.0, 0.0, 0.0]), 0.0),
            f(14.0, Some(1.0), vec![], Some([9000.0, 0.0, 0.0]), 0.0),
            f(15.0, Some(1.0), vec![p([2000.0, 0.0, 0.0], 40.0, false)], None, 0.0),
            f(16.0, None, vec![p([3000.0, 0.0, 0.0], 40.0, false)], None, 0.0),
        ];
        let anchors = vec![
            a(Some(99.0), Some(1.0), [120.0, 0.0, 0.0]),
            a(Some(98.0), Some(1.0), [5090.0, 0.0, 0.0]),
            a(Some(14.0), Some(1.0), [9000.0, 0.0, 0.0]), // its own id: ignored
            a(Some(97.0), Some(2.0), [2000.0, 0.0, 0.0]), // another storey: ignored
            a(Some(96.0), None, [3000.0, 0.0, 0.0]),      // the same (no) storey
        ];
        assert_eq!(find_loose(&fits, &anchors), vec![14.0, 15.0]);

        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
        // a pipe run with an elbow: its fittings are parts of a drawn run, never loose
        let pr = place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "pipe", "system": "cw", "mat": "copper", "cls": "L", "size": "3/4", "shape": "round",
                "points": [[0, 5000, 0], [2000, 5000, 0], [2000, 7000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            None,
            None,
        )
        .unwrap();
        let runs = read_runs(&mut w).unwrap();
        let drawn_bend = runs.iter().find(|r| r.guid == pr.guid).unwrap().parts.iter().copied().find(|&id| {
            let s = w.line(id).unwrap().unwrap().class.to_uppercase();
            s == "IFCPIPEFITTING"
        });
        assert!(drawn_bend.is_some(), "the run has a bend part");
        // a loose elbow standing alone, a manifold (skipped) and a valve (other class, not looked at)
        let place = |w: &mut W, x: f64, y: f64| -> Id {
            let fr = w.axis_frame([x, y, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap();
            let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(lp), JV::H(fr)]).unwrap();
            plp
        };
        let mk_fitting = |w: &mut W, plp: Id, pre: &str, ot: &str| -> Id {
            let g = w.guid();
            let oh = w.owner_history();
            let n = w.l("Fitting");
            let otl = w.l(ot);
            w.make("IFCPIPEFITTING", vec![g, oh, n, JV::Null, otl, JV::H(plp), JV::Null, JV::Null, JV::e(pre)]).unwrap()
        };
        let plp1 = place(&mut w, 20000.0, 20000.0);
        let loose_id = mk_fitting(&mut w, plp1, "BEND", "Elbow");
        w.contain(loose_id, storey).unwrap(); // a fitting drawn on the storey is contained in it
        let plp2 = place(&mut w, 22000.0, 20000.0);
        let manifold_id = mk_fitting(&mut w, plp2, "JUNCTION", "Manifold");
        let list = read_loose(&mut w, None).unwrap();
        assert_eq!(list.len(), 1, "{list:?}");
        let f = &list[0];
        assert_eq!((f.id, f.cls, f.kind.as_str(), f.storey), (loose_id, "IFCPIPEFITTING", "BEND", Some(storey)));
        let m = w.api.world(plp1).unwrap();
        let k = w.unit_mm;
        assert_eq!(f.at, Some([m[12] * k, m[13] * k, m[14] * k]));
        assert!(!f.guid.is_empty());
        // removing a drawn run's fitting is refused; removing the loose one drops it
        assert!(remove_loose(&mut w, &[drawn_bend.unwrap()], None).unwrap().is_empty());
        assert!(w.line(drawn_bend.unwrap()).unwrap().is_some());
        assert_eq!(remove_loose(&mut w, &[loose_id, manifold_id], None).unwrap(), vec![loose_id]);
        assert!(w.line(loose_id).unwrap().is_none());
        assert!(w.line(manifold_id).unwrap().is_some());
        assert!(read_loose(&mut w, None).unwrap().is_empty());
    }
}
