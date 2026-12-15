//! What each app takes from a project bundle (`bundle/plan.js`) against the JS module's own answers (run under node).

use cc_markup::bundle_plan::*;
use cc_markup::json::stringify;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
fn manifest() -> Value {
    json!({ "project": { "name": "Tower" }, "model": { "file": "model.ifc" },
        "layouts": [{ "name": "A-101", "pdf": "a.pdf", "dwg": "a.dwg", "number": "A-101" }, { "name": "A-102", "pdf": "missing.pdf" }],
        "views": [{ "name": "Elev", "file": "v.PDF" }, { "name": "Plan", "file": "p.dwg" }, { "name": "Other", "file": "x.ifc" }],
        "standards": { "layers": [], "line_types": [] } })
}
fn has(p: &str) -> bool {
    ["model.ifc", "a.pdf", "a.dwg", "v.PDF", "p.dwg"].contains(&p)
}

#[test]
fn the_bundle_files() {
    let m = manifest();
    assert!(same(
        &Value::Array(files_in(&m, &has)),
        &json!([
            { "kind": "model", "role": "model", "name": "Tower", "path": "model.ifc" },
            { "kind": "pdf", "role": "layout", "name": "A-101", "path": "a.pdf", "number": "A-101" },
            { "kind": "dwg", "role": "layout", "name": "A-101", "path": "a.dwg", "number": "A-101" },
            { "kind": "pdf", "role": "view", "name": "Elev", "path": "v.PDF" },
            { "kind": "dwg", "role": "view", "name": "Plan", "path": "p.dwg" }
        ])
    ));
    assert!(same(
        &takes_for("markupcraft", &m, &has),
        &json!({ "files": [{ "kind": "pdf", "role": "layout", "name": "A-101", "path": "a.pdf", "number": "A-101" },
            { "kind": "pdf", "role": "view", "name": "Elev", "path": "v.PDF" }], "standards": false })
    ));
    assert!(same(
        &takes_for("cadcraft", &m, &has),
        &json!({ "files": [{ "kind": "dwg", "role": "layout", "name": "A-101", "path": "a.dwg", "number": "A-101" },
            { "kind": "dwg", "role": "view", "name": "Plan", "path": "p.dwg" }], "standards": true })
    ));
    assert!(!takes_for("bimcraft", &m, &has)["standards"].is_null() && takes_for("bimcraft", &m, &has)["standards"] == json!(true));
    assert!(takes_for("partcraft", &m, &has) == json!({ "files": [], "standards": false }));
    assert!(takes_for("nope", &m, &has) == json!({ "files": [], "standards": false }));
    // the model file is always listed; a manifest without project.name uses the model file's name
    let empty = json!({ "project": {}, "model": { "file": "m.ifc" } });
    assert!(same(
        &Value::Array(files_in(&empty, &|_| false)),
        &json!([{ "kind": "model", "role": "model", "name": "m.ifc", "path": "m.ifc" }])
    ));
    assert!(same(
        &takes_for("bimcraft", &empty, &|_| true),
        &json!({ "files": [{ "kind": "model", "role": "model", "name": "m.ifc", "path": "m.ifc" }], "standards": false })
    ));
}
