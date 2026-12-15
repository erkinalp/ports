//! The bundle standards (`bundle/standards.js`, 0.8 DF.12b) against the JS module's own answers (run under node).

use cc_markup::bundle_standards::*;
use cc_markup::json::stringify;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
fn manifest() -> Value {
    json!({ "standards": {
        "layers": [{ "name": "A-WALL", "hidden": false }, { "name": "A-DOOR", "hidden": true, "locked": true }, { "name": "A-WALL" }, { "name": "" }, { "name": 5 }, { "locked": true, "name": "X" }],
        "layer_combinations": [{ "name": "All", "layers": { "A-DOOR": { "hidden": false, "locked": true }, "X": { "hidden": true } } }],
        "line_types": [{ "name": "DASHED", "kind": "dashed", "pattern": [10, 5, 2, 5] }, { "name": "SOLID", "kind": "solid", "pattern": [1, 1] }, { "name": "SYM", "kind": "symbol" }, { "name": "BAD", "kind": "dashed", "pattern": [1] }, { "name": "NEG", "pattern": [10, -5, 0, 5, "x"] }, { "name": "", "pattern": [1, 2] }],
        "pen_sets": [{ "name": "P1", "pens": [{ "index": 1, "color": "#FF0000", "weight": 0.25 }, { "index": 0, "color": "#ff0000", "weight": 1 }, { "index": 256 }, { "index": 5, "color": "red", "weight": 9 }, { "index": 7, "color": "#00ff00", "weight": 2.5 }] }, { "name": 5 }, null],
        "fills": [], "materials": [{ "name": "c" }], "surfaces": [], "composites": []
    } })
}
const WALL: &str = "A-WALL";

#[test]
fn the_standards() {
    assert!(same(
        &Value::Array(standards_summary(&manifest())),
        &json!([{ "key": "layers", "n": 6 }, { "key": "layer_combinations", "n": 1 }, { "key": "pen_sets", "n": 3 }, { "key": "line_types", "n": 6 }, { "key": "materials", "n": 1 }])
    ));
    assert!(standards_summary(&json!({})).is_empty());
    assert!(same(
        &layers_for(&manifest(), None),
        &json!({ "layers": [{ "name": WALL, "on": true, "locked": false, "frozen": false }, { "name": "A-DOOR", "on": false, "locked": true, "frozen": false },
            { "name": "X", "on": true, "locked": true, "frozen": false }], "notes": [] })
    ));
    assert!(same(
        &layers_for(&manifest(), Some("All")),
        &json!({ "layers": [{ "name": WALL, "on": true, "locked": false, "frozen": false }, { "name": "A-DOOR", "on": true, "locked": true, "frozen": false },
            { "name": "X", "on": false, "locked": false, "frozen": false }], "notes": [] })
    ));
    assert!(same(
        &layers_for(&manifest(), Some("Nope")),
        &json!({ "layers": [{ "name": WALL, "on": true, "locked": false, "frozen": false }, { "name": "A-DOOR", "on": false, "locked": true, "frozen": false },
            { "name": "X", "on": true, "locked": true, "frozen": false }], "notes": [{ "code": "combination", "name": "Nope" }] })
    ));
    assert!(same(
        &line_types_for(&manifest()),
        &json!({ "lineTypes": [{ "name": "DASHED", "description": "", "pattern": [10, -5, 2, -5] }, { "name": "NEG", "description": "", "pattern": [10, 0, 5] }],
            "notes": [{ "code": "symbol", "name": "SYM" }, { "code": "nopattern", "name": "BAD" }] })
    ));
    assert!(same(
        &Value::Array(pen_sets_for(&manifest())),
        &json!([{ "name": "P1", "pens": [{ "index": 1, "color": "#ff0000", "weight": 0.25 }, { "index": 5, "color": null, "weight": null }, { "index": 7, "color": "#00ff00", "weight": 2.5 }] }])
    ));
}
