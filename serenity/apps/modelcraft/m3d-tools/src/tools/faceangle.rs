//! face-angle-tool.js (0.14 MW.505): the Set face angle tool of the push/pull modeler. Click a flat face to pick it;
//! its lowest edge is the offered hinge, point at another edge of the face to change it, click to start turning; move
//! to turn (whole degrees), click to set. Typing an angle (45, 6 in 12, +10…) after the face is picked sets it at once.
//! One undo step; a refused turn says why and changes nothing. The geometry is cc_m3d::faceangle.

use crate::camera::Camera;
use crate::overlay::{Line, Overlay};
use cc_m3d::def::{face_normal, key};
use cc_m3d::faceangle::{AngleSpec, angle_from_level, hinge_offer, parse_angle, set_face_angle};
use cc_m3d::model::Model;
use cc_m3d::ops::Sel;
use cc_m3d::vec::{P3, add, cross, dot, norm, sub};

use super::{Base, Ev, Res, ToolImpl, Tools};
use crate::i18n::{t as tr, t0};
use crate::js::hypot2;

const DEG: f64 = core::f64::consts::PI / 180.0;
const Z: P3 = [0.0, 0.0, 1.0];

fn show(a: f64) -> String {
    format!("{}°", (a * 100.0).round() / 100.0)
}

#[derive(Debug)]
pub struct FaceAngleTool {
    pub b: Base,
    fid: Option<f64>,
    hinge: Option<f64>,
    cand: Option<f64>,
    stage: u8,
    refusal: Option<String>,
    spec: Option<AngleSpec>,
    n0: P3,
    u0: P3,
    h0: P3,
}

impl FaceAngleTool {
    pub fn new(name: &str) -> FaceAngleTool {
        FaceAngleTool {
            b: Base::new(name),
            fid: None,
            hinge: None,
            cand: None,
            stage: 0,
            refusal: None,
            spec: None,
            n0: [0.0; 3],
            u0: [0.0; 3],
            h0: [0.0; 3],
        }
    }
    /// A single selected face is picked when the tool starts (the JS constructor).
    pub fn maybe_begin(&mut self, t: &mut Tools) {
        let s = t.host.sel.clone();
        if let [one] = s.as_slice()
            && one.t == "f"
        {
            let c = t.ctx();
            let ok = t.host.model.def(&c.def).is_some_and(|d| d.faces.has(one.id));
            if ok {
                let _ = self.begin(t, one.id);
            }
        }
    }
    fn reset_(&mut self) {
        self.fid = None;
        self.hinge = None;
        self.cand = None;
        self.stage = 0;
        self.b.busy = false;
        self.refusal = None;
        self.spec = None;
        t0("");
    }
    fn begin(&mut self, t: &mut Tools, fid: f64) -> Res<()> {
        let c = t.ctx();
        let Some(d) = t.host.model.def(&c.def) else { return Ok(()) };
        if !d.faces.has(fid) {
            return Ok(());
        }
        let hinge = hinge_offer(d, fid);
        let a = angle_from_level(d, fid);
        self.fid = Some(fid);
        self.hinge = hinge;
        self.stage = 1;
        self.b.busy = true;
        t.host.set_sel(vec![Sel::new("f", fid)]);
        t.host.vcb(tr("m3d.vcb.angle", &[]), show(a));
        self.draw(t, None);
        let h = self.hint(t);
        t.host.tip(h);
        Ok(())
    }
    fn draw(&mut self, t: &mut Tools, tip: Option<String>) {
        let fc = self.fid.and_then(|fid| t.host.scene().face(&t.host.path, fid));
        let c = t.ctx();
        let Some(d) = t.host.model.def(&c.def) else { return };
        let eid = if self.stage == 1 && self.cand.is_some() { self.cand } else { self.hinge };
        let mut lines = Vec::new();
        if let Some(e) = eid.and_then(|id| d.edges.get(id)) {
            let (pa, pb) = (a_of(d, e.a), a_of(d, e.b));
            lines.push(Line::new(apply_m(&c.m, pa), apply_m(&c.m, pb), "axis"));
        }
        t.host.overlay(Some(Overlay { faces: fc.map(|f| f.tris.clone()), lines: Some(lines), tip, ..Overlay::default() }));
    }
    fn nearest_edge(&self, t: &Tools, ev: &Ev) -> Option<f64> {
        let c = t.ctx();
        let d = t.host.model.def(&c.def)?;
        let f = d.faces.get(self.fid?)?;
        let l = f.loops.first()?;
        let cam: &Camera = &t.host.cam;
        let mut best: Option<f64> = None;
        let mut bd = 12.0;
        let n = l.len();
        for i in 0..n {
            let a = l.get(i).copied()?;
            let b = l.get((i + 1) % n.max(1)).copied()?;
            let k = key(a, b);
            let Some(eid) = d.edges.iter().find(|(_, e)| key(e.a, e.b) == k).map(|(id, _)| id) else { continue };
            let (Some(pa), Some(pb)) = (cam.project(apply_m(&c.m, a_of(d, a))), cam.project(apply_m(&c.m, a_of(d, b)))) else { continue };
            let (ux, uy) = (pb[0] - pa[0], pb[1] - pa[1]);
            let l2 = ux * ux + uy * uy;
            let kk = if l2 > 0.0 { (((ev.x - pa[0]) * ux + (ev.y - pa[1]) * uy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let dd = hypot2(ev.x - (pa[0] + ux * kk), ev.y - (pa[1] + uy * kk));
            if dd < bd {
                bd = dd;
                best = Some(eid);
            }
        }
        best
    }
    fn drag(&mut self, t: &mut Tools, ev: &Ev) {
        let c = t.ctx();
        let Some(d) = t.host.model.def(&c.def) else { return };
        let (Some(hinge), Some(fid)) = (self.hinge, self.fid) else { return };
        let (Some(e), Some(f)) = (d.edges.get(hinge), d.faces.get(fid)) else { return };
        let (pa, pb) = (a_of(d, e.a), a_of(d, e.b));
        let m = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0, (pa[2] + pb[2]) / 2.0];
        let mut reach = 0.0_f64;
        if let Some(l) = f.loops.first() {
            for &v in l {
                reach = reach.max(dot(sub(a_of(d, v), pa), self.u0));
            }
        }
        reach = reach.max(1e-6);
        let mut best = 0.0_f64;
        let mut bd = f64::INFINITY;
        let mut k = -180i32;
        while k < 180 {
            let ang = f64::from(k) * DEG;
            let tip = add(m, add(mul(self.u0, reach * ang.cos()), mul(self.n0, reach * ang.sin())));
            if let Some(s) = t.host.cam.project(apply_m(&c.m, tip)) {
                let dd = hypot2(s[0] - ev.x, s[1] - ev.y);
                if dd < bd {
                    bd = dd;
                    best = ang;
                }
            }
            k += 1;
        }
        let mut turn = best;
        if dot(self.h0, Z).abs() <= (1e-4_f64).sin() {
            let slope = |f: f64| -> f64 {
                let z = self.n0[2] * f.cos() - self.u0[2] * f.sin();
                z.abs().min(1.0).acos() / DEG
            };
            let s0 = slope(turn);
            let mut dir = (slope(turn + 0.1 * DEG) - s0).signum();
            if dir == 0.0 {
                dir = 1.0;
            }
            turn += ((s0.round() - s0) / dir) * DEG;
        } else {
            turn = (turn / DEG).round() * DEG;
        }
        self.preview(t, AngleSpec { mode: "rel", deg: 0.0, ratio: false, percent: false, turn: Some(turn) });
    }
    fn preview(&mut self, t: &mut Tools, spec: AngleSpec) {
        self.spec = Some(spec.clone());
        self.refusal = None;
        let Some(fid) = self.fid else { return };
        let Some(hinge) = self.hinge else { return };
        let path = t.host.path.clone();
        let scope = t.scope();
        let mut refusal: Option<String> = None;
        let mut plan: Option<cc_m3d::faceangle::FacePlan> = None;
        let _ = t.host.model.preview(scope.as_deref(), |m: &mut Model| {
            let id = m.context(&path).ok_or(cc_m3d::Error::Type)?.def;
            let d = m.def_mut(&id).ok_or(cc_m3d::Error::Type)?;
            match set_face_angle(d, fid, hinge, &spec) {
                Ok(p) => {
                    plan = Some(p);
                    Ok(())
                }
                Err(e) => {
                    refusal = Some(e.to_string());
                    Err(e)
                }
            }
        });
        t.host.changed();
        let c = t.ctx();
        let d = t.host.model.def(&c.def);
        let a = match (&self.refusal, &plan) {
            (Some(_), _) => d.map_or(f64::NAN, |d| angle_from_level(d, fid)),
            (None, Some(p)) => p.angle,
            _ => d.map_or(f64::NAN, |d| angle_from_level(d, fid)),
        };
        t.host.vcb(tr("m3d.vcb.angle", &[]), show(a));
        let tip = self.refusal.clone().or_else(|| Some(tr("m3d.tool.fa_at", &[("a", &show(a))])));
        self.draw(t, tip.clone());
        let tip = self.refusal.clone().unwrap_or_else(|| self.hint(t));
        t.host.tip(tip);
        let _ = refusal;
    }
    fn start_turn(&mut self, t: &mut Tools) {
        let c = t.ctx();
        let Some(d) = t.host.model.def(&c.def) else {
            self.reset_();
            return;
        };
        let (Some(fid), Some(hinge)) = (self.fid, self.hinge) else {
            self.reset_();
            return;
        };
        let (Some(f), Some(e)) = (d.faces.get(fid), d.edges.get(hinge)) else {
            self.reset_();
            return;
        };
        let (mut pa, mut pb) = (e.a, e.b);
        if let Some(l) = f.loops.first() {
            let n = l.len();
            for i in 0..n {
                if l.get(i).copied() == Some(e.b) && l.get((i + 1) % n.max(1)).copied() == Some(e.a) {
                    pa = e.b;
                    pb = e.a;
                }
            }
        }
        self.n0 = face_normal(d, f);
        self.h0 = norm(sub(a_of(d, pb), a_of(d, pa)));
        self.u0 = norm(cross(self.n0, self.h0));
        self.stage = 2;
        self.cand = None;
        t.host.model.begin();
        self.draw(t, None);
        let h = self.hint(t);
        t.host.tip(h);
        if let Some(ev) = self.b.last_ev {
            self.drag(t, &ev);
        }
    }
    fn finish(&mut self, t: &mut Tools) {
        if self.refusal.is_some() || self.spec.is_none() {
            let msg = self.refusal.clone().unwrap_or_else(|| t0("m3d.tool.fa_same"));
            let _ = t.host.model.abort();
            t.host.print(msg);
            t.host.changed();
            self.back(t);
            return;
        }
        let _ = t.host.model.commit(&t0("m3d.undo.faceangle"));
        let c = t.ctx();
        let a = t.host.model.def(&c.def).map_or(f64::NAN, |d| angle_from_level(d, self.fid.unwrap_or(f64::NAN)));
        self.back(t);
        let msg = tr("m3d.tool.fa_done", &[("a", &show(a))]);
        t.host.print(msg.clone());
        t.host.tip(msg);
    }
    fn back(&mut self, t: &mut Tools) {
        let fid = self.fid;
        self.reset_();
        if let Some(fid) = fid
            && t.host.model.def(&t.ctx().def).is_some_and(|d| d.faces.has(fid))
        {
            t.host.set_sel(vec![Sel::new("f", fid)]);
        }
        t.host.overlay(None);
        t.host.changed();
        let h = self.hint(t);
        t.host.tip(h);
    }
}

fn a_of(d: &cc_m3d::def::Def, v: f64) -> P3 {
    d.v(v)
}
fn apply_m(m: &cc_m3d::vec::M4, p: P3) -> P3 {
    cc_m3d::vec::apply(m, p)
}
fn mul(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

impl ToolImpl for FaceAngleTool {
    fn base(&self) -> &Base {
        &self.b
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.b
    }
    fn hint(&self, _t: &Tools) -> String {
        t0(match self.stage {
            0 => "m3d.tool.fa_pick",
            1 => "m3d.tool.fa_hinge",
            _ => "m3d.tool.fa_turn",
        })
    }
    fn vcb_label(&self, _t: &Tools) -> String {
        t0("m3d.vcb.angle")
    }
    fn mv(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        self.b.last_ev = Some(*ev);
        if self.stage == 0 {
            let sc = t.host.scene();
            let s = crate::infer::pick(&sc, &t.host.cam, ev.x, ev.y, &t.host.path, 7.0);
            let f = s.filter(|s| s.t == "f").and_then(|s| sc.face(&t.host.path, s.id));
            t.host.overlay(f.map(|f| Overlay {
                faces: Some(f.tris.clone()),
                tip: Some(t0("m3d.tool.fa_this_face")),
                ..Overlay::default()
            }));
            return Ok(());
        }
        if self.stage == 1 {
            self.cand = self.nearest_edge(t, ev);
            self.draw(t, None);
            return Ok(());
        }
        self.drag(t, ev);
        Ok(())
    }
    fn up(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        self.b.last_ev = Some(*ev);
        if self.stage == 0 {
            let sc = t.host.scene();
            let s = crate::infer::pick(&sc, &t.host.cam, ev.x, ev.y, &t.host.path, 7.0);
            let Some(s) = s.filter(|s| s.t == "f") else {
                t.host.print(t0("m3d.tool.fa_need"));
                return Ok(());
            };
            return self.begin(t, s.id);
        }
        if self.stage == 1 {
            let e = self.nearest_edge(t, ev);
            if e.is_none() {
                let sc = t.host.scene();
                let s = crate::infer::pick(&sc, &t.host.cam, ev.x, ev.y, &t.host.path, 7.0);
                if let Some(s) = s.filter(|s| s.t == "f" && Some(s.id) != self.fid) {
                    return self.begin(t, s.id);
                }
            }
            if let Some(e) = e {
                self.hinge = Some(e);
            }
            self.start_turn(t);
            return Ok(());
        }
        self.finish(t);
        Ok(())
    }
    fn state(&self) -> serde_json::Value {
        serde_json::json!({"fid": self.fid, "hinge": self.hinge, "stage": self.stage, "refusal": self.refusal})
    }
    fn raw_value(&mut self, t: &mut Tools, text: &str) -> Res<Option<bool>> {
        let Some(spec) = parse_angle(text) else { return Ok(None) };
        let Some(fid) = self.fid else {
            t.host.print(t0("m3d.tool.fa_need"));
            return Ok(Some(true));
        };
        if self.stage == 2 {
            let _ = t.host.model.abort();
            self.stage = 1;
        }
        let Some(hinge) = self.hinge else { return Ok(Some(true)) };
        let path = t.host.path.clone();
        let scope = t.scope();
        let mut msg: Option<String> = None;
        let r = t.host.model.change(&t0("m3d.undo.faceangle"), |m| {
            let id = m.context(&path).ok_or(cc_m3d::Error::Type)?.def;
            let d = m.def_mut(&id).ok_or(cc_m3d::Error::Type)?;
            match set_face_angle(d, fid, hinge, &spec) {
                Ok(_) => Ok(()),
                Err(e) => {
                    msg = Some(e.to_string());
                    Err(e)
                }
            }
        });
        let _ = scope;
        if let Some(message) = msg {
            t.host.print(message.clone());
            self.draw(t, Some(message.clone()));
            t.host.changed();
            t.host.tip(message);
            return Ok(Some(true));
        }
        if let Err(e) = r {
            t.host.print(e.to_string());
            return Ok(Some(true));
        }
        self.back(t);
        let c = t.ctx();
        let a = t.host.model.def(&c.def).map_or(f64::NAN, |d| angle_from_level(d, fid));
        let done = tr("m3d.tool.fa_done", &[("a", &show(a))]);
        t.host.tip(done);
        Ok(Some(true))
    }
    fn value(&mut self, t: &mut Tools, _v: &crate::units::Value, _text: &str) -> Res<super::Ret> {
        t.host.print(t0("m3d.tool.fa_value"));
        Ok(super::Ret::True)
    }
    fn cancel(&mut self, t: &mut Tools) -> Res<()> {
        if self.stage == 2 {
            let _ = t.host.model.abort();
            t.host.changed();
        }
        self.reset_();
        Ok(())
    }
    fn reset(&mut self, _t: &mut Tools) -> bool {
        self.reset_();
        true
    }
}
