//! The markups sidecar (`sidecar.js`, 0.8 EG.64) against the JS module's own answers (run under node): the build, the
//! text (one property per line, number lists on one line, `saved` last), the read and its refusals, the apply.

use cc_markup::json::{markup_from_value, stringify};
use cc_markup::model::{Env, Markup, Store};
use cc_markup::sidecar::*;
use cc_markup::tasks::task_of;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
const TASK1: &str = "{\"title\":\"Fix wall\",\"assignee\":{\"kind\":\"person\",\"name\":\"Sam\"},\"due\":\"2026-12-20\",\"state\":\"In progress\",\"created\":\"2026-12-01T00:00:00.000Z\",\"by\":\"Pat\",\"link\":null,\"closed\":null}";
const TASK2: &str = "{\"title\":\"Other\",\"assignee\":null,\"due\":\"\",\"state\":\"Open\",\"created\":\"2026-12-03T00:00:00.000Z\",\"by\":\"Pat\",\"link\":{\"kind\":\"region\",\"file\":\"a.pdf\",\"sheet\":\"s:0\",\"label\":\"Area\",\"rect\":[0,0,10,10],\"segs\":[[0,0,1,1]],\"at\":\"2026-12-03T00:00:00.000Z\"},\"closed\":null}";

fn markups() -> (Markup, Markup) {
    let m1 = markup_from_value(&json!({ "id": "m1", "sheet": "s:0", "type": "text", "text": "Fix wall", "status": "Open",
        "task": serde_json::from_str::<Value>(TASK1).unwrap_or(Value::Null),
        "replies": [{ "id": "r1", "author": "Pat", "date": "2026-12-02T00:00:00.000Z", "text": "hello", "kind": "comment", "status": "" }] }));
    let m2 = markup_from_value(&json!({ "id": "m2", "sheet": "s:0", "type": "text", "text": "Second", "comment": "c", "status": "Open",
        "task": serde_json::from_str::<Value>(TASK2).unwrap_or(Value::Null), "replies": [] }));
    (m1, m2)
}

#[test]
fn build_text_and_read() {
    let (m1, m2) = markups();
    let sc = build_sidecar(&[&m2, &m1], "A-100.pdf", true, "2026-12-15T00:00:00.000Z");
    assert!(same(
        &sc,
        &json!({ "format": "markupcraft-markups", "version": 1, "pdf": "A-100.pdf", "autoClose": true,
            "tasks": [
                { "id": "m1", "sheet": "s:0", "kind": "text", "text": "Fix wall", "task": serde_json::from_str::<Value>(TASK1).unwrap_or(Value::Null),
                  "rule": "manual", "history": [{ "id": "r1", "author": "Pat", "date": "2026-12-02T00:00:00.000Z", "kind": "comment", "status": "", "text": "hello" }] },
                { "id": "m2", "sheet": "s:0", "kind": "text", "text": "Second", "task": serde_json::from_str::<Value>(TASK2).unwrap_or(Value::Null),
                  "rule": "close-on-change", "history": [] }
            ], "saved": "2026-12-15T00:00:00Z" })
    ));
    let text = sidecar_text(&sc);
    assert!(text.starts_with("{\n \"format\": \"markupcraft-markups\",\n \"version\": 1,\n"), "1-space indentation");
    assert!(text.contains("\"rect\": [0, 0, 10, 10]"), "number lists on one line");
    assert!(text.contains("\"segs\": [\n      [0, 0, 1, 1]\n     ]"), "a nested list keeps its outer lines");
    assert!(text.ends_with("\"saved\": \"2026-12-15T00:00:00Z\"\n}\n"), "saved last");
    let mut env = Env::default();
    let r = read_sidecar(&text, &mut env);
    assert!(r["ok"] == json!(true));
    assert!(same(&r["sidecar"], &sc));
    // the refusals
    assert_eq!(read_sidecar("{", &mut env)["why"], json!("json"));
    assert_eq!(read_sidecar("[]", &mut env)["why"], json!("format"));
    assert_eq!(read_sidecar("{\"format\":\"other-app\",\"version\":1}", &mut env)["why"], json!("other"));
    assert_eq!(read_sidecar("{\"format\":\"markupcraft-markups\",\"version\":1.5}", &mut env)["why"], json!("version"));
    assert_eq!(read_sidecar("{\"format\":\"markupcraft-markups\",\"version\":0}", &mut env)["why"], json!("version"));
    assert_eq!(read_sidecar("{\"format\":\"markupcraft-markups\",\"version\":2}", &mut env)["why"], json!("newer"));
    assert_eq!(read_sidecar("{\"format\":\"markupcraft-markups\",\"version\":\"1\"}", &mut env)["why"], json!("version"));
    // a task with no link and a forged rule: the rule is worked out from the link again; a bad id is dropped
    let now = env.now_iso();
    let r6 = read_sidecar(
        "{\"format\":\"markupcraft-markups\",\"version\":1,\"tasks\":[{\"id\":\"bad id\",\"task\":{\"title\":\"x\"}},{\"id\":\"ok\",\"sheet\":\" s \",\"kind\":\"text\",\"text\":\"t\",\"task\":{\"title\":\"T\",\"state\":\"Open\",\"created\":\"2026-12-01T00:00:00.000Z\",\"link\":{\"kind\":\"region\",\"rect\":[0,0,1,1],\"segs\":[]},\"rule\":\"manual\"},\"history\":[{\"id\":\"h1\",\"author\":\"A\",\"date\":\"2026-12-05T00:00:00.000Z\",\"text\":\"hi\",\"kind\":\"comment\"}]}],\"saved\":\"2026-12-15T00:00:00Z\"}",
        &mut env,
    );
    assert!(same(
        &r6,
        &json!({ "ok": true, "sidecar": { "format": "markupcraft-markups", "version": 1, "pdf": "", "autoClose": false,
            "tasks": [{ "id": "ok", "sheet": "s", "kind": "text", "text": "t",
            "task": { "title": "T", "assignee": null, "due": "", "state": "Open", "created": "2026-12-01T00:00:00.000Z", "by": "",
                "link": { "kind": "region", "file": "", "sheet": "", "label": "", "rect": [0, 0, 1, 1], "segs": [], "at": now }, "closed": null },
            "rule": "close-on-change", "history": [{ "id": "h1", "author": "A", "date": "2026-12-05T00:00:00.000Z", "kind": "comment", "status": "", "text": "hi" }] }],
            "saved": "2026-12-15T00:00:00Z" } })
    ));
    // lastActivity
    assert_eq!(
        last_activity(
            Some(&json!({ "created": "a", "closed": { "at": "b" }, "link": { "at": "c" } })),
            &[json!({ "date": "d" }), json!({ "date": "e" })]
        ),
        "e"
    );
}

#[test]
fn applying_the_file_to_the_open_set() {
    let mut st = Store::new();
    let mk = |id: &str, extra: Value| -> Markup {
        let mut o =
            json!({ "id": id, "sheet": "s:0", "type": "text", "text": "Fix wall", "status": "Open", "pts": [[0, 0]], "replies": [] });
        if let (Some(base), Some(e)) = (o.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                base.insert(k.clone(), v.clone());
            }
        }
        markup_from_value(&o)
    };
    let with_task = |title: &str, created: &str| json!({ "title": title, "assignee": null, "due": "", "state": "Open", "created": created, "by": "A", "link": null, "closed": null });
    let r1 = json!({ "id": "r1", "author": "Pat", "date": "2026-12-02T00:00:00.000Z", "text": "hello", "kind": "comment", "status": "" });
    let m1 = mk("m1", json!({ "replies": [r1] }));
    let m2 = mk("m2", json!({ "task": with_task("Old", "2026-12-01T00:00:00.000Z") }));
    let m3 = mk("m3", json!({ "task": with_task("Mine", "2026-12-10T00:00:00.000Z") }));
    let m4 = mk("m4", json!({}));
    st.change("add", |tx| -> Result<(), cc_markup::model::StoreError> {
        for m in [m1, m2, m3, m4] {
            tx.add(m)?;
        }
        Ok(())
    })
    .unwrap_or(());
    let sidecar = json!({ "format": "markupcraft-markups", "version": 1, "pdf": "", "autoClose": false, "saved": "2026-12-15T00:00:00Z", "tasks": [
        { "id": "m1", "sheet": "s:0", "kind": "text", "text": "", "task": with_task("New", "2026-12-05T00:00:00.000Z"), "rule": "manual",
          "history": [r1, { "id": "h2", "author": "B", "date": "2026-12-06T00:00:00.000Z", "text": "yes", "kind": "comment", "status": "" }] },
        { "id": "m2", "sheet": "s:0", "kind": "text", "text": "", "task": with_task("Newer", "2026-12-11T00:00:00.000Z"), "rule": "manual", "history": [] },
        { "id": "m3", "sheet": "s:0", "kind": "text", "text": "", "task": with_task("Older", "2026-12-01T00:00:00.000Z"), "rule": "manual", "history": [] },
        { "id": "m4", "sheet": "s:0", "kind": "text", "text": "", "task": with_task("Added", "2026-12-05T00:00:00.000Z"), "rule": "manual", "history": [] },
        { "id": "m9", "sheet": "s:0", "kind": "text", "text": "", "task": with_task("Orphan", "2026-12-05T00:00:00.000Z"), "rule": "manual", "history": [] }
    ] });
    let u0 = st.undo_stack.len();
    let res = apply_sidecar(&mut st, &sidecar, "Q");
    assert!(same(&res, &json!({ "added": ["m1", "m4"], "updated": ["m2"], "kept": ["m3"], "orphans": ["m9"] })));
    assert_eq!(st.undo_stack.len(), u0 + 1, "one undo step");
    let title = |m: &Markup| task_of(m).and_then(|t| t.get("title")).and_then(Value::as_str).unwrap_or("").to_string();
    assert_eq!(title(&mg(&st, "m1")), "New");
    let ids: Vec<String> = mg(&st, "m1").replies.iter().map(|r| r.id.clone()).collect();
    assert!(ids == vec!["r1".to_string(), "h2".to_string()], "the thread gains what it lacks, in date order");
    assert_eq!(title(&mg(&st, "m2")), "Newer");
    assert_eq!(title(&mg(&st, "m3")), "Mine");
    assert_eq!(title(&mg(&st, "m4")), "Added");
    // a done task in the file marks its markup Completed
    let side2 = json!({ "format": "markupcraft-markups", "version": 1, "tasks": [{ "id": "m4", "task": {
        "title": "Added", "assignee": null, "due": "", "state": "Done", "created": "2026-12-05T00:00:00.000Z", "by": "B", "link": null,
        "closed": { "at": "2026-12-12T00:00:00.000Z", "how": "person", "who": "B", "summary": "" } }, "history": [] }] });
    let res2 = apply_sidecar(&mut st, &side2, "Q");
    assert!(jv(&res2, "updated") == vec![json!("m4")]);
    assert_eq!(mg(&st, "m4").status, "Completed");
    // a task is not a markup: no markup is ever added by the file
    let n = st.markups.len();
    apply_sidecar(
        &mut st,
        &json!({ "format": "markupcraft-markups", "version": 1, "tasks": [{ "id": "nope", "task": { "title": "x", "state": "Open", "created": "2026-12-05T00:00:00.000Z" } }] }),
        "Q",
    );
    assert_eq!(st.markups.len(), n);
}
fn mg(st: &Store, id: &str) -> Markup {
    st.get(id).cloned().unwrap_or_else(|| markup_from_value(&json!({})))
}
fn jv(v: &Value, k: &str) -> Vec<Value> {
    v.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}
