//! The table sign-off (`tables/signoff.js`, 0.10 BK.62) against the JS module's own answers (run under node): the
//! fingerprints, the record, the cleaning and the holds rule.

use cc_markup::json::stringify;
use cc_markup::signoff::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}

#[test]
fn the_signoff() {
    let lines = vec![
        json!({ "key": "a", "qty": 1.23456789012345, "unit": "m", "waste": 0.1, "mat": 2, "lab": 3, "total": 5.1 }),
        json!({ "key": "b", "qty": 2, "unit": "EA", "waste": 0, "mat": 0, "lab": 0, "total": 2 }),
        json!({ "key": "c", "qty": 3, "total": 7 }),
    ];
    assert_eq!(fingerprint(&lines, 14.1), "6f1303d8fc20ef82");
    assert_eq!(fingerprint(&[], 0.0), "2824ca615fafc2f3");
    let mk = make_signoff(
        &json!({ "by": " Ann ", "role": " PM ", "at": "2026-12-10T12:34:56Z", "total": 14.1, "currency": " USD ", "lines": lines, "missing": 1.4 }),
    );
    assert!(same(
        &mk,
        &json!({ "ok": true, "signoff": { "format": "cc-signoff", "version": 1, "by": "Ann", "role": "PM", "at": "2026-12-10T12:34:56.000Z",
            "total": 14.1, "currency": "USD", "lines": 3, "missing": 1, "print": "6f1303d8fc20ef82" } })
    ));
    assert!(same(&make_signoff(&json!({ "by": "", "at": "2026-12-10", "total": 1 })), &json!({ "ok": false, "error": "name" })));
    assert!(same(&make_signoff(&json!({ "by": "A", "at": "bad", "total": 1 })), &json!({ "ok": false, "error": "when" })));
    assert!(same(
        &make_signoff(&json!({ "by": "A", "at": "2026-12-10T00:00:00Z", "total": "1" })),
        &json!({ "ok": false, "error": "total" })
    ));
    let so = mk.get("signoff").cloned().unwrap_or(Value::Null);
    let mut raw = so.clone();
    if let Some(o) = raw.as_object_mut() {
        o.insert("lines".into(), json!(3));
    }
    assert!(same(&clean_signoff(&raw), &so));
    assert!(clean_signoff(&json!({})).is_null());
    let mut bad_print = so.clone();
    if let Some(o) = bad_print.as_object_mut() {
        o.insert("print".into(), json!("zz"));
    }
    assert!(clean_signoff(&bad_print).is_null());
    let mut bad_format = so.clone();
    if let Some(o) = bad_format.as_object_mut() {
        o.insert("format".into(), json!("x"));
    }
    assert!(clean_signoff(&bad_format).is_null());
    let mut bad_by = so.clone();
    if let Some(o) = bad_by.as_object_mut() {
        o.insert("by".into(), json!(""));
    }
    assert!(clean_signoff(&bad_by).is_null());
    assert!(holds(Some(&so), &lines, 14.1));
    assert!(!holds(Some(&so), &lines, 14.2));
    assert!(!holds(None, &lines, 14.1));
    let mut changed = lines.clone();
    if let Some(o) = changed[0].as_object_mut() {
        o.insert("qty".into(), json!(9));
    }
    assert!(!holds(Some(&so), &changed, 14.1));
}
