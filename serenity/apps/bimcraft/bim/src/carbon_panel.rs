//! carbon-ui.js — the pure state/command half of the Carbon pane (0.14.0 `app/carbon-ui.js`): load the project's factor
//! table and settings, run Check (calcCarbonModel + the status line), merge an imported CSV/JSON table over the rows
//! (`edited`/`yours` origins), clean the rows for saving (starter rows are not saved), and the three exports. The pane's
//! DOM/egui shell and the Problems posting are outside cc-bim.

#![allow(clippy::arithmetic_side_effects)]

use serde_json::Value as J;

use crate::api::R;
use crate::carbon::carbon_csv;
use crate::carbon_factors::{Row, merge_table, read_table_csv, read_table_json, row_value, table_csv, table_json};
use crate::carbon_ifc::{calc_carbon_model_ifc, read_settings_ifc};
use crate::carbon_model::CarbonModel;
use crate::draw::writer::W;

/// The pane's state as `load()` builds it: the merged rows, the counted modules and the typed floor area.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarbonState {
    pub rows: Vec<Row>,
    pub modules: Vec<String>,
    pub floor: f64,
}

/// `load()`: the project settings (`readSettings`), starter rows plus the person's rows, modules and typed floor area.
pub fn load_state(w: &mut W) -> R<CarbonState> {
    let s = read_settings_ifc(w)?;
    Ok(CarbonState { rows: s.rows, modules: s.modules.iter().map(|m| (*m).to_string()).collect(), floor: s.floor_area })
}

/// The pane's Check command result: the model plus the status line key (`carbon.err.failed` on no elements; counts otherwise).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarbonCheck {
    pub model: CarbonModel,
    pub said: String,
}

/// Check: `calcCarbonModel` with the pane's modules/floor and filtered rows. With nothing to count, `said` is
/// `carbon.err.failed` and there are no problems.
pub fn carbon_check(w: &mut W, modules: Option<&[&str]>, floor: Option<f64>, rows: Option<&[Row]>, geometry: bool) -> R<CarbonCheck> {
    let modules_s: Option<Vec<&str>> = modules.map(|m| m.to_vec());
    let r = calc_carbon_model_ifc(w, modules_s.as_deref(), floor, rows, geometry, None)?;
    if !r.ok {
        return Ok(CarbonCheck { model: r, said: "carbon.err.failed".into() });
    }
    let res = r.res.as_ref();
    let mut said = String::new();
    if let Some(res) = res {
        if !res.unmatched.is_empty() {
            said.push_str(&format!("carbon.unmatched:{}", res.unmatched.len()));
        }
        if !res.missing.is_empty() {
            if !said.is_empty() {
                said.push(' ');
            }
            said.push_str(&format!("carbon.missing:{}", res.missing.len()));
        }
    }
    Ok(CarbonCheck { model: r, said })
}

/// `add a row`: the new editable row the pane inserts (`origin: yours`).
pub fn new_row(id: &str) -> Row {
    Row {
        id: id.to_string(),
        match_: vec!["material".into()],
        classes: Vec::new(),
        basis: "kg".into(),
        density: Some(1000.0),
        a1a3: 1.0,
        a4: None,
        a5: None,
        source: "yours".into(),
        checked: false,
        note: String::new(),
        origin: Some("yours".into()),
    }
}

/// The pane's import: the same id replaces in place and becomes `edited`; a new id is appended as `yours`.
pub fn merge_imported(current: &[Row], imported: &[Row]) -> Vec<Row> {
    let mut out = current.to_vec();
    for r in imported {
        if let Some(e) = out.iter_mut().find(|x| x.id == r.id) {
            *e = Row { origin: Some("edited".into()), ..r.clone() };
        } else {
            out.push(Row { origin: Some("yours".into()), ..r.clone() });
        }
    }
    out
}

/// `carbon.save`'s row filter: the starter rows are not written; the person's/edited rows are (cleanRow runs on the write).
pub fn rows_for_save(rows: &[Row]) -> Vec<J> {
    rows.iter().filter(|r| r.origin.as_deref() != Some("starter")).map(|r| row_value(r, false)).collect()
}

/// The pane's import command: JSON when the text starts with `{` or `[`, else CSV; rows with errors are refused with the
/// first error code (`line N` for CSV), imported rows merge over the current ones. Returns (new rows, imported count, said).
pub fn import_table(current: &[Row], text: &str) -> (Vec<Row>, usize, String) {
    let t = text.trim();
    let json = t.starts_with('{') || t.starts_with('[');
    let (rows, errors): (Vec<Row>, Vec<String>) = if json {
        let r = read_table_json(text);
        (r.rows, r.errors.into_iter().map(|e| e.code).collect())
    } else {
        let r = read_table_csv(text);
        (r.rows, r.errors.into_iter().map(|e| format!("{}@line {}", e.code, e.line)).collect())
    };
    if rows.is_empty() {
        return (current.to_vec(), 0, format!("carbon.err.import:{}", errors.first().map(String::as_str).unwrap_or("empty")));
    }
    let merged = merge_imported(current, &rows);
    let n = rows.len();
    let mut said = format!("carbon.imported:{n}");
    if let Some(e) = errors.first() {
        said.push_str(&format!(" carbon.err.import:{} {e}", errors.len()));
    }
    (merged, n, said)
}

/// The pane's three exports: result CSV, factor table CSV and factor table JSON.
pub fn exports(check: &CarbonCheck, rows: &[Row]) -> (String, String, String) {
    let res_csv = check.model.res.as_ref().map(carbon_csv).unwrap_or_default();
    (res_csv, table_csv(rows), table_json(rows))
}

/// Initial pane rows (`load()` with a model that has no saved table): the starter rows as `readSettings` returns them.
pub fn starter_state() -> CarbonState {
    CarbonState { rows: merge_table(&[]), modules: vec!["a1a3".into()], floor: 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::carbon_factors::starter;
    use crate::draw::editor::Editor;
    use crate::wapi::Api;
    use std::sync::Arc;

    #[test]
    fn panel_state_check_import_and_exports() {
        let st = starter_state();
        assert_eq!(st.rows.len(), starter().len());
        assert_eq!(st.modules, vec!["a1a3"]);
        assert_eq!(st.floor, 0.0);
        let base = starter()[0].clone();
        let imported = vec![
            Row {
                id: "concrete".into(),
                a1a3: 250.0,
                basis: "m3".into(),
                source: "my EPD".into(),
                checked: true,
                origin: None,
                ..base.clone()
            },
            Row { id: "hemp".into(), match_: vec!["hemp".into()], a1a3: -10.0, origin: None, ..base.clone() },
        ];
        let m = merge_imported(&st.rows, &imported);
        assert_eq!(m.len(), st.rows.len() + 1);
        let conc = m.iter().find(|r| r.id == "concrete").unwrap();
        assert_eq!((conc.a1a3, conc.origin.as_deref(), conc.checked), (250.0, Some("edited"), true));
        assert_eq!(m.iter().find(|r| r.id == "hemp").unwrap().origin.as_deref(), Some("yours"));
        let save = rows_for_save(&st.rows);
        assert!(save.is_empty(), "no starter row is saved");
        let save = rows_for_save(&m);
        assert_eq!(save.len(), 2, "only concrete (edited) and hemp (yours)");
        let nr = new_row("new-1");
        assert_eq!((nr.origin.as_deref(), nr.basis.as_str()), (Some("yours"), "kg"));
        let (rows, n, said) = import_table(&st.rows, "id,match,basis,a1a3,density\nconcrete,concrete,m3,250,\n");
        assert_eq!(n, 1);
        assert!(said.starts_with("carbon.imported:1"));
        assert_eq!(rows.iter().find(|r| r.id == "concrete").unwrap().a1a3, 250.0);
        assert_eq!(rows.iter().find(|r| r.id == "concrete").unwrap().origin.as_deref(), Some("edited"));
        let (same, n, said) = import_table(&st.rows, "a,b\n1,2\n");
        assert_eq!(n, 0);
        assert!(said.starts_with("carbon.err.import"));
        assert_eq!(same.len(), st.rows.len());
        let (same, n, said) = import_table(&st.rows, "[{\"id\":\"x\",\"match\":\"steel\",\"basis\":\"m3\",\"a1a3\":5}]");
        assert_eq!(n, 1);
        assert!(said.starts_with("carbon.imported:1"));
        assert_eq!(same.len(), st.rows.len() + 1);

        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let state = load_state(&mut w).unwrap();
        assert_eq!(state.rows.len(), starter().len());
        assert_eq!(state.modules, vec!["a1a3"]);
        let chk = carbon_check(&mut w, Some(&["a1a3"]), Some(40.0), Some(&state.rows), false).unwrap();
        assert!(chk.model.ok);
        assert_eq!(chk.model.floor_area, 40.0);
        assert!(!chk.model.res.as_ref().unwrap().rows.is_empty());
        let (res_csv, table_csv_text, table_json_text) = exports(&chk, &state.rows);
        assert!(res_csv.starts_with("guid,name,class,storey,material,factor,basis"));
        assert!(table_csv_text.starts_with("id,match,classes,basis,density"));
        assert!(table_json_text.contains("\"format\": \"cadcraft-carbon-factors\""));
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
