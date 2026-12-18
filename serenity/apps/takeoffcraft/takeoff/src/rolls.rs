//! `quantities/rolls.js` — wallpaper sold in rolls: the strips a room takes and a cutting plan roll by roll (0.13 MW.53).
//! Host-free, no DOM; lengths in the host's unit (mm). Canonical in lib/quantities/.
//!
//! A finish of kind 'sheet' may carry rolls: { width, length, repeat (0 = none), match: 'none' | 'straight' | 'half', trim }.
//!
//! THE RULE (stated in the schedule's note; deterministic):
//!   strips     the room's walls are walked from the start corner (the start edge, default the first), round the corners,
//!              in strips one roll wide: the strip's place is the stretch [k × width, (k + 1) × width] of the walk. Walls
//!              another finish takes whole (a zone covering the full height) end the walk; a new walk starts after them.
//!              The last strip of a walk is counted whole. A strip is as long as the height the finish covers plus trim.
//!   openings   a strip lying wholly within a door is one short piece above it (room height − door head + trim); wholly
//!              within a window, two pieces: above it and below it to the sill (sill + trim). A strip only partly
//!              meeting an opening, or running round a corner, is full length. Where a zone covers part of the wall's
//!              height, the strip is cut to the height it leaves and no opening shortens it.
//!   matching   a full strip starts on a roll at the next mark that fits the pattern: any point (repeat 0 or match none),
//!              a multiple of the repeat (straight), or, for half-drop, a multiple of the repeat for even strips and a
//!              multiple plus half a repeat for odd strips.
//!   cutting    full strips are cut first, in wall order, each from the roll in use, and a new roll is opened when the
//!              next one does not fit. Then every short piece in the same order is tried in what is left at the end of
//!              the earlier rolls, from the first roll on, at a mark of its strip's kind; if none fits it opens a new roll.
//!   count      rolls = rolls opened; used = the pieces' lengths; waste = rolls × roll length − used.
//!
//!   strips_for(room, finish, start_edge, zones) → { strips: [{ col, room, wall, kind: 'full'|'above'|'below', length,
//!       phase }], columns, short }
//!   cut_plan(strips, rolls) → { ok: true, rolls: [{ n, pieces: [{ strip, label, room, wall, kind, length, at }], left }],
//!       count, used, waste, wastePct } | { ok: false, error: { code: 'roll_short', need, have } }
//!   clean_rolls(raw) → rolls | null

use crate::jv;
use serde_json::{Map, Value, json};

pub const MATCHES: [&str; 3] = ["none", "straight", "half"];
const EPS: f64 = 1e-6;

fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn pos(v: Option<&Value>, max: f64) -> bool {
    match v.and_then(Value::as_f64) {
        Some(x) => x.is_finite() && x > 0.0 && x <= max,
        None => false,
    }
}

fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

/// `cleanRolls(r)`: a roll's description as the document keeps it, or null when it is not one.
pub fn clean_rolls(r: &Value) -> Value {
    if !r.is_object() {
        return Value::Null;
    }
    if !pos(r.get("width"), 1e5) || !pos(r.get("length"), 1e8) {
        return Value::Null;
    }
    let m = match r.get("match") {
        None => Value::from("none"),
        Some(v) => v.clone(),
    };
    let ms = m.as_str().unwrap_or("\u{0}");
    let repeat = match r.get("repeat") {
        None | Some(Value::Null) => Some(0.0),
        Some(v) => v.as_f64(),
    };
    let trim = match r.get("trim") {
        None | Some(Value::Null) => Some(0.0),
        Some(v) => v.as_f64(),
    };
    let (Some(rp), Some(tr)) = (repeat, trim) else {
        return Value::Null;
    };
    if !MATCHES.contains(&ms) || !(rp.is_finite() && rp >= 0.0 && rp <= 1e5) || !(tr.is_finite() && tr >= 0.0 && tr <= 1e5) {
        return Value::Null;
    }
    json!({ "width": num(r.get("width")), "length": num(r.get("length")), "repeat": rp, "match": ms, "trim": tr })
}

/// `freeHeight(H, bands)`: the height a wall keeps free of the zones' bands.
fn free_height(h: f64, bands: &[(f64, f64)]) -> f64 {
    let mut list: Vec<(f64, f64)> = bands.iter().map(|(a, b)| (a.max(0.0), b.min(h))).filter(|(a, b)| b > a).collect();
    list.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut covered = 0.0f64;
    let mut end = 0.0f64;
    for (a, b) in list {
        let from = a.max(end);
        if b > from {
            covered += b - from;
            end = b;
        }
    }
    (h - covered).max(0.0)
}

struct Edge {
    wall: Value,
    length: f64,
    openings: Vec<Value>,
}

/// `stripsFor(room, finish, { startEdge, zones })`.
pub fn strips_for(room: &Value, finish: &Value, start_edge: f64, zones: &Value) -> Value {
    let rolls = finish.get("rolls").cloned().unwrap_or(Value::Null);
    let mut strips: Vec<Value> = Vec::new();
    let empty = json!({ "strips": [], "columns": 0, "short": 0 });
    let edges_v: Vec<Value> = room.get("edges").and_then(Value::as_array).cloned().unwrap_or_default();
    if rolls.is_null() || edges_v.is_empty() {
        return empty;
    }
    let width = num(rolls.get("width"));
    let trim = match rolls.get("trim") {
        None | Some(Value::Null) => 0.0,
        Some(v) => v.as_f64().unwrap_or(0.0),
    };
    let match_ = rolls.get("match").and_then(Value::as_str).unwrap_or("");
    let n = edges_v.len();
    let first = if start_edge.is_finite() && start_edge.fract() == 0.0 && start_edge > 0.0 && (start_edge as usize) < n {
        start_edge as usize
    } else {
        0
    };
    struct Walk {
        e: Edge,
        h: f64,
        free: f64,
        partial: bool,
    }
    let mut walk: Vec<Walk> = Vec::new();
    for i in 0..n {
        let e = &edges_v[(first + i) % n];
        let eh = num(e.get("height"));
        let room_h = num(room.get("height"));
        let h = if eh > 0.0 { room_h.min(eh) } else { room_h };
        let elen = num(e.get("length"));
        if !(elen > 0.0) || !(h > 0.0) {
            walk.push(Walk { e: Edge { wall: Value::Null, length: elen, openings: Vec::new() }, h: 0.0, free: 0.0, partial: false });
            continue;
        }
        let wall = e.get("wall").cloned().unwrap_or(Value::Null);
        let mine: Vec<&Value> = zones
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|z| match z.get("walls") {
                        Some(w) if truthy(Some(w)) => {
                            !wall.is_null()
                                && w.as_array().is_some_and(|ws| ws.iter().any(|x| jv::to_string(Some(x)) == jv::to_string(Some(&wall))))
                        }
                        _ => true,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let bands: Vec<(f64, f64)> = mine
            .iter()
            .map(|z| {
                let from = match z.get("from") {
                    Some(v) if truthy(Some(v)) => num(Some(v)),
                    _ => 0.0,
                };
                (from, num(z.get("to")))
            })
            .collect();
        let free = free_height(h, &bands);
        let openings = e.get("openings").and_then(Value::as_array).cloned().unwrap_or_default();
        walk.push(Walk { e: Edge { wall, length: elen, openings }, h, free, partial: free < h - EPS });
    }
    let mut col = 0i64;
    let mut i = 0usize;
    while i < walk.len() {
        if !(walk[i].free > EPS) {
            i += 1;
            continue;
        }
        let mut j = i;
        let mut total = 0.0f64;
        let mut spans: Vec<(usize, f64, f64)> = Vec::new();
        while j < walk.len() && walk[j].free > EPS {
            spans.push((j, total, total + walk[j].e.length));
            total += walk[j].e.length;
            j += 1;
        }
        let count = ((total / width - EPS).ceil()).max(1.0);
        let mut k = 0i64;
        while (k as f64) < count {
            let s0 = k as f64 * width;
            let s1 = total.min((k as f64 + 1.0) * width);
            let sp = spans
                .iter()
                .find(|(_, from, to)| s0 >= *from - EPS && s0 < *to - EPS)
                .or_else(|| spans.last())
                .cloned()
                .unwrap_or((i, 0.0, total));
            let base_phase = if match_ == "half" && col % 2 == 1 { 1 } else { 0 };
            let base_room = room.get("key").cloned().unwrap_or(Value::Null);
            let base_wall = walk[sp.0].e.wall.clone();
            let col_val = col;
            let push = |strips: &mut Vec<Value>, kind: &str, len: f64| {
                strips.push(json!({
                    "col": col_val,
                    "room": base_room.clone(),
                    "wall": base_wall.clone(),
                    "phase": base_phase,
                    "kind": kind,
                    "length": len,
                }));
            };
            col += 1;
            let full = |strips: &mut Vec<Value>| push(strips, "full", walk[sp.0].free + trim);
            if walk[sp.0].partial || s1 > sp.2 + EPS {
                full(&mut strips);
                k += 1;
                continue;
            }
            let within_hit = walk[sp.0].e.openings.iter().find(|o| {
                let off = num(o.get("offset"));
                let ow = num(o.get("width"));
                s0 >= sp.1 + off - EPS && s1 <= sp.1 + off + ow + EPS
            });
            let Some(hit) = within_hit else {
                full(&mut strips);
                k += 1;
                continue;
            };
            let sill = match hit.get("sill") {
                Some(v) if truthy(Some(v)) => num(Some(v)),
                _ => 0.0,
            };
            let above = walk[sp.0].h - (sill + num(hit.get("height")));
            let below = if truthy(hit.get("door")) { 0.0 } else { sill };
            if above > EPS {
                push(&mut strips, "above", above + trim);
            }
            if below > EPS {
                push(&mut strips, "below", below + trim);
            }
            k += 1;
        }
        i = j;
    }
    let short = strips.iter().filter(|s| s.get("kind").and_then(Value::as_str) != Some("full")).count();
    json!({ "strips": strips, "columns": col, "short": short })
}

struct Roll {
    n: usize,
    pieces: Vec<Value>,
    cursor: f64,
}

/// `cutPlan(strips, rolls)`.
pub fn cut_plan(strips: &Value, rolls: &Value) -> Value {
    let ss: Vec<Value> = strips.as_array().cloned().unwrap_or_default();
    let l = num(rolls.get("length"));
    let match_ = rolls.get("match").and_then(Value::as_str).unwrap_or("");
    let rep = if match_ == "none" { 0.0 } else { num(rolls.get("repeat")).max(0.0).min(f64::MAX) };
    let need = ss.iter().map(|s| num(s.get("length"))).fold(0.0f64, f64::max).max(0.0);
    if need > l + EPS {
        return json!({ "ok": false, "error": { "code": "roll_short", "need": need, "have": l } });
    }
    let mark_of = |cursor: f64, s: &Value| -> f64 {
        if !(rep > 0.0) {
            return cursor;
        }
        let phase = if match_ == "half" && truthy(s.get("phase")) { rep / 2.0 } else { 0.0 };
        phase + ((cursor - phase) / rep - EPS).ceil().max(0.0) * rep
    };
    let mut list: Vec<Roll> = Vec::new();
    let fits = |r: Option<&Roll>, s: &Value| -> Option<f64> {
        let cursor = r.map(|x| x.cursor).unwrap_or(0.0);
        let at = mark_of(cursor, s);
        if at + num(s.get("length")) <= l + EPS { Some(at) } else { None }
    };
    let put = |r: &mut Roll, s: &Value, at: f64| {
        let col = num(s.get("col"));
        let kind = s.get("kind").and_then(Value::as_str).unwrap_or("full");
        let label = format!(
            "{}{}",
            col + 1.0,
            match kind {
                "above" => " ↑",
                "below" => " ↓",
                _ => "",
            }
        );
        r.pieces.push(json!({
            "strip": s.get("col").cloned().unwrap_or(Value::Null),
            "label": label,
            "room": s.get("room").cloned().unwrap_or(Value::Null),
            "wall": s.get("wall").cloned().unwrap_or(Value::Null),
            "kind": kind,
            "length": s.get("length").cloned().unwrap_or(Value::Null),
            "at": at,
        }));
        r.cursor = at + num(s.get("length"));
    };
    for s in ss.iter().filter(|s| s.get("kind").and_then(Value::as_str) == Some("full")) {
        if list.is_empty() {
            list.push(Roll { n: 1, pieces: Vec::new(), cursor: 0.0 });
        }
        let mut at = fits(list.last(), s);
        if at.is_none() {
            list.push(Roll { n: list.len() + 1, pieces: Vec::new(), cursor: 0.0 });
            at = fits(list.last(), s);
        }
        if let Some(a) = at {
            let last = list.len() - 1;
            if let Some(rr) = list.get_mut(last) {
                put(rr, s, a);
            }
        }
    }
    for s in ss.iter().filter(|s| s.get("kind").and_then(Value::as_str) != Some("full")) {
        let mut done = false;
        for r in list.iter_mut() {
            if let Some(at) = fits(Some(r), s) {
                put(r, s, at);
                done = true;
                break;
            }
        }
        if !done {
            list.push(Roll { n: list.len() + 1, pieces: Vec::new(), cursor: 0.0 });
            let at = fits(list.last(), s).unwrap_or(0.0);
            if let Some(rr) = list.last_mut() {
                put(rr, s, at);
            }
        }
    }
    let used: f64 = ss.iter().map(|s| num(s.get("length"))).sum();
    let total = list.len() as f64 * l;
    let mut rj: Vec<Value> = Vec::new();
    for r in &list {
        rj.push(json!({ "n": r.n, "pieces": r.pieces, "left": l - r.cursor }));
    }
    let mut m = Map::new();
    m.insert("ok".into(), Value::Bool(true));
    m.insert("rolls".into(), Value::Array(rj));
    m.insert("count".into(), Value::from(list.len()));
    m.insert("used".into(), Value::from(used));
    m.insert("waste".into(), Value::from(total - used));
    m.insert("wastePct".into(), Value::from(if total > 0.0 { (total - used) / total * 100.0 } else { 0.0 }));
    Value::Object(m)
}
