//! `markupcraft.js`'s single-letter tool shortcuts (`KEYS` in keys-ui.js): the key → tool map the keyboard handler uses.

/// The tool bound to a lower-case key (`f` fill, `b` content, `o` arc, `v` select, `p` pen, `l` line, ...).
pub const TOOL_KEYS: &[(&str, &str)] = &[
    ("f", "fill"),
    ("b", "content"),
    ("o", "arc"),
    ("x", "angle"),
    ("v", "select"),
    ("h", "pan"),
    ("p", "pen"),
    ("i", "highlight"),
    ("l", "line"),
    ("a", "arrow"),
    ("r", "rect"),
    ("e", "ellipse"),
    ("y", "polyline"),
    ("g", "polygon"),
    ("c", "cloudrect"),
    ("k", "callout"),
    ("t", "text"),
    ("n", "note"),
    ("s", "stamp"),
    ("m", "measure"),
    ("q", "area"),
    ("u", "count"),
];

/// `KEYS[String(k).toLowerCase()]`: the tool for a key, or None.
pub fn tool_for_key(k: &str) -> Option<&'static str> {
    let k = k.to_ascii_lowercase();
    TOOL_KEYS.iter().find(|(key, _)| *key == k).map(|(_, tool)| *tool)
}
