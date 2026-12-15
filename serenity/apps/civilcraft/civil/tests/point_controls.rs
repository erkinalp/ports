//! point-controls.js: the untrusted control / rate cleaners, the rate table, the control sources and the evaluator
//! (the worked values of the JS test: the super slope at 300 and the corridor's own alignment with ho / vo).

use cc_civil::point_controls::*;
use serde_json::json;
use std::collections::HashMap;

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn sec(sta: f64) -> Sec {
    Sec { sta, px: 0.0, py: 0.0, dir: 0.0, rx: 0.0, ry: 1.0, sx: -1.0, z0: 100.0, side: "L", region: 0, use_: 0 }
}

#[test]
fn the_cleaners_keep_what_is_valid() {
    let c = clean_ctl(Some(&json!({ "EOP": { "a": { "src": "oa3", "hz": true, "ho": 0, "vo": 0.5 }, "s": { "rate": "r1", "ref": "CL" } }, "bad": { "a": { "hz": true } }, "X": { "a": {} }, "Y": { "a": { "hz": true, "src": "zz" } } }))).expect("controls");
    assert_eq!(
        c.to_string(),
        json!({ "EOP": { "a": { "src": "oa3", "hz": true, "vo": 0.5 }, "s": { "rate": "r1" } }, "Y": { "a": { "hz": true } } }).to_string()
    );
    assert!(clean_ctl(Some(&json!(null))).is_none());
    assert!(clean_ctl(Some(&json!({ "EOP": { "a": { "hz": false, "vt": false } } }))).is_none());
    let r = clean_rates(Some(&json!([{ "key": "r1", "rows": [{ "sta": 100, "v": 0.02 }, { "sta": 0, "v": 0.01 }, { "sta": 100, "v": 0.5 }, { "sta": 5, "v": 7 }, { "sta": "x", "v": 0 }], "name": "L\u{1}ane" }, { "key": "R1", "rows": [] }, { "key": "r1", "rows": [{ "sta": 0, "v": 0 }] }]))).expect("rates");
    assert_eq!(r[0]["rows"].as_array().unwrap().len(), 2, "one row per station, the bad values dropped");
    assert_eq!(r[0]["rows"][0]["sta"].as_f64(), Some(0.0), "sorted");
    assert_eq!(r[0]["rows"][1]["v"].as_f64(), Some(0.02), "the first row at a station wins");
    assert_eq!(r[0]["name"], json!("L ane"), "control characters cleaned");
    assert_eq!(r.as_array().unwrap().len(), 1, "a bad key and a duplicate key dropped");
    let rt = json!({ "key": "x", "rows": [{ "sta": 0, "v": 0.02 }, { "sta": 200, "v": 0.02 }, { "sta": 400, "v": -0.06 }, { "sta": 600, "v": -0.06, "tr": "curve" }, { "sta": 800, "v": 0.02, "tr": "curve" }, { "sta": 1000, "v": 0.1, "tr": "hold" }] });
    near(rate_value_at(&rt, 300.0).unwrap(), -0.02, 1e-9, "linear between rows");
    near(rate_value_at(&rt, -5.0).unwrap(), 0.02, 1e-9, "held before the first");
    near(rate_value_at(&rt, 700.0).unwrap(), -0.02, 1e-9, "the curve's mean at the middle");
    near(rate_value_at(&rt, 650.0).unwrap(), -0.06 + 0.08 * (0.25 * 0.25 * (3.0 - 0.5)), 1e-9, "3u²−2u³ at a quarter");
    near(rate_value_at(&rt, 900.0).unwrap(), 0.02, 1e-9, "hold to the last row");
    near(rate_value_at(&rt, 1000.0).unwrap(), 0.1, 1e-9, "then the step");
    near(rate_value_at(&rt, 2000.0).unwrap(), 0.1, 1e-9, "and held after");
    assert_eq!(rate_stations(&json!({ "rates": [rt] })).len(), 6);
}

#[test]
fn the_super_and_alignment_controls_move_the_point() {
    let rates =
        json!({ "rates": [{ "key": "rl", "rows": [{ "sta": 0, "v": 0.02 }, { "sta": 200, "v": 0.02 }, { "sta": 400, "v": -0.06 }] }] });
    let ctl = clean_ctl(Some(&json!({ "EOP": { "s": { "rate": "rl" } } }))).expect("ctl");
    let resolved = resolve_ctl(Some(&ctl), "a1", &|_| None);
    let mut log: Vec<LogEntry> = Vec::new();
    let mut c = Control { resolved: &resolved, rates: Some(&rates), sec: sec(300.0), log: &mut log, tpl_id: "tp1".into() };
    let out = c.eval(&ControlPoint { code: "EOP".into(), kind: "slope".into() }, 12.0, &HashMap::new()).expect("a super elevation");
    near(out["z"].as_f64().unwrap(), 100.24, 1e-9, "the left EOP at -2 % from CL: 100 + 0.02×12");
    assert_eq!(out["mark"], json!("s"));
    assert_eq!(log.len(), 1, "one log row");
    assert_eq!(log[0].used, 1);
    near(log[0].min_rate, -0.02, 1e-9, "the rate used");
    // the corridor's own alignment: ho = -10 (10 left), vo = -0.5
    let ctl2 = clean_ctl(Some(&json!({ "EOP": { "a": { "hz": true, "vt": true, "ho": -10, "vo": -0.5 } } }))).expect("ctl");
    let resolved2 = resolve_ctl(Some(&ctl2), "a1", &|_| None);
    let mut log2: Vec<LogEntry> = Vec::new();
    let mut c2 = Control { resolved: &resolved2, rates: None, sec: sec(500.0), log: &mut log2, tpl_id: "tp1".into() };
    let out2 = c2.eval(&ControlPoint { code: "EOP".into(), kind: "slope".into() }, 12.0, &HashMap::new()).expect("alignment control");
    near(out2["o"].as_f64().unwrap(), 10.0, 1e-9, "10 left");
    near(out2["z"].as_f64().unwrap(), 99.5, 1e-9, "0.5 below the profile");
    assert_eq!(out2["mark"], json!("a"));
    // a left point asked to the right of the centreline falls back and says so
    let ctl3 = clean_ctl(Some(&json!({ "EOP": { "a": { "hz": true, "ho": 5 } } }))).expect("ctl");
    let resolved3 = resolve_ctl(Some(&ctl3), "a1", &|_| None);
    let mut log3: Vec<LogEntry> = Vec::new();
    let mut c3 = Control { resolved: &resolved3, rates: None, sec: sec(500.0), log: &mut log3, tpl_id: "tp1".into() };
    assert!(
        c3.eval(&ControlPoint { code: "EOP".into(), kind: "slope".into() }, 12.0, &HashMap::new()).is_none(),
        "the point would cross the centreline"
    );
    assert_eq!(log3[0].nfb, 1, "a fallback is counted");
    assert_eq!(log3[0].why.get("side"), Some(&1), "and its why");
    let rows = log_rows(&log3);
    assert_eq!(rows[0]["why"]["side"], json!(1));
    assert!(rows[0]["minRate"].is_null(), "no rate used");
}
