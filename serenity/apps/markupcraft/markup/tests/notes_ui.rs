//! notes-ui.js's engine helpers: `roughBox`, `notesShown`, `defaultScope` on `tx.add`, `isShared`'s scope half
//! (`onSheet`/`all` vs `everyOn`/`everything`), and sealing / adopting private notes onto page indices.

use cc_markup::json::markup_from_value;
use cc_markup::model::{Store, rough_box};
use cc_markup::notes::{adopt_lists_on_pages, seal_private_on_pages};
use cc_markup::private_notes::{KeyStore, Keychain, Random};
use serde_json::{Map, Value, json};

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

fn map(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

#[test]
fn rough_box_is_rect_and_points() {
    let m = markup_from_value(&json!({"type":"note","pts":[[1,2],[3,4]],"rect":[10,20,30,40]}));
    assert_eq!(rough_box(&m), Some([1.0, 2.0, 30.0, 40.0]));
    assert_eq!(m.rough_box(), Some([1.0, 2.0, 30.0, 40.0]));
    let r = markup_from_value(&json!({"type":"image","rect":[5,6,7,8]}));
    assert_eq!(rough_box(&r), Some([5.0, 6.0, 7.0, 8.0]));
    let empty = markup_from_value(&json!({"type":"note"}));
    assert_eq!(rough_box(&empty), None);
}

#[test]
fn default_scope_notes_are_not_shared_and_hide_with_the_switch() {
    let mut st = Store::new();
    st.default_scope = Some("note".into());
    let f = map(json!({"sheet":"s:0","type":"rect","rect":[0.0,0.0,10.0,10.0]}));
    let id = st.change("add", |tx| Ok(tx.add_fields(&f)?.id)).unwrap_or_default();
    let note = st.get(&id).cloned().unwrap();
    assert_eq!(note.scope.as_deref(), Some("note"));
    // a foreign annotation takes no scope
    let ff = map(json!({"sheet":"s:0","type":"foreign"}));
    let fid = st.change("add", |tx| Ok(tx.add_fields(&ff)?.id)).unwrap_or_default();
    assert!(st.get(&fid).is_some_and(|m| m.scope.is_none()));
    // a markup whose own scope is set keeps it
    let pf = map(json!({"sheet":"s:0","type":"rect","scope":"private","rect":[0.0,0.0,2.0,2.0]}));
    let pid = st.change("add", |tx| Ok(tx.add_fields(&pf)?.id)).unwrap_or_default();
    assert_eq!(st.get(&pid).and_then(|m| m.scope.as_deref()), Some("private"));

    // `onSheet`/`all` leave notes out; `everyOn`/`everything` see them
    assert_eq!(st.on_sheet("s:0").len(), 1, "only the foreign one is shared by scope (it has no scope)");
    assert_eq!(st.every_on("s:0").len(), 3);
    assert_eq!(st.all().len(), 1);
    assert_eq!(st.everything().len(), 3);

    // `shown`: the switch hides notes, not regular markups
    assert!(st.shown(&note));
    st.notes_shown = false;
    assert!(!st.shown(&note));
    st.default_scope = None;
    let rf = map(json!({"sheet":"s:0","type":"rect","rect":[0.0,0.0,1.0,1.0]}));
    let rid = st.change("add", |tx| Ok(tx.add_fields(&rf)?.id)).unwrap_or_default();
    let reg = st.get(&rid).cloned().unwrap();
    assert!(reg.scope.is_none());
    assert!(st.shown(&reg));
    st.notes_shown = true;
    assert!(st.shown(&note));

    // clearing the scope ("regular") puts it back among the shared markups
    let mut patch = Map::new();
    patch.insert("scope".into(), Value::Null);
    st.change("scope", |tx| {
        tx.update(&id, &patch, true);
        Ok(())
    })
    .unwrap_or_default();
    assert!(st.get(&id).is_some_and(|m| m.scope.is_none()));
    assert_eq!(st.on_sheet("s:0").len(), 3);
}

#[test]
fn private_notes_seal_by_page_index_and_open_on_their_sheet() {
    let mut store = Mem(None);
    let mut rng = Rng;
    let mut kc = Keychain::new(&mut store, &mut rng);
    assert_eq!(kc.unlock("correct horse battery staple", true, &[]).get("ok").and_then(Value::as_bool), Some(true));
    let keys = vec!["f1:0".to_string(), "f1:1".to_string()];
    let index = |s: &str| keys.iter().position(|k| k == s);
    let private = markup_from_value(&json!({"id":"p1","type":"note","scope":"private","sheet":"f1:1","text":"secret","pts":[[1,1]]}));
    let plain = markup_from_value(&json!({"id":"n1","type":"note","scope":"note","sheet":"f1:0","text":"note"}));
    let blob = seal_private_on_pages(&[private, plain], "Ada", &mut kc, &index).unwrap().unwrap();
    assert!(blob.as_object().is_some());
    assert_eq!(blob["f"], json!("cc-private-notes"), "the private notes are sealed, not in clear");
    assert!(blob.get("markups").is_none(), "the markups are ciphertext");
    let (add, left, left_blobs) = adopt_lists_on_pages(&kc, std::slice::from_ref(&blob), &[], &keys);
    assert_eq!(add.len(), 1);
    assert_eq!(add[0].sheet(), "f1:1");
    assert_eq!(add[0].scope.as_deref(), Some("private"));
    assert_eq!(add[0].text, "secret");
    assert!(left.is_empty());
    assert!(left_blobs.is_empty());
    // a blob that does not open stays on the file's sealed list
    let bad = json!({"f":"cc-private-notes","v":1,"it":600000,"salt":"AAAAAAAAAAAAAAAAAAAAAA==","iv":"AAAAAAAAAAAAAAAA","ct":"AQID"});
    let (add2, left2, _) = adopt_lists_on_pages(&kc, std::slice::from_ref(&bad), &[], &keys);
    assert!(add2.is_empty());
    assert_eq!(left2.len(), 1);
    // no private notes: no blob at all
    let regular = markup_from_value(&json!({"type":"rect","sheet":"f1:0","rect":[0.0,0.0,1.0,1.0]}));
    assert!(seal_private_on_pages(&[regular], "Ada", &mut kc, &index).unwrap().is_none());
}
