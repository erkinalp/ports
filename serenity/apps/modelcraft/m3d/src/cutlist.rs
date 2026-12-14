//! cut-list.js + lumber-sizes.js (0.14 MW.247): the groups and components of a model as boards and sheets — reading
//! the parts (box in each part's own axes, material by painted area), grouping equal parts, the cut report (boards or
//! sheets, lumber names and board feet, sticks to buy, sheets by area, waste, prices, totals per material) and the
//! CSV text. Ported from `modelcraft-v0.14.0/app/cut-list.js`.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::def::{Def, face_area};
use crate::js;
use crate::model::Model;
use crate::vec::{IDENT, M4, P3, apply, ident, mmul};

pub const IN: f64 = 0.0254;
pub const FT: f64 = 0.3048;
pub const SAME: f64 = 0.0005;
pub const SHEET_WIDE: f64 = 0.3;
pub const FLAT: f64 = 0.0001;
pub const MAX_PARTS: usize = 100_000;
const MAX_DEPTH: u32 = 32;
const EPS: f64 = 1e-9;

/// A named lumber size: name, nominal inches (nt, nw), dressed metres (t, w).
#[derive(Clone, Debug, PartialEq)]
pub struct Lumber {
    pub name: String,
    pub nt: f64,
    pub nw: f64,
    pub t: f64,
    pub w: f64,
}

pub fn lumber_table() -> Vec<Lumber> {
    let thick = |n: f64| -> f64 {
        match n as i64 {
            1 => 0.75,
            2 => 1.5,
            4 => 3.5,
            6 => 5.5,
            _ => 0.0,
        }
    };
    let wide = |n: f64| -> f64 {
        match n as i64 {
            2 => 1.5,
            3 => 2.5,
            4 => 3.5,
            6 => 5.5,
            8 => 7.25,
            10 => 9.25,
            12 => 11.25,
            _ => 0.0,
        }
    };
    let names = [
        (1.0, 2.0),
        (1.0, 3.0),
        (1.0, 4.0),
        (1.0, 6.0),
        (1.0, 8.0),
        (1.0, 10.0),
        (1.0, 12.0),
        (2.0, 2.0),
        (2.0, 3.0),
        (2.0, 4.0),
        (2.0, 6.0),
        (2.0, 8.0),
        (2.0, 10.0),
        (2.0, 12.0),
        (4.0, 4.0),
        (4.0, 6.0),
        (6.0, 6.0),
    ];
    names
        .iter()
        .map(|&(nt, nw)| Lumber { name: format!("{}x{}", nt as i64, nw as i64), nt, nw, t: thick(nt) * IN, w: wide(nw) * IN })
        .collect()
}

/// How far a measured side may be from the dressed one: 1/32 inch, in metres.
pub const LUMBER_TOL: f64 = IN / 32.0;

/// The named size whose dressed thickness and width are those, or None.
pub fn lumber_for(t: f64, w: f64, tol: f64) -> Option<Lumber> {
    lumber_table().into_iter().find(|l| (l.t - t).abs() <= tol + 1e-9 && (l.w - w).abs() <= tol + 1e-9)
}

pub fn is_imperial(units: &str) -> bool {
    matches!(units, "in" | "ft" | "ft-in" | "yd" | "mi" | "mil")
}
pub fn names_by_default(units: &str) -> bool {
    matches!(units, "in" | "ft" | "ft-in")
}

/// The upper triangle R of the linear part of m = Q·R (Gram-Schmidt): R·p are p's coordinates along the part's axes.
fn own_frame(m: &M4) -> M4 {
    let g = |i: usize| m.get(i).copied().unwrap_or(0.0);
    let c = [[g(0), g(1), g(2)], [g(4), g(5), g(6)], [g(8), g(9), g(10)]];
    let d3 = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: P3| -> Option<P3> {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        if l > 1e-12 { Some([a[0] / l, a[1] / l, a[2] / l]) } else { None }
    };
    let Some(x) = unit(c[0]) else {
        let mut r = [0.0; 16];
        for i in 0..12 {
            if let Some(slot) = r.get_mut(i) {
                *slot = g(i);
            }
        }
        if let Some(slot) = r.get_mut(15) {
            *slot = 1.0;
        }
        return r;
    };
    let y_raw = [c[1][0] - d3(c[1], x) * x[0], c[1][1] - d3(c[1], x) * x[1], c[1][2] - d3(c[1], x) * x[2]];
    let Some(y) = unit(y_raw) else {
        let mut r = [0.0; 16];
        for i in 0..12 {
            if let Some(slot) = r.get_mut(i) {
                *slot = g(i);
            }
        }
        if let Some(slot) = r.get_mut(15) {
            *slot = 1.0;
        }
        return r;
    };
    let q = [x, y, [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]]];
    let mut r = ident();
    for row in 0..3 {
        for col in 0..3 {
            let v = if col < row {
                0.0
            } else {
                let qr = q.get(row).copied().unwrap_or([0.0; 3]);
                d3(qr, c.get(col).copied().unwrap_or([0.0; 3]))
            };
            if let Some(slot) = r.get_mut(col.saturating_mul(4).saturating_add(row)) {
                *slot = v;
            }
        }
    }
    r
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartRef {
    pub path: Vec<f64>,
    pub id: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// [thickness, width, length]
    pub size: [f64; 3],
    pub name: String,
    pub material: Option<String>,
    pub def: String,
    pub ref_: PartRef,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartsOut {
    pub parts: Vec<Part>,
    pub flat: usize,
    pub empty: usize,
    pub loose: usize,
    pub cut: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadOpts {
    pub ids: Option<Vec<f64>>,
    pub path: Vec<f64>,
    pub inside: i64,
    pub auto_names: Vec<String>,
}

struct Reader<'a> {
    model: &'a Model,
    off: HashSet<String>,
}

impl<'a> Reader<'a> {
    fn shown(&self, inst: &crate::def::Inst) -> bool {
        !inst.hidden && !inst.tag.as_deref().is_some_and(|t| !t.is_empty() && self.off.contains(t))
    }
    fn kids(&self, d: &Def) -> Vec<(f64, crate::def::Inst)> {
        d.insts.iter().filter(|(_, i)| self.shown(i) && self.model.defs.has(&i.def)).map(|(k, i)| (k, i.clone())).collect()
    }
    fn points(&self, d: &Def) -> Vec<P3> {
        let mut seen: HashSet<u64> = HashSet::new();
        let mut out: Vec<P3> = Vec::new();
        for f in d.faces.values() {
            if f.hidden {
                continue;
            }
            for l in &f.loops {
                for &v in l {
                    if seen.insert(crate::omap::kb(v)) {
                        out.push(d.v(v));
                    }
                }
            }
        }
        out
    }
    fn grow(&self, b: &mut [f64; 6], d: &Def, a: &M4, own: bool, depth: u32) {
        for p in self.points(d) {
            let q = apply(a, p);
            for k in 0..3 {
                if let Some(slot) = b.get_mut(k)
                    && q[k] < *slot
                {
                    *slot = q[k];
                }
                if let Some(slot) = b.get_mut(k.saturating_add(3))
                    && q[k] > *slot
                {
                    *slot = q[k];
                }
            }
        }
        if !own && depth < MAX_DEPTH {
            for (_, i) in self.kids(d) {
                if let Some(c) = self.model.defs.get(&i.def) {
                    self.grow(b, c, &mmul(a, &i.m), false, depth.saturating_add(1));
                }
            }
        }
    }
    fn size(&self, d: &Def, m: &M4, own: bool) -> Option<[f64; 3]> {
        let r = own_frame(m);
        let mut linear = r;
        for i in 12..15 {
            if let Some(slot) = linear.get_mut(i) {
                *slot = 0.0;
            }
        }
        let mut box_ = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        self.grow(&mut box_, d, &linear, own, 0);
        if box_[0] <= box_[3] {
            let mut s = [box_[3] - box_[0], box_[4] - box_[1], box_[5] - box_[2]];
            s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
            Some(s)
        } else {
            None
        }
    }
    fn paint(&self, d: &Def, inherited: Option<&str>, own: bool, out: &mut Vec<(Option<String>, f64)>, depth: u32) {
        for f in d.faces.values() {
            if f.hidden {
                continue;
            }
            let key = f.color.clone().filter(|c| !c.is_empty()).or_else(|| inherited.map(str::to_string));
            let a = face_area(d, f);
            if let Some(e) = out.iter_mut().find(|(k, _)| *k == key) {
                e.1 += a;
            } else {
                out.push((key, a));
            }
        }
        if !own && depth < MAX_DEPTH {
            for (_, i) in self.kids(d) {
                let c = i.color.clone().filter(|c| !c.is_empty()).or_else(|| inherited.map(str::to_string));
                if let Some(cd) = self.model.defs.get(&i.def) {
                    self.paint(cd, c.as_deref(), false, out, depth.saturating_add(1));
                }
            }
        }
    }
    fn material(&self, d: &Def, inherited: Option<&str>, own: bool) -> Option<String> {
        let mut p = Vec::new();
        self.paint(d, inherited, own, &mut p, 0);
        let mut best: Option<String> = None;
        let mut most = -1.0;
        for (c, v) in p {
            if v > most + EPS {
                best = c;
                most = v;
            }
        }
        best
    }
}

fn is_auto_name(name: &str, auto: &[String]) -> bool {
    for base in ["Group", "Component", "Mesh"] {
        if let Some(rest) = name.strip_prefix(base)
            && let Some(digits) = rest.strip_prefix('#')
            && !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
        {
            return true;
        }
    }
    for base in auto {
        if let Some(rest) = name.strip_prefix(base.as_str())
            && let Some(digits) = rest.strip_prefix('#')
            && !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
        {
            return true;
        }
    }
    false
}

pub fn read_parts(model: &Model, o: &ReadOpts) -> PartsOut {
    let off = model.hidden_tags();
    let r = Reader { model, off };
    let mut out = PartsOut::default();
    let name_of = |inst: &crate::def::Inst, d: &Def| -> String {
        if let Some(n) = inst.name.as_deref().filter(|s| !s.is_empty()) {
            n.to_string()
        } else if is_auto_name(&d.name, &o.auto_names) {
            String::new()
        } else {
            d.name.clone()
        }
    };
    fn add(
        r: &Reader<'_>,
        out: &mut PartsOut,
        o: &ReadOpts,
        d: &Def,
        inst: &crate::def::Inst,
        m: &M4,
        color: Option<&str>,
        ref_: PartRef,
        own: bool,
    ) {
        if out.parts.len() >= MAX_PARTS {
            out.cut = true;
            return;
        }
        let Some(size) = r.size(d, m, own) else {
            out.flat += 0;
            out.empty += 1;
            return;
        };
        if size[0] < FLAT {
            out.flat += 1;
            return;
        }
        let name = if let Some(n) = inst.name.as_deref().filter(|s| !s.is_empty()) {
            n.to_string()
        } else if is_auto_name(&d.name, &o.auto_names) {
            String::new()
        } else {
            d.name.clone()
        };
        let material = r.material(d, color, own);
        let def = format!("{}{}", d.id, if own { "!" } else { "" });
        out.parts.push(Part { size, name, material, def, ref_ });
    }
    #[allow(clippy::too_many_arguments)]
    fn visit(
        r: &Reader<'_>,
        out: &mut PartsOut,
        o: &ReadOpts,
        model: &Model,
        iid: f64,
        inst: &crate::def::Inst,
        m0: &M4,
        at: &[f64],
        color0: Option<&str>,
        levels: i64,
        depth: u32,
        lock: Option<PartRef>,
    ) {
        let Some(d) = model.defs.get(&inst.def) else { return };
        if !r.shown(inst) || depth > MAX_DEPTH || out.cut {
            return;
        }
        let m = mmul(m0, &inst.m);
        let color = inst.color.clone().filter(|c| !c.is_empty()).or_else(|| color0.map(str::to_string));
        let ref_ = lock.clone().unwrap_or_else(|| PartRef { path: at.to_vec(), id: iid });
        let kids = r.kids(d);
        let faces = !d.faces.is_empty();
        let mut at2 = at.to_vec();
        at2.push(iid);
        let into = |out: &mut PartsOut| {
            let lv = if faces { levels.saturating_sub(1) } else { levels };
            for (k, i) in &kids {
                visit(r, out, o, model, *k, i, &m, &at2, color.as_deref(), lv, depth.saturating_add(1), lock.clone());
            }
        };
        if !faces && !kids.is_empty() {
            into(out);
            return;
        }
        if !faces {
            out.empty += 1;
            return;
        }
        if !kids.is_empty() && levels > 0 {
            add(r, out, o, d, inst, &m, color.as_deref(), ref_.clone(), true);
            into(out);
            return;
        }
        add(r, out, o, d, inst, &m, color.as_deref(), ref_, false);
    }
    let _ = &name_of;
    let ctx = o.ids.as_ref().and_then(|_| model.context(&o.path));
    let (def_id, def_m, base_path): (String, M4, Vec<f64>) = match &ctx {
        Some(c) => (c.def.clone(), c.m, o.path.clone()),
        None => ("root".to_string(), IDENT, Vec::new()),
    };
    let want: Vec<(f64, crate::def::Inst)> = if let Some(ids) = &o.ids {
        match &ctx {
            Some(_) => match model.defs.get(&def_id) {
                Some(d) => ids.iter().filter(|id| d.insts.has(**id)).filter_map(|id| d.insts.get(*id).map(|i| (*id, i.clone()))).collect(),
                None => Vec::new(),
            },
            None => Vec::new(),
        }
    } else {
        match model.defs.get(&def_id) {
            Some(d) => d.insts.iter().map(|(k, i)| (k, i.clone())).collect(),
            None => Vec::new(),
        }
    };
    for (iid, inst) in want {
        visit(&r, &mut out, o, model, iid, &inst, &def_m, &base_path, None, o.inside, 0, None);
    }
    if o.ids.is_none() {
        out.loose = model.root().map_or(0, |d| d.faces.len());
    }
    out
}

#[derive(Clone, Debug)]
pub struct Line {
    pub size: [f64; 3],
    pub name: String,
    pub material: Option<String>,
    pub count: f64,
    pub parts: Vec<Part>,
    pub defs: HashSet<String>,
    pub mixed: bool,
}

fn near(a: &[f64; 3], b: &[f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() <= SAME + EPS)
}

pub fn group_parts(parts: &[Part]) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
    let bucket =
        |p: &Part, d: i64| -> String { format!("{}|{}", p.material.as_deref().unwrap_or(""), (p.size[2] / SAME).round() as i64 + d) };
    for p in parts {
        let mut found: Option<usize> = None;
        for d in [0i64, -1, 1] {
            let k = bucket(p, d);
            if let Some(list) = by_key.get(&k) {
                for &i in list {
                    if let Some(l) = lines.get(i)
                        && near(&l.size, &p.size)
                        && (l.defs.contains(&p.def) || l.name == p.name)
                    {
                        found = Some(i);
                        break;
                    }
                }
            }
            if found.is_some() {
                break;
            }
        }
        if let Some(i) = found {
            if let Some(l) = lines.get_mut(i) {
                l.count += 1.0;
                l.parts.push(p.clone());
                l.defs.insert(p.def.clone());
                if l.name != p.name {
                    l.mixed = true;
                }
            }
            continue;
        }
        let line = Line {
            size: p.size,
            name: p.name.clone(),
            material: p.material.clone(),
            count: 1.0,
            parts: vec![p.clone()],
            defs: HashSet::from([p.def.clone()]),
            mixed: false,
        };
        lines.push(line);
        by_key.entry(bucket(p, 0)).or_default().push(lines.len().saturating_sub(1));
    }
    for l in lines.iter_mut() {
        if l.mixed {
            l.name.clear();
        }
    }
    lines
}

#[derive(Clone, Debug)]
pub struct CutOpts {
    pub imperial: bool,
    pub names: bool,
    pub sheet_max: f64,
    pub stock: Vec<f64>,
    pub sheet: [f64; 2],
    pub waste: f64,
    pub price_lumber: Option<f64>,
    pub price_sheet: Option<f64>,
}

impl Default for CutOpts {
    fn default() -> Self {
        CutOpts {
            imperial: false,
            names: false,
            sheet_max: 0.02,
            stock: Vec::new(),
            sheet: [1.2192, 2.4384],
            waste: 0.0,
            price_lumber: None,
            price_sheet: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Board {
    pub size: [f64; 3],
    pub name: String,
    pub material: Option<String>,
    pub count: f64,
    pub parts: Vec<Part>,
    pub lumber: Option<Lumber>,
    pub basis: String,
    pub each: f64,
    pub qty: f64,
}

#[derive(Clone, Debug)]
pub struct SheetGood {
    pub size: [f64; 3],
    pub name: String,
    pub material: Option<String>,
    pub count: f64,
    pub parts: Vec<Part>,
    pub area_each: f64,
    pub area: f64,
}

#[derive(Clone, Debug)]
pub struct Stick {
    pub t: f64,
    pub w: f64,
    pub lumber: Option<Lumber>,
    pub material: Option<String>,
    pub stock: f64,
    pub count: f64,
}

#[derive(Clone, Debug)]
pub struct Over {
    pub t: f64,
    pub w: f64,
    pub lumber: Option<Lumber>,
    pub material: Option<String>,
    pub length: f64,
}

#[derive(Clone, Debug)]
pub struct Buy {
    pub t: f64,
    pub material: Option<String>,
    pub area: f64,
    pub count: f64,
    pub too_big: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Totals {
    pub pieces: f64,
    pub volume: f64,
    pub volume_waste: f64,
    pub area: f64,
    pub sheets: f64,
    pub cost_lumber: Option<f64>,
    pub cost_sheet: Option<f64>,
    pub cost: Option<f64>,
    pub unpriced: bool,
}

#[derive(Clone, Debug)]
pub struct MaterialTotal {
    pub material: Option<String>,
    pub totals: Totals,
}

#[derive(Clone, Debug)]
pub struct CutReport {
    pub imperial: bool,
    pub names: bool,
    pub waste: f64,
    pub boards: Vec<Board>,
    pub sheets: Vec<SheetGood>,
    pub sticks: Vec<Stick>,
    pub over: Vec<Over>,
    pub buy: Vec<Buy>,
    pub materials: Vec<MaterialTotal>,
    pub totals: Totals,
}

fn sticks_for(lengths: &[f64], stock: &[f64]) -> (Vec<(f64, f64)>, Vec<f64>) {
    let mut sizes = stock.to_vec();
    sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    struct S {
        stock: f64,
        left: f64,
    }
    let mut sticks: Vec<S> = Vec::new();
    let mut over: Vec<f64> = Vec::new();
    let mut ls = lengths.to_vec();
    ls.sort_by(|a, b| b.partial_cmp(a).unwrap_or(Ordering::Equal));
    for len in ls {
        if let Some(s) = sticks.iter_mut().find(|s| s.left >= len - SAME) {
            s.left -= len;
            continue;
        }
        match sizes.iter().copied().find(|s| *s >= len - SAME) {
            None => over.push(len),
            Some(take) => sticks.push(S { stock: take, left: take - len }),
        }
    }
    let mut counts: Vec<(f64, f64)> = Vec::new();
    for s in sticks {
        if let Some(e) = counts.iter_mut().find(|(k, _)| *k == s.stock) {
            e.1 += 1.0;
        } else {
            counts.push((s.stock, 1.0));
        }
    }
    counts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    (counts, over)
}

fn money(qty: f64, price: Option<f64>) -> Option<f64> {
    price.filter(|p| p.is_finite()).map(|p| qty * p)
}

pub fn cut_report(lines: &[Line], o: &CutOpts) -> CutReport {
    let factor = 1.0 + (o.waste.max(0.0)) / 100.0;
    let mut boards: Vec<Board> = Vec::new();
    let mut sheets: Vec<SheetGood> = Vec::new();
    for l in lines {
        let [t, w, len] = l.size;
        if t <= o.sheet_max + EPS && w > SHEET_WIDE + EPS {
            let each = w * len;
            sheets.push(SheetGood {
                size: l.size,
                name: l.name.clone(),
                material: l.material.clone(),
                count: l.count,
                parts: l.parts.clone(),
                area_each: each,
                area: each * l.count,
            });
            continue;
        }
        let lumber = if o.names { lumber_for(t, w, LUMBER_TOL) } else { None };
        let each = if !o.imperial {
            t * w * len
        } else if let Some(l) = &lumber {
            (l.nt * l.nw * (len / IN)) / 144.0
        } else {
            ((t / IN) * (w / IN) * (len / IN)) / 144.0
        };
        let basis = if o.imperial && lumber.is_some() { "nominal" } else { "measured" };
        boards.push(Board {
            size: l.size,
            name: l.name.clone(),
            material: l.material.clone(),
            count: l.count,
            parts: l.parts.clone(),
            lumber,
            basis: basis.to_string(),
            each,
            qty: each * l.count,
        });
    }
    let order = |a: &[f64; 3], b: &[f64; 3]| -> Ordering {
        a[0].partial_cmp(&b[0])
            .unwrap_or(Ordering::Equal)
            .then_with(|| a[1].partial_cmp(&b[1]).unwrap_or(Ordering::Equal))
            .then_with(|| b[2].partial_cmp(&a[2]).unwrap_or(Ordering::Equal))
    };
    boards.sort_by(|a, b| order(&a.size, &b.size));
    sheets.sort_by(|a, b| order(&a.size, &b.size));

    struct Section {
        t: f64,
        w: f64,
        lumber: Option<Lumber>,
        material: Option<String>,
        lengths: Vec<f64>,
    }
    let mut sections: Vec<Section> = Vec::new();
    for b in &boards {
        let idx = sections.iter().position(|x| {
            if x.material != b.material {
                return false;
            }
            if x.lumber.is_some() || b.lumber.is_some() {
                x.lumber.as_ref().map(|l| &l.name) == b.lumber.as_ref().map(|l| &l.name)
            } else {
                (x.t - b.size[0]).abs() <= SAME + EPS && (x.w - b.size[1]).abs() <= SAME + EPS
            }
        });
        let i = match idx {
            Some(i) => i,
            None => {
                sections.push(Section {
                    t: b.size[0],
                    w: b.size[1],
                    lumber: b.lumber.clone(),
                    material: b.material.clone(),
                    lengths: Vec::new(),
                });
                sections.len().saturating_sub(1)
            }
        };
        if let Some(s) = sections.get_mut(i) {
            let mut k = 0.0;
            while k < b.count {
                s.lengths.push(b.size[2]);
                k += 1.0;
            }
        }
    }
    let mut sticks: Vec<Stick> = Vec::new();
    let mut over: Vec<Over> = Vec::new();
    for s in &sections {
        if o.stock.is_empty() {
            break;
        }
        let (counts, overs) = sticks_for(&s.lengths, &o.stock);
        for (len, count) in counts {
            sticks.push(Stick { t: s.t, w: s.w, lumber: s.lumber.clone(), material: s.material.clone(), stock: len, count });
        }
        for len in overs {
            over.push(Over { t: s.t, w: s.w, lumber: s.lumber.clone(), material: s.material.clone(), length: len });
        }
    }
    let mut buy: Vec<Buy> = Vec::new();
    let sw = o.sheet[0].min(o.sheet[1]);
    let sl = o.sheet[0].max(o.sheet[1]);
    for p in &sheets {
        let idx = buy.iter().position(|b| b.material == p.material && (b.t - p.size[0]).abs() <= SAME + EPS);
        let i = match idx {
            Some(i) => i,
            None => {
                buy.push(Buy { t: p.size[0], material: p.material.clone(), area: 0.0, count: 0.0, too_big: 0.0 });
                buy.len().saturating_sub(1)
            }
        };
        if let Some(b) = buy.get_mut(i) {
            b.area += p.area;
            if p.size[1] > sw + SAME || p.size[2] > sl + SAME {
                b.too_big += p.count;
            }
        }
    }
    for b in buy.iter_mut() {
        b.count = if sw * sl > 0.0 { ((b.area * factor) / (sw * sl) - 1e-9).ceil() } else { 0.0 };
    }
    let totals_of = |bs: &[&Board], ps: &[&SheetGood], buys: &[&Buy]| -> Totals {
        let volume: f64 = bs.iter().map(|b| b.qty).sum();
        let n: f64 = buys.iter().map(|b| b.count).sum();
        let cost_lumber = if bs.is_empty() { None } else { money(volume * factor, o.price_lumber) };
        let cost_sheet = if ps.is_empty() { None } else { money(n, o.price_sheet) };
        let pieces: f64 = bs.iter().map(|b| b.count).sum::<f64>() + ps.iter().map(|p| p.count).sum::<f64>();
        let area = ps.iter().map(|p| p.area).sum();
        Totals {
            pieces,
            volume,
            volume_waste: volume * factor,
            area,
            sheets: n,
            cost_lumber,
            cost_sheet,
            cost: match (cost_lumber, cost_sheet) {
                (None, None) => None,
                (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
            },
            unpriced: (!bs.is_empty() && cost_lumber.is_none()) || (!ps.is_empty() && cost_sheet.is_none()),
        }
    };
    let mut mats: Vec<Option<String>> = Vec::new();
    for x in boards.iter().map(|b| b.material.clone()).chain(sheets.iter().map(|s| s.material.clone())) {
        if !mats.contains(&x) {
            mats.push(x);
        }
    }
    let materials: Vec<MaterialTotal> = mats
        .iter()
        .map(|m| {
            let bs: Vec<&Board> = boards.iter().filter(|b| &b.material == m).collect();
            let ps: Vec<&SheetGood> = sheets.iter().filter(|p| &p.material == m).collect();
            let bu: Vec<&Buy> = buy.iter().filter(|b| &b.material == m).collect();
            MaterialTotal { material: m.clone(), totals: totals_of(&bs, &ps, &bu) }
        })
        .collect();
    let b_all: Vec<&Board> = boards.iter().collect();
    let p_all: Vec<&SheetGood> = sheets.iter().collect();
    let u_all: Vec<&Buy> = buy.iter().collect();
    let totals = totals_of(&b_all, &p_all, &u_all);
    CutReport { imperial: o.imperial, names: o.names, waste: o.waste.max(0.0), boards, sheets, sticks, over, buy, materials, totals }
}

pub fn volume_text(v: f64, imperial: bool) -> String {
    if imperial { format!("{v:.2}") } else { format!("{v:.4}") }
}
pub fn area_value(a: f64, imperial: bool) -> f64 {
    if imperial { a / (FT * FT) } else { a }
}
pub fn area_text(a: f64, imperial: bool) -> String {
    let s = format!("{:.2}", area_value(a, imperial));
    let t = s.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-" { "0".to_string() } else { t.to_string() }
}

fn round_num(v: f64, n: usize) -> f64 {
    js::to_fixed(v, n).parse::<f64>().unwrap_or(0.0)
}

enum C {
    S(String),
    N(f64),
}

fn cell(c: &C, sep: char) -> String {
    match c {
        C::N(v) => js::num_str(*v),
        C::S(s) => {
            let mut t = s.clone();
            if t.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) {
                t.insert(0, '\'');
            }
            if sep == '\t' {
                t.chars().map(|c| if matches!(c, '\t' | '\r' | '\n') { ' ' } else { c }).collect()
            } else {
                let q = t.contains(',')
                    || t.contains('"')
                    || t.contains('\r')
                    || t.contains('\n')
                    || t.starts_with(char::is_whitespace)
                    || t.ends_with(char::is_whitespace);
                if q { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
            }
        }
    }
}

/// `cutCsv(r, {length, tr, matName, sep})`.
pub fn cut_csv(
    r: &CutReport,
    length: &dyn Fn(f64) -> String,
    tr: &dyn Fn(&str, &[(&str, &str)]) -> String,
    mat_name: &dyn Fn(Option<&str>) -> String,
    sep: char,
) -> String {
    let imp = r.imperial;
    let vol = tr(if imp { "cutl.col.bf" } else { "cutl.col.m3" }, &[]);
    let area = tr(if imp { "cutl.col.sqft" } else { "cutl.col.m2" }, &[]);
    let mut rows: Vec<String> = Vec::new();
    let mut row = |c: Vec<C>| {
        rows.push(c.iter().map(|x| cell(x, sep)).collect::<Vec<_>>().join(&sep.to_string()));
    };
    let vplaces = if imp { 2 } else { 4 };
    if !r.boards.is_empty() {
        row(vec![C::S(tr("cutl.boards", &[]))]);
        row(vec![
            C::S(tr("cutl.col.size", &[])),
            C::S(tr("cutl.col.name", &[])),
            C::S(tr("cutl.col.material", &[])),
            C::S(tr("cutl.col.count", &[])),
            C::S(tr("cutl.col.t", &[])),
            C::S(tr("cutl.col.w", &[])),
            C::S(tr("cutl.col.l", &[])),
            C::S(vol.clone()),
            C::S(tr("cutl.col.basis", &[])),
        ]);
        for b in &r.boards {
            let size = match &b.lumber {
                Some(l) => l.name.clone(),
                None => format!("{} x {}", length(b.size[0]), length(b.size[1])),
            };
            row(vec![
                C::S(size),
                C::S(b.name.clone()),
                C::S(mat_name(b.material.as_deref())),
                C::N(b.count),
                C::S(length(b.size[0])),
                C::S(length(b.size[1])),
                C::S(length(b.size[2])),
                C::N(round_num(b.qty, vplaces)),
                C::S(tr(&format!("cutl.basis.{}", b.basis), &[])),
            ]);
        }
    }
    if !r.sheets.is_empty() {
        row(vec![]);
        row(vec![C::S(tr("cutl.sheets", &[]))]);
        row(vec![
            C::S(tr("cutl.col.name", &[])),
            C::S(tr("cutl.col.material", &[])),
            C::S(tr("cutl.col.count", &[])),
            C::S(tr("cutl.col.t", &[])),
            C::S(tr("cutl.col.w", &[])),
            C::S(tr("cutl.col.l", &[])),
            C::S(area.clone()),
        ]);
        for p in &r.sheets {
            row(vec![
                C::S(p.name.clone()),
                C::S(mat_name(p.material.as_deref())),
                C::N(p.count),
                C::S(length(p.size[0])),
                C::S(length(p.size[1])),
                C::S(length(p.size[2])),
                C::N(round_num(area_value(p.area, imp), 2)),
            ]);
        }
    }
    if !r.sticks.is_empty() || !r.over.is_empty() || !r.buy.is_empty() {
        row(vec![]);
        row(vec![C::S(tr("cutl.buy", &[]))]);
        row(vec![
            C::S(tr("cutl.col.size", &[])),
            C::S(tr("cutl.col.material", &[])),
            C::S(tr("cutl.col.stock", &[])),
            C::S(tr("cutl.col.count", &[])),
        ]);
        for s in &r.sticks {
            let size = match &s.lumber {
                Some(l) => l.name.clone(),
                None => format!("{} x {}", length(s.t), length(s.w)),
            };
            row(vec![C::S(size), C::S(mat_name(s.material.as_deref())), C::S(length(s.stock)), C::N(s.count)]);
        }
        for s in &r.over {
            let size = match &s.lumber {
                Some(l) => l.name.clone(),
                None => format!("{} x {}", length(s.t), length(s.w)),
            };
            let len = length(s.length);
            row(vec![C::S(size), C::S(mat_name(s.material.as_deref())), C::S(tr("cutl.over", &[("len", &len)])), C::S(String::new())]);
        }
        for b in &r.buy {
            let t = length(b.t);
            row(vec![C::S(tr("cutl.sheet_of", &[("t", &t)])), C::S(mat_name(b.material.as_deref())), C::S(String::new()), C::N(b.count)]);
        }
    }
    row(vec![]);
    row(vec![C::S(tr("cutl.totals", &[]))]);
    let waste = r.waste.to_string();
    row(vec![
        C::S(tr("cutl.col.material", &[])),
        C::S(tr("cutl.col.count", &[])),
        C::S(vol.clone()),
        C::S(tr("cutl.col.waste", &[("n", &waste)])),
        C::S(area.clone()),
        C::S(tr("cutl.col.sheets", &[])),
        C::S(tr("cutl.col.cost", &[])),
    ]);
    let mut total = |name: String, m: &Totals| {
        row(vec![
            C::S(name),
            C::N(m.pieces),
            C::N(round_num(m.volume, vplaces)),
            C::N(round_num(m.volume_waste, vplaces)),
            C::N(round_num(area_value(m.area, imp), 2)),
            C::N(m.sheets),
            match m.cost {
                Some(v) => C::N(round_num(v, 2)),
                None => C::S(String::new()),
            },
        ]);
    };
    for m in &r.materials {
        total(mat_name(m.material.as_deref()), &m.totals);
    }
    total(tr("cutl.total", &[]), &r.totals);
    let mut out = String::new();
    if sep == ',' {
        out.push('\u{feff}');
    }
    out.push_str(&rows.join("\r\n"));
    out.push_str("\r\n");
    out
}
