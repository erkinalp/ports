//! `render/looks.js` (0.5 RC.11, 0.7 RN.3/RN.4/RN.7, 0.10 BK.12, 0.14 MW.521/362) — the render's settings, material
//! looks, skies and the small maths the renderer needs. Part one (the look and light tables and helpers): MAX_SIDE,
//! QUALITY, SIZES, SKIES, NIGHT, LOOKS, LOOK_KEYS, DISPERSION, DISP_KEYS, ABBE_MIN/ABBE_MAX, parseDispersion, MODES,
//! MINUTES, VOLUME_KINDS, VOLUME_RES, CAM_*, PROJECTIONS, IES_*, colorKey, LIGHT_SCALE, SHADOW_LAMPS, lampCandela,
//! lampAt, lookFor, farPlane, basis, sizeFor, halton, hemisphere, sunDisc. cleanSettings and the scene presets are the
//! remaining half.

use crate::js;
use crate::jsmath::JsMath;
use serde_json::Value;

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
