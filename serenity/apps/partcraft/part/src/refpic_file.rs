//! refpic-file.js — how the part file keeps reference pictures (0.14 MW.206): `usesRefPics`, `picsOf`, `setPics`,
//! `readRefPics` (through `refpic::clean_pics`) and `takeDropped`.
//! The JS `lastDropped` module counter is an atomic here.

use crate::js;
use crate::jv;
use crate::refpic;
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};

const IMG_ID_OK_MIN: usize = 1;

fn img_id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    IMG_ID_OK_MIN <= b.len() && b.len() <= 32 && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'-'))
}

fn truthy_length(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Object(m)) => m.get("length").is_some_and(|l| jv::truthy(Some(l))),
        _ => false,
    }
}

/// `usesRefPics(part)`.
pub fn uses_ref_pics(part: Option<&Value>) -> bool {
    let rv = part.and_then(|p| p.get("refpics"));
    if !rv.is_some_and(|v| jv::truthy(Some(v))) {
        return false;
    }
    truthy_length(rv)
}

/// `picsOf(part)`: the part's pictures with their `data`.
pub fn pics_of(part: &Value) -> Vec<Value> {
    let mut data: Vec<(String, Value)> = Vec::new();
    for d in jv::arr(part.get("refpicData")) {
        let key = js::str_of(d.get("id"));
        let val = d.get("data").cloned().unwrap_or(Value::Null);
        if let Some(e) = data.iter_mut().find(|(k, _)| *k == key) {
            e.1 = val;
        } else {
            data.push((key, val));
        }
    }
    let mut out: Vec<Value> = Vec::new();
    for p in jv::arr(part.get("refpics")) {
        let mut o = p.clone();
        let key = js::str_of(p.get("img"));
        match data.iter().find(|(k, _)| *k == key) {
            Some((_, v)) => jv::set(&mut o, "data", v.clone()),
            None => jv::del(&mut o, "data"),
        }
        out.push(o);
    }
    out
}

/// `setPics(part, pics)`: put a list from `pics_of()` back into the part; data nobody names is left out.
pub fn set_pics(part: &mut Value, pics: &Value) {
    let arr = jv::arr(Some(pics));
    if arr.is_empty() {
        jv::del(part, "refpics");
        jv::del(part, "refpicData");
        return;
    }
    let mut data: Vec<(String, Option<Value>)> = Vec::new();
    let mut refs: Vec<Value> = Vec::new();
    for p in arr {
        let mut rest = jv::Obj::new();
        if let Some(map) = p.as_object() {
            for (k, v) in map {
                if k != "data" {
                    rest.insert(k.clone(), v.clone());
                }
            }
        }
        let rest = Value::Object(rest);
        let img = js::str_of(rest.get("img"));
        let d = p.get("data").cloned();
        if let Some(e) = data.iter_mut().find(|(k, _)| *k == img) {
            e.1 = d;
        } else {
            data.push((img, d));
        }
        refs.push(rest);
    }
    jv::set(part, "refpics", Value::Array(refs));
    let list: Vec<Value> = data
        .into_iter()
        .map(|(id, d)| {
            let mut o = jv::obj(vec![("id", id.into())]);
            if let Some(d) = d {
                jv::set(&mut o, "data", d);
            }
            o
        })
        .collect();
    jv::set(part, "refpicData", Value::Array(list));
}

static LAST_DROPPED: AtomicUsize = AtomicUsize::new(0);

/// `takeDropped()`: how many pictures the last file read left out (once).
pub fn take_dropped() -> usize {
    LAST_DROPPED.swap(0, Ordering::SeqCst)
}

/// `readRefPics(rawPics, rawData)`: `{ refpics, refpicData, dropped }`.
pub fn read_ref_pics(raw_pics: Option<&Value>, raw_data: Option<&Value>) -> Value {
    let mut data: Vec<(String, Value)> = Vec::new();
    if let Some(arr) = raw_data.and_then(Value::as_array) {
        for d in arr.iter().take(refpic::MAX_PICS * 2) {
            let Some(id) = d.get("id").and_then(Value::as_str).filter(|s| img_id_ok(s)) else { continue };
            let Some(v) = d.get("data").and_then(Value::as_str) else { continue };
            if let Some(e) = data.iter_mut().find(|(k, _)| k == id) {
                e.1 = v.into();
            } else {
                data.push((id.to_string(), v.into()));
            }
        }
    }
    let list = jv::arr(raw_pics);
    let mut seen: Vec<String> = Vec::new();
    let mut img_of: Vec<(String, Value)> = Vec::new();
    let mut joined: Vec<Value> = Vec::new();
    let mut bad = 0usize;
    for p in list {
        let id_key = js::str_of(p.get("id"));
        let img = p.get("img").and_then(Value::as_str);
        let ok =
            p.is_object() && !seen.contains(&id_key) && img.is_some_and(img_id_ok) && img.is_some_and(|i| data.iter().any(|(k, _)| k == i));
        if !ok {
            bad += 1;
            continue;
        }
        seen.push(id_key.clone());
        let img_v = p.get("img").cloned().unwrap_or(Value::Null);
        img_of.push((id_key, img_v));
        let mut j = p.clone();
        if let Some(img) = img {
            if let Some((_, v)) = data.iter().find(|(k, _)| k == img) {
                jv::set(&mut j, "data", v.clone());
            }
        }
        joined.push(j);
    }
    let r = refpic::clean_pics(Some(&Value::Array(joined)));
    let pics = jv::arr(r.get("pics")).to_vec();
    let dropped_len = jv::arr(r.get("dropped")).len();
    let mapped: Vec<Value> = pics
        .iter()
        .map(|p| {
            let mut o = p.clone();
            let id = js::str_of(p.get("id"));
            let img = img_of.iter().find(|(k, _)| *k == id).map(|(_, v)| v.clone()).unwrap_or(Value::Null);
            jv::set(&mut o, "img", img);
            o
        })
        .collect();
    let mut out = jv::obj(vec![]);
    set_pics(&mut out, &Value::Array(mapped));
    let last = bad + dropped_len;
    LAST_DROPPED.store(last, Ordering::SeqCst);
    let refpics = out.get("refpics").filter(|v| jv::truthy(Some(v))).cloned().unwrap_or(Value::Null);
    let refpic_data = out.get("refpicData").filter(|v| jv::truthy(Some(v))).cloned().unwrap_or(Value::Null);
    jv::obj(vec![("refpics", refpics), ("refpicData", refpic_data), ("dropped", jv::unum(last))])
}
