use cc_part::cam_holder as ch;
use cc_part::cam_tools::*;
use cc_part::jv;
use serde_json::Value;
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;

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
fn obj(pairs: Vec<(&str, Value)>) -> Value {
    jv::obj(pairs)
}
/// `{ id, ...extra }` as the props of a new tool.
fn props(id: &str, extra: Vec<(&str, Value)>) -> Value {
    let mut p = jv::Obj::new();
    p.insert("id".into(), id.into());
    for (k, v) in extra {
        p.insert(k.into(), v);
    }
    Value::Object(p)
}
fn tool(kind: &str, extra: Vec<(&str, Value)>) -> Value {
    let t = new_tool(kind, Some(&props("s", extra)));
    read_tool(&t).unwrap_or(Value::Null)
}
fn v_tool(kind: &str, extra: Vec<(&str, Value)>) -> Value {
    new_tool(kind, Some(&props("v", extra)))
}
fn res_or_err(r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => v,
        Err(e) => obj(vec![("error", e.into())]),
    }
}
fn err_val(e: String) -> Value {
    obj(vec![("error", e.into())])
}
fn norm_tool(t: &Value) -> Value {
    let mut o = t.clone();
    if o.is_object() {
        jv::set(&mut o, "id", "ID".into());
    }
    o
}
fn norm_merge(m: &Value) -> Value {
    let norm = |k: &str| Value::Array(jv::arr(m.get(k)).iter().map(norm_tool).collect());
    obj(vec![
        ("tools", norm("tools")),
        ("added", norm("added")),
        ("skipped", Value::Array(jv::arr(m.get("skipped")).to_vec())),
        ("renumbered", Value::Array(jv::arr(m.get("renumbered")).to_vec())),
    ])
}
fn sr(r: &Value) -> Value {
    obj(vec![
        ("ok", r.get("ok").cloned().unwrap_or(Value::Null)),
        ("added", Value::Array(jv::arr(r.get("added")).iter().map(norm_tool).collect())),
        ("skipped", Value::Array(jv::arr(r.get("skipped")).to_vec())),
        ("renumbered", Value::Array(jv::arr(r.get("renumbered")).to_vec())),
    ])
}
fn norm_cribs(c: &Value) -> Value {
    let list: Vec<Value> = jv::arr(c.get("list"))
        .iter()
        .map(|e| {
            obj(vec![
                ("name", e.get("name").cloned().unwrap_or(Value::Null)),
                ("tools", Value::Array(jv::arr(e.get("tools")).iter().map(norm_tool).collect())),
            ])
        })
        .collect();
    obj(vec![("list", Value::Array(list)), ("damaged", c.get("damaged").cloned().unwrap_or(Value::Null))])
}
fn no_id(tools: &[Value]) -> Vec<Value> {
    tools
        .iter()
        .map(|t| {
            let mut o = t.clone();
            jv::del(&mut o, "id");
            o
        })
        .collect()
}
fn holder_ok() -> Value {
    json!({"name": "H", "stickout": 30, "shankD": null, "segments": [{"d0": 10, "d1": 10, "h": 20}]})
}

struct MapStore {
    map: RefCell<BTreeMap<String, String>>,
    fail_set: bool,
}
impl MapStore {
    fn new(pairs: Vec<(&str, String)>, fail_set: bool) -> Self {
        let mut map = BTreeMap::new();
        for (k, v) in pairs {
            map.insert(k.to_string(), v);
        }
        MapStore { map: RefCell::new(map), fail_set }
    }
}
impl Storage for MapStore {
    fn get(&self, key: &str) -> Option<String> {
        self.map.borrow().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> bool {
        if self.fail_set {
            return false;
        }
        self.map.borrow_mut().insert(key.to_string(), value.to_string());
        true
    }
}

#[test]
fn cam_tools_tokens_validate_and_read_match_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // consts
    let consts = obj(vec![
        ("KINDS", kinds_json()),
        ("LATHE_FEED", obj(LATHE_FEED.iter().map(|(k, v)| (*k, jv::num(*v))).collect())),
        ("PROBE_FEED", jv::num(PROBE_FEED)),
        ("MATERIALS", materials_json()),
        ("SPEEDS_SOURCE", SPEEDS_SOURCE.into()),
        ("speedsSource", speeds_source().into()),
        ("HSS_FACTOR", jv::num(HSS_FACTOR)),
        (
            "LIBRARY",
            Value::Array(vec![
                LIBRARY_FORMAT.into(),
                jv::num(LIBRARY_VERSION as f64),
                jv::num(LIBRARY_MAX as f64),
                jv::num(LIBRARY_BYTES as f64),
                LIBRARY_KEY.into(),
            ]),
        ),
        ("CRIB", Value::Array(vec![CRIB_KEY.into(), jv::num(CRIB_MAX as f64)])),
        (
            "HOLDER",
            Value::Array(vec![
                jv::num(ch::HOLDER_SEGMENTS as f64),
                obj(vec![
                    ("d", jv::num(ch::HOLDER_LIMITS.0)),
                    ("h", jv::num(ch::HOLDER_LIMITS.1)),
                    ("stickout", jv::num(ch::HOLDER_LIMITS.2)),
                ]),
                ch::HOLDERS_KEY.into(),
                jv::num(ch::HOLDERS_MAX as f64),
                jv::num(ch::HOLDERS_BYTES as f64),
            ]),
        ),
    ]);
    check(&mut bad, "consts", &consts, "16c1c7460d8ed701");

    // newTool
    let mut new_cases: Vec<Value> = ["flat", "ball", "bull", "drill", "chamfer", "face", "turn", "groove", "probe", "unknown"]
        .iter()
        .map(|k| new_tool(k, Some(&json!({"id": "x"}))))
        .collect();
    new_cases.push(new_tool(
        "flat",
        Some(&obj(vec![
            ("id", "p1".into()),
            ("d", jv::num(8.0)),
            ("number", jv::num(3.0)),
            ("name", "Custom".into()),
            ("flutes", jv::num(4.0)),
            ("holder", holder_ok()),
        ])),
    ));
    new_cases.push(new_tool("flat", Some(&json!({"id": "p2", "kind": "ball"}))));
    new_cases.push(new_tool("flat", Some(&json!({"id": "p3"}))));
    new_cases.push(norm_tool(&new_tool("flat", None)));
    check(&mut bad, "new", &Value::Array(new_cases), "5f5cf81325aa4169");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_new_and_describe_match_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // describeTool
    let desc_cases = vec![
        json!({"kind": "flat", "d": 6}),
        json!({"kind": "ball", "d": 6.1234567}),
        json!({"kind": "bull", "d": 8, "cornerR": 1}),
        json!({"kind": "drill", "d": 14, "angle": 118}),
        json!({"kind": "chamfer", "d": 12, "angle": 90}),
        json!({"kind": "face", "d": 50}),
        json!({"kind": "turn", "d": 12.7, "angle": 55, "cornerR": 0.4}),
        json!({"kind": "groove", "d": 3}),
        json!({"kind": "probe", "d": 6}),
        json!({"kind": "x", "d": 2.5}),
        json!({"d": 4}),
    ];
    let desc: Vec<Value> = desc_cases.iter().map(|t| describe_tool(t).into()).collect();
    check(&mut bad, "describe", &Value::Array(desc), "b243d5d3aaa8305e");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_holder_reader_matches_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // readHolder
    let holders = obj(vec![
        ("ok", holder_ok()),
        ("okShank", json!({"name": "", "stickout": 0.1, "shankD": 0.05, "segments": [{"d0": 0.1, "d1": 0, "h": 0.001}]})),
        ("noSegs", json!({"stickout": 10, "segments": []})),
        ("noSegsField", json!({"stickout": 10})),
        ("segNotObj", json!({"stickout": 10, "segments": [null]})),
        ("segArray", json!({"stickout": 10, "segments": [[]]})),
        ("smallD", json!({"stickout": 10, "segments": [{"d0": 0.05, "d1": 0.05, "h": 1}]})),
        ("bigD", json!({"stickout": 10, "segments": [{"d0": 300.1, "d1": 10, "h": 1}]})),
        ("zeroH", json!({"stickout": 10, "segments": [{"d0": 10, "d1": 10, "h": 0}]})),
        ("bigH", json!({"stickout": 10, "segments": [{"d0": 10, "d1": 10, "h": 500.1}]})),
        ("badStick", json!({"stickout": 500.1, "segments": [{"d0": 10, "d1": 10, "h": 1}]})),
        ("zeroStick", json!({"stickout": 0, "segments": [{"d0": 10, "d1": 10, "h": 1}]})),
        ("badShank", json!({"stickout": 10, "shankD": 0.04, "segments": [{"d0": 10, "d1": 10, "h": 1}]})),
        ("manySegs", json!({"stickout": 10, "segments": (0..9).map(|_| json!({"d0": 10, "d1": 10, "h": 1})).collect::<Vec<_>>()})),
        ("notObj", json!(5)),
        ("nullValue", Value::Null),
        ("nameClean", json!({"name": format!("a\u{7}b{}", "x".repeat(100)), "stickout": 10, "segments": [{"d0": 10, "d1": 10, "h": 1}]})),
    ]);
    let mut holder_out = jv::Obj::new();
    if let Some(m) = holders.as_object() {
        for (k, h) in m {
            let v = match ch::read_holder(Some(h)) {
                Ok(v) => v,
                Err(e) => err_val(e),
            };
            holder_out.insert(k.clone(), v);
        }
    }
    check(&mut bad, "holders", &Value::Object(holder_out), "b2ec7a8341e782c9");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_validate_matches_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // validateTool
    let hk = holder_ok();
    let mut val_cases: Vec<Value> =
        ["flat", "ball", "bull", "drill", "chamfer", "face", "turn", "groove", "probe"].iter().map(|k| v_tool(k, vec![])).collect();
    val_cases.extend([
        v_tool("flat", vec![("d", jv::num(0.05))]),
        v_tool("flat", vec![("d", jv::num(250.5))]),
        v_tool("flat", vec![("number", jv::num(0.0))]),
        v_tool("flat", vec![("number", jv::num(1000.0))]),
        v_tool("flat", vec![("number", jv::num(1.5))]),
        v_tool("flat", vec![("flutes", jv::num(0.0))]),
        v_tool("flat", vec![("flutes", jv::num(21.0))]),
        v_tool("flat", vec![("flutes", jv::num(2.5))]),
        v_tool("flat", vec![("fluteLen", jv::num(0.0))]),
        v_tool("flat", vec![("fluteLen", jv::num(501.0))]),
        v_tool("bull", vec![("d", jv::num(8.0)), ("cornerR", jv::num(4.0))]),
        v_tool("bull", vec![("d", jv::num(8.0)), ("cornerR", jv::num(0.0))]),
        v_tool("drill", vec![("angle", jv::num(59.0))]),
        v_tool("drill", vec![("angle", jv::num(181.0))]),
        v_tool("chamfer", vec![("angle", jv::num(19.0))]),
        v_tool("chamfer", vec![("angle", jv::num(151.0))]),
        v_tool("chamfer", vec![("tipD", jv::num(12.0))]),
        v_tool("chamfer", vec![("tipD", jv::num(-1.0))]),
        v_tool("turn", vec![("cornerR", jv::num(0.0))]),
        v_tool("turn", vec![("cornerR", jv::num(6.0))]),
        v_tool("turn", vec![("angle", jv::num(19.0))]),
        v_tool("turn", vec![("angle", jv::num(101.0))]),
        v_tool("turn", vec![("lead", jv::num(44.0))]),
        v_tool("turn", vec![("lead", jv::num(121.0))]),
        v_tool("turn", vec![("lead", jv::num(100.0)), ("angle", jv::num(85.0))]),
        v_tool("groove", vec![("d", jv::num(3.0)), ("cornerR", jv::num(2.0))]),
        v_tool("groove", vec![("d", jv::num(3.0)), ("cornerR", jv::num(0.0))]),
        v_tool("flat", vec![("vc", jv::num(0.0))]),
        v_tool("flat", vec![("vc", jv::num(-1.0))]),
        v_tool("flat", vec![("fz", jv::num(1e6))]),
        v_tool("flat", vec![("rpm", jv::num(2e6))]),
        v_tool("flat", vec![("feed", jv::num(0.0))]),
        v_tool("flat", vec![("holder", hk.clone())]),
        v_tool("flat", vec![("holder", json!({"stickout": 10, "segments": []}))]),
        v_tool("flat", vec![("holder", json!({"stickout": 10, "segments": [{"d0": 0.05, "d1": 0.05, "h": 1}]}))]),
        v_tool("flat", vec![("holder", json!({"stickout": 500.1, "segments": [{"d0": 10, "d1": 10, "h": 1}]}))]),
        v_tool("flat", vec![("holder", Value::Null)]),
        v_tool("flat", vec![("holder", Value::Bool(false))]),
        json!({"kind": "x"}),
        json!({}),
        json!({"kind": "flat", "d": 6, "number": 1, "flutes": 3, "fluteLen": 20}),
    ]);
    let val_out: Vec<Value> = val_cases.iter().map(|t| validate_tool(t).map(Value::String).unwrap_or(Value::Null)).collect();
    check(&mut bad, "validate", &Value::Array(val_out), "9002643808ba0847");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_read_matches_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // readTool
    let read_cases = vec![
        json!({"id": "t1", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "t2", "kind": "flat", "number": 2, "d": 6.1234567, "flutes": 2, "fluteLen": 12.5, "name": "Mine", "material": "hss", "vc": 120, "fz": 0.02, "rpm": 8000, "feed": 500, "lead": 60}),
        json!({"id": "t3", "kind": "ball", "number": 3, "d": 6, "flutes": 2, "fluteLen": 18}),
        json!({"id": "t4", "kind": "bull", "number": 4, "d": 8, "flutes": 4, "fluteLen": 22, "cornerR": 1}),
        json!({"id": "t5", "kind": "drill", "number": 5, "d": 14, "flutes": 2, "fluteLen": 60, "angle": 118}),
        json!({"id": "t6", "kind": "chamfer", "number": 6, "d": 12, "flutes": 4, "fluteLen": 6, "angle": 90, "tipD": 0}),
        json!({"id": "t7", "kind": "face", "number": 7, "d": 50, "flutes": 5, "fluteLen": 6}),
        json!({"id": "t8", "kind": "turn", "number": 8, "d": 12.7, "flutes": 1, "fluteLen": 12, "cornerR": 0.4, "angle": 55, "lead": 93}),
        json!({"id": "t9", "kind": "groove", "number": 9, "d": 3, "flutes": 1, "fluteLen": 15, "cornerR": 0.2}),
        json!({"id": "t10", "kind": "probe", "number": 10, "d": 6, "flutes": 1, "fluteLen": 50}),
        json!({"id": "n1", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "name": format!("a\u{7}b{}", "x".repeat(100))}),
        json!({"id": "n2", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "name": 123}),
        json!({"id": "n3", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "name": ""}),
        json!({"id": "n4", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "name": null}),
        json!({"id": "m1", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "material": "hss"}),
        json!({"id": "m2", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "material": "gold"}),
        json!({"id": "h1", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "holder": holder_ok()}),
        json!({"id": "h2", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "holder": null}),
        json!({"id": "h3", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "holder": {"stickout": 10, "segments": []}}),
        json!({"id": "h4", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "holder": {"name": format!("a\u{7}b{}", "x".repeat(100)), "stickout": 10, "segments": [{"d0": 10, "d1": 10, "h": 1}]}}),
        json!({"id": "o1", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "vc": null, "fz": null, "rpm": null, "feed": null}),
        json!({"id": "x1", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "extra": "ignored"}),
        json!({"id": "e1", "kind": "flat", "number": 0, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "e2", "kind": "flat", "number": 1000, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "e3", "kind": "flat", "number": 2.5, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "e4", "kind": "flat", "number": 1, "d": 0.05, "flutes": 3, "fluteLen": 20}),
        json!({"id": "e5", "kind": "flat", "number": 1, "d": 0.06, "flutes": 3, "fluteLen": 20}),
        json!({"id": "e6", "kind": "flat", "number": 1, "d": 250, "flutes": 3, "fluteLen": 20}),
        json!({"id": "e7", "kind": "flat", "number": 1, "d": 250.1, "flutes": 3, "fluteLen": 20}),
        json!({"id": "e8", "kind": "flat", "number": 1, "d": 6, "flutes": 0, "fluteLen": 20}),
        json!({"id": "e9", "kind": "flat", "number": 1, "d": 6, "flutes": 21, "fluteLen": 20}),
        json!({"id": "e10", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 0}),
        json!({"id": "e11", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 500.1}),
        json!({"id": "e12", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "cornerR": -1}),
        json!({"id": "e13", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "cornerR": 125.1}),
        json!({"id": "e14", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "angle": 180.1}),
        json!({"id": "e15", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "tipD": 250.1}),
        json!({"id": "e16", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "lead": 180.1}),
        json!({"id": "e17", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "vc": 1e-7}),
        json!({"id": "e18", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "vc": 1e6}),
        json!({"id": "e19", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "rpm": 999999}),
        json!({"id": "e20", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "feed": 1.5}),
        json!({"id": "e21", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20, "cornerR": null, "angle": null, "tipD": null, "lead": null}),
        json!({"id": "", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "a b", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "a".repeat(41), "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "ok_id-1", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": 5, "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "k1", "kind": "lathe", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "k2", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({"id": "k3", "kind": "Flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20}),
        json!({}),
        Value::Null,
        json!(5),
        json!("x"),
        json!([]),
    ];
    let read_out: Vec<Value> = read_cases
        .iter()
        .map(|j| match read_tool(j) {
            Ok(v) => v,
            Err(e) => err_val(e),
        })
        .collect();
    check(&mut bad, "read", &Value::Array(read_out), "01eb96c078910220");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_speeds_and_libraries_match_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // speeds
    let flat = tool("flat", vec![]);
    let mut sp_cases: Vec<Value> = vec![speeds(&flat, None, None)];
    for m in ["aluminum", "steel", "stainless", "brass", "plastic", "wood", "unknown"] {
        sp_cases.push(speeds(&flat, Some(&Value::String(m.into())), None));
    }
    sp_cases.push(speeds(&tool("flat", vec![("material", "hss".into())]), Some(&Value::String("steel".into())), None));
    sp_cases.extend([
        speeds(&tool("ball", vec![]), None, None),
        speeds(&tool("bull", vec![]), None, None),
        speeds(&tool("drill", vec![]), Some(&Value::String("steel".into())), None),
        speeds(&tool("chamfer", vec![]), None, None),
        speeds(&tool("face", vec![]), None, None),
        speeds(&tool("probe", vec![]), None, None),
        speeds(&tool("probe", vec![("feed", jv::num(250.0))]), None, None),
        speeds(&tool("flat", vec![("vc", jv::num(150.0))]), None, None),
        speeds(&tool("flat", vec![("fz", jv::num(0.02))]), None, None),
        speeds(&tool("flat", vec![("rpm", jv::num(5000.0))]), None, None),
        speeds(&tool("flat", vec![("feed", jv::num(300.0))]), None, None),
        speeds(
            &tool("flat", vec![("vc", jv::num(150.0)), ("fz", jv::num(0.02)), ("rpm", jv::num(5000.0)), ("feed", jv::num(300.0))]),
            None,
            None,
        ),
        speeds(&flat, None, Some(&json!({"maxRpm": 500}))),
        speeds(&flat, None, Some(&json!({"maxRpm": 200000, "minRpm": 50000}))),
        speeds(&flat, None, Some(&json!({"maxRpm": 0}))),
        speeds(&flat, None, Some(&json!({"minRpm": 1000000}))),
    ]);
    let own_alu =
        json!({"name": "My alu", "base": "aluminum", "vc": 150, "fzk": 0.004, "fzMin": 0.01, "fzMax": 0.09, "drillVc": 0.5, "frk": 0.01});
    sp_cases.extend([
        speeds(&flat, Some(&own_alu), None),
        speeds(&tool("drill", vec![]), Some(&own_alu), None),
        speeds(&tool("probe", vec![]), Some(&own_alu), None),
        speeds(&flat, Some(&json!({"vc": 150, "fzk": 0.004, "fzMin": 0.01, "fzMax": 0.09, "drillVc": 0.5, "frk": 0.01})), None),
        speeds(&tool("turn", vec![]), Some(&Value::String("steel".into())), None),
        speeds(&tool("groove", vec![]), Some(&Value::String("brass".into())), None),
        speeds(&tool("turn", vec![("rpm", jv::num(2000.0))]), None, None),
        speeds(&tool("groove", vec![("material", "hss".into())]), None, None),
        speeds(&tool("turn", vec![]), None, Some(&json!({"maxRpm": 1000}))),
    ]);
    check(&mut bad, "speeds", &Value::Array(sp_cases), "658e7cc2631a63c9");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_lathe_matches_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();
    let own_alu =
        json!({"name": "My alu", "base": "aluminum", "vc": 150, "fzk": 0.004, "fzMin": 0.01, "fzMax": 0.09, "drillVc": 0.5, "frk": 0.01});

    // lathe
    let turn = tool("turn", vec![]);
    let groove = tool("groove", vec![]);
    let lathe_pairs: Vec<(Value, [f64; 3])> = vec![
        (lathe_speeds(&turn, None, None, 50.0), [50.0, 10.0, 0.1]),
        (lathe_speeds(&turn, Some(&Value::String("steel".into())), None, 50.0), [50.0, 10.0, 0.1]),
        (lathe_speeds(&turn, Some(&Value::String("aluminum".into())), Some(&json!({})), 25.0), [50.0, 10.0, 0.1]),
        (lathe_speeds(&turn, Some(&Value::String("aluminum".into())), Some(&json!({})), 12.5), [50.0, 10.0, 0.1]),
        (lathe_speeds(&groove, None, None, 50.0), [50.0, 10.0, 0.1]),
        (
            lathe_speeds(
                &tool("turn", vec![("rpm", jv::num(3000.0))]),
                Some(&Value::String("aluminum".into())),
                Some(&json!({"maxRpm": 2000})),
                50.0,
            ),
            [50.0, 10.0, 0.1],
        ),
        (lathe_speeds(&tool("turn", vec![("vc", jv::num(300.0))]), None, None, 50.0), [50.0, 10.0, 0.1]),
        (lathe_speeds(&tool("groove", vec![("fz", jv::num(0.1))]), None, None, 50.0), [50.0, 10.0, 0.1]),
        (lathe_speeds(&tool("groove", vec![("fz", jv::num(0.1))]), Some(&own_alu), None, 50.0), [50.0, 10.0, 0.1]),
        (lathe_speeds(&turn, Some(&Value::String("aluminum".into())), Some(&json!({"maxRpm": 0})), 50.0), [50.0, 10.0, 0.1]),
        (lathe_speeds(&turn, Some(&Value::String("aluminum".into())), Some(&json!({"maxRpm": 5000})), 100.0), [50.0, 10.0, 0.1]),
    ];
    let lathe_out: Vec<Value> = lathe_pairs
        .iter()
        .map(|(sp, ds)| obj(vec![("sp", sp.clone()), ("rpms", Value::Array(ds.iter().map(|d| jv::num(lathe_rpm(sp, *d))).collect()))]))
        .collect();
    check(&mut bad, "lathe", &Value::Array(lathe_out), "29c3e132a409e7ff");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_profile_and_starter_match_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // profile
    let prof_out: Vec<Value> = ["flat", "ball", "bull", "drill", "chamfer", "face", "turn", "groove", "probe"]
        .iter()
        .map(|kind| {
            let pr = profile(&tool(kind, vec![]));
            let hs: Vec<Value> = [0.0, 0.5, 1.0, 2.0, 2.999, 3.0, 3.001, 4.0, 5.0, 10.0].iter().map(|p| jv::num(pr.h(*p))).collect();
            obj(vec![("R", jv::num(pr.r)), ("h", Value::Array(hs)), ("tip", pr.tip().map(jv::num).unwrap_or(Value::Null))])
        })
        .collect();
    check(&mut bad, "profile", &Value::Array(prof_out), "17cefa14395f0545");

    // starter library
    let lib = starter_library();
    check(&mut bad, "starter", &Value::Array(lib.clone()), "a01f2307809cc145");

    // exportLibrary
    let exports = vec![
        export_library(&lib, ""),
        export_library(&lib, "My Tools"),
        export_library(&lib, &format!("a\u{7}b{}", "x".repeat(100))),
        export_library(&[], "Empty"),
    ];
    check(&mut bad, "export", &Value::Array(exports.iter().map(|s| s.clone().into()).collect()), "09e73839f3a15c56");

    // readLibrary
    let l1 = obj(vec![
        ("format", LIBRARY_FORMAT.into()),
        ("version", jv::num(1.0)),
        ("name", "L".into()),
        ("tools", Value::Array(no_id(&lib[..2]))),
    ]);
    let mut l2_tools = no_id(&lib[..1]);
    l2_tools.push(json!({"kind": "router", "d": 6, "flutes": 2}));
    l2_tools.extend(no_id(&lib[1..2]));
    let l2 =
        obj(vec![("format", LIBRARY_FORMAT.into()), ("version", jv::num(2.0)), ("name", "V2".into()), ("tools", Value::Array(l2_tools))]);
    let bad_tool = json!({"id": "x", "kind": "flat", "number": 1, "d": 6, "flutes": 3, "fluteLen": 20});
    let l3 = obj(vec![
        ("format", LIBRARY_FORMAT.into()),
        ("version", jv::num(1.0)),
        (
            "tools",
            Value::Array(vec![bad_tool.clone(), json!({"id": "x", "kind": "flat", "number": 1, "d": 0, "flutes": 3, "fluteLen": 20})]),
        ),
    ]);
    let lib_cases: Vec<Value> = vec![
        res_or_err(read_library(&l1).map(Value::Array)),
        res_or_err(read_library(&Value::String(jv::stringify(&l1))).map(Value::Array)),
        res_or_err(read_library(&l2).map(Value::Array)),
        res_or_err(
            read_library(&obj(vec![("format", LIBRARY_FORMAT.into()), ("version", jv::num(1.0)), ("tools", json!([]))])).map(Value::Array),
        ),
        res_or_err(read_library(&obj(vec![("format", "x".into()), ("version", jv::num(1.0)), ("tools", json!([]))])).map(Value::Array)),
        res_or_err(read_library(&Value::Null).map(Value::Array)),
        res_or_err(read_library(&Value::String("[]".into())).map(Value::Array)),
        res_or_err(read_library(&obj(vec![("format", LIBRARY_FORMAT.into()), ("tools", json!([]))])).map(Value::Array)),
        res_or_err(
            read_library(&obj(vec![("format", LIBRARY_FORMAT.into()), ("version", jv::num(0.0)), ("tools", json!([]))])).map(Value::Array),
        ),
        res_or_err(
            read_library(&obj(vec![("format", LIBRARY_FORMAT.into()), ("version", jv::num(3.0)), ("tools", json!([]))])).map(Value::Array),
        ),
        res_or_err(
            read_library(&obj(vec![("format", LIBRARY_FORMAT.into()), ("version", jv::num(2.5)), ("tools", json!([]))])).map(Value::Array),
        ),
        res_or_err(
            read_library(&obj(vec![("format", LIBRARY_FORMAT.into()), ("version", "1".into()), ("tools", json!([]))])).map(Value::Array),
        ),
        res_or_err(
            read_library(&obj(vec![("format", LIBRARY_FORMAT.into()), ("version", jv::num(1.0)), ("tools", "x".into())])).map(Value::Array),
        ),
        res_or_err(
            read_library(&obj(vec![
                ("format", LIBRARY_FORMAT.into()),
                ("version", jv::num(1.0)),
                ("tools", Value::Array(vec![bad_tool.clone(); 501])),
            ]))
            .map(Value::Array),
        ),
        res_or_err(read_library(&Value::String(" ".repeat(2_000_001))).map(Value::Array)),
        res_or_err(read_library(&Value::String("{not json".into())).map(Value::Array)),
        res_or_err(read_library(&l3).map(Value::Array)),
    ];
    check(&mut bad, "readlib", &Value::Array(lib_cases), "d1f9beecd2a5a119");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_libraries_match_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();
    let lib = starter_library();

    // sameTool
    let same_cases = vec![
        same_tool(&tool("flat", vec![]), &tool("flat", vec![])),
        same_tool(&tool("flat", vec![]), &tool("flat", vec![("d", jv::num(8.0))])),
        same_tool(&tool("flat", vec![("holder", holder_ok())]), &tool("flat", vec![("holder", holder_ok())])),
        same_tool(
            &tool(
                "flat",
                vec![("holder", json!({"name": "", "stickout": 0.1, "shankD": 0.05, "segments": [{"d0": 0.1, "d1": 0, "h": 0.001}]}))],
            ),
            &tool("flat", vec![("holder", holder_ok())]),
        ),
        same_tool(&tool("flat", vec![("holder", holder_ok())]), &tool("flat", vec![])),
        same_tool(&tool("flat", vec![("material", "hss".into())]), &tool("flat", vec![])),
        same_tool(&tool("flat", vec![("lead", jv::num(60.0))]), &tool("flat", vec![])),
        same_tool(&new_tool("flat", Some(&json!({"id": "a"}))), &new_tool("flat", Some(&json!({"id": "b"})))),
    ];
    check(&mut bad, "same", &Value::Array(same_cases.into_iter().map(Value::Bool).collect()), "9ca065829f9d7234");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_merge_storage_and_cribs_match_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();
    let lib = starter_library();

    // mergeTools
    let m1 = tool("flat", vec![("number", jv::num(1.0)), ("d", jv::num(6.0))]);
    let m2 = tool("flat", vec![("number", jv::num(2.0)), ("d", jv::num(8.0))]);
    let m3 = tool("flat", vec![("number", jv::num(2.0)), ("d", jv::num(10.0))]);
    let m4 = tool("ball", vec![("number", jv::num(1.0)), ("d", jv::num(6.0))]);
    let full999: Vec<Value> = (0..999)
        .map(|i| {
            obj(vec![
                ("id", format!("x{i}").into()),
                ("kind", "flat".into()),
                ("number", jv::num((i + 1) as f64)),
                ("d", jv::num(6.0)),
                ("flutes", jv::num(3.0)),
                ("fluteLen", jv::num(20.0)),
                ("cornerR", jv::num(0.0)),
                ("angle", jv::num(0.0)),
                ("tipD", jv::num(0.0)),
                ("material", "carbide".into()),
                ("vc", Value::Null),
                ("fz", Value::Null),
                ("rpm", Value::Null),
                ("feed", Value::Null),
                ("lead", jv::num(93.0)),
            ])
        })
        .collect();
    let merge_norm = |existing: &[Value], incoming: &[Value]| match merge_tools(existing, incoming) {
        Ok(m) => norm_merge(&m),
        Err(e) => err_val(e),
    };
    let merge_cases = vec![
        merge_norm(&[], &[]),
        merge_norm(&[m1.clone()], &[m1.clone()]),
        merge_norm(&[m1.clone()], &[m2.clone()]),
        merge_norm(&[m1.clone(), m2.clone()], &[m1.clone(), m3.clone(), m4.clone()]),
        merge_norm(&[], &lib[..3]),
        merge_norm(&lib[..2], &lib[1..4]),
        res_or_err(merge_tools(&full999, &[tool("flat", vec![("number", jv::num(1.0)), ("d", jv::num(7.0))])])),
    ];
    check(&mut bad, "merge", &Value::Array(merge_cases), "c35180986c2e6fc2");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_storage_matches_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();
    let lib = starter_library();

    // storage
    let st = MapStore::new(vec![], false);
    let st_fail = MapStore::new(vec![], true);
    let stored = |s: &MapStore| -> Value {
        match s.get(LIBRARY_KEY).and_then(|raw| jv::parse(&raw)) {
            Some(j) => Value::Array(jv::arr(j.get("tools")).iter().map(norm_tool).collect()),
            None => Value::Null,
        }
    };
    let save_res = |r: Result<Value, String>| match r {
        Ok(v) => sr(&v),
        Err(e) => err_val(e),
    };
    let save1_val = save_to_library(&lib[..2], Some(&st)).unwrap_or(Value::Null);
    let stored1 = stored(&st);
    let save1 = sr(&save1_val);
    let save2 = save_res(save_to_library(&lib[..2], Some(&st)));
    let save3 = save_res(save_to_library(&[tool("flat", vec![("number", jv::num(2.0)), ("d", jv::num(9.0))])], Some(&st)));
    let removed_val = Value::Array(vec![
        Value::Bool(remove_from_library(0.0, Some(&st))),
        Value::Array(saved_library(Some(&st)).iter().map(norm_tool).collect()),
        Value::Bool(remove_from_library(99.0, Some(&st))),
        Value::Bool(remove_from_library(-1.0, Some(&st))),
        Value::Bool(remove_from_library(0.0, None)),
    ]);
    let full999: Vec<Value> = (0..999)
        .map(|i| {
            obj(vec![
                ("id", format!("x{i}").into()),
                ("kind", "flat".into()),
                ("number", jv::num((i + 1) as f64)),
                ("d", jv::num(6.0)),
                ("flutes", jv::num(3.0)),
                ("fluteLen", jv::num(20.0)),
                ("cornerR", jv::num(0.0)),
                ("angle", jv::num(0.0)),
                ("tipD", jv::num(0.0)),
                ("material", "carbide".into()),
                ("vc", Value::Null),
                ("fz", Value::Null),
                ("rpm", Value::Null),
                ("feed", Value::Null),
                ("lead", jv::num(93.0)),
            ])
        })
        .collect();
    let st500 = MapStore::new(vec![(LIBRARY_KEY, export_library(&full999[..500], ""))], false);
    let numbers = save_res(save_to_library(&[tool("flat", vec![("number", jv::num(1.0)), ("d", jv::num(7.0))])], Some(&st500)));
    let store_out = obj(vec![
        ("empty", Value::Array(saved_library(Some(&MapStore::new(vec![], false))))),
        ("noStorage", save_res(save_to_library(&lib[..1], None))),
        ("failSet", save_res(save_to_library(&lib[..1], Some(&st_fail)))),
        ("save1", save1),
        ("stored1", stored1),
        ("save2", save2),
        ("save3", save3),
        ("removed", removed_val),
        ("failRemove", Value::Bool(remove_from_library(0.0, Some(&st_fail)))),
        ("numbers", numbers),
    ]);
    check(&mut bad, "store", &store_out, "92291f5b86cd3747");

    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn cam_tools_cribs_match_the_js_under_node() {
    // the hashes of `node tests/asm_cam_tools_oracle.mjs <partcraft-0.16.0>/app`
    let mut bad: Vec<String> = Vec::new();

    // cribs
    let c1 = tool("flat", vec![("number", jv::num(1.0)), ("d", jv::num(6.0))]);
    let c2 = tool("ball", vec![("number", jv::num(2.0)), ("d", jv::num(8.0))]);
    let c3 = tool("ball", vec![("number", jv::num(3.0)), ("d", jv::num(10.0))]);
    let cst = MapStore::new(vec![], false);
    let cst_fail = MapStore::new(vec![], true);
    let mut cribs = jv::Obj::new();
    cribs.insert("empty".into(), norm_cribs(&saved_cribs(Some(&cst))));
    cribs.insert("noStorage".into(), norm_cribs(&saved_cribs(None)));
    cribs.insert("name".into(), save_crib("  ", &[c1.clone()], Some(&cst), false));
    cribs.insert("emptyTools".into(), save_crib("A", &[], Some(&cst), false));
    cribs.insert("many".into(), save_crib("A", &vec![c1.clone(); 501], Some(&cst), false));
    cribs.insert("badTools".into(), save_crib("A", &[json!({"kind": "flat"})], Some(&cst), false));
    cribs.insert("save1".into(), save_crib("  A   crib ", &[c1.clone()], Some(&cst), false));
    cribs.insert("save2".into(), save_crib("Two", &[c2.clone()], Some(&cst), false));
    cribs.insert("exists".into(), save_crib("A crib", &[c3.clone()], Some(&cst), false));
    cribs.insert("replace".into(), save_crib("a  CRIB", &[c3.clone()], Some(&cst), true));
    cribs.insert("renameName".into(), rename_crib("A crib", "  ", Some(&cst)));
    cribs.insert("renameGone".into(), rename_crib("Nope", "X", Some(&cst)));
    cribs.insert("renameExists".into(), rename_crib("A crib", "Two", Some(&cst)));
    cribs.insert("rename".into(), rename_crib("A crib", "Renamed", Some(&cst)));
    cribs.insert("renameFail".into(), rename_crib("Renamed", "Other", Some(&cst_fail)));
    cribs.insert("list".into(), norm_cribs(&saved_cribs(Some(&cst))));
    cribs.insert(
        "del".into(),
        Value::Array(vec![Value::Bool(delete_crib("Renamed", Some(&cst))), Value::Bool(delete_crib("Renamed", Some(&cst)))]),
    );
    cribs.insert("saveFail".into(), save_crib("Fail", &[c1.clone()], Some(&cst_fail), false));
    let c1_no_id = no_id(&[c1.clone()]).into_iter().next().unwrap_or(Value::Null);
    let full_cribs: Vec<Value> =
        (0..50).map(|i| obj(vec![("name", format!("C{i}").into()), ("tools", Value::Array(vec![c1_no_id.clone()]))])).collect();
    let cst_full = MapStore::new(
        vec![(CRIB_KEY, jv::stringify(&obj(vec![("version", jv::num(1.0)), ("cribs", Value::Array(full_cribs.clone()))])))],
        false,
    );
    let full_r = save_crib("New", &[c1.clone()], Some(&cst_full), false);
    let full_count = jv::arr(saved_cribs(Some(&cst_full)).get("list")).len();
    cribs.insert("full".into(), Value::Array(vec![full_r, jv::num(full_count as f64)]));
    let cst_dam = MapStore::new(vec![(CRIB_KEY, "{broken".into())], false);
    cribs.insert("damaged".into(), norm_cribs(&saved_cribs(Some(&cst_dam))));
    cribs.insert("repair".into(), save_crib("Fixed", &[c1.clone()], Some(&cst_dam), false));
    let damaged_kept = Value::Array(vec![
        Value::String(cst_dam.get(&format!("{CRIB_KEY}.damaged")).unwrap_or_default()),
        norm_cribs(&saved_cribs(Some(&cst_dam))),
    ]);
    cribs.insert("damagedKept".into(), damaged_kept);
    let mixed = vec![
        full_cribs.first().cloned().unwrap_or(Value::Null),
        json!({"name": "bad"}),
        json!(5),
        obj(vec![("name", "".into()), ("tools", Value::Array(vec![c1.clone()]))]),
    ];
    let cst_mix =
        MapStore::new(vec![(CRIB_KEY, jv::stringify(&obj(vec![("version", jv::num(1.0)), ("cribs", Value::Array(mixed))])))], false);
    let mix_saved = norm_cribs(&saved_cribs(Some(&cst_mix)));
    let mix_new = save_crib("New", &[c1.clone()], Some(&cst_mix), false);
    cribs.insert("mixed".into(), Value::Array(vec![mix_saved, mix_new]));
    let mix_kept = cst_mix.get(CRIB_KEY).and_then(|raw| jv::parse(&raw)).map(|j| jv::arr(j.get("cribs")).len()).unwrap_or(0);
    cribs.insert("mixedKept".into(), jv::num(mix_kept as f64));
    let cst_imp = MapStore::new(vec![], false);
    let file_a = export_library(&[c1.clone(), c3.clone()], "Imported");
    let file_no_name = export_library(&[c1.clone()], "");
    let file_empty = export_library(&[], "");
    let long_name = "N".repeat(80);
    let file_long = export_library(&[c2.clone()], &long_name);
    let imp = |src: &Value, fallback: &str, store: &MapStore| -> Value {
        match import_crib(src, fallback, Some(store)) {
            Ok(v) => v,
            Err(e) => err_val(e),
        }
    };
    let imp_cases = vec![
        imp(&Value::String(file_a.clone()), "F", &cst_imp),
        imp(&Value::String(file_a.clone()), "F", &cst_imp),
        imp(&jv::parse(&file_a).unwrap_or(Value::Null), "F", &cst_imp),
        imp(&Value::String(file_no_name.clone()), "Fallback", &cst_imp),
        imp(&Value::String(file_no_name.clone()), "  ", &cst_imp),
        imp(&Value::String(file_empty.clone()), "F", &cst_imp),
        imp(&Value::String("{bad".into()), "F", &cst_imp),
        imp(&Value::String(file_long.clone()), "F", &cst_imp),
        imp(&Value::String(file_long.clone()), "F", &cst_imp),
        imp(&Value::String(file_a.clone()), "F", &cst_fail),
    ];
    cribs.insert("imp".into(), Value::Array(imp_cases));
    cribs.insert("impList".into(), norm_cribs(&saved_cribs(Some(&cst_imp))));
    check(&mut bad, "cribs", &Value::Object(cribs), "fc09085f1efa491d");

    assert!(bad.is_empty(), "{bad:?}");
}
