//! render/pt-mix.js — light mixing and render elements after a render (0.7 RN.6; RENDER-SPEC § 7). No DOM; imports pt-spec
//! and pt-post. The kernels leave per pixel the picture (`accum`: Σ rgb, samples) and, when asked, `aux`: the render
//! elements then one Σ rgb per light group. Ported from `modelcraft-v0.14.0/app/render/pt-mix.js`: SHOW, MAX_PRESETS,
//! mix_key, MixGroup, MixEntry, MixMap, clean_mix, is_plain_mix, mix_gains, hash_color, mixed_linear and compose (beauty /
//! noisy / lighting elements through pt-post; albedo, normal, depth, objects and materials as 8-bit guides; the denoised
//! picture or denoised mix standing in for the beauty).

use serde_json::Value;

use crate::exr_cube::Cube;
use crate::js::{num_str, round};
use crate::jsmath::JsMath;
use crate::pt_post as P;
use crate::pt_spec::{AP1_TO_REC709, ELEMENTS, hex_to_ap1, linear_to_srgb, mul3};

pub const SHOW: [&str; 14] = [
    "beauty",
    "noisy",
    "albedo",
    "normal",
    "depth",
    "diffuseDirect",
    "diffuseIndirect",
    "specularDirect",
    "specularIndirect",
    "transmissionDirect",
    "transmissionIndirect",
    "emission",
    "objects",
    "materials",
];
pub const MAX_PRESETS: i64 = 20;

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
fn js_to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc().rem_euclid(4294967296.0);
    if m >= 2147483648.0 { (m - 4294967296.0) as i32 } else { m as i32 }
}
fn truthy_num(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

/// The key a group's mix is kept under ('sky', 'sun', 'glow', 'others', 'lamp:<name>').
pub fn mix_key(g: &Value) -> String {
    match g.get("kind").and_then(|v| v.as_str()) {
        Some("lamp") => {
            let name = match g.get("name") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Null) | None => String::new(),
                Some(v) => format!("{v}"),
            };
            format!("lamp:{name}")
        }
        Some(k) => k.to_string(),
        None => "undefined".to_string(),
    }
}

/// A light group: kind and (lamps only) name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixGroup {
    pub kind: String,
    pub name: String,
}
impl MixGroup {
    pub fn key(&self) -> String {
        if self.kind == "lamp" { format!("lamp:{}", self.name) } else { self.kind.clone() }
    }
}

/// One group's mix: on/off, a '#rrggbb' tint and stops.
#[derive(Debug, Clone, PartialEq)]
pub struct MixEntry {
    pub on: bool,
    pub color: String,
    pub stops: f64,
}
/// A mix: ordered (key, entry) pairs (JS object order).
pub type MixMap = Vec<(String, MixEntry)>;
fn mix_get<'a>(m: &'a MixMap, k: &str) -> Option<&'a MixEntry> {
    m.iter().find(|(key, _)| key == k).map(|(_, e)| e)
}

fn valid_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

/// `cleanMix(o, groups?)`: untrusted settings cleaned; unknown keys (with `groups`) dropped, at most 64 entries.
pub fn clean_mix(o: Option<&Value>, groups: Option<&[MixGroup]>) -> MixMap {
    let mut out: MixMap = Vec::new();
    let Some(obj) = o.and_then(|v| v.as_object()) else { return out };
    let keys: Option<Vec<String>> = groups.map(|g| g.iter().map(|gr| gr.key()).collect());
    let mut n = 0usize;
    for (k, v) in obj {
        if k.chars().count() > 130 {
            continue;
        }
        if !(v.is_object() || v.is_array()) {
            continue;
        }
        if let Some(keys) = &keys {
            if !keys.contains(k) {
                continue;
            }
        }
        let color = match v.get("color").and_then(|c| c.as_str()) {
            Some(c) if valid_color(c) => c.to_lowercase(),
            _ => "#ffffff".to_string(),
        };
        let stops = match v.get("stops").and_then(|s| s.as_f64()) {
            Some(x) if x.is_finite() => jmin(6.0, jmax(-6.0, round(x * 10.0) / 10.0)),
            _ => 0.0,
        };
        let on = !matches!(v.get("on"), Some(Value::Bool(false)));
        let entry = MixEntry { on, color, stops };
        if let Some(slot) = out.iter_mut().find(|(key, _)| key == k) {
            slot.1 = entry;
        } else {
            out.push((k.clone(), entry));
        }
        n += 1;
        if n >= 64 {
            break;
        }
    }
    out
}

/// True when every group is on, white, 0 stops (the picture as rendered).
pub fn is_plain_mix(mix: Option<&MixMap>) -> bool {
    match mix {
        None => true,
        Some(m) => m.iter().all(|(_, e)| e.on && e.color == "#ffffff" && e.stops == 0.0),
    }
}

/// Linear AP1 gains (on × colour × 2^stops), three per group.
pub fn mix_gains(mix: Option<&MixMap>, groups: &[MixGroup]) -> Vec<f64> {
    let mut g = vec![0.0f64; groups.len() * 3];
    for (i, gr) in groups.iter().enumerate() {
        let m = mix.and_then(|mm| mix_get(mm, &gr.key()));
        if let Some(e) = m {
            if !e.on {
                continue;
            }
        }
        // the colour is a tint: its AP1 value scaled so white is 1
        let c = match m {
            Some(e) if !e.color.is_empty() => hex_to_ap1(&e.color),
            _ => [1.0, 1.0, 1.0],
        };
        let stops = match m {
            Some(e) if truthy_num(e.stops) => e.stops,
            _ => 0.0,
        };
        let k = 2.0_f64.jpow(stops);
        g[i * 3] = c[0] * k;
        g[i * 3 + 1] = c[1] * k;
        g[i * 3 + 2] = c[2] * k;
    }
    g
}

/// A stable colour from an id (for the objects / materials guides).
pub fn hash_color(id: f64) -> [i64; 3] {
    let id32 = js_to_i32(id) as u32;
    let mut x = id32.wrapping_mul(2654435761u32) ^ 0x9e3779b9u32;
    x = (x ^ (x >> 16)).wrapping_mul(0x45d9f3bu32);
    [64 + (x & 127) as i64, 64 + ((x >> 8) & 127) as i64, 64 + ((x >> 16) & 127) as i64]
}

/// The render ready to compose: the accumulation, the aux buffer (when present), its stride, the element count and
/// the groups; optionally the denoised picture or a denoised mix with its key (JSON of the mix).
#[derive(Debug, Clone, Default)]
pub struct Layers {
    pub w: usize,
    pub h: usize,
    pub accum: Vec<f32>,
    pub aux: Option<Vec<f32>>,
    pub stride: usize,
    pub n_elements: usize,
    pub groups: Vec<MixGroup>,
    pub denoised: Option<Vec<f32>>,
    pub denoised_mix: Option<(String, Vec<f32>)>,
}

fn mix_json_key(mix: Option<&MixMap>) -> String {
    match mix {
        None => "null".to_string(),
        Some(m) => {
            let parts: Vec<String> = m
                .iter()
                .map(|(k, e)| {
                    format!(
                        "\"{}\":{{\"on\":{},\"color\":\"{}\",\"stops\":{}}}",
                        k,
                        if e.on { "true" } else { "false" },
                        e.color,
                        num_str(e.stops)
                    )
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

/// The mixed picture, linear AP1 (what the denoiser takes for a mix).
pub fn mixed_linear(l: &Layers, mix: Option<&MixMap>) -> Vec<f32> {
    let (w, h) = (l.w, l.h);
    let mut lin = vec![0.0f32; w * h * 3];
    let gains = mix_gains(mix, &l.groups);
    let aux = l.aux.as_deref().unwrap_or(&[]);
    for i in 0..w * h {
        let a = l.accum[i * 4 + 3] as f64;
        let n = if a == 0.0 || a.is_nan() { 1.0 } else { a };
        for k in 0..l.groups.len() {
            let o = (i * l.stride + l.n_elements + k) * 4;
            lin[i * 3] = (lin[i * 3] as f64 + aux[o] as f64 * gains[k * 3] / n) as f32;
            lin[i * 3 + 1] = (lin[i * 3 + 1] as f64 + aux[o + 1] as f64 * gains[k * 3 + 1] / n) as f32;
            lin[i * 3 + 2] = (lin[i * 3 + 2] as f64 + aux[o + 2] as f64 * gains[k * 3 + 2] / n) as f32;
        }
    }
    lin
}

/// The display picture: `show` = 'beauty' (the mix) or an element name; light goes through pt-post, guides are 8-bit.
#[allow(clippy::too_many_arguments)]
pub fn compose(
    l: &Layers,
    mix: Option<&MixMap>,
    exposure: f64,
    wb: Option<[f64; 3]>,
    show: &str,
    post: Option<&P::PostSettings>,
    lut: Option<&Cube>,
    float: bool,
) -> P::PostOut {
    let (w, h) = (l.w, l.h);
    let aux = l.aux.as_deref();
    let el = |name: &str| -> i64 { ELEMENTS.iter().position(|e| *e == name).map_or(-1, |i| i as i64) };
    let light =
        show == "beauty" || show == "noisy" || aux.is_none() || !["albedo", "normal", "depth", "objects", "materials"].contains(&show);
    if light {
        // a linear AP1 picture (the mix, the beauty or one lighting element), then the post and the view transform
        let use_mix = (show == "beauty" || show == "noisy") && aux.is_some() && !l.groups.is_empty() && !is_plain_mix(mix);
        // RN.5: the denoised picture (or the denoised mix, when it was made for this mix) stands in for the beauty
        if show == "beauty" {
            let dn: Option<&Vec<f32>> = if use_mix {
                match &l.denoised_mix {
                    Some((key, lin)) if *key == mix_json_key(mix) => Some(lin),
                    _ => None,
                }
            } else {
                l.denoised.as_ref()
            };
            if let Some(dn) = dn {
                return P::post(dn, w, h, post, exposure, wb, lut, float);
            }
        }
        let mut lin = vec![0.0f32; w * h * 3];
        let gains = if use_mix { Some(mix_gains(mix, &l.groups)) } else { None };
        let slot: i64 = if show == "beauty" || show == "noisy" || aux.is_none() { -1 } else { el(show) };
        let a = aux.unwrap_or(&[]);
        for i in 0..w * h {
            let nn = l.accum[i * 4 + 3] as f64;
            let n = if nn == 0.0 || nn.is_nan() { 1.0 } else { nn };
            if let Some(gains) = &gains {
                let (mut r, mut g, mut b) = (0.0f64, 0.0f64, 0.0f64);
                for k in 0..l.groups.len() {
                    let o = (i * l.stride + l.n_elements + k) * 4;
                    r += a[o] as f64 * gains[k * 3];
                    g += a[o + 1] as f64 * gains[k * 3 + 1];
                    b += a[o + 2] as f64 * gains[k * 3 + 2];
                }
                lin[i * 3] = (r / n) as f32;
                lin[i * 3 + 1] = (g / n) as f32;
                lin[i * 3 + 2] = (b / n) as f32;
            } else if slot >= 0 {
                let o = (i * l.stride + slot as usize) * 4;
                lin[i * 3] = (a[o] as f64 / n) as f32;
                lin[i * 3 + 1] = (a[o + 1] as f64 / n) as f32;
                lin[i * 3 + 2] = (a[o + 2] as f64 / n) as f32;
            } else {
                lin[i * 3] = (l.accum[i * 4] as f64 / n) as f32;
                lin[i * 3 + 1] = (l.accum[i * 4 + 1] as f64 / n) as f32;
                lin[i * 3 + 2] = (l.accum[i * 4 + 2] as f64 / n) as f32;
            }
        }
        return P::post(&lin, w, h, post, exposure, wb, lut, float);
    }
    let aux = aux.unwrap_or(&[]);
    let mut out = vec![0u8; w * h * 4]; // guides are 8-bit pictures
    let mut depth_max = 0.0f64;
    let (a_slot, nd_slot, ids_slot) = (el("albedo"), el("normalDepth"), el("ids"));
    if show == "depth" {
        for i in 0..w * h {
            let b = (i * l.stride + nd_slot as usize) * 4;
            let n = aux[(i * l.stride + a_slot as usize) * 4 + 3] as f64;
            if n > 0.0 {
                depth_max = jmax(depth_max, aux[b + 3] as f64 / n);
            }
        }
    }
    for i in 0..w * h {
        let o = i * 4;
        let rgb: [u8; 3];
        if show == "albedo" {
            let b = (i * l.stride + a_slot as usize) * 4;
            let cnt = aux[b + 3];
            if cnt != 0.0 {
                let c = if cnt == 0.0 || cnt.is_nan() { 1.0 } else { cnt as f64 };
                // a colour, not light: AP1 → Rec.709 → sRGB, no view transform
                let col = mul3(AP1_TO_REC709, [aux[b] as f64 / c, aux[b + 1] as f64 / c, aux[b + 2] as f64 / c]);
                rgb = [
                    round(linear_to_srgb(jmin(1.0, jmax(0.0, col[0]))) * 255.0) as u8,
                    round(linear_to_srgb(jmin(1.0, jmax(0.0, col[1]))) * 255.0) as u8,
                    round(linear_to_srgb(jmin(1.0, jmax(0.0, col[2]))) * 255.0) as u8,
                ];
            } else {
                rgb = [0, 0, 0];
            }
        } else if show == "normal" {
            let b = (i * l.stride + nd_slot as usize) * 4;
            let cnt = aux[(i * l.stride + a_slot as usize) * 4 + 3];
            if cnt != 0.0 {
                let mut v = [0u8; 3];
                for k in 0..3 {
                    v[k] = round((0.5 + 0.5 * jmax(-1.0, jmin(1.0, aux[b + k] as f64 / cnt as f64))) * 255.0) as u8;
                }
                rgb = v;
            } else {
                rgb = [0, 0, 0];
            }
        } else if show == "depth" {
            let b = (i * l.stride + nd_slot as usize) * 4;
            let cnt = aux[(i * l.stride + a_slot as usize) * 4 + 3] as f64;
            let v = if cnt != 0.0 && depth_max > 0.0 { 1.0 - (aux[b + 3] as f64 / cnt) / depth_max } else { 0.0 };
            let s0 = round(linear_to_srgb(jmax(0.0, v)) * 255.0) as u8;
            rgb = [s0, s0, s0];
        } else {
            let b = (i * l.stride + ids_slot as usize) * 4;
            let id = aux[b + if show == "objects" { 0 } else { 1 }];
            if id != 0.0 {
                let c = hash_color(round(id as f64));
                rgb = [c[0] as u8, c[1] as u8, c[2] as u8];
            } else {
                rgb = [0, 0, 0];
            }
        }
        out[o] = rgb[0];
        out[o + 1] = rgb[1];
        out[o + 2] = rgb[2];
        out[o + 3] = 255;
    }
    P::PostOut::Bytes(out)
}
