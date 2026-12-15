//! `issuelog/host.js` and the DOM-free half of `issues-markup.js` against the JS modules run under node (Date
//! stubbed): sheetId, the file host (get/set/changes/issue, with and without the app's own issues), markupSheets and
//! markRecords (a cloud as a revision cloud, a markup, an existing record kept, defaults).

use cc_markup::issuelog::*;
use cc_markup::issuelog_host::*;
use cc_markup::json::stringify;
use serde_json::{Value, json};
use std::cell::RefCell;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_issue_host() {
    assert_eq!(sheet_id(&want(r##""A-101""##)), "A-101");
    assert_eq!(sheet_id(&want(r##""Sheet 1/2""##)), "Sheet_1_2");
    assert_eq!(sheet_id(&want(r##""""##)), "");
    assert_eq!(sheet_id(&want(r##"null"##)), "");
    assert_eq!(
        sheet_id(&want(r##""xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx""##)),
        "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
    );
    let stored = RefCell::new(clean_history(&want(
        r##"{"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","state":"first"},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","state":"first"}]}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]}"##,
    )));
    let written: RefCell<Vec<Value>> = RefCell::new(Vec::new());
    let t = |k: &str, v: &Value| -> String {
        if k == "issues.undo.issue" { format!("UNDO:{}", v.get("code").and_then(Value::as_str).unwrap_or("")) } else { k.to_string() }
    };
    let read = || stored.borrow().clone();
    let write = |h: &Value, l: &str| {
        written.borrow_mut().push(json!({"h": h.clone(), "l": l}));
        *stored.borrow_mut() = h.clone();
    };
    let sheets_v =
        want(r##"[{"id":"s1","number":"A-101","title":"Plan","hash":"h1"},{"id":"s2","number":"A-102","title":"Elevation","hash":"h2"}]"##);
    let sheets_fn = || sheets_v.as_array().cloned().unwrap_or_default();
    let stage = || "construction".to_string();
    let host = FileHost {
        t: &t,
        app: "markupcraft",
        read: &read,
        write: &write,
        sheets: Some(&sheets_fn),
        can_issue: true,
        own: None,
        stage: Some(&stage),
    };
    assert_eq!(
        stringify(&host.get()),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]}"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(sheets_fn())),
        stringify(&want(
            r##"[{"id":"s1","number":"A-101","title":"Plan","hash":"h1"},{"id":"s2","number":"A-102","title":"Elevation","hash":"h2"}]"##
        ))
    );
    assert_eq!(
        stringify(&host.changes("i1")),
        stringify(&want(
            r##"{"sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","state":"same","why":[],"elements":{"added":[],"removed":[],"changed":[]}},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","state":"same","why":[],"elements":{"added":[],"removed":[],"changed":[]}}],"elements":null,"counts":{"same":2,"changed":0,"added":0,"removed":0}}"##
        ))
    );
    assert!(host.changes("zz").is_null());
    let issue = host.issue(&want(
        r##"{"sheetIds":["s1","s2"],"code":"B","purpose":"construction","name":"Second","date":"2026-12-10","by":"B","note":"n"}"##,
    ));
    assert_eq!(
        stringify(&issue),
        stringify(&want(
            r##"{"id":"i6ivk8w","code":"B","purpose":"construction","name":"Second","date":"2026-12-10","by":"B","note":"n","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"unchanged","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"unchanged","scope":null}],"elements":0,"snapshot":null}"##
        ))
    );
    assert_eq!(
        stringify(&host.get()),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"i6ivk8w","code":"B","purpose":"construction","name":"Second","date":"2026-12-10","by":"B","note":"n","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"unchanged","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"unchanged","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]}"##
        ))
    );
    assert_eq!(
        stringify(&written.borrow()[0]),
        stringify(&want(
            r##"{"h":{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"i6ivk8w","code":"B","purpose":"construction","name":"Second","date":"2026-12-10","by":"B","note":"n","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"unchanged","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"unchanged","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]},"l":"UNDO:B"}"##
        ))
    );
    assert_eq!(stringify(&host.changes("i2")), stringify(&want(r##"null"##)));
    // the app's own issues: shown through mergeHistory, never stored twice
    *stored.borrow_mut() = clean_history(&want(
        r##"{"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","state":"first"},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","state":"first"}]}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]}"##,
    ));
    let own_iss = want(
        r##"{"id":"oi","code":"C","purpose":"tender","name":"Own","date":"2026-12-05","by":"O","note":"","sheets":[{"id":"s9","number":"A-109","title":"Other","rev":"A","hash":"h9","state":"first"}]}"##,
    );
    let own = || json!({ "issues": [own_iss.clone()], "records": [] });
    let host2 = FileHost {
        t: &t,
        app: "markupcraft",
        read: &read,
        write: &write,
        sheets: Some(&sheets_fn),
        can_issue: true,
        own: Some(&own),
        stage: Some(&stage),
    };
    assert_eq!(
        stringify(&host2.get()),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"oi","code":"C","purpose":"tender","name":"Own","date":"2026-12-05","by":"O","note":"","app":"","stage":"","sheets":[{"id":"s9","number":"A-109","title":"Other","rev":"A","hash":"h9","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]}"##
        ))
    );
    let cur = stored.borrow().clone();
    host2.set(&cur, "lab");
    assert_eq!(
        stringify(&written.borrow()[1]),
        stringify(&want(
            r##"{"h":{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]},"l":"lab"}"##
        ))
    );
    assert_eq!(
        stringify(&host2.get()),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"oi","code":"C","purpose":"tender","name":"Own","date":"2026-12-05","by":"O","note":"","app":"","stage":"","sheets":[{"id":"s9","number":"A-109","title":"Other","rev":"A","hash":"h9","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]}"##
        ))
    );
    let own_issue = host2
        .issue(&want(r##"{"sheetIds":["s1"],"code":"D","purpose":"tender","name":"Own issue","date":"2026-12-11","by":"C","note":""}"##));
    assert_eq!(
        stringify(&own_issue),
        stringify(&want(
            r##"{"id":"i19xnpi","code":"D","purpose":"tender","name":"Own issue","date":"2026-12-11","by":"C","note":"","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"unchanged","scope":null}],"elements":0,"snapshot":null}"##
        ))
    );
    assert_eq!(
        stringify(&written.borrow()[2]),
        stringify(&want(
            r##"{"h":{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"i19xnpi","code":"D","purpose":"tender","name":"Own issue","date":"2026-12-11","by":"C","note":"","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"unchanged","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]},"l":"UNDO:D"}"##
        ))
    );
    let on_sheet = |k: &str| -> Vec<Value> {
        if k == "k1" {
            vec![want(r##"{"id":"m1","modified":"2026-01-01T00:00:00Z"}"##), want(r##"{"id":"m2"}"##)]
        } else {
            vec![want(r##"{"id":"m3","created":"2026-01-02T00:00:00Z"}"##)]
        }
    };
    let msheets = markup_sheets(
        &want(
            r##"[{"key":"k1","sheetNo":"A-101","title":"Plan"},{"key":"k 2","sheetNo":"","title":"Elevation"},{"key":"k3","sheetNo":"","title":""}]"##,
        ),
        &on_sheet,
    );
    assert_eq!(
        stringify(&Value::Array(msheets)),
        stringify(&want(
            r##"[{"id":"k1","number":"A-101","title":"Plan","hash":"1xxguup"},{"id":"k_2","number":"","title":"Elevation","hash":"1u4lutc"},{"id":"k3","number":"","title":"","hash":"c2m7q1"}]"##
        ))
    );
    let issue_v =
        want(r##"{"id":"i1","code":"B","purpose":"construction","name":"Second","date":"2026-12-10","by":"B","note":"n","sheets":[]}"##);
    let marks = want(
        r##"[{"id":"m1","type":"cloud","text":"Fix","author":"A","sheet":"s1"},{"id":"m 2","type":"markup","label":"","author":"B","sheet":"s1"},{"id":"m3","type":"cloudrect","text":"","author":"","sheet":"s2"}]"##,
    );
    let hist0 = clean_history(&want(
        r##"{"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","state":"first"},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","state":"first"}]}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-02","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"app":"markupcraft","target":"m1","at":"2026-12-02T00:00:00Z"}]}"##,
    ));
    let tn = |x: &str| -> String { if x == "markup" { "Mark".into() } else { x.to_string() } };
    let sl = |k: &str| -> String { if k == "s1" { "A-101".into() } else { k.to_string() } };
    let opts = MarkOpts { type_name: &tn, sheet_label: &sl, today: "2026-12-15", now: "2026-12-15T10:00:00.000Z" };
    let mr = mark_records(&hist0, &marks, &issue_v, &opts);
    assert_eq!(
        stringify(&mr),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"cloud","issue":"i1","ref":"SI-001","title":"Fix","date":"2026-12-15","by":"A","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"B","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-15T10:00:00.000Z"},{"id":"mm_2","kind":"markup","issue":"i1","ref":"MK-001","title":"Mark","date":"2026-12-15","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"B","link":"","file":null,"app":"markupcraft","target":"m 2","at":"2026-12-15T10:00:00.000Z"},{"id":"mm3","kind":"cloud","issue":"i1","ref":"RC-001","title":"cloudrect","date":"2026-12-15","by":"","note":"","status":"open","sheets":["s2"],"elements":[],"rev":"B","link":"","file":null,"app":"markupcraft","target":"m3","at":"2026-12-15T10:00:00.000Z"}]}"##
        ))
    );
    let tn2 = |x: &str| -> String { x.to_string() };
    let sl2 = |_: &str| -> String { String::new() };
    let opts2 = MarkOpts { type_name: &tn2, sheet_label: &sl2, today: "2026-12-16", now: "2026-12-15T10:00:00.000Z" };
    let mr2 = mark_records(&mr, &want(r##"[{"id":"m1","type":"cloud","text":"Again","author":"A","sheet":"s1"}]"##), &issue_v, &opts2);
    assert_eq!(
        stringify(&mr2),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First","date":"2026-12-01","by":"A","note":"","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"Elevation","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"cloud","issue":"i1","ref":"SI-001","title":"Again","date":"2026-12-16","by":"A","note":"","status":"open","sheets":[],"elements":[],"rev":"B","link":"","file":null,"app":"markupcraft","target":"m1","at":"2026-12-15T10:00:00.000Z"},{"id":"mm_2","kind":"markup","issue":"i1","ref":"MK-001","title":"Mark","date":"2026-12-15","by":"B","note":"","status":"open","sheets":["A-101"],"elements":[],"rev":"B","link":"","file":null,"app":"markupcraft","target":"m 2","at":"2026-12-15T10:00:00.000Z"},{"id":"mm3","kind":"cloud","issue":"i1","ref":"RC-001","title":"cloudrect","date":"2026-12-15","by":"","note":"","status":"open","sheets":["s2"],"elements":[],"rev":"B","link":"","file":null,"app":"markupcraft","target":"m3","at":"2026-12-15T10:00:00.000Z"}]}"##
        ))
    );
    let opts3 = MarkOpts { type_name: &tn2, sheet_label: &sl2, today: "", now: "2026-12-15T10:00:00.000Z" };
    let mr3 = mark_records(
        &clean_history(&want(r##"{"issues":[],"records":[]}"##)),
        &want(r##"[{"id":"m9","type":"markup","label":"L","sheet":"s1"}]"##),
        &issue_v,
        &opts3,
    );
    assert_eq!(
        stringify(&mr3),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[],"records":[{"id":"mm9","kind":"markup","issue":"i1","ref":"MK-001","title":"L","date":"","by":"","note":"","status":"open","sheets":[],"elements":[],"rev":"B","link":"","file":null,"app":"markupcraft","target":"m9","at":"2026-12-15T10:00:00.000Z"}]}"##
        ))
    );
}
