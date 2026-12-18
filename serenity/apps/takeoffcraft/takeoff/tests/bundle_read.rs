//! The bundle reader's pure helpers (`bundle/read.js`) against the JS module's own answers (run under node): the
//! Archicad signature and verdict, the safe entry names and the is-bundle check.

use cc_takeoff::bundle_read::*;

#[test]
fn the_signature_and_the_entry_names() {
    let sig = ARCHICAD_SIG.to_vec();
    let mut bad = sig.clone();
    bad[3] = 0x00;
    assert!(archicad_signature(Some(&sig)));
    assert!(!archicad_signature(Some(&bad)));
    assert!(!archicad_signature(Some(&sig[..7])));
    assert!(!archicad_signature(None));
    assert!(!archicad_signature(Some(&[])));
    assert_eq!(archicad_verdict("x.pln", Some(&sig)), Some("project"));
    assert_eq!(archicad_verdict("x.pln", Some(&bad)), Some("renamed"));
    assert_eq!(archicad_verdict("x.PLN", Some(&bad)), Some("renamed"));
    assert_eq!(archicad_verdict("x.ccbundle", Some(&bad)), None);
    assert_eq!(archicad_verdict("x.tpl", Some(&bad)), Some("renamed"));
    assert_eq!(archicad_verdict("x.bpn", None), Some("renamed"));
    assert_eq!(archicad_verdict("x", Some(&bad)), None);
    assert_eq!(archicad_verdict("", Some(&sig)), Some("project"));
    assert!(safe_entry_name("manifest.json"));
    assert!(safe_entry_name("a/b/c.txt"));
    assert!(!safe_entry_name("a/../b"));
    assert!(!safe_entry_name("/abs"));
    assert!(!safe_entry_name("C:/x"));
    assert!(!safe_entry_name("C:x"));
    assert!(!safe_entry_name("a\\b"));
    assert!(!safe_entry_name("a/./b"));
    assert!(!safe_entry_name(""));
    assert!(!safe_entry_name("."));
    assert!(!safe_entry_name(".."));
    assert!(!safe_entry_name("a\0b"));
    assert!(!safe_entry_name(&"x".repeat(256)));
    assert!(safe_entry_name(&"x".repeat(255)));
    assert!(is_bundle(&|p: &str| p == "manifest.json"));
    assert!(!is_bundle(&|_: &str| false));
    assert_eq!(BUNDLE_FORMAT, "cadcraft-project-bundle");
    assert_eq!(BUNDLE_VERSION, 1);
}
