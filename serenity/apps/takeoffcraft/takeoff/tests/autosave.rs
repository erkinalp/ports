//! `app-autosave.js`'s interval/size/key helpers.

use cc_takeoff::autosave::*;
use serde_json::json;

#[test]
fn interval_and_size_follow_the_js() {
    assert_eq!(clamp_seconds(0.0, 2.0), 1.0);
    assert_eq!(clamp_seconds(900.0, 2.0), 600.0);
    assert_eq!(clamp_seconds(f64::NAN, 2.0), 2.0);
    assert_eq!(read_interval(None), None);
    let r = read_interval(Some(&json!({"asDelay": 5, "asMax": 0}))).unwrap_or(json!(null));
    assert_eq!(r, json!({"delay": 5000.0, "maxWait": 5000.0}));
    assert_eq!(rec_key("takeoff", "s1", "d1"), "takeoff:s1:d1");
    assert_eq!(new_id_from(Some("u"), &[0; 16]), "u");
    assert_eq!(new_id_from(None, &[0x01; 16]), "01010101010101010101010101010101");
    assert_eq!(size_of(&json!("abc")), 6.0);
    assert_eq!(size_of(&json!(null)), 0.0);
    assert_eq!(size_of(&json!({"a": 1})), 14.0);
}

#[test]
fn split_data_and_public_rec_follow_the_js() {
    let data = json!({"chunks": [["a","xxxx"],["b","yyyy"],["c","zzzz"]], "head": 1});
    let sp = split_data(&data, 100.0, 10.0, 16.0).unwrap_or(json!(null));
    assert_eq!(sp.get("marker").and_then(|m| m.get("__parts")).and_then(|v| v.as_u64()), Some(2));
    assert_eq!(sp.get("marker").and_then(|m| m.get("__field")).and_then(|v| v.as_str()), Some("chunks"));
    assert_eq!(sp.get("parts").and_then(|v| v.as_array()).map(|a| a.len()), Some(2));
    assert_eq!(split_data(&data, 5.0, 10.0, 16.0), None);
    assert_eq!(split_data(&json!({"x": [1]}), 100.0, 10.0, 16.0), None);
    let rec =
        public_rec(&json!({"key":"k","app":"takeoff~j","session":"s","doc":"d","name":"n","savedAt":1,"size":2,"format":1,"journal":true}));
    assert_eq!(rec.get("app").and_then(|v| v.as_str()), Some("takeoff"));
    let rec =
        public_rec(&json!({"key":"k","app":"takeoff","session":"s","doc":"d","name":"n","savedAt":1,"size":2,"format":1,"meta":{"x":1}}));
    assert_eq!(rec.get("meta"), Some(&json!({"x":1})));
}

#[test]
fn orphan_selection_keeps_newest_and_drops_old() {
    let recs = vec![
        json!({"key":"a","session":"live","savedAt":100.0}),
        json!({"key":"b","session":"dead1","savedAt":900.0}),
        json!({"key":"c","session":"dead2","savedAt":800.0}),
        json!({"key":"d","session":"dead3","savedAt":1.0}),
    ];
    let live = vec!["live".to_string()];
    let (keep, drop) = orphans(&recs, &live, 1000.0, 1.0, 1);
    assert_eq!(keep.len(), 1);
    assert_eq!(keep[0].get("key").and_then(|v| v.as_str()), Some("b"));
    assert_eq!(drop.len(), 2);
}

#[test]
fn memory_store_keeps_index_data_and_beats() {
    use cc_takeoff::autosave::MemoryStore;
    let mut s = MemoryStore::default();
    s.put_index(json!({"key":"k1","app":"takeoff","session":"s","doc":"d"}));
    s.put_data("k1", json!({"x": 1}));
    s.put_data("other", json!(2));
    assert_eq!(s.index("takeoff").len(), 1);
    assert_eq!(s.index("other"), Vec::<serde_json::Value>::new());
    assert_eq!(s.get_data("k1"), Some(json!({"x": 1})));
    s.put_beat("takeoff", "s", 100.0);
    assert_eq!(s.beats("takeoff").len(), 1);
    s.del_beat("takeoff", "s");
    assert!(s.beats("takeoff").is_empty());
    s.del("k1");
    assert!(s.index("takeoff").is_empty());
    assert_eq!(s.get_data("k1"), None);
}

#[test]
fn live_sessions_count_fresh_beats_only() {
    use cc_takeoff::autosave::live_sessions;
    let beats = vec![json!({"session":"a","beat":950.0}), json!({"session":"b","beat":100.0}), json!({"session":"c","beat":901.0})];
    let live = live_sessions(&beats, 1000.0, 100.0, "me");
    assert_eq!(live, vec!["me".to_string(), "a".to_string(), "c".to_string()]);
}

#[test]
fn save_wait_is_the_delay_capped_by_max_wait() {
    use cc_takeoff::autosave::save_wait;
    assert_eq!(save_wait(1000.0, None, 2000.0, 30000.0), 2000.0);
    assert_eq!(save_wait(1000.0, Some(0.0), 2000.0, 30000.0), 2000.0);
    assert_eq!(save_wait(29000.0, Some(0.0), 2000.0, 30000.0), 1000.0);
    assert_eq!(save_wait(40000.0, Some(0.0), 2000.0, 30000.0), 0.0);
}

#[test]
fn doc_state_tracks_revisions_and_generations() {
    use cc_takeoff::autosave::DocState;
    let mut d = DocState::default();
    assert!(d.changed(100.0));
    assert_eq!(d.rev, 1);
    assert_eq!(d.first_dirty, Some(100.0));
    assert_eq!(d.wait(100.0, 2000.0, 30000.0), 2000.0);
    let captured = d.rev;
    assert!(d.changed(500.0));
    d.saved(captured, 600.0);
    assert!(d.dirty);
    assert_eq!(d.saved_at, Some(600.0));
    d.saved(d.rev, 700.0);
    assert!(!d.dirty && d.first_dirty.is_none());
    let g = d.clean();
    assert_eq!(g, 1);
    d.closed = true;
    assert!(!d.changed(800.0));
}

#[test]
fn apply_interval_takes_the_setting_or_built_in_defaults() {
    use cc_takeoff::autosave::*;
    let (d, m, c) = apply_interval(DELAY, MAX_WAIT, Some(&json!({"delay": 5000.0, "maxWait": 20000.0})));
    assert_eq!((d, m, c), (5000.0, 20000.0, true));
    let (d, m, c) = apply_interval(5000.0, 20000.0, Some(&json!({"delay": 5000.0, "maxWait": 20000.0})));
    assert_eq!((d, m, c), (5000.0, 20000.0, false));
    let (d, m, c) = apply_interval(5000.0, 20000.0, None);
    assert_eq!((d, m, c), (DELAY, MAX_WAIT, true));
}

#[test]
fn big_records_split_into_parts_and_rejoin() {
    let mut s = MemoryStore::default();
    let data = json!({"kind":"chunks","v":1,"chunks":[["a","xxxx"],["b","yyyy"],["c","zzzz"]],"head":1});
    let n = s.put_big_with("k", &data, 100.0, 10.0, 16.0);
    assert_eq!(n, 2);
    assert_eq!(s.get_data("k").unwrap_or(json!(null)).get("__parts"), Some(&json!(2)));
    assert!(s.get_data("k").unwrap_or(json!(null)).get("chunks").is_none());
    assert_eq!(s.get_data("k~p0"), Some(json!([["a", "xxxx"], ["b", "yyyy"]])));
    assert_eq!(s.get_data("k~p1"), Some(json!([["c", "zzzz"]])));
    assert_eq!(s.get_big("k"), Some(data.clone()));
    // a payload under the limit is written whole; getBig returns it as it is
    assert_eq!(s.put_big("small", &json!({"x": 1}), 1.0), 0);
    assert_eq!(s.get_big("small"), Some(json!({"x": 1})));
    assert_eq!(s.get_big("missing"), None);
    // a missing part means the copy is gone
    s.put_data("k~p1", json!([]));
    let mut s2 = MemoryStore::default();
    s2.put_data("m", json!({"kind":"chunks","__parts":2,"__field":"chunks"}));
    s2.put_data("m~p0", json!([["a", "x"]]));
    assert_eq!(s2.get_big("m"), None);
    // delBig removes the parts and the marker
    s.del_big("k", 2);
    assert_eq!(s.get_data("k"), None);
    assert_eq!(s.get_data("k~p0"), None);
    assert_eq!(s.get_data("k~p1"), None);
}

#[test]
fn deleting_a_journal_record_removes_its_change_and_base_parts() {
    let rec = json!({"key":"app:s:d","app":"app","session":"s","doc":"d","journal":true,"gen":2,"segs":1,"parts":1,"bigSegs":{"0":1}});
    assert_eq!(data_key(&rec), "app:s:d@2");
    assert_eq!(seg_key(&rec, 0), "app:s:d@2#0");
    assert_eq!(part_key("k", 3), "k~p3");
    let mut s = MemoryStore::default();
    s.put_index(rec.clone());
    let dk = data_key(&rec);
    s.put_data(&dk, json!({"kind":"chunks","chunks":[]}));
    s.put_data(&part_key(&dk, 0), json!([["a", "x"]]));
    let sk = seg_key(&rec, 0);
    s.put_data(&sk, json!({"kind":"chunks-delta","set":[],"del":[]}));
    s.put_data(&part_key(&sk, 0), json!([["b", "y"]]));
    // a plain record deletes only its index entry and data
    let plain = json!({"key":"app:s:p","app":"app","session":"s","doc":"p"});
    s.put_index(plain.clone());
    s.put_data("app:s:p", json!({"x": 1}));
    s.del_record(&plain);
    assert_eq!(s.get_data("app:s:p"), None);
    // the journal: index entry, seg 0 (parts 1) and the base (parts 1)
    s.del_record(&rec);
    assert!(s.index("app").is_empty());
    assert_eq!(s.get_data(&dk), None);
    assert_eq!(s.get_data(&part_key(&dk, 0)), None);
    assert_eq!(s.get_data(&sk), None);
    assert_eq!(s.get_data(&part_key(&sk, 0)), None);
}

#[test]
fn records_load_and_discard_recover_a_copy() {
    let mut s = MemoryStore::default();
    // a plain copy
    s.put_index(
        json!({"key":"takeoff:s1:d1","app":"takeoff","session":"s1","doc":"d1","name":"Kitchen","savedAt":100.0,"size":4.0,"format":1}),
    );
    s.put_data("takeoff:s1:d1", json!({"x": 1}));
    // a journal copy: its index record is under takeoff~j, its base carries generation 2 and is split in parts
    let j = json!({"key":"takeoff:s2:d2","app":"takeoff~j","session":"s2","doc":"d2","name":"House","savedAt":200.0,"size":8.0,"format":1,"journal":true,"gen":2,"segs":2,"parts":1});
    s.put_index(j.clone());
    s.put_data("takeoff:s2:d2@2", json!({"kind":"chunks","__parts":1,"__field":"chunks"}));
    s.put_data("takeoff:s2:d2@2~p0", json!([["k:name", "\"House\""]]));
    s.put_data("takeoff:s2:d2@2#0", json!({"kind":"chunks-delta","v":1,"set":[],"del":[]}));
    // segment 1 is missing: the copy ends at the last whole state before it
    assert_eq!(s.records("takeoff").len(), 2);
    let plain = s.load_record("takeoff", "takeoff:s1:d1").unwrap_or(json!(null));
    assert_eq!(plain["data"], json!({"x": 1}));
    assert_eq!(plain["name"], "Kitchen");
    let jl = s.load_record("takeoff", "takeoff:s2:d2").unwrap_or(json!(null));
    assert_eq!(jl["app"], "takeoff");
    assert_eq!(jl["data"]["chunks"], json!([["k:name", "\"House\""]]));
    assert_eq!(jl["segments"].as_array().map(Vec::len), Some(1));
    // a base with a missing part is gone
    s.put_data("takeoff:s2:d2@2", json!({"kind":"chunks","__parts":2,"__field":"chunks"}));
    assert_eq!(s.load_record("takeoff", "takeoff:s2:d2"), None);
    // discard removes the copy: a plain one's index and data, a journal's changes and base/parts
    s.discard("takeoff", "takeoff:s1:d1");
    assert!(s.get_data("takeoff:s1:d1").is_none());
    s.discard("takeoff", "takeoff:s2:d2");
    assert_eq!(s.load_record("takeoff", "takeoff:s2:d2"), None);
    assert!(s.records("takeoff").is_empty());
    assert!(s.get_data("takeoff:s2:d2@2").is_none());
    assert!(s.get_data("takeoff:s2:d2@2~p0").is_none());
    assert!(s.get_data("takeoff:s2:d2@2#0").is_none());
}

#[test]
fn the_recovery_dialog_state_follows_offer() {
    use cc_takeoff::autosave::Recovery;
    let rows = vec![
        json!({"key":"a","name":"A","savedAt":3.0}),
        json!({"key":"b","name":"B","savedAt":2.0}),
        json!({"key":"c","name":"C","savedAt":1.0}),
    ];
    let mut r = Recovery::new(&rows);
    assert_eq!((r.rows_left(), r.closed), (3, false));
    // recover one: it leaves the list and counts as recovered
    let got = r.recover("b").unwrap_or(json!(null));
    assert_eq!(got.get("key"), Some(&json!("b")));
    assert_eq!(r.rows_left(), 2);
    assert!(r.recover("zz").is_none());
    assert_eq!(r.result()["recovered"], json!(1.0));
    // discard one; discarding it again is refused
    assert!(r.discard("a"));
    assert!(!r.discard("a"));
    assert_eq!(r.result()["discarded"], json!(1.0));
    // discard all: the last row, then the dialog closes with nothing kept
    assert_eq!(r.discard_all(), vec!["c".to_string()]);
    assert!(r.closed);
    assert_eq!(r.result()["kept"], json!(0.0));
    assert_eq!(r.result()["discarded"], json!(2.0));
    // "Not now" closes and keeps every copy
    let mut r2 = Recovery::new(&rows);
    r2.later();
    assert!(r2.closed);
    assert_eq!(r2.result()["kept"], json!(3.0));
    assert_eq!(r2.rows_left(), 3);
    // no orphans: closed at once; recovering the last row closes the dialog
    let r3 = Recovery::new(&[]);
    assert!(r3.closed && r3.rows_left() == 0);
    let mut r4 = Recovery::new(&[json!({"key":"x"})]);
    assert!(r4.recover("x").is_some());
    assert!(r4.closed);
}

#[test]
fn the_takeoffcraft_autosave_pdf_hooks() {
    use cc_takeoff::autosave::{AUTOSAVE_PDF_MAX, takeoff_extras, takeoff_meta};
    assert_eq!(AUTOSAVE_PDF_MAX, 64.0 * 1024.0 * 1024.0);
    let files = vec![("a.pdf".to_string(), 1000.0), ("b.pdf".to_string(), 2000.0)];
    let m = takeoff_meta("Takeoff", &files);
    assert_eq!(m, json!({"name": "Takeoff", "pdfs": ["a.pdf", "b.pdf"], "kept": 2.0}));
    // over the cap nothing is kept, but every name is listed
    let big = vec![("a.pdf".to_string(), AUTOSAVE_PDF_MAX), ("b.pdf".to_string(), 1.0)];
    let mb = takeoff_meta("Takeoff", &big);
    assert_eq!(mb["kept"], json!(0.0));
    assert_eq!(mb["pdfs"], json!(["a.pdf", "b.pdf"]));
    // at the cap exactly the PDFs still travel
    let at = vec![("a.pdf".to_string(), AUTOSAVE_PDF_MAX)];
    assert_eq!(takeoff_meta("T", &at)["kept"], json!(1.0));
    // the extras: the PDFs and names, and keys past the file count cleared
    let three = vec![("a.pdf".to_string(), 10.0, "P0".to_string()), ("b.pdf".to_string(), 20.0, "P1".to_string())];
    let ex = takeoff_extras(
        &three,
        &["x:pdf:0".to_string(), "x:name:1".to_string(), "x:name:2".to_string(), "x:pic:3".to_string(), "x:noidx".to_string()],
    );
    let get = |k: &str| ex.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(get("x:pdf:0"), Some(Some("P0".to_string())));
    assert_eq!(get("x:pdf:1"), Some(Some("P1".to_string())));
    assert_eq!(get("x:name:0"), Some(Some("a.pdf".to_string())));
    assert_eq!(get("x:name:1"), Some(Some("b.pdf".to_string())));
    assert_eq!(get("x:name:2"), Some(None), "a key past the file count is cleared");
    assert_eq!(get("x:pic:3"), Some(None));
    assert_eq!(get("x:noidx"), None, "no index: left as it is");
    // over the cap the pdf keys are set to None, the names stay
    let over = vec![("a.pdf".to_string(), AUTOSAVE_PDF_MAX + 1.0, "P0".to_string())];
    let ex2 = takeoff_extras(&over, &[]);
    assert_eq!(ex2.iter().find(|(n, _)| n == "x:pdf:0").map(|(_, v)| v.clone()), Some(None));
    assert_eq!(ex2.iter().find(|(n, _)| n == "x:name:0").map(|(_, v)| v.clone()), Some(Some("a.pdf".to_string())));
}

#[test]
fn the_journal_picks_a_base_or_a_delta() {
    use cc_takeoff::autosave::{JOURNAL_MAX_SEGS, JOURNAL_MIN, JOURNAL_RATIO, journal_epoch_changed, journal_full};
    assert_eq!(JOURNAL_RATIO, 0.5);
    assert_eq!(JOURNAL_MIN, 262144.0);
    assert_eq!(JOURNAL_MAX_SEGS, 400.0);
    let base = json!({"epoch": "1:1", "segs": 0.0, "baseBytes": 1_000_000.0, "segBytes": 0.0});
    assert!(journal_full(None, Some("1:1")), "no base yet: the first write is a base");
    assert!(!journal_full(Some(&base), Some("1:1")));
    assert!(journal_full(Some(&base), Some("1:2")), "another document or a new baseline");
    // no epoch function: both sides are null, so the epoch does not force a base
    let no_epoch = json!({"segs": 0.0, "baseBytes": 1000.0, "segBytes": 0.0});
    assert!(!journal_full(Some(&no_epoch), None));
    assert!(journal_full(Some(&no_epoch), Some("1:1")));
    // 400 deltas force a base; 399 do not by count
    let many = json!({"epoch": "e", "segs": 400.0, "baseBytes": 1_000_000_000.0, "segBytes": 0.0});
    assert!(journal_full(Some(&many), Some("e")));
    let many2 = json!({"epoch": "e", "segs": 399.0, "baseBytes": 1_000_000_000.0, "segBytes": 0.0});
    assert!(!journal_full(Some(&many2), Some("e")));
    // half the base's bytes (at least 256 KB)
    let half = json!({"epoch": "e", "segs": 1.0, "baseBytes": 1_000_000.0, "segBytes": 500_000.0});
    assert!(!journal_full(Some(&half), Some("e")), "exactly half is not over");
    let over = json!({"epoch": "e", "segs": 1.0, "baseBytes": 1_000_000.0, "segBytes": 500_001.0});
    assert!(journal_full(Some(&over), Some("e")));
    let small_base = json!({"epoch": "e", "segs": 1.0, "baseBytes": 1000.0, "segBytes": 262_144.0});
    assert!(!journal_full(Some(&small_base), Some("e")), "the 256 KB floor holds at exactly 262144");
    let small_over = json!({"epoch": "e", "segs": 1.0, "baseBytes": 1000.0, "segBytes": 262_145.0});
    assert!(journal_full(Some(&small_over), Some("e")));
    // the second look after a delta
    assert!(journal_epoch_changed(None, Some("e")));
    assert!(!journal_epoch_changed(Some(&base), Some("1:1")));
    assert!(journal_epoch_changed(Some(&base), Some("1:2")));
    assert!(!journal_epoch_changed(Some(&no_epoch), None));
}

#[test]
fn a_closed_document_is_clean_and_takes_no_more_changes() {
    use cc_takeoff::autosave::DocState;
    let mut d = DocState::default();
    assert_eq!(d.name, "");
    d.rename("Takeoff 1");
    assert_eq!(d.name, "Takeoff 1");
    assert!(d.changed(1000.0));
    assert!(d.dirty);
    assert_eq!(d.rev, 1);
    assert_eq!(d.first_dirty, Some(1000.0));
    d.saved(1, 1500.0);
    assert!(!d.dirty);
    assert_eq!(d.saved_at, Some(1500.0));
    // a write in flight from before the close must not bring the copy back: the generation moves
    let g0 = d.generation;
    let g = d.close();
    assert_eq!(g, g0 + 1);
    assert!(d.closed);
    assert!(!d.dirty);
    assert!(d.first_dirty.is_none());
    assert!(d.saved_at.is_none());
    assert!(!d.changed(2000.0), "a closed doc takes no more changes");
    assert_eq!(d.rev, 1);
    d.rename("Gone");
    assert_eq!(d.name, "Gone");
}

#[test]
fn the_store_adapter_trait_covers_memory_store() {
    use cc_takeoff::autosave::{MemoryStore, Store, rec_key};
    let mut mem = MemoryStore::default();
    // driven through the trait, as a desktop folder or web IndexedDB driver would be
    let st: &mut dyn Store = &mut mem;
    let key = rec_key("takeoffcraft", "s1", "takeoff");
    assert_eq!(key, "takeoffcraft:s1:takeoff");
    st.put_index(json!({"key": key, "format": 1, "app": "takeoffcraft", "session": "s1", "doc": "takeoff", "name": "T", "savedAt": 10.0, "size": 3.0}));
    st.put_data(&key, json!({"kind": "chunks"}));
    assert_eq!(st.index("takeoffcraft").len(), 1);
    assert!(st.index("markupcraft").is_empty());
    assert_eq!(st.get_data(&key), Some(json!({"kind": "chunks"})));
    assert_eq!(st.get_data("missing"), None);
    st.put_beat("takeoffcraft", "s1", 100.0);
    assert_eq!(st.beats("takeoffcraft").len(), 1);
    st.del_beat("takeoffcraft", "s1");
    assert!(st.beats("takeoffcraft").is_empty());
    st.del(&key);
    assert!(st.index("takeoffcraft").is_empty());
    assert!(st.get_data(&key).is_none());
}

#[test]
fn the_kv_store_drives_an_autosave_adapter() {
    use cc_takeoff::autosave::{KvOp, KvStore, Store, rec_key};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;
    let map = Rc::new(RefCell::new(BTreeMap::<String, Vec<u8>>::new()));
    let m = map.clone();
    let kv: Box<dyn FnMut(KvOp) -> Result<Option<Vec<u8>>, String>> = Box::new(move |op| match op {
        KvOp::Put(k, v) => {
            m.borrow_mut().insert(k, v);
            Ok(None)
        }
        KvOp::Get(k) => Ok(m.borrow().get(&k).cloned()),
        KvOp::Delete(k) => {
            m.borrow_mut().remove(&k);
            Ok(None)
        }
        KvOp::List => {
            let keys: Vec<String> = m.borrow().keys().cloned().collect();
            Ok(Some(keys.join("\n").into_bytes()))
        }
    });
    let mut st = KvStore::new(kv);
    let key = rec_key("takeoffcraft", "s1", "takeoff");
    st.put_index(json!({"key": key, "format": 1, "app": "takeoffcraft", "session": "s1", "doc": "takeoff", "name": "T", "savedAt": 10.0, "size": 3.0}));
    st.put_index(
        json!({"key": rec_key("markupcraft", "s1", "d"), "format": 1, "app": "markupcraft", "session": "s1", "doc": "d", "name": "M"}),
    );
    st.put_data(&key, json!({"kind": "chunks", "v": 1}));
    assert_eq!(st.index("takeoffcraft").len(), 1);
    assert_eq!(st.index("markupcraft").len(), 1);
    assert!(st.index("other").is_empty());
    assert_eq!(st.get_data(&key), Some(json!({"kind": "chunks", "v": 1})));
    assert_eq!(st.get_data("nope"), None);
    st.put_beat("takeoffcraft", "s1", 100.0);
    let bs = st.beats("takeoffcraft");
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0]["beat"], json!(100.0));
    assert_eq!(bs[0]["session"], json!("s1"));
    assert!(st.beats("markupcraft").is_empty());
    st.del_beat("takeoffcraft", "s1");
    assert!(st.beats("takeoffcraft").is_empty());
    st.del(&key);
    assert!(st.index("takeoffcraft").is_empty());
    assert_eq!(st.get_data(&key), None);
    assert_eq!(st.index("markupcraft").len(), 1, "another app's record is untouched");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_folder_kv_drives_an_autosave_adapter() {
    use cc_takeoff::autosave::{KvStore, Store, folder_kv, rec_key};
    let nano = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("cc-autosave-test-{}-{nano}", std::process::id()));
    let mut st = KvStore::new(folder_kv(&dir));
    let key = rec_key("takeoffcraft", "s1", "takeoff");
    st.put_index(json!({"key": key, "format": 1, "app": "takeoffcraft", "session": "s1", "doc": "takeoff", "name": "T", "savedAt": 10.0, "size": 3.0}));
    st.put_data(&key, json!({"kind": "chunks", "v": 1}));
    assert_eq!(st.index("takeoffcraft").len(), 1);
    assert_eq!(st.get_data(&key), Some(json!({"kind": "chunks", "v": 1})));
    st.put_beat("takeoffcraft", "s1", 100.0);
    assert_eq!(st.beats("takeoffcraft").len(), 1);
    st.del(&key);
    st.del_beat("takeoffcraft", "s1");
    assert!(st.index("takeoffcraft").is_empty());
    assert!(st.beats("takeoffcraft").is_empty());
    assert_eq!(st.get_data(&key), None);
    // the folder holds one file per key; a file that is not a key's hex is ignored by List
    std::fs::write(dir.join("not-hex"), b"x").unwrap_or_default();
    assert!(st.index("takeoffcraft").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_journal_records_and_base_state_follow_write_journal() {
    use cc_takeoff::autosave::*;
    let rec = journal_base_record("takeoffcraft", "s1", "takeoff", "T", 1000.0, 500_000.0, json!({"name": "T"}), "abcd1234");
    assert_eq!(rec["key"], json!("takeoffcraft:s1:takeoff"));
    assert_eq!(rec["app"], json!("takeoffcraft~j"));
    assert_eq!(rec["format"], json!(2.0));
    assert_eq!(rec["journal"], json!(true));
    assert_eq!(rec["gen"], json!("abcd1234"));
    assert_eq!(rec["segs"], json!(0.0));
    assert_eq!(data_key(&rec), "takeoffcraft:s1:takeoff@abcd1234", "a journal base's data key carries the generation");
    assert_eq!(seg_key(&rec, 2), "takeoffcraft:s1:takeoff@abcd1234#2");
    // a delta: total size grows, segs+1, bigSegs at the old count
    let d1 = journal_delta_record(&rec, "T2", 2000.0, 1000.0, json!({"name": "T2"}), Some(&json!([1, 2])));
    assert_eq!(d1["segs"], json!(1.0));
    assert_eq!(d1["size"], json!(501_000.0));
    assert_eq!(d1["name"], json!("T2"));
    assert_eq!(d1["bigSegs"]["0"], json!([1, 2]));
    let d2 = journal_delta_record(&d1, "T3", 3000.0, 500.0, json!({"name": "T3"}), Some(&json!([3])));
    assert_eq!(d2["segs"], json!(2.0));
    assert_eq!(d2["size"], json!(501_500.0));
    assert_eq!(d2["bigSegs"]["0"], json!([1, 2]));
    assert_eq!(d2["bigSegs"]["1"], json!([3]));
    // the base state: a base starts at zero segments/bytes, each delta adds to them
    let mut b = journal_base_written("e1", 500_000.0);
    assert!(!journal_full(Some(&b), Some("e1")));
    b = journal_delta_written(&b, 150_000.0);
    assert_eq!(b["segs"], json!(1.0));
    assert_eq!(b["segBytes"], json!(150_000.0));
    assert!(!journal_full(Some(&b), Some("e1")), "under half of the base");
    b = journal_delta_written(&b, 120_000.0);
    assert_eq!(b["segBytes"], json!(270_000.0));
    assert!(journal_full(Some(&b), Some("e1")), "past max(256 KB, half the base): a new base");
    // another epoch: a new base at once
    assert!(journal_full(Some(&b), Some("e2")));
}

#[test]
fn write_journal_writes_a_base_then_deltas_through_the_store() {
    use cc_takeoff::autosave::*;
    use cc_takeoff::history::ChunkHistory;
    use cc_takeoff::journal::ChunkJournal;
    use serde_json::Value;
    let spec = json!({ "arrays": { "items": "id" } });
    let mut h = ChunkHistory::new(spec, 200, 96e6, 20);
    let mut st = json!({"name": "A", "items": [{"id": "a", "n": 1}]});
    h.reset(&st);
    let mut j = ChunkJournal::new(h, Some(json!({"name": "A"})));
    let meta = json!({"name": "A"});
    let mut base: Option<Value> = None;
    let mut rec: Option<Value> = None;
    let mut store = MemoryStore::default();
    // the first write is a base
    let w = write_journal(&mut store, &mut j, "takeoffcraft", "s1", "takeoff", "A", &meta, &mut base, &mut rec, 1000.0, "gen1")
        .unwrap_or(Value::Null);
    assert_eq!(w["savedAt"], json!(1000.0));
    let r1 = rec.clone().unwrap_or(Value::Null);
    assert_eq!(r1["format"], json!(2.0));
    assert_eq!(r1["app"], json!("takeoffcraft~j"));
    assert_eq!(r1["segs"], json!(0.0));
    assert_eq!(r1["gen"], json!("gen1"));
    assert_eq!(store.index("takeoffcraft~j").len(), 1);
    assert!(get_big(&mut store, &data_key(&r1)).is_some(), "the base data is in the store");
    assert_eq!(base.as_ref().and_then(|b| b.get("segs")).and_then(Value::as_f64), Some(0.0));
    // no changes: nothing to write
    assert!(write_journal(&mut store, &mut j, "takeoffcraft", "s1", "takeoff", "A", &meta, &mut base, &mut rec, 1500.0, "gen1").is_none());
    // a change: a delta segment under the base's generation
    st["name"] = json!("B");
    assert!(j.h.commit(&st, "Rename", None, false).unwrap_or(None).is_some());
    let w2 =
        write_journal(&mut store, &mut j, "takeoffcraft", "s1", "takeoff", "B", &json!({"name": "B"}), &mut base, &mut rec, 2000.0, "gen1")
            .unwrap_or(Value::Null);
    assert_eq!(w2["savedAt"], json!(2000.0));
    let r2 = rec.clone().unwrap_or(Value::Null);
    assert_eq!(r2["segs"], json!(1.0));
    assert_eq!(r2["name"], json!("B"));
    assert_eq!(r2["gen"], json!("gen1"));
    assert!(get_big(&mut store, &seg_key(&r2, 0)).is_some(), "the segment is in the store");
    assert_eq!(base.as_ref().and_then(|b| b.get("segs")).and_then(Value::as_f64), Some(1.0));
    assert!(base.as_ref().and_then(|b| b.get("segBytes")).and_then(Value::as_f64).unwrap_or(0.0) > 0.0);
    // a new baseline (reset): the epoch changes, so a new base is written and the old data removed
    let old_data = data_key(&r2);
    let old_seg = seg_key(&r2, 0);
    let mut st2 = json!({"name": "C", "items": [{"id": "a", "n": 1}]});
    j.h.reset(&st2);
    let w3 = write_journal(&mut store, &mut j, "takeoffcraft", "s1", "takeoff", "C", &meta, &mut base, &mut rec, 3000.0, "gen2")
        .unwrap_or(Value::Null);
    assert_eq!(w3["savedAt"], json!(3000.0));
    let r3 = rec.clone().unwrap_or(Value::Null);
    assert_eq!(r3["gen"], json!("gen2"));
    assert_eq!(r3["segs"], json!(0.0));
    assert!(get_big(&mut store, &old_data).is_none(), "the old base's data went");
    assert!(MemoryStore::get_data(&mut store, &old_seg).is_none(), "the old segments went");
    // deleting the record clears the index and its data
    del_record(&mut store, &r3);
    assert!(store.index("takeoffcraft~j").is_empty());
    assert!(get_big(&mut store, &data_key(&r3)).is_none());
    let _ = st2;
}

#[test]
fn the_takeoff_document_changes_saves_cleans_and_closes() {
    use cc_takeoff::autosave::*;
    use cc_takeoff::history::ChunkHistory;
    use cc_takeoff::journal::ChunkJournal;
    use serde_json::Value;
    let spec = json!({ "arrays": { "items": "id" } });
    let mut h = ChunkHistory::new(spec, 200, 96e6, 20);
    let mut st = json!({"name": "A", "items": [{"id": "a", "n": 1}]});
    h.reset(&st);
    let j = ChunkJournal::new(h, Some(json!({"name": "A"})));
    let mut doc = TakeoffDoc::new("takeoffcraft", "s1", "takeoff", "A", j, Some(json!({"name": "A"})));
    let mut store = MemoryStore::default();
    // a change: the wait is min(delay, maxWait from the first unsaved change)
    assert_eq!(doc.changed(1000.0, 2000.0, 30000.0), Some(2000.0));
    assert!(doc.state.dirty);
    assert_eq!(doc.state.rev, 1);
    // save: a base copy, the state saved for that revision
    let w = doc.save(&mut store, 1200.0, "g1").unwrap_or(Value::Null);
    assert_eq!(w["savedAt"], json!(1200.0));
    assert!(!doc.state.dirty);
    assert_eq!(doc.state.saved_at, Some(1200.0));
    assert!(doc.state.first_dirty.is_none());
    assert_eq!(doc.rec.as_ref().and_then(|r| r.get("segs")).and_then(Value::as_f64), Some(0.0));
    assert!(store.index("takeoffcraft~j").len() == 1);
    // no change: save writes nothing
    assert!(doc.save(&mut store, 1300.0, "g1").is_none());
    // another change and a save: a delta under the same base
    st["name"] = json!("B");
    assert!(doc.journal.h.commit(&st, "Rename", None, false).unwrap_or(None).is_some());
    doc.rename("B");
    assert_eq!(doc.changed(2000.0, 2000.0, 30000.0), Some(2000.0));
    let w2 = doc.save(&mut store, 2200.0, "g1").unwrap_or(Value::Null);
    assert_eq!(w2["savedAt"], json!(2200.0));
    assert_eq!(doc.rec.as_ref().and_then(|r| r.get("segs")).and_then(Value::as_f64), Some(1.0));
    assert_eq!(doc.rec.as_ref().and_then(|r| r.get("name")).and_then(Value::as_str), Some("B"));
    // clean: the copy goes, the state is clean, a new generation
    let g0 = doc.state.generation;
    let g = doc.clean(&mut store);
    assert_eq!(g, g0 + 1);
    assert!(doc.rec.is_none());
    assert!(doc.base.is_none());
    assert!(store.index("takeoffcraft~j").is_empty());
    assert!(!doc.state.dirty);
    assert!(doc.save(&mut store, 2500.0, "g2").is_none(), "nothing to write after clean");
    // changed again, then close: clean and closed, and a closed doc takes no more changes
    assert!(doc.changed(3000.0, 2000.0, 30000.0).is_some());
    assert!(doc.save(&mut store, 3200.0, "g3").is_some());
    assert!(doc.close(&mut store) > g);
    assert!(doc.state.closed);
    assert!(doc.changed(4000.0, 2000.0, 30000.0).is_none());
    assert!(store.index("takeoffcraft~j").is_empty());
}
