//! constructability.js (0.8 round 2, EG.43): the things an experienced detailer catches, as shared Problems — bolt
//! wrench access (the socket's cylinder runs into another part), bolts so close their sockets touch, fillet weld sizes
//! outside AISC 360-16 J2.2b/Table J2.4, all-round fillet welds the torch cannot reach, and hollow sections that hold
//! water or cannot be galvanised. The per-connection cache of the reference is a performance aid only: the same rules
//! are evaluated directly here.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::collapsible_if,
    clippy::cast_possible_truncation
)]

use crate::build::Built;
use crate::clash::{Solid, depth_in, solids};
use crate::geom::{V3, add, cross, dot, len, sub};
use crate::js::{hypot, hypot3, max, min, num_to_string, round};
use serde_json::{Value, json};
use std::f64::consts::PI;

/// The default options (`CONS_DEFAULTS`).
pub fn cons_defaults() -> Value {
    json!({
        "socketLength": 60, "socketWall": 4, "nutRatio": 0.8, "headRatio": 0.65, "cornersRatio": 1.96, "torchRadius": 10, "torchReach": 30,
        "rules": ["access", "bolts", "weld", "weldaccess", "water"]
    })
}
struct Opt {
    socket_length: f64,
    socket_wall: f64,
    nut_ratio: f64,
    head_ratio: f64,
    corners_ratio: f64,
    torch_radius: f64,
    torch_reach: f64,
    rules: Vec<String>,
}
impl Opt {
    fn new(opts: Option<&Value>) -> Self {
        let d = cons_defaults();
        let g = |k: &str| {
            opts.and_then(|o| o.get(k)).and_then(Value::as_f64).unwrap_or_else(|| d.get(k).and_then(Value::as_f64).unwrap_or(0.0))
        };
        let rules: Vec<String> = opts
            .and_then(|o| o.get("rules"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(ToString::to_string).collect())
            .unwrap_or_else(|| ["access", "bolts", "weld", "weldaccess", "water"].iter().map(|s| s.to_string()).collect());
        Opt {
            socket_length: g("socketLength"),
            socket_wall: g("socketWall"),
            nut_ratio: g("nutRatio"),
            head_ratio: g("headRatio"),
            corners_ratio: g("cornersRatio"),
            torch_radius: g("torchRadius"),
            torch_reach: g("torchReach"),
            rules,
        }
    }
    fn on(&self, r: &str) -> bool {
        self.rules.iter().any(|x| x == r)
    }
}
fn unit(a: V3) -> V3 {
    let n = hypot3(a[0], a[1], a[2]);
    let n = if n == 0.0 { 1.0 } else { n };
    [a[0] / n, a[1] / n, a[2] / n]
}
fn perp(a: V3) -> [V3; 2] {
    let h = if a[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = unit(cross(a, h));
    [u, cross(a, u)]
}
fn in_box(s: &Solid, p: V3, m: f64) -> bool {
    let c = s.bx.c;
    let ax = s.bx.ax;
    let h = s.bx.h;
    let (x, y, z) = (p[0] - c[0], p[1] - c[1], p[2] - c[2]);
    for i in 0..3 {
        let a = ax[i];
        if (x * a[0] + y * a[1] + z * a[2]).abs() > h[i] + m {
            return false;
        }
    }
    true
}
fn r1(v: f64) -> f64 {
    round(v * 10.0) / 10.0
}
/// A number as JSON (whole values written as integers, as JSON.stringify does).
fn jn(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 { json!(v as i64) } else { json!(v) }
}

/// `constructability(state, built, opts)` → the shared problems.
pub fn constructability(state: &crate::store::State, built: &Built, opts: Option<&Value>) -> Vec<Value> {
    let o = Opt::new(opts);
    let mut out: Vec<Value> = Vec::new();
    let source = json!({ "kind": "engine", "name": "detailcraft.constructability" });
    let s: Vec<Solid> = solids(state, built, None).into_iter().filter(|s| s.kind == "steel").collect();
    // the first solid of an id, as S.find gave it
    let by_part = |id: &str| s.iter().find(|q| q.id == id);
    let near = |p: V3| -> Vec<&Solid> { s.iter().filter(|q| in_box(q, p, 2.0)).collect() };
    let members = crate::state::members(state);
    let conns = crate::state::conns(state);
    let push = |out: &mut Vec<Value>, code: &str, severity: &str, vars: Value, about: Value, key: String| {
        out.push(json!({
            "id": format!("cons:{code}:{key}"), "code": format!("cons.{code}"), "severity": severity,
            "msg": { "key": format!("cons.prob.{code}"), "vars": vars }, "about": about, "source": source
        }));
    };

    if o.on("access") || o.on("bolts") {
        // group the BOLT results by connection, first-seen order
        let mut by_conn: Vec<(String, Vec<&crate::connections::Bolt>)> = Vec::new();
        for b in &built.bolts {
            if b.kind != "BOLT" {
                continue;
            }
            let Some(cid) = b.conn.as_ref() else { continue };
            if let Some(g) = by_conn.iter_mut().find(|(c, _)| c == cid) {
                g.1.push(b);
            } else {
                by_conn.push((cid.clone(), vec![b]));
            }
        }
        for (conn, list) in &by_conn {
            // hits: side|part → { n, free, side, part }
            let mut hits: Vec<(String, usize, f64, &str, &Solid)> = Vec::new();
            for b in list {
                let ax = unit(b.axis);
                let d = b.d;
                let corners = o.corners_ratio * d;
                let rs = corners / 2.0 + o.socket_wall;
                let nut_t = o.nut_ratio * d;
                let sides: [(&str, V3, V3); 2] = [
                    ("head", add(b.head, crate::geom::mul(ax, -2.0)), crate::geom::mul(ax, -1.0)),
                    ("nut", add(b.head, crate::geom::mul(ax, b.grip + nut_t + 2.0)), ax),
                ];
                if o.on("access") {
                    for (side, from, dir) in sides {
                        let [u, v] = perp(dir);
                        let mut first: Option<(&Solid, f64)> = None;
                        let mut pts: Vec<[f64; 2]> = vec![[0.0, 0.0]];
                        let step = max(2.5, rs / 8.0);
                        let mut gx = -rs;
                        while gx <= rs {
                            let mut gy = -rs;
                            while gy <= rs {
                                if (gx != 0.0 || gy != 0.0) && gx * gx + gy * gy <= rs * rs {
                                    pts.push([gx, gy]);
                                }
                                gy += step;
                            }
                            gx += step;
                        }
                        for k in 0..=4i64 {
                            if first.is_some() {
                                break;
                            }
                            let sdist = if k == 0 { 0.0 } else { o.socket_length * k as f64 / 4.0 };
                            let zero = [[0.0, 0.0]];
                            let iterate: &[[f64; 2]] = if k == 0 { &zero } else { &pts };
                            for [gx, gy] in iterate {
                                let p =
                                    add(add(from, crate::geom::mul(dir, sdist)), add(crate::geom::mul(u, *gx), crate::geom::mul(v, *gy)));
                                for q in near(p) {
                                    if !in_box(q, p, 2.0) {
                                        continue;
                                    }
                                    if depth_in(q, p) > 0.5 {
                                        first = Some((q, sdist));
                                        break;
                                    }
                                }
                                if first.is_some() {
                                    break;
                                }
                            }
                        }
                        if let Some((q, sdist)) = first {
                            let key = format!("{side}|{}", q.id);
                            if let Some((_, n, free, _, _)) = hits.iter_mut().find(|(k, _, _, _, _)| *k == key) {
                                *n += 1;
                                if sdist < *free {
                                    *free = sdist;
                                }
                            } else {
                                hits.push((key, 1, sdist, side, q));
                            }
                        }
                    }
                }
            }
            if o.on("access") {
                for (key, n, free, side, part) in &hits {
                    let _ = part;
                    let parts: Vec<&str> = key.splitn(2, '|').collect();
                    let pid = parts.get(1).copied().unwrap_or("");
                    let vars =
                        json!({ "conn": conn, "n": n, "side": side, "part": pid, "free": jn(r1(*free)), "need": jn(o.socket_length) });
                    push(&mut out, "access", "warning", vars, json!([{ "kind": "conn", "id": conn }]), format!("{conn}:{side}:{pid}"));
                }
            }
            if o.on("bolts") && list.len() > 1 {
                let mut worst: Option<(f64, f64, f64)> = None; // lat, need, d
                for i in 0..list.len() {
                    for j in i + 1..list.len() {
                        let a = list[i];
                        let c = list[j];
                        let av = unit(a.axis);
                        let cv = unit(c.axis);
                        if dot(av, cv).abs() < 0.999 {
                            continue;
                        }
                        let same_side = dot(av, cv) > 0.0;
                        let dv = sub(c.head, a.head);
                        let along = dot(dv, av);
                        let perp_v = sub(dv, crate::geom::mul(av, along));
                        let lat = hypot3(perp_v[0], perp_v[1], perp_v[2]);
                        let need = max(a.d, c.d) * o.corners_ratio / 2.0 + o.socket_wall + min(a.d, c.d) * o.corners_ratio / 2.0;
                        let head_h = o.head_ratio * max(a.d, c.d);
                        let closer = worst.is_none_or(|w| lat < w.0);
                        if same_side && (along.abs() <= head_h + 1.0) && lat < need - 1e-6 && closer {
                            worst = Some((lat, need, max(a.d, c.d)));
                        }
                        if !same_side && ((along - a.grip).abs() <= head_h + 1.0) && lat < need - 1e-6 && closer {
                            worst = Some((lat, need, max(a.d, c.d)));
                        }
                    }
                }
                if let Some((lat, need, d)) = worst {
                    let vars = json!({ "conn": conn, "spacing": jn(r1(lat)), "need": jn(r1(need)), "d": jn(d) });
                    push(&mut out, "bolts", "warning", vars, json!([{ "kind": "conn", "id": conn }]), conn.clone());
                }
            }
        }
    }
    if o.on("weld") {
        // the same size on the same thickness is one problem naming every connection that has it
        let mut groups: Vec<(String, &'static str, f64, f64, f64, Vec<String>)> = Vec::new(); // key, which, size, limit, t, conns
        for w in &built.welds {
            if w.kind != "fillet" || w.size == 0.0 {
                continue;
            }
            let thick = |id: &str| -> Option<f64> {
                let p = built.by_id.get(id).and_then(|&i| built.parts.get(i))?;
                let pr = &p.profile;
                let t = match pr.t {
                    Some(t) => Some(t),
                    None => match (pr.tf, pr.tw) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (Some(a), None) => Some(a),
                        (None, Some(b)) => Some(b),
                        (None, None) => None,
                    },
                };
                t.filter(|t| t.is_finite())
            };
            let ts: Vec<f64> = w.between.iter().filter_map(|id| thick(id)).collect();
            if ts.is_empty() {
                continue;
            }
            let thin = ts.iter().copied().fold(f64::INFINITY, f64::min);
            let min_lim = if thin <= 6.35 {
                3.0
            } else if thin <= 12.7 {
                5.0
            } else if thin <= 19.05 {
                6.0
            } else {
                8.0
            };
            let max_lim = if thin < 6.35 { thin } else { thin - 1.6 };
            let which = if w.size < min_lim - 1e-6 {
                "min"
            } else if w.size > max_lim + 1e-6 {
                "max"
            } else {
                continue;
            };
            let key = format!("{which}:{}:{}", num_to_string(w.size), num_to_string(r1(thin)));
            let limit = if which == "min" { min_lim } else { r1(max_lim) };
            if let Some(g) = groups.iter_mut().find(|g| g.0 == key) {
                if let Some(cid) = w.conn.clone() {
                    if !g.5.contains(&cid) {
                        g.5.push(cid);
                    }
                }
            } else {
                let conns: Vec<String> = w.conn.clone().into_iter().collect();
                groups.push((key, which, w.size, limit, r1(thin), conns));
            }
        }
        for (key, which, size, limit, t, conns) in &groups {
            let vars = json!({
                "n": conns.len(), "conns": conns.iter().take(6).cloned().collect::<Vec<_>>().join(", "),
                "size": jn(*size), "limit": jn(*limit), "t": jn(*t), "which": which
            });
            let about: Vec<Value> = conns
                .iter()
                .map(|id| {
                    let member = id.starts_with('m') && id.chars().nth(1).is_some_and(|c| c.is_ascii_digit());
                    json!({ "kind": if member { "member" } else { "conn" }, "id": id })
                })
                .collect();
            push(&mut out, "weld", "warning", vars, Value::Array(about), key.clone());
        }
    }
    if o.on("weldaccess") {
        // conn:part → { conn, part, blocked, total, free, size, where }
        let mut groups: Vec<(String, String, String, f64, f64, f64, f64, String)> = Vec::new();
        for w in &built.welds {
            if w.kind != "fillet" || !w.all_round || w.between.len() < 2 {
                continue;
            }
            let Some(conn) = w.conn.clone() else { continue };
            let (Some(a), Some(b)) = (by_part(&w.between[0]), by_part(&w.between[1])) else { continue };
            if a.loops.is_empty() {
                continue;
            }
            let at_start = hypot3(a.frame.o[0] - b.bx.c[0], a.frame.o[1] - b.bx.c[1], a.frame.o[2] - b.bx.c[2])
                <= hypot3(
                    a.frame.o[0] + a.frame.x[0] * a.l - b.bx.c[0],
                    a.frame.o[1] + a.frame.x[1] * a.l - b.bx.c[1],
                    a.frame.o[2] + a.frame.x[2] * a.l - b.bx.c[2],
                );
            let lx = if at_start { 0.0 } else { a.l };
            let away = if at_start { a.frame.x } else { crate::geom::mul(a.frame.x, -1.0) };
            let world = |u: f64, v: f64| -> V3 {
                add(
                    add(a.frame.o, crate::geom::mul(a.frame.x, lx)),
                    add(crate::geom::mul(a.frame.u, u), crate::geom::mul(a.frame.v, v + a.voff)),
                )
            };
            let s0 = o.torch_radius * std::f64::consts::SQRT_2 + 1.0;
            let (mut blocked, mut total, mut free) = (0i64, 0i64, f64::INFINITY);
            let mut by: Option<&Solid> = None;
            for lp in &a.loops {
                let n = lp.len();
                if n == 0 {
                    continue;
                }
                let mut j = n - 1;
                for i in 0..n {
                    let Some(&pa) = lp.get(j) else {
                        j = i;
                        continue;
                    };
                    let Some(&pb) = lp.get(i) else {
                        j = i;
                        continue;
                    };
                    let e = [pb[0] - pa[0], pb[1] - pa[1]];
                    let elen = hypot(e[0], e[1]);
                    if elen < 1e-6 {
                        j = i;
                        continue;
                    }
                    let steps = max(1.0, min(40.0, round(elen / 20.0))) as i64;
                    let mut nrm = [e[1] / elen, -e[0] / elen];
                    let mid = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0];
                    let probe = world(mid[0] + nrm[0] * 0.8, mid[1] + nrm[1] * 0.8);
                    let inside = |pt: V3| -> bool { depth_in(a, add(pt, crate::geom::mul(away, 0.01))) > 0.0 || depth_in(a, pt) > 0.0 };
                    if inside(probe) {
                        nrm = [-nrm[0], -nrm[1]];
                    }
                    let out_w = add(crate::geom::mul(a.frame.u, nrm[0]), crate::geom::mul(a.frame.v, nrm[1]));
                    let dir = unit(add(out_w, away));
                    let [pu, pv] = perp(dir);
                    let rings: [[f64; 2]; 9] =
                        [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [0.7, 0.7], [-0.7, 0.7], [0.7, -0.7], [-0.7, -0.7]];
                    for k in 0..steps {
                        let f = (k as f64 + 0.5) / steps as f64;
                        let p0 = world(pa[0] + e[0] * f, pa[1] + e[1] * f);
                        total += 1;
                        let mut hit: Option<(&Solid, f64)> = None;
                        let mut sdist = s0;
                        while sdist <= s0 + o.torch_reach && hit.is_none() {
                            for [gx, gy] in rings {
                                let pt = add(
                                    add(p0, crate::geom::mul(dir, sdist)),
                                    add(crate::geom::mul(pu, gx * o.torch_radius), crate::geom::mul(pv, gy * o.torch_radius)),
                                );
                                for q in near(pt) {
                                    if q.id == b.id || !in_box(q, pt, 2.0) {
                                        continue;
                                    }
                                    if depth_in(q, pt) > 0.5 {
                                        hit = Some((q, sdist));
                                        break;
                                    }
                                }
                                if hit.is_some() {
                                    break;
                                }
                            }
                            sdist += 5.0;
                        }
                        if let Some((q, sd)) = hit {
                            blocked += 1;
                            if sd < free {
                                free = sd;
                                by = Some(q);
                            }
                        }
                    }
                    j = i;
                }
            }
            let Some(by) = by else { continue };
            if blocked == 0 {
                continue;
            }
            let key = format!("{conn}:{}", by.id);
            if let Some(g) = groups.iter_mut().find(|g| g.0 == key) {
                g.3 += blocked as f64;
                g.4 += total as f64;
                if free < g.5 {
                    g.5 = free;
                }
            } else {
                groups.push((key, conn.clone(), by.id.clone(), blocked as f64, total as f64, free, w.size, w.r#where.clone()));
            }
        }
        for (key, conn, part, blocked, total, free, size, wh) in &groups {
            let pct = (100.0 * blocked / *total).round();
            let vars = json!({
                "conn": conn, "part": part, "pct": jn(pct), "free": jn(r1(*free)), "need": jn(o.torch_reach),
                "size": jn(*size), "where": wh.as_str()
            });
            push(&mut out, "weldaccess", "warning", vars, json!([{ "kind": "conn", "id": conn }]), key.clone());
        }
    }
    if o.on("water") {
        let closing = |t: &str| t == "endplate" || t == "baseplate";
        let mut closed: Vec<String> = Vec::new();
        for c in &conns {
            if !closing(&c.kind) {
                continue;
            }
            let (id, end) = if c.kind == "baseplate" {
                let col = c.column.clone();
                let e = match col.as_deref().and_then(|cid| members.iter().find(|m| m.id == cid)) {
                    Some(m) if m.start[2] <= m.end[2] => "start",
                    _ => "end",
                };
                (col, e.to_string())
            } else {
                (c.beam.clone(), c.end.clone())
            };
            if let Some(id) = id {
                closed.push(format!("{id}:{end}"));
            }
        }
        for m in &members {
            let Some(p) = built.by_id.get(&m.id).and_then(|&i| built.parts.get(i)).map(|p| &p.profile) else { continue };
            if p.kind != "RHS" && p.kind != "CHS" {
                continue;
            }
            let dz = m.end[2] - m.start[2];
            let elen = hypot3(m.end[0] - m.start[0], m.end[1] - m.start[1], dz);
            if elen < 1.0 {
                continue;
            }
            let (upper, lower) = if dz >= 0.0 { ("end", "start") } else { ("start", "end") };
            let slope = (dz.abs() / elen).asin() * 180.0 / PI;
            let up_closed = closed.contains(&format!("{}:{upper}", m.id));
            let low_closed = closed.contains(&format!("{}:{lower}", m.id));
            if up_closed && low_closed {
                out.push(json!({
                    "id": format!("cons:water:{}:closed", m.id), "code": "cons.water", "severity": "note",
                    "msg": { "key": "cons.prob.water-closed", "vars": { "member": m.id, "kind": "closed" } },
                    "about": [{ "kind": "member", "id": m.id }], "source": source
                }));
            } else if !up_closed && slope > 10.0 {
                let vars = json!({ "member": m.id, "kind": "open" });
                push(&mut out, "water", "note", vars, json!([{ "kind": "member", "id": m.id }]), format!("{}:open", m.id));
            }
        }
    }
    let _ = len;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::build;
    use crate::connections::defaults_of;
    use crate::store::State;
    use serde_json::{Value, json};

    #[test]
    fn constructability_oracle() {
        // oracle: node on app/build.js + app/constructability.js with this state
        let state = State::from_value(json!({
            "profiles": [],
            "members": [
                { "id": "c1", "type": "column", "profile": "W12x50", "start": [0, 0, 0], "end": [0, 0, 3000], "rotation": 0, "position": "middle", "name": "C1", "cuts": [], "holes": [], "phase": 1 },
                { "id": "b1", "type": "beam", "profile": "W16x26", "start": [0, 0, 3000], "end": [4000, 0, 3000], "rotation": 0, "position": "top", "name": "B1", "cuts": [], "holes": [], "phase": 1 },
                { "id": "t1", "type": "beam", "profile": "HSS4x4x1/4", "start": [5000, 0, 0], "end": [5000, 0, 3000], "rotation": 0, "position": "middle", "name": "T1", "cuts": [], "holes": [], "phase": 1 }
            ],
            "connections": [
                { "id": "ep1", "type": "endplate", "beam": "b1", "end": "start", "column": "c1", "params": defaults_of("endplate").unwrap_or(Value::Null) },
                { "id": "bp1", "type": "baseplate", "column": "c1", "params": defaults_of("baseplate").unwrap_or(Value::Null) }
            ],
            "footings": [], "stairs": [], "bolts": []
        }));
        let built = build(&state).expect("build");
        assert_eq!(built.parts.len(), 5);
        assert_eq!(built.bolts.len(), 12);
        assert!(built.problems.is_empty());
        let out = constructability(&state, &built, None);
        assert_eq!(
            Value::Array(out),
            json!([
                { "id": "cons:weld:max:8:6.4", "code": "cons.weld", "severity": "warning",
                  "msg": { "key": "cons.prob.weld", "vars": { "n": 1, "conns": "ep1", "size": 8, "limit": 4.8, "t": 6.4, "which": "max" } },
                  "about": [{ "kind": "conn", "id": "ep1" }], "source": { "kind": "engine", "name": "detailcraft.constructability" } },
                { "id": "cons:weld:max:8:9.4", "code": "cons.weld", "severity": "warning",
                  "msg": { "key": "cons.prob.weld", "vars": { "n": 1, "conns": "bp1", "size": 8, "limit": 7.8, "t": 9.4, "which": "max" } },
                  "about": [{ "kind": "conn", "id": "bp1" }], "source": { "kind": "engine", "name": "detailcraft.constructability" } },
                { "id": "cons:water:t1:open", "code": "cons.water", "severity": "note",
                  "msg": { "key": "cons.prob.water", "vars": { "member": "t1", "kind": "open" } },
                  "about": [{ "kind": "member", "id": "t1" }], "source": { "kind": "engine", "name": "detailcraft.constructability" } }
            ])
        );
        let water = constructability(&state, &built, Some(&json!({ "rules": ["water"] })));
        assert_eq!(
            Value::Array(water),
            json!([{ "id": "cons:water:t1:open", "code": "cons.water", "severity": "note", "msg": { "key": "cons.prob.water", "vars": { "member": "t1", "kind": "open" } }, "about": [{ "kind": "member", "id": "t1" }], "source": { "kind": "engine", "name": "detailcraft.constructability" } }])
        );
        assert_eq!(cons_defaults()["socketLength"], json!(60));
    }
}
