//! usdc-write.js — an sdf.js Layer as a binary USD layer ("crate", `.usdc`), version 0.8.0 (what the reference library
//! writes by default): values first, then the TOKENS / STRINGS / FIELDS / FIELDSETS / PATHS / SPECS sections and the
//! table of contents. Integer arrays of 16 or more and every index table use the integer coding (intcode.js); small
//! values are inlined in their 64-bit representation as the format allows; equal values are written once.
//!
//! `write_usdc(layer)` → bytes.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]

use crate::usd_codec::{ByteWriter, UsdError, encode_ints32, encode_ints64, error_of, float_to_half, pack_chunks};
use crate::usd_sdf::kind_enum;
use crate::usd_sdf::path;
use crate::usd_sdf::type_by_name;
use serde_json::{Value, json};
use std::collections::HashMap;

/// `SPEC_TYPES` of usdc-read.js (index 0 is never written: a spec type must be > 0).
pub const SPEC_TYPES: [&str; 12] = [
    "unknown",
    "attribute",
    "connection",
    "expression",
    "mapper",
    "mapperArg",
    "prim",
    "pseudoRoot",
    "relationship",
    "relationshipTarget",
    "variant",
    "variantSet",
];
const VERSION: [u8; 3] = [0, 8, 0];
/// `QUAT_REAL_LAST` of usdc-read.js: quaternions are stored with the real part last.
pub const QUAT_REAL_LAST: bool = true;

fn e_scene(msg: String) -> UsdError {
    error_of("bad_scene", msg)
}
fn tval(v: &Value) -> &str {
    v.get("t").and_then(Value::as_str).unwrap_or("")
}
fn vval(v: &Value) -> &Value {
    v.get("v").unwrap_or(&Value::Null)
}
/// `BigInt(e) << 48n | payload` with the array / inline / compressed flags.
fn rep(e: i64, payload: u64, array: bool, inline: bool, compressed: bool) -> u64 {
    (if array { 1u64 << 63 } else { 0 })
        | (if inline { 1u64 << 62 } else { 0 })
        | (if compressed { 1u64 << 61 } else { 0 })
        | ((e as u64) << 48)
        | payload
}
fn n64(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Null => false,
        Value::Number(x) => x.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn is_i8(x: f64) -> bool {
    x.fract() == 0.0 && (-128.0..=127.0).contains(&x) && !(x == 0.0 && x.is_sign_negative())
}
fn quat_to_memory(q: [f64; 4]) -> [f64; 4] {
    if QUAT_REAL_LAST { [q[1], q[2], q[3], q[0]] } else { q }
}
fn num_i64(v: &Value) -> i64 {
    if let Some(i) = v.as_i64() {
        i
    } else if let Some(u) = v.as_u64() {
        u as i64
    } else {
        n64(v) as i64
    }
}
fn num_u64(v: &Value) -> u64 {
    if let Some(u) = v.as_u64() {
        u
    } else if let Some(i) = v.as_i64() {
        i as u64
    } else {
        n64(v) as u64
    }
}

struct W {
    w: ByteWriter,
    tokens: Vec<String>,
    tok_ix: HashMap<String, usize>,
    strings: Vec<usize>,
    str_ix: HashMap<String, usize>,
    paths: Vec<String>,
    path_ix: HashMap<String, usize>,
    dedup: HashMap<String, usize>,
}

impl W {
    fn new() -> W {
        W {
            w: ByteWriter::new(),
            tokens: Vec::new(),
            tok_ix: HashMap::new(),
            strings: Vec::new(),
            str_ix: HashMap::new(),
            paths: Vec::new(),
            path_ix: HashMap::new(),
            dedup: HashMap::new(),
        }
    }
    fn tok(&mut self, s: &str) -> usize {
        if let Some(&i) = self.tok_ix.get(s) {
            return i;
        }
        let i = self.tokens.len();
        self.tokens.push(s.to_string());
        self.tok_ix.insert(s.to_string(), i);
        i
    }
    fn str(&mut self, s: &str) -> usize {
        if let Some(&i) = self.str_ix.get(s) {
            return i;
        }
        let i = self.strings.len();
        let t = self.tok(s);
        self.strings.push(t);
        self.str_ix.insert(s.to_string(), i);
        i
    }
    fn add_path(&mut self, p: &str) -> usize {
        if p.is_empty() {
            if let Some(&e) = self.path_ix.get("") {
                return e;
            }
            let e = self.paths.len();
            self.paths.push(String::new());
            self.path_ix.insert(String::new(), e);
            return e;
        }
        if let Some(&i) = self.path_ix.get(p) {
            return i;
        }
        if p != "/" {
            let par = path::parent(p);
            let par = if par.is_empty() { "/".to_string() } else { par };
            let _ = self.add_path(&par);
        }
        let i = self.paths.len();
        self.paths.push(p.to_string());
        self.path_ix.insert(p.to_string(), i);
        i
    }
    fn at(&mut self, key: Option<String>, f: impl FnOnce(&mut Self)) -> usize {
        if let Some(k) = &key
            && let Some(&p) = self.dedup.get(k)
        {
            return p;
        }
        self.w.align(8);
        let pos = self.w.tell();
        f(self);
        if let Some(k) = key {
            self.dedup.insert(k, pos);
        }
        pos
    }
    fn write_scalar(&mut self, k: &str, x: &Value) -> Result<(), UsdError> {
        match k {
            "bool" => self.w.u8(u8::from(truthy(x))),
            "u8" => self.w.u8(num_i64(x) as u8),
            "i32" => self.w.i32(num_i64(x) as i32),
            "u32" => self.w.u32(num_u64(x) as u32),
            "i64" => self.w.i64(num_i64(x)),
            "u64" => self.w.u64(num_u64(x)),
            "f16" => self.w.u16(float_to_half(n64(x))),
            "f32" => self.w.f32(n64(x) as f32),
            "f64" => self.w.f64(n64(x)),
            "str" | "asset" | "pathexpr" => {
                let s = x.as_str().unwrap_or("").to_string();
                let i = self.str(&s);
                self.w.u32(i as u32);
            }
            "tok" => {
                let s = x.as_str().unwrap_or("").to_string();
                let i = self.tok(&s);
                self.w.u32(i as u32);
            }
            _ => return Err(e_scene(format!("scalar {k}"))),
        }
        Ok(())
    }
    fn pack_scalar(&mut self, base: &str, d: &crate::usd_sdf::TypeDef, x: &Value) -> Result<u64, UsdError> {
        let e = d.e;
        if base == "pathExpression" {
            let xs = x.as_str().unwrap_or("").to_string();
            let p = self.at(None, |s_: &mut Self| {
                let i = s_.str(&xs);
                s_.w.u32(i as u32);
            });
            return Ok(rep(e, p as u64, false, false, false));
        }
        if d.n == 1 {
            match d.k {
                "bool" => return Ok(rep(e, if truthy(x) { 1 } else { 0 }, false, true, false)),
                "u8" => return Ok(rep(e, (num_i64(x) & 0xff) as u64, false, true, false)),
                "i32" => return Ok(rep(e, (num_i64(x) as i32) as u32 as u64, false, true, false)),
                "u32" => return Ok(rep(e, (num_u64(x) as u32) as u64, false, true, false)),
                "f16" => return Ok(rep(e, u64::from(float_to_half(n64(x))), false, true, false)),
                "f32" => return Ok(rep(e, u64::from((n64(x) as f32).to_bits()), false, true, false)),
                "str" => {
                    let s = x.as_str().unwrap_or("").to_string();
                    let i = self.str(&s);
                    return Ok(rep(e, i as u64, false, true, false));
                }
                "tok" | "asset" => {
                    let s = x.as_str().unwrap_or("").to_string();
                    let i = self.tok(&s);
                    return Ok(rep(e, i as u64, false, true, false));
                }
                "f64" => {
                    let f = n64(x);
                    if base != "timecode" && ((f as f32) as f64) == f && f.is_finite() {
                        return Ok(rep(e, u64::from((f as f32).to_bits()), false, true, false));
                    }
                    let p = self.at(None, |s_: &mut Self| s_.w.f64(f));
                    return Ok(rep(e, p as u64, false, false, false));
                }
                "i64" | "u64" => {
                    if d.k == "i64" {
                        let n = num_i64(x);
                        if (-2_147_483_648..=2_147_483_647).contains(&n) {
                            return Ok(rep(e, (n as u32) as u64, false, true, false));
                        }
                        let p = self.at(None, |s_: &mut Self| s_.w.i64(n));
                        return Ok(rep(e, p as u64, false, false, false));
                    }
                    let n = num_u64(x);
                    if n <= 4_294_967_295 {
                        return Ok(rep(e, n, false, true, false));
                    }
                    let p = self.at(None, |s_: &mut Self| s_.w.u64(n));
                    return Ok(rep(e, p as u64, false, false, false));
                }
                _ => {}
            }
        }
        let a: Vec<f64> = x.as_array().into_iter().flatten().map(n64).collect();
        if let Some(m) = d.mat {
            let mut ok = true;
            'outer: for r in 0..m {
                for c in 0..m {
                    let y = a.get(r * m + c).copied().unwrap_or(f64::NAN);
                    if r == c {
                        if !is_i8(y) {
                            ok = false;
                            break 'outer;
                        }
                    } else if !(y == 0.0 && y.is_sign_positive()) {
                        ok = false;
                        break 'outer;
                    }
                }
            }
            if ok {
                let mut pl = 0i64;
                for k in 0..m {
                    let y = a.get(k * m + k).copied().unwrap_or(0.0) as i64;
                    pl |= (y & 0xff) << (8 * k);
                }
                return Ok(rep(e, (pl as u64) & 0xffff_ffff, false, true, false));
            }
            let p = self.at(None, |s_: &mut Self| {
                for y in &a {
                    s_.w.f64(*y);
                }
            });
            return Ok(rep(e, p as u64, false, false, false));
        }
        if d.quat {
            let q = [
                a.first().copied().unwrap_or(0.0),
                a.get(1).copied().unwrap_or(0.0),
                a.get(2).copied().unwrap_or(0.0),
                a.get(3).copied().unwrap_or(0.0),
            ];
            let mem = quat_to_memory(q);
            let p = self.at(None, |s_: &mut Self| {
                for y in mem {
                    let _ = s_.write_scalar(d.k, &json!(y));
                }
            });
            return Ok(rep(e, p as u64, false, false, false));
        }
        if a.iter().all(|y| is_i8(*y)) {
            let mut pl = 0i64;
            for k in 0..d.n {
                let y = a.get(k).copied().unwrap_or(0.0) as i64;
                pl |= (y & 0xff) << (8 * k);
            }
            return Ok(rep(e, (pl as u64) & 0xffff_ffff, false, true, false));
        }
        let p = self.at(None, |s_: &mut Self| {
            for y in &a {
                let _ = s_.write_scalar(d.k, &json!(y));
            }
        });
        Ok(rep(e, p as u64, false, false, false))
    }
    fn pack_array(&mut self, base: &str, d: &crate::usd_sdf::TypeDef, v: &Value) -> Result<u64, UsdError> {
        let e = d.e;
        let arr: Vec<Value> = v.as_array().cloned().unwrap_or_default();
        let len = arr.len();
        if len == 0 {
            return Ok(rep(e, 0, true, false, false));
        }
        let n = len / d.n;
        let k = d.k;
        if matches!(k, "i32" | "u32" | "i64" | "u64") && n >= 16 {
            let wide = k == "i64" || k == "u64";
            let p = self.at(None, |s_: &mut Self| {
                s_.w.u64(n as u64);
                let packed = if wide {
                    let vals: Vec<i64> = arr.iter().map(num_i64).collect();
                    encode_ints64(&vals)
                } else {
                    let vals: Vec<i32> =
                        arr.iter().map(|x| if k == "u32" { num_u64(x) as u32 as i32 } else { num_i64(x) as i32 }).collect();
                    encode_ints32(&vals)
                };
                s_.w.u64(packed.len() as u64);
                s_.w.bytes(&packed);
            });
            return Ok(rep(e, p as u64, true, false, true));
        }
        let p = self.at(None, |s_: &mut Self| {
            s_.w.u64(n as u64);
            if k == "str" || k == "asset" || k == "pathexpr" {
                for x in &arr {
                    let t = x.as_str().unwrap_or("").to_string();
                    let i = s_.str(&t);
                    s_.w.u32(i as u32);
                }
                return;
            }
            if k == "tok" {
                for x in &arr {
                    let t = x.as_str().unwrap_or("").to_string();
                    let i = s_.tok(&t);
                    s_.w.u32(i as u32);
                }
                return;
            }
            if d.quat {
                let mut i = 0usize;
                while i < len {
                    let q = [
                        arr.get(i).map_or(0.0, n64),
                        arr.get(i + 1).map_or(0.0, n64),
                        arr.get(i + 2).map_or(0.0, n64),
                        arr.get(i + 3).map_or(0.0, n64),
                    ];
                    for y in quat_to_memory(q) {
                        let _ = s_.write_scalar(k, &json!(y));
                    }
                    i += 4;
                }
                return;
            }
            if k == "f32" {
                for x in &arr {
                    s_.w.f32(n64(x) as f32);
                }
                return;
            }
            if k == "f64" {
                for x in &arr {
                    s_.w.f64(n64(x));
                }
                return;
            }
            for x in &arr {
                let _ = s_.write_scalar(k, x);
            }
        });
        let _ = base;
        Ok(rep(e, p as u64, true, false, false))
    }
    fn write_dict(&mut self, reps: &[(String, u64)]) {
        self.w.u64(reps.len() as u64);
        for (k, r) in reps {
            let i = self.str(k);
            self.w.u32(i as u32);
            self.w.i64(8);
            self.w.word(*r);
        }
    }
    fn payload_writer(&mut self, x: &Value) {
        let asset = x.get("asset").and_then(Value::as_str).unwrap_or("").to_string();
        let prim = x.get("prim").and_then(Value::as_str).unwrap_or("").to_string();
        let off = x.get("offset");
        let oo = off.and_then(|o| o.get("offset")).map_or(0.0, n64);
        let os = off.and_then(|o| o.get("scale")).map_or(1.0, n64);
        let ai = self.str(&asset);
        self.w.u32(ai as u32);
        let pi = self.add_path(&prim);
        self.w.u32(pi as u32);
        self.w.f64(oo);
        self.w.f64(os);
    }
    fn pack_list_op(&mut self, t: &str, op: &Value) -> Result<u64, UsdError> {
        let item = &t[7..];
        let e = kind_enum(t).ok_or_else(|| e_scene(format!("list op {t}")))?;
        let keys = ["explicitItems", "addedItems", "prependedItems", "appendedItems", "deletedItems", "orderedItems"];
        let mut pre: HashMap<(String, usize), Vec<(String, u64)>> = HashMap::new();
        if item == "reference" {
            for key in keys {
                for (i, x) in op.get(key).and_then(Value::as_array).into_iter().flatten().enumerate() {
                    if let Some(cd) = x.get("customData").and_then(Value::as_object)
                        && !cd.is_empty()
                    {
                        let mut reps = Vec::new();
                        for (k, v) in cd {
                            let r = self.pack(v)?;
                            reps.push((k.clone(), r));
                        }
                        pre.insert((key.to_string(), i), reps);
                    }
                }
            }
        }
        let one = |s_: &mut Self, x: &Value, key: &str, i: usize| -> Result<(), UsdError> {
            match item {
                "token" => {
                    let t = x.as_str().unwrap_or("").to_string();
                    let ti = s_.tok(&t);
                    s_.w.u32(ti as u32);
                }
                "string" => {
                    let t = x.as_str().unwrap_or("").to_string();
                    let si = s_.str(&t);
                    s_.w.u32(si as u32);
                }
                "path" => {
                    let t = x.as_str().unwrap_or("").to_string();
                    let pi = s_.add_path(&t);
                    s_.w.u32(pi as u32);
                }
                "int" => s_.w.i32(num_i64(x) as i32),
                "uint" => s_.w.u32(num_u64(x) as u32),
                "int64" => s_.w.i64(num_i64(x)),
                "uint64" => s_.w.u64(num_u64(x)),
                "reference" => {
                    let asset = x.get("asset").and_then(Value::as_str).unwrap_or("").to_string();
                    let prim = x.get("prim").and_then(Value::as_str).unwrap_or("").to_string();
                    let off = x.get("offset");
                    let oo = off.and_then(|o| o.get("offset")).map_or(0.0, n64);
                    let os = off.and_then(|o| o.get("scale")).map_or(1.0, n64);
                    let ai = s_.str(&asset);
                    s_.w.u32(ai as u32);
                    let pi = s_.add_path(&prim);
                    s_.w.u32(pi as u32);
                    s_.w.f64(oo);
                    s_.w.f64(os);
                    let reps = pre.get(&(key.to_string(), i)).cloned().unwrap_or_default();
                    s_.write_dict(&reps);
                }
                "payload" => s_.payload_writer(x),
                _ => return Err(e_scene(format!("list op {t}"))),
            }
            Ok(())
        };
        let parts: [(u8, &str); 6] = [
            (2, "explicitItems"),
            (4, "addedItems"),
            (32, "prependedItems"),
            (64, "appendedItems"),
            (8, "deletedItems"),
            (16, "orderedItems"),
        ];
        let explicit = op.get("explicit").is_some_and(truthy);
        let mut h: u8 = u8::from(explicit);
        let arr_of = |key: &str| -> Vec<Value> { op.get(key).and_then(Value::as_array).cloned().unwrap_or_default() };
        for (bit, key) in parts {
            let a = arr_of(key);
            if op.get(key).is_some() && (!a.is_empty() || (explicit && key == "explicitItems")) {
                h |= bit;
            }
        }
        if explicit && arr_of("explicitItems").is_empty() {
            h &= !2;
        }
        let p = self.at(None, |s_: &mut Self| {
            s_.w.u8(h);
            for (bit, key) in parts {
                if h & bit != 0 {
                    let a = op.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
                    s_.w.u64(a.len() as u64);
                    for (i, x) in a.iter().enumerate() {
                        let _ = one(s_, x, key, i);
                    }
                }
            }
        });
        Ok(rep(e, p as u64, false, false, false))
    }
    fn pack(&mut self, val: &Value) -> Result<u64, UsdError> {
        let t = tval(val);
        let v = vval(val);
        if t == "block" {
            return Ok(rep(51, 0, false, true, false));
        }
        let array = t.ends_with("[]");
        let base = if array { &t[..t.len() - 2] } else { t };
        if let Some(d) = type_by_name(base) {
            return if array { self.pack_array(base, d, v) } else { self.pack_scalar(base, d, v) };
        }
        match t {
            "specifier" => {
                let p = match v.as_str() {
                    Some("def") => 0,
                    Some("over") => 1,
                    Some("class") => 2,
                    _ => 0,
                };
                Ok(rep(42, p, false, true, false))
            }
            "variability" => Ok(rep(44, u64::from(v.as_str() == Some("uniform")), false, true, false)),
            "permission" => Ok(rep(43, u64::from(v.as_str() == Some("private")), false, true, false)),
            "dictionary" => {
                let o = v.as_object();
                if o.is_none_or(|m| m.is_empty()) {
                    return Ok(rep(31, 0, false, true, false));
                }
                let mut reps = Vec::new();
                for (k, x) in o.into_iter().flatten() {
                    let r = self.pack(x)?;
                    reps.push((k.clone(), r));
                }
                let p = self.at(None, |s_: &mut Self| s_.write_dict(&reps));
                Ok(rep(31, p as u64, false, false, false))
            }
            "tokens" => {
                let arr: Vec<String> = v.as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
                let key = format!("tk{}", serde_json::to_string(v).unwrap_or_default());
                let len = arr.len();
                let p = self.at(Some(key), |s_: &mut Self| {
                    s_.w.u64(len as u64);
                    for s in &arr {
                        let i = s_.tok(s);
                        s_.w.u32(i as u32);
                    }
                });
                Ok(rep(41, p as u64, false, false, false))
            }
            "strings" => {
                let arr: Vec<String> = v.as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
                let key = format!("st{}", serde_json::to_string(v).unwrap_or_default());
                let len = arr.len();
                let p = self.at(Some(key), |s_: &mut Self| {
                    s_.w.u64(len as u64);
                    for x in &arr {
                        let i = s_.str(x);
                        s_.w.u32(i as u32);
                    }
                });
                Ok(rep(50, p as u64, false, false, false))
            }
            "paths" | "path" => {
                let list: Vec<String> = if t == "path" {
                    vec![v.as_str().unwrap_or("").to_string()]
                } else {
                    v.as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect()
                };
                let ix: Vec<usize> = list.iter().map(|s| self.add_path(s)).collect();
                let key = format!("pa{}", serde_json::to_string(&list).unwrap_or_default());
                let n = ix.len();
                let p = self.at(Some(key), |s_: &mut Self| {
                    s_.w.u64(n as u64);
                    for i in &ix {
                        s_.w.u32(*i as u32);
                    }
                });
                Ok(rep(40, p as u64, false, false, false))
            }
            "doubles" => {
                let arr: Vec<f64> = v.as_array().into_iter().flatten().map(n64).collect();
                let key = format!("db{}", arr.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(","));
                let len = arr.len();
                let p = self.at(Some(key), |s_: &mut Self| {
                    s_.w.u64(len as u64);
                    for x in &arr {
                        s_.w.f64(*x);
                    }
                });
                Ok(rep(48, p as u64, false, false, false))
            }
            "layerOffsets" => {
                let arr = v.as_array().cloned().unwrap_or_default();
                let p = self.at(None, |s_: &mut Self| {
                    s_.w.u64(arr.len() as u64);
                    for o in &arr {
                        s_.w.f64(o.get("offset").map_or(0.0, n64));
                        s_.w.f64(o.get("scale").map_or(0.0, n64));
                    }
                });
                Ok(rep(49, p as u64, false, false, false))
            }
            "variantSelection" => {
                let o = v.as_object();
                let p = self.at(None, |s_: &mut Self| {
                    s_.w.u64(o.map_or(0, |m| m.len()) as u64);
                    for (k, x) in o.into_iter().flatten() {
                        let ki = s_.str(k);
                        s_.w.u32(ki as u32);
                        let vi = s_.str(x.as_str().unwrap_or(""));
                        s_.w.u32(vi as u32);
                    }
                });
                Ok(rep(45, p as u64, false, false, false))
            }
            "payload" => {
                let x = v.clone();
                let p = self.at(None, |s_: &mut Self| s_.payload_writer(&x));
                Ok(rep(47, p as u64, false, false, false))
            }
            "timeSamples" => {
                let samples = v.as_array().cloned().unwrap_or_default();
                let times: Vec<Value> = samples.iter().map(|r| r.get(0).cloned().unwrap_or(Value::Null)).collect();
                let times_rep = self.pack(&json!({ "t": "doubles", "v": times }))?;
                let mut val_reps = Vec::new();
                for r in &samples {
                    let x = r.get(1).cloned().unwrap_or(Value::Null);
                    if truthy(&x) {
                        val_reps.push(self.pack(&x)?);
                    } else {
                        val_reps.push(rep(51, 0, false, true, false));
                    }
                }
                let n = val_reps.len();
                let p = self.at(None, |s_: &mut Self| {
                    s_.w.i64(8);
                    s_.w.word(times_rep);
                    s_.w.i64(8);
                    s_.w.u64(n as u64);
                    for r in &val_reps {
                        s_.w.word(*r);
                    }
                });
                Ok(rep(46, p as u64, false, false, false))
            }
            "unregistered" => {
                let inner_val =
                    if let Some(s) = v.as_str() { json!({ "t": "string", "v": s }) } else { json!({ "t": "dictionary", "v": v }) };
                let inner = self.pack(&inner_val)?;
                let p = self.at(None, |s_: &mut Self| {
                    s_.w.i64(8);
                    s_.w.word(inner);
                });
                Ok(rep(53, p as u64, false, false, false))
            }
            "duration" => {
                let x = n64(v);
                let p = self.at(None, |s_: &mut Self| s_.w.f64(x));
                Ok(rep(61, p as u64, false, false, false))
            }
            "relocates" => {
                let arr = v.as_array().cloned().unwrap_or_default();
                let pairs: Vec<(usize, usize)> = arr
                    .iter()
                    .map(|p| {
                        let a = p.get(0).and_then(Value::as_str).unwrap_or("").to_string();
                        let b = p.get(1).and_then(Value::as_str).unwrap_or("").to_string();
                        (self.add_path(&a), self.add_path(&b))
                    })
                    .collect();
                let p = self.at(None, |s_: &mut Self| {
                    s_.w.u64(pairs.len() as u64);
                    for (a, b) in &pairs {
                        s_.w.u32(*a as u32);
                        s_.w.u32(*b as u32);
                    }
                });
                Ok(rep(58, p as u64, false, false, false))
            }
            _ => {
                if let Some(rest) = t.strip_prefix("listop:") {
                    let tt = format!("listop:{rest}");
                    return self.pack_list_op(&tt, v);
                }
                Err(e_scene(format!("value type {t}")))
            }
        }
    }
    fn encode_paths(&mut self, paths: &[String]) -> Result<(Vec<i32>, Vec<i32>, Vec<i32>), UsdError> {
        let mut kids: HashMap<String, Vec<String>> = HashMap::new();
        for p in paths {
            kids.entry(p.clone()).or_default();
        }
        for p in paths {
            if p != "/" && !p.is_empty() {
                let par = path::parent(p);
                let par = if par.is_empty() { "/".to_string() } else { par };
                if let Some(list) = kids.get_mut(&par) {
                    list.push(p.clone());
                }
            }
        }
        let ix: HashMap<String, usize> = paths.iter().enumerate().map(|(i, p)| (p.clone(), i)).collect();
        let mut idx: Vec<i32> = Vec::new();
        let mut elem: Vec<i32> = Vec::new();
        let mut jumps: Vec<i32> = Vec::new();
        fn visit(
            w: &mut W,
            list: &[String],
            depth: usize,
            kids: &HashMap<String, Vec<String>>,
            ix: &HashMap<String, usize>,
            idx: &mut Vec<i32>,
            elem: &mut Vec<i32>,
            jumps: &mut Vec<i32>,
        ) -> Result<(), UsdError> {
            if depth > 4096 {
                return Err(e_scene("paths too deep".into()));
            }
            for (k, p) in list.iter().enumerate() {
                let me = idx.len();
                idx.push(ix.get(p).copied().unwrap_or(0) as i32);
                if p == "/" {
                    elem.push(0);
                } else {
                    let name = path::name(p);
                    let tok = w.tok(&name) as i32;
                    elem.push(if path::is_prop(p) { -tok } else { tok });
                }
                jumps.push(0);
                let ch: &Vec<String> = kids.get(p).map_or(&EMPTY_VEC, |v| v);
                let has_sibling = k + 1 < list.len();
                let has_child = !ch.is_empty();
                if has_child {
                    visit(w, ch, depth + 1, kids, ix, idx, elem, jumps)?;
                }
                jumps[me] = if has_child && has_sibling {
                    (idx.len() - me) as i32
                } else if has_sibling {
                    0
                } else if has_child {
                    -1
                } else {
                    -2
                };
            }
            Ok(())
        }
        static EMPTY_VEC: Vec<String> = Vec::new();
        visit(self, &["/".to_string()], 0, &kids, &ix, &mut idx, &mut elem, &mut jumps)?;
        Ok((idx, elem, jumps))
    }
    fn ints(&mut self, arr: &[i32]) {
        let packed = encode_ints32(arr);
        self.w.u64(packed.len() as u64);
        self.w.bytes(&packed);
    }
}

/// `writeUsdc(layer)` → bytes.
pub fn write_usdc(layer: &Value) -> Result<Vec<u8>, UsdError> {
    let mut s = W::new();
    // bootstrap, filled in at the end
    for _ in 0..88 {
        s.w.u8(0);
    }
    s.tok(""); // index 0: the root's empty element, so no property name sits at 0
    s.add_path("/");
    let specs_obj = layer.get("specs").and_then(Value::as_object).cloned().unwrap_or_default();
    // every spec's path first, so paths come out in a stable order
    for p in specs_obj.keys() {
        s.add_path(p);
    }
    let mut fields: Vec<(usize, u64)> = Vec::new();
    let mut field_ix: HashMap<String, usize> = HashMap::new();
    let mut field_sets: Vec<i32> = Vec::new();
    let mut field_set_ix: HashMap<String, usize> = HashMap::new();
    let mut specs: Vec<(usize, usize, usize)> = Vec::new();
    for (p, spec) in &specs_obj {
        let mut list: Vec<usize> = Vec::new();
        let fobj = spec.get("fields").and_then(Value::as_object);
        for (name, val) in fobj.into_iter().flatten() {
            let r = s.pack(val)?;
            let t = s.tok(name);
            let key = format!("{t}:{r:x}");
            let fi = match field_ix.get(&key) {
                Some(&fi) => fi,
                None => {
                    let fi = fields.len();
                    fields.push((t, r));
                    field_ix.insert(key, fi);
                    fi
                }
            };
            list.push(fi);
        }
        let sk = list.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
        let fs = match field_set_ix.get(&sk) {
            Some(&fs) => fs,
            None => {
                let fs = field_sets.len();
                for fi in &list {
                    field_sets.push(*fi as i32);
                }
                field_sets.push(-1); // 0xffffffff
                field_set_ix.insert(sk, fs);
                fs
            }
        };
        let ty = spec.get("type").and_then(Value::as_str).unwrap_or("");
        let type_i = SPEC_TYPES.iter().position(|x| *x == ty).unwrap_or(0);
        if type_i == 0 {
            return Err(e_scene(format!("spec type {ty}")));
        }
        let pi = s.path_ix.get(p).copied().unwrap_or(0);
        specs.push((pi, fs, type_i));
    }
    // paths are written before tokens (their element names add tokens)
    let path_tree = s.encode_paths(&s.paths.clone())?;
    let mut sections: Vec<(String, usize, usize)> = Vec::new();
    // TOKENS
    s.w.align(8);
    let start = s.w.tell();
    {
        let parts: Vec<Vec<u8>> = s.tokens.iter().map(|t| t.as_bytes().to_vec()).collect();
        let total: usize = parts.iter().map(|b| b.len() + 1).sum();
        let mut chars = vec![0u8; total];
        let mut o = 0usize;
        for b in &parts {
            chars[o..o + b.len()].copy_from_slice(b);
            o += b.len() + 1;
        }
        let packed = pack_chunks(&chars);
        s.w.u64(s.tokens.len() as u64);
        s.w.u64(total as u64);
        s.w.u64(packed.len() as u64);
        s.w.bytes(&packed);
    }
    sections.push(("TOKENS".into(), start, s.w.tell() - start));
    // STRINGS
    s.w.align(8);
    let start = s.w.tell();
    {
        let strings = s.strings.clone();
        s.w.u64(strings.len() as u64);
        for t in &strings {
            s.w.u32(*t as u32);
        }
    }
    sections.push(("STRINGS".into(), start, s.w.tell() - start));
    // FIELDS
    s.w.align(8);
    let start = s.w.tell();
    {
        s.w.u64(fields.len() as u64);
        let idxs: Vec<i32> = fields.iter().map(|f| f.0 as i32).collect();
        s.ints(&idxs);
        let mut raw = vec![0u8; fields.len() * 8];
        for (i, f) in fields.iter().enumerate() {
            raw[i * 8..i * 8 + 8].copy_from_slice(&f.1.to_le_bytes());
        }
        let packed = pack_chunks(&raw);
        s.w.u64(packed.len() as u64);
        s.w.bytes(&packed);
    }
    sections.push(("FIELDS".into(), start, s.w.tell() - start));
    // FIELDSETS
    s.w.align(8);
    let start = s.w.tell();
    s.w.u64(field_sets.len() as u64);
    s.ints(&field_sets);
    sections.push(("FIELDSETS".into(), start, s.w.tell() - start));
    // PATHS
    s.w.align(8);
    let start = s.w.tell();
    {
        s.w.u64(s.paths.len() as u64);
        s.w.u64(path_tree.0.len() as u64);
        s.ints(&path_tree.0);
        s.ints(&path_tree.1);
        s.ints(&path_tree.2);
    }
    sections.push(("PATHS".into(), start, s.w.tell() - start));
    // SPECS
    s.w.align(8);
    let start = s.w.tell();
    {
        s.w.u64(specs.len() as u64);
        let a: Vec<i32> = specs.iter().map(|x| x.0 as i32).collect();
        let b: Vec<i32> = specs.iter().map(|x| x.1 as i32).collect();
        let c: Vec<i32> = specs.iter().map(|x| x.2 as i32).collect();
        s.ints(&a);
        s.ints(&b);
        s.ints(&c);
    }
    sections.push(("SPECS".into(), start, s.w.tell() - start));
    s.w.align(8);
    let toc = s.w.tell();
    s.w.u64(sections.len() as u64);
    for (name, start, size) in &sections {
        let mut nb = [0u8; 16];
        let b = name.as_bytes();
        let n = b.len().min(16);
        nb[..n].copy_from_slice(&b[..n]);
        s.w.bytes(&nb);
        s.w.u64(*start as u64);
        s.w.u64(*size as u64);
    }
    let end = s.w.tell();
    s.w.seek(0);
    s.w.bytes(b"PXR-USDC");
    s.w.bytes(&[VERSION[0], VERSION[1], VERSION[2], 0, 0, 0, 0, 0]);
    s.w.u64(toc as u64);
    s.w.seek(end);
    Ok(s.w.result())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn usdc_write_oracle() {
        // oracle: node on app/usd/usdc-write.js over sdf.js Layers (two layers and two refusals)
        let o: Value = serde_json::from_str(include_str!("../tests/data/usdc_write_oracle.json")).unwrap_or(Value::Null);
        for name in ["A", "B"] {
            let layer = &o["layers"][name];
            let got = write_usdc(layer).expect("write");
            let want = o["bytes"][name]["ok"].as_str().unwrap_or("");
            assert_eq!(crate::usdz::base64(&got), want, "{name}: bytes differ\nlen {} vs {}", got.len(), want.len());
        }
        let mut e1 = o["layers"]["B"].clone();
        e1["specs"]["/"]["type"] = json!("bogus");
        let err = write_usdc(&e1).err().map(|e| json!({ "code": e.code, "message": e.message })).unwrap_or(Value::Null);
        assert_eq!(err, o["errs"]["spec"]["err"]);
        let e2 = json!({ "specs": { "/": { "type": "pseudoRoot", "fields": { "x": { "t": "nope", "v": 1 } } } }, "notes": [] });
        let err2 = write_usdc(&e2).err().map(|e| json!({ "code": e.code, "message": e.message })).unwrap_or(Value::Null);
        assert_eq!(err2, o["errs"]["value"]["err"]);
    }
}
