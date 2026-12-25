//! m3d.js — a ModelCraft kernel model written by docs/USD-CONVENTIONS.md §§ 5, 9. Duck-typed on the kernel's data.
//!
//! `write_m3d(builder, model, opts)` → `{objects, defs, prototypes}`. The root definition's contents go under the
//! builder's root (/World); a definition placed more than once (or `proto` says so) becomes a prototype under the
//! class `/Prototypes`, placed by instanceable references; the others are written in place. A definition's own faces
//! are one Mesh `Geometry` (polygons as they are, faces with holes triangulated, one GeomSubset per paint), its loose
//! edges one linear BasisCurves `Edges`; an MD.1 mesh (`def.mesh`) is a Mesh with corner normals, UV sets and
//! colours as primvars. Ported from `modelcraft-v0.16.0/app/usd/m3d.js`.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::usd_build::UsdBuilder;
use crate::usd_codec::UsdError;
use crate::usd_sdf::{add_prim, layer_get};
use cc_m3d::def::{Def, face_tris};
use cc_m3d::mesh_ws::{Domain, Mesh};
use cc_m3d::model::Model;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// What `write_m3d` reports.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WriteM3dReport {
    pub objects: usize,
    pub defs: usize,
    pub prototypes: usize,
}

/// Hooks the adapter uses to put its own `cadcraft:` attributes on what is written.
pub trait UsdM3dHooks {
    fn on_def(&mut self, _b: &mut UsdBuilder, _prim: &str, _id: &str) -> Result<(), UsdError> {
        Ok(())
    }
    fn on_inst(&mut self, _b: &mut UsdBuilder, _prim: &str, _inst: &cc_m3d::def::Inst, _iid: f64) -> Result<(), UsdError> {
        Ok(())
    }
    fn on_geometry(&mut self, _b: &mut UsdBuilder, _prim: &str, _id: &str) -> Result<(), UsdError> {
        Ok(())
    }
}

/// No hooks (a plain export).
pub struct NoHooks;
impl UsdM3dHooks for NoHooks {}

/// `matOf(paint) → material path | null`: the builder may be used to make the material (under /World/Looks).
pub trait UsdMatOf {
    fn mat_of(&mut self, b: &mut UsdBuilder, paint: Option<&str>) -> Result<Option<String>, UsdError>;
}
/// No materials.
pub struct NoMat;
impl UsdMatOf for NoMat {
    fn mat_of(&mut self, _b: &mut UsdBuilder, _paint: Option<&str>) -> Result<Option<String>, UsdError> {
        Ok(None)
    }
}

/// `writeM3d` options.
pub struct WriteM3dOpts<'a> {
    /// `matOf(paint) → material path | null`.
    pub mat_of: &'a mut dyn UsdMatOf,
    /// `proto(defId) → bool`: write the definition once under /Prototypes.
    pub proto: Option<&'a dyn Fn(&str) -> bool>,
    /// Also write definitions nothing places (under /Prototypes).
    pub all_defs: bool,
    /// Write loose edges as BasisCurves `Edges` (modelcraft passes `edgeFaces`).
    pub edges: bool,
}

struct Writer<'a, 'b, 'c> {
    b: &'a mut UsdBuilder,
    model: &'a Model,
    opts: &'b mut WriteM3dOpts<'c>,
    hooks: &'a mut dyn UsdM3dHooks,
    report: WriteM3dReport,
    uses: HashMap<String, usize>,
    proto_root: Option<String>,
    proto_path: HashMap<String, String>,
    visited: std::collections::HashSet<String>,
}

fn f32v(x: f64) -> f64 {
    f64::from(x as f32)
}

fn nums(v: &[f64]) -> Value {
    Value::Array(v.iter().map(|&x| serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)).collect())
}

impl<'a, 'b, 'c> Writer<'a, 'b, 'c> {
    fn is_proto(&self, id: &str) -> bool {
        if let Some(p) = self.opts.proto {
            if p(id) {
                return true;
            }
        }
        self.uses.get(id).copied().unwrap_or(0) > 1 || self.model.defs.get(id).is_some_and(|d| d.kind == "component")
    }

    fn proto_for(&mut self, id: &str) -> Result<String, UsdError> {
        if let Some(p) = self.proto_path.get(id) {
            return Ok(p.clone());
        }
        if self.proto_root.is_none() {
            let root = add_prim(&mut self.b.layer, "/", "Prototypes", &json!({ "specifier": "class" }))?;
            self.proto_root = Some(root);
        }
        let root = self.proto_root.clone().unwrap_or_default();
        let d = self.model.defs.get(id);
        let nm = d.map(|d| d.name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| id.to_string());
        let p = self.b.prim(&root, &nm, "Xform", &json!({ "displayName": nm, "specifier": "def" }))?;
        self.proto_path.insert(id.to_string(), p.clone());
        self.report.prototypes += 1;
        self.write_def(&p, id, 1)?;
        Ok(p)
    }

    fn write_def(&mut self, p: &str, id: &str, depth: u32) -> Result<(), UsdError> {
        let Some(def) = self.model.defs.get(id) else { return Ok(()) };
        self.visited.insert(id.to_string());
        self.report.defs += 1;
        self.hooks.on_def(&mut *self.b, p, id)?;
        self.write_geometry(p, def)?;
        let insts: Vec<(f64, cc_m3d::def::Inst)> = def.insts.iter().map(|(k, i)| (k, i.clone())).collect();
        for (iid, inst) in insts {
            let Some(target) = self.model.defs.get(&inst.def) else { continue };
            let nm = inst
                .name
                .clone()
                .filter(|s| !s.is_empty())
                .or_else(|| Some(target.name.clone()).filter(|s| !s.is_empty()))
                .unwrap_or_else(|| inst.def.clone());
            let kind = if depth == 0 { "component" } else { "subcomponent" };
            let mvals: Vec<Value> = inst.m.iter().map(|&x| serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)).collect();
            let mut o = Map::new();
            o.insert("matrix".into(), Value::Array(mvals));
            o.insert("visible".into(), json!(!inst.hidden));
            o.insert("kind".into(), json!(kind));
            o.insert("displayName".into(), json!(nm));
            let ip;
            if self.is_proto(&inst.def) {
                let proto = self.proto_for(&inst.def)?;
                o.insert("instanceable".into(), json!(true));
                o.insert("references".into(), json!([proto]));
                ip = self.b.group(p, &nm, &Value::Object(o))?;
            } else {
                ip = self.b.group(p, &nm, &Value::Object(o))?;
                self.write_def(&ip, &inst.def, depth + 1)?;
            }
            if let Some(tag) = inst.tag.as_deref().filter(|t| !t.is_empty()) {
                self.b.attr(&ip, "cadcraft:tag", "token", Some(&json!(tag)), &json!({ "custom": true, "uniform": true }))?;
            }
            if let Some(color) = inst.color.as_deref() {
                let m = {
                    let f = &mut *self.opts.mat_of;
                    f.mat_of(&mut *self.b, Some(color))?
                };
                if let Some(m) = m {
                    self.b.bind(&ip, &m)?;
                }
            }
            self.hooks.on_inst(&mut *self.b, &ip, &inst, iid)?;
            self.report.objects += 1;
        }
        Ok(())
    }

    fn subsets_of(&mut self, by_paint: &[(String, Vec<usize>)], nf: usize) -> Result<(Option<String>, Vec<Value>), UsdError> {
        let mut subsets: Vec<Value> = Vec::new();
        let mut mapped: Vec<(Vec<usize>, String)> = Vec::new();
        for (paint, faces) in by_paint {
            let m = {
                let f = &mut *self.opts.mat_of;
                f.mat_of(&mut *self.b, Some(paint))?
            };
            if let Some(m) = m {
                mapped.push((faces.clone(), m));
            }
        }
        let whole = mapped.len() == 1 && mapped[0].0.len() == nf;
        if whole {
            return Ok((Some(mapped[0].1.clone()), subsets));
        }
        for (k, (faces, mat)) in mapped.iter().enumerate() {
            subsets.push(json!({ "name": format!("paint_{}", k + 1), "faces": faces, "material": mat }));
        }
        Ok((None, subsets))
    }

    fn write_geometry(&mut self, p: &str, def: &Def) -> Result<(), UsdError> {
        if def.mesh.is_some() {
            return self.write_mesh(p, def);
        }
        if def.verts.len() == 0 {
            return Ok(());
        }
        let vids: Vec<f64> = def.verts.iter().map(|(k, _)| k).collect();
        let mut ix: HashMap<u64, usize> = HashMap::new();
        for (i, v) in vids.iter().enumerate() {
            ix.insert(v.to_bits(), i);
        }
        let mut pts: Vec<f64> = Vec::with_capacity(vids.len() * 3);
        for v in &vids {
            if let Some(q) = def.verts.get(*v) {
                pts.push(f32v(q[0]));
                pts.push(f32v(q[1]));
                pts.push(f32v(q[2]));
            }
        }
        let mut counts: Vec<Value> = Vec::new();
        let mut indices: Vec<Value> = Vec::new();
        let mut by_paint: Vec<(String, Vec<usize>)> = Vec::new();
        let mut nf = 0usize;
        for f in def.faces.values() {
            let polys: Vec<Vec<f64>> =
                if f.loops.len() == 1 { vec![f.loops[0].clone()] } else { face_tris(def, f).into_iter().map(|t| t.to_vec()).collect() };
            for poly in polys {
                counts.push(json!(poly.len()));
                for v in &poly {
                    indices.push(json!(ix.get(&v.to_bits()).copied().unwrap_or(0)));
                }
                if let Some(color) = f.color.as_deref() {
                    match by_paint.iter_mut().find(|(c, _)| c == color) {
                        Some((_, list)) => list.push(nf),
                        None => by_paint.push((color.to_string(), vec![nf])),
                    }
                }
                nf += 1;
            }
        }
        if nf > 0 {
            let (material, subsets) = self.subsets_of(&by_paint, nf)?;
            let mut opts = Map::new();
            if let Some(m) = material {
                opts.insert("material".into(), json!(m));
            }
            if !subsets.is_empty() {
                opts.insert("subsets".into(), Value::Array(subsets));
            }
            let geo = json!({ "points": nums(&pts), "counts": counts, "indices": indices });
            let g = self.b.mesh(p, "Geometry", &geo, &Value::Object(opts))?;
            self.hooks.on_geometry(&mut *self.b, &g, &def.id)?;
        }
        if self.opts.edges {
            // The JS filters `edgeFaces(def)` (a Map keyed by the edge's vertex pair) by edge id, so every edge is
            // written as a loose curve; kept as it is for byte-exact output.
            let loose: Vec<(f64, cc_m3d::def::Edge)> = def.edges.iter().map(|(id, e)| (id, e.clone())).collect();
            if !loose.is_empty() {
                let c = self.b.prim(p, "Edges", "BasisCurves", &json!({ "specifier": "def" }))?;
                let mut lp: Vec<f64> = Vec::with_capacity(loose.len() * 6);
                for (_, e) in &loose {
                    let a = def.verts.get(e.a).copied().unwrap_or([0.0; 3]);
                    let q = def.verts.get(e.b).copied().unwrap_or([0.0; 3]);
                    lp.extend([f32v(a[0]), f32v(a[1]), f32v(a[2]), f32v(q[0]), f32v(q[1]), f32v(q[2])]);
                }
                self.b.attr(&c, "type", "token", Some(&json!("linear")), &json!({ "uniform": true }))?;
                let cvc: Vec<Value> = (0..loose.len()).map(|_| json!(2)).collect();
                self.b.attr(&c, "curveVertexCounts", "int[]", Some(&Value::Array(cvc)), &json!({}))?;
                self.b.attr(&c, "points", "point3f[]", Some(&nums(&lp)), &json!({}))?;
                let meta = json!({ "meta": { "interpolation": crate::usd_sdf::v("token", json!("constant")) } });
                self.b.attr(&c, "widths", "float[]", Some(&json!([0.005])), &meta)?;
                self.b.attr(&c, "cadcraft:edges", "string", Some(&json!(def.id)), &json!({ "custom": true, "uniform": true }))?;
            }
        }
        Ok(())
    }

    fn write_mesh(&mut self, p: &str, def: &Def) -> Result<(), UsdError> {
        let Some(mesh): Option<&Mesh> = def.mesh.as_ref() else { return Ok(()) };
        let a = mesh.to_arrays();
        if a.nf == 0 {
            return Ok(());
        }
        let pts: Vec<f64> = a.p.iter().map(|&x| f32v(x)).collect();
        let mut geo = Map::new();
        geo.insert("points".into(), nums(&pts));
        geo.insert("counts".into(), json!(a.fc));
        geo.insert("indices".into(), json!(a.fi));
        let mut uvs: Vec<Value> = Vec::new();
        for at in &a.attrs {
            if at.domain != Domain::Corner && at.domain != Domain::Vertex {
                continue;
            }
            let interp = if at.domain == Domain::Corner { "faceVarying" } else { "vertex" };
            let f32data: Vec<f64> = at.data.iter().map(|&x| f32v(x)).collect();
            if at.name == "normal" && at.size == 3 {
                geo.insert("normals".into(), json!({ "values": nums(&f32data), "interp": interp }));
            } else if (at.name == "uv"
                || (at.name.starts_with("uv.") && at.name[3..].chars().all(|c| c.is_ascii_digit()) && at.name.len() > 3))
                && at.size == 2
            {
                let nm = if at.name == "uv" { "st".to_string() } else { format!("st_{}", &at.name[3..]) };
                uvs.push(json!({ "name": nm, "values": nums(&f32data), "interp": interp }));
            } else if at.name == "color" && at.size == 4 {
                let mut rgb: Vec<f64> = Vec::with_capacity((at.data.len() / 4) * 3);
                let mut i = 0usize;
                while i + 3 < at.data.len() {
                    rgb.push(f32v(at.data[i]));
                    rgb.push(f32v(at.data[i + 1]));
                    rgb.push(f32v(at.data[i + 2]));
                    i += 4;
                }
                geo.insert("colors".into(), json!({ "values": nums(&rgb), "interp": interp }));
            }
        }
        if !uvs.is_empty() {
            geo.insert("uvs".into(), Value::Array(uvs));
        }
        let mut by_paint: Vec<(String, Vec<usize>)> = Vec::new();
        for f in 0..a.nf {
            let k = a.fm.get(f).copied().unwrap_or(-1);
            if k >= 0 {
                if let Some(pt) = a.paints.get(k as usize) {
                    match by_paint.iter_mut().find(|(c, _)| c == pt) {
                        Some((_, list)) => list.push(f),
                        None => by_paint.push((pt.clone(), vec![f])),
                    }
                }
            }
        }
        let (material, subsets) = self.subsets_of(&by_paint, a.nf)?;
        let mut opts = Map::new();
        if let Some(m) = material {
            opts.insert("material".into(), json!(m));
        }
        if !subsets.is_empty() {
            opts.insert("subsets".into(), Value::Array(subsets));
        }
        let g = self.b.mesh(p, "Geometry", &Value::Object(geo), &Value::Object(opts))?;
        self.hooks.on_geometry(&mut *self.b, &g, &def.id)?;
        Ok(())
    }
}

/// `writeM3d(builder, model, opts)`.
pub fn write_m3d(
    b: &mut UsdBuilder,
    model: &Model,
    opts: &mut WriteM3dOpts,
    hooks: &mut dyn UsdM3dHooks,
) -> Result<WriteM3dReport, UsdError> {
    let mut uses: HashMap<String, usize> = HashMap::new();
    for d in model.defs.values() {
        for inst in d.insts.values() {
            *uses.entry(inst.def.clone()).or_insert(0) += 1;
        }
    }
    let root = b.root.clone();
    let all_defs = opts.all_defs;
    let _ = layer_get(&b.layer, &root, "primChildren", json!([]));
    let mut w = Writer {
        b,
        model,
        opts,
        hooks,
        report: WriteM3dReport::default(),
        uses,
        proto_root: None,
        proto_path: HashMap::new(),
        visited: std::collections::HashSet::new(),
    };
    w.write_def(&root.clone(), "root", 0)?;
    if all_defs {
        let ids: Vec<String> = model.defs.iter().map(|(k, _)| k.clone()).collect();
        for id in ids {
            if !w.visited.contains(&id) {
                w.proto_for(&id)?;
            }
        }
    }
    Ok(w.report)
}
