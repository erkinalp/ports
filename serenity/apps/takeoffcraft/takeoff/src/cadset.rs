//! `cadset.js` — a DWG / DXF drawing as a set of sheets (TakeoffCraft 0.7 TD.1, TD.2). The pure parts: the file kind
//! (`sniff`), the readers, `open_cad` (bytes → the set record: `hash`, `name`, `size`, `pages`, `cad`), the sheets
//! (Model first, then every layout in tab order), their scales (TD.2), the layers a sheet shows (`layer_shown`), linked
//! drawings (`match_xrefs`, `with_xrefs`), where an object sits on a sheet (`place_ref`, `sheet_refs`, `to_drawing`) and
//! the drawing's own linework for snapping (`cad_linework`).
//!
//! The set is plain JSON (the shape cadgeom.rs documents): `cad.model` (the read model), `cad.drawing` (the compiled
//! drawing, `cc-io-dwg`'s `compileDrawing` serialised), `cad.sheets` with `toPage`, `viewports` (`m`, `rect`, `frozen`)
//! and `scale`, `cad.layers`, `cad.layerHandles`, `cad.layerOverride`. What is not ported: the browser's `CadPage`
//! (getViewport / render on a canvas / getTextContent) and its `draw` — there is no DOM canvas here; the PDF export of a
//! drawing is beyond this module.
//!
//! Sheet geometry. Page user space is y-up like a PDF's (info.transform flips it for the screen).
//!   layout sheet  paper units → points (72 per inch), origin at the paper's lower left corner
//!   model sheet   drawing units × k (the longest side is about SIZE points), plus a PAD margin
//! Scale (TD.2): ftPerUnit = real feet per page unit. A layout takes it from its biggest viewport (paper units per model
//! unit) and the drawing's INSUNITS; a model sheet from INSUNITS and k. No usable units = no scale ("No scale" in the
//! app), never zero.
//!
//! Drawing content is untrusted: size caps, a file that is neither DWG nor ASCII DXF is refused with a reason, a reader
//! that fails becomes an error message, never a half-open sheet.

#![allow(clippy::arithmetic_side_effects)]

use crate::cadcount::{Index, drawing_units};
use crate::cadmarks::{Place, place_ref as place_ref_handles, vp_matrix};
use crate::i18n::{self, F};
use crate::jv;
use crate::snap::Linework;
use cc_io_dwg::compile::compile_drawing;
use cc_io_dwg::value::V as DwgV;
use cc_io_dwg::{ReadOpts, read_dwg};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub const LIMIT_DWG_BYTES: f64 = 300e6;
pub const LIMIT_DXF_BYTES: f64 = 200e6;
pub const LIMIT_SPACES: f64 = 200.0;
const SIZE: f64 = 2000.0;
const PAD: f64 = 24.0;
const PT_IN: f64 = 72.0;
const PT_MM: f64 = 72.0 / 25.4;

type M6 = [f64; 6];

fn get<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    v.and_then(Value::as_object).and_then(|o| o.get(k))
}
fn arr<'a>(v: Option<&'a Value>, k: &str) -> &'a [Value] {
    get(v, k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}
fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}
fn fin(v: Option<&Value>) -> Option<f64> {
    jv::finite(v)
}
fn num(v: Option<&Value>) -> f64 {
    jv::num(v).unwrap_or(f64::NAN)
}
fn mul(a: &M6, b: &M6) -> M6 {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}
fn mat6(v: Option<&Value>) -> M6 {
    let a = v.and_then(Value::as_array);
    let at = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN);
    [at(0), at(1), at(2), at(3), at(4), at(5)]
}
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}
fn compact_ws(s: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for c in s.chars() {
        if jv::is_space(c) {
            pending = true;
        } else {
            if pending && !out.is_empty() {
                out.push(' ');
            }
            pending = false;
            out.push(c);
        }
    }
    out
}
fn slice16(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
fn word_at(s: &str, word: &str) -> bool {
    let b = s.as_bytes();
    let w = word.as_bytes();
    if w.is_empty() || b.len() < w.len() {
        return false;
    }
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0usize;
    while i + w.len() <= b.len() {
        if b.get(i..i + w.len()) == Some(w) {
            let before = i == 0 || !is_word(b.get(i.saturating_sub(1)).copied().unwrap_or(0));
            let after = i + w.len() == b.len() || !is_word(b.get(i + w.len()).copied().unwrap_or(0));
            if before && after {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Is the file name a DWG or DXF (the app's `CAD_RE`)?
pub fn is_cad_name(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".dwg") || l.ends_with(".dxf")
}

/// What the bytes are: `"dwg"` | `"dxf"` | `"binary-dxf"` | None. The extension is a hint only.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 6 && bytes[0] == 0x41 && bytes[1] == 0x43 && bytes[2] == 0x31 {
        return Some("dwg"); // "AC10…" / "AC1.."
    }
    let head = latin1(&bytes[..bytes.len().min(22)]);
    if head.starts_with("AutoCAD Binary DXF") {
        return Some("binary-dxf");
    }
    let text = latin1(&bytes[..bytes.len().min(4096)]);
    if dxf_head(&text) && (word_at(&text, "SECTION") || word_at(&text, "HEADER") || word_at(&text, "ENTITIES")) {
        return Some("dxf");
    }
    None
}
/// `^\s*(0|999)\s*\r?\n` over the latin1 text.
fn dxf_head(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = 0usize;
    while i < b.len() && jv::is_space(char::from(b[i])) {
        i += 1;
    }
    let digits = if b.get(i..i + 3) == Some(b"999") {
        i += 3;
        3
    } else if b.get(i) == Some(&b'0') {
        i += 1;
        1
    } else {
        return false;
    };
    let _ = digits;
    // \s* then \r?\n: the contiguous whitespace run after the digits must contain a line break
    if i >= b.len() || !jv::is_space(char::from(b[i])) {
        return false;
    }
    let mut j = i;
    let mut has_break = false;
    while j < b.len() && jv::is_space(char::from(b[j])) {
        if b[j] == b'\n' || b[j] == b'\r' {
            has_break = true;
        }
        j += 1;
    }
    has_break
}

fn obj_to_value(o: &cc_io_dwg::Obj) -> Value {
    let mut s = String::new();
    o.write_json(&mut s);
    serde_json::from_str(&s).unwrap_or(Value::Null)
}
fn value_to_obj(v: &Value) -> cc_io_dwg::Obj {
    match cc_io_dwg::w_js::from_json(v, 0) {
        DwgV::Obj(o) => o,
        _ => cc_io_dwg::Obj::new(),
    }
}

/// The readers the page hands over: `{ dwg(bytes) → model, dxf(bytes) → model }`.
pub trait Readers {
    fn dwg(&self, bytes: &[u8]) -> Result<Value, String>;
    fn dxf(&self, bytes: &[u8]) -> Result<Value, String>;
}

/// The plain readers over the workspace DWG/DXF reader (`cc-io-dwg`): `read_dwg`, `decode_dxf_bytes` + `read_dxf_model`.
pub struct DefaultReaders;
impl Readers for DefaultReaders {
    fn dwg(&self, bytes: &[u8]) -> Result<Value, String> {
        let obj = read_dwg(bytes, &ReadOpts::default());
        Ok(obj_to_value(&obj))
    }
    fn dxf(&self, bytes: &[u8]) -> Result<Value, String> {
        let text = cc_io_dwg::dxf_model::decode_dxf_bytes(bytes);
        let obj = cc_io_dwg::dxf_model::read_dxf_model(&text);
        Ok(obj_to_value(&obj))
    }
}

/// The drawing's length unit in words (the language file's), or '' when it has none.
pub fn unit_label(units: &Value) -> String {
    let name = get(Some(units), "name").and_then(Value::as_str).unwrap_or("");
    if name.is_empty() { String::new() } else { i18n::t(&format!("cad.unit.{name}")) }
}

/// Is this layer shown on the sheets (drawn, and counted without asking)? The layer panel's choice first, else the
/// file: off and frozen layers are hidden, and a layer that never plots (DEFPOINTS, viewport frames) is not drawn.
pub fn layer_shown(cad: &Value, name: &str) -> bool {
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

fn layer_handles(model: &Value) -> Value {
    let mut m = Map::new();
    for l in arr(get(Some(model), "tables"), "layers") {
        let Some(name) = get(Some(l), "name").and_then(Value::as_str) else { continue };
        let handle = match get(Some(l), "handle") {
            Some(v) if truthy(Some(v)) => jv::to_string(Some(v)),
            _ => String::new(),
        };
        m.insert(name.to_string(), Value::String(handle));
    }
    Value::Object(m)
}

fn paper_units_mm(sp: &Value) -> bool {
    get(Some(sp), "paperUnit").and_then(Value::as_str) == Some("mm")
}

fn sheet_scale(sheet: &Value, units: &Value) -> (Value, Option<String>, Option<bool>) {
    let ft = match get(Some(units), "feetPerUnit").and_then(Value::as_f64) {
        Some(f) if f != 0.0 && !f.is_nan() => f,
        _ => {
            let code = jv::num(get(Some(units), "code")).unwrap_or(f64::NAN);
            let note = if code == 0.0 { "nounits" } else { "badunits" };
            return (Value::Null, Some(note.to_string()), None);
        }
    };
    let kind = get(Some(sheet), "kind").and_then(Value::as_str).unwrap_or("");
    if kind == "model" {
        let k = num(get(Some(sheet), "k"));
        let f = ft / k;
        let label = i18n::tf("cad.scale.units", &[("units", F::S(unit_label(units)))]);
        return (json!({ "method": "drawing", "ftPerUnit": jv::n(f), "preset": Value::Null, "label": label }), None, None);
    }
    let vps = arr(Some(sheet), "viewports");
    if vps.is_empty() {
        return (Value::Null, Some("noviewport".to_string()), None);
    }
    // the biggest viewport sets the sheet's scale; a sheet with viewports at other scales says so
    let mut vs: Vec<&Value> = vps.iter().collect();
    vs.sort_by(|a, b| {
        let aa = num(get(Some(a), "w")) * num(get(Some(a), "h"));
        let bb = num(get(Some(b), "w")) * num(get(Some(b), "h"));
        bb.partial_cmp(&aa).unwrap_or(core::cmp::Ordering::Equal)
    });
    let Some(biggest) = vs.first().copied() else { return (Value::Null, Some("noviewport".to_string()), None) };
    let s = num(get(Some(biggest), "h")) / num(get(Some(biggest), "viewHeight"));
    if !s.is_finite() || s <= 0.0 {
        return (Value::Null, Some("noviewport".to_string()), None);
    }
    let pt_u = num(get(Some(sheet), "ptU"));
    let f = (1.0 / pt_u) / s * ft;
    let mixed = vps.iter().any(|v| {
        let r = num(get(Some(v), "h")) / num(get(Some(v), "viewHeight")) / s;
        (r - 1.0).abs() > 0.01
    });
    (
        json!({ "method": "drawing", "ftPerUnit": jv::n(f), "preset": Value::Null, "label": "", "viewportScale": jv::n(s) }),
        None,
        Some(mixed),
    )
}

fn make_sheet(sp: &Value, units: &Value, index: usize) -> (Value, Value) {
    let kind = get(Some(sp), "kind").and_then(Value::as_str).unwrap_or("");
    let key = jv::to_string(get(Some(sp), "key"));
    let name = jv::to_string(get(Some(sp), "name"));
    let to_page: M6;
    let width: f64;
    let height: f64;
    let unit_field: (&'static str, f64);
    let mut viewports: Vec<Value> = Vec::new();
    if kind == "paper" {
        let pt_u = if paper_units_mm(sp) { PT_MM } else { PT_IN };
        let b = get(Some(sp), "bounds");
        let ok_b = b.is_some_and(|b| {
            fin(get(Some(b), "minX")).is_some()
                && fin(get(Some(b), "maxX")).is_some_and(|mx| fin(get(Some(b), "minX")).is_some_and(|mn| mx > mn))
        });
        let paper = get(Some(sp), "paper").filter(|p| truthy(Some(p))).cloned();
        let r = match paper {
            Some(p) => p,
            None => {
                if ok_b {
                    b.cloned().unwrap_or_else(|| json!({ "minX": 0, "minY": 0, "maxX": 36, "maxY": 24 }))
                } else {
                    json!({ "minX": 0, "minY": 0, "maxX": 36, "maxY": 24 })
                }
            }
        };
        let rminx = num(get(Some(&r), "minX"));
        let rminy = num(get(Some(&r), "minY"));
        let rmaxx = num(get(Some(&r), "maxX"));
        let rmaxy = num(get(Some(&r), "maxY"));
        width = ((rmaxx - rminx) * pt_u).max(1.0);
        height = ((rmaxy - rminy) * pt_u).max(1.0);
        to_page = [pt_u, 0.0, 0.0, pt_u, -rminx * pt_u, -rminy * pt_u];
        unit_field = ("ptU", pt_u);
        for v in arr(Some(sp), "viewports") {
            let fields = ["cx", "cy", "w", "h", "vx", "vy", "viewHeight"];
            let all_fin = fields.iter().all(|k| fin(get(Some(v), k)).is_some());
            let vh = num(get(Some(v), "viewHeight"));
            if !all_fin || !(vh > 0.0) {
                continue;
            }
            let Some(mut vo) = v.as_object().cloned() else { continue };
            let m = mul(&to_page, &vp_matrix(v));
            vo.insert("m".into(), Value::Array(m.iter().map(|x| jv::n(*x)).collect()));
            let cx = num(get(Some(v), "cx"));
            let cy = num(get(Some(v), "cy"));
            let w = num(get(Some(v), "w"));
            let h = num(get(Some(v), "h"));
            vo.insert(
                "rect".into(),
                json!({ "x0": jv::n(cx - w / 2.0), "y0": jv::n(cy - h / 2.0), "x1": jv::n(cx + w / 2.0), "y1": jv::n(cy + h / 2.0) }),
            );
            viewports.push(Value::Object(vo));
        }
    } else {
        let b = get(Some(sp), "bounds");
        let ok = b.is_some_and(|b| {
            fin(get(Some(b), "minX")).is_some()
                && fin(get(Some(b), "maxX")).is_some()
                && fin(get(Some(b), "minX")).zip(fin(get(Some(b), "maxX"))).is_some_and(|(mn, mx)| mx >= mn)
        });
        let mut bx = if ok { b.cloned().unwrap_or(Value::Null) } else { json!({ "minX": 0, "minY": 0, "maxX": 100, "maxY": 100 }) };
        let ok2 = fin(get(Some(&bx), "minX")).is_some()
            && fin(get(Some(&bx), "maxX")).is_some()
            && fin(get(Some(&bx), "maxY")).is_some()
            && fin(get(Some(&bx), "minX")).zip(fin(get(Some(&bx), "maxX"))).is_some_and(|(mn, mx)| mx >= mn)
            && fin(get(Some(&bx), "minY")).zip(fin(get(Some(&bx), "maxY"))).is_some_and(|(mn, mx)| mx >= mn);
        if !ok2 {
            bx = json!({ "minX": 0, "minY": 0, "maxX": 100, "maxY": 100 });
        }
        let minx = num(get(Some(&bx), "minX"));
        let miny = num(get(Some(&bx), "minY"));
        let maxx = num(get(Some(&bx), "maxX"));
        let maxy = num(get(Some(&bx), "maxY"));
        let ext = (maxx - minx).max(maxy - miny).max(1e-9);
        let k = SIZE / ext;
        to_page = [k, 0.0, 0.0, k, -minx * k + PAD, -miny * k + PAD];
        width = (maxx - minx) * k + PAD * 2.0;
        height = (maxy - miny) * k + PAD * 2.0;
        unit_field = ("k", k);
    }
    let mut sheet = Map::new();
    sheet.insert("index".into(), json!(index));
    sheet.insert("key".into(), Value::String(key.clone()));
    sheet.insert("name".into(), Value::String(name.clone()));
    sheet.insert("kind".into(), Value::String(kind.to_string()));
    sheet.insert("toPage".into(), Value::Array(to_page.iter().map(|x| jv::n(*x)).collect()));
    sheet.insert("width".into(), jv::n(width));
    sheet.insert("height".into(), jv::n(height));
    sheet.insert(unit_field.0.into(), jv::n(unit_field.1));
    sheet.insert("viewports".into(), Value::Array(viewports));
    let sv = Value::Object(sheet.clone());
    let (scale, note, mixed) = sheet_scale(&sv, units);
    sheet.insert("scale".into(), scale);
    sheet.insert("note".into(), Value::String(note.unwrap_or_default()));
    sheet.insert(
        "mixed".into(),
        match mixed {
            Some(b) => Value::Bool(b),
            None => Value::Null,
        },
    );
    let label = if kind == "model" { if name.is_empty() { "Model".to_string() } else { name.clone() } } else { name.clone() };
    let info = json!({
        "index": index,
        "label": label.clone(),
        "number": label,
        "view": [0.0, 0.0, jv::n(width), jv::n(height)],
        "rotate": 0,
        "userUnit": 1,
        "width": jv::n(width),
        "height": jv::n(height),
        "transform": [1.0, 0.0, 0.0, -1.0, 0.0, jv::n(height)],
        "cad": { "key": key, "kind": kind },
    });
    sheet.insert("info".into(), info.clone());
    (Value::Object(sheet), info)
}

/// What [`build_set`] takes (the JS `buildSet(model, { name, hash, size, format, xrefs })`).
pub struct BuildOpts<'a> {
    pub name: &'a str,
    pub hash: &'a str,
    pub size: f64,
    pub format: &'a str,
    pub xrefs: &'a [(String, &'a Value)],
}

/// The sheets of a read drawing (`buildSet`): Model first, then every layout in tab order.
pub fn build_set(model: &Value, opts: &BuildOpts<'_>) -> Value {
    let version_tag = if truthy(get(Some(model), "version")) { jv::to_string(get(Some(model), "version")) } else { String::new() };
    let model_obj = value_to_obj(model);
    let xr_objs: Vec<(String, cc_io_dwg::Obj)> = opts.xrefs.iter().map(|(k, v)| (k.clone(), value_to_obj(v))).collect();
    let drawing = compile_drawing(&model_obj, &version_tag, &xr_objs);
    let drawing_json = serde_json::to_value(&drawing).unwrap_or(Value::Null);
    let units = drawing_units(model);
    let mut sheets: Vec<Value> = Vec::new();
    let mut pages: Vec<Value> = Vec::new();
    let spaces: &[Value] = drawing_json.get("spaces").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let cap = if LIMIT_SPACES.is_finite() && LIMIT_SPACES > 0.0 { LIMIT_SPACES as usize } else { usize::MAX };
    for (i, sp) in spaces.iter().take(cap).enumerate() {
        let (sheet, info) = make_sheet(sp, &units, i);
        sheets.push(sheet);
        pages.push(info);
    }
    let mut warnings: Vec<Value> = Vec::new();
    if pages.is_empty() {
        warnings.push(Value::String(i18n::t("cad.warn.empty")));
    }
    let rep = get(Some(model), "report");
    let damaged = truthy(get(rep, "truncated"))
        || truthy(get(rep, "damaged"))
        || arr(rep, "notes").iter().any(|n| {
            let s = jv::to_string(Some(n)).to_lowercase();
            s.contains("damag") || s.contains("truncat") || s.contains("recover")
        });
    if damaged {
        warnings.push(Value::String(i18n::t("cad.warn.damaged")));
    }
    let stats_truncated = truthy(get(get(Some(&drawing_json), "stats"), "truncated"));
    if stats_truncated {
        warnings.push(Value::String(i18n::t("cad.warn.big")));
    }
    let xrefs = drawing_json.get("xrefs").cloned().unwrap_or_else(|| Value::Array(Vec::new()));
    let unloaded = xrefs.as_array().map(|a| a.iter().filter(|x| !truthy(get(Some(x), "loaded"))).count()).unwrap_or(0);
    if unloaded > 0 {
        warnings.push(Value::String(i18n::tn("cad.warn.xref", unloaded as f64)));
    }
    let release = drawing_json.get("release").and_then(Value::as_str).unwrap_or("").to_string();
    let cad = json!({
        "model": model,
        "drawing": drawing_json,
        "format": opts.format,
        "version": version_tag,
        "release": release,
        "units": units,
        "sheets": sheets,
        "warnings": warnings,
        "name": opts.name,
        "xrefs": xrefs,
        "layerOverride": {},
        "layers": drawing_json.get("layers").cloned().unwrap_or_else(|| Value::Array(Vec::new())),
        "layerHandles": layer_handles(model),
    });
    json!({
        "kind": "cad",
        "hash": opts.hash,
        "name": opts.name,
        "size": jv::n(opts.size),
        "pages": pages,
        "cad": cad,
    })
}

/// The same drawing with linked drawings (xrefs) loaded: `models` = (block name in lower case → a read model). A new
/// set with the same hash; the layer panel's choices stay.
pub fn with_xrefs(set: &Value, models: &[(String, &Value)]) -> Value {
    let cad = get(Some(set), "cad").cloned().unwrap_or(Value::Null);
    let name = jv::to_string(get(Some(set), "name"));
    let hash = jv::to_string(get(Some(set), "hash"));
    let size = num(get(Some(set), "size"));
    let format = get(Some(&cad), "format").and_then(Value::as_str).unwrap_or("dwg").to_string();
    let model = get(Some(&cad), "model").cloned().unwrap_or(Value::Null);
    let mut next = build_set(&model, &BuildOpts { name: &name, hash: &hash, size, format: &format, xrefs: models });
    if let Some(ov) = get(Some(&cad), "layerOverride").cloned() {
        if let Some(c) = next.get_mut("cad").and_then(Value::as_object_mut) {
            c.insert("layerOverride".into(), ov);
        }
    }
    next
}

/// `base(s)`: the file name's last part without the extension, lower case.
fn base_name(s: &str) -> String {
    let last = s.rsplit(['\\', '/']).next().unwrap_or("");
    let lower = last.to_lowercase();
    let stripped = lower.strip_suffix(".dwg").or_else(|| lower.strip_suffix(".dxf")).unwrap_or(&lower);
    stripped.to_string()
}

/// Which of `candidates` ((name, model)) are the drawing's linked drawings: an xref block's file is its path's last
/// part (else its own name), without the extension, compared without case. Returns (block name lower, model).
pub fn match_xrefs<'a>(model: &Value, candidates: &[(&str, &'a Value)]) -> Vec<(String, &'a Value)> {
    let mut out: Vec<(String, &'a Value)> = Vec::new();
    let mut push = |key: String, v: &'a Value| {
        if let Some(slot) = out.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = v;
        } else {
            out.push((key, v));
        }
    };
    for b in arr(Some(model), "blocks") {
        if !(cc_io_dwg::util::to_i32(jv::to_number(get(Some(b), "flags"))) & 4 != 0) {
            continue;
        }
        let path_s = match get(Some(b), "xrefPath") {
            Some(v) if truthy(Some(v)) => jv::to_string(Some(v)),
            _ => String::new(),
        };
        let bname = jv::to_string(get(Some(b), "name")).to_lowercase();
        let mut want: Vec<String> = Vec::new();
        let pb = base_name(&path_s);
        if !pb.is_empty() {
            want.push(pb);
        }
        if !bname.is_empty() {
            want.push(bname.clone());
        }
        if let Some((_, m)) = candidates.iter().find(|(name, m)| want.contains(&base_name(name)) && !core::ptr::eq(*m, model)) {
            push(bname, m);
        }
    }
    out
}

fn ix_handles(ix: &Index) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (name, l) in &ix.layers {
        let h = get(Some(l), "handle").and_then(Value::as_str).unwrap_or("");
        out.insert(name.clone(), h.to_string());
    }
    out
}

/// Where a drawing object (in its own space) sits on this sheet, as a page point; Hidden when a viewport freezes its
/// layer, None when the sheet does not show it.
pub fn place_ref(sheet: &Value, r: &Value, ix: &Index) -> Place {
    place_ref_handles(sheet, r, &ix_handles(ix))
}

/// The refs (from `index_drawing`) a sheet shows, each with its page point: `[{ ref, x, y }]`.
pub fn sheet_refs(sheet: &Value, ix: &Index) -> Vec<Value> {
    let handles = ix_handles(ix);
    let mut out = Vec::new();
    for r in ix.all() {
        if let Place::Point { x, y } = place_ref_handles(sheet, r, &handles) {
            out.push(json!({ "ref": r, "x": jv::n(x), "y": jv::n(y) }));
        }
    }
    out
}

/// Page coordinates → the drawing's own coordinates in the sheet's space (inverse of toPage for a direct sheet).
pub fn to_drawing(sheet: &Value, x: f64, y: f64) -> Value {
    let m = mat6(get(Some(sheet), "toPage"));
    json!({ "x": jv::n((x - m[4]) / m[0]), "y": jv::n((y - m[5]) / m[3]) })
}

/// Linework for snapping (`snap.js` SnapIndex input) — the drawing's own lines in page user space (all straight: arcs
/// are already flattened by the compiler). `curve` is all zeros, as the JS builds a fresh Uint8Array(n).
pub fn cad_linework(cad: &Value, index: usize, max: Option<f64>) -> Linework {
    let max = max.unwrap_or(400_000.0);
    let sheet = arr(Some(cad), "sheets").get(index).cloned().unwrap_or(Value::Null);
    let to_page = mat6(get(Some(&sheet), "toPage"));
    let drawing = get(Some(cad), "drawing").cloned().unwrap_or(Value::Null);
    let spaces = arr(Some(&drawing), "spaces");
    let model_space = spaces.iter().find(|s| get(Some(s), "kind").and_then(Value::as_str) == Some("model"));
    let own_space = spaces.iter().find(|s| get(Some(s), "key").and_then(Value::as_str) == get(Some(&sheet), "key").and_then(Value::as_str));
    let handles: HashMap<String, String> = get(Some(cad), "layerHandles")
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), jv::to_string(Some(v)))).collect())
        .unwrap_or_default();
    let mut segs: Vec<f64> = Vec::new();
    let mut n = 0usize;
    let mut truncated = false;
    let kind = get(Some(&sheet), "kind").and_then(Value::as_str).unwrap_or("");
    let mut take = |space: &Value, m: &M6, vp: Option<(&Value, [f64; 4])>| {
        for b in arr(Some(space), "batches") {
            let layer = get(Some(b), "layer").and_then(Value::as_str).unwrap_or("");
            if !layer_shown(cad, layer) {
                continue;
            }
            if let Some((v, _)) = vp {
                let frozen = arr(Some(v), "frozen");
                if !frozen.is_empty() {
                    if let Some(h) = handles.get(layer) {
                        if !h.is_empty() && frozen.iter().any(|f| jv::to_string(Some(f)) == *h) {
                            continue;
                        }
                    }
                }
            }
            for pl in arr(Some(b), "lines") {
                let Some(pl) = pl.as_array() else { continue };
                let mut i = 0usize;
                while i + 3 < pl.len() && !truncated {
                    let g = |k: usize| pl.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
                    let ax = m[0] * g(i) + m[2] * g(i + 1) + m[4];
                    let ay = m[1] * g(i) + m[3] * g(i + 1) + m[5];
                    let bx = m[0] * g(i + 2) + m[2] * g(i + 3) + m[4];
                    let by = m[1] * g(i + 2) + m[3] * g(i + 3) + m[5];
                    i += 2;
                    if let Some((_, r)) = vp {
                        let mx = (ax + bx) / 2.0;
                        let my = (ay + by) / 2.0;
                        if mx < r[0] || mx > r[2] || my < r[1] || my > r[3] {
                            continue;
                        }
                    }
                    if n as f64 >= max {
                        truncated = true;
                        break;
                    }
                    if !(ax.is_finite() && ay.is_finite() && bx.is_finite() && by.is_finite()) || (ax == bx && ay == by) {
                        continue;
                    }
                    segs.extend([ax, ay, bx, by]);
                    n += 1;
                }
            }
        }
    };
    if kind == "model" {
        if let Some(own) = own_space {
            take(own, &to_page, None);
        }
    } else {
        for v in arr(Some(&sheet), "viewports") {
            let Some(ms) = model_space else { break };
            let rect = get(Some(v), "rect");
            let rx0 = num(get(rect, "x0"));
            let ry0 = num(get(rect, "y0"));
            let rx1 = num(get(rect, "x1"));
            let ry1 = num(get(rect, "y1"));
            let page_rect = [
                to_page[0] * rx0 + to_page[4],
                to_page[3] * ry0 + to_page[5],
                to_page[0] * rx1 + to_page[4],
                to_page[3] * ry1 + to_page[5],
            ];
            let vm = mat6(get(Some(v), "m"));
            take(ms, &vm, Some((v, page_rect)));
        }
        if let Some(own) = own_space {
            take(own, &to_page, None);
        }
    }
    Linework { segs, curve: vec![0u8; n], n, truncated }
}

fn limit_of(limits: Option<&Value>, k: &str, d: f64) -> f64 {
    match limits.and_then(Value::as_object).and_then(|o| o.get(k)) {
        Some(v) => jv::to_number(Some(v)),
        None => d,
    }
}

/// Open a drawing. `readers` the plain readers (or any caller's); `hash` the file's SHA-256. Returns the set record, or
/// an Error message fit to show.
pub fn open_cad(
    bytes: &[u8],
    name: &str,
    hash: &str,
    readers: &dyn Readers,
    xrefs: &[(String, &Value)],
    limits: Option<&Value>,
) -> Result<Value, String> {
    let kind = sniff(bytes);
    if kind == Some("binary-dxf") {
        return Err(i18n::tf("cad.err.binary", &[("file", F::S(name.to_string()))]));
    }
    let Some(kind) = kind else {
        return Err(i18n::tf("cad.err.type", &[("file", F::S(name.to_string()))]));
    };
    let cap = if kind == "dwg" { limit_of(limits, "dwgBytes", LIMIT_DWG_BYTES) } else { limit_of(limits, "dxfBytes", LIMIT_DXF_BYTES) };
    if bytes.len() as f64 > cap {
        let mb = cc_m3d::js::round(bytes.len() as f64 / 1e6);
        return Err(i18n::tf("cad.err.big", &[("file", F::S(name.to_string())), ("mb", F::N(mb))]));
    }
    let got = if kind == "dwg" { readers.dwg(bytes) } else { readers.dxf(bytes) };
    let model = match got {
        Ok(m) => m,
        Err(msg) => {
            let reason = if msg.is_empty() { i18n::t("pdf.err.unknown") } else { msg };
            return Err(i18n::tf("cad.err.read", &[("file", F::S(name.to_string())), ("reason", F::S(slice16(&reason, 300)))]));
        }
    };
    if !model.is_object() || !model.get("blocks").is_some_and(Value::is_array) {
        return Err(i18n::tf("cad.err.read", &[("file", F::S(name.to_string())), ("reason", F::S(i18n::t("pdf.err.unknown")))]));
    }
    let opts = BuildOpts { name, hash, size: bytes.len() as f64, format: kind, xrefs };
    Ok(build_set(&model, &opts))
}

/// `openCad` over the workspace readers.
pub fn open_cad_default(bytes: &[u8], name: &str, hash: &str) -> Result<Value, String> {
    open_cad(bytes, name, hash, &DefaultReaders, &[], None)
}

/// Error messages are one plain line (they go in as text).
pub fn one_line(s: &str) -> String {
    compact_ws(s)
}
