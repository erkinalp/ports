//! The unit table's parse/parseTo/format (`unit-table.js`, 0.7 UNITS) against the JS module's own answers (run under
//! node): feet-and-inches, dms, percent/H:V/rise:run, the bare-number rule, the marks, the refusals and the formats.

use cc_markup::json::stringify;
use cc_markup::unittable::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
fn ok(v: f64, unit: &str, amount: f64, per: &str) -> Value {
    json!({ "ok": true, "value": v, "unit": unit, "amount": amount, "per": per })
}
fn no(code: &str) -> Value {
    json!({ "ok": false, "code": code })
}

#[test]
fn the_parse() {
    let cases: Vec<(&str, &str, Option<&str>, Value)> = vec![
        ("12.5", "length", Some("in"), ok(0.3175, "in", 12.5, "in")),
        ("12'6\"", "length", None, ok(3.81, "ft-in", 150.0, "in")),
        ("6\"", "length", None, ok(0.1524, "ft-in", 6.0, "in")),
        ("12'-6 1/2\"", "length", None, ok(3.8227, "ft-in", 150.5, "in")),
        ("3 ft 6 in", "length", None, ok(1.0668, "ft-in", 42.0, "in")),
        ("3 ft 6", "length", None, no("unit")),
        ("1/2", "length", Some("in"), no("unit")),
        ("1/2", "length", None, no("unit")),
        ("6 1/2", "length", Some("in"), ok(0.1651, "in", 6.5, "in")),
        ("6-1/2 in", "length", None, ok(0.1651, "in", 6.5, "in")),
        ("3.5 m", "length", None, ok(3.5, "m", 3.5, "m")),
        ("3 yd", "length", None, ok(2.7432, "yd", 3.0, "yd")),
        ("2 nm", "length", None, ok(2e-9, "nm", 2.0, "nm")),
        ("2 Nm", "length", None, no("unit")),
        ("-3 m", "length", None, ok(-3.0, "m", -3.0, "m")),
        ("-40 °C", "temperature", None, ok(233.14999999999998, "degc", -40.0, "degc")),
        ("-40 degf", "temperature", None, ok(233.14999999999998, "degf", -40.0, "degf")),
        ("32 F", "temperature", None, ok(273.15, "degf", 32.0, "degf")),
        ("45°30'15\"", "angle", None, ok(0.7941975317095864, "dms", 45.50416666666667, "deg")),
        ("45° 30'", "angle", None, ok(0.7941248096574199, "dms", 45.5, "deg")),
        ("45d30m15s", "angle", None, ok(0.7941975317095864, "dms", 45.50416666666667, "deg")),
        ("50 deg", "angle", None, ok(0.8726646259971648, "deg", 50.0, "deg")),
        ("45", "angle", Some("deg"), ok(0.7853981633974483, "deg", 45.0, "deg")),
        ("2%", "slope", None, ok(0.02, "pct", 2.0, "pct")),
        ("3H:1V", "slope", None, ok(0.3333333333333333, "hv", 3.0, "hv")),
        ("1V:3H", "slope", None, ok(0.3333333333333333, "riserun", 0.3333333333333333, "riserun")),
        ("3:1", "slope", Some("hv"), ok(0.3333333333333333, "hv", 3.0, "hv")),
        ("1:3", "slope", None, ok(0.3333333333333333, "riserun", 0.3333333333333333, "riserun")),
        ("6/12", "slope", None, ok(0.5, "riserun", 0.5, "riserun")),
        ("6 in 12", "slope", None, ok(0.5, "riserun", 0.5, "riserun")),
        ("", "length", None, no("empty")),
        ("  ", "length", None, no("empty")),
        ("abc", "length", None, no("number")),
        ("3 zz", "length", None, no("unit")),
        ("12", "length", None, no("bare")),
        (".5 m", "length", None, ok(0.5, "m", 0.5, "m")),
        ("1e3 mm", "length", None, ok(1.0, "mm", 1000.0, "mm")),
        ("2 sq ft", "area", None, ok(0.18580608, "ft2", 2.0, "ft2")),
        ("5 m3", "volume", None, ok(5.0, "m3", 5.0, "m3")),
        ("+2.5 m", "length", None, ok(2.5, "m", 2.5, "m")),
    ];
    for (text, kind, bare, want) in cases {
        let got = parse(text, kind, bare);
        assert!(same(&got, &want), "parse({text:?}, {kind}, {bare:?}) → {}", stringify(&got));
    }
    assert!(same(&parse_to("3 yd", "length", "ft", None), &ok(9.0, "yd", 3.0, "yd")));
    assert!(same(&parse_to("1:3", "slope", "pct", None), &ok(33.33333333333333, "riserun", 0.3333333333333333, "riserun")));
    assert!(same(&parse_to("12'6\"", "length", "in", None), &ok(150.0, "ft-in", 150.0, "in")));
}

#[test]
fn the_numbers_and_formats() {
    let nums: [(&str, Option<f64>); 12] = [
        ("6", Some(6.0)),
        ("6.5", Some(6.5)),
        ("6 1/2", Some(6.5)),
        ("6-1/2", Some(6.5)),
        ("1/2", Some(0.5)),
        (".5", Some(0.5)),
        ("1e3", Some(1000.0)),
        ("6 1/2 in", None),
        ("abc", None),
        ("", None),
        ("0/2", Some(0.0)),
        ("6- 1/2", Some(6.5)),
    ];
    for (t, want) in nums {
        assert_eq!(read_number(t), want, "read_number({t:?})");
    }
    let d = |dec: Option<i32>, den: f64, mark: bool, trim: bool| FormatOpts { dec, den, mark, trim };
    let fmt = |v: f64, id: &str, o: FormatOpts| format(v, id, &o);
    assert_eq!(fmt(3.81, "ft-in", d(None, 16.0, true, true)), "12'-6\"");
    assert_eq!(fmt(0.7853981633974483, "dms", d(None, 16.0, true, true)), "45°00'00\"");
    assert_eq!(fmt(1.0 / 3.0, "hv", d(None, 16.0, true, true)), "3:1");
    assert_eq!(fmt(0.02, "pct", d(None, 16.0, true, true)), "2%");
    assert_eq!(fmt(1.5, "m", d(None, 16.0, true, true)), "1.5 m");
    assert_eq!(fmt(1.5, "m", d(None, 16.0, false, true)), "1.5");
    assert_eq!(fmt(1.5, "m", d(Some(1), 16.0, true, true)), "1.5 m");
    assert_eq!(fmt(0.3048, "ft", d(None, 16.0, true, true)), "1 ft");
    assert_eq!(fmt(0.0, "acre", d(None, 16.0, true, true)), "0 ac");
    assert_eq!(fmt(273.15, "degc", d(None, 16.0, true, true)), "0°C");
    assert_eq!(fmt(0.0, "degc", d(None, 16.0, true, true)), "-273.1°C");
    assert_eq!(fmt(3.0, "riserun", d(None, 16.0, true, true)), "3:1");
    assert_eq!(fmt(0.5, "riserun", d(None, 16.0, true, true)), "1:2");
    assert_eq!(fmt(2.0, "riserun", d(None, 16.0, true, true)), "2:1");
    assert_eq!(fmt(-3.81, "ft-in", d(None, 16.0, true, true)), "-12'-6\"");
    assert_eq!(fmt(0.0, "hv", d(None, 16.0, true, true)), "∞:1");
    assert_eq!(fmt(1.23456, "m", d(Some(2), 16.0, true, false)), "1.23 m");
    assert_eq!(fmt(f64::NAN, "m", d(None, 16.0, true, true)), "");
    assert_eq!(fmt(1.0, "nope", d(None, 16.0, true, true)), "");
}
