//! sheet-marks.js (MW.318) — revision clouds that carry their revision letter, a revision table, a key plan, a scale
//! bar and a north mark on a BimCraft sheet (the JavaScript 0.14.0 `app/sheet-marks.js`). No DOM.
//!
//! A sheet keeps `clouds` [{ id, points [[x, y] sheet mm], rev ('' = open), note }], `cloudShow` ('current' | 'all' |
//! 'none') and `marks` [{ id, type 'revtable' | 'keyplan' | 'scalebar' | 'north', view, x?, y?, order, max }].
//!
//!   clean_clouds · clean_cloud_show · clean_marks   untrusted: bounded, control characters out, duplicate ids
//!   cloud_arcs(points, chord) → the closed outline as arcs, each chord about `chord` mm on paper
//!   cloud_items(clouds, show, current, chord) → sheet items: arcs and a triangle tag with the letter (a dash while open)
//!   give_revision(clouds, rev) → every open cloud takes `rev`
//!   revision_rows(issues, sheetId, clouds, order, max) → [{ rev, date, issued, text }]
//!   revision_table(rows, x, y, width, words) → { items, height, width }
//!   scale_bar(ratio, units) → { total, step, parts, ticks, unit } · scale_bar_items(bar, x, y)
//!   north_items(arrow, x, y, r) → sheet items (arrow = plan-turn.js northArrow())
//!   key_plan(outline, shown, x, y, width, height, words) → { items, height, width }
//!   hull(points, max) → the convex outline of the points, simplified

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]

use serde_json::Value as J;

use crate::js::{jn, len16, num_str, round, slice16, str_num};

pub const MAX_CLOUDS: usize = 200;
pub const MAX_CLOUD_POINTS: usize = 60;
pub const MAX_MARKS: usize = 40;
pub const CHORD: f64 = 5.0;
pub const MARK_TYPES: [&str; 4] = ["revtable", "keyplan", "scalebar", "north"];
pub const CLOUD_SHOW: [&str; 3] = ["current", "all", "none"];

fn ctrl(c: char) -> bool {
    c <= '\u{1f}'
        || c == '\u{7f}'
        || matches!(c, '\u{2028}' | '\u{2029}')
        || ('\u{202a}'..='\u{202e}').contains(&c)
        || ('\u{2066}'..='\u{2069}').contains(&c)
}

fn clip(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut in_space = false;
    for c in s.chars() {
        let c = if ctrl(c) { ' ' } else { c };
        if c.is_whitespace() {
            if !in_space {
                out.push(' ');
                in_space = true;
            }
        } else {
            out.push(c);
            in_space = false;
        }
    }
    slice16(out.trim(), n)
}

fn num_of_opt(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                num_of_opt(a.first())
            } else {
                f64::NAN
            }
        }
        Some(_) => f64::NAN,
    }
}

fn text_of(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Number(n)) => n.as_f64().map_or_else(|| n.to_string(), num_str),
        Some(J::Array(a)) => a.iter().map(|x| text_of(Some(x))).collect::<Vec<_>>().join(","),
        Some(_) => "[object Object]".to_string(),
    }
}

fn fin_opt(v: Option<&J>) -> Option<f64> {
    let n = num_of_opt(v);
    if n.is_finite() { Some(n) } else { None }
}

fn r2(v: f64) -> f64 {
    round(v * 100.0) / 100.0
}

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { jn(x) }
}

fn pts_json(p: &[[f64; 2]]) -> J {
    J::Array(p.iter().map(|q| J::Array(vec![jnum(q[0]), jnum(q[1])])).collect())
}

/// One revision cloud of a sheet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cloud {
    pub id: String,
    pub points: Vec<[f64; 2]>,
    pub rev: String,
    pub note: String,
}

impl Cloud {
    pub fn to_json(&self) -> J {
        serde_json::json!({"id": self.id, "points": pts_json(&self.points), "rev": self.rev, "note": self.note})
    }
}

/// One sheet mark.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mark {
    pub id: String,
    pub kind: String,
    pub view: Option<i64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub order: Option<String>,
    pub max: Option<i64>,
}

impl Mark {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("id".into(), J::String(self.id.clone()));
        o.insert("type".into(), J::String(self.kind.clone()));
        if let Some(v) = self.view {
            o.insert("view".into(), J::from(v));
        }
        if let (Some(x), Some(y)) = (self.x, self.y) {
            o.insert("x".into(), jnum(x));
            o.insert("y".into(), jnum(y));
        }
        if let Some(o2) = &self.order {
            o.insert("order".into(), J::String(o2.clone()));
        }
        if let Some(m) = self.max {
            o.insert("max".into(), J::from(m));
        }
        J::Object(o)
    }
}

/// `cleanClouds(raw)`: unused/unsafe rows dropped, at most 200 clouds of 60 points, ids made unique (`c1`, `c1x`…),
/// points rounded to 0.01 mm, text clipped; a cloud needs at least three points.
pub fn clean_clouds(raw: &J) -> Vec<Cloud> {
    let J::Array(list) = raw else { return Vec::new() };
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Cloud> = Vec::new();
    for (i, c) in list.iter().take(MAX_CLOUDS).enumerate() {
        let pts_raw: Vec<&J> = match c.get("points") {
            Some(J::Array(a)) => a.iter().take(MAX_CLOUD_POINTS).collect(),
            _ => Vec::new(),
        };
        let mut points: Vec<[f64; 2]> = Vec::new();
        for p in pts_raw {
            let x = fin_opt(p.get(0));
            let y = fin_opt(p.get(1));
            if let (Some(x), Some(y)) = (x, y) {
                points.push([r2(x), r2(y)]);
            }
        }
        let base = {
            let c0 = clip(&text_of(c.get("id")), 40);
            if c0.is_empty() { format!("c{}", i + 1) } else { c0 }
        };
        let mut id = base;
        while seen.contains(&id) {
            id.push('x');
        }
        seen.push(id.clone());
        let cloud = Cloud { id, points, rev: clip(&text_of(c.get("rev")), 12), note: clip(&text_of(c.get("note")), 300) };
        if cloud.points.len() >= 3 {
            out.push(cloud);
        }
    }
    out
}

/// `cleanCloudShow(raw)`: one of current/all/none, else current.
pub fn clean_cloud_show(raw: &J) -> &'static str {
    match raw.as_str() {
        Some(s) if CLOUD_SHOW.contains(&s) => match s {
            "all" => "all",
            "none" => "none",
            _ => "current",
        },
        _ => "current",
    }
}

/// `cleanMarks(raw)`: at most 40 known marks, ids made unique (`m1`…), view 0..999, x/y rounded to 0.01 when given,
/// revtable order/max (1..60, default 8).
pub fn clean_marks(raw: &J) -> Vec<Mark> {
    let J::Array(list) = raw else { return Vec::new() };
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Mark> = Vec::new();
    for (i, m) in list.iter().take(MAX_MARKS).enumerate() {
        let Some(kind) = m.get("type").and_then(J::as_str) else { continue };
        if !MARK_TYPES.contains(&kind) {
            continue;
        }
        let base = {
            let id0 = clip(&text_of(m.get("id")), 40);
            if id0.is_empty() { format!("m{}", i + 1) } else { id0 }
        };
        let mut id = base;
        while seen.contains(&id) {
            id.push('x');
        }
        seen.push(id.clone());
        let mut mk = Mark { id, kind: kind.to_string(), ..Default::default() };
        if kind != "revtable" {
            let v = round(fin_opt(m.get("view")).unwrap_or(0.0)).clamp(0.0, 999.0);
            mk.view = Some(v as i64);
        }
        let x = fin_opt(m.get("x"));
        let y = fin_opt(m.get("y"));
        if let (Some(x), Some(y)) = (x, y) {
            mk.x = Some(r2(x));
            mk.y = Some(r2(y));
        }
        if kind == "revtable" {
            mk.order = Some(if m.get("order").and_then(J::as_str) == Some("bottom") { "bottom".to_string() } else { "top".to_string() });
            let vmax = round(fin_opt(m.get("max")).unwrap_or(8.0)).clamp(1.0, 60.0);
            mk.max = Some(vmax as i64);
        }
        out.push(mk);
    }
    out
}

fn area(pts: &[[f64; 2]]) -> f64 {
    let mut a = 0.0;
    let n = pts.len();
    for i in 0..n {
        let (Some(p), Some(q)) = (pts.get(i), pts.get((i + 1) % n)) else { continue };
        a += p[0] * q[1] - q[0] * p[1];
    }
    a / 2.0
}

/// The outline of the cloud: along every edge, arcs bulging out, each over a chord of about `chord` mm.
pub fn cloud_arcs(points: &[[f64; 2]], chord: f64) -> Vec<[f64; 2]> {
    let last = points.len().saturating_sub(1);
    let p: &[[f64; 2]] = if points.len() > 1 && points.first() == points.get(last) { points.get(..last).unwrap_or(&[]) } else { points };
    if p.len() < 3 {
        return Vec::new();
    }
    let ccw = area(p) > 0.0;
    let mut out: Vec<[f64; 2]> = Vec::new();
    let n_pts = p.len();
    for i in 0..n_pts {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n_pts)) else { continue };
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let l = dx.hypot(dy);
        if l < 1e-6 {
            continue;
        }
        let u = [dx / l, dy / l];
        let nrm = if ccw { [u[1], -u[0]] } else { [-u[1], u[0]] };
        let n = (l / chord).round().max(1.0) as usize;
        let c = l / n as f64;
        let s = 0.4 * c;
        let r = (c * c / 4.0 + s * s) / (2.0 * s);
        let th = (c / 2.0).atan2(r - s);
        for k in 0..n {
            let m = [a[0] + u[0] * (k as f64 + 0.5) * c, a[1] + u[1] * (k as f64 + 0.5) * c];
            let ctr = [m[0] - nrm[0] * (r - s), m[1] - nrm[1] * (r - s)];
            for j in 0..=8 {
                if j == 0 && (k > 0 || i > 0) {
                    continue;
                }
                let q = -th + 2.0 * th * j as f64 / 8.0;
                out.push([r2(ctr[0] + r * (q.sin() * u[0] + q.cos() * nrm[0])), r2(ctr[1] + r * (q.sin() * u[1] + q.cos() * nrm[1]))]);
            }
        }
    }
    if let Some(first) = out.first().copied() {
        out.push(first);
    }
    out
}

/// Which clouds a sheet shows: current = the open ones and the ones of the sheet's latest revision.
pub fn visible_clouds<'a>(clouds: &'a [Cloud], show: &str, current: &str) -> Vec<&'a Cloud> {
    if show == "none" {
        Vec::new()
    } else if show == "all" {
        clouds.iter().collect()
    } else {
        clouds.iter().filter(|c| c.rev.is_empty() || c.rev == current).collect()
    }
}

fn line_item(pts: J, w: f64, extra: Option<(&str, J)>) -> J {
    let mut o = serde_json::Map::new();
    o.insert("t".into(), J::String("line".into()));
    o.insert("pts".into(), pts);
    o.insert("w".into(), jnum(w));
    o.insert("g".into(), J::from(0));
    if let Some((k, v)) = extra {
        o.insert(k.to_string().into(), v);
    }
    J::Object(o)
}

fn text_item(s: &str, x: f64, y: f64, size: f64, bold: bool, layer: Option<&str>, align: Option<&str>) -> J {
    let mut o = serde_json::Map::new();
    o.insert("t".into(), J::String("text".into()));
    o.insert("s".into(), J::String(s.to_string()));
    o.insert("x".into(), jnum(x));
    o.insert("y".into(), jnum(y));
    o.insert("size".into(), jnum(size));
    if let Some(a) = align {
        o.insert("align".into(), J::String(a.into()));
    }
    if bold {
        o.insert("bold".into(), J::Bool(true));
    }
    if let Some(l) = layer {
        o.insert("layer".into(), J::String(l.into()));
    }
    J::Object(o)
}

/// `cloudItems(clouds, { show, current, chord })`: the cloud arcs (line, w 0.35, layer REVCLOUD) and a triangle tag
/// with the revision letter (a dash while open).
pub fn cloud_items(clouds: &[Cloud], show: &str, current: &str, chord: f64) -> Vec<J> {
    let mut out: Vec<J> = Vec::new();
    for c in visible_clouds(clouds, show, current) {
        let arcs = cloud_arcs(&c.points, chord);
        if arcs.is_empty() {
            continue;
        }
        out.push(line_item(pts_json(&arcs), 0.35, Some(("layer", J::String("REVCLOUD".into())))));
        if let Some(o) = out.last_mut().and_then(J::as_object_mut) {
            o.insert("cloud".into(), J::String(c.id.clone()));
        }
        let xs: Vec<f64> = c.points.iter().map(|q| q[0]).collect();
        let ys: Vec<f64> = c.points.iter().map(|q| q[1]).collect();
        let x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) + chord * 1.5;
        let y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) + chord * 1.5;
        let (h, w) = (7.0f64, 8.0f64);
        let tri = [[x - w / 2.0, y - h / 2.0], [x + w / 2.0, y - h / 2.0], [x, y + h / 2.0]];
        out.push(serde_json::json!({
            "t": "fill",
            "polys": [pts_json(&tri)],
            "g": 1,
            "layer": "REVCLOUD"
        }));
        let mut loop_pts: Vec<[f64; 2]> = tri.to_vec();
        loop_pts.push(tri[0]);
        out.push(line_item(pts_json(&loop_pts), 0.35, Some(("layer", J::String("REVCLOUD".into())))));
        let s = if c.rev.is_empty() { "-" } else { c.rev.as_str() };
        out.push(text_item(s, x, y - h / 2.0 + 0.8, 7.0, true, Some("REVCLOUD"), None));
    }
    out
}

/// `giveRevision(clouds, rev)`: every open cloud takes `rev`.
pub fn give_revision(clouds: &[Cloud], rev: &str) -> Vec<Cloud> {
    clouds
        .iter()
        .map(|c| {
            let mut out = c.clone();
            if out.rev.is_empty() {
                out.rev = clip(rev, 12);
            }
            out
        })
        .collect()
}

/// One sheet of an issue as the revision table reads it.
#[derive(Debug, Clone, Default)]
pub struct IssueSheet {
    pub id: String,
    pub rev: String,
    pub state: Option<String>,
    pub change: Option<String>,
}

/// One issue (a revision) with its sheets.
#[derive(Debug, Clone, Default)]
pub struct Issue {
    pub date: Option<String>,
    pub name: Option<String>,
    pub purpose: Option<String>,
    pub sheets: Vec<IssueSheet>,
}

/// One revision table row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RevisionRow {
    pub rev: String,
    pub date: String,
    pub issued: String,
    pub text: String,
}

impl RevisionRow {
    pub fn to_json(&self) -> J {
        serde_json::json!({"rev": self.rev, "date": self.date, "issued": self.issued, "text": self.text})
    }
}

fn truthy_str(s: Option<&String>) -> &str {
    match s {
        Some(v) if !v.is_empty() => v.as_str(),
        _ => "",
    }
}

/// `revisionRows(issues, sheetId, clouds, { order, max })`: rows for THIS sheet from the issues; the text typed when
/// recording (issue.sheets[].change), else the notes of the clouds of that revision.
pub fn revision_rows(issues: &[Issue], sheet_id: &str, clouds: &[Cloud], order: &str, max: usize) -> Vec<RevisionRow> {
    let mut rows: Vec<RevisionRow> = Vec::new();
    for i in issues {
        let Some(s) = i.sheets.iter().find(|x| x.id == sheet_id) else { continue };
        if s.state.as_deref() == Some("unchanged") {
            continue;
        }
        let notes: Vec<&str> = clouds.iter().filter(|c| c.rev == s.rev && !c.note.is_empty()).map(|c| c.note.as_str()).collect();
        let joined = notes.join("; ");
        let change = s.change.as_deref().filter(|x| !x.is_empty()).map(str::to_string).unwrap_or(joined);
        let issued = {
            let n = truthy_str(i.name.as_ref());
            if !n.is_empty() { n.to_string() } else { truthy_str(i.purpose.as_ref()).to_string() }
        };
        rows.push(RevisionRow { rev: s.rev.clone(), date: i.date.clone().unwrap_or_default(), issued, text: clip(&change, 200) });
    }
    let m = max.max(1);
    if rows.len() > m {
        rows = rows[rows.len() - m..].to_vec();
    }
    if order == "bottom" {
        rows
    } else {
        rows.reverse();
        rows
    }
}

/// A table's items and size.
#[derive(Debug, Clone, PartialEq)]
pub struct TableResult {
    pub items: Vec<J>,
    pub height: f64,
    pub width: f64,
}

/// `revisionTable(rows, { x, y, width, words })`: table lines and text items in sheet mm (top left x, y).
pub fn revision_table(rows: &[RevisionRow], x: f64, y: f64, width: f64, words: Option<&dyn Fn(&str) -> String>) -> TableResult {
    let w = |k: &str| match words {
        Some(f) => f(k),
        None => k.to_string(),
    };
    let cols = [10.0f64, 20.0f64, width - 10.0 - 20.0];
    let hcell = 6.0f64;
    let mut items: Vec<J> = Vec::new();
    let fit = |s: &str, cw: f64| -> String {
        let n = ((cw - 2.0) / 1.5).floor().max(2.0) as usize;
        if len16(s) > n { format!("{}…", slice16(s, n.saturating_sub(1))) } else { s.to_string() }
    };
    items.push(text_item(&w("title"), x, y - 3.5, 8.5, true, None, Some("left")));
    let mut yy = y - 7.0;
    let heads = [w("rev"), w("date"), w("text")];
    let mut all: Vec<(Vec<String>, bool)> = vec![(heads.to_vec(), true)];
    for r in rows {
        let text = if !r.text.is_empty() { r.text.clone() } else { r.issued.clone() };
        all.push((vec![r.rev.clone(), r.date.clone(), text], false));
    }
    let top = yy;
    items.push(line_with_pts(&[[x, yy], [x + width, yy]], 0.35));
    let total = all.len();
    for (idx, (cells, bold)) in all.iter().enumerate() {
        let mut cx = x;
        for (i, s) in cells.iter().enumerate() {
            let mut it = text_item(&fit(s, cols[i]), cx + 1.0, yy - hcell + 1.8, 7.0, *bold, None, Some("left"));
            if !*bold {
                if let Some(o) = it.as_object_mut() {
                    o.insert("bold".into(), J::Bool(false));
                }
            }
            items.push(it);
            cx += cols[i];
        }
        yy -= hcell;
        items.push(line_with_pts(&[[x, yy], [x + width, yy]], if idx == total - 1 { 0.35 } else { 0.1 }));
    }
    let mut cx = x;
    for cw in [0.0, cols[0], cols[1], cols[2]] {
        cx += cw;
        items.push(line_with_pts(&[[cx, top], [cx, yy]], 0.25));
    }
    TableResult { items, height: y - yy, width }
}

fn line_with_pts(pts: &[[f64; 2]], w: f64) -> J {
    let mut o = serde_json::Map::new();
    o.insert("t".into(), J::String("line".into()));
    o.insert("pts".into(), pts_json(pts));
    o.insert("w".into(), jnum(w));
    o.insert("g".into(), J::from(0));
    J::Object(o)
}

/// One tick of a scale bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    pub mm: f64,
    pub label: String,
}

/// A scale bar: the step in project units, how many parts, the bar's total mm, its unit and ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleBar {
    pub total: f64,
    pub step: f64,
    pub parts: usize,
    pub unit: String,
    pub ticks: Vec<Tick>,
}

impl ScaleBar {
    pub fn to_json(&self) -> J {
        serde_json::json!({
            "total": jnum(self.total), "step": jnum(self.step), "parts": self.parts, "unit": self.unit,
            "ticks": self.ticks.iter().map(|t| serde_json::json!({"mm": jnum(t.mm), "label": t.label})).collect::<Vec<_>>()
        })
    }
}

/// The bar for a view at 1:ratio: a nice step in the project's units (metres or feet) so that four steps are at most
/// about 70 mm on paper.
pub fn scale_bar(ratio: f64, units: &str) -> Option<ScaleBar> {
    let lower = units.to_lowercase();
    let metric = !(lower.contains("ft") || lower.contains("in"));
    let mm_per = if metric { 1000.0 } else { 304.8 };
    let unit = if metric { "m" } else { "ft" };
    if !(ratio > 0.0) {
        return None;
    }
    let mut cands: Vec<f64> = Vec::new();
    for e in -2..=6i32 {
        for m in [1.0, 2.0, 5.0] {
            cands.push(m * 10f64.powi(e));
        }
    }
    cands.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut best: Option<f64> = None;
    for step in &cands {
        if step * mm_per / ratio * 4.0 <= 70.0 {
            best = Some(*step);
        }
    }
    let best = best.unwrap_or(cands[0]);
    let parts = 4usize;
    let mm_step = best * mm_per / ratio;
    let label = |v: f64| num_str(round(v * 1000.0) / 1000.0);
    let ticks: Vec<Tick> = (0..=parts)
        .map(|i| Tick {
            mm: r2(mm_step * i as f64),
            label: format!("{}{}", label(best * i as f64), if i == parts { format!(" {unit}") } else { String::new() }),
        })
        .collect();
    Some(ScaleBar { total: r2(mm_step * parts as f64), step: best, parts, unit: unit.to_string(), ticks })
}

/// `scaleBarItems(bar, { x, y })`: alternating filled steps with their outlines and tick labels.
pub fn scale_bar_items(bar: Option<&ScaleBar>, x: f64, y: f64) -> Vec<J> {
    let Some(bar) = bar else { return Vec::new() };
    let mut out: Vec<J> = Vec::new();
    let h = 1.6f64;
    let step = bar.total / bar.parts as f64;
    for i in 0..bar.parts {
        let a = x + i as f64 * step;
        let poly = [[a, y], [a + step, y], [a + step, y - h], [a, y - h]];
        if i % 2 == 0 {
            out.push(serde_json::json!({"t": "fill", "polys": [pts_json(&poly)], "g": 0, "layer": "SCALEBAR"}));
        }
        let mut loop_pts: Vec<[f64; 2]> = poly.to_vec();
        loop_pts.push(poly[0]);
        out.push(line_with_layer(&loop_pts, 0.25, "SCALEBAR"));
    }
    for k in &bar.ticks {
        let mut o = serde_json::Map::new();
        o.insert("t".into(), J::String("text".into()));
        o.insert("s".into(), J::String(k.label.clone()));
        o.insert("x".into(), jnum(x + k.mm));
        o.insert("y".into(), jnum(y + 1.0));
        o.insert("size".into(), jnum(6.5));
        o.insert("align".into(), J::String("center".into()));
        o.insert("layer".into(), J::String("SCALEBAR".into()));
        out.push(J::Object(o));
    }
    out
}

fn line_with_layer(pts: &[[f64; 2]], w: f64, layer: &str) -> J {
    let mut o = serde_json::Map::new();
    o.insert("t".into(), J::String("line".into()));
    o.insert("pts".into(), pts_json(pts));
    o.insert("w".into(), jnum(w));
    o.insert("g".into(), J::from(0));
    o.insert("layer".into(), J::String(layer.into()));
    J::Object(o)
}

/// The north arrow shape of `plan-turn.js northArrow()`: shaft points, head polygon and the letter's anchor (unit r).
#[derive(Debug, Clone, Default)]
pub struct NorthArrow {
    pub shaft: Vec<[f64; 2]>,
    pub head: Vec<[f64; 2]>,
    pub letter: [f64; 2],
}

/// `northItems(arrow, { x, y, r })`: the arrow at (x, y) (its middle), radius r mm, with the letter N.
pub fn north_items(arrow: Option<&NorthArrow>, x: f64, y: f64, r: f64) -> Vec<J> {
    let Some(arrow) = arrow else { return Vec::new() };
    let at = |p: [f64; 2]| [x + p[0] * r, y + p[1] * r];
    let shaft: Vec<[f64; 2]> = arrow.shaft.iter().map(|p| at(*p)).collect();
    let head: Vec<[f64; 2]> = arrow.head.iter().map(|p| at(*p)).collect();
    let letter = at(arrow.letter);
    vec![
        line_with_layer(&shaft, 0.35, "NORTH"),
        serde_json::json!({"t": "fill", "polys": [pts_json(&head)], "g": 0, "layer": "NORTH"}),
        text_item("N", letter[0], letter[1] - 1.0, 7.0, true, Some("NORTH"), None),
    ]
}

/// Convex hull (monotone chain), at most `max` points: the building's outer boundary, simplified.
pub fn hull(points: &[[f64; 2]], max: usize) -> Vec<[f64; 2]> {
    let mut p: Vec<[f64; 2]> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for q in points {
        if !q[0].is_finite() || !q[1].is_finite() {
            continue;
        }
        let key = format!("{},{}", num_str(q[0]), num_str(q[1]));
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        p.push(*q);
    }
    p.sort_by(|a, b| {
        a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal).then(a[1].partial_cmp(&b[1]).unwrap_or(std::cmp::Ordering::Equal))
    });
    if p.len() < 3 {
        return p;
    }
    let cr = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lo: Vec<[f64; 2]> = Vec::new();
    for &q in &p {
        while lo.len() >= 2 {
            let (Some(a), Some(b)) = (lo.get(lo.len() - 2), lo.get(lo.len() - 1)) else { break };
            if cr(*a, *b, q) <= 0.0 {
                lo.pop();
            } else {
                break;
            }
        }
        lo.push(q);
    }
    let mut up: Vec<[f64; 2]> = Vec::new();
    for &q in p.iter().rev() {
        while up.len() >= 2 {
            let (Some(a), Some(b)) = (up.get(up.len() - 2), up.get(up.len() - 1)) else { break };
            if cr(*a, *b, q) <= 0.0 {
                up.pop();
            } else {
                break;
            }
        }
        up.push(q);
    }
    let mut h: Vec<[f64; 2]> = Vec::new();
    if let Some(r) = lo.get(..lo.len().saturating_sub(1)) {
        h.extend_from_slice(r);
    }
    if let Some(r) = up.get(..up.len().saturating_sub(1)) {
        h.extend_from_slice(r);
    }
    while h.len() > max {
        let mut k = 0usize;
        let mut m = f64::INFINITY;
        for (i, q) in h.iter().enumerate() {
            let n = h.len();
            let a = h[(i + n - 1) % n];
            let b = h[(i + 1) % n];
            let v = cr(a, *q, b).abs();
            if v < m {
                m = v;
                k = i;
            }
        }
        h.remove(k);
    }
    h
}

/// The key plan's items and size.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyPlan {
    pub items: Vec<J>,
    pub height: f64,
    pub width: f64,
}

/// `keyPlan(outline, shown, { x, y, width, height, words })`: the outline at a small scale in a box width × height
/// mm (top left x, y), the shown rectangle [x0, y0, x1, y1] (model) hatched.
pub fn key_plan(
    outline: &[[f64; 2]],
    shown: Option<[f64; 4]>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    words: Option<&dyn Fn(&str) -> String>,
) -> KeyPlan {
    if outline.is_empty() {
        return KeyPlan { items: Vec::new(), height: 0.0, width };
    }
    let w = |k: &str| match words {
        Some(f) => f(k),
        None => k.to_string(),
    };
    let xs: Vec<f64> = outline.iter().map(|p| p[0]).collect();
    let ys: Vec<f64> = outline.iter().map(|p| p[1]).collect();
    let x0 = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let x1 = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let y0 = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let y1 = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let dx = if x1 - x0 != 0.0 { x1 - x0 } else { 1.0 };
    let dy = if y1 - y0 != 0.0 { y1 - y0 } else { 1.0 };
    let k = ((width - 4.0) / dx).min((height - 4.0) / dy);
    let ox = x + (width - (x1 - x0) * k) / 2.0;
    let oy = y - height + 2.0 + (height - 4.0 - (y1 - y0) * k) / 2.0;
    let p_of = |p: [f64; 2]| [ox + (p[0] - x0) * k, oy + (p[1] - y0) * k];
    let mut items: Vec<J> = Vec::new();
    items.push(text_item(&w("title"), x, y + 1.5, 8.0, true, Some("KEYPLAN"), Some("left")));
    items.push(line_with_layer(&[[x, y], [x + width, y], [x + width, y - height], [x, y - height], [x, y]], 0.25, "KEYPLAN"));
    let poly: Vec<[f64; 2]> = outline.iter().map(|p| p_of(*p)).collect();
    items.push(serde_json::json!({"t": "fill", "polys": [pts_json(&poly)], "g": 0.88, "layer": "KEYPLAN"}));
    if let Some(sh) = shown {
        let sx0 = x0.max(sh[0].min(sh[2]));
        let sx1 = x1.min(sh[0].max(sh[2]));
        let sy0 = y0.max(sh[1].min(sh[3]));
        let sy1 = y1.min(sh[1].max(sh[3]));
        if sx1 > sx0 && sy1 > sy0 {
            let a = p_of([sx0, sy0]);
            let b = p_of([sx1, sy1]);
            let step = 1.6f64;
            let mut c = a[0] - b[1];
            while c <= b[0] - a[1] {
                let xa = a[0].max(a[1] + c);
                let xb = b[0].min(b[1] + c);
                let p0 = [xa, xa - c];
                let p1 = [xb, xb - c];
                if p1[0] > p0[0] + 1e-6 {
                    items.push(line_with_layer(&[p0, p1], 0.15, "KEYPLAN"));
                }
                c += step;
            }
            items.push(line_with_layer(&[a, [b[0], a[1]], b, [a[0], b[1]], a], 0.35, "KEYPLAN"));
        }
    }
    let mut loop_poly = poly.clone();
    if let Some(first) = poly.first() {
        loop_poly.push(*first);
    }
    items.push(line_with_layer(&loop_poly, 0.35, "KEYPLAN"));
    KeyPlan { items, height: height + 3.0, width }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn sheet_marks_clean_clouds_arcs_and_items() {
        // Node oracle values from app/sheet-marks.js (2026-12-20).
        let cl = clean_clouds(&j(
            r#"[{"id":"a","points":[[0,0],[100,0],[100,50],[0,50]],"rev":"A","note":" moved "},{"id":"a","points":[[0,0],[1,1]]},{"points":[[1,2],[3,4],[5,6]]}]"#,
        ));
        assert_eq!(
            J::Array(cl.iter().map(Cloud::to_json).collect()),
            j(
                r#"[{"id":"a","points":[[0,0],[100,0],[100,50],[0,50]],"rev":"A","note":"moved"},{"id":"c3","points":[[1,2],[3,4],[5,6]],"rev":"","note":""}]"#
            )
        );
        assert_eq!(clean_cloud_show(&J::String("all".into())), "all");
        assert_eq!(clean_cloud_show(&J::String("x".into())), "current");
        let cm = clean_marks(&j(
            r#"[{"type":"revtable","order":"bottom","max":100},{"id":"k","type":"keyplan","view":3,"x":1.234,"y":5.678},{"type":"scalebar","view":-5},{"type":"north","view":1000},{"type":"bad"}]"#,
        ));
        assert_eq!(
            J::Array(cm.iter().map(Mark::to_json).collect()),
            j(
                r#"[{"id":"m1","type":"revtable","order":"bottom","max":60},{"id":"k","type":"keyplan","view":3,"x":1.23,"y":5.68},{"id":"m3","type":"scalebar","view":0},{"id":"m4","type":"north","view":999}]"#
            )
        );

        let c = cl[0].clone();
        let arcs = cloud_arcs(&c.points, CHORD);
        assert_eq!(arcs.len(), 482);
        assert_eq!(arcs[0], [0.0, 0.0]);
        assert_eq!(arcs[1], [0.33, -0.8]);
        assert_eq!(arcs[4], [2.5, -2.0]);
        assert_eq!(arcs[arcs.len() - 1], [0.0, 0.0]);
        let arcs2 = cloud_arcs(&[[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [0.0, 20.0]], 10.0);
        assert_eq!(arcs2.len(), 98);
        assert_eq!(arcs2[..6], [[0.0, 0.0], [0.65, -1.59], [1.8, -2.88], [3.3, -3.71], [5.0, -4.0], [6.7, -3.71]]);
        assert_eq!(cloud_arcs(&[], 5.0), Vec::<[f64; 2]>::new());

        let all3 =
            [c.clone(), Cloud { id: "b".into(), rev: String::new(), ..c.clone() }, Cloud { id: "c".into(), rev: "B".into(), ..c.clone() }];
        let vis: Vec<&str> = visible_clouds(&all3, "current", "B").iter().map(|x| x.id.as_str()).collect();
        assert_eq!(vis, vec!["b", "c"]);
        assert!(visible_clouds(&[c.clone()], "none", "A").is_empty());
        let ci = cloud_items(&[c.clone()], "current", "A", 10.0);
        assert_eq!(ci.len(), 4);
        assert_eq!(ci[0]["t"], "line");
        assert_eq!(ci[0]["layer"], "REVCLOUD");
        assert_eq!(ci[0]["cloud"], "a");
        assert_eq!(ci[0]["w"], 0.35);
        assert_eq!(ci[0]["pts"][0], j("[0,0]"));
        assert_eq!(ci[0]["pts"][1], j("[0.65,-1.59]"));
        assert_eq!(ci[1]["t"], "fill");
        assert_eq!(ci[1]["g"], 1);
        assert_eq!(ci[3]["s"], "A");
        assert_eq!(ci[3]["x"], 115.0);
        assert_eq!(ci[3]["y"], 62.3);
        // an open cloud's tag is a dash.
        let open = cloud_items(&[Cloud { id: "o".into(), rev: String::new(), ..c.clone() }], "all", "", 5.0);
        assert_eq!(open.last().map(|x| x["s"].clone()), Some(J::String("-".into())));

        let gr = give_revision(&[c.clone(), Cloud { id: "b".into(), rev: String::new(), ..c.clone() }], "C");
        assert_eq!(gr[0].rev, "A");
        assert_eq!(gr[1].rev, "C");
    }

    #[test]
    fn sheet_marks_revisions_scalebar_north_hull_keyplan() {
        // Node oracle values from app/sheet-marks.js (2026-12-21).
        let clouds = vec![
            Cloud {
                id: "a".into(),
                points: vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]],
                rev: "B".into(),
                note: "note B".into(),
            },
            Cloud {
                id: "d".into(),
                points: vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]],
                rev: "C".into(),
                note: "note C".into(),
            },
        ];
        let sheet = |id: &str, rev: &str, change: Option<&str>, state: Option<&str>| IssueSheet {
            id: id.into(),
            rev: rev.into(),
            state: state.map(str::to_string),
            change: change.map(str::to_string),
        };
        let issues = vec![
            Issue {
                date: Some("2026-01-01".into()),
                name: Some("Issue 1".into()),
                purpose: None,
                sheets: vec![sheet("s1", "A", Some("Changed door"), None), sheet("s2", "A", None, Some("unchanged"))],
            },
            Issue {
                date: Some("2026-02-02".into()),
                name: None,
                purpose: Some("Tender".into()),
                sheets: vec![sheet("s1", "B", None, None)],
            },
            Issue { date: Some("2026-03-03".into()), name: None, purpose: None, sheets: vec![sheet("s1", "C", None, None)] },
        ];
        let rr = revision_rows(&issues, "s1", &clouds, "top", 8);
        assert_eq!(
            J::Array(rr.iter().map(RevisionRow::to_json).collect()),
            j(
                r#"[{"rev":"C","date":"2026-03-03","issued":"","text":"note C"},{"rev":"B","date":"2026-02-02","issued":"Tender","text":"note B"},{"rev":"A","date":"2026-01-01","issued":"Issue 1","text":"Changed door"}]"#
            )
        );
        let rr2 = revision_rows(&issues, "s1", &clouds, "bottom", 2);
        assert_eq!((rr2[0].rev.as_str(), rr2[1].rev.as_str()), ("B", "C"));

        let rt = revision_table(&rr, 10.0, 100.0, 80.0, Some(&|k| format!("W:{k}")));
        assert_eq!(rt.height, 31.0);
        assert_eq!(rt.width, 80.0);
        assert_eq!(rt.items[0], j(r#"{"t":"text","s":"W:title","x":10,"y":96.5,"size":8.5,"align":"left","bold":true}"#));
        assert_eq!(rt.items[1], j(r#"{"t":"line","pts":[[10,93],[90,93]],"w":0.35,"g":0}"#));
        assert_eq!(rt.items[2], j(r#"{"t":"text","s":"W:rev","x":11,"y":88.8,"size":7,"align":"left","bold":true}"#));
        assert_eq!(rt.items[5], j(r#"{"t":"line","pts":[[10,87],[90,87]],"w":0.1,"g":0}"#));
        assert_eq!(rt.items[6], j(r#"{"t":"text","s":"C","x":11,"y":82.8,"size":7,"align":"left","bold":false}"#));
        assert_eq!(rt.items.last().cloned(), Some(j(r#"{"t":"line","pts":[[90,93],[90,69]],"w":0.25,"g":0}"#)));

        let sb = scale_bar(100.0, "m").unwrap();
        assert_eq!(
            sb.to_json(),
            j(
                r#"{"total":40,"step":1,"parts":4,"unit":"m","ticks":[{"mm":0,"label":"0"},{"mm":10,"label":"1"},{"mm":20,"label":"2"},{"mm":30,"label":"3"},{"mm":40,"label":"4 m"}]}"#
            )
        );
        let sbft = scale_bar(50.0, "ft").unwrap();
        assert_eq!(
            sbft.to_json(),
            j(
                r#"{"total":48.77,"step":2,"parts":4,"unit":"ft","ticks":[{"mm":0,"label":"0"},{"mm":12.19,"label":"2"},{"mm":24.38,"label":"4"},{"mm":36.58,"label":"6"},{"mm":48.77,"label":"8 ft"}]}"#
            )
        );
        assert!(scale_bar(0.0, "m").is_none());
        assert_eq!(scale_bar(200.0, "mm").unwrap().to_json()["step"], 2);
        let sbi = scale_bar_items(Some(&sb), 5.0, 20.0);
        assert_eq!(sbi.len(), 11);
        assert_eq!(sbi[0], j(r#"{"t":"fill","polys":[[[5,20],[15,20],[15,18.4],[5,18.4]]],"g":0,"layer":"SCALEBAR"}"#));
        assert_eq!(sbi[1], j(r#"{"t":"line","pts":[[5,20],[15,20],[15,18.4],[5,18.4],[5,20]],"w":0.25,"g":0,"layer":"SCALEBAR"}"#));
        assert_eq!(sbi[6], j(r#"{"t":"text","s":"0","x":5,"y":21,"size":6.5,"align":"center","layer":"SCALEBAR"}"#));
        assert_eq!(sbi[10], j(r#"{"t":"text","s":"4 m","x":45,"y":21,"size":6.5,"align":"center","layer":"SCALEBAR"}"#));
        assert!(scale_bar_items(None, 0.0, 0.0).is_empty());

        let arrow = NorthArrow {
            shaft: vec![[0.0, -1.0], [0.0, 1.0]],
            head: vec![[0.0, -1.0], [0.4, 0.6], [0.0, 0.3], [-0.4, 0.6]],
            letter: [0.0, -0.8],
        };
        let ni = north_items(Some(&arrow), 100.0, 100.0, 5.0);
        assert_eq!(ni.len(), 3);
        assert_eq!(ni[0], j(r#"{"t":"line","pts":[[100,95],[100,105]],"w":0.35,"g":0,"layer":"NORTH"}"#));
        assert_eq!(ni[1], j(r#"{"t":"fill","polys":[[[100,95],[102,103],[100,101.5],[98,103]]],"g":0,"layer":"NORTH"}"#));
        assert_eq!(ni[2], j(r#"{"t":"text","s":"N","x":100,"y":95,"size":7,"bold":true,"layer":"NORTH"}"#));
        assert!(north_items(None, 0.0, 0.0, 6.0).is_empty());

        assert_eq!(
            hull(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [5.0, 5.0], [3.0, 2.0]], 24),
            vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]
        );
        assert_eq!(hull(&[[0.0, 0.0]], 24), vec![[0.0, 0.0]]);

        let kp = key_plan(
            &[[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]],
            Some([10.0, 10.0, 60.0, 40.0]),
            0.0,
            40.0,
            44.0,
            34.0,
            Some(&|k| format!("W:{k}")),
        );
        assert_eq!(kp.height, 37.0);
        assert_eq!(kp.width, 44.0);
        assert_eq!(kp.items[0], j(r#"{"t":"text","s":"W:title","x":0,"y":41.5,"size":8,"align":"left","bold":true,"layer":"KEYPLAN"}"#));
        assert_eq!(kp.items[1], j(r#"{"t":"line","pts":[[0,40],[44,40],[44,6],[0,6],[0,40]],"w":0.25,"g":0,"layer":"KEYPLAN"}"#));
        assert_eq!(kp.items[2], j(r#"{"t":"fill","polys":[[[2,13],[42,13],[42,33],[2,33]]],"g":0.88,"layer":"KEYPLAN"}"#));
        assert_eq!(kp.items[3]["pts"], j("[[6,27.4],[7.600000000000001,29]]"));
        assert_eq!(kp.items[3]["w"], 0.15);
        let empty = key_plan(&[], None, 0.0, 0.0, 44.0, 34.0, None);
        assert!(empty.items.is_empty() && empty.height == 0.0);
    }
}
