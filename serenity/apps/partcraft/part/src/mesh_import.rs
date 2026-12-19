//! meshimport.js — the pure readers of STL and OBJ meshes opened as solid bodies (0.7 D7.49; DOM-free).
//!
//! Ported here: [`mesh_format`], [`read_stl`] (binary and ASCII, untrusted counts/offsets checked), [`read_obj`]
//! (`v` / `f` only, polygons fanned, negative indices), [`repair_mesh`] (weld, drop degenerate / doubled triangles,
//! close small gaps, fill small holes, orient shells outward), [`planar_regions`] (flat faces merged and grouped by
//! plane), [`encode_mesh`] / [`decode_mesh`] (the kept mesh) and the report helpers. The limits and the notes match
//! the JS, with [`read_zip`] / [`read_3mf`] for 3MF files. The STEP styles are not ported yet.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::i18n::{F, t};
use crate::jv;

/// Triangles in one import.
pub const MAX_TRIS: usize = 3_000_000;
/// Bytes in one import.
pub const MAX_BYTES: usize = 200 * 1024 * 1024;
/// The units an imported file may name (to millimetres).
pub const UNITS: [(&str, f64); 7] = [("um", 0.001), ("mm", 1.0), ("cm", 10.0), ("m", 1000.0), ("in", 25.4), ("ft", 304.8), ("", 1.0)];

/// A read problem: the message key and its number fills (`MeshError.key` / `.vars`).
#[derive(Clone, Debug, PartialEq)]
pub struct MeshError {
    pub key: &'static str,
    pub vars: Vec<(&'static str, f64)>,
}

impl MeshError {
    fn key(key: &'static str) -> MeshError {
        MeshError { key, vars: Vec::new() }
    }
    fn at(key: &'static str, name: &'static str, v: f64) -> MeshError {
        MeshError { key, vars: vec![(name, v)] }
    }
    /// `t(key, vars)`.
    pub fn message(&self) -> String {
        let v: Vec<(&str, F)> = self.vars.iter().map(|(k, x)| (*k, F::N(*x))).collect();
        t(self.key, &v)
    }
}

/// A note about what was skipped or ignored.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub key: &'static str,
    pub vars: Vec<(&'static str, f64)>,
}

/// What a file reader returns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub unit: Option<&'static str>,
    pub objects: usize,
    pub notes: Vec<Note>,
}

/// The file's format by name, then by its first bytes; None when it is none of `stl` / `obj` / `3mf`.
pub fn mesh_format(name: &str, bytes: &[u8]) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    for (ext, f) in [(".stl", "stl"), (".obj", "obj"), (".3mf", "3mf")] {
        if lower.ends_with(ext) {
            return Some(f);
        }
    }
    if bytes.len() >= 4 && bytes.first() == Some(&0x50) && bytes.get(1) == Some(&0x4b) {
        return Some("3mf");
    }
    None
}

fn le_f32(b: &[u8], at: usize) -> f64 {
    let arr = [
        b.get(at).copied().unwrap_or(0),
        b.get(at + 1).copied().unwrap_or(0),
        b.get(at + 2).copied().unwrap_or(0),
        b.get(at + 3).copied().unwrap_or(0),
    ];
    f64::from(f32::from_le_bytes(arr))
}

fn le_u32(b: &[u8], at: usize) -> u32 {
    let arr = [
        b.get(at).copied().unwrap_or(0),
        b.get(at + 1).copied().unwrap_or(0),
        b.get(at + 2).copied().unwrap_or(0),
        b.get(at + 3).copied().unwrap_or(0),
    ];
    u32::from_le_bytes(arr)
}

/// `readStl(bytes)`: binary when the size is exactly 84 + 50 n for the count it states, else ASCII.
pub fn read_stl(bytes: &[u8]) -> Result<MeshData, MeshError> {
    if bytes.len() >= 84 {
        let n = le_u32(bytes, 80) as usize;
        if 84usize.saturating_add(50usize.saturating_mul(n)) == bytes.len() {
            return stl_binary(bytes, n);
        }
    }
    let head = latin1(bytes.get(..bytes.len().min(512)).unwrap_or(&[]));
    let trimmed = head.trim_start();
    let starts_solid = trimmed.len() >= 5
        && trimmed.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("solid"))
        && trimmed.chars().nth(5).is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
    let rest = latin1(bytes.get(..bytes.len().min(4096)).unwrap_or(&[])).to_ascii_lowercase();
    let has = ["facet", "endsolid"].iter().any(|w| has_word(&rest, w));
    if starts_solid && has {
        return stl_ascii(&latin1(bytes));
    }
    if bytes.len() >= 84 {
        return Err(MeshError::key("mesh.err.stl_size"));
    }
    Err(MeshError::key("mesh.err.stl_bad"))
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

fn has_word(s: &str, w: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i + w.len() <= bytes.len() {
        if s.get(i..i + w.len()).is_some_and(|x| x.eq_ignore_ascii_case(w)) {
            let before = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let after = bytes.get(i + w.len()).is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_'));
            if before && after {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn stl_binary(bytes: &[u8], n: usize) -> Result<MeshData, MeshError> {
    if n > MAX_TRIS {
        return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
    }
    if n == 0 {
        return Err(MeshError::key("mesh.err.empty"));
    }
    let mut positions = Vec::with_capacity(n.saturating_mul(9));
    let mut indices = Vec::with_capacity(n.saturating_mul(3));
    for tr in 0..n {
        let at = 84usize.saturating_add(50usize.saturating_mul(tr)).saturating_add(12);
        for k in 0..9usize {
            positions.push(le_f32(bytes, at.saturating_add(4usize.saturating_mul(k))));
        }
        let b = (tr.saturating_mul(3)) as u32;
        indices.extend_from_slice(&[b, b.saturating_add(1), b.saturating_add(2)]);
    }
    Ok(MeshData { positions, indices, unit: None, objects: 1, notes: Vec::new() })
}

/// One word or number in the ASCII STL scan (the JS regex `\b(solid|vertex|endloop)\b` and its sticky number).
fn stl_ascii(text: &str) -> Result<MeshData, MeshError> {
    let chars: Vec<char> = text.chars().collect();
    let mut pos: Vec<f64> = Vec::new();
    let mut solids = 0usize;
    let mut facets = 0usize;
    let mut bad = 0usize;
    let mut loopv: Vec<f64> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while chars.get(i).is_some_and(|x| x.is_ascii_alphanumeric() || *x == '_') {
                i += 1;
            }
            let w: String = chars.get(start..i).unwrap_or(&[]).iter().collect::<String>().to_ascii_lowercase();
            if w == "solid" {
                solids += 1;
            } else if w == "endloop" {
                if loopv.len() == 9 {
                    pos.extend_from_slice(&loopv);
                    facets += 1;
                    if facets > MAX_TRIS {
                        return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
                    }
                } else {
                    bad += 1;
                }
                loopv.clear();
            } else if w == "vertex" {
                for _ in 0..3 {
                    while chars.get(i).is_some_and(|x| x.is_whitespace()) {
                        i += 1;
                    }
                    match scan_num(&chars, i) {
                        Some((v, next)) => {
                            loopv.push(v);
                            i = next;
                        }
                        None => {
                            bad += 1;
                            break;
                        }
                    }
                }
            }
            continue;
        }
        i += 1;
    }
    if facets == 0 {
        return Err(MeshError::key(if bad > 0 { "mesh.err.stl_bad" } else { "mesh.err.empty" }));
    }
    let mut notes = Vec::new();
    if bad > 0 {
        notes.push(Note { key: "mesh.note.skipped_facets", vars: vec![("n", bad as f64)] });
    }
    let indices: Vec<u32> = (0..facets.saturating_mul(3)).map(|x| x as u32).collect();
    Ok(MeshData { positions: pos, indices, unit: None, objects: solids.max(1), notes })
}

fn scan_num(c: &[char], mut i: usize) -> Option<(f64, usize)> {
    let start = i;
    if c.get(i).is_some_and(|x| *x == '+' || *x == '-') {
        i += 1;
    }
    let mut digits = 0usize;
    while c.get(i).is_some_and(|x| x.is_ascii_digit()) {
        i += 1;
        digits += 1;
    }
    if c.get(i).is_some_and(|x| *x == '.') {
        i += 1;
        while c.get(i).is_some_and(|x| x.is_ascii_digit()) {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if c.get(i).is_some_and(|x| *x == 'e' || *x == 'E') {
        let save = i;
        i += 1;
        if c.get(i).is_some_and(|x| *x == '+' || *x == '-') {
            i += 1;
        }
        let mut ed = 0usize;
        while c.get(i).is_some_and(|x| x.is_ascii_digit()) {
            i += 1;
            ed += 1;
        }
        if ed == 0 {
            i = save;
        }
    }
    let s: String = c.get(start..i)?.iter().collect();
    s.parse::<f64>().ok().map(|v| (v, i))
}

fn parse_leading_int(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut neg = false;
    if let Some(&c) = b.first() {
        if c == b'+' || c == b'-' {
            neg = c == b'-';
            i = 1;
        }
    }
    let start = i;
    while b.get(i).is_some_and(|x| x.is_ascii_digit()) {
        i += 1;
    }
    if i == start {
        return None;
    }
    let body: String = b.get(start..i)?.iter().map(|&c| c as char).collect();
    let v: i64 = body.parse().ok()?;
    Some(if neg { -v } else { v })
}

/// `readObj(bytes)`: `v` / `f` only (polygons fanned from their first corner; negative indices count back); texture,
/// normals and curves are ignored.
pub fn read_obj(bytes: &[u8]) -> Result<MeshData, MeshError> {
    let text = String::from_utf8_lossy(bytes);
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut objects = 0usize;
    let mut bad = 0usize;
    let mut curves = 0usize;
    for raw in text.split('\n') {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sp: Vec<&str> = line.split_whitespace().collect();
        let Some(&k) = sp.first() else { continue };
        if k == "v" {
            let x = sp.get(1).and_then(|s| s.parse::<f64>().ok());
            let y = sp.get(2).and_then(|s| s.parse::<f64>().ok());
            let z = sp.get(3).and_then(|s| s.parse::<f64>().ok());
            match (x, y, z) {
                (Some(a), Some(b), Some(c)) if a.is_finite() && b.is_finite() && c.is_finite() => {
                    pos.extend_from_slice(&[a, b, c]);
                    if pos.len() / 3 > MAX_TRIS.saturating_mul(3) {
                        return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
                    }
                }
                _ => {
                    bad += 1;
                    pos.extend_from_slice(&[f64::NAN, f64::NAN, f64::NAN]);
                }
            }
        } else if k == "f" {
            let nv = (pos.len() / 3) as i64;
            let mut c: Vec<i64> = Vec::new();
            for s in sp.iter().skip(1) {
                let Some(q0) = parse_leading_int(s) else {
                    c.clear();
                    break;
                };
                if q0 == 0 {
                    c.clear();
                    break;
                }
                let q = if q0 < 0 { nv.saturating_add(q0) } else { q0.saturating_sub(1) };
                if q < 0 || q >= nv {
                    c.clear();
                    break;
                }
                c.push(q);
            }
            if c.len() < 3 {
                bad += 1;
                continue;
            }
            for i in 1..c.len().saturating_sub(1) {
                if let (Some(a), Some(b), Some(d)) = (c.first(), c.get(i), c.get(i + 1)) {
                    idx.extend_from_slice(&[*a as u32, *b as u32, *d as u32]);
                }
            }
            if idx.len() / 3 > MAX_TRIS {
                return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
            }
        } else if k == "o" || k == "g" {
            objects += 1;
        } else if matches!(k, "curv" | "surf" | "cstype") {
            curves += 1;
        }
    }
    if idx.is_empty() {
        return Err(MeshError::key(if pos.is_empty() { "mesh.err.empty" } else { "mesh.err.no_faces" }));
    }
    let mut notes = Vec::new();
    if bad > 0 {
        notes.push(Note { key: "mesh.note.skipped_faces", vars: vec![("n", bad as f64)] });
    }
    if curves > 0 {
        notes.push(Note { key: "mesh.note.obj_curves", vars: Vec::new() });
    }
    Ok(MeshData { positions: pos, indices: idx, unit: None, objects: objects.max(1), notes })
}

// ---- 3MF (a zip of XML parts; the 3MF Core Specification 1.3) ---------------------------------------------------------

fn le_u16_at(b: &[u8], at: usize) -> u16 {
    let g = |k: usize| u16::from(b.get(at.saturating_add(k)).copied().unwrap_or(0));
    g(0) | (g(1) << 8)
}
fn le_u32_at(b: &[u8], at: usize) -> u32 {
    let g = |k: usize| u32::from(b.get(at.saturating_add(k)).copied().unwrap_or(0));
    g(0) | (g(1) << 8) | (g(2) << 16) | (g(3) << 24)
}

/// One zip entry as read from the central directory (its bytes inflated when asked for).
#[derive(Clone, Debug, PartialEq)]
pub struct ZipEntry {
    pub name: String,
    pub method: u16,
    pub usize: usize,
    data: Vec<u8>,
}

/// `readZip(bytes)`: the entries of a zip archive by name, stored and deflated entries; zip64 and encryption refused.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZipArchive {
    pub entries: Vec<ZipEntry>,
}

impl ZipArchive {
    /// The entry with this name; a later entry of the same name wins, as `Map.set` does.
    pub fn get(&self, name: &str) -> Option<&ZipEntry> {
        self.entries.iter().rev().find(|e| e.name == name)
    }
    /// The entry's bytes, inflated (raw deflate) when it is compressed. `mesh.err.zip_method` for a method other
    /// than stored / deflated, `mesh.err.zip_bad` when it inflates past its stated size, `mesh.err.zip_cut` when the
    /// stream is cut off or gives another size.
    pub fn bytes(&self, name: &str) -> Result<Option<Vec<u8>>, MeshError> {
        let Some(e) = self.get(name) else { return Ok(None) };
        if e.method == 0 {
            return Ok(Some(e.data.clone()));
        }
        if e.method != 8 {
            return Err(MeshError::key("mesh.err.zip_method"));
        }
        let got = inflate_raw(&e.data, e.usize)?;
        if got.len() != e.usize {
            return Err(MeshError::key("mesh.err.zip_cut"));
        }
        Ok(Some(got))
    }
}

fn inflate_raw(data: &[u8], expect: usize) -> Result<Vec<u8>, MeshError> {
    use miniz_oxide::inflate::{TINFLStatus, decompress_to_vec_with_limit};
    match decompress_to_vec_with_limit(data, expect) {
        Ok(out) => Ok(out),
        Err(e) if e.status == TINFLStatus::HasMoreOutput => Err(MeshError::key("mesh.err.zip_bad")),
        Err(_) => Err(MeshError::key("mesh.err.zip_cut")),
    }
}

/// `readZip(bytes)`: the central directory checked against the bytes; every entry's data range checked.
pub fn read_zip(bytes: &[u8]) -> Result<ZipArchive, MeshError> {
    let bad = || MeshError::key("mesh.err.zip_bad");
    if bytes.len() < 22 {
        return Err(bad());
    }
    let lo = bytes.len().saturating_sub(22).saturating_sub(65535);
    let hi = bytes.len() - 22;
    let mut eocd: Option<usize> = None;
    let mut i = hi;
    loop {
        if le_u32_at(bytes, i) == 0x0605_4b50 {
            eocd = Some(i);
            break;
        }
        if i == lo {
            break;
        }
        i -= 1;
    }
    let Some(eocd) = eocd else { return Err(bad()) };
    let count = u32::from(le_u16_at(bytes, eocd + 10));
    let cd_size = u64::from(le_u32_at(bytes, eocd + 12));
    let cd_at = u64::from(le_u32_at(bytes, eocd + 16));
    if count == 0xffff || cd_at == 0xffff_ffff {
        return Err(MeshError::key("mesh.err.zip64"));
    }
    if cd_at.saturating_add(cd_size) > eocd as u64 || count > 20000 {
        return Err(bad());
    }
    let mut out = ZipArchive::default();
    let mut p = cd_at as usize;
    for _ in 0..count {
        if p.saturating_add(46) > bytes.len() || le_u32_at(bytes, p) != 0x0201_4b50 {
            return Err(bad());
        }
        let flags = le_u16_at(bytes, p + 8);
        let method = le_u16_at(bytes, p + 10);
        let csize = u64::from(le_u32_at(bytes, p + 20));
        let usize_ = u64::from(le_u32_at(bytes, p + 24));
        let nl = usize::from(le_u16_at(bytes, p + 28));
        let xl = usize::from(le_u16_at(bytes, p + 30));
        let cl = usize::from(le_u16_at(bytes, p + 32));
        let lho = u64::from(le_u32_at(bytes, p + 42));
        if p.saturating_add(46).saturating_add(nl) > bytes.len() {
            return Err(bad());
        }
        let name = String::from_utf8_lossy(&bytes[p + 46..p + 46 + nl]).into_owned();
        p = p.saturating_add(46).saturating_add(nl).saturating_add(xl).saturating_add(cl);
        if flags & 1 != 0 {
            return Err(MeshError::key("mesh.err.zip_encrypted"));
        }
        if lho.saturating_add(30) > bytes.len() as u64 || le_u32_at(bytes, lho as usize) != 0x0403_4b50 {
            return Err(bad());
        }
        let start = lho
            .saturating_add(30)
            .saturating_add(u64::from(le_u16_at(bytes, (lho as usize).saturating_add(26))))
            .saturating_add(u64::from(le_u16_at(bytes, (lho as usize).saturating_add(28))));
        if start.saturating_add(csize) > bytes.len() as u64 {
            return Err(MeshError::key("mesh.err.zip_cut"));
        }
        if usize_ > MAX_BYTES as u64 {
            return Err(MeshError::at("mesh.err.too_big", "mb", ((MAX_BYTES / 1048576) as f64).round()));
        }
        let data = bytes.get(start as usize..(start + csize) as usize).unwrap_or(&[]).to_vec();
        out.entries.push(ZipEntry { name: name.trim_start_matches('/').to_string(), method, usize: usize_ as usize, data });
    }
    Ok(out)
}

fn is_name_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b':'
}

/// `attrs(tag)`: the `name="value"` / `name='value'` attributes of a tag, in order (a later one of a name wins on lookup).
fn attrs(tag: &str) -> Vec<(String, String)> {
    let b = tag.as_bytes();
    let mut out: Vec<(String, String)> = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        if b.get(i).copied().is_some_and(is_name_byte) {
            let start = i;
            while b.get(i).copied().is_some_and(is_name_byte) {
                i += 1;
            }
            let mut j = i;
            while b.get(j).is_some_and(u8::is_ascii_whitespace) {
                j += 1;
            }
            if b.get(j) == Some(&b'=') {
                j += 1;
                while b.get(j).is_some_and(u8::is_ascii_whitespace) {
                    j += 1;
                }
                if let Some(&q) = b.get(j)
                    && (q == b'"' || q == b'\'')
                {
                    let vstart = j + 1;
                    let mut k = vstart;
                    while k < b.len() && b.get(k) != Some(&q) {
                        k += 1;
                    }
                    if k < b.len() {
                        out.push((String::from_utf8_lossy(&b[start..i]).into_owned(), String::from_utf8_lossy(&b[vstart..k]).into_owned()));
                        i = k + 1;
                        continue;
                    }
                }
            }
            continue;
        }
        i += 1;
    }
    out
}

fn attr<'a>(a: &'a [(String, String)], name: &str) -> Option<&'a str> {
    a.iter().rev().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// The first `<name ...>` at or after `from`: (tag start, after '>', attributes start, attributes end).
fn find_tag(xml: &str, name: &str, from: usize) -> Option<(usize, usize, usize, usize)> {
    let b = xml.as_bytes();
    let nb = name.as_bytes();
    let mut i = from;
    while i + 1 + nb.len() <= b.len() {
        if b.get(i) == Some(&b'<') && b.get(i + 1..i + 1 + nb.len()) == Some(nb) {
            let after = i + 1 + nb.len();
            if b.get(after).is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_')) {
                let mut j = after;
                while j < b.len() && b.get(j) != Some(&b'>') {
                    j += 1;
                }
                if j < b.len() {
                    return Some((i, j + 1, after, j));
                }
            }
        }
        i += 1;
    }
    None
}

fn transform_3mf(s: Option<&str>) -> Result<Option<[f64; 12]>, MeshError> {
    let Some(s) = s else { return Ok(None) };
    let trimmed = crate::js::trim(s);
    let parts: Vec<f64> = if trimmed.is_empty() {
        Vec::new()
    } else {
        trimmed.split(|c: char| crate::js::is_ws(c)).filter(|x| !x.is_empty()).map(crate::js::str_num).collect()
    };
    if parts.len() != 12 || parts.iter().any(|x| !x.is_finite()) {
        return Err(MeshError::key("mesh.err.3mf_bad"));
    }
    let mut out = [0.0f64; 12];
    for (k, v) in parts.iter().enumerate() {
        if let Some(slot) = out.get_mut(k) {
            *slot = *v;
        }
    }
    Ok(Some(out))
}

fn mul3mf(a: [f64; 12], b: [f64; 12]) -> [f64; 12] {
    let mut r = [0.0f64; 12];
    for i in 0..4usize {
        for j in 0..3usize {
            let v = a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j] + if i == 3 { b[9 + j] } else { 0.0 };
            if let Some(slot) = r.get_mut(i * 3 + j) {
                *slot = v;
            }
        }
    }
    r
}

const IDENT_3MF: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];

fn clamp_path(s: Option<&str>) -> Option<String> {
    let t = s.unwrap_or("").trim_start_matches('/');
    if t.is_empty() { None } else { Some(t.to_string()) }
}

fn unit_3mf(name: &str) -> Option<&'static str> {
    match name {
        "micron" => Some("um"),
        "millimeter" => Some("mm"),
        "centimeter" => Some("cm"),
        "meter" => Some("m"),
        "inch" => Some("in"),
        "foot" => Some("ft"),
        _ => None,
    }
}

fn unit_mm(unit: &str) -> f64 {
    match unit {
        "um" => 0.001,
        "mm" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "in" => 25.4,
        "ft" => 304.8,
        _ => 1.0,
    }
}

#[derive(Clone, Debug)]
struct Mesh3 {
    vs: Vec<f64>,
    ts: Vec<u32>,
}

#[derive(Clone, Debug)]
struct Comp3 {
    id: Option<String>,
    path: Option<String>,
    m: Option<[f64; 12]>,
}

#[derive(Clone, Debug)]
struct Item3 {
    id: Option<String>,
    path: Option<String>,
    m: Option<[f64; 12]>,
}

#[derive(Clone, Debug)]
struct Ob3 {
    ty: String,
    mesh: Option<Mesh3>,
    comps: Option<Vec<Comp3>>,
}

#[derive(Clone, Debug)]
struct Md3 {
    unit: &'static str,
    objects: HashMap<Option<String>, Ob3>,
    build: Vec<Item3>,
}

fn parse_object(body: &str, ty: String) -> Result<Ob3, MeshError> {
    let bad = || MeshError::key("mesh.err.3mf_bad");
    let mut ob = Ob3 { ty, mesh: None, comps: None };
    if let Some((_, m_end, _, _)) = find_tag(body, "mesh", 0)
        && let Some(close) = body[m_end..].find("</mesh>")
    {
        let mb = &body[m_end..m_end + close];
        let mut vs: Vec<f64> = Vec::new();
        let mut c = 0usize;
        while let Some((_, te, a, b)) = find_tag(mb, "vertex", c) {
            let q = attrs(&mb[a..b]);
            for k in ["x", "y", "z"] {
                vs.push(attr(&q, k).map_or(f64::NAN, crate::js::str_num));
            }
            c = te;
        }
        let nv = vs.len() / 3;
        let mut ts: Vec<u32> = Vec::new();
        let mut c = 0usize;
        while let Some((_, te, a, b)) = find_tag(mb, "triangle", c) {
            let q = attrs(&mb[a..b]);
            for k in ["v1", "v2", "v3"] {
                let x = attr(&q, k).unwrap_or("");
                let ok = !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit());
                let ix = if ok {
                    let n = crate::js::str_num(x);
                    if n.is_finite() && n >= 0.0 && n < nv as f64 { Some(n as usize) } else { None }
                } else {
                    None
                };
                let Some(ix) = ix else { return Err(bad()) };
                ts.push(ix as u32);
            }
            c = te;
        }
        if vs.iter().any(|x| !x.is_finite()) {
            return Err(bad());
        }
        ob.mesh = Some(Mesh3 { vs, ts });
    }
    let mut comps: Vec<Comp3> = Vec::new();
    let mut c = 0usize;
    while let Some((_, te, a, b)) = find_tag(body, "component", c) {
        let q = attrs(&body[a..b]);
        comps.push(Comp3 {
            id: attr(&q, "objectid").map(str::to_string),
            path: clamp_path(attr(&q, "p:path")),
            m: transform_3mf(attr(&q, "transform"))?,
        });
        c = te;
    }
    if !comps.is_empty() {
        ob.comps = Some(comps);
    }
    Ok(ob)
}

struct ThreeMf<'a> {
    zip: &'a ZipArchive,
    models: HashMap<String, Rc<Md3>>,
}

impl ThreeMf<'_> {
    fn text(&self, name: &str) -> Result<Option<String>, MeshError> {
        Ok(self.zip.bytes(name)?.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }
    fn model(&mut self, path: &str, root: &str) -> Result<Rc<Md3>, MeshError> {
        if let Some(m) = self.models.get(path) {
            return Ok(Rc::clone(m));
        }
        let xml = match self.text(path)? {
            Some(x) => x,
            None => return Err(MeshError::key(if path == root { "mesh.err.3mf_no_model" } else { "mesh.err.3mf_bad" })),
        };
        let Some((_, head_end, ha, hb)) = find_tag(&xml, "model", 0) else {
            return Err(MeshError::key("mesh.err.3mf_bad"));
        };
        let head = attrs(&xml[ha..hb]);
        let unit_name = attr(&head, "unit").filter(|s| !s.is_empty()).unwrap_or("millimeter");
        let Some(unit) = unit_3mf(unit_name) else {
            return Err(MeshError::key("mesh.err.3mf_unit"));
        };
        let mut md = Md3 { unit, objects: HashMap::new(), build: Vec::new() };
        let mut cur = head_end;
        while let Some((_, te, a, b)) = find_tag(&xml, "object", cur) {
            let Some(rel) = xml[te..].find("</object>") else {
                cur = te;
                continue;
            };
            let body = &xml[te..te + rel];
            let q = attrs(&xml[a..b]);
            let ty = attr(&q, "type").filter(|s| !s.is_empty()).unwrap_or("model").to_string();
            let ob = parse_object(body, ty)?;
            md.objects.insert(attr(&q, "id").map(str::to_string), ob);
            cur = te + rel + "</object>".len();
        }
        if let Some((_, b_end, _, _)) = find_tag(&xml, "build", 0)
            && let Some(rel) = xml[b_end..].find("</build>")
        {
            let body = &xml[b_end..b_end + rel];
            let mut c = 0usize;
            while let Some((_, te, a, b)) = find_tag(body, "item", c) {
                let q = attrs(&body[a..b]);
                md.build.push(Item3 {
                    id: attr(&q, "objectid").map(str::to_string),
                    path: clamp_path(attr(&q, "p:path")),
                    m: transform_3mf(attr(&q, "transform"))?,
                });
                c = te;
            }
        }
        let rc = Rc::new(md);
        self.models.insert(path.to_string(), Rc::clone(&rc));
        Ok(rc)
    }
}

struct PlaceState {
    pos: Vec<f64>,
    idx: Vec<u32>,
    objects: usize,
    skipped: usize,
}

fn place3(
    ctx: &mut ThreeMf,
    root: &str,
    scale: f64,
    path: &str,
    id: Option<String>,
    m: [f64; 12],
    depth: usize,
    st: &mut PlaceState,
) -> Result<(), MeshError> {
    let bad = || MeshError::key("mesh.err.3mf_bad");
    if depth > 16 {
        return Err(bad());
    }
    let md = ctx.model(path, root)?;
    let Some(ob) = md.objects.get(&id) else { return Err(bad()) };
    if matches!(ob.ty.as_str(), "support" | "surface" | "other") {
        st.skipped += 1;
        return Ok(());
    }
    let s = unit_mm(md.unit) / scale;
    if let Some(mesh) = &ob.mesh {
        st.objects += 1;
        let base = st.pos.len() / 3;
        let vs = &mesh.vs;
        let mut i = 0usize;
        while i + 2 < vs.len() {
            let x = vs[i] * s;
            let y = vs[i + 1] * s;
            let z = vs[i + 2] * s;
            st.pos.extend_from_slice(&[
                x * m[0] + y * m[3] + z * m[6] + m[9],
                x * m[1] + y * m[4] + z * m[7] + m[10],
                x * m[2] + y * m[5] + z * m[8] + m[11],
            ]);
            i += 3;
        }
        for &v in &mesh.ts {
            st.idx.push((base + v as usize) as u32);
        }
        if st.idx.len() / 3 > MAX_TRIS {
            return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
        }
    }
    if let Some(comps) = &ob.comps {
        for c in comps {
            let cpath = c.path.clone().unwrap_or_else(|| path.to_string());
            let cm = c.m.map_or(m, |x| mul3mf(x, m));
            place3(ctx, root, scale, &cpath, c.id.clone(), cm, depth + 1, st)?;
        }
    }
    Ok(())
}

/// `read3mf(bytes)`: the 3MF model's built meshes in the root unit, support/surface/other objects left out with a note.
pub fn read_3mf(bytes: &[u8]) -> Result<MeshData, MeshError> {
    let zip = read_zip(bytes)?;
    let mut ctx = ThreeMf { zip: &zip, models: HashMap::new() };
    let mut root = "3D/3dmodel.model".to_string();
    if let Some(rels) = ctx.text("_rels/.rels")? {
        let mut c = 0usize;
        while let Some((_, te, a, b)) = find_tag(&rels, "Relationship", c) {
            let q = attrs(&rels[a..b]);
            if let (Some(ty), Some(target)) = (attr(&q, "Type"), attr(&q, "Target"))
                && ty.ends_with("3dmodel")
                && !target.is_empty()
            {
                root = target.trim_start_matches('/').to_string();
            }
            c = te;
        }
    }
    let top = ctx.model(&root, &root)?;
    if top.build.is_empty() {
        return Err(MeshError::key("mesh.err.3mf_no_items"));
    }
    let scale = unit_mm(top.unit);
    let mut st = PlaceState { pos: Vec::new(), idx: Vec::new(), objects: 0, skipped: 0 };
    for it in &top.build {
        let ipath = it.path.clone().unwrap_or_else(|| root.clone());
        place3(&mut ctx, &root, scale, &ipath, it.id.clone(), it.m.unwrap_or(IDENT_3MF), 0, &mut st)?;
    }
    if st.idx.is_empty() {
        return Err(MeshError::key("mesh.err.empty"));
    }
    let mut notes = Vec::new();
    if st.skipped > 0 {
        notes.push(Note { key: "mesh.note.3mf_skipped", vars: vec![("n", st.skipped as f64)] });
    }
    Ok(MeshData { positions: st.pos, indices: st.idx, unit: Some(top.unit), objects: st.objects, notes })
}

// ---- STEP styles and the STEP reader's mesh -------------------------------------------------------------------------

use serde_json::Value;

/// `hex2(c)`: three 0..1 components as `#rrggbb`.
fn hex2(c: &[Value]) -> String {
    let mut out = String::from("#");
    for x in c.iter().take(3) {
        let v = jv::as_num(Some(x)).unwrap_or(f64::NAN);
        let r = crate::js::round(v * 255.0);
        let m = crate::js::max(0.0, crate::js::min(255.0, r));
        if m.is_nan() {
            out.push_str("NaN");
        } else {
            out.push_str(&format!("{:02x}", m as u32));
        }
    }
    out
}

fn colour_of(v: Option<&Value>) -> Option<String> {
    let a = jv::as_arr(v)?;
    (a.len() == 3).then(|| hex2(a))
}

fn hex6(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.bytes().skip(1).all(|c| c.is_ascii_hexdigit())
}

/// `stepStyles(step)`: the names and colours an add-on's STEP reader reports, as an import feature keeps them.
pub fn step_styles(step: &Value) -> Option<Value> {
    let solids_in = jv::as_arr(step.get("solids"))?;
    let mut solids: Vec<Value> = Vec::new();
    let mut pal: Vec<String> = Vec::new();
    let mut pal_ix: HashMap<String, usize> = HashMap::new();
    let mut r: Vec<Value> = Vec::new();
    let mut any = false;
    let mut any_face = false;
    let mut last: i64 = -2;
    let mut run: i64 = 0;
    for s in solids_in {
        let tris = jv::arr(s.get("indices")).len() / 3;
        let colour = colour_of(s.get("colour"));
        let name = clean_solid_name(&crate::js::str_of(s.get("name")));
        let mut solid = serde_json::Map::new();
        solid.insert("name".into(), Value::String(name.clone()));
        if let Some(c) = &colour {
            solid.insert("colour".into(), Value::String(c.clone()));
        }
        solid.insert("tris".into(), Value::from(tris));
        solids.push(Value::Object(solid));
        if colour.is_some() || !name.is_empty() {
            any = true;
        }
        let fc: Option<Vec<Option<String>>> = s.get("faceColours").and_then(Value::as_array).and_then(|arr| {
            arr.iter()
                .any(|c| jv::as_arr(Some(c)).is_some_and(|a| a.len() == 3))
                .then(|| arr.iter().map(|c| jv::as_arr(Some(c)).filter(|a| a.len() == 3).map(|a| hex2(a))).collect())
        });
        let tf = s.get("triFace").and_then(Value::as_array);
        for k in 0..tris {
            let mut ix: i64 = -1;
            let h: Option<String> = match (&fc, tf) {
                (Some(fc), Some(tf)) => {
                    let t = tf.get(k).and_then(|v| jv::as_num(Some(v)));
                    match t {
                        Some(x) if x.is_finite() && x >= 0.0 && x.fract() == 0.0 && (x as usize) < fc.len() => {
                            fc.get(x as usize).cloned().flatten()
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(h) = h
                && Some(&h) != colour.as_ref()
            {
                let p = match pal_ix.get(&h) {
                    Some(&p) => p,
                    None => {
                        let p = pal.len();
                        pal_ix.insert(h.clone(), p);
                        pal.push(h.clone());
                        p
                    }
                };
                ix = p as i64;
                any_face = true;
            }
            if ix == last {
                run += 1;
            } else {
                if run != 0 {
                    r.push(Value::from(run));
                    r.push(Value::from(last));
                }
                last = ix;
                run = 1;
            }
        }
    }
    if run != 0 {
        r.push(Value::from(run));
        r.push(Value::from(last));
    }
    if !any && !any_face {
        return None;
    }
    let mut out = serde_json::Map::new();
    out.insert("solids".into(), Value::Array(solids));
    if any_face && pal.len() <= 4096 {
        let mut fcol = serde_json::Map::new();
        fcol.insert("p".into(), Value::Array(pal.into_iter().map(Value::String).collect()));
        fcol.insert("r".into(), Value::Array(r));
        out.insert("fcol".into(), Value::Object(fcol));
    }
    Some(Value::Object(out))
}

/// `stepColourRuns(step)`: a STEP file opened on its own as one body whose triangles carry the file's colours.
pub fn step_colour_runs(step: &Value) -> Option<Value> {
    let solids_in = jv::as_arr(step.get("solids"))?;
    let mut pal: Vec<String> = Vec::new();
    let mut pal_ix: HashMap<String, usize> = HashMap::new();
    let mut r: Vec<Value> = Vec::new();
    let mut tris = 0usize;
    let mut any = false;
    let mut last: i64 = -2;
    let mut run: i64 = 0;
    for s in solids_in {
        let nt = jv::arr(s.get("indices")).len() / 3;
        let own = colour_of(s.get("colour"));
        let fc = s.get("faceColours").and_then(Value::as_array);
        let tf = s.get("triFace").and_then(Value::as_array);
        for k in 0..nt {
            let f: Option<&Value> = match (fc, tf) {
                (Some(fc), Some(tf)) => {
                    let t = tf.get(k).and_then(|v| jv::as_num(Some(v)));
                    match t {
                        Some(x) if x.is_finite() && x >= 0.0 && x.fract() == 0.0 && (x as usize) < fc.len() => fc.get(x as usize),
                        _ => None,
                    }
                }
                _ => None,
            };
            let h = f.and_then(|v| jv::as_arr(Some(v))).filter(|a| a.len() == 3).map(|a| hex2(a)).or_else(|| own.clone());
            let mut ix: i64 = -1;
            if let Some(h) = h {
                ix = match pal_ix.get(&h) {
                    Some(&p) => p as i64,
                    None => {
                        let p = pal.len();
                        pal_ix.insert(h.clone(), p);
                        pal.push(h);
                        p as i64
                    }
                };
                any = true;
            }
            if ix == last {
                run += 1;
            } else {
                if run != 0 {
                    r.push(Value::from(run));
                    r.push(Value::from(last));
                }
                last = ix;
                run = 1;
            }
        }
        tris += nt;
    }
    if run != 0 {
        r.push(Value::from(run));
        r.push(Value::from(last));
    }
    if !any || pal.len() > 4096 {
        return None;
    }
    let mut solid = serde_json::Map::new();
    solid.insert("name".into(), Value::String(String::new()));
    solid.insert("tris".into(), Value::from(tris));
    let mut fcol = serde_json::Map::new();
    fcol.insert("p".into(), Value::Array(pal.into_iter().map(Value::String).collect()));
    fcol.insert("r".into(), Value::Array(r));
    let mut out = serde_json::Map::new();
    out.insert("solids".into(), Value::Array(vec![Value::Object(solid)]));
    out.insert("fcol".into(), Value::Object(fcol));
    Some(Value::Object(out))
}

/// `readImportStyles(f, nt)`: the names and colours saved with an import feature, checked (anything wrong is dropped).
pub fn read_import_styles(f: &Value, nt: usize) -> Value {
    let mut out = serde_json::Map::new();
    let Some(solids_in) = f.get("solids").and_then(Value::as_array) else { return Value::Object(out) };
    if solids_in.is_empty() || solids_in.len() > 50000 {
        return Value::Object(out);
    }
    let mut sum: i64 = 0;
    let mut solids: Vec<Value> = Vec::new();
    for s in solids_in {
        if !jv::is_obj_like(Some(s)) {
            return Value::Object(out);
        }
        let Some(tris) = jv::int(s.get("tris")).filter(|x| *x >= 1.0) else { return Value::Object(out) };
        sum += tris as i64;
        let name = clean_solid_name(&crate::js::str_of(s.get("name")));
        let mut solid = serde_json::Map::new();
        solid.insert("name".into(), Value::String(name));
        if let Some(c) = s.get("colour").and_then(Value::as_str)
            && hex6(c)
        {
            solid.insert("colour".into(), Value::String(c.to_lowercase()));
        }
        solid.insert("tris".into(), s.get("tris").cloned().unwrap_or(Value::from(0)));
        solids.push(Value::Object(solid));
    }
    if sum != nt as i64 {
        return Value::Object(out);
    }
    out.insert("solids".into(), Value::Array(solids));
    if let Some(fc) = f.get("fcol").filter(|x| jv::is_obj_like(Some(x)))
        && let (Some(p), Some(r)) = (fc.get("p").and_then(Value::as_array), fc.get("r").and_then(Value::as_array))
        && p.len() <= 4096
        && r.len() % 2 == 0
        && r.len() <= 4 * nt + 2
        && p.iter().all(|h| h.as_str().is_some_and(hex6))
    {
        let mut n: i64 = 0;
        let mut good = true;
        let mut i = 0usize;
        while i < r.len() {
            let c = jv::int(r.get(i));
            let x = jv::int(r.get(i + 1));
            match (c, x) {
                (Some(c), Some(x)) if c >= 1.0 && x >= -1.0 && x < p.len() as f64 => {
                    n += c as i64;
                }
                _ => {
                    good = false;
                    break;
                }
            }
            i += 2;
        }
        if good && n == nt as i64 {
            let mut fcol = serde_json::Map::new();
            fcol.insert("p".into(), Value::Array(p.iter().map(|h| Value::String(h.as_str().unwrap_or("").to_lowercase())).collect()));
            fcol.insert("r".into(), Value::Array(r.clone()));
            out.insert("fcol".into(), Value::Object(fcol));
        }
    }
    Value::Object(out)
}

fn key_of(q: &Value) -> String {
    let ty = jv::s(q, "type");
    let mut parts: Vec<f64> = Vec::new();
    if ty == "plane" {
        let n = jv::arr(q.get("n"));
        let o = jv::arr(q.get("o"));
        for v in n {
            parts.push(jv::as_num(Some(v)).unwrap_or(f64::NAN));
        }
        let g = |a: &[Value], k: usize| jv::as_num(a.get(k)).unwrap_or(f64::NAN);
        parts.push(g(n, 0) * g(o, 0) + g(n, 1) * g(o, 1) + g(n, 2) * g(o, 2));
    } else {
        let base = match q.get("o") {
            Some(v) if jv::truthy(Some(v)) => v,
            _ => q.get("c").unwrap_or(&Value::Null),
        };
        for v in jv::arr(Some(base)) {
            parts.push(jv::as_num(Some(v)).unwrap_or(f64::NAN));
        }
        for v in jv::arr(q.get("d")) {
            parts.push(jv::as_num(Some(v)).unwrap_or(f64::NAN));
        }
        for k in ["r", "R", "k"] {
            let v = match q.get(k) {
                None | Some(Value::Null) => 0.0,
                Some(x) => jv::as_num(Some(x)).unwrap_or(f64::NAN),
            };
            parts.push(v);
        }
    }
    let joined: Vec<String> = parts.iter().map(|x| crate::js::to_precision(if x.abs() < 1e-9 { 0.0 } else { *x }, 12)).collect();
    format!("{ty}:{}", joined.join(","))
}

/// What `meshFromStep(r)` returns: the STEP reader's solids as one mesh in mm (its notes and read result kept).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepMesh {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub format: &'static str,
    pub unit: &'static str,
    pub notes: Vec<Value>,
    pub step: Value,
    pub surfs: Option<Vec<Value>>,
    pub tri_tag: Option<Vec<i64>>,
}

/// `meshFromStep(r)`: a STEP file read by cc-step as one mesh in mm, its faces' exact surfaces shared by surface.
pub fn mesh_from_step(r: &Value) -> Result<StepMesh, MeshError> {
    let solids = jv::arr(r.get("solids"));
    let mut n = 0usize;
    let mut t = 0usize;
    for s in solids {
        n += jv::arr(s.get("positions")).len();
        t += jv::arr(s.get("indices")).len();
    }
    if t / 3 > MAX_TRIS {
        return Err(MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64));
    }
    let mut positions = vec![0.0f64; n];
    let mut indices = vec![0u32; t];
    let mut surfs: Vec<Value> = Vec::new();
    let mut surf_ix: HashMap<String, usize> = HashMap::new();
    let mut tri_tag = vec![-1i64; t / 3];
    let mut pn = 0usize;
    let mut ti = 0usize;
    let mut tt = 0usize;
    for s in solids {
        let sp = jv::arr(s.get("positions"));
        let si = jv::arr(s.get("indices"));
        let base = pn / 3;
        for (k, v) in sp.iter().enumerate() {
            if let Some(slot) = positions.get_mut(pn + k) {
                *slot = jv::as_num(Some(v)).unwrap_or(f64::NAN);
            }
        }
        for (k, v) in si.iter().enumerate() {
            let iv = jv::as_num(Some(v)).unwrap_or(0.0);
            let iv = if iv.is_finite() { iv as i64 as u32 } else { 0 };
            if let Some(slot) = indices.get_mut(ti + k) {
                *slot = (base as u32).wrapping_add(iv);
            }
        }
        pn += sp.len();
        ti += si.len();
        let mut of: Vec<i64> = Vec::new();
        for q in jv::arr(s.get("surfs")) {
            let c = if jv::truthy(Some(q)) { read_surf(q) } else { None };
            let Some(c) = c else {
                of.push(-1);
                continue;
            };
            if surfs.len() >= MAX_ROUND {
                of.push(-1);
                continue;
            }
            let k = key_of(&c);
            let g = match surf_ix.get(&k) {
                Some(&g) => g,
                None => {
                    let g = surfs.len();
                    surf_ix.insert(k, g);
                    surfs.push(c);
                    g
                }
            };
            of.push(g as i64);
        }
        let tf = s.get("triFace").and_then(Value::as_array);
        let nt = si.len() / 3;
        for k in 0..nt {
            let val = match tf {
                Some(arr) if arr.len() == nt => match jv::as_num(arr.get(k)) {
                    Some(x) if x.is_finite() && x < of.len() as f64 => {
                        if x >= 0.0 && x.fract() == 0.0 && (x as usize) < of.len() {
                            of[x as usize]
                        } else {
                            0
                        }
                    }
                    _ => -1,
                },
                _ => -1,
            };
            if let Some(slot) = tri_tag.get_mut(tt + k) {
                *slot = val;
            }
        }
        tt += nt;
    }
    let keep = !surfs.is_empty();
    Ok(StepMesh {
        positions,
        indices,
        format: "step",
        unit: "mm",
        notes: jv::arr(r.get("notes")).to_vec(),
        step: r.clone(),
        surfs: if keep { Some(surfs) } else { None },
        tri_tag: if keep { Some(tri_tag) } else { None },
    })
}

/// The repair report's number keys (`REPORT_KEYS`).
pub const REPORT_KEYS: [&str; 12] = [
    "vertices",
    "triangles",
    "welded",
    "degenerate",
    "duplicates",
    "gapsClosed",
    "holesFilled",
    "holesLeft",
    "openEdges",
    "nonManifold",
    "flipped",
    "shells",
];

/// The repair report as it is kept beside the mesh: the 12 counts and `closed`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub vertices: i64,
    pub triangles: i64,
    pub welded: i64,
    pub degenerate: i64,
    pub duplicates: i64,
    pub gaps_closed: i64,
    pub holes_filled: i64,
    pub holes_left: i64,
    pub open_edges: i64,
    pub non_manifold: i64,
    pub flipped: i64,
    pub shells: i64,
    pub closed: bool,
}

fn count_of(r: &serde_json::Value, k: &str) -> i64 {
    match r.get(k).and_then(|x| x.as_f64()) {
        Some(x) if x.is_finite() && x.fract() == 0.0 && (0.0..=1e9).contains(&x) => x as i64,
        _ => 0,
    }
}

/// `readReport(r)`: the numbers only, checked when read; anything wrong is 0 (and `closed` only on `true`).
pub fn read_report(r: &serde_json::Value) -> Option<Report> {
    if !r.is_object() {
        return None;
    }
    Some(Report {
        vertices: count_of(r, "vertices"),
        triangles: count_of(r, "triangles"),
        welded: count_of(r, "welded"),
        degenerate: count_of(r, "degenerate"),
        duplicates: count_of(r, "duplicates"),
        gaps_closed: count_of(r, "gapsClosed"),
        holes_filled: count_of(r, "holesFilled"),
        holes_left: count_of(r, "holesLeft"),
        open_edges: count_of(r, "openEdges"),
        non_manifold: count_of(r, "nonManifold"),
        flipped: count_of(r, "flipped"),
        shells: count_of(r, "shells"),
        closed: r.get("closed").is_some_and(|x| x == &serde_json::Value::Bool(true)),
    })
}

/// `reportLines(report, notes)`: what the import says about a file, as catalog keys and their fills.
pub fn report_lines(report: &Report, notes: &[Note]) -> Vec<Note> {
    let mut out: Vec<Note> = notes.to_vec();
    let mut add = |key: &'static str, n: i64| {
        if n != 0 {
            out.push(Note { key, vars: vec![("n", n as f64)] });
        }
    };
    add("mesh.rep.welded", report.welded);
    add("mesh.rep.degenerate", report.degenerate);
    add("mesh.rep.duplicates", report.duplicates);
    add("mesh.rep.gaps", report.gaps_closed);
    add("mesh.rep.holes", report.holes_filled);
    add("mesh.rep.flipped", report.flipped);
    if report.shells > 1 {
        out.push(Note { key: "mesh.rep.shells", vars: vec![("n", report.shells as f64)] });
    }
    if !report.closed {
        if report.holes_left != 0 {
            out.push(Note { key: "mesh.rep.holes_left", vars: vec![("n", report.holes_left as f64), ("edges", report.open_edges as f64)] });
        } else if report.open_edges != 0 {
            out.push(Note { key: "mesh.rep.open_edges", vars: vec![("n", report.open_edges as f64)] });
        }
        if report.non_manifold != 0 {
            out.push(Note { key: "mesh.rep.non_manifold", vars: vec![("n", report.non_manifold as f64)] });
        }
    }
    out
}

/// `sealedMesh({positions, indices})`: a mesh that arrives closed is checked, not repaired — every directed edge must
/// run back along a neighbour once, and the report counts open edges, edges used twice the same way (non-manifold)
/// and connected shells (by shared points).
pub fn sealed_mesh(positions: &[f64], indices: &[u32]) -> Result<Report, MeshError> {
    let nt = indices.len() / 3;
    let nv = positions.len() / 3;
    if nt == 0 {
        return Err(MeshError::key("mesh.err.empty"));
    }
    let nvf = nv as f64;
    let mut fwd = Vec::with_capacity(nt.saturating_mul(3));
    let mut rev = Vec::with_capacity(nt.saturating_mul(3));
    for t in 0..nt {
        for k in 0..3usize {
            let a = indices.get(t * 3 + k).copied().unwrap_or(0) as f64;
            let b = indices.get(t * 3 + (k + 1) % 3).copied().unwrap_or(0) as f64;
            fwd.push(a * nvf + b);
            rev.push(b * nvf + a);
        }
    }
    fwd.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    rev.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut open = 0i64;
    let mut non_manifold = 0i64;
    let mut j = 0usize;
    for i in 0..fwd.len() {
        let cur = fwd.get(i).copied().unwrap_or(f64::NAN);
        if i > 0 && fwd.get(i - 1).copied() == Some(cur) {
            non_manifold += 1;
            continue;
        }
        while rev.get(j).copied().is_some_and(|x| x < cur) {
            j += 1;
        }
        if rev.get(j).copied() != Some(cur) {
            open += 1;
        }
    }
    // connected pieces by shared points (union-find over the vertices)
    let mut up: Vec<usize> = (0..nv).collect();
    fn find(up: &mut [usize], mut x: usize) -> usize {
        while up.get(x).copied() != Some(x) {
            let p = up.get(x).copied().unwrap_or(x);
            let pp = up.get(p).copied().unwrap_or(p);
            if let Some(slot) = up.get_mut(x) {
                *slot = pp;
            }
            x = pp;
        }
        x
    }
    for t in 0..nt {
        let a = find(&mut up, indices.get(t * 3).copied().unwrap_or(0) as usize);
        for k in 1..3usize {
            let b = find(&mut up, indices.get(t * 3 + k).copied().unwrap_or(0) as usize);
            if a != b {
                if let Some(slot) = up.get_mut(b) {
                    *slot = a;
                }
            }
        }
    }
    let mut roots: Vec<usize> = Vec::new();
    for t in 0..nt {
        let r = find(&mut up, indices.get(t * 3).copied().unwrap_or(0) as usize);
        if !roots.contains(&r) {
            roots.push(r);
        }
    }
    Ok(Report {
        vertices: nv as i64,
        triangles: nt as i64,
        open_edges: open,
        non_manifold,
        shells: roots.len() as i64,
        closed: open == 0 && non_manifold == 0,
        ..Report::default()
    })
}

/// `cleanSolidName(s)`: control characters out, trimmed, at most 60 UTF-16 units (a STEP solid's name).
pub fn clean_solid_name(s: &str) -> String {
    let v: String = s.chars().filter(|c| !((*c as u32) <= 0x1f || *c as u32 == 0x7f)).collect();
    crate::js::slice16(crate::js::trim(&v), 60)
}

/// `readMeshFile(bytes, name)`: the size cap, then the format by name / magic, then STL, OBJ or 3MF. The file's units
/// and axes stay as they are.
pub fn read_mesh_file(bytes: &[u8], name: &str) -> Result<MeshData, MeshError> {
    if bytes.len() > MAX_BYTES {
        return Err(MeshError::at("mesh.err.too_big", "mb", ((MAX_BYTES / 1048576) as f64).round()));
    }
    match mesh_format(name, bytes) {
        Some("stl") => read_stl(bytes),
        Some("obj") => read_obj(bytes),
        Some("3mf") => read_3mf(bytes),
        _ => Err(MeshError::key("mesh.err.unknown_kind")),
    }
}

/// Exact surfaces kept with one imported body (`MAX_ROUND`).
pub const MAX_ROUND: usize = 200_000;

fn vec3_ok(v: Option<&serde_json::Value>) -> bool {
    let a = crate::jv::arr(v);
    a.len() == 3 && a.iter().all(|x| x.as_f64().is_some_and(|n| n.is_finite() && n.abs() < 1e12))
}

fn dir_ok(v: Option<&serde_json::Value>) -> bool {
    let a = crate::jv::arr(v);
    vec3_ok(v) && {
        let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
        ((g(0) * g(0) + g(1) * g(1) + g(2) * g(2)).sqrt() - 1.0).abs() < 1e-6
    }
}

fn pos_ok(v: Option<&serde_json::Value>) -> bool {
    v.and_then(|x| x.as_f64()).is_some_and(|n| n.is_finite() && n > 0.0 && n < 1e12)
}

/// One exact surface (`readSurf`): the kind's fields checked; None when it is not one we know.
pub fn read_surf(q: &serde_json::Value) -> Option<serde_json::Value> {
    if !q.is_object() {
        return None;
    }
    let ty = crate::jv::s(q, "type");
    let ok = match ty {
        "plane" => dir_ok(q.get("n")) && vec3_ok(q.get("o")),
        "cylinder" => vec3_ok(q.get("o")) && dir_ok(q.get("d")) && pos_ok(q.get("r")),
        "cone" => vec3_ok(q.get("o")) && dir_ok(q.get("d")) && pos_ok(q.get("k")),
        "sphere" => vec3_ok(q.get("c")) && pos_ok(q.get("r")),
        "torus" => vec3_ok(q.get("c")) && dir_ok(q.get("d")) && pos_ok(q.get("R")) && pos_ok(q.get("r")),
        _ => false,
    };
    ok.then(|| q.clone())
}

/// `readRound({s, n}, triSurf)`: the surfaces checked and kept as they came; any unknown surface or out-of-range
/// triangle number gives None (the body is then its triangles alone, never an error).
pub fn read_round(surfs: &[serde_json::Value], n: usize, tri_surf: &[i64]) -> Option<(Vec<serde_json::Value>, Vec<i64>)> {
    if surfs.is_empty() || surfs.len() > MAX_ROUND || tri_surf.len() != n {
        return None;
    }
    let mut out = Vec::with_capacity(surfs.len());
    for q in surfs {
        out.push(read_surf(q)?);
    }
    let len = out.len() as i64;
    if tri_surf.iter().any(|&k| k < -1 || k >= len) {
        return None;
    }
    Some((out, tri_surf.to_vec()))
}

fn b64_decode(s: &str) -> Result<Vec<u8>, ()> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0u32;
    for ch in s.bytes() {
        let v = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return Err(()),
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// A kept mesh decoded with its flat faces (`meshOf(m)` without the JS module's four-entry cache).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshOf {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub tri_plane: Vec<i32>,
    pub planes: Vec<FlatPlane>,
    pub round: Option<(Vec<serde_json::Value>, Vec<i64>)>,
}

/// `meshOf(m)`: the decoded kept mesh plus its flat faces (what the mesh kernel's import feature builds from).
pub fn mesh_of(m: &serde_json::Value) -> Result<MeshOf, MeshError> {
    let d = decode_mesh(m)?;
    let pr = planar_regions(&d.positions, &d.indices);
    Ok(MeshOf { positions: d.positions, indices: d.indices, tri_plane: pr.tri_plane, planes: pr.planes, round: d.round })
}

/// `encodeMesh({positions, indices, round})`: the repaired mesh as the part file keeps it — counts, base64 float32
/// vertices, base64 uint32 indices, and with a round the checked surfaces `s` and per-triangle numbers `f`.
pub fn encode_mesh(positions: &[f64], indices: &[u32], round: Option<(&[serde_json::Value], &[i64])>) -> serde_json::Value {
    let nv = positions.len() / 3;
    let nt = indices.len() / 3;
    let vb: Vec<u8> = positions.iter().flat_map(|x| (*x as f32).to_le_bytes()).collect();
    let ib: Vec<u8> = indices.iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut out = serde_json::json!({
        "nv": nv, "nt": nt, "v": crate::script5::base64(&vb), "i": crate::script5::base64(&ib)
    });
    if let Some((surfs, tri)) = round
        && let Some((s, f)) = read_round(surfs, nt, tri)
    {
        let fb: Vec<u8> = f.iter().flat_map(|x| (*x as i32).to_le_bytes()).collect();
        crate::jv::set(&mut out, "s", serde_json::Value::Array(s));
        crate::jv::set(&mut out, "f", crate::script5::base64(&fb).into());
    }
    out
}

/// A kept mesh, read back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DecodedMesh {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub round: Option<(Vec<serde_json::Value>, Vec<i64>)>,
}

/// `decodeMesh(m)`: the mesh a part file keeps, checked as untrusted — counts against the data, every index in
/// range, every number finite; anything wrong is `mesh.err.kept_bad`.
pub fn decode_mesh(m: &serde_json::Value) -> Result<DecodedMesh, MeshError> {
    let bad = || MeshError::key("mesh.err.kept_bad");
    let int = |k: &str| m.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite() && x.fract() == 0.0);
    let nv = int("nv").filter(|x| *x >= 3.0 && *x <= (3 * MAX_TRIS) as f64).ok_or_else(bad)? as usize;
    let nt = int("nt").filter(|x| *x >= 1.0 && *x <= MAX_TRIS as f64).ok_or_else(bad)? as usize;
    let vs = m.get("v").and_then(|x| x.as_str()).ok_or_else(bad)?;
    let is = m.get("i").and_then(|x| x.as_str()).ok_or_else(bad)?;
    let blen = |bytes: usize, groups: usize| 4usize.saturating_mul((bytes.saturating_add(groups - 1)) / groups);
    if vs.len() != blen(nv * 12, 3) || is.len() != blen(nt * 12, 3) {
        return Err(bad());
    }
    let vb = b64_decode(vs).map_err(|_| bad())?;
    let ib = b64_decode(is).map_err(|_| bad())?;
    if vb.len() != nv * 12 || ib.len() != nt * 12 {
        return Err(bad());
    }
    let mut positions = Vec::with_capacity(nv * 3);
    for k in 0..nv * 3 {
        let x = f64::from(f32::from_le_bytes([vb[k * 4], vb[k * 4 + 1], vb[k * 4 + 2], vb[k * 4 + 3]]));
        if !x.is_finite() {
            return Err(bad());
        }
        positions.push(x);
    }
    let mut indices = Vec::with_capacity(nt * 3);
    for k in 0..nt * 3 {
        let x = u32::from_le_bytes([ib[k * 4], ib[k * 4 + 1], ib[k * 4 + 2], ib[k * 4 + 3]]);
        if x as usize >= nv {
            return Err(bad());
        }
        indices.push(x);
    }
    let mut round = None;
    if let (Some(sv), Some(fs)) = (m.get("s").and_then(|x| x.as_array()), m.get("f").and_then(|x| x.as_str()))
        && fs.len() == blen(nt * 4, 3)
        && let Ok(fb) = b64_decode(fs)
        && fb.len() == nt * 4
    {
        let tf: Vec<i64> =
            (0..nt).map(|k| i64::from(i32::from_le_bytes([fb[k * 4], fb[k * 4 + 1], fb[k * 4 + 2], fb[k * 4 + 3]]))).collect();
        round = read_round(sv, nt, &tf);
    }
    Ok(DecodedMesh { positions, indices, round })
}

// ---- repair -----------------------------------------------------------------------------------------------------------

fn f_at(v: &[f64], i: usize) -> f64 {
    v.get(i).copied().unwrap_or(f64::NAN)
}
fn u_at(v: &[u32], i: usize) -> u32 {
    v.get(i).copied().unwrap_or(0)
}
fn pt3(p: &[f64], i: u32) -> [f64; 3] {
    let k = i as usize * 3;
    [f_at(p, k), f_at(p, k + 1), f_at(p, k + 2)]
}
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm3(a: [f64; 3]) -> f64 {
    crate::js::hypot3(a[0], a[1], a[2])
}

/// `sizeOf(P).size`: the bounding box diagonal, at least 1e-12.
fn mesh_size(p: &[f64]) -> f64 {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut i = 0usize;
    while i + 2 < p.len() {
        for k in 0..3 {
            let v = f_at(p, i + k);
            if v < lo[k] {
                lo[k] = v;
            }
            if v > hi[k] {
                hi[k] = v;
            }
        }
        i += 3;
    }
    crate::js::max(1e-12, crate::js::hypot3(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]))
}

/// JS `ToInt32`.
fn to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc();
    let m = t % 4_294_967_296.0;
    let m = if m < 0.0 { m + 4_294_967_296.0 } else { m };
    (m as u32) as i32
}

/// The weld grid's numeric hash: `(imul(x, 73856093) ^ imul(y, 19349663) ^ imul(z, 83492791)) | 0`.
fn grid_key(c: [f64; 3]) -> i32 {
    to_i32(c[0]).wrapping_mul(73_856_093) ^ to_i32(c[1]).wrapping_mul(19_349_663) ^ to_i32(c[2]).wrapping_mul(83_492_791)
}

/// `weld(P, tol, only)`: merge points within `tol`; returns old index → representative old index.
fn weld(p: &[f64], tol: f64, only: Option<&[u8]>) -> Vec<usize> {
    let n = p.len() / 3;
    let mut map: Vec<usize> = (0..n).collect();
    let cell = crate::js::max(4.0 * tol, 1e-300);
    let mut grid: HashMap<i32, Vec<usize>> = HashMap::new();
    for i in 0..n {
        if let Some(o) = only
            && o.get(i).copied().unwrap_or(0) == 0
        {
            continue;
        }
        let q = [f_at(p, i * 3), f_at(p, i * 3 + 1), f_at(p, i * 3 + 2)];
        let mut c = [0.0f64; 3];
        let mut near: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for k in 0..3 {
            c[k] = (q[k] / cell).floor();
            let off = q[k] - c[k] * cell;
            near[k] = if off < tol {
                if cell - off < tol { vec![0.0, -1.0, 1.0] } else { vec![0.0, -1.0] }
            } else if cell - off < tol {
                vec![0.0, 1.0]
            } else {
                vec![0.0]
            };
        }
        let mut hit: Option<usize> = None;
        let mut best = tol * tol;
        for &dx in &near[0] {
            for &dy in &near[1] {
                for &dz in &near[2] {
                    let key = grid_key([c[0] + dx, c[1] + dy, c[2] + dz]);
                    if let Some(l) = grid.get(&key) {
                        for &j in l {
                            let a = f_at(p, j * 3) - q[0];
                            let b = f_at(p, j * 3 + 1) - q[1];
                            let d2 = f_at(p, j * 3 + 2) - q[2];
                            let d = a * a + b * b + d2 * d2;
                            let better = d <= best
                                && match hit {
                                    None => true,
                                    Some(h) => d < best || j < h,
                                };
                            if better {
                                best = d;
                                hit = Some(j);
                            }
                        }
                    }
                }
            }
        }
        if let Some(h) = hit {
            map[i] = h;
            continue;
        }
        grid.entry(grid_key(c)).or_default().push(i);
    }
    map
}

fn ekey(u: u32, v: u32) -> u64 {
    if u < v { ((u64::from(u)) << 32) | u64::from(v) } else { ((u64::from(v)) << 32) | u64::from(u) }
}
fn dkey(u: u32, v: u32) -> u64 {
    ((u64::from(u)) << 32) | u64::from(v)
}

struct Census {
    open: Vec<(u32, u32)>,
    non_manifold: i64,
}

/// `edgeCensus(I)`: directed boundary half-edges and edges used by more than two triangles.
fn edge_census(i: &[u32]) -> Census {
    let nt = i.len() / 3;
    let mut und: HashMap<u64, usize> = HashMap::new();
    let mut order: Vec<u64> = Vec::new();
    let mut dir: HashSet<u64> = HashSet::new();
    for t in 0..nt {
        for k in 0..3 {
            let u = u_at(i, t * 3 + k);
            let v = u_at(i, t * 3 + (k + 1) % 3);
            let key = ekey(u, v);
            if let Some(c) = und.get_mut(&key) {
                *c += 1;
            } else {
                und.insert(key, 1);
                order.push(key);
            }
            dir.insert(dkey(u, v));
        }
    }
    let mut open = Vec::new();
    let mut non_manifold = 0i64;
    for key in order {
        let c = und.get(&key).copied().unwrap_or(0);
        if c > 2 {
            non_manifold += 1;
            continue;
        }
        if c != 1 {
            continue;
        }
        let a = (key >> 32) as u32;
        let b = (key & 0xffff_ffff) as u32;
        if dir.contains(&dkey(a, b)) {
            open.push((a, b));
        } else {
            open.push((b, a));
        }
    }
    Census { open, non_manifold }
}

struct Cleaned {
    i: Vec<u32>,
    degenerate: i64,
    duplicates: i64,
    tag: Option<Vec<i64>>,
}

#[derive(Clone, Copy)]
struct TriRec {
    tri: [u32; 3],
    par: i64,
    gone: bool,
    tag: i64,
}

/// `cleanTris(P, I, areaTol, tag)`: drop triangles with a repeated corner or no area, and doubled ones (two the same
/// way: one kept; opposite ways: both go).
fn clean_tris(p: &[f64], i: &[u32], area_tol: f64, tag: Option<&[i64]>) -> Cleaned {
    let nt = i.len() / 3;
    let mut out: Vec<TriRec> = Vec::new();
    let mut seen: HashMap<(u32, u32, u32), usize> = HashMap::new();
    let mut degenerate = 0i64;
    let mut duplicates = 0i64;
    for t in 0..nt {
        let a = u_at(i, t * 3);
        let b = u_at(i, t * 3 + 1);
        let c = u_at(i, t * 3 + 2);
        if a == b || b == c || a == c {
            degenerate += 1;
            continue;
        }
        let pa = pt3(p, a);
        let pb = pt3(p, b);
        let pc = pt3(p, c);
        let ux = pb[0] - pa[0];
        let uy = pb[1] - pa[1];
        let uz = pb[2] - pa[2];
        let vx = pc[0] - pa[0];
        let vy = pc[1] - pa[1];
        let vz = pc[2] - pa[2];
        let ar = crate::js::hypot3(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx) / 2.0;
        if !(ar > area_tol) {
            degenerate += 1;
            continue;
        }
        let mut s = [a, b, c];
        s.sort_unstable();
        let key = (s[0], s[1], s[2]);
        let par = (i64::from(a < b) + i64::from(b < c) + i64::from(c < a)) & 1;
        let tg = tag.map_or(-1, |x| x.get(t).copied().unwrap_or(-1));
        if let Some(&idx) = seen.get(&key) {
            duplicates += 1;
            if let Some(prev) = out.get_mut(idx)
                && prev.par != par
            {
                prev.gone = true;
            }
            continue;
        }
        seen.insert(key, out.len());
        out.push(TriRec { tri: [a, b, c], par, gone: false, tag: tg });
    }
    let mut keep: Vec<u32> = Vec::new();
    let mut kept: Vec<i64> = Vec::new();
    for r in &out {
        if r.gone {
            duplicates += 1;
            continue;
        }
        keep.extend_from_slice(&r.tri);
        kept.push(r.tag);
    }
    Cleaned { i: keep, degenerate, duplicates, tag: if tag.is_some() { Some(kept) } else { None } }
}

/// `boundaryLoops(open)`: boundary half-edges chained into loops.
fn boundary_loops(open: &[(u32, u32)]) -> Vec<Vec<u32>> {
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(u, v) in open {
        next.entry(u).or_default().push(v);
    }
    let mut used: HashSet<u64> = HashSet::new();
    let mut loops = Vec::new();
    for &(u0, v0) in open {
        if used.contains(&dkey(u0, v0)) {
            continue;
        }
        let mut lp = vec![u0];
        let (mut u, mut v) = (u0, v0);
        let mut ok = false;
        for _ in 0..=open.len() {
            used.insert(dkey(u, v));
            if v == u0 {
                ok = true;
                break;
            }
            lp.push(v);
            let mut nx: Option<u32> = None;
            if let Some(list) = next.get(&v) {
                for &w in list {
                    if !used.contains(&dkey(v, w)) {
                        nx = Some(w);
                        break;
                    }
                }
            }
            match nx {
                Some(w) => {
                    u = v;
                    v = w;
                }
                None => break,
            }
        }
        if ok && lp.len() >= 3 {
            loops.push(lp);
        }
    }
    loops
}

fn cross2(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// `fillLoop(P, loop, addPoint)`: ear clipping in the loop's best plane; a centre fan when the projection folds.
fn fill_loop(p: &[f64], lp: &[u32], add_point: &mut dyn FnMut([f64; 3]) -> u32) -> Vec<[u32; 3]> {
    let pts: Vec<[f64; 3]> = lp.iter().map(|&i| pt3(p, i)).collect();
    let mut n = [0.0f64; 3];
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let nl = norm3(n);
    let mut tris: Vec<[u32; 3]> = Vec::new();
    if nl > 0.0 {
        let nn = [n[0] / nl, n[1] / nl, n[2] / nl];
        let ax = if nn[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let mut x = cross3(nn, ax);
        let xl = norm3(x);
        for k in 0..3 {
            x[k] /= xl;
        }
        let y = cross3(nn, x);
        let mut q: Vec<[f64; 2]> = pts.iter().map(|q| [dot3(*q, x), dot3(*q, y)]).collect();
        q.reverse();
        let mut ids: Vec<u32> = lp.iter().rev().copied().collect();
        let mut area = 0.0;
        for i in 0..q.len() {
            let a = q[i];
            let b = q[(i + 1) % q.len()];
            area += a[0] * b[1] - b[0] * a[1];
        }
        if area < 0.0 {
            q.reverse();
            ids.reverse();
        }
        let flip = area < 0.0;
        let mut live: Vec<usize> = (0..q.len()).collect();
        let limit = 4 * q.len() * q.len();
        let mut guard = 0usize;
        while live.len() > 3 && guard < limit {
            guard += 1;
            let mut cut: Option<usize> = None;
            for i in 0..live.len() {
                let ia = live[(i + live.len() - 1) % live.len()];
                let ib = live[i];
                let ic = live[(i + 1) % live.len()];
                let a = q[ia];
                let b = q[ib];
                let c = q[ic];
                if cross2(a, b, c) <= 0.0 {
                    continue;
                }
                let mut inside = false;
                for &j in &live {
                    if j == ia || j == ib || j == ic {
                        continue;
                    }
                    let pt = q[j];
                    if cross2(a, b, pt) >= 0.0 && cross2(b, c, pt) >= 0.0 && cross2(c, a, pt) >= 0.0 {
                        inside = true;
                        break;
                    }
                }
                if !inside {
                    cut = Some(i);
                    break;
                }
            }
            let Some(cut) = cut else {
                tris.clear();
                break;
            };
            let ia = live[(cut + live.len() - 1) % live.len()];
            let ib = live[cut];
            let ic = live[(cut + 1) % live.len()];
            if flip {
                tris.push([ids[ic], ids[ib], ids[ia]]);
            } else {
                tris.push([ids[ia], ids[ib], ids[ic]]);
            }
            live.remove(cut);
        }
        if live.len() == 3 && (!tris.is_empty() || q.len() == 3) {
            let ia = live[0];
            let ib = live[1];
            let ic = live[2];
            if flip {
                tris.push([ids[ic], ids[ib], ids[ia]]);
            } else {
                tris.push([ids[ia], ids[ib], ids[ic]]);
            }
            return tris;
        }
    }
    // a fan from the loop's centre (a warped or self-crossing hole)
    let mut c = [0.0f64; 3];
    for q in &pts {
        c[0] += q[0];
        c[1] += q[1];
        c[2] += q[2];
    }
    let l = pts.len().max(1) as f64;
    let ci = add_point([c[0] / l, c[1] / l, c[2] / l]);
    let mut out = Vec::new();
    for i in 0..lp.len() {
        out.push([lp[(i + 1) % lp.len()], lp[i], ci]);
    }
    out
}

fn newell_center(pts: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    let mut n = [0.0f64; 3];
    let mut c = [0.0f64; 3];
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        for k in 0..3 {
            c[k] += a[k] / pts.len() as f64;
        }
    }
    (n, c)
}

/// `flatLoop(P, loop, tol)`: every point of the loop within `tol` of the loop's own best plane.
fn flat_loop(p: &[f64], lp: &[u32], tol: f64) -> bool {
    let pts: Vec<[f64; 3]> = lp.iter().map(|&i| pt3(p, i)).collect();
    let (n, c) = newell_center(&pts);
    let l = norm3(n);
    if !(l > 0.0) {
        return false;
    }
    pts.iter().all(|q| {
        let d = (q[0] - c[0]) * n[0] + (q[1] - c[1]) * n[1] + (q[2] - c[2]) * n[2];
        d.abs() / l <= tol
    })
}

fn plane_of(p: &[f64], lp: &[u32], tol: f64) -> Option<([f64; 3], [f64; 3])> {
    if !flat_loop(p, lp, tol) {
        return None;
    }
    let mut n = [0.0f64; 3];
    let mut c = [0.0f64; 3];
    for i in 0..lp.len() {
        let a = lp[i] as usize * 3;
        let b = lp[(i + 1) % lp.len()] as usize * 3;
        n[0] += (f_at(p, a + 1) - f_at(p, b + 1)) * (f_at(p, a + 2) + f_at(p, b + 2));
        n[1] += (f_at(p, a + 2) - f_at(p, b + 2)) * (f_at(p, a) + f_at(p, b));
        n[2] += (f_at(p, a) - f_at(p, b)) * (f_at(p, a + 1) + f_at(p, b + 1));
        for k in 0..3 {
            c[k] += f_at(p, a + k) / lp.len() as f64;
        }
    }
    let l = norm3(n);
    if !(l > 0.0) {
        return None;
    }
    Some(([n[0] / l, n[1] / l, n[2] / l], c))
}

fn tri_has(i: &[u32], t: usize, u: u32, v: u32) -> bool {
    for k in 0..3 {
        if u_at(i, t * 3 + k) == u && u_at(i, t * 3 + (k + 1) % 3) == v {
            return true;
        }
    }
    false
}

/// `orient(P, I)`: turn triangles so neighbours agree, then each closed shell so it encloses volume.
fn orient(p: &[f64], i: &mut [u32]) -> (i64, i64) {
    let nt = i.len() / 3;
    let mut edge_tris: HashMap<u64, Vec<usize>> = HashMap::new();
    for t in 0..nt {
        for k in 0..3 {
            let key = ekey(u_at(i, t * 3 + k), u_at(i, t * 3 + (k + 1) % 3));
            edge_tris.entry(key).or_default().push(t);
        }
    }
    let mut turned = vec![0u8; nt];
    let mut shell = vec![-1i64; nt];
    let mut shells = 0i64;
    let mut shell_tris: Vec<Vec<usize>> = Vec::new();
    let swap = |i: &mut [u32], t: usize| {
        let a = u_at(i, t * 3 + 1);
        let b = u_at(i, t * 3 + 2);
        if let Some(x) = i.get_mut(t * 3 + 1) {
            *x = b;
        }
        if let Some(x) = i.get_mut(t * 3 + 2) {
            *x = a;
        }
    };
    for s0 in 0..nt {
        if shell[s0] >= 0 {
            continue;
        }
        let id = shells;
        shells += 1;
        let mut list = vec![s0];
        let mut q = vec![s0];
        shell[s0] = id;
        while let Some(t) = q.pop() {
            for k in 0..3 {
                let u = u_at(i, t * 3 + k);
                let v = u_at(i, t * 3 + (k + 1) % 3);
                let Some(l) = edge_tris.get(&ekey(u, v)) else { continue };
                if l.len() != 2 {
                    continue;
                }
                let o = if l.first() == Some(&t) { l.get(1).copied().unwrap_or(0) } else { l.first().copied().unwrap_or(0) };
                if shell[o] >= 0 {
                    continue;
                }
                if tri_has(i, o, u, v) {
                    swap(i, o);
                    if let Some(x) = turned.get_mut(o) {
                        *x ^= 1;
                    }
                }
                shell[o] = id;
                list.push(o);
                q.push(o);
            }
        }
        shell_tris.push(list);
    }
    for list in &shell_tris {
        let Some(&first) = list.first() else { continue };
        let o = pt3(p, u_at(i, first * 3));
        let mut vol = 0.0;
        for &t in list {
            let a = pt3(p, u_at(i, t * 3));
            let b = pt3(p, u_at(i, t * 3 + 1));
            let c = pt3(p, u_at(i, t * 3 + 2));
            let ax = a[0] - o[0];
            let ay = a[1] - o[1];
            let az = a[2] - o[2];
            let bx = b[0] - o[0];
            let by = b[1] - o[1];
            let bz = b[2] - o[2];
            let cx = c[0] - o[0];
            let cy = c[1] - o[1];
            let cz = c[2] - o[2];
            vol += ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx);
        }
        if vol < 0.0 {
            for &t in list {
                swap(i, t);
                if let Some(x) = turned.get_mut(t) {
                    *x ^= 1;
                }
            }
        }
    }
    let flipped = turned.iter().map(|&x| i64::from(x)).sum();
    (flipped, shells)
}

/// `compact(P, I)`: points no triangle uses go; indices renumbered.
fn compact(p: &[f64], i: &[u32]) -> (Vec<f64>, Vec<u32>) {
    let nv = p.len() / 3;
    let mut map = vec![-1i64; nv];
    let mut pos: Vec<f64> = Vec::new();
    let mut out = vec![0u32; i.len()];
    for (k, &v) in i.iter().enumerate() {
        let vi = v as usize;
        let m = map.get(vi).copied().unwrap_or(-1);
        let ni = if m < 0 {
            let idx = (pos.len() / 3) as i64;
            if let Some(slot) = map.get_mut(vi) {
                *slot = idx;
            }
            pos.extend_from_slice(&[f_at(p, vi * 3), f_at(p, vi * 3 + 1), f_at(p, vi * 3 + 2)]);
            idx
        } else {
            m
        };
        if let Some(slot) = out.get_mut(k) {
            *slot = ni as u32;
        }
    }
    (pos, out)
}

/// Holes up to this many edges are filled.
pub const HOLE_MAX_EDGES: usize = 2000;
/// … and no wider than this share of the mesh's size.
pub const HOLE_MAX_SPAN: f64 = 0.25;

/// What `repairMesh` returns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RepairedMesh {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub report: Report,
    pub round: Option<(Vec<serde_json::Value>, Vec<i64>)>,
}

/// `repairMesh({positions, indices, triTag, surfs}, {gap})`: weld, drop degenerate / doubled triangles, close small
/// gaps, fill small holes, orient every shell consistently and outward.
pub fn repair_mesh(
    positions: &[f64],
    indices: &[u32],
    tri_tag: Option<&[i64]>,
    surfs: Option<&[serde_json::Value]>,
    gap: Option<f64>,
) -> Result<RepairedMesh, MeshError> {
    let mut p = positions.to_vec();
    let mut i = indices.to_vec();
    let mut tag: Option<Vec<i64>> = if let (Some(tt), Some(sv)) = (tri_tag, surfs)
        && !sv.is_empty()
        && tt.len() == indices.len() / 3
    {
        Some(tt.to_vec())
    } else {
        None
    };
    let mut report = Report::default();
    // points that are not numbers: their triangles go
    let nv0 = p.len() / 3;
    let mut bad = vec![0u8; nv0];
    for k in 0..nv0 {
        let x = f_at(&p, k * 3);
        let y = f_at(&p, k * 3 + 1);
        let z = f_at(&p, k * 3 + 2);
        if !(x.is_finite() && y.is_finite() && z.is_finite()) {
            if let Some(slot) = bad.get_mut(k) {
                *slot = 1;
            }
        }
    }
    if bad.iter().any(|&x| x == 1) {
        let mut keep: Vec<u32> = Vec::new();
        let mut keep_tag: Vec<i64> = Vec::new();
        for t in 0..i.len() / 3 {
            let a = u_at(&i, t * 3) as usize;
            let b = u_at(&i, t * 3 + 1) as usize;
            let c = u_at(&i, t * 3 + 2) as usize;
            let ok =
                bad.get(a).copied().unwrap_or(0) == 0 && bad.get(b).copied().unwrap_or(0) == 0 && bad.get(c).copied().unwrap_or(0) == 0;
            if ok {
                keep.extend_from_slice(&[a as u32, b as u32, c as u32]);
                if let Some(tg) = &tag {
                    keep_tag.push(tg.get(t).copied().unwrap_or(-1));
                }
            } else {
                report.degenerate += 1;
            }
        }
        i = keep;
        if tag.is_some() {
            tag = Some(keep_tag);
        }
        for k in 0..nv0 {
            if bad.get(k).copied().unwrap_or(0) == 1 {
                for m in 0..3 {
                    if let Some(slot) = p.get_mut(k * 3 + m) {
                        *slot = 0.0;
                    }
                }
            }
        }
    }
    if i.is_empty() {
        return Err(MeshError::key("mesh.err.empty"));
    }
    let size = mesh_size(&compact(&p, &i).0);
    let exact = 1e-7 * size;
    let gap_tol = match gap {
        Some(g) => g,
        None => 1e-3 * size,
    };
    // 1. weld coincident corners (an STL repeats every corner for every triangle)
    {
        let map = weld(&p, exact, None);
        let merged = map.iter().enumerate().filter(|(k, m)| **m != *k).count();
        report.welded = merged as i64;
        for v in &mut i {
            *v = map.get(*v as usize).copied().unwrap_or(0) as u32;
        }
        let c = compact(&p, &i);
        p = c.0;
        i = c.1;
    }
    let area_tol = 1e-14 * size * size;
    let mut cl = clean_tris(&p, &i, area_tol, tag.as_deref());
    i = cl.i;
    tag = cl.tag;
    report.degenerate += cl.degenerate;
    report.duplicates += cl.duplicates;
    // 2. small gaps: boundary points within gapTol of another boundary point are merged
    let mut census = edge_census(&i);
    if !census.open.is_empty() && gap_tol > exact {
        let mut on_edge = vec![0u8; p.len() / 3];
        for &(u, v) in &census.open {
            if let Some(slot) = on_edge.get_mut(u as usize) {
                *slot = 1;
            }
            if let Some(slot) = on_edge.get_mut(v as usize) {
                *slot = 1;
            }
        }
        let map = weld(&p, gap_tol, Some(&on_edge));
        let merged = map.iter().enumerate().filter(|(k, m)| **m != *k).count();
        if merged > 0 {
            for v in &mut i {
                *v = map.get(*v as usize).copied().unwrap_or(0) as u32;
            }
            cl = clean_tris(&p, &i, area_tol, tag.as_deref());
            i = cl.i;
            tag = cl.tag;
            report.degenerate += cl.degenerate;
            report.duplicates += cl.duplicates;
            let before = census.open.len();
            census = edge_census(&i);
            report.gaps_closed = (before as i64 - census.open.len() as i64).max(0);
        }
    }
    // 3. orient first, so every hole's border runs one way round; then fill the holes small enough
    let o1 = orient(&p, &mut i);
    census = edge_census(&i);
    if !census.open.is_empty() {
        let mut pos = p.clone();
        let extra: Vec<u32>;
        {
            let mut extra_v: Vec<u32> = Vec::new();
            let loops = boundary_loops(&census.open);
            let planes: Vec<Option<([f64; 3], [f64; 3])>> = loops.iter().map(|lp| plane_of(&p, lp, 1e-5 * size)).collect();
            let shared: Vec<bool> = (0..loops.len())
                .map(|i| {
                    planes.get(i).and_then(|x| *x).is_some_and(|pi| {
                        planes.iter().enumerate().any(|(j, q)| {
                            j != i
                                && q.is_some_and(|qj| {
                                    (dot3(qj.0, pi.0).abs() - 1.0).abs() < 1e-6
                                        && dot3([qj.1[0] - pi.1[0], qj.1[1] - pi.1[1], qj.1[2] - pi.1[2]], qj.0).abs() <= 1e-5 * size
                                })
                        })
                    })
                })
                .collect();
            for (li, lp) in loops.iter().enumerate() {
                if shared.get(li).copied().unwrap_or(false) {
                    report.holes_left += 1;
                    continue;
                }
                let mut lo = [f64::INFINITY; 3];
                let mut hi = [f64::NEG_INFINITY; 3];
                for &v in lp {
                    let q = pt3(&p, v);
                    for k in 0..3 {
                        lo[k] = crate::js::min(lo[k], q[k]);
                        hi[k] = crate::js::max(hi[k], q[k]);
                    }
                }
                let span = crate::js::hypot3(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
                if lp.len() > HOLE_MAX_EDGES || (span > HOLE_MAX_SPAN * size && !flat_loop(&p, lp, 1e-5 * size)) {
                    report.holes_left += 1;
                    continue;
                }
                let tris = fill_loop(&p, lp, &mut |q: [f64; 3]| {
                    pos.push(q[0]);
                    pos.push(q[1]);
                    pos.push(q[2]);
                    ((pos.len() / 3) - 1) as u32
                });
                for tr in tris {
                    extra_v.extend_from_slice(&tr);
                }
                report.holes_filled += 1;
            }
            extra = extra_v;
        }
        if !extra.is_empty() {
            p = pos;
            let mut all = Vec::with_capacity(i.len() + extra.len());
            all.extend_from_slice(&i);
            all.extend_from_slice(&extra);
            let mut all_tag: Option<Vec<i64>> = None;
            if let Some(tg) = &tag {
                let mut at = vec![-1i64; all.len() / 3];
                for (k, &x) in tg.iter().enumerate() {
                    if let Some(slot) = at.get_mut(k) {
                        *slot = x;
                    }
                }
                all_tag = Some(at);
            }
            cl = clean_tris(&p, &all, area_tol, all_tag.as_deref());
            i = cl.i;
            tag = cl.tag;
            census = edge_census(&i);
        }
    }
    // holes the loop walk could not close (pinched boundaries) count too
    if !census.open.is_empty() && report.holes_left == 0 {
        report.holes_left = (boundary_loops(&census.open).len() as i64).max(1);
    }
    let o = orient(&p, &mut i);
    report.flipped = o1.0 + o.0;
    report.shells = o.1;
    let c = compact(&p, &i);
    p = c.0;
    i = c.1;
    report.open_edges = census.open.len() as i64;
    report.non_manifold = census.non_manifold;
    report.vertices = (p.len() / 3) as i64;
    report.triangles = (i.len() / 3) as i64;
    report.closed = census.open.is_empty() && census.non_manifold == 0;
    let round = match (&tag, surfs) {
        (Some(tg), Some(sv)) if tg.len() == i.len() / 3 && tg.iter().any(|&x| x >= 0) => Some((sv.to_vec(), tg.clone())),
        _ => None,
    };
    Ok(RepairedMesh { positions: p, indices: i, report, round })
}

// ---- flat faces -------------------------------------------------------------------------------------------------------

/// Degrees between neighbouring triangles' normals on one flat face.
pub const FLAT_ANGLE: f64 = 0.05;
/// Degrees: a flat face's border is mostly edges at least this sharp.
pub const SHARP_ANGLE: f64 = 20.0;
/// Named flat faces kept (the largest).
pub const MAX_FLATS: usize = 2000;

/// One named flat face: its plane's unit normal and a point on it, its area and triangle count.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatPlane {
    pub n: [f64; 3],
    pub o: [f64; 3],
    pub area: f64,
    pub tris: usize,
}

/// What `planarRegions` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanarRegions {
    /// The plane index of each triangle, or −1.
    pub tri_plane: Vec<i32>,
    pub planes: Vec<FlatPlane>,
}

fn find_root(parent: &mut [usize], mut x: usize) -> usize {
    while parent.get(x).copied() != Some(x) {
        let p = parent.get(x).copied().unwrap_or(x);
        let pp = parent.get(p).copied().unwrap_or(p);
        if let Some(slot) = parent.get_mut(x) {
            *slot = pp;
        }
        x = pp;
    }
    x
}

#[derive(Clone, Copy)]
enum EdgeVal {
    One(usize),
    Two(usize, usize),
    Many,
}

/// `planarRegions(P, I)`: flat faces merged across their triangles, then every region on one plane sharing an index.
pub fn planar_regions(p: &[f64], i: &[u32]) -> PlanarRegions {
    let nt = i.len() / 3;
    let size = mesh_size(p);
    let tol = 2e-6 * size + 1e-7;
    let cos_a = crate::js::cos(FLAT_ANGLE * std::f64::consts::PI / 180.0);
    let mut n = vec![0.0f64; nt * 3];
    let mut a = vec![0.0f64; nt];
    for t in 0..nt {
        let pa = pt3(p, u_at(i, t * 3));
        let pb = pt3(p, u_at(i, t * 3 + 1));
        let pc = pt3(p, u_at(i, t * 3 + 2));
        let ux = pb[0] - pa[0];
        let uy = pb[1] - pa[1];
        let uz = pb[2] - pa[2];
        let vx = pc[0] - pa[0];
        let vy = pc[1] - pa[1];
        let vz = pc[2] - pa[2];
        let nx = uy * vz - uz * vy;
        let ny = uz * vx - ux * vz;
        let nz = ux * vy - uy * vx;
        let l = crate::js::hypot3(nx, ny, nz);
        if let Some(slot) = a.get_mut(t) {
            *slot = l / 2.0;
        }
        if l > 0.0 {
            if let Some(slot) = n.get_mut(t * 3) {
                *slot = nx / l;
            }
            if let Some(slot) = n.get_mut(t * 3 + 1) {
                *slot = ny / l;
            }
            if let Some(slot) = n.get_mut(t * 3 + 2) {
                *slot = nz / l;
            }
        }
    }
    let n_tri = |t: usize| [f_at(&n, t * 3), f_at(&n, t * 3 + 1), f_at(&n, t * 3 + 2)];
    let mut parent: Vec<usize> = (0..nt).collect();
    let mut edge_tris: HashMap<u64, EdgeVal> = HashMap::new();
    let mut order: Vec<u64> = Vec::new();
    for t in 0..nt {
        for k in 0..3 {
            let key = ekey(u_at(i, t * 3 + k), u_at(i, t * 3 + (k + 1) % 3));
            match edge_tris.get(&key).copied() {
                None => {
                    edge_tris.insert(key, EdgeVal::One(t));
                    order.push(key);
                }
                Some(EdgeVal::Many) => {}
                Some(EdgeVal::Two(_, _)) => {
                    edge_tris.insert(key, EdgeVal::Many);
                }
                Some(EdgeVal::One(s)) => {
                    edge_tris.insert(key, EdgeVal::Two(s, t));
                    let ns = n_tri(s);
                    let ntg = n_tri(t);
                    let d = dot3(ns, ntg);
                    if d < cos_a {
                        continue;
                    }
                    let o = pt3(p, u_at(i, s * 3));
                    let mut ok = true;
                    for q in 0..3 {
                        if !ok {
                            break;
                        }
                        let v = pt3(p, u_at(i, t * 3 + q));
                        ok = ((v[0] - o[0]) * ns[0] + (v[1] - o[1]) * ns[1] + (v[2] - o[2]) * ns[2]).abs() <= tol;
                    }
                    if ok {
                        let rs = find_root(&mut parent, s);
                        let rt = find_root(&mut parent, t);
                        if rs != rt {
                            if let Some(slot) = parent.get_mut(rs) {
                                *slot = rt;
                            }
                        }
                    }
                }
            }
        }
    }
    // each region's border: how much of its length is a sharp edge (>= SHARP_ANGLE, or open)
    let cos_s = crate::js::cos(SHARP_ANGLE * std::f64::consts::PI / 180.0);
    let mut border: HashMap<usize, [f64; 2]> = HashMap::new();
    let add_b = |r: usize, len: f64, sharp: bool, border: &mut HashMap<usize, [f64; 2]>| {
        let b = border.entry(r).or_insert([0.0, 0.0]);
        b[1] += len;
        if sharp {
            b[0] += len;
        }
    };
    for key in &order {
        let Some(l) = edge_tris.get(key).copied() else { continue };
        let u = (key >> 32) as u32;
        let v = (*key & 0xffff_ffff) as u32;
        let pu = pt3(p, u);
        let pv = pt3(p, v);
        let len = crate::js::hypot3(pu[0] - pv[0], pu[1] - pv[1], pu[2] - pv[2]);
        match l {
            EdgeVal::Many => continue,
            EdgeVal::One(t) => {
                let r = find_root(&mut parent, t);
                add_b(r, len, true, &mut border);
            }
            EdgeVal::Two(s, t) => {
                let rs = find_root(&mut parent, s);
                let rt = find_root(&mut parent, t);
                if rs == rt {
                    continue;
                }
                let sharp = dot3(n_tri(s), n_tri(t)) < cos_s;
                add_b(rs, len, sharp, &mut border);
                add_b(rt, len, sharp, &mut border);
            }
        }
    }
    // regions: area-weighted normal and centre, then every corner checked against that plane
    struct Reg {
        root: usize,
        tris: Vec<usize>,
        area: f64,
        n: [f64; 3],
        c: [f64; 3],
    }
    let mut reg: HashMap<usize, usize> = HashMap::new();
    let mut regs: Vec<Reg> = Vec::new();
    for t in 0..nt {
        let r = find_root(&mut parent, t);
        let idx = match reg.get(&r) {
            Some(&x) => x,
            None => {
                let x = regs.len();
                reg.insert(r, x);
                regs.push(Reg { root: r, tris: Vec::new(), area: 0.0, n: [0.0; 3], c: [0.0; 3] });
                x
            }
        };
        let g = &mut regs[idx];
        g.tris.push(t);
        let at = f_at(&a, t);
        g.area += at;
        let nt_ = n_tri(t);
        for k in 0..3 {
            g.n[k] += nt_[k] * at;
            let p1 = f_at(p, u_at(i, t * 3) as usize * 3 + k);
            let p2 = f_at(p, u_at(i, t * 3 + 1) as usize * 3 + k);
            let p3 = f_at(p, u_at(i, t * 3 + 2) as usize * 3 + k);
            g.c[k] += (p1 + p2 + p3) / 3.0 * at;
        }
    }
    struct Flat {
        n: [f64; 3],
        c: [f64; 3],
        area: f64,
        tris: Vec<usize>,
    }
    let mut flats: Vec<Flat> = Vec::new();
    for g in &regs {
        if !(g.area > 0.0) {
            continue;
        }
        if let Some(b) = border.get(&g.root)
            && b[1] > 0.0
            && b[0] < 0.5 * b[1]
        {
            continue;
        }
        let nl = norm3(g.n);
        if !(nl > 0.0) {
            continue;
        }
        let nn = [g.n[0] / nl, g.n[1] / nl, g.n[2] / nl];
        let cc = [g.c[0] / g.area, g.c[1] / g.area, g.c[2] / g.area];
        let mut ok = true;
        for &t in &g.tris {
            for q in 0..3 {
                if !ok {
                    break;
                }
                let v = pt3(p, u_at(i, t * 3 + q));
                ok = ((v[0] - cc[0]) * nn[0] + (v[1] - cc[1]) * nn[1] + (v[2] - cc[2]) * nn[2]).abs() <= 4.0 * tol;
            }
            if !ok {
                break;
            }
        }
        if ok {
            flats.push(Flat { n: nn, c: cc, area: g.area, tris: g.tris.clone() });
        }
    }
    flats.sort_by(|a, b| {
        b.area
            .partial_cmp(&a.area)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.c[0].partial_cmp(&b.c[0]).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.c[1].partial_cmp(&b.c[1]).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.c[2].partial_cmp(&b.c[2]).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut planes: Vec<FlatPlane> = Vec::new();
    let mut tri_plane = vec![-1i32; nt];
    for f in flats {
        let mut k: Option<usize> = None;
        for (pi, q) in planes.iter().enumerate() {
            let d = dot3(q.n, f.n);
            let off = (f.c[0] - q.o[0]) * q.n[0] + (f.c[1] - q.o[1]) * q.n[1] + (f.c[2] - q.o[2]) * q.n[2];
            if d > cos_a && off.abs() <= 4.0 * tol {
                k = Some(pi);
                break;
            }
        }
        let k = match k {
            Some(k) => k,
            None => {
                if planes.len() >= MAX_FLATS {
                    continue;
                }
                planes.push(FlatPlane { n: f.n, o: f.c, area: 0.0, tris: 0 });
                planes.len() - 1
            }
        };
        if let Some(q) = planes.get_mut(k) {
            q.area += f.area;
            q.tris += f.tris.len();
        }
        for t in f.tris {
            if let Some(slot) = tri_plane.get_mut(t) {
                *slot = k as i32;
            }
        }
    }
    PlanarRegions { tri_plane, planes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_format_comes_from_the_name_then_the_bytes() {
        assert_eq!(mesh_format("a.STL", &[]), Some("stl"));
        assert_eq!(mesh_format("dir/b.obj", &[]), Some("obj"));
        assert_eq!(mesh_format("", &[0x50, 0x4b, 3, 4]), Some("3mf"));
        assert_eq!(mesh_format("", &[0x50, 0x4b]), None);
        assert_eq!(mesh_format("c.txt", &[]), None);
    }

    #[test]
    fn ascii_and_binary_stl_read_as_triangles() {
        let ascii = "solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid t\n";
        let m = read_stl(ascii.as_bytes()).unwrap_or_default();
        assert_eq!(m.indices, vec![0, 1, 2]);
        assert_eq!(m.positions, vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        assert_eq!(m.objects, 1);
        // one binary triangle: 80 header bytes, count, normal + 3 corners (12 floats), attribute
        let mut b = vec![0u8; 84];
        b.get_mut(80..84).map(|s| s.copy_from_slice(&1u32.to_le_bytes()));
        for _ in 0..12 {
            b.extend_from_slice(&1.5f32.to_le_bytes());
        }
        b.extend_from_slice(&0u16.to_le_bytes());
        let m = read_stl(&b).unwrap_or_default();
        assert_eq!(m.indices, vec![0, 1, 2]);
        assert_eq!(m.positions.len(), 9);
        // a cut-off binary file keeps the size message; junk says it is neither
        let mut cut = b.clone();
        cut.truncate(100);
        assert_eq!(read_stl(&cut).err().map(|e| e.key), Some("mesh.err.stl_size"));
        assert_eq!(read_stl(b"hello").err().map(|e| e.key), Some("mesh.err.stl_bad"));
    }

    #[test]
    fn obj_reads_points_and_fans_faces() {
        let obj = "o one\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n# comment\nf -4 -2 -1\n";
        let m = read_obj(obj.as_bytes()).unwrap_or_default();
        assert_eq!(m.positions.len(), 12);
        assert_eq!(m.indices.len(), 9);
        assert_eq!(m.indices.get(..6).map(|s| s.to_vec()), Some(vec![0, 1, 2, 0, 2, 3]));
        assert_eq!(m.objects, 1);
        assert_eq!(read_obj(b"v 0 0 0\n").err().map(|e| e.key), Some("mesh.err.no_faces"));
        assert_eq!(read_obj(b"f 1 2 3\n").err().map(|e| e.key), Some("mesh.err.empty"));
        let bad = read_obj(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\nf 1 2 3\n");
        let m = bad.unwrap_or_default();
        assert_eq!(m.notes.first().map(|n| n.key), Some("mesh.note.skipped_faces"));
    }

    #[test]
    fn mesh_errors_carry_their_words() {
        let e = MeshError::at("mesh.err.too_many", "max", MAX_TRIS as f64);
        assert!(e.message().contains("3000000"));
    }

    #[test]
    fn the_report_reads_numbers_and_lists_its_lines() {
        let r = read_report(&serde_json::json!({"vertices": 8, "triangles": 12, "welded": 3, "closed": true, "shells": 2, "bad": 4}));
        let r = r.unwrap_or_default();
        assert_eq!((r.vertices, r.triangles, r.welded, r.shells, r.closed), (8, 12, 3, 2, true));
        assert_eq!(read_report(&serde_json::json!({})).map(|x| x.vertices), Some(0));
        assert!(read_report(&serde_json::json!([])).is_none());
        let lines = report_lines(&r, &[]);
        let keys: Vec<&str> = lines.iter().map(|n| n.key).collect();
        assert_eq!(keys, vec!["mesh.rep.welded", "mesh.rep.shells"]);
        let open = Report { vertices: 4, triangles: 2, holes_left: 1, open_edges: 3, non_manifold: 2, closed: false, ..Report::default() };
        let ls = report_lines(&open, &[Note { key: "mesh.note.skipped_faces", vars: vec![("n", 1.0)] }]);
        let keys: Vec<&str> = ls.iter().map(|n| n.key).collect();
        assert_eq!(keys, vec!["mesh.note.skipped_faces", "mesh.rep.holes_left", "mesh.rep.non_manifold"]);
        assert_eq!(ls.get(1).map(|n| n.vars.clone()), Some(vec![("n", 1.0), ("edges", 3.0)]));
    }

    #[test]
    fn a_sealed_mesh_is_checked_not_repaired() {
        let pos = vec![0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0];
        let closed_idx = vec![0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3];
        let r = sealed_mesh(&pos, &closed_idx).unwrap_or_default();
        assert_eq!((r.vertices, r.triangles, r.open_edges, r.non_manifold, r.shells, r.closed), (4, 4, 0, 0, 1, true));
        let open_idx = vec![0, 2, 1, 0, 1, 3];
        let r = sealed_mesh(&pos, &open_idx).unwrap_or_default();
        assert!(!r.closed && r.open_edges > 0 && r.shells == 1);
        assert_eq!(sealed_mesh(&pos, &[]).err().map(|e| e.key), Some("mesh.err.empty"));
        // two separate closed tetrahedra: two shells
        let mut two = closed_idx.clone();
        for &i in &closed_idx {
            two.push(i + 4);
        }
        let mut pos2 = pos.clone();
        pos2.extend(pos.iter().map(|x| x + 1.0));
        let r = sealed_mesh(&pos2, &two).unwrap_or_default();
        assert_eq!((r.shells, r.closed), (2, true));
    }

    #[test]
    fn solid_names_lose_control_characters_and_stop_at_60() {
        assert_eq!(clean_solid_name("  a\u{0}b\u{7f}c  "), "abc");
        assert_eq!(clean_solid_name(&"x".repeat(80)).len(), 60);
        assert_eq!(clean_solid_name(""), "");
    }

    #[test]
    fn read_mesh_file_checks_the_size_and_dispatches() {
        let m = read_mesh_file(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n", "a.obj").unwrap_or_default();
        assert_eq!(m.indices, vec![0, 1, 2]);
        assert_eq!(read_mesh_file(b"x", "a.txt").err().map(|e| e.key), Some("mesh.err.unknown_kind"));
        assert_eq!(read_mesh_file(&[0x50, 0x4b, 3, 4], "").err().map(|e| e.key), Some("mesh.err.zip_bad"));
    }

    #[test]
    fn exact_surfaces_are_checked_before_they_are_kept() {
        let plane = serde_json::json!({"type": "plane", "n": [0, 0, 1], "o": [0, 0, 0]});
        let cyl = serde_json::json!({"type": "cylinder", "o": [0, 0, 0], "d": [0, 0, 1], "r": 2});
        let (s, f) = read_round(&[plane.clone(), cyl], 2, &[0, -1]).unwrap_or_default();
        assert_eq!(s.len(), 2);
        assert_eq!(f, vec![0, -1]);
        assert!(read_round(&[serde_json::json!({"type": "nope"})], 1, &[-1]).is_none());
        assert!(read_round(&[plane.clone()], 1, &[1]).is_none());
        assert!(read_round(&[], 0, &[]).is_none());
        assert!(read_surf(&serde_json::json!({"type": "sphere", "c": [0, 0, 0], "r": -1})).is_none());
    }

    #[test]
    fn a_kept_mesh_round_trips_and_bad_data_is_refused() {
        let pos = vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let idx = vec![0, 1, 2];
        let surf = serde_json::json!({"type": "plane", "n": [0, 0, 1], "o": [0, 0, 0]});
        let m = encode_mesh(&pos, &idx, Some((&[surf], &[0])));
        let d = decode_mesh(&m).unwrap_or_default();
        assert_eq!(d.positions, pos);
        assert_eq!(d.indices, idx);
        assert!(d.round.is_some());
        let plain = encode_mesh(&pos, &idx, None);
        assert!(decode_mesh(&plain).unwrap_or_default().round.is_none());
        assert_eq!(decode_mesh(&serde_json::json!({"nv": 1, "nt": 1, "v": "", "i": ""})).err().map(|e| e.key), Some("mesh.err.kept_bad"));
        let mut bad = plain.clone();
        crate::jv::set(
            &mut bad,
            "i",
            crate::script5::base64(&[9u32.to_le_bytes(), 0u32.to_le_bytes(), 0u32.to_le_bytes()].concat()).into(),
        );
        assert_eq!(decode_mesh(&bad).err().map(|e| e.key), Some("mesh.err.kept_bad"));
    }

    fn tetra() -> (Vec<f64>, Vec<u32>) {
        (vec![0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0], vec![0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3])
    }

    fn unwelded_tetra() -> (Vec<f64>, Vec<u32>) {
        let (tp, ti) = tetra();
        let mut up = Vec::new();
        let mut ui = Vec::new();
        for t in 0..4usize {
            for k in 0..3usize {
                let v = ti[t * 3 + k] as usize;
                up.extend_from_slice(&[tp[v * 3], tp[v * 3 + 1], tp[v * 3 + 2]]);
                ui.push((t * 3 + k) as u32);
            }
        }
        (up, ui)
    }

    fn box_hole() -> (Vec<f64>, Vec<u32>) {
        let cp = vec![
            0.0, 0.0, 10.0, 10.0, 0.0, 10.0, 10.0, 10.0, 10.0, 0.0, 10.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 10.0, 0.0, 10.0, 0.0, 0.0,
            10.0, 0.0, 10.0, 0.0, 10.0, 10.0, 0.0, 10.0, 10.0, 10.0, 0.0, 10.0, 10.0, 0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 10.0, 10.0, 0.0,
            0.0, 10.0, 10.0, 0.0, 0.0, 10.0, 10.0, 0.0, 10.0, 10.0, 10.0, 10.0, 0.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0,
        ];
        let ci = vec![
            0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15, 16, 17, 18, 16, 18, 19, 0, 1, 2, 0, 3, 2, 20,
            21, 22,
        ];
        (cp, ci)
    }

    #[test]
    fn repair_welds_doubled_corners_and_orients_a_tetrahedron() {
        let (tp, ti) = tetra();
        let r = repair_mesh(&tp, &ti, None, None, None).unwrap_or_default();
        assert_eq!(r.report, Report { vertices: 4, triangles: 4, shells: 1, closed: true, ..Report::default() });
        assert_eq!(r.positions, vec![0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 10.0, 0.0, 0.0, 0.0, 0.0, 10.0]);
        assert_eq!(r.indices, vec![0, 1, 2, 0, 2, 3, 0, 3, 1, 2, 1, 3]);
        let (up, ui) = unwelded_tetra();
        let r = repair_mesh(&up, &ui, None, None, None).unwrap_or_default();
        assert_eq!(r.report, Report { vertices: 4, triangles: 4, welded: 8, shells: 1, closed: true, ..Report::default() });
        assert_eq!(r.indices, vec![0, 1, 2, 0, 2, 3, 0, 3, 1, 2, 1, 3]);
        // each triangle keeps its exact surface through the repair
        let surfs = vec![
            serde_json::json!({"type": "plane", "n": [1, 0, 0], "o": [0, 0, 0]}),
            serde_json::json!({"type": "plane", "n": [0, 1, 0], "o": [0, 0, 0]}),
            serde_json::json!({"type": "plane", "n": [0, 0, 1], "o": [0, 0, 0]}),
            serde_json::json!({"type": "plane", "n": [0, 0.5, 0.5], "o": [0, 0, 0]}),
        ];
        let r = repair_mesh(&up, &ui, Some(&[0, 1, 2, 3]), Some(&surfs), None).unwrap_or_default();
        assert_eq!(r.report.welded, 8);
        assert_eq!(r.round.as_ref().map(|(s, f)| (s.len(), f.clone())), Some((4, vec![0, 1, 2, 3])));
    }

    #[test]
    fn repair_fills_a_missing_face_and_drops_junk_triangles() {
        let (cp, ci) = box_hole();
        let r = repair_mesh(&cp, &ci, None, None, None).unwrap_or_default();
        assert_eq!(
            r.report,
            Report {
                vertices: 8,
                triangles: 12,
                welded: 14,
                degenerate: 1,
                duplicates: 3,
                holes_filled: 2,
                flipped: 4,
                shells: 1,
                closed: true,
                ..Report::default()
            }
        );
        assert_eq!(
            r.positions,
            vec![
                0.0, 0.0, 10.0, 10.0, 0.0, 10.0, 10.0, 10.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 10.0, 10.0, 0.0, 0.0,
                10.0, 10.0
            ]
        );
        assert_eq!(
            r.indices,
            vec![0, 1, 2, 3, 4, 1, 3, 1, 0, 5, 2, 6, 5, 7, 2, 3, 7, 5, 3, 0, 7, 4, 6, 2, 4, 2, 1, 7, 0, 2, 4, 3, 5, 5, 6, 4]
        );
        // a triangle using a point that is not a number goes; the point is zeroed and unused afterward
        let mut np = cp.clone();
        let mut ni = ci.clone();
        let bad = (np.len() / 3) as u32;
        np.extend_from_slice(&[f64::NAN, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        ni.extend_from_slice(&[bad, bad + 1, bad + 2]);
        let r = repair_mesh(&np, &ni, None, None, None).unwrap_or_default();
        assert_eq!((r.report.welded, r.report.degenerate, r.report.vertices, r.report.closed), (15, 2, 8, true));
        assert_eq!(repair_mesh(&[], &[], None, None, None).err().map(|e| e.key), Some("mesh.err.empty"));
    }

    #[test]
    fn repair_closes_a_small_gap_unless_the_gap_is_asked_smaller() {
        let (tp, ti) = tetra();
        let mut hp = tp.clone();
        hp.extend_from_slice(&[10.0, 0.0, 0.01]);
        let mut hi = ti.clone();
        hi[9] = 4;
        let r = repair_mesh(&hp, &hi, None, None, None).unwrap_or_default();
        assert_eq!((r.report.gaps_closed, r.report.vertices, r.report.triangles, r.report.closed), (4, 4, 4, true));
        assert_eq!(r.indices, vec![0, 1, 2, 0, 2, 3, 0, 3, 1, 2, 1, 3]);
        let r = repair_mesh(&hp, &hi, None, None, Some(0.001)).unwrap_or_default();
        assert_eq!(
            (r.report.gaps_closed, r.report.vertices, r.report.open_edges, r.report.holes_left, r.report.closed),
            (0, 5, 4, 1, false)
        );
    }

    #[test]
    fn flat_faces_merge_and_share_one_plane() {
        let (tp, ti) = tetra();
        let pr = planar_regions(&tp, &ti);
        assert_eq!(pr.tri_plane, vec![3, 2, 1, 0]);
        assert_eq!(pr.planes.len(), 4);
        assert_eq!(pr.planes.iter().map(|p| p.tris).collect::<Vec<_>>(), vec![1, 1, 1, 1]);
        if let Some(first) = pr.planes.first() {
            assert!((first.area - 86.602_540_378_443_86).abs() < 1e-9);
            assert!((first.n[0] - 1.0 / 3.0_f64.sqrt()).abs() < 1e-12);
            assert!((first.o[0] - 10.0 / 3.0).abs() < 1e-12);
        }
        let (cp, ci) = box_hole();
        let pr = planar_regions(&cp, &ci);
        assert_eq!(pr.tri_plane, vec![0, 0, 2, 2, 3, 3, 1, 1, 4, 4, 0, 5, -1]);
        assert_eq!(pr.planes.len(), 6);
        assert_eq!(pr.planes.first().map(|p| (p.area, p.tris)), Some((150.0, 3)));
        assert_eq!(pr.planes.get(5).map(|p| (p.area, p.tris)), Some((50.0, 1)));
        // a sphere-like fan of many small angles is not a flat face (each facet's border is not mostly sharp)
        let mut sp = Vec::new();
        let mut si = Vec::new();
        let n = 24usize;
        for k in 0..n {
            let a = 2.0 * std::f64::consts::PI * (k as f64) / (n as f64);
            sp.extend_from_slice(&[a.cos() * 10.0, a.sin() * 10.0, 0.0]);
            sp.extend_from_slice(&[a.cos() * 10.0, a.sin() * 10.0, 10.0]);
        }
        for k in 0..n {
            let a = 2 * k;
            let b = ((k + 1) % n) * 2;
            si.extend_from_slice(&[a as u32, b as u32, (b + 1) as u32, a as u32, (b + 1) as u32, (a + 1) as u32]);
        }
        let pr = planar_regions(&sp, &si);
        assert!(pr.planes.is_empty());
    }

    fn put_u16(v: &mut Vec<u8>, x: u16) {
        v.extend_from_slice(&x.to_le_bytes());
    }
    fn put_u32(v: &mut Vec<u8>, x: u32) {
        v.extend_from_slice(&x.to_le_bytes());
    }

    /// A zip archive with the given entries: (name, payload, method, uncompressed size, flags).
    fn build_zip(entries: &[(&str, Vec<u8>, u16, usize, u16)]) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();
        for (name, payload, method, usize_, flags) in entries {
            let nb = name.as_bytes();
            let off = out.len() as u32;
            put_u32(&mut out, 0x0403_4b50);
            put_u16(&mut out, 20);
            put_u16(&mut out, *flags);
            put_u16(&mut out, *method);
            put_u16(&mut out, 0);
            put_u16(&mut out, 0);
            put_u32(&mut out, 0);
            put_u32(&mut out, payload.len() as u32);
            put_u32(&mut out, *usize_ as u32);
            put_u16(&mut out, nb.len() as u16);
            put_u16(&mut out, 0);
            out.extend_from_slice(nb);
            out.extend_from_slice(payload);
            put_u32(&mut central, 0x0201_4b50);
            put_u16(&mut central, 20);
            put_u16(&mut central, 20);
            put_u16(&mut central, *flags);
            put_u16(&mut central, *method);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u32(&mut central, 0);
            put_u32(&mut central, payload.len() as u32);
            put_u32(&mut central, *usize_ as u32);
            put_u16(&mut central, nb.len() as u16);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u32(&mut central, 0);
            put_u32(&mut central, off);
            central.extend_from_slice(nb);
        }
        let cd_at = out.len() as u32;
        let cd_len = central.len() as u32;
        out.extend_from_slice(&central);
        put_u32(&mut out, 0x0605_4b50);
        put_u16(&mut out, 0);
        put_u16(&mut out, 0);
        put_u16(&mut out, entries.len() as u16);
        put_u16(&mut out, entries.len() as u16);
        put_u32(&mut out, cd_len);
        put_u32(&mut out, cd_at);
        put_u16(&mut out, 0);
        out
    }

    const MODEL_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<resources>
<object id="1" type="model"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="10" y="0" z="0"/><vertex x="0" y="10" z="0"/></vertices><triangles><triangle v1="0" v2="2" v3="1"/></triangles></mesh></object>
<object id="2" type="model"><components><component objectid="1" transform="1 0 0 0 1 0 0 0 1 10 20 30"/></components></object>
<object id="3" type="support"><mesh><vertices><vertex x="1" y="1" z="1"/><vertex x="2" y="1" z="1"/><vertex x="1" y="2" z="1"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object>
</resources>
<build><item objectid="2"/><item objectid="3"/></build>
</model>
"#;

    #[test]
    fn a_3mf_is_unpacked_and_its_components_placed() {
        let z = build_zip(&[("3D/3dmodel.model", MODEL_XML.as_bytes().to_vec(), 0, MODEL_XML.len(), 0)]);
        let m = read_3mf(&z).unwrap_or_default();
        assert_eq!(m.positions, vec![10.0, 20.0, 30.0, 20.0, 20.0, 30.0, 10.0, 30.0, 30.0]);
        assert_eq!(m.indices, vec![0, 2, 1]);
        assert_eq!((m.unit, m.objects), (Some("mm"), 1));
        assert_eq!(m.notes, vec![Note { key: "mesh.note.3mf_skipped", vars: vec![("n", 1.0)] }]);
        let m2 = read_mesh_file(&z, "part.3mf").unwrap_or_default();
        assert_eq!(m2.indices, vec![0, 2, 1]);
        // a deflated model reads the same
        let deflated = miniz_oxide::deflate::compress_to_vec(MODEL_XML.as_bytes(), 6);
        let z = build_zip(&[("3D/3dmodel.model", deflated, 8, MODEL_XML.len(), 0)]);
        let m = read_3mf(&z).unwrap_or_default();
        assert_eq!(m.positions, vec![10.0, 20.0, 30.0, 20.0, 20.0, 30.0, 10.0, 30.0, 30.0]);
        // the root model path comes from _rels/.rels; the root unit scales a part file in another unit
        let rels = r#"<Relationships><Relationship Target="/3D/3dmodel.model" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;
        let z = build_zip(&[
            ("_rels/.rels", rels.as_bytes().to_vec(), 0, rels.len(), 0),
            ("3D/3dmodel.model", MODEL_XML.replace("millimeter", "inch").into_bytes(), 0, MODEL_XML.replace("millimeter", "inch").len(), 0),
        ]);
        let m = read_3mf(&z).unwrap_or_default();
        assert_eq!((m.unit, m.objects), (Some("in"), 1));
        assert_eq!(m.positions, vec![10.0, 20.0, 30.0, 20.0, 20.0, 30.0, 10.0, 30.0, 30.0]);
    }

    #[test]
    fn a_broken_or_hostile_3mf_says_which_part_is_wrong() {
        assert_eq!(read_3mf(&[1, 2, 3]).err().map(|e| e.key), Some("mesh.err.zip_bad"));
        let z = build_zip(&[("x.txt", b"hi".to_vec(), 0, 2, 0)]);
        assert_eq!(read_3mf(&z).err().map(|e| e.key), Some("mesh.err.3mf_no_model"));
        let bad_unit = MODEL_XML.replace("millimeter", "furlong");
        let z = build_zip(&[("3D/3dmodel.model", bad_unit.clone().into_bytes(), 0, bad_unit.len(), 0)]);
        assert_eq!(read_3mf(&z).err().map(|e| e.key), Some("mesh.err.3mf_unit"));
        let no_items = r#"<model unit="millimeter"><resources></resources><build></build></model>"#;
        let z = build_zip(&[("3D/3dmodel.model", no_items.as_bytes().to_vec(), 0, no_items.len(), 0)]);
        assert_eq!(read_3mf(&z).err().map(|e| e.key), Some("mesh.err.3mf_no_items"));
        let z = build_zip(&[("3D/3dmodel.model", b"<foo/>".to_vec(), 0, 6, 0)]);
        assert_eq!(read_3mf(&z).err().map(|e| e.key), Some("mesh.err.3mf_bad"));
        let z = build_zip(&[("3D/3dmodel.model", MODEL_XML.as_bytes().to_vec(), 0, MODEL_XML.len(), 0)]);
        assert_eq!(read_3mf(&z[..40]).err().map(|e| e.key), Some("mesh.err.zip_bad"));
        // a method and encryption the reader does not take
        let z = build_zip(&[("3D/3dmodel.model", MODEL_XML.as_bytes().to_vec(), 12, MODEL_XML.len(), 0)]);
        assert_eq!(read_3mf(&z).err().map(|e| e.key), Some("mesh.err.zip_method"));
        let z = build_zip(&[("3D/3dmodel.model", MODEL_XML.as_bytes().to_vec(), 0, MODEL_XML.len(), 1)]);
        assert_eq!(read_3mf(&z).err().map(|e| e.key), Some("mesh.err.zip_encrypted"));
        // zip64's count marker
        let mut z = build_zip(&[("3D/3dmodel.model", MODEL_XML.as_bytes().to_vec(), 0, MODEL_XML.len(), 0)]);
        let n = z.len();
        z[n - 12..n - 10].copy_from_slice(&0xffffu16.to_le_bytes());
        assert_eq!(read_3mf(&z).err().map(|e| e.key), Some("mesh.err.zip64"));
        let z = build_zip(&[("3D/3dmodel.model", MODEL_XML.as_bytes().to_vec(), 0, MAX_BYTES + 1, 0)]);
        assert_eq!(read_3mf(&z).err().map(|e| e.key), Some("mesh.err.too_big"));
    }

    fn step_fixture() -> serde_json::Value {
        serde_json::json!({
            "solids": [
                {
                    "name": "Body\u{1}",
                    "colour": [1, 0, 0.5],
                    "positions": [0, 0, 0, 1, 0, 0, 0, 1, 0],
                    "indices": [0, 1, 2, 0, 2, 1, 0, 1, 2],
                    "faceColours": [[0.5, 0.5, 0.5], [1, 0, 0.5]],
                    "triFace": [0, 1, 0],
                    "surfs": [
                        {"type": "plane", "n": [0, 0, 1], "o": [0, 0, 0]},
                        {"type": "cylinder", "o": [0, 0, 0], "d": [0, 0, 1], "r": 2},
                        {"type": "plane", "n": [0, 0, 1], "o": [0, 0, 5]}
                    ]
                },
                {"indices": [0, 1, 2], "positions": [0, 0, 0, 2, 0, 0, 0, 2, 0]}
            ],
            "notes": [{"key": "step.note.x", "vars": {"n": 1}}]
        })
    }

    #[test]
    fn step_styles_and_import_styles_match_the_js_module() {
        let step = step_fixture();
        let styles = step_styles(&step).unwrap_or(serde_json::Value::Null);
        assert_eq!(
            crate::jv::stringify(&styles),
            r##"{"solids":[{"name":"Body","colour":"#ff0080","tris":3},{"name":"","tris":1}],"fcol":{"p":["#808080"],"r":[1,0,1,-1,1,0,1,-1]}}"##
        );
        let runs = step_colour_runs(&step).unwrap_or(serde_json::Value::Null);
        assert_eq!(
            crate::jv::stringify(&runs),
            r##"{"solids":[{"name":"","tris":4}],"fcol":{"p":["#808080","#ff0080"],"r":[1,0,1,1,1,0,1,-1]}}"##
        );
        let imported = read_import_styles(&styles, 4);
        assert_eq!(crate::jv::stringify(&imported), crate::jv::stringify(&styles));
        assert_eq!(crate::jv::stringify(&read_import_styles(&styles, 5)), "{}");
        let direct = serde_json::json!({
            "solids": [{"name": " A\u{7f} ", "colour": "#AABBCC", "tris": 2}],
            "fcol": {"p": ["#DDEEFF", "#001122"], "r": [1, 1, 1, 0]}
        });
        assert_eq!(
            crate::jv::stringify(&read_import_styles(&direct, 2)),
            r##"{"solids":[{"name":"A","colour":"#aabbcc","tris":2}],"fcol":{"p":["#ddeeff","#001122"],"r":[1,1,1,0]}}"##
        );
        let bad_colour = serde_json::json!({"solids": [{"name": "A", "colour": "#GGGGGG", "tris": 2}]});
        assert_eq!(crate::jv::stringify(&read_import_styles(&bad_colour, 2)), r##"{"solids":[{"name":"A","tris":2}]}"##);
        assert!(step_styles(&serde_json::json!({"solids": [{"indices": [0, 1, 2]}]})).is_none());
        assert!(step_colour_runs(&serde_json::json!({"solids": [{"indices": [0, 1, 2]}]})).is_none());
    }

    #[test]
    fn mesh_from_step_joins_the_solids_and_keeps_shared_surfaces() {
        let step = step_fixture();
        let m = mesh_from_step(&step).unwrap_or_default();
        assert_eq!(m.format, "step");
        assert_eq!(m.unit, "mm");
        assert_eq!(m.positions, vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 2.0, 0.0]);
        assert_eq!(m.indices, vec![0, 1, 2, 0, 2, 1, 0, 1, 2, 3, 4, 5]);
        assert_eq!(m.tri_tag, Some(vec![0, 1, 0, -1]));
        assert_eq!(m.surfs.as_ref().map(Vec::len), Some(3));
        assert_eq!(m.notes.len(), 1);
        // a face in the same plane shares one surface; the positions and indices carry the solids' offsets
        let dup = serde_json::json!({
            "solids": [
                {"positions": [0, 0, 0, 1, 0, 0, 0, 1, 0], "indices": [0, 1, 2],
                 "surfs": [{"type": "plane", "n": [0, 0, 1], "o": [0, 0, 0]}, {"type": "plane", "n": [0, 0, 1], "o": [0, 0, 7]}],
                 "triFace": [0]},
                {"positions": [0, 0, 0, 1, 0, 0, 0, 1, 0], "indices": [0, 1, 2],
                 "surfs": [{"type": "plane", "n": [0, 0, 1], "o": [0, 0, 0]}, null], "triFace": [0]}
            ],
            "notes": []
        });
        let m = mesh_from_step(&dup).unwrap_or_default();
        assert_eq!(m.surfs.as_ref().map(Vec::len), Some(2));
        assert_eq!(m.tri_tag, Some(vec![0, 0]));
        assert_eq!(m.indices, vec![0, 1, 2, 3, 4, 5]);
    }
}
