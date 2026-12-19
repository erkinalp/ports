//! Permit review comments as notes (`permit.js`, 0.8 round 3) against the JS module's own answers (run under node):
//! the CSV reader (quotes, doubled quotes, the formula guard), the comments and the notes.

use cc_markup::json::stringify;
use cc_markup::permit::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
const CSV: &str = "kind,where,rule,clause,required,found,source,comment,what to do\r\nfail,\"Level 1, Hall\",Egress width,1018.1,\"36 in\",\"30 in\",path/to/file,\"Door \"too narrow\", check\",\"Widen the door\"\r\nheads-up,Shaft,Fire rating,,2 h,1 h,,Stair door,Check rating\r\nquestion,,,,,,,Why?,\r\nbogus,,,,,,,x,\r\nfail,,,,,,,,\r\n";

#[test]
fn the_csv_and_the_comments() {
    assert!(same(
        &Value::Array(parse_csv(CSV).into_iter().map(|r| Value::Array(r.into_iter().map(Value::from).collect())).collect()),
        &json!([
            ["kind", "where", "rule", "clause", "required", "found", "source", "comment", "what to do"],
            [
                "fail",
                "Level 1, Hall",
                "Egress width",
                "1018.1",
                "36 in",
                "30 in",
                "path/to/file",
                "Door too narrow, check",
                "Widen the door"
            ],
            ["heads-up", "Shaft", "Fire rating", "", "2 h", "1 h", "", "Stair door", "Check rating"],
            ["question", "", "", "", "", "", "", "Why?", ""],
            ["bogus", "", "", "", "", "", "", "x", ""],
            ["fail", "", "", "", "", "", "", "", ""]
        ])
    ));
    assert!(same(
        &Value::Array(parse_csv("a,b\n'=1+1,'@x\n").into_iter().map(|r| Value::Array(r.into_iter().map(Value::from).collect())).collect()),
        &json!([["a", "b"], ["=1+1", "@x"]])
    ));
    let cs = comments_from_csv(CSV);
    assert!(same(
        &cs["comments"],
        &json!([
            { "kind": "fail", "where": "Level 1, Hall", "rule": "Egress width", "clause": "1018.1", "required": "36 in", "found": "30 in", "source": "path/to/file", "comment": "Door too narrow, check", "fix": "Widen the door" },
            { "kind": "heads-up", "where": "Shaft", "rule": "Fire rating", "clause": "", "required": "2 h", "found": "1 h", "source": "", "comment": "Stair door", "fix": "Check rating" },
            { "kind": "question", "where": "", "rule": "", "clause": "", "required": "", "found": "", "source": "", "comment": "Why?", "fix": "" }
        ])
    ));
    assert_eq!(cs["bad"], json!(2));
    assert!(same(&comments_from_csv("x,y\n1,2"), &json!({ "comments": [], "bad": 1 })));
    assert!(same(&comments_from_csv(""), &json!({ "comments": [], "bad": 0 })));
}

#[test]
fn the_notes() {
    let cs = comments_from_csv(CSV);
    let comments = cs["comments"].as_array().cloned().unwrap_or_default();
    let notes = permit_notes(&comments, Some("s:0"), Some([0.0, 0.0, 612.0, 792.0]), "Ann", 26.0, None);
    assert!(same(
        &Value::Array(notes),
        &json!([
            { "sheet": "s:0", "type": "note", "pts": [[24, 768]], "author": "Ann", "text": "Fails: Egress width. Door too narrow, check (1018.1, needs 36 in, found 30 in, Level 1, Hall)", "comment": "Widen the door", "subject": "Permit review", "status": "Open" },
            { "sheet": "s:0", "type": "note", "pts": [[24, 742]], "author": "Ann", "text": "Heads-up: Fire rating. Stair door (needs 2 h, found 1 h, Shaft)", "comment": "Check rating", "subject": "Permit review", "status": "Open" },
            { "sheet": "s:0", "type": "note", "pts": [[24, 716]], "author": "Ann", "text": "Question. Why?", "comment": "", "subject": "Permit review", "status": "Open" }
        ])
    ));
    let one = permit_notes(
        &comments[..1],
        Some("s:1"),
        Some([10.0, 20.0, 300.0, 400.0]),
        "",
        30.0,
        Some(&json!({ "fail": "Hata", "needs": "gerek", "subject": "İzin" })),
    );
    assert!(same(
        &Value::Array(one),
        &json!([{ "sheet": "s:1", "type": "note", "pts": [[34, 376]], "author": "", "text": "Hata: Egress width. Door too narrow, check (1018.1, gerek 36 in, found 30 in, Level 1, Hall)", "comment": "Widen the door", "subject": "İzin", "status": "Open" }])
    ));
}
