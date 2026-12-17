//! `keys-ui.js`'s pure key maps: the single-key tool shortcuts, the text-trigger keys and the other plain keys.

use cc_takeoff::keys_ui::*;

#[test]
fn the_key_maps_follow_the_js() {
    for (k, tool) in [
        ("v", "select"),
        ("l", "linear"),
        ("a", "area"),
        ("o", "circle"),
        ("b", "room"),
        ("p", "path"),
        ("x", "cutout"),
        ("c", "count"),
        ("s", "autocount"),
        ("k", "calibrate"),
        ("d", "check"),
    ] {
        assert_eq!(tool_key(k), Some(tool), "{k}");
    }
    assert_eq!(tool_key("V"), Some("select"), "the key is lower-cased");
    assert_eq!(tool_key("q"), None);
    assert_eq!(tool_key(""), None);
    for k in ["0", "7", ".", "@", "#"] {
        assert!(starts_type_in(k), "{k}");
    }
    for k in ["12", "a", "", " ", "$$"] {
        assert!(!starts_type_in(k), "{k}");
    }
    assert_eq!(plain_key("r"), Some("arc"));
    assert_eq!(plain_key("e"), Some("deduct"));
    assert_eq!(plain_key("f"), Some("fit-page"));
    assert_eq!(plain_key("w"), Some("fit-width"));
    assert_eq!(plain_key("+"), Some("zoom-in"));
    assert_eq!(plain_key("="), Some("zoom-in"));
    assert_eq!(plain_key("-"), Some("zoom-out"));
    assert_eq!(plain_key("3"), Some("3d"));
    assert_eq!(plain_key("z"), None);
}
