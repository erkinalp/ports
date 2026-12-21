//! swept.js `sweptItems` (C11): the plan items of a swept path — the outline loops, the outer wheel paths (thinned),
//! the name at the tractor's first frame — against the reference JS in Node.

use cc_civil::project::js_stringify;
use cc_civil::swept::swept_items;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn wheels() -> Value {
    let long: Vec<Value> = (0..700).map(|i| json!({ "x": i, "y": 0.25 })).collect();
    json!([[{ "x": 0, "y": 0 }, { "x": 1, "y": 0.5 }, { "x": 2, "y": 1 }], [{ "x": 0, "y": -3 }, { "x": 2, "y": -2.5 }], long, [{ "x": 9, "y": 9 }]])
}

#[test]
fn the_plan_items_of_a_swept_path() {
    let sim = json!({ "wheels": wheels(), "frames": [{ "units": [{ "x": 10, "y": 20, "th": 0.5 }, { "x": 5, "y": 16, "th": 0.5 }] }] });
    let env = json!({ "loops": [[{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }, { "x": 0, "y": 1 }], [{ "x": 5, "y": 5 }, { "x": 6, "y": 5 }]] });
    let it = swept_items(Some("Sweep A"), Some(&sim), Some(&env), 1.0);
    let arr = it.as_array().cloned().unwrap_or_default();
    assert_eq!(arr.len(), 5, "the loop, three outer wheel paths (the one-point wheel dropped) and the name");
    let kinds: Vec<&str> = arr.iter().map(|x| x["kind"].as_str().unwrap_or("")).collect();
    assert_eq!(kinds, vec!["poly", "poly", "poly", "poly", "text"]);
    assert!(arr.iter().all(|x| x["layer"] == json!("C-ROAD-SWPT")));
    let keys: Vec<String> =
        arr.iter().map(|x| x.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>().join(",")).unwrap_or_default()).collect();
    assert_eq!(
        keys,
        vec![
            "layer,kind,pts,closed",
            "layer,kind,pts,dashed",
            "layer,kind,pts,dashed",
            "layer,kind,pts,dashed",
            "layer,kind,x,y,rot,mm,align,text"
        ]
    );
    same(
        &arr[0],
        &json!({ "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }, { "x": 0, "y": 1 }], "closed": true }),
        "a loop of three points or more is a closed poly",
    );
    let pts_n: Vec<Option<usize>> = arr.iter().map(|x| x["pts"].as_array().map(|a| a.len())).collect();
    assert_eq!(pts_n, vec![Some(4), Some(3), Some(2), Some(351), None], "700 points thinned by 2 to 351");
    same(
        &arr[1],
        &json!({ "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0.5 }, { "x": 2, "y": 1 }], "dashed": true }),
        "the first wheel path (3 points)",
    );
    same(
        &arr[2],
        &json!({ "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": -3 }, { "x": 2, "y": -2.5 }], "dashed": true }),
        "the second wheel path",
    );
    same(&arr[3]["pts"][0], &json!({ "x": 0, "y": 0.25 }), "the thinned path's first point");
    same(&arr[3]["pts"][1], &json!({ "x": 2, "y": 0.25 }), "the thinned path's second point (every 2nd)");
    same(&arr[3]["pts"][350], &json!({ "x": 699, "y": 0.25 }), "the last point kept");
    same(
        &arr[4],
        &json!({ "layer": "C-ROAD-SWPT", "kind": "text", "x": 10, "y": 20, "rot": 0, "mm": 1.8, "align": "left", "text": "Sweep A" }),
        "the name at the tractor's first frame",
    );
    // no name: no text item
    let it2 = swept_items(Some(""), Some(&sim), Some(&env), 1.0);
    assert_eq!(it2.as_array().map(|a| a.len()), Some(4), "without a name: the four polys");
    // two wheel paths: the first pair and the last pair are the same two paths (the JS lists them twice)
    let short = json!({ "wheels": wheels().as_array().unwrap()[..2].to_vec(), "frames": [] });
    same(
        &swept_items(Some("X"), Some(&short), None, 1.0),
        &json!([
            { "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0.5 }, { "x": 2, "y": 1 }], "dashed": true },
            { "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": -3 }, { "x": 2, "y": -2.5 }], "dashed": true },
            { "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0.5 }, { "x": 2, "y": 1 }], "dashed": true },
            { "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": -3 }, { "x": 2, "y": -2.5 }], "dashed": true }
        ]),
        "two wheel paths, no frames: the outer pair twice",
    );
    // one wheel path: it is its own outer path on both sides
    let one = json!({ "wheels": [[{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }]], "frames": [{ "units": [{ "x": 3, "y": 4 }] }] });
    let it7 = swept_items(Some("N"), Some(&one), None, 1.0);
    same(
        &it7,
        &json!([
            { "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }], "dashed": true },
            { "layer": "C-ROAD-SWPT", "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }], "dashed": true },
            { "layer": "C-ROAD-SWPT", "kind": "text", "x": 3, "y": 4, "rot": 0, "mm": 1.8, "align": "left", "text": "N" }
        ]),
        "one wheel path, no loops",
    );
    // nothing to draw
    assert_eq!(swept_items(Some("X"), None, None, 1.0).as_array().map(|a| a.len()), Some(0), "no simulation, no envelope");
    let no_units = json!({ "wheels": wheels().as_array().unwrap()[..2].to_vec(), "frames": [{ "units": [] }] });
    assert_eq!(swept_items(Some("X"), Some(&no_units), None, 1.0).as_array().map(|a| a.len()), Some(4), "a frame without units: no name");
    let text_only = json!({ "wheels": [], "frames": [{ "units": [{ "x": 1, "y": 2 }] }] });
    same(
        &swept_items(Some("X"), Some(&text_only), Some(&json!({ "loops": [] })), 1.0),
        &json!([{ "layer": "C-ROAD-SWPT", "kind": "text", "x": 1, "y": 2, "rot": 0, "mm": 1.8, "align": "left", "text": "X" }]),
        "no wheels and no loops: the name alone",
    );
    assert_eq!(swept_items(None, Some(&short), None, 1.0).as_array().map(|a| a.len()), Some(4), "without a name");
}
