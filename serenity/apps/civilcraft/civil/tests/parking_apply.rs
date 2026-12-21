//! parking-apply.js (0.10 SU.1815): the lot record cleaners — `cleanOpts` and `cleanParking`.

use cc_civil::parking_apply::{MAX_LOTS, clean_opts, clean_parking};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

#[test]
fn the_lot_opts_and_records_clean() {
    assert_eq!(MAX_LOTS, 50);
    // every valid option is kept (bounded), the orientation wraps, the bad drain is dropped, the unknown key too
    let o1 = clean_opts(
        Some(&json!({
            "angle": 45, "traffic": "two", "stallW": 9.5, "stallL": 18, "aisleW": 24, "islandW": 6, "treeMinW": 8,
            "drainSpacing": 30, "orientation": -30, "region": "uk", "maxRun": 12, "endIslands": false,
            "entrance": { "x": 50, "y": 0, "z": 1 }, "accessible": 3, "setback": 2.5, "fallPct": 1.5,
            "drains": [{ "x": 1, "y": 2 }, { "x": "a", "y": 1 }, { "x": 10000000000.0, "y": 0 }],
            "grade": true, "paving": false, "planting": true, "treeSpecies": "oak", "shrubSpecies": "", "unknown": 1
        })),
        "ft",
    );
    same(
        &o1,
        &json!({
            "angle": 45, "traffic": "two", "stallW": 9.5, "stallL": 18, "aisleW": 24, "islandW": 6, "treeMinW": 8,
            "drainSpacing": 30, "orientation": 150, "region": "uk", "maxRun": 12, "endIslands": false,
            "entrance": { "x": 50, "y": 0 }, "accessible": 3, "setback": 2.5, "fallPct": 1.5,
            "drains": [{ "x": 1, "y": 2 }], "grade": true, "paving": false, "planting": true, "treeSpecies": "oak"
        }),
        "all valid options",
    );
    assert!(o1.get("unknown").is_none());
    assert!(o1.get("shrubSpecies").is_none(), "an empty species name is dropped");
    // out-of-range values fall back: angle / region default, the bad sizes dropped, drainSpacing 1000 kept, orientation 0
    let o2 = clean_opts(
        Some(&json!({
            "angle": 91, "traffic": "three", "stallW": -1, "stallL": 0, "aisleW": 1001, "treeMinW": "3", "drainSpacing": 1000,
            "orientation": 180, "region": "mars", "maxRun": 101, "accessible": 1001, "setback": -0.1, "fallPct": 25,
            "drains": "x", "grade": "yes", "treeSpecies": 5
        })),
        "m",
    );
    same(&o2, &json!({ "drainSpacing": 1000, "orientation": 0, "region": "us" }), "invalid options");
    // a non-object: just the default region
    same(&clean_opts(None, "ft"), &json!({ "region": "us" }), "no options");
    same(&clean_opts(Some(&json!(42)), "ft"), &json!({ "region": "us" }), "a scalar");
    // zero values that are valid: angle 0, maxRun 0, accessible 0, fallPct 20, orientation 210 -> 30
    let o4 = clean_opts(
        Some(
            &json!({ "angle": 0, "orientation": 210, "region": "au", "maxRun": 0, "accessible": 0, "fallPct": 20, "drains": [{ "x": 0, "y": 0 }] }),
        ),
        "m",
    );
    same(
        &o4,
        &json!({ "angle": 0, "orientation": 30, "region": "au", "maxRun": 0, "accessible": 0, "fallPct": 20, "drains": [{ "x": 0, "y": 0 }] }),
        "zero bounds",
    );
    // records: the valid ones kept; a bad id, a short boundary and a non-array dropped
    let rec = json!({
        "id": "pk7", "name": "  North lot\u{0001} ",
        "boundary": [{ "x": 0, "y": 0 }, { "x": 100, "y": 0 }, { "x": 100, "y": 60 }, { "x": 0, "y": 60 }, { "x": "bad", "y": 1 }],
        "opts": { "angle": 90, "region": "uk" },
        "made": { "grading": "l12", "paving": "bad", "beds": ["l3", "x", "l4", 5], "plants": ["l9", "l0"] }
    });
    let p1 = clean_parking(
        Some(&json!([
            rec,
            { "id": "bad", "boundary": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }] },
            { "id": "pk2", "boundary": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }] },
            { "id": "pk3", "name": "", "boundary": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }], "made": { "grading": "x", "beds": "no" } }
        ])),
        "ft",
    );
    same(
        &Value::Array(p1.clone()),
        &json!([
            {
                "id": "pk7", "name": "  North lot  ",
                "boundary": [{ "x": 0, "y": 0 }, { "x": 100, "y": 0 }, { "x": 100, "y": 60 }, { "x": 0, "y": 60 }],
                "opts": { "angle": 90, "region": "uk" },
                "made": { "grading": "l12", "paving": null, "beds": ["l3", "l4"], "plants": ["l9", "l0"] }
            },
            {
                "id": "pk3", "name": "pk3",
                "boundary": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }],
                "opts": { "region": "us" },
                "made": { "grading": null, "paving": null, "beds": [], "plants": [] }
            }
        ]),
        "the parking records",
    );
    assert_eq!(clean_parking(Some(&json!("nope")), "ft").len(), 0);
    assert_eq!(clean_parking(None, "ft").len(), 0);
    // at most 50 records
    let many: Vec<Value> = (1..=60)
        .map(|i| json!({ "id": format!("pk{i}"), "boundary": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }, { "x": 10, "y": 10 }] }))
        .collect();
    let capped = clean_parking(Some(&Value::Array(many)), "m");
    assert_eq!(capped.len(), 50);
    assert_eq!(capped[49]["id"], json!("pk50"));
}
