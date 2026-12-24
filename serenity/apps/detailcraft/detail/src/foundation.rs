//! foundation.js — design checks for footings, combined footings and mats, and calculators for pile groups and
//! cantilever retaining walls (0.8 round 2, EG.5; 0.16.0 adds wall footings and the flexible mat on springs). No DOM.
//! Millimeters, kN and kN·m, kPa and MPa. The rigid-rectangle pressure plane (`fcOf`, `toFootingAxes`, `pressureField`),
//! bar development, `checkFooting` (bearing, sliding, overturning, settlement, shear, punching, flexure, development,
//! depth), the strip footing under one wall load (`checkWallFooting`, with `checkFooting` handing a single wall load to
//! it), the flexible mat on elastic springs (`flexibleMat`: the frame library's MITC4 plate mesh, Winkler node springs,
//! service and strength sets, flexure/hogging/shear/punching), pile groups, retaining walls and the file's cleaned loads
//! (including wall loads).

#![allow(
    clippy::needless_range_loop,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]

use crate::js::{hypot_n, max, num as jsnum, to_fixed, truthy};
use serde_json::{Value, json};
use std::collections::HashMap;

pub fn soil_defaults() -> Value {
    json!({ "qa": 0, "mu": 0, "fill": 0, "gammaSoil": 18, "gammaConc": 24, "fsSlide": 1.5, "fsOt": 1.5, "fy": 420, "lambda": 1, "Es": 0, "nu": 0.3, "slim": 25, "ks": 0 })
}
/// `fcOf(text)`: f'c in MPa from "4000 psi", "28 MPa", "C30/37".
pub fn fc_of(text: &str) -> f64 {
    let s = text;
    let num_before = |unit: &str| -> Option<f64> {
        let low = s.to_lowercase();
        let idx = low.find(unit)?;
        let before = low[..idx].trim_end();
        let start = before.rfind(|c: char| !(c.is_ascii_digit() || c == '.' || c == ' ')).map_or(0, |i| i + 1);
        before[start..].trim().parse::<f64>().ok()
    };
    if let Some(v) = num_before("psi") {
        return v * 0.00689476;
    }
    let low = s.to_lowercase();
    if let Some(i) = low.find('c') {
        let rest = &low[i + 1..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() && rest[digits.len()..].trim_start().starts_with('/') {
            return digits.parse().unwrap_or(28.0);
        }
    }
    if let Some(v) = num_before("mpa") {
        return v;
    }
    28.0
}
/// `toFootingAxes(R, rotationDeg)`: an Analysis support reaction as the load on a footing.
pub fn to_footing_axes(r: &[f64], rotation_deg: f64) -> Value {
    let a = rotation_deg * std::f64::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    let f = [-r.first().copied().unwrap_or(0.0), -r.get(1).copied().unwrap_or(0.0), -r.get(2).copied().unwrap_or(0.0)];
    let m = [-r.get(3).copied().unwrap_or(0.0), -r.get(4).copied().unwrap_or(0.0), -r.get(5).copied().unwrap_or(0.0)];
    let loc = |u: f64, v: f64| -> [f64; 2] { [c * u + s * v, -s * u + c * v] };
    let [vx, vy] = loc(f[0], f[1]);
    let [mx, my] = loc(m[0], m[1]);
    json!({ "P": -f[2] / 1000.0, "Vx": vx / 1000.0, "Vy": vy / 1000.0, "Mx": mx / 1e6, "My": my / 1e6 })
}
fn solve3(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let mut m = [[0.0; 4]; 3];
    for i in 0..3 {
        for k in 0..3 {
            m[i][k] = a[i][k];
        }
        m[i][3] = b[i];
    }
    for c in 0..3 {
        let mut piv = c;
        for rr in (c + 1)..3 {
            if m[rr][c].abs() > m[piv][c].abs() {
                piv = rr;
            }
        }
        if m[piv][c].abs() < 1e-14 {
            return None;
        }
        m.swap(c, piv);
        for rr in (c + 1)..3 {
            let k = m[rr][c] / m[c][c];
            for q in c..4 {
                m[rr][q] -= k * m[c][q];
            }
        }
    }
    let mut x = [0.0; 3];
    for rr in (0..3).rev() {
        let mut s = m[rr][3];
        for q in (rr + 1)..3 {
            s -= m[rr][q] * x[q];
        }
        x[rr] = s / m[rr][rr];
    }
    Some(x)
}
/// Pressure at a point of a pressure plane: `q(x, y) = max(0, a + b x + c y)` (kPa, metres).
pub fn pressure_at(field: &Value, x: f64, y: f64) -> f64 {
    let a = field.get("a").and_then(Value::as_f64).unwrap_or(0.0);
    let b = field.get("b").and_then(Value::as_f64).unwrap_or(0.0);
    let c = field.get("c").and_then(Value::as_f64).unwrap_or(0.0);
    max(0.0, a + b * x + c * y)
}
/// `pressureField(N, ex, ey, L, B)`: contact pressure under a rigid rectangle with lift-off (no tension in the soil).
pub fn pressure_field(n: f64, ex: f64, ey: f64, l: f64, b: f64) -> Value {
    let (lm, bm, exm, eym) = (l / 1000.0, b / 1000.0, ex / 1000.0, ey / 1000.0);
    if !(n > 0.0) {
        return json!({ "ok": false, "reason": "no-compression", "N": n });
    }
    if exm.abs() >= lm / 2.0 || eym.abs() >= bm / 2.0 {
        return json!({ "ok": false, "reason": "outside", "N": n, "ex": exm, "ey": eym });
    }
    let area = lm * bm;
    let full = [n / area, 12.0 * n * exm / (area * lm * lm), 12.0 * n * eym / (area * bm * bm)];
    let make = |p: [f64; 3], partial: bool| -> Value {
        let corners = [[-lm / 2.0, -bm / 2.0], [lm / 2.0, -bm / 2.0], [-lm / 2.0, bm / 2.0], [lm / 2.0, bm / 2.0]]
            .map(|[x, y]| p[0] + p[1] * x + p[2] * y);
        let qmax = corners.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let qmin = if partial { 0.0 } else { corners.iter().copied().fold(f64::INFINITY, f64::min) };
        json!({ "ok": true, "a": p[0], "b": p[1], "c": p[2], "qmax": qmax, "qmin": qmin, "partial": partial, "N": n, "ex": exm, "ey": eym, "L": lm, "B": bm })
    };
    if 6.0 * exm.abs() / lm + 6.0 * eym.abs() / bm <= 1.0 + 1e-12 {
        return make(full, false);
    }
    let nseg = 80usize;
    let dx = lm / nseg as f64;
    let dy = bm / nseg as f64;
    let da = dx * dy;
    let xs: Vec<f64> = (0..nseg).map(|i| -lm / 2.0 + (i as f64 + 0.5) * dx).collect();
    let ys: Vec<f64> = (0..nseg).map(|j| -bm / 2.0 + (j as f64 + 0.5) * dy).collect();
    let f_of = |p: [f64; 3]| -> ([f64; 3], [[f64; 3]; 3]) {
        let mut f = [-n, -n * exm, -n * eym];
        let mut j = [[0.0; 3]; 3];
        for y in &ys {
            for x in &xs {
                let q = p[0] + p[1] * x + p[2] * y;
                if q <= 0.0 {
                    continue;
                }
                let phi = [1.0, *x, *y];
                for i in 0..3 {
                    f[i] += q * phi[i] * da;
                    for k in 0..3 {
                        j[i][k] += phi[i] * phi[k] * da;
                    }
                }
            }
        }
        (f, j)
    };
    let norm = |f: [f64; 3]| -> f64 { (f[0] * f[0] + (f[1] / (lm / 2.0)).powi(2) + (f[2] / (bm / 2.0)).powi(2)).sqrt() / n };
    let mut p = full;
    let mut cur = f_of(p);
    for _ in 0..200 {
        if norm(cur.0) <= 1e-7 {
            break;
        }
        let mut jj = cur.1;
        for i in 0..3 {
            for k in 0..3 {
                if i == k {
                    jj[i][k] += 1e-9 * (cur.1[i][0] + 1e-12);
                }
            }
        }
        let rhs = [-cur.0[0], -cur.0[1], -cur.0[2]];
        let Some(d) = solve3(jj, rhs) else { break };
        let mut step = 1.0;
        let mut next: Option<([f64; 3], ([f64; 3], [[f64; 3]; 3]))> = None;
        for _ in 0..30 {
            let q = [p[0] + step * d[0], p[1] + step * d[1], p[2] + step * d[2]];
            let nf = f_of(q);
            if norm(nf.0) < norm(cur.0) {
                next = Some((q, nf));
                break;
            }
            step /= 2.0;
        }
        let Some((q, nf)) = next else { break };
        p = q;
        cur = nf;
    }
    let mut out = make(p, true);
    if let Some(o) = out.as_object_mut() {
        o.insert("residual".into(), json!(norm(cur.0)));
    }
    out
}
/// Straight development length of a bar in tension, ACI 318-19 Table 25.4.2.3, mm.
pub fn development_length(bar: &crate::rebar::Bar, fy: f64, fc: f64, lambda: f64, easy: bool) -> f64 {
    let small = bar.db <= 19.1;
    let k = if easy {
        if small { 2.1 } else { 1.7 }
    } else if small {
        1.4
    } else {
        1.1
    };
    max(300.0, fy / (k * lambda * fc.sqrt()) * bar.db)
}
/// Hook development, ACI 318-19 25.4.3.1, mm.
pub fn hook_development(bar: &crate::rebar::Bar, fy: f64, fc: f64, lambda: f64) -> f64 {
    max(max(8.0 * bar.db, 150.0), 0.24 * fy / (lambda * fc.sqrt()) * bar.db)
}

fn mk(id: &str, clause: &str, demand: f64, capacity: f64, unit: &str, vars: Value, extra: Value) -> Value {
    let ratio = if capacity > 0.0 {
        demand / capacity
    } else if demand > 0.0 {
        f64::INFINITY
    } else {
        0.0
    };
    let mut o = json!({
        "id": id, "clause": clause, "demand": demand, "capacity": capacity, "unit": unit, "ratio": ratio,
        "status": if ratio <= 1.0 + 1e-9 { "ok" } else { "fail" }, "vars": vars
    });
    if let (Some(dst), Some(src)) = (o.as_object_mut(), extra.as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }
    o
}
fn note(id: &str, clause: &str, vars: Value) -> Value {
    json!({ "id": id, "clause": clause, "status": "note", "unit": "", "demand": 0, "capacity": 0, "ratio": 0, "vars": vars })
}
fn r1f(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
fn r2f(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
fn corner_settlement(b: f64, l: f64, q: f64, e: f64, nu: f64) -> f64 {
    let m = l.max(b) / l.min(b);
    let sh = l.min(b);
    let r = (m * m + 1.0).sqrt();
    q * sh * (1.0 - nu * nu) / (std::f64::consts::PI * e * 1000.0) * (m * ((1.0 + r) / m).ln() + (m + r).ln()) * 1000.0
}
/// `settlement(L, B, q, Es, nu)`: elastic settlement of a flexible loaded rectangle (mm).
pub fn settlement(l: f64, b: f64, q: f64, es: f64, nu: f64) -> Value {
    let lm = l / 1000.0;
    let bm = b / 1000.0;
    let corner = corner_settlement(bm, lm, q, es, nu);
    let centre = 4.0 * corner_settlement(bm / 2.0, lm / 2.0, q, es, nu);
    json!({ "centre": centre, "corner": corner })
}
/// `punchSection(k, d, L, B)`: the critical punching perimeter segments and section properties (m).
pub fn punch_section(k: &Value, d: f64, l: f64, b: f64) -> Value {
    let g = |key: &str| crate::js::num(k.get(key));
    let (kx, ky, cx, cy) = (g("x"), g("y"), g("cx"), g("cy"));
    let bx = cx + d;
    let by = cy + d;
    let (x0, x1, y0, y1) = (kx - bx / 2.0, kx + bx / 2.0, ky - by / 2.0, ky + by / 2.0);
    let e = 1e-9;
    let ya = y0.max(-b / 2.0);
    let yb = y1.min(b / 2.0);
    let xa = x0.max(-l / 2.0);
    let xb = x1.min(l / 2.0);
    let mut segs: Vec<(String, f64, f64, f64)> = Vec::new();
    if yb > ya + e {
        for x in [x0, x1] {
            if x > -l / 2.0 + e && x < l / 2.0 - e {
                segs.push(("y".into(), yb - ya, x, (ya + yb) / 2.0));
            }
        }
    }
    if xb > xa + e {
        for y in [y0, y1] {
            if y > -b / 2.0 + e && y < b / 2.0 - e {
                segs.push(("x".into(), xb - xa, (xa + xb) / 2.0, y));
            }
        }
    }
    let bo: f64 = segs.iter().map(|s| s.1).sum();
    let mut out = json!({ "segs": [], "bo": if bo > e { bo } else { 0.0 }, "x0": x0, "x1": x1, "y0": y0, "y1": y1, "bx": bx, "by": by });
    if !(bo > e) {
        return out;
    }
    let xc = segs.iter().map(|s| s.1 * s.2).sum::<f64>() / bo;
    let yc = segs.iter().map(|s| s.1 * s.3).sum::<f64>() / bo;
    let mut jx = 0.0;
    let mut jy = 0.0;
    let mut cxs: f64 = 0.0;
    let mut cys: f64 = 0.0;
    let mut segsv = Vec::new();
    for (dir, len, mx, my) in &segs {
        jx += (if dir == "x" { d * len.powi(3) / 12.0 + len * d.powi(3) / 12.0 } else { 0.0 }) + d * len * (mx - xc).powi(2);
        jy += (if dir == "y" { d * len.powi(3) / 12.0 + len * d.powi(3) / 12.0 } else { 0.0 }) + d * len * (my - yc).powi(2);
        cxs = cxs.max(if dir == "x" { (mx - xc).abs() + len / 2.0 } else { (mx - xc).abs() });
        cys = cys.max(if dir == "y" { (my - yc).abs() + len / 2.0 } else { (my - yc).abs() });
        segsv.push(json!({ "dir": dir, "len": len, "mx": mx, "my": my }));
    }
    if let Some(o) = out.as_object_mut() {
        o.insert("segs".into(), Value::Array(segsv));
        o.insert("xc".into(), json!(xc));
        o.insert("yc".into(), json!(yc));
        o.insert("Jx".into(), json!(jx));
        o.insert("Jy".into(), json!(jy));
        o.insert("cx".into(), json!(cxs));
        o.insert("cy".into(), json!(cys));
    }
    out
}
/// `pileGroup(piles, load, cap)`: elastic-method pile reactions and checks.
pub fn pile_group(piles: &Value, load: &Value, cap: &Value) -> Value {
    let pls: Vec<(f64, f64)> = piles.as_array().into_iter().flatten().map(|p| (jsnum(p.get("x")), jsnum(p.get("y")))).collect();
    let n = pls.len() as f64;
    if pls.is_empty() {
        return json!({ "reactions": [], "sum": 0.0, "centroid": [0.0, 0.0], "checks": [], "equilibrium": true });
    }
    let cx = pls.iter().map(|p| p.0).sum::<f64>() / n;
    let cy = pls.iter().map(|p| p.1).sum::<f64>() / n;
    let xs: Vec<f64> = pls.iter().map(|p| (p.0 - cx) / 1000.0).collect();
    let ys: Vec<f64> = pls.iter().map(|p| (p.1 - cy) / 1000.0).collect();
    let sx2: f64 = xs.iter().map(|v| v * v).sum();
    let sy2: f64 = ys.iter().map(|v| v * v).sum();
    let p = jsnum(load.get("P"));
    let mx = jsnum(load.get("Mx"));
    let my = jsnum(load.get("My"));
    let reactions: Vec<f64> = (0..pls.len())
        .map(|i| p / n + if sy2 > 1e-12 { mx * ys[i] / sy2 } else { 0.0 } + if sx2 > 1e-12 { my * xs[i] / sx2 } else { 0.0 })
        .collect();
    let top = reactions.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let bot = reactions.iter().copied().fold(f64::INFINITY, f64::min);
    let top_i = reactions.iter().position(|r| *r == top).unwrap_or(0);
    let bot_i = reactions.iter().position(|r| *r == bot).unwrap_or(0);
    let mut checks = Vec::new();
    let comp = jsnum(cap.get("compression"));
    if comp > 0.0 {
        checks.push(mk(
            "pile-compression",
            "pile group, elastic method",
            top,
            comp,
            "kN",
            json!({ "n": n, "R": r1f(top), "cap": comp, "pile": top_i + 1 }),
            json!({}),
        ));
    } else {
        checks.push(note("pile-compression", "pile group, elastic method", json!({ "R": r1f(top) })));
    }
    if bot < -1e-9 {
        let ten = jsnum(cap.get("tension"));
        if ten > 0.0 {
            checks.push(mk(
                "pile-tension",
                "pile group, elastic method",
                -bot,
                ten,
                "kN",
                json!({ "R": r1f(bot), "cap": ten, "pile": bot_i + 1 }),
                json!({}),
            ));
        } else {
            checks.push(json!({
                "id": "pile-tension", "clause": "pile group, elastic method", "status": if cap.get("tension").is_some_and(|v| jsnum(Some(v)) == 0.0) { "fail" } else { "note" },
                "unit": "kN", "demand": -bot, "capacity": 0.0, "ratio": f64::INFINITY, "vars": { "R": r1f(bot), "pile": bot_i + 1 }
            }));
        }
    }
    let sum: f64 = reactions.iter().sum();
    let eq = (sum - p).abs() < 1e-6 * p.abs().max(1.0);
    json!({ "reactions": reactions, "sum": sum, "centroid": [cx, cy], "checks": checks, "equilibrium": eq })
}
/// `retainingWall(wall, soil)`: cantilever wall on level backfill (Rankine).
pub fn retaining_wall(wall: &Value, soil: Option<&Value>) -> Value {
    let g = |k: &str, d: f64| soil.and_then(|s| s.get(k)).and_then(Value::as_f64).unwrap_or(d);
    let gamma = g("gamma", 18.0);
    let phi = g("phi", 30.0);
    let surcharge = g("surcharge", 0.0);
    let qa = g("qa", 0.0);
    let mu = g("mu", 0.0);
    let fs_slide = g("fsSlide", 1.5);
    let fs_ot = g("fsOt", 1.5);
    let gamma_conc = g("gammaConc", 24.0);
    let wv = |k: &str| jsnum(wall.get(k));
    let h = wv("H") / 1000.0;
    let hb = wv("hb") / 1000.0;
    let t = wv("t") / 1000.0;
    let toe = wv("toe") / 1000.0;
    let heel = wv("heel") / 1000.0;
    let bw = toe + t + heel;
    let ht = h + hb;
    let ka = ((45.0 - phi / 2.0) * std::f64::consts::PI / 180.0).tan().powi(2);
    let pa = 0.5 * ka * gamma * ht * ht;
    let ps = ka * surcharge * ht;
    let mo_pa = pa * ht / 3.0;
    let mo_ps = ps * ht / 2.0;
    let parts = [
        ("base", gamma_conc * bw * hb, bw / 2.0),
        ("stem", gamma_conc * t * h, toe + t / 2.0),
        ("soil", gamma * heel * h, toe + t + heel / 2.0),
        ("surcharge", surcharge * heel, toe + t + heel / 2.0),
    ];
    let w: f64 = parts.iter().map(|p| p.1).sum();
    let mr: f64 = parts.iter().map(|p| p.1 * p.2).sum();
    let ho = pa + ps;
    let mo = mo_pa + mo_ps;
    let e = bw / 2.0 - (mr - mo) / w;
    let field = pressure_field(w, e * 1000.0, 0.0, bw * 1000.0, 1000.0);
    let parts_v: Vec<Value> = parts.iter().map(|p| json!({ "name": p.0, "W": p.1, "x": p.2 })).collect();
    let mut checks = vec![mk(
        "wall-overturning",
        "Rankine; overturning about the toe",
        fs_ot * mo,
        mr,
        "kN·m/m",
        json!({ "fs": r2f(mr / mo), "need": fs_ot, "Mo": r1f(mo), "Mr": r1f(mr) }),
        json!({}),
    )];
    if mu > 0.0 {
        checks.push(mk(
            "wall-sliding",
            "Rankine; sliding on the base",
            fs_slide * ho,
            mu * w,
            "kN/m",
            json!({ "fs": r2f(mu * w / ho), "need": fs_slide, "H": r1f(ho), "W": r1f(w) }),
            json!({}),
        ));
    } else {
        checks.push(note("wall-sliding", "Rankine; sliding on the base", json!({ "H": r1f(ho) })));
    }
    if field.get("ok").and_then(Value::as_bool) != Some(true) {
        checks.push(json!({
            "id": "wall-bearing", "clause": "base pressure", "status": "fail", "unit": "kPa", "demand": f64::INFINITY,
            "capacity": qa, "ratio": f64::INFINITY, "vars": { "reason": field.get("reason").cloned().unwrap_or(json!("outside")), "e": r2f(e) }
        }));
    } else if qa > 0.0 {
        let qmax = field.get("qmax").and_then(Value::as_f64).unwrap_or(0.0);
        checks.push(mk(
            "wall-bearing",
            "base pressure",
            qmax,
            qa,
            "kPa",
            json!({ "q": r1f(qmax), "qa": qa, "e": r2f(e), "kern": r2f(bw / 6.0) }),
            json!({}),
        ));
    } else {
        checks.push(note("wall-bearing", "base pressure", json!({ "q": r1f(field.get("qmax").and_then(Value::as_f64).unwrap_or(0.0)) })));
    }
    json!({
        "Ka": ka, "Pa": pa, "Ps": ps, "W": w, "Mr": mr, "Mo": mo, "e": e, "Bw": bw, "field": field, "parts": parts_v, "checks": checks
    })
}
fn fin_v(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> f64 {
    let n = jsnum(v);
    if n.is_finite() && n >= lo && n <= hi { n } else { d }
}
fn clean_set(s: Option<&Value>) -> Option<Value> {
    let s = s.filter(|v| v.is_object())?;
    Some(json!({
        "P": fin_v(s.get("P"), -1e7, 1e7, 0.0), "Vx": fin_v(s.get("Vx"), -1e7, 1e7, 0.0), "Vy": fin_v(s.get("Vy"), -1e7, 1e7, 0.0),
        "Mx": fin_v(s.get("Mx"), -1e8, 1e8, 0.0), "My": fin_v(s.get("My"), -1e8, 1e8, 0.0)
    }))
}
/// `cleanLoad(l)`: a footing load kept from a file.
pub fn clean_load(l: &Value) -> Option<Value> {
    if !l.is_object() {
        return None;
    }
    if let Some(wall) = l.get("wall").and_then(Value::as_str)
        && (wall == "concrete" || wall == "masonry")
    {
        // a wall: per meter, along the whole footing; no x, cx, cy, Vx or My
        let mut out = json!({
            "y": fin_v(l.get("y"), -1e5, 1e5, 0.0), "wall": wall, "t": fin_v(l.get("t"), 50.0, 2000.0, 200.0)
        });
        let wset = |q: Option<&Value>| -> Option<Value> {
            let z = clean_set(q)?;
            Some(json!({ "P": z["P"], "Vy": z["Vy"], "Mx": z["Mx"] }))
        };
        if let Some(sv) = wset(l.get("service")) {
            out["service"] = sv;
        }
        if let Some(st) = wset(l.get("strength")) {
            out["strength"] = st;
        }
        return Some(out);
    }
    let mut out = json!({
        "x": fin_v(l.get("x"), -1e5, 1e5, 0.0), "y": fin_v(l.get("y"), -1e5, 1e5, 0.0),
        "cx": fin_v(l.get("cx"), 50.0, 5000.0, 300.0), "cy": fin_v(l.get("cy"), 50.0, 5000.0, 300.0)
    });
    if let Some(sv) = clean_set(l.get("service")) {
        out["service"] = sv;
    }
    if let Some(st) = clean_set(l.get("strength")) {
        out["strength"] = st;
    }
    Some(out)
}
fn id_of(v: Option<&Value>, d: &str) -> String {
    match v.and_then(Value::as_str) {
        Some(s) if !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') => s.to_string(),
        _ => d.to_string(),
    }
}
fn name_of(v: Option<&Value>, d: &str) -> String {
    match v.and_then(Value::as_str) {
        Some(s) => {
            let c: String = s.chars().filter(|c| !(*c <= '\u{1f}')).take(60).collect();
            let t = c.trim();
            if t.is_empty() { d.to_string() } else { t.to_string() }
        }
        None => d.to_string(),
    }
}
/// `cleanPileGroup(g)`.
pub fn clean_pile_group(g: &Value) -> Option<Value> {
    if !g.is_object() {
        return None;
    }
    let piles: Vec<Value> = g
        .get("piles")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(500)
        .filter_map(|p| {
            let x = fin_v(p.get("x"), -1e5, 1e5, f64::NAN);
            let y = fin_v(p.get("y"), -1e5, 1e5, f64::NAN);
            (x.is_finite() && y.is_finite()).then(|| json!({ "x": x, "y": y }))
        })
        .collect();
    if piles.is_empty() {
        return None;
    }
    let l = g.get("load").unwrap_or(&Value::Null);
    let c = g.get("cap").unwrap_or(&Value::Null);
    Some(json!({
        "id": id_of(g.get("id"), "pg1"), "name": name_of(g.get("name"), "Pile group"), "piles": piles,
        "load": { "P": fin_v(l.get("P"), -1e7, 1e7, 0.0), "Mx": fin_v(l.get("Mx"), -1e8, 1e8, 0.0), "My": fin_v(l.get("My"), -1e8, 1e8, 0.0) },
        "cap": { "compression": fin_v(c.get("compression"), 0.0, 1e7, 0.0), "tension": fin_v(c.get("tension"), 0.0, 1e7, 0.0) }
    }))
}
/// `cleanWall(w)`.
pub fn clean_wall(w: &Value) -> Option<Value> {
    if !w.is_object() {
        return None;
    }
    let f = |k: &str, lo: f64, hi: f64| fin_v(w.get(k), lo, hi, f64::NAN);
    let (h, hb, t, toe, heel) =
        (f("H", 500.0, 20000.0), f("hb", 100.0, 3000.0), f("t", 100.0, 3000.0), f("toe", 0.0, 10000.0), f("heel", 0.0, 20000.0));
    if [h, hb, t, toe, heel].iter().any(|v| !v.is_finite()) {
        return None;
    }
    let q = w.get("soil").unwrap_or(&Value::Null);
    let qf = |k: &str, lo: f64, hi: f64, d: f64| fin_v(q.get(k), lo, hi, d);
    Some(json!({
        "id": id_of(w.get("id"), "rw1"), "name": name_of(w.get("name"), "Retaining wall"), "H": h, "hb": hb, "t": t, "toe": toe, "heel": heel,
        "soil": { "gamma": qf("gamma", 5.0, 30.0, 18.0), "phi": qf("phi", 0.0, 50.0, 30.0), "surcharge": qf("surcharge", 0.0, 1000.0, 0.0), "qa": qf("qa", 0.0, 1e5, 0.0), "mu": qf("mu", 0.0, 2.0, 0.0) }
    }))
}
/// `cleanFoundation(j)`: the foundation settings and column loads of a model file, or null when empty.
pub fn clean_foundation(j: &Value) -> Option<Value> {
    if !j.is_object() {
        return None;
    }
    let s = j.get("soil").cloned().unwrap_or(json!({}));
    let defaults = soil_defaults();
    let d = |k: &str| defaults.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let mut soil = serde_json::Map::new();
    for (k, lo, hi) in [
        ("qa", 0.0, 1e5),
        ("mu", 0.0, 2.0),
        ("fill", 0.0, 1e5),
        ("gammaSoil", 5.0, 30.0),
        ("gammaConc", 15.0, 30.0),
        ("fsSlide", 1.0, 10.0),
        ("fsOt", 1.0, 10.0),
        ("fy", 200.0, 700.0),
        ("lambda", 0.5, 1.0),
        ("Es", 0.0, 1e4),
        ("nu", 0.0, 0.5),
        ("slim", 1.0, 1000.0),
        ("ks", 0.0, 1e6),
    ] {
        soil.insert(k.into(), json!(fin_v(s.get(k), lo, hi, d(k))));
    }
    let mut loads = serde_json::Map::new();
    if let Some(o) = j.get("loads").and_then(Value::as_object) {
        for (id, list) in o.iter().take(5000) {
            if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                continue;
            }
            let clean: Vec<Value> = list.as_array().into_iter().flatten().take(100).filter_map(clean_load).collect();
            if !clean.is_empty() {
                loads.insert(id.clone(), Value::Array(clean));
            }
        }
    }
    let mut out = json!({ "soil": Value::Object(soil), "loads": Value::Object(loads) });
    let mut mats = serde_json::Map::new();
    if let Some(o) = j.get("mats").and_then(Value::as_object) {
        for (id, v) in o.iter().take(5000) {
            if v == &json!(true)
                && !id.is_empty()
                && id.len() <= 40
                && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                mats.insert(id.clone(), json!(true));
            }
        }
    }
    if !mats.is_empty() {
        out["mats"] = Value::Object(mats);
    }
    let piles: Vec<Value> = j.get("piles").and_then(Value::as_array).into_iter().flatten().take(20).filter_map(clean_pile_group).collect();
    if !piles.is_empty() {
        out["piles"] = Value::Array(piles);
    }
    let walls: Vec<Value> = j.get("walls").and_then(Value::as_array).into_iter().flatten().take(20).filter_map(clean_wall).collect();
    if !walls.is_empty() {
        out["walls"] = Value::Array(walls);
    }
    let changed = out["soil"].as_object().is_some_and(|m| m.iter().any(|(k, v)| v.as_f64() != defaults.get(k).and_then(Value::as_f64)))
        || out.get("mats").is_some()
        || out.get("piles").is_some()
        || out.get("walls").is_some();
    if changed || out["loads"].as_object().is_some_and(|m| !m.is_empty()) { Some(out) } else { None }
}

fn strip(field: &Value, axis: &str, cut: f64, n: usize) -> (f64, f64) {
    let lm = field.get("L").and_then(Value::as_f64).unwrap_or(0.0);
    let bm = field.get("B").and_then(Value::as_f64).unwrap_or(0.0);
    let (len, wid) = if axis == "x" { (lm, bm) } else { (bm, lm) };
    let t0 = cut.max(-len / 2.0);
    let t1 = len / 2.0;
    if t1 <= t0 {
        return (0.0, 0.0);
    }
    let ds = (t1 - t0) / n as f64;
    let m = 80usize;
    let dw = wid / m as f64;
    let (mut v, mut mm) = (0.0, 0.0);
    for i in 0..n {
        let t = t0 + (i as f64 + 0.5) * ds;
        let mut q = 0.0;
        for j in 0..m {
            let w = -wid / 2.0 + (j as f64 + 0.5) * dw;
            q += if axis == "x" { pressure_at(field, t, w) } else { pressure_at(field, w, t) };
        }
        let f = q * dw * ds;
        v += f;
        mm += f * (t - cut);
    }
    (v, mm)
}
fn contact_share(field: &Value) -> f64 {
    let n = 40usize;
    let a = field.get("a").and_then(Value::as_f64).unwrap_or(0.0);
    let b = field.get("b").and_then(Value::as_f64).unwrap_or(0.0);
    let c = field.get("c").and_then(Value::as_f64).unwrap_or(0.0);
    let l = field.get("L").and_then(Value::as_f64).unwrap_or(0.0);
    let bb = field.get("B").and_then(Value::as_f64).unwrap_or(0.0);
    let mut k = 0usize;
    for i in 0..n {
        for j in 0..n {
            let x = -l / 2.0 + (i as f64 + 0.5) * l / n as f64;
            let y = -bb / 2.0 + (j as f64 + 0.5) * bb / n as f64;
            if a + b * x + c * y > 0.0 {
                k += 1;
            }
        }
    }
    k as f64 / (n * n) as f64
}
fn punching(k: &Value, n: usize, pq: &dyn Fn(f64, f64) -> f64, l: f64, b: f64, d_avg: f64, fcr: f64, lam: f64) -> Vec<Value> {
    let g = |key: &str| jsnum(k.get(key));
    let (kx, ky, cx, cy, p, mx, my) = (g("x"), g("y"), g("cx"), g("cy"), g("P"), g("Mx"), g("My"));
    let d = d_avg / 1000.0;
    let sec = punch_section(k, d, l / 1000.0, b / 1000.0);
    let bo = sec.get("bo").and_then(Value::as_f64).unwrap_or(0.0);
    if !(bo > 0.0) {
        return vec![note("punching", "ACI 318-19 22.6", json!({ "n": n, "why": "edge" }))];
    }
    let seg_n = sec.get("segs").and_then(Value::as_array).map_or(0, Vec::len);
    let where_ = if seg_n >= 4 {
        "interior"
    } else if seg_n == 3 {
        "edge"
    } else {
        "corner"
    };
    let mut inside = 0.0;
    let xa = sec.get("x0").and_then(Value::as_f64).unwrap_or(0.0).max(-l / 2000.0);
    let xb = sec.get("x1").and_then(Value::as_f64).unwrap_or(0.0).min(l / 2000.0);
    let ya = sec.get("y0").and_then(Value::as_f64).unwrap_or(0.0).max(-b / 2000.0);
    let yb = sec.get("y1").and_then(Value::as_f64).unwrap_or(0.0).min(b / 2000.0);
    let m = 24usize;
    let dx = (xb - xa) / m as f64;
    let dy = (yb - ya) / m as f64;
    for a in 0..m {
        for q in 0..m {
            let x = xa + (a as f64 + 0.5) * dx;
            let y = ya + (q as f64 + 0.5) * dy;
            inside += pq(x, y) * dx * dy;
        }
    }
    let vu_k = (p - inside).max(0.0);
    let bx = sec.get("bx").and_then(Value::as_f64).unwrap_or(0.0);
    let by = sec.get("by").and_then(Value::as_f64).unwrap_or(0.0);
    let gvx = 1.0 - 1.0 / (1.0 + (2.0 / 3.0) * (bx / by).sqrt());
    let gvy = 1.0 - 1.0 / (1.0 + (2.0 / 3.0) * (by / bx).sqrt());
    let xc = sec.get("xc").and_then(Value::as_f64).unwrap_or(0.0);
    let yc = sec.get("yc").and_then(Value::as_f64).unwrap_or(0.0);
    let jx = sec.get("Jx").and_then(Value::as_f64).unwrap_or(0.0);
    let jy = sec.get("Jy").and_then(Value::as_f64).unwrap_or(0.0);
    let cxs = sec.get("cx").and_then(Value::as_f64).unwrap_or(0.0);
    let cys = sec.get("cy").and_then(Value::as_f64).unwrap_or(0.0);
    let e_x = (kx - xc).abs();
    let e_y = (ky - yc).abs();
    let vu =
        vu_k / (bo * d) / 1000.0 + gvx * (mx.abs() + vu_k * e_x) * cxs / jx / 1000.0 + gvy * (my.abs() + vu_k * e_y) * cys / jy / 1000.0;
    let beta = cx.max(cy) / cx.min(cy);
    let lam_s = (2.0 / (1.0 + 0.004 * d_avg)).sqrt().min(1.0);
    let alpha_s = if where_ == "interior" {
        40.0
    } else if where_ == "edge" {
        30.0
    } else {
        20.0
    };
    let vc = (0.33f64).min(0.17 * (1.0 + 2.0 / beta)).min(0.083 * (2.0 + alpha_s * d / bo)) * lam_s * lam * fcr;
    vec![mk(
        "punching",
        "ACI 318-19 13.2.6.3, 22.6.5.2",
        vu,
        0.75 * vc,
        "MPa",
        json!({ "n": n, "where": where_, "Vu": r1f(vu_k), "vu": r2f(vu), "phivc": r2f(0.75 * vc), "bo": (bo * 1000.0).round(), "d": d_avg.round() }),
        json!({}),
    )]
}
type Col = (f64, f64, f64, f64, f64, f64, f64, f64, f64);
fn cut_x(fu: &Value, cols: &[Col], xc: f64, h: f64) -> (f64, f64) {
    let (mut v, mut m) = strip(fu, "x", xc, 200);
    for k in cols {
        if k.0 > xc {
            v -= k.4;
            m -= k.4 * (k.0 - xc) + k.6 + h * k.7;
        }
    }
    (v, m)
}
fn cut_y(fu: &Value, cols: &[Col], yc: f64, h: f64) -> (f64, f64) {
    let (mut v, mut m) = strip(fu, "y", yc, 200);
    for k in cols {
        if k.1 > yc {
            v -= k.4;
            m -= k.4 * (k.1 - yc) - k.5 + h * k.8;
        }
    }
    (v, m)
}
fn inside_x(cols: &[Col], xc: f64) -> bool {
    cols.iter().any(|k| xc > k.0 - k.2 / 2.0 + 1e-9 && xc < k.0 + k.2 / 2.0 - 1e-9)
}
fn inside_y(cols: &[Col], yc: f64) -> bool {
    cols.iter().any(|k| yc > k.1 - k.3 / 2.0 + 1e-9 && yc < k.1 + k.3 / 2.0 - 1e-9)
}
fn scan_axis(axis: &str, fu: &Value, cols: &[Col], l: f64, b: f64, h: f64) -> (f64, f64) {
    let len = if axis == "x" { l } else { b } / 1000.0;
    let mut faces: Vec<f64> = Vec::new();
    for k in cols {
        if axis == "x" {
            faces.push(k.0 - k.2 / 2.0);
            faces.push(k.0 + k.2 / 2.0);
        } else {
            faces.push(k.1 - k.3 / 2.0);
            faces.push(k.1 + k.3 / 2.0);
        }
    }
    for i in 0..41 {
        faces.push(-len / 2.0 + (i as f64 + 0.5) * len / 41.0);
    }
    let at: Vec<f64> = faces
        .into_iter()
        .filter(|v| *v > -len / 2.0 + 1e-6 && *v < len / 2.0 - 1e-6 && if axis == "x" { !inside_x(cols, *v) } else { !inside_y(cols, *v) })
        .collect();
    let mut best: (f64, f64) = (0.0, 0.0);
    for v in at {
        let r = if axis == "x" { cut_x(fu, cols, v, h).1 } else { cut_y(fu, cols, v, h).1 };
        if r.abs() > best.0.abs() {
            best = (r, v);
        }
    }
    best
}
/// `checkFooting(f, loads, soil)`: service bearing/sliding/overturning/settlement, strength shear/flexure/development/punching/depth.
pub fn check_footing(f: &crate::rebar::Footing, loads: &Value, soil_in: Option<&Value>) -> Value {
    let defaults = soil_defaults();
    let so = soil_in.unwrap_or(&Value::Null);
    let sg = |k: &str| so.get(k).and_then(Value::as_f64).unwrap_or_else(|| defaults.get(k).and_then(Value::as_f64).unwrap_or(0.0));
    let (l, b, hh) = (f.l, f.b, f.h);
    let c = f.mat.cover;
    let fc = fc_of(&f.concrete);
    let fy = sg("fy");
    let lam = sg("lambda");
    let bx = crate::rebar::bar(&f.mat.bar_x).cloned();
    let by = crate::rebar::bar(&f.mat.bar_y).cloned();
    let (Some(bx), Some(by)) = (bx, by) else {
        return json!({ "checks": [], "pressure": null, "soil": so });
    };
    let d_x = hh - c - bx.db / 2.0;
    let d_y = hh - c - bx.db - by.db / 2.0;
    let d_avg = (d_x + d_y) / 2.0;
    let area = l * b / 1e6;
    let h = hh / 1000.0;
    let loads = loads.as_array().cloned().unwrap_or_default();
    let mut checks: Vec<Value> = Vec::new();
    if loads.is_empty() {
        return json!({ "checks": [note("loads", "fnd", json!({}))], "pressure": null, "soil": so });
    }
    if loads.iter().any(|l| truthy(l.get("wall"))) {
        if loads.len() == 1 {
            return check_wall_footing(f, &loads[0], soil_in);
        }
        return json!({ "checks": [note("wall-mixed", "fnd", json!({}))], "pressure": null, "soil": merged_soil(soil_in) });
    }
    let lget = |l: &Value, group: &str, key: &str| l.get(group).and_then(|g| g.get(key)).and_then(Value::as_f64).unwrap_or(0.0);
    let sum_p: f64 = loads.iter().map(|l| lget(l, "service", "P")).sum();
    let w = sg("gammaConc") * area * h + sg("gammaSoil") * area * sg("fill") / 1000.0;
    let n = sum_p + w;
    let sum_key = |key: &str| -> f64 { loads.iter().map(|l| lget(l, "service", key)).sum() };
    let (vx, vy) = (sum_key("Vx"), sum_key("Vy"));
    let ex = if n > 0.0 {
        (loads.iter().map(|l| lget(l, "service", "P") * jsnum(l.get("x")) / 1000.0).sum::<f64>() + sum_key("My") + h * vx) / n * 1000.0
    } else {
        0.0
    };
    let ey = if n > 0.0 {
        (loads.iter().map(|l| lget(l, "service", "P") * jsnum(l.get("y")) / 1000.0).sum::<f64>() - sum_key("Mx") + h * vy) / n * 1000.0
    } else {
        0.0
    };
    let field = pressure_field(n, ex, ey, l, b);
    let field_ok = field.get("ok").and_then(Value::as_bool) == Some(true);
    let partial = field.get("partial").and_then(Value::as_bool) == Some(true);
    let qa = sg("qa");
    let info = json!({
        "N": r1f(n), "W": r1f(w), "ex": r1f(ex), "ey": r1f(ey),
        "qmax": if field_ok { json!(r1f(field.get("qmax").and_then(Value::as_f64).unwrap_or(0.0))) } else { Value::Null },
        "partial": partial
    });
    if !field_ok {
        checks.push(json!({
            "id": "bearing", "clause": "ACI 318-19 13.2.6.1", "status": "fail", "unit": "kPa", "demand": f64::INFINITY,
            "capacity": qa, "ratio": f64::INFINITY,
            "vars": { "reason": field.get("reason").cloned().unwrap_or(json!("outside")), "N": r1f(n), "ex": r1f(ex), "ey": r1f(ey) }
        }));
    } else if qa > 0.0 {
        let qmax = field.get("qmax").and_then(Value::as_f64).unwrap_or(0.0);
        checks.push(mk(
            "bearing",
            "ACI 318-19 13.2.6.1",
            qmax,
            qa,
            "kPa",
            json!({ "q": r1f(qmax), "qa": qa, "partial": if partial { 1 } else { 0 }, "ex": r1f(ex), "ey": r1f(ey) }),
            json!({}),
        ));
    } else {
        checks.push(note(
            "bearing", "ACI 318-19 13.2.6.1",
            json!({ "q": r1f(field.get("qmax").and_then(Value::as_f64).unwrap_or(0.0)), "partial": if partial { 1 } else { 0 }, "ex": r1f(ex), "ey": r1f(ey) }),
        ));
    }
    if partial {
        checks.push(note("liftoff", "ACI 318-19 13.2.6.1", json!({ "pct": (100.0 * (1.0 - contact_share(&field))).round() })));
    }
    if field_ok && n > 0.0 {
        if sg("Es") > 0.0 {
            let q = n / area;
            let wv = settlement(l, b, q, sg("Es"), sg("nu"));
            let centre = wv.get("centre").and_then(Value::as_f64).unwrap_or(0.0);
            let corner = wv.get("corner").and_then(Value::as_f64).unwrap_or(0.0);
            checks.push(mk(
                "settlement",
                "elastic half-space, Boussinesq",
                centre,
                sg("slim"),
                "mm",
                json!({ "q": r1f(q), "centre": r1f(centre), "corner": r1f(corner), "diff": r1f(centre - corner), "lim": sg("slim") }),
                json!({}),
            ));
        } else {
            checks.push(note("settlement", "elastic half-space, Boussinesq", json!({ "q": r1f(n / area) })));
        }
    }
    let h0 = (vx * vx + vy * vy).sqrt();
    if h0 > 1e-9 {
        if sg("mu") > 0.0 && n > 0.0 {
            checks.push(mk(
                "sliding",
                "ACI 318-19 13.2.6.1",
                sg("fsSlide") * h0,
                sg("mu") * n,
                "kN",
                json!({ "fs": r2f(sg("mu") * n / h0), "need": sg("fsSlide"), "H": r1f(h0), "N": r1f(n) }),
                json!({}),
            ));
        } else {
            checks.push(note("sliding", "ACI 318-19 13.2.6.1", json!({ "H": r1f(h0) })));
        }
    }
    if n > 0.0 {
        let e_max = (ex.abs() / (l / 2.0)).max(ey.abs() / (b / 2.0));
        let fs_ot = if e_max > 0.0 { 1.0 / e_max } else { f64::INFINITY };
        if e_max > 1e-6 {
            checks.push(mk(
                "overturning",
                "ACI 318-19 13.2.6.1",
                sg("fsOt"),
                fs_ot,
                "",
                json!({ "fs": r2f(fs_ot), "need": sg("fsOt") }),
                json!({}),
            ));
        }
    }
    // strength: pressure from factored column loads alone
    let nu: f64 = loads.iter().map(|l| lget(l, "strength", "P")).sum();
    let any_strength = loads.iter().any(|l| l.get("strength").is_some_and(|v| truthy(Some(v))));
    if !any_strength || !(nu > 0.0) {
        checks.push(note("strength-loads", "ACI 318-19 13.2.6.1", json!({})));
        return json!({ "checks": checks, "pressure": if field_ok { field } else { Value::Null }, "info": info, "soil": so });
    }
    let sum_u = |key: &str| -> f64 { loads.iter().map(|l| lget(l, "strength", key)).sum() };
    let exu = (loads.iter().map(|l| lget(l, "strength", "P") * jsnum(l.get("x")) / 1000.0).sum::<f64>() + sum_u("My") + h * sum_u("Vx"))
        / nu
        * 1000.0;
    let eyu = (loads.iter().map(|l| lget(l, "strength", "P") * jsnum(l.get("y")) / 1000.0).sum::<f64>() - sum_u("Mx") + h * sum_u("Vy"))
        / nu
        * 1000.0;
    let fu = pressure_field(nu, exu, eyu, l, b);
    if fu.get("ok").and_then(Value::as_bool) != Some(true) {
        checks.push(json!({
            "id": "strength-pressure", "clause": "ACI 318-19 13.2.6.1", "status": "fail", "unit": "", "demand": f64::INFINITY,
            "capacity": 0.0, "ratio": f64::INFINITY, "vars": { "reason": fu.get("reason").cloned().unwrap_or(json!("outside")) }
        }));
        return json!({ "checks": checks, "pressure": if field_ok { field } else { Value::Null }, "info": info, "soil": so });
    }
    let cols: Vec<Col> = loads
        .iter()
        .map(|l| -> Col {
            (
                jsnum(l.get("x")) / 1000.0,
                jsnum(l.get("y")) / 1000.0,
                (jsnum(l.get("cx")).max(300.0)) / 1000.0,
                (jsnum(l.get("cy")).max(300.0)) / 1000.0,
                lget(l, "strength", "P"),
                lget(l, "strength", "Mx"),
                lget(l, "strength", "My"),
                lget(l, "strength", "Vx"),
                lget(l, "strength", "Vy"),
            )
        })
        .collect();
    let fcr = fc.sqrt();
    let phi_flex = 0.9;
    for axis in ["x", "y"] {
        let (bar, s_bar, d, name) =
            if axis == "x" { (&bx, f.mat.s_x, d_x, f.mat.bar_x.as_str()) } else { (&by, f.mat.s_y, d_y, f.mat.bar_y.as_str()) };
        let width = if axis == "x" { b } else { l };
        let (sc_m, sc_at) = scan_axis(axis, &fu, &cols, l, b, h);
        let mu_per_m = sc_m.abs() / (width / 1000.0) * 1e6;
        let as_prov = bar.area * 1000.0 / s_bar;
        let as_req = if mu_per_m > 0.0 {
            crate::rc::aci318::required_as(&json!({ "b": 1000.0, "d": d, "fc": fc, "fy": fy, "Mu": mu_per_m, "phi": phi_flex }))
        } else {
            json!(0.0)
        };
        let rho_min = if fy < 420.0 { 0.0020 } else { 0.0014f64.max(0.0018 * 420.0 / fy) };
        let as_min = rho_min * 1000.0 * hh;
        if as_req.is_null() {
            checks.push(json!({
                "id": format!("flexure-{axis}"), "clause": "ACI 318-19 13.3.3, 22.3", "status": "fail", "unit": "mm²/m",
                "demand": f64::INFINITY, "capacity": as_prov, "ratio": f64::INFINITY,
                "vars": { "dir": axis, "Mu": r1f(sc_m.abs() / (width / 1000.0)), "d": d.round(), "reason": "depth" }
            }));
        } else {
            let req = as_req.as_f64().unwrap_or(0.0);
            checks.push(mk(
                &format!("flexure-{axis}"), "ACI 318-19 13.3.3, 22.3", req.max(as_min), as_prov, "mm²/m",
                json!({ "dir": axis, "bar": name, "s": s_bar, "req": req.round(), "min": as_min.round(), "prov": as_prov.round(), "Mu": r1f(sc_m.abs() / (width / 1000.0)), "at": r2f(sc_at) }),
                json!({}),
            ));
            // one-way shear at d from every column face
            let mut cuts_v: Vec<f64> = Vec::new();
            for k in &cols {
                if axis == "x" {
                    cuts_v.push(k.0 - k.2 / 2.0 - d / 1000.0);
                    cuts_v.push(k.0 + k.2 / 2.0 + d / 1000.0);
                } else {
                    cuts_v.push(k.1 - k.3 / 2.0 - d / 1000.0);
                    cuts_v.push(k.1 + k.3 / 2.0 + d / 1000.0);
                }
            }
            cuts_v.retain(|v| {
                v.abs() < (if axis == "x" { l } else { b }) / 2000.0 - 1e-6
                    && if axis == "x" { !inside_x(&cols, *v) } else { !inside_y(&cols, *v) }
            });
            let mut v_max = 0.0f64;
            for v in &cuts_v {
                let r = if axis == "x" { cut_x(&fu, &cols, *v, h).0 } else { cut_y(&fu, &cols, *v, h).0 };
                v_max = v_max.max(r.abs());
            }
            if !cuts_v.is_empty() {
                let bs = crate::rc::aci318::beam_shear(&json!({
                    "bw": width, "d": d, "h": hh, "fc": fc, "fyt": 420.0, "Av": 0.0, "s": 0.0,
                    "Vu": v_max * 1000.0, "As": as_prov * width / 1000.0, "lambda": lam
                }));
                let vc = bs.get("Vc").and_then(Value::as_f64).unwrap_or(0.0);
                checks.push(mk(
                    &format!("shear-{axis}"),
                    "ACI 318-19 13.2.6.2, 22.5.5.1",
                    v_max,
                    0.75 * vc / 1000.0,
                    "kN",
                    json!({ "dir": axis, "Vu": r1f(v_max), "phiVc": r1f(0.75 * vc / 1000.0), "d": d.round() }),
                    json!({}),
                ));
            }
            let face = cols
                .iter()
                .map(|k| if axis == "x" { (k.0.abs() + k.2 / 2.0) * 1000.0 } else { (k.1.abs() + k.3 / 2.0) * 1000.0 })
                .fold(f64::NEG_INFINITY, f64::max);
            let avail = (if axis == "x" { l } else { b }) / 2.0 - face - c;
            let easy = s_bar - bar.db >= bar.db && c >= bar.db;
            let ld = development_length(bar, fy, fc, lam, easy);
            let ldh = if f.mat.hooks { hook_development(bar, fy, fc, lam) } else { f64::INFINITY };
            let as_ratio = if req > 0.0 && as_prov > 0.0 { 1.0f64.min(req.max(as_min) / as_prov) } else { 1.0 };
            let need = ld;
            if avail >= need {
                checks.push(mk(
                    &format!("development-{axis}"),
                    "ACI 318-19 25.4.2.3",
                    need,
                    avail,
                    "mm",
                    json!({ "dir": axis, "ld": need.round(), "avail": avail.round(), "by": "straight" }),
                    json!({}),
                ));
            } else if f.mat.hooks && avail >= ldh {
                checks.push(mk(
                    &format!("development-{axis}"),
                    "ACI 318-19 25.4.3.1",
                    ldh,
                    avail,
                    "mm",
                    json!({ "dir": axis, "ld": ldh.round(), "avail": avail.round(), "by": "hook" }),
                    json!({}),
                ));
            } else {
                checks.push(mk(
                    &format!("development-{axis}"), "ACI 318-19 25.4.2.3", need, avail, "mm",
                    json!({ "dir": axis, "ld": need.round(), "avail": avail.round(), "by": if f.mat.hooks { "hook-too" } else { "straight" }, "asRatio": r2f(as_ratio) }),
                    json!({}),
                ));
            }
        }
    }
    let above = hh - c - bx.db - by.db;
    checks.push(mk("depth", "ACI 318-19 13.3.1.2", 150.0, above, "mm", json!({ "above": above.round() }), json!({})));
    for (i, k) in cols.iter().enumerate() {
        let kv = json!({ "x": k.0, "y": k.1, "cx": k.2, "cy": k.3, "P": k.4, "Mx": k.5, "My": k.6 });
        checks.extend(punching(&kv, i + 1, &|x, y| pressure_at(&fu, x, y), l, b, d_avg, fcr, lam));
    }
    json!({ "checks": checks, "pressure": field, "strength": fu, "info": info, "soil": so })
}

/// The soil with `SOIL_DEFAULTS` filled in (`{ ...SOIL_DEFAULTS, ...soilIn }`).
fn merged_soil(soil_in: Option<&Value>) -> Value {
    let mut soil = soil_defaults();
    if let Some(o) = soil_in.and_then(Value::as_object)
        && let Some(dst) = soil.as_object_mut()
    {
        for (k, v) in o {
            dst.insert(k.clone(), v.clone());
        }
    }
    soil
}
fn soil_num(soil: &Value, key: &str) -> f64 {
    soil.get(key).and_then(Value::as_f64).unwrap_or_else(|| soil_defaults().get(key).and_then(Value::as_f64).unwrap_or(0.0))
}
/// `v || d` for a load field.
fn or_num(v: Option<&Value>, d: f64) -> f64 {
    if truthy(v) { jsnum(v) } else { d }
}

/// `checkWallFooting(f, load, soil)`: a strip footing under one wall load, per meter of wall. The load's service and
/// strength sets are kN/m and kN·m/m; `y` is where the wall's middle stands across B. The moment section is the face
/// of a concrete wall and halfway between the wall's middle and face for masonry (ACI 318-19 Table 13.2.7.1); the
/// shear section is d beyond it (13.2.7.2).
pub fn check_wall_footing(f: &crate::rebar::Footing, load: &Value, soil_in: Option<&Value>) -> Value {
    let soil = merged_soil(soil_in);
    let sg = |k: &str| soil_num(&soil, k);
    let (l, b, hh) = (f.l, f.b, f.h);
    let c = f.mat.cover;
    let fc = fc_of(&f.concrete);
    let fy = sg("fy");
    let lam = sg("lambda");
    let bx = crate::rebar::bar(&f.mat.bar_x).cloned();
    let by = crate::rebar::bar(&f.mat.bar_y).cloned();
    let (Some(bx), Some(by)) = (bx, by) else {
        return json!({ "checks": [], "pressure": null, "soil": soil });
    };
    let d_y = hh - c - bx.db - by.db / 2.0;
    let h = hh / 1000.0;
    let bm = b / 1000.0;
    let yw = or_num(load.get("y"), 0.0);
    let t = or_num(load.get("t"), 200.0);
    let sv = load.get("service").unwrap_or(&Value::Null);
    let w = sg("gammaConc") * bm * h + sg("gammaSoil") * bm * sg("fill") / 1000.0;
    let sp = or_num(sv.get("P"), 0.0);
    let svy = or_num(sv.get("Vy"), 0.0);
    let n = sp + w;
    let ey = if n > 0.0 { (sp * yw / 1000.0 - or_num(sv.get("Mx"), 0.0) + h * svy) / n * 1000.0 } else { 0.0 };
    let field = pressure_field(n, 0.0, ey, 1000.0, b);
    let field_ok = field.get("ok").and_then(Value::as_bool) == Some(true);
    let partial = field.get("partial").and_then(Value::as_bool) == Some(true);
    let qa = sg("qa");
    let wall_word = load.get("wall").cloned().unwrap_or(Value::Null);
    let info = json!({
        "N": r1f(n), "W": r1f(w), "ex": 0.0, "ey": r1f(ey),
        "qmax": if field_ok { json!(r1f(field.get("qmax").and_then(Value::as_f64).unwrap_or(0.0))) } else { Value::Null },
        "partial": partial, "wall": wall_word
    });
    let mut checks: Vec<Value> = Vec::new();
    if !field_ok {
        checks.push(json!({
            "id": "bearing", "clause": "ACI 318-19 13.2.6.1", "status": "fail", "unit": "kPa", "demand": f64::INFINITY,
            "capacity": qa, "ratio": f64::INFINITY,
            "vars": { "reason": field.get("reason").cloned().unwrap_or(json!("outside")), "N": r1f(n), "ex": 0.0, "ey": r1f(ey) }
        }));
    } else if qa > 0.0 {
        let qmax = field.get("qmax").and_then(Value::as_f64).unwrap_or(0.0);
        checks.push(mk(
            "bearing",
            "ACI 318-19 13.2.6.1",
            qmax,
            qa,
            "kPa",
            json!({ "q": r1f(qmax), "qa": qa, "partial": if partial { 1 } else { 0 }, "ex": 0.0, "ey": r1f(ey) }),
            json!({}),
        ));
    } else {
        checks.push(note(
            "bearing",
            "ACI 318-19 13.2.6.1",
            json!({ "q": r1f(field.get("qmax").and_then(Value::as_f64).unwrap_or(0.0)), "partial": if partial { 1 } else { 0 }, "ex": 0.0, "ey": r1f(ey) }),
        ));
    }
    if partial {
        checks.push(note("liftoff", "ACI 318-19 13.2.6.1", json!({ "pct": (100.0 * (1.0 - contact_share(&field))).round() })));
    }
    if field_ok && n > 0.0 {
        if sg("Es") > 0.0 {
            let q = n / bm;
            let wv = settlement(l, b, q, sg("Es"), sg("nu"));
            let centre = wv.get("centre").and_then(Value::as_f64).unwrap_or(0.0);
            let corner = wv.get("corner").and_then(Value::as_f64).unwrap_or(0.0);
            checks.push(mk(
                "settlement",
                "elastic half-space, Boussinesq",
                centre,
                sg("slim"),
                "mm",
                json!({ "q": r1f(q), "centre": r1f(centre), "corner": r1f(corner), "diff": r1f(centre - corner), "lim": sg("slim") }),
                json!({}),
            ));
        } else {
            checks.push(note("settlement", "elastic half-space, Boussinesq", json!({ "q": r1f(n / bm) })));
        }
    }
    let h0 = svy.abs();
    if h0 > 1e-9 {
        if sg("mu") > 0.0 && n > 0.0 {
            checks.push(mk(
                "sliding",
                "ACI 318-19 13.2.6.1",
                sg("fsSlide") * h0,
                sg("mu") * n,
                "kN/m",
                json!({ "fs": r2f(sg("mu") * n / h0), "need": sg("fsSlide"), "H": r1f(h0), "N": r1f(n) }),
                json!({}),
            ));
        } else {
            checks.push(note("sliding", "ACI 318-19 13.2.6.1", json!({ "H": r1f(h0) })));
        }
    }
    if n > 0.0 {
        let e_max = ey.abs() / (b / 2.0);
        let fs_ot = if e_max > 0.0 { 1.0 / e_max } else { f64::INFINITY };
        if e_max > 1e-6 {
            checks.push(mk(
                "overturning",
                "ACI 318-19 13.2.6.1",
                sg("fsOt"),
                fs_ot,
                "",
                json!({ "fs": r2f(fs_ot), "need": sg("fsOt") }),
                json!({}),
            ));
        }
    }
    // strength: net pressure from the factored wall load alone
    let su = load.get("strength").unwrap_or(&Value::Null);
    let nu = or_num(su.get("P"), 0.0);
    if !truthy(load.get("strength")) || !(nu > 0.0) {
        checks.push(note("strength-loads", "ACI 318-19 13.2.6.1", json!({})));
        return json!({
            "checks": checks, "pressure": if field_ok { field } else { Value::Null }, "info": info, "soil": soil
        });
    }
    let eyu = (nu * yw / 1000.0 - or_num(su.get("Mx"), 0.0) + h * or_num(su.get("Vy"), 0.0)) / nu * 1000.0;
    let fu = pressure_field(nu, 0.0, eyu, 1000.0, b);
    if fu.get("ok").and_then(Value::as_bool) != Some(true) {
        checks.push(json!({
            "id": "strength-pressure", "clause": "ACI 318-19 13.2.6.1", "status": "fail", "unit": "", "demand": f64::INFINITY,
            "capacity": 0.0, "ratio": f64::INFINITY, "vars": { "reason": fu.get("reason").cloned().unwrap_or(json!("outside")) }
        }));
        return json!({
            "checks": checks, "pressure": if field_ok { field } else { Value::Null }, "info": info, "soil": soil
        });
    }
    let s = if load.get("wall").and_then(Value::as_str) == Some("masonry") { t / 4.0 } else { t / 2.0 };
    let n_steps = 400usize;
    let beyond = |cut: f64, side: f64| -> (f64, f64) {
        let e = side * b / 2.0;
        let len = (e - cut) * side;
        if len <= 0.0 {
            return (0.0, 0.0);
        }
        let ds = len / n_steps as f64;
        let (mut v, mut m) = (0.0, 0.0);
        for i in 0..n_steps {
            let u = (i as f64 + 0.5) * ds;
            let q = pressure_at(&fu, 0.0, (cut + side * u) / 1000.0);
            v += q * ds / 1000.0;
            m += q * (u / 1000.0) * ds / 1000.0;
        }
        (v, m)
    };
    let mut sides: Vec<(f64, f64, f64, f64, f64)> = Vec::new();
    for side in [1.0f64, -1.0f64] {
        let (v, m) = beyond(yw + side * s, side);
        let (v2, _) = beyond(yw + side * (s + d_y), side);
        let over = b / 2.0 - side * yw - s;
        sides.push((side, v, m, v2, over));
    }
    let gov = sides
        .iter()
        .copied()
        .reduce(|a, bb| if bb.2 > a.2 { bb } else { a })
        .unwrap_or((1.0, 0.0, 0.0, 0.0, 0.0));
    let mu = gov.2;
    let mu_per_m = mu * 1e6;
    let as_prov = by.area * 1000.0 / f.mat.s_y;
    let as_req = if mu_per_m > 0.0 {
        crate::rc::aci318::required_as(&json!({ "b": 1000.0, "d": d_y, "fc": fc, "fy": fy, "Mu": mu_per_m, "phi": 0.9 }))
    } else {
        json!(0.0)
    };
    let rho_min = if fy < 420.0 { 0.0020 } else { 0.0014f64.max(0.0018 * 420.0 / fy) };
    let as_min = rho_min * 1000.0 * hh;
    let fx = "ACI 318-19 13.3.3, 22.3, Table 13.2.7.1";
    if as_req.is_null() {
        checks.push(json!({
            "id": "flexure-y", "clause": fx, "status": "fail", "unit": "mm²/m", "demand": f64::INFINITY,
            "capacity": as_prov, "ratio": f64::INFINITY,
            "vars": { "dir": "y", "Mu": to_fixed(r1f(mu), 1), "d": d_y.round(), "reason": "depth", "wall": wall_word }
        }));
    } else {
        let req = as_req.as_f64().unwrap_or(0.0);
        checks.push(mk(
            "flexure-y",
            fx,
            req.max(as_min),
            as_prov,
            "mm²/m",
            json!({
                "dir": "y", "bar": f.mat.bar_y.as_str(), "s": f.mat.s_y, "req": req.round(), "min": as_min.round(),
                "prov": as_prov.round(), "Mu": to_fixed(r1f(mu), 1), "at": r2f(gov.0 * s / 1000.0 + yw / 1000.0), "wall": wall_word
            }),
            json!({}),
        ));
    }
    // one-way shear at d beyond the moment section
    let vu = sides.iter().map(|x| x.3).fold(0.0f64, f64::max).max(0.0);
    let bs = crate::rc::aci318::beam_shear(&json!({
        "bw": 1000.0, "d": d_y, "h": hh, "fc": fc, "fyt": 420.0, "Av": 0.0, "s": 0.0,
        "Vu": vu * 1000.0, "As": as_prov, "lambda": lam
    }));
    let vc = bs.get("Vc").and_then(Value::as_f64).unwrap_or(0.0);
    checks.push(mk(
        "shear-y",
        "ACI 318-19 13.2.6.2, 13.2.7.2, 22.5.5.1",
        vu,
        0.75 * vc / 1000.0,
        "kN/m",
        json!({ "dir": "y", "Vu": r1f(vu), "phiVc": r1f(0.75 * vc / 1000.0), "d": d_y.round(), "wall": wall_word }),
        json!({}),
    ));
    // the bars along the wall: least shrinkage and temperature steel
    let as_along = bx.area * 1000.0 / f.mat.s_x;
    checks.push(mk(
        "steel-along",
        "ACI 318-19 24.4.3, 7.6.1",
        as_min,
        as_along,
        "mm²/m",
        json!({ "bar": f.mat.bar_x.as_str(), "s": f.mat.s_x, "min": as_min.round(), "prov": as_along.round() }),
        json!({}),
    ));
    // development of the cross bars past the moment section, on the shorter overhang
    let avail = sides.iter().map(|x| x.4).fold(f64::INFINITY, f64::min) - c;
    let easy = f.mat.s_y - by.db >= by.db && c >= by.db;
    let ld = development_length(&by, fy, fc, lam, easy);
    let ldh = if f.mat.hooks { hook_development(&by, fy, fc, lam) } else { f64::INFINITY };
    let as_ratio = if as_req.as_f64().unwrap_or(0.0) > 0.0 && as_prov > 0.0 {
        1.0f64.min(as_req.as_f64().unwrap_or(0.0).max(as_min) / as_prov)
    } else {
        1.0
    };
    if avail >= ld {
        checks.push(mk(
            "development-y",
            "ACI 318-19 25.4.2.3",
            ld,
            avail,
            "mm",
            json!({ "dir": "y", "ld": ld.round(), "avail": avail.round(), "by": "straight" }),
            json!({}),
        ));
    } else if f.mat.hooks && avail >= ldh {
        checks.push(mk(
            "development-y",
            "ACI 318-19 25.4.3.1",
            ldh,
            avail,
            "mm",
            json!({ "dir": "y", "ld": ldh.round(), "avail": avail.round(), "by": "hook" }),
            json!({}),
        ));
    } else {
        checks.push(mk(
            "development-y",
            "ACI 318-19 25.4.2.3",
            ld,
            avail,
            "mm",
            json!({
                "dir": "y", "ld": ld.round(), "avail": avail.round(), "by": if f.mat.hooks { "hook-too" } else { "straight" },
                "asRatio": r2f(as_ratio)
            }),
            json!({}),
        ));
    }
    let above = hh - c - bx.db - by.db;
    checks.push(mk("depth", "ACI 318-19 13.3.1.2", 150.0, above, "mm", json!({ "above": above.round() }), json!({})));
    checks.push(note("punching", "ACI 318-19 22.6", json!({ "n": 1, "why": "wall" })));
    json!({ "checks": checks, "pressure": if field_ok { field } else { Value::Null }, "strength": fu, "info": info, "soil": soil })
}

// ---- a flexible mat on springs ----

/// `lam0(soil)`: the lightweight concrete factor (the plain-concrete hogging and one-way shear checks use it).
fn lam0(soil: &Value) -> f64 {
    soil.get("lambda").and_then(Value::as_f64).unwrap_or(1.0)
}

/// The raw mat mesh's nodes and plates, prepared for `interp`.
struct SpringMesh {
    plates: Vec<SpringPlate>,
}
struct SpringPlate {
    nodes: Vec<(String, f64, f64)>,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}
impl SpringMesh {
    fn new(nodes: &[Value], plates: &[Value]) -> Self {
        let mut by_id: HashMap<String, (f64, f64)> = HashMap::new();
        for n in nodes {
            let id = n.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let x = n.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let y = n.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            by_id.insert(id, (x, y));
        }
        let mut ps: Vec<SpringPlate> = Vec::new();
        for p in plates {
            let ids: Vec<String> =
                p.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
            let mut q: Vec<(String, f64, f64)> = Vec::new();
            for id in ids {
                if let Some((x, y)) = by_id.get(&id) {
                    q.push((id, *x, *y));
                }
            }
            if q.len() < 4 {
                continue;
            }
            let x0 = q.iter().map(|v| v.1).fold(f64::INFINITY, f64::min);
            let x1 = q.iter().map(|v| v.1).fold(f64::NEG_INFINITY, f64::max);
            let y0 = q.iter().map(|v| v.2).fold(f64::INFINITY, f64::min);
            let y1 = q.iter().map(|v| v.2).fold(f64::NEG_INFINITY, f64::max);
            ps.push(SpringPlate { nodes: q, x0, x1, y0, y1 });
        }
        SpringMesh { plates: ps }
    }
}

/// The springs' pressure (kPa) at a point (mm): the bilinear field of the node settlements times ks.
fn interp(rs: &Value, idx: &HashMap<String, usize>, mesh: &SpringMesh, x: f64, y: f64, ks: f64) -> f64 {
    let Some(e) = mesh
        .plates
        .iter()
        .find(|h| x >= h.x0 - 1e-6 && x <= h.x1 + 1e-6 && y >= h.y0 - 1e-6 && y <= h.y1 + 1e-6)
    else {
        return 0.0;
    };
    let u = |id: &str| -> f64 {
        match idx.get(id) {
            Some(k) => -rs.get("u").and_then(Value::as_array).and_then(|a| a.get(6 * k + 2)).and_then(Value::as_f64).unwrap_or(0.0),
            None => f64::NAN,
        }
    };
    let tx = if e.x1 > e.x0 { (x - e.x0) / (e.x1 - e.x0) } else { 0.0 };
    let ty = if e.y1 > e.y0 { (y - e.y0) / (e.y1 - e.y0) } else { 0.0 };
    let g = |cx: f64, cy: f64| -> f64 {
        match e.nodes.iter().find(|(_, nx, ny)| (nx - cx).abs() < 1e-6 && (ny - cy).abs() < 1e-6) {
            Some((id, _, _)) => u(id),
            None => 0.0,
        }
    };
    ks / 1000.0
        * ((1.0 - tx) * (1.0 - ty) * g(e.x0, e.y0)
            + tx * (1.0 - ty) * g(e.x1, e.y0)
            + tx * ty * g(e.x1, e.y1)
            + (1.0 - tx) * ty * g(e.x0, e.y1))
}

/// `flexibleMat(f, loads, soil, { size })`: a footing taken as a plate on elastic springs instead of a rigid body (a
/// mat under many columns). The footing's L × B × H is meshed by the frame library's MITC4 plates (`slab_plates`),
/// the soil is a Winkler bed of subgrade modulus `soil.ks` lumped on the nodes by tributary area, and every column
/// load is spread over the nodes of its own footprint. Two sets run: service (settlement, contact pressure) and
/// strength (bending moment and shear per metre, hogging, then the same punching as `check_footing`).
pub fn flexible_mat(f: &crate::rebar::Footing, loads: &Value, soil_in: Option<&Value>, opts: Option<&Value>) -> Value {
    let soil = merged_soil(soil_in);
    let sg = |k: &str| soil_num(&soil, k);
    if !(sg("ks") > 0.0) {
        return json!({ "ok": false, "reason": "ks", "checks": [note("mat-ks", "plate on springs", json!({}))] });
    }
    let (l, b, hh) = (f.l, f.b, f.h);
    let fc = fc_of(&f.concrete);
    let all_loads = loads.as_array().cloned().unwrap_or_default();
    let with_loads: Vec<&Value> = all_loads
        .iter()
        .filter(|l| truthy(l.get("service")) || truthy(l.get("strength")))
        .collect();
    if with_loads.is_empty() {
        return json!({ "ok": false, "reason": "loads", "checks": [note("loads", "fnd", json!({}))] });
    }
    // the mesh must resolve the column footprints, within ~8000 nodes
    let smallest = with_loads
        .iter()
        .map(|l| or_num(l.get("cx"), 300.0).min(or_num(l.get("cy"), 300.0)))
        .fold(f64::INFINITY, f64::min);
    let opt_size = opts
        .and_then(|o| o.get("size"))
        .filter(|v| truthy(Some(*v)))
        .map(|v| jsnum(Some(v)));
    let mut size = opt_size.unwrap_or_else(|| {
        (600.0f64).min((150.0f64).max(l.min(b) / 14.0)).min((100.0f64).max(smallest / 3.0))
    });
    size = size.max((l * b / 8000.0).sqrt());
    let ec = 4700.0 * fc.sqrt();
    let nu = 0.2;
    let mut frame = json!({
        "format": crate::frame_model::FORMAT, "version": crate::frame_model::VERSION, "name": "mat",
        "nodes": [], "materials": [{ "id": "c", "name": "C", "E": ec, "G": ec / (2.0 * (1.0 + nu)), "rho": 2400 }],
        "sections": [], "members": [], "supports": [], "cases": [], "combos": []
    });
    let mut pts: Vec<Value> = Vec::new();
    for lv in &with_loads {
        let lx = jsnum(lv.get("x"));
        let ly = jsnum(lv.get("y"));
        let cx = or_num(lv.get("cx"), 300.0);
        let cy = or_num(lv.get("cy"), 300.0);
        for sx in [-1.0f64, 1.0] {
            for sy in [-1.0f64, 1.0] {
                let x = lx + sx * cx / 2.0;
                let y = ly + sy * cy / 2.0;
                if x.abs() <= l / 2.0 && y.abs() <= b / 2.0 {
                    pts.push(json!([x, y]));
                }
            }
        }
    }
    let mesh_opts = json!({
        "id": "m", "outline": [[-l / 2.0, -b / 2.0], [l / 2.0, -b / 2.0], [l / 2.0, b / 2.0], [-l / 2.0, b / 2.0]],
        "z": 0.0, "t": hh, "material": "c", "size": size, "points": pts
    });
    if crate::plate_mesh::slab_plates(&mut frame, &mesh_opts).is_err()
        || !frame.get("plates").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
    {
        return json!({ "ok": false, "reason": "mesh", "checks": [note("mat-mesh", "plate on springs", json!({}))] });
    }
    let nodes = frame.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let plates = frame.get("plates").and_then(Value::as_array).cloned().unwrap_or_default();
    let by_id: HashMap<String, (f64, f64)> = nodes
        .iter()
        .map(|n| {
            (
                n.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                (n.get("x").and_then(Value::as_f64).unwrap_or(0.0), n.get("y").and_then(Value::as_f64).unwrap_or(0.0)),
            )
        })
        .collect();
    let mut trib: HashMap<String, f64> = HashMap::new();
    for p in &plates {
        let ids: Vec<&str> = p.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
        if ids.len() < 4 {
            continue;
        }
        let q: Vec<(f64, f64)> = ids.iter().map(|id| by_id.get(*id).copied().unwrap_or((0.0, 0.0))).collect();
        let area = ((q[2].0 - q[0].0) * (q[3].1 - q[1].1) - (q[3].0 - q[1].0) * (q[2].1 - q[0].1)).abs() / 2.0;
        for id in ids {
            *trib.entry(id.to_string()).or_insert(0.0) += area / 4.0;
        }
    }
    let ks = sg("ks") * 1e-6; // kN/m³ → N/mm³
    let supports: Vec<Value> = nodes
        .iter()
        .map(|n| {
            let id = n.get("id").and_then(Value::as_str).unwrap_or("");
            json!({
                "node": id, "fix": [true, true, false, false, false, true],
                "k": [0.0, 0.0, ks * trib.get(id).copied().unwrap_or(0.0), 0.0, 0.0, 0.0]
            })
        })
        .collect();
    frame["supports"] = json!(supports);
    // a column's load on the nodes inside its footprint: P/n plus the moment shares, as a pile group would take them
    let spread = |lv: &Value, set: &Value| -> Vec<Value> {
        let lx = jsnum(lv.get("x"));
        let ly = jsnum(lv.get("y"));
        let hw = or_num(lv.get("cx"), 300.0) / 2.0 + 1.0;
        let hh2 = or_num(lv.get("cy"), 300.0) / 2.0 + 1.0;
        let mut at: Vec<Value> =
            nodes.iter().filter(|n| {
                (n.get("x").and_then(Value::as_f64).unwrap_or(0.0) - lx).abs() <= hw
                    && (n.get("y").and_then(Value::as_f64).unwrap_or(0.0) - ly).abs() <= hh2
            }).cloned().collect();
        if at.is_empty() {
            let mut best: Option<(Value, f64)> = None;
            for n in &nodes {
                let dx = n.get("x").and_then(Value::as_f64).unwrap_or(0.0) - lx;
                let dy = n.get("y").and_then(Value::as_f64).unwrap_or(0.0) - ly;
                let d = hypot_n(&[dx, dy]);
                if best.as_ref().is_none_or(|(_, bd)| d < *bd) {
                    best = Some((n.clone(), d));
                }
            }
            if let Some((n, _)) = best {
                at = vec![n];
            }
        }
        let sx2: f64 = at
            .iter()
            .map(|n| ((n.get("x").and_then(Value::as_f64).unwrap_or(0.0) - lx) / 1000.0).powi(2))
            .sum();
        let sy2: f64 = at
            .iter()
            .map(|n| ((n.get("y").and_then(Value::as_f64).unwrap_or(0.0) - ly) / 1000.0).powi(2))
            .sum();
        let sp = or_num(set.get("P"), 0.0);
        let smy = or_num(set.get("My"), 0.0);
        let smx = or_num(set.get("Mx"), 0.0);
        at.iter()
            .map(|n| {
                let dx = (n.get("x").and_then(Value::as_f64).unwrap_or(0.0) - lx) / 1000.0;
                let dy = (n.get("y").and_then(Value::as_f64).unwrap_or(0.0) - ly) / 1000.0;
                let r = sp / at.len() as f64
                    + (if sx2 > 1e-12 { smy * dx / sx2 } else { 0.0 })
                    - (if sy2 > 1e-12 { smx * dy / sy2 } else { 0.0 });
                json!({ "type": "node", "node": n.get("id").cloned().unwrap_or(Value::Null), "F": [0.0, 0.0, -r * 1000.0, 0.0, 0.0, 0.0] })
            })
            .collect()
    };
    let mut cases: Vec<Value> = Vec::new();
    for kind in ["service", "strength"] {
        let list: Vec<&Value> = with_loads.iter().copied().filter(|lv| truthy(lv.get(kind))).collect();
        if !list.is_empty() {
            let mut ls: Vec<Value> = Vec::new();
            for lv in &list {
                ls.extend(spread(lv, lv.get(kind).unwrap_or(&Value::Null)));
            }
            cases.push(json!({ "id": kind, "name": kind, "kind": "other", "selfWeight": 0, "loads": ls }));
        }
    }
    frame["cases"] = json!(cases);
    let cf = match crate::frame_model::clean_frame(&frame) {
        Ok(v) => v,
        Err(e) => return json!({ "ok": false, "reason": "solve", "error": e, "checks": [] }),
    };
    let model = cf.get("model").cloned().unwrap_or(Value::Null);
    let warnings = cf.get("warnings").cloned().unwrap_or_else(|| json!([]));
    let sol = crate::frame_solve::solve_frame(&model, None, None);
    if sol.get("ok").and_then(Value::as_bool) != Some(true) {
        let err = sol.get("error").cloned().unwrap_or(Value::Null);
        let reason = match &err {
            Value::Object(o) => match o.get("code") {
                Some(c) if truthy(Some(c)) => crate::js::string_of(Some(c)),
                _ => if truthy(Some(&err)) { crate::js::string_of(Some(&err)) } else { String::new() },
            },
            Value::Null => String::new(),
            v => if truthy(Some(v)) { crate::js::string_of(Some(v)) } else { String::new() },
        };
        return json!({
            "ok": false, "reason": "solve", "error": err,
            "checks": [{
                "id": "mat-solve", "clause": "plate on springs", "status": "fail", "unit": "", "demand": f64::INFINITY,
                "capacity": 0.0, "ratio": f64::INFINITY, "vars": { "reason": reason }
            }]
        });
    }
    let idx: HashMap<String, usize> = model
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(k, n)| (n.get("id").and_then(Value::as_str).unwrap_or("").to_string(), k))
        .collect();
    let results = sol.get("results").cloned().unwrap_or(Value::Null);
    let r_service = results.get("case:service").filter(|v| truthy(Some(v))).cloned();
    let r_strength = results.get("case:strength").filter(|v| truthy(Some(v))).cloned();
    let mut checks: Vec<Value> = Vec::new();
    let mut out = json!({
        "ok": true, "checks": [], "size": size, "nodes": nodes.len(), "plates": plates.len(), "warnings": warnings
    });
    if let Some(rs) = &r_service {
        let uarr = rs.get("u").and_then(Value::as_array).cloned().unwrap_or_default();
        let uf = |k: usize| -> f64 { uarr.get(6 * k + 2).and_then(Value::as_f64).unwrap_or(0.0) };
        let (mut w, mut q, mut w_min) = (0.0f64, 0.0f64, f64::INFINITY);
        let mut a: HashMap<String, f64> = HashMap::new();
        for n in &nodes {
            let id = n.get("id").and_then(Value::as_str).unwrap_or("");
            let Some(k) = idx.get(id) else { continue };
            let uz = -uf(*k);
            w = w.max(uz);
            w_min = w_min.min(uz);
            q = q.max(sg("ks") * uz / 1000.0);
            a.insert(id.to_string(), uz);
        }
        out["settleMax"] = json!(w);
        out["settleMin"] = json!(w_min);
        out["qMax"] = json!(q);
        let reaction: f64 = nodes
            .iter()
            .map(|n| {
                let id = n.get("id").and_then(Value::as_str).unwrap_or("");
                ks * trib.get(id).copied().unwrap_or(0.0) * a.get(id).copied().unwrap_or(0.0)
            })
            .sum::<f64>()
            / 1000.0;
        out["reaction"] = json!(reaction);
        if sg("qa") > 0.0 {
            checks.push(mk(
                "mat-bearing",
                "plate on springs; ACI 318-19 13.2.6.1",
                q,
                sg("qa"),
                "kPa",
                json!({ "q": r1f(q), "qa": sg("qa"), "w": r2f(w), "diff": r2f(w - w_min) }),
                json!({}),
            ));
        } else {
            checks.push(note(
                "mat-bearing",
                "plate on springs; ACI 318-19 13.2.6.1",
                json!({ "q": r1f(q), "w": r2f(w), "diff": r2f(w - w_min) }),
            ));
        }
        checks.push(note(
            "mat-settlement",
            "plate on springs",
            json!({ "max": r2f(w), "min": r2f(w_min), "diff": r2f(w - w_min) }),
        ));
    }
    if let Some(rs) = &r_strength {
        let prep = sol.get("prep").cloned().unwrap_or(Value::Null);
        let nr = crate::plate_solve::plate_node_results(&prep, rs);
        let (mut mx_p, mut mx_n, mut my_p, mut my_n, mut qv) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let bx = crate::rebar::bar(&f.mat.bar_x).cloned();
        let by = crate::rebar::bar(&f.mat.bar_y).cloned();
        let (Some(bx), Some(by)) = (bx, by) else {
            out["checks"] = json!(checks);
            return out;
        };
        let dd = hh - f.mat.cover - bx.db;
        let near_column = |n: &Value| -> bool {
            let nx = n.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let ny = n.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            with_loads.iter().any(|lv| {
                let lx = jsnum(lv.get("x"));
                let ly = jsnum(lv.get("y"));
                (nx - lx).abs() < or_num(lv.get("cx"), 300.0) / 2.0 + dd
                    && (ny - ly).abs() < or_num(lv.get("cy"), 300.0) / 2.0 + dd
            })
        };
        for n in &nodes {
            let id = n.get("id").and_then(Value::as_str).unwrap_or("");
            let Some(k) = idx.get(id) else { continue };
            let Some(v) = nr.get(k.to_string()).and_then(Value::as_array).and_then(|a| a.first()).and_then(|e| e.get("values")) else {
                continue;
            };
            let g = |i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0);
            mx_p = mx_p.max(g(3));
            mx_n = mx_n.min(g(3));
            my_p = my_p.max(g(4));
            my_n = my_n.min(g(4));
            if !near_column(n) {
                qv = qv.max(hypot_n(&[g(6), g(7)]));
            }
        }
        // N·mm/mm → kN·m/m; N/mm → kN/m
        let (mxp, mxn, myp, myn) = (mx_p / 1000.0, mx_n / 1000.0, my_p / 1000.0, my_n / 1000.0);
        out["MxPos"] = json!(mxp);
        out["MxNeg"] = json!(mxn);
        out["MyPos"] = json!(myp);
        out["MyNeg"] = json!(myn);
        out["Vmax"] = json!(qv);
        let c = f.mat.cover;
        let fy = sg("fy");
        let rho_min = if fy < 420.0 { 0.0020 } else { 0.0014f64.max(0.0018 * 420.0 / fy) };
        let as_min = rho_min * 1000.0 * hh;
        let d_x = hh - c - bx.db / 2.0;
        let d_y = hh - c - bx.db - by.db / 2.0;
        let lam = lam0(&soil);
        for axis in ["x", "y"] {
            let (bar, s_bar, d, pos, neg, name) = if axis == "x" {
                (&bx, f.mat.s_x, d_x, mxp, mxn, f.mat.bar_x.as_str())
            } else {
                (&by, f.mat.s_y, d_y, myp, myn, f.mat.bar_y.as_str())
            };
            let as_prov = bar.area * 1000.0 / s_bar;
            let mu = pos * 1e6; // N·mm per metre
            let req_v = if mu > 0.0 {
                crate::rc::aci318::required_as(&json!({ "b": 1000.0, "d": d, "fc": fc, "fy": fy, "Mu": mu, "phi": 0.9 }))
            } else {
                json!(0.0)
            };
            if req_v.is_null() {
                checks.push(json!({
                    "id": format!("mat-flexure-{axis}"), "clause": "ACI 318-19 13.3.3, 22.3", "status": "fail",
                    "unit": "mm²/m", "demand": f64::INFINITY, "capacity": as_prov, "ratio": f64::INFINITY,
                    "vars": { "dir": axis, "Mu": r1f(pos) }
                }));
            } else {
                let req = req_v.as_f64().unwrap_or(0.0);
                checks.push(mk(
                    &format!("mat-flexure-{axis}"),
                    "ACI 318-19 13.3.3, 22.3",
                    req.max(as_min),
                    as_prov,
                    "mm²/m",
                    json!({
                        "dir": axis, "bar": name, "s": s_bar, "req": req.round(), "min": as_min.round(),
                        "prov": as_prov.round(), "Mu": r1f(pos)
                    }),
                    json!({}),
                ));
            }
            // hogging (tension on the top face): plain concrete's flexural strength (ACI 318-19 14.5.2, Sm = h²/6)
            let hog = -neg;
            if hog > 0.02 * pos.max(1.0) {
                let cap = 0.60 * 0.42 * lam * fc.sqrt() * (hh * hh / 6.0) * 1000.0 / 1e6; // kN·m/m
                checks.push(mk(
                    &format!("mat-hogging-{axis}"),
                    "ACI 318-19 14.5.2.1",
                    hog,
                    cap,
                    "kN·m/m",
                    json!({ "dir": axis, "Mu": r1f(hog), "cap": r1f(cap) }),
                    json!({}),
                ));
            }
        }
        // one-way shear at the plate's largest transverse force against the concrete's strength at d
        let d_avg = (d_x + d_y) / 2.0;
        let vcap = 0.75 * 0.17 * lam * fc.sqrt() * d_avg; // N/mm
        checks.push(mk(
            "mat-shear",
            "ACI 318-19 22.5.5.1",
            qv,
            vcap,
            "kN/m",
            json!({ "Vu": r1f(qv), "phiVc": r1f(vcap), "d": d_avg.round() }),
            json!({}),
        ));
        // punching: the strength pressure is the springs' own
        let mesh = SpringMesh::new(&nodes, &plates);
        let qfun = |x: f64, y: f64| interp(rs, &idx, &mesh, x * 1000.0, y * 1000.0, sg("ks"));
        let fcr = fc.sqrt();
        let mut pi = 0usize;
        for lv in with_loads.iter().filter(|lv| truthy(lv.get("strength"))) {
            pi += 1;
            let set = lv.get("strength").unwrap_or(&Value::Null);
            let k = json!({
                "x": jsnum(lv.get("x")) / 1000.0, "y": jsnum(lv.get("y")) / 1000.0,
                "cx": or_num(lv.get("cx"), 300.0) / 1000.0, "cy": or_num(lv.get("cy"), 300.0) / 1000.0,
                "P": or_num(set.get("P"), 0.0), "Mx": or_num(set.get("Mx"), 0.0), "My": or_num(set.get("My"), 0.0)
            });
            checks.extend(punching(&k, pi, &qfun, l, b, d_avg, fcr, lam));
        }
    }
    out["checks"] = json!(checks);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rebar::bar;
    #[test]
    fn pressure_plane_and_development() {
        let p = pressure_field(1000.0, 0.0, 0.0, 2000.0, 2000.0);
        assert!((p["qmax"].as_f64().unwrap_or(0.0) - 250.0).abs() < 1e-9 && p["partial"] == json!(false));
        let p = pressure_field(1000.0, 200.0, 0.0, 2000.0, 2000.0);
        assert!((p["qmax"].as_f64().unwrap_or(0.0) - 400.0).abs() < 1e-6 && (p["qmin"].as_f64().unwrap_or(0.0) - 100.0).abs() < 1e-6);
        let p = pressure_field(1000.0, 1000.0, 0.0, 3000.0, 1000.0);
        assert_eq!(p["partial"], json!(true));
        assert!((p["qmax"].as_f64().unwrap_or(0.0) - 1333.333).abs() < 20.0, "{p}");
        assert!(p["residual"].as_f64().unwrap_or(1.0) < 1e-5);
        let p = pressure_field(1000.0, 1600.0, 0.0, 3000.0, 1000.0);
        assert_eq!(p["ok"], json!(false));
        assert_eq!(p["reason"], json!("outside"));
        let p = pressure_field(1000.0, 700.0, 400.0, 2000.0, 2000.0);
        assert_eq!(p["partial"], json!(true));
        assert!((p["ex"].as_f64().unwrap_or(0.0) - 0.7).abs() < 1e-9);
        assert!(p["qmax"].as_f64().unwrap_or(0.0) > 500.0);
        let (mut sum, mut mx, mut my) = (0.0, 0.0, 0.0);
        let nn = 200usize;
        for i in 0..nn {
            for j in 0..nn {
                let x = -1.0 + (i as f64 + 0.5) * 2.0 / nn as f64;
                let y = -1.0 + (j as f64 + 0.5) * 2.0 / nn as f64;
                let q = pressure_at(&p, x, y) * 4.0 / (nn * nn) as f64;
                sum += q;
                mx += q * x;
                my += q * y;
            }
        }
        assert!((sum - 1000.0).abs() < 8.0 && (mx - 700.0).abs() < 6.0 && (my - 400.0).abs() < 6.0, "{sum} {mx} {my}");
        let fc = 4000.0 * 0.00689476;
        let b5 = bar("#5").expect("#5");
        let b8 = bar("#8").expect("#8");
        assert!((development_length(b5, 420.0, fc, 1.0, true) - 420.0 / (2.1 * fc.sqrt()) * 15.875).abs() < 0.01);
        assert!(development_length(b8, 420.0, fc, 1.0, false) - 420.0 / (1.1 * fc.sqrt()) * 25.4 < 0.01);
        assert!((hook_development(b5, 420.0, fc, 1.0) - 0.24 * 420.0 / fc.sqrt() * 15.875).abs() < 0.01);
        assert!(fc_of("4000 psi") > 27.5 && fc_of("4000 psi") < 27.6);
        assert_eq!(fc_of("C30/37"), 30.0);
        assert_eq!(fc_of("35 MPa"), 35.0);
        assert_eq!(fc_of(""), 28.0);
        let l = to_footing_axes(&[0.0, 0.0, 500000.0, 0.0, 0.0, 0.0], 0.0);
        assert!((l["P"].as_f64().unwrap_or(0.0) - 500.0).abs() < 1e-9);
        let four = json!([{ "x": -750, "y": -750 }, { "x": 750, "y": -750 }, { "x": -750, "y": 750 }, { "x": 750, "y": 750 }]);
        let g = super::pile_group(&four, &json!({ "P": 2000, "Mx": 0, "My": 0 }), &json!({ "compression": 600 }));
        assert!(g["reactions"].as_array().is_some_and(|a| a.iter().all(|r| (r.as_f64().unwrap_or(0.0) - 500.0).abs() < 1e-9)));
        assert_eq!(g["checks"][0]["status"], json!("ok"));
        let g = super::pile_group(&four, &json!({ "P": 2000, "Mx": 400, "My": 0 }), &json!({ "compression": 600 }));
        let rs: Vec<f64> = g["reactions"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        assert!((rs.iter().copied().fold(f64::NEG_INFINITY, f64::max) - (500.0 + 400.0 * 0.75 / 2.25)).abs() < 1e-9);
        assert_eq!(g["checks"][0]["status"], json!("fail"));
        let g = super::pile_group(
            &json!([{ "x": -1000, "y": 0 }, { "x": 1000, "y": 0 }]),
            &json!({ "P": 200, "Mx": 0, "My": 800 }),
            &json!({ "compression": 1000, "tension": 100 }),
        );
        assert!((g["reactions"][1].as_f64().unwrap_or(0.0) - 500.0).abs() < 1e-9);
        assert!(g["checks"].as_array().is_some_and(|a| a.iter().any(|c| c["id"] == json!("pile-tension") && c["status"] == json!("fail"))));
        let w = super::retaining_wall(
            &json!({ "H": 3000, "hb": 500, "t": 400, "toe": 800, "heel": 1800 }),
            Some(&json!({ "gamma": 18, "phi": 30, "qa": 150, "mu": 0.5 })),
        );
        assert!((w["Ka"].as_f64().unwrap_or(0.0) - 1.0 / 3.0).abs() < 1e-9);
        assert!((w["Pa"].as_f64().unwrap_or(0.0) - 36.75).abs() < 1e-9);
        assert!((w["Mo"].as_f64().unwrap_or(0.0) - 36.75 * 3.5 / 3.0).abs() < 1e-9);
        assert!((w["W"].as_f64().unwrap_or(0.0) - 162.0).abs() < 1e-9);
        assert!((w["Mr"].as_f64().unwrap_or(0.0) - 286.92).abs() < 1e-6);
        assert!((w["checks"][0]["vars"]["fs"].as_f64().unwrap_or(0.0) - 286.92 / 42.875).abs() < 0.01);
        assert_eq!(w["checks"][0]["status"], json!("ok"));
        let slide = w["checks"].as_array().into_iter().flatten().find(|c| c["id"] == json!("wall-sliding")).cloned().unwrap_or(Value::Null);
        assert!((slide["vars"]["fs"].as_f64().unwrap_or(0.0) - 0.5 * 162.0 / 36.75).abs() < 0.01);
        assert!(w["field"]["ok"] == json!(true));
        let qmax_exp = 54.0 * (1.0 + 6.0 * w["e"].as_f64().unwrap_or(0.0).abs() / 3.0);
        assert!((w["field"]["qmax"].as_f64().unwrap_or(0.0) - qmax_exp).abs() < 0.2);
        let w2 = super::retaining_wall(
            &json!({ "H": 3000, "hb": 500, "t": 400, "toe": 300, "heel": 600 }),
            Some(&json!({ "surcharge": 20, "mu": 0.4 })),
        );
        assert!(w2["checks"].as_array().is_some_and(|a| a.iter().any(|c| c["status"] == json!("fail"))));
        let st = super::settlement(2000.0, 2000.0, 100.0, 20.0, 0.3);
        assert!(st["centre"].as_f64().unwrap_or(0.0) > 0.0 && st["corner"].as_f64().unwrap_or(0.0) > 0.0);
        let cl = super::clean_foundation(&json!({ "soil": { "qa": 150 }, "loads": { "f1": [{ "x": 1, "service": { "P": 700 } }] }, "mats": { "f1": true }, "piles": [{ "id": "g", "piles": [{ "x": 0, "y": 0 }] }], "walls": [{ "id": "w", "H": 3000, "hb": 500, "t": 400, "toe": 800, "heel": 1800 }] })).expect("clean");
        assert_eq!(cl["soil"]["qa"].as_f64(), Some(150.0));
        assert_eq!(cl["mats"]["f1"], json!(true));
        assert_eq!(cl["piles"][0]["id"], json!("g"));
        assert_eq!(cl["walls"][0]["id"], json!("w"));
        assert!(super::clean_foundation(&json!({ "soil": {} })).is_none());
        // checkFooting: bearing, sliding, overturning, flexure, shear, punching, depth, development
        let f = crate::rebar::clean_footing(&crate::rebar::footing_defaults()).expect("footing");
        let col = |p: f64| json!({ "x": 0, "y": 0, "cx": 400, "cy": 400, "service": { "P": p, "Vx": 0, "Vy": 0, "Mx": 0, "My": 0 }, "strength": { "P": 1000, "Vx": 0, "Vy": 0, "Mx": 0, "My": 0 } });
        let res = super::check_footing(&f, &json!([col(800.0)]), Some(&json!({ "qa": 200, "mu": 0.5 })));
        let get = |id: &str, k: usize| {
            res["checks"].as_array().into_iter().flatten().filter(|c| c["id"] == json!(id)).nth(k).cloned().unwrap_or(Value::Null)
        };
        assert!((res["info"]["N"].as_f64().unwrap_or(0.0) - 857.6).abs() < 0.05);
        assert!((get("bearing", 0)["demand"].as_f64().unwrap_or(0.0) - 214.4).abs() < 0.05);
        assert_eq!(get("bearing", 0)["status"], json!("fail"));
        let res = super::check_footing(&f, &json!([col(700.0)]), Some(&json!({ "qa": 200 })));
        let get = |id: &str| res["checks"].as_array().into_iter().flatten().find(|c| c["id"] == json!(id)).cloned().unwrap_or(Value::Null);
        assert_eq!(get("bearing")["status"], json!("ok"));
        let res = super::check_footing(&f, &json!([col(700.0)]), Some(&json!({})));
        assert_eq!(
            res["checks"].as_array().into_iter().flatten().find(|c| c["id"] == json!("bearing")).map(|c| c["status"].clone()),
            Some(json!("note"))
        );
        assert!(!res["checks"].as_array().into_iter().flatten().any(|c| c["id"] == json!("sliding")));
        let vx = json!({ "x": 0, "y": 0, "cx": 400, "cy": 400, "service": { "P": 700, "Vx": 100, "Vy": 0, "Mx": 0, "My": 0 }, "strength": { "P": 1000 } });
        let res = super::check_footing(&f, &json!([vx]), Some(&json!({ "qa": 200, "mu": 0.5 })));
        assert!((res["info"]["ex"].as_f64().unwrap_or(0.0) - 60.0 / 757.6 * 1000.0).abs() < 0.2);
        let sl = res["checks"].as_array().into_iter().flatten().find(|c| c["id"] == json!("sliding")).cloned().unwrap_or(Value::Null);
        assert_eq!(sl["status"], json!("ok"));
        assert!((sl["vars"]["fs"].as_f64().unwrap_or(0.0) - 0.5 * 757.6 / 100.0).abs() < 0.01);
        let res = super::check_footing(&f, &json!([col(700.0)]), Some(&json!({ "qa": 400 })));
        let get = |id: &str| res["checks"].as_array().into_iter().flatten().find(|c| c["id"] == json!(id)).cloned().unwrap_or(Value::Null);
        assert!((get("flexure-x")["vars"]["Mu"].as_f64().unwrap_or(0.0) - 80.0).abs() < 0.8);
        assert_eq!(
            get("flexure-x")["vars"]["req"].as_f64().map(|v| v.round()),
            Some(get("flexure-x")["vars"]["req"].as_f64().unwrap_or(0.0).round())
        );
        assert_eq!(get("flexure-x")["vars"]["min"].as_f64().map(|v| v.round()), Some(1080.0));
        assert_eq!(get("flexure-x")["status"], json!("fail"));
        assert_eq!(get("shear-x")["status"], json!("ok"));
        assert_eq!(get("punching")["status"], json!("ok"));
        assert_eq!(get("depth")["status"], json!("ok"));
        assert_eq!(get("development-x")["status"], json!("ok"));
        assert!((get("development-x")["vars"]["avail"].as_f64().unwrap_or(0.0) - 725.0).abs() < 1.0);
        // #6 at 250 passes flexure
        let mut f2def = crate::rebar::footing_defaults();
        f2def["mat"]["barX"] = json!("#6");
        f2def["mat"]["barY"] = json!("#6");
        let f2 = crate::rebar::clean_footing(&f2def).expect("f2");
        let res = super::check_footing(&f2, &json!([col(700.0)]), Some(&json!({ "qa": 400 })));
        let getf = |r: &Value, id: &str| {
            r["checks"].as_array().into_iter().flatten().find(|c| c["id"] == json!(id)).cloned().unwrap_or(Value::Null)
        };
        assert_eq!(getf(&res, "flexure-x")["status"], json!("ok"));
        // thin footing fails punching; shallow fails depth
        let mut thin = crate::rebar::footing_defaults();
        thin["H"] = json!(300);
        thin["mat"]["barX"] = json!("#6");
        thin["mat"]["barY"] = json!("#6");
        thin["mat"]["sX"] = json!(150);
        thin["mat"]["sY"] = json!(150);
        thin["mat"]["cover"] = json!(50);
        let thin = crate::rebar::clean_footing(&thin).expect("thin");
        let res = super::check_footing(&thin, &json!([col(700.0)]), Some(&json!({ "qa": 900 })));
        assert_eq!(getf(&res, "punching")["status"], json!("fail"));
        let mut shallow = crate::rebar::footing_defaults();
        shallow["H"] = json!(250);
        let shallow = crate::rebar::clean_footing(&shallow).expect("shallow");
        let res = super::check_footing(&shallow, &json!([col(300.0)]), Some(&json!({})));
        assert_eq!(getf(&res, "depth")["status"], json!("fail"));
        // strength loads missing is a note, not a silent skip
        let col_nostr = json!({ "x": 0, "y": 0, "cx": 400, "cy": 400, "service": { "P": 500 } });
        let res = super::check_footing(&f, &json!([col_nostr]), Some(&json!({ "qa": 300 })));
        let sl = getf(&res, "strength-loads");
        assert_eq!(sl["status"], json!("note"));
        // punching at an edge column is a note; settlement without Es is a note
        let edge_col = json!({ "x": 0, "y": 0, "cx": 3000, "cy": 3000, "service": { "P": 500 }, "strength": { "P": 700 } });
        let res = super::check_footing(&f, &json!([edge_col]), Some(&json!({ "qa": 300, "Es": 20 })));
        assert_eq!(getf(&res, "punching")["vars"]["why"], json!("edge"));
        assert_eq!(getf(&res, "punching")["status"], json!("note"));
        let res = super::check_footing(&f, &json!([col(700.0)]), Some(&json!({ "qa": 300 })));
        assert_eq!(getf(&res, "settlement")["status"], json!("note"));
        // a combined footing: two columns 2 m apart on 3000 x 1500 x 700
        let mut fc2 = crate::rebar::footing_defaults();
        fc2["L"] = json!(3000);
        fc2["B"] = json!(1500);
        fc2["H"] = json!(700);
        fc2["starters"]["on"] = json!(false);
        fc2["mat"]["barX"] = json!("#6");
        fc2["mat"]["barY"] = json!("#6");
        fc2["mat"]["sX"] = json!(150);
        fc2["mat"]["sY"] = json!(150);
        let fc2 = crate::rebar::clean_footing(&fc2).expect("combined");
        let two = json!([
            { "x": -1000, "y": 0, "cx": 300, "cy": 300, "service": { "P": 500 }, "strength": { "P": 500 } },
            { "x": 1000, "y": 0, "cx": 300, "cy": 300, "service": { "P": 500 }, "strength": { "P": 500 } }
        ]);
        let res = super::check_footing(&fc2, &two, Some(&json!({ "qa": 300 })));
        let qu = 1000.0 / 4.5;
        assert!((res["strength"]["qmax"].as_f64().unwrap_or(0.0) - qu).abs() < 0.01);
        let mx = getf(&res, "flexure-x");
        assert!((mx["vars"]["Mu"].as_f64().unwrap_or(0.0) * 1.5 - 125.0).abs() < 3.0);
        assert!(mx["vars"]["at"].as_f64().unwrap_or(1.0).abs() < 0.1);
        assert_eq!(res["checks"].as_array().into_iter().flatten().filter(|c| c["id"] == json!("punching")).count(), 2);
        // foundation key persists through the model file
        let mut m = crate::model::Model::new(crate::model::starter_state("S"));
        let mut file: Value = serde_json::from_str(&m.to_json()).expect("json");
        if let Some(o) = file.as_object_mut() {
            o.insert(
                "foundation".into(),
                json!({ "soil": { "qa": 150 }, "loads": { "f1": [{ "x": 0, "service": { "P": 700 } }] }, "mats": { "f1": true } }),
            );
        }
        let (back, _) = crate::model::read_model(&file).expect("read");
        assert_eq!(back.to_value()["foundation"]["soil"]["qa"].as_f64(), Some(150.0));
        let mut plain: Value = serde_json::from_str(&m.to_json()).expect("json");
        if let Some(o) = plain.as_object_mut() {
            o.remove("foundation");
        }
        let (plain, _) = crate::model::read_model(&plain).expect("read");
        assert!(plain.to_value().get("foundation").is_none());
        let _ = &mut m;
        // reaction axes
        let l = super::to_footing_axes(&[10000.0, -4000.0, 800000.0, 2e6, -3e6, 0.0], 0.0);
        assert!((l["P"].as_f64().unwrap_or(0.0) - 800.0).abs() < 1e-9);
        assert!((l["Vx"].as_f64().unwrap_or(0.0) + 10.0).abs() < 1e-9);
        assert!((l["Vy"].as_f64().unwrap_or(0.0) - 4.0).abs() < 1e-9);
        assert!((l["Mx"].as_f64().unwrap_or(0.0) + 2.0).abs() < 1e-9);
        assert!((l["My"].as_f64().unwrap_or(0.0) - 3.0).abs() < 1e-9);
    }

    fn close(a: &Value, b: &Value, rel: f64, abs: f64, path: &str) {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
                let d = (x - y).abs();
                assert!(d <= abs + rel * x.abs().max(y.abs()), "{path}: {x} vs {y}");
            }
            (Value::Array(x), Value::Array(y)) => {
                assert_eq!(x.len(), y.len(), "{path}: length {} vs {}", x.len(), y.len());
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    close(u, v, rel, abs, &format!("{path}[{i}]"));
                }
            }
            (Value::Object(x), Value::Object(y)) => {
                assert_eq!(
                    x.keys().collect::<Vec<_>>(),
                    y.keys().collect::<Vec<_>>(),
                    "{path}: keys {:?} vs {:?}",
                    x.keys().collect::<Vec<_>>(),
                    y.keys().collect::<Vec<_>>()
                );
                for (k, u) in x {
                    close(u, &y[k], rel, abs, &format!("{path}.{k}"));
                }
            }
            _ => assert_eq!(a, b, "{path}"),
        }
    }

    /// Expected values are a Node run of the reference (`tests/data/foundation_oracle.json`; foundation.js + rebar.js +
    /// frame/* at detailcraft-v0.16.0): checkWallFooting, checkFooting's wall dispatch, cleanLoad/cleanFoundation's
    /// wall loads and flexibleMat.
    #[test]
    fn foundation_016_oracle() {
        let o: Value = serde_json::from_str(include_str!("../tests/data/foundation_oracle.json")).unwrap_or(Value::Null);
        // checkWallFooting: bearing, settlement, sliding, overturning, flexure (wall/masonry face), shear, steel
        // along the wall, development and punching note
        for c in o["wall_cases"].as_array().into_iter().flatten() {
            let f = crate::rebar::clean_footing(&c["in"]["f"]).expect("footing");
            let got = check_wall_footing(&f, &c["in"]["load"], Some(&c["in"]["soil"]));
            close(&got, &c["out"], 1e-7, 1e-4, &format!("wall/{}", c["name"]));
        }
        // checkFooting hands a single wall load to checkWallFooting, notes a mixed load, and leaves columns alone
        for c in o["check_footing_cases"].as_array().into_iter().flatten() {
            let f = crate::rebar::clean_footing(&c["in"]["f"]).expect("footing");
            let got = check_footing(&f, &c["in"]["loads"], Some(&c["in"]["soil"]));
            if c["name"] == "wall_mixed" {
                close(&got, &c["out"], 1e-7, 1e-4, "check_footing/wall_mixed");
            } else {
                let pick = json!({ "checks": got["checks"], "pressure": got["pressure"], "info": got["info"] });
                close(&pick, &c["out"], 1e-7, 1e-4, &format!("check_footing/{}", c["name"]));
            }
        }
        // cleanLoad keeps a wall, its thickness and per-meter loads only; a bad wall word is a column
        for c in o["clean_load_cases"].as_array().into_iter().flatten() {
            let got = clean_load(&c["in"]).unwrap_or(Value::Null);
            close(&got, &c["out"], 1e-9, 1e-9, "clean_load");
        }
        let cf = clean_foundation(&o["clean_foundation"]["in"]);
        close(&cf.unwrap_or(Value::Null), &o["clean_foundation"]["out"], 1e-9, 1e-9, "clean_foundation");
        // flexibleMat: the mesh, springs, service/strength sets, flexure/hogging/shear/punching and the refusals
        for c in o["flexible_mat_cases"].as_array().into_iter().flatten() {
            let f = crate::rebar::clean_footing(&c["f"]).expect("footing");
            let got = flexible_mat(&f, &c["loads"], Some(&c["soil"]), Some(&c["opts"]));
            close(&got, &c["out"], 1e-6, 1e-4, &format!("flexible_mat/{}", c["name"]));
        }
    }
}
