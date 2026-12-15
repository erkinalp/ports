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
    clippy::needless_range_loop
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
    9806.65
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
        let w = -7850.0 * 1e-9 * 9000.0 * 9806.65;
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
    }
}
