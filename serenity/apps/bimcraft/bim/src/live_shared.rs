//! The pure helpers of the shared Studio Live modules (0.9–0.14): `live-presence.js`, `live-follow.js` and
//! `live-classroom.js` in BimCraft's 0.14.0 JavaScript. They are the DOM-free half: names cleaned, presence bodies
//! checked and rounded, selection boxes capped, model boxes projected, eased cursors, view bodies checked, view
//! comparison, "edited … ago" words, and the class-room wire envelope checks. The page's overlay, camera and channel
//! wiring stay in the UI / Studio Live.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use serde_json::{Map, Value as J, json};

use crate::js::{hypot3, max, min, round};

// ---------------------------------------------------------------- live-presence.js

/// Colours for people: the site's eight layer colours.
pub const PEOPLE: [&str; 8] = ["#c8102e", "#1f6fd1", "#d9640a", "#b5179e", "#9a7b00", "#1d8a4b", "#6a3fd6", "#008c9e"];
pub const NAME_MAX: usize = 24;
pub const SEL_MAX: usize = 16;
pub const CMD_MAX: usize = 32;
pub const SPACE_MAX: usize = 160;
pub const SEND_EVERY: u32 = 33;
pub const SLOW_EVERY: u32 = 250;

/// `personColour(c)`: a person's colour by number (wrapped into the eight; a missing or zero number is 1).
pub fn person_colour(c: Option<&J>) -> &'static str {
    let n = c.map_or(f64::NAN, cc_cad::js::to_number);
    let n = if !n.is_finite() || n == 0.0 { 1.0 } else { n };
    let t = n.trunc();
    let idx = ((t - 1.0).rem_euclid(8.0)).round() as usize % 8;
    PEOPLE.get(idx).copied().unwrap_or(PEOPLE[0])
}

fn is_control(c: char) -> bool {
    matches!(c, '\u{0000}'..='\u{001f}' | '\u{007f}' | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// A name, a space key or a command from someone else: one line, no direction overrides, at most `max` characters.
pub fn clean_name(s: Option<&str>, max: usize) -> String {
    let src = s.unwrap_or("").to_string();
    let mut out = String::new();
    let mut in_ws = false;
    for c in src.chars() {
        if is_control(c) || c.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            in_ws = false;
            out.push(c);
        }
    }
    let mut s = out.trim().to_string();
    if s.chars().count() > max {
        let keep = max.saturating_sub(1);
        s = s.chars().take(keep).collect::<String>();
        s.push('…');
    }
    s
}

fn point(p: Option<&J>) -> Option<Vec<f64>> {
    let a = p?.as_array()?;
    if a.len() != 2 && a.len() != 3 {
        return None;
    }
    let mut out = Vec::with_capacity(a.len());
    for x in a {
        let v = x.as_f64().filter(|v| v.is_finite())?;
        out.push(round(v * 1000.0) / 1000.0);
    }
    Some(out)
}

fn boxed(b: Option<&J>) -> Option<Vec<f64>> {
    let a = b?.as_array()?;
    if a.len() != 4 && a.len() != 6 {
        return None;
    }
    let mut out = Vec::with_capacity(a.len());
    for x in a {
        let v = x.as_f64().filter(|v| v.is_finite())?;
        out.push(round(v * 1000.0) / 1000.0);
    }
    Some(out)
}

fn jpoint(p: Option<Vec<f64>>) -> J {
    match p {
        Some(v) => J::Array(v.into_iter().map(|x| json!(x)).collect()),
        None => J::Null,
    }
}

/// `capBoxes(list, max)`: boxes past `max`: the first max - 1 as they are, the rest as one box round them all (same
/// dimension only).
pub fn cap_boxes(list: Option<&J>, max: usize) -> Vec<Vec<f64>> {
    let mut ok: Vec<Vec<f64>> = match list.and_then(J::as_array) {
        Some(a) => a.iter().filter_map(|b| boxed(Some(b))).collect(),
        None => Vec::new(),
    };
    if ok.len() <= max {
        return ok;
    }
    if max == 0 {
        return Vec::new();
    }
    let keep: Vec<Vec<f64>> = ok.drain(..max.saturating_sub(1)).collect();
    let rest = ok;
    let Some(first) = rest.first() else { return keep };
    let n = first.len() / 2;
    let mut u = first.clone();
    for b in &rest {
        if b.len() != u.len() {
            continue;
        }
        for i in 0..n {
            if let (Some(&ui), Some(&bi)) = (u.get(i), b.get(i))
                && let Some(slot) = u.get_mut(i)
            {
                *slot = min(ui, bi);
            }
            if let (Some(&ui), Some(&bi)) = (u.get(n + i), b.get(n + i))
                && let Some(slot) = u.get_mut(n + i)
            {
                *slot = crate::js::max(ui, bi);
            }
        }
    }
    let mut out = keep;
    out.push(u);
    out
}

fn text_field(v: Option<&J>, fallback: &str) -> String {
    match v {
        None | Some(J::Null) => fallback.to_string(),
        Some(J::String(s)) => s.clone(),
        Some(other) => cc_cad::js::to_js_string(other),
    }
}

/// What this window sends: `{ sp, cur, sel, cmd }`, every field checked and rounded.
pub fn presence_body(v: Option<&J>) -> J {
    let obj = v.and_then(J::as_object);
    let sp_src = obj.and_then(|o| o.get("sp"));
    let sp_text = text_field(sp_src, "");
    let cur = obj.and_then(|o| o.get("cur"));
    let sel = obj.and_then(|o| o.get("sel"));
    let cmd_src = obj.and_then(|o| o.get("cmd"));
    let cap = if sel.is_some_and(J::is_array) { cap_boxes(sel, SEL_MAX) } else { Vec::new() };
    let mut out = Map::new();
    out.insert("sp".into(), J::String(clean_name(Some(&sp_text), SPACE_MAX)));
    out.insert("cur".into(), jpoint(point(cur)));
    out.insert(
        "sel".into(),
        if cap.is_empty() {
            J::Null
        } else {
            J::Array(cap.into_iter().map(|b| J::Array(b.into_iter().map(|x| json!(x)).collect())).collect())
        },
    );
    out.insert("cmd".into(), J::String(clean_name(Some(&text_field(cmd_src, "")), CMD_MAX)));
    J::Object(out)
}

/// Someone else's presence as it arrived (any shape: it comes over the network) → `{ sp, cur, sel, cmd }` or None.
pub fn read_presence(p: Option<&J>) -> Option<J> {
    let obj = p.filter(|v| v.is_object() || v.is_array())?;
    let sel_src = obj.get("sel");
    let sel: Vec<Vec<f64>> = match sel_src.and_then(J::as_array) {
        Some(a) => a.iter().take(SEL_MAX).filter_map(|b| boxed(Some(b))).collect(),
        None => Vec::new(),
    };
    let sp_src = obj.get("sp");
    let sp = if sp_src.is_some_and(J::is_string) { clean_name(sp_src.and_then(J::as_str), SPACE_MAX) } else { String::new() };
    let cmd_src = obj.get("cmd");
    let cmd = if cmd_src.is_some_and(J::is_string) { clean_name(cmd_src.and_then(J::as_str), CMD_MAX) } else { String::new() };
    let mut out = Map::new();
    out.insert("sp".into(), J::String(sp));
    out.insert("cur".into(), jpoint(point(obj.get("cur"))));
    out.insert("sel".into(), J::Array(sel.into_iter().map(|b| J::Array(b.into_iter().map(|x| json!(x)).collect())).collect()));
    out.insert("cmd".into(), J::String(cmd));
    Some(J::Object(out))
}

fn fin_num(v: &J) -> bool {
    v.as_f64().is_some_and(|x| x.is_finite())
}

/// The box round every point inside a model object: arrays of `dims` numbers and `{x, y(, z)}` records, looked for a
/// few levels down. None when it holds no point.
pub fn points_box(obj: Option<&J>, dims: usize, depth: i32) -> Option<Vec<f64>> {
    if dims == 0 {
        return None;
    }
    let mut lo = vec![f64::INFINITY; dims];
    let mut hi = vec![f64::NEG_INFINITY; dims];
    let mut n = 0usize;
    fn put(p: &[f64], dims: usize, lo: &mut [f64], hi: &mut [f64], n: &mut usize) {
        if *n > 5000 {
            return;
        }
        for i in 0..dims {
            if let (Some(&v), Some(l), Some(h)) = (p.get(i), lo.get_mut(i), hi.get_mut(i)) {
                *l = min(*l, v);
                *h = max(*h, v);
            }
        }
        *n = n.saturating_add(1);
    }
    fn walk(v: Option<&J>, d: i32, dims: usize, lo: &mut [f64], hi: &mut [f64], n: &mut usize) {
        if *n > 5000 || d < 0 {
            return;
        }
        let Some(val) = v else { return };
        if let Some(a) = val.as_array() {
            if (a.len() == dims || (dims == 2 && a.len() == 3)) && a.iter().all(fin_num) {
                let p: Vec<f64> = a.iter().filter_map(J::as_f64).collect();
                put(&p, dims, lo, hi, n);
                return;
            }
            for x in a {
                walk(Some(x), d - 1, dims, lo, hi, n);
            }
            return;
        }
        if let Some(o) = val.as_object() {
            let x = o.get("x").and_then(J::as_f64);
            let y = o.get("y").and_then(J::as_f64);
            let z = o.get("z").and_then(J::as_f64);
            if x.is_some_and(f64::is_finite) && y.is_some_and(f64::is_finite) && (dims == 2 || z.is_some_and(f64::is_finite)) {
                let p = if dims == 2 {
                    vec![x.unwrap_or(0.0), y.unwrap_or(0.0)]
                } else {
                    vec![x.unwrap_or(0.0), y.unwrap_or(0.0), z.unwrap_or(0.0)]
                };
                put(&p, dims, lo, hi, n);
                return;
            }
            for v in o.values() {
                walk(Some(v), d - 1, dims, lo, hi, n);
            }
        }
    }
    walk(obj, depth, dims, &mut lo, &mut hi, &mut n);
    if n == 0 {
        return None;
    }
    let mut out = lo;
    out.extend(hi);
    Some(out)
}

/// A model box on screen: the rectangle round its projected corners `[x, y, w, h]`, or None when none is drawable.
pub fn box_rect(b: &[f64], to_screen: impl Fn(&[f64]) -> Option<Vec<f64>>) -> Option<[f64; 4]> {
    let n = b.len() / 2;
    let corners: Vec<Vec<f64>> = if n == 2 {
        let (b0, b1, b2, b3) = (b.first().copied()?, b.get(1).copied()?, b.get(2).copied()?, b.get(3).copied()?);
        vec![vec![b0, b1], vec![b2, b1], vec![b0, b3], vec![b2, b3]]
    } else {
        let g = |i: usize| b.get(i).copied().unwrap_or(0.0);
        let mut c = Vec::with_capacity(8);
        for i in 0..8usize {
            let x = if i & 1 != 0 { g(3) } else { g(0) };
            let y = if i & 2 != 0 { g(4) } else { g(1) };
            let z = if i & 4 != 0 { g(5) } else { g(2) };
            c.push(vec![x, y, z]);
        }
        c
    };
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut any = false;
    for c in &corners {
        let Some(s) = to_screen(c) else { continue };
        let (Some(sx), Some(sy)) = (s.first().copied().filter(|v| v.is_finite()), s.get(1).copied().filter(|v| v.is_finite())) else {
            continue;
        };
        any = true;
        x0 = min(x0, sx);
        y0 = min(y0, sy);
        x1 = max(x1, sx);
        y1 = max(y1, sy);
    }
    any.then_some([x0, y0, x1 - x0, y1 - y0])
}

/// Ease a shown point toward the newest one: about 63 % of the way every `tau` ms; a jump of a new space snaps.
pub fn ease(shown: Option<&[f64]>, target: Option<&[f64]>, dt: f64, tau: f64) -> Option<Vec<f64>> {
    let target = target?;
    let Some(shown) = shown.filter(|s| s.len() == target.len()) else { return Some(target.to_vec()) };
    let k = 1.0 - (-dt.max(0.0) / tau).exp();
    Some(shown.iter().zip(target.iter()).map(|(v, t)| v + (t - v) * k).collect())
}

pub const CAMERAS_KEY: &str = "cc-live-cameras";
pub const CAM_LINE: f64 = 34.0;
pub const CAM_HIT: f64 = 26.0;
pub const CAM_SAME: f64 = 0.05;

fn vec3(v: Option<&J>) -> Option<Vec<f64>> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    let out: Vec<f64> = a.iter().filter_map(J::as_f64).collect();
    if out.len() == 3 && out.iter().all(|x| x.is_finite()) { Some(out) } else { None }
}

/// Where someone's camera shows in this window: `{ at, dir, line }`, or None when it is not drawable here.
pub fn camera_mark(p: Option<&J>, here: &str, to_screen: impl Fn(&[f64]) -> Option<Vec<f64>>, w: f64, h: f64, own: Option<&J>) -> J {
    let Some(v) = p.and_then(|x| x.get("vw")) else { return J::Null };
    if v.get("k").and_then(J::as_str) != Some("3d") {
        return J::Null;
    }
    if p.and_then(|x| x.get("sp")).and_then(J::as_str) != Some(here) {
        return J::Null;
    }
    let (Some(e), Some(t)) = (vec3(v.get("e")), vec3(v.get("t"))) else { return J::Null };
    if let Some(own) = own
        && own.get("k").and_then(J::as_str) == Some("3d")
        && let (Some(oe), Some(ot)) = (vec3(own.get("e")), vec3(own.get("t")))
    {
        let d = hypot3(v_e(&oe, 0) - v_e(&ot, 0), v_e(&oe, 1) - v_e(&ot, 1), v_e(&oe, 2) - v_e(&ot, 2));
        let de = hypot3(v_e(&e, 0) - v_e(&oe, 0), v_e(&e, 1) - v_e(&oe, 1), v_e(&e, 2) - v_e(&oe, 2));
        if de <= d * CAM_SAME {
            return J::Null;
        }
    }
    let Some(at) = to_screen(&e) else { return J::Null };
    let (Some(ax), Some(ay)) = (at.first().copied().filter(|x| x.is_finite()), at.get(1).copied().filter(|x| x.is_finite())) else {
        return J::Null;
    };
    if ax < 0.0 || ay < 0.0 || ax > w || ay > h {
        return J::Null;
    }
    for k in [1.0, 0.5, 0.25, 0.1, 0.02] {
        let qpt: Vec<f64> = e.iter().zip(t.iter()).map(|(a, b)| a + (b - a) * k).collect();
        let Some(q) = to_screen(&qpt) else { continue };
        let (Some(qx), Some(qy)) = (q.first().copied().filter(|x| x.is_finite()), q.get(1).copied().filter(|x| x.is_finite())) else {
            continue;
        };
        let dx = qx - ax;
        let dy = qy - ay;
        let n = dx.hypot(dy);
        if n < 2.0 {
            break;
        }
        let line = if k == 1.0 { min(CAM_LINE, n) } else { CAM_LINE };
        return json!({ "at": [ax, ay], "dir": [dx / n, dy / n], "line": line });
    }
    json!({ "at": [ax, ay], "dir": J::Null, "line": 0.0 })
}

fn v_e(v: &[f64], i: usize) -> f64 {
    v.get(i).copied().unwrap_or(0.0)
}

// ---------------------------------------------------------------- live-follow.js

pub const VIEW_EVERY: u32 = 120;
pub const LIST_EVERY: u32 = 1000;

fn r6(v: f64) -> f64 {
    round(v * 1_000_000.0) / 1_000_000.0
}

fn vec_n(v: Option<&J>, n: usize) -> Option<Vec<f64>> {
    let a = v?.as_array()?;
    if a.len() != n {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for x in a {
        let v = x.as_f64().filter(|x| x.is_finite())?;
        out.push(r6(v));
    }
    Some(out)
}

fn pos(v: Option<&J>) -> Option<f64> {
    let n = v?.as_f64()?;
    (n.is_finite() && n > 0.0).then(|| r6(n))
}

/// A view body, checked (ours before it goes out, someone else's as it came in): a clean copy or None.
pub fn view_body(v: Option<&J>) -> Option<J> {
    let v = v.filter(|x| x.is_object() || x.is_array())?;
    match v.get("k").and_then(J::as_str)? {
        "2d" => {
            let c = vec_n(v.get("c"), 2)?;
            let u = pos(v.get("u"))?;
            let w = pos(v.get("w"))?;
            let h = pos(v.get("h"))?;
            Some(json!({ "k": "2d", "c": c, "u": u, "w": w, "h": h }))
        }
        "3d" => {
            let e = vec_n(v.get("e"), 3)?;
            let t = vec_n(v.get("t"), 3)?;
            if e == t {
                return None;
            }
            let mut out = Map::new();
            out.insert("k".into(), J::String("3d".into()));
            out.insert("e".into(), J::Array(e.into_iter().map(|x| json!(x)).collect()));
            out.insert("t".into(), J::Array(t.into_iter().map(|x| json!(x)).collect()));
            if let Some(up) = vec_n(v.get("up"), 3) {
                out.insert("up".into(), J::Array(up.into_iter().map(|x| json!(x)).collect()));
            }
            if let Some(f) = pos(v.get("f"))
                && f < 180.0
            {
                out.insert("f".into(), json!(f));
            }
            if cc_cad::js::truthy(v.get("o")) {
                out.insert("o".into(), json!(1));
            }
            if let Some(z) = pos(v.get("z")) {
                out.insert("z".into(), json!(z));
            }
            Some(J::Object(out))
        }
        _ => None,
    }
}

/// Model units per CSS px that show all of someone's 2D view in a w × h window.
pub fn fit_units(their: Option<&J>, w: f64, h: f64) -> Option<f64> {
    let their = their?;
    if !(w > 0.0) || !(h > 0.0) {
        return None;
    }
    let u = their.get("u")?.as_f64()?;
    let tw = their.get("w")?.as_f64()?;
    let th = their.get("h")?.as_f64()?;
    if ![u, tw, th].iter().all(|x| x.is_finite()) {
        return None;
    }
    Some(u * max(tw / w, th / h))
}

/// Two 2D views the same, to within `px` pixels of centre and 1 % of scale.
pub fn same_2d(a: Option<&J>, b: Option<&J>, px: f64) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    let ua = a.get("u").and_then(J::as_f64).unwrap_or(f64::NAN);
    let ub = b.get("u").and_then(J::as_f64).unwrap_or(f64::NAN);
    if !ua.is_finite() || !ub.is_finite() || ua <= 0.0 || ub <= 0.0 {
        return false;
    }
    let (Some(ac), Some(bc)) = (vec_n(a.get("c"), 2), vec_n(b.get("c"), 2)) else { return false };
    let u = max(ua, ub);
    let (ac0, ac1) = (v_e(&ac, 0), v_e(&ac, 1));
    let (bc0, bc1) = (v_e(&bc, 0), v_e(&bc, 1));
    (ac0 - bc0).abs() <= u * px && (ac1 - bc1).abs() <= u * px && (ua / ub).ln().abs() <= 0.01
}

/// Two 3D views the same: eye and target within 0.5 % of the viewing distance, same projection.
pub fn same_3d(a: Option<&J>, b: Option<&J>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    let (Some(ae), Some(at)) = (vec_n(a.get("e"), 3), vec_n(a.get("t"), 3)) else { return false };
    let (Some(be), Some(bt)) = (vec_n(b.get("e"), 3), vec_n(b.get("t"), 3)) else { return false };
    let d = hypot3(v_e(&ae, 0) - v_e(&at, 0), v_e(&ae, 1) - v_e(&at, 1), v_e(&ae, 2) - v_e(&at, 2));
    let d = if d == 0.0 { 1.0 } else { d };
    let tol = d * 0.005;
    let near = |p: &[f64], q: &[f64]| hypot3(v_e(p, 0) - v_e(q, 0), v_e(p, 1) - v_e(q, 1), v_e(p, 2) - v_e(q, 2)) <= tol;
    let oa = cc_cad::js::truthy(a.get("o"));
    let ob = cc_cad::js::truthy(b.get("o"));
    if oa != ob || !near(&ae, &be) || !near(&at, &bt) {
        return false;
    }
    let za = a.get("z").and_then(J::as_f64).filter(|z| *z != 0.0);
    let zb = b.get("z").and_then(J::as_f64).filter(|z| *z != 0.0);
    match (za, zb) {
        (Some(x), Some(y)) if x > 0.0 && y > 0.0 => (x / y).ln().abs() <= 0.01,
        (Some(_), Some(_)) => false,
        _ => true,
    }
}

/// "Edited …" for a time `ms` ago: (key, n) where n is None for the "now" key.
pub fn ago_key(ms: f64) -> (&'static str, Option<i64>) {
    if !ms.is_finite() || ms < 60_000.0 {
        return ("live.class.edited_now", None);
    }
    if ms < 3_600_000.0 {
        return ("live.class.edited_min", Some((ms / 60_000.0).floor() as i64));
    }
    ("live.class.edited_h", Some((ms / 3_600_000.0).floor() as i64))
}

// ---------------------------------------------------------------- live-classroom.js

pub const CLASS_VERSION: i64 = 1;
pub const THUMB_EVERY: u32 = 5000;
pub const THUMB_MIN_GAP: u32 = 2500;
pub const THUMB_W: u32 = 192;
pub const THUMB_H: u32 = 120;
pub const MAX_THUMB: usize = 32 * 1024;
pub const MAX_COPY: usize = 3 * 1024 * 1024;
pub const CHUNK: usize = 400 * 1024;
pub const SNAP_EVERY: u32 = 100;
pub const OPS_KEEP: usize = 1024 * 1024;

/// One class op as the server and every other client see it: opaque.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WireOp {
    pub op: String,
    pub r: String,
    pub d: String,
    pub k: String,
    pub b: Vec<u8>,
    pub x: Option<String>,
}

/// `wireOp(room, dir, kind, sealed, x)`.
pub fn wire_op(room: &str, dir: &str, kind: &str, sealed: Vec<u8>, x: Option<&str>) -> WireOp {
    WireOp { op: "cls".into(), r: room.to_string(), d: dir.to_string(), k: kind.to_string(), b: sealed, x: x.map(str::to_string) }
}

pub fn is_cls_op(o: Option<&WireOp>) -> bool {
    o.is_some_and(|o| o.op == "cls")
}

/// What the host's window refuses before it commits (`adapter.validate`): None when acceptable, else "malformed"
/// or "too big".
pub fn check_wire_ops(ops: &[WireOp]) -> Option<&'static str> {
    if ops.is_empty() || ops.len() > 8 {
        return Some("malformed");
    }
    for o in ops {
        if !is_cls_op(Some(o)) {
            return Some("malformed");
        }
        if !is_room(&o.r) || (o.d != "s" && o.d != "t") || o.k.chars().count() > 2 {
            return Some("malformed");
        }
        if o.b.len() > 900 * 1024 {
            return Some("too big");
        }
    }
    None
}

fn is_room(r: &str) -> bool {
    let Some(rest) = r.strip_prefix('s') else { return false };
    !rest.is_empty() && rest.len() <= 9 && rest.chars().all(|c| c.is_ascii_digit())
}

/// "3 min ago" from a number of ms: (key, n).
pub fn ago_parts(ms: f64) -> (&'static str, i64) {
    let s = round((ms.max(0.0)) / 1000.0).max(0.0) as i64;
    if s < 90 {
        return ("live.cr.ago.s", s);
    }
    let m = round((s as f64) / 60.0) as i64;
    if m < 90 {
        return ("live.cr.ago.m", m);
    }
    ("live.cr.ago.h", round((m as f64) / 60.0) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn colours_names_and_bodies() {
        assert_eq!(PEOPLE.len(), 8);
        assert_eq!(person_colour(None), "#c8102e");
        assert_eq!(person_colour(Some(&json!(1))), "#c8102e");
        assert_eq!(person_colour(Some(&json!(-1))), "#6a3fd6");
        assert_eq!(person_colour(Some(&json!(2.9))), "#1f6fd1");
        assert_eq!(person_colour(Some(&json!("3"))), "#d9640a");
        assert_eq!(clean_name(Some(" a\u{0000}b\n c "), 24), "a b c");
        assert_eq!(clean_name(Some(&"x".repeat(30)), 24), format!("{}…", "x".repeat(23)));
        assert_eq!(clean_name(Some("hello"), 3), "he…");
        assert_eq!(clean_name(Some(""), 24), "");
        assert_eq!(clean_name(None, 24), "");
        assert_eq!(
            cap_boxes(Some(&json!([[0, 0, 1, 1], [2, 2, 3, 3], [5, 5, 6, 6]])), 2),
            vec![vec![0.0, 0.0, 1.0, 1.0], vec![2.0, 2.0, 6.0, 6.0]]
        );
        let body = presence_body(Some(
            &json!({"sp": " S\u{0000}1 ", "cur": [1.0004, 2.0006, 3.0], "sel": [[0,0,1.2345,1],[2,2,3,3]], "cmd": "line"}),
        ));
        assert_eq!(body, json!({"sp":"S 1","cur":[1.0,2.001,3.0],"sel":[[0.0,0.0,1.235,1.0],[2.0,2.0,3.0,3.0]],"cmd":"line"}));
        let rp = read_presence(Some(&json!({"sp":"Space","cur":[1,2],"sel":[[0,0,1,1],[9,9,8,8],[1,2,3]],"cmd":"x".repeat(40)}))).unwrap();
        assert_eq!(rp.get("sp"), Some(&json!("Space")));
        assert_eq!(rp.get("sel"), Some(&json!([[0.0, 0.0, 1.0, 1.0], [9.0, 9.0, 8.0, 8.0]])));
        assert_eq!(rp.get("cmd"), Some(&json!(format!("{}…", "x".repeat(31)))));
        assert_eq!(read_presence(None), None);
        assert_eq!(read_presence(Some(&json!({}))), Some(json!({"sp":"","cur":null,"sel":[],"cmd":""})));
    }

    #[test]
    fn boxes_ease_and_views() {
        let pb = points_box(Some(&json!({"a":{"x":1,"y":2,"z":3},"b":[[4,5,6],[7,8,9]]})), 3, 4);
        assert_eq!(pb, Some(vec![1.0, 2.0, 3.0, 7.0, 8.0, 9.0]));
        assert_eq!(points_box(Some(&json!({"x":1,"y":2})), 2, 4), Some(vec![1.0, 2.0, 1.0, 2.0]));
        assert_eq!(points_box(Some(&json!({})), 3, 4), None);
        assert_eq!(points_box(Some(&json!({"a":[1,2]})), 3, 4), None);
        assert_eq!(box_rect(&[0.0, 0.0, 10.0, 10.0], |p| Some(vec![p[0] * 2.0, p[1] * 2.0])), Some([0.0, 0.0, 20.0, 20.0]));
        assert_eq!(
            box_rect(&[0.0, 0.0, 1.0, 1.0, 2.0, 2.0], |p| if p[1] > 0.0 { Some(vec![p[0], p[1]]) } else { None }),
            Some([0.0, 2.0, 1.0, 0.0])
        );
        assert_eq!(ease(None, Some(&[1.0, 2.0]), 100.0, 70.0), Some(vec![1.0, 2.0]));
        let ev = ease(Some(&[0.0, 0.0]), Some(&[10.0, 0.0]), 70.0, 70.0).unwrap();
        assert!((ev[0] - 6.321205588285577).abs() < 1e-9);
        assert_eq!(ease(Some(&[0.0, 0.0]), Some(&[10.0, 0.0]), 0.0, 70.0), Some(vec![0.0, 0.0]));

        let v2 = json!({"k":"2d","c":[1.0,2.0],"u":2.0,"w":100.0,"h":50.0});
        assert_eq!(view_body(Some(&v2)), Some(v2.clone()));
        assert_eq!(view_body(Some(&json!({"k":"2d","c":[1,2],"u":0,"w":1,"h":1}))), None);
        assert_eq!(view_body(Some(&json!({"k":"3d","e":[1,2,3],"t":[1,2,3]}))), None);
        let v3 = json!({"k":"3d","e":[1.0,2.0,3.0],"t":[4.0,5.0,6.0],"up":[0.0,1.0,0.0],"f":60.0,"o":1,"z":2.0});
        assert_eq!(view_body(Some(&v3)), Some(v3.clone()));
        assert_eq!(view_body(Some(&json!({"k":"x"}))), None);
        assert_eq!(fit_units(Some(&json!({"u":2,"w":100,"h":50})), 200.0, 50.0), Some(2.0));
        assert_eq!(fit_units(None, 1.0, 1.0), None);
        assert_eq!(fit_units(Some(&json!({"u":1,"w":10,"h":10})), 0.0, 1.0), None);
        assert!(same_2d(Some(&json!({"c":[0,0],"u":1})), Some(&json!({"c":[1,0],"u":1})), 1.5));
        assert!(!same_2d(Some(&json!({"c":[0,0],"u":1})), Some(&json!({"c":[2,0],"u":1})), 1.5));
        assert!(same_2d(Some(&json!({"c":[0,0],"u":1})), Some(&json!({"c":[0,0],"u":1.005})), 1.5));
        assert!(!same_2d(None, None, 1.5));
        assert!(same_3d(Some(&json!({"e":[0,0,0],"t":[10,0,0]})), Some(&json!({"e":[0.01,0,0],"t":[10,0,0]}))));
        assert!(!same_3d(Some(&json!({"e":[0,0,0],"t":[10,0,0]})), Some(&json!({"e":[1,0,0],"t":[10,0,0]}))));
        assert!(same_3d(Some(&json!({"e":[0,0,0],"t":[10,0,0],"o":1,"z":2})), Some(&json!({"e":[0,0,0],"t":[10,0,0],"o":1,"z":2.01}))));
        assert_eq!(ago_key(0.0), ("live.class.edited_now", None));
        assert_eq!(ago_key(59_999.0), ("live.class.edited_now", None));
        assert_eq!(ago_key(60_000.0), ("live.class.edited_min", Some(1)));
        assert_eq!(ago_key(119_999.0), ("live.class.edited_min", Some(1)));
        assert_eq!(ago_key(3_600_000.0), ("live.class.edited_h", Some(1)));
        assert_eq!(ago_key(-5.0), ("live.class.edited_now", None));
        assert_eq!(ago_key(f64::NAN), ("live.class.edited_now", None));
    }

    #[test]
    fn classroom_envelopes_and_ago() {
        let w = wire_op("s1", "s", "snap", vec![1, 2], Some("x1"));
        assert_eq!(w, WireOp { op: "cls".into(), r: "s1".into(), d: "s".into(), k: "snap".into(), b: vec![1, 2], x: Some("x1".into()) });
        assert!(is_cls_op(Some(&w)));
        assert_eq!(check_wire_ops(&[]), Some("malformed"));
        let ok = wire_op("s1", "s", "ok", vec![1, 2], None);
        assert_eq!(check_wire_ops(std::slice::from_ref(&ok)), None);
        assert_eq!(check_wire_ops(std::slice::from_ref(&w)), Some("malformed"), "a kind longer than two characters is malformed");
        assert_eq!(check_wire_ops(&[wire_op("x1", "s", "ok", vec![1], None)]), Some("malformed"));
        let many: Vec<WireOp> = (0..9).map(|_| ok.clone()).collect();
        assert_eq!(check_wire_ops(&many), Some("malformed"));
        let big = wire_op("s1", "s", "ok", vec![0; 900 * 1024 + 1], None);
        assert_eq!(check_wire_ops(&[big]), Some("too big"));
        assert_eq!(ago_parts(0.0), ("live.cr.ago.s", 0));
        assert_eq!(ago_parts(89_999.0), ("live.cr.ago.m", 2));
        assert_eq!(ago_parts(90_000.0), ("live.cr.ago.m", 2));
        assert_eq!(ago_parts(5_399_999.0), ("live.cr.ago.h", 2));
        assert_eq!(ago_parts(5_400_000.0), ("live.cr.ago.h", 2));
        assert_eq!(ago_parts(-1000.0), ("live.cr.ago.s", 0));
        assert_eq!(CLASS_VERSION, 1);
        assert_eq!(MAX_COPY, 3 * 1024 * 1024);
        assert_eq!(CHUNK, 400 * 1024);
    }
}
