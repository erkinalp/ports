//! `normalItem`'s `note` (0.12) and `tempK` (0.6 TK.5+), and the estimate row's note, as model.js does.

use cc_takeoff::model::{estimate_all, normal_item};
use serde_json::{Map, Value, json};

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

#[test]
fn item_note_and_temp() {
    let it = normal_item(&obj(json!({"id":"i1","name":"Pipe","type":"linear","unit":"LF","note":"  insulation 2 in  ","tempK":320.5})));
    assert_eq!(it.get("note").and_then(Value::as_str), Some("insulation 2 in"));
    assert_eq!(it.get("tempK").and_then(Value::as_f64), Some(320.5));
    let blank = normal_item(&obj(json!({"id":"i2","name":"Pipe","type":"linear","unit":"LF","note":"   ","tempK":0})));
    assert!(blank.get("note").is_none());
    assert!(blank.get("tempK").is_none());
    let state = json!({"items":[it], "marks":[], "areas":[], "groups":[]});
    let est = estimate_all(&state);
    assert_eq!(est.rows[0].get("note").and_then(Value::as_str), Some("insulation 2 in"));
}
