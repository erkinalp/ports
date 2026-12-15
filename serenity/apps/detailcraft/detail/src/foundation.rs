//! foundation.js — design checks for footings (0.8 round 2, EG.5). This first slice ports the rigid-rectangle pressure
//! plane (`fcOf`, `toFootingAxes`, `pressureField`) and bar development helpers; the full checkFooting checks,
//! pile groups, retaining walls and settlement follow.

#![allow(
    clippy::needless_range_loop,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]

use crate::js::{max, num as jsnum};
use serde_json::{Value, json};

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
    }
}
