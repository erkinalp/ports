//! acoustics-ir.js — a computed room impulse response, and listening through it (0.8 EG.49, session bim-sim_PART_2;
//! moved to `lib/acoustics` by xe-sound_PART_3, XE.3; the JavaScript 0.14.0 `app/acoustics-ir.js`). No DOM, no Web
//! Audio.
//!
//! The impulse response is the statistical kind: the direct sound, the six first reflections of a box of the room's
//! size, and a diffuse tail of noise whose level falls at the room's own reverberation time in each octave band
//! (`acoustics.js`), starting after the room's mean free path, at the level a diffuse field has at the listener's
//! distance (direct and reverberant energy are equal at the critical distance r = √(R / 16π), R = Sᾱ/(1 − ᾱ)). It
//! sounds like the room's size and finishes, not like any exact measured room.
//!
//!   synth_ir(res, { sr, distance, seed, box, source?, listener? }) → { ir, sr, rt, distance, source, listener,
//!                                                                       criticalDistance }
//!   measure_rt(ir, sr, band, { from, to }) → seconds | None   Schroeder backward integration, a line fit −5..−35 dB
//!   dry_sample(kind, sr) → samples   'clap' · 'speech' (vowel-like syllables) · 'music' (a plucked arpeggio)
//!   convolve(x, h) → samples · listen(dry, ir, tail) → samples (level matched to the dry sound)
//!   wav_bytes(samples, sr) → 16-bit mono PCM WAV bytes

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use crate::ctx_acoustics::{BANDS, Reverb};
use crate::js::{hypot3, max, min, round};

const SOUND: f64 = 343.0;

struct Mulberry {
    a: u32,
}

impl Mulberry {
    fn new(seed: f64) -> Self {
        let u = to_u32(seed);
        Mulberry { a: if u == 0 { 1 } else { u } }
    }
    fn next(&mut self) -> f64 {
        self.a = self.a.wrapping_add(0x6D2B_79F5);
        let mut t = self.a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4294967296.0
    }
}

fn to_u32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let t = if x < 0.0 { x.ceil() } else { x.floor() };
    t.rem_euclid(4294967296.0) as u32
}

fn gauss(rnd: &mut Mulberry) -> f64 {
    let u = 1.0 - rnd.next();
    (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * rnd.next()).cos()
}

fn pow2(n: usize) -> usize {
    let mut p = 1usize;
    while p < n {
        p <<= 1;
    }
    p
}

/// In-place radix-2 FFT (`inverse` gives the unscaled inverse).
pub fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len().min(im.len());
    if n < 2 || !n.is_power_of_two() {
        return;
    }
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let ang = (2.0 * std::f64::consts::PI / len as f64) * if inverse { 1.0 } else { -1.0 };
        let (wr, wi) = (ang.cos(), ang.sin());
        let half = len >> 1;
        let mut i = 0usize;
        while i < n {
            let mut cr = 1.0;
            let mut ci = 0.0;
            for k in 0..half {
                let a = i + k;
                let b = a + half;
                if b >= n || a >= n {
                    break;
                }
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
            i += len;
        }
        len <<= 1;
    }
}

/// Weight of octave band `i` at frequency `f`: cos over one octave either side, so the squares of neighbours add to one.
fn band_weight(f: f64, i: usize) -> f64 {
    if f <= 0.0 {
        return 0.0;
    }
    let Some(&center) = BANDS.get(i) else { return 0.0 };
    let p = (f / center).log2();
    if i == 0 && p < 0.0 {
        return 1.0;
    }
    if i == BANDS.len() - 1 && p > 0.0 {
        return 1.0;
    }
    if p.abs() >= 1.0 {
        0.0
    } else {
        (std::f64::consts::PI / 2.0 * p.abs()).cos()
    }
}

/// A zero-phase band-pass by FFT. `pad` doubles the buffer so the filter's ringing before time zero is cut off, not
/// wrapped to the end of the response.
pub fn band_filter(x: &[f64], sr: f64, i: usize, pad: bool) -> Vec<f64> {
    let n = pow2(if pad { x.len() * 2 } else { x.len() });
    let mut re = vec![0.0f64; n];
    let mut im = vec![0.0f64; n];
    for (k, v) in x.iter().enumerate() {
        if k < n {
            re[k] = *v;
        }
    }
    fft(&mut re, &mut im, false);
    let half = n / 2;
    for k in 0..=half {
        let w = band_weight(k as f64 * sr / n as f64, i);
        re[k] *= w;
        im[k] *= w;
        if k > 0 && k < half {
            re[n - k] *= w;
            im[n - k] *= w;
        }
    }
    fft(&mut re, &mut im, true);
    (0..x.len()).map(|k| re[k] / n as f64).collect()
}

/// Room box dimensions for the first reflections: height, length and width in metres (missing: from the volume).
#[derive(Debug, Clone, Default)]
pub struct BoxDims {
    pub h: Option<f64>,
    pub lx: Option<f64>,
    pub ly: Option<f64>,
}

/// The synthesis settings: sample rate, source-listener distance, seed, optional box and source/listener positions.
#[derive(Debug, Clone)]
pub struct SynthOpts {
    pub sr: f64,
    pub distance: f64,
    pub seed: f64,
    pub box_dims: Option<BoxDims>,
    pub source: Option<[f64; 3]>,
    pub listener: Option<[f64; 3]>,
}

impl Default for SynthOpts {
    fn default() -> Self {
        SynthOpts {
            sr: 44100.0,
            distance: 3.0,
            seed: 1.0,
            box_dims: None,
            source: None,
            listener: None,
        }
    }
}

/// The computed impulse response and what made it.
#[derive(Debug, Clone, PartialEq)]
pub struct SynthIr {
    /// The impulse response samples (f32, as the JS Float32Array stores them).
    pub ir: Vec<f32>,
    pub sr: f64,
    /// The reverberation time of each octave band (s).
    pub rt: Vec<f64>,
    pub distance: f64,
    pub source: [f64; 3],
    pub listener: [f64; 3],
    pub critical_distance: f64,
}

/// `synthIR(res, opts)`: the direct sound, six first reflections of a box and the diffuse tail; the result needs a
/// successful `reverb` result.
pub fn synth_ir(res: &Reverb, o: &SynthOpts) -> Result<SynthIr, &'static str> {
    if !res.ok {
        return Err("synthIR needs a reverberation result");
    }
    let sr = o.sr;
    let rt: Vec<f64> = res.bands.iter().map(|b| b.t).collect();
    let max_t = rt.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let dur = min(8.0, max(0.5, max_t * 1.15 + 0.1));
    let n = pow2((sr * dur).ceil() as usize);
    let mut rnd = Mulberry::new(o.seed);
    let mut noise = vec![0.0f64; n];
    for i in 0..n {
        noise[i] = gauss(&mut rnd);
    }
    let mut tail = vec![0.0f64; n];
    for b in 0..BANDS.len() {
        let x = band_filter(&noise, sr, b, false);
        let t_b = rt.get(b).copied().unwrap_or(1.0);
        let k = 6.907755 / t_b;
        for i in 0..n {
            if let Some(v) = x.get(i) {
                tail[i] += v * (-k * (i as f64 / sr)).exp();
            }
        }
    }
    let onset = max(0.002, 2.0 * res.mean_free_path / SOUND);
    for i in 0..n {
        let u = min(1.0, (i as f64 / sr) / onset);
        tail[i] *= u * u;
    }
    let a2 = res.bands.get(2).map_or(0.0, |b| b.alpha);
    let a3 = res.bands.get(3).map_or(0.0, |b| b.alpha);
    let a_mid = min(0.95, max(0.02, (a2 + a3) / 2.0));
    let r_val = res.area * a_mid / (1.0 - a_mid);
    let mut ir = vec![0.0f64; n];
    if n > 0 {
        ir[0] = 1.0;
    }
    let v = res.volume;
    let h = o.box_dims.as_ref().and_then(|b| b.h).unwrap_or_else(|| min(4.0, v.cbrt()));
    let base = v / h;
    let lx = o
        .box_dims
        .as_ref()
        .and_then(|b| b.lx)
        .unwrap_or_else(|| (base * 1.4).sqrt());
    let ly = o.box_dims.as_ref().and_then(|b| b.ly).unwrap_or(base / lx);
    let in_box = |p: [f64; 3]| -> [f64; 3] {
        [
            min(lx - 0.05, max(0.05, p[0])),
            min(ly - 0.05, max(0.05, p[1])),
            min(h - 0.05, max(0.05, p[2])),
        ]
    };
    let src = o.source.map(in_box).unwrap_or([0.3 * lx, 0.45 * ly, min(1.5, h * 0.5)]);
    let mut lis = o.listener.map(in_box);
    if lis.is_none() {
        let mut l = [src[0] + o.distance, src[1], src[2]];
        if l[0] > lx - 0.1 {
            l = [max(0.1, src[0] - o.distance), src[1], src[2]];
        }
        lis = Some(l);
    }
    let lis = lis.unwrap_or(src);
    let g = (1.0 - a_mid).sqrt();
    let hd = hypot3(lis[0] - src[0], lis[1] - src[1], lis[2] - src[2]);
    let d0 = max(0.3, if hd != 0.0 { hd } else { o.distance });
    let mut want = 16.0 * std::f64::consts::PI * d0 * d0 / r_val;
    let mut er = 0.0;
    let images = [
        [-src[0], src[1], src[2]],
        [2.0 * lx - src[0], src[1], src[2]],
        [src[0], -src[1], src[2]],
        [src[0], 2.0 * ly - src[1], src[2]],
        [src[0], src[1], -src[2]],
        [src[0], src[1], 2.0 * h - src[2]],
    ];
    for im in images {
        let d = hypot3(lis[0] - im[0], lis[1] - im[1], lis[2] - im[2]);
        let idxf = round(((d - d0) / SOUND) * sr);
        if idxf > 0.0 && idxf < n as f64 {
            let idx = idxf as usize;
            let a = g * d0 / d;
            ir[idx] += a;
            er += a * a;
        }
    }
    want = max(want - er, want * 0.2);
    let e: f64 = tail.iter().map(|t| t * t).sum();
    let scale = if e > 0.0 { (want / e).sqrt() } else { 0.0 };
    for i in 0..n {
        ir[i] += tail[i] * scale;
    }
    let out: Vec<f32> = ir.iter().map(|v| *v as f32).collect();
    Ok(SynthIr {
        ir: out,
        sr,
        rt,
        distance: d0,
        source: src,
        listener: lis,
        critical_distance: (r_val / (16.0 * std::f64::consts::PI)).sqrt(),
    })
}

/// The reverberation time of a response in one octave band by Schroeder's backward integration (T30: a fit from −5
/// to −35 dB, scaled to 60 dB).
pub fn measure_rt(ir: &[f32], sr: f64, band: usize, from: f64, to: f64) -> Option<f64> {
    let xf: Vec<f64> = ir.iter().map(|v| f64::from(*v)).collect();
    let x = band_filter(&xf, sr, band, true);
    let n = x.len();
    let mut cum = vec![0.0f64; n];
    let mut s = 0.0;
    for i in (0..n).rev() {
        s += x[i] * x[i];
        cum[i] = s;
    }
    if !(cum.first().copied().unwrap_or(0.0) > 0.0) {
        return None;
    }
    let c0 = cum[0];
    let mut sx = 0.0;
    let mut sy = 0.0;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    let mut m = 0usize;
    for i in 0..n {
        let db = 10.0 * (cum[i] / c0 + 1e-30).log10();
        if db > from || db < to {
            continue;
        }
        let t = i as f64 / sr;
        sx += t;
        sy += db;
        sxx += t * t;
        sxy += t * db;
        m += 1;
    }
    if m < 20 {
        return None;
    }
    let mf = m as f64;
    let slope = (mf * sxy - sx * sy) / (mf * sxx - sx * sx);
    if slope < 0.0 { Some(60.0 / -slope) } else { None }
}

fn normal(x: &mut [f32], peak: f64) {
    let mut m = 0.0f64;
    for v in x.iter() {
        m = m.max(f64::from(*v).abs());
    }
    if m > 0.0 {
        for v in x.iter_mut() {
            *v = (f64::from(*v) * peak / m) as f32;
        }
    }
}

/// `drySample(kind, sr)`: a made-up dry sound — 'clap', 'music' (a plucked arpeggio) or 'speech' (vowel-like
/// syllables, the default).
pub fn dry_sample(kind: &str, sr: f64) -> Vec<f32> {
    let mut rnd = Mulberry::new(7.0);
    if kind == "clap" {
        let n = round(sr * 0.25) as usize;
        let mut x = vec![0.0f32; n];
        for i in 0..n {
            x[i] = (gauss(&mut rnd) * (-(i as f64 / sr) / 0.006).exp()) as f32;
        }
        normal(&mut x, 0.9);
        return x;
    }
    if kind == "music" {
        let notes = [261.63, 329.63, 392.0, 523.25, 392.0, 329.63, 261.63, 196.0];
        let step = 0.42;
        let n = round(sr * (step * notes.len() as f64 + 0.6)) as usize;
        let mut x = vec![0.0f32; n];
        for (k, f) in notes.iter().enumerate() {
            let t0 = round(k as f64 * step * sr) as usize;
            let mut i = 0usize;
            while t0 + i < n && (i as f64) < sr * 0.9 {
                let t = i as f64 / sr;
                let env = (-t / 0.28).exp() * min(1.0, t / 0.004);
                let s = 2.0 * std::f64::consts::PI * f * t;
                let val = 0.28
                    * env
                    * (s.sin() + 0.5 * (2.0 * s).sin() + 0.25 * (3.0 * s).sin());
                x[t0 + i] = (f64::from(x[t0 + i]) + val) as f32;
                i += 1;
            }
        }
        normal(&mut x, 0.8);
        return x;
    }
    // 'speech': vowel-like syllables (a voice's pulse train through three resonances), each begun by a short burst
    let vowels: [[f64; 3]; 6] = [
        [800.0, 1200.0, 2500.0],
        [300.0, 2300.0, 3000.0],
        [500.0, 1800.0, 2500.0],
        [300.0, 870.0, 2250.0],
        [500.0, 1000.0, 2500.0],
        [800.0, 1200.0, 2500.0],
    ];
    let syl = 0.26;
    let n = round(sr * (syl * vowels.len() as f64 * 1.35 + 0.3)) as usize;
    let mut x = vec![0.0f32; n];
    for (k, form) in vowels.iter().enumerate() {
        let t0 = round(k as f64 * syl * 1.35 * sr) as usize;
        let len = round(syl * sr) as usize;
        let mut y = vec![0.0f32; len];
        let mut phase = 0.0f64;
        let f0 = 118.0 + 14.0 * (k as f64 * 1.7).sin();
        let mut src = vec![0.0f32; len];
        for i in 0..len {
            phase += (f0 * (1.0 + 0.04 * ((i as f64 / sr) * 5.0).sin())) / sr;
            if phase >= 1.0 {
                phase -= 1.0;
                src[i] = 1.0;
            }
            if (i as f64) < sr * 0.018 {
                src[i] = (f64::from(src[i]) + 0.5 * gauss(&mut rnd)) as f32;
            }
        }
        for fc in form {
            let bw = 90.0 + fc * 0.06;
            let r = (-std::f64::consts::PI * bw / sr).exp();
            let a1 = 2.0 * r * (2.0 * std::f64::consts::PI * fc / sr).cos();
            let a2 = -r * r;
            let b0 = 1.0 - r;
            let mut y1 = 0.0f64;
            let mut y2 = 0.0f64;
            for i in 0..len {
                let v = b0 * f64::from(src[i]) + a1 * y1 + a2 * y2;
                y[i] = (f64::from(y[i]) + v) as f32;
                y2 = y1;
                y1 = v;
            }
        }
        for i in 0..len {
            let u = i as f64 / len as f64;
            let env = (std::f64::consts::PI * min(1.0, u * 1.2)).sin().powf(0.6);
            if t0 + i < n {
                x[t0 + i] = (f64::from(x[t0 + i]) + f64::from(y[i]) * env * 1.6) as f32;
            }
        }
    }
    normal(&mut x, 0.7);
    x
}

/// `convolve(x, h)`: FFT convolution of two sample arrays.
pub fn convolve(x: &[f32], h: &[f32]) -> Vec<f32> {
    if x.is_empty() || h.is_empty() {
        return Vec::new();
    }
    let n = pow2(x.len() + h.len() - 1);
    let mut ar = vec![0.0f64; n];
    let mut ai = vec![0.0f64; n];
    let mut br = vec![0.0f64; n];
    let mut bi = vec![0.0f64; n];
    for (i, v) in x.iter().enumerate() {
        ar[i] = f64::from(*v);
    }
    for (i, v) in h.iter().enumerate() {
        br[i] = f64::from(*v);
    }
    fft(&mut ar, &mut ai, false);
    fft(&mut br, &mut bi, false);
    for i in 0..n {
        let r = ar[i] * br[i] - ai[i] * bi[i];
        ai[i] = ar[i] * bi[i] + ai[i] * br[i];
        ar[i] = r;
    }
    fft(&mut ar, &mut ai, true);
    let out_len = x.len() + h.len() - 1;
    (0..out_len).map(|i| (ar[i] / n as f64) as f32).collect()
}

fn rms(x: &[f32]) -> f64 {
    let s: f64 = x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum();
    (s / max(1.0, x.len() as f64)).sqrt()
}

/// `listen(dry, ir, { tail })`: the dry sound in the room, its loudness matched to the dry sound's (over the dry
/// sound's own length).
pub fn listen(dry: &[f32], ir: &[f32], tail: f64) -> Vec<f32> {
    let y = convolve(dry, ir);
    let keep = min(
        y.len() as f64,
        (dry.len() as f64 + round(tail * 44100.0 * 4.0)).max(0.0),
    ) as usize;
    let mut out = y.get(..keep.min(y.len())).unwrap_or(&[]).to_vec();
    let a = rms(dry);
    let b = rms(out.get(..dry.len().min(out.len())).unwrap_or(&[]));
    let k = if b > 0.0 { a / b } else { 1.0 };
    for v in out.iter_mut() {
        *v = (f64::from(*v) * k) as f32;
    }
    out
}

fn put_u16(buf: &mut [u8], off: usize, v: u16) {
    buf[off] = (v & 0xff) as u8;
    buf[off + 1] = (v >> 8) as u8;
}

fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off] = (v & 0xff) as u8;
    buf[off + 1] = ((v >> 8) & 0xff) as u8;
    buf[off + 2] = ((v >> 16) & 0xff) as u8;
    buf[off + 3] = ((v >> 24) & 0xff) as u8;
}

fn put_str(buf: &mut [u8], off: usize, s: &str) {
    for (i, b) in s.bytes().enumerate() {
        if off + i < buf.len() {
            buf[off + i] = b;
        }
    }
}

/// `wavBytes(x, sr)`: 16-bit mono PCM WAV bytes; scaled down when the samples peak over 1 so nothing clips.
pub fn wav_bytes(x: &[f32], sr: u32) -> Vec<u8> {
    let n = x.len();
    let mut buf = vec![0u8; 44 + n * 2];
    put_str(&mut buf, 0, "RIFF");
    put_u32(&mut buf, 4, (36 + n * 2) as u32);
    put_str(&mut buf, 8, "WAVE");
    put_str(&mut buf, 12, "fmt ");
    put_u32(&mut buf, 16, 16);
    put_u16(&mut buf, 20, 1);
    put_u16(&mut buf, 22, 1);
    put_u32(&mut buf, 24, sr);
    put_u32(&mut buf, 28, sr * 2);
    put_u16(&mut buf, 32, 2);
    put_u16(&mut buf, 34, 16);
    put_str(&mut buf, 36, "data");
    put_u32(&mut buf, 40, (n * 2) as u32);
    let mut peak = 0.0f64;
    for v in x {
        peak = peak.max(f64::from(*v).abs());
    }
    let k = if peak > 1.0 { 1.0 / peak } else { 1.0 };
    for i in 0..n {
        let v = (f64::from(x[i]) * k).clamp(-1.0, 1.0);
        let s = round(v * 32767.0) as i32;
        let s16 = s.clamp(-32768, 32767) as i16;
        put_u16(&mut buf, 44 + i * 2, s16 as u16);
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx_acoustics::{Env, Extra, Room, Surface, reverb};

    fn approx(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    fn test_room() -> Reverb {
        let room = Room {
            volume_m3: 60.0,
            surfaces: vec![
                Surface { key: Some("concrete".into()), name: None, area_m2: 25.0, alpha: None },
                Surface { key: Some("gypsum".into()), name: None, area_m2: 63.0, alpha: None },
                Surface { key: Some("carpet".into()), name: None, area_m2: 25.0, alpha: None },
            ],
            extra: vec![Extra { name: Some("people".into()), a: [1.5, 2.1, 2.52, 2.76, 3.0, 3.0] }],
            aspect: 0.0,
            uneven: false,
        };
        reverb(&room, &Env::default())
    }

    #[test]
    fn acoustics_ir_fft_bandfilter_and_synth() {
        // Node oracle values from app/acoustics-ir.js (2026-12-20).
        let mut re = vec![1.0, 2.0, 3.0, 4.0, 0.0, 0.0, 0.0, 0.0];
        let mut im = vec![0.0; 8];
        fft(&mut re, &mut im, false);
        assert!(approx(re[0], 10.0, 1e-9));
        assert!(approx(re[1], -0.41421356237309426, 1e-9));
        assert!(approx(re[2], -2.0000000000000004, 1e-9));
        assert!(approx(re[3], 2.414213562373096, 1e-9));
        assert!(approx(im[0], 0.0, 1e-9));
        assert!(approx(im[1], -7.242640687119286, 1e-9));
        assert!(approx(im[2], 2.0, 1e-9));
        fft(&mut re, &mut im, true);
        assert_eq!((re[0] / 8.0, re[1] / 8.0, re[2] / 8.0, re[3] / 8.0), (1.0, 2.0, 3.0, 4.0));

        let sig: Vec<f64> = (0..16)
            .map(|n| (2.0 * std::f64::consts::PI * 500.0 * n as f64 / 8000.0).cos())
            .collect();
        let bf = band_filter(&sig, 8000.0, 2, false);
        for (k, exp) in [1.0, 0.92388, 0.707107, 0.382683, 0.0, -0.382683, -0.707107, -0.92388, -1.0]
            .iter()
            .enumerate()
        {
            assert!(approx(bf[k], *exp, 1e-6), "bf[{k}]={}", bf[k]);
        }
        let bfp = band_filter(&sig[..8], 8000.0, 2, true);
        for (k, exp) in [0.5, 0.46194, 0.353553, 0.191342, 0.0, -0.191342, -0.353553, -0.46194]
            .iter()
            .enumerate()
        {
            assert!(approx(bfp[k], *exp, 1e-6), "bfp[{k}]={}", bfp[k]);
        }

        let res = test_room();
        let s = synth_ir(&res, &SynthOpts { sr: 8000.0, seed: 3.0, ..Default::default() }).unwrap();
        assert_eq!(s.ir.len(), 16384);
        assert_eq!(s.sr, 8000.0);
        assert!(approx(s.rt[0], 0.4702033366467098, 1e-9));
        assert_eq!(s.distance, 3.0);
        assert!(approx(s.source[0], 1.3896401583257998, 1e-9));
        assert!(approx(s.source[1], 1.4889001696347854, 1e-9));
        assert_eq!(s.source[2], 1.5);
        assert!(approx(s.listener[0], 4.3896401583258, 1e-9));
        assert!(approx(s.critical_distance, 0.5252074565059665, 1e-9));
        assert_eq!(s.ir[0], 1.0);
        assert!(approx(f64::from(s.ir[1]), 0.000042, 1e-6));
        assert!(approx(f64::from(s.ir[2]), -0.000264, 1e-6));
        assert!(approx(f64::from(s.ir[3]), 0.000202, 1e-6));
        let energy: f64 = s.ir.iter().map(|v| f64::from(*v) * f64::from(*v)).sum();
        assert!(approx(energy, 34.590775458542396, 1e-3));

        let s2 = synth_ir(
            &res,
            &SynthOpts {
                sr: 8000.0,
                seed: 3.0,
                distance: 2.0,
                box_dims: Some(BoxDims { h: Some(3.0), lx: Some(6.0), ly: Some(4.0) }),
                source: Some([1.0, 1.0, 1.2]),
                listener: Some([3.0, 2.0, 1.5]),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(approx(s2.distance, 2.2561028345356955, 1e-9));
        assert_eq!(s2.source, [1.0, 1.0, 1.2]);
        assert_eq!(s2.listener, [3.0, 2.0, 1.5]);
        assert!(approx(f64::from(s2.ir[1]), 0.000031, 1e-6));
        assert!(approx(f64::from(s2.ir[2]), -0.000198, 1e-6));
        // a refused room (no reverb result) is an error, not a panic.
        let empty = reverb(&Room::default(), &Env::default());
        assert!(synth_ir(&empty, &SynthOpts::default()).is_err());

        let rt2 = measure_rt(&s.ir, 8000.0, 2, -5.0, -35.0);
        let rt3 = measure_rt(&s.ir, 8000.0, 3, -5.0, -35.0);
        assert!(approx(rt2.unwrap_or(0.0), 0.9136052142189671, 1e-4));
        assert!(approx(rt3.unwrap_or(0.0), 0.753887898015065, 1e-4));
        assert!(measure_rt(&[], 8000.0, 2, -5.0, -35.0).is_none());
    }

    #[test]
    fn acoustics_ir_dry_sounds_convolution_and_wav() {
        // Node oracle values from app/acoustics-ir.js (2026-12-20).
        let clap = dry_sample("clap", 8000.0);
        let music = dry_sample("music", 8000.0);
        let speech = dry_sample("speech", 8000.0);
        assert_eq!((clap.len(), music.len(), speech.len()), (2000, 31680, 19248));
        assert!(approx(f64::from(clap[0]), 0.08576153218746185, 1e-6));
        assert!(approx(f64::from(clap[10]), 0.2660936117172241, 1e-5));
        assert_eq!(music[0], 0.0);
        assert!(approx(f64::from(music[100]), 0.293327271938324, 1e-5));
        assert_eq!(speech[0], 0.0);
        assert!(approx(f64::from(speech[100]), 0.09194838255643845, 1e-5));
        let peak = |x: &[f32]| x.iter().map(|v| f64::from(*v).abs()).fold(0.0f64, f64::max);
        assert!(approx(peak(&clap), 0.8999999761581421, 1e-6));
        assert!(approx(peak(&music), 0.800000011920929, 1e-6));
        assert!(approx(peak(&speech), 0.699999988079071, 1e-6));

        let c = convolve(&[1.0, 2.0, 3.0], &[1.0, 0.5]);
        assert_eq!(c, vec![1.0, 2.5, 4.0, 1.5]);

        let res = test_room();
        let s = synth_ir(&res, &SynthOpts { sr: 8000.0, seed: 3.0, ..Default::default() }).unwrap();
        let l = listen(&clap, s.ir.get(..200).unwrap_or(&[]), 0.1);
        assert_eq!(l.len(), 2199);
        assert!(approx(f64::from(l[0]), 0.024188097566366196, 1e-5));
        assert!(approx(f64::from(l[100]), 0.31379038095474243, 1e-5));
        assert!(approx(f64::from(peak(&l)), 0.45831596851348877, 1e-4));

        let wb = wav_bytes(&[0.0, 0.5, -0.5, 1.0, -1.0], 8000);
        assert_eq!(wb.len(), 54);
        assert_eq!(&wb[..4], b"RIFF");
        assert_eq!(&wb[8..16], b"WAVEfmt ");
        assert_eq!(&wb[36..40], b"data");
        assert_eq!(wb[44..54], [0, 0, 0, 64, 1, 192, 255, 127, 1, 128]);
        let wb2 = wav_bytes(&[0.0, 2.0, -2.0], 8000);
        assert_eq!(wb2[44..50], [0, 0, 255, 127, 1, 128]);
    }
}
