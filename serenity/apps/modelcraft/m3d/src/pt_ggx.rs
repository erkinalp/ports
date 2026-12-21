//! render/pt-ggx.js — the surface-scattering pieces the OpenPBR model is built from (0.7 RN.2; RENDER-SPEC § 5.1). No DOM.
//! Ported from `modelcraft-v0.14.0/app/render/pt-ggx.js`: LAMBDA_NM, fr_dielectric, schlick, f82, f82_avg, modulated_eta,
//! thin_film (Airy reflectance, metal base with phase π when metal_r ≥ 0), aniso_alphas, ggxd, ggx_lambda, ggx_g1, ggx_g2,
//! ggx_dv, sample_vndf (Heitz 2018), refract (Snell, false on total internal reflection, out written only on success),
//! charlie_d, charlie_v, eon_albedo, eon_avg, eon_eval (Fujii Oren–Nayar + EON energy compensation).

use std::f64::consts::PI;

use crate::js;
use crate::jsmath::JsMath;

pub const LAMBDA_NM: [f64; 3] = [650.0, 550.0, 450.0];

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
fn js_sign(x: f64) -> f64 {
    if x.is_nan() {
        f64::NAN
    } else if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}
/// `x || 1` for Math.hypot results (0 and NaN are falsy).
fn or1(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 1.0 } else { x }
}

/// Unpolarised Fresnel of a dielectric interface (eta = n_t / n_i; cos may be < 0).
pub fn fr_dielectric(cos_i: f64, eta: f64) -> f64 {
    let mut c = jmin(1.0, jmax(-1.0, cos_i));
    let mut eta = eta;
    if c < 0.0 {
        eta = 1.0 / eta;
        c = -c;
    }
    let s2 = 1.0 - c * c;
    let t2 = s2 / (eta * eta);
    if t2 >= 1.0 {
        return 1.0;
    }
    let ct = (1.0 - t2).sqrt();
    let rpa = (eta * c - ct) / (eta * c + ct);
    let rpe = (c - eta * ct) / (c + eta * ct);
    (rpa * rpa + rpe * rpe) / 2.0
}

/// Metal Fresnel, Schlick.
pub fn schlick(f0: f64, c: f64) -> f64 {
    f0 + (1.0 - f0) * jpow_js(1.0 - jmin(1.0, jmax(0.0, c)), 5.0)
}
fn jpow_js(a: f64, b: f64) -> f64 {
    a.jpow(b)
}

fn mu_bar() -> f64 {
    1.0 / 7.0
}
fn f82_k() -> f64 {
    mu_bar() * jpow_js(1.0 - mu_bar(), 6.0)
}

/// OpenPBR metal F82-tint, one channel: F_S(μ) − μ(1−μ)⁶ / F82_K · (F_S(μ̄) − tint·F_S(μ̄)), μ̄ = 1/7.
pub fn f82(f0: f64, tint: f64, c: f64) -> f64 {
    let c = jmin(1.0, jmax(0.0, c));
    let fs = schlick(f0, c);
    let fb = schlick(f0, mu_bar());
    jmax(0.0, fs - ((c * jpow_js(1.0 - c, 6.0)) / f82_k()) * (fb - tint * fb))
}
/// Its cosine-weighted hemispherical average (closed form).
pub fn f82_avg(f0: f64, tint: f64) -> f64 {
    let fb = schlick(f0, mu_bar());
    jmax(0.0, f0 + (1.0 - f0) / 21.0 - (1.0 / 126.0 / f82_k()) * (fb - tint * fb))
}

/// OpenPBR's specular_weight rule: F0 × weight through a modified IOR ratio.
pub fn modulated_eta(eta: f64, weight: f64) -> f64 {
    if weight == 1.0 {
        return eta;
    }
    let fs = jpow_js((1.0 - eta) / (1.0 + eta), 2.0);
    if !(fs > 0.0) {
        return eta;
    }
    let xi = jmin(jmax(0.0, weight), 1.0 / fs);
    let eps = js_sign(eta - 1.0) * (xi * fs).sqrt();
    jmin(1e4, jmax(1e-4, (1.0 + eps) / (1.0 - eps)))
}

/// Airy reflectance of a film (eta_f, d_um) between eta1 and eta3 at lambda_nm; with metal_r ≥ 0 the base is a conductor
/// of that reflectance (phase π).
pub fn thin_film(cos1: f64, eta1: f64, eta_f: f64, eta3: f64, d_um: f64, lambda_nm: f64, metal_r: f64) -> f64 {
    let c1 = jmin(1.0, jmax(0.0, cos1));
    let s1 = 1.0 - c1 * c1;
    let s2 = (eta1 * eta1 * s1) / (eta_f * eta_f);
    if s2 >= 1.0 {
        return 1.0; // total reflection at the film
    }
    let c2 = (1.0 - s2).sqrt();
    let r12s = (eta1 * c1 - eta_f * c2) / (eta1 * c1 + eta_f * c2);
    let r12p = (eta_f * c1 - eta1 * c2) / (eta_f * c1 + eta1 * c2);
    let (r23s, r23p);
    if metal_r >= 0.0 {
        let v = -jmin(1.0, metal_r).sqrt();
        r23s = v;
        r23p = v;
    } else {
        let s3 = (eta1 * eta1 * s1) / (eta3 * eta3);
        if s3 >= 1.0 {
            r23s = 1.0;
            r23p = 1.0;
        } else {
            let c3 = (1.0 - s3).sqrt();
            r23s = (eta_f * c2 - eta3 * c3) / (eta_f * c2 + eta3 * c3);
            r23p = (eta3 * c2 - eta_f * c3) / (eta3 * c2 + eta_f * c3);
        }
    }
    let phi = ((4.0 * PI) / lambda_nm) * eta_f * d_um * 1000.0 * c2;
    let cp = phi.jcos();
    let r = |a: f64, b: f64| (a * a + b * b + 2.0 * a * b * cp) / (1.0 + a * a * b * b + 2.0 * a * b * cp);
    jmin(1.0, jmax(0.0, (r(r12s, r23s) + r(r12p, r23p)) / 2.0))
}

/// OpenPBR: αt = r²·√(2 / (1 + (1 − a)²)), αb = (1 − a)·αt.
pub fn aniso_alphas(rough: f64, aniso: f64) -> [f64; 2] {
    let r2 = jpow_js(jmax(0.0, jmin(1.0, rough)), 2.0);
    let a = jmax(0.0, jmin(1.0, aniso));
    if a == 0.0 || a.is_nan() {
        return [r2, r2];
    }
    let at = jmin(1.0, r2 * (2.0 / (1.0 + (1.0 - a) * (1.0 - a))).sqrt());
    [at, (1.0 - a) * at]
}

/// Anisotropic GGX (Trowbridge–Reitz) D.
pub fn ggxd(mx: f64, my: f64, mz: f64, ax: f64, ay: f64) -> f64 {
    if mz <= 0.0 {
        return 0.0;
    }
    let x = mx / ax;
    let y = my / ay;
    let d = x * x + y * y + mz * mz;
    1.0 / (PI * ax * ay * d * d)
}
/// Smith's Lambda for GGX.
pub fn ggx_lambda(wx: f64, wy: f64, wz: f64, ax: f64, ay: f64) -> f64 {
    let c2 = wz * wz;
    if c2 <= 0.0 {
        return 1e9;
    }
    ((1.0 + (ax * ax * wx * wx + ay * ay * wy * wy) / c2).sqrt() - 1.0) / 2.0
}
/// G1 of one direction.
pub fn ggx_g1(w: [f64; 3], ax: f64, ay: f64) -> f64 {
    1.0 / (1.0 + ggx_lambda(w[0], w[1], w[2], ax, ay))
}
/// Height-correlated Smith G2.
pub fn ggx_g2(wo: [f64; 3], wi: [f64; 3], ax: f64, ay: f64) -> f64 {
    1.0 / (1.0 + ggx_lambda(wo[0], wo[1], wo[2], ax, ay) + ggx_lambda(wi[0], wi[1], wi[2], ax, ay))
}
/// D_v(wo, m) = G1(wo) / cos θo · D(m) · |wo·m|.
pub fn ggx_dv(wo: [f64; 3], m: [f64; 3], ax: f64, ay: f64) -> f64 {
    (ggx_g1(wo, ax, ay) / jmax(1e-12, wo[2].abs())) * ggxd(m[0], m[1], m[2], ax, ay) * (wo[0] * m[0] + wo[1] * m[1] + wo[2] * m[2]).abs()
}

/// Heitz 2018 (anisotropic) visible-normal sampling; wo.z ≥ 0 → the microfacet normal.
pub fn sample_vndf(wo: [f64; 3], ax: f64, ay: f64, u1: f64, u2: f64) -> [f64; 3] {
    let mut hx = ax * wo[0];
    let mut hy = ay * wo[1];
    let mut hz = wo[2];
    let hl = or1(js::hypot3(hx, hy, hz));
    hx /= hl;
    hy /= hl;
    hz /= hl;
    let (mut t1x, mut t1y) = (1.0, 0.0);
    if hz < 0.99999 {
        let l = or1(js::hypot2(hx, hy));
        t1x = -hy / l;
        t1y = hx / l;
    }
    let t2x = -hz * t1y;
    let t2y = hz * t1x;
    let t2z = hx * t1y - hy * t1x;
    let r = u1.sqrt();
    let phi = 2.0 * PI * u2;
    let p1 = r * phi.jcos();
    let s = 0.5 * (1.0 + hz);
    let p2 = (1.0 - s) * jmax(0.0, 1.0 - p1 * p1).sqrt() + s * r * phi.jsin();
    let p3 = jmax(0.0, 1.0 - p1 * p1 - p2 * p2).sqrt();
    let nx = p1 * t1x + p2 * t2x + p3 * hx;
    let ny = p1 * t1y + p2 * t2y + p3 * hy;
    let nz = p2 * t2z + p3 * hz;
    let mx = ax * nx;
    let my = ay * ny;
    let mz = jmax(1e-6, nz);
    let ml = js::hypot3(mx, my, mz);
    [mx / ml, my / ml, mz / ml]
}

/// Snell refraction (eta = n_t / n_i): writes out and returns true, or false on total internal reflection.
pub fn refract(wo: [f64; 3], m: [f64; 3], eta: f64, out: &mut [f64; 3]) -> bool {
    let c = wo[0] * m[0] + wo[1] * m[1] + wo[2] * m[2];
    let t2 = jmax(0.0, 1.0 - c * c) / (eta * eta);
    if t2 >= 1.0 {
        return false;
    }
    let ct = (1.0 - t2).sqrt();
    for k in 0..3 {
        out[k] = -wo[k] / eta + (c / eta - ct) * m[k];
    }
    true
}

/// The fuzz lobe's D (Charlie sheen).
pub fn charlie_d(cos_m: f64, rough: f64) -> f64 {
    let a = jmax(0.07, rough);
    let inv = 1.0 / a;
    let s2 = jmax(0.0, 1.0 - cos_m * cos_m);
    ((2.0 + inv) * jpow_js(s2, inv * 0.5)) / (2.0 * PI)
}
/// Its visibility term.
pub fn charlie_v(nl: f64, nv: f64) -> f64 {
    1.0 / (4.0 * jmax(1e-6, nl + nv - nl * nv))
}

fn eon_c1() -> f64 {
    0.5 - 2.0 / (3.0 * PI)
}
fn eon_c2() -> f64 {
    2.0 / 3.0 - 28.0 / (15.0 * PI)
}
const EON_G: [f64; 4] = [0.0571085289, 0.491881867, -0.332181442, 0.0714429953];

/// Ê_F(μ): the paper's polynomial approximation (< 0.1% error).
pub fn eon_albedo(mu: f64, r: f64) -> f64 {
    let m = 1.0 - jmin(1.0, jmax(0.0, mu));
    let g_over_pi = m * (EON_G[0] + m * (EON_G[1] + m * (EON_G[2] + m * EON_G[3])));
    (1.0 + r * g_over_pi) / (1.0 + eon_c1() * r)
}
/// Its hemispherical average.
pub fn eon_avg(r: f64) -> f64 {
    (1.0 + eon_c2() * r) / (1.0 + eon_c1() * r)
}
/// f (one channel) for local wo, wi (z up, both above); rho = the base colour; r = base_diffuse_roughness.
pub fn eon_eval(rho: f64, r: f64, wo: [f64; 3], wi: [f64; 3]) -> f64 {
    let (mo, mi) = (wo[2], wi[2]);
    if mo <= 0.0 || mi <= 0.0 {
        return 0.0;
    }
    let af = 1.0 / (1.0 + eon_c1() * r);
    let s = wo[0] * wi[0] + wo[1] * wi[1] + wo[2] * wi[2] - mo * mi;
    let s_over_t = if s > 0.0 { s / jmax(mo, mi) } else { s };
    let fss = (rho / PI) * af * (1.0 + r * s_over_t);
    if !(r > 0.0) {
        return fss;
    }
    let avg = af * (1.0 + eon_c2() * r);
    let rho_ms = (rho * rho * avg) / (1.0 - rho * (1.0 - avg));
    let eo = eon_albedo(mo, r);
    let ei = eon_albedo(mi, r);
    let eps = 1e-7;
    fss + (rho_ms / PI) * (jmax(eps, 1.0 - eo) * jmax(eps, 1.0 - ei)) / jmax(eps, 1.0 - avg)
}
