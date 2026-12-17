//! `cadcount-ui.js`'s pure state: "Count from the drawing" (0.7 TD.3). The dialog counts the open drawing by block, by
//! layer + entity type or by text (`cadcount`), plans the marks on the sheets (`cadmarks::plan_marks`) and lets the
//! takeoff add them to a count item (one undo step). The dialog's widgets and the takeoff commit are the UI's.

use serde_json::{Map, Value, json};

use crate::cadcount::{self, Index, IndexOpts};
use crate::cadmarks;
use crate::cadset;
use crate::jv;

/// Rows shown in a list; the search narrows it.
pub const LIST_MAX: usize = 400;

/// The dialog's state (`cadcount-ui.js`'s `S`).
#[derive(Clone, Debug)]
pub struct CountDialog {
    /// `block` | `shape` | `text`
    pub tab: String,
    /// `sheet` | `drawing`
    pub scope: String,
    /// the block's catalog key
    pub block: Option<String>,
    /// a dynamic block's variant state (None = every state)
    pub variant: Option<String>,
    pub nested: bool,
    /// a block's layer (empty = every layer)
    pub layer: String,
    pub hidden: bool,
    pub q: String,
    pub shape_layer: String,
    pub shape_type: String,
    pub inside: bool,
    pub text: String,
    /// `exact` | `contains` | `word`
    pub mode: String,
    /// an attribute tag (empty = any)
    pub attr: String,
    /// the count item the marks join (empty = a new item)
    pub target: String,
    pub new_name: String,
}

impl Default for CountDialog {
    fn default() -> Self {
        CountDialog {
            tab: "block".into(),
            scope: "sheet".into(),
            block: None,
            variant: None,
            nested: true,
            layer: String::new(),
            hidden: false,
            q: String::new(),
            shape_layer: String::new(),
            shape_type: String::new(),
            inside: false,
            text: String::new(),
            mode: "exact".into(),
            attr: String::new(),
            target: String::new(),
            new_name: String::new(),
        }
    }
}

impl CountDialog {
    pub fn new() -> Self {
        Self::default()
    }

    /// The drawing's index, with the layer panel's overrides.
    pub fn index(set: &Value) -> Index {
        let cad = set.get("cad").unwrap_or(&Value::Null);
        let model = cad.get("model").unwrap_or(&Value::Null);
        let ov = cad.get("layerOverride").filter(|v| v.is_object());
        cadcount::index_drawing(model, Some(&IndexOpts { xrefs: Vec::new(), limits: None, override_map: ov }))
    }

    /// The refs of a scope: the sheet's visible objects, or the whole drawing.
    pub fn refs(set: &Value, ix: &Index, sheet_index: usize, scope: &str) -> Vec<Value> {
        if scope == "drawing" {
            return ix.all().to_vec();
        }
        let sheet = set.get("cad").and_then(|c| c.get("sheets")).and_then(Value::as_array).and_then(|a| a.get(sheet_index));
        let Some(sheet) = sheet else { return Vec::new() };
        cadset::sheet_refs(sheet, ix).iter().filter_map(|e| e.get("ref").cloned()).collect()
    }

    /// `catFor(scope)`: the drawing's catalog (blocks, shapes, layers, texts, attributes) for the scope.
    pub fn catalog(&self, set: &Value, sheet_index: usize) -> Value {
        let ix = Self::index(set);
        let refs = Self::refs(set, &ix, sheet_index, &self.scope);
        cadcount::catalog(&ix, &refs)
    }

    /// `hiddenIn(scope)`: the hidden layers of the scope's refs.
    pub fn hidden_layers(&self, set: &Value, sheet_index: usize) -> Vec<Value> {
        let ix = Self::index(set);
        let refs = Self::refs(set, &ix, sheet_index, &self.scope);
        cadcount::hidden_layers(&ix, Some(&refs))
    }

    /// `count()`: the block / shape / text count for the current choices, or None when nothing is picked yet.
    pub fn count(&self, set: &Value, sheet_index: usize) -> Option<Value> {
        let mut ix = Self::index(set);
        let refs = Self::refs(set, &ix, sheet_index, &self.scope);
        let hidden = if self.hidden { "include" } else { "skip" };
        match self.tab.as_str() {
            "block" => {
                let block = self.block.as_ref()?;
                let mut q = Map::new();
                q.insert("names".into(), json!([block]));
                if let Some(v) = &self.variant {
                    q.insert("variant".into(), json!(v));
                }
                q.insert("nested".into(), json!(if self.nested { "all" } else { "top" }));
                q.insert("layers".into(), if self.layer.is_empty() { Value::Null } else { json!([self.layer]) });
                q.insert("hidden".into(), json!(hidden));
                Some(cadcount::count_blocks(&ix, &refs, &Value::Object(q)))
            }
            "shape" => {
                if self.shape_layer.is_empty() && self.shape_type.is_empty() {
                    return None;
                }
                let q = json!({
                    "layer": self.shape_layer,
                    "type": self.shape_type,
                    "hidden": hidden,
                    "inside": if self.inside {
                        set.get("cad").and_then(|c| c.get("model")).map_or(Value::Null, |m| json!({ "model": m }))
                    } else { Value::Null },
                });
                Some(cadcount::count_shapes(&mut ix, &refs, &q))
            }
            "text" => {
                let text = self.text.trim();
                if text.is_empty() {
                    return None;
                }
                let q = json!({
                    "text": text,
                    "mode": self.mode,
                    "attribute": if self.attr.is_empty() { Value::Null } else { json!(self.attr) },
                    "hidden": hidden,
                });
                Some(cadcount::count_texts(&ix, &refs, &q))
            }
            _ => None,
        }
    }

    /// `nameFor()`: the name a new count item takes (the block's name and variant, the layer and type, or the text).
    pub fn name_for(&self, set: &Value, sheet_index: usize) -> String {
        match self.tab.as_str() {
            "block" => {
                let cat = self.catalog(set, sheet_index);
                let key = self.block.as_deref().unwrap_or("");
                let base = cat
                    .get("blocks")
                    .and_then(Value::as_array)
                    .and_then(|a| a.iter().find(|b| jv::str(b.get("key")) == Some(key)))
                    .map(|b| jv::to_string(b.get("name")))
                    .unwrap_or_default();
                match &self.variant {
                    Some(v) if !v.is_empty() => format!("{base} – {v}"),
                    _ => base,
                }
            }
            "shape" => [self.shape_layer.as_str(), self.shape_type.as_str()]
                .iter()
                .filter(|s| !s.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" "),
            "text" => self.text.trim().to_string(),
            _ => String::new(),
        }
    }

    /// `planMarks({ set, sheetIndex, scope, found, existing })`: the new marks on the sheets and how many were already there.
    pub fn plan(&self, set: &Value, sheet_index: usize, found: &[Value], existing: &[Value]) -> Value {
        cadmarks::plan_marks(set, sheet_index, &self.scope, found, existing, 0.25)
    }

    /// The target item's existing marks for `plan`'s `existing`.
    pub fn marks_of(tk: &Value, item: &str) -> Vec<Value> {
        jv::arr(tk.get("marks")).map(|m| m.iter().filter(|x| jv::str(x.get("item")) == Some(item)).cloned().collect()).unwrap_or_default()
    }
}
