//! usdz.js — USDZ packages (the published USDZ specification): an uncompressed, unencrypted zip whose first file is
//! the default layer and whose every file's data starts on a 64-byte boundary. Our own zip code (PKWARE APPNOTE).
//!
//! `read_usdz(bytes, opts)` → `{ names, files, root }`, `write_usdz(entries)` → bytes, `is_zip(bytes)`, `crc32(bytes)`.
//! Refused: compressed or encrypted entries (`unsupported` — the specification forbids them), ZIP64, anything pointing
//! outside the bytes (`damaged`), more entries than `LIMITS.zipEntries` (`too_big`).

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::too_many_lines)]

use crate::usd_codec::{UsdError, damaged, error_of, limits_of, msg, unsupported};
use serde_json::{Value, json};

pub fn is_zip(b: &[u8]) -> bool {
    b.len() >= 4 && b[0] == 0x50 && b[1] == 0x4b && b[2] == 3 && b[3] == 4
}

fn is_layer(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.ends_with(".usda") || l.ends_with(".usdc") || l.ends_with(".usd")
}

/// A USDZ package read: entry names in order, their bytes, and the root layer's name (the first layer entry).
#[derive(Clone, Debug, Default)]
pub struct Usdz {
    pub names: Vec<String>,
    pub files: Vec<(String, Vec<u8>)>,
    pub root: String,
}
impl Usdz {
    pub fn file(&self, name: &str) -> Option<&[u8]> {
        self.files.iter().find(|(n, _)| n == name).map(|(_, b)| b.as_slice())
    }
    pub fn to_value(&self) -> Value {
        json!({
            "names": self.names,
            "files": self.files.iter().map(|(n, b)| (n.clone(), Value::from(base64(b)))).collect::<serde_json::Map<String, Value>>(),
            "root": self.root,
        })
    }
}
/// Base64 text of bytes (for JSON oracles).
pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if c.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// `readUsdz(bytes, opts)`.
pub fn read_usdz(bytes: &[u8], opts: Option<&Value>) -> Result<Usdz, UsdError> {
    let limits = limits_of(opts);
    let bad = || damaged("ccusd.damaged.zip", &json!({}));
    // end of central directory: the last "PK\5\6" within the final 64 KB + 22 bytes
    let mut eocd: Option<usize> = None;
    if bytes.len() >= 22 {
        let lo = bytes.len().saturating_sub(65557);
        let mut i = bytes.len() - 22;
        loop {
            if u32_at(bytes, i) == 0x0605_4b50 {
                eocd = Some(i);
                break;
            }
            if i == lo {
                break;
            }
            i -= 1;
        }
    }
    let Some(eocd) = eocd else { return Err(bad()) };
    let count = u16_at(bytes, eocd + 10);
    let cd_size = u32_at(bytes, eocd + 12);
    let cd_off = u32_at(bytes, eocd + 16);
    if count == 0xffff || cd_off == 0xffff_ffff {
        return Err(unsupported("ccusd.unsupported.zip", &json!({ "name": "ZIP64" })));
    }
    if u64::from(count) > limits.zip_entries {
        return Err(error_of("too_big", msg("ccusd.too_big", &json!({ "what": format!("{count} files") }))));
    }
    if u64::from(cd_off) + u64::from(cd_size) > bytes.len() as u64 {
        return Err(bad());
    }
    let mut names: Vec<String> = Vec::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut p = cd_off as usize;
    for _ in 0..count {
        if p + 46 > bytes.len() || u32_at(bytes, p) != 0x0201_4b50 {
            return Err(bad());
        }
        let flags = u16_at(bytes, p + 8);
        let method = u16_at(bytes, p + 10);
        let csize = u32_at(bytes, p + 20);
        let usize_ = u32_at(bytes, p + 24);
        let nlen = u16_at(bytes, p + 28) as usize;
        let xlen = u16_at(bytes, p + 30) as usize;
        let clen = u16_at(bytes, p + 32) as usize;
        let local = u32_at(bytes, p + 42) as usize;
        if p + 46 + nlen > bytes.len() {
            return Err(bad());
        }
        let name = String::from_utf8_lossy(&bytes[p + 46..p + 46 + nlen]).into_owned();
        p = p.saturating_add(46 + nlen + xlen + clen);
        if name.ends_with('/') {
            continue;
        }
        if flags & 1 != 0 {
            return Err(unsupported("ccusd.unsupported.zip", &json!({ "name": name })));
        }
        if method != 0 {
            return Err(unsupported("ccusd.unsupported.zip", &json!({ "name": name })));
        }
        if csize != usize_ || csize == 0xffff_ffff {
            return Err(unsupported("ccusd.unsupported.zip", &json!({ "name": name })));
        }
        if local + 30 > bytes.len() || u32_at(bytes, local) != 0x0403_4b50 {
            return Err(bad());
        }
        let start = local + 30 + u16_at(bytes, local + 26) as usize + u16_at(bytes, local + 28) as usize;
        if (start as u64) + u64::from(csize) > bytes.len() as u64 {
            return Err(bad());
        }
        if files.iter().any(|(n, _)| *n == name) {
            return Err(bad());
        }
        names.push(name.clone());
        files.push((name, bytes[start..start + csize as usize].to_vec()));
    }
    let root = names.iter().find(|n| is_layer(n)).cloned();
    let Some(root) = root else {
        return Err(error_of("missing", msg("ccusd.missing", &json!({ "name": msg("ccusd.missing.layer", &json!({})) }))));
    };
    Ok(Usdz { names, files, root })
}

/// `crc32(bytes)`: the standard CRC-32 (PKZIP polynomial 0xedb88320), reflected.
pub fn crc32(b: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, slot) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let mut c = 0xffff_ffffu32;
    for &x in b {
        c = table[((c ^ u32::from(x)) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffff_ffff
}

fn bad_scene(why: String) -> UsdError {
    error_of("bad_scene", msg("ccusd.bad_scene", &json!({ "why": why })))
}

/// `writeUsdz([{ name, bytes }])`: the first entry must be a .usda/.usdc/.usd layer.
pub fn write_usdz(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, UsdError> {
    let missing_layer = || bad_scene(msg("ccusd.missing.layer", &json!({})));
    if entries.is_empty() || !is_layer(&entries[0].0) {
        return Err(missing_layer());
    }
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<(Vec<u8>, u32, usize, usize)> = Vec::new();
    let mut off = 0usize;
    let mut seen: Vec<&str> = Vec::new();
    for (name, bytes) in entries {
        if seen.contains(&name.as_str()) {
            return Err(bad_scene(name.clone()));
        }
        seen.push(name.as_str());
        let nb = name.as_bytes();
        let crc = crc32(bytes);
        // pad the extra field so the data starts on a 64-byte boundary (an extra block with id 0x1986, as packagers use)
        let base = off + 30 + nb.len();
        let extra = if base % 64 != 0 {
            let mut e = 64 - (base % 64);
            if e < 4 {
                e += 64;
            }
            e
        } else {
            0
        };
        let mut h = vec![0u8; 30 + nb.len() + extra];
        let put16 = |h: &mut [u8], i: usize, v: u16| h[i..i + 2].copy_from_slice(&v.to_le_bytes());
        let put32 = |h: &mut [u8], i: usize, v: u32| h[i..i + 4].copy_from_slice(&v.to_le_bytes());
        put32(&mut h, 0, 0x0403_4b50);
        put16(&mut h, 4, 20);
        put16(&mut h, 6, 0x800);
        put16(&mut h, 8, 0);
        put16(&mut h, 10, 0);
        put16(&mut h, 12, 0x21);
        put32(&mut h, 14, crc);
        put32(&mut h, 18, bytes.len() as u32);
        put32(&mut h, 22, bytes.len() as u32);
        put16(&mut h, 26, nb.len() as u16);
        put16(&mut h, 28, extra as u16);
        h[30..30 + nb.len()].copy_from_slice(nb);
        if extra > 0 {
            put16(&mut h, 30 + nb.len(), 0x1986);
            put16(&mut h, 32 + nb.len(), (extra - 4) as u16);
        }
        out.extend_from_slice(&h);
        out.extend_from_slice(bytes);
        central.push((nb.to_vec(), crc, bytes.len(), off));
        off += h.len() + bytes.len();
    }
    let cd_start = off;
    for (nb, crc, size, start) in &central {
        let mut h = vec![0u8; 46 + nb.len()];
        let put16 = |h: &mut [u8], i: usize, v: u16| h[i..i + 2].copy_from_slice(&v.to_le_bytes());
        let put32 = |h: &mut [u8], i: usize, v: u32| h[i..i + 4].copy_from_slice(&v.to_le_bytes());
        put32(&mut h, 0, 0x0201_4b50);
        put16(&mut h, 4, 20);
        put16(&mut h, 6, 20);
        put16(&mut h, 8, 0x800);
        put16(&mut h, 10, 0);
        put16(&mut h, 14, 0x21);
        put32(&mut h, 16, *crc);
        put32(&mut h, 20, *size as u32);
        put32(&mut h, 24, *size as u32);
        put16(&mut h, 28, nb.len() as u16);
        put32(&mut h, 42, *start as u32);
        h[46..46 + nb.len()].copy_from_slice(nb);
        out.extend_from_slice(&h);
        off += h.len();
    }
    let mut end = vec![0u8; 22];
    let put16 = |h: &mut [u8], i: usize, v: u16| h[i..i + 2].copy_from_slice(&v.to_le_bytes());
    let put32 = |h: &mut [u8], i: usize, v: u32| h[i..i + 4].copy_from_slice(&v.to_le_bytes());
    put32(&mut end, 0, 0x0605_4b50);
    put16(&mut end, 8, central.len() as u16);
    put16(&mut end, 10, central.len() as u16);
    put32(&mut end, 12, (off - cd_start) as u32);
    put32(&mut end, 16, cd_start as u32);
    out.extend_from_slice(&end);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usd_codec::{UsdError, limits_of};
    use serde_json::{Value, json};

    fn err_json(e: &UsdError) -> Value {
        json!({ "code": e.code, "message": e.message })
    }
    fn eocd_pos(c: &[u8]) -> Option<usize> {
        if c.len() < 22 {
            return None;
        }
        let mut i = c.len() - 22;
        loop {
            if u32_at(c, i) == 0x0605_4b50 {
                return Some(i);
            }
            if i == 0 {
                return None;
            }
            i -= 1;
        }
    }

    #[test]
    fn usdz_oracle() {
        // oracle: node on app/usd/usdz.js (crc32, writeUsdz, readUsdz, isZip and the damaged/unsupported refusals)
        let o: Value = serde_json::from_str(include_str!("../tests/data/usdz_oracle.json")).unwrap_or(Value::Null);
        assert_eq!(Value::from(crc32(&[])), o["crc"]["empty"]);
        assert_eq!(Value::from(crc32(b"hello")), o["crc"]["hello"]);
        let seq: Vec<u8> = (0..300).map(|i| (i & 255) as u8).collect();
        assert_eq!(Value::from(crc32(&seq)), o["crc"]["seq"]);
        let enc = |s: &str| s.as_bytes().to_vec();
        let entries = vec![
            ("scene.usda".to_string(), enc("#usda 1.0\n")),
            ("tex/a.png".to_string(), vec![1, 2, 3, 4, 5]),
            ("tëx/ä.bin".to_string(), (0..130).map(|i| i as u8).collect()),
            ("longer-name-with-length.dat".to_string(), enc("tail")),
        ];
        let w = write_usdz(&entries).expect("write");
        assert_eq!(base64(&w), o["write"]["bytes"].as_str().unwrap_or(""));
        assert_eq!(Value::from(w.len()), o["write"]["size"]);
        let r = read_usdz(&w, None).expect("read");
        assert_eq!(json!(r.names), o["write"]["read"]["names"]);
        assert_eq!(json!(r.root), o["write"]["read"]["root"]);
        for (name, b) in &r.files {
            assert_eq!(base64(b), o["write"]["read"]["files"][name.as_str()].as_str().unwrap_or(""), "{name}");
        }
        assert!(is_zip(&w));
        assert!(!is_zip(b"hello"));
        // write refusals
        assert_eq!(
            err_json(&write_usdz(&[]).err().unwrap_or_else(|| UsdError { code: "none".into(), message: String::new() })),
            o["errs"]["empty"]
        );
        let first = write_usdz(&[("x.txt".to_string(), enc("x"))])
            .err()
            .unwrap_or_else(|| UsdError { code: "none".into(), message: String::new() });
        assert_eq!(err_json(&first), o["errs"]["first"]);
        let dup = write_usdz(&[("a.usda".to_string(), enc("a")), ("a.usda".to_string(), enc("b"))])
            .err()
            .unwrap_or_else(|| UsdError { code: "none".into(), message: String::new() });
        assert_eq!(err_json(&dup), o["errs"]["dup"]);
        // read refusals
        let w1 = write_usdz(&[("a.usda".to_string(), enc("hello world")), ("b.txt".to_string(), enc("x"))]).expect("w1");
        let e =
            |res: Result<Usdz, UsdError>| err_json(&res.err().unwrap_or_else(|| UsdError { code: "none".into(), message: String::new() }));
        assert_eq!(e(read_usdz(b"hello", None)), o["readerrs"]["notzip"]);
        assert_eq!(e(read_usdz(&w1[..10], None)), o["readerrs"]["short"]);
        assert_eq!(e(read_usdz(&w1[..w1.len() - 5], None)), o["readerrs"]["trunc"]);
        let eo = eocd_pos(&w1).unwrap_or(0);
        let cd = u32_at(&w1, eo + 16) as usize;
        let mut c = w1.clone();
        c[cd + 8..cd + 10].copy_from_slice(&1u16.to_le_bytes());
        assert_eq!(e(read_usdz(&c, None)), o["readerrs"]["encrypted"]);
        let mut c = w1.clone();
        c[cd + 10..cd + 12].copy_from_slice(&8u16.to_le_bytes());
        assert_eq!(e(read_usdz(&c, None)), o["readerrs"]["method"]);
        let mut c = w1.clone();
        c[eo + 16..eo + 20].copy_from_slice(&0xffff_ffffu32.to_le_bytes());
        assert_eq!(e(read_usdz(&c, None)), o["readerrs"]["zip64"]);
        assert_eq!(e(read_usdz(&w1, Some(&json!({ "limits": { "zipEntries": 1 } })))), o["readerrs"]["toomany"]);
        let _ = limits_of(None);
        let mut c = w1.clone();
        let needle = b"a.usda";
        for i in 0..c.len().saturating_sub(6) {
            if &c[i..i + 6] == needle {
                c[i + 5] = b'x';
            }
        }
        assert_eq!(e(read_usdz(&c, None)), o["readerrs"]["missing"]);
        let mut c = w1.clone();
        c[eo + 16..eo + 20].copy_from_slice(&999_999u32.to_le_bytes());
        assert_eq!(e(read_usdz(&c, None)), o["readerrs"]["nocd"]);
    }
}
