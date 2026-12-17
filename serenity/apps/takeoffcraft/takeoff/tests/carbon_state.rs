//! Carbon choices in the project file (`readCarbon`/`writeCarbon`) and `Takeoff::set_carbon`.

use cc_takeoff::model::{Takeoff, project_json, read_project};
use serde_json::{Value, json};

#[test]
fn carbon_survives_the_project_and_can_be_cleared() {
    let mut t = Takeoff::default();
    let c = json!({"v":1,"rows":[],"pick":{"i1":"r1"},"modules":["a1a3","a4"]});
    t.set_carbon(&c, "test").unwrap();
    assert_eq!(t.state.get("carbon").and_then(|v| v.get("pick")).and_then(|v| v.get("i1")), Some(&json!("r1")));
    let saved = project_json(&t.state, "2026-12-17T00:00:00Z");
    assert!(saved.get("carbon").is_some(), "carbon is kept in the project file");
    let back = read_project(&saved).unwrap();
    assert_eq!(back.state.get("carbon").and_then(|v| v.get("modules")).and_then(Value::as_array).map(|a| a.len()), Some(2));
    t.set_carbon(&Value::Null, "clear").unwrap();
    assert!(t.state.get("carbon").is_none());
    // the 0.14 Metric presets
    assert!(cc_takeoff::units::preset("m75").is_some());
    assert!(cc_takeoff::units::preset("m150").is_some());
    assert_eq!(cc_takeoff::units::PRESETS.len(), 32);
}
