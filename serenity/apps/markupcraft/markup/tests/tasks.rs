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

use cc_markup::json::markup_from_value;
use cc_markup::model::Store;

fn store_with(ids: &[&str]) -> Store {
    let mut st = Store::new();
    let mks: Vec<Value> = ids
        .iter()
        .map(|id| json!({ "id": id, "sheet": "s:0", "type": "text", "text": "Fix the wall", "status": "Open", "pts": [[0, 0]] }))
        .collect();
    st.change("add", |tx| -> Result<(), cc_markup::model::StoreError> {
        for v in &mks {
            tx.add(markup_from_value(v))?;
        }
        Ok(())
    })
    .unwrap_or(());
    st
}

#[test]
fn the_store_operations() {
    let mut st = store_with(&["mc-1"]);
    let now = st.env.now_iso();
    assert!(set_task(&mut st, "nope", &json!({ "title": "x" }), "Pat", None).is_err());
    let u0 = st.undo_stack.len();
    let t = set_task(
        &mut st,
        "mc-1",
        &json!({ "title": "Fix wall", "assignee": { "kind": "person", "name": "Sam" }, "due": "2026-12-20" }),
        "Pat",
        None,
    )
    .unwrap_or(Value::Null);
    assert_eq!(st.undo_stack.len(), u0 + 1, "one undo step");
    assert!(same(
        &t,
        &json!({ "title": "Fix wall", "assignee": { "kind": "person", "name": "Sam" }, "due": "2026-12-20", "state": "Open",
            "created": now, "by": "Pat", "link": null, "closed": null })
    ));
    let m = st.get("mc-1").cloned().unwrap_or_else(|| markup_from_value(&json!({})));
    assert!(task_of(&m).is_some());
    // Done: the closing block and the status reply
    let t2 = set_task(&mut st, "mc-1", &json!({ "state": "Done" }), "Pat", None).unwrap_or(Value::Null);
    assert_eq!(t2["state"], json!("Done"));
    assert!(same(&t2["closed"], &json!({ "at": now, "how": "person", "who": "Pat", "summary": "" })));
    let m = st.get("mc-1").cloned().unwrap_or_else(|| markup_from_value(&json!({})));
    assert!(m.status == "Completed" && m.replies.iter().any(|r| r.kind == "status" && r.status == "Completed" && r.author == "Pat"));
    // back to In progress: the closing goes and a status reply reopens it
    let t3 = set_task(&mut st, "mc-1", &json!({ "state": "In progress" }), "Sam", None).unwrap_or(Value::Null);
    assert!(t3["closed"].is_null() && t3["state"] == json!("In progress"));
    let m = st.get("mc-1").cloned().unwrap_or_else(|| markup_from_value(&json!({})));
    assert!(m.status == "Open" && m.replies.iter().any(|r| r.kind == "status" && r.status == "Open" && r.author == "Sam"));
    // the rows
    let day = today(&now);
    let row = task_row(&m, Some(&|k: &str| format!("Sheet {k}")), &day);
    assert_eq!(row["id"], json!("mc-1"));
    assert_eq!(row["title"], json!("Fix wall"));
    assert_eq!(row["assignee"]["name"], json!("Sam"));
    assert_eq!(row["state"], json!("In progress"));
    assert!(row["link"].is_null() && row["closed"].is_null());
    let csv = task_csv_row(&m, None, &day);
    assert!(csv["assignee"] == json!("Sam") && csv["assigneeKind"] == json!("person") && csv["link"] == json!(""));
    // filter
    let all: Vec<&cc_markup::model::Markup> = st.all();
    let open = filter_tasks(&all, &FilterOpts { open: true, ..FilterOpts::default() }, None, &day);
    assert_eq!(open.len(), 1);
    let none = filter_tasks(&all, &FilterOpts { state: "Done".to_string(), ..FilterOpts::default() }, None, &day);
    assert!(none.is_empty());
    // clear
    assert!(clear_task(&mut st, "mc-1"));
    assert!(!clear_task(&mut st, "mc-1"));
    assert!(task_of(&st.get("mc-1").cloned().unwrap_or_else(|| markup_from_value(&json!({})))).is_none());
    // a task needs something
    let mut st2 = store_with(&["mc-1"]);
    assert!(set_task(&mut st2, "mc-1", &json!({ "title": "  " }), "Pat", None).is_err());
}

#[test]
fn baselines_checks_and_closing() {
    let mut st = store_with(&["mc-2"]);
    let now = st.env.now_iso();
    let link =
        json!({ "kind": "element", "app": "CadCraft", "file": "m.cc", "element": "Wall-1", "label": "Wall", "state": {}, "tol": 0.05 });
    set_task(&mut st, "mc-2", &json!({ "link": link }), "Pat", None).unwrap_or(Value::Null);
    let ids = adopt_baselines(
        &mut st,
        &[json!({ "id": "mc-2", "baseline": true, "state": { "Width": 7 } }), json!({ "id": "nope", "baseline": true })],
    );
    assert_eq!(ids, vec!["mc-2".to_string()]);
    let m = st.get("mc-2").cloned().unwrap_or_else(|| markup_from_value(&json!({})));
    let task = task_of(&m).cloned().unwrap_or(Value::Null);
    assert!(same(&task["link"]["state"], &json!({ "Width": 7 })) && task["link"]["at"] == json!(now));
    // check: a changed element
    let mut cur = |_t: &Value, _m: &cc_markup::model::Markup| Some(json!({ "Width": 8 }));
    let (res, miss) = check_tasks(&st, &mut cur, None, &CheckOpts { tol: Some(0.05), min_change: 0.0, margin: 0.0 });
    assert!(miss.is_empty() && res.len() == 1 && res[0]["id"] == json!("mc-2") && res[0]["changed"] == json!(true));
    assert!(same(&res[0]["diffs"], &json!([{ "key": "Width", "from": 7, "to": 8 }])));
    assert_eq!(res[0]["summary"], json!("The element changed: Width 7 → 8."));
    // gone and missing
    let mut gone = |_t: &Value, _m: &cc_markup::model::Markup| Some(json!(null));
    let (res2, _) = check_tasks(&st, &mut gone, None, &CheckOpts::default());
    assert!(res2.len() == 1 && res2[0]["gone"] == json!(true));
    let mut missing = |_t: &Value, _m: &cc_markup::model::Markup| None;
    let (res3, miss3) = check_tasks(&st, &mut missing, None, &CheckOpts::default());
    assert!(res3.is_empty() && miss3 == vec!["mc-2".to_string()]);
    // close the changed task
    let closed =
        close_changed(&mut st, &[json!({ "id": "mc-2", "changed": true, "summary": "The element changed: Width 7 → 8." })], "MarkupCraft");
    assert_eq!(closed, vec!["mc-2".to_string()]);
    let m = st.get("mc-2").cloned().unwrap_or_else(|| markup_from_value(&json!({})));
    let task = task_of(&m).cloned().unwrap_or(Value::Null);
    assert_eq!(task["state"], json!("Done"));
    assert!(task["closed"]["how"] == json!("change") && task["closed"]["who"] == json!("MarkupCraft"));
    assert_eq!(task["closed"]["summary"], json!("The element changed: Width 7 → 8."));
    assert_eq!(m.status, "Completed");
    assert!(m.replies.iter().any(|r| r.kind == "comment" && r.text.starts_with("Closed because the linked element changed.")));
    assert!(m.replies.iter().any(|r| r.kind == "status" && r.status == "Completed"));
    // an unchanged result closes nothing
    let none = close_changed(&mut st, &[json!({ "id": "mc-2", "changed": false })], "MarkupCraft");
    assert!(none.is_empty());
}
