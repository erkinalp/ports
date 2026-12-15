//! `modeltakeoff/pick.js` against the JS module run under node: rayBox (hit, miss, behind, ray inside), rayTriangle
//! (hit, outside the triangle, parallel, t=0, away), pickElement (nearest element, skip, no-mesh element, missing).

use cc_takeoff::jv::stringify;
use cc_takeoff::model_pick::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn opt(v: Option<f64>) -> Value {
    match v {
        Some(x) => Value::from(x),
        None => Value::Null,
    }
}

#[test]
fn the_model_pick() {
    let o = [0.0, 0.0, 0.0];
    let d = [1.0, 0.0, 0.0];
    assert_eq!(ray_box(o, d, &[1.0, -1.0, -1.0, 2.0, 1.0, 1.0]), Some(1.0));
    assert_eq!(ray_box(o, [0.0, 1.0, 0.0], &[-2.0, 3.0, 3.0, 2.0, 4.0, 4.0]), None);
    assert_eq!(ray_box(o, d, &[2.0, 2.0, 2.0, 3.0, 3.0, 3.0]), None);
    assert_eq!(ray_box(o, [-1.0, 0.0, 0.0], &[1.0, -1.0, -1.0, 2.0, 1.0, 1.0]), None);
    assert_eq!(ray_box([0.0, 0.0, 5.0], [0.0, 0.0, -1.0], &[-1.0, -1.0, 0.0, 1.0, 1.0, 1.0]), Some(4.0));
    let a = [0.0, 0.0, 0.0];
    let b = [1.0, 0.0, 0.0];
    let c = [0.0, 1.0, 0.0];
    assert_eq!(ray_triangle([0.2, 0.2, 1.0], [0.0, 0.0, -1.0], a, b, c), Some(1.0));
    assert_eq!(ray_triangle([0.8, 0.8, 1.0], [0.0, 0.0, -1.0], a, b, c), None);
    assert_eq!(ray_triangle([0.2, 0.2, 1.0], [1.0, 0.0, 0.0], a, b, c), None);
    assert_eq!(ray_triangle([0.2, 0.2, 0.0], [0.0, 0.0, -1.0], a, b, c), None);
    assert_eq!(ray_triangle([0.2, 0.2, 1.0], [0.0, 0.0, 1.0], a, b, c), None);
    assert_eq!(ray_triangle([0.5, 0.4, 1.0], [0.0, 0.0, -1.0], a, b, c), Some(1.0));
    let e1 = want(r##"{"id":"e1","bbox":[0,0,0,1,1,0.01],"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]}}"##);
    let e2 = want(r##"{"id":"e2","bbox":[0,0,1.5,1,1,1.51],"mesh":{"v":[0,0,1.5,0,0,1,1,0,1.5,0,0,1,0,1,1.5,0,0,1],"i":[0,1,2]}}"##);
    let els = Value::Array(vec![e1.clone(), e2.clone()]);
    let o5 = [0.2, 0.2, 5.0];
    let dn = [0.0, 0.0, -1.0];
    assert_eq!(stringify(&pick_element(&els, o5, dn, None)), stringify(&want(r##"{"id":"e2","t":3.5,"point":[0.2,0.2,1.5]}"##)));
    let skip = |e: &Value| e.get("id").and_then(Value::as_str) == Some("e2");
    assert_eq!(stringify(&pick_element(&els, o5, dn, Some(&skip))), stringify(&want(r##"{"id":"e1","t":5,"point":[0.2,0.2,0]}"##)));
    assert_eq!(
        stringify(&pick_element(&Value::Array(vec![e1.clone()]), o5, dn, None)),
        stringify(&want(r##"{"id":"e1","t":5,"point":[0.2,0.2,0]}"##))
    );
    assert!(pick_element(&Value::Array(vec![want(r##"{"id":"n","bbox":[0,0,0,1,1,1]}"##)]), o5, dn, None).is_null());
    assert!(pick_element(&els, [2.0, 2.0, 5.0], dn, None).is_null());
    let _ = opt;
}
