//! `modeltakeoff/read.js` — the pure helpers of the model read (0.11 MT.1). The full `readModel(WebIFC, bytes, …)` is not
//! ported as JS: this host reads IFC through the workspace's shared Rust reader `lib/io-ifc` (cc_io_ifc), the one BimCraft
//! and DetailCraft already use (see the plan's K.8 direction note); the element loop lands in a later slice.
//!
//!   MESH_BUDGET = 1500000      triangles kept for drawing (24 bytes a vertex): past this the rest keep only their box
//!   box_mesh(b [x0, y0, z0, x1, y1, z1]) → { v (24 × x y z nx ny nz), i (36 indices) }   a box as a mesh with face normals
//!   linear_class(cls) → true for classes measured along their own long axis (beam, column, member, pile, railing, pipe
//!     segment, duct segment, cable segment, cable carrier segment, flow segment, reinforcing bar, tendon)
//!
//! The JS returns Float32Arrays: the numbers here are rounded to f32 and kept as numbers.

use std::collections::{HashMap, HashSet};

use cc_io_ifc::geo::bool_ops::{ManifoldOps, SolidOps};
use cc_io_ifc::geo::geometry::Geometry;
use cc_io_ifc::geo::math::{I4, M4, mul, scaling, translation};
use cc_io_ifc::model::{Id, IfcFile, id_key};
use cc_io_ifc::value::Value as IfcValue;
use serde_json::{Map, Value, json};

use crate::jv;
use crate::model_measure::Measure;
use crate::model_rows::group_of;

pub const MESH_BUDGET: f64 = 1_500_000.0;

fn f32r(x: f64) -> f64 {
    (x as f32) as f64
}

/// `boxMesh(b)`: a box `[x0, y0, z0, x1, y1, z1]` as a mesh with face normals.
pub fn box_mesh(b: &[f64]) -> Value {
    let g = |i: usize| b.get(i).copied().unwrap_or(0.0);
    let (x0, y0, z0, x1, y1, z1) = (g(0), g(1), g(2), g(3), g(4), g(5));
    let faces: [[[f64; 3]; 4]; 6] = [
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
        [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
        [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
    ];
    let normals: [[f64; 3]; 6] = [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0]];
    let mut v: Vec<Value> = Vec::with_capacity(24 * 6);
    let mut i: Vec<Value> = Vec::with_capacity(36);
    for k in 0..6 {
        for j in 0..4 {
            let p = faces[k][j];
            let nn = normals[k];
            for x in [p[0], p[1], p[2], nn[0], nn[1], nn[2]] {
                v.push(Value::from(f32r(x)));
            }
        }
        let k4 = (k * 4) as i64;
        for idx in [k4, k4 + 1, k4 + 2, k4, k4 + 2, k4 + 3] {
            i.push(Value::from(idx));
        }
    }
    json!({ "v": v, "i": i })
}

/// `linearClass(cls)`: classes measured along their own long axis, not along a wall's face in plan.
pub fn linear_class(cls: &str) -> bool {
    [
        "IfcBeam",
        "IfcColumn",
        "IfcMember",
        "IfcPile",
        "IfcRailing",
        "IfcPipeSegment",
        "IfcDuctSegment",
        "IfcCableSegment",
        "IfcCableCarrierSegment",
        "IfcFlowSegment",
        "IfcReinforcingBar",
        "IfcTendon",
    ]
    .iter()
    .any(|p| cls.starts_with(p))
}

/// The box sources the 0.11 read treats as placeholder shapes.
const BOX_SOURCES: [&str; 2] = ["partition_element_record_bbox", "partition_family_instance_turned_box"];

/// Unit prefixes read.js knows (`PREFIX`).
fn prefix_of(p: &str) -> Option<f64> {
    Some(match p {
        "EXA" => 1e18,
        "PETA" => 1e15,
        "TERA" => 1e12,
        "GIGA" => 1e9,
        "MEGA" => 1e6,
        "KILO" => 1e3,
        "HECTO" => 1e2,
        "DECA" => 10.0,
        "DECI" => 0.1,
        "CENTI" => 0.01,
        "MILLI" => 1e-3,
        "MICRO" => 1e-6,
        "NANO" => 1e-9,
        _ => return None,
    })
}

fn js_prefix(p: &str) -> f64 {
    prefix_of(p).unwrap_or(1.0)
}

fn enum_attr<'a>(f: &'a IfcFile<'_>, id: Id, name: &str) -> Option<&'a str> {
    match attr(f, id, name) {
        Some(IfcValue::Enum(e)) => Some(e),
        _ => None,
    }
}

fn attr<'a>(f: &'a IfcFile<'_>, id: Id, name: &str) -> Option<&'a IfcValue> {
    f.attr(id, name).ok().flatten()
}

fn ref_of(v: Option<&IfcValue>) -> Option<Id> {
    match v {
        Some(IfcValue::Ref(r)) => Some(*r),
        _ => None,
    }
}

fn ref_attr(f: &IfcFile<'_>, id: Id, name: &str) -> Option<Id> {
    ref_of(attr(f, id, name))
}

fn refs_of(v: Option<&IfcValue>) -> Vec<Id> {
    match v {
        Some(IfcValue::List(l)) => l.iter().filter_map(IfcValue::as_ref_id).collect(),
        Some(IfcValue::Ref(r)) => vec![*r],
        _ => Vec::new(),
    }
}

/// JS `val(v)` + `num(v)` of read.js: a number (or typed value's number, or numeric string) when finite.
fn num_of(v: Option<&IfcValue>) -> Option<f64> {
    match v? {
        IfcValue::Typed(t) => {
            if matches!(&t.1, IfcValue::Str(s) if s.is_empty()) {
                return None;
            }
            num_of(Some(&t.1))
        }
        IfcValue::Num(n) => n.is_finite().then_some(*n),
        IfcValue::Str(s) => {
            let t = s.lossy();
            if t.is_empty() {
                return None;
            }
            let t = t.trim();
            if t.is_empty() {
                return Some(0.0);
            }
            t.parse::<f64>().ok().filter(|x| x.is_finite())
        }
        IfcValue::Enum(e) => e.parse::<f64>().ok().filter(|x| x.is_finite()),
        IfcValue::Ref(r) => r.is_finite().then_some(*r),
        IfcValue::Null | IfcValue::Derived | IfcValue::Bin(_) | IfcValue::List(_) => None,
    }
}

/// JS `text(v)` of read.js: a trimmed string, the empty string for a missing value.
fn text_of(v: Option<&IfcValue>) -> String {
    let Some(v) = v else { return String::new() };
    match v {
        IfcValue::Typed(t) => text_of(Some(&t.1)),
        IfcValue::Str(s) => s.lossy().trim().to_string(),
        IfcValue::Num(n) => jv::num_str(*n).trim().to_string(),
        IfcValue::Enum(e) => e.trim().to_string(),
        IfcValue::Ref(r) => jv::num_str(*r),
        IfcValue::Bin(b) => b.trim().to_string(),
        IfcValue::Null | IfcValue::Derived | IfcValue::List(_) => String::new(),
    }
}

fn text_attr(f: &IfcFile<'_>, id: Id, name: &str) -> String {
    text_of(attr(f, id, name))
}

/// JS `strOf(v)` of read.js: a string (a typed value's string), trimmed; anything else empty.
fn str_of(v: Option<&IfcValue>) -> String {
    match v {
        Some(IfcValue::Typed(t)) => str_of(Some(&t.1)),
        Some(IfcValue::Str(s)) => s.lossy().trim().to_string(),
        _ => String::new(),
    }
}

fn unit_factor(f: &IfcFile<'_>, u: Id, base: &str, depth: u32) -> Option<f64> {
    if depth > 8 {
        return None;
    }
    match f.ty(u).unwrap_or("") {
        "IFCSIUNIT" => {
            let p = enum_attr(f, u, "Prefix");
            Some(p.filter(|p| !p.is_empty()).map_or(1.0, js_prefix))
        }
        "IFCCONVERSIONBASEDUNIT" | "IFCCONVERSIONBASEDUNITWITHOFFSET" => {
            if let Some(m) = ref_attr(f, u, "ConversionFactor") {
                let v = num_of(attr(f, m, "ValueComponent"));
                let inner = ref_attr(f, m, "UnitComponent").and_then(|uc| unit_factor(f, uc, base, depth.saturating_add(1))).unwrap_or(1.0);
                if let Some(v) = v
                    && v != 0.0
                {
                    return Some(v * inner);
                }
            }
            let n = str_of(attr(f, u, "Name")).to_uppercase();
            if base == "RADIAN" && n.contains("DEGREE") {
                return Some(std::f64::consts::PI / 180.0);
            }
            if n.contains("INCH") {
                return Some(0.0254);
            }
            if n.contains("FOOT") || n.contains("FEET") {
                return Some(0.3048);
            }
            None
        }
        _ => None,
    }
}

/// `unitScales(api, mid)`: SI per file unit for stated lengths, areas and volumes.
fn unit_scales(f: &IfcFile<'_>) -> (f64, f64) {
    let mut area = 1.0;
    let mut volume = 1.0;
    let proj = f.of_type("IFCPROJECT", true).into_iter().next();
    let ua = match proj {
        Some(p) => ref_attr(f, p, "UnitsInContext"),
        None => f.of_type("IFCUNITASSIGNMENT", false).into_iter().next(),
    };
    let Some(ua) = ua else { return (area, volume) };
    let Some(list) = attr(f, ua, "Units").and_then(IfcValue::as_list) else { return (area, volume) };
    for u in list {
        let Some(u) = u.as_ref_id() else { continue };
        let kind = enum_attr(f, u, "UnitType");
        let is_area = kind == Some("AREAUNIT");
        let is_volume = kind == Some("VOLUMEUNIT");
        if !is_area && !is_volume {
            continue;
        }
        let v = if f.ty(u) == Some("IFCSIUNIT") {
            let p = enum_attr(f, u, "Prefix");
            let k = p.filter(|p| !p.is_empty()).map_or(1.0, js_prefix);
            if is_area { k * k } else { k * k * k }
        } else {
            match unit_factor(f, u, "METRE", 0) {
                Some(v) if v != 0.0 => v,
                _ => continue,
            }
        };
        if is_area {
            area = v;
        } else {
            volume = v;
        }
    }
    (area, volume)
}

/// One storey from the spatial tree.
#[derive(Clone, Debug)]
struct Storey {
    id: Id,
    name: String,
    elevation: Option<f64>,
}

fn rel_kids(f: &IfcFile<'_>, id: Id, attr_name: &str, map: &HashMap<u64, Vec<Id>>) -> Result<Vec<Id>, cc_io_ifc::step::StepError> {
    let mut out = Vec::new();
    for &r in map.get(&id_key(id)).map(Vec::as_slice).unwrap_or(&[]) {
        match f.attr(r, attr_name)? {
            Some(IfcValue::List(l)) => {
                for x in l {
                    if let Some(c) = x.as_ref_id() {
                        out.push(c);
                    }
                }
            }
            Some(x) => {
                if let Some(c) = x.as_ref_id() {
                    out.push(c);
                }
            }
            None => {}
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn storey_node(
    f: &IfcFile<'_>,
    id: Id,
    depth: u32,
    seen: &mut HashSet<u64>,
    agg: &HashMap<u64, Vec<Id>>,
    cont: &HashMap<u64, Vec<Id>>,
    storeys: &mut Vec<Storey>,
    storey_of: &mut HashMap<u64, String>,
    here: Option<&str>,
) -> Result<(), cc_io_ifc::step::StepError> {
    let up = f.ty(id).unwrap_or("");
    let ty = if depth == 0 { up.to_string() } else { f.schema.pretty(up).unwrap_or(up).to_string() };
    let is_storey = ty.to_uppercase() == "IFCBUILDINGSTOREY";
    let mut next = here.map(str::to_string);
    if is_storey {
        let n = text_attr(f, id, "Name");
        let n = if !n.is_empty() { n } else { text_attr(f, id, "LongName") };
        let n = if !n.is_empty() { n } else { format!("#{}", jv::num_str(id)) };
        let elevation = num_of(attr(f, id, "Elevation"));
        storeys.push(Storey { id, name: n.clone(), elevation });
        next = Some(n);
    } else if let Some(h) = &here {
        storey_of.insert(id_key(id), (*h).to_string());
    }
    if depth < 64 {
        let mut list = rel_kids(f, id, "RelatedObjects", agg)?;
        list.extend(rel_kids(f, id, "RelatedElements", cont)?);
        for c in list {
            if !seen.contains(&id_key(c)) && f.has(c) {
                seen.insert(id_key(c));
                storey_node(f, c, depth.saturating_add(1), seen, agg, cont, storeys, storey_of, next.as_deref())?;
            }
        }
    }
    Ok(())
}

fn storeys_of(f: &IfcFile<'_>) -> Result<(Vec<Storey>, HashMap<u64, String>), cc_io_ifc::step::StepError> {
    let Some(&proj) = f.of_type("IFCPROJECT", false).first() else { return Ok((Vec::new(), HashMap::new())) };
    let agg = f.inverse("IFCRELAGGREGATES", "RelatingObject")?;
    let cont = f.inverse("IFCRELCONTAINEDINSPATIALSTRUCTURE", "RelatingStructure")?;
    let mut seen = HashSet::new();
    seen.insert(id_key(proj));
    let mut storeys = Vec::new();
    let mut storey_of = HashMap::new();
    storey_node(f, proj, 0, &mut seen, &agg, &cont, &mut storeys, &mut storey_of, None)?;
    storeys.sort_by(|a, b| a.elevation.unwrap_or(0.0).total_cmp(&b.elevation.unwrap_or(0.0)));
    Ok((storeys, storey_of))
}

/// `geo.products({ types: ['IFCSPACE'], exclude: [] })`: the space products, sorted.
fn space_products(f: &IfcFile<'_>) -> Result<Vec<Id>, cc_io_ifc::step::StepError> {
    let s = f.schema;
    let mut out = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for t in s.subtypes("IFCSPACE").iter() {
        if !seen.insert(t) {
            continue;
        }
        for id in f.of_type(t, false) {
            let rep = f.attr(id, "Representation")?;
            let place = f.attr(id, "ObjectPlacement")?;
            if rep.is_some_and(IfcValue::truthy) && place.is_some() {
                out.push(id);
            }
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

/// What an element is made of, from its (or its type's) IfcRelAssociatesMaterial.
fn materials_of(
    f: &IfcFile<'_>,
    assoc: Option<&HashMap<u64, Vec<Id>>>,
    by_type: Option<&HashMap<u64, Vec<Id>>>,
    id: Id,
    length_scale: f64,
) -> (Vec<Value>, Vec<Value>) {
    let mut materials: Vec<String> = Vec::new();
    let mut layers: Vec<Value> = Vec::new();
    fn add_mat(materials: &mut Vec<String>, n: String) {
        if !n.is_empty() && !materials.iter().any(|m| *m == n) {
            materials.push(n);
        }
    }
    fn name_of_mat(f: &IfcFile<'_>, m: Option<Id>) -> String {
        match m {
            Some(mid) if f.ty(mid) == Some("IFCMATERIAL") => str_of(attr(f, mid, "Name")),
            _ => String::new(),
        }
    }
    fn walk(f: &IfcFile<'_>, m: Option<Id>, depth: u32, length_scale: f64, materials: &mut Vec<String>, layers: &mut Vec<Value>) {
        let Some(mid) = m else { return };
        if depth > 6 {
            return;
        }
        match f.ty(mid).unwrap_or("") {
            "IFCMATERIAL" => add_mat(materials, name_of_mat(f, Some(mid))),
            "IFCMATERIALLAYERSETUSAGE" => {
                walk(f, ref_attr(f, mid, "ForLayerSet"), depth.saturating_add(1), length_scale, materials, layers);
            }
            "IFCMATERIALLAYERSET" => {
                for lid in refs_of(attr(f, mid, "MaterialLayers")) {
                    let mat = name_of_mat(f, ref_attr(f, lid, "Material"));
                    let th = num_of(attr(f, lid, "LayerThickness")).unwrap_or(0.0) * length_scale;
                    let name = str_of(attr(f, lid, "Name"));
                    let mut o = Map::new();
                    o.insert("material".into(), Value::String(mat.clone()));
                    o.insert("thickness".into(), jv::n(th));
                    o.insert("name".into(), Value::String(name));
                    layers.push(Value::Object(o));
                    add_mat(materials, mat);
                }
            }
            "IFCMATERIALLAYER" => add_mat(materials, name_of_mat(f, ref_attr(f, mid, "Material"))),
            "IFCMATERIALLIST" => {
                for x in refs_of(attr(f, mid, "Materials")) {
                    walk(f, Some(x), depth.saturating_add(1), length_scale, materials, layers);
                }
            }
            "IFCMATERIALCONSTITUENTSET" => {
                for c in refs_of(attr(f, mid, "MaterialConstituents")) {
                    add_mat(materials, name_of_mat(f, ref_attr(f, c, "Material")));
                }
            }
            "IFCMATERIALPROFILESET" => {
                for c in refs_of(attr(f, mid, "MaterialProfiles")) {
                    add_mat(materials, name_of_mat(f, ref_attr(f, c, "Material")));
                }
            }
            "IFCMATERIALPROFILESETUSAGE" => {
                walk(f, ref_attr(f, mid, "ForProfileSet"), depth.saturating_add(1), length_scale, materials, layers);
            }
            "IFCMATERIALPROFILE" => add_mat(materials, name_of_mat(f, ref_attr(f, mid, "Material"))),
            _ => {}
        }
    }
    let Some(assoc) = assoc else { return (Vec::new(), Vec::new()) };
    let mut owners = vec![id];
    if let Some(by_type) = by_type {
        for &r in by_type.get(&id_key(id)).map(Vec::as_slice).unwrap_or(&[]) {
            if let Some(tid) = ref_attr(f, r, "RelatingType") {
                owners.push(tid);
            }
        }
    }
    for owner in owners {
        for &r in assoc.get(&id_key(owner)).map(Vec::as_slice).unwrap_or(&[]) {
            walk(f, ref_attr(f, r, "RelatingMaterial"), 0, length_scale, &mut materials, &mut layers);
        }
        if !materials.is_empty() {
            break;
        }
    }
    (materials.into_iter().map(Value::String).collect(), layers)
}

/// What the file itself states about an element: property-set flags and quantity values.
#[derive(Default)]
struct Stated {
    length: Option<(usize, f64)>,
    height: Option<(usize, f64)>,
    side: Option<(usize, f64)>,
    plan: Option<(usize, f64)>,
    volume: Option<(usize, f64)>,
    profile: bool,
    is_box: bool,
}

const STATED_RULES: &[(&str, &str, &[&str])] = &[
    ("length", "LengthValue", &["Length"]),
    ("height", "LengthValue", &["Height"]),
    ("side", "AreaValue", &["NetSideArea", "GrossSideArea"]),
    (
        "plan",
        "AreaValue",
        &["NetFloorArea", "NetArea", "NetFootprintArea", "GrossFloorArea", "GrossArea", "GrossFootprintArea", "ProjectedArea"],
    ),
    ("volume", "VolumeValue", &["NetVolume", "GrossVolume"]),
];

fn definition_ids(f: &IfcFile<'_>, rel: Id) -> Vec<Id> {
    match attr(f, rel, "RelatingPropertyDefinition") {
        Some(IfcValue::List(l)) => l.iter().filter_map(IfcValue::as_ref_id).collect(),
        Some(IfcValue::Ref(r)) => vec![*r],
        _ => Vec::new(),
    }
}

fn property_sets(f: &IfcFile<'_>, id: Id, length_scale: f64, area_scale: f64, volume_scale: f64) -> (Stated, Option<f64>, Option<f64>) {
    let mut stated = Stated::default();
    let mut box_flag = false;
    let mut q_width: Option<f64> = None;
    let mut q_height: Option<f64> = None;
    let Ok(rels) = f.inverse("IFCRELDEFINESBYPROPERTIES", "RelatedObjects") else {
        return (stated, q_width, q_height);
    };
    for &r in rels.get(&id_key(id)).map(Vec::as_slice).unwrap_or(&[]) {
        for def in definition_ids(f, r) {
            if let Some(props) = attr(f, def, "HasProperties").and_then(IfcValue::as_list) {
                for p in props {
                    let Some(pid) = p.as_ref_id() else { continue };
                    let name = text_attr(f, pid, "Name");
                    let nominal = text_attr(f, pid, "NominalValue");
                    if name == "BodySource" && BOX_SOURCES.contains(&nominal.as_str()) {
                        box_flag = true;
                    }
                    if name == "ProfileSource" && !nominal.is_empty() {
                        stated.profile = true;
                    }
                }
            }
            if let Some(qs) = attr(f, def, "Quantities").and_then(IfcValue::as_list) {
                for q in qs {
                    let Some(qid) = q.as_ref_id() else { continue };
                    let name = text_attr(f, qid, "Name");
                    if name == "Width"
                        && let Some(v) = num_of(attr(f, qid, "LengthValue")).filter(|v| *v > 0.0)
                    {
                        q_width = Some(v * length_scale);
                    }
                    if name == "Height"
                        && let Some(v) = num_of(attr(f, qid, "LengthValue")).filter(|v| *v > 0.0)
                    {
                        q_height = Some(v * length_scale);
                    }
                    for (kind, field, names) in STATED_RULES {
                        let Some(rank) = names.iter().position(|n| *n == name) else { continue };
                        let Some(raw) = attr(f, qid, field) else { continue };
                        if matches!(raw, IfcValue::Null) {
                            continue;
                        }
                        let Some(v) = num_of(Some(raw)) else { continue };
                        if v < 0.0 {
                            continue;
                        }
                        let scale = match *field {
                            "LengthValue" => length_scale,
                            "AreaValue" => area_scale,
                            "VolumeValue" => volume_scale,
                            _ => 1.0,
                        };
                        let slot = match *kind {
                            "length" => &mut stated.length,
                            "height" => &mut stated.height,
                            "side" => &mut stated.side,
                            "plan" => &mut stated.plan,
                            "volume" => &mut stated.volume,
                            _ => continue,
                        };
                        if slot.is_none_or(|(r, _)| rank < r) {
                            *slot = Some((rank, v * scale));
                        }
                    }
                }
            }
        }
    }
    if box_flag && stated.profile {
        box_flag = false;
    }
    stated.is_box = box_flag;
    (stated, q_width, q_height)
}

/// One clamped vertex set for an IFC mesh: positions and normals as f32, interleaved.
fn interleaved(pos: &[f64], nrm: &[f64]) -> Vec<f64> {
    let n = pos.len() / 3;
    let mut out = Vec::with_capacity(n.saturating_mul(6));
    for i in 0..n {
        for k in 0..3 {
            let x = f32_val(pos.get(i * 3 + k).copied().unwrap_or(0.0));
            out.push(f64::from(x));
        }
        for k in 0..3 {
            let x = f32_val(nrm.get(i * 3 + k).copied().unwrap_or(0.0));
            out.push(f64::from(x));
        }
    }
    out
}

fn f32_val(x: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let v = x as f32;
    v
}

fn hypot3(x: f64, y: f64, z: f64) -> f64 {
    let m = x.abs().max(y.abs()).max(z.abs());
    if m == 0.0 {
        return 0.0;
    }
    let (a, b, c) = (x / m, y / m, z / m);
    m * (a * a + b * b + c * c).sqrt()
}

struct Chunk {
    v: Vec<f64>,
    i: Vec<u32>,
}

/// `placeChunk`: one placed geometry as drawing data; the box always grows, v/i only when the budget keeps it.
fn place_chunk(pos: &[f64], nrm: &[f64], idx: &[u32], m: &M4, bbox: &mut [f64; 6], keep: bool) -> Option<Chunk> {
    let n = pos.len() / 3;
    let mut v = if keep { Vec::with_capacity(n.saturating_mul(6)) } else { Vec::new() };
    for k in 0..n {
        let x = f64::from(f32_val(pos.get(k * 3).copied().unwrap_or(0.0)));
        let y = f64::from(f32_val(pos.get(k * 3 + 1).copied().unwrap_or(0.0)));
        let z = f64::from(f32_val(pos.get(k * 3 + 2).copied().unwrap_or(0.0)));
        let x2 = m[0] * x + m[4] * y + m[8] * z + m[12];
        let y2 = m[1] * x + m[5] * y + m[9] * z + m[13];
        let z2 = m[2] * x + m[6] * y + m[10] * z + m[14];
        if x2 < bbox[0] {
            bbox[0] = x2;
        }
        if y2 < bbox[1] {
            bbox[1] = y2;
        }
        if z2 < bbox[2] {
            bbox[2] = z2;
        }
        if x2 > bbox[3] {
            bbox[3] = x2;
        }
        if y2 > bbox[4] {
            bbox[4] = y2;
        }
        if z2 > bbox[5] {
            bbox[5] = z2;
        }
        if keep {
            let nx = f64::from(f32_val(nrm.get(k * 3).copied().unwrap_or(0.0)));
            let ny = f64::from(f32_val(nrm.get(k * 3 + 1).copied().unwrap_or(0.0)));
            let nz = f64::from(f32_val(nrm.get(k * 3 + 2).copied().unwrap_or(0.0)));
            let nx2 = m[0] * nx + m[4] * ny + m[8] * nz;
            let ny2 = m[1] * nx + m[5] * ny + m[9] * nz;
            let nz2 = m[2] * nx + m[6] * ny + m[10] * nz;
            let l = hypot3(nx2, ny2, nz2);
            let l = if l == 0.0 { 1.0 } else { l };
            for q in [x2, y2, z2, nx2 / l, ny2 / l, nz2 / l] {
                v.push(f64::from(f32_val(q)));
            }
        }
    }
    if keep { Some(Chunk { v, i: idx.to_vec() }) } else { None }
}

fn chunk_value(c: &Chunk) -> Value {
    let mut m = Map::new();
    m.insert("v".into(), Value::Array(c.v.iter().map(|x| jv::n(*x)).collect()));
    m.insert("i".into(), Value::Array(c.i.iter().map(|x| jv::n(f64::from(*x))).collect()));
    Value::Object(m)
}

/// `joinChunks`: an element's chunks as one mesh; none → its box mesh (still seen and clicked).
fn join_chunks(chunks: &[Chunk], bbox: Option<&[f64; 6]>) -> Value {
    if chunks.is_empty() {
        return bbox.map_or(Value::Null, |b| box_mesh(b));
    }
    if chunks.len() == 1 {
        return chunks.first().map_or(Value::Null, chunk_value);
    }
    let mut nv = 0usize;
    let mut ni = 0usize;
    for c in chunks {
        nv = nv.saturating_add(c.v.len());
        ni = ni.saturating_add(c.i.len());
    }
    let mut v = Vec::with_capacity(nv);
    let mut i = Vec::with_capacity(ni);
    let mut ov = 0usize;
    for c in chunks {
        let base = ov / 6;
        v.extend_from_slice(&c.v);
        for x in &c.i {
            i.push(u32::try_from(base).unwrap_or(u32::MAX).saturating_add(*x));
        }
        ov = ov.saturating_add(c.v.len());
    }
    let mut m = Map::new();
    m.insert("v".into(), Value::Array(v.iter().map(|x| jv::n(*x)).collect()));
    m.insert("i".into(), Value::Array(i.iter().map(|x| jv::n(f64::from(*x))).collect()));
    Value::Object(m)
}

fn shape_of<'a>(m: &'a Value, key: &str) -> Option<f64> {
    m.get(key).and_then(Value::as_f64)
}

fn q_entry(stated: Option<(usize, f64)>, shape: Option<f64>, exact: bool, box_flag: bool) -> Value {
    if let Some((_, v)) = stated {
        let mut o = Map::new();
        o.insert("v".into(), jv::n(v));
        o.insert("from".into(), Value::String("file".into()));
        o.insert("exact".into(), Value::Bool(true));
        return Value::Object(o);
    }
    if !box_flag
        && let Some(v) = shape
        && v.is_finite()
        && v > 0.0
    {
        let mut o = Map::new();
        o.insert("v".into(), jv::n(v));
        o.insert("from".into(), Value::String("shape".into()));
        o.insert("exact".into(), Value::Bool(exact));
        return Value::Object(o);
    }
    Value::Null
}

fn class_name(f: &IfcFile<'_>, id: Id) -> String {
    let up = f.ty(id).unwrap_or("");
    f.schema.pretty(up).unwrap_or(up).to_string()
}

fn instance_stripped(name: &str) -> String {
    let b = name.as_bytes();
    let mut i = b.len();
    let mut digits = 0usize;
    while i > 0 && b.get(i - 1).is_some_and(u8::is_ascii_digit) {
        i -= 1;
        digits += 1;
    }
    if digits >= 4 && i > 0 && b.get(i - 1) == Some(&b':') {
        name.get(..i.saturating_sub(1)).unwrap_or(name).to_string()
    } else {
        name.to_string()
    }
}

/// `typeFromNames(elements)` (mutates elements in place).
fn type_from_names(elements: &mut [Map<String, Value>]) {
    let mut bare: Vec<(usize, String)> = Vec::new();
    let mut shared: HashMap<String, usize> = HashMap::new();
    for (i, e) in elements.iter().enumerate() {
        let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
        let name = e.get("name").and_then(Value::as_str).unwrap_or("");
        if ty.is_empty() && !name.is_empty() {
            let stripped = instance_stripped(name);
            let cls = e.get("cls").and_then(Value::as_str).unwrap_or("");
            let key = format!("{cls}\u{1}{stripped}");
            let c = shared.entry(key).or_insert(0);
            *c = c.saturating_add(1);
            bare.push((i, stripped));
        }
    }
    for (i, stripped) in bare {
        let Some(e) = elements.get(i) else { continue };
        let cls = e.get("cls").and_then(Value::as_str).unwrap_or("");
        let key = format!("{cls}\u{1}{stripped}");
        if group_of(cls) == "other" || shared.get(&key).copied().unwrap_or(0) > 1 {
            if let Some(e) = elements.get_mut(i) {
                e.insert("type".into(), Value::String(stripped));
            }
        }
    }
}

/// `readModel(WebIFC, bytes, { keepMesh, meshBudget })` on the workspace's shared IFC reader, with openings cut by
/// the workspace's manifold engine.
pub fn read_model(bytes: &[u8], keep_mesh: bool, mesh_budget: f64) -> Result<Value, String> {
    read_model_with_ops(bytes, &ManifoldOps, keep_mesh, mesh_budget)
}

/// `readModel` with an explicit solid engine (tests run it with [`cc_io_ifc::geo::bool_ops::NoSolidOps`], as a page
/// without manifold-3d does).
pub fn read_model_with_ops(bytes: &[u8], ops: &dyn SolidOps, keep_mesh: bool, mesh_budget: f64) -> Result<Value, String> {
    let f = IfcFile::open(bytes).map_err(|_| "not an IFC file".to_string())?;
    f.parse_all();
    let geo_err = |e: cc_io_ifc::geo::ctx::GeoErr| e.0;
    let mut geo = Geometry::new(&f, ops).map_err(geo_err)?;
    let schema = f.schema_name.to_string();
    let booleans = ops.loaded();
    let length_unit = geo.g.length_unit;
    let length_scale = if length_unit.is_finite() && length_unit != 0.0 { length_unit } else { 1.0 };
    let (area_scale, volume_scale) = unit_scales(&f);
    let mut notes: Vec<Value> = Vec::new();

    let (storeys, storey_of) = match storeys_of(&f) {
        Ok(x) => x,
        Err(_) => {
            notes.push(json!({ "code": "storeys" }));
            (Vec::new(), HashMap::new())
        }
    };

    let project_name = {
        let mut n = String::new();
        if let Some(&p) = f.of_type("IFCPROJECT", false).first() {
            let long = text_attr(&f, p, "LongName");
            n = if !long.is_empty() { long } else { text_attr(&f, p, "Name") };
        }
        n
    };
    let application = {
        let a = f.ix.header.name.clone().unwrap_or_default();
        let mut vals = Vec::new();
        for i in [4usize, 5] {
            let t = text_of(a.get(i));
            if !t.is_empty() && !vals.contains(&t) {
                vals.push(t);
            }
        }
        vals.join(", ")
    };

    let to_yup = |m: &M4| mul(&YUP, &mul(&scaling(length_scale, length_scale, length_scale), m));
    let mut c = I4;
    let main_ids = geo.products().map_err(geo_err)?;
    for &p in &main_ids {
        let pcs = geo.pieces(p).map_err(geo_err)?;
        let Some(first) = pcs.first() else { continue };
        let Some((lo, hi)) = geo.mesh(first.geom).and_then(|m| m.bounds()) else { continue };
        let ctr = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let w = mul(&to_yup(&first.matrix), &translation(ctr[0], ctr[1], ctr[2]));
        c = translation(-w[12], -w[13], -w[14]);
        break;
    }
    let spaces_ids = space_products(&f).unwrap_or_default();

    let by_type = f.inverse("IFCRELDEFINESBYTYPE", "RelatedObjects").ok();
    let assoc = f.inverse("IFCRELASSOCIATESMATERIAL", "RelatedObjects").ok();

    let mut elements: Vec<Map<String, Value>> = Vec::new();
    let mut tris = 0.0f64;
    let mut kept = 0.0f64;
    for id in main_ids.into_iter().chain(spaces_ids) {
        let pcs = geo.pieces(id).map_err(geo_err)?;
        if pcs.is_empty() {
            continue;
        }
        let mut meas = Measure::new();
        let mut chunks: Vec<Chunk> = Vec::new();
        let mut bbox = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in &pcs {
            let Some(mesh) = geo.mesh(p.geom) else { continue };
            let m = mul(&c, &to_yup(&p.matrix));
            let verts = interleaved(&mesh.pos, &mesh.nrm);
            let idx: Vec<i64> = mesh.idx.iter().map(|&x| i64::from(x)).collect();
            meas.add(&verts, 6, &idx, Some(&m));
            let ntris = f64::from(u32::try_from(mesh.idx.len()).unwrap_or(u32::MAX)) / 3.0;
            tris += ntris;
            if keep_mesh {
                let keep = kept + ntris <= mesh_budget;
                if let Some(ch) = place_chunk(&mesh.pos, &mesh.nrm, &mesh.idx, &m, &mut bbox, keep) {
                    chunks.push(ch);
                    kept += ntris;
                }
            }
        }
        let mv = meas.done();
        if mv.is_null() {
            continue;
        }
        let cls = class_name(&f, id);
        let line_name = text_attr(&f, id, "Name");
        let guid = text_attr(&f, id, "GlobalId");
        let mut ty = String::new();
        if let Some(bt) = &by_type {
            for &r in bt.get(&id_key(id)).map(Vec::as_slice).unwrap_or(&[]) {
                let Some(tid) = ref_attr(&f, r, "RelatingType") else { continue };
                if f.has(tid) {
                    ty = text_attr(&f, tid, "Name");
                    break;
                }
            }
        }
        if ty.is_empty() {
            if cls == "IfcSpace" {
                let long = text_attr(&f, id, "LongName");
                ty = if !long.is_empty() { long } else { line_name.clone() };
            } else {
                ty = text_attr(&f, id, "ObjectType");
            }
        }
        let (mut stated, q_width, q_height) = property_sets(&f, id, length_scale, area_scale, volume_scale);
        let box_flag = stated.is_box;

        let shape_len = if linear_class(&cls) { shape_of(&mv, "long") } else { shape_of(&mv, "run") };
        let shape_h = shape_of(&mv, "height");
        let shape_side = shape_of(&mv, "side");
        let side_exact = mv.get("sideExact").and_then(Value::as_bool).unwrap_or(true);
        let shape_plan = shape_of(&mv, "plan");
        let shape_slope = shape_of(&mv, "slope");
        let shape_vol = shape_of(&mv, "volume");
        let mut q = Map::new();
        q.insert("length".into(), q_entry(stated.length.take(), shape_len, true, box_flag));
        q.insert("height".into(), q_entry(stated.height.take(), shape_h, true, box_flag));
        q.insert("side".into(), q_entry(stated.side.take(), shape_side, side_exact, box_flag));
        q.insert("plan".into(), q_entry(stated.plan.take(), shape_plan, true, box_flag));
        q.insert("slope".into(), q_entry(None, shape_slope, true, box_flag));
        q.insert("volume".into(), q_entry(stated.volume.take(), shape_vol, true, box_flag));

        let (materials, layers) = materials_of(&f, assoc.as_deref(), by_type.as_deref(), id, length_scale);
        let mut size = Value::Null;
        if cls == "IfcDoor" || cls == "IfcWindow" {
            let ow = num_of(attr(&f, id, "OverallWidth")).filter(|v| *v > 0.0).map(|v| v * length_scale).or(q_width);
            let oh = num_of(attr(&f, id, "OverallHeight")).filter(|v| *v > 0.0).map(|v| v * length_scale).or(q_height);
            if let (Some(w), Some(h)) = (ow, oh)
                && w != 0.0
                && h != 0.0
            {
                size = json!({ "w": jv::n(w), "h": jv::n(h) });
            }
        }
        let bbox_v = if keep_mesh && bbox[0].is_finite() { Some(bbox) } else { None };
        let bbox_json = bbox_v.map_or(Value::Null, |b| Value::Array(b.iter().map(|x| jv::n(*x)).collect()));
        let mesh = if keep_mesh { join_chunks(&chunks, bbox_v.as_ref()) } else { Value::Null };
        let capped = keep_mesh && chunks.is_empty();
        let open = shape_of(&mv, "open").unwrap_or(0.0);

        let mut e = Map::new();
        e.insert("id".into(), jv::n(id));
        e.insert("guid".into(), Value::String(guid));
        e.insert("cls".into(), Value::String(cls));
        e.insert("name".into(), Value::String(line_name));
        e.insert("type".into(), Value::String(ty));
        e.insert("storey".into(), Value::String(storey_of.get(&id_key(id)).cloned().unwrap_or_default()));
        e.insert("box".into(), Value::Bool(box_flag));
        e.insert("m".into(), mv);
        e.insert("q".into(), Value::Object(q));
        e.insert("open".into(), jv::n(open));
        e.insert("materials".into(), Value::Array(materials));
        e.insert("layers".into(), Value::Array(layers));
        e.insert("size".into(), size);
        e.insert("bbox".into(), bbox_json);
        e.insert("mesh".into(), mesh);
        e.insert("capped".into(), Value::Bool(capped));
        elements.push(e);
    }
    type_from_names(&mut elements);
    let spaces = elements.iter().filter(|e| e.get("cls").and_then(Value::as_str) == Some("IfcSpace")).count();
    let element_values: Vec<Value> = elements.into_iter().map(Value::Object).collect();
    let storey_values: Vec<Value> = storeys
        .iter()
        .map(|s| {
            let mut o = Map::new();
            o.insert("id".into(), jv::n(s.id));
            o.insert("name".into(), Value::String(s.name.clone()));
            o.insert("elevation".into(), s.elevation.map_or(Value::Null, jv::n));
            Value::Object(o)
        })
        .collect();
    let mut project = Map::new();
    project.insert("name".into(), Value::String(project_name));
    project.insert("application".into(), Value::String(application));
    let mut root = Map::new();
    root.insert("schema".into(), Value::String(schema));
    root.insert("booleans".into(), Value::Bool(booleans));
    root.insert("project".into(), Value::Object(project));
    root.insert("storeys".into(), Value::Array(storey_values));
    root.insert("elements".into(), Value::Array(element_values));
    root.insert("spaces".into(), jv::n(f64::from(u32::try_from(spaces).unwrap_or(u32::MAX))));
    root.insert("tris".into(), jv::n(tris));
    root.insert("notes".into(), Value::Array(notes));
    Ok(Value::Object(root))
}

/// The Y-up flip of the engine: IFC (x, y, z) → (x, z, −y).
const YUP: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
