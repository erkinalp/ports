//! `live-presence.js`'s pure helpers against the JS module's own answers (run under node): the people colours, the
//! cleaned names, the presence body sent and read, the capped boxes, the box round a model object's points, the box on
//! screen and the ease of a shown point.

use cc_takeoff::jv;
use cc_takeoff::live_presence::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}

#[test]
fn people_have_colours_and_clean_names() {
    let c = |v: Value| person_colour(Some(&v));
    assert_eq!(c(json!(0)), "#c8102e");
    assert_eq!(c(json!(1)), "#c8102e");
    assert_eq!(c(json!(8)), "#008c9e");
    assert_eq!(c(json!(9)), "#c8102e");
    assert_eq!(c(json!(-1)), "#6a3fd6");
    assert_eq!(c(json!("abc")), "#c8102e");
    assert_eq!(clean_name(Some(&json!(" A\tB\nC  D ")), NAME_MAX), "A B C D");
    assert_eq!(clean_name(Some(&json!("ABCDEFGHIJ")), 5), "ABCD…");
    assert_eq!(clean_name(None, NAME_MAX), "");
    // control characters and direction overrides become spaces, then collapse
    assert_eq!(clean_name(Some(&json!("a\u{202e}b\u{7f}c")), 24), "a b c");
}

#[test]
fn the_presence_body_is_checked_and_rounded() {
    let b = presence_body(Some(&json!(" K-101 ")), Some(&json!([1.23456, 2])), Some(&json!([[0, 0, 1.11111, 1]])), Some(&json!("wall")));
    assert!(same(&b, &json!({"sp":"K-101","cur":[1.235,2],"sel":[[0,0,1.111,1]],"cmd":"wall"})));
    let b = presence_body(Some(&json!("x")), Some(&json!([1, 2, 3, 4])), None, Some(&json!("")));
    assert!(same(&b, &json!({"sp":"x","cur":null,"sel":null,"cmd":""})));
    assert_eq!(read_presence(None), None);
    assert_eq!(read_presence(Some(&json!(null))), None);
    assert_eq!(read_presence(Some(&json!(5))), None);
    let r = read_presence(Some(&json!({"sp":123,"cur":[1.23456,2.5],"sel":[[0,0,1,1],"x",[1,2,3]],"cmd":"  a  b "})));
    assert!(same(&r.unwrap_or(Value::Null), &json!({"sp":"","cur":[1.235,2.5],"sel":[[0,0,1,1]],"cmd":"a b"})));
}

#[test]
fn boxes_are_capped_measured_and_projected() {
    let capped = cap_boxes(Some(&json!([[0, 0, 1, 1], [2, 2, 3, 3], [4, 4, 5, 5]])), 2);
    assert!(same(
        &Value::Array(capped.iter().map(|b| Value::Array(b.iter().map(|x| json!(*x)).collect())).collect()),
        &json!([[0, 0, 1, 1], [2, 2, 5, 5]])
    ));
    let p = points_box(Some(&json!({"pts":[{"x":0,"y":1,"z":2}],"a":[[1,2,3],[4,5,6]]})), 3, 4);
    assert!(same(&p.unwrap_or(Value::Null), &json!([0, 1, 2, 4, 5, 6])));
    let p = points_box(Some(&json!({"x":1,"y":2})), 2, 4);
    assert!(same(&p.unwrap_or(Value::Null), &json!([1, 2, 1, 2])));
    assert_eq!(points_box(Some(&json!({"a":1})), 2, 4), None);
    let conv = |c: &[f64]| -> Option<[f64; 2]> { if c.len() == 2 { Some([c[0] * 2.0, c[1] * 3.0]) } else { Some([c[0], c[1]]) } };
    let r = box_rect(&[0.0, 0.0, 1.0, 1.0], &mut |c| conv(c));
    assert_eq!(r, Some([0.0, 0.0, 2.0, 3.0]));
    let r = box_rect(&[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &mut |c| conv(c));
    assert_eq!(r, Some([0.0, 0.0, 1.0, 1.0]));
    let r = box_rect(&[0.0, 0.0, 1.0, 1.0], &mut |_| None);
    assert_eq!(r, None);
}

#[test]
fn a_shown_point_eases_toward_the_newest() {
    let e = ease(Some(&[0.0, 0.0]), Some(&[10.0, 20.0]), 70.0, 70.0).unwrap_or_default();
    assert!((e[0] - 6.321_205_588_285_577).abs() < 1e-12 && (e[1] - 12.642_411_176_571_153).abs() < 1e-12);
    assert_eq!(ease(None, Some(&[1.0, 2.0]), 70.0, 70.0), Some(vec![1.0, 2.0]));
    assert_eq!(ease(Some(&[0.0, 0.0]), Some(&[1.0, 2.0]), f64::INFINITY, 70.0), Some(vec![1.0, 2.0]));
    assert_eq!(ease(Some(&[0.0]), Some(&[1.0, 2.0]), 70.0, 70.0), Some(vec![1.0, 2.0]));
    assert_eq!(ease(Some(&[0.0]), None, 70.0, 70.0), None);
}
