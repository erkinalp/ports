//! Site progress marks (`progress-marks.js`, 0.8 EG.39) against the JS module's own answers (run under node): the JSON
//! read, the line words (default and translated), the notes down the margin.

use cc_markup::json::stringify;
use cc_markup::progress::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
const TEXT: &str = r#"[{"date":"2026-10-20","label":" drone flight ","pct":42,"remainingCut":1200.4,"remainingFill":0,"overCut":1.6,"dig":3,"stockpile":0.5,"within":0.456},{"date":"2026-10-10","pct":5.5,"remainingFill":800},{"date":"bad"},{"date":"2026-10-01","pct":"x"},{"date":"2026-10-21","pct":120}]"#;

#[test]
fn the_rows_and_the_lines() {
    let r = progress_from_json(TEXT);
    assert!(same(
        &r,
        &json!({ "rows": [
            { "date": "2026-10-21", "label": "", "pct": 100, "remainingCut": 0, "remainingFill": 0, "overCut": 0, "overFill": 0, "stockpile": 0, "dig": 0, "within": 0 },
            { "date": "2026-10-20", "label": "drone flight", "pct": 42, "remainingCut": 1200.4, "remainingFill": 0, "overCut": 1.6, "overFill": 0, "stockpile": 0.5, "dig": 3, "within": 0.456 },
            { "date": "2026-10-10", "label": "", "pct": 5.5, "remainingCut": 0, "remainingFill": 800, "overCut": 0, "overFill": 0, "stockpile": 0, "dig": 0, "within": 0 }
        ], "bad": 2 })
    ));
    let rows = r["rows"].as_array().cloned().unwrap_or_default();
    assert_eq!(progress_line(&rows[0], None), "2026-10-21: 100 % done");
    assert_eq!(
        progress_line(&rows[1], Some(&json!({ "done": "tamam", "cut": "kalan kazı" }))),
        "2026-10-20, drone flight: 42 % tamam; kalan kazı 1,200 m³; 2 m³ over-dug; 3 m³ dug off the plan; 46 % of ground within tolerance"
    );
    assert_eq!(progress_line(&rows[2], None), "2026-10-10: 5.5 % done; left to fill 800 m³");
    assert!(same(&progress_from_json("x"), &json!({ "rows": [], "bad": 1 })));
    let s = progress_from_json(r#"{"state":{"progress":[{"date":"2026-10-05","pct":3,"within":2.5,"label":"a"}]}}"#);
    assert!(same(
        &s,
        &json!({ "rows": [{ "date": "2026-10-05", "label": "a", "pct": 3, "remainingCut": 0, "remainingFill": 0, "overCut": 0, "overFill": 0, "stockpile": 0, "dig": 0, "within": 0 }], "bad": 0 })
    ));
}

#[test]
fn the_notes() {
    let r = progress_from_json(TEXT);
    let rows = r["rows"].as_array().cloned().unwrap_or_default();
    let notes = progress_notes(&rows, Some("s:0"), Some([0.0, 0.0, 612.0, 792.0]), "Ann", None, 26.0);
    assert!(same(
        &Value::Array(notes),
        &json!([
            { "sheet": "s:0", "type": "note", "pts": [[24, 768]], "author": "Ann", "text": "2026-10-21: 100 % done", "subject": "Site progress", "status": "Accepted" },
            { "sheet": "s:0", "type": "note", "pts": [[24, 742]], "author": "Ann", "text": "2026-10-20, drone flight: 42 % done; left to cut 1,200 m³; 2 m³ over-dug; 3 m³ dug off the plan; 46 % of ground within tolerance", "subject": "Site progress", "status": "Open" },
            { "sheet": "s:0", "type": "note", "pts": [[24, 716]], "author": "Ann", "text": "2026-10-10: 5.5 % done; left to fill 800 m³", "subject": "Site progress", "status": "Accepted" }
        ])
    ));
    let one = progress_notes(&rows[..1], Some("s:1"), Some([10.0, 20.0, 300.0, 400.0]), "", Some(&json!({ "subject": "Saha" })), 30.0);
    assert!(same(
        &Value::Array(one),
        &json!([{ "sheet": "s:1", "type": "note", "pts": [[34, 376]], "author": "", "text": "2026-10-21: 100 % done", "subject": "Saha", "status": "Accepted" }])
    ));
}
