//! solar.js's PV options model (0.8 EG.15): the defaults and `cleanOptions` (bounded numbers, numeric text coerced,
//! azimuth null / 0..360, orientation, rounded counts).

use cc_civil::solar::{clean_options, defaults};
use serde_json::{Value, json};

#[test]
fn the_pv_options_defaults_and_cleaning() {
    assert_eq!(clean_options(None), defaults(), "no options → the defaults");
    assert_eq!(clean_options(Some(&json!({}))), defaults(), "an empty object → the defaults");
    assert_eq!(defaults()["orient"], json!("portrait"));
    assert_eq!(defaults()["azimuth"], Value::Null);
    assert_eq!(defaults()["tilt"].as_f64(), Some(25.0));
    assert_eq!(defaults()["perRow"].as_f64(), Some(12.0));
    assert_eq!(defaults()["maxTables"].as_f64(), Some(4000.0));
    let c = clean_options(Some(&json!({
        "tilt": "30", "azimuth": 180, "perRow": 12.6, "stack": 2.4, "orient": "landscape", "gap": 0.05,
        "colGap": 9, "clearance": "0.2", "setback": -1, "maxSlope": 20, "step": 0.5, "hours": 4.5, "maxTables": 99999.6, "unknown": 1
    })));
    assert_eq!(c["tilt"].as_f64(), Some(30.0), "numeric text coerced");
    assert_eq!(c["azimuth"].as_f64(), Some(180.0));
    assert_eq!(c["perRow"].as_f64(), Some(13.0), "Math.round");
    assert_eq!(c["stack"].as_f64(), Some(2.0), "2.4 rounds to 2");
    assert_eq!(c["orient"], json!("landscape"));
    assert_eq!(c["gap"].as_f64(), Some(0.05));
    assert_eq!(c["colGap"].as_f64(), Some(0.5), "9 is over 5: the default");
    assert_eq!(c["clearance"].as_f64(), Some(0.2));
    assert_eq!(c["setback"].as_f64(), Some(3.0), "-1 is under 0: the default");
    assert_eq!(c["step"].as_f64(), Some(0.5));
    assert_eq!(c["hours"].as_f64(), Some(0.0), "4.5 is over 4: the default 0");
    assert_eq!(c["maxTables"].as_f64(), Some(4000.0), "99999.6 over 20000");
    assert!(c.get("unknown").is_none(), "unknown fields dropped");
    assert_eq!(c.as_object().unwrap().len(), 15, "the 15 option keys");
    let a = clean_options(Some(&json!({ "azimuth": "", "tilt": null, "orient": "other" })));
    assert_eq!(a["azimuth"], Value::Null, "an empty azimuth is null");
    assert_eq!(a["tilt"].as_f64(), Some(25.0), "null tilt is the default");
    assert_eq!(a["orient"], json!("portrait"), "an unknown orientation is portrait");
    let b = clean_options(Some(&json!({ "azimuth": 400, "tilt": 100 })));
    assert_eq!(b["azimuth"], Value::Null, "out-of-range azimuth is null");
    assert_eq!(b["tilt"].as_f64(), Some(25.0));
    assert_eq!(b["azimuth"].as_f64(), None);
}
