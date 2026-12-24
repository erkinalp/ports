//! cam-materials.js — cutting materials of the person's own (DOM-free; 0.16 MW.1038), the part slice PAR-003 needs:
//! the record `{name, base, vc (m/min), fzk, fzMin, fzMax (mm/tooth), drillVc (× vc), frk (mm/rev per mm), note}` and its
//! reader [`read_material`] (out of range or no name → None; never a silent fix). The library file and the saved table
//! (`newMaterial`, `exportMaterials`, `readMaterials`, `mergeMaterials`, `savedMaterials`, `saveMaterial`, …) remain
//! for a later slice.

use crate::cam_tools::MATERIALS;
use crate::js;
use crate::jv;
use serde_json::Value;

/// The cutting-material file format (the library half of the module, a later slice).
pub const CUTMAT_FORMAT: &str = "partcraft-cutting-materials";
pub const CUTMAT_VERSION: usize = 1;
pub const CUTMAT_MAX: usize = 200;
pub const CUTMAT_BYTES: usize = 1_000_000;
pub const CUTMAT_KEY: &str = "partcraft.cutmaterials";
/// The numeric fields, in record order, and their ranges.
pub const CUTMAT_NUM_KEYS: [(&str, f64, f64); 6] = [
    ("vc", 1.0, 2000.0),
    ("fzk", 0.0001, 0.1),
    ("fzMin", 0.0005, 2.0),
    ("fzMax", 0.0005, 2.0),
    ("drillVc", 0.05, 2.0),
    ("frk", 0.001, 0.2),
];

fn clean(v: Option<&Value>, n: usize) -> String {
    js::slice16(js::trim(&js::strip_ctrl(&js::str_of(v))), n)
}

/// `readMaterial(j)`: one record, checked (out of range or no name → None).
pub fn read_material(j: Option<&Value>) -> Option<Value> {
    let j = j.filter(|v| v.is_object())?;
    let name = clean(j.get("name"), 60);
    let base = j.get("base").and_then(Value::as_str)?;
    if name.is_empty() || !MATERIALS.iter().any(|m| m.key == base) {
        return None;
    }
    let mut out = jv::obj(vec![("name", name.into()), ("base", base.into())]);
    let mut vals: Vec<(String, f64)> = Vec::new();
    for (k, lo, hi) in CUTMAT_NUM_KEYS {
        let v = j.get(k).and_then(|x| jv::as_num(Some(x))).filter(|x| x.is_finite() && *x >= lo && *x <= hi)?;
        vals.push((k.to_string(), v));
    }
    for (k, v) in &vals {
        jv::set(&mut out, k, jv::num(*v));
    }
    let fz_min = vals.iter().find(|(k, _)| k == "fzMin").map(|(_, v)| *v).unwrap_or(0.0);
    let fz_max = vals.iter().find(|(k, _)| k == "fzMax").map(|(_, v)| *v).unwrap_or(0.0);
    if fz_min > fz_max {
        return None;
    }
    jv::set(&mut out, "note", clean(j.get("note"), 200).into());
    Some(out)
}
