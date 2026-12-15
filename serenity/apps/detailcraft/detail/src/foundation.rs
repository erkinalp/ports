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

use crate::js::max;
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
    }
}
