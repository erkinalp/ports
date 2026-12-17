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

#[test]
fn review_seen_tracks_the_mark_print() {
    use cc_takeoff::model::Takeoff;
    use serde_json::json;
    let mut t = Takeoff::default();
    let itv = json!({"name":"Door","type":"count","unit":"EA"});
    let it = t.add_item(itv.as_object().unwrap()).unwrap().unwrap();
    let sheet = "h:0";
    t.set_scale(sheet, &json!({"key":"a1/4","label":"1/4\" = 1'-0\"","ratio":48.0}), None).unwrap();
    let mv = json!({"item":it,"sheet":sheet,"kind":"count","pts":[[10.0,10.0]]});
    let id = t.add_mark(mv.as_object().unwrap()).unwrap().unwrap();
    let m = t.mark(&id).unwrap().clone();
    assert!(!t.is_seen(&m));
    assert!(t.mark_seen(&id));
    assert!(t.is_seen(&m));
    assert!(!t.mark_seen(&id), "second click is not a new print");
    assert_eq!(t.state.get("reviewed").and_then(|r| r.get(&id)).and_then(|v| v.as_str()).is_some(), true);
}

#[test]
fn supply_survives_the_project_and_clears() {
    use cc_takeoff::model::{Takeoff, project_json, read_project};
    use serde_json::{Value, json};
    let mut t = Takeoff::default();
    let sup = json!({"v":1,"leadDays":14,"sources":[{"name":"a.csv","at":"2026-12-17T00:00:00Z","rows":[{"name":"Door","unit":"EA","stock":5}]}],"ignore":[]});
    t.set_supply(&sup, "test").unwrap();
    let saved = project_json(&t.state, "2026-12-17T00:00:00Z");
    assert!(saved.get("supply").is_some());
    let back = read_project(&saved).unwrap();
    assert_eq!(back.state.get("supply").and_then(|v| v.get("sources")).and_then(Value::as_array).map(|a| a.len()), Some(1));
    t.set_supply(&Value::Null, "clear").unwrap();
    assert!(t.state.get("supply").is_none());
}
