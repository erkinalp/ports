//! `quantities/finishes.js` — the ONE finishes model: what covers the floor, the walls and the ceiling of each room, and
//! what that takes (0.10 BK.29, BK.39, BK.47). Host-free; imports only rolls/casings/rules beside it; one unit in and
//! the same unit out (mm, mm², mm³). Canonical in lib/quantities/.
//!
//! THE DOCUMENT a project keeps (property set CadCraft_Finishes on IfcProject):
//!   { format: 'cadcraft-finishes', version: 1,
//!     finishes: [{ id, name, kind: 'tile' | 'sheet' | 'coat' | 'board', thickness, code?,
//!                  tile?: { length, width, joint, waste, offcuts?, directed?, density?, adhesive?, pack? },
//!                  coat?: { coats, primer, cover, primerCover, cans, waste }, rolls?: { … }, substrate?: { name, thickness } }],
//!     rooms: { <room key>: { floor?, walls?, ceiling?: finish id, skirting?: { name, height }, start?, pattern? } },
//!     casings?: casings settings (written only when door casings are counted),
//!     zones: [{ id, name, room, surface: 'wall' | 'floor' | 'ceiling', finish, from?, to?, walls?, area? }] }
//!
//! WHAT IS MEASURED (stated in the schedules' note):
//!   wall      each stretch of wall on the room's side: its length × the height the finish covers, less the doors and
//!             windows in that stretch (the part inside the covered height); the project's method decides which openings
//!             are too small to deduct ('finish.wall'), tested on the part inside the covered height.
//!   floor     the room inside its wall faces, less the islands inside it. ceiling: the same, by 'finish.ceiling'.
//!   skirting  the room's wall length less the width of its doors (less the casing width when casings are counted).
//!   tiles     laid as a grid from the lowest corner of the surface's box, one joint between tiles; a tile wholly on the
//!             surface is whole, a tile partly on it is a cut tile; tiles to order = (whole + cut) × (1 + waste), rounded
//!             up; a surface with typed zones taken out, or over CELL_LIMIT tiles, is counted from its area and `estimated`.
//!   substrate volume = net area × the substrate's thickness; the finish's own volume = net area × its thickness.
//!   offcuts   one pool of leftovers per finish, over its surfaces in order, the largest cuts of a surface first: a cut
//!             piece is taken from a leftover large enough in both directions, one joint lost to the saw; a tile is turned
//!             a quarter only when it has no marked direction; each piece taken that way is one tile saved.
//!   grout     joint length (from the set-out when the host's set_out is handed in, else from the area) × joint width ×
//!             the finish's thickness; kg = litres × the typed density (default 1.6).
//!   adhesive  net area × the typed rate (default 4); spacers at the joint crossings (else from the area); pack default 100.
//!   paint     litres = net area × coats ÷ coverage × (1 + waste); primer = one coat at its own coverage; cans = the
//!             fewest that cover the litres, and of those the ones that leave least over.
//!
//!   clean_finishes(raw) → { doc, errors: [{ code, at }] } · empty_finishes() · finish_by_id(doc, id)
//!   tile_count({ outer, holes, tile }) → { whole, cut, cells, estimated } · tiles_to_order({ whole, cut }, wastePct)
//!   surface_of(finish, measure, { outer, holes, estimate, pattern, set_out }) → { gross, deductions, net, tiles,
//!       substrate, volume, materials?|paint? }
//!   room_finishes(doc, rooms, { rules, set_out }) → { rows, totals }
//!   clean_coat(raw) · fewest_cans(litres, sizes) · offcut_pool(tile) · sum_materials(rows) · sum_paint(rows, finish)

use crate::casings::clean_casings;
use crate::jv;
use crate::rolls::clean_rolls;
use crate::rules::{add_measures, deducts, measure, outline_area, wall_side};
use serde_json::{Map, Value, json};

pub const FINISH_FORMAT: &str = "cadcraft-finishes";
pub const FINISH_VERSION: f64 = 1.0;
pub const FINISH_KINDS: [&str; 4] = ["tile", "sheet", "coat", "board"];
pub const SURFACES: [&str; 3] = ["floor", "wall", "ceiling"];
pub const LIMITS_FINISHES: usize = 500;
pub const LIMITS_ZONES: usize = 2000;
pub const LIMITS_ROOMS: usize = 20000;
pub const LIMITS_NAME: usize = 80;
pub const LIMITS_ID: usize = 64;
pub const LIMITS_WALLS: usize = 200;
pub const CELL_LIMIT: f64 = 250000.0;
pub const FLOOR_PATTERNS: [&str; 2] = ["brick", "diagonal"];
pub const TILE_DEFAULT_DENSITY: f64 = 1.6;
pub const TILE_DEFAULT_ADHESIVE: f64 = 4.0;
pub const TILE_DEFAULT_PACK: f64 = 100.0;
pub const COAT_DEFAULT_COATS: f64 = 2.0;
pub const COAT_DEFAULT_COVER: f64 = 10.0;
pub const COAT_DEFAULT_PRIMER_COVER: f64 = 8.0;
pub const COAT_DEFAULT_CANS: [f64; 2] = [2.5, 10.0];
pub const CAN_SIZES: usize = 6;
pub const FINISH_RULES: [&str; 6] = ["wall", "floor", "ceiling", "skirting", "tiles", "substrate"];

fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

fn tidy(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    };
    let rep: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    let collapsed = rep.split_whitespace().collect::<Vec<_>>().join(" ");
    cc_m3d::js::slice16(collapsed.trim(), max)
}

fn pos(v: Option<&Value>, max: f64) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x > 0.0 && *x <= max)
}

fn zero_pos(v: Option<&Value>, max: f64) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0 && *x <= max)
}

fn id_ok(s: &str) -> bool {
    let b: Vec<char> = s.chars().collect();
    if b.is_empty() || b.len() > LIMITS_ID {
        return false;
    }
    b.iter().all(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$' || *c == '.' || *c == ':' || *c == '-')
}

fn plain(v: Option<&Value>) -> bool {
    v.is_some_and(|x| x.is_object())
}

fn num_of(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `emptyFinishes()`.
pub fn empty_finishes() -> Value {
    json!({ "format": FINISH_FORMAT, "version": FINISH_VERSION, "finishes": [], "rooms": {}, "zones": [] })
}

/// `finishById(doc, id)`.
pub fn finish_by_id(doc: &Value, id: &str) -> Value {
    doc.get("finishes")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|f| f.get("id").and_then(Value::as_str) == Some(id)))
        .cloned()
        .unwrap_or(Value::Null)
}

/// The paint figures of a coat finish, or null when something typed cannot be used.
pub fn clean_coat(raw: &Value) -> Value {
    if !raw.is_object() {
        return Value::Null;
    }
    let coats_f = raw.get("coats").and_then(Value::as_f64).unwrap_or(COAT_DEFAULT_COATS);
    let coats_ok = raw.get("coats").and_then(Value::as_f64).is_some_and(|c| c.fract() == 0.0 && (1.0..=20.0).contains(&c));
    let coats = if raw.get("coats").is_some_and(|v| !v.is_null()) { coats_f } else { COAT_DEFAULT_COATS };
    let cover = raw.get("cover").and_then(Value::as_f64).filter(|c| *c > 0.0 && *c <= 1000.0).unwrap_or(COAT_DEFAULT_COVER);
    let primer_cover =
        raw.get("primerCover").and_then(Value::as_f64).filter(|c| *c > 0.0 && *c <= 1000.0).unwrap_or(COAT_DEFAULT_PRIMER_COVER);
    let waste = raw.get("waste").and_then(Value::as_f64).filter(|c| *c >= 0.0 && *c <= 100.0).unwrap_or(0.0);
    let cover_given_ok = raw.get("cover").map(|v| v.is_null() || pos(Some(v), 1000.0).is_some()).unwrap_or(true);
    let pc_given_ok = raw.get("primerCover").map(|v| v.is_null() || pos(Some(v), 1000.0).is_some()).unwrap_or(true);
    let waste_given_ok = raw.get("waste").map(|v| v.is_null() || zero_pos(Some(v), 100.0).is_some()).unwrap_or(true);
    let cans_v = raw.get("cans");
    let cans: Vec<f64> = match cans_v {
        None | Some(Value::Null) => COAT_DEFAULT_CANS.to_vec(),
        Some(Value::Array(a)) => {
            if a.is_empty() || a.len() > CAN_SIZES {
                return Value::Null;
            }
            let mut out: Vec<f64> = Vec::new();
            for v in a {
                let Some(x) = v.as_f64().filter(|x| x.is_finite() && *x > 0.0 && *x <= 10000.0) else { return Value::Null };
                if !(x >= 0.05) {
                    return Value::Null;
                }
                if !out.contains(&x) {
                    out.push(x);
                }
            }
            out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            out
        }
        _ => return Value::Null,
    };
    if !coats_ok || !cover_given_ok || !pc_given_ok || !waste_given_ok {
        return Value::Null;
    }
    json!({ "coats": coats, "primer": raw.get("primer") == Some(&Value::Bool(true)), "cover": cover, "primerCover": primer_cover, "cans": cans, "waste": waste })
}

/// The fewest cans that hold `litres`, and of those the ones with least over → [{ size, n }] largest first.
pub fn fewest_cans(litres: f64, sizes: &Value) -> Vec<Value> {
    let mut list: Vec<f64> = Vec::new();
    for s in sizes.as_array().cloned().unwrap_or_default() {
        if let Some(x) = s.as_f64().filter(|x| x.is_finite() && *x > 0.0) {
            if !list.contains(&x) {
                list.push(x);
            }
        }
    }
    list.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    if !(litres > 1e-9) || list.is_empty() {
        return Vec::new();
    }
    let big = list[0];
    let eps = 1e-9 * 1.0f64.max(litres);
    let n = ((litres - eps) / big).ceil();
    let n = if n.is_finite() { n.max(0.0) } else { 0.0 };
    let free = n.min(12.0);
    let base = (n - free) * big;
    let mut best: Option<(f64, Vec<f64>)> = None;
    let mut pick = vec![0.0f64; list.len()];
    fn walk(i: usize, left: f64, total: f64, list: &[f64], litres: f64, eps: f64, pick: &mut Vec<f64>, best: &mut Option<(f64, Vec<f64>)>) {
        if i == list.len() - 1 {
            pick[i] = left;
            let sum = total + left * list[i];
            if sum + eps >= litres && best.as_ref().map(|b| sum < b.0 - eps).unwrap_or(true) {
                *best = Some((sum, pick.clone()));
            }
            return;
        }
        let mut k = left;
        while k >= 0.0 {
            pick[i] = k;
            walk(i + 1, left - k, total + k * list[i], list, litres, eps, pick, best);
            k -= 1.0;
        }
    }
    walk(0, free, base, &list, litres, eps, &mut pick, &mut best);
    let Some((_, bp)) = best else { return Vec::new() };
    let mut counts = bp;
    if !counts.is_empty() {
        counts[0] += n - free;
    }
    list.iter().enumerate().filter(|(i, _)| counts[*i] > 0.0).map(|(i, size)| json!({ "size": *size, "n": counts[i] })).collect()
}

// ---- tiles: polygon area and clipping ----

fn poly_area(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0f64;
    let n = p.len();
    for i in 0..n {
        let a = p[i];
        let b = p[(i + 1) % n];
        s += a[0] * b[1] - a[1] * b[0];
    }
    s.abs() / 2.0
}

fn pts_of(v: &Value) -> Vec<[f64; 2]> {
    v.as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|p| {
            let a = p.as_array()?;
            Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
        })
        .collect()
}

fn clip_area(poly: &[[f64; 2]], x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let mut p: Vec<[f64; 2]> = poly.to_vec();
    let cut = |p: &mut Vec<[f64; 2]>, inside: &dyn Fn(&[f64; 2]) -> bool, cross: &dyn Fn(&[f64; 2], &[f64; 2]) -> [f64; 2]| {
        let mut out: Vec<[f64; 2]> = Vec::new();
        let n = p.len();
        for i in 0..n {
            let a = p[i];
            let b = p[(i + 1) % n];
            let ia = inside(&a);
            let ib = inside(&b);
            if ia {
                out.push(a);
            }
            if ia != ib {
                out.push(cross(&a, &b));
            }
        }
        *p = out;
    };
    let at_x = |x: f64| -> Box<dyn Fn(&[f64; 2], &[f64; 2]) -> [f64; 2]> {
        Box::new(move |a: &[f64; 2], b: &[f64; 2]| {
            let t = if b[0] != a[0] { (x - a[0]) / (b[0] - a[0]) } else { 0.0 };
            [x, a[1] + (b[1] - a[1]) * t]
        })
    };
    let at_y = |y: f64| -> Box<dyn Fn(&[f64; 2], &[f64; 2]) -> [f64; 2]> {
        Box::new(move |a: &[f64; 2], b: &[f64; 2]| {
            let t = if b[1] != a[1] { (y - a[1]) / (b[1] - a[1]) } else { 0.0 };
            [a[0] + (b[0] - a[0]) * t, y]
        })
    };
    cut(&mut p, &|q: &[f64; 2]| q[0] >= x0, &*at_x(x0));
    if p.len() < 3 {
        return 0.0;
    }
    cut(&mut p, &|q: &[f64; 2]| q[0] <= x1, &*at_x(x1));
    if p.len() < 3 {
        return 0.0;
    }
    cut(&mut p, &|q: &[f64; 2]| q[1] >= y0, &*at_y(y0));
    if p.len() < 3 {
        return 0.0;
    }
    cut(&mut p, &|q: &[f64; 2]| q[1] <= y1, &*at_y(y1));
    if p.len() < 3 {
        return 0.0;
    }
    poly_area(&p)
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// Whole and cut tiles on a surface: `outer` its outline, `holes` what is cut out of it (point lists in the surface plane).
pub fn tile_count(args: &Value) -> Value {
    let none = json!({ "whole": 0, "cut": 0, "cells": 0, "estimated": false });
    let outer = args.get("outer").and_then(Value::as_array).cloned().unwrap_or_default();
    let tile = args.get("tile").cloned().unwrap_or(Value::Null);
    if outer.len() < 3
        || !tile.is_object()
        || !pos(tile.get("length"), f64::MAX).is_some()
        || !(num_of(tile.get("length")) > 0.0)
        || !(num_of(tile.get("width")) > 0.0)
    {
        return none;
    }
    let tlen = num_of(tile.get("length"));
    let twid = num_of(tile.get("width"));
    let j = if num_of(tile.get("joint")) > 0.0 { num_of(tile.get("joint")) } else { 0.0 };
    let px = tlen + j;
    let py = twid + j;
    let outer_pts = pts_of(&Value::Array(outer));
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for q in &outer_pts {
        x0 = x0.min(q[0]);
        y0 = y0.min(q[1]);
        x1 = x1.max(q[0]);
        y1 = y1.max(q[1]);
    }
    let eps = 1e-6 * px.max(py);
    let nx = (((x1 - x0 - eps) / px).ceil()).max(1.0);
    let ny = (((y1 - y0 - eps) / py).ceil()).max(1.0);
    let full = tlen * twid;
    if nx * ny > CELL_LIMIT {
        let holes: Vec<Vec<[f64; 2]>> =
            args.get("holes").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|h| pts_of(h)).collect();
        let net = (poly_area(&outer_pts) - holes.iter().map(|h| poly_area(h)).sum::<f64>()).max(0.0);
        return json!({ "whole": 0, "cut": (net / (px * py)).ceil(), "cells": nx * ny, "estimated": true });
    }
    let tiny = full * 1e-6;
    let holes: Vec<Vec<[f64; 2]>> =
        args.get("holes").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|h| pts_of(h)).collect();
    let mut whole = 0u32;
    let mut cut = 0u32;
    let mut iy = 0i64;
    while (iy as f64) < ny {
        let mut ix = 0i64;
        while (ix as f64) < nx {
            let ax = x0 + ix as f64 * px;
            let ay = y0 + iy as f64 * py;
            let bx = ax + tlen;
            let by = ay + twid;
            let mut a = clip_area(&outer_pts, ax, ay, bx, by);
            if a <= tiny {
                ix += 1;
                continue;
            }
            for h in &holes {
                if a <= tiny {
                    break;
                }
                a -= clip_area(h, ax, ay, bx, by);
            }
            if a <= tiny {
                ix += 1;
                continue;
            }
            if a >= full - tiny {
                whole += 1;
            } else {
                cut += 1;
            }
            ix += 1;
        }
        iy += 1;
    }
    json!({ "whole": whole, "cut": cut, "cells": nx * ny, "estimated": false })
}

/// `tilesToOrder({ whole, cut }, wastePct)`.
pub fn tiles_to_order(count: &Value, waste_pct: f64) -> f64 {
    let whole = num_of(count.get("whole"));
    let cut = num_of(count.get("cut"));
    let w = if waste_pct > 0.0 { waste_pct } else { 0.0 };
    ((whole + cut) * (1.0 + w / 100.0) - 1e-9).ceil()
}

/// Leftovers of one tile: `take(pieces)` → how many cut pieces came out of a leftover instead of a new tile.
pub struct OffcutPool {
    w: f64,
    h: f64,
    joint: f64,
    eps: f64,
    directed: bool,
    free: Vec<[f64; 2]>,
}

impl OffcutPool {
    pub fn take(&mut self, pieces: &Value) -> f64 {
        let mut saved = 0.0f64;
        let mut list: Vec<(f64, f64)> = pieces
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|p| Some((p.get("w")?.as_f64()?, p.get("h")?.as_f64()?)))
            .collect();
        list.sort_by(|a, b| {
            let ca = b.0 * b.1 - a.0 * a.1;
            if ca != 0.0 {
                ca.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                (b.0 - a.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            }
        });
        let eps = self.eps;
        let fits = |r: [f64; 2], w: f64, h: f64| w <= r[0] + eps && h <= r[1] + eps;
        for (pw, ph) in list {
            let mut at: i64 = -1;
            let mut turned = false;
            for i in 0..self.free.len() {
                let r = self.free[i];
                let straight = fits(r, pw, ph);
                let other = !self.directed && fits(r, ph, pw);
                if !straight && !other {
                    continue;
                }
                if at < 0 || r[0] * r[1] < self.free[at as usize][0] * self.free[at as usize][1] {
                    at = i as i64;
                    turned = !straight;
                }
            }
            let from: [f64; 2] = if at < 0 {
                [self.w, self.h]
            } else {
                let r = self.free.remove(at as usize);
                saved += 1.0;
                r
            };
            let (cw, ch) = if turned { (ph, pw) } else { (pw, ph) };
            self.split(from, cw, ch);
        }
        saved
    }

    fn keep(&mut self, w: f64, h: f64) {
        if w > self.eps && h > self.eps {
            self.free.push([w, h]);
        }
    }

    fn split(&mut self, r: [f64; 2], w: f64, h: f64) {
        let rw = r[0] - w - self.joint;
        let rh = r[1] - h - self.joint;
        if (rw * r[1]).max(w * rh) >= (rw * h).max(r[0] * rh) {
            self.keep(rw, r[1]);
            self.keep(w, rh);
        } else {
            self.keep(rw, h);
            self.keep(r[0], rh);
        }
    }
}

/// `offcutPool(tile)`.
pub fn offcut_pool(tile: &Value) -> OffcutPool {
    let length = num_of(tile.get("length"));
    let width = num_of(tile.get("width"));
    OffcutPool {
        w: length,
        h: width,
        joint: if num_of(tile.get("joint")) > 0.0 { num_of(tile.get("joint")) } else { 0.0 },
        eps: 1e-6 * length.max(width),
        directed: tile.get("directed") == Some(&Value::Bool(true)),
        free: Vec::new(),
    }
}

/// `cleanFinishes(raw)` → { doc, errors: [{ code, at }] }.
pub fn clean_finishes(raw: &Value) -> Value {
    let mut doc = empty_finishes();
    let mut errors: Vec<Value> = Vec::new();
    let bad = |errors: &mut Vec<Value>, code: &str, at: String| errors.push(json!({ "code": code, "at": at }));
    if !raw.is_object() {
        return json!({ "doc": doc, "errors": errors });
    }
    if let Some(fmt) = raw.get("format") {
        if fmt.as_str() != Some(FINISH_FORMAT) {
            bad(&mut errors, "format", "format".into());
            return json!({ "doc": doc, "errors": errors });
        }
    }
    let mut ids: Vec<String> = Vec::new();
    let mut finishes: Vec<Value> = Vec::new();
    let finish_list: Vec<Value> =
        raw.get("finishes").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().take(LIMITS_FINISHES).collect();
    for f in &finish_list {
        let at = if plain(Some(f)) {
            let nm = match f.get("name").filter(|v| truthy(Some(v))) {
                Some(v) => tidy(Some(v), 40),
                None => tidy(f.get("id"), 40),
            };
            format!("finish {nm}")
        } else {
            "finish ?".into()
        };
        let fid = f.get("id").and_then(Value::as_str).unwrap_or("");
        if !plain(Some(f)) || fid.is_empty() || !id_ok(fid) || ids.contains(&fid.to_string()) {
            bad(&mut errors, "finish_id", at);
            continue;
        }
        let name = tidy(f.get("name"), LIMITS_NAME);
        if name.is_empty() {
            bad(&mut errors, "finish_name", at);
            continue;
        }
        let kind = f.get("kind").and_then(Value::as_str).unwrap_or("");
        if !FINISH_KINDS.contains(&kind) {
            bad(&mut errors, "finish_kind", at);
            continue;
        }
        let thickness_v = match f.get("thickness") {
            None | Some(Value::Null) => Some(0.0),
            Some(v) => v.as_f64(),
        };
        if !thickness_v.is_some_and(|t| t.is_finite() && (0.0..=1e4).contains(&t)) {
            bad(&mut errors, "finish_thickness", at);
            continue;
        }
        let thickness = thickness_v.unwrap_or(0.0);
        let mut out = Map::new();
        out.insert("id".into(), Value::from(fid));
        out.insert("name".into(), Value::from(name));
        out.insert("kind".into(), Value::from(kind));
        out.insert("thickness".into(), Value::from(thickness));
        if let Some(c) = f.get("code").and_then(Value::as_str) {
            let ct = tidy(Some(&Value::from(c)), 40);
            if !ct.is_empty() {
                out.insert("code".into(), Value::from(ct));
            }
        }
        if kind == "tile" {
            let t = f.get("tile").cloned().unwrap_or(Value::Null);
            let t_ok = plain(Some(&t))
                && pos(t.get("length"), 1e5).is_some()
                && pos(t.get("width"), 1e5).is_some()
                && match t.get("joint") {
                    None | Some(Value::Null) => true,
                    Some(v) => zero_pos(Some(v), 1e3).is_some(),
                }
                && match t.get("waste") {
                    None | Some(Value::Null) => true,
                    Some(v) => zero_pos(Some(v), 100.0).is_some(),
                };
            if !t_ok {
                bad(&mut errors, "finish_tile", at);
                continue;
            }
            let mut tm = Map::new();
            tm.insert("length".into(), t.get("length").cloned().unwrap_or(Value::Null));
            tm.insert("width".into(), t.get("width").cloned().unwrap_or(Value::Null));
            tm.insert(
                "joint".into(),
                match t.get("joint") {
                    None | Some(Value::Null) => Value::from(0),
                    Some(v) => v.clone(),
                },
            );
            tm.insert(
                "waste".into(),
                match t.get("waste") {
                    None | Some(Value::Null) => Value::from(0),
                    Some(v) => v.clone(),
                },
            );
            if t.get("offcuts") == Some(&Value::Bool(true)) {
                tm.insert("offcuts".into(), Value::Bool(true));
            }
            if t.get("directed") == Some(&Value::Bool(true)) {
                tm.insert("directed".into(), Value::Bool(true));
            }
            let mut wrong = false;
            for (k, check) in [
                ("density", (|v: f64| v > 0.0 && v <= 20.0) as fn(f64) -> bool),
                ("adhesive", |v: f64| v >= 0.0 && v <= 100.0),
                ("pack", |v: f64| v.fract() == 0.0 && v >= 1.0 && v <= 100000.0),
            ] {
                match t.get(k) {
                    None | Some(Value::Null) => {}
                    Some(v) => match v.as_f64().filter(|x| x.is_finite()) {
                        Some(x) if check(x) => {
                            tm.insert(k.into(), v.clone());
                        }
                        _ => wrong = true,
                    },
                }
            }
            if wrong {
                bad(&mut errors, "finish_materials", at);
                continue;
            }
            out.insert("tile".into(), Value::Object(tm));
        }
        if kind == "coat" {
            if let Some(c) = f.get("coat").filter(|v| !v.is_null()) {
                let cc = clean_coat(c);
                if cc.is_null() {
                    bad(&mut errors, "finish_coat", at);
                    continue;
                }
                out.insert("coat".into(), cc);
            }
        }
        if let Some(r) = f.get("rolls").filter(|v| !v.is_null()) {
            let ro = if kind == "sheet" { clean_rolls(r) } else { Value::Null };
            if ro.is_null() {
                bad(&mut errors, "finish_rolls", at);
                continue;
            }
            out.insert("rolls".into(), ro);
        }
        if let Some(s) = f.get("substrate").filter(|v| !v.is_null()) {
            let sname = tidy(s.get("name"), LIMITS_NAME);
            if !plain(Some(s)) || sname.is_empty() || pos(s.get("thickness"), 1e4).is_none() {
                bad(&mut errors, "finish_substrate", at);
                continue;
            }
            out.insert("substrate".into(), json!({ "name": sname, "thickness": s.get("thickness").cloned().unwrap_or(Value::Null) }));
        }
        ids.push(fid.to_string());
        finishes.push(Value::Object(out));
    }
    let key_ok = |k: &str| -> bool { (1..=LIMITS_ID).contains(&k.chars().count()) && !k.chars().any(|c| (c as u32) <= 0x1f) };
    let mut rooms = Map::new();
    if let Some(Value::Object(src)) = raw.get("rooms") {
        for (k, r) in src.iter().take(LIMITS_ROOMS) {
            let at = format!("room {}", cc_m3d::js::slice16(k, 40));
            if !key_ok(k) || !plain(Some(r)) {
                bad(&mut errors, "room", at);
                continue;
            }
            let mut out = Map::new();
            for s in ["floor", "walls", "ceiling"] {
                let v = r.get(s);
                if v.is_none() || v.is_some_and(|x| x.is_null()) || v.and_then(Value::as_str) == Some("") {
                    continue;
                }
                let id = v.and_then(Value::as_str).unwrap_or("");
                if ids.iter().any(|x| x == id) {
                    out.insert(s.into(), Value::from(id));
                } else {
                    bad(&mut errors, "room_finish", format!("{at} {s}"));
                }
            }
            if let Some(sk) = r.get("skirting").filter(|v| !v.is_null()) {
                let sname = tidy(sk.get("name"), LIMITS_NAME);
                if plain(Some(sk)) && !sname.is_empty() && pos(sk.get("height"), 1e4).is_some() {
                    out.insert("skirting".into(), json!({ "name": sname, "height": sk.get("height").cloned().unwrap_or(Value::Null) }));
                } else {
                    bad(&mut errors, "room_skirting", at.clone());
                }
            }
            if let Some(st) = r.get("start").filter(|v| !v.is_null()).filter(|v| v.as_f64() != Some(0.0)) {
                let ok = st.as_f64().is_some_and(|x| x.fract() == 0.0 && x > 0.0 && x < 1e4);
                if ok {
                    out.insert("start".into(), st.clone());
                } else {
                    bad(&mut errors, "room_start", at.clone());
                }
            }
            if let Some(pat) =
                r.get("pattern").filter(|v| !v.is_null()).filter(|v| v.as_str() != Some("")).filter(|v| v.as_str() != Some("grid"))
            {
                if let Some(p) = pat.as_str().filter(|p| FLOOR_PATTERNS.contains(p)) {
                    out.insert("pattern".into(), Value::from(p));
                } else {
                    bad(&mut errors, "room_pattern", at.clone());
                }
            }
            if !out.is_empty() {
                rooms.insert(k.clone(), Value::Object(out));
            }
        }
    }
    let mut zones: Vec<Value> = Vec::new();
    let mut zids: Vec<String> = Vec::new();
    for z in raw.get("zones").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().take(LIMITS_ZONES) {
        let at = if plain(Some(&z)) {
            let nm = match z.get("name").filter(|v| truthy(Some(v))) {
                Some(v) => tidy(Some(v), 40),
                None => tidy(z.get("id"), 40),
            };
            format!("zone {nm}")
        } else {
            "zone ?".into()
        };
        let zid = z.get("id").and_then(Value::as_str).unwrap_or("");
        if !plain(Some(&z)) || zid.is_empty() || !id_ok(zid) || zids.contains(&zid.to_string()) {
            bad(&mut errors, "zone_id", at);
            continue;
        }
        let name = tidy(z.get("name"), LIMITS_NAME);
        let room_k = z.get("room").and_then(Value::as_str).unwrap_or("");
        let surface = z.get("surface").and_then(Value::as_str).unwrap_or("");
        let finish = z.get("finish").and_then(Value::as_str).unwrap_or("");
        if name.is_empty() || !key_ok(room_k) || !SURFACES.contains(&surface) || !ids.iter().any(|x| x == finish) {
            bad(&mut errors, "zone", at);
            continue;
        }
        let mut o = Map::new();
        o.insert("id".into(), Value::from(zid));
        o.insert("name".into(), Value::from(name));
        o.insert("room".into(), Value::from(room_k));
        o.insert("surface".into(), Value::from(surface));
        o.insert("finish".into(), Value::from(finish));
        if surface == "wall" {
            let from_v = match z.get("from") {
                None | Some(Value::Null) => Some(0.0),
                Some(v) => v.as_f64(),
            };
            let to_v = z.get("to").and_then(Value::as_f64);
            let band_ok = from_v.is_some_and(|f| f.is_finite() && (0.0..=1e6).contains(&f))
                && to_v.is_some_and(|t| t.is_finite() && t > 0.0 && t <= 1e6)
                && to_v.unwrap_or(0.0) > from_v.unwrap_or(0.0);
            if !band_ok {
                bad(&mut errors, "zone_band", at);
                continue;
            }
            o.insert("from".into(), z.get("from").map(|v| if v.is_null() { Value::from(0) } else { v.clone() }).unwrap_or(Value::from(0)));
            o.insert("to".into(), z.get("to").cloned().unwrap_or(Value::Null));
            if let Some(walls) = z.get("walls").and_then(Value::as_array).filter(|a| !a.is_empty()) {
                let mut w: Vec<Value> = Vec::new();
                for x in walls {
                    if let Some(s) = x.as_str() {
                        if key_ok(s) && !w.iter().any(|y| y.as_str() == Some(s)) {
                            w.push(Value::from(s));
                        }
                    }
                }
                w.truncate(LIMITS_WALLS);
                if !w.is_empty() {
                    o.insert("walls".into(), Value::Array(w));
                }
            }
        } else {
            if pos(z.get("area"), 1e13).is_none() {
                bad(&mut errors, "zone_area", at);
                continue;
            }
            o.insert("area".into(), z.get("area").cloned().unwrap_or(Value::Null));
        }
        zids.push(zid.to_string());
        zones.push(Value::Object(o));
    }
    if let Some(c) = raw.get("casings").filter(|v| !v.is_null()) {
        let cc = clean_casings(c);
        if cc.is_null() {
            bad(&mut errors, "casings", "casings".into());
        } else if let Some(o) = doc.as_object_mut() {
            o.insert("casings".into(), cc);
        }
    }
    if let Some(o) = doc.as_object_mut() {
        o.insert("finishes".into(), Value::Array(finishes));
        o.insert("rooms".into(), Value::Object(rooms));
        o.insert("zones".into(), Value::Array(zones));
    }
    json!({ "doc": doc, "errors": errors })
}

/// What of [0, height] the bands leave: [[from, to]…].
fn left_over(height: f64, bands: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut free: Vec<(f64, f64)> = vec![(0.0, height)];
    for (a, b) in bands {
        let mut next: Vec<(f64, f64)> = Vec::new();
        for (f, t) in free {
            if *b <= f || *a >= t {
                next.push((f, t));
            } else {
                let lo = (f, a.min(t));
                if lo.1 - lo.0 > 1e-9 {
                    next.push(lo);
                }
                let hi = (b.max(f), t);
                if hi.1 - hi.0 > 1e-9 {
                    next.push(hi);
                }
            }
        }
        free = next;
    }
    free
}

/// One surface under one finish: the areas as measured, the tiles when it is tiled, the substrate under it, its volume.
pub fn surface_of(finish: &Value, m: &Value, opts: &Value, set_out: Option<&dyn Fn(&Value) -> Value>) -> Value {
    let mut out = Map::new();
    let gross = m.get("gross").cloned().unwrap_or(Value::from(0));
    let deductions = m.get("deductions").cloned().unwrap_or(Value::from(0));
    let net = m.get("net").and_then(Value::as_f64).unwrap_or(0.0);
    out.insert("gross".into(), gross);
    out.insert("deductions".into(), deductions);
    out.insert("net".into(), m.get("net").cloned().unwrap_or(Value::from(0)));
    out.insert("tiles".into(), Value::Null);
    out.insert("substrate".into(), Value::Null);
    out.insert("volume".into(), Value::from(0));
    if !truthy(Some(finish)) {
        return Value::Object(out);
    }
    let thickness = finish.get("thickness").and_then(Value::as_f64).filter(|x| *x != 0.0).unwrap_or(0.0);
    out.insert("volume".into(), Value::from(net * thickness));
    if let Some(sub) = finish.get("substrate").filter(|v| truthy(Some(v))) {
        let st = sub.get("thickness").and_then(Value::as_f64).unwrap_or(0.0);
        out.insert("substrate".into(), json!({ "name": sub.get("name").cloned().unwrap_or(Value::Null), "thickness": sub.get("thickness").cloned().unwrap_or(Value::Null), "volume": net * st }));
    }
    let kind = finish.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind == "tile" && finish.get("tile").is_some_and(|t| t.is_object()) && net > 0.0 {
        let t = finish.get("tile").cloned().unwrap_or(Value::Null);
        let tl = num_of(t.get("length"));
        let tw = num_of(t.get("width"));
        let joint = if num_of(t.get("joint")) > 0.0 { num_of(t.get("joint")) } else { 0.0 };
        let pitch = (tl + joint) * (tw + joint);
        let outer = opts.get("outer").cloned().unwrap_or(Value::Null);
        let holes = opts.get("holes").cloned().unwrap_or(Value::Array(Vec::new()));
        let estimate = opts.get("estimate") == Some(&Value::Bool(true));
        let pattern = opts.get("pattern").and_then(Value::as_str).filter(|p| !p.is_empty());
        let measured = outer.is_array() && !estimate;
        let laid: Value = if measured {
            match set_out {
                Some(f) => f(
                    &json!({ "shape": { "outer": outer, "holes": holes }, "tile": t, "setout": { "pattern": pattern.unwrap_or("grid") }, "list": false }),
                ),
                None => Value::Null,
            }
        } else {
            Value::Null
        };
        let laid_ok = laid.is_object();
        let c = if !measured {
            json!({ "whole": 0, "cut": (net / pitch - 1e-9).ceil(), "cells": 0, "estimated": true })
        } else if pattern.is_some() && laid_ok {
            laid.clone()
        } else {
            tile_count(&json!({ "outer": outer, "holes": holes, "tile": t }))
        };
        let c = if pattern.is_some() && !laid_ok {
            let mut cm = c.as_object().cloned().unwrap_or_default();
            cm.insert("estimated".into(), Value::Bool(true));
            Value::Object(cm)
        } else {
            c
        };
        let waste = num_of(t.get("waste"));
        let exact = laid_ok && laid.get("estimated") != Some(&Value::Bool(true));
        let joint_len = if exact {
            laid.get("jointLength").and_then(Value::as_f64).unwrap_or(0.0)
        } else {
            net * (1.0 / (tl + joint) + 1.0 / (tw + joint))
        };
        let grout = if thickness > 0.0 { Value::from(joint_len * num_of(t.get("joint")) * thickness) } else { Value::Null };
        let density = match t.get("density") {
            Some(v) if !v.is_null() => v.as_f64().unwrap_or(TILE_DEFAULT_DENSITY),
            _ => TILE_DEFAULT_DENSITY,
        };
        let adhesive = match t.get("adhesive") {
            Some(v) if !v.is_null() => v.as_f64().unwrap_or(TILE_DEFAULT_ADHESIVE),
            _ => TILE_DEFAULT_ADHESIVE,
        };
        let pack = match t.get("pack") {
            Some(v) if !v.is_null() => v.as_f64().unwrap_or(TILE_DEFAULT_PACK),
            _ => TILE_DEFAULT_PACK,
        };
        let grout_kg = match &grout {
            Value::Null => Value::Null,
            Value::Number(_) => Value::from(joint_len * num_of(t.get("joint")) * thickness / 1e6 * density),
            _ => Value::Null,
        };
        let spacers =
            if exact { laid.get("crossings").cloned().unwrap_or(Value::from(0)) } else { Value::from((net / pitch - 1e-9).ceil()) };
        let pieces = if exact { laid.get("pieces").cloned().unwrap_or(Value::Array(Vec::new())) } else { Value::Array(Vec::new()) };
        out.insert(
            "tiles".into(),
            json!({
                "whole": c.get("whole").cloned().unwrap_or(Value::from(0)),
                "cut": c.get("cut").cloned().unwrap_or(Value::from(0)),
                "order": tiles_to_order(&c, waste),
                "wastePct": t.get("waste").cloned().unwrap_or(Value::from(0)),
                "estimated": c.get("estimated").and_then(Value::as_bool).unwrap_or(false),
            }),
        );
        out.insert(
            "materials".into(),
            json!({
                "jointLength": joint_len,
                "grout": grout,
                "groutKg": grout_kg,
                "adhesive": net / 1e6 * adhesive,
                "spacers": spacers,
                "pack": pack,
                "estimated": !exact,
                "pieces": pieces,
            }),
        );
    }
    if kind == "coat" && net > 0.0 {
        let c = finish.get("coat").filter(|v| truthy(Some(v))).cloned().unwrap_or_else(|| json!({ "coats": COAT_DEFAULT_COATS, "primer": false, "cover": COAT_DEFAULT_COVER, "primerCover": COAT_DEFAULT_PRIMER_COVER, "cans": COAT_DEFAULT_CANS, "waste": 0 }));
        let waste = c.get("waste").and_then(Value::as_f64).filter(|x| *x != 0.0).unwrap_or(0.0);
        let over = 1.0 + waste / 100.0;
        let coats = c.get("coats").and_then(Value::as_f64).unwrap_or(COAT_DEFAULT_COATS);
        let cover = c.get("cover").and_then(Value::as_f64).unwrap_or(COAT_DEFAULT_COVER);
        let primer_cover = c.get("primerCover").and_then(Value::as_f64).unwrap_or(COAT_DEFAULT_PRIMER_COVER);
        let primer = if c.get("primer") == Some(&Value::Bool(true)) { net / 1e6 / primer_cover * over } else { 0.0 };
        out.insert("paint".into(), json!({ "area": net, "litres": net / 1e6 * coats / cover * over, "primer": primer }));
    }
    Value::Object(out)
}

/// A stretch of wall between two heights: its measure by the rule, its outline and the openings' boxes inside it.
fn band(edge: &Value, from: f64, to: f64, rule: &Value) -> Value {
    let length = num_of(edge.get("length"));
    let mut ops: Vec<Value> = Vec::new();
    for o in edge.get("openings").and_then(Value::as_array).cloned().unwrap_or_default() {
        let sill = num_of(o.get("sill"));
        let sill0 = if sill.is_finite() { sill } else { 0.0 };
        let a = from.max(sill0);
        let b = to.min(sill0 + num_of(o.get("height")));
        let off = num_of(o.get("offset"));
        let x0 = 0.0f64.max(off);
        let x1 = length.min(off + num_of(o.get("width")));
        if b - a <= 1e-9 || x1 - x0 <= 1e-9 {
            continue;
        }
        ops.push(json!({ "id": o.get("id").cloned().unwrap_or(Value::Null), "area": (x1 - x0) * (b - a), "box": rect(x0, a, x1, b) }));
    }
    let openings: Vec<Value> = ops
        .iter()
        .map(|o| json!({ "id": o.get("id").cloned().unwrap_or(Value::Null), "area": o.get("area").cloned().unwrap_or(Value::Null) }))
        .collect();
    let mut ws = json!({ "length": edge.get("length").cloned().unwrap_or(Value::from(0)), "height": to - from, "openings": openings });
    if rule.is_object() {
        if let Some(o) = ws.as_object_mut() {
            o.insert("rule".into(), rule.clone());
        }
    }
    let m = wall_side(&ws);
    let mut holes: Vec<Value> = Vec::new();
    for o in &ops {
        let area = o.get("area").and_then(Value::as_f64).unwrap_or(0.0);
        if !rule.is_object() || deducts(area, rule) {
            holes.push(Value::Array(
                o.get("box").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|p| p.clone()).collect::<Vec<Value>>(),
            ));
        }
    }
    json!({ "m": m, "outer": rect(0.0, from, length, to).into_iter().map(|p| Value::Array(vec![Value::from(p[0]), Value::from(p[1])])).collect::<Vec<Value>>(), "holes": holes, "openings": ops.iter().map(|o| o.get("id").cloned().unwrap_or(Value::Null)).collect::<Vec<Value>>() })
}

fn merge_into(base: &mut Map<String, Value>, extra: &Value) {
    if let Some(m) = extra.as_object() {
        for (k, v) in m {
            base.insert(k.clone(), v.clone());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_row(rows: &mut Vec<Value>, room: &Value, surface: &str, finish: &Value, extra: &Value, s: &Value) {
    let mut m = Map::new();
    m.insert("room".into(), room.get("key").cloned().unwrap_or(Value::Null));
    m.insert("surface".into(), Value::from(surface));
    m.insert("wall".into(), Value::Null);
    m.insert("zone".into(), Value::Null);
    m.insert("finish".into(), finish.clone());
    m.insert(
        "name".into(),
        Value::from(if truthy(Some(finish)) {
            finish.get("name").and_then(Value::as_str).unwrap_or("").to_string()
        } else {
            String::new()
        }),
    );
    m.insert("from".into(), Value::Null);
    m.insert("to".into(), Value::Null);
    m.insert("length".into(), Value::Null);
    m.insert("openings".into(), Value::Array(Vec::new()));
    merge_into(&mut m, extra);
    merge_into(&mut m, s);
    rows.push(Value::Object(m));
}

/// `roomFinishes(doc, rooms, { rules, setOut })` → { rows, totals }.
pub fn room_finishes(doc: &Value, rooms: &Value, opts: &Value, set_out: Option<&dyn Fn(&Value) -> Value>) -> Value {
    let rules = opts.get("rules").cloned().unwrap_or_else(|| json!({}));
    let mut rows: Vec<Value> = Vec::new();
    let fin = |id: &str| -> Value { finish_by_id(doc, id) };
    let set_of = |key: &str| -> Value { doc.get("rooms").and_then(|r| r.get(key)).cloned().unwrap_or_else(|| json!({})) };
    let zones: Vec<Value> = doc.get("zones").and_then(Value::as_array).cloned().unwrap_or_default();
    for room in rooms.as_array().cloned().unwrap_or_default() {
        let rk = room.get("key").and_then(Value::as_str).unwrap_or("").to_string();
        let set = set_of(&rk);
        let mine_zones: Vec<Value> = zones.iter().filter(|z| z.get("room").and_then(Value::as_str) == Some(rk.as_str())).cloned().collect();
        for surface in ["floor", "ceiling"] {
            let shape = room.get(surface).filter(|v| truthy(Some(v))).cloned();
            let own_id = set.get(surface).and_then(Value::as_str).map(fin).unwrap_or(Value::Null);
            let zs: Vec<Value> = mine_zones.iter().filter(|z| z.get("surface").and_then(Value::as_str) == Some(surface)).cloned().collect();
            if shape.is_none() || (!truthy(Some(&own_id)) && zs.is_empty()) {
                continue;
            }
            let shape = shape.unwrap_or(Value::Null);
            let outer = shape.get("outer").cloned().unwrap_or(Value::Null);
            let holes_v = shape.get("holes").cloned().unwrap_or(Value::Array(Vec::new()));
            let outer_area = poly_area(&pts_of(&outer));
            let hole_areas: Vec<Value> =
                pts_of(&holes_v).iter().map(|h| Value::from(poly_area(std::slice::from_ref(h)).max(0.0))).collect();
            let _ = hole_areas;
            let holes_areas: Vec<Value> =
                holes_v.as_array().cloned().unwrap_or_default().iter().map(|h| Value::from(poly_area(&pts_of(h)))).collect();
            let rule = if surface == "ceiling" { rules.get("finish.ceiling").cloned().unwrap_or(Value::Null) } else { Value::Null };
            let m = outline_area(&Value::from(outer_area), &Value::Array(holes_areas), &rule);
            let mut taken = 0.0f64;
            for z in &zs {
                let zarea = num_of(z.get("area"));
                let mnet = m.get("net").and_then(Value::as_f64).unwrap_or(0.0);
                let a = zarea.min((mnet - taken).max(0.0));
                taken += a;
                let f = fin(z.get("finish").and_then(Value::as_str).unwrap_or(""));
                let s = surface_of(&f, &measure(&Value::from(a), &Value::from(0)), &json!({ "estimate": true }), set_out);
                push_row(
                    &mut rows,
                    &room,
                    surface,
                    &f,
                    &json!({ "zone": z.get("id").cloned().unwrap_or(Value::Null), "zoneName": z.get("name").cloned().unwrap_or(Value::Null) }),
                    &s,
                );
            }
            if truthy(Some(&own_id)) {
                let mnet = m.get("net").and_then(Value::as_f64).unwrap_or(0.0);
                let net = (mnet - taken).max(0.0);
                let mm = if taken > 0.0 {
                    json!({ "gross": m.get("gross").cloned().unwrap_or(Value::from(0)), "deductions": m.get("deductions").and_then(Value::as_f64).unwrap_or(0.0) + taken, "net": net })
                } else {
                    m.clone()
                };
                let pattern = if surface == "floor" { set.get("pattern").cloned().unwrap_or(Value::Null) } else { Value::Null };
                let mut o = json!({ "outer": outer, "holes": holes_v, "estimate": taken > 0.0 });
                if let Some(om) = o.as_object_mut() {
                    if !pattern.is_null() {
                        om.insert("pattern".into(), pattern);
                    }
                }
                let s = surface_of(&own_id, &mm, &o, set_out);
                push_row(&mut rows, &room, surface, &own_id, &json!({}), &s);
            }
        }
        // walls
        let own = match set.get("walls").and_then(Value::as_str) {
            Some(id) => fin(id),
            None => Value::Null,
        };
        let wz: Vec<Value> = mine_zones.iter().filter(|z| z.get("surface").and_then(Value::as_str) == Some("wall")).cloned().collect();
        let rule = rules.get("finish.wall").cloned().unwrap_or(Value::Null);
        let room_h = num_of(room.get("height"));
        for edge in room.get("edges").and_then(Value::as_array).cloned().unwrap_or_default() {
            let eh = num_of(edge.get("height"));
            let h = if eh > 0.0 { room_h.min(eh) } else { room_h };
            let elen = num_of(edge.get("length"));
            if !(elen > 0.0) || !(h > 0.0) {
                continue;
            }
            let wall_key = edge.get("wall").cloned().unwrap_or(Value::Null);
            let mine: Vec<Value> = wz
                .iter()
                .filter(|z| match z.get("walls") {
                    Some(v) if truthy(Some(v)) => !wall_key.is_null() && v.as_array().is_some_and(|w| w.iter().any(|x| x == &wall_key)),
                    _ => true,
                })
                .cloned()
                .collect();
            let mut bands: Vec<(f64, f64)> = Vec::new();
            for z in &mine {
                let from = num_of(z.get("from")).min(h);
                let to = num_of(z.get("to")).min(h);
                let mut seed: Vec<(f64, f64)> = vec![(0.0, from)];
                seed.extend(bands.iter().copied());
                for (a, b) in left_over(to, &seed).into_iter().filter(|(x, y)| *y > from && *x < to) {
                    let bb = band(&edge, a, b, &rule);
                    let f = fin(z.get("finish").and_then(Value::as_str).unwrap_or(""));
                    let s = surface_of(
                        &f,
                        bb.get("m").unwrap_or(&Value::Null),
                        &json!({ "outer": bb.get("outer").cloned().unwrap_or(Value::Null), "holes": bb.get("holes").cloned().unwrap_or(Value::Array(Vec::new())) }),
                        set_out,
                    );
                    push_row(
                        &mut rows,
                        &room,
                        "wall",
                        &f,
                        &json!({ "wall": wall_key, "zone": z.get("id").cloned().unwrap_or(Value::Null), "zoneName": z.get("name").cloned().unwrap_or(Value::Null), "from": a, "to": b, "length": edge.get("length").cloned().unwrap_or(Value::from(0)), "openings": bb.get("openings").cloned().unwrap_or(Value::Array(Vec::new())) }),
                        &s,
                    );
                    bands.push((a, b));
                }
            }
            if truthy(Some(&own)) {
                for (a, b) in left_over(h, &bands) {
                    let bb = band(&edge, a, b, &rule);
                    let s = surface_of(
                        &own,
                        bb.get("m").unwrap_or(&Value::Null),
                        &json!({ "outer": bb.get("outer").cloned().unwrap_or(Value::Null), "holes": bb.get("holes").cloned().unwrap_or(Value::Array(Vec::new())) }),
                        set_out,
                    );
                    push_row(
                        &mut rows,
                        &room,
                        "wall",
                        &own,
                        &json!({ "wall": wall_key, "from": a, "to": b, "length": edge.get("length").cloned().unwrap_or(Value::from(0)), "openings": bb.get("openings").cloned().unwrap_or(Value::Array(Vec::new())) }),
                        &s,
                    );
                }
            }
        }
        // skirting: the wall length less the doors
        if let Some(sk) = set.get("skirting").filter(|v| truthy(Some(v))) {
            let edges: Vec<Value> = room.get("edges").and_then(Value::as_array).cloned().unwrap_or_default();
            let len: f64 = edges.iter().map(|e| num_of(e.get("length"))).sum();
            let cw = doc.get("casings").and_then(|c| c.get("width")).and_then(Value::as_f64).unwrap_or(0.0);
            let mut doors: Vec<(Value, f64)> = Vec::new();
            for e in &edges {
                let mut end = 0.0f64;
                let elen = num_of(e.get("length"));
                let mut ops: Vec<Value> = e
                    .get("openings")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|o| truthy(o.get("door")))
                    .collect();
                if cw != 0.0 {
                    ops.sort_by(|a, b| num_of(a.get("offset")).partial_cmp(&num_of(b.get("offset"))).unwrap_or(std::cmp::Ordering::Equal));
                }
                for o in ops {
                    let off = num_of(o.get("offset"));
                    let x0 = if cw != 0.0 { end } else { 0.0 }.max(off - cw);
                    let x1 = elen.min(off + num_of(o.get("width")) + cw);
                    if cw != 0.0 {
                        end = end.max(x1);
                    }
                    doors.push((o.get("id").cloned().unwrap_or(Value::Null), (x1 - x0).max(0.0)));
                }
            }
            let widths: Vec<Value> = doors.iter().map(|(_, w)| Value::from(*w)).collect();
            let m = measure(&Value::from(len), &Value::Array(widths));
            let mnet = m.get("net").and_then(Value::as_f64).unwrap_or(0.0);
            let extra = json!({
                "name": sk.get("name").cloned().unwrap_or(Value::Null),
                "to": sk.get("height").cloned().unwrap_or(Value::Null),
                "length": mnet,
                "openings": doors.iter().map(|(id, _)| id.clone()).collect::<Vec<Value>>(),
            });
            let s = json!({ "gross": m.get("gross").cloned().unwrap_or(Value::from(0)), "deductions": m.get("deductions").cloned().unwrap_or(Value::from(0)), "net": m.get("net").cloned().unwrap_or(Value::from(0)), "tiles": Value::Null, "substrate": Value::Null, "volume": 0 });
            push_row(&mut rows, &room, "skirting", &Value::Null, &extra, &s);
        }
    }
    // offcuts: one pool of leftovers per finish that asks for it
    let mut pools: Vec<(String, OffcutPool)> = Vec::new();
    for r in rows.iter_mut() {
        let offcuts = r.get("finish").and_then(|f| f.get("tile")).and_then(|t| t.get("offcuts")) == Some(&Value::Bool(true));
        let has_tiles = r.get("tiles").is_some_and(|t| t.is_object());
        if !offcuts || !has_tiles {
            continue;
        }
        let fid = r.get("finish").and_then(|f| f.get("id")).and_then(Value::as_str).unwrap_or("").to_string();
        let tile = r.get("finish").and_then(|f| f.get("tile")).cloned().unwrap_or(Value::Null);
        let idx = match pools.iter().position(|(k, _)| *k == fid) {
            Some(i) => i,
            None => {
                pools.push((fid.clone(), offcut_pool(&tile)));
                pools.len() - 1
            }
        };
        let pieces = r.get("materials").and_then(|m| m.get("pieces")).cloned().unwrap_or(Value::Array(Vec::new()));
        let saved = pools[idx].1.take(&pieces);
        let waste_pct = r.get("tiles").and_then(|t| t.get("wastePct")).and_then(Value::as_f64).unwrap_or(0.0);
        let whole = r.get("tiles").and_then(|t| t.get("whole")).and_then(Value::as_f64).unwrap_or(0.0);
        let cut = r.get("tiles").and_then(|t| t.get("cut")).and_then(Value::as_f64).unwrap_or(0.0);
        let order = tiles_to_order(&json!({ "whole": whole, "cut": cut - saved }), waste_pct);
        if let Some(tm) = r.get_mut("tiles").and_then(Value::as_object_mut) {
            tm.insert("saved".into(), Value::from(saved));
            tm.insert("order".into(), Value::from(order));
        }
    }
    // totals by finish
    struct G {
        finish: String,
        name: String,
        kind: String,
        parts: Vec<Value>,
        tiles: Option<Map<String, Value>>,
        substrate: Option<(Value, f64)>,
        volume: f64,
        rows: u64,
    }
    let mut by: Vec<G> = Vec::new();
    for r in &rows {
        let f = r.get("finish").cloned().unwrap_or(Value::Null);
        if !truthy(Some(&f)) {
            continue;
        }
        let fid = f.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let idx = match by.iter().position(|g| g.finish == fid) {
            Some(i) => i,
            None => {
                by.push(G {
                    finish: fid.clone(),
                    name: f.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                    kind: f.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
                    parts: Vec::new(),
                    tiles: None,
                    substrate: None,
                    volume: 0.0,
                    rows: 0,
                });
                by.len() - 1
            }
        };
        let g = &mut by[idx];
        g.parts.push(r.clone());
        g.rows += 1;
        g.volume += r.get("volume").and_then(Value::as_f64).unwrap_or(0.0);
        if let Some(tiles) = r.get("tiles").filter(|t| t.is_object()) {
            let t = g.tiles.get_or_insert_with(|| {
                let mut m = Map::new();
                m.insert("whole".into(), Value::from(0));
                m.insert("cut".into(), Value::from(0));
                m.insert("order".into(), Value::from(0));
                m.insert("estimated".into(), Value::Bool(false));
                m
            });
            let add = |m: &mut Map<String, Value>, k: &str, v: f64| {
                let cur = m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                m.insert(k.into(), Value::from(cur + v));
            };
            add(t, "whole", tiles.get("whole").and_then(Value::as_f64).unwrap_or(0.0));
            add(t, "cut", tiles.get("cut").and_then(Value::as_f64).unwrap_or(0.0));
            let est = t.get("estimated") == Some(&Value::Bool(true)) || tiles.get("estimated") == Some(&Value::Bool(true));
            t.insert("estimated".into(), Value::Bool(est));
            if let Some(saved) = tiles.get("saved").and_then(Value::as_f64) {
                add(t, "saved", saved);
            }
        }
        if let Some(sub) = r.get("substrate").filter(|s| s.is_object()) {
            let sv = sub.get("volume").and_then(Value::as_f64).unwrap_or(0.0);
            match &mut g.substrate {
                Some((_, vol)) => *vol += sv,
                None => g.substrate = Some((sub.get("name").cloned().unwrap_or(Value::Null), sv)),
            }
        }
    }
    let mut totals: Vec<Value> = Vec::new();
    for g in &by {
        let m = add_measures(&Value::Array(g.parts.clone()));
        let mut rest = Map::new();
        rest.insert("finish".into(), Value::from(g.finish.clone()));
        rest.insert("name".into(), Value::from(g.name.clone()));
        rest.insert("kind".into(), Value::from(g.kind.clone()));
        if let Some(t) = &g.tiles {
            let mut tm = t.clone();
            let saved = tm.get("saved").and_then(Value::as_f64).unwrap_or(0.0);
            let whole = tm.get("whole").and_then(Value::as_f64).unwrap_or(0.0);
            let cut = tm.get("cut").and_then(Value::as_f64).unwrap_or(0.0);
            let waste_pct = g
                .parts
                .iter()
                .find(|p| p.get("tiles").is_some_and(|t| t.is_object()))
                .and_then(|p| p.get("tiles"))
                .and_then(|t| t.get("wastePct"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let order = tiles_to_order(&json!({ "whole": whole, "cut": cut - saved }), waste_pct);
            tm.insert("order".into(), Value::from(order));
            rest.insert("tiles".into(), Value::Object(tm));
        } else {
            rest.insert("tiles".into(), Value::Null);
        }
        match &g.substrate {
            Some((name, vol)) => rest.insert("substrate".into(), json!({ "name": name, "volume": vol })),
            None => rest.insert("substrate".into(), Value::Null),
        };
        rest.insert("volume".into(), Value::from(g.volume));
        rest.insert("rows".into(), Value::from(g.rows));
        let mat = sum_materials(&g.parts);
        let paint = sum_paint(&g.parts, &finish_by_id(doc, &g.finish));
        if truthy(Some(&mat)) {
            rest.insert("materials".into(), mat);
        }
        if truthy(Some(&paint)) {
            rest.insert("paint".into(), paint);
        }
        rest.insert("gross".into(), m.get("gross").cloned().unwrap_or(Value::from(0)));
        rest.insert("deductions".into(), m.get("deductions").cloned().unwrap_or(Value::from(0)));
        rest.insert("net".into(), m.get("net").cloned().unwrap_or(Value::from(0)));
        totals.push(Value::Object(rest));
    }
    totals.sort_by(|a, b| a.get("name").and_then(Value::as_str).unwrap_or("").cmp(b.get("name").and_then(Value::as_str).unwrap_or("")));
    json!({ "rows": rows, "totals": totals })
}

/// The tile materials of some rows added up (grout null when a row has no tile thickness to work it from).
pub fn sum_materials(rows: &[Value]) -> Value {
    let list: Vec<Value> = rows.iter().filter_map(|r| r.get("materials").filter(|m| truthy(Some(m))).cloned()).collect();
    if list.is_empty() {
        return Value::Null;
    }
    let add = |k: &str| -> Value {
        if list.iter().any(|x| x.get(k).is_none_or(|v| v.is_null())) {
            return Value::Null;
        }
        let s: f64 = list.iter().map(|x| x.get(k).and_then(Value::as_f64).unwrap_or(0.0)).sum();
        Value::from(s)
    };
    let spacers = add("spacers");
    let pack = list[0].get("pack").and_then(Value::as_f64).unwrap_or(0.0);
    let packs = if pack > 0.0 { (spacers.as_f64().unwrap_or(0.0) / pack).ceil() } else { 0.0 };
    let estimated = list.iter().any(|x| x.get("estimated") == Some(&Value::Bool(true)));
    json!({
        "jointLength": add("jointLength"),
        "grout": add("grout"),
        "groutKg": add("groutKg"),
        "adhesive": add("adhesive"),
        "spacers": spacers,
        "pack": pack,
        "packs": packs,
        "estimated": estimated,
    })
}

/// The paint of some rows of ONE finish added up, with the cans that cover the sum.
pub fn sum_paint(rows: &[Value], finish: &Value) -> Value {
    let list: Vec<Value> = rows.iter().filter_map(|r| r.get("paint").filter(|p| truthy(Some(p))).cloned()).collect();
    if list.is_empty() {
        return Value::Null;
    }
    let add = |k: &str| -> f64 { list.iter().map(|x| x.get(k).and_then(Value::as_f64).unwrap_or(0.0)).sum() };
    let sizes =
        finish.get("coat").filter(|c| truthy(Some(c))).and_then(|c| c.get("cans")).cloned().unwrap_or_else(|| json!(COAT_DEFAULT_CANS));
    let litres = add("litres");
    let primer = add("primer");
    json!({ "area": add("area"), "litres": litres, "primer": primer, "cans": fewest_cans(litres, &sizes), "primerCans": fewest_cans(primer, &sizes) })
}
