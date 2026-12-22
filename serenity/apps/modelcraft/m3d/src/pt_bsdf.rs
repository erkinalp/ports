//! render/pt-bsdf.js — the OpenPBR Surface model as the JS reference evaluates it (0.7 RN.2; RENDER-SPEC § 5.1): the
//! specification's reduction to a mixture of lobes with albedo scaling (fuzz, coat, metal + Kulla–Conty multiple scattering,
//! dielectric specular, EON diffuse, subsurface, glass reflection/refraction coupled per microfacet or a thin sheet, thin
//! film per RGB wavelength). Local frame: n = +z, wo.z ≥ 0. Ported from `modelcraft-v0.14.0/app/render/pt-bsdf.js`:
//! P (the params record), params, eta_for, inside_of, CAT, eval_bsdf (out[3..7] = f·|cos θi| rgb and pdf), sample_bsdf
//! (out = [wi xyz, weight rgb, pdf, delta, CAT]), emitted.

use std::f64::consts::PI;

use crate::js::hypot3;
use crate::jsmath::JsMath;
use crate::pt_ggx::{
    LAMBDA_NM, aniso_alphas, charlie_d, charlie_v, eon_eval, f82, f82_avg, fr_dielectric, ggx_dv, ggx_g2, ggxd, refract, sample_vndf,
    thin_film,
};
use crate::pt_spec::MIN_ALPHA;
use crate::pt_tables::{lookup_cond, lookup_cond_avg, lookup_fuzz, lookup_spec, tables};

const MAT_FLAG_THIN: i32 = 1;
const INV_PI: f64 = 1.0 / PI;

/// The lobe categories of RN.6 render elements.
pub const CAT_DIFFUSE: u8 = 1;
pub const CAT_SPECULAR: u8 = 2;
pub const CAT_TRANSMISSION: u8 = 4;
pub const CAT_ALL: u8 = 7;

pub const K_FUZZ: usize = 0;
pub const K_COAT: usize = 1;
pub const K_METAL: usize = 2;
pub const K_METAL_MS: usize = 3;
pub const K_SPEC: usize = 4;
pub const K_DIFF: usize = 5;
pub const K_SSS: usize = 6;
pub const K_SSS_T: usize = 7;
pub const K_GLASS: usize = 8;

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
/// `x | 0`: truncate toward zero and wrap modulo 2³² (the JS ToInt32).
fn js_to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc().rem_euclid(4294967296.0);
    if m >= 2147483648.0 { (m - 4294967296.0) as i32 } else { m as i32 }
}
fn lum(c: [f64; 3]) -> f64 {
    0.2722 * c[0] + 0.6741 * c[1] + 0.0537 * c[2]
}

/// The material parameters (the JS `p` object).
#[derive(Debug, Clone, PartialEq)]
pub struct P {
    pub base: [f64; 3],
    pub spec: [f64; 3],
    pub tcol: [f64; 3],
    pub emis: [f64; 3],
    pub coat_col: [f64; 3],
    pub fuzz_col: [f64; 3],
    pub sss_col: [f64; 3],
    pub mut_: [f64; 3],
    pub sw: f64,
    pub rough: f64,
    pub ior: f64,
    pub metal: f64,
    pub trans: f64,
    pub flags: i32,
    pub thin: bool,
    pub diff_rough: f64,
    pub coat: f64,
    pub coat_rough: f64,
    pub coat_ior: f64,
    pub coat_dark: f64,
    pub aniso: f64,
    pub fuzz: f64,
    pub fuzz_rough: f64,
    pub film: f64,
    pub film_um: f64,
    pub film_ior: f64,
    pub sss: f64,
    pub sss_g: f64,
    pub disp: f64,
    pub opacity: f64,
    pub coat_aniso: f64,
    pub eta: f64,
    pub coat_ef: f64,
    pub cauchy_b: f64,
    pub beer: bool,
}
impl Default for P {
    fn default() -> P {
        P {
            base: [0.0; 3],
            spec: [0.0; 3],
            tcol: [0.0; 3],
            emis: [0.0; 3],
            coat_col: [0.0; 3],
            fuzz_col: [0.0; 3],
            sss_col: [0.0; 3],
            mut_: [0.0; 3],
            sw: 0.0,
            rough: 0.0,
            ior: 0.0,
            metal: 0.0,
            trans: 0.0,
            flags: 0,
            thin: false,
            diff_rough: 0.0,
            coat: 0.0,
            coat_rough: 0.0,
            coat_ior: 0.0,
            coat_dark: 0.0,
            aniso: 0.0,
            fuzz: 0.0,
            fuzz_rough: 0.0,
            film: 0.0,
            film_um: 0.0,
            film_ior: 0.0,
            sss: 0.0,
            sss_g: 0.0,
            disp: 0.0,
            opacity: 0.0,
            coat_aniso: 0.0,
            eta: 0.0,
            coat_ef: 0.0,
            cauchy_b: 0.0,
            beer: false,
        }
    }
}

/// Record (§ 6.4) → params. The derived words (14.z eta, 14.w coat E_F, 15 μt + Cauchy B) are filled by pt-pack.js.
pub fn params(rec: &[f64], o: usize, p: Option<P>) -> P {
    let mut p = p.unwrap_or_default();
    let r = |i: usize| rec[o + i];
    for k in 0..3 {
        p.base[k] = r(k) * r(3);
        p.spec[k] = r(4 + k);
        p.tcol[k] = r(12 + k);
        p.emis[k] = r(20 + k) * r(23);
        p.coat_col[k] = r(24 + k);
        p.fuzz_col[k] = r(32 + k);
        p.sss_col[k] = r(40 + k);
        p.mut_[k] = r(60 + k);
    }
    p.sw = r(7);
    p.rough = jmin(1.0, jmax(0.0, r(8)));
    p.ior = jmax(1.0001, r(9));
    p.metal = jmin(1.0, jmax(0.0, r(10)));
    p.trans = jmin(1.0, jmax(0.0, r(11)));
    p.flags = js_to_i32(r(15));
    p.thin = (p.flags & MAT_FLAG_THIN) != 0;
    p.diff_rough = jmin(1.0, jmax(0.0, r(19)));
    p.coat = jmin(1.0, jmax(0.0, r(27)));
    p.coat_rough = jmin(1.0, jmax(0.0, r(28)));
    p.coat_ior = jmax(1.0001, r(29));
    p.coat_dark = jmin(1.0, jmax(0.0, r(30)));
    p.aniso = jmin(1.0, jmax(0.0, r(31)));
    p.fuzz = jmin(1.0, jmax(0.0, r(35)));
    p.fuzz_rough = jmin(1.0, jmax(0.0, r(36)));
    p.film = jmin(1.0, jmax(0.0, r(37)));
    p.film_um = jmax(0.0, r(38));
    p.film_ior = jmax(1.0001, r(39));
    p.sss = jmin(1.0, jmax(0.0, r(43)));
    p.sss_g = jmin(1.0, jmax(-1.0, r(55)));
    p.disp = jmax(0.0, r(53));
    p.opacity = jmin(1.0, jmax(0.0, r(56)));
    p.coat_aniso = jmin(1.0, jmax(0.0, r(57)));
    let e58 = r(58);
    p.eta = jmax(1e-4, if e58 != 0.0 && !e58.is_nan() { e58 } else { p.ior });
    p.coat_ef = r(59);
    p.cauchy_b = r(63);
    p.beer = p.mut_[0] > 0.0 || p.mut_[1] > 0.0 || p.mut_[2] > 0.0;
    p
}

/// The relative IOR of the base interface for this side and dispersion channel (Cauchy n(λ) = A + B/λ², n(λ_d) = eta).
pub fn eta_for(p: &P, front: bool, chan: i64) -> f64 {
    let mut e = p.eta;
    if chan > 0 && p.cauchy_b > 0.0 {
        let l = LAMBDA_NM[(chan - 1) as usize] / 1000.0;
        let ld = 0.5876;
        e = jmax(1.0001, e - p.cauchy_b / (ld * ld) + p.cauchy_b / (l * l));
    }
    if front { e } else { 1.0 / e }
}

/// Is the path inside a transmissive solid (the back of a non-thin surface that transmits)?
pub fn inside_of(p: &P, front: bool) -> bool {
    !front && !p.thin && p.trans > 0.0
}

/// Layer weights and selection probabilities, by wo.
#[derive(Debug, Clone, Copy, Default)]
struct W {
    e_fuzz: f64,
    top_f: f64,
    e_coat: f64,
    eta_c: f64,
    base: f64,
    dark: f64,
    e_spec: f64,
    e_cond: f64,
    cond_avg: f64,
    r_spec: f64,
    ax: f64,
    ay: f64,
    cax: f64,
    cay: f64,
    eta: f64,
    eta_base: f64,
    f_avg: [f64; 3],
    f_ms: [f64; 3],
    pr: [f64; 9],
    tco: [f64; 3],
}

/// sqrt(coat_color)^(1/μt) for one path through the coat at cosine mu (μt: the refracted cosine inside the coat).
fn coat_pass(p: &P, mu: f64, out: &mut [f64; 3], acc: bool) {
    let s2 = jmax(0.0, 1.0 - mu * mu) / (p.coat_ior * p.coat_ior);
    let mt = jmax(1e-4, 1.0 - s2).sqrt();
    for k in 0..3 {
        let base = jmax(1e-6, jmax(0.0, p.coat_col[k]).sqrt());
        let t = base.jpow(1.0 / mt);
        out[k] = if acc { out[k] * t } else { t };
    }
}

/// Everything that depends on wo only: layer albedos, the darkening, the lobe selection probabilities (W.pr).
fn weigh(p: &P, front: bool, chan: i64, woz: f64) -> W {
    let t = tables();
    let mut w = W {
        top_f: 1.0,
        base: 1.0,
        dark: 1.0,
        cond_avg: 1.0,
        r_spec: 0.3,
        ax: 0.09,
        ay: 0.09,
        eta_c: 1.6,
        eta: 1.5,
        eta_base: 1.5,
        ..Default::default()
    };
    let mu = jmax(1e-4, woz);
    w.e_fuzz = if p.fuzz > 0.0 { lookup_fuzz(t, mu, p.fuzz_rough) } else { 0.0 };
    w.top_f = 1.0 - p.fuzz * w.e_fuzz;
    w.eta_c = p.coat_ior;
    w.e_coat = if p.coat > 0.0 { lookup_spec(t, mu, p.coat_rough, w.eta_c) } else { 0.0 };
    let ca = aniso_alphas(p.coat_rough, p.coat_aniso);
    w.cax = ca[0];
    w.cay = ca[1];
    // the base's specular roughness, roughened by a rough coat (OpenPBR)
    let (r_b, r_c) = (p.rough, p.coat_rough);
    w.r_spec = if p.coat > 0.0 {
        let r4 = r_b.jpow(4.0) + 2.0 * r_c.jpow(4.0);
        r_b + (jmin(1.0, r4.jpow(0.25)) - r_b) * p.coat
    } else {
        r_b
    };
    let a = aniso_alphas(w.r_spec, p.aniso);
    w.ax = a[0];
    w.ay = a[1];
    w.eta_base = eta_for(p, true, chan);
    w.eta = eta_for(p, front, chan);
    w.e_spec = lookup_spec(t, mu, w.r_spec, jmax(1.0001, w.eta_base));
    w.e_cond = lookup_cond(t, mu, w.r_spec);
    w.cond_avg = lookup_cond_avg(t, w.r_spec);
    for k in 0..3 {
        w.f_avg[k] = p.sw * f82_avg(p.base[k], p.spec[k]);
        w.f_ms[k] = (w.f_avg[k] * w.f_avg[k] * w.cond_avg) / jmax(1e-6, 1.0 - w.f_avg[k] * (1.0 - w.cond_avg));
    }
    // coat darkening (OpenPBR): Δ = (1 − K) / (1 − E_b·K), applied as lerp(1, Δ, C·δ)
    w.dark = 1.0;
    if p.coat > 0.0 && p.coat_dark > 0.0 {
        let f0s = jpow_js((w.eta_base - 1.0) / (w.eta_base + 1.0), 2.0);
        let xi_f = jmin(1.0, p.sw * f0s);
        let rb = (1.0 + (p.rough - 1.0) * xi_f) * (1.0 - p.metal) + p.rough * p.metal;
        let ks = fr_dielectric(mu, w.eta_c);
        let kr = 1.0 - (1.0 - p.coat_ef) / (w.eta_c * w.eta_c);
        let kk = ks + (kr - ks) * rb;
        let ediel = (1.0 - p.trans) * (f0s + (1.0 - f0s) * ((1.0 - p.sss) * lum(p.base) + p.sss * lum(p.sss_col))) + p.trans * f0s;
        let eb = ediel * (1.0 - p.metal) + p.metal * lum(p.base) * p.sw;
        let delta = (1.0 - kk) / jmax(1e-6, 1.0 - eb * kk);
        w.dark = 1.0 + (delta - 1.0) * p.coat * p.coat_dark;
    }
    coat_pass(p, mu, &mut w.tco, false);
    coat_pass(p, mu, &mut w.tco, true); // both paths at μo, for the selection only
    w.base = w.top_f * ((1.0 - p.coat) + p.coat * lum(w.tco) * (1.0 - w.e_coat)) * w.dark;
    // selection probabilities ∝ each lobe's expected contribution (by wo)
    let pr = &mut w.pr;
    let bw = w.base;
    let diel = (1.0 - p.metal) * bw;
    let opaque = diel * (1.0 - p.trans);
    let rest = opaque * (1.0 - w.e_spec);
    pr[K_FUZZ] = p.fuzz * w.e_fuzz * jmax(0.05, lum(p.fuzz_col));
    pr[K_COAT] = w.top_f * p.coat * w.e_coat;
    pr[K_METAL] = p.metal * bw * w.e_cond * jmax(0.05, lum(w.f_avg));
    pr[K_METAL_MS] = p.metal * bw * (1.0 - w.e_cond) * lum(w.f_ms);
    pr[K_SPEC] = opaque * w.e_spec * jmax(0.05, lum(p.spec));
    pr[K_DIFF] = rest * (1.0 - p.sss) * jmax(0.02, lum(p.base));
    let sss_l = rest * p.sss * jmax(0.02, lum(p.sss_col));
    pr[K_SSS] = if p.thin { sss_l * (1.0 - p.sss_g) / 2.0 } else { sss_l };
    pr[K_SSS_T] = if p.thin { sss_l * (1.0 + p.sss_g) / 2.0 } else { 0.0 };
    pr[K_GLASS] = diel * p.trans;
    // inside a transmissive solid only the dielectric interface acts; an opaque surface shades two-sided
    if inside_of(p, front) {
        pr.fill(0.0);
        pr[K_GLASS] = 1.0;
    }
    let mut s = 0.0;
    for k in 0..9 {
        s += pr[k];
    }
    if s > 0.0 {
        for k in 0..9 {
            pr[k] /= s;
        }
    }
    w
}
fn jpow_js(a: f64, b: f64) -> f64 {
    a.jpow(b)
}

/// Fresnel of the base's dielectric specular layer, thin film included, per channel.
fn spec_f(p: &P, w: &W, c: f64) -> [f64; 3] {
    let f = fr_dielectric(c, w.eta_base);
    let mut out = [0.0; 3];
    for k in 0..3 {
        out[k] = if p.film > 0.0 { f + (thin_film(c, 1.0, p.film_ior, w.eta_base, p.film_um, LAMBDA_NM[k], -1.0) - f) * p.film } else { f };
    }
    out
}
/// Metal Fresnel (F82-tint × specular_weight), thin film included, per channel.
fn metal_f(p: &P, c: f64) -> [f64; 3] {
    let mut out = [0.0; 3];
    for k in 0..3 {
        let f = p.sw * f82(p.base[k], p.spec[k], c);
        out[k] = if p.film > 0.0 { f + (thin_film(c, 1.0, p.film_ior, 1.0, p.film_um, LAMBDA_NM[k], f) - f) * p.film } else { f };
    }
    out
}
fn thin_r(f: f64) -> f64 {
    (2.0 * f) / (1.0 + f)
}

/// The full non-delta mixture: out[3..6] = f·|cos θi| (rgb) and out[6] = pdf. `mask`: which lobes add to f (CAT).
pub fn eval_bsdf(p: &P, front: bool, chan: i64, wo: [f64; 3], wi: [f64; 3], out: &mut [f64; 9], mask: u8) {
    out[3] = 0.0;
    out[4] = 0.0;
    out[5] = 0.0;
    out[6] = 0.0;
    let m_d = (mask & 1) != 0;
    let m_s = (mask & 2) != 0;
    let m_t = (mask & 4) != 0;
    let co = wo[2];
    let ci = wi[2];
    if co <= 0.0 || ci == 0.0 {
        return;
    }
    let w = weigh(p, front, chan, co);
    let pr = w.pr;
    let inside = inside_of(p, front);
    let (mut fr, mut fg, mut fb, mut pdf) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let acos = ci.abs();
    // the base's layer factor for this pair of directions (T_coat through both paths)
    let mut tc = [0.0; 3];
    coat_pass(p, co, &mut tc, false);
    coat_pass(p, acos, &mut tc, true);
    let w_t = if inside { 1.0 } else { (1.0 - p.metal) * p.trans };
    let mut bfc = [0.0; 3];
    for k in 0..3 {
        bfc[k] = if inside { 1.0 } else { w.top_f * ((1.0 - p.coat) + p.coat * tc[k] * (1.0 - w.e_coat)) * w.dark };
    }
    if ci > 0.0 {
        let mut hx = wo[0] + wi[0];
        let mut hy = wo[1] + wi[1];
        let mut hz = wo[2] + wi[2];
        let hl = hypot3(hx, hy, hz);
        if hl > 0.0 {
            hx /= hl;
            hy /= hl;
            hz /= hl;
            let h = [hx, hy, hz];
            let odm = wo[0] * hx + wo[1] * hy + wo[2] * hz;
            // fuzz
            if !inside && p.fuzz > 0.0 && m_d {
                let f = p.fuzz * charlie_d(hz, p.fuzz_rough) * charlie_v(ci, co) * ci;
                fr += f * p.fuzz_col[0];
                fg += f * p.fuzz_col[1];
                fb += f * p.fuzz_col[2];
            }
            // coat
            if !inside && p.coat > 0.0 && jmax(w.cax, w.cay) >= MIN_ALPHA && odm > 0.0 {
                let f = if m_s {
                    w.top_f * p.coat * ggxd(hx, hy, hz, w.cax, w.cay) * ggx_g2(wo, wi, w.cax, w.cay) / (4.0 * co)
                        * fr_dielectric(odm, w.eta_c)
                } else {
                    0.0
                };
                fr += f;
                fg += f;
                fb += f;
                pdf += pr[K_COAT] * ggx_dv(wo, h, w.cax, w.cay) / (4.0 * odm);
            }
            if jmax(w.ax, w.ay) >= MIN_ALPHA && odm > 0.0 {
                let dg = ggxd(hx, hy, hz, w.ax, w.ay) * ggx_g2(wo, wi, w.ax, w.ay) / (4.0 * co);
                let pv = ggx_dv(wo, h, w.ax, w.ay) / (4.0 * odm);
                if !inside && p.metal > 0.0 {
                    let fc = metal_f(p, odm);
                    if m_s {
                        fr += bfc[0] * p.metal * dg * fc[0];
                        fg += bfc[1] * p.metal * dg * fc[1];
                        fb += bfc[2] * p.metal * dg * fc[2];
                    }
                    pdf += pr[K_METAL] * pv;
                }
                if !inside && pr[K_SPEC] > 0.0 {
                    let fc = spec_f(p, &w, odm);
                    let w0 = if m_s { (1.0 - p.metal) * (1.0 - p.trans) * dg } else { 0.0 };
                    fr += bfc[0] * w0 * fc[0] * p.spec[0];
                    fg += bfc[1] * w0 * fc[1] * p.spec[1];
                    fb += bfc[2] * w0 * fc[2] * p.spec[2];
                    pdf += pr[K_SPEC] * pv;
                }
                if w_t > 0.0 {
                    // the coupled dielectric's reflection
                    let f = if p.thin { thin_r(fr_dielectric(odm, w.eta_base)) } else { fr_dielectric(odm, w.eta) };
                    let w0 = if m_s { w_t * dg * f } else { 0.0 };
                    fr += bfc[0] * w0 * p.spec[0];
                    fg += bfc[1] * w0 * p.spec[1];
                    fb += bfc[2] * w0 * p.spec[2];
                    pdf += pr[K_GLASS] * pv * f;
                }
            }
        }
        if !inside {
            // metal multiple scattering (Kulla–Conty)
            if p.metal > 0.0 {
                let eo = w.e_cond;
                let ei = lookup_cond(tables(), ci, w.r_spec);
                let k0 = if m_s { p.metal * (1.0 - eo) * (1.0 - ei) / (PI * jmax(1e-6, 1.0 - w.cond_avg)) * ci } else { 0.0 };
                fr += bfc[0] * k0 * w.f_ms[0];
                fg += bfc[1] * k0 * w.f_ms[1];
                fb += bfc[2] * k0 * w.f_ms[2];
                pdf += pr[K_METAL_MS] * ci * INV_PI;
            }
            // diffuse (EON) and subsurface, under the specular layer
            let under = if m_d { (1.0 - p.metal) * (1.0 - p.trans) * (1.0 - w.e_spec) } else { 0.0 };
            if under > 0.0 {
                if p.sss < 1.0 {
                    for k in 0..3 {
                        let f = bfc[k] * under * (1.0 - p.sss) * eon_eval(p.base[k], p.diff_rough, wo, wi) * ci;
                        if k == 0 {
                            fr += f;
                        } else if k == 1 {
                            fg += f;
                        } else {
                            fb += f;
                        }
                    }
                }
                if p.sss > 0.0 {
                    let s = under * p.sss * INV_PI * ci * (if p.thin { (1.0 - p.sss_g) / 2.0 } else { 1.0 });
                    fr += bfc[0] * s * p.sss_col[0];
                    fg += bfc[1] * s * p.sss_col[1];
                    fb += bfc[2] * s * p.sss_col[2];
                }
            }
            pdf += (pr[K_DIFF] + pr[K_SSS] + pr[K_FUZZ]) * ci * INV_PI;
        }
    } else {
        // transmission (wi below)
        let under = (1.0 - p.metal) * (1.0 - p.trans) * (1.0 - w.e_spec);
        if p.thin && p.sss > 0.0 && under > 0.0 {
            let s = if m_t { under * p.sss * INV_PI * acos * (1.0 + p.sss_g) / 2.0 } else { 0.0 };
            fr += bfc[0] * s * p.sss_col[0];
            fg += bfc[1] * s * p.sss_col[1];
            fb += bfc[2] * s * p.sss_col[2];
            pdf += pr[K_SSS_T] * acos * INV_PI;
        }
        if w_t > 0.0 && jmax(w.ax, w.ay) >= MIN_ALPHA {
            let tint = |k: usize| if p.beer { 1.0 } else { p.tcol[k] };
            if p.thin {
                let wr = [wi[0], wi[1], -wi[2]];
                let mut hx = wo[0] + wr[0];
                let mut hy = wo[1] + wr[1];
                let mut hz = wo[2] + wr[2];
                let hl = hypot3(hx, hy, hz);
                if hl > 0.0 {
                    hx /= hl;
                    hy /= hl;
                    hz /= hl;
                    let h = [hx, hy, hz];
                    let odm = wo[0] * hx + wo[1] * hy + wo[2] * hz;
                    if odm > 0.0 {
                        let tt = 1.0 - thin_r(fr_dielectric(odm, w.eta_base));
                        let k0 = if m_t { w_t * ggxd(hx, hy, hz, w.ax, w.ay) * ggx_g2(wo, wr, w.ax, w.ay) / (4.0 * co) * tt } else { 0.0 };
                        fr += bfc[0] * k0 * tint(0);
                        fg += bfc[1] * k0 * tint(1);
                        fb += bfc[2] * k0 * tint(2);
                        pdf += pr[K_GLASS] * ggx_dv(wo, h, w.ax, w.ay) / (4.0 * odm) * tt;
                    }
                }
            } else {
                let eta = w.eta;
                let mut mx = wi[0] * eta + wo[0];
                let mut my = wi[1] * eta + wo[1];
                let mut mz = wi[2] * eta + wo[2];
                let ml = hypot3(mx, my, mz);
                if ml > 0.0 {
                    mx /= ml;
                    my /= ml;
                    mz /= ml;
                    if mz < 0.0 {
                        mx = -mx;
                        my = -my;
                        mz = -mz;
                    }
                    let h = [mx, my, mz];
                    let idm = wi[0] * mx + wi[1] * my + wi[2] * mz;
                    let odm = wo[0] * mx + wo[1] * my + wo[2] * mz;
                    if idm < 0.0 && odm > 0.0 {
                        let tt = 1.0 - fr_dielectric(odm, eta);
                        let denom = idm + odm / eta;
                        let d2 = denom * denom;
                        let f = (tt * ggxd(mx, my, mz, w.ax, w.ay) * ggx_g2(wo, wi, w.ax, w.ay) * (idm * odm).abs())
                            / (acos * co * d2)
                            / (eta * eta);
                        let k0 = if m_t { w_t * f * acos } else { 0.0 };
                        fr += bfc[0] * k0 * tint(0);
                        fg += bfc[1] * k0 * tint(1);
                        fb += bfc[2] * k0 * tint(2);
                        pdf += pr[K_GLASS] * ggx_dv(wo, h, w.ax, w.ay) * (idm.abs() / d2) * tt;
                    }
                }
            }
        }
    }
    out[3] = fr;
    out[4] = fg;
    out[5] = fb;
    out[6] = pdf;
}

/// The render-element category of lobe k going to wi (the glass: reflection = specular, through = transmission).
fn cat_of(k: usize, wiz: f64) -> u8 {
    if k == K_FUZZ || k == K_DIFF || k == K_SSS {
        CAT_DIFFUSE
    } else if k == K_SSS_T {
        CAT_TRANSMISSION
    } else if k == K_GLASS && wiz < 0.0 {
        CAT_TRANSMISSION
    } else {
        CAT_SPECULAR
    }
}

fn base_fac(p: &P, w: &W, wo: [f64; 3], inside: bool, mui: f64) -> [f64; 3] {
    let mut tc = [0.0; 3];
    coat_pass(p, wo[2], &mut tc, false);
    coat_pass(p, mui, &mut tc, true);
    for c in 0..3 {
        tc[c] = if inside { 1.0 } else { w.top_f * ((1.0 - p.coat) + p.coat * tc[c] * (1.0 - w.e_coat)) * w.dark };
    }
    tc
}

fn delta_out(out: &mut [f64; 9], wi: [f64; 3], r: f64, g: f64, b: f64, pk: f64, k: usize) -> bool {
    out[0] = wi[0];
    out[1] = wi[1];
    out[2] = wi[2];
    out[3] = r / pk;
    out[4] = g / pk;
    out[5] = b / pk;
    out[6] = 0.0;
    out[7] = 1.0;
    out[8] = cat_of(k, wi[2]) as f64;
    true
}

/// Sample a direction. out = [wi xyz, weight rgb, pdf (0 for a delta), delta (0/1), the sampled lobe's CAT].
pub fn sample_bsdf(p: &P, front: bool, chan: i64, wo: [f64; 3], u1: f64, u2: f64, u_l: f64, out: &mut [f64; 9]) -> bool {
    out[7] = 0.0;
    if wo[2] <= 0.0 {
        return false;
    }
    let w = weigh(p, front, chan, wo[2]);
    let pr = w.pr;
    let inside = inside_of(p, front);
    let mut k = 8usize;
    let mut acc = 0.0;
    let mut u = u_l;
    for i in 0..9 {
        if pr[i] > 0.0 && u < acc + pr[i] {
            k = i;
            u = (u - acc) / pr[i];
            break;
        }
        acc += pr[i];
    }
    if !(pr[k] > 0.0) {
        return false;
    }
    let mirror = |wo: [f64; 3]| -> [f64; 3] { [-wo[0], -wo[1], wo[2]] };
    let cosine = |down: bool| -> [f64; 3] {
        let r = u1.sqrt();
        let ph = 2.0 * PI * u2;
        [r * ph.jcos(), r * ph.jsin(), jmax(0.0, 1.0 - u1).sqrt() * (if down { -1.0 } else { 1.0 })]
    };
    let mut wi: [f64; 3];
    if k == K_FUZZ || k == K_METAL_MS || k == K_DIFF || k == K_SSS {
        wi = cosine(false);
    } else if k == K_SSS_T {
        wi = cosine(true);
    } else if k == K_COAT {
        if jmax(w.cax, w.cay) < MIN_ALPHA {
            wi = mirror(wo);
            let f = w.top_f * p.coat * fr_dielectric(wo[2], w.eta_c);
            return delta_out(out, wi, f, f, f, pr[k], k);
        }
        let m = sample_vndf(wo, w.cax, w.cay, u1, u2);
        let d = wo[0] * m[0] + wo[1] * m[1] + wo[2] * m[2];
        wi = [2.0 * d * m[0] - wo[0], 2.0 * d * m[1] - wo[1], 2.0 * d * m[2] - wo[2]];
    } else if k == K_METAL || k == K_SPEC {
        if jmax(w.ax, w.ay) < MIN_ALPHA {
            wi = mirror(wo);
            let bfc = base_fac(p, &w, wo, inside, wo[2]);
            if k == K_METAL {
                let fc = metal_f(p, wo[2]);
                return delta_out(out, wi, bfc[0] * p.metal * fc[0], bfc[1] * p.metal * fc[1], bfc[2] * p.metal * fc[2], pr[k], k);
            }
            let fc = spec_f(p, &w, wo[2]);
            let w0 = (1.0 - p.metal) * (1.0 - p.trans);
            return delta_out(
                out,
                wi,
                bfc[0] * w0 * fc[0] * p.spec[0],
                bfc[1] * w0 * fc[1] * p.spec[1],
                bfc[2] * w0 * fc[2] * p.spec[2],
                pr[k],
                k,
            );
        }
        let m = sample_vndf(wo, w.ax, w.ay, u1, u2);
        let d = wo[0] * m[0] + wo[1] * m[1] + wo[2] * m[2];
        wi = [2.0 * d * m[0] - wo[0], 2.0 * d * m[1] - wo[1], 2.0 * d * m[2] - wo[2]];
    } else {
        // the coupled dielectric (glass)
        let eta = w.eta;
        let smooth = jmax(w.ax, w.ay) < MIN_ALPHA;
        let w0 = if inside { 1.0 } else { (1.0 - p.metal) * p.trans };
        if smooth {
            let f = if p.thin { thin_r(fr_dielectric(wo[2], w.eta_base)) } else { fr_dielectric(wo[2], eta) };
            if u < f {
                wi = mirror(wo);
                let bfc = base_fac(p, &w, wo, inside, wo[2]);
                return delta_out(
                    out,
                    wi,
                    bfc[0] * w0 * f * p.spec[0] / f,
                    bfc[1] * w0 * f * p.spec[1] / f,
                    bfc[2] * w0 * f * p.spec[2] / f,
                    pr[k],
                    k,
                );
            }
            let tc = if p.beer { [1.0, 1.0, 1.0] } else { p.tcol };
            if p.thin {
                wi = [-wo[0], -wo[1], -wo[2]];
                let bfc = base_fac(p, &w, wo, inside, wo[2]);
                return delta_out(out, wi, bfc[0] * w0 * tc[0], bfc[1] * w0 * tc[1], bfc[2] * w0 * tc[2], pr[k], k);
            }
            let mut t = [0.0; 3];
            if !refract(wo, [0.0, 0.0, 1.0], eta, &mut t) {
                wi = mirror(wo);
                let bfc = base_fac(p, &w, wo, inside, wo[2]);
                return delta_out(out, wi, bfc[0] * w0, bfc[1] * w0, bfc[2] * w0, pr[k], k);
            }
            wi = t;
            let s = 1.0 / (eta * eta);
            let bfc = base_fac(p, &w, wo, inside, wi[2].abs());
            return delta_out(out, wi, bfc[0] * w0 * tc[0] * s, bfc[1] * w0 * tc[1] * s, bfc[2] * w0 * tc[2] * s, pr[k], k);
        }
        let m = sample_vndf(wo, w.ax, w.ay, u1, u2);
        let d = wo[0] * m[0] + wo[1] * m[1] + wo[2] * m[2];
        let f = if p.thin { thin_r(fr_dielectric(d, w.eta_base)) } else { fr_dielectric(d, eta) };
        if u < f {
            wi = [2.0 * d * m[0] - wo[0], 2.0 * d * m[1] - wo[1], 2.0 * d * m[2] - wo[2]];
        } else if p.thin {
            wi = [2.0 * d * m[0] - wo[0], 2.0 * d * m[1] - wo[1], -(2.0 * d * m[2] - wo[2])];
        } else {
            let mut t = [0.0; 3];
            if !refract(wo, m, eta, &mut t) {
                return false;
            }
            wi = t;
        }
    }
    let l = hypot3(wi[0], wi[1], wi[2]);
    if !(l > 0.0) {
        return false;
    }
    wi[0] /= l;
    wi[1] /= l;
    wi[2] /= l;
    let mut ev = [0.0; 9];
    eval_bsdf(p, front, chan, wo, wi, &mut ev, CAT_ALL);
    if !(ev[6] > 0.0) {
        return false;
    }
    out[0] = wi[0];
    out[1] = wi[1];
    out[2] = wi[2];
    out[3] = ev[3] / ev[6];
    out[4] = ev[4] / ev[6];
    out[5] = ev[5] / ev[6];
    out[6] = ev[6];
    out[7] = 0.0;
    out[8] = cat_of(k, wi[2]) as f64;
    true
}

/// The emitted radiance (rgb, the scene's scale) seen at cosine mu: emission_color × luminance, under the coat (OpenPBR).
pub fn emitted(p: &P, mu: f64, scale: f64) -> [f64; 3] {
    if !(p.emis[0] > 0.0 || p.emis[1] > 0.0 || p.emis[2] > 0.0) {
        return [0.0, 0.0, 0.0];
    }
    let mut tc = [0.0; 3];
    coat_pass(p, jmax(1e-4, mu), &mut tc, false);
    let mut out = [0.0; 3];
    for k in 0..3 {
        out[k] = p.emis[k] * scale * (1.0 + (tc[k] - 1.0) * p.coat);
    }
    out
}
