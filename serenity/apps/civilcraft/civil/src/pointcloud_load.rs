//! pointcloud.js: the loading half — `Keeper`, `Bounds`, `clamp16`, `intensities`, `ptxInfo`, `scanText`, `CloudRead`
//! and `finish`.

use crate::i18n::{self, F};
use crate::js::{jnum, len16, max, min, round};
use crate::pointcloud::{Cloud, limits, numbers, plain_info, us_num};
use crate::pointcloud_scan::{scan_pcd, scan_ply, scan_ptx};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// JS ToUint16 / ToUint8 of a number (truncated, wrapped mod 2^n; a non-finite value is 0).
fn to_u16(v: f64) -> u16 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(65536.0) as u16
}
fn to_u8(v: f64) -> u8 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(256.0) as u8
}

/// `Keeper`: at most `cap` points kept evenly — when full, every other kept point goes and the keep rate halves.
#[derive(Clone, Debug)]
pub struct Keeper {
    pub cap: usize,
    pub rate: f64,
    pub acc: f64,
    pub n: usize,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
    pub rgb: Option<Vec<u16>>,
    pub inten: Option<Vec<f64>>,
    pub cls: Option<Vec<u8>>,
}

impl Keeper {
    /// `new Keeper(cap, rate, { rgb, inten, cls })`: the cap is at least 1 (floored), the rate at most 1.
    pub fn new(cap: f64, rate: f64, rgb: bool, inten: bool, cls: bool) -> Keeper {
        let cap = max(1.0, cap.floor()) as usize;
        let rate = min(1.0, rate);
        Keeper {
            cap,
            rate,
            acc: 0.0,
            n: 0,
            x: vec![0.0; cap],
            y: vec![0.0; cap],
            z: vec![0.0; cap],
            rgb: rgb.then(|| vec![0u16; cap * 3]),
            inten: inten.then(|| vec![0.0; cap]),
            cls: cls.then(|| vec![0u8; cap]),
        }
    }
    /// `want()`: the keep rate's accumulator says yes (and halves the keeper when it is full first).
    pub fn want(&mut self) -> bool {
        self.acc += self.rate;
        if self.acc < 1.0 {
            return false;
        }
        self.acc -= 1.0;
        if self.n == self.cap {
            self.halve();
        }
        true
    }
    /// `halve()`: every other kept point kept, the keep rate halved.
    pub fn halve(&mut self) {
        let mut k = 0usize;
        let mut j = 0usize;
        while j < self.n {
            let (xj, yj, zj) = (
                self.x.get(j).copied().unwrap_or(0.0),
                self.y.get(j).copied().unwrap_or(0.0),
                self.z.get(j).copied().unwrap_or(0.0),
            );
            if let Some(d) = self.x.get_mut(k) {
                *d = xj;
            }
            if let Some(d) = self.y.get_mut(k) {
                *d = yj;
            }
            if let Some(d) = self.z.get_mut(k) {
                *d = zj;
            }
            if let Some(rgb) = &mut self.rgb
                && k * 3 + 2 < rgb.len()
                && j * 3 + 2 < rgb.len()
            {
                rgb[k * 3] = rgb[j * 3];
                rgb[k * 3 + 1] = rgb[j * 3 + 1];
                rgb[k * 3 + 2] = rgb[j * 3 + 2];
            }
            if let Some(inten) = &mut self.inten {
                let v = inten.get(j).copied().unwrap_or(0.0);
                if let Some(d) = inten.get_mut(k) {
                    *d = v;
                }
            }
            if let Some(cls) = &mut self.cls {
                let v = cls.get(j).copied().unwrap_or(0);
                if let Some(d) = cls.get_mut(k) {
                    *d = v;
                }
            }
            j += 2;
            k += 1;
        }
        self.n = k;
        self.rate /= 2.0;
    }
    /// `put(x, y, z, r, g, b, i, c)`: the point stored at the end (rgb as 16-bit, intensity as float32, class as 8-bit).
    pub fn put(&mut self, x: f64, y: f64, z: f64, r: f64, g: f64, b: f64, i: f64, c: f64) {
        let k = self.n;
        self.n += 1;
        if let Some(slot) = self.x.get_mut(k) {
            *slot = x;
        }
        if let Some(slot) = self.y.get_mut(k) {
            *slot = y;
        }
        if let Some(slot) = self.z.get_mut(k) {
            *slot = z;
        }
        if let Some(rgb) = &mut self.rgb {
            if let Some(slot) = rgb.get_mut(k * 3) {
                *slot = to_u16(r);
            }
            if let Some(slot) = rgb.get_mut(k * 3 + 1) {
                *slot = to_u16(g);
            }
            if let Some(slot) = rgb.get_mut(k * 3 + 2) {
                *slot = to_u16(b);
            }
        }
        if let Some(inten) = &mut self.inten
            && let Some(slot) = inten.get_mut(k)
        {
            *slot = f64::from(i as f32);
        }
        if let Some(cls) = &mut self.cls
            && let Some(slot) = cls.get_mut(k)
        {
            *slot = to_u8(c);
        }
    }
}

/// `Bounds`: the low and high corners of the points added, and how many there were.
#[derive(Clone, Debug)]
pub struct Bounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub n: usize,
}

impl Default for Bounds {
    fn default() -> Self {
        Bounds::new()
    }
}

impl Bounds {
    pub fn new() -> Bounds {
        Bounds { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3], n: 0 }
    }
    pub fn add(&mut self, x: f64, y: f64, z: f64) {
        self.n += 1;
        for (i, v) in [x, y, z].into_iter().enumerate() {
            if v < self.min[i] {
                self.min[i] = v;
            }
            if v > self.max[i] {
                self.max[i] = v;
            }
        }
    }
}

/// `clamp16(v)`: Math.round into 0..65535.
pub fn clamp16(v: f64) -> f64 {
    max(0.0, min(65535.0, round(v)))
}

/// `intensities(f, n)`: intensities as read → 0..65535; whole numbers in that range stay as they are, others are
/// stretched from the lowest to the highest.
pub fn intensities(f: &[f64], n: usize) -> Vec<u16> {
    let (mut lo, mut hi, mut whole) = (f64::INFINITY, f64::NEG_INFINITY, true);
    for k in 0..n {
        let v = f.get(k).copied().unwrap_or(f64::NAN);
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
        if whole && v != round(v) {
            whole = false;
        }
    }
    let mut out = vec![0u16; n];
    if whole && lo >= 0.0 && hi <= 65535.0 {
        for (k, slot) in out.iter_mut().enumerate() {
            *slot = to_u16(f.get(k).copied().unwrap_or(f64::NAN));
        }
        return out;
    }
    let span_raw = hi - lo;
    let span = if span_raw == 0.0 || span_raw.is_nan() { 1.0 } else { span_raw };
    for (k, slot) in out.iter_mut().enumerate() {
        let v = f.get(k).copied().unwrap_or(f64::NAN);
        *slot = to_u16(round((v - lo) / span * 65535.0));
    }
    out
}

/// `ptxInfo(file)`: a PTX head (the first 10 lines with their shapes: columns, rows, the scanner's position and axes,
/// the 4 × 4 transform; the rows after them at least four columns) — the point count from columns × rows or the byte
/// rate, the column count (7+ means colours), meters.
pub fn ptx_info(name: &str, size: f64, head: &[u8]) -> Result<Value, String> {
    let lim = limits();
    let text_bytes = lim["textBytes"].as_f64().unwrap_or(0.0);
    if size > text_bytes {
        let mb = round(size / 1048576.0);
        return Err(i18n::t("pc.too_big", &[("name", F::from(name)), ("mb", F::from(mb)), ("max", F::from(text_bytes / 1048576.0))]));
    }
    let h = &head[..head.len().min(65536)];
    let text = String::from_utf8_lossy(h).to_string();
    let mut lines: Vec<&str> = text.split('\n').collect();
    let n_lines = lines.len();
    for (i, l) in lines.iter_mut().enumerate() {
        if i + 1 < n_lines
            && let Some(st) = l.strip_suffix('\r')
        {
            *l = st;
        }
    }
    if size > 65536.0 {
        lines.pop();
    }
    let shape = [1usize, 1, 3, 3, 3, 3, 4, 4, 4, 4];
    let head_nums: Vec<Option<Vec<f64>>> = lines.iter().take(10).map(|l| numbers(l)).collect();
    let bad = || i18n::t("pc.ptx.bad", &[("name", F::from(name))]);
    if head_nums.len() < 10 {
        return Err(bad());
    }
    for (k, v) in head_nums.iter().enumerate() {
        match v {
            Some(v) if v.len() == shape[k] => {}
            _ => return Err(bad()),
        }
    }
    let h0 = head_nums.first().and_then(|v| v.as_ref()).and_then(|v| v.first()).copied().unwrap_or(f64::NAN);
    let h1 = head_nums.get(1).and_then(|v| v.as_ref()).and_then(|v| v.first()).copied().unwrap_or(f64::NAN);
    if !crate::js::is_integer(h0) || !crate::js::is_integer(h1) {
        return Err(bad());
    }
    let mut counts: Vec<(usize, usize)> = Vec::new();
    let mut rows = 0usize;
    let mut bytes = 0.0f64;
    for l in lines.iter().skip(10) {
        let Some(v) = numbers(l) else { continue };
        if v.len() < 4 {
            continue;
        }
        if let Some(e) = counts.iter_mut().find(|e| e.0 == v.len()) {
            e.1 += 1;
        } else {
            counts.push((v.len(), 1));
        }
        rows += 1;
        bytes += len16(l) as f64 + 1.0;
    }
    let cols = if rows > 0 {
        let mut best = counts.first().copied().unwrap_or((4, 0));
        for &(k, c) in &counts {
            if c > best.1 {
                best = (k, c);
            }
        }
        best.0
    } else {
        4
    };
    let per_scan = h0 * h1;
    let count = max(per_scan, if rows > 0 { round(size / max(8.0, bytes / rows as f64)) } else { per_scan });
    let mut info = plain_info(name, "ptx", size);
    if let Some(o) = info.as_object_mut() {
        o.insert("count".into(), jnum(count));
        o.insert("estimate".into(), json!(true));
        o.insert("color".into(), json!(cols >= 7));
        o.insert("intensity".into(), json!(true));
        o.insert("unit".into(), json!("m"));
        o.insert("zUnit".into(), json!("m"));
        o.insert("ptx".into(), json!({ "columns": jnum(cols as f64) }));
    }
    Ok(info)
}

/// `scanText(file, info, keep, box, notes)`: the x y z text rows (a first line that is one whole number alone is a
/// count and skipped; a line with fewer than three finite numbers is skipped and counted; colours from the rgb
/// columns when there are enough values, else zero); returns the points read.
pub fn scan_text(text: &str, cols: &Value, keep: &mut Keeper, bounds: &mut Bounds, notes: &mut Vec<Value>) -> f64 {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let n_lines = lines.len();
    for (i, l) in lines.iter_mut().enumerate() {
        if i + 1 < n_lines
            && let Some(st) = l.strip_suffix('\r')
        {
            *l = st;
        }
    }
    let ci = cols.get("i").and_then(Value::as_f64).unwrap_or(-1.0) as i64;
    let crgb = cols.get("rgb").and_then(Value::as_f64).unwrap_or(-1.0) as i64;
    let mut first = true;
    let mut read = 0.0f64;
    let mut skipped = 0usize;
    for s in lines {
        if first {
            first = false;
            if let Some(v) = numbers(s)
                && v.len() == 1
                && crate::js::is_integer(v[0])
            {
                continue;
            }
        }
        let Some(v) = numbers(s) else {
            if !s.trim().is_empty() {
                skipped += 1;
            }
            continue;
        };
        if v.len() < 3 {
            if !s.trim().is_empty() {
                skipped += 1;
            }
            continue;
        }
        let (x, y, z) = (v[0], v[1], v[2]);
        bounds.add(x, y, z);
        read += 1.0;
        if !keep.want() {
            continue;
        }
        let i = if ci >= 0 && (v.len() as i64) > ci { v[ci as usize] } else { 0.0 };
        if crgb >= 0 && (v.len() as i64) > crgb + 2 {
            keep.put(x, y, z, clamp16(v[crgb as usize]), clamp16(v[(crgb + 1) as usize]), clamp16(v[(crgb + 2) as usize]), i, 0.0);
        } else {
            keep.put(x, y, z, 0.0, 0.0, 0.0, i, 0.0);
        }
    }
    if skipped > 0 {
        let count_s = us_num(skipped as f64);
        notes.push(Value::String(i18n::t("pc.text.skipped", &[("n", F::from(skipped as f64)), ("count", F::from(count_s.as_str()))])));
    }
    read
}

/// The answer of `finish`: the cloud read — name, kind, info, the points read and kept (positions relative to the
/// floored low corner, as float32), the colours / intensities (0..65535) / classes, the bounds, the class counts, the
/// units and the notes.
#[derive(Clone, Debug)]
pub struct CloudRead {
    pub name: String,
    pub kind: String,
    pub info: Value,
    pub read: f64,
    pub n: usize,
    pub origin: [f64; 3],
    pub pos: Vec<f64>,
    pub rgb: Option<Vec<u8>>,
    pub inten: Option<Vec<u16>>,
    pub cls: Option<Vec<u8>>,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub class_counts: BTreeMap<u32, f64>,
    pub unit: Option<String>,
    pub z_unit: Option<String>,
    pub notes: Vec<Value>,
}

impl CloudRead {
    /// The cloud as the viewer's `Cloud` (its intensity as 0..65535 numbers).
    pub fn to_cloud(&self) -> Cloud {
        Cloud {
            pos: self.pos.clone(),
            origin: self.origin,
            min: self.min,
            max: self.max,
            rgb: self.rgb.clone(),
            inten: self.inten.as_ref().map(|v| v.iter().map(|x| f64::from(*x)).collect()),
            cls: self.cls.clone(),
            class_counts: self.class_counts.clone(),
            read: self.read,
        }
    }
}

/// `finish(file, info, keep, box, classCounts, read, notes)`: the origin (the floored low corner), the float32
/// positions relative to it, the 8-bit colours (16-bit ones shifted by 8; all-zero colours become the `pc.no_color`
/// note), the intensities stretched to 0..65535, the classes, the bounds, the units and the notes (a short read on LAS).
pub fn finish(
    name: &str,
    info: &Value,
    keep: &Keeper,
    bounds: &Bounds,
    class_counts: &BTreeMap<u32, f64>,
    read: f64,
    notes: &[Value],
) -> CloudRead {
    let n = keep.n;
    let origin = [bounds.min[0].floor(), bounds.min[1].floor(), bounds.min[2].floor()];
    let mut pos = vec![0.0f64; n * 3];
    for k in 0..n {
        let gx = keep.x.get(k).copied().unwrap_or(f64::NAN);
        let gy = keep.y.get(k).copied().unwrap_or(f64::NAN);
        let gz = keep.z.get(k).copied().unwrap_or(f64::NAN);
        pos[k * 3] = f64::from((gx - origin[0]) as f32);
        pos[k * 3 + 1] = f64::from((gy - origin[1]) as f32);
        pos[k * 3 + 2] = f64::from((gz - origin[2]) as f32);
    }
    let mut notes_out: Vec<Value> = notes.to_vec();
    let mut rgb_out: Option<Vec<u8>> = None;
    if let Some(rgb) = &keep.rgb {
        let len = n * 3;
        let mut hi = 0u16;
        for k in 0..len {
            let v = rgb.get(k).copied().unwrap_or(0);
            if v > hi {
                hi = v;
            }
        }
        if hi == 0 {
            notes_out.push(Value::String(i18n::t("pc.no_color", &[])));
        } else {
            let shift = if hi > 255 { 8 } else { 0 };
            let mut out = vec![0u8; len];
            for k in 0..len {
                out[k] = (rgb.get(k).copied().unwrap_or(0) >> shift) as u8;
            }
            rgb_out = Some(out);
        }
    }
    let kind = info.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
    let count = info.get("count").and_then(Value::as_f64).unwrap_or(0.0);
    if read < count && (kind == "las" || kind == "laz") {
        let read_s = us_num(read);
        let count_s = us_num(count);
        notes_out.push(Value::String(i18n::t("pc.read_short", &[("read", F::from(read_s.as_str())), ("count", F::from(count_s.as_str()))])));
    }
    let inten_out = keep.inten.as_ref().map(|f| intensities(f, n));
    let cls_out = keep.cls.as_ref().map(|c| {
        let len = n.min(c.len());
        c[..len].to_vec()
    });
    let unit = info.get("unit").and_then(Value::as_str).map(|s| s.to_string());
    let z_unit = info
        .get("zUnit")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| unit.clone());
    CloudRead {
        name: name.to_string(),
        kind,
        info: info.clone(),
        read,
        n,
        origin,
        pos,
        rgb: rgb_out,
        inten: inten_out,
        cls: cls_out,
        min: bounds.min,
        max: bounds.max,
        class_counts: class_counts.clone(),
        unit,
        z_unit,
        notes: notes_out,
    }
}

/// `loadCloud(file, info, { budget })`: the whole read of a cloud whose info is known — the budget clamped to
/// 1000..LIMITS.budget (20,000,000), the keep rate from it and the info's count, the keeper with the info's colour /
/// intensity / class flags, the bounds, the notes starting from the info's; the scan of the kind (text, PLY, PCD or
/// PTX); an empty read is the `pc.empty` error; `finish` packs the answer. (The E57 and LAS / LAZ loaders are not
/// ported yet: their kinds return an error.)
pub fn load_cloud(name: &str, bytes: &[u8], info: &Value, budget: f64) -> Result<CloudRead, String> {
    let lim = limits();
    let cap = lim.get("budget").and_then(Value::as_f64).unwrap_or(0.0);
    let budget = max(1000.0, min(cap, budget.floor()));
    let kind = info.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
    let count = info.get("count").and_then(Value::as_f64).unwrap_or(0.0);
    let rate = if count > 0.0 { budget / count } else { 1.0 };
    let flag = |k: &str| info.get(k).and_then(Value::as_bool).unwrap_or(false);
    let mut keep = Keeper::new(budget, rate, flag("color"), flag("intensity"), flag("classes"));
    let mut bounds = Bounds::new();
    let mut notes: Vec<Value> = info.get("notes").and_then(Value::as_array).cloned().unwrap_or_default();
    let read = match kind.as_str() {
        "xyz" => {
            let cols = info.get("columns").cloned().unwrap_or(Value::Null);
            let text = String::from_utf8_lossy(bytes).to_string();
            scan_text(&text, &cols, &mut keep, &mut bounds, &mut notes)
        }
        "ply" => scan_ply(bytes, info, &mut keep, &mut bounds, &mut notes),
        "pcd" => scan_pcd(bytes, info, &mut keep, &mut bounds, &mut notes),
        "ptx" => scan_ptx(bytes, &mut keep, &mut bounds, &mut notes),
        "e57" => return Err("loadE57 is not ported yet (e57)".to_string()),
        "las" | "laz" => return Err(format!("scanLas is not ported yet ({kind})")),
        other => return Err(format!("unknown cloud kind ({other})")),
    };
    if keep.n == 0 {
        return Err(i18n::t("pc.empty", &[("name", F::from(name))]));
    }
    Ok(finish(name, info, &keep, &bounds, &BTreeMap::new(), read, &notes))
}
