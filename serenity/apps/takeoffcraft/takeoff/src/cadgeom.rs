//! `cadgeom.js` — the drawing's own geometry as takeoff geometry (TakeoffCraft 0.7 TD.4). DOM-free.
//!
//!   collect_geometry(set, sheet_index) → { items, skipped: { type: n }, clipped, truncated }
//!   hit_test(items, p, tol) · in_window(items, a, b)
//!   marks_for(items, 'linear' | 'area') → { list: [{ pts, holes }], skipped: { … }, approx }
//!   totals(items, 'linear' | 'area') → { len, area }
//!
//! Lines, arcs, circles, polylines (bulges kept), closed hatches (their loops, holes kept) and 2D solids on the layers the
//! sheet shows, placed on the sheet (a layout shows model space through its viewports: an object is taken by the first
//! viewport that contains all of it, so nothing is measured twice). Lengths and areas then come out of the takeoff's own
//! exact arithmetic ([`crate::geom`]: r·|θ|, circular segments), not out of a flattened picture. What is only
//! approximated — an ellipse, a spline, a hatch whose boundary is made of edges — is flagged `approx` (chords of 1° and
//! finer: error well under 0.1 %) and the page says so. Not taken, and listed: 3D polylines, meshes, regions and solids,
//! text, blocks (those are counted, not measured).
//!
//! The plain JSON `set` shape (the JS `set.cad` fields this module reads, Maps as objects/arrays):
//!   cad.model         the drawing model (`cc-io-dwg`'s readDwg / read_dxf_model shape: blocks, layouts, entities)
//!   cad.sheets[i]     { index, key, name, kind: 'model' | 'paper', toPage: [a,b,c,d,e,f],
//!                       viewports: [{ m: [a,b,c,d,e,f], rect: {x0,y0,x1,y1}, frozen: [handle…] }], … }
//!   cad.layers        the compiled drawing's layers [{ name, on, plot }] (layerShown's layerByName)
//!   cad.layerHandles  { layer name: handle } (from model.tables.layers)
//!   cad.layerOverride { layer name: true | false } (the layer panel's choice)
//! (cadset.js's `buildSet` fills these; the later `cadset.rs` will build the same shape.)

use crate::geom::{self, P};
use crate::jv;
use crate::jsmath::{atan2, cos, sin, tan};
use cc_io_dwg::compile;
use cc_io_dwg::value::V as DwgV;
use cc_m3d::js::hypot2;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const LIMITS: f64 = 200_000.0;
const TAU: f64 = core::f64::consts::TAU;
/// A safety stop for a hostile ellipse sweep (JS itself would loop for the same value): 1440 points per full turn.
const MAX_ELLIPSE_PTS: f64 = 1_000_000.0;

// The JS `SKIP_NAMES` set holds exactly these fourteen; POINT_CLOUD is not in cadgeom.js (it is in cadcount.js).
const SKIP: [&str; 14] = [
    "INSERT", "MINSERT", "VIEWPORT", "ATTDEF", "ATTRIB", "SEQEND", "TEXT", "MTEXT", "POINT", "MULTILEADER", "LEADER", "IMAGE", "XLINE", "RAY",
];

fn get<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    v.and_then(Value::as_object).and_then(|o| o.get(k))
}
fn arr<'a>(v: Option<&'a Value>, k: &str) -> &'a [Value] {
    get(v, k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}
fn fin(v: Option<&Value>) -> Option<f64> {
    jv::finite(v)
}
fn num(v: Option<&Value>) -> f64 {
    jv::num(v).unwrap_or(f64::NAN)
}
fn is_pt(v: Option<&Value>) -> Option<(f64, f64)> {
    let o = v?.as_object()?;
    let x = fin(o.get("x"))?;
    let y = fin(o.get("y"))?;
    Some((x, y))
}
fn mat6(v: Option<&Value>) -> [f64; 6] {
    let a = v.and_then(Value::as_array);
    let at = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN);
    [at(0), at(1), at(2), at(3), at(4), at(5)]
}
fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

/// A shape in the entity's own coordinates: points (with bulges), holes and the approximation flag.
#[derive(Clone, Debug)]
struct Shape {
    pts: Vec<P>,
    closed: bool,
    approx: bool,
    holes: Vec<Vec<P>>,
}
impl Shape {
    fn plain(pts: Vec<P>, closed: bool) -> Self {
        Shape { pts, closed, approx: false, holes: Vec::new() }
    }
}

fn bulge_of(v: &Value) -> f64 {
    fin(v.as_object().and_then(|o| o.get("bulge"))).filter(|b| *b != 0.0).unwrap_or(0.0)
}
fn pt_of(v: &Value) -> Option<P> {
    let (x, y) = is_pt(Some(v))?;
    Some(P { x, y, b: bulge_of(v) })
}

/// `bulgeVs(vs, closed)`: the finite vertices with their bulges kept (a zero bulge is no bulge).
fn bulge_vs(vertices: &[Value], closed: bool) -> Shape {
    let pts: Vec<P> = vertices.iter().filter_map(pt_of).collect();
    Shape::plain(pts, closed)
}

fn to_dwg_obj(v: &Value) -> cc_io_dwg::Obj {
    match cc_io_dwg::w_js::from_json(v, 0) {
        DwgV::Obj(o) => o,
        _ => cc_io_dwg::Obj::new(),
    }
}

/// `shapeOf(e)`: one entity → its shape in the entity's own coordinates, or None.
fn shape_of(e: &Value) -> Option<Shape> {
    let eo = e.as_object()?;
    let ty = eo.get("type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "LINE" => {
            let (sx, sy) = is_pt(eo.get("start"))?;
            let (ex, ey) = is_pt(eo.get("end"))?;
            Some(Shape::plain(vec![P::new(sx, sy), P::new(ex, ey)], false))
        }
        "ARC" => {
            let (cx, cy) = is_pt(eo.get("center"))?;
            let r = fin(eo.get("radius")).filter(|r| *r > 0.0)?;
            let a = fin(eo.get("startAngle"))?;
            let b = fin(eo.get("endAngle"))?;
            let mut sweep = b - a;
            if sweep <= 0.0 {
                let n = (-sweep / TAU).floor() + 1.0;
                if n <= 10_000.0 {
                    let mut k = 0.0;
                    while sweep <= 0.0 && k <= 10_000.0 {
                        sweep += TAU;
                        k += 1.0;
                    }
                } else {
                    sweep += n * TAU;
                }
            }
            let bulge = tan(sweep / 4.0);
            let p0 = P::arc(cx + r * cos(a), cy + r * sin(a), bulge);
            let p1 = P::new(cx + r * cos(b), cy + r * sin(b));
            Some(Shape::plain(vec![p0, p1], false))
        }
        "CIRCLE" => {
            let (x, y) = is_pt(eo.get("center"))?;
            let r = fin(eo.get("radius")).filter(|r| *r > 0.0)?;
            Some(Shape::plain(vec![P::arc(x + r, y, 1.0), P::arc(x - r, y, 1.0)], true))
        }
        "LWPOLYLINE" => {
            let s = bulge_vs(arr(Some(e), "vertices"), truthy(eo.get("closed")));
            (s.pts.len() >= 2).then_some(s)
        }
        "POLYLINE_2D" => {
            let verts: Vec<Value> = arr(Some(e), "vertices").iter().filter(|v| !(js_i32(get(Some(v), "flags")) & 16 != 0)).cloned().collect();
            let s = bulge_vs(&verts, truthy(eo.get("closed")));
            if s.pts.len() < 2 {
                return None;
            }
            let curve = if truthy(eo.get("curveType")) { jv::to_number(eo.get("curveType")) } else { 0.0 };
            let approx = (js_i32(eo.get("flags")) & 6) != 0 || curve > 4.0;
            Some(Shape { approx, ..s })
        }
        "ELLIPSE" => {
            let (cx, cy) = is_pt(eo.get("center"))?;
            let (mx, my) = is_pt(eo.get("majorAxis"))?;
            let ratio = fin(eo.get("ratio")).filter(|r| *r > 0.0)?;
            let s0 = fin(eo.get("startParam")).unwrap_or(0.0);
            let s1 = fin(eo.get("endParam")).unwrap_or(TAU);
            let mut sweep = s1 - s0;
            if sweep <= 0.0 {
                let n = (-sweep / TAU).floor() + 1.0;
                if n <= 10_000.0 {
                    let mut k = 0.0;
                    while sweep <= 0.0 && k <= 10_000.0 {
                        sweep += TAU;
                        k += 1.0;
                    }
                } else {
                    sweep += n * TAU;
                }
            }
            let full = (sweep - TAU).abs() < 1e-9;
            let n = (1440.0 * sweep / TAU).ceil().max(24.0).min(MAX_ELLIPSE_PTS);
            let len = hypot2(mx, my);
            let rot = atan2(my, mx);
            let (cr, sr) = (cos(rot), sin(rot));
            let mut pts = Vec::new();
            let count = if full { n } else { n + 1.0 };
            let mut i = 0.0;
            while i < count {
                let t = s0 + sweep * i / n;
                let x = len * cos(t);
                let y = len * ratio * sin(t);
                pts.push(P::new(cx + x * cr - y * sr, cy + x * sr + y * cr));
                i += 1.0;
            }
            Some(Shape { pts, closed: full, approx: true, holes: Vec::new() })
        }
        "SPLINE" => {
            let eo2 = to_dwg_obj(e);
            let flat = compile::spline_points(&eo2);
            let mut pts = Vec::new();
            let mut i = 0usize;
            while i + 1 < flat.len() {
                if let (Some(x), Some(y)) = (flat.get(i).copied().filter(|x| x.is_finite()), flat.get(i + 1).copied().filter(|y| y.is_finite())) {
                    pts.push(P::new(x, y));
                }
                i += 2;
            }
            if pts.len() < 2 {
                return None;
            }
            let closed = (js_i32(eo.get("flags")) & 1) != 0 || truthy(eo.get("closed"));
            Some(Shape { pts, closed, approx: true, holes: Vec::new() })
        }
        "SOLID" | "TRACE" => {
            let p: Vec<(f64, f64)> = arr(Some(e), "points").iter().filter_map(|v| is_pt(Some(v))).collect();
            if p.len() < 3 {
                return None;
            }
            let q: Vec<(f64, f64)> = if p.len() > 3 {
                // DXF order 1, 2, 4, 3 is the outline
                [p.first().copied(), p.get(1).copied(), p.get(3).copied(), p.get(2).copied()].into_iter().flatten().collect()
            } else {
                p.iter().take(3).copied().collect()
            };
            Some(Shape::plain(q.into_iter().map(|(x, y)| P::new(x, y)).collect(), true))
        }
        _ => None,
    }
}

/// JS `x | 0` for `x & mask` (ToInt32 of the value, absent/NaN/Infinity → 0).
fn js_i32(v: Option<&Value>) -> i32 {
    cc_io_dwg::util::to_i32(jv::to_number(v))
}

/// `hatchShapes(e)`: a hatch → area shapes (outer loops, each with the loops inside it as holes).
fn hatch_shapes(e: &Value) -> Vec<Shape> {
    struct Loop {
        pts: Vec<P>,
        approx: bool,
        area: f64,
    }
    let mut loops: Vec<Loop> = Vec::new();
    for lp in arr(Some(e), "loops") {
        let poly = get(Some(lp), "polyline");
        if truthy(poly) {
            let verts = arr(poly, "vertices");
            let pts: Vec<P> = verts.iter().filter_map(pt_of).collect();
            if pts.len() >= 2 {
                loops.push(Loop { pts, approx: false, area: 0.0 });
            }
        } else {
            let tmp = json!({ "loops": [lp] });
            let obj = to_dwg_obj(&tmp);
            for ring in compile::hatch_rings(&obj) {
                let mut pts = Vec::new();
                let mut i = 0usize;
                while i + 1 < ring.len() {
                    if let (Some(x), Some(y)) = (ring.get(i).copied(), ring.get(i + 1).copied()) {
                        pts.push(P::new(x, y));
                    }
                    i += 2;
                }
                if pts.len() >= 3 {
                    loops.push(Loop { pts, approx: true, area: 0.0 });
                }
            }
        }
    }
    for l in &mut loops {
        l.area = geom::signed_area(&l.pts).abs();
    }
    // JS Array.prototype.sort is stable: the larger area first, earlier loop first on a tie.
    loops.sort_by(|a, b| b.area.partial_cmp(&a.area).unwrap_or(core::cmp::Ordering::Equal));
    let first_pt = |l: &Loop| -> P {
        geom::flatten(&l.pts, true).first().copied().unwrap_or_else(|| l.pts.first().copied().unwrap_or_default())
    };
    let n = loops.len();
    let mut depth: Vec<usize> = Vec::with_capacity(n);
    for i in 0..n {
        let Some(l) = loops.get(i) else { continue };
        let p = first_pt(l);
        let d = loops
            .iter()
            .take(i)
            .filter(|o| l.area < o.area && geom::point_in_polygon(&p, &o.pts))
            .count();
        depth.push(d);
    }
    let mut out = Vec::new();
    for i in 0..n {
        let Some(l) = loops.get(i) else { continue };
        let di = depth.get(i).copied().unwrap_or(0);
        if di % 2 != 0 {
            continue;
        }
        let mut holes: Vec<Vec<P>> = Vec::new();
        let mut hole_approx = false;
        for j in 0..n {
            let Some(h) = loops.get(j) else { continue };
            if depth.get(j).copied().unwrap_or(0) != di + 1 {
                continue;
            }
            if !geom::point_in_polygon(&first_pt(h), &l.pts) {
                continue;
            }
            holes.push(h.pts.clone());
            hole_approx = hole_approx || h.approx;
        }
        out.push(Shape { pts: l.pts.clone(), closed: true, approx: l.approx || hole_approx, holes });
    }
    out
}

/// `layerShown(cad, name)`: the layer panel's choice first, else the file (on and plot !== false).
fn layer_shown(cad: &Value, name: &str) -> bool {
    if let Some(ov) = get(Some(cad), "layerOverride").and_then(Value::as_object) {
        if let Some(v) = ov.get(name) {
            return truthy(Some(v));
        }
    }
    if let Some(layers) = get(Some(cad), "layers").and_then(Value::as_array) {
        if let Some(l) = layers.iter().rev().find(|l| get(Some(l), "name").and_then(Value::as_str) == Some(name)) {
            let on = truthy(get(Some(l), "on"));
            let plot = !matches!(get(Some(l), "plot"), Some(Value::Bool(false)));
            return on && plot;
        }
    }
    true
}

fn layer_handles(cad: &Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Some(m) = get(Some(cad), "layerHandles").and_then(Value::as_object) {
        for (k, v) in m {
            out.insert(k.clone(), jv::to_string(Some(v)));
        }
    }
    out
}

struct VpCtx {
    frozen: HashSet<String>,
    page_rect: [f64; 4],
}

struct Collector<'a> {
    cad: &'a Value,
    handles: HashMap<String, String>,
    cap_items: f64,
    items: Vec<Value>,
    skipped: Map<String, Value>,
    clipped: f64,
    truncated: bool,
}

impl<'a> Collector<'a> {
    fn skip(&mut self, name: &str) {
        let n = self.skipped.get(name).and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
        self.skipped.insert(name.to_string(), jv::n(n));
    }

    fn take(&mut self, entities: &[&'a Value], t: &[f64; 6], vp: Option<&VpCtx>, on_taken: &mut dyn FnMut(&'a Value)) {
        let det = t[0] * t[3] - t[1] * t[2];
        for e in entities {
            let Some(eo) = e.as_object() else { continue };
            if truthy(eo.get("invisible")) {
                continue;
            }
            if self.items.len() as f64 >= self.cap_items {
                self.truncated = true;
                return;
            }
            let ty = eo.get("type").and_then(Value::as_str).unwrap_or("");
            if SKIP.contains(&ty) {
                continue;
            }
            let layer = match eo.get("layer") {
                Some(v) if truthy(Some(v)) => jv::to_string(Some(v)),
                _ => "0".to_string(),
            };
            if !layer_shown(self.cad, &layer) {
                continue;
            }
            if let Some(vp) = vp {
                if !vp.frozen.is_empty() {
                    if let Some(h) = self.handles.get(&layer) {
                        if !h.is_empty() && vp.frozen.contains(h) {
                            continue;
                        }
                    }
                }
            }
            let mirror = match get(eo.get("extrusion"), "z").and_then(|v| jv::finite(Some(v))) {
                Some(z) if z < -0.5 => -1.0,
                _ => 1.0,
            };
            let shapes: Vec<Shape> = if ty == "HATCH" {
                hatch_shapes(e)
            } else {
                shape_of(e).into_iter().collect()
            };
            if shapes.is_empty() {
                let excluded = ty.starts_with("DIMENSION")
                    || ty.starts_with("ACAD_TABLE")
                    || ty.starts_with("ARC_DIMENSION")
                    || ty.starts_with("LARGE_RADIAL");
                if !excluded {
                    let name = if ty == "UNKNOWN" {
                        let dxf = eo.get("dxfName");
                        let cls = eo.get("className");
                        if truthy(dxf) {
                            jv::to_string(dxf)
                        } else if truthy(cls) {
                            jv::to_string(cls)
                        } else {
                            "UNKNOWN".to_string()
                        }
                    } else if eo.contains_key("type") {
                        ty.to_string()
                    } else {
                        "undefined".to_string()
                    };
                    self.skip(&name);
                }
                continue;
            }
            for s in shapes {
                let flip = if det * mirror < 0.0 { -1.0 } else { 1.0 };
                let tp = |p: &P| -> P {
                    let b = if p.has_b() { p.b * flip } else { 0.0 };
                    P { x: t[0] * mirror * p.x + t[2] * p.y + t[4], y: t[1] * mirror * p.x + t[3] * p.y + t[5], b }
                };
                let pts: Vec<P> = s.pts.iter().map(tp).collect();
                let holes: Vec<Vec<P>> = s.holes.iter().map(|h| h.iter().map(tp).collect()).collect();
                let bb = geom::bounds(&geom::flatten(&pts, s.closed));
                if let Some(vp) = vp {
                    if !(bb.min_x >= vp.page_rect[0] - 1e-6
                        && bb.max_x <= vp.page_rect[2] + 1e-6
                        && bb.min_y >= vp.page_rect[1] - 1e-6
                        && bb.max_y <= vp.page_rect[3] + 1e-6)
                    {
                        self.clipped += 1.0;
                        continue;
                    }
                }
                on_taken(e);
                let handle = eo.get("handle").filter(|h| truthy(Some(h))).cloned().unwrap_or_else(|| Value::String(String::new()));
                let label = {
                    let mut l = ty.to_string();
                    if truthy(eo.get("handle")) {
                        l.push(' ');
                        l.push_str(&jv::to_string(eo.get("handle")));
                    }
                    l
                };
                let item = json!({
                    "id": self.items.len() as f64,
                    "handle": handle,
                    "type": ty,
                    "layer": layer,
                    "closed": s.closed,
                    "pts": pts.iter().map(pt_json).collect::<Vec<Value>>(),
                    "holes": Value::Array(holes.iter().map(|h| Value::Array(h.iter().map(pt_json).collect())).collect()),
                    "approx": s.approx,
                    "bbox": { "minX": jv::n(bb.min_x), "minY": jv::n(bb.min_y), "maxX": jv::n(bb.max_x), "maxY": jv::n(bb.max_y) },
                    "label": label,
                });
                self.items.push(item);
            }
        }
    }
}

fn pt_json(p: &P) -> Value {
    let mut m = Map::new();
    m.insert("x".to_string(), jv::n(p.x));
    m.insert("y".to_string(), jv::n(p.y));
    if p.has_b() {
        m.insert("b".to_string(), jv::n(p.b));
    }
    Value::Object(m)
}

/// `spaceEntities(model, sheet)`: the entities of model space, or of the layout's own block.
fn space_entities<'a>(model: &'a Value, kind: &str, key: &str) -> Vec<&'a Value> {
    let blocks = arr(Some(model), "blocks");
    if kind == "model" {
        for b in blocks {
            if let Some(name) = get(Some(b), "name").and_then(Value::as_str) {
                if name.eq_ignore_ascii_case("*model_space") {
                    return arr(Some(b), "entities").iter().collect();
                }
            }
        }
        return Vec::new();
    }
    let k = key.strip_prefix("layout:").unwrap_or(key);
    let layouts = arr(Some(model), "layouts");
    let want = Value::String(k.to_string());
    let lay = layouts.iter().find(|l| get(Some(l), "handle") == Some(&want));
    if let Some(lay) = lay {
        let block = get(Some(lay), "block");
        if let Some(block) = block {
            for b in blocks {
                if get(Some(b), "record") == Some(block) {
                    return arr(Some(b), "entities").iter().collect();
                }
            }
        }
    }
    Vec::new()
}

/// `collectGeometry(set, sheetIndex, { limits })`: every measurable object the sheet shows.
pub fn collect_geometry(set: &Value, sheet_index: usize) -> Value {
    collect_geometry_limits(set, sheet_index, None)
}

/// `collectGeometry` with explicit `{ items }` limits (the JS merges `{...LIMITS, ...limits}`).
pub fn collect_geometry_limits(set: &Value, sheet_index: usize, limits: Option<&Value>) -> Value {
    let cad = get(Some(set), "cad").cloned().unwrap_or(Value::Null);
    let cap_items = match limits.and_then(Value::as_object).and_then(|o| o.get("items")) {
        Some(v) => jv::to_number(Some(v)),
        None => LIMITS,
    };
    let mut c = Collector {
        cad: &cad,
        handles: layer_handles(&cad),
        cap_items,
        items: Vec::new(),
        skipped: Map::new(),
        clipped: 0.0,
        truncated: false,
    };
    let sheets = arr(Some(&cad), "sheets");
    let Some(sheet) = sheets.get(sheet_index) else {
        return json!({ "items": c.items, "skipped": Value::Object(c.skipped), "clipped": jv::n(c.clipped), "truncated": c.truncated });
    };
    let model = match get(Some(&cad), "model") {
        Some(m) => m.clone(),
        None => Value::Null,
    };
    let kind = get(Some(sheet), "kind").and_then(Value::as_str).unwrap_or("");
    let key = get(Some(sheet), "key").and_then(Value::as_str).unwrap_or("");
    let t0 = mat6(get(Some(sheet), "toPage"));
    if kind == "model" {
        let entities = space_entities(&model, "model", "");
        let mut none = |_: &Value| {};
        c.take(&entities, &t0, None, &mut none);
    } else {
        let own = space_entities(&model, kind, key);
        let mut none = |_: &Value| {};
        c.take(&own, &t0, None, &mut none);
        let model_entities = space_entities(&model, "model", "");
        let mut taken: HashSet<*const Value> = HashSet::new();
        for v in arr(Some(sheet), "viewports") {
            let vm = mat6(get(Some(v), "m"));
            let rect = get(Some(v), "rect");
            let rx0 = num(get(rect, "x0"));
            let ry0 = num(get(rect, "y0"));
            let rx1 = num(get(rect, "x1"));
            let ry1 = num(get(rect, "y1"));
            let page_rect = [t0[0] * rx0 + t0[4], t0[3] * ry0 + t0[5], t0[0] * rx1 + t0[4], t0[3] * ry1 + t0[5]];
            let frozen: HashSet<String> = arr(Some(v), "frozen").iter().map(|h| jv::to_string(Some(h))).collect();
            let vp = VpCtx { frozen, page_rect };
            let list: Vec<&Value> = model_entities.iter().copied().filter(|e| !taken.contains(&core::ptr::from_ref(*e))).collect();
            let mut on_taken = |e: &Value| {
                taken.insert(core::ptr::from_ref(e));
            };
            c.take(&list, &vm, Some(&vp), &mut on_taken);
        }
    }
    json!({ "items": c.items, "skipped": Value::Object(c.skipped), "clipped": jv::n(c.clipped), "truncated": c.truncated })
}

fn holes_of(it: &Value) -> Vec<Vec<P>> {
    it.get("holes").and_then(Value::as_array).map(|hs| hs.iter().map(|h| pts_of_slice(Some(h))).collect()).unwrap_or_default()
}

/// The item nearest to `p` within `tol` page units, else the smallest closed item that contains it.
pub fn hit_test(items: &[Value], p: &Value, tol: f64) -> Value {
    let px = num(get(Some(p), "x"));
    let py = num(get(Some(p), "y"));
    let point = P::new(px, py);
    let mut best: Option<&Value> = None;
    let mut bd = tol;
    for it in items {
        let b = it.get("bbox");
        let (min_x, min_y, max_x, max_y) = (num(get(b, "minX")), num(get(b, "minY")), num(get(b, "maxX")), num(get(b, "maxY")));
        if px < min_x - tol || px > max_x + tol || py < min_y - tol || py > max_y + tol {
            continue;
        }
        let d = geom::dist_to_path(&point, &pts_of_slice(it.get("pts")), truthy(it.get("closed")));
        if d <= bd {
            bd = d;
            best = Some(it);
        }
    }
    if let Some(b) = best {
        return b.clone();
    }
    let mut inside: Option<&Value> = None;
    let mut ia = f64::INFINITY;
    for it in items {
        if !truthy(it.get("closed")) {
            continue;
        }
        let b = it.get("bbox");
        let (min_x, min_y, max_x, max_y) = (num(get(b, "minX")), num(get(b, "minY")), num(get(b, "maxX")), num(get(b, "maxY")));
        if px < min_x || px > max_x || py < min_y || py > max_y {
            continue;
        }
        let pts = pts_of_slice(it.get("pts"));
        let holes = holes_of(it);
        if geom::point_in_polygon(&point, &pts) && !holes.iter().any(|h| geom::point_in_polygon(&point, h)) {
            let a = (max_x - min_x) * (max_y - min_y);
            if a < ia {
                ia = a;
                inside = Some(it);
            }
        }
    }
    inside.cloned().unwrap_or(Value::Null)
}

fn pts_of_slice(v: Option<&Value>) -> Vec<P> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let (x, y) = is_pt(Some(p))?;
                    let b = fin(get(Some(p), "b")).unwrap_or(0.0);
                    Some(P { x, y, b })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Items whose whole box lies inside the window a–b.
pub fn in_window(items: &[Value], a: &Value, b: &Value) -> Vec<Value> {
    let ax = num(get(Some(a), "x"));
    let ay = num(get(Some(a), "y"));
    let bx = num(get(Some(b), "x"));
    let by = num(get(Some(b), "y"));
    let x0 = ax.min(bx);
    let x1 = ax.max(bx);
    let y0 = ay.min(by);
    let y1 = ay.max(by);
    items
        .iter()
        .filter(|it| {
            let b = it.get("bbox");
            let min_x = num(get(b, "minX"));
            let min_y = num(get(b, "minY"));
            let max_x = num(get(b, "maxX"));
            let max_y = num(get(b, "maxY"));
            min_x >= x0 && max_x <= x1 && min_y >= y0 && max_y <= y1
        })
        .cloned()
        .collect()
}

/// The marks a linear or an area item takes from `items`.
pub fn marks_for(items: &[Value], kind: &str) -> Value {
    let mut list: Vec<Value> = Vec::new();
    let (mut open, mut hatch) = (0.0f64, 0.0f64);
    let mut approx = 0.0f64;
    for it in items {
        let closed = truthy(it.get("closed"));
        if kind == "area" {
            if !closed {
                open += 1.0;
                continue;
            }
            let pts = it.get("pts").cloned().unwrap_or_else(|| Value::Array(Vec::new()));
            let holes = it.get("holes").cloned().unwrap_or_else(|| Value::Array(Vec::new()));
            list.push(json!({ "pts": pts, "holes": holes }));
        } else {
            if it.get("type").and_then(Value::as_str) == Some("HATCH") {
                hatch += 1.0;
                continue;
            }
            let mut pts: Vec<Value> = it.get("pts").and_then(Value::as_array).cloned().unwrap_or_default();
            if closed {
                if let Some(first) = pts.first().cloned() {
                    let x = get(Some(&first), "x").cloned().unwrap_or(Value::Null);
                    let y = get(Some(&first), "y").cloned().unwrap_or(Value::Null);
                    pts.push(json!({ "x": x, "y": y }));
                }
            }
            list.push(json!({ "pts": Value::Array(pts), "holes": [] }));
        }
        if truthy(it.get("approx")) {
            approx += 1.0;
        }
    }
    json!({ "list": list, "skipped": { "open": jv::n(open), "hatch": jv::n(hatch) }, "approx": jv::n(approx) })
}

/// Lengths and areas of what is offered, in page units (the caller applies the sheet's scale).
pub fn totals(items: &[Value], kind: &str) -> Value {
    let mut len = 0.0f64;
    let mut area = 0.0f64;
    for it in items {
        let closed = truthy(it.get("closed"));
        if kind == "area" {
            if closed {
                let pts = pts_of_slice(it.get("pts"));
                let holes = holes_of(it);
                let gross = geom::polygon_area(&pts);
                let ded: Vec<Value> = holes.iter().map(|h| jv::n(geom::polygon_area(h))).collect();
                let m = crate::rules::measure(&jv::n(gross), &Value::Array(ded));
                area += m.get("net").and_then(Value::as_f64).unwrap_or(f64::NAN);
            }
        } else if it.get("type").and_then(Value::as_str) != Some("HATCH") {
            let pts = pts_of_slice(it.get("pts"));
            len += if closed { geom::perimeter(&pts) } else { geom::polyline_length(&pts) };
        }
    }
    json!({ "len": jv::n(len), "area": jv::n(area) })
}
