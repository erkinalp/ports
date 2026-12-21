//! frame-solve.js (0.9/0.10) diagram helpers: internal actions and displacements along one member of a solved
//! result, and member extremes. The solver itself (direct stiffness, plates, second-order) is not in this slice;
//! `diagram`/`memberExtremes` read the same prep/result JSON the JS solver produces.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::manual_clamp,
    clippy::needless_range_loop,
    clippy::cast_possible_wrap
)]
use crate::geom::V3;
use serde_json::{Map, Value, json};

const GAUSS4: [(f64, f64); 4] = [
    (-0.8611363115940526, 0.3478548451374538),
    (-0.3399810435848563, 0.6521451548625461),
    (0.3399810435848563, 0.6521451548625461),
    (0.8611363115940526, 0.3478548451374538),
];
fn val(a: &[f64], i: usize) -> f64 {
    a.get(i).copied().unwrap_or(0.0)
}
fn fval(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}
/// `type Diagram` as JSON: x, N, Vy, Vz, T, My, Mz, dx, dy, dz, rel.
pub fn diagram(prep: &Value, r: &Value, m: usize, n: usize) -> Value {
    let e = prep.pointer(&format!("/mem/{m}")).cloned().unwrap_or(Value::Null);
    let l = e.pointer("/ax/L").and_then(Value::as_f64).unwrap_or(0.0);
    let ends_v = r.get("ends").and_then(Value::as_array).cloned().unwrap_or_default();
    let end: Vec<f64> = (0..12).map(|i| ends_v.get(12 * m + i).and_then(Value::as_f64).unwrap_or(0.0)).collect();
    let loads: Vec<Value> = r.pointer(&format!("/loads/{m}")).and_then(Value::as_array).cloned().unwrap_or_default();
    let sub = r.pointer(&format!("/second/sub/{m}")).cloned();
    let d0 = sub.as_ref().map(|s| sub_disp(s, 0.0));
    let at = |x: f64| -> Value {
        let mut s = [-val(&end, 0), -val(&end, 1), -val(&end, 2)];
        let mut ms = [-val(&end, 3), -(val(&end, 4) + x * val(&end, 2)), -(val(&end, 5) - x * val(&end, 1))];
        let dx = sub.as_ref().map(|s| sub_disp(s, x));
        if let (Some(d0), Some(dx)) = (d0, dx) {
            ms[1] -= (d0[1] - dx[1]) * val(&end, 0);
            ms[2] += (d0[0] - dx[0]) * val(&end, 0);
        }
        let mut force = |ss: f64, q: f64, s: &mut [f64; 3], ms: &mut [f64; 3]| {
            let _ = (ss, q, s, ms);
        };
        let _ = &mut force;
        for pz in &loads {
            let c = pz.get("comp").and_then(Value::as_u64).unwrap_or(0) as usize;
            let mut apply = |ss: f64, q: f64| {
                if c < 3 {
                    s[c] -= q;
                }
                if c == 1 {
                    ms[2] -= (ss - x) * q;
                } else if c == 2 {
                    ms[1] += (ss - x) * q;
                } else if let (Some(sub), Some(dx)) = (sub.as_ref(), dx.as_ref()) {
                    let ds = sub_disp(sub, ss);
                    ms[1] -= (ds[1] - dx[1]) * q;
                    ms[2] += (ds[0] - dx[0]) * q;
                }
            };
            if pz.get("kind").and_then(Value::as_str) == Some("point") {
                let a = fval(pz.get("a"));
                if a < x - 1e-9 || (a <= x + 1e-9 && x >= l - 1e-9) {
                    apply(a, fval(pz.get("P")));
                }
                continue;
            }
            let a = fval(pz.get("a"));
            let b = fval(pz.get("b")).min(x);
            if b <= a {
                continue;
            }
            let h = (b - a) / 2.0;
            let pa = fval(pz.get("a"));
            let pb = fval(pz.get("b"));
            let w1 = fval(pz.get("w1"));
            let w2 = fval(pz.get("w2"));
            for (g, wt) in GAUSS4 {
                let ss = a + h * (g + 1.0);
                let q = (w1 + (w2 - w1) * (ss - pa) / (pb - pa)) * wt * h;
                apply(ss, q);
            }
        }
        json!({ "N": s[0], "Vy": s[1], "Vz": s[2], "T": ms[0], "My": -ms[1], "Mz": ms[2], "MSy": ms[1], "MSz": ms[2] })
    };
    let nf = n.max(8) * 16;
    let xs: Vec<f64> = (0..=nf).map(|k| l * k as f64 / nf as f64).collect();
    let acts: Vec<Value> = xs.iter().map(|x| at(*x)).collect();
    let h = l / nf as f64;
    let integrate2 = |kappa: &[f64]| -> Vec<f64> {
        let mut th = vec![0.0];
        let mut d = vec![0.0];
        for k in 1..=nf {
            th.push(th[k - 1] + (kappa[k - 1] + kappa[k]) / 2.0 * h);
            d.push(d[k - 1] + (th[k - 1] + th[k]) / 2.0 * h);
        }
        d
    };
    let integrate1 = |ff: &[f64]| -> Vec<f64> {
        let mut d = vec![0.0];
        for k in 1..=nf {
            d.push(d[k - 1] + (ff[k - 1] + ff[k]) / 2.0 * h);
        }
        d
    };
    let ee = |k: &str| e.get(k).and_then(Value::as_f64).unwrap_or(1.0);
    let (ei, eiy, eiz, ea) = (ee("E"), ee("Iy"), ee("Iz"), ee("A"));
    let tt: Vec<f64> = e
        .get("T")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_else(|| vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    let u: Vec<f64> = r.get("u").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let loc = |nd: usize| -> [f64; 6] {
        let g: Vec<f64> = (0..6).map(|i| u.get(6 * nd + i).copied().unwrap_or(0.0)).collect();
        let r = |a: usize, b: usize| -> f64 { tt[a * 3] * g[b] + tt[a * 3 + 1] * g[b + 1] + tt[a * 3 + 2] * g[b + 2] };
        [r(0, 0), r(1, 0), r(2, 0), r(0, 3), r(1, 3), r(2, 3)]
    };
    let ui = loc(e.get("i").and_then(Value::as_u64).unwrap_or(0) as usize);
    let uj = loc(e.get("j").and_then(Value::as_u64).unwrap_or(0) as usize);
    let dv = integrate2(&acts.iter().map(|a| fval(a.get("MSz")) / (ei * eiz)).collect::<Vec<_>>());
    let dw = integrate2(&acts.iter().map(|a| -fval(a.get("MSy")) / (ei * eiy)).collect::<Vec<_>>());
    let du = integrate1(&acts.iter().map(|a| fval(a.get("N")) / (ei * ea)).collect::<Vec<_>>());
    let fit = |d: &[f64], a: f64, b: f64| -> Vec<f64> {
        (0..=nf)
            .map(|k| {
                let x = xs[k];
                a + (b - a - d[nf]) * x / l + d[k]
            })
            .collect()
    };
    let vf = fit(&dv, ui[1], uj[1]);
    let wf = fit(&dw, ui[2], uj[2]);
    let uf = fit(&du, ui[0], uj[0]);
    let mut out = Map::new();
    for k in ["x", "N", "Vy", "Vz", "T", "My", "Mz", "dx", "dy", "dz", "rel"] {
        out.insert(k.into(), json!([]));
    }
    let step = nf / n.max(1);
    let mut k = 0usize;
    while k <= nf {
        let a = &acts[k];
        let x = xs[k];
        let push = |o: &mut Map<String, Value>, key: &str, v: f64| {
            if let Some(arr) = o.get_mut(key).and_then(Value::as_array_mut) {
                arr.push(json!(v));
            }
        };
        push(&mut out, "x", x);
        for key in ["N", "Vy", "Vz", "T", "My", "Mz"] {
            push(&mut out, key, fval(a.get(key)));
        }
        push(&mut out, "dx", uf[k]);
        push(&mut out, "dy", vf[k]);
        push(&mut out, "dz", wf[k]);
        let rv = dv[k] - dv[nf] * x / l;
        let rw = dw[k] - dw[nf] * x / l;
        push(&mut out, "rel", rv.hypot(rw));
        k = k.saturating_add(step.max(1));
    }
    Value::Object(out)
}
fn sub_disp(sub: &Value, x: f64) -> [f64; 2] {
    let st: Vec<Vec<f64>> = sub
        .get("st")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|row| row.as_array().into_iter().flatten().filter_map(Value::as_f64).collect())
        .collect();
    if st.len() < 2 {
        return [0.0, 0.0];
    }
    let rel: Vec<bool> =
        sub.get("rel").and_then(Value::as_array).into_iter().flatten().take(2).map(|v| v.as_bool().unwrap_or(false)).collect();
    let rel0 = rel.first().copied().unwrap_or(false);
    let rel1 = rel.get(1).copied().unwrap_or(false);
    let seg = st.len() - 1;
    let l = sub.get("L").and_then(Value::as_f64).unwrap_or(1.0);
    let ls = l / seg as f64;
    let q = ((x / ls).floor().max(0.0) as usize).min(seg.saturating_sub(1));
    let xi = (x / ls - q as f64).max(0.0).min(1.0);
    let slope = |kk: usize, c: usize, rot: usize, sgn: f64| -> f64 {
        let rel_end = (kk == 0 && rel0 && rot == 0) || (kk == seg && rel1 && rot == 1);
        if !rel_end || seg < 2 {
            return sgn * st.get(kk).and_then(|r| r.get(rot.min(5))).copied().unwrap_or(0.0);
        }
        if kk == 0 {
            (-3.0 * st[0][c] + 4.0 * st[1][c] - st[2][c]) / (2.0 * ls)
        } else {
            (3.0 * st[seg][c] - 4.0 * st[seg - 1][c] + st[seg - 2][c]) / (2.0 * ls)
        }
    };
    let h1 = 1.0 - 3.0 * xi * xi + 2.0 * xi.powi(3);
    let h2 = ls * (xi - 2.0 * xi * xi + xi.powi(3));
    let h3 = 3.0 * xi * xi - 2.0 * xi.powi(3);
    let h4 = ls * (-xi * xi + xi.powi(3));
    let v = h1 * st[q][1] + h2 * slope(q, 1, 5, 1.0) + h3 * st[q + 1][1] + h4 * slope(q + 1, 1, 5, 1.0);
    let w = h1 * st[q][2] + h2 * slope(q, 2, 4, -1.0) + h3 * st[q + 1][2] + h4 * slope(q + 1, 2, 4, -1.0);
    [v, w]
}
/// `memberExtremes(prep, R, m, n)`: largest/smallest of each action and the deflection off the chord.
pub fn member_extremes(prep: &Value, r: &Value, m: usize, n: usize) -> Value {
    let d = diagram(prep, r, m, n);
    let l = prep.pointer(&format!("/mem/{m}/ax/L")).and_then(Value::as_f64).unwrap_or(0.0);
    let mut out = Map::new();
    for key in ["N", "Vy", "Vz", "T", "My", "Mz"] {
        let xs: Vec<f64> = d.get("x").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let vs: Vec<f64> = d.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let mut mx = f64::NEG_INFINITY;
        let mut mn = f64::INFINITY;
        let (mut x_max, mut x_min) = (0.0, 0.0);
        for (k, v) in vs.iter().enumerate() {
            if *v > mx {
                mx = *v;
                x_max = xs.get(k).copied().unwrap_or(0.0);
            }
            if *v < mn {
                mn = *v;
                x_min = xs.get(k).copied().unwrap_or(0.0);
            }
        }
        out.insert(key.into(), json!({ "max": mx, "min": mn, "xMax": x_max, "xMin": x_min, "abs": mx.abs().max(mn.abs()) }));
    }
    let rel: Vec<f64> = d.get("rel").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let xs: Vec<f64> = d.get("x").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let mut v = 0.0f64;
    let mut xv = 0.0;
    for (k, rv) in rel.iter().enumerate() {
        if *rv > v {
            v = *rv;
            xv = xs.get(k).copied().unwrap_or(0.0);
        }
    }
    out.insert("defl".into(), json!({ "value": v, "x": xv, "ratio": if v > 1e-12 { l / v } else { f64::INFINITY } }));
    Value::Object(out)
}
pub fn _keep(_: V3) -> f64 {
    0.0
}

fn gv(o: &Value, k: &str) -> f64 {
    o.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
/// `equivalentLoads(piece, L)`: equivalent local nodal loads (12) of a point or distributed load piece.
pub fn equivalent_loads(piece: &Value, l: f64) -> Value {
    let mut p = [0.0f64; 12];
    let comp = piece.get("comp").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut add = |xi: f64, q: f64| {
        let n1 = 1.0 - 3.0 * xi * xi + 2.0 * xi.powi(3);
        let n2 = l * (xi - 2.0 * xi * xi + xi.powi(3));
        let n3 = 3.0 * xi * xi - 2.0 * xi.powi(3);
        let n4 = l * (-xi * xi + xi.powi(3));
        if comp == 0 {
            p[0] += q * (1.0 - xi);
            p[6] += q * xi;
        } else if comp == 1 {
            p[1] += q * n1;
            p[5] += q * n2;
            p[7] += q * n3;
            p[11] += q * n4;
        } else {
            p[2] += q * n1;
            p[4] -= q * n2;
            p[8] += q * n3;
            p[10] -= q * n4;
        }
    };
    if piece.get("kind").and_then(Value::as_str) == Some("point") {
        add(gv(piece, "a") / l, gv(piece, "P"));
    } else {
        let a = gv(piece, "a");
        let b = gv(piece, "b");
        let (w1, w2) = (gv(piece, "w1"), gv(piece, "w2"));
        let h = (b - a) / 2.0;
        for (g, wt) in GAUSS4 {
            let x = a + h * (g + 1.0);
            add(x / l, (w1 + (w2 - w1) * (x - a) / (b - a)) * wt * h);
        }
    }
    json!(p)
}
/// `pieces(load, ax)`: local load pieces of one member load, global directions split onto the local axes.
pub fn pieces(load: &Value, ax: &Value) -> Vec<Value> {
    let l = gv(ax, "L");
    let dir = load.get("dir").and_then(Value::as_str).unwrap_or("");
    let c: Vec<f64> = match dir {
        "x" => vec![1.0, 0.0, 0.0],
        "y" => vec![0.0, 1.0, 0.0],
        "z" => vec![0.0, 0.0, 1.0],
        _ => {
            let g = if dir == "X" {
                [1.0, 0.0, 0.0]
            } else if dir == "Y" {
                [0.0, 1.0, 0.0]
            } else {
                [0.0, 0.0, 1.0]
            };
            ["ex", "ey", "ez"]
                .iter()
                .map(|k| {
                    let v: Vec<f64> = ax.get(*k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
                    (0..3).map(|i| v.get(i).copied().unwrap_or(0.0) * g[i]).sum()
                })
                .collect()
        }
    };
    let mut out = Vec::new();
    for (k, ck) in c.iter().enumerate() {
        if ck.abs() < 1e-15 {
            continue;
        }
        if load.get("type").and_then(Value::as_str) == Some("point") {
            let a = gv(load, "a");
            if a > l + 1e-9 {
                continue;
            }
            out.push(json!({ "comp": k, "kind": "point", "a": a.min(l), "P": gv(load, "P") * ck }));
        } else {
            let la = load.get("a").and_then(Value::as_f64).unwrap_or(0.0);
            let lb = load.get("b").and_then(Value::as_f64).unwrap_or(l);
            let a = 0.0f64.max(l.min(la));
            let b = 0.0f64.max(l.min(lb));
            if b - a < 1e-9 {
                continue;
            }
            let w1 = gv(load, "w");
            let w2 = load.get("w2").and_then(Value::as_f64).unwrap_or(w1);
            let span = lb - la;
            let at = |x: f64| if span > 0.0 { w1 + (w2 - w1) * (x - la) / span } else { w1 };
            out.push(json!({ "comp": k, "kind": "dist", "a": a, "b": b, "w1": at(a) * ck, "w2": at(b) * ck }));
        }
    }
    out
}

/// `localK(E, G, A, Iy, Iz, J, L)`: 12×12 local stiffness (row-major).
pub fn local_k(e: f64, g: f64, a: f64, iy: f64, iz: f64, j: f64, l: f64) -> Vec<f64> {
    let mut k = vec![0.0f64; 144];
    let mut s = |i: usize, jj: usize, v: f64| {
        k[i * 12 + jj] += v;
        if i != jj {
            k[jj * 12 + i] += v;
        }
    };
    let ea = e * a / l;
    let gj = g * j / l;
    s(0, 0, ea);
    s(0, 6, -ea);
    s(6, 6, ea);
    s(3, 3, gj);
    s(3, 9, -gj);
    s(9, 9, gj);
    let (z1, z2, z3, z4) = (12.0 * e * iz / l.powi(3), 6.0 * e * iz / (l * l), 4.0 * e * iz / l, 2.0 * e * iz / l);
    s(1, 1, z1);
    s(1, 5, z2);
    s(1, 7, -z1);
    s(1, 11, z2);
    s(5, 5, z3);
    s(5, 7, -z2);
    s(5, 11, z4);
    s(7, 7, z1);
    s(7, 11, -z2);
    s(11, 11, z3);
    let (y1, y2, y3, y4) = (12.0 * e * iy / l.powi(3), 6.0 * e * iy / (l * l), 4.0 * e * iy / l, 2.0 * e * iy / l);
    s(2, 2, y1);
    s(2, 4, -y2);
    s(2, 8, -y1);
    s(2, 10, -y2);
    s(4, 4, y3);
    s(4, 8, y2);
    s(4, 10, y4);
    s(8, 8, y1);
    s(8, 10, y2);
    s(10, 10, y3);
    k
}
/// `addGeometric(k, N, L)`: flexural P-delta geometric stiffness (tension > 0) added into a local 12×12 k.
pub fn add_geometric(k: &mut [f64], n: f64, l: f64) {
    if n == 0.0 {
        return;
    }
    let g3 = [(-0.7745966692414834, 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.7745966692414834, 5.0 / 9.0)];
    let v_idx = [1usize, 5, 7, 11];
    let w_idx = [2usize, 4, 8, 10];
    let w_sgn = [1.0, -1.0, 1.0, -1.0];
    for (g, wt) in g3 {
        let xi = (g + 1.0) / 2.0;
        let dx = wt * l / 2.0;
        let d =
            [(-6.0 * xi + 6.0 * xi * xi) / l, 1.0 - 4.0 * xi + 3.0 * xi * xi, (6.0 * xi - 6.0 * xi * xi) / l, -2.0 * xi + 3.0 * xi * xi];
        for a in 0..4 {
            for b in 0..4 {
                let v = n * d[a] * d[b] * dx;
                k[v_idx[a] * 12 + v_idx[b]] += v;
                k[w_idx[a] * 12 + w_idx[b]] += v * w_sgn[a] * w_sgn[b];
            }
        }
    }
}

/// Condensed local stiffness (released dofs statically condensed out).
#[derive(Clone, Debug)]
pub struct Condensed {
    pub k: Vec<f64>,
    pub rel: Vec<usize>,
    pub keep: Vec<usize>,
    pub gm: Vec<f64>,
    pub r: usize,
    pub inv: Vec<f64>,
    pub k_full: Vec<f64>,
}
fn inv_small(m: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut a: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let mut row: Vec<f64> = (0..n).map(|j| m[i * n + j]).collect();
            row.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 }));
            row
        })
        .collect();
    let scale = m.iter().map(|v| v.abs()).fold(1e-300f64, f64::max);
    for c in 0..n {
        let mut p = c;
        for r in c + 1..n {
            if a[r][c].abs() > a[p][c].abs() {
                p = r;
            }
        }
        if a[p][c].abs() < 1e-12 * scale {
            return None;
        }
        a.swap(c, p);
        let d = a[c][c];
        for j in 0..2 * n {
            a[c][j] /= d;
        }
        for r in 0..n {
            if r != c && a[r][c] != 0.0 {
                let f = a[r][c];
                for j in 0..2 * n {
                    a[r][j] -= f * a[c][j];
                }
            }
        }
    }
    let mut out = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            out[i * n + j] = a[i][n + j];
        }
    }
    Some(out)
}
/// `condense(k, relIdx)`: static condensation of released dofs, or None when the release is unstable.
pub fn condense(k: &[f64], rel_idx: &[usize]) -> Option<Condensed> {
    if rel_idx.is_empty() {
        return Some(Condensed {
            k: k.to_vec(),
            rel: Vec::new(),
            keep: Vec::new(),
            gm: Vec::new(),
            r: 0,
            inv: Vec::new(),
            k_full: k.to_vec(),
        });
    }
    let keep: Vec<usize> = (0..12).filter(|i| !rel_idx.contains(i)).collect();
    let r = rel_idx.len();
    let mut krr = vec![0.0; r * r];
    for a in 0..r {
        for b in 0..r {
            krr[a * r + b] = k[rel_idx[a] * 12 + rel_idx[b]];
        }
    }
    let inv = inv_small(&krr, r)?;
    let mut gm = vec![0.0; 12 * r];
    for &i in &keep {
        for b in 0..r {
            let mut s = 0.0;
            for c in 0..r {
                s += k[i * 12 + rel_idx[c]] * inv[c * r + b];
            }
            gm[i * r + b] = s;
        }
    }
    let mut kc = vec![0.0; 144];
    for &i in &keep {
        for &j in &keep {
            let mut s = k[i * 12 + j];
            for b in 0..r {
                s -= gm[i * r + b] * k[rel_idx[b] * 12 + j];
            }
            kc[i * 12 + j] = s;
        }
    }
    Some(Condensed { k: kc, rel: rel_idx.to_vec(), keep, gm, r, inv, k_full: k.to_vec() })
}
/// `condenseLoads(c, p)`: condense a local load vector consistently.
pub fn condense_loads(c: &Condensed, p: &[f64]) -> Vec<f64> {
    if c.rel.is_empty() {
        return p.to_vec();
    }
    let mut out = vec![0.0; 12];
    for &i in &c.keep {
        let mut s = p[i];
        for b in 0..c.r {
            s -= c.gm[i * c.r + b] * p[c.rel[b]];
        }
        out[i] = s;
    }
    out
}
/// `rcm(nn, adj)`: reverse Cuthill–McKee order of nodes touched by members.
pub fn rcm(nn: usize, adj: &[Vec<usize>]) -> Vec<usize> {
    let deg: Vec<usize> = adj.iter().map(Vec::len).collect();
    let mut seen = vec![false; nn];
    let mut order: Vec<usize> = Vec::new();
    let mut nodes: Vec<usize> = (0..nn).filter(|i| deg[*i] > 0).collect();
    nodes.sort_by_key(|i| deg[*i]);
    for s0 in nodes {
        if seen[s0] {
            continue;
        }
        let mut s = s0;
        for _ in 0..2 {
            let mut lv = vec![-1i32; nn];
            lv[s] = 0;
            let mut q = vec![s];
            let mut last = s;
            let mut h = 0;
            while h < q.len() {
                let v = q[h];
                h += 1;
                for &w in &adj[v] {
                    if lv[w] < 0 {
                        lv[w] = lv[v] + 1;
                        q.push(w);
                        last = w;
                    }
                }
            }
            s = last;
        }
        let mut q = vec![s];
        seen[s] = true;
        let mut h = 0;
        while h < q.len() {
            let v = q[h];
            h += 1;
            let mut nb: Vec<usize> = adj[v].iter().copied().filter(|w| !seen[*w]).collect();
            nb.sort_by_key(|w| deg[*w]);
            for w in nb {
                seen[w] = true;
                q.push(w);
            }
        }
        order.extend(q);
    }
    order.reverse();
    order
}

fn gacc() -> f64 {
    9.80665
}
/// `loadSet(prep, entries)`: node forces (6 per node) and local member load pieces for scaled case entries.
pub fn load_set(prep: &Value, entries: &Value) -> Value {
    let nn = prep.get("nn").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut node_f = vec![0.0f64; 6 * nn];
    let mem = prep.get("mem").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut mem_loads: Vec<Vec<Value>> = vec![Vec::new(); mem.len()];
    let model = prep.get("model").cloned().unwrap_or(json!({}));
    let members = model.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let idx = |id: &str| -> Option<usize> {
        if let Some(i) = prep.pointer(&format!("/idx/{id}")).and_then(Value::as_u64) {
            return Some(i as usize);
        }
        model.get("nodes").and_then(Value::as_array).into_iter().flatten().position(|n| n.get("id").and_then(Value::as_str) == Some(id))
    };
    for entry in entries.as_array().into_iter().flatten() {
        let c = entry.get("c").cloned().unwrap_or(json!({}));
        let f = entry.get("f").and_then(Value::as_f64).unwrap_or(1.0);
        let sw = c.get("selfWeight").and_then(Value::as_f64).unwrap_or(0.0);
        if sw != 0.0 {
            for (k, e) in mem.iter().enumerate() {
                let rho = e.get("rho").and_then(Value::as_f64).unwrap_or(0.0);
                let a = e.get("A").and_then(Value::as_f64).unwrap_or(0.0);
                let w = -sw * f * rho * 1e-9 * a * gacc();
                if w != 0.0 {
                    let ax = e.get("ax").cloned().unwrap_or(Value::Null);
                    for pz in pieces(&json!({ "type": "udl", "dir": "Z", "w": w }), &ax) {
                        if let Some(slot) = mem_loads.get_mut(k) {
                            slot.push(pz);
                        }
                    }
                }
            }
        }
        for l in c.get("loads").and_then(Value::as_array).into_iter().flatten() {
            if l.get("type").and_then(Value::as_str) == Some("node") {
                if let Some(n) = l.get("node").and_then(Value::as_str).and_then(idx)
                    && let Some(ff) = l.get("F").and_then(Value::as_array)
                {
                    for d in 0..6 {
                        node_f[6 * n + d] += f * ff.get(d).and_then(Value::as_f64).unwrap_or(0.0);
                    }
                }
                continue;
            }
            let Some(mid) = l.get("member").and_then(Value::as_str) else { continue };
            let Some(k) = members.iter().position(|m| m.get("id").and_then(Value::as_str) == Some(mid)) else { continue };
            let scaled = if l.get("type").and_then(Value::as_str) == Some("point") {
                json!({ "type": "point", "dir": l.get("dir"), "a": l.get("a"), "P": gv(l, "P") * f })
            } else {
                let w = gv(l, "w");
                let w2 = l.get("w2").and_then(Value::as_f64).unwrap_or(w);
                json!({ "type": "udl", "dir": l.get("dir"), "a": l.get("a"), "b": l.get("b"), "w": w * f, "w2": w2 * f })
            };
            let ax = mem.get(k).and_then(|e| e.get("ax")).cloned().unwrap_or(Value::Null);
            for pz in pieces(&scaled, &ax) {
                if let Some(slot) = mem_loads.get_mut(k) {
                    slot.push(pz);
                }
            }
        }
    }
    json!({ "nodeF": node_f, "memLoads": mem_loads })
}

/// `eigSym3(m)`: eigenvalues ascending and unit eigenvectors of a symmetric 3×3 (cyclic Jacobi).
pub fn eig_sym3(m: &[f64; 9]) -> Value {
    let mut a = [[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]];
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..50 {
        let off = a[0][1].abs() + a[0][2].abs() + a[1][2].abs();
        if off <= 1e-300 || off < 1e-15 * (a[0][0].abs() + a[1][1].abs() + a[2][2].abs()) {
            break;
        }
        for (p, q) in [(0usize, 1usize), (0, 2), (1, 2)] {
            if a[p][q] == 0.0 {
                continue;
            }
            let th = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = if th == 0.0 { 1.0 } else { th.signum() } / (th.abs() + (th * th + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for k in 0..3 {
                let (x, y) = (a[k][p], a[k][q]);
                a[k][p] = c * x - s * y;
                a[k][q] = s * x + c * y;
            }
            for k in 0..3 {
                let (x, y) = (a[p][k], a[q][k]);
                a[p][k] = c * x - s * y;
                a[q][k] = s * x + c * y;
            }
            for k in 0..3 {
                let (x, y) = (v[k][p], v[k][q]);
                v[k][p] = c * x - s * y;
                v[k][q] = s * x + c * y;
            }
        }
    }
    let mut order = [0usize, 1, 2];
    order.sort_by(|x, y| a[*x][*x].total_cmp(&a[*y][*y]));
    let values: Vec<f64> = order.iter().map(|k| a[*k][*k]).collect();
    let vectors: Vec<Vec<f64>> = order.iter().map(|k| vec![v[0][*k], v[1][*k], v[2][*k]]).collect();
    json!({ "values": values, "vectors": vectors })
}
/// `solveBand(prep, f)`: forward/back substitution in the banded Cholesky factor stored in prep.
pub fn solve_band(prep: &Value, f: &[f64]) -> Vec<f64> {
    let n = prep.get("n").and_then(Value::as_u64).unwrap_or(0) as usize;
    let band = prep.get("band").and_then(Value::as_u64).unwrap_or(0) as usize;
    let b = prep.get("B").and_then(Value::as_u64).unwrap_or(1) as usize;
    let l: Vec<f64> = prep.get("L").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let mut y = vec![0.0; n];
    for i in 0..n {
        let mut s = f.get(i).copied().unwrap_or(0.0);
        for k in i.saturating_sub(band)..i {
            s -= l[i * b + (i - k)] * y[k];
        }
        y[i] = s / l[i * b];
    }
    for i in (0..n).rev() {
        let mut s = y[i];
        for k in i + 1..(i + band + 1).min(n) {
            s -= l[k * b + (k - i)] * y[k];
        }
        y[i] = s / l[i * b];
    }
    y
}

fn kv(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
/// `prepare(model, { axial })`: frame-only solver preparation — member matrices (condensed, global), dof numbering,
/// banded Cholesky factor. Models with plates/diaphragms (prepareShell) are not in this slice.
pub fn prepare(model: &Value, axial: Option<&Value>) -> Value {
    if model.get("plates").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
        || model.get("diaphragms").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
    {
        return crate::plate_solve::prepare_shell(model);
    }
    let mut warnings: Vec<Value> = Vec::new();
    let nodes = model.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let sections = model.get("sections").and_then(Value::as_array).cloned().unwrap_or_default();
    let materials = model.get("materials").and_then(Value::as_array).cloned().unwrap_or_default();
    let mm = model.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let nn = nodes.len();
    let mcount = mm.len();
    if mcount == 0 {
        return json!({ "error": { "code": "empty" }, "warnings": warnings });
    }
    if model.get("supports").and_then(Value::as_array).is_none_or(Vec::is_empty) {
        return json!({ "error": { "code": "no-supports" }, "warnings": warnings });
    }
    let node_id = |i: usize| nodes.get(i).and_then(|n| n.get("id")).and_then(Value::as_str).unwrap_or("").to_string();
    let find_idx = |id: &str| nodes.iter().position(|n| n.get("id").and_then(Value::as_str) == Some(id));
    let p: Vec<[f64; 3]> = nodes.iter().map(|n| [kv(n, "x"), kv(n, "y"), kv(n, "z")]).collect();
    let find_sec = |id: &str| sections.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id)).cloned().unwrap_or(json!({}));
    let find_mat = |id: &str| materials.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id)).cloned().unwrap_or(json!({}));
    let mut mem = Vec::new();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nn];
    let mut idx_map = serde_json::Map::new();
    for (i, n) in nodes.iter().enumerate() {
        idx_map.insert(n.get("id").and_then(Value::as_str).unwrap_or("").to_string(), json!(i));
    }
    for (mk, m) in mm.iter().enumerate() {
        let Some(i) = m.get("i").and_then(Value::as_str).and_then(find_idx) else {
            return json!({ "error": { "code": "bad-member", "id": m.get("id") }, "warnings": warnings });
        };
        let Some(j) = m.get("j").and_then(Value::as_str).and_then(find_idx) else {
            return json!({ "error": { "code": "bad-member", "id": m.get("id") }, "warnings": warnings });
        };
        let s = find_sec(m.get("section").and_then(Value::as_str).unwrap_or(""));
        let mt = find_mat(m.get("material").and_then(Value::as_str).unwrap_or(""));
        let ax = crate::frame_model::axes_of(p[i], p[j], m.get("roll").and_then(Value::as_f64).unwrap_or(0.0));
        let l = kv(&ax, "L");
        let mut k0 = local_k(kv(&mt, "E"), kv(&mt, "G"), kv(&s, "A"), kv(&s, "Iy"), kv(&s, "Iz"), kv(&s, "J"), l);
        if let Some(axf) = axial {
            let n_ax = axf.as_array().and_then(|a| a.get(mk)).and_then(Value::as_f64).unwrap_or(0.0);
            add_geometric(&mut k0, n_ax, l);
        }
        let mut rel: Vec<usize> = Vec::new();
        if let Some(ri) = m.pointer("/rel/i").and_then(Value::as_array) {
            for (d, r) in ri.iter().enumerate() {
                if r.as_bool() == Some(true) {
                    rel.push(d);
                }
            }
        }
        if let Some(rj) = m.pointer("/rel/j").and_then(Value::as_array) {
            for (d, r) in rj.iter().enumerate() {
                if r.as_bool() == Some(true) {
                    rel.push(6 + d);
                }
            }
        }
        let Some(c) = condense(&k0, &rel) else {
            return json!({ "error": { "code": "release-unstable", "member": m.get("id") }, "warnings": warnings });
        };
        let t: Vec<f64> = ["ex", "ey", "ez"]
            .iter()
            .flat_map(|k| ax.get(*k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect::<Vec<_>>())
            .collect();
        let mut kg = vec![0.0f64; 144];
        for bi in 0..4 {
            for bj in 0..4 {
                for r in 0..3 {
                    for q in 0..3 {
                        let mut s2 = 0.0;
                        for a in 0..3 {
                            for b in 0..3 {
                                s2 += t[a * 3 + r] * c.k[(bi * 3 + a) * 12 + bj * 3 + b] * t[b * 3 + q];
                            }
                        }
                        kg[(bi * 3 + r) * 12 + bj * 3 + q] = s2;
                    }
                }
            }
        }
        mem.push(json!({
            "id": m.get("id"), "i": i, "j": j, "ax": ax, "T": t,
            "c": { "k": c.k, "rel": c.rel, "keep": c.keep, "Gm": c.gm, "r": c.r, "inv": c.inv, "kFull": c.k_full },
            "kg": kg, "E": mt.get("E"), "G": mt.get("G"), "rho": mt.get("rho"), "A": s.get("A"), "Iy": s.get("Iy"), "Iz": s.get("Iz"), "J": s.get("J")
        }));
        if !adj[i].contains(&j) {
            adj[i].push(j);
            adj[j].push(i);
        }
    }
    let mut held = vec![0u8; 6 * nn];
    let mut spring = vec![0.0f64; 6 * nn];
    for s in model.get("supports").and_then(Value::as_array).into_iter().flatten() {
        let n = s.get("node").and_then(Value::as_str).and_then(find_idx).unwrap_or(0);
        for d in 0..6 {
            if s.get("fix").and_then(|f| f.get(d)).is_some_and(|v| crate::js::truthy(Some(v))) {
                held[6 * n + d] = 1;
            } else if let Some(k) = s.get("k").and_then(|k| k.get(d)).and_then(Value::as_f64) {
                spring[6 * n + d] = k;
            }
        }
    }
    let mut touched = vec![false; nn];
    for e in &mem {
        touched[e["i"].as_u64().unwrap_or(0) as usize] = true;
        touched[e["j"].as_u64().unwrap_or(0) as usize] = true;
    }
    let mut diag = vec![0.0f64; 6 * nn];
    let mut rot_block = vec![vec![0.0f64; 9]; nn];
    for e in &mem {
        let ei = e["i"].as_u64().unwrap_or(0) as usize;
        let ej = e["j"].as_u64().unwrap_or(0) as usize;
        let kgv: Vec<f64> = e["kg"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        for a in 0..6 {
            diag[6 * ei + a] += kgv[a * 12 + a].abs();
            diag[6 * ej + a] += kgv[(6 + a) * 12 + 6 + a].abs();
        }
        for a in 0..3 {
            for b in 0..3 {
                rot_block[ei][a * 3 + b] += kgv[(3 + a) * 12 + 3 + b];
                rot_block[ej][a * 3 + b] += kgv[(9 + a) * 12 + 9 + b];
            }
        }
    }
    let mut idle = vec![0u8; 6 * nn];
    let (mut max_t, mut max_r) = (0.0f64, 0.0f64);
    for q in 0..6 * nn {
        if q % 6 < 3 {
            max_t = max_t.max(diag[q]);
        } else {
            max_r = max_r.max(diag[q]);
        }
    }
    let mut rot_springs: Vec<Value> = Vec::new();
    for n in 0..nn {
        if !touched[n] {
            continue;
        }
        for d in 0..3 {
            let q = 6 * n + d;
            if held[q] == 0 && diag[q] + spring[q] <= 1e-14 * max_t {
                idle[q] = 1;
                warnings.push(json!({ "code": "idle-dof", "node": node_id(n), "dof": d }));
            }
        }
        let mut blk = rot_block[n].clone();
        for d in 0..3 {
            if held[6 * n + 3 + d] != 0 {
                blk[d * 4] += if max_r != 0.0 { max_r } else { 1.0 };
            } else {
                blk[d * 4] += spring[6 * n + 3 + d];
            }
        }
        let ev = eig_sym3(&[blk[0], blk[1], blk[2], blk[3], blk[4], blk[5], blk[6], blk[7], blk[8]]);
        let vals: Vec<f64> = ev["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let vecs: Vec<Vec<f64>> = ev["vectors"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| v.as_array().into_iter().flatten().filter_map(Value::as_f64).collect())
            .collect();
        for k in 0..3 {
            if vals[k] > 1e-10 * (if max_r != 0.0 { max_r } else { 1.0 }) {
                continue;
            }
            let v = vecs[k].clone();
            rot_springs.push(json!({ "n": n, "v": v, "s": if max_r != 0.0 { max_r } else { 1.0 } }));
            let mut dof = 0usize;
            for a in 0..3 {
                if v[a].abs() > v[dof].abs() {
                    dof = a;
                }
            }
            warnings.push(json!({ "code": "idle-rotation", "node": node_id(n), "dof": 3 + dof, "axis": v.iter().map(|x| (x * 1e6).round() / 1e6).collect::<Vec<_>>() }));
        }
    }
    let order = rcm(nn, &adj);
    let mut eq = vec![-1i64; 6 * nn];
    let mut dof_of: Vec<usize> = Vec::new();
    let mut n = 0usize;
    for &nd in &order {
        for d in 0..6 {
            let q = 6 * nd + d;
            if held[q] == 0 && idle[q] == 0 {
                eq[q] = n as i64;
                n += 1;
                dof_of.push(q);
            }
        }
    }
    for q in 0..nn {
        if !touched[q]
            && model
                .get("supports")
                .and_then(Value::as_array)
                .is_some_and(|ss| ss.iter().all(|s| s.get("node").and_then(Value::as_str).and_then(find_idx) != Some(q)))
        {
            warnings.push(json!({ "code": "loose-node", "node": node_id(q) }));
        }
    }
    let mut band = 0usize;
    let edofs: Vec<Vec<i64>> = mem
        .iter()
        .map(|e| {
            let mut list = Vec::new();
            let i = e["i"].as_u64().unwrap_or(0) as usize;
            let j = e["j"].as_u64().unwrap_or(0) as usize;
            for a in 0..6 {
                list.push(eq[6 * i + a]);
            }
            for a in 0..6 {
                list.push(eq[6 * j + a]);
            }
            list
        })
        .collect();
    for list in &edofs {
        let v: Vec<i64> = list.iter().copied().filter(|x| *x >= 0).collect();
        if !v.is_empty() {
            band = band.max((v.iter().copied().max().unwrap_or(0) - v.iter().copied().min().unwrap_or(0)) as usize);
        }
    }
    let b = band + 1;
    let mut k_mat = vec![0.0f64; n * b];
    for (mk, e) in mem.iter().enumerate() {
        let list = &edofs[mk];
        let kgv: Vec<f64> = e["kg"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        for pi in 0..12 {
            let ep = list[pi];
            if ep < 0 {
                continue;
            }
            for qi in 0..12 {
                let eqq = list[qi];
                if eqq < 0 || eqq > ep {
                    continue;
                }
                k_mat[ep as usize * b + (ep - eqq) as usize] += kgv[pi * 12 + qi];
            }
        }
    }
    for q in 0..6 * nn {
        if eq[q] >= 0 && spring[q] != 0.0 {
            k_mat[eq[q] as usize * b] += spring[q];
        }
    }
    for rs in &rot_springs {
        let nd = rs["n"].as_u64().unwrap_or(0) as usize;
        let v: Vec<f64> = rs["v"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let s = rs["s"].as_f64().unwrap_or(1.0);
        for a in 0..3 {
            for bb in 0..3 {
                let ea = eq[6 * nd + 3 + a];
                let eb = eq[6 * nd + 3 + bb];
                if ea < 0 || eb < 0 || eb > ea {
                    continue;
                }
                k_mat[ea as usize * b + (ea - eb) as usize] += s * v[a] * v[bb];
            }
        }
    }
    for j in 0..n {
        let kjj = k_mat[j * b];
        let mut ss = kjj;
        for k in j.saturating_sub(band)..j {
            let l = k_mat[j * b + (j - k)];
            ss -= l * l;
        }
        if !(ss > 1e-11 * kjj.abs()) || !(kjj > 0.0) {
            let q = dof_of[j];
            return json!({ "error": { "code": "mechanism", "node": node_id(q / 6), "dof": q % 6 }, "warnings": warnings });
        }
        let d = ss.sqrt();
        k_mat[j * b] = d;
        for i in (j + 1)..=(j + band).min(n - 1) {
            let mut v = k_mat[i * b + (i - j)];
            for k in i.saturating_sub(band)..j {
                v -= k_mat[i * b + (i - k)] * k_mat[j * b + (j - k)];
            }
            k_mat[i * b + (i - j)] = v / d;
        }
    }
    json!({
        "model": model, "warnings": warnings, "mem": mem, "idx": idx_map, "P": p, "nn": nn, "n": n, "band": band, "B": b,
        "L": k_mat, "eq": eq, "held": held, "idle": idle, "spring": spring, "edofs": edofs, "rotSprings": rot_springs
    })
}

pub(crate) fn condense_loads_val(c: &Value, p: &[f64]) -> Vec<f64> {
    let rel: Vec<usize> =
        c.get("rel").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
    if rel.is_empty() {
        return p.to_vec();
    }
    let keep: Vec<usize> =
        c.get("keep").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
    let gm: Vec<f64> = c.get("Gm").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let r = rel.len();
    let mut out = vec![0.0; 12];
    for &i in &keep {
        let mut s = p[i];
        for b in 0..r {
            s -= gm[i * r + b] * p[rel[b]];
        }
        out[i] = s;
    }
    out
}
/// `totals(prep, nodeF, memLoads)`: resultant of every load about the global origin [Fx,Fy,Fz,Mx,My,Mz].
pub fn totals(prep: &Value, node_f: &[f64], mem_loads: &[Vec<Value>]) -> [f64; 6] {
    let mut t = [0.0f64; 6];
    fn add(t: &mut [f64; 6], p: [f64; 3], f: [f64; 3]) {
        t[0] += f[0];
        t[1] += f[1];
        t[2] += f[2];
        t[3] += p[1] * f[2] - p[2] * f[1];
        t[4] += p[2] * f[0] - p[0] * f[2];
        t[5] += p[0] * f[1] - p[1] * f[0];
    }
    let nn = prep.get("nn").and_then(Value::as_u64).unwrap_or(0) as usize;
    let p: Vec<[f64; 3]> = prep
        .get("P")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|q| {
            let a = q.as_array();
            [
                a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        })
        .collect();
    for nd in 0..nn {
        let f = [node_f[6 * nd], node_f[6 * nd + 1], node_f[6 * nd + 2]];
        add(&mut t, p.get(nd).copied().unwrap_or([0.0; 3]), f);
        t[3] += node_f[6 * nd + 3];
        t[4] += node_f[6 * nd + 4];
        t[5] += node_f[6 * nd + 5];
    }
    for (k, e) in prep.get("mem").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let i = e.get("i").and_then(Value::as_u64).unwrap_or(0) as usize;
        let o = p.get(i).copied().unwrap_or([0.0; 3]);
        let ax = e.get("ax").cloned().unwrap_or(Value::Null);
        let ex = ax.get("ex").and_then(Value::as_array).cloned().unwrap_or_default();
        let ey = ax.get("ey").and_then(Value::as_array).cloned().unwrap_or_default();
        let ez = ax.get("ez").and_then(Value::as_array).cloned().unwrap_or_default();
        let dirs = [ex, ey, ez];
        for pz in mem_loads.get(k).map(Vec::as_slice).unwrap_or(&[]) {
            let comp = pz.get("comp").and_then(Value::as_u64).unwrap_or(0) as usize;
            let dir: Vec<f64> = dirs.get(comp).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_else(|| vec![0.0, 0.0, 0.0]);
            let mut at = |x: f64, q: f64| {
                add(
                    &mut t,
                    [
                        o[0] + ax.pointer("/ex/0").and_then(Value::as_f64).unwrap_or(0.0) * x,
                        o[1] + ax.pointer("/ex/1").and_then(Value::as_f64).unwrap_or(0.0) * x,
                        o[2] + ax.pointer("/ex/2").and_then(Value::as_f64).unwrap_or(0.0) * x,
                    ],
                    [dir[0] * q, dir[1] * q, dir[2] * q],
                );
            };
            if pz.get("kind").and_then(Value::as_str) == Some("point") {
                at(gv(pz, "a"), gv(pz, "P"));
            } else {
                let a = gv(pz, "a");
                let b = gv(pz, "b");
                let h = (b - a) / 2.0;
                for (g, wt) in GAUSS4 {
                    let x = a + h * (g + 1.0);
                    at(x, (gv(pz, "w1") + (gv(pz, "w2") - gv(pz, "w1")) * (x - a) / (b - a)) * wt * h);
                }
            }
        }
    }
    t
}
/// `runSet(prep, { entries })` frame-only: solve one load set (u, ends, reactions, loads, applied, reacted), with one
/// step of iterative refinement. Shell/second-order sets are not in this slice.
pub fn run_set(prep: &Value, entries: &Value) -> Value {
    if prep.get("shell").is_some_and(|s| !s.is_null()) {
        return crate::plate_solve::run_shell_set(prep, &json!({ "entries": entries }));
    }
    let mem = prep.get("mem").and_then(Value::as_array).cloned().unwrap_or_default();
    let nn = prep.get("nn").and_then(Value::as_u64).unwrap_or(0) as usize;
    let n = prep.get("n").and_then(Value::as_u64).unwrap_or(0) as usize;
    let eq: Vec<i64> = prep.get("eq").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
    let model = prep.get("model").cloned().unwrap_or(json!({}));
    let ls = load_set(prep, entries);
    let node_f: Vec<f64> = ls["nodeF"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    let mem_loads: Vec<Vec<Value>> =
        ls["memLoads"].as_array().into_iter().flatten().map(|a| a.as_array().cloned().unwrap_or_default()).collect();
    let mut fvec = vec![0.0f64; n];
    let mut pcs: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
    for (k, e) in mem.iter().enumerate() {
        let l = e.pointer("/ax/L").and_then(Value::as_f64).unwrap_or(0.0);
        let mut p = vec![0.0f64; 12];
        for pz in mem_loads.get(k).map(Vec::as_slice).unwrap_or(&[]) {
            let ep = equivalent_loads(pz, l);
            if let Some(a) = ep.as_array() {
                for i in 0..12 {
                    p[i] += a.get(i).and_then(Value::as_f64).unwrap_or(0.0);
                }
            }
        }
        let cp = condense_loads_val(e.get("c").unwrap_or(&Value::Null), &p);
        pcs.push((p, cp));
    }
    let mut fg = node_f.clone();
    for (k, e) in mem.iter().enumerate() {
        let t: Vec<f64> = e.get("T").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let i = e.get("i").and_then(Value::as_u64).unwrap_or(0) as usize;
        let j = e.get("j").and_then(Value::as_u64).unwrap_or(0) as usize;
        let cp = &pcs[k].1;
        for blk in 0..4 {
            for r in 0..3 {
                let mut s = 0.0;
                for a in 0..3 {
                    s += t[a * 3 + r] * cp[blk * 3 + a];
                }
                fg[6 * if blk < 2 { i } else { j } + (blk % 2) * 3 + r] += s;
            }
        }
    }
    for q in 0..6 * nn {
        if eq.get(q).copied().unwrap_or(-1) >= 0 {
            fvec[eq[q] as usize] += fg[q];
        }
    }
    for q in 0..6 * nn {
        if prep.get("idle").and_then(|a| a.get(q)).is_some_and(|v| v == &json!(1)) && fg[q].abs() > 1e-9 {
            return json!({ "error": { "code": "mechanism", "node": model.pointer(&format!("/nodes/{}", q / 6)).and_then(|n| n.get("id")).cloned().unwrap_or(Value::Null), "dof": q % 6 } });
        }
    }
    for rs in prep.get("rotSprings").and_then(Value::as_array).into_iter().flatten() {
        let nd = rs.get("n").and_then(Value::as_u64).unwrap_or(0) as usize;
        let v: Vec<f64> = rs.get("v").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let m = v.first().copied().unwrap_or(0.0) * fg[6 * nd + 3]
            + v.get(1).copied().unwrap_or(0.0) * fg[6 * nd + 4]
            + v.get(2).copied().unwrap_or(0.0) * fg[6 * nd + 5];
        if m.abs() > 1e-6 {
            let mut dof = 0usize;
            for a in 0..3 {
                if v[a].abs() > v[dof].abs() {
                    dof = a;
                }
            }
            return json!({ "error": { "code": "mechanism", "node": model.pointer(&format!("/nodes/{nd}")).and_then(|n| n.get("id")).cloned().unwrap_or(Value::Null), "dof": 3 + dof } });
        }
    }
    let back = |x: &[f64]| -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut u = vec![0.0; 6 * nn];
        for q in 0..6 * nn {
            if eq.get(q).copied().unwrap_or(-1) >= 0 {
                u[q] = x[eq[q] as usize];
            }
        }
        let mut ends = vec![0.0; 12 * mem.len()];
        let mut reactions = vec![0.0; 6 * nn];
        for (k, e) in mem.iter().enumerate() {
            let t: Vec<f64> = e.get("T").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
            let i = e.get("i").and_then(Value::as_u64).unwrap_or(0) as usize;
            let j = e.get("j").and_then(Value::as_u64).unwrap_or(0) as usize;
            let mut ul = [0.0f64; 12];
            for blk in 0..4 {
                let base = 6 * if blk < 2 { i } else { j } + (blk % 2) * 3;
                for a in 0..3 {
                    ul[blk * 3 + a] = t[a * 3] * u[base] + t[a * 3 + 1] * u[base + 1] + t[a * 3 + 2] * u[base + 2];
                }
            }
            let kc: Vec<f64> = e.pointer("/c/k").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
            let cp = &pcs[k].1;
            for r in 0..12 {
                let mut s = -cp[r];
                for q in 0..12 {
                    s += kc[r * 12 + q] * ul[q];
                }
                ends[12 * k + r] = s;
            }
            for rr in e.pointer("/c/rel").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64) {
                ends[12 * k + rr as usize] = 0.0;
            }
            for blk in 0..4 {
                for r in 0..3 {
                    let mut s = 0.0;
                    for a in 0..3 {
                        s += t[a * 3 + r] * ends[12 * k + blk * 3 + a];
                    }
                    reactions[6 * if blk < 2 { i } else { j } + (blk % 2) * 3 + r] += s;
                }
            }
        }
        for q in 0..6 * nn {
            reactions[q] -= node_f[q];
        }
        (u, ends, reactions)
    };
    let x = solve_band(prep, &fvec);
    let (mut u, mut ends, mut reactions) = back(&x);
    if prep.get("rotSprings").and_then(Value::as_array).is_none_or(Vec::is_empty) {
        let mut r = vec![0.0; n];
        let mut big = 0.0f64;
        let mut refv = 0.0f64;
        let spr = |q: usize| -> bool {
            model.get("supports").and_then(Value::as_array).into_iter().flatten().any(|s| {
                let nd = s
                    .get("node")
                    .and_then(Value::as_str)
                    .and_then(|id| prep.pointer(&format!("/idx/{id}")))
                    .and_then(Value::as_u64)
                    .map(|v| v as usize);
                nd == Some(q / 6) && s.get("k").and_then(|k| k.get(q % 6)).and_then(Value::as_f64).is_some_and(|v| v != 0.0)
            })
        };
        for q in 0..6 * nn {
            if eq.get(q).copied().unwrap_or(-1) >= 0 && prep.get("idle").and_then(|a| a.get(q)).is_none_or(|v| v == &json!(0)) && !spr(q) {
                r[eq[q] as usize] = -reactions[q];
                big = big.max(r[eq[q] as usize].abs());
            }
        }
        for i in 0..n {
            refv = refv.max(fvec[i].abs());
        }
        if big > 1e-13 * if refv > 0.0 { refv } else { 1.0 } {
            let dx = solve_band(prep, &r);
            let mut x2 = vec![0.0; n];
            for i in 0..n {
                x2[i] = x[i] + dx[i];
            }
            let (u2, e2, r2) = back(&x2);
            let mut big2 = 0.0f64;
            for q in 0..6 * nn {
                if eq.get(q).copied().unwrap_or(-1) >= 0
                    && prep.get("idle").and_then(|a| a.get(q)).is_none_or(|v| v == &json!(0))
                    && !spr(q)
                {
                    big2 = big2.max(r2[q].abs());
                }
            }
            if big2 < big {
                u = u2;
                ends = e2;
                reactions = r2;
            }
        }
    }
    let supported = |q: usize| -> bool {
        model.get("supports").and_then(Value::as_array).into_iter().flatten().any(|s| {
            let nd = s
                .get("node")
                .and_then(Value::as_str)
                .and_then(|id| prep.pointer(&format!("/idx/{id}")))
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            nd == Some(q / 6)
                && (s.get("fix").and_then(|f| f.get(q % 6)).is_some_and(|v| crate::js::truthy(Some(v)))
                    || s.get("k").and_then(|k| k.get(q % 6)).and_then(Value::as_f64).is_some_and(|v| v != 0.0))
        })
    };
    for q in 0..6 * nn {
        if !supported(q) {
            reactions[q] = 0.0;
        }
    }
    let applied = totals(prep, &node_f, &mem_loads);
    let p: Vec<[f64; 3]> = prep
        .get("P")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|q| {
            let a = q.as_array();
            [
                a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        })
        .collect();
    let mut reacted = [0.0f64; 6];
    for nd in 0..nn {
        let [x0, y0, z0] = p.get(nd).copied().unwrap_or([0.0; 3]);
        let r = &reactions[6 * nd..6 * nd + 6];
        reacted[0] += r[0];
        reacted[1] += r[1];
        reacted[2] += r[2];
        reacted[3] += r[3] + y0 * r[2] - z0 * r[1];
        reacted[4] += r[4] + z0 * r[0] - x0 * r[2];
        reacted[5] += r[5] + x0 * r[1] - y0 * r[0];
    }
    json!({ "u": u, "ends": ends, "reactions": reactions, "loads": mem_loads, "applied": applied, "reacted": reacted })
}
fn farr(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect()
}
/// `combine(prep, list, meta)`: a result as a linear combination of computed sets (results must come from the same prep).
pub fn combine(prep: &Value, list: &Value, meta: Option<&Value>) -> Value {
    let nn = prep.get("nn").and_then(Value::as_u64).unwrap_or(0) as usize;
    let m = prep.get("mem").and_then(Value::as_array).map_or(0, Vec::len);
    let mut out = meta.cloned().unwrap_or(json!({}));
    let mut u = vec![0.0f64; 6 * nn];
    let mut reactions = vec![0.0f64; 6 * nn];
    let mut ends = vec![0.0f64; 12 * m];
    let mut loads: Vec<Vec<Value>> = vec![Vec::new(); m];
    let mut applied = [0.0f64; 6];
    let mut reacted = [0.0f64; 6];
    for item in list.as_array().into_iter().flatten() {
        let f = item.get("f").and_then(Value::as_f64).unwrap_or(0.0);
        let r = item.get("R").cloned().unwrap_or(Value::Null);
        let ru = farr(r.get("u"));
        let rr = farr(r.get("reactions"));
        let re = farr(r.get("ends"));
        for q in 0..u.len() {
            u[q] += f * ru.get(q).copied().unwrap_or(0.0);
            reactions[q] += f * rr.get(q).copied().unwrap_or(0.0);
        }
        for q in 0..ends.len() {
            ends[q] += f * re.get(q).copied().unwrap_or(0.0);
        }
        let ra = farr(r.get("applied"));
        let rct = farr(r.get("reacted"));
        for k in 0..6 {
            applied[k] += f * ra.get(k).copied().unwrap_or(0.0);
            reacted[k] += f * rct.get(k).copied().unwrap_or(0.0);
        }
        if let Some(rl) = r.get("loads").and_then(Value::as_array) {
            for (k, ls) in rl.iter().enumerate() {
                let Some(slot) = loads.get_mut(k) else { continue };
                for pz in ls.as_array().into_iter().flatten() {
                    let mut p = pz.clone();
                    if let Some(o) = p.as_object_mut() {
                        if pz.get("kind").and_then(Value::as_str) == Some("point") {
                            let v = pz.get("P").and_then(Value::as_f64).unwrap_or(0.0) * f;
                            o.insert("P".to_string(), json!(v));
                        } else {
                            let w1 = pz.get("w1").and_then(Value::as_f64).unwrap_or(0.0) * f;
                            let w2 = pz.get("w2").and_then(Value::as_f64).unwrap_or(0.0) * f;
                            o.insert("w1".to_string(), json!(w1));
                            o.insert("w2".to_string(), json!(w2));
                        }
                    }
                    slot.push(p);
                }
            }
        }
    }
    if let Some(o) = out.as_object_mut() {
        o.insert("u".to_string(), json!(u));
        o.insert("reactions".to_string(), json!(reactions));
        o.insert("ends".to_string(), json!(ends));
        o.insert("loads".to_string(), json!(loads));
        o.insert("applied".to_string(), json!(applied));
        o.insert("reacted".to_string(), json!(reacted));
    }
    if prep.get("shell").is_some_and(|s| !s.is_null()) {
        crate::plate_solve::combine_shell(prep, list, &mut out);
    }
    out
}
/// `solveFrame` for one case (frame-only): prepare + runSet. Combined sets and second order follow later.
pub fn solve_case(model: &Value, entries: &Value) -> Value {
    let prep = prepare(model, None);
    if prep.get("error").is_some_and(|e| !e.is_null()) {
        return json!({ "ok": false, "error": prep["error"] });
    }
    let r = run_set(&prep, entries);
    if r.get("error").is_some_and(|e| !e.is_null()) {
        return json!({ "ok": false, "error": r["error"] });
    }
    json!({ "ok": true, "prep": prep, "result": r })
}

/// `solveFrame(model, { sets, secondOrder })` for first-order frame-only models: every case and combination (or the
/// requested `sets` list), returning results keyed case:<id>/combo:<id>. Second order and plates are not in this slice.
pub fn solve_frame(model: &Value, sets: Option<&Value>, second_order: Option<&Value>) -> Value {
    let mut prep = prepare(model, None);
    if prep.get("error").is_some_and(|e| !e.is_null()) {
        return json!({ "ok": false, "error": prep["error"], "warnings": prep["warnings"] });
    }
    let is_shell = prep.get("shell").is_some_and(|s| !s.is_null());
    if second_order.is_some_and(|v| !v.is_null())
        && is_shell
        && let Some(w) = prep.get_mut("warnings").and_then(Value::as_array_mut)
    {
        w.push(json!({ "code": "second-order-plates" }));
    }
    let so = second_order.filter(|v| !v.is_null()).filter(|_| !is_shell);
    let fine = so.map(|o| {
        let seg = o.get("segments").and_then(Value::as_i64).unwrap_or(4).clamp(1, 16) as usize;
        subdivide(model, seg)
    });
    let cases = model.get("cases").and_then(Value::as_array).cloned().unwrap_or_default();
    let combos = model.get("combos").and_then(Value::as_array).cloned().unwrap_or_default();
    let all: Vec<Value> = cases
        .iter()
        .map(|c| json!({ "id": c["id"], "kind": "case" }))
        .chain(combos.iter().map(|c| json!({ "id": c["id"], "kind": "combo" })))
        .collect();
    let want = sets.and_then(Value::as_array).cloned().unwrap_or(all);
    let mut results = serde_json::Map::new();
    for s in &want {
        let kind = s.get("kind").and_then(Value::as_str).unwrap_or("case");
        let id = s.get("id").cloned().unwrap_or(Value::Null);
        let (entries, name, key): (Vec<Value>, Value, String);
        if kind == "combo" {
            let cb = combos.iter().find(|c| c.get("id") == Some(&id)).cloned();
            let Some(cb) = cb else { continue };
            let mut es = Vec::new();
            for x in cb.get("factors").and_then(Value::as_array).into_iter().flatten() {
                let cid = x.get("case").cloned().unwrap_or(Value::Null);
                if let Some(c) = cases.iter().find(|c| c.get("id") == Some(&cid)) {
                    es.push(json!({ "c": c, "f": x.get("f").cloned().unwrap_or(json!(1.0)) }));
                }
            }
            entries = es;
            name = cb.get("name").cloned().unwrap_or(id.clone());
            key = format!("combo:{}", crate::js::string_of(Some(&id)));
        } else {
            let c = cases.iter().find(|c| c.get("id") == Some(&id)).cloned();
            let Some(c) = c else { continue };
            entries = vec![json!({ "c": c, "f": 1.0 })];
            name = c.get("name").cloned().unwrap_or(id.clone());
            key = format!("case:{}", crate::js::string_of(Some(&id)));
        }
        let r = if let Some((fm, _)) = &fine {
            let em: Vec<Value> = entries
                .iter()
                .filter_map(|e| {
                    let cid = e.get("c").and_then(|c| c.get("id")).and_then(Value::as_str)?;
                    Some(json!({ "case": cid, "f": e.get("f").cloned().unwrap_or(json!(1.0)) }))
                })
                .collect();
            let max_iter = so.and_then(|o| o.get("maxIter")).and_then(Value::as_i64).unwrap_or(30).max(1) as usize;
            let tol = so.and_then(|o| o.get("tol")).and_then(Value::as_f64).unwrap_or(1e-6);
            second_order_mapped(&prep, fm, &Value::Array(em), max_iter, tol)
        } else {
            run_set(&prep, &Value::Array(entries))
        };
        if r.get("error").is_some_and(|e| !e.is_null()) {
            return json!({ "ok": false, "error": r["error"], "warnings": prep["warnings"] });
        }
        let mut o = json!({ "id": id, "kind": kind, "name": name });
        if let (Some(dst), Some(src)) = (o.as_object_mut(), r.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        results.insert(key, o);
    }
    let mut out =
        json!({ "ok": true, "warnings": prep["warnings"], "dofs": prep["n"], "band": prep["band"], "results": results, "prep": prep });
    if let Some((fm, chain)) = &fine {
        out["secondOrder"] = json!({ "segments": chain.first().map_or(1, Vec::len) });
        let _ = fm;
    }
    out
}

/// `subdivide(model, seg)`: every member cut into `seg` collinear pieces (internal nodes `<id>~k`, pieces `<id>~sk`);
/// member loads go to the pieces they fall on, end releases stay at the member's ends.
pub fn subdivide(model: &Value, seg: usize) -> (Value, Vec<Vec<usize>>) {
    let seg = seg.max(1);
    let mut nodes = model.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let idx: Vec<(String, [f64; 3])> = nodes
        .iter()
        .filter_map(|n| {
            Some((
                n.get("id")?.as_str()?.to_string(),
                [n.get("x")?.as_f64().unwrap_or(0.0), n.get("y")?.as_f64().unwrap_or(0.0), n.get("z")?.as_f64().unwrap_or(0.0)],
            ))
        })
        .collect();
    let model_members = model.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut members = Vec::new();
    let mut chain: Vec<Vec<usize>> = Vec::new();
    let mut mlen: Vec<(String, f64)> = Vec::new();
    for m in &model_members {
        let a = idx.iter().find(|(id, _)| id == m.get("i").and_then(Value::as_str).unwrap_or("")).map(|(_, p)| *p).unwrap_or([0.0; 3]);
        let b = idx.iter().find(|(id, _)| id == m.get("j").and_then(Value::as_str).unwrap_or("")).map(|(_, p)| *p).unwrap_or([0.0; 3]);
        let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let mid = m.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        mlen.push((mid.clone(), l));
        let mut ids = vec![crate::js::string_of(m.get("i"))];
        for k in 1..seg {
            let f = k as f64 / seg as f64;
            let id = format!("{mid}~{k}");
            nodes.push(json!({ "id": id, "x": a[0] + (b[0] - a[0]) * f, "y": a[1] + (b[1] - a[1]) * f, "z": a[2] + (b[2] - a[2]) * f }));
            ids.push(id);
        }
        ids.push(crate::js::string_of(m.get("j")));
        let mut list = Vec::new();
        let none = json!([false, false, false, false, false, false]);
        for k in 0..seg {
            list.push(members.len());
            let mut mm = m.clone();
            mm["id"] = json!(format!("{mid}~s{k}"));
            mm["i"] = json!(ids[k]);
            mm["j"] = json!(ids[k + 1]);
            mm["rel"] = json!({
                "i": if k == 0 { m.pointer("/rel/i").cloned().unwrap_or(none.clone()) } else { none.clone() },
                "j": if k == seg - 1 { m.pointer("/rel/j").cloned().unwrap_or(none.clone()) } else { none.clone() }
            });
            members.push(mm);
        }
        chain.push(list);
    }
    let cases = model.get("cases").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut new_cases = Vec::new();
    for c in &cases {
        let mut loads = Vec::new();
        for l in c.get("loads").and_then(Value::as_array).into_iter().flatten() {
            if l.get("type").and_then(Value::as_str) == Some("node") {
                loads.push(l.clone());
                continue;
            }
            let mid = l.get("member").and_then(Value::as_str).unwrap_or("");
            let Some(mk) = model_members.iter().position(|m| m.get("id").and_then(Value::as_str) == Some(mid)) else { continue };
            let l_full = mlen.get(mk).map(|(_, l)| *l).unwrap_or(0.0);
            let ls = l_full / seg as f64;
            let base = format!("{mid}~s");
            if l.get("type").and_then(Value::as_str) == Some("point") {
                let a = l.get("a").and_then(Value::as_f64).unwrap_or(0.0);
                let q = ((a / ls).floor() as i64).clamp(0, seg as i64 - 1) as usize;
                let mut nl = l.clone();
                nl["member"] = json!(format!("{base}{q}"));
                nl["a"] = json!((a - q as f64 * ls).max(0.0));
                loads.push(nl);
                continue;
            }
            let la = l.get("a").and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
            let lb0 = l.get("b").and_then(Value::as_f64).unwrap_or(l_full);
            let lb = lb0.min(l_full);
            let w1 = l.get("w").and_then(Value::as_f64).unwrap_or(0.0);
            let w2 = l.get("w2").and_then(Value::as_f64).unwrap_or(w1);
            let span = l.get("b").and_then(Value::as_f64).unwrap_or(l_full) - l.get("a").and_then(Value::as_f64).unwrap_or(0.0);
            let what =
                |x: f64| if span > 0.0 { w1 + (w2 - w1) * (x - l.get("a").and_then(Value::as_f64).unwrap_or(0.0)) / span } else { w1 };
            for q in 0..seg {
                let s0 = q as f64 * ls;
                let s1 = (q + 1) as f64 * ls;
                let lo = la.max(s0);
                let hi = lb.min(s1);
                if hi - lo < 1e-9 {
                    continue;
                }
                loads.push(json!({ "type": "udl", "member": format!("{base}{q}"), "dir": l.get("dir"), "w": what(lo), "w2": what(hi), "a": lo - s0, "b": hi - s0 }));
            }
        }
        let mut nc = c.clone();
        nc["loads"] = json!(loads);
        new_cases.push(nc);
    }
    let mut model2 = model.clone();
    model2["nodes"] = json!(nodes);
    model2["members"] = json!(members);
    model2["cases"] = json!(new_cases);
    (model2, chain)
}
/// One set solved to second order: K + K_G(N) with N from the previous pass until the axial forces settle.
/// `entries` are `[{ case: id, f }]`.
pub fn second_order_set(fine: &Value, n_mem: usize, entries: &Value, max_iter: usize, tol: f64) -> Value {
    let cases = fine.get("cases").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut axial: Option<Vec<f64>> = None;
    let mut r: Option<Value> = None;
    let mut first: Option<Value> = None;
    let mut change: f64;
    let mut it = 0usize;
    while it < max_iter {
        let pr = prepare(fine, axial.as_ref().map(|a| json!(a)).as_ref());
        if pr.get("error").is_some_and(|e| !e.is_null()) {
            if axial.is_some() && pr.pointer("/error/code").and_then(Value::as_str) == Some("mechanism") {
                return json!({ "error": { "code": "second-order-unstable", "node": pr.pointer("/error/node").cloned().unwrap_or(Value::Null), "dof": pr.pointer("/error/dof").cloned().unwrap_or(Value::Null) } });
            }
            return json!({ "error": pr["error"] });
        }
        let es: Vec<Value> = entries
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let cid = e.get("case").and_then(Value::as_str)?;
                let c = cases.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(cid))?;
                Some(json!({ "c": c, "f": e.get("f").cloned().unwrap_or(json!(1.0)) }))
            })
            .collect();
        let rr = run_set(&pr, &Value::Array(es));
        if rr.get("error").is_some_and(|e| !e.is_null()) {
            return json!({ "error": rr["error"] });
        }
        if first.is_none() {
            first = Some(rr.clone());
        }
        let ends: Vec<f64> = rr.get("ends").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let mut next = vec![0.0f64; n_mem];
        let mut big = 0.0f64;
        for k in 0..n_mem {
            let n = (ends.get(12 * k + 6).copied().unwrap_or(0.0) - ends.get(12 * k).copied().unwrap_or(0.0)) / 2.0;
            next[k] = n;
            big = big.max(n.abs());
        }
        change = 0.0;
        if let Some(ax) = &axial {
            for k in 0..n_mem {
                change = change.max((next[k] - ax[k]).abs());
            }
        }
        let done = axial.is_some() && change <= tol * big.max(1e-9);
        axial = Some(next);
        let mut rr2 = rr;
        rr2["prep"] = pr;
        r = Some(rr2);
        it += 1;
        if done {
            return json!({ "R": r, "first": first, "iterations": it, "converged": true });
        }
    }
    json!({ "R": r, "first": first, "iterations": max_iter, "converged": false })
}
fn member_loads_of(entries: &Value, prep: &Value) -> Value {
    load_set(prep, entries).get("loads").cloned().unwrap_or(json!([]))
}
/// A second-order set mapped back onto the model's own nodes and members (ends per member, `second.sub` at the pieces).
pub fn second_order_mapped(prep: &Value, fine: &Value, entries_model: &Value, max_iter: usize, tol: f64) -> Value {
    let n_mem = fine.pointer("/model/members").and_then(Value::as_array).map_or(0, Vec::len);
    let out = second_order_set(fine, n_mem, entries_model, max_iter, tol);
    if out.get("error").is_some_and(|e| !e.is_null()) {
        return out;
    }
    let big_r = out["R"].clone();
    let first = out["first"].clone();
    let nn = prep.get("nn").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mcount = prep.get("mem").and_then(Value::as_array).map_or(0, Vec::len);
    let u_all: Vec<f64> = big_r.get("u").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let r_all: Vec<f64> = big_r.get("reactions").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let e_all: Vec<f64> = big_r.get("ends").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let u: Vec<f64> = u_all.iter().take(6 * nn).copied().collect();
    let reactions: Vec<f64> = r_all.iter().take(6 * nn).copied().collect();
    let mut ends = vec![0.0; 12 * mcount];
    let mut sub = Vec::new();
    let fp_mem = big_r.pointer("/prep/mem").and_then(Value::as_array).cloned().unwrap_or_default();
    let chain_v = crate::frame_model::expand_totals(fine); // no-op, keeps shape valid
    let _ = chain_v;
    // rebuild chain from fine names (`<id>~s<k>`) since it is not passed separately
    let fine_members = fine.get("model/members").and_then(Value::as_array).cloned().unwrap_or_default();
    let orig_members = prep.pointer("/model/members").and_then(Value::as_array).cloned().unwrap_or_default();
    for (m, e) in prep.get("mem").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let mid = e.get("id").and_then(Value::as_str).unwrap_or("");
        let pieces: Vec<usize> = fine_members
            .iter()
            .enumerate()
            .filter(|(_, fm)| fm.get("id").and_then(Value::as_str).map(|id| id.starts_with(&format!("{mid}~s"))).unwrap_or(false))
            .map(|(k, _)| k)
            .collect();
        if pieces.is_empty() {
            continue;
        }
        let a = pieces[0];
        let b = *pieces.last().unwrap_or(&a);
        for rr in 0..6 {
            ends[12 * m + rr] = e_all.get(12 * a + rr).copied().unwrap_or(0.0);
            ends[12 * m + 6 + rr] = e_all.get(12 * b + 6 + rr).copied().unwrap_or(0.0);
        }
        let t: Vec<f64> = e.get("T").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let loc = |q: usize| -> Vec<f64> {
            let g: Vec<f64> = (0..6).map(|d| u_all.get(6 * q + d).copied().unwrap_or(0.0)).collect();
            let mut o = Vec::new();
            for x in 0..3 {
                o.push(t[x * 3] * g[0] + t[x * 3 + 1] * g[1] + t[x * 3 + 2] * g[2]);
            }
            for x in 0..3 {
                o.push(t[x * 3] * g[3] + t[x * 3 + 1] * g[4] + t[x * 3 + 2] * g[5]);
            }
            o
        };
        let mut st = Vec::new();
        if let Some(fi) = fp_mem.get(a).and_then(|q| q.get("i")).and_then(Value::as_u64) {
            st.push(loc(fi as usize));
        }
        for &k in &pieces {
            if let Some(jj) = fp_mem.get(k).and_then(|q| q.get("j")).and_then(Value::as_u64) {
                st.push(loc(jj as usize));
            }
        }
        let rel = orig_members.get(m).map(|om| json!([om.pointer("/rel/i"), om.pointer("/rel/j")])).unwrap_or(json!([]));
        sub.push(json!({ "L": e.pointer("/ax/L"), "st": st, "rel": rel }));
    }
    let mem_loads = member_loads_of(entries_model, prep);
    let f_u: Vec<f64> = first.get("u").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let (mut a1, mut a2) = (0.0f64, 0.0f64);
    for q in 0..nn {
        let t1 = (f_u.get(6 * q).copied().unwrap_or(0.0).powi(2)
            + f_u.get(6 * q + 1).copied().unwrap_or(0.0).powi(2)
            + f_u.get(6 * q + 2).copied().unwrap_or(0.0).powi(2))
        .sqrt();
        let t2 = (u.get(6 * q).copied().unwrap_or(0.0).powi(2)
            + u.get(6 * q + 1).copied().unwrap_or(0.0).powi(2)
            + u.get(6 * q + 2).copied().unwrap_or(0.0).powi(2))
        .sqrt();
        if t1 > a1 {
            a1 = t1;
            a2 = t2;
        }
    }
    json!({
        "u": u, "ends": ends, "reactions": reactions, "loads": mem_loads, "applied": big_r.get("applied"), "reacted": big_r.get("reacted"),
        "second": { "iterations": out["iterations"], "converged": out["converged"], "segments": 4,
            "amplification": if a1 > 0.0 { a2 / a1 } else { 1.0 }, "sub": sub }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn diagram_and_extremes() {
        let i = json!([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let prep = json!({ "nn": 2, "mem": [{ "id": "m1", "i": 0, "j": 1, "ax": { "L": 1000.0 }, "T": i, "c": [0,0,0], "kg": 0, "E": 200000.0, "G": 77000.0, "rho": 7850.0, "A": 9000.0, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6 }] });
        let ends = json!([10000.0, 3000.0, -2000.0, 500000.0, 2000000.0, -1000000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let u = vec![0.0; 12];
        let r = json!({ "ends": ends, "u": u, "loads": [[]] });
        let d = diagram(&prep, &r, 0, 10);
        let xs: Vec<f64> = d["x"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        assert_eq!(xs, vec![0.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0, 1000.0]);
        assert_eq!(d["N"][0].as_f64(), Some(-10000.0));
        assert_eq!(d["My"][0].as_f64(), Some(2000000.0));
        assert_eq!(d["My"][10].as_f64(), Some(0.0));
        assert_eq!(d["Mz"][0].as_f64(), Some(1000000.0));
        assert_eq!(d["Mz"][10].as_f64(), Some(4000000.0));
        assert!((d["rel"][1].as_f64().unwrap_or(0.0) - 0.02251762005387392).abs() < 1e-12);
        assert!((d["rel"][5].as_f64().unwrap_or(0.0) - 0.07443039225591876).abs() < 1e-12);
        assert!((d["dy"][5].as_f64().unwrap_or(0.0) + 0.07440476190476189).abs() < 1e-12);
        assert!((d["dz"][5].as_f64().unwrap_or(0.0) + 0.0019531250000000026).abs() < 1e-12);
        let e = member_extremes(&prep, &r, 0, 10);
        assert_eq!(e["N"]["max"].as_f64(), Some(-10000.0));
        assert_eq!(e["My"]["max"].as_f64(), Some(2000000.0));
        assert_eq!(e["My"]["xMin"].as_f64(), Some(1000.0));
        assert_eq!(e["Mz"]["max"].as_f64(), Some(4000000.0));
        assert_eq!(e["Mz"]["min"].as_f64(), Some(1000000.0));
        assert_eq!(e["defl"]["x"].as_f64(), Some(500.0));
        assert!((e["defl"]["value"].as_f64().unwrap_or(0.0) - 0.07443039225591876).abs() < 1e-12);
        assert!((e["defl"]["ratio"].as_f64().unwrap_or(0.0) - 13435.371891654639).abs() < 1e-6);
        let p1 = equivalent_loads(&json!({ "comp": 0, "kind": "point", "a": 500.0, "P": 1000.0 }), 1000.0);
        assert_eq!(p1, json!([500.0, 0.0, 0.0, 0.0, 0.0, 0.0, 500.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        let p2 = equivalent_loads(&json!({ "comp": 2, "kind": "dist", "a": 0.0, "b": 1000.0, "w1": -10.0, "w2": -20.0 }), 1000.0);
        assert!((p2[2].as_f64().unwrap_or(0.0) + 6500.0).abs() < 1e-9);
        assert!((p2[4].as_f64().unwrap_or(0.0) - 1166666.6666666658).abs() < 1e-6);
        assert!((p2[8].as_f64().unwrap_or(0.0) + 8499.999999999998).abs() < 1e-6);
        assert!((p2[10].as_f64().unwrap_or(0.0) + 1333333.3333333337).abs() < 1e-6);
        let ax = json!({ "L": 1000.0, "ex": [1.0, 0.0, 0.0], "ey": [0.0, 1.0, 0.0], "ez": [0.0, 0.0, 1.0] });
        let pcs = pieces(&json!({ "type": "udl", "dir": "Z", "w": -10.0 }), &ax);
        assert_eq!(pcs.len(), 1);
        assert_eq!(pcs[0]["comp"], json!(2));
        assert_eq!(pcs[0]["a"].as_f64(), Some(0.0));
        assert_eq!(pcs[0]["b"].as_f64(), Some(1000.0));
        assert_eq!(pcs[0]["w1"].as_f64(), Some(-10.0));
        let k = local_k(200000.0, 77000.0, 9000.0, 3.2e8, 2.1e7, 1.1e6, 1000.0);
        assert_eq!(k.len(), 144);
        let expect = [
            1800000.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            -1800000.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            50400.0,
            0.0,
            0.0,
            0.0,
            25200000.0,
            0.0,
            -50400.0,
            0.0,
            0.0,
            0.0,
            25200000.0,
            0.0,
            0.0,
            768000.0,
            0.0,
            -384000000.0,
            0.0,
            0.0,
            0.0,
            -768000.0,
            0.0,
            -384000000.0,
            0.0,
            0.0,
            0.0,
            0.0,
            84700000.0,
        ];
        for (i, v) in expect.iter().enumerate() {
            assert!((k[i] - v).abs() < 1e-6, "index {i}: {} vs {v}", k[i]);
        }
        let mut kg = local_k(200000.0, 77000.0, 9000.0, 3.2e8, 2.1e7, 1.1e6, 1000.0);
        add_geometric(&mut kg, 1000000.0, 2000.0);
        assert!((kg[13] - 51000.0).abs() < 1e-6);
        assert!((kg[17] - 25300000.0).abs() < 1e-6);
        assert!((kg[26] - 768600.0).abs() < 1e-6);
        assert!((kg[28] + 384100000.00000006).abs() < 1e-3);
        let k0 = local_k(200000.0, 77000.0, 9000.0, 3.2e8, 2.1e7, 1.1e6, 1000.0);
        let c = condense(&k0, &[4, 5]).expect("condense");
        assert_eq!(c.keep, vec![0, 1, 2, 3, 6, 7, 8, 9, 10, 11]);
        assert_eq!(c.rel, vec![4, 5]);
        assert_eq!(c.r, 2);
        assert!((c.k[13] - 12600.0).abs() < 1e-6);
        assert!((c.k[26] - 192000.0).abs() < 1e-6);
        assert!((c.gm[3] - 0.0015).abs() < 1e-9);
        assert!((c.gm[4] + 0.0015).abs() < 1e-9);
        assert!((c.gm[20] - 0.5).abs() < 1e-9);
        let p = vec![1.0; 12];
        let cp = condense_loads(&c, &p);
        assert_eq!(cp.len(), 12);
        assert!((cp[0] - 1.0).abs() < 1e-12);
        assert_eq!(cp[4], 0.0);
        let order = rcm(3, &[vec![1], vec![0, 2], vec![1]]);
        assert_eq!(order.len(), 3);
        let ax = json!({ "L": 1000.0, "ex": [1.0, 0.0, 0.0], "ey": [0.0, 1.0, 0.0], "ez": [0.0, 0.0, 1.0] });
        let prep = json!({
            "nn": 2, "idx": { "n1": 0, "n2": 1 },
            "model": { "nodes": [{ "id": "n1" }, { "id": "n2" }], "members": [{ "id": "e1" }] },
            "mem": [{ "ax": ax, "rho": 7850.0, "A": 9000.0 }]
        });
        let entries = json!([{ "f": 2.0, "c": { "selfWeight": 0.0, "loads": [
            { "type": "node", "node": "n2", "F": [0.0, 0.0, -1000.0, 0.0, 0.0, 0.0] },
            { "type": "udl", "member": "e1", "dir": "Z", "w": -10.0 }
        ] } }]);
        let ls = load_set(&prep, &entries);
        assert_eq!(ls["nodeF"].as_array().map_or(0, Vec::len), 12);
        assert_eq!(ls["nodeF"][8].as_f64(), Some(-2000.0));
        assert_eq!(ls["memLoads"][0].as_array().map_or(0, Vec::len), 1);
        assert_eq!(ls["memLoads"][0][0]["comp"], json!(2));
        assert_eq!(ls["memLoads"][0][0]["w1"].as_f64(), Some(-20.0));
        let entries2 = json!([{ "f": 1.0, "c": { "selfWeight": 1.0, "loads": [] } }]);
        let ls2 = load_set(&prep, &entries2);
        let w = -7850.0 * 1e-9 * 9000.0 * 9.80665;
        assert!((ls2["memLoads"][0][0]["w1"].as_f64().unwrap_or(0.0) - w).abs() < 1e-6);
        let ev = eig_sym3(&[4.0, 1.0, 2.0, 1.0, 5.0, 3.0, 2.0, 3.0, 6.0]);
        let vals: Vec<f64> = ev["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let exp = [2.194397167422407, 3.386770156607548, 9.418832675970043];
        for i in 0..3 {
            assert!((vals[i] - exp[i]).abs() < 1e-9);
        }
        assert!((ev["vectors"][0][0].as_f64().unwrap_or(0.0) - 0.4412246968734643).abs() < 1e-9);
        assert!((ev["vectors"][1][1].as_f64().unwrap_or(0.0) + 0.5773502691896257).abs() < 1e-9);
        let prepb = json!({ "n": 2, "band": 1, "B": 2, "L": [4.0, 0.0, 3.0, 2.0] });
        let x = solve_band(&prepb, &[8.0, 13.0]);
        assert_eq!(x.len(), 2);
        assert!((x[0] - 0.0).abs() < 1e-12);
        assert!((x[1] - 1.0).abs() < 1e-12);
        let fix = json!([true, true, true, true, true, true]);
        let model = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [{ "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 1000, "y": 0, "z": 0 }, { "id": "n3", "x": 0, "y": 0, "z": 1000 }],
            "materials": [{ "id": "m1", "E": 200000, "G": 77000, "rho": 7850 }],
            "sections": [{ "id": "s1", "A": 9000, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6 }],
            "members": [
                { "id": "e1", "i": "n1", "j": "n2", "section": "s1", "material": "m1", "roll": 0, "rel": { "i": [false,false,false,false,true,true], "j": [false,false,false,false,false,false] } },
                { "id": "e2", "i": "n2", "j": "n3", "section": "s1", "material": "m1", "roll": 0, "rel": { "i": [false,false,false,false,false,false], "j": [false,false,false,false,false,false] } }
            ],
            "supports": [{ "node": "n1", "fix": fix }, { "node": "n3", "fix": fix }], "cases": [], "combos": []
        });
        let prep = prepare(&model, None);
        assert_eq!(prep["error"], Value::Null);
        assert_eq!(prep["nn"].as_u64(), Some(3));
        assert_eq!(prep["n"].as_u64(), Some(6));
        assert_eq!(prep["band"].as_u64(), Some(5));
        assert_eq!(prep["B"].as_u64(), Some(6));
        assert_eq!(prep["warnings"], json!([]));
        assert_eq!(prep["mem"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(prep["held"], json!([1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1]));
        assert_eq!(prep["eq"], json!([-1, -1, -1, -1, -1, -1, 0, 1, 2, 3, 4, 5, -1, -1, -1, -1, -1, -1]));
        assert_eq!(prep["idle"], json!([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        let lv: Vec<f64> = prep["L"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let lexp = [
            1603.7956868179033,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            174.41069601919773,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            930.9781653315931,
            0.0,
            -312.1542258748559,
            0.0,
            0.0,
            0.0,
            58692.39721803626,
            0.0,
            -51083.71015255742,
            0.0,
            0.0,
            0.0,
            470226.0446898996,
            0.0,
            380448.21314169053,
            0.0,
            84651.99345758805,
            0.0,
        ];
        for i in 0..30 {
            assert!((lv[i] - lexp[i]).abs() < 1e-6, "L[{i}]: {} vs {}", lv[i], lexp[i]);
        }
        assert_eq!(prep["mem"][0]["c"]["keep"], json!([0, 1, 2, 3, 6, 7, 8, 9, 10, 11]));
        assert_eq!(prep["mem"][0]["c"]["rel"], json!([4, 5]));
    }

    #[test]
    fn combine_oracle() {
        let fixed = json!([true, true, true, true, true, true]);
        let rigid = json!([false, false, false, false, false, false]);
        let model = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [
                {"id":"n0","x":0,"y":0,"z":0},{"id":"n1","x":3000,"y":0,"z":0},{"id":"n2","x":3000,"y":3000,"z":0},{"id":"n3","x":0,"y":3000,"z":0},
                {"id":"n4","x":0,"y":0,"z":3000},{"id":"n5","x":3000,"y":0,"z":3000},{"id":"n6","x":3000,"y":3000,"z":3000},{"id":"n7","x":0,"y":3000,"z":3000}
            ],
            "materials": [{"id":"st","name":"st","E":200000,"G":77000,"rho":7850},{"id":"co","name":"co","E":30000,"G":12500,"rho":2400}],
            "sections": [{"id":"s1","name":"s1","A":9000,"Iy":3.2e8,"Iz":2.1e7,"J":1e6}],
            "members": [
                {"id":"m0","i":"n0","j":"n4","section":"s1","material":"st","roll":0,"rel":{"i":rigid,"j":rigid}},
                {"id":"m1","i":"n1","j":"n5","section":"s1","material":"st","roll":0,"rel":{"i":rigid,"j":rigid}},
                {"id":"m2","i":"n2","j":"n6","section":"s1","material":"st","roll":0,"rel":{"i":rigid,"j":rigid}},
                {"id":"m3","i":"n3","j":"n7","section":"s1","material":"st","roll":0,"rel":{"i":rigid,"j":rigid}}
            ],
            "supports": [{"node":"n0","fix":fixed},{"node":"n1","fix":fixed},{"node":"n2","fix":fixed},{"node":"n3","fix":fixed}],
            "plates": [{"id":"p1","nodes":["n4","n5","n6","n7"],"t":150,"material":"co"}],
            "diaphragms": [{"id":"F1","name":"Floor 1","z":3000,"nodes":["n4","n5","n6","n7"]}],
            "cases": [
                {"id":"c1","name":"Dead","kind":"dead","selfWeight":0,"loads":[{"type":"area","plate":"p1","dir":"Z","p":-0.002}]},
                {"id":"c2","name":"SW","kind":"dead","selfWeight":0.01,"loads":[{"type":"node","node":"n5","F":[100,0,0,0,0,0]}]}
            ],
            "combos": []
        });
        let sol = solve_frame(&model, None, None);
        assert_eq!(sol["ok"], json!(true), "{}", sol);
        let prep = &sol["prep"];
        let c1 = &sol["results"]["case:c1"];
        let c2 = &sol["results"]["case:c2"];
        let out = combine(prep, &json!([{ "R": c1, "f": 1.2 }, { "R": c2, "f": 1.6 }]), Some(&json!({ "id": "x" })));
        let near = |a: f64, b: f64, t: f64| assert!((a - b).abs() <= t, "{a} vs {b}");
        assert_eq!(out["id"], json!("x"));
        assert_eq!(out["u"].as_array().map_or(0, Vec::len), 48);
        near(out["applied"][0].as_f64().unwrap_or(0.0), 160.0, 1e-9);
        near(out["applied"][2].as_f64().unwrap_or(0.0), -22241.40198192, 1e-6);
        near(out["reactions"][0].as_f64().unwrap_or(0.0), -77.22022226852617, 1e-6);
        near(out["ends"][0].as_f64().unwrap_or(0.0), 5488.485743860573, 1e-6);
        near(out["ends"][6].as_f64().unwrap_or(0.0), -5455.229432380574, 1e-6);
        near(out["masters"][0].as_f64().unwrap_or(0.0), 0.001496541926498379, 1e-12);
        near(out["plateU"][0][11].as_f64().unwrap_or(0.0), 9.545079020859169e-7, 1e-15);
        near(out["plates"][5].as_f64().unwrap_or(0.0), 0.26858366713101084, 1e-10);
        near(out["loads"][0][0]["w1"].as_f64().unwrap_or(0.0), -0.011085437160000003, 1e-12);
        assert_eq!(out["loads"][0].as_array().map_or(0, Vec::len), 1);
    }
}
