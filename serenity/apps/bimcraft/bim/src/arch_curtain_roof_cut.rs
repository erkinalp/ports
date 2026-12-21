//! curtain-roof-cut.js — MW.494 lane 1: a curtain system cut by a roof's underside along its line (the JavaScript
//! 0.14.0 `app/curtain-roof-cut.js`). Pure: no DOM, no IFC.
//!
//! The system is the layout `curtain/layout.js` makes (u along the line, v up, mm) for a drawn (rectangular, grid)
//! system. The roof is `top`, the underside as a height v above the system's base along u: a function u → v | None
//! (None: no roof above, no cut), which the caller builds from the wall attach's roof reader (`wall-shape.js`
//! attachedTop), never a second roof reader.
//!
//!   top_line(under, uMin, uMax, vMax, breaks) → [[u, v]…]   the underside as a polyline, kinks found by bisection (a
//!                                                           ridge inside one pane is found to under 1 mm)
//!   cut_curtain(L, top, sliver=50) → CutResult | Error:
//!     panes: [{ i, j, poly (the glass cut by the line), area, perimeter, from }]
//!     uprights: mullions that run up, stopped at the line (cut: shortened)
//!     horizontals: mullions along the system, kept, cut where crossed, dropped when wholly above
//!     heads: one member along each stretch of the line that lies below the top of the system
//!     dropped: { panes, mullions } counts left out (wholly above the line, or joined away)
//!     totals: { panes, area, mullions, mullionLength, heads, headLength }
//!   SLIVER_MM = 50: a pane cut down to under 50 mm in either direction joins its neighbour.
//!   A refusal: `Error("notrect")` when a pane is not an axis-aligned rectangle; `Error("noroof")` with no top line.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]

use serde_json::Value as J;

use crate::js::{jn, round};

pub const SLIVER_MM: f64 = 50.0;
const EPS: f64 = 1e-6;
const BIG: f64 = 1e6;

fn area(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = p.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n)) else { continue };
        s += a[0] * b[1] - b[0] * a[1];
    }
    s / 2.0
}

fn perim(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    let mut s = 0.0;
    for i in 0..n {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n)) else { continue };
        s += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    s
}

/// A rectangle in the system's (u, v) plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
}

fn bbox(p: &[[f64; 2]]) -> Rect {
    let mut u0 = f64::INFINITY;
    let mut u1 = f64::NEG_INFINITY;
    let mut v0 = f64::INFINITY;
    let mut v1 = f64::NEG_INFINITY;
    for q in p {
        u0 = u0.min(q[0]);
        u1 = u1.max(q[0]);
        v0 = v0.min(q[1]);
        v1 = v1.max(q[1]);
    }
    Rect { u0, u1, v0, v1 }
}

fn is_rect(p: &[[f64; 2]]) -> bool {
    if p.len() != 4 {
        return false;
    }
    let b = bbox(p);
    (area(p).abs() - (b.u1 - b.u0) * (b.v1 - b.v0)).abs() < 1e-3
}

/// A height function of the roof's underside along u (`None` = no roof above).
pub type Under<'a> = &'a dyn Fn(f64) -> Option<f64>;

fn sub_div(f: &dyn Fn(f64) -> f64, pts: &mut Vec<[f64; 2]>, a: f64, fa: f64, b: f64, fb: f64, depth: usize) {
    let m = (a + b) / 2.0;
    let fm = f(m);
    if depth < 24 && (fm - (fa + fb) / 2.0).abs() > 0.25 {
        sub_div(f, pts, a, fa, m, fm, depth + 1);
        pts.push([m, fm]);
        sub_div(f, pts, m, fm, b, fb, depth + 1);
    } else if depth < 24 && b - a > 1e-3 && (fm - (fa + fb) / 2.0).abs() > 1e-9 {
        sub_div(f, pts, a, fa, m, fm, depth + 1);
        pts.push([m, fm]);
        sub_div(f, pts, m, fm, b, fb, depth + 1);
    }
}

/// `topLine(under, uMin, uMax, vMax, breaks)`: the roof underside as a polyline in the system's (u, v), kinks by
/// bisection; collinear points dropped (0.05 mm tolerance over the stretch).
pub fn top_line(under: Under<'_>, u_min: f64, u_max: f64, v_max: f64, breaks: &[f64]) -> Vec<[f64; 2]> {
    let f = |u: f64| -> f64 {
        match under(u) {
            Some(z) if z.is_finite() => z,
            _ => v_max + BIG,
        }
    };
    let mut us: Vec<f64> = vec![u_min, u_max];
    for &b in breaks {
        if b > u_min && b < u_max && !us.iter().any(|x| *x == b) {
            us.push(b);
        }
    }
    us.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let mut prev = [us[0], f(us[0])];
    pts.push(prev);
    for k in 1..us.len() {
        let cur = [us[k], f(us[k])];
        let n = (1.0f64).max(((cur[0] - prev[0]) / 250.0).ceil());
        let n = if n.is_finite() && n >= 1.0 { n as usize } else { 1 };
        let mut a = prev;
        for s in 1..=n {
            let b = if s == n {
                cur
            } else {
                let u = prev[0] + (cur[0] - prev[0]) * s as f64 / n as f64;
                [u, f(u)]
            };
            sub_div(&f, &mut pts, a[0], a[1], b[0], b[1], 0);
            pts.push(b);
            a = b;
        }
        prev = cur;
    }
    let mut out: Vec<[f64; 2]> = Vec::new();
    for p in pts {
        if let Some(last) = out.last() {
            if (last[0] - p[0]).abs() < 1e-9 {
                continue;
            }
        }
        while out.len() >= 2 {
            let (Some(a), Some(b)) = (out.get(out.len() - 2), out.get(out.len() - 1)) else { break };
            let lhs = (b[1] - a[1]) * (p[0] - b[0]) - (p[1] - b[1]) * (b[0] - a[0]);
            if lhs.abs() <= 0.05 * (p[0] - a[0]) {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

fn z_at(top: &[[f64; 2]], u: f64) -> f64 {
    let Some(first) = top.first() else { return f64::NAN };
    if u <= first[0] {
        return first[1];
    }
    for k in 1..top.len() {
        let (Some(prev), Some(cur)) = (top.get(k - 1), top.get(k)) else { continue };
        if u <= cur[0] {
            let (a, fa) = (prev[0], prev[1]);
            let (b, fb) = (cur[0], cur[1]);
            return if b - a < EPS { fb } else { fa + (fb - fa) * (u - a) / (b - a) };
        }
    }
    top.last().map_or(f64::NAN, |p| p[1])
}

fn fixed6(x: f64) -> f64 {
    round(x * 1e6) / 1e6
}

/// The u values in (u0, u1) where the line turns or crosses height v.
fn stops(top: &[[f64; 2]], u0: f64, u1: f64, vs: &[f64]) -> Vec<f64> {
    let mut set: Vec<f64> = vec![u0, u1];
    for p in top {
        if p[0] > u0 + EPS && p[0] < u1 - EPS {
            set.push(p[0]);
        }
    }
    for k in 1..top.len() {
        let (Some(prev), Some(cur)) = (top.get(k - 1), top.get(k)) else { continue };
        let (a, fa) = (prev[0], prev[1]);
        let (b, fb) = (cur[0], cur[1]);
        for &v in vs {
            if (fa - v) * (fb - v) < 0.0 {
                let u = a + (v - fa) * (b - a) / (fb - fa);
                if u > u0 + EPS && u < u1 - EPS {
                    set.push(u);
                }
            }
        }
    }
    let mut rounded: Vec<f64> = Vec::new();
    for x in set {
        let v = fixed6(x);
        if !rounded.iter().any(|y| *y == v) {
            rounded.push(v);
        }
    }
    rounded.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    rounded
}

/// Runs of [u0, u1] where the line is above v.
fn above_runs(top: &[[f64; 2]], u0: f64, u1: f64, v: f64) -> Vec<[f64; 2]> {
    let s = stops(top, u0, u1, &[v]);
    let mut runs: Vec<[f64; 2]> = Vec::new();
    for k in 0..s.len().saturating_sub(1) {
        if z_at(top, (s[k] + s[k + 1]) / 2.0) > v + EPS {
            if let Some(last) = runs.last_mut() {
                if (last[1] - s[k]).abs() < 1e-5 {
                    last[1] = s[k + 1];
                    continue;
                }
            }
            runs.push([s[k], s[k + 1]]);
        }
    }
    runs
}

/// A rectangle [u0,u1] × [v0,v1] cut by the line: polygons (one per run where the line is above v0).
fn cut_rect(top: &[[f64; 2]], u0: f64, u1: f64, v0: f64, v1: f64) -> Vec<Vec<[f64; 2]>> {
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    for [a, b] in above_runs(top, u0, u1, v0) {
        let s = stops(top, a, b, &[v1]);
        let mut up: Vec<[f64; 2]> = s.iter().map(|&u| [u, v1.min(z_at(top, u))]).collect();
        up.reverse();
        let mut poly: Vec<[f64; 2]> = vec![[a, v0], [b, v0]];
        poly.extend(up);
        let n0 = poly.len();
        let mut filtered: Vec<[f64; 2]> = Vec::new();
        for i in 0..n0 {
            let (Some(p), Some(q)) = (poly.get(i), poly.get((i + 1) % n0)) else { continue };
            if (p[0] - q[0]).hypot(p[1] - q[1]) > 1e-7 {
                filtered.push(*p);
            }
        }
        let n1 = filtered.len();
        let mut keep: Vec<[f64; 2]> = Vec::new();
        for i in 0..n1 {
            let (Some(p), Some(a1), Some(b1)) = (filtered.get(i), filtered.get((i + n1 - 1) % n1), filtered.get((i + 1) % n1)) else {
                continue;
            };
            let v = (p[0] - a1[0]) * (b1[1] - p[1]) - (p[1] - a1[1]) * (b1[0] - p[0]);
            if v.abs() > 1e-6 {
                keep.push(*p);
            }
        }
        if keep.len() >= 3 && area(&keep).abs() > 1e-6 {
            out.push(keep);
        }
    }
    out
}

/// [a, b] less the intervals in cuts → pieces.
fn subtract(a: f64, b: f64, cuts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut parts: Vec<[f64; 2]> = vec![[a, b]];
    for [c0, c1] in cuts {
        let mut next: Vec<[f64; 2]> = Vec::new();
        for [x, y] in parts {
            if *c1 <= x + EPS || *c0 >= y - EPS {
                next.push([x, y]);
            } else {
                if *c0 > x + EPS {
                    next.push([x, *c0]);
                }
                if *c1 < y - EPS {
                    next.push([*c1, y]);
                }
            }
        }
        parts = next;
    }
    parts
}

/// One panel of the curtain layout: its i, j indices, glass outline and cell outline in (u, v) mm.
#[derive(Debug, Clone, Default)]
pub struct Panel {
    pub i: i64,
    pub j: i64,
    pub glass: Vec<[f64; 2]>,
    pub cell: Vec<[f64; 2]>,
}

/// One mullion of the layout.
#[derive(Debug, Clone, Default)]
pub struct Mullion {
    /// "frame", "border", "bottom" or another kind
    pub kind: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub length: f64,
}

/// The system's extents.
#[derive(Debug, Clone, Copy, Default)]
pub struct Totals {
    pub v_max: f64,
    pub u_min: f64,
    pub u_max: f64,
    pub v_min: f64,
}

/// The curtain layout the roof cut works on (curtain/layout.js): totals, panels and mullions.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub totals: Totals,
    pub panels: Vec<Panel>,
    pub mullions: Vec<Mullion>,
}

/// A glass pane after the cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Pane {
    pub i: i64,
    pub j: i64,
    pub poly: Vec<[f64; 2]>,
    pub area: f64,
    pub perimeter: f64,
    pub from: Vec<String>,
}

/// A mullion (or border) after the cut: `cut` when shortened or split.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    pub kind: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub length: f64,
    pub cut: bool,
}

/// A head member along the roof line.
#[derive(Debug, Clone, PartialEq)]
pub struct Head {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub length: f64,
}

/// Counts left out (wholly above the line, or joined away).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dropped {
    pub panes: usize,
    pub mullions: usize,
}

/// The cut's totals.
#[derive(Debug, Clone, PartialEq)]
pub struct CutTotals {
    pub panes: usize,
    pub area: f64,
    pub mullions: usize,
    pub mullion_length: f64,
    pub heads: usize,
    pub head_length: f64,
}

/// The result of `cut_curtain`.
#[derive(Debug, Clone, PartialEq)]
pub struct CutResult {
    pub panes: Vec<Pane>,
    pub uprights: Vec<Member>,
    pub horizontals: Vec<Member>,
    pub heads: Vec<Head>,
    pub dropped: Dropped,
    pub totals: CutTotals,
}

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { jn(x) }
}

fn pts_json(p: &[[f64; 2]]) -> J {
    J::Array(p.iter().map(|q| J::Array(vec![jnum(q[0]), jnum(q[1])])).collect())
}

fn member_json(m: &Member) -> J {
    let mut o = serde_json::Map::new();
    o.insert("kind".into(), J::String(m.kind.clone()));
    o.insert("a".into(), J::Array(vec![jnum(m.a[0]), jnum(m.a[1])]));
    o.insert("b".into(), J::Array(vec![jnum(m.b[0]), jnum(m.b[1])]));
    o.insert("length".into(), jnum(m.length));
    o.insert("cut".into(), J::Bool(m.cut));
    J::Object(o)
}

impl CutResult {
    /// The JS shape of the cut result.
    pub fn to_json(&self) -> J {
        serde_json::json!({
            "panes": self.panes.iter().map(|p| serde_json::json!({
                "i": p.i, "j": p.j, "poly": pts_json(&p.poly), "area": jnum(p.area),
                "perimeter": jnum(p.perimeter), "from": p.from
            })).collect::<Vec<_>>(),
            "uprights": self.uprights.iter().map(member_json).collect::<Vec<_>>(),
            "horizontals": self.horizontals.iter().map(member_json).collect::<Vec<_>>(),
            "heads": self.heads.iter().map(|h| serde_json::json!({
                "a": [jnum(h.a[0]), jnum(h.a[1])], "b": [jnum(h.b[0]), jnum(h.b[1])], "length": jnum(h.length)
            })).collect::<Vec<_>>(),
            "dropped": {"panes": self.dropped.panes, "mullions": self.dropped.mullions},
            "totals": {
                "panes": self.totals.panes, "area": jnum(self.totals.area),
                "mullions": self.totals.mullions, "mullionLength": jnum(self.totals.mullion_length),
                "heads": self.totals.heads, "headLength": jnum(self.totals.head_length)
            }
        })
    }
}

/// The outcome of `cut_curtain`: a refusal or the cut.
#[derive(Debug, Clone, PartialEq)]
pub enum CurtainCut {
    Error(&'static str),
    Cut(CutResult),
}

#[derive(Clone)]
struct Item {
    i: i64,
    j: i64,
    glass: Rect,
    from: Vec<String>,
}

struct Piece {
    poly: Vec<[f64; 2]>,
    b: Rect,
}

fn pieces_of(top: &[[f64; 2]], it: &Item) -> Vec<Piece> {
    cut_rect(top, it.glass.u0, it.glass.u1, it.glass.v0, it.glass.v1)
        .into_iter()
        .map(|poly| {
            let b = bbox(&poly);
            Piece { poly, b }
        })
        .collect()
}

/// `cutCurtain(L, top, { sliver })`: cut the curtain's panes, mullions and border at the roof line, join slivers to
/// a neighbour, and add one head member per stretch of the line below the system's top.
pub fn cut_curtain(l: &Layout, top_in: &[[f64; 2]], sliver: f64) -> CurtainCut {
    if top_in.is_empty() {
        return CurtainCut::Error("noroof");
    }
    let mut top: Vec<[f64; 2]> = top_in.to_vec();
    if top.len() == 1 {
        if let Some(first) = top.first().copied() {
            top.push([first[0] + 1.0, first[1]]);
        }
    }
    let t = l.totals;
    let (v_max, u_min, u_max, v_min) = (t.v_max, t.u_min, t.u_max, t.v_min);
    let mut by: Vec<Item> = Vec::new();
    for p in &l.panels {
        if !is_rect(&p.glass) || !is_rect(&p.cell) {
            return CurtainCut::Error("notrect");
        }
        let key = format!("{},{}", p.i, p.j);
        let _cell = bbox(&p.cell);
        if !is_rect(&p.cell) {
            return CurtainCut::Error("notrect");
        }
        by.push(Item { i: p.i, j: p.j, glass: bbox(&p.glass), from: vec![key] });
    }
    let mut drop_u: Vec<(f64, f64, f64)> = Vec::new();
    let mut drop_v: Vec<(f64, f64, f64)> = Vec::new();
    let small = |it: &Item| -> bool {
        let ps = pieces_of(&top, it);
        if ps.is_empty() {
            return false;
        }
        ps.iter().all(|q| q.b.u1 - q.b.u0 < sliver || q.b.v1 - q.b.v0 < sliver)
    };
    let mut work = true;
    let mut guard = 0;
    while work && guard < 200 {
        guard += 1;
        work = false;
        let mut it_idx = 0;
        while it_idx < by.len() {
            if !small(&by[it_idx]) {
                it_idx += 1;
                continue;
            }
            let it = by[it_idx].clone();
            let mut nb: Vec<usize> = Vec::new();
            for (oi, o) in by.iter().enumerate() {
                if oi == it_idx {
                    continue;
                }
                let same_row = o.j == it.j
                    && (o.i - it.i).abs() == 1
                    && (o.glass.v0 - it.glass.v0).abs() < 1.0
                    && (o.glass.v1 - it.glass.v1).abs() < 1.0;
                let same_col = o.i == it.i
                    && (o.j - it.j).abs() == 1
                    && (o.glass.u0 - it.glass.u0).abs() < 1.0
                    && (o.glass.u1 - it.glass.u1).abs() < 1.0;
                if same_row || same_col {
                    nb.push(oi);
                }
            }
            if nb.is_empty() {
                it_idx += 1;
                continue;
            }
            let room =
                |oi: usize| -> f64 { by.get(oi).map(|o| pieces_of(&top, o).iter().map(|q| area(&q.poly).abs()).sum()).unwrap_or(0.0) };
            nb.sort_by(|a, b| room(*b).partial_cmp(&room(*a)).unwrap_or(std::cmp::Ordering::Equal));
            let oi = nb[0];
            let o = by[oi].clone();
            let horiz = o.j == it.j;
            let g = Rect {
                u0: it.glass.u0.min(o.glass.u0),
                u1: it.glass.u1.max(o.glass.u1),
                v0: it.glass.v0.min(o.glass.v0),
                v1: it.glass.v1.max(o.glass.v1),
            };
            if horiz {
                let at = if it.i < o.i { (it.glass.u1 + o.glass.u0) / 2.0 } else { (o.glass.u1 + it.glass.u0) / 2.0 };
                drop_u.push((at, g.v0, g.v1));
            } else {
                let at = if it.j < o.j { (it.glass.v1 + o.glass.v0) / 2.0 } else { (o.glass.v1 + it.glass.v0) / 2.0 };
                drop_v.push((at, g.u0, g.u1));
            }
            if let Some(slot) = by.get_mut(oi) {
                slot.glass = g;
                slot.from.extend(it.from.iter().cloned());
            }
            by.remove(it_idx);
            work = true;
            break;
        }
        if work {
            continue;
        }
    }
    let mut dropped = Dropped::default();
    let mut panes: Vec<Pane> = Vec::new();
    for it in &by {
        let ps = pieces_of(&top, it);
        if ps.is_empty() {
            dropped.panes += it.from.len();
            continue;
        }
        for q in ps {
            panes.push(Pane {
                i: it.i,
                j: it.j,
                poly: q.poly.clone(),
                area: area(&q.poly).abs(),
                perimeter: perim(&q.poly),
                from: it.from.clone(),
            });
        }
        dropped.panes += it.from.len() - 1;
    }
    let mut uprights: Vec<Member> = Vec::new();
    let mut horizontals: Vec<Member> = Vec::new();
    for m in &l.mullions {
        let vertical = (m.a[0] - m.b[0]).abs() < EPS;
        let horizontal = (m.a[1] - m.b[1]).abs() < EPS;
        if !vertical && !horizontal {
            horizontals.push(Member { kind: m.kind.clone(), a: m.a, b: m.b, length: m.length, cut: false });
            continue;
        }
        if vertical {
            let u = m.a[0];
            let (v0, v1) = (m.a[1].min(m.b[1]), m.a[1].max(m.b[1]));
            let z = z_at(&top, u);
            let parts: Vec<[f64; 2]> = vec![[v0, v1.min(z)]];
            let old_nonempty = !parts.is_empty();
            let [a0, a1] = parts.first().copied().unwrap_or([0.0, 0.0]);
            let cuts: Vec<[f64; 2]> = drop_u.iter().filter(|(at, _, _)| (*at - u).abs() < 1.0).map(|(_, a, b)| [*a, *b]).collect();
            let mut np = subtract(a0, a1, &cuts);
            if !old_nonempty {
                np.clear();
            }
            let np: Vec<[f64; 2]> = np.into_iter().filter(|p| p[1] - p[0] > EPS).collect();
            if np.is_empty() {
                dropped.mullions += 1;
                continue;
            }
            for [x, y] in np {
                uprights.push(Member { kind: m.kind.clone(), a: [u, x], b: [u, y], length: y - x, cut: y < v1 - EPS || x > v0 + EPS });
            }
        } else {
            let v = m.a[1];
            let (u0, u1) = (m.a[0].min(m.b[0]), m.a[0].max(m.b[0]));
            if m.kind == "border" && (v - v_max).abs() < 1e-3 && v > v_min + EPS {
                // the top border: kept where the line is at or above it; elsewhere the head takes over
                let s = stops(&top, u0, u1, &[v]);
                let mut flat: Vec<[f64; 2]> = Vec::new();
                for k in 0..s.len().saturating_sub(1) {
                    if z_at(&top, (s[k] + s[k + 1]) / 2.0) >= v - 1e-3 {
                        if let Some(last) = flat.last_mut() {
                            if (last[1] - s[k]).abs() < 1e-5 {
                                last[1] = s[k + 1];
                                continue;
                            }
                        }
                        flat.push([s[k], s[k + 1]]);
                    }
                }
                if flat.is_empty() {
                    dropped.mullions += 1;
                }
                for [x, y] in flat {
                    horizontals.push(Member {
                        kind: "border".to_string(),
                        a: [x, v],
                        b: [y, v],
                        length: y - x,
                        cut: x > u0 + EPS || y < u1 - EPS,
                    });
                }
                continue;
            }
            let runs: Vec<[f64; 2]> = above_runs(&top, u0, u1, v).into_iter().filter(|p| p[1] - p[0] > EPS).collect();
            let cuts: Vec<[f64; 2]> = drop_v.iter().filter(|(at, _, _)| (*at - v).abs() < 1.0).map(|(_, a, b)| [*a, *b]).collect();
            let mut out_runs: Vec<[f64; 2]> = Vec::new();
            for [x, y] in runs {
                out_runs.extend(subtract(x, y, &cuts));
            }
            if out_runs.is_empty() {
                dropped.mullions += 1;
                continue;
            }
            for [x, y] in out_runs {
                horizontals.push(Member { kind: m.kind.clone(), a: [x, v], b: [y, v], length: y - x, cut: x > u0 + EPS || y < u1 - EPS });
            }
        }
    }
    // the head member: one along each stretch of the line below the top of the system
    let mut heads: Vec<Head> = Vec::new();
    for k in 1..top.len() {
        let (Some(prev), Some(cur)) = (top.get(k - 1), top.get(k)) else { continue };
        let ua = prev[0].max(u_min);
        let ub = cur[0].min(u_max);
        if ub - ua < EPS {
            continue;
        }
        let zl = z_at(&top, ua);
        let zr = z_at(&top, ub);
        let mini: Vec<[f64; 2]> = vec![[ua, zl], [ub, zr]];
        let s = stops(&mini, ua, ub, &[v_max]);
        for q in 0..s.len().saturating_sub(1) {
            let x = s[q];
            let y = s[q + 1];
            let zx = v_max.min(z_at(&top, x));
            let zy = v_max.min(z_at(&top, y));
            if z_at(&top, (x + y) / 2.0) >= v_max - 1e-3 || (zx.min(zy) < v_min - EPS && zx.max(zy) < v_min) {
                continue;
            }
            heads.push(Head { a: [x, zx], b: [y, zy], length: (y - x).hypot(zy - zx) });
        }
    }
    let sum_l = |v: &[Member]| -> f64 { v.iter().map(|m| m.length).sum() };
    let totals = CutTotals {
        panes: panes.len(),
        area: panes.iter().map(|p| p.area).sum(),
        mullions: uprights.len() + horizontals.len(),
        mullion_length: sum_l(&uprights) + sum_l(&horizontals),
        heads: heads.len(),
        head_length: heads.iter().map(|h| h.length).sum(),
    };
    CurtainCut::Cut(CutResult { panes, uprights, horizontals, heads, dropped, totals })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        let mut panels = Vec::new();
        for jj in 1..=2 {
            for i in 0..2 {
                let x0 = i as f64 * 1000.0;
                let x1 = x0 + 1000.0;
                let y0 = (jj - 1) as f64 * 1200.0;
                let y1 = y0 + 1200.0;
                panels.push(Panel {
                    i,
                    j: jj,
                    glass: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                    cell: vec![[x0, y0 - 100.0], [x1, y0 - 100.0], [x1, y1], [x0, y1]],
                });
            }
        }
        let mut mullions = Vec::new();
        for u in [0.0, 1000.0, 2000.0] {
            mullions.push(Mullion { kind: "frame".into(), a: [u, 0.0], b: [u, 2400.0], length: 2400.0 });
        }
        for (v, k) in [(0.0, "bottom"), (1200.0, "frame"), (2400.0, "border")] {
            mullions.push(Mullion { kind: k.into(), a: [0.0, v], b: [2000.0, v], length: 2000.0 });
        }
        Layout { totals: Totals { v_max: 2400.0, u_min: 0.0, u_max: 2000.0, v_min: 0.0 }, panels, mullions }
    }

    fn cut(l: &Layout, top: &[[f64; 2]], sliver: f64) -> CutResult {
        match cut_curtain(l, top, sliver) {
            CurtainCut::Cut(c) => c,
            CurtainCut::Error(e) => panic!("unexpected error {e}"),
        }
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn curtain_roof_top_line_and_cut() {
        // Node oracle values from app/curtain-roof-cut.js (2026-12-20).
        let under = |u: f64| Some(2200.0 - (u - 1000.0).abs() * 0.8);
        let top = top_line(&under, 0.0, 2000.0, 2400.0, &[500.0, 1000.0]);
        assert_eq!(top, vec![[0.0, 1400.0], [1000.0, 2200.0], [2000.0, 1400.0]]);
        let flat = top_line(&|_: f64| Some(1800.0), 0.0, 2000.0, 2400.0, &[]);
        assert_eq!(flat, vec![[0.0, 1800.0], [2000.0, 1800.0]]);
        // no roof above: vMax + 1e6
        let none = top_line(&|_: f64| None, 0.0, 1000.0, 2400.0, &[]);
        assert_eq!(none, vec![[0.0, 1002400.0], [1000.0, 1002400.0]]);

        let l = layout();
        let res = cut(&l, &top, SLIVER_MM);
        assert_eq!(res.panes.len(), 4);
        assert_eq!(res.panes[0].poly, vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 1200.0], [0.0, 1200.0]]);
        assert_eq!((res.panes[0].area, res.panes[0].perimeter, res.panes[0].from.clone()), (1200000.0, 4400.0, vec!["0,1".to_string()]));
        assert_eq!(res.panes[2].poly, vec![[0.0, 1200.0], [1000.0, 1200.0], [1000.0, 2200.0], [0.0, 1400.0]]);
        assert_eq!(res.panes[2].area, 600000.0);
        assert!(approx(res.panes[2].perimeter, 3480.6248474865697));
        assert_eq!(res.uprights.len(), 3);
        assert_eq!(
            (res.uprights[0].a, res.uprights[0].b, res.uprights[0].length, res.uprights[0].cut),
            ([0.0, 0.0], [0.0, 1400.0], 1400.0, true)
        );
        assert_eq!((res.uprights[1].a, res.uprights[1].b), ([1000.0, 0.0], [1000.0, 2200.0]));
        assert_eq!(res.horizontals.len(), 2);
        assert_eq!(
            (res.horizontals[0].kind.as_str(), res.horizontals[0].a, res.horizontals[0].b, res.horizontals[0].cut),
            ("bottom", [0.0, 0.0], [2000.0, 0.0], false)
        );
        assert_eq!(res.horizontals[1].kind, "frame");
        assert_eq!(res.heads.len(), 2);
        assert!(approx(res.heads[0].length, 1280.6248474865697));
        assert_eq!(res.dropped.panes, 0);
        assert_eq!(res.dropped.mullions, 1);
        assert_eq!((res.totals.panes, res.totals.area, res.totals.mullions, res.totals.mullion_length), (4, 3600000.0, 5, 9000.0));
        assert_eq!((res.totals.heads, res.totals.head_length), (2, 2561.2496949731394));
        // the totals JSON shape
        let js = res.to_json();
        assert_eq!(js["totals"]["panes"], 4);
        assert_eq!(js["panes"][0]["i"], 0);

        // flat roof above the system: all panes cut flat, the top border dropped, one head.
        let res2 = cut(&l, &flat, SLIVER_MM);
        assert_eq!(res2.totals.panes, 4);
        assert_eq!(res2.totals.area, 3600000.0);
        assert_eq!(res2.totals.mullions, 5);
        assert_eq!(res2.totals.mullion_length, 9400.0);
        assert_eq!(res2.dropped.mullions, 1);
        assert_eq!(res2.heads, vec![Head { a: [0.0, 1800.0], b: [2000.0, 1800.0], length: 2000.0 }]);
        assert_eq!(res2.horizontals.len(), 2);

        // roof at 1300: no sliver, top row 100 mm.
        let top3 = top_line(&|_: f64| Some(1300.0), 0.0, 2000.0, 2400.0, &[]);
        let res3 = cut(&l, &top3, SLIVER_MM);
        assert_eq!(res3.totals.panes, 4);
        assert_eq!(res3.totals.area, 2600000.0);
        assert_eq!(res3.totals.mullion_length, 7900.0);
        assert_eq!(res3.heads.len(), 1);
        assert_eq!((res3.uprights[0].a, res3.uprights[0].b), ([0.0, 0.0], [0.0, 1300.0]));

        // roof at 1240 with sliver 50: the 40 mm top row joins the pane below (from lists both), the horizontal
        // mullion between them is dropped from the upright/horizontal stretches; sliver 10 keeps them separate.
        let top4 = top_line(&|_: f64| Some(1240.0), 0.0, 2000.0, 2400.0, &[]);
        let r50 = cut(&l, &top4, 50.0);
        assert_eq!(r50.panes.len(), 2);
        assert_eq!(r50.panes[0].area, 1240000.0);
        assert_eq!(r50.panes[0].from, vec!["0,1".to_string(), "0,2".to_string()]);
        assert_eq!((r50.dropped.panes, r50.dropped.mullions), (2, 2));
        assert_eq!(r50.horizontals.len(), 1);
        assert_eq!(r50.totals.mullion_length, 5720.0);
        let r10 = cut(&l, &top4, 10.0);
        assert_eq!(r10.panes.len(), 4);
        assert_eq!((r10.dropped.panes, r10.dropped.mullions), (0, 1));
        assert_eq!(r10.horizontals.len(), 2);
        assert_eq!(r10.totals.mullion_length, 7720.0);

        // refusals and a one-point top line.
        assert_eq!(cut_curtain(&l, &[], 50.0), CurtainCut::Error("noroof"));
        let mut bad = l.clone();
        bad.panels[0].glass = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        assert_eq!(cut_curtain(&bad, &top, 50.0), CurtainCut::Error("notrect"));
        let r1 = cut(&l, &[[0.0, 1000.0]], 50.0);
        assert_eq!(r1.panes.len(), 2);
        assert_eq!(r1.totals.area, 2000000.0);
        assert_eq!(r1.heads, vec![Head { a: [0.0, 1000.0], b: [1.0, 1000.0], length: 1.0 }]);
        assert_eq!((r1.totals.mullion_length, r1.dropped.panes, r1.dropped.mullions), (5000.0, 2, 2));
    }

    #[test]
    fn curtain_roof_cut_misc() {
        // geometry helpers as the JS uses them.
        assert_eq!(area(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]), 100.0);
        assert_eq!(perim(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]), 40.0);
        assert!(is_rect(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]));
        assert!(!is_rect(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]));
        assert_eq!(subtract(0.0, 10.0, &[[2.0, 4.0], [6.0, 12.0]]), vec![[0.0, 2.0], [4.0, 6.0]]);
    }
}
