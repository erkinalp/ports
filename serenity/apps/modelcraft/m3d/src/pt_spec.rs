//! render/pt-spec.js (0.7 RN.1; RENDER-SPEC) — the numbers RENDER-SPEC fixes, in one place for every path-tracing kernel.
//! No DOM, no imports. Ported from `modelcraft-v0.14.0/app/render/pt-spec.js`: SPEC_VERSION, MAGIC, HEADER_WORDS,
//! TRI/ATTR/NODE/MAT/LIGHT_FLOATS, MAT_VEC4, TEX_SIZE, SUN_HALF_ANGLE_DEG, MAX_LAMPS, RR_START, MIN_ALPHA; the tables
//! LIGHT, HW (the RN.3/RN.4/RN.6 header words), MAX_GROUPS, ELEMENTS, ELEMENT_COUNT, GUIDE_COUNT, GROUND_OBJ,
//! IES_THETA, IES_PHI, PORTAL_FLOATS, MAX_PORTALS, MAX_TRI_LIGHTS, MAT_FLAG, MAPPING, TEXPROJ_DIM0, HDR_FLAG, DIMS,
//! LIGHT_SCALE; the matrices REC709_TO_AP1, AP1_TO_REC709, ACES_IN, ACES_OUT with mul3; srgb_to_linear / linear_to_srgb;
//! hex_to_ap1, rgb_to_ap1; aces_filmic; display_pixel; pcg, hash4; R2_A, GOLD_A, alpha_for, u32_to_unit.

use crate::jsmath::JsMath;

pub const SPEC_VERSION: i64 = 8;
pub const MAGIC: u32 = 0x43435054;
pub const HEADER_WORDS: i64 = 128;
pub const TRI_FLOATS: i64 = 12;
pub const ATTR_FLOATS: i64 = 16;
pub const NODE_FLOATS: i64 = 16;
pub const MAT_FLOATS: i64 = 80;
pub const MAT_VEC4: i64 = MAT_FLOATS / 4;
pub const LIGHT_FLOATS: i64 = 16;
pub const TEX_SIZE: i64 = 512;
pub const SUN_HALF_ANGLE_DEG: f64 = 0.75;
pub const MAX_LAMPS: i64 = 100000;
pub const RR_START: i64 = 3;
pub const MIN_ALPHA: f64 = 0.0025;

pub const LIGHT: [(&str, i64); 8] = [("SUN", 0), ("POINT", 1), ("SPOT", 2), ("AREA", 3), ("ENV", 4), ("DISC", 5), ("TRI", 6), ("TRI2", 7)];
/// Header words of RN.3 (§ 6.1): where the parts of the `ldat` buffer start (in floats) and the light-pick shares.
pub const HW: [(&str, i64); 34] = [
    ("ENV_KIND", 64),
    ("MAP_W", 65),
    ("MAP_H", 66),
    ("MAP_OFF", 67),
    ("MARG_OFF", 68),
    ("COND_OFF", 69),
    ("ENV_ROT", 70),
    ("ENV_SCALE", 71),
    ("NBOUNDED", 72),
    ("LREC_OFF", 73),
    ("LMETA_OFF", 74),
    ("TREE_OFF", 75),
    ("TREE_N", 76),
    ("IES_OFF", 77),
    ("IES_N", 78),
    ("IES_DIM", 79),
    ("PORTAL_N", 80),
    ("PORTAL_OFF", 81),
    ("VOL_OFF", 82),
    ("P_ENV", 83),
    ("P_SUN", 84),
    ("P_TREE", 85),
    ("PROJ", 86),
    ("LENS_R", 87),
    ("FOCUS", 88),
    ("BLADES", 89),
    ("BLADE_ROT", 90),
    ("MOTION", 91),
    ("STEREO_IPD", 92),
    ("CAM1_W", 96),
    ("CAM1_PI", 112),
    ("GROUPS", 93),
    ("ELEMENTS", 94),
    ("GLOW_GROUP", 95),
];
pub const MAX_GROUPS: i64 = 8;
pub const ELEMENTS: [&str; 10] = [
    "albedo",
    "normalDepth",
    "diffuseDirect",
    "diffuseIndirect",
    "specularDirect",
    "specularIndirect",
    "transmissionDirect",
    "transmissionIndirect",
    "emission",
    "ids",
];
pub const ELEMENT_COUNT: i64 = ELEMENTS.len() as i64;
pub const GUIDE_COUNT: i64 = 2;
/// The ground's object id in a triangle record's e1.w.
pub const GROUND_OBJ: u32 = 0xfffffffe;
pub const IES_THETA: i64 = 64;
pub const IES_PHI: i64 = 32;
pub const PORTAL_FLOATS: i64 = 12;
pub const MAX_PORTALS: i64 = 16;
pub const MAX_TRI_LIGHTS: i64 = 65536;
pub const MAT_FLAG: [(&str, i64); 7] =
    [("THIN", 1), ("BASE_TEX", 2), ("ROUGH_TEX", 4), ("NORMAL_TEX", 8), ("METAL_TEX", 16), ("OPACITY_TEX", 32), ("EMIT_TEX", 64)];
/// MT.1 (§ 6.6): a material's mapping (record word 66) and the hashed dimension of bounce k's triplanar projection.
pub const MAPPING: [(&str, i64); 3] = [("UV", 0), ("BOX", 1), ("TRIPLANAR", 2)];
pub const TEXPROJ_DIM0: u32 = 0x300000;
pub const HDR_FLAG: [(&str, i64); 3] = [("TRANSMISSION", 1), ("TEXTURES", 2), ("NIGHT", 4)];
/// Sample dimensions (RENDER-SPEC § 4). Bounce k uses BOUNCE0 + 8·k + offset.
pub const DIMS: [(&str, i64); 18] = [
    ("PIXEL_X", 0),
    ("PIXEL_Y", 1),
    ("LENS_X", 2),
    ("LENS_Y", 3),
    ("TIME", 4),
    ("BOUNCE0", 5),
    ("PER_BOUNCE", 10),
    ("BSDF_U", 0),
    ("BSDF_V", 1),
    ("LOBE", 2),
    ("LIGHT_PICK", 3),
    ("LIGHT_U", 4),
    ("LIGHT_V", 5),
    ("RR", 6),
    ("OPACITY", 7),
    ("DISPERSION", 8),
    ("SPARE", 9),
    ("BN_LIMIT", 45),
];
pub const LIGHT_SCALE: f64 = 0.02;

pub const REC709_TO_AP1: [[f64; 3]; 3] =
    [[0.6130973, 0.3395229, 0.0473793], [0.0701942, 0.9163556, 0.0134526], [0.0206156, 0.1095698, 0.8698151]];
pub const AP1_TO_REC709: [[f64; 3]; 3] =
    [[1.7050510, -0.6217921, -0.0832590], [-0.1302564, 1.1408047, -0.0105483], [-0.0240034, -0.1289690, 1.1529724]];
pub const ACES_IN: [[f64; 3]; 3] = [[0.59719, 0.35458, 0.04823], [0.07600, 0.90834, 0.01566], [0.02840, 0.13383, 0.83777]];
pub const ACES_OUT: [[f64; 3]; 3] = [[1.60475, -0.53108, -0.07367], [-0.10208, 1.10813, -0.00605], [-0.00327, -0.07276, 1.07602]];

/// Row-major 3 × 3 times a vector.
pub fn mul3(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// sRGB → linear.
pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).jpow(2.4) }
}
/// Linear → sRGB.
pub fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.jpow(1.0 / 2.4) - 0.055 }
}

/// '#rrggbb' → linear AP1 (the kernels' working space). Bad input → a neutral grey.
pub fn hex_to_ap1(hex: &str) -> [f64; 3] {
    let t = hex.trim();
    let body = t.strip_prefix('#').unwrap_or(t);
    let n: u32 = if body.len() == 6 && body.bytes().all(|b| b.is_ascii_hexdigit()) {
        u32::from_str_radix(body, 16).unwrap_or(0xb4b4b4)
    } else {
        0xb4b4b4
    };
    let lin = [((n >> 16) & 255) as f64, ((n >> 8) & 255) as f64, (n & 255) as f64].map(|x| srgb_to_linear(x / 255.0));
    mul3(REC709_TO_AP1, lin)
}
/// Rec.709 linear → AP1.
pub fn rgb_to_ap1(lin709: [f64; 3]) -> [f64; 3] {
    mul3(REC709_TO_AP1, lin709)
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// three.js's ACES filmic fit with its exposure handling (× 2^stops / 0.6), so this engine matches the fast render.
pub fn aces_filmic(c: [f64; 3], exposure: f64) -> [f64; 3] {
    let k = 2.0_f64.jpow(exposure) / 0.6;
    let v = mul3(ACES_IN, [c[0] * k, c[1] * k, c[2] * k]);
    let f = v.map(|x| (x * (x + 0.0245786) - 0.000090537) / (x * (0.983729 * x + 0.4329510) + 0.238081));
    let o = mul3(ACES_OUT, f);
    [js_min(1.0, js_max(0.0, o[0])), js_min(1.0, js_max(0.0, o[1])), js_min(1.0, js_max(0.0, o[2]))]
}

/// A pixel's mean (AP1, linear) → display bytes: AP1 → Rec.709, exposure, ACES filmic, sRGB, ½-LSB rounding.
pub fn display_pixel(ap1: [f64; 3], exposure: f64, wb: Option<[f64; 3]>) -> [f64; 4] {
    let scaled = match wb {
        Some(w) => [ap1[0] * w[0], ap1[1] * w[1], ap1[2] * w[2]],
        None => ap1,
    };
    let lin = mul3(AP1_TO_REC709, scaled).map(|x| if x.is_finite() { js_max(0.0, x) } else { 0.0 });
    let t = aces_filmic(lin, exposure);
    let q = |v: f64| crate::js::round(linear_to_srgb(v) * 255.0);
    [q(t[0]), q(t[1]), q(t[2]), 255.0]
}

/// O'Neill's PCG output permutation on a 32-bit state.
pub fn pcg(v: u32) -> u32 {
    let state = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let word = ((state >> ((state >> 28).wrapping_add(4))) ^ state).wrapping_mul(277803737);
    (word >> 22) ^ word
}
/// `hash4(a, b, c, d)` = pcg(a ^ pcg(b ^ pcg(c ^ pcg(d)))).
pub fn hash4(a: u32, b: u32, c: u32, d: u32) -> u32 {
    pcg(a ^ pcg(b ^ pcg(c ^ pcg(d))))
}

/// R2 additive recurrence constants: round(2³² / φ₂), round(2³² / φ₂²).
pub const R2_A: [u32; 2] = [3242174889, 2447445414];
/// round(2³² / φ): the best 1-D additive recurrence.
pub const GOLD_A: u32 = 2654435769;

/// The recurrence constant of dimension d (RENDER-SPEC § 4).
pub fn alpha_for(d: i64) -> u32 {
    if d < 4 {
        return R2_A[(d & 1) as usize];
    }
    if d == 4 {
        return GOLD_A;
    }
    let r = (d - 5) % 10;
    if r == 0 || r == 4 {
        R2_A[0]
    } else if r == 1 || r == 5 {
        R2_A[1]
    } else {
        GOLD_A
    }
}
/// `u32ToUnit(u)`: [0, 1), exact in f32.
pub fn u32_to_unit(u: u32) -> f64 {
    (u >> 8) as f64 * (1.0 / 16777216.0)
}
