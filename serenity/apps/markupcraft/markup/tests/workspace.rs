//! `workspace-markupcraft.js`'s command map and view records.

use cc_markup::workspace::*;
use serde_json::json;

#[test]
fn workspace_tables_match_the_js() {
    assert_eq!(map_action("open"), "file.open");
    assert_eq!(map_action("clear"), "edit.select-none");
    assert_eq!(map_action("other"), "other");
    assert_eq!(sheet_view("a:0", "Page 1"), json!({"id":"a:0","kind":"sheet","name":"Page 1","icon":"bi-file-earmark"}));
    assert_eq!(sheet_view("a:0", ""), json!({"id":"a:0","kind":"sheet","name":"a:0","icon":"bi-file-earmark"}));
    assert_eq!(file_view("f1", "Plan.pdf"), json!({"id":"file:f1","kind":"sheet","name":"Plan.pdf","icon":"bi-files"}));
    assert_eq!(current_view_id(true, "a:0", "f1"), "file:f1");
    assert_eq!(current_view_id(false, "a:0", "f1"), "a:0");
}
