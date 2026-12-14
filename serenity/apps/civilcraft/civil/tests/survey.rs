//! cc-civil's `survey.js` against values run under node on the 0.14.0 module (`app/survey.js`), driven through the
//! call-script runner. Fixtures are generated here.

use serde_json::{Value, json};

fn run(calls: Value) -> Vec<Value> {
    let out = cc_civil::script::run(&json!({ "calls": calls }));
    out.as_array().cloned().unwrap_or_default()
}
fn ok(v: &Value) -> &Value {
    assert!(v.get("err").is_none(), "call failed: {v}");
    &v["ok"]
}
fn eq_js(a: &Value, b: &Value, what: &str) {
    let sa = cc_civil::project::js_stringify(a);
    let sb = cc_civil::project::js_stringify(b);
    assert_eq!(sa, sb, "{what}");
}
fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}

#[test]
fn plain_text_and_levels_from_text() {
    let r = run(json!([
        { "op": "survey.plainText", "args": ["\\P104.37"] },
        { "op": "survey.plainText", "args": ["EL 104.37"] },
        { "op": "survey.plainText", "args": ["%%p0.00 m"] },
        { "op": "survey.plainText", "args": ["\\fArial|b0;104.37\\P"] },
        { "op": "survey.plainText", "args": ["12"] },
    ]));
    eq_js(&Value::Array(r.iter().map(|x| ok(x).clone()).collect()), &json!(["104.37", "EL 104.37", "0.00 m", "104.37", "12"]), "plainText");
    let cases = [
        ("104.37", Some(104.37)),
        ("+104,37", Some(104.37)),
        ("EL 104.37", Some(104.37)),
        ("RL=104.37 m", Some(104.37)),
        ("12", None),
        ("EL 12", Some(12.0)),
        ("104", None),
        ("-3.5", Some(-3.5)),
        ("12.3456789", None),
        ("x", None),
    ];
    for (text, want) in cases {
        let r = run(json!([{ "op": "survey.levelFromText", "args": [text] }]));
        let got = ok(&r[0]);
        match want {
            Some(w) => near(got.as_f64().unwrap_or(f64::NAN), w, 1e-12, text),
            None => assert!(got.is_null(), "{text}: expected null, got {got}"),
        }
    }
    // a chosen attribute trusts a whole number; minDecimals 0
    let r = run(json!([{ "op": "survey.levelFromText", "args": ["12", { "minDecimals": 0 }] }]));
    near(ok(&r[0]).as_f64().unwrap_or(f64::NAN), 12.0, 1e-12, "minDecimals 0");
}

fn model() -> Value {
    json!({ "blocks": [{ "name": "*Model_Space", "entities": [
        { "type": "TEXT", "value": "104.37", "insert": { "x": 10, "y": 20 }, "layer": "TOPO", "handle": "A1" },
        { "type": "TEXT", "value": "12", "insert": { "x": 1, "y": 2 }, "layer": "X" },
        { "type": "MTEXT", "value": "EL 105.5\\P", "insert": { "x": 30, "y": 40 }, "layer": "LEVELS", "handle": "A2" },
        { "type": "INSERT", "block": "B", "insert": { "x": 100, "y": 200 }, "attribs": [{ "tag": "ELEV", "value": "101.5" }, { "tag": "ID", "value": "P1" }], "handle": "A3" },
        { "type": "INSERT", "block": "B", "insert": { "x": 110, "y": 210 }, "attribs": [{ "tag": "ELEV", "value": "102" }, { "tag": "ID", "value": "P2" }] },
        { "type": "TEXT", "value": "106.5", "insert": { "x": 5, "y": 6 }, "invisible": true }
    ] }] })
}

#[test]
fn survey_levels_from_text_and_attributes() {
    let r = run(json!([
        { "op": "survey.surveyLevels", "args": [model(), {}] },
        { "op": "survey.surveyLevels", "args": [model(), { "tag": "ID" }] },
        { "op": "survey.surveyLevels", "args": [model(), { "tag": null }] },
    ]));
    eq_js(
        ok(&r[0]),
        &json!({
            "points": [
                { "x": 10, "y": 20, "z": 104.37, "src": "text", "layer": "TOPO", "text": "104.37", "handle": "A1" },
                { "x": 30, "y": 40, "z": 105.5, "src": "text", "layer": "LEVELS", "text": "EL 105.5", "handle": "A2" },
                { "x": 100, "y": 200, "z": 101.5, "src": "attrib", "layer": "0", "text": "101.5", "handle": "A3", "block": "B" },
                { "x": 110, "y": 210, "z": 102, "src": "attrib", "layer": "0", "text": "102", "handle": "", "block": "B" }
            ],
            "layers": [{ "name": "0", "text": 0, "attrib": 2 }, { "name": "LEVELS", "text": 1, "attrib": 0 }, { "name": "TOPO", "text": 1, "attrib": 0 }],
            "tags": [{ "tag": "ELEV", "count": 2, "numeric": 1 }, { "tag": "ID", "count": 2, "numeric": 0 }],
            "tag": "ELEV", "skipped": { "capped": 0 }, "notes": []
        }),
        "surveyLevels default tag",
    );
    eq_js(
        ok(&r[1]),
        &json!({
            "points": [
                { "x": 10, "y": 20, "z": 104.37, "src": "text", "layer": "TOPO", "text": "104.37", "handle": "A1" },
                { "x": 30, "y": 40, "z": 105.5, "src": "text", "layer": "LEVELS", "text": "EL 105.5", "handle": "A2" }
            ],
            "layers": [{ "name": "LEVELS", "text": 1, "attrib": 0 }, { "name": "TOPO", "text": 1, "attrib": 0 }],
            "tags": [{ "tag": "ELEV", "count": 2, "numeric": 1 }, { "tag": "ID", "count": 2, "numeric": 0 }],
            "tag": "ID", "skipped": { "capped": 0 }, "notes": []
        }),
        "surveyLevels tag ID",
    );
    assert_eq!(ok(&r[2])["tag"], Value::Null, "tag null picks none");
    assert_eq!(ok(&r[2])["points"].as_array().map(|a| a.len()), Some(2), "tag null: text points only");
    // scale multiplies x, y and z
    let r = run(json!([{ "op": "survey.surveyLevels", "args": [model(), { "scale": 2, "layers": ["TOPO"] }] }]));
    let p = &ok(&r[0])["points"][0];
    near(p["x"].as_f64().unwrap_or(0.0), 20.0, 1e-12, "x scaled");
    near(p["z"].as_f64().unwrap_or(0.0), 208.74, 1e-12, "z scaled");
}

#[test]
fn check_survey_issues_and_stats() {
    let input = json!({
        "header": { "INSUNITS": 2 },
        "points": [{ "x": 0, "y": 0, "z": 100 }, { "x": 10, "y": 0, "z": 101 }, { "x": 10, "y": 10, "z": null }, { "x": 10, "y": 10, "z": 101 }, { "x": 10, "y": 10, "z": 102 }],
        "layers": [{ "name": "TOPO", "cadLayer": "TOPO", "geom": "ln", "features": [{ "g": { "t": "ln", "c": [[[0, 0, 0], [5, 5, 0]]] } }] }],
        "projectUnit": "ft", "scale": 1, "crs": null
    });
    let r = run(json!([{ "op": "survey.checkSurvey", "args": [input] }]));
    let chk = ok(&r[0]);
    let issues = chk["issues"].as_array().cloned().unwrap_or_default();
    assert_eq!(issues.iter().map(|i| i["code"].as_str().unwrap_or("")).collect::<Vec<_>>(), vec!["crs.none", "contours.flat", "dup.same"]);
    assert_eq!(issues[0]["severity"], json!("note"));
    assert_eq!(issues[1]["severity"], json!("warning"));
    assert_eq!(issues[2]["severity"], json!("warning"));
    eq_js(
        &chk["stats"],
        &json!({
            "points": 5, "withZ": 4, "zMin": 100, "zMax": 102, "extentM": { "w": 3.048006096012192, "h": 3.048006096012192 },
            "farM": 3.048006096012192, "vertices": 7
        }),
        "stats",
    );
    // toProblems on the issues
    let issues_json = issues.clone();
    let r = run(json!([{ "op": "survey.toProblems", "args": [issues_json, { "file": "Survey.DWG" }] }]));
    let probs = ok(&r[0]);
    assert_eq!(probs[0]["id"], json!("survey:crs.none:survey.dwg"));
    assert_eq!(probs[0]["code"], json!("survey.crs.none"));
    assert_eq!(probs[0]["text"], json!("No coordinate system is known for this drawing."));
    assert_eq!(probs[1]["id"], json!("survey:contours.flat:TOPO:survey.dwg"));
    assert_eq!(
        probs[1]["text"],
        json!("Contour layer TOPO: 1 of 1 lines have no height (flat at 0). A ground built from them would be flat.")
    );
    assert_eq!(probs[1]["about"].as_array().map(|a| a.len()), Some(2));
    assert_eq!(probs[2]["text"], json!("2 points sit on top of another point at the same level."));
    // no units in the header, no data
    let r = run(json!([
        { "op": "survey.checkSurvey", "args": [{ "header": { "INSUNITS": 0 }, "points": [], "layers": [], "projectUnit": "m", "scale": 2, "crs": {} }] },
        { "op": "survey.checkSurvey", "args": [{ "header": { "INSUNITS": 6 }, "points": [{ "x": 500000, "y": 4000000, "z": 100 }], "layers": [], "projectUnit": "m", "scale": 1, "crs": { "proj": "x" } }] },
    ]));
    eq_js(
        ok(&r[0]),
        &json!({
            "issues": [{ "code": "units.none", "severity": "warning", "vars": { "unit": "m" } }],
            "stats": { "points": 0, "withZ": 0, "zMin": null, "zMax": null, "extentM": { "w": null, "h": null }, "farM": 0, "vertices": 0 }
        }),
        "no units, no data",
    );
    let far = ok(&r[1]);
    let fi = far["issues"].as_array().cloned().unwrap_or_default();
    assert_eq!(fi.len(), 1);
    assert_eq!(fi[0]["code"], json!("origin.far"));
    assert_eq!(fi[0]["vars"]["km"], json!(4000.0));
    assert_eq!(fi[0]["vars"]["x"], json!(500000.0));
    assert_eq!(fi[0]["vars"]["y"], json!(4000000.0));
    // duplicate at different levels is counted apart
    let r = run(json!([
        { "op": "survey.checkSurvey", "args": [{ "header": { "INSUNITS": 6 }, "points": [{ "x": 0, "y": 0, "z": 10 }, { "x": 0, "y": 0, "z": 11 }], "layers": [], "projectUnit": "m", "scale": 1, "crs": {} }] },
    ]));
    let codes: Vec<String> =
        ok(&r[0])["issues"].as_array().cloned().unwrap_or_default().iter().map(|i| i["code"].as_str().unwrap_or("").to_string()).collect();
    assert!(codes.contains(&"dup.level".to_string()) && !codes.contains(&"dup.same".to_string()), "conflicting levels: {codes:?}");
    // zero levels with 10 points
    let pts: Vec<Value> = (0..10).map(|i| json!({ "x": i, "y": 0, "z": if i == 0 { 0 } else { 100 + i } })).collect();
    let r = run(
        json!([{ "op": "survey.checkSurvey", "args": [{ "header": { "INSUNITS": 6 }, "points": pts, "layers": [], "projectUnit": "m", "scale": 1, "crs": { "proj": "x" } }] }]),
    );
    let zi = ok(&r[0])["issues"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .find(|i| i["code"] == json!("z.zero"))
        .unwrap_or(Value::Null);
    assert_eq!(zi["vars"]["n"], json!(1));
    near(zi["vars"]["median"].as_f64().unwrap_or(0.0), 104.5, 1e-9, "median");
}

#[test]
fn file_key_and_remembered_tag() {
    let r = run(json!([
        { "op": "survey.fileKey", "args": ["Dir\\Survey.DWG"] },
        { "op": "survey.rememberTag", "args": [{}, "A.DWG", "ELEV"] },
    ]));
    assert_eq!(ok(&r[0]), &json!("dir\\survey.dwg"));
    let map = ok(&r[1]).clone();
    let r = run(json!([
        { "op": "survey.recallTag", "args": [map, "A.DWG"] },
        { "op": "survey.rememberTag", "args": [map, "A.DWG", null] },
    ]));
    assert_eq!(ok(&r[0]), &json!("ELEV"));
    let map2 = ok(&r[1]).clone();
    let r = run(json!([{ "op": "survey.recallTag", "args": [map2, "A.DWG"] }]));
    assert!(ok(&r[0]).is_null(), "removed tag");
}
