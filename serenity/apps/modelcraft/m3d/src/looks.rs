//! `render/looks.js` (0.5 RC.11, 0.7 RN.3/RN.4/RN.7, 0.10 BK.12, 0.14 MW.521/362) — the render's settings, material
//! looks, skies and the small maths the renderer needs. Part one (the look and light tables and helpers): MAX_SIDE,
//! QUALITY, SIZES, SKIES, NIGHT, LOOKS, LOOK_KEYS, DISPERSION, DISP_KEYS, ABBE_MIN/ABBE_MAX, parseDispersion, MODES,
//! MINUTES, VOLUME_KINDS, VOLUME_RES, CAM_*, PROJECTIONS, IES_*, colorKey, LIGHT_SCALE, SHADOW_LAMPS, lampCandela,
//! lampAt, lookFor, farPlane, basis, sizeFor, halton, hemisphere, sunDisc. cleanSettings and the scene presets are the
//! remaining half.

use crate::js;
use crate::jsmath::JsMath;
use serde_json::{Map, Value, json};

pub const MAX_SIDE: f64 = 4096.0;

/// Passes per render: each pass jitters the camera, the sun and one sky light, and the image is their average.
pub fn quality(key: &str) -> Option<u32> {
    match key {
        "draft" => Some(16),
        "good" => Some(64),
        "best" => Some(256),
        _ => None,
    }
}
pub const QUALITY_KEYS: [&str; 3] = ["draft", "good", "best"];

/// Image sizes: the view's own size (×1, ×2) or a fixed size (the view is framed to its aspect).
/// Returns (width, height, scale): a scale > 0 means the view's own size times the scale; else the fixed size.
pub fn size_def(key: &str) -> Option<(u32, u32, u32)> {
    match key {
        "view" => Some((0, 0, 1)),
        "view2" => Some((0, 0, 2)),
        "hd" => Some((1920, 1080, 0)),
        "uhd" => Some((3840, 2160, 0)),
        "square" => Some((2048, 2048, 0)),
        _ => None,
    }
}
pub const SIZE_KEYS: [&str; 5] = ["view", "view2", "hd", "uhd", "square"];

/// A sky: the gradient dome (image light and background) and the two lights every pass samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub zenith: &'static str,
    pub horizon: &'static str,
    pub ground: &'static str,
    pub sun: f64,
    pub sky: f64,
    pub env: f64,
    pub tint: &'static str,
    pub sky_tint: &'static str,
    pub plain: bool,
    pub physical: bool,
    pub hdri: bool,
}

pub const SKY_KEYS: [&str; 6] = ["clear", "overcast", "dusk", "white", "physical", "hdri"];

/// `SKIES[key]`, or None for an unknown key.
pub fn sky(key: &str) -> Option<&'static Sky> {
    static SKIES: [Sky; 6] = [
        Sky {
            zenith: "#2f6cb3",
            horizon: "#c4d6e8",
            ground: "#8f8a80",
            sun: 3.2,
            sky: 1.6,
            env: 0.45,
            tint: "#fff4e5",
            sky_tint: "#dfeaff",
            plain: false,
            physical: false,
            hdri: false,
        },
        Sky {
            zenith: "#b9c0c8",
            horizon: "#dfe2e5",
            ground: "#8a8781",
            sun: 0.35,
            sky: 3.0,
            env: 0.8,
            tint: "#f4f2ee",
            sky_tint: "#eef0f3",
            plain: false,
            physical: false,
            hdri: false,
        },
        Sky {
            zenith: "#3d4f78",
            horizon: "#e9b48a",
            ground: "#5d5650",
            sun: 2.2,
            sky: 0.9,
            env: 0.35,
            tint: "#ffb877",
            sky_tint: "#b9c4e6",
            plain: false,
            physical: false,
            hdri: false,
        },
        Sky {
            zenith: "#ffffff",
            horizon: "#ffffff",
            ground: "#f2f2f2",
            sun: 2.6,
            sky: 2.0,
            env: 0.7,
            tint: "#fffaf2",
            sky_tint: "#f4f7ff",
            plain: true,
            physical: false,
            hdri: false,
        },
        Sky {
            zenith: "#2f6cb3",
            horizon: "#c4d6e8",
            ground: "#8f8a80",
            sun: 3.2,
            sky: 1.6,
            env: 0.45,
            tint: "#fff4e5",
            sky_tint: "#dfeaff",
            plain: false,
            physical: true,
            hdri: false,
        },
        Sky {
            zenith: "#2f6cb3",
            horizon: "#c4d6e8",
            ground: "#8f8a80",
            sun: 3.2,
            sky: 1.6,
            env: 0.45,
            tint: "#fff4e5",
            sky_tint: "#dfeaff",
            plain: false,
            physical: false,
            hdri: true,
        },
    ];
    SKY_KEYS.iter().position(|k| *k == key).map(|i| &SKIES[i])
}

/// The sky when the sun is down (any sky but the white studio): a dark blue night, lit faintly; lamps do the rest.
pub const NIGHT: Sky = Sky {
    zenith: "#070b16",
    horizon: "#18202f",
    ground: "#0c0d0f",
    sun: 0.0,
    sky: 0.05,
    env: 0.06,
    tint: "#ffffff",
    sky_tint: "#8fa3c8",
    plain: false,
    physical: false,
    hdri: false,
};

/// A material look: rough 0 = mirror-smooth … 1 = chalk; metal 0 | 1; glass = how much light passes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub rough: f64,
    pub metal: f64,
    pub glass: f64,
}

pub const LOOK_KEYS: [&str; 7] = ["matte", "satin", "glossy", "metal", "chrome", "glass", "frosted"];

/// `LOOKS[key]`, or None for an unknown key.
pub fn look(key: &str) -> Option<Look> {
    Some(match key {
        "matte" => Look { rough: 0.78, metal: 0.0, glass: 0.0 },
        "satin" => Look { rough: 0.5, metal: 0.0, glass: 0.0 },
        "glossy" => Look { rough: 0.18, metal: 0.0, glass: 0.0 },
        "metal" => Look { rough: 0.32, metal: 1.0, glass: 0.0 },
        "chrome" => Look { rough: 0.04, metal: 1.0, glass: 0.0 },
        "glass" => Look { rough: 0.04, metal: 0.0, glass: 0.82 },
        "frosted" => Look { rough: 0.45, metal: 0.0, glass: 0.55 },
        _ => return None,
    })
}

/// Dispersion on a look that lets light through (MW.521): the Abbe number and index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dispersion {
    pub abbe: f64,
    pub ior: f64,
}

pub const DISP_KEYS: [&str; 5] = ["none", "glass", "crystal", "diamond", "own"];
pub const ABBE_MIN: f64 = 10.0;
pub const ABBE_MAX: f64 = 100.0;

/// `DISPERSION[key]`.
pub fn dispersion(key: &str) -> Option<Dispersion> {
    Some(match key {
        "glass" => Dispersion { abbe: 59.0, ior: 1.52 },
        "crystal" => Dispersion { abbe: 36.0, ior: 1.55 },
        "diamond" => Dispersion { abbe: 55.0, ior: 2.417 },
        _ => return None,
    })
}

/// The parsed dispersion value.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedDispersion {
    pub kind: String,
    pub abbe: f64,
    pub ior: Option<f64>,
}

/// `parseDispersion(v)`: 'glass' | 'crystal' | 'diamond' | 'own:NN' → {kind, abbe, ior | None} | None.
pub fn parse_dispersion(v: Option<&str>) -> Option<ParsedDispersion> {
    let v = v?;
    if let Some(d) = dispersion(v) {
        return Some(ParsedDispersion { kind: v.to_string(), abbe: d.abbe, ior: Some(d.ior) });
    }
    let rest = v.strip_prefix("own:")?;
    // /^own:(\d{1,3}(?:\.\d+)?)$/
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    if int_part.is_empty() || int_part.len() > 3 || !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if let Some(f) = frac_part {
        if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    let a: f64 = rest.parse().ok()?;
    if a >= ABBE_MIN && a <= ABBE_MAX { Some(ParsedDispersion { kind: "own".to_string(), abbe: a, ior: None }) } else { None }
}

/// Fast = the raster render; High quality = path traced.
pub const MODES: [&str; 2] = ["fast", "hq"];
pub const MINUTES: [u32; 5] = [0, 1, 5, 15, 60];
pub const VOLUME_KINDS: [&str; 3] = ["cloud", "plume", "file"];
pub const VOLUME_RES: [u32; 5] = [24, 32, 48, 64, 96];
pub const CAM_FSTOPS: [f64; 9] = [1.4, 2.0, 2.8, 4.0, 5.6, 8.0, 11.0, 16.0, 22.0];
pub const CAM_SHUTTERS: [f64; 18] = [
    1.0 / 4000.0,
    1.0 / 2000.0,
    1.0 / 1000.0,
    1.0 / 500.0,
    1.0 / 250.0,
    1.0 / 125.0,
    1.0 / 60.0,
    1.0 / 30.0,
    1.0 / 15.0,
    1.0 / 8.0,
    1.0 / 4.0,
    1.0 / 2.0,
    1.0,
    2.0,
    4.0,
    8.0,
    15.0,
    30.0,
];
pub const CAM_ISOS: [f64; 8] = [50.0, 100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0];
pub const CAM_BLADES: [u32; 6] = [0, 5, 6, 7, 8, 9];
pub const PROJECTIONS: [&str; 4] = ["normal", "equirect", "stereo", "cube"];
pub const IES_MAX_TEXT: usize = 262144;
pub const IES_MAX_LAMPS: usize = 32;

/// `colorKey(c)`: a colour as the looks table keys it ('#rrggbb'), else None.
pub fn color_key(c: Option<&str>) -> Option<String> {
    let c = c?;
    let mut s = js::trim(c).to_ascii_lowercase();
    if s.len() == 4 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        let b = s.as_bytes().to_vec();
        s = format!("#{}{}{}{}{}{}", b[1] as char, b[1] as char, b[2] as char, b[2] as char, b[3] as char, b[3] as char);
    }
    if s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()) { Some(s) } else { None }
}

/// Lamps: lumens → three.js candela (point, spot: Φ/4π; an area light, a Lambertian panel: Φ/π), times LIGHT_SCALE.
pub const LIGHT_SCALE: f64 = 0.02;
/// The SHADOW_LAMPS brightest lamps cast shadows; the rest light without.
pub const SHADOW_LAMPS: usize = 4;

/// `lampCandela(L)`.
pub fn lamp_candela(kind: &str, lumens: f64) -> f64 {
    (if kind == "area" { lumens / core::f64::consts::PI } else { lumens / (4.0 * core::f64::consts::PI) }) * LIGHT_SCALE
}

/// `halton(i, b)`: the low-discrepancy sequence every pass jitters by.
pub fn halton(i: i64, b: f64) -> f64 {
    let mut iv = i as f64;
    let mut f = 1.0;
    let mut r = 0.0;
    while iv > 0.0 {
        f /= b;
        r += f * (iv % b);
        iv = (iv / b).floor();
    }
    r
}

/// `lampAt(L, i)`: a point inside its bulb (point, spot) or on its panel (area), so shadows come out soft.
pub fn lamp_at(kind: &str, p: [f64; 3], size: Option<&[f64]>, dir: [f64; 3], i: i64) -> [f64; 3] {
    let a = halton(i + 1, 17.0);
    let b = halton(i + 1, 19.0);
    if kind == "area" {
        let (_, e1, e2) = crate::pt_pack::basis(dir);
        let w = size.map(|s| s[0]).unwrap_or(0.0);
        let h = size.map(|s| s.get(1).copied().unwrap_or(0.0)).unwrap_or(0.0);
        return [0, 1, 2].map(|k| p[k] + e1[k] * (a - 0.5) * w + e2[k] * (b - 0.5) * h);
    }
    let r = size.map(|s| s[0]).unwrap_or(0.06) / 2.0;
    let z = 2.0 * a - 1.0;
    let ph = 2.0 * core::f64::consts::PI * b;
    let s = js::max(0.0, 1.0 - z * z).sqrt();
    let c = halton(i + 1, 23.0).jpow(1.0 / 3.0);
    [p[0] + r * c * s * ph.jcos(), p[1] + r * c * s * ph.jsin(), p[2] + r * c * z]
}

/// `lookFor(key, settings, fallbackColor, ownLook)`: the material for a colour — its chosen look, else its own, else matte.
#[derive(Clone, Debug, PartialEq)]
pub struct LookOut {
    pub color: String,
    pub rough: f64,
    pub metal: f64,
    pub glass: f64,
    pub look: String,
    pub dispersion: Option<f64>,
    pub ior: Option<f64>,
}

/// The material for a colour: its chosen look (`settings.looks[key]`), else its own (`ownLook`), else matte.
pub fn look_for(key: &str, settings: Option<&Value>, fallback_color: &str, own_look: Option<&str>) -> LookOut {
    let chosen = settings.and_then(|s| s.get("looks")).and_then(|l| l.get(key)).and_then(|v| v.as_str()).filter(|s| !s.is_empty());
    let look_name = match chosen {
        Some(k) => k.to_string(),
        None => match own_look {
            Some(k) if look(k).is_some() => k.to_string(),
            _ => "matte".to_string(),
        },
    };
    let l = look(&look_name).unwrap_or(Look { rough: 0.78, metal: 0.0, glass: 0.0 });
    let color = color_key(Some(key)).or_else(|| color_key(Some(fallback_color))).unwrap_or_else(|| "#e6e3dc".to_string());
    let mut out = LookOut { color, rough: l.rough, metal: l.metal, glass: l.glass, look: look_name, dispersion: None, ior: None };
    // only a look that lets light through can disperse the light, and only when the settings say so
    let d = if l.glass > 0.0 {
        settings
            .and_then(|s| s.get("disp"))
            .filter(|v| !v.is_null())
            .and_then(|v| v.get(key))
            .and_then(|v| v.as_str())
            .and_then(|v| parse_dispersion(Some(v)))
    } else {
        None
    };
    if let Some(d) = d {
        out.dispersion = Some(d.abbe);
        if let Some(ior) = d.ior {
            out.ior = Some(ior);
        }
    }
    out
}

/// `farPlane(proj, far)` of looks.js (the implementation lives in pt_pack, which ported it first).
pub fn far_plane(proj: &[f64; 16], far: f64) -> [f64; 16] {
    crate::pt_pack::far_plane(proj, far)
}

/// `basis(up)` → (up, e1, e2).
pub fn basis(up: [f64; 3]) -> ([f64; 3], [f64; 3], [f64; 3]) {
    crate::pt_pack::basis(up)
}

/// `sizeFor(settings, viewW, viewH)`: ≤ MAX_SIDE on each side, the view aspect kept for view sizes.
pub fn size_for(settings: Option<&Value>, view_w: f64, view_h: f64) -> (u32, u32) {
    let s = settings;
    let key = s.and_then(|s| s.get("size")).and_then(|v| v.as_str()).unwrap_or("view2");
    let (fw, fh, scale) = size_def(key).unwrap_or((0, 0, 2));
    let (w, mut h) = if scale > 0 {
        (js::round(js::max(1.0, view_w) * scale as f64), js::round(js::max(1.0, view_h) * scale as f64))
    } else {
        (fw as f64, fh as f64)
    };
    // RN.4: a panorama is 2:1, a stereo panorama 1:1 (two 2:1 eyes), a cube map 3:2 — on the size's width (high quality only)
    let pr = if s.and_then(|s| s.get("mode")).and_then(|v| v.as_str()) == Some("hq") {
        s.and_then(|s| s.get("projection")).and_then(|v| v.as_str()).unwrap_or("normal")
    } else {
        "normal"
    };
    if pr == "equirect" {
        h = js::round(w / 2.0);
    } else if pr == "stereo" {
        h = w;
    } else if pr == "cube" {
        h = js::round((w * 2.0) / 3.0);
    }
    let k = js::min(js::min(1.0, MAX_SIDE / w), MAX_SIDE / h);
    ((js::round(w * k)).max(1.0) as u32, (js::round(h * k)).max(1.0) as u32)
}

fn vnorm(v: [f64; 3]) -> [f64; 3] {
    let l = js::hypot3(v[0], v[1], v[2]);
    let l = if l != 0.0 { l } else { 1.0 };
    [v[0] / l, v[1] / l, v[2] / l]
}

/// Pass i's sky light: cosine-weighted over the hemisphere around `up`, at least ~10° above the horizon.
pub fn hemisphere(i: i64, up: [f64; 3]) -> [f64; 3] {
    let (u, e1, e2) = basis(up);
    let r = js::min(0.97, halton(i + 1, 11.0)).sqrt();
    let a = 2.0 * core::f64::consts::PI * halton(i + 1, 13.0);
    let z = (1.0 - r * r).sqrt();
    let x = r * a.jcos();
    let y = r * a.jsin();
    vnorm([e1[0] * x + e2[0] * y + u[0] * z, e1[1] * x + e2[1] * y + u[1] * z, e1[2] * x + e2[2] * y + u[2] * z])
}

/// Pass i's sun: a point in a disc of `degrees` around the sun's direction (default 1.5).
pub fn sun_disc(dir: [f64; 3], i: i64, degrees: f64) -> [f64; 3] {
    let (d, e1, e2) = basis(dir);
    let r = halton(i + 1, 5.0).sqrt() * (degrees * core::f64::consts::PI / 180.0).jtan();
    let a = 2.0 * core::f64::consts::PI * halton(i + 1, 7.0);
    let x = r * a.jcos();
    let y = r * a.jsin();
    vnorm([d[0] + e1[0] * x + e2[0] * y, d[1] + e1[1] * x + e2[1] * y, d[2] + e1[2] * x + e2[2] * y])
}

// ---- settings cleaning and the scene presets (0.7 RN.3..RN.8, 0.10 BK.12, 0.14 MW.362) ----

fn numv(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> f64 {
    match v {
        Some(Value::Number(n)) => match n.as_f64() {
            Some(x) if x.is_finite() => js::min(hi, js::max(lo, x)),
            _ => d,
        },
        _ => d,
    }
}
fn strip_ctrl(s: &str) -> String {
    s.chars().filter(|c| !((*c as u32) < 0x20)).collect()
}
fn take16(s: &str, max: usize) -> String {
    js::slice16(s, max)
}
fn nearest(v: Option<&Value>, list: &[f64], d: f64) -> f64 {
    match v {
        Some(Value::Number(n)) => match n.as_f64() {
            Some(x) if x.is_finite() && x > 0.0 => {
                let mut b = list[0];
                for &cand in list {
                    if (cand / x).ln().abs() < (b / x).ln().abs() {
                        b = cand;
                    }
                }
                b
            }
            _ => d,
        },
        _ => d,
    }
}
fn opt_obj<'a>(v: Option<&'a Value>) -> Option<&'a Map<String, Value>> {
    v.and_then(|x| if x.is_object() { x.as_object() } else { None })
}
fn pick_str<'a>(v: Option<&Value>, table: &'a [&'a str], d: &'a str) -> String {
    match v.and_then(|x| x.as_str()) {
        Some(s) if table.contains(&s) => s.to_string(),
        _ => d.to_string(),
    }
}

fn clean_fog(v: Option<&Value>) -> Value {
    let o = opt_obj(v);
    let g = |k: &str| o.and_then(|m| m.get(k));
    let mut m = Map::new();
    m.insert("on".into(), json!(g("on") == Some(&Value::Bool(true))));
    m.insert("visibility".into(), json!(js::round(numv(g("visibility"), 5.0, 20000.0, 300.0))));
    m.insert("top".into(), json!(js::round(numv(g("top"), 1.0, 5000.0, 40.0) * 10.0) / 10.0));
    m.insert("g".into(), json!(js::round(numv(g("g"), -0.9, 0.9, 0.5) * 20.0) / 20.0));
    m.insert("color".into(), json!(color_key(g("color").and_then(|x| x.as_str())).unwrap_or_else(|| "#ffffff".to_string())));
    Value::Object(m)
}
fn clean_volume(v: Option<&Value>) -> Value {
    let o = opt_obj(v);
    let g = |k: &str| o.and_then(|m| m.get(k));
    let kind = pick_str(g("kind"), &VOLUME_KINDS, "cloud");
    let name = match g("name") {
        Some(Value::String(s)) => take16(&strip_ctrl(s), 120),
        _ => String::new(),
    };
    let res = match g("res").and_then(|x| x.as_f64()) {
        Some(x) if VOLUME_RES.iter().any(|r| *r as f64 == x) => VOLUME_RES.iter().find(|r| **r as f64 == x).copied().unwrap_or(48),
        _ => 48,
    };
    let mut m = Map::new();
    m.insert("on".into(), json!(g("on") == Some(&Value::Bool(true))));
    m.insert("kind".into(), json!(kind));
    m.insert("name".into(), json!(name));
    m.insert("dx".into(), json!(js::round(numv(g("dx"), -5000.0, 5000.0, 0.0) * 100.0) / 100.0));
    m.insert("dy".into(), json!(js::round(numv(g("dy"), -5000.0, 5000.0, 0.0) * 100.0) / 100.0));
    m.insert("dz".into(), json!(js::round(numv(g("dz"), -5000.0, 5000.0, 0.0) * 100.0) / 100.0));
    m.insert("size".into(), json!(js::round(numv(g("size"), 0.0, 10000.0, 0.0) * 100.0) / 100.0));
    m.insert("yaw".into(), json!(js::round(numv(g("yaw"), -180.0, 180.0, 0.0))));
    m.insert("density".into(), json!(js::round(numv(g("density"), 0.001, 50.0, 0.5) * 1000.0) / 1000.0));
    m.insert("g".into(), json!(js::round(numv(g("g"), -0.9, 0.9, 0.3) * 20.0) / 20.0));
    m.insert("color".into(), json!(color_key(g("color").and_then(|x| x.as_str())).unwrap_or_else(|| "#ffffff".to_string())));
    m.insert("res".into(), json!(res));
    m.insert("seed".into(), json!(js::round(numv(g("seed"), 1.0, 9999.0, 1.0))));
    Value::Object(m)
}
fn clean_adaptive(v: Option<&Value>) -> Value {
    let o = opt_obj(v);
    let g = |k: &str| o.and_then(|m| m.get(k));
    let mut m = Map::new();
    m.insert("on".into(), json!(g("on") == Some(&Value::Bool(true))));
    m.insert("noise".into(), json!(js::round(numv(g("noise"), 0.002, 0.2, 0.02) * 1000.0) / 1000.0));
    m.insert("min".into(), json!(js::round(numv(g("min"), 8.0, 256.0, 16.0) / 4.0) * 4.0));
    Value::Object(m)
}
fn clean_engine_opts_map(v: Option<&Value>) -> Value {
    let mut out = Map::new();
    let Some(o) = opt_obj(v) else { return Value::Object(out) };
    for (id, e) in o.iter().take(8) {
        let cid = crate::engines::clean_engine_id(Some(&Value::String(id.clone())));
        let Some(em) = opt_obj(Some(e)) else { continue };
        if cid.is_empty() {
            continue;
        }
        let mut om = Map::new();
        for (k, x) in em.iter().take(24) {
            let b = k.as_bytes();
            let key_ok = !b.is_empty()
                && b.len() <= 32
                && b[0].is_ascii_alphabetic()
                && b[1..].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_');
            if !key_ok {
                continue;
            }
            let val = match x {
                Value::Bool(bb) => Some(Value::Bool(*bb)),
                Value::Number(n) => n.as_f64().filter(|f| f.is_finite()).map(|f| json!(f)),
                Value::String(s) => Some(Value::String(take16(&strip_ctrl(s), 200))),
                _ => None,
            };
            if let Some(val) = val {
                om.insert(k.clone(), val);
            }
        }
        out.insert(cid, Value::Object(om));
    }
    Value::Object(out)
}
fn post_value(p: &crate::pt_post::PostSettings) -> Value {
    let mut m = Map::new();
    m.insert("view".into(), json!(p.view));
    m.insert("contrast".into(), json!(p.contrast));
    m.insert("highlights".into(), json!(p.highlights));
    m.insert("bloom".into(), json!(p.bloom));
    m.insert("bloomSize".into(), json!(p.bloom_size));
    m.insert("glare".into(), json!(p.glare));
    m.insert("streaks".into(), json!(p.streaks));
    m.insert("vignette".into(), json!(p.vignette));
    m.insert("lutName".into(), json!(p.lut_name));
    m.insert("lutStrength".into(), json!(p.lut_strength));
    Value::Object(m)
}
fn mix_value(mm: &crate::pt_mix::MixMap) -> Value {
    let mut out = Map::new();
    for (k, e) in mm {
        let mut o = Map::new();
        o.insert("on".into(), json!(e.on));
        o.insert("color".into(), json!(e.color));
        o.insert("stops".into(), json!(e.stops));
        out.insert(k.clone(), Value::Object(o));
    }
    Value::Object(out)
}

/// `cleanSettings(obj)`: settings from anything (a file, localStorage) — a fresh object with only known keys and sane
/// values.
pub fn clean_settings(obj: Option<&Value>) -> Value {
    let o = opt_obj(obj);
    let g = |k: &str| o.and_then(|m| m.get(k));
    let mut s = Map::new();
    s.insert("mode".into(), json!(pick_str(g("mode"), &MODES, "fast")));
    let minutes = match g("minutes").and_then(|x| x.as_f64()) {
        Some(x) if MINUTES.iter().any(|m| *m as f64 == x) => MINUTES.iter().find(|m| **m as f64 == x).copied().unwrap_or(5),
        _ => 5,
    };
    s.insert("minutes".into(), json!(minutes));
    s.insert("engine".into(), json!(crate::engines::clean_engine_id(g("engine"))));
    s.insert("engineOpts".into(), clean_engine_opts_map(g("engineOpts")));
    s.insert("size".into(), json!(pick_str(g("size"), &SIZE_KEYS, "view2")));
    s.insert("quality".into(), json!(pick_str(g("quality"), &QUALITY_KEYS, "good")));
    s.insert("sky".into(), json!(pick_str(g("sky"), &SKY_KEYS, "clear")));
    s.insert("exposure".into(), json!(js::round(numv(g("exposure"), -3.0, 3.0, 0.0) * 10.0) / 10.0));
    s.insert("edges".into(), json!(g("edges") == Some(&Value::Bool(true))));
    s.insert("ground".into(), json!(!matches!(g("ground"), Some(Value::Bool(false)))));
    s.insert("sun".into(), Value::Null);
    s.insert("looks".into(), Value::Object(Map::new()));
    s.insert("disp".into(), Value::Object(Map::new()));
    s.insert("turbidity".into(), json!(js::round(numv(g("turbidity"), 2.0, 10.0, 3.0) * 2.0) / 2.0));
    s.insert("envRotation".into(), json!(js::round(numv(g("envRotation"), -180.0, 180.0, 0.0))));
    s.insert("envExposure".into(), json!(js::round(numv(g("envExposure"), -5.0, 5.0, 0.0) * 2.0) / 2.0));
    let hdri_name = match g("hdriName") {
        Some(Value::String(x)) => take16(&strip_ctrl(x), 120),
        _ => String::new(),
    };
    s.insert("hdriName".into(), json!(hdri_name));
    s.insert("ies".into(), Value::Object(Map::new()));
    s.insert("exposureMode".into(), json!(if g("exposureMode").and_then(|x| x.as_str()) == Some("camera") { "camera" } else { "slider" }));
    s.insert("fstop".into(), json!(nearest(g("fstop"), &CAM_FSTOPS, 8.0)));
    s.insert("shutter".into(), json!(nearest(g("shutter"), &CAM_SHUTTERS, 1.0 / 125.0)));
    s.insert("iso".into(), json!(nearest(g("iso"), &CAM_ISOS, 100.0)));
    s.insert("dof".into(), json!(g("dof") == Some(&Value::Bool(true))));
    s.insert("focus".into(), json!(js::round(numv(g("focus"), 0.0, 10000.0, 0.0) * 100.0) / 100.0));
    let blades = match g("blades").and_then(|x| x.as_f64()) {
        Some(x) if CAM_BLADES.iter().any(|b| *b as f64 == x) => x,
        _ => 0.0,
    };
    s.insert("blades".into(), json!(blades));
    s.insert("bladeRot".into(), json!(js::round(numv(g("bladeRot"), 0.0, 360.0, 0.0))));
    s.insert("twoPoint".into(), json!(g("twoPoint") == Some(&Value::Bool(true))));
    s.insert("whiteBalance".into(), json!(js::round(numv(g("whiteBalance"), 2000.0, 12000.0, 6500.0) / 100.0) * 100.0));
    s.insert("projection".into(), json!(pick_str(g("projection"), &PROJECTIONS, "normal")));
    s.insert("elements".into(), json!(g("elements") == Some(&Value::Bool(true))));
    s.insert("denoise".into(), json!(!matches!(g("denoise"), Some(Value::Bool(false)))));
    s.insert("lightMix".into(), json!(g("lightMix") == Some(&Value::Bool(true))));
    s.insert("mix".into(), mix_value(&crate::pt_mix::clean_mix(g("mix"), None)));
    s.insert("mixPresets".into(), Value::Object(Map::new()));
    s.insert("post".into(), post_value(&crate::pt_post::clean_post(g("post"))));
    s.insert("fog".into(), clean_fog(g("fog")));
    s.insert("volume".into(), clean_volume(g("volume")));
    s.insert("adaptive".into(), clean_adaptive(g("adaptive")));
    s.insert("caustics".into(), json!(g("caustics") == Some(&Value::Bool(true))));

    if let Some(k) = crate::keep_copy::clean_keep(g("keepCopy")) {
        s.insert("keepCopy".into(), k);
    }
    // named light mixes: at most MAX_PRESETS, names trimmed to 60 chars
    if let Some(mp) = opt_obj(g("mixPresets")) {
        let mut presets = Map::new();
        for (name, m) in mp.iter().take(crate::pt_mix::MAX_PRESETS as usize) {
            let nm = take16(js::trim(&strip_ctrl(name)), 60);
            if !nm.is_empty() {
                presets.insert(nm, mix_value(&crate::pt_mix::clean_mix(Some(m), None)));
            }
        }
        s.insert("mixPresets".into(), Value::Object(presets));
    }
    // IES profiles: at most IES_MAX_LAMPS, text at most IES_MAX_TEXT
    if let Some(ies) = opt_obj(g("ies")) {
        let mut out = Map::new();
        let mut n = 0usize;
        for (name, v) in ies.iter() {
            if name.is_empty() || name.chars().count() > 120 {
                continue;
            }
            let Some(vm) = opt_obj(Some(v)) else { continue };
            let Some(text) = vm.get("text").and_then(|t| t.as_str()) else { continue };
            if text.chars().count() > IES_MAX_TEXT {
                continue;
            }
            let file = match vm.get("file").and_then(|t| t.as_str()) {
                Some(f) => take16(f, 120),
                None => String::new(),
            };
            let mut e = Map::new();
            e.insert("file".into(), json!(file));
            e.insert("text".into(), json!(text));
            out.insert(name.clone(), Value::Object(e));
            n += 1;
            if n >= IES_MAX_LAMPS {
                break;
            }
        }
        s.insert("ies".into(), Value::Object(out));
    }
    // this render's sun: {month, day, hour} when all three are numbers
    if let Some(sun) = opt_obj(g("sun")) {
        let m = js::round(numv(sun.get("month"), 1.0, 12.0, f64::NAN));
        let d = js::round(numv(sun.get("day"), 1.0, 31.0, f64::NAN));
        let h = numv(sun.get("hour"), 0.0, 24.0, f64::NAN);
        if m.is_finite() && d.is_finite() && h.is_finite() {
            let days = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
            let day = js::min(d, days[(m as usize).clamp(1, 12) - 1] as f64);
            let mut sm = Map::new();
            sm.insert("month".into(), json!(m));
            sm.insert("day".into(), json!(day));
            sm.insert("hour".into(), json!(js::round(h * 4.0) / 4.0));
            s.insert("sun".into(), Value::Object(sm));
        }
    }
    // looks: at most 512, keys colour keys or 'default', values a look name
    if let Some(ls) = opt_obj(g("looks")) {
        let mut out = Map::new();
        let mut n = 0usize;
        for (k, v) in ls.iter() {
            let key = if k == "default" { Some(k.clone()) } else { color_key(Some(k)) };
            let Some(key) = key else { continue };
            let Some(vs) = v.as_str() else { continue };
            if !LOOK_KEYS.contains(&vs) {
                continue;
            }
            out.insert(key, json!(vs));
            n += 1;
            if n >= 512 {
                break;
            }
        }
        s.insert("looks".into(), Value::Object(out));
    }
    // dispersion: at most 512, keys colour keys or 'default', values a parsed dispersion
    if let Some(ds) = opt_obj(g("disp")) {
        let mut out = Map::new();
        let mut n = 0usize;
        for (k, v) in ds.iter() {
            let key = if k == "default" { Some(k.clone()) } else { color_key(Some(k)) };
            let Some(key) = key else { continue };
            let Some(d) = parse_dispersion(v.as_str()) else { continue };
            let val = if d.kind == "own" { format!("own:{}", js::num_str(js::round(d.abbe * 10.0) / 10.0)) } else { d.kind.clone() };
            out.insert(key, json!(val));
            n += 1;
            if n >= 512 {
                break;
            }
        }
        s.insert("disp".into(), Value::Object(out));
    }
    Value::Object(s)
}

/// The scene presets (0.10 BK.12): a good picture in one click; every value is a settings value.
pub const SCENE_KEYS: [&str; 4] = ["exterior", "interior", "section", "night"];

fn scene_preset(key: &str) -> Option<(&'static str, f64, bool, bool, &'static str, bool)> {
    // (sky, exposure, ground, edges, quality, night sun)
    Some(match key {
        "exterior" => ("clear", 0.0, true, false, "good", false),
        "interior" => ("overcast", 0.5, true, false, "good", false),
        "section" => ("white", 0.0, false, true, "good", false),
        "night" => ("clear", 1.0, true, false, "good", true),
        _ => return None,
    })
}

/// A date and time with the sun down wherever the polar day does not reach: midnight on the hemisphere's winter solstice.
pub fn night_sun(lat: f64) -> Value {
    json!({"month": if lat < 0.0 { 6 } else { 12 }, "day": 21, "hour": 0})
}

fn is_night_sun(s: Option<&Value>) -> bool {
    let Some(o) = opt_obj(s) else { return false };
    o.get("hour").and_then(|x| x.as_f64()) == Some(0.0)
        && o.get("day").and_then(|x| x.as_f64()) == Some(21.0)
        && matches!(o.get("month").and_then(|x| x.as_f64()), Some(m) if m == 12.0 || m == 6.0)
}

/// `applyScene(key, settings, {lat})`: the settings with a preset's values on top (cleaned); an unknown key changes nothing.
pub fn apply_scene(key: &str, settings: Option<&Value>, lat: f64) -> Value {
    let Some((sky, exposure, ground, edges, quality, night)) = scene_preset(key) else {
        return clean_settings(settings);
    };
    let mut merged = opt_obj(settings).cloned().unwrap_or_default();
    merged.insert("sky".into(), json!(sky));
    merged.insert("exposure".into(), json!(exposure));
    merged.insert("ground".into(), json!(ground));
    merged.insert("edges".into(), json!(edges));
    merged.insert("quality".into(), json!(quality));
    merged.insert("sun".into(), if night { night_sun(lat) } else { Value::Null });
    clean_settings(Some(&Value::Object(merged)))
}

/// `sceneOf(settings)`: which preset these settings are, '' when none (a person's own settings, or one changed).
pub fn scene_of(settings: Option<&Value>) -> &'static str {
    let s = clean_settings(settings);
    let g = |k: &str| s.get(k);
    for key in SCENE_KEYS {
        let Some((sky, exposure, ground, edges, quality, night)) = scene_preset(key) else { continue };
        if g("sky").and_then(|x| x.as_str()) != Some(sky) {
            continue;
        }
        if g("exposure").and_then(|x| x.as_f64()) != Some(exposure) {
            continue;
        }
        if g("ground").and_then(|x| x.as_bool()) != Some(ground) {
            continue;
        }
        if g("edges").and_then(|x| x.as_bool()) != Some(edges) {
            continue;
        }
        if g("quality").and_then(|x| x.as_str()) != Some(quality) {
            continue;
        }
        let sun_ok = if night { is_night_sun(g("sun")) } else { matches!(g("sun"), Some(Value::Null)) };
        if sun_ok {
            return key;
        }
    }
    ""
}

/// `viewHints(scene, aspect)`: whether a section cut is on and whether a perspective camera stands inside the box.
pub fn view_hints(
    clip: Option<&[crate::pt_pack::Plane]>,
    camera: Option<&crate::pt_pack::CamPair>,
    bounds: Option<&crate::pt_pack::SceneBounds>,
) -> (bool, bool) {
    let section = clip.map(|c| !c.is_empty()).unwrap_or(false);
    let inside = match (camera, bounds) {
        (Some(c), Some(b)) if c.proj[15] == 0.0 => {
            let e = [c.world[12], c.world[13], c.world[14]];
            (0..3).all(|i| e[i] >= b.min[i] && e[i] <= b.max[i])
        }
        _ => false,
    };
    (section, inside)
}

/// The preset for a view with no settings yet: a cut model → section, a camera inside → interior, else exterior.
pub fn default_scene(section: bool, inside: bool) -> &'static str {
    if section {
        "section"
    } else if inside {
        "interior"
    } else {
        "exterior"
    }
}
