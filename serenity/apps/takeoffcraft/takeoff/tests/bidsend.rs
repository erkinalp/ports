//! The app side of sending a bid package (`bidsend.js`, 0.7 LC.13 B4): the scope lines, the create-package body (the
//! trimmed title, the ISO times, the empty opening time, the zone, the lines with no prices) and parseInvitees — pinned
//! against the JS module's answers (run under node).

use cc_takeoff::bidsend::*;
use cc_takeoff::jv;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}
fn label(k: &str) -> String {
    let n: i64 = k.split(':').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
    format!("Sheet {}", n + 1)
}
const PKG: &str = "{\"key\":\"09\",\"title\":\"Division 09\",\"items\":[{\"itemId\":\"i1\",\"name\":\"Base\",\"csi\":\"09 65 13\",\"qty\":4,\"unit\":\"LF\",\"sheets\":[\"h:1\"]},{\"itemId\":\"i2\",\"name\":\"Board\",\"csi\":\"\",\"qty\":null,\"unit\":\"\",\"sheets\":[]}],\"sheets\":[\"h:1\"]}";

#[test]
fn the_scope_and_the_body() {
    let pkg: Value = serde_json::from_str(PKG).unwrap_or(Value::Null);
    let f = |k: &str| label(k);
    let sl = scope_lines(&pkg, Some(&f));
    assert!(same(
        &Value::Array(sl),
        &json!([
            { "key": "i1", "name": "Base", "csi": "09 65 13", "qty": 4, "unit": "LF", "sheets": "Sheet 2" },
            { "key": "i2", "name": "Board", "csi": "", "qty": null, "unit": "", "sheets": "" }
        ])
    ));
    let pl = package_payload(
        &pkg,
        &json!({ "title": " Library: 09 ", "project": "Library", "message": "Hi",
        "due": "2026-11-02T22:00:00Z", "opens": null, "senderName": "Pat", "tz": "America/Toronto", "takeoff": "Library" }),
        Some(&f),
    );
    assert!(same(
        &pl,
        &json!({ "title": "Library: 09", "project": "Library", "pkg": "09", "trade": "Division 09", "takeoff": "Library",
            "sender_name": "Pat", "message": "Hi", "due": "2026-11-02T22:00:00.000Z", "opens": "", "tz": "America/Toronto",
            "lines": [
                { "key": "i1", "name": "Base", "csi": "09 65 13", "qty": 4, "unit": "LF", "sheets": "Sheet 2" },
                { "key": "i2", "name": "Board", "csi": "", "qty": null, "unit": "", "sheets": "" }
            ] })
    ));
    let pl2 = package_payload(&pkg, &json!({ "title": "x", "due": "2026-11-02T22:00:00Z", "opens": "2026-11-02T23:00:00Z" }), Some(&f));
    assert!(same(
        &pl2,
        &json!({ "title": "x", "project": "", "pkg": "09", "trade": "Division 09", "takeoff": "", "sender_name": "", "message": "",
            "due": "2026-11-02T22:00:00.000Z", "opens": "2026-11-02T23:00:00.000Z", "tz": "UTC",
            "lines": [
                { "key": "i1", "name": "Base", "csi": "09 65 13", "qty": 4, "unit": "LF", "sheets": "Sheet 2" },
                { "key": "i2", "name": "Board", "csi": "", "qty": null, "unit": "", "sheets": "" }
            ] })
    ));
    assert!(pl.get("lines").is_some());
    let text = jv::stringify(&pl);
    assert!(!text.contains("10000") && !text.contains("\"mat\"") && !text.contains("price"));
}

#[test]
fn invitees() {
    let text = "Sam Sub <SAM@Sub.example>; \"Doe, Jane\" <jane@doe.example>\nbob@bob.example, plain@x.example\nsam@sub.example\nnot an address\n<>\nfoo@bar";
    assert!(same(
        &parse_invitees(text),
        &json!({ "people": [
            { "email": "sam@sub.example", "name": "Sam Sub" },
            { "email": "jane@doe.example", "name": "Doe, Jane" },
            { "email": "bob@bob.example", "name": "" },
            { "email": "plain@x.example", "name": "" }
        ], "bad": ["not an address", "<>", "foo@bar"] })
    ));
    assert!(same(&parse_invitees(""), &json!({ "people": [], "bad": [] })));
}
