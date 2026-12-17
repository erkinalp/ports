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

#[test]
fn three_follow_snaps_and_applies_a_camera() {
    // the values the JS module printed under node for the same camera (scale 2)
    let snap = three_follow_snap(Some([2.0, 4.0, 6.0]), Some([1.0, 2.0, 3.0]), Some([0.0, 0.0, 1.0]), false, 0.0, Some(45.0), 2.0)
        .unwrap_or(Value::Null);
    assert!(same(&snap, &json!({"k":"3d","e":[1,2,3],"t":[0.5,1,1.5],"up":[0,0,1],"f":45})));
    // an orthographic camera carries o/z (zoom, or 1 without one); no f
    let ortho = three_follow_snap(Some([2.0, 4.0, 6.0]), Some([1.0, 2.0, 3.0]), Some([0.0, 0.0, 1.0]), true, 3.0, Some(60.0), 2.0)
        .unwrap_or(Value::Null);
    assert!(same(&ortho, &json!({"k":"3d","e":[1,2,3],"t":[0.5,1,1.5],"up":[0,0,1],"o":1,"z":3})));
    let ortho1 = three_follow_snap(Some([2.0, 4.0, 6.0]), Some([1.0, 2.0, 3.0]), None, true, f64::NAN, None, 2.0).unwrap_or(Value::Null);
    assert!(same(&ortho1, &json!({"k":"3d","e":[1,2,3],"t":[0.5,1,1.5],"o":1,"z":1})));
    // no camera or target: no view body
    assert_eq!(three_follow_snap(None, Some([1.0, 2.0, 3.0]), None, false, 0.0, None, 1.0), None);
    assert_eq!(three_follow_snap(Some([2.0, 4.0, 6.0]), None, None, false, 0.0, None, 1.0), None);
    // apply: a perspective body moves the eye and target (times scale) and sets the fov
    let applied = three_follow_apply(Some(&json!({"k":"3d","e":[1,1,1],"t":[0,0,0],"f":60})), 2.0, false).unwrap_or(Value::Null);
    assert!(same(&applied, &json!({"e":[2,2,2],"t":[0,0,0],"fov":60})));
    // an orthographic camera takes the zoom from o/z
    let applied_ortho = three_follow_apply(Some(&json!({"k":"3d","e":[1,0,0],"t":[0,0,0],"o":1,"z":5})), 2.0, true).unwrap_or(Value::Null);
    assert!(same(&applied_ortho, &json!({"e":[2,0,0],"t":[0,0,0],"zoom":5})));
    // the up vector goes along when the body has one
    let applied_up = three_follow_apply(Some(&json!({"k":"3d","e":[1,0,0],"t":[0,0,0],"up":[0,0,1]})), 1.0, false).unwrap_or(Value::Null);
    assert!(same(&applied_up, &json!({"e":[1,0,0],"t":[0,0,0],"up":[0,0,1]})));
    // a 2D body or a missing eye/target: nothing happens
    assert_eq!(three_follow_apply(Some(&json!({"k":"2d","c":[0,0]})), 1.0, false), None);
    assert_eq!(three_follow_apply(Some(&json!({"k":"3d","t":[0,0,0]})), 1.0, false), None);
    assert_eq!(three_follow_apply(None, 1.0, false), None);
    // an orthographic body without o/z or a perspective body with o leaves zoom/fov alone
    let no_zoom = three_follow_apply(Some(&json!({"k":"3d","e":[1,0,0],"t":[0,0,0]})), 1.0, true).unwrap_or(Value::Null);
    assert!(no_zoom.get("zoom").is_none());
    let no_fov = three_follow_apply(Some(&json!({"k":"3d","e":[1,0,0],"t":[0,0,0],"o":1,"f":60})), 1.0, false).unwrap_or(Value::Null);
    assert!(no_fov.get("fov").is_none());
}
