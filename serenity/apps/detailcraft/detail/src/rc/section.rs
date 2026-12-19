//! frame/rc-section.js — a rectangular reinforced concrete section by strain compatibility (0.8 SU.1056 step 3):
//! code-neutral. DOM-free, imports nothing. The code module (`aci318`) supplies the stress-block numbers and φ.
//!
//! Assumptions: plane sections stay plane; concrete takes no tension; an equivalent rectangular stress block alpha1·f'c
//! over a depth beta1·c from the compression face; ultimate concrete strain epsCu; steel elastic–perfectly plastic
//! (Es, ±fy); bars inside the stress block take the concrete they displace off (−alpha1·f'c); bars as points.
//! Units mm, N, MPa, N·mm. The section's own axes: y across the width b, z along the depth h, origin at the centre.

use crate::js::{max, min, round};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarPt {
    pub y: f64,
    pub z: f64,
    pub a: f64,
}
/// A row of beam bars: n bars of area A at `cover` from the face (to bar centres).
#[derive(Clone, Copy, Debug)]
pub struct BarRow {
    pub n: f64,
    pub a: f64,
    pub cover: f64,
}
/// `rectBars({ b, h, top, bottom, side })`.
pub fn rect_bars(b: f64, h: f64, top: Option<BarRow>, bottom: Option<BarRow>, side: Option<BarRow>) -> Vec<BarPt> {
    let mut bars = Vec::new();
    let row = |r: BarRow, z: f64, bars: &mut Vec<BarPt>| {
        if !(r.n >= 1.0) || !(r.a > 0.0) {
            return;
        }
        let c = r.cover;
        let count = usize::try_from(cc_civil::js::i64_of(r.n).unwrap_or(0)).unwrap_or(0);
        for i in 0..count {
            let y = if r.n == 1.0 { 0.0 } else { -b / 2.0 + c + (b - 2.0 * c) * (i as f64) / (r.n - 1.0) };
            bars.push(BarPt { y, z, a: r.a });
        }
    };
    if let Some(t) = top {
        row(t, h / 2.0 - t.cover, &mut bars);
    }
    if let Some(bt) = bottom {
        row(bt, -h / 2.0 + bt.cover, &mut bars);
    }
    if let Some(s) = side
        && s.n >= 1.0
        && s.a > 0.0
    {
        let z0 = match bottom {
            Some(bt) => -h / 2.0 + bt.cover,
            None => -h / 2.0 + s.cover,
        };
        let z1 = match top {
            Some(t) => h / 2.0 - t.cover,
            None => h / 2.0 - s.cover,
        };
        let count = usize::try_from(cc_civil::js::i64_of(s.n).unwrap_or(0)).unwrap_or(0);
        for i in 1..=count {
            let z = z0 + (z1 - z0) * (i as f64) / (s.n + 1.0);
            bars.push(BarPt { y: -b / 2.0 + s.cover, z, a: s.a });
            bars.push(BarPt { y: b / 2.0 - s.cover, z, a: s.a });
        }
    }
    bars
}
/// `perimeterBars({ b, h, cover, ny, nz, A })`: a column cage (corners counted once), cover to bar centres.
pub fn perimeter_bars(b: f64, h: f64, cover: f64, ny: f64, nz: f64, a: f64) -> Vec<BarPt> {
    let mut bars = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let put = |y: f64, z: f64, bars: &mut Vec<BarPt>, seen: &mut Vec<String>| {
        let k = format!("{},{}", round(y * 1e6), round(z * 1e6));
        if !seen.contains(&k) {
            seen.push(k);
            bars.push(BarPt { y, z, a });
        }
    };
    let yc = b / 2.0 - cover;
    let zc = h / 2.0 - cover;
    let nyi = usize::try_from(cc_civil::js::i64_of(ny).unwrap_or(0)).unwrap_or(0);
    for i in 0..nyi {
        let y = if ny == 1.0 { 0.0 } else { -yc + 2.0 * yc * (i as f64) / (ny - 1.0) };
        put(y, zc, &mut bars, &mut seen);
        put(y, -zc, &mut bars, &mut seen);
    }
    let nzi = usize::try_from(cc_civil::js::i64_of(nz).unwrap_or(0)).unwrap_or(0);
    for i in 0..nzi {
        let z = if nz == 1.0 { 0.0 } else { -zc + 2.0 * zc * (i as f64) / (nz - 1.0) };
        put(yc, z, &mut bars, &mut seen);
        put(-yc, z, &mut bars, &mut seen);
    }
    bars
}
/// One steel layer at depth d from the compression face.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub d: f64,
    pub as_: f64,
}
/// The layered section for a bending direction.
#[derive(Clone, Debug)]
pub struct Layers {
    pub depth: f64,
    pub width: f64,
    pub layers: Vec<Layer>,
}
/// `layersFor(sec, axis, sign)`.
pub fn layers_for(bars: &[BarPt], b: f64, h: f64, axis: &str, sign: f64) -> Layers {
    let depth = if axis == "y" { h } else { b };
    let width = if axis == "y" { b } else { h };
    let mut map: Vec<(f64, f64)> = Vec::new();
    for bar in bars {
        let s = if axis == "y" { bar.z } else { bar.y };
        let d = round((depth / 2.0 - sign * s) * 1e6) / 1e6;
        if let Some(e) = map.iter_mut().find(|(k, _)| *k == d) {
            e.1 += bar.a;
        } else {
            map.push((d, bar.a));
        }
    }
    let mut layers: Vec<Layer> = map.into_iter().map(|(d, as_)| Layer { d, as_ }).collect();
    layers.sort_by(|a, b| a.d.total_cmp(&b.d));
    Layers { depth, width, layers }
}
/// Material numbers for the strain-compatibility solver.
#[derive(Clone, Copy, Debug)]
pub struct Mat {
    pub fc: f64,
    pub fy: f64,
    pub es: f64,
    pub alpha1: f64,
    pub beta1: f64,
    pub eps_cu: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct SteelLine {
    pub d: f64,
    pub as_: f64,
    pub eps: f64,
    pub fs: f64,
    pub f: f64,
}
#[derive(Clone, Debug)]
pub struct ForceResult {
    pub p: f64,
    pub m: f64,
    pub a: f64,
    pub c: f64,
    pub cc: f64,
    pub steel: Vec<SteelLine>,
    pub eps_t: f64,
    pub dt: f64,
}
/// `forcesAt(L, c, { fc, fy, Es, alpha1, beta1, epsCu })`.
pub fn forces_at(l: &Layers, c: f64, m: &Mat) -> ForceResult {
    let a = min(m.beta1 * c, l.depth);
    let cc = m.alpha1 * m.fc * l.width * a;
    let mut p = cc;
    let mut mom = cc * (l.depth / 2.0 - a / 2.0);
    let mut steel = Vec::new();
    let mut dt = 0.0;
    let mut eps_t = f64::NEG_INFINITY;
    for ly in &l.layers {
        let eps = m.eps_cu * (c - ly.d) / c;
        let fs = max(-m.fy, min(m.fy, m.es * eps));
        let f = ly.as_ * (fs - if ly.d < a { m.alpha1 * m.fc } else { 0.0 });
        p += f;
        mom += f * (l.depth / 2.0 - ly.d);
        steel.push(SteelLine { d: ly.d, as_: ly.as_, eps, fs, f });
        if ly.d >= dt {
            dt = ly.d;
            eps_t = -eps;
        }
    }
    ForceResult { p, m: mom, a, c, cc, steel, eps_t, dt }
}
/// `neutralAxisForP(L, Ptarget, mat)`: c where forcesAt(…).P = P (bisection), or None outside the bracket.
pub fn neutral_axis_for_p(l: &Layers, p_target: f64, m: &Mat) -> Option<f64> {
    let mut lo = 1e-6 * l.depth;
    let mut hi = 1e3 * l.depth;
    if forces_at(l, hi, m).p < p_target || forces_at(l, lo, m).p > p_target {
        return None;
    }
    for k in 0..200 {
        let geom = libm::sqrt(lo * hi);
        let mid = if geom > 0.0 && k < 60 { geom } else { (lo + hi) / 2.0 };
        if forces_at(l, mid, m).p > p_target {
            hi = mid;
        } else {
            lo = mid;
        }
        if hi - lo <= 1e-12 * hi {
            break;
        }
    }
    Some((lo + hi) / 2.0)
}
