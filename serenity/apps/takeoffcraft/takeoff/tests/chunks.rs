//! The chunked JSON document (`history/chunks.js`) against the JS module run under node: the chunks of a state, the
//! hinted chunk lookup, joining the chunks back and the byte count.

use cc_takeoff::chunks::*;
use cc_takeoff::jv::stringify;
use serde_json::{Value, json};

fn state() -> Value {
    json!({ "name": "Tower", "items": [{ "id": "a", "n": 1 }, { "id": "b", "n": 2 }], "num": 5, "list": [1, 2, 3], "obj": { "x": 1 }, "empty": null, "objs": [{ "id": "x", "v": 1 }, { "id": "y", "v": 2 }] })
}
fn spec() -> Value {
    json!({ "arrays": { "items": "id" }, "autoArrays": "id" })
}

#[test]
fn the_chunks() {
    let s = state();
    let chunks = split(&s, &spec());
    let want: Value = serde_json::from_str(r##"[["#keys","[\"name\",\"items\",\"num\",\"list\",\"obj\",\"empty\",\"objs\"]"],["k:name","\"Tower\""],["o:items","[\"a\",\"b\"]"],["e:items:a","{\"id\":\"a\",\"n\":1}"],["e:items:b","{\"id\":\"b\",\"n\":2}"],["k:num","5"],["k:list","[1,2,3]"],["k:obj","{\"x\":1}"],["k:empty","null"],["o:objs","[\"x\",\"y\"]"],["e:objs:x","{\"id\":\"x\",\"v\":1}"],["e:objs:y","{\"id\":\"y\",\"v\":2}"]]"##).unwrap_or(Value::Null);
    let got: Value = Value::Array(chunks.iter().map(|(k, v)| json!([k, v])).collect());
    assert_eq!(stringify(&got), stringify(&want));
    let chunks_opt: Vec<(String, Option<String>)> = chunks.iter().map(|(k, v)| (k.clone(), Some(v.clone()))).collect();
    let joined = join(&chunks_opt, &spec());
    assert_eq!(stringify(&joined), stringify(&s));
    let keys: Vec<String> =
        ["k:name", "k:items", "o:items", "e:items:a", "e:items:zz", "k:obj", "k:nope", "#keys", "o:list", "e:list:x", "o:objs", "e:objs:y"]
            .iter()
            .map(|x| x.to_string())
            .collect();
    let ser = serialize_keys(&s, &spec(), &keys);
    let want_ser: Value = serde_json::from_str(r##"[["k:name","\"Tower\""],["k:items",null],["o:items","[\"a\",\"b\"]"],["e:items:a","{\"id\":\"a\",\"n\":1}"],["e:items:zz",null],["k:obj","{\"x\":1}"],["k:nope",null],["#keys","[\"name\",\"items\",\"num\",\"list\",\"obj\",\"empty\",\"objs\"]"],["o:list",null],["e:list:x",null],["o:objs","[\"x\",\"y\"]"],["e:objs:y","{\"id\":\"y\",\"v\":2}"]]"##).unwrap_or(Value::Null);
    let got_ser: Value = Value::Array(ser.iter().map(|(k, v)| json!([k, v])).collect());
    assert_eq!(stringify(&got_ser), stringify(&want_ser));
    assert_eq!(chunk_bytes(Some("ab")), 4.0);
    assert_eq!(chunk_bytes(Some("")), 0.0);
    assert_eq!(chunk_bytes(None), 0.0);
    let empty = split(&json!({}), &spec());
    let got_empty: Value = Value::Array(empty.iter().map(|(k, v)| json!([k, v])).collect());
    let want_empty: Value = serde_json::from_str(r##"[["#keys","[]"]]"##).unwrap_or(Value::Null);
    assert_eq!(stringify(&got_empty), stringify(&want_empty));
}

#[test]
fn applying_changed_chunks() {
    let spec = spec();
    let old = state();
    let neu = json!({ "name": "Tower 2", "items": [{ "id": "a", "n": 10 }, { "id": "c", "n": 3 }], "list": [1, 2, 3], "obj": { "x": 2, "y": 3 },
        "empty": null, "objs": [{ "id": "x", "v": 1 }, { "id": "y", "v": 2 }], "extra": "hi" });
    let o = split(&old, &spec);
    let n = split(&neu, &spec);
    let mut set: Vec<(String, String)> = Vec::new();
    for (k, v) in &n {
        let oldv = o.iter().find(|(ok, _)| ok == k).map(|(_, v)| v);
        if oldv != Some(v) {
            set.push((k.clone(), v.clone()));
        }
    }
    let mut del: Vec<String> = Vec::new();
    for (k, _) in &o {
        if !n.iter().any(|(nk, _)| nk == k) {
            del.push(k.clone());
        }
    }
    let set_keys: Vec<&str> = set.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(set_keys, ["#keys", "k:name", "o:items", "e:items:a", "e:items:c", "k:obj", "k:extra"]);
    assert_eq!(del, ["e:items:b", "k:num"]);
    let all: Vec<(String, Option<String>)> = n.iter().map(|(k, v)| (k.clone(), Some(v.clone()))).collect();
    let mut state = old.clone();
    apply(&mut state, &spec, &set, &del, &all);
    assert_eq!(stringify(&state), stringify(&neu));
    // an unchanged element keeps its place: the order follows #keys and the surviving list comes from o:/e:
    let items = state["items"].as_array().cloned().unwrap_or_default();
    assert_eq!(items.len(), 2);
    assert_eq!(stringify(&items[0]), "{\"id\":\"a\",\"n\":10}");
}

#[test]
fn the_view_and_revive_hooks_are_the_callers() {
    use cc_takeoff::chunks::{Hooks, KEYS, apply, apply_with, serialize_keys, serialize_keys_with, split, split_with};
    let spec = json!({"arrays": {"items": "id"}});
    let state = json!({"name": "A", "items": [{"id": "a", "n": 1}], "cache": {"x": 1}});
    let view = |s: &Value| -> Value {
        let mut o = s.as_object().cloned().unwrap_or_default();
        o.remove("cache");
        Value::Object(o)
    };
    // without the hook the cache is a chunk; with view() it is not cut
    let all = split(&state, &spec);
    assert!(all.iter().any(|(k, _)| k == "k:cache"));
    let cut = split_with(&state, &spec, &Hooks { view: Some(&view), revive: None });
    assert!(!cut.iter().any(|(k, _)| k == "k:cache"));
    assert!(cut.iter().any(|(k, _)| k == "k:name"));
    assert_eq!(cut.iter().find(|(k, _)| k == KEYS).map(|(_, s)| s.as_str()), Some(r#"["name","items"]"#));
    // serialize_keys follows the view
    let keys = vec!["k:cache".to_string(), "k:name".to_string()];
    let plain = serialize_keys(&state, &spec, &keys);
    assert_eq!(plain.iter().find(|(k, _)| k == "k:cache").map(|(_, v)| v.as_deref()), Some(Some("{\"x\":1}")));
    let viewed = serialize_keys_with(&state, &spec, &keys, &Hooks { view: Some(&view), revive: None });
    assert_eq!(viewed.iter().find(|(k, _)| k == "k:cache").map(|(_, v)| v.clone()), Some(None));
    assert_eq!(viewed.iter().find(|(k, _)| k == "k:name").map(|(_, v)| v.clone()), Some(Some("\"A\"".to_string())));
    // revive on apply: a k: chunk and every element (the ones the state already held too) pass through it with their key
    let updated = json!({"name": "B", "items": [{"id": "a", "n": 1}, {"id": "b", "n": 2}]});
    let all2: Vec<(String, Option<String>)> = split(&updated, &spec).into_iter().map(|(k, s)| (k, Some(s))).collect();
    let set = vec![
        ("k:name".to_string(), "\"B\"".to_string()),
        ("o:items".to_string(), "[\"a\",\"b\"]".to_string()),
        ("e:items:b".to_string(), "{\"id\":\"b\",\"n\":2}".to_string()),
    ];
    let revive = |key: &str, v: Value, s: &Value| -> Value {
        if key == "k:name" {
            json!(format!("{}!", v.as_str().unwrap_or("")))
        } else {
            let mut o = v.as_object().cloned().unwrap_or_default();
            o.insert("seen".into(), s.get("name").cloned().unwrap_or(Value::Null));
            o.insert("from".into(), Value::from(key));
            Value::Object(o)
        }
    };
    let mut plain_state = state.clone();
    apply(&mut plain_state, &spec, &set, &[], &all2);
    assert_eq!(plain_state["name"], json!("B"));
    assert!(plain_state["items"][0].get("from").is_none());
    let mut hooked = state.clone();
    apply_with(&mut hooked, &spec, &set, &[], &all2, &Hooks { view: None, revive: Some(&revive) });
    assert_eq!(hooked["name"], json!("B!"));
    for (i, id) in ["a", "b"].iter().enumerate() {
        assert_eq!(hooked["items"][i]["from"], json!(format!("e:items:{id}")));
        assert_eq!(hooked["items"][i]["seen"], json!("B!"), "revive sees the state as it is being changed");
    }
    assert_eq!(hooked["cache"], json!({"x": 1}), "the state itself keeps what view left out");
}
