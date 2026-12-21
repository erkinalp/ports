//! cc-usd foundation (app/usd/messages.js, util.js, lz4.js, intcode.js): the error/message table, caps on untrusted
//! files, half floats, the bounds-checked little-endian reader and growing writer, LZ4 blocks with the chunk wrapper the
//! binary USD format puts round them, and the integer coding its index tables use.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::js::{num_to_string, to_js_string};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// `MESSAGES`: every sentence cc-usd says to a person, keys `ccusd.*`.
pub const MESSAGES: [(&str, &str); 45] = [
    ("ccusd.not_usd", "This is not a USD file."),
    ("ccusd.damaged", "This USD file is damaged: {reason}."),
    ("ccusd.too_big", "This USD file is larger than CadCraft reads ({what})."),
    ("ccusd.unsupported", "This USD file uses something CadCraft does not read yet: {what}."),
    ("ccusd.missing", "This USD file needs another file that is not here: {name}."),
    ("ccusd.bad_scene", "This scene cannot be written as USD: {why}."),
    ("ccusd.damaged.short", "it ends before its header"),
    ("ccusd.damaged.toc", "its table of contents points outside the file"),
    ("ccusd.damaged.section", "its {name} section is broken"),
    ("ccusd.damaged.index", "a {what} number points past its table"),
    ("ccusd.damaged.value", "a value points outside the file"),
    ("ccusd.damaged.lz4", "a compressed block does not unpack"),
    ("ccusd.damaged.loop", "a value contains itself"),
    ("ccusd.damaged.paths", "its tree of names is broken"),
    ("ccusd.unsupported.version", "binary version {version}"),
    ("ccusd.unsupported.type", "value type {type}"),
    ("ccusd.unsupported.array_edit", "array edits"),
    ("ccusd.unsupported.spline", "spline animation curves"),
    ("ccusd.too_big.count", "{n} items in one table"),
    ("ccusd.too_big.bytes", "{n} MB in one value"),
    ("ccusd.damaged.syntax", "line {line}: {what}"),
    ("ccusd.syntax.expected", "expected {want}, found {got}"),
    ("ccusd.syntax.end", "the file ends in the middle of {what}"),
    ("ccusd.part.end", "the end"),
    ("ccusd.part.string", "a string"),
    ("ccusd.part.path", "a path"),
    ("ccusd.part.asset", "an asset path"),
    ("ccusd.part.specifier", "def, over or class"),
    ("ccusd.part.prim_name", "a prim name"),
    ("ccusd.part.new_prim", "a new prim"),
    ("ccusd.part.number", "a number"),
    ("ccusd.part.no_value", "no value"),
    ("ccusd.part.bool", "true or false"),
    ("ccusd.part.value", "a value"),
    ("ccusd.syntax.header", "it does not start with #usda"),
    ("ccusd.syntax.type", "unknown value type \"{type}\""),
    ("ccusd.syntax.value", "a value does not fit its type {type}"),
    ("ccusd.syntax.depth", "it is nested too deeply"),
    ("ccusd.damaged.zip", "its package (zip) is broken"),
    ("ccusd.unsupported.zip", "a compressed or encrypted package entry ({name})"),
    ("ccusd.missing.layer", "the package has no USD layer"),
    ("ccusd.note.missing_layer", "A file it refers to is missing and was left out: {name}."),
    ("ccusd.note.unread_layer", "A file it refers to could not be read and was left out: {name} ({why})."),
    ("ccusd.note.loop", "A reference that leads back to itself was left out: {name}."),
    ("ccusd.note.skipped_payloads", "{n} payloads were not loaded."),
];

/// `MESSAGES[key]` or none.
pub fn message_text(key: &str) -> Option<&'static str> {
    MESSAGES.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// The message table as a JSON object (key → English text).
pub fn messages_json() -> Value {
    let mut m = Map::new();
    for (k, v) in MESSAGES {
        m.insert(k.to_string(), json!(v));
    }
    Value::Object(m)
}

fn fill_text(fills: Option<&Value>, k: &str) -> Option<String> {
    let v = fills?.get(k)?;
    if v.is_null() {
        return None;
    }
    Some(match v {
        Value::String(s) => s.clone(),
        Value::Number(_) => num_to_string(v.as_f64().unwrap_or(0.0)),
        _ => to_js_string(v),
    })
}

/// `msg(key, fills)`: the catalog's text for `key`, fills `{name}` replaced when present and not null; unknown keys
/// come back as the key itself. (`{{` and `}}` stand for literal braces.)
pub fn msg(key: &str, fills: &Value) -> String {
    let Some(s) = message_text(key) else { return key.to_string() };
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '{' && i + 1 < chars.len() && chars[i + 1] == '{' {
            out.push('{');
            i += 2;
            continue;
        }
        if chars[i] == '}' && i + 1 < chars.len() && chars[i + 1] == '}' {
            out.push('}');
            i += 2;
            continue;
        }
        if chars[i] == '{' {
            let mut j = i + 1;
            let first = chars.get(j).copied().unwrap_or(' ');
            if first.is_ascii_alphabetic() || first == '_' {
                j += 1;
                while chars.get(j).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_') {
                    j += 1;
                }
                if chars.get(j).copied() == Some('}') {
                    let name: String = chars[i + 1..j].iter().collect();
                    match fill_text(Some(fills), &name) {
                        Some(v) => out.push_str(&v),
                        None => {
                            out.push('{');
                            out.push_str(&name);
                            out.push('}');
                        }
                    }
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// `UsdError(code, message)`: codes `not_usd | damaged | too_big | unsupported | missing | bad_scene`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsdError {
    pub code: String,
    pub message: String,
}

impl std::fmt::Display for UsdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for UsdError {}

pub fn error_of(code: &str, message: String) -> UsdError {
    UsdError { code: code.to_string(), message }
}

fn wrap_msg(outer: &str, field: &str, key: &str, fills: &Value) -> UsdError {
    let mut o = Map::new();
    o.insert(field.to_string(), json!(msg(key, fills)));
    UsdError { code: outer.trim_start_matches("ccusd.").to_string(), message: msg(outer, &Value::Object(o)) }
}

/// `damaged(key, fills)` → code `damaged`.
pub fn damaged(key: &str, fills: &Value) -> UsdError {
    wrap_msg("ccusd.damaged", "reason", key, fills)
}
/// `unsupported(key, fills)` → code `unsupported`.
pub fn unsupported(key: &str, fills: &Value) -> UsdError {
    wrap_msg("ccusd.unsupported", "what", key, fills)
}
/// `tooBig(key, fills)` → code `too_big`.
pub fn too_big(key: &str, fills: &Value) -> UsdError {
    wrap_msg("ccusd.too_big", "what", key, fills)
}

/// Caps for untrusted files.
#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    pub file_bytes: u64,
    pub table_count: u64,
    pub array_count: u64,
    pub value_bytes: u64,
    pub depth: u64,
    pub text_bytes: u64,
    pub specs: u64,
    pub layers: u64,
    pub zip_entries: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            file_bytes: 1u64 << 31,
            table_count: 1u64 << 26,
            array_count: 1u64 << 28,
            value_bytes: 1u64 << 30,
            depth: 64,
            text_bytes: 1u64 << 30,
            specs: 1u64 << 24,
            layers: 4096,
            zip_entries: 100000,
        }
    }
}

impl Limits {
    pub fn to_value(&self) -> Value {
        json!({
            "fileBytes": self.file_bytes, "tableCount": self.table_count, "arrayCount": self.array_count,
            "valueBytes": self.value_bytes, "depth": self.depth, "textBytes": self.text_bytes,
            "specs": self.specs, "layers": self.layers, "zipEntries": self.zip_entries
        })
    }
}

/// `limitsOf(opts)`: `{...LIMITS, ...opts.limits}`.
pub fn limits_of(opts: Option<&Value>) -> Limits {
    let mut l = Limits::default();
    let Some(o) = opts.and_then(|o| o.get("limits")).and_then(Value::as_object) else { return l };
    let n = |k: &str, d: u64| -> u64 { o.get(k).and_then(Value::as_f64).map(|v| v as u64).unwrap_or(d) };
    l.file_bytes = n("fileBytes", l.file_bytes);
    l.table_count = n("tableCount", l.table_count);
    l.array_count = n("arrayCount", l.array_count);
    l.value_bytes = n("valueBytes", l.value_bytes);
    l.depth = n("depth", l.depth);
    l.text_bytes = n("textBytes", l.text_bytes);
    l.specs = n("specs", l.specs);
    l.layers = n("layers", l.layers);
    l.zip_entries = n("zipEntries", l.zip_entries);
    l
}

/// `halfToFloat(h)`.
pub fn half_to_float(h: u16) -> f64 {
    let s = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = ((h >> 10) & 0x1f) as i32;
    let m = (h & 0x3ff) as f64;
    if e == 0 {
        s * m * 2f64.powi(-24)
    } else if e == 31 {
        if m != 0.0 { f64::NAN } else { s * f64::INFINITY }
    } else {
        s * (1.0 + m / 1024.0) * 2f64.powi(e - 15)
    }
}

/// `floatToHalf(f)` (through Float32, round to nearest even).
pub fn float_to_half(f: f64) -> u16 {
    let f32v = f as f32;
    let x = f32v.to_bits();
    let sign = ((x >> 16) & 0x8000) as u16;
    let e = ((x >> 23) & 0xff) as i32;
    let m = x & 0x7fffff;
    if e == 0xff {
        let tail = if m != 0 { 0x200 | (m >> 13) } else { 0 };
        return sign | 0x7c00 | tail as u16;
    }
    let he = e - 127 + 15;
    if he >= 31 {
        return sign | 0x7c00;
    }
    if he <= 0 {
        let u = (f32v.abs() as f64) * 16777216.0;
        let r = u.floor();
        let rest = u - r;
        let r = if rest > 0.5 || (rest == 0.5 && ((r as u64) & 1) == 1) { r + 1.0 } else { r };
        return sign | (r as u16);
    }
    let r = m >> 13;
    let rest = m & 0x1fff;
    let mut out = sign | ((he as u16) << 10) | (r as u16);
    if rest > 0x1000 || (rest == 0x1000 && (r & 1) == 1) {
        out = out.wrapping_add(1);
    }
    out
}

/// Little-endian reads with every position checked; a read past the end throws `damaged`.
#[derive(Clone, Debug)]
pub struct ByteReader<'a> {
    b: &'a [u8],
    pub pos: usize,
    pub limits: Limits,
}

impl<'a> ByteReader<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        ByteReader { b, pos: 0, limits: Limits::default() }
    }
    pub fn with_limits(b: &'a [u8], limits: Limits) -> Self {
        ByteReader { b, pos: 0, limits }
    }
    pub fn size(&self) -> usize {
        self.b.len()
    }
    fn bad() -> UsdError {
        damaged("ccusd.damaged.value", &json!({}))
    }
    pub fn seek(&mut self, p: i64) -> Result<(), UsdError> {
        if p < 0 || p as usize > self.b.len() {
            return Err(Self::bad());
        }
        self.pos = p as usize;
        Ok(())
    }
    pub fn need(&self, n: usize) -> Result<(), UsdError> {
        if self.pos.checked_add(n).is_none_or(|end| end > self.b.len()) {
            return Err(Self::bad());
        }
        Ok(())
    }
    pub fn u8(&mut self) -> Result<u8, UsdError> {
        self.need(1)?;
        let v = self.b[self.pos];
        self.pos += 1;
        Ok(v)
    }
    pub fn i8(&mut self) -> Result<i8, UsdError> {
        Ok(self.u8()? as i8)
    }
    pub fn u16(&mut self) -> Result<u16, UsdError> {
        self.need(2)?;
        let v = u16::from_le_bytes([self.b[self.pos], self.b[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }
    pub fn i16(&mut self) -> Result<i16, UsdError> {
        Ok(self.u16()? as i16)
    }
    pub fn u32(&mut self) -> Result<u32, UsdError> {
        self.need(4)?;
        let p = self.pos;
        let v = u32::from_le_bytes([self.b[p], self.b[p + 1], self.b[p + 2], self.b[p + 3]]);
        self.pos += 4;
        Ok(v)
    }
    pub fn i32(&mut self) -> Result<i32, UsdError> {
        Ok(self.u32()? as i32)
    }
    pub fn f32(&mut self) -> Result<f32, UsdError> {
        Ok(f32::from_bits(self.u32()?))
    }
    pub fn f64(&mut self) -> Result<f64, UsdError> {
        self.need(8)?;
        let p = self.pos;
        let mut a = [0u8; 8];
        a.copy_from_slice(&self.b[p..p + 8]);
        self.pos += 8;
        Ok(f64::from_le_bytes(a))
    }
    /// A 64-bit count or offset: must fit a safe integer.
    pub fn u64(&mut self) -> Result<u64, UsdError> {
        self.need(8)?;
        let p = self.pos;
        let lo = u32::from_le_bytes([self.b[p], self.b[p + 1], self.b[p + 2], self.b[p + 3]]) as u64;
        let hi = u32::from_le_bytes([self.b[p + 4], self.b[p + 5], self.b[p + 6], self.b[p + 7]]) as u64;
        self.pos += 8;
        if hi >= 0x200000 {
            return Err(Self::bad());
        }
        Ok(hi * 4294967296 + lo)
    }
    pub fn i64(&mut self) -> Result<i64, UsdError> {
        self.need(8)?;
        let p = self.pos;
        let mut a = [0u8; 8];
        a.copy_from_slice(&self.b[p..p + 8]);
        self.pos += 8;
        let v = i64::from_le_bytes(a);
        if !(-9007199254740991..=9007199254740991).contains(&v) {
            return Err(Self::bad());
        }
        Ok(v)
    }
    /// The raw 64-bit word as a u64 (value representations).
    pub fn word(&mut self) -> Result<u64, UsdError> {
        self.need(8)?;
        let p = self.pos;
        let mut a = [0u8; 8];
        a.copy_from_slice(&self.b[p..p + 8]);
        self.pos += 8;
        Ok(u64::from_le_bytes(a))
    }
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], UsdError> {
        self.need(n)?;
        let v = &self.b[self.pos..self.pos + n];
        self.pos += n;
        Ok(v)
    }
    pub fn count(&self, n: u64) -> Result<u64, UsdError> {
        if n > self.limits.table_count {
            return Err(too_big("ccusd.too_big.count", &json!({ "n": n })));
        }
        Ok(n)
    }
    pub fn tell(&self) -> usize {
        self.pos
    }
}

/// A growing little-endian buffer with seek (for patching offsets) and alignment.
#[derive(Clone, Debug)]
pub struct ByteWriter {
    b: Vec<u8>,
    pos: usize,
    len: usize,
}

impl Default for ByteWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl ByteWriter {
    pub fn new() -> Self {
        ByteWriter { b: Vec::new(), pos: 0, len: 0 }
    }
    fn grow(&mut self, n: usize) {
        let end = self.pos.saturating_add(n);
        if end > self.b.len() {
            self.b.resize(end, 0);
        }
    }
    fn done(&mut self, n: usize) {
        self.pos += n;
        if self.pos > self.len {
            self.len = self.pos;
        }
    }
    pub fn tell(&self) -> usize {
        self.pos
    }
    pub fn seek(&mut self, p: usize) {
        self.pos = p;
    }
    pub fn align(&mut self, n: usize) -> usize {
        while n > 0 && self.pos % n != 0 {
            self.u8(0);
        }
        self.pos
    }
    pub fn u8(&mut self, v: u8) {
        self.grow(1);
        self.b[self.pos] = v;
        self.done(1);
    }
    pub fn i8(&mut self, v: i8) {
        self.u8(v as u8);
    }
    pub fn u16(&mut self, v: u16) {
        self.grow(2);
        self.b[self.pos..self.pos + 2].copy_from_slice(&v.to_le_bytes());
        self.done(2);
    }
    pub fn i16(&mut self, v: i16) {
        self.u16(v as u16);
    }
    pub fn u32(&mut self, v: u32) {
        self.grow(4);
        self.b[self.pos..self.pos + 4].copy_from_slice(&v.to_le_bytes());
        self.done(4);
    }
    pub fn i32(&mut self, v: i32) {
        self.u32(v as u32);
    }
    pub fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    pub fn f64(&mut self, v: f64) {
        self.grow(8);
        self.b[self.pos..self.pos + 8].copy_from_slice(&v.to_le_bytes());
        self.done(8);
    }
    pub fn u64(&mut self, v: u64) {
        self.grow(8);
        self.b[self.pos..self.pos + 8].copy_from_slice(&v.to_le_bytes());
        self.done(8);
    }
    pub fn i64(&mut self, v: i64) {
        self.u64(v as u64);
    }
    pub fn word(&mut self, v: u64) {
        self.u64(v);
    }
    pub fn bytes(&mut self, arr: &[u8]) {
        self.grow(arr.len());
        self.b[self.pos..self.pos + arr.len()].copy_from_slice(arr);
        self.done(arr.len());
    }
    pub fn result(&self) -> Vec<u8> {
        self.b[..self.len].to_vec()
    }
}

/// The chunk wrapper's largest input per block.
pub const CHUNK: usize = 0x7e00_0000;

fn lz4_bad() -> UsdError {
    damaged("ccusd.damaged.lz4", &json!({}))
}

/// `lz4Decompress(src, out)` → bytes written into `out`.
pub fn lz4_decompress(src: &[u8], out: &mut [u8]) -> Result<usize, UsdError> {
    let mut s = 0usize;
    let mut o = 0usize;
    let sn = src.len();
    let on = out.len();
    while s < sn {
        let token = src[s];
        s += 1;
        let mut lit = (token >> 4) as usize;
        if lit == 15 {
            loop {
                if s >= sn {
                    return Err(lz4_bad());
                }
                let b = src[s];
                s += 1;
                lit += b as usize;
                if b != 255 {
                    break;
                }
            }
        }
        if s + lit > sn || o + lit > on {
            return Err(lz4_bad());
        }
        out[o..o + lit].copy_from_slice(&src[s..s + lit]);
        s += lit;
        o += lit;
        if s >= sn {
            break;
        }
        if s + 2 > sn {
            return Err(lz4_bad());
        }
        let off = (src[s] as usize) | ((src[s + 1] as usize) << 8);
        s += 2;
        if off == 0 || off > o {
            return Err(lz4_bad());
        }
        let mut ml = (token & 15) as usize;
        if ml == 15 {
            loop {
                if s >= sn {
                    return Err(lz4_bad());
                }
                let b = src[s];
                s += 1;
                ml += b as usize;
                if b != 255 {
                    break;
                }
            }
        }
        ml += 4;
        if o + ml > on {
            return Err(lz4_bad());
        }
        let mut from = o - off;
        if off >= ml {
            out.copy_within(from..from + ml, o);
            o += ml;
        } else {
            for _ in 0..ml {
                let v = out[from];
                out[o] = v;
                o += 1;
                from += 1;
            }
        }
    }
    Ok(o)
}

fn h4(src: &[u8], i: usize) -> usize {
    let x = (src[i] as u32) | ((src[i + 1] as u32) << 8) | ((src[i + 2] as u32) << 16) | ((src[i + 3] as u32) << 24);
    (x.wrapping_mul(2654435761) >> 16) as usize
}

fn put_len(out: &mut [u8], o: &mut usize, mut len: usize) {
    while len >= 255 {
        out[*o] = 255;
        *o += 1;
        len -= 255;
    }
    out[*o] = len as u8;
    *o += 1;
}

fn emit_seq(out: &mut [u8], o: &mut usize, src: &[u8], anchor: usize, lit_end: usize, off: usize, ml: Option<usize>) {
    let lit = lit_end - anchor;
    let tok = *o;
    *o += 1;
    let ml_code = match ml {
        None => 0u8,
        Some(m) => (m - 4).min(15) as u8,
    };
    out[tok] = ((lit.min(15) as u8) << 4) | ml_code;
    if lit >= 15 {
        put_len(out, o, lit - 15);
    }
    out[*o..*o + lit].copy_from_slice(&src[anchor..lit_end]);
    *o += lit;
    if let Some(m) = ml {
        out[*o] = (off & 255) as u8;
        out[*o + 1] = ((off >> 8) & 255) as u8;
        *o += 2;
        if m - 4 >= 15 {
            put_len(out, o, m - 4 - 15);
        }
    }
}

/// `lz4Compress(src)` → a valid block (greedy matcher with a 4-byte hash).
pub fn lz4_compress(src: &[u8]) -> Vec<u8> {
    let n = src.len();
    let mut out = vec![0u8; n + n.div_ceil(255) + 16];
    let mut o = 0usize;
    let mut anchor = 0usize;
    let mut table = vec![-1i32; 1 << 16];
    let mflimit = n as i64 - 12;
    let match_end = n as i64 - 5;
    let mut i = 0i64;
    while i < mflimit {
        let h = h4(src, i as usize);
        let cand = table[h];
        table[h] = i as i32;
        let c = cand as i64;
        if cand >= 0
            && i - c < 65536
            && src[cand as usize] == src[i as usize]
            && src[cand as usize + 1] == src[i as usize + 1]
            && src[cand as usize + 2] == src[i as usize + 2]
            && src[cand as usize + 3] == src[i as usize + 3]
        {
            let mut ml = 4usize;
            while i + (ml as i64) < match_end && src[cand as usize + ml] == src[i as usize + ml] {
                ml += 1;
            }
            emit_seq(&mut out, &mut o, src, anchor, i as usize, (i - c) as usize, Some(ml));
            i += ml as i64;
            anchor = i as usize;
            if i - 2 >= 0 && i - 2 < mflimit {
                let h2 = h4(src, (i - 2) as usize);
                table[h2] = (i - 2) as i32;
            }
        } else {
            i += 1;
        }
    }
    emit_seq(&mut out, &mut o, src, anchor, n, 0, None);
    out.truncate(o);
    out
}

/// `unpackChunks(src, size)` → the unpacked bytes, or `damaged` when the data does not unpack to exactly `size`.
pub fn unpack_chunks(src: &[u8], size: usize) -> Result<Vec<u8>, UsdError> {
    let mut out = vec![0u8; size];
    if src.is_empty() {
        return Err(lz4_bad());
    }
    let n = src[0];
    let mut got = 0usize;
    if n == 0 {
        got = lz4_decompress(&src[1..], &mut out)?;
    } else {
        let mut s = 1usize;
        for _ in 0..n {
            if s + 4 > src.len() {
                return Err(lz4_bad());
            }
            let len = i32::from_le_bytes([src[s], src[s + 1], src[s + 2], src[s + 3]]);
            s += 4;
            if len < 0 || s + len as usize > src.len() {
                return Err(lz4_bad());
            }
            let len = len as usize;
            let end = size.min(got.saturating_add(CHUNK));
            if got > end {
                return Err(lz4_bad());
            }
            let w = lz4_decompress(&src[s..s + len], &mut out[got..end])?;
            got += w;
            s += len;
        }
    }
    if got != size {
        return Err(lz4_bad());
    }
    Ok(out)
}

/// `packChunks(src)`.
pub fn pack_chunks(src: &[u8]) -> Vec<u8> {
    if src.len() <= CHUNK {
        let c = lz4_compress(src);
        let mut out = vec![0u8; c.len() + 1];
        out[1..].copy_from_slice(&c);
        return out;
    }
    let mut parts: Vec<Vec<u8>> = Vec::new();
    let mut s = 0usize;
    while s < src.len() {
        let e = (s + CHUNK).min(src.len());
        parts.push(lz4_compress(&src[s..e]));
        s += CHUNK;
    }
    let total: usize = 1 + parts.iter().map(|p| 4 + p.len()).sum::<usize>();
    let mut out = vec![0u8; total];
    out[0] = parts.len() as u8;
    let mut o = 1usize;
    for p in &parts {
        out[o..o + 4].copy_from_slice(&(p.len() as i32).to_le_bytes());
        out[o + 4..o + 4 + p.len()].copy_from_slice(p);
        o += 4 + p.len();
    }
    out
}

fn encoded_size(n: usize, wide: bool) -> usize {
    if n == 0 {
        return 0;
    }
    let word = if wide { 8 } else { 4 };
    word + ((n * 2 + 7) >> 3) + n * word
}

fn unpack_into(src: &[u8], out: &mut [u8]) -> Result<usize, UsdError> {
    if src.is_empty() {
        return Err(lz4_bad());
    }
    let n = src[0];
    if n == 0 {
        return lz4_decompress(&src[1..], out);
    }
    let mut s = 1usize;
    let mut got = 0usize;
    for _ in 0..n {
        if s + 4 > src.len() {
            return Err(lz4_bad());
        }
        let len = i32::from_le_bytes([src[s], src[s + 1], src[s + 2], src[s + 3]]);
        s += 4;
        if len < 0 || s + len as usize > src.len() {
            return Err(lz4_bad());
        }
        let len = len as usize;
        let w = lz4_decompress(&src[s..s + len], &mut out[got..])?;
        got += w;
        s += len;
    }
    Ok(got)
}

fn section_bad() -> UsdError {
    damaged("ccusd.damaged.section", &json!({ "name": "integers" }))
}

/// `decodeInts(packed, n, { wide: false, unsigned })` → 32-bit values (signed, or 0..2^32-1 when `unsigned`).
pub fn decode_ints32(packed: &[u8], n: usize, unsigned: bool) -> Result<Vec<i64>, UsdError> {
    if n == 0 {
        return Ok(Vec::new());
    }
    let max = encoded_size(n, false);
    let mut buf = vec![0u8; max];
    let raw_len = unpack_into(packed, &mut buf)?;
    let raw = &buf[..raw_len];
    let codes_at = 4usize;
    let n_codes = (n * 2 + 7) >> 3;
    if raw.len() < codes_at + n_codes {
        return Err(section_bad());
    }
    let mut v = codes_at + n_codes;
    let need = |v: usize, k: usize| -> Result<(), UsdError> { if v + k > raw.len() { Err(section_bad()) } else { Ok(()) } };
    let common = i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let mut prev = 0i32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let code = (raw[codes_at + (i >> 2)] >> ((i & 3) * 2)) & 3;
        let d: i32 = match code {
            0 => common,
            1 => {
                need(v, 1)?;
                let x = raw[v] as i8 as i32;
                v += 1;
                x
            }
            2 => {
                need(v, 2)?;
                let x = i16::from_le_bytes([raw[v], raw[v + 1]]) as i32;
                v += 2;
                x
            }
            _ => {
                need(v, 4)?;
                let x = i32::from_le_bytes([raw[v], raw[v + 1], raw[v + 2], raw[v + 3]]);
                v += 4;
                x
            }
        };
        prev = prev.wrapping_add(d);
        out.push(if unsigned { (prev as u32) as i64 } else { prev as i64 });
    }
    Ok(out)
}

/// `decodeInts(packed, n, { wide: true, unsigned })` → 64-bit words (two's-complement bits; interpret signed or
/// unsigned as needed).
pub fn decode_ints64(packed: &[u8], n: usize, _unsigned: bool) -> Result<Vec<u64>, UsdError> {
    if n == 0 {
        return Ok(Vec::new());
    }
    let max = encoded_size(n, true);
    let mut buf = vec![0u8; max];
    let raw_len = unpack_into(packed, &mut buf)?;
    let raw = &buf[..raw_len];
    let codes_at = 8usize;
    let n_codes = (n * 2 + 7) >> 3;
    if raw.len() < codes_at + n_codes {
        return Err(section_bad());
    }
    let mut v = codes_at + n_codes;
    let need = |v: usize, k: usize| -> Result<(), UsdError> { if v + k > raw.len() { Err(section_bad()) } else { Ok(()) } };
    let common = i64::from_le_bytes([raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7]]);
    let mut prev = 0i64;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let code = (raw[codes_at + (i >> 2)] >> ((i & 3) * 2)) & 3;
        let d: i64 = match code {
            0 => common,
            1 => {
                need(v, 2)?;
                let x = i16::from_le_bytes([raw[v], raw[v + 1]]) as i64;
                v += 2;
                x
            }
            2 => {
                need(v, 4)?;
                let x = i32::from_le_bytes([raw[v], raw[v + 1], raw[v + 2], raw[v + 3]]) as i64;
                v += 4;
                x
            }
            _ => {
                need(v, 8)?;
                let x = i64::from_le_bytes([raw[v], raw[v + 1], raw[v + 2], raw[v + 3], raw[v + 4], raw[v + 5], raw[v + 6], raw[v + 7]]);
                v += 8;
                x
            }
        };
        prev = prev.wrapping_add(d);
        out.push(prev as u64);
    }
    Ok(out)
}

/// `encodeInts(values, { wide: false })` (values coerced to int32).
pub fn encode_ints32(values: &[i32]) -> Vec<u8> {
    let n = values.len();
    if n == 0 {
        return pack_chunks(&[]);
    }
    let mut counts: HashMap<i32, usize> = HashMap::new();
    let mut common = 0i32;
    let mut best = 0usize;
    let mut prev = 0i32;
    let mut deltas = vec![0i32; n];
    for i in 0..n {
        let x = values[i];
        let d = x.wrapping_sub(prev);
        prev = x;
        deltas[i] = d;
        let c = counts.get(&d).copied().unwrap_or(0) + 1;
        counts.insert(d, c);
        if c > best || (c == best && d > common) {
            best = c;
            common = d;
        }
    }
    let wide = false;
    let mut out = vec![0u8; encoded_size(n, wide)];
    out[0..4].copy_from_slice(&common.to_le_bytes());
    let codes_at = 4usize;
    let mut v = codes_at + ((n * 2 + 7) >> 3);
    for i in 0..n {
        let d = deltas[i];
        let code: u8;
        if d == common {
            code = 0;
        } else if (-128..=127).contains(&d) {
            code = 1;
            out[v] = d as i8 as u8;
            v += 1;
        } else if (-32768..=32767).contains(&d) {
            code = 2;
            out[v..v + 2].copy_from_slice(&(d as i16).to_le_bytes());
            v += 2;
        } else {
            code = 3;
            out[v..v + 4].copy_from_slice(&d.to_le_bytes());
            v += 4;
        }
        let ci = codes_at + (i >> 2);
        out[ci] |= code << ((i & 3) * 2);
    }
    out.truncate(v);
    pack_chunks(&out)
}

/// `encodeInts(values, { wide: true })`.
pub fn encode_ints64(values: &[i64]) -> Vec<u8> {
    let n = values.len();
    if n == 0 {
        return pack_chunks(&[]);
    }
    let mut counts: HashMap<i64, usize> = HashMap::new();
    let mut common = 0i64;
    let mut best = 0usize;
    let mut prev = 0i64;
    let mut deltas = vec![0i64; n];
    for i in 0..n {
        let x = values[i];
        let d = x.wrapping_sub(prev);
        prev = x;
        deltas[i] = d;
        let c = counts.get(&d).copied().unwrap_or(0) + 1;
        counts.insert(d, c);
        if c > best || (c == best && d > common) {
            best = c;
            common = d;
        }
    }
    let mut out = vec![0u8; encoded_size(n, true)];
    out[0..8].copy_from_slice(&common.to_le_bytes());
    let codes_at = 8usize;
    let mut v = codes_at + ((n * 2 + 7) >> 3);
    for i in 0..n {
        let d = deltas[i];
        let code: u8;
        if d == common {
            code = 0;
        } else if (-32768..=32767).contains(&d) {
            code = 1;
            out[v..v + 2].copy_from_slice(&(d as i16).to_le_bytes());
            v += 2;
        } else if (-2147483648..=2147483647).contains(&d) {
            code = 2;
            out[v..v + 4].copy_from_slice(&(d as i32).to_le_bytes());
            v += 4;
        } else {
            code = 3;
            out[v..v + 8].copy_from_slice(&d.to_le_bytes());
            v += 8;
        }
        let ci = codes_at + (i >> 2);
        out[ci] |= code << ((i & 3) * 2);
    }
    out.truncate(v);
    pack_chunks(&out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hex(a: &[u8]) -> String {
        a.iter().map(|b| format!("{b:02x}")).collect()
    }
    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap_or(0)).collect()
    }

    #[test]
    fn messages_and_errors_oracle() {
        assert_eq!(MESSAGES.len(), 45);
        assert_eq!(messages_json().as_object().map_or(0, Map::len), 45);
        assert_eq!(msg("ccusd.not_usd", &json!({})), "This is not a USD file.");
        assert_eq!(
            msg("ccusd.damaged", &json!({ "reason": msg("ccusd.damaged.section", &json!({ "name": "integers" })) })),
            "This USD file is damaged: its integers section is broken."
        );
        assert_eq!(msg("ccusd.missing", &json!({ "name": "x.usd" })), "This USD file needs another file that is not here: x.usd.");
        assert_eq!(msg("ccusd.missing", &json!({})), "This USD file needs another file that is not here: {name}.");
        assert_eq!(msg("ccusd.damaged.section", &json!({ "name": "{x}" })), "its {x} section is broken");
        assert_eq!(msg("ccusd.nope", &json!({})), "ccusd.nope");
        let e1 = damaged("ccusd.damaged.lz4", &json!({}));
        assert_eq!(e1.code, "damaged");
        assert_eq!(e1.message, "This USD file is damaged: a compressed block does not unpack.");
        let e2 = too_big("ccusd.too_big.count", &json!({ "n": 5 }));
        assert_eq!(e2.code, "too_big");
        assert_eq!(e2.message, "This USD file is larger than CadCraft reads (5 items in one table).");
        let e3 = unsupported("ccusd.unsupported.version", &json!({ "version": "8.0" }));
        assert_eq!(e3.code, "unsupported");
        assert_eq!(e3.message, "This USD file uses something CadCraft does not read yet: binary version 8.0.");
        let l = Limits::default();
        assert_eq!(l.file_bytes, 2147483648);
        assert_eq!(l.table_count, 67108864);
        assert_eq!(l.array_count, 268435456);
        assert_eq!(l.value_bytes, 1073741824);
        assert_eq!(l.depth, 64);
        assert_eq!(l.text_bytes, 1073741824);
        assert_eq!(l.specs, 16777216);
        assert_eq!(l.layers, 4096);
        assert_eq!(l.zip_entries, 100000);
        let m = limits_of(Some(&json!({ "limits": { "depth": 8, "tableCount": 10 } })));
        assert_eq!(m.table_count, 10);
        assert_eq!(m.depth, 8);
        assert_eq!(m.layers, 4096);
    }

    #[test]
    fn half_byte_and_lz4_oracle() {
        let near = |a: f64, b: f64, t: f64| assert!((a - b).abs() <= t || (a.is_nan() && b.is_nan()), "{a} vs {b}");
        near(half_to_float(0), 0.0, 0.0);
        near(half_to_float(1), 5.960464477539063e-08, 0.0);
        near(half_to_float(0x8000), 0.0, 0.0);
        near(half_to_float(0x3c00), 1.0, 0.0);
        near(half_to_float(0xbc00), -1.0, 0.0);
        near(half_to_float(0x3e00), 1.5, 0.0);
        near(half_to_float(0x7bff), 65504.0, 0.0);
        near(half_to_float(0x0001), 5.960464477539063e-08, 0.0);
        assert!(half_to_float(0x7c00).is_infinite() && half_to_float(0x7c00) > 0.0);
        assert!(half_to_float(0xfc00).is_infinite() && half_to_float(0xfc00) < 0.0);
        assert!(half_to_float(0x7e00).is_nan());
        near(half_to_float(0x3555), 0.333251953125, 0.0);
        assert_eq!(float_to_half(0.0), 0);
        assert_eq!(float_to_half(-0.0), 0x8000);
        assert_eq!(float_to_half(1.0), 0x3c00);
        assert_eq!(float_to_half(-1.0), 0xbc00);
        assert_eq!(float_to_half(1.5), 0x3e00);
        assert_eq!(float_to_half(65504.0), 0x7bff);
        assert_eq!(float_to_half(65520.0), 0x7c00);
        assert_eq!(float_to_half(0.00006103515625), 1024);
        assert_eq!(float_to_half(1e-8), 0);
        assert_eq!(float_to_half(f64::INFINITY), 0x7c00);
        assert_eq!(float_to_half(f64::NEG_INFINITY), 0xfc00);
        assert_eq!(float_to_half(f64::NAN), 0x7e00);
        assert_eq!(float_to_half(1.00048828125), 15360);
        assert_eq!(float_to_half(3.14159265358979), 16968);
        assert_eq!(float_to_half(100000.0), 0x7c00);
        // writer and reader
        let mut bw = ByteWriter::new();
        bw.u8(0x12);
        bw.i8(-2);
        bw.u16(0xabcd);
        bw.i16(-1234);
        bw.u32(0xdeadbeef);
        bw.i32(-123456789);
        bw.f32(1.5);
        bw.f64(-2.25);
        bw.u64(1234567890123);
        bw.i64(-9876543210123);
        bw.word(0xfffffffffffffff0);
        let at = bw.tell();
        bw.align(8);
        let at2 = bw.tell();
        bw.seek(0);
        bw.u8(0x34);
        bw.done(1);
        let bytes = bw.result();
        assert_eq!(at, 50);
        assert_eq!(at2, 56);
        assert_eq!(
            hex(&bytes),
            "34fecdab2efbefbeaddeeb32a4f80000c03f00000000000002c0cb04fb711f010000757d267004f7fffff0ffffffffffffff000000000000"
        );
        let mut br = ByteReader::new(&bytes);
        assert_eq!(br.u8().unwrap_or(0), 0x34);
        assert_eq!(br.i8().unwrap_or(0), -2);
        assert_eq!(br.u16().unwrap_or(0), 43981);
        assert_eq!(br.i16().unwrap_or(0), -1234);
        assert_eq!(br.u32().unwrap_or(0), 3735928559);
        assert_eq!(br.i32().unwrap_or(0), -123456789);
        assert_eq!(br.f32().unwrap_or(0.0), 1.5);
        assert_eq!(br.f64().unwrap_or(0.0), -2.25);
        assert_eq!(br.u64().unwrap_or(0), 1234567890123);
        assert_eq!(br.i64().unwrap_or(0), -9876543210123);
        assert_eq!(br.word().unwrap_or(0), 18446744073709551600);
        assert_eq!(br.pos, 50);
        assert_eq!(br.size(), 56);
        assert_eq!(ByteReader::new(&[1]).u16().err().map(|e| e.code), Some("damaged".into()));
        assert_eq!(
            ByteReader::new(&[1]).seek(5).err().map(|e| e.message),
            Some("This USD file is damaged: a value points outside the file.".into())
        );
        let lim = ByteReader::new(&[1]);
        assert_eq!(
            lim.count(1u64 << 30).err().map(|e| e.message),
            Some("This USD file is larger than CadCraft reads (1073741824 items in one table).".into())
        );
        assert_eq!(ByteReader::new(&[1, 0, 0, 0, 0, 0, 0, 0x40]).u64().err().map(|e| e.code), Some("damaged".into()));
        // lz4 and chunk wrappers
        let inputs =
            ["", "a", "hello hello hello hello", "abcabcabcabcabcabcabcabc", &"The quick brown fox jumps over the lazy dog. ".repeat(20)];
        let chex = [
            "00",
            "1061",
            "6868656c6c6f2006005068656c6c6f",
            "3c6162630300506263616263",
            "ff1e54686520717569636b2062726f776e20666f78206a756d7073206f76657220746865206c617a7920646f672e202d00ffffff4250646f672e20",
        ];
        for (k, s) in inputs.iter().enumerate() {
            let c = lz4_compress(s.as_bytes());
            assert_eq!(hex(&c), chex[k], "lz4 input {k}");
            let mut out = vec![0u8; s.len().max(1) + 10];
            let got = lz4_decompress(&c, &mut out).unwrap_or(0);
            assert_eq!(got, s.len());
            assert_eq!(&out[..got], s.as_bytes());
            let mut p = vec![0u8];
            p.extend_from_slice(&c);
            assert_eq!(hex(&pack_chunks(s.as_bytes())), hex(&p), "pack input {k}");
        }
        let mut seq = vec![0u8; 600];
        for (i, b) in seq.iter_mut().enumerate() {
            *b = ((i * 37 + (i >> 3)) & 255) as u8;
        }
        let cseq = lz4_compress(&seq);
        let shex = hex(&cseq);
        assert_eq!(&shex[..64.min(shex.len())], "f1ff3d00254a6f94b9de03294e7398bde2072c52779cc1e60b30557ba0c5ea0f");
        let pc = pack_chunks(b"hello hello hello hello");
        assert_eq!(hex(&pc), "006868656c6c6f2006005068656c6c6f");
        assert_eq!(unpack_chunks(&pc, 23).unwrap_or_default(), b"hello hello hello hello");
        assert_eq!(
            unpack_chunks(&[], 0).err().map(|e| e.message),
            Some("This USD file is damaged: a compressed block does not unpack.".into())
        );
        assert_eq!(unpack_chunks(&[0, 0], 5).err().map(|e| e.code), Some("damaged".into()));
    }

    #[test]
    fn intcode_oracle() {
        let cases: [Vec<i32>; 5] = [
            vec![],
            vec![5],
            vec![1, 2, 3, 4, 5],
            vec![10, 10, 10, 10, 10, 11, 11, 11, 200, 200, -300, -300, -300, 70000, 70000, -70000],
            vec![0, 127, 128, -128, -129, 32767, 32768, -32768, -32769, i32::MAX, i32::MIN],
        ];
        let hexes = [
            "0000",
            "00500500000000",
            "0060010000000000",
            "00f00700000000010422cc0a01bd000cfe9c12010020ddfdff",
            "00f00a0100000085cd0d007f00ffff808000000000ffffff00800080",
        ];
        for (k, vals) in cases.iter().enumerate() {
            let enc = encode_ints32(vals);
            assert_eq!(hex(&enc), hexes[k], "encode case {k}");
            let dec = decode_ints32(&enc, vals.len(), false).unwrap_or_default();
            let exp: Vec<i64> = vals.iter().map(|&v| i64::from(v)).collect();
            assert_eq!(dec, exp, "decode case {k}");
        }
        let enc = encode_ints32(&[-1, -2, 5]);
        let dec = decode_ints32(&enc, 3, true).unwrap_or_default();
        assert_eq!(dec, vec![4294967295i64, 4294967294, 5]);
        let wide_vals: Vec<i64> = vec![0, 1, 2, 40000, 40000, -50000, 5000000000, 5000000000, -9223372036854775800, 9223372036854775800];
        let we = encode_ints64(&wide_vals);
        assert_eq!(hex(&we), "0013000100f012943807010001003e9c000070a0feff50b5062a01000000080efad5feffff7ff0ff");
        let wd = decode_ints64(&we, wide_vals.len(), false).unwrap_or_default();
        let wd_signed: Vec<i64> = wd.iter().map(|&v| v as i64).collect();
        assert_eq!(wd_signed, wide_vals);
        let wd_u = decode_ints64(&we, wide_vals.len(), true).unwrap_or_default();
        assert_eq!(wd_u[5], 18446744073709501616);
        assert_eq!(wd_u[8], 9223372036854775816);
        assert_eq!(
            decode_ints32(&[], 3, false).err().map(|e| e.message),
            Some("This USD file is damaged: a compressed block does not unpack.".into())
        );
        let bad = pack_chunks(&[1, 2, 3]);
        assert_eq!(
            decode_ints32(&bad, 3, false).err().map(|e| e.message),
            Some("This USD file is damaged: its integers section is broken.".into())
        );
        assert_eq!(unhex("0010"), [0u8, 0x10]);
    }
}
