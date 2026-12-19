//! `workspace-markupcraft.js`'s pure tables: the shell command ids (`MAP`) and the view records a layout names (a sheet
//! tab or, in Scroll mode, one tab per file). The engine, DOM and moving controls are the UI's.

use serde_json::{Value, json};

pub const MAP: [(&str, &str); 7] = [
    ("open", "file.open"),
    ("save", "file.save"),
    ("undo", "edit.undo"),
    ("redo", "edit.redo"),
    ("select", "tool.select"),
    ("clear", "edit.select-none"),
    ("fit", "view.fit-page"),
];

/// `MAP[id] || id`: the shell command for a layout action.
pub fn map_action(id: &str) -> String {
    MAP.iter().find(|(k, _)| *k == id).map_or_else(|| id.to_string(), |(_, v)| (*v).to_string())
}

/// `sheetView(s)`: one open sheet's view record.
pub fn sheet_view(key: &str, title: &str) -> Value {
    json!({"id": key, "kind": "sheet", "name": if title.is_empty() { key } else { title }, "icon": "bi-file-earmark"})
}

/// `fileView(f)`: one file's view record (Scroll mode: its pages scroll in one column).
pub fn file_view(id: &str, name: &str) -> Value {
    json!({"id": format!("file:{id}"), "kind": "sheet", "name": name, "icon": "bi-files"})
}

/// `curKey()`: the active view's id (the sheet key, or `file:<id>` in Scroll mode).
pub fn current_view_id(scroll: bool, sheet_key: &str, file_id: &str) -> String {
    if scroll { format!("file:{file_id}") } else { sheet_key.to_string() }
}
