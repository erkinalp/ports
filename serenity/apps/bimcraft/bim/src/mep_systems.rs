//! mep-model.js — the pure MEP systems half (the JavaScript 0.14.0 `app/mep-model.js`): one IfcDistributionSystem
//! (IFC2X3 IfcSystem) per kind + system key, found through `CadCraft_MepSystem.Key`, made with the system's IFC
//! PredefinedType and serving the building, and elements assigned to it through IfcRelAssignsToGroup (IFC4: one
//! assignment per call; IFC2X3: the system's single assignment, extended). `regenMep` and the run follow stays open.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::BTreeSet;

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::W;
use crate::mep_equipment::{kind_of_system, system_type};
use crate::wapi::{JV, P};

pub const SYS_PSET: &str = "CadCraft_MepSystem";

/// `systemForKey(w, kind, system)`: the distribution system of that kind+key, found by its pset Key or made (and made
/// to serve the building). The name is our key (`pipe:chw`) — the labelled name is the panel's i18n concern.
pub fn system_for(w: &mut W, kind: &str, system: &str) -> R<Id> {
    let key = format!("{kind}:{system}");
    let cls = if w.v4 { "IFCDISTRIBUTIONSYSTEM" } else { "IFCSYSTEM" };
    for x in w.api.ids(cls, false) {
        if let Some(ps) = w.read_pset(x, SYS_PSET)?
            && ps.get("Key").map(|p| p.string()).as_deref() == Some(key.as_str())
        {
            return Ok(x);
        }
    }
    let ifc = system_type(kind, system);
    let g = w.guid();
    let oh = w.owner_history();
    let name = w.l(&key);
    let id = if w.v4 {
        w.make(cls, vec![g, oh, name, JV::Null, JV::Null, JV::Null, JV::e(ifc)])?
    } else {
        w.make(cls, vec![g, oh, name, JV::Null, JV::e(ifc)])?
    };
    w.upsert_pset(
        id,
        SYS_PSET,
        &[
            ("Key".into(), "IFCLABEL".into(), P::s(&key)),
            ("Kind".into(), "IFCLABEL".into(), P::s(kind)),
            ("SystemType".into(), "IFCLABEL".into(), P::s(ifc)),
        ],
    )?;
    if let Some(b) = w.api.ids("IFCBUILDING", false).first().copied() {
        let g2 = w.guid();
        let oh2 = w.owner_history();
        w.make("IFCRELSERVICESBUILDINGS", vec![g2, oh2, JV::Null, JV::Null, JV::H(id), JV::L(vec![JV::H(b)])])?;
    }
    Ok(id)
}

/// `assignToSystem(w, sys, elements)`: IFC4 makes a fresh assignment; IFC2X3 extends the system's single one.
pub fn assign_to_system(w: &mut W, sys: Id, parts: &[Id]) -> R<()> {
    if parts.is_empty() {
        return Ok(());
    }
    if !w.v4 {
        for rid in w.api.ids("IFCRELASSIGNSTOGROUP", false) {
            if let Some(r) = w.line(rid)?
                && r.a("RelatingGroup").href() == Some(sys)
            {
                let mut keep: Vec<JV> = r.a("RelatedObjects").hrefs().into_iter().map(JV::H).collect();
                keep.extend(parts.iter().map(|p| JV::H(*p)));
                let mut l = w.touch(rid)?;
                l.set("RelatedObjects", JV::L(keep));
                w.write(&mut l)?;
                return Ok(());
            }
        }
    }
    let g = w.guid();
    let oh = w.owner_history();
    w.make(
        "IFCRELASSIGNSTOGROUP",
        vec![g, oh, JV::Null, JV::Null, JV::L(parts.iter().map(|p| JV::H(*p)).collect()), JV::Null, JV::H(sys)],
    )?;
    Ok(())
}

/// `assignSystems`: the element joins the system of each of its ports (one per kind + system key).
pub fn assign_systems(w: &mut W, element: Id, ports: &[(String, String)]) -> R<Vec<Id>> {
    let mut keys: BTreeSet<(String, String)> = BTreeSet::new();
    for (kind, system) in ports {
        if kind_of_system(system).is_some() {
            keys.insert((kind.clone(), system.clone()));
        }
    }
    let mut out: Vec<Id> = Vec::new();
    for (kind, system) in keys {
        let sys = system_for(w, &kind, &system)?;
        assign_to_system(w, sys, &[element])?;
        out.push(sys);
    }
    Ok(out)
}

/// `dropEmptySystems`: our systems with no assignment left are dropped.
pub fn drop_empty_systems(w: &mut W) -> R<Vec<Id>> {
    let mut held: BTreeSet<u64> = BTreeSet::new();
    for rid in w.api.ids("IFCRELASSIGNSTOGROUP", false) {
        if let Some(r) = w.line(rid)?
            && let Some(g) = r.a("RelatingGroup").href()
        {
            held.insert(g as u64);
        }
    }
    let cls = if w.v4 { "IFCDISTRIBUTIONSYSTEM" } else { "IFCSYSTEM" };
    let mut gone: Vec<Id> = Vec::new();
    for x in w.api.ids(cls, false) {
        if !held.contains(&(x as u64)) && w.read_pset(x, SYS_PSET)?.is_some() {
            gone.push(x);
        }
    }
    if !gone.is_empty() {
        w.drop_product(&gone)?;
    }
    Ok(gone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::wapi::Api;
    use std::sync::Arc;

    #[test]
    fn system_made_found_assigned_and_dropped() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let wall = w.api.ids("IFCWALL", false)[0];
        w.begin();
        let s1 = system_for(&mut w, "pipe", "chw").unwrap();
        let s2 = system_for(&mut w, "pipe", "chw").unwrap();
        assert_eq!(s1, s2, "one system per kind+key");
        let ps = w.read_pset(s1, SYS_PSET).unwrap().unwrap();
        assert_eq!(
            (ps.get("Key").map(|p| p.string()).as_deref(), ps.get("Kind").map(|p| p.string()).as_deref()),
            (Some("pipe:chw"), Some("pipe"))
        );
        assert_eq!(ps.get("SystemType").map(|p| p.string()).as_deref(), Some("CHILLEDWATER"));
        let line = w.line(s1).unwrap().unwrap();
        assert_eq!(line.class.to_uppercase(), "IFCDISTRIBUTIONSYSTEM");
        assert_eq!(line.a("PredefinedType").val().string(), "CHILLEDWATER");
        assign_to_system(&mut w, s1, &[wall]).unwrap();
        let mut found = false;
        for rid in w.api.ids("IFCRELASSIGNSTOGROUP", false) {
            let r = w.line(rid).unwrap().unwrap();
            if r.a("RelatingGroup").href() == Some(s1) && r.a("RelatedObjects").hrefs().contains(&wall) {
                found = true;
            }
        }
        assert!(found);
        let sys =
            assign_systems(&mut w, wall, &[("pipe".into(), "chw".into()), ("duct".into(), "supply".into()), ("pipe".into(), "chw".into())])
                .unwrap();
        assert_eq!(sys.len(), 2, "unique kind+system");
        let empty = drop_empty_systems(&mut w).unwrap();
        assert!(empty.is_empty(), "assigned systems are kept");
        let sys2 = system_for(&mut w, "duct", "exhaust").unwrap();
        let gone = drop_empty_systems(&mut w).unwrap();
        assert!(gone.contains(&sys2), "an unassigned system is dropped");
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
