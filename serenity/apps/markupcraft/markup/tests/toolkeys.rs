//! `KEYS` (single-letter tool shortcuts) from markupcraft.js.

use cc_markup::toolkeys::{TOOL_KEYS, tool_for_key};

#[test]
fn shortcut_map_matches_the_js() {
    assert_eq!(TOOL_KEYS.len(), 22);
    assert_eq!(tool_for_key("f"), Some("fill"));
    assert_eq!(tool_for_key("B"), Some("content"));
    assert_eq!(tool_for_key("o"), Some("arc"));
    assert_eq!(tool_for_key("u"), Some("count"));
    assert_eq!(tool_for_key("z"), None);
}
