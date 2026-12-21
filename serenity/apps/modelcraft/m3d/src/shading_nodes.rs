//! shading/nodes.js (0.7 MT.1; MT.2 procedural textures) — the node types of a material graph: each type says its sockets
//! and settings once. Ported here: the socket and setting tables (KINDS, CATEGORIES, PBR_INPUTS, NODE_TYPES with inputs,
//! outputs and params), node_type, default_values, default_params, clean_stops, image_at, MIX_MODES, MATH_OPS and
//! MATH_ARITY. The JS evaluators (shading/compile-js.js) and the WGSL generators (shading/compile-wgsl.js) are ported
//! separately.

use std::sync::OnceLock;

use serde_json::{Value, json};

pub const KINDS: [(&str, &str); 4] = [("f", "f32"), ("c", "vec3f"), ("v2", "vec2f"), ("v3", "vec3f")];
pub const CATEGORIES: [&str; 6] = ["input", "texture", "color", "math", "vector", "output"];
pub const MIX_MODES: [&str; 9] = ["mix", "multiply", "add", "subtract", "screen", "overlay", "darken", "lighten", "difference"];
pub const MATH_OPS: [&str; 21] = [
    "add",
    "subtract",
    "multiply",
    "divide",
    "power",
    "minimum",
    "maximum",
    "absolute",
    "sqrt",
    "sine",
    "cosine",
    "floor",
    "fract",
    "modulo",
    "round",
    "oneminus",
    "greater",
    "less",
    "clamp",
    "mix",
    "smoothstep",
];
/// Which of b, c an operation reads (the editor hides the others).
pub fn math_arity(op: &str) -> Option<usize> {
    match op {
        "absolute" | "sqrt" | "sine" | "cosine" | "floor" | "fract" | "round" | "oneminus" => Some(1),
        "clamp" | "mix" | "smoothstep" => Some(3),
        _ => None,
    }
}

const OPTS_MAPPING: &[&str] = &["uv", "box", "triplanar"];
const OPTS_ROTATE: &[&str] = &["0", "90", "180", "270"];
const OPTS_SPACE: &[&str] = &["color", "data"];
const OPTS_METRIC: &[&str] = &["euclidean", "manhattan"];
const OPTS_WAVE_DIRS: &[&str] = &["across", "up", "diagonal"];
const OPTS_PROFILES: &[&str] = &["sine", "saw", "triangle"];
const OPTS_GRADIENTS: &[&str] = &["linear", "vertical", "diagonal", "quadratic", "radial", "spherical"];
const OPTS_INTERP: &[&str] = &["linear", "constant", "smooth"];
const OPTS_CONV: &[&str] = &["opengl", "directx"];

/// One input socket: its kind (f, c, v2, v3), default value and range.
#[derive(Clone, Debug)]
pub struct InputDef {
    pub id: &'static str,
    pub kind: &'static str,
    pub def: Value,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub more: bool,
}
#[derive(Clone, Debug)]
pub struct OutputDef {
    pub id: &'static str,
    pub kind: &'static str,
}
/// One setting: its kind (enum, int, float, bool, color, image, library, stops), default and limits.
#[derive(Clone, Debug)]
pub struct ParamDef {
    pub id: &'static str,
    pub kind: &'static str,
    pub def: Value,
    pub options: &'static [&'static str],
    pub min: Option<f64>,
    pub max: Option<f64>,
}
#[derive(Clone, Debug)]
pub struct NodeDef {
    pub ty: &'static str,
    pub cat: &'static str,
    pub single: bool,
    pub inputs: Vec<InputDef>,
    pub outputs: Vec<OutputDef>,
    pub params: Vec<ParamDef>,
}

fn inp(id: &'static str, kind: &'static str, def: Value) -> InputDef {
    InputDef { id, kind, def, min: None, max: None, more: false }
}
fn inp_r(id: &'static str, kind: &'static str, def: Value, min: f64, max: f64) -> InputDef {
    InputDef { id, kind, def, min: Some(min), max: Some(max), more: false }
}
fn inp_m(id: &'static str, kind: &'static str, def: Value, min: f64, max: f64) -> InputDef {
    InputDef { id, kind, def, min: Some(min), max: Some(max), more: true }
}
fn inp_mn(id: &'static str, kind: &'static str, def: Value) -> InputDef {
    InputDef { id, kind, def, min: None, max: None, more: true }
}
fn out(id: &'static str, kind: &'static str) -> OutputDef {
    OutputDef { id, kind }
}
fn p_enum(id: &'static str, def: &'static str, options: &'static [&'static str]) -> ParamDef {
    ParamDef { id, kind: "enum", def: json!(def), options, min: None, max: None }
}
fn p_int(id: &'static str, def: i64, min: f64, max: f64) -> ParamDef {
    ParamDef { id, kind: "int", def: json!(def), options: &[], min: Some(min), max: Some(max) }
}
fn p_float(id: &'static str, def: f64, min: f64, max: f64) -> ParamDef {
    ParamDef { id, kind: "float", def: json!(def), options: &[], min: Some(min), max: Some(max) }
}
fn p_float_nm(id: &'static str, def: f64) -> ParamDef {
    ParamDef { id, kind: "float", def: json!(def), options: &[], min: None, max: None }
}
fn p_bool(id: &'static str, def: bool) -> ParamDef {
    ParamDef { id, kind: "bool", def: json!(def), options: &[], min: None, max: None }
}
fn p_color(id: &'static str, def: &'static str) -> ParamDef {
    ParamDef { id, kind: "color", def: json!(def), options: &[], min: None, max: None }
}
fn p_image(id: &'static str, def: &'static str) -> ParamDef {
    ParamDef { id, kind: "image", def: json!(def), options: &[], min: None, max: None }
}
fn p_library(id: &'static str, def: &'static str) -> ParamDef {
    ParamDef { id, kind: "library", def: json!(def), options: &[], min: None, max: None }
}
fn p_stops(id: &'static str) -> ParamDef {
    ParamDef {
        id,
        kind: "stops",
        def: json!([{"p": 0, "color": "#000000"}, {"p": 1, "color": "#ffffff"}]),
        options: &[],
        min: None,
        max: None,
    }
}

/// The OpenPBR inputs the material output offers (RENDER-SPEC § 5.1 names); `more` ones sit behind "More" in the editor.
pub fn pbr_inputs() -> Vec<InputDef> {
    vec![
        inp("base_color", "c", json!("#cccccc")),
        inp_r("base_metalness", "f", json!(0), 0.0, 1.0),
        inp_r("specular_roughness", "f", json!(0.5), 0.0, 1.0),
        inp("normal", "v3", json!([0, 0, 1])),
        inp_r("geometry_opacity", "f", json!(1), 0.0, 1.0),
        inp("emission_color", "c", json!("#ffffff")),
        inp_r("emission_luminance", "f", json!(0), 0.0, 100000.0),
        inp_mn("displacement", "f", json!(0)),
        inp_m("base_weight", "f", json!(1), 0.0, 1.0),
        inp_m("base_diffuse_roughness", "f", json!(0), 0.0, 1.0),
        inp_m("specular_weight", "f", json!(1), 0.0, 1.0),
        inp_mn("specular_color", "c", json!("#ffffff")),
        inp_m("specular_ior", "f", json!(1.5), 1.0, 3.0),
        inp_m("specular_roughness_anisotropy", "f", json!(0), 0.0, 1.0),
        inp_m("transmission_weight", "f", json!(0), 0.0, 1.0),
        inp_mn("transmission_color", "c", json!("#ffffff")),
        inp_m("transmission_depth", "f", json!(0), 0.0, 100.0),
        inp_m("subsurface_weight", "f", json!(0), 0.0, 1.0),
        inp_mn("subsurface_color", "c", json!("#cccccc")),
        inp_m("subsurface_radius", "f", json!(1), 0.0, 100.0),
        inp_m("coat_weight", "f", json!(0), 0.0, 1.0),
        inp_mn("coat_color", "c", json!("#ffffff")),
        inp_m("coat_roughness", "f", json!(0), 0.0, 1.0),
        inp_m("coat_ior", "f", json!(1.6), 1.0, 3.0),
        inp_m("fuzz_weight", "f", json!(0), 0.0, 1.0),
        inp_mn("fuzz_color", "c", json!("#ffffff")),
        inp_m("fuzz_roughness", "f", json!(0.5), 0.0, 1.0),
        inp_m("thin_film_weight", "f", json!(0), 0.0, 1.0),
        inp_m("thin_film_thickness", "f", json!(0.5), 0.0, 2.0),
        inp_m("thin_film_ior", "f", json!(1.4), 1.0, 3.0),
    ]
}

fn uv_in() -> InputDef {
    InputDef { id: "uv", kind: "v2", def: json!("uv"), min: None, max: None, more: false }
}

fn build_defs() -> Vec<NodeDef> {
    let mut d: Vec<NodeDef> = Vec::new();
    // ---- output ----
    d.push(NodeDef {
        ty: "output",
        cat: "output",
        single: true,
        inputs: pbr_inputs(),
        outputs: Vec::new(),
        params: vec![
            p_enum("mapping", "uv", OPTS_MAPPING),
            p_float("width", 1.0, 0.001, 1000.0),
            p_float("height", 1.0, 0.001, 1000.0),
            p_float("sharpness", 4.0, 1.0, 64.0),
            p_float("normal_strength", 1.0, 0.0, 8.0),
            p_float("displacement_scale", 0.02, 0.0, 10.0),
            p_bool("thin_walled", false),
        ],
    });
    // ---- input ----
    d.push(NodeDef {
        ty: "texcoord",
        cat: "input",
        single: false,
        inputs: Vec::new(),
        outputs: vec![out("uv", "v2")],
        params: vec![
            p_int("repeat_u", 1, 1.0, 256.0),
            p_int("repeat_v", 1, 1.0, 256.0),
            p_float("offset_u", 0.0, -1000.0, 1000.0),
            p_float("offset_v", 0.0, -1000.0, 1000.0),
            p_enum("rotate", "0", OPTS_ROTATE),
        ],
    });
    d.push(NodeDef {
        ty: "value",
        cat: "input",
        single: false,
        inputs: Vec::new(),
        outputs: vec![out("value", "f")],
        params: vec![p_float("value", 0.5, -100000.0, 100000.0)],
    });
    d.push(NodeDef {
        ty: "rgb",
        cat: "input",
        single: false,
        inputs: Vec::new(),
        outputs: vec![out("color", "c")],
        params: vec![p_color("color", "#808080")],
    });
    // ---- textures ----
    d.push(NodeDef {
        ty: "image",
        cat: "texture",
        single: false,
        inputs: vec![uv_in()],
        outputs: vec![out("color", "c"), out("alpha", "f")],
        params: vec![p_image("image", ""), p_enum("space", "color", OPTS_SPACE)],
    });
    d.push(NodeDef {
        ty: "library",
        cat: "texture",
        single: false,
        inputs: vec![uv_in()],
        outputs: vec![out("color", "c"), out("roughness", "f"), out("height", "f")],
        params: vec![p_library("material", "brick-red")],
    });
    d.push(NodeDef {
        ty: "checker",
        cat: "texture",
        single: false,
        inputs: vec![uv_in(), inp("color1", "c", json!("#e8e8e8")), inp("color2", "c", json!("#303030"))],
        outputs: vec![out("color", "c"), out("fac", "f")],
        params: vec![p_int("scale", 8, 1.0, 1024.0)],
    });
    d.push(NodeDef {
        ty: "noise",
        cat: "texture",
        single: false,
        inputs: vec![uv_in()],
        outputs: vec![out("fac", "f"), out("color", "c")],
        params: vec![
            p_int("scale", 4, 1.0, 1024.0),
            p_int("detail", 4, 1.0, 10.0),
            p_float("roughness", 0.5, 0.0, 1.0),
            p_int("seed", 0, 0.0, 99999.0),
        ],
    });
    d.push(NodeDef {
        ty: "voronoi",
        cat: "texture",
        single: false,
        inputs: vec![uv_in()],
        outputs: vec![out("distance", "f"), out("edge", "f"), out("color", "c")],
        params: vec![
            p_int("scale", 6, 1.0, 1024.0),
            p_float("randomness", 1.0, 0.0, 1.0),
            p_enum("metric", "euclidean", OPTS_METRIC),
            p_int("seed", 0, 0.0, 99999.0),
        ],
    });
    d.push(NodeDef {
        ty: "wave",
        cat: "texture",
        single: false,
        inputs: vec![uv_in()],
        outputs: vec![out("fac", "f"), out("color", "c")],
        params: vec![
            p_int("bands", 6, 1.0, 1024.0),
            p_enum("direction", "across", OPTS_WAVE_DIRS),
            p_enum("profile", "sine", OPTS_PROFILES),
            p_float("distortion", 0.0, 0.0, 20.0),
            p_int("detail", 2, 1.0, 10.0),
            p_int("seed", 0, 0.0, 99999.0),
        ],
    });
    let grid_params =
        || -> Vec<ParamDef> { vec![p_float("gap", 0.01, 0.0, 1.0), p_float("bevel", 0.004, 0.0, 1.0), p_int("seed", 0, 0.0, 99999.0)] };
    d.push(NodeDef {
        ty: "brick",
        cat: "texture",
        single: false,
        inputs: vec![
            uv_in(),
            inp("color1", "c", json!("#9c4a35")),
            inp("color2", "c", json!("#7a3626")),
            inp("mortar", "c", json!("#bdb5a8")),
        ],
        outputs: vec![out("color", "c"), out("fac", "f"), out("height", "f"), out("id", "f")],
        params: [vec![p_int("rows", 8, 1.0, 256.0), p_int("columns", 4, 1.0, 256.0), p_float("offset", 0.5, 0.0, 1.0)], grid_params()]
            .concat(),
    });
    d.push(NodeDef {
        ty: "tiles",
        cat: "texture",
        single: false,
        inputs: vec![uv_in(), inp("color", "c", json!("#eceae4")), inp("grout", "c", json!("#a5a39e"))],
        outputs: vec![out("color", "c"), out("fac", "f"), out("height", "f"), out("id", "f")],
        params: [vec![p_int("across", 4, 1.0, 256.0), p_int("up", 4, 1.0, 256.0), p_float("variation", 0.15, 0.0, 1.0)], grid_params()]
            .concat(),
    });
    d.push(NodeDef {
        ty: "wood",
        cat: "texture",
        single: false,
        inputs: vec![uv_in(), inp("light", "c", json!("#c99a63")), inp("dark", "c", json!("#7a4e2a"))],
        outputs: vec![out("color", "c"), out("fac", "f")],
        params: vec![
            p_int("rings", 12, 1.0, 256.0),
            p_float("distortion", 0.6, 0.0, 10.0),
            p_float("sharpness", 2.0, 0.1, 16.0),
            p_float("grain", 0.2, 0.0, 1.0),
            p_int("seed", 0, 0.0, 99999.0),
        ],
    });
    d.push(NodeDef {
        ty: "marble",
        cat: "texture",
        single: false,
        inputs: vec![uv_in(), inp("color", "c", json!("#e8e4dc")), inp("vein", "c", json!("#5a5c60"))],
        outputs: vec![out("color", "c"), out("fac", "f")],
        params: vec![
            p_int("bands", 3, 1.0, 256.0),
            p_float("turbulence", 3.0, 0.0, 20.0),
            p_int("detail", 5, 1.0, 10.0),
            p_float("sharpness", 8.0, 0.1, 64.0),
            p_int("seed", 0, 0.0, 99999.0),
        ],
    });
    d.push(NodeDef {
        ty: "gradient",
        cat: "texture",
        single: false,
        inputs: vec![uv_in()],
        outputs: vec![out("fac", "f"), out("color", "c")],
        params: vec![p_enum("kind", "linear", OPTS_GRADIENTS)],
    });
    d.push(NodeDef {
        ty: "wear",
        cat: "texture",
        single: false,
        inputs: vec![uv_in(), inp("color", "c", json!("#808080")), inp("worn", "c", json!("#c8c4bc")), inp("dirt", "c", json!("#3a3228"))],
        outputs: vec![out("color", "c"), out("wear", "f"), out("grime", "f")],
        params: vec![
            p_image("curvature", ""),
            p_image("occlusion", ""),
            p_float("edges", 0.5, 0.0, 1.0),
            p_float("grime", 0.5, 0.0, 1.0),
            p_int("breakup", 8, 1.0, 256.0),
            p_int("seed", 0, 0.0, 99999.0),
        ],
    });
    // ---- colour ----
    d.push(NodeDef {
        ty: "mix",
        cat: "color",
        single: false,
        inputs: vec![inp_r("fac", "f", json!(0.5), 0.0, 1.0), inp("a", "c", json!("#808080")), inp("b", "c", json!("#ffffff"))],
        outputs: vec![out("color", "c")],
        params: vec![p_enum("mode", "mix", &MIX_MODES), p_bool("clamp", false)],
    });
    d.push(NodeDef {
        ty: "ramp",
        cat: "color",
        single: false,
        inputs: vec![inp_r("fac", "f", json!(0.5), 0.0, 1.0)],
        outputs: vec![out("color", "c")],
        params: vec![p_stops("stops"), p_enum("interpolation", "linear", OPTS_INTERP)],
    });
    d.push(NodeDef {
        ty: "hsv",
        cat: "color",
        single: false,
        inputs: vec![
            inp("color", "c", json!("#808080")),
            inp_r("hue", "f", json!(0.5), 0.0, 1.0),
            inp_r("saturation", "f", json!(1), 0.0, 2.0),
            inp_r("value", "f", json!(1), 0.0, 2.0),
            inp_r("fac", "f", json!(1), 0.0, 1.0),
        ],
        outputs: vec![out("color", "c")],
        params: Vec::new(),
    });
    d.push(NodeDef {
        ty: "brightcontrast",
        cat: "color",
        single: false,
        inputs: vec![
            inp("color", "c", json!("#808080")),
            inp_r("bright", "f", json!(0), -1.0, 1.0),
            inp_r("contrast", "f", json!(0), -1.0, 1.0),
        ],
        outputs: vec![out("color", "c")],
        params: Vec::new(),
    });
    d.push(NodeDef {
        ty: "invert",
        cat: "color",
        single: false,
        inputs: vec![inp_r("fac", "f", json!(1), 0.0, 1.0), inp("color", "c", json!("#000000"))],
        outputs: vec![out("color", "c")],
        params: Vec::new(),
    });
    d.push(NodeDef {
        ty: "gamma",
        cat: "color",
        single: false,
        inputs: vec![inp("color", "c", json!("#808080")), inp_r("gamma", "f", json!(1), 0.01, 10.0)],
        outputs: vec![out("color", "c")],
        params: Vec::new(),
    });
    d.push(NodeDef {
        ty: "separate",
        cat: "color",
        single: false,
        inputs: vec![inp("color", "c", json!("#808080"))],
        outputs: vec![out("r", "f"), out("g", "f"), out("b", "f")],
        params: Vec::new(),
    });
    d.push(NodeDef {
        ty: "combine",
        cat: "color",
        single: false,
        inputs: vec![inp("r", "f", json!(0)), inp("g", "f", json!(0)), inp("b", "f", json!(0))],
        outputs: vec![out("color", "c")],
        params: Vec::new(),
    });
    // ---- math ----
    d.push(NodeDef {
        ty: "math",
        cat: "math",
        single: false,
        inputs: vec![inp("a", "f", json!(0.5)), inp("b", "f", json!(0.5)), inp("c", "f", json!(0))],
        outputs: vec![out("value", "f")],
        params: vec![p_enum("op", "add", &MATH_OPS), p_bool("clamp", false)],
    });
    d.push(NodeDef {
        ty: "maprange",
        cat: "math",
        single: false,
        inputs: vec![inp("value", "f", json!(0.5))],
        outputs: vec![out("value", "f")],
        params: vec![
            p_float_nm("from_min", 0.0),
            p_float_nm("from_max", 1.0),
            p_float_nm("to_min", 0.0),
            p_float_nm("to_max", 1.0),
            p_bool("clamp", true),
        ],
    });
    // ---- vector (normals) ----
    d.push(NodeDef {
        ty: "bump",
        cat: "vector",
        single: false,
        inputs: vec![inp("height", "f", json!(0)), inp("normal", "v3", json!([0, 0, 1]))],
        outputs: vec![out("normal", "v3")],
        params: vec![p_float("strength", 1.0, 0.0, 10.0), p_float("distance", 0.005, 0.0, 1.0), p_bool("invert", false)],
    });
    d.push(NodeDef {
        ty: "normalmap",
        cat: "vector",
        single: false,
        inputs: vec![inp("color", "c", json!([0.5, 0.5, 1])), inp_r("strength", "f", json!(1), 0.0, 10.0)],
        outputs: vec![out("normal", "v3")],
        params: vec![p_enum("convention", "opengl", OPTS_CONV)],
    });
    d
}

/// Every node type in the order nodes.js defines them.
pub fn node_defs() -> &'static Vec<NodeDef> {
    static TYPES: OnceLock<Vec<NodeDef>> = OnceLock::new();
    TYPES.get_or_init(build_defs)
}

/// `nodeType(type)`.
pub fn node_type(ty: &str) -> Option<&'static NodeDef> {
    node_defs().iter().find(|t| t.ty == ty)
}

/// `defaultValues(type)`: the constant each input starts with (inputs that take the uv pass-through are left out).
pub fn default_values(ty: &str) -> Value {
    let mut o = serde_json::Map::new();
    if let Some(t) = node_type(ty) {
        for i in &t.inputs {
            if i.def != json!("uv") {
                o.insert(i.id.to_string(), i.def.clone());
            }
        }
    }
    Value::Object(o)
}

/// `defaultParams(type)`: the settings' defaults.
pub fn default_params(ty: &str) -> Value {
    let mut o = serde_json::Map::new();
    if let Some(t) = node_type(ty) {
        for p in &t.params {
            o.insert(p.id.to_string(), p.def.clone());
        }
    }
    Value::Object(o)
}

fn clamp01(x: f64) -> f64 {
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}
fn is_hex6(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Colour-ramp stops, cleaned: 1–16, sorted by position; none left → black and white.
pub fn clean_stops(st: Option<&Value>) -> Value {
    let mut out: Vec<(f64, String)> = Vec::new();
    if let Some(Value::Array(a)) = st {
        for s in a {
            if out.len() >= 16 {
                break;
            }
            let Some(o) = s.as_object() else { continue };
            let Some(p) = o.get("p").and_then(|x| x.as_f64()).filter(|x| x.is_finite()) else { continue };
            let color = match o.get("color") {
                Some(Value::String(c)) if is_hex6(c) => c.to_lowercase(),
                Some(Value::String(_)) => continue,
                _ => continue,
            };
            out.push((clamp01(p), color));
        }
    }
    if out.is_empty() {
        return json!([{"p": 0, "color": "#000000"}, {"p": 1, "color": "#ffffff"}]);
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    Value::Array(out.into_iter().map(|(p, color)| json!({"p": p, "color": color})).collect())
}

/// A prepared image: RGBA8 pixels, w × h, rows bottom-up.
#[derive(Clone, Debug)]
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

/// `imageAt(im, u, v, out)`: bilinear lookup, wrapping, of a prepared image; the same taps as the WGSL `img`.
pub fn image_at(im: &Img, u: f64, v: f64, out: &mut [f64; 4]) -> [f64; 4] {
    let fx = (u - u.floor()) * im.w as f64 - 0.5;
    let fy = (v - v.floor()) * im.h as f64 - 0.5;
    let x0 = fx.floor();
    let y0 = fy.floor();
    let tx = fx - x0;
    let ty = fy - y0;
    out[0] = 0.0;
    out[1] = 0.0;
    out[2] = 0.0;
    out[3] = 0.0;
    for j in 0..2 {
        for i in 0..2 {
            let w = im.w as i64;
            let h = im.h as i64;
            let x = (((x0 as i64 + i as i64) % w) + w) % w;
            let y = (((y0 as i64 + j as i64) % h) + h) % h;
            let wgt = (if i == 1 { tx } else { 1.0 - tx }) * (if j == 1 { ty } else { 1.0 - ty });
            let q = (y as usize * im.w + x as usize) * 4;
            for k in 0..4 {
                out[k] += (wgt * im.data.get(q + k).copied().unwrap_or(0) as f64) / 255.0;
            }
        }
    }
    *out
}
