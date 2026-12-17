//! `app-autosave.js`'s interval/size/key helpers.

use cc_takeoff::autosave::*;
use serde_json::json;

#[test]
fn interval_and_size_follow_the_js() {
    assert_eq!(clamp_seconds(0.0, 2.0), 1.0);
    assert_eq!(clamp_seconds(900.0, 2.0), 600.0);
    assert_eq!(clamp_seconds(f64::NAN, 2.0), 2.0);
    assert_eq!(read_interval(None), None);
    let r = read_interval(Some(&json!({"asDelay": 5, "asMax": 0}))).unwrap_or(json!(null));
    assert_eq!(r, json!({"delay": 5000.0, "maxWait": 5000.0}));
    assert_eq!(rec_key("takeoff", "s1", "d1"), "takeoff:s1:d1");
    assert_eq!(new_id_from(Some("u"), &[0; 16]), "u");
    assert_eq!(new_id_from(None, &[0x01; 16]), "01010101010101010101010101010101");
    assert_eq!(size_of(&json!("abc")), 6.0);
    assert_eq!(size_of(&json!(null)), 0.0);
    assert_eq!(size_of(&json!({"a": 1})), 14.0);
}
