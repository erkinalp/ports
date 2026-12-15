//! The shared unit table (`unit-table.js`, 0.7 UNITS) against the JS module's own answers (run under node): the table,
//! the conversions, the marks and the $INSUNITS codes.

use cc_takeoff::jv::stringify;
use cc_takeoff::unittable::*;
use serde_json::{Value, json};

#[test]
fn the_conversions() {
    assert_eq!(convert(1.0, "m", "ft"), 3.2808398950131235);
    assert_eq!(convert(3.0, "yd", "ft"), 9.0);
    assert_eq!(convert(1.0, "m", "in"), 39.37007874015748);
    assert_eq!(convert(100.0, "deg", "rad"), 1.7453292519943295);
    assert_eq!(convert(45.0, "deg", "gon"), 50.0);
    assert_eq!(convert(0.5, "pct", "hv"), 200.0);
    assert_eq!(convert(32.0, "degf", "degc"), 0.0);
    assert_eq!(convert(0.0, "degc", "degf"), 32.0);
    assert!(convert(1.0, "m", "kg").is_nan());
    assert_eq!(convert(2.0, "ft-in", "in"), 24.0);
    assert_eq!(to_base(1.0, "m"), 1.0);
    assert_eq!(to_base(2.0, "ft"), 0.6096);
    assert_eq!(to_base(50.0, "deg"), 0.8726646259971648);
    assert_eq!(to_base(3.0, "hv"), 0.3333333333333333);
    assert_eq!(to_base(2.0, "pct"), 0.02);
    assert_eq!(to_base(32.0, "degf"), 273.15);
    assert_eq!(to_base(0.0, "degc"), 273.15);
    assert_eq!(from_base(1.0, "ft"), 3.2808398950131235);
    assert_eq!(from_base(1.0, "in"), 39.37007874015748);
    assert_eq!(from_base(std::f64::consts::PI, "deg"), 180.0);
    assert_eq!(from_base(0.3333333333333333, "hv"), 3.0);
    assert_eq!(factor("m"), 1.0);
    assert_eq!(factor("ft"), 0.3048);
    assert_eq!(factor("deg"), 0.017453292519943295);
    assert_eq!(factor("acre"), 4046.8564224);
    assert!(factor("nope").is_nan());
    assert_eq!(stringify(&exact("deg").unwrap_or(Value::Null)), "{\"n\":1,\"d\":180,\"pi\":true}");
    assert_eq!(stringify(&exact("m").unwrap_or(Value::Null)), "{\"n\":1,\"d\":1,\"pi\":false}");
    assert!(exact("nope").is_none());
    assert_eq!(units().len(), 69);
    assert_eq!(units_of("length").len(), 25);
    assert!(unit("nope").is_none());
    assert_eq!(base("length"), "m");
}

#[test]
fn the_marks_and_the_codes() {
    let cases = [
        ("nm", Some("nm")),
        ("NM", Some("nmi")),
        ("nmi", Some("nmi")),
        ("Nm", None),
        ("ft", Some("ft")),
        ("feet", Some("ft")),
        ("'", Some("ft")),
        ("in", Some("in")),
        ("\"", Some("in")),
        ("US ft", Some("usft")),
        ("usft", Some("usft")),
    ];
    for (m, want) in cases {
        assert_eq!(unit_of_mark(m, "length").as_deref(), want, "length mark {m:?}");
    }
    let areas = [
        ("sq ft", Some("ft2")),
        ("sq. ft", Some("ft2")),
        ("square ft", Some("ft2")),
        ("m2", Some("m2")),
        ("m^2", Some("m2")),
        ("sqm", Some("m2")),
        ("ft^2", Some("ft2")),
    ];
    for (m, want) in areas {
        assert_eq!(unit_of_mark(m, "area").as_deref(), want, "area mark {m:?}");
    }
    let vols = [
        ("cubic m", Some("m3")),
        ("m^3", Some("m3")),
        ("cu. m", Some("m3")),
        ("CC", Some("cm3")),
        ("cc", Some("cm3")),
        ("L", Some("l")),
        ("l", Some("l")),
    ];
    for (m, want) in vols {
        assert_eq!(unit_of_mark(m, "volume").as_deref(), want, "volume mark {m:?}");
    }
    assert_eq!(unit_of_mark("deg", "angle").as_deref(), Some("deg"));
    assert_eq!(unit_of_mark("°", "angle").as_deref(), Some("deg"));
    assert_eq!(unit_of_mark("%", "slope").as_deref(), Some("pct"));
    assert_eq!(unit_of_mark("H:V", "slope").as_deref(), Some("hv"));
    assert_eq!(unit_of_mark("rise:run", "slope").as_deref(), Some("riserun"));
    assert_eq!(unit_of_mark("3:1", "slope"), None);
    assert_eq!(unit_of_mark("", "length"), None);
    assert_eq!(unit_of_mark("K", "temperature").as_deref(), Some("kelvin"));
    assert_eq!(unit_of_mark("k", "temperature"), None);
    assert_eq!(unit_name("m", None), "m");
    assert_eq!(unit_name("nope", None), "nope");
    assert_eq!(unit_name("m", Some(&|k: &str| if k == "shell.units.m" { "metre (tr)".to_string() } else { k.to_string() })), "metre (tr)");
    assert_eq!(unit_name("m", Some(&|k: &str| k.to_string())), "m");
    assert_eq!(by_insunits(1).as_deref(), Some("in"));
    assert_eq!(by_insunits(6).as_deref(), Some("m"));
    assert_eq!(by_insunits(21).as_deref(), Some("usft"));
    assert_eq!(by_insunits(99), None);
    assert_eq!(insunits_of("mm"), 4);
    assert_eq!(insunits_of("m"), 6);
    assert_eq!(insunits_of("acre"), 0);
    assert_eq!(insunits_of("nope"), 0);
    let _ = json!(null);
}
