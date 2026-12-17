//! `live-presence.js` (the pure parts) — people's colours, names, presence bodies, selection boxes, point boxes and the
//! eased pointer. The page's DOM/canvas wiring is the UI's.

use serde_json::{Map, Value, json};

use crate::js::round;

pub const PEOPLE: [&str; 8] = ["#c8102e", "#1f6fd1", "#d9640a", "#b5179e", "#9a7b00", "#1d8a4b", "#6a3fd6", "#008c9e"];
pub const NAME_MAX: usize = 24;
pub const SEL_MAX: usize = 16;
pub const CMD_MAX: usize = 32;
pub const SPACE_MAX: usize = 160;

pub fn person_colour(c: f64) -> String {
    let n = if c.is_finite() { c.trunc() } else { 0.0 };
    let n = if n == 0.0 { 1.0 } else { n };
    let i = (((n - 1.0) % 8.0) + 8.0) % 8.0;
    PEOPLE.get(i as usize).copied().unwrap_or(PEOPLE[0]).to_string()
}

fn control(c: char) -> bool {
    let u = c as u32;
    u <= 0x1f || u == 0x7f || u == 0x2028 || u == 0x2029 || (0x202a..=0x202e).contains(&u) || (0x2066..=0x2069).contains(&u)
}

/// A name, a space key or a command from someone else: one line, no direction overrides, at most `max` characters.
pub fn clean_name(s: &str, max: usize) -> String {
    let replaced: String = s.chars().map(|c| if control(c) { ' ' } else { c }).collect();
    let mut out = String::new();
    let mut sp = false;
    for c in replaced.chars() {
        if c.is_whitespace() {
            if !sp {
                out.push(' ');
            }
            sp = true;
        } else {
            out.push(c);
            sp = false;
        }
    }
    let t = out.trim();
    if t.encode_utf16().count() > max && max > 0 { format!("{}…", crate::js::slice16(t, max - 1)) } else { t.to_string() }
}

fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn point(v: Option<&Value>) -> Value {
    let Some(a) = v.and_then(Value::as_array) else { return Value::Null };
    if !(a.len() == 2 || a.len() == 3) || !a.iter().all(|x| fin(Some(x)).is_some()) {
        return Value::Null;
    }
    Value::Array(a.iter().map(|x| json!(round(x.as_f64().unwrap_or(0.0) * 1000.0) / 1000.0)).collect())
}

fn box_of(v: &Value) -> Option<Vec<f64>> {
    let a = v.as_array()?;
    if !(a.len() == 4 || a.len() == 6) || !a.iter().all(|x| fin(Some(x)).is_some()) {
        return None;
    }
    Some(a.iter().map(|x| round(x.as_f64().unwrap_or(0.0) * 1000.0) / 1000.0).collect())
}

/// Boxes past `max`: the first max - 1 as they are, the rest as one box round them all (same dimension only).
pub fn cap_boxes(list: Option<&Value>, max: usize) -> Vec<Value> {
    let mut ok: Vec<Vec<f64>> = list.and_then(Value::as_array).map(|a| a.iter().filter_map(box_of).collect()).unwrap_or_default();
    if ok.len() <= max {
        return ok.into_iter().map(|b| Value::Array(b.into_iter().map(|x| json!(x)).collect())).collect();
    }
    let keep: Vec<Vec<f64>> = ok.drain(..max.saturating_sub(1)).collect();
    let rest = ok;
    let u_len = rest.first().map(Vec::len).unwrap_or(0);
    let mut u = rest.first().cloned().unwrap_or_default();
    let n = u_len / 2;
    for b in rest {
        if b.len() != u_len {
            continue;
        }
        for i in 0..n {
            if b[i] < u[i] {
                u[i] = b[i];
            }
            if b[i + n] > u[i + n] {
                u[i + n] = b[i + n];
            }
        }
    }
    let mut out: Vec<Value> = keep.into_iter().map(|b| Value::Array(b.into_iter().map(|x| json!(x)).collect())).collect();
    out.push(Value::Array(u.into_iter().map(|x| json!(x)).collect()));
    out
}

/// What this window sends: `{ sp, cur, sel, cmd }`, every field checked and rounded.
pub fn presence_body(p: &Value) -> Value {
    let sp = p.get("sp").and_then(Value::as_str).unwrap_or("");
    let sel = p.get("sel").and_then(Value::as_array).map(|a| {
        let v = Value::Array(a.clone());
        cap_boxes(Some(&v), SEL_MAX)
    });
    let sel = sel.filter(|s| !s.is_empty()).map(Value::Array).unwrap_or(Value::Null);
    let cmd = p.get("cmd").and_then(Value::as_str).unwrap_or("");
    json!({
        "sp": clean_name(sp, SPACE_MAX),
        "cur": point(p.get("cur")),
        "sel": sel,
        "cmd": clean_name(cmd, CMD_MAX),
    })
}

/// Someone else's presence as it arrived (any shape) → `{ sp, cur, sel, cmd }`.
pub fn read_presence(p: &Value) -> Value {
    let Some(o) = p.as_object() else { return Value::Null };
    let sel: Vec<Value> = o
        .get("sel")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(SEL_MAX).filter_map(box_of).map(|b| Value::Array(b.into_iter().map(|x| json!(x)).collect())).collect())
        .unwrap_or_default();
    json!({
        "sp": o.get("sp").and_then(Value::as_str).map(|s| clean_name(s, SPACE_MAX)).unwrap_or_default(),
        "cur": point(o.get("cur")),
        "sel": sel,
        "cmd": o.get("cmd").and_then(Value::as_str).map(|s| clean_name(s, CMD_MAX)).unwrap_or_default(),
    })
}

fn walk_points(v: &Value, dims: usize, depth: i32, lo: &mut [f64], hi: &mut [f64], n: &mut usize) {
    if *n > 5000 || depth < 0 {
        return;
    }
    if let Some(a) = v.as_array() {
        let fits = (a.len() == dims || (dims == 2 && a.len() == 3)) && a.iter().all(|x| fin(Some(x)).is_some());
        if fits {
            for i in 0..dims.min(a.len()) {
                let x = a[i].as_f64().unwrap_or(0.0);
                if x < lo[i] {
                    lo[i] = x;
                }
                if x > hi[i] {
                    hi[i] = x;
                }
            }
            *n += 1;
            return;
        }
        for x in a {
            walk_points(x, dims, depth - 1, lo, hi, n);
        }
        return;
    }
    if let Some(o) = v.as_object() {
        let has = fin(o.get("x")).is_some() && fin(o.get("y")).is_some() && (dims == 2 || fin(o.get("z")).is_some());
        if has {
            let p = [fin(o.get("x")).unwrap_or(0.0), fin(o.get("y")).unwrap_or(0.0), fin(o.get("z")).unwrap_or(0.0)];
            for i in 0..dims {
                if p[i] < lo[i] {
                    lo[i] = p[i];
                }
                if p[i] > hi[i] {
                    hi[i] = p[i];
                }
            }
            *n += 1;
            return;
        }
        for x in o.values() {
            walk_points(x, dims, depth - 1, lo, hi, n);
        }
    }
}

/// The box round every point inside a model object (dims = 2 or 3, depth 4), or null.
pub fn points_box(obj: &Value, dims: usize, depth: i32) -> Value {
    let mut lo = vec![f64::INFINITY; dims];
    let mut hi = vec![f64::NEG_INFINITY; dims];
    let mut n = 0usize;
    walk_points(obj, dims, depth, &mut lo, &mut hi, &mut n);
    if n == 0 {
        return Value::Null;
    }
    let mut out: Vec<Value> = lo.into_iter().map(|x| json!(x)).collect();
    out.extend(hi.into_iter().map(|x| json!(x)));
    Value::Array(out)
}

/// A model box on screen: the rectangle round its projected corners `[x, y, w, h]`, or null.
pub fn box_rect(b: &[f64], to_screen: &dyn Fn(&[f64]) -> Option<[f64; 2]>) -> Option<[f64; 4]> {
    let n = b.len() / 2;
    let mut corners: Vec<Vec<f64>> = Vec::new();
    if n == 2 {
        if b.len() < 4 {
            return None;
        }
        corners = vec![vec![b[0], b[1]], vec![b[2], b[1]], vec![b[0], b[3]], vec![b[2], b[3]]];
    } else if n == 3 && b.len() >= 6 {
        for i in 0..8 {
            corners.push(vec![
                if i & 1 != 0 { b[3] } else { b[0] },
                if i & 2 != 0 { b[4] } else { b[1] },
                if i & 4 != 0 { b[5] } else { b[2] },
            ]);
        }
    }
    let (mut x0, mut y0, mut x1, mut y1, mut any) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, false);
    for c in corners {
        if let Some(s) = to_screen(&c).filter(|s| s[0].is_finite() && s[1].is_finite()) {
            any = true;
            x0 = x0.min(s[0]);
            y0 = y0.min(s[1]);
            x1 = x1.max(s[0]);
            y1 = y1.max(s[1]);
        }
    }
    any.then_some([x0, y0, x1 - x0, y1 - y0])
}

/// Ease a shown point toward the newest one: about 63 % of the way every `tau` ms; a jump of a new space snaps.
pub fn ease(shown: Option<&[f64]>, target: Option<&[f64]>, dt: f64, tau: f64) -> Option<Vec<f64>> {
    let t = target?;
    let Some(s) = shown.filter(|s| s.len() == t.len()) else { return Some(t.to_vec()) };
    let k = 1.0 - (-(dt.max(0.0)) / tau).exp();
    Some(s.iter().zip(t).map(|(v, x)| v + (x - v) * k).collect())
}

/// Presence fields kept in a map (helper for callers building the JSON).
pub fn presence_fields(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// `live-presence.js` camera markers (MW.210): their `vw` is where they look from and at.
pub const CAMERAS_KEY: &str = "cc-live-cameras";
pub const CAM_LINE: f64 = 34.0;
pub const CAM_HIT: f64 = 26.0;
pub const CAM_SAME: f64 = 0.05;

/// The "Show cameras" switch: on unless the stored value is "0".
pub fn cameras_on(stored: Option<&str>) -> bool {
    stored != Some("0")
}

/// Where someone's camera shows in this window: `{ at, dir, line }` or null (not a 3D view, another space, behind this
/// camera, off the view, or so close to our own eye that it would sit in our face).
pub fn camera_mark(p: &Value, here: &str, to_screen: &dyn Fn(&[f64]) -> Option<[f64; 2]>, w: f64, h: f64, own: Option<&Value>) -> Value {
    let Some(v) = p.get("vw") else { return Value::Null };
    if v.get("k").and_then(Value::as_str) != Some("3d") || p.get("sp").and_then(Value::as_str) != Some(here) {
        return Value::Null;
    }
    let arr3 = |v: &Value, k: &str| -> Option<[f64; 3]> {
        let a = v.get(k)?.as_array()?;
        (a.len() == 3)
            .then(|| [a[0].as_f64().unwrap_or(f64::NAN), a[1].as_f64().unwrap_or(f64::NAN), a[2].as_f64().unwrap_or(f64::NAN)])
            .filter(|x| x.iter().all(|n| n.is_finite()))
    };
    let Some(e) = arr3(v, "e") else { return Value::Null };
    let Some(t) = arr3(v, "t") else { return Value::Null };
    if let Some(own) = own.filter(|o| o.get("k").and_then(Value::as_str) == Some("3d"))
        && let (Some(oe), Some(ot)) = (arr3(own, "e"), arr3(own, "t"))
    {
        let d = ((oe[0] - ot[0]).powi(2) + (oe[1] - ot[1]).powi(2) + (oe[2] - ot[2]).powi(2)).sqrt();
        let near = ((e[0] - oe[0]).powi(2) + (e[1] - oe[1]).powi(2) + (e[2] - oe[2]).powi(2)).sqrt();
        if near <= d * CAM_SAME {
            return Value::Null;
        }
    }
    let Some(at) = to_screen(&e) else { return Value::Null };
    if !(at[0].is_finite() && at[1].is_finite()) || at[0] < 0.0 || at[1] < 0.0 || at[0] > w || at[1] > h {
        return Value::Null;
    }
    for k in [1.0, 0.5, 0.25, 0.1, 0.02] {
        let q = [e[0] + (t[0] - e[0]) * k, e[1] + (t[1] - e[1]) * k, e[2] + (t[2] - e[2]) * k];
        let Some(q) = to_screen(&q).filter(|q| q[0].is_finite() && q[1].is_finite()) else { continue };
        let (dx, dy) = (q[0] - at[0], q[1] - at[1]);
        let n = (dx * dx + dy * dy).sqrt();
        if n < 2.0 {
            break;
        }
        return json!({"at": at, "dir": [dx / n, dy / n], "line": if k == 1.0 { CAM_LINE.min(n) } else { CAM_LINE }});
    }
    json!({"at": at, "dir": Value::Null, "line": 0.0})
}

/// `threeView`'s matrix multiply: three.js column-major 4×4 by a column vector.
pub fn mat4_mul(m: &[f64; 16], v: [f64; 4]) -> [f64; 4] {
    let mut out = [0.0; 4];
    for (r, slot) in out.iter_mut().enumerate() {
        let mut n = 0.0;
        for (c, x) in v.iter().enumerate() {
            n += m[4 * c + r] * x;
        }
        *slot = n;
    }
    out
}

/// A Three.js camera's `toScreen`: world → camera (`world_inverse`) → clip (`projection`) → CSS px. None behind the
/// camera or outside its depth range.
pub fn three_to_screen(world_inverse: &[f64; 16], projection: &[f64; 16], p: [f64; 3], scale: f64, w: f64, h: f64) -> Option<[f64; 2]> {
    let v = mat4_mul(world_inverse, [p[0] * scale, p[1] * scale, p[2] * scale, 1.0]);
    let q = mat4_mul(projection, v);
    if q[3] <= 1e-9 {
        return None;
    }
    let z = q[2] / q[3];
    if !(-1.0..=1.0).contains(&z) {
        return None;
    }
    Some([(q[0] / q[3] + 1.0) / 2.0 * w, (1.0 - q[1] / q[3]) / 2.0 * h])
}

/// A Three.js camera's `toModel`: the pointer's ray meets `hit(x, y, w, h)` (optional), else the plane through `target`
/// facing the camera.
pub fn three_to_model(
    proj_inverse: &[f64; 16],
    world: &[f64; 16],
    target: [f64; 3],
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale: f64,
    hit: Option<&dyn Fn(f64, f64, f64, f64) -> Option<[f64; 3]>>,
) -> Option<[f64; 3]> {
    if let Some(hb) = hit
        && let Some(p) = hb(x, y, w, h)
    {
        return Some(p);
    }
    let nx = (x / w) * 2.0 - 1.0;
    let ny = 1.0 - (y / h) * 2.0;
    let at = |z: f64| -> [f64; 3] {
        let v = mat4_mul(proj_inverse, [nx, ny, z, 1.0]);
        let e = mat4_mul(world, [v[0] / v[3], v[1] / v[3], v[2] / v[3], 1.0]);
        [e[0], e[1], e[2]]
    };
    let a = at(-1.0);
    let b = at(1.0);
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let f = [-world[8], -world[9], -world[10]];
    let den = f[0] * d[0] + f[1] * d[1] + f[2] * d[2];
    if den.abs() < 1e-12 {
        return None;
    }
    let k = (f[0] * (target[0] - a[0]) + f[1] * (target[1] - a[1]) + f[2] * (target[2] - a[2])) / den;
    if !k.is_finite() {
        return None;
    }
    Some([(a[0] + d[0] * k) / scale, (a[1] + d[1] * k) / scale, (a[2] + d[2] * k) / scale])
}

/// `setCameras(on, storage)`: the value to keep under `CAMERAS_KEY` (`None` clears it; `"0"` turns the switch off).
pub fn cameras_setting(on: bool) -> Option<&'static str> {
    if on { None } else { Some("0") }
}

/// `row()`'s data for the people list: one row per `people_order` person with the cleaned name, colour, me/host flags,
/// presence command/space, edit count and the "edited …" key of the last edit.
pub fn person_rows(
    peers: &[(f64, Value)],
    me: Option<(f64, &str, &str)>,
    presence: &[(f64, Value)],
    edits: &[(f64, Value)],
    now: f64,
) -> Vec<Value> {
    let q_of = |c: f64| presence.iter().find(|(x, _)| *x == c).map(|(_, v)| v);
    let ed_of = |c: f64| edits.iter().find(|(x, _)| *x == c).map(|(_, v)| v);
    crate::live_follow::people_order(peers, me)
        .into_iter()
        .map(|(c, p)| {
            let q = q_of(c).cloned().unwrap_or(Value::Null);
            let cmd = q.get("cmd").and_then(Value::as_str).map(|s| clean_name(s, CMD_MAX)).unwrap_or_default();
            let sp = q.get("sp").and_then(Value::as_str).unwrap_or("").to_string();
            let ed = ed_of(c).cloned().unwrap_or(Value::Null);
            let n = ed.get("n").and_then(Value::as_f64).unwrap_or(0.0);
            let edits_n = if n > 0.0 { n } else { 0.0 };
            let ago = if edits_n > 0.0 {
                ed.get("at").and_then(Value::as_f64).map(|at| {
                    let (k, v) = crate::live_follow::ago_key(now - at);
                    json!({"key": k, "n": v})
                })
            } else {
                None
            };
            json!({
                "c": c,
                "name": p.get("name").and_then(Value::as_str).map(|s| clean_name(s, NAME_MAX)).unwrap_or_default(),
                "colour": person_colour(c),
                "me": me.is_some_and(|(mc, _, _)| mc == c),
                "host": p.get("role").and_then(Value::as_str) == Some("host"),
                "cmd": cmd,
                "sp": sp,
                "edits": edits_n,
                "ago": ago.unwrap_or(Value::Null),
            })
        })
        .collect()
}

/// `others()` + `frame()`'s data: for every other person, the here-space rows (name, colour, command, label, projected
/// selection boxes and pointer) and the away rows. This window, gone/removed/left peers and other spaces are handled
/// as live-presence.js does.
pub fn presence_overlay(
    me: Option<f64>,
    presence: &[(f64, Value)],
    peers: &[(f64, Value)],
    here: &str,
    to_screen: &dyn Fn(&[f64]) -> Option<[f64; 2]>,
    w: f64,
    h: f64,
) -> Value {
    let here = clean_name(here, SPACE_MAX);
    let peer_of = |c: f64| peers.iter().find(|(x, _)| *x == c).map(|(_, p)| p);
    let gone = |p: &Value| p.is_null() || matches!(p.get("state").and_then(Value::as_str), Some("gone" | "removed" | "left"));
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
        let p = read_presence(raw);
        if p.is_null() {
            continue;
        }
        let name = peer_of(*c).and_then(|p| p.get("name")).and_then(Value::as_str).map(|s| clean_name(s, NAME_MAX)).unwrap_or_default();
        let sp = p.get("sp").and_then(Value::as_str).unwrap_or("").to_string();
        if sp != here {
            away.push(json!({"c": c, "name": name, "sp": sp, "colour": person_colour(*c)}));
            continue;
        }
        let mut boxes: Vec<Value> = Vec::new();
        if let Some(a) = p.get("sel").and_then(Value::as_array) {
            for b in a {
                let nums: Vec<f64> = b.as_array().map(|x| x.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
                if let Some(q) = box_rect(&nums, to_screen).filter(|q| q[2] < w * 4.0 && q[3] < h * 4.0) {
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
        let cmd = p.get("cmd").and_then(Value::as_str).unwrap_or("").to_string();
        let label = if cmd.is_empty() { name.clone() } else { format!("{name} \u{2014} {cmd}") };
        here_rows.push(json!({
            "c": c,
            "name": name,
            "colour": person_colour(*c),
            "point": point,
            "boxes": boxes,
            "cmd": cmd,
            "label": label,
        }));
    }
    json!({"here": here_rows, "away": away})
}

/// `others()`: the checked presence of the other present people, with their checked view body (`vw`), this window and
/// gone/removed/left peers left out.
pub fn presence_others(me: Option<f64>, presence: &[(f64, Value)], peers: &[(f64, Value)]) -> Vec<(f64, Value)> {
    let gone = |p: &Value| p.is_null() || matches!(p.get("state").and_then(Value::as_str), Some("gone" | "removed" | "left"));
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
        let mut p = read_presence(raw);
        if p.is_null() {
            continue;
        }
        if let Some(o) = p.as_object_mut() {
            let vw = crate::live_follow::view_body(raw.get("vw").unwrap_or(&Value::Null));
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

/// The overlay's frame-to-frame state (`shown`/`camShown` in live-presence.js): eased pointers and 3D camera eyes/targets.
#[derive(Clone, Debug, Default)]
pub struct OverlayState {
    pub shown: Vec<(f64, Vec<f64>)>,
    pub cams: Vec<(f64, Value)>,
}

impl OverlayState {
    /// `frame(others, own3d, dt)`: advances by `dt` ms (tau 70) toward the newest pointer/camera and returns what to draw
    /// per person (`c`, `point`, `cam`); people no longer in `others` are forgotten.
    pub fn frame(&mut self, others: &[(f64, Value)], own_3d: bool, dt: f64) -> Vec<(f64, Value)> {
        let tau = 70.0;
        let mut out: Vec<(f64, Value)> = Vec::new();
        for (c, p) in others {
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
            let vw = p.get("vw").cloned().unwrap_or(Value::Null);
            let cam = if own_3d && vw.get("k").and_then(Value::as_str) == Some("3d") {
                let prev_cam = self.cams.iter().find(|(x, _)| x == c).map(|(_, v)| v.clone());
                let pe = prev_cam.as_ref().and_then(|v| v.get("e")).and_then(|v| v3(Some(v)));
                let pt = prev_cam.as_ref().and_then(|v| v.get("t")).and_then(|v| v3(Some(v)));
                match (ease(pe.as_deref(), v3(vw.get("e")).as_deref(), dt, tau), ease(pt.as_deref(), v3(vw.get("t")).as_deref(), dt, tau)) {
                    (Some(e), Some(t)) => {
                        let v = json!({"e": e, "t": t});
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
            out.push((*c, json!({"c": c, "point": point, "cam": cam})));
        }
        self.shown.retain(|(c, _)| others.iter().any(|(x, _)| x == c));
        self.cams.retain(|(c, _)| others.iter().any(|(x, _)| x == c));
        out
    }
}

/// `row()`'s second line: Running {cmd}, On {space} (space cleaned to 40 chars), the ago key, Edits: n / No edits yet.
pub fn person_bits(row: &Value) -> Vec<String> {
    use crate::i18n::{Fill, t};
    let mut bits: Vec<String> = Vec::new();
    let cmd = row.get("cmd").and_then(Value::as_str).unwrap_or("");
    if !cmd.is_empty() {
        bits.push(t("live.class.running", &[("cmd", Fill::S(cmd.to_string()))]));
    }
    let sp = row.get("sp").and_then(Value::as_str).unwrap_or("");
    if !sp.is_empty() {
        let where_ = clean_name(sp, 40);
        if !where_.is_empty() {
            bits.push(t("live.class.on", &[("where", Fill::S(where_))]));
        }
    }
    let n = row.get("edits").and_then(Value::as_f64).unwrap_or(0.0);
    if n > 0.0 {
        if let Some(ago) = row.get("ago")
            && let Some(key) = ago.get("key").and_then(Value::as_str)
        {
            let an = ago.get("n").and_then(Value::as_f64).unwrap_or(0.0);
            bits.push(t(key, &[("n", Fill::N(an))]));
        }
        bits.push(t("live.class.edits", &[("n", Fill::N(n))]));
    } else {
        bits.push(t("live.class.no_edits", &[]));
    }
    bits
}

/// `bits.join(' · ')`: the people list row's second line.
pub fn person_line(row: &Value) -> String {
    person_bits(row).join(" · ")
}

/// `live-presence.js`'s arrow polygon at the cursor.
pub fn presence_arrow(at: [f64; 2]) -> [[f64; 2]; 4] {
    [[at[0], at[1]], [at[0] + 3.0, at[1] + 14.0], [at[0] + 6.5, at[1] + 9.0], [at[0] + 12.0, at[1] + 9.0]]
}

/// The clamped top-left of a 17-px-tall, `text_w + 8` wide label box, keeping it in the view.
pub fn label_place(x: f64, y: f64, text_w: f64, w: f64, h: f64) -> [f64; 2] {
    let tw = text_w + 8.0;
    [x.max(2.0).min(w - tw - 2.0), y.max(15.0).min(h - 4.0)]
}

/// The camera-name x: left of the glyph when the camera looks right, else right of it.
pub fn camera_label_x(x: f64, dir: Option<[f64; 2]>, name_w: f64) -> f64 {
    if dir.is_some_and(|d| d[0] > 0.3) { x - name_w - 22.0 } else { x + 14.0 }
}

/// The people-list row's first line: You / cleaned name / someone, with " · host" for the host.
pub fn person_who(row: &Value, me: bool) -> String {
    let name = row.get("name").and_then(Value::as_str).unwrap_or("");
    let mut who = if me {
        crate::i18n::t("live.class.you", &[])
    } else if name.is_empty() {
        crate::i18n::t("live.someone", &[])
    } else {
        name.to_string()
    };
    if row.get("host").is_some_and(|h| crate::js::truthy(Some(h))) {
        who.push_str(" \u{00b7} ");
        who.push_str(&crate::i18n::t("live.class.host", &[]));
    }
    who
}

/// The row's follow button: "Stop following" while following, else "Follow".
pub fn person_follow_label(following: bool) -> String {
    crate::i18n::t(if following { "live.class.stop" } else { "live.class.follow" }, &[])
}

/// `camera(m, …)`'s glyph: box (-9,-6)–(4,6), lens (4,-2)–(12,-6)–(12,6)–(4,2), and a line (12,0)–(line,0) when the
/// direction is known and the line is longer than 13, all rotated by the direction around `at`.
pub fn camera_glyph(m: &Value) -> Option<Value> {
    let at = m.get("at").and_then(Value::as_array)?;
    let at = [at.first()?.as_f64()?, at.get(1)?.as_f64()?];
    let dir = m.get("dir").and_then(Value::as_array).and_then(|d| Some([d.first()?.as_f64()?, d.get(1)?.as_f64()?]));
    let (c, s) = dir
        .map(|d| {
            let a = d[1].atan2(d[0]);
            (a.cos(), a.sin())
        })
        .unwrap_or((1.0, 0.0));
    let rot = |px: f64, py: f64| [at[0] + px * c - py * s, at[1] + px * s + py * c];
    let body = [rot(-9.0, -6.0), rot(4.0, -6.0), rot(4.0, 6.0), rot(-9.0, 6.0)];
    let lens = [rot(4.0, -2.0), rot(12.0, -6.0), rot(12.0, 6.0), rot(4.0, 2.0)];
    let line = m
        .get("line")
        .and_then(Value::as_f64)
        .filter(|l| *l > 13.0)
        .filter(|_| dir.is_some())
        .map(|l| [rot(12.0, 0.0), rot(l, 0.0)]);
    Some(json!({ "body": body, "lens": lens, "line": line }))
}

/// `cameraMarks(others, …)`: for each other person, their camera glyph on this space at this window's 3D view
/// (`camera_mark`; same camera, wrong space or behind the camera gives no mark).
pub fn camera_marks(
    others: &[(f64, Value)],
    here: &str,
    to_screen: &dyn Fn(&[f64]) -> Option<[f64; 2]>,
    w: f64,
    h: f64,
    own: Option<&Value>,
) -> Vec<Value> {
    let mut out = Vec::new();
    for (c, p) in others {
        let pres = p.get("presence").unwrap_or(&Value::Null);
        let m = camera_mark(pres, here, to_screen, w, h, own);
        if m.is_null() {
            continue;
        }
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
