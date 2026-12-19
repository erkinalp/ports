//! 0.9 NOTES.1: `cleanScope`, and the regular/note/private/pasteboard distinction.

use cc_markup::json::{markup_from_value, markup_json};
use cc_markup::model::Markup;
use serde_json::json;

#[test]
fn scope_round_trips_and_shared_rule() {
    let mut m = markup_from_value(&json!({"type":"note","scope":"note","text":"keep"}));
    assert!(m.is_note() && !m.is_private() && !m.is_shared(false));
    assert!(markup_json(&m, false).contains("\"scope\":\"note\""));
    m.scope = Some("bogus".into());
    let m2 = markup_from_value(&json!({"type":"note","scope":"bogus"}));
    assert!(m2.scope.is_none() && m2.is_shared(false));
    let mut r = Markup { scope: None, ..markup_from_value(&json!({"type":"note"})) };
    assert!(r.is_shared(false));
    assert!(!r.is_shared(true));
    r.scope = Some("private".into());
    assert!(r.is_private() && !r.is_shared(false));
}
