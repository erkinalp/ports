//! render/pt-pack.js — the adapter's plain scene → the buffers every path-tracing kernel reads (RENDER-SPEC § 6; 0.7
//! RN.1). This module holds the DOM-free core of `modelcraft-v0.14.0/app/render/pt-pack.js`: `OPENPBR_DEFAULTS`,
//! `recordFrom`, `finishRecord`, `openpbrRecord`, `emissionOf`, `portalsFrom`, `buildLights`, `invert4`, `farPlane`,
//! `basis` and `setCamera`. (The three.js geometry baker, `materialRecord`/`appLightParts` and `packScene` — which need
//! looks.js/materials.js/textures.js and three BufferGeometry accessors — are still to port.)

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
        tree.nodes.len() * 16,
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
