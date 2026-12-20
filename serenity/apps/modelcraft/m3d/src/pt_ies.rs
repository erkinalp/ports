//! render/pt-ies.js — IES photometric files (IESNA LM-63) for the path tracer's lamps (0.7 RN.3; RENDER-SPEC § 5.2). Our own
//! reader written from the LM-63-1995 / LM-63-2002 layout; the file is untrusted input: every count is checked and capped,
//! the text is never evaluated, and a file that does not parse is refused with a code. Ported from
//! `modelcraft-v0.14.0/app/render/pt-ies.js`: IesError (code not_ies/bad_numbers/too_big/unsupported), read_ies (header
//! format, keywords, TILT handling, numbers, type C only, increasing angles in range, candela × multiplier, flux > 0),
//! candela_at (horizontal symmetry, vertical range, bilinear), profile_grid (nTheta × nPhi multiplier with sphere mean 1),
//! grid_lookup (bilinear, φ wrapping).

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fmt;

use regex::Regex;

use crate::js;
use crate::jsmath::JsMath;

pub const MAX_ANGLES: usize = 4096;
pub const MAX_VALUES: usize = 1 << 20;
pub const MAX_TEXT: usize = 4 << 20;

/// A refused file: `code` is the machine code, `message` the developer text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IesError {
    pub code: &'static str,
    pub message: String,
}
impl IesError {
    fn new(code: &'static str, message: impl Into<String>) -> IesError {
        IesError { code, message: message.into() }
    }
}
impl fmt::Display for IesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}
impl std::error::Error for IesError {}

/// A parsed photometric file.
#[derive(Debug, Clone, PartialEq)]
pub struct Ies {
    pub format: String,
    pub keywords: BTreeMap<String, String>,
    pub lamps: f64,
    pub lumens: f64,
    pub multiplier: f64,
    /// Photometric type (1 = C).
    pub ty: f64,
    pub units: f64,
    pub size: [f64; 3],
    pub vertical: Vec<f64>,
    pub horizontal: Vec<f64>,
    /// h × v candela (horizontal major).
    pub candela: Vec<f64>,
    /// ∫ I dω over the sphere.
    pub flux: f64,
}

fn jmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}
fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}
/// `x || 1` (0 and NaN are falsy).
fn or1(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 1.0 } else { x }
}

fn take(nums: &[f64], k: &mut usize, n: usize) -> Result<Vec<f64>, IesError> {
    if *k + n > nums.len() {
        return Err(IesError::new("bad_numbers", "the file ends early"));
    }
    let out = nums[*k..*k + n].to_vec();
    *k += n;
    Ok(out)
}

/// Read an LM-63 file (type C); Err carries the refusal code and message.
pub fn read_ies(text: &str) -> Result<Ies, IesError> {
    if text.is_empty() {
        return Err(IesError::new("not_ies", "empty"));
    }
    if text.chars().count() > MAX_TEXT {
        return Err(IesError::new("too_big", "file too large"));
    }
    let norm = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut i = 0usize;
    let mut format = "LM-63-1986".to_string();
    let first = lines[0].trim();
    let re_hdr = Regex::new(r"(?i)^IESNA\s*:?\s*LM-63-(\d{4})").map_err(|e| IesError::new("not_ies", e.to_string()))?;
    let re_year = Regex::new(r"(?i)LM-63-(\d{4})").map_err(|e| IesError::new("not_ies", e.to_string()))?;
    let re_91 = Regex::new(r"(?i)^IESNA91").map_err(|e| IesError::new("not_ies", e.to_string()))?;
    if re_hdr.is_match(first) {
        let m = re_year.find(first).map(|m| m.as_str().to_string()).unwrap_or_default();
        let year: String = m.chars().rev().take(4).collect::<String>().chars().rev().collect();
        format = format!("LM-63-{year}");
        i = 1;
    } else if re_91.is_match(first) {
        format = "LM-63-1991".to_string();
        i = 1;
    }
    let mut keywords: BTreeMap<String, String> = BTreeMap::new();
    let mut tilt: Option<String> = None;
    let re_tilt = Regex::new(r"(?i)^TILT\s*=").map_err(|e| IesError::new("not_ies", e.to_string()))?;
    let re_kw = Regex::new(r"(?i)^\[([A-Z0-9_]+)\]\s*(.*)$").map_err(|e| IesError::new("not_ies", e.to_string()))?;
    while i < lines.len() {
        let l = lines[i].trim();
        if re_tilt.is_match(l) {
            let after = l.split('=').nth(1).unwrap_or("").trim().to_uppercase();
            tilt = Some(after);
            i += 1;
            break;
        }
        if let Some(caps) = re_kw.captures(l) {
            let key = caps.get(1).map(|m| m.as_str()).unwrap_or("").to_uppercase();
            let val: String = caps.get(2).map(|m| m.as_str()).unwrap_or("").chars().take(500).collect();
            if keywords.len() < 200 {
                let newval = match keywords.get(&key) {
                    Some(old) if !old.is_empty() => format!("{old} {val}"),
                    _ => val,
                };
                keywords.insert(key, newval);
            }
        }
        i += 1;
    }
    let Some(tilt) = tilt else { return Err(IesError::new("not_ies", "no TILT line")) };
    // the rest: numbers separated by spaces, tabs, commas or new lines
    let mut nums: Vec<f64> = Vec::new();
    let re_sep = Regex::new(r"[\s,]+").map_err(|e| IesError::new("not_ies", e.to_string()))?;
    for line in &lines[i..] {
        for tok in re_sep.split(line) {
            if tok.is_empty() {
                continue;
            }
            let v = js::str_num(tok);
            if !v.is_finite() {
                let short: String = tok.chars().take(20).collect();
                return Err(IesError::new("bad_numbers", format!("not a number: {short}")));
            }
            nums.push(v);
            if nums.len() > MAX_VALUES + 2 * MAX_ANGLES + 64 {
                return Err(IesError::new("too_big", "too many values"));
            }
        }
    }
    let mut k = 0usize;
    if tilt == "INCLUDE" {
        let _ = take(&nums, &mut k, 1)?; // lamp-to-luminaire geometry
        let n = take(&nums, &mut k, 1)?[0];
        if !(n.fract() == 0.0 && (0.0..=MAX_ANGLES as f64).contains(&n)) {
            return Err(IesError::new("bad_numbers", "tilt angle count"));
        }
        let _ = take(&nums, &mut k, n as usize)?;
        let _ = take(&nums, &mut k, n as usize)?;
    } else if tilt != "NONE" {
        return Err(IesError::new("unsupported", "TILT data in another file"));
    }
    let head = take(&nums, &mut k, 10)?;
    let (lamps, lumens, multiplier, nvf, nhf, ty, units, width, length, height) =
        (head[0], head[1], head[2], head[3], head[4], head[5], head[6], head[7], head[8], head[9]);
    let _ = take(&nums, &mut k, 3)?; // ballast factor, future use, input watts
    let cnt_ok = |x: f64| x.fract() == 0.0 && x >= 1.0 && x <= MAX_ANGLES as f64;
    if !(cnt_ok(nvf) && cnt_ok(nhf) && nvf * nhf <= MAX_VALUES as f64) {
        return Err(IesError::new("bad_numbers", "angle counts"));
    }
    if ty != 1.0 {
        return Err(IesError::new("unsupported", format!("photometric type {} (only type C)", js::num_str(ty))));
    }
    let (nv, nh) = (nvf as usize, nhf as usize);
    let vertical = take(&nums, &mut k, nv)?;
    let horizontal = take(&nums, &mut k, nh)?;
    let raw = take(&nums, &mut k, nv * nh)?;
    let mult = if multiplier > 0.0 { multiplier } else { 1.0 };
    let candela: Vec<f64> = raw.iter().map(|c| jmax(0.0, c * mult)).collect();
    for a in 1..nv {
        if !(vertical[a] > vertical[a - 1]) {
            return Err(IesError::new("bad_numbers", "vertical angles not increasing"));
        }
    }
    for a in 1..nh {
        if !(horizontal[a] > horizontal[a - 1]) {
            return Err(IesError::new("bad_numbers", "horizontal angles not increasing"));
        }
    }
    if vertical[0] < 0.0 || vertical[nv - 1] > 180.0 || horizontal[0] < 0.0 || horizontal[nh - 1] > 360.0 {
        return Err(IesError::new("bad_numbers", "angles out of range"));
    }
    let mut ies = Ies {
        format,
        keywords,
        lamps,
        lumens,
        multiplier,
        ty,
        units,
        size: [width, length, height],
        vertical,
        horizontal,
        candela,
        flux: 0.0,
    };
    ies.flux = flux_of(&ies);
    if !(ies.flux > 0.0) {
        return Err(IesError::new("bad_numbers", "no light in the file"));
    }
    Ok(ies)
}

fn seg(a: &[f64], x: f64) -> (usize, usize, f64) {
    let len = a.len();
    let mut i = 0usize;
    while i + 2 < len && x > a[i + 1] {
        i += 1;
    }
    let t = if len > 1 {
        let denom = a[i + 1] - a[i];
        jmin(1.0, jmax(0.0, (x - a[i]) / or1(denom)))
    } else {
        0.0
    };
    (i, (i + 1).min(len - 1), t)
}

/// Candela at (θ, φ) degrees (θ from nadir), honouring the horizontal symmetry and the vertical range (0 outside).
pub fn candela_at(ies: &Ies, theta_deg: f64, phi_deg: f64) -> f64 {
    let (v, h, c) = (&ies.vertical, &ies.horizontal, &ies.candela);
    let (nv, nh) = (v.len(), h.len());
    if theta_deg < v[0] || theta_deg > v[nv - 1] {
        return 0.0;
    }
    let mut phi = ((phi_deg % 360.0) + 360.0) % 360.0;
    let last = h[nh - 1];
    if nh == 1 || last == 0.0 {
        phi = 0.0; // rotationally symmetric
    } else if last == 90.0 {
        phi %= 180.0;
        if phi > 90.0 {
            phi = 180.0 - phi;
        }
    } else if last == 180.0 {
        if phi > 180.0 {
            phi = 360.0 - phi;
        }
    }
    let (v0, v1, tv) = seg(v, theta_deg);
    let (mut h0, mut h1, mut th) = (0usize, 0usize, 0.0f64);
    if nh > 1 {
        if phi > last {
            h0 = nh - 1;
            h1 = 0;
            th = (phi - last) / or1(360.0 - last + h[0]);
        } else {
            let (a, b, t) = seg(h, phi);
            h0 = a;
            h1 = b;
            th = t;
        }
    }
    let at = |hh: usize, vv: usize| c[hh * nv + vv];
    let a = at(h0, v0) * (1.0 - tv) + at(h0, v1) * tv;
    let b = at(h1, v0) * (1.0 - tv) + at(h1, v1) * tv;
    a * (1.0 - th) + b * th
}

/// ∫ I dω over the sphere, midpoint rule on a fine grid.
fn flux_of(ies: &Ies) -> f64 {
    let (nt, np) = (360usize, 180usize);
    let mut f = 0.0f64;
    for a in 0..nt {
        let t = (a as f64 + 0.5) * (180.0 / nt as f64);
        let dw = ((t * PI) / 180.0).jsin() * (PI / nt as f64) * ((2.0 * PI) / np as f64);
        for b in 0..np {
            f += candela_at(ies, t, (b as f64 + 0.5) * (360.0 / np as f64)) * dw;
        }
    }
    f
}

/// A directional multiplier grid (n_theta × n_phi, defaults 64 × 32) whose average over the sphere is 1: candela · 4π / flux.
pub fn profile_grid(ies: &Ies, n_theta: usize, n_phi: usize) -> Vec<f32> {
    let mut g = vec![0.0f32; n_theta * n_phi];
    let k = (4.0 * PI) / ies.flux;
    for a in 0..n_theta {
        for b in 0..n_phi {
            let theta = ((a as f64 + 0.5) * 180.0) / n_theta as f64;
            let phi = ((b as f64 + 0.5) * 360.0) / n_phi as f64;
            g[a * n_phi + b] = (candela_at(ies, theta, phi) * k) as f32;
        }
    }
    g
}

/// A multiplier from the grid (bilinear; φ wraps).
pub fn grid_lookup(grid: &[f32], n_theta: usize, n_phi: usize, cos_t: f64, phi: f64) -> f64 {
    let t = (jmin(1.0, jmax(-1.0, cos_t)).jacos() / PI) * n_theta as f64 - 0.5;
    let mut p = (((phi / (2.0 * PI)) % 1.0 + 1.0) % 1.0) * n_phi as f64 - 0.5;
    let tf = t.floor();
    let t0 = jmin((n_theta - 1) as f64, jmax(0.0, tf)) as usize;
    let t1 = (t0 + 1).min(n_theta - 1);
    let ft = jmin(1.0, jmax(0.0, t - t0 as f64));
    if p < 0.0 {
        p += n_phi as f64;
    }
    let pf = p.floor();
    let p0 = (pf as i64).rem_euclid(n_phi as i64) as usize;
    let p1 = (p0 + 1) % n_phi;
    let fp = p - pf;
    let g = |tt: usize, pp: usize| grid[tt * n_phi + pp] as f64;
    let a = g(t0, p0) * (1.0 - fp) + g(t0, p1) * fp;
    let b = g(t1, p0) * (1.0 - fp) + g(t1, p1) * fp;
    a * (1.0 - ft) + b * ft
}
