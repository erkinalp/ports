//! usd-modelcraft.js — ModelCraft ↔ OpenUSD (0.7 XF.9 + XF.2, session `usd`; conventions docs/USD-CONVENTIONS.md § 9).
//!
//! - [`save_usd`]`(file, model, {format, name, appVersion}) → {data, report}`: every definition written natively (a
//!   push/pull definition as a Mesh of its faces — holes triangulated — and its loose edges as BasisCurves; an MD.1
//!   mesh with its corner normals, UV sets and colours as primvars), placements as Xforms (a definition placed more
//!   than once, or a component, as a prototype under the `/Prototypes` class with instanceable references), paints as
//!   materials (OpenPBR + UsdPreviewSurface), lamps as UsdLux lights and scenes as cameras. What USD has no word for
//!   goes in `cadcraft:` attributes: `cadcraft:def` (the definition's exact JSON) and `cadcraft:model` on /World
//!   (the rest of the file: guides, dimensions, sections, tags, storeys, scenes' styles, images, view, animation,
//!   issues).
//! - [`open_usd`]`(bytes, {name, read}) → {file, report}`: the `.modelcraft` JSON again. Our own file: the `cadcraft:`
//!   data are used where the native geometry still matches them; a definition whose points another program changed
//!   opens from its native mesh (said in the report), a placement moved elsewhere keeps the new place, one deleted
//!   elsewhere is gone. Any other USD file opens as a new model with it imported.
//! - [`import_usd`]`(model, bytes, name, {read}) → {def, report}` and [`import_scene`]`(model, scene, name)` → `{def,
//!   report}`: a plain scene into the open model (inside the caller's change()).
//!
//! Ported from `modelcraft-v0.16.0/app/usd-modelcraft.js`; the shared USD codec (cc-usd) is `cc_detail::usd_*`.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use cc_detail::usd_build::{UsdBuilder, hex_to_linear, linear_to_hex};
use cc_detail::usd_codec::{UsdError, msg};
use cc_detail::usd_geom::{IDENTITY, invert, local_matrix, mul, value_at};
use cc_detail::usd_m3d::{UsdM3dHooks, UsdMatOf, WriteM3dOpts, write_m3d};
use cc_detail::usd_scene::scene_of;
use cc_detail::usd_sdf::bad_scene;
use cc_detail::usd_stage::open_stage;
use cc_detail::usda_read::is_usda;
use cc_detail::usdc_read::is_usdc;
use cc_detail::usdz::is_zip;
use cc_m3d::def::Inst;
use cc_m3d::file::clean_scene;
use cc_m3d::js;
use cc_m3d::json::{self, Out};
use cc_m3d::materials::material as lib_material;
use cc_m3d::mesh_ws::{AttrType, Domain, Mesh};
use cc_m3d::model::Model;
use cc_m3d::paint::{image_id, is_color, is_image_paint, is_material_paint};
use cc_m3d::vec::M4;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

const IDENT: [f64; 16] = IDENTITY;

fn nv(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}

fn arr16(m: &[f64; 16]) -> Value {
    Value::Array(m.iter().map(|&x| nv(x)).collect())
}

/// `JSON.stringify(v)` with V8's number text.
pub fn js_json(v: &Value) -> String {
    let mut o = Out::new(false);
    json::out_value(&mut o, v);
    o.s
}

fn clean(s: &str) -> String {
    js::clean_text(s, 120)
}

fn js_str_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_string(),
        Some(Value::Number(n)) => js::num_str(n.as_f64().unwrap_or(0.0)),
        Some(x) => x.to_string(),
    }
}

fn str_attr(prim: &Value, name: &str) -> Option<String> {
    let p = prim.get("props")?.get(name)?;
    let v = value_at(Some(p), None)?;
    v.get("v").and_then(Value::as_str).map(str::to_string)
}

fn f64s(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0)).collect()
}

fn m4_of(v: Option<&Value>) -> M4 {
    let a = f64s(v);
    let mut m = [0.0f64; 16];
    for i in 0..16 {
        m[i] = a.get(i).copied().unwrap_or(if i % 5 == 0 { 1.0 } else { 0.0 });
    }
    m
}

fn from_b64(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u8> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    };
    let clean_b: Vec<u8> = s.bytes().filter(|b| *b != b'=' && !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean_b.len() * 3 / 4);
    let mut i = 0usize;
    while i + 1 < clean_b.len() {
        let (a, b) = (val(clean_b[i]), val(clean_b[i + 1]));
        let Some((a, b)) = a.zip(b) else { break };
        out.push((a << 2) | (b >> 4));
        if i + 2 < clean_b.len() {
            if let Some(c) = val(clean_b[i + 2]) {
                out.push((b << 4) | (c >> 2));
                if i + 3 < clean_b.len() {
                    if let Some(d) = val(clean_b[i + 3]) {
                        out.push((c << 6) | d);
                    }
                }
            }
        }
        i += 4;
    }
    out
}

// ====================================================================== save

/// `saveUsd` options: `{ format: 'usda' | 'usdc' | 'usdz', name, appVersion }`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveUsdOpts {
    pub format: String,
    pub name: String,
    pub app_version: String,
}

/// The written file: text (`.usda`) or bytes (`.usdc` / `.usdz`).
#[derive(Clone, Debug, PartialEq)]
pub enum UsdData {
    Text(String),
    Bytes(Vec<u8>),
}

/// `saveUsd`'s result: `{ data, report }`.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedUsd {
    pub data: UsdData,
    pub report: Value,
}

struct SaveHooks {
    def_j: HashMap<String, Value>,
}

fn s_attr(b: &mut UsdBuilder, p: &str, n: &str, v: &str) -> Result<(), UsdError> {
    b.attr(p, n, "string", Some(&json!(v)), &json!({ "custom": true, "uniform": true }))?;
    Ok(())
}

impl UsdM3dHooks for SaveHooks {
    fn on_def(&mut self, b: &mut UsdBuilder, p: &str, id: &str) -> Result<(), UsdError> {
        if let Some(dj) = self.def_j.get(id) {
            s_attr(b, p, "cadcraft:def", &js_json(dj))?;
        }
        Ok(())
    }
    fn on_inst(&mut self, b: &mut UsdBuilder, p: &str, _inst: &Inst, iid: f64) -> Result<(), UsdError> {
        s_attr(b, p, "cadcraft:id", &format!("i{}", js::num_str(iid)))
    }
    fn on_geometry(&mut self, b: &mut UsdBuilder, p: &str, id: &str) -> Result<(), UsdError> {
        s_attr(b, p, "cadcraft:geometry", id)
    }
}

struct Mats {
    images: HashMap<String, Value>,
    textures: Vec<(String, Vec<u8>)>,
    format: String,
}

impl UsdMatOf for Mats {
    fn mat_of(&mut self, b: &mut UsdBuilder, paint: Option<&str>) -> Result<Option<String>, UsdError> {
        let Some(paint) = paint.filter(|p| !p.is_empty()) else { return Ok(None) };
        if is_color(paint) {
            return b.color_material(paint).map(Some);
        }
        if is_material_paint(paint) {
            let id = paint.get(4..).unwrap_or("");
            let m = lib_material(id);
            let color = m.as_ref().map_or("#b4b4b4".to_string(), |m| m.color.clone());
            let rough = m.as_ref().map_or(0.6, |m| m.rough);
            let metal = m.as_ref().map_or(0.0, |m| m.metal);
            let lin = hex_to_linear(&color);
            let mut params = Map::new();
            params.insert("base_color".into(), json!([nv(lin[0]), nv(lin[1]), nv(lin[2])]));
            params.insert("specular_roughness".into(), nv(rough));
            params.insert("base_metalness".into(), nv(metal));
            if let Some(m) = &m {
                if m.glass > 0.0 {
                    params.insert("transmission_weight".into(), nv(m.glass));
                    params.insert("specular_roughness".into(), nv(0.02));
                    params.insert("geometry_thin_walled".into(), json!(true));
                }
            }
            let name = format!("mat_{}", id.replace('-', "_"));
            return b.material(&name, &Value::Object(params), None, Some(id)).map(Some);
        }
        if is_image_paint(paint) {
            let id = image_id(paint);
            let avg = ending_hex(paint);
            let im = self.images.get(&id).cloned();
            let key = format!("img_{id}{}", avg.as_ref().map_or(String::new(), |a| format!("_{}", &a[1..])));
            let mut tex: Option<Value> = None;
            if self.format == "usdz" {
                if let Some(im) = &im {
                    let mime = im.get("mime").and_then(Value::as_str).unwrap_or("");
                    let ext = if mime == "image/jpeg" { "jpg" } else { "png" };
                    let fname = format!("textures/{id}.{ext}");
                    let data = im.get("data").and_then(Value::as_str).unwrap_or("");
                    if !self.textures.iter().any(|(n, _)| *n == fname) && mime != "image/webp" {
                        self.textures.push((fname.clone(), from_b64(data)));
                    }
                    if mime != "image/webp" {
                        tex = Some(json!({ "file": fname }));
                    }
                }
            }
            let base = avg
                .clone()
                .or_else(|| im.as_ref().and_then(|i| i.get("avg")).and_then(Value::as_str).map(str::to_string))
                .unwrap_or_else(|| "#b4b4b4".to_string());
            let lin = hex_to_linear(&base);
            let params = json!({ "base_color": [nv(lin[0]), nv(lin[1]), nv(lin[2])], "specular_roughness": 0.7 });
            let display = im
                .as_ref()
                .and_then(|i| i.get("name"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map_or_else(|| id.clone(), str::to_string);
            return b.material(&key, &params, tex.as_ref(), Some(&display)).map(Some);
        }
        Ok(None)
    }
}

/// The trailing `#[0-9a-f]{6}` of an image paint (`/#[0-9a-f]{6}$/i`).
fn ending_hex(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if b.len() < 7 {
        return None;
    }
    let tail = &b[b.len() - 7..];
    if tail[0] == b'#' && tail[1..].iter().all(u8::is_ascii_hexdigit) { Some(String::from_utf8_lossy(tail).into_owned()) } else { None }
}

fn model_file_value(model: &mut Model) -> Value {
    match serde_json::from_str::<Value>(&model.to_json_string(false)) {
        Ok(v) => v,
        Err(_) => Value::Null,
    }
}

/// `saveUsd(file, model, {format, name, appVersion})`.
pub fn save_usd(file: &Value, model: &Model, opts: &SaveUsdOpts) -> Result<SavedUsd, UsdError> {
    let format = if opts.format.is_empty() { "usda" } else { opts.format.as_str() };
    let doc_name = if opts.name.is_empty() { "model" } else { opts.name.as_str() };
    let doc = format!("A ModelCraft model ({doc_name}) saved as USD.");
    let bopts = json!({
        "app": "ModelCraft", "appVersion": opts.app_version, "source": opts.name, "doc": doc,
    });
    let mut b = UsdBuilder::new(&bopts)?;
    let root = b.root.clone();
    // the rest of the file, beside the definitions (their order kept: defs → ids)
    let Some(fobj) = file.as_object() else { return Err(bad_scene("file is not a model file")) };
    let Some(defs_arr) = fobj.get("defs").and_then(Value::as_array) else { return Err(bad_scene("file.defs is not a list")) };
    let mut model_obj = fobj.clone();
    let ids: Vec<Value> = defs_arr.iter().map(|d| d.get("id").cloned().unwrap_or(Value::Null)).collect();
    model_obj.insert("defs".into(), Value::Array(ids));
    s_attr(&mut b, &root, "cadcraft:model", &js_json(&Value::Object(model_obj)))?;
    s_attr(&mut b, &root, "cadcraft:id", "root")?;

    let mut def_j: HashMap<String, Value> = HashMap::new();
    for d in defs_arr {
        if let Some(id) = d.get("id").and_then(Value::as_str) {
            def_j.insert(id.to_string(), d.clone());
        }
    }
    // how often each definition is placed: a group placed once is written in place; anything else is a prototype
    let mut uses: HashMap<String, usize> = HashMap::new();
    for d in defs_arr {
        if let Some(insts) = d.get("insts").and_then(Value::as_array) {
            for i in insts {
                if let Some(id) = i.get("def").and_then(Value::as_str) {
                    *uses.entry(id.to_string()).or_insert(0) += 1;
                }
            }
        }
    }
    let is_proto = |id: &str| -> bool {
        uses.get(id).copied().unwrap_or(0) > 1 || def_j.get(id).and_then(|d| d.get("kind")).and_then(Value::as_str) == Some("component")
    };

    // materials: one per paint
    let mut images: HashMap<String, Value> = HashMap::new();
    if let Some(imgs) = file.get("images").and_then(Value::as_array) {
        for im in imgs {
            if let Some(id) = im.get("id").and_then(Value::as_str) {
                images.insert(id.to_string(), im.clone());
            }
        }
    }
    let mut mats = Mats { images, textures: Vec::new(), format: format.to_string() };
    let mut hooks = SaveHooks { def_j: def_j.clone() };
    let r = {
        let mut wopts = WriteM3dOpts { mat_of: &mut mats, proto: Some(&is_proto), all_defs: true, edges: true };
        write_m3d(&mut b, model, &mut wopts, &mut hooks)?
    };
    let mut report = Map::new();
    report.insert("objects".into(), json!(r.objects));
    report.insert("defs".into(), json!(r.defs));
    report.insert("prototypes".into(), json!(r.prototypes));
    report.insert("notes".into(), json!([]));

    // lamps and scenes, natively (their exact values are in cadcraft:model)
    if let Some(lights) = file.get("lights").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        let lp = b.group(&root, "Lights", &json!({ "type": "Scope" }))?;
        for lt in lights {
            let nm = lt.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Lamp");
            let p = b.lamp(&lp, nm, lt)?;
            s_attr(&mut b, &p, "cadcraft:id", &format!("l{}", js_str_of(lt.get("id"))))?;
        }
    }
    if let Some(scenes) = file.get("scenes").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        let cp = b.group(&root, "Cameras", &json!({ "type": "Scope" }))?;
        for (k, s) in scenes.iter().enumerate() {
            let nm = s.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Scene");
            let cam = s.get("cam").cloned().unwrap_or(Value::Null);
            let p = b.camera(&cp, nm, &cam)?;
            s_attr(&mut b, &p, "cadcraft:id", &format!("s{k}"))?;
        }
    }
    let data = if format == "usdz" {
        UsdData::Bytes(b.usdz(&mats.textures)?)
    } else if format == "usda" {
        UsdData::Text(cc_detail::usd_usda::write_usda(&b.layer))
    } else {
        UsdData::Bytes(b.write(format)?)
    };
    Ok(SavedUsd { data, report: Value::Object(report) })
}

// ====================================================================== open

/// `openUsd` / `importUsd` options: `{ name, read }` (`fileName` for import).
pub struct UsdOpts<'a> {
    pub name: Option<String>,
    pub file_name: Option<String>,
    pub read: Option<&'a dyn Fn(&str) -> Option<Vec<u8>>>,
}

/// `sniffUsd(bytes)`.
pub fn sniff_usd(bytes: &[u8]) -> Option<&'static str> {
    if is_usdc(bytes) {
        Some("usdc")
    } else if is_zip(bytes) {
        Some("usdz")
    } else if is_usda(bytes) {
        Some("usda")
    } else {
        None
    }
}

/// `stageOf(bytes, {name, read})`: read bytes (and the files they name) into a composed stage.
pub fn stage_of(bytes: &[u8], name: &str, read: Option<&dyn Fn(&str) -> Option<Vec<u8>>>) -> Result<Value, UsdError> {
    if sniff_usd(bytes).is_none() {
        return Err(UsdError { code: "not_usd".into(), message: msg("ccusd.not_usd", &json!({})) });
    }
    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    files.insert(name.to_string(), bytes.to_vec());
    let r = move |n: &str| -> Option<Vec<u8>> {
        if let Some(b) = files.get(n) {
            return Some(b.clone());
        }
        read.and_then(|f| f(n))
    };
    open_stage(name, &r, &json!({}))
}

/// `openUsd(bytes, opts)` → `{ file, report }`.
pub fn open_usd(bytes: &[u8], opts: &UsdOpts) -> Result<(Value, Value), UsdError> {
    let name = opts.name.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "model.usd".to_string());
    let stage = stage_of(bytes, &name, opts.read)?;
    let default_prim = stage.pointer("/meta/defaultPrim").and_then(Value::as_str).unwrap_or("World");
    let world =
        cc_detail::usd_geom::prim_at(&stage, &format!("/{default_prim}")).cloned().or_else(|| stage.pointer("/root/children/0").cloned());
    let own = world.as_ref().and_then(|w| str_attr(w, "cadcraft:model"));
    let stage_notes: Vec<Value> = stage.get("notes").and_then(Value::as_array).cloned().unwrap_or_default();
    if own.is_none() {
        // someone else's scene: a new model with it imported
        let mut m = Model::new();
        let import_name = opts.name.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "USD".to_string());
        let sc = scene_of(&stage, &json!({}));
        let mut holder: Option<Result<(String, Value), UsdError>> = None;
        let _ = m.change("USD", |m| match import_scene(m, &sc, &import_name) {
            Ok(r) => {
                if let Some(root) = m.defs.get_mut("root") {
                    cc_m3d::model::place(root, &r.0, &IDENT);
                }
                holder = Some(Ok(r));
                Ok(())
            }
            Err(e) => {
                holder = Some(Err(e));
                Err(cc_m3d::Error::Type)
            }
        });
        let Some(Ok(r)) = holder else {
            let e = match holder {
                Some(Err(e)) => e,
                _ => UsdError { code: "bad_scene".into(), message: msg("ccusd.bad_scene", &json!({ "why": "import" })) },
            };
            return Err(e);
        };
        let r = r.1;
        m.units = "m".to_string();
        let mut file = model_file_value(&mut m);
        let imgs: Vec<Value> = m
            .images_json()
            .into_iter()
            .map(|(id, im)| json!({ "id": id, "name": im.name, "mime": im.mime, "data": im.data, "avg": im.avg }))
            .collect();
        if !imgs.is_empty() {
            if let Some(o) = file.as_object_mut() {
                o.insert("images".into(), Value::Array(imgs));
            }
        }
        let mut report = Map::new();
        report.insert("foreign".into(), json!(true));
        report.insert("edited".into(), json!(0));
        report.insert("moved".into(), json!(0));
        report.insert("removed".into(), json!(0));
        if let Some(ir) = r.as_object() {
            for (k, v) in ir {
                report.insert(k.clone(), v.clone());
            }
        }
        return Ok((file, Value::Object(report)));
    }
    let own = own.unwrap_or_default();
    let mut file: Value = match serde_json::from_str(&own) {
        Ok(v) => v,
        Err(_) => {
            return Err(UsdError { code: "damaged".into(), message: msg("ccusd.damaged", &json!({ "reason": "cadcraft:model" })) });
        }
    };
    if !file.is_object() || file.get("defs").and_then(Value::as_array).is_none() {
        return Err(UsdError { code: "damaged".into(), message: msg("ccusd.damaged", &json!({ "reason": "cadcraft:model" })) });
    }
    let mut report = Map::new();
    report.insert("foreign".into(), json!(false));
    report.insert("edited".into(), json!(0));
    report.insert("moved".into(), json!(0));
    report.insert("removed".into(), json!(0));
    report.insert("notes".into(), Value::Array(stage_notes));
    let mut edited = 0usize;
    let mut moved = 0usize;
    let mut removed = 0usize;

    // every definition, once (a prototype shows up under each of its instances)
    let mut defs_order: Vec<String> = Vec::new();
    let mut defs: HashMap<String, Value> = HashMap::new();
    let mut def_prims: HashMap<String, Value> = HashMap::new();
    fn walk(prim: &Value, order: &mut Vec<String>, defs: &mut HashMap<String, Value>, prims: &mut HashMap<String, Value>) {
        if let Some(dj) = str_attr(prim, "cadcraft:def") {
            if let Ok(d) = serde_json::from_str::<Value>(&dj) {
                let id_opt = d.get("id").and_then(Value::as_str).filter(|id| !defs.contains_key(*id)).map(str::to_string);
                if let Some(id) = id_opt {
                    order.push(id.clone());
                    defs.insert(id.clone(), d);
                    prims.insert(id, prim.clone());
                }
            }
        }
        if let Some(ch) = prim.get("children").and_then(Value::as_array) {
            for c in ch {
                walk(c, order, defs, prims);
            }
        }
    }
    if let Some(ch) = stage.pointer("/root/children").and_then(Value::as_array) {
        for c in ch {
            walk(c, &mut defs_order, &mut defs, &mut def_prims);
        }
    }
    let orig_next = file.get("nextId").and_then(Value::as_f64).filter(|x| x.fract() == 0.0).map(|x| x as i64).unwrap_or(1);
    let mut next_free = orig_next;
    for id in &defs_order {
        if let Some(rest) = id.strip_prefix('d') {
            if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(n) = rest.parse::<i64>() {
                    next_free = next_free.max(n.saturating_add(1));
                }
            }
        }
    }
    let mut extra: Vec<Value> = Vec::new();
    for id in defs_order.clone() {
        let Some(dj_orig) = defs.get(&id).cloned() else { continue };
        let mut dj = dj_orig;
        let pod = def_prims.get(&id).cloned().unwrap_or(Value::Null);
        let geom = pod
            .get("children")
            .and_then(Value::as_array)
            .and_then(|ch| ch.iter().find(|c| str_attr(c, "cadcraft:geometry").as_deref() == Some(id.as_str())))
            .cloned();
        // geometry another program changed → read from the native mesh
        if let Some(g) = &geom {
            if geometry_changed(g, &dj) {
                if let Some(mesh) = mesh_from_prim(g) {
                    edited += 1;
                    let is_mesh = dj.get("kind").and_then(Value::as_str) == Some("mesh");
                    if is_mesh {
                        dj["mesh"] = mesh.to_json();
                    } else {
                        let mid = format!("d{}", js::num_str(next_free as f64));
                        next_free += 1;
                        let nm = format!("{} (USD)", dj.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Mesh"));
                        extra.push(json!({
                            "id": mid, "kind": "mesh", "name": nm, "next": 1,
                            "verts": [], "edges": [], "faces": [], "insts": [], "mesh": mesh.to_json()
                        }));
                        if let Some(o) = dj.as_object_mut() {
                            o.insert("verts".into(), json!([]));
                            o.insert("edges".into(), json!([]));
                            o.insert("faces".into(), json!([]));
                            o.remove("splines");
                        }
                        let mut iid = dj.get("next").and_then(Value::as_f64).filter(|x| x.fract() == 0.0).map(|x| x as i64).unwrap_or(1);
                        if let Some(insts) = dj.get("insts").and_then(Value::as_array) {
                            for i in insts {
                                let v = i.get("id").and_then(Value::as_f64).unwrap_or(0.0) as i64;
                                iid = iid.max(v.saturating_add(1));
                            }
                        }
                        let mut insts = dj.get("insts").and_then(Value::as_array).cloned().unwrap_or_default();
                        insts.push(json!({ "id": iid, "def": mid, "m": arr16(&IDENT) }));
                        if let Some(o) = dj.as_object_mut() {
                            o.insert("insts".into(), Value::Array(insts));
                            o.insert("next".into(), json!(iid + 1));
                        }
                    }
                }
            }
        }
        // placements: moved or deleted elsewhere
        let mut seen: HashMap<u64, Value> = HashMap::new();
        if let Some(ch) = pod.get("children").and_then(Value::as_array) {
            for c in ch {
                if let Some(cid) = str_attr(c, "cadcraft:id") {
                    if let Some(rest) = cid.strip_prefix('i') {
                        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                            if let Ok(n) = rest.parse::<i64>() {
                                seen.insert((n as f64).to_bits(), c.clone());
                            }
                        }
                    }
                }
            }
        }
        if let Some(insts) = dj.get("insts").and_then(Value::as_array).cloned() {
            let before = insts.len();
            let kept: Vec<Value> = insts
                .into_iter()
                .filter(|i| {
                    let id_bits = i.get("id").and_then(Value::as_f64).unwrap_or(f64::NAN).to_bits();
                    if seen.contains_key(&id_bits) {
                        return true;
                    }
                    let def = i.get("def").and_then(Value::as_str).unwrap_or("");
                    def.starts_with('d') && extra.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(def))
                })
                .collect();
            removed += before - kept.len();
            let mut out_insts: Vec<Value> = Vec::with_capacity(kept.len());
            for mut i in kept {
                let id_bits = i.get("id").and_then(Value::as_f64).unwrap_or(f64::NAN).to_bits();
                if let Some(c) = seen.get(&id_bits) {
                    let m = m4_of(local_matrix(c, None).get("m"));
                    let old = i.get("m").and_then(Value::as_array).cloned();
                    let differs = match &old {
                        None => true,
                        Some(a) => (0..16).any(|k| {
                            let om = a.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
                            om.is_nan() || (m[k] - om).abs() > 1e-7 * cc_m3d::js::max(1.0, om.abs())
                        }),
                    };
                    if differs {
                        if let Some(o) = i.as_object_mut() {
                            o.insert("m".into(), arr16(&m));
                        }
                        moved += 1;
                    }
                    let hidden = value_at(c.get("props").and_then(|p| p.get("visibility")), None)
                        .and_then(|v| v.get("v").and_then(Value::as_str).map(|s| s == "invisible"))
                        .unwrap_or(false);
                    let was = json::truthy(i.get("hidden"));
                    if hidden != was {
                        if let Some(o) = i.as_object_mut() {
                            if hidden {
                                o.insert("hidden".into(), json!(true));
                            } else {
                                o.remove("hidden");
                            }
                        }
                    }
                }
                out_insts.push(i);
            }
            if let Some(o) = dj.as_object_mut() {
                o.insert("insts".into(), Value::Array(out_insts));
            }
        }
        if let Some(o) = dj.as_object_mut() {
            o.insert("id".into(), json!(id));
        }
        defs.insert(id, dj);
    }
    let orig_ids: Vec<String> =
        file.get("defs").and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let mut order: Vec<String> = orig_ids.iter().filter(|id| defs.contains_key(*id)).cloned().collect();
    for id in &defs_order {
        if !order.contains(id) {
            order.push(id.clone());
        }
    }
    let mut out_defs: Vec<Value> = order.iter().filter_map(|id| defs.get(id).cloned()).collect();
    out_defs.extend(extra.iter().cloned());
    if let Some(o) = file.as_object_mut() {
        o.insert("defs".into(), Value::Array(out_defs));
        if !extra.is_empty() {
            o.insert("nextId".into(), nv(js::max(f64::from(orig_next as i32), next_free as f64)));
        }
    }
    if edited > 0 {
        if let Some(notes) = report.get_mut("notes").and_then(Value::as_array_mut) {
            notes.push(json!(format!("{edited} parts were changed in another program and open as meshes.")));
        }
    }
    report.insert("edited".into(), json!(edited));
    report.insert("moved".into(), json!(moved));
    report.insert("removed".into(), json!(removed));
    Ok((file, Value::Object(report)))
}

/// The native points no longer the definition's own (as floats)?
pub fn geometry_changed(g: &Value, dj: &Value) -> bool {
    use cc_m3d::paint::is_paint;
    let Some(pv) = value_at(g.get("props").and_then(|p| p.get("points")), None) else { return true };
    let pts = f64s(pv.get("v"));
    let mine: Vec<f64>;
    if dj.get("kind").and_then(Value::as_str) == Some("mesh") && dj.get("mesh").is_some_and(|m| !m.is_null()) {
        let Some(mj) = dj.get("mesh") else { return true };
        match Mesh::from_json(mj, &is_paint) {
            Ok(m) => mine = m.to_arrays().p,
            Err(_) => return true,
        }
    } else {
        let mut v = Vec::new();
        for vert in dj.get("verts").and_then(Value::as_array).into_iter().flatten() {
            let a = vert.as_array();
            for k in 1..4 {
                v.push(a.and_then(|a| a.get(k)).and_then(Value::as_f64).unwrap_or(f64::NAN));
            }
        }
        mine = v;
    }
    if mine.len() != pts.len() {
        return true;
    }
    for i in 0..pts.len() {
        if f64::from(mine[i] as f32) != pts[i] {
            return true;
        }
    }
    false
}

/// `meshFromPrim(g)`: the native Mesh of a Geometry prim, or None when its arrays are not a valid mesh.
pub fn mesh_from_prim(g: &Value) -> Option<Mesh> {
    let prop = |n: &str| g.get("props").and_then(|p| p.get(n));
    let pv = value_at(prop("points"), None)?;
    let cv = value_at(prop("faceVertexCounts"), None)?;
    let xv = value_at(prop("faceVertexIndices"), None)?;
    let p = f64s(pv.get("v"));
    let n = p.len() / 3;
    let x = f64s(xv.get("v"));
    for k in &x {
        if *k < 0.0 || *k >= n as f64 {
            return None;
        }
    }
    let c = f64s(cv.get("v"));
    let mut s = 0i64;
    for k in &c {
        s += *k as i64;
    }
    if s != x.len() as i64 {
        return None;
    }
    let ci: Vec<i32> = c.iter().map(|&x| x as i32).collect();
    let xi: Vec<i32> = x.iter().map(|&x| x as i32).collect();
    let mut m = Mesh::new();
    m.bulk(&p, n, &ci, &xi).ok()?;
    Some(m)
}

// ====================================================================== import any USD scene

/// `importUsd(model, bytes, name, {read, fileName})` → `{ def, report }`.
pub fn import_usd(model: &mut Model, bytes: &[u8], name: &str, opts: &UsdOpts) -> Result<(String, Value), UsdError> {
    let fname = opts
        .file_name
        .clone()
        .filter(|s| !s.is_empty())
        .or_else(|| Some(name.to_string()).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "import.usd".to_string());
    let stage = stage_of(bytes, &fname, opts.read)?;
    let scene = scene_of(&stage, &json!({}));
    import_scene(model, &scene, name)
}

/// A plain scene (lib/usd scene.js) into the model, inside the caller's change(): → `{ def (an unplaced group), report }`.
/// Geometry is taken into metres, Z up: points through the stage's frame F, placements as F·M·F⁻¹.
pub fn import_scene(model: &mut Model, scene: &Value, name: &str) -> Result<(String, Value), UsdError> {
    let frame = m4_of(scene.get("frame"));
    let _fi = invert(&frame);
    let mut report = Map::new();
    report.insert("meshes".into(), json!(0));
    report.insert("faces".into(), json!(0));
    report.insert("groups".into(), json!(0));
    report.insert("components".into(), json!(0));
    report.insert("materials".into(), json!(scene.get("materials").and_then(Value::as_object).map_or(0, Map::len)));
    report.insert("lights".into(), json!(0));
    report.insert("cameras".into(), json!(0));
    report.insert("notes".into(), scene.get("notes").cloned().unwrap_or(json!([])));
    let mut imp = Importer {
        model,
        scene,
        frame,
        paint_of: HashMap::new(),
        proto_defs: HashMap::new(),
        meshes: 0,
        faces: 0,
        groups: 0,
        components: 0,
        lights: 0,
        cameras: 0,
    };
    let top = {
        let nm = clean(&js_str_of(scene.pointer("/root/displayName").or(Some(&json!(name)))));
        let nm = if nm.is_empty() { clean(name) } else { nm };
        let nm = if nm.is_empty() { "USD".to_string() } else { nm };
        imp.model.new_def("group", Some(&nm))
    };
    if let Some(children) = scene.pointer("/root/children").and_then(Value::as_array) {
        for c in children.clone() {
            imp.add(&top, &c)?;
        }
    }
    imp.lamps_and_cameras()?;
    report.insert("meshes".into(), json!(imp.meshes));
    report.insert("faces".into(), json!(imp.faces));
    report.insert("groups".into(), json!(imp.groups));
    report.insert("components".into(), json!(imp.components));
    report.insert("lights".into(), json!(imp.lights));
    report.insert("cameras".into(), json!(imp.cameras));
    Ok((top, Value::Object(report)))
}

struct Importer<'a> {
    model: &'a mut Model,
    scene: &'a Value,
    frame: M4,
    paint_of: HashMap<String, String>,
    proto_defs: HashMap<String, String>,
    meshes: usize,
    faces: usize,
    groups: usize,
    components: usize,
    lights: usize,
    cameras: usize,
}

fn node_mesh(node: &Value) -> Option<&Value> {
    node.get("mesh").filter(|m| !m.is_null())
}

fn node_children(node: &Value) -> &[Value] {
    node.get("children").and_then(Value::as_array).map_or(&[], |a| a.as_slice())
}

fn place_into(model: &mut Model, parent: &str, child: &str, m: &M4) -> Option<f64> {
    let d = model.defs.get_mut(parent)?;
    Some(cc_m3d::model::place(d, child, m))
}

impl<'a> Importer<'a> {
    fn paint(&mut self, path: &str) -> String {
        if let Some(h) = self.paint_of.get(path) {
            return h.clone();
        }
        let m = self.scene.get("materials").and_then(|x| x.get(path));
        let bc: Vec<f64> = m
            .and_then(|m| m.pointer("/openpbr/base_color"))
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.8)).collect())
            .filter(|a: &Vec<f64>| a.len() >= 3)
            .unwrap_or_else(|| vec![0.8, 0.8, 0.8]);
        let hex = linear_to_hex(&bc);
        self.paint_of.insert(path.to_string(), hex.clone());
        hex
    }

    fn mesh_def(&mut self, node: &Value) -> Result<Option<String>, UsdError> {
        let Some(mesh_val) = node_mesh(node) else { return Ok(None) };
        let Some(mesh) = self.build_mesh(mesh_val)? else { return Ok(None) };
        self.meshes += 1;
        self.faces += mesh.nf;
        let nm = clean(&js_str_of(node.get("displayName")));
        let nm = if nm.is_empty() { cc_m3d::i18n::t("m3d.mesh.name", &[]) } else { nm };
        Ok(Some(self.model.new_mesh_def(mesh, Some(&nm))))
    }

    fn proto_def(&mut self, key: &str) -> Result<String, UsdError> {
        if let Some(d) = self.proto_defs.get(key) {
            return Ok(d.clone());
        }
        let proto = self.scene.get("protos").and_then(|p| p.get(key)).cloned();
        let nm = clean(&js_str_of(proto.as_ref().and_then(|p| p.get("displayName"))));
        let nm = if nm.is_empty() { "Component".to_string() } else { nm };
        let d = self.model.new_def("component", Some(&nm));
        self.proto_defs.insert(key.to_string(), d.clone());
        self.components += 1;
        if let Some(proto) = proto {
            self.fill(&d, &proto)?;
        }
        Ok(d)
    }

    fn fill(&mut self, def: &str, node: &Value) -> Result<(), UsdError> {
        if node_mesh(node).is_some() {
            if let Some(md) = self.mesh_def(node)? {
                place_into(self.model, def, &md, &IDENT);
            }
        }
        for c in node_children(node) {
            self.add(def, c)?;
        }
        Ok(())
    }

    fn set_inst(&mut self, parent: &str, iid: f64, node: &Value) {
        let visible = json::truthy(node.get("visible"));
        if !visible {
            if let Some(d) = self.model.defs.get_mut(parent) {
                if let Some(i) = d.insts.get_mut(iid) {
                    i.hidden = true;
                }
            }
        }
    }

    fn add(&mut self, parent: &str, node: &Value) -> Result<(), UsdError> {
        let m = conj(&self.frame, &m4_of(node.get("matrix")));
        if let Some(proto) = node.get("proto").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            let pd = self.proto_def(proto)?;
            if let Some(iid) = place_into(self.model, parent, &pd, &m) {
                self.set_inst(parent, iid, node);
            }
            return Ok(());
        }
        if node_mesh(node).is_some() && node_children(node).is_empty() {
            if let Some(md) = self.mesh_def(node)? {
                if let Some(iid) = place_into(self.model, parent, &md, &m) {
                    self.set_inst(parent, iid, node);
                }
            }
            return Ok(());
        }
        if node_mesh(node).is_none() && node_children(node).is_empty() {
            return Ok(());
        }
        let nm = clean(&js_str_of(node.get("displayName")));
        let nm = if nm.is_empty() { "Group".to_string() } else { nm };
        let g = self.model.new_def("group", Some(&nm));
        self.groups += 1;
        if let Some(iid) = place_into(self.model, parent, &g, &m) {
            self.set_inst(parent, iid, node);
        }
        self.fill(&g, node)?;
        Ok(())
    }

    fn lamps_and_cameras(&mut self) -> Result<(), UsdError> {
        let pi = std::f64::consts::PI;
        let lights: Vec<Value> = self.scene.get("lights").and_then(Value::as_array).cloned().unwrap_or_default();
        for lt in lights {
            let kind = lt.get("kind").and_then(Value::as_str).unwrap_or("");
            if kind == "distant" || kind == "dome" {
                continue;
            }
            let w = m4_of(lt.get("matrix"));
            let p = [w[12], w[13], w[14]];
            let d = norm3([-w[8], -w[9], -w[10]]);
            let hyp = cc_m3d::js::hypot3(w[0], w[1], w[2]);
            let scale = if hyp == 0.0 { 1.0 } else { hyp };
            let radius = lt.get("radius").and_then(Value::as_f64).unwrap_or(0.5);
            let width = lt.get("width").and_then(Value::as_f64).unwrap_or(1.0);
            let height = lt.get("height").and_then(Value::as_f64).unwrap_or(1.0);
            let area = if kind == "area" { width * height * scale * scale } else { 4.0 * pi * (radius * scale) * (radius * scale) };
            let lumens = lt.pointer("/data/cadcraft:lumens").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or_else(|| {
                let intensity = lt.get("intensity").and_then(Value::as_f64).unwrap_or(1.0);
                let exposure = lt.get("exposure").and_then(Value::as_f64).unwrap_or(0.0);
                intensity * 2f64.powf(exposure) * 683.0 * cc_m3d::js::max(area, 1e-6) * pi
            });
            let color = linear_to_hex(&f64s(lt.get("color")));
            let angle = if kind == "spot" { lt.get("angle").and_then(Value::as_f64).unwrap_or(60.0) } else { 60.0 };
            let size = if kind == "area" {
                vec![width * scale, height * scale]
            } else {
                let s = cc_m3d::js::max(0.02, 2.0 * radius * scale);
                vec![s, s]
            };
            let o = json!({
                "kind": kind, "p": p, "dir": d, "color": color, "lumens": lumens, "angle": angle,
                "size": size, "on": lt.get("on").cloned().unwrap_or(json!(true)), "name": lt.get("name").cloned().unwrap_or(json!("")),
            });
            if self.model.add_light(&o).is_ok() {
                self.lights += 1;
            }
        }
        let cameras: Vec<Value> = self.scene.get("cameras").and_then(Value::as_array).cloned().unwrap_or_default();
        for c in cameras {
            let w = m4_of(c.get("matrix"));
            let eye = [w[12], w[13], w[14]];
            let fwd = norm3([-w[8], -w[9], -w[10]]);
            let s = json!({
                "name": c.get("name").cloned().unwrap_or(json!("")),
                "cam": {
                    "eye": eye,
                    "target": [eye[0] + fwd[0] * 10.0, eye[1] + fwd[1] * 10.0, eye[2] + fwd[2] * 10.0],
                    "fov": c.get("fov").cloned().unwrap_or(json!(35)),
                    "persp": c.get("persp").cloned().unwrap_or(json!(true)),
                    "height": c.get("height").cloned().unwrap_or(json!(1)),
                }
            });
            if let Some(sc) = clean_scene(&s) {
                self.model.scenes.push(sc);
                self.cameras += 1;
            }
        }
        Ok(())
    }

    /// A scene mesh → an MD.1 Mesh in metres, Z up, with its layers and per-face paints.
    fn build_mesh(&mut self, src: &Value) -> Result<Option<Mesh>, UsdError> {
        let f = self.frame;
        let p_in = f64s(src.get("points"));
        let n = p_in.len() / 3;
        let mut p = vec![0.0f64; p_in.len()];
        for i in 0..n {
            let x = p_in[i * 3];
            let y = p_in[i * 3 + 1];
            let z = p_in[i * 3 + 2];
            p[i * 3] = f[0] * x + f[4] * y + f[8] * z + f[12];
            p[i * 3 + 1] = f[1] * x + f[5] * y + f[9] * z + f[13];
            p[i * 3 + 2] = f[2] * x + f[6] * y + f[10] * z + f[14];
        }
        let holes: Vec<usize> = f64s(src.get("holes")).into_iter().map(|x| x as usize).collect();
        let fc_in = f64s(src.get("counts"));
        let fi_in = f64s(src.get("indices"));
        let left_handed = src.get("leftHanded").and_then(Value::as_bool).unwrap_or(false);
        let mut fc: Vec<i32> = Vec::new();
        let mut fi: Vec<i32> = Vec::new();
        let mut src_face: Vec<usize> = Vec::new();
        let mut src_corner: Vec<usize> = Vec::new();
        let mut at = 0usize;
        for (fi_idx, c_raw) in fc_in.iter().enumerate() {
            let c = *c_raw as usize;
            if !holes.contains(&fi_idx) && c >= 3 {
                fc.push(c as i32);
                src_face.push(fi_idx);
                let mut idx: Vec<usize> = (at..at + c).collect();
                if left_handed {
                    idx.reverse();
                }
                for k in idx {
                    fi.push(fi_in.get(k).copied().unwrap_or(0.0) as i32);
                    src_corner.push(k);
                }
            }
            at += c;
        }
        if fc.is_empty() {
            return Ok(None);
        }
        let mut mesh = Mesh::new();
        let keep = mesh.bulk(&p, n, &fc, &fi).map_err(|_| bad_scene("mesh arrays are not a mesh"))?;
        let face_of = keep.face_of;
        let corner_of = keep.corner_of;
        let nh = mesh.nh;
        // paints per face
        let mats: Vec<String> = src
            .get("materials")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let _ = mats;
        let face_materials = src.get("faceMaterials").and_then(Value::as_array).cloned();
        for fidx in 0..fc.len() {
            let mf = face_of.get(fidx).copied().unwrap_or(-1);
            if mf < 0 {
                continue;
            }
            let k: i64 = match &face_materials {
                Some(fm) => fm.get(src_face[fidx]).and_then(Value::as_f64).map_or(-1, |x| x as i64),
                None => {
                    if !mats.is_empty() {
                        0
                    } else {
                        -1
                    }
                }
            };
            let paint_path = if k >= 0 { mats.get(k as usize).cloned() } else { None };
            if let Some(paint_path) = paint_path {
                let hex = self.paint(&paint_path);
                let pi = mesh.paint_index(&hex).map_err(|_| bad_scene("too many paints"))?;
                mesh.set_face_mat(mf, pi);
            }
        }
        let primvars = src.get("primvars").and_then(Value::as_object).cloned().unwrap_or_default();
        let left = left_handed;
        let corner = |pv: &Value, size: usize, out_size: usize, fill: f64, nh: usize| -> Vec<f64> {
            let mut a = vec![fill; nh * out_size];
            let vals = f64s(pv.get("values"));
            let ix: Option<Vec<f64>> =
                pv.get("indices").and_then(Value::as_array).map(|arr| arr.iter().filter_map(Value::as_f64).collect());
            let interp = pv.get("interp").and_then(Value::as_str).unwrap_or("constant");
            let get = |e: usize| -> usize {
                let j = match &ix {
                    Some(ix) => ix.get(e).copied().unwrap_or(0.0) as usize,
                    None => e,
                };
                j * size
            };
            let mut corner_index = 0usize;
            for (fidx, count) in fc.iter().enumerate() {
                for _ in 0..(*count as usize) {
                    let h = corner_of.get(corner_index).copied().unwrap_or(-1);
                    if h >= 0 {
                        let sc = src_corner.get(corner_index).copied().unwrap_or(0);
                        let e = match interp {
                            "faceVarying" => sc,
                            "vertex" | "varying" => fi_in.get(sc).copied().unwrap_or(0.0) as usize,
                            "uniform" => src_face.get(fidx).copied().unwrap_or(0),
                            _ => 0,
                        };
                        let o = get(e);
                        if o + size <= vals.len() {
                            for s in 0..size {
                                let pos = h as usize * out_size + s;
                                if pos < a.len() {
                                    a[pos] = vals[o + s];
                                }
                            }
                        }
                    }
                    corner_index += 1;
                }
            }
            a
        };
        let write_layer = |mesh: &mut Mesh, name: &str, vals: &[f64]| {
            if let Some(l) = mesh.layers.iter_mut().find(|l| l.name == name) {
                let n = l.data.len().min(vals.len());
                l.data[..n].copy_from_slice(&vals[..n]);
            }
        };
        // uv set
        let mut uv_name: Option<String> = None;
        for (nm, v) in &primvars {
            let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
            let n2 = v.get("n").and_then(Value::as_f64).unwrap_or(1.0) == 2.0;
            if n2 && (ty.contains("texCoord2") || ty.contains("float2")) && (nm == "st" || uv_name.is_none()) {
                uv_name = Some(nm.clone());
            }
        }
        if let Some(uvn) = uv_name {
            if let Some(pv) = primvars.get(&uvn) {
                mesh.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0).map_err(|_| bad_scene("uv attribute"))?;
                let a = corner(pv, 2, 2, 0.0, nh);
                write_layer(&mut mesh, "uv", &a);
            }
        }
        if let Some(nrm) = primvars.get("normals").filter(|v| v.get("n").and_then(Value::as_f64) == Some(3.0)) {
            mesh.add_attr("normal", Domain::Corner, 3, AttrType::F32, 0.0).map_err(|_| bad_scene("normal attribute"))?;
            let mut a = corner(nrm, 3, 3, 0.0, nh);
            let mut i = 0usize;
            while i + 2 < a.len() {
                let (x, y, z) = (a[i], a[i + 1], a[i + 2]);
                let v = norm3([f[0] * x + f[4] * y + f[8] * z, f[1] * x + f[5] * y + f[9] * z, f[2] * x + f[6] * y + f[10] * z]);
                if left {
                    a[i] = -v[0];
                    a[i + 1] = -v[1];
                    a[i + 2] = -v[2];
                } else {
                    a[i] = v[0];
                    a[i + 1] = v[1];
                    a[i + 2] = v[2];
                }
                i += 3;
            }
            write_layer(&mut mesh, "normal", &a);
        }
        if let Some(col) = primvars.get("displayColor").filter(|v| v.get("n").and_then(Value::as_f64) == Some(3.0)) {
            let interp = col.get("interp").and_then(Value::as_str).unwrap_or("constant");
            if interp != "constant" && interp != "uniform" {
                mesh.add_attr("color", Domain::Corner, 4, AttrType::F32, 1.0).map_err(|_| bad_scene("color attribute"))?;
                let a = corner(col, 3, 4, 1.0, nh);
                write_layer(&mut mesh, "color", &a);
            } else if mats.is_empty() {
                let vals = f64s(col.get("values"));
                let ix: Option<Vec<f64>> =
                    col.get("indices").and_then(Value::as_array).map(|arr| arr.iter().filter_map(Value::as_f64).collect());
                for fidx in 0..fc.len() {
                    let mf = face_of.get(fidx).copied().unwrap_or(-1);
                    if mf < 0 {
                        continue;
                    }
                    let e = if interp == "uniform" { src_face[fidx] } else { 0 };
                    let j = match &ix {
                        Some(ix) => ix.get(e).copied().unwrap_or(0.0) as usize * 3,
                        None => e * 3,
                    };
                    if j + 3 <= vals.len() {
                        let hex = linear_to_hex(&vals[j..j + 3]);
                        let pi = mesh.paint_index(&hex).map_err(|_| bad_scene("too many paints"))?;
                        mesh.set_face_mat(mf, pi);
                    }
                }
            }
        }
        Ok(Some(mesh))
    }
}

fn norm3(v: [f64; 3]) -> [f64; 3] {
    let l = cc_m3d::js::hypot3(v[0], v[1], v[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [v[0] / l, v[1] / l, v[2] / l]
}

fn conj(frame: &M4, m: &M4) -> M4 {
    // F · M · F⁻¹
    let fi = invert(frame);
    mul(frame, &mul(m, &fi))
}
