//! render/pt-output.js — saving a path-traced picture (0.7 RN.9; RENDER-SPEC § 7). No DOM: bytes in, bytes out. Ported
//! from `modelcraft-v0.14.0/app/render/pt-output.js`: the RGB PNG writer (8 / 16 bits, one IDAT with the fixed-Huffman
//! deflate of `exr/zlib.js` at level 6), the EXR channel list for scene-referred layers, the stored ZIP reader/writer
//! (`webm.js` crc32 / zipStored), groupChannel and readRenderFile (with the EXR reader passed in, as JS does). The
//! EXR writer itself (`exrBytes`, which calls `exr/exr.js` writeExr) and `writeRenderFile` are deferred to the EXR slice.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::js::{max, min, round, truthy};
use crate::pt_spec::{ELEMENTS, GUIDE_COUNT, MAX_GROUPS};

pub const RENDER_FORMAT: &str = "cadcraft-render";
pub const RENDER_VERSION: f64 = 1.0;
pub const MAX_RENDER_PIXELS: f64 = (8192 * 8192) as f64;
/// ACEScg chromaticities (red, green, blue, white as xy pairs).
pub const ACESCG_RED: [f64; 2] = [0.713, 0.293];
pub const ACESCG_GREEN: [f64; 2] = [0.165, 0.83];
pub const ACESCG_BLUE: [f64; 2] = [0.128, 0.044];
pub const ACESCG_WHITE: [f64; 2] = [0.32168, 0.33767];

// ---- CRC-32 (webm.js) ----
fn crc_table() -> &'static [u32; 256] {
    static T: OnceLock<[u32; 256]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, slot) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    })
}
/// `crc32(bytes)`.
pub fn crc32(b: &[u8]) -> u32 {
    let t = crc_table();
    let mut c = 0xffffffffu32;
    for &x in b {
        c = t[((c ^ x as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffffffff
}

// ---- zlib deflate (exr/zlib.js: fixed Huffman codes + LZ77, level 0 stored) ----
const LEN_BASE: [u32; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u32; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385,
    24577,
];
const DIST_EXTRA: [u32; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// `adler32(b)`.
pub fn adler32(b: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut s = 0u32;
    let mut i = 0usize;
    while i < b.len() {
        let stop = b.len().min(i + 5552);
        while i < stop {
            a += b[i] as u32;
            s += a;
            i += 1;
        }
        a %= 65521;
        s %= 65521;
    }
    (s << 16) | a
}

struct BitOut {
    b: Vec<u8>,
    acc: u32,
    n: u32,
}
impl BitOut {
    fn new(size: usize) -> BitOut {
        BitOut { b: Vec::with_capacity(size.max(64)), acc: 0, n: 0 }
    }
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= v.wrapping_shl(self.n);
        self.n += n;
        while self.n >= 8 {
            self.b.push((self.acc & 255) as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// a Huffman code, sent MSB first
    fn code(&mut self, c: u32, len: u32) {
        let mut r = 0u32;
        for k in 0..len {
            r |= ((c >> k) & 1) << (len - 1 - k);
        }
        self.put(r, len);
    }
    fn align(&mut self) {
        if self.n != 0 {
            self.b.push((self.acc & 255) as u8);
            self.acc = 0;
            self.n = 0;
        }
    }
}
fn fixed_lit(o: &mut BitOut, sym: u32) {
    if sym < 144 {
        o.code(0x30 + sym, 8);
    } else if sym < 256 {
        o.code(0x190 + sym - 144, 9);
    } else if sym < 280 {
        o.code(sym - 256, 7);
    } else {
        o.code(0xc0 + sym - 280, 8);
    }
}
fn len_code(len: u32) -> usize {
    let mut i = 28usize;
    while LEN_BASE[i] > len {
        i -= 1;
    }
    i
}
fn dist_code(d: u32) -> usize {
    let mut i = 29usize;
    while DIST_BASE[i] > d {
        i -= 1;
    }
    i
}
/// `deflateZlib(src, {level})`: zlib header, deflate blocks, Adler-32. level 0 (or empty input) stores blocks;
/// otherwise one final fixed-Huffman block with LZ77 hash chains.
pub fn deflate_zlib(src: &[u8], level: u32) -> Vec<u8> {
    let mut o = BitOut::new(src.len() + (src.len() >> 3) + 64);
    o.put(0x78, 8);
    o.put(0x01, 8);
    if level == 0 || src.is_empty() {
        let mut p = 0usize;
        loop {
            let n = 65535usize.min(src.len() - p);
            o.put(u32::from(p + n >= src.len()), 1);
            o.put(0, 2);
            o.align();
            o.b.push((n & 255) as u8);
            o.b.push(((n >> 8) & 255) as u8);
            o.b.push(((!n) & 255) as u8);
            o.b.push((((!n) >> 8) & 255) as u8);
            o.b.extend_from_slice(&src[p..p + n]);
            p += n;
            if p >= src.len() {
                break;
            }
        }
    } else {
        o.put(1, 1); // one final block,
        o.put(1, 2); // fixed Huffman codes
        const HBITS: u32 = 15;
        let mut head = vec![-1i32; 1usize << HBITS];
        let mut prev = vec![0i32; 32768];
        let n = src.len();
        let hash = |i: usize| -> usize {
            (((src[i] as u32) << 10) ^ ((src[i + 1] as u32) << 5) ^ (src[i + 2] as u32)) as usize & ((1usize << HBITS) - 1)
        };
        let mut i = 0usize;
        while i < n {
            let mut best_len = 0usize;
            let mut best_dist = 0usize;
            if i + 2 < n {
                let h = hash(i);
                let mut cand = head[h];
                let mut chain = 48i32;
                let max_len = 258usize.min(n - i);
                while cand >= 0 && i - cand as usize <= 32768 && chain > 0 {
                    chain -= 1;
                    let c = cand as usize;
                    if i + best_len < n && src[c + best_len] == src[i + best_len] {
                        let mut l = 0usize;
                        while l < max_len && src[c + l] == src[i + l] {
                            l += 1;
                        }
                        if l > best_len {
                            best_len = l;
                            best_dist = i - c;
                            if l == max_len {
                                break;
                            }
                        }
                    }
                    cand = prev[c & 32767];
                }
                prev[i & 32767] = head[h];
                head[h] = i as i32;
            }
            if best_len >= 3 {
                let li = len_code(best_len as u32);
                fixed_lit(&mut o, 257 + li as u32);
                if LEN_EXTRA[li] != 0 {
                    o.put(best_len as u32 - LEN_BASE[li], LEN_EXTRA[li]);
                }
                let di = dist_code(best_dist as u32);
                o.code(di as u32, 5);
                if DIST_EXTRA[di] != 0 {
                    o.put(best_dist as u32 - DIST_BASE[di], DIST_EXTRA[di]);
                }
                let stop = i + best_len;
                let mut k = i + 1;
                while k < stop && k + 2 < n {
                    let h = hash(k);
                    prev[k & 32767] = head[h];
                    head[h] = k as i32;
                    k += 1;
                }
                i = stop;
            } else {
                fixed_lit(&mut o, src[i] as u32);
                i += 1;
            }
        }
        fixed_lit(&mut o, 256);
    }
    o.align();
    let a = adler32(src);
    o.b.push((a >> 24) as u8);
    o.b.push(((a >> 16) & 255) as u8);
    o.b.push(((a >> 8) & 255) as u8);
    o.b.push((a & 255) as u8);
    o.b
}

// ---- PNG (own: signature, IHDR, one IDAT, IEND; filter 0 rows) ----
fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; 12 + data.len()];
    out[0..4].copy_from_slice(&(data.len() as u32).to_be_bytes());
    out[4..8].copy_from_slice(kind);
    out[8..8 + data.len()].copy_from_slice(data);
    let c = crc32(&out[4..8 + data.len()]);
    out[8 + data.len()..12 + data.len()].copy_from_slice(&c.to_be_bytes());
    out
}
/// `pngBytes(w, h, rgb, bits)`: an RGB PNG; rgb = 8-bit values (or 16-bit values with bits = 16), w·h·3 entries.
pub fn png_bytes<T: Copy + Into<u32>>(w: usize, h: usize, rgb: &[T], bits: u8) -> Vec<u8> {
    let sixteen = bits == 16;
    let bpp = if sixteen { 6 } else { 3 };
    let row = w * bpp + 1;
    let mut raw = vec![0u8; row * h];
    for y in 0..h {
        for x in 0..w * 3 {
            let v: u32 = rgb[y * w * 3 + x].into();
            let o = y * row + 1 + if sixteen { x * 2 } else { x };
            if sixteen {
                raw[o] = (v >> 8) as u8;
                raw[o + 1] = (v & 255) as u8;
            } else {
                raw[o] = (v & 255) as u8;
            }
        }
    }
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(w as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(h as u32).to_be_bytes());
    ihdr[8] = bits;
    ihdr[9] = 2;
    let idat = deflate_zlib(&raw, 6);
    let mut out = Vec::new();
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    out.extend_from_slice(&chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&chunk(b"IDAT", &idat));
    out.extend_from_slice(&chunk(b"IEND", &[]));
    out
}
/// `png16(f, w, h)`: a 16-bit PNG from pt-post.js `post(…, {float: true})` floats.
pub fn png16(f: &[f64], w: usize, h: usize) -> Vec<u8> {
    let v: Vec<u16> = f.iter().map(|&x| round(min(1.0, max(0.0, x)) * 65535.0) as u16).collect();
    png_bytes(w, h, &v, 16)
}

// ---- EXR layers ----
fn safe(s: &str) -> String {
    let units: Vec<u16> = s
        .encode_utf16()
        .map(|c| {
            let ok = (c >= b'A' as u16 && c <= b'Z' as u16)
                || (c >= b'a' as u16 && c <= b'z' as u16)
                || (c >= b'0' as u16 && c <= b'9' as u16)
                || c == b'_' as u16;
            if ok { c } else { b'_' as u16 }
        })
        .take(60)
        .collect();
    let out = String::from_utf16_lossy(&units);
    if out.is_empty() { "x".to_string() } else { out }
}
/// One light group (part of the layer record).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub kind: String,
    pub name: String,
}
/// `groupChannel(g)`: `light_` + safe(lamp name or kind).
pub fn group_channel(kind: &str, name: &str) -> String {
    let base = if kind == "lamp" { format!("lamp_{name}") } else { kind.to_string() };
    format!("light_{}", safe(&base))
}
fn element_name(e: &str) -> Option<&'static str> {
    match e {
        "albedo" => Some("albedo"),
        "normalDepth" => None,
        "diffuseDirect" => Some("diffuse_direct"),
        "diffuseIndirect" => Some("diffuse_indirect"),
        "specularDirect" => Some("specular_direct"),
        "specularIndirect" => Some("specular_indirect"),
        "transmissionDirect" => Some("transmission_direct"),
        "transmissionIndirect" => Some("transmission_indirect"),
        "emission" => Some("emission"),
        _ => None,
    }
}
/// An EXR channel: its name, type (always `float` here) and data.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub name: String,
    pub kind: &'static str,
    pub data: Vec<f32>,
}
/// The layer inputs `exrChannels` reads: the picture's Σ accum (w·h·4), the aux elements (stride slots × 4) and groups.
pub struct LayerInput<'a> {
    pub w: usize,
    pub h: usize,
    pub accum: &'a [f32],
    pub aux: Option<&'a [f32]>,
    pub stride: usize,
    pub n_elements: usize,
    pub groups: &'a [Group],
}
fn at_f(a: &[f32], idx: usize) -> f64 {
    a.get(idx).map(|v| *v as f64).unwrap_or(f64::NAN)
}
/// `exrChannels(L, {raw})`: means for viewing (raw = false) or the Σ values + counts for reopening (raw = true).
pub fn exr_channels(l: &LayerInput, raw: bool) -> Vec<Channel> {
    let n = l.w * l.h;
    let mut out: Vec<Channel> = Vec::new();
    let mut ch = |name: String, fill: &dyn Fn(usize) -> f64| {
        let data: Vec<f32> = (0..n).map(|i| fill(i) as f32).collect();
        out.push(Channel { name, kind: "float", data });
    };
    let cnt = |i: usize| -> f64 {
        let v = at_f(l.accum, i * 4 + 3);
        if truthy(v) { v } else { 1.0 }
    };
    let div = |i: usize, v: f64| -> f64 { if raw { v } else { v / cnt(i) } };
    for (name, c) in [("R", 0usize), ("G", 1), ("B", 2)] {
        ch(name.to_string(), &|i| div(i, at_f(l.accum, i * 4 + c)));
    }
    if raw {
        ch("samples".to_string(), &|i| at_f(l.accum, i * 4 + 3));
    }
    if let Some(aux) = l.aux {
        if l.n_elements > 0 {
            let gc = |i: usize| -> f64 {
                let v = at_f(aux, i * l.stride * 4 + 3);
                if truthy(v) { v } else { 1.0 }
            };
            let n_e = l.n_elements.min(ELEMENTS.len());
            for (k, e) in ELEMENTS.iter().enumerate().take(n_e) {
                let at = |i: usize, c: usize| -> f64 { at_f(aux, (i * l.stride + k) * 4 + c) };
                if *e == "normalDepth" {
                    for (nm, c) in [("N.X", 0usize), ("N.Y", 1), ("N.Z", 2)] {
                        ch(nm.to_string(), &|i| if raw { at(i, c) } else { at(i, c) / gc(i) });
                    }
                    ch("Z".to_string(), &|i| {
                        if raw {
                            at(i, 3)
                        } else if truthy(at_f(aux, i * l.stride * 4 + 3)) {
                            at(i, 3) / gc(i)
                        } else {
                            0.0
                        }
                    });
                } else if *e == "ids" {
                    ch("objectId".to_string(), &|i| at(i, 0));
                    ch("materialId".to_string(), &|i| at(i, 1));
                    if raw {
                        ch("ids.inst".to_string(), &|i| at(i, 2));
                        ch("ids.set".to_string(), &|i| at(i, 3));
                    }
                } else if *e == "albedo" {
                    for (c, x) in [("R", 0usize), ("G", 1), ("B", 2)] {
                        ch(format!("albedo.{c}"), &|i| if raw { at(i, x) } else { at(i, x) / gc(i) });
                    }
                    if raw {
                        ch("albedo.count".to_string(), &|i| at(i, 3));
                    }
                } else if let Some(nm) = element_name(e) {
                    for (c, x) in [("R", 0usize), ("G", 1), ("B", 2)] {
                        ch(format!("{nm}.{c}"), &|i| div(i, at(i, x)));
                    }
                }
            }
        }
        if !l.groups.is_empty() && l.stride > l.n_elements {
            for (k, g) in l.groups.iter().enumerate() {
                let nm = group_channel(&g.kind, &g.name);
                for (c, x) in [("R", 0usize), ("G", 1), ("B", 2)] {
                    ch(format!("{nm}.{c}"), &|i| div(i, at_f(aux, (i * l.stride + l.n_elements + k) * 4 + x)));
                }
            }
        }
    }
    out
}

// ---- the .ccrender file ----
fn u16le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}
fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
/// `zipStored(files)`: a stored ZIP (no compression, UTF-8 names).
pub fn zip_stored(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut parts: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let mut off = 0usize;
    for (name, data) in files {
        let nb = name.as_bytes();
        let crc = crc32(data);
        put_u32(&mut parts, 0x04034b50);
        put_u16(&mut parts, 20);
        put_u16(&mut parts, 0x0800);
        put_u16(&mut parts, 0);
        put_u16(&mut parts, 0);
        put_u16(&mut parts, 0x21);
        put_u32(&mut parts, crc);
        put_u32(&mut parts, data.len() as u32);
        put_u32(&mut parts, data.len() as u32);
        put_u16(&mut parts, nb.len() as u16);
        put_u16(&mut parts, 0);
        parts.extend_from_slice(nb);
        parts.extend_from_slice(data);
        put_u32(&mut central, 0x02014b50);
        put_u16(&mut central, 20);
        put_u16(&mut central, 20);
        put_u16(&mut central, 0x0800);
        put_u16(&mut central, 0);
        put_u16(&mut central, 0);
        put_u16(&mut central, 0x21);
        put_u32(&mut central, crc);
        put_u32(&mut central, data.len() as u32);
        put_u32(&mut central, data.len() as u32);
        put_u16(&mut central, nb.len() as u16);
        put_u16(&mut central, 0);
        put_u16(&mut central, 0);
        put_u16(&mut central, 0);
        put_u16(&mut central, 0);
        put_u32(&mut central, 0);
        put_u32(&mut central, off as u32);
        central.extend_from_slice(nb);
        off += 30 + nb.len() + data.len();
    }
    let cd_len = central.len();
    let mut out = parts;
    out.extend_from_slice(&central);
    put_u32(&mut out, 0x06054b50);
    put_u16(&mut out, 0);
    put_u16(&mut out, 0);
    put_u16(&mut out, files.len() as u16);
    put_u16(&mut out, files.len() as u16);
    put_u32(&mut out, cd_len as u32);
    put_u32(&mut out, off as u32);
    put_u16(&mut out, 0);
    out
}

/// A refused render file: `not_render`, `damaged`, `too_new` or `too_big` (the JS error's `code`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    NotRender,
    Damaged,
    TooNew,
    TooBig,
}
impl RenderError {
    pub fn code(self) -> &'static str {
        match self {
            RenderError::NotRender => "not_render",
            RenderError::Damaged => "damaged",
            RenderError::TooNew => "too_new",
            RenderError::TooBig => "too_big",
        }
    }
}
impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.code())
    }
}
impl std::error::Error for RenderError {}

/// The EXR reader's answer as `readRenderFile` uses it (the caller's `readExr`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExrChannel {
    pub name: String,
    pub data: Vec<f32>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ExrImage {
    pub width: usize,
    pub height: usize,
    pub channels: Vec<ExrChannel>,
}

fn unzip_stored(b: &[u8]) -> Result<HashMap<String, (usize, usize)>, RenderError> {
    let mut files: HashMap<String, (usize, usize)> = HashMap::new();
    let mut o = 0usize;
    while o + 30 <= b.len() && u32le(b, o) == 0x04034b50 {
        let method = u16le(b, o + 8);
        let crc = u32le(b, o + 14);
        let size = u32le(b, o + 18) as usize;
        let nl = u16le(b, o + 26) as usize;
        let xl = u16le(b, o + 28) as usize;
        if method != 0 {
            return Err(RenderError::NotRender);
        }
        if o + 30 + nl > b.len() {
            return Err(RenderError::Damaged);
        }
        let name = String::from_utf8_lossy(&b[o + 30..o + 30 + nl]).to_string();
        let start = o + 30 + nl + xl;
        if start.checked_add(size).map_or(true, |e| e > b.len()) {
            return Err(RenderError::Damaged);
        }
        let data = &b[start..start + size];
        if crc32(data) != crc {
            return Err(RenderError::Damaged);
        }
        files.insert(name, (start, size));
        o = start + size;
    }
    Ok(files)
}

/// The reopened layers (readRenderFile's `layers`).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderLayers {
    pub w: usize,
    pub h: usize,
    pub accum: Vec<f32>,
    pub aux: Option<Vec<f32>>,
    pub stride: usize,
    pub n_elements: usize,
    pub groups: Vec<Group>,
    pub exposure: f64,
    pub wb: [f64; 3],
    pub reopened: bool,
}
/// The reopened metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderMeta {
    pub app: String,
    pub samples: f64,
    pub created: String,
}
/// A reopened render file.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderRead {
    pub layers: RenderLayers,
    pub settings: serde_json::Value,
    pub meta: RenderMeta,
}

fn js_number(v: &serde_json::Value) -> Option<f64> {
    match v {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().parse::<f64>().ok(),
        serde_json::Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        serde_json::Value::Null => Some(0.0),
        _ => None,
    }
}
fn js_to_i32(v: &serde_json::Value) -> i32 {
    let x = js_number(v).unwrap_or(0.0);
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc().rem_euclid(4294967296.0);
    if m >= 2147483648.0 { (m - 4294967296.0) as i32 } else { m as i32 }
}
fn fin(v: Option<&serde_json::Value>, d: f64) -> f64 {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(d),
        _ => d,
    }
}
fn js_slice(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `readRenderFile(bytes, readExr)`: untrusted — sizes, names and numbers are checked; the caller cleans settings.
pub fn read_render_file(bytes: &[u8], read_exr: impl FnOnce(&[u8]) -> Result<ExrImage, RenderError>) -> Result<RenderRead, RenderError> {
    let b = bytes;
    if b.len() < 30 || b[0] != 0x50 || b[1] != 0x4b {
        return Err(RenderError::NotRender);
    }
    let files = unzip_stored(b)?;
    let (rs, rl) = match (files.get("render.json"), files.get("layers.exr")) {
        (Some(&a), Some(&c)) => (a, c),
        _ => return Err(RenderError::NotRender),
    };
    let jtext = String::from_utf8_lossy(&b[rs.0..rs.0 + rs.1]);
    let j: serde_json::Value = serde_json::from_str(&jtext).map_err(|_| RenderError::Damaged)?;
    let obj = j.as_object().ok_or(RenderError::NotRender)?;
    if obj.get("format").and_then(|v| v.as_str()) != Some(RENDER_FORMAT) {
        return Err(RenderError::NotRender);
    }
    let ver = obj.get("version").and_then(js_number);
    let ver = match ver {
        Some(v) if v >= 1.0 => v,
        _ => return Err(RenderError::Damaged),
    };
    if ver > RENDER_VERSION {
        return Err(RenderError::TooNew);
    }
    let w = js_to_i32(obj.get("w").unwrap_or(&serde_json::Value::Null));
    let h = js_to_i32(obj.get("h").unwrap_or(&serde_json::Value::Null));
    if !(w >= 1 && h >= 1) || (w as f64) * (h as f64) > MAX_RENDER_PIXELS {
        return Err(RenderError::TooBig);
    }
    let (w, h) = (w as usize, h as usize);
    let ex = read_exr(&b[rl.0..rl.0 + rl.1])?;
    if ex.width != w || ex.height != h {
        return Err(RenderError::Damaged);
    }
    let mut c: HashMap<&str, &[f32]> = HashMap::new();
    for ch in &ex.channels {
        c.insert(ch.name.as_str(), ch.data.as_slice());
    }
    let need = |name: &str| -> Result<&[f32], RenderError> {
        match c.get(name) {
            Some(d) if d.len() == w * h => Ok(*d),
            _ => Err(RenderError::Damaged),
        }
    };
    let n = w * h;
    let mut accum = vec![0.0f32; n * 4];
    let (r, g, bl, s) = (need("R")?, need("G")?, need("B")?, need("samples")?);
    for i in 0..n {
        accum[i * 4] = r[i];
        accum[i * 4 + 1] = g[i];
        accum[i * 4 + 2] = bl[i];
        accum[i * 4 + 3] = s[i];
    }
    let groups: Vec<Group> = match obj.get("groups") {
        Some(serde_json::Value::Array(ga)) => ga
            .iter()
            .take(MAX_GROUPS as usize)
            .map(|g| {
                let kind = match g.get("kind").and_then(|v| v.as_str()) {
                    Some(k) if ["sky", "sun", "glow", "others", "lamp"].contains(&k) => k,
                    _ => "others",
                };
                let name = match g.get("name").and_then(|v| v.as_str()) {
                    Some(nm) => js_slice(nm, 120),
                    None => String::new(),
                };
                Group { kind: kind.to_string(), name }
            })
            .collect(),
        _ => Vec::new(),
    };
    let n_e: i32 = match obj.get("elements").and_then(|v| v.as_f64()) {
        Some(x) if x == ELEMENTS.len() as f64 || x == GUIDE_COUNT as f64 => x as i32,
        _ => 0,
    };
    let n_e = n_e as usize;
    let has_g = !groups.is_empty() && c.contains_key(format!("{}.R", group_channel(&groups[0].kind, &groups[0].name)).as_str());
    let stride = n_e + if has_g { groups.len() } else { 0 };
    let mut aux: Option<Vec<f32>> = None;
    if stride != 0 {
        let mut a = vec![0.0f32; n * stride * 4];
        if n_e != 0 {
            let n_use = n_e.min(ELEMENTS.len());
            for (k, e) in ELEMENTS.iter().enumerate().take(n_use) {
                let mut put = |slot: usize, col: usize, d: &[f32]| {
                    for i in 0..n {
                        a[(i * stride + slot) * 4 + col] = d[i];
                    }
                };
                if *e == "normalDepth" {
                    put(k, 0, need("N.X")?);
                    put(k, 1, need("N.Y")?);
                    put(k, 2, need("N.Z")?);
                    put(k, 3, need("Z")?);
                } else if *e == "ids" {
                    put(k, 0, need("objectId")?);
                    put(k, 1, need("materialId")?);
                    put(k, 2, need("ids.inst")?);
                    put(k, 3, need("ids.set")?);
                } else if *e == "albedo" {
                    put(k, 0, need("albedo.R")?);
                    put(k, 1, need("albedo.G")?);
                    put(k, 2, need("albedo.B")?);
                    put(k, 3, need("albedo.count")?);
                } else if let Some(nm) = element_name(e) {
                    put(k, 0, need(&format!("{nm}.R"))?);
                    put(k, 1, need(&format!("{nm}.G"))?);
                    put(k, 2, need(&format!("{nm}.B"))?);
                }
            }
        }
        if has_g {
            for (k, g) in groups.iter().enumerate() {
                let nm = group_channel(&g.kind, &g.name);
                let dr = need(&format!("{nm}.R"))?;
                let dg = need(&format!("{nm}.G"))?;
                let db = need(&format!("{nm}.B"))?;
                for i in 0..n {
                    let o = (i * stride + n_e + k) * 4;
                    a[o] = dr[i];
                    a[o + 1] = dg[i];
                    a[o + 2] = db[i];
                }
            }
        }
        aux = Some(a);
    }
    let wb = match obj.get("wb") {
        Some(serde_json::Value::Array(a)) if a.len() == 3 => {
            let mut w = [1.0; 3];
            for k in 0..3 {
                w[k] = min(10.0, max(0.01, fin(Some(&a[k]), 1.0)));
            }
            w
        }
        _ => [1.0, 1.0, 1.0],
    };
    let exposure = min(20.0, max(-20.0, fin(obj.get("exposure"), 0.0)));
    let settings = match obj.get("settings") {
        Some(v @ serde_json::Value::Object(_)) => v.clone(),
        Some(v @ serde_json::Value::Array(_)) => v.clone(),
        _ => serde_json::json!({}),
    };
    let meta = RenderMeta {
        app: obj.get("app").and_then(|v| v.as_str()).map(|s| js_slice(s, 40)).unwrap_or_default(),
        samples: fin(obj.get("samples"), 0.0),
        created: obj.get("created").and_then(|v| v.as_str()).map(|s| js_slice(s, 40)).unwrap_or_default(),
    };
    let layers = RenderLayers {
        w,
        h,
        accum,
        aux,
        stride,
        n_elements: n_e,
        groups: if has_g { groups } else { Vec::new() },
        exposure,
        wb,
        reopened: true,
    };
    Ok(RenderRead { layers, settings, meta })
}
