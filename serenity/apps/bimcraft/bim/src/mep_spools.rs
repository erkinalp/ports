//! mep/spools.js — steel pipe spools (0.7 LC.9 item 5; the JavaScript 0.14.0 `app/mep/spools.js`). No DOM.
//! Only steel butt-weld pipe is cut into spools; SpoolMaxMm > 0 turns spooling on. This module is the planning half:
//! part spans along the run, cuts and breaks (field welds + spool maximum), spool ids (SYSTEM-LINE-Snn) and the duct
//! cut list. The model pset/sheet reading and the spool sheet wait on the model writer.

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
}
