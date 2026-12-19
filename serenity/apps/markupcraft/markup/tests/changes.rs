//! What changed between two revisions (`changes.js`, 0.8 EG.65) against the JS module's own answers (run under node):
//! where/size words, the areas and words of each sheet, the lines and the CSV rows.

use cc_markup::changes::*;
use cc_markup::json::stringify;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}

#[test]
fn where_and_size() {
    assert_eq!(where_on([0.0, 0.0, 612.0, 792.0], 50.0, 700.0), "upper left");
    assert_eq!(where_on([0.0, 0.0, 612.0, 792.0], 300.0, 400.0), "center");
    assert_eq!(where_on([0.0, 0.0, 10.0, 10.0], 5.0, 5.0), "center");
    assert_eq!(where_on([0.0, 0.0, 0.0, 10.0], 5.0, 5.0), "center");
    assert_eq!(size_words(120.0, 100.0, 0.0), "1.7 × 1.4 in on the sheet");
    assert_eq!(size_words(120.0, 100.0, 0.1), "about 12 mm × 10 mm (1.7 × 1.4 in on the sheet)");
    assert_eq!(size_words(1200.0, 1000.0, 0.1), "about 120 mm × 100 mm (16.7 × 13.9 in on the sheet)");
}

#[test]
fn the_described_changes() {
    let pairs = vec![
        json!({ "sheetNo": "A-1", "title": "Plan", "oldKey": "s:0", "newKey": "s:1", "view": [0, 0, 612, 792], "mmPerPt": 0.1,
            "d": { "removed": [[100, 100, 100, 200]], "added": [[100, 100, 100, 260], [300, 300, 350, 300]] },
            "oldText": [{ "str": "OLD label", "x": 50, "y": 700 }, { "str": "keep", "x": 10, "y": 10 }],
            "newText": [{ "str": "keep", "x": 10, "y": 10 }, { "str": "NEW  label", "x": 300, "y": 100 }] }),
        json!({ "sheetNo": "A-2", "state": "added", "title": "New" }),
        json!({ "sheetNo": "A-3", "state": "removed" }),
        json!({ "sheetNo": "A-4", "d": { "removed": [], "added": [] }, "view": [0, 0, 612, 792] }),
    ];
    let markups = vec![
        json!({ "id": "mc-1", "sheet": "s:1", "rect": [90, 90, 120, 210], "task": { "title": "x" } }),
        json!({ "id": "mc-2", "sheet": "s:0", "pts": [[90, 300], [100, 300]], "task": { "title": "x" } }),
        json!({ "id": "mc-3", "sheet": "s:2", "rect": [0, 0, 10, 10] }),
    ];
    let res = describe_changes(&pairs, &markups, 6.0, 18.0, true);
    let lines = [
        "1 of 2 matched sheets changed; 1 new; 1 dropped.",
        "A-2 New: New sheet in this revision.",
        "A-3: This sheet is not in the new revision.",
        "A-1 Plan: 2 areas of drawing changed, 2 words changed.",
        "  1. Lines changed in the lower left, about 0 mm × 16 mm (0 × 2.2 in on the sheet); 1 markup here.",
        "  2. Lines added in the center, about 5 mm × 0 mm (0.7 × 0 in on the sheet).",
        "  Words removed (upper left): OLD label",
        "  Words added (bottom): NEW label",
    ];
    assert!(same(
        &res,
        &json!({ "sheets": [
            { "sheet": "A-2", "title": "New", "status": "added", "areas": [], "text": { "added": [], "removed": [] }, "summary": "New sheet in this revision." },
            { "sheet": "A-3", "title": "", "status": "removed", "areas": [], "text": { "added": [], "removed": [] }, "summary": "This sheet is not in the new revision." },
            { "sheet": "A-1", "title": "Plan", "status": "changed", "areas": [
                { "n": 1, "kind": "modified", "where": "lower left", "box": [100, 100, 100, 260], "size": "about 0 mm × 16 mm (0 × 2.2 in on the sheet)", "removed": 100, "added": 160, "markups": ["mc-1"], "tasks": ["mc-1"], "text": "Lines changed in the lower left, about 0 mm × 16 mm (0 × 2.2 in on the sheet); 1 markup here." },
                { "n": 2, "kind": "added", "where": "center", "box": [300, 300, 350, 300], "size": "about 5 mm × 0 mm (0.7 × 0 in on the sheet)", "removed": 0, "added": 50, "markups": [], "tasks": [], "text": "Lines added in the center, about 5 mm × 0 mm (0.7 × 0 in on the sheet)." }
            ], "moreAreas": 0, "text": { "removed": [{ "str": "OLD label", "where": "upper left" }], "added": [{ "str": "NEW label", "where": "bottom" }], "more": 0 },
              "summary": "2 areas of drawing changed, 2 words changed." },
            { "sheet": "A-4", "title": "", "status": "unchanged", "areas": [], "moreAreas": 0, "text": { "removed": [], "added": [], "more": 0 }, "summary": "No change found." }
        ], "totals": { "sheets": 4, "changed": 1, "added": 1, "removedSheets": 1, "areas": 2, "textAdded": 1, "textRemoved": 1 }, "lines": lines })
    ));
    assert_eq!(changes_text(&res), lines.join("\n"));
    assert!(same(
        &Value::Array(changes_csv_rows(&res)),
        &json!([
            { "sheet": "A-2", "what": "sheet added", "where": "", "size": "", "detail": "New sheet in this revision." },
            { "sheet": "A-3", "what": "sheet removed", "where": "", "size": "", "detail": "This sheet is not in the new revision." },
            { "sheet": "A-1", "what": "drawing modified", "where": "lower left", "size": "about 0 mm × 16 mm (0 × 2.2 in on the sheet)", "detail": "1 markups here" },
            { "sheet": "A-1", "what": "drawing added", "where": "center", "size": "about 5 mm × 0 mm (0.7 × 0 in on the sheet)", "detail": "" },
            { "sheet": "A-1", "what": "words removed", "where": "upper left", "size": "", "detail": "OLD label" },
            { "sheet": "A-1", "what": "words added", "where": "bottom", "size": "", "detail": "NEW label" }
        ])
    ));
}
