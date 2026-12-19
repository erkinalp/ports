//! The price memory (`prices.js`, 0.8 EG.68) against the JS module's own answers (run under node on the same cases):
//! the keys, recording a job (and saving it again), the stats, finding and planning, the skipped units, readStore on
//! hostile data, forget and clear.

use cc_takeoff::jv;
use cc_takeoff::prices::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}

const J1: &str = "j0123456789abcdef";
const J2: &str = "jfedcba9876543210";
const J3: &str = "j0000000000000000";

fn state() -> Value {
    json!({ "items": [
        { "id": "a1", "name": "2x4 Stud", "type": "linear", "unit": "LF", "mat": 15000, "lab": 8000, "waste": 500, "given": 0 },
        { "id": "a2", "name": "2x4 Stud", "type": "linear", "unit": "LF", "mat": 10000, "lab": 5000, "waste": 300 },
        { "id": "a3", "name": "Paint", "type": "area", "unit": "SF", "mat": 0, "lab": 0 },
        { "id": "f1", "name": "Permit", "type": "fixed", "unit": "LS", "mat": 0, "lab": 0, "qty": 1 },
        { "id": "c1", "name": "Outlets", "type": "count", "unit": "EA", "mat": 2500, "lab": 1200, "given": 4 }
    ], "marks": [{ "item": "a2" }, { "item": "c1" }] })
}

#[test]
fn keys_and_recording() {
    assert_eq!(key_of("2x4 Stud"), "2x4 stud");
    assert_eq!(key_of("Paint (2 coats)"), "paint 2 coats");
    assert_eq!(key_of("  Café 12mm "), "cafe 12mm");
    let mut st = state();
    let mut store = empty_store();
    let r = record_job(&store, &st, J1, "2026-12-14T10:00:00Z");
    assert_eq!((r.seen, r.changed), (2, 2));
    store = r.store;
    assert!(same(
        &store,
        &json!({ "v": 1, "off": false, "names": {
            "2x4 stud": { "name": "2x4 Stud", "type": "linear", "unit": "LF", "obs": [
                { "job": J1, "at": "2026-12-14T10:00:00Z", "mat": 10000, "lab": 5000, "waste": 300, "unit": "LF" }] },
            "outlets": { "name": "Outlets", "type": "count", "unit": "EA", "obs": [
                { "job": J1, "at": "2026-12-14T10:00:00Z", "mat": 2500, "lab": 1200, "waste": 0, "unit": "EA" }] }
        } })
    ));
    st["items"][1]["mat"] = json!(11000);
    let r = record_job(&store, &st, J2, "2026-12-14T11:00:00Z");
    assert_eq!((r.seen, r.changed), (2, 2));
    store = r.store;
    assert!(same(
        &store["names"]["2x4 stud"],
        &json!({ "name": "2x4 Stud", "type": "linear", "unit": "LF", "obs": [
            { "job": J1, "at": "2026-12-14T10:00:00Z", "mat": 10000, "lab": 5000, "waste": 300, "unit": "LF" },
            { "job": J2, "at": "2026-12-14T11:00:00Z", "mat": 11000, "lab": 5000, "waste": 300, "unit": "LF" }] })
    ));
    let r = record_job(&store, &st, J2, "2026-12-14T11:00:00Z");
    assert_eq!((r.seen, r.changed), (2, 0), "saving the same job again changes nothing");
    let r = record_job(&store, &st, J3, "2026-12-14T12:00:00Z");
    store = r.store;
    assert_eq!(count(&store), 2);
    assert!(same(
        &stats_of(&store["names"]["2x4 stud"]),
        &json!({ "last": { "mat": 11000, "lab": 5000, "waste": 300, "unit": "LF" },
                 "median": { "mat": 11000, "lab": 5000, "waste": 300 }, "min": 15000, "max": 16000,
                 "jobs": 3, "at": "2026-12-14T12:00:00Z" })
    ));
    let off = json!({ "v": 1, "off": true, "names": {} });
    let r = record_job(&off, &st, J4, "x");
    assert_eq!((r.seen, r.changed), (0, 0));
    let r = record_job(&store, &st, "bad", "x");
    assert_eq!((r.seen, r.changed), (0, 0));
}
const J4: &str = "j1111111111111111";

#[test]
fn finding_planning_forgetting() {
    let st = state();
    let store = record_job(&empty_store(), &st, J1, "2026-12-14T10:00:00Z").store;
    let items = vec![
        json!({ "id": "i1", "name": "2x4 stud", "type": "linear", "unit": "LF", "mat": 0, "lab": 0, "waste": 0 }),
        json!({ "id": "i2", "name": "2x4 Stud", "type": "linear", "unit": "SF", "mat": 0, "lab": 0, "waste": 0 }),
        json!({ "id": "i3", "name": "2x4", "type": "linear", "unit": "LF", "mat": 0, "lab": 0, "waste": 0 }),
        json!({ "id": "i4", "name": "Drywall 5/8", "type": "area", "unit": "SF", "mat": 0, "lab": 0, "waste": 0 }),
    ];
    let f = find(&store, &items[0]);
    assert_eq!(f.exact.as_ref().and_then(|e| e.get("name")), Some(&json!("2x4 Stud")));
    assert!(f.similar.is_empty());
    let (p, skipped) = plan(&store, &items, "last", "unpriced", false);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].id, "i1");
    assert_eq!(p[0].from, "2x4 Stud");
    assert!(p[0].exact);
    assert!(same(&p[0].patch, &json!({ "mat": 10000, "lab": 5000, "waste": 300 })));
    assert_eq!(p[0].jobs, 1.0);
    assert_eq!(skipped.len(), 1);
    assert_eq!((skipped[0].id.as_str(), skipped[0].why, skipped[0].was.as_str(), skipped[0].is.as_str()), ("i2", "unit", "LF", "SF"));
    let (p, _) = plan(&store, &items, "last", "all", true);
    assert_eq!(p.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["i1", "i3"]);
    assert!(!p[1].exact);
    let sim = json!({ "v": 1, "off": false, "names": { "drywall 5 8": { "name": "Drywall 5/8", "type": "area", "unit": "SF",
        "obs": [{ "job": J1, "at": "2026-12-14T10:00:00Z", "mat": 200, "lab": 50, "waste": 0, "unit": "SF" }] } } });
    let (p, _) = plan(&sim, &items[3..4], "last", "unpriced", true);
    assert_eq!(p.len(), 1);
    assert!(same(&p[0].patch, &json!({ "mat": 200, "lab": 50 })));
    let forgotten = forget(&store, "outlets");
    assert_eq!(count(&forgotten), 1);
    assert!(forgotten["names"].get("outlets").is_none());
    let cleared = clear(&store);
    assert!(same(&cleared, &json!({ "v": 1, "off": false, "names": {} })));
}

#[test]
fn read_store_is_hostile_safe() {
    let hostile = json!({ "v": 1, "off": true, "names": {
        "x": { "name": "Y", "type": "linear", "unit": "LF", "obs": [{ "job": J1, "at": "a", "mat": 5, "lab": 0, "waste": 0, "unit": "LF" }] },
        "2x4 stud": { "name": "2x4 Stud", "type": "linear", "unit": "LF", "obs": [
            { "job": "bad", "mat": 1 }, { "job": J1, "at": "2026-01-01", "mat": 3, "lab": "x", "waste": 2, "unit": "LF" }] },
        "oops": { "name": "Oops", "type": "nope", "obs": [] }
    } });
    let r = read_store(&hostile);
    assert!(same(
        &r,
        &json!({ "v": 1, "off": true, "names": {
            "2x4 stud": { "name": "2x4 Stud", "type": "linear", "unit": "LF", "obs": [
                { "job": J1, "at": "2026-01-01", "mat": 3, "lab": 0, "waste": 2, "unit": "LF" }] } } })
    ));
    assert_eq!(read_store(&json!({ "v": 2, "names": {} })), empty_store());
    assert_eq!(read_store(&json!(null)), empty_store());
}
