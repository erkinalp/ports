//! `batchlink.js` — batch links (0.9 SU.1085): every sheet callout in a set linked to its sheet and view in one pass,
//! re-runnable when sheets are added or renamed. No DOM.
//!
//!   find_callouts(index, sheet_nos, own_no) → [{ start, end, ref, detail, no, known, box }]  textsearch.js textIndex →
//!       "3/A-501", "5 / A501", "DETAIL 2 ON A-501", a bubble with "3" stacked over "A-501", or "A-501" alone. `known`
//!       is the open sheet number it names ('' = none open: a miss, listed only when shaped like the set's own numbers
//!       so "R-19" or "W12" are not taken for sheets). A sheet's own number is left out.
//!   sheet_views(index, sheet_no, view) → [{ id, title, at: [x, y], box: [x0, y0, x1, y1] }]: the view titles on a sheet
//!       (a detail number with the sheet's own number under it, or a large number with a title beside it) and the area
//!       each heads, in PDF user space (y up).
//!   resolve_callout(c, sheets, views_of, fixes) → { target, view, status: 'ok' | 'no-view' | 'no-sheet' }
//!   plan_links(rows, existing) — rows get `action`: 'new' | 'keep' | 'update' | 'broken' | 'miss' | 'hand' and
//!       `existing` (the markup id); hand-made links are never changed.
//!   link_view_for(c, view) → the markup's linkView { id, box, ref }; view_key(v) → a string that changes when the view moved.

use crate::js::{round as js_round, slice16, to_js_string, truthy};
use crate::slip::sheet_no_key;
use crate::textsearch::{Index, Item, range_box};
use crate::titleblock::is_wording;
use regex::{Regex, RegexBuilder};
use serde_json::{Value, json};
use std::sync::OnceLock;

const NO: &str = r"[A-Z]{1,3}[-.]?[0-9]{1,3}(?:[.-][0-9]{1,3})?[A-Z]?";
const DET: &str = r"[0-9]{1,3}|[A-Z][0-9]?";

struct Pats {
    slash: Option<Regex>,
    words: Option<Regex>,
    no_alone: Option<Regex>,
    det_alone: Option<Regex>,
}

fn build_pats() -> Pats {
    let b = |src: &str, ci_flag: bool| -> Option<Regex> {
        let mut r = RegexBuilder::new(src);
        if ci_flag {
            r.case_insensitive(true);
        }
        r.build().ok()
    };
    Pats {
        slash: b(&format!(r"(?:(?-u:\b)({DET})\s*/\s*)?(?-u:\b)({NO})(?-u:\b)"), true),
        words: b(
            &format!(r"(?-u:\b)(?:detail|section|sect\.|elevation|elev\.|view)\s+({DET})\s+(?:on\s+sheet|on|sheet)\s+({NO})(?-u:\b)"),
            true,
        ),
        no_alone: b(&format!(r"^{NO}$"), true),
        det_alone: b(&format!(r"^({DET})$"), true),
    }
}

fn pats() -> &'static Pats {
    static P: OnceLock<Pats> = OnceLock::new();
    P.get_or_init(build_pats)
}

fn u16_of_byte(text: &str, b: usize) -> usize {
    text.get(..b).map(|s| s.encode_utf16().count()).unwrap_or(0)
}

/// Slice by UTF-16 code units.
fn u16_slice(s: &str, a: usize, b: usize) -> String {
    let mut out = String::new();
    let mut pos = 0usize;
    for c in s.chars() {
        let l = c.len_utf16();
        if pos >= a && pos + l <= b {
            out.push(c);
        }
        pos += l;
    }
    out
}

fn val_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    }
}

/// `"A-501" → "A-ddd", "A5.01" → "Ad.dd"`: a number's shape, to tell sheet numbers from other codes.
pub fn shape_of(no: &str) -> Value {
    let s = no.to_uppercase();
    let s = s.trim();
    let letters: String = s.chars().take_while(|c| c.is_ascii_uppercase()).collect();
    if letters.is_empty() || letters.len() > 3 {
        return Value::Null;
    }
    let rest: String = s.chars().skip(letters.len()).collect();
    let mut pat = String::new();
    for c in rest.chars() {
        pat.push(if c.is_ascii_digit() { 'd' } else { c });
    }
    if pat.ends_with(|c: char| c.is_ascii_uppercase()) {
        pat.pop();
        pat.push('a');
    }
    json!({ "prefix": letters, "pattern": pat })
}

/// One text item's place: x0/x1 along a horizontal baseline, its centre and size (user space, y up).
struct Geo {
    s: String,
    size: f64,
    x0: f64,
    x1: f64,
    cx: f64,
    cy: f64,
    y0: f64,
    y1: f64,
    horizontal: bool,
}

fn geo_of(it: &Item) -> Option<Geo> {
    let s = it.str.trim().to_string();
    if s.is_empty() {
        return None;
    }
    let t = it.transform.as_ref()?;
    if t.len() < 6 {
        return None;
    }
    let (a, b, c, d, e, f) = (t[0], t[1], t[2], t[3], t[4], t[5]);
    let size = if crate::js::hypot(c, d) != 0.0 { crate::js::hypot(c, d) } else { 1.0 };
    let len = if crate::js::hypot(a, b) != 0.0 { crate::js::hypot(a, b) } else { 1.0 };
    let w = if it.width.is_finite() && it.width > 0.0 { it.width } else { it.str.chars().count() as f64 * size * 0.5 };
    let horizontal = b.abs() < a.abs() * 0.2 && a > 0.0;
    let x0 = e;
    let x1 = e + (a / len) * w;
    Some(Geo { s, size, x0, x1, cx: (x0 + x1) / 2.0, cy: f + size * 0.35, y0: f - 0.22 * size, y1: f + 0.9 * size, horizontal })
}

fn union_box(a: &[f64; 4], b: &[f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// The sheet numbers in a callout's own list (own_no: one number or a list).
fn sheet_no_list(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().map(|x| sheet_no_key(&val_text(Some(x)))).filter(|s| !s.is_empty()).collect(),
        Value::Null => Vec::new(),
        other => vec![sheet_no_key(&val_text(Some(other)))].into_iter().filter(|s| !s.is_empty()).collect(),
    }
}

fn box_value(b: &[f64; 4]) -> Value {
    json!([b[0], b[1], b[2], b[3]])
}

struct Callout {
    start: usize,
    end: usize,
    ref_: String,
    detail: String,
    no: String,
    known: String,
    bx: [f64; 4],
}

/// `findCallouts(index, { sheetNos, ownNo })`.
pub fn find_callouts(index: &Index, sheet_nos: &[String], own_no: &Value) -> Vec<Value> {
    let text = index.text.clone();
    if text.is_empty() {
        return Vec::new();
    }
    let p = pats();
    let mut known_keys: Vec<String> = Vec::new();
    let mut known_names: Vec<String> = Vec::new();
    for n in sheet_nos.iter().filter(|n| !n.is_empty()) {
        known_keys.push(sheet_no_key(n));
        known_names.push(n.clone());
    }
    let mut prefixes: Vec<String> = Vec::new();
    let mut patterns: Vec<String> = Vec::new();
    for n in &known_names {
        if let Some(sh) = shape_of(n).as_object() {
            if let (Some(pr), Some(pa)) = (sh.get("prefix").and_then(Value::as_str), sh.get("pattern").and_then(Value::as_str)) {
                if !prefixes.iter().any(|x| x == pr) {
                    prefixes.push(pr.to_string());
                }
                if !patterns.iter().any(|x| x == pa) {
                    patterns.push(pa.to_string());
                }
            }
        }
    }
    let owns = sheet_no_list(own_no);
    let known_of = |k: &str| -> String {
        known_keys.iter().position(|x| x == k).map(|i| known_names.get(i).cloned().unwrap_or_default()).unwrap_or_default()
    };
    let looks_like_sheet = |no: &str, detail: &str| -> bool {
        match shape_of(no).as_object() {
            Some(sh) => {
                let pa = sh.get("pattern").and_then(Value::as_str).unwrap_or("");
                let pr = sh.get("prefix").and_then(Value::as_str).unwrap_or("");
                patterns.iter().any(|x| x == pa) && (prefixes.iter().any(|x| x == pr) || !detail.is_empty())
            }
            None => false,
        }
    };
    let mut out: Vec<Callout> = Vec::new();
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let push = |start: usize, end: usize, detail: &str, no: &str, out: &mut Vec<Callout>, taken: &mut Vec<(usize, usize)>| {
        let k = sheet_no_key(no);
        if k.is_empty() || owns.iter().any(|o| *o == k) {
            return;
        }
        let kn = known_of(&k);
        if kn.is_empty() && !looks_like_sheet(no, detail) {
            return;
        }
        if taken.iter().any(|(a, z)| start < *z && end > *a) {
            return;
        }
        let Some(bx) = range_box(index, start as f64, end as f64) else {
            return;
        };
        taken.push((start, end));
        let upper = no.to_uppercase();
        out.push(Callout {
            start,
            end,
            ref_: u16_slice(&text, start, end),
            detail: detail.to_uppercase(),
            no: if kn.is_empty() { upper } else { kn.clone() },
            known: kn,
            bx,
        });
    };
    if let Some(re) = p.words.as_ref() {
        for m in re.find_iter(&text) {
            let Some(caps) = re.captures(&text[m.start()..m.end()]) else {
                continue;
            };
            let (Some(d), Some(n)) = (caps.get(1), caps.get(2)) else { continue };
            push(u16_of_byte(&text, m.start()), u16_of_byte(&text, m.end()), d.as_str(), n.as_str(), &mut out, &mut taken);
        }
    }
    if let Some(re) = p.slash.as_ref() {
        for m in re.find_iter(&text) {
            let Some(caps) = re.captures(&text[m.start()..m.end()]) else {
                continue;
            };
            let d = caps.get(1).map(|x| x.as_str()).unwrap_or("");
            let Some(n) = caps.get(2) else { continue };
            push(u16_of_byte(&text, m.start()), u16_of_byte(&text, m.end()), d, n.as_str(), &mut out, &mut taken);
        }
    }
    // a bubble: the detail number stacked over the sheet number, as two pieces of text
    let spans: Vec<(usize, usize, Geo)> = index
        .spans
        .iter()
        .filter_map(|sp| {
            let it = index.items.get(sp.item)?;
            let g = geo_of(it)?;
            Some((sp.start, sp.end, g))
        })
        .collect();
    for c in out.iter_mut() {
        if !c.detail.is_empty() {
            continue;
        }
        let host_i =
            spans.iter().position(|(s0, s1, g)| *s0 <= c.start && *s1 >= c.end && p.no_alone.as_ref().is_some_and(|r| r.is_match(&g.s)));
        let Some(hi) = host_i else { continue };
        let (_, _, g) = &spans[hi];
        let mut best: Option<usize> = None;
        let mut best_dy = f64::INFINITY;
        for (i, (_, _, x)) in spans.iter().enumerate() {
            if i == hi {
                continue;
            }
            if !p.det_alone.as_ref().is_some_and(|r| r.is_match(&x.s)) {
                continue;
            }
            let big = g.size.max(x.size);
            let dy = x.cy - g.cy;
            if dy > 0.0 && dy < 3.0 * big && (x.cx - g.cx).abs() < 1.5 * big && dy < best_dy {
                best_dy = dy;
                best = Some(i);
            }
        }
        let Some(bi) = best else { continue };
        let above = &spans[bi].2;
        c.detail = above.s.to_uppercase();
        c.ref_ = format!("{}/{}", above.s, c.ref_);
        c.bx = union_box(&c.bx, &[above.x0, above.y0, above.x1, above.y1]);
    }
    out.sort_by_key(|c| c.start);
    out.into_iter()
        .map(|c| json!({ "start": c.start, "end": c.end, "ref": c.ref_, "detail": c.detail, "no": c.no, "known": c.known, "box": box_value(&c.bx) }))
        .collect()
}

fn clamp(v: f64, a: f64, z: f64) -> f64 {
    a.max(z.min(v))
}

struct Mark {
    id: String,
    score: f64,
    gi: usize,
    title: String,
}

/// `sheetViews(index, { sheetNo, view })`: the view titles on a sheet and the area each heads.
pub fn sheet_views(index: &Index, sheet_no: &Value, view: Option<&Value>) -> Vec<Value> {
    let all: Vec<Geo> = index.spans.iter().filter_map(|sp| geo_of(index.items.get(sp.item)?)).collect();
    let its: Vec<usize> = (0..all.len()).filter(|i| all.get(*i).is_some_and(|g| g.horizontal)).collect();
    if its.is_empty() {
        return Vec::new();
    }
    let (vx0, vy0, vx1, vy1) = match view.and_then(Value::as_array).filter(|a| a.len() >= 4) {
        Some(a) => (
            a[0].as_f64().unwrap_or(f64::NAN),
            a[1].as_f64().unwrap_or(f64::NAN),
            a[2].as_f64().unwrap_or(f64::NAN),
            a[3].as_f64().unwrap_or(f64::NAN),
        ),
        None => its.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |acc, i| {
            let g = &all[*i];
            (acc.0.min(g.x0), acc.1.min(g.y0), acc.2.max(g.x1), acc.3.max(g.y1))
        }),
    };
    let w = vx1 - vx0;
    let h = vy1 - vy0;
    let owns = sheet_no_list(sheet_no);
    let mut sizes: Vec<f64> = its.iter().map(|i| all[*i].size).collect();
    sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = *sizes.get(sizes.len() / 2).unwrap_or(&0.0);
    let p = pats();
    let mut marks: Vec<Mark> = Vec::new();
    for &gi in &its {
        let g = &all[gi];
        if !p.det_alone.as_ref().is_some_and(|r| r.is_match(&g.s)) || g.cx > vx0 + w * 0.85 {
            continue;
        }
        let mut score = 0.0f64;
        if !owns.is_empty()
            && its.iter().any(|&oi| {
                let o = &all[oi];
                oi != gi
                    && owns.iter().any(|s| *s == sheet_no_key(&o.s))
                    && o.cy < g.cy
                    && g.cy - o.cy < g.size * 3.0
                    && (o.cx - g.cx).abs() < g.size * 2.0
            })
        {
            score = 3.0;
        }
        let mut beside: Vec<usize> = its
            .iter()
            .filter(|&&oi| {
                let o = &all[oi];
                oi != gi && o.x0 > g.x1 && o.x0 - g.x1 < g.size * 6.0 && (o.cy - g.cy).abs() < g.size * 1.6 && is_wording(&o.s)
            })
            .copied()
            .collect();
        beside.sort_by(|a, b| {
            let da = (all[*a].cy - g.cy).abs();
            let db = (all[*b].cy - g.cy).abs();
            da.partial_cmp(&db)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(all[*b].size.partial_cmp(&all[*a].size).unwrap_or(std::cmp::Ordering::Equal))
        });
        if !beside.is_empty() && (score > 0.0 || g.size >= median * 1.3) {
            score += 1.0;
        }
        if score > 0.0 {
            marks.push(Mark { id: g.s.to_uppercase(), score, gi, title: beside.first().map(|i| all[*i].s.clone()).unwrap_or_default() });
        }
    }
    let top = marks.iter().map(|m| m.score).fold(0.0f64, f64::max);
    let mut by_id: Vec<Mark> = Vec::new();
    for m in marks.into_iter().filter(|m| top < 3.0 || m.score >= 3.0) {
        match by_id.iter().position(|x| x.id == m.id) {
            Some(i) => {
                let was = &by_id[i];
                if m.score > was.score || (m.score == was.score && all[m.gi].size > all[was.gi].size) {
                    by_id[i] = m;
                }
            }
            None => by_id.push(m),
        }
    }
    let mut out: Vec<(f64, f64, Value)> = Vec::new();
    for m in &by_id {
        let g = &all[m.gi];
        let left = g.x0 - 2.0 * g.size;
        let rights: Vec<f64> = by_id
            .iter()
            .filter(|o| o.gi != m.gi && all[o.gi].cx > g.cx + 2.0 * g.size && (all[o.gi].cy - g.cy).abs() < h * 0.25)
            .map(|o| all[o.gi].x0 - 2.0 * all[o.gi].size)
            .collect();
        let right = rights.iter().cloned().fold(f64::INFINITY, f64::min);
        let right = if rights.is_empty() { vx0 + w * 0.85 } else { right };
        let bottom = g.cy - 3.0 * g.size;
        let tops: Vec<f64> = by_id
            .iter()
            .filter(|o| o.gi != m.gi && all[o.gi].cy > g.cy + 3.0 * g.size && all[o.gi].cx < right && all[o.gi].cx > left - w * 0.05)
            .map(|o| all[o.gi].cy - 3.0 * all[o.gi].size)
            .collect();
        let top_y = if tops.is_empty() { vy1 - h * 0.02 } else { tops.iter().cloned().fold(f64::INFINITY, f64::min) };
        let mut bx = [
            clamp(left, vx0, vx1),
            clamp(bottom, vy0, vy1),
            clamp(right.min(left + w * 0.6), vx0, vx1),
            clamp(top_y.min(bottom + h * 0.7), vy0, vy1),
        ];
        if bx[2] - bx[0] < g.size * 4.0 {
            bx[2] = vx1.min(bx[0] + g.size * 20.0);
        }
        if bx[3] - bx[1] < g.size * 4.0 {
            bx[3] = vy1.min(bx[1] + g.size * 20.0);
        }
        let rounded: Vec<f64> = bx.iter().map(|v| js_round(*v * 100.0) / 100.0).collect();
        out.push((g.cx, g.cy, json!({ "id": m.id, "title": m.title, "at": [g.cx, g.cy], "box": rounded })));
    }
    out.sort_by(|a, b| {
        b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
    });
    out.into_iter().map(|(_, _, v)| v).collect()
}

fn target_of(sheets: &Value, pred: impl Fn(&Value) -> bool) -> Option<Value> {
    sheets.as_array().and_then(|a| a.iter().find(|s| pred(s)).cloned())
}

/// `resolveCallout(c, sheets, viewsOf, fixes)` → { target, view, status }.
pub fn resolve_callout(c: &Value, sheets: &Value, views_of: &dyn Fn(&str) -> Value, fixes: &Value) -> Value {
    let k = sheet_no_key(&val_text(c.get("no")));
    let fixed = fixes.as_object().and_then(|m| m.get(&k)).map(|v| val_text(Some(v))).unwrap_or_default();
    let mut target = if fixed.is_empty() { None } else { target_of(sheets, |s| val_text(s.get("key")) == fixed) };
    if target.is_none() {
        target = target_of(sheets, |s| sheet_no_key(&val_text(s.get("sheetNo"))) == k);
    }
    let Some(target) = target else {
        return json!({ "target": Value::Null, "view": Value::Null, "status": "no-sheet" });
    };
    let detail = val_text(c.get("detail"));
    if detail.is_empty() {
        return json!({ "target": target, "view": Value::Null, "status": "ok" });
    }
    let views = views_of(&val_text(target.get("key")));
    let view = views.as_array().and_then(|a| a.iter().find(|v| val_text(v.get("id")) == detail).cloned());
    match view {
        Some(v) => json!({ "target": target, "view": v, "status": "ok" }),
        None => json!({ "target": target, "view": Value::Null, "status": "no-view" }),
    }
}

/// `viewKey(v)`: a string that changes when the view moved (so a re-run updates it).
pub fn view_key(v: &Value) -> String {
    if !v.is_object() && v.is_null() {
        return String::new();
    }
    let id = val_text(v.get("id"));
    match v.get("box").and_then(Value::as_array) {
        Some(b) => {
            let parts: Vec<String> = b.iter().map(|n| js_round(n.as_f64().unwrap_or(f64::NAN)).to_string()).collect();
            format!("{}@{}", id, parts.join(","))
        }
        None => id,
    }
}

/// `linkViewFor(c, view)`: the markup's linkView { id, box, ref } (link.js cleanLinkView).
pub fn link_view_for(c: &Value, view: &Value) -> Value {
    let view_id = val_text(view.get("id"));
    let detail = val_text(c.get("detail"));
    let id = if view_id.is_empty() { if detail.is_empty() { String::new() } else { detail } } else { view_id };
    let box_ = match view.get("box").and_then(Value::as_array) {
        Some(b) => Value::Array(b.clone()),
        None => Value::Null,
    };
    let raw = val_text(c.get("ref"));
    let collapsed: Vec<&str> = raw.split(|c: char| c.is_whitespace()).filter(|p| !p.is_empty()).collect();
    let ref_ = slice16(&collapsed.join(" "), 40);
    json!({ "id": id, "box": box_, "ref": ref_ })
}

fn box_of(v: &Value) -> Option<[f64; 4]> {
    let a = v.as_array()?;
    if a.len() < 4 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?, a[3].as_f64()?])
}

/// `planLinks(rows, existing)`: each row gets `existing` (the markup id) and `action` (and `pickedView`).
pub fn plan_links(rows: &mut Value, existing: &Value) -> Value {
    let list: Vec<Value> = existing.as_array().cloned().unwrap_or_default();
    let Some(arr) = rows.as_array_mut() else {
        return json!([]);
    };
    for r in arr.iter_mut() {
        let Some(Some(bx)) = r.get("box").map(box_of) else { continue };
        let cx = (bx[0] + bx[2]) / 2.0;
        let cy = (bx[1] + bx[3]) / 2.0;
        let ex: Option<&Value> = list
            .iter()
            .find(|m| box_of(m.get("box").unwrap_or(&Value::Null)).is_some_and(|b| cx >= b[0] && cx <= b[2] && cy >= b[1] && cy <= b[3]));
        let ex_id = ex.map(|m| m.get("id").cloned().unwrap_or(Value::Null)).unwrap_or(Value::Null);
        let lv_ref = ex.and_then(|m| m.get("linkView")).and_then(|lv| lv.get("ref")).map(|v| val_text(Some(v)));
        let status = val_text(r.get("status"));
        let target = r.get("target").cloned().unwrap_or(Value::Null);
        let detail = val_text(r.get("detail"));
        let mut picked_slot: Option<String> = None;
        let action: String = if let Some(m) = ex {
            let lv = m.get("linkView").cloned().unwrap_or(Value::Null);
            let lv_id = val_text(lv.get("id"));
            let lv_ref_ok = lv_ref.as_deref().is_some_and(|s| !s.is_empty());
            let resolves = m.get("resolves").is_some_and(|v| truthy(Some(v)));
            let link = m.get("link").cloned().unwrap_or(Value::Null);
            if !lv_ref_ok {
                "hand".to_string()
            } else {
                // a view the person picked by hand for a callout whose own view was not found: remembered across re-runs
                let picked = if status != "ok" && !lv_id.is_empty() && lv_id != detail { lv_id.clone() } else { String::new() };
                let tname = if target.is_null() { String::new() } else { val_text(target.get("sheetNo")) };
                let tname = if tname.is_empty() { val_text(target.get("title")) } else { tname };
                let a = if target.is_null() {
                    if resolves { "keep" } else { "broken" }
                } else if !picked.is_empty() && resolves && sheet_no_key(&val_text(Some(&link))) == sheet_no_key(&tname) {
                    "keep"
                } else {
                    let view_id = target_view_key(r);
                    let same = sheet_no_key(&val_text(Some(&link))) == sheet_no_key(&tname)
                        && resolves
                        && view_key(&lv) == view_key(&json!({ "id": view_id.0, "box": view_id.1 }));
                    if same { "keep" } else { "update" }
                };
                picked_slot = Some(picked);
                a.to_string()
            }
        } else if !target.is_null() {
            "new".to_string()
        } else {
            "miss".to_string()
        };
        let picked_set = picked_slot;

        if let Some(m) = r.as_object_mut() {
            m.insert("existing".into(), ex_id);
            if let Some(pv) = picked_set {
                m.insert("pickedView".into(), Value::from(pv));
            }
            m.insert("action".into(), Value::from(action));
        }
    }
    rows.clone()
}

/// For `planLinks`: the view key parts of a row's resolved view (id and box, else the callout's detail).
fn target_view_key(r: &Value) -> (String, Value) {
    match r.get("view").filter(|v| v.is_object()) {
        Some(v) => (val_text(v.get("id")), v.get("box").cloned().unwrap_or(Value::Null)),
        None => (val_text(r.get("detail")), Value::Null),
    }
}
