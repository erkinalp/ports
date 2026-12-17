//! `keys-ui.js`'s pure part: the single-key tool shortcuts of the sheet view (no modifier, not typing): the key's
//! lower-case letter → the tool it picks. The window's key events and the typing/dialog guards are the UI's.

/// `keys-ui.js`'s tool map: `v` select, `l` linear, `a` area, `o` circle, `b` room, `p` path, `x` cutout, `c` count,
/// `s` autocount, `k` calibrate, `d` check. Everything else is None.
pub fn tool_key(key: &str) -> Option<&'static str> {
    match key.to_lowercase().as_str() {
        "v" => Some("select"),
        "l" => Some("linear"),
        "a" => Some("area"),
        "o" => Some("circle"),
        "b" => Some("room"),
        "p" => Some("path"),
        "x" => Some("cutout"),
        "c" => Some("count"),
        "s" => Some("autocount"),
        "k" => Some("calibrate"),
        "d" => Some("check"),
        _ => None,
    }
}

/// `keys-ui.js`'s text-trigger keys (`/^[0-9.@#]$/`): a digit, `.`, `@` or `#` opens the type-in box when the tool can
/// take a typed value.
pub fn starts_type_in(key: &str) -> bool {
    let mut chars = key.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_digit() || matches!(c, '.' | '@' | '#'))
}

/// `keys-ui.js`'s other plain keys: `r` toggles arc, `e` deduct, `f` fit page, `w` fit width, `+`/`=` zoom in,
/// `-` zoom out, `3` toggles the 3D check view.
pub fn plain_key(key: &str) -> Option<&'static str> {
    match key {
        "r" => Some("arc"),
        "e" => Some("deduct"),
        "f" => Some("fit-page"),
        "w" => Some("fit-width"),
        "+" | "=" => Some("zoom-in"),
        "-" => Some("zoom-out"),
        "3" => Some("3d"),
        _ => None,
    }
}
