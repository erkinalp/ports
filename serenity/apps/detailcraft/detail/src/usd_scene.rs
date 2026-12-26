//! scene.js — a composed stage (stage.js) as a plain scene an app can import: a tree of groups and meshes in metres,
//! Z up, with instanced prims sharing one prototype, PointInstancers expanded to placements, materials as OpenPBR
//! parameters (read from an OpenPBR or MaterialX standard-surface shader, else converted from UsdPreviewSurface), lamps
//! and cameras. What the scene keeps of each prim's own data: its `ifc:*` and `cadcraft:*` attributes, plain. DOM-free.
//!
//! `scene_of(stage, opts)` → `{root, protos, materials, lights, cameras, notes, frame}`.
//! Ported from `modelcraft-v0.16.0/app/usd/scene.js`.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::usd_geom::{
    IDENTITY, local_matrix, mesh_of, mul, prim_at, purpose_of, quat_matrix, stage_frame, value_at, visible_of, world_matrix,
};
use crate::usd_sdf::path as P;
use serde_json::{Map, Value, json};

const LIGHTS: [(&str, &str); 6] = [
    ("SphereLight", "point"),
    ("RectLight", "area"),
    ("DiskLight", "area"),
    ("DistantLight", "distant"),
    ("DomeLight", "dome"),
    ("CylinderLight", "area"),
];
const GEOM: [&str; 7] = ["Mesh", "Cube", "Sphere", "Cylinder", "Cone", "Capsule", "Plane"];

fn is_geom(t: &str) -> bool {
    GEOM.contains(&t)
}

fn light_kind(t: &str) -> Option<&'static str> {
    LIGHTS.iter().find(|(n, _)| *n == t).map(|(_, k)| *k)
}

fn prop<'a>(prim: &'a Value, name: &str) -> Option<&'a Value> {
    prim.get("props")?.get(name)
}

fn meta_v<'a>(prim: &'a Value, name: &str) -> Option<&'a Value> {
    prim.get("meta")?.get(name)?.get("v")
}

fn token_meta(prim: &Value, name: &str, d: &str) -> String {
    meta_v(prim, name).and_then(Value::as_str).unwrap_or(d).to_string()
}

fn val(prim: &Value, name: &str, time: Option<f64>) -> Option<Value> {
    value_at(prop(prim, name), time)
}

fn val_v(prim: &Value, name: &str, time: Option<f64>) -> Option<Value> {
    val(prim, name, time).and_then(|x| x.get("v").cloned())
}

fn prim_path(prim: &Value) -> String {
    prim.get("path").and_then(Value::as_str).unwrap_or("").to_string()
}

fn prim_name(prim: &Value) -> String {
    prim.get("name").and_then(Value::as_str).unwrap_or("").to_string()
}

fn prim_type(prim: &Value) -> String {
    prim.get("typeName").and_then(Value::as_str).unwrap_or("").to_string()
}

fn children_of(prim: &Value) -> &[Value] {
    prim.get("children").and_then(Value::as_array).map_or(&[], |a| a.as_slice())
}

fn f64s(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0)).collect()
}

fn nv(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}

struct SceneBuilder<'a> {
    stage: &'a Value,
    frame: [f64; 16],
    time: Option<f64>,
    purposes: Vec<String>,
    materials: Map<String, Value>,
    protos: Map<String, Value>,
    lights: Vec<Value>,
    cameras: Vec<Value>,
    notes: Vec<String>,
}

fn ident_val() -> Value {
    Value::Array(IDENTITY.iter().map(|&x| nv(x)).collect())
}

impl<'a> SceneBuilder<'a> {
    fn keep(&self, prim: &Value) -> bool {
        let defined = prim.get("defined").and_then(Value::as_bool).unwrap_or(false);
        let active = prim.get("active").and_then(Value::as_bool).unwrap_or(false);
        if !defined || !active {
            return false;
        }
        let p = purpose_of(self.stage, &prim_path(prim));
        self.purposes.iter().any(|x| *x == p)
    }

    fn material_at(&mut self, path: &str) -> Option<String> {
        if path.is_empty() {
            return None;
        }
        if self.materials.contains_key(path) {
            return Some(path.to_string());
        }
        self.read_material(path)
    }

    fn binding_of(&mut self, prim: &Value) -> Option<String> {
        let mut p = prim_path(prim);
        while !p.is_empty() && p != "/" {
            if let Some(pr) = prim_at(self.stage, &p) {
                if let Some(rel) = prop(pr, "material:binding") {
                    let targets = f64s_or_strs(rel.get("targets"));
                    if let Some(t) = targets.first() {
                        return self.material_at(t);
                    }
                }
            }
            let next = P::parent(&p);
            if next == p {
                break;
            }
            p = next;
        }
        None
    }

    fn mesh_with_materials(&mut self, prim: &Value) -> Option<Value> {
        let t = self.time;
        let mut m = mesh_of(prim, t)?;
        let mut mats: Vec<Value> = Vec::new();
        let whole = self.binding_of(prim);
        let subsets: Vec<Value> = children_of(prim)
            .iter()
            .filter(|c| {
                prim_type(c) == "GeomSubset"
                    && val_v(c, "familyName", t).and_then(|x| x.as_str().map(str::to_string)) == Some("materialBind".to_string())
            })
            .cloned()
            .collect();
        if !subsets.is_empty() {
            let nf = m.get("counts").and_then(Value::as_array).map_or(0, Vec::len);
            let mut fm: Vec<i64> = vec![-1; nf];
            if let Some(w) = &whole {
                mats.push(json!(w));
                for x in fm.iter_mut() {
                    *x = 0;
                }
            }
            for s in &subsets {
                let rel = prop(s, "material:binding");
                let targets = rel.map(|r| f64s_or_strs(r.get("targets"))).unwrap_or_default();
                let mat = match targets.first() {
                    Some(t0) => self.material_at(t0),
                    None => None,
                };
                let Some(mat) = mat else { continue };
                let mut k = mats.iter().position(|x| x.as_str() == Some(mat.as_str()));
                if k.is_none() {
                    mats.push(json!(mat));
                    k = Some(mats.len() - 1);
                }
                let k = k.unwrap_or(0) as i64;
                if let Some(iv) = val(s, "indices", t).and_then(|x| x.get("v").cloned()) {
                    for f in f64s(Some(&iv)) {
                        let fi = f as i64;
                        if fi >= 0 && (fi as usize) < fm.len() {
                            fm[fi as usize] = k;
                        }
                    }
                }
            }
            if let Some(o) = m.as_object_mut() {
                o.insert("materials".into(), Value::Array(mats));
                o.insert("faceMaterials".into(), Value::Array(fm.into_iter().map(|x| json!(x)).collect()));
            }
        } else if let Some(w) = whole {
            mats.push(json!(w));
            if let Some(o) = m.as_object_mut() {
                o.insert("materials".into(), Value::Array(mats));
                o.insert("faceMaterials".into(), Value::Null);
            }
        } else if let Some(o) = m.as_object_mut() {
            o.insert("materials".into(), json!([]));
            o.insert("faceMaterials".into(), Value::Null);
        }
        Some(m)
    }

    fn data_of(&self, prim: &Value) -> Value {
        let mut out = Map::new();
        if let Some(props) = prim.get("props").and_then(Value::as_object) {
            for (n, p) in props {
                if p.get("kind").and_then(Value::as_str) != Some("attribute") {
                    continue;
                }
                if !(n.starts_with("ifc:") || n.starts_with("cadcraft:")) {
                    continue;
                }
                if let Some(v) = value_at(Some(p), self.time) {
                    if let Some(vv) = v.get("v") {
                        out.insert(n.clone(), vv.clone());
                    }
                }
            }
        }
        Value::Object(out)
    }

    fn light_of(&self, prim: &Value, w: [f64; 16], data: &Value) -> Value {
        let t = self.time;
        let g = |n: &str, d: Value| -> Value {
            let v = val_v(prim, &format!("inputs:{n}"), t).or_else(|| val_v(prim, n, t));
            v.unwrap_or(d)
        };
        let api: Vec<String> = meta_v(prim, "apiSchemas")
            .and_then(|x| x.get("v"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect();
        let ty = prim_type(prim);
        let mut kind = light_kind(&ty).unwrap_or("point").to_string();
        if kind == "point" && (api.iter().any(|x| x == "ShapingAPI") || prop(prim, "inputs:shaping:cone:angle").is_some()) {
            kind = "spot".to_string();
        }
        let angle = g("shaping:cone:angle", json!(90)).as_f64().unwrap_or(90.0) * 2.0;
        json!({
            "path": prim_path(prim),
            "name": meta_v(prim, "displayName").and_then(Value::as_str).map_or_else(|| prim_name(prim), str::to_string),
            "kind": kind,
            "matrix": w.iter().map(|&x| nv(x)).collect::<Vec<_>>(),
            "color": g("color", json!([1, 1, 1])),
            "intensity": g("intensity", json!(1)),
            "exposure": g("exposure", json!(0)),
            "radius": g("radius", json!(0.5)),
            "width": g("width", json!(1)),
            "height": g("height", json!(1)),
            "angle": angle,
            "on": visible_of(self.stage, &prim_path(prim), t),
            "data": data,
        })
    }

    fn camera_of(&self, prim: &Value, w: [f64; 16], mpu: f64) -> Value {
        let t = self.time;
        let g = |n: &str, d: Value| -> Value { val_v(prim, n, t).unwrap_or(d) };
        let projection = g("projection", json!("perspective"));
        let persp = projection.as_str() != Some("orthographic");
        let va = g("verticalAperture", json!(15.2908)).as_f64().unwrap_or(15.2908);
        let fl = g("focalLength", json!(50)).as_f64().unwrap_or(50.0);
        let fov = (2.0 * (va / 2.0 / fl).atan() * 180.0) / std::f64::consts::PI;
        let height = (va / 10.0) * if mpu > 0.0 { mpu } else { 0.01 };
        json!({
            "path": prim_path(prim),
            "name": meta_v(prim, "displayName").and_then(Value::as_str).map_or_else(|| prim_name(prim), str::to_string),
            "matrix": w.iter().map(|&x| nv(x)).collect::<Vec<_>>(),
            "persp": persp,
            "fov": fov,
            "height": height,
        })
    }

    fn find_prim(&self, path: &str) -> Option<Value> {
        prim_at(self.stage, path).cloned()
    }

    fn point_instances(&mut self, prim: &Value, node: &mut Value, targets: &[String]) {
        let t = self.time;
        let idx = f64s(val_v(prim, "protoIndices", t).as_ref());
        let pos = f64s(val_v(prim, "positions", t).as_ref());
        let ori = val_v(prim, "orientations", t).or_else(|| val_v(prim, "orientationsf", t)).map(|v| f64s(Some(&v)));
        let sc = val_v(prim, "scales", t).map(|v| f64s(Some(&v)));
        let mut keys: Vec<Option<String>> = Vec::new();
        for target in targets {
            let key = format!("pi|{target}");
            if !self.protos.contains_key(&key) {
                let p = self.find_prim(target);
                let pname = p.as_ref().map(prim_name).unwrap_or_else(|| "Prototype".to_string());
                let mut proto = json!({
                    "path": key, "name": pname, "displayName": pname, "type": "Xform", "kind": "",
                    "matrix": ident_val(), "visible": true, "children": [], "mesh": null, "proto": null, "data": {}, "material": null
                });
                if let Some(p) = p {
                    if let Some(mut k) = self.build(&p, true) {
                        if let Some(o) = k.as_object_mut() {
                            o.insert("matrix".into(), ident_val());
                        }
                        if let Some(ch) = proto.get_mut("children").and_then(Value::as_array_mut) {
                            ch.push(k);
                        }
                    }
                }
                if let Some(o) = proto.as_object_mut() {
                    o.insert("path".into(), json!(key));
                }
                self.protos.insert(key.clone(), proto);
            }
            keys.push(Some(key));
        }
        for i in 0..idx.len() {
            let ii = idx.get(i).copied().unwrap_or(-1.0);
            if ii < 0.0 {
                continue;
            }
            let kk = match keys.get(ii as usize).and_then(|x| x.clone()) {
                Some(k) => k,
                None => continue,
            };
            if pos.len() < (i + 1) * 3 {
                continue;
            }
            let mut m: [f64; 16] =
                [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2], 1.0];
            if let Some(o) = &ori {
                if o.len() >= (i + 1) * 4 {
                    let mut r = quat_matrix([o[i * 4], o[i * 4 + 1], o[i * 4 + 2], o[i * 4 + 3]]);
                    r[12] = pos[i * 3];
                    r[13] = pos[i * 3 + 1];
                    r[14] = pos[i * 3 + 2];
                    m = r;
                }
            }
            if let Some(s) = &sc {
                if s.len() >= (i + 1) * 3 {
                    let sm: [f64; 16] =
                        [s[i * 3], 0.0, 0.0, 0.0, 0.0, s[i * 3 + 1], 0.0, 0.0, 0.0, 0.0, s[i * 3 + 2], 0.0, 0.0, 0.0, 0.0, 1.0];
                    m = mul(&m, &sm);
                }
            }
            let child = json!({
                "path": format!("{}#{}", prim_path(prim), i),
                "name": format!("instance_{i}"),
                "displayName": format!("instance {i}"),
                "type": "Xform", "kind": "",
                "matrix": m.iter().map(|&x| nv(x)).collect::<Vec<_>>(),
                "visible": true, "children": [], "mesh": null, "proto": kk, "data": {}, "material": null
            });
            if let Some(ch) = node.get_mut("children").and_then(Value::as_array_mut) {
                ch.push(child);
            }
        }
    }

    fn build(&mut self, prim: &Value, in_proto: bool) -> Option<Value> {
        if !self.keep(prim) {
            return None;
        }
        let ty = prim_type(prim);
        let name = prim_name(prim);
        if ty == "Scope" && name == "Looks" && !children_of(prim).iter().any(|c| prim_type(c) != "Material") {
            return None;
        }
        if matches!(ty.as_str(), "Material" | "Shader" | "NodeGraph" | "GeomSubset") {
            return None;
        }
        let path = prim_path(prim);
        let lm = local_matrix(prim, self.time);
        let lm_m = lm.get("m").and_then(Value::as_array).cloned().unwrap_or_default();
        let display = meta_v(prim, "displayName").and_then(Value::as_str).map_or_else(|| name.clone(), str::to_string);
        let kind = token_meta(prim, "kind", "");
        let data = self.data_of(prim);
        let mut node = json!({
            "path": path,
            "name": name,
            "displayName": display,
            "type": ty,
            "kind": kind,
            "matrix": lm_m,
            "reset": lm.get("reset").cloned().unwrap_or(json!(false)),
            "visible": visible_of(self.stage, &path, self.time),
            "children": [],
            "mesh": null,
            "proto": null,
            "data": data,
            "material": null,
        });
        if light_kind(&ty).is_some() {
            let w = world_matrix(self.stage, &path, self.time);
            let ww = mul(&self.frame, &w);
            let l = self.light_of(prim, ww, &data);
            self.lights.push(l);
            return None;
        }
        if ty == "Camera" {
            let w = world_matrix(self.stage, &path, self.time);
            let ww = mul(&self.frame, &w);
            let mpu = self.stage.pointer("/meta/metersPerUnit").and_then(Value::as_f64).unwrap_or(0.01);
            let c = self.camera_of(prim, ww, mpu);
            self.cameras.push(c);
            return None;
        }
        let ikey = prim.get("instanceKey").and_then(Value::as_str).map(str::to_string);
        if let Some(key) = &ikey {
            if !in_proto {
                if !self.protos.contains_key(key) {
                    let mut proto = node.clone();
                    if let Some(o) = proto.as_object_mut() {
                        o.insert("path".into(), json!(key));
                        o.insert("matrix".into(), ident_val());
                        o.insert("children".into(), json!([]));
                    }
                    self.protos.insert(key.clone(), proto);
                    let mut proto_children: Vec<Value> = Vec::new();
                    for c in children_of(prim) {
                        if let Some(k) = self.build(c, true) {
                            proto_children.push(k);
                        }
                    }
                    let proto_mesh = if is_geom(&ty) { self.mesh_with_materials(prim) } else { None };
                    if let Some(p) = self.protos.get_mut(key).and_then(Value::as_object_mut) {
                        p.insert("children".into(), Value::Array(proto_children));
                        if let Some(m) = proto_mesh {
                            p.insert("mesh".into(), m);
                        }
                    }
                }
                if let Some(o) = node.as_object_mut() {
                    o.insert("proto".into(), json!(key));
                }
                return Some(node);
            }
        }
        if is_geom(&ty) {
            let mesh = self.mesh_with_materials(prim);
            if mesh.is_none() {
                self.notes.push(format!("mesh {path}"));
            }
            if let Some(o) = node.as_object_mut() {
                o.insert("mesh".into(), mesh.unwrap_or(Value::Null));
            }
        }
        if ty == "PointInstancer" {
            let targets = prop(prim, "prototypes").map(|p| f64s_or_strs(p.get("targets"))).unwrap_or_default();
            self.point_instances(prim, &mut node, &targets);
            return Some(node);
        }
        let mut kids: Vec<Value> = Vec::new();
        for c in children_of(prim) {
            if let Some(k) = self.build(c, in_proto) {
                kids.push(k);
            }
        }
        if let Some(o) = node.as_object_mut() {
            o.insert("children".into(), Value::Array(kids));
        }
        Some(node)
    }

    fn read_material(&mut self, path: &str) -> Option<String> {
        let m = prim_at(self.stage, path)?.clone();
        let t = self.time;
        let name = meta_v(&m, "displayName").and_then(Value::as_str).map_or_else(|| prim_name(&m), str::to_string);
        let rec = json!({ "path": path, "name": name, "openpbr": {}, "texture": null, "from": null });
        self.materials.insert(path.to_string(), rec);
        let shader_at = |conn: Option<&Value>| -> Option<Value> {
            let c = conn?.as_str()?;
            let p = match c.rfind('.') {
                Some(i) => &c[..i],
                None => "",
            };
            prim_at(self.stage, p).cloned()
        };
        let inputs = |sh: &Value| -> Map<String, Value> {
            let mut out = Map::new();
            if let Some(props) = sh.get("props").and_then(Value::as_object) {
                for (n, p) in props {
                    let Some(k) = n.strip_prefix("inputs:") else { continue };
                    let conns = p.get("connections").and_then(Value::as_array).cloned().unwrap_or_default();
                    if let Some(c0) = conns.first() {
                        out.insert(k.to_string(), json!({ "conn": c0 }));
                    } else if let Some(v) = value_at(Some(p), t) {
                        if let Some(vv) = v.get("v") {
                            out.insert(k.to_string(), vv.clone());
                        }
                    }
                }
            }
            out
        };
        let id_of = |sh: &Value| -> String { val_v(sh, "info:id", t).and_then(|x| x.as_str().map(str::to_string)).unwrap_or_default() };
        let mx_conn =
            prop(&m, "outputs:mtlx:surface").and_then(|p| p.get("connections")).and_then(|c| c.as_array()).and_then(|a| a.first()).cloned();
        let pv_conn =
            prop(&m, "outputs:surface").and_then(|p| p.get("connections")).and_then(|c| c.as_array()).and_then(|a| a.first()).cloned();
        let mx_sh = shader_at(mx_conn.as_ref());
        let mut from: Option<&'static str> = None;
        let mut openpbr = Map::new();
        if let Some(sh) = &mx_sh {
            let id = id_of(sh);
            if id.contains("open_pbr_surface") {
                from = Some("openpbr");
                for (k, v) in inputs(sh) {
                    if !v.get("conn").is_some_and(|c| !c.is_null()) {
                        openpbr.insert(k, v);
                    }
                }
            } else if id.contains("standard_surface") {
                from = Some("standard_surface");
                for (k, v) in inputs(sh) {
                    if let Some(target) = std_to_pbr(&k) {
                        if !v.get("conn").is_some_and(|c| !c.is_null()) {
                            openpbr.insert(target.to_string(), v);
                        }
                    }
                }
            }
        }
        let mut texture: Option<Value> = None;
        if let Some(pv_sh) = shader_at(pv_conn.as_ref()) {
            if id_of(&pv_sh) == "UsdPreviewSurface" {
                let ins = inputs(&pv_sh);
                if from.is_none() {
                    from = Some("preview");
                    for (k, v) in &ins {
                        if let Some(target) = preview_to_pbr(k) {
                            if !v.get("conn").is_some_and(|c| !c.is_null()) {
                                openpbr.insert(target.to_string(), v.clone());
                            }
                        }
                    }
                    if let Some(ec) = openpbr.get("emission_color").and_then(Value::as_array) {
                        if ec.iter().any(|x| x.as_f64().unwrap_or(0.0) > 0.0) {
                            openpbr.insert("emission_luminance".into(), json!(1));
                        }
                    }
                    let sw = ins.get("useSpecularWorkflow").and_then(Value::as_f64);
                    if sw == Some(1.0) {
                        if let Some(sc) = ins.get("specularColor").filter(|x| x.is_array()) {
                            openpbr.insert("specular_color".into(), sc.clone());
                        }
                    }
                }
                if let Some(dc) = ins.get("diffuseColor") {
                    if let Some(conn) = dc.get("conn").and_then(Value::as_str).map(str::to_string) {
                        if let Some(tex) = shader_at(Some(&json!(conn))) {
                            if id_of(&tex) == "UsdUVTexture" {
                                let f = val_v(&tex, "inputs:file", t);
                                if let Some(f) = f.filter(|x| !x.is_null()) {
                                    texture = Some(f);
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(rec) = self.materials.get_mut(path).and_then(Value::as_object_mut) {
            rec.insert("openpbr".into(), Value::Object(openpbr));
            rec.insert("texture".into(), texture.unwrap_or(Value::Null));
            rec.insert("from".into(), from.map_or(Value::Null, |s| json!(s)));
        }
        Some(path.to_string())
    }
}

fn f64s_or_strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

fn preview_to_pbr(k: &str) -> Option<&'static str> {
    Some(match k {
        "diffuseColor" => "base_color",
        "metallic" => "base_metalness",
        "roughness" => "specular_roughness",
        "ior" => "specular_ior",
        "opacity" => "geometry_opacity",
        "clearcoat" => "coat_weight",
        "clearcoatRoughness" => "coat_roughness",
        "emissiveColor" => "emission_color",
        _ => return None,
    })
}

fn std_to_pbr(k: &str) -> Option<&'static str> {
    Some(match k {
        "base" => "base_weight",
        "base_color" => "base_color",
        "metalness" => "base_metalness",
        "specular" => "specular_weight",
        "specular_color" => "specular_color",
        "specular_roughness" => "specular_roughness",
        "specular_IOR" => "specular_ior",
        "transmission" => "transmission_weight",
        "transmission_color" => "transmission_color",
        "coat" => "coat_weight",
        "coat_roughness" => "coat_roughness",
        "coat_IOR" => "coat_ior",
        "sheen" => "fuzz_weight",
        "sheen_color" => "fuzz_color",
        "emission" => "emission_luminance",
        "emission_color" => "emission_color",
        "thin_walled" => "geometry_thin_walled",
        "subsurface" => "subsurface_weight",
        "subsurface_color" => "subsurface_color",
        "thin_film_thickness" => "thin_film_thickness",
        "thin_film_IOR" => "thin_film_ior",
        _ => return None,
    })
}

/// `sceneOf(stage, { time, purposes })` → the plain scene.
pub fn scene_of(stage: &Value, opts: &Value) -> Value {
    let frame = stage_frame(stage);
    let time = opts.get("time").and_then(Value::as_f64);
    let purposes: Vec<String> = opts
        .get("purposes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_else(|| vec!["default".to_string(), "render".to_string()]);
    let mut b = SceneBuilder {
        stage,
        frame,
        time,
        purposes,
        materials: Map::new(),
        protos: Map::new(),
        lights: Vec::new(),
        cameras: Vec::new(),
        notes: Vec::new(),
    };
    let mut children: Vec<Value> = Vec::new();
    if let Some(stage_children) = stage.get("root").and_then(|r| r.get("children")).and_then(Value::as_array) {
        for c in stage_children.clone() {
            if let Some(n) = b.build(&c, false) {
                children.push(n);
            }
        }
    }
    let stage_notes: Vec<Value> = stage.get("notes").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut notes = stage_notes;
    for n in b.notes {
        notes.push(json!(n));
    }
    let root = json!({
        "path": "/", "name": "", "displayName": "", "type": "", "kind": "",
        "matrix": frame.iter().map(|&x| nv(x)).collect::<Vec<_>>(),
        "visible": true, "children": children, "mesh": null, "proto": null, "data": {}, "material": null
    });
    json!({
        "root": root,
        "protos": Value::Object(b.protos),
        "materials": Value::Object(b.materials),
        "lights": b.lights,
        "cameras": b.cameras,
        "notes": notes,
        "frame": frame.iter().map(|&x| nv(x)).collect::<Vec<_>>(),
    })
}
