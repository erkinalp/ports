//! `exr/exr.js` writer (`writeExr`) and `exr/piz.js` `pizEncode`: one-part OpenEXR files (scanline or tiled, none /
//! rle / zips / zip / piz compression, half / float / uint channels, the standard header attributes and the caller's
//! own), with byte-exact header, block layout, RLE, predictor, ZIP (the zlib writer of `exr/zlib.js`) and PIZ (range
//! table, 2D wavelet, canonical Huffman with the run-length pseudo-symbol). Ported from
//! `modelcraft-v0.14.0/app/exr/exr.js` and `app/exr/piz.js`; `writeAttr` supports every attribute type the JS writer does
//! except `chlist` (only the writer's own channel list is written). Errors are `bad_image` with the English cc-exr text.

use std::collections::HashSet;

use serde_json::Value;

use crate::exr_util::float_to_half;
use crate::js::num_str;
use crate::pt_output::deflate_zlib;

const MAGIC: u32 = 20000630;
const PIXEL: [&str; 3] = ["uint", "half", "float"];
const COMPRESSIONS: [&str; 14] =
    ["none", "rle", "zips", "zip", "piz", "pxr24", "b44", "b44a", "dwaa", "dwab", "htj2k256", "htj2k32", "lj2k", "zstd"];
const WRITES: [&str; 5] = ["none", "rle", "zips", "zip", "piz"];
const LINE_ORDERS: [&str; 3] = ["increasing", "decreasing", "random"];

/// A writer refusal: `ExrError` with code `bad_image` and the English `ccexr.write.bad_image` sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExrWriteError {
    pub code: &'static str,
    pub message: String,
}
pub(crate) fn bad(why: &str) -> ExrWriteError {
    ExrWriteError { code: "bad_image", message: format!("This picture cannot be saved as EXR: {why}.") }
}

/// `box2i` display window (the default is derived from width/height/origin).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExrBox2i {
    pub x_min: i32,
    pub y_min: i32,
    pub x_max: i32,
    pub y_max: i32,
}
/// `img.origin` (the data window's top-left).
#[derive(Clone, Copy, Debug, Default)]
pub struct ExrOrigin {
    pub x: f64,
    pub y: f64,
}
/// `img.tiles` (the writer floors both sizes with `| 0`).
#[derive(Clone, Copy, Debug)]
pub struct ExrTilesIn {
    pub x_size: f64,
    pub y_size: f64,
}
/// One channel of the image: its name, type (`half` default, `float`, `uint`), samples row-major top to bottom, and
/// `pLinear`.
pub struct ExrChannel<'a> {
    pub name: &'a str,
    pub ty: Option<&'a str>,
    pub data: &'a [f64],
    pub p_linear: bool,
}
/// One extra header attribute (its value as JSON, read by `writeAttr`'s type rules).
pub struct ExrWriteAttr<'a> {
    pub name: &'a str,
    pub ty: &'a str,
    pub value: Value,
}
/// The `writeExr(img)` input.
pub struct ExrWriteInput<'a> {
    pub width: f64,
    pub height: f64,
    pub channels: &'a [ExrChannel<'a>],
    pub compression: Option<&'a str>,
    pub tiles: Option<ExrTilesIn>,
    pub line_order: Option<&'a str>,
    pub origin: Option<ExrOrigin>,
    pub display_window: Option<ExrBox2i>,
    pub attributes: &'a [ExrWriteAttr<'a>],
}

fn to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc().rem_euclid(4294967296.0);
    if m >= 2147483648.0 { (m - 4294967296.0) as i32 } else { m as i32 }
}
fn to_u32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    x.trunc().rem_euclid(4294967296.0) as u32
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(crate::js::truthy),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}
fn js_str(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { js_str(Some(x)) }).collect::<Vec<_>>().join(","),
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}
fn num_of(v: Option<&Value>) -> f64 {
    crate::file::to_number(v)
}

fn pixel_size(ty: &str) -> usize {
    match ty {
        "uint" | "float" => 4,
        "half" => 2,
        _ => 0,
    }
}
fn lines_per_chunk(compression: &str) -> usize {
    match compression {
        "zip" | "pxr24" => 16,
        "piz" | "b44" | "b44a" | "htj2k32" | "dwaa" => 32,
        "dwab" | "htj2k256" | "lj2k" => 256,
        _ => 1,
    }
}

struct Writer {
    b: Vec<u8>,
    pos: usize,
}
impl Writer {
    fn new(size: usize) -> Writer {
        Writer { b: vec![0u8; size.max(1)], pos: 0 }
    }
    fn room(&mut self, n: usize) {
        if self.pos + n <= self.b.len() {
            return;
        }
        let mut size = self.b.len() * 2;
        while size < self.pos + n {
            size *= 2;
        }
        self.b.resize(size, 0);
    }
    fn u8(&mut self, v: u8) {
        self.room(1);
        self.b[self.pos] = v;
        self.pos += 1;
    }
    fn i32(&mut self, v: i32) {
        self.room(4);
        self.b[self.pos..self.pos + 4].copy_from_slice(&v.to_le_bytes());
        self.pos += 4;
    }
    fn u32(&mut self, v: u32) {
        self.room(4);
        self.b[self.pos..self.pos + 4].copy_from_slice(&v.to_le_bytes());
        self.pos += 4;
    }
    fn f32(&mut self, v: f64) {
        self.room(4);
        self.b[self.pos..self.pos + 4].copy_from_slice(&(v as f32).to_le_bytes());
        self.pos += 4;
    }
    fn f64(&mut self, v: f64) {
        self.room(8);
        self.b[self.pos..self.pos + 8].copy_from_slice(&v.to_le_bytes());
        self.pos += 8;
    }
    fn u64(&mut self, v: u64) {
        let lo = (v & 0xffff_ffff) as u32;
        let hi = (v >> 32) as u32;
        self.u32(lo);
        self.u32(hi);
    }
    fn bytes(&mut self, a: &[u8]) {
        self.room(a.len());
        self.b[self.pos..self.pos + a.len()].copy_from_slice(a);
        self.pos += a.len();
    }
    fn cstr(&mut self, s: &str) {
        self.bytes(s.as_bytes());
        self.u8(0);
    }
    fn done(self) -> Vec<u8> {
        self.b[..self.pos.min(self.b.len())].to_vec()
    }
}

fn put_attr(w: &mut Writer, name: &str, ty: &str, build: impl FnOnce(&mut Writer)) {
    let mut v = Writer::new(64);
    build(&mut v);
    let data = v.done();
    w.cstr(name);
    w.cstr(ty);
    w.i32(data.len() as i32);
    w.bytes(&data);
}

fn write_attr(w: &mut Writer, name: &str, ty: &str, value: &Value) -> Result<(), ExrWriteError> {
    let mut v = Writer::new(64);
    match ty {
        "box2i" => {
            for k in ["xMin", "yMin", "xMax", "yMax"] {
                v.i32(to_i32(num_of(value.get(k))));
            }
        }
        "box2f" => {
            for k in ["xMin", "yMin", "xMax", "yMax"] {
                v.f32(num_of(value.get(k)));
            }
        }
        "chlist" => {
            if let Value::Array(a) = value {
                for c in a {
                    let cname = js_str(c.get("name"));
                    let cty = js_str(c.get("type"));
                    v.cstr(&cname);
                    v.i32(PIXEL.iter().position(|p| *p == cty).map(|i| i as i32).unwrap_or(-1));
                    v.u8(if c.get("pLinear").is_some_and(truthy) { 1 } else { 0 });
                    v.u8(0);
                    v.u8(0);
                    v.u8(0);
                    v.i32(1);
                    v.i32(1);
                }
            }
            v.u8(0);
        }
        "chromaticities" => {
            for k in ["red", "green", "blue", "white"] {
                let a = value.get(k);
                v.f32(num_of(a.and_then(|x| x.get(0))));
                v.f32(num_of(a.and_then(|x| x.get(1))));
            }
        }
        "compression" => {
            let idx = COMPRESSIONS.iter().position(|c| *c == js_str(Some(value))).map(|i| i as i32).unwrap_or(-1);
            v.u8((idx & 255) as u8);
        }
        "double" => v.f64(num_of(Some(value))),
        "envmap" => v.u8(if js_str(Some(value)) == "cube" { 1 } else { 0 }),
        "float" => v.f32(num_of(Some(value))),
        "int" => v.i32(to_i32(num_of(Some(value)))),
        "lineOrder" => {
            let idx = LINE_ORDERS.iter().position(|s| *s == js_str(Some(value))).map(|i| i as i32).unwrap_or(-1);
            v.u8((idx & 255) as u8);
        }
        "m33f" | "m44f" | "floatvector" | "v2f" | "v3f" => {
            if let Value::Array(a) = value {
                for x in a {
                    v.f32(num_of(Some(x)));
                }
            }
        }
        "v2i" | "v3i" => {
            if let Value::Array(a) = value {
                for x in a {
                    v.i32(to_i32(num_of(Some(x))));
                }
            }
        }
        "v2d" | "v3d" => {
            if let Value::Array(a) = value {
                for x in a {
                    v.f64(num_of(Some(x)));
                }
            }
        }
        "rational" => {
            v.i32(to_i32(num_of(value.get(0))));
            v.u32(to_u32(num_of(value.get(1))));
        }
        "string" => v.bytes(js_str(Some(value)).as_bytes()),
        "stringvector" => {
            if let Value::Array(a) = value {
                for s in a {
                    let b = js_str(Some(s));
                    v.i32(b.len() as i32);
                    v.bytes(b.as_bytes());
                }
            }
        }
        "tiledesc" => {
            v.u32(to_u32(num_of(value.get("xSize"))));
            v.u32(to_u32(num_of(value.get("ySize"))));
            v.u8(0);
        }
        "timecode" => {
            v.u32(to_u32(num_of(value.get(0))));
            v.u32(to_u32(num_of(value.get(1))));
        }
        _ => return Err(bad(&format!("attribute type {ty}"))),
    }
    let data = v.done();
    w.cstr(name);
    w.cstr(ty);
    w.i32(data.len() as i32);
    w.bytes(&data);
    Ok(())
}

fn apply_predictor(src: &[u8]) -> Vec<u8> {
    let n = src.len();
    let mut t = vec![0u8; n];
    let half = (n + 1) >> 1;
    let mut i = 0usize;
    let mut a = 0usize;
    let mut b = half;
    while i < n {
        t[a] = src[i];
        a += 1;
        i += 1;
        if i < n {
            t[b] = src[i];
            b += 1;
            i += 1;
        }
    }
    if n > 0 {
        let mut p = t[0];
        for k in 1..n {
            let cur = t[k];
            let d = ((u16::from(cur) + 384 - u16::from(p)) & 255) as u8;
            p = cur;
            t[k] = d;
        }
    }
    t
}

fn rle_encode(src: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let n = src.len();
    let mut runs = 0usize;
    let mut rune = 1usize;
    while runs < n {
        let mut count = 0usize;
        while rune < n && src[runs] == src[rune] && count < 127 {
            rune += 1;
            count += 1;
        }
        if count >= 2 {
            out.push(count as u8);
            out.push(src[runs]);
            runs = rune;
        } else {
            count += 1;
            while rune < n
                && ((rune + 1 >= n || src[rune] != src[rune + 1]) || (rune + 2 >= n || src[rune + 1] != src[rune + 2]))
                && count < 127
            {
                count += 1;
                rune += 1;
            }
            out.push(((256usize.wrapping_sub(count)) & 255) as u8);
            while runs < rune {
                out.push(src[runs]);
                runs += 1;
            }
        }
        rune += 1;
    }
    out
}

// ---- PIZ encode (piz.js) ----

const USHORT_RANGE: usize = 65536;
const BITMAP_SIZE: usize = 8192;
const HUF_ENCSIZE: usize = USHORT_RANGE + 1;
const SHORT_ZEROCODE_RUN: i32 = 59;
const LONG_ZEROCODE_RUN: i32 = 63;
const SHORTEST_LONG_RUN: i32 = 6;
const LONGEST_LONG_RUN: i32 = 261;
const MAX_LEN: i32 = 52;

/// One channel plane as PIZ sees it: `data` holds `nx × ny × w` 16-bit words in file order, `w` = 1 for half, 2 for
/// float/uint.
#[derive(Clone, Debug)]
pub struct PizPlane {
    pub data: Vec<u16>,
    pub nx: usize,
    pub ny: usize,
    pub w: usize,
}

fn s16(v: u16) -> i32 {
    (((v as u32) << 16) as i32) >> 16
}
fn wenc14(a: u16, b: u16) -> (u16, u16) {
    let a = s16(a);
    let b = s16(b);
    ((((a + b) >> 1) & 0xffff) as u16, ((a - b) & 0xffff) as u16)
}
fn wenc16(a: u16, b: u16) -> (u16, u16) {
    let ao = ((a as i32) + 0x8000) & 0xffff;
    let mut m = (ao + b as i32) >> 1;
    let d = ao - b as i32;
    if d < 0 {
        m = (m + 0x8000) & 0xffff;
    }
    (m as u16, (d & 0xffff) as u16)
}

fn wav2d_encode(a: &mut [u16], base: usize, nx: usize, ox: usize, ny: usize, oy: usize, mx: u32) {
    let w14 = mx < (1 << 14);
    let enc = |x: u16, y: u16| if w14 { wenc14(x, y) } else { wenc16(x, y) };
    let n = nx.min(ny);
    let mut p = 1usize;
    let mut p2 = 2usize;
    while p2 <= n {
        let oy1 = oy * p;
        let oy2 = oy * p2;
        let ox1 = ox * p;
        let ox2 = ox * p2;
        let ey = base + oy * (ny - p2);
        let mut py = base;
        while py <= ey {
            let mut px = py;
            let ex = py + ox * (nx - p2);
            while px <= ex {
                let p01 = px + ox1;
                let p10 = px + oy1;
                let p11 = p10 + ox1;
                let (i00, i01) = enc(a[px], a[p01]);
                let (i10, i11) = enc(a[p10], a[p11]);
                let (r00, r10) = enc(i00, i10);
                let (r01, r11) = enc(i01, i11);
                a[px] = r00;
                a[p10] = r10;
                a[p01] = r01;
                a[p11] = r11;
                px += ox2;
            }
            if (nx & p) != 0 {
                let p10 = px + oy1;
                let (l, h) = enc(a[px], a[p10]);
                a[px] = l;
                a[p10] = h;
            }
            py += oy2;
        }
        if (ny & p) != 0 {
            let mut px = py;
            let ex = py + ox * (nx - p2);
            while px <= ex {
                let p01 = px + ox1;
                let (l, h) = enc(a[px], a[p01]);
                a[px] = l;
                a[p01] = h;
                px += ox2;
            }
        }
        p = p2;
        p2 <<= 1;
    }
}

fn canonical(lengths: &[u8], im: usize, i_max: usize) -> Vec<f64> {
    let mut n = vec![0i64; 59];
    for i in im..=i_max {
        let l = lengths[i] as usize;
        if l < n.len() {
            n[l] += 1;
        }
    }
    let mut c: i64 = 0;
    for i in (1..=58).rev() {
        let cnt = if i <= MAX_LEN as usize { n[i] } else { 0 };
        let nc = (c + cnt) / 2;
        n[i] = c;
        c = nc;
    }
    let mut codes = vec![0.0f64; HUF_ENCSIZE];
    for i in im..=i_max {
        let l = lengths[i] as usize;
        if l > 0 && l < n.len() {
            codes[i] = n[l] as f64;
            n[l] += 1;
        }
    }
    codes
}

fn build_lengths(freq: &[f64], im: usize, i_max: usize) -> Vec<u8> {
    let syms: Vec<usize> = (im..=i_max).filter(|&i| freq[i] != 0.0).collect();
    let mut lengths = vec![0u8; HUF_ENCSIZE];
    if syms.len() == 1 {
        lengths[syms[0]] = 1;
        return lengths;
    }
    let n = syms.len();
    let mut w = vec![0.0f64; 2 * n];
    let mut parent = vec![-1i32; 2 * n];
    let mut heap: Vec<usize> = Vec::new();
    let less = |w: &[f64], a: usize, b: usize| w[a] < w[b] || (w[a] == w[b] && a < b);
    let push = |heap: &mut Vec<usize>, w: &[f64], x: usize| {
        heap.push(x);
        let mut i = heap.len() - 1;
        while i > 0 {
            let p = (i - 1) >> 1;
            if !less(w, heap[i], heap[p]) {
                break;
            }
            heap.swap(i, p);
            i = p;
        }
    };
    let pop = |heap: &mut Vec<usize>, w: &[f64]| -> usize {
        let top = heap[0];
        let last = heap.pop().unwrap_or(top);
        if !heap.is_empty() {
            heap[0] = last;
            let mut i = 0usize;
            loop {
                let l = 2 * i + 1;
                let r = l + 1;
                let mut m = i;
                if l < heap.len() && less(w, heap[l], heap[m]) {
                    m = l;
                }
                if r < heap.len() && less(w, heap[r], heap[m]) {
                    m = r;
                }
                if m == i {
                    break;
                }
                heap.swap(i, m);
                i = m;
            }
        }
        top
    };
    for k in 0..n {
        w[k] = freq[syms[k]];
        push(&mut heap, &w, k);
    }
    let mut next = n;
    while heap.len() > 1 {
        let a = pop(&mut heap, &w);
        let b = pop(&mut heap, &w);
        w[next] = w[a] + w[b];
        parent[a] = next as i32;
        parent[b] = next as i32;
        push(&mut heap, &w, next);
        next += 1;
    }
    let mut depth = vec![0u8; 2 * n];
    if next >= 2 {
        for k in (0..=next - 2).rev() {
            let pk = parent[k];
            if pk >= 0 {
                depth[k] = depth[pk as usize].wrapping_add(1);
            }
        }
    }
    for k in 0..n {
        lengths[syms[k]] = depth[k];
    }
    lengths
}

struct Bits {
    b: Vec<u8>,
    pos: usize,
    acc: u32,
    n: i32,
    total: f64,
}
impl Bits {
    fn new(size: usize) -> Bits {
        Bits { b: vec![0u8; size], pos: 0, acc: 0, n: 0, total: 0.0 }
    }
    fn put(&mut self, mut v: f64, mut nb: i32) {
        while nb > 24 {
            let hi_bits = nb - 24;
            let hi = (v / 16777216.0).floor();
            self.put(hi, hi_bits);
            v %= 16777216.0;
            nb = 24;
        }
        let vi = to_i32(v) as u32;
        let shifted = self.acc.wrapping_shl(nb as u32);
        self.acc = (shifted | vi) as u32;
        self.n += nb;
        self.total += f64::from(nb);
        while self.n >= 8 {
            if self.pos >= self.b.len() {
                let new_len = self.b.len() * 2 + 64;
                self.b.resize(new_len, 0);
            }
            self.n -= 8;
            let byte = ((self.acc >> self.n) & 255) as u8;
            self.b[self.pos] = byte;
            self.pos += 1;
            let mask: u32 = if self.n >= 32 { u32::MAX } else { (1u32 << self.n) - 1 };
            self.acc &= mask;
        }
    }
    fn flush(&mut self) -> Vec<u8> {
        if self.n > 0 {
            if self.pos >= self.b.len() {
                self.b.resize(self.b.len() + 1, 0);
            }
            let byte = ((self.acc.wrapping_shl((8 - self.n) as u32)) & 255) as u8;
            self.b[self.pos] = byte;
            self.pos += 1;
            self.acc = 0;
            self.n = 0;
        }
        self.b[..self.pos].to_vec()
    }
}

fn huf_encode(raw: &[u16]) -> Option<Vec<u8>> {
    let ni = raw.len();
    if ni == 0 {
        return Some(Vec::new());
    }
    let mut freq = vec![0.0f64; HUF_ENCSIZE];
    for &v in raw {
        freq[v as usize] += 1.0;
    }
    let mut im = 0usize;
    while im < HUF_ENCSIZE && freq[im] == 0.0 {
        im += 1;
    }
    let mut i_max = 65535usize;
    while i_max > 0 && freq[i_max] == 0.0 {
        i_max -= 1;
    }
    i_max += 1;
    freq[i_max] = 1.0;
    let lengths = build_lengths(&freq, im, i_max);
    for i in im..=i_max {
        if i32::from(lengths[i]) > MAX_LEN {
            return None;
        }
    }
    let codes = canonical(&lengths, im, i_max);
    let mut table = Bits::new(1024);
    let mut i = im;
    while i <= i_max {
        let l = lengths[i];
        if l == 0 {
            let mut run = 1i32;
            while i < i_max && run < LONGEST_LONG_RUN && lengths[i + 1] == 0 {
                i += 1;
                run += 1;
            }
            if run >= 2 {
                if run >= SHORTEST_LONG_RUN {
                    table.put(f64::from(LONG_ZEROCODE_RUN), 6);
                    table.put(f64::from(run - SHORTEST_LONG_RUN), 8);
                } else {
                    table.put(f64::from(SHORT_ZEROCODE_RUN + run - 2), 6);
                }
                i += 1;
                continue;
            }
        }
        table.put(f64::from(l), 6);
        i += 1;
    }
    let table_bytes = table.flush();
    let mut data = Bits::new(ni);
    let rl = i32::from(lengths[i_max]);
    let rc = codes[i_max];
    let send = |data: &mut Bits, s: usize, cs: i32| {
        let l = i32::from(lengths[s]);
        if l + rl + 8 < l * cs {
            data.put(codes[s], l);
            data.put(rc, rl);
            data.put(f64::from(cs), 8);
        } else {
            for _ in 0..=cs {
                data.put(codes[s], l);
            }
        }
    };
    let mut s = raw[0] as usize;
    let mut cs = 0i32;
    for &nv in &raw[1..] {
        let ns = nv as usize;
        if cs == 255 || s != ns {
            send(&mut data, s, cs);
            cs = 0;
            s = ns;
        } else {
            cs += 1;
        }
    }
    send(&mut data, s, cs);
    let n_bits = data.total;
    let data_bytes = data.flush();
    if n_bits > 4294967295.0 {
        return None;
    }
    let mut out = vec![0u8; 20 + table_bytes.len() + data_bytes.len()];
    out[0..4].copy_from_slice(&(im as u32).to_le_bytes());
    out[4..8].copy_from_slice(&(i_max as u32).to_le_bytes());
    out[8..12].copy_from_slice(&(table_bytes.len() as u32).to_le_bytes());
    out[12..16].copy_from_slice(&to_u32(n_bits).to_le_bytes());
    out[16..20].copy_from_slice(&0u32.to_le_bytes());
    out[20..20 + table_bytes.len()].copy_from_slice(&table_bytes);
    out[20 + table_bytes.len()..].copy_from_slice(&data_bytes);
    Some(out)
}

/// `pizEncode(planes)`: the PIZ block bytes, or None when the data does not fit the coder.
pub fn piz_encode(planes: &[PizPlane]) -> Option<Vec<u8>> {
    let total: usize = planes.iter().map(|p| p.data.len()).sum();
    let mut all = vec![0u16; total];
    let mut off = 0usize;
    for p in planes {
        all[off..off + p.data.len()].copy_from_slice(&p.data);
        off += p.data.len();
    }
    let mut bitmap = vec![0u8; BITMAP_SIZE];
    for &v in &all {
        bitmap[(v >> 3) as usize] |= 1 << (v & 7);
    }
    bitmap[0] &= !1;
    let mut min_nz = BITMAP_SIZE - 1;
    let mut max_nz = 0usize;
    for (i, &b) in bitmap.iter().enumerate() {
        if b != 0 {
            if min_nz > i {
                min_nz = i;
            }
            if max_nz < i {
                max_nz = i;
            }
        }
    }
    let mut lut = vec![0u16; USHORT_RANGE];
    let mut k = 0u32;
    for i in 0..USHORT_RANGE {
        if i == 0 || (bitmap[i >> 3] & (1 << (i & 7))) != 0 {
            lut[i] = k as u16;
            k += 1;
        } else {
            lut[i] = 0;
        }
    }
    let max_value = k - 1;
    for v in all.iter_mut() {
        *v = lut[*v as usize];
    }
    let mut off = 0usize;
    for p in planes {
        for j in 0..p.w {
            wav2d_encode(&mut all, off + j, p.nx, p.w, p.ny, p.w * p.nx, max_value);
        }
        off += p.data.len();
    }
    let huf = huf_encode(&all)?;
    let bm = if min_nz <= max_nz { max_nz - min_nz + 1 } else { 0 };
    let mut out = vec![0u8; 4 + bm + 4 + huf.len()];
    out[0..2].copy_from_slice(&(min_nz as u16).to_le_bytes());
    out[2..4].copy_from_slice(&(max_nz as u16).to_le_bytes());
    if bm > 0 {
        out[4..4 + bm].copy_from_slice(&bitmap[min_nz..=max_nz]);
    }
    out[4 + bm..8 + bm].copy_from_slice(&(huf.len() as u32).to_le_bytes());
    out[8 + bm..].copy_from_slice(&huf);
    Some(out)
}

// ---- writeExr ----

struct Row {
    ci: usize,
    y: usize,
    n: usize,
    at: usize,
}
struct Block {
    head: Vec<i32>,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
}

fn block_rows(chans: &[&ExrChannel], y0: usize, y1: usize, x0: usize, x1: usize) -> (Vec<Row>, usize) {
    let mut rows: Vec<Row> = Vec::new();
    let mut bytes = 0usize;
    if x1 < x0 {
        return (rows, bytes);
    }
    let n = x1 - x0 + 1;
    for y in y0..=y1 {
        for (ci, c) in chans.iter().enumerate() {
            let size = pixel_size(c.ty.unwrap_or("half"));
            rows.push(Row { ci, y, n, at: bytes });
            bytes += n * size;
        }
    }
    (rows, bytes)
}

/// `writeExr(img)`: one-part OpenEXR bytes.
pub fn write_exr(img: &ExrWriteInput) -> Result<Vec<u8>, ExrWriteError> {
    let width = to_i32(img.width);
    let height = to_i32(img.height);
    if !(width >= 1 && height >= 1) || (width as f64) != img.width || (height as f64) != img.height {
        return Err(bad(&format!("size {} × {}", num_str(img.width), num_str(img.height))));
    }
    let compression = img.compression.unwrap_or("zip");
    if !WRITES.contains(&compression) {
        return Err(bad(&format!("compression {compression}")));
    }
    let line_order = img.line_order.unwrap_or("increasing");
    if line_order != "increasing" && line_order != "decreasing" {
        return Err(bad(&format!("line order {line_order}")));
    }
    if img.channels.is_empty() {
        return Err(bad("no channels"));
    }
    let samples = (width as i64) * (height as i64);
    let mut seen: HashSet<&str> = HashSet::new();
    for c in img.channels {
        let name = c.name;
        if name.is_empty() || name.as_bytes().len() > 255 || name.contains('\0') {
            return Err(bad(&format!("channel name \"{name}\"")));
        }
        if !seen.insert(name) {
            return Err(bad(&format!("channel \"{name}\" twice")));
        }
        let ty = c.ty.unwrap_or("half");
        if pixel_size(ty) == 0 {
            return Err(bad(&format!("channel type {ty}")));
        }
        if c.data.len() as i64 != samples {
            return Err(bad(&format!("channel \"{name}\" has {} samples", c.data.len())));
        }
    }
    let mut chans: Vec<&ExrChannel> = img.channels.iter().collect();
    chans.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    let ox = img.origin.map(|o| o.x).unwrap_or(0.0);
    let oy = img.origin.map(|o| o.y).unwrap_or(0.0);
    let dw = ExrBox2i {
        x_min: to_i32(ox),
        y_min: to_i32(oy),
        x_max: to_i32(ox + f64::from(width) - 1.0),
        y_max: to_i32(oy + f64::from(height) - 1.0),
    };
    let tiles = match img.tiles {
        Some(t) => {
            let xs = to_i32(t.x_size);
            let ys = to_i32(t.y_size);
            if !(xs >= 1 && ys >= 1) {
                return Err(bad("tile size"));
            }
            Some((xs, ys))
        }
        None => None,
    };
    let long_names = chans.iter().any(|c| c.name.as_bytes().len() > 31) || img.attributes.iter().any(|a| a.name.as_bytes().len() > 31);
    let mut w = Writer::new(1 << 20);
    w.u32(MAGIC);
    w.u32(2 | (if tiles.is_some() { 0x200 } else { 0 }) | (if long_names { 0x400 } else { 0 }));
    put_attr(&mut w, "channels", "chlist", |v| {
        for c in &chans {
            v.cstr(c.name);
            let ty = c.ty.unwrap_or("half");
            v.i32(PIXEL.iter().position(|p| *p == ty).map(|i| i as i32).unwrap_or(-1));
            v.u8(if c.p_linear { 1 } else { 0 });
            v.u8(0);
            v.u8(0);
            v.u8(0);
            v.i32(1);
            v.i32(1);
        }
        v.u8(0);
    });
    put_attr(&mut w, "compression", "compression", |v| {
        let idx = COMPRESSIONS.iter().position(|c| *c == compression).map(|i| i as i32).unwrap_or(-1);
        v.u8((idx & 255) as u8);
    });
    put_attr(&mut w, "dataWindow", "box2i", |v| {
        for x in [dw.x_min, dw.y_min, dw.x_max, dw.y_max] {
            v.i32(x);
        }
    });
    let dsp = img.display_window.unwrap_or(dw);
    put_attr(&mut w, "displayWindow", "box2i", |v| {
        for x in [dsp.x_min, dsp.y_min, dsp.x_max, dsp.y_max] {
            v.i32(x);
        }
    });
    put_attr(&mut w, "lineOrder", "lineOrder", |v| {
        let idx = LINE_ORDERS.iter().position(|s| *s == line_order).map(|i| i as i32).unwrap_or(-1);
        v.u8((idx & 255) as u8);
    });
    put_attr(&mut w, "pixelAspectRatio", "float", |v| v.f32(1.0));
    put_attr(&mut w, "screenWindowCenter", "v2f", |v| {
        v.f32(0.0);
        v.f32(0.0);
    });
    put_attr(&mut w, "screenWindowWidth", "float", |v| v.f32(1.0));
    if let Some((xs, ys)) = tiles {
        put_attr(&mut w, "tiles", "tiledesc", |v| {
            v.u32(xs as u32);
            v.u32(ys as u32);
            v.u8(0);
        });
    }
    for a in img.attributes {
        if [
            "channels",
            "compression",
            "dataWindow",
            "displayWindow",
            "lineOrder",
            "pixelAspectRatio",
            "screenWindowCenter",
            "screenWindowWidth",
            "tiles",
        ]
        .contains(&a.name)
        {
            continue;
        }
        write_attr(&mut w, a.name, a.ty, &a.value)?;
    }
    w.u8(0);

    let wu = width as usize;
    let hu = height as usize;
    let mut blocks: Vec<Block> = Vec::new();
    if let Some((xs, ys)) = tiles {
        let xsu = xs as usize;
        let ysu = ys as usize;
        let tx_count = wu.div_ceil(xsu);
        let ty_count = hu.div_ceil(ysu);
        for ty in 0..ty_count {
            for tx in 0..tx_count {
                blocks.push(Block {
                    head: vec![tx as i32, ty as i32, 0, 0],
                    x0: tx * xsu,
                    x1: wu.min((tx + 1) * xsu) - 1,
                    y0: ty * ysu,
                    y1: hu.min((ty + 1) * ysu) - 1,
                });
            }
        }
    } else {
        let lpc = lines_per_chunk(compression);
        let mut y = 0usize;
        while y < hu {
            blocks.push(Block { head: vec![to_i32(oy + y as f64)], x0: 0, x1: wu - 1, y0: y, y1: (y + lpc - 1).min(hu - 1) });
            y += lpc;
        }
    }
    let table_at = w.pos;
    for _ in 0..blocks.len() {
        w.u64(0);
    }
    let order: Vec<usize> =
        if line_order == "decreasing" && tiles.is_none() { (0..blocks.len()).rev().collect() } else { (0..blocks.len()).collect() };
    let mut offs = vec![0u64; blocks.len()];
    for &bi in &order {
        let b = &blocks[bi];
        let (rows, layout_bytes) = block_rows(&chans, b.y0, b.y1, b.x0, b.x1);
        let mut raw = vec![0u8; layout_bytes];
        for row in &rows {
            let c = chans[row.ci];
            let ty = c.ty.unwrap_or("half");
            let base = row.y * wu + b.x0;
            match ty {
                "half" => {
                    for i in 0..row.n {
                        let h = float_to_half(c.data[base + i]);
                        let at = row.at + i * 2;
                        raw[at..at + 2].copy_from_slice(&h.to_le_bytes());
                    }
                }
                "float" => {
                    for i in 0..row.n {
                        let x = c.data[base + i] as f32;
                        let at = row.at + i * 4;
                        raw[at..at + 4].copy_from_slice(&x.to_le_bytes());
                    }
                }
                _ => {
                    for i in 0..row.n {
                        let x = to_u32(c.data[base + i]);
                        let at = row.at + i * 4;
                        raw[at..at + 4].copy_from_slice(&x.to_le_bytes());
                    }
                }
            }
        }
        let data: Vec<u8> = match compression {
            "rle" => rle_encode(&apply_predictor(&raw)),
            "zip" | "zips" => deflate_zlib(&apply_predictor(&raw), 1),
            "piz" => {
                let mut plane_rows: Vec<Vec<&Row>> = vec![Vec::new(); chans.len()];
                let mut plane_nx = vec![0usize; chans.len()];
                for row in &rows {
                    plane_rows[row.ci].push(row);
                    plane_nx[row.ci] = row.n;
                }
                let mut planes: Vec<PizPlane> = Vec::with_capacity(chans.len());
                for (ci, c) in chans.iter().enumerate() {
                    let ty = c.ty.unwrap_or("half");
                    let pw = pixel_size(ty) / 2;
                    let nx = plane_nx[ci];
                    let ny = plane_rows[ci].len();
                    let mut pdata = vec![0u16; nx * ny * pw];
                    for (r, row) in plane_rows[ci].iter().enumerate() {
                        let words = nx * pw;
                        for k in 0..words {
                            let at = row.at + k * 2;
                            let lo = u16::from(raw[at]);
                            let hi = u16::from(raw[at + 1]);
                            pdata[r * words + k] = lo | (hi << 8);
                        }
                    }
                    planes.push(PizPlane { data: pdata, nx, ny, w: pw });
                }
                match piz_encode(&planes) {
                    Some(p) => p,
                    None => raw.clone(),
                }
            }
            _ => raw.clone(),
        };
        let data = if data.len() >= raw.len() { raw } else { data };
        offs[bi] = w.pos as u64;
        for &h in &b.head {
            w.i32(h);
        }
        w.i32(data.len() as i32);
        w.bytes(&data);
    }
    let end = w.pos;
    w.pos = table_at;
    for &o in &offs {
        w.u64(o);
    }
    w.pos = end;
    Ok(w.done())
}
