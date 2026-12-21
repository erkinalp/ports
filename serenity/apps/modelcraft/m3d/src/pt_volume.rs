//! render/pt-volume.js — participating media for the path tracer (0.7 RN.7; RENDER-SPEC § 3.1, § 6.9): a fog layer, up to
//! four grid volumes, the Henyey–Greenstein phase function, the `.ccvol` grid file and two procedural grids. No DOM, no
//! imports. Ported from `modelcraft-v0.14.0/app/render/pt-volume.js`: VOL, fog_sigma, visibility_of, hg_phase,
//! hg_sample_cos, place_box (frame about `up`), pack_volumes (the § 6.9 volume block), Media (makeMedia: event = delta
//! tracking, transmit = fog exact + ratio tracking, sigma_at), write_ccvol, read_ccvol, cloud_grid, plume_grid.

use std::f64::consts::PI;

use crate::js::{hypot2, hypot3, round};
use crate::jsmath::JsMath;

pub const MAX_GRIDS: usize = 4;
pub const HEAD: usize = 16;
pub const REC: usize = 32;
pub const MAX_VOXELS: usize = 16 * 1024 * 1024;
pub const DIM0: i64 = 1000;
pub const SHADOW_DIM0: u32 = 0x100000;
pub const STRIDE: usize = 4096;
pub const MAX_DRAWS: usize = 2048;
pub const FOG_FLAG: u32 = 1;
pub const MEDIA_FLAG: u32 = 2;
pub const CAUSTIC_FLAG: u32 = 4;
const INF: f64 = 1e30;
const FOG_K: f64 = 3.912;
const CC_MAGIC: u32 = 0x4c564343;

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
fn js_to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc().rem_euclid(4294967296.0);
    if m >= 2147483648.0 { (m - 4294967296.0) as i32 } else { m as i32 }
}

/// The extinction (1/m) of a fog that lets a black target be seen at the visibility V (m).
pub fn fog_sigma(visibility_m: f64) -> f64 {
    FOG_K / jmax(1e-3, visibility_m)
}
pub fn visibility_of(sigma: f64) -> f64 {
    FOG_K / jmax(1e-9, sigma)
}
/// Henyey–Greenstein: cos θ = dot(travel direction, the new direction).
pub fn hg_phase(c: f64, g: f64) -> f64 {
    let d = 1.0 + g * g - 2.0 * g * c;
    (1.0 - g * g) / (4.0 * PI * jmax(d, 1e-9).jpow(1.5))
}
/// cos θ for a uniform u in [0, 1) (pdf = hg_phase).
pub fn hg_sample_cos(u: f64, g: f64) -> f64 {
    if g.abs() < 1e-3 {
        return 1.0 - 2.0 * u;
    }
    let q = (1.0 - g * g) / (1.0 - g + 2.0 * g * u);
    jmax(-1.0, jmin(1.0, (1.0 + g * g - q * q) / (2.0 * g)))
}

/// The frame about `up` the volume's box is turned in: e1, e2 square to up.
fn frame_about(up: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let (ax, az) = if up[2].abs() < 0.9 { (0.0, 1.0) } else { (1.0, 0.0) };
    let (mut x, mut y, mut z) = (up[1] * az, up[2] * ax - up[0] * az, -up[1] * ax);
    let l = or1(hypot3(x, y, z));
    x /= l;
    y /= l;
    z /= l;
    let e1 = [x, y, z];
    let e2 = [up[1] * z - up[2] * y, up[2] * x - up[0] * z, up[0] * y - up[1] * x];
    (e1, e2)
}
/// A grid's box: centre, the length of its longest side, the voxel counts and a yaw about `up` (degrees).
#[derive(Debug, Clone, PartialEq)]
pub struct BoxSpec {
    pub centre: [f64; 3],
    pub size: f64,
    pub nx: f64,
    pub ny: f64,
    pub nz: f64,
    pub up: [f64; 3],
    pub yaw: f64,
}
/// The box's world → object map as 3 rows (a, b, c, d) and its size [sx, sy, sz].
pub fn place_box(b: &BoxSpec) -> ([[f64; 4]; 3], [f64; 3]) {
    let m = jmax(b.nx, jmax(b.ny, b.nz));
    let s = [b.size * b.nx / m, b.size * b.ny / m, b.size * b.nz / m];
    let (fe1, fe2) = frame_about(b.up);
    let a = (b.yaw * PI) / 180.0;
    let (ca, sa) = (a.jcos(), a.jsin());
    let mut ex = [0.0f64; 3];
    let mut ey = [0.0f64; 3];
    for k in 0..3 {
        ex[k] = ca * fe1[k] + sa * fe2[k];
        ey[k] = -sa * fe1[k] + ca * fe2[k];
    }
    let axes = [ex, ey, b.up];
    let mut rows = [[0.0f64; 4]; 3];
    for i in 0..3 {
        let e = axes[i];
        rows[i] = [e[0] / s[i], e[1] / s[i], e[2] / s[i], 0.5 - (e[0] * b.centre[0] + e[1] * b.centre[1] + e[2] * b.centre[2]) / s[i]];
    }
    (rows, s)
}

/// The fog layer: extinction (1/m), top height along up, AP1 albedo, phase g.
#[derive(Debug, Clone, PartialEq)]
pub struct FogSpec {
    pub sigma: f64,
    pub top: f64,
    pub albedo: [f64; 3],
    pub g: f64,
}
/// One grid volume: density data (nx·ny·nz, x fastest), box rows, scale (1/m at ρ = 1), AP1 albedo, phase g.
#[derive(Debug, Clone, PartialEq)]
pub struct GridSpec {
    pub data: Vec<f32>,
    pub nx: f64,
    pub ny: f64,
    pub nz: f64,
    pub rows: [[f64; 4]; 3],
    pub scale: f64,
    pub albedo: [f64; 3],
    pub g: f64,
}

/// The volume block: 32-bit words that carry floats (f32) and integers (raw u32) as § 6.9 lays them out.
#[derive(Debug, Clone, PartialEq)]
pub struct VolBlock {
    pub words: Vec<u32>,
}
impl VolBlock {
    pub fn new(len: usize) -> VolBlock {
        VolBlock { words: vec![0u32; len] }
    }
    pub fn len(&self) -> usize {
        self.words.len()
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    pub fn get_f32(&self, i: usize) -> f64 {
        f32::from_bits(self.words[i]) as f64
    }
    pub fn set_f32(&mut self, i: usize, v: f64) {
        self.words[i] = (v as f32).to_bits();
    }
    pub fn get_u32(&self, i: usize) -> u32 {
        self.words[i]
    }
    pub fn set_u32(&mut self, i: usize, v: u32) {
        self.words[i] = v;
    }
    /// The floats view of the whole block.
    pub fn floats(&self) -> Vec<f64> {
        self.words.iter().map(|w| f32::from_bits(*w) as f64).collect()
    }
}

/// The volume block that goes at the end of `ldat` (§ 6.9); None when there is nothing to say.
pub fn pack_volumes(
    up: [f64; 3],
    fog: Option<&FogSpec>,
    grids: &[GridSpec],
    caustic: Option<&[f32]>,
) -> Result<Option<VolBlock>, &'static str> {
    let kept: Vec<&GridSpec> = grids.iter().filter(|g| g.nx > 0.0 && g.ny > 0.0 && g.nz > 0.0).take(MAX_GRIDS).collect();
    let has_fog = fog.is_some_and(|f| f.sigma > 0.0);
    if !has_fog && kept.is_empty() && caustic.is_none() {
        return Ok(None);
    }
    let mut voxels = 0.0f64;
    for g in &kept {
        voxels += g.nx * g.ny * g.nz;
    }
    if voxels > MAX_VOXELS as f64 {
        return Err("volume_too_big");
    }
    let head = HEAD + REC * kept.len();
    let c_off = head + voxels as usize;
    let mut out = VolBlock::new(c_off + caustic.map(|c| c.len()).unwrap_or(0));
    out.set_u32(0, kept.len() as u32);
    let flags = (if has_fog { FOG_FLAG } else { 0 })
        | (if has_fog || !kept.is_empty() { MEDIA_FLAG } else { 0 })
        | (if caustic.is_some() { CAUSTIC_FLAG } else { 0 });
    out.set_u32(1, flags);
    if let Some(f) = fog {
        if has_fog {
            out.set_f32(2, f.sigma);
            out.set_f32(3, f.top);
            for k in 0..3 {
                out.set_f32(4 + k, f.albedo[k]);
            }
            out.set_f32(7, jmax(-0.95, jmin(0.95, f.g)));
        }
    }
    for k in 0..3 {
        out.set_f32(8 + k, up[k]);
    }
    if let Some(c) = caustic {
        out.set_u32(11, c_off as u32);
        for (k, v) in c.iter().enumerate() {
            out.set_f32(c_off + k, *v as f64);
        }
    }
    let mut off = head;
    for (i, g) in kept.iter().enumerate() {
        let r = HEAD + REC * i;
        for k in 0..4 {
            out.set_f32(r + k, g.rows[0][k]);
            out.set_f32(r + 4 + k, g.rows[1][k]);
            out.set_f32(r + 8 + k, g.rows[2][k]);
        }
        out.set_f32(r + 12, g.nx);
        out.set_f32(r + 13, g.ny);
        out.set_f32(r + 14, g.nz);
        out.set_u32(r + 15, off as u32);
        for k in 0..3 {
            out.set_f32(r + 16 + k, g.albedo[k]);
        }
        out.set_f32(r + 19, jmax(-0.95, jmin(0.95, g.g)));
        let mut mx = 0.0f64;
        let n = (g.nx * g.ny * g.nz) as usize;
        for k in 0..n {
            let v = jmax(0.0, g.data[k] as f64);
            out.set_f32(off + k, v);
            if v > mx {
                mx = v;
            }
        }
        out.set_f32(r + 20, g.scale);
        out.set_f32(r + 21, mx);
        off += n;
    }
    Ok(Some(out))
}

#[derive(Debug, Clone)]
struct Grid {
    row: [f64; 12],
    nx: f64,
    ny: f64,
    nz: f64,
    off: usize,
    albedo: [f64; 3],
    g: f64,
    scale: f64,
    max_major: f64,
}
/// What a collision returns: distance, albedo (AP1) and phase g of the component.
#[derive(Debug, Clone, PartialEq)]
pub struct EventOut {
    pub t: f64,
    pub albedo: [f64; 3],
    pub g: f64,
}
impl Default for EventOut {
    fn default() -> EventOut {
        EventOut { t: 0.0, albedo: [0.0; 3], g: 0.0 }
    }
}
/// The media of a packed scene: reads the block at v in `ldat`.
#[derive(Debug, Clone)]
pub struct Media {
    f: Vec<f64>,
    pub sig_f: f64,
    pub top: f64,
    pub fog_alb: [f64; 3],
    pub fog_g: f64,
    pub up: [f64; 3],
    grids: Vec<Grid>,
    // scratch, made once
    ga: [f64; MAX_GRIDS],
    gb: [f64; MAX_GRIDS],
    sg: [f64; MAX_GRIDS],
    pts: [f64; 2 * (MAX_GRIDS + 1) + 2],
    n_pts: usize,
    fa: f64,
    fb: f64,
    xw: [f64; 3],
}
impl Media {
    /// The block at word offset v (0 = none): None when there is no media.
    pub fn new(block: &VolBlock, v: usize) -> Option<Media> {
        if v == 0 {
            return None;
        }
        if block.get_u32(v + 1) & MEDIA_FLAG == 0 {
            return None;
        }
        let f: Vec<f64> = (0..block.len()).map(|i| block.get_f32(i)).collect();
        let ng = block.get_u32(v) as usize;
        let fog_on = (block.get_u32(v + 1) & FOG_FLAG) != 0;
        let sig_f = if fog_on { f[v + 2] } else { 0.0 };
        let top = f[v + 3];
        let fog_alb = [f[v + 4], f[v + 5], f[v + 6]];
        let fog_g = f[v + 7];
        let up = [f[v + 8], f[v + 9], f[v + 10]];
        let mut grids: Vec<Grid> = Vec::new();
        for i in 0..ng {
            let r = v + HEAD + REC * i;
            let mut row = [0.0f64; 12];
            row.copy_from_slice(&f[r..r + 12]);
            let off = v + block.get_u32(r + 15) as usize;
            let scale = f[r + 20];
            grids.push(Grid {
                row,
                nx: f[r + 12],
                ny: f[r + 13],
                nz: f[r + 14],
                off,
                albedo: [f[r + 16], f[r + 17], f[r + 18]],
                g: f[r + 19],
                scale,
                max_major: scale * f[r + 21],
            });
        }
        Some(Media {
            f,
            sig_f,
            top,
            fog_alb,
            fog_g,
            up,
            grids,
            ga: [0.0; MAX_GRIDS],
            gb: [0.0; MAX_GRIDS],
            sg: [0.0; MAX_GRIDS],
            pts: [0.0; 2 * (MAX_GRIDS + 1) + 2],
            n_pts: 0,
            fa: 1.0,
            fb: 0.0,
            xw: [0.0; 3],
        })
    }
    pub fn grids(&self) -> usize {
        self.grids.len()
    }
    pub fn fog(&self) -> bool {
        self.sig_f > 0.0
    }

    /// The trilinear density of a grid at the object-space point (x, y, z) in [0, 1]³ (cell-centred, clamped at the faces).
    fn rho(&self, g: &Grid, x: f64, y: f64, z: f64) -> f64 {
        let fx = x * g.nx - 0.5;
        let fy = y * g.ny - 0.5;
        let fz = z * g.nz - 0.5;
        let (x0, y0, z0) = (fx.floor(), fy.floor(), fz.floor());
        let (tx, ty, tz) = (fx - x0, fy - y0, fz - z0);
        let (nxi, nyi) = (g.nx as i64, g.ny as i64);
        let cl = |i: f64, n: f64| -> i64 {
            if i < 0.0 {
                0
            } else if i >= n {
                n as i64 - 1
            } else {
                i as i64
            }
        };
        let (xa, xb) = (cl(x0, g.nx), cl(x0 + 1.0, g.nx));
        let (ya, yb) = (cl(y0, g.ny), cl(y0 + 1.0, g.ny));
        let (za, zb) = (cl(z0, g.nz), cl(z0 + 1.0, g.nz));
        let o = g.off as i64;
        let a = o + za * nyi * nxi;
        let b = o + zb * nyi * nxi;
        let (r0, r1) = (ya * nxi, yb * nxi);
        let f = |idx: i64| -> f64 { self.f[idx as usize] };
        let c00 = f(a + r0 + xa) * (1.0 - tx) + f(a + r0 + xb) * tx;
        let c10 = f(a + r1 + xa) * (1.0 - tx) + f(a + r1 + xb) * tx;
        let c01 = f(b + r0 + xa) * (1.0 - tx) + f(b + r0 + xb) * tx;
        let c11 = f(b + r1 + xa) * (1.0 - tx) + f(b + r1 + xb) * tx;
        (c00 * (1.0 - ty) + c10 * ty) * (1.0 - tz) + (c01 * (1.0 - ty) + c11 * ty) * tz
    }
    fn to_obj(&self, g: &Grid, p: [f64; 3], out: &mut [f64; 3]) {
        let r = &g.row;
        for k in 0..3 {
            out[k] = r[4 * k] * p[0] + r[4 * k + 1] * p[1] + r[4 * k + 2] * p[2] + r[4 * k + 3];
        }
    }
    fn sig_grid(&self, g: &Grid, p: [f64; 3]) -> f64 {
        let mut o = [0.0f64; 3];
        self.to_obj(g, p, &mut o);
        g.scale * self.rho(g, o[0], o[1], o[2])
    }

    /// The intervals the ray [0, tmax] is inside the fog layer and each box; the sorted breakpoints.
    fn gather(&mut self, ro: [f64; 3], rd: [f64; 3], tmax: f64) {
        self.n_pts = 0;
        self.pts[self.n_pts] = 0.0;
        self.n_pts += 1;
        self.pts[self.n_pts] = tmax;
        self.n_pts += 1;
        self.fa = 1.0;
        self.fb = 0.0;
        if self.sig_f > 0.0 {
            let h0 = self.up[0] * ro[0] + self.up[1] * ro[1] + self.up[2] * ro[2];
            let dz = self.up[0] * rd[0] + self.up[1] * rd[1] + self.up[2] * rd[2];
            let (mut a, mut b) = (1.0f64, 0.0f64);
            if dz > 0.0 {
                if h0 <= self.top {
                    a = 0.0;
                    b = (self.top - h0) / dz;
                }
            } else if dz < 0.0 {
                a = if h0 <= self.top { 0.0 } else { (self.top - h0) / dz };
                b = INF;
            } else if h0 <= self.top {
                a = 0.0;
                b = INF;
            }
            a = jmax(a, 0.0);
            b = jmin(b, tmax);
            if a < b {
                self.fa = a;
                self.fb = b;
                self.pts[self.n_pts] = a;
                self.pts[self.n_pts + 1] = b;
                self.n_pts += 2;
            }
        }
        for i in 0..self.grids.len() {
            let r = self.grids[i].row;
            let mut a = 0.0f64;
            let mut b = tmax;
            let mut ok = true;
            let mut k = 0;
            while k < 3 && ok {
                let o = r[4 * k] * ro[0] + r[4 * k + 1] * ro[1] + r[4 * k + 2] * ro[2] + r[4 * k + 3];
                let d = r[4 * k] * rd[0] + r[4 * k + 1] * rd[1] + r[4 * k + 2] * rd[2];
                if d.abs() < 1e-30 {
                    if o < 0.0 || o > 1.0 {
                        ok = false;
                    }
                    k += 1;
                    continue;
                }
                let mut t1 = (0.0 - o) / d;
                let mut t2 = (1.0 - o) / d;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                }
                a = jmax(a, t1);
                b = jmin(b, t2);
                if !(a < b) {
                    ok = false;
                }
                k += 1;
            }
            if ok && a < b {
                self.ga[i] = a;
                self.gb[i] = b;
                self.pts[self.n_pts] = a;
                self.pts[self.n_pts + 1] = b;
                self.n_pts += 2;
            } else {
                self.ga[i] = 1.0;
                self.gb[i] = 0.0;
            }
        }
        // insertion sort (≤ 12 points)
        for i in 1..self.n_pts {
            let v = self.pts[i];
            let mut j = i as i64 - 1;
            while j >= 0 && self.pts[j as usize] > v {
                self.pts[j as usize + 1] = self.pts[j as usize];
                j -= 1;
            }
            self.pts[(j + 1) as usize] = v;
        }
    }
    fn fog_in(&self, p: f64, q: f64) -> bool {
        self.sig_f > 0.0 && self.fa <= p && self.fb >= q && self.fa < self.fb
    }
    fn grid_in(&self, i: usize, p: f64, q: f64) -> bool {
        self.ga[i] <= p && self.gb[i] >= q && self.ga[i] < self.gb[i]
    }

    /// Delta tracking: the first real collision on [0, tmax), or none.
    pub fn event(&mut self, ro: [f64; 3], rd: [f64; 3], tmax: f64, rnd: &mut dyn FnMut() -> f64, out: &mut EventOut) -> bool {
        self.gather(ro, rd, tmax);
        let mut draws = 0usize;
        let ng = self.grids.len();
        for s in 0..self.n_pts.saturating_sub(1) {
            let p = self.pts[s];
            let q = self.pts[s + 1];
            if !(q > p) {
                continue;
            }
            let fog_c = self.fog_in(p, q);
            let mut major = if fog_c { self.sig_f } else { 0.0 };
            for i in 0..ng {
                if self.grid_in(i, p, q) {
                    major += self.grids[i].max_major;
                }
            }
            if !(major > 0.0) {
                continue;
            }
            let mut t = p;
            loop {
                if draws >= MAX_DRAWS {
                    return false;
                }
                t += -libm::log(1.0 - rnd()) / major;
                draws += 1;
                if t >= q {
                    break;
                }
                for k in 0..3 {
                    self.xw[k] = ro[k] + rd[k] * t;
                }
                let mut st = if fog_c { self.sig_f } else { 0.0 };
                for i in 0..ng {
                    let v = if self.grid_in(i, p, q) { self.sig_grid(&self.grids[i], self.xw) } else { 0.0 };
                    self.sg[i] = v;
                    st += v;
                }
                if draws >= MAX_DRAWS {
                    return false;
                }
                let u2 = rnd();
                draws += 1;
                if !(u2 * major < st) {
                    continue;
                }
                // a real collision: whose? components in the order fog, box 0 … 3
                let mut n = if fog_c { 1 } else { 0 };
                let mut pick: i64 = -1; // -1 = the fog
                for i in 0..ng {
                    if self.sg[i] > 0.0 {
                        n += 1;
                        if !fog_c || n > 1 {
                            pick = i as i64;
                        }
                    }
                }
                if n > 1 {
                    if draws >= MAX_DRAWS {
                        return false;
                    }
                    let uc = rnd() * st;
                    draws += 1;
                    let _ = draws; // counted as JS does; nothing reads it again on this path
                    let mut cum = 0.0;
                    let mut last: i64 = -1;
                    pick = -2;
                    if fog_c {
                        cum = self.sig_f;
                        if uc < cum {
                            pick = -1;
                        }
                    }
                    let mut i = 0;
                    while i < ng && pick == -2 {
                        if self.sg[i] > 0.0 {
                            last = i as i64;
                            cum += self.sg[i];
                            if uc < cum {
                                pick = i as i64;
                            }
                        }
                        i += 1;
                    }
                    if pick == -2 {
                        pick = last;
                    }
                }
                out.t = t;
                let a = if pick < 0 { self.fog_alb } else { self.grids[pick as usize].albedo };
                out.albedo = a;
                out.g = if pick < 0 { self.fog_g } else { self.grids[pick as usize].g };
                return true;
            }
        }
        false
    }

    /// The transmittance along [0, len]: the fog's exactly, the grids' by ratio tracking.
    pub fn transmit(&mut self, ro: [f64; 3], rd: [f64; 3], len: f64, rnd: &mut dyn FnMut() -> f64) -> f64 {
        self.gather(ro, rd, len);
        let mut t_fac = 1.0f64;
        if self.sig_f > 0.0 && self.fa < self.fb {
            t_fac = libm::exp(-self.sig_f * (self.fb - self.fa));
        }
        let ng = self.grids.len();
        if ng == 0 {
            return t_fac;
        }
        let mut draws = 0usize;
        for s in 0..self.n_pts.saturating_sub(1) {
            let p = self.pts[s];
            let q = self.pts[s + 1];
            if !(q > p) {
                continue;
            }
            let mut major = 0.0f64;
            for i in 0..ng {
                if self.grid_in(i, p, q) {
                    major += self.grids[i].max_major;
                }
            }
            if !(major > 0.0) {
                continue;
            }
            let mut t = p;
            loop {
                if draws >= MAX_DRAWS {
                    return t_fac;
                }
                t += -libm::log(1.0 - rnd()) / major;
                draws += 1;
                if t >= q {
                    break;
                }
                for k in 0..3 {
                    self.xw[k] = ro[k] + rd[k] * t;
                }
                let mut st = 0.0f64;
                for i in 0..ng {
                    if self.grid_in(i, p, q) {
                        st += self.sig_grid(&self.grids[i], self.xw);
                    }
                }
                t_fac *= jmax(0.0, 1.0 - st / major);
            }
        }
        t_fac
    }

    /// σ_t at a world point (tests): the fog layer plus every grid.
    pub fn sigma_at(&mut self, p: [f64; 3]) -> f64 {
        let mut s =
            if self.sig_f > 0.0 && self.up[0] * p[0] + self.up[1] * p[1] + self.up[2] * p[2] <= self.top { self.sig_f } else { 0.0 };
        for i in 0..self.grids.len() {
            let mut o = [0.0f64; 3];
            self.to_obj(&self.grids[i], p, &mut o);
            if o[0] >= 0.0 && o[0] <= 1.0 && o[1] >= 0.0 && o[1] <= 1.0 && o[2] >= 0.0 && o[2] <= 1.0 {
                s += self.grids[i].scale * self.rho(&self.grids[i], o[0], o[1], o[2]);
            }
        }
        s
    }
}

/// A refused `.ccvol`: code not_ccvol / too_new / too_big / damaged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcvolError {
    pub code: &'static str,
    pub message: String,
}
impl std::fmt::Display for CcvolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}
impl std::error::Error for CcvolError {}
fn bad(code: &'static str) -> CcvolError {
    CcvolError { code, message: format!("not a volume file: {code}") }
}
/// A `.ccvol` grid: nx, ny, nz and the densities (x fastest).
#[derive(Debug, Clone, PartialEq)]
pub struct Ccvol {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub data: Vec<f32>,
}

/// The `.ccvol` file: "CCVL", version 1, dtype (0 = bytes × ρmax / 255, 1 = f32), nx, ny, nz, ρmax, 0, then the samples.
pub fn write_ccvol(data: &[f32], nx: u32, ny: u32, nz: u32, float: bool) -> Result<Vec<u8>, CcvolError> {
    let n = (nx as usize) * (ny as usize) * (nz as usize);
    if data.len() < n {
        return Err(CcvolError { code: "damaged", message: "short data".to_string() });
    }
    let mut mx = 0.0f64;
    for i in 0..n {
        if (data[i] as f64) > mx {
            mx = data[i] as f64;
        }
    }
    let mut out = vec![0u8; 32 + if float { n * 4 } else { n }];
    let put_u32 = |out: &mut Vec<u8>, at: usize, v: u32| {
        out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    };
    put_u32(&mut out, 0, CC_MAGIC);
    put_u32(&mut out, 4, 1);
    put_u32(&mut out, 8, if float { 1 } else { 0 });
    put_u32(&mut out, 12, nx);
    put_u32(&mut out, 16, ny);
    put_u32(&mut out, 20, nz);
    let mx0 = if mx == 0.0 { 1.0 } else { mx };
    out[24..28].copy_from_slice(&(mx0 as f32).to_le_bytes());
    if float {
        for i in 0..n {
            let v = jmax(0.0, data[i] as f64);
            out[32 + i * 4..36 + i * 4].copy_from_slice(&(v as f32).to_le_bytes());
        }
    } else {
        for i in 0..n {
            let v = jmax(0.0, data[i] as f64);
            let r = round(jmin(255.0, jmax(0.0, (v / mx0) * 255.0)));
            out[32 + i] = r as u8;
        }
    }
    Ok(out)
}

pub fn read_ccvol(bytes: &[u8]) -> Result<Ccvol, CcvolError> {
    if bytes.len() < 32 {
        return Err(bad("not_ccvol"));
    }
    let g32 = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let gf32 = |at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as f64;
    if g32(0) != CC_MAGIC {
        return Err(bad("not_ccvol"));
    }
    if g32(4) > 1 {
        return Err(bad("too_new"));
    }
    let dtype = g32(8);
    let (nx, ny, nz) = (g32(12), g32(16), g32(20));
    let mx = gf32(24);
    if dtype > 1 || !(nx > 0 && ny > 0 && nz > 0) || !(mx > 0.0 && mx.is_finite()) {
        return Err(bad("damaged"));
    }
    let nf = nx as f64 * ny as f64 * nz as f64;
    let safe = nf.fract() == 0.0 && nf <= 9007199254740991.0;
    if !safe || nf > MAX_VOXELS as f64 {
        return Err(bad("too_big"));
    }
    let n = nf as usize;
    let want = 32 + if dtype != 0 { n * 4 } else { n };
    if bytes.len() != want {
        return Err(bad("damaged"));
    }
    let mut data = vec![0.0f32; n];
    if dtype != 0 {
        for i in 0..n {
            let x = gf32(32 + i * 4);
            data[i] = if x.is_finite() { jmax(0.0, x) as f32 } else { 0.0 };
        }
    } else {
        for i in 0..n {
            data[i] = ((bytes[32 + i] as f64 / 255.0) * mx) as f32;
        }
    }
    Ok(Ccvol { nx, ny, nz, data })
}

// ---- procedural grids (deterministic; ρ in [0, 1], maximum 1) ----
fn h3(x: f64, y: f64, z: f64, seed: f64) -> f64 {
    let mut h: i32 = js_to_i32(x)
        .wrapping_mul(374761393)
        .wrapping_add(js_to_i32(y).wrapping_mul(668265263))
        .wrapping_add(js_to_i32(z).wrapping_mul(2147483647))
        .wrapping_add(js_to_i32(seed).wrapping_mul(1274126177));
    let mut hu = (h ^ ((h as u32) >> 13) as i32) as u32;
    hu = hu.wrapping_mul(1274126177);
    hu ^= hu >> 16;
    let _ = &mut h;
    (hu as f64) / 4294967296.0
}
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn vnoise(x: f64, y: f64, z: f64, seed: f64) -> f64 {
    let (x0, y0, z0) = (x.floor(), y.floor(), z.floor());
    let (tx, ty, tz) = (smooth(x - x0), smooth(y - y0), smooth(z - z0));
    let mut s = 0.0f64;
    for k in 0..2 {
        for j in 0..2 {
            for i in 0..2 {
                let fx = if i == 1 { tx } else { 1.0 - tx };
                let fy = if j == 1 { ty } else { 1.0 - ty };
                let fz = if k == 1 { tz } else { 1.0 - tz };
                s += h3(x0 + i as f64, y0 + j as f64, z0 + k as f64, seed) * fx * fy * fz;
            }
        }
    }
    s
}
fn fbm(x: f64, y: f64, z: f64, seed: f64) -> f64 {
    let (mut a, mut f, mut s) = (0.5f64, 1.0f64, 0.0f64);
    for o in 0..4 {
        s += a * vnoise(x * f, y * f, z * f, seed + (o * 17) as f64);
        a *= 0.5;
        f *= 2.0;
    }
    s
}
fn normalise(d: &mut [f32]) {
    let mut mx = 0.0f64;
    for v in d.iter() {
        if (*v as f64) > mx {
            mx = *v as f64;
        }
    }
    if mx > 0.0 {
        for v in d.iter_mut() {
            *v = (*v as f64 / mx) as f32;
        }
    }
}

/// A cumulus-like cloud filling the cube (n³): fractal noise cut off by an ellipsoid.
pub fn cloud_grid(n: usize, seed: f64) -> Vec<f32> {
    let mut d = vec![0.0f32; n * n * n];
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let x = (i as f64 + 0.5) / n as f64;
                let y = (j as f64 + 0.5) / n as f64;
                let z = (k as f64 + 0.5) / n as f64;
                let r = hypot3((x - 0.5) / 0.48, (y - 0.5) / 0.48, (z - 0.45) / 0.36);
                let base = jmax(0.0, 1.0 - r * r);
                let nz = fbm(x * 4.0, y * 4.0, z * 4.0, seed);
                d[(k * n + j) * n + i] = (jmax(0.0, (nz - 0.42) * 2.2) * base.sqrt()) as f32;
            }
        }
    }
    normalise(&mut d);
    d
}
/// A column of smoke: dense at the foot, widening and thinning as it rises, torn by noise.
pub fn plume_grid(n: usize, seed: f64) -> Vec<f32> {
    let mut d = vec![0.0f32; n * n * n];
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let x = (i as f64 + 0.5) / n as f64;
                let y = (j as f64 + 0.5) / n as f64;
                let z = (k as f64 + 0.5) / n as f64;
                let sway = 0.06 * (z * 6.0 + seed).jsin();
                let cx = 0.5 + sway;
                let w = 0.07 + 0.2 * z;
                let r = hypot2(x - cx, y - 0.5) / w;
                let core = libm::exp(-r * r * 2.0);
                let nz = 0.35 + 1.3 * fbm(x * 5.0, y * 5.0, z * 5.0 - 1.5 * z, seed);
                d[(k * n + j) * n + i] = (core * nz * (1.0 - 0.8 * z)) as f32;
            }
        }
    }
    normalise(&mut d);
    d
}
