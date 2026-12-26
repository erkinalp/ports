use cc_part::cam as C;
use cc_part::cam_fixtures as FX;
use cc_part::cam_fmt as FMT;
use cc_part::cam_kin as KIN;
use cc_part::cam_lead as LEAD;
use cc_part::cam_machines as MACH;
use cc_part::cam_machlib as ML;
use cc_part::cam_materials as MT;
use cc_part::cam_pattern as PAT;
use cc_part::cam_postdef as P;
use cc_part::cam_tabs as TABS;
use cc_part::jv;
use serde_json::{Value, json};

fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}
fn check(bad: &mut Vec<String>, name: &str, v: &Value, want: &str) {
    let got = fnv(&jv::stringify(v));
    if got != want {
        bad.push(format!("{name}: {got} != {want}"));
    }
}
fn s(x: &str) -> Value {
    Value::String(x.to_string())
}
fn n(x: f64) -> Value {
    jv::num(x)
}
fn obj(pairs: Vec<(&str, Value)>) -> Value {
    jv::obj(pairs)
}
fn try_val(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => obj(vec![("error", s(&e))]),
    }
}
fn try_post(r: Result<Value, P::PostError>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => obj(vec![("error", s(&e.message)), ("line", n(e.line as f64))]),
    }
}
fn mat(m: [[f64; 3]; 3]) -> Value {
    Value::Array(m.iter().map(|r| jv::nums(r)).collect())
}
fn vec3(v: [f64; 3]) -> Value {
    jv::nums(&v)
}
fn opt_str<'a>(v: Option<&'a str>) -> Value {
    match v {
        Some(x) => s(x),
        None => Value::Null,
    }
}
fn try_opt<T>(r: Option<T>, f: impl FnOnce(T) -> Value) -> Value {
    match r {
        Some(v) => f(v),
        None => Value::Null,
    }
}

#[test]
fn consts_fresh_newop_manual() {
    let mut bad = Vec::new();

    // ---------------------------------------------------------------- consts
    let mut axes = vec![];
    for key in C::AXIS_KEYS {
        let (x, y, z) = C::axis_frame(key).unwrap_or(([0.0; 3], [0.0; 3], [0.0; 3]));
        axes.push((
            key,
            obj(vec![("x", jv::nums(&x)), ("y", jv::nums(&y)), ("z", jv::nums(&z)), ("label", s(&C::axis_label(key).unwrap_or_default()))]),
        ));
    }
    let mut can_tilt = vec![];
    let mut op_params = vec![];
    let mut default_params = vec![];
    for ty in C::OP_TYPE_KEYS {
        can_tilt.push((ty, Value::Bool(C::can_tilt(ty))));
    }
    // OP_PARAMS lists `manual` first (the type table and the groups list it last)
    let mut params_keys: Vec<&str> = vec!["manual"];
    params_keys.extend(C::OP_TYPE_KEYS.iter().copied().filter(|t| *t != "manual"));
    for ty in params_keys {
        op_params.push((ty, C::op_params_json(ty).unwrap_or(Value::Null)));
        default_params.push((ty, C::default_params(ty)));
    }
    let mut origin_labels = vec![];
    for (k, _) in cc_part::cam_origins::ORIGINS {
        origin_labels.push((k, s(&C::origin_label(k))));
    }
    let consts = obj(vec![
        ("axes", obj(axes)),
        ("posts", C::posts_json()),
        ("opTypes", C::op_types_json()),
        ("opGroups", C::op_groups_json()),
        ("canTilt", obj(can_tilt)),
        ("opParams", obj(op_params)),
        ("holeOrders", jv::strs(&C::HOLE_ORDERS)),
        ("outlineSides", jv::strs(&C::OUTLINE_SIDES)),
        ("origins", C::origins_json()),
        ("originLabels", obj(origin_labels)),
        ("defaultParams", obj(default_params)),
        ("studyVersion", n(C::STUDY_VERSION)),
        ("postLimits", obj(vec![("count", n(C::POST_MAX_COUNT as f64)), ("text", n(C::POST_MAX_TEXT as f64))])),
        ("manualLimits", obj(vec![("lines", n(C::MANUAL_MAX_LINES as f64)), ("chars", n(C::MANUAL_MAX_CHARS as f64))])),
    ]);
    check(&mut bad, "consts", &consts, "bc54cd5a25b2b8e8");

    // ---------------------------------------------------------------- fresh
    let fresh = obj(vec![("setup", C::new_setup()), ("study", C::new_study())]);
    check(&mut bad, "fresh", &fresh, "312a6e20fa6bee03");

    // ---------------------------------------------------------------- newOp
    let op_cases: Vec<(&str, Value)> = vec![
        ("face", json!({"id": "a1"})),
        (
            "pocket",
            json!({"id": "a2", "params": {"stepdown": 3, "reliefs": "tbone"}, "geo": {"faces": [{"name": "f1.side", "at": [1, 2, 3]}], "edges": []}}),
        ),
        ("manual", json!({"id": "a3", "name": "my step", "lines": "G0 X1\nM3 S1000\n"})),
        ("manual", json!({"id": "a4", "lines": ["", "  G1 X2  ", null], "side": "b"})),
        ("five", json!({"id": "a5", "orient": {"tilt": 30, "turn": 45}, "params": {"lean": 20}})),
        ("contour", json!({"id": "a6", "tool": "t1", "restOf": "o1", "side": "b", "params": {"tabs": 3}})),
        ("face", json!({"id": "a7", "name": "", "tool": ""})),
        ("drill", json!({"id": "a8", "params": {"order": "x"}})),
        ("probe", json!({"id": "a9", "geo": {"faces": [], "edges": [], "extra": true}, "params": null})),
    ];
    let op_empty = json!({});
    let cases: Vec<Value> = op_cases.iter().map(|(t, p)| Value::Array(vec![s(t), try_val(C::new_op(t, Some(p)))])).collect();
    let auto = C::new_op("face", Some(&json!({"id": ""}))).unwrap_or(Value::Null);
    let auto_id = auto.get("id").and_then(Value::as_str).unwrap_or("");
    let auto_ok = auto_id.starts_with('o') && auto_id.len() > 1 && auto_id[1..].chars().all(|c| c.is_ascii_digit());
    let mut auto_norm = auto.clone();
    jv::set(&mut auto_norm, "id", s("AUTO"));
    let new_op = obj(vec![
        ("cases", Value::Array(cases)),
        ("auto", Value::Array(vec![Value::Bool(auto_ok), auto_norm])),
        ("bad", try_val(C::new_op("nope", Some(&op_empty)))),
    ]);
    check(&mut bad, "newOp", &new_op, "77089d1d4239c5c8");

    // ---------------------------------------------------------------- manual
    let mut padded = String::new();
    for c in "x".repeat(130).chars() {
        padded.push(c);
    }
    let mut line_inputs: Vec<Value> = vec![
        s("G0 X1\n\nG1 Y2\n\n"),
        s("a\tb\r\nc\rd\u{0001}e"),
        Value::Array((0..50).map(|i| s(&format!("L{i}"))).collect()),
        Value::Array(vec![s(&padded), s(&"  x".repeat(30)), s(&"ab".repeat(70))]),
        s("  trail  \n\t\n"),
        Value::Null,
        json!(123),
        json!(["x", null, 5]),
        s("\u{2028}hi\u{2029}there"),
        s(&"x".repeat(130)),
    ];
    let lines_res: Vec<Value> = line_inputs.iter().map(|x| C::clean_manual_lines(Some(x))).collect();
    let moves = [
        "G0 X1",
        "G01 X1",
        "G1",
        "G10 X1",
        "G4 P1",
        "M3",
        "M30",
        "M03",
        "S12000",
        "T1",
        "T +5",
        "X1",
        "(G0 X1)",
        "; M3",
        "TOOL CALL 1",
        "TOOL CALLX",
        "L X1",
        "CC IX2",
        "C IY3",
        "LBL 1",
        "G0.5",
        "MG1",
        "GARBAGE",
        "G 0",
        "M 3",
        "T1M3",
        "S-5",
        "L  X",
    ];
    let not_read: Vec<Value> = moves.iter().map(|m| Value::Array(vec![s(m), Value::Bool(C::manual_not_read(&[s(m)]))])).collect();
    let combo = Value::Array(vec![
        Value::Bool(C::manual_not_read(&[])),
        Value::Bool(C::manual_not_read(&[s("G1 X1"), s("ok")])),
        Value::Bool(C::manual_not_read(&[s("ok"), s("ok")])),
    ]);
    let manual = obj(vec![("lines", Value::Array(lines_res)), ("notRead", Value::Array(not_read)), ("combo", combo)]);
    check(&mut bad, "manual", &manual, "8652f132bf01623f");

    if !bad.is_empty() {
        panic!("mismatches: {}", bad.join("; "));
    }
    let _ = line_inputs.pop();
}

#[test]
fn setup_params_study() {
    let mut bad = Vec::new();

    // ---------------------------------------------------------------- readSetup
    let defaults = C::read_setup(Some(&json!({"axis": "+y", "origin": "stock-top-min"})));
    let full = C::read_setup(Some(&json!({
        "axis": "-x", "origin": "model-origin",
        "stock": {"kind": "cylinder", "mode": "fixed", "side": 5, "top": 2, "bottom": 1, "size": [10, 20, 30], "r": 40, "margin": 3, "thickness": 2},
        "material": "steel",
        "machine": {"post": "fanuc", "preset": "mill3-iso", "maxRpm": 12000, "rapid": 8000, "toolChange": 10, "kin": "a", "rotaryIn": "head", "tcp": true, "pivot": [1, 2, 3], "tiltMax": 90},
        "program": 42, "coolant": "mist", "note": " hello \n\u{0001} world ", "holdPost": false,
        "sides": {"about": "x", "split": 3, "overlap": 1, "pins": [[1, 2], [3, 4]], "pinDia": 5, "pinDepth": 8, "pinTool": "dr1"},
        "pattern": {"kind": "grid", "nx": 2, "ny": 2, "dx": 10, "dy": 20},
        "fixtures": [{"id": "fx1", "name": " V ", "kind": "vise", "x": 1, "y": 2, "z": 3, "turn": 0, "jawW": 120, "jawH": 40, "jawT": 20, "opening": 60, "base": 50}],
        "materialOwn": {"name": "My Al", "base": "aluminum", "vc": 210, "fzk": 0.006, "fzMin": 0.01, "fzMax": 0.08, "drillVc": 0.5, "frk": 0.025, "note": "n"}
    })));
    let machine_def = C::read_setup(Some(
        &json!({"axis": "+z", "origin": "stock-bottom-centre", "machine": {"post": "custom:my", "def": {"name": "M", "kind": "router", "travel": [1, 2, 3], "post": "grbl"}, "at": [1, null, 3]}}),
    ));
    let null_parts = C::read_setup(Some(
        &json!({"axis": "+y", "origin": "model-top-centre", "stock": null, "machine": null, "note": "   ", "holdPost": true, "material": "nope"}),
    ));
    let custom_no_def =
        C::read_setup(Some(&json!({"axis": "+y", "origin": "model-origin", "machine": {"post": "custom:x"}, "at": [1, 2, 3]})));
    let setup_errs_in: Vec<(&str, Value)> = vec![
        ("notObj", Value::Null),
        ("array", json!([])),
        ("axis", json!({"axis": "+q", "origin": "model-origin"})),
        ("origin", json!({"axis": "+y", "origin": "x"})),
        ("side", json!({"axis": "+y", "origin": "model-origin", "stock": {"side": -1}})),
        ("sizeLen", json!({"axis": "+y", "origin": "model-origin", "stock": {"size": [1, 2]}})),
        ("sizeVal", json!({"axis": "+y", "origin": "model-origin", "stock": {"size": [1, 2, 0.01]}})),
        ("programFrac", json!({"axis": "+y", "origin": "model-origin", "program": 1.5})),
        ("maxRpm", json!({"axis": "+y", "origin": "model-origin", "machine": {"maxRpm": 50}})),
        ("tiltMax", json!({"axis": "+y", "origin": "model-origin", "machine": {"tiltMax": 200}})),
        ("postMissingCustom", json!({"axis": "+y", "origin": "model-origin", "machine": {"post": "custom:x"}})),
        ("sides", json!({"axis": "+y", "origin": "model-origin", "sides": {"about": "z"}})),
        ("pattern", json!({"axis": "+y", "origin": "model-origin", "pattern": {"kind": "grid", "nx": 0}})),
        ("fixtures", json!({"axis": "+y", "origin": "model-origin", "fixtures": [{}]})),
        ("def", json!({"axis": "+y", "origin": "model-origin", "machine": {"def": {"name": ""}}})),
        ("atBad", json!({"axis": "+y", "origin": "model-origin", "machine": {"def": {"name": "M"}, "at": [1, "x", 3]}})),
    ];
    let setup_errs: Vec<Value> =
        setup_errs_in.iter().map(|(name, j)| Value::Array(vec![s(name), try_val(C::read_setup(Some(j)))])).collect();
    let setup = obj(vec![
        ("defaults", try_val(defaults)),
        ("full", try_val(full)),
        ("machineDef", try_val(machine_def)),
        ("nullParts", try_val(null_parts)),
        ("customNoDef", try_val(custom_no_def)),
        ("errs", Value::Array(setup_errs)),
    ]);
    check(&mut bad, "setup", &setup, "6a55ca21a912fecc");

    // ---------------------------------------------------------------- readParams
    let params_in: Vec<(&str, Value)> = vec![
        ("face", json!({})),
        ("face", json!({"clearance": 5, "stepover": 0.5, "direction": "y", "oneWay": true})),
        ("face", Value::Null),
        ("face", s("x")),
        ("face", json!({"unknownKey": 1})),
        (
            "contour",
            json!({"leadIn": "arc", "leadOut": "square", "leadInLen": 10, "leadOutLen": 2.5, "finish": 5, "finishFeed": 1000, "tabs": 4, "tabAt": [[0, 0.5], [1, 0.25]], "startAt": [[2, 0.1]]}),
        ),
        ("contour", json!({"tabAt": []})),
        ("contour", json!({"tabAt": null})),
        ("contour", json!({"startAt": [[0, 0.1], [0, 0.2]]})),
        ("contour", json!({"leadIn": "bad"})),
        ("contour", json!({"tabs": 1.5})),
        ("contour", json!({"finish": 0, "finishFeed": 0})),
        ("drill", json!({"order": "y", "chamferDia": 2, "dwell": 5, "peckReduce": 10, "diaMin": 1, "diaMax": 3, "peckMin": 0.5})),
        ("drill", json!({"order": "near", "chamferDia": 0})),
        ("drill", json!({"order": ""})),
        ("drill", json!({"dwell": -1})),
        ("drill", json!({"order": null})),
        ("pocket", json!({"stepover": 2})),
        ("pocket", json!({"entry": "bad"})),
        ("pocket", json!({"finish": 1})),
        ("rotary", json!({"axisY": 3, "axisZ": null, "xFrom": -2})),
        ("manual", json!({"a": 1})),
        ("face", json!({"retract": 0, "feedHeight": 0.1})),
    ];
    let params: Vec<Value> = params_in.iter().map(|(t, p)| Value::Array(vec![s(t), try_val(C::read_params(t, Some(p)))])).collect();
    check(&mut bad, "params", &Value::Array(params), "7f05fed70bf88b5e");

    // ---------------------------------------------------------------- readStudy
    let base = C::new_study();
    let mut st = base.clone();
    jv::set(
        &mut st,
        "setup",
        C::read_setup(Some(&json!({"axis": "+x", "origin": "stock-bottom-centre", "material": "brass", "machine": {"post": "grbl"}, "program": 7, "coolant": "off", "note": "hi"}))).unwrap_or(Value::Null),
    );
    jv::set(
        &mut st,
        "ops",
        json!([
            {"id": "o1", "type": "face", "name": "Face 1", "tool": "em6", "geo": {"faces": [{"name": "f1.top", "at": [0, 0, 10]}], "edges": []}, "params": {"stepdown": 3}},
            {"id": "o2", "type": "contour", "tool": null, "geo": {"faces": [], "edges": [{"faces": ["f1.side", "?"], "at": [1, 0, 0]}], "sides": ["outside", ""], "sketch": {"id": "f2", "loops": ["s1", "s2", "s1"], "side": {"s1": "outside"}, "use": {"s2": "detail"}, "depth": 2}}, "params": {"leadIn": "arc", "tabs": 2, "tabAt": [[0, 0.2]]}, "orient": null, "side": "b"},
            {"id": "o3", "type": "pocket", "tool": "em3", "geo": {"faces": [], "edges": [], "sketch": {"id": "sk", "loops": ["a"], "depth": null}}, "restOf": "o1"},
            {"id": "o4", "type": "blend", "tool": "bm6", "geo": {"lines": [{"faces": ["f1.a", "f1.b"], "at": [0, 0, 1], "rev": true}]}, "orient": {"tilt": 20, "turn": 30}},
            {"id": "o5", "type": "manual", "name": "step", "lines": "G0 X0\nM5", "side": "b"},
            {"id": "o6", "type": "probe", "tool": "em6", "orient": {"tilt": 30}, "suppressed": true},
            {"id": "o7", "type": "five", "tool": "em6", "orient": {"tilt": 10, "turn": 1}},
            {"id": "o8", "type": "face", "tool": "em6", "geo": {"faces": [], "edges": [], "lines": [], "sides": ["on"], "sketch": {"id": "x", "loops": []}}, "orient": {"tilt": 0, "turn": 5}}
        ]),
    );
    jv::set(&mut st, "posts", json!([{"id": "mine", "text": "post mine\non start\nraw hello\nend\n"}]));
    let mut custom_ok = base.clone();
    if let Some(m) = custom_ok.get_mut("setup").and_then(|s| s.get_mut("machine")) {
        jv::set(m, "post", s("custom:mine"));
    }
    jv::set(&mut custom_ok, "posts", json!([{"id": "mine", "text": "post mine\non start\nraw hello\nend\n"}]));

    let mk_err = |name: &str, mut s_: Value| -> Value {
        if name == "transforms" {
            // placeholder never used
        }
        Value::Array(vec![s(name), try_val(C::read_study(Some(&s_)))])
    };
    let mut errs: Vec<Value> = Vec::new();
    errs.push(Value::Array(vec![s("nonObject"), try_val(C::read_study(Some(&Value::Null)))]));
    errs.push(Value::Array(vec![s("array"), try_val(C::read_study(Some(&json!([]))))]));
    errs.push(mk_err("versionNewer", {
        let mut x = base.clone();
        jv::set(&mut x, "version", n(2.0));
        x
    }));
    errs.push(mk_err("versionOld", {
        let mut x = base.clone();
        jv::set(&mut x, "version", n(0.0));
        x
    }));
    errs.push(mk_err("versionStr", {
        let mut x = base.clone();
        jv::set(&mut x, "version", s("1"));
        x
    }));
    errs.push(mk_err("toolsBad", {
        let mut x = base.clone();
        jv::set(&mut x, "tools", json!({}));
        x
    }));
    errs.push(mk_err("toolsMany", {
        let mut x = base.clone();
        let t0 = x.get("tools").and_then(|t| t.get(0)).cloned().unwrap_or(Value::Null);
        jv::set(&mut x, "tools", Value::Array(vec![t0; 201]));
        x
    }));
    errs.push(mk_err("opsBad", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!({}));
        x
    }));
    errs.push(mk_err("opsMany", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", Value::Array(vec![json!({"id": "x", "type": "face", "tool": null}); 501]));
        x
    }));
    errs.push(mk_err("toolDup", {
        let mut x = base.clone();
        let t0 = x.get("tools").and_then(|t| t.get(0)).cloned().unwrap_or(Value::Null);
        if let Some(a) = x.get_mut("tools").and_then(Value::as_array_mut) {
            a.push(t0);
        }
        x
    }));
    errs.push(mk_err("toolBad", {
        let mut x = base.clone();
        if let Some(t0) = x.get_mut("tools").and_then(|t| t.get_mut(0)).and_then(|o| o.as_object_mut()) {
            t0.insert("d".into(), n(0.0));
        }
        x
    }));
    errs.push(mk_err("opType", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "nope"}]));
        x
    }));
    errs.push(mk_err("opId", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a b", "type": "face", "tool": null}]));
        x
    }));
    errs.push(mk_err("opIdDup", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "face", "tool": null}, {"id": "a", "type": "face", "tool": null}]));
        x
    }));
    errs.push(mk_err("opToolMissing", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "face"}]));
        x
    }));
    errs.push(mk_err("opToolBad", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "face", "tool": "zz"}]));
        x
    }));
    errs.push(mk_err("opGeo", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "face", "tool": null, "geo": {"faces": {}}}]));
        x
    }));
    errs.push(mk_err("opGeoMany", {
        let mut x = base.clone();
        let faces = Value::Array(vec![json!({"name": "f1.a", "at": [0, 0, 0]}); 501]);
        jv::set(&mut x, "ops", Value::Array(vec![json!({"id": "a", "type": "face", "tool": null, "geo": {"faces": faces}})]));
        x
    }));
    errs.push(mk_err("faceRef", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "face", "tool": null, "geo": {"faces": [{"name": "bad", "at": [0, 0, 0]}]}}]));
        x
    }));
    errs.push(mk_err("faceAt", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "face", "tool": null, "geo": {"faces": [{"name": "f1.a", "at": [0, 0, "x"]}]}}]));
        x
    }));
    errs.push(mk_err("edgeRef", {
        let mut x = base.clone();
        jv::set(
            &mut x,
            "ops",
            json!([{"id": "a", "type": "contour", "tool": null, "geo": {"edges": [{"faces": ["f1.a"], "at": [0, 0, 0]}]}}]),
        );
        x
    }));
    errs.push(mk_err("sketch", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "pocket", "tool": null, "geo": {"sketch": {"id": "", "loops": []}}}]));
        x
    }));
    errs.push(mk_err("sidesMany", {
        let mut x = base.clone();
        let sides = Value::Array(vec![s("on"); 5001]);
        jv::set(&mut x, "ops", Value::Array(vec![json!({"id": "a", "type": "contour", "tool": null, "geo": {"sides": sides}})]));
        x
    }));
    errs.push(mk_err("blendLines", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "blend", "tool": null, "geo": {"lines": "x"}}]));
        x
    }));
    errs.push(mk_err("blendLinesNull", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "blend", "tool": null, "geo": {"lines": null}}]));
        x
    }));
    errs.push(mk_err("orientRange", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "face", "tool": null, "orient": {"tilt": 200, "turn": 0}}]));
        x
    }));
    errs.push(mk_err("orientType", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "face", "tool": null, "orient": 5}]));
        x
    }));
    errs.push(mk_err("manualOk", {
        let mut x = base.clone();
        jv::set(&mut x, "ops", json!([{"id": "a", "type": "manual", "name": "", "lines": ["G0 X1", null, ""]}]));
        x
    }));
    errs.push(mk_err("postsBadType", {
        let mut x = base.clone();
        jv::set(&mut x, "posts", s("x"));
        x
    }));
    errs.push(mk_err("postIdBad", {
        let mut x = base.clone();
        jv::set(&mut x, "posts", json!([{"id": "a b", "text": ""}]));
        x
    }));
    errs.push(mk_err("postTextBad", {
        let mut x = base.clone();
        jv::set(&mut x, "posts", json!([{"id": "a", "text": 123}]));
        x
    }));
    errs.push(mk_err("postParse", {
        let mut x = base.clone();
        jv::set(&mut x, "posts", json!([{"id": "a", "text": "post a\nbadline\n"}]));
        x
    }));
    errs.push(mk_err("postNoId", {
        let mut x = base.clone();
        jv::set(&mut x, "posts", json!([{"id": "a", "text": ""}]));
        x
    }));
    errs.push(mk_err("customMissing", {
        let mut x = base.clone();
        if let Some(m) = x.get_mut("setup").and_then(|s_| s_.get_mut("machine")) {
            jv::set(m, "post", s("custom:zzz"));
        }
        x
    }));
    errs.push(mk_err("setupNull", {
        let mut x = base.clone();
        jv::set(&mut x, "setup", Value::Null);
        x
    }));
    let study = obj(vec![
        ("full", try_val(C::read_study(Some(&st)))),
        ("minimal", try_val(C::read_study(Some(&base)))),
        ("customOk", try_val(C::read_study(Some(&custom_ok)))),
        ("errs", Value::Array(errs)),
    ]);
    check(&mut bad, "study", &study, "adf8f94e922344f2");

    if !bad.is_empty() {
        panic!("mismatches: {}", bad.join("; "));
    }
}

#[test]
fn postdef_leaves() {
    let mut bad = Vec::new();

    // ---------------------------------------------------------------- parsePost
    let post_text = r#"post fanuc
name Fanuc-style control (.nc)
extension NC
line-numbers 10 from 5 bare all
helical-arcs lines
decimal-point yes
canned-cycles no
machine lathe
lathe-x radius
dwell-cycles drill peck
modal motion G0 G1 G2 G3
on start
raw %{name|upper}
comment hello {tool.d}
emit G0 X{x}~ Y{y}~ F100
word Z{z}!
if op.tilt == 0
set modal G1
else
reset G0 G1
end
if moved and not first
do rapid X0 Y0 Z1
else
end
for tool in tools
if yes or no
raw x
end
end
on rapid
emit G1 X{x} Y{y}|dec:2
word Z{z}|sign
emit A{} B{arc.cx|pad:03} C{name|cut:2} D{x??Y}
on end
raw %%
end
"#;
    let variants = [
        "post t\nextension NC\nline-numbers off\n",
        "post t\nline-numbers 20\n",
        "post t\nline-numbers 5 from 100\n",
        "post t\nmodal motion G0 G1\non start\nemit G0~\nend\n",
        "post t\nmodal motion G0 G1\non start\nemit G0~ X1!\nend\n",
    ];
    let post_errs: Vec<(&str, &str)> = vec![
        ("empty", ""),
        ("noId", "name x\n"),
        ("badId", "post a b\n"),
        ("unknownTop", "post t\nfoo\n"),
        ("unclosed", "post t\non start\nraw x\n"),
        ("elseNoIf", "post t\non start\nelse\nend\n"),
        ("endTop", "post t\nend\n"),
        ("unknownEvent", "post t\non nope\nend\n"),
        ("twice", "post t\non start\nend\non start\nend\n"),
        ("badExpr", "post t\non start\nif\nend\n"),
        ("badOperand", "post t\non start\nset x 1 2\nend\n"),
        ("badFilter", "post t\non start\nraw {x|bogus}\nend\n"),
        ("filterArg", "post t\non start\nraw {x|dec:9}\nend\n"),
        ("padArg", "post t\non start\nraw {x|pad:}\nend\n"),
        ("unclosedTpl", "post t\non start\nraw {x\nend\n"),
        ("forceAlone", "post t\non start\nemit X1!\nend\n"),
        ("notGroup", "post t\non start\nemit G0~\nend\n"),
        ("unknownVar", "post t\non start\nraw {tool.zz}\nend\n"),
        ("doErr", "post t\non start\nif yes\ndo feed X1 Y2 Z3\nend\nend\n"),
        ("setErr", "post t\non start\nset\nend\n"),
        ("resetErr", "post t\non start\nreset\nend\n"),
        ("forErr", "post t\non start\nfor x in nope\nend\nend\n"),
        ("dwellErr", "post t\ndwell-cycles bogus\n"),
        ("helicalErr", "post t\nhelical-arcs maybe\n"),
        ("yesNoErr", "post t\ndecimal-point maybe\n"),
        ("extErr", "post t\nextension toolong!\n"),
        ("lineNumErr", "post t\nline-numbers abc\n"),
        ("lineNumZero", "post t\nline-numbers 0\n"),
        ("machineErr", "post t\nmachine nope\n"),
        ("latheXErr", "post t\nlathe-x nope\n"),
        ("setNoSpace", "post t\non start\nsetx 1\nend\n"),
        ("nestedOn", "post t\non start\non end\nend\n"),
    ];
    let postdef = obj(vec![
        ("full", try_post(P::parse_post(post_text))),
        ("min", try_post(P::parse_post("post t\n"))),
        ("variants", Value::Array(variants.iter().map(|x| try_post(P::parse_post(x))).collect())),
        ("errs", Value::Array(post_errs.iter().map(|(name, x)| Value::Array(vec![s(name), try_post(P::parse_post(x))])).collect())),
    ]);
    check(&mut bad, "postdef", &postdef, "aafdca13961a236b");

    // ---------------------------------------------------------------- leaf modules
    let fmt_q: Vec<Value> = [-0.0004, 0.0005, 1.23456, -1.0005, 10.0, -10.0, 0.0]
        .iter()
        .map(|&v| Value::Array(vec![n(FMT::q(v)), s(&FMT::num(v, false)), s(&FMT::num(v, true))]))
        .collect();
    let fmt_safe_in = ["a(b)  c", "  hi  ", "⌀10 ° 90", "éx", "a\t b", "(x)", &"long ".repeat(30), &"x".repeat(130), "a–b—c"];
    let fmt_safe: Vec<Value> = fmt_safe_in.iter().map(|x| s(&FMT::safe_comment(x))).collect();
    let tilted: Vec<Value> = [-0.2, 0.0, 0.2, 1.0]
        .iter()
        .map(|&t| {
            Value::Array(vec![
                Value::Bool(KIN::is_tilted(Some(&json!({"tilt": t, "turn": 15})))),
                Value::Bool(KIN::is_tilted(Some(&Value::Null))),
                Value::Bool(KIN::is_tilted(Some(&json!({})))),
            ])
        })
        .collect();
    let kin = obj(vec![
        ("identity", mat(KIN::IDENTITY)),
        ("tilted", Value::Array(tilted)),
        (
            "mat",
            Value::Array(vec![
                mat(KIN::orient_matrix(None)),
                mat(KIN::orient_matrix(Some(&json!({"tilt": 30, "turn": 45})))),
                mat(KIN::orient_matrix(Some(&json!({"tilt": 0, "turn": 10})))),
            ]),
        ),
        ("vec", Value::Array(vec![vec3(KIN::tool_vector(None)), vec3(KIN::tool_vector(Some(&json!({"tilt": 20, "turn": 30}))))])),
        (
            "fromVec",
            Value::Array(
                [[0.0, 0.0, 1.0], [0.5, 0.5, 0.707_106_781_186_547_6], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 0.0]]
                    .iter()
                    .map(|&v| KIN::orient_from_vector(v))
                    .collect(),
            ),
        ),
        (
            "keys",
            Value::Array(
                [Value::Null, json!({"tilt": 0, "turn": 30}), json!({"tilt": 10.5, "turn": -30}), json!({"tilt": 20, "turn": 370})]
                    .iter()
                    .map(|o| s(&KIN::orient_key(Some(o))))
                    .collect(),
            ),
        ),
        (
            "mul",
            Value::Array(vec![
                vec3(KIN::mul_mv(KIN::orient_matrix(Some(&json!({"tilt": 30, "turn": 45}))), [1.0, 2.0, 3.0])),
                vec3(KIN::mul_tv(KIN::orient_matrix(Some(&json!({"tilt": 30, "turn": 45}))), [1.0, 2.0, 3.0])),
            ]),
        ),
        (
            "helpers",
            Value::Array(vec![
                mat(KIN::mul_mm(KIN::rot_x(0.5), KIN::rot_y(-0.2))),
                mat(KIN::mul_mm(KIN::rot_z(1.0), KIN::transpose(KIN::rot_x(0.3)))),
                mat(KIN::rot_x(-0.1)),
                mat(KIN::rot_y(0.2)),
                mat(KIN::rot_z(0.3)),
            ]),
        ),
    ]);
    let machines = obj(vec![
        (
            "byId",
            Value::Array(vec![
                Value::Array(vec![s("mill-generic"), MACH::machine_by_id(Some(&s("mill-generic"))).unwrap_or(Value::Null)]),
                Value::Array(vec![s("lathe-iso"), MACH::machine_by_id(Some(&s("lathe-iso"))).unwrap_or(Value::Null)]),
                Value::Array(vec![s("nope"), MACH::machine_by_id(Some(&s("nope"))).unwrap_or(Value::Null)]),
                Value::Array(vec![Value::Null, MACH::machine_by_id(Some(&Value::Null)).unwrap_or(Value::Null)]),
            ]),
        ),
        (
            "apply",
            Value::Array({
                let mut a = json!({"post": "grbl", "maxRpm": 5});
                MACH::machine_apply(&mut a, "mill3-iso");
                let mut b = json!({"post": "x"});
                MACH::machine_apply(&mut b, "nope");
                vec![a, b]
            }),
        ),
        ("list", jv::strs(&MACH::machine_list())),
        (
            "postCode",
            Value::Array(
                [("mill3-iso", true), ("lathe-iso", false), ("lathe-iso", true), ("nope", true)]
                    .iter()
                    .map(|(id, l)| opt_str(MACH::machine_post_code(id, *l)))
                    .collect(),
            ),
        ),
    ]);
    let machlib = obj(vec![
        (
            "ok",
            try_val(ML::read_machine_def(Some(
                &json!({"name": " Shop ", "kind": "router", "travel": [500, 300, 100], "rpmMax": 18000, "rapid": 9000, "feedMax": 5000, "toolChange": 0, "pockets": 8, "kin": "bc", "rotaryIn": "head", "rotary": {"a": [-10, 10], "b": [-20, 20]}, "post": "fanuc", "note": " n "}),
            ))),
        ),
        ("defaults", try_val(ML::read_machine_def(Some(&json!({"name": "M"}))))),
        (
            "errs",
            Value::Array(
                [
                    Value::Null,
                    json!([]),
                    json!({}),
                    json!({"name": ""}),
                    json!({"name": "x", "kind": "bad"}),
                    json!({"name": "x", "kin": "q"}),
                    json!({"name": "x", "travel": [1, 2]}),
                    json!({"name": "x", "rotary": {"a": [5, 1]}}),
                    json!({"name": "x", "post": "q"}),
                    json!({"name": "x", "pockets": 1.5}),
                    json!({"name": "x", "travel": [1, "x", 3]}),
                ]
                .iter()
                .map(|x| try_val(ML::read_machine_def(Some(x))))
                .collect(),
            ),
        ),
    ]);
    let cutmat = obj(vec![
        (
            "ok",
            MT::read_material(Some(&json!({"name": " My ", "base": "steel", "vc": 100, "fzk": 0.003, "fzMin": 0.006, "fzMax": 0.08, "drillVc": 0.6, "frk": 0.015, "note": " hi "}))).unwrap_or(Value::Null),
        ),
        (
            "bad",
            Value::Array(
                [
                    Value::Null,
                    json!({}),
                    json!({"name": "", "base": "steel"}),
                    json!({"name": "a", "base": "x", "vc": 100, "fzk": 0.003, "fzMin": 0.006, "fzMax": 0.08, "drillVc": 0.6, "frk": 0.015}),
                    json!({"name": "a", "base": "steel", "vc": 0, "fzk": 0.003, "fzMin": 0.006, "fzMax": 0.08, "drillVc": 0.6, "frk": 0.015}),
                    json!({"name": "a", "base": "steel", "vc": 100, "fzk": 0.003, "fzMin": 0.09, "fzMax": 0.08, "drillVc": 0.6, "frk": 0.015}),
                ]
                .iter()
                .map(|x| MT::read_material(Some(x)).unwrap_or(Value::Null))
                .collect(),
            ),
        ),
    ]);
    let pattern_clean_in = [
        Value::Null,
        json!({}),
        json!({"kind": "list", "list": [[0, 0], [10, 0], [10, 0], [0, 20]], "off": [1, 1, 2, 3, 9, -1]}),
        json!({"kind": "grid", "nx": 2, "ny": 2, "dx": 10, "dy": 5}),
        json!({"kind": "grid", "nx": 0}),
        json!({"kind": "grid", "nx": 2, "dx": 0}),
        json!({"kind": "grid", "nx": 2, "ny": 3, "dx": 10, "dy": 10}),
        json!({"kind": "list", "list": [[1, 2], [3]]}),
        json!({"kind": "grid", "nx": 2, "dx": 10, "off": [0, 1, 2]}),
        json!({"kind": "grid", "nx": 2, "dx": 10, "off": [0]}),
    ];
    let pattern_clean: Vec<Value> = pattern_clean_in.iter().map(|x| try_val(PAT::clean_pattern(Some(x)))).collect();
    let p1 = PAT::clean_pattern(Some(&json!({"kind": "grid", "nx": 2, "ny": 2, "dx": 10, "dy": 5}))).unwrap_or(Value::Null);
    let p2 = PAT::clean_pattern(Some(&json!({"kind": "list", "list": [[1, 2], [1, 2], [3, 4]]}))).unwrap_or(Value::Null);
    let pattern = obj(vec![
        ("clean", Value::Array(pattern_clean)),
        ("places", Value::Array(vec![Value::Array(PAT::places_of(&p1)), Value::Array(PAT::places_of(&p2))])),
    ]);
    let fixtures_mini = |v: Value| -> Value { try_val(FX::read_fixtures(Some(&v)).map(Value::Array)) };
    let fixtures = obj(vec![
        (
            "ok",
            fixtures_mini(json!([
                {"id": "a", "name": " V ", "kind": "vise", "x": 1, "y": 2, "z": 3, "jawW": 120, "jawH": 40, "jawT": 20, "opening": 60, "base": 50},
                {"id": "b", "kind": "clamp", "x": 0, "y": 0, "z": 0, "l": 60, "w": 20, "h": 12, "boltD": 10, "boltH": 20},
                {"id": "c", "kind": "block", "x": 0, "y": 0, "z": 0, "turn": 90}
            ])),
        ),
        (
            "errs",
            Value::Array(vec![
                fixtures_mini(Value::Null),
                fixtures_mini(json!([])),
                fixtures_mini(Value::Array(vec![json!({"id": "a", "kind": "block"}); 25])),
                fixtures_mini(json!([{"id": "a", "kind": "block"}, {"id": "a", "kind": "block"}])),
                fixtures_mini(json!([{"id": "a b", "kind": "block"}])),
                fixtures_mini(json!([{"id": "a", "kind": "nope"}])),
                fixtures_mini(json!([{"id": "a", "kind": "block", "l": 0.1}])),
                fixtures_mini(json!([{"id": "a", "kind": "block", "turn": 400}])),
            ]),
        ),
        ("sizeKey", Value::Array(["jawW", "boltH", "l"].iter().map(|k| s(&FX::size_key(k))).collect())),
    ]);
    let tabs_in = [
        Value::Null,
        json!([]),
        json!([[0, 0.5]]),
        json!([[0, 0.5], [1, 1]]),
        json!([[0, 0.5], [0, 0.6]]),
        json!([[256, 0.5]]),
        json!([[-1, 0.5]]),
        json!([[0, 1.5]]),
        json!([[0, 0.5, 0]]),
        json!(["x"]),
        json!([0, 1]),
    ];
    let tabs: Vec<Value> = tabs_in.iter().map(|x| try_opt(TABS::clean_tab_at(Some(x)), Value::Array)).collect();
    let lead = obj(vec![
        ("kinds", jv::strs(&LEAD::LEAD_KINDS)),
        ("length", n(LEAD::LEAD_LENGTH)),
        (
            "newLead",
            Value::Array(
                [
                    json!({}),
                    json!({"leadIn": "arc"}),
                    json!({"leadOut": "none"}),
                    json!({"startAt": [[0, 0.5]]}),
                    json!({"startAt": []}),
                    json!({"leadIn": ""}),
                ]
                .iter()
                .map(|p| Value::Bool(LEAD::new_lead(p)))
                .collect(),
            ),
        ),
    ]);
    let posts_in = [
        Value::Null,
        json!([]),
        json!([{"id": "a", "text": "post a\non start\nraw hi\nend\n"}]),
        json!([{"id": "a b", "text": ""}]),
        json!([{"id": "a", "text": ""}]),
        json!([{"id": "a", "text": 123}]),
        json!([{"id": "a", "text": 1}]),
        json!([{"id": "a", "text": "post a\nbadline\n"}]),
        json!([{"id": "a", "text": "post a\n"}, {"id": "a", "text": "post a\n"}]),
    ];
    let aux_posts: Vec<Value> = posts_in.iter().map(|x| try_val(C::read_posts(Some(x)))).collect();
    let refusal_mk = |f: &dyn Fn(&mut Value)| -> Value {
        let mut st = C::new_study();
        f(&mut st);
        Value::Array(vec![opt_str(C::pattern_refusal(&st)), C::effective_setup(&st)])
    };
    let refusal = Value::Array(vec![
        refusal_mk(&|_s| {}),
        refusal_mk(&|x| {
            if let Some(a) = x.get_mut("ops").and_then(Value::as_array_mut) {
                a.push(json!({"type": "turnface", "suppressed": false}));
            }
        }),
        refusal_mk(&|x| {
            if let Some(a) = x.get_mut("ops").and_then(Value::as_array_mut) {
                a.push(json!({"type": "turnface", "suppressed": true}));
            }
        }),
        refusal_mk(&|x| {
            if let Some(st_) = x.get_mut("setup").and_then(|y| y.get_mut("stock")) {
                jv::set(st_, "kind", s("cylinder"));
            }
        }),
        refusal_mk(&|x| {
            if let Some(st_) = x.get_mut("setup") {
                jv::set(st_, "sides", json!({"about": "x", "overlap": 0.5}));
            }
        }),
        refusal_mk(&|x| {
            if let Some(m) = x.get_mut("setup").and_then(|y| y.get_mut("machine")) {
                jv::set(m, "kin", s("a"));
            }
        }),
        refusal_mk(&|x| {
            if let Some(a) = x.get_mut("ops").and_then(Value::as_array_mut) {
                a.push(json!({"type": "five", "suppressed": false}));
            }
        }),
        refusal_mk(&|x| {
            if let Some(a) = x.get_mut("ops").and_then(Value::as_array_mut) {
                a.push(json!({"type": "face", "orient": {"tilt": 10, "turn": 0}, "suppressed": false}));
            }
        }),
        refusal_mk(&|x| {
            if let Some(a) = x.get_mut("ops").and_then(Value::as_array_mut) {
                a.push(json!({"type": "face", "orient": {"tilt": 0, "turn": 0}, "suppressed": false}));
            }
        }),
        refusal_mk(&|x| {
            if let Some(st_) = x.get_mut("setup") {
                jv::set(st_, "pattern", json!({"kind": "grid", "nx": 2, "ny": 1, "dx": 10, "dy": 0, "list": [], "order": "op", "off": []}));
            }
        }),
        refusal_mk(&|x| {
            if let Some(st_) = x.get_mut("setup") {
                jv::set(st_, "pattern", json!({"kind": "grid", "nx": 2, "ny": 1, "dx": 10, "dy": 0, "list": [], "order": "op", "off": []}));
                if let Some(stock) = st_.get_mut("stock") {
                    jv::set(stock, "kind", s("cylinder"));
                }
            }
        }),
    ]);
    let aux = obj(vec![
        (
            "sketch",
            try_val(C::read_sketch_geo(Some(
                &json!({"id": "f2", "loops": ["s1", "s2", "s1"], "side": {"s1": "outside", "s2": "bad"}, "use": {"s2": "detail"}, "depth": 2}),
            ))),
        ),
        (
            "sketchBad",
            Value::Array(
                [
                    Value::Null,
                    json!({"id": "bad id", "loops": []}),
                    json!({"id": "a", "loops": ["a"], "depth": 0.0001}),
                    json!({"id": "a", "loops": [1]}),
                ]
                .iter()
                .map(|x| try_val(C::read_sketch_geo(Some(x))))
                .collect(),
            ),
        ),
        ("blend", try_val(C::read_blend_lines(Some(&json!([{"faces": ["f1.a", "?"], "at": [1, 2, 3], "rev": true}]))))),
        ("sides", Value::Array([json!(["outside", "", "bad"]), s("x")].iter().map(|x| try_val(C::read_sides(Some(x)))).collect())),
        (
            "orient",
            Value::Array(
                [
                    Value::Null,
                    json!({"tilt": 0, "turn": 405}),
                    json!({"tilt": 30}),
                    json!({"tilt": 200, "turn": 0}),
                    json!(5),
                    json!([]),
                    json!({"tilt": 0, "turn": 999}),
                    json!({"tilt": 30, "turn": null}),
                ]
                .iter()
                .map(|x| try_val(C::read_orient(Some(x))))
                .collect(),
            ),
        ),
        (
            "twoSides",
            Value::Array(
                [
                    Value::Null,
                    json!({}),
                    json!({"about": "x"}),
                    json!({"about": "y", "split": null, "overlap": 1, "pins": [[1, 2]], "pinDia": 5, "pinDepth": 0, "pinTool": "dr"}),
                    json!({"about": "x", "pins": [[1, 2, 3]]}),
                    json!({"about": "x", "split": 0.001}),
                    json!({"about": "x", "overlap": 60}),
                    json!({"about": "x", "pins": [[1, 2]], "pinTool": "x".repeat(64)}),
                    json!({"about": "x", "pins": null}),
                ]
                .iter()
                .map(|x| try_val(C::read_two_sides(Some(x))))
                .collect(),
            ),
        ),
        ("posts", Value::Array(aux_posts)),
        ("refusal", refusal),
    ]);
    let leaves = obj(vec![
        ("fmt", obj(vec![("q", Value::Array(fmt_q)), ("safe", Value::Array(fmt_safe))])),
        ("kin", kin),
        ("machines", machines),
        ("machlib", machlib),
        ("cutmat", cutmat),
        ("pattern", pattern),
        ("fixtures", fixtures),
        ("tabs", Value::Array(tabs)),
        ("lead", lead),
        ("aux", aux),
    ]);
    check(&mut bad, "leaves", &leaves, "9588fbbbc4fd1eb5");

    if !bad.is_empty() {
        panic!("mismatches: {}", bad.join("; "));
    }
}

#[test]
fn part_studies_reader() {
    use cc_part::i18n::t;
    use cc_part::part;
    let mut bad = Vec::new();
    let study = C::new_study();
    let p = json!({"format": "partcraft", "version": 3, "name": "P", "features": [], "studies": {"manufacture": study}});
    let out = match part::read_part(&p) {
        Ok(v) => v,
        Err(e) => {
            bad.push(format!("readPart error: {e}"));
            Value::Null
        }
    };
    let want = C::read_study(Some(&study)).unwrap_or(Value::Null);
    let got = out.get("studies").and_then(|s| s.get("manufacture")).cloned().unwrap_or(Value::Null);
    if jv::stringify(&got) != jv::stringify(&want) {
        bad.push("studies.manufacture does not match readStudy".to_string());
    }
    // the cleaned study is written back in its place
    let text = part::to_json(&out);
    if !text.contains("\"studies\"") || !text.contains("\"manufacture\"") {
        bad.push("toJSON lost the study".to_string());
    }
    // a key no workspace reads is still refused with the JS words
    let unknown = json!({"format": "partcraft", "version": 3, "name": "P", "features": [], "studies": {"cost": {}}});
    match part::read_part(&unknown) {
        Ok(_) => bad.push("unknown study key accepted".to_string()),
        Err(e) => {
            let w = t("model.part.file.unknown_study", &[("key", cc_part::i18n::F::S("cost".to_string()))]);
            if e != w {
                bad.push(format!("unknown study message {e} != {w}"));
            }
        }
    }
    // a bad study is refused by its reader
    let bad_study = json!({"format": "partcraft", "version": 3, "name": "P", "features": [], "studies": {"manufacture": {"version": 2}}});
    match part::read_part(&bad_study) {
        Ok(_) => bad.push("newer study accepted".to_string()),
        Err(e) => {
            let w = t("mfg.study.newer", &[]);
            if e != w {
                bad.push(format!("newer study message {e} != {w}"));
            }
        }
    }
    // an empty studies object keeps no key
    let empty = json!({"format": "partcraft", "version": 3, "name": "P", "features": [], "studies": {}});
    if let Ok(v) = part::read_part(&empty)
        && v.get("studies").is_some()
    {
        bad.push("empty studies kept".to_string());
    }
    if !bad.is_empty() {
        panic!("mismatches: {}", bad.join("; "));
    }
}
