//! cc-civil's `unit-table.js` and `unit-prefs.js` against values run under node on the 0.14.0 modules.

use cc_civil::unit_prefs as up;
use cc_civil::unit_table as ut;
use serde_json::{Value, json};

fn run(calls: Value) -> Vec<Value> {
    let out = cc_civil::script::run(&json!({ "calls": calls }));
    out.as_array().cloned().unwrap_or_default()
}
fn ok(v: &Value) -> &Value {
    assert!(v.get("err").is_none(), "call failed: {v}");
    &v["ok"]
}
fn eq_js(a: &Value, b: &Value, what: &str) {
    assert_eq!(cc_civil::project::js_stringify(a), cc_civil::project::js_stringify(b), "{what}");
}
fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
#[test]
fn conversions_factors_and_marks() {
    near(ut::convert(1.0, "ft", "m"), 0.3048, 1e-12, "1 ft");
    near(ut::convert(100.0, "deg", "rad"), 1.745_329_251_994_329_5, 1e-12, "100 deg");
    near(ut::convert(1.0, "acre", "ft2"), 43560.0, 1e-9, "acre");
    near(ut::convert(2.0, "pct", "hv"), 50.0, 1e-12, "percent to H:V");
    near(ut::convert(0.0, "degc", "degf"), 32.0, 1e-12, "0 C");
    near(ut::convert(32.0, "degf", "degc"), 0.0, 1e-12, "32 F");
    near(ut::convert(1.0, "ft", "usft"), 0.999998, 1e-9, "ft to US ft");
    assert!(ut::convert(1.0, "ft", "kg").is_nan(), "different kinds: NaN");
    assert_eq!(ut::units_of("length").len(), 25);
    near(ut::factor("ft"), 0.3048, 1e-15, "factor");
    assert_eq!(ut::exact("deg"), Some((1.0, 180.0, true)));
    assert_eq!(ut::unit_of_mark("nm", "length").as_deref(), Some("nm"));
    assert_eq!(ut::unit_of_mark("NM", "length").as_deref(), Some("nmi"));
    assert_eq!(ut::unit_of_mark("Nm", "length"), None);
    assert_eq!(ut::unit_of_mark("meters", "length").as_deref(), Some("m"));
    assert_eq!(ut::unit_of_mark("ft", "area"), None);
    assert_eq!(ut::by_insunits(6.0), Some("m"));
    near(ut::insunits_of("ft"), 2.0, 0.0, "insunits ft");
    near(ut::insunits_of("nope"), 0.0, 0.0, "insunits unknown");
}

#[test]
fn parse_read_number_and_format() {
    for (s, want) in [
        ("6", Some(6.0)),
        ("6.5", Some(6.5)),
        ("6 1/2", Some(6.5)),
        ("6-1/2", Some(6.5)),
        ("1/2", Some(0.5)),
        ("x", None),
        ("6 1/2.5", None),
        ("1e3", Some(1000.0)),
    ] {
        match want {
            Some(w) => near(ut::read_number(s).unwrap_or(f64::NAN), w, 1e-12, s),
            None => assert_eq!(ut::read_number(s), None, "{s}"),
        }
    }
    let cases: Vec<(&str, &str, Option<&str>, &str)> = vec![
        ("3 yd", "length", None, r#"{"ok":true,"value":2.7432,"unit":"yd","amount":3,"per":"yd"}"#),
        ("12'6\"", "length", Some("ft"), r#"{"ok":true,"value":3.81,"unit":"ft-in","amount":150,"per":"in"}"#),
        ("6 in 12", "slope", None, r#"{"ok":true,"value":0.5,"unit":"riserun","amount":0.5,"per":"riserun"}"#),
        ("3:1", "slope", Some("hv"), r#"{"ok":true,"value":0.3333333333333333,"unit":"hv","amount":3,"per":"hv"}"#),
        ("1:3", "slope", None, r#"{"ok":true,"value":0.3333333333333333,"unit":"riserun","amount":0.3333333333333333,"per":"riserun"}"#),
        ("2%", "slope", None, r#"{"ok":true,"value":0.02,"unit":"pct","amount":2,"per":"pct"}"#),
        ("45°30'15\"", "angle", None, r#"{"ok":true,"value":0.7941975317095864,"unit":"dms","amount":45.50416666666667,"per":"deg"}"#),
        ("EL 104.37", "length", None, r#"{"ok":false,"code":"number"}"#),
        ("12", "length", Some("ft"), r#"{"ok":true,"value":3.6576,"unit":"ft","amount":12,"per":"ft"}"#),
        ("12", "length", None, r#"{"ok":false,"code":"bare"}"#),
        ("", "length", None, r#"{"ok":false,"code":"empty"}"#),
        ("5 kg", "length", None, r#"{"ok":false,"code":"unit"}"#),
        ("6 1/2\"", "length", Some("ft"), r#"{"ok":true,"value":0.1651,"unit":"ft-in","amount":6.5,"per":"in"}"#),
        ("1/2", "length", None, r#"{"ok":false,"code":"unit"}"#),
        ("3H:1V", "slope", None, r#"{"ok":true,"value":0.3333333333333333,"unit":"hv","amount":3,"per":"hv"}"#),
        ("1V:3H", "slope", None, r#"{"ok":true,"value":0.3333333333333333,"unit":"riserun","amount":0.3333333333333333,"per":"riserun"}"#),
        ("20.5 ft", "length", None, r#"{"ok":true,"value":6.2484,"unit":"ft","amount":20.5,"per":"ft"}"#),
    ];
    for (text, kind, bare, want) in cases {
        let got = ut::parse(text, kind, bare);
        let got_v: Value = serde_json::from_str(&cc_civil::project::js_stringify(&got.j())).unwrap_or(Value::Null);
        let want_v: Value = serde_json::from_str(want).unwrap_or(Value::Null);
        eq_js(&got_v, &want_v, text);
    }
    // parseTo converts the typed amount with one rounding: 3 yd to ft = 9 exactly
    let pt = ut::parse_to("3 yd", "length", "ft", None);
    assert!(pt.ok(), "parseTo failed: {pt:?}");
    if let ut::Parsed::Ok { value, .. } = pt {
        near(value, 9.0, 1e-12, "3 yd = 9 ft");
    }
    type FormatCase<'a> = (f64, &'a str, Option<usize>, f64, bool, bool, &'a str);
    let formats: Vec<FormatCase> = vec![
        (3.81, "ft-in", None, 16.0, true, true, "12'-6\""),
        (std::f64::consts::FRAC_PI_4, "dms", None, 16.0, true, true, "45°00'00\""),
        (1.0 / 3.0, "hv", None, 16.0, true, true, "3:1"),
        (2.0, "riserun", None, 16.0, true, true, "2:1"),
        (0.5, "riserun", None, 16.0, true, true, "1:2"),
        (2.54, "cm", None, 16.0, true, true, "254 cm"),
        (100.0, "m", Some(2), 16.0, false, true, "100"),
        (86400.0, "ft", Some(0), 16.0, true, true, "283465 ft"),
        (104.37, "ft", Some(2), 16.0, true, true, "342.42 ft"),
        (1.0, "m", None, 16.0, true, true, "1 m"),
    ];
    for (v, id, dec, den, mark, trim, want) in formats {
        assert_eq!(ut::format(v, id, dec, den, mark, trim), want, "format {v} {id}");
    }
}

#[test]
fn script_ops_and_unit_prefs() {
    let r = run(json!([
        { "op": "unit.convert", "args": [1, "ft", "m"] },
        { "op": "unit.parse", "args": ["3 yd", "length"] },
        { "op": "unit.format", "args": [3.81, "ft-in"] },
        { "op": "unit.unitOfMark", "args": ["NM", "length"] },
        { "op": "unit.byInsunits", "args": [6] },
        { "op": "unit.readNumber", "args": ["6 1/2"] },
    ]));
    near(ok(&r[0]).as_f64().unwrap_or(0.0), 0.3048, 1e-12, "convert");
    assert_eq!(ok(&r[1])["ok"], json!(true));
    assert_eq!(ok(&r[1])["unit"], json!("yd"));
    assert_eq!(ok(&r[2]), &json!("12'-6\""));
    assert_eq!(ok(&r[3]), &json!("nmi"));
    assert_eq!(ok(&r[4]), &json!("m"));
    near(ok(&r[5]).as_f64().unwrap_or(0.0), 6.5, 1e-12, "readNumber");
    // prefs: the table's own lists, stars, choices
    let prefs = json!({});
    eq_js(
        &json!(up::units_on(&prefs, "length")),
        &json!(["um", "mm", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi"]),
        "unitsOn length",
    );
    eq_js(&json!(up::units_on(&prefs, "area")), &json!(["m2", "ha", "ft2", "yd2", "square", "acre"]), "unitsOn area");
    assert_eq!(up::default_unit(&prefs, "length", Some(&["ft".into(), "m".into()]), Some("ft")), Some("ft".to_string()));
    let offer = vec!["ft".to_string(), "m".to_string(), "mm".to_string()];
    let keep = vec!["in".to_string()];
    eq_js(&json!(up::choices(&prefs, "length", Some(&offer), &keep)), &json!(["mm", "m", "in", "ft"]), "choices");
    let mut p = up::clean_prefs(&json!({ "on": { "length": ["ft", "bogus"] }, "star": { "length": "m", "area": "ft" } }));
    eq_js(&p, &json!({ "on": { "length": ["ft"] }, "star": { "length": "m" } }), "cleanPrefs drops unknown ids");
    assert!(up::set_on(&mut p, "cm", true));
    assert!(up::is_on(&p, "cm"));
    assert!(up::units_on(&p, "length").iter().any(|x| x == "cm"));
    up::set_star(&mut p, "length", Some("mm"));
    assert_eq!(up::star_of(&p, "length"), Some("mm".to_string()));
    assert!(up::units_on(&p, "length").iter().any(|x| x == "mm"));
    up::set_on(&mut p, "mm", false);
    assert_eq!(up::star_of(&p, "length"), None, "turning the star's unit off un-stars it");
    up::reset_units(&mut p, Some("length"));
    eq_js(&json!(up::star_of(&p, "length")), &Value::Null, "reset clears the star");
    assert!(up::units_on(&p, "length").iter().any(|x| x == "um"), "reset returns to the table's own list");
    // optionText
    assert_eq!(up::option_text("ft"), "ft");
}
