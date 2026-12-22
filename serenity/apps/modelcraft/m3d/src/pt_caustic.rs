//! render/pt-caustic.js — caustics by light tracing (0.7 RN.7; RENDER-SPEC § 3.3, § 6.9): the data the light tracers read (the
//! camera's projection and view, the pixel's size, the lights that emit and their pick table) and the connection of a
//! light-path vertex to the camera. No DOM, no imports. Ported from `modelcraft-v0.14.0/app/render/pt-caustic.js`: CAUS,
//! caustic_block (emitters with positive finite flux, the projection, world → view rows, eye, pixel area, kind, count,
//! paths, emitter ids and the cumulative pick table), read_caustic (Caustic: emitter, cdf, pick, connect for a
//! perspective or orthographic camera).

use std::f64::consts::PI;

use crate::js::{hypot3, round};
use crate::pt_spec::LIGHT;
use crate::pt_volume::VolBlock;

pub const DIM0: u32 = 0x200000;
pub const STRIDE: i64 = 64;
pub const FIXED: i64 = 1048576;
pub const MAX_PATHS: i64 = 262144;
pub const MIN_PATHS: i64 = 4096;
pub const FLAG: u32 = 4;
/// The floats before the emitters: P (16), world → view rows (12), the eye (3), pixel area, kind, count, paths, spare.
const H: usize = 36;
const LIGHT_FLOATS: usize = 16;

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
fn or1(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 1.0 } else { x }
}
fn light_kind(name: &str) -> f64 {
    LIGHT.iter().find(|(k, _)| *k == name).map_or(0.0, |(_, v)| *v as f64)
}
fn lum(a: [f64; 3]) -> f64 {
    0.2722 * a[0] + 0.6741 * a[1] + 0.0537 * a[2]
}

/// The light list a caustic block is built from: the `ldat` floats, the offset of the first light record, the count.
pub struct CausticLights<'a> {
    pub ldat: &'a [f32],
    pub rec: usize,
    pub count: usize,
}

/// The block that goes at the end of the volume block (§ 6.9); None: no light to emit or a camera the connection cannot take.
pub fn caustic_block(
    l: &CausticLights,
    sun_radius: f64,
    camera_proj: &[f64; 16],
    camera_world: &[f64; 16],
    w: usize,
    h: usize,
    has_sun: bool,
) -> Option<VolBlock> {
    let d = l.ldat;
    let rec = |i: usize, k: usize| -> f64 { d[l.rec + i * LIGHT_FLOATS + k] as f64 };
    let mut idx: Vec<usize> = Vec::new();
    let mut flux: Vec<f64> = Vec::new();
    for i in 0..l.count {
        let k = rec(i, 0);
        let col = [rec(i, 12), rec(i, 13), rec(i, 14)];
        let phi = if k == light_kind("SUN") {
            if has_sun { lum(col) * PI * (1.05 * sun_radius) * (1.05 * sun_radius) } else { 0.0 }
        } else if k == light_kind("POINT") || k == light_kind("SPOT") {
            let solid = if k == light_kind("SPOT") { 2.0 * PI * (1.0 - rec(i, 11)) } else { 4.0 * PI };
            lum(col) * PI * rec(i, 7) * rec(i, 7) * solid * 0.7
        } else if k == light_kind("AREA") {
            lum(col) * PI * rec(i, 7) * rec(i, 11)
        } else if k == light_kind("DISC") {
            lum(col) * PI * PI * rec(i, 7) * rec(i, 7)
        } else if k == light_kind("TRI") || k == light_kind("TRI2") {
            lum(col) * PI * rec(i, 7) * (if k == light_kind("TRI2") { 2.0 } else { 1.0 })
        } else {
            0.0
        };
        if phi > 0.0 && phi.is_finite() {
            idx.push(i);
            flux.push(phi);
        }
    }
    if idx.is_empty() {
        return None;
    }
    let p = camera_proj;
    let wm = camera_world;
    let axis = |c: usize| -> [f64; 4] {
        let (x, y, z) = (wm[4 * c], wm[4 * c + 1], wm[4 * c + 2]);
        [x, y, z, or1(x * x + y * y + z * z)]
    };
    let ax = [axis(0), axis(1), axis(2)];
    let persp = p[11] == -1.0;
    if !(p[0] > 0.0) || !(p[5] > 0.0) {
        return None;
    }
    let n = idx.len();
    let mut out = VolBlock::new(H + 2 * n + 1);
    for k in 0..16 {
        out.set_f32(k, p[k]);
    }
    for r in 0..3 {
        // view = R^T (p − eye), R's columns the camera's axes (scale-safe)
        let a = ax[r];
        out.set_f32(16 + 4 * r, a[0] / a[3]);
        out.set_f32(17 + 4 * r, a[1] / a[3]);
        out.set_f32(18 + 4 * r, a[2] / a[3]);
        out.set_f32(19 + 4 * r, -(a[0] * wm[12] + a[1] * wm[13] + a[2] * wm[14]) / a[3]);
    }
    out.set_f32(28, wm[12]);
    out.set_f32(29, wm[13]);
    out.set_f32(30, wm[14]);
    out.set_f32(31, (if persp { 4.0 / (p[0] * p[5]) } else { (2.0 / p[0]) * (2.0 / p[5]) }) / (w as f64 * h as f64));
    out.set_f32(32, if persp { 1.0 } else { 0.0 });
    out.set_f32(33, n as f64);
    out.set_f32(34, jmax(MIN_PATHS as f64, jmin(MAX_PATHS as f64, round((w * h) as f64 / 2.0))));
    for (k, i) in idx.iter().enumerate() {
        out.set_u32(H + k, *i as u32);
    }
    let tot: f64 = flux.iter().sum();
    let mut cum = 0.0f64;
    out.set_f32(H + n, 0.0);
    for (k, f) in flux.iter().enumerate() {
        cum += f / tot;
        out.set_f32(H + n + 1 + k, if k == n - 1 { 1.0 } else { cum });
    }
    Some(out)
}

/// The emitter pick result.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PickOut {
    pub i: u32,
    pub prob: f64,
}
/// Where a point seen from the camera lands (px, py), its distance, the direction toward the camera and the importance w.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ConnectOut {
    pub px: f64,
    pub py: f64,
    pub dist: f64,
    pub dir: [f64; 3],
    pub w: f64,
}

/// The caustic data read from a block at offset c.
#[derive(Debug, Clone)]
pub struct Caustic {
    f: Vec<f64>,
    u: Vec<u32>,
    c: usize,
    pub n: usize,
    pub paths: f64,
    pub persp: bool,
    pub eye: [f64; 3],
    pub aj: f64,
    pub w: usize,
    pub h: usize,
    to_cam_ortho: [f64; 3],
    view: [f64; 3],
}

/// Reads the block at c; w, h = the picture's size (header words 60, 61).
pub fn read_caustic(block: &VolBlock, c: usize, w: usize, h: usize) -> Caustic {
    let f = block.floats();
    let u = block.words.clone();
    let eye = [f[c + 28], f[c + 29], f[c + 30]];
    let aj = f[c + 31];
    let persp = f[c + 32] == 1.0;
    let nf = f[c + 33];
    let paths = f[c + 34];
    let z = [f[c + 24], f[c + 25], f[c + 26]]; // the camera's +z axis in the world, the way to an orthographic camera
    let zl = or1(hypot3(z[0], z[1], z[2]));
    let to_cam_ortho = [z[0] / zl, z[1] / zl, z[2] / zl];
    Caustic { f, u, c, n: nf as usize, paths, persp, eye, aj, w, h, to_cam_ortho, view: [0.0; 3] }
}
impl Caustic {
    /// The light index (in the light list) of emitter k.
    pub fn emitter(&self, k: usize) -> u32 {
        self.u[self.c + H + k]
    }
    /// The cumulative flux table entry k (0 … n: 0 … 1).
    pub fn cdf(&self, k: usize) -> f64 {
        self.f[self.c + H + self.n + k]
    }
    /// Which emitter u picks, with its probability.
    pub fn pick(&self, u_pick: f64, out: &mut PickOut) {
        let n = self.n as i64;
        let (mut lo, mut hi) = (0i64, n - 1);
        while lo < hi {
            let m = (lo + hi) >> 1;
            if self.f[self.c + H + self.n + m as usize + 1] > u_pick {
                hi = m;
            } else {
                lo = m + 1;
            }
        }
        out.i = self.u[self.c + H + lo as usize];
        out.prob = self.f[self.c + H + self.n + lo as usize + 1] - self.f[self.c + H + self.n + lo as usize];
    }
    /// Where the point p seen from the camera lands: out = {px, py, dist, dir, w}.
    pub fn connect(&mut self, p: [f64; 3], out: &mut ConnectOut) -> bool {
        let c = self.c;
        for r in 0..3 {
            self.view[r] = self.f[c + 16 + 4 * r] * p[0]
                + self.f[c + 16 + 4 * r + 1] * p[1]
                + self.f[c + 16 + 4 * r + 2] * p[2]
                + self.f[c + 16 + 4 * r + 3];
        }
        let v = self.view;
        let cx = self.f[c] * v[0] + self.f[c + 4] * v[1] + self.f[c + 8] * v[2] + self.f[c + 12];
        let cy = self.f[c + 1] * v[0] + self.f[c + 5] * v[1] + self.f[c + 9] * v[2] + self.f[c + 13];
        let cw = self.f[c + 3] * v[0] + self.f[c + 7] * v[1] + self.f[c + 11] * v[2] + self.f[c + 15];
        if !(cw > 0.0) {
            return false;
        }
        let nx = cx / cw;
        let ny = cy / cw;
        if !(nx.abs() < 1.0 && ny.abs() < 1.0) {
            return false;
        }
        out.px = jmin(self.w as f64 - 1.0, (((nx + 1.0) / 2.0) * self.w as f64).floor());
        out.py = jmin(self.h as f64 - 1.0, (((1.0 - ny) / 2.0) * self.h as f64).floor());
        if self.persp {
            let depth = -v[2];
            if !(depth > 0.0) {
                return false;
            }
            let d = hypot3(v[0], v[1], v[2]);
            let cos_c = depth / d;
            out.dist = d;
            for r in 0..3 {
                out.dir[r] = (self.eye[r] - p[r]) / d;
            }
            out.w = 1.0 / (d * d * cos_c * cos_c * cos_c * self.aj);
        } else {
            out.dist = -v[2];
            if !(out.dist > 0.0) {
                return false;
            }
            out.dir = self.to_cam_ortho;
            out.w = 1.0 / self.aj;
        }
        true
    }
}
