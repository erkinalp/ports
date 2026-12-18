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

#[test]
fn typed_lengths_use_length_arithmetic() {
    use cc_takeoff::units::parse_length;
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(parse_length("4+7/16", "ft").unwrap(), 4.4375));
    assert!(close(parse_length(r#"12'6" + 3/4""#, "ft").unwrap(), 12.5625));
    assert!(close(parse_length(r#"(24'-0")/3"#, "ft").unwrap(), 8.0));
    assert!(close(parse_length("2*450mm", "ft").unwrap(), (0.9 / 0.3048)));
    assert!(parse_length("2*450mm", "ft").is_ok());
    assert!(close(parse_length("3 yd", "ft").unwrap(), 9.0));
    assert!(close(parse_length("1.5 km", "ft").unwrap(), 1500.0 / 0.3048));
    assert!(parse_length("1/0", "ft").is_err());
    assert!(parse_length("2'*3'", "ft").is_err());
}

#[test]
fn temperatures_parse_and_format_like_the_js() {
    use cc_takeoff::units::{format_temp, parse_temp};
    let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(close(parse_temp("72°F", "degc").unwrap(), 295.372222222));
    assert!(close(parse_temp("22.2°C", "degc").unwrap(), 295.35));
    assert!(close(parse_temp("300K", "degc").unwrap(), 300.0));
    assert!(close(parse_temp("0°F", "degc").unwrap(), 255.372222222));
    assert!(parse_temp("-300°C", "degc").unwrap_err().contains("absolute zero"));
    assert_eq!(parse_temp("bad", "degc").unwrap_err().contains("not a temperature"), true);
    assert_eq!(format_temp(293.15, "degc"), "20°C");
    assert_eq!(format_temp(293.15, "degf"), "68°F");
}
