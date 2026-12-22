//! shading/compile-js.js (0.7 MT.1) — a material graph → a JS evaluator over the tile: the reference the WGSL bake is
//! checked against. Each node's outputs are kept for the last (u, v) asked, so a node read by several others runs once
//! per texel. Ported from `modelcraft-v0.14.0/app/shading/compile-js.js` with the JS evaluators of every node type of
//! `shading/nodes.js`: const_value, convert_js, compile_js (cycle check at compile time), Compiled::input/linked/output.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::js;
use crate::jsmath::JsMath;
use crate::shading_lib as L;
use crate::shading_nodes::{Img, InputDef, clean_stops, node_type};

/// A value flowing between sockets: a number or a vector (v2; c and v3 are both three numbers).
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    F(f64),
    V2([f64; 2]),
    V3([f64; 3]),
}
impl Val {
    /// The value as a number (f; vectors by mean).
    pub fn as_f(&self) -> f64 {
        match self {
            Val::F(x) => *x,
            Val::V2(a) => (a[0] + a[1]) / 2.0,
            Val::V3(a) => (a[0] + a[1] + a[2]) / 3.0,
        }
    }
    pub fn as_v2(&self) -> [f64; 2] {
        match self {
            Val::F(x) => [*x, *x],
            Val::V2(a) => *a,
            Val::V3(a) => [a[0], a[1]],
        }
    }
    pub fn as_v3(&self) -> [f64; 3] {
        match self {
            Val::F(x) => [*x, *x, *x],
            Val::V2(a) => [a[0], a[1], 0.0],
            Val::V3(a) => *a,
        }
    }
}
fn init_val(kind: &str) -> Val {
    match kind {
        "f" => Val::F(0.0),
        "v2" => Val::V2([0.0, 0.0]),
        _ => Val::V3([0.0, 0.0, 0.0]),
    }
}

/// `constValue(input, value)`: the constant an unlinked input holds, in its own kind.
pub fn const_value(inp: &InputDef, v: Option<&Value>) -> Val {
    match inp.kind {
        "c" => match v {
            Some(Value::String(s)) => Val::V3(L::hex_linear(s)),
            Some(Value::Array(a)) => {
                let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
                Val::V3([g(0), g(1), g(2)])
            }
            _ => Val::V3(L::hex_linear("#cccccc")),
        },
        "v3" => match v {
            Some(Value::Array(a)) => {
                let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
                Val::V3([g(0), g(1), g(2)])
            }
            _ => Val::V3([0.0, 0.0, 1.0]),
        },
        "v2" => match v {
            Some(Value::Array(a)) => {
                let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
                Val::V2([g(0), g(1)])
            }
            _ => Val::V2([0.0, 0.0]),
        },
        _ => Val::F(match v.and_then(|x| x.as_f64()) {
            Some(x) if x.is_finite() => x,
            _ => 0.0,
        }),
    }
}
/// `convertJs(from, to)`: a converter between socket kinds.
pub fn convert_js(from: &str, to: &str, x: Val) -> Val {
    if from == to || ((from == "c" || from == "v3") && (to == "c" || to == "v3")) {
        return x;
    }
    if from == "f" {
        let v = x.as_f();
        return if to == "v2" { Val::V2([v, v]) } else { Val::V3([v, v, v]) };
    }
    if to == "f" {
        return Val::F(match from {
            "c" => L::luminance(x.as_v3()),
            "v3" => {
                let a = x.as_v3();
                (a[0] + a[1] + a[2]) / 3.0
            }
            _ => {
                let a = x.as_v2();
                (a[0] + a[1]) / 2.0
            }
        });
    }
    if to == "v2" {
        let a = x.as_v3();
        return Val::V2([a[0], a[1]]);
    }
    let a = x.as_v2();
    Val::V3([a[0], a[1], 0.0])
}

/// What the compiled graph reads from the outside: texels across the tile, the tile in metres, and the images by key.
pub struct CompileCtx {
    pub size: f64,
    pub tile: [f64; 2],
    pub image: Box<dyn Fn(&str) -> Option<Img>>,
}
impl CompileCtx {
    pub fn new(size: f64, tile: [f64; 2], image: impl Fn(&str) -> Option<Img> + 'static) -> CompileCtx {
        CompileCtx { size, tile, image: Box::new(image) }
    }
}

struct CacheEntry {
    u: f64,
    v: f64,
    started: bool,
    out: Vec<(String, Val)>,
}

/// A graph compiled to evaluate its output's inputs at (u, v).
pub struct Compiled {
    nodes: Vec<Value>,
    links: Vec<Value>,
    cache: HashMap<i64, CacheEntry>,
    ctx: CompileCtx,
    output: Option<Value>,
}

fn id_of_node(n: &Value) -> Option<i64> {
    let x = n.get("id")?.as_f64()?;
    if x.is_finite() && x.fract() == 0.0 { Some(x as i64) } else { None }
}
fn endpoint_id(v: Option<&Value>) -> Option<i64> {
    let x = v?.as_f64()?;
    if x.is_finite() && x.fract() == 0.0 { Some(x as i64) } else { None }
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
fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}
fn jmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}
fn sstep(lo: f64, hi: f64, x: f64) -> f64 {
    let t = clamp01((x - lo) / (hi - lo));
    t * t * (3.0 - 2.0 * t)
}
fn pf(p: &Value, id: &str) -> f64 {
    p.get(id).and_then(|v| v.as_f64()).unwrap_or(f64::NAN)
}
fn ps(p: &Value, id: &str) -> String {
    p.get(id).and_then(|v| v.as_str()).unwrap_or("").to_string()
}
fn pb(p: &Value, id: &str) -> bool {
    p.get(id) == Some(&Value::Bool(true))
}
fn blend_js(mode: &str, a: f64, b: f64) -> f64 {
    match mode {
        "multiply" => a * b,
        "add" => a + b,
        "subtract" => a - b,
        "screen" => 1.0 - (1.0 - a) * (1.0 - b),
        "overlay" => {
            if a < 0.5 {
                2.0 * a * b
            } else {
                1.0 - 2.0 * (1.0 - a) * (1.0 - b)
            }
        }
        "darken" => jmin(a, b),
        "lighten" => jmax(a, b),
        "difference" => (a - b).abs(),
        _ => b,
    }
}
fn math_js(op: &str, a: f64, b: f64, c: f64) -> f64 {
    match op {
        "add" => a + b,
        "subtract" => a - b,
        "multiply" => a * b,
        "divide" => {
            if b != 0.0 {
                a / b
            } else {
                0.0
            }
        }
        "power" => {
            if a > 0.0 {
                a.jpow(b)
            } else if a == 0.0 && b > 0.0 {
                0.0
            } else {
                0.0
            }
        }
        "minimum" => jmin(a, b),
        "maximum" => jmax(a, b),
        "absolute" => a.abs(),
        "sqrt" => {
            if a > 0.0 {
                a.sqrt()
            } else {
                0.0
            }
        }
        "sine" => a.jsin(),
        "cosine" => a.jcos(),
        "floor" => a.floor(),
        "fract" => a - a.floor(),
        "modulo" => {
            if b != 0.0 {
                a - b * (a / b).floor()
            } else {
                0.0
            }
        }
        "round" => (a + 0.5).floor(),
        "oneminus" => 1.0 - a,
        "greater" => {
            if a > b {
                1.0
            } else {
                0.0
            }
        }
        "less" => {
            if a < b {
                1.0
            } else {
                0.0
            }
        }
        "clamp" => jmin(jmax(a, jmin(b, c)), jmax(b, c)),
        "mix" => a + (b - a) * c,
        "smoothstep" => {
            if c == b {
                if a < b { 0.0 } else { 1.0 }
            } else {
                let t = clamp01((a - b) / (c - b));
                t * t * (3.0 - 2.0 * t)
            }
        }
        _ => a,
    }
}
/// The grid of bricks and tiles (rows × columns over the tile): inside, height, random id.
fn grid_js(p: &Value, tile: [f64; 2], rows: f64, cols: f64, offset: f64, q: [f64; 2]) -> [f64; 3] {
    let bw = tile[0] / cols;
    let bh = tile[1] / rows;
    let y = q[1] * rows;
    let row = y.floor();
    let rw = ((row % rows) + rows) % rows;
    let x = q[0] * cols + if ((rw as i64) & 1) == 1 { offset } else { 0.0 };
    let col = x.floor();
    let cw = ((col % cols) + cols) % cols;
    let e = ((x - col).min(1.0 - (x - col)) * bw).min((y - row).min(1.0 - (y - row)) * bh) - pf(p, "gap") / 2.0;
    let r0 = if e > 0.0 { 1.0 } else { 0.0 };
    let bevel = pf(p, "bevel");
    let r1 = L::smooth(if bevel > 0.0 { clamp01(e / bevel) } else { r0 });
    let r2 = L::hash01(cw, rw, L::to_u32(pf(p, "seed")) as f64);
    [r0, r1, r2]
}
fn ramp_stops(p: &Value) -> (Vec<f64>, Vec<[f64; 3]>) {
    let st = clean_stops(p.get("stops"));
    let mut ps_ = Vec::new();
    let mut cs = Vec::new();
    if let Some(a) = st.as_array() {
        for s in a {
            ps_.push(s.get("p").and_then(|v| v.as_f64()).unwrap_or(0.0));
            cs.push(L::hex_linear(s.get("color").and_then(|v| v.as_str()).unwrap_or("#000000")));
        }
    }
    (ps_, cs)
}

impl Compiled {
    fn node_by_id(&self, id: i64) -> Option<&Value> {
        self.nodes.iter().find(|n| id_of_node(n) == Some(id))
    }
    fn find_link(&self, to_id: i64, to_input: &str) -> Option<&Value> {
        self.links.iter().find(|l| match l.get("to").and_then(|v| v.as_array()) {
            Some(t) => endpoint_id(t.first()).is_some_and(|x| x == to_id) && t.get(1).and_then(|v| v.as_str()) == Some(to_input),
            None => false,
        })
    }
    fn link_source(&self, nid: i64, iid: &str) -> Option<(i64, &'static str, String)> {
        let l = self.find_link(nid, iid)?;
        let frm = l.get("from")?.as_array()?;
        let src_id = endpoint_id(frm.first())?;
        let src = self.node_by_id(src_id)?;
        let ty = src.get("type")?.as_str()?;
        let t = node_type(ty)?;
        let so_id = frm.get(1)?.as_str()?;
        let so = t.outputs.iter().find(|o| o.id == so_id)?;
        Some((src_id, so.kind, so.id.to_string()))
    }
    fn input_kind(&self, nid: i64, iid: &str) -> &'static str {
        if let Some(n) = self.node_by_id(nid)
            && let Some(t) = n.get("type").and_then(|v| v.as_str()).and_then(node_type)
            && let Some(i) = t.inputs.iter().find(|i| i.id == iid)
        {
            return i.kind;
        }
        "f"
    }
    fn input_def(&self, nid: i64, iid: &str) -> Option<InputDef> {
        let n = self.node_by_id(nid)?;
        let t = n.get("type").and_then(|v| v.as_str()).and_then(node_type)?;
        t.inputs.iter().find(|i| i.id == iid).cloned()
    }
    fn input_val(&mut self, nid: i64, iid: &str, u: f64, v: f64, visiting: &mut Vec<i64>) -> Result<Val, &'static str> {
        if let Some((src, so_kind, so_id)) = self.link_source(nid, iid) {
            self.run(src, u, v, visiting)?;
            if let Some(c) = self.cache.get(&src)
                && let Some((_, val)) = c.out.iter().find(|(k, _)| k == &so_id)
            {
                let tk = self.input_kind(nid, iid);
                return Ok(convert_js(so_kind, tk, val.clone()));
            }
        }
        let Some(inp) = self.input_def(nid, iid) else { return Ok(Val::F(0.0)) };
        if inp.def == json!("uv") {
            return Ok(Val::V2([u, v]));
        }
        let val = self.node_by_id(nid).and_then(|n| n.get("values")).and_then(|vs| vs.get(iid));
        Ok(const_value(&inp, val))
    }
    fn get_f(&mut self, nid: i64, iid: &str, u: f64, v: f64, visiting: &mut Vec<i64>) -> Result<f64, &'static str> {
        Ok(self.input_val(nid, iid, u, v, visiting)?.as_f())
    }
    fn get_v2(&mut self, nid: i64, iid: &str, u: f64, v: f64, visiting: &mut Vec<i64>) -> Result<[f64; 2], &'static str> {
        Ok(self.input_val(nid, iid, u, v, visiting)?.as_v2())
    }
    fn get_v3(&mut self, nid: i64, iid: &str, u: f64, v: f64, visiting: &mut Vec<i64>) -> Result<[f64; 3], &'static str> {
        Ok(self.input_val(nid, iid, u, v, visiting)?.as_v3())
    }
    fn run(&mut self, id: i64, u: f64, v: f64, visiting: &mut Vec<i64>) -> Result<(), &'static str> {
        if let Some(c) = self.cache.get(&id)
            && c.started
            && c.u == u
            && c.v == v
        {
            return Ok(());
        }
        if visiting.contains(&id) {
            return Err("cycle");
        }
        visiting.push(id);
        let Some(node) = self.node_by_id(id).cloned() else {
            visiting.pop();
            return Err("missing");
        };
        let ty = node.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let params = node.get("params").cloned().unwrap_or_else(|| json!({}));
        let r = self.eval_node(id, &ty, &params, u, v, visiting);
        visiting.pop();
        let out = r?;
        self.cache.insert(id, CacheEntry { u, v, started: true, out });
        Ok(())
    }
    fn has_output_use(&self, id: i64, output: &str) -> bool {
        self.links.iter().any(|l| match l.get("from").and_then(|v| v.as_array()) {
            Some(f) => endpoint_id(f.first()) == Some(id) && f.get(1).and_then(|v| v.as_str()) == Some(output),
            None => false,
        })
    }
    fn eval_node(
        &mut self,
        id: i64,
        ty: &str,
        p: &Value,
        u: f64,
        v: f64,
        visiting: &mut Vec<i64>,
    ) -> Result<Vec<(String, Val)>, &'static str> {
        let def = node_type(ty).ok_or("type")?;
        let mut outs: Vec<(&'static str, Val)> = def.outputs.iter().map(|o| (o.id, init_val(o.kind))).collect();
        macro_rules! s {
            ($k:expr, $val:expr) => {
                if let Some(e) = outs.iter_mut().find(|(kk, _)| *kk == $k) {
                    e.1 = $val;
                }
            };
        }
        match ty {
            "texcoord" => {
                let mut a = u * pf(p, "repeat_u") + pf(p, "offset_u");
                let mut b = v * pf(p, "repeat_v") + pf(p, "offset_v");
                let rot = ps(p, "rotate");
                if rot == "90" {
                    let t = a;
                    a = -b;
                    b = t;
                } else if rot == "180" {
                    a = -a;
                    b = -b;
                } else if rot == "270" {
                    let t = a;
                    a = b;
                    b = -t;
                }
                s!("uv", Val::V2([a, b]));
            }
            "value" => s!("value", Val::F(pf(p, "value"))),
            "rgb" => s!("color", Val::V3(L::hex_linear(&ps(p, "color")))),
            "image" => {
                let im = (self.ctx.image)(&ps(p, "image"));
                let dec = ps(p, "space") == "color";
                match im {
                    Some(im) => {
                        let q = self.get_v2(id, "uv", u, v, visiting)?;
                        let mut t = [0.0; 4];
                        crate::shading_nodes::image_at(&im, q[0], q[1], &mut t);
                        let col = if dec { [L::srgb_decode(t[0]), L::srgb_decode(t[1]), L::srgb_decode(t[2])] } else { [t[0], t[1], t[2]] };
                        s!("color", Val::V3(col));
                        s!("alpha", Val::F(t[3]));
                    }
                    None => {
                        s!("color", Val::V3([0.5, 0.5, 0.5]));
                        s!("alpha", Val::F(1.0));
                    }
                }
            }
            "library" => {
                let mat = ps(p, "material");
                let a = (self.ctx.image)(&format!("lib:{mat}:albedo"));
                let b = (self.ctx.image)(&format!("lib:{mat}:data"));
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let mut t = [0.0; 4];
                if let Some(a) = &a {
                    crate::shading_nodes::image_at(a, q[0], q[1], &mut t);
                    s!("color", Val::V3([L::srgb_decode(t[0]), L::srgb_decode(t[1]), L::srgb_decode(t[2])]));
                } else {
                    s!("color", Val::V3([0.5, 0.5, 0.5]));
                }
                if let Some(b) = &b {
                    crate::shading_nodes::image_at(b, q[0], q[1], &mut t);
                    s!("height", Val::F(t[0]));
                    s!("roughness", Val::F(t[1]));
                } else {
                    s!("height", Val::F(0.5));
                    s!("roughness", Val::F(0.5));
                }
            }
            "checker" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let scale = pf(p, "scale");
                let k = ((q[0] * scale).floor() + (q[1] * scale).floor()) as i64 & 1;
                let c = self.get_v3(id, if k != 0 { "color2" } else { "color1" }, u, v, visiting)?;
                s!("fac", Val::F(k as f64));
                s!("color", Val::V3(c));
            }
            "noise" => {
                let col = self.has_output_use(id, "color");
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let scale = pf(p, "scale");
                let detail = pf(p, "detail") as i32;
                let rough = pf(p, "roughness");
                let sd = L::to_u32(pf(p, "seed")) as f64;
                let (x, y) = (q[0] * scale, q[1] * scale);
                let fac = L::fbm(x, y, scale, scale, detail, rough, sd);
                s!("fac", Val::F(fac));
                if col {
                    let c1 = L::fbm(x, y, scale, scale, detail, rough, L::to_u32(sd + 7919.0) as f64);
                    let c2 = L::fbm(x, y, scale, scale, detail, rough, L::to_u32(sd + 15881.0) as f64);
                    s!("color", Val::V3([fac, c1, c2]));
                }
            }
            "voronoi" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let scale = pf(p, "scale");
                let rand = pf(p, "randomness");
                let man = ps(p, "metric") == "manhattan";
                let sd = L::to_u32(pf(p, "seed")) as f64;
                let mut r = [0.0; 4];
                L::voronoi(q[0] * scale, q[1] * scale, scale, scale, rand, sd, man, &mut r);
                s!("distance", Val::F(r[0]));
                s!("edge", Val::F(r[1] - r[0]));
                let col = [
                    L::hash01(r[2], r[3], L::to_u32(sd + 2.0) as f64),
                    L::hash01(r[2], r[3], L::to_u32(sd + 3.0) as f64),
                    L::hash01(r[2], r[3], L::to_u32(sd + 4.0) as f64),
                ];
                s!("color", Val::V3(col));
            }
            "wave" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let dir = ps(p, "direction");
                let t = if dir == "up" {
                    q[1]
                } else if dir == "diagonal" {
                    q[0] + q[1]
                } else {
                    q[0]
                };
                let dist = pf(p, "distortion");
                let detail = pf(p, "detail") as i32;
                let sd = L::to_u32(pf(p, "seed")) as f64;
                let pos = pf(p, "bands") * t
                    + if dist > 0.0 { dist * (L::fbm(q[0] * 4.0, q[1] * 4.0, 4.0, 4.0, detail, 0.5, sd) - 0.5) } else { 0.0 };
                let k = match ps(p, "profile").as_str() {
                    "saw" => 1,
                    "triangle" => 2,
                    "sine" => 0,
                    _ => -1,
                };
                let fac = L::wave_profile(pos, k);
                s!("fac", Val::F(fac));
                s!("color", Val::V3([fac, fac, fac]));
            }
            "brick" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let r = grid_js(p, self.ctx.tile, pf(p, "rows"), pf(p, "columns"), pf(p, "offset"), q);
                let a = self.get_v3(id, "color1", u, v, visiting)?;
                let b = self.get_v3(id, "color2", u, v, visiting)?;
                let m = self.get_v3(id, "mortar", u, v, visiting)?;
                let mut col = [0.0; 3];
                for k in 0..3 {
                    col[k] = if r[0] != 0.0 { a[k] + (b[k] - a[k]) * r[2] } else { m[k] };
                }
                s!("color", Val::V3(col));
                s!("fac", Val::F(r[0]));
                s!("height", Val::F(r[1]));
                s!("id", Val::F(r[2]));
            }
            "tiles" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let r = grid_js(p, self.ctx.tile, pf(p, "up"), pf(p, "across"), 0.0, q);
                let c = self.get_v3(id, "color", u, v, visiting)?;
                let m = self.get_v3(id, "grout", u, v, visiting)?;
                let k0 = 1.0 - pf(p, "variation") * r[2];
                let mut col = [0.0; 3];
                for k in 0..3 {
                    col[k] = if r[0] != 0.0 { c[k] * k0 } else { m[k] };
                }
                s!("color", Val::V3(col));
                s!("fac", Val::F(r[0]));
                s!("height", Val::F(r[1]));
                s!("id", Val::F(r[2]));
            }
            "wood" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let sd = L::to_u32(pf(p, "seed")) as f64;
                let r = q[1] * pf(p, "rings") + pf(p, "distortion") * 4.0 * (L::fbm(q[0] * 2.0, q[1] * 4.0, 2.0, 4.0, 3, 0.5, sd) - 0.5);
                let fr = r - r.floor();
                let ring = (1.0 - (2.0 * fr - 1.0).abs()).jpow(pf(p, "sharpness"));
                let t = clamp01(
                    ring + pf(p, "grain") * (L::fbm(q[0] * 48.0, q[1] * 3.0, 48.0, 3.0, 3, 0.5, L::to_u32(sd + 5.0) as f64) - 0.5) * 2.0,
                );
                let a = self.get_v3(id, "light", u, v, visiting)?;
                let b = self.get_v3(id, "dark", u, v, visiting)?;
                let mut col = [0.0; 3];
                for k in 0..3 {
                    col[k] = a[k] + (b[k] - a[k]) * t;
                }
                s!("color", Val::V3(col));
                s!("fac", Val::F(t));
            }
            "marble" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let sd = L::to_u32(pf(p, "seed")) as f64;
                let ph = (q[0] + q[1]) * pf(p, "bands")
                    + pf(p, "turbulence") * (L::fbm(q[0] * 4.0, q[1] * 4.0, 4.0, 4.0, pf(p, "detail") as i32, 0.5, sd) - 0.5);
                let t = (1.0 - (core::f64::consts::PI * ph).jsin().abs()).jpow(pf(p, "sharpness"));
                let a = self.get_v3(id, "color", u, v, visiting)?;
                let b = self.get_v3(id, "vein", u, v, visiting)?;
                let mut col = [0.0; 3];
                for k in 0..3 {
                    col[k] = a[k] + (b[k] - a[k]) * t;
                }
                s!("color", Val::V3(col));
                s!("fac", Val::F(t));
            }
            "gradient" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let (x, y) = (q[0], q[1]);
                let t = match ps(p, "kind").as_str() {
                    "vertical" => clamp01(y),
                    "diagonal" => clamp01((x + y) / 2.0),
                    "quadratic" => clamp01(x) * clamp01(x),
                    "radial" => (y - 0.5).jatan2(x - 0.5) / (2.0 * core::f64::consts::PI) + 0.5,
                    "spherical" => jmax(0.0, 1.0 - 2.0 * js::hypot2(x - 0.5, y - 0.5)),
                    _ => clamp01(x),
                };
                s!("fac", Val::F(t));
                s!("color", Val::V3([t, t, t]));
            }
            "wear" => {
                let q = self.get_v2(id, "uv", u, v, visiting)?;
                let ci = (self.ctx.image)(&ps(p, "curvature"));
                let oi = (self.ctx.image)(&ps(p, "occlusion"));
                let sd = L::to_u32(pf(p, "seed")) as f64;
                let breakup = pf(p, "breakup");
                let edges = pf(p, "edges");
                let grime = pf(p, "grime");
                let mut t = [0.0; 4];
                let cu = match &ci {
                    Some(im) => {
                        crate::shading_nodes::image_at(im, q[0], q[1], &mut t);
                        t[0]
                    }
                    None => 0.5,
                };
                let ao = match &oi {
                    Some(im) => {
                        crate::shading_nodes::image_at(im, q[0], q[1], &mut t);
                        t[0]
                    }
                    None => 1.0,
                };
                let n = L::fbm(q[0] * breakup, q[1] * breakup, breakup, breakup, 4, 0.5, sd) - 0.5;
                let w = if ci.is_some() { sstep(1.0 - edges, 1.1 - edges, clamp01((cu - 0.5) * 2.0 + n * 0.3)) } else { 0.0 };
                let g = if ci.is_some() || oi.is_some() {
                    sstep(1.0 - grime, 1.1 - grime, clamp01(((1.0 - ao) + (0.5 - cu) * 2.0) * 0.5 + n * 0.3))
                } else {
                    0.0
                };
                let a = self.get_v3(id, "color", u, v, visiting)?;
                let d = self.get_v3(id, "dirt", u, v, visiting)?;
                let wc = self.get_v3(id, "worn", u, v, visiting)?;
                let mut col = [0.0; 3];
                for k in 0..3 {
                    let x = a[k] + (d[k] - a[k]) * g;
                    col[k] = x + (wc[k] - x) * w;
                }
                s!("color", Val::V3(col));
                s!("wear", Val::F(w));
                s!("grime", Val::F(g));
            }
            "mix" => {
                let t = clamp01(self.get_f(id, "fac", u, v, visiting)?);
                let a = self.get_v3(id, "a", u, v, visiting)?;
                let b = self.get_v3(id, "b", u, v, visiting)?;
                let mode = ps(p, "mode");
                let cl = pb(p, "clamp");
                let mut col = [0.0; 3];
                for k in 0..3 {
                    let r = a[k] + (blend_js(&mode, a[k], b[k]) - a[k]) * t;
                    col[k] = if cl { clamp01(r) } else { r };
                }
                s!("color", Val::V3(col));
            }
            "ramp" => {
                let (ps_, cs) = ramp_stops(p);
                let n = ps_.len();
                let interp = ps(p, "interpolation");
                let t = clamp01(self.get_f(id, "fac", u, v, visiting)?);
                let mut i = 0usize;
                while i + 1 < n && ps_[i + 1] <= t {
                    i += 1;
                }
                let mut c0 = cs.get(i).copied().unwrap_or([0.0, 0.0, 0.0]);
                let mut c1 = c0;
                let mut w = 0.0;
                if i < n && t >= ps_[i] && i + 1 < n && interp != "constant" {
                    let span = ps_[i + 1] - ps_[i];
                    w = if span > 0.0 { (t - ps_[i]) / span } else { 0.0 };
                    if interp == "smooth" {
                        w = L::smooth(w);
                    }
                    c1 = cs[i + 1];
                } else if !ps_.is_empty() && t < ps_[0] {
                    c0 = cs[0];
                    c1 = cs[0];
                }
                let col = [c0[0] + (c1[0] - c0[0]) * w, c0[1] + (c1[1] - c0[1]) * w, c0[2] + (c1[2] - c0[2]) * w];
                s!("color", Val::V3(col));
            }
            "hsv" => {
                let c = self.get_v3(id, "color", u, v, visiting)?;
                let t = clamp01(self.get_f(id, "fac", u, v, visiting)?);
                let hue = self.get_f(id, "hue", u, v, visiting)?;
                let sat = self.get_f(id, "saturation", u, v, visiting)?;
                let val = self.get_f(id, "value", u, v, visiting)?;
                let mut h = [jmax(0.0, c[0]), jmax(0.0, c[1]), jmax(0.0, c[2])];
                L::rgb_to_hsv(&mut h);
                h[0] += hue - 0.5;
                h[1] = clamp01(h[1] * sat);
                h[2] = jmax(0.0, h[2] * val);
                L::hsv_to_rgb(&mut h);
                let mut col = [0.0; 3];
                for k in 0..3 {
                    col[k] = c[k] + (h[k] - c[k]) * t;
                }
                s!("color", Val::V3(col));
            }
            "brightcontrast" => {
                let c = self.get_v3(id, "color", u, v, visiting)?;
                let ct = self.get_f(id, "contrast", u, v, visiting)?;
                let bright = self.get_f(id, "bright", u, v, visiting)?;
                let a = 1.0 + ct;
                let b = bright - ct * 0.5;
                let mut col = [0.0; 3];
                for k in 0..3 {
                    col[k] = jmax(0.0, a * c[k] + b);
                }
                s!("color", Val::V3(col));
            }
            "invert" => {
                let c = self.get_v3(id, "color", u, v, visiting)?;
                let t = clamp01(self.get_f(id, "fac", u, v, visiting)?);
                let mut col = [0.0; 3];
                for k in 0..3 {
                    col[k] = c[k] + (1.0 - 2.0 * c[k]) * t;
                }
                s!("color", Val::V3(col));
            }
            "gamma" => {
                let c = self.get_v3(id, "color", u, v, visiting)?;
                let g = self.get_f(id, "gamma", u, v, visiting)?;
                let mut col = [0.0; 3];
                for k in 0..3 {
                    col[k] = if c[k] > 0.0 { c[k].jpow(g) } else { 0.0 };
                }
                s!("color", Val::V3(col));
            }
            "separate" => {
                let c = self.get_v3(id, "color", u, v, visiting)?;
                s!("r", Val::F(c[0]));
                s!("g", Val::F(c[1]));
                s!("b", Val::F(c[2]));
            }
            "combine" => {
                let r = self.get_f(id, "r", u, v, visiting)?;
                let g = self.get_f(id, "g", u, v, visiting)?;
                let b = self.get_f(id, "b", u, v, visiting)?;
                s!("color", Val::V3([r, g, b]));
            }
            "math" => {
                let a = self.get_f(id, "a", u, v, visiting)?;
                let b = self.get_f(id, "b", u, v, visiting)?;
                let c = self.get_f(id, "c", u, v, visiting)?;
                let r = math_js(&ps(p, "op"), a, b, c);
                s!("value", Val::F(if pb(p, "clamp") { clamp01(r) } else { r }));
            }
            "maprange" => {
                let value = self.get_f(id, "value", u, v, visiting)?;
                let d = pf(p, "from_max") - pf(p, "from_min");
                let t = if d != 0.0 { (value - pf(p, "from_min")) / d } else { 0.0 };
                let r = pf(p, "to_min") + (pf(p, "to_max") - pf(p, "to_min")) * (if pb(p, "clamp") { clamp01(t) } else { t });
                s!("value", Val::F(r));
            }
            "bump" => {
                let e = 1.0 / self.ctx.size;
                let sgn = if pb(p, "invert") { -1.0 } else { 1.0 };
                let tile = self.ctx.tile;
                let kx = (pf(p, "strength") * pf(p, "distance") * sgn) / ((2.0 * e) * tile[0]);
                let ky = (pf(p, "strength") * pf(p, "distance") * sgn) / ((2.0 * e) * tile[1]);
                let h1 = self.get_f(id, "height", u + e, v, visiting)?;
                let h2 = self.get_f(id, "height", u - e, v, visiting)?;
                let h3 = self.get_f(id, "height", u, v + e, visiting)?;
                let h4 = self.get_f(id, "height", u, v - e, visiting)?;
                let dx = (h1 - h2) * kx;
                let dy = (h3 - h4) * ky;
                let n = self.get_v3(id, "normal", u, v, visiting)?;
                let nz = jmax(1e-6, n[2]);
                let x = n[0] / nz - dx;
                let y = n[1] / nz - dy;
                let l = js::hypot3(x, y, 1.0);
                s!("normal", Val::V3([x / l, y / l, 1.0 / l]));
            }
            "normalmap" => {
                let c = self.get_v3(id, "color", u, v, visiting)?;
                let st = self.get_f(id, "strength", u, v, visiting)?;
                let sgn = if ps(p, "convention") == "directx" { -1.0 } else { 1.0 };
                let x = (2.0 * c[0] - 1.0) * st;
                let y = (2.0 * c[1] - 1.0) * st * sgn;
                let z = jmax(1e-6, 2.0 * c[2] - 1.0);
                let l = js::hypot3(x, y, z);
                s!("normal", Val::V3([x / l, y / l, z / l]));
            }
            _ => {}
        }
        Ok(outs.into_iter().map(|(k, val)| (k.to_string(), val)).collect())
    }
    fn dfs_cycle(&self, id: i64, visiting: &mut Vec<i64>, done: &mut Vec<i64>) -> Result<(), &'static str> {
        if done.contains(&id) {
            return Ok(());
        }
        if visiting.contains(&id) {
            return Err("cycle");
        }
        visiting.push(id);
        let inputs: Vec<InputDef> = self
            .node_by_id(id)
            .and_then(|n| n.get("type"))
            .and_then(|t| t.as_str())
            .and_then(node_type)
            .map(|t| t.inputs.clone())
            .unwrap_or_default();
        for i in &inputs {
            if let Some((src, _, _)) = self.link_source(id, i.id) {
                self.dfs_cycle(src, visiting, done)?;
            }
        }
        visiting.pop();
        done.push(id);
        Ok(())
    }

    /// The material output's input `id` at (u, v), converted to its own kind; None for an unknown input.
    pub fn input(&mut self, id: &str, u: f64, v: f64) -> Option<Val> {
        let out = self.output.clone()?;
        let oid = id_of_node(&out)?;
        let t = node_type("output")?;
        if !t.inputs.iter().any(|i| i.id == id) {
            return None;
        }
        let mut visiting = Vec::new();
        self.input_val(oid, id, u, v, &mut visiting).ok()
    }
    /// Is the output's input `id` fed by a link?
    pub fn linked(&self, id: &str) -> bool {
        match &self.output {
            Some(out) => match id_of_node(out) {
                Some(oid) => self.find_link(oid, id).is_some(),
                None => false,
            },
            None => false,
        }
    }
    /// The output node.
    pub fn output(&self) -> Option<&Value> {
        self.output.as_ref()
    }
}

/// `compileJS(graph, ctx)`: compile a material graph to an evaluator over the tile. Err("cycle") when a link loop is
/// reachable from the output (cleanGraph has already removed them).
pub fn compile_js(graph: &Value, ctx: CompileCtx) -> Result<Compiled, &'static str> {
    let nodes = graph.get("nodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let links = graph.get("links").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let output = nodes.iter().find(|n| n.get("type").and_then(|t| t.as_str()) == Some("output")).cloned();
    let c = Compiled { nodes, links, cache: HashMap::new(), ctx, output };
    if let Some(out) = &c.output
        && let Some(oid) = id_of_node(out)
        && let Some(t) = node_type("output")
    {
        let mut visiting = Vec::new();
        let mut done = Vec::new();
        for i in &t.inputs {
            if let Some((src, _, _)) = c.link_source(oid, i.id) {
                c.dfs_cycle(src, &mut visiting, &mut done)?;
            }
        }
    }
    Ok(c)
}
