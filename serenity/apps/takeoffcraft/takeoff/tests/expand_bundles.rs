//! `expandBundles` (`bundle/plan.js`) against the JS module run under node: the bundle files replaced by what the app
//! takes, the pass-through of plain files, the empty/failed notes and the limit.

use cc_takeoff::bundle_plan::expand_bundles;
use cc_takeoff::jv::stringify;
use serde_json::{Value, json};

const B1: &str = "UEsDBBQAAAAAACRRj12gB820TQEAAE0BAAANAAAAbWFuaWZlc3QuanNvbnsiZm9ybWF0IjogImNhZGNyYWZ0LXByb2plY3QtYnVuZGxlIiwgInZlcnNpb24iOiAxLCAibW9kZWwiOiB7ImZpbGUiOiAibW9kZWwuaWZjIn0sICJ2aWV3cyI6IFt7Im5hbWUiOiAiRWxldiIsICJmaWxlIjogInYucGRmIn0sIHsibmFtZSI6ICJQbGFuIiwgImZpbGUiOiAibWlzc2luZy5kd2cifV0sICJsYXlvdXRzIjogW3sibmFtZSI6ICJBLTEwMSIsICJwZGYiOiAiYS5wZGYiLCAiZHdnIjogImEuZHdnIn0sIHsibmFtZSI6ICJBLTEwMiIsICJwZGYiOiAiYS5wZGYifV0sICJzdGFuZGFyZHMiOiB7ImxheWVycyI6IFt7Im5hbWUiOiAiQS1XQUxMIn1dfSwgIm5vdGVzIjogWyJuMSJdfVBLAwQUAAAAAAAkUY9d9Jf8yQMAAAADAAAACQAAAG1vZGVsLmlmY0lGQ1BLAwQUAAAAAAAkUY9dBplXmAMAAAADAAAABQAAAHYucGRmUERGUEsDBBQAAAAAACRRj10GmVeYAwAAAAMAAAAFAAAAYS5wZGZQREZQSwMEFAAAAAAAJFGPXQAAAAAAAAAAAAAAAAQAAABkaXIvUEsBAhQDFAAAAAAAJFGPXaAHzbRNAQAATQEAAA0AAAAAAAAAAAAAAIABAAAAAG1hbmlmZXN0Lmpzb25QSwECFAMUAAAAAAAkUY9d9Jf8yQMAAAADAAAACQAAAAAAAAAAAAAAgAF4AQAAbW9kZWwuaWZjUEsBAhQDFAAAAAAAJFGPXQaZV5gDAAAAAwAAAAUAAAAAAAAAAAAAAIABogEAAHYucGRmUEsBAhQDFAAAAAAAJFGPXQaZV5gDAAAAAwAAAAUAAAAAAAAAAAAAAIAByAEAAGEucGRmUEsBAhQDFAAAAAAAJFGPXQAAAAAAAAAAAAAAAAQAAAAAAAAAAAAQAP1B7gEAAGRpci9QSwUGAAAAAAUABQAKAQAAEAIAAAAA";

fn list() -> Vec<Value> {
    vec![
        json!({ "name": "tower.ccbundle", "bytes": B1 }),
        json!({ "name": "plain.pdf", "bytes": "cGxhaW4=" }),
        json!({ "name": "other.ccbundle.zip", "bytes": B1 }),
    ]
}
fn names(r: &Value) -> Vec<String> {
    r.get("files")
        .and_then(Value::as_array)
        .map(|l| l.iter().map(|f| f.get("name").and_then(Value::as_str).unwrap_or("").to_string()).collect())
        .unwrap_or_default()
}
fn types(r: &Value) -> Vec<String> {
    r.get("files")
        .and_then(Value::as_array)
        .map(|l| l.iter().map(|f| f.get("type").and_then(Value::as_str).unwrap_or("").to_string()).collect())
        .unwrap_or_default()
}
fn notes(r: &Value, want: &str) -> bool {
    let w: Value = serde_json::from_str(want).unwrap_or(Value::Null);
    stringify(r.get("notes").unwrap_or(&Value::Null)) == stringify(&w)
}
fn prefer() -> Vec<String> {
    vec!["pdf".to_string(), "dwg".to_string()]
}

#[test]
fn the_expanded_bundles() {
    let r1 = expand_bundles(&list(), "markupcraft", &prefer(), 40).unwrap_or(Value::Null);
    assert_eq!(names(&r1), ["A-101.pdf", "Elev.pdf", "plain.pdf", "A-101.pdf", "Elev.pdf"]);
    assert_eq!(types(&r1), ["application/pdf", "application/pdf", "", "application/pdf", "application/pdf"]);
    assert!(
        notes(&r1, r#"[{"code":"bundle","file":"tower.ccbundle","n":2},{"code":"bundle","file":"other.ccbundle.zip","n":2}]"#),
        "markupcraft notes"
    );
    // bimcraft takes the same with the default prefer (only pdf/dwg kinds are picked)
    let r2 = expand_bundles(&list(), "bimcraft", &prefer(), 40).unwrap_or(Value::Null);
    assert_eq!(names(&r2), ["A-101.pdf", "Elev.pdf", "plain.pdf", "A-101.pdf", "Elev.pdf"]);
    assert!(
        notes(&r2, r#"[{"code":"bundle","file":"tower.ccbundle","n":2},{"code":"bundle","file":"other.ccbundle.zip","n":2}]"#),
        "bimcraft notes"
    );
    // an app that takes nothing: the bundle is noted empty and left out
    let r3 = expand_bundles(&list(), "partcraft", &prefer(), 40).unwrap_or(Value::Null);
    assert_eq!(names(&r3), ["plain.pdf"]);
    assert!(notes(&r3, r#"[{"code":"empty","file":"tower.ccbundle"},{"code":"empty","file":"other.ccbundle.zip"}]"#), "partcraft notes");
    // a broken bundle: failed with the code
    let bad = vec![json!({ "name": "bad.ccbundle", "bytes": "eHg=" })];
    let r4 = expand_bundles(&bad, "markupcraft", &prefer(), 40).unwrap_or(Value::Null);
    assert!(names(&r4).is_empty());
    assert!(notes(&r4, r#"[{"code":"failed","file":"bad.ccbundle","why":"notzip"}]"#), "bad notes");
    // the limit caps the files taken from one bundle
    let lim = vec![json!({ "name": "tower.ccbundle", "bytes": B1 })];
    let r5 = expand_bundles(&lim, "bimcraft", &prefer(), 1).unwrap_or(Value::Null);
    assert_eq!(names(&r5), ["A-101.pdf"]);
    assert!(notes(&r5, r#"[{"code":"bundle","file":"tower.ccbundle","n":1}]"#), "limit notes");
}
