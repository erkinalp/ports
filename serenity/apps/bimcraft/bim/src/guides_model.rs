//! guides-model.js: where the guide lines are kept (MW.331; the JavaScript 0.14.0 `app/guides-model.js`). ONE property
//! set on the project, `CadCraft_Guides { Guides (JSON text), Format 'cadcraft-guides 1' }`: optional (a file without
//! it opens as it always did, an older build ignores it), cleaned on load (`guides.js` cleanGuides). Not an element
//! and not a drawing: no exporter writes a guide into a sheet, a PDF or a DXF, and the IFC carries them only as this
//! one property set of the project.
//!
//!   read_guide_set(w) → GuideSet { guides, style }    read_guides(w) → [guide]
//!   save_guides(w, list, style) → Saved { id, ids, guides, style }
//!     The style is the file's own colour/dash; omitted, the file's stays. A change of style alone is a change.
//!     Refused when the list is over MAX (`guides.err.many` with n), the project is missing (`guides.err.noproject`)
//!     or nothing changed (`guides.err.same`).

use serde_json::Value as J;

use crate::arch_guides::{DEFAULT_COLOR, DEFAULT_DASH, Guide, MAX, Style, clean_guides, clean_style, guide_to_json};
use crate::draw::writer::{W, row};
use crate::wapi::P;

use cc_io_ifc::model::Id;

pub const GUIDES_PSET: &str = "CadCraft_Guides";
pub const GUIDES_FORMAT: &str = "cadcraft-guides 1";

/// The guides and their style (colour and dash, one for the file).
#[derive(Debug, Clone, PartialEq)]
pub struct GuideSet {
    pub guides: Vec<Guide>,
    pub style: Style,
}

impl Default for GuideSet {
    fn default() -> Self {
        GuideSet { guides: Vec::new(), style: Style { color: DEFAULT_COLOR.to_string(), dash: DEFAULT_DASH.to_string() } }
    }
}

/// A saved guides state: the project id, the ids touched and the cleaned guides and style now stored.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub id: Id,
    pub ids: Vec<Id>,
    pub guides: Vec<Guide>,
    pub style: Style,
}

/// A refusal: a catalog key (`guides.err.*`) and, for `guides.err.many`, `n` (the limit); writer errors carry their text.
#[derive(Debug, Clone, PartialEq)]
pub struct GuideErr {
    pub key: String,
    pub n: Option<usize>,
}

impl GuideErr {
    fn key(key: &'static str) -> Self {
        GuideErr { key: key.to_string(), n: None }
    }
}

fn default_style() -> Style {
    Style { color: DEFAULT_COLOR.to_string(), dash: DEFAULT_DASH.to_string() }
}

fn style_json(s: &Style) -> J {
    let mut o = serde_json::Map::new();
    o.insert("color".into(), J::String(s.color.clone()));
    o.insert("dash".into(), J::String(s.dash.clone()));
    J::Object(o)
}

fn guides_json(g: &[Guide]) -> J {
    J::Array(g.iter().map(guide_to_json).collect())
}

fn text_of(p: &P) -> String {
    p.string()
}

/// The project's IfcProject id, or `None` when the file has none.
fn project_id(w: &W<'_>) -> Option<Id> {
    w.api.ids("IFCPROJECT", false).into_iter().next()
}

/// `readGuideSet(w)`: the guides and their style (a file without a style reads as the default).
pub fn read_guide_set(w: &mut W<'_>) -> crate::api::R<GuideSet> {
    let Some(pid) = project_id(w) else {
        return Ok(GuideSet { guides: Vec::new(), style: default_style() });
    };
    let ps = w.read_pset(pid, GUIDES_PSET)?;
    let mut style = J::Null;
    let mut guides_text: Option<String> = None;
    if let Some(ps) = &ps {
        if let Some(g) = ps.get("Guides") {
            let txt = text_of(g);
            if let Ok(parsed) = serde_json::from_str::<J>(&txt) {
                style = parsed.get("style").cloned().unwrap_or(J::Null);
            }
            if !txt.is_empty() {
                guides_text = Some(txt);
            }
        }
    }
    let guides = match &guides_text {
        Some(t) => clean_guides(&J::String(t.clone())),
        None => Vec::new(),
    };
    Ok(GuideSet { guides, style: clean_style(&style) })
}

/// `readGuides(w)`: the guides kept on the project.
pub fn read_guides(w: &mut W<'_>) -> crate::api::R<Vec<Guide>> {
    Ok(read_guide_set(w)?.guides)
}

/// `saveGuidesOp(list, style)`: clean the list (refuse over MAX with `guides.err.many`), read the current state,
/// keep the file's style unless one is given, refuse an unchanged state (`guides.err.same`), then store the one
/// `CadCraft_Guides` pset on the project: `Guides` JSON text `{format, version, guides, style}` and `Format`.
pub fn save_guides(w: &mut W<'_>, list: &J, style: Option<&J>) -> Result<Saved, GuideErr> {
    let guides = clean_guides(list);
    if let J::Array(a) = list {
        if a.len() > MAX {
            return Err(GuideErr { key: "guides.err.many".to_string(), n: Some(MAX) });
        }
    }
    let Some(pid) = project_id(w) else {
        return Err(GuideErr::key("guides.err.noproject"));
    };
    let cur = read_guide_set(w).map_err(|e| GuideErr { key: e.0, n: None })?;
    let st = match style {
        Some(s) => clean_style(s),
        None => cur.style.clone(),
    };
    let cur_guides_txt = serde_json::to_string(&guides_json(&cur.guides)).unwrap_or_default();
    let new_guides_txt = serde_json::to_string(&guides_json(&guides)).unwrap_or_default();
    let cur_style_txt = serde_json::to_string(&style_json(&cur.style)).unwrap_or_default();
    let new_style_txt = serde_json::to_string(&style_json(&st)).unwrap_or_default();
    if cur_guides_txt == new_guides_txt && cur_style_txt == new_style_txt {
        return Err(GuideErr::key("guides.err.same"));
    }
    let mut root = serde_json::Map::new();
    root.insert("format".into(), J::String("cadcraft-guides".into()));
    root.insert("version".into(), J::from(1));
    root.insert("guides".into(), guides_json(&guides));
    root.insert("style".into(), style_json(&st));
    let json = serde_json::to_string(&J::Object(root)).unwrap_or_default();
    let rows = [row("Guides", "IFCTEXT", P::s(&json)), row("Format", "IFCLABEL", P::s(GUIDES_FORMAT))];
    w.upsert_pset(pid, GUIDES_PSET, &rows).map_err(|e| GuideErr { key: e.0, n: None })?;
    Ok(Saved { id: pid, ids: vec![pid], guides, style: st })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::wapi::Api;
    use std::sync::Arc;

    fn house() -> Editor {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap()
    }

    #[test]
    fn guides_pset_round_trip_and_refusals() {
        // Node oracle text from app/guides.js/guides-model.js cleanGuides + cleanStyle (2026-12-20).
        let oracle = r##"{"format":"cadcraft-guides","version":1,"guides":[{"id":"g1","scope":"level","level":"L","p":[100,200],"d":[1,0]},{"id":"g2","scope":"model","level":"","p":[0,0],"d":[0,1]},{"id":"g3","scope":"view","level":"","p":[5,0],"d":[0,1],"view":"section:S1"}],"style":{"color":"#aabbcc","dash":"dot"}}"##;
        let list: J = serde_json::from_str(
            r#"[{"id":"g1","scope":"level","level":"L","p":[100,200],"d":[1,0]},{"id":"g2","scope":"model","p":[0,0],"d":[0,2]},{"id":"g3","scope":"view","view":"section:S1","p":[5,0],"d":[0,1]}]"#,
        )
        .unwrap();
        let style: J = serde_json::from_str(r##"{"color":"#AABBCC","dash":"dot"}"##).unwrap();
        let mut ed = house();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            // a file without the pset reads as empty with the default style.
            let cur = read_guide_set(&mut w).unwrap();
            assert!(cur.guides.is_empty());
            assert_eq!(cur.style, default_style());
            assert!(read_guides(&mut w).unwrap().is_empty());

            w.begin();
            let saved = save_guides(&mut w, &list, Some(&style)).unwrap();
            assert_eq!(saved.ids, vec![saved.id]);
            assert_eq!(saved.guides.len(), 3);
            assert_eq!(saved.style, Style { color: "#aabbcc".into(), dash: "dot".into() });
            let ps = w.read_pset(saved.id, GUIDES_PSET).unwrap().unwrap();
            assert_eq!(ps.get("Guides").map(text_of).as_deref(), Some(oracle));
            assert_eq!(ps.get("Format").map(text_of).as_deref(), Some(GUIDES_FORMAT));
            // read back the stored state.
            let back = read_guide_set(&mut w).unwrap();
            assert_eq!(back, GuideSet { guides: saved.guides.clone(), style: saved.style.clone() });
            // the same list and style again is refused as unchanged.
            let err = save_guides(&mut w, &list, Some(&style)).unwrap_err();
            assert_eq!((err.key.as_str(), err.n), ("guides.err.same", None));
            // style omitted keeps the file's; a style-only change is saved.
            let err = save_guides(&mut w, &list, None).unwrap_err();
            assert_eq!(err.key, "guides.err.same");
            let st2: J = serde_json::from_str(r##"{"color":"#123456"}"##).unwrap();
            let saved2 = save_guides(&mut w, &list, Some(&st2)).unwrap();
            assert_eq!(saved2.style, Style { color: "#123456".into(), dash: "dash".into() });
            let back2 = read_guide_set(&mut w).unwrap();
            assert_eq!(back2.style.color, "#123456");
            assert_eq!(back2.guides.len(), 3);
            // a list over MAX is refused with n = MAX.
            let big: J = J::Array(
                (0..501).map(|i| serde_json::json!({"id": format!("g{i}"), "scope": "model", "p": [i, 0], "d": [1, 0]})).collect(),
            );
            let err = save_guides(&mut w, &big, None).unwrap_err();
            assert_eq!((err.key.as_str(), err.n), ("guides.err.many", Some(MAX)));
        }
    }

    #[test]
    fn guides_pset_without_project_is_refused() {
        let blank = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";
        let mut api = Api::open(Arc::from(blank.as_bytes().to_vec().into_boxed_slice()), 1).unwrap();
        let mut w = W::new(&mut api).unwrap();
        let set = read_guide_set(&mut w).unwrap();
        assert!(set.guides.is_empty());
        assert_eq!(set.style, default_style());
        let err = save_guides(&mut w, &J::Array(vec![]), None).unwrap_err();
        assert_eq!(err.key, "guides.err.noproject");
    }
}
