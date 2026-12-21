//! The longest flexible duct the model allows (`app/mep/flex.js`). DOM-free.
//!
//! Basis of the default (1.5 m; 5 ft in a file drawn in inches or feet): a limit many project specifications and duct
//! installation guides put on a flexible duct, because a long or sagging one loses much more pressure than rigid duct.
//! It is not a code requirement that BimCraft has checked: codes and specifications differ, so the number is the
//! project's to set. 0 = no warning.
//!
//! `CadCraft_MepFlex { MaxLengthMm }` on the IfcProject (no set = the default).

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::W;
use crate::wapi::P;

/// The pset on the IfcProject holding the limit.
pub const FLEX_PSET: &str = "CadCraft_MepFlex";
/// The default limit in mm for a metric file.
pub const FLEX_MAX_METRIC: f64 = 1500.0;
/// The default limit in mm for a file drawn in inches or feet.
pub const FLEX_MAX_IMPERIAL: f64 = 1524.0;

fn project_of(w: &mut W) -> Option<Id> {
    w.ids("IFCPROJECT").first().copied()
}

/// `flexMax(w)`: the model's flexible duct limit (mm; 0 = off) — the project's `CadCraft_MepFlex.MaxLengthMm` when it is a
/// finite number at least 0 and not empty, else 1524 mm for a file drawn in inches or feet (unit 25.4 or 304.8 mm) and
/// 1500 mm otherwise.
pub fn flex_max(w: &mut W) -> R<f64> {
    let id = project_of(w);
    if let Some(id) = id
        && let Some(ps) = w.read_pset(id, FLEX_PSET)?
        && let Some(v) = ps.get("MaxLengthMm")
    {
        let non_empty = !matches!(v, P::Null | P::Undef) && !(matches!(v, P::Str(_)) && v.string().is_empty());
        let n = v.number();
        if non_empty && n.is_finite() && n >= 0.0 {
            return Ok(n);
        }
    }
    let unit = w.unit_mm;
    Ok(if (unit - 25.4).abs() < 1e-6 || (unit - 304.8).abs() < 1e-6 { FLEX_MAX_IMPERIAL } else { FLEX_MAX_METRIC })
}

/// `saveFlexMax(mm)` (the writer given): the limit written on the IfcProject as `MaxLengthMm` (IFCREAL), rounded and
/// never under 0. `mep.std.err.project` when the model has no IfcProject.
pub fn save_flex_max(w: &mut W, mm: f64) -> R<Id> {
    let Some(id) = project_of(w) else { return Err(crate::api::JsErr("mep.std.err.project".into())) };
    let m = if mm.is_finite() && mm != 0.0 { mm } else { 0.0 };
    let v = crate::js::max(0.0, crate::js::round(m));
    w.upsert_pset(id, FLEX_PSET, &[("MaxLengthMm".to_string(), "IFCREAL".to_string(), P::Num(v))])?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use std::sync::Arc;

    #[test]
    fn flex_max_reads_project_pset_and_defaults_by_unit() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        // no set: the default for the file's units (this sample is in mm)
        assert_eq!(w.unit_mm, 1.0);
        assert_eq!(flex_max(&mut w).unwrap(), FLEX_MAX_METRIC);
        // saved rounded and never under 0
        let id = save_flex_max(&mut w, 2345.4).unwrap();
        assert_eq!(flex_max(&mut w).unwrap(), 2345.0);
        assert_eq!(w.read_pset(id, FLEX_PSET).unwrap().unwrap().get("MaxLengthMm").unwrap().number(), 2345.0);
        save_flex_max(&mut w, -5.0).unwrap();
        assert_eq!(flex_max(&mut w).unwrap(), 0.0); // 0 = off
        save_flex_max(&mut w, f64::NAN).unwrap();
        assert_eq!(flex_max(&mut w).unwrap(), 0.0);
        // a limit written by someone else as text is read when it is a number
        w.upsert_pset(id, FLEX_PSET, &[("MaxLengthMm".to_string(), "IFCREAL".to_string(), P::s("1800"))]).unwrap();
        assert_eq!(flex_max(&mut w).unwrap(), 1800.0);
    }
}
