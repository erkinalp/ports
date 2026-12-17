//! `live-crypto.js`'s code / room tag / link secret / picture hash helpers against the JS module's answers.

use cc_markup::live_crypto::*;

#[test]
fn code_tag_and_link_helpers_follow_the_js() {
    assert_eq!(parse_code("k7 q4m2x"), Some(("K7".into(), "Q4M2X".into(), "lan:K7".into())));
    assert_eq!(parse_code("K7-Q4M2X"), Some(("K7".into(), "Q4M2X".into(), "lan:K7".into())));
    assert_eq!(parse_code("bad"), None);
    assert_eq!(new_code_from(&[0, 1, 2, 3, 4, 5, 6]), "01-23456");
    assert_eq!(room_tag("abc"), "8BBHVFZD");
    assert_eq!(room_tag("room-1"), "SKZNB71F");
    assert_eq!(parse_link_secret("#AAAAAAAAAAAAAAAAAAAAAA"), Some(vec![0u8; 16]));
    assert_eq!(parse_link_secret("short"), None);
    let mut b = [0u8; 16];
    for (i, x) in b.iter_mut().enumerate() {
        *x = i as u8;
    }
    assert_eq!(new_link_secret_from(&b), "AAECAwQFBgcICQoLDA0ODw");
    assert_eq!(parse_link_secret(&new_link_secret_from(&b)), Some(b.to_vec()));
    assert!(picture_matches(b"hi", "8f434346648f6b96df89dda901c5176b10a6d83961dd3c1ac88b59b2dc327aa4"));
    assert!(!picture_matches(b"hi", "0000000000000000000000000000000000000000000000000000000000000000"));
}
