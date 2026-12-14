//! mep/sizing.js — duct friction and equal-friction sizing (0.5 MQ.1; the JavaScript 0.14.0 `app/mep/sizing.js`).
//! DOM-free; everything inside is SI (m, m³/s, Pa), with the public constants of the ASHRAE Fundamentals duct design
//! chapter: Darcy–Weisbach, Colebrook (iterated from Swamee–Jain), Altshul–Tsal cross-check, Huebscher's circular
//! equivalent of a rectangle, Heyt & Diaz's of a flat oval, and equal-friction sizing rounded up to a stocked size.

#![allow(clippy::arithmetic_side_effects)]

use crate::js::max;

pub const RHO: f64 = 1.204;
pub const NU: f64 = 1.51e-5;
pub const CFM: f64 = 0.028316846592 / 60.0;
pub const LPS: f64 = 0.001;
pub const IN_WG: f64 = 249.08891;
pub const PER_100FT: f64 = IN_WG / 30.48;
pub const FPM: f64 = 0.00508;
pub const IN: f64 = 0.0254;
pub const MM: f64 = 0.001;

pub const ROUND_IN: [f64; 33] = [
    3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 30.0, 32.0, 34.0, 36.0, 38.0, 40.0,
    42.0, 44.0, 46.0, 48.0, 50.0, 52.0, 54.0, 56.0, 58.0, 60.0,
];
pub const ROUND_MM: [f64; 22] = [
    63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 355.0, 400.0, 450.0, 500.0, 560.0, 630.0, 710.0, 800.0, 900.0, 1000.0, 1120.0,
    1250.0, 1400.0, 1600.0,
];

/// Roughness (m) by material keyword (`galv` is the default).
pub fn roughness(mat: &str) -> f64 {
    match mat {
        "smooth" => 0.03e-3,
        "board" => 0.9e-3,
        "flex" => 3.0e-3,
        _ => 0.09e-3,
    }
}

/// Reynolds number of standard air at velocity V (m/s) in diameter D (m).
pub fn reynolds(v: f64, d: f64) -> f64 {
    (v * d) / NU
}

/// Colebrook friction factor (iterated from the Swamee–Jain estimate; laminar 64/Re below Re 2300).
pub fn colebrook(re: f64, rel: f64) -> f64 {
    if !(re > 0.0) {
        return f64::NAN;
    }
    if re < 2300.0 {
        return 64.0 / re;
    }
    let mut f = 0.25 / (rel / 3.7 + 5.74 / re.powf(0.9)).log10().powi(2);
    for _ in 0..60 {
        let x = -2.0 * (rel / 3.7 + 2.51 / (re * f.sqrt())).log10();
        let g = 1.0 / (x * x);
        if (g - f).abs() < 1e-14 {
            f = g;
            break;
        }
        f = g;
    }
    f
}

/// Altshul–Tsal (ASHRAE's explicit form) — a cross-check, not used for sizing.
pub fn altshul_tsal(re: f64, rel: f64) -> f64 {
    let f1 = 0.11 * (rel + 68.0 / re).powf(0.25);
    if f1 >= 0.018 { f1 } else { 0.85 * f1 + 0.0028 }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundLoss {
    pub rate: f64,
    pub v: f64,
    pub re: f64,
    pub f: f64,
}

/// Friction loss of a round duct: Pa/m for airflow Q (m³/s) in diameter D (m), roughness eps (m). Also V, Re, f.
pub fn round_loss(q: f64, d: f64, eps: f64) -> RoundLoss {
    let a = (std::f64::consts::PI * d * d) / 4.0;
    let v = q / a;
    let re = reynolds(v, d);
    let f = colebrook(re, eps / d);
    RoundLoss { rate: (f / d) * (RHO * v * v) / 2.0, v, re, f }
}

/// The round diameter (m) giving friction rate `rate` (Pa/m) at Q (m³/s): bisection on log D, 10 mm … 5 m.
pub fn diameter_for(q: f64, rate: f64, eps: f64) -> f64 {
    if !(q > 0.0) || !(rate > 0.0) {
        return f64::NAN;
    }
    let mut lo = 0.01f64.ln();
    let mut hi = 5f64.ln();
    if round_loss(q, 5.0, eps).rate > rate {
        return f64::NAN;
    }
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        if round_loss(q, mid.exp(), eps).rate > rate {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi.exp()
}

/// Huebscher's circular equivalent of a rectangle a × b (any one length unit).
pub fn de_rect(a: f64, b: f64) -> f64 {
    (1.3 * (a * b).powf(0.625)) / (a + b).powf(0.25)
}

pub fn oval_area(a: f64, b: f64) -> f64 {
    (std::f64::consts::PI * b * b) / 4.0 + b * (a - b)
}

pub fn oval_perimeter(a: f64, b: f64) -> f64 {
    std::f64::consts::PI * b + 2.0 * (a - b)
}

pub fn de_oval(a: f64, b: f64) -> f64 {
    if a - b <= 1e-12 { b } else { (1.55 * oval_area(a, b).powf(0.625)) / oval_perimeter(a, b).powf(0.25) }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub area: f64,
    pub perimeter: f64,
    pub de: f64,
}

/// Cross-section area and perimeter of a size: rect w×h, round d (= w), oval w×h.
pub fn section(shape: &str, w: f64, h: f64) -> Section {
    if shape == "round" {
        Section { area: (std::f64::consts::PI * w * w) / 4.0, perimeter: std::f64::consts::PI * w, de: w }
    } else if shape == "oval" {
        Section { area: oval_area(w, h), perimeter: oval_perimeter(w, h), de: de_oval(w, h) }
    } else {
        Section { area: w * h, perimeter: 2.0 * (w + h), de: de_rect(w, h) }
    }
}

/// A sizing request (defaults as `sizeSection`).
#[derive(Debug, Clone, PartialEq)]
pub struct SizeRequest {
    /// airflow in cfm ('in') or L/s ('mm')
    pub q: f64,
    /// friction rate in in. w.g./100 ft ('in') or Pa/m ('mm')
    pub rate: f64,
    pub shape: String,
    /// fixed side (height or the oval's minor axis) in the typed unit
    pub h: Option<f64>,
    /// "in" or "mm"
    pub unit: String,
    pub mat: String,
    pub max_aspect: f64,
}

impl Default for SizeRequest {
    fn default() -> Self {
        SizeRequest { q: 0.0, rate: 0.0, shape: "round".into(), h: None, unit: "in".into(), mat: "galv".into(), max_aspect: 4.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SizeResult {
    pub shape: String,
    pub w: f64,
    pub h: f64,
    /// exact round diameter in the typed unit
    pub d: f64,
    pub de: f64,
    /// velocity in fpm or m/s
    pub v: f64,
    /// actual friction rate in the typed units
    pub rate: f64,
    pub aspect: f64,
    pub note: Option<&'static str>,
}

/// Size a section by equal friction; None when it cannot be sized.
pub fn size_section(req: &SizeRequest) -> Option<SizeResult> {
    let mm = req.unit == "mm";
    let q = req.q * if mm { LPS } else { CFM };
    let rate = req.rate * if mm { 1.0 } else { PER_100FT };
    let unit = if mm { MM } else { IN };
    let eps = roughness(&req.mat);
    let d = diameter_for(q, rate, eps);
    if !d.is_finite() {
        return None;
    }
    let d_req = d / unit;
    let (w, hh, de) = if req.shape == "round" {
        let list: &[f64] = if mm { &ROUND_MM } else { &ROUND_IN };
        let w = list.iter().copied().find(|x| *x >= d_req - 1e-9)?;
        (w, w, w)
    } else {
        let (step, min) = if mm { (50.0, 100.0) } else { (2.0, 4.0) };
        let hh = req.h?;
        if !(hh > 0.0) {
            return None;
        }
        let de_of = |a: f64| if req.shape == "oval" { de_oval(a, hh) } else { de_rect(a, hh) };
        let mut w = if req.shape == "oval" { max(hh, min) } else { min };
        while de_of(w) < d_req - 1e-9 {
            w += step;
            if w > 400.0 * step {
                return None;
            }
        }
        (w, hh, de_of(w))
    };
    let s = section(&req.shape, w, hh);
    let v = q / (s.area * unit * unit);
    let actual = round_loss(q, de * unit, eps).rate / if mm { 1.0 } else { PER_100FT };
    let aspect = if req.shape == "round" { 1.0 } else { max(w, hh) / w.min(hh) };
    Some(SizeResult {
        shape: req.shape.clone(),
        w,
        h: hh,
        d: d_req,
        de,
        v: if mm { v } else { v / FPM },
        rate: actual,
        aspect,
        note: if aspect > req.max_aspect { Some("aspect") } else { None },
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionLoss {
    pub rate: f64,
    pub v: f64,
    pub re: f64,
    pub f: f64,
    pub de: f64,
}

/// Friction rate and velocity of a section as drawn (typed units).
pub fn section_loss(q: f64, shape: &str, w: f64, h: f64, unit: &str, mat: &str) -> SectionLoss {
    let mm = unit == "mm";
    let q = q * if mm { LPS } else { CFM };
    let unit_m = if mm { MM } else { IN };
    let s = section(shape, w, h);
    let r = round_loss(q, s.de * unit_m, roughness(mat));
    let v = q / (s.area * unit_m * unit_m);
    SectionLoss { rate: r.rate / if mm { 1.0 } else { PER_100FT }, v: if mm { v } else { v / FPM }, re: r.re, f: r.f, de: s.de }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, eps: f64) {
        assert!((a - b).abs() <= eps, "{a} != {b}");
    }

    #[test]
    fn friction_and_sections_as_the_js() {
        near(colebrook(25_000.0, 0.0003), 0.025244591255844728, 1e-12);
        near(colebrook(1000.0, 0.001), 0.064, 1e-12);
        assert!(colebrook(0.0, 0.0).is_nan());
        near(altshul_tsal(25_000.0, 0.0003), 0.02578662002937279, 1e-12);
        near(altshul_tsal(1000.0, 0.01), 0.0581321433510935, 1e-12);
        let r = round_loss(0.45, 0.4, roughness("galv"));
        near(r.rate, 0.3723297766410226, 1e-12);
        near(r.v, 3.580986219567645, 1e-12);
        near(r.re, 94860.56210775221, 1e-9);
        near(r.f, 0.019292387231068676, 1e-12);
        near(diameter_for(0.45, 1.0, roughness("galv")), 0.32699913828196914, 1e-12);
        near(diameter_for(0.45, 1e9, roughness("galv")), 0.010000000000000012, 1e-12);
        near(de_rect(0.4, 0.25), 0.3433325769007561, 1e-12);
        near(oval_area(0.4, 0.25), 0.08658738521234052, 1e-12);
        near(oval_perimeter(0.4, 0.25), 1.0853981633974483, 1e-12);
        near(de_oval(0.4, 0.25), 0.32911188664945273, 1e-12);
        near(de_oval(0.25, 0.25), 0.25, 1e-12);
        let s = section("round", 0.3, 0.3);
        near(s.area, 0.07068583470577035, 1e-12);
        near(s.perimeter, 0.9424777960769379, 1e-12);
        assert_eq!(s.de, 0.3);
    }

    #[test]
    fn equal_friction_sizing_as_the_js() {
        let req = |q, rate, shape: &str, h: Option<f64>, unit: &str| SizeRequest {
            q,
            rate,
            shape: shape.into(),
            h,
            unit: unit.into(),
            ..SizeRequest::default()
        };
        let a = size_section(&req(800.0, 0.1, "round", None, "in")).unwrap();
        assert_eq!((a.w, a.h), (14.0, 14.0));
        near(a.d, 12.557666914835714, 1e-9);
        near(a.v, 748.3530385382181, 1e-6);
        near(a.rate, 0.05869936667180054, 1e-12);
        near(a.aspect, 1.0, 1e-12);
        assert_eq!(a.note, None);
        let b = size_section(&req(300.0, 1.0, "round", None, "mm")).unwrap();
        assert_eq!(b.w, 315.0);
        near(b.d, 280.80786928522974, 1e-9);
        near(b.v, 3.8495526673776648, 1e-9);
        let c = size_section(&req(800.0, 0.1, "rect", Some(10.0), "in")).unwrap();
        assert_eq!((c.w, c.h), (14.0, 10.0));
        near(c.de, 12.88903978310286, 1e-9);
        near(c.v, 822.8571428571428, 1e-9);
        near(c.rate, 0.08800207454727324, 1e-12);
        near(c.aspect, 1.4, 1e-12);
        let d = size_section(&req(300.0, 1.0, "oval", Some(200.0), "mm")).unwrap();
        assert_eq!((d.w, d.h), (400.0, 200.0));
        near(d.de, 295.74792383763526, 1e-9);
        near(d.v, 4.20074365133668, 1e-9);
        near(d.rate, 0.7754066135819301, 1e-12);
        near(d.aspect, 2.0, 1e-12);
        assert!(size_section(&req(0.0, 1.0, "round", None, "in")).is_none());
        let l = section_loss(800.0, "rect", 14.0, 10.0, "in", "galv");
        near(l.rate, 0.08800207454727324, 1e-12);
        near(l.v, 822.8571428571428, 1e-9);
        near(l.re, 97243.93293840418, 1e-6);
        near(l.f, 0.019441052185064967, 1e-12);
        near(l.de, 12.88903978310286, 1e-9);
        let l2 = section_loss(300.0, "round", 250.0, 250.0, "mm", "galv");
        near(l2.rate, 1.77198817249087, 1e-12);
        near(l2.v, 6.111549814728781, 1e-9);
        near(l2.re, 101184.59958160234, 1e-6);
    }
}
