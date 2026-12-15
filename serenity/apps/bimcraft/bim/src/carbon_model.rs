//! carbon-calc.js — embodied carbon on the open model (0.8 EG.14; the JavaScript 0.14.0 `app/carbon-calc.js`). The IFC
//! reader is the caller's half: this module is the pure model-walk core it feeds — an element record (class, name,
//! storey, Qto quantities, material shares, geometry volume, factor override) becomes a `carbon::Item`; settings and
//! floor areas are read from their pset values; `calc_carbon_model` runs the engine and problems; settings/element
//! factor pset rows are validated and built for the model writer.

#![allow(clippy::arithmetic_side_effects, clippy::too_many_arguments)]

use serde_json::Value as J;

use crate::carbon::{CarbonResult, Item, Part, Problem, calc_carbon, carbon_problems};
use crate::carbon_factors::{Row, clean_row, merge_table, row_value};

pub const PSET_PROJECT: &str = "CadCraft_CarbonFactors";
pub const PSET_ELEMENT: &str = "CadCraft_Carbon";
pub const VOL_NAMES: [&str; 4] = ["NetVolume", "GrossVolume", "Volume", "TotalVolume"];
pub const AREA_NAMES: [&str; 9] = [
    "NetArea",
    "NetSideArea",
    "GrossArea",
    "GrossSideArea",
    "NetFloorArea",
    "GrossFloorArea",
    "GrossFootprintArea",
    "Area",
    "TotalSurfaceArea",
];
pub const LEN_NAMES: [&str; 3] = ["Length", "NetLength", "GrossLength"];

/// `meshVolume(positions, indices, unitMm)`: unsigned volume of a closed triangle mesh (signed tetrahedra), file units.
pub fn mesh_volume(positions: &[f64], indices: &[usize], unit_mm: f64) -> f64 {
    let mut v = 0.0;
    let mut i = 0usize;
    while i + 2 < indices.len() {
        let (Some(&ia), Some(&ib), Some(&ic)) = (indices.get(i), indices.get(i + 1), indices.get(i + 2)) else { break };
        let (Some(&x0), Some(&y0), Some(&z0)) = (positions.get(ia * 3), positions.get(ia * 3 + 1), positions.get(ia * 3 + 2)) else {
            i += 3;
            continue;
        };
        let (Some(&x1), Some(&y1), Some(&z1)) = (positions.get(ib * 3), positions.get(ib * 3 + 1), positions.get(ib * 3 + 2)) else {
            i += 3;
            continue;
        };
        let (Some(&x2), Some(&y2), Some(&z2)) = (positions.get(ic * 3), positions.get(ic * 3 + 1), positions.get(ic * 3 + 2)) else {
            i += 3;
            continue;
        };
        v += x0 * (y1 * z2 - z1 * y2) - y0 * (x1 * z2 - z1 * x2) + z0 * (x1 * y2 - y1 * x2);
        i += 3;
    }
    let k = unit_mm / 1000.0;
    v.abs() / 6.0 * k * k * k
}

/// The first positive finite value of a named quantity, in the order the names are tried.
pub fn first_positive(qto: &[(String, f64)], names: &[&str]) -> Option<f64> {
    for n in names {
        if let Some((_, v)) = qto.iter().find(|(k, _)| k == n)
            && v.is_finite()
            && *v > 0.0
        {
            return Some(*v);
        }
    }
    None
}

/// A material of an element and its share of the volume (0..1).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaterialShare {
    pub name: String,
    pub share: f64,
}

/// One element as the IFC reader gives it (the caller has already resolved its type material, storey and parents).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ElementRecord {
    pub id: String,
    pub guid: String,
    pub cls: String,
    pub name: String,
    pub storey: String,
    pub qto: Vec<(String, f64)>,
    pub materials: Vec<MaterialShare>,
    /// volume of the closed mesh in m³ when the element has no volume Qto (and geometry is on)
    pub geometry_volume: Option<f64>,
    pub factor_id: Option<String>,
    /// the element is the parent of an assembly (skipped unless it has its own Qto volume)
    pub is_parent: bool,
}

fn skipped_class(cls: &str) -> bool {
    regex::Regex::new(r"^IFC(OPENINGELEMENT|OPENINGSTANDARDCASE|VIRTUALELEMENT|ANNOTATION|GRID|SPACE|SITE|BUILDINGSTOREY|BUILDING)$")
        .is_ok_and(|rx| rx.is_match(cls))
}

/// `readElements(w, { geometry })`'s per-element core: an ElementRecord becomes a carbon Item (or None when skipped).
pub fn element_item(e: &ElementRecord, geometry: bool) -> Option<Item> {
    if skipped_class(&e.cls) {
        return None;
    }
    let q_vol = first_positive(&e.qto, &VOL_NAMES);
    if e.is_parent && q_vol.is_none() {
        return None;
    }
    let mut volume = q_vol;
    let mut qsource = "qto";
    if volume.is_none()
        && geometry
        && let Some(g) = e.geometry_volume.filter(|g| g.is_finite())
        && g > 0.0
    {
        volume = Some(g);
        qsource = "geometry";
    }
    if volume.is_none() {
        qsource = "none";
    }
    let area = first_positive(&e.qto, &AREA_NAMES);
    let length = first_positive(&e.qto, &LEN_NAMES);
    let mats = if e.materials.is_empty() { vec![MaterialShare { name: String::new(), share: 1.0 }] } else { e.materials.clone() };
    let parts = mats
        .iter()
        .map(|m| Part { material: m.name.clone(), volume: volume.map(|v| v * m.share), area, length, count: Some(1.0), mass: None })
        .collect();
    Some(Item {
        guid: e.guid.clone(),
        cls: e.cls.clone(),
        name: e.name.clone(),
        storey: e.storey.clone(),
        parts,
        factor_id: e.factor_id.clone().filter(|s| !s.is_empty()),
        qsource: qsource.to_string(),
    })
}

/// `readElements(w, { geometry })` over records (the IFC traversal supplies the records in model order).
pub fn read_elements(records: &[ElementRecord], geometry: bool) -> Vec<Item> {
    records.iter().filter_map(|e| element_item(e, geometry)).collect()
}

/// Settings read from `CadCraft_CarbonFactors` on the project: rows (starter + user), the user rows, modules, floor area.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PsetSettings {
    pub rows: Vec<Row>,
    pub user: Vec<J>,
    pub modules: Vec<&'static str>,
    pub floor_area: f64,
}

fn clean_modules(text: Option<&str>) -> Vec<&'static str> {
    let raw = text.filter(|s| !s.is_empty()).unwrap_or("a1a3");
    let out: Vec<&'static str> = raw
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter_map(|m| match m.as_str() {
            "a1a3" => Some("a1a3"),
            "a4" => Some("a4"),
            "a5" => Some("a5"),
            _ => None,
        })
        .collect();
    if out.is_empty() { vec!["a1a3"] } else { out }
}

/// `readSettings(w)`'s pset text half: Table (JSON array of user rows), Modules, FloorArea.
pub fn read_settings(table: Option<&str>, modules: Option<&str>, floor_area: Option<f64>) -> PsetSettings {
    let mut user: Vec<J> = Vec::new();
    if let Some(t) = table
        && let Ok(j) = serde_json::from_str::<J>(t)
        && let Some(a) = j.as_array()
    {
        user = a.clone();
    }
    PsetSettings {
        rows: merge_table(&user),
        user,
        modules: clean_modules(modules),
        floor_area: floor_area.filter(|f| f.is_finite() && *f > 0.0).unwrap_or(0.0),
    }
}

/// One IfcSpace's floor quantities and one slab's quantities for `floorAreaOf`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceArea {
    pub qto: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlabArea {
    pub predefined_type: String,
    pub qto: Vec<(String, f64)>,
}

/// `floorAreaOf(w)`: IfcSpace net/gross floor areas, else floor/base slabs' area; 0 when neither.
pub fn floor_area_of(spaces: &[SpaceArea], slabs: &[SlabArea]) -> f64 {
    let mut sum = 0.0;
    for s in spaces {
        if let Some(a) = first_positive(&s.qto, &["NetFloorArea", "GrossFloorArea"]) {
            sum += a;
        }
    }
    if sum > 0.0 {
        return sum;
    }
    let floor_rx = regex::Regex::new(r"^(FLOOR|BASESLAB)$").ok();
    for s in slabs {
        if !floor_rx.as_ref().is_some_and(|rx| rx.is_match(&s.predefined_type)) {
            continue;
        }
        if let Some(a) = first_positive(&s.qto, &["GrossArea", "NetArea", "GrossFootprintArea", "Area"]) {
            sum += a;
        }
    }
    sum
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarbonModel {
    pub ok: bool,
    pub key: Option<&'static str>,
    pub res: Option<CarbonResult>,
    pub items: Vec<Item>,
    pub rows: Vec<Row>,
    pub floor_area: f64,
    pub problems: Vec<Problem>,
}

/// `calcCarbonModel(w, o)` over element records (items already read when supplied).
pub fn calc_carbon_model(
    records: &[ElementRecord],
    settings: &PsetSettings,
    modules: Option<&[&str]>,
    floor_area_override: Option<f64>,
    rows_override: Option<&[Row]>,
    floor_area_calc: f64,
    geometry: bool,
    items_override: Option<&[Item]>,
) -> CarbonModel {
    let items: Vec<Item> = items_override.map(|i| i.to_vec()).unwrap_or_else(|| read_elements(records, geometry));
    if items.is_empty() {
        return CarbonModel { ok: false, key: Some("carbon.noelements"), ..CarbonModel::default() };
    }
    let rows = rows_override.map(|r| r.to_vec()).unwrap_or_else(|| settings.rows.clone());
    let floor_area = if floor_area_override.is_some_and(|f| f > 0.0) {
        floor_area_override.unwrap_or(0.0)
    } else if settings.floor_area > 0.0 {
        settings.floor_area
    } else {
        floor_area_calc
    };
    let modules = modules.unwrap_or(&settings.modules);
    let res = calc_carbon(&items, &rows, modules, floor_area);
    let problems = carbon_problems(&res);
    CarbonModel { ok: true, key: None, res: Some(res), items, rows, floor_area, problems }
}

/// The `setCarbonSettings` validation/pset-row half: clean rows (first error code refused), modules filtered, floor area
/// non-negative. Rows are (Name, IFC type, value) for the project's `CadCraft_CarbonFactors` pset.
pub fn set_carbon_settings(
    rows: Option<&[J]>,
    modules: Option<&[String]>,
    floor_area: Option<f64>,
) -> Result<Vec<(&'static str, &'static str, String)>, String> {
    let mut out: Vec<(&'static str, &'static str, String)> = Vec::new();
    if let Some(rows) = rows {
        let mut clean: Vec<Row> = Vec::new();
        for r in rows {
            let (c, errs) = clean_row(r);
            let Some(c) = c else { return Err(format!("carbon.err.row.{}", errs.first().map(String::as_str).unwrap_or("row"))) };
            if clean.iter().any(|x| x.id == c.id) {
                return Err("carbon.err.duplicate".into());
            }
            clean.push(c);
        }
        let values: Vec<J> = clean.iter().map(|r| row_value(r, false)).collect();
        out.push(("Table", "IFCTEXT", serde_json::to_string(&values).unwrap_or_default()));
    }
    if let Some(modules) = modules {
        let filtered: Vec<&str> = modules.iter().map(|s| s.as_str()).filter(|m| matches!(*m, "a1a3" | "a4" | "a5")).collect();
        let joined = if filtered.is_empty() { "a1a3".to_string() } else { filtered.join(",") };
        out.push(("Modules", "IFCLABEL", joined));
    }
    if let Some(fa) = floor_area {
        let v = if fa.is_finite() && fa != 0.0 { if fa > 0.0 { fa } else { 0.0 } } else { 0.0 };
        out.push(("FloorArea", "IFCREAL", crate::js::num_str(v)));
    }
    Ok(out)
}

/// `setElementFactor(guid, id)`'s pset row: FactorId (IfcLabel) in `CadCraft_Carbon` (an empty id clears it).
pub fn element_factor_pset(factor_id: &str) -> [(&'static str, &'static str, String); 1] {
    [("FactorId", "IFCLABEL", factor_id.to_string())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9, "{a} != {b}");
    }

    #[test]
    fn mesh_settings_and_model_calc() {
        let p = vec![
            0.0, 0.0, 0.0, 2000.0, 0.0, 0.0, 2000.0, 2000.0, 0.0, 0.0, 2000.0, 0.0, 0.0, 0.0, 2000.0, 2000.0, 0.0, 2000.0, 2000.0, 2000.0,
            2000.0, 0.0, 2000.0, 2000.0,
        ];
        let i = vec![0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7];
        assert_eq!(mesh_volume(&p, &i, 1000.0), 8_000_000_000.0);
        let user = r#"[{"id":"concrete","match":"concrete","basis":"m3","a1a3":250,"source":"my EPD list","checked":true}]"#;
        let s = read_settings(Some(user), Some("a1a3, a4"), Some(40.0));
        assert_eq!(s.modules, vec!["a1a3", "a4"]);
        assert_eq!(s.floor_area, 40.0);
        assert_eq!(s.user.len(), 1);
        assert_eq!(s.rows.iter().find(|r| r.id == "concrete").map(|r| r.a1a3), Some(250.0));
        let s2 = read_settings(Some("not json"), Some("x"), Some(-2.0));
        assert_eq!(s2.modules, vec!["a1a3"]);
        assert_eq!(s2.floor_area, 0.0);
        assert!(s2.user.is_empty());

        let elems = vec![
            ElementRecord {
                id: "1".into(),
                guid: "g1".into(),
                cls: "IFCSLAB".into(),
                name: "Slab".into(),
                storey: "Level 1".into(),
                qto: vec![("NetVolume".into(), 10.0)],
                materials: vec![MaterialShare { name: "Concrete".into(), share: 1.0 }],
                geometry_volume: None,
                factor_id: None,
                is_parent: false,
            },
            ElementRecord {
                id: "2".into(),
                guid: "g2".into(),
                cls: "IFCOPENINGELEMENT".into(),
                name: "Hole".into(),
                ..ElementRecord::default()
            },
            ElementRecord {
                id: "3".into(),
                guid: "g3".into(),
                cls: "IFCSPACE".into(),
                name: "Room".into(),
                qto: vec![("GrossFloorArea".into(), 40.0)],
                ..ElementRecord::default()
            },
        ];
        let items = read_elements(&elems, true);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].guid, "g1");
        assert_eq!(items[0].qsource, "qto");
        assert_eq!(items[0].parts[0].volume, Some(10.0));
        let m = calc_carbon_model(&elems, &s, Some(&["a1a3"]), None, None, 0.0, true, None);
        assert!(m.ok);
        let res = m.res.unwrap();
        assert_eq!(res.rows.len(), 1);
        near(res.totals.total, 2500.0);
        near(res.totals.mass, 0.0);
        assert_eq!(m.floor_area, 40.0);
        let none = calc_carbon_model(
            &[ElementRecord { cls: "IFCSPACE".into(), ..ElementRecord::default() }],
            &s,
            None,
            None,
            None,
            0.0,
            true,
            None,
        );
        assert!(!none.ok);
        assert_eq!(none.key, Some("carbon.noelements"));
        near(floor_area_of(&[SpaceArea { qto: vec![("NetFloorArea".into(), 12.0)] }], &[]), 12.0);
        let slabs = vec![
            SlabArea { predefined_type: "FLOOR".into(), qto: vec![("GrossArea".into(), 30.0)] },
            SlabArea { predefined_type: "ROOF".into(), qto: vec![("GrossArea".into(), 99.0)] },
        ];
        near(floor_area_of(&[], &slabs), 30.0);
        let pset = set_carbon_settings(
            Some(&[serde_json::json!({"id":"x","match":"steel","basis":"m3","a1a3":5})]),
            Some(&["A1A3".to_string(), "a4".to_string()]),
            Some(-3.0),
        )
        .unwrap();
        assert_eq!(pset.iter().map(|r| r.0).collect::<Vec<_>>(), vec!["Table", "Modules", "FloorArea"]);
        assert_eq!(pset[1].2, "a4");
        assert_eq!(pset[2].2, "0");
        assert_eq!(set_carbon_settings(Some(&[serde_json::json!({"id":"Bad Id!"})]), None, None).unwrap_err(), "carbon.err.row.bad-id");
        let dup = serde_json::json!({"id":"x","match":"steel","basis":"m3","a1a3":5});
        assert_eq!(set_carbon_settings(Some(&[dup.clone(), dup]), None, None).unwrap_err(), "carbon.err.duplicate");
        assert_eq!(element_factor_pset("brick")[0].0, "FactorId");
    }
}
