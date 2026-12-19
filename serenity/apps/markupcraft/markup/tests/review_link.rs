//! Review links (`review-link.js`, 0.10 BK.177, the pure part) against the JS module's own answers (run under node):
//! the pack, the sheet plan and the client's comments as notes.

use cc_markup::js::to_iso_s;
use cc_markup::json::stringify;
use cc_markup::review_link::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[test]
fn the_pack_and_the_plan() {
    let pack = build_pack(
        &json!({ "code": " A-1 ", "date": "2026-10-20", "name": " Issue 1 ", "purpose": "bid", "signedBy": "Pat", "note": " hi ",
        "sheets": [{ "name": "A-101.pdf", "rev": "r2", "size": 1234.9, "sha256": SHA }, { "name": "", "rev": "", "size": 0, "sha256": SHA },
            { "name": "B.pdf", "rev": "", "size": 12, "sha256": "xyz" }] }),
    );
    assert!(same(
        &pack,
        &json!({ "issue": { "code": "A-1", "date": "2026-10-20", "name": "Issue 1", "purpose": "bid", "signed_by": "Pat" }, "note": " hi ",
            "sheets": [{ "name": "A-101.pdf", "rev": "r2", "size": 1234, "sha256": SHA }] })
    ));
    let big = "x".repeat(3 * 1024 * 1024 + 1);
    let plan = plan_sheets(&[
        json!({ "name": "A.pdf", "bytes": [1, 2] }),
        json!({ "name": "B.DOCX", "bytes": [] }),
        json!({ "name": "C.png", "bytes": big }),
        json!({ "name": "C.jpg", "bytes": [] }),
    ]);
    assert!(same(
        &plan,
        &json!({ "keep": [{ "name": "A.pdf", "bytes": [1, 2] }, { "name": "C.jpg", "bytes": [] }],
            "skipped": [{ "name": "B.DOCX", "why": "type" }, { "name": "C.png", "why": "size" }] })
    ));
}

#[test]
fn the_comments_as_notes() {
    let sheets = vec![
        json!({ "key": "s:0", "name": "A-101.pdf", "width": 612, "height": 792 }),
        json!({ "key": "s:1", "name": "B-201.png", "width": 400 }),
    ];
    let comments = vec![
        json!({ "id": "C-1 ", "author": " Client Ann ", "body": "Move door", "sheet": "A-101", "at": 1_767_225_600_000u64 }),
        json!({ "id": "c-2", "author": "", "body": "  hi  ", "sheet": "zzz.pdf" }),
        json!({ "id": "C-1", "author": "x", "body": "dup", "sheet": "A-101" }),
        json!({ "id": "", "author": "", "body": "no id", "sheet": "B-201" }),
    ];
    let have = vec!["rv-c-2".to_string()];
    let now_ms = 1_795_000_000_000.0f64;
    let now_iso = to_iso_s(now_ms).unwrap_or_default();
    let notes = comment_notes(&comments, &sheets, &have, "Client comment", &[("s:0".to_string(), 2.0)], now_ms);
    assert!(same(
        &Value::Array(notes),
        &json!([
            { "id": "rv-c-1", "type": "note", "sheet": "s:0", "pts": [[36, 696]], "text": "Move door", "subject": "Client comment", "author": "Client Ann", "created": "2026-01-01T00:00:00Z", "status": "Open" },
            { "id": "rv-c-1", "type": "note", "sheet": "s:0", "pts": [[36, 666]], "text": "dup", "subject": "Client comment", "author": "x", "created": now_iso, "status": "Open" }
        ])
    ));
    assert!(comment_notes(&comments, &[], &[], "", &[], now_ms).is_empty());
}
