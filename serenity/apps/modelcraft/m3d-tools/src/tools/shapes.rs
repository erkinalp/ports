//! shapes-shelf-tool.js (0.14 MW.445) — the Shapes tool: click the ground or a face and the chosen recipe lands there,
//! standing on what is under the pointer (on a face it stands along that face's normal), as one group in one undo
//! step. The panel (studio/ui-egui mcshapes.rs) picks the recipe and its sizes; letters, starters and My shapes are
//! open. Ported from `modelcraft-v0.14.0/app/shapes-shelf-tool.js` (ShapesTool).

use cc_m3d::shapeshelf::make_shape;
use cc_m3d::shapesplace::place_matrix;
use cc_m3d::vec::{M4, P3, apply, cross, dot, norm, sub};
use serde_json::Value;

use super::{Base, Ev, Res, ToolImpl, Tools};
use crate::i18n::{t as tr, t0};
use crate::overlay::{Marker, Overlay};

fn kebab(id: &str) -> String {
    let mut out = String::new();
    for (i, c) in id.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}
fn shape_name(id: &str) -> String {
    let key = format!("sh.shape.{}", kebab(id));
    let n = tr(&key, &[]);
    if n == key { id.to_string() } else { n }
}

#[derive(Debug)]
pub struct ShapesTool {
    pub b: Base,
}
impl ShapesTool {
    pub fn new(name: &str) -> ShapesTool {
        ShapesTool { b: Base::new(name) }
    }
}
impl ToolImpl for ShapesTool {
    fn base(&self) -> &Base {
        &self.b
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.b
    }
    fn hint(&self, _t: &Tools) -> String {
        t0("sh.hint")
    }
    fn mv(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        let r = t.snap(ev, super::SnapOpts::default());
        let name = match t.shapes_kind.as_str() {
            "letter" => t.shapes_letter.clone(),
            "starter" => {
                let key = format!("sh.start.{}", kebab(&t.shapes_start));
                let n = tr(&key, &[]);
                if n == key { t.shapes_start.clone() } else { n }
            }
            "mine" => t.shapes_mine_name.clone(),
            _ => shape_name(&t.shapes_id),
        };
        t.host.overlay(Some(Overlay {
            marker: Some(Some(Marker { p: r.p, kind: r.kind.clone() })),
            tip: Some(name),
            ..Overlay::default()
        }));
        self.b.cur = Some(r);
        Ok(())
    }
    fn down(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        let r = t.snap(ev, super::SnapOpts::default());
        let ax = t.axes();
        let mut n = r.face.as_ref().map_or(ax.z, |f| norm(f.n));
        if r.face.is_some() && dot(n, sub(t.host.cam.eye, r.p)) < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let p = r.p;
        let path = t.host.path.clone();
        let m = place_matrix(p, n, Some(ax.x));
        let Some(ctx) = t.host.model.context(&path).or_else(|| t.host.model.context(&[])) else { return Ok(()) };
        let local = cc_m3d::vec::mmul(&ctx.inv, &m);
        let kind = t.shapes_kind.clone();
        let mut iid = f64::NAN;
        let (name, res) = if kind == "mine" {
            let Some(clip) = t.shapes_mine.clone() else {
                t.host.print(tr("sh.mine.gone", &[]));
                return Ok(());
            };
            let name = t.shapes_mine_name.clone();
            let mut off = cc_m3d::vec::IDENT;
            if let Some(b) = clip.get("box")
                && let (Some(mn), Some(mx)) = (b.get("min").and_then(Value::as_array), b.get("max").and_then(Value::as_array))
                && mn.len() >= 3
                && mx.len() >= 3
                && let (Some(x0), Some(y0), Some(z0), Some(x1), Some(y1)) =
                    (mn[0].as_f64(), mn[1].as_f64(), mn[2].as_f64(), mx[0].as_f64(), mx[1].as_f64())
            {
                off = cc_m3d::vec::translation([-(x0 + x1) / 2.0, -(y0 + y1) / 2.0, -z0]);
            }
            let world = cc_m3d::vec::mmul(&m, &off);
            let mv: Value = Value::Array(world.iter().map(|v| serde_json::json!(v)).collect());
            let label = tr("sh.undo", &[("name", &name)]);
            let mut sel: Vec<cc_m3d::ops::Sel> = Vec::new();
            let res = t.host.model.change(&label, |m| {
                sel = m.paste_clip(&path, &clip, &mv)?;
                Ok(())
            });
            if res.is_ok() {
                t.host.changed();
                t.host.set_sel(sel);
                t.host.print(tr("sh.placed", &[("name", &name)]));
            } else if let Err(e) = res {
                t.host.print(tr("sh.failed", &[("error", &e.to_string())]));
            }
            return Ok(());
        } else if kind == "letter" {
            let ch = t.shapes_letter.clone();
            let (hh, dd) = (t.shapes_letter_h, t.shapes_letter_d);
            let chart = ch.clone();
            let label = tr("sh.undo", &[("name", &chart)]);
            let res = t.host.model.change(&label, |m| {
                let def_id = cc_io_m3d::text3d::text_def(m, &ch, hh, dd, 0.14, &ch)?;
                let mut l2 = local;
                if let Some(bb) = m.bbox(&def_id, &cc_m3d::vec::IDENT) {
                    let shift = cc_m3d::vec::translation([-(bb.min[0] + bb.max[0]) / 2.0, -(bb.min[1] + bb.max[1]) / 2.0, 0.0]);
                    l2 = cc_m3d::vec::mmul(&local, &shift);
                }
                let c = m.context(&path).or_else(|| m.context(&[])).ok_or(cc_m3d::Error::Type)?;
                let d2 = m.def_mut(&c.def).ok_or(cc_m3d::Error::Type)?;
                iid = cc_m3d::model::place(d2, &def_id, &l2);
                Ok(())
            });
            (ch, res)
        } else if kind == "starter" {
            let start = t.shapes_start.clone();
            let Some(parts) = cc_m3d::shapesextra::start_parts(&start) else {
                t.host.print(tr("sh.failed", &[("error", "unknown starter")]));
                return Ok(());
            };
            let key = format!("sh.start.{}", kebab(&start));
            let nm = tr(&key, &[]);
            let name = if nm == key { start.clone() } else { nm };
            let label = tr("sh.undo", &[("name", &name)]);
            let res = t.host.model.change(&label, |m| {
                let group = m.new_def("group", Some(&name));
                for q in &parts {
                    let polys: Vec<Value> = q
                        .solid
                        .faces
                        .iter()
                        .map(|f| {
                            Value::Array(
                                f.iter().filter_map(|i| q.solid.pts.get(*i).map(|p| serde_json::json!([p[0], p[1], p[2]]))).collect(),
                            )
                        })
                        .collect();
                    let nd = cc_m3d::mesh::mesh_def(m, &polys, Some(&shape_name(&q.shape)), "group", &[]);
                    let gd = m.def_mut(&group).ok_or(cc_m3d::Error::Type)?;
                    cc_m3d::model::place(gd, &nd, &q.m);
                }
                let c = m.context(&path).or_else(|| m.context(&[])).ok_or(cc_m3d::Error::Type)?;
                let d2 = m.def_mut(&c.def).ok_or(cc_m3d::Error::Type)?;
                iid = cc_m3d::model::place(d2, &group, &local);
                Ok(())
            });
            (name, res)
        } else {
            let id = t.shapes_id.clone();
            let sizes = t.shapes_sizes.clone();
            let Some(shape) = make_shape(&id, Some(&sizes)) else {
                t.host.print(tr("sh.failed", &[("error", "unknown shape")]));
                return Ok(());
            };
            let name = shape_name(&id);
            let polys: Vec<Value> = shape
                .faces
                .iter()
                .map(|f| Value::Array(f.iter().filter_map(|i| shape.pts.get(*i).map(|p| serde_json::json!([p[0], p[1], p[2]]))).collect()))
                .collect();
            let label = tr("sh.undo", &[("name", &name)]);
            let res = t.host.model.change(&label, |m| {
                let def_id = cc_m3d::mesh::mesh_def(m, &polys, Some(&name), "group", &[]);
                let c = m.context(&path).or_else(|| m.context(&[])).ok_or(cc_m3d::Error::Type)?;
                let d2 = m.def_mut(&c.def).ok_or(cc_m3d::Error::Type)?;
                iid = cc_m3d::model::place(d2, &def_id, &local);
                Ok(())
            });
            (name, res)
        };
        match res {
            Ok(()) => {
                t.host.changed();
                t.host.set_sel(vec![cc_m3d::ops::Sel::new("i", iid)]);
                t.host.print(tr("sh.placed", &[("name", &name)]));
            }
            Err(e) => t.host.print(tr("sh.failed", &[("error", &e.to_string())])),
        }
        Ok(())
    }
    fn cancel(&mut self, _t: &mut Tools) -> Res<()> {
        self.b.busy = false;
        Ok(())
    }
    fn reset(&mut self, _t: &mut Tools) -> bool {
        self.b.busy = false;
        true
    }
    fn state(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
}

// keep the vector helpers used by the placing path
#[allow(dead_code)]
fn _keep(a: M4, p: P3, q: P3) -> P3 {
    let _ = (cross(p, q), apply(&a, p));
    p
}
