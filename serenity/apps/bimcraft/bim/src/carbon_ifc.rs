//! carbon-calc.js — the IFC reader and writer halves (the JavaScript 0.14.0 `app/carbon-calc.js`): `readElements` over
//! ModelWriter (`qtoOf`, material layer/constituent/profile sets, type fallback, storey and assembly rules, geometry
//! volume from product triangles), `readSettings` on the project's `CadCraft_CarbonFactors` pset, `floorAreaOf` spaces
//! else floor/base slabs, and the one-step write ops `setCarbonSettings` / `setElementFactor` on the model writer.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::carbon_model::{
    AREA_NAMES, ElementRecord, LEN_NAMES, PSET_ELEMENT, PSET_PROJECT, PsetSettings, VOL_NAMES, first_positive, mesh_volume, read_settings,
    set_carbon_settings,
};
use crate::draw::writer::{Row, W};
use crate::wapi::{JV, P};

const SKIP: &str = r"^IFC(OPENINGELEMENT|OPENINGSTANDARDCASE|VIRTUALELEMENT|ANNOTATION|GRID|SPACE|SITE|BUILDINGSTOREY|BUILDING)$";
const IN: f64 = 25.4;

fn pstr(v: &JV) -> String {
    if v.truthy() { v.val().string() } else { String::new() }
}

fn line_name(w: &mut W, id: Id) -> R<String> {
    Ok(w.line(id)?.map(|l| pstr(l.a("Name"))).unwrap_or_default())
}

/// The quantity value of one IfcQuantityLine: the first of Volume/Area/Length/Count/Weight that is present.
fn quantity_value(q: &crate::wapi::Line) -> Option<f64> {
    for k in ["VolumeValue", "AreaValue", "LengthValue", "CountValue", "WeightValue"] {
        let v = q.a(k);
        if !matches!(v.val(), P::Undef | P::Null) {
            let n = v.val().number();
            if n.is_finite() {
                return Some(n);
            }
        }
    }
    None
}

/// `qtoOf(w, id)`: every Qto's named value (m, m², m³ as the file states them); the first of a name wins.
pub fn qto_of(w: &mut W, id: Id) -> R<Vec<(String, f64)>> {
    let mut out: Vec<(String, f64)> = Vec::new();
    for (def, _) in w.defs(id)? {
        if let Some(l) = w.line(def)?
            && l.a("Quantities").truthy()
        {
            for h in l.a("Quantities").hrefs() {
                if let Some(q) = w.line(h)? {
                    let name = pstr(q.a("Name"));
                    if !name.is_empty()
                        && let Some(v) = quantity_value(&q)
                        && !out.iter().any(|(n, _)| *n == name)
                    {
                        out.push((name, v));
                    }
                }
            }
        }
    }
    Ok(out)
}

fn material_name(w: &mut W, mat: Option<Id>) -> R<String> {
    match mat {
        Some(m) => line_name(w, m),
        None => Ok(String::new()),
    }
}

/// `materialsOf(w, def, depth)`: material layers / constituents / profiles with their share of the volume.
pub fn materials_of(w: &mut W, def: Option<Id>, depth: usize) -> R<Vec<crate::carbon_model::MaterialShare>> {
    let Some(def) = def else { return Ok(Vec::new()) };
    if depth > 3 {
        return Ok(Vec::new());
    }
    let Some(l) = w.line(def)? else { return Ok(Vec::new()) };
    let ty = l.class.to_uppercase();
    let share = |n: usize| if n > 0 { 1.0 / n as f64 } else { 0.0 };
    match ty.as_str() {
        "IFCMATERIAL" => {
            let n = pstr(l.a("Name"));
            Ok(if n.is_empty() { Vec::new() } else { vec![crate::carbon_model::MaterialShare { name: n, share: 1.0 }] })
        }
        "IFCMATERIALLIST" => {
            let mut names: Vec<String> = Vec::new();
            for h in l.a("Materials").hrefs() {
                let n = material_name(w, Some(h))?;
                if !n.is_empty() {
                    names.push(n);
                }
            }
            let s = share(names.len());
            Ok(names.into_iter().map(|name| crate::carbon_model::MaterialShare { name, share: s }).collect())
        }
        "IFCMATERIALLAYERSETUSAGE" => materials_of(w, l.a("ForLayerSet").href(), depth + 1),
        "IFCMATERIALLAYERSET" => {
            let mut layers: Vec<(String, f64)> = Vec::new();
            for h in l.a("MaterialLayers").hrefs() {
                if let Some(y) = w.line(h)? {
                    let name = material_name(w, y.a("Material").href())?;
                    let t = y.a("LayerThickness").val().number();
                    let t = if t.is_finite() { t } else { 0.0 };
                    if !name.is_empty() {
                        layers.push((name, t));
                    }
                }
            }
            let sum: f64 = layers.iter().map(|(_, t)| *t).sum();
            let mut by: Vec<(String, f64)> = Vec::new();
            let n = layers.len();
            for (name, t) in layers {
                let s = if sum > 0.0 { t / sum } else { share(n) };
                if let Some(e) = by.iter_mut().find(|(k, _)| *k == name) {
                    e.1 += s;
                } else {
                    by.push((name, s));
                }
            }
            Ok(by.into_iter().map(|(name, share)| crate::carbon_model::MaterialShare { name, share }).collect())
        }
        "IFCMATERIALCONSTITUENTSET" => {
            let mut c: Vec<(String, f64)> = Vec::new();
            for h in l.a("MaterialConstituents").hrefs() {
                if let Some(y) = w.line(h)? {
                    let name = material_name(w, y.a("Material").href())?;
                    let f = y.a("Fraction").val().number();
                    let f = if f.is_finite() { f } else { 0.0 };
                    if !name.is_empty() {
                        c.push((name, f));
                    }
                }
            }
            let fs: f64 = c.iter().map(|(_, f)| if *f > 0.0 { *f } else { 0.0 }).sum();
            let n = c.len();
            Ok(c.into_iter()
                .map(|(name, f)| {
                    let s = if fs > 0.0 { if f > 0.0 { f / fs } else { 0.0 } } else { share(n) };
                    crate::carbon_model::MaterialShare { name, share: s }
                })
                .collect())
        }
        "IFCMATERIALPROFILESETUSAGE" => materials_of(w, l.a("ForProfileSet").href(), depth + 1),
        "IFCMATERIALPROFILESET" => {
            let mut names: Vec<String> = Vec::new();
            for h in l.a("MaterialProfiles").hrefs() {
                if let Some(p) = w.line(h)? {
                    let n = material_name(w, p.a("Material").href())?;
                    if !n.is_empty() {
                        names.push(n);
                    }
                }
            }
            let s = share(names.len());
            Ok(names.into_iter().map(|name| crate::carbon_model::MaterialShare { name, share: s }).collect())
        }
        _ => Ok(Vec::new()),
    }
}

/// `productTriangles` + `meshVolume` for one element: its closed mesh volume in m³.
fn geometry_volume(w: &mut W, id: Id) -> Option<f64> {
    let ops = cc_io_ifc::geo::bool_ops::ManifoldOps;
    let (pos, idx) = {
        let mut geo = cc_io_ifc::geo::geometry::Geometry::new(&w.api.f, &ops).ok()?;
        crate::libitem::ifc::product_triangles(Some(&mut geo), id, w.unit_mm)
    };
    if idx.is_empty() {
        return None;
    }
    let idx: Vec<usize> = idx.iter().filter(|v| **v >= 0.0).map(|v| *v as usize).collect();
    Some(mesh_volume(&pos, &idx, w.unit_mm))
}

/// `readElements(w, { geometry })`'s IFC traversal: one record per IfcElement (inherited), ready for `carbon_model`.
pub fn read_element_records(w: &mut W, geometry: bool) -> R<Vec<ElementRecord>> {
    let skip_rx = regex::Regex::new(SKIP).ok();
    let mut mat_of: std::collections::HashMap<u64, Id> = std::collections::HashMap::new();
    let mut type_of: std::collections::HashMap<u64, Id> = std::collections::HashMap::new();
    let mut storey_of: std::collections::HashMap<u64, Id> = std::collections::HashMap::new();
    let mut parents: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut storey_name: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
    for rid in w.api.ids("IFCRELASSOCIATESMATERIAL", false) {
        if let Some(r) = w.line(rid)?
            && let Some(d) = r.a("RelatingMaterial").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                mat_of.insert(h as u64, d);
            }
        }
    }
    for rid in w.api.ids("IFCRELDEFINESBYTYPE", false) {
        if let Some(r) = w.line(rid)?
            && let Some(t) = r.a("RelatingType").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                type_of.insert(h as u64, t);
            }
        }
    }
    for rid in w.api.ids("IFCRELCONTAINEDINSPATIALSTRUCTURE", false) {
        if let Some(r) = w.line(rid)?
            && let Some(s) = r.a("RelatingStructure").href()
        {
            for h in r.a("RelatedElements").hrefs() {
                storey_of.insert(h as u64, s);
            }
        }
    }
    for rid in w.api.ids("IFCRELAGGREGATES", false) {
        if let Some(r) = w.line(rid)?
            && let Some(p) = r.a("RelatingObject").href()
        {
            parents.insert(p as u64);
        }
    }
    for id in w.api.ids("IFCBUILDINGSTOREY", false) {
        storey_name.insert(id as u64, line_name(w, id)?);
    }
    let mut out: Vec<ElementRecord> = Vec::new();
    for id in w.api.ids("IFCELEMENT", true) {
        let Some(l) = w.line(id)? else { continue };
        let cls = l.class.to_uppercase();
        if skip_rx.as_ref().is_some_and(|rx| rx.is_match(&cls)) {
            continue;
        }
        let qto = qto_of(w, id)?;
        if parents.contains(&(id as u64)) && first_positive(&qto, &VOL_NAMES).is_none() {
            continue;
        }
        let mut mats = materials_of(w, mat_of.get(&(id as u64)).copied(), 0)?;
        if mats.is_empty() {
            mats = materials_of(w, type_of.get(&(id as u64)).copied(), 0)?;
        }
        let mut geo_vol = None;
        if first_positive(&qto, &VOL_NAMES).is_none() && geometry {
            geo_vol = geometry_volume(w, id);
        }
        let ps = w.read_pset(id, PSET_ELEMENT)?;
        let factor_id = ps.as_ref().and_then(|m| m.get("FactorId")).map(|p| p.string()).filter(|s| !s.is_empty());
        let guid = pstr(l.a("GlobalId"));
        let name = pstr(l.a("Name"));
        let storey = storey_of.get(&(id as u64)).and_then(|s| storey_name.get(&(*s as u64))).cloned().unwrap_or_default();
        out.push(ElementRecord {
            id: id.to_string(),
            guid,
            cls,
            name,
            storey,
            qto,
            materials: mats,
            geometry_volume: geo_vol,
            factor_id,
            is_parent: parents.contains(&(id as u64)),
        });
    }
    let _ = (AREA_NAMES, LEN_NAMES, IN);
    Ok(out)
}

/// `readElements(w, { geometry })` as carbon items.
pub fn read_elements(w: &mut W, geometry: bool) -> R<Vec<crate::carbon::Item>> {
    let records = read_element_records(w, geometry)?;
    Ok(crate::carbon_model::read_elements(&records, geometry))
}

/// `readSettings(w)` from the project's `CadCraft_CarbonFactors` pset.
pub fn read_settings_ifc(w: &mut W) -> R<PsetSettings> {
    let proj = w.api.ids("IFCPROJECT", false).first().copied();
    let ps = match proj {
        Some(p) => w.read_pset(p, PSET_PROJECT)?,
        None => None,
    };
    let table = ps.as_ref().and_then(|m| m.get("Table")).filter(|p| p.truthy()).map(|p| p.string());
    let modules = ps.as_ref().and_then(|m| m.get("Modules")).filter(|p| p.truthy()).map(|p| p.string());
    let floor = ps.as_ref().and_then(|m| m.get("FloorArea")).map(|p| p.number());
    Ok(read_settings(table.as_deref(), modules.as_deref(), floor))
}

/// `floorAreaOf(w)`: IfcSpace net/gross floor areas, else floor/base slabs' area; 0 when neither.
pub fn floor_area_of_ifc(w: &mut W) -> R<f64> {
    let mut sum = 0.0;
    for id in w.api.ids("IFCSPACE", false) {
        let q = qto_of(w, id)?;
        if let Some(a) = first_positive(&q, &["NetFloorArea", "GrossFloorArea"]) {
            sum += a;
        }
    }
    if sum > 0.0 {
        return Ok(sum);
    }
    let rx = regex::Regex::new(r"^(FLOOR|BASESLAB)$").ok();
    for id in w.api.ids("IFCSLAB", true) {
        let Some(l) = w.line(id)? else { continue };
        let ptype = l.a("PredefinedType").val().string();
        if !rx.as_ref().is_some_and(|r| r.is_match(&ptype)) {
            continue;
        }
        let q = qto_of(w, id)?;
        if let Some(a) = first_positive(&q, &["GrossArea", "NetArea", "GrossFootprintArea", "Area"]) {
            sum += a;
        }
    }
    Ok(sum)
}

/// `setCarbonSettings({ rows, modules, floorArea })` on the writer: one pset write on IfcProject.
pub fn set_carbon_settings_op(
    w: &mut W,
    rows: Option<&[serde_json::Value]>,
    modules: Option<&[String]>,
    floor_area: Option<f64>,
) -> Result<Id, String> {
    let settings = set_carbon_settings(rows, modules, floor_area)?;
    let Some(proj) = w.api.ids("IFCPROJECT", false).first().copied() else { return Err("carbon.err.noproject".into()) };
    let pset_rows: Vec<Row> = settings
        .iter()
        .map(|(n, ty, v)| ((*n).to_string(), (*ty).to_string(), if *ty == "IFCREAL" { P::Num(crate::js::str_num(v)) } else { P::s(v) }))
        .collect();
    w.upsert_pset(proj, PSET_PROJECT, &pset_rows).map_err(|e| e.0)?;
    Ok(proj)
}

/// `setElementFactor(guid, factorId)` on the writer: one CadCraft_Carbon pset write on the element found by guid.
pub fn set_element_factor_op(w: &mut W, guid: &str, factor_id: &str) -> Result<Id, String> {
    let mut id = w.by_guid(guid).map_err(|e| e.0)?;
    if id.is_none() {
        for c in w.api.ids("IFCELEMENT", true) {
            if let Some(l) = w.line(c).map_err(|e| e.0)?
                && pstr(l.a("GlobalId")) == guid
            {
                id = Some(c);
                break;
            }
        }
    }
    let Some(id) = id else { return Err("carbon.err.none".into()) };
    let rows = [("FactorId".to_string(), "IFCLABEL".to_string(), P::s(factor_id))];
    w.upsert_pset(id, PSET_ELEMENT, &rows).map_err(|e| e.0)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::draw::writer::W;
    use crate::wapi::Api;
    use std::sync::Arc;

    fn house() -> Editor {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc"))
            .expect("sample house");
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).expect("open house")
    }

    #[test]
    fn house_walk_settings_and_writes() {
        let mut ed = house();
        let wall_guid = "09PEepFfD64vJu8$1r96$9";
        {
            let mut w = W::new(&mut ed.api).unwrap();
            let recs = read_element_records(&mut w, false).unwrap();
            assert!(!recs.is_empty());
            let wall = recs.iter().find(|e| e.guid == wall_guid).expect("the sample wall");
            assert_eq!(wall.cls, "IFCWALL");
            assert!(first_positive(&wall.qto, &VOL_NAMES).is_some());
            assert!(wall.materials.len() >= 2);
            let total: f64 = wall.materials.iter().map(|m| m.share).sum();
            assert!((total - 1.0).abs() < 1e-9, "{total}");
            assert!(wall.materials.iter().any(|m| m.name == "Gypsum board" || m.name == "Siding"));
            assert!(wall.storey.contains("Level"));
            let settings = read_settings_ifc(&mut w).unwrap();
            assert_eq!(settings.modules, vec!["a1a3"]);
            assert!((settings.floor_area - 0.0).abs() < 1e-9);
            let fa = floor_area_of_ifc(&mut w).unwrap();
            assert!(fa > 0.0, "{fa}");
            let items = read_elements(&mut w, false).unwrap();
            assert!(items.iter().any(|i| i.guid == wall_guid && i.qsource == "qto"));
        }
        {
            let mut w = W::new(&mut ed.api).unwrap();
            w.begin();
            let row = serde_json::json!({"id":"concrete","match":"concrete","basis":"m3","a1a3":250,"source":"my EPD list","checked":true});
            let proj = set_carbon_settings_op(&mut w, Some(&[row]), Some(&["a3".to_string(), "a4".to_string()]), Some(40.0)).unwrap();
            assert!(proj > 0.0);
            let s = read_settings_ifc(&mut w).unwrap();
            assert_eq!(s.modules, vec!["a4"]);
            assert_eq!(s.floor_area, 40.0);
            assert_eq!(s.rows.iter().find(|r| r.id == "concrete").map(|r| r.a1a3), Some(250.0));
            assert_eq!(
                set_carbon_settings_op(&mut w, Some(&[serde_json::json!({"id":"Bad Id!"})]), None, None).unwrap_err(),
                "carbon.err.row.bad-id"
            );
            let id = set_element_factor_op(&mut w, wall_guid, "brick").unwrap();
            assert!(id > 0.0);
            let ps = w.read_pset(id, PSET_ELEMENT).unwrap().unwrap();
            assert_eq!(ps.get("FactorId").map(|p| p.string()), Some("brick".to_string()));
            assert_eq!(set_element_factor_op(&mut w, "not-a-guid", "x").unwrap_err(), "carbon.err.none");
        }
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
