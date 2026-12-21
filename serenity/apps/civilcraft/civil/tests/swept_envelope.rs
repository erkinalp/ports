//! swept.js `envelope` / `envelopeGrid` and swept-envelope.js `sweptEnvelope` (C11): the swept area's outline loops —
//! the sparse envelope, the dense grid and the empty results — against the reference JS in Node.

use cc_civil::project::js_stringify;
use cc_civil::swept::{envelope, swept_envelope, vehicles};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

#[test]
fn the_swept_envelope_the_dense_grid_and_the_loops() {
    let vs = vehicles("m");
    let v = vs.as_array().and_then(|a| a.iter().find(|x| x["key"] == json!("su"))).cloned().unwrap_or(Value::Null);
    assert_eq!(v["width"].as_f64(), Some(2.44), "the su vehicle");
    let path = json!([{ "x": 0, "y": 0 }, { "x": 30, "y": 0 }, { "x": 60, "y": 0 }]);
    let sim = cc_civil::swept::simulate(&v, Some(&path), "forward", Some(10.0));
    assert_eq!(sim["frames"].as_array().map(|a| a.len()), Some(7), "seven frames, ten metres apart");
    // ---- envelope (the sparse one): the cell from the narrowest body (2.44 * 0.04 / 2.2), the error half a cell diagonal
    //      plus the simplify tolerance
    let e1 = envelope(&sim, &v, &json!({}));
    same(
        &e1,
        &json!({
            "loops": [
                [{ "x": -7.93, "y": -1.22 }, { "x": 1.2089090909090903, "y": -1.22 }, { "x": 1.2089090909090903, "y": 1.2199999999999998 }, { "x": -7.93, "y": 1.2199999999999998 }],
                [{ "x": 2.0518181818181827, "y": -1.22 }, { "x": 11.235090909090909, "y": -1.22 }, { "x": 11.235090909090909, "y": 1.2199999999999998 }, { "x": 2.0518181818181827, "y": 1.2199999999999998 }],
                [{ "x": 12.078000000000001, "y": -1.22 }, { "x": 21.21690909090909, "y": -1.22 }, { "x": 21.21690909090909, "y": 1.2199999999999998 }, { "x": 12.078000000000001, "y": 1.2199999999999998 }],
                [{ "x": 22.05981818181818, "y": -1.22 }, { "x": 31.198727272727275, "y": -1.22 }, { "x": 31.198727272727275, "y": 1.2199999999999998 }, { "x": 22.05981818181818, "y": 1.2199999999999998 }],
                [{ "x": 32.086, "y": -1.22 }, { "x": 41.224909090909094, "y": -1.22 }, { "x": 41.224909090909094, "y": 1.2199999999999998 }, { "x": 32.086, "y": 1.2199999999999998 }],
                [{ "x": 42.06781818181818, "y": -1.22 }, { "x": 51.20672727272727, "y": -1.22 }, { "x": 51.20672727272727, "y": 1.2199999999999998 }, { "x": 42.06781818181818, "y": 1.2199999999999998 }],
                [{ "x": 52.04963636363637, "y": -1.22 }, { "x": 61.23290909090909, "y": -1.22 }, { "x": 61.23290909090909, "y": 1.2199999999999998 }, { "x": 52.04963636363637, "y": 1.2199999999999998 }]
            ],
            "area": 156.3090618181818, "cell": 0.04436363636363636, "cells": 79420, "error": 0.09791528265627593
        }),
        "envelope (sparse): seven loops, 79420 cells, the cell 0.04436",
    );
    // ---- a given cell 0.5: the rows thicken to 0.5 m, the limits the bounds (y -1.22 … 1.28), loops at the run ends
    let e2 = envelope(&sim, &v, &json!({ "cell": 0.5, "tol": 0.1 }));
    same(
        &e2,
        &json!({
            "loops": [
                [{ "x": -7.93, "y": -1.22 }, { "x": 1.0700000000000003, "y": -1.22 }, { "x": 1.0700000000000003, "y": 1.28 }, { "x": -7.93, "y": 1.28 }],
                [{ "x": 2.0700000000000003, "y": -1.22 }, { "x": 11.07, "y": -1.22 }, { "x": 11.07, "y": 1.28 }, { "x": 2.0700000000000003, "y": 1.28 }],
                [{ "x": 12.07, "y": -1.22 }, { "x": 21.07, "y": -1.22 }, { "x": 21.07, "y": 1.28 }, { "x": 12.07, "y": 1.28 }],
                [{ "x": 22.07, "y": -1.22 }, { "x": 31.07, "y": -1.22 }, { "x": 31.07, "y": 1.28 }, { "x": 22.07, "y": 1.28 }],
                [{ "x": 32.07, "y": -1.22 }, { "x": 41.07, "y": -1.22 }, { "x": 41.07, "y": 1.28 }, { "x": 32.07, "y": 1.28 }],
                [{ "x": 42.07, "y": -1.22 }, { "x": 51.07, "y": -1.22 }, { "x": 51.07, "y": 1.28 }, { "x": 42.07, "y": 1.28 }],
                [{ "x": 52.07, "y": -1.22 }, { "x": 61.07, "y": -1.22 }, { "x": 61.07, "y": 1.28 }, { "x": 52.07, "y": 1.28 }]
            ],
            "area": 157.5, "cell": 0.5, "cells": 630, "error": 1.1035533905932737
        }),
        "envelope with cell 0.5: the loops reach 1.28 above the bounds (the cell's rounding)",
    );
    // ---- the dense grid (grid: true): the 0.6 method — the cell the width / 40 (0.061), the loops at the cell ends
    let e3 = envelope(&sim, &v, &json!({ "grid": true }));
    same(
        &e3,
        &json!({
            "loops": [
                [{ "x": -7.93, "y": -1.22 }, { "x": 1.2200000000000006, "y": -1.22 }, { "x": 1.2200000000000006, "y": 1.22 }, { "x": -7.93, "y": 1.22 }],
                [{ "x": 2.074, "y": -1.22 }, { "x": 11.224, "y": -1.22 }, { "x": 11.224, "y": 1.22 }, { "x": 2.074, "y": 1.22 }],
                [{ "x": 12.078, "y": -1.22 }, { "x": 21.227999999999998, "y": -1.22 }, { "x": 21.227999999999998, "y": 1.22 }, { "x": 12.078, "y": 1.22 }],
                [{ "x": 22.082, "y": -1.22 }, { "x": 31.232, "y": -1.22 }, { "x": 31.232, "y": 1.22 }, { "x": 22.082, "y": 1.22 }],
                [{ "x": 32.086, "y": -1.22 }, { "x": 41.236, "y": -1.22 }, { "x": 41.236, "y": 1.22 }, { "x": 32.086, "y": 1.22 }],
                [{ "x": 42.089999999999996, "y": -1.22 }, { "x": 51.24, "y": -1.22 }, { "x": 51.24, "y": 1.22 }, { "x": 42.089999999999996, "y": 1.22 }],
                [{ "x": 52.094, "y": -1.22 }, { "x": 61.244, "y": -1.22 }, { "x": 61.244, "y": 1.22 }, { "x": 52.094, "y": 1.22 }]
            ],
            "area": 156.282, "cell": 0.061, "cells": 42000
        }),
        "envelopeGrid: the dense grid, seven loops",
    );
    // ---- a coarse grid (cell 2, maxCells 1000): the seven rectangles merge into one loop
    let e4 = envelope(&sim, &v, &json!({ "grid": true, "cell": 2, "maxCells": 1000 }));
    same(
        &e4,
        &json!({
            "loops": [[{ "x": -7.93, "y": -1.2199999999999998 }, { "x": 62.07, "y": -1.2199999999999998 }, { "x": 62.07, "y": 0.7800000000000002 }, { "x": -7.93, "y": 0.7800000000000002 }]],
            "area": 140, "cell": 2, "cells": 35
        }),
        "a two-metre grid: the runs merge into one loop",
    );
    // ---- the empties
    let empty4 = json!({ "loops": [], "area": 0, "cell": 0, "cells": 0 });
    same(&envelope(&json!({ "frames": [] }), &v, &json!({})), &empty4, "no frames: the four-key empty result");
    same(&envelope(&json!({ "frames": [] }), &v, &json!({ "grid": true })), &empty4, "no frames on the dense grid too");
    same(
        &swept_envelope(&json!([]), &json!({})),
        &json!({ "loops": [], "area": 0, "cell": 0, "cells": 0, "error": 0 }),
        "no polygons: the five-key empty (error 0)",
    );
    same(&swept_envelope(&Value::Null, &json!({})), &json!({ "loops": [], "area": 0, "cell": 0, "cells": 0, "error": 0 }), "null polygons");
    // a single square polygon, one metre cell: one loop around the cell rows the square touches
    let sq = json!([[{ "x": 0, "y": 0 }, { "x": 3, "y": 0 }, { "x": 3, "y": 2 }, { "x": 0, "y": 2 }]]);
    let one = swept_envelope(&sq, &json!({ "cell": 1 }));
    let loops = one["loops"].as_array().cloned().unwrap_or_default();
    assert_eq!(loops.len(), 1, "one loop");
    assert!(one["cells"].as_f64().unwrap() >= 4.0, "at least four cells");
    assert_eq!(loops[0].as_array().map(|a| a.len()), Some(4), "thinned to the rectangle's four corners");
}
