//! render/pt-pack.js — the adapter's plain scene → the buffers every path-tracing kernel reads (RENDER-SPEC § 6; 0.7
//! RN.1). This module holds the DOM-free core of `modelcraft-v0.14.0/app/render/pt-pack.js`: `OPENPBR_DEFAULTS`,
//! `recordFrom`, `finishRecord`, `openpbrRecord`, `emissionOf`, `portalsFrom`, `buildLights`, `invert4`, `farPlane`,
//! `basis` and `setCamera`. (The three.js geometry baker, `materialRecord`/`appLightParts` and `packScene` — which need
//! looks.js/materials.js/textures.js and three BufferGeometry accessors — are still to port.)

use std::collections::HashMap;
use std::f64::consts::PI;

use crate::js::{hypot3, max, min, or, round, truthy};
use crate::jsmath::JsMath;
use crate::pt_camera::{camera_words, level_camera};
use crate::pt_ggx::{fr_dielectric, modulated_eta};
use crate::pt_lighttree::{LightItem, LightTree, build_light_tree};
use crate::pt_sky::{EnvMap, EnvTables, env_tables};
use crate::pt_spec::{
    IES_PHI, IES_THETA, LIGHT, LIGHT_SCALE, MAT_FLAG, MAX_GROUPS, MAX_PORTALS, MAX_TRI_LIGHTS, MIN_ALPHA, SUN_HALF_ANGLE_DEG, hex_to_ap1,
};
use serde_json::Value;

fn hw(name: &str) -> usize {
    crate::pt_spec::HW.iter().find(|(k, _)| *k == name).map(|(_, v)| *v as usize).unwrap_or(0)
}
fn light_kind(name: &str) -> f64 {
    LIGHT.iter().find(|(k, _)| *k == name).map_or(0.0, |(_, v)| *v as f64)
}
fn flag(name: &str) -> i64 {
    MAT_FLAG.iter().find(|(k, _)| *k == name).map(|(_, v)| *v).unwrap_or(0)
}

// ---- OpenPBR records ----
/// A named parameter value (`recordFrom(o)`): a number, a boolean, an AP1/linear colour triple or a string.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    N(f64),
    B(bool),
    C([f64; 3]),
    H(String),
}
/// The texture-layer description `recordFrom(o, tex)` takes (`{layer, data, emit, scale, rough, normal, metal, opacity,
/// mapping, sharpness, normalStrength}`); absent fields read as JS `undefined`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordTex {
    pub layer: Option<f64>,
    pub data: Option<f64>,
    pub emit: Option<f64>,
    pub scale: Option<[f64; 2]>,
    pub rough: bool,
    pub normal: bool,
    pub metal: bool,
    pub opacity: bool,
    pub mapping: Option<f64>,
    pub sharpness: Option<f64>,
    pub normal_strength: Option<f64>,
}

fn pget<'a>(o: &'a [(&'a str, Param)], k: &str) -> Option<&'a Param> {
    o.iter().find(|(kk, _)| *kk == k).map(|(_, v)| v)
}
fn default_num(k: &str) -> f64 {
    match k {
        "base_weight" => 1.0,
        "base_diffuse_roughness" => 0.0,
        "base_metalness" => 0.0,
        "specular_weight" => 1.0,
        "specular_roughness" => 0.3,
        "specular_roughness_anisotropy" => 0.0,
        "specular_ior" => 1.5,
        "transmission_weight" => 0.0,
        "transmission_depth" => 0.0,
        "transmission_scatter_anisotropy" => 0.0,
        "transmission_dispersion_scale" => 0.0,
        "transmission_dispersion_abbe_number" => 20.0,
        "subsurface_weight" => 0.0,
        "subsurface_radius" => 1.0,
        "subsurface_scatter_anisotropy" => 0.0,
        "coat_weight" => 0.0,
        "coat_roughness" => 0.0,
        "coat_roughness_anisotropy" => 0.0,
        "coat_ior" => 1.6,
        "coat_darkening" => 1.0,
        "fuzz_weight" => 0.0,
        "fuzz_roughness" => 0.5,
        "thin_film_weight" => 0.0,
        "thin_film_thickness" => 0.5,
        "thin_film_ior" => 1.4,
        "emission_luminance" => 0.0,
        "geometry_opacity" => 1.0,
        _ => f64::NAN,
    }
}
fn default_col(k: &str) -> [f64; 3] {
    match k {
        "base_color" | "subsurface_color" => [0.8, 0.8, 0.8],
        "subsurface_radius_scale" => [1.0, 0.5, 0.25],
        "transmission_scatter" => [0.0, 0.0, 0.0],
        _ => [1.0, 1.0, 1.0],
    }
}
fn param_number(p: &Param) -> f64 {
    match p {
        Param::N(x) => *x,
        Param::B(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Param::C(_) => f64::NAN,
        Param::H(s) => {
            let t = s.trim();
            if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) }
        }
    }
}
fn n_of(o: &[(&str, Param)], k: &str, lo: f64, hi: f64) -> f64 {
    let d = default_num(k);
    match pget(o, k) {
        None => d,
        Some(p) => {
            let v = param_number(p);
            if v.is_finite() { min(hi, max(lo, v)) } else { d }
        }
    }
}
fn c_of(o: &[(&str, Param)], k: &str) -> [f64; 3] {
    match pget(o, k) {
        Some(Param::C(a)) if a.iter().all(|x| x.is_finite()) => [max(0.0, a[0]), max(0.0, a[1]), max(0.0, a[2])],
        _ => default_col(k),
    }
}
fn param_truthy(p: &Param) -> bool {
    match p {
        Param::B(b) => *b,
        Param::N(x) => truthy(*x),
        Param::C(_) => true,
        Param::H(s) => !s.is_empty(),
    }
}
fn lay(x: Option<f64>) -> i64 {
    match x {
        Some(v) if v.is_finite() && v.fract() == 0.0 && v >= 0.0 => v as i64,
        _ => -1,
    }
}
fn set4(r: &mut [f32], at: usize, a: f64, b: f64, c: f64, d: f64) {
    r[at] = a as f32;
    r[at + 1] = b as f32;
    r[at + 2] = c as f32;
    r[at + 3] = d as f32;
}
/// `recordFrom(o, tex)`: the OpenPBR record (§ 6.4, 16 × vec4) from named parameters, derived words filled in.
pub fn record_from(o: &[(&str, Param)], tex: Option<&RecordTex>) -> Vec<f32> {
    let mut r = vec![0.0f32; 80];
    let mut flags = if pget(o, "geometry_thin_walled").map(param_truthy).unwrap_or(false) { flag("THIN") } else { 0 };
    let base = tex.map(|t| lay(t.layer)).unwrap_or(-1);
    let data = tex.map(|t| lay(t.data)).unwrap_or(-1);
    let emit = tex.map(|t| lay(t.emit)).unwrap_or(-1);
    if base >= 0 {
        flags |= flag("BASE_TEX");
        if tex.map(|t| t.rough).unwrap_or(false) {
            flags |= flag("ROUGH_TEX");
        }
    }
    if data >= 0 {
        let t = tex.unwrap();
        if t.normal {
            flags |= flag("NORMAL_TEX");
        }
        if t.metal {
            flags |= flag("METAL_TEX");
        }
        if t.opacity {
            flags |= flag("OPACITY_TEX");
        }
    }
    if emit >= 0 {
        flags |= flag("EMIT_TEX");
    }
    let t0 = tex;
    let tb = if base >= 0 { tex } else { None };
    let bc = if tb.is_some() { [1.0, 1.0, 1.0] } else { c_of(o, "base_color") };
    set4(&mut r, 0, bc[0], bc[1], bc[2], n_of(o, "base_weight", 0.0, 1.0));
    let sc = c_of(o, "specular_color");
    set4(&mut r, 4, sc[0], sc[1], sc[2], n_of(o, "specular_weight", 0.0, f64::INFINITY));
    let sr = if tb.is_some() && tb.unwrap().rough { 1.0 } else { n_of(o, "specular_roughness", 0.0, 1.0) };
    set4(
        &mut r,
        8,
        sr,
        n_of(o, "specular_ior", 1e-4, f64::INFINITY),
        n_of(o, "base_metalness", 0.0, 1.0),
        n_of(o, "transmission_weight", 0.0, 1.0),
    );
    let tc = c_of(o, "transmission_color");
    set4(&mut r, 12, tc[0], tc[1], tc[2], flags as f64);
    let (l16, s17, s18) = match tb {
        Some(t) => (t.layer.unwrap_or(-1.0), t.scale.map(|s| s[0]).unwrap_or(f64::NAN), t.scale.map(|s| s[1]).unwrap_or(f64::NAN)),
        None => (-1.0, 1.0, 1.0),
    };
    set4(&mut r, 16, l16, s17, s18, n_of(o, "base_diffuse_roughness", 0.0, 1.0));
    let ec = c_of(o, "emission_color");
    set4(&mut r, 20, ec[0], ec[1], ec[2], n_of(o, "emission_luminance", 0.0, f64::INFINITY));
    let cc = c_of(o, "coat_color");
    set4(&mut r, 24, cc[0], cc[1], cc[2], n_of(o, "coat_weight", 0.0, 1.0));
    set4(
        &mut r,
        28,
        n_of(o, "coat_roughness", 0.0, 1.0),
        n_of(o, "coat_ior", 1e-4, f64::INFINITY),
        n_of(o, "coat_darkening", 0.0, 1.0),
        n_of(o, "specular_roughness_anisotropy", 0.0, 1.0),
    );
    let fc = c_of(o, "fuzz_color");
    set4(&mut r, 32, fc[0], fc[1], fc[2], n_of(o, "fuzz_weight", 0.0, 1.0));
    set4(
        &mut r,
        36,
        n_of(o, "fuzz_roughness", 0.0, 1.0),
        n_of(o, "thin_film_weight", 0.0, 1.0),
        n_of(o, "thin_film_thickness", 0.0, f64::INFINITY),
        n_of(o, "thin_film_ior", 1e-4, f64::INFINITY),
    );
    let ssc = c_of(o, "subsurface_color");
    set4(&mut r, 40, ssc[0], ssc[1], ssc[2], n_of(o, "subsurface_weight", 0.0, 1.0));
    let srsc = c_of(o, "subsurface_radius_scale");
    set4(&mut r, 44, srsc[0], srsc[1], srsc[2], n_of(o, "subsurface_radius", 0.0, f64::INFINITY));
    let tsc = c_of(o, "transmission_scatter");
    set4(&mut r, 48, tsc[0], tsc[1], tsc[2], n_of(o, "transmission_depth", 0.0, f64::INFINITY));
    set4(
        &mut r,
        52,
        n_of(o, "transmission_scatter_anisotropy", -1.0, 1.0),
        n_of(o, "transmission_dispersion_scale", 0.0, 1.0),
        n_of(o, "transmission_dispersion_abbe_number", 1.0, 1000.0),
        n_of(o, "subsurface_scatter_anisotropy", -1.0, 1.0),
    );
    set4(&mut r, 56, n_of(o, "geometry_opacity", 0.0, 1.0), n_of(o, "coat_roughness_anisotropy", 0.0, 1.0), 0.0, 0.0);
    if data >= 0 || emit >= 0 || base >= 0 {
        let t = t0.unwrap();
        let m = match t.mapping {
            Some(v) if v == 1.0 || v == 2.0 => v,
            _ => 0.0,
        };
        let k = match t.sharpness {
            Some(v) if v.is_finite() => min(64.0, max(1.0, v)),
            _ => 4.0,
        };
        let ns = match t.normal_strength {
            Some(v) if v.is_finite() => min(8.0, max(0.0, v)),
            _ => 1.0,
        };
        if base < 0 {
            if let Some(s) = t.scale {
                r[17] = s[0] as f32;
                r[18] = s[1] as f32;
            }
        }
        set4(&mut r, 64, data as f64, emit as f64, m, k);
        set4(&mut r, 68, ns, 0.0, 0.0, 0.0);
    } else {
        set4(&mut r, 64, -1.0, -1.0, 0.0, 4.0);
    }
    finish_record(&mut r);
    r
}

/// `finishRecord(r)`: the derived words of a record (§ 6.4 vec4 14.zw, 15).
pub fn finish_record(r: &mut [f32]) {
    let nb = max(1e-4, r[9] as f64);
    let nc = max(1e-4, r[29] as f64);
    let c = r[27] as f64;
    let ebc = if nc > nb { nc / nb } else { nb / nc };
    let eta_s = nb + (ebc - nb) * c;
    r[58] = modulated_eta(eta_s, r[7] as f64) as f32;
    let mut ef = 0.0;
    for i in 0..32 {
        let mu = (i as f64 + 0.5) / 32.0;
        ef += 2.0 * fr_dielectric(mu, nc) * mu / 32.0;
    }
    r[59] = ef as f32;
    let depth = r[51] as f64;
    let t = r[11] as f64;
    for k in 0..3 {
        r[60 + k] = if depth > 0.0 && t > 0.0 { (-libm::log(max(1e-6, min(1.0, r[12 + k] as f64))) / depth) as f32 } else { 0.0 };
    }
    let scale = r[53] as f64;
    let abbe = r[54] as f64;
    r[63] = if scale > 0.0 && t > 0.0 {
        ((r[58] as f64 - 1.0) / ((abbe / scale) * (1.0 / 0.4861f64.jpow(2.0) - 1.0 / 0.6563f64.jpow(2.0)))) as f32
    } else {
        0.0
    };
}
fn is_hex_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}
/// `openpbrRecord(m)`: OpenPBR parameters written by name (with '#rrggbb' colours) → the record.
pub fn openpbr_record(params: &[(&str, Param)]) -> Vec<f32> {
    let mut v: Vec<(&str, Param)> = Vec::new();
    for (k, p) in params {
        match p {
            Param::H(s) if is_hex_color(s) => {
                let c = hex_to_ap1(s);
                v.push((*k, Param::C(c)));
            }
            _ => v.push((*k, p.clone())),
        }
    }
    let has_thin = v.iter().any(|(k, _)| *k == "thin_walled");
    let has_gthin = v.iter().any(|(k, _)| *k == "geometry_thin_walled");
    if has_thin && !has_gthin {
        let tw = v.iter().find(|(k, _)| *k == "thin_walled").unwrap().1.clone();
        v.push(("geometry_thin_walled", Param::B(param_truthy(&tw))));
    }
    record_from(&v, None)
}

// ---- what a record means for lights ----
/// `emissionOf(r)`: glow (emits), L (AP1 radiance at normal incidence, the scene's scale), thin, sheet (a portal).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmissionInfo {
    pub glow: bool,
    pub thin: bool,
    pub sheet: bool,
    pub l: [f64; 3],
}
pub fn emission_of(r: &[f32]) -> EmissionInfo {
    let f = |i: usize| r[i] as f64;
    let glow = f(23) > 0.0 && (f(20) > 0.0 || f(21) > 0.0 || f(22) > 0.0) && (f(15) as i64 & flag("EMIT_TEX")) == 0;
    let thin = (f(15) as i64 & flag("THIN")) != 0;
    let rb = f(8);
    let rc = f(28);
    let cc = f(27);
    let rs = if cc > 0.0 { rb + (min(1.0, (rb.powi(4) + 2.0 * rc.powi(4)).jpow(0.25)) - rb) * cc } else { rb };
    let sheet = thin && f(11) > 0.0 && rs * rs < MIN_ALPHA;
    EmissionInfo { glow, thin, sheet, l: [f(20) * f(23) * LIGHT_SCALE, f(21) * f(23) * LIGHT_SCALE, f(22) * f(23) * LIGHT_SCALE] }
}

fn vnorm(v: [f64; 3]) -> [f64; 3] {
    let l = or(hypot3(v[0], v[1], v[2]), 1.0);
    [v[0] / l, v[1] / l, v[2] / l]
}
fn vcross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// `basis(up)` of looks.js: the unit up, e1, e2 square to it.
pub fn basis(up: [f64; 3]) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let u = vnorm(up);
    let ax = if u[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let e1 = vnorm(vcross(u, ax));
    let e2 = vcross(u, e1);
    (u, e1, e2)
}

/// A portal rectangle (a corner and two edges) as `portalsFrom` returns it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Portal {
    pub p0: [f64; 3],
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub area: f64,
}
/// `portalsFrom(tris, offsets)`: window-glass triangles grouped by plane, each group's bounding rectangle; largest 16.
pub fn portals_from(tris: &[f32], offsets: &[usize]) -> Vec<Portal> {
    let mut groups: Vec<(String, [f64; 3], Vec<[f64; 3]>)> = Vec::new();
    for &o in offsets {
        let e1 = [tris[o + 4] as f64, tris[o + 5] as f64, tris[o + 6] as f64];
        let e2 = [tris[o + 8] as f64, tris[o + 9] as f64, tris[o + 10] as f64];
        let mut n = vcross(e1, e2);
        let l = hypot3(n[0], n[1], n[2]);
        if !(l > 0.0) {
            continue;
        }
        n = [n[0] / l, n[1] / l, n[2] / l];
        let big = if n[0].abs() >= n[1].abs() && n[0].abs() >= n[2].abs() {
            0
        } else if n[1].abs() >= n[2].abs() {
            1
        } else {
            2
        };
        if n[big] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let p0 = [tris[o] as f64, tris[o + 1] as f64, tris[o + 2] as f64];
        let d = n[0] * p0[0] + n[1] * p0[1] + n[2] * p0[2];
        let key = format!(
            "{},{},{}|{}",
            crate::js::num_str(round(n[0] * 100.0)),
            crate::js::num_str(round(n[1] * 100.0)),
            crate::js::num_str(round(n[2] * 100.0)),
            crate::js::num_str(round(d * 50.0))
        );
        let pts = vec![p0, [p0[0] + e1[0], p0[1] + e1[1], p0[2] + e1[2]], [p0[0] + e2[0], p0[1] + e2[1], p0[2] + e2[2]]];
        match groups.iter_mut().find(|(k, _, _)| *k == key) {
            Some((_, _, gp)) => gp.extend_from_slice(&pts),
            None => groups.push((key, n, pts)),
        }
    }
    let mut out: Vec<Portal> = Vec::new();
    for (_, n, pts) in groups {
        let (_, e1, e2) = basis(n);
        let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        let mut dsum = 0.0;
        for p in &pts {
            let u = p[0] * e1[0] + p[1] * e1[1] + p[2] * e1[2];
            let v = p[0] * e2[0] + p[1] * e2[1] + p[2] * e2[2];
            u0 = min(u0, u);
            u1 = max(u1, u);
            v0 = min(v0, v);
            v1 = max(v1, v);
            dsum += p[0] * n[0] + p[1] * n[1] + p[2] * n[2];
        }
        let dd = dsum / pts.len() as f64;
        let area = (u1 - u0) * (v1 - v0);
        if !(area > 1e-6) {
            continue;
        }
        let p0 = [n[0] * dd + e1[0] * u0 + e2[0] * v0, n[1] * dd + e1[1] * u0 + e2[1] * v0, n[2] * dd + e1[2] * u0 + e2[2] * v0];
        out.push(Portal {
            p0,
            a: [e1[0] * (u1 - u0), e1[1] * (u1 - u0), e1[2] * (u1 - u0)],
            b: [e2[0] * (v1 - v0), e2[1] * (v1 - v0), e2[2] * (v1 - v0)],
            area,
        });
    }
    out.sort_by(|x, y| y.area.partial_cmp(&x.area).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(MAX_PORTALS as usize);
    out
}

// ---- lights (buildLights) ----
/// The sky light input: the gradient dome (zen/hor/gnd × I), an optional map, rotation and scale.
#[derive(Debug, Clone)]
pub struct EnvLight {
    pub zen: [f64; 3],
    pub hor: [f64; 3],
    pub gnd: [f64; 3],
    pub i: f64,
    pub map: Option<EnvMap>,
    pub rotation: Option<f64>,
    pub scale: Option<f64>,
}
/// The sun: direction toward it and irradiance (AP1).
#[derive(Debug, Clone, Copy)]
pub struct SunLight {
    pub dir: [f64; 3],
    pub e: [f64; 3],
}
/// A lamp (render-core's shape): kind point/spot/area/disc, position, size [w,h], colour hex, lumens, direction, angle, ies.
#[derive(Debug, Clone)]
pub struct Lamp {
    pub kind: String,
    pub p: [f64; 3],
    pub size: Option<[f64; 2]>,
    pub color: Option<String>,
    pub lumens: f64,
    pub dir: Option<[f64; 3]>,
    pub angle: f64,
    pub ies: Option<f64>,
    pub name: String,
    pub on: bool,
}
/// An emissive triangle for the light list (`tris` of buildLights).
#[derive(Debug, Clone, Copy)]
pub struct TriLightInput {
    pub v0: [f64; 3],
    pub e1: [f64; 3],
    pub e2: [f64; 3],
    pub mat: usize,
    pub l: [f64; 3],
    pub two: bool,
}
/// One light group (`groups` of buildLights).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupInfo {
    pub key: String,
    pub kind: String,
    pub name: Option<String>,
}
/// The `ldat` parts' float offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightOffsets {
    pub rec: usize,
    pub meta: usize,
    pub tree: usize,
    pub ies: usize,
    pub map: usize,
    pub marg: usize,
    pub cond: usize,
    pub portal: usize,
}
/// The result of `buildLights`.
#[derive(Debug, Clone)]
pub struct BuiltLights {
    pub ldat: Vec<f32>,
    /// header word → value (bits for float words), sorted by word.
    pub words: Vec<(usize, u32)>,
    pub count: usize,
    pub env: usize,
    pub sun: u32,
    pub tri_base: usize,
    pub n_bounded: usize,
    pub tree: LightTree,
    pub offsets: LightOffsets,
    pub groups: Vec<GroupInfo>,
}
impl BuiltLights {
    pub fn word(&self, k: usize) -> Option<u32> {
        self.words.iter().find(|(kk, _)| *kk == k).map(|(_, v)| *v)
    }
}
fn lum(a: [f64; 3]) -> f64 {
    0.2722 * a[0] + 0.6741 * a[1] + 0.0537 * a[2]
}
fn lamp_candela(l: &Lamp) -> f64 {
    (if l.kind == "area" { l.lumens / PI } else { l.lumens / (4.0 * PI) }) * LIGHT_SCALE
}
fn push_rec(recs: &mut Vec<[f64; 16]>, meta: &mut Vec<i64>, group_key: &mut Vec<String>, r: [f64; 16], m: i64, gk: &str) {
    recs.push(r);
    meta.push(m);
    group_key.push(gk.to_string());
}

#[allow(clippy::too_many_arguments)]
/// `buildLights({env, sun, lamps, tris, ies, portals, up, R, hasGlow})`.
pub fn build_lights(
    env: &EnvLight,
    sun: Option<SunLight>,
    lamps: &[Lamp],
    tris: &[TriLightInput],
    ies: &[Vec<f32>],
    portals: &[Portal],
    up: [f64; 3],
    r_radius: f64,
    has_glow: bool,
) -> Result<BuiltLights, String> {
    let mut recs: Vec<[f64; 16]> = Vec::new();
    let mut meta: Vec<i64> = Vec::new();
    let mut items: Vec<LightItem> = Vec::new();
    let mut group_key: Vec<String> = Vec::new();
    for l in lamps.iter().filter(|x| x.on && x.lumens > 0.0).take(crate::pt_spec::MAX_LAMPS as usize) {
        let col = hex_to_ap1(l.color.as_deref().unwrap_or("#ffe7c4"));
        let i_c = lamp_candela(l);
        let q = match l.dir {
            Some(d) => or(hypot3(d[0], d[1], d[2]), 1.0),
            None => 1.0,
        };
        let d = match l.dir {
            Some(d) => [d[0] / q, d[1] / q, d[2] / q],
            None => [0.0, 0.0, -1.0],
        };
        if l.kind == "area" || l.kind == "disc" {
            let disc = l.kind == "disc";
            let sz = l.size.ok_or_else(|| "bvh: lamp without size".to_string())?;
            let w = max(1e-3, sz[0]);
            let h = if disc { w } else { max(1e-3, sz[1]) };
            let a = if disc { PI * (w / 2.0) * (w / 2.0) } else { w * h };
            let le = [col[0] * i_c / a, col[1] * i_c / a, col[2] * i_c / a];
            let r = if disc { w / 2.0 } else { hypot3(w, h, 0.0) / 2.0 };
            let gk = format!("lamp:{}", l.name);
            let rec = if disc {
                [light_kind("DISC"), 0.0, 0.0, 0.0, l.p[0], l.p[1], l.p[2], w / 2.0, d[0], d[1], d[2], 0.0, le[0], le[1], le[2], 0.0]
            } else {
                [light_kind("AREA"), 0.0, 0.0, 0.0, l.p[0], l.p[1], l.p[2], w, d[0], d[1], d[2], h, le[0], le[1], le[2], 0.0]
            };
            push_rec(&mut recs, &mut meta, &mut group_key, rec, -1, &gk);
            items.push(LightItem {
                bmin: [l.p[0] - r, l.p[1] - r, l.p[2] - r],
                bmax: [l.p[0] + r, l.p[1] + r, l.p[2] + r],
                power: lum(col) * PI * i_c,
                axis: d,
                cos_o: 1.0,
                cos_e: 0.0,
                two_sided: false,
            });
        } else {
            let s0 = l.size.map(|s| s[0]).unwrap_or(0.06);
            let r = max(0.01, s0 / 2.0);
            let le = [col[0] * i_c / (PI * r * r), col[1] * i_c / (PI * r * r), col[2] * i_c / (PI * r * r)];
            let prof: i64 = match l.ies {
                Some(v) if v.is_finite() && v.fract() == 0.0 && v >= 0.0 && (v as usize) < ies.len() => v as i64,
                _ => -1,
            };
            let spot = l.kind == "spot" && prof < 0;
            let half = if spot { (l.angle * PI) / 360.0 } else { PI };
            let cos_half = half.jcos();
            let gk = format!("lamp:{}", l.name);
            let rec = [
                if spot { light_kind("SPOT") } else { light_kind("POINT") },
                0.0,
                0.0,
                0.0,
                l.p[0],
                l.p[1],
                l.p[2],
                r,
                d[0],
                d[1],
                d[2],
                cos_half,
                le[0],
                le[1],
                le[2],
                0.35,
            ];
            push_rec(&mut recs, &mut meta, &mut group_key, rec, prof, &gk);
            items.push(LightItem {
                bmin: [l.p[0] - r, l.p[1] - r, l.p[2] - r],
                bmax: [l.p[0] + r, l.p[1] + r, l.p[2] + r],
                power: lum(col) * 4.0 * PI * i_c * if spot { (1.0 - cos_half) / 2.0 } else { 1.0 },
                axis: d,
                cos_o: if spot { cos_half } else { -1.0 },
                cos_e: 0.0,
                two_sided: false,
            });
        }
    }
    let tri_base = recs.len();
    for t in tris.iter().take(MAX_TRI_LIGHTS as usize) {
        let n = vcross(t.e1, t.e2);
        let nl = hypot3(n[0], n[1], n[2]);
        let a = nl / 2.0;
        if !(a > 0.0) {
            continue;
        }
        let vs =
            [t.v0, [t.v0[0] + t.e1[0], t.v0[1] + t.e1[1], t.v0[2] + t.e1[2]], [t.v0[0] + t.e2[0], t.v0[1] + t.e2[1], t.v0[2] + t.e2[2]]];
        let rec = [
            if t.two { light_kind("TRI2") } else { light_kind("TRI") },
            t.e2[0],
            t.e2[1],
            t.e2[2],
            t.v0[0],
            t.v0[1],
            t.v0[2],
            a,
            t.e1[0],
            t.e1[1],
            t.e1[2],
            t.mat as f64,
            t.l[0],
            t.l[1],
            t.l[2],
            0.0,
        ];
        push_rec(&mut recs, &mut meta, &mut group_key, rec, -1, "glow");
        let bmin = [min(vs[0][0], min(vs[1][0], vs[2][0])), min(vs[0][1], min(vs[1][1], vs[2][1])), min(vs[0][2], min(vs[1][2], vs[2][2]))];
        let bmax = [max(vs[0][0], max(vs[1][0], vs[2][0])), max(vs[0][1], max(vs[1][1], vs[2][1])), max(vs[0][2], max(vs[1][2], vs[2][2]))];
        items.push(LightItem {
            bmin,
            bmax,
            power: lum(t.l) * PI * a * if t.two { 2.0 } else { 1.0 },
            axis: [n[0] / nl, n[1] / nl, n[2] / nl],
            cos_o: 1.0,
            cos_e: 0.0,
            two_sided: t.two,
        });
    }
    let n_bounded = recs.len();
    let tree = build_light_tree(&items).map_err(|e| e.to_string())?;
    let map_avg = match &env.map {
        Some(m) => {
            let n = m.w * m.h;
            let mut s0 = 0.0;
            for i in 0..n {
                s0 += lum([m.rgb[i * 4] as f64, m.rgb[i * 4 + 1] as f64, m.rgb[i * 4 + 2] as f64]);
            }
            (s0 / n as f64) * env.scale.unwrap_or(1.0)
        }
        None => env.i * (lum(env.zen) + lum(env.hor)) / 2.0,
    };
    let env_idx = recs.len();
    push_rec(
        &mut recs,
        &mut meta,
        &mut group_key,
        [light_kind("ENV"), 0.0, 0.0, 0.0, up[0], up[1], up[2], 0.0, 0.0, 0.0, 0.0, 0.0, env.i, env.i, env.i, 0.0],
        -1,
        "sky",
    );
    let mut sun_idx: u32 = 0xffffffff;
    if let Some(s) = sun {
        let l = or(hypot3(s.dir[0], s.dir[1], s.dir[2]), 1.0);
        sun_idx = recs.len() as u32;
        push_rec(
            &mut recs,
            &mut meta,
            &mut group_key,
            [
                light_kind("SUN"),
                0.0,
                0.0,
                0.0,
                s.dir[0] / l,
                s.dir[1] / l,
                s.dir[2] / l,
                (SUN_HALF_ANGLE_DEG * PI / 180.0).jcos(),
                0.0,
                0.0,
                0.0,
                0.0,
                s.e[0],
                s.e[1],
                s.e[2],
                0.0,
            ],
            -1,
            "sun",
        );
    }
    // the pick shares
    let pow_env = PI * map_avg * PI * r_radius * r_radius;
    let pow_sun = match sun {
        Some(s) => lum(s.e) * PI * r_radius * r_radius,
        None => 0.0,
    };
    let pow_tree: f64 = items.iter().map(|it| it.power).sum();
    let present = [if pow_env >= 0.0 { 1 } else { 0 }, if sun.is_some() { 1 } else { 0 }, if n_bounded > 0 { 1 } else { 0 }];
    let ng: i32 = present.iter().sum();
    let tot_raw = pow_env + pow_sun + pow_tree;
    let tot = if truthy(tot_raw) { tot_raw } else { 1.0 };
    let share = |pw: f64, on: bool| -> f64 { if on { 0.9 * (pw / tot) + 0.1 / ng as f64 } else { 0.0 } };
    let mut p_env = share(pow_env, true);
    let mut p_sun = share(pow_sun, sun.is_some());
    let mut p_tree = share(pow_tree, n_bounded > 0);
    let ps = p_env + p_sun + p_tree;
    p_env /= ps;
    p_sun /= ps;
    p_tree /= ps;
    // RN.6 light groups
    let mut lamp_pow: Vec<(String, f64)> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if group_key[i] != "glow" {
            match lamp_pow.iter_mut().find(|(k, _)| *k == group_key[i]) {
                Some((_, p)) => *p += it.power,
                None => lamp_pow.push((group_key[i].clone(), it.power)),
            }
        }
    }
    let mut lamp_keys: Vec<String> = lamp_pow.iter().map(|(k, _)| k.clone()).collect();
    lamp_keys.sort_by(|a, b| {
        let pa = lamp_pow.iter().find(|(k, _)| k == a).map(|(_, p)| *p).unwrap_or(0.0);
        let pb = lamp_pow.iter().find(|(k, _)| k == b).map(|(_, p)| *p).unwrap_or(0.0);
        pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
    });
    let glow_on = has_glow || !tris.is_empty();
    let mut fixed: Vec<String> = vec!["sky".to_string()];
    if sun.is_some() {
        fixed.push("sun".to_string());
    }
    if glow_on {
        fixed.push("glow".to_string());
    }
    let room = MAX_GROUPS - fixed.len() as i64;
    let named: Vec<String> =
        if lamp_keys.len() as i64 > room { lamp_keys[..(room - 1).max(0) as usize].to_vec() } else { lamp_keys.clone() };
    let mut groups: Vec<GroupInfo> = Vec::new();
    for k in fixed.iter().take(1 + usize::from(sun.is_some())) {
        groups.push(GroupInfo { key: k.clone(), kind: k.clone(), name: None });
    }
    for k in &named {
        groups.push(GroupInfo { key: k.clone(), kind: "lamp".to_string(), name: Some(k[5..].to_string()) });
    }
    if lamp_keys.len() > named.len() {
        groups.push(GroupInfo { key: "others".to_string(), kind: "others".to_string(), name: None });
    }
    if glow_on {
        groups.push(GroupInfo { key: "glow".to_string(), kind: "glow".to_string(), name: None });
    }
    let g_index = |k: &str| -> Option<usize> { groups.iter().position(|g| g.key == k) };
    let group_of: Vec<u32> =
        group_key.iter().map(|k| g_index(k).or_else(|| g_index(if k == "glow" { "glow" } else { "others" })).unwrap_or(0) as u32).collect();
    // ldat: records, meta, tree, IES grids, the environment map + its CDFs, portals
    let n = recs.len();
    let env_t: Option<EnvTables> = env.map.as_ref().map(env_tables);
    let sizes = [
        n * 16,
        n * 4,
        tree.count.max(1) * 16,
        ies.len() * IES_THETA as usize * IES_PHI as usize,
        env.map.as_ref().map(|m| m.w * m.h * 4).unwrap_or(0),
        env_t.as_ref().map(|t| t.marginal.len()).unwrap_or(0),
        env_t.as_ref().map(|t| t.conditional.len()).unwrap_or(0),
        portals.len().min(MAX_PORTALS as usize) * 12,
    ];
    let mut off = [0usize; 8];
    let mut cur = 0usize;
    for (k, sz) in sizes.iter().enumerate() {
        off[k] = cur;
        cur += sz.div_ceil(4) * 4;
    }
    let offsets =
        LightOffsets { rec: off[0], meta: off[1], tree: off[2], ies: off[3], map: off[4], marg: off[5], cond: off[6], portal: off[7] };
    let mut words = vec![0u32; cur.max(4)];
    let set_f = |w: &mut Vec<u32>, i: usize, v: f64| w[i] = (v as f32).to_bits();
    for (i, r) in recs.iter().enumerate() {
        for k in 0..16 {
            set_f(&mut words, offsets.rec + i * 16 + k, r[k]);
        }
    }
    for i in 0..n {
        let o = offsets.meta + i * 4;
        let bits = if i < n_bounded { tree.bits[i] } else { 0 };
        let depth = if i < n_bounded { tree.depth[i] as u32 } else { 0 };
        let ies_word: u32 = if meta[i] >= 0 { meta[i] as u32 } else { 0xffffffff };
        words[o] = bits;
        words[o + 1] = depth;
        words[o + 2] = ies_word;
        words[o + 3] = group_of[i];
    }
    for (idx, node) in tree.nodes.iter().enumerate() {
        let o = offsets.tree + idx * 16;
        let fl = node.floats();
        for k in 0..12 {
            set_f(&mut words, o + k, fl[k]);
        }
        words[o + 12] = node.child;
        words[o + 13] = node.flags;
        words[o + 14] = 0;
        words[o + 15] = 0;
    }
    let grid_len = IES_THETA as usize * IES_PHI as usize;
    for (gi, g) in ies.iter().enumerate() {
        for k in 0..grid_len {
            set_f(&mut words, offsets.ies + gi * grid_len + k, g.get(k).copied().unwrap_or(0.0) as f64);
        }
    }
    if let Some(m) = &env.map {
        for (k, v) in m.rgb.iter().enumerate() {
            set_f(&mut words, offsets.map + k, *v as f64);
        }
    }
    if let Some(t) = &env_t {
        for (k, v) in t.marginal.iter().enumerate() {
            set_f(&mut words, offsets.marg + k, *v as f64);
        }
        for (k, v) in t.conditional.iter().enumerate() {
            set_f(&mut words, offsets.cond + k, *v as f64);
        }
    }
    for (i, pt) in portals.iter().take(MAX_PORTALS as usize).enumerate() {
        let o = offsets.portal + i * 12;
        let vals = [pt.p0[0], pt.p0[1], pt.p0[2], 0.0, pt.a[0], pt.a[1], pt.a[2], 0.0, pt.b[0], pt.b[1], pt.b[2], 0.0];
        for k in 0..12 {
            set_f(&mut words, o + k, vals[k]);
        }
    }
    let fbits = |x: f64| -> u32 { (x as f32).to_bits() };
    let rot = or(env.rotation.unwrap_or(0.0), 0.0);
    let scale = env.scale.unwrap_or(1.0);
    let mut wl: Vec<(usize, u32)> = vec![
        (hw("ENV_KIND"), if env.map.is_some() { 1 } else { 0 }),
        (hw("MAP_W"), env.map.as_ref().map(|m| m.w as u32).unwrap_or(0)),
        (hw("MAP_H"), env.map.as_ref().map(|m| m.h as u32).unwrap_or(0)),
        (hw("MAP_OFF"), offsets.map as u32),
        (hw("MARG_OFF"), offsets.marg as u32),
        (hw("COND_OFF"), offsets.cond as u32),
        (hw("ENV_ROT"), fbits(rot)),
        (hw("ENV_SCALE"), fbits(scale)),
        (hw("NBOUNDED"), n_bounded as u32),
        (hw("LREC_OFF"), offsets.rec as u32),
        (hw("LMETA_OFF"), offsets.meta as u32),
        (hw("TREE_OFF"), offsets.tree as u32),
        (hw("TREE_N"), tree.count as u32),
        (hw("IES_OFF"), offsets.ies as u32),
        (hw("IES_N"), ies.len() as u32),
        (hw("IES_DIM"), ((IES_THETA as u32) << 16) | IES_PHI as u32),
        (hw("PORTAL_N"), portals.len().min(MAX_PORTALS as usize) as u32),
        (hw("PORTAL_OFF"), offsets.portal as u32),
        (hw("P_ENV"), fbits(p_env)),
        (hw("P_SUN"), fbits(p_sun)),
        (hw("P_TREE"), fbits(p_tree)),
        (hw("GLOW_GROUP"), g_index("glow").map(|i| i as u32).unwrap_or(0)),
    ];
    wl.sort_by_key(|(k, _)| *k);
    let ldat: Vec<f32> = words.iter().map(|w| f32::from_bits(*w)).collect();
    Ok(BuiltLights { ldat, words: wl, count: n, env: env_idx, sun: sun_idx, tri_base, n_bounded, tree, offsets, groups })
}

// ---- the camera header helpers ----
/// `farPlane(proj, far)`: push the far plane out without moving the near plane (column-major OpenGL matrix).
pub fn far_plane(proj: &[f64; 16], far: f64) -> [f64; 16] {
    let mut e = *proj;
    if e[15] == 1.0 && e[11] == 0.0 {
        let f_n = -2.0 / e[10];
        let sum = -e[14] * f_n;
        let n = (sum - f_n) / 2.0;
        let f = max(far, n + f_n);
        e[10] = -2.0 / (f - n);
        e[14] = -(f + n) / (f - n);
        return e;
    }
    let n = e[14] / (e[10] - 1.0);
    let f0 = e[14] / (e[10] + 1.0);
    let f = max(far, f0);
    e[10] = (f + n) / (n - f);
    e[14] = (2.0 * f * n) / (n - f);
    e
}
/// `invert4(m)`: 4 × 4 inverse, column-major in and out.
pub fn invert4(m: &[f64; 16]) -> [f64; 16] {
    let a = m;
    let mut inv = [0.0f64; 16];
    inv[0] = a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15] + a[9] * a[7] * a[14] + a[13] * a[6] * a[11]
        - a[13] * a[7] * a[10];
    inv[4] = -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15] - a[8] * a[7] * a[14] - a[12] * a[6] * a[11]
        + a[12] * a[7] * a[10];
    inv[8] =
        a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15] + a[8] * a[7] * a[13] + a[12] * a[5] * a[11] - a[12] * a[7] * a[9];
    inv[12] = -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14] - a[8] * a[6] * a[13] - a[12] * a[5] * a[10]
        + a[12] * a[6] * a[9];
    inv[1] = -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15] - a[9] * a[3] * a[14] - a[13] * a[2] * a[11]
        + a[13] * a[3] * a[10];
    inv[5] = a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15] + a[8] * a[3] * a[14] + a[12] * a[2] * a[11]
        - a[12] * a[3] * a[10];
    inv[9] = -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15] - a[8] * a[3] * a[13] - a[12] * a[1] * a[11]
        + a[12] * a[3] * a[9];
    inv[13] =
        a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14] + a[8] * a[2] * a[13] + a[12] * a[1] * a[10] - a[12] * a[2] * a[9];
    inv[2] =
        a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15] + a[5] * a[3] * a[14] + a[13] * a[2] * a[7] - a[13] * a[3] * a[6];
    inv[6] =
        -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15] - a[4] * a[3] * a[14] - a[12] * a[2] * a[7] + a[12] * a[3] * a[6];
    inv[10] =
        a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15] + a[4] * a[3] * a[13] + a[12] * a[1] * a[7] - a[12] * a[3] * a[5];
    inv[14] =
        -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14] - a[4] * a[2] * a[13] - a[12] * a[1] * a[6] + a[12] * a[2] * a[5];
    inv[3] =
        -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11] - a[5] * a[3] * a[10] - a[9] * a[2] * a[7] + a[9] * a[3] * a[6];
    inv[7] =
        a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11] + a[4] * a[3] * a[10] + a[8] * a[2] * a[7] - a[8] * a[3] * a[6];
    inv[11] =
        -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11] - a[4] * a[3] * a[9] - a[8] * a[1] * a[7] + a[8] * a[3] * a[5];
    inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10] + a[4] * a[2] * a[9] + a[8] * a[1] * a[6] - a[8] * a[2] * a[5];
    let det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
    let d = if truthy(det) { det } else { 1.0 };
    for x in inv.iter_mut() {
        *x /= d;
    }
    inv
}
fn js_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(truthy).unwrap_or(false),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
/// A camera pair (`camera = {world, proj}`) of column-major 4 × 4 matrices.
#[derive(Debug, Clone, Copy)]
pub struct CamPair {
    pub world: [f64; 16],
    pub proj: [f64; 16],
}
/// `setCamera(pk, camera, settings, {focus, camera1})`: a packed header with a new camera → new header words.
pub fn set_camera(header: &[u32], camera: &CamPair, camera1: Option<&CamPair>, settings: &Value, focus: Option<f64>) -> Vec<u32> {
    let mut hu = header.to_vec();
    let hf = |i: usize| f32::from_bits(hu.get(i).copied().unwrap_or(0)) as f64;
    let up = [hf(8), hf(9), hf(10)];
    let r_radius = hf(15);
    let keep = hf(hw("FOCUS"));
    let two_point = js_truthy(settings.get("twoPoint"));
    let proj_normal = match settings.get("projection") {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s == "normal",
        Some(v) => !js_truthy(Some(v)),
    };
    let level = two_point && proj_normal;
    let cam = if level {
        let (w, p) = level_camera(&camera.world, &camera.proj, up);
        CamPair { world: w, proj: p }
    } else {
        *camera
    };
    let set_hf = |hu: &mut Vec<u32>, i: usize, v: f64| hu[i] = (v as f32).to_bits();
    for i in 0..16 {
        set_hf(&mut hu, 16 + i, cam.world[i]);
    }
    let ip = invert4(&far_plane(&cam.proj, r_radius * 200.0));
    for i in 0..16 {
        set_hf(&mut hu, 32 + i, ip[i]);
    }
    let focus_arg = match focus {
        Some(f) => f,
        None => {
            if keep > 0.0 {
                keep
            } else {
                r_radius
            }
        }
    };
    let cw = camera_words(Some(settings), &cam.proj, focus_arg);
    hu[hw("PROJ")] = cw.proj;
    hu[hw("LENS_R")] = cw.lens_r;
    hu[hw("FOCUS")] = cw.focus;
    hu[hw("BLADES")] = cw.blades;
    hu[hw("BLADE_ROT")] = cw.blade_rot;
    hu[hw("STEREO_IPD")] = cw.stereo_ipd;
    hu[hw("MOTION")] = 0;
    if let Some(c1) = camera1 {
        let c1v = if level {
            let (w, p) = level_camera(&c1.world, &c1.proj, up);
            CamPair { world: w, proj: p }
        } else {
            *c1
        };
        hu[hw("MOTION")] = 1;
        for i in 0..16 {
            set_hf(&mut hu, hw("CAM1_W") + i, c1v.world[i]);
        }
        let ip1 = invert4(&far_plane(&c1v.proj, r_radius * 200.0));
        for i in 0..16 {
            set_hf(&mut hu, hw("CAM1_PI") + i, ip1[i]);
        }
    }
    hu
}

// ---- geometry baker (bakeTriangles / meshRecords) ----
/// A mesh input to `bakeTriangles` (three.js BufferGeometry's accessors): positions/normals/uvs, index, draw range.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeometryData {
    pub pos: Vec<f64>,
    pub nor: Vec<f64>,
    pub uv: Vec<f64>,
    pub index: Vec<u32>,
    pub draw_start: usize,
    pub draw_count: Option<usize>,
}
/// One item to bake: a geometry, an optional column-major matrix, its look key, and whether it is a line item (skipped).
#[derive(Debug, Clone, Default)]
pub struct BakeItem {
    pub geometry: Option<GeometryData>,
    pub matrix: Option<[f64; 16]>,
    pub look: Option<String>,
    pub lines: bool,
}
/// A section plane (`keep n·p ≤ d`).
#[derive(Debug, Clone, Copy)]
pub struct Plane {
    pub n: [f64; 3],
    pub d: f64,
}
/// The baked triangles (world space, section cuts made, look and object id per triangle).
#[derive(Debug, Clone, Default)]
pub struct Baked {
    pub n: usize,
    pub pos: Vec<f32>,
    pub nor: Vec<f32>,
    pub uv: Vec<f32>,
    pub look: Vec<String>,
    pub obj: Vec<i64>,
}
/// `bakeTriangles(items, planes, ids)`.
pub fn bake_triangles(items: &[BakeItem], planes: &[Plane], ids: Option<&[i64]>) -> Baked {
    let mut baked = Baked::default();
    let cap = 3 + planes.len() * 2;
    let mut pp = vec![0.0f64; cap * 3];
    let mut pn = vec![0.0f64; cap * 3];
    let mut pu = vec![0.0f64; cap * 2];
    let mut qp = vec![0.0f64; cap * 3];
    let mut qn = vec![0.0f64; cap * 3];
    let mut qu = vec![0.0f64; cap * 2];
    for (ii, it) in items.iter().enumerate() {
        if it.lines {
            continue;
        }
        let g = match &it.geometry {
            Some(g) if !g.pos.is_empty() => g,
            _ => continue,
        };
        let oid: i64 = match ids {
            Some(a) => a[ii],
            None => ii as i64,
        };
        let m = it.matrix;
        let nm: Option<[f64; 9]> = m.map(|m| {
            let (a, b, c, d, e, f, gg, h, i) = (m[0], m[4], m[8], m[1], m[5], m[9], m[2], m[6], m[10]);
            let aa = e * i - f * h;
            let bb = -(d * i - f * gg);
            let cc = d * h - e * gg;
            let det = or(a * aa + b * bb + c * cc, 1.0);
            [
                aa / det,
                bb / det,
                cc / det,
                -(b * i - c * h) / det,
                (a * i - c * gg) / det,
                -(a * h - b * gg) / det,
                (b * f - c * e) / det,
                -(a * f - c * d) / det,
                (a * e - b * d) / det,
            ]
        });
        let idx = &g.index;
        let start = g.draw_start;
        let total = if idx.is_empty() { g.pos.len() / 3 } else { idx.len() };
        let end = match g.draw_count {
            Some(rc) => total.min(start.saturating_add(rc)),
            None => total,
        };
        let key = match &it.look {
            Some(s) if !s.is_empty() => s.clone(),
            _ => "default".to_string(),
        };
        let mut t = start;
        while t + 2 < end {
            let mut nv = 3usize;
            for k in 0..3 {
                let vi = if idx.is_empty() { t + k } else { idx[t + k] as usize };
                let (x, y, z) = (
                    g.pos.get(vi * 3).copied().unwrap_or(0.0),
                    g.pos.get(vi * 3 + 1).copied().unwrap_or(0.0),
                    g.pos.get(vi * 3 + 2).copied().unwrap_or(0.0),
                );
                if let Some(m) = m {
                    pp[k * 3] = m[0] * x + m[4] * y + m[8] * z + m[12];
                    pp[k * 3 + 1] = m[1] * x + m[5] * y + m[9] * z + m[13];
                    pp[k * 3 + 2] = m[2] * x + m[6] * y + m[10] * z + m[14];
                } else {
                    pp[k * 3] = x;
                    pp[k * 3 + 1] = y;
                    pp[k * 3 + 2] = z;
                }
                let mut nx = if g.nor.is_empty() { 0.0 } else { g.nor.get(vi * 3).copied().unwrap_or(0.0) };
                let mut ny = if g.nor.is_empty() { 0.0 } else { g.nor.get(vi * 3 + 1).copied().unwrap_or(0.0) };
                let mut nz = if g.nor.is_empty() { 0.0 } else { g.nor.get(vi * 3 + 2).copied().unwrap_or(0.0) };
                if let Some(nm) = nm {
                    let x2 = nm[0] * nx + nm[1] * ny + nm[2] * nz;
                    let y2 = nm[3] * nx + nm[4] * ny + nm[5] * nz;
                    let z2 = nm[6] * nx + nm[7] * ny + nm[8] * nz;
                    nx = x2;
                    ny = y2;
                    nz = z2;
                }
                let l = hypot3(nx, ny, nz);
                if l != 0.0 && !l.is_nan() {
                    pn[k * 3] = nx / l;
                    pn[k * 3 + 1] = ny / l;
                    pn[k * 3 + 2] = nz / l;
                } else {
                    pn[k * 3] = 0.0;
                    pn[k * 3 + 1] = 0.0;
                    pn[k * 3 + 2] = 0.0;
                }
                if g.uv.is_empty() {
                    pu[k * 2] = 0.0;
                    pu[k * 2 + 1] = 0.0;
                } else {
                    pu[k * 2] = g.uv.get(vi * 2).copied().unwrap_or(0.0);
                    pu[k * 2 + 1] = g.uv.get(vi * 2 + 1).copied().unwrap_or(0.0);
                }
            }
            // Sutherland-Hodgman against each plane
            let mut use_q = false;
            for pl in planes {
                if nv < 3 {
                    break;
                }
                let (sp, sn, su, dp, dn, du): (&[f64], &[f64], &[f64], &mut [f64], &mut [f64], &mut [f64]) =
                    if use_q { (&qp, &qn, &qu, &mut pp, &mut pn, &mut pu) } else { (&pp, &pn, &pu, &mut qp, &mut qn, &mut qu) };
                let nv_in = nv;
                let mut out = 0usize;
                for i in 0..nv_in {
                    let j = (i + 1) % nv_in;
                    let di = pl.n[0] * sp[i * 3] + pl.n[1] * sp[i * 3 + 1] + pl.n[2] * sp[i * 3 + 2] - pl.d;
                    let dj = pl.n[0] * sp[j * 3] + pl.n[1] * sp[j * 3 + 1] + pl.n[2] * sp[j * 3 + 2] - pl.d;
                    if di <= 0.0 {
                        for k in 0..3 {
                            dp[out * 3 + k] = sp[i * 3 + k];
                            dn[out * 3 + k] = sn[i * 3 + k];
                        }
                        du[out * 2] = su[i * 2];
                        du[out * 2 + 1] = su[i * 2 + 1];
                        out += 1;
                    }
                    if (di <= 0.0) != (dj <= 0.0) {
                        let f = di / (di - dj);
                        for k in 0..3 {
                            dp[out * 3 + k] = sp[i * 3 + k] + (sp[j * 3 + k] - sp[i * 3 + k]) * f;
                            dn[out * 3 + k] = sn[i * 3 + k] + (sn[j * 3 + k] - sn[i * 3 + k]) * f;
                        }
                        du[out * 2] = su[i * 2] + (su[j * 2] - su[i * 2]) * f;
                        du[out * 2 + 1] = su[i * 2 + 1] + (su[j * 2 + 1] - su[i * 2 + 1]) * f;
                        out += 1;
                    }
                }
                nv = out;
                use_q = !use_q;
            }
            if nv < 3 {
                t += 3;
                continue;
            }
            let (sp, sn, su): (&[f64], &[f64], &[f64]) = if use_q { (&qp, &qn, &qu) } else { (&pp, &pn, &pu) };
            for i in 1..nv - 1 {
                for k in [0usize, i, i + 1] {
                    for q in 0..3 {
                        baked.pos.push(sp[k * 3 + q] as f32);
                        baked.nor.push(sn[k * 3 + q] as f32);
                    }
                    baked.uv.push(su[k * 2] as f32);
                    baked.uv.push(su[k * 2 + 1] as f32);
                }
                baked.look.push(key.clone());
                baked.obj.push(oid);
            }
            t += 3;
        }
    }
    baked.n = baked.look.len();
    baked
}

/// One mesh of the packed scene: its RENDER-SPEC § 6.2 triangles, § 6.3 shading attributes and triangle count.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshOut {
    pub tris: Vec<f32>,
    pub attrs: Vec<f32>,
    pub n: usize,
}
/// `meshRecords(baked, mat)`: one mesh's § 6.2 records (12 floats) and shading attributes (16 floats).
pub fn mesh_records(baked: &Baked, mut mat: impl FnMut(usize) -> usize) -> MeshOut {
    let n = baked.n;
    let mut tris = vec![0.0f32; n * 12];
    let mut attrs = vec![0.0f32; n * 16];
    for i in 0..n {
        let o = i * 12;
        let a = i * 16;
        let p = i * 9;
        tris[o] = baked.pos[p];
        tris[o + 1] = baked.pos[p + 1];
        tris[o + 2] = baked.pos[p + 2];
        tris[o + 3] = f32::from_bits(mat(i) as u32);
        tris[o + 7] = f32::from_bits(if baked.obj.is_empty() { 0 } else { baked.obj[i] as u32 });
        for k in 0..3 {
            tris[o + 4 + k] = (baked.pos[p + 3 + k] as f64 - baked.pos[p + k] as f64) as f32;
            tris[o + 8 + k] = (baked.pos[p + 6 + k] as f64 - baked.pos[p + k] as f64) as f32;
        }
        for k in 0..3 {
            let mut nx = if baked.nor.is_empty() { 0.0 } else { baked.nor[p + k * 3] as f64 };
            let mut ny = if baked.nor.is_empty() { 0.0 } else { baked.nor[p + k * 3 + 1] as f64 };
            let mut nz = if baked.nor.is_empty() { 0.0 } else { baked.nor[p + k * 3 + 2] as f64 };
            if !(nx != 0.0 || ny != 0.0 || nz != 0.0) {
                let (e1x, e1y, e1z) = (tris[o + 4] as f64, tris[o + 5] as f64, tris[o + 6] as f64);
                let (e2x, e2y, e2z) = (tris[o + 8] as f64, tris[o + 9] as f64, tris[o + 10] as f64);
                nx = e1y * e2z - e1z * e2y;
                ny = e1z * e2x - e1x * e2z;
                nz = e1x * e2y - e1y * e2x;
                let l = or(hypot3(nx, ny, nz), 1.0);
                nx /= l;
                ny /= l;
                nz /= l;
            }
            attrs[a + k * 4] = nx as f32;
            attrs[a + k * 4 + 1] = ny as f32;
            attrs[a + k * 4 + 2] = nz as f32;
            attrs[a + k * 4 + 3] = baked.uv[i * 6 + k * 2];
            attrs[a + 12 + k] = baked.uv[i * 6 + k * 2 + 1];
        }
    }
    MeshOut { tris, attrs, n }
}

/// An instance input to `assemble` (`{mesh, m, material, obj}`).
#[derive(Debug, Clone, Default)]
pub struct InstIn {
    pub mesh: usize,
    pub m: Option<[f64; 16]>,
    pub material: Option<f64>,
    pub obj: Option<i64>,
}
/// The lights input of `assemble` (buildLights' parts without the geometry's triangles and portals).
#[derive(Debug, Clone)]
pub struct LightParts {
    pub env: EnvLight,
    pub sun: Option<SunLight>,
    pub lamps: Vec<Lamp>,
    pub ies: Vec<Vec<f32>>,
}
/// The media input of `assemble` (volumeParts' `{fog, grids}`).
#[derive(Debug, Clone)]
pub struct VolParts {
    pub fog: Option<crate::pt_volume::FogSpec>,
    pub grids: Vec<crate::pt_volume::GridSpec>,
}
/// What `assemble` returns (packScene's buffers and metadata).
#[derive(Debug, Clone)]
pub struct PackedOut {
    pub header: Vec<u32>,
    pub tris: Vec<f32>,
    pub attrs: Vec<f32>,
    pub nodes: Vec<u32>,
    pub mats: Vec<f32>,
    pub ldat: Vec<f32>,
    pub textures: Vec<u8>,
    pub counts: PackCounts,
    pub keys: Vec<String>,
    pub max_bounces: i64,
    pub c: [f64; 3],
    pub r: f64,
    pub flags: u32,
    pub w: usize,
    pub h: usize,
    pub two_level: bool,
    pub caustics: bool,
    pub caustic_paths: f64,
    pub groups: Vec<GroupInfo>,
    pub aux_stride: usize,
    pub obj_of_id: Option<Vec<i64>>,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PackCounts {
    pub tris: usize,
    pub nodes: u32,
    pub instances: u32,
    pub mats: usize,
    pub lights: usize,
    pub bounded: usize,
    pub tri_lights: usize,
    pub portals: usize,
    pub textures: usize,
}
/// The input of `assemble` (a packed-scene building call).
pub struct AssembleIn<'a> {
    pub up: [f64; 3],
    pub c: [f64; 3],
    pub r: f64,
    pub meshes: &'a [MeshOut],
    pub instances: Option<&'a [InstIn]>,
    pub mat_recs: &'a [Vec<f32>],
    pub tex_layers: &'a [Vec<u8>],
    pub light_parts: &'a LightParts,
    pub night: bool,
    pub camera: CamPair,
    pub camera1: Option<CamPair>,
    pub cam_settings: Option<&'a Value>,
    pub w: usize,
    pub h: usize,
    pub keys: &'a [String],
    pub tri_lights: bool,
    pub vol_parts: Option<&'a VolParts>,
}
fn t_word(tris: &[f32], i: usize) -> u32 {
    tris[i].to_bits()
}
fn a_word(attrs: &[f32], i: usize) -> u32 {
    attrs[i].to_bits()
}
fn set_a_word(attrs: &mut [f32], i: usize, w: u32) {
    attrs[i] = f32::from_bits(w);
}
fn to_world(m: &[f64; 16], v: [f64; 3], w: bool) -> [f64; 3] {
    [
        m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + if w { m[12] } else { 0.0 },
        m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + if w { m[13] } else { 0.0 },
        m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + if w { m[14] } else { 0.0 },
    ]
}
fn get_prop<'a>(cs: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    cs.and_then(|v| v.as_object()).and_then(|o| o.get(k))
}
fn proj_is_normal(cs: Option<&Value>) -> bool {
    match get_prop(cs, "projection") {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s == "normal",
        Some(v) => !js_truthy(Some(v)),
    }
}
/// `assemble({...})`: meshes/instances/materials/texture layers/light parts → the packed buffers and header words.
pub fn assemble(a: &AssembleIn) -> Result<PackedOut, String> {
    let n_tri_all: usize = a.meshes.iter().map(|m| m.n).sum();
    let (bvh_records, node_count, inst_count, tris, mut attrs, slot_mesh);
    if n_tri_all == 0 {
        bvh_records = vec![0u32; 16];
        node_count = 1u32;
        inst_count = 0u32;
        tris = vec![0.0f32; 12];
        attrs = vec![0.0f32; 16];
        slot_mesh = Vec::new();
    } else {
        let mesh_vecs: Vec<Vec<f32>> = a.meshes.iter().map(|m| m.tris.clone()).collect();
        let instances: Option<Vec<crate::bvh_scene::Instance>> = a
            .instances
            .map(|ins| ins.iter().map(|it| crate::bvh_scene::Instance { mesh: it.mesh, m: it.m, material: it.material }).collect());
        let sc = crate::bvh_scene::build_scene(&mesh_vecs, instances.as_deref(), 4.0, 12.0, None)?;
        let pv = crate::bvh_scene::pack_v2(&sc);
        bvh_records = pv.records.clone();
        node_count = pv.header[0];
        inst_count = pv.header[1];
        tris = pv.tris.clone();
        slot_mesh = sc.tri_mesh.clone();
        attrs = vec![0.0f32; sc.tri_count.max(1) * 16];
        for s in 0..sc.tri_count {
            let mi = sc.tri_mesh[s] as usize;
            let p = sc.tri_index[s] as usize * 16;
            let src = &a.meshes[mi].attrs;
            let copy = &src[p..p + 16];
            attrs[s * 16..s * 16 + 16].copy_from_slice(copy);
        }
    }
    let n_tri = tris.len() / 12;
    let mats_len = a.mat_recs.len().max(1) * 80;
    let mut mats = vec![0.0f32; mats_len];
    for (i, r) in a.mat_recs.iter().enumerate() {
        mats[i * 80..i * 80 + r.len().min(80)].copy_from_slice(&r[..r.len().min(80)]);
    }
    let p_info: Vec<EmissionInfo> = a.mat_recs.iter().map(|r| emission_of(r)).collect();
    let mut tri_lights_in: Vec<TriLightInput> = Vec::new();
    let mut glass: Vec<isize> = Vec::new();
    let mut glass_buf: Vec<[f32; 12]> = Vec::new();
    // JS: `let u = useOf.get(it.mesh); useOf.set(it.mesh, u ? null : it)` — a toggle, so an odd number of
    // placements leaves the last placement (truthy) and an even number leaves null (placed more than once)
    let mut single_idx: Vec<Option<usize>> = vec![None; a.meshes.len()];
    if let Some(insts) = a.instances {
        for (ii, it) in insts.iter().enumerate() {
            let prev = single_idx[it.mesh];
            single_idx[it.mesh] = if prev.is_some() { None } else { Some(ii) };
        }
    }
    let world_mesh: Vec<bool> = single_idx.iter().map(|x| x.is_some()).collect();
    let world_slot = |o: usize, m: &[f64; 16], glass_buf: &mut Vec<[f32; 12]>| -> isize {
        let v0 = to_world(m, [tris_f(&tris, o), tris_f(&tris, o + 1), tris_f(&tris, o + 2)], true);
        let e1 = to_world(m, [tris_f(&tris, o + 4), tris_f(&tris, o + 5), tris_f(&tris, o + 6)], false);
        let e2 = to_world(m, [tris_f(&tris, o + 8), tris_f(&tris, o + 9), tris_f(&tris, o + 10)], false);
        glass_buf.push([
            v0[0] as f32,
            v0[1] as f32,
            v0[2] as f32,
            0.0,
            e1[0] as f32,
            e1[1] as f32,
            e1[2] as f32,
            0.0,
            e2[0] as f32,
            e2[1] as f32,
            e2[2] as f32,
            0.0,
        ]);
        -(glass_buf.len() as isize)
    };
    for s_idx in 0..n_tri {
        set_a_word(&mut attrs, s_idx * 16 + 15, 0xffffffff);
        if n_tri_all == 0 {
            continue;
        }
        if a.instances.is_some() {
            let mi = if s_idx < slot_mesh.len() { slot_mesh[s_idx] as usize } else { 0 };
            if mi >= world_mesh.len() || !world_mesh[mi] {
                continue;
            }
            let _ = mi;
        }
        let o = s_idx * 12;
        let mut m = t_word(&tris, o + 3) as usize;
        let mut mm: Option<[f64; 16]> = None;
        if let Some(insts) = a.instances {
            let mi = slot_mesh[s_idx] as usize;
            let inst = &insts[single_idx[mi].unwrap()];
            mm = inst.m;
            if let Some(mat) = inst.material {
                if mat.is_finite() && mat.fract() == 0.0 && mat != 0xffffffffu32 as f64 {
                    m = mat as usize;
                }
            }
        }
        if m < p_info.len() && p_info[m].glow && a.tri_lights {
            let v0 = [tris_f(&tris, o), tris_f(&tris, o + 1), tris_f(&tris, o + 2)];
            let mut e1 = [tris_f(&tris, o + 4), tris_f(&tris, o + 5), tris_f(&tris, o + 6)];
            let mut e2 = [tris_f(&tris, o + 8), tris_f(&tris, o + 9), tris_f(&tris, o + 10)];
            let mut v0w = v0;
            if let Some(mv) = mm {
                v0w = to_world(&mv, v0, true);
                e1 = to_world(&mv, e1, false);
                e2 = to_world(&mv, e2, false);
            }
            set_a_word(&mut attrs, s_idx * 16 + 15, tri_lights_in.len() as u32);
            tri_lights_in.push(TriLightInput { v0: v0w, e1, e2, mat: m, l: p_info[m].l, two: p_info[m].thin });
        } else if m < p_info.len() && p_info[m].sheet {
            if let Some(mv) = mm {
                glass.push(world_slot(o, &mv, &mut glass_buf));
            } else {
                glass.push(o as isize);
            }
        }
    }
    let portals = if !glass_buf.is_empty() {
        let mut concat = vec![0.0f32; glass.len() * 12];
        for (i, off) in glass.iter().enumerate() {
            let src: &[f32] = if *off < 0 { &glass_buf[(-off - 1) as usize][..] } else { &tris[*off as usize..*off as usize + 12] };
            concat[i * 12..i * 12 + 12].copy_from_slice(&src[..12]);
        }
        let offs: Vec<usize> = (0..glass.len()).map(|i| i * 12).collect();
        portals_from(&concat, &offs)
    } else {
        let offs: Vec<usize> = glass.iter().filter(|o| **o >= 0).map(|o| *o as usize).collect();
        portals_from(&tris, &offs)
    };
    let has_glow = p_info.iter().any(|x| x.glow);
    let l = build_lights(
        &a.light_parts.env,
        a.light_parts.sun,
        &a.light_parts.lamps,
        &tri_lights_in,
        &a.light_parts.ies,
        &portals,
        a.up,
        a.r,
        has_glow,
    )?;
    for s_idx in 0..n_tri {
        let w = a_word(&attrs, s_idx * 16 + 15);
        if w != 0xffffffff {
            set_a_word(&mut attrs, s_idx * 16 + 15, w.wrapping_add(l.tri_base as u32));
        }
    }
    let tex_count = a.tex_layers.len();
    let mut textures = vec![0u8; tex_count.max(1) * crate::pt_spec::TEX_SIZE as usize * crate::pt_spec::TEX_SIZE as usize * 4];
    let layer_size = crate::pt_spec::TEX_SIZE as usize * crate::pt_spec::TEX_SIZE as usize * 4;
    for (i, px) in a.tex_layers.iter().enumerate() {
        let n = px.len().min(layer_size);
        textures[i * layer_size..i * layer_size + n].copy_from_slice(&px[..n]);
    }
    let has_t = a.mat_recs.iter().any(|r| r[11] > 0.0);
    let max_bounces: i64 = if has_t { 12 } else { 8 };
    let mut hu = vec![0u32; 128];
    let set_hf = |hu: &mut Vec<u32>, i: usize, v: f64| hu[i] = (v as f32).to_bits();
    hu[0] = crate::pt_spec::MAGIC;
    hu[1] = crate::pt_spec::SPEC_VERSION as u32;
    hu[2] = if n_tri_all > 0 { n_tri as u32 } else { 0 };
    hu[3] = node_count;
    hu[4] = a.mat_recs.len() as u32;
    hu[5] = l.count as u32;
    hu[6] = tex_count as u32;
    let hdr_flags = (if has_t { 1u32 } else { 0 }) | (if tex_count > 0 { 2u32 } else { 0 }) | (if a.night { 4u32 } else { 0 });
    hu[7] = hdr_flags;
    for k in 0..3 {
        set_hf(&mut hu, 8 + k, a.up[k]);
    }
    for k in 0..3 {
        set_hf(&mut hu, 12 + k, a.c[k]);
    }
    set_hf(&mut hu, 15, a.r);
    for i in 0..16 {
        set_hf(&mut hu, 16 + i, a.camera.world[i]);
    }
    let ip = invert4(&far_plane(&a.camera.proj, a.r * 200.0));
    for i in 0..16 {
        set_hf(&mut hu, 32 + i, ip[i]);
    }
    let env = &a.light_parts.env;
    for k in 0..3 {
        set_hf(&mut hu, 48 + k, env.zen[k]);
    }
    set_hf(&mut hu, 51, env.i);
    for k in 0..3 {
        set_hf(&mut hu, 52 + k, env.hor[k]);
    }
    set_hf(&mut hu, 55, max_bounces as f64);
    for k in 0..3 {
        set_hf(&mut hu, 56 + k, env.gnd[k]);
    }
    hu[11] = l.env as u32;
    hu[59] = l.sun;
    hu[60] = a.w as u32;
    hu[61] = a.h as u32;
    hu[62] = inst_count;
    hu[63] = 2;
    for (k, v) in &l.words {
        if *k < hu.len() {
            hu[*k] = *v;
        }
    }
    // camera words
    let cs = a.cam_settings;
    if let Some(_cs) = cs {
        let mut focus = a.r;
        let dof = js_truthy(get_prop(cs, "dof"));
        let focus_pos = get_prop(cs, "focus").and_then(|x| x.as_f64()).map(|f| f > 0.0).unwrap_or(false);
        if dof && !focus_pos && n_tri_all > 0 {
            let mut o = [0.0f64; 3];
            let mut d = [0.0f64; 3];
            crate::pt_camera::camera_ray(
                &hu,
                a.w as f64 / 2.0,
                a.h as f64 / 2.0,
                a.w as f64,
                a.h as f64,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                &mut o,
                &mut d,
            );
            let sc = crate::bvh_scene::scene_from_v2(&bvh_records, &tris, [hu[3], hu[62], hu[63]]);
            let mut hit = crate::bvh_scene::SceneHit::default();
            if crate::bvh_scene::scene_hit(&sc, o, d, 1e30, &mut hit) && hit.t > 0.0 {
                focus = hit.t;
            }
        }
        let cw = camera_words(Some(_cs), &a.camera.proj, focus);
        hu[hw("PROJ")] = cw.proj;
        hu[hw("LENS_R")] = cw.lens_r;
        hu[hw("FOCUS")] = cw.focus;
        hu[hw("BLADES")] = cw.blades;
        hu[hw("BLADE_ROT")] = cw.blade_rot;
        hu[hw("STEREO_IPD")] = cw.stereo_ipd;
    }
    if let Some(c1) = a.camera1 {
        let ip1 = invert4(&far_plane(&c1.proj, a.r * 200.0));
        hu[hw("MOTION")] = 1;
        for i in 0..16 {
            set_hf(&mut hu, hw("CAM1_W") + i, c1.world[i]);
        }
        for i in 0..16 {
            set_hf(&mut hu, hw("CAM1_PI") + i, ip1[i]);
        }
    }
    let n_groups = if js_truthy(get_prop(cs, "lightMix")) { l.groups.len() } else { 0 };
    let n_elem = if js_truthy(get_prop(cs, "elements")) {
        crate::pt_spec::ELEMENT_COUNT as usize
    } else if js_truthy(get_prop(cs, "denoise")) {
        crate::pt_spec::GUIDE_COUNT as usize
    } else {
        0
    };
    hu[hw("GROUPS")] = n_groups as u32;
    hu[hw("ELEMENTS")] = n_elem as u32;
    let mut ldat = l.ldat.clone();
    let has_media = a.vol_parts.is_some_and(|v| v.fog.is_some() || !v.grids.is_empty());
    let caustic_ok = matches!(get_prop(cs, "caustics"), Some(Value::Bool(true)))
        && !has_media
        && proj_is_normal(cs)
        && a.camera1.is_none()
        && n_groups == 0
        && n_elem < crate::pt_spec::ELEMENT_COUNT as usize;
    let caustic_blk = if caustic_ok {
        let cl = crate::pt_caustic::CausticLights { ldat: &l.ldat, rec: l.offsets.rec, count: l.count };
        crate::pt_caustic::caustic_block(&cl, a.r, &a.camera.proj, &a.camera.world, a.w, a.h, true)
    } else {
        None
    };
    let caustic_paths = caustic_blk.as_ref().map(|b| b.get_f32(34)).unwrap_or(0.0);
    let caustic_floats: Option<Vec<f32>> = caustic_blk.as_ref().map(|b| b.words.iter().map(|w| f32::from_bits(*w)).collect());
    let blk = if a.vol_parts.is_some() || caustic_blk.is_some() {
        let fog = a.vol_parts.and_then(|v| v.fog.as_ref());
        let grids: &[crate::pt_volume::GridSpec] = a.vol_parts.map(|v| v.grids.as_slice()).unwrap_or(&[]);
        crate::pt_volume::pack_volumes(a.up, fog, grids, caustic_floats.as_deref()).map_err(|e| e.to_string())?
    } else {
        None
    };
    if let Some(b) = blk {
        let v = 4usize.max(ldat.len().div_ceil(4) * 4);
        let mut merged = vec![0.0f32; v + b.words.len()];
        merged[..ldat.len()].copy_from_slice(&ldat);
        for (i, w) in b.words.iter().enumerate() {
            merged[v + i] = f32::from_bits(*w);
        }
        ldat = merged;
        hu[hw("VOL_OFF")] = v as u32;
    }
    let counts = PackCounts {
        tris: hu[2] as usize,
        nodes: node_count,
        instances: inst_count,
        mats: a.mat_recs.len(),
        lights: l.count,
        bounded: l.n_bounded,
        tri_lights: tri_lights_in.len(),
        portals: portals.len().min(MAX_PORTALS as usize),
        textures: tex_count,
    };
    let obj_of_id = a.instances.map(|ins| ins.iter().map(|it| it.obj.unwrap_or(-1)).collect());
    Ok(PackedOut {
        header: hu,
        tris,
        attrs,
        nodes: bvh_records,
        mats,
        ldat,
        textures,
        counts,
        keys: a.keys.to_vec(),
        max_bounces,
        c: a.c,
        r: a.r,
        flags: hdr_flags,
        w: a.w,
        h: a.h,
        two_level: inst_count > 0,
        caustics: caustic_blk.is_some(),
        caustic_paths,
        groups: l.groups.clone(),
        aux_stride: n_groups + n_elem,
        obj_of_id,
    })
}
fn tris_f(tris: &[f32], i: usize) -> f64 {
    tris[i] as f64
}

/// A bench scene mesh (`packBench`: RENDER-SPEC § 6.2 triangles directly, world or object space).
#[derive(Debug, Clone)]
pub struct BenchMesh {
    pub tris: Vec<f32>,
}
/// A bench scene instance.
#[derive(Debug, Clone)]
pub struct BenchInstance {
    pub mesh: usize,
    pub m: [f64; 16],
    pub material: Option<f64>,
}
/// The bench scene's environment: uniform radiance, gradient (hex colours) or black.
#[derive(Debug, Clone)]
pub enum BenchEnv {
    Uniform { radiance: f64 },
    Gradient { zenith: String, horizon: String, ground: String, intensity: Option<f64> },
    Black,
}
/// The bench scene's sun.
#[derive(Debug, Clone)]
pub struct BenchSun {
    pub dir: [f64; 3],
    pub tint: Option<String>,
    pub irradiance: f64,
}
/// A bench material: its name and OpenPBR parameters.
#[derive(Debug, Clone)]
pub struct BenchMaterial {
    pub name: String,
    pub params: Vec<(String, Param)>,
}
/// `compute`'s bench scene (`packBench` input).
#[derive(Debug, Clone)]
pub struct BenchScene {
    pub up: Option<[f64; 3]>,
    pub meshes: Vec<BenchMesh>,
    pub instances: Vec<BenchInstance>,
    pub env: BenchEnv,
    pub sun: Option<BenchSun>,
    pub materials: Vec<BenchMaterial>,
    pub lights: Vec<Lamp>,
    pub camera: CamPair,
}
fn hex_lin(hex: &str) -> [f64; 3] {
    let t = hex.replacen('#', "", 1);
    let n = u32::from_str_radix(&t, 16).unwrap_or(0);
    [((n >> 16) & 255) as f64, ((n >> 8) & 255) as f64, (n & 255) as f64].map(|x| crate::pt_spec::srgb_to_linear(x / 255.0))
}
/// `packBench(sc, {w, h, triLights})`: the bench scene → the packed buffers.
pub fn pack_bench(sc: &BenchScene, w: usize, h: usize, tri_lights: bool) -> Result<PackedOut, String> {
    let up = match sc.up {
        Some(u) => basis(u).0,
        None => basis([0.0, 0.0, 1.0]).0,
    };
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut boxes: Vec<[f64; 6]> = Vec::new();
    for m in &sc.meshes {
        let t = &m.tris;
        let mut b = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        let mut i = 0;
        while i < t.len() {
            for k in 0..3 {
                for e in [0usize, 4, 8] {
                    let v = t[i + k] as f64 + if e != 0 { t[i + e + k] as f64 } else { 0.0 };
                    if v < b[k] {
                        b[k] = v;
                    }
                    if v > b[3 + k] {
                        b[3 + k] = v;
                    }
                }
            }
            i += 12;
        }
        boxes.push(b);
    }
    for it in &sc.instances {
        let b = boxes[it.mesh];
        let m = &it.m;
        for cx in 0..8 {
            let p = [b[if cx & 1 != 0 { 3 } else { 0 }], b[if cx & 2 != 0 { 4 } else { 1 }], b[if cx & 4 != 0 { 5 } else { 2 }]];
            for k in 0..3 {
                let v = m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2] + m[12 + k];
                if v < lo[k] {
                    lo[k] = v;
                }
                if v > hi[k] {
                    hi[k] = v;
                }
            }
        }
    }
    let c = [
        if lo[0].is_finite() { (lo[0] + hi[0]) / 2.0 } else { 0.0 },
        if lo[1].is_finite() { (lo[1] + hi[1]) / 2.0 } else { 0.0 },
        if lo[2].is_finite() { (lo[2] + hi[2]) / 2.0 } else { 0.0 },
    ];
    let r = if lo[0].is_finite() { max(0.5, hypot3(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2.0) } else { 5.0 };
    let mut meshes: Vec<MeshOut> = Vec::new();
    for m in &sc.meshes {
        let t = &m.tris;
        let n = t.len() / 12;
        let mut attrs = vec![0.0f32; n * 16];
        let tris = t.clone();
        for i in 0..n {
            let o = i * 12;
            let e1 = [tris[o + 4] as f64, tris[o + 5] as f64, tris[o + 6] as f64];
            let e2 = [tris[o + 8] as f64, tris[o + 9] as f64, tris[o + 10] as f64];
            let mut nx = e1[1] * e2[2] - e1[2] * e2[1];
            let mut ny = e1[2] * e2[0] - e1[0] * e2[2];
            let mut nz = e1[0] * e2[1] - e1[1] * e2[0];
            let l = or(hypot3(nx, ny, nz), 1.0);
            nx /= l;
            ny /= l;
            nz /= l;
            for k in 0..3 {
                attrs[i * 16 + k * 4] = nx as f32;
                attrs[i * 16 + k * 4 + 1] = ny as f32;
                attrs[i * 16 + k * 4 + 2] = nz as f32;
                attrs[i * 16 + k * 4 + 3] = 0.0;
            }
        }
        meshes.push(MeshOut { tris, attrs, n });
    }
    let env = match &sc.env {
        BenchEnv::Uniform { radiance } => {
            EnvLight { zen: [1.0; 3], hor: [1.0; 3], gnd: [1.0; 3], i: *radiance, map: None, rotation: None, scale: None }
        }
        BenchEnv::Gradient { zenith, horizon, ground, intensity } => EnvLight {
            zen: crate::pt_spec::rgb_to_ap1(hex_lin(zenith)),
            hor: crate::pt_spec::rgb_to_ap1(hex_lin(horizon)),
            gnd: crate::pt_spec::rgb_to_ap1(hex_lin(ground)),
            i: intensity.unwrap_or(1.0),
            map: None,
            rotation: None,
            scale: None,
        },
        BenchEnv::Black => EnvLight { zen: [0.0; 3], hor: [0.0; 3], gnd: [0.0; 3], i: 0.0, map: None, rotation: None, scale: None },
    };
    let sun = sc.sun.as_ref().map(|s| {
        let tint = s.tint.as_deref().unwrap_or("#ffffff");
        let e = crate::pt_spec::rgb_to_ap1(hex_lin(tint)).map(|x| x * s.irradiance);
        SunLight { dir: s.dir, e }
    });
    let mat_recs: Vec<Vec<f32>> = sc
        .materials
        .iter()
        .map(|m| {
            let refs: Vec<(&str, Param)> = m.params.iter().map(|(k, p)| (k.as_str(), p.clone())).collect();
            openpbr_record(&refs)
        })
        .collect();
    let instances: Vec<InstIn> =
        sc.instances.iter().map(|it| InstIn { mesh: it.mesh, m: Some(it.m), material: it.material, obj: None }).collect();
    let keys: Vec<String> = sc.materials.iter().map(|m| m.name.clone()).collect();
    let lp = LightParts { env, sun, lamps: sc.lights.clone(), ies: Vec::new() };
    let ink = AssembleIn {
        up,
        c,
        r,
        meshes: &meshes,
        instances: Some(&instances),
        mat_recs: &mat_recs,
        tex_layers: &[],
        light_parts: &lp,
        night: false,
        camera: sc.camera,
        camera1: None,
        cam_settings: None,
        w,
        h,
        keys: &keys,
        tri_lights,
        vol_parts: None,
    };
    assemble(&ink)
}

/// The settings' media as `volumeParts` reads them (the `fog` and `volume` keys of render settings).
#[derive(Debug, Clone, Default)]
pub struct VolumeData {
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub data: Vec<f32>,
}
/// `volumeParts(settings, {up, c, R, groundAt, volumeData})`.
pub fn volume_parts(
    settings: &Value,
    up: [f64; 3],
    c: [f64; 3],
    r_radius: f64,
    ground_at: f64,
    volume_data: Option<&VolumeData>,
) -> Option<VolParts> {
    let get = |k: &str| settings.as_object().and_then(|o| o.get(k));
    let f = get("fog");
    let v = get("volume");
    let fog = match f {
        Some(fv) if js_truthy(fv.get("on")) => {
            let vis = fv.get("visibility").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
            let top = fv.get("top").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
            let col = fv.get("color").and_then(|x| x.as_str()).unwrap_or("");
            let g = fv.get("g").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
            Some(crate::pt_volume::FogSpec { sigma: crate::pt_volume::fog_sigma(vis), top: ground_at + top, albedo: hex_to_ap1(col), g })
        }
        _ => None,
    };
    let mut grids: Vec<crate::pt_volume::GridSpec> = Vec::new();
    if let Some(vv) = v {
        if js_truthy(vv.get("on")) {
            let kind = vv.get("kind").and_then(|x| x.as_str()).unwrap_or("");
            let g: Option<(usize, usize, usize, Vec<f32>)> = if kind == "file" {
                volume_data.map(|d| (d.nx, d.ny, d.nz, d.data.clone()))
            } else {
                let n = vv.get("res").and_then(|x| x.as_f64()).filter(|x| *x != 0.0).unwrap_or(48.0) as usize;
                let seed = vv.get("seed").and_then(|x| x.as_f64()).filter(|x| *x != 0.0).unwrap_or(1.0);
                let data = if kind == "plume" { crate::pt_volume::plume_grid(n, seed) } else { crate::pt_volume::cloud_grid(n, seed) };
                Some((n, n, n, data))
            };
            if let Some((nx, ny, nz, data)) = g {
                let vsize = vv.get("size").and_then(|x| x.as_f64()).unwrap_or(0.0);
                let size = if vsize > 0.0 { vsize } else { max(1.0, r_radius * 0.8) };
                let dx = vv.get("dx").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
                let dy = vv.get("dy").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
                let dz = vv.get("dz").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
                let yaw = or(vv.get("yaw").and_then(|x| x.as_f64()).unwrap_or(0.0), 0.0);
                let place = crate::pt_volume::place_box(&crate::pt_volume::BoxSpec {
                    centre: [c[0] + dx, c[1] + dy, c[2] + dz],
                    size,
                    nx: nx as f64,
                    ny: ny as f64,
                    nz: nz as f64,
                    up,
                    yaw,
                });
                let density = vv.get("density").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
                let col = vv.get("color").and_then(|x| x.as_str()).unwrap_or("");
                let gv = vv.get("g").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
                grids.push(crate::pt_volume::GridSpec {
                    data,
                    nx: nx as f64,
                    ny: ny as f64,
                    nz: nz as f64,
                    rows: place.0,
                    scale: (density * 10.0) / size,
                    albedo: hex_to_ap1(col),
                    g: gv,
                });
            }
        }
    }
    if fog.is_some() || !grids.is_empty() { Some(VolParts { fog, grids }) } else { None }
}

// ---- material library front doors (materials.js / textures.js / looks.js) ----

/// A library texture layer: one 512 × 512 RGBA layer (rgb sRGB albedo, a = roughness), bilinearly resampled from the
/// tile's own shape (`libLayer(id)`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibLayer {
    pub px: Vec<u8>,
    pub size: [f64; 2],
}

/// `libLayer(id)`: a library material's texture resampled to TEX_SIZE × TEX_SIZE × 4; None when the material has no tex.
pub fn lib_layer(id: &str) -> Option<LibLayer> {
    let m = crate::materials::material(id)?;
    let ts = m.tex?;
    let n = crate::pt_spec::TEX_SIZE as usize;
    let t = crate::textures::make_texture(&crate::textures::TexInput::from_lib(&ts), n).ok()?;
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        let sy = (((y as f64 + 0.5) * t.h as f64) / n as f64).floor().min((t.h - 1) as f64) as usize;
        for x in 0..n {
            let sx = (((x as f64 + 0.5) * t.w as f64) / n as f64).floor().min((t.w - 1) as f64) as usize;
            let si = sy * t.w + sx;
            let o = (y * n + x) * 4;
            out[o] = t.albedo[si * 4];
            out[o + 1] = t.albedo[si * 4 + 1];
            out[o + 2] = t.albedo[si * 4 + 2];
            out[o + 3] = round(f64::from(t.rough[si]) * 255.0) as u8;
        }
    }
    Some(LibLayer { px: out, size: ts.size })
}

fn value_param(v: &Value) -> Option<Param> {
    match v {
        Value::Bool(b) => Some(Param::B(*b)),
        Value::Number(n) => n.as_f64().map(Param::N),
        Value::String(s) => Some(Param::H(s.clone())),
        Value::Array(a) if a.len() >= 3 && a[..3].iter().all(|x| x.as_f64().map(|f| f.is_finite()).unwrap_or(false)) => {
            Some(Param::C([a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]))
        }
        _ => None,
    }
}

/// `materialRecord(key, settings, scene, tex)`: the record for one of the apps' material keys — the ground, a
/// materials.js library entry (`mat:`), an imported image (`img:`), or a look for a colour key (`#rrggbb`/`default`).
pub fn material_record(
    key: &str,
    settings: Option<&Value>,
    default_color: &str,
    own_look: Option<&str>,
    tex: Option<&RecordTex>,
) -> Vec<f32> {
    let mut color = "#e6e3dc".to_string();
    let mut rough = 0.78;
    let mut metal = 0.0;
    let mut glass = 0.0;
    let mut handled = false;
    if key == "__ground" {
        let plain =
            settings.and_then(|s| s.get("sky")).and_then(|v| v.as_str()).and_then(crate::looks::sky).map(|s| s.plain).unwrap_or(false);
        color = if plain { "#f4f4f2" } else { "#cbc6bb" }.to_string();
        rough = 1.0;
        handled = true;
    } else if let Some(rest) = key.strip_prefix("mat:") {
        if let Some(m) = crate::materials::material(rest) {
            handled = true;
            if let Some(pbr) = &m.pbr {
                // a node material (MT.1): its own OpenPBR parameters
                if let Some(obj) = pbr.as_object() {
                    let pairs: Vec<(&str, Param)> = obj.iter().filter_map(|(k, v)| value_param(v).map(|p| (k.as_str(), p))).collect();
                    return record_from(&pairs, tex);
                }
            }
            color = m.color.clone();
            rough = m.rough;
            metal = m.metal;
            glass = m.glass;
            if let Some(disp) = m.disp {
                // MW.521: a gem entry — a solid with its own index and Diamond dispersion
                let c0 = hex_to_ap1(&color);
                let ior = m.ior.filter(|x| *x != 0.0).unwrap_or(1.5);
                return record_from(
                    &[
                        ("base_color", Param::C(c0)),
                        ("specular_roughness", Param::N(rough)),
                        ("specular_ior", Param::N(ior)),
                        ("base_metalness", Param::N(0.0)),
                        ("transmission_weight", Param::N(glass)),
                        ("transmission_color", Param::C(c0)),
                        ("transmission_dispersion_scale", Param::N(1.0)),
                        ("transmission_dispersion_abbe_number", Param::N(disp)),
                        ("geometry_thin_walled", Param::B(false)),
                    ],
                    tex,
                );
            }
        }
    } else if key.starts_with("img:") {
        handled = true;
        // the texture's average colour: a '#rrggbb' at the end of the key, else grey
        let tail = if key.len() >= 7 { &key[key.len() - 7..] } else { "" };
        let b = tail.as_bytes();
        if b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit()) {
            color = tail.to_string();
        } else {
            color = "#b4b4b4".to_string();
        }
        rough = 0.7;
    }
    if !handled {
        let l = crate::looks::look_for(key, settings, default_color, own_look);
        color = l.color.clone();
        rough = l.rough;
        metal = l.metal;
        glass = l.glass;
        if let Some(abbe) = l.dispersion {
            // MW.521: a solid that splits light by its Abbe number
            let c1 = hex_to_ap1(&color);
            let ior = l.ior.filter(|x| *x != 0.0).unwrap_or(1.5);
            return record_from(
                &[
                    ("base_color", Param::C(c1)),
                    ("specular_roughness", Param::N(rough)),
                    ("specular_ior", Param::N(ior)),
                    ("base_metalness", Param::N(0.0)),
                    ("transmission_weight", Param::N(glass)),
                    ("transmission_color", Param::C(c1)),
                    ("transmission_dispersion_scale", Param::N(1.0)),
                    ("transmission_dispersion_abbe_number", Param::N(abbe)),
                    ("geometry_thin_walled", Param::B(false)),
                ],
                tex,
            );
        }
    }
    let c = hex_to_ap1(&color);
    // the mapping of today's looks (RENDER-SPEC § 5.1): roughness drives the specular lobe; glass is a thin sheet tinted by its colour
    record_from(
        &[
            ("base_color", Param::C(c)),
            ("specular_roughness", Param::N(rough)),
            ("base_metalness", Param::N(metal)),
            ("transmission_weight", Param::N(glass)),
            ("transmission_color", Param::C(c)),
            ("geometry_thin_walled", Param::B(glass > 0.0)),
        ],
        tex,
    )
}

// ---- app light parts (looks.js skies/sun, pt-sky physical/HDRI, pt-ies profiles) ----

/// What `appLightParts` returns: the env/sun/lamps/IES parts for `buildLights`, the scene's up and radius, the night
/// flag, the sky that was chosen, its environment intensity and the notes (no_hdri, ies:<code>:<name>).
#[derive(Debug, Clone)]
pub struct AppLightParts {
    pub env: EnvLight,
    pub sun: Option<SunLight>,
    pub lamps: Vec<Lamp>,
    pub ies: Vec<Vec<f32>>,
    pub up: [f64; 3],
    pub r: f64,
    pub night: bool,
    pub sky: crate::looks::Sky,
    pub env_i: f64,
    pub notes: Vec<String>,
}

fn setting_num(s: Option<&Value>, k: &str) -> Option<f64> {
    s.and_then(|v| v.get(k)).and_then(|x| x.as_f64())
}

/// `appLightParts(scene, settings, R, {hdri})`: parts the app's sky (gradient, physical, HDRI), sun, lamps (+ IES by
/// name). `scene_up`/`scene_sun` are the scene's up vector and sun direction (toward the sun); `scene_lights` are the
/// app's lamps.
pub fn app_light_parts(
    scene_up: Option<[f64; 3]>,
    scene_sun: Option<[f64; 3]>,
    scene_lights: &[Lamp],
    settings: Option<&Value>,
    r: f64,
    hdri: Option<&crate::pt_sky::Image>,
) -> AppLightParts {
    let s = settings.filter(|v| v.is_object());
    let sky_key = s.and_then(|v| v.get("sky")).and_then(|x| x.as_str()).filter(|k| crate::looks::sky(k).is_some()).unwrap_or("clear");
    let sky0 = *crate::looks::sky(sky_key).unwrap_or_else(|| crate::looks::sky("clear").unwrap());
    let up = crate::pt_pack::basis(scene_up.unwrap_or([0.0, 0.0, 1.0])).0;
    let night = !sky0.plain && !sky0.hdri && scene_sun.is_none();
    let (sky, env_i) = if night { (crate::looks::NIGHT, 1.0) } else { (sky0, if sky0.plain { 1.2 } else { 1.0 }) };
    let env_rotation = setting_num(s, "envRotation").filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(0.0);
    let env_exposure = setting_num(s, "envExposure").filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(0.0);
    let mut env = EnvLight {
        zen: hex_to_ap1(sky.zenith),
        hor: hex_to_ap1(sky.horizon),
        gnd: hex_to_ap1(sky.ground),
        i: env_i,
        map: None,
        rotation: Some((env_rotation * PI) / 180.0),
        scale: Some(2.0f64.jpow(env_exposure)),
    };
    let sun_up = match scene_sun {
        Some(sd) => !night && sky.sun > 0.0 && (sd[0] * up[0] + sd[1] * up[1] + sd[2] * up[2]) > 0.02,
        None => false,
    };
    let mut sun: Option<SunLight> = if sun_up {
        let sd = scene_sun.unwrap();
        let t = hex_to_ap1(sky.tint);
        Some(SunLight { dir: sd, e: [t[0] * sky.sun, t[1] * sky.sun, t[2] * sky.sun] })
    } else {
        None
    };
    let mut notes: Vec<String> = Vec::new();
    if !night && sky0.physical {
        // Preetham's sky in the scene's daylight scale (sun 3.2 ⇔ ~100 klux: 1 kcd/m² → 0.032), the sun through the atmosphere
        let t = setting_num(s, "turbidity").filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(3.0);
        let sd = scene_sun.unwrap_or([0.0, 0.0, 1.0]);
        let p = crate::pt_sky::preetham(sd, up, t);
        env.map = Some(crate::pt_sky::bake_env_map(
            |d| {
                let c = p.radiance(d);
                let a = crate::pt_spec::rgb_to_ap1(c);
                [a[0] * 0.032, a[1] * 0.032, a[2] * 0.032]
            },
            256,
            128,
            up,
            0.0,
        ));
        env.rotation = Some(0.0);
        if sun.is_some() {
            let cos_sun = (sd[0] * up[0] + sd[1] * up[1] + sd[2] * up[2]) / or(hypot3(sd[0], sd[1], sd[2]), 1.0);
            let tau = crate::pt_sky::sun_transmittance(cos_sun, t);
            let ref_v = crate::pt_sky::sun_transmittance(1.0, 3.0)[1];
            let clear_sun = crate::looks::sky("clear").unwrap().sun;
            let lin = [tau[0] / ref_v * clear_sun, tau[1] / ref_v * clear_sun, tau[2] / ref_v * clear_sun];
            sun = Some(SunLight { dir: sd, e: crate::pt_spec::rgb_to_ap1(lin) });
        }
    } else if sky0.hdri {
        if let Some(img) = hdri {
            env.map = Some(crate::pt_sky::env_from_image(img, 2048));
            sun = None;
        } else {
            notes.push("no_hdri".to_string());
        }
    }
    // IES profiles by lamp name (settings.ies: {name: {file, text}})
    let mut ies: Vec<Vec<f32>> = Vec::new();
    let mut by_name: Vec<(String, f64)> = Vec::new();
    if let Some(map) = s.and_then(|v| v.get("ies")).and_then(|v| v.as_object()) {
        for (name, v) in map {
            let text = v.get("text").and_then(|x| x.as_str());
            match text {
                Some(t) => match crate::pt_ies::read_ies(t) {
                    Ok(prof) => {
                        by_name.push((name.clone(), ies.len() as f64));
                        ies.push(crate::pt_ies::profile_grid(&prof, IES_THETA as usize, IES_PHI as usize));
                    }
                    Err(e) => notes.push(format!("ies:{}:{}", e.code, name)),
                },
                None => {
                    let code = if v.is_null() { "bad" } else { "not_ies" };
                    notes.push(format!("ies:{code}:{name}"));
                }
            }
        }
    }
    let lamps: Vec<Lamp> = scene_lights
        .iter()
        .map(|l| {
            let mut l2 = l.clone();
            if let Some((_, idx)) = by_name.iter().find(|(n, _)| *n == l.name) {
                l2.ies = Some(*idx);
            }
            l2
        })
        .collect();
    AppLightParts { env, sun, lamps, ies, up, r, night, sky, env_i, notes }
}

// ---- the scene front door: packScene ----

/// An item of a pack scene (`scene.items`): the index of its geometry (the shared geometry object), its placement
/// matrix (column-major), its look key and whether it is a line item (skipped).
#[derive(Debug, Clone, Default)]
pub struct SceneItem {
    pub geometry: Option<usize>,
    pub matrix: Option<[f64; 16]>,
    pub look: Option<String>,
    pub lines: bool,
}
/// The scene's world bounds (`scene.bounds`).
#[derive(Debug, Clone, Copy)]
pub struct SceneBounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}
/// The adapter's plain scene (`packScene` input): the shared geometries, the placed items, section planes, sun and
/// lamps, the ground height, the look fallback and own looks, and the camera for the render's aspect.
pub struct SceneIn<'a> {
    pub up: Option<[f64; 3]>,
    pub bounds: Option<SceneBounds>,
    pub geometries: &'a [GeometryData],
    pub items: &'a [SceneItem],
    pub clip: &'a [Plane],
    pub ground_at: Option<f64>,
    pub sun: Option<[f64; 3]>,
    pub lights: &'a [Lamp],
    pub default_color: &'a str,
    pub looks: Option<&'a HashMap<String, String>>,
    pub camera: CamPair,
}
/// `packScene`'s options: the picture size, imported image layers by key, instancing, the HDRI, a second camera for
/// motion blur and the volume data.
pub struct SceneOpts<'a> {
    pub w: usize,
    pub h: usize,
    pub images: Option<&'a HashMap<String, Vec<u8>>>,
    pub instancing: bool,
    pub hdri: Option<&'a crate::pt_sky::Image>,
    pub camera1: Option<CamPair>,
    pub volume_data: Option<&'a VolumeData>,
}
/// The packed scene and the light parts' notes.
pub struct PackSceneOut {
    pub out: PackedOut,
    pub notes: Vec<String>,
}

struct PackMats<'a> {
    keys: Vec<String>,
    index: HashMap<String, usize>,
    tex_layers: Vec<Vec<u8>>,
    tex_of: HashMap<String, Option<RecordTex>>,
    mat_recs: Vec<Vec<f32>>,
    settings: Option<&'a Value>,
    default_color: &'a str,
    looks: Option<&'a HashMap<String, String>>,
    images: Option<&'a HashMap<String, Vec<u8>>>,
}

impl PackMats<'_> {
    fn rec(&self, key: &str, tex: Option<&RecordTex>) -> Vec<f32> {
        let own = self.looks.and_then(|m| m.get(key)).map(|s| s.as_str());
        material_record(key, self.settings, self.default_color, own, tex)
    }
    fn layer_for(&mut self, key: &str) -> Option<RecordTex> {
        if let Some(t) = self.tex_of.get(key) {
            return t.clone();
        }
        let mut t: Option<RecordTex> = None;
        if let Some(rest) = key.strip_prefix("mat:") {
            if let Some(nl) = crate::materials::material_layers(rest, crate::pt_spec::TEX_SIZE as usize) {
                // a node material's baked layers (MT.1, § 6.6)
                let push = |px: Option<Vec<u8>>, layers: &mut Vec<Vec<u8>>| -> Option<f64> {
                    match px {
                        Some(p) => {
                            layers.push(p);
                            Some((layers.len() - 1) as f64)
                        }
                        None => Some(-1.0),
                    }
                };
                let layer = push(nl.base, &mut self.tex_layers);
                let data = push(nl.data, &mut self.tex_layers);
                let emit = push(nl.emit, &mut self.tex_layers);
                t = Some(RecordTex {
                    layer,
                    data,
                    emit,
                    scale: Some([1.0 / nl.size[0], 1.0 / nl.size[1]]),
                    rough: nl.rough,
                    normal: nl.normal,
                    metal: nl.metal,
                    opacity: nl.opacity,
                    mapping: Some(nl.mapping as f64),
                    sharpness: Some(nl.sharpness),
                    normal_strength: Some(nl.normal_strength),
                });
            } else if let Some(lr) = lib_layer(rest) {
                self.tex_layers.push(lr.px);
                t = Some(RecordTex {
                    layer: Some((self.tex_layers.len() - 1) as f64),
                    data: None,
                    emit: None,
                    scale: Some([1.0 / lr.size[0], 1.0 / lr.size[1]]),
                    rough: true,
                    normal: false,
                    metal: false,
                    opacity: false,
                    mapping: None,
                    sharpness: None,
                    normal_strength: None,
                });
            }
        } else if let Some(rest) = key.strip_prefix("img:") {
            let _ = rest;
            if let Some(px) = self.images.and_then(|m| m.get(key)) {
                self.tex_layers.push(px.clone());
                t = Some(RecordTex {
                    layer: Some((self.tex_layers.len() - 1) as f64),
                    data: None,
                    emit: None,
                    scale: Some([1.0, 1.0]),
                    rough: false,
                    normal: false,
                    metal: false,
                    opacity: false,
                    mapping: None,
                    sharpness: None,
                    normal_strength: None,
                });
            }
        }
        self.tex_of.insert(key.to_string(), t.clone());
        t
    }
    fn mat_index(&mut self, k: &str) -> usize {
        if let Some(&mi) = self.index.get(k) {
            return mi;
        }
        let mi = self.keys.len();
        self.index.insert(k.to_string(), mi);
        self.keys.push(k.to_string());
        let t = self.layer_for(k);
        let r = self.rec(k, t.as_ref());
        self.mat_recs.push(r);
        mi
    }
    fn is_emissive(&mut self, it: &SceneItem) -> bool {
        let key = it.look.clone().unwrap_or_else(|| "default".to_string());
        let mi = self.mat_index(&key);
        let r = self.mat_recs[mi].clone();
        r[23] > 0.0 && (r[20] > 0.0 || r[21] > 0.0 || r[22] > 0.0)
    }
}

/// `packScene(scene, settings, {w, h, images, instancing, hdri, camera1, volumeData})`: the adapter's plain scene →
/// the packed buffers (material keys with their layers, the ground plane, two-level instancing when possible, lights
/// from the app's sky/sun/lamps, camera and media).
pub fn pack_scene(scene: &SceneIn, settings: Option<&Value>, opts: &SceneOpts) -> Result<PackSceneOut, String> {
    let up = basis(scene.up.unwrap_or([0.0, 0.0, 1.0])).0;
    let (c, r_radius) = match &scene.bounds {
        Some(bb) => {
            let c = [0, 1, 2].map(|k| (bb.min[k] + bb.max[k]) / 2.0);
            let rr = max(hypot3(bb.max[0] - bb.min[0], bb.max[1] - bb.min[1], bb.max[2] - bb.min[2]) / 2.0, 0.5);
            (c, rr)
        }
        None => ([0.0, 0.0, 0.0], 5.0),
    };
    let empty = serde_json::json!({});
    let s0: &Value = settings.unwrap_or(&empty);
    let ground_on = settings.map(|s| s.get("ground") != Some(&Value::Bool(false))).unwrap_or(false);
    let ground_at = scene.ground_at.unwrap_or(0.0);

    // materials: 0 = ground, then one per key (textures as layers)
    let mut pm = PackMats {
        keys: vec!["__ground".to_string()],
        index: HashMap::from([("__ground".to_string(), 0usize)]),
        tex_layers: Vec::new(),
        tex_of: HashMap::new(),
        mat_recs: Vec::new(),
        settings,
        default_color: scene.default_color,
        looks: scene.looks,
        images: opts.images,
    };
    let ground_rec = pm.rec("__ground", None);
    pm.mat_recs.push(ground_rec);

    // the ground: a square of side 120 R, square to up, at groundAt (world space)
    let mut ground_mesh: Option<MeshOut> = None;
    if ground_on {
        let (_, e1, e2) = basis(up);
        let s = r_radius * 60.0;
        let lift = (c[0] * up[0] + c[1] * up[1] + c[2] * up[2]) - ground_at + r_radius * 1e-4;
        let g0 = [c[0] - up[0] * lift, c[1] - up[1] * lift, c[2] - up[2] * lift];
        let q = |a: f64, b: f64| -> [f32; 3] {
            [(g0[0] + e1[0] * a + e2[0] * b) as f32, (g0[1] + e1[1] * a + e2[1] * b) as f32, (g0[2] + e1[2] * a + e2[2] * b) as f32]
        };
        let corners = [q(-s, -s), q(s, -s), q(s, s), q(-s, -s), q(s, s), q(-s, s)];
        let pos: Vec<f32> = corners.iter().flat_map(|p| p.iter().copied()).collect();
        let mut nor = Vec::with_capacity(18);
        for _ in 0..6 {
            nor.extend_from_slice(&[up[0] as f32, up[1] as f32, up[2] as f32]);
        }
        let baked = Baked {
            n: 2,
            pos,
            nor,
            uv: vec![0.0f32; 12],
            look: Vec::new(),
            obj: vec![i64::from(crate::pt_spec::GROUND_OBJ), i64::from(crate::pt_spec::GROUND_OBJ)],
        };
        ground_mesh = Some(mesh_records(&baked, |_| 0));
    }

    // the items (a mesh item has a geometry; line items and missing geometries are skipped)
    let items: Vec<usize> = (0..scene.items.len())
        .filter(|&i| {
            let it = &scene.items[i];
            !it.lines && it.geometry.map(|g| g < scene.geometries.len()).unwrap_or(false)
        })
        .collect();
    let geoms: Vec<usize> = {
        let mut counts: Vec<(usize, usize)> = Vec::new();
        for &ii in &items {
            let gi = scene.items[ii].geometry.unwrap();
            if let Some(e) = counts.iter_mut().find(|(g, _)| *g == gi) {
                e.1 += 1;
            } else {
                counts.push((gi, 1));
            }
        }
        counts.into_iter().filter(|(_, n)| *n > 1).map(|(g, _)| g).collect()
    };
    let two = opts.instancing && scene.clip.is_empty() && items.len() > 1 && !geoms.is_empty();
    let identity: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let mut meshes_opt: Option<Vec<MeshOut>> = None;
    let mut instances_opt: Option<Vec<InstIn>> = None;
    if two {
        // a mesh per distinct geometry (object space, its first placement's look); an instance per placement (its own look)
        let mut mesh_of: Vec<(usize, isize)> = Vec::new();
        let mut meshes: Vec<MeshOut> = Vec::new();
        let mut instances: Vec<InstIn> = Vec::new();
        let mut glow_idx: Vec<i64> = Vec::new();
        for (i, &ii) in items.iter().enumerate() {
            if pm.is_emissive(&scene.items[ii]) {
                glow_idx.push(i as i64);
            }
        }
        if !glow_idx.is_empty() {
            let glow_items: Vec<BakeItem> = glow_idx
                .iter()
                .map(|&i| {
                    let it = &scene.items[items[i as usize]];
                    BakeItem {
                        geometry: Some(scene.geometries[it.geometry.unwrap()].clone()),
                        matrix: it.matrix,
                        look: it.look.clone(),
                        lines: false,
                    }
                })
                .collect();
            let baked = bake_triangles(&glow_items, &[], Some(&glow_idx));
            if baked.n > 0 {
                let baked_ref = &baked;
                let mesh = mesh_records(baked_ref, |i| pm.mat_index(&baked_ref.look[i]));
                meshes.push(mesh);
                instances.push(InstIn { mesh: meshes.len() - 1, m: Some(identity), material: Some(0xffffffffu32 as f64), obj: Some(-1) });
            }
        }
        for (ii_pos, &ii) in items.iter().enumerate() {
            let it = &scene.items[ii];
            if pm.is_emissive(it) {
                continue;
            }
            let gi = it.geometry.unwrap();
            let have = mesh_of.iter().find(|(g, _)| *g == gi).map(|(_, m)| *m);
            let mi = match have {
                Some(m) => m,
                None => {
                    let baked = bake_triangles(
                        &[BakeItem { geometry: Some(scene.geometries[gi].clone()), matrix: None, look: it.look.clone(), lines: false }],
                        &[],
                        None,
                    );
                    if baked.n == 0 {
                        mesh_of.push((gi, -1));
                        continue;
                    }
                    let key = it.look.clone().unwrap_or_else(|| "default".to_string());
                    let m0 = pm.mat_index(&key);
                    let mesh = mesh_records(&baked, |_| m0);
                    meshes.push(mesh);
                    let m = (meshes.len() - 1) as isize;
                    mesh_of.push((gi, m));
                    m
                }
            };
            if mi < 0 {
                continue;
            }
            let key = it.look.clone().unwrap_or_else(|| "default".to_string());
            let material = pm.mat_index(&key);
            instances.push(InstIn {
                mesh: mi as usize,
                m: Some(it.matrix.unwrap_or(identity)),
                material: Some(material as f64),
                obj: Some(ii_pos as i64),
            });
        }
        if let Some(gm) = ground_mesh.take() {
            meshes.push(gm);
            instances.push(InstIn { mesh: meshes.len() - 1, m: Some(identity), material: Some(0.0), obj: Some(-2) });
        }
        if !instances.is_empty() {
            meshes_opt = Some(meshes);
            instances_opt = Some(instances);
        }
    }
    let meshes: Vec<MeshOut> = match meshes_opt {
        Some(m) => m,
        None => {
            let bake_items: Vec<BakeItem> = items
                .iter()
                .map(|&ii| {
                    let it = &scene.items[ii];
                    BakeItem {
                        geometry: Some(scene.geometries[it.geometry.unwrap()].clone()),
                        matrix: it.matrix,
                        look: it.look.clone(),
                        lines: false,
                    }
                })
                .collect();
            let baked = bake_triangles(&bake_items, scene.clip, None);
            let baked_ref = &baked;
            let mut mesh = mesh_records(baked_ref, |i| pm.mat_index(&baked_ref.look[i]));
            if let Some(gm) = ground_mesh.take() {
                // the ground joins the one mesh
                let n = mesh.n + 2;
                let mut t = vec![0.0f32; n * 12];
                t[..mesh.tris.len()].copy_from_slice(&mesh.tris);
                t[mesh.n * 12..mesh.n * 12 + gm.tris.len()].copy_from_slice(&gm.tris);
                let mut a = vec![0.0f32; n * 16];
                a[..mesh.attrs.len()].copy_from_slice(&mesh.attrs);
                a[mesh.n * 16..mesh.n * 16 + gm.attrs.len()].copy_from_slice(&gm.attrs);
                mesh = MeshOut { tris: t, attrs: a, n };
            }
            vec![mesh]
        }
    };
    let parts = app_light_parts(scene.up, scene.sun, scene.lights, settings, r_radius, opts.hdri);
    // RN.4: two-point perspective levels the camera (a normal projection only); camera1 = the camera at the shutter's close
    let two_point = js_truthy(s0.get("twoPoint"));
    let proj_normal = match s0.get("projection") {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s == "normal",
        Some(v) => !js_truthy(Some(v)),
    };
    let mut camera = scene.camera;
    if two_point && proj_normal {
        let (w, p) = level_camera(&camera.world, &camera.proj, up);
        camera = CamPair { world: w, proj: p };
    }
    let camera1 = match opts.camera1 {
        Some(mut c1) => {
            if two_point {
                let (w, p) = level_camera(&c1.world, &c1.proj, up);
                c1 = CamPair { world: w, proj: p };
            }
            Some(c1)
        }
        None => None,
    };
    let vol_parts = volume_parts(s0, up, c, r_radius, ground_at, opts.volume_data);
    let light_parts = LightParts { env: parts.env, sun: parts.sun, lamps: parts.lamps, ies: parts.ies };
    let out = assemble(&AssembleIn {
        up,
        c,
        r: r_radius,
        meshes: &meshes,
        instances: instances_opt.as_deref(),
        mat_recs: &pm.mat_recs,
        tex_layers: &pm.tex_layers,
        light_parts: &light_parts,
        night: parts.night,
        camera,
        camera1,
        cam_settings: Some(s0),
        w: opts.w,
        h: opts.h,
        keys: &pm.keys,
        tri_lights: true,
        vol_parts: vol_parts.as_ref(),
    })?;
    Ok(PackSceneOut { out, notes: parts.notes })
}
