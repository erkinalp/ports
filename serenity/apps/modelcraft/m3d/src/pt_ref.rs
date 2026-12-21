//! render/pt-ref.js — the JS reference path tracer (0.7 RN.1): RENDER-SPEC's estimator, pixel by pixel, in doubles.
//! Ported from `modelcraft-v0.14.0/app/render/pt-ref.js`: makeTracer (trace, transmit, shading points with box/triplanar
//! textures and normal maps, matAt, radiance with NEE + BSDF sampling and MIS, Russian roulette, thin sheets, cut-outs,
//! Beer–Lambert, dispersion, render elements and light groups, media event/transmit and phase sampling, caustics by
//! light tracing) and toBytes.

use std::f64::consts::PI;

use crate::bvh_core::{TriHit, intersect_tri};
use crate::bvh_scene::{Scene, scene_from_v2, scene_hit};
use crate::bvh_wide::{Ray, new_stack, traverse_wide};
use crate::js::{max, min, or};
use crate::jsmath::JsMath;
use crate::pt_bsdf::{P, emitted, eval_bsdf, params, sample_bsdf};
use crate::pt_camera::camera_ray;
use crate::pt_caustic::{Caustic, ConnectOut, PickOut, read_caustic};
use crate::pt_ggx::{aniso_alphas, fr_dielectric};
use crate::pt_lights::{Emission, LampHit, LightSample, Lights, Pick};
use crate::pt_sampler::sample;
use crate::pt_spec::{
    DIMS, ELEMENT_COUNT, GROUND_OBJ, HW, LIGHT_SCALE, MIN_ALPHA, REC709_TO_AP1, RR_START, TEX_SIZE, TEXPROJ_DIM0, display_pixel, hash4,
    srgb_to_linear,
};
use crate::pt_volume::{
    CAUSTIC_FLAG, DIM0 as VOL_DIM0, EventOut, Media, SHADOW_DIM0 as VOL_SHADOW_DIM0, STRIDE as VOL_STRIDE, VolBlock, hg_phase,
    hg_sample_cos,
};

const INF: f64 = 1e30;

fn hw(name: &str) -> usize {
    HW.iter().find(|(k, _)| *k == name).map(|(_, v)| *v as usize).unwrap_or(0)
}
fn dim(name: &str) -> i64 {
    DIMS.iter().find(|(k, _)| *k == name).map(|(_, v)| *v).unwrap_or(0)
}
fn cat_diffuse() -> i64 {
    1
}
fn cat_specular() -> i64 {
    2
}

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
    let l = or(crate::js::hypot3(x, y, z), 1.0);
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
fn mis(a: f64, b: f64) -> f64 {
    (a * a) / (a * a + b * b)
}

/// The packed scene buffers pt-ref reads (pt-pack.js packScene's views).
#[derive(Debug, Clone)]
pub struct PackedRef {
    pub header: Vec<u32>,
    pub tris: Vec<f32>,
    pub attrs: Vec<f32>,
    pub mats: Vec<f32>,
    pub textures: Vec<u8>,
    pub nodes: Vec<u32>,
    pub ldat: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HitOut {
    pub t: f64,
    pub slot: i64,
    pub inst: i64,
    pub u: f64,
    pub v: f64,
}
#[derive(Debug, Clone, Copy)]
struct Surface {
    p: [f64; 3],
    ng: [f64; 3],
    ns: [f64; 3],
    uv: [f64; 2],
    mat: usize,
    light: i64,
}

/// Render options (`render({spp, s0, accum, aux, x0, y0, x1, y1, active})`).
#[derive(Debug, Clone, Copy)]
pub struct RenderOpts {
    pub spp: i64,
    pub s0: i64,
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}
impl Default for RenderOpts {
    fn default() -> RenderOpts {
        RenderOpts { spp: 1, s0: 0, x0: 0, y0: 0, x1: 0, y1: 0 }
    }
}

/// The path tracer (the JS `T` object).
pub struct Tracer {
    header: Vec<u32>,
    tris: Vec<f32>,
    attrs: Vec<f32>,
    mats: Vec<f64>,
    textures: Vec<u8>,
    mask: Vec<u8>,
    scene: Scene,
    pub w: usize,
    pub h: usize,
    n_tri: usize,
    n_lights: usize,
    max_b: i64,
    pub r_radius: f64,
    p: Vec<P>,
    smooth: Vec<bool>,
    p_t: P,
    lt: Lights,
    env_index: i64,
    sun_index: i64,
    sun: Option<[f64; 4]>,
    media: Option<Media>,
    cb: Option<Caustic>,
    n_g: usize,
    n_e: usize,
    stride: usize,
    glow_group: i64,
    lit: bool,
    // per-sample state
    ax: Vec<f64>,
    f3: [[f64; 9]; 3],
    ratio: [f64; 3],
    l: [f64; 3],
    beta: [f64; 3],
    prev_p: [f64; 3],
    prev_pdf: f64,
    delta: bool,
    scat: i64,
    cat: i64,
    recorded: bool,
    travelled: f64,
    saw_nd: bool,
    spec_before: bool,
    chan: i64,
    cur_pix: usize,
    ro: [f64; 3],
    rd: [f64; 3],
    wo: [f64; 3],
    wo_l: [f64; 3],
    wi_l: [f64; 3],
    nd: [f64; 3],
    n: [f64; 3],
    tb: [f64; 3],
    bb: [f64; 3],
    xp: [f64; 3],
    pm: [f64; 3],
    gm: [f64; 3],
    dpu: [f64; 3],
    dpv: [f64; 3],
    tw: [f64; 3],
    bw: [f64; 3],
    mv: EventOut,
    lh: LampHit,
    texel: [f64; 4],
    up_ax: usize,
    pub suppressed: Option<Vec<f64>>,
    // light tracing scratch
    lbeta: [f64; 3],
    lro: [f64; 3],
    lrd: [f64; 3],
    lso: [f64; 3],
    lkx: i64,
    lky: i64,
    lsi: i64,
}

impl Tracer {
    /// `makeTracer(pk, {mask, caustics, measure})`.
    pub fn new(pk: &PackedRef, mask: &[u8], caustics: bool, measure: bool) -> Tracer {
        let h = |i: usize| pk.header.get(i).copied().unwrap_or(0);
        let hf = |i: usize| f32::from_bits(h(i)) as f64;
        let w = h(60) as usize;
        let hh = h(61) as usize;
        let n_tri = h(2) as usize;
        let n_lights = h(5) as usize;
        let n_mats = h(4) as usize;
        let max_b = hf(55) as i64;
        let up = [hf(8), hf(9), hf(10)];
        let r_radius = hf(15);
        let mats: Vec<f64> = pk.mats.iter().map(|x| *x as f64).collect();
        let p: Vec<P> = (0..n_mats).map(|i| params(&mats, i * 80, None)).collect();
        let smooth: Vec<bool> = p
            .iter()
            .map(|pp| {
                let r = if pp.coat > 0.0 {
                    pp.rough + (min(1.0, (pp.rough.powi(4) + 2.0 * pp.coat_rough.powi(4)).jpow(0.25)) - pp.rough) * pp.coat
                } else {
                    pp.rough
                };
                let a = aniso_alphas(r, pp.aniso);
                max(a[0], a[1]) < MIN_ALPHA
            })
            .collect();
        let p_t = params(&mats, 0, None);
        let ldat_words: Vec<u32> = pk.ldat.iter().map(|x| x.to_bits()).collect();
        let lt = Lights::new(&pk.header, &ldat_words, p.clone());
        let env_index = lt.env_index;
        let sun_index = lt.sun_index;
        let sun = if sun_index >= 0 {
            let o = h(hw("LREC_OFF")) as usize + sun_index as usize * 16;
            Some([pk.ldat[o + 4] as f64, pk.ldat[o + 5] as f64, pk.ldat[o + 6] as f64, pk.ldat[o + 7] as f64])
        } else {
            None
        };
        let vol_off = h(hw("VOL_OFF")) as usize;
        let vb = VolBlock { words: ldat_words.clone() };
        let media = if vol_off != 0 { Media::new(&vb, vol_off) } else { None };
        let cb = if caustics && vol_off != 0 && (vb.words.get(vol_off + 1).copied().unwrap_or(0) & CAUSTIC_FLAG) != 0 {
            let c = vol_off + vb.get_u32(vol_off + 11) as usize;
            Some(read_caustic(&vb, c, w, hh))
        } else {
            None
        };
        let scene = scene_from_v2(&pk.nodes, &pk.tris, [h(3), h(62), h(63)]);
        let n_g = h(hw("GROUPS")) as usize;
        let n_e = h(hw("ELEMENTS")) as usize;
        let stride = n_g + n_e;
        let glow_group = h(hw("GLOW_GROUP")) as i64;
        let lit = n_e >= ELEMENT_COUNT as usize;
        let up_ax = if up[1].abs() > up[0].abs() {
            if up[2].abs() > up[1].abs() { 2 } else { 1 }
        } else if up[2].abs() > up[0].abs() {
            2
        } else {
            0
        };
        Tracer {
            header: pk.header.clone(),
            tris: pk.tris.clone(),
            attrs: pk.attrs.clone(),
            mats,
            textures: pk.textures.clone(),
            mask: mask.to_vec(),
            scene,
            w,
            h: hh,
            n_tri,
            n_lights,
            max_b,
            r_radius,
            p,
            smooth,
            p_t,
            lt,
            env_index,
            sun_index,
            sun,
            media,
            cb,
            n_g,
            n_e,
            stride,
            glow_group,
            lit,
            ax: vec![0.0; stride.max(1) * 4],
            f3: [[0.0; 9]; 3],
            ratio: [1.0; 3],
            l: [0.0; 3],
            beta: [1.0; 3],
            prev_p: [0.0; 3],
            prev_pdf: 0.0,
            delta: true,
            scat: 0,
            cat: 0,
            recorded: false,
            travelled: 0.0,
            saw_nd: false,
            spec_before: false,
            chan: 0,
            cur_pix: 0,
            ro: [0.0; 3],
            rd: [0.0; 3],
            wo: [0.0; 3],
            wo_l: [0.0; 3],
            wi_l: [0.0; 3],
            nd: [0.0; 3],
            n: [0.0; 3],
            tb: [0.0; 3],
            bb: [0.0; 3],
            xp: [0.0; 3],
            pm: [0.0; 3],
            gm: [0.0; 3],
            dpu: [0.0; 3],
            dpv: [0.0; 3],
            tw: [0.0; 3],
            bw: [0.0; 3],
            mv: EventOut::default(),
            lh: LampHit::default(),
            texel: [0.0; 4],
            up_ax,
            suppressed: if measure { Some(vec![0.0; w * hh * 3]) } else { None },
            lbeta: [1.0; 3],
            lro: [0.0; 3],
            lrd: [0.0; 3],
            lso: [0.0; 3],
            lkx: 0,
            lky: 0,
            lsi: 0,
        }
    }

    fn hf(&self, i: usize) -> f64 {
        f32::from_bits(self.header.get(i).copied().unwrap_or(0)) as f64
    }
    fn hu(&self, i: usize) -> u32 {
        self.header.get(i).copied().unwrap_or(0)
    }
    fn inst_word(&self, i: usize) -> u32 {
        match &self.scene.inst {
            Some(v) => v[i].to_bits(),
            None => 0,
        }
    }
    fn mat_of(&self, slot: usize, inst_slot: i64) -> usize {
        if inst_slot >= 0 {
            let k = inst_slot as usize * 16;
            let m = self.inst_word(k + 15);
            if m != 0xffffffff {
                return m as usize;
            }
        }
        self.tris[slot * 12 + 3].to_bits() as usize
    }

    // ---- rays against the scene ----
    /// `trace(ro, rd, tmax, out)`: closest hit.
    pub fn trace(&self, ro: [f64; 3], rd: [f64; 3], tmax: f64, out: &mut HitOut) -> bool {
        if self.n_tri == 0 {
            return false;
        }
        let mut sh = crate::bvh_scene::SceneHit::default();
        if !scene_hit(&self.scene, ro, rd, tmax, &mut sh) {
            return false;
        }
        out.t = sh.t;
        out.slot = sh.slot;
        out.inst = if sh.inst_slot >= 0 { sh.inst_slot } else { -1 };
        out.u = sh.u;
        out.v = sh.v;
        true
    }

    /// `transmit(ro, rd, tmax, att)`: can a shadow ray get through?
    pub fn transmit(&mut self, ro: [f64; 3], rd: [f64; 3], tmax: f64, att: &mut [f64; 3]) -> bool {
        if self.n_tri == 0 {
            return true;
        }
        let tris = &self.tris;
        let p = &self.p;
        let smooth = &self.smooth;
        let inst = &self.scene.inst;
        let nodes = &self.scene.nodes;
        let mat_of = |slot: usize, inst_slot: i64| -> usize {
            if inst_slot >= 0 {
                if let Some(iv) = inst {
                    let k = inst_slot as usize * 16;
                    let m = iv[k + 15].to_bits();
                    if m != 0xffffffff {
                        return m as usize;
                    }
                }
            }
            tris[slot * 12 + 3].to_bits() as usize
        };
        let t_inst = std::cell::Cell::new(-1i64);
        let mut sheet_leaf = |first: usize, count: usize, ray: &Ray, best: f64| -> f64 {
            for s in first..first + count {
                let mut tq = TriHit::default();
                if !intersect_tri(tris, s, ray.ox, ray.oy, ray.oz, ray.dx, ray.dy, ray.dz, 0.0, best, Some(&mut tq)) {
                    continue;
                }
                let m = mat_of(s, t_inst.get());
                let pp = &p[m];
                let sheet = pp.thin && pp.trans > 0.0 && smooth[m];
                if !sheet && pp.opacity >= 1.0 {
                    return 0.0;
                }
                let mut kk = 0.0;
                if sheet {
                    let k = s * 12;
                    let e1x = tris[k + 4] as f64;
                    let e1y = tris[k + 5] as f64;
                    let e1z = tris[k + 6] as f64;
                    let e2x = tris[k + 8] as f64;
                    let e2y = tris[k + 9] as f64;
                    let e2z = tris[k + 10] as f64;
                    let nx = e1y * e2z - e1z * e2y;
                    let ny = e1z * e2x - e1x * e2z;
                    let nz = e1x * e2y - e1y * e2x;
                    let cos_t = (nx * ray.dx + ny * ray.dy + nz * ray.dz).abs()
                        / or(crate::js::hypot3(nx, ny, nz) * crate::js::hypot3(ray.dx, ray.dy, ray.dz), 1.0);
                    let f = fr_dielectric(cos_t, pp.eta);
                    kk = (1.0 - pp.metal) * pp.trans * (1.0 - (2.0 * f) / (1.0 + f));
                }
                for c in 0..3 {
                    att[c] *= 1.0 - pp.opacity + pp.opacity * kk * if sheet { pp.tcol[c] } else { 0.0 };
                }
                if !(att[0] > 0.0 || att[1] > 0.0 || att[2] > 0.0) {
                    return 0.0;
                }
            }
            f64::INFINITY
        };
        let ray = Ray { ox: ro[0], oy: ro[1], oz: ro[2], dx: rd[0], dy: rd[1], dz: rd[2], inst: -1 };
        if !self.scene.two {
            let mut st = new_stack();
            let t = traverse_wide(nodes, 0, &ray, tmax, &mut sheet_leaf, true, &mut st);
            return !(t < tmax);
        }
        let mut inst_leaf = |first: usize, count: usize, r: &Ray, best: f64| -> f64 {
            for s in first..first + count {
                let k = s * 16;
                let iv = inst.as_ref().unwrap();
                let mut lray = Ray::default();
                lray.ox = iv[k] as f64 * r.ox + iv[k + 1] as f64 * r.oy + iv[k + 2] as f64 * r.oz + iv[k + 3] as f64;
                lray.oy = iv[k + 4] as f64 * r.ox + iv[k + 5] as f64 * r.oy + iv[k + 6] as f64 * r.oz + iv[k + 7] as f64;
                lray.oz = iv[k + 8] as f64 * r.ox + iv[k + 9] as f64 * r.oy + iv[k + 10] as f64 * r.oz + iv[k + 11] as f64;
                lray.dx = iv[k] as f64 * r.dx + iv[k + 1] as f64 * r.dy + iv[k + 2] as f64 * r.dz;
                lray.dy = iv[k + 4] as f64 * r.dx + iv[k + 5] as f64 * r.dy + iv[k + 6] as f64 * r.dz;
                lray.dz = iv[k + 8] as f64 * r.dx + iv[k + 9] as f64 * r.dy + iv[k + 10] as f64 * r.dz;
                t_inst.set(s as i64);
                let root = iv[k + 12].to_bits() as usize;
                let mut st2 = new_stack();
                let t = traverse_wide(nodes, root, &lray, best, &mut sheet_leaf, true, &mut st2);
                t_inst.set(-1);
                if t < best {
                    return t;
                }
            }
            f64::INFINITY
        };
        let mut st = new_stack();
        let t = traverse_wide(nodes, 0, &ray, tmax, &mut inst_leaf, true, &mut st);
        !(t < tmax)
    }

    // ---- shading points ----
    fn to_world_n(inst: &Option<Vec<f32>>, inst_slot: i64, mut x: f64, mut y: f64, mut z: f64, out: &mut [f64; 3]) -> bool {
        if inst_slot >= 0 {
            if let Some(iv) = inst {
                let k = inst_slot as usize * 16;
                let xx = iv[k] as f64 * x + iv[k + 4] as f64 * y + iv[k + 8] as f64 * z;
                let yy = iv[k + 1] as f64 * x + iv[k + 5] as f64 * y + iv[k + 9] as f64 * z;
                let zz = iv[k + 2] as f64 * x + iv[k + 6] as f64 * y + iv[k + 10] as f64 * z;
                x = xx;
                y = yy;
                z = zz;
            }
        }
        let l = crate::js::hypot3(x, y, z);
        if !(l > 0.0) {
            return false;
        }
        out[0] = x / l;
        out[1] = y / l;
        out[2] = z / l;
        true
    }
    fn project(&mut self, ax: usize, surf: &mut Surface) {
        let mut iu;
        let iv;
        if ax == self.up_ax {
            iu = (ax + 1) % 3;
            iv = (ax + 2) % 3;
        } else {
            iv = self.up_ax;
            iu = 3 - ax - self.up_ax;
        }
        surf.uv[0] = self.pm[iu];
        surf.uv[1] = self.pm[iv];
        self.dpu = [0.0; 3];
        self.dpv = [0.0; 3];
        self.dpu[iu] = 1.0;
        self.dpv[iv] = 1.0;
        let _ = &mut iu;
    }
    #[allow(clippy::too_many_arguments)]
    fn tex_surface(
        &mut self,
        o: usize,
        a: usize,
        mo: usize,
        b1: f64,
        b2: f64,
        inst_slot: i64,
        path_ix: i64,
        s: i64,
        k: i64,
        surf: &mut Surface,
    ) {
        let mapping = self.mats[mo + 66];
        let flags = self.mats[mo + 15] as i64;
        let e1x = self.tris[o + 4] as f64;
        let e1y = self.tris[o + 5] as f64;
        let e1z = self.tris[o + 6] as f64;
        let e2x = self.tris[o + 8] as f64;
        let e2y = self.tris[o + 9] as f64;
        let e2z = self.tris[o + 10] as f64;
        let mut have_frame = false;
        if mapping == 1.0 || mapping == 2.0 {
            for c in 0..3 {
                self.pm[c] = self.tris[o + c] as f64 + b1 * self.tris[o + 4 + c] as f64 + b2 * self.tris[o + 8 + c] as f64;
            }
            self.gm[0] = e1y * e2z - e1z * e2y;
            self.gm[1] = e1z * e2x - e1x * e2z;
            self.gm[2] = e1x * e2y - e1y * e2x;
            let gl = crate::js::hypot3(self.gm[0], self.gm[1], self.gm[2]);
            let ax0 = if gl > 0.0 { self.gm[0].abs() / gl } else { 0.0 };
            let ay0 = if gl > 0.0 { self.gm[1].abs() / gl } else { 0.0 };
            let az0 = if gl > 0.0 { self.gm[2].abs() / gl } else { 1.0 };
            let ax;
            if mapping == 1.0 {
                ax = if ay0 > ax0 {
                    if az0 > ay0 { 2 } else { 1 }
                } else if az0 > ax0 {
                    2
                } else {
                    0
                };
            } else {
                let kk = self.mats[mo + 67];
                let wx = ax0.jpow(kk);
                let wy = ay0.jpow(kk);
                let wz = az0.jpow(kk);
                let tot = wx + wy + wz;
                let xi = ((hash4(path_ix as u32, s as u32, k as u32, TEXPROJ_DIM0) >> 8) as f64 / 16777216.0) * tot;
                ax = if xi < wx {
                    0
                } else if xi < wx + wy {
                    1
                } else {
                    2
                };
            }
            self.project(ax, surf);
            have_frame = true;
        }
        if flags & 8 == 0 {
            return;
        }
        if !have_frame {
            let du1 = self.attrs[a + 7] as f64 - self.attrs[a + 3] as f64;
            let dv1 = self.attrs[a + 13] as f64 - self.attrs[a + 12] as f64;
            let du2 = self.attrs[a + 11] as f64 - self.attrs[a + 3] as f64;
            let dv2 = self.attrs[a + 14] as f64 - self.attrs[a + 12] as f64;
            let det = du1 * dv2 - du2 * dv1;
            if !(det.abs() > 1e-20) {
                return;
            }
            self.dpu = [(dv2 * e1x - dv1 * e2x) / det, (dv2 * e1y - dv1 * e2y) / det, (dv2 * e1z - dv1 * e2z) / det];
            self.dpv = [(du1 * e2x - du2 * e1x) / det, (du1 * e2y - du2 * e1y) / det, (du1 * e2z - du2 * e1z) / det];
        }
        let mut tw = [0.0; 3];
        let mut bw = [0.0; 3];
        if !Self::to_world_n(&self.scene.inst, inst_slot, self.dpu[0], self.dpu[1], self.dpu[2], &mut tw) {
            return;
        }
        if !Self::to_world_n(&self.scene.inst, inst_slot, self.dpv[0], self.dpv[1], self.dpv[2], &mut bw) {
            return;
        }
        self.tw = tw;
        self.bw = bw;
        let layer = self.mats[mo + 64] as i64;
        let t = self.tex_lookup(layer, surf.uv[0] * self.mats[mo + 17], surf.uv[1] * self.mats[mo + 18]);
        let str_ = self.mats[mo + 68];
        let mut x = min(1.0, max(-1.0, (255.0 * t[0] - 128.0) / 127.0));
        let mut y = min(1.0, max(-1.0, (255.0 * t[1] - 128.0) / 127.0));
        let z = max(0.0, 1.0 - x * x - y * y).sqrt();
        x *= str_;
        y *= str_;
        let n = surf.ns;
        let d = n[0] * tw[0] + n[1] * tw[1] + n[2] * tw[2];
        let mut tx = tw[0] - n[0] * d;
        let mut ty = tw[1] - n[1] * d;
        let mut tz = tw[2] - n[2] * d;
        let tl = crate::js::hypot3(tx, ty, tz);
        if !(tl > 1e-12) {
            return;
        }
        tx /= tl;
        ty /= tl;
        tz /= tl;
        let mut bx = n[1] * tz - n[2] * ty;
        let mut by = n[2] * tx - n[0] * tz;
        let mut bz = n[0] * ty - n[1] * tx;
        if bx * bw[0] + by * bw[1] + bz * bw[2] < 0.0 {
            bx = -bx;
            by = -by;
            bz = -bz;
        }
        let mut nx = x * tx + y * bx + z * n[0];
        let mut ny = x * ty + y * by + z * n[1];
        let mut nz = x * tz + y * bz + z * n[2];
        let nl = crate::js::hypot3(nx, ny, nz);
        if !(nl > 0.0) {
            return;
        }
        nx /= nl;
        ny /= nl;
        nz /= nl;
        let g = surf.ng;
        let side0 = n[0] * g[0] + n[1] * g[1] + n[2] * g[2];
        let side1 = nx * g[0] + ny * g[1] + nz * g[2];
        if side0 * side1 <= 0.0 {
            return;
        }
        surf.ns = [nx, ny, nz];
    }
    fn tex_lookup(&mut self, layer: i64, u: f64, v: f64) -> [f64; 4] {
        let fx = (u - u.floor()) * TEX_SIZE as f64 - 0.5;
        let fy = (v - v.floor()) * TEX_SIZE as f64 - 0.5;
        let x0 = fx.floor() as i64;
        let y0 = fy.floor() as i64;
        let tx = fx - x0 as f64;
        let ty = fy - y0 as f64;
        let tex_size = TEX_SIZE as i64;
        let base = layer * tex_size * tex_size * 4;
        let mut texel = [0.0f64; 4];
        for j in 0..2i64 {
            for i in 0..2i64 {
                let x = (x0 + i + tex_size).rem_euclid(tex_size);
                let y = (y0 + j + tex_size).rem_euclid(tex_size);
                let wgt = (if i != 0 { tx } else { 1.0 - tx }) * (if j != 0 { ty } else { 1.0 - ty });
                let q = base + (y * tex_size + x) * 4;
                for k in 0..4 {
                    let texel_v = self.textures.get((q + k as i64) as usize).copied().unwrap_or(0) as f64;
                    texel[k] += (wgt * texel_v) / 255.0;
                }
            }
        }
        self.texel = texel;
        texel
    }
    fn mat_at(&mut self, s: &Surface) -> P {
        let o = s.mat * 80;
        if (self.mats[o + 15] as i64) & 0x72 == 0 {
            return self.p[s.mat].clone();
        }
        let newp = params(&self.mats, o, Some(self.p_t.clone()));
        self.p_t = newp;
        let u = s.uv[0] * self.mats[o + 17];
        let v = s.uv[1] * self.mats[o + 18];
        let flags = self.mats[o + 15] as i64;
        if flags & 2 != 0 {
            let layer = self.mats[o + 16] as i64;
            let t = self.tex_lookup(layer, u, v);
            let r = srgb_to_linear(t[0]);
            let g = srgb_to_linear(t[1]);
            let b = srgb_to_linear(t[2]);
            for k in 0..3 {
                self.p_t.base[k] = (REC709_TO_AP1[k][0] * r + REC709_TO_AP1[k][1] * g + REC709_TO_AP1[k][2] * b) * self.mats[o + 3];
            }
            if flags & 4 != 0 {
                self.p_t.rough = min(1.0, max(0.0, t[3] * self.mats[o + 8]));
            }
        }
        if flags & (16 | 32) != 0 {
            let layer = self.mats[o + 64] as i64;
            let t = self.tex_lookup(layer, u, v);
            if flags & 16 != 0 {
                self.p_t.metal = min(1.0, max(0.0, t[2]));
            }
            if flags & 32 != 0 {
                self.p_t.opacity = min(1.0, max(0.0, t[3]));
            }
        }
        if flags & 64 != 0 {
            let layer = self.mats[o + 65] as i64;
            let t = self.tex_lookup(layer, u, v);
            let r = srgb_to_linear(t[0]);
            let g = srgb_to_linear(t[1]);
            let b = srgb_to_linear(t[2]);
            for k in 0..3 {
                self.p_t.emis[k] = (REC709_TO_AP1[k][0] * r + REC709_TO_AP1[k][1] * g + REC709_TO_AP1[k][2] * b) * self.mats[o + 23];
            }
        }
        self.p_t.clone()
    }
    #[allow(clippy::too_many_arguments)]
    fn surface(&mut self, ro: [f64; 3], rd: [f64; 3], hr: &HitOut, path_ix: i64, s: i64, k: i64) -> Surface {
        let o = hr.slot as usize * 12;
        let a = hr.slot as usize * 16;
        let b1 = hr.u;
        let b2 = hr.v;
        let b0 = 1.0 - b1 - b2;
        let mut surf = Surface { p: [0.0; 3], ng: [0.0; 3], ns: [0.0; 3], uv: [0.0; 2], mat: 0, light: -1 };
        for q in 0..3 {
            surf.p[q] = ro[q] + rd[q] * hr.t;
        }
        let e1x = self.tris[o + 4] as f64;
        let e1y = self.tris[o + 5] as f64;
        let e1z = self.tris[o + 6] as f64;
        let e2x = self.tris[o + 8] as f64;
        let e2y = self.tris[o + 9] as f64;
        let e2z = self.tris[o + 10] as f64;
        let mut ng = [0.0; 3];
        Self::to_world_n(&self.scene.inst, hr.inst, e1y * e2z - e1z * e2y, e1z * e2x - e1x * e2z, e1x * e2y - e1y * e2x, &mut ng);
        surf.ng = ng;
        let nx = b0 * self.attrs[a] as f64 + b1 * self.attrs[a + 4] as f64 + b2 * self.attrs[a + 8] as f64;
        let ny = b0 * self.attrs[a + 1] as f64 + b1 * self.attrs[a + 5] as f64 + b2 * self.attrs[a + 9] as f64;
        let nz = b0 * self.attrs[a + 2] as f64 + b1 * self.attrs[a + 6] as f64 + b2 * self.attrs[a + 10] as f64;
        let mut ns = [0.0; 3];
        if !Self::to_world_n(&self.scene.inst, hr.inst, nx, ny, nz, &mut ns) {
            ns = surf.ng;
        }
        surf.ns = ns;
        surf.uv[0] = b0 * self.attrs[a + 3] as f64 + b1 * self.attrs[a + 7] as f64 + b2 * self.attrs[a + 11] as f64;
        surf.uv[1] = b0 * self.attrs[a + 12] as f64 + b1 * self.attrs[a + 13] as f64 + b2 * self.attrs[a + 14] as f64;
        surf.mat = self.mat_of(hr.slot as usize, hr.inst);
        let mo = surf.mat * 80;
        if self.mats[mo + 66] != 0.0 || (self.mats[mo + 15] as i64) & 8 != 0 {
            self.tex_surface(o, a, mo, b1, b2, hr.inst, path_ix, s, k, &mut surf);
        }
        let li = self.attrs[a + 15].to_bits();
        surf.light = if li != 0xffffffff { li as i64 } else { -1 };
        surf
    }

    // ---- lights ----
    fn group_of(&self, i: i64) -> i64 {
        self.lt.group_of(i) as i64
    }
    fn local(&self, v: [f64; 3]) -> [f64; 3] {
        [
            v[0] * self.tb[0] + v[1] * self.tb[1] + v[2] * self.tb[2],
            v[0] * self.bb[0] + v[1] * self.bb[1] + v[2] * self.bb[2],
            v[0] * self.n[0] + v[1] * self.n[1] + v[2] * self.n[2],
        ]
    }
    fn camera(&mut self, px: i64, py: i64, s: i64) {
        let mask = self.mask.clone();
        let jx = sample(&mask, px, py, s, dim("PIXEL_X"));
        let jy = sample(&mask, px, py, s, dim("PIXEL_Y"));
        let lens_on = self.hf(hw("LENS_R")) > 0.0;
        let motion_on = self.hu(hw("MOTION")) == 1;
        let l1 = if lens_on { sample(&mask, px, py, s, dim("LENS_X")) } else { 0.0 };
        let l2 = if lens_on { sample(&mask, px, py, s, dim("LENS_Y")) } else { 0.0 };
        let tm = if motion_on { sample(&mask, px, py, s, dim("TIME")) } else { 0.0 };
        let mut ro = [0.0; 3];
        let mut rd = [0.0; 3];
        camera_ray(&self.header, px as f64, py as f64, self.w as f64, self.h as f64, jx, jy, l1, l2, tm, &mut ro, &mut rd);
        self.ro = ro;
        self.rd = rd;
    }
    fn add_to(&mut self, o: usize, c0: f64, c1: f64, c2: f64) {
        self.ax[o] += c0;
        self.ax[o + 1] += c1;
        self.ax[o + 2] += c2;
    }
    fn add(&mut self, c0: f64, c1: f64, c2: f64, g: i64, bounces: i64) {
        self.l[0] += c0;
        self.l[1] += c1;
        self.l[2] += c2;
        if self.stride == 0 {
            return;
        }
        if self.n_g > 0 {
            let gi = if g < 0 { 0 } else { (g as usize).min(self.n_g - 1) };
            self.add_to((self.n_e + gi) * 4, c0, c1, c2);
        }
        if !self.lit {
            return;
        }
        if bounces == 0 {
            self.add_to(8 * 4, c0, c1, c2);
        } else {
            let cs = if self.cat == cat_diffuse() {
                0
            } else if self.cat == cat_specular() {
                1
            } else {
                2
            };
            let base = if bounces == 1 { [2usize, 4, 6][cs] } else { [3usize, 5, 7][cs] };
            let (r0, r1, r2) = (self.ratio[0], self.ratio[1], self.ratio[2]);
            self.add_to(base * 4, c0 * r0, c1 * r1, c2 * r2);
        }
    }

    /// One sample of one pixel (`radiance(px, py, s)`).
    pub fn radiance(&mut self, px: i64, py: i64, s: i64) -> [f64; 3] {
        self.camera(px, py, s);
        self.cur_pix = py as usize * self.w + px as usize;
        self.l = [0.0; 3];
        self.beta = [1.0; 3];
        if self.stride > 0 {
            for x in self.ax.iter_mut() {
                *x = 0.0;
            }
        }
        self.scat = 0;
        self.cat = 0;
        self.recorded = false;
        self.travelled = 0.0;
        self.ratio = [1.0; 3];
        self.prev_pdf = 0.0;
        self.delta = true;
        self.chan = 0;
        self.saw_nd = false;
        self.spec_before = false;
        self.prev_p = self.ro;
        let max_b = self.max_b;
        for depth in 0..=max_b {
            let dimd = dim("BOUNCE0") + dim("PER_BOUNCE") * depth;
            let ro_in = self.ro;
            let rd_in = self.rd;
            let mut hit = HitOut::default();
            let got = self.trace(ro_in, rd_in, INF, &mut hit);
            // a medium collision before the surface (or the sky) ends the segment there
            let mut evented = false;
            if self.media.is_some() {
                let tmax_m = if got { hit.t } else { INF };
                let vpx = px;
                let vpy = py;
                let vs = s;
                let vd = depth;
                let mut vk = 0i64;
                let mask = &self.mask;
                let mut rnd = || {
                    let d = VOL_DIM0 + VOL_STRIDE as i64 * vd + vk;
                    vk += 1;
                    sample(mask, vpx, vpy, vs, d)
                };
                let mv = &mut self.mv;
                let media = self.media.as_mut().unwrap();
                evented = media.event(ro_in, rd_in, tmax_m, &mut rnd, mv);
            }
            let t_lamp = if evented {
                self.mv.t
            } else if got {
                hit.t
            } else {
                INF
            };
            if self.n_lights > 0 && self.lt.lamp_hit(ro_in, rd_in, t_lamp, &mut self.lh) {
                let wgt = if self.delta {
                    1.0
                } else {
                    let pl = self.lt.pick_prob(self.lh.i, self.prev_p) * self.lt.pdf(self.lh.i as usize, self.prev_p, rd_in, self.lh.t);
                    mis(self.prev_pdf, pl)
                };
                let lh_l = self.lh.l;
                let g = self.group_of(self.lh.i);
                if !(self.cb.is_some() && self.delta && self.saw_nd && !self.spec_before) {
                    let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                    let sc = self.scat;
                    self.add(b0 * lh_l[0] * wgt, b1 * lh_l[1] * wgt, b2 * lh_l[2] * wgt, g, sc);
                } else if let Some(sup) = self.suppressed.as_mut() {
                    let cp = self.cur_pix * 3;
                    let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                    sup[cp] += b0 * lh_l[0] * wgt;
                    sup[cp + 1] += b1 * lh_l[1] * wgt;
                    sup[cp + 2] += b2 * lh_l[2] * wgt;
                }
                break;
            }
            if evented {
                // ---- a medium vertex ----
                let mv = self.mv.clone();
                for k in 0..3 {
                    self.xp[k] = ro_in[k] + rd_in[k] * mv.t;
                }
                self.travelled += mv.t;
                for k in 0..3 {
                    self.beta[k] *= mv.albedo[k];
                }
                if self.lit && self.scat == 0 {
                    self.cat = cat_diffuse();
                    self.ratio = [1.0; 3];
                }
                let mdim = dim("BOUNCE0") + dim("PER_BOUNCE") * depth;
                let pkm = if self.n_lights > 0 {
                    let mut pk = Pick::default();
                    let u = sample(&self.mask, px, py, s, mdim + dim("LIGHT_PICK"));
                    let xp = self.xp;
                    self.lt.pick(xp, u, &mut pk);
                    Some(pk)
                } else {
                    None
                };
                if let Some(pk) = pkm {
                    if pk.i >= 0 {
                        let mut ls = LightSample::default();
                        let ul = sample(&self.mask, px, py, s, mdim + dim("LIGHT_U"));
                        let uv = sample(&self.mask, px, py, s, mdim + dim("LIGHT_V"));
                        let xp = self.xp;
                        let ok = self.lt.sample(pk.i as usize, xp, ul, uv, pk.u, &mut ls);
                        if ok {
                            let ph = hg_phase(rd_in[0] * ls.wi[0] + rd_in[1] * ls.wi[1] + rd_in[2] * ls.wi[2], mv.g);
                            if ph > 0.0 && (ls.l[0] > 0.0 || ls.l[1] > 0.0 || ls.l[2] > 0.0) {
                                let mut att = [1.0; 3];
                                let epsm = 1e-4 * max(1.0, max(self.xp[0].abs(), max(self.xp[1].abs(), self.xp[2].abs())));
                                let t_endm = if ls.dist >= INF { INF } else { ls.dist - epsm };
                                if t_endm > 0.0 && self.transmit(self.xp, ls.wi, t_endm, &mut att) {
                                    let mut sk = 0i64;
                                    let vpx = px;
                                    let vpy = py;
                                    let vs = s;
                                    let vd = depth;
                                    let mask = &self.mask;
                                    let mut rnd = || {
                                        let d = VOL_SHADOW_DIM0 as i64 + VOL_STRIDE as i64 * vd + sk;
                                        sk += 1;
                                        sample(mask, vpx, vpy, vs, d)
                                    };
                                    let tm = self.media.as_mut().unwrap().transmit(self.xp, ls.wi, t_endm, &mut rnd);
                                    let pl = pk.prob * ls.pdf;
                                    let wgt = mis(pl, ph);
                                    let k0 = (ph * tm * wgt) / pl;
                                    if tm > 0.0 {
                                        let g = self.group_of(pk.i);
                                        let sc = self.scat + 1;
                                        let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                                        self.add(b0 * att[0] * ls.l[0] * k0, b1 * att[1] * ls.l[1] * k0, b2 * att[2] * ls.l[2] * k0, g, sc);
                                    }
                                }
                            }
                        }
                    }
                }
                if depth >= self.max_b {
                    break;
                }
                let c_t = hg_sample_cos(sample(&self.mask, px, py, s, mdim + dim("BSDF_U")), mv.g);
                let s_t = max(0.0, 1.0 - c_t * c_t).sqrt();
                let phi = 2.0 * PI * sample(&self.mask, px, py, s, mdim + dim("BSDF_V"));
                basis_into(rd_in, &mut self.tb, &mut self.bb);
                let cp = phi.jcos() * s_t;
                let sp2 = phi.jsin() * s_t;
                for k in 0..3 {
                    self.nd[k] = rd_in[k] * c_t + self.tb[k] * cp + self.bb[k] * sp2;
                }
                self.scat += 1;
                self.prev_pdf = hg_phase(c_t, mv.g);
                self.delta = false;
                for k in 0..3 {
                    self.prev_p[k] = self.xp[k];
                    self.ro[k] = self.xp[k];
                    self.rd[k] = self.nd[k];
                }
                if depth >= RR_START {
                    let q = min(0.95, max(0.05, max(self.beta[0], max(self.beta[1], self.beta[2]))));
                    if sample(&self.mask, px, py, s, mdim + dim("RR")) >= q {
                        break;
                    }
                    for k in 0..3 {
                        self.beta[k] /= q;
                    }
                }
                if !(self.beta[0] > 0.0 || self.beta[1] > 0.0 || self.beta[2] > 0.0) {
                    break;
                }
                continue;
            }
            if !got {
                let env = self.lt.env(rd_in);
                let we = if self.delta || self.env_index < 0 {
                    1.0
                } else {
                    let pl = self.lt.pick_prob(self.env_index, self.prev_p) * self.lt.env_pdf(self.prev_p, rd_in);
                    mis(self.prev_pdf, pl)
                };
                let g = if self.env_index >= 0 { self.group_of(self.env_index) } else { 0 };
                let sc = self.scat;
                let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                self.add(b0 * env[0] * we, b1 * env[1] * we, b2 * env[2] * we, g, sc);
                if self.sun_index >= 0 && depth > 0 {
                    let mut ls = LightSample::default();
                    if self.lt.sample(self.sun_index as usize, self.prev_p, 0.0, 0.0, 0.0, &mut ls) {
                        let sd = self.sun.unwrap();
                        let c = rd_in[0] * sd[0] + rd_in[1] * sd[1] + rd_in[2] * sd[2];
                        if c >= sd[3] {
                            let ws = if self.delta {
                                1.0
                            } else {
                                let pl = self.lt.pick_prob(self.sun_index, self.prev_p) * ls.pdf;
                                mis(self.prev_pdf, pl)
                            };
                            let gsun = self.group_of(self.sun_index);
                            let sc = self.scat;
                            if !(self.cb.is_some() && self.delta && self.saw_nd && !self.spec_before) {
                                let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                                self.add(b0 * ls.l[0] * ws, b1 * ls.l[1] * ws, b2 * ls.l[2] * ws, gsun, sc);
                            } else if let Some(sup) = self.suppressed.as_mut() {
                                let cp = self.cur_pix * 3;
                                let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                                sup[cp] += b0 * ls.l[0] * ws;
                                sup[cp + 1] += b1 * ls.l[1] * ws;
                                sup[cp + 2] += b2 * ls.l[2] * ws;
                            }
                        }
                    }
                }
                break;
            }
            let mut sp = self.surface(ro_in, rd_in, &hit, self.cur_pix as i64, s, depth);
            let p = self.mat_at(&sp);
            self.travelled += hit.t;
            let front = sp.ng[0] * rd_in[0] + sp.ng[1] * rd_in[1] + sp.ng[2] * rd_in[2] < 0.0;
            let eps = 1e-4 * max(1.0, max(sp.p[0].abs(), max(sp.p[1].abs(), sp.p[2].abs())));
            if !front && !p.thin && p.beer {
                for k in 0..3 {
                    self.beta[k] *= libm::exp(-p.mut_[k] * hit.t);
                }
            }
            if p.opacity < 1.0 && sample(&self.mask, px, py, s, dimd + dim("OPACITY")) >= p.opacity {
                let g = if sp.ng[0] * rd_in[0] + sp.ng[1] * rd_in[1] + sp.ng[2] * rd_in[2] >= 0.0 { eps } else { -eps };
                for k in 0..3 {
                    self.ro[k] = sp.p[k] + sp.ng[k] * g;
                }
                continue;
            }
            if front || p.thin {
                let cl = (sp.ng[0] * rd_in[0] + sp.ng[1] * rd_in[1] + sp.ng[2] * rd_in[2]).abs();
                let em = emitted(&p, cl, LIGHT_SCALE);
                if em[0] > 0.0 || em[1] > 0.0 || em[2] > 0.0 {
                    let wgt = if self.delta || sp.light < 0 {
                        1.0
                    } else {
                        let pl = self.lt.pick_prob(sp.light, self.prev_p) * self.lt.pdf(sp.light as usize, self.prev_p, rd_in, hit.t);
                        mis(self.prev_pdf, pl)
                    };
                    if !(self.cb.is_some() && sp.light >= 0 && self.delta && self.saw_nd && !self.spec_before) {
                        let g = if sp.light >= 0 { self.group_of(sp.light) } else { self.glow_group };
                        let sc = self.scat;
                        let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                        self.add(b0 * em[0] * wgt, b1 * em[1] * wgt, b2 * em[2] * wgt, g, sc);
                    } else if let Some(sup) = self.suppressed.as_mut() {
                        let cp = self.cur_pix * 3;
                        let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                        sup[cp] += b0 * em[0] * wgt;
                        sup[cp + 1] += b1 * em[1] * wgt;
                        sup[cp + 2] += b2 * em[2] * wgt;
                    }
                }
            }
            if self.chan == 0 && p.cauchy_b > 0.0 && p.trans > 0.0 && !p.thin {
                self.chan = 1 + ((sample(&self.mask, px, py, s, dimd + dim("DISPERSION")) * 3.0).floor() as i64).min(2);
                for k in 0..3 {
                    self.beta[k] = if k == (self.chan - 1) as usize { self.beta[k] * 3.0 } else { 0.0 };
                }
            }
            self.n = sp.ns;
            if self.n[0] * rd_in[0] + self.n[1] * rd_in[1] + self.n[2] * rd_in[2] > 0.0 {
                for k in 0..3 {
                    self.n[k] = -self.n[k];
                }
            }
            basis_into(self.n, &mut self.tb, &mut self.bb);
            self.wo = [-rd_in[0], -rd_in[1], -rd_in[2]];
            self.wo_l = self.local(self.wo);
            if self.wo_l[2] <= 0.0 {
                self.wo_l[2] = 1e-6;
            }
            if self.n_e > 0 && !self.recorded && !(self.smooth[sp.mat] && (p.metal > 0.5 || p.trans > 0.5)) {
                self.recorded = true;
                for k in 0..3 {
                    self.ax[k] = min(1.0, (1.0 - p.trans) * p.base[k] + p.trans * p.tcol[k]);
                }
                self.ax[3] = 1.0;
                self.ax[4] = self.n[0];
                self.ax[5] = self.n[1];
                self.ax[6] = self.n[2];
                self.ax[7] = self.travelled;
                let raw = if hit.inst >= 0 {
                    self.inst_word(hit.inst as usize * 16 + 13)
                } else {
                    self.tris[hit.slot as usize * 12 + 7].to_bits()
                };
                if self.lit {
                    self.ax[9 * 4] = if raw == GROUND_OBJ { -1.0 } else { raw as f64 + 1.0 };
                    self.ax[9 * 4 + 1] = sp.mat as f64 + 1.0;
                    self.ax[9 * 4 + 2] = if hit.inst >= 0 { 1.0 } else { 0.0 };
                    self.ax[9 * 4 + 3] = 1.0;
                }
            }
            // NEE
            let pk0 = if self.n_lights > 0 {
                let mut pk = Pick::default();
                let u = sample(&self.mask, px, py, s, dimd + dim("LIGHT_PICK"));
                self.lt.pick(sp.p, u, &mut pk);
                Some(pk)
            } else {
                None
            };
            if let Some(pk0) = pk0 {
                if pk0.i >= 0 {
                    let li = pk0.i;
                    let pick = pk0.prob;
                    let mut ls = LightSample::default();
                    let ul = sample(&self.mask, px, py, s, dimd + dim("LIGHT_U"));
                    let uv = sample(&self.mask, px, py, s, dimd + dim("LIGHT_V"));
                    if self.lt.sample(li as usize, sp.p, ul, uv, pk0.u, &mut ls) {
                        self.wi_l = self.local(ls.wi);
                        let mut tmp = [0.0f64; 9];
                        eval_bsdf(&p, front, self.chan, self.wo_l, self.wi_l, &mut tmp, 7);
                        let split = self.lit && self.scat == 0;
                        if split {
                            for c in 0..3 {
                                let mut f = [0.0f64; 9];
                                eval_bsdf(&p, front, self.chan, self.wo_l, self.wi_l, &mut f, 1u8 << c);
                                self.f3[c] = f;
                            }
                        }
                        if (tmp[3] > 0.0 || tmp[4] > 0.0 || tmp[5] > 0.0) && (ls.l[0] > 0.0 || ls.l[1] > 0.0 || ls.l[2] > 0.0) {
                            let g = if sp.ng[0] * ls.wi[0] + sp.ng[1] * ls.wi[1] + sp.ng[2] * ls.wi[2] >= 0.0 { eps } else { -eps };
                            let so = [sp.p[0] + sp.ng[0] * g, sp.p[1] + sp.ng[1] * g, sp.p[2] + sp.ng[2] * g];
                            let mut att = [1.0; 3];
                            let t_end = if ls.dist >= INF {
                                INF
                            } else {
                                ls.dist - ((so[0] - sp.p[0]) * ls.wi[0] + (so[1] - sp.p[1]) * ls.wi[1] + (so[2] - sp.p[2]) * ls.wi[2]) - eps
                            };
                            if t_end > 0.0 && self.transmit(so, ls.wi, t_end, &mut att) {
                                if self.media.is_some() {
                                    let mut sk = 0i64;
                                    let vpx = px;
                                    let vpy = py;
                                    let vs = s;
                                    let vd = depth;
                                    let mask = &self.mask;
                                    let mut rnd = || {
                                        let d = VOL_SHADOW_DIM0 as i64 + VOL_STRIDE as i64 * vd + sk;
                                        sk += 1;
                                        sample(mask, vpx, vpy, vs, d)
                                    };
                                    let tm = self.media.as_mut().unwrap().transmit(so, ls.wi, t_end, &mut rnd);
                                    att[0] *= tm;
                                    att[1] *= tm;
                                    att[2] *= tm;
                                }
                                let pl = pick * ls.pdf;
                                let wgt = mis(pl, tmp[6]);
                                let gi = self.group_of(li);
                                let (b0, b1, b2) = (self.beta[0], self.beta[1], self.beta[2]);
                                if !split {
                                    let sc = self.scat + 1;
                                    self.add(
                                        (b0 * tmp[3] * att[0] * ls.l[0] * wgt) / pl,
                                        (b1 * tmp[4] * att[1] * ls.l[1] * wgt) / pl,
                                        (b2 * tmp[5] * att[2] * ls.l[2] * wgt) / pl,
                                        gi,
                                        sc,
                                    );
                                } else {
                                    let c0 = (b0 * tmp[3] * att[0] * ls.l[0] * wgt) / pl;
                                    let c1 = (b1 * tmp[4] * att[1] * ls.l[1] * wgt) / pl;
                                    let c2 = (b2 * tmp[5] * att[2] * ls.l[2] * wgt) / pl;
                                    self.l[0] += c0;
                                    self.l[1] += c1;
                                    self.l[2] += c2;
                                    if self.n_g > 0 {
                                        let gg = if gi < 0 { 0 } else { (gi as usize).min(self.n_g - 1) };
                                        let idx = (self.n_e + gg) * 4;
                                        self.add_to(idx, c0, c1, c2);
                                    }
                                    for c in 0..3 {
                                        let ff = self.f3[c];
                                        let k0 = (b0 * att[0] * ls.l[0] * wgt) / pl;
                                        let k1 = (b1 * att[1] * ls.l[1] * wgt) / pl;
                                        let k2 = (b2 * att[2] * ls.l[2] * wgt) / pl;
                                        let base = [2usize, 4, 6][c];
                                        self.add_to(base * 4, ff[3] * k0, ff[4] * k1, ff[5] * k2);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if depth >= self.max_b {
                break;
            }
            // BSDF sample
            let mut bs = [0.0f64; 9];
            let u1 = sample(&self.mask, px, py, s, dimd + dim("BSDF_U"));
            let u2 = sample(&self.mask, px, py, s, dimd + dim("BSDF_V"));
            let ul = sample(&self.mask, px, py, s, dimd + dim("LOBE"));
            if !sample_bsdf(&p, front, self.chan, self.wo_l, u1, u2, ul, &mut bs) {
                break;
            }
            for k in 0..3 {
                self.nd[k] = self.tb[k] * bs[0] + self.bb[k] * bs[1] + self.n[k] * bs[2];
            }
            for k in 0..3 {
                self.beta[k] *= bs[3 + k];
            }
            if self.scat == 0 && self.lit {
                if bs[7] == 1.0 {
                    self.cat = bs[8] as i64;
                    self.ratio = [1.0; 3];
                } else {
                    self.wi_l = [bs[0], bs[1], bs[2]];
                    let mut tot = 0.0;
                    let mut q = [0.0f64; 3];
                    for c in 0..3 {
                        let mut f = [0.0f64; 9];
                        eval_bsdf(&p, front, self.chan, self.wo_l, self.wi_l, &mut f, 1u8 << c);
                        self.f3[c] = f;
                        q[c] = max(0.0, 0.2722 * f[3] + 0.6741 * f[4] + 0.0537 * f[5]);
                        tot += q[c];
                    }
                    let mut u = sample(&self.mask, px, py, s, dimd + dim("SPARE")) * tot;
                    let mut c = 0usize;
                    while c < 2 && u >= q[c] {
                        u -= q[c];
                        c += 1;
                    }
                    self.cat = (1i64 << c) as i64;
                    let qc = if tot > 0.0 { q[c] / tot } else { 1.0 };
                    let ff = self.f3[c];
                    let mut tmp = [0.0f64; 9];
                    eval_bsdf(&p, front, self.chan, self.wo_l, self.wi_l, &mut tmp, 7);
                    for k in 0..3 {
                        self.ratio[k] = if tmp[3 + k] > 0.0 && qc > 0.0 { ff[3 + k] / tmp[3 + k] / qc } else { 0.0 };
                    }
                }
            }
            self.scat += 1;
            let straight = bs[7] == 1.0
                && p.thin
                && (self.nd[0] + self.wo[0]).abs() + (self.nd[1] + self.wo[1]).abs() + (self.nd[2] + self.wo[2]).abs() < 1e-6;
            if !straight {
                self.prev_pdf = bs[6];
                self.delta = bs[7] == 1.0;
                self.prev_p = sp.p;
                if self.delta {
                    if !self.saw_nd {
                        self.spec_before = true;
                    }
                } else {
                    self.saw_nd = true;
                }
            }
            let g = if sp.ng[0] * self.nd[0] + sp.ng[1] * self.nd[1] + sp.ng[2] * self.nd[2] >= 0.0 { eps } else { -eps };
            for k in 0..3 {
                self.ro[k] = sp.p[k] + sp.ng[k] * g;
                self.rd[k] = self.nd[k];
            }
            if depth >= RR_START {
                let q = min(0.95, max(0.05, max(self.beta[0], max(self.beta[1], self.beta[2]))));
                if sample(&self.mask, px, py, s, dimd + dim("RR")) >= q {
                    break;
                }
                for k in 0..3 {
                    self.beta[k] /= q;
                }
            }
            if !(self.beta[0] > 0.0 || self.beta[1] > 0.0 || self.beta[2] > 0.0) {
                break;
            }
            let _ = &mut sp;
        }
        self.l
    }

    // ---- RN.7: caustics by light tracing ----
    fn dl(&self, v: i64, j: i64) -> f64 {
        sample(&self.mask, self.lkx, self.lky, self.lsi, crate::pt_caustic::DIM0 as i64 + crate::pt_caustic::STRIDE * v + j)
    }
    #[allow(clippy::too_many_arguments)]
    fn light_path(&mut self, cb: &mut Caustic, k: i64, s: i64, accum: &mut [f64], nl: f64, direct: bool) {
        self.lkx = k & 0xffff;
        self.lky = k >> 16;
        self.lsi = s;
        let mut pkr = PickOut { i: 0, prob: 0.0 };
        cb.pick(self.dl(0, 0), &mut pkr);
        if !(pkr.prob > 0.0) {
            return;
        }
        let mut em = Emission::default();
        if !self.lt.emit(pkr.i as usize, self.dl(0, 1), self.dl(0, 2), self.dl(0, 3), self.dl(0, 4), &mut em) {
            return;
        }
        for c in 0..3 {
            self.lbeta[c] = em.alpha[c] / pkr.prob;
            self.lrd[c] = em.dir[c];
        }
        let e0 = 1e-4 * max(1.0, max(em.pos[0].abs(), max(em.pos[1].abs(), em.pos[2].abs())));
        for c in 0..3 {
            self.lro[c] = em.pos[c]
                + match em.n {
                    Some(nn) => nn[c] * e0,
                    None => 0.0,
                };
        }
        if !(self.lbeta[0] > 0.0 || self.lbeta[1] > 0.0 || self.lbeta[2] > 0.0) {
            return;
        }
        let mut spec = 0i64;
        let mut chan_l = 0i64;
        let vmax = if direct { 1 } else { self.max_b };
        for v in 1..=vmax {
            let mut lhit = HitOut::default();
            let (lro, lrd) = (self.lro, self.lrd);
            if !self.trace(lro, lrd, INF, &mut lhit) {
                return;
            }
            let mut sp = self.surface(lro, lrd, &lhit, k, s, v);
            let p = self.mat_at(&sp);
            let front = sp.ng[0] * lrd[0] + sp.ng[1] * lrd[1] + sp.ng[2] * lrd[2] < 0.0;
            let eps = 1e-4 * max(1.0, max(sp.p[0].abs(), max(sp.p[1].abs(), sp.p[2].abs())));
            if !front && !p.thin && p.beer {
                for c in 0..3 {
                    self.lbeta[c] *= libm::exp(-p.mut_[c] * lhit.t);
                }
            }
            if p.opacity < 1.0 && self.dl(v, 4) >= p.opacity {
                let g = if sp.ng[0] * lrd[0] + sp.ng[1] * lrd[1] + sp.ng[2] * lrd[2] >= 0.0 { eps } else { -eps };
                for c in 0..3 {
                    self.lro[c] = sp.p[c] + sp.ng[c] * g;
                }
                continue;
            }
            if chan_l == 0 && p.cauchy_b > 0.0 && p.trans > 0.0 && !p.thin {
                chan_l = 1 + ((self.dl(v, 5) * 3.0).floor() as i64).min(2);
                for c in 0..3 {
                    self.lbeta[c] = if c == (chan_l - 1) as usize { self.lbeta[c] * 3.0 } else { 0.0 };
                }
            }
            self.n = sp.ns;
            if self.n[0] * lrd[0] + self.n[1] * lrd[1] + self.n[2] * lrd[2] > 0.0 {
                for c in 0..3 {
                    self.n[c] = -self.n[c];
                }
            }
            basis_into(self.n, &mut self.tb, &mut self.bb);
            self.wo = [-lrd[0], -lrd[1], -lrd[2]];
            self.wo_l = self.local(self.wo);
            if self.wo_l[2] <= 0.0 {
                self.wo_l[2] = 1e-6;
            }
            if spec > 0 || direct {
                let mut cc = ConnectOut::default();
                if cb.connect(sp.p, &mut cc) {
                    self.wi_l = self.local(cc.dir);
                    let mut tmp = [0.0f64; 9];
                    eval_bsdf(&p, front, chan_l, self.wi_l, self.wo_l, &mut tmp, 7);
                    let fl = 1.0 / max(1e-6, self.wo_l[2].abs());
                    let cos_c = self.wi_l[2].abs();
                    if (tmp[3] > 0.0 || tmp[4] > 0.0 || tmp[5] > 0.0) && cos_c > 0.0 {
                        let g = if sp.ng[0] * cc.dir[0] + sp.ng[1] * cc.dir[1] + sp.ng[2] * cc.dir[2] >= 0.0 { eps } else { -eps };
                        for c in 0..3 {
                            self.lso[c] = sp.p[c] + sp.ng[c] * g;
                        }
                        let mut latt = [1.0; 3];
                        if self.transmit(self.lso, cc.dir, cc.dist - eps, &mut latt) {
                            let o = (cc.py as usize * self.w + cc.px as usize) * 4;
                            let k0 = (cc.w * cos_c * fl) / nl;
                            for c in 0..3 {
                                accum[o + c] += self.lbeta[c] * tmp[3 + c] * latt[c] * k0;
                            }
                        }
                    }
                }
            }
            if direct {
                return;
            }
            let mut bs = [0.0f64; 9];
            let a0 = self.dl(v, 0);
            let a1 = self.dl(v, 1);
            let a2 = self.dl(v, 2);
            if !sample_bsdf(&p, front, chan_l, self.wo_l, a0, a1, a2, &mut bs) {
                return;
            }
            for c in 0..3 {
                self.nd[c] = self.tb[c] * bs[0] + self.bb[c] * bs[1] + self.n[c] * bs[2];
            }
            for c in 0..3 {
                self.lbeta[c] *= bs[3 + c];
            }
            let straight = bs[7] == 1.0
                && p.thin
                && (self.nd[0] + self.wo[0]).abs() + (self.nd[1] + self.wo[1]).abs() + (self.nd[2] + self.wo[2]).abs() < 1e-6;
            if !straight {
                if bs[7] == 1.0 {
                    spec += 1;
                } else if spec == 0 {
                    return;
                }
            }
            let g = if sp.ng[0] * self.nd[0] + sp.ng[1] * self.nd[1] + sp.ng[2] * self.nd[2] >= 0.0 { eps } else { -eps };
            for c in 0..3 {
                self.lro[c] = sp.p[c] + sp.ng[c] * g;
                self.lrd[c] = self.nd[c];
            }
            if v >= RR_START {
                let q = min(0.95, max(0.05, max(self.lbeta[0], max(self.lbeta[1], self.lbeta[2]))));
                if self.dl(v, 3) >= q {
                    return;
                }
                for c in 0..3 {
                    self.lbeta[c] /= q;
                }
            }
            if !(self.lbeta[0] > 0.0 || self.lbeta[1] > 0.0 || self.lbeta[2] > 0.0) {
                return;
            }
            let _ = &mut sp;
        }
    }
    /// The light paths of sample s, added to accum (Σ rgb).
    pub fn light_trace(&mut self, s: i64, accum: &mut [f64], paths: usize, direct: bool) {
        if self.cb.is_none() {
            return;
        }
        let mut cb = self.cb.take().unwrap();
        let nl = if paths > 0 { paths } else { cb.paths as usize };
        for k in 0..nl as i64 {
            self.light_path(&mut cb, k, s, accum, nl as f64, direct);
        }
        self.cb = Some(cb);
    }

    /// `render({spp, s0, accum, aux, x0, y0, x1, y1, active})`: accum = (Σ rgb, samples) per pixel; aux when STRIDE > 0.
    pub fn render(&mut self, accum: &mut [f64], aux: &mut [f64], opts: RenderOpts) {
        let x1 = if opts.x1 == 0 { self.w } else { opts.x1 };
        let y1 = if opts.y1 == 0 { self.h } else { opts.y1 };
        let stride = self.stride;
        let lit = self.lit;
        let w = self.w;
        for s in opts.s0..opts.s0 + opts.spp {
            for py in opts.y0..y1 {
                for px in opts.x0..x1 {
                    let c = self.radiance(px as i64, py as i64, s);
                    let idx = py * w + px;
                    let o = idx * 4;
                    let fine = c[0].is_finite() && c[1].is_finite() && c[2].is_finite();
                    if fine {
                        accum[o] += max(0.0, c[0]);
                        accum[o + 1] += max(0.0, c[1]);
                        accum[o + 2] += max(0.0, c[2]);
                    }
                    accum[o + 3] += 1.0;
                    if stride > 0 && fine {
                        let b = idx * stride * 4;
                        for i in 0..stride * 4 {
                            if lit && i >= 9 * 4 && i < 9 * 4 + 4 {
                                if s == 0 {
                                    aux[b + i] = self.ax[i];
                                }
                                continue;
                            }
                            let v = self.ax[i];
                            aux[b + i] += if v.is_finite() { v } else { 0.0 };
                        }
                    }
                }
            }
        }
    }
    pub fn counts(&self) -> (usize, u32, u32, usize) {
        (self.n_tri, self.hu(3), self.hu(62), self.n_lights)
    }
    pub fn caustics_on(&self) -> bool {
        self.cb.is_some()
    }
}

/// `toBytes(accum, w, h, exposure, wb)`: the display image (RGBA bytes, § 2).
pub fn to_bytes(accum: &[f64], w: usize, h: usize, exposure: f64, wb: Option<[f64; 3]>) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    for i in 0..w * h {
        let raw = accum[i * 4 + 3];
        let n = if raw != 0.0 && !raw.is_nan() { raw } else { 1.0 };
        let px = display_pixel([accum[i * 4] / n, accum[i * 4 + 1] / n, accum[i * 4 + 2] / n], exposure, wb);
        out[i * 4] = px[0] as u8;
        out[i * 4 + 1] = px[1] as u8;
        out[i * 4 + 2] = px[2] as u8;
        out[i * 4 + 3] = 255;
    }
    out
}
