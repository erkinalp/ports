//! pv/pv.js's module table (0.8 EG.15): `STARTER_MODULE` and `cleanModule` (positive numbers, Vmp < Voc, Imp < Isc,
//! the temperature coefficients in range with their defaults, a missing id / name fallbacks).

use cc_civil::pv::{clean_module, starter_module};
use serde_json::{Value, json};

fn errs(v: &Value) -> Vec<String> {
    v["errors"].as_array().unwrap().iter().filter_map(|e| e.as_str().map(str::to_string)).collect()
}

#[test]
fn the_starter_module_and_the_module_cleaner() {
    let s = starter_module();
    assert_eq!(s["wp"].as_f64(), Some(400.0));
    assert_eq!(s["id"], json!("starter-400"));
    let c = clean_module(Some(&s));
    assert_eq!(c["ok"], json!(true), "{c}");
    assert!(errs(&c).is_empty());
    assert_eq!(c["module"]["name"], s["name"], "the name kept");
    assert_eq!(c["module"]["starter"], json!(true));
    assert_eq!(c["module"]["thicknessMm"].as_f64(), Some(30.0));
    // a complete row with a missing name takes the id; a blank coefficient takes its default
    let row = clean_module(Some(&json!({ "id": "m1", "wp": 300, "voc": 40, "vmp": 33, "isc": 9, "imp": 8, "noct": 45,
        "lengthMm": 1600, "widthMm": 1000, "betaVoc": "", "gammaPmax": -0.004, "alphaIsc": 0.0004, "iamB0": 0 })));
    assert_eq!(row["ok"], json!(true), "{row}");
    assert_eq!(row["module"]["name"], json!("m1"), "the name falls back to the id");
    assert_eq!(row["module"]["thicknessMm"].as_f64(), Some(30.0), "no thickness → 30 mm");
    assert_eq!(row["module"]["betaVoc"].as_f64(), Some(-0.0028), "a blank betaVoc → its default");
    assert_eq!(row["module"]["betaVmp"].as_f64(), Some(-0.0028), "betaVmp defaults to betaVoc's default");
    // bad rows: missing positives, Vmp >= Voc, Imp >= Isc, a coefficient out of range, no id
    let bad = clean_module(Some(&json!({ "id": "", "wp": -1, "voc": 40, "vmp": 41, "isc": 9, "imp": 9, "noct": 45,
        "lengthMm": 1600, "widthMm": 1000, "iamB0": 0.5 })));
    assert_eq!(bad["ok"], json!(false));
    let e = errs(&bad);
    for k in ["wp", "iamB0", "id", "vmp", "imp"] {
        assert!(e.contains(&k.to_string()), "error {k} in {e:?}");
    }
    let none = clean_module(None);
    assert_eq!(none["ok"], json!(false), "no row is not ok");
    assert!(errs(&none).contains(&"wp".to_string()));
    assert!(errs(&none).contains(&"id".to_string()));
}
