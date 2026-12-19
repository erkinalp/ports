//! HAZOP marks (`hazop-marks.js`, 0.8 CH.14) against the JS module's own answers (run under node): the marker file read
//! and the rectangle fields on the printed sheet (view, scale, words).

use cc_markup::hazop::*;
use cc_markup::json::stringify;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
const JSON_TEXT: &str = r#"{"format":"cadcraft-hazop-markers","version":1,"sheet":"P-101","note":"n","nodes":[{"id":"N-1","name":"Feed drum ","box":[10,20,60,80],"equipment":["V-101"," P-1 "],"lines":["L-1"]},{"id":"","name":"Pump area","box":[400,300,460,360],"equipment":[],"lines":[]},{"id":"N-3","name":"bad box","box":[10,20,5,80]},{"id":"N-4","name":"","box":[0,0,10,10]},{"id":"N-5","name":"outside","box":[1000,1000,1010,1010]},{"id":"N-6","name":"Far out","box":[-500,-500,-490,-490]}]}"#;

#[test]
fn the_markers_file() {
    let r = markers_from_json(JSON_TEXT);
    assert!(same(
        &r,
        &json!({ "nodes": [
            { "id": "N-1", "name": "Feed drum", "box": [10, 20, 60, 80], "equipment": ["V-101", "P-1"], "lines": ["L-1"] },
            { "id": "", "name": "Pump area", "box": [400, 300, 460, 360], "equipment": [], "lines": [] },
            { "id": "N-5", "name": "outside", "box": [1000, 1000, 1010, 1010], "equipment": [], "lines": [] },
            { "id": "N-6", "name": "Far out", "box": [-500, -500, -490, -490], "equipment": [], "lines": [] }
        ], "sheet": "P-101", "bad": 2 })
    ));
    assert!(same(&markers_from_json("x"), &json!({ "nodes": [], "sheet": "", "bad": 1 })));
    assert!(same(
        &markers_from_json(r#"{"format":"cadcraft-hazop-markers","version":2,"nodes":[]}"#),
        &json!({ "nodes": [], "sheet": "", "bad": 1 })
    ));
    let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
    let mk = hazop_markers(&nodes, Some("s:0"), Some([0.0, 0.0, 612.0, 792.0]), 1.0, "Ann", None);
    assert!(same(
        &mk,
        &json!({ "fields": [{ "sheet": "s:0", "type": "rect",
            "rect": [28.34645669291339, 56.69291338582678, 170.07874015748033, 226.7716535433071], "author": "Ann",
            "text": "HAZOP node N-1: Feed drum. equipment V-101, P-1. lines L-1", "subject": "HAZOP", "status": "Open" }], "outside": 3 })
    ));
    let mk2 = hazop_markers(
        &nodes,
        Some("s:1"),
        Some([100.0, 100.0, 500.0, 400.0]),
        0.5,
        "",
        Some(&json!({ "node": "H düğümü", "subject": "HAZOP tr" })),
    );
    assert!(same(
        &mk2,
        &json!({ "fields": [{ "sheet": "s:1", "type": "rect",
            "rect": [114.1732283464567, 128.3464566929134, 185.03937007874015, 213.38582677165357], "author": "",
            "text": "H düğümü N-1: Feed drum. equipment V-101, P-1. lines L-1", "subject": "HAZOP tr", "status": "Open" }], "outside": 3 })
    ));
}
