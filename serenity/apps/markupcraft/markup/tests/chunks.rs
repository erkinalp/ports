//! The chunked JSON document (`history/chunks.js`) against the JS module run under node: the chunks of a state, the
//! hinted chunk lookup, joining the chunks back and the byte count.

use cc_markup::chunks::*;
use cc_markup::json::stringify;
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
