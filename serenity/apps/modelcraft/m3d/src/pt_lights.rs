//! render/pt-lights.js — the lights as the JS reference samples them (0.7 RN.3; RENDER-SPEC § 5.2, § 5.3, § 6.5,
//! § 6.8). Reads the `ldat` buffer and the header words pt-pack.js writes. No DOM. Ported from
//! `modelcraft-v0.14.0/app/render/pt-lights.js`: the sky (gradient, map, CDF sampling, portals), picking (sky, sun,
//! light tree by importance), one light's sampling / pdf / emission (SUN, POINT, SPOT, AREA, DISC, TRI, TRI2, ENV,
//! IES profiles), lamp shapes along a ray (the tree as a ray BVH) and groupOf.

use std::f64::consts::PI;

use crate::js::{hypot3, max, min, or, truthy};
use crate::jsmath::JsMath;
use crate::pt_bsdf::{P, emitted};
use crate::pt_ies::grid_lookup;
use crate::pt_lighttree::{Node, importance};
use crate::pt_spec::{HW, IES_PHI, IES_THETA, LIGHT, LIGHT_SCALE, PORTAL_FLOATS};

const INF: f64 = 1e30;

fn hw(name: &str) -> usize {
    HW.iter().find(|(k, _)| *k == name).map(|(_, v)| *v as usize).unwrap_or(0)
}
fn light_kind(name: &str) -> f64 {
    LIGHT.iter().find(|(k, _)| *k == name).map_or(0.0, |(_, v)| *v as f64)
}

/// The basis about `u`: t and b (Gram-Schmidt with the usual pole fallback).
fn basis_into(u: [f64; 3], t: &mut [f64; 3], b: &mut [f64; 3]) {
    let mut ax = 0.0;
    let ay = 0.0;
    let mut az = 1.0;
    if !(u[2].abs() < 0.9) {
        ax = 1.0;
        az = 0.0;
    }
    let mut x = u[1] * az - u[2] * ay;
    let mut y = u[2] * ax - u[0] * az;
    let mut z = u[0] * ay - u[1] * ax;
    let l = or(hypot3(x, y, z), 1.0);
    x /= l;
    y /= l;
    z /= l;
    t[0] = x;
    t[1] = y;
    t[2] = z;
    b[0] = u[1] * z - u[2] * y;
    b[1] = u[2] * x - u[0] * z;
    b[2] = u[0] * y - u[1] * x;
}

/// The emitted particle of `emit` (RN.7): position, flow direction, emitter normal (None for the sun and spheres) and
/// alpha = Le cos θ / (p_pos · p_dir).
#[derive(Debug, Clone, PartialEq)]
pub struct Emission {
    pub pos: [f64; 3],
    pub dir: [f64; 3],
    pub n: Option<[f64; 3]>,
    pub alpha: [f64; 3],
}
impl Default for Emission {
    fn default() -> Emission {
        Emission { pos: [0.0; 3], dir: [0.0; 3], n: None, alpha: [0.0; 3] }
    }
}

/// One light sample: the direction toward the light, distance, radiance and solid-angle pdf.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LightSample {
    pub wi: [f64; 3],
    pub dist: f64,
    pub l: [f64; 3],
    pub pdf: f64,
}

/// The pick: the light index, its pick probability and the rest of u.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub i: i64,
    pub prob: f64,
    pub u: f64,
}
impl Default for Pick {
    fn default() -> Pick {
        Pick { i: -1, prob: 0.0, u: 0.0 }
    }
}

/// The nearest lamp shape a ray meets.
#[derive(Debug, Clone, PartialEq)]
pub struct LampHit {
    pub i: i64,
    pub t: f64,
    pub l: [f64; 3],
}
impl Default for LampHit {
    fn default() -> LampHit {
        LampHit { i: -1, t: 0.0, l: [0.0; 3] }
    }
}

/// The lights of a packed scene (the JS `LT` object): header words, `ldat` words, light-tree nodes, frames and the
/// material params for emissive triangles.
#[derive(Debug, Clone)]
pub struct Lights {
    header: Vec<u32>,
    d: Vec<u32>,
    materials: Vec<P>,
    pub count: usize,
    pub n_bounded: usize,
    pub env_index: i64,
    pub sun_index: i64,
    pub portals: usize,
    rec_off: usize,
    meta_off: usize,
    ies_off: usize,
    port_off: usize,
    p_env: f64,
    p_sun: f64,
    p_tree: f64,
    up: [f64; 3],
    zen: [f64; 3],
    env_i: f64,
    hor: [f64; 3],
    gnd: [f64; 3],
    kind: u32,
    mw: usize,
    mh: usize,
    map_off: usize,
    marg: usize,
    cond: usize,
    env_scale: f64,
    nodes: Vec<Node>,
    me1: [f64; 3],
    me2: [f64; 3],
    f1: Vec<f64>,
    f2: Vec<f64>,
    er_r: f64,
    er_c: [f64; 3],
}

impl Lights {
    /// `makeLights(pk, {P, emitted})`: `header` is the packed header's raw 32-bit words (128), `ldat` the light
    /// buffer's raw 32-bit words and `materials` the material params by index.
    pub fn new(header: &[u32], ldat: &[u32], materials: Vec<P>) -> Lights {
        let h = |i: usize| header.get(i).copied().unwrap_or(0);
        let hf = |i: usize| f32::from_bits(h(i)) as f64;
        let u = |i: usize| ldat.get(i).copied().unwrap_or(0);
        let f = |i: usize| f32::from_bits(u(i)) as f64;
        let count = h(5) as usize;
        let nb = h(hw("NBOUNDED")) as usize;
        let rec_off = h(hw("LREC_OFF")) as usize;
        let meta_off = h(hw("LMETA_OFF")) as usize;
        let tree_off = h(hw("TREE_OFF")) as usize;
        let ntree = h(hw("TREE_N")) as usize;
        let ies_off = h(hw("IES_OFF")) as usize;
        let nport = h(hw("PORTAL_N")) as usize;
        let port_off = h(hw("PORTAL_OFF")) as usize;
        let env_index = if h(11) == 0xffffffff { -1 } else { h(11) as i64 };
        let sun_index = if h(59) == 0xffffffff { -1 } else { h(59) as i64 };
        let p_env = hf(hw("P_ENV"));
        let p_sun = hf(hw("P_SUN"));
        let p_tree = hf(hw("P_TREE"));
        let up = [hf(8), hf(9), hf(10)];
        let zen = [hf(48), hf(49), hf(50)];
        let env_i = hf(51);
        let hor = [hf(52), hf(53), hf(54)];
        let gnd = [hf(56), hf(57), hf(58)];
        let kind = h(hw("ENV_KIND"));
        let mw = h(hw("MAP_W")) as usize;
        let mh = h(hw("MAP_H")) as usize;
        let map_off = h(hw("MAP_OFF")) as usize;
        let marg = h(hw("MARG_OFF")) as usize;
        let cond = h(hw("COND_OFF")) as usize;
        let rot = hf(hw("ENV_ROT"));
        let env_scale = hf(hw("ENV_SCALE"));
        // the light tree nodes from the ldat words (12 f32 words then child, flags)
        let mut nodes: Vec<Node> = Vec::with_capacity(ntree);
        for n in 0..ntree {
            let o = tree_off + n * 16;
            let w = |k: usize| f32::from_bits(u(o + k));
            nodes.push(Node {
                lo: [w(0), w(1), w(2)],
                power: w(3),
                hi: [w(4), w(5), w(6)],
                cos_o: w(7),
                axis: [w(8), w(9), w(10)],
                cos_e: w(11),
                child: u(o + 12),
                flags: u(o + 13),
            });
        }
        // the map's frame (θ from up, φ from e1 toward e2, turned by `rot`)
        let mut me1 = [0.0; 3];
        let mut me2 = [0.0; 3];
        basis_into(up, &mut me1, &mut me2);
        if truthy(rot) {
            let c = rot.jcos();
            let s = rot.jsin();
            for k in 0..3 {
                let a = me1[k] * c + me2[k] * s;
                let b = -me1[k] * s + me2[k] * c;
                me1[k] = a;
                me2[k] = b;
            }
        }
        // frames of the bounded lights, made once
        let mut f1 = vec![0.0; count * 3];
        let mut f2 = vec![0.0; count * 3];
        for i in 0..count {
            let k = f(rec_off + i * 16);
            let mut ax = if k == light_kind("SUN") {
                [f(rec_off + i * 16 + 4), f(rec_off + i * 16 + 5), f(rec_off + i * 16 + 6)]
            } else {
                [f(rec_off + i * 16 + 8), f(rec_off + i * 16 + 9), f(rec_off + i * 16 + 10)]
            };
            if !(hypot3(ax[0], ax[1], ax[2]) > 0.0) {
                ax[2] = 1.0;
            }
            let mut tq = [0.0; 3];
            let mut tb = [0.0; 3];
            basis_into(ax, &mut tq, &mut tb);
            f1[i * 3..i * 3 + 3].copy_from_slice(&tq);
            f2[i * 3..i * 3 + 3].copy_from_slice(&tb);
        }
        Lights {
            header: header.to_vec(),
            d: ldat.to_vec(),
            materials,
            count,
            n_bounded: nb,
            env_index,
            sun_index,
            portals: nport,
            rec_off,
            meta_off,
            ies_off,
            port_off,
            p_env,
            p_sun,
            p_tree,
            up,
            zen,
            env_i,
            hor,
            gnd,
            kind,
            mw,
            mh,
            map_off,
            marg,
            cond,
            env_scale,
            nodes,
            me1,
            me2,
            f1,
            f2,
            er_r: f32::from_bits(h(15)) as f64,
            er_c: [hf(12), hf(13), hf(14)],
        }
    }

    fn h(&self, i: usize) -> u32 {
        self.header.get(i).copied().unwrap_or(0)
    }
    fn hf(&self, i: usize) -> f64 {
        f32::from_bits(self.h(i)) as f64
    }
    fn df(&self, i: usize) -> f64 {
        f32::from_bits(self.d.get(i).copied().unwrap_or(0)) as f64
    }
    fn du(&self, i: usize) -> u32 {
        self.d.get(i).copied().unwrap_or(0)
    }
    /// The light record's float word `k` (f32 stored in `ldat`).
    pub fn rec(&self, i: usize, k: usize) -> f64 {
        self.df(self.rec_off + i * 16 + k)
    }

    // ---- the sky ----
    pub fn env_pixel(&self, d: [f64; 3]) -> [f64; 2] {
        let ct = min(1.0, max(-1.0, d[0] * self.up[0] + d[1] * self.up[1] + d[2] * self.up[2]));
        let mut phi = (d[0] * self.me2[0] + d[1] * self.me2[1] + d[2] * self.me2[2])
            .jatan2(d[0] * self.me1[0] + d[1] * self.me1[1] + d[2] * self.me1[2]);
        if phi < 0.0 {
            phi += 2.0 * PI;
        }
        [(phi / (2.0 * PI)) * self.mw as f64, (ct.jacos() / PI) * self.mh as f64]
    }
    pub fn env(&self, d: [f64; 3]) -> [f64; 3] {
        if self.kind == 1 {
            let [x, y] = self.env_pixel(d);
            let i = min(self.mw as f64 - 1.0, max(0.0, x.floor())) as usize;
            let j = min(self.mh as f64 - 1.0, max(0.0, y.floor())) as usize;
            let o = self.map_off + (j * self.mw + i) * 4;
            return [self.df(o) * self.env_scale, self.df(o + 1) * self.env_scale, self.df(o + 2) * self.env_scale];
        }
        let z = d[0] * self.up[0] + d[1] * self.up[1] + d[2] * self.up[2];
        let mut out = [0.0; 3];
        if z >= 0.0 {
            let f = z.jpow(0.6);
            for k in 0..3 {
                out[k] = (self.hor[k] + (self.zen[k] - self.hor[k]) * f) * self.env_i;
            }
        } else {
            let f = (-z).jpow(0.4);
            for k in 0..3 {
                out[k] = (self.hor[k] + (self.gnd[k] - self.hor[k]) * f) * self.env_i;
            }
        }
        out
    }
    fn find_cdf(&self, off: usize, n: usize, u: f64) -> usize {
        if n == 0 {
            return 0;
        }
        let mut lo = 0usize;
        let mut hi = n - 1;
        while lo < hi {
            let m = (lo + hi) >> 1;
            if self.df(off + m + 1) > u {
                hi = m;
            } else {
                lo = m + 1;
            }
        }
        lo
    }
    fn env_global_pdf(&self, d: [f64; 3]) -> f64 {
        if self.kind != 1 {
            return 1.0 / (4.0 * PI);
        }
        let [x, y] = self.env_pixel(d);
        let i = min(self.mw as f64 - 1.0, max(0.0, x.floor())) as usize;
        let j = min(self.mh as f64 - 1.0, max(0.0, y.floor())) as usize;
        let pj = self.df(self.marg + j + 1) - self.df(self.marg + j);
        let o = self.cond + j * (self.mw + 1);
        let pi = self.df(o + i + 1) - self.df(o + i);
        let st = ((PI * y) / self.mh as f64).jsin();
        if st > 0.0 { (pj * pi * self.mw as f64 * self.mh as f64) / (2.0 * PI * PI * st) } else { 0.0 }
    }
    fn env_global_sample(&self, u: f64, v: f64) -> [f64; 3] {
        if self.kind != 1 {
            let z = 1.0 - 2.0 * u;
            let r = max(0.0, 1.0 - z * z).sqrt();
            let ph = 2.0 * PI * v;
            return [r * ph.jcos(), r * ph.jsin(), z];
        }
        let j = self.find_cdf(self.marg, self.mh, u);
        let pj = self.df(self.marg + j + 1) - self.df(self.marg + j);
        let fy = if pj > 0.0 { (u - self.df(self.marg + j)) / pj } else { 0.5 };
        let o = self.cond + j * (self.mw + 1);
        let i = self.find_cdf(o, self.mw, v);
        let pi = self.df(o + i + 1) - self.df(o + i);
        let fx = if pi > 0.0 { (v - self.df(o + i)) / pi } else { 0.5 };
        let phi = (2.0 * PI * (i as f64 + fx)) / self.mw as f64;
        let th = (PI * (j as f64 + fy)) / self.mh as f64;
        let st = th.jsin();
        let ct = th.jcos();
        let cp = phi.jcos();
        let sp = phi.jsin();
        let mut out = [0.0; 3];
        for k in 0..3 {
            out[k] = self.me1[k] * cp * st + self.me2[k] * sp * st + self.up[k] * ct;
        }
        out
    }
    /// Portals: a ray from p along d through portal k → the solid-angle pdf of sampling that point by area.
    pub fn portal_pdf(&self, p: [f64; 3], d: [f64; 3]) -> f64 {
        let mut sum = 0.0;
        for k in 0..self.portals {
            let o = self.port_off + k * PORTAL_FLOATS as usize;
            let ax0 = self.df(o + 4);
            let ay0 = self.df(o + 5);
            let az0 = self.df(o + 6);
            let bx = self.df(o + 8);
            let by = self.df(o + 9);
            let bz = self.df(o + 10);
            let mut nx = ay0 * bz - az0 * by;
            let mut ny = az0 * bx - ax0 * bz;
            let mut nz = ax0 * by - ay0 * bx;
            let a = hypot3(nx, ny, nz);
            if !(a > 0.0) {
                continue;
            }
            nx /= a;
            ny /= a;
            nz /= a;
            let dn = d[0] * nx + d[1] * ny + d[2] * nz;
            if dn.abs() < 1e-9 {
                continue;
            }
            let t = ((self.df(o) - p[0]) * nx + (self.df(o + 1) - p[1]) * ny + (self.df(o + 2) - p[2]) * nz) / dn;
            if !(t > 0.0) {
                continue;
            }
            let q = [p[0] + d[0] * t - self.df(o), p[1] + d[1] * t - self.df(o + 1), p[2] + d[2] * t - self.df(o + 2)];
            let s = (q[0] * ax0 + q[1] * ay0 + q[2] * az0) / (ax0 * ax0 + ay0 * ay0 + az0 * az0);
            let qq = (q[0] * bx + q[1] * by + q[2] * bz) / (bx * bx + by * by + bz * bz);
            if s < 0.0 || s > 1.0 || qq < 0.0 || qq > 1.0 {
                continue;
            }
            sum += (t * t) / (a * dn.abs());
        }
        sum / self.portals as f64
    }
    pub fn env_pdf(&self, p: [f64; 3], d: [f64; 3]) -> f64 {
        if self.portals != 0 { 0.5 * self.env_global_pdf(d) + 0.5 * self.portal_pdf(p, d) } else { self.env_global_pdf(d) }
    }
    fn env_sample(&self, p: [f64; 3], u: f64, v: f64, u_rest: f64, ls: &mut LightSample) -> bool {
        if self.portals != 0 && u_rest < 0.5 {
            let k = (self.portals - 1).min(((u_rest / 0.5) * self.portals as f64).floor() as usize);
            let o = self.port_off + k * PORTAL_FLOATS as usize;
            let x = self.df(o) + self.df(o + 4) * u + self.df(o + 8) * v - p[0];
            let y = self.df(o + 1) + self.df(o + 5) * u + self.df(o + 9) * v - p[1];
            let z = self.df(o + 2) + self.df(o + 6) * u + self.df(o + 10) * v - p[2];
            let l = hypot3(x, y, z);
            if !(l > 0.0) {
                return false;
            }
            ls.wi = [x / l, y / l, z / l];
        } else {
            ls.wi = self.env_global_sample(u, v);
        }
        ls.l = self.env(ls.wi);
        ls.dist = INF;
        ls.pdf = self.env_pdf(p, ls.wi);
        ls.pdf > 0.0
    }

    // ---- picking ----
    /// Pick at point p with u: the sky, the sun or a light of the tree.
    pub fn pick(&self, p: [f64; 3], u: f64, pk: &mut Pick) {
        pk.i = -1;
        pk.prob = 0.0;
        if u < self.p_env && self.env_index >= 0 {
            pk.i = self.env_index;
            pk.prob = self.p_env;
            pk.u = u / self.p_env;
            return;
        }
        if u < self.p_env + self.p_sun && self.sun_index >= 0 {
            pk.i = self.sun_index;
            pk.prob = self.p_sun;
            pk.u = (u - self.p_env) / self.p_sun;
            return;
        }
        if !(self.p_tree > 0.0) || self.nodes.is_empty() {
            return;
        }
        let mut uu = min(0.99999994, (u - self.p_env - self.p_sun) / self.p_tree);
        let mut ni = 0usize;
        let mut prob = self.p_tree;
        if !(importance(&self.nodes, 0, p, None) > 0.0) {
            return;
        }
        loop {
            let node = &self.nodes[ni];
            if node.flags & 1 != 0 {
                pk.i = node.child as i64;
                pk.prob = prob;
                pk.u = uu;
                return;
            }
            let c = node.child as usize;
            let il = importance(&self.nodes, c, p, None);
            let ir = importance(&self.nodes, c + 1, p, None);
            if !(il + ir > 0.0) {
                return;
            }
            let pl = il / (il + ir);
            if uu < pl {
                uu /= pl;
                ni = c;
                prob *= pl;
            } else {
                uu = (uu - pl) / (1.0 - pl);
                ni = c + 1;
                prob *= 1.0 - pl;
            }
            uu = min(uu, 0.99999994);
        }
    }
    /// The pick probability of light i at p.
    pub fn pick_prob(&self, i: i64, p: [f64; 3]) -> f64 {
        if i == self.env_index {
            return self.p_env;
        }
        if i == self.sun_index {
            return self.p_sun;
        }
        if i < 0 || i as usize >= self.n_bounded || self.nodes.is_empty() {
            return 0.0;
        }
        if !(importance(&self.nodes, 0, p, None) > 0.0) {
            return 0.0;
        }
        let iu = i as usize;
        let bits = self.du(self.meta_off + iu * 4);
        let depth = self.du(self.meta_off + iu * 4 + 1);
        let mut ni = 0usize;
        let mut prob = self.p_tree;
        for k in 0..depth {
            let c = self.nodes[ni].child;
            let il = importance(&self.nodes, c as usize, p, None);
            let ir = importance(&self.nodes, c as usize + 1, p, None);
            if !(il + ir > 0.0) {
                return 0.0;
            }
            let right = ((bits >> k) & 1) != 0;
            prob *= if right { ir / (il + ir) } else { il / (il + ir) };
            ni = c as usize + usize::from(right);
        }
        prob
    }

    // ---- one light ----
    fn spot_fall(&self, i: usize, dx: f64, dy: f64, dz: f64) -> f64 {
        let c = self.rec(i, 8) * dx + self.rec(i, 9) * dy + self.rec(i, 10) * dz;
        let c0 = self.rec(i, 11);
        let c1 = (c0.jacos() * (1.0 - self.rec(i, 15))).jcos();
        if c <= c0 {
            return 0.0;
        }
        if c >= c1 {
            return 1.0;
        }
        let x = (c - c0) / (c1 - c0);
        x * x * (3.0 - 2.0 * x)
    }
    /// The IES multiplier of light i toward (dx, dy, dz) (from the lamp to the point), 1 without a profile.
    fn ies_mul(&self, i: usize, dx: f64, dy: f64, dz: f64) -> f64 {
        let g = self.du(self.meta_off + i * 4 + 2);
        if g == 0xffffffff {
            return 1.0;
        }
        let nt = IES_THETA as usize;
        let np = IES_PHI as usize;
        let o = self.ies_off + g as usize * nt * np;
        let grid: Vec<f32> = (0..nt * np).map(|k| f32::from_bits(self.du(o + k))).collect();
        let a1 = [self.f1[i * 3], self.f1[i * 3 + 1], self.f1[i * 3 + 2]];
        let a2 = [self.f2[i * 3], self.f2[i * 3 + 1], self.f2[i * 3 + 2]];
        let cos_t = self.rec(i, 8) * dx + self.rec(i, 9) * dy + self.rec(i, 10) * dz;
        let phi = (a2[0] * dx + a2[1] * dy + a2[2] * dz).jatan2(a1[0] * dx + a1[1] * dy + a1[2] * dz);
        grid_lookup(&grid, nt, np, cos_t, phi)
    }
    /// Sample light i at p: writes LS and returns whether a sample was produced.
    pub fn sample(&self, i: usize, p: [f64; 3], u: f64, v: f64, u_rest: f64, ls: &mut LightSample) -> bool {
        let k = self.rec(i, 0);
        if k == light_kind("ENV") {
            return self.env_sample(p, u, v, u_rest, ls);
        }
        if k == light_kind("SUN") {
            let omc = 1.0 - self.rec(i, 7);
            let ct = 1.0 - u * omc;
            let st = max(0.0, 1.0 - ct * ct).sqrt();
            let ph = 2.0 * PI * v;
            let cp = ph.jcos();
            let sp = ph.jsin();
            let o = i * 3;
            for c in 0..3 {
                ls.wi[c] = self.rec(i, 4 + c) * ct + (self.f1[o + c] * cp + self.f2[o + c] * sp) * st;
            }
            let omega = 2.0 * PI * omc;
            for c in 0..3 {
                ls.l[c] = self.rec(i, 12 + c) / omega;
            }
            ls.dist = INF;
            ls.pdf = 1.0 / omega;
            return true;
        }
        if k == light_kind("AREA") || k == light_kind("DISC") || k == light_kind("TRI") || k == light_kind("TRI2") {
            let (qx, qy, qz, nx, ny, nz, a): (f64, f64, f64, f64, f64, f64, f64);
            if k == light_kind("TRI") || k == light_kind("TRI2") {
                let su = u.sqrt();
                let b1 = 1.0 - su;
                let b2 = v * su;
                let (e1x, e1y, e1z) = (self.rec(i, 8), self.rec(i, 9), self.rec(i, 10));
                let (e2x, e2y, e2z) = (self.rec(i, 1), self.rec(i, 2), self.rec(i, 3));
                qx = self.rec(i, 4) + e1x * b1 + e2x * b2;
                qy = self.rec(i, 5) + e1y * b1 + e2y * b2;
                qz = self.rec(i, 6) + e1z * b1 + e2z * b2;
                let mut x = e1y * e2z - e1z * e2y;
                let mut y = e1z * e2x - e1x * e2z;
                let mut z = e1x * e2y - e1y * e2x;
                let l = hypot3(x, y, z);
                x /= l;
                y /= l;
                z /= l;
                nx = x;
                ny = y;
                nz = z;
                a = self.rec(i, 7);
            } else {
                let o = i * 3;
                nx = self.rec(i, 8);
                ny = self.rec(i, 9);
                nz = self.rec(i, 10);
                let (aa, bb);
                if k == light_kind("AREA") {
                    aa = (u - 0.5) * self.rec(i, 7);
                    bb = (v - 0.5) * self.rec(i, 11);
                    a = self.rec(i, 7) * self.rec(i, 11);
                } else {
                    let r = self.rec(i, 7) * u.sqrt();
                    let ph = 2.0 * PI * v;
                    aa = r * ph.jcos();
                    bb = r * ph.jsin();
                    a = PI * self.rec(i, 7) * self.rec(i, 7);
                }
                qx = self.rec(i, 4) + self.f1[o] * aa + self.f2[o] * bb;
                qy = self.rec(i, 5) + self.f1[o + 1] * aa + self.f2[o + 1] * bb;
                qz = self.rec(i, 6) + self.f1[o + 2] * aa + self.f2[o + 2] * bb;
            }
            let mut dx = qx - p[0];
            let mut dy = qy - p[1];
            let mut dz = qz - p[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            let d = d2.sqrt();
            if !(d > 0.0) {
                return false;
            }
            dx /= d;
            dy /= d;
            dz /= d;
            let mut cl = -(dx * nx + dy * ny + dz * nz);
            if k == light_kind("TRI2") {
                cl = cl.abs();
            }
            if cl <= 0.0 {
                return false;
            }
            ls.wi = [dx, dy, dz];
            ls.dist = d;
            ls.pdf = d2 / (a * cl);
            if k == light_kind("TRI") || k == light_kind("TRI2") {
                let mi = self.rec(i, 11) as usize;
                let pp = self.materials.get(mi).cloned().unwrap_or_default();
                let em = emitted(&pp, cl, LIGHT_SCALE);
                ls.l = em;
            } else {
                ls.l = [self.rec(i, 12), self.rec(i, 13), self.rec(i, 14)];
            }
            return true;
        }
        // point / spot: the cone the sphere subtends
        let r = self.rec(i, 7);
        let mut tx = self.rec(i, 4) - p[0];
        let mut ty = self.rec(i, 5) - p[1];
        let mut tz = self.rec(i, 6) - p[2];
        let d2 = tx * tx + ty * ty + tz * tz;
        let d = d2.sqrt();
        if d <= r {
            return false;
        }
        tx /= d;
        ty /= d;
        tz /= d;
        let s2 = (r * r) / d2;
        let cm = max(0.0, 1.0 - s2).sqrt();
        let omc = s2 / (1.0 + cm);
        let ct = 1.0 - u * omc;
        let st = max(0.0, 1.0 - ct * ct).sqrt();
        let ph = 2.0 * PI * v;
        let cp = ph.jcos();
        let sp = ph.jsin();
        let tq = [tx, ty, tz];
        let mut ax = [0.0; 3];
        let mut tb = [0.0; 3];
        basis_into(tq, &mut ax, &mut tb);
        for c in 0..3 {
            ls.wi[c] = tq[c] * ct + (ax[c] * cp + tb[c] * sp) * st;
        }
        let b = d * ct;
        let disc = r * r - (d2 - b * b);
        ls.dist = b - max(0.0, disc).sqrt();
        let f = (if k == light_kind("SPOT") { self.spot_fall(i, -tx, -ty, -tz) } else { 1.0 }) * self.ies_mul(i, -tx, -ty, -tz);
        if f <= 0.0 {
            return false;
        }
        for c in 0..3 {
            ls.l[c] = self.rec(i, 12 + c) * f;
        }
        ls.pdf = 1.0 / (2.0 * PI * omc);
        true
    }
    /// The solid-angle pdf of light i toward wi at distance dist.
    pub fn pdf(&self, i: usize, p: [f64; 3], wi: [f64; 3], dist: f64) -> f64 {
        let k = self.rec(i, 0);
        if k == light_kind("ENV") {
            return self.env_pdf(p, wi);
        }
        if k == light_kind("SUN") {
            return 1.0 / (2.0 * PI * (1.0 - self.rec(i, 7)));
        }
        if k == light_kind("AREA") || k == light_kind("DISC") {
            let cl = -(wi[0] * self.rec(i, 8) + wi[1] * self.rec(i, 9) + wi[2] * self.rec(i, 10));
            let a = if k == light_kind("AREA") { self.rec(i, 7) * self.rec(i, 11) } else { PI * self.rec(i, 7) * self.rec(i, 7) };
            return if cl > 0.0 { (dist * dist) / (a * cl) } else { 0.0 };
        }
        if k == light_kind("TRI") || k == light_kind("TRI2") {
            let (e1x, e1y, e1z) = (self.rec(i, 8), self.rec(i, 9), self.rec(i, 10));
            let (e2x, e2y, e2z) = (self.rec(i, 1), self.rec(i, 2), self.rec(i, 3));
            let mut nx = e1y * e2z - e1z * e2y;
            let mut ny = e1z * e2x - e1x * e2z;
            let mut nz = e1x * e2y - e1y * e2x;
            let l = hypot3(nx, ny, nz);
            nx /= l;
            ny /= l;
            nz /= l;
            let mut cl = -(wi[0] * nx + wi[1] * ny + wi[2] * nz);
            if k == light_kind("TRI2") {
                cl = cl.abs();
            }
            return if cl > 0.0 { (dist * dist) / (self.rec(i, 7) * cl) } else { 0.0 };
        }
        let r = self.rec(i, 7);
        let (dx, dy, dz) = (self.rec(i, 4) - p[0], self.rec(i, 5) - p[1], self.rec(i, 6) - p[2]);
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 <= r * r {
            return 0.0;
        }
        let s2 = (r * r) / d2;
        let omc = s2 / (1.0 + max(0.0, 1.0 - s2).sqrt());
        1.0 / (2.0 * PI * omc)
    }
    /// The nearest lamp shape a ray meets (sphere, rectangle and disc lamps; triangles are geometry).
    pub fn lamp_hit(&self, ro: [f64; 3], rd: [f64; 3], tmax: f64, lh: &mut LampHit) -> bool {
        lh.i = -1;
        lh.t = tmax;
        if self.nodes.is_empty() {
            return false;
        }
        let ix = 1.0 / or(rd[0], 1e-30);
        let iy = 1.0 / or(rd[1], 1e-30);
        let iz = 1.0 / or(rd[2], 1e-30);
        let mut stack = [0usize; 64];
        let mut sp = 0usize;
        stack[sp] = 0;
        sp += 1;
        while sp > 0 {
            sp -= 1;
            let ni = stack[sp];
            let nf = |k: usize| self.nodes[ni].floats()[k];
            let mut t0 = (nf(0) - ro[0]) * ix;
            let mut t1 = (nf(4) - ro[0]) * ix;
            let mut lo = min(t0, t1);
            let mut hi = max(t0, t1);
            t0 = (nf(1) - ro[1]) * iy;
            t1 = (nf(5) - ro[1]) * iy;
            lo = max(lo, min(t0, t1));
            hi = min(hi, max(t0, t1));
            t0 = (nf(2) - ro[2]) * iz;
            t1 = (nf(6) - ro[2]) * iz;
            lo = max(lo, min(t0, t1));
            hi = min(hi, max(t0, t1));
            if !(hi >= max(lo, 0.0) && lo < lh.t) {
                continue;
            }
            let node = &self.nodes[ni];
            if node.flags & 1 == 0 {
                if sp < 63 {
                    stack[sp] = node.child as usize;
                    sp += 1;
                    stack[sp] = node.child as usize + 1;
                    sp += 1;
                }
                continue;
            }
            let i = node.child as usize;
            let k = self.rec(i, 0);
            if k == light_kind("POINT") || k == light_kind("SPOT") {
                let r = self.rec(i, 7);
                let ox = ro[0] - self.rec(i, 4);
                let oy = ro[1] - self.rec(i, 5);
                let oz = ro[2] - self.rec(i, 6);
                let b = ox * rd[0] + oy * rd[1] + oz * rd[2];
                let c = ox * ox + oy * oy + oz * oz - r * r;
                let disc = b * b - c;
                if disc < 0.0 || c <= 0.0 {
                    continue;
                }
                let t = -b - disc.sqrt();
                if t > 0.0 && t < lh.t {
                    let f = (if k == light_kind("SPOT") { self.spot_fall(i, -rd[0], -rd[1], -rd[2]) } else { 1.0 })
                        * self.ies_mul(i, -rd[0], -rd[1], -rd[2]);
                    lh.i = i as i64;
                    lh.t = t;
                    for c2 in 0..3 {
                        lh.l[c2] = self.rec(i, 12 + c2) * f;
                    }
                }
            } else if k == light_kind("AREA") || k == light_kind("DISC") {
                let (nx, ny, nz) = (self.rec(i, 8), self.rec(i, 9), self.rec(i, 10));
                let nd = rd[0] * nx + rd[1] * ny + rd[2] * nz;
                if nd >= 0.0 {
                    continue; // one-sided: seen from the front only
                }
                let t = ((self.rec(i, 4) - ro[0]) * nx + (self.rec(i, 5) - ro[1]) * ny + (self.rec(i, 6) - ro[2]) * nz) / nd;
                if !(t > 0.0 && t < lh.t) {
                    continue;
                }
                let qx = ro[0] + rd[0] * t - self.rec(i, 4);
                let qy = ro[1] + rd[1] * t - self.rec(i, 5);
                let qz = ro[2] + rd[2] * t - self.rec(i, 6);
                let oo = i * 3;
                let a = qx * self.f1[oo] + qy * self.f1[oo + 1] + qz * self.f1[oo + 2];
                let b = qx * self.f2[oo] + qy * self.f2[oo + 1] + qz * self.f2[oo + 2];
                let outside = if k == light_kind("AREA") {
                    a.abs() > self.rec(i, 7) / 2.0 || b.abs() > self.rec(i, 11) / 2.0
                } else {
                    a * a + b * b > self.rec(i, 7) * self.rec(i, 7)
                };
                if outside {
                    continue;
                }
                lh.i = i as i64;
                lh.t = t;
                lh.l = [self.rec(i, 12), self.rec(i, 13), self.rec(i, 14)];
            }
        }
        lh.i >= 0
    }
    /// The direction factor of a sphere lamp toward (dx, dy, dz) from it (spot cone × IES profile; 1 for others).
    pub fn factor(&self, i: usize, dx: f64, dy: f64, dz: f64) -> f64 {
        let k = self.rec(i, 0);
        if k == light_kind("POINT") || k == light_kind("SPOT") {
            (if k == light_kind("SPOT") { self.spot_fall(i, dx, dy, dz) } else { 1.0 }) * self.ies_mul(i, dx, dy, dz)
        } else {
            1.0
        }
    }
    /// RN.7 (caustics by light tracing): a particle leaving light i — E = {pos, dir, n, alpha}.
    pub fn emit(&self, i: usize, u1: f64, u2: f64, u3: f64, u4: f64, e: &mut Emission) -> bool {
        let k = self.rec(i, 0);
        let o = i * 3;
        if k == light_kind("SUN") {
            let omc = 1.0 - self.rec(i, 7);
            let ct = 1.0 - u3 * omc;
            let st = max(0.0, 1.0 - ct * ct).sqrt();
            let ph = 2.0 * PI * u4;
            let (cp, sp) = (ph.jcos(), ph.jsin());
            let rd = 1.05 * self.er_r;
            let r = rd * u1.sqrt();
            let a = 2.0 * PI * u2;
            let (ca, sa) = (a.jcos(), a.jsin());
            for c in 0..3 {
                let w = self.rec(i, 4 + c) * ct + (self.f1[o + c] * cp + self.f2[o + c] * sp) * st;
                e.dir[c] = -w;
                e.pos[c] = self.er_c[c] + self.rec(i, 4 + c) * rd + (self.f1[o + c] * ca + self.f2[o + c] * sa) * r;
                e.alpha[c] = self.rec(i, 12 + c) * PI * rd * rd * ct;
            }
            e.n = None;
            return true;
        }
        if k == light_kind("POINT") || k == light_kind("SPOT") {
            let spot = k == light_kind("SPOT");
            let omc = if spot { 1.0 - self.rec(i, 11) } else { 2.0 };
            let omega = if spot { 2.0 * PI * omc } else { 4.0 * PI };
            let ct = if spot { 1.0 - u3 * omc } else { 1.0 - 2.0 * u3 };
            let st = max(0.0, 1.0 - ct * ct).sqrt();
            let ph = 2.0 * PI * u4;
            let (cp, sp) = (ph.jcos(), ph.jsin());
            for c in 0..3 {
                e.dir[c] = self.rec(i, 8 + c) * ct + (self.f1[o + c] * cp + self.f2[o + c] * sp) * st;
                e.pos[c] = self.rec(i, 4 + c);
            }
            let f = self.factor(i, e.dir[0], e.dir[1], e.dir[2]);
            if !(f > 0.0) {
                return false;
            }
            let r = self.rec(i, 7);
            let w = PI * r * r * f * omega;
            for c in 0..3 {
                e.alpha[c] = self.rec(i, 12 + c) * w;
            }
            e.n = None;
            return true;
        }
        // surfaces: a point, then a cosine-weighted direction about the emitting side
        let (a, nx, ny, nz);
        let mut side = 1.0;
        let mut uu = u3;
        if k == light_kind("TRI") || k == light_kind("TRI2") {
            let su = u1.sqrt();
            let b1 = 1.0 - su;
            let b2 = u2 * su;
            let (e1x, e1y, e1z) = (self.rec(i, 8), self.rec(i, 9), self.rec(i, 10));
            let (e2x, e2y, e2z) = (self.rec(i, 1), self.rec(i, 2), self.rec(i, 3));
            e.pos[0] = self.rec(i, 4) + e1x * b1 + e2x * b2;
            e.pos[1] = self.rec(i, 5) + e1y * b1 + e2y * b2;
            e.pos[2] = self.rec(i, 6) + e1z * b1 + e2z * b2;
            let mut x = e1y * e2z - e1z * e2y;
            let mut y = e1z * e2x - e1x * e2z;
            let mut z = e1x * e2y - e1y * e2x;
            let l = hypot3(x, y, z);
            x /= l;
            y /= l;
            z /= l;
            nx = x;
            ny = y;
            nz = z;
            a = self.rec(i, 7);
            if k == light_kind("TRI2") {
                if u3 < 0.5 {
                    uu = u3 * 2.0;
                } else {
                    uu = (u3 - 0.5) * 2.0;
                    side = -1.0;
                }
            }
        } else if k == light_kind("AREA") || k == light_kind("DISC") {
            nx = self.rec(i, 8);
            ny = self.rec(i, 9);
            nz = self.rec(i, 10);
            let (aa, bb);
            if k == light_kind("AREA") {
                aa = (u1 - 0.5) * self.rec(i, 7);
                bb = (u2 - 0.5) * self.rec(i, 11);
                a = self.rec(i, 7) * self.rec(i, 11);
            } else {
                let r = self.rec(i, 7) * u1.sqrt();
                let ph = 2.0 * PI * u2;
                aa = r * ph.jcos();
                bb = r * ph.jsin();
                a = PI * self.rec(i, 7) * self.rec(i, 7);
            }
            for c in 0..3 {
                e.pos[c] = self.rec(i, 4 + c) + self.f1[o + c] * aa + self.f2[o + c] * bb;
            }
        } else {
            return false;
        }
        let (nx, ny, nz) = (nx * side, ny * side, nz * side);
        let tq = [nx, ny, nz];
        let mut ax = [0.0; 3];
        let mut tb = [0.0; 3];
        basis_into(tq, &mut ax, &mut tb);
        let r = uu.sqrt();
        let ph = 2.0 * PI * u4;
        let z = max(0.0, 1.0 - uu).sqrt();
        for c in 0..3 {
            e.dir[c] = ax[c] * r * ph.jcos() + tb[c] * r * ph.jsin() + tq[c] * z;
        }
        e.n = Some([nx, ny, nz]);
        if k == light_kind("TRI") || k == light_kind("TRI2") {
            let mi = self.rec(i, 11) as usize;
            let pp = self.materials.get(mi).cloned().unwrap_or_default();
            let em = emitted(&pp, max(1e-4, z), LIGHT_SCALE);
            let m = if k == light_kind("TRI2") { 2.0 } else { 1.0 };
            for c in 0..3 {
                e.alpha[c] = em[c] * PI * a * m;
            }
        } else {
            for c in 0..3 {
                e.alpha[c] = self.rec(i, 12 + c) * PI * a;
            }
        }
        true
    }
    /// RN.6: a light's group (light mixing): the meta block's word 3.
    pub fn group_of(&self, i: i64) -> u32 {
        if i >= 0 && (i as usize) < self.count { self.du(self.meta_off + i as usize * 4 + 3) } else { 0 }
    }
    /// The header word `i` as written (u32 view).
    pub fn header_word(&self, i: usize) -> u32 {
        self.h(i)
    }
    /// The header word `i` as a float (f32 view).
    pub fn header_float(&self, i: usize) -> f64 {
        self.hf(i)
    }
}
