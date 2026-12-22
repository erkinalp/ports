//! mep/pipe-specs-model.js: the open model's pipe specs and manufacturers' families — how many runs use each spec
//! (`specUse`) and how often each family is placed (`familyUse`), and the save/remove operations with their in-use
//! refusals and model psets (`saveSpecs`, `saveFamily`, `removeFamily`). Reading the model's psets into the registries
//! is `mep_model::sync_mep_data`; the family pset writes are `mep_oem::save_family_model` / `remove_family_model`.
//! Regenerating the affected storeys' runs (`regenMep`, the writer half) waits on that slice: the save functions return
//! the storeys to remake.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::collapsible_if
)]

use std::collections::{BTreeMap, HashSet};

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::api::R;
use crate::draw::writer::W;
use crate::mep_equipment::{EQ_CLASSES, EQ_PSET};
use crate::mep_model::{SPEC_PSET, read_runs, sync_mep_data};
use crate::mep_oem::{OemError, OemRegistry, clean_family, remove_family_model, save_family_model};
use crate::pipe_specs::{LIMIT_SPECS, PipeSpec, SPEC_PREFIX, SpecError, SpecRegistry, clean_spec, spec_value};
use crate::wapi::P;

/// `specUse(w)`'s value: the runs drawn in a spec, their sizes and storeys (in first-seen order, like the JS Sets).
#[derive(Debug, Clone, PartialEq)]
pub struct SpecUse {
    pub runs: usize,
    pub sizes: Vec<String>,
    pub storeys: Vec<Option<Id>>,
}

fn project_of(w: &W) -> Option<Id> {
    w.ids("IFCPROJECT").first().copied()
}

/// `specUse(w)`: how many runs are drawn in each person's pipe spec (`material: spec:<id>`), with the sizes and storeys
/// they use. Ordered by the runs' first appearance.
pub fn spec_use(w: &mut W) -> R<Vec<(String, SpecUse)>> {
    let mut out: Vec<(String, SpecUse)> = Vec::new();
    for r in read_runs(w)? {
        if r.kind != "pipe" || !SpecRegistry::is_spec_material(&r.mat) {
            continue;
        }
        let id = r.mat.strip_prefix(SPEC_PREFIX).unwrap_or("").to_string();
        let idx = match out.iter().position(|(k, _)| *k == id) {
            Some(i) => i,
            None => {
                out.push((id, SpecUse { runs: 0, sizes: Vec::new(), storeys: Vec::new() }));
                out.len() - 1
            }
        };
        let u = &mut out[idx].1;
        u.runs += 1;
        if !u.sizes.contains(&r.size) {
            u.sizes.push(r.size.clone());
        }
        if !u.storeys.contains(&r.storey) {
            u.storeys.push(r.storey);
        }
    }
    Ok(out)
}

fn read_json(v: Option<&P>, fallback: J) -> J {
    let Some(p) = v else { return fallback };
    if !p.truthy() {
        return fallback;
    }
    match serde_json::from_str::<J>(&p.string()) {
        Ok(J::Null) | Err(_) => fallback,
        Ok(v) => v,
    }
}

/// `String(v)` of a JSON value (for `values.family`).
fn js_str(v: &J) -> String {
    match v {
        J::Null => "null".into(),
        J::Bool(b) => b.to_string(),
        J::Number(n) => crate::js::num_str(n.as_f64().unwrap_or(0.0)),
        J::String(s) => s.clone(),
        J::Array(a) => a.iter().map(|x| if matches!(x, J::Null) { String::new() } else { js_str(x) }).collect::<Vec<_>>().join(","),
        J::Object(_) => "[object Object]".into(),
    }
}

/// `familyUse(w)`: how many times each family is placed — on runs (`oem` valves) and as equipment (the `oem` kind's
/// family, which `readEquipment` keeps only when the family is in force with role `equipment`). Ordered by first
/// appearance: runs first, then equipment.
pub fn family_use(w: &mut W, oems: Option<&OemRegistry>) -> R<Vec<(String, usize)>> {
    let mut out: Vec<(String, usize)> = Vec::new();
    let bump = |out: &mut Vec<(String, usize)>, id: &str| match out.iter_mut().find(|(k, _)| k == id) {
        Some((_, n)) => *n += 1,
        None => out.push((id.to_string(), 1)),
    };
    let runs = read_runs(w)?;
    for r in runs {
        for v in &r.valves {
            if let Some(fam) = &v.fam
                && !fam.is_empty()
            {
                bump(&mut out, fam);
            }
        }
    }
    // the oem kind as equipment: `equipmentValues('oem', ...)` takes values.family and FIELD_CHECKS.fam requires that
    // family in force with role 'equipment' (a hand-edited or gone one is skipped, not guessed)
    let mut seen: HashSet<u64> = HashSet::new();
    for cls in EQ_CLASSES {
        for id in w.api.ids(cls, false) {
            if !seen.insert(id as u64) {
                continue;
            }
            let Some(ps) = w.read_pset(id, EQ_PSET)? else { continue };
            let kind = ps.get("Kind").filter(|p| p.truthy()).map(P::string).unwrap_or_default();
            if kind != "oem" {
                continue;
            }
            let values = read_json(ps.get("Values"), J::Object(Map::new()));
            let fam = match &values {
                J::Object(o) => match o.get("family") {
                    None | Some(J::Null) => String::new(),
                    Some(v) => js_str(v),
                },
                _ => String::new(),
            };
            if fam.is_empty() {
                continue;
            }
            let ok = oems.and_then(|g| g.family_by_id(&fam)).is_some_and(|f| f.role == "equipment");
            if ok {
                bump(&mut out, &fam);
            }
        }
    }
    Ok(out)
}

fn spec_err(key: &'static str, fill: &[(&str, String)]) -> SpecError {
    SpecError { key, fill: fill.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect() }
}
fn oem_err(key: &'static str, fill: &[(&str, String)]) -> OemError {
    OemError { error: key, fill: fill.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect() }
}

/// `saveSpecs(specs, bySystem)`'s result: the project (the psets' owner) and the storeys whose runs must be made again.
#[derive(Debug, Clone, PartialEq)]
pub struct SpecSave {
    pub id: Id,
    pub storeys: Vec<Id>,
}

/// `saveSpecs(specs, bySystem)`: clean the specs (refusing a duplicate id), keep only service assignments to specs with
/// sizes, refuse to drop a spec or a size a run is drawn in (`mep.spec.err.inuse` / `sizeinuse`), write the project's
/// `CadCraft_MepPipeSpecs` psets, put them in force in `reg` and return the storeys to remake.
pub fn save_specs(w: &mut W, reg: &mut SpecRegistry, specs: &J, by_system: &J) -> Result<SpecSave, SpecError> {
    let mut list: Vec<PipeSpec> = Vec::new();
    if let J::Array(arr) = specs {
        for raw in arr.iter().take(LIMIT_SPECS) {
            let c = clean_spec(raw)?;
            if list.iter().any(|s| s.id == c.id) {
                return Err(spec_err("mep.spec.err.dupid", &[("name", c.name.clone())]));
            }
            list.push(c);
        }
    }
    let mut sys_pairs: Vec<(String, String)> = Vec::new();
    if let J::Object(o) = by_system {
        for (k, v) in o {
            if let Some(vs) = v.as_str()
                && list.iter().any(|s| s.id == vs && !s.sizes.is_empty())
            {
                sys_pairs.push((k.clone(), vs.to_string()));
            }
        }
    }
    let values: Vec<J> = list.iter().map(spec_value).collect();
    let a = serde_json::to_string(&values).unwrap_or_default();
    let mut bmap = Map::new();
    for (k, v) in &sys_pairs {
        bmap.insert(k.clone(), J::String(v.clone()));
    }
    let b = J::Object(bmap).to_string();
    let Some(pid) = project_of(w) else { return Err(spec_err("mep.spec.err.project", &[])) };
    // the in-use checks read the runs with the specs still in force
    let use_map = spec_use(w).map_err(|e| spec_err("mep.spec.err.project", &[("detail", e.0)]))?;
    let mut storeys: Vec<Id> = Vec::new();
    for (sid, u) in &use_map {
        let Some(s) = list.iter().find(|x| x.id == sid.as_str()) else {
            let name = reg.spec_by_id(sid).map(|x| x.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| sid.clone());
            return Err(spec_err("mep.spec.err.inuse", &[("name", name), ("n", u.runs.to_string())]));
        };
        if let Some(gone) = u.sizes.iter().find(|z| !s.sizes.iter().any(|x| x.name == z.as_str())) {
            return Err(spec_err("mep.spec.err.sizeinuse", &[("name", s.name.clone()), ("size", gone.clone())]));
        }
        for st in &u.storeys {
            if let Some(st) = st
                && !storeys.contains(st)
            {
                storeys.push(*st);
            }
        }
    }
    let rows: Vec<(String, String, P)> =
        vec![("Specs".to_string(), "IFCTEXT".to_string(), P::s(&a)), ("BySystem".to_string(), "IFCTEXT".to_string(), P::s(&b))];
    if let Err(e) = w.upsert_pset(pid, SPEC_PSET, &rows) {
        return Err(spec_err("mep.spec.err.project", &[("detail", e.0)]));
    }
    reg.set_model_specs(&values);
    let sys_map: BTreeMap<String, String> = sys_pairs.into_iter().collect();
    reg.set_system_specs(&sys_map);
    Ok(SpecSave { id: pid, storeys })
}

/// `saveFamily(family)`'s result: the project and the storeys whose runs carry the family when it already existed
/// (their placed copies follow its ports and body).
#[derive(Debug, Clone, PartialEq)]
pub struct FamilySave {
    pub id: Id,
    pub storeys: Vec<Id>,
}

/// `saveFamily(family)`: clean the family, sync the model's data, write it (`F_<id>` + the index, revision bumped) and
/// put it in force; when it already existed, return the storeys of runs carrying it as an `oem` valve.
pub fn save_family(w: &mut W, specs: &mut SpecRegistry, oems: &mut OemRegistry, raw: &J) -> Result<FamilySave, OemError> {
    let c = clean_family(raw)?;
    if project_of(w).is_none() {
        return Err(oem_err("mep.spec.err.project", &[]));
    }
    sync_mep_data(w, specs, oems).map_err(|e| oem_err("mep.spec.err.project", &[("detail", e.0)]))?;
    let had_old = oems.family_by_id(&c.id).is_some();
    let id = save_family_model(w, oems, raw)?;
    let mut storeys: Vec<Id> = Vec::new();
    if had_old {
        let runs = read_runs(w).map_err(|e| oem_err("mep.spec.err.project", &[("detail", e.0)]))?;
        for r in runs {
            if r.valves.iter().any(|v| v.fam.as_deref() == Some(c.id.as_str()))
                && let Some(st) = r.storey
                && !storeys.contains(&st)
            {
                storeys.push(st);
            }
        }
    }
    Ok(FamilySave { id, storeys })
}

/// `removeFamily(famId)`: sync, refuse while the family is placed (`mep.oem.err.inuse`, `n`), clear `F_<id>` and the
/// index entry.
pub fn remove_family(w: &mut W, specs: &mut SpecRegistry, oems: &mut OemRegistry, fam_id: &str) -> Result<Id, OemError> {
    if project_of(w).is_none() {
        return Err(oem_err("mep.spec.err.project", &[]));
    }
    sync_mep_data(w, specs, oems).map_err(|e| oem_err("mep.spec.err.project", &[("detail", e.0)]))?;
    let n = family_use(w, Some(oems))
        .map_err(|e| oem_err("mep.spec.err.project", &[("detail", e.0)]))?
        .into_iter()
        .find(|(k, _)| k == fam_id)
        .map(|(_, n)| n)
        .unwrap_or(0);
    remove_family_model(w, oems, fam_id, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::mep_model::RUN_PSET;
    use crate::mep_oem::{FAM_INDEX_PSET, FAM_PSET};
    use serde_json::json;
    use std::sync::Arc;

    const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc");

    fn open() -> Editor {
        let text = std::fs::read_to_string(SAMPLE).unwrap();
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap()
    }

    fn site_spec() -> PipeSpec {
        let mut raw = crate::pipe_specs::starter_spec("asme-bpe-tube").unwrap();
        {
            let o = raw.as_object_mut().unwrap();
            o.insert("id".into(), J::String("site-tube-a".into()));
            o.insert("name".into(), J::String("Site tube A".into()));
            o.insert("builtin".into(), J::String(String::new()));
        }
        clean_spec(&raw).unwrap()
    }

    fn run_rows(mat: &str, cls: &str, size: &str, valves: &str) -> Vec<(String, String, P)> {
        let s = |n: &str, t: &str, v: &str| (n.to_string(), t.to_string(), P::s(v));
        let n = |name: &str, v: f64| (name.to_string(), "IFCLENGTHMEASURE".to_string(), P::Num(v));
        let r = |name: &str, v: f64| (name.to_string(), "IFCREAL".to_string(), P::Num(v));
        vec![
            s("Kind", "IFCLABEL", "pipe"),
            s("System", "IFCLABEL", "cw"),
            s("PointsMm", "IFCTEXT", "[[0,0,0],[1000,0,0]]"),
            s("Material", "IFCLABEL", mat),
            s("Class", "IFCLABEL", cls),
            s("Size", "IFCLABEL", size),
            n("Width", 0.0),
            n("Height", 0.0),
            r("Slope", 0.0),
            r("Flow", 0.0),
            s("Valves", "IFCTEXT", valves),
            s("Ends", "IFCTEXT", "[null,null]"),
            n("Insulation", 0.0),
            r("SpoolMaxMm", 0.0),
            s("FieldWelds", "IFCTEXT", "[]"),
            s("Line", "IFCLABEL", ""),
            s("DrainRole", "IFCLABEL", "branch"),
        ]
    }

    #[test]
    fn spec_use_and_save_specs_as_the_js() {
        // the oracle's spec as app/mep/pipe-specs.js cleans it; JSON text prints numbers as JSON.stringify does
        let spec = site_spec();
        let txt = crate::pipe_specs::spec_to_json_text(&spec);
        assert!(txt.starts_with(
            "{\"format\":\"cadcraft-pipe-size-spec\",\"version\":1,\"id\":\"site-tube-a\",\"name\":\"Site tube A\",\"standard\":\"ASME BPE, Part DT, Table DT-4-1 (hygienic tube, nominal OD sizes)\",\"material\":\"Stainless steel\",\"joint\":\"orbital\",\"service\":\"\",\"colour\":\"\","
        ));
        assert!(txt.contains("\"roughness\":null,\"insulation\":0,\"elbow\":1.5,\"tees\":true,\"reducers\":true"));
        assert!(txt.contains("\"source\":{\"url\":\"https://www.aseptconn.ch/resources/ASME-BPE-PRODUCT-CATALOG-PORTRAIT.pdf\","));
        assert!(txt.contains("\"check\":true,\"builtin\":\"\",\"template\":false,\"sizes\":[{\"name\":\"1/4\\\"\",\"dn\":null,\"od\":6.35,\"wall\":0.89,\"id\":4.57,\"pn\":\"\",\"weight\":null},"));
        assert!(txt.contains("{\"name\":\"6\\\"\",\"dn\":null,\"od\":152.4,\"wall\":2.77,\"id\":146.86,\"pn\":\"\",\"weight\":null}]}"));
        // integral sizes stay integral (a CSV spec with od 13, wall 1.5, id 10)
        let (csv_spec, _) = crate::pipe_specs::spec_from_csv("# name: Site tube B\nSize;OD;Wall\nDN10;13;1.5\n", "mm", "").unwrap();
        assert!(
            crate::pipe_specs::spec_to_json_text(&csv_spec).contains("{\"name\":\"DN10\",\"dn\":null,\"od\":13,\"wall\":1.5,\"id\":10,")
        );

        let mut ed = open();
        let asm = ed.api.ids("IFCELEMENTASSEMBLY", false)[0];
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let storey = w.storey_of().unwrap().get(&cc_io_ifc::model::id_key(asm)).copied();
        w.upsert_pset(asm, RUN_PSET, &run_rows("spec:site-tube-a", "", "DN25", "[]")).unwrap();
        // specUse: the run drawn in site-tube-a, size DN25, at the assembly's storey
        let use_map = spec_use(&mut w).unwrap();
        assert_eq!(use_map.len(), 1);
        assert_eq!(use_map[0].0, "site-tube-a");
        assert_eq!(use_map[0].1.runs, 1);
        assert_eq!(use_map[0].1.sizes, vec!["DN25".to_string()]);
        assert_eq!(use_map[0].1.storeys, vec![storey]);
        // a plain copper run is in no spec
        let mut ed0 = open();
        let mut w0 = W::new(&mut ed0.api).unwrap();
        w0.begin();
        w0.upsert_pset(asm, RUN_PSET, &run_rows("copper", "L", "3/4", "[]")).unwrap();
        assert!(spec_use(&mut w0).unwrap().is_empty());

        // the save checks compare the run's size with the spec's sizes: draw it in 1", a size the spec has
        w.upsert_pset(asm, RUN_PSET, &run_rows("spec:site-tube-a", "", "1\"", "[]")).unwrap();
        let mut reg = SpecRegistry::new();
        // refusing to drop a spec a run is drawn in: the name is the in-force spec's when known, else the id
        let err = save_specs(&mut w, &mut reg, &json!([]), &json!({})).unwrap_err();
        assert_eq!(err.key, "mep.spec.err.inuse");
        assert_eq!(err.fill.get("name").map(String::as_str), Some("site-tube-a"));
        assert_eq!(err.fill.get("n").map(String::as_str), Some("1"));
        // the valid save: psets written, registry in force, service assignment kept, affected storey returned
        let pid = w.ids("IFCPROJECT")[0];
        let out = save_specs(
            &mut w,
            &mut reg,
            &json!([crate::pipe_specs::spec_value(&spec)]),
            &json!({"chw": "site-tube-a", "hw": "nope", "Bad Key": "site-tube-a"}),
        )
        .unwrap();
        assert_eq!(out.id, pid);
        assert_eq!(out.storeys, vec![storey.unwrap()]);
        let ps = w.read_pset(pid, SPEC_PSET).unwrap().unwrap();
        assert_eq!(ps.get("Specs").unwrap().string(), format!("[{txt}]"));
        assert_eq!(ps.get("BySystem").unwrap().string(), "{\"chw\":\"site-tube-a\",\"Bad Key\":\"site-tube-a\"}");
        assert_eq!(reg.list.len(), 1);
        assert_eq!(reg.system_spec("chw").map(|s| s.id.as_str()), Some("site-tube-a"));
        assert!(reg.system_spec("Bad Key").is_none());
        assert!(reg.system_spec("hw").is_none());
        // now the in-force spec's name is used in the refusal
        let err = save_specs(&mut w, &mut reg, &json!([]), &json!({})).unwrap_err();
        assert_eq!(
            (err.key, err.fill.get("name").cloned(), err.fill.get("n").cloned()),
            ("mep.spec.err.inuse", Some("Site tube A".into()), Some("1".into()))
        );
        // the spec kept, its size gone: sizeinuse names the spec and the size
        let mut shrunk = crate::pipe_specs::spec_value(&spec);
        shrunk.get_mut("sizes").unwrap().as_array_mut().unwrap().retain(|z| z.get("name").and_then(J::as_str) != Some("1\""));
        let err = save_specs(&mut w, &mut reg, &json!([shrunk]), &json!({})).unwrap_err();
        assert_eq!(err.key, "mep.spec.err.sizeinuse");
        assert_eq!((err.fill.get("name").cloned(), err.fill.get("size").cloned()), (Some("Site tube A".into()), Some("1\"".into())));
        // duplicate ids refused before anything is written
        let err =
            save_specs(&mut w, &mut reg, &json!([crate::pipe_specs::spec_value(&spec), crate::pipe_specs::spec_value(&spec)]), &json!({}))
                .unwrap_err();
        assert_eq!((err.key, err.fill.get("name").cloned()), ("mep.spec.err.dupid", Some("Site tube A".into())));
        // a bad spec is refused by cleanSpec first
        let err = save_specs(&mut w, &mut reg, &json!([{"name": ""}]), &json!({})).unwrap_err();
        assert_eq!(err.key, "mep.spec.err.name");
        // saving a second, unused spec is allowed and leaves both in force
        let spare = clean_spec(&json!({"name": "Spare spec", "sizes": [{"name": "X1", "od": 20, "wall": 1}], "builtin": ""})).unwrap();
        let out =
            save_specs(&mut w, &mut reg, &json!([crate::pipe_specs::spec_value(&spec), crate::pipe_specs::spec_value(&spare)]), &json!({}))
                .unwrap();
        assert_eq!(out.id, pid);
        assert_eq!(out.storeys, vec![storey.unwrap()]);
        assert_eq!(reg.list.len(), 2);
        assert!(reg.spec_by_id("spare-spec").is_some());
    }

    #[test]
    fn family_use_save_and_remove_as_the_js() {
        let fam_raw = json!({
            "id": "fam-1", "name": "Pump 1", "role": "equipment", "base": "pump",
            "body": {"positions": [0, 0, 0, 100, 0, 0, 0, 100, 0], "indices": [0, 1, 2]}, "ports": []
        });
        let mut ed = open();
        let pid = ed.api.ids("IFCPROJECT", false)[0];
        let asm = ed.api.ids("IFCELEMENTASSEMBLY", false)[0];
        let storey = {
            let w = W::new(&mut ed.api).unwrap();
            w.storey_of().unwrap().get(&cc_io_ifc::model::id_key(asm)).copied()
        };
        let storey_guid = ed.api.line(storey.unwrap()).unwrap().unwrap().a("GlobalId").val().string();
        let mut specs = SpecRegistry::new();
        let mut oems = OemRegistry::default();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            w.begin();
            // a new family saves: F_fam-1 and the index written, the registry in force; no storeys to remake yet
            let out = save_family(&mut w, &mut specs, &mut oems, &fam_raw).unwrap();
            assert_eq!(out.id, pid);
            assert!(out.storeys.is_empty());
            let fams = w.read_pset(pid, FAM_PSET).unwrap().unwrap();
            let stored = fams.get("F_fam-1").unwrap().string();
            assert!(
                stored.contains("\"id\":\"fam-1\"") && stored.contains("\"name\":\"Pump 1\"") && stored.contains("\"role\":\"equipment\"")
            );
            assert_eq!(stored, serde_json::to_string(&crate::mep_oem::family_value(oems.family_by_id("fam-1").unwrap())).unwrap());
            let ix = w.read_pset(pid, FAM_INDEX_PSET).unwrap().unwrap();
            assert_eq!(ix.get("Index").unwrap().string(), "[{\"id\":\"fam-1\",\"name\":\"Pump 1\",\"rev\":1}]");
            assert_eq!(oems.family_by_id("fam-1").map(|f| (f.name.as_str(), f.rev)), Some(("Pump 1", 1)));
            // a run carrying the family as an oem valve
            w.upsert_pset(asm, RUN_PSET, &run_rows("copper", "L", "3/4", "[{\"s\":500,\"kind\":\"oem\",\"fam\":\"fam-1\"}]")).unwrap();
        }
        // equipment of the oem kind holding the family: a placed pump's pset becomes Kind oem with the family value
        let eq_id = {
            let mut pl = crate::draw::place::Placer::new(&mut ed.api).unwrap();
            let spec = json!({"kind": "pump", "storey": storey_guid, "x": 500, "y": 600, "z": 0, "rot": 0, "tag": "P1", "values": {}});
            pl.place_equipment_item(&spec).unwrap().id
        };
        {
            let mut w = W::new(&mut ed.api).unwrap();
            w.begin();
            w.upsert_pset(
                eq_id,
                EQ_PSET,
                &[("Kind".into(), "IFCLABEL".into(), P::s("oem")), ("Values".into(), "IFCTEXT".into(), P::s("{\"family\":\"fam-1\"}"))],
            )
            .unwrap();
            // familyUse: one run valve and one equipment placement (the oracle's two bumps)
            assert_eq!(family_use(&mut w, Some(&oems)).unwrap(), vec![("fam-1".to_string(), 2)]);
            // without the family in force the oem equipment is skipped (FIELD_CHECKS.fam), the run valve still counts
            assert_eq!(family_use(&mut w, None).unwrap(), vec![("fam-1".to_string(), 1)]);
            let empty = OemRegistry::default();
            assert_eq!(family_use(&mut w, Some(&empty)).unwrap(), vec![("fam-1".to_string(), 1)]);
            // refused while placed: mep.oem.err.inuse, n = 2
            let err = remove_family(&mut w, &mut specs, &mut oems, "fam-1").unwrap_err();
            assert_eq!((err.error, err.fill.get("n").map(String::as_str)), ("mep.oem.err.inuse", Some("2")));
            assert!(oems.family_by_id("fam-1").is_some());
            // remove the run valve and stop the equipment being an oem placement: nothing uses it
            w.upsert_pset(asm, RUN_PSET, &run_rows("copper", "L", "3/4", "[]")).unwrap();
            w.upsert_pset(eq_id, EQ_PSET, &[("Kind".into(), "IFCLABEL".into(), P::s("pump"))]).unwrap();
            assert!(family_use(&mut w, Some(&oems)).unwrap().is_empty());
            assert_eq!(remove_family(&mut w, &mut specs, &mut oems, "fam-1").unwrap(), pid);
            let ix = w.read_pset(pid, FAM_INDEX_PSET).unwrap().unwrap();
            assert_eq!(ix.get("Index").unwrap().string(), "[]");
            let fams = w.read_pset(pid, FAM_PSET).unwrap().unwrap();
            assert_eq!(fams.get("F_fam-1").unwrap().string(), "");
            assert!(oems.family_by_id("fam-1").is_none());
            // saving it again bumps the revision and, as it already exists in force, returns the storeys of its runs
            save_family(&mut w, &mut specs, &mut oems, &fam_raw).unwrap();
            w.upsert_pset(asm, RUN_PSET, &run_rows("copper", "L", "3/4", "[{\"s\":500,\"kind\":\"oem\",\"fam\":\"fam-1\"}]")).unwrap();
            let out = save_family(&mut w, &mut specs, &mut oems, &fam_raw).unwrap();
            assert_eq!(out.id, pid);
            assert_eq!(out.storeys, vec![storey.unwrap()]);
            let ix = w.read_pset(pid, FAM_INDEX_PSET).unwrap().unwrap();
            assert_eq!(ix.get("Index").unwrap().string(), "[{\"id\":\"fam-1\",\"name\":\"Pump 1\",\"rev\":2}]");
            assert_eq!(oems.family_by_id("fam-1").map(|f| f.rev), Some(2));
            // a bad family is refused by cleanFamily before anything changes
            let err = save_family(&mut w, &mut specs, &mut oems, &json!({"name": ""})).unwrap_err();
            assert_eq!(err.error, "mep.oem.err.name");
        }
    }
}
