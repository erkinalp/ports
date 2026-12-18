//! model-report.js (0.14 MW.283): what a model is made of, added up. Ported function for function from
//! `modelcraft-v0.14.0/app/model-report.js`: meters, square meters and cubic meters; a pure read with no undo.
//!
//! - [`figures_of`]: area, volume and closedness of a definition standing at a matrix.
//! - [`build_report`]: rows by tag, material or component, their references and the totals.
//! - [`report_csv`]: the table as CSV or tab-separated text.

use std::collections::{HashMap, HashSet};

use crate::def::{Def, face_area};
use crate::file::jn;
use crate::js;
use crate::model::Model;
use crate::ops::Sel;
use crate::solids::solid_info;
use crate::vec::{IDENT, M4, P3, cross, det3, dot, len, mmul};

pub const BY: [&str; 3] = ["tag", "material", "component"];
pub const MAX_VISITS: u64 = 2_000_000;
const MAX_DEPTH: u32 = 32;
const REL: f64 = 1e-9;

/// A paint as a key: a colour in lower case, a material as it is, a picture by its image; "" = no paint.
pub fn paint_key(c: Option<&str>) -> String {
    let Some(c) = c.filter(|s| !s.is_empty()) else { return String::new() };
    if c.starts_with("img:") {
        return match c.find('|') {
            Some(i) if i > 0 => c.get(..i).unwrap_or(c).to_string(),
            _ => c.to_string(),
        };
    }
    if c.starts_with("mat:") { c.to_string() } else { c.to_lowercase() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ref {
    pub t: String,
    pub path: Vec<f64>,
    pub id: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub key: String,
    pub name: String,
    pub area: f64,
    pub volume: f64,
    pub groups: f64,
    pub components: f64,
    pub meshes: f64,
    pub open: f64,
    pub solids: f64,
    pub refs: Vec<Ref>,
    pub copies: f64,
    pub area_one: f64,
    pub volume_one: f64,
    pub sample: Option<String>,
}

impl Row {
    pub fn to_json(&self, by: &str) -> serde_json::Value {
        let mut o = serde_json::Map::new();
        o.insert("key".into(), serde_json::Value::String(self.key.clone()));
        o.insert("name".into(), serde_json::Value::String(self.name.clone()));
        o.insert("area".into(), jn(self.area));
        o.insert("volume".into(), jn(self.volume));
        o.insert("groups".into(), jn(self.groups));
        o.insert("components".into(), jn(self.components));
        o.insert("meshes".into(), jn(self.meshes));
        o.insert("open".into(), jn(self.open));
        o.insert("solids".into(), jn(self.solids));
        if by == "component" {
            o.insert("copies".into(), jn(self.copies));
            o.insert("areaOne".into(), jn(self.area_one));
            o.insert("volumeOne".into(), jn(self.volume_one));
        }
        o.insert(
            "refs".into(),
            serde_json::Value::Array(
                self.refs
                    .iter()
                    .map(|r| {
                        let mut m = serde_json::Map::new();
                        m.insert("t".into(), serde_json::Value::String(r.t.clone()));
                        m.insert("path".into(), serde_json::Value::Array(r.path.iter().map(|&x| jn(x)).collect()));
                        m.insert("id".into(), jn(r.id));
                        serde_json::Value::Object(m)
                    })
                    .collect(),
            ),
        );
        serde_json::Value::Object(o)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Totals {
    pub area: f64,
    pub volume: f64,
    pub groups: f64,
    pub components: f64,
    pub meshes: f64,
    pub open: f64,
    pub solids: f64,
    pub loose: f64,
}

impl Totals {
    pub fn to_json(&self) -> serde_json::Value {
        let mut o = serde_json::Map::new();
        for (k, v) in [
            ("area", self.area),
            ("volume", self.volume),
            ("groups", self.groups),
            ("components", self.components),
            ("meshes", self.meshes),
            ("open", self.open),
            ("solids", self.solids),
            ("loose", self.loose),
        ] {
            o.insert(k.into(), jn(v));
        }
        serde_json::Value::Object(o)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub by: String,
    pub rows: Vec<Row>,
    pub totals: Totals,
    pub cut: bool,
}

impl Report {
    pub fn to_json(&self) -> serde_json::Value {
        let mut o = serde_json::Map::new();
        o.insert("by".into(), serde_json::Value::String(self.by.clone()));
        o.insert("rows".into(), serde_json::Value::Array(self.rows.iter().map(|r| r.to_json(&self.by)).collect()));
        o.insert("totals".into(), self.totals.to_json());
        o.insert("cut".into(), serde_json::Value::Bool(self.cut));
        serde_json::Value::Object(o)
    }
}

/// `metric(m)`: what a placement matrix does to areas and volumes.
struct Metric {
    similar: bool,
    s: f64,
    det: f64,
}

fn metric(m: &M4) -> Metric {
    let col = |c: usize| -> P3 {
        let k = c.saturating_mul(4);
        [m.get(k).copied().unwrap_or(0.0), m.get(k + 1).copied().unwrap_or(0.0), m.get(k + 2).copied().unwrap_or(0.0)]
    };
    let c = [col(0), col(1), col(2)];
    let l = [len(c[0]), len(c[1]), len(c[2])];
    let big = l.iter().fold(l[0], |a, &b| if b > a { b } else { a });
    let near = |a: f64, b: f64| (a - b).abs() <= REL * big;
    let similar = big > 0.0
        && near(l[0], l[1])
        && near(l[0], l[2])
        && dot(c[0], c[1]).abs() <= REL * big * big
        && dot(c[0], c[2]).abs() <= REL * big * big
        && dot(c[1], c[2]).abs() <= REL * big * big;
    Metric { similar, s: l[0], det: det3(m).abs() }
}

fn apply3(m: &M4, p: P3) -> P3 {
    let g = |i: usize| m.get(i).copied().unwrap_or(0.0);
    [g(0) * p[0] + g(4) * p[1] + g(8) * p[2], g(1) * p[0] + g(5) * p[1] + g(9) * p[2], g(2) * p[0] + g(6) * p[1] + g(10) * p[2]]
}

/// The area of one face once the linear part of m is applied (holes taken away).
fn sheared(def: &Def, f: &crate::def::Face, m: &M4) -> f64 {
    let one = |lp: &Vec<f64>| -> f64 {
        let pts: Vec<P3> = lp.iter().map(|&v| apply3(m, def.v(v))).collect();
        let mut s = [0.0f64; 3];
        for (i, p) in pts.iter().enumerate() {
            let q = pts.get((i + 1) % pts.len()).copied().unwrap_or(*p);
            let x = cross(*p, q);
            s[0] += x[0];
            s[1] += x[1];
            s[2] += x[2];
        }
        len(s) / 2.0
    };
    let mut a = f.loops.first().map_or(0.0, one);
    for l in f.loops.iter().skip(1) {
        a -= one(l);
    }
    a
}

/// What a placement is made of, measured in the world: `def` with everything inside it standing at matrix m.
#[derive(Clone, Debug, PartialEq)]
pub struct Figures {
    pub area: f64,
    pub volume: Option<f64>,
    pub closed: bool,
    pub parts: f64,
}

pub fn figures_of(model: &Model, def: &str, m: &M4, depth: u32) -> Figures {
    let Some(d) = model.defs.get(def) else {
        return Figures { area: 0.0, volume: None, closed: false, parts: 0.0 };
    };
    let g = metric(m);
    let mut area = 0.0;
    let mut volume = 0.0;
    let mut closed = true;
    let mut parts = 0.0;
    if !d.faces.is_empty() {
        let info = solid_info(d);
        parts += 1.0;
        if g.similar {
            let mut a = 0.0;
            for f in d.faces.values() {
                a += face_area(d, f);
            }
            area += a * g.s * g.s;
        } else {
            for f in d.faces.values() {
                area += sheared(d, f, m);
            }
        }
        if info.closed {
            volume += info.volume.unwrap_or(0.0).abs() * g.det;
        } else {
            closed = false;
        }
    }
    if depth < MAX_DEPTH {
        for i in d.insts.values() {
            if model.defs.get(&i.def).is_none() {
                continue;
            }
            let r = figures_of(model, &i.def, &mmul(m, &i.m), depth + 1);
            area += r.area;
            parts += r.parts;
            match r.volume {
                None => closed = false,
                Some(v) => volume += v,
            }
        }
    }
    Figures { area, volume: if closed && parts > 0.0 { Some(volume) } else { None }, closed: closed && parts > 0.0, parts }
}

#[derive(Clone, Debug, Default)]
struct Own {
    faces: Vec<f64>,
    by_paint: Vec<(String, f64)>,
    has_faces: bool,
    closed: bool,
    vol: f64,
}

#[derive(Clone, Debug)]
struct Measure {
    by_paint: Vec<(String, f64)>,
    area: f64,
    volume: Option<f64>,
    has_faces: bool,
    closed: bool,
}

#[derive(Clone, Debug)]
struct Frame {
    row: usize,
    all_area: f64,
    all_volume: f64,
    open: f64,
}

fn add_pair(v: &mut Vec<(String, f64)>, key: &str, a: f64) {
    if let Some(p) = v.iter_mut().find(|(k, _)| k == key) {
        p.1 += a;
    } else {
        v.push((key.to_string(), a));
    }
}

struct Builder<'a> {
    model: &'a Model,
    by: usize,
    count: bool,
    off: HashSet<String>,
    rows: Vec<Row>,
    ridx: HashMap<String, usize>,
    totals: Totals,
    visits: u64,
    cut: bool,
    own_cache: HashMap<String, Own>,
    samples: HashMap<String, String>,
    frames: Vec<Frame>,
}

impl<'a> Builder<'a> {
    fn row(&mut self, key: &str, name: &str) -> usize {
        if let Some(&i) = self.ridx.get(key) {
            return i;
        }
        let i = self.rows.len();
        self.rows.push(Row { key: key.to_string(), name: name.to_string(), ..Row::default() });
        self.ridx.insert(key.to_string(), i);
        i
    }

    fn add_ref(row: &mut Row, r: &Ref) {
        if !row.refs.iter().any(|x| x.id == r.id && x.path == r.path) {
            row.refs.push(r.clone());
        }
    }

    fn own(&mut self, d: &Def) -> Own {
        if let Some(o) = self.own_cache.get(&d.id) {
            return o.clone();
        }
        let mut faces = Vec::new();
        let mut by_paint: Vec<(String, f64)> = Vec::new();
        for (fid, f) in d.faces.iter() {
            if !self.count && f.hidden {
                continue;
            }
            faces.push(fid);
            let k = paint_key(f.color.as_deref());
            if !k.is_empty()
                && !self.samples.contains_key(&k)
                && let Some(c) = f.color.as_deref()
            {
                self.samples.insert(k.clone(), c.to_string());
            }
            add_pair(&mut by_paint, &k, face_area(d, f));
        }
        let info = if faces.is_empty() { None } else { Some(solid_info(d)) };
        let closed = info.as_ref().is_some_and(|x| x.closed);
        let vol = if closed { info.as_ref().and_then(|x| x.volume).unwrap_or(0.0).abs() } else { 0.0 };
        let o = Own { has_faces: !faces.is_empty(), faces, by_paint, closed, vol };
        self.own_cache.insert(d.id.clone(), o.clone());
        o
    }

    fn measure(&mut self, d: &Def, m: &M4) -> Measure {
        let o = self.own(d);
        let g = metric(m);
        let mut by = Vec::new();
        let mut area = 0.0;
        if g.similar {
            let k2 = g.s * g.s;
            for (k, a) in &o.by_paint {
                by.push((k.clone(), a * k2));
                area += a * k2;
            }
        } else {
            for &fid in &o.faces {
                if let Some(f) = d.faces.get(fid) {
                    let k = paint_key(f.color.as_deref());
                    let a = sheared(d, f, m);
                    add_pair(&mut by, &k, a);
                    area += a;
                }
            }
        }
        Measure { by_paint: by, area, volume: if o.closed { Some(o.vol * g.det) } else { None }, has_faces: o.has_faces, closed: o.closed }
    }

    fn one_copy(&mut self, d: &Def, m: &M4, depth: u32) -> (f64, f64) {
        let me = self.measure(d, m);
        let mut area = me.area;
        let mut volume = me.volume.unwrap_or(0.0);
        if depth < MAX_DEPTH {
            for i in d.insts.values() {
                if !self.count && (i.hidden || i.tag.as_deref().is_some_and(|t| self.off.contains(t))) {
                    continue;
                }
                let Some(c) = self.model.defs.get(&i.def) else { continue };
                let r = self.one_copy(c, &mmul(m, &i.m), depth + 1);
                area += r.0;
                volume += r.1;
            }
        }
        (area, volume)
    }

    fn tag_row(&mut self, tag: Option<&str>) -> usize {
        let t = tag.unwrap_or("");
        self.row(t, t)
    }

    fn take_faces(&mut self, d: &Def, m: &M4, tag: Option<&str>, paint: Option<&str>, r: Option<&Ref>, _loose: bool) -> Measure {
        let me = self.measure(d, m);
        if !me.has_faces {
            return me;
        }
        self.totals.area += me.area;
        if let Some(v) = me.volume {
            self.totals.volume += v;
            self.totals.solids += 1.0;
        }
        for fr in self.frames.iter_mut() {
            fr.all_area += me.area;
            if let Some(v) = me.volume {
                fr.all_volume += v;
            }
        }
        if self.by == 0 {
            let ri = self.tag_row(tag);
            if let Some(row) = self.rows.get_mut(ri) {
                row.area += me.area;
                if let Some(v) = me.volume {
                    row.volume += v;
                    row.solids += 1.0;
                }
            }
        } else if self.by == 1 {
            let mut best: Option<usize> = None;
            let mut most = -1.0f64;
            for (k, a) in &me.by_paint {
                let (key, sample) =
                    if k.is_empty() { (paint_key(paint), paint.map(str::to_string)) } else { (k.clone(), self.samples.get(k).cloned()) };
                if let Some(ri) = self.ridx.get(&key).copied() {
                    // existing row
                    if let Some(row) = self.rows.get_mut(ri) {
                        if row.sample.is_none() {
                            row.sample = sample.clone();
                        }
                        row.area += *a;
                        if let Some(rr) = r {
                            Self::add_ref(row, rr);
                        }
                    }
                    if *a > most + REL * 1.0f64.max(most) {
                        best = Some(ri);
                        most = *a;
                    }
                } else {
                    let ri = self.row(&key, &key);
                    if let Some(row) = self.rows.get_mut(ri) {
                        row.sample = sample.clone();
                        row.area += *a;
                        if let Some(rr) = r {
                            Self::add_ref(row, rr);
                        }
                    }
                    if *a > most + REL * 1.0f64.max(most) {
                        best = Some(ri);
                        most = *a;
                    }
                }
            }
            if let (Some(ri), Some(v)) = (best, me.volume)
                && let Some(row) = self.rows.get_mut(ri)
            {
                row.volume += v;
                row.solids += 1.0;
            }
        }
        me
    }

    fn place(&mut self, iid: f64, inst: &crate::def::Inst, mp: &M4, at: &[f64], tag_up: Option<&str>, paint_up: Option<&str>, depth: u32) {
        if self.cut {
            return;
        }
        self.visits += 1;
        if self.visits > MAX_VISITS {
            self.cut = true;
            return;
        }
        if !self.count && (inst.hidden || inst.tag.as_deref().is_some_and(|t| self.off.contains(t))) {
            return;
        }
        let model: &'a Model = self.model;
        let Some(d) = model.defs.get(&inst.def) else { return };
        if depth > MAX_DEPTH {
            return;
        }
        let m = mmul(mp, &inst.m);
        let tag = inst.tag.as_deref().filter(|t| !t.is_empty()).or(tag_up);
        let paint = inst.color.as_deref().filter(|t| !t.is_empty()).or(paint_up);
        let ref_ = Ref { t: "i".into(), path: at.to_vec(), id: iid };
        let kind = if d.kind == "component" {
            1
        } else if d.kind == "mesh" {
            2
        } else {
            0
        };
        match kind {
            1 => self.totals.components += 1.0,
            2 => self.totals.meshes += 1.0,
            _ => self.totals.groups += 1.0,
        }
        let mut frame_idx = None;
        if self.by == 2 && d.kind == "component" {
            let key = d.id.clone();
            let ri = self.row(&key, &d.name);
            if let Some(row) = self.rows.get_mut(ri) {
                row.copies += 1.0;
                row.refs.push(ref_.clone());
            }
            let one = self.one_copy(d, &IDENT, 0);
            if let Some(row) = self.rows.get_mut(ri) {
                if row.copies == 1.0 {
                    row.area_one = one.0;
                    row.volume_one = one.1;
                }
            }
            self.frames.push(Frame { row: ri, all_area: 0.0, all_volume: 0.0, open: 0.0 });
            frame_idx = Some(self.frames.len().saturating_sub(1));
        }
        if self.by == 0 {
            let ri = self.tag_row(tag);
            if let Some(row) = self.rows.get_mut(ri) {
                match kind {
                    1 => row.components += 1.0,
                    2 => row.meshes += 1.0,
                    _ => row.groups += 1.0,
                }
                if (inst.tag.is_some() && inst.tag.as_deref() != tag_up) || (inst.tag.is_none() && tag_up.is_none() && at.is_empty()) {
                    Self::add_ref(row, &ref_);
                }
            }
        }
        let me = self.take_faces(d, &m, tag, paint, Some(&ref_), false);
        if me.has_faces && !me.closed {
            self.totals.open += 1.0;
            if self.by == 0 {
                let ri = self.tag_row(tag);
                if let Some(row) = self.rows.get_mut(ri) {
                    row.open += 1.0;
                }
            }
            for fr in self.frames.iter_mut() {
                fr.open += 1.0;
            }
            if self.by == 1 {
                let mut best: Option<String> = None;
                let mut most = -1.0f64;
                for (k, a) in &me.by_paint {
                    if *a > most {
                        most = *a;
                        best = Some(if k.is_empty() { paint_key(paint) } else { k.clone() });
                    }
                }
                if let Some(k) = best {
                    let ri = self.row(&k, &k);
                    if let Some(row) = self.rows.get_mut(ri) {
                        row.open += 1.0;
                    }
                }
            }
        }
        let kids: Vec<(f64, crate::def::Inst)> = d.insts.iter().map(|(k, i)| (k, i.clone())).collect();
        let mut next_at = at.to_vec();
        next_at.push(iid);
        for (cid, c) in kids {
            self.place(cid, &c, &m, &next_at, tag, paint, depth + 1);
        }
        if let Some(fi) = frame_idx {
            let fr = self.frames.pop();
            if let Some(fr) = fr
                && let Some(row) = self.rows.get_mut(fr.row)
            {
                row.area += fr.all_area;
                row.volume += fr.all_volume;
                row.open += fr.open;
            }
            let _ = fi;
        }
    }

    fn measure_loose(&mut self, d: &Def, m: &M4, only: Option<&HashSet<u64>>) -> Option<(Vec<(String, f64)>, f64, Vec<f64>)> {
        let g = metric(m);
        let mut by: Vec<(String, f64)> = Vec::new();
        let mut refs = Vec::new();
        let mut area = 0.0;
        for (fid, f) in d.faces.iter() {
            if let Some(o) = only
                && !o.contains(&crate::omap::kb(fid))
            {
                continue;
            }
            if !self.count && f.hidden {
                continue;
            }
            let k = paint_key(f.color.as_deref());
            if !k.is_empty()
                && !self.samples.contains_key(&k)
                && let Some(c) = f.color.as_deref()
            {
                self.samples.insert(k.clone(), c.to_string());
            }
            let a = if g.similar { face_area(d, f) * g.s * g.s } else { sheared(d, f, m) };
            add_pair(&mut by, &k, a);
            area += a;
            refs.push(fid);
        }
        if refs.is_empty() { None } else { Some((by, area, refs)) }
    }
}

/// How a model report is asked for (`buildReport`'s options).
pub struct Opts<'b> {
    pub by: &'b str,
    pub hidden_count: bool,
    pub sel: Option<&'b [Sel]>,
    pub path: &'b [f64],
}

impl<'b> Opts<'b> {
    pub fn whole(by: &'b str) -> Self {
        Opts { by, hidden_count: false, sel: None, path: &[] }
    }
}

/// `buildReport(model, {by, hidden, sel, path, label})`. `label(paint, sample)` names a paint (the panel's colour words).
pub fn build_report(model: &Model, o: &Opts<'_>, label: &mut dyn FnMut(Option<&str>, Option<&str>) -> String) -> Report {
    let mut b = Builder {
        model,
        by: BY.iter().position(|x| *x == o.by).unwrap_or(0),
        count: o.hidden_count,
        off: model.hidden_tags(),
        rows: Vec::new(),
        ridx: HashMap::new(),
        totals: Totals::default(),
        visits: 0,
        cut: false,
        own_cache: HashMap::new(),
        samples: HashMap::new(),
        frames: Vec::new(),
    };
    let by_kind = b.by;
    // start definition and matrix
    let ctx = if o.path.is_empty() { None } else { model.context(o.path) };
    let start_def = ctx.as_ref().map_or("root", |c| c.def.as_str()).to_string();
    let start_m = ctx.as_ref().map_or(IDENT, |c| c.m);
    let start_d = model.defs.get(&start_def);
    let mut base_tag: Option<String> = None;
    let mut base_paint: Option<String> = None;
    if !o.path.is_empty() {
        let mut d = model.root();
        for &iid in o.path {
            let Some(dd) = d else { break };
            let Some(i) = dd.insts.get(iid) else { break };
            if i.tag.as_deref().is_some_and(|t| !t.is_empty()) {
                base_tag = i.tag.clone();
            }
            if i.color.as_deref().is_some_and(|c| !c.is_empty()) {
                base_paint = i.color.clone();
            }
            d = model.defs.get(&i.def);
        }
    }
    if let Some(d) = start_d {
        match o.sel {
            None => {
                if let Some(l) = b.measure_loose(d, &start_m, None) {
                    loose_take(&mut b, d, &l, base_tag.as_deref(), base_paint.as_deref(), o.path, by_kind);
                }
                let kids: Vec<(f64, crate::def::Inst)> = d.insts.iter().map(|(k, i)| (k, i.clone())).collect();
                for (iid, i) in kids {
                    b.place(iid, &i, &start_m, o.path, base_tag.as_deref(), base_paint.as_deref(), 0);
                }
            }
            Some(sel) => {
                let faces: HashSet<u64> = sel.iter().filter(|s| s.t == "f").map(|s| crate::omap::kb(s.id)).collect();
                if !faces.is_empty()
                    && let Some(l) = b.measure_loose(d, &start_m, Some(&faces))
                {
                    loose_take(&mut b, d, &l, base_tag.as_deref(), base_paint.as_deref(), o.path, by_kind);
                }
                for s in sel.iter().filter(|s| s.t == "i") {
                    if let Some(i) = d.insts.get(s.id).cloned() {
                        b.place(s.id, &i, &start_m, o.path, base_tag.as_deref(), base_paint.as_deref(), 0);
                    }
                }
            }
        }
    }
    let count = b.count;
    if by_kind == 0 && o.sel.is_none() {
        for g in &model.tags {
            let _ = b.tag_row(Some(&g.name));
        }
    }

    // names and order
    let mut rows = std::mem::take(&mut b.rows);
    if by_kind == 0 {
        for r in rows.iter_mut() {
            r.name = r.key.clone();
        }
        let order: HashMap<String, usize> = model.tags.iter().enumerate().map(|(k, g)| (g.name.clone(), k)).collect();
        rows.sort_by(|a, b| {
            if a.key.is_empty() {
                return std::cmp::Ordering::Greater;
            }
            if b.key.is_empty() {
                return std::cmp::Ordering::Less;
            }
            order.get(&a.key).copied().unwrap_or(1_000_000_000).cmp(&order.get(&b.key).copied().unwrap_or(1_000_000_000))
        });
        let t = &b.totals;
        if t.groups == 0.0 && t.components == 0.0 && t.meshes == 0.0 && t.area == 0.0 {
            rows.retain(|r| !r.key.is_empty() || !r.refs.is_empty());
        }
    } else if by_kind == 1 {
        for r in rows.iter_mut() {
            r.name = if r.key.is_empty() {
                label(None, None)
            } else {
                let s = r.sample.clone().unwrap_or_else(|| r.key.clone());
                label(Some(&s), Some(&s))
            };
        }
        rows.sort_by(|a, b| b.area.partial_cmp(&a.area).unwrap_or(std::cmp::Ordering::Equal).then_with(|| loc_cmp(&a.name, &b.name)));
    } else {
        rows.sort_by(|a, b| loc_cmp(&a.name, &b.name).then_with(|| loc_cmp(&a.key, &b.key)));
    }
    let _ = count;
    Report { by: BY.get(by_kind).copied().unwrap_or("tag").to_string(), rows, totals: b.totals, cut: b.cut }
}

fn loose_take(
    b: &mut Builder<'_>,
    d: &Def,
    l: &(Vec<(String, f64)>, f64, Vec<f64>),
    base_tag: Option<&str>,
    base_paint: Option<&str>,
    path: &[f64],
    by_kind: usize,
) {
    let (by_p, area, refs) = l;
    b.totals.area += *area;
    b.totals.loose += refs.len() as f64;
    for fr in b.frames.iter_mut() {
        fr.all_area += *area;
    }
    if by_kind == 0 {
        let ri = b.tag_row(base_tag);
        if let Some(row) = b.rows.get_mut(ri) {
            row.area += *area;
            for &f in refs {
                row.refs.push(Ref { t: "f".into(), path: path.to_vec(), id: f });
            }
        }
    } else if by_kind == 1 {
        for (k, a) in by_p {
            let key = if k.is_empty() { paint_key(base_paint) } else { k.clone() };
            let sample = if k.is_empty() { base_paint.map(str::to_string) } else { b.samples.get(k).cloned() };
            if let Some(ri) = b.ridx.get(&key).copied() {
                if let Some(row) = b.rows.get_mut(ri) {
                    if row.sample.is_none() {
                        row.sample = sample;
                    }
                    row.area += *a;
                    for &f in refs {
                        if let Some(fc) = d.faces.get(f)
                            && paint_key(fc.color.as_deref()) == *k
                        {
                            row.refs.push(Ref { t: "f".into(), path: path.to_vec(), id: f });
                        }
                    }
                }
            } else {
                let ri = b.row(&key, &key);
                if let Some(row) = b.rows.get_mut(ri) {
                    row.sample = sample;
                    row.area += *a;
                    for &f in refs {
                        if let Some(fc) = d.faces.get(f)
                            && paint_key(fc.color.as_deref()) == *k
                        {
                            row.refs.push(Ref { t: "f".into(), path: path.to_vec(), id: f });
                        }
                    }
                }
            }
        }
    }
}

/// A simple case-folded comparison standing in for JS's `localeCompare` in the report's ordering.
fn loc_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (al, bl) = (a.to_lowercase(), b.to_lowercase());
    al.cmp(&bl).then_with(|| a.cmp(b))
}

enum Cell {
    S(String),
    N(f64),
}

fn cell_text(c: &Cell, sep: char) -> String {
    match c {
        Cell::N(v) => js::num_str(*v),
        Cell::S(s) => {
            let mut t = s.clone();
            let first = t.chars().next();
            if first.is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) {
                t.insert(0, '\'');
            }
            if sep == '\t' {
                t.chars().map(|c| if matches!(c, '\t' | '\r' | '\n') { ' ' } else { c }).collect()
            } else {
                let needs_quote = t.contains(',')
                    || t.contains('"')
                    || t.contains('\r')
                    || t.contains('\n')
                    || t.starts_with(char::is_whitespace)
                    || t.ends_with(char::is_whitespace);
                if needs_quote { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
            }
        }
    }
}

/// The table as text: head row, one row per line, the totals (`reportCsv`).
pub fn report_csv(
    rep: &Report,
    tr: &dyn Fn(&str) -> String,
    area: &dyn Fn(f64) -> String,
    volume: &dyn Fn(f64) -> String,
    sep: char,
) -> String {
    let mut out: Vec<String> = Vec::new();
    let line = |out: &mut Vec<String>, cells: Vec<Cell>| {
        out.push(cells.iter().map(|c| cell_text(c, sep)).collect::<Vec<_>>().join(&sep.to_string()));
    };
    let t = &rep.totals;
    let vol = |v: Option<f64>| -> Cell {
        match v {
            None => Cell::S(String::new()),
            Some(x) => Cell::S(volume(x)),
        }
    };
    if rep.by == "tag" {
        line(
            &mut out,
            vec![
                Cell::S(tr("mrep.col.tag")),
                Cell::S(tr("mrep.col.area")),
                Cell::S(tr("mrep.col.volume")),
                Cell::S(tr("mrep.col.groups")),
                Cell::S(tr("mrep.col.components")),
                Cell::S(tr("mrep.col.open")),
            ],
        );
        for r in &rep.rows {
            line(
                &mut out,
                vec![
                    Cell::S(if r.key.is_empty() { tr("mrep.untagged") } else { r.name.clone() }),
                    Cell::S(area(r.area)),
                    vol(if r.solids != 0.0 { Some(r.volume) } else { None }),
                    Cell::N(r.groups),
                    Cell::N(r.components),
                    Cell::N(r.open),
                ],
            );
        }
    } else if rep.by == "material" {
        line(
            &mut out,
            vec![
                Cell::S(tr("mrep.col.material")),
                Cell::S(tr("mrep.col.area")),
                Cell::S(tr("mrep.col.volume")),
                Cell::S(tr("mrep.col.solids")),
                Cell::S(tr("mrep.col.open")),
            ],
        );
        for r in &rep.rows {
            line(
                &mut out,
                vec![
                    Cell::S(r.name.clone()),
                    Cell::S(area(r.area)),
                    vol(if r.solids != 0.0 { Some(r.volume) } else { None }),
                    Cell::N(r.solids),
                    Cell::N(r.open),
                ],
            );
        }
    } else {
        line(
            &mut out,
            vec![
                Cell::S(tr("mrep.col.component")),
                Cell::S(tr("mrep.col.copies")),
                Cell::S(tr("mrep.col.area_one")),
                Cell::S(tr("mrep.col.volume_one")),
                Cell::S(tr("mrep.col.area_all")),
                Cell::S(tr("mrep.col.volume_all")),
                Cell::S(tr("mrep.col.open")),
            ],
        );
        for r in &rep.rows {
            line(
                &mut out,
                vec![
                    Cell::S(r.name.clone()),
                    Cell::N(r.copies),
                    Cell::S(area(r.area_one)),
                    vol(if r.volume_one != 0.0 { Some(r.volume_one) } else { None }),
                    Cell::S(area(r.area)),
                    vol(if r.volume != 0.0 { Some(r.volume) } else { None }),
                    Cell::N(r.open),
                ],
            );
        }
    }
    if rep.by == "component" {
        line(
            &mut out,
            vec![
                Cell::S(tr("mrep.total")),
                Cell::N(t.components),
                Cell::S(String::new()),
                Cell::S(String::new()),
                Cell::S(area(t.area)),
                vol(if t.solids != 0.0 { Some(t.volume) } else { None }),
                Cell::N(t.open),
            ],
        );
    } else if rep.by == "tag" {
        line(
            &mut out,
            vec![
                Cell::S(tr("mrep.total")),
                Cell::S(area(t.area)),
                vol(if t.solids != 0.0 { Some(t.volume) } else { None }),
                Cell::N(t.groups),
                Cell::N(t.components),
                Cell::N(t.open),
            ],
        );
    } else {
        line(
            &mut out,
            vec![
                Cell::S(tr("mrep.total")),
                Cell::S(area(t.area)),
                vol(if t.solids != 0.0 { Some(t.volume) } else { None }),
                Cell::N(t.solids),
                Cell::N(t.open),
            ],
        );
    }
    let nl = if sep == ',' { "\r\n" } else { "\n" };
    out.join(nl) + nl
}
