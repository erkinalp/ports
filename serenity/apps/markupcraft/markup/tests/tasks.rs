//! The tasks model (`tasks.js`, 0.8 EG.64, the pure part) against the JS module's own answers (run under node): the
//! cleaning of assignees, element states, links and tasks, the region clip/snapshot and the change comparisons.

use cc_markup::tasks::*;
use serde_json::{Value, json};

const NOW: &str = "2026-12-15T05:57:37Z";
fn same(a: &Value, b: &Value) -> bool {
    cc_markup::json::stringify(a) == cc_markup::json::stringify(b)
}

#[test]
fn cleaning() {
    assert!(same(&clean_assignee(Some(&json!("Sam Sub"))), &json!({ "kind": "person", "name": "Sam Sub" })));
    assert!(same(&clean_assignee(Some(&json!({ "kind": "assistant", "name": "" }))), &json!({ "kind": "assistant", "name": "" })));
    assert!(same(&clean_assignee(Some(&json!({ "kind": "x", "name": "Pat" }))), &json!({ "kind": "person", "name": "Pat" })));
    assert!(clean_assignee(Some(&json!(3))).is_null());
    assert!(clean_assignee(None).is_null());
    let long = "x".repeat(300);
    let st = clean_element_state(Some(&json!({ "Width": 5, "Height": 2.5, "Dirty": true, "Tag": "A  wall", "List": [1, 2.5],
        "Bad1": 1e300, "x!": 1, "TooLong": long, "Note": null, "Arr": ["a"] })));
    assert!(same(
        &st,
        &json!({ "Width": 5, "Height": 2.5, "Dirty": true, "Tag": "A wall", "List": [1, 2.5], "TooLong": "x".repeat(200), "Note": null })
    ));
    let link = json!({ "kind": "region", "file": "a.pdf", "sheet": "s:0", "label": "Room 101", "rect": [10, 20, 30, 5],
        "segs": [[0, 0, 100, 0], [10, 10, 20, 10]], "at": "2026-12-01T00:00:00.000Z" });
    let cl = clean_link(Some(&link), NOW);
    assert!(same(
        &cl,
        &json!({ "kind": "region", "file": "a.pdf", "sheet": "s:0", "label": "Room 101", "rect": [10, 5, 30, 20],
            "segs": [[0, 0, 100, 0], [10, 10, 20, 10]], "at": "2026-12-01T00:00:00.000Z" })
    ));
    let le = clean_link(
        Some(&json!({ "kind": "element", "app": "CadCraft", "file": "m.cc", "element": "Wall-1", "label": "Wall",
        "state": { "Width": 5, "Dirty": false }, "tol": 0.05, "at": "bad" })),
        NOW,
    );
    assert!(same(
        &le,
        &json!({ "kind": "element", "app": "CadCraft", "file": "m.cc", "element": "Wall-1", "label": "Wall",
            "state": { "Width": 5, "Dirty": false }, "tol": 0.05, "at": NOW })
    ));
    let task = clean_task(
        Some(&json!({ "title": "  Fix wall ", "assignee": { "kind": "person", "name": "Sam" }, "due": "2026-12-20",
        "state": "In progress", "created": "bad", "by": "Pat", "link": link })),
        NOW,
    )
    .unwrap_or(Value::Null);
    assert!(same(
        &task,
        &json!({ "title": "Fix wall", "assignee": { "kind": "person", "name": "Sam" }, "due": "2026-12-20", "state": "In progress",
            "created": NOW, "by": "Pat",
            "link": { "kind": "region", "file": "a.pdf", "sheet": "s:0", "label": "Room 101", "rect": [10, 5, 30, 20],
                "segs": [[0, 0, 100, 0], [10, 10, 20, 10]], "at": "2026-12-01T00:00:00.000Z" }, "closed": null })
    ));
    assert!(clean_task(Some(&json!({})), NOW).is_none());
    assert!(clean_task(Some(&json!({ "state": "Done", "closed": { "how": "assistant", "who": "AI", "summary": "done" } })), NOW).is_none());
    let t2 = clean_task(Some(&json!({ "title": "x", "due": "2026-02-30", "state": "Nope" })), NOW).unwrap_or(Value::Null);
    assert!(same(
        &t2,
        &json!({ "title": "x", "assignee": null, "due": "2026-02-30", "state": "Open", "created": NOW, "by": "", "link": null, "closed": null })
    ));
    assert!(is_task(&json!({ "task": { "title": "x" } })) && !is_task(&json!({ "task": null })) && !is_task(&json!({})));
    assert!(is_overdue(&json!({ "due": "2026-12-01", "state": "Open" }), "2026-12-02"));
    assert!(!is_overdue(&json!({ "due": "2026-12-01", "state": "Done" }), "2026-12-02"));
}

#[test]
fn the_region_and_the_element() {
    let all: Vec<[f64; 4]> = vec![[0.0, 0.0, 100.0, 0.0], [10.0, 10.0, 20.0, 10.0], [50.0, 50.0, 60.0, 60.0], [40.0, 0.0, 4.0, 0.0]];
    let clip = clip_segments(&all, [0.0, 0.0, 30.0, 20.0], 6.0);
    assert!(same(
        &Value::Array(clip.iter().map(|x| json!([x[0], x[1], x[2], x[3]])).collect()),
        &json!([[0, 0, 36, 0], [10, 10, 20, 10], [36, 0, 4, 0]])
    ));
    let snap = region_snapshot(&all, [10.0, 20.0, 30.0, 5.0], 6.0);
    assert!(same(&snap, &json!({ "rect": [10, 5, 30, 20], "segs": [[4, 0, 36, 0], [10, 10, 20, 10], [36, 0, 4, 0]] })));
    let link = json!({ "kind": "region", "file": "a.pdf", "sheet": "s:0", "label": "Room 101", "rect": [10, 20, 30, 5],
        "segs": [[0, 0, 100, 0], [10, 10, 20, 10]], "at": "2026-12-01T00:00:00.000Z" });
    let now_segs: Vec<[f64; 4]> = vec![[0.0, 0.0, 100.0, 0.0], [10.0, 10.0, 20.0, 10.0], [50.0, 50.0, 70.0, 70.0], [40.0, 0.0, 4.0, 0.0]];
    let cmp = compare_region(&link, &now_segs, 1.5, 4.0, 6.0).unwrap_or(Value::Null);
    assert!(same(
        &cmp,
        &json!({ "changed": true, "removed": 64, "added": 0, "keptShare": 0.42,
            "summary": "The drawing in the marked area changed: 64 points of line taken out." })
    ));
    let mut link2 = link.clone();
    link2["segs"] = snap["segs"].clone();
    let cmp0 = compare_region(&link2, &all, 1.5, 4.0, 6.0).unwrap_or(Value::Null);
    assert!(same(
        &cmp0,
        &json!({ "changed": false, "removed": 0, "added": 0, "keptShare": 1, "summary": "The drawing in the marked area is the same." })
    ));
    let el = json!({ "kind": "element", "app": "CadCraft", "file": "m.cc", "element": "Wall-1", "label": "Wall",
        "state": { "Width": 5, "Height": 2.5, "Dirty": false, "Tag": "A", "Note": null }, "tol": 0.05 });
    let ce1 = compare_element(
        &el,
        Some(&json!({ "Width": 5.01, "Height": 2.5, "Dirty": true, "Tag": "B", "Note": null, "Extra": 1, "Modified": "x" })),
        None,
    )
    .unwrap_or(Value::Null);
    assert!(same(
        &ce1,
        &json!({ "changed": true, "gone": false, "diffs": [
            { "key": "Dirty", "from": false, "to": true }, { "key": "Tag", "from": "A", "to": "B" }, { "key": "Extra", "to": 1 } ],
            "summary": "The element changed: Dirty false → true; Tag \"A\" → \"B\"; Extra nothing → 1." })
    ));
    let ce2 = compare_element(&el, Some(&json!({ "Width": 5, "Height": 2.5, "Dirty": false, "Tag": "A", "Note": null })), None)
        .unwrap_or(Value::Null);
    assert!(same(&ce2, &json!({ "changed": false, "gone": false, "diffs": [], "summary": "The element is the same." })));
    let ce3 = compare_element(&el, None, None).unwrap_or(Value::Null);
    assert!(same(&ce3, &json!({ "changed": true, "gone": true, "diffs": [], "summary": "The element is no longer in the model." })));
    let mut el0 = el.clone();
    el0["state"] = json!({});
    let ce0 = compare_element(&el0, Some(&json!({ "Width": 7 })), None).unwrap_or(Value::Null);
    assert!(same(
        &ce0,
        &json!({ "changed": false, "gone": false, "baseline": true, "state": { "Width": 7 }, "diffs": [],
            "summary": "The element's state was recorded; the task closes when it changes." })
    ));
}
