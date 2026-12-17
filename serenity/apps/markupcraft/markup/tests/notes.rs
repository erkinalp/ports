//! NOTES.1 notes/private packing and adopting through the keychain.

use cc_markup::json::markup_from_value;
use cc_markup::notes::{adopt_blob, pack_notes};
use cc_markup::private_notes::{KeyStore, Keychain, Random};
use serde_json::{Value, json};

struct Mem(Option<Value>);
impl KeyStore for Mem {
    fn get(&mut self) -> Option<Value> {
        self.0.clone()
    }
    fn set(&mut self, v: &Value) {
        self.0 = Some(v.clone());
    }
    fn clear(&mut self) {
        self.0 = None;
    }
}
struct Rng;
impl Random for Rng {
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|i| i as u8).collect()
    }
}

#[test]
fn notes_stay_clear_and_private_ones_seal() {
    let mut store = Mem(None);
    let mut rng = Rng;
    let mut kc = Keychain::new(&mut store, &mut rng);
    assert_eq!(kc.unlock("correct horse battery staple", true, &[]).get("ok").and_then(Value::as_bool), Some(true));
    let note = markup_from_value(&json!({"type":"note","scope":"note","text":"a note"}));
    let private = markup_from_value(&json!({"type":"note","scope":"private","text":"secret"}));
    let regular = markup_from_value(&json!({"type":"note","text":"plain"}));
    let p = pack_notes(&[note.clone(), private, regular], "Ada", &mut kc).unwrap_or_default();
    assert_eq!(p.notes.len(), 1);
    assert_eq!(p.notes[0].text, "a note");
    let blob = p.blob.unwrap_or(Value::Null);
    let back = adopt_blob(&kc, &blob);
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].text, "secret");
    assert!(back[0].is_private());
    kc.lock();
    assert!(adopt_blob(&kc, &blob).is_empty());
}

#[test]
fn notes_filter_by_sheet_and_adopt_all() {
    use cc_markup::notes::notes_on_sheet;
    let n = markup_from_value(&json!({"type":"note","scope":"note","sheet":"a:0","text":"x"}));
    let p = markup_from_value(&json!({"type":"note","scope":"private","sheet":"a:0","text":"y"}));
    let r = markup_from_value(&json!({"type":"note","sheet":"a:0","text":"z"}));
    let other = markup_from_value(&json!({"type":"note","scope":"note","sheet":"b:0","text":"w"}));
    let all = vec![n, p, r, other];
    assert_eq!(notes_on_sheet(&all, "a:0").len(), 2);
    assert_eq!(notes_on_sheet(&all, "b:0").len(), 1);
}

#[test]
fn pack_for_keeps_the_old_sealed_blobs() {
    use cc_markup::notes::pack_for;
    let mut store = Mem(None);
    let mut rng = Rng;
    let mut kc = Keychain::new(&mut store, &mut rng);
    assert_eq!(kc.unlock("correct horse battery staple", true, &[]).get("ok").and_then(Value::as_bool), Some(true));
    let m = markup_from_value(&json!({"type":"note","scope":"private","text":"new"}));
    let old = json!({"f":"cc-private-notes","v":1,"it":600000,"salt":"AAAAAAAAAAAAAAAAAAAAAA==","iv":"AAAAAAAAAAAAAAAA","ct":"AQID"});
    let out = pack_for(&[m], "Ada", &mut kc, std::slice::from_ref(&old)).unwrap_or_default();
    assert_eq!(out.get("notes").and_then(Value::as_array).map(Vec::len), Some(0));
    assert_eq!(out.get("sealed").and_then(Value::as_array).map(Vec::len), Some(2));
    assert_eq!(out["sealed"][0], old);
}

#[test]
fn scope_select_values_round_trip() {
    use cc_markup::notes::{scope_value, set_scope};
    let mut m = markup_from_value(&json!({"type":"note"}));
    assert_eq!(scope_value(&m), "");
    assert!(set_scope(&mut m, "note"));
    assert_eq!(scope_value(&m), "note");
    assert!(set_scope(&mut m, "private"));
    assert_eq!(scope_value(&m), "private");
    assert!(!set_scope(&mut m, "bogus"));
    assert_eq!(scope_value(&m), "private");
    assert!(set_scope(&mut m, "regular"));
    assert_eq!(scope_value(&m), "");
    assert!(m.scope.is_none());
}

#[test]
fn notes_visibility_defaults_on_and_stores_zero() {
    use cc_markup::notes::{notes_shown, notes_shown_setting};
    assert!(notes_shown(None));
    assert!(!notes_shown(Some("0")));
    assert!(notes_shown(Some("1")));
    assert_eq!(notes_shown_setting(true), None);
    assert_eq!(notes_shown_setting(false), Some("0"));
}

#[test]
fn clean_copy_drops_notes_and_private_notes() {
    use cc_markup::notes::clean_copy;
    let n = markup_from_value(&json!({"type":"note","scope":"note","text":"x"}));
    let p = markup_from_value(&json!({"type":"note","scope":"private","text":"y"}));
    let r = markup_from_value(&json!({"type":"note","text":"z"}));
    let out = clean_copy(&[n, p, r]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].text, "z");
}

#[test]
fn adopt_lists_keeps_unopened_blobs() {
    use cc_markup::notes::{adopt_lists, pack_notes};
    let mut store = Mem(None);
    let mut rng = Rng;
    let mut kc = Keychain::new(&mut store, &mut rng);
    assert_eq!(kc.unlock("correct horse battery staple", true, &[]).get("ok").and_then(Value::as_bool), Some(true));
    let private = markup_from_value(&json!({"type":"note","scope":"private","text":"secret"}));
    let p = pack_notes(&[private], "Ada", &mut kc).unwrap_or_default();
    let blob = p.blob.unwrap_or(Value::Null);
    let junk = json!({"f":"x","v":1});
    let (add, left_sealed, left_store) = adopt_lists(&kc, std::slice::from_ref(&blob), std::slice::from_ref(&junk));
    assert_eq!(add.len(), 1);
    assert!(left_sealed.is_empty());
    assert_eq!(left_store, vec![junk.clone()]);
    let (add2, left2, _) = adopt_lists(&kc, std::slice::from_ref(&junk), &[]);
    assert!(add2.is_empty());
    assert_eq!(left2, vec![junk]);
}

#[test]
fn pack_for_host_files_private_blobs_under_a_uid() {
    use cc_markup::notes::{NotesHost, pack_for_host};
    use std::collections::BTreeMap;
    struct Host(BTreeMap<String, Vec<Value>>);
    impl NotesHost for Host {
        fn read(&mut self, uid: &str) -> Vec<Value> {
            self.0.get(uid).cloned().unwrap_or_default()
        }
        fn write(&mut self, uid: &str, blobs: &[Value]) {
            self.0.insert(uid.to_string(), blobs.to_vec());
        }
    }
    let mut store = Mem(None);
    let mut rng = Rng;
    let mut kc = Keychain::new(&mut store, &mut rng);
    assert_eq!(kc.unlock("correct horse battery staple", true, &[]).get("ok").and_then(Value::as_bool), Some(true));
    let note = markup_from_value(&json!({"type":"note","scope":"note","text":"a note"}));
    let private = markup_from_value(&json!({"type":"note","scope":"private","text":"secret"}));
    let mut host = Host(BTreeMap::new());
    let mut make_uid = || "0123456789abcdef0123456789abcdef".to_string();
    let r = pack_for_host(&[note, private], "Ada", &mut kc, &[], &[], &mut host, None, &mut make_uid).unwrap_or_default();
    assert_eq!(r.notes.len(), 1);
    assert!(r.sealed.is_empty());
    assert_eq!(r.uid.as_deref(), Some("0123456789abcdef0123456789abcdef"));
    assert!(r.filed);
    assert_eq!(host.0.get("0123456789abcdef0123456789abcdef").map(Vec::len), Some(1));
}

#[test]
fn adopt_from_host_reads_the_files_blobs() {
    use cc_markup::notes::{NotesHost, adopt_from_host, pack_for_host};
    use std::collections::BTreeMap;
    struct Host(BTreeMap<String, Vec<Value>>);
    impl NotesHost for Host {
        fn read(&mut self, uid: &str) -> Vec<Value> {
            self.0.get(uid).cloned().unwrap_or_default()
        }
        fn write(&mut self, uid: &str, blobs: &[Value]) {
            self.0.insert(uid.to_string(), blobs.to_vec());
        }
    }
    let mut store = Mem(None);
    let mut rng = Rng;
    let mut kc = Keychain::new(&mut store, &mut rng);
    assert_eq!(kc.unlock("correct horse battery staple", true, &[]).get("ok").and_then(Value::as_bool), Some(true));
    let private = markup_from_value(&json!({"type":"note","scope":"private","text":"secret"}));
    let mut host = Host(BTreeMap::new());
    let mut make_uid = || "u".to_string();
    let r = pack_for_host(&[private], "Ada", &mut kc, &[], &[], &mut host, None, &mut make_uid).unwrap_or_default();
    let uid = r.uid.unwrap_or_default();
    let (add, left) = adopt_from_host(&kc, &mut host, &uid);
    assert_eq!(add.len(), 1);
    assert!(left.is_empty());
}
