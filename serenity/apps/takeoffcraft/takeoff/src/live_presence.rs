//! `live-presence.js` (0.9 SU.1112, shared by the apps): the pure parts of who is where in a Studio Live session —
//! the people colours, a name/space/command from someone else, the presence body a window sends and reads, selection
//! boxes, the box round a model object's points, a box on screen and the easing of a shown pointer. The page's
//! overlay, the people list and the timers are the UI's.

use serde_json::{Value, json};

use crate::jv;

/// Colours for people: the site's eight layer colours.
pub const PEOPLE: [&str; 8] = ["#c8102e", "#1f6fd1", "#d9640a", "#b5179e", "#9a7b00", "#1d8a4b", "#6a3fd6", "#008c9e"];
pub const NAME_MAX: usize = 24;
pub const SEL_MAX: usize = 16;
pub const CMD_MAX: usize = 32;
pub const SPACE_MAX: usize = 160;
pub const SEND_EVERY: f64 = 33.0;
pub const SLOW_EVERY: f64 = 250.0;
/// Other people's cameras: "Show cameras" (on unless turned off in this browser), its line and hit sizes.
pub const CAMERAS_KEY: &str = "cc-live-cameras";
pub const CAM_LINE: f64 = 34.0;
pub const CAM_HIT: f64 = 26.0;
pub const CAM_SAME: f64 = 0.05;

fn round3(v: f64) -> f64 {
    cc_m3d::js::round(v * 1000.0) / 1000.0
}

/// `fin`: a finite number in the JSON.
fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// `personColour(c)`: the colour of a person's number (1-based, wrapping, missing = 1).
pub fn person_colour(c: Option<&Value>) -> String {
    let n = jv::to_number(c);
    let n = if n == 0.0 || n.is_nan() { 1.0 } else { n }.trunc();
    if !n.is_finite() {
        return String::new();
    }
    let len = PEOPLE.len() as f64;
    let i = (((n - 1.0) % len) + len) % len;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = i as usize;
    PEOPLE.get(i).copied().unwrap_or("").to_string()
}

fn is_control(c: char) -> bool {
    let u = c as u32;
    u <= 0x1f || u == 0x7f || u == 0x2028 || u == 0x2029 || (0x202a..=0x202e).contains(&u) || (0x2066..=0x2069).contains(&u)
}

/// `cleanName(s, max)`: one line, no direction overrides, whitespace collapsed, at most `max` UTF-16 units (with `…`).
pub fn clean_name(s: Option<&Value>, max: usize) -> String {
    let raw = jv::to_string_or_empty(s);
    let mut out = String::new();
    let mut pending = false;
    for c in raw.chars() {
        let c = if is_control(c) { ' ' } else { c };
        if jv::is_space(c) {
            pending = true;
        } else {
            if pending && !out.is_empty() {
                out.push(' ');
            }
            pending = false;
            out.push(c);
        }
    }
    let len16: usize = out.chars().map(char::len_utf16).sum();
    if len16 > max {
        let mut cut = String::new();
        let mut n = 0usize;
        let limit = max.saturating_sub(1);
        for c in out.chars() {
            let w = c.len_utf16();
            if n.saturating_add(w) > limit {
                break;
            }
            cut.push(c);
            n = n.saturating_add(w);
        }
        cut.push('…');
        return cut;
    }
    out
}

/// `point(p)`: `[x, y]` or `[x, y, z]` of finite numbers, rounded to 3 decimals; None otherwise.
fn point_nums(p: Option<&Value>) -> Option<Vec<f64>> {
    let a = p?.as_array()?;
    if !(a.len() == 2 || a.len() == 3) || !a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite)) {
        return None;
    }
    Some(a.iter().filter_map(Value::as_f64).map(round3).collect())
}

/// `box(b)`: four (2D) or six (3D) finite numbers, rounded to 3 decimals; None otherwise.
fn box_nums(b: Option<&Value>) -> Option<Vec<f64>> {
    let a = b?.as_array()?;
    if !(a.len() == 4 || a.len() == 6) || !a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite)) {
        return None;
    }
    Some(a.iter().filter_map(Value::as_f64).map(round3).collect())
}

fn nums_json(v: &[f64]) -> Value {
    Value::Array(v.iter().map(|x| jv::n(*x)).collect())
}

/// `capBoxes(list, max)`: the first max-1 boxes as they are, the rest as one box round them all (same dimension only).
pub fn cap_boxes(list: Option<&Value>, max: usize) -> Vec<Vec<f64>> {
    let ok: Vec<Vec<f64>> =
        list.and_then(Value::as_array).map(|a| a.iter().filter_map(|b| box_nums(Some(b))).collect()).unwrap_or_default();
    if ok.len() <= max {
        return ok;
    }
    let keep: Vec<Vec<f64>> = ok.iter().take(max.saturating_sub(1)).cloned().collect();
    let rest: Vec<&Vec<f64>> = ok.iter().skip(max.saturating_sub(1)).collect();
    let Some(first) = rest.first() else { return keep };
    let n = first.len() / 2;
    let mut u = (*first).clone();
    for b in rest {
        if b.len() != u.len() {
            continue;
        }
        for i in 0..n {
            let lo = u.get(i).copied().unwrap_or(f64::INFINITY).min(b.get(i).copied().unwrap_or(f64::INFINITY));
            let hi = u.get(n + i).copied().unwrap_or(f64::NEG_INFINITY).max(b.get(n + i).copied().unwrap_or(f64::NEG_INFINITY));
            if let Some(slot) = u.get_mut(i) {
                *slot = lo;
            }
            if let Some(slot) = u.get_mut(n + i) {
                *slot = hi;
            }
        }
    }
    let mut out = keep;
    out.push(u);
    out
}

/// `presenceBody({ sp, cur, sel, cmd })`: what this window sends, every field checked and rounded.
pub fn presence_body(sp: Option<&Value>, cur: Option<&Value>, sel: Option<&Value>, cmd: Option<&Value>) -> Value {
    let s: Option<Vec<Vec<f64>>> = if sel.is_some_and(Value::is_array) { Some(cap_boxes(sel, SEL_MAX)) } else { None };
    let sel_out = match s {
        Some(v) if !v.is_empty() => Value::Array(v.iter().map(|b| nums_json(b)).collect()),
        _ => Value::Null,
    };
    json!({
        "sp": clean_name(sp, SPACE_MAX),
        "cur": point_nums(cur).map_or(Value::Null, |p| nums_json(&p)),
        "sel": sel_out,
        "cmd": clean_name(cmd, CMD_MAX),
    })
}

/// `readPresence(p)`: someone else's presence as it arrived (any shape) → the checked body, or None.
pub fn read_presence(p: Option<&Value>) -> Option<Value> {
    let p = p?;
    if p.is_null() || !(p.is_object() || p.is_array()) {
        return None;
    }
    let sel: Vec<Value> = p
        .get("sel")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(SEL_MAX).filter_map(|b| box_nums(Some(b))).map(|b| nums_json(&b)).collect())
        .unwrap_or_default();
    let sp = match jv::str(p.get("sp")) {
        Some(s) => clean_name(Some(&Value::String(s.to_string())), SPACE_MAX),
        None => String::new(),
    };
    let cmd = match jv::str(p.get("cmd")) {
        Some(s) => clean_name(Some(&Value::String(s.to_string())), CMD_MAX),
        None => String::new(),
    };
    Some(json!({
        "sp": sp,
        "cur": point_nums(p.get("cur")).map_or(Value::Null, |pt| nums_json(&pt)),
        "sel": Value::Array(sel),
        "cmd": cmd,
    }))
}

fn walk_points(v: &Value, d: i32, dims: usize, lo: &mut [f64], hi: &mut [f64], n: &mut usize) {
    if *n > 5000 || d < 0 || v.is_null() {
        return;
    }
    if let Some(a) = v.as_array() {
        let is_point = (a.len() == dims || (dims == 2 && a.len() == 3)) && a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite));
        if is_point {
            for i in 0..dims {
                let x = a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
                if let Some(slot) = lo.get_mut(i) {
                    *slot = slot.min(x);
                }
                if let Some(slot) = hi.get_mut(i) {
                    *slot = slot.max(x);
                }
            }
            *n = (*n).saturating_add(1);
            return;
        }
        for x in a {
            walk_points(x, d.saturating_sub(1), dims, lo, hi, n);
        }
        return;
    }
    if let Some(o) = v.as_object() {
        let x = fin(o.get("x"));
        let y = fin(o.get("y"));
        let z = fin(o.get("z"));
        if let (Some(x), Some(y)) = (x, y)
            && (dims == 2 || z.is_some())
        {
            let p = if dims == 2 { [x, y, 0.0] } else { [x, y, z.unwrap_or(f64::NAN)] };
            for i in 0..dims {
                let v = p.get(i).copied().unwrap_or(f64::NAN);
                if let Some(slot) = lo.get_mut(i) {
                    *slot = slot.min(v);
                }
                if let Some(slot) = hi.get_mut(i) {
                    *slot = slot.max(v);
                }
            }
            *n = (*n).saturating_add(1);
            return;
        }
        for x in o.values() {
            walk_points(x, d.saturating_sub(1), dims, lo, hi, n);
        }
    }
}

/// `pointsBox(obj, dims, depth)`: the box round every point in a model object (arrays of `dims` numbers and
/// `{x, y(, z)}` records, a few levels down); None when it holds no point.
pub fn points_box(obj: Option<&Value>, dims: usize, depth: i32) -> Option<Value> {
    if dims == 0 || dims > 3 {
        return None;
    }
    let mut lo = vec![f64::INFINITY; dims];
    let mut hi = vec![f64::NEG_INFINITY; dims];
    let mut n = 0usize;
    if let Some(v) = obj {
        walk_points(v, depth, dims, &mut lo, &mut hi, &mut n);
    }
    if n == 0 {
        return None;
    }
    let mut out = lo;
    out.extend(hi);
    Some(nums_json(&out))
}

/// `boxRect(b, toScreen)`: the rectangle round the box's projected corners `[x, y, w, h]`, or None when none is
/// drawable. `to_screen` maps a model point (2 or 3 numbers) to CSS px.
pub fn box_rect(b: &[f64], to_screen: &mut dyn FnMut(&[f64]) -> Option<[f64; 2]>) -> Option<[f64; 4]> {
    let at = |i: usize| b.get(i).copied().unwrap_or(f64::NAN);
    let mut corners: Vec<Vec<f64>> = Vec::new();
    match b.len() {
        4 => {
            corners.push(vec![at(0), at(1)]);
            corners.push(vec![at(2), at(1)]);
            corners.push(vec![at(0), at(3)]);
            corners.push(vec![at(2), at(3)]);
        }
        6 => {
            for i in 0u32..8 {
                corners.push(vec![
                    if i & 1 != 0 { at(3) } else { at(0) },
                    if i & 2 != 0 { at(4) } else { at(1) },
                    if i & 4 != 0 { at(5) } else { at(2) },
                ]);
            }
        }
        _ => return None,
    }
    let (mut x0, mut y0, mut x1, mut y1, mut any) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, false);
    for c in &corners {
        let Some(s) = to_screen(c) else { continue };
        let Some(sx) = s.first().copied() else { continue };
        let Some(sy) = s.get(1).copied() else { continue };
        if !(sx.is_finite() && sy.is_finite()) {
            continue;
        }
        any = true;
        x0 = x0.min(sx);
        y0 = y0.min(sy);
        x1 = x1.max(sx);
        y1 = y1.max(sy);
    }
    any.then(|| [x0, y0, x1 - x0, y1 - y0])
}

/// `ease(shown, target, dt, tau)`: about 63 % of the way to the newest point every `tau` ms; a jump of a new shape
/// snaps.
pub fn ease(shown: Option<&[f64]>, target: Option<&[f64]>, dt: f64, tau: f64) -> Option<Vec<f64>> {
    let target = target?;
    let Some(shown) = shown.filter(|s| s.len() == target.len()) else { return Some(target.to_vec()) };
    let dt = if dt.is_nan() { f64::NAN } else { dt.max(0.0) };
    let k = 1.0 - (-(dt / tau)).exp();
    Some(shown.iter().zip(target).map(|(v, t)| v + (t - v) * k).collect())
}

/// The "Show cameras" switch of this browser: on unless it was turned off (`'0'`).
pub fn cameras_on(stored: Option<&Value>) -> bool {
    stored.and_then(Value::as_str) != Some("0")
}

/// What to store for the switch: on removes the key (None), off stores `'0'`.
pub fn cameras_setting(on: bool) -> Option<&'static str> {
    if on { None } else { Some("0") }
}

fn arr3(v: Option<&Value>) -> [f64; 3] {
    let a = v.and_then(Value::as_array);
    let at = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN);
    [at(0), at(1), at(2)]
}

/// `cameraMark(p, here, toScreen, w, h, own)`: where someone's camera shows in this window — `{ at, dir, line }` or
/// None (not a 3D view, another space, behind this camera, off the view, or sitting on this window's own eye).
pub fn camera_mark(
    p: Option<&Value>,
    here: &str,
    to_screen: &mut dyn FnMut(&[f64]) -> Option<[f64; 2]>,
    w: f64,
    h: f64,
    own: Option<&Value>,
) -> Option<Value> {
    let p = p?;
    let v = p.get("vw")?;
    if jv::str(v.get("k")) != Some("3d") || jv::str(p.get("sp")) != Some(here) {
        return None;
    }
    let e = arr3(v.get("e"));
    let t = arr3(v.get("t"));
    if let Some(own) = own.filter(|o| jv::str(o.get("k")) == Some("3d")) {
        let oe = arr3(own.get("e"));
        let ot = arr3(own.get("t"));
        let d = cc_m3d::js::hypot3(oe[0] - ot[0], oe[1] - ot[1], oe[2] - ot[2]);
        if cc_m3d::js::hypot3(e[0] - oe[0], e[1] - oe[1], e[2] - oe[2]) <= d * CAM_SAME {
            return None;
        }
    }
    let at = to_screen(&e)?;
    if !(at[0].is_finite() && at[1].is_finite()) || at[0] < 0.0 || at[1] < 0.0 || at[0] > w || at[1] > h {
        return None;
    }
    for k in [1.0, 0.5, 0.25, 0.1, 0.02] {
        let qp = [e[0] + (t[0] - e[0]) * k, e[1] + (t[1] - e[1]) * k, e[2] + (t[2] - e[2]) * k];
        let Some(q) = to_screen(&qp) else { continue };
        if !(q[0].is_finite() && q[1].is_finite()) {
            continue;
        }
        let dx = q[0] - at[0];
        let dy = q[1] - at[1];
        let n = cc_m3d::js::hypot2(dx, dy);
        if n < 2.0 {
            break;
        }
        let line = if (k - 1.0).abs() < f64::EPSILON { CAM_LINE.min(n) } else { CAM_LINE };
        return Some(json!({ "at": [at[0], at[1]], "dir": [dx / n, dy / n], "line": line }));
    }
    Some(json!({ "at": [at[0], at[1]], "dir": Value::Null, "line": 0.0 }))
}

/// `mul4(m, v)`: three.js' column-major 4×4 matrix times a vector.
pub fn mat4_mul(m: &[f64; 16], v: [f64; 4]) -> [f64; 4] {
    let at = |i: usize| m.get(i).copied().unwrap_or(f64::NAN);
    let r = |i: usize| at(i) * v[0] + at(4 + i) * v[1] + at(8 + i) * v[2] + at(12 + i) * v[3];
    [r(0), r(1), r(2), r(3)]
}

/// `threeView(...).toScreen(p, w, h)`: a model point (scaled by `scale`) through the world-inverse and projection
/// matrices to the view in CSS px; None behind the camera or outside the clip range.
pub fn three_to_screen(world_inverse: &[f64; 16], projection: &[f64; 16], p: [f64; 3], w: f64, h: f64, scale: f64) -> Option<[f64; 2]> {
    let v = mat4_mul(world_inverse, [p[0] * scale, p[1] * scale, p[2] * scale, 1.0]);
    let q = mat4_mul(projection, v);
    if q[3] <= 1e-9 {
        return None;
    }
    let z = q[2] / q[3];
    if !(-1.0..=1.0).contains(&z) {
        return None;
    }
    Some([((q[0] / q[3]) + 1.0) / 2.0 * w, (1.0 - q[1] / q[3]) / 2.0 * h])
}

/// `threeView(...).toModel(x, y, w, h)`: where the pointer's ray meets the plane through `target` facing the camera
/// (the caller tries its own surface hit first, as `threeView`'s optional `hit`).
pub fn three_to_model(
    projection_inverse: Option<&[f64; 16]>,
    world: Option<&[f64; 16]>,
    target: Option<[f64; 3]>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale: f64,
) -> Option<[f64; 3]> {
    let (Some(pinv), Some(m), Some(t)) = (projection_inverse, world, target) else { return None };
    let nx = (x / w) * 2.0 - 1.0;
    let ny = 1.0 - (y / h) * 2.0;
    let at = |z: f64| -> [f64; 3] {
        let v = mat4_mul(pinv, [nx, ny, z, 1.0]);
        let e = mat4_mul(m, [v[0] / v[3], v[1] / v[3], v[2] / v[3], 1.0]);
        [e[0], e[1], e[2]]
    };
    let a = at(-1.0);
    let b = at(1.0);
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let m8 = m.get(8).copied().unwrap_or(f64::NAN);
    let m9 = m.get(9).copied().unwrap_or(f64::NAN);
    let m10 = m.get(10).copied().unwrap_or(f64::NAN);
    let f = [-m8, -m9, -m10];
    let den = f[0] * d[0] + f[1] * d[1] + f[2] * d[2];
    if den.abs() < 1e-12 {
        return None;
    }
    let k = (f[0] * (t[0] - a[0]) + f[1] * (t[1] - a[1]) + f[2] * (t[2] - a[2])) / den;
    if !k.is_finite() {
        return None;
    }
    Some([(a[0] + d[0] * k) / scale, (a[1] + d[1] * k) / scale, (a[2] + d[2] * k) / scale])
}

/// `people()` of `live-follow.js`: the session's people — this window first, then the host, then by colour number —
/// with the peers whose state is gone/removed/left left out. This window is added in front when the client has not
/// listed itself (`me` is its colour, role and name). The list's rows, words and buttons are the UI's.
pub fn people_order(peers: &[(f64, Value)], me: Option<(f64, &str, &str)>) -> Vec<(f64, Value)> {
    let gone = |p: &Value| p.is_null() || matches!(jv::str(p.get("state")), Some("gone" | "removed" | "left"));
    let my = me.map(|(c, _, _)| c);
    let mut out: Vec<(f64, Value)> = peers.iter().filter(|(_, p)| !gone(p)).map(|(c, p)| (*c, p.clone())).collect();
    if let Some((c, role, name)) = me
        && !out.iter().any(|(x, _)| *x == c)
    {
        out.insert(0, (c, json!({ "c": c, "role": role, "name": name })));
    }
    out.sort_by(|(a, ap), (b, bp)| {
        let key = |c: f64, p: &Value| -> (u8, f64) {
            if Some(c) == my {
                (0, 0.0)
            } else if jv::str(p.get("role")) == Some("host") {
                (1, 0.0)
            } else {
                (2, c)
            }
        };
        let (ka, ca) = key(*a, ap);
        let (kb, cb) = key(*b, bp);
        ka.cmp(&kb).then(ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal))
    });
    out
}

/// One row of the people list (`row()` in `live-follow.js`): the ordered people with each row's data — the cleaned
/// name (empty when someone gave none: the UI says "someone"), colour, whether it is this window or the host, the
/// cleaned command and the space key on the wire, and the edits this window saw from them (count and the `ago_key` of
/// the last one when `at` is there). The live.class.* words are the UI's.
pub fn person_rows(
    peers: &[(f64, Value)],
    me: Option<(f64, &str, &str)>,
    presence: &[(f64, Value)],
    edits: &[(f64, Value)],
    now: f64,
) -> Vec<Value> {
    let q_of = |c: f64| presence.iter().find(|(x, _)| *x == c).map(|(_, v)| v);
    let ed_of = |c: f64| edits.iter().find(|(x, _)| *x == c).map(|(_, v)| v);
    people_order(peers, me)
        .into_iter()
        .map(|(c, p)| {
            let q = q_of(c).cloned().unwrap_or(Value::Null);
            let cmd = jv::str(q.get("cmd")).map(|s| clean_name(Some(&Value::String(s.to_string())), CMD_MAX)).unwrap_or_default();
            let sp = jv::str(q.get("sp")).unwrap_or("").to_string();
            let ed = ed_of(c).cloned().unwrap_or(Value::Null);
            let n = jv::num(ed.get("n")).unwrap_or(0.0);
            let edits_n = if n > 0.0 { n } else { 0.0 };
            let ago = if edits_n > 0.0 {
                jv::num(ed.get("at")).map(|at| {
                    let (k, v) = crate::live_follow::ago_key(now - at);
                    json!({ "key": k, "n": v })
                })
            } else {
                None
            };
            json!({
                "c": c,
                "name": clean_name(p.get("name"), NAME_MAX),
                "colour": person_colour(Some(&json!(c))),
                "me": me.is_some_and(|(mc, _, _)| mc == c),
                "host": jv::str(p.get("role")) == Some("host"),
                "cmd": cmd,
                "sp": sp,
                "edits": edits_n,
                "ago": ago.unwrap_or(Value::Null),
            })
        })
        .collect()
}

/// `others()` and the `frame()` drawing of `live-presence.js`: what the presence overlay draws for the other people —
/// for each one on this space (`sp` cleaned against `here`): the cleaned name, colour, the command, the label
/// (`name — cmd`), the projected selection boxes that fit the view (`box_rect`, under 4× the view each way) and the
/// projected pointer (None when off the view by more than 20 px); and the people on another space (`away`: colour
/// number, name, space). This window and the peers gone/removed/left are left out. Easing, the pointer arrow, labels
/// and cameras are the UI's (use `ease`/`camera_mark`).
pub fn presence_overlay(
    me: Option<f64>,
    presence: &[(f64, Value)],
    peers: &[(f64, Value)],
    here: &str,
    to_screen: &mut dyn FnMut(&[f64]) -> Option<[f64; 2]>,
    w: f64,
    h: f64,
) -> Value {
    let here = clean_name(Some(&Value::String(here.to_string())), SPACE_MAX);
    let peer_of = |c: f64| peers.iter().find(|(x, _)| *x == c).map(|(_, p)| p);
    let gone = |p: &Value| p.is_null() || matches!(jv::str(p.get("state")), Some("gone" | "removed" | "left"));
    let mut here_rows: Vec<Value> = Vec::new();
    let mut away: Vec<Value> = Vec::new();
    for (c, raw) in presence {
        if me == Some(*c) {
            continue;
        }
        if let Some(peer) = peer_of(*c)
            && gone(peer)
        {
            continue;
        }
        let Some(p) = read_presence(Some(raw)) else { continue };
        let name = clean_name(peer_of(*c).and_then(|p| p.get("name")), NAME_MAX);
        let sp = jv::str(p.get("sp")).unwrap_or("").to_string();
        if sp != here {
            away.push(json!({ "c": c, "name": name, "sp": sp, "colour": person_colour(Some(&json!(c))) }));
            continue;
        }
        let mut boxes: Vec<Value> = Vec::new();
        if let Some(a) = p.get("sel").and_then(Value::as_array) {
            for b in a {
                let nums: Vec<f64> = b.as_array().map(|x| x.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
                if let Some(q) = box_rect(&nums, to_screen)
                    && q[2] < w * 4.0
                    && q[3] < h * 4.0
                {
                    boxes.push(json!([q[0], q[1], q[2], q[3]]));
                }
            }
        }
        let point = p
            .get("cur")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<f64>>())
            .and_then(|cur| to_screen(&cur))
            .filter(|s| s[0] >= -20.0 && s[1] >= -20.0 && s[0] <= w + 20.0 && s[1] <= h + 20.0)
            .map(|s| json!([s[0], s[1]]))
            .unwrap_or(Value::Null);
        let cmd = jv::str(p.get("cmd")).unwrap_or("").to_string();
        let label = if cmd.is_empty() { name.clone() } else { format!("{name} \u{2014} {cmd}") };
        here_rows.push(json!({
            "c": c,
            "name": name,
            "colour": person_colour(Some(&json!(c))),
            "point": point,
            "boxes": boxes,
            "cmd": cmd,
            "label": label,
        }));
    }
    json!({ "here": here_rows, "away": away })
}

/// `others()` of `live-presence.js`: the other people whose presence the overlay draws — read and checked, with their
/// view body (`vw`) when valid. This window and the peers gone/removed/left are left out, and a presence that does not
/// read is not drawn.
pub fn presence_others(me: Option<f64>, presence: &[(f64, Value)], peers: &[(f64, Value)]) -> Vec<(f64, Value)> {
    let gone = |p: &Value| p.is_null() || matches!(jv::str(p.get("state")), Some("gone" | "removed" | "left"));
    let mut out: Vec<(f64, Value)> = Vec::new();
    for (c, raw) in presence {
        if me == Some(*c) {
            continue;
        }
        if let Some(peer) = peers.iter().find(|(x, _)| x == c).map(|(_, p)| p)
            && gone(peer)
        {
            continue;
        }
        if let Some(mut p) = read_presence(Some(raw))
            && let Some(o) = p.as_object_mut()
        {
            let vw = crate::live_follow::view_body(raw.get("vw")).unwrap_or(Value::Null);
            o.insert("vw".into(), vw);
            out.push((*c, p));
        }
    }
    out
}

fn v3(v: Option<&Value>) -> Option<Vec<f64>> {
    let a: Vec<f64> = v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    (a.len() == 3).then_some(a)
}

/// The overlay's frame-to-frame state (`shown`/`camShown` in `live-presence.js`): each person's eased pointer and eased
/// 3D camera eye/target. `frame` advances it by `dt` ms toward `others()`'s newest values (tau 70) and reports what to
/// draw per person in `others`'s order: the eased pointer (`point`, null when they have none) and the eased camera
/// (`cam` = `{ e, t }` when this window's view is 3D and theirs is too, else null); people not in `others` are dropped.
#[derive(Clone, Debug, Default)]
pub struct OverlayState {
    pub shown: Vec<(f64, Vec<f64>)>,
    pub cams: Vec<(f64, Value)>,
}

impl OverlayState {
    pub fn frame(&mut self, others: &[(f64, Value)], own_3d: bool, dt: f64) -> Vec<(f64, Value)> {
        let tau = 70.0;
        let mut out: Vec<(f64, Value)> = Vec::new();
        for (c, p) in others {
            // their pointer, eased toward the newest point
            let target: Option<Vec<f64>> = p
                .get("cur")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<f64>>())
                .filter(|v| v.len() == 2 || v.len() == 3);
            let prev = self.shown.iter().find(|(x, _)| x == c).map(|(_, v)| v.clone());
            let point = match ease(prev.as_deref(), target.as_deref(), dt, tau) {
                Some(v) => {
                    if let Some(i) = self.shown.iter().position(|(x, _)| x == c) {
                        self.shown[i].1 = v.clone();
                    } else {
                        self.shown.push((*c, v.clone()));
                    }
                    json!(v)
                }
                None => {
                    self.shown.retain(|(x, _)| x != c);
                    Value::Null
                }
            };
            // their camera, when both views are 3D
            let vw = p.get("vw").cloned().unwrap_or(Value::Null);
            let cam = if own_3d && jv::str(vw.get("k")) == Some("3d") {
                let prev_cam = self.cams.iter().find(|(x, _)| x == c).map(|(_, v)| v.clone());
                let pe = prev_cam.as_ref().and_then(|v| v.get("e")).and_then(|v| v3(Some(v)));
                let pt = prev_cam.as_ref().and_then(|v| v.get("t")).and_then(|v| v3(Some(v)));
                match (ease(pe.as_deref(), v3(vw.get("e")).as_deref(), dt, tau), ease(pt.as_deref(), v3(vw.get("t")).as_deref(), dt, tau)) {
                    (Some(e), Some(t)) => {
                        let v = json!({ "e": e, "t": t });
                        if let Some(i) = self.cams.iter().position(|(x, _)| x == c) {
                            self.cams[i].1 = v.clone();
                        } else {
                            self.cams.push((*c, v.clone()));
                        }
                        v
                    }
                    _ => {
                        self.cams.retain(|(x, _)| x != c);
                        Value::Null
                    }
                }
            } else {
                self.cams.retain(|(x, _)| x != c);
                Value::Null
            };
            out.push((*c, json!({ "c": c, "point": point, "cam": cam })));
        }
        // forget the people who are no longer in the list
        self.shown.retain(|(c, _)| others.iter().any(|(x, _)| x == c));
        self.cams.retain(|(c, _)| others.iter().any(|(x, _)| x == c));
        out
    }
}

/// One row's second line (`row()` in `live-follow.js`): what the person is running, the space they are on (cleaned to
/// 40 chars; the caller's `spaceName` is the UI's) and the edits this window saw — "Edited …", "Edits: n", or "No edits
/// yet" — in the language now. `row` is one [`person_rows`] entry.
pub fn person_bits(row: &Value) -> Vec<String> {
    use crate::i18n::{F, t, tf};
    let mut bits: Vec<String> = Vec::new();
    let cmd = jv::str(row.get("cmd")).unwrap_or("");
    if !cmd.is_empty() {
        bits.push(tf("live.class.running", &[("cmd", F::S(cmd.to_string()))]));
    }
    let sp = jv::str(row.get("sp")).unwrap_or("");
    if !sp.is_empty() {
        let where_ = clean_name(Some(&Value::String(sp.to_string())), 40);
        if !where_.is_empty() {
            bits.push(tf("live.class.on", &[("where", F::S(where_))]));
        }
    }
    let n = jv::num(row.get("edits")).unwrap_or(0.0);
    if n > 0.0 {
        if let Some(ago) = row.get("ago")
            && let Some(key) = jv::str(ago.get("key"))
        {
            let an = jv::num(ago.get("n")).unwrap_or(0.0);
            bits.push(tf(key, &[("n", F::N(an))]));
        }
        bits.push(tf("live.class.edits", &[("n", F::N(n))]));
    } else {
        bits.push(t("live.class.no_edits"));
    }
    bits
}

/// `bits.join(' · ')`: the people list row's second line.
pub fn person_line(row: &Value) -> String {
    person_bits(row).join(" · ")
}

/// The people list's first line (`row()` in `live-follow.js`): "You" for this window, else the cleaned name or
/// "someone", with " · host" after a host's name. `row` is one [`person_rows`] entry; `me` is whether it is this
/// window's row.
pub fn person_who(row: &Value, me: bool) -> String {
    use crate::i18n::t;
    let name = jv::str(row.get("name")).unwrap_or("");
    let mut who = if me {
        t("live.class.you")
    } else if name.is_empty() {
        t("live.someone")
    } else {
        name.to_string()
    };
    if row.get("host").is_some_and(|h| jv::truthy(Some(h))) {
        who.push_str(" \u{00b7} ");
        who.push_str(&t("live.class.host"));
    }
    who
}

/// The row's follow button: "Stop following" while following them, else "Follow".
pub fn person_follow_label(following: bool) -> String {
    crate::i18n::t(if following { "live.class.stop" } else { "live.class.follow" })
}

/// `drawPresence`'s pointer arrow at `at` (screen px): the four corners of its polygon, relative offsets (0,0), (3,14),
/// (6.5,9) and (12,9).
pub fn presence_arrow(at: [f64; 2]) -> [[f64; 2]; 4] {
    [[at[0], at[1]], [at[0] + 3.0, at[1] + 14.0], [at[0] + 6.5, at[1] + 9.0], [at[0] + 12.0, at[1] + 9.0]]
}

/// `label(x, y, text, …)` of `live-presence.js`: the clamped top-left of the label's box (the box is 17 px tall and
/// `text_w + 8` wide; the text sits at (x + 4, y)), keeping the whole label `w` × `h` in view. `text_w` is the
/// measured width of the text.
pub fn label_place(x: f64, y: f64, text_w: f64, w: f64, h: f64) -> [f64; 2] {
    let tw = text_w + 8.0;
    [x.max(2.0).min(w - tw - 2.0), y.max(15.0).min(h - 4.0)]
}

/// `camera(m, name, …)`'s name position in `live-presence.js`: the name goes on the side away from where the lens
/// points — left of the glyph (`x - name_w - 22`) when the camera looks right (`dir[0] > 0.3`), else right of it
/// (`x + 14`), at `y - 8`. `dir` is the camera's direction (None for none); `name_w` is the measured width of the name.
pub fn camera_label_x(x: f64, dir: Option<[f64; 2]>, name_w: f64) -> f64 {
    if dir.is_some_and(|d| d[0] > 0.3) { x - name_w - 22.0 } else { x + 14.0 }
}

/// `camera()`'s glyph (`live-presence.js`): the box (-9,-6)–(4,6) and the lens (4,-2)–(12,-6)–(12,6)–(4,2), rotated by
/// the mark's direction around `at` (no direction: upright), and the lens line from (12,0) to (line,0) when the
/// direction is known and `line` is longer than 13. None without a valid `at`. The name is placed with
/// [`camera_label_x`] and `label_place`.
pub fn camera_glyph(m: &Value) -> Option<Value> {
    let at = m.get("at").and_then(Value::as_array)?;
    let at = [jv::num(at.first())?, jv::num(at.get(1))?];
    let dir = m.get("dir").and_then(Value::as_array).and_then(|d| Some([jv::num(d.first())?, jv::num(d.get(1))?]));
    let (c, s) = dir
        .map(|d| {
            let a = d[1].atan2(d[0]);
            (a.cos(), a.sin())
        })
        .unwrap_or((1.0, 0.0));
    let rot = |px: f64, py: f64| [at[0] + px * c - py * s, at[1] + px * s + py * c];
    let body = [rot(-9.0, -6.0), rot(4.0, -6.0), rot(4.0, 6.0), rot(-9.0, 6.0)];
    let lens = [rot(4.0, -2.0), rot(12.0, -6.0), rot(12.0, 6.0), rot(4.0, 2.0)];
    let line = jv::num(m.get("line")).filter(|l| *l > 13.0).filter(|_| dir.is_some()).map(|l| [rot(12.0, 0.0), rot(l, 0.0)]);
    Some(json!({ "body": body, "lens": lens, "line": line }))
}

/// `drawPresence`'s camera marks (`live-presence.js`): for each other person (their colour and
/// `{ name, colour, presence }`) the mark [`camera_mark`] makes of their view body on `here` with this window's view
/// `own` (a 3D view; the same camera as ours is skipped), as `{ c, name, colour, at, dir, line }` for
/// `presenceoverlay::draw_cameras`. People with no camera mark on this space are left out.
pub fn camera_marks(
    others: &[(f64, Value)],
    here: &str,
    to_screen: &mut dyn FnMut(&[f64]) -> Option<[f64; 2]>,
    w: f64,
    h: f64,
    own: Option<&Value>,
) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for (c, p) in others {
        let pres = p.get("presence").unwrap_or(&Value::Null);
        let Some(m) = camera_mark(Some(pres), here, to_screen, w, h, own) else { continue };
        let mut row = serde_json::Map::new();
        row.insert("c".into(), json!(c));
        row.insert("name".into(), p.get("name").cloned().unwrap_or(json!("")));
        row.insert("colour".into(), p.get("colour").cloned().unwrap_or(Value::Null));
        for k in ["at", "dir", "line"] {
            if let Some(v) = m.get(k) {
                row.insert(k.into(), v.clone());
            }
        }
        out.push(Value::Object(row));
    }
    out
}
