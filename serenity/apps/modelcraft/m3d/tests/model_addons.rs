//! The add-ons' data kept in the model file (0.14 add-ons' docData): survives toJSON/load and stays null when unused.

use cc_m3d::model::Model;

#[test]
fn addons_roundtrip() {
    let mut m = Model::new();
    assert!(m.addons.is_null());
    m.addons = serde_json::json!({"print3d": {"plates": {"count": 3, "current": 0, "bed": [220, 220]}}});
    let s = m.to_json_string(false);
    let j: serde_json::Value = serde_json::from_str(&s).unwrap();
    assert_eq!(j["addons"]["print3d"]["plates"]["count"], 3);
    let mut n = Model::new();
    n.load(&j, false).unwrap();
    assert_eq!(n.addons, m.addons);
    // a model without add-ons writes no key and loads null
    let mut e = Model::new();
    let js: serde_json::Value = serde_json::from_str(&e.to_json_string(false)).unwrap();
    assert!(js.get("addons").is_none());
}
