//! `live-follow.js`'s pure helpers against the JS module's own answers (run under node): the checked 2D/3D view
//! body, the fit of someone's view, the same-view checks and the "Edited …" words.

use cc_takeoff::jv;
use cc_takeoff::live_follow::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}

#[test]
fn view_bodies_are_checked_and_rounded() {
    let two = view_body(Some(&json!({"k":"2d","c":[1.1234567,2],"u":0.5,"w":100,"h":80})));
    assert!(same(&two.unwrap_or(Value::Null), &json!({"k":"2d","c":[1.123457,2],"u":0.5,"w":100,"h":80})));
    assert_eq!(view_body(Some(&json!({"k":"2d","c":[1],"u":0.5,"w":100,"h":80}))), None);
    assert_eq!(view_body(Some(&json!({"k":"2d","c":[1,2],"u":0,"w":100,"h":80}))), None);
    assert_eq!(view_body(Some(&json!({"k":"2d","c":[1,2],"u":"0.5","w":100,"h":80}))), None);
    let three = view_body(Some(&json!({"k":"3d","e":[1,2,3],"t":[0,0,0],"up":[0,0,1],"f":45,"o":1,"z":2})));
    assert!(same(&three.unwrap_or(Value::Null), &json!({"k":"3d","e":[1,2,3],"t":[0,0,0],"up":[0,0,1],"f":45,"o":1,"z":2})));
    // eye == target, a 180° field or a zero opacity/zoom leave the view without those keys
    assert_eq!(view_body(Some(&json!({"k":"3d","e":[1,2,3],"t":[1,2,3]}))), None);
    let plain = view_body(Some(&json!({"k":"3d","e":[1,2,3],"t":[0,0,0],"f":180,"o":0,"z":0})));
    assert!(same(&plain.unwrap_or(Value::Null), &json!({"k":"3d","e":[1,2,3],"t":[0,0,0]})));
    assert_eq!(view_body(Some(&json!({"k":"2d"}))), None);
    assert_eq!(view_body(Some(&json!({"k":"other"}))), None);
    assert_eq!(view_body(None), None);
}

#[test]
fn the_view_fits_a_window_and_compares_as_the_js_does() {
    assert_eq!(fit_units(Some(&json!({"u":0.5,"w":100,"h":80})), 50.0, 50.0), Some(1.0));
    assert_eq!(fit_units(Some(&json!({"u":0.5,"w":100,"h":80})), 0.0, 50.0), None);
    assert_eq!(fit_units(Some(&json!({"u":0.5,"w":100,"h":80})), 200.0, 50.0), Some(0.8));
    assert_eq!(fit_units(None, 50.0, 50.0), None);
    let a = json!({"c":[0,0],"u":1});
    assert!(same_2d(Some(&a), Some(&json!({"c":[0.5,0],"u":1})), 1.5));
    assert!(!same_2d(Some(&a), Some(&json!({"c":[2.0,0],"u":1})), 1.5));
    assert!(!same_2d(Some(&a), Some(&json!({"c":[0,0],"u":1.02})), 1.5));
    assert!(same_2d(Some(&a), Some(&json!({"c":[0,0],"u":1.005})), 1.5));
    assert!(!same_2d(Some(&a), None, 1.5));
    let v = json!({"e":[1,0,0],"t":[0,0,0]});
    assert!(same_3d(Some(&v), Some(&json!({"e":[1,0.004,0],"t":[0,0,0]}))));
    assert!(!same_3d(Some(&v), Some(&json!({"e":[1,0.006,0],"t":[0,0,0]}))));
    assert!(!same_3d(Some(&json!({"e":[1,0,0],"t":[0,0,0],"o":1})), Some(&v)));
    assert!(same_3d(Some(&json!({"e":[1,0,0],"t":[0,0,0],"z":2})), Some(&json!({"e":[1,0,0],"t":[0,0,0],"z":2.02}))));
    assert!(!same_3d(Some(&v), None));
}

#[test]
fn the_edited_words_follow_the_elapsed_time() {
    let k = |ms: f64| {
        let (key, n) = ago_key(ms);
        (key, n)
    };
    assert_eq!(k(0.0), ("live.class.edited_now", 0.0));
    assert_eq!(k(59_999.0), ("live.class.edited_now", 0.0));
    assert_eq!(k(60_000.0), ("live.class.edited_min", 1.0));
    assert_eq!(k(120_000.0), ("live.class.edited_min", 2.0));
    assert_eq!(k(3_599_999.0), ("live.class.edited_min", 59.0));
    assert_eq!(k(3_600_000.0), ("live.class.edited_h", 1.0));
    assert_eq!(k(7_200_000.0), ("live.class.edited_h", 2.0));
    assert_eq!(k(f64::NAN), ("live.class.edited_now", 0.0));
    assert_eq!(k(-5.0), ("live.class.edited_now", 0.0));
}
