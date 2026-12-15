//! `issuelog/history.js` against the JS module run under node: the constants, nextRev, textPrint, sheetPrint,
//! elementPrint, cleanHistory, lastIssueOf/sheetRev/nextCode, planIssue/addIssue/removeIssue, packPrints/
//! unpackPrints/comparePrints, changesSince, nextRef/putRecord/dropRecord/recordsFor, changelog with table/csv/
//! markdown, historyJson/readHistoryJson, mergeHistory and fromSheetIssues.

use cc_markup::issuelog::*;
use cc_markup::json::stringify;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_issue_history() {
    assert_eq!(FORMAT, "cadcraft-issues");
    assert_eq!(VERSION, 1.0);
    assert_eq!(PURPOSES.to_vec(), ["information", "concept", "submission", "tender", "construction", "record"]);
    assert_eq!(RECORD_KINDS.to_vec(), ["instruction", "shop-drawing", "markup", "linked-model", "cloud", "note"]);
    assert_eq!(RECORD_STATES.to_vec(), ["open", "answered", "approved", "approved-as-noted", "revise", "closed"]);
    assert_eq!(
        (LIMITS_ISSUES, LIMITS_SHEETS, LIMITS_RECORDS, LIMITS_ELEMENTS, LIMITS_TEXT, LIMITS_IDS),
        (500, 2000, 5000, 60000, 2000, 500)
    );
    assert_eq!(next_rev(""), "A");
    assert_eq!(next_rev("a"), "B");
    assert_eq!(next_rev("Z"), "AA");
    assert_eq!(next_rev("AA"), "AB");
    assert_eq!(next_rev("P1"), "P2");
    assert_eq!(next_rev("P9"), "P10");
    assert_eq!(next_rev("P03"), "P04");
    assert_eq!(next_rev("A"), "B");
    assert_eq!(next_rev("G"), "H");
    assert_eq!(next_rev("I"), "A");
    assert_eq!(next_rev("O"), "A");
    assert_eq!(next_rev("AB"), "AC");
    assert_eq!(next_rev("AZ"), "BA");
    assert_eq!(next_rev("zz"), "AAA");
    assert_eq!(next_rev("1"), "2");
    assert_eq!(text_print(&want(r##""abc""##)), "7aigaz");
    assert_eq!(text_print(&want(r##""""##)), "ztntfp");
    assert_eq!(text_print(&want(r##""héllo ✓""##)), "1ip3a2");
    assert_eq!(text_print(&want(r##"123"##)), "vowx0b");
    assert_eq!(text_print(&want(r##"null"##)), "ztntfp");
    assert_eq!(sheet_print(&want(r##"{"number":"A-101","title":"Plan","views":[{"s":1.25}]}"##), &want(r##"["p1","p2"]"##)), "sa95il");
    assert_eq!(sheet_print(&want(r##"{"number":"A-101"}"##), &want("[]")), "1erdems");
    assert_eq!(sheet_print(&want(r##"{"b":1,"a":2}"##), &want("[]")), "1ezgi19");
    assert_eq!(sheet_print(&want(r##"{"b":1,"a":2}"##), &want(r##"["z","a"]"##)), "mebrdy");
    assert_eq!(
        stringify(&element_print(&want(r##"{"b":1,"a":"x"}"##), &want(r##"{"x":123456.7,"y":1.23456e-05,"nested":[1.23456789]}"##))),
        stringify(&want(r##"{"p":"1wq5ujx","g":"joet7n"}"##))
    );
    assert_eq!(stringify(&element_print(&Value::Null, &want("0"))), stringify(&want(r##"{"p":"x0xxgk","g":"epw9f3"}"##)));
    assert_eq!(stringify(&element_print(&want(r##"{"a":1}"##), &Value::Null)), stringify(&want(r##"{"p":"12qlvkh","g":"x0xxgk"}"##)));
    assert_eq!(
        stringify(&clean_history(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"i1","code":"","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"X","rev":"B","hash":"h9","state":"weird"},{"id":"s1","number":"dup"}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"bad id"},{"code":"B"}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1","bad elem"],"rev":"A","link":"https://x","app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"},{"id":"r2","kind":"bogus"}]}"##
        ))),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"https://x","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]}"##
        ))
    );
    let hist = want(
        r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","by":"B. Person","note":"more","app":"markupcraft","stage":"tender","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"revised","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]}"##,
    );
    let present = |r: &Value| -> Value {
        if r.is_null() {
            Value::Null
        } else {
            want(&format!(
                "{{\"id\":\"{}\",\"rev\":\"{}\"}}",
                r["issue"]["id"].as_str().unwrap_or(""),
                r["sheet"]["rev"].as_str().unwrap_or("")
            ))
        }
    };
    assert_eq!(stringify(&present(&last_issue_of(&hist, "s1", None))), stringify(&want(r##"{"id":"i2","rev":"B"}"##)));
    assert_eq!(stringify(&present(&last_issue_of(&hist, "s3", None))), stringify(&want(r##"{"id":"i2","rev":"B"}"##)));
    assert_eq!(stringify(&present(&last_issue_of(&hist, "zz", None))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&present(&last_issue_of(&hist, "s1", Some("i2")))), stringify(&want(r##"{"id":"i1","rev":"A"}"##)));
    assert_eq!(sheet_rev(&hist, "s1"), "B");
    assert_eq!(sheet_rev(&hist, "s3"), "B");
    assert_eq!(sheet_rev(&hist, "zz"), "");
    assert_eq!(next_code(&hist), "C");
    let plan = plan_issue(
        &hist,
        &want(
            r##"{"sheets":[{"id":"s1","number":"A-101","title":"Plan","hash":"h5","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","hash":"h3"},{"id":"s4","number":"A-104","title":"New","hash":"h4"}],"purpose":"construction","name":"Third","date":"2026-12-12","by":"C","note":"n3","app":"markupcraft","stage":"construction","elements":5}"##,
        ),
    );
    assert_eq!(
        stringify(&plan),
        stringify(&want(
            r##"{"id":"iwxl9ng","code":"C","purpose":"construction","name":"Third","date":"2026-12-12","by":"C","note":"n3","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"unchanged","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"unchanged","scope":null},{"id":"s4","number":"A-104","title":"New","rev":"C","hash":"h4","def":"","state":"first","scope":null}],"elements":5,"snapshot":null}"##
        ))
    );
    let hist2 = add_issue(&hist, &plan);
    assert_eq!(
        stringify(&hist2),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","by":"B. Person","note":"more","app":"markupcraft","stage":"tender","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"revised","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"iwxl9ng","code":"C","purpose":"construction","name":"Third","date":"2026-12-12","by":"C","note":"n3","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"unchanged","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"unchanged","scope":null},{"id":"s4","number":"A-104","title":"New","rev":"C","hash":"h4","def":"","state":"first","scope":null}],"elements":5,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]}"##
        ))
    );
    assert_eq!(
        stringify(&remove_issue(&hist2, "i1")),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","by":"B. Person","note":"more","app":"markupcraft","stage":"tender","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"revised","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"iwxl9ng","code":"C","purpose":"construction","name":"Third","date":"2026-12-12","by":"C","note":"n3","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"unchanged","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"unchanged","scope":null},{"id":"s4","number":"A-104","title":"New","rev":"C","hash":"h4","def":"","state":"first","scope":null}],"elements":5,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]}"##
        ))
    );
    let old_pairs = want(
        r##"[["e1",{"p":"p1","g":"g1","c":"Wall","s":"st1"}],["e2",{"p":"p2","g":"g2","c":"Door","s":"st1"}],["e3",{"p":"p3","g":"g3","c":"Wall","s":"st2"}]]"##,
    );
    let new_pairs = want(
        r##"[["e1",{"p":"p1","g":"g1","c":"Wall","s":"st1"}],["e2",{"p":"pX","g":"g2","c":"Door","s":"st1"}],["e4",{"p":"p4","g":"g4","c":"Wall","s":"st1"}]]"##,
    );
    assert_eq!(pack_prints(&old_pairs), "Wall,Door|st1,st2|e1 p1 g1 0 0;e2 p2 g2 1 0;e3 p3 g3 0 1");
    assert_eq!(
        stringify(&unpack_prints(&pack_prints(&old_pairs))),
        stringify(&want(
            r##"[["e1",{"p":"p1","g":"g1","c":"Wall","s":"st1"}],["e2",{"p":"p2","g":"g2","c":"Door","s":"st1"}],["e3",{"p":"p3","g":"g3","c":"Wall","s":"st2"}]]"##
        ))
    );
    assert_eq!(pack_prints(&want("[]")), "");
    assert_eq!(unpack_prints("bad").as_array().map(|a| a.len()).unwrap_or(1), 0);
    assert_eq!(stringify(&unpack_prints(&pack_prints(&want(r##"[["zz z",{"p":"p","g":"g","c":"c","s":"s"}]]"##)))), stringify(&want("[]")));
    assert_eq!(
        stringify(&compare_prints(&old_pairs, &new_pairs)),
        stringify(&want(r##"{"added":["e4"],"removed":["e3"],"changed":[{"guid":"e2","props":true,"shape":false}],"same":1}"##))
    );
    assert_eq!(
        stringify(&compare_prints(&want("[]"), &old_pairs)),
        stringify(&want(r##"{"added":["e1","e2","e3"],"removed":[],"changed":[],"same":0}"##))
    );
    let issue1 = want(
        r##"{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}"##,
    );
    assert_eq!(
        stringify(&changes_since(
            &issue1,
            &want(
                r##"{"sheets":[{"id":"s1","number":"A-101","title":"Plan","hash":"h5"},{"id":"s3","number":"A-103","title":"Section","hash":"h3"},{"id":"s4","number":"A-104","title":"New","hash":"h4"}],"prints":[["e1",{"p":"p1","g":"g1","c":"Wall","s":"st1"}],["e2",{"p":"pX","g":"g2","c":"Door","s":"st1"}],["e4",{"p":"p4","g":"g4","c":"Wall","s":"st1"}]],"oldPrints":[["e1",{"p":"p1","g":"g1","c":"Wall","s":"st1"}],["e2",{"p":"p2","g":"g2","c":"Door","s":"st1"}],["e3",{"p":"p3","g":"g3","c":"Wall","s":"st2"}]]}"##
            )
        )),
        stringify(&want(
            r##"{"sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","state":"changed","why":["elements"],"elements":{"added":["e4"],"removed":["e3"],"changed":["e2"]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","state":"removed","why":[],"elements":{"added":[],"removed":[],"changed":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"","state":"added","why":[],"elements":{"added":[],"removed":[],"changed":[]}},{"id":"s4","number":"A-104","title":"New","rev":"","state":"added","why":[],"elements":{"added":[],"removed":[],"changed":[]}}],"elements":{"added":["e4"],"removed":["e3"],"changed":[{"guid":"e2","props":true,"shape":false}],"same":1},"counts":{"same":0,"changed":1,"added":2,"removed":1}}"##
        ))
    );
    assert_eq!(
        stringify(&changes_since(
            &issue1,
            &want(r##"{"sheets":[{"id":"s1","number":"A-101","title":"Plan","hash":"h5"}],"prints":null,"oldPrints":null}"##)
        )),
        stringify(&want(
            r##"{"sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","state":"changed","why":["sheet"],"elements":{"added":[],"removed":[],"changed":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","state":"removed","why":[],"elements":{"added":[],"removed":[],"changed":[]}}],"elements":null,"counts":{"same":0,"changed":1,"added":0,"removed":1}}"##
        ))
    );
    assert_eq!(next_ref(&hist, "instruction", &want("[]")), "SI-004");
    assert_eq!(next_ref(&hist, "markup", &want("[]")), "MK-001");
    assert_eq!(next_ref(&hist, "cloud", &want(r##"[{"ref":"RC-002"},{"ref":"SI-009"}]"##)), "RC-003");
    assert_eq!(next_ref(&hist, "note", &want("[]")), "N-001");
    let rec = want(
        r##"{"id":"r2","kind":"markup","issue":"i2","ref":"MK-001","title":"Markup back","date":"2026-12-11","by":"C","note":"m","status":"answered","sheets":["A-101"],"elements":["e2"],"rev":"B","link":"","file":{"name":"m.pdf","bytes":99,"sha256":""},"app":"markupcraft","target":"mk1","at":"2026-12-11T09:00:00Z"}"##,
    );
    let rec2 = want(
        r##"{"id":"r1","kind":"markup","issue":"i2","ref":"MK-001","title":"Markup back","date":"2026-12-11","by":"C","note":"replaced","status":"answered","sheets":["A-101"],"elements":["e2"],"rev":"B","link":"","file":{"name":"m.pdf","bytes":99,"sha256":""},"app":"markupcraft","target":"mk1","at":"2026-12-11T09:00:00Z"}"##,
    );
    assert_eq!(
        stringify(&put_record(&hist, &rec)),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","by":"B. Person","note":"more","app":"markupcraft","stage":"tender","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"revised","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"},{"id":"r2","kind":"markup","issue":"i2","ref":"MK-001","title":"Markup back","date":"2026-12-11","by":"C","note":"m","status":"answered","sheets":["A-101"],"elements":["e2"],"rev":"B","link":"","file":{"name":"m.pdf","bytes":99,"sha256":""},"app":"markupcraft","target":"mk1","at":"2026-12-11T09:00:00Z"}]}"##
        ))
    );
    assert_eq!(
        stringify(&put_record(&hist, &rec2)),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","by":"B. Person","note":"more","app":"markupcraft","stage":"tender","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"revised","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"markup","issue":"i2","ref":"MK-001","title":"Markup back","date":"2026-12-11","by":"C","note":"replaced","status":"answered","sheets":["A-101"],"elements":["e2"],"rev":"B","link":"","file":{"name":"m.pdf","bytes":99,"sha256":""},"app":"markupcraft","target":"mk1","at":"2026-12-11T09:00:00Z"}]}"##
        ))
    );
    assert_eq!(
        stringify(&drop_record(&hist, "r1")),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","by":"B. Person","note":"more","app":"markupcraft","stage":"tender","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"revised","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[]}"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(records_for(&hist, &want(r##"{}"##)))),
        stringify(&want(
            r##"[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(records_for(&hist, &want(r##"{"issue":"i1"}"##)))),
        stringify(&want(
            r##"[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(records_for(&hist, &want(r##"{"kind":"instruction"}"##)))),
        stringify(&want(
            r##"[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(records_for(&hist, &want(r##"{"sheet":"A-101"}"##)))),
        stringify(&want(
            r##"[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(records_for(
            &hist,
            &want(
                r##"{"issue":"i2","extra":[{"id":"r2","kind":"markup","issue":"i2","ref":"MK-001","title":"Markup back","date":"2026-12-11","by":"C","note":"m","status":"answered","sheets":["A-101"],"elements":["e2"],"rev":"B","link":"","file":{"name":"m.pdf","bytes":99,"sha256":""},"app":"markupcraft","target":"mk1","at":"2026-12-11T09:00:00Z"}]}"##
            )
        ))),
        stringify(&want(
            r##"[{"id":"r2","kind":"markup","issue":"i2","ref":"MK-001","title":"Markup back","date":"2026-12-11","by":"C","note":"m","status":"answered","sheets":["A-101"],"elements":["e2"],"rev":"B","link":"","file":{"name":"m.pdf","bytes":99,"sha256":""},"app":"markupcraft","target":"mk1","at":"2026-12-11T09:00:00Z"}]"##
        ))
    );
    let words = want(
        r##"{"sheet":"Sheet","title":"Title","current":"Current","issue":"Issue","date":"Date","purpose":"Purpose","name":"Name","by":"By","sheets":"Sheets","first":"First","revised":"Revised","unchanged":"Unchanged","records":"Records","note":"Note","ref":"Reference","kind":"Kind","status":"Status","rev":"Revision","link":"Link"}"##,
    );
    assert_eq!(
        stringify(&changelog(&hist, &json!({"records": [rec]}))),
        stringify(&want(
            r##"{"issues":[{"id":"i1","code":"A","date":"2026-12-01","purpose":"information","name":"First issue","by":"A. Person","note":"initial","stage":"construction","app":"markupcraft","sheets":2,"first":2,"revised":0,"unchanged":0,"records":1},{"id":"i2","code":"B","date":"2026-12-10","purpose":"tender","name":"Second","by":"B. Person","note":"more","stage":"tender","app":"markupcraft","sheets":2,"first":1,"revised":1,"unchanged":0,"records":1}],"sheets":[{"id":"s1","number":"A-101","title":"Plan","revs":[{"issue":"i1","code":"A","rev":"A","state":"first"},{"issue":"i2","code":"B","rev":"B","state":"revised"}],"current":"B"},{"id":"s2","number":"A-102","title":"Elev","revs":[{"issue":"i1","code":"A","rev":"A","state":"first"},null],"current":"A"},{"id":"s3","number":"A-103","title":"Section","revs":[null,{"issue":"i2","code":"B","rev":"B","state":"first"}],"current":"B"}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z","issueCode":"A"},{"id":"r2","kind":"markup","issue":"i2","ref":"MK-001","title":"Markup back","date":"2026-12-11","by":"C","note":"m","status":"answered","sheets":["A-101"],"elements":["e2"],"rev":"B","link":"","file":{"name":"m.pdf","bytes":99,"sha256":""},"app":"markupcraft","target":"mk1","at":"2026-12-11T09:00:00Z","issueCode":"B"}]}"##
        ))
    );
    assert_eq!(
        stringify(&changelog_table(&hist, &words, &json!({}))),
        stringify(&want(
            r##"{"head":["Sheet","Title","A 2026-12-01","B 2026-12-10","Current"],"rows":[["A-101","Plan","A","B","B"],["A-102","Elev","A","","A"],["A-103","Section","","B","B"]],"log":{"issues":[{"id":"i1","code":"A","date":"2026-12-01","purpose":"information","name":"First issue","by":"A. Person","note":"initial","stage":"construction","app":"markupcraft","sheets":2,"first":2,"revised":0,"unchanged":0,"records":1},{"id":"i2","code":"B","date":"2026-12-10","purpose":"tender","name":"Second","by":"B. Person","note":"more","stage":"tender","app":"markupcraft","sheets":2,"first":1,"revised":1,"unchanged":0,"records":0}],"sheets":[{"id":"s1","number":"A-101","title":"Plan","revs":[{"issue":"i1","code":"A","rev":"A","state":"first"},{"issue":"i2","code":"B","rev":"B","state":"revised"}],"current":"B"},{"id":"s2","number":"A-102","title":"Elev","revs":[{"issue":"i1","code":"A","rev":"A","state":"first"},null],"current":"A"},{"id":"s3","number":"A-103","title":"Section","revs":[null,{"issue":"i2","code":"B","rev":"B","state":"first"}],"current":"B"}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z","issueCode":"A"}]}}"##
        ))
    );
    assert_eq!(
        changelog_csv(&hist, &words, &json!({})),
        "Issue,Date,Purpose,Name,By,Sheets,First,Revised,Unchanged,Records,Note\r\nA,2026-12-01,information,First issue,A. Person,2,2,0,0,1,initial\r\nB,2026-12-10,tender,Second,B. Person,2,1,1,0,0,more\r\n\r\nSheet,Title,A 2026-12-01,B 2026-12-10,Current\r\nA-101,Plan,A,B,B\r\nA-102,Elev,A,,A\r\nA-103,Section,,B,B\r\n\r\nReference,Kind,Issue,Date,Title,Status,Sheets,Revision,By,Link,Note\r\nSI-003,instruction,A,2026-12-02,Fix it,open,A-101,A,B,,n\r\n"
    );
    assert_eq!(
        changelog_markdown(&hist, &words, &json!({})),
        "| Issue | Date | Purpose | Sheets | Revised | Note |\n| --- | --- | --- | --- | --- | --- |\n| A | 2026-12-01 | information | 2 | 0 | First issue: initial |\n| B | 2026-12-10 | tender | 2 | 1 | Second: more |\n\n| Sheet | Title | A 2026-12-01 | B 2026-12-10 | Current |\n| --- | --- | --- | --- | --- |\n| A-101 | Plan | A | B | B |\n| A-102 | Elev | A |  | A |\n| A-103 | Section |  | B | B |\n\n| Reference | Kind | Issue | Date | Title | Status |\n| --- | --- | --- | --- | --- | --- |\n| SI-003 | instruction | A | 2026-12-02 | Fix it | open |"
    );
    assert_eq!(
        changelog_csv(&hist, &json!({}), &json!({})),
        "Issue,Date,Purpose,Name,By,Sheets,First issue,Revised,Unchanged,Records,Note\r\nA,2026-12-01,information,First issue,A. Person,2,2,0,0,1,initial\r\nB,2026-12-10,tender,Second,B. Person,2,1,1,0,0,more\r\n\r\nSheet,Title,A 2026-12-01,B 2026-12-10,Current revision\r\nA-101,Plan,A,B,B\r\nA-102,Elev,A,,A\r\nA-103,Section,,B,B\r\n\r\nReference,Kind,Issue,Date,Title,Status,Sheets,Revision,By,Link or file,Note\r\nSI-003,instruction,A,2026-12-02,Fix it,open,A-101,A,B,,n\r\n"
    );
    assert_eq!(changelog_markdown(&empty_history(), &words, &json!({})), "Nothing has been issued yet.");
    let prints = want(r##"{"i1":"c1|s1|e1 p g 0 0"}"##);
    assert_eq!(
        history_json(&hist, &json!({"prints": prints})),
        "{\n \"format\": \"cadcraft-issues\",\n \"version\": 1,\n \"issues\": [\n  {\n   \"id\": \"i1\",\n   \"code\": \"A\",\n   \"purpose\": \"information\",\n   \"name\": \"First issue\",\n   \"date\": \"2026-12-01\",\n   \"by\": \"A. Person\",\n   \"note\": \"initial\",\n   \"app\": \"markupcraft\",\n   \"stage\": \"construction\",\n   \"sheets\": [\n    {\n     \"id\": \"s1\",\n     \"number\": \"A-101\",\n     \"title\": \"Plan\",\n     \"rev\": \"A\",\n     \"hash\": \"h1\",\n     \"def\": \"d1\",\n     \"state\": \"first\",\n     \"scope\": {\n      \"all\": true,\n      \"storeys\": [],\n      \"classes\": []\n     }\n    },\n    {\n     \"id\": \"s2\",\n     \"number\": \"A-102\",\n     \"title\": \"Elev\",\n     \"rev\": \"A\",\n     \"hash\": \"h2\",\n     \"def\": \"\",\n     \"state\": \"first\",\n     \"scope\": null\n    }\n   ],\n   \"elements\": 2,\n   \"snapshot\": {\n    \"name\": \"f.pdf\",\n    \"bytes\": 1234,\n    \"sha256\": \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n   }\n  },\n  {\n   \"id\": \"i2\",\n   \"code\": \"B\",\n   \"purpose\": \"tender\",\n   \"name\": \"Second\",\n   \"date\": \"2026-12-10\",\n   \"by\": \"B. Person\",\n   \"note\": \"more\",\n   \"app\": \"markupcraft\",\n   \"stage\": \"tender\",\n   \"sheets\": [\n    {\n     \"id\": \"s1\",\n     \"number\": \"A-101\",\n     \"title\": \"Plan\",\n     \"rev\": \"B\",\n     \"hash\": \"h5\",\n     \"def\": \"\",\n     \"state\": \"revised\",\n     \"scope\": {\n      \"all\": true,\n      \"storeys\": [],\n      \"classes\": []\n     }\n    },\n    {\n     \"id\": \"s3\",\n     \"number\": \"A-103\",\n     \"title\": \"Section\",\n     \"rev\": \"B\",\n     \"hash\": \"h3\",\n     \"def\": \"\",\n     \"state\": \"first\",\n     \"scope\": null\n    }\n   ],\n   \"elements\": 0,\n   \"snapshot\": null\n  }\n ],\n \"records\": [\n  {\n   \"id\": \"r1\",\n   \"kind\": \"instruction\",\n   \"issue\": \"i1\",\n   \"ref\": \"SI-003\",\n   \"title\": \"Fix it\",\n   \"date\": \"2026-12-02\",\n   \"by\": \"B\",\n   \"note\": \"n\",\n   \"status\": \"open\",\n   \"sheets\": [\n    \"A-101\"\n   ],\n   \"elements\": [\n    \"e1\"\n   ],\n   \"rev\": \"A\",\n   \"link\": \"\",\n   \"file\": null,\n   \"app\": \"markupcraft\",\n   \"target\": \"t\",\n   \"at\": \"2026-12-02T10:00:00Z\"\n  }\n ],\n \"prints\": {\n  \"i1\": \"c1|s1|e1 p g 0 0\"\n }\n}"
    );
    assert_eq!(
        history_json(&hist, &json!({})),
        "{\n \"format\": \"cadcraft-issues\",\n \"version\": 1,\n \"issues\": [\n  {\n   \"id\": \"i1\",\n   \"code\": \"A\",\n   \"purpose\": \"information\",\n   \"name\": \"First issue\",\n   \"date\": \"2026-12-01\",\n   \"by\": \"A. Person\",\n   \"note\": \"initial\",\n   \"app\": \"markupcraft\",\n   \"stage\": \"construction\",\n   \"sheets\": [\n    {\n     \"id\": \"s1\",\n     \"number\": \"A-101\",\n     \"title\": \"Plan\",\n     \"rev\": \"A\",\n     \"hash\": \"h1\",\n     \"def\": \"d1\",\n     \"state\": \"first\",\n     \"scope\": {\n      \"all\": true,\n      \"storeys\": [],\n      \"classes\": []\n     }\n    },\n    {\n     \"id\": \"s2\",\n     \"number\": \"A-102\",\n     \"title\": \"Elev\",\n     \"rev\": \"A\",\n     \"hash\": \"h2\",\n     \"def\": \"\",\n     \"state\": \"first\",\n     \"scope\": null\n    }\n   ],\n   \"elements\": 2,\n   \"snapshot\": {\n    \"name\": \"f.pdf\",\n    \"bytes\": 1234,\n    \"sha256\": \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n   }\n  },\n  {\n   \"id\": \"i2\",\n   \"code\": \"B\",\n   \"purpose\": \"tender\",\n   \"name\": \"Second\",\n   \"date\": \"2026-12-10\",\n   \"by\": \"B. Person\",\n   \"note\": \"more\",\n   \"app\": \"markupcraft\",\n   \"stage\": \"tender\",\n   \"sheets\": [\n    {\n     \"id\": \"s1\",\n     \"number\": \"A-101\",\n     \"title\": \"Plan\",\n     \"rev\": \"B\",\n     \"hash\": \"h5\",\n     \"def\": \"\",\n     \"state\": \"revised\",\n     \"scope\": {\n      \"all\": true,\n      \"storeys\": [],\n      \"classes\": []\n     }\n    },\n    {\n     \"id\": \"s3\",\n     \"number\": \"A-103\",\n     \"title\": \"Section\",\n     \"rev\": \"B\",\n     \"hash\": \"h3\",\n     \"def\": \"\",\n     \"state\": \"first\",\n     \"scope\": null\n    }\n   ],\n   \"elements\": 0,\n   \"snapshot\": null\n  }\n ],\n \"records\": [\n  {\n   \"id\": \"r1\",\n   \"kind\": \"instruction\",\n   \"issue\": \"i1\",\n   \"ref\": \"SI-003\",\n   \"title\": \"Fix it\",\n   \"date\": \"2026-12-02\",\n   \"by\": \"B\",\n   \"note\": \"n\",\n   \"status\": \"open\",\n   \"sheets\": [\n    \"A-101\"\n   ],\n   \"elements\": [\n    \"e1\"\n   ],\n   \"rev\": \"A\",\n   \"link\": \"\",\n   \"file\": null,\n   \"app\": \"markupcraft\",\n   \"target\": \"t\",\n   \"at\": \"2026-12-02T10:00:00Z\"\n  }\n ]\n}"
    );
    assert_eq!(
        stringify(&read_history_json(&want(
            r##""{\n \"format\": \"cadcraft-issues\",\n \"version\": 1,\n \"issues\": [\n  {\n   \"id\": \"i1\",\n   \"code\": \"A\",\n   \"purpose\": \"information\",\n   \"name\": \"First issue\",\n   \"date\": \"2026-12-01\",\n   \"by\": \"A. Person\",\n   \"note\": \"initial\",\n   \"app\": \"markupcraft\",\n   \"stage\": \"construction\",\n   \"sheets\": [\n    {\n     \"id\": \"s1\",\n     \"number\": \"A-101\",\n     \"title\": \"Plan\",\n     \"rev\": \"A\",\n     \"hash\": \"h1\",\n     \"def\": \"d1\",\n     \"state\": \"first\",\n     \"scope\": {\n      \"all\": true,\n      \"storeys\": [],\n      \"classes\": []\n     }\n    },\n    {\n     \"id\": \"s2\",\n     \"number\": \"A-102\",\n     \"title\": \"Elev\",\n     \"rev\": \"A\",\n     \"hash\": \"h2\",\n     \"def\": \"\",\n     \"state\": \"first\",\n     \"scope\": null\n    }\n   ],\n   \"elements\": 2,\n   \"snapshot\": {\n    \"name\": \"f.pdf\",\n    \"bytes\": 1234,\n    \"sha256\": \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n   }\n  },\n  {\n   \"id\": \"i2\",\n   \"code\": \"B\",\n   \"purpose\": \"tender\",\n   \"name\": \"Second\",\n   \"date\": \"2026-12-10\",\n   \"by\": \"B. Person\",\n   \"note\": \"more\",\n   \"app\": \"markupcraft\",\n   \"stage\": \"tender\",\n   \"sheets\": [\n    {\n     \"id\": \"s1\",\n     \"number\": \"A-101\",\n     \"title\": \"Plan\",\n     \"rev\": \"B\",\n     \"hash\": \"h5\",\n     \"def\": \"\",\n     \"state\": \"revised\",\n     \"scope\": {\n      \"all\": true,\n      \"storeys\": [],\n      \"classes\": []\n     }\n    },\n    {\n     \"id\": \"s3\",\n     \"number\": \"A-103\",\n     \"title\": \"Section\",\n     \"rev\": \"B\",\n     \"hash\": \"h3\",\n     \"def\": \"\",\n     \"state\": \"first\",\n     \"scope\": null\n    }\n   ],\n   \"elements\": 0,\n   \"snapshot\": null\n  }\n ],\n \"records\": [\n  {\n   \"id\": \"r1\",\n   \"kind\": \"instruction\",\n   \"issue\": \"i1\",\n   \"ref\": \"SI-003\",\n   \"title\": \"Fix it\",\n   \"date\": \"2026-12-02\",\n   \"by\": \"B\",\n   \"note\": \"n\",\n   \"status\": \"open\",\n   \"sheets\": [\n    \"A-101\"\n   ],\n   \"elements\": [\n    \"e1\"\n   ],\n   \"rev\": \"A\",\n   \"link\": \"\",\n   \"file\": null,\n   \"app\": \"markupcraft\",\n   \"target\": \"t\",\n   \"at\": \"2026-12-02T10:00:00Z\"\n  }\n ],\n \"prints\": {\n  \"i1\": \"c1|s1|e1 p g 0 0\"\n }\n}""##
        ))),
        stringify(&want(
            r##"{"ok":true,"history":{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","by":"B. Person","note":"more","app":"markupcraft","stage":"tender","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"revised","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"i1","ref":"SI-003","title":"Fix it","date":"2026-12-02","by":"B","note":"n","status":"open","sheets":["A-101"],"elements":["e1"],"rev":"A","link":"","file":null,"app":"markupcraft","target":"t","at":"2026-12-02T10:00:00Z"}]},"prints":{"i1":"c1|s1|e1 p g 0 0"}}"##
        ))
    );
    assert_eq!(stringify(&read_history_json(&want(r##""not json""##))), stringify(&want(r##"{"ok":false,"why":"json"}"##)));
    assert_eq!(stringify(&read_history_json(&want(r##""{\"format\":\"x\"}""##))), stringify(&want(r##"{"ok":false,"why":"format"}"##)));
    assert_eq!(
        stringify(&read_history_json(&want(r##""{\"format\":\"cadcraft-issues\",\"version\":9}""##))),
        stringify(&want(r##"{"ok":false,"why":"newer"}"##))
    );
    assert_eq!(stringify(&read_history_json(&want(r##"null"##))), stringify(&want(r##"{"ok":false,"why":"format"}"##)));
    assert_eq!(
        stringify(&read_history_json(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[],"records":[],"prints":{"i1":"z","b d":"y"}}"##
        ))),
        stringify(&want(
            r##"{"ok":true,"history":{"format":"cadcraft-issues","version":1,"issues":[],"records":[]},"prints":{"i1":"z"}}"##
        ))
    );
    let hist_b = want(
        r##"{"issues":[{"id":"i3","code":"C","name":"Third B","date":"2026-11-01","sheets":[{"id":"s9","number":"A-109","title":"Other","rev":"A","hash":"h9","state":"first"}]}],"records":[{"id":"r3","kind":"note","ref":"N-001","title":"Note","date":"2026-12-03","by":"D","status":"open","at":"2026-12-03T10:00:00Z"},{"id":"r1","kind":"instruction","ref":"SI-003","title":"Fix it again","date":"2026-12-05","by":"E","status":"closed","at":"2026-12-05T10:00:00Z"}]}"##,
    );
    assert_eq!(
        stringify(&merge_history(&hist, &hist_b)),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i3","code":"C","purpose":"information","name":"Third B","date":"2026-11-01","by":"","note":"","app":"","stage":"","sheets":[{"id":"s9","number":"A-109","title":"Other","rev":"A","hash":"h9","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"i1","code":"A","purpose":"information","name":"First issue","date":"2026-12-01","by":"A. Person","note":"initial","app":"markupcraft","stage":"construction","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"h1","def":"d1","state":"first","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s2","number":"A-102","title":"Elev","rev":"A","hash":"h2","def":"","state":"first","scope":null}],"elements":2,"snapshot":{"name":"f.pdf","bytes":1234,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","by":"B. Person","note":"more","app":"markupcraft","stage":"tender","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h5","def":"","state":"revised","scope":{"all":true,"storeys":[],"classes":[]}},{"id":"s3","number":"A-103","title":"Section","rev":"B","hash":"h3","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[{"id":"r1","kind":"instruction","issue":"","ref":"SI-003","title":"Fix it again","date":"2026-12-05","by":"E","note":"","status":"closed","sheets":[],"elements":[],"rev":"","link":"","file":null,"app":"","target":"","at":"2026-12-05T10:00:00Z"},{"id":"r3","kind":"note","issue":"","ref":"N-001","title":"Note","date":"2026-12-03","by":"D","note":"","status":"open","sheets":[],"elements":[],"rev":"","link":"","file":null,"app":"","target":"","at":"2026-12-03T10:00:00Z"}],"added":{"issues":1,"records":1}}"##
        ))
    );
    let entries = want(
        r##"[{"sheet":"s1","number":"A-101","rev":"A","date":"2026-12-01","note":"first"},{"sheet":"s2","number":"A-102","rev":"A","date":"2026-12-01","note":"first"},{"sheet":"s1","number":"A-101","rev":"B","date":"2026-12-05","note":"second"},{"sheet":"bad sheet!","number":"X","rev":"P1","date":"2026-12-05","note":"second"}]"##,
    );
    assert_eq!(
        stringify(&from_sheet_issues(&entries, &want(r##"{"app":"detailcraft","titles":{"s1":"Plan"}}"##))),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"i1r9vqzm","code":"A","purpose":"construction","name":"","date":"2026-12-01","by":"","note":"first","app":"detailcraft","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"A","hash":"","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"","rev":"A","hash":"","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"ih9cpdw","code":"P1","purpose":"construction","name":"","date":"2026-12-05","by":"","note":"second","app":"detailcraft","stage":"","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"","def":"","state":"revised","scope":null},{"id":"bad_sheet_","number":"X","title":"","rev":"P1","hash":"","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[]}"##
        ))
    );
    assert_eq!(
        stringify(&from_sheet_issues(&entries, &want("{}"))),
        stringify(&want(
            r##"{"format":"cadcraft-issues","version":1,"issues":[{"id":"ikuxmc7","code":"A","purpose":"construction","name":"","date":"2026-12-01","by":"","note":"first","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"","rev":"A","hash":"","def":"","state":"first","scope":null},{"id":"s2","number":"A-102","title":"","rev":"A","hash":"","def":"","state":"first","scope":null}],"elements":0,"snapshot":null},{"id":"i1862eun","code":"P1","purpose":"construction","name":"","date":"2026-12-05","by":"","note":"second","app":"","stage":"","sheets":[{"id":"s1","number":"A-101","title":"","rev":"B","hash":"","def":"","state":"revised","scope":null},{"id":"bad_sheet_","number":"X","title":"","rev":"P1","hash":"","def":"","state":"first","scope":null}],"elements":0,"snapshot":null}],"records":[]}"##
        ))
    );
}
