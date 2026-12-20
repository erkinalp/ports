//! exr/cube.js — .cube colour tables (LUTs), from Adobe's "Cube LUT Specification" version 1.0 (2013): text lines, `#`
//! comments, keywords before the data — TITLE "…", LUT_1D_SIZE n (2–65536) and/or LUT_3D_SIZE n (2–256), DOMAIN_MIN r g b,
//! DOMAIN_MAX r g b — then one "r g b" row per entry; in a 3D table red changes fastest, then green, then blue. Also read:
//! LUT_1D_INPUT_RANGE / LUT_3D_INPUT_RANGE lo hi and a file with both a 1D table (shaper) and a 3D table, 1D rows first.
//! Other keywords are skipped with a note. Ported from `modelcraft-v0.14.0/app/exr/cube.js`: read_cube, write_cube,
//! identity_cube, apply_cube (trilinear by default, tetrahedral optional), apply_cube_to_image. Errors: CubeError code
//! 'damaged' with the English cc-exr message text (the page's i18n catalog is not consulted here).

use crate::js;

pub const MAX_TEXT: usize = 1 << 28;
/// The cc-exr English sentences this module can say (ccexr.cube.*).
fn message(key: &str) -> Option<&'static str> {
    Some(match key {
        "ccexr.cube.damaged" => "This .cube color table is damaged: {reason}.",
        "ccexr.cube.no_size" => "it names no table size (LUT_1D_SIZE or LUT_3D_SIZE)",
        "ccexr.cube.size" => "its table size {n} is outside what the format allows",
        "ccexr.cube.count" => "it has {have} rows where its size needs {want}",
        "ccexr.cube.line" => "line {line} is not three numbers",
        "ccexr.cube.domain" => "its domain is impossible",
        "ccexr.cube.keyword" => "line {line} has a keyword after the table rows ({word})",
        "ccexr.cube.skipped" => "Keywords the Cube specification does not define were skipped: {words}.",
        _ => return None,
    })
}
/// The English `msg(key, fills)`: `{name}` replaced when the fill is present (left as written otherwise).
pub fn msg(key: &str, fills: &[(&str, Option<String>)]) -> String {
    let Some(s) = message(key) else { return key.to_string() };
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                out.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            if j < chars.len() && (chars[j].is_ascii_alphabetic() || chars[j] == '_') {
                let st = j;
                j += 1;
                while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                if j < chars.len() && chars[j] == '}' {
                    let name: String = chars[st..j].iter().collect();
                    match fills.iter().find(|(k, _)| *k == name).and_then(|(_, v)| v.clone()) {
                        Some(v) => out.push_str(&v),
                        None => {
                            for c in &chars[i..=j] {
                                out.push(*c);
                            }
                        }
                    }
                    i = j + 1;
                    continue;
                }
            }
            out.push('{');
            i += 1;
            continue;
        }
        if chars[i] == '}' && i + 1 < chars.len() && chars[i + 1] == '}' {
            out.push('}');
            i += 2;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// A refused table: code 'damaged' and the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CubeError {
    pub code: &'static str,
    pub message: String,
}
impl std::fmt::Display for CubeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}
impl std::error::Error for CubeError {}
fn dmg(key: &str, fills: &[(&str, Option<String>)]) -> CubeError {
    let reason = msg(key, fills);
    CubeError { code: "damaged", message: msg("ccexr.cube.damaged", &[("reason", Some(reason))]) }
}

/// A parsed (or hand-made) .cube table.
#[derive(Debug, Clone, PartialEq)]
pub struct Cube {
    pub title: String,
    pub size1d: usize,
    pub size3d: usize,
    pub domain_min: [f64; 3],
    pub domain_max: [f64; 3],
    /// size1d × 3, when there is a 1D table.
    pub lut1d: Option<Vec<f32>>,
    /// size3d³ × 3, red fastest.
    pub lut3d: Option<Vec<f32>>,
    pub notes: Vec<String>,
}
impl Default for Cube {
    fn default() -> Cube {
        Cube {
            title: String::new(),
            size1d: 0,
            size3d: 0,
            domain_min: [0.0, 0.0, 0.0],
            domain_max: [1.0, 1.0, 1.0],
            lut1d: None,
            lut3d: None,
            notes: Vec::new(),
        }
    }
}

/// `Number(s)` for a token (Number("") = 0; unparseable → NaN).
fn num(s: &str) -> f64 {
    js::str_num(s)
}

/// `s.match(/^TITLE\s+"(.*)"\s*$/)` → the quoted title.
fn match_title(s: &str) -> Option<String> {
    let rest = s.strip_prefix("TITLE")?;
    let mut it = rest.chars();
    let mut first = it.next()?;
    if !first.is_whitespace() {
        return None;
    }
    while first.is_whitespace() {
        first = match it.next() {
            Some(c) => c,
            None => return None,
        };
    }
    let after_ws: String = first.to_string() + it.as_str();
    let after_q = after_ws.strip_prefix('"')?;
    // greedy up to the last quote, then only whitespace
    let last = after_q.rfind('"')?;
    let tail = &after_q[last + 1..];
    if !tail.chars().all(char::is_whitespace) {
        return None;
    }
    Some(after_q[..last].to_string())
}

/// Read a .cube file's text (UTF-8 decoded).
pub fn read_cube(text: &str) -> Result<Cube, CubeError> {
    if text.chars().count() > MAX_TEXT {
        return Err(dmg("ccexr.cube.size", &[("n", Some(js::num_str(text.chars().count() as f64)))]));
    }
    let norm = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut title = String::new();
    let mut size1d: i64 = 0;
    let mut size3d: i64 = 0;
    let mut domain_min = [0.0f64; 3];
    let mut domain_max = [1.0f64; 3];
    let mut notes: Vec<String> = Vec::new();
    let mut rows: Option<Vec<f32>> = None;
    let mut need = 0usize;
    let mut have = 0usize;
    for (ii, line) in lines.iter().enumerate() {
        let s = line.trim();
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        let first = s.chars().next().unwrap_or(' ');
        if first.is_ascii_alphabetic() || first == '_' {
            if rows.is_some() {
                let word = s.split_whitespace().next().unwrap_or("");
                return Err(dmg("ccexr.cube.keyword", &[("line", Some(js::num_str((ii + 1) as f64))), ("word", Some(word.to_string()))]));
            }
            let mut toks = s.split_whitespace();
            let k = toks.next().unwrap_or("");
            let rest: Vec<&str> = toks.collect();
            if k == "TITLE" {
                title = match match_title(s) {
                    Some(t) => t,
                    None => rest.join(" "),
                };
            } else if k == "LUT_1D_SIZE" || k == "LUT_3D_SIZE" {
                let raw = rest.first().copied();
                let n = match raw {
                    Some(x) => num(x),
                    None => f64::NAN,
                };
                let ok = n.is_finite() && n.fract() == 0.0 && n >= 2.0 && (if k == "LUT_1D_SIZE" { n <= 65536.0 } else { n <= 256.0 });
                if !ok {
                    return Err(dmg("ccexr.cube.size", &[("n", raw.map(|x| x.to_string()))]));
                }
                if k == "LUT_1D_SIZE" {
                    size1d = n as i64;
                } else {
                    size3d = n as i64;
                }
            } else if k == "DOMAIN_MIN" || k == "DOMAIN_MAX" {
                if rest.len() < 3 {
                    return Err(dmg("ccexr.cube.domain", &[]));
                }
                let v: Vec<f64> = rest[..3].iter().map(|x| num(x)).collect();
                if v.iter().any(|x| x.is_nan()) {
                    return Err(dmg("ccexr.cube.domain", &[]));
                }
                if k == "DOMAIN_MIN" {
                    domain_min = [v[0], v[1], v[2]];
                } else {
                    domain_max = [v[0], v[1], v[2]];
                }
            } else if k == "LUT_1D_INPUT_RANGE" || k == "LUT_3D_INPUT_RANGE" {
                let lo = rest.first().map(|x| num(x)).unwrap_or(f64::NAN);
                let hi = rest.get(1).map(|x| num(x)).unwrap_or(f64::NAN);
                if lo.is_nan() || hi.is_nan() {
                    return Err(dmg("ccexr.cube.domain", &[]));
                }
                domain_min = [lo, lo, lo];
                domain_max = [hi, hi, hi];
            } else {
                notes.push(k.to_string());
            }
            continue;
        }
        if rows.is_none() {
            if size1d == 0 && size3d == 0 {
                return Err(dmg("ccexr.cube.no_size", &[]));
            }
            need = (size1d as usize) + (size3d as usize).pow(3);
            rows = Some(vec![0.0f32; need * 3]);
        }
        let v: Vec<f64> = s.split_whitespace().map(num).collect();
        if v.len() != 3 || v.iter().any(|x| x.is_nan()) {
            return Err(dmg("ccexr.cube.line", &[("line", Some(js::num_str((ii + 1) as f64)))]));
        }
        if have >= need {
            return Err(dmg(
                "ccexr.cube.count",
                &[("have", Some(js::num_str((have + 1) as f64))), ("want", Some(js::num_str(need as f64)))],
            ));
        }
        let rv = rows.as_mut().unwrap();
        rv[have * 3] = v[0] as f32;
        rv[have * 3 + 1] = v[1] as f32;
        rv[have * 3 + 2] = v[2] as f32;
        have += 1;
    }
    if size1d == 0 && size3d == 0 {
        return Err(dmg("ccexr.cube.no_size", &[]));
    }
    if have != need {
        return Err(dmg("ccexr.cube.count", &[("have", Some(js::num_str(have as f64))), ("want", Some(js::num_str(need as f64)))]));
    }
    for c in 0..3 {
        if !(domain_max[c] > domain_min[c]) {
            return Err(dmg("ccexr.cube.domain", &[]));
        }
    }
    let rv = rows.unwrap_or_default();
    let lut1d = if size1d > 0 { rv.get(..(size1d as usize) * 3).map(|s| s.to_vec()) } else { None };
    let lut3d = if size3d > 0 { rv.get((size1d as usize) * 3..).map(|s| s.to_vec()) } else { None };
    let notes_out = if notes.is_empty() {
        Vec::new()
    } else {
        let mut uniq: Vec<&String> = Vec::new();
        for n in &notes {
            if !uniq.contains(&n) {
                uniq.push(n);
            }
        }
        let words = uniq.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
        vec![msg("ccexr.cube.skipped", &[("words", Some(words))])]
    };
    Ok(Cube { title, size1d: size1d as usize, size3d: size3d as usize, domain_min, domain_max, lut1d, lut3d, notes: notes_out })
}

/// `v.toPrecision(7)` then `String(Number(...))` — 7 significant digits, written as JS writes the number.
fn fmt(v: f64) -> String {
    if v == 0.0 {
        return "0".to_string();
    }
    let r: f64 = format!("{v:.6e}").parse().unwrap_or(v);
    js::num_str(r)
}

/// Write a .cube file's text.
pub fn write_cube(lut: &Cube) -> String {
    let mut out: Vec<String> = vec!["# Written by CadCraft".to_string()];
    if !lut.title.is_empty() {
        out.push(format!("TITLE \"{}\"", lut.title.replace('"', "'")));
    }
    if lut.lut1d.is_some() {
        out.push(format!("LUT_1D_SIZE {}", lut.size1d));
    }
    if lut.lut3d.is_some() {
        out.push(format!("LUT_3D_SIZE {}", lut.size3d));
    }
    let dmin = lut.domain_min;
    let dmax = lut.domain_max;
    if dmin.iter().any(|v| *v != 0.0) || dmax.iter().any(|v| *v != 1.0) {
        out.push(format!("DOMAIN_MIN {}", dmin.iter().map(|v| fmt(*v)).collect::<Vec<_>>().join(" ")));
        out.push(format!("DOMAIN_MAX {}", dmax.iter().map(|v| fmt(*v)).collect::<Vec<_>>().join(" ")));
    }
    for t in [lut.lut1d.as_ref(), lut.lut3d.as_ref()] {
        let Some(t) = t else { continue };
        let mut i = 0usize;
        while i < t.len() {
            out.push(format!("{} {} {}", fmt(t[i] as f64), fmt(t[i + 1] as f64), fmt(t[i + 2] as f64)));
            i += 3;
        }
    }
    out.join("\n") + "\n"
}

/// A 3D table that changes nothing.
pub fn identity_cube(size: usize) -> Cube {
    let mut t = vec![0.0f32; size * size * size * 3];
    let mut o = 0usize;
    let denom = (size as f64) - 1.0;
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                t[o] = (r as f64 / denom) as f32;
                o += 1;
                t[o] = (g as f64 / denom) as f32;
                o += 1;
                t[o] = (b as f64 / denom) as f32;
                o += 1;
            }
        }
    }
    Cube {
        title: "Identity".to_string(),
        size1d: 0,
        size3d: size,
        lut1d: None,
        lut3d: Some(t),
        domain_min: [0.0; 3],
        domain_max: [1.0; 3],
        notes: Vec::new(),
    }
}

fn clamp01(v: f64) -> f64 {
    if v > 0.0 { if v < 1.0 { v } else { 1.0 } } else { 0.0 }
}

/// Apply the table to one RGB triple (out written in place): 1D shaper first when present, then the 3D table.
pub fn apply_cube(lut: &Cube, r: f64, g: f64, b: f64, out: &mut [f64; 3], tetrahedral: bool) {
    let lo = lut.domain_min;
    let hi = lut.domain_max;
    let mut x = clamp01((r - lo[0]) / (hi[0] - lo[0]));
    let mut y = clamp01((g - lo[1]) / (hi[1] - lo[1]));
    let mut z = clamp01((b - lo[2]) / (hi[2] - lo[2]));
    if x.is_nan() {
        x = 0.0;
    }
    if y.is_nan() {
        y = 0.0;
    }
    if z.is_nan() {
        z = 0.0;
    }
    if let Some(t) = &lut.lut1d {
        let n = lut.size1d as i64 - 1;
        let one = |v: f64, c: usize| -> f64 {
            let f = v * n as f64;
            let i = (f.floor() as i64).min(n - 1).max(0) as usize;
            let u = f - i as f64;
            let a = t.get(i * 3 + c).map(|x| *x as f64).unwrap_or(f64::NAN);
            let b2 = t.get((i + 1) * 3 + c).map(|x| *x as f64).unwrap_or(f64::NAN);
            a * (1.0 - u) + b2 * u
        };
        x = one(x, 0);
        y = one(y, 1);
        z = one(z, 2);
        if lut.lut3d.is_none() {
            out[0] = x;
            out[1] = y;
            out[2] = z;
            return;
        }
        // the shaper's output is the 3D table's input, in the same domain
        x = clamp01(x);
        y = clamp01(y);
        z = clamp01(z);
    }
    let Some(t) = &lut.lut3d else { return };
    let n = lut.size3d as i64;
    let m = n - 1;
    let fx = x * m as f64;
    let fy = y * m as f64;
    let fz = z * m as f64;
    let ix = (fx.floor() as i64).min(m - 1);
    let iy = (fy.floor() as i64).min(m - 1);
    let iz = (fz.floor() as i64).min(m - 1);
    let dx = fx - ix as f64;
    let dy = fy - iy as f64;
    let dz = fz - iz as f64;
    let at = |i: i64, j: i64, k: i64, c: usize| -> f64 {
        let idx = ((k * n + j) * n + i) * 3 + c as i64;
        if idx < 0 || idx as usize >= t.len() { f64::NAN } else { t[idx as usize] as f64 }
    };
    for c in 0..3 {
        let c000 = at(ix, iy, iz, c);
        let c111 = at(ix + 1, iy + 1, iz + 1, c);
        if tetrahedral {
            let v;
            if dx > dy {
                if dy > dz {
                    v = c000
                        + dx * (at(ix + 1, iy, iz, c) - c000)
                        + dy * (at(ix + 1, iy + 1, iz, c) - at(ix + 1, iy, iz, c))
                        + dz * (c111 - at(ix + 1, iy + 1, iz, c));
                } else if dx > dz {
                    v = c000
                        + dx * (at(ix + 1, iy, iz, c) - c000)
                        + dz * (at(ix + 1, iy, iz + 1, c) - at(ix + 1, iy, iz, c))
                        + dy * (c111 - at(ix + 1, iy, iz + 1, c));
                } else {
                    v = c000
                        + dz * (at(ix, iy, iz + 1, c) - c000)
                        + dx * (at(ix + 1, iy, iz + 1, c) - at(ix, iy, iz + 1, c))
                        + dy * (c111 - at(ix + 1, iy, iz + 1, c));
                }
            } else if dz > dy {
                v = c000
                    + dz * (at(ix, iy, iz + 1, c) - c000)
                    + dy * (at(ix, iy + 1, iz + 1, c) - at(ix, iy, iz + 1, c))
                    + dx * (c111 - at(ix, iy + 1, iz + 1, c));
            } else if dz > dx {
                v = c000
                    + dy * (at(ix, iy + 1, iz, c) - c000)
                    + dz * (at(ix, iy + 1, iz + 1, c) - at(ix, iy + 1, iz, c))
                    + dx * (c111 - at(ix, iy + 1, iz + 1, c));
            } else {
                v = c000
                    + dy * (at(ix, iy + 1, iz, c) - c000)
                    + dx * (at(ix + 1, iy + 1, iz, c) - at(ix, iy + 1, iz, c))
                    + dz * (c111 - at(ix + 1, iy + 1, iz, c));
            }
            out[c] = v;
            continue;
        }
        let c100 = at(ix + 1, iy, iz, c);
        let c010 = at(ix, iy + 1, iz, c);
        let c110 = at(ix + 1, iy + 1, iz, c);
        let c001 = at(ix, iy, iz + 1, c);
        let c101 = at(ix + 1, iy, iz + 1, c);
        let c011 = at(ix, iy + 1, iz + 1, c);
        let c00 = c000 + (c100 - c000) * dx;
        let c10 = c010 + (c110 - c010) * dx;
        let c01 = c001 + (c101 - c001) * dx;
        let c11 = c011 + (c111 - c011) * dx;
        let c0 = c00 + (c10 - c00) * dy;
        let c1 = c01 + (c11 - c01) * dy;
        out[c] = c0 + (c1 - c0) * dz;
    }
}

/// Apply the table in place to an interleaved float RGB(A) buffer.
pub fn apply_cube_to_image(lut: &Cube, data: &mut [f32], channels: usize, tetrahedral: bool) {
    let mut o = [0.0f64; 3];
    let mut i = 0usize;
    while i + 2 < data.len() {
        apply_cube(lut, data[i] as f64, data[i + 1] as f64, data[i + 2] as f64, &mut o, tetrahedral);
        data[i] = o[0] as f32;
        data[i + 1] = o[1] as f32;
        data[i + 2] = o[2] as f32;
        i += channels;
    }
}
