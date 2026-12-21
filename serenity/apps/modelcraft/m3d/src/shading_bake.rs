//! shading/bake.js (0.7 MT.1; RENDER-SPEC § 6.6) — a material graph → what the renderers read: the OpenPBR parameters of
//! the record and up to three texture layers over one tile. No DOM. Ported from `modelcraft-v0.14.0/app/shading/bake.js`:
//! LAYER_INPUTS, plan_bake, bake_material (the JS reference bake) and finish_bake (the record both bakes end in, with the
//! path tracer's averaged inputs and the layers' means). The colour-space bits of render/pt-spec.js it needs
//! (MAPPING, REC709_TO_AP1) are copied here until that module is ported.
//!
//! Layer bytes: base = sRGB base colour + roughness; data = normal x, y (⌊127·x + 128.5⌋), metalness, opacity; emission =
//! sRGB emission colour, 255. A value is quantised as ⌊255·x + ½⌋ (clamped), on both paths.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::js;
use crate::shading_compile::{CompileCtx, Compiled, Val, compile_js, const_value};
use crate::shading_graph::output_node;
use crate::shading_lib as L;
use crate::shading_nodes::{Img, pbr_inputs};

/// Which output inputs each layer carries.
pub const LAYER_INPUTS: [(&str, &[&str]); 4] = [
    ("base", &["base_color", "specular_roughness"]),
    ("data", &["normal", "base_metalness", "geometry_opacity"]),
    ("emit", &["emission_color"]),
    ("height", &["displacement"]),
];
const AVG: usize = 64; // the grid an input the path tracer cannot vary is averaged over

// render/pt-spec.js: mapping codes and the Rec.709 → AP1 matrix (copied until pt-spec is ported)
pub const MAPPING_UV: f64 = 0.0;
pub const MAPPING_BOX: f64 = 1.0;
pub const MAPPING_TRIPLANAR: f64 = 2.0;
const REC709_TO_AP1: [[f64; 3]; 3] =
    [[0.6130973, 0.3395229, 0.0473793], [0.0701942, 0.9163556, 0.0134526], [0.0206156, 0.1095698, 0.8698151]];
/// `mul3(M, v)`.
fn mul3(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}
/// Rec.709 linear → AP1.
pub fn rgb_to_ap1(lin709: [f64; 3]) -> [f64; 3] {
    mul3(REC709_TO_AP1, lin709)
}

fn in_layer(id: &str) -> bool {
    LAYER_INPUTS.iter().any(|(_, ids)| ids.contains(&id))
}
/// `q8(x)`: ⌊255x + ½⌋ clamped to a byte.
fn q8(x: f64) -> u8 {
    if !(x > 0.0) {
        0
    } else if x >= 1.0 {
        255
    } else {
        (x * 255.0 + 0.5).floor() as u8
    }
}
/// `qn(x)`: a normal component −1…1 → a byte, 0 → exactly 128.
fn qn(x: f64) -> u8 {
    (127.0 * x + 128.5).floor().clamp(0.0, 255.0) as u8
}
fn pf(p: &Value, id: &str) -> f64 {
    p.get(id).and_then(|v| v.as_f64()).unwrap_or(f64::NAN)
}

/// What a bake needs: which layers, which of the output's inputs are linked, and those the path tracer averages.
pub struct PlanBake {
    pub need_base: bool,
    pub need_data: bool,
    pub need_emit: bool,
    pub need_height: bool,
    /// the output's linked input ids, in link order
    pub linked: Vec<String>,
    /// linked inputs no layer carries (averaged over the tile by finish_bake)
    pub averaged: Vec<String>,
}
impl PlanBake {
    pub fn need(&self, layer: &str) -> bool {
        match layer {
            "base" => self.need_base,
            "data" => self.need_data,
            "emit" => self.need_emit,
            _ => self.need_height,
        }
    }
    pub fn has(&self, id: &str) -> bool {
        self.linked.iter().any(|x| x == id)
    }
}

/// `planBake(graph)`.
pub fn plan_bake(graph: &Value) -> PlanBake {
    let out = output_node(graph);
    let out_id = out.and_then(|o| o.get("id")).and_then(|v| v.as_f64());
    let mut linked: Vec<String> = Vec::new();
    if let Some(ls) = graph.get("links").and_then(|v| v.as_array()) {
        for l in ls {
            let to = l.get("to").and_then(|v| v.as_array());
            if let Some(t) = to {
                let id_ok = t.first().and_then(|x| x.as_f64()).is_some_and(|x| Some(x) == out_id);
                if id_ok && let Some(s) = t.get(1).and_then(|v| v.as_str()) {
                    if !linked.iter().any(|x| x == s) {
                        linked.push(s.to_string());
                    }
                }
            }
        }
    }
    let has = |ids: &[&str]| -> bool { ids.iter().any(|i| linked.iter().any(|l| l == i)) };
    let averaged: Vec<String> =
        pbr_inputs().iter().map(|i| i.id.to_string()).filter(|id| linked.iter().any(|l| l == id) && !in_layer(id)).collect();
    PlanBake {
        need_base: has(LAYER_INPUTS[0].1),
        need_data: has(LAYER_INPUTS[1].1),
        need_emit: has(LAYER_INPUTS[2].1),
        need_height: has(LAYER_INPUTS[3].1),
        linked,
        averaged,
    }
}

fn ctx_of(graph: &Value, size: usize, images: Option<&HashMap<String, Img>>) -> CompileCtx {
    let p = output_node(graph).and_then(|o| o.get("params")).cloned().unwrap_or_else(|| json!({}));
    let tile = [pf(&p, "width"), pf(&p, "height")];
    let imgs = images.cloned();
    CompileCtx::new(size as f64, tile, move |k: &str| imgs.as_ref().and_then(|m| m.get(k).cloned()))
}

/// The baked pixels: the three RGBA8 layers and the height.
#[derive(Clone, Default)]
pub struct Pixels {
    pub base: Option<Vec<u8>>,
    pub data: Option<Vec<u8>>,
    pub emit: Option<Vec<u8>>,
    pub height: Option<Vec<f32>>,
}

/// What the renderers read.
pub struct Bake {
    pub pbr: Map<String, Value>,
    pub base: Option<Vec<u8>>,
    pub data: Option<Vec<u8>>,
    pub emit: Option<Vec<u8>>,
    pub height: Option<Vec<f32>>,
    pub flags_rough: bool,
    pub flags_normal: bool,
    pub flags_metal: bool,
    pub flags_opacity: bool,
    pub size: [f64; 2],
    pub mapping: f64,
    pub sharpness: f64,
    pub normal_strength: f64,
    pub displacement_scale: f64,
    pub color: String,
    pub rough: f64,
    pub metal: f64,
    pub opacity: f64,
    pub glass: f64,
    pub notes: Vec<String>,
    pub linked: Vec<String>,
}

/// `bakeMaterial(graph, {size, images})`: bake the graph's layers with the JS reference evaluator at `size` × `size`.
pub fn bake_material(graph: &Value, size: usize, images: Option<&HashMap<String, Img>>) -> Result<Bake, &'static str> {
    let plan = plan_bake(graph);
    let mut c = compile_js(graph, ctx_of(graph, size, images))?;
    let n = size * size;
    let mut px = Pixels {
        base: if plan.need_base { Some(vec![0u8; n * 4]) } else { None },
        data: if plan.need_data { Some(vec![0u8; n * 4]) } else { None },
        emit: if plan.need_emit { Some(vec![0u8; n * 4]) } else { None },
        height: if plan.need_height { Some(vec![0.0f32; n]) } else { None },
    };
    for j in 0..size {
        let v = (j as f64 + 0.5) / size as f64;
        for i in 0..size {
            let u = (i as f64 + 0.5) / size as f64;
            let o = (j * size + i) * 4;
            if let Some(base) = px.base.as_mut() {
                let cc = c.input("base_color", u, v).ok_or("input")?.as_v3();
                let rg = c.input("specular_roughness", u, v).ok_or("input")?.as_f();
                base[o] = q8(L::srgb_encode(cc[0]));
                base[o + 1] = q8(L::srgb_encode(cc[1]));
                base[o + 2] = q8(L::srgb_encode(cc[2]));
                base[o + 3] = q8(rg);
            }
            if let Some(data) = px.data.as_mut() {
                let nn = c.input("normal", u, v).ok_or("input")?.as_v3();
                let l0 = js::hypot3(nn[0], nn[1], nn[2]);
                let l = if l0 == 0.0 { 1.0 } else { l0 };
                data[o] = qn(nn[0] / l);
                data[o + 1] = qn(nn[1] / l);
                data[o + 2] = q8(c.input("base_metalness", u, v).ok_or("input")?.as_f());
                data[o + 3] = q8(c.input("geometry_opacity", u, v).ok_or("input")?.as_f());
            }
            if let Some(emit) = px.emit.as_mut() {
                let cc = c.input("emission_color", u, v).ok_or("input")?.as_v3();
                emit[o] = q8(L::srgb_encode(cc[0]));
                emit[o + 1] = q8(L::srgb_encode(cc[1]));
                emit[o + 2] = q8(L::srgb_encode(cc[2]));
                emit[o + 3] = 255;
            }
            if let Some(height) = px.height.as_mut() {
                height[j * size + i] = c.input("displacement", u, v).ok_or("input")?.as_f() as f32;
            }
        }
    }
    finish_bake(graph, &plan, &px, size, images, Some(&mut c))
}

fn val_to_json(v: &Val) -> Value {
    match v {
        Val::F(x) => json!(x),
        Val::V3(a) => json!([a[0], a[1], a[2]]),
        Val::V2(a) => json!([a[0], a[1]]),
    }
}

/// `finishBake(graph, plan, pixels, {size, images, compiled})`: the OpenPBR parameters, the layers' means and the colour
/// from afar, ending both bakes in the same numbers.
pub fn finish_bake(
    graph: &Value,
    plan: &PlanBake,
    px: &Pixels,
    size: usize,
    images: Option<&HashMap<String, Img>>,
    compiled: Option<&mut Compiled>,
) -> Result<Bake, &'static str> {
    let out = output_node(graph).cloned().ok_or("noout")?;
    let p = out.get("params").cloned().unwrap_or_else(|| json!({}));
    let ot = crate::shading_nodes::node_type("output").ok_or("type")?;
    let mut owned: Option<Compiled> = if compiled.is_none() { Some(compile_js(graph, ctx_of(graph, size, images))?) } else { None };
    let c: &mut Compiled = match compiled {
        Some(cc) => cc,
        None => owned.as_mut().unwrap(),
    };
    let values = out.get("values").cloned().unwrap_or_else(|| json!({}));
    let n = (size * size) as f64;
    let mut pbr: Map<String, Value> = Map::new();
    let mut notes: Vec<String> = Vec::new();
    for inp in &ot.inputs {
        if inp.id == "normal" || inp.id == "displacement" {
            continue;
        }
        let mut v = const_value(inp, values.get(inp.id));
        if plan.linked.iter().any(|x| x == inp.id) && !in_layer(inp.id) {
            // the path tracer cannot vary this input across the surface: its mean over the tile
            let mut acc = [0.0_f64; 3];
            for j in 0..AVG {
                for i in 0..AVG {
                    let u = (i as f64 + 0.5) / AVG as f64;
                    let vv = (j as f64 + 0.5) / AVG as f64;
                    let x = c.input(inp.id, u, vv).ok_or("input")?;
                    if inp.kind == "f" {
                        acc[0] += x.as_f();
                    } else {
                        let a = x.as_v3();
                        acc[0] += a[0];
                        acc[1] += a[1];
                        acc[2] += a[2];
                    }
                }
            }
            let nn = (AVG * AVG) as f64;
            v = if inp.kind == "f" { Val::F(acc[0] / nn) } else { Val::V3([acc[0] / nn, acc[1] / nn, acc[2] / nn]) };
            notes.push(inp.id.to_string());
        }
        let value = if inp.kind == "c" {
            let ap = rgb_to_ap1(v.as_v3());
            json!([ap[0], ap[1], ap[2]])
        } else {
            val_to_json(&v)
        };
        pbr.insert(inp.id.to_string(), value);
    }
    pbr.insert("geometry_thin_walled".to_string(), json!(p.get("thin_walled") == Some(&Value::Bool(true))));
    // the layers' means: what a kernel reads where it reads no texture, and the colour from afar
    let mean = |arr: &Option<Vec<u8>>, k: usize, dec: bool| -> Option<f64> {
        let a = arr.as_ref()?;
        let mut s = 0.0_f64;
        for i in 0..(size * size) {
            let x = a.get(i * 4 + k).copied().unwrap_or(0) as f64;
            s += if dec { L::srgb_decode(x / 255.0) } else { x / 255.0 };
        }
        Some(s / n)
    };
    let mut base_lin = const_value(ot.inputs.iter().find(|i| i.id == "base_color").unwrap(), values.get("base_color")).as_v3();
    let mut rough = pbr.get("specular_roughness").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
    let mut metal = pbr.get("base_metalness").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
    let mut opacity = pbr.get("geometry_opacity").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
    if px.base.is_some() {
        if plan.has("base_color") {
            base_lin =
                [mean(&px.base, 0, true).unwrap_or(0.0), mean(&px.base, 1, true).unwrap_or(0.0), mean(&px.base, 2, true).unwrap_or(0.0)];
        }
        if plan.has("specular_roughness") {
            rough = mean(&px.base, 3, false).unwrap_or(0.0);
        }
    }
    if px.data.is_some() {
        if plan.has("base_metalness") {
            metal = mean(&px.data, 2, false).unwrap_or(0.0);
            pbr.insert("base_metalness".to_string(), json!(metal));
        }
        if plan.has("geometry_opacity") {
            opacity = mean(&px.data, 3, false).unwrap_or(0.0);
            pbr.insert("geometry_opacity".to_string(), json!(opacity));
        }
    }
    if px.emit.is_some() {
        let arg = [mean(&px.emit, 0, true).unwrap_or(0.0), mean(&px.emit, 1, true).unwrap_or(0.0), mean(&px.emit, 2, true).unwrap_or(0.0)];
        let ap = rgb_to_ap1(arg);
        pbr.insert("emission_color".to_string(), json!([ap[0], ap[1], ap[2]]));
    }
    if px.base.is_none() {
        pbr.insert("specular_roughness".to_string(), json!(rough));
    }
    let mapping = match p.get("mapping").and_then(|v| v.as_str()) {
        Some("box") => MAPPING_BOX,
        Some("triplanar") => MAPPING_TRIPLANAR,
        _ => MAPPING_UV,
    };
    Ok(Bake {
        glass: pbr.get("transmission_weight").and_then(|x| x.as_f64()).unwrap_or(f64::NAN),
        flags_rough: plan.has("specular_roughness"),
        flags_normal: plan.has("normal"),
        flags_metal: plan.has("base_metalness"),
        flags_opacity: plan.has("geometry_opacity"),
        color: L::linear_hex(base_lin),
        base: px.base.clone(),
        data: px.data.clone(),
        emit: px.emit.clone(),
        height: px.height.clone(),
        size: [pf(&p, "width"), pf(&p, "height")],
        sharpness: pf(&p, "sharpness"),
        normal_strength: pf(&p, "normal_strength"),
        displacement_scale: pf(&p, "displacement_scale"),
        pbr,
        rough,
        metal,
        opacity,
        notes,
        linked: plan.linked.clone(),
        mapping,
    })
}
