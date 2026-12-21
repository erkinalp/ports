//! mep/spools.js — steel pipe spools (0.7 LC.9 item 5; the JavaScript 0.14.0 `app/mep/spools.js`). No DOM.
//! Only steel butt-weld pipe is cut into spools; SpoolMaxMm > 0 turns spooling on. This module is the planning half:
//! part spans along the run, cuts and breaks (field welds + spool maximum), spool ids (SYSTEM-LINE-Snn) and the duct
//! cut list, and the spool sheet and sheets of the model (`spool_sheet`, `sheets_for`). The model pset reading
//! (`spooled` on read runs' `spoolMax`, `sheetsFor` reading the storey's runs) is done by the caller (`mep_model`/`mep_write`).

#![allow(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

use crate::js::{locale_cmp, max, round};

pub const SPOOL_PSET: &str = "CadCraft_Spool";
pub const SPOOL_DEFAULT_MAX: f64 = 6000.0;
pub const DUCT_PIECE_DEFAULT: f64 = 1500.0;
pub const SYS_CODES: [(&str, &str); 11] = [
    ("cw", "CW"),
    ("hw", "HW"),
    ("hwr", "HWR"),
    ("san", "SAN"),
    ("vent", "V"),
    ("storm", "ST"),
    ("chw", "CHW"),
    ("hhw", "HHW"),
    ("cdw", "CDW"),
    ("gas", "G"),
    ("fire", "FP"),
];

/// The fields of a run the spool planner reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpoolRun {
    pub guid: String,
    pub kind: String,
    pub mat: String,
    pub cls: String,
    pub size: String,
    pub system: String,
    pub line: String,
    pub spool_max: f64,
    pub field_welds: Vec<f64>,
    pub verts: Vec<[f64; 3]>,
}

pub fn spooled(r: &SpoolRun) -> bool {
    r.kind == "pipe" && r.mat == "steel" && r.spool_max.is_finite() && r.spool_max > 0.0
}

pub fn spool_prefix(r: &SpoolRun) -> String {
    let code = SYS_CODES.iter().find(|(k, _)| *k == r.system).map_or("P", |(_, v)| *v);
    let line = r.line.trim();
    let line = if line.is_empty() { "0" } else { line };
    format!("{code}-{line}")
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn len(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    len(sub(a, b))
}

/// Where a point lies along a polyline (verts), mm from its first point: the nearest leg, projected.
fn s_of(verts: &[[f64; 3]], p: [f64; 3]) -> f64 {
    let mut best: Option<(f64, f64)> = None;
    let mut s0 = 0.0;
    for i in 0..verts.len().saturating_sub(1) {
        let (Some(&a), Some(&b)) = (verts.get(i), verts.get(i + 1)) else { continue };
        let ll = dist(a, b);
        let den = if ll == 0.0 { 1.0 } else { ll };
        let (ax, ay, az) = (a[0], a[1], a[2]);
        let (bx, by, bz) = (b[0], b[1], b[2]);
        let d = [(bx - ax) / den, (by - ay) / den, (bz - az) / den];
        let t = dot(sub(p, a), d).clamp(0.0, ll);
        let q = [ax + d[0] * t, ay + d[1] * t, az + d[2] * t];
        let off = dist(p, q);
        if best.is_none_or(|(_, boff)| off < boff - 1e-6) {
            best = Some((s0 + t, off));
        }
        s0 += ll;
    }
    best.map_or(0.0, |(s, _)| s)
}

/// A layout part; only the fields its `kind` uses matter (segment/reducer/valve a,b; bend p0,p1,r,th; tee at,d,m).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutPart {
    pub kind: String,
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub p0: [f64; 3],
    pub p1: [f64; 3],
    pub at: [f64; 3],
    pub d: [f64; 3],
    pub m: f64,
    pub r: f64,
    pub th: f64,
}

impl LayoutPart {
    pub fn segment(a: [f64; 3], b: [f64; 3]) -> LayoutPart {
        LayoutPart { kind: "segment".into(), a, b, ..LayoutPart::default() }
    }
    pub fn bend(p0: [f64; 3], p1: [f64; 3], r: f64, th: f64) -> LayoutPart {
        LayoutPart { kind: "bend".into(), p0, p1, r, th, ..LayoutPart::default() }
    }
    pub fn tee(at: [f64; 3], d: [f64; 3], m: f64) -> LayoutPart {
        LayoutPart { kind: "tee".into(), at, d, m, ..LayoutPart::default() }
    }
    fn ends(&self) -> ([f64; 3], [f64; 3]) {
        match self.kind.as_str() {
            "bend" => (self.p0, self.p1),
            "tee" => {
                let m = self.m;
                (
                    sub(self.at, [self.d[0] * m, self.d[1] * m, self.d[2] * m]),
                    [self.at[0] + self.d[0] * m, self.at[1] + self.d[1] * m, self.at[2] + self.d[2] * m],
                )
            }
            _ => (self.a, self.b),
        }
    }
    fn own_len(&self) -> f64 {
        match self.kind.as_str() {
            "bend" => self.r * self.th,
            "tee" => 2.0 * self.m,
            _ => dist(self.a, self.b),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub s0: f64,
    pub s1: f64,
    pub len: f64,
    pub kind: String,
}

/// Where each part of a layout lies along the run and its own centre-line length.
pub fn part_spans(r: &SpoolRun, parts: &[LayoutPart]) -> Vec<Span> {
    parts
        .iter()
        .map(|p| {
            let (a, b) = p.ends();
            let mut s0 = s_of(&r.verts, a);
            let mut s1 = s_of(&r.verts, b);
            if s1 < s0 {
                std::mem::swap(&mut s0, &mut s1);
            }
            Span { s0, s1, len: p.own_len(), kind: p.kind.clone() }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpoolBreak {
    pub s: f64,
    pub kind: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpoolPlan {
    pub cuts: Vec<f64>,
    pub breaks: Vec<SpoolBreak>,
}

fn uniq_cuts(mut list: Vec<f64>) -> Vec<f64> {
    list.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<f64> = Vec::new();
    for x in list {
        if out.last().is_none_or(|l| (x - l).abs() > 0.5) {
            out.push(x);
        }
    }
    out
}

fn uniq_breaks(mut list: Vec<SpoolBreak>) -> Vec<SpoolBreak> {
    list.sort_by(|a, b| a.s.partial_cmp(&b.s).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<SpoolBreak> = Vec::new();
    for x in list {
        if out.last().is_none_or(|l| (x.s - l.s).abs() > 0.5) {
            out.push(x);
        }
    }
    out
}

/// Where a spooled run is cut and where its spools break.
pub fn plan_spools(r: &SpoolRun, parts: &[LayoutPart]) -> SpoolPlan {
    let max_len = if r.spool_max.is_finite() { r.spool_max } else { 0.0 };
    let spans = part_spans(r, parts);
    let mut cuts: Vec<f64> = Vec::new();
    let mut breaks: Vec<SpoolBreak> = Vec::new();
    let mut fw: Vec<f64> = r.field_welds.iter().map(|s| round(*s * 1000.0) / 1000.0).filter(|s| s.is_finite()).collect();
    fw.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut seen_fw: Vec<f64> = Vec::new();
    fw.retain(|s| {
        if seen_fw.iter().any(|x| (x - s).abs() <= f64::EPSILON) {
            false
        } else {
            seen_fw.push(*s);
            true
        }
    });
    let mut field_at: Vec<SpoolBreak> = Vec::new();
    for s in &fw {
        let i = spans.iter().position(|x| *s >= x.s0 - 1e-6 && *s <= x.s1 + 1e-6);
        let Some(i) = i else { continue };
        let Some(x) = spans.get(i) else { continue };
        if x.kind == "segment" && s - x.s0 >= 1.0 && x.s1 - s >= 1.0 {
            cuts.push(*s);
            field_at.push(SpoolBreak { s: *s, kind: "field" });
        } else {
            let j = if s - x.s0 <= x.s1 - s { x.s0 } else { x.s1 };
            let first = spans.first().map_or(0.0, |x| x.s0);
            let last = spans.last().map_or(0.0, |x| x.s1);
            if j > first + 1e-6 && j < last - 1e-6 {
                field_at.push(SpoolBreak { s: j, kind: "field" });
            }
        }
    }
    for f in &field_at {
        if !breaks.iter().any(|b| (b.s - f.s).abs() < 0.5) {
            breaks.push(f.clone());
        }
    }
    if !(max_len > 0.0) {
        return SpoolPlan { cuts, breaks: uniq_breaks(breaks) };
    }
    struct Piece {
        s0: f64,
        s1: f64,
        len: f64,
        kind: String,
    }
    let mut pieces: Vec<Piece> = Vec::new();
    for x in &spans {
        let mut inner: Vec<f64> = cuts.iter().copied().filter(|s| *s > x.s0 + 1e-6 && *s < x.s1 - 1e-6).collect();
        inner.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut a = x.s0;
        let mut ends = inner;
        ends.push(x.s1);
        for s in ends {
            pieces.push(Piece { s0: a, s1: s, len: if x.kind == "segment" { s - a } else { x.len }, kind: x.kind.clone() });
            a = s;
        }
    }
    let mut have = 0.0;
    for pc in &pieces {
        if breaks.iter().any(|b| (b.s - pc.s0).abs() < 0.5) {
            have = 0.0;
        }
        if have + pc.len <= max_len + 1e-6 {
            have += pc.len;
            continue;
        }
        if have > 0.0 && pc.len <= max_len + 1e-6 {
            breaks.push(SpoolBreak { s: pc.s0, kind: "auto" });
            have = pc.len;
            continue;
        }
        if pc.kind != "segment" {
            if have > 0.0 {
                breaks.push(SpoolBreak { s: pc.s0, kind: "auto" });
            }
            have = pc.len;
            continue;
        }
        let mut s = pc.s0 + (max_len - have);
        while pc.s1 - s > 1.0 {
            if s - pc.s0 >= 1.0 {
                cuts.push(s);
                breaks.push(SpoolBreak { s, kind: "auto" });
            } else if have > 0.0 {
                breaks.push(SpoolBreak { s: pc.s0, kind: "auto" });
            }
            s += max_len;
        }
        have = pc.s1 - (s - max_len);
    }
    SpoolPlan { cuts: uniq_cuts(cuts), breaks: uniq_breaks(breaks) }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spool {
    pub index: usize,
    pub id: String,
    pub parts: Vec<usize>,
    pub s0: f64,
    pub s1: f64,
    pub length: f64,
}

/// The spools of a layout made with the cuts: parts between breaks.
pub fn assign_spools(r: &SpoolRun, parts: &[LayoutPart], breaks: &[SpoolBreak]) -> Vec<Spool> {
    let spans = part_spans(r, parts);
    let pre = spool_prefix(r);
    let mut out: Vec<Spool> = Vec::new();
    for (i, x) in spans.iter().enumerate() {
        let starts = out.last().is_none() || breaks.iter().any(|b| (b.s - x.s0).abs() < 0.5);
        if starts {
            out.push(Spool { index: out.len() + 1, id: String::new(), parts: Vec::new(), s0: x.s0, s1: x.s1, length: 0.0 });
        }
        if let Some(cur) = out.last_mut() {
            cur.parts.push(i);
            cur.s1 = max(cur.s1, x.s1);
            cur.length += x.len;
        }
    }
    for sp in &mut out {
        sp.id = format!("{pre}-S{:02}", sp.index);
    }
    out
}

/// A duct run for `ductCutList`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DuctRun {
    pub guid: String,
    pub kind: String,
    pub system: String,
    pub shape: String,
    pub w: f64,
    pub h: f64,
    pub flex: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuctPieceRow {
    pub system: String,
    pub shape: String,
    pub flex: bool,
    pub w: f64,
    pub h: f64,
    pub length: f64,
    pub qty: f64,
}

/// Straight duct pieces by length only: each straight duct length cut into stock pieces of pieceMm and what is left.
pub fn duct_cut_list(runs: &[DuctRun], layouts: &BTreeMap<String, Vec<LayoutPart>>, piece_mm: f64) -> Vec<DuctPieceRow> {
    let mut rows: Vec<(String, String, bool, f64, f64, f64, f64)> = Vec::new();
    let mut keys: Vec<(String, String, bool, f64, f64, f64)> = Vec::new();
    let add = |r: &DuctRun,
               length: f64,
               qty: f64,
               rows: &mut Vec<(String, String, bool, f64, f64, f64, f64)>,
               keys: &mut Vec<(String, String, bool, f64, f64, f64)>| {
        let l = round(length);
        let key = (r.system.clone(), r.shape.clone(), r.flex, round(r.w), round(r.h), l);
        if let Some(idx) = keys.iter().position(|k| *k == key) {
            if let Some(row) = rows.get_mut(idx) {
                row.6 += qty;
            }
        } else {
            keys.push(key);
            rows.push((r.system.clone(), r.shape.clone(), r.flex, r.w, r.h, l, qty));
        }
    };
    for r in runs {
        if r.kind != "duct" {
            continue;
        }
        let empty = Vec::new();
        let parts = layouts.get(&r.guid).unwrap_or(&empty);
        for p in parts {
            if p.kind != "segment" && !(r.flex && p.kind == "bend") {
                continue;
            }
            let l = if p.kind == "bend" { p.th * p.r } else { dist(p.a, p.b) };
            let full = if r.flex { 0.0 } else { ((l + 0.5) / piece_mm).floor() };
            let rest = l - full * piece_mm;
            if full > 0.0 {
                add(r, piece_mm, full, &mut rows, &mut keys);
            }
            if rest > 0.5 {
                add(r, rest, 1.0, &mut rows, &mut keys);
            }
        }
    }
    let mut out: Vec<DuctPieceRow> =
        rows.into_iter().map(|(system, shape, flex, w, h, length, qty)| DuctPieceRow { system, shape, flex, w, h, length, qty }).collect();
    out.sort_by(|a, b| {
        locale_cmp(&a.system, &b.system)
            .then_with(|| (b.w * b.h - a.w * a.h).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| (b.length - a.length).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal))
    });
    out
}

/// The CSV cell rule for spool/duct rows (a formula-looking text gets a leading `'`).
pub fn csv_of(rows: &[Vec<String>]) -> String {
    let cell = |v: &str| -> String {
        let formula = v.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'));
        let mut s = if formula { format!("'{v}") } else { v.to_string() };
        if s.contains(['"', ',', '\r', '\n', ';']) {
            s = format!("\"{}\"", s.replace('"', "\"\""));
        }
        s
    };
    format!("{}\r\n", rows.iter().map(|r| r.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\r\n"))
}

/// The end of a layout part (`endOf(part, e)`): the part's start (0) or end (1) in plan mm.
fn sheet_end(part: &crate::mep_layout::LayoutPart, e: usize) -> [f64; 3] {
    match part {
        crate::mep_layout::LayoutPart::Bend { b, .. } => {
            if e == 0 {
                b.p0
            } else {
                b.p1
            }
        }
        crate::mep_layout::LayoutPart::Tee { at, d, m, .. } => {
            if e == 0 {
                [at[0] - d[0] * m, at[1] - d[1] * m, at[2] - d[2] * m]
            } else {
                [at[0] + d[0] * m, at[1] + d[1] * m, at[2] + d[2] * m]
            }
        }
        crate::mep_layout::LayoutPart::Segment { a, b, .. }
        | crate::mep_layout::LayoutPart::Reducer { a, b, .. }
        | crate::mep_layout::LayoutPart::Valve { a, b, .. } => {
            if e == 0 {
                *a
            } else {
                *b
            }
        }
    }
}

/// `spoolSheet(r, sec, parts, spools, id)`: one spool's sheet — its cuts (the straight lengths between the parts, numbered
/// in order), its fittings (by kind and size: elbows by their angle, tees and reducers by both sizes, valves by kind), its
/// welds (shop welds between its parts, field welds at its ends where the run's next part is another spool's), its bill of
/// materials (the pipe by size and schedule with its cut length summed and its steel weight; the fittings by kind and size)
/// and its 3D centre lines (plan mm: pipe lengths with their cut numbers, the elbow arcs, tees and branches, reducers and
/// valves). None when `id` is not one of `spools`.
pub fn spool_sheet(
    r: &crate::mep_model::Run,
    sec: &crate::mep_model::Section,
    parts: &[crate::mep_layout::LayoutPart],
    spools: &[Spool],
    id: &str,
    reg: Option<&crate::pipe_specs::SpecRegistry>,
) -> Option<crate::mep_spool_sheet::SpoolSheet> {
    use crate::mep_spool_sheet::{SheetBom, SheetCut, SheetFitting, SheetLine, SheetWeld, SpoolSheet};
    let sp = spools.iter().find(|x| x.id == id)?;
    let p = crate::mep_pipes::pipe_size(&r.mat, &r.cls, &r.size, reg);
    let mine: Vec<(usize, &crate::mep_layout::LayoutPart)> = sp.parts.iter().filter_map(|&i| parts.get(i).map(|p| (i, p))).collect();
    let mut cuts: Vec<SheetCut> = Vec::new();
    let mut fittings: Vec<(String, SheetFitting)> = Vec::new();
    let mut welds: Vec<SheetWeld> = Vec::new();
    let mut lines: Vec<SheetLine> = Vec::new();
    let mut n = 0.0_f64;
    fn add_fit(fittings: &mut Vec<(String, SheetFitting)>, key: String, f: SheetFitting) {
        match fittings.iter_mut().find(|(k, _)| *k == key) {
            Some((_, x)) => x.qty += 1.0,
            None => fittings.push((key, SheetFitting { qty: 1.0, ..f })),
        }
    }
    for &(_, part) in &mine {
        use crate::mep_layout::LayoutPart;
        match part {
            LayoutPart::Segment { a, b, .. } => {
                n += 1.0;
                cuts.push(SheetCut { n, length: dist(*a, *b) });
                lines.push(SheetLine { kind: "pipe".into(), pts: vec![*a, *b], n: Some(n) });
                continue;
            }
            LayoutPart::Bend { b: g, .. } => {
                let angle = round(g.th * 180.0 / std::f64::consts::PI);
                let key = format!("bend:{angle}");
                add_fit(
                    &mut fittings,
                    key,
                    SheetFitting {
                        kind: "bend".into(),
                        angle: Some(angle),
                        size: sec.label.clone(),
                        valve: None,
                        qty: 0.0,
                        generic: false,
                    },
                );
                let mut pts: Vec<[f64; 3]> = Vec::new();
                for k in 0..=8 {
                    let a = g.th * k as f64 / 8.0;
                    let (c, s) = (a.cos(), a.sin());
                    pts.push([
                        g.center[0] + (-g.n[0] * c + g.d1[0] * s) * g.r,
                        g.center[1] + (-g.n[1] * c + g.d1[1] * s) * g.r,
                        g.center[2] + (-g.n[2] * c + g.d1[2] * s) * g.r,
                    ]);
                }
                lines.push(SheetLine { kind: "bend".into(), pts, n: None });
            }
            LayoutPart::Tee { branch_sec, at, bd, mb, .. } => {
                let key = format!("tee:{}", branch_sec.label);
                add_fit(
                    &mut fittings,
                    key,
                    SheetFitting {
                        kind: "tee".into(),
                        angle: None,
                        size: format!("{} × {}", sec.label, branch_sec.label),
                        valve: None,
                        qty: 0.0,
                        generic: true,
                    },
                );
                lines.push(SheetLine { kind: "tee".into(), pts: vec![sheet_end(part, 0), sheet_end(part, 1)], n: None });
                lines.push(SheetLine {
                    kind: "branch".into(),
                    pts: vec![*at, [at[0] + bd[0] * mb, at[1] + bd[1] * mb, at[2] + bd[2] * mb]],
                    n: None,
                });
            }
            LayoutPart::Reducer { from, to, a, b, .. } => {
                let key = format!("reducer:{}×{}", from.label, to.label);
                add_fit(
                    &mut fittings,
                    key,
                    SheetFitting {
                        kind: "reducer".into(),
                        angle: None,
                        size: format!("{} × {}", from.label, to.label),
                        valve: None,
                        qty: 0.0,
                        generic: true,
                    },
                );
                lines.push(SheetLine { kind: "reducer".into(), pts: vec![*a, *b], n: None });
            }
            LayoutPart::Valve { valve, a, b, .. } => {
                let key = format!("valve:{}", valve.kind);
                add_fit(
                    &mut fittings,
                    key,
                    SheetFitting {
                        kind: "valve".into(),
                        angle: None,
                        size: sec.label.clone(),
                        valve: Some(valve.kind.clone()),
                        qty: 0.0,
                        generic: true,
                    },
                );
                lines.push(SheetLine { kind: "valve".into(), pts: vec![*a, *b], n: None });
            }
        }
    }
    // welds: the joints between this spool's parts (shop), its ends against the run's other spools (field)
    let mut wn = 0usize;
    for k in 0..mine.len().saturating_sub(1) {
        wn += 1;
        welds.push(SheetWeld { n: format!("W{wn}"), kind: "shop".into(), at: sheet_end(mine[k].1, 1), size: sec.label.clone() });
    }
    if let (Some(&(first, _)), Some(&(last, _))) = (mine.first(), mine.last()) {
        let mut field_ends: Vec<[f64; 3]> = Vec::new();
        if first > 0
            && spools.iter().any(|x| x.id != sp.id && x.parts.contains(&(first - 1)))
            && let Some(p) = parts.get(first)
        {
            field_ends.push(sheet_end(p, 0));
        }
        if last + 1 < parts.len()
            && spools.iter().any(|x| x.id != sp.id && x.parts.contains(&(last + 1)))
            && let Some(p) = parts.get(last)
        {
            field_ends.push(sheet_end(p, 1));
        }
        for at in field_ends {
            let c = welds.iter().filter(|w| w.kind == "field").count();
            welds.push(SheetWeld { n: format!("FW{}", c + 1), kind: "field".into(), at, size: sec.label.clone() });
        }
    }
    // the bill of materials: pipe by size and schedule (cut lengths summed, steel weight), fittings by kind and size
    let pipe_len: f64 = cuts.iter().map(|c| c.length).sum();
    let kgm = p.as_ref().map(|p| crate::pipe_tables::steel_weight_kg_m(p.od * 25.4, p.wall * 25.4));
    let mut bom: Vec<SheetBom> = vec![SheetBom {
        item: "pipe".into(),
        size: sec.label.clone(),
        sch: r.cls.clone(),
        angle: None,
        valve: None,
        qty: pipe_len,
        kg: kgm.map(|k| k * pipe_len / 1000.0),
        generic: false,
    }];
    for (_, f) in &fittings {
        bom.push(SheetBom {
            item: f.kind.clone(),
            size: f.size.clone(),
            sch: String::new(),
            angle: f.angle,
            valve: f.valve.clone(),
            qty: f.qty,
            kg: None,
            generic: f.generic,
        });
    }
    Some(SpoolSheet {
        id: id.to_string(),
        size_label: sec.label.clone(),
        sch: r.cls.clone(),
        system: r.system.clone(),
        length: sp.length,
        lines,
        cuts,
        fittings: fittings.into_iter().map(|(_, f)| f).collect(),
        welds,
        bom,
    })
}

/// `sheetsFor(w, { runs })`: every spooled run's sheets (or only those runs'): each storey's runs laid out with
/// `plan_layout`, its spooled runs' parts split into spools by their breaks, one sheet per spool, sorted by sheet id.
pub fn sheets_for(
    w: &mut crate::draw::writer::W,
    only: Option<&[String]>,
    reg: Option<&crate::pipe_specs::SpecRegistry>,
    _oems: Option<&crate::mep_oem::OemRegistry>,
) -> crate::api::R<Vec<crate::mep_spool_sheet::SpoolSheet>> {
    use crate::api::R;
    let all = crate::mep_model::read_runs(w)?;
    let is_only = |g: &str| only.is_none_or(|o| o.iter().any(|x| x == g));
    let mut out: Vec<crate::mep_spool_sheet::SpoolSheet> = Vec::new();
    let mut storeys: Vec<Option<cc_io_ifc::model::Id>> = Vec::new();
    for r in &all {
        if !storeys.contains(&r.storey) {
            storeys.push(r.storey);
        }
    }
    for st in storeys {
        let list: Vec<&crate::mep_model::Run> = all.iter().filter(|r| r.storey == st).collect();
        if !list.iter().any(|r| spooled(&crate::mep_write::spool_run(r)) && is_only(&r.guid)) {
            continue;
        }
        let mut prs: Vec<crate::mep_write::PlannedRun> = list.iter().map(|r| crate::mep_write::plan_run(r, reg)).collect();
        let l = match crate::mep_write::plan_layout(&mut prs) {
            Ok(l) => l,
            Err(e) => return Err(crate::api::JsErr(e.key.to_string())),
        };
        for (i, r) in list.iter().enumerate() {
            if !spooled(&crate::mep_write::spool_run(r)) || !is_only(&r.guid) {
                continue;
            }
            let parts: Vec<crate::mep_layout::LayoutPart> =
                l.runs.iter().find(|(g, _)| *g == r.guid).map(|(_, ps)| ps.clone()).unwrap_or_default();
            let sps = assign_spools(&crate::mep_write::spool_run(r), &crate::mep_write::spool_parts(&parts), &prs[i].breaks);
            let Some(sec) = crate::mep_model::section_of(r, reg) else { continue };
            for sp in &sps {
                if let Some(sh) = spool_sheet(r, &sec, &parts, &sps, &sp.id, reg) {
                    out.push(sh);
                }
            }
        }
    }
    let _: R<()> = Ok(());
    out.sort_by(|a, b| crate::js::locale_cmp(&a.id, &b.id));
    Ok(out)
}

/// `ductCutListOf(w, pieceMm)`: the duct cut list of the whole model — each storey that has duct runs is laid out
/// (`plan_layout`, all its runs), each run's layout parts kept by its GlobalId, then `duct_cut_list` over the ducts.
pub fn duct_cut_list_of(
    w: &mut crate::draw::writer::W,
    piece_mm: Option<f64>,
    reg: Option<&crate::pipe_specs::SpecRegistry>,
    _oems: Option<&crate::mep_oem::OemRegistry>,
) -> crate::api::R<Vec<DuctPieceRow>> {
    let all = crate::mep_model::read_runs(w)?;
    let mut layouts: BTreeMap<String, Vec<LayoutPart>> = BTreeMap::new();
    let mut storeys: Vec<Option<cc_io_ifc::model::Id>> = Vec::new();
    for r in &all {
        if r.kind == "duct" && !storeys.contains(&r.storey) {
            storeys.push(r.storey);
        }
    }
    for st in storeys {
        let list: Vec<&crate::mep_model::Run> = all.iter().filter(|r| r.storey == st).collect();
        let mut prs: Vec<crate::mep_write::PlannedRun> = list.iter().map(|r| crate::mep_write::plan_run(r, reg)).collect();
        let l = match crate::mep_write::plan_layout(&mut prs) {
            Ok(l) => l,
            Err(e) => return Err(crate::api::JsErr(e.key.to_string())),
        };
        for r in &list {
            let parts: Vec<crate::mep_layout::LayoutPart> =
                l.runs.iter().find(|(g, _)| *g == r.guid).map(|(_, ps)| ps.clone()).unwrap_or_default();
            layouts.insert(r.guid.clone(), crate::mep_write::spool_parts(&parts));
        }
    }
    let druns: Vec<DuctRun> = all
        .iter()
        .filter(|r| r.kind == "duct")
        .map(|r| DuctRun {
            guid: r.guid.clone(),
            kind: r.kind.clone(),
            system: r.system.clone(),
            shape: r.shape.clone(),
            w: r.w,
            h: r.h,
            flex: r.flex,
        })
        .collect();
    Ok(duct_cut_list(&druns, &layouts, piece_mm.unwrap_or(DUCT_PIECE_DEFAULT)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_plan_assign_and_ducts_as_the_js() {
        let r = SpoolRun {
            guid: "g1".into(),
            kind: "pipe".into(),
            mat: "steel".into(),
            cls: "40".into(),
            size: "2".into(),
            system: "chw".into(),
            line: "3".into(),
            spool_max: 6000.0,
            field_welds: vec![2500.0, 6500.0],
            verts: vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]],
        };
        let parts = vec![
            LayoutPart::segment([0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]),
            LayoutPart::bend([6000.0, 0.0, 0.0], [7000.0, 0.0, 0.0], 1000.0, std::f64::consts::FRAC_PI_2),
            LayoutPart::segment([7000.0, 0.0, 0.0], [9000.0, 0.0, 0.0]),
            LayoutPart::tee([9000.0, 0.0, 0.0], [1.0, 0.0, 0.0], 50.0),
            LayoutPart::segment([9000.0, 0.0, 0.0], [10000.0, 0.0, 0.0]),
        ];
        let spans = part_spans(&r, &parts);
        assert_eq!(spans.len(), 5);
        assert_eq!((spans[0].s0, spans[0].s1, spans[0].len), (0.0, 6000.0, 6000.0));
        assert!((spans[1].len - 1570.7963267948965).abs() < 1e-9);
        assert_eq!((spans[3].s0, spans[3].s1, spans[3].len), (8950.0, 9050.0, 100.0));
        let plan = plan_spools(&r, &parts);
        assert_eq!(plan.cuts, vec![2500.0]);
        assert_eq!(plan.breaks, vec![SpoolBreak { s: 2500.0, kind: "field" }, SpoolBreak { s: 6000.0, kind: "field" }]);
        let sp = assign_spools(&r, &parts, &plan.breaks);
        assert_eq!(sp.len(), 2);
        assert_eq!(
            (sp[0].index, sp[0].id.as_str(), sp[0].parts.clone(), sp[0].s0, sp[0].s1, sp[0].length),
            (1, "CHW-3-S01", vec![0], 0.0, 6000.0, 6000.0)
        );
        assert_eq!(
            (sp[1].index, sp[1].id.as_str(), sp[1].parts.clone(), sp[1].s0, sp[1].s1),
            (2, "CHW-3-S02", vec![1, 2, 3, 4], 6000.0, 10000.0)
        );
        assert!((sp[1].length - 4670.796326794896).abs() < 1e-9);
        assert!(spooled(&r));
        assert_eq!(spool_prefix(&r), "CHW-3");
        assert!(!spooled(&SpoolRun { mat: "copper".into(), ..r.clone() }));
        assert_eq!(spool_prefix(&SpoolRun { system: "xx".into(), line: String::new(), ..r.clone() }), "P-0");
        let runs = vec![DuctRun {
            guid: "d1".into(),
            kind: "duct".into(),
            system: "supply".into(),
            shape: "rect".into(),
            w: 600.0,
            h: 400.0,
            flex: false,
        }];
        let mut layouts = BTreeMap::new();
        layouts.insert(
            "d1".to_string(),
            vec![LayoutPart::segment([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]), LayoutPart::segment([4000.0, 0.0, 0.0], [5000.0, 0.0, 0.0])],
        );
        let d = duct_cut_list(&runs, &layouts, 1500.0);
        assert_eq!(d.len(), 2);
        assert_eq!(
            (d[0].system.as_str(), d[0].shape.as_str(), d[0].flex, d[0].w, d[0].h, d[0].length, d[0].qty),
            ("supply", "rect", false, 600.0, 400.0, 1500.0, 2.0)
        );
        assert_eq!((d[1].length, d[1].qty), (1000.0, 2.0));
        assert_eq!(csv_of(&[vec!["a,b".into(), "=1".into()]]), "\"a,b\",'=1\r\n");
    }
    #[test]
    fn spool_sheet_and_sheets_for_as_the_js() {
        use crate::draw::editor::Editor;
        use crate::draw::writer::W;
        use crate::mep_model::{read_runs, section_of};
        use crate::mep_write::{WriteCtx, add_valve, place_run_in, plan_layout, plan_run, spool_parts, spool_run};
        use serde_json::json;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        // a steel hw 2" run 13 m with an elbow at 6000 and a gate valve at 2000, spooled at 6 m, line L01
        let pr = place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "pipe", "system": "hw", "mat": "steel", "cls": "40", "size": "2", "shape": "round",
                "points": [[0, 0, 0], [6000, 0, 0], [6000, 7000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null],
                "spoolMax": 6000, "line": "L01", "fieldWelds": []}),
            None,
            None,
        )
        .unwrap();
        add_valve(&mut w, &mut ctx, &pr.guid, 2000.0, "gate", None, None, None, None).unwrap();
        let sheets = sheets_for(&mut w, None, None, None).unwrap();
        assert!(sheets.len() >= 2, "{}", sheets.len());
        for (i, sh) in sheets.iter().enumerate() {
            assert_eq!(sh.id, format!("HW-L01-S{:02}", i + 1));
            assert_eq!((sh.size_label.as_str(), sh.sch.as_str(), sh.system.as_str()), ("2\"", "40", "hw"));
            assert_eq!(sh.bom[0].item, "pipe");
            assert_eq!((sh.bom[0].size.as_str(), sh.bom[0].sch.as_str()), ("2\"", "40"));
            // cuts numbered in order, each with a pipe line carrying its number; the pipe BOM length is the cut sum
            let mut sum = 0.0;
            for (k, c) in sh.cuts.iter().enumerate() {
                assert_eq!(c.n, (k + 1) as f64);
                assert!(c.length > 0.0);
                sum += c.length;
            }
            assert!((sh.bom[0].qty - sum).abs() < 1e-9);
            let kgm = crate::pipe_tables::steel_weight_kg_m(2.375 * 25.4, 0.154 * 25.4);
            assert!((sh.bom[0].kg.unwrap() - kgm * sum / 1000.0).abs() < 1e-9);
            assert_eq!(sh.lines.iter().filter(|l| l.kind == "pipe" && l.n.is_some()).count(), sh.cuts.len());
            assert!(sh.length > 0.0);
        }
        // across the sheets: the elbow (an arc of 9 points, 90° in the BOM) and the gate valve
        let arc_pts: usize = sheets.iter().flat_map(|s| s.lines.iter()).filter(|l| l.kind == "bend").map(|l| l.pts.len()).sum();
        assert_eq!(arc_pts, 9);
        let bom_items: Vec<&crate::mep_spool_sheet::SheetBom> =
            sheets.iter().flat_map(|s| s.bom.iter()).filter(|b| b.item != "pipe").collect();
        let bend = bom_items.iter().find(|b| b.item == "bend").unwrap();
        assert_eq!((bend.size.as_str(), bend.angle, bend.qty, bend.generic), ("2\"", Some(90.0), 1.0, false));
        let valve = bom_items.iter().find(|b| b.item == "valve").unwrap();
        assert_eq!((valve.size.as_str(), valve.valve.as_deref(), valve.qty, valve.generic), ("2\"", Some("gate"), 1.0, true));
        // field welds at the spool boundaries (both sides), each named FW1..; the run's open ends are none
        let field: usize = sheets.iter().map(|s| s.welds.iter().filter(|w| w.kind == "field").count()).sum();
        assert_eq!(field, 2 * (sheets.len() - 1));
        assert!(sheets[0].welds.iter().any(|w| w.kind == "field" && w.n == "FW1"));
        assert!(sheets[1].welds.iter().any(|w| w.kind == "field" && w.n == "FW1"));
        // spool_sheet on its own gives the same sheet; an unknown id gives none; `only` limits the runs
        let runs = read_runs(&mut w).unwrap();
        let r = runs.iter().find(|r| r.guid == pr.guid).unwrap().clone();
        let sec = section_of(&r, None).unwrap();
        let mut prs = vec![plan_run(&r, None)];
        let l = plan_layout(&mut prs).unwrap();
        let parts = l.runs.iter().find(|(g, _)| *g == r.guid).unwrap().1.clone();
        let sps = assign_spools(&spool_run(&r), &spool_parts(&parts), &prs[0].breaks);
        assert_eq!(sps.len(), sheets.len());
        assert_eq!(spool_sheet(&r, &sec, &parts, &sps, &sps[0].id, None).unwrap(), sheets[0]);
        assert!(spool_sheet(&r, &sec, &parts, &sps, "nope", None).is_none());
        assert!(sheets_for(&mut w, Some(&["other-guid".to_string()]), None, None).unwrap().is_empty());
        assert_eq!(sheets_for(&mut w, Some(&[pr.guid.clone()]), None, None).unwrap(), sheets);
        // the sheets go straight into the PDF and CSV of the spool sheet module
        let l_mm = |mm: f64| format!("{} mm", crate::js::num_str(round(mm)));
        let words = |k: &str, _f: &[(&str, &str)]| k.to_string();
        let pdf = crate::mep_spool_sheet::spool_pdf(&sheets, &l_mm, &words, "letter", "Project", "2026-12-20");
        assert!(pdf.bytes.starts_with(b"%PDF-1.4\n"));
        assert_eq!(pdf.missing, 0);
        let rows = crate::mep_spool_sheet::spool_csv_rows(&sheets, &|mm: f64| crate::js::num_str(round(mm)), &words);
        assert!(rows.len() > 1);
    }
    #[test]
    fn duct_cut_list_of_reads_the_models_ducts() {
        use crate::draw::editor::Editor;
        use crate::draw::writer::W;
        use crate::mep_write::{WriteCtx, place_run_in};
        use serde_json::json;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        // a 3 m rect supply duct 400×200: two 1500 mm pieces at the default stock length
        place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "duct", "system": "supply", "shape": "rect", "w": 400, "h": 200,
                "points": [[0, 0, 0], [3000, 0, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            None,
            None,
        )
        .unwrap();
        // a 3 m flexible round duct 250: not cut into rigid pieces (one length of 3000)
        place_run_in(
            &mut w,
            &mut ctx,
            &json!({"kind": "duct", "system": "supply", "shape": "round", "w": 250, "h": 250, "flex": true,
                "points": [[0, 3000, 0], [3000, 3000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]}),
            None,
            None,
        )
        .unwrap();
        let rows = duct_cut_list_of(&mut w, None, None, None).unwrap();
        let rig = rows.iter().find(|r| !r.flex).unwrap();
        assert_eq!(
            (rig.system.as_str(), rig.shape.as_str(), rig.w, rig.h, rig.length, rig.qty),
            ("supply", "rect", 400.0, 200.0, 1500.0, 2.0)
        );
        let flex = rows.iter().find(|r| r.flex).unwrap();
        assert_eq!((flex.shape.as_str(), flex.w, flex.h, flex.length, flex.qty), ("round", 250.0, 250.0, 3000.0, 1.0));
        // a shorter stock length recuts the rigid duct; the flexible one stays one length
        let rows = duct_cut_list_of(&mut w, Some(1000.0), None, None).unwrap();
        let rig = rows.iter().find(|r| !r.flex).unwrap();
        assert_eq!((rig.length, rig.qty), (1000.0, 3.0));
        assert_eq!(rows.iter().find(|r| r.flex).unwrap().qty, 1.0);
    }
}
