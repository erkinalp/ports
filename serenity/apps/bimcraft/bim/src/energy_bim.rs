//! energy-bim.js's U-value half (the JavaScript 0.14.0 `app/energy-bim.js`): the material conductivity table and
//! `lambdaOf`, the model read `uValues` (Pset_<Class>Common on the element or its type, then material layers with
//! ISO 6946 surface resistances, then the labelled DEFAULT_U), and the `uOp` write of ThermalTransmittance into the
//! element's `Pset_<Class>Common` (removing it when the value is cleared).

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::HashMap;

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::{Row, W};
use crate::energy::{UEntry, default_u, kind_of};
use crate::js::str_num;
use crate::wapi::{JV, P};

/// Thermal conductivity by a keyword in the material's name (W/mK); the more specific first.
pub const LAMBDA: [(&str, f64); 31] = [
    ("mineral wool", 0.035),
    ("glass wool", 0.035),
    ("rock wool", 0.035),
    ("insulation", 0.035),
    ("eps", 0.035),
    ("xps", 0.033),
    ("pir", 0.022),
    ("pur", 0.022),
    ("polyurethane", 0.022),
    ("aerated", 0.15),
    ("aac", 0.15),
    ("brick", 0.77),
    ("concrete", 1.4),
    ("screed", 1.15),
    ("block", 1.13),
    ("stone", 2.3),
    ("plasterboard", 0.25),
    ("plaster", 0.5),
    ("gypsum", 0.25),
    ("timber", 0.13),
    ("wood", 0.13),
    ("plywood", 0.13),
    ("osb", 0.13),
    ("clt", 0.13),
    ("steel", 50.0),
    ("aluminium", 160.0),
    ("aluminum", 160.0),
    ("glass", 1.0),
    ("gravel", 2.0),
    ("membrane", 0.2),
    ("bitumen", 0.2),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lambda {
    pub lambda: Option<f64>,
    pub known: bool,
    pub typed: bool,
}

/// `lambdaOf(name, typed)`: the person's typed value for that exact lowercase name wins, else the keyword table.
pub fn lambda_of(name: &str, typed: &HashMap<String, f64>) -> Lambda {
    let k = name.trim().to_lowercase();
    if let Some(v) = typed.get(&k).copied().filter(|v| *v > 0.0) {
        return Lambda { lambda: Some(v), known: true, typed: true };
    }
    for (w, v) in LAMBDA {
        if k.contains(w) {
            return Lambda { lambda: Some(v), known: true, typed: false };
        }
    }
    Lambda { lambda: None, known: false, typed: false }
}

/// `PSET(cls)`: the common pset of a bounding element class (None for a class with no common set).
pub fn pset_for(cls: &str) -> Option<String> {
    let mut c = cls.strip_prefix("IFC").unwrap_or(cls).to_string();
    for suffix in ["STANDARDCASE", "ELEMENTEDCASE"] {
        if let Some(s) = c.strip_suffix(suffix) {
            c = s.to_string();
        }
    }
    let m = match c.as_str() {
        "WALL" => "Wall",
        "WINDOW" => "Window",
        "DOOR" => "Door",
        "SLAB" => "Slab",
        "ROOF" => "Roof",
        "COVERING" => "Covering",
        "CURTAINWALL" => "CurtainWall",
        "PLATE" => "Plate",
        "MEMBER" => "Member",
        "COLUMN" => "Column",
        "BEAM" => "Beam",
        _ => return None,
    };
    Some(format!("Pset_{m}Common"))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ULayer {
    pub name: String,
    /// metres
    pub d: f64,
    pub lambda: Option<f64>,
    pub known: bool,
    pub typed: bool,
    pub r: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UWork {
    pub rsi: Option<f64>,
    pub rse: Option<f64>,
    /// "side" | "up" | "down" (None when the U did not come from layers)
    pub flow: Option<&'static str>,
    pub layers: Vec<ULayer>,
    pub r_total: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UValue {
    pub id: Id,
    pub cls: String,
    pub kind: &'static str,
    pub u: f64,
    /// "ifc" | "ifc-type" | "layers" | "default"
    pub source: &'static str,
    pub set: Option<String>,
    pub shared: usize,
    pub layers: Option<Vec<ULayer>>,
    pub work: UWork,
    pub name: String,
}

impl UValue {
    /// The U map `energy::loads` takes (keyed by the express id as a string).
    pub fn to_entry(&self) -> (String, UEntry) {
        (crate::js::num_str(self.id), UEntry { u: self.u, source: self.source })
    }
}

fn pstr(v: &JV) -> String {
    if v.truthy() { v.val().string() } else { String::new() }
}

fn surface(kind: &str) -> (f64, f64, &'static str) {
    match kind {
        "roof" => (0.10, 0.04, "up"),
        "floor" => (0.17, 0.04, "down"),
        _ => (0.13, 0.04, "side"),
    }
}

/// `uValues(W, api, mid, idList, { lambdas })` over the model writer.
pub fn u_values_ifc(w: &mut W, id_list: &[Id], lambdas: &HashMap<String, f64>) -> R<Vec<UValue>> {
    let mm = w.unit_mm / 1000.0;
    let mut type_of: HashMap<u64, Id> = HashMap::new();
    for rid in w.api.ids("IFCRELDEFINESBYTYPE", false) {
        if let Some(r) = w.line(rid)?
            && let Some(t) = r.a("RelatingType").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                type_of.insert(h as u64, t);
            }
        }
    }
    let mut mats: HashMap<u64, Id> = HashMap::new();
    for rid in w.api.ids("IFCRELASSOCIATESMATERIAL", false) {
        if let Some(r) = w.line(rid)?
            && let Some(m) = r.a("RelatingMaterial").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                mats.insert(h as u64, m);
            }
        }
    }
    let mut set_use: HashMap<u64, usize> = HashMap::new();
    for rid in w.api.ids("IFCRELDEFINESBYPROPERTIES", false) {
        if let Some(r) = w.line(rid)?
            && let Some(d) = r.a("RelatingPropertyDefinition").href()
        {
            *set_use.entry(d as u64).or_insert(0) += r.a("RelatedObjects").hrefs().len();
        }
    }
    let mut out: Vec<UValue> = Vec::new();
    for &id in id_list {
        let Some(l) = w.line(id)? else { continue };
        let cls = l.class.to_uppercase();
        let pset = pset_for(&cls);
        let kind = kind_of(&cls, &pstr(l.a("PredefinedType")));
        let mut u: Option<f64> = None;
        let mut source: &'static str = "default";
        let mut shared = 1usize;
        let mut layers_out: Option<Vec<ULayer>> = None;
        let mut work_out: Option<UWork> = None;
        if let Some(pset) = &pset {
            let d = w.def_named(id, pset)?;
            let own = if d.is_some() { w.read_pset(id, pset)? } else { None };
            if let Some(v) = own.as_ref().and_then(|m| m.get("ThermalTransmittance")).map(|p| p.number()).filter(|v| *v > 0.0) {
                u = Some(v);
                source = "ifc";
                shared = d.as_ref().and_then(|(def, _, _)| set_use.get(&(*def as u64)).copied()).unwrap_or(1);
            } else if let Some(ty) = type_of.get(&(id as u64)).copied()
                && let Some(tl) = w.line(ty)?
            {
                for h in tl.a("HasPropertySets").hrefs() {
                    if let Some(ps) = w.line(h)? {
                        if pstr(ps.a("Name")) != *pset {
                            continue;
                        }
                        for q in ps.a("HasProperties").hrefs() {
                            if let Some(p) = w.line(q)? {
                                let nv = p.a("NominalValue").val().number();
                                if pstr(p.a("Name")) == "ThermalTransmittance" && nv > 0.0 {
                                    u = Some(nv);
                                    source = "ifc-type";
                                }
                            }
                        }
                    }
                }
            }
        }
        if u.is_none() {
            let mut m = mats.get(&(id as u64)).copied();
            if m.is_none() {
                m = type_of.get(&(id as u64)).and_then(|t| mats.get(&(*t as u64)).copied());
            }
            if let Some(m) = m
                && let Some(mut ml) = w.line(m)?
            {
                if let Some(ls) = ml.a("ForLayerSet").href()
                    && let Some(l2) = w.line(ls)?
                {
                    ml = l2;
                }
                let hrefs = ml.a("MaterialLayers").hrefs();
                if !hrefs.is_empty() {
                    let mut layers: Vec<ULayer> = Vec::new();
                    for h in hrefs {
                        if let Some(ly) = w.line(h)? {
                            let mut name = String::new();
                            if let Some(matid) = ly.a("Material").href()
                                && let Some(mat) = w.line(matid)?
                            {
                                name = pstr(mat.a("Name"));
                            }
                            if name.is_empty() {
                                name = pstr(ly.a("Name"));
                            }
                            let d = ly.a("LayerThickness").val().number();
                            let d = if d.is_finite() { d * mm } else { 0.0 };
                            let lm = lambda_of(&name, lambdas);
                            let r = lm.lambda.map(|v| d / v);
                            layers.push(ULayer { name, d, lambda: lm.lambda, known: lm.known, typed: lm.typed, r });
                        }
                    }
                    if !layers.is_empty() && layers.iter().all(|x| x.known && x.d > 0.0) {
                        let (rsi, rse, flow) = surface(kind);
                        let r_total = rsi + layers.iter().filter_map(|x| x.r).sum::<f64>() + rse;
                        u = Some(1.0 / r_total);
                        source = "layers";
                        work_out = Some(UWork { rsi: Some(rsi), rse: Some(rse), flow: Some(flow), layers: layers.clone(), r_total });
                        layers_out = Some(layers);
                    }
                }
            }
        }
        let u = u.unwrap_or_else(|| default_u(kind));
        let work = work_out.unwrap_or(UWork { rsi: None, rse: None, flow: None, layers: Vec::new(), r_total: 1.0 / u });
        out.push(UValue { id, cls, kind, u, source, set: pset, shared, layers: layers_out, work, name: pstr(l.a("Name")) });
    }
    Ok(out)
}

/// `uOp(guid, value)`: value None/'' clears ThermalTransmittance; else a U in (0, 20] W/m²K.
/// Returns `Err("energy.err.u" | "energy.err.gone" | "energy.err.kind")`; the writer must have begun a journal.
pub fn u_op(w: &mut W, guid: &str, value: Option<&str>) -> Result<Id, String> {
    let clear = match value {
        None => true,
        Some(s) if s.trim().is_empty() => true,
        Some(_) => false,
    };
    let v = if clear {
        None
    } else {
        let n = str_num(value.unwrap_or("").trim());
        if !(n > 0.0 && n <= 20.0) {
            return Err("energy.err.u".into());
        }
        Some(n)
    };
    let mut id: Option<Id> = None;
    for x in w.api.ids("IFCROOT", true) {
        if let Some(l) = w.line(x).map_err(|e| e.0)?
            && pstr(l.a("GlobalId")) == guid
        {
            id = Some(x);
            break;
        }
    }
    let Some(id) = id else { return Err("energy.err.gone".into()) };
    let cls = w.line(id).map_err(|e| e.0)?.map(|l| l.class.to_uppercase()).unwrap_or_default();
    let Some(pset) = pset_for(&cls) else { return Err("energy.err.kind".into()) };
    if let Some(v) = v {
        let rows: [Row; 1] = [("ThermalTransmittance".into(), "IFCTHERMALTRANSMITTANCEMEASURE".into(), P::Num(v))];
        w.upsert_pset(id, &pset, &rows).map_err(|e| e.0)?;
        return Ok(id);
    }
    let Some((def, _, line)) = w.def_named(id, &pset).map_err(|e| e.0)? else { return Ok(id) };
    let mut keep: Vec<f64> = Vec::new();
    let mut gone: Vec<f64> = Vec::new();
    for h in line.a("HasProperties").hrefs() {
        let name = w.line(h).map_err(|e| e.0)?.map(|p| pstr(p.a("Name"))).unwrap_or_default();
        if name == "ThermalTransmittance" {
            gone.push(h);
        } else {
            keep.push(h);
        }
    }
    if gone.is_empty() {
        return Ok(id);
    }
    if keep.is_empty() {
        w.drop_product(&[def]).map_err(|e| e.0)?;
        for h in gone {
            w.drop_tree(h).map_err(|e| e.0)?;
        }
        return Ok(id);
    }
    let mut ps = w.touch(def).map_err(|e| e.0)?;
    ps.set("HasProperties", JV::L(keep.into_iter().map(JV::H).collect()));
    w.write(&mut ps).map_err(|e| e.0)?;
    for h in gone {
        w.drop_tree(h).map_err(|e| e.0)?;
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::wapi::Api;
    use std::sync::Arc;

    #[test]
    fn lambda_psets_and_house_u_values() {
        let mut typed = HashMap::new();
        typed.insert("my wall".to_string(), 0.2);
        assert_eq!(lambda_of("Mineral wool insulation", &HashMap::new()).lambda, Some(0.035));
        assert_eq!(lambda_of("brick", &HashMap::new()).lambda, Some(0.77));
        assert_eq!(lambda_of("my wall", &typed).lambda, Some(0.2));
        assert_eq!(lambda_of("plasterboard", &HashMap::new()).lambda, Some(0.25));
        assert_eq!(lambda_of("plaster", &HashMap::new()).lambda, Some(0.5));
        assert!(!lambda_of("unobtainium", &HashMap::new()).known);
        assert_eq!(pset_for("IFCWALLSTANDARDCASE").as_deref(), Some("Pset_WallCommon"));
        assert_eq!(pset_for("IFCWINDOW").as_deref(), Some("Pset_WindowCommon"));
        assert_eq!(pset_for("IFCSPACE"), None);
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            let ids = w.api.ids("IFCWALL", false);
            let wall = ids[0];
            let vals = u_values_ifc(&mut w, &[wall], &HashMap::new()).unwrap();
            assert_eq!(vals.len(), 1);
            let v = &vals[0];
            assert_eq!(v.kind, "wall");
            assert!(v.u > 0.0);
            assert!(matches!(v.source, "ifc" | "ifc-type" | "layers" | "default"));
            assert!((v.work.r_total - 1.0 / v.u).abs() < 1e-9);
            if v.source == "layers" {
                assert!(v.layers.as_ref().is_some_and(|l| !l.is_empty()));
                assert!(v.work.flow.is_some());
            }
            let entry = v.to_entry();
            assert_eq!(entry.0, crate::js::num_str(wall));
        }
        {
            let mut w = W::new(&mut ed.api).unwrap();
            let ids = w.api.ids("IFCWALL", false);
            let wall = ids[0];
            let guid = pstr(w.line(wall).unwrap().unwrap().a("GlobalId"));
            w.begin();
            assert_eq!(u_op(&mut w, &guid, Some("25")).unwrap_err(), "energy.err.u");
            assert_eq!(u_op(&mut w, "not-a-guid", Some("0.3")).unwrap_err(), "energy.err.gone");
            let id = u_op(&mut w, &guid, Some("0.25")).unwrap();
            assert_eq!(id, wall);
            let ps = w.read_pset(wall, "Pset_WallCommon").unwrap().unwrap();
            assert_eq!(ps.get("ThermalTransmittance").map(|p| p.number()), Some(0.25));
            let vals = u_values_ifc(&mut w, &[wall], &HashMap::new()).unwrap();
            assert_eq!(vals[0].source, "ifc");
            assert_eq!(vals[0].u, 0.25);
            u_op(&mut w, &guid, None).unwrap();
            let ps = w.read_pset(wall, "Pset_WallCommon").unwrap();
            assert!(ps.as_ref().is_none_or(|m| !m.contains_key("ThermalTransmittance")));
            let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
        }
    }
}
