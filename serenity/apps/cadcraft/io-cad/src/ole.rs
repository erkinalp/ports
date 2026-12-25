//! ole.js — OLE objects in drawings: the MS-CFB compound-file reader and writer, the object's cached picture
//! (a PNG / JPEG / GIF / BMP inside a stream, a device-independent bitmap, a metafile that only wraps one bitmap),
//! the type name, the frame corners in the OLE2FRAME header, and the writer of a pasted picture's object.
//!
//! The function names are the JavaScript ones in snake_case (`readCfb` -> [`read_cfb`]). Input is untrusted: sizes are
//! checked before anything is read (at most 64 MB, 4096 directory entries, a chain longer than the file is a loop). Where the
//! JavaScript throws on a short read, this returns `None`.
//!
//! Not ported (they build editor entities: `oleParts`, `oleForDxf`, `oleFrame`); `olePicture` and `oleMetafile` are here.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::too_many_arguments,
    clippy::collapsible_if
)]

use crate::metafile::{Mf, read_metafile};

const MAGIC: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
const ENDOFCHAIN: u32 = 0xffff_fffe;
const FREESECT: u32 = 0xffff_ffff;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_PICTURE: f64 = 64e6;

// ---- little helpers: every read is checked
pub(crate) fn u8_at(b: &[u8], o: usize) -> Option<u8> {
    b.get(o).copied()
}
pub(crate) fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    let s = b.get(o..o.checked_add(2)?)?;
    Some(u16::from_le_bytes([*s.first()?, *s.get(1)?]))
}
pub(crate) fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    let s = b.get(o..o.checked_add(4)?)?;
    Some(u32::from_le_bytes([*s.first()?, *s.get(1)?, *s.get(2)?, *s.get(3)?]))
}
pub(crate) fn i32_at(b: &[u8], o: usize) -> Option<i32> {
    u32_at(b, o).map(|v| v as i32)
}
pub(crate) fn i16_at(b: &[u8], o: usize) -> Option<i16> {
    u16_at(b, o).map(|v| v as i16)
}
pub(crate) fn f32_at(b: &[u8], o: usize) -> Option<f32> {
    u32_at(b, o).map(f32::from_bits)
}
fn u64_at(b: &[u8], o: usize) -> Option<u64> {
    let s = b.get(o..o.checked_add(8)?)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(s);
    Some(u64::from_le_bytes(a))
}
fn f64_at(b: &[u8], o: usize) -> Option<f64> {
    u64_at(b, o).map(f64::from_bits)
}
fn u32_be_at(b: &[u8], o: usize) -> Option<u32> {
    let s = b.get(o..o.checked_add(4)?)?;
    Some(u32::from_be_bytes([*s.first()?, *s.get(1)?, *s.get(2)?, *s.get(3)?]))
}
fn put(out: &mut [u8], o: usize, v: &[u8]) {
    if let Some(d) = out.get_mut(o..o.saturating_add(v.len())) {
        d.copy_from_slice(v);
    }
}
fn put_u32(out: &mut [u8], o: usize, v: u32) {
    put(out, o, &v.to_le_bytes());
}
fn put_u16(out: &mut [u8], o: usize, v: u16) {
    put(out, o, &v.to_le_bytes());
}
fn tail(b: &[u8], from: usize) -> &[u8] {
    b.get(from..).unwrap_or(&[])
}

/// A picture the object cached: `mime`, the file's bytes, and its size in pixels (0 × 0 for a JPEG: read it with `jpeg_info`).
#[derive(Clone, Debug, PartialEq)]
pub struct Bmp {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

/// The streams of a compound file, in the order the directory tree gives them: (path joined with "/", bytes).
pub type Streams = Vec<(String, Vec<u8>)>;

/// Where the compound file starts in a blob, or `None`.
pub fn find_cfb(b: &[u8]) -> Option<usize> {
    let lim = (b.len() as i64 - 8).min(4096);
    let mut i = 0i64;
    while i <= lim {
        let at = i as usize;
        if b.get(at..at + 8) == Some(&MAGIC[..]) {
            return Some(at);
        }
        i += 1;
    }
    None
}

#[derive(Clone, Debug)]
struct Entry {
    name: String,
    typ: u8,
    left: u32,
    right: u32,
    child: u32,
    start: u32,
    size: u64,
}

struct Cfb<'a> {
    b: &'a [u8],
    s: usize,
    m: usize,
    n_sectors: usize,
    cutoff: u32,
    mini_start: u32,
    n_mini_fat: u32,
    fat: Vec<u32>,
    entries: Vec<Entry>,
    mini: Option<(Vec<u8>, Vec<u32>)>,
    streams: Streams,
    seen: Vec<bool>,
}

fn chain(start: u32, table: &[u32], limit: usize) -> Option<Vec<u32>> {
    let mut out = Vec::new();
    let mut n = start;
    while n != ENDOFCHAIN && n != FREESECT {
        if n as usize >= table.len() || out.len() > limit {
            return None;
        }
        out.push(n);
        n = *table.get(n as usize)?;
    }
    Some(out)
}

impl Cfb<'_> {
    fn sector(&self, n: u32) -> Option<&[u8]> {
        let n = n as usize;
        let at = (n + 1) * self.s;
        if n < self.n_sectors && at + self.s <= self.b.len() { self.b.get(at..at + self.s) } else { None }
    }
    fn big_stream(&self, start: u32, size: u64) -> Option<Vec<u8>> {
        let ch = chain(start, &self.fat, self.n_sectors)?;
        let mut out = Vec::with_capacity(ch.len() * self.s);
        for n in ch {
            out.extend_from_slice(self.sector(n)?);
        }
        out.truncate(size.min(out.len() as u64) as usize);
        Some(out)
    }
    fn load_mini(&mut self) -> bool {
        if self.mini.is_some() {
            return true;
        }
        let Some(root) = self.entries.first().and_then(|e| self.big_stream(e.start, e.size)) else { return false };
        let mf = if self.n_mini_fat != 0 {
            self.big_stream(self.mini_start, u64::from(self.n_mini_fat) * self.s as u64)
        } else {
            Some(Vec::new())
        };
        let Some(mf) = mf else { return false };
        let mut mini_fat = Vec::new();
        let mut i = 0;
        while i + 4 <= mf.len() {
            mini_fat.push(u32_at(&mf, i).unwrap_or(0));
            i += 4;
        }
        self.mini = Some((root, mini_fat));
        true
    }
    fn stream_of(&mut self, e: &Entry) -> Option<Vec<u8>> {
        if e.size > MAX_BYTES as u64 {
            return None;
        }
        if e.size >= u64::from(self.cutoff) {
            return self.big_stream(e.start, e.size);
        }
        if !self.load_mini() {
            return None;
        }
        let m = self.m;
        let (mini, mini_fat) = self.mini.as_ref()?;
        let ch = chain(e.start, mini_fat, mini.len().div_ceil(m))?;
        let mut out = Vec::with_capacity(ch.len() * m);
        for c in ch {
            let c = c as usize;
            if (c + 1) * m > mini.len() {
                return None;
            }
            out.extend_from_slice(mini.get(c * m..(c + 1) * m)?);
        }
        out.truncate(e.size.min(out.len() as u64) as usize);
        Some(out)
    }
    fn walk(&mut self, id: u32, prefix: &str) {
        let idu = id as usize;
        if id == FREESECT || idu >= self.entries.len() || self.seen.get(idu).copied().unwrap_or(true) {
            return;
        }
        if let Some(s) = self.seen.get_mut(idu) {
            *s = true;
        }
        let Some(e) = self.entries.get(idu).cloned() else { return };
        self.walk(e.left, prefix);
        self.walk(e.right, prefix);
        let path = format!("{prefix}{}", e.name);
        if e.typ == 2 {
            if let Some(s) = self.stream_of(&e) {
                if let Some(slot) = self.streams.iter_mut().find(|(n, _)| *n == path) {
                    slot.1 = s;
                } else {
                    self.streams.push((path, s));
                }
            }
        } else if e.typ == 1 {
            self.walk(e.child, &format!("{path}/"));
        }
    }
}

/// `readCfb(bytes)`: the streams of a compound file, or `None` (not a compound file; cut off; too big).
pub fn read_cfb(bytes: &[u8]) -> Option<Streams> {
    if bytes.len() < 512 || bytes.len() > MAX_BYTES {
        return None;
    }
    let at = find_cfb(bytes)?;
    let b = bytes.get(at..)?;
    let major = u16_at(b, 26)?;
    let sector_shift = u16_at(b, 30)?;
    let mini_shift = u16_at(b, 32)?;
    if ![3, 4].contains(&major) || sector_shift != (if major == 3 { 9 } else { 12 }) || mini_shift != 6 {
        return None;
    }
    let s = 1usize << sector_shift;
    let m = 1usize << mini_shift;
    let n_fat = u32_at(b, 44)?;
    let dir_start = u32_at(b, 48)?;
    let cutoff = u32_at(b, 56)?;
    let mini_start = u32_at(b, 60)?;
    let n_mini_fat = u32_at(b, 64)?;
    let dif_start = u32_at(b, 68)?;
    let n_dif = u32_at(b, 72)?;
    let n_sectors = (b.len().checked_sub(s)? / s) + 1;
    let mut c = Cfb {
        b,
        s,
        m,
        n_sectors,
        cutoff,
        mini_start,
        n_mini_fat,
        fat: Vec::new(),
        entries: Vec::new(),
        mini: None,
        streams: Vec::new(),
        seen: Vec::new(),
    };
    // the FAT: sector numbers from the header's 109 slots, then the DIFAT chain
    let mut fat_sectors: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < 109 && (fat_sectors.len() as u64) < u64::from(n_fat) {
        let n = u32_at(b, 76 + 4 * i)?;
        if n != FREESECT {
            fat_sectors.push(n);
        }
        i += 1;
    }
    let (mut d, mut guard) = (dif_start, 0u64);
    while d != ENDOFCHAIN && d != FREESECT && (fat_sectors.len() as u64) < u64::from(n_fat) && {
        let g = guard;
        guard += 1;
        g <= u64::from(n_dif)
    } {
        let sec = c.sector(d)?;
        let mut i = 0;
        while i < s / 4 - 1 && (fat_sectors.len() as u64) < u64::from(n_fat) {
            let n = u32_at(sec, 4 * i)?;
            if n != FREESECT {
                fat_sectors.push(n);
            }
            i += 1;
        }
        d = u32_at(sec, s - 4)?;
    }
    let mut fat = Vec::new();
    for n in fat_sectors {
        let sec = c.sector(n)?;
        for i in 0..s / 4 {
            fat.push(u32_at(sec, 4 * i)?);
        }
    }
    c.fat = fat;
    let dir = c.big_stream(dir_start, n_sectors as u64 * s as u64)?;
    let mut o = 0;
    while o + 128 <= dir.len() && c.entries.len() < MAX_ENTRIES {
        let nlen = i64::from(u16_at(&dir, o + 64)?);
        let mut units: Vec<u16> = Vec::new();
        let mut i = 0i64;
        while i + 2 <= (nlen - 2).max(0) {
            units.push(u16_at(&dir, o + i as usize)?);
            i += 2;
        }
        c.entries.push(Entry {
            name: String::from_utf16_lossy(&units),
            typ: u8_at(&dir, o + 66)?,
            left: u32_at(&dir, o + 68)?,
            right: u32_at(&dir, o + 72)?,
            child: u32_at(&dir, o + 76)?,
            start: u32_at(&dir, o + 116)?,
            size: if major == 3 { u64::from(u32_at(&dir, o + 120)?) } else { u64_at(&dir, o + 120)? },
        });
        o += 128;
    }
    if c.entries.first().map(|e| e.typ) != Some(5) {
        return None;
    }
    c.seen = vec![false; c.entries.len()];
    let root_child = c.entries.first()?.child;
    c.walk(root_child, "");
    Some(c.streams)
}

fn sig(b: &[u8], o: usize, v: &[u8]) -> bool {
    b.get(o..o + v.len()) == Some(v)
}

/// The first picture file (PNG, JPEG, GIF, BMP) found inside a stream's bytes.
fn picture_in(b: &[u8]) -> Option<Bmp> {
    let lim = (b.len() as i64 - 24).min(4096);
    let mut oi = 0i64;
    while oi <= lim {
        let o = oi as usize;
        oi += 1;
        if sig(b, o, &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
            let (w, h) = (u32_be_at(b, o + 16)?, u32_be_at(b, o + 20)?);
            return if w > 0 && h > 0 && f64::from(w) * f64::from(h) <= MAX_PICTURE {
                Some(Bmp { mime: "image/png", bytes: tail(b, o).to_vec(), w, h })
            } else {
                None
            };
        }
        if sig(b, o, &[0xff, 0xd8, 0xff]) {
            return Some(Bmp { mime: "image/jpeg", bytes: tail(b, o).to_vec(), w: 0, h: 0 });
        }
        if sig(b, o, &[0x47, 0x49, 0x46, 0x38]) && matches!(u8_at(b, o + 4), Some(0x37 | 0x39)) && u8_at(b, o + 5) == Some(0x61) {
            return Some(Bmp {
                mime: "image/gif",
                bytes: tail(b, o).to_vec(),
                w: u32::from(u16_at(b, o + 6)?),
                h: u32::from(u16_at(b, o + 8)?),
            });
        }
        if sig(b, o, &[0x42, 0x4d]) && o + 26 <= b.len() {
            let size = u32_at(b, o + 2)? as usize;
            let off = u32_at(b, o + 10)? as usize;
            let hdr = u32_at(b, o + 14)? as usize;
            if (12..=124).contains(&hdr) && off >= 14 + hdr && size > off && o + size <= b.len() {
                let (w, h) = if hdr == 12 {
                    (i64::from(u16_at(b, o + 18)?), i64::from(u16_at(b, o + 20)?))
                } else {
                    (i64::from(i32_at(b, o + 18)?), i64::from(i32_at(b, o + 22)?).abs())
                };
                if w > 0 && h > 0 {
                    return Some(Bmp { mime: "image/bmp", bytes: b.get(o..o + size)?.to_vec(), w: w as u32, h: h as u32 });
                }
            }
        }
    }
    None
}

/// `dibToBmp(dib)`: a device-independent bitmap (a BITMAPINFOHEADER and its pixels, no file header) -> a BMP file.
pub fn dib_to_bmp(dib: &[u8]) -> Option<Bmp> {
    if dib.len() < 40 {
        return None;
    }
    let hdr = u32_at(dib, 0)?;
    if !(40..=124).contains(&hdr) {
        return None;
    }
    let w = i64::from(i32_at(dib, 4)?);
    let h = i64::from(i32_at(dib, 8)?).abs();
    let bits = u16_at(dib, 14)?;
    let comp = u32_at(dib, 16)?;
    if !(w > 0 && h > 0) || (w * h) as f64 > MAX_PICTURE || ![1, 4, 8, 16, 24, 32].contains(&bits) {
        return None;
    }
    let mut colors = u64::from(u32_at(dib, 32)?);
    if colors == 0 && bits <= 8 {
        colors = 1u64 << bits;
    }
    let masks = if comp == 3 { 12 } else { 0 };
    let off = 14 + u64::from(hdr) + masks + colors * 4;
    if off > 14 + dib.len() as u64 {
        return None;
    }
    let mut out = vec![0u8; 14 + dib.len()];
    put(&mut out, 0, b"BM");
    let total = out.len() as u32;
    put_u32(&mut out, 2, total);
    put_u32(&mut out, 10, off as u32);
    put(&mut out, 14, dib);
    Some(Bmp { mime: "image/bmp", bytes: out, w: w as u32, h: h as u32 })
}

/// A bitmap's header (+ masks, palette) and its pixel bytes, kept apart as a metafile record keeps them -> a BMP file.
pub(crate) fn bmp_from_parts(info: &[u8], bits: &[u8]) -> Option<Bmp> {
    let mut dib = Vec::with_capacity(info.len() + bits.len());
    dib.extend_from_slice(info);
    dib.extend_from_slice(bits);
    let mut bmp = dib_to_bmp(&dib)?;
    put_u32(&mut bmp.bytes, 10, (14 + info.len()) as u32);
    Some(bmp)
}

fn wmf_dib(fun: u16) -> Option<usize> {
    match fun {
        0x0940 => Some(22),
        0x0b41 => Some(26),
        0x0f43 => Some(28),
        0x0d33 => Some(24),
        _ => None,
    }
}
const WMF_INK: [u16; 21] = [
    0x0213, 0x041b, 0x061c, 0x0418, 0x0817, 0x081a, 0x0830, 0x0324, 0x0325, 0x0538, 0x0521, 0x0a32, 0x062f, 0x0419, 0x0548, 0x041f, 0x012b,
    0x0228, 0x0429, 0x0922, 0x0b23,
];
fn emf_dib(t: u32) -> Option<usize> {
    match t {
        76 | 77 => Some(84),
        80 | 81 => Some(48),
        _ => None,
    }
}
const EMF_INK: [u32; 45] = [
    2, 3, 4, 5, 6, 7, 8, 15, 41, 42, 43, 44, 45, 46, 47, 53, 54, 55, 56, 62, 63, 64, 71, 72, 73, 74, 78, 79, 83, 84, 85, 86, 87, 88, 89,
    90, 91, 92, 96, 97, 108, 114, 116, 117, 118,
];

/// `metafileBitmap(bytes)`: a metafile (WMF, with or without the placeable header; EMF) that is only a wrapper round one
/// bitmap -> that bitmap as a BMP file, else `None`.
pub fn metafile_bitmap(b: &[u8]) -> Option<Bmp> {
    if b.len() < 24 {
        return None;
    }
    let mut found: Vec<Option<Bmp>> = Vec::new();
    if b.len() >= 88 && u32_at(b, 0)? == 1 && u32_at(b, 40)? == 0x464d_4520 {
        let (mut p, mut ended) = (0usize, false);
        while p + 8 <= b.len() {
            let typ = u32_at(b, p)?;
            let size = u32_at(b, p + 4)? as usize;
            if size < 8 || !size.is_multiple_of(4) || p + size > b.len() {
                return None;
            }
            if typ == 14 {
                ended = true;
                break;
            }
            if EMF_INK.contains(&typ) {
                return None;
            }
            if let Some(at) = emf_dib(typ) {
                if size >= at + 16 {
                    let off_bmi = u64::from(u32_at(b, p + at)?);
                    let cb_bmi = u64::from(u32_at(b, p + at + 4)?);
                    let off_bits = u64::from(u32_at(b, p + at + 8)?);
                    let cb_bits = u64::from(u32_at(b, p + at + 12)?);
                    if cb_bmi != 0 && cb_bits != 0 {
                        if off_bmi + cb_bmi > size as u64 || off_bits + cb_bits > size as u64 {
                            return None;
                        }
                        let info = b.get(p + off_bmi as usize..p + (off_bmi + cb_bmi) as usize)?;
                        let bits = b.get(p + off_bits as usize..p + (off_bits + cb_bits) as usize)?;
                        found.push(bmp_from_parts(info, bits));
                    }
                }
            }
            p += size;
        }
        return if ended && found.len() == 1 { found.pop().flatten() } else { None };
    }
    let mut p = if u32_at(b, 0)? == 0x9ac6_cdd7 { 22 } else { 0 };
    if p + 18 > b.len() || ![1, 2].contains(&u16_at(b, p)?) || u16_at(b, p + 2)? != 9 {
        return None;
    }
    p += 18;
    let mut ended = false;
    while p + 6 <= b.len() {
        let size = u32_at(b, p)? as usize * 2;
        let fun = u16_at(b, p + 4)?;
        if size < 6 || p + size > b.len() {
            return None;
        }
        if fun == 0 {
            ended = true;
            break;
        }
        if WMF_INK.contains(&fun) {
            return None;
        }
        if let Some(at) = wmf_dib(fun) {
            if size > at + 40 && size / 2 != usize::from(fun >> 8) + 3 {
                found.push(dib_to_bmp(b.get(p + at..p + size)?));
            }
        }
        p += size;
    }
    if ended && found.len() == 1 { found.pop().flatten() } else { None }
}

/// Where a presentation stream's body starts: past the format, the target device, the aspect fields and the size.
fn presentation_body<'a>(s: &'a [u8], formats: &[u32]) -> Option<(u32, &'a [u8])> {
    if s.len() < 40 {
        return None;
    }
    if u32_at(s, 0)? != 0xffff_ffff {
        return None; // a named format: not a bitmap
    }
    let fmt = u32_at(s, 4)?;
    if !formats.contains(&fmt) {
        return None;
    }
    let mut p = 8usize;
    let dev = u32_at(s, p)? as usize;
    p += 4;
    if dev > 4 {
        p += dev - 4;
    }
    p += 4 * 4 + 4 * 2;
    if p + 4 > s.len() {
        return None;
    }
    let size = u32_at(s, p)? as usize;
    p += 4;
    if size == 0 || p + size > s.len() {
        return None;
    }
    Some((fmt, s.get(p..p + size)?))
}

fn presentation_bitmap(s: &[u8]) -> Option<Bmp> {
    let (fmt, body) = presentation_body(s, &[3, 8, 14])?;
    if fmt == 8 { dib_to_bmp(body) } else { metafile_bitmap(body) }
}

fn ends_with_olepres_digits(n: &str) -> bool {
    n.to_ascii_lowercase().trim_end_matches(|c: char| c.is_ascii_digit()).ends_with("olepres")
}
fn has_olepres(n: &str) -> bool {
    n.to_ascii_lowercase().contains("olepres")
}
fn js_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}
fn is_contents(n: &str) -> bool {
    let l = n.to_ascii_lowercase();
    l == "contents" || l.ends_with("/contents")
}

/// The object's own picture, with the name of the stream it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub pic: Bmp,
    pub how: String,
}

/// `olePreview(bytes)`: the picture an object cached: the presentation streams first, then a picture file inside any stream.
pub fn ole_preview(bytes: &[u8]) -> Option<Preview> {
    let streams = read_cfb(bytes)?;
    let mut pres: Vec<&(String, Vec<u8>)> = streams.iter().filter(|(n, _)| ends_with_olepres_digits(n)).collect();
    pres.sort_by(|a, b| js_cmp(&a.0, &b.0));
    for (n, s) in pres {
        if let Some(pic) = presentation_bitmap(s) {
            return Some(Preview { pic, how: n.clone() });
        }
    }
    for (n, s) in &streams {
        if has_olepres(n) {
            continue;
        }
        let pic = picture_in(s)
            .or_else(|| {
                if is_contents(n)
                    && s.len() > 40
                    && s.first() == Some(&40)
                    && s.get(1) == Some(&0)
                    && s.get(2) == Some(&0)
                    && s.get(3) == Some(&0)
                {
                    dib_to_bmp(s)
                } else {
                    None
                }
            })
            .or_else(|| metafile_bitmap(s))
            .or_else(|| if s.len() > 28 { metafile_bitmap(tail(s, 4)) } else { None });
        if let Some(pic) = pic {
            return Some(Preview { pic, how: n.clone() });
        }
    }
    None
}

/// What `oleMetafile` finds: the metafile read, the stream it came from, and its own bytes.
#[derive(Clone, Debug)]
pub struct OleMetafile {
    pub mf: Mf,
    pub how: String,
    pub bytes: Vec<u8>,
}

/// `oleMetafile(bytes)`: the metafile an object cached when it DRAWS (read by `metafile::read_metafile`).
pub fn ole_metafile(bytes: &[u8]) -> Option<OleMetafile> {
    let streams = read_cfb(bytes)?;
    let mut pres: Vec<&(String, Vec<u8>)> = streams.iter().filter(|(n, _)| ends_with_olepres_digits(n)).collect();
    pres.sort_by(|a, b| js_cmp(&a.0, &b.0));
    let rest = streams.iter().filter(|(n, _)| !has_olepres(n));
    for (n, s) in pres.into_iter().chain(rest) {
        let body: &[u8] = if has_olepres(n) {
            match presentation_body(s, &[3, 14]) {
                Some((_, b)) => b,
                None => continue,
            }
        } else {
            s
        };
        let cands: [Option<&[u8]>; 3] = [Some(body), (body.len() > 28).then(|| tail(body, 4)), (body.len() > 36).then(|| tail(body, 8))];
        for cand in cands.into_iter().flatten() {
            if let Some(mf) = read_metafile(cand) {
                return Some(OleMetafile { mf, how: n.clone(), bytes: cand.to_vec() });
            }
        }
    }
    None
}

/// `oleTitle(bytes)`: the object's type name from its "\x01CompObj" stream ("Bitmap Image"), or "".
pub fn ole_title(bytes: &[u8]) -> String {
    let Some(streams) = read_cfb(bytes) else { return String::new() };
    let Some((_, s)) = streams.iter().find(|(n, _)| n.to_ascii_lowercase().ends_with("compobj")) else { return String::new() };
    if s.len() < 32 {
        return String::new();
    }
    let Some(len) = u32_at(s, 28).map(|v| v as usize) else { return String::new() };
    if !(1..=256).contains(&len) || 32 + len > s.len() {
        return String::new();
    }
    let Some(raw) = s.get(32..32 + len) else { return String::new() };
    let (text, _) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(raw);
    let cut = text.split('\0').next().unwrap_or("");
    cut.trim().to_string()
}

// ------------------------------------------------------------------------------------------------ writing an object

fn u32le(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn join(l: &[&[u8]]) -> Vec<u8> {
    l.concat()
}

struct Wr {
    name: Vec<u16>,
    up: Vec<u16>,
    data: Vec<u8>,
    start: u32,
}

/// `writeCfb(streams, { clsid })`: a compound file (version 3, 512-byte sectors) with `streams` = (name, data) in its root
/// storage; `clsid` (16 bytes) is the root's class. Streams under 4096 bytes go in the mini stream.
pub fn write_cfb(streams: &[(String, Vec<u8>)], clsid: Option<&[u8]>) -> Vec<u8> {
    const S: usize = 512;
    const M: usize = 64;
    const CUT: usize = 4096;
    const FATSECT: u32 = 0xffff_fffd;
    const DIFSECT: u32 = 0xffff_fffc;
    let mut list: Vec<Wr> = streams
        .iter()
        .map(|(p, d)| {
            let name: Vec<u16> = p.encode_utf16().take(31).collect();
            let up: Vec<u16> = String::from_utf16_lossy(&name).to_uppercase().encode_utf16().collect();
            Wr { name, up, data: d.clone(), start: 0 }
        })
        .collect();
    let n = list.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| match (list.get(a), list.get(b)) {
        (Some(x), Some(y)) => x.name.len().cmp(&y.name.len()).then_with(|| x.up.cmp(&y.up)),
        _ => std::cmp::Ordering::Equal,
    });
    let mut left = vec![FREESECT; n];
    let mut right = vec![FREESECT; n];
    let mut red = vec![false; n];
    let depth_max = (n.max(1) as f64).log2().floor() as usize;
    fn build(
        lo: i64,
        hi: i64,
        depth: usize,
        order: &[usize],
        left: &mut [u32],
        right: &mut [u32],
        red: &mut [bool],
        depth_max: usize,
        n: usize,
    ) -> u32 {
        if lo > hi {
            return FREESECT;
        }
        let mid = (lo + hi) >> 1;
        let i = order.get(mid as usize).copied().unwrap_or(0);
        let l = build(lo, mid - 1, depth + 1, order, left, right, red, depth_max, n);
        let r = build(mid + 1, hi, depth + 1, order, left, right, red, depth_max, n);
        if let (Some(a), Some(b), Some(c)) = (left.get_mut(i), right.get_mut(i), red.get_mut(i)) {
            *a = l;
            *b = r;
            *c = depth == depth_max && depth > 0 && n != (2usize << depth_max) - 1;
        }
        i as u32 + 1
    }
    let root_child = build(0, n as i64 - 1, 0, &order, &mut left, &mut right, &mut red, depth_max, n);
    let mut mini_fat: Vec<u32> = Vec::new();
    let mut mini_len = 0usize;
    for s in list.iter_mut().filter(|s| s.data.len() < CUT) {
        let cnt = s.data.len().div_ceil(M);
        s.start = if cnt > 0 { (mini_len / M) as u32 } else { ENDOFCHAIN };
        for i in 0..cnt {
            mini_fat.push(if i == cnt - 1 { ENDOFCHAIN } else { (mini_len / M + i + 1) as u32 });
        }
        mini_len += cnt * M;
    }
    let n_dir = (n + 1).div_ceil(4);
    let n_mini_fat = mini_fat.len().div_ceil(128);
    let n_mini = mini_len.div_ceil(S);
    let n_big: usize = list.iter().filter(|s| s.data.len() >= CUT).map(|s| s.data.len().div_ceil(S)).sum();
    let n_data = n_dir + n_mini_fat + n_mini + n_big;
    let (mut n_fat, mut n_dif) = (1usize, 0usize);
    loop {
        let f = (n_data + n_fat + n_dif).div_ceil(128);
        let d = if f > 109 { (f - 109).div_ceil(127) } else { 0 };
        if f == n_fat && d == n_dif {
            break;
        }
        n_fat = f;
        n_dif = d;
    }
    let total = n_fat + n_dif + n_data;
    let mut out = vec![0u8; (total + 1) * S];
    let mut fat = vec![FREESECT; n_fat * 128];
    for f in fat.iter_mut().take(n_fat) {
        *f = FATSECT;
    }
    for i in 0..n_dif {
        if let Some(f) = fat.get_mut(n_fat + i) {
            *f = DIFSECT;
        }
    }
    let mut at = n_fat + n_dif;
    let mut run = |cnt: usize, fat: &mut Vec<u32>| -> u32 {
        let first = at;
        for i in 0..cnt {
            if let Some(f) = fat.get_mut(at + i) {
                *f = if i == cnt - 1 { ENDOFCHAIN } else { (at + i + 1) as u32 };
            }
        }
        at += cnt;
        if cnt > 0 { first as u32 } else { ENDOFCHAIN }
    };
    let dir_start = run(n_dir, &mut fat);
    let mini_fat_start = run(n_mini_fat, &mut fat);
    let mini_start = run(n_mini, &mut fat);
    for s in list.iter_mut().filter(|s| s.data.len() >= CUT) {
        s.start = run(s.data.len().div_ceil(S), &mut fat);
        put(&mut out, (s.start as usize + 1) * S, &s.data);
    }
    // the header
    put(&mut out, 0, &MAGIC);
    put_u16(&mut out, 24, 0x3e);
    put_u16(&mut out, 26, 3);
    put_u16(&mut out, 28, 0xfffe);
    put_u16(&mut out, 30, 9);
    put_u16(&mut out, 32, 6);
    put_u32(&mut out, 44, n_fat as u32);
    put_u32(&mut out, 48, dir_start);
    put_u32(&mut out, 56, CUT as u32);
    put_u32(&mut out, 60, mini_fat_start);
    put_u32(&mut out, 64, n_mini_fat as u32);
    put_u32(&mut out, 68, if n_dif > 0 { n_fat as u32 } else { ENDOFCHAIN });
    put_u32(&mut out, 72, n_dif as u32);
    for i in 0..109usize {
        put_u32(&mut out, 76 + 4 * i, if i < n_fat { i as u32 } else { FREESECT });
    }
    for d in 0..n_dif {
        let o = (n_fat + d + 1) * S;
        for i in 0..127usize {
            let k = 109 + d * 127 + i;
            put_u32(&mut out, o + 4 * i, if k < n_fat { k as u32 } else { FREESECT });
        }
        put_u32(&mut out, o + 508, if d + 1 < n_dif { (n_fat + d + 1) as u32 } else { ENDOFCHAIN });
    }
    for (i, f) in fat.iter().enumerate() {
        put_u32(&mut out, S + 4 * i, *f);
    }
    // the directory: the root entry (it owns the mini stream), then the streams
    let base = (dir_start as usize + 1) * S;
    for id in 0..n_dir * 4 {
        let p = base + 128 * id;
        put_u32(&mut out, p + 68, FREESECT);
        put_u32(&mut out, p + 72, FREESECT);
        put_u32(&mut out, p + 76, FREESECT);
    }
    fn entry(
        out: &mut [u8],
        base: usize,
        id: usize,
        name: &[u16],
        typ: u8,
        red: bool,
        left: u32,
        right: u32,
        child: u32,
        clsid: Option<&[u8]>,
        start: u32,
        size: u32,
    ) {
        let p = base + 128 * id;
        for (i, u) in name.iter().enumerate() {
            put_u16(out, p + 2 * i, *u);
        }
        put_u16(out, p + 64, (2 * name.len() + 2) as u16);
        put(out, p + 66, &[typ, if red { 0 } else { 1 }]);
        put_u32(out, p + 68, left);
        put_u32(out, p + 72, right);
        put_u32(out, p + 76, child);
        if let Some(c) = clsid {
            put(out, p + 80, c.get(..16.min(c.len())).unwrap_or(&[]));
        }
        put_u32(out, p + 116, start);
        put_u32(out, p + 120, size);
    }
    let root_name: Vec<u16> = "Root Entry".encode_utf16().collect();
    entry(&mut out, base, 0, &root_name, 5, false, FREESECT, FREESECT, root_child, clsid, mini_start, mini_len as u32);
    for (i, s) in list.iter().enumerate() {
        let (l, r, rd) =
            (left.get(i).copied().unwrap_or(FREESECT), right.get(i).copied().unwrap_or(FREESECT), red.get(i).copied().unwrap_or(false));
        entry(&mut out, base, i + 1, &s.name, 2, rd, l, r, FREESECT, None, s.start, s.data.len() as u32);
    }
    let mfb = (mini_fat_start as usize + 1) * S;
    for (i, v) in mini_fat.iter().enumerate() {
        put_u32(&mut out, mfb + 4 * i, *v);
    }
    for i in mini_fat.len()..n_mini_fat * 128 {
        put_u32(&mut out, mfb + 4 * i, FREESECT);
    }
    let mut mo = 0;
    for s in list.iter().filter(|s| s.data.len() < CUT) {
        put(&mut out, (mini_start as usize + 1) * S + mo, &s.data);
        mo += s.data.len().div_ceil(M) * M;
    }
    out
}

/// A picture: `w` x `h` pixels, `rgb` rows top first, 3 bytes a pixel.
#[derive(Clone, Debug)]
pub struct Img {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
}

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `bitmapEmf(img)`: an enhanced metafile that is one bitmap. `None` for a picture with no pixels or over 64 million.
pub fn bitmap_emf(img: &Img) -> Option<Vec<u8>> {
    let (w, h) = (img.w as usize, img.h as usize);
    if w == 0 || h == 0 || (w as f64) * (h as f64) > MAX_PICTURE {
        return None;
    }
    let stride = (w * 3 + 3) & !3;
    let mut dib = vec![0u8; 40 + stride * h];
    put_u32(&mut dib, 0, 40);
    put_u32(&mut dib, 4, w as u32);
    put_u32(&mut dib, 8, h as u32);
    put_u16(&mut dib, 12, 1);
    put_u16(&mut dib, 14, 24);
    put_u32(&mut dib, 20, (stride * h) as u32);
    put_u32(&mut dib, 24, 3780);
    put_u32(&mut dib, 28, 3780);
    for y in 0..h {
        let mut o = 40 + (h - 1 - y) * stride;
        let mut i = y * w * 3;
        for _ in 0..w {
            let g = |k: usize| img.rgb.get(i + k).copied().unwrap_or(0);
            put(&mut dib, o, &[g(2), g(1), g(0)]);
            o += 3;
            i += 3;
        }
    }
    let px_mm = (96.0 / 25.4f64).max((w.max(h) as f64) / 600.0);
    let (dev_w, dev_h) = (1920.0f64, 1080.0f64);
    let mm_w = js_round(dev_w / px_mm);
    let mm_h = js_round(dev_h / px_mm);
    let mut hdr = vec![0u8; 108];
    let bits = 8 + 72 + dib.len();
    let size = 108 + bits + 20;
    put_u32(&mut hdr, 0, 1);
    put_u32(&mut hdr, 4, 108);
    put_u32(&mut hdr, 16, (w - 1) as u32);
    put_u32(&mut hdr, 20, (h - 1) as u32);
    put_u32(&mut hdr, 32, js_round(w as f64 * 100.0 * mm_w / dev_w) as i32 as u32);
    put_u32(&mut hdr, 36, js_round(h as f64 * 100.0 * mm_h / dev_h) as i32 as u32);
    put_u32(&mut hdr, 40, 0x464d_4520);
    put_u32(&mut hdr, 44, 0x10000);
    put_u32(&mut hdr, 48, size as u32);
    put_u32(&mut hdr, 52, 3);
    put_u16(&mut hdr, 56, 1);
    put_u32(&mut hdr, 72, dev_w as u32);
    put_u32(&mut hdr, 76, dev_h as u32);
    put_u32(&mut hdr, 80, mm_w as u32);
    put_u32(&mut hdr, 84, mm_h as u32);
    put_u32(&mut hdr, 100, (mm_w * 1000.0) as u32);
    put_u32(&mut hdr, 104, (mm_h * 1000.0) as u32);
    let (wu, hu) = (w as u32, h as u32);
    let rec = join(&[
        &u32le(&[81, bits as u32, 0, 0, wu - 1, hu - 1, 0, 0, 0, 0, wu, hu, 80, 40, 120, (dib.len() - 40) as u32, 0, 0x00cc_0020, wu, hu]),
        &dib,
    ]);
    Some(join(&[&hdr, &rec, &u32le(&[14, 20, 0, 16, 20])]))
}

const CLSID_STATIC_METAFILE: [u8; 16] = [0x19, 3, 0, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];

/// A point in drawing units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// `olePictureData(img, corners, { item })`: the data of an OLE2FRAME for a picture (a static "Picture (Enhanced Metafile)"
/// object), its frame at `corners` (upper left, upper right, lower right, lower left).
pub fn ole_picture_data(img: &Img, corners: &[Pt3; 4], item: u32) -> Option<Vec<u8>> {
    let emf = bitmap_emf(img)?;
    let user = b"Picture (Enhanced Metafile)\0";
    let comp_obj = join(&[
        &[1, 0, 0xfe, 0xff, 3, 10, 0, 0, 0xff, 0xff, 0xff, 0xff],
        &CLSID_STATIC_METAFILE,
        &u32le(&[user.len() as u32]),
        user,
        &u32le(&[0xffff_ffff, 14, 0, 0x71b2_39f4, 0, 0, 0]),
    ]);
    let cfb = write_cfb(
        &[
            ("\u{1}Ole".to_string(), u32le(&[0x0200_0001, 0, 0, 0, 0])),
            ("CONTENTS".to_string(), join(&[&u32le(&[108]), emf.get(..108)?, &emf])),
            ("\u{1}CompObj".to_string(), comp_obj),
        ],
        Some(&CLSID_STATIC_METAFILE),
    );
    let mut head = vec![0u8; 128];
    put(&mut head, 0, &[0x81, 0x55]);
    for (i, p) in corners.iter().enumerate() {
        put(&mut head, 2 + 24 * i, &p.x.to_le_bytes());
        put(&mut head, 10 + 24 * i, &p.y.to_le_bytes());
        put(&mut head, 18 + 24 * i, &p.z.to_le_bytes());
    }
    let side = |a: &Pt3, b: &Pt3| -> u16 {
        let v = js_round(100.0 * (b.x - a.x).hypot(b.y - a.y));
        if v.is_nan() { 0 } else { v.clamp(1.0, 65535.0) as u16 }
    };
    put_u16(&mut head, 98, side(&corners[0], &corners[1]));
    put_u16(&mut head, 100, side(&corners[0], &corners[3]));
    put(&mut head, 107, &[1]);
    put_u32(&mut head, 110, item.max(1));
    put(&mut head, 120, &[1]);
    put_u32(&mut head, 124, cfb.len() as u32);
    Some(join(&[&head, &cfb]))
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `toB64(u8)`.
pub fn to_b64(u8s: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < u8s.len() {
        let g = |k: usize| u32::from(u8s.get(i + k).copied().unwrap_or(0));
        let n = (g(0) << 16) | (g(1) << 8) | g(2);
        let c = |sh: u32| char::from(B64.get(((n >> sh) & 63) as usize).copied().unwrap_or(b'A'));
        s.push(c(18));
        s.push(c(12));
        s.push(if i + 1 < u8s.len() { c(6) } else { '=' });
        s.push(if i + 2 < u8s.len() { c(0) } else { '=' });
        i += 3;
    }
    s
}

/// `fromB64(s)`: anything that is not a base-64 character is ignored.
pub fn from_b64(s: &str) -> Vec<u8> {
    let clean: Vec<u32> = s.bytes().filter_map(|c| B64.iter().position(|&x| x == c).map(|p| p as u32)).collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let cap = clean.len() * 3 / 4;
    let mut i = 0;
    while i < clean.len() {
        let g = |k: usize| clean.get(i + k).copied().unwrap_or(0);
        let v = (g(0) << 18) | (g(1) << 12) | (g(2) << 6) | g(3);
        for sh in [16, 8, 0] {
            if out.len() < cap {
                out.push(((v >> sh) & 255) as u8);
            }
        }
        i += 4;
    }
    out
}

const CORNERS_END: usize = 98;

/// `oleCorners(bytes)`: where an OLE2FRAME's data says the frame lies: [upper left, upper right, lower right, lower left], or
/// `None` when the data does not clearly say.
pub fn ole_corners(b: &[u8]) -> Option<[Pt3; 4]> {
    if b.len() < CORNERS_END || !matches!(b.first(), Some(0x80 | 0x81)) || b.get(1) != Some(&0x55) {
        return None;
    }
    let mut c = [Pt3 { x: 0.0, y: 0.0, z: 0.0 }; 4];
    for (i, p) in c.iter_mut().enumerate() {
        *p = Pt3 { x: f64_at(b, 2 + 24 * i)?, y: f64_at(b, 10 + 24 * i)?, z: f64_at(b, 18 + 24 * i)? };
    }
    if !c.iter().all(|p| [p.x, p.y, p.z].iter().all(|v| v.is_finite() && v.abs() < 1e15)) {
        return None;
    }
    let [ul, ur, lr, ll] = c;
    let (ax, ay, bx, by) = (lr.x - ll.x, lr.y - ll.y, ul.x - ll.x, ul.y - ll.y);
    let (w, h) = (ax.hypot(ay), bx.hypot(by));
    let size = w.max(h);
    if !(w.min(h) > 1e-9) || !((ax * by - ay * bx).abs() > 1e-3 * w * h) {
        return None;
    }
    if (ul.x + lr.x - ur.x - ll.x).hypot(ul.y + lr.y - ur.y - ll.y) > 1e-6 * size {
        return None;
    }
    Some(c)
}

/// `oleWithCorners(bytes, pts)`: the same data with the frame's corners at `pts`; unchanged corners give back the same bytes.
pub fn ole_with_corners(bytes: &[u8], pts: &[Pt3; 4]) -> Vec<u8> {
    let Some(was) = ole_corners(bytes) else { return bytes.to_vec() };
    let size = (was[2].x - was[0].x).hypot(was[2].y - was[0].y);
    if was.iter().zip(pts).all(|(p, q)| (p.x - q.x).hypot(p.y - q.y) <= 1e-9 * size) {
        return bytes.to_vec();
    }
    let mut out = bytes.to_vec();
    for (i, p) in pts.iter().enumerate() {
        put(&mut out, 2 + 24 * i, &p.x.to_le_bytes());
        put(&mut out, 10 + 24 * i, &p.y.to_le_bytes());
    }
    out
}

/// `previewKey`: a picture's name from its own bytes (FNV-1a, 32 bits), so two drawings' objects never take each other's.
pub fn preview_key(mime: &str, bytes: &[u8]) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for &c in bytes {
        h = (h ^ u32::from(c)).wrapping_mul(0x0100_0193);
    }
    let ext = match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        "image/emf" => "emf",
        "image/wmf" => "wmf",
        _ => "bin",
    };
    format!("ole-{h:x}-{}.{ext}", bytes.len())
}

/// An object's preview as `doc.pictures` keeps it.
#[derive(Clone, Debug)]
pub struct OlePicture {
    pub key: String,
    pub name: String,
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub w: u32,
    pub h: u32,
    /// What the metafile draws, when the picture is a metafile that draws.
    pub mf: Option<Mf>,
}

/// `olePicture(data)`: an object's data -> its preview, or `None`. The bitmap the object cached, else the metafile it cached.
pub fn ole_picture(data: &[u8]) -> Option<OlePicture> {
    let Some(prev) = ole_preview(data) else {
        let found = ole_metafile(data)?;
        let mime = if found.mf.kind == "emf" { "image/emf" } else { "image/wmf" };
        let r = &found.mf.rect;
        let w = js_round(r.x1 - r.x0).max(1.0) as u32;
        let h = js_round(r.y1 - r.y0).max(1.0) as u32;
        let key = preview_key(mime, &found.bytes);
        return Some(OlePicture { name: key.clone(), key, bytes: found.bytes, mime, w, h, mf: Some(found.mf) });
    };
    let (mut w, mut h) = (prev.pic.w, prev.pic.h);
    if prev.pic.mime == "image/jpeg" {
        let j = cc_cad::pictures::jpeg_info(&prev.pic.bytes);
        w = j.map_or(0, |v| v.0);
        h = j.map_or(0, |v| v.1);
    }
    if !(w > 0 && h > 0) {
        return None;
    }
    let key = preview_key(prev.pic.mime, &prev.pic.bytes);
    Some(OlePicture { name: key.clone(), key, bytes: prev.pic.bytes, mime: prev.pic.mime, w, h, mf: None })
}
