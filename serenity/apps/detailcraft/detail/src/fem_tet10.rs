//! app/fem/tet10.js (0.9 SU.908 step 2): the ten-node quadratic tetrahedron — Stroud conical-product 3×3×3
//! integration, linear-elastic stiffness, consistent mass, stress/von Mises at volume coordinates and 6-node
//! face pressure with the Dunavant degree-4 triangle rule.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::many_single_char_names
)]

const EDGE: [[usize; 2]; 6] = [[0, 1], [1, 2], [0, 2], [0, 3], [1, 3], [2, 3]];
/// Faces of the element (corner indices, outward when the tet has positive volume).
pub const FACES: [[usize; 3]; 4] = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]];

struct Rule {
    n: [f64; 10],
    d_n: [f64; 30],
    w: f64,
}
fn shapes(x: f64, y: f64, z: f64) -> ([f64; 10], [f64; 30]) {
    let l = [1.0 - x - y - z, x, y, z];
    let dl = [[-1.0, -1.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut n = [0.0f64; 10];
    let mut dn = [0.0f64; 30];
    for i in 0..4 {
        n[i] = l[i] * (2.0 * l[i] - 1.0);
        for c in 0..3 {
            dn[3 * i + c] = (4.0 * l[i] - 1.0) * dl[i][c];
        }
    }
    for (k, &[i, j]) in EDGE.iter().enumerate() {
        n[4 + k] = 4.0 * l[i] * l[j];
        for c in 0..3 {
            dn[3 * (4 + k) + c] = 4.0 * (l[i] * dl[j][c] + l[j] * dl[i][c]);
        }
    }
    (n, dn)
}
fn rule() -> Vec<Rule> {
    let s = 0.6f64.sqrt();
    let gl3 = [[-s, 5.0 / 9.0], [0.0, 8.0 / 9.0], [s, 5.0 / 9.0]];
    let mut out = Vec::with_capacity(27);
    for &[a, wa] in &gl3 {
        for &[b, wb] in &gl3 {
            for &[c, wc] in &gl3 {
                let u = (a + 1.0) / 2.0;
                let v = (b + 1.0) / 2.0;
                let w = (c + 1.0) / 2.0;
                let x = u;
                let y = v * (1.0 - u);
                let z = w * (1.0 - u) * (1.0 - v);
                let ww = wa * wb * wc / 8.0 * (1.0 - u).powi(2) * (1.0 - v);
                let (n, d_n) = shapes(x, y, z);
                out.push(Rule { n, d_n, w: ww });
            }
        }
    }
    out
}
struct Jac {
    det: f64,
    inv: [f64; 9],
}
fn jacobian(x: &[f64], dn: &[f64; 30]) -> Jac {
    let mut j = [0.0f64; 9];
    for a in 0..10 {
        for r in 0..3 {
            for c in 0..3 {
                j[3 * r + c] += dn[3 * a + c] * x[3 * a + r];
            }
        }
    }
    let det = j[0] * (j[4] * j[8] - j[5] * j[7]) - j[1] * (j[3] * j[8] - j[5] * j[6]) + j[2] * (j[3] * j[7] - j[4] * j[6]);
    let inv = [
        (j[4] * j[8] - j[5] * j[7]) / det,
        (j[2] * j[7] - j[1] * j[8]) / det,
        (j[1] * j[5] - j[2] * j[4]) / det,
        (j[5] * j[6] - j[3] * j[8]) / det,
        (j[0] * j[8] - j[2] * j[6]) / det,
        (j[2] * j[3] - j[0] * j[5]) / det,
        (j[3] * j[7] - j[4] * j[6]) / det,
        (j[1] * j[6] - j[0] * j[7]) / det,
        (j[0] * j[4] - j[1] * j[3]) / det,
    ];
    Jac { det, inv }
}
fn gradients(dn: &[f64; 30], inv: &[f64; 9]) -> [f64; 30] {
    let mut g = [0.0f64; 30];
    for a in 0..10 {
        for c in 0..3 {
            g[3 * a + c] = dn[3 * a] * inv[c] + dn[3 * a + 1] * inv[3 + c] + dn[3 * a + 2] * inv[6 + c];
        }
    }
    g
}
/// Isotropic elasticity matrix (6×6).
pub fn d_matrix(e: f64, nu: f64) -> [[f64; 6]; 6] {
    let l = e * nu / ((1.0 + nu) * (1.0 - 2.0 * nu));
    let m = e / (2.0 * (1.0 + nu));
    [
        [l + 2.0 * m, l, l, 0.0, 0.0, 0.0],
        [l, l + 2.0 * m, l, 0.0, 0.0, 0.0],
        [l, l, l + 2.0 * m, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, m, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, m, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, m],
    ]
}
/// Volume with the curved (midside) geometry.
pub fn tet_volume(x: &[f64]) -> f64 {
    let sh = rule();
    let mut v = 0.0;
    for s in &sh {
        v += jacobian(x, &s.d_n).det * s.w;
    }
    v
}
/// Stiffness matrix (900, row-major 30×30).
pub fn tet_k(x: &[f64], e: f64, nu: f64) -> Vec<f64> {
    let d = d_matrix(e, nu);
    let sh = rule();
    let mut k = vec![0.0f64; 900];
    let mut b = [[0.0f64; 30]; 6];
    for s in &sh {
        let j = jacobian(x, &s.d_n);
        let w = j.det * s.w;
        let g = gradients(&s.d_n, &j.inv);
        for a in 0..10 {
            let gx = g[3 * a];
            let gy = g[3 * a + 1];
            let gz = g[3 * a + 2];
            b[0][3 * a] = gx;
            b[1][3 * a + 1] = gy;
            b[2][3 * a + 2] = gz;
            b[3][3 * a] = gy;
            b[3][3 * a + 1] = gx;
            b[4][3 * a + 1] = gz;
            b[4][3 * a + 2] = gy;
            b[5][3 * a] = gz;
            b[5][3 * a + 2] = gx;
        }
        let mut db = [[0.0f64; 30]; 6];
        for r in 0..6 {
            for kk in 0..6 {
                if d[r][kk] != 0.0 {
                    for jj in 0..30 {
                        db[r][jj] += d[r][kk] * b[kk][jj];
                    }
                }
            }
        }
        for i in 0..30 {
            for jj in 0..30 {
                let mut sum = 0.0;
                for kk in 0..6 {
                    sum += b[kk][i] * db[kk][jj];
                }
                k[i * 30 + jj] += sum * w;
            }
        }
    }
    k
}
/// Consistent mass matrix (900); `rho` in tonne/mm³.
pub fn tet_m(x: &[f64], rho: f64) -> Vec<f64> {
    let sh = rule();
    let mut m = vec![0.0f64; 900];
    for s in &sh {
        let w = jacobian(x, &s.d_n).det * s.w * rho;
        for a in 0..10 {
            for b in 0..10 {
                let mv = w * s.n[a] * s.n[b];
                for d in 0..3 {
                    m[(3 * a + d) * 30 + 3 * b + d] += mv;
                }
            }
        }
    }
    m
}
/// Stress [σx σy σz τxy τyz τzx] at volume coordinates `l = [L0 L1 L2 L3]`.
pub fn tet_stress(x: &[f64], u: &[f64], e: f64, nu: f64, l: [f64; 4]) -> [f64; 6] {
    let (_, dn) = shapes(l[1], l[2], l[3]);
    let j = jacobian(x, &dn);
    let g = gradients(&dn, &j.inv);
    let mut eps = [0.0f64; 6];
    for a in 0..10 {
        let gx = g[3 * a];
        let gy = g[3 * a + 1];
        let gz = g[3 * a + 2];
        let ux = u[3 * a];
        let uy = u[3 * a + 1];
        let uz = u[3 * a + 2];
        eps[0] += gx * ux;
        eps[1] += gy * uy;
        eps[2] += gz * uz;
        eps[3] += gy * ux + gx * uy;
        eps[4] += gz * uy + gy * uz;
        eps[5] += gz * ux + gx * uz;
    }
    let d = d_matrix(e, nu);
    let mut out = [0.0f64; 6];
    for r in 0..6 {
        let mut s = 0.0;
        for k in 0..6 {
            s += d[r][k] * eps[k];
        }
        out[r] = s;
    }
    out
}
/// von Mises stress from [σx σy σz τxy τyz τzx].
pub fn von_mises(s: [f64; 6]) -> f64 {
    (0.5 * ((s[0] - s[1]).powi(2) + (s[1] - s[2]).powi(2) + (s[2] - s[0]).powi(2)) + 3.0 * (s[3].powi(2) + s[4].powi(2) + s[5].powi(2)))
        .sqrt()
}
const T6: [[f64; 3]; 6] = [
    [0.445_948_490_915_965, 0.445_948_490_915_965, 0.223_381_589_678_011],
    [0.445_948_490_915_965, 0.108_103_018_168_07, 0.223_381_589_678_011],
    [0.108_103_018_168_07, 0.445_948_490_915_965, 0.223_381_589_678_011],
    [0.091_576_213_509_771, 0.091_576_213_509_771, 0.109_951_743_655_322],
    [0.091_576_213_509_771, 0.816_847_572_980_459, 0.109_951_743_655_322],
    [0.816_847_572_980_459, 0.091_576_213_509_771, 0.109_951_743_655_322],
];
fn tri6(a: f64, b: f64) -> ([f64; 6], [f64; 6], [f64; 6]) {
    let c = 1.0 - a - b;
    let l = [a, b, c];
    let n = [
        l[0] * (2.0 * l[0] - 1.0),
        l[1] * (2.0 * l[1] - 1.0),
        l[2] * (2.0 * l[2] - 1.0),
        4.0 * l[0] * l[1],
        4.0 * l[1] * l[2],
        4.0 * l[2] * l[0],
    ];
    let da = [4.0 * a - 1.0, 0.0, -(4.0 * c - 1.0), 4.0 * b, -4.0 * b, 4.0 * (c - a)];
    let db = [0.0, 4.0 * b - 1.0, -(4.0 * c - 1.0), 4.0 * a, 4.0 * (c - b), -4.0 * a];
    (n, da, db)
}
fn mid_of(i: usize, j: usize) -> usize {
    let a = i.min(j);
    let b = i.max(j);
    4 + EDGE.iter().position(|&[x, y]| x == a && y == b).unwrap_or(0)
}
/// Nodal forces (30) of pressure `p` (N/mm², positive pushing into the body) on face `f` (0..3).
pub fn face_load(x: &[f64], f: usize, p: f64) -> Vec<f64> {
    let c = FACES[f];
    let nodes = [c[0], c[1], c[2], mid_of(c[0], c[1]), mid_of(c[1], c[2]), mid_of(c[2], c[0])];
    let mut out = vec![0.0f64; 30];
    for &[a, b, w] in &T6 {
        let (sn, da, db) = tri6(a, b);
        let mut tu = [0.0f64; 3];
        let mut tv = [0.0f64; 3];
        for k in 0..6 {
            for d in 0..3 {
                tu[d] += da[k] * x[3 * nodes[k] + d];
                tv[d] += db[k] * x[3 * nodes[k] + d];
            }
        }
        let n = [tu[1] * tv[2] - tu[2] * tv[1], tu[2] * tv[0] - tu[0] * tv[2], tu[0] * tv[1] - tu[1] * tv[0]];
        for k in 0..6 {
            for d in 0..3 {
                out[3 * nodes[k] + d] += -p * sn[k] * n[d] * w * 0.5;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    #[test]
    fn tet10_oracle() {
        // oracle: node on app/fem/tet10.js
        let t = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 80.0, 0.0], [0.0, 0.0, 60.0]];
        let mut x = Vec::with_capacity(30);
        for p in &t {
            x.extend_from_slice(p);
        }
        for &[a, b] in &EDGE {
            for d in 0..3 {
                x.push((t[a][d] + t[b][d]) / 2.0);
            }
        }
        near(tet_volume(&x), 80000.00000000003, 1e-6);
        let k = tet_k(&x, 30000.0, 0.2);
        near(k[0], 420416.66666666686, 1e-5);
        near(k[1], 125000.00000000004, 1e-4);
        near(k[30], 125000.00000000004, 1e-4);
        for i in 0..900 {
            let r = i / 30;
            let c = i % 30;
            near(k[i], k[c * 30 + r], 1e-8);
        }
        let m = tet_m(&x, 7850e-12);
        near(m[0], 0.000008792000000000003, 1e-15);
        near(m[3 * 30 + 3], 0.00000628, 1e-15);
        near(m[3], 0.0000010466666666666658, 1e-16);
        near(m[30], 0.0, 1e-16);
        let sum: f64 = m.iter().sum();
        near(sum, 0.0018839999999999979, 1e-12);
        let mut u = [0.0f64; 30];
        for i in 0..30 {
            let sign = if i % 2 == 1 { 1.0 } else { -1.0 };
            u[i] = 0.001 * (i as f64 + 1.0) * sign;
        }
        let s = tet_stress(&x, &u, 30000.0, 0.2, [0.25, 0.25, 0.25, 0.25]);
        for (got, want) in
            s.iter().zip([-2.4374999999999982, -11.0, 16.812500000000004, 6.968750000000001, -1.6145833333333324, 5.791666666666666])
        {
            near(*got, want, 1e-9);
        }
        near(von_mises(s), 29.374279689750125, 1e-9);
        let s2 = tet_stress(&x, &u, 30000.0, 0.2, [0.1, 0.2, 0.3, 0.4]);
        for (got, want) in s2.iter().zip([
            -10.841666666666667,
            -18.366666666666674,
            8.258333333333328,
            11.012500000000003,
            2.0625000000000018,
            1.4000000000000001,
        ]) {
            near(*got, want, 1e-9);
        }
        near(von_mises(s2), 30.78360460537395, 1e-9);
        // face pressures: net force -p * area * outward normal
        let f0 = face_load(&x, 0, 0.5);
        near(f0[14], 666.6666666666652, 1e-6);
        near(f0[17], 666.6666666666653, 1e-6);
        near(f0[20], 666.6666666666661, 1e-6);
        near(f0[0], 0.0, 1e-9);
        let f1 = face_load(&x, 1, 0.5);
        near(f1[13], 499.9999999999995, 1e-6);
        near(f1[22], 499.99999999999886, 1e-6);
        near(f1[25], 499.9999999999989, 1e-6);
        let f2 = face_load(&x, 2, 0.5);
        near(f2[15], -399.99999999999966, 1e-6);
        near(f2[16], -499.99999999999955, 1e-6);
        near(f2[17], -666.6666666666661, 1e-6);
        let f3 = face_load(&x, 3, 0.5);
        near(f3[18], 399.99999999999915, 1e-6);
        near(f3[21], 399.99999999999966, 1e-6);
        near(f3[27], 399.99999999999915, 1e-6);
        let (n, dn) = shapes(0.2, 0.3, 0.1);
        for (got, want) in n.iter().zip([
            -0.07999999999999999,
            -0.12,
            -0.12,
            -0.08000000000000002,
            0.32000000000000006,
            0.24,
            0.48,
            0.16000000000000003,
            0.08000000000000002,
            0.12,
        ]) {
            near(*got, want, 1e-14);
        }
        for (got, want) in dn[..9].iter().zip([
            -0.6000000000000001,
            -0.6000000000000001,
            -0.6000000000000001,
            -0.19999999999999996,
            0.0,
            0.0,
            0.0,
            0.19999999999999996,
            0.0,
        ]) {
            near(*got, want, 1e-14);
        }
        let d = d_matrix(30000.0, 0.2);
        near(d[0][0], 33333.333333333336, 1e-9);
        near(d[0][1], 8333.333333333334, 1e-9);
        near(d[3][3], 12500.0, 1e-9);
        // curved midside node on the 0-1 edge
        let mut xc = x.clone();
        xc[3 * 4 + 2] = 8.0;
        near(tet_volume(&xc), 69333.33333333334, 1e-6);
        let kc = tet_k(&xc, 30000.0, 0.2);
        near(kc[0], 411163.0914168618, 1e-5);
        near(kc[1], 111333.71416136235, 1e-5);
        near(kc[2], 148444.95221514974, 1e-5);
        near(kc[3], 41481.481481481496, 1e-5);
        near(kc[4], 25000.000000000004, 1e-5);
    }
}
