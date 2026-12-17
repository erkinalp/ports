//! `shell-mount.js`'s `lessonsOf`: the first-review lesson's probes, answered from the markups themselves (the shell
//! modules and DOM are the UI's). `mc-note`, `mc-cloud`, `mc-reply`, `mc-saved`.

use crate::model::Markup;

/// A probe by name: note/text, cloud, a reply, or markups present and not dirty. Unknown names are None.
pub fn probe(name: &str, markups: &[Markup], dirty: bool) -> Option<bool> {
    match name {
        "mc-note" => Some(markups.iter().any(|m| m.kind == "note" || m.kind == "text")),
        "mc-cloud" => Some(markups.iter().any(|m| m.kind == "cloud" || m.kind == "cloudrect")),
        "mc-reply" => Some(markups.iter().any(|m| !m.replies.is_empty())),
        "mc-saved" => Some(!markups.is_empty() && !dirty),
        _ => None,
    }
}

/// The first lesson probe names, in lesson order.
pub const FIRST_REVIEW_PROBES: [&str; 4] = ["mc-note", "mc-cloud", "mc-reply", "mc-saved"];
