//! curtains-model.js: the model-side helpers of the curtains document (0.13 MW.54; the JavaScript 0.14.0
//! `app/curtains-model.js`). Stored on IfcProject as `CadCraft_Curtains`: `Format 'cadcraft-curtains 1'`, `Curtains`
//! (IfcText: the document JSON, a window named by its GlobalId). This module is the pure pset text half:
//! reading the stored text back and cleaning it, and cleaning/refusing a document before it is written.

use serde_json::Value as J;

use crate::curtains::{CURTAIN_FORMAT, CurtainDoc, clean_curtains, doc_to_json, empty_curtains};

pub const CURTAIN_PSET: &str = "CadCraft_Curtains";

/// `readCurtains(w)`: the document kept in the file's `Curtains` text, cleaned; empty when absent, not a string or broken.
pub fn read_curtains_text(text: Option<&str>) -> CurtainDoc {
    let Some(t) = text else { return empty_curtains() };
    let Ok(v) = serde_json::from_str::<J>(t) else { return empty_curtains() };
    clean_curtains(Some(&v)).0
}

/// A refused curtains document: the person reads the key's sentence; `at` is the bad field or window key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurtainSaveError {
    pub key: &'static str,
    pub at: String,
}

/// `saveCurtainsOp`'s clean step: a wrong entry is refused (nothing is dropped silently); on success the document
/// JSON text to store in `CadCraft_Curtains.Curtains`.
pub fn save_curtains_text(input: Option<&J>) -> Result<String, CurtainSaveError> {
    let (doc, errors) = clean_curtains(input);
    if let Some(first) = errors.first() {
        let key = match first.code {
            "choice" => "cur.err.choice",
            "window" => "cur.err.window",
            _ => "cur.err.format",
        };
        return Err(CurtainSaveError { key, at: first.at.clone() });
    }
    Ok(serde_json::to_string(&doc_to_json(&doc)).unwrap_or_default())
}

/// The pset's `Format` property text (`CURTAIN_FORMAT + " 1"`).
pub fn curtain_pset_format() -> String {
    format!("{CURTAIN_FORMAT} 1")
}

/// The two pset properties the JS writes: (Name, IFC type, value).
pub fn curtain_pset_entries(doc_text: &str) -> [(&'static str, &'static str, String); 2] {
    [("Curtains", "IFCTEXT", doc_text.to_string()), ("Format", "IFCLABEL", curtain_pset_format())]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curtains::curtain_rows;
    use serde_json::json;

    #[test]
    fn curtains_pset_text_in_and_out() {
        assert_eq!(read_curtains_text(None), empty_curtains());
        assert_eq!(read_curtains_text(Some("not json")), empty_curtains());
        let txt = save_curtains_text(Some(&json!({"windows": {"w1": "curtain", "w2": "bad"}})));
        assert_eq!(txt, Err(CurtainSaveError { key: "cur.err.choice", at: "w2".into() }));
        let txt = save_curtains_text(Some(&json!({"format": "x"}))).unwrap_err();
        assert_eq!((txt.key, txt.at.as_str()), ("cur.err.format", "format"));
        let text = save_curtains_text(Some(&json!({"settings": {"pair": true}, "windows": {"w1": "blind"}}))).unwrap();
        let doc = read_curtains_text(Some(&text));
        assert_eq!(doc.windows.get("w1").map(String::as_str), Some("blind"));
        assert!(doc.settings.pair);
        assert_eq!(curtain_pset_format(), "cadcraft-curtains 1");
        let entries = curtain_pset_entries(&text);
        assert_eq!((entries[0].0, entries[0].1, entries[1].0, entries[1].1), ("Curtains", "IFCTEXT", "Format", "IFCLABEL"));
        assert_eq!(entries[1].2, "cadcraft-curtains 1");
        let _ = curtain_rows(&[], &doc);
    }
}
