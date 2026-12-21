//! pointcloud.js (0.5 SG.1 / 0.6 PF.2, PF.3): point clouds — `sniffCloud`, `textColumns`, `nativeError` / `nativeCard`
//! of the scanner formats, the cloud model (`Cloud`), the colouring (`CLASS_COLORS`, `class_name`, `colorize`,
//! `colorModes`), the slices and snapping (`sliceOf`, `pointAt`, `nearestOnScreen`) and `cloudSummary`. The file parsers
//! and loaders of pointcloud.js / e57.js follow.

use crate::i18n::{self, F};
use crate::js::{jnum, max, min, num_to_string, round};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// `LIMITS`: the viewer's byte limits and point budget.
pub fn limits() -> Value {
    json!({ "fileBytes": 2000 * 1024 * 1024, "textBytes": 400 * 1024 * 1024, "e57Bytes": 512 * 1024 * 1024, "budget": 20_000_000 })
}

/// `sniffCloud(name, head)`: the cloud kind from the signature (LASF, ASTM-E57, ply + LF/CR, the PCD headers), else
/// from the extension (`las` / `laz` → las, `xyz` / `pts` → xyz, `ply`, `pcd`, `ptx`, `e57`), else None.
pub fn sniff_cloud(name: &str, head: Option<&[u8]>) -> Option<&'static str> {
    let h = head.unwrap_or(&[]);
    let starts = |s: &str| {
        let sb = s.as_bytes();
        h.len() >= sb.len() && h.iter().zip(sb.iter()).all(|(a, b)| a == b)
    };
    if starts("LASF") {
        return Some("las");
    }
    if starts("ASTM-E57") {
        return Some("e57");
    }
    if starts("ply") && (h.get(3) == Some(&10) || h.get(3) == Some(&13)) {
        return Some("ply");
    }
    if starts("# .PCD") || starts("VERSION .7") || starts("VERSION 0.7") {
        return Some("pcd");
    }
    let ext = name.split('.').last().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "las" | "laz" => Some("las"),
        "xyz" | "pts" => Some("xyz"),
        "ply" => Some("ply"),
        "pcd" => Some("pcd"),
        "ptx" => Some("ptx"),
        "e57" => Some("e57"),
        _ => None,
    }
}

fn native_name(format: &str) -> String {
    crate::cloud_types::cloud_native()
        .get(format)
        .and_then(|x| x.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// `nativeError(name, format)`: the refusal of a scanner maker's own format — `{ message, code: 'native', format,
/// userFacing: true }` (the JS Error's message and fields).
pub fn native_error(name: &str, format: &str) -> Value {
    let fname = native_name(format);
    json!({
        "message": i18n::t("pc.native.short", &[("name", F::from(name)), ("format", F::from(fname.as_str()))]),
        "code": "native", "format": format, "userFacing": true
    })
}

/// `nativeCard(name, format)`: the card's words — `{ title, body, how }` (the format named only in the body).
pub fn native_card(name: &str, format: &str) -> Value {
    let fname = native_name(format);
    let how_key = match format {
        "rcp" => "pc.native.how.rcp",
        "rcs" => "pc.native.how.rcs",
        "fls" => "pc.native.how.fls",
        "lgs" => "pc.native.how.lgs",
        "tzf" => "pc.native.how.tzf",
        "zfs" => "pc.native.how.zfs",
        _ => "",
    };
    json!({
        "title": i18n::t("pc.native.title", &[]),
        "body": i18n::t("pc.native.body", &[("name", F::from(name)), ("format", F::from(fname.as_str()))]),
        "how": i18n::t(how_key, &[])
    })
}

/// `textColumns(n)`: which column is what, from how many there are (x y z i r g b at 7+, x y z r g b at 6, x y z i at
/// 4+, else none).
pub fn text_columns(n: usize) -> Value {
    let (i, rgb) = if n >= 7 {
        (3i64, 4i64)
    } else if n == 6 {
        (-1, 3)
    } else if n >= 4 {
        (3, -1)
    } else {
        (-1, -1)
    };
    json!({ "n": jnum(n as f64), "i": jnum(i as f64), "rgb": jnum(rgb as f64) })
}

/// `CLASS_COLORS`: the ASPRS classes as RGB colours (0..18).
pub fn class_colors() -> Value {
    const ROWS: [[u8; 3]; 19] = [
        [150, 150, 150],
        [170, 170, 170],
        [160, 120, 70],
        [140, 200, 110],
        [70, 160, 60],
        [30, 110, 40],
        [215, 70, 50],
        [110, 110, 110],
        [240, 200, 40],
        [50, 110, 220],
        [120, 80, 160],
        [90, 90, 100],
        [200, 200, 120],
        [230, 150, 40],
        [240, 120, 20],
        [180, 60, 160],
        [220, 160, 60],
        [140, 140, 190],
        [80, 80, 80],
    ];
    let mut m = Map::new();
    for (i, c) in ROWS.iter().enumerate() {
        m.insert(i.to_string(), json!([c[0], c[1], c[2]]));
    }
    Value::Object(m)
}

fn class_color(c: u8) -> [u8; 3] {
    match c {
        0 => [150, 150, 150],
        1 => [170, 170, 170],
        2 => [160, 120, 70],
        3 => [140, 200, 110],
        4 => [70, 160, 60],
        5 => [30, 110, 40],
        6 => [215, 70, 50],
        7 => [110, 110, 110],
        8 => [240, 200, 40],
        9 => [50, 110, 220],
        10 => [120, 80, 160],
        11 => [90, 90, 100],
        12 => [200, 200, 120],
        13 => [230, 150, 40],
        14 => [240, 120, 20],
        15 => [180, 60, 160],
        16 => [220, 160, 60],
        17 => [140, 140, 190],
        18 => [80, 80, 80],
        _ => [200, 200, 200],
    }
}

/// `className(c)` of las.js: the ASPRS standard class name (0..18), else None.
pub fn class_name(c: u32) -> Option<String> {
    if c <= 18 { Some(i18n::t(&format!("las.class.{c}"), &[])) } else { None }
}

/// A point cloud: positions (x, y, z per point, relative to `origin`), bounds, optional colours / intensity / classes,
/// the class counts, the number of points read.
#[derive(Clone, Debug, Default)]
pub struct Cloud {
    pub pos: Vec<f64>,
    pub origin: [f64; 3],
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub rgb: Option<Vec<u8>>,
    pub inten: Option<Vec<f64>>,
    pub cls: Option<Vec<u8>>,
    pub class_counts: BTreeMap<u32, f64>,
    pub read: f64,
}

impl Cloud {
    /// The number of points (`cloud.n`).
    pub fn n(&self) -> usize {
        self.pos.len() / 3
    }
}

const RAMP: [[f64; 3]; 5] = [[0.19, 0.29, 0.75], [0.15, 0.62, 0.85], [0.2, 0.7, 0.35], [0.95, 0.8, 0.2], [0.85, 0.25, 0.15]];

fn ramp_at(f: f64, out: &mut [u8], k: usize) {
    let x = max(0.0, min(1.0, f)) * 4.0;
    let i = min(3.0, x.floor()) as usize;
    let u = x - i as f64;
    let a = RAMP[i];
    let b = RAMP[i + 1];
    let ch = |q: f64| round(q).clamp(0.0, 255.0) as u8;
    if let Some(slot) = out.get_mut(k) {
        *slot = ch((a[0] + (b[0] - a[0]) * u) * 255.0);
    }
    if let Some(slot) = out.get_mut(k + 1) {
        *slot = ch((a[1] + (b[1] - a[1]) * u) * 255.0);
    }
    if let Some(slot) = out.get_mut(k + 2) {
        *slot = ch((a[2] + (b[2] - a[2]) * u) * 255.0);
    }
}

fn quantile(arr: &[f64], step: usize, offset: usize, frac: f64, n: usize) -> f64 {
    let every = if n / 20000 == 0 { 1 } else { n / 20000 };
    let mut pick: Vec<f64> = Vec::new();
    let mut k = 0usize;
    while k < n {
        pick.push(arr.get(k * step + offset).copied().unwrap_or(f64::NAN));
        k += every;
    }
    pick.sort_by(|a, b| crate::js::ord(a - b));
    if pick.is_empty() {
        return f64::NAN;
    }
    let last = (pick.len() - 1) as f64;
    let v = (frac * last).floor();
    let idx = min(last, max(0.0, v)) as usize;
    pick.get(idx).copied().unwrap_or(f64::NAN)
}

/// `colorize(cloud, mode, { color })`: the per-point RGB bytes for `rgb` (the cloud's own colours), `single`, `class`
/// (the ASPRS colours), `intensity` (the 2..98 % quantile stretch) or height (the 1..99 % quantile of z over the
/// ramp); a mode whose data the cloud lacks falls back to height.
pub fn colorize(cloud: &Cloud, mode: &str, color: [u8; 3]) -> Vec<u8> {
    let n = cloud.n();
    let mut out = vec![0u8; n * 3];
    if mode == "rgb"
        && let Some(rgb) = &cloud.rgb
    {
        let len = out.len().min(rgb.len());
        if let (Some(dst), Some(src)) = (out.get_mut(..len), rgb.get(..len)) {
            dst.copy_from_slice(src);
        }
        return out;
    }
    if mode == "single" {
        for k in 0..n {
            if let Some(c) = out.get_mut(k * 3..k * 3 + 3) {
                c.copy_from_slice(&color);
            }
        }
        return out;
    }
    if mode == "class"
        && let Some(cls) = &cloud.cls
    {
        for k in 0..n {
            let cc = class_color(cls.get(k).copied().unwrap_or(255));
            if let Some(c) = out.get_mut(k * 3..k * 3 + 3) {
                c.copy_from_slice(&cc);
            }
        }
        return out;
    }
    if mode == "intensity"
        && let Some(inten) = &cloud.inten
    {
        let lo = quantile(inten, 1, 0, 0.02, n);
        let hi_raw = quantile(inten, 1, 0, 0.98, n);
        let hi = if hi_raw == 0.0 || hi_raw.is_nan() { 1.0 } else { hi_raw };
        for k in 0..n {
            let v = inten.get(k).copied().unwrap_or(f64::NAN);
            let t = (v - lo) / max(1.0, hi - lo);
            let g = round(40.0 + 215.0 * max(0.0, min(1.0, t))).clamp(0.0, 255.0) as u8;
            if let Some(c) = out.get_mut(k * 3..k * 3 + 3) {
                c.copy_from_slice(&[g, g, g]);
            }
        }
        return out;
    }
    let lo = quantile(&cloud.pos, 3, 2, 0.01, n);
    let hi = quantile(&cloud.pos, 3, 2, 0.99, n);
    let span_raw = hi - lo;
    let span = if span_raw == 0.0 || span_raw.is_nan() { 1.0 } else { span_raw };
    for k in 0..n {
        let z = cloud.pos.get(k * 3 + 2).copied().unwrap_or(f64::NAN);
        ramp_at((z - lo) / span, &mut out, k * 3);
    }
    out
}

/// `colorModes(cloud)`: the modes the cloud can show — its own colours, intensity and classes only when the file has
/// them (classes only when more than one class is present).
pub fn color_modes(cloud: &Cloud) -> Vec<&'static str> {
    let mut out = Vec::new();
    for m in ["rgb", "height", "intensity", "class", "single"] {
        let ok = match m {
            "rgb" => cloud.rgb.is_some(),
            "intensity" => cloud.inten.is_some(),
            "class" => cloud.cls.is_some() && cloud.class_counts.len() > 1,
            _ => true,
        };
        if ok {
            out.push(m);
        }
    }
    out
}

/// `sliceOf(cloud, { axis, at, thick })`: the point indices within `thick / 2` of `at` along the axis (unknown axis →
/// z).
pub fn slice_of(cloud: &Cloud, axis: Option<&str>, at: f64, thick: f64) -> Vec<u32> {
    let a = match axis {
        Some("x") => 0,
        Some("y") => 1,
        Some("z") => 2,
        _ => 2,
    };
    let c = at - cloud.origin.get(a).copied().unwrap_or(f64::NAN);
    let h = thick.abs() / 2.0;
    let n = cloud.n();
    let mut out = Vec::new();
    for k in 0..n {
        let v = cloud.pos.get(k * 3 + a).copied().unwrap_or(f64::NAN);
        if (v - c).abs() <= h {
            out.push(k as u32);
        }
    }
    out
}

/// `pointAt(cloud, i)`: the point in world coordinates (relative position plus origin).
pub fn point_at(cloud: &Cloud, i: usize) -> [f64; 3] {
    [0, 1, 2].map(|a| cloud.pos.get(i * 3 + a).copied().unwrap_or(f64::NAN) + cloud.origin[a])
}

/// `nearestOnScreen(cloud, indices, toScreen, sx, sy, tol)`: the nearest point to (sx, sy) among `indices` (else all)
/// whose screen position is within `tol`, or -1.
pub fn nearest_on_screen(
    cloud: &Cloud,
    indices: Option<&[u32]>,
    to_screen: &dyn Fn(f64, f64, f64) -> Option<[f64; 2]>,
    sx: f64,
    sy: f64,
    tol: f64,
) -> i64 {
    let mut best: i64 = -1;
    let mut bd = tol * tol;
    let mut visit = |k: u32| {
        let i = k as usize;
        if i * 3 + 2 >= cloud.pos.len() {
            return;
        }
        let (px, py, pz) = (
            cloud.pos.get(i * 3).copied().unwrap_or(f64::NAN) + cloud.origin[0],
            cloud.pos.get(i * 3 + 1).copied().unwrap_or(f64::NAN) + cloud.origin[1],
            cloud.pos.get(i * 3 + 2).copied().unwrap_or(f64::NAN) + cloud.origin[2],
        );
        let Some(q) = to_screen(px, py, pz) else { return };
        let dx = q[0] - sx;
        let dy = q[1] - sy;
        let d = dx * dx + dy * dy;
        if d <= bd {
            bd = d;
            best = i64::from(k);
        }
    };
    match indices {
        Some(list) => {
            for &k in list {
                visit(k);
            }
        }
        None => {
            for k in 0..cloud.n() as u32 {
                visit(k);
            }
        }
    }
    best
}

/// `cloudSummary(cloud)`: what was read, how many points are kept, the world size and the classes with their counts
/// (class number order, the ASPRS name or the other-class text).
pub fn cloud_summary(cloud: &Cloud) -> Value {
    let mut classes: Vec<Value> = Vec::new();
    for (c, n) in &cloud.class_counts {
        let name = class_name(*c)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| i18n::t("pc.class.other", &[("c", F::from(f64::from(*c)))]));
        classes.push(json!({ "c": jnum(f64::from(*c)), "name": name, "n": jnum(*n) }));
    }
    let size: Vec<Value> = [0, 1, 2].iter().map(|&a| jnum(cloud.max[a] - cloud.min[a])).collect();
    json!({
        "read": jnum(cloud.read),
        "kept": jnum(cloud.n() as f64),
        "size": size,
        "classes": classes
    })
}

/// `numbers(line)`: the finite numbers of a whitespace / comma / semicolon separated line, or None when a token is not
/// a number.
pub fn numbers(line: &str) -> Option<Vec<f64>> {
    let mut out = Vec::new();
    for p in line.trim().split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|p| !p.is_empty()) {
        let v = crate::js::str_to_number(p);
        if !v.is_finite() {
            return None;
        }
        out.push(v);
    }
    Some(out)
}


/// `plain(file, kind)`: what a header-less format leaves unknown until the points are read.
pub fn plain_info(name: &str, kind: &str, size: f64) -> Value {
    json!({
        "kind": kind, "name": name, "size": jnum(size), "estimate": false, "min": null, "max": null, "classes": false,
        "crs": null, "code": null, "crsNote": i18n::t("las.crs.none", &[]), "unit": null, "zUnit": null, "notes": [],
        "las": null, "columns": null
    })
}

/// `toLocaleString('en-US')` of a number: thousands commas (the notes fill `count`).
pub fn us_num(n: f64) -> String {
    let s = num_to_string(n);
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s.as_str()),
    };
    let (int_part, frac) = match rest.find('.') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    if int_part.is_empty() || !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return s;
    }
    let len = int_part.len();
    let mut out = String::new();
    for (i, ch) in int_part.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{sign}{out}{frac}")
}

pub use crate::pointcloud_info::{pcd_info, ply_info, text_info};
pub use crate::pointcloud_load::{Bounds, CloudRead, Keeper, clamp16, finish, intensities, load_cloud, ptx_info, scan_text};
pub use crate::pointcloud_scan::{scan_pcd, scan_ply, scan_ptx};
