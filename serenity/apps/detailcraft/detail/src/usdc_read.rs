//! usdc-read.js — reads a binary USD layer ("crate", `.usdc`, versions 0.4.0 – 0.16.0) into an sdf.js Layer.
//! Untrusted input: every offset, count and index is checked; caps from util.js LIMITS; a value that contains itself
//! is refused. The layout (bootstrap, table of contents, the TOKENS / STRINGS / FIELDS / FIELDSETS / PATHS / SPECS
//! sections, the 64-bit value representations, inlined values, compressed arrays) follows the reference library's
//! crateFile.cpp. Our own code. DOM-free.
//!
//! `read_usdc(bytes, opts)` → Layer (`version: '0.8.0'`, `format: 'usdc'`); `is_usdc(bytes)`.
//! Ported from `modelcraft-v0.16.0/app/usd/usdc-read.js`.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::usd_codec::{
    ByteReader, Limits, UsdError, damaged, decode_ints32, decode_ints64, error_of, half_to_float, limits_of, msg, too_big, unpack_chunks,
    unsupported,
};
use crate::usd_sdf::{new_layer, type_by_enum, v};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

const IDENT: [u8; 8] = [80, 88, 82, 45, 85, 83, 68, 67]; // "PXR-USDC"
/// `SPEC_TYPES` (index 0 is never written: a spec type must be > 0).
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
const SPECIFIERS: [&str; 3] = ["def", "over", "class"];
const NEWEST: [u8; 2] = [0, 16];
const MIN_COMPRESSED: usize = 16;

/// `isUsdc(bytes)`: starts with `PXR-USDC`.
pub fn is_usdc(b: &[u8]) -> bool {
    b.len() >= 8 && b[..8] == IDENT
}

fn vcmp(a: [u8; 3], b: [u8; 3]) -> i32 {
    for i in 0..3 {
        if a[i] != b[i] {
            return i32::from(a[i]) - i32::from(b[i]);
        }
    }
    0
}

fn nv(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}

fn num_arr(nums: &[f64]) -> Value {
    Value::Array(nums.iter().map(|&x| nv(x)).collect())
}

struct Ctx<'a> {
    tok: Vec<String>,
    str_: Vec<String>,
    paths: Vec<String>,
    ver: [u8; 3],
    limits: Limits,
    _marker: std::marker::PhantomData<&'a ()>,
}

struct ValueReader<'a> {
    r: ByteReader<'a>,
    c: Ctx<'a>,
    cache: HashMap<u64, Value>,
    busy: HashSet<u64>,
    depth: u64,
}

fn read_count(r: &mut ByteReader) -> Result<usize, UsdError> {
    let x = r.u64()?;
    Ok(r.count(x)? as usize)
}
fn layer_bad_section(name: &str) -> UsdError {
    damaged("ccusd.damaged.section", &json!({ "name": name }))
}
fn bag_index(what: &str) -> UsdError {
    damaged("ccusd.damaged.index", &json!({ "what": what }))
}

/// `readUsdc(bytes, opts)` → a Layer.
pub fn read_usdc(bytes: &[u8], opts: Option<&Value>) -> Result<Value, UsdError> {
    let limits = limits_of(opts);
    if !is_usdc(bytes) {
        return Err(UsdError { code: "not_usd".to_string(), message: msg("ccusd.not_usd", &json!({})) });
    }
    if bytes.len() < 88 {
        return Err(damaged("ccusd.damaged.short", &json!({})));
    }
    if bytes.len() as u64 > limits.file_bytes {
        return Err(too_big("ccusd.too_big.bytes", &json!({ "n": (bytes.len() as f64 / 1048576.0).round() as i64 })));
    }
    let mut r = ByteReader::with_limits(bytes, limits.clone());
    let ver = [bytes[8], bytes[9], bytes[10]];
    if ver[0] != 0 || vcmp(ver, [0, 4, 0]) < 0 || vcmp(ver, [NEWEST[0], NEWEST[1], 255]) > 0 {
        return Err(unsupported("ccusd.unsupported.version", &json!({ "version": format!("{}.{}.{}", ver[0], ver[1], ver[2]) })));
    }
    r.seek(16)?;
    let toc_offset = r.u64()?;
    if toc_offset < 88 || toc_offset >= bytes.len() as u64 {
        return Err(damaged("ccusd.damaged.toc", &json!({})));
    }
    r.seek(toc_offset as i64)?;
    let n_sec = r.u64()?;
    if n_sec > 64 {
        return Err(damaged("ccusd.damaged.toc", &json!({})));
    }
    let mut sections: HashMap<String, (u64, u64)> = HashMap::new();
    for _ in 0..n_sec {
        let name_bytes = r.bytes(16)?.to_vec();
        let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(16);
        let name = String::from_utf8_lossy(&name_bytes[..end]).into_owned();
        let start = r.u64()?;
        let size = r.u64()?;
        if start + size > bytes.len() as u64 {
            return Err(damaged("ccusd.damaged.toc", &json!({})));
        }
        sections.insert(name, (start, size));
    }
    let sec = |r: &mut ByteReader, name: &str| -> Result<bool, UsdError> {
        match sections.get(name).copied() {
            None => Ok(false),
            Some((start, _)) => {
                r.seek(start as i64)?;
                Ok(true)
            }
        }
    };

    // TOKENS
    let mut tokens: Vec<String> = Vec::new();
    if sec(&mut r, "TOKENS")? {
        let n = read_count(&mut r)?;
        let usize_ = r.u64()?;
        let csize = r.u64()? as usize;
        if usize_ > limits.value_bytes {
            return Err(too_big("ccusd.too_big.bytes", &json!({ "n": (usize_ as f64 / 1048576.0).round() as i64 })));
        }
        let chunk_bytes = r.bytes(csize)?.to_vec();
        let chars = unpack_chunks(&chunk_bytes, usize_ as usize)?;
        let mut p = 0usize;
        for _ in 0..n {
            let z = chars[p..].iter().position(|&b| b == 0);
            let Some(z) = z else { return Err(layer_bad_section("TOKENS")) };
            let end = p + z;
            tokens.push(String::from_utf8_lossy(&chars[p..end]).into_owned());
            p = end + 1;
        }
    }
    let tok = |i: usize, tokens: &[String]| -> Result<String, UsdError> { tokens.get(i).cloned().ok_or_else(|| bag_index("token")) };
    let _ = tok;

    // STRINGS
    let mut strings: Vec<String> = Vec::new();
    if sec(&mut r, "STRINGS")? {
        let n = read_count(&mut r)?;
        for _ in 0..n {
            let i = r.u32()? as usize;
            strings.push(tokens.get(i).cloned().ok_or_else(|| bag_index("token"))?);
        }
    }
    let str_at = |i: usize, strings: &[String]| -> Result<String, UsdError> { strings.get(i).cloned().ok_or_else(|| bag_index("string")) };
    let _ = str_at;

    // FIELDS
    let mut field_tok: Vec<i64> = Vec::new();
    let mut field_rep: Vec<u64> = Vec::new();
    if sec(&mut r, "FIELDS")? {
        let n = read_count(&mut r)?;
        let size = r.u64()?;
        if size > bytes.len() as u64 {
            return Err(layer_bad_section("integers"));
        }
        let b = r.bytes(size as usize)?.to_vec();
        field_tok = decode_ints32(&b, n, true)?;
        let reps_size = r.u64()? as usize;
        let reps = r.bytes(reps_size)?.to_vec();
        let raw = unpack_chunks(&reps, n * 8)?;
        field_rep = (0..n).map(|i| u64::from_le_bytes(raw[i * 8..i * 8 + 8].try_into().unwrap_or([0; 8]))).collect();
    }
    // FIELDSETS
    let mut field_sets: Vec<i64> = Vec::new();
    if sec(&mut r, "FIELDSETS")? {
        let n = read_count(&mut r)?;
        let size = r.u64()?;
        if size > bytes.len() as u64 {
            return Err(layer_bad_section("integers"));
        }
        let b = r.bytes(size as usize)?.to_vec();
        field_sets = decode_ints32(&b, n, true)?;
    }
    // PATHS
    let mut paths: Vec<String> = Vec::new();
    if sec(&mut r, "PATHS")? {
        let n_paths = read_count(&mut r)?;
        paths = vec![String::new(); n_paths];
        let n = read_count(&mut r)?;
        let cints = |r: &mut ByteReader, n: usize, unsigned: bool| -> Result<Vec<i64>, UsdError> {
            let size = r.u64()?;
            if size > bytes.len() as u64 {
                return Err(layer_bad_section("integers"));
            }
            let b = r.bytes(size as usize)?.to_vec();
            decode_ints32(&b, n, unsigned)
        };
        let idx = cints(&mut r, n, true)?;
        let elem = cints(&mut r, n, false)?;
        let jumps = cints(&mut r, n, false)?;
        build_paths(&mut paths, &idx, &elem, &jumps, &tokens)?;
    }

    // SPECS
    let mut layer = new_layer();
    if let Some(o) = layer.as_object_mut() {
        o.insert("format".into(), json!("usdc"));
        o.insert("version".into(), json!(format!("{}.{}.{}", ver[0], ver[1], ver[2])));
        if let Some(specs) = o.get_mut("specs").and_then(Value::as_object_mut) {
            specs.clear();
        }
    }
    let ctx = Ctx { tok: tokens, str_: strings, paths, ver, limits: limits.clone(), _marker: std::marker::PhantomData };
    let mut values = ValueReader { r, c: ctx, cache: HashMap::new(), busy: HashSet::new(), depth: 0 };
    if sec(&mut values.r, "SPECS")? {
        let n = {
            let x = values.r.u64()?;
            values.r.count(x)? as usize
        };
        if n as u64 > limits.specs {
            return Err(too_big("ccusd.too_big.count", &json!({ "n": n })));
        }
        let cints = |vr: &mut ValueReader, n: usize| -> Result<Vec<i64>, UsdError> {
            let size = vr.r.u64()?;
            if size > vr.r.size() as u64 {
                return Err(layer_bad_section("integers"));
            }
            let b = vr.r.bytes(size as usize)?.to_vec();
            decode_ints32(&b, n, true)
        };
        let pi = cints(&mut values, n)?;
        let fsi = cints(&mut values, n)?;
        let st = cints(&mut values, n)?;
        for i in 0..n {
            let p = pi.get(i).copied().unwrap_or(0) as usize;
            let Some(ps) = values.c.paths.get(p).cloned().filter(|s| !s.is_empty()) else { return Err(bag_index("path")) };
            let t_index = st.get(i).copied().unwrap_or(0) as usize;
            let ty = SPEC_TYPES.get(t_index).copied().unwrap_or("unknown").to_string();
            let already = values.c.paths.is_empty();
            let _ = already;
            if ty == "unknown" || layer.get("specs").and_then(|s| s.get(&ps)).is_some() {
                continue;
            }
            let mut fields = Map::new();
            let start = fsi.get(i).copied().unwrap_or(0) as usize;
            let mut k = start;
            loop {
                let Some(f) = field_sets.get(k).copied() else { return Err(layer_bad_section("FIELDSETS")) };
                if f == 0xffffffff {
                    break;
                }
                if f < 0 || f as usize >= field_tok.len() {
                    return Err(bag_index("field"));
                }
                let ti = field_tok[f as usize] as usize;
                let name = values.c.tok.get(ti).cloned().ok_or_else(|| bag_index("token"))?;
                let word = field_rep.get(f as usize).copied().unwrap_or(0);
                let val = values.unpack(word)?;
                fields.insert(name, val);
                k += 1;
            }
            if let Some(specs) = layer.get_mut("specs").and_then(Value::as_object_mut) {
                specs.insert(ps, json!({ "type": ty, "fields": Value::Object(fields) }));
            }
        }
    }
    if layer.get("specs").and_then(|s| s.get("/")).is_none() {
        if let Some(specs) = layer.get_mut("specs").and_then(Value::as_object_mut) {
            specs.insert("/".into(), json!({ "type": "pseudoRoot", "fields": {} }));
        }
    }
    Ok(layer)
}

fn build_paths(paths: &mut [String], idx: &[i64], elem: &[i64], jumps: &[i64], tok: &[String]) -> Result<(), UsdError> {
    let n = idx.len();
    let mut stack: Vec<(usize, String)> = vec![(0, String::new())];
    let mut guard: i64 = 0;
    let bad_paths = || damaged("ccusd.damaged.paths", &json!({}));
    while let Some((mut cur, mut parent)) = stack.pop() {
        loop {
            if cur >= n || {
                guard += 1;
                guard > n as i64 * 2 + 2
            } {
                return Err(bad_paths());
            }
            let p;
            if parent.is_empty() {
                p = "/".to_string();
            } else {
                let e = elem[cur];
                let name = tok.get(e.unsigned_abs() as usize).cloned().ok_or_else(|| bag_index("token"))?;
                p = if e < 0 {
                    format!("{parent}.{name}")
                } else if name.starts_with('{') {
                    format!("{parent}{name}")
                } else if parent == "/" {
                    format!("/{name}")
                } else if parent.ends_with('}') {
                    format!("{parent}{name}")
                } else {
                    format!("{parent}/{name}")
                };
            }
            let ix = idx[cur];
            if ix < 0 || ix as usize >= paths.len() {
                return Err(bag_index("path"));
            }
            paths[ix as usize] = p.clone();
            let j = jumps[cur];
            let has_child = j > 0 || j == -1;
            let has_sibling = j >= 0;
            if has_child && has_sibling {
                stack.push((((cur as i64) + j) as usize, parent.clone()));
            }
            if has_child {
                parent = p;
                cur += 1;
                continue;
            }
            if has_sibling {
                cur += 1;
                continue;
            }
            break;
        }
    }
    Ok(())
}

impl<'a> ValueReader<'a> {
    fn unpack(&mut self, word: u64) -> Result<Value, UsdError> {
        let is_array = (word >> 63) & 1 == 1;
        let inlined = (word >> 62) & 1 == 1;
        let compressed = (word >> 61) & 1 == 1;
        let edit = (word >> 60) & 1 == 1;
        let ty = ((word >> 48) & 0xff) as u8;
        let payload = word & 0xffff_ffff_ffff;
        if edit {
            return Err(unsupported("ccusd.unsupported.array_edit", &json!({})));
        }
        if !inlined {
            if let Some(v) = self.cache.get(&word) {
                return Ok(v.clone());
            }
        }
        if self.busy.contains(&word) || self.depth > self.c.limits.depth {
            return Err(damaged("ccusd.damaged.loop", &json!({})));
        }
        self.busy.insert(word);
        self.depth += 1;
        let save = self.r.pos;
        let res = self.decode(ty, is_array, inlined, compressed, payload);
        self.r.pos = save;
        self.busy.remove(&word);
        self.depth = self.depth.saturating_sub(1);
        if let Ok(v) = &res {
            if !inlined {
                self.cache.insert(word, v.clone());
            }
        }
        res
    }

    fn decode(&mut self, ty: u8, is_array: bool, inlined: bool, compressed: bool, payload: u64) -> Result<Value, UsdError> {
        if let Some(base) = type_by_enum(i64::from(ty)).map(|t| t.name.to_string()) {
            if is_array {
                if payload == 0 {
                    return Ok(v(&format!("{base}[]"), json!([])));
                }
                self.r.seek(payload as i64)?;
                if vcmp(self.c.ver, [0, 5, 0]) < 0 {
                    let _ = self.r.u32()?;
                }
                let a = self.array(&base, compressed)?;
                return Ok(v(&format!("{base}[]"), a));
            }
            if inlined {
                let x = self.inline(&base, payload)?;
                return Ok(v(&base, x));
            }
            self.r.seek(payload as i64)?;
            let s = self.scalar(&base)?;
            return Ok(v(&base, s));
        }
        let Some(kind) = crate::usd_sdf::kind_of_enum(i64::from(ty)).map(str::to_string) else {
            return Err(unsupported("ccusd.unsupported.type", &json!({ "type": ty })));
        };
        let low = payload & 0xffff_ffff;
        match kind.as_str() {
            "specifier" => {
                let s = SPECIFIERS.get(low as usize).copied().unwrap_or("def");
                return Ok(v(&kind, json!(s)));
            }
            "variability" => return Ok(v(&kind, json!(if low == 1 || low == 2 { "uniform" } else { "varying" }))),
            "permission" => return Ok(v(&kind, json!(if low == 1 { "private" } else { "public" }))),
            "block" | "animationBlock" => return Ok(v("block", Value::Null)),
            "spline" => return Err(unsupported("ccusd.unsupported.spline", &json!({}))),
            _ => {}
        }
        if kind == "dictionary" && inlined {
            return Ok(v(&kind, json!({})));
        }
        self.r.seek(payload as i64)?;
        match kind.as_str() {
            "dictionary" => {
                let d = self.dict()?;
                Ok(v(&kind, Value::Object(d)))
            }
            "tokens" => {
                let a = self.vec(|vr| {
                    let i = vr.r.u32()? as usize;
                    vr.c.tok.get(i).cloned().ok_or_else(|| bag_index("token")).map(|s| json!(s))
                })?;
                Ok(v(&kind, Value::Array(a)))
            }
            "strings" => {
                let a = self.vec(|vr| {
                    let i = vr.r.u32()? as usize;
                    vr.c.str_.get(i).cloned().ok_or_else(|| bag_index("string")).map(|s| json!(s))
                })?;
                Ok(v(&kind, Value::Array(a)))
            }
            "paths" => {
                let a = self.vec(|vr| {
                    let i = vr.r.u32()? as usize;
                    vr.path_at(i).map(|s| json!(s))
                })?;
                Ok(v(&kind, Value::Array(a)))
            }
            "doubles" => {
                let a = self.vec(|vr| vr.r.f64().map(nv))?;
                Ok(v(&kind, Value::Array(a)))
            }
            "layerOffsets" => {
                let a = self.vec(|vr| {
                    let off = vr.r.f64()?;
                    let scale = vr.r.f64()?;
                    Ok(json!({ "offset": off, "scale": scale }))
                })?;
                Ok(v(&kind, Value::Array(a)))
            }
            "variantSelection" => {
                let n = {
                    let x = self.r.u64()?;
                    self.r.count(x)? as usize
                };
                let mut m = Map::new();
                for _ in 0..n {
                    let k = {
                        let i = self.r.u32()? as usize;
                        self.c.str_.get(i).cloned().ok_or_else(|| bag_index("string"))?
                    };
                    let val = {
                        let i = self.r.u32()? as usize;
                        self.c.str_.get(i).cloned().ok_or_else(|| bag_index("string"))?
                    };
                    m.insert(k, json!(val));
                }
                Ok(v(&kind, Value::Object(m)))
            }
            "payload" => {
                let p = self.payload_item()?;
                Ok(v(&kind, p))
            }
            "timeSamples" => {
                let ts = self.time_samples()?;
                Ok(v(&kind, ts))
            }
            "value" => self.vt_value(),
            "unregistered" => {
                let tv = self.vt_value()?;
                Ok(v("unregistered", tv.get("v").cloned().unwrap_or(Value::Null)))
            }
            "relocates" => {
                let a = self.vec(|vr| {
                    let i = vr.r.u32()? as usize;
                    let p1 = vr.path_at(i)?;
                    let j = vr.r.u32()? as usize;
                    let p2 = vr.path_at(j)?;
                    Ok(json!([p1, p2]))
                })?;
                Ok(v(&kind, Value::Array(a)))
            }
            "duration" => {
                let x = self.r.f64()?;
                Ok(v(&kind, nv(x)))
            }
            _ => {
                if let Some(item) = kind.strip_prefix("listop:") {
                    let h = self.r.u8()?;
                    let mut op = Map::new();
                    op.insert("explicit".into(), json!(h & 1 != 0));
                    let keys: [(u8, &str); 6] = [
                        (2, "explicitItems"),
                        (4, "addedItems"),
                        (32, "prependedItems"),
                        (64, "appendedItems"),
                        (8, "deletedItems"),
                        (16, "orderedItems"),
                    ];
                    for (bit, key) in keys {
                        if h & bit != 0 {
                            let item_s = item.to_string();
                            let a = self.vec(|vr| vr.listop_item(&item_s))?;
                            op.insert(key.to_string(), Value::Array(a));
                        }
                    }
                    return Ok(v(&kind, Value::Object(op)));
                }
                Err(unsupported("ccusd.unsupported.type", &json!({ "type": ty })))
            }
        }
    }

    fn listop_item(&mut self, item: &str) -> Result<Value, UsdError> {
        match item {
            "token" => {
                let i = self.r.u32()? as usize;
                self.c.tok.get(i).cloned().ok_or_else(|| bag_index("token")).map(|s| json!(s))
            }
            "string" => {
                let i = self.r.u32()? as usize;
                self.c.str_.get(i).cloned().ok_or_else(|| bag_index("string")).map(|s| json!(s))
            }
            "path" => {
                let i = self.r.u32()? as usize;
                self.path_at(i).map(|s| json!(s))
            }
            "reference" => self.reference_item(),
            "payload" => self.payload_item(),
            "int" => Ok(json!(self.r.i32()?)),
            "uint" => Ok(json!(self.r.u32()?)),
            "int64" => Ok(json!(self.r.i64()?)),
            "uint64" => Ok(json!(self.r.u64()?)),
            "unregistered" => {
                let tv = self.vt_value()?;
                Ok(tv.get("v").cloned().unwrap_or(Value::Null))
            }
            _ => Err(unsupported("ccusd.unsupported.type", &json!({ "type": item }))),
        }
    }

    fn path_at(&self, i: usize) -> Result<String, UsdError> {
        self.c.paths.get(i).cloned().ok_or_else(|| bag_index("path"))
    }

    fn vec<T>(&mut self, mut read: impl FnMut(&mut Self) -> Result<T, UsdError>) -> Result<Vec<T>, UsdError> {
        let n = {
            let x = self.r.u64()?;
            self.r.count(x)? as usize
        };
        let mut out = Vec::with_capacity(n.min(1 << 20));
        for _ in 0..n {
            out.push(read(self)?);
        }
        Ok(out)
    }

    fn vt_value(&mut self) -> Result<Value, UsdError> {
        let start = self.r.pos;
        let off = self.r.i64()?;
        self.r.seek(start as i64 + off)?;
        let word = self.r.word()?;
        let after = self.r.pos;
        let val = self.unpack(word)?;
        self.r.pos = after;
        Ok(val)
    }

    fn dict(&mut self) -> Result<Map<String, Value>, UsdError> {
        let n = {
            let x = self.r.u64()?;
            self.r.count(x)? as usize
        };
        let mut m = Map::new();
        for _ in 0..n {
            let i = self.r.u32()? as usize;
            let k = self.c.str_.get(i).cloned().ok_or_else(|| bag_index("string"))?;
            let val = self.vt_value()?;
            m.insert(k, val);
        }
        Ok(m)
    }

    fn layer_offset(&mut self) -> Result<Value, UsdError> {
        let offset = self.r.f64()?;
        let scale = self.r.f64()?;
        Ok(json!({ "offset": offset, "scale": scale }))
    }

    fn reference_item(&mut self) -> Result<Value, UsdError> {
        let ai = self.r.u32()? as usize;
        let asset = self.c.str_.get(ai).cloned().ok_or_else(|| bag_index("string"))?;
        let pi = self.r.u32()? as usize;
        let prim = self.path_at(pi)?;
        let offset = self.layer_offset()?;
        let custom = self.dict()?;
        Ok(json!({ "asset": asset, "prim": prim, "offset": offset, "customData": Value::Object(custom) }))
    }

    fn payload_item(&mut self) -> Result<Value, UsdError> {
        let ai = self.r.u32()? as usize;
        let asset = self.c.str_.get(ai).cloned().ok_or_else(|| bag_index("string"))?;
        let pi = self.r.u32()? as usize;
        let prim = self.path_at(pi)?;
        let offset = if vcmp(self.c.ver, [0, 8, 0]) >= 0 { self.layer_offset()? } else { json!({ "offset": 0, "scale": 1 }) };
        Ok(json!({ "asset": asset, "prim": prim, "offset": offset }))
    }

    fn time_samples(&mut self) -> Result<Value, UsdError> {
        let mut start = self.r.pos;
        let mut off = self.r.i64()?;
        self.r.seek(start as i64 + off)?;
        let w = self.r.word()?;
        let times = self.unpack(w)?;
        start = self.r.pos;
        off = self.r.i64()?;
        self.r.seek(start as i64 + off)?;
        let n = {
            let x = self.r.u64()?;
            self.r.count(x)? as usize
        };
        let t: Vec<Value> = times.get("v").and_then(Value::as_array).cloned().unwrap_or_default();
        if t.len() != n {
            return Err(damaged("ccusd.damaged.value", &json!({})));
        }
        let mut out: Vec<Value> = Vec::with_capacity(n);
        for i in 0..n {
            let w = self.r.word()?;
            let val = self.unpack(w)?;
            let vt = val.get("t").and_then(Value::as_str).unwrap_or("");
            out.push(json!([t.get(i).cloned().unwrap_or(Value::Null), if vt == "block" { Value::Null } else { val }]));
        }
        Ok(Value::Array(out))
    }

    fn inline(&mut self, base: &str, payload: u64) -> Result<Value, UsdError> {
        let u = payload as u32;
        let s = u as i32;
        match base {
            "bool" => return Ok(json!(u & 0xff != 0)),
            "uchar" => return Ok(json!(u & 0xff)),
            "int" => return Ok(json!(s)),
            "uint" => return Ok(json!(u)),
            "int64" => return Ok(json!(s)),
            "uint64" => return Ok(json!(u)),
            "half" => return Ok(nv(half_to_float((u & 0xffff) as u16))),
            "float" | "double" | "timecode" => return Ok(nv(f64::from(f32::from_bits(u)))),
            "string" => {
                let i = u as usize;
                return self.c.str_.get(i).cloned().ok_or_else(|| bag_index("string")).map(|s| json!(s));
            }
            "token" | "asset" => {
                let i = u as usize;
                return self.c.tok.get(i).cloned().ok_or_else(|| bag_index("token")).map(|s| json!(s));
            }
            _ => {}
        }
        let Some(d) = type_by_name_opt(base) else { return Err(unsupported("ccusd.unsupported.type", &json!({ "type": base }))) };
        let i8v = |k: u32| -> f64 {
            let x = ((u >> (8 * k)) & 0xff) as i32;
            f64::from(if x > 127 { x - 256 } else { x })
        };
        if let Some(m) = d.1 {
            let mut out = vec![0.0; m * m];
            for k in 0..m {
                out[k * m + k] = i8v(k as u32);
            }
            return Ok(num_arr(&out));
        }
        let out: Vec<f64> = (0..d.0).map(|k| i8v(k as u32)).collect();
        Ok(num_arr(&out))
    }

    fn one(&mut self, k: &str) -> Result<Value, UsdError> {
        match k {
            "bool" => Ok(json!(self.r.u8()? != 0)),
            "u8" => Ok(json!(self.r.u8()?)),
            "i32" => Ok(json!(self.r.i32()?)),
            "u32" => Ok(json!(self.r.u32()?)),
            "i64" => Ok(json!(self.r.i64()?)),
            "u64" => Ok(json!(self.r.u64()?)),
            "f16" => Ok(nv(half_to_float(self.r.u16()?))),
            "f32" => Ok(nv(f64::from(self.r.f32()?))),
            "f64" => Ok(nv(self.r.f64()?)),
            "str" | "asset" | "pathexpr" => {
                let i = self.r.u32()? as usize;
                self.c.str_.get(i).cloned().ok_or_else(|| bag_index("string")).map(|s| json!(s))
            }
            "tok" => {
                let i = self.r.u32()? as usize;
                self.c.tok.get(i).cloned().ok_or_else(|| bag_index("token")).map(|s| json!(s))
            }
            _ => Err(unsupported("ccusd.unsupported.type", &json!({ "type": k }))),
        }
    }

    fn scalar(&mut self, base: &str) -> Result<Value, UsdError> {
        if base == "asset" || base == "pathExpression" {
            let i = self.r.u32()? as usize;
            return self.c.str_.get(i).cloned().ok_or_else(|| bag_index("string")).map(|s| json!(s));
        }
        let Some((n, k, quat)) = type_info_opt(base) else {
            return Err(unsupported("ccusd.unsupported.type", &json!({ "type": base })));
        };
        if n == 1 {
            return self.one(&k);
        }
        let mut out: Vec<Value> = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.one(&k)?);
        }
        let nums: Vec<f64> = out.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
        if quat {
            let q = quat_from_memory(&nums);
            return Ok(num_arr(&q));
        }
        Ok(Value::Array(out))
    }

    fn array(&mut self, base: &str, compressed: bool) -> Result<Value, UsdError> {
        let Some((d_n, k, quat)) = type_info_opt(base) else {
            return Err(unsupported("ccusd.unsupported.type", &json!({ "type": base })));
        };
        let n = if vcmp(self.c.ver, [0, 7, 0]) < 0 {
            let x = self.r.u32()?;
            self.r.count(u64::from(x))?
        } else {
            let x = self.r.u64()?;
            self.r.count(x)?
        } as usize;
        let total = n * d_n;
        if total as u64 > self.c.limits.array_count {
            return Err(too_big("ccusd.too_big.count", &json!({ "n": total })));
        }
        if compressed && matches!(k.as_str(), "i32" | "u32" | "i64" | "u64") && vcmp(self.c.ver, [0, 5, 0]) >= 0 {
            if n < MIN_COMPRESSED {
                return self.raw(&k, n);
            }
            let wide = k == "i64" || k == "u64";
            let unsigned = k == "u32" || k == "u64";
            let size = self.r.u64()?;
            if size > self.r.size() as u64 {
                return Err(layer_bad_section("integers"));
            }
            let b = self.r.bytes(size as usize)?.to_vec();
            let nums: Vec<f64> = if wide {
                decode_ints64(&b, n, unsigned)?.into_iter().map(|x| x as f64).collect()
            } else {
                decode_ints32(&b, n, unsigned)?.into_iter().map(|x| x as f64).collect()
            };
            return Ok(num_arr(&nums));
        }
        if compressed && d_n == 1 && matches!(k.as_str(), "f16" | "f32" | "f64") && vcmp(self.c.ver, [0, 6, 0]) >= 0 {
            if n < MIN_COMPRESSED {
                return self.raw(&k, n);
            }
            let code = self.r.u8()?;
            let mut out: Vec<f64> = vec![0.0; n];
            if code == b'i' {
                let size = self.r.u64()?;
                if size > self.r.size() as u64 {
                    return Err(layer_bad_section("integers"));
                }
                let b = self.r.bytes(size as usize)?.to_vec();
                let ints = decode_ints32(&b, n, false)?;
                for i in 0..n {
                    out[i] = ints.get(i).copied().unwrap_or(0) as f64;
                }
            } else if code == b't' {
                let lut_n = self.r.u32()? as usize;
                if lut_n > n {
                    return Err(damaged("ccusd.damaged.value", &json!({})));
                }
                let lut = self.raw_numbers(&k, lut_n)?;
                let size = self.r.u64()?;
                if size > self.r.size() as u64 {
                    return Err(layer_bad_section("integers"));
                }
                let b = self.r.bytes(size as usize)?.to_vec();
                let ix = decode_ints32(&b, n, true)?;
                for i in 0..n {
                    let idx = ix.get(i).copied().unwrap_or(-1);
                    if idx < 0 || idx as usize >= lut_n {
                        return Err(damaged("ccusd.damaged.value", &json!({})));
                    }
                    out[i] = lut.get(idx as usize).copied().unwrap_or(0.0);
                }
            } else {
                return Err(damaged("ccusd.damaged.value", &json!({})));
            }
            return Ok(num_arr(&out));
        }
        if matches!(k.as_str(), "str" | "tok" | "asset" | "pathexpr") {
            let mut out: Vec<Value> = Vec::with_capacity(n);
            for _ in 0..n {
                out.push(self.one(&k)?);
            }
            return Ok(Value::Array(out));
        }
        let mut vals = self.raw_numbers(&k, total)?;
        if quat {
            let mut i = 0usize;
            while i + 3 < vals.len() {
                let q = quat_from_memory(&[vals[i], vals[i + 1], vals[i + 2], vals[i + 3]]);
                vals[i] = q[0];
                vals[i + 1] = q[1];
                vals[i + 2] = q[2];
                vals[i + 3] = q[3];
                i += 4;
            }
        }
        Ok(num_arr(&vals))
    }

    fn raw_numbers(&mut self, k: &str, n: usize) -> Result<Vec<f64>, UsdError> {
        let size = match k {
            "bool" | "u8" => 1,
            "f16" => 2,
            "i32" | "u32" | "f32" => 4,
            "i64" | "u64" | "f64" => 8,
            _ => return Err(unsupported("ccusd.unsupported.type", &json!({ "type": k }))),
        };
        let bytes = self.r.bytes(n * size)?.to_vec();
        let mut out: Vec<f64> = Vec::with_capacity(n);
        for i in 0..n {
            let c = &bytes[i * size..(i + 1) * size];
            let x = match k {
                "bool" => {
                    if c[0] != 0 {
                        1.0
                    } else {
                        0.0
                    }
                }
                "u8" => f64::from(c[0]),
                "f16" => half_to_float(u16::from_le_bytes([c[0], c[1]])),
                "i32" => f64::from(i32::from_le_bytes([c[0], c[1], c[2], c[3]])),
                "u32" => f64::from(u32::from_le_bytes([c[0], c[1], c[2], c[3]])),
                "f32" => f64::from(f32::from_le_bytes([c[0], c[1], c[2], c[3]])),
                "i64" => i64::from_le_bytes(c.try_into().unwrap_or([0; 8])) as f64,
                "u64" => u64::from_le_bytes(c.try_into().unwrap_or([0; 8])) as f64,
                _ => f64::from_le_bytes(c.try_into().unwrap_or([0; 8])),
            };
            out.push(x);
        }
        Ok(out)
    }

    fn raw(&mut self, k: &str, n: usize) -> Result<Value, UsdError> {
        let nums = self.raw_numbers(k, n)?;
        Ok(num_arr(&nums))
    }
}

fn quat_from_memory(m: &[f64]) -> Vec<f64> {
    // QUAT_REAL_LAST: in memory a quaternion is its imaginary part then its real part; values are [w, x, y, z]
    vec![
        m.get(3).copied().unwrap_or(0.0),
        m.first().copied().unwrap_or(0.0),
        m.get(1).copied().unwrap_or(0.0),
        m.get(2).copied().unwrap_or(0.0),
    ]
}

fn type_info_opt(base: &str) -> Option<(usize, String, bool)> {
    let t = type_by_enum_len(base)?;
    Some(t)
}

fn type_by_enum_len(base: &str) -> Option<(usize, String, bool)> {
    let d = crate::usd_sdf::type_by_name(base)?;
    Some((d.n, d.k.to_string(), d.quat))
}

fn type_by_name_opt(base: &str) -> Option<(usize, Option<usize>)> {
    let d = crate::usd_sdf::type_by_name(base)?;
    Some((d.n, d.mat))
}

#[allow(dead_code)]
fn _err_use(_: UsdError) -> UsdError {
    error_of("damaged", String::new())
}
