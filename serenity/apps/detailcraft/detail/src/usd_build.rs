//! build.js — writes a scene by docs/USD-CONVENTIONS.md: the helper every app's USD adapter uses (ModelCraft's save,
//! the exports), so they all name, nest and describe things the same way. DOM-free; builds an sdf.js Layer.
//!
//! `UsdBuilder::new(opts)` → `group` (Xform), `mesh` (Mesh), `material` / `color_material` under /World/Looks,
//! `lamp` (SphereLight / RectLight), `camera`, `attr`, `unique`, `layer`, `write('usda' | 'usdc')`, `usdz(files)`.
//! Ported from `modelcraft-v0.16.0/app/usd/build.js`.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::usd_codec::UsdError;
use crate::usd_sdf::bad_scene;
use crate::usd_sdf::{
    add_attr, add_prim, add_rel, field_or_null, identifier, layer_get, layer_set, layer_set_meta, new_layer, type_info, v,
};
use crate::usd_usda::write_usda;
use crate::usdc_write::write_usdc;
use crate::usdz::write_usdz;
use cc_m3d::jsmath::JsMath;
use serde_json::{Map, Value, json};

/// `OPENPBR_TYPES`: OpenPBR input name → USD type name.
pub const OPENPBR_TYPES: [(&str, &str); 37] = [
    ("base_weight", "float"),
    ("base_color", "color3f"),
    ("base_diffuse_roughness", "float"),
    ("base_metalness", "float"),
    ("specular_weight", "float"),
    ("specular_color", "color3f"),
    ("specular_roughness", "float"),
    ("specular_roughness_anisotropy", "float"),
    ("specular_ior", "float"),
    ("transmission_weight", "float"),
    ("transmission_color", "color3f"),
    ("transmission_depth", "float"),
    ("transmission_scatter", "color3f"),
    ("transmission_scatter_anisotropy", "float"),
    ("transmission_dispersion_scale", "float"),
    ("transmission_dispersion_abbe_number", "float"),
    ("subsurface_weight", "float"),
    ("subsurface_color", "color3f"),
    ("subsurface_radius", "float"),
    ("subsurface_radius_scale", "color3f"),
    ("subsurface_scatter_anisotropy", "float"),
    ("coat_weight", "float"),
    ("coat_color", "color3f"),
    ("coat_roughness", "float"),
    ("coat_roughness_anisotropy", "float"),
    ("coat_ior", "float"),
    ("coat_darkening", "float"),
    ("fuzz_weight", "float"),
    ("fuzz_color", "color3f"),
    ("fuzz_roughness", "float"),
    ("thin_film_weight", "float"),
    ("thin_film_thickness", "float"),
    ("thin_film_ior", "float"),
    ("emission_luminance", "float"),
    ("emission_color", "color3f"),
    ("geometry_opacity", "float"),
    ("geometry_thin_walled", "bool"),
];

/// `OPENPBR_DEFAULTS` (the specification's).
pub fn openpbr_defaults() -> Value {
    json!({
        "base_weight": 1, "base_color": [0.8, 0.8, 0.8], "base_diffuse_roughness": 0, "base_metalness": 0,
        "specular_weight": 1, "specular_color": [1, 1, 1], "specular_roughness": 0.3, "specular_roughness_anisotropy": 0, "specular_ior": 1.5,
        "transmission_weight": 0, "transmission_color": [1, 1, 1], "transmission_depth": 0, "transmission_scatter": [0, 0, 0],
        "transmission_scatter_anisotropy": 0, "transmission_dispersion_scale": 0, "transmission_dispersion_abbe_number": 20,
        "subsurface_weight": 0, "subsurface_color": [0.8, 0.8, 0.8], "subsurface_radius": 1, "subsurface_radius_scale": [1, 0.5, 0.25], "subsurface_scatter_anisotropy": 0,
        "coat_weight": 0, "coat_color": [1, 1, 1], "coat_roughness": 0, "coat_roughness_anisotropy": 0, "coat_ior": 1.6, "coat_darkening": 1,
        "fuzz_weight": 0, "fuzz_color": [1, 1, 1], "fuzz_roughness": 0.5,
        "thin_film_weight": 0, "thin_film_thickness": 0.5, "thin_film_ior": 1.4,
        "emission_luminance": 0, "emission_color": [1, 1, 1], "geometry_opacity": 1, "geometry_thin_walled": false
    })
}

fn round_js(x: f64) -> f64 {
    // Math.round: half up toward +Infinity
    if x.is_finite() { (x + 0.5).floor() } else { x }
}

/// sRGB `'#rrggbb'` → linear `[r, g, b]`.
pub fn hex_to_linear(hex: &str) -> [f64; 3] {
    let h: String = hex.chars().skip(1).take(6).collect();
    let n = u32::from_str_radix(&h, 16).unwrap_or(0);
    let c = |v: u32| -> f64 {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).jpow(2.4) }
    };
    [c((n >> 16) & 255), c((n >> 8) & 255), c(n & 255)]
}

/// linear rgb → sRGB `'#rrggbb'`.
pub fn linear_to_hex(rgb: &[f64]) -> String {
    let c = |v: f64| -> String {
        let v = cc_m3d::js::min(1.0, cc_m3d::js::max(0.0, v));
        let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.jpow(1.0 / 2.4) - 0.055 };
        let n = round_js(v * 255.0) as i64;
        format!("{n:02x}")
    };
    format!("#{}{}{}", c(rgb.first().copied().unwrap_or(0.0)), c(rgb.get(1).copied().unwrap_or(0.0)), c(rgb.get(2).copied().unwrap_or(0.0)))
}

/// A JS value as a typed Value of the attribute type (role names allowed: `'point3f[]'`, `'color3f'`).
pub fn value_of(type_name: &str, x: &Value) -> Result<Value, UsdError> {
    let Some(info) = type_info(type_name) else { return Err(bad_scene(&format!("unknown type {type_name}"))) };
    let base = info.get("base").and_then(Value::as_str).unwrap_or("").to_string();
    let array = info.get("array").and_then(Value::as_bool).unwrap_or(false);
    if !array {
        let n = info.get("def").and_then(|d| d.get("n")).and_then(Value::as_f64).unwrap_or(1.0);
        if n > 1.0 {
            return Ok(v(&base, x.clone()));
        }
        return Ok(v(&base, x.clone()));
    }
    Ok(v(&format!("{base}[]"), x.clone()))
}

fn num(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}

fn arr3(a: [f64; 3]) -> Value {
    Value::Array(vec![num(a[0]), num(a[1]), num(a[2])])
}

fn f3(x: &Value, d: [f64; 3]) -> [f64; 3] {
    match x.as_array() {
        Some(a) if a.len() >= 3 => [
            a.first().and_then(Value::as_f64).unwrap_or(d[0]),
            a.get(1).and_then(Value::as_f64).unwrap_or(d[1]),
            a.get(2).and_then(Value::as_f64).unwrap_or(d[2]),
        ],
        _ => d,
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = cc_m3d::js::hypot3(v[0], v[1], v[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [v[0] / l, v[1] / l, v[2] / l]
}

/// A frame at `at` whose −Z points along `dir` (cameras and lights look down −Z), +Y as close to `up` as it can be.
pub fn frame_looking_along(at: [f64; 3], dir: [f64; 3], up: [f64; 3]) -> [f64; 16] {
    let z = norm([-dir[0], -dir[1], -dir[2]]);
    let mut x = cross(up, z);
    if cc_m3d::js::hypot3(x[0], x[1], x[2]) < 1e-9 {
        x = cross([0.0, 1.0, 0.0], z);
    }
    if cc_m3d::js::hypot3(x[0], x[1], x[2]) < 1e-9 {
        x = cross([1.0, 0.0, 0.0], z);
    }
    let x = norm(x);
    let y = cross(z, x);
    [x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, at[0], at[1], at[2], 1.0]
}

fn is_identity(m: &[f64; 16]) -> bool {
    (0..16).all(|i| (m[i] - if i % 5 == 0 { 1.0 } else { 0.0 }).abs() <= 0.0)
}

fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len()
                && x.iter().zip(y).all(|(p, q)| {
                    let (p, q) = (p.as_f64().unwrap_or(f64::NAN), q.as_f64().unwrap_or(f64::NAN));
                    (p - q).abs() < 1e-9
                })
        }
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}

/// The builder: `new UsdBuilder({ app, appVersion, source, doc, metersPerUnit, upAxis, root, kind })`.
#[derive(Clone, Debug)]
pub struct UsdBuilder {
    pub layer: Value,
    pub root: String,
    looks: Option<String>,
    materials: Map<String, Value>,
    names: std::collections::HashMap<String, std::collections::HashSet<String>>,
}

impl UsdBuilder {
    pub fn new(opts: &Value) -> Result<Self, UsdError> {
        let s = |k: &str, d: &str| opts.get(k).and_then(Value::as_str).map_or(d.to_string(), str::to_string);
        let app = s("app", "CadCraft");
        let app_version = s("appVersion", "");
        let source = s("source", "");
        let doc = s("doc", "");
        let mpu = opts.get("metersPerUnit").and_then(Value::as_f64).unwrap_or(1.0);
        let up_axis = s("upAxis", "Z");
        let root = s("root", "World");
        let kind = s("kind", "assembly");
        let mut layer = new_layer();
        layer_set_meta(&mut layer, "defaultPrim", v("token", json!(root)));
        layer_set_meta(&mut layer, "metersPerUnit", v("double", num(mpu)));
        layer_set_meta(&mut layer, "upAxis", v("token", json!(up_axis)));
        if !doc.is_empty() {
            layer_set_meta(&mut layer, "documentation", v("string", json!(doc)));
        }
        let mut cad = Map::new();
        cad.insert("app".into(), v("string", json!(app)));
        cad.insert("convention".into(), v("string", json!("cadcraft-usd-1")));
        if !app_version.is_empty() {
            cad.insert("appVersion".into(), v("string", json!(app_version)));
        }
        if !source.is_empty() {
            let base = source.rsplit(['/', '\\']).next().unwrap_or(&source);
            cad.insert("source".into(), v("string", json!(base)));
        }
        let mut cld = Map::new();
        cld.insert("cadcraft".into(), v("dictionary", Value::Object(cad)));
        layer_set_meta(&mut layer, "customLayerData", v("dictionary", Value::Object(cld)));
        let r = add_prim(&mut layer, "/", &root, &json!({ "typeName": "Xform" }))?;
        if !kind.is_empty() {
            layer_set(&mut layer, &r, "kind", v("token", json!(kind)));
        }
        Ok(UsdBuilder { layer, root: r, looks: None, materials: Map::new(), names: std::collections::HashMap::new() })
    }

    /// A free identifier for a child of `parent`.
    pub fn unique(&mut self, parent: &str, wanted: &str) -> String {
        let base = identifier(wanted);
        let used = self.names.entry(parent.to_string()).or_insert_with(|| {
            layer_get(&self.layer, parent, "primChildren", json!([]))
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        });
        let mut n = base.clone();
        let mut k = 2u64;
        while used.contains(&n) {
            n = format!("{base}_{k}");
            k += 1;
        }
        used.insert(n.clone());
        n
    }

    pub fn prim(&mut self, parent: &str, name: &str, type_name: &str, opts: &Value) -> Result<String, UsdError> {
        let id = self.unique(parent, name);
        let specifier = opts.get("specifier").and_then(Value::as_str).unwrap_or("def");
        let mut o = Map::new();
        o.insert("typeName".into(), json!(type_name));
        o.insert("specifier".into(), json!(specifier));
        if let Some(f) = opts.get("fields") {
            o.insert("fields".into(), f.clone());
        }
        let p = add_prim(&mut self.layer, parent, &id, &Value::Object(o))?;
        if let Some(k) = opts.get("kind").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            layer_set(&mut self.layer, &p, "kind", v("token", json!(k)));
        }
        if let Some(dn) = opts.get("displayName").and_then(Value::as_str) {
            if dn != id {
                layer_set(&mut self.layer, &p, "displayName", v("string", json!(dn)));
            }
        }
        Ok(p)
    }

    /// `b.attr(p, name, typeName, value, opts)`: any attribute (`value` is the plain JS value, typed here).
    pub fn attr(&mut self, p: &str, name: &str, type_name: &str, value: Option<&Value>, opts: &Value) -> Result<String, UsdError> {
        let typed = match value {
            None | Some(Value::Null) => None,
            Some(x) => Some(value_of(type_name, x)?),
        };
        add_attr(&mut self.layer, p, name, type_name, typed.as_ref(), opts)
    }

    /// A 16-number matrix as one `xformOp:transform`.
    pub fn set_matrix(&mut self, p: &str, m: Option<&[f64; 16]>, opts: &Value) -> Result<(), UsdError> {
        let Some(m) = m.filter(|m| !is_identity(m)) else { return Ok(()) };
        let vals: Vec<Value> = m.iter().map(|&x| num(x)).collect();
        self.attr(p, "xformOp:transform", "matrix4d", Some(&Value::Array(vals)), &json!({}))?;
        self.attr(p, "xformOpOrder", "token[]", Some(&json!(["xformOp:transform"])), &json!({ "uniform": true }))?;
        let _ = opts;
        Ok(())
    }

    /// `b.group(parent, name, opts)` → path.
    pub fn group(&mut self, parent: &str, name: &str, opts: &Value) -> Result<String, UsdError> {
        let ty = opts.get("type").and_then(Value::as_str).unwrap_or("Xform");
        let display = opts.get("displayName").and_then(Value::as_str).unwrap_or(name);
        let mut o = Map::new();
        o.insert("specifier".into(), json!("def"));
        if let Some(k) = opts.get("kind") {
            o.insert("kind".into(), k.clone());
        }
        o.insert("displayName".into(), json!(display));
        let p = self.prim(parent, name, ty, &Value::Object(o))?;
        self.common(&p, opts)?;
        Ok(p)
    }

    fn common(&mut self, p: &str, opts: &Value) -> Result<(), UsdError> {
        if let Some(m) = opts.get("matrix").and_then(Value::as_array) {
            let mut a = [0.0f64; 16];
            for (i, x) in m.iter().take(16).enumerate() {
                a[i] = x.as_f64().unwrap_or(0.0);
            }
            self.set_matrix(p, Some(&a), &json!({}))?;
        }
        if opts.get("visible").and_then(Value::as_bool) == Some(false) {
            self.attr(p, "visibility", "token", Some(&json!("invisible")), &json!({}))?;
        }
        if let Some(purpose) = opts.get("purpose").and_then(Value::as_str) {
            self.attr(p, "purpose", "token", Some(&json!(purpose)), &json!({ "uniform": true }))?;
        }
        if opts.get("instanceable").and_then(Value::as_bool) == Some(true) {
            layer_set(&mut self.layer, p, "instanceable", v("bool", json!(true)));
        }
        if let Some(refs) = opts.get("references").and_then(Value::as_array) {
            let items: Vec<Value> = refs
                .iter()
                .filter_map(|r| r.as_str())
                .map(|r| json!({ "asset": "", "prim": r, "offset": { "offset": 0, "scale": 1 }, "customData": {} }))
                .collect();
            layer_set(&mut self.layer, p, "references", v("listop:reference", json!({ "explicit": false, "prependedItems": items })));
        }
        if let Some(attrs) = opts.get("attrs").and_then(Value::as_object) {
            for (n, spec) in attrs {
                if let Some(a) = spec.as_array() {
                    let t = a.first().and_then(Value::as_str).unwrap_or("string");
                    let val = a.get(1);
                    let o = a.get(2).cloned().unwrap_or_else(|| json!({}));
                    self.attr(p, n, t, val, &o)?;
                }
            }
        }
        if let Some(api) = opts.get("api").and_then(Value::as_array) {
            layer_set(&mut self.layer, p, "apiSchemas", v("listop:token", json!({ "explicit": false, "prependedItems": api })));
        }
        Ok(())
    }

    /// `b.mesh(parent, name, geo, opts)` → path.
    pub fn mesh(&mut self, parent: &str, name: &str, geo: &Value, opts: &Value) -> Result<String, UsdError> {
        let display = opts.get("displayName").and_then(Value::as_str).unwrap_or(name);
        let p = self.prim(parent, name, "Mesh", &json!({ "displayName": display }))?;
        let pts: Vec<f64> =
            geo.get("points").and_then(Value::as_array).map_or_else(Vec::new, |a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect());
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for chunk in pts.chunks_exact(3) {
            for c in 0..3 {
                lo[c] = cc_m3d::js::min(lo[c], chunk[c]);
                hi[c] = cc_m3d::js::max(hi[c], chunk[c]);
            }
        }
        if pts.is_empty() {
            lo = [0.0; 3];
            hi = [0.0; 3];
        }
        let pts_val = Value::Array(pts.iter().map(|&x| num(x)).collect());
        let extent = Value::Array(vec![num(lo[0]), num(lo[1]), num(lo[2]), num(hi[0]), num(hi[1]), num(hi[2])]);
        self.attr(&p, "extent", "float3[]", Some(&extent), &json!({}))?;
        let counts = geo.get("counts").cloned().unwrap_or_else(|| json!([]));
        let indices = geo.get("indices").cloned().unwrap_or_else(|| json!([]));
        self.attr(&p, "faceVertexCounts", "int[]", Some(&counts), &json!({}))?;
        self.attr(&p, "faceVertexIndices", "int[]", Some(&indices), &json!({}))?;
        if let Some(h) = geo.get("holes").and_then(Value::as_array).filter(|a| !a.is_empty()) {
            self.attr(&p, "holeIndices", "int[]", Some(&Value::Array(h.clone())), &json!({}))?;
        }
        self.attr(&p, "points", "point3f[]", Some(&pts_val), &json!({}))?;
        if let Some(nrm) = geo.get("normals").filter(|n| !n.is_null()) {
            let interp = nrm.get("interp").and_then(Value::as_str).unwrap_or("faceVarying");
            let meta = json!({ "meta": { "interpolation": v("token", json!(interp)) } });
            self.attr(&p, "normals", "normal3f[]", nrm.get("values"), &meta)?;
        }
        if let Some(uvs) = geo.get("uvs").and_then(Value::as_array) {
            for uv in uvs {
                let un = uv.get("name").and_then(Value::as_str).unwrap_or("st");
                let pn = format!("primvars:{un}");
                let interp = uv.get("interp").and_then(Value::as_str).unwrap_or("faceVarying");
                let meta = json!({ "meta": { "interpolation": v("token", json!(interp)) } });
                self.attr(&p, &pn, "texCoord2f[]", uv.get("values"), &meta)?;
                if let Some(ix) = uv.get("indices").filter(|x| !x.is_null()) {
                    self.attr(&p, &format!("{pn}:indices"), "int[]", Some(ix), &json!({}))?;
                }
            }
        }
        if let Some(col) = geo.get("colors").filter(|c| !c.is_null()) {
            let interp = col.get("interp").and_then(Value::as_str).unwrap_or("uniform");
            let meta = json!({ "meta": { "interpolation": v("token", json!(interp)) } });
            self.attr(&p, "primvars:displayColor", "color3f[]", col.get("values"), &meta)?;
        }
        if let Some(cr) = geo.get("creases").filter(|c| !c.is_null()) {
            let has = cr.get("indices").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
            if has {
                self.attr(&p, "creaseIndices", "int[]", cr.get("indices"), &json!({}))?;
                self.attr(&p, "creaseLengths", "int[]", cr.get("lengths"), &json!({}))?;
                self.attr(&p, "creaseSharpnesses", "float[]", cr.get("sharpness"), &json!({}))?;
            }
        }
        let subdiv = geo.get("subdivision").and_then(Value::as_str).unwrap_or("none");
        self.attr(&p, "subdivisionScheme", "token", Some(&json!(subdiv)), &json!({ "uniform": true }))?;
        if geo.get("doubleSided").and_then(Value::as_bool) == Some(true) {
            self.attr(&p, "doubleSided", "bool", Some(&json!(true)), &json!({ "uniform": true }))?;
        }
        self.common(&p, opts)?;
        if let Some(m) = opts.get("material").and_then(Value::as_str).filter(|m| !m.is_empty()) {
            self.bind(&p, m)?;
        }
        if let Some(subsets) = opts.get("subsets").and_then(Value::as_array) {
            for s in subsets {
                let sn = s.get("name").and_then(Value::as_str).unwrap_or("subset");
                let sp = self.prim(&p, sn, "GeomSubset", &json!({}))?;
                self.attr(&sp, "elementType", "token", Some(&json!("face")), &json!({ "uniform": true }))?;
                self.attr(&sp, "familyName", "token", Some(&json!("materialBind")), &json!({ "uniform": true }))?;
                self.attr(&sp, "indices", "int[]", s.get("faces"), &json!({}))?;
                if let Some(m) = s.get("material").and_then(Value::as_str).filter(|m| !m.is_empty()) {
                    self.bind(&sp, m)?;
                }
            }
            if !subsets.is_empty() {
                self.attr(
                    &p,
                    "subsetFamily:materialBind:familyType",
                    "token",
                    Some(&json!("nonOverlapping")),
                    &json!({ "uniform": true }),
                )?;
            }
        }
        Ok(p)
    }

    /// Bind a material relationship (and mark MaterialBindingAPI).
    pub fn bind(&mut self, p: &str, material: &str) -> Result<(), UsdError> {
        let cur = field_or_null(&self.layer, p, "apiSchemas");
        let items: Vec<Value> = cur
            .get("v")
            .and_then(|vv| vv.get("prependedItems").or_else(|| vv.get("explicitItems")))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !items.iter().any(|x| x.as_str() == Some("MaterialBindingAPI")) {
            let mut all = items.clone();
            all.push(json!("MaterialBindingAPI"));
            layer_set(&mut self.layer, p, "apiSchemas", v("listop:token", json!({ "explicit": false, "prependedItems": all })));
        }
        add_rel(&mut self.layer, p, "material:binding", Some(&json!([material])), &json!({}))?;
        Ok(())
    }

    /// `/World/Looks/<name>`: OpenPBR (MaterialX) + a UsdPreviewSurface fallback; the same name → the same material.
    pub fn material(
        &mut self,
        name: &str,
        params: &Value,
        texture: Option<&Value>,
        display_name: Option<&str>,
    ) -> Result<String, UsdError> {
        if let Some(m) = self.materials.get(name).and_then(Value::as_str) {
            return Ok(m.to_string());
        }
        if self.looks.is_none() {
            let l = self.prim(&self.root.clone(), "Looks", "Scope", &json!({ "specifier": "def" }))?;
            self.looks = Some(l);
        }
        let looks = self.looks.clone().unwrap_or_default();
        let dn = display_name.unwrap_or(name);
        let m = self.prim(&looks, name, "Material", &json!({ "displayName": dn }))?;
        self.materials.insert(name.to_string(), json!(m));
        let pbr = self.prim(&m, "OpenPBR", "Shader", &json!({ "specifier": "def" }))?;
        self.attr(&pbr, "info:id", "token", Some(&json!("ND_open_pbr_surface_surfaceshader")), &json!({ "uniform": true }))?;
        let defaults = openpbr_defaults();
        for (k, t) in OPENPBR_TYPES {
            let Some(val) = params.get(k).filter(|x| !x.is_null()) else { continue };
            if same_value(val, &defaults[k]) {
                continue;
            }
            self.attr(&pbr, &format!("inputs:{k}"), t, Some(val), &json!({}))?;
        }
        self.attr(&pbr, "outputs:out", "token", None, &json!({}))?;
        let prev = self.prim(&m, "Preview", "Shader", &json!({ "specifier": "def" }))?;
        self.attr(&prev, "info:id", "token", Some(&json!("UsdPreviewSurface")), &json!({ "uniform": true }))?;
        let g = |k: &str| -> Value {
            params.get(k).filter(|x| !x.is_null()).cloned().unwrap_or_else(|| defaults.get(k).cloned().unwrap_or(Value::Null))
        };
        let bw = g("base_weight").as_f64().unwrap_or(1.0);
        let bc = g("base_color");
        let bc_vals: Vec<f64> = bc.as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.8) * bw).collect();
        let bc_v = Value::Array(bc_vals.iter().map(|&x| num(x)).collect());
        self.attr(&prev, "inputs:diffuseColor", "color3f", Some(&bc_v), &json!({}))?;
        self.attr(&prev, "inputs:metallic", "float", Some(&g("base_metalness")), &json!({}))?;
        self.attr(&prev, "inputs:roughness", "float", Some(&g("specular_roughness")), &json!({}))?;
        self.attr(&prev, "inputs:ior", "float", Some(&g("specular_ior")), &json!({}))?;
        if g("geometry_opacity").as_f64().unwrap_or(1.0) < 1.0 {
            self.attr(&prev, "inputs:opacity", "float", Some(&g("geometry_opacity")), &json!({}))?;
        }
        if g("transmission_weight").as_f64().unwrap_or(0.0) > 0.0 {
            let o = cc_m3d::js::max(0.05, 1.0 - g("transmission_weight").as_f64().unwrap_or(0.0));
            self.attr(&prev, "inputs:opacity", "float", Some(&num(o)), &json!({}))?;
        }
        if g("coat_weight").as_f64().unwrap_or(0.0) > 0.0 {
            self.attr(&prev, "inputs:clearcoat", "float", Some(&g("coat_weight")), &json!({}))?;
            self.attr(&prev, "inputs:clearcoatRoughness", "float", Some(&g("coat_roughness")), &json!({}))?;
        }
        if g("emission_luminance").as_f64().unwrap_or(0.0) > 0.0 {
            self.attr(&prev, "inputs:emissiveColor", "color3f", Some(&g("emission_color")), &json!({}))?;
        }
        self.attr(&prev, "outputs:surface", "token", None, &json!({}))?;
        if let Some(tx) = texture.filter(|t| !t.is_null()) {
            self.preview_texture(&m, &prev, tx)?;
        }
        add_attr(&mut self.layer, &m, "outputs:mtlx:surface", "token", None, &json!({ "connect": format!("{pbr}.outputs:out") }))?;
        add_attr(&mut self.layer, &m, "outputs:surface", "token", None, &json!({ "connect": format!("{prev}.outputs:surface") }))?;
        Ok(m)
    }

    /// A base-colour picture on the preview surface (uv set `st`).
    fn preview_texture(&mut self, m: &str, prev: &str, texture: &Value) -> Result<(), UsdError> {
        let file = texture.get("file").and_then(Value::as_str).unwrap_or("");
        let reader = self.prim(m, "UV", "Shader", &json!({ "specifier": "def" }))?;
        self.attr(&reader, "info:id", "token", Some(&json!("UsdPrimvarReader_float2")), &json!({ "uniform": true }))?;
        self.attr(&reader, "inputs:varname", "token", Some(&json!("st")), &json!({}))?;
        self.attr(&reader, "outputs:result", "float2", None, &json!({}))?;
        let tex = self.prim(m, "BaseColor", "Shader", &json!({ "specifier": "def" }))?;
        self.attr(&tex, "info:id", "token", Some(&json!("UsdUVTexture")), &json!({ "uniform": true }))?;
        self.attr(&tex, "inputs:file", "asset", Some(&json!(file)), &json!({}))?;
        add_attr(&mut self.layer, &tex, "inputs:st", "float2", None, &json!({ "connect": format!("{reader}.outputs:result") }))?;
        if let Some(sc) = texture.get("scale").and_then(Value::as_array).filter(|s| s.len() >= 3) {
            let vals: Vec<Value> = sc.iter().take(3).cloned().chain(std::iter::once(json!(1))).collect();
            self.attr(&tex, "inputs:scale", "float4", Some(&Value::Array(vals)), &json!({}))?;
        }
        self.attr(&tex, "inputs:wrapS", "token", Some(&json!("repeat")), &json!({}))?;
        self.attr(&tex, "inputs:wrapT", "token", Some(&json!("repeat")), &json!({}))?;
        self.attr(&tex, "outputs:rgb", "float3", None, &json!({}))?;
        let target = format!("{prev}.inputs:diffuseColor");
        if let Some(spec) = self.layer.get_mut("specs").and_then(|s| s.get_mut(&target)).and_then(Value::as_object_mut) {
            if let Some(fields) = spec.get_mut("fields").and_then(Value::as_object_mut) {
                fields.remove("default");
            }
        }
        layer_set(
            &mut self.layer,
            &target,
            "connectionPaths",
            v("listop:path", json!({ "explicit": true, "explicitItems": [format!("{tex}.outputs:rgb")] })),
        );
        Ok(())
    }

    /// A material with only base_color (sRGB hex → linear); named `Color_<rrggbb>`.
    pub fn color_material(&mut self, hex: &str) -> Result<String, UsdError> {
        let h = hex.to_lowercase();
        let suffix: String = h.chars().skip(1).collect();
        let lin = hex_to_linear(&h);
        let params = json!({ "base_color": [num(lin[0]), num(lin[1]), num(lin[2])], "specular_roughness": 0.6 });
        self.material(&format!("Color_{suffix}"), &params, None, None)
    }

    /// A lamp (ModelCraft's `{kind point|spot|area, p, dir, color, lumens, angle, size, on, name}`) under a parent.
    pub fn lamp(&mut self, parent: &str, name: &str, l: &Value) -> Result<String, UsdError> {
        let kind = l.get("kind").and_then(Value::as_str).unwrap_or("point");
        let ty = if kind == "area" { "RectLight" } else { "SphereLight" };
        let dn = l.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(name);
        let p = self.prim(parent, name, ty, &json!({ "displayName": dn }))?;
        let at = f3(l.get("p").unwrap_or(&Value::Null), [0.0; 3]);
        let dir = f3(l.get("dir").unwrap_or(&Value::Null), [0.0, 0.0, -1.0]);
        let m = frame_looking_along(at, dir, [0.0, 0.0, 1.0]);
        self.set_matrix(&p, Some(&m), &json!({}))?;
        let color = l.get("color").and_then(Value::as_str).unwrap_or("#ffffff");
        let rgb = hex_to_linear(color);
        self.attr(&p, "inputs:color", "color3f", Some(&Value::Array(vec![num(rgb[0]), num(rgb[1]), num(rgb[2])])), &json!({}))?;
        let size = l.get("size");
        let sw = size.and_then(|s| s.get(0)).and_then(Value::as_f64).unwrap_or(0.0);
        let sh = size.and_then(|s| s.get(1)).and_then(Value::as_f64).unwrap_or(0.0);
        let area = if kind == "area" { sw * sh } else { cc_m3d::js::max(1e-6, 4.0 * std::f64::consts::PI * (sw / 2.0).jpow(2.0)) };
        let lumens = l.get("lumens").and_then(Value::as_f64).unwrap_or(0.0);
        let intensity = lumens / (683.0 * area * std::f64::consts::PI);
        self.attr(&p, "inputs:intensity", "float", Some(&num(intensity)), &json!({}))?;
        if kind == "area" {
            self.attr(&p, "inputs:width", "float", Some(&num(sw)), &json!({}))?;
            self.attr(&p, "inputs:height", "float", Some(&num(sh)), &json!({}))?;
        } else {
            self.attr(&p, "inputs:radius", "float", Some(&num(sw / 2.0)), &json!({}))?;
        }
        if kind == "spot" {
            let angle = l.get("angle").and_then(Value::as_f64).unwrap_or(60.0);
            layer_set(&mut self.layer, &p, "apiSchemas", v("listop:token", json!({ "explicit": false, "prependedItems": ["ShapingAPI"] })));
            self.attr(&p, "inputs:shaping:cone:angle", "float", Some(&num(angle / 2.0)), &json!({}))?;
        }
        if l.get("on").and_then(Value::as_bool) == Some(false) {
            self.attr(&p, "visibility", "token", Some(&json!("invisible")), &json!({}))?;
        }
        self.attr(&p, "cadcraft:lumens", "double", Some(&num(lumens)), &json!({ "custom": true }))?;
        Ok(p)
    }

    /// A camera from eye/target/fov (vertical, degrees)/persp/height.
    pub fn camera(&mut self, parent: &str, name: &str, c: &Value) -> Result<String, UsdError> {
        let p = self.prim(parent, name, "Camera", &json!({ "displayName": name }))?;
        let eye = f3(c.get("eye").unwrap_or(&Value::Null), [0.0, 0.0, 0.0]);
        let target = f3(c.get("target").unwrap_or(&Value::Null), [0.0, 0.0, -1.0]);
        let m = frame_looking_along(eye, sub(target, eye), [0.0, 0.0, 1.0]);
        self.set_matrix(&p, Some(&m), &json!({}))?;
        let va = 24.0;
        let persp = c.get("persp").and_then(Value::as_bool).unwrap_or(true);
        if !persp {
            let height = c.get("height").and_then(Value::as_f64).unwrap_or(1.0);
            self.attr(&p, "projection", "token", Some(&json!("orthographic")), &json!({}))?;
            self.attr(&p, "verticalAperture", "float", Some(&num(height * 10.0)), &json!({}))?;
            self.attr(&p, "horizontalAperture", "float", Some(&num(height * 10.0 * 1.5)), &json!({}))?;
        } else {
            let fov = c.get("fov").and_then(Value::as_f64).unwrap_or(35.0);
            self.attr(&p, "projection", "token", Some(&json!("perspective")), &json!({}))?;
            self.attr(&p, "verticalAperture", "float", Some(&num(va)), &json!({}))?;
            self.attr(&p, "horizontalAperture", "float", Some(&num(va * 1.5)), &json!({}))?;
            let tan = ((fov * std::f64::consts::PI) / 360.0).jtan();
            self.attr(&p, "focalLength", "float", Some(&num(va / 2.0 / tan)), &json!({}))?;
        }
        let d = cc_m3d::js::hypot3(target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]);
        let clip = json!([num(cc_m3d::js::max(0.01, d / 1000.0)), num(cc_m3d::js::max(1000.0, d * 100.0))]);
        self.attr(&p, "clippingRange", "float2", Some(&clip), &json!({}))?;
        Ok(p)
    }

    /// `b.write(format)`: `'usdc'` → binary bytes, anything else → USDA text bytes.
    pub fn write(&self, format: &str) -> Result<Vec<u8>, UsdError> {
        if format == "usdc" { write_usdc(&self.layer) } else { Ok(write_usda(&self.layer).into_bytes()) }
    }

    /// A `.usdz`: this layer as `scene.usdc`, then the files it names.
    pub fn usdz(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, UsdError> {
        let mut entries = vec![("scene.usdc".to_string(), write_usdc(&self.layer)?)];
        entries.extend(files.iter().cloned());
        write_usdz(&entries)
    }
}
