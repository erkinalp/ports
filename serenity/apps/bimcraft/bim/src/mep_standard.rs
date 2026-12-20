//! The model's plumbing standard (`app/mep/standard.js`). DOM-free.
//!
//! "US" (IPC tables, inch sizes) or "Brazil (ABNT)" (NBR 5648 / NBR 5688 PVC, NBR 8160 slopes, DN sizes). It is kept in
//! the model, so everyone editing a file starts runs the same way: `CadCraft_MepProject { PlumbingStandard: 'us' | 'br' }`
//! on the IfcProject (no set = not chosen: a run follows its material).

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::W;
use crate::wapi::P;

/// `PLUMBING_STANDARDS`: the plumbing standards a model may be set to.
pub const PLUMBING_STANDARDS: [&str; 2] = ["us", "br"];
/// The pset on the IfcProject holding the standard.
pub const STANDARD_PSET: &str = "CadCraft_MepProject";

fn project_of(w: &mut W) -> Option<Id> {
    w.ids("IFCPROJECT").first().copied()
}

/// `readModelStandard(w)`: `Some("us")` or `Some("br")` from the project's `CadCraft_MepProject.PlumbingStandard`
/// (lower-cased text of one of the two), or None when the model has no project or has not chosen one.
pub fn read_model_standard(w: &mut W) -> R<Option<&'static str>> {
    let Some(id) = project_of(w) else { return Ok(None) };
    let Some(ps) = w.read_pset(id, STANDARD_PSET)? else { return Ok(None) };
    let v = match ps.get("PlumbingStandard") {
        None | Some(P::Null) | Some(P::Undef) => String::new(),
        Some(p) => p.string().to_lowercase(),
    };
    Ok(PLUMBING_STANDARDS.iter().find(|s| **s == v).copied())
}

/// `saveModelStandard(std)` (the writer given): the standard written on the IfcProject as `PlumbingStandard` (IFCLABEL),
/// an unknown or missing standard clearing it (`''`). `mep.std.err.project` when the model has no IfcProject.
pub fn save_model_standard(w: &mut W, std: Option<&str>) -> R<Id> {
    let Some(id) = project_of(w) else { return Err(crate::api::JsErr("mep.std.err.project".into())) };
    let v = std.filter(|s| PLUMBING_STANDARDS.contains(s)).unwrap_or("");
    w.upsert_pset(id, STANDARD_PSET, &[("PlumbingStandard".to_string(), "IFCLABEL".to_string(), P::s(v))])?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use std::sync::Arc;

    #[test]
    fn model_standard_read_and_save_as_the_js() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        // nothing set yet
        assert_eq!(read_model_standard(&mut w).unwrap(), None);
        let id = save_model_standard(&mut w, Some("br")).unwrap();
        assert_eq!(id, w.ids("IFCPROJECT")[0]);
        assert_eq!(read_model_standard(&mut w).unwrap(), Some("br"));
        assert_eq!(w.read_pset(id, STANDARD_PSET).unwrap().unwrap().get("PlumbingStandard").unwrap().string(), "br");
        save_model_standard(&mut w, Some("us")).unwrap();
        assert_eq!(read_model_standard(&mut w).unwrap(), Some("us"));
        // an unknown standard is cleared; a cleared model has none
        save_model_standard(&mut w, Some("zz")).unwrap();
        assert_eq!(w.read_pset(id, STANDARD_PSET).unwrap().unwrap().get("PlumbingStandard").unwrap().string(), "");
        assert_eq!(read_model_standard(&mut w).unwrap(), None);
        save_model_standard(&mut w, Some("BR")).unwrap(); // not one of the two: cleared
        assert_eq!(read_model_standard(&mut w).unwrap(), None);
        // a value written in another case or as text reads as its standard
        w.upsert_pset(id, STANDARD_PSET, &[("PlumbingStandard".to_string(), "IFCLABEL".to_string(), P::s("BR"))]).unwrap();
        assert_eq!(read_model_standard(&mut w).unwrap(), Some("br"));
    }
}
