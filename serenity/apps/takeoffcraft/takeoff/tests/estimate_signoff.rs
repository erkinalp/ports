//! `model.js` sign-off and hand-over helpers over `signoff.rs`.

use cc_takeoff::estimate_signoff::*;
use cc_takeoff::model::base_estimate;
use serde_json::{Value, json};

fn state() -> Value {
    json!({
        "name": "Job", "seq": 2, "files": [{"hash": "h", "name": "a.pdf", "pages": 2}],
        "items": [
            {"id": "i1", "name": "Pipe", "type": "fixed", "unit": "LS", "qty": 1, "mat": 100, "lab": 50, "waste": 0},
            {"id": "i2", "name": "Door", "type": "count", "unit": "EA", "given": 2, "mat": 0, "lab": 0, "waste": 0}
        ],
        "marks": [{"id": "m1", "item": "i2", "kind": "count", "sheet": "h:0", "pts": [[10, 10]]}],
        "areas": [], "groups": []
    })
}

#[test]
fn sign_off_and_handover_follow_the_js() {
    let st = state();
    let miss = missing_rates(&base_estimate(&st).to_json());
    assert!(miss.iter().any(|r| r.get("itemId").and_then(Value::as_str) == Some("i2")), "door has no rate");
    let r = sign_off(&st, "Sam", "Estimator", "2026-12-17T10:00:00Z");
    assert_eq!(r.get("ok"), Some(&json!(true)));
    let so = r.get("signoff").cloned().unwrap_or(Value::Null);
    assert_eq!(so.get("lines").and_then(Value::as_u64), Some(2));
    assert_eq!(so.get("missing").and_then(Value::as_u64), Some(1));
    let mut signed = st.clone();
    signed["signoff"] = so.clone();
    assert!(signoff_holds(&signed));
    // a changed rate breaks it
    let mut changed = signed.clone();
    changed["items"][0]["mat"] = json!(200);
    assert!(!signoff_holds(&changed));
    let h = handover_json(&signed, "2026-12-17T11:00:00Z");
    assert_eq!(h.get("ok"), Some(&json!(true)));
    let hjson = h.get("json").cloned().unwrap_or(Value::Null);
    let hand = hjson.get("handover").cloned().unwrap_or(Value::Null);
    assert_eq!(hand.get("format").and_then(Value::as_str), Some("cc-handover"));
    assert_eq!(clean_handover(&hand).is_some(), true);
    assert_eq!(clean_handover(&json!({"format":"x"})), None);
    assert_eq!(sign_off(&signed, "Sam", "", "bad-date").get("ok"), Some(&json!(false)));
    assert_eq!(sign_off(&json!({"items":[]}), "Sam", "", "2026-12-17T10:00:00Z").get("error").and_then(Value::as_str), Some("empty"));
    // review counts: one mark, one page empty (h:1 has no marks)
    let rc = review_counts(&signed);
    assert_eq!(rc.get("marks").and_then(Value::as_u64), Some(1));
    assert_eq!(rc.get("noRate").and_then(Value::as_u64), Some(1));
    assert_eq!(rc.get("pages").and_then(Value::as_u64), Some(2));
    assert_eq!(rc.get("emptyPages").and_then(Value::as_u64), Some(1));
}
