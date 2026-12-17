//! `util.js` `uid`'s join/clock part.

use cc_markup::util::uid_from;

#[test]
fn uid_uses_the_uuid_or_the_base36_fallback() {
    assert_eq!(uid_from("p", Some("uuid"), 0.0, "abc"), "puuid");
    assert_eq!(uid_from("p", None, 0.0, "abc"), "pid0abc");
    assert_eq!(uid_from("p", None, 123456789.0, "abc"), "pid21i3v9abc");
}
