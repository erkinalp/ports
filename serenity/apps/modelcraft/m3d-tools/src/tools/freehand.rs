//! Freehand tool (0.14 MW.347; freehand-tool.js): press and drag on the ground, the moved axes or a flat face; the
//! stroke becomes a line, a circle or a smooth curve placed where it was drawn (cc_m3d::freehand fits it). A stroke that
//! ends near its start closes into a face and selects it. The options panel (Smoothing / Pull up after drawing / Snap)
//! is not built yet: the defaults (5, off, on) are used and Pull up is left to Push/Pull.

use cc_m3d::edges::{EdgeOpts, add_edge};
use cc_m3d::freehand::{Fit, fit_stroke, interior_point, plane_basis, smoothing_tol};
use cc_m3d::ops::{SPLINE_SEGS, add_polygon, add_spline, curve_edges, ngon_pts, tag_curve};
use cc_m3d::vec::{P3, Plane, add, apply, dist, dot, mul, norm, ray_plane, sub};

use super::{Base, Ev, Res, ToolImpl, Tools, marker};
use crate::i18n::t as tr;
use crate::i18n::t0;
use crate::js::hypot2;
use crate::overlay::{Line, Marker, Overlay};

const CIRCLE_SIDES: f64 = 24.0;

#[derive(Debug)]
pub struct FreehandTool {
    pub b: Base,
    pts: Option<Vec<P3>>,
    plane: Option<Plane>,
    p0: P3,
    n: P3,
    on_face: bool,
    last: Option<(f64, f64)>,
}

impl FreehandTool {
    pub fn new(name: &str) -> FreehandTool {
        FreehandTool { b: Base::new(name), pts: None, plane: None, p0: [0.0; 3], n: [0.0, 0.0, 1.0], on_face: false, last: None }
    }
    fn reset_(&mut self) {
        self.pts = None;
        self.b.busy = false;
        self.plane = None;
        self.last = None;
    }
    /// The pointer's place on the stroke's plane (None when the ray runs along it).
    fn on_plane(&self, t: &Tools, ev: &Ev) -> Option<P3> {
        let ray = t.host.cam.ray(ev.x, ev.y);
        let pl = self.plane?;
        let (tt, p) = ray_plane(ray.o, ray.d, &pl)?;
        if tt > 0.0 { Some(p) } else { None }
    }
    fn close_dist(&self, t: &Tools) -> f64 {
        t.host.cam.pixel_size(self.p0) * if t.touch { 24.0 } else { 14.0 }
    }
    fn path_length(&self) -> f64 {
        let Some(pts) = &self.pts else { return 0.0 };
        let mut l = 0.0;
        for i in 1..pts.len() {
            if let (Some(a), Some(b)) = (pts.get(i.saturating_sub(1)), pts.get(i)) {
                l += dist(*a, *b);
            }
        }
        l
    }
    fn closes(&self, t: &Tools, p: P3) -> bool {
        let Some(pts) = &self.pts else { return false };
        pts.len() > 8
            && dot(sub(p, self.p0), sub(p, self.p0)) <= self.close_dist(t) * self.close_dist(t)
            && self.path_length() > self.close_dist(t) * 3.0
    }
    fn show(&mut self, t: &mut Tools, p: P3) {
        let Some(pts) = self.pts.clone() else { return };
        let step = ((pts.len() as f64) / 1500.0).ceil().max(1.0) as usize;
        let mut lines: Vec<Line> = Vec::new();
        let mut i = step;
        while i < pts.len() {
            if let (Some(a), Some(b)) = (pts.get(i.saturating_sub(step)), pts.get(i)) {
                lines.push(Line::new(*a, *b, "arc"));
            }
            i += step;
        }
        let rem = (pts.len().saturating_sub(1)) % step.max(1);
        if pts.len() > 1 && rem != 0 {
            if let (Some(a), Some(b)) = (pts.get(pts.len().saturating_sub(1 + rem)), pts.last()) {
                lines.push(Line::new(*a, *b, "arc"));
            }
        }
        let near = self.closes(t, p);
        let mk = if near { Some(Marker { p: self.p0, kind: "end".into() }) } else { None };
        let tip = if near { t0("fh.close") } else { String::new() };
        t.host.overlay(Some(Overlay { lines: Some(lines), marker: Some(mk), tip: Some(tip), ..Overlay::default() }));
    }
    fn make(&mut self, t: &mut Tools, pts: Vec<P3>) {
        let def_id = t.ctx().def;
        let fs = t.freehand.clone();
        let axes = t.axes();
        let (u, v) = plane_basis(self.n, axes.x);
        let o = self.p0;
        let n = self.n;
        let on_face = self.on_face;
        let to2 = |p: P3| -> [f64; 2] {
            let d = sub(p, o);
            [dot(d, u), dot(d, v)]
        };
        let to_w = |q: [f64; 2]| -> P3 { add(o, add(mul(u, q[0]), mul(v, q[1]))) };
        let mpp = t.host.cam.pixel_size(o);
        let fit = fit_stroke(
            &pts.iter().map(|p| to2(*p)).collect::<Vec<_>>(),
            smoothing_tol(fs.smoothing as f64, mpp),
            Some(if t.touch { mpp * 24.0 } else { mpp * 14.0 }),
            fs.snap,
        );
        let Some(fit) = fit else {
            t.host.print(t0("fh.too_short"));
            return;
        };
        let hint = t.local_dir(if on_face || dot(n, axes.z).abs() > 0.999 { n } else { t.toward_eye(o) });
        let closed = match &fit {
            Fit::Circle { .. } => true,
            Fit::Curve { closed, .. } => *closed,
            Fit::Line { .. } => false,
        };
        let inv = t.ctx().inv;
        let loc = |p: P3| cc_m3d::vec::apply(&inv, p);
        let label = t0("fh.undo");
        let fit2 = fit.clone();
        let mut new_cid: Option<String> = None;
        let r = t.host.model.change(&label, |m| {
            let d = m.defs.get_mut(&def_id).ok_or(cc_m3d::Error::Type)?;
            match &fit2 {
                Fit::Line { pts } => {
                    if let (Some(a), Some(b)) = (pts.first(), pts.get(1)) {
                        add_edge(d, loc(to_w(*a)), loc(to_w(*b)), EdgeOpts { no_faces: false, hint: Some(hint) });
                    }
                }
                Fit::Circle { c, r } => {
                    let ring: Vec<P3> = ngon_pts(to_w(*c), n, u, *r, CIRCLE_SIDES).into_iter().map(loc).collect();
                    add_polygon(d, &ring, Some(hint))?;
                    new_cid = Some(tag_curve(d, &ring, "circle", true));
                }
                Fit::Curve { closed, pts } => {
                    let w: Vec<P3> = pts.iter().map(|q| loc(to_w(*q))).collect();
                    new_cid = Some(add_spline(d, &w, *closed, SPLINE_SEGS, Some(hint))?);
                }
            }
            Ok(())
        });
        if let Err(e) = r {
            t.host.print(tr("fh.failed", &[("error", &e.to_string())]));
            return;
        }
        t.host.changed();
        let npts = match &fit {
            Fit::Line { .. } => 2,
            Fit::Circle { .. } => CIRCLE_SIDES as usize,
            Fit::Curve { pts, .. } => pts.len(),
        };
        let key = match &fit {
            Fit::Line { .. } => "fh.done.line",
            Fit::Circle { .. } => "fh.done.circle",
            Fit::Curve { .. } if closed => "fh.done.closed",
            Fit::Curve { .. } => "fh.done.curve",
        };
        t.host.print(tr(key, &[("n", &npts.to_string())]));
        if !closed {
            return;
        }
        // the face the closed curve bounds (if there is one) becomes the selection
        let fid = new_cid.as_deref().and_then(|cid| self.face_of(t, &def_id, cid));
        if let Some(fid) = fid {
            t.host.set_sel(vec![cc_m3d::ops::Sel::new("f", fid)]);
            if fs.pull_up {
                // the interior of the face in the world, as the panel's pullUp() finds it for Push/Pull
                let world = t.ctx().m;
                let ctx_def = t.ctx().def;
                if let Some(d) = t.host.model.def(&ctx_def)
                    && let Some(f) = d.faces.get(fid)
                    && let Some(l0) = f.loops.first()
                    && let Some(&v0) = l0.first()
                {
                    let (u, v) = plane_basis(self.n, t.axes().x);
                    let o = apply(&world, d.v(v0));
                    let loops: Vec<Vec<[f64; 2]>> = f
                        .loops
                        .iter()
                        .map(|l| {
                            l.iter()
                                .map(|&vid| {
                                    let dd = sub(apply(&world, d.v(vid)), o);
                                    [dot(dd, u), dot(dd, v)]
                                })
                                .collect()
                        })
                        .collect();
                    let q = interior_point(&loops);
                    let p0 = add(o, add(mul(u, q[0]), mul(v, q[1])));
                    t.queue_pull_up(fid, p0);
                }
            }
        }
    }
    /// The face a closed curve bounds: the face whose whole outer loop lies on the curve's edges.
    fn face_of(&self, t: &Tools, def_id: &str, cid: &str) -> Option<f64> {
        let def = t.host.model.def(def_id)?;
        let on: Vec<f64> = curve_edges(def, cid);
        if on.is_empty() {
            return None;
        }
        let mut best: Option<f64> = None;
        let mut most = 0usize;
        for (fid, f) in def.faces.iter() {
            if f.hidden {
                continue;
            }
            let Some(l) = f.loops.first() else { continue };
            let mut n = 0usize;
            for (i, &a) in l.iter().enumerate() {
                if let Some(&b) = l.get((i + 1) % l.len().max(1)) {
                    let k = cc_m3d::def::key(a, b);
                    if def.edges.iter().any(|(id, e)| on.contains(&id) && cc_m3d::def::key(e.a, e.b) == k) {
                        n += 1;
                    }
                }
            }
            if n == l.len() && n >= most {
                best = Some(fid);
                most = n;
            }
        }
        best
    }
}

impl ToolImpl for FreehandTool {
    fn base(&self) -> &Base {
        &self.b
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.b
    }
    fn hint(&self, _t: &Tools) -> String {
        t0("fh.hint")
    }
    fn down(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        let r = t.snap(ev, super::SnapOpts::default());
        let ax = t.axes();
        self.n = r.face.as_ref().map_or(ax.z, |f| norm(f.n));
        self.on_face = r.face.is_some();
        self.p0 = r.p;
        self.plane = Some(Plane { n: self.n, d: dot(self.n, r.p) });
        self.pts = Some(vec![r.p]);
        self.last = Some((ev.x, ev.y));
        self.b.busy = true;
        Ok(())
    }
    fn mv(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        self.b.last_ev = Some(*ev);
        if self.pts.is_none() {
            let r = t.snap(ev, super::SnapOpts::default());
            let mk = marker(&r);
            t.host.overlay(Some(Overlay { marker: Some(mk), tip: Some(r.tip.clone()), ..Overlay::default() }));
            self.b.cur = Some(r);
            return Ok(());
        }
        let Some(p) = self.on_plane(t, ev) else { return Ok(()) };
        if let Some((lx, ly)) = self.last
            && hypot2(ev.x - lx, ev.y - ly) < 2.0
        {
            self.show(t, p);
            return Ok(());
        }
        if let Some(pts) = self.pts.as_mut() {
            pts.push(p);
        }
        self.last = Some((ev.x, ev.y));
        self.show(t, p);
        Ok(())
    }
    fn up(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        if self.pts.is_none() {
            return Ok(());
        }
        let p = self.on_plane(t, ev);
        if let Some(p) = p {
            let last = self.pts.as_ref().and_then(|v| v.last().copied());
            if self.pts.as_ref().is_some_and(|v| v.len() < 2) || last.is_some_and(|l| sub(p, l).iter().any(|v| v.abs() > 1e-12)) {
                if let Some(pts) = self.pts.as_mut() {
                    pts.push(p);
                }
            }
        }
        let pts = self.pts.take().unwrap_or_default();
        self.reset_();
        t.host.overlay(None);
        if pts.len() < 3 {
            t.host.print(t0("fh.too_short"));
            return Ok(());
        }
        self.make(t, pts);
        Ok(())
    }
    fn cancel(&mut self, _t: &mut Tools) -> Res<()> {
        self.reset_();
        Ok(())
    }
    fn reset(&mut self, _t: &mut Tools) -> bool {
        self.reset_();
        true
    }
    fn state(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
}
