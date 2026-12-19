//! The unit preferences (`unit-prefs.js`, 0.7 UNITS) against the JS module's own answers (run under node): the defaults,
//! turning units on and off, the star, the choices, the reset and the stored text.

use cc_takeoff::unitprefs::UnitPrefs;
use serde_json::{Value, json};

fn stored_eq(p: &UnitPrefs, want: Option<Value>) {
    match (p.stored(), want) {
        (None, None) => {}
        (Some(text), Some(w)) => {
            let got: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            assert_eq!(got, w, "stored {text}");
        }
        (got, w) => panic!("stored {got:?} vs {w:?}"),
    }
}
fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}
const ON12: [&str; 12] = ["um", "mm", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi"];

#[test]
fn the_unit_prefs() {
    let mut p = UnitPrefs::from_stored(None);
    assert_eq!(p.units_on("length"), strs(&ON12));
    assert_eq!(p.star_of("length"), None);
    // mm off
    p.set_on("mm", false);
    assert_eq!(p.units_on("length"), strs(&["um", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi"]));
    stored_eq(
        &p,
        Some(json!({ "v": 1, "on": { "length": ["um", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi"] }, "star": {} })),
    );
    // star ft
    p.set_star("length", Some("ft"));
    assert_eq!(p.star_of("length").as_deref(), Some("ft"));
    stored_eq(
        &p,
        Some(
            json!({ "v": 1, "on": { "length": ["um", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi"] }, "star": { "length": "ft" } }),
        ),
    );
    // ft off un-stars it
    p.set_on("ft", false);
    assert_eq!(p.star_of("length"), None);
    assert_eq!(p.units_on("length"), strs(&["um", "cm", "m", "km", "mil", "in", "ft-in", "usft", "yd", "mi"]));
    stored_eq(
        &p,
        Some(json!({ "v": 1, "on": { "length": ["um", "cm", "m", "km", "mil", "in", "ft-in", "usft", "yd", "mi"] }, "star": {} })),
    );
    // ft back on
    p.set_on("ft", true);
    assert_eq!(p.units_on("length").len(), 11);
    // the choices
    assert_eq!(
        p.choices("length", None, &strs(&["nmi"])),
        strs(&["um", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi", "nmi"])
    );
    assert_eq!(p.choices("length", Some(&strs(&["m", "ft"])), &[]), strs(&["m", "ft"]));
    assert_eq!(p.choices("length", Some(&strs(&["zz"])), &[]), strs(&["zz"]));
    assert_eq!(p.choices("length", None, &[]), strs(&["um", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi"]));
    // the default
    p.set_star("length", Some("ft"));
    assert_eq!(p.default_unit("length", Some(&strs(&["m", "ft"])), Some("m")).as_deref(), Some("ft"));
    assert_eq!(p.default_unit("length", Some(&strs(&["m"])), Some("m")).as_deref(), Some("m"));
    assert_eq!(p.default_unit("length", None, Some("m")).as_deref(), Some("ft"));
    assert_eq!(p.default_unit("length", None, None).as_deref(), Some("ft"));
    assert!(!p.is_on("mm") && p.is_on("m") && !p.is_on("nope"));
    // reset one kind
    p.reset(Some("length"));
    assert_eq!(p.units_on("length").len(), 12);
    assert_eq!(p.star_of("length"), None);
    stored_eq(&p, None);
    // angle: the star always on, the list stored
    p.set_star("angle", Some("deg"));
    p.set_on("rad", false);
    assert_eq!(p.units_on("angle"), strs(&["deg", "dms"]));
    assert_eq!(p.units_on("length").len(), 12);
    stored_eq(&p, Some(json!({ "v": 1, "on": { "angle": ["deg", "dms"] }, "star": { "angle": "deg" } })));
    // reset all
    p.reset(None);
    assert_eq!(p.units_on("angle"), strs(&["deg", "dms", "rad"]));
    stored_eq(&p, None);
    // a mark is not an id: setStar clears it instead
    p.set_star("length", Some("mm"));
    p.set_star("length", Some("yard"));
    assert_eq!(p.star_of("length"), None);
    assert!(p.units_on("length").iter().any(|x| x == "mm"));
    p.set_star("length", Some("nope"));
    assert_eq!(p.star_of("length"), None);
    stored_eq(&p, None);
    // a stored file: wrong ids and kinds dropped; the star is always on
    let q = UnitPrefs::from_stored(Some(r#"{"v":1,"on":{"length":["mm","zz"],"angle":["deg"]},"star":{"length":"mm","angle":"rad"}}"#));
    assert_eq!(q.units_on("length"), strs(&["mm"]));
    assert_eq!(q.units_on("angle"), strs(&["deg", "rad"]));
    assert_eq!(q.star_of("length").as_deref(), Some("mm"));
    assert_eq!(q.star_of("angle").as_deref(), Some("rad"));
    let bad = UnitPrefs::from_stored(Some("{bad"));
    assert_eq!(bad.units_on("length").len(), 12);
    assert_eq!(bad.star_of("length"), None);
}
