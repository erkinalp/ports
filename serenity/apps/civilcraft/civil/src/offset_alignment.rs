//! offset-alignment.js — an alignment linked to a parent alignment by a station / offset table (plan) and a station /
//! cross-slope and / or station / elevation table (profile) (0.13 WB.11): the parent's element curvature, the offset line's
//! pieces, the exact length by 8-point Gauss–Legendre, the own stationing, the point / elevation / slope at a parent or own
//! station, the key stations, the profile samples and the clean functions for untrusted records.

#![allow(
    clippy::too_many_lines,
    clippy::indexing_slicing,
    clippy::similar_names,
    clippy::map_unwrap_or,
    clippy::collapsible_if,
    clippy::too_many_arguments,
    clippy::manual_range_contains,
    clippy::needless_range_loop,
    clippy::cast_precision_loss,
    clippy::excessive_precision,
    clippy::needless_borrow,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use crate::alignment::{Alignment, Element};
use crate::geo::P2;
use crate::js::arr;
use crate::profile::{Profile, Pvi, build_profile};
use serde_json::{Map, Value, json};

pub const MAX_OA: usize = 400;
pub const MAX_ROWS: usize = 2000;
pub const TRANSITIONS: [&str; 3] = ["taper", "curve", "straight"];
const GX: [f64; 8] = [
    -0.9602898564975363,
    -0.7966664774136267,
    -0.5255324099163290,
    -0.1834346424956498,
    0.1834346424956498,
    0.5255324099163290,
    0.7966664774136267,
    0.9602898564975363,
];
const GW: [f64; 8] = [
    0.1012285362903763,
    0.2223810344533745,
    0.3137066458778873,
    0.3626837833783620,
    0.3626837833783620,
    0.3137066458778873,
    0.2223810344533745,
    0.1012285362903763,
];
fn gauss(f: &dyn Fn(f64) -> f64, a: f64, b: f64, panels: usize) -> f64 {
    let h = (b - a) / panels as f64;
    let mut s = 0.0;
    for p in 0..panels {
        let m = a + h * (p as f64 + 0.5);
        for k in 0..8 {
            s += GW[k] * f(m + (h / 2.0) * GX[k]);
        }
    }
    (s * h) / 2.0
}
fn clean(v: &Value, n: usize) -> String {
    let s = v.as_str().unwrap_or("");
    s.chars().map(|c| if (c as u32) < 0x20 || c as u32 == 0x7f { ' ' } else { c }).collect::<String>().trim().chars().take(n).collect()
}
fn n(v: Option<&Value>, k: &str) -> Option<f64> {
    v.and_then(|v| v.get(k)).and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// `cleanHz(list)`: the plan table (untrusted).
pub fn clean_hz(list: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for q in arr(list).iter().take(MAX_ROWS) {
        if !q.is_object() {
            continue;
        }
        let (Some(sta), Some(off)) = (n(Some(q), "sta"), n(Some(q), "off")) else { continue };
        if sta.abs() > 1e9 || off.abs() > 1e6 {
            continue;
        }
        let mut e = Map::new();
        e.insert("sta".into(), json!(sta));
        e.insert("off".into(), json!(off));
        if matches!(q.get("tr").and_then(Value::as_str), Some("curve" | "straight")) {
            e.insert("tr".into(), q["tr"].clone());
        }
        if let Some(w) = n(Some(q), "widen").filter(|w| *w > 0.0 && *w <= 1e6) {
            e.insert("widen".into(), json!(w));
        }
        out.push(Value::Object(e));
    }
    out.sort_by(|a, b| a["sta"].as_f64().partial_cmp(&b["sta"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
    out
}
/// `cleanVt(list)`: the profile table (untrusted).
pub fn clean_vt(list: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for q in arr(list).iter().take(MAX_ROWS) {
        if !q.is_object() {
            continue;
        }
        let Some(sta) = n(Some(q), "sta") else { continue };
        if sta.abs() > 1e9 {
            continue;
        }
        if let Some(slope) = n(Some(q), "slope").filter(|s| s.abs() <= 5.0) {
            out.push(json!({ "sta": sta, "slope": slope }));
        } else if let Some(z) = n(Some(q), "z").filter(|z| z.abs() <= 1e7) {
            let mut m = Map::new();
            m.insert("sta".into(), json!(sta));
            m.insert("z".into(), json!(z));
            if let Some(l) = n(Some(q), "L").filter(|l| *l > 0.0 && *l <= 1e7) {
                m.insert("L".into(), json!(l));
            }
            out.push(Value::Object(m));
        }
    }
    out.sort_by(|a, b| a["sta"].as_f64().partial_cmp(&b["sta"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
    out
}
/// `cleanOffsetAlignment(o)` (untrusted): the record or None.
pub fn clean_offset_alignment(o: Option<&Value>) -> Option<Value> {
    let o = o?.as_object()?;
    let parent = o.get("parent").and_then(Value::as_str).unwrap_or("");
    let parent_ok = {
        let al: String = parent.chars().take_while(|c| c.is_ascii_lowercase()).collect();
        let rest = &parent[al.len()..];
        !al.is_empty() && !rest.is_empty() && rest.len() <= 16 && rest.chars().all(|c| c.is_ascii_digit())
    };
    if !parent_ok {
        return None;
    }
    let hz = clean_hz(o.get("hz"));
    if hz.is_empty() {
        return None;
    }
    let id = o.get("id").and_then(Value::as_str).filter(|id| {
        let p: String = id.chars().take_while(|c| c.is_ascii_lowercase()).collect();
        let r = &id[p.len()..];
        !p.is_empty() && !r.is_empty() && r.len() <= 16 && r.chars().all(|c| c.is_ascii_digit())
    });
    let mut out = Map::new();
    out.insert("id".into(), id.map_or(Value::Null, |s| json!(s)));
    let name = clean(o.get("name").unwrap_or(&Value::Null), 120);
    out.insert("name".into(), json!(if name.is_empty() { crate::i18n::t("oa.name.default", &[]) } else { name }));
    out.insert("parent".into(), json!(parent));
    out.insert("hz".into(), Value::Array(hz));
    let vt = clean_vt(o.get("vt"));
    if !vt.is_empty() {
        out.insert("vt".into(), Value::Array(vt));
    }
    for k in ["from", "to", "start"] {
        if let Some(x) = n(Some(&Value::Object(o.clone())), k).filter(|x| x.abs() <= 1e9) {
            out.insert(k.into(), json!(x));
        }
    }
    if let (Some(f), Some(t)) = (out.get("from").and_then(Value::as_f64), out.get("to").and_then(Value::as_f64)) {
        if t <= f {
            out.remove("to");
        }
    }
    if o.get("on").and_then(Value::as_bool) == Some(false) {
        out.insert("on".into(), json!(false));
    }
    Some(Value::Object(out))
}

#[derive(Clone, Debug)]
struct Entry {
    s: f64,
    o: f64,
    tr: String,
}
#[derive(Clone, Debug)]
struct G {
    o0: f64,
    o1: f64,
    s0: f64,
    s1: f64,
    tr: String,
    flat: bool,
}
#[derive(Clone, Debug)]
struct Piece {
    a: f64,
    b: f64,
    chord: bool,
    g: G,
    el: Option<Element>,
    cum0: f64,
    speed: f64,
    const_speed: bool,
    len: f64,
}

/// The offset alignment object (`buildOffsetAlignment(rec, parentAl, parentProfile)`).
#[derive(Clone)]
pub struct OffsetAlignment {
    pub id: Option<String>,
    pub name: String,
    pub parent: String,
    pub errors: Vec<String>,
    pub al: Alignment,
    pub pp: Option<Profile>,
    pieces: Vec<Piece>,
    pub length: f64,
    pub s0: f64,
    pub s1: f64,
    pub start: f64,
    pub end: f64,
    entries: Vec<Entry>,
    slopes: Vec<(f64, f64)>,
    zs: Vec<Pvi>,
    own: Option<Profile>,
    rec_from: Option<f64>,
    rec_to: Option<f64>,
    rec_start: Option<f64>,
}
impl OffsetAlignment {
    pub fn ok(&self) -> bool {
        self.errors.is_empty() && !self.pieces.is_empty()
    }
    fn seg(&self, s: f64) -> G {
        let e = &self.entries;
        if s <= e[0].s || e.len() == 1 {
            return G { o0: e[0].o, o1: e[0].o, s0: e[0].s, s1: e[0].s, tr: "taper".into(), flat: true };
        }
        if s >= e[e.len() - 1].s {
            let l = &e[e.len() - 1];
            return G { o0: l.o, o1: l.o, s0: l.s, s1: l.s, tr: "taper".into(), flat: true };
        }
        let (mut lo, mut hi) = (0usize, e.len() - 1);
        while hi - lo > 1 {
            let m = (lo + hi) / 2;
            if e[m].s <= s {
                lo = m;
            } else {
                hi = m;
            }
        }
        G { o0: e[lo].o, o1: e[hi].o, s0: e[lo].s, s1: e[hi].s, tr: e[hi].tr.clone(), flat: false }
    }
    fn off(&self, s: f64, g: &G) -> (f64, f64) {
        if g.flat || g.o0 == g.o1 {
            return (g.o0, 0.0);
        }
        let l = g.s1 - g.s0;
        let u = ((s - g.s0) / l).clamp(0.0, 1.0);
        let d = g.o1 - g.o0;
        if g.tr == "curve" { (g.o0 + d * u * u * (3.0 - 2.0 * u), d * 6.0 * u * (1.0 - u) / l) } else { (g.o0 + d * u, d / l) }
    }
    fn kappa_el(&self, e: &Element, psta: f64) -> f64 {
        match e {
            Element::Line { .. } => 0.0,
            Element::Arc(a) => (if a.ccw { 1.0 } else { -1.0 }) / a.r,
            Element::Spiral(sp) => {
                let sg = if sp.ccw { 1.0 } else { -1.0 };
                let s = sp.len.min((psta - sp.sta).max(0.0));
                if sp.io == "cs" {
                    return sp.k1 + ((sp.k2 - sp.k1) * s) / sp.len;
                }
                if sp.tr == "cubic" {
                    let h = sp.len * 1e-4;
                    let c = (sp.len - h).min(h.max(s));
                    let d1 = self.al.point_at(sp.sta + c + h).map_or(0.0, |p| p.dir);
                    let d0 = self.al.point_at(sp.sta + c - h).map_or(0.0, |p| p.dir);
                    return (d1 - d0) / (2.0 * h);
                }
                let ls = sp.lp;
                let u = if sp.io == "in" { s / ls } else { (sp.len - s) / ls };
                (sg * crate::alignment::transition_shape(sp.tr, u.clamp(0.0, 1.0))) / sp.r
            }
        }
    }
    fn as_offset(&self, x: f64, y: f64, psta: f64) -> f64 {
        let p = self.al.point_at(psta).unwrap_or(crate::alignment::At { x, y, dir: 0.0 });
        (x - p.x) * p.dir.sin() - (y - p.y) * p.dir.cos()
    }
    fn chord_at(&self, g: &G, psta: f64) -> (f64, f64, f64, f64) {
        let a = self.al.point_at(g.s0).unwrap_or(crate::alignment::At { x: 0.0, y: 0.0, dir: 0.0 });
        let b = self.al.point_at(g.s1).unwrap_or(crate::alignment::At { x: 0.0, y: 0.0, dir: 0.0 });
        let q0 = P2 { x: a.x + g.o0 * a.dir.sin(), y: a.y - g.o0 * a.dir.cos() };
        let q1 = P2 { x: b.x + g.o1 * b.dir.sin(), y: b.y - g.o1 * b.dir.cos() };
        let len = (q1.x - q0.x).hypot(q1.y - q0.y);
        let dir = (q1.y - q0.y).atan2(q1.x - q0.x);
        let u = (psta - g.s0) / (g.s1 - g.s0);
        (q0.x + (q1.x - q0.x) * u, q0.y + (q1.y - q0.y) * u, dir, len / (g.s1 - g.s0))
    }
    /// The signed offset from the parent at parent station `psta` (right +).
    pub fn offset_at(&self, psta: f64) -> f64 {
        let g = self.seg(psta);
        if g.tr == "straight" && !g.flat {
            let q = self.chord_at(&g, psta);
            return self.as_offset(q.0, q.1, psta);
        }
        self.off(psta, &g).0
    }
    fn speed(&self, p: &Piece, x: f64) -> f64 {
        let (o, d) = self.off(x, &p.g);
        let k = p.el.as_ref().map_or(0.0, |e| self.kappa_el(e, x));
        (1.0 + k * o).hypot(d)
    }
    fn geom(&self, p: &Piece, psta: f64) -> (f64, f64, f64, f64) {
        if p.chord {
            let q = self.chord_at(&p.g, psta);
            return (q.0, q.1, q.2, self.as_offset(q.0, q.1, psta));
        }
        let (o, d) = self.off(psta, &p.g);
        let at = self.al.point_at(psta).unwrap_or(crate::alignment::At { x: 0.0, y: 0.0, dir: 0.0 });
        let k = p.el.as_ref().map_or(0.0, |e| self.kappa_el(e, psta));
        (at.x + o * at.dir.sin(), at.y - o * at.dir.cos(), at.dir - d.atan2(1.0 + k * o), o)
    }
    /// Own station of parent station `psta`.
    pub fn station_of_parent(&self, psta: f64) -> Option<f64> {
        if !self.ok() {
            return None;
        }
        let x = psta.clamp(self.s0, self.s1);
        let p = self.piece_at(x);
        let d = if p.const_speed { p.speed * (x - p.a) } else { gauss(&|q| self.speed(p, q), p.a, x, 8) };
        Some(self.start + p.cum0 + d)
    }
    fn piece_at(&self, psta: f64) -> &Piece {
        if psta <= self.pieces[0].a {
            return &self.pieces[0];
        }
        for p in &self.pieces {
            if psta <= p.b + 1e-12 {
                return p;
            }
        }
        &self.pieces[self.pieces.len() - 1]
    }
    /// The parent station at own station `sta`.
    pub fn parent_station_of(&self, sta: f64) -> Option<f64> {
        if !self.ok() {
            return None;
        }
        let d = (sta - self.start).clamp(0.0, self.length);
        let mut p = &self.pieces[self.pieces.len() - 1];
        for q in &self.pieces {
            if d <= q.cum0 + q.len + 1e-12 {
                p = q;
                break;
            }
        }
        let want = d - p.cum0;
        if p.const_speed || p.chord {
            return Some(p.a + want / p.speed);
        }
        let mut x = p.a + (want / p.len) * (p.b - p.a);
        let (mut lo, mut hi) = (p.a, p.b);
        for _ in 0..60 {
            let f = gauss(&|q| self.speed(p, q), p.a, x, 8) - want;
            if f.abs() < 1e-13 * p.len.max(1.0) {
                break;
            }
            if f > 0.0 {
                hi = x;
            } else {
                lo = x;
            }
            let nx = x - f / self.speed(p, x);
            x = if nx > lo && nx < hi { nx } else { (lo + hi) / 2.0 };
        }
        Some(x)
    }
    /// `atParentStation(psta)`: the point, direction, own station, offset, elevation, cross slope and outside flag.
    pub fn at_parent_station(&self, psta: f64) -> Value {
        if !self.ok() {
            return Value::Null;
        }
        let x = psta.clamp(self.s0, self.s1);
        let g = self.geom(self.piece_at(x), x);
        json!({ "x": g.0, "y": g.1, "dir": g.2, "sta": self.station_of_parent(x), "psta": x, "off": g.3,
            "z": self.elevation_at_parent(x), "slope": self.slope_at_parent(x), "outside": psta < self.s0 - 1e-9 || psta > self.s1 + 1e-9 })
    }
    /// `pointAt(sta)`: at own station.
    pub fn point_at(&self, sta: f64) -> Value {
        if !self.ok() {
            return Value::Null;
        }
        let ps = self.parent_station_of(sta).unwrap_or(self.s0);
        let g = self.geom(self.piece_at(ps), ps);
        json!({ "x": g.0, "y": g.1, "dir": g.2, "psta": ps, "off": g.3, "z": self.elevation_at_parent(ps) })
    }
    /// `slopeAtParent(psta)`: the cross slope of the profile table (or the own profile against the parent's).
    pub fn slope_at_parent(&self, psta: f64) -> Option<f64> {
        if self.zs.len() >= 2 {
            if let Some(own) = &self.own {
                if psta >= self.zs[0].sta - 1e-9 && psta <= self.zs[self.zs.len() - 1].sta + 1e-9 {
                    let z = own.elevation_at(psta);
                    let pz = self.pp.as_ref().and_then(|p| p.elevation_at(psta));
                    let o = self.offset_at(psta);
                    return match (z, pz) {
                        (Some(z), Some(pz)) if o.abs() >= 1e-12 => Some((z - pz) / o),
                        _ => None,
                    };
                }
            }
        }
        let s = &self.slopes;
        if s.is_empty() {
            return Some(0.0);
        }
        if psta <= s[0].0 {
            return Some(s[0].1);
        }
        if psta >= s[s.len() - 1].0 {
            return Some(s[s.len() - 1].1);
        }
        let mut i = 0usize;
        while i + 1 < s.len() && s[i + 1].0 < psta {
            i += 1;
        }
        let a = s[i];
        let b = s[i + 1];
        Some(a.1 + ((b.1 - a.1) * (psta - a.0)) / (b.0 - a.0))
    }
    /// `elevationAtParent(psta)`.
    pub fn elevation_at_parent(&self, psta: f64) -> Option<f64> {
        if !self.ok() {
            return None;
        }
        if self.zs.len() >= 2 {
            if let Some(own) = &self.own {
                if psta >= self.zs[0].sta - 1e-9 && psta <= self.zs[self.zs.len() - 1].sta + 1e-9 {
                    return own.elevation_at(psta);
                }
            }
        }
        let pz = self.pp.as_ref().and_then(|p| p.elevation_at(psta))?;
        let s = self.slope_at_parent(psta)?;
        Some(pz + s * self.offset_at(psta))
    }
    /// `elevationAt(sta)`.
    pub fn elevation_at(&self, sta: f64) -> Option<f64> {
        let ps = if self.ok() { self.parent_station_of(sta) } else { None }?;
        self.elevation_at_parent(ps)
    }
    /// `keyStations()`: the parent range ends and the table's stations in range, with their own stations.
    pub fn key_stations(&self) -> Vec<(f64, f64)> {
        if !self.ok() {
            return Vec::new();
        }
        let mut s = vec![self.s0, self.s1];
        for q in &self.entries {
            if q.s > self.s0 && q.s < self.s1 {
                s.push(q.s);
            }
        }
        for q in &self.zs {
            if q.sta > self.s0 && q.sta < self.s1 {
                s.push(q.sta);
            }
        }
        s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        s.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        s.into_iter().map(|psta| (psta, self.station_of_parent(psta).unwrap_or(psta))).collect()
    }
    /// `profileSamples(step)`: samples of the parent station / own station / elevation.
    pub fn profile_samples(&self, step: f64) -> Vec<Value> {
        if !self.ok() {
            return Vec::new();
        }
        let st = if step > 0.0 { step } else { ((self.s1 - self.s0) / 200.0).max(1e-3) };
        let mut s: Vec<f64> = self.key_stations().into_iter().map(|(p, _)| p).collect();
        let mut x = self.s0;
        while x < self.s1 {
            s.push((x * 1e9).round() / 1e9);
            x += st;
        }
        if let Some(own) = &self.own {
            for c in &own.curves {
                for k in 0..=16 {
                    let x = c.bvc + (c.l * k as f64) / 16.0;
                    if x > self.s0 && x < self.s1 {
                        s.push(x);
                    }
                }
            }
        }
        s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        s.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        s.into_iter()
            .map(|psta| json!({ "psta": psta, "sta": self.station_of_parent(psta), "z": self.elevation_at_parent(psta) }))
            .collect()
    }
    /// `toProfile()`: a Profile of the samples with a z.
    pub fn to_profile(&self) -> Option<Profile> {
        let pts: Vec<Pvi> = self
            .profile_samples(0.0)
            .into_iter()
            .filter_map(|q| Some(Pvi { sta: q.get("sta")?.as_f64()?, z: q.get("z")?.as_f64()?, l: Some(0.0), k: None, r: 0.0 }))
            .collect();
        (pts.len() >= 2).then(|| build_profile(&pts))
    }
    /// `polyline(maxSeg, maxTurn)`: the offset line as plan points with their own stations.
    pub fn polyline(&self, max_seg: f64, max_turn: f64) -> Vec<Value> {
        if !self.ok() {
            return Vec::new();
        }
        let ang_diff = |a: f64, b: f64| -> f64 {
            let mut d = a - b;
            while d > std::f64::consts::PI {
                d -= 2.0 * std::f64::consts::PI;
            }
            while d < -std::f64::consts::PI {
                d += 2.0 * std::f64::consts::PI;
            }
            d
        };
        let mut out: Vec<Value> = Vec::new();
        for p in &self.pieces {
            let (ax, ay, adir, _) = self.geom(p, p.a);
            let (bx, by, bdir, _) = self.geom(p, p.b);
            if out.is_empty() {
                out.push(json!({ "x": ax, "y": ay, "sta": self.start + p.cum0 }));
            }
            let mut n = 1.0f64;
            if !p.chord {
                let (_, _, mdir, _) = self.geom(p, (p.a + p.b) / 2.0);
                let turn = ang_diff(mdir, adir).abs() + ang_diff(bdir, mdir).abs();
                n = 1.0f64.max((turn / max_turn).ceil()).max(if max_seg.is_finite() { (p.len / max_seg).ceil() } else { 1.0 });
            } else if max_seg.is_finite() {
                n = 1.0f64.max((p.len / max_seg).ceil());
            }
            let ni = n.max(1.0) as usize;
            for k in 1..=ni {
                let x = p.a + ((p.b - p.a) * k as f64) / ni as f64;
                let (gx, gy, _, _) = if k == ni { (bx, by, bdir, 0.0) } else { self.geom(p, x) };
                let inc = if k == ni {
                    p.len
                } else if p.const_speed || p.chord {
                    p.speed * (x - p.a)
                } else {
                    gauss(&|q| self.speed(p, q), p.a, x, 8)
                };
                out.push(json!({ "x": gx, "y": gy, "sta": self.start + p.cum0 + inc }));
            }
        }
        out
    }
    /// `toAlignment()`: the offset line as an `Alignment` (an exact line for a constant offset on a line, an exact
    /// concentric arc on an arc, chords of at most 1/2880 radian of turn otherwise).
    pub fn to_alignment(&self) -> Option<Alignment> {
        if !self.ok() {
            return None;
        }
        let mut els: Vec<Element> = Vec::new();
        for p in &self.pieces {
            let sta = self.start + p.cum0;
            let (ax, ay, adir, _) = self.geom(p, p.a);
            let (bx, by, bdir, _) = self.geom(p, p.b);
            let el = p.el.clone();
            if !p.chord && p.g.o0 == p.g.o1 {
                if let Some(e @ Element::Line { .. }) = &el {
                    let _ = e;
                    els.push(Element::Line { p0: P2 { x: ax, y: ay }, p1: P2 { x: bx, y: by }, dir: adir, sta, len: p.len });
                    continue;
                }
                if let Some(Element::Arc(e)) = &el {
                    let o = p.g.o0;
                    let r = if e.ccw { e.r + o } else { e.r - o };
                    let c = e.c;
                    let a0 = (ay - c.y).atan2(ax - c.x);
                    let delta = p.len / r;
                    els.push(Element::Arc(crate::alignment::Arc {
                        p0: P2 { x: ax, y: ay },
                        p1: P2 { x: bx, y: by },
                        c,
                        r,
                        ccw: e.ccw,
                        delta,
                        a0,
                        sta,
                        len: p.len,
                        pi: P2 { x: ax, y: ay },
                        pi_index: e.pi_index,
                        t: r * (delta / 2.0).tan(),
                        e: r * (1.0 / (delta / 2.0).cos() - 1.0),
                        m: r * (1.0 - (delta / 2.0).cos()),
                        sp_in: None,
                        sp_out: None,
                        chord: 2.0 * r * (delta / 2.0).sin(),
                        dir_in: adir,
                        dir_out: bdir,
                    }));
                    continue;
                }
            }
            if p.chord || matches!(p.el, Some(Element::Line { .. })) && p.g.tr != "curve" {
                els.push(Element::Line {
                    p0: P2 { x: ax, y: ay },
                    p1: P2 { x: bx, y: by },
                    dir: (by - ay).atan2(bx - ax),
                    sta,
                    len: p.len,
                });
                continue;
            }
            // chords of at most 1/2880 radian of turn
            let (_, _, mdir, _) = self.geom(p, (p.a + p.b) / 2.0);
            let ad = |a: f64, b: f64| -> f64 {
                let mut d = a - b;
                while d > std::f64::consts::PI {
                    d -= 2.0 * std::f64::consts::PI;
                }
                while d < -std::f64::consts::PI {
                    d += 2.0 * std::f64::consts::PI;
                }
                d
            };
            let turn = ad(mdir, adir).abs() + ad(bdir, mdir).abs();
            let n = (turn / (std::f64::consts::PI / 2880.0)).ceil().max(1.0) as usize;
            let (mut qx, mut qy) = (ax, ay);
            let mut cs = sta;
            for k in 1..=n {
                let x = p.a + ((p.b - p.a) * k as f64) / n as f64;
                let (gx, gy, _, _) = if k == n { (bx, by, bdir, 0.0) } else { self.geom(p, x) };
                let end = if k == n {
                    sta + p.len
                } else if p.const_speed {
                    sta + p.speed * (x - p.a)
                } else {
                    sta + gauss(&|z| self.speed(p, z), p.a, x, 8)
                };
                els.push(Element::Line {
                    p0: P2 { x: qx, y: qy },
                    p1: P2 { x: gx, y: gy },
                    dir: (gy - qy).atan2(gx - qx),
                    sta: cs,
                    len: end - cs,
                });
                qx = gx;
                qy = gy;
                cs = end;
            }
        }
        Some(Alignment::new(els, self.start, Vec::new(), Vec::new()))
    }
    /// `stationOffsetAt(x, y)`: the nearest place on the offset line to a plan point.
    pub fn station_offset_at(&self, x: f64, y: f64) -> Value {
        if !self.ok() {
            return Value::Null;
        }
        let Some(al) = self.to_alignment() else { return Value::Null };
        let Some(r) = al.station_offset(x, y) else { return Value::Null };
        let h = (self.length * 1e-3).max(1e-6);
        let f = |s: f64| -> f64 {
            let g = self.point_at(s);
            let gx = g.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let gy = g.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            let gd = g.get("dir").and_then(Value::as_f64).unwrap_or(0.0);
            (gx - x) * gd.cos() + (gy - y) * gd.sin()
        };
        let mut lo = self.start.max(r.sta - h);
        let mut hi = self.end.min(r.sta + h);
        let mut s = r.sta;
        if f(lo) < 0.0 && f(hi) > 0.0 {
            for _ in 0..80 {
                s = (lo + hi) / 2.0;
                if f(s) < 0.0 {
                    lo = s;
                } else {
                    hi = s;
                }
            }
            s = (lo + hi) / 2.0;
        }
        let g = self.point_at(s);
        let gx = g.get("x").and_then(Value::as_f64).unwrap_or(0.0);
        let gy = g.get("y").and_then(Value::as_f64).unwrap_or(0.0);
        let gd = g.get("dir").and_then(Value::as_f64).unwrap_or(0.0);
        let psta = g.get("psta").and_then(Value::as_f64).unwrap_or(s);
        let parent_off = self.as_offset(x, y, psta);
        let off = (x - gx) * gd.sin() - (y - gy) * gd.cos();
        let along = (x - gx) * gd.cos() + (y - gy) * gd.sin();
        json!({ "sta": s, "psta": psta, "off": off, "parentOff": parent_off, "x": gx, "y": gy, "dir": gd, "z": g.get("z").cloned().unwrap_or(Value::Null),
            "dist": (x - gx).hypot(y - gy), "outside": (s <= self.start + 1e-9 && along < -1e-9) || (s >= self.end - 1e-9 && along > 1e-9) })
    }
    /// `facts()`.
    pub fn facts(&self) -> Option<Value> {
        if !self.ok() {
            return None;
        }
        let ks = self.key_stations();
        let offs: Vec<f64> = ks.iter().map(|(p, _)| self.offset_at(*p)).collect();
        let min_off = offs.iter().copied().fold(f64::INFINITY, f64::min);
        let max_off = offs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Some(json!({ "length": self.length, "start": self.start, "end": self.end, "S0": self.s0, "S1": self.s1,
            "minOff": min_off, "maxOff": max_off, "parentLength": self.s1 - self.s0, "hasProfile": self.elevation_at_parent((self.s0 + self.s1) / 2.0).is_some() }))
    }
}

fn expand(hz: &[Value], errors: &mut Vec<String>) -> Vec<Entry> {
    let mut e: Vec<(f64, f64, String)> = Vec::new();
    for (i, q) in hz.iter().enumerate() {
        let sta = q["sta"].as_f64().unwrap_or(0.0);
        let off = q["off"].as_f64().unwrap_or(0.0);
        let mut tr = q.get("tr").and_then(Value::as_str).unwrap_or("taper").to_string();
        if i == 0 {
            tr = "taper".into();
        }
        let widen = q.get("widen").and_then(Value::as_f64).unwrap_or(0.0);
        if i > 0 && widen > 0.0 {
            let prev = hz[i - 1]["off"].as_f64().unwrap_or(0.0);
            e.push((sta, prev, "taper".into()));
            e.push((sta + widen, off, q.get("tr").and_then(Value::as_str).unwrap_or("taper").to_string()));
        } else {
            e.push((sta, off, tr));
        }
    }
    let mut out: Vec<Entry> = Vec::new();
    for (s, o, tr) in e {
        if let Some(last) = out.last() {
            if s < last.s - 1e-9 {
                errors.push(crate::i18n::t("oa.err.order", &[("sta", crate::i18n::F::from(crate::js::num_to_string(last.s)))]));
                continue;
            }
            if s - last.s < 1e-9 {
                if (o - last.o).abs() > 1e-12 {
                    errors.push(crate::i18n::t("oa.err.same", &[("sta", crate::i18n::F::from(crate::js::num_to_string(last.s)))]));
                }
                continue;
            }
        }
        out.push(Entry { s, o, tr });
    }
    out
}

/// `buildOffsetAlignment(rec, parentAl, parentProfile)`.
pub fn build_offset_alignment(rec: &Value, al: Option<&Alignment>, prof: Option<&Profile>) -> OffsetAlignment {
    let mut errors: Vec<String> = Vec::new();
    let empty_al = Alignment::new(Vec::new(), 0.0, Vec::new(), Vec::new());
    let al_ref = al.unwrap_or(&empty_al);
    let parent = rec.get("parent").and_then(Value::as_str).unwrap_or("").to_string();
    let id = rec.get("id").and_then(Value::as_str).map(str::to_string);
    let name = rec.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let pp = prof.filter(|p| p.errors.is_empty()).cloned();
    let mut oa = OffsetAlignment {
        id,
        name,
        parent,
        errors: errors.clone(),
        al: al_ref.clone(),
        pp,
        pieces: Vec::new(),
        length: 0.0,
        s0: 0.0,
        s1: 0.0,
        start: 0.0,
        end: 0.0,
        entries: Vec::new(),
        slopes: Vec::new(),
        zs: Vec::new(),
        own: None,
        rec_from: n(Some(rec), "from"),
        rec_to: n(Some(rec), "to"),
        rec_start: n(Some(rec), "start"),
    };
    if !al_ref.ok() {
        oa.errors.push(crate::i18n::t("oa.err.parent", &[]));
        return oa;
    }
    let entries = expand(arr(rec.get("hz")), &mut errors);
    if entries.is_empty() {
        oa.errors.push(crate::i18n::t("oa.err.none", &[]));
        return oa;
    }
    oa.s0 = al_ref.start.max(oa.rec_from.unwrap_or(al_ref.start));
    oa.s1 = al_ref.end.min(oa.rec_to.unwrap_or(al_ref.end));
    if !(oa.s1 - oa.s0 > 1e-9) {
        oa.errors.push(crate::i18n::t("oa.err.range", &[]));
        return oa;
    }
    let mut slopes: Vec<(f64, f64)> = Vec::new();
    let mut zs_raw: Vec<Value> = Vec::new();
    let mut zs: Vec<Pvi> = Vec::new();
    for q in arr(rec.get("vt")) {
        if let Some(s) = q.get("slope").and_then(Value::as_f64).filter(|s| s.is_finite()) {
            slopes.push((q["sta"].as_f64().unwrap_or(0.0), s));
        }
        if let Some(z) = q.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()) {
            zs_raw.push(q.clone());
            zs.push(Pvi { sta: q["sta"].as_f64().unwrap_or(0.0), z, l: q.get("L").and_then(Value::as_f64), k: None, r: 0.0 });
        }
    }
    if zs.len() == 1 {
        errors.push(crate::i18n::t("oa.err.onez", &[]));
    }
    for i in 1..zs.len() {
        if zs[i].sta - zs[i - 1].sta < 1e-6 {
            errors.push(crate::i18n::t("oa.err.zsame", &[("sta", crate::i18n::F::from(crate::js::num_to_string(zs[i].sta)))]));
        }
    }
    for i in 1..slopes.len() {
        if slopes[i].0 - slopes[i - 1].0 < 1e-9 {
            errors.push(crate::i18n::t("oa.err.slopesame", &[("sta", crate::i18n::F::from(crate::js::num_to_string(slopes[i].0)))]));
        }
    }
    if zs.len() >= 2 && errors.is_empty() {
        let own = build_profile(&zs);
        if !own.errors.is_empty() {
            errors.extend(own.errors.clone());
            oa.own = None;
        } else {
            oa.own = Some(own);
        }
    }
    oa.entries = entries;
    oa.slopes = slopes;
    oa.zs = zs;
    oa.errors = errors;
    if !oa.errors.is_empty() {
        return oa;
    }
    build_pieces(&mut oa);
    oa
}

fn kappa(_al: &Alignment, e: &Element) -> f64 {
    match e {
        Element::Line { .. } => 0.0,
        Element::Arc(a) => (if a.ccw { 1.0 } else { -1.0 }) / a.r,
        Element::Spiral(sp) => {
            let sg = if sp.ccw { 1.0 } else { -1.0 };
            let s = sp.len / 2.0;
            if sp.io == "cs" {
                return sp.k1 + ((sp.k2 - sp.k1) * s) / sp.len;
            }
            let ls = sp.lp;
            let u = if sp.io == "in" { s / ls } else { (sp.len - s) / ls };
            (sg * crate::alignment::transition_shape(sp.tr, u.clamp(0.0, 1.0))) / sp.r
        }
    }
}
fn off_of(g: &G, s: f64) -> (f64, f64) {
    if g.flat || g.o0 == g.o1 {
        return (g.o0, 0.0);
    }
    let l = g.s1 - g.s0;
    let u = ((s - g.s0) / l).clamp(0.0, 1.0);
    let d = g.o1 - g.o0;
    if g.tr == "curve" { (g.o0 + d * u * u * (3.0 - 2.0 * u), d * 6.0 * u * (1.0 - u) / l) } else { (g.o0 + d * u, d / l) }
}
fn build_pieces(oa: &mut OffsetAlignment) {
    let al = oa.al.clone();
    let e = oa.entries.clone();
    let (s0, s1) = (oa.s0, oa.s1);
    let mut cuts: Vec<f64> = Vec::new();
    for el in &al.elements {
        let b = el.sta() + el.len();
        if b > s0 + 1e-9 && b < s1 - 1e-9 {
            cuts.push(b);
        }
    }
    let mut segs: Vec<(f64, f64, G)> = Vec::new();
    segs.push((f64::NEG_INFINITY, e[0].s, G { o0: e[0].o, o1: e[0].o, s0: e[0].s, s1: e[0].s, tr: "taper".into(), flat: true }));
    for i in 0..e.len().saturating_sub(1) {
        segs.push((e[i].s, e[i + 1].s, G { o0: e[i].o, o1: e[i + 1].o, s0: e[i].s, s1: e[i + 1].s, tr: e[i + 1].tr.clone(), flat: false }));
    }
    let l = &e[e.len() - 1];
    segs.push((l.s, f64::INFINITY, G { o0: l.o, o1: l.o, s0: l.s, s1: l.s, tr: "taper".into(), flat: true }));
    let mut pieces: Vec<Piece> = Vec::new();
    for (sa, sb, g) in segs {
        let a = sa.max(s0);
        let b = sb.min(s1);
        if !(b - a > 1e-9) {
            continue;
        }
        if g.tr == "straight" && !g.flat {
            pieces.push(Piece { a, b, chord: true, g, el: None, cum0: 0.0, speed: 0.0, const_speed: false, len: 0.0 });
            continue;
        }
        let mut br = vec![a];
        br.extend(cuts.iter().copied().filter(|c| *c > a + 1e-9 && *c < b - 1e-9));
        br.push(b);
        for i in 0..br.len() - 1 {
            let el = al.element_at((br[i] + br[i + 1]) / 2.0).cloned();
            pieces.push(Piece {
                a: br[i],
                b: br[i + 1],
                chord: false,
                g: g.clone(),
                el,
                cum0: 0.0,
                speed: 0.0,
                const_speed: false,
                len: 0.0,
            });
        }
    }
    let mut cum = 0.0;
    let mut min_f = f64::INFINITY;
    let mut min_at = 0.0;
    for p in &mut pieces {
        p.cum0 = cum;
        if p.chord {
            let speed = chord_speed(oa, &p.g);
            p.speed = speed;
            p.len = speed * (p.b - p.a);
            p.const_speed = true;
        } else {
            let mid = (p.a + p.b) / 2.0;
            let k0 = p.el.as_ref().map_or(0.0, |el| kappa(&al, el));
            let oa0 = off_of(&p.g, mid).1;
            let (off_mid, _) = off_of(&p.g, mid);
            let is_line_arc = matches!(p.el, Some(Element::Line { .. } | Element::Arc(_)));
            p.const_speed = is_line_arc && (p.g.flat || p.g.o0 == p.g.o1 || (k0 == 0.0 && p.g.tr != "curve"));
            if p.const_speed {
                p.speed = (1.0 + k0 * off_mid).hypot(oa0);
            }
            let speed_needed = |x: f64| -> f64 {
                let (o, d) = off_of(&p.g, x);
                let k = p.el.as_ref().map_or(0.0, |el| kappa(&al, el));
                (1.0 + k * o).hypot(d)
            };
            p.len = if p.const_speed { p.speed * (p.b - p.a) } else { gauss(&speed_needed, p.a, p.b, 8) };
            for k in 0..=16 {
                let x = p.a + ((p.b - p.a) * k as f64) / 16.0;
                let (o, _) = off_of(&p.g, x);
                let f = 1.0 + p.el.as_ref().map_or(0.0, |el| kappa(&al, el)) * o;
                if f < min_f {
                    min_f = f;
                    min_at = x;
                }
            }
        }
        cum += p.len;
    }
    if min_f <= 1e-9 {
        oa.errors.push(crate::i18n::t(
            "oa.err.inside",
            &[("sta", crate::i18n::F::from(crate::js::num_to_string((min_at * 1000.0).round() / 1000.0)))],
        ));
        return;
    }
    oa.pieces = pieces;
    oa.length = cum;
    oa.start = oa.rec_start.unwrap_or(s0);
    oa.end = oa.start + cum;
}
fn chord_speed(oa: &OffsetAlignment, g: &G) -> f64 {
    let a = oa.al.point_at(g.s0).unwrap_or(crate::alignment::At { x: 0.0, y: 0.0, dir: 0.0 });
    let b = oa.al.point_at(g.s1).unwrap_or(crate::alignment::At { x: 0.0, y: 0.0, dir: 0.0 });
    let q0 = P2 { x: a.x + g.o0 * a.dir.sin(), y: a.y - g.o0 * a.dir.cos() };
    let q1 = P2 { x: b.x + g.o1 * b.dir.sin(), y: b.y - g.o1 * b.dir.cos() };
    (q1.x - q0.x).hypot(q1.y - q0.y) / (g.s1 - g.s0)
}

/// `Project.prototype.offsetAlignment(rec)`: the offset alignment record built against its parent alignment and design
/// profile (the project install of WB.11).
pub fn project_offset_alignment(project: &mut crate::project::Project, rec: &Value) -> Value {
    let parent_id = rec.get("parent").and_then(Value::as_str).unwrap_or("");
    let als = arr(project.state.get("alignments")).to_vec();
    let Some(a) = als.iter().find(|a| a.get("id").and_then(Value::as_str) == Some(parent_id)) else { return Value::Null };
    let al = project.alignment(a);
    let prof = project.design_profile(a);
    let oa = build_offset_alignment(rec, Some(&al), Some(&prof));
    json!({ "ok": oa.ok(), "errors": oa.errors, "id": oa.id, "name": oa.name, "parent": oa.parent, "start": oa.start, "end": oa.end,
        "length": oa.length, "S0": oa.s0, "S1": oa.s1, "facts": oa.facts() })
}

/// `Project.prototype.offsetAlignments()`: `{rec, oa}` for every offset alignment of the project (the built object, or
/// null when its parent is gone), and the parent alignment's state object.
pub fn project_offset_alignments(project: &mut crate::project::Project) -> Vec<Value> {
    let recs = arr(project.state.get("offsetAlignments")).to_vec();
    let als = arr(project.state.get("alignments")).to_vec();
    let parents: Vec<(String, std::sync::Arc<Alignment>, std::sync::Arc<Profile>)> =
        als.iter().map(|a| (crate::js::string_of(a.get("id")), project.alignment(a), project.design_profile(a))).collect();
    recs.iter().map(|rec| {
        let parent_id = rec.get("parent").and_then(Value::as_str).unwrap_or("");
        let built = parents.iter().find(|(id, _, _)| id == parent_id).map(|(_, al, pr)| build_offset_alignment(rec, Some(al), Some(pr)));
        let parent = als.iter().find(|a| a.get("id").and_then(Value::as_str) == Some(parent_id)).cloned().unwrap_or(Value::Null);
        json!({ "rec": rec, "oa": built.as_ref().map_or(Value::Null, |oa| json!({ "ok": oa.ok(), "errors": oa.errors, "id": oa.id, "name": oa.name, "parent": oa.parent, "start": oa.start, "end": oa.end, "length": oa.length, "S0": oa.s0, "S1": oa.s1, "facts": oa.facts() })), "parent": parent })
    }).collect()
}

/// `Project.prototype.offsetDeps()`: the state's offset alignments as a string (the memo dependency).
pub fn project_offset_deps(project: &crate::project::Project) -> String {
    serde_json::to_string(project.state.get("offsetAlignments").unwrap_or(&Value::Null)).unwrap_or_default()
}
