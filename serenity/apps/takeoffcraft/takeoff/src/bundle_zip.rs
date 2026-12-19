//! `bundle/read.js` `ZipIndex` — the central directory of a zip, read from its end; entries are read one at a time.
//! Errors carry a code: notzip, zip64, broken, toomany, missing, encrypted, toolarge, method.
//!
//!   ZipIndex::open(bytes) → the index (entries, skipped names, ...)
//!   has(name) · names() · size(name)
//!   read(name, max) → the entry's bytes (stored or deflate-raw)

use crate::bundle_read::safe_entry_name;
use cc_m3d::js::slice16;

const MAX_ENTRIES: usize = 20_000;

#[derive(Debug, Clone, PartialEq)]
pub struct ZipEntry {
    pub name: String,
    pub method: u16,
    pub flags: u16,
    pub csize: u32,
    pub usize_: u32,
    pub lho: u32,
}

pub struct ZipIndex {
    data: Vec<u8>,
    pub entries: Vec<ZipEntry>,
    pub skipped: Vec<String>,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

impl ZipIndex {
    /// `ZipIndex.open(input)`: the end of central directory and the entries, with the JS error codes.
    pub fn open(bytes: &[u8]) -> Result<ZipIndex, &'static str> {
        let size = bytes.len();
        if size < 22 {
            return Err("notzip");
        }
        let tail_len = size.min(22 + 65535);
        let tail = &bytes[size - tail_len..];
        let mut e: Option<usize> = None;
        let mut i = tail.len().saturating_sub(22);
        loop {
            if i + 4 <= tail.len() && u32_at(tail, i) == 0x0605_4b50 {
                e = Some(i);
                break;
            }
            if i == 0 {
                break;
            }
            i -= 1;
        }
        let Some(e) = e else { return Err("notzip") };
        let count = u16_at(tail, e + 10) as usize;
        let cd_size = u32_at(tail, e + 12);
        let cd_off = u32_at(tail, e + 16);
        if count == 0xffff || cd_off == 0xffff_ffff || cd_size == 0xffff_ffff {
            return Err("zip64");
        }
        if count > MAX_ENTRIES {
            return Err("toomany");
        }
        if (cd_off as u64 + cd_size as u64) > size as u64 {
            return Err("broken");
        }
        let cd = &bytes[cd_off as usize..cd_off as usize + cd_size as usize];
        let mut entries: Vec<ZipEntry> = Vec::new();
        let mut skipped: Vec<String> = Vec::new();
        let mut p = 0usize;
        for _ in 0..count {
            if p + 46 > cd.len() || u32_at(cd, p) != 0x0201_4b50 {
                return Err("broken");
            }
            let flags = u16_at(cd, p + 8);
            let method = u16_at(cd, p + 10);
            let csize = u32_at(cd, p + 20);
            let usize_ = u32_at(cd, p + 24);
            let nlen = u16_at(cd, p + 28) as usize;
            let xlen = u16_at(cd, p + 30) as usize;
            let clen = u16_at(cd, p + 32) as usize;
            let lho = u32_at(cd, p + 42);
            let name_end = (p + 46 + nlen).min(cd.len());
            let name = String::from_utf8_lossy(cd.get(p + 46..name_end).unwrap_or(&[])).to_string();
            p += 46 + nlen + xlen + clen;
            if name.ends_with('/') {
                continue;
            }
            if !safe_entry_name(&name) {
                skipped.push(slice16(&name, 80));
                continue;
            }
            if csize == 0xffff_ffff || usize_ == 0xffff_ffff || lho == 0xffff_ffff {
                return Err("zip64");
            }
            let entry = ZipEntry { name: name.clone(), method, flags, csize, usize_, lho };
            match entries.iter().position(|x| x.name == name) {
                Some(k) => entries[k] = entry,
                None => entries.push(entry),
            }
        }
        Ok(ZipIndex { data: bytes.to_vec(), entries, skipped })
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.iter().any(|e| e.name == name)
    }

    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    /// `size(name)`: the entry's uncompressed size, 0 when it is not there.
    pub fn size(&self, name: &str) -> f64 {
        self.entries.iter().find(|e| e.name == name).map_or(0.0, |e| e.usize_ as f64)
    }

    /// `read(name, { max })`: the entry's bytes; errors missing, encrypted, toolarge, broken, method.
    pub fn read(&self, name: &str, max: f64) -> Result<Vec<u8>, &'static str> {
        let Some(e) = self.entries.iter().find(|x| x.name == name) else { return Err("missing") };
        if e.flags & 1 != 0 {
            return Err("encrypted");
        }
        if f64::from(e.usize_) > max {
            return Err("toolarge");
        }
        let lho = e.lho as usize;
        if lho + 30 > self.data.len() || u32_at(&self.data, lho) != 0x0403_4b50 {
            return Err("broken");
        }
        let nlen = u16_at(&self.data, lho + 26) as usize;
        let xlen = u16_at(&self.data, lho + 28) as usize;
        let start = lho + 30 + nlen + xlen;
        let end = (start + e.csize as usize).min(self.data.len());
        let raw = self.data.get(start..end).unwrap_or(&[]).to_vec();
        let data: Vec<u8> = match e.method {
            0 => raw,
            8 => miniz_oxide::inflate::decompress_to_vec(&raw).map_err(|_| "broken")?,
            _ => return Err("method"),
        };
        if data.len() != e.usize_ as usize {
            return Err("broken");
        }
        Ok(data)
    }
}
