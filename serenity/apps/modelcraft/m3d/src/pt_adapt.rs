//! render/pt-adapt.js — adaptive sampling for the path tracers (0.7 RN.7; RENDER-SPEC § 3.2). Samples are drawn in passes of
//! PASS; after each pass every pixel still active is judged on how much its pass means disagree: the standard error of the
//! mean of its pass means against the picture's own value. A converged pixel is never sampled again. No DOM, no imports.
//! Ported from `modelcraft-v0.14.0/app/render/pt-adapt.js`: ADAPT {PASS, FLOOR}, min_passes, Adaptive (makeAdaptive:
//! active, count, update), run_adaptive (the reference tracer's passes until converged or spp samples).
//!
//! Per pixel, from the pass means m_j = (Y_now − Y_before)/ΔN (Y = the luminance of Σ rgb, AP1 weights): S1 = Σ m_j,
//! S2 = Σ m_j², J = n/PASS passes. From J ≥ minPasses: μ = S1/J, v = max(0, (S2 − S1²/J)/(J − 1)), se = √(v/J); converged
//! when se ≤ noise · (μ + FLOOR).

pub const PASS: i64 = 4;
pub const FLOOR: f64 = 0.02;

fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// The first pass count a pixel may stop at: `min` samples (0 or NaN → 16), at least four passes.
pub fn min_passes(min: f64) -> i64 {
    let m = if min == 0.0 || min.is_nan() { 16.0 } else { min };
    jmax(4.0, (m / PASS as f64).ceil()) as i64
}

/// The adaptive state: which pixels are still sampled, the running pass-mean sums behind each judgement.
#[derive(Debug, Clone, PartialEq)]
pub struct Adaptive {
    pub w: usize,
    pub h: usize,
    pub noise: f64,
    pub min: f64,
    pub active: Vec<u8>,
    pub count: usize,
    j0: i64,
    s: Vec<f64>,
}
impl Adaptive {
    /// `makeAdaptive(w, h, {noise = 0.02, min = 16})`.
    pub fn new(w: usize, h: usize, noise: Option<f64>, min: Option<f64>) -> Adaptive {
        let noise = noise.unwrap_or(0.02);
        let min = min.unwrap_or(16.0);
        let n = w * h;
        Adaptive { w, h, noise, min, active: vec![1u8; n], count: n, j0: min_passes(min), s: vec![0.0; n * 4] }
    }
    /// Judge every active pixel on the accumulation buffer (Σ r, g, b and the sample count per pixel); → count.
    pub fn update(&mut self, accum: &[f64]) -> usize {
        let n = self.w * self.h;
        for i in 0..n {
            if self.active[i] == 0 {
                continue;
            }
            let o = i * 4;
            let nn = accum[o + 3];
            let y = 0.2722 * accum[o] + 0.6741 * accum[o + 1] + 0.0537 * accum[o + 2];
            let dn = nn - self.s[o + 3];
            if !(dn > 0.0) {
                continue;
            }
            let m = (y - self.s[o + 2]) / dn;
            self.s[o] += m;
            self.s[o + 1] += m * m;
            self.s[o + 2] = y;
            self.s[o + 3] = nn;
            let j = crate::js::round(nn / PASS as f64) as i64;
            if j >= self.j0 {
                let jf = j as f64;
                let mu = self.s[o] / jf;
                let v = jmax(0.0, (self.s[o + 1] - (self.s[o] * self.s[o]) / jf) / (jf - 1.0));
                let se = (v / jf).sqrt();
                if se <= self.noise * (mu + FLOOR) {
                    self.active[i] = 0;
                    self.count -= 1;
                }
            }
        }
        self.count
    }
}

/// The reference tracer's passes: PASS samples of every active pixel, then the judgement; stops when none is left.
/// `render(spp, s0, accum, active)` is the tracer's render call (drawing `spp` samples from `s0` into the accumulation).
pub fn run_adaptive<F: FnMut(i64, i64, &mut [f64], &[u8])>(
    render: &mut F,
    adaptive: &mut Adaptive,
    spp: i64,
    s0: i64,
    accum: Option<Vec<f64>>,
) -> Vec<f64> {
    let mut acc = accum.unwrap_or_else(|| vec![0.0; adaptive.w * adaptive.h * 4]);
    let mut s = s0;
    while s < spp && adaptive.count > 0 {
        render(PASS.min(spp - s), s, &mut acc, &adaptive.active);
        adaptive.update(&acc);
        s += PASS;
    }
    acc
}
