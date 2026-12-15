//! The templates.js control hook (a template point control during the template sweep) and the corridor use's `ctl`
//! (point-controls.js cleaned into the use).

use cc_civil::templates::{clean_use, eval_template, example_templates};
use serde_json::json;

#[test]
fn the_control_hook_places_a_template_point() {
    let ex = example_templates("ft");
    let lanes = ex.iter().find(|t| t["id"] == json!("ex-lanes")).expect("the lanes example");
    let code = "EOP";
    let cmp = |q: &serde_json::Value,
               o: f64,
               z: f64,
               _pts: &serde_json::Map<String, serde_json::Value>|
     -> Option<(Option<f64>, Option<f64>, String)> {
        if q.get("code").and_then(|c| c.as_str()) == Some(code) {
            Some((Some(15.0), Some(99.5), "a".into()))
        } else {
            let _ = (o, z);
            None
        }
    };
    let r = eval_template(lanes, None, 0.0, 100.0, None, None, None, Some(&cmp));
    let p = r.pts.get("EOP").expect("the edge of pavement point");
    assert_eq!(p["o"], json!(15.0), "the control placed it");
    assert_eq!(p["z"], json!(99.5));
    assert_eq!(p["ctl"], json!("a"), "and it carries its control mark");
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    // no control: the template's own position
    let r2 = eval_template(lanes, None, 0.0, 100.0, None, None, None, None);
    let p2 = r2.pts.get("EOP").expect("the edge of pavement point");
    assert!(p2.get("ctl").is_none());
    assert_ne!(p2["o"], json!(15.0), "the uncontrolled template puts it elsewhere");
}

#[test]
fn a_corridor_use_keeps_its_cleaned_controls() {
    let ids = vec!["tp1".to_string(), "tp3".to_string()];
    let u = clean_use(Some(&json!({ "tpl": "tp1", "ctl": { "EOP": { "a": { "src": "oa1", "hz": true, "vt": true, "ho": 1, "vo": 0.1 } }, "bad": { "s": { "rate": "X" } } } })), &ids).expect("a use");
    assert_eq!(u["ctl"]["EOP"]["a"]["src"], json!("oa1"), "the control survives the cleaner");
    assert_eq!(u["ctl"]["EOP"]["a"]["ho"], json!(1.0));
    assert!(u["ctl"].get("bad").is_none(), "a bad rate key is dropped");
    let plain = clean_use(Some(&json!({ "tpl": "tp1" })), &ids).expect("a use");
    assert!(plain.get("ctl").is_none(), "no ctl, no key");
}
