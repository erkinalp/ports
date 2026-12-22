//! shading/compile-wgsl.js (0.7 MT.1; RENDER-SPEC § 6.6) — a material graph → a WGSL compute shader that bakes its layers
//! on the GPU. The same graph as compile-js.js, node by node (each node's `wgsl` beside its `js` in nodes.js), so the GPU's
//! bytes equal the reference's to within f32 rounding. Ported from `modelcraft-v0.14.0/app/shading/compile-wgsl.js`:
//! convert, literal, graphFunctions (the graph as WGSL functions, the output's input expressions), compileWGSL (bindings,
//! the layer packers q8/qn/pack4, the img texture_2d_array lookup, the 8 × 8 compute shader) and the `wgsl()` of every
//! node type of shading/nodes.js.

use serde_json::Value;

use crate::shading_bake::plan_bake;
use crate::shading_compile::const_value;
use crate::shading_graph::output_node;
use crate::shading_images::IMG_SIZE;
use crate::shading_lib::{WGSL_LIB, hex_linear, to_u32};
use crate::shading_nodes::{InputDef, clean_stops, node_type};

fn kind_type(kind: &str) -> &'static str {
    match kind {
        "f" => "f32",
        "v2" => "vec2f",
        _ => "vec3f",
    }
}
/// `String(x)` of a finite number as JS writes it (shortest round-trip; exponent form beyond JS's thresholds).
fn js_num_str(v: f64) -> String {
    if !v.is_finite() {
        return "NaN".to_string();
    }
    if v == 0.0 {
        return "0".to_string();
    }
    let a = v.abs();
    if a >= 1e21 || a < 1e-6 {
        let s = format!("{v:e}");
        if let Some((m, e)) = s.split_once('e') {
            let ei: i32 = e.parse().unwrap_or(0);
            return format!("{m}e{}{}", if ei >= 0 { "+" } else { "-" }, ei.abs());
        }
        return s;
    }
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") }
}
/// The WGSL f32 literal: `f(x)` in compile-wgsl.js and nodes.js.
fn f(x: f64) -> String {
    let v = if x.is_finite() { x } else { 0.0 };
    let s = js_num_str(v);
    if s.contains('.') || s.contains('e') { s } else { format!("{s}.0") }
}
fn v3(a: [f64; 3]) -> String {
    format!("vec3f({}, {}, {})", f(a[0]), f(a[1]), f(a[2]))
}
fn i32_str(x: f64) -> String {
    (to_u32(x) as i32).to_string()
}
fn u32_str(x: f64) -> String {
    to_u32(x).to_string()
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
fn wgsl_sstep(lo: &str, hi: &str, x: &str) -> String {
    format!("smooth1(clamp((({x}) - ({lo})) / (({hi}) - ({lo})), 0.0, 1.0))")
}
fn blend_wgsl(mode: &str) -> &'static str {
    match mode {
        "multiply" => "a * b",
        "add" => "a + b",
        "subtract" => "a - b",
        "screen" => "vec3f(1.0) - (vec3f(1.0) - a) * (vec3f(1.0) - b)",
        "overlay" => "select(vec3f(1.0) - 2.0 * (vec3f(1.0) - a) * (vec3f(1.0) - b), 2.0 * a * b, a < vec3f(0.5))",
        "darken" => "min(a, b)",
        "lighten" => "max(a, b)",
        "difference" => "abs(a - b)",
        _ => "b",
    }
}
fn math_wgsl(op: &str) -> &'static str {
    match op {
        "add" => "a + b",
        "subtract" => "a - b",
        "multiply" => "a * b",
        "divide" => "select(0.0, a / b, b != 0.0)",
        "power" => "select(0.0, pow(max(a, 1e-30), b), a > 0.0)",
        "minimum" => "min(a, b)",
        "maximum" => "max(a, b)",
        "absolute" => "abs(a)",
        "sqrt" => "select(0.0, sqrt(max(a, 0.0)), a > 0.0)",
        "sine" => "sin(a)",
        "cosine" => "cos(a)",
        "floor" => "floor(a)",
        "fract" => "a - floor(a)",
        "modulo" => "select(0.0, a - b * floor(a / b), b != 0.0)",
        "round" => "floor(a + 0.5)",
        "oneminus" => "1.0 - a",
        "greater" => "select(0.0, 1.0, a > b)",
        "less" => "select(0.0, 1.0, a < b)",
        "clamp" => "min(max(a, min(b, c)), max(b, c))",
        "mix" => "a + (b - a) * c",
        "smoothstep" => "select(select(0.0, 1.0, a >= b), smooth1(clamp((a - b) / (c - b), 0.0, 1.0)), c != b)",
        _ => "a",
    }
}
/// `convert(expr, from, to)`: an expression converted between socket kinds.
fn convert(expr: &str, from: &str, to: &str) -> String {
    if from == to || ((from == "c" || from == "v3") && (to == "c" || to == "v3")) {
        return expr.to_string();
    }
    if from == "f" {
        return if to == "v2" { format!("vec2f({expr})") } else { format!("vec3f({expr})") };
    }
    if to == "f" {
        return match from {
            "c" => format!("luminance({expr})"),
            "v3" => format!("avg3({expr})"),
            _ => format!("avg2({expr})"),
        };
    }
    if to == "v2" {
        return format!("({expr}).xy");
    }
    format!("vec3f({expr}, 0.0)")
}
/// `literal(input, value)`: an unlinked input's constant as a WGSL literal.
fn literal(inp: &InputDef, v: Option<&Value>) -> String {
    let c = const_value(inp, v);
    if inp.kind == "f" {
        return f(match c {
            crate::shading_compile::Val::F(x) => x,
            _ => c.as_f(),
        });
    }
    if inp.kind == "v2" {
        let a = c.as_v2();
        return format!("vec2f({}, {})", f(a[0]), f(a[1]));
    }
    let a = c.as_v3();
    format!("vec3f({}, {}, {})", f(a[0]), f(a[1]), f(a[2]))
}

fn node_id(n: &Value) -> Option<i64> {
    let x = n.get("id")?.as_f64()?;
    if x.is_finite() && x.fract() == 0.0 { Some(x as i64) } else { None }
}

/// A graph compiled to WGSL functions (`graphFunctions`): call `input` for the output's inputs, then read `code`.
pub struct GraphFns {
    graph: Value,
    by_id: Vec<Value>,
    size: f64,
    tile: [f64; 2],
    image_keys: Vec<String>,
    fns: Vec<String>,
    done: Vec<i64>,
}

impl GraphFns {
    fn find_link(&self, nid: i64, iid: &str) -> Option<&Value> {
        let links = self.graph.get("links").and_then(|v| v.as_array())?;
        links.iter().find(|l| match l.get("to").and_then(|v| v.as_array()) {
            Some(t) => {
                let id_ok = t.first().and_then(|v| v.as_f64()).is_some_and(|x| x == nid as f64);
                id_ok && t.get(1).and_then(|v| v.as_str()) == Some(iid)
            }
            None => false,
        })
    }
    fn image_layer(&self, key: &str) -> i32 {
        match self.image_keys.iter().position(|k| k == key) {
            Some(i) => i as i32,
            None => -1,
        }
    }
    fn input_expr(&mut self, n: &Value, inp: &InputDef, uv: &str) -> Option<String> {
        let nid = node_id(n)?;
        if let Some(l) = self.find_link(nid, inp.id).cloned() {
            let frm = l.get("from").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let src_id = frm.first().and_then(|v| v.as_f64()).filter(|x| x.is_finite() && x.fract() == 0.0).map(|x| x as i64);
            if let Some(src_id) = src_id
                && let Some(src) = self.by_id.iter().find(|x| node_id(x) == Some(src_id)).cloned()
            {
                let so = src
                    .get("type")
                    .and_then(|v| v.as_str())
                    .and_then(node_type)
                    .and_then(|st| st.outputs.iter().find(|o| Some(o.id) == frm.get(1).and_then(|v| v.as_str())).cloned());
                if let Some(so) = so {
                    self.emit(&src);
                    let expr = format!("n{}_{}({uv})", src_id, so.id);
                    return Some(convert(&expr, so.kind, inp.kind));
                }
            }
        }
        if inp.def == serde_json::json!("uv") {
            return Some(uv.to_string());
        }
        let val = n.get("values").and_then(|vs| vs.get(inp.id));
        Some(literal(inp, val))
    }
    fn in_expr(&mut self, n: &Value, id: &str, uv: &str) -> Result<String, &'static str> {
        let t = node_type(n.get("type").and_then(|v| v.as_str()).unwrap_or("")).ok_or("type")?;
        let inp = t.inputs.iter().find(|i| i.id == id).ok_or("input")?.clone();
        self.input_expr(n, &inp, uv).ok_or("input")
    }
    fn emit(&mut self, n: &Value) {
        let Some(id) = node_id(n) else { return };
        if self.done.contains(&id) {
            return;
        }
        self.done.push(id);
        let ty = n.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let Some(t) = node_type(&ty) else { return };
        let params = n.get("params").cloned().unwrap_or_else(|| serde_json::json!({}));
        let (pre, outs) = self.wgsl_of(n, &ty, &params);
        for o in &t.outputs {
            let expr = match &outs {
                Some(list) => list.iter().find(|(k, _)| *k == o.id).map(|(_, v)| v.clone()).unwrap_or_else(|| "0.0".to_string()),
                None => "0.0".to_string(),
            };
            self.fns.push(format!("fn n{}_{}(uv: vec2f) -> {} {{ {} return {}; }}", id, o.id, kind_type(o.kind), pre, expr));
        }
    }
    fn grid_wgsl(&self, rows: f64, cols: f64, offset: f64, p: &Value, uv: &str) -> String {
        let bw = self.tile[0] / cols;
        let bh = self.tile[1] / rows;
        let bevel = pf(p, "bevel");
        let bv = if bevel > 0.0 { format!("clamp(e / {}, 0.0, 1.0)", f(bevel)) } else { "inside".to_string() };
        format!(
            "let q = {uv}; let y = q.y * {}; let row = floor(y); let rw = wrapI(i32(row), {}); let x = q.x * {} + select(0.0, {}, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), {}); let e = min(min(x - col, 1.0 - (x - col)) * {}, min(y - row, 1.0 - (y - row)) * {}) - {}; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1({}); let rnd = hash01(cw, rw, {}u);",
            f(rows),
            i32_str(rows),
            f(cols),
            f(offset),
            i32_str(cols),
            f(bw),
            f(bh),
            f(pf(p, "gap") / 2.0),
            bv,
            u32_str(pf(p, "seed"))
        )
    }
    fn ramp_stops(p: &Value) -> (Vec<f64>, Vec<[f64; 3]>) {
        let st = clean_stops(p.get("stops"));
        let (mut ps_, mut cs) = (Vec::new(), Vec::new());
        if let Some(a) = st.as_array() {
            for s in a {
                ps_.push(s.get("p").and_then(|v| v.as_f64()).unwrap_or(0.0));
                cs.push(hex_linear(s.get("color").and_then(|v| v.as_str()).unwrap_or("#000000")));
            }
        }
        (ps_, cs)
    }

    /// The `wgsl(P, C)` of one node: `pre` and the expressions of its outputs (in the node's output order).
    fn wgsl_of(&mut self, n: &Value, ty: &str, p: &Value) -> (String, Option<Vec<(&'static str, String)>>) {
        macro_rules! ine {
            ($id:expr) => {
                self.in_expr(n, $id, "uv").unwrap_or_else(|_| "0.0".to_string())
            };
            ($id:expr, $uv:expr) => {
                self.in_expr(n, $id, $uv).unwrap_or_else(|_| "0.0".to_string())
            };
        }
        match ty {
            "output" => ("".to_string(), None),
            "texcoord" => {
                let base = format!(
                    "(uv * vec2f({}, {}) + vec2f({}, {}))",
                    f(pf(p, "repeat_u")),
                    f(pf(p, "repeat_v")),
                    f(pf(p, "offset_u")),
                    f(pf(p, "offset_v"))
                );
                let rot = match ps(p, "rotate").as_str() {
                    "90" => "vec2f(-q.y, q.x)",
                    "180" => "-q",
                    "270" => "vec2f(q.y, -q.x)",
                    _ => "q",
                };
                (format!("let q = {base};"), Some(vec![("uv", rot.to_string())]))
            }
            "value" => ("".to_string(), Some(vec![("value", f(pf(p, "value")))])),
            "rgb" => ("".to_string(), Some(vec![("color", v3(hex_linear(&ps(p, "color"))))])),
            "image" => {
                let l = self.image_layer(&ps(p, "image"));
                if l < 0 {
                    return ("".to_string(), Some(vec![("color", "vec3f(0.5)".to_string()), ("alpha", "1.0".to_string())]));
                }
                let uv = ine!("uv");
                let dec = ps(p, "space") == "color";
                let pre = format!("let t = img({l}, {uv});");
                let col = if dec { "srgbDecode3(t.xyz)".to_string() } else { "t.xyz".to_string() };
                (pre, Some(vec![("color", col), ("alpha", "t.w".to_string())]))
            }
            "library" => {
                let mat = ps(p, "material");
                let la = self.image_layer(&format!("lib:{mat}:albedo"));
                let lb = self.image_layer(&format!("lib:{mat}:data"));
                let uv = ine!("uv");
                let mut pre = format!("let q = {uv};");
                if la >= 0 {
                    pre.push_str(&format!("let ta = img({la}, q);"));
                }
                if lb >= 0 {
                    pre.push_str(&format!("let tb = img({lb}, q);"));
                }
                (
                    pre,
                    Some(vec![
                        ("color", if la >= 0 { "srgbDecode3(ta.xyz)".to_string() } else { "vec3f(0.5)".to_string() }),
                        ("roughness", if lb >= 0 { "tb.y".to_string() } else { "0.5".to_string() }),
                        ("height", if lb >= 0 { "tb.x".to_string() } else { "0.5".to_string() }),
                    ]),
                )
            }
            "checker" => {
                let uv = ine!("uv");
                let pre = format!("let q = floor({uv} * {}); let k = f32((i32(q.x) + i32(q.y)) & 1);", f(pf(p, "scale")));
                let c1 = ine!("color1");
                let c2 = ine!("color2");
                (pre, Some(vec![("fac", "k".to_string()), ("color", format!("select({c1}, {c2}, k > 0.5)"))]))
            }
            "noise" => {
                let uv = ine!("uv");
                let scale = pf(p, "scale");
                let pre = format!("let x = {uv} * {};", f(scale));
                let a =
                    format!("x.x, x.y, {}, {}, {}, {}", i32_str(scale), i32_str(scale), i32_str(pf(p, "detail")), f(pf(p, "roughness")));
                let sd = u32_str(pf(p, "seed"));
                let c1 = u32_str(pf(p, "seed") + 7919.0);
                let c2 = u32_str(pf(p, "seed") + 15881.0);
                (
                    pre,
                    Some(vec![
                        ("fac", format!("fbm({a}, {sd}u)")),
                        ("color", format!("vec3f(fbm({a}, {sd}u), fbm({a}, {c1}u), fbm({a}, {c2}u))")),
                    ]),
                )
            }
            "voronoi" => {
                let uv = ine!("uv");
                let scale = pf(p, "scale");
                let sd = u32_str(pf(p, "seed"));
                let man = if ps(p, "metric") == "manhattan" { "true" } else { "false" };
                let pre = format!(
                    "let x = {uv} * {}; let r = voronoi(x.x, x.y, {}, {}, {}, {sd}u, {man}); let cx = i32(r.z); let cy = i32(r.w);",
                    f(scale),
                    i32_str(scale),
                    i32_str(scale),
                    f(pf(p, "randomness"))
                );
                let s2 = u32_str(pf(p, "seed") + 2.0);
                let s3 = u32_str(pf(p, "seed") + 3.0);
                let s4 = u32_str(pf(p, "seed") + 4.0);
                (
                    pre,
                    Some(vec![
                        ("distance", "r.x".to_string()),
                        ("edge", "r.y - r.x".to_string()),
                        ("color", format!("vec3f(hash01(cx, cy, {s2}u), hash01(cx, cy, {s3}u), hash01(cx, cy, {s4}u))")),
                    ]),
                )
            }
            "wave" => {
                let uv = ine!("uv");
                let dir = ps(p, "direction");
                let t = if dir == "up" {
                    "q.y"
                } else if dir == "diagonal" {
                    "(q.x + q.y)"
                } else {
                    "q.x"
                };
                let dist = pf(p, "distortion");
                let d = if dist > 0.0 {
                    format!(
                        " + {} * (fbm(q.x * 4.0, q.y * 4.0, 4, 4, {}, 0.5, {}u) - 0.5)",
                        f(dist),
                        i32_str(pf(p, "detail")),
                        u32_str(pf(p, "seed"))
                    )
                } else {
                    "".to_string()
                };
                let idx = match ps(p, "profile").as_str() {
                    "sine" => 0,
                    "saw" => 1,
                    "triangle" => 2,
                    _ => -1,
                };
                let pre = format!("let q = {uv}; let w = waveProfile({} * {t}{d}, {idx});", f(pf(p, "bands")));
                (pre, Some(vec![("fac", "w".to_string()), ("color", "vec3f(w)".to_string())]))
            }
            "brick" => {
                let uv = ine!("uv");
                let pre = self.grid_wgsl(pf(p, "rows"), pf(p, "columns"), pf(p, "offset"), p, &uv);
                let m = ine!("mortar");
                let c1 = ine!("color1");
                let c2 = ine!("color2");
                (
                    pre,
                    Some(vec![
                        ("color", format!("select({m}, mix({c1}, {c2}, rnd), e > 0.0)")),
                        ("fac", "inside".to_string()),
                        ("height", "hgt".to_string()),
                        ("id", "rnd".to_string()),
                    ]),
                )
            }
            "tiles" => {
                let uv = ine!("uv");
                let pre = self.grid_wgsl(pf(p, "up"), pf(p, "across"), 0.0, p, &uv);
                let g = ine!("grout");
                let c = ine!("color");
                (
                    pre,
                    Some(vec![
                        ("color", format!("select({g}, {c} * (1.0 - {} * rnd), e > 0.0)", f(pf(p, "variation")))),
                        ("fac", "inside".to_string()),
                        ("height", "hgt".to_string()),
                        ("id", "rnd".to_string()),
                    ]),
                )
            }
            "wood" => {
                let uv = ine!("uv");
                let sd = u32_str(pf(p, "seed"));
                let sd5 = u32_str(pf(p, "seed") + 5.0);
                let pre = format!(
                    "let q = {uv}; let r = q.y * {} + {} * (fbm(q.x * 2.0, q.y * 4.0, 2, 4, 3, 0.5, {sd}u) - 0.5); let fr = r - floor(r); let ring = pow(max(1.0 - abs(2.0 * fr - 1.0), 0.0), {}); let t = clamp(ring + {} * (fbm(q.x * 48.0, q.y * 3.0, 48, 3, 3, 0.5, {sd5}u) - 0.5) * 2.0, 0.0, 1.0);",
                    f(pf(p, "rings")),
                    f(pf(p, "distortion") * 4.0),
                    f(pf(p, "sharpness")),
                    f(pf(p, "grain"))
                );
                let light = ine!("light");
                let dark = ine!("dark");
                (pre, Some(vec![("color", format!("mix({light}, {dark}, t)")), ("fac", "t".to_string())]))
            }
            "marble" => {
                let uv = ine!("uv");
                let sd = u32_str(pf(p, "seed"));
                let pre = format!(
                    "let q = {uv}; let ph = (q.x + q.y) * {} + {} * (fbm(q.x * 4.0, q.y * 4.0, 4, 4, {}, 0.5, {sd}u) - 0.5); let t = pow(max(1.0 - abs(sin(3.141592653589793 * ph)), 0.0), {});",
                    f(pf(p, "bands")),
                    f(pf(p, "turbulence")),
                    i32_str(pf(p, "detail")),
                    f(pf(p, "sharpness"))
                );
                let c = ine!("color");
                let v = ine!("vein");
                (pre, Some(vec![("color", format!("mix({c}, {v}, t)")), ("fac", "t".to_string())]))
            }
            "gradient" => {
                let uv = ine!("uv");
                let e = match ps(p, "kind").as_str() {
                    "vertical" => "clamp(q.y, 0.0, 1.0)",
                    "diagonal" => "clamp((q.x + q.y) / 2.0, 0.0, 1.0)",
                    "quadratic" => "clamp(q.x, 0.0, 1.0) * clamp(q.x, 0.0, 1.0)",
                    "radial" => "atan2(q.y - 0.5, q.x - 0.5) / 6.283185307179586 + 0.5",
                    "spherical" => "max(0.0, 1.0 - 2.0 * length(q - vec2f(0.5)))",
                    _ => "clamp(q.x, 0.0, 1.0)",
                };
                (format!("let q = {uv}; let t = {e};"), Some(vec![("fac", "t".to_string()), ("color", "vec3f(t)".to_string())]))
            }
            "wear" => {
                let uv = ine!("uv");
                let lc = self.image_layer(&ps(p, "curvature"));
                let lo = self.image_layer(&ps(p, "occlusion"));
                let sd = u32_str(pf(p, "seed"));
                let breakup = pf(p, "breakup");
                let n = format!(
                    "fbm(q.x * {}, q.y * {}, {}, {}, 4, 0.5, {sd}u) - 0.5",
                    f(breakup),
                    f(breakup),
                    i32_str(breakup),
                    i32_str(breakup)
                );
                let cu = if lc >= 0 { format!("img({lc}, q).x") } else { "0.5".to_string() };
                let ao = if lo >= 0 { format!("img({lo}, q).x") } else { "1.0".to_string() };
                let edges = pf(p, "edges");
                let grime = pf(p, "grime");
                let w = if lc >= 0 {
                    wgsl_sstep(&f(1.0 - edges), &f(1.1 - edges), "clamp((cu - 0.5) * 2.0 + nn * 0.3, 0.0, 1.0)")
                } else {
                    "0.0".to_string()
                };
                let g = if lc >= 0 || lo >= 0 {
                    wgsl_sstep(&f(1.0 - grime), &f(1.1 - grime), "clamp(((1.0 - ao) + (0.5 - cu) * 2.0) * 0.5 + nn * 0.3, 0.0, 1.0)")
                } else {
                    "0.0".to_string()
                };
                let mut pre = format!("let q = {uv}; let cu = {cu}; let ao = {ao}; let nn = {n};");
                pre.push_str(&format!(" let w = {w};"));
                pre.push_str(&format!(" let g = {g};"));
                let c = ine!("color");
                let d = ine!("dirt");
                pre.push_str(&format!(" let x = mix({c}, {d}, g);"));
                let worn = ine!("worn");
                (pre, Some(vec![("color", format!("mix(x, {worn}, w)")), ("wear", "w".to_string()), ("grime", "g".to_string())]))
            }
            "mix" => {
                let mode = ps(p, "mode");
                let fac = ine!("fac");
                let r_expr = format!("mix(a, {}, clamp({fac}, 0.0, 1.0))", blend_wgsl(&mode));
                let a = ine!("a");
                let b = ine!("b");
                let pre = format!("let a = {a}; let b = {b};");
                let col = if pb(p, "clamp") { format!("clamp({r_expr}, vec3f(0.0), vec3f(1.0))") } else { r_expr };
                (pre, Some(vec![("color", col)]))
            }
            "ramp" => {
                let (ps_, cs) = Self::ramp_stops(p);
                let n_st = cs.len();
                let interp = ps(p, "interpolation");
                let fac = ine!("fac");
                let mut pre = format!("let t = clamp({fac}, 0.0, 1.0); var c = {};", v3(cs[0]));
                for i in 0..n_st {
                    if i + 1 < n_st && interp != "constant" {
                        let span = ps_[i + 1] - ps_[i];
                        let w = if span > 0.0 { format!("(t - {}) / {}", f(ps_[i]), f(span)) } else { "0.0".to_string() };
                        let ww = if interp == "smooth" { format!("smooth1({w})") } else { w };
                        pre.push_str(&format!(" if (t >= {}) {{ c = mix({}, {}, {ww}); }}", f(ps_[i]), v3(cs[i]), v3(cs[i + 1])));
                    } else {
                        pre.push_str(&format!(" if (t >= {}) {{ c = {}; }}", f(ps_[i]), v3(cs[i])));
                    }
                }
                (pre, Some(vec![("color", "c".to_string())]))
            }
            "hsv" => {
                let c = ine!("color");
                let hue = ine!("hue");
                let sat = ine!("saturation");
                let val = ine!("value");
                let pre = format!(
                    "let c = {c}; var h = rgbToHsv(max(c, vec3f(0.0))); h = vec3f(h.x + {hue} - 0.5, clamp(h.y * {sat}, 0.0, 1.0), max(0.0, h.z * {val}));"
                );
                let fac = ine!("fac");
                (pre, Some(vec![("color", format!("mix(c, hsvToRgb(h), clamp({fac}, 0.0, 1.0))"))]))
            }
            "brightcontrast" => {
                let ct = ine!("contrast");
                let c = ine!("color");
                let bright = ine!("bright");
                (
                    format!("let ct = {ct};"),
                    Some(vec![("color", format!("max(vec3f(0.0), (1.0 + ct) * {c} + vec3f({bright} - ct * 0.5))"))]),
                )
            }
            "invert" => {
                let c = ine!("color");
                let fac = ine!("fac");
                (format!("let c = {c};"), Some(vec![("color", format!("mix(c, vec3f(1.0) - c, clamp({fac}, 0.0, 1.0))"))]))
            }
            "gamma" => {
                let c = ine!("color");
                let g = ine!("gamma");
                (
                    format!("let c = {c}; let g = {g};"),
                    Some(vec![("color", "select(vec3f(0.0), pow(max(c, vec3f(1e-30)), vec3f(g)), c > vec3f(0.0))".to_string())]),
                )
            }
            "separate" => {
                let c = ine!("color");
                (format!("let c = {c};"), Some(vec![("r", "c.x".to_string()), ("g", "c.y".to_string()), ("b", "c.z".to_string())]))
            }
            "combine" => {
                let r = ine!("r");
                let g = ine!("g");
                let b = ine!("b");
                ("".to_string(), Some(vec![("color", format!("vec3f({r}, {g}, {b})"))]))
            }
            "math" => {
                let a = ine!("a");
                let b = ine!("b");
                let c = ine!("c");
                let r = math_wgsl(&ps(p, "op"));
                let pre = format!("let a = {a}; let b = {b}; let c = {c};");
                let val = if pb(p, "clamp") { format!("clamp({r}, 0.0, 1.0)") } else { r.to_string() };
                (pre, Some(vec![("value", val)]))
            }
            "maprange" => {
                let d = pf(p, "from_max") - pf(p, "from_min");
                let t = if d != 0.0 { format!("({} - {}) / {}", ine!("value"), f(pf(p, "from_min")), f(d)) } else { "0.0".to_string() };
                let t = if pb(p, "clamp") { format!("clamp({t}, 0.0, 1.0)") } else { t };
                (
                    format!("let t = {t};"),
                    Some(vec![("value", format!("{} + {} * t", f(pf(p, "to_min")), f(pf(p, "to_max") - pf(p, "to_min"))))]),
                )
            }
            "bump" => {
                let e = 1.0 / self.size;
                let sgn = if pb(p, "invert") { -1.0 } else { 1.0 };
                let kx = (pf(p, "strength") * pf(p, "distance") * sgn) / ((2.0 * e) * self.tile[0]);
                let ky = (pf(p, "strength") * pf(p, "distance") * sgn) / ((2.0 * e) * self.tile[1]);
                let h1 = ine!("height", &format!("uv + vec2f({}, 0.0)", f(e)));
                let h2 = ine!("height", &format!("uv - vec2f({}, 0.0)", f(e)));
                let h3 = ine!("height", &format!("uv + vec2f(0.0, {})", f(e)));
                let h4 = ine!("height", &format!("uv - vec2f(0.0, {})", f(e)));
                let nrm = ine!("normal");
                let pre = format!(
                    "let dx = ({h1} - {h2}) * {}; let dy = ({h3} - {h4}) * {}; let n = {nrm}; let nz = max(1e-6, n.z);",
                    f(kx),
                    f(ky)
                );
                (pre, Some(vec![("normal", "normalize(vec3f(n.x / nz - dx, n.y / nz - dy, 1.0))".to_string())]))
            }
            "normalmap" => {
                let c = ine!("color");
                let st = ine!("strength");
                let sgn = if ps(p, "convention") == "directx" { "-1.0" } else { "1.0" };
                (
                    format!("let c = {c}; let s = {st};"),
                    Some(vec![(
                        "normal",
                        format!("normalize(vec3f((2.0 * c.x - 1.0) * s, (2.0 * c.y - 1.0) * s * {sgn}, max(1e-6, 2.0 * c.z - 1.0)))"),
                    )]),
                )
            }
            _ => ("".to_string(), None),
        }
    }

    /// `input(id, uv)`: the output's input `id` as a WGSL expression (emitting the functions it needs).
    pub fn input(&mut self, id: &str, uv: Option<&str>) -> Option<String> {
        let out = output_node(&self.graph)?.clone();
        let t = node_type("output")?;
        let inp = t.inputs.iter().find(|i| i.id == id)?.clone();
        self.input_expr(&out, &inp, uv.unwrap_or("uv"))
    }
    /// `code`: the functions emitted so far, joined by newlines.
    pub fn code(&self) -> String {
        self.fns.join("\n")
    }
}

/// `graphFunctions(graph, {size, tile, imageKeys})`: the graph as WGSL functions; call `input`, then read `code`.
pub fn graph_functions(graph: &Value, size: f64, tile: [f64; 2], image_keys: &[String]) -> GraphFns {
    let nodes = graph.get("nodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    GraphFns { graph: graph.clone(), by_id: nodes, size, tile, image_keys: image_keys.to_vec(), fns: Vec::new(), done: Vec::new() }
}

/// The compiled shader, its bake plan and the binding numbers.
pub struct WgslCompiled {
    pub code: String,
    pub plan: crate::shading_bake::PlanBake,
    pub bindings: serde_json::Map<String, Value>,
}

/// `compileWGSL(graph, {size, tile, imageKeys})`: the compute shader that bakes the layers the plan needs.
pub fn compile_wgsl(graph: &Value, size: f64, tile: Option<[f64; 2]>, image_keys: &[String]) -> Result<WgslCompiled, &'static str> {
    let out = output_node(graph).cloned().ok_or("noout")?;
    let plan = plan_bake(graph);
    let p = out.get("params").cloned().unwrap_or_else(|| serde_json::json!({}));
    let tile = tile.unwrap_or([pf(&p, "width"), pf(&p, "height")]);
    let mut g = graph_functions(graph, size, tile, image_keys);
    let mut b = serde_json::Map::new();
    let mut decl: Vec<String> = Vec::new();
    let mut k = 0i64;
    if !image_keys.is_empty() {
        b.insert("images".to_string(), serde_json::json!(k));
        decl.push(format!("@group(0) @binding({k}) var IMGS: texture_2d_array<f32>;"));
        k += 1;
    }
    for l in ["base", "data", "emit"] {
        if plan.need(l) {
            b.insert(l.to_string(), serde_json::json!(k));
            decl.push(format!("@group(0) @binding({k}) var<storage, read_write> OUT_{}: array<u32>;", l.to_uppercase()));
            k += 1;
        }
    }
    if plan.need_height {
        b.insert("height".to_string(), serde_json::json!(k));
        decl.push(format!("@group(0) @binding({k}) var<storage, read_write> OUT_HEIGHT: array<f32>;"));
    }
    let mut body: Vec<String> = Vec::new();
    if plan.need_base {
        let bc = g.input("base_color", None).ok_or("input")?;
        let sr = g.input("specular_roughness", None).ok_or("input")?;
        body.push(format!(
            "{{ let c = {bc}; OUT_BASE[o] = pack4(q8(srgbEncode(c.x)), q8(srgbEncode(c.y)), q8(srgbEncode(c.z)), q8({sr})); }}"
        ));
    }
    if plan.need_data {
        let nrm = g.input("normal", None).ok_or("input")?;
        let bm = g.input("base_metalness", None).ok_or("input")?;
        let go = g.input("geometry_opacity", None).ok_or("input")?;
        body.push(format!(
            "{{ let n = {nrm}; let l = length(n); let m = select(n, n / l, l > 0.0); OUT_DATA[o] = pack4(qn(m.x), qn(m.y), q8({bm}), q8({go})); }}"
        ));
    }
    if plan.need_emit {
        let ec = g.input("emission_color", None).ok_or("input")?;
        body.push(format!("{{ let c = {ec}; OUT_EMIT[o] = pack4(q8(srgbEncode(c.x)), q8(srgbEncode(c.y)), q8(srgbEncode(c.z)), 255u); }}"));
    }
    if plan.need_height {
        let dh = g.input("displacement", None).ok_or("input")?;
        body.push(format!("OUT_HEIGHT[o] = {dh};"));
    }
    let img_fn = if image_keys.is_empty() {
        String::new()
    } else {
        format!(
            "fn img(layer: i32, uv: vec2f) -> vec4f {{\n  let S = {IMG_SIZE};\n  let fx = (uv.x - floor(uv.x)) * f32(S) - 0.5; let fy = (uv.y - floor(uv.y)) * f32(S) - 0.5;\n  let x0 = floor(fx); let y0 = floor(fy); let tx = fx - x0; let ty = fy - y0;\n  let ix = i32(x0); let iy = i32(y0);\n  let xa = wrapI(ix, S); let xb = wrapI(ix + 1, S); let ya = wrapI(iy, S); let yb = wrapI(iy + 1, S);\n  let a = textureLoad(IMGS, vec2i(xa, ya), layer, 0); let bb = textureLoad(IMGS, vec2i(xb, ya), layer, 0);\n  let c = textureLoad(IMGS, vec2i(xa, yb), layer, 0); let d = textureLoad(IMGS, vec2i(xb, yb), layer, 0);\n  return a * ((1.0 - tx) * (1.0 - ty)) + bb * (tx * (1.0 - ty)) + c * ((1.0 - tx) * ty) + d * (tx * ty);\n}}"
        )
    };
    let su = js_num_str(size);
    let fs = f(size);
    let main_fn = format!(
        "@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) g: vec3u) {{\n  if (g.x >= {su}u || g.y >= {su}u) {{ return; }}\n  let uv = (vec2f(g.xy) + vec2f(0.5)) / {fs};\n  let o = g.y * {su}u + g.x;\n  {}\n}}",
        body.join("\n  ")
    );
    let code = [
        decl.join("\n"),
        WGSL_LIB.to_string(),
        "fn avg3(v: vec3f) -> f32 { return (v.x + v.y + v.z) / 3.0; }".to_string(),
        "fn avg2(v: vec2f) -> f32 { return (v.x + v.y) / 2.0; }".to_string(),
        "fn q8(x: f32) -> u32 { if (!(x > 0.0)) { return 0u; } if (x >= 1.0) { return 255u; } return u32(floor(x * 255.0 + 0.5)); }"
            .to_string(),
        "fn qn(x: f32) -> u32 { return u32(clamp(floor(127.0 * x + 128.5), 0.0, 255.0)); }".to_string(),
        "fn pack4(a: u32, b: u32, c: u32, d: u32) -> u32 { return a | (b << 8u) | (c << 16u) | (d << 24u); }".to_string(),
        img_fn,
        g.code(),
        main_fn,
    ]
    .join("\n");
    Ok(WgslCompiled { code, plan, bindings: b })
}
