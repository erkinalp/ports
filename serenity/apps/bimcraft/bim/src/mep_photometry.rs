//! Luminaire files (IES LM-63, EULUMDAT) and point-by-point illuminance (`app/mep/photometry.js`). DOM-free, no IFC.
//! The two file formats are read from their published layouts (IES LM-63-1991/1995/2002 text files; EULUMDAT, Axel
//! Stockmar 1990) and the maths is the inverse-square cosine law, E = I(γ, C) · cos θ / d² (the direct component, what
//! every lighting text calls point-by-point). Targets (lux, uniformity, W/m²) are values from a standard or a client
//! brief: the person types them; nothing here claims a standard's number.
//!
//! What the numbers are: DIRECT illuminance from the luminaires named, at the points given. No inter-reflection from
//! walls and ceiling and no blocking by furniture or walls — a lower bound for a room, a good figure for a site.
//! `RESULT_NOTE` says so on every report.

use std::collections::BTreeMap;

use crate::js::{max, min, round, str_num};

/// The note on every report.
pub const RESULT_NOTE: &str =
    "Direct illuminance only: no inter-reflection from walls and ceiling, no blocking by furniture or walls. A lower bound for a room.";
/// The default light loss factor.
pub const DEFAULT_LLF: f64 = 0.8;
/// The default light loss factor's label.
pub const DEFAULT_LLF_LABEL: &str = "Default light loss factor 0.8 — set it from the maintenance plan";

fn rad(d: f64) -> f64 {
    d * std::f64::consts::PI / 180.0
}

fn nums(text: &str) -> Vec<f64> {
    text.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).map(str_num).collect()
}

/// A parsed luminaire file (`parseIes`/`parseLdt`'s `photo`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Photo {
    /// "ies" | "ldt"
    pub format: &'static str,
    pub name: String,
    pub lumens: f64,
    pub watts: f64,
    pub v_angles: Vec<f64>,
    /// the full 0..360 set
    pub h_angles: Vec<f64>,
    /// candela (absolute), cd[h][v]
    pub cd: Vec<Vec<f64>>,
    /// "none" | "axial" | "quadrant" | "bilateral"
    pub sym: &'static str,
    pub width: f64,
    pub length: f64,
    pub height: f64,
    pub max_cd: f64,
    pub keywords: BTreeMap<String, String>,
}

/// Why a file could not be read: a catalog key and optional fills.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PhotoErr {
    pub key: &'static str,
    pub vars: BTreeMap<String, String>,
}

fn err(key: &'static str) -> PhotoErr {
    PhotoErr { key, vars: BTreeMap::new() }
}

// ------------------------------------------------------------------------------------------------------------- IES LM-63

fn is_tilt(l: &str) -> bool {
    let b = l.as_bytes();
    if b.len() < 5 || !l[..4].eq_ignore_ascii_case("TILT") {
        return false;
    }
    let mut i = 4;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i < b.len() && b[i] == b'='
}

fn key_line(l: &str) -> Option<(String, String)> {
    let rest = l.strip_prefix('[')?;
    let end = rest.find(']')?;
    let name = &rest[..end];
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some((name.to_ascii_uppercase(), rest[end + 1..].trim_start().to_string()))
}

struct Full {
    h: Vec<f64>,
    cd: Vec<Vec<f64>>,
    sym: &'static str,
}

fn round_angle(a: f64) -> f64 {
    round((((a % 360.0) + 360.0) % 360.0) * 1e6) / 1e6
}

/// LM-63 horizontal angle sets → the full 0..360 set (mirrored by the symmetry the angles announce).
fn expand_ies(h: &[f64], cd: Vec<Vec<f64>>) -> Option<Full> {
    let last = *h.last()?;
    let mut order: Vec<(f64, Vec<f64>)> = Vec::new();
    let mut put = |a: f64, row: &Vec<f64>| {
        let k = round_angle(a);
        if !order.iter().any(|(kk, _)| *kk == k) {
            order.push((k, row.clone()));
        }
    };
    let mut sym: &'static str = "none";
    if h.len() == 1 {
        if h[0] != 0.0 {
            return None;
        }
        put(0.0, &cd[0]);
        sym = "axial";
    } else if h[0] == 0.0 && last == 90.0 {
        for (i, a) in h.iter().enumerate() {
            put(*a, &cd[i]);
            put(180.0 - a, &cd[i]);
            put(180.0 + a, &cd[i]);
            put(360.0 - a, &cd[i]);
        }
        sym = "quadrant";
    } else if h[0] == 0.0 && last == 180.0 {
        for (i, a) in h.iter().enumerate() {
            put(*a, &cd[i]);
            put(360.0 - a, &cd[i]);
        }
        sym = "bilateral";
    } else if h[0] == 90.0 && last == 270.0 {
        for (i, a) in h.iter().enumerate() {
            put(*a, &cd[i]);
            put(540.0 - a, &cd[i]);
        }
        sym = "bilateral";
    } else if h[0] == 0.0 && last == 360.0 {
        for (i, a) in h.iter().enumerate() {
            put(*a, &cd[i]);
        }
    } else if h[0] == 0.0 && last < 360.0 {
        for (i, a) in h.iter().enumerate() {
            put(*a, &cd[i]);
        }
    } else {
        return None;
    }
    order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut hh: Vec<f64> = order.iter().map(|(k, _)| *k).collect();
    let mut cc: Vec<Vec<f64>> = order.iter().map(|(_, r)| r.clone()).collect();
    if hh.first() != Some(&0.0) {
        return None;
    }
    if hh.last() != Some(&360.0) {
        hh.push(360.0);
        let first = cc.first().cloned().unwrap_or_default();
        cc.push(first);
    }
    Some(Full { h: hh, cd: cc, sym })
}

/// `parseIes(text)`: an IES LM-63 photometric file (Type C) → its photo, or why it could not be read.
pub fn parse_ies(text: &str) -> Result<Photo, PhotoErr> {
    let s = text.replace('\r', "");
    let lines: Vec<&str> = s.split('\n').collect();
    let first = lines.first().copied().unwrap_or("");
    let first_ies = {
        let t = first.trim_start();
        t.len() >= 5 && t[..5].eq_ignore_ascii_case("IESNA")
    };
    if !first_ies && !lines.iter().any(|l| is_tilt(l.trim())) {
        return Err(err("ies.nofile"));
    }
    let mut keywords: BTreeMap<String, String> = BTreeMap::new();
    let mut i = 0usize;
    while i < lines.len() {
        let l = lines[i].trim();
        if is_tilt(l) {
            break;
        }
        if let Some((k, v)) = key_line(l) {
            keywords
                .entry(k)
                .and_modify(|e| {
                    e.push(' ');
                    e.push_str(&v);
                })
                .or_insert(v);
        }
        i += 1;
    }
    if i >= lines.len() {
        return Err(err("ies.notilt"));
    }
    let tilt_line = lines[i].trim();
    let tilt = tilt_line.split_once('=').map(|(_, v)| v.trim().to_ascii_uppercase()).unwrap_or_default();
    i += 1;
    if tilt == "INCLUDE" {
        // lamp-to-luminaire geometry, orientation, n pairs: read and discard
        let rest = nums(&lines[i..].join(" "));
        let n = rest.get(1).copied().unwrap_or(f64::NAN);
        if n.fract() != 0.0 || n < 0.0 || n > 100.0 {
            return Err(err("ies.tilt"));
        }
        let used = (2.0 + 2.0 * n) as usize;
        let mut eaten = 0usize;
        let mut k = i;
        while k < lines.len() && eaten < used {
            eaten += nums(lines[k]).len();
            k += 1;
        }
        i = k;
    } else if tilt != "NONE" {
        return Err(err("ies.tilt"));
    }
    let v = nums(&lines[i..].join(" "));
    if v.len() < 13 || v.iter().any(|x| !x.is_finite()) {
        return Err(err("ies.numbers"));
    }
    let (n_lamps, lum_per_lamp, mult, n_v, n_h, ptype, units, w, l, h) = (v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9]);
    let ballast = v[10];
    let input_w = v[12];
    if n_v.fract() != 0.0 || n_h.fract() != 0.0 || n_v < 2.0 || n_h < 1.0 || n_v > 1000.0 || n_h > 1000.0 {
        return Err(err("ies.counts"));
    }
    if ptype != 1.0 {
        let mut e = err("ies.type");
        e.vars.insert(
            "type".into(),
            if ptype == 2.0 {
                "B".into()
            } else if ptype == 3.0 {
                "A".into()
            } else {
                crate::js::num_str(ptype)
            },
        );
        return Err(e);
    }
    let (nv, nh) = (n_v as usize, n_h as usize);
    let need = 13 + nv + nh + nv * nh;
    if v.len() < need {
        return Err(err("ies.short"));
    }
    let v_a: Vec<f64> = v[13..13 + nv].to_vec();
    let h_a: Vec<f64> = v[13 + nv..13 + nv + nh].to_vec();
    let flat: Vec<f64> = v[13 + nv + nh..need].to_vec();
    let k = if units == 1.0 { 304.8 } else { 1000.0 };
    if v_a.windows(2).any(|w| w[1] <= w[0]) || h_a.windows(2).any(|w| w[1] <= w[0]) {
        return Err(err("ies.angles"));
    }
    let mut cd: Vec<Vec<f64>> = Vec::new();
    let mm = if mult == 0.0 { 1.0 } else { mult };
    let bb = if ballast == 0.0 { 1.0 } else { ballast };
    for a in 0..nh {
        cd.push(flat[a * nv..(a + 1) * nv].iter().map(|x| x * mm * bb).collect());
    }
    let some = expand_ies(&h_a, cd);
    let Some(full) = some else { return Err(err("ies.hangles")) };
    let name = keywords
        .get("LUMINAIRE")
        .filter(|s| !s.is_empty())
        .or_else(|| keywords.get("LUMCAT").filter(|s| !s.is_empty()))
        .or_else(|| keywords.get("TEST").filter(|s| !s.is_empty()))
        .cloned()
        .unwrap_or_default();
    finish(Photo {
        format: "ies",
        name,
        lumens: if lum_per_lamp > 0.0 { n_lamps * lum_per_lamp } else { 0.0 },
        watts: input_w,
        v_angles: v_a,
        h_angles: full.h,
        cd: full.cd,
        sym: full.sym,
        width: w.abs() * k,
        length: l.abs() * k,
        height: h.abs() * k,
        max_cd: 0.0,
        keywords,
    })
}

// ------------------------------------------------------------------------------------------------------------- EULUMDAT

fn ldt_num(lines: &[&str], k: usize) -> f64 {
    let s = lines.get(k).copied().unwrap_or("").replace(',', ".");
    str_num(&s)
}

/// `parseLdt(text)`: an EULUMDAT (LDT) file → its photo, or why it could not be read.
pub fn parse_ldt(text: &str) -> Result<Photo, PhotoErr> {
    let s = text.replace('\r', "");
    let lines: Vec<&str> = s.split('\n').map(|x| x.trim()).collect();
    if lines.len() < 30 {
        return Err(err("ldt.short"));
    }
    let n = |k: usize| ldt_num(&lines, k);
    let (ptype, symm, mc, dc, ng, dg) = (n(1), n(2), n(3), n(4), n(5), n(6));
    let _ = dg;
    let isint = |x: f64| x.fract() == 0.0;
    if !(ptype == 1.0 || ptype == 2.0 || ptype == 3.0)
        || !(symm >= 0.0 && symm <= 4.0 && isint(symm))
        || !isint(mc)
        || !isint(ng)
        || mc < 0.0
        || ng < 1.0
        || ng > 1000.0
        || mc > 1000.0
    {
        return Err(err("ldt.header"));
    }
    let name = {
        let a = lines.get(8).copied().unwrap_or("");
        let b = lines.get(9).copied().unwrap_or("");
        if !a.is_empty() {
            a.to_string()
        } else if !b.is_empty() {
            b.to_string()
        } else {
            String::new()
        }
    };
    let mut sizes: Vec<f64> = Vec::new();
    for k in 12..=20 {
        sizes.push(n(k));
    }
    let lorl = n(22);
    let cfac = {
        let c = n(23);
        if c == 0.0 { 1.0 } else { c }
    };
    let n_sets = n(25);
    if !isint(n_sets) || n_sets < 1.0 || n_sets > 20.0 {
        return Err(err("ldt.lamps"));
    }
    let mut k = 26usize;
    let mut lumens = 0.0;
    let mut watts = 0.0;
    for _ in 0..(n_sets as usize) {
        let cnt = n(k);
        let flux = n(k + 2);
        let w = n(k + 5);
        lumens += cnt.abs() * flux;
        watts += w;
        k += 6;
    }
    k += 10; // direct ratios
    let mc_n = mc as usize;
    let ng_n = ng as usize;
    let planes_f = if symm == 0.0 {
        mc
    } else if symm == 1.0 {
        1.0
    } else if symm == 4.0 {
        mc / 4.0 + 1.0
    } else {
        mc / 2.0 + 1.0
    };
    if !isint(planes_f) || planes_f < 1.0 {
        return Err(err("ldt.header"));
    }
    // cAng then gAng then the planes' rows; the same walk over the numbers like the JS `take` closure
    let mut c_ang: Vec<f64> = Vec::new();
    let mut g_ang: Vec<f64> = Vec::new();
    for _ in 0..mc_n {
        let v = n(k);
        k += 1;
        if !v.is_finite() {
            return Err(err("ldt.numbers"));
        }
        c_ang.push(v);
    }
    for _ in 0..ng_n {
        let v = n(k);
        k += 1;
        if !v.is_finite() {
            return Err(err("ldt.numbers"));
        }
        g_ang.push(v);
    }
    let planes = planes_f as usize;
    let mut raw: Vec<Vec<f64>> = Vec::new();
    for _ in 0..planes {
        let mut row: Vec<f64> = Vec::new();
        for _ in 0..ng_n {
            let v = n(k);
            k += 1;
            if !v.is_finite() {
                return Err(err("ldt.short"));
            }
            row.push(v);
        }
        raw.push(row);
    }
    if c_ang.is_empty() {
        c_ang.push(0.0);
    }
    let scale = (if lumens != 0.0 { lumens } else { 1000.0 }) / 1000.0 * (if lorl > 0.0 { lorl / 100.0 } else { 1.0 }) * cfac;
    let step = if dc > 0.0 {
        dc
    } else if mc != 0.0 {
        360.0 / mc
    } else {
        0.0
    };
    let stored: Vec<(f64, Vec<f64>)> = raw
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let c = if symm == 1.0 { 0.0 } else { c_ang.get(i).copied().unwrap_or(i as f64 * step) };
            (c, row.iter().map(|x| x * scale).collect())
        })
        .collect();
    let mut out: Vec<(f64, Vec<f64>)> = Vec::new();
    let put = |c: f64, row: &Vec<f64>, out: &mut Vec<(f64, Vec<f64>)>| {
        let key = round_angle(c);
        if !out.iter().any(|(k, _)| *k == key) {
            out.push((key, row.clone()));
        }
    };
    for (c, row) in &stored {
        put(*c, row, &mut out);
        if symm == 2.0 || symm == 4.0 {
            put(360.0 - c, row, &mut out);
        }
        if symm == 3.0 || symm == 4.0 {
            put(180.0 - c, row, &mut out);
            put(180.0 + c, row, &mut out);
        }
        if symm == 3.0 {
            put(360.0 - (180.0 - c), row, &mut out);
        }
    }
    if symm == 1.0 {
        out.clear();
        if let Some(first) = stored.first() {
            put(0.0, &first.1, &mut out);
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut hh: Vec<f64> = out.iter().map(|(k, _)| *k).collect();
    let mut cc: Vec<Vec<f64>> = out.iter().map(|(_, r)| r.clone()).collect();
    if hh.first() != Some(&0.0) {
        return Err(err("ldt.planes"));
    }
    if hh.last() != Some(&360.0) {
        hh.push(360.0);
        let first = cc.first().cloned().unwrap_or_default();
        cc.push(first);
    }
    let mut keywords: BTreeMap<String, String> = BTreeMap::new();
    keywords.insert("TYPE".into(), crate::js::num_str(ptype));
    finish(Photo {
        format: "ldt",
        name,
        lumens,
        watts,
        v_angles: g_ang,
        h_angles: hh,
        cd: cc,
        sym: if symm == 1.0 {
            "axial"
        } else if symm == 0.0 {
            "none"
        } else if symm == 4.0 {
            "quadrant"
        } else {
            "bilateral"
        },
        width: sizes.get(1).copied().unwrap_or(0.0),
        length: sizes.first().copied().unwrap_or(0.0),
        height: sizes.get(2).copied().unwrap_or(0.0),
        max_cd: 0.0,
        keywords,
    })
}

fn finish(mut p: Photo) -> Result<Photo, PhotoErr> {
    p.max_cd = p.cd.iter().flatten().fold(0.0_f64, |m, v| max(m, *v));
    if !(p.max_cd > 0.0) || p.cd.iter().flatten().any(|x| !x.is_finite() || *x < 0.0) {
        return Err(err("photo.empty"));
    }
    p.name = crate::js::slice16(&p.name, 120);
    Ok(p)
}

/// `parsePhotometry(text, fileName)`: an IES file when the text says so (or the name ends in `.ies`), an LDT file
/// otherwise.
pub fn parse_photometry(text: &str, file_name: &str) -> Result<Photo, PhotoErr> {
    let s = text;
    let t = s.trim_start();
    if (t.len() >= 5 && t[..5].eq_ignore_ascii_case("IESNA")) || s.split('\n').any(|l| is_tilt(l.trim())) {
        return parse_ies(s);
    }
    let ext = file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric()));
    if ext.as_deref() == Some("ies") {
        return parse_ies(s);
    }
    parse_ldt(s)
}

// ------------------------------------------------------------------------------------------------------------- lookup and maths

/// The bracket of x in the sorted angles a: (lo, hi, fraction between them).
fn bracket(a: &[f64], x: f64) -> (usize, usize, f64) {
    if x <= a[0] {
        return (0, 0, 0.0);
    }
    let last = a.len() - 1;
    if x >= a[last] {
        return (last, last, 0.0);
    }
    let (mut lo, mut hi) = (0usize, last);
    while hi - lo > 1 {
        let m = (lo + hi) / 2;
        if a[m] <= x {
            lo = m;
        } else {
            hi = m;
        }
    }
    (lo, hi, (x - a[lo]) / (a[hi] - a[lo]))
}

/// `candela(photo, gamma, c)`: candela at vertical angle gamma (0 = nadir … 180) and horizontal angle c (0…360),
/// bilinear; zero beyond the last measured vertical angle when it is short of 180.
pub fn candela(photo: &Photo, gamma: f64, c: f64) -> f64 {
    let cc = ((c % 360.0) + 360.0) % 360.0;
    let g = max(0.0, min(180.0, gamma));
    let v = &photo.v_angles;
    let last = *v.last().unwrap_or(&0.0);
    if g > last + 1e-9 && last < 179.99 {
        return 0.0;
    }
    let (h0, h1, fh) = bracket(&photo.h_angles, cc);
    let (v0, v1, fv) = bracket(v, g);
    let a = photo.cd[h0][v0] * (1.0 - fv) + photo.cd[h0][v1] * fv;
    let b = photo.cd[h1][v0] * (1.0 - fv) + photo.cd[h1][v1] * fv;
    a * (1.0 - fh) + b * fh
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit3(a: [f64; 3]) -> [f64; 3] {
    let l = a[0].hypot(a[1]).hypot(a[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// A luminaire's axes: n = nadir (default straight down), r = the C0 direction (default +x, turned `rot_deg` about n),
/// s = r turned 90° about n.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    pub n: [f64; 3],
    pub r: [f64; 3],
    pub s: [f64; 3],
}

/// `frame(aim, rotDeg)`: the luminaire axes.
pub fn frame(aim: [f64; 3], rot_deg: f64) -> Frame {
    let n = unit3(aim);
    let r0 = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let d = dot3(r0, n);
    let r0 = unit3([r0[0] - d * n[0], r0[1] - d * n[1], r0[2] - d * n[2]]);
    let s0 = cross3(n, r0);
    let t = rad(rot_deg);
    let r = unit3([r0[0] * t.cos() + s0[0] * t.sin(), r0[1] * t.cos() + s0[1] * t.sin(), r0[2] * t.cos() + s0[2] * t.sin()]);
    Frame { n, r, s: cross3(n, r) }
}

/// A luminaire for the illuminance maths: its photo, its place (plan mm), its aim (default straight down), its
/// rotation about the aim (default 0) and its flux factor (default 1).
#[derive(Clone, Copy)]
pub struct Luminaire<'a> {
    pub photo: &'a Photo,
    pub p: [f64; 3],
    pub aim: [f64; 3],
    pub rot: f64,
    pub scale: f64,
}

/// A luminaire aimed straight down, not rotated, at its full flux.
pub fn luminaire<'a>(photo: &'a Photo, p: [f64; 3]) -> Luminaire<'a> {
    Luminaire { photo, p, aim: [0.0, 0.0, -1.0], rot: 0.0, scale: 1.0 }
}

/// `illuminanceAt(luminaires, p, normal, llf)`: the direct illuminance (lux) on a surface with the given unit normal.
pub fn illuminance_at(luminaires: &[Luminaire], p: [f64; 3], normal: [f64; 3], llf: f64) -> f64 {
    let mut e = 0.0;
    for l in luminaires {
        let f = frame(l.aim, l.rot);
        let v = [(p[0] - l.p[0]) / 1000.0, (p[1] - l.p[1]) / 1000.0, (p[2] - l.p[2]) / 1000.0];
        let d2 = dot3(v, v);
        if d2 < 1e-6 {
            continue;
        }
        let d = d2.sqrt();
        let u = [v[0] / d, v[1] / d, v[2] / d];
        let gamma = max(-1.0, min(1.0, dot3(u, f.n))).acos() * 180.0 / std::f64::consts::PI;
        let c = dot3(u, f.s).atan2(dot3(u, f.r)) * 180.0 / std::f64::consts::PI;
        let cos_t = -dot3(u, normal); // the light arrives against the surface normal
        if cos_t <= 0.0 {
            continue;
        }
        e += (candela(l.photo, gamma, c) * l.scale) * cos_t / d2;
    }
    e * llf
}

fn inside(poly: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut c = false;
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        if ((a[1] > y) != (b[1] > y)) && x < ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

fn dist_to_edge(poly: &[[f64; 2]], x: f64, y: f64) -> f64 {
    let mut m = f64::INFINITY;
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        let u = if l2 != 0.0 { max(0.0, min(1.0, ((x - a[0]) * dx + (y - a[1]) * dy) / l2)) } else { 0.0 };
        m = min(m, (x - a[0] - dx * u).hypot(y - a[1] - dy * u));
    }
    m
}

/// `gridPoints(…)'s answer`: the cell-centre points inside the polygon at the workplane height, and the grid's counts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GridPoints {
    pub points: Vec<[f64; 3]>,
    pub nx: f64,
    pub ny: f64,
    pub too_many: bool,
}

/// `gridPoints(polygon, { spacing, height, margin })`: cell-centre points inside the polygon [[x, y]] mm at `height`
/// (workplane), spacing mm, none nearer than `margin` to the edge. At most 40 000 points.
pub fn grid_points(polygon: &[[f64; 2]], spacing: f64, height: f64, margin: f64) -> GridPoints {
    let xs: Vec<f64> = polygon.iter().map(|p| p[0]).collect();
    let ys: Vec<f64> = polygon.iter().map(|p| p[1]).collect();
    let x0 = xs.iter().copied().fold(f64::INFINITY, min);
    let x1 = xs.iter().copied().fold(f64::NEG_INFINITY, max);
    let y0 = ys.iter().copied().fold(f64::INFINITY, min);
    let y1 = ys.iter().copied().fold(f64::NEG_INFINITY, max);
    let nx = max(1.0, round((x1 - x0) / spacing));
    let ny = max(1.0, round((y1 - y0) / spacing));
    if nx * ny > 40000.0 {
        return GridPoints { points: Vec::new(), nx: 0.0, ny: 0.0, too_many: true };
    }
    let (dx, dy) = ((x1 - x0) / nx, (y1 - y0) / ny);
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for i in 0..(nx as usize) {
        for j in 0..(ny as usize) {
            let x = x0 + dx * (i as f64 + 0.5);
            let y = y0 + dy * (j as f64 + 0.5);
            if inside(polygon, x, y) && (margin == 0.0 || dist_to_edge(polygon, x, y) >= margin) {
                pts.push([x, y, height]);
            }
        }
    }
    GridPoints { points: pts, nx, ny, too_many: false }
}

/// The statistics of a grid's values.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stats {
    pub n: usize,
    pub min: f64,
    pub max: f64,
    pub avg: f64,
    /// min / avg
    pub min_avg: f64,
    /// min / max
    pub min_max: f64,
}

/// `stats(values)`: the lowest, highest and average lux and the min/avg and min/max ratios.
pub fn stats(values: &[f64]) -> Stats {
    if values.is_empty() {
        return Stats::default();
    }
    let mut mn = f64::INFINITY;
    let mut mx = f64::NEG_INFINITY;
    let mut sum = 0.0;
    for v in values {
        if *v < mn {
            mn = *v;
        }
        if *v > mx {
            mx = *v;
        }
        sum += *v;
    }
    let avg = sum / values.len() as f64;
    Stats {
        n: values.len(),
        min: mn,
        max: mx,
        avg,
        min_avg: if avg > 0.0 { mn / avg } else { 0.0 },
        min_max: if mx > 0.0 { mn / mx } else { 0.0 },
    }
}

/// `computeGrid(…)`'s answer: the points, their values, the statistics, the area (m²) and the power totals.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GridResult {
    pub points: Vec<[f64; 3]>,
    pub values: Vec<f64>,
    pub spacing: f64,
    pub stats: Stats,
    pub too_many: bool,
    pub area_m2: f64,
    pub lumens: f64,
    pub watts: f64,
    /// W/m²
    pub lpd: f64,
    pub nx: f64,
    pub ny: f64,
}

/// `computeGrid({ luminaires, polygon, spacing, height, margin, normal, llf })`: the grid's illuminance, its statistics,
/// the area's m², the luminaires' lumens and watts and the lighting power density (W/m²).
#[allow(clippy::too_many_arguments)]
pub fn compute_grid(
    luminaires: &[Luminaire],
    polygon: &[[f64; 2]],
    spacing: f64,
    height: f64,
    margin: f64,
    normal: [f64; 3],
    llf: f64,
) -> GridResult {
    let g = grid_points(polygon, spacing, height, margin);
    if g.too_many {
        return GridResult { too_many: true, stats: stats(&[]), ..GridResult::default() };
    }
    let values: Vec<f64> = g.points.iter().map(|p| illuminance_at(luminaires, *p, normal, llf)).collect();
    let mut area = 0.0;
    let n = polygon.len();
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        area += a[0] * b[1] - b[0] * a[1];
    }
    let area = area.abs() / 2e6;
    let lumens: f64 = luminaires.iter().map(|l| l.photo.lumens * l.scale).sum();
    let watts: f64 = luminaires.iter().map(|l| l.photo.watts * l.scale).sum();
    GridResult {
        stats: stats(&values),
        points: g.points,
        values,
        spacing,
        too_many: false,
        area_m2: area,
        lumens,
        watts,
        lpd: if area > 0.0 { watts / area } else { 0.0 },
        nx: g.nx,
        ny: g.ny,
    }
}

/// The typed targets of a lighting check: average lux, lowest lux, uniformity (min/avg) and the W/m² limit.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Targets {
    pub avg_lux: f64,
    pub min_lux: f64,
    pub uniformity: f64,
    pub lpd: f64,
}

/// One check against a target: its key (`avg` | `min` | `uniformity` | `lpd`), the comparison, the target, what was found
/// and whether it passes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TargetCheck {
    pub key: &'static str,
    pub op: &'static str,
    pub req: f64,
    pub found: f64,
    pub ok: bool,
}

/// `checkTargets(res, targets)`: the checks a grid passes or fails against the typed targets.
pub fn check_targets(res: &GridResult, t: &Targets) -> Vec<TargetCheck> {
    let s = &res.stats;
    let mut out: Vec<TargetCheck> = Vec::new();
    if t.avg_lux > 0.0 {
        out.push(TargetCheck { key: "avg", op: ">=", req: t.avg_lux, found: s.avg, ok: s.avg >= t.avg_lux });
    }
    if t.min_lux > 0.0 {
        out.push(TargetCheck { key: "min", op: ">=", req: t.min_lux, found: s.min, ok: s.min >= t.min_lux });
    }
    if t.uniformity > 0.0 {
        out.push(TargetCheck { key: "uniformity", op: ">=", req: t.uniformity, found: s.min_avg, ok: s.min_avg >= t.uniformity });
    }
    if t.lpd > 0.0 && res.area_m2 > 0.0 {
        out.push(TargetCheck { key: "lpd", op: "<=", req: t.lpd, found: res.lpd, ok: res.lpd <= t.lpd });
    }
    out
}

/// `gridCsv(res)`: the CSV of the grid (x, y, z mm, lux) with the header.
pub fn grid_csv(res: &GridResult) -> String {
    let mut out = String::from("x_mm,y_mm,z_mm,lux\n");
    for (i, p) in res.points.iter().enumerate() {
        out.push_str(&format!(
            "{},{},{},{:.1}\n",
            crate::js::num_str(round(p[0])),
            crate::js::num_str(round(p[1])),
            crate::js::num_str(round(p[2])),
            res.values.get(i).copied().unwrap_or(f64::NAN)
        ));
    }
    out
}

/// `heatColor(v, max)`: the colour of a lux value on a blue (0) to red (max) scale, as an `hsl()` string.
pub fn heat_color(v: f64, mx: f64) -> String {
    let f = if mx > 0.0 { min(1.0, max(0.0, v / mx)) } else { 0.0 };
    format!("hsl({} 75% 50%)", round(240.0 * (1.0 - f)))
}

/// One cell of the colour map: its place and size in percent of the map, its lux and its colour.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeatCell {
    pub left: f64,
    pub top: f64,
    pub w: f64,
    pub h: f64,
    pub lux: f64,
    pub color: String,
}

/// The grid as a colour map: its cells, its aspect (width / height) and the lux at the red end.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeatCells {
    pub cells: Vec<HeatCell>,
    pub aspect: f64,
    pub max: f64,
}

/// `heatCells(res)`: the grid as a colour map, or None with no points. Cells are the grid points' squares (`spacing` wide),
/// so a room that is not a rectangle leaves its corners empty.
pub fn heat_cells(res: &GridResult) -> Option<HeatCells> {
    if res.points.is_empty() || !(res.spacing > 0.0) {
        return None;
    }
    let sp = res.spacing;
    let xs: Vec<f64> = res.points.iter().map(|p| p[0]).collect();
    let ys: Vec<f64> = res.points.iter().map(|p| p[1]).collect();
    let x0 = xs.iter().copied().fold(f64::INFINITY, min) - sp / 2.0;
    let y1 = ys.iter().copied().fold(f64::NEG_INFINITY, max) + sp / 2.0;
    let w = xs.iter().copied().fold(f64::NEG_INFINITY, max) + sp / 2.0 - x0;
    let h = y1 - (ys.iter().copied().fold(f64::INFINITY, min) - sp / 2.0);
    let mx = res.values.iter().copied().fold(1e-9, max);
    let mut cells: Vec<HeatCell> = Vec::new();
    for (i, p) in res.points.iter().enumerate() {
        let lux = res.values.get(i).copied().unwrap_or(0.0);
        cells.push(HeatCell {
            left: ((p[0] - sp / 2.0 - x0) / w) * 100.0,
            top: ((y1 - (p[1] + sp / 2.0)) / h) * 100.0,
            w: (sp / w) * 100.0,
            h: (sp / h) * 100.0,
            lux,
            color: heat_color(lux, mx),
        });
    }
    Some(HeatCells { cells, aspect: w / h, max: mx })
}

fn csv_cell(v: &str) -> String {
    let mut x = v.to_string();
    if x.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        x = format!("'{x}");
    }
    if x.contains(['"', ',', '\r', '\n']) {
        x = format!("\"{}\"", x.replace('"', "\"\""));
    }
    x
}

/// One area of a lighting report: its name, how many luminaires, its grid result and its checks.
pub struct LightArea<'a> {
    pub name: &'a str,
    pub luminaires: f64,
    pub res: &'a GridResult,
    pub checks: &'a [TargetCheck],
}

fn f1(x: f64, d: usize) -> String {
    if x.is_finite() { format!("{:.*}", d, x) } else { String::new() }
}

/// `lightingReportCsv(areas)`: one row per area (name, luminaires, area, lumens, watts, W/m², lowest, average, highest
/// lux, uniformity, checks) and then every grid point. Formula-looking names are quoted.
pub fn lighting_report_csv(areas: &[LightArea]) -> String {
    let mut rows: Vec<Vec<String>> = vec![vec![
        "area".into(),
        "luminaires".into(),
        "area_m2".into(),
        "lumens".into(),
        "watts".into(),
        "w_per_m2".into(),
        "min_lux".into(),
        "avg_lux".into(),
        "max_lux".into(),
        "min_over_avg".into(),
        "targets".into(),
    ]];
    for a in areas {
        let checks: Vec<String> = a.checks.iter().map(|c| format!("{}{}", c.key, if c.ok { " ok" } else { " FAILS" })).collect();
        rows.push(vec![
            a.name.to_string(),
            crate::js::num_str(a.luminaires),
            f1(a.res.area_m2, 1),
            f1(a.res.lumens, 0),
            f1(a.res.watts, 0),
            f1(a.res.lpd, 2),
            f1(a.res.stats.min, 1),
            f1(a.res.stats.avg, 1),
            f1(a.res.stats.max, 1),
            f1(a.res.stats.min_avg, 2),
            checks.join("; "),
        ]);
    }
    rows.push(Vec::new());
    rows.push(vec!["area".into(), "x_mm".into(), "y_mm".into(), "z_mm".into(), "lux".into()]);
    for a in areas {
        for (i, p) in a.res.points.iter().enumerate() {
            rows.push(vec![
                a.name.to_string(),
                crate::js::num_str(round(p[0])),
                crate::js::num_str(round(p[1])),
                crate::js::num_str(round(p[2])),
                f1(a.res.values.get(i).copied().unwrap_or(f64::NAN), 1),
            ]);
        }
    }
    let body: Vec<String> = rows.iter().map(|r| r.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(",")).collect();
    format!("{}\n", body.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    fn ies_text() -> String {
        // a Type C, metres file: 1 lamp of 1000 lm, 3 vertical angles (0, 90, 180), h angles 0 and 90 (quadrant symmetry)
        [
            "IESNA:LM-63-1995",
            "[TEST] TEST-1",
            "[LUMINAIRE] Acme 1000",
            "TILT=NONE",
            "1 1000 1 3 2 1 2 0.5 0.5 0.1 0 0 1000 0 90 180 0 90 1000 900 800 700 600 500",
        ]
        .join("\n")
    }

    fn ldt_text() -> String {
        // an EULUMDAT file: Type C, symmetry 0 (none), 2 C-planes (0 and 90), 2 gamma angles (0, 90), 1 lamp set
        let mut lines: Vec<String> = (0..50).map(|_| String::new()).collect();
        lines[0] = "0".into();
        lines[1] = "1".into();
        lines[2] = "0".into();
        lines[3] = "2".into();
        lines[4] = "90".into();
        lines[5] = "2".into();
        lines[6] = "0".into();
        lines[8] = "Test lamp".into();
        for (i, v) in ["500", "100", "50", "400", "80", "40", "380", "60", "30"].iter().enumerate() {
            lines[12 + i] = (*v).into();
        }
        lines[22] = "0.9".into();
        lines[23] = "1".into();
        lines[25] = "1".into();
        for (i, v) in ["1", "0", "1000", "0", "0", "100"].iter().enumerate() {
            lines[26 + i] = (*v).into();
        }
        lines[42] = "0".into();
        lines[43] = "90".into();
        lines[44] = "0".into();
        lines[45] = "90".into();
        lines[46] = "1000".into();
        lines[47] = "800".into();
        lines[48] = "500".into();
        lines[49] = "400".into();
        lines.join("\n")
    }

    #[test]
    fn photometry_files_candela_grid_and_reports_as_the_js() {
        // an IES LM-63 file, expanded by the quadrant symmetry its angles announce
        let p = parse_ies(&ies_text()).unwrap();
        assert_eq!((p.format, p.name.as_str(), p.sym), ("ies", "Acme 1000", "quadrant"));
        close(p.lumens, 1000.0);
        close(p.watts, 1000.0);
        assert_eq!(p.v_angles, vec![0.0, 90.0, 180.0]);
        assert_eq!(p.h_angles, vec![0.0, 90.0, 180.0, 270.0, 360.0]);
        assert_eq!(p.cd.len(), 5);
        assert_eq!(p.cd[0], vec![1000.0, 900.0, 800.0]);
        assert_eq!(p.cd[1], vec![700.0, 600.0, 500.0]);
        assert_eq!(p.cd[2], vec![1000.0, 900.0, 800.0]);
        assert_eq!(p.cd[4], vec![1000.0, 900.0, 800.0]);
        close(p.max_cd, 1000.0);
        close(p.width, 500.0);
        close(p.length, 500.0);
        close(p.height, 100.0);
        // a file with no TILT line is refused; an unknown tilt; Type B is refused with its letter
        assert_eq!(parse_ies("IESNA:LM-63-1995\nno tilt here").unwrap_err().key, "ies.notilt");
        assert_eq!(parse_ies("IESNA:LM-63-1995\nTILT=FOO\n1").unwrap_err().key, "ies.tilt");
        // bilinear lookup: gamma 45, c 45 lies between both sets
        close(candela(&p, 45.0, 45.0), 800.0);
        close(candela(&p, 0.0, 0.0), 1000.0);
        close(candela(&p, 180.0, 270.0), 500.0); // the 270° row mirrors the measured 90° one

        // an EULUMDAT file: scaled by lamps × light output ratio × correction factor
        let q = parse_ldt(&ldt_text()).unwrap();
        assert_eq!((q.format, q.name.as_str(), q.sym), ("ldt", "Test lamp", "none"));
        close(q.lumens, 1000.0);
        close(q.watts, 100.0);
        assert_eq!(q.v_angles, vec![0.0, 90.0]);
        assert_eq!(q.h_angles, vec![0.0, 90.0, 360.0]);
        close(q.cd[0][0], 9.0);
        close(q.cd[0][1], 7.2);
        close(q.cd[1][0], 4.5);
        close(q.cd[2][0], 9.0);
        close(q.max_cd, 9.0);
        close(q.width, 100.0);
        close(q.length, 500.0);
        close(q.height, 50.0);
        assert_eq!(q.keywords.get("TYPE").map(String::as_str), Some("1"));
        assert_eq!(parse_ldt("short").unwrap_err().key, "ldt.short");
        // beyond the last measured vertical angle (short of 180) the candela is zero
        close(candela(&q, 0.0, 0.0), 9.0);
        close(candela(&q, 120.0, 0.0), 0.0);
        // parsePhotometry: the text decides, else the name's extension
        assert_eq!(parse_photometry(&ies_text(), "x.txt").unwrap().format, "ies");
        assert_eq!(parse_photometry(&ldt_text(), "x.ldt").unwrap().format, "ldt");
        // bad numbers / empty photometry
        let empty = ies_text().replace("1000 900 800 700 600 500", "0 0 0 0 0 0");
        assert_eq!(parse_ies(&empty).unwrap_err().key, "photo.empty");
        assert_eq!(parse_ies("IESNA:LM-63-1995\nTILT=NONE\n1 2 3").unwrap_err().key, "ies.numbers");

        // frame and direct illuminance: 1000 cd straight down gives 1000 lux at 1 m (× the light loss factor)
        let f = frame([0.0, 0.0, -1.0], 0.0);
        assert_eq!((f.n, f.r, f.s), ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]));
        let photo = Photo {
            format: "ldt",
            name: "axial".into(),
            lumens: 1000.0,
            watts: 100.0,
            v_angles: vec![0.0, 90.0],
            h_angles: vec![0.0, 360.0],
            cd: vec![vec![1000.0, 500.0], vec![1000.0, 500.0]],
            sym: "axial",
            width: 0.0,
            length: 0.0,
            height: 0.0,
            max_cd: 1000.0,
            keywords: BTreeMap::new(),
        };
        let lum = luminaire(&photo, [0.0, 0.0, 0.0]);
        close(illuminance_at(&[lum], [0.0, 0.0, -1000.0], [0.0, 0.0, 1.0], 1.0), 1000.0);
        close(illuminance_at(&[lum], [0.0, 0.0, -1000.0], [0.0, 0.0, 1.0], 0.8), 800.0);
        // 45° off the axis at 2 m: I(45) = 750 cd, cos 45°, d² = 2 → 750·0.7071/2
        close(illuminance_at(&[lum], [1000.0, 0.0, -1000.0], [0.0, 0.0, 1.0], 1.0), 750.0 * 0.7071067811865476 / 2.0);
        // a surface facing away gets nothing
        close(illuminance_at(&[lum], [0.0, 0.0, -1000.0], [0.0, 0.0, -1.0], 1.0), 0.0);

        // the grid: a 2 m × 1.5 m room, 500 mm spacing, 800 mm workplane
        let poly = vec![[0.0, 0.0], [2000.0, 0.0], [2000.0, 1500.0], [0.0, 1500.0]];
        let g = grid_points(&poly, 500.0, 800.0, 0.0);
        assert_eq!((g.nx, g.ny, g.too_many, g.points.len()), (4.0, 3.0, false, 12));
        assert_eq!(g.points[0], [250.0, 250.0, 800.0]);
        assert_eq!(grid_points(&poly, 500.0, 800.0, 300.0).points.len(), 2); // only the two central cells stand 300 mm off every edge
        assert_eq!(grid_points(&poly, 500.0, 800.0, 200.0).points.len(), 12);
        assert!(grid_points(&poly, 4.0, 800.0, 0.0).too_many);
        // stats
        let s = stats(&[100.0, 200.0, 300.0]);
        assert_eq!(s.n, 3);
        close(s.min, 100.0);
        close(s.max, 300.0);
        close(s.avg, 200.0);
        close(s.min_avg, 0.5);
        close(s.min_max, 100.0 / 300.0);
        assert_eq!(stats(&[]).n, 0);
        // computeGrid: one luminaire 2.5 m up over the room; area 3 m²; 100 W
        let up = luminaire(&photo, [1000.0, 750.0, 2500.0]);
        let res = compute_grid(&[up], &poly, 500.0, 800.0, 0.0, [0.0, 0.0, 1.0], 0.8);
        assert_eq!((res.points.len(), res.values.len(), res.stats.n, res.too_many), (12, 12, 12, false));
        close(res.area_m2, 3.0);
        close(res.lumens, 1000.0);
        close(res.watts, 100.0);
        close(res.lpd, 100.0 / 3.0);
        assert!(res.stats.min > 0.0 && res.stats.max >= res.stats.min && res.stats.avg > res.stats.min);
        close(res.values[0], illuminance_at(&[up], res.points[0], [0.0, 0.0, 1.0], 0.8));
        let too = compute_grid(&[up], &poly, 4.0, 800.0, 0.0, [0.0, 0.0, 1.0], 0.8);
        assert!(too.too_many && too.points.is_empty() && too.values.is_empty());
        // checkTargets: avg, min, uniformity and lpd checks; a target of 0 is not checked
        let checks = check_targets(&res, &Targets { avg_lux: 50.0, min_lux: 10.0, uniformity: 0.01, lpd: 40.0 });
        let keys: Vec<&str> = checks.iter().map(|c| c.key).collect();
        assert_eq!(keys, vec!["avg", "min", "uniformity", "lpd"]);
        assert!(checks.iter().all(|c| c.ok));
        assert_eq!(checks[3].op, "<=");
        let fail = check_targets(&res, &Targets { avg_lux: 99999.0, min_lux: 0.0, uniformity: 0.0, lpd: 0.0 });
        assert_eq!(fail.len(), 1);
        assert!(!fail[0].ok);
        // the grid CSV and the colour map
        let csv = grid_csv(&res);
        assert!(csv.starts_with("x_mm,y_mm,z_mm,lux\n"));
        assert_eq!(csv.lines().count(), 13);
        assert!(csv.lines().nth(1).unwrap().starts_with("250,250,800,"));
        assert_eq!(heat_color(0.0, 100.0), "hsl(240 75% 50%)");
        assert_eq!(heat_color(50.0, 100.0), "hsl(120 75% 50%)");
        assert_eq!(heat_color(100.0, 100.0), "hsl(0 75% 50%)");
        let hc = heat_cells(&res).unwrap();
        assert_eq!(hc.cells.len(), 12);
        close(hc.aspect, 2000.0 / 1500.0);
        close(hc.max, res.stats.max);
        close(hc.cells[0].left, 0.0);
        close(hc.cells[0].top, 100.0 * 1000.0 / 1500.0);
        close(hc.cells[0].w, 25.0);
        close(hc.cells[0].h, 100.0 * 500.0 / 1500.0);
        assert!(hc.cells[0].color.starts_with("hsl("));
        assert!(heat_cells(&GridResult::default()).is_none());
        // the lighting report CSV: areas row, blank row, then every grid point; formula-looking names are quoted
        let area = LightArea { name: "=SUM(A1)", luminaires: 1.0, res: &res, checks: &checks };
        let rep = lighting_report_csv(&[area]);
        let ls: Vec<&str> = rep.lines().collect();
        assert!(ls[0].starts_with("area,luminaires,area_m2,lumens,watts,w_per_m2,min_lux,avg_lux,max_lux,min_over_avg,targets"));
        assert!(ls[1].starts_with("'=SUM(A1),1,3.0,1000,100,33.33,"), "{}", ls[1]);
        assert!(ls[1].ends_with("avg ok; min ok; uniformity ok; lpd ok"));
        assert_eq!(ls[2], "");
        assert_eq!(ls[3], "area,x_mm,y_mm,z_mm,lux");
        assert!(ls[4].starts_with("'=SUM(A1),250,250,800,"));
        assert_eq!(ls.len(), 4 + 12);
    }
}
