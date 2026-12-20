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

// --------------------------------------------------------------------- the header / info parsers (pointcloud.js)
use crate::js::len16;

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

/// `textInfo(file)`: the points text head (up to 65536 bytes) — the declaration line of a PTS file, the rows of x y z
/// numbers, the most common column count and its `text_columns`; the point count is estimated from the byte rate when
/// the file has no declaration. The size limits and an empty file are errors, with their message.
pub fn text_info(name: &str, size: f64, head: &[u8]) -> Result<Value, String> {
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
    let mut first = 0usize;
    let mut declared: Option<f64> = None;
    if let Some(one) = numbers(lines.first().copied().unwrap_or(""))
        && one.len() == 1
        && crate::js::is_integer(one[0])
    {
        declared = Some(one[0]);
        first = 1;
    }
    let mut rows = 0usize;
    let mut bytes = 0.0f64;
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for line in lines.iter().skip(first) {
        let Some(v) = numbers(line) else { continue };
        if v.len() < 3 {
            continue;
        }
        if let Some(e) = counts.iter_mut().find(|e| e.0 == v.len()) {
            e.1 += 1;
        } else {
            counts.push((v.len(), 1));
        }
        rows += 1;
        bytes += len16(line) as f64 + 1.0;
    }
    if rows == 0 {
        return Err(i18n::t("pc.text.none", &[("name", F::from(name))]));
    }
    let mut best = counts.first().copied().unwrap_or((0, 0));
    for &(k, c) in &counts {
        if c > best.1 {
            best = (k, c);
        }
    }
    let columns = text_columns(best.0);
    let estimate = declared.is_none();
    let count = match declared {
        Some(d) => d,
        None => max(rows as f64, round(size / max(8.0, bytes / rows as f64))),
    };
    let has = |k: &str| columns.get(k).and_then(Value::as_f64).is_some_and(|v| v >= 0.0);
    Ok(json!({
        "kind": "xyz", "name": name, "size": jnum(size), "count": jnum(count), "estimate": estimate,
        "min": null, "max": null, "color": has("rgb"), "intensity": has("i"), "classes": false,
        "crs": null, "code": null, "crsNote": i18n::t("las.crs.none", &[]), "unit": null, "zUnit": null,
        "notes": [], "las": null, "columns": columns
    }))
}

fn ply_type(s: &str) -> Option<&'static str> {
    Some(match s {
        "char" | "int8" => "Int8",
        "uchar" | "uint8" => "Uint8",
        "short" | "int16" => "Int16",
        "ushort" | "uint16" => "Uint16",
        "int" | "int32" => "Int32",
        "uint" | "uint32" => "Uint32",
        "float" | "float32" => "Float32",
        "double" | "float64" => "Float64",
        _ => return None,
    })
}

struct PlyProp {
    name: String,
    list: bool,
    count_type: Option<&'static str>,
    ty: &'static str,
}

struct PlyElement {
    name: String,
    count: f64,
    props: Vec<PlyProp>,
}

/// The end of the PLY header: `end_header[ \t]*\r?\n` — (index, length).
fn ply_header_end(text: &str) -> Option<(usize, usize)> {
    let mut from = 0usize;
    while let Some(rel) = text[from..].find("end_header") {
        let at = from + rel;
        let mut j = at + "end_header".len();
        let bytes = text.as_bytes();
        while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
            j += 1;
        }
        if text[j..].starts_with("\r\n") {
            return Some((at, j + 2 - at));
        }
        if text[j..].starts_with('\n') {
            return Some((at, j + 1 - at));
        }
        from = at + 1;
    }
    None
}

/// `plyInfo(file)`: the PLY header (the text head, latin1) — the format, the elements and their properties (LIST
/// properties with their count and value types), the vertex element's x / y / z, colour and intensity columns, the
/// byte where the data starts, and a note when the file has elements after the vertices (faces). Errors carry their
/// message (`pc.ply.bad`, `pc.ply.type`, `pc.ply.no_vertex`).
pub fn ply_info(name: &str, size: f64, head: &[u8]) -> Result<Value, String> {
    let h = &head[..head.len().min(1048576)];
    let text: String = h.iter().map(|&b| char::from(b)).collect();
    let bad = |key: &str| -> String { i18n::t(key, &[("name", F::from(name))]) };
    let bad_type = |ty: &str| -> String { i18n::t("pc.ply.type", &[("name", F::from(name)), ("type", F::from(ty))]) };
    let Some((end_idx, end_len)) = ply_header_end(&text) else { return Err(bad("pc.ply.bad")) };
    if !(text.starts_with("ply\n") || text.starts_with("ply\r\n")) {
        return Err(bad("pc.ply.bad"));
    }
    let head_text = &text[..end_idx];
    let raw_lines: Vec<&str> = head_text.split('\n').collect();
    let nl = raw_lines.len();
    let lines: Vec<&str> = raw_lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let l = if i + 1 < nl { l.strip_suffix('\r').unwrap_or(l) } else { l };
            l.trim()
        })
        .filter(|l| !l.is_empty())
        .collect();
    let mut format: Option<String> = None;
    let mut elements: Vec<PlyElement> = Vec::new();
    for l in lines.iter().skip(1) {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.first().copied() {
            Some("format") => format = w.get(1).map(|s| s.to_string()),
            Some("element") => {
                let count = w.get(2).map(|s| crate::js::str_to_number(s)).unwrap_or(f64::NAN);
                if !crate::js::is_integer(count) || count < 0.0 {
                    return Err(bad("pc.ply.bad"));
                }
                elements.push(PlyElement { name: w.get(1).map(|s| s.to_string()).unwrap_or_default(), count, props: Vec::new() });
            }
            Some("property") => {
                let Some(el) = elements.last_mut() else { return Err(bad("pc.ply.bad")) };
                if w.get(1).copied() == Some("list") {
                    let ct_tok = w.get(2).copied().unwrap_or("undefined");
                    let it_tok = w.get(3).copied().unwrap_or("undefined");
                    let ct = ply_type(ct_tok);
                    let it = ply_type(it_tok);
                    if ct.is_none() || it.is_none() {
                        return Err(bad_type(if ct.is_none() { ct_tok } else { it_tok }));
                    }
                    el.props.push(PlyProp {
                        name: w.get(4).map(|s| s.to_string()).unwrap_or_default(),
                        list: true,
                        count_type: ct,
                        ty: it.unwrap_or("Float32"),
                    });
                } else {
                    let ty_tok = w.get(1).copied().unwrap_or("undefined");
                    let ty = ply_type(ty_tok);
                    let Some(ty) = ty else { return Err(bad_type(ty_tok)) };
                    el.props.push(PlyProp { name: w.get(2).map(|s| s.to_string()).unwrap_or_default(), list: false, count_type: None, ty });
                }
            }
            _ => {}
        }
    }
    let fmt = format.unwrap_or_default();
    if !["ascii", "binary_little_endian", "binary_big_endian"].contains(&fmt.as_str()) {
        return Err(bad("pc.ply.bad"));
    }
    let vi = elements.iter().position(|e| e.name == "vertex").map_or(-1i64, |i| i as i64);
    let v = if vi >= 0 { elements.get(vi as usize) } else { None };
    let at = |n: &str| -> i64 {
        match v {
            Some(v) => v.props.iter().position(|p| !p.list && p.name.to_lowercase() == n).map_or(-1, |k| k as i64),
            None => -1,
        }
    };
    let xyz = [at("x"), at("y"), at("z")];
    if v.is_none() || xyz.iter().any(|k| *k < 0) {
        return Err(bad("pc.ply.no_vertex"));
    }
    let Some(v) = v else { return Err(bad("pc.ply.no_vertex")) };
    let color_names = [["red", "green", "blue"], ["r", "g", "b"], ["diffuse_red", "diffuse_green", "diffuse_blue"]];
    let rgb = color_names.iter().map(|names| names.map(&at)).find(|ks| ks.iter().all(|k| *k >= 0));
    let inten_names = ["intensity", "scalar_intensity", "reflectance", "scalar_reflectance", "i"];
    let inten = inten_names.iter().map(|n| at(n)).find(|k| *k >= 0).unwrap_or(-1);
    let mut info = plain_info(name, "ply", size);
    let faces: f64 = elements.iter().skip(vi as usize + 1).map(|e| e.count).sum();
    if faces != 0.0 {
        let count_s = us_num(faces);
        if let Some(notes) = info.get_mut("notes").and_then(Value::as_array_mut) {
            notes.push(Value::String(i18n::t("pc.ply.faces", &[("n", F::from(faces)), ("count", F::from(count_s.as_str()))])));
        }
    }
    let els: Vec<Value> = elements
        .iter()
        .map(|e| {
            let props: Vec<Value> = e
                .props
                .iter()
                .map(|p| {
                    if p.list {
                        json!({ "name": p.name, "list": true, "countType": p.count_type.unwrap_or(""), "type": p.ty })
                    } else {
                        json!({ "name": p.name, "list": false, "type": p.ty })
                    }
                })
                .collect();
            json!({ "name": e.name, "count": jnum(e.count), "props": props })
        })
        .collect();
    if let Some(o) = info.as_object_mut() {
        o.insert("count".into(), jnum(v.count));
        o.insert("color".into(), json!(rgb.is_some()));
        o.insert("intensity".into(), json!(inten >= 0));
        o.insert(
            "ply".into(),
            json!({
                "format": fmt,
                "little": fmt != "binary_big_endian",
                "elements": els,
                "vi": jnum(vi as f64),
                "xyz": xyz.iter().map(|k| jnum(*k as f64)).collect::<Vec<_>>(),
                "rgb": match rgb { Some(ks) => Value::Array(ks.iter().map(|k| jnum(*k as f64)).collect()), None => Value::Null },
                "inten": jnum(inten as f64),
                "start": jnum((end_idx + end_len) as f64)
            }),
        );
    }
    Ok(info)
}

/// `pcdInfo(file)`: the PCD header (the text head, latin1, up to 262144 bytes) — the FIELDS / SIZE / TYPE / COUNT
/// arrays, the point count (POINTS, else WIDTH × HEIGHT), the data encoding (ascii or binary; binary_compressed is
/// refused), the record stride and column offsets, x / y / z, the packed colour or r g b, the intensity column and the
/// view names; a note when VIEWPOINT is not the identity. Errors carry their message.
pub fn pcd_info(name: &str, size: f64, head: &[u8]) -> Result<Value, String> {
    let h = &head[..head.len().min(262144)];
    let text: String = h.iter().map(|&b| char::from(b)).collect();
    let bad = |key: &str| -> String { i18n::t(key, &[("name", F::from(name))]) };
    let mut hmap: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut start: i64 = -1;
    let mut pos = 0.0f64;
    for raw in text.split('\n') {
        let l = raw.strip_suffix('\r').unwrap_or(raw).trim();
        pos += len16(raw) as f64 + 1.0;
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let w: Vec<&str> = l.split_whitespace().collect();
        let key = w.first().map(|s| s.to_uppercase()).unwrap_or_default();
        let rest: Vec<String> = w.iter().skip(1).map(|s| s.to_string()).collect();
        hmap.insert(key.clone(), rest);
        if key == "DATA" {
            start = pos.floor() as i64;
            break;
        }
    }
    if start < 0 || !hmap.contains_key("FIELDS") {
        return Err(bad("pc.pcd.bad"));
    }
    let fields: Vec<String> = hmap.get("FIELDS").map(|v| v.iter().map(|s| s.to_lowercase()).collect()).unwrap_or_default();
    let n = fields.len();
    let size_v: Vec<f64> = match hmap.get("SIZE") {
        Some(v) => v.iter().map(|s| crate::js::str_to_number(s)).collect(),
        None => fields.iter().map(|_| 4.0).collect(),
    };
    let type_v: Vec<String> = match hmap.get("TYPE") {
        Some(v) => v.iter().map(|s| s.to_uppercase()).collect(),
        None => fields.iter().map(|_| "F".to_string()).collect(),
    };
    let count_v: Vec<f64> = match hmap.get("COUNT") {
        Some(v) => v.iter().map(|s| crate::js::str_to_number(s)).collect(),
        None => fields.iter().map(|_| 1.0).collect(),
    };
    let size_ok = |s: &f64| [1.0, 2.0, 4.0, 8.0].iter().any(|x| x == s);
    if size_v.len() != n
        || type_v.len() != n
        || count_v.len() != n
        || size_v.iter().any(|s| !size_ok(s))
        || type_v.iter().any(|s| !"FIU".contains(s.as_str()))
        || count_v.iter().any(|c| !(*c >= 1.0))
    {
        return Err(bad("pc.pcd.bad"));
    }
    let tok = |key: &str, idx: usize| -> Option<&String> { hmap.get(key).and_then(|v| v.get(idx)) };
    let width = tok("WIDTH", 0).map(|s| crate::js::str_to_number(s)).unwrap_or(f64::NAN);
    let height = tok("HEIGHT", 0).map(|s| crate::js::str_to_number(s)).unwrap_or(1.0);
    let points = match tok("POINTS", 0) {
        Some(s) => crate::js::str_to_number(s),
        None => width * height,
    };
    if !crate::js::is_integer(points) || points < 0.0 {
        return Err(bad("pc.pcd.bad"));
    }
    let data = tok("DATA", 0).map(|s| s.to_lowercase()).unwrap_or_default();
    if data == "binary_compressed" {
        return Err(bad("pc.pcd.compressed"));
    }
    if data != "ascii" && data != "binary" {
        return Err(bad("pc.pcd.bad"));
    }
    let f = |nm: &str| -> i64 {
        match fields.iter().position(|x| x == nm) {
            Some(k) if count_v.get(k).copied().unwrap_or(0.0) == 1.0 => k as i64,
            _ => -1,
        }
    };
    let xyz = [f("x"), f("y"), f("z")];
    if xyz.iter().any(|k| *k < 0) {
        return Err(bad("pc.pcd.no_xyz"));
    }
    let packed = if f("rgb") >= 0 { f("rgb") } else { f("rgba") };
    let split = [f("r"), f("g"), f("b")];
    let inten = if f("intensity") >= 0 { f("intensity") } else { f("i") };
    let mut offset: Vec<Value> = Vec::new();
    let mut column: Vec<Value> = Vec::new();
    let mut o = 0.0f64;
    let mut c = 0.0f64;
    for k in 0..n {
        offset.push(jnum(o));
        column.push(jnum(c));
        o += size_v.get(k).copied().unwrap_or(0.0) * count_v.get(k).copied().unwrap_or(0.0);
        c += count_v.get(k).copied().unwrap_or(0.0);
    }
    let mut info = plain_info(name, "pcd", size);
    let vp: Vec<f64> = hmap.get("VIEWPOINT").map(|v| v.iter().map(|s| crate::js::str_to_number(s)).collect()).unwrap_or_default();
    if vp.len() == 7 && vp.iter().map(|v| num_to_string(*v)).collect::<Vec<_>>().join(" ") != "0 0 0 1 0 0 0" {
        if let Some(notes) = info.get_mut("notes").and_then(Value::as_array_mut) {
            notes.push(Value::String(i18n::t("pc.pcd.viewpoint", &[])));
        }
    }
    let view: Vec<Value> = (0..n)
        .map(|k| {
            let ty = type_v.get(k).map(|s| s.as_str()).unwrap_or("F");
            let kind = if ty == "F" { "Float" } else if ty == "U" { "Uint" } else { "Int" };
            let bits = size_v.get(k).copied().unwrap_or(0.0) * 8.0;
            Value::String(format!("{kind}{}", crate::js::num_to_string(bits)))
        })
        .collect();
    let split_ok = split.iter().all(|k| *k >= 0);
    if let Some(ob) = info.as_object_mut() {
        ob.insert("count".into(), jnum(points));
        ob.insert("color".into(), json!(packed >= 0 || split_ok));
        ob.insert("intensity".into(), json!(inten >= 0));
        ob.insert(
            "pcd".into(),
            json!({
                "data": data, "start": jnum(start as f64), "stride": jnum(o), "columns": jnum(c),
                "fields": fields,
                "size": size_v.iter().map(|v| jnum(*v)).collect::<Vec<_>>(),
                "type": type_v,
                "count": count_v.iter().map(|v| jnum(*v)).collect::<Vec<_>>(),
                "offset": offset, "column": column,
                "xyz": xyz.iter().map(|k| jnum(*k as f64)).collect::<Vec<_>>(),
                "packed": jnum(packed as f64),
                "split": if split_ok { Value::Array(split.iter().map(|k| jnum(*k as f64)).collect()) } else { Value::Null },
                "inten": jnum(inten as f64),
                "view": view
            }),
        );
    }
    Ok(info)
}

// --------------------------------------------------------------------- loading: the keeper, the bounds, the finish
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
