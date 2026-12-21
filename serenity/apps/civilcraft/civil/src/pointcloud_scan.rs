//! pointcloud.js: the PLY and PCD scan loaders — `scanPly` and `scanPcd` (the ascii rows with the elements before the
//! vertices stepped over, and the binary records with the fixed-stride fast path, the lists stepped over and the
//! little / big endian codecs).

use crate::i18n::{self, F};
use crate::pointcloud::us_num;
use crate::pointcloud_load::{Bounds, Keeper, clamp16};
use serde_json::Value;

/// `\r?\n` line splitting without the line endings (a trailing CR is stripped only where an LF follows).
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let n = lines.len();
    for (i, l) in lines.iter_mut().enumerate() {
        if i + 1 < n
            && let Some(st) = l.strip_suffix('\r')
        {
            *l = st;
        }
    }
    lines
}

struct Bytes<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Bytes<'a> {
    fn new(b: &'a [u8], start: usize) -> Bytes<'a> {
        Bytes { b, p: start }
    }
    fn left(&self) -> usize {
        self.b.len().saturating_sub(self.p)
    }
    fn skip(&mut self, n: usize) -> bool {
        if n <= self.left() {
            self.p += n;
            true
        } else {
            false
        }
    }
    fn read(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.p.checked_add(n)?;
        let s = self.b.get(self.p..end)?;
        self.p = end;
        Some(s)
    }
}

fn ply_size(ty: &str) -> usize {
    match ty {
        "Int8" | "Uint8" => 1,
        "Int16" | "Uint16" => 2,
        "Int32" | "Uint32" | "Float32" => 4,
        "Float64" => 8,
        _ => 0,
    }
}

/// `DataView['get' + type](o, le)` for the PLY number types (None when the bytes are not there).
fn get_num(b: &[u8], o: usize, ty: &str, le: bool) -> Option<f64> {
    let slice = |n: usize| -> Option<&[u8]> { b.get(o..o.checked_add(n)?) };
    Some(match ty {
        "Int8" => f64::from(*slice(1)?.first()? as i8),
        "Uint8" => f64::from(*slice(1)?.first()?),
        "Int16" => {
            let s = slice(2)?;
            f64::from(if le { i16::from_le_bytes([s[0], s[1]]) } else { i16::from_be_bytes([s[0], s[1]]) })
        }
        "Uint16" => {
            let s = slice(2)?;
            f64::from(if le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) })
        }
        "Int32" => {
            let s = slice(4)?;
            f64::from(if le { i32::from_le_bytes([s[0], s[1], s[2], s[3]]) } else { i32::from_be_bytes([s[0], s[1], s[2], s[3]]) })
        }
        "Uint32" => {
            let s = slice(4)?;
            f64::from(if le { u32::from_le_bytes([s[0], s[1], s[2], s[3]]) } else { u32::from_be_bytes([s[0], s[1], s[2], s[3]]) })
        }
        "Float32" => {
            let s = slice(4)?;
            f64::from(if le { f32::from_le_bytes([s[0], s[1], s[2], s[3]]) } else { f32::from_be_bytes([s[0], s[1], s[2], s[3]]) })
        }
        "Float64" => {
            let s = slice(8)?;
            if le {
                f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
            } else {
                f64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
            }
        }
        _ => return None,
    })
}

/// The PCD view of a field (`view(k)` = Float / Uint / Int + bits): the little-endian value at `o`, NaN when absent.
fn get_view(b: &[u8], o: usize, view: &str) -> f64 {
    let slice = |n: usize| -> Option<&[u8]> { b.get(o..o.checked_add(n)?) };
    let v: Option<f64> = (|| {
        Some(match view {
            "Float32" => {
                let s = slice(4)?;
                f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
            }
            "Float64" => {
                let s = slice(8)?;
                f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
            }
            "Int8" => f64::from(*slice(1)?.first()? as i8),
            "Uint8" => f64::from(*slice(1)?.first()?),
            "Int16" => {
                let s = slice(2)?;
                f64::from(i16::from_le_bytes([s[0], s[1]]))
            }
            "Uint16" => {
                let s = slice(2)?;
                f64::from(u16::from_le_bytes([s[0], s[1]]))
            }
            "Int32" => {
                let s = slice(4)?;
                f64::from(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
            }
            "Uint32" => {
                let s = slice(4)?;
                f64::from(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
            }
            "Int64" => {
                let s = slice(8)?;
                i64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]) as f64
            }
            "Uint64" => {
                let s = slice(8)?;
                u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]) as f64
            }
            _ => return None,
        })
    })();
    v.unwrap_or(f64::NAN)
}

/// One binary PLY record of `props` into `out` (lists stepped over, their slot NaN); false at the end of the file.
fn ply_record(cur: &mut Bytes, props: &[Value], mut out: Option<&mut [f64]>, le: bool) -> bool {
    for (k, p) in props.iter().enumerate() {
        let is_list = p.get("list").and_then(Value::as_bool).unwrap_or(false);
        let ty = p.get("type").and_then(Value::as_str).unwrap_or("Float32");
        if is_list {
            let ct = p.get("countType").and_then(Value::as_str).unwrap_or("Uint8");
            let Some(cb) = cur.read(ply_size(ct)) else { return false };
            let m = get_num(cb, 0, ct, le).unwrap_or(0.0);
            let m = if m.is_finite() && m > 0.0 { m as usize } else { 0 };
            if !cur.skip(m.saturating_mul(ply_size(ty))) {
                return false;
            }
            if let Some(o) = out.as_deref_mut()
                && let Some(slot) = o.get_mut(k)
            {
                *slot = f64::NAN;
            }
        } else {
            let Some(vb) = cur.read(ply_size(ty)) else { return false };
            let v = get_num(vb, 0, ty, le).unwrap_or(f64::NAN);
            if let Some(o) = out.as_deref_mut()
                && let Some(slot) = o.get_mut(k)
            {
                *slot = v;
            }
        }
    }
    true
}

/// `colorOf(v, type)`: a float colour is 0..1 scaled by 255; any other value is clamped to 0..65535.
fn ply_color_of(v: f64, ty: &str) -> f64 {
    if ty == "Float32" || ty == "Float64" { clamp16(v * 255.0) } else { clamp16(v) }
}

struct PlyScan {
    props: Vec<Value>,
    prop_types: Vec<String>,
    rgb: Option<[usize; 3]>,
    inten: i64,
    xyz: [i64; 3],
    vcount: f64,
}

fn ply_getv(vals: &[f64], k: i64) -> f64 {
    if k < 0 { f64::NAN } else { vals.get(k as usize).copied().unwrap_or(f64::NAN) }
}

#[allow(clippy::too_many_arguments)]
fn ply_take(x: f64, y: f64, z: f64, vals: &[f64], s: &PlyScan, keep: &mut Keeper, bounds: &mut Bounds, read: &mut f64, bad: &mut f64) {
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        *bad += 1.0;
        return;
    }
    bounds.add(x, y, z);
    *read += 1.0;
    if !keep.want() {
        return;
    }
    let (r, g, b) = match s.rgb {
        Some(ks) => {
            let col = |i: usize| -> f64 {
                let k = ks[i];
                ply_color_of(vals.get(k).copied().unwrap_or(f64::NAN), s.prop_types.get(k).map(|x| x.as_str()).unwrap_or(""))
            };
            (col(0), col(1), col(2))
        }
        None => (0.0, 0.0, 0.0),
    };
    let i = if s.inten >= 0 { vals.get(s.inten as usize).copied().unwrap_or(0.0) } else { 0.0 };
    keep.put(x, y, z, r, g, b, i, 0.0);
}

/// The ascii rows of a PLY: the elements before the vertices stepped over by line count, each later row parsed by
/// column; a row past the vertex count stops the read.
fn scan_ply_ascii(
    bytes: &[u8],
    start: usize,
    s: &PlyScan,
    elements: &[Value],
    vi: usize,
    keep: &mut Keeper,
    bounds: &mut Bounds,
) -> (f64, f64) {
    let mut read = 0.0f64;
    let mut bad = 0.0f64;
    let el_counts: Vec<f64> = elements.iter().map(|e| e.get("count").and_then(Value::as_f64).unwrap_or(0.0)).collect();
    let tail = bytes.get(start..).unwrap_or(&[]);
    let text = String::from_utf8_lossy(tail).to_string();
    let lines = split_lines(&text);
    let mut vals = vec![0.0f64; s.props.len()];
    let mut el = 0usize;
    let mut left = el_counts.first().copied().unwrap_or(0.0);
    while el < vi && left == 0.0 {
        el += 1;
        left = el_counts.get(el).copied().unwrap_or(0.0);
    }
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        if el < vi {
            left -= 1.0;
            if left == 0.0 {
                loop {
                    el += 1;
                    left = el_counts.get(el).copied().unwrap_or(0.0);
                    if !(el < vi && left == 0.0) {
                        break;
                    }
                }
            }
            continue;
        }
        if read + bad >= s.vcount {
            break;
        }
        let w: Vec<&str> = line.trim().split_whitespace().collect();
        let mut c = 0usize;
        for (k, q) in s.props.iter().enumerate() {
            if q.get("list").and_then(Value::as_bool).unwrap_or(false) {
                let cnt = w.get(c).map(|x| crate::js::str_to_number(x)).unwrap_or(f64::NAN);
                let step = 1.0 + cnt;
                if step.is_finite() && step >= 0.0 {
                    c = c.saturating_add(step as usize);
                } else {
                    c = usize::MAX / 2;
                }
                if let Some(slot) = vals.get_mut(k) {
                    *slot = f64::NAN;
                }
            } else {
                let vv = w.get(c).map(|x| crate::js::str_to_number(x)).unwrap_or(f64::NAN);
                if let Some(slot) = vals.get_mut(k) {
                    *slot = vv;
                }
                c += 1;
            }
        }
        ply_take(
            ply_getv(&vals, s.xyz[0]),
            ply_getv(&vals, s.xyz[1]),
            ply_getv(&vals, s.xyz[2]),
            &vals,
            s,
            keep,
            bounds,
            &mut read,
            &mut bad,
        );
    }
    (read, bad)
}

/// The binary records of a PLY (little or big endian): the elements before the vertices stepped over, the fixed
/// stride fast path or the general record reader. The third value is true when the short note was pushed (return at
/// once).
#[allow(clippy::too_many_arguments)]
fn scan_ply_binary(
    bytes: &[u8],
    start: usize,
    s: &PlyScan,
    little: bool,
    elements: &[Value],
    vi: usize,
    keep: &mut Keeper,
    bounds: &mut Bounds,
    notes: &mut Vec<Value>,
) -> (f64, f64, bool) {
    let mut read = 0.0f64;
    let mut bad = 0.0f64;
    let short = |notes: &mut Vec<Value>, read: f64| {
        let rs = us_num(read);
        let cs = us_num(s.vcount);
        notes.push(Value::String(i18n::t("pc.read_short", &[("read", F::from(rs.as_str())), ("count", F::from(cs.as_str()))])));
    };
    let mut cur = Bytes::new(bytes, start);
    for e in 0..vi {
        let Some(el) = elements.get(e) else { break };
        let eprops: Vec<Value> = el.get("props").and_then(Value::as_array).cloned().unwrap_or_default();
        let is_fixed = eprops.iter().all(|q| !q.get("list").and_then(Value::as_bool).unwrap_or(false));
        let ecount = el.get("count").and_then(Value::as_f64).unwrap_or(0.0);
        let n = if ecount > 0.0 { ecount as usize } else { 0 };
        if is_fixed {
            let stride: usize = eprops.iter().map(|q| ply_size(q.get("type").and_then(Value::as_str).unwrap_or(""))).sum();
            if !cur.skip(n.saturating_mul(stride)) {
                short(notes, read);
                return (read, bad, true);
            }
        } else {
            for _ in 0..n {
                if !ply_record(&mut cur, &eprops, None, little) {
                    short(notes, read);
                    return (read, bad, true);
                }
            }
        }
    }
    let fixed = s.props.iter().all(|q| !q.get("list").and_then(Value::as_bool).unwrap_or(false));
    let stride: usize = s
        .props
        .iter()
        .map(|q| {
            if q.get("list").and_then(Value::as_bool).unwrap_or(false) {
                0
            } else {
                ply_size(q.get("type").and_then(Value::as_str).unwrap_or(""))
            }
        })
        .sum();
    let mut off: Vec<usize> = Vec::new();
    let mut o = 0usize;
    for q in &s.props {
        off.push(o);
        o += ply_size(q.get("type").and_then(Value::as_str).unwrap_or(""));
    }
    let mut vals = vec![0.0f64; s.props.len()];
    let n = if s.vcount > 0.0 { s.vcount as usize } else { 0 };
    for _k in 0..n {
        if fixed {
            if cur.left() < stride {
                short(notes, read);
                return (read, bad, true);
            }
            for j in 0..s.props.len() {
                let ty = s.prop_types.get(j).map(|x| x.as_str()).unwrap_or("Float32");
                let at = cur.p + off[j];
                let vv = if at + ply_size(ty) <= bytes.len() { get_num(bytes, at, ty, little).unwrap_or(f64::NAN) } else { f64::NAN };
                if let Some(slot) = vals.get_mut(j) {
                    *slot = vv;
                }
            }
            cur.p += stride;
        } else if !ply_record(&mut cur, &s.props, Some(&mut vals), little) {
            short(notes, read);
            return (read, bad, true);
        }
        ply_take(
            ply_getv(&vals, s.xyz[0]),
            ply_getv(&vals, s.xyz[1]),
            ply_getv(&vals, s.xyz[2]),
            &vals,
            s,
            keep,
            bounds,
            &mut read,
            &mut bad,
        );
    }
    (read, bad, false)
}

/// `scanPly(file, info, keep, box, notes)`: the PLY vertices from the bytes after the header — the ascii rows or the
/// binary records; the colours as float 0..1 × 255 or integers, the intensity column; the `pc.nan` note for points
/// without a position and the `pc.read_short` note (an ascii file with fewer vertex rows than the header, or the
/// binary loader stopping at the end of the file). Returns the points read.
pub fn scan_ply(bytes: &[u8], info: &Value, keep: &mut Keeper, bounds: &mut Bounds, notes: &mut Vec<Value>) -> f64 {
    let p = &info["ply"];
    let elements: Vec<Value> = p.get("elements").and_then(Value::as_array).cloned().unwrap_or_default();
    let vi = p.get("vi").and_then(Value::as_f64).unwrap_or(0.0) as usize;
    let v = elements.get(vi).cloned().unwrap_or(Value::Null);
    let props: Vec<Value> = v.get("props").and_then(Value::as_array).cloned().unwrap_or_default();
    let xyz: Vec<i64> =
        p.get("xyz").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(-1.0) as i64).collect()).unwrap_or_default();
    let rgb: Option<[usize; 3]> = p
        .get("rgb")
        .and_then(Value::as_array)
        .and_then(|a| if a.len() == 3 { Some([a[0].as_f64()? as usize, a[1].as_f64()? as usize, a[2].as_f64()? as usize]) } else { None });
    let s = PlyScan {
        prop_types: props.iter().map(|q| q.get("type").and_then(Value::as_str).unwrap_or("Float32").to_string()).collect(),
        props,
        rgb,
        inten: p.get("inten").and_then(Value::as_f64).unwrap_or(-1.0) as i64,
        xyz: [xyz.first().copied().unwrap_or(-1), xyz.get(1).copied().unwrap_or(-1), xyz.get(2).copied().unwrap_or(-1)],
        vcount: v.get("count").and_then(Value::as_f64).unwrap_or(0.0),
    };
    let start = p.get("start").and_then(Value::as_f64).unwrap_or(0.0) as usize;
    let format = p.get("format").and_then(Value::as_str).unwrap_or("ascii").to_string();
    let little = p.get("little").and_then(Value::as_bool).unwrap_or(true);
    let (read, bad, short) = if format == "ascii" {
        let (r, b) = scan_ply_ascii(bytes, start, &s, &elements, vi, keep, bounds);
        (r, b, false)
    } else {
        scan_ply_binary(bytes, start, &s, little, &elements, vi, keep, bounds, notes)
    };
    if short {
        return read;
    }
    if bad > 0.0 {
        let cs = us_num(bad);
        notes.push(Value::String(i18n::t("pc.nan", &[("n", F::from(bad)), ("count", F::from(cs.as_str()))])));
    }
    if format == "ascii" && read + bad < s.vcount {
        let rs = us_num(read);
        let cs = us_num(s.vcount);
        notes.push(Value::String(i18n::t("pc.read_short", &[("read", F::from(rs.as_str())), ("count", F::from(cs.as_str()))])));
    }
    read
}

/// `SEP`: whitespace, comma or semicolon between the text columns.
fn pcd_tokens(s: &str) -> Vec<&str> {
    s.trim().split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|x| !x.is_empty()).collect()
}

/// `unpack(v, isFloat)`: PCL's packed colour — a float's bits or a whole number's ToUint32.
fn unpack(v: f64, is_float: bool) -> u32 {
    if is_float {
        (v as f32).to_bits()
    } else if v.is_finite() {
        v.trunc().rem_euclid(4294967296.0) as u32
    } else {
        0
    }
}

struct PcdScan {
    stride: usize,
    columns: usize,
    offsets: Vec<f64>,
    views: Vec<String>,
    types: Vec<String>,
    xyz: [i64; 3],
    pk: i64,
    split: Option<[i64; 3]>,
    inten: i64,
}

#[allow(clippy::too_many_arguments)]
fn pcd_take(
    x: f64,
    y: f64,
    z: f64,
    u: u32,
    r: f64,
    g: f64,
    b: f64,
    i: f64,
    pk: i64,
    keep: &mut Keeper,
    bounds: &mut Bounds,
    read: &mut f64,
    bad: &mut f64,
) {
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        *bad += 1.0;
        return;
    }
    bounds.add(x, y, z);
    *read += 1.0;
    if !keep.want() {
        return;
    }
    if pk >= 0 {
        keep.put(x, y, z, f64::from((u >> 16) & 255), f64::from((u >> 8) & 255), f64::from(u & 255), i, 0.0);
    } else {
        keep.put(x, y, z, r, g, b, i, 0.0);
    }
}

/// The ascii rows of a PCD: a short row is a bad point when it is not blank; the packed colour's bits or r g b; the
/// intensity column (0 when not a number); stops once the count is reached.
fn scan_pcd_ascii(bytes: &[u8], start: usize, s: &PcdScan, count: f64, keep: &mut Keeper, bounds: &mut Bounds) -> (f64, f64) {
    let mut read = 0.0f64;
    let mut bad = 0.0f64;
    let tail = bytes.get(start..).unwrap_or(&[]);
    let text = String::from_utf8_lossy(tail).to_string();
    let lines = split_lines(&text);
    for line in lines {
        if read + bad >= count {
            break;
        }
        let w = pcd_tokens(line);
        if w.len() < s.columns {
            if !line.trim().is_empty() {
                bad += 1.0;
            }
            continue;
        }
        let n = |k: i64| -> f64 {
            if k < 0 {
                return f64::NAN;
            }
            w.get(k as usize).map(|x| crate::js::str_to_number(x)).unwrap_or(f64::NAN)
        };
        let i_raw = if s.inten >= 0 { n(s.inten) } else { 0.0 };
        let col_raw = if s.pk >= 0 { n(s.pk) } else { f64::NAN };
        let u = if col_raw.is_finite() { unpack(col_raw, s.types.get(s.pk as usize).map(|x| x.as_str()) == Some("F")) } else { 0 };
        let (r, g, b) = match s.split {
            Some(sp) => (clamp16(n(sp[0])), clamp16(n(sp[1])), clamp16(n(sp[2]))),
            None => (0.0, 0.0, 0.0),
        };
        let i = if i_raw.is_finite() { i_raw } else { 0.0 };
        pcd_take(n(s.xyz[0]), n(s.xyz[1]), n(s.xyz[2]), u, r, g, b, i, s.pk, keep, bounds, &mut read, &mut bad);
    }
    (read, bad)
}

/// The binary records of a PCD: the stride, the field offsets and views, the packed colour read as a uint32 whatever
/// TYPE says; a cut-off file pushes `pc.read_short` and stops.
fn scan_pcd_binary(
    bytes: &[u8],
    start: usize,
    s: &PcdScan,
    count: f64,
    keep: &mut Keeper,
    bounds: &mut Bounds,
    notes: &mut Vec<Value>,
) -> (f64, f64) {
    let mut read = 0.0f64;
    let mut bad = 0.0f64;
    let mut pos = start;
    let total = if count > 0.0 { count as usize } else { 0 };
    for _k in 0..total {
        if bytes.len().saturating_sub(pos) < s.stride {
            let rs = us_num(read);
            let cs = us_num(count);
            notes.push(Value::String(i18n::t("pc.read_short", &[("read", F::from(rs.as_str())), ("count", F::from(cs.as_str()))])));
            break;
        }
        let at = |k: i64| -> f64 {
            if k < 0 {
                return f64::NAN;
            }
            let o = s.offsets.get(k as usize).copied().unwrap_or(0.0) as usize;
            let v = s.views.get(k as usize).map(|x| x.as_str()).unwrap_or("");
            get_view(bytes, pos + o, v)
        };
        let col = if s.pk >= 0 {
            let o = s.offsets.get(s.pk as usize).copied().unwrap_or(0.0) as usize;
            match bytes.get(pos + o..pos + o + 4) {
                Some(t) => u32::from_le_bytes([t[0], t[1], t[2], t[3]]),
                None => 0,
            }
        } else {
            0
        };
        let i = if s.inten >= 0 { at(s.inten) } else { 0.0 };
        let (r, g, b) = match s.split {
            Some(sp) => (clamp16(at(sp[0])), clamp16(at(sp[1])), clamp16(at(sp[2]))),
            None => (0.0, 0.0, 0.0),
        };
        pcd_take(
            at(s.xyz[0]),
            at(s.xyz[1]),
            at(s.xyz[2]),
            col,
            r,
            g,
            b,
            if i.is_finite() { i } else { 0.0 },
            s.pk,
            keep,
            bounds,
            &mut read,
            &mut bad,
        );
        pos += s.stride;
    }
    (read, bad)
}

/// `scanPcd(file, info, keep, box, notes)`: the PCD points from the bytes after the DATA line — the ascii rows or the
/// binary records; the `pc.nan` note for points without a position. Returns the points read.
pub fn scan_pcd(bytes: &[u8], info: &Value, keep: &mut Keeper, bounds: &mut Bounds, notes: &mut Vec<Value>) -> f64 {
    let d = &info["pcd"];
    let data = d.get("data").and_then(Value::as_str).unwrap_or("ascii").to_string();
    let start = d.get("start").and_then(Value::as_f64).unwrap_or(0.0) as usize;
    let xyz: Vec<i64> =
        d.get("xyz").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(-1.0) as i64).collect()).unwrap_or_default();
    let split: Option<[i64; 3]> = d
        .get("split")
        .and_then(Value::as_array)
        .and_then(|a| if a.len() == 3 { Some([a[0].as_f64()? as i64, a[1].as_f64()? as i64, a[2].as_f64()? as i64]) } else { None });
    let s = PcdScan {
        stride: d.get("stride").and_then(Value::as_f64).unwrap_or(0.0) as usize,
        columns: d.get("columns").and_then(Value::as_f64).unwrap_or(0.0) as usize,
        offsets: d
            .get("offset")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
            .unwrap_or_default(),
        views: d
            .get("view")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect())
            .unwrap_or_default(),
        types: d
            .get("type")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect())
            .unwrap_or_default(),
        xyz: [xyz.first().copied().unwrap_or(-1), xyz.get(1).copied().unwrap_or(-1), xyz.get(2).copied().unwrap_or(-1)],
        pk: d.get("packed").and_then(Value::as_f64).unwrap_or(-1.0) as i64,
        split,
        inten: d.get("inten").and_then(Value::as_f64).unwrap_or(-1.0) as i64,
    };
    let count = info.get("count").and_then(Value::as_f64).unwrap_or(0.0);
    let (read, bad) = if data == "ascii" {
        scan_pcd_ascii(bytes, start, &s, count, keep, bounds)
    } else {
        scan_pcd_binary(bytes, start, &s, count, keep, bounds, notes)
    };
    if bad > 0.0 {
        let cs = us_num(bad);
        notes.push(Value::String(i18n::t("pc.nan", &[("n", F::from(bad)), ("count", F::from(cs.as_str()))])));
    }
    read
}

/// `scanPtx(file, info, keep, box, notes)`: PTX scans from the whole text — each scan is a ten-line header (columns,
/// rows, the scanner's position and axes, the 4 × 4 transform M) and its rows (x y z [intensity [r g b]]): the points
/// are p · M (the rows of M are the scanner's axes in the registered frame, the last row its position), a row of zeroes
/// is missing (`pc.ptx.missing`), a line with fewer than three numbers is skipped (`pc.text.skipped`), a scan of
/// 0 rows lets the next header follow at once, more than one scan is noted (`pc.ptx.scans`) and a broken or unfinished
/// header stops the read (`pc.ptx.stopped` with the next scan's number). Returns the points read.
pub fn scan_ptx(bytes: &[u8], keep: &mut Keeper, bounds: &mut Bounds, notes: &mut Vec<Value>) -> f64 {
    let shape = [1usize, 1, 3, 3, 3, 3, 4, 4, 4, 4];
    let mut read = 0.0f64;
    let mut missing = 0.0f64;
    let mut skipped = 0.0f64;
    let mut scans = 0.0f64;
    let mut head: Vec<Vec<f64>> = Vec::new();
    let mut left = 0.0f64;
    let mut m: Vec<Vec<f64>> = Vec::new();
    let mut broken = false;
    let text = String::from_utf8_lossy(bytes).to_string();
    let mut lines = split_lines(&text);
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    for s in lines {
        if left == 0.0 {
            if s.trim().is_empty() {
                continue;
            }
            let v = crate::pointcloud::numbers(s);
            let ok = match &v {
                Some(v) => shape.get(head.len()).copied() == Some(v.len()),
                None => false,
            };
            if !ok {
                broken = true;
                break;
            }
            let v = v.unwrap_or_default();
            head.push(v);
            if head.len() == 10 {
                left = head[0][0] * head[1][0];
                m = head.get(6..10).map(|s| s.to_vec()).unwrap_or_default();
                head.clear();
                scans += 1.0;
            }
            continue;
        }
        left -= 1.0;
        let Some(v) = crate::pointcloud::numbers(s) else {
            skipped += 1.0;
            continue;
        };
        if v.len() < 3 {
            skipped += 1.0;
            continue;
        }
        let (px, py, pz) = (v[0], v[1], v[2]);
        if px == 0.0 && py == 0.0 && pz == 0.0 {
            missing += 1.0;
            continue;
        }
        let get = |r: usize, c: usize| -> f64 { m.get(r).and_then(|row| row.get(c)).copied().unwrap_or(f64::NAN) };
        let x = px * get(0, 0) + py * get(1, 0) + pz * get(2, 0) + get(3, 0);
        let y = px * get(0, 1) + py * get(1, 1) + pz * get(2, 1) + get(3, 1);
        let z = px * get(0, 2) + py * get(1, 2) + pz * get(2, 2) + get(3, 2);
        bounds.add(x, y, z);
        read += 1.0;
        if !keep.want() {
            continue;
        }
        let i = if v.len() > 3 { v[3] } else { 0.0 };
        if v.len() >= 7 {
            keep.put(x, y, z, clamp16(v[4]), clamp16(v[5]), clamp16(v[6]), i, 0.0);
        } else {
            keep.put(x, y, z, 0.0, 0.0, 0.0, i, 0.0);
        }
    }
    if scans > 1.0 {
        let cs = us_num(scans);
        notes.push(Value::String(i18n::t("pc.ptx.scans", &[("n", F::from(scans)), ("count", F::from(cs.as_str()))])));
    }
    if missing > 0.0 {
        let cs = us_num(missing);
        notes.push(Value::String(i18n::t("pc.ptx.missing", &[("n", F::from(missing)), ("count", F::from(cs.as_str()))])));
    }
    if skipped > 0.0 {
        let cs = us_num(skipped);
        notes.push(Value::String(i18n::t("pc.text.skipped", &[("n", F::from(skipped)), ("count", F::from(cs.as_str()))])));
    }
    if broken || !head.is_empty() {
        notes.push(Value::String(i18n::t("pc.ptx.stopped", &[("n", F::from(scans + 1.0))])));
    }
    read
}
