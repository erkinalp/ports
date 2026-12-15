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
        let name = shape_name(&t.shapes_id);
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
        let id = t.shapes_id.clone();
        let sizes = t.shapes_sizes.clone();
        let Some(shape) = make_shape(&id, Some(&sizes)) else {
            t.host.print(tr("sh.failed", &[("error", "unknown shape")]));
            return Ok(());
        };
        let path = t.host.path.clone();
        let hint = ax.x;
        let m = place_matrix(p, n, Some(hint));
        let ctx = t.host.model.context(&path).or_else(|| t.host.model.context(&[]));
        let Some(ctx) = ctx else { return Ok(()) };
        let local = cc_m3d::vec::mmul(&ctx.inv, &m);
        let name = shape_name(&id);
        let polys: Vec<Value> = shape
            .faces
            .iter()
            .map(|f| Value::Array(f.iter().filter_map(|i| shape.pts.get(*i).map(|p| serde_json::json!([p[0], p[1], p[2]]))).collect()))
            .collect();
        let label = tr("sh.undo", &[("name", &name)]);
        let mut iid = f64::NAN;
        let res = t.host.model.change(&label, |m| {
            let def_id = cc_m3d::mesh::mesh_def(m, &polys, Some(&name), "group", &[]);
            let c = m.context(&path).or_else(|| m.context(&[])).ok_or(cc_m3d::Error::Type)?;
            let d = m.def_mut(&c.def).ok_or(cc_m3d::Error::Type)?;
            iid = cc_m3d::model::place(d, &def_id, &local);
            Ok(())
        });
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
