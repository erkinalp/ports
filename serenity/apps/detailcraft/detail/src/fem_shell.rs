//! app/fem/shell.js (0.9 SU.908 step 1): the four-node flat shell of the frame FEM — membrane with Taylor
//! incompatible modes, MITC4 or DKQ plate bending, drilling penalty, consistent mass with lumped rotary inertia,
//! local/global transformation, resultants and uniform area loads.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

const G2: f64 = 0.577_350_269_189_625_8; // 1/sqrt(3)
const GP: [[f64; 2]; 4] = [[-G2, -G2], [G2, -G2], [G2, G2], [-G2, G2]];
const XI: [f64; 4] = [-1.0, 1.0, 1.0, -1.0];
const ETA: [f64; 4] = [-1.0, -1.0, 1.0, 1.0];
const SER_XI: [f64; 8] = [-1.0, 1.0, 1.0, -1.0, 0.0, 1.0, 0.0, -1.0];
const SER_ET: [f64; 8] = [-1.0, -1.0, 1.0, 1.0, -1.0, 0.0, 1.0, 0.0];

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit3(a: [f64; 3]) -> [f64; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}

/// The shell's local axes, corners in them, warp and area.
#[derive(Clone, Debug)]
pub struct ShellAxes {
    pub ex: [f64; 3],
    pub ey: [f64; 3],
    pub ez: [f64; 3],
    pub c: [f64; 3],
    pub xy: [[f64; 2]; 4],
    pub warp: f64,
    pub area: f64,
}
pub fn shell_axes(p: &[[f64; 3]; 4]) -> ShellAxes {
    let d1 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let d2 = [p[3][0] - p[1][0], p[3][1] - p[1][1], p[3][2] - p[1][2]];
    let ez = unit3(cross3(d1, d2));
    let mut ex = [p[1][0] - p[0][0] + p[2][0] - p[3][0], p[1][1] - p[0][1] + p[2][1] - p[3][1], p[1][2] - p[0][2] + p[2][2] - p[3][2]];
    let dz = ex[0] * ez[0] + ex[1] * ez[1] + ex[2] * ez[2];
    ex = unit3([ex[0] - dz * ez[0], ex[1] - dz * ez[1], ex[2] - dz * ez[2]]);
    let ey = cross3(ez, ex);
    let c = [
        (p[0][0] + p[1][0] + p[2][0] + p[3][0]) / 4.0,
        (p[0][1] + p[1][1] + p[2][1] + p[3][1]) / 4.0,
        (p[0][2] + p[1][2] + p[2][2] + p[3][2]) / 4.0,
    ];
    let mut xy = [[0.0; 2]; 4];
    let mut zz = [0.0; 4];
    for (i, q) in p.iter().enumerate() {
        let r = [q[0] - c[0], q[1] - c[1], q[2] - c[2]];
        xy[i] = [r[0] * ex[0] + r[1] * ex[1] + r[2] * ex[2], r[0] * ey[0] + r[1] * ey[1] + r[2] * ey[2]];
        zz[i] = r[0] * ez[0] + r[1] * ez[1] + r[2] * ez[2];
    }
    let diag = (d1[0] * d1[0] + d1[1] * d1[1] + d1[2] * d1[2]).sqrt().max((d2[0] * d2[0] + d2[1] * d2[1] + d2[2] * d2[2]).sqrt());
    let area = 0.5 * ((xy[2][0] - xy[0][0]) * (xy[3][1] - xy[1][1]) - (xy[3][0] - xy[1][0]) * (xy[2][1] - xy[0][1])).abs();
    let warp = zz.iter().map(|v| v.abs()).fold(0.0f64, f64::max) / if diag != 0.0 { diag } else { 1.0 };
    ShellAxes { ex, ey, ez, c, xy, warp, area }
}

struct Shape {
    n: [f64; 4],
    dr: [f64; 4],
    ds: [f64; 4],
}
fn shape(xi: f64, eta: f64) -> Shape {
    let mut n = [0.0; 4];
    let mut dr = [0.0; 4];
    let mut ds = [0.0; 4];
    for i in 0..4 {
        n[i] = 0.25 * (1.0 + XI[i] * xi) * (1.0 + ETA[i] * eta);
        dr[i] = 0.25 * XI[i] * (1.0 + ETA[i] * eta);
        ds[i] = 0.25 * ETA[i] * (1.0 + XI[i] * xi);
    }
    Shape { n, dr, ds }
}
struct Jac {
    det: f64,
    inv: [f64; 4],
}
fn jacobian(xy: &[[f64; 2]; 4], s: &Shape) -> Jac {
    let (mut a, mut b, mut c, mut d) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..4 {
        a += s.dr[i] * xy[i][0];
        b += s.dr[i] * xy[i][1];
        c += s.ds[i] * xy[i][0];
        d += s.ds[i] * xy[i][1];
    }
    let det = a * d - b * c;
    Jac { det, inv: [d / det, -b / det, -c / det, a / det] }
}
/// Gauss–Jordan inverse of a small row-major n×n matrix.
fn inv_small(mat: &[f64], n: usize) -> Vec<f64> {
    let mut a = vec![0.0f64; 2 * n * n];
    for i in 0..n {
        for j in 0..n {
            a[i * 2 * n + j] = mat[i * n + j];
            a[i * 2 * n + n + j] = if i == j { 1.0 } else { 0.0 };
        }
    }
    for c in 0..n {
        let mut p = c;
        for r in c + 1..n {
            if a[r * 2 * n + c].abs() > a[p * 2 * n + c].abs() {
                p = r;
            }
        }
        if p != c {
            for k in 0..2 * n {
                a.swap(c * 2 * n + k, p * 2 * n + k);
            }
        }
        let d = a[c * 2 * n + c];
        for k in 0..2 * n {
            a[c * 2 * n + k] /= d;
        }
        for r in 0..n {
            if r != c {
                let f = a[r * 2 * n + c];
                if f != 0.0 {
                    for k in 0..2 * n {
                        a[r * 2 * n + k] -= f * a[c * 2 * n + k];
                    }
                }
            }
        }
    }
    let mut out = vec![0.0f64; n * n];
    for i in 0..n {
        for j in 0..n {
            out[i * n + j] = a[i * 2 * n + n + j];
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ bending, MITC4
fn covariant(xy: &[[f64; 2]; 4], xi: f64, eta: f64) -> ([f64; 12], [f64; 12]) {
    let s = shape(xi, eta);
    let mut gr = [0.0f64; 12];
    let mut gs = [0.0f64; 12];
    let (mut xr, mut yr, mut xs, mut ys) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..4 {
        xr += s.dr[i] * xy[i][0];
        yr += s.dr[i] * xy[i][1];
        xs += s.ds[i] * xy[i][0];
        ys += s.ds[i] * xy[i][1];
    }
    for i in 0..4 {
        gr[3 * i] = s.dr[i];
        gr[3 * i + 1] = -yr * s.n[i];
        gr[3 * i + 2] = xr * s.n[i];
        gs[3 * i] = s.ds[i];
        gs[3 * i + 1] = -ys * s.n[i];
        gs[3 * i + 2] = xs * s.n[i];
    }
    (gr, gs)
}
fn bend_mitc4(xy: &[[f64; 2]; 4], e: f64, nu: f64, t: f64) -> Vec<f64> {
    let d = e * t.powi(3) / (12.0 * (1.0 - nu * nu));
    let g = e / (2.0 * (1.0 + nu));
    let gs = (5.0 / 6.0) * g * t;
    let (agr, _) = covariant(xy, 0.0, 1.0);
    let (cgr, _) = covariant(xy, 0.0, -1.0);
    let (_, bgs) = covariant(xy, -1.0, 0.0);
    let (_, dgs) = covariant(xy, 1.0, 0.0);
    let db = [[d, d * nu, 0.0], [d * nu, d, 0.0], [0.0, 0.0, d * (1.0 - nu) / 2.0]];
    let mut k = vec![0.0f64; 144];
    for &[xi, eta] in &GP {
        let s = shape(xi, eta);
        let j = jacobian(xy, &s);
        let w = j.det;
        let mut bb = [[0.0f64; 12]; 3];
        for i in 0..4 {
            let dx = j.inv[0] * s.dr[i] + j.inv[1] * s.ds[i];
            let dy = j.inv[2] * s.dr[i] + j.inv[3] * s.ds[i];
            bb[0][3 * i + 2] = dx;
            bb[1][3 * i + 1] = -dy;
            bb[2][3 * i + 2] = dy;
            bb[2][3 * i + 1] = -dx;
        }
        for a in 0..12 {
            for b in 0..12 {
                let mut sum = 0.0;
                for p in 0..3 {
                    for q in 0..3 {
                        sum += bb[p][a] * db[p][q] * bb[q][b];
                    }
                }
                k[a * 12 + b] += sum * w;
            }
        }
        let mut gr = [0.0f64; 12];
        let mut gs_r = [0.0f64; 12];
        for kk in 0..12 {
            gr[kk] = 0.5 * (1.0 + eta) * agr[kk] + 0.5 * (1.0 - eta) * cgr[kk];
            gs_r[kk] = 0.5 * (1.0 + xi) * dgs[kk] + 0.5 * (1.0 - xi) * bgs[kk];
        }
        let mut bs = [[0.0f64; 12]; 2];
        for kk in 0..12 {
            bs[0][kk] = j.inv[0] * gr[kk] + j.inv[1] * gs_r[kk];
            bs[1][kk] = j.inv[2] * gr[kk] + j.inv[3] * gs_r[kk];
        }
        for a in 0..12 {
            for b in 0..12 {
                k[a * 12 + b] += (bs[0][a] * bs[0][b] + bs[1][a] * bs[1][b]) * gs * w;
            }
        }
    }
    k
}
fn mitc_rows(xy: &[[f64; 2]; 4], xi: f64, eta: f64) -> ([[f64; 12]; 3], [[f64; 12]; 2]) {
    let (agr, _) = covariant(xy, 0.0, 1.0);
    let (cgr, _) = covariant(xy, 0.0, -1.0);
    let (_, bgs) = covariant(xy, -1.0, 0.0);
    let (_, dgs) = covariant(xy, 1.0, 0.0);
    let s = shape(xi, eta);
    let j = jacobian(xy, &s);
    let mut kap = [[0.0f64; 12]; 3];
    for i in 0..4 {
        let dx = j.inv[0] * s.dr[i] + j.inv[1] * s.ds[i];
        let dy = j.inv[2] * s.dr[i] + j.inv[3] * s.ds[i];
        kap[0][3 * i + 2] = -dx;
        kap[1][3 * i + 1] = dy;
        kap[2][3 * i + 2] = -dy;
        kap[2][3 * i + 1] = dx;
    }
    let mut gr = [0.0f64; 12];
    let mut gs = [0.0f64; 12];
    for k in 0..12 {
        gr[k] = 0.5 * (1.0 + eta) * agr[k] + 0.5 * (1.0 - eta) * cgr[k];
        gs[k] = 0.5 * (1.0 + xi) * dgs[k] + 0.5 * (1.0 - xi) * bgs[k];
    }
    let mut gam = [[0.0f64; 12]; 2];
    for k in 0..12 {
        gam[0][k] = j.inv[0] * gr[k] + j.inv[1] * gs[k];
        gam[1][k] = j.inv[2] * gr[k] + j.inv[3] * gs[k];
    }
    (kap, gam)
}

// ------------------------------------------------------------------------------------------------ bending, DKQ
struct Ser {
    #[allow(dead_code)]
    n: [f64; 8],
    dr: [f64; 8],
    ds: [f64; 8],
}
fn serendipity(xi: f64, eta: f64) -> Ser {
    let mut n = [0.0f64; 8];
    let mut dr = [0.0f64; 8];
    let mut ds = [0.0f64; 8];
    for i in 0..4 {
        let a = XI[i];
        let b = ETA[i];
        n[i] = 0.25 * (1.0 + a * xi) * (1.0 + b * eta) * (a * xi + b * eta - 1.0);
        dr[i] = 0.25 * a * (1.0 + b * eta) * (2.0 * a * xi + b * eta);
        ds[i] = 0.25 * b * (1.0 + a * xi) * (a * xi + 2.0 * b * eta);
    }
    for k in 4..8 {
        let a = SER_XI[k];
        let b = SER_ET[k];
        if a == 0.0 {
            n[k] = 0.5 * (1.0 - xi * xi) * (1.0 + b * eta);
            dr[k] = -xi * (1.0 + b * eta);
            ds[k] = 0.5 * b * (1.0 - xi * xi);
        } else {
            n[k] = 0.5 * (1.0 + a * xi) * (1.0 - eta * eta);
            dr[k] = 0.5 * a * (1.0 - eta * eta);
            ds[k] = -eta * (1.0 + a * xi);
        }
    }
    Ser { n, dr, ds }
}
/// 16 × 12 map from dofs [w θx θy]×4 to (ψx, ψy) at the eight serendipity nodes.
fn dkq_psi(xy: &[[f64; 2]; 4]) -> Vec<f64> {
    let mut r = vec![0.0f64; 16 * 12];
    let set = |r: &mut Vec<f64>, row: usize, col: usize, v: f64| {
        r[row * 12 + col] += v;
    };
    for i in 0..4 {
        set(&mut r, 2 * i, 3 * i + 2, -1.0);
        set(&mut r, 2 * i + 1, 3 * i + 1, 1.0);
    }
    for k in 0..4 {
        let i = k;
        let j = (k + 1) % 4;
        let dx = xy[j][0] - xy[i][0];
        let dy = xy[j][1] - xy[i][1];
        let l = (dx * dx + dy * dy).sqrt();
        let tx = dx / l;
        let ty = dy / l;
        let nx = -ty;
        let ny = tx;
        let m = 4 + k;
        for node in [i, j] {
            let ct = [(3 * node + 2, -tx), (3 * node + 1, ty)];
            let cn = [(3 * node + 2, -nx), (3 * node + 1, ny)];
            for &(c, v) in &ct {
                set(&mut r, 2 * m, c, -0.25 * v * tx);
                set(&mut r, 2 * m + 1, c, -0.25 * v * ty);
            }
            for &(c, v) in &cn {
                set(&mut r, 2 * m, c, 0.5 * v * nx);
                set(&mut r, 2 * m + 1, c, 0.5 * v * ny);
            }
        }
        set(&mut r, 2 * m, 3 * j, 1.5 / l * tx);
        set(&mut r, 2 * m + 1, 3 * j, 1.5 / l * ty);
        set(&mut r, 2 * m, 3 * i, -1.5 / l * tx);
        set(&mut r, 2 * m + 1, 3 * i, -1.5 / l * ty);
    }
    r
}
fn dkq_rows(xy: &[[f64; 2]; 4], xi: f64, eta: f64, r: &[f64]) -> ([[f64; 12]; 3], f64) {
    let s = shape(xi, eta);
    let j = jacobian(xy, &s);
    let q = serendipity(xi, eta);
    let mut kap = [[0.0f64; 12]; 3];
    for a in 0..8 {
        let dx = j.inv[0] * q.dr[a] + j.inv[1] * q.ds[a];
        let dy = j.inv[2] * q.dr[a] + j.inv[3] * q.ds[a];
        for k in 0..12 {
            let px = r[(2 * a) * 12 + k];
            let py = r[(2 * a + 1) * 12 + k];
            kap[0][k] += dx * px;
            kap[1][k] += dy * py;
            kap[2][k] += dy * px + dx * py;
        }
    }
    (kap, j.det)
}
fn bend_dkq(xy: &[[f64; 2]; 4], e: f64, nu: f64, t: f64) -> Vec<f64> {
    let d = e * t.powi(3) / (12.0 * (1.0 - nu * nu));
    let r = dkq_psi(xy);
    let db = [[d, d * nu, 0.0], [d * nu, d, 0.0], [0.0, 0.0, d * (1.0 - nu) / 2.0]];
    let mut k = vec![0.0f64; 144];
    for &[xi, eta] in &GP {
        let (kap, det) = dkq_rows(xy, xi, eta, &r);
        for a in 0..12 {
            for b in 0..12 {
                let mut sum = 0.0;
                for p in 0..3 {
                    for q in 0..3 {
                        sum += kap[p][a] * db[p][q] * kap[q][b];
                    }
                }
                k[a * 12 + b] += sum * det;
            }
        }
    }
    k
}

// ------------------------------------------------------------------------------------------------ membrane + drilling
struct Membrane {
    kc: Vec<f64>,
    kd: Vec<f64>,
    kai_kau: Vec<f64>,
    dm: [[f64; 3]; 3],
}
fn membrane(xy: &[[f64; 2]; 4], e: f64, nu: f64, t: f64, gamma: f64) -> Membrane {
    let c = e * t / (1.0 - nu * nu);
    let dm = [[c, c * nu, 0.0], [c * nu, c, 0.0], [0.0, 0.0, c * (1.0 - nu) / 2.0]];
    let s0 = shape(0.0, 0.0);
    let j0 = jacobian(xy, &s0);
    let mut kuu = vec![0.0f64; 64];
    let mut kua = vec![0.0f64; 32];
    let mut kaa = vec![0.0f64; 16];
    let mut kd = vec![0.0f64; 144];
    let g = e / (2.0 * (1.0 + nu));
    for &[xi, eta] in &GP {
        let s = shape(xi, eta);
        let j = jacobian(xy, &s);
        let w = j.det;
        let mut bu = [[0.0f64; 8]; 3];
        let mut dxs = [0.0f64; 4];
        let mut dys = [0.0f64; 4];
        for i in 0..4 {
            let dx = j.inv[0] * s.dr[i] + j.inv[1] * s.ds[i];
            let dy = j.inv[2] * s.dr[i] + j.inv[3] * s.ds[i];
            dxs[i] = dx;
            dys[i] = dy;
            bu[0][2 * i] = dx;
            bu[1][2 * i + 1] = dy;
            bu[2][2 * i] = dy;
            bu[2][2 * i + 1] = dx;
        }
        let sc = j0.det / j.det;
        let gx = [j0.inv[0] * (-2.0 * xi) * sc, j0.inv[1] * (-2.0 * eta) * sc];
        let gy = [j0.inv[2] * (-2.0 * xi) * sc, j0.inv[3] * (-2.0 * eta) * sc];
        let mut ba = [[0.0f64; 4]; 3];
        for m in 0..2 {
            ba[0][2 * m] = gx[m];
            ba[1][2 * m + 1] = gy[m];
            ba[2][2 * m] = gy[m];
            ba[2][2 * m + 1] = gx[m];
        }
        for p in 0..3 {
            for q in 0..3 {
                let dval = dm[p][q] * w;
                if dval == 0.0 {
                    continue;
                }
                for a in 0..8 {
                    for b in 0..8 {
                        kuu[a * 8 + b] += bu[p][a] * dval * bu[q][b];
                    }
                    for b in 0..4 {
                        kua[a * 4 + b] += bu[p][a] * dval * ba[q][b];
                    }
                }
                for a in 0..4 {
                    for b in 0..4 {
                        kaa[a * 4 + b] += ba[p][a] * dval * ba[q][b];
                    }
                }
            }
        }
        let mut row = [0.0f64; 12];
        for i in 0..4 {
            row[3 * i] = 0.5 * dys[i];
            row[3 * i + 1] = -0.5 * dxs[i];
            row[3 * i + 2] = s.n[i];
        }
        for a in 0..12 {
            for b in 0..12 {
                kd[a * 12 + b] += gamma * g * t * row[a] * row[b] * w;
            }
        }
    }
    let kai = inv_small(&kaa, 4);
    let mut kc = kuu.clone();
    let mut kai_kau = vec![0.0f64; 32];
    for i in 0..4 {
        for j in 0..8 {
            let mut sm = 0.0;
            for k in 0..4 {
                sm += kai[i * 4 + k] * kua[j * 4 + k];
            }
            kai_kau[i * 8 + j] = sm;
        }
    }
    for a in 0..8 {
        for b in 0..8 {
            let mut sm = 0.0;
            for k in 0..4 {
                sm += kua[a * 4 + k] * kai_kau[k * 8 + b];
            }
            kc[a * 8 + b] -= sm;
        }
    }
    Membrane { kc, kd, kai_kau, dm }
}

// ------------------------------------------------------------------------------------------------ the element
/// The shell element: global/local 24×24 stiffness, axes, condensation data and the material/bending parameters.
#[derive(Clone, Debug)]
pub struct ShellEl {
    pub k: Vec<f64>,
    pub loc: Vec<f64>,
    pub ax: ShellAxes,
    pub xy: [[f64; 2]; 4],
    pub kai_kau: Vec<f64>,
    pub dm: [[f64; 3]; 3],
    pub e: f64,
    pub nu: f64,
    pub t: f64,
    pub bending: String,
}
/// `shellK(P, E, nu, t, bending, gamma)`: global stiffness (576), local stiffness, axes and condensation data.
pub fn shell_k(p: &[[f64; 3]; 4], e: f64, nu: f64, t: f64, bending: &str, gamma: f64) -> ShellEl {
    let ax = shell_axes(p);
    let xy = ax.xy;
    let kb = if bending == "dkq" { bend_dkq(&xy, e, nu, t) } else { bend_mitc4(&xy, e, nu, t) };
    let mem = membrane(&xy, e, nu, t, gamma);
    let mut kl = vec![0.0f64; 576];
    for a in 0..4 {
        for b in 0..4 {
            for p in 0..2 {
                for q in 0..2 {
                    kl[(6 * a + p) * 24 + 6 * b + q] += mem.kc[(2 * a + p) * 8 + 2 * b + q];
                }
            }
            for p in 0..3 {
                for q in 0..3 {
                    kl[(6 * a + 2 + p) * 24 + 6 * b + 2 + q] += kb[(3 * a + p) * 12 + 3 * b + q];
                }
            }
            let map = [0usize, 1, 5];
            for p in 0..3 {
                for q in 0..3 {
                    kl[(6 * a + map[p]) * 24 + 6 * b + map[q]] += mem.kd[(3 * a + p) * 12 + 3 * b + q];
                }
            }
        }
    }
    let k = transform(&kl, &ax);
    ShellEl { k, loc: kl, ax, xy, kai_kau: mem.kai_kau, dm: mem.dm, e, nu, t, bending: bending.to_string() }
}
/// global = Tᵀ kl T, T = blockdiag(R) with R rows ex, ey, ez.
fn transform(kl: &[f64], ax: &ShellAxes) -> Vec<f64> {
    let r = [ax.ex, ax.ey, ax.ez];
    let mut tmp = vec![0.0f64; 576];
    for i in 0..24 {
        for jb in 0..8 {
            for c in 0..3 {
                let mut s = 0.0;
                for rr in 0..3 {
                    s += kl[i * 24 + 3 * jb + rr] * r[rr][c];
                }
                tmp[i * 24 + 3 * jb + c] = s;
            }
        }
    }
    let mut out = vec![0.0f64; 576];
    for ib in 0..8 {
        for c in 0..3 {
            for j in 0..24 {
                let mut s = 0.0;
                for rr in 0..3 {
                    s += r[rr][c] * tmp[(3 * ib + rr) * 24 + j];
                }
                out[(3 * ib + c) * 24 + j] = s;
            }
        }
    }
    out
}
/// The 24 global dofs in the element's local axes.
pub fn to_local(el: &ShellEl, ug: &[f64; 24]) -> [f64; 24] {
    let r = [el.ax.ex, el.ax.ey, el.ax.ez];
    let mut out = [0.0f64; 24];
    for b in 0..8 {
        for rr in 0..3 {
            out[3 * b + rr] = r[rr][0] * ug[3 * b] + r[rr][1] * ug[3 * b + 1] + r[rr][2] * ug[3 * b + 2];
        }
    }
    out
}

/// Consistent mass (576, global) of the shell; `rho_t` = density·thickness in tonne/mm³·mm.
pub fn shell_mass(p: &[[f64; 3]; 4], rho_t: f64, ax: Option<&ShellAxes>) -> Vec<f64> {
    let owned;
    let ax = match ax {
        Some(a) => a,
        None => {
            owned = shell_axes(p);
            &owned
        }
    };
    let xy = ax.xy;
    let mut ml = vec![0.0f64; 576];
    let gp3: [f64; 3] = [-0.774_596_669_241_483_4, 0.0, 0.774_596_669_241_483_4];
    for &xi in &gp3 {
        for &eta in &gp3 {
            let wx = |a: f64| if a == 0.0 { 8.0 / 9.0 } else { 5.0 / 9.0 };
            let w = wx(if xi.abs() < 1e-9 { 0.0 } else { 1.0 }) * wx(if eta.abs() < 1e-9 { 0.0 } else { 1.0 });
            let s = shape(xi, eta);
            let j = jacobian(&xy, &s);
            let f = rho_t * j.det * w;
            for a in 0..4 {
                for b in 0..4 {
                    let m = f * s.n[a] * s.n[b];
                    for d in 0..3 {
                        ml[(6 * a + d) * 24 + 6 * b + d] += m;
                    }
                }
            }
        }
    }
    transform(&ml, ax)
}
/// Rotary inertia of the plate (θx, θy), lumped: ρ t³/12 · A / 4 per corner.
pub fn rotary_lump(rho: f64, t: f64, area: f64) -> f64 {
    rho * t.powi(3) / 12.0 * area / 4.0
}

/// `shellResultants(el, ulocal24, xi, eta)` → [Nx Ny Nxy Mx My Mxy Qx Qy] in local axes.
pub fn shell_resultants(el: &ShellEl, ul: &[f64; 24], xi: f64, eta: f64) -> [f64; 8] {
    let xy = el.xy;
    let (e, nu, t) = (el.e, el.nu, el.t);
    let mut u = [0.0f64; 8];
    let mut b = [0.0f64; 12];
    for i in 0..4 {
        u[2 * i] = ul[6 * i];
        u[2 * i + 1] = ul[6 * i + 1];
        b[3 * i] = ul[6 * i + 2];
        b[3 * i + 1] = ul[6 * i + 3];
        b[3 * i + 2] = ul[6 * i + 4];
    }
    let mut al = [0.0f64; 4];
    for i in 0..4 {
        let mut s = 0.0;
        for j in 0..8 {
            s -= el.kai_kau[i * 8 + j] * u[j];
        }
        al[i] = s;
    }
    let s = shape(xi, eta);
    let j = jacobian(&xy, &s);
    let j0 = jacobian(&xy, &shape(0.0, 0.0));
    let sc = j0.det / j.det;
    let (mut ex, mut ey, mut gxy) = (0.0, 0.0, 0.0);
    for i in 0..4 {
        let dx = j.inv[0] * s.dr[i] + j.inv[1] * s.ds[i];
        let dy = j.inv[2] * s.dr[i] + j.inv[3] * s.ds[i];
        ex += dx * u[2 * i];
        ey += dy * u[2 * i + 1];
        gxy += dy * u[2 * i] + dx * u[2 * i + 1];
    }
    let g = [[j0.inv[0] * (-2.0 * xi) * sc, j0.inv[1] * (-2.0 * eta) * sc], [j0.inv[2] * (-2.0 * xi) * sc, j0.inv[3] * (-2.0 * eta) * sc]];
    for m in 0..2 {
        ex += g[0][m] * al[2 * m];
        ey += g[1][m] * al[2 * m + 1];
        gxy += g[1][m] * al[2 * m] + g[0][m] * al[2 * m + 1];
    }
    let dm = el.dm;
    let n = [dm[0][0] * ex + dm[0][1] * ey, dm[1][0] * ex + dm[1][1] * ey, dm[2][2] * gxy];
    let d = e * t.powi(3) / (12.0 * (1.0 - nu * nu));
    let mut kap = [0.0f64; 3];
    let mut gam = [0.0f64; 2];
    if el.bending == "dkq" {
        let r = dkq_psi(&xy);
        let (kr, _) = dkq_rows(&xy, xi, eta, &r);
        for p in 0..3 {
            for k in 0..12 {
                kap[p] += kr[p][k] * b[k];
            }
        }
    } else {
        let (kr, gr) = mitc_rows(&xy, xi, eta);
        for p in 0..3 {
            for k in 0..12 {
                kap[p] += kr[p][k] * b[k];
            }
        }
        for p in 0..2 {
            for k in 0..12 {
                gam[p] += gr[p][k] * b[k];
            }
        }
    }
    let g = e / (2.0 * (1.0 + nu));
    let gs = (5.0 / 6.0) * g * t;
    [n[0], n[1], n[2], d * (kap[0] + nu * kap[1]), d * (nu * kap[0] + kap[1]), d * (1.0 - nu) / 2.0 * kap[2], gs * gam[0], gs * gam[1]]
}

/// Nodal forces (24, global) of a uniform global force per unit area `q = [qx qy qz]`.
pub fn area_load(p: &[[f64; 3]; 4], q: [f64; 3]) -> [f64; 24] {
    let ax = shell_axes(p);
    let mut out = [0.0f64; 24];
    for &[xi, eta] in &GP {
        let s = shape(xi, eta);
        let j = jacobian(&ax.xy, &s);
        for i in 0..4 {
            for d in 0..3 {
                out[6 * i + d] += s.n[i] * q[d] * j.det;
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
    fn shell_oracle() {
        // oracle: node on app/fem/shell.js
        let p = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 700.0, 0.0], [0.0, 700.0, 0.0]];
        let ax = shell_axes(&p);
        assert_eq!(ax.ex, [1.0, 0.0, 0.0]);
        assert_eq!(ax.ey, [0.0, 1.0, 0.0]);
        assert_eq!(ax.ez, [0.0, 0.0, 1.0]);
        assert_eq!(ax.c, [500.0, 350.0, 0.0]);
        assert_eq!(ax.warp, 0.0);
        assert_eq!(ax.area, 700000.0);
        assert_eq!(ax.xy, [[-500.0, -350.0], [500.0, -350.0], [500.0, 350.0], [-500.0, 350.0]]);
        let mitc = shell_k(&p, 30000.0, 0.2, 200.0, "mitc4", 1e-3);
        near(mitc.k[0], 2336904.7619047617, 1e-6);
        near(mitc.k[7 * 24 + 7], 3384074.4047619053, 1e-6);
        near(mitc.k[2 * 24 + 2], 1478174.6031746033, 1e-6);
        near(mitc.k[3 * 24 + 3], 133392857142.85715, 1e-2);
        near(mitc.k[4 * 24 + 4], 130357142857.14291, 1e-2);
        near(mitc.k[5 * 24 + 5], 194444444.4444444, 1e-6);
        near(mitc.loc[0], 2336904.7619047617, 1e-6);
        near(mitc.loc[7 * 24 + 7], 3384074.4047619053, 1e-6);
        for (i, want) in
            [0.0, -0.03571428571428571, 0.0, 0.03571428571428571, 0.0, -0.03571428571428571, 0.0, 0.03571428571428571].iter().enumerate()
        {
            near(mitc.kai_kau[i], *want, 1e-15);
        }
        let dkq = shell_k(&p, 30000.0, 0.2, 200.0, "dkq", 1e-3);
        near(dkq.k[2 * 24 + 2], 360811.46744412056, 1e-6);
        near(dkq.k[3 * 24 + 3], 40168650793.650795, 1e-2);
        near(dkq.k[4 * 24 + 4], 20436507936.507946, 1e-2);
        let mut ug = [0.0f64; 24];
        for i in 0..24 {
            let sign = if i % 2 == 1 { 1.0 } else { -1.0 };
            ug[i] = 0.001 * (i as f64 + 1.0) * sign;
        }
        let ul = to_local(&mitc, &ug);
        near(ul[0], -0.001, 1e-15);
        near(ul[3], 0.004, 1e-15);
        near(ul[23], 0.024, 1e-15);
        let res = shell_resultants(&mitc, &ul, 0.2, -0.3);
        for (got, want) in res.iter().zip([
            10.628571428571423,
            96.85714285714286,
            -42.857142857142854,
            101785.71428571433,
            328928.5714285715,
            143571.4285714286,
            -25420.41666666667,
            -27115.47619047619,
        ]) {
            near(*got, want, 1e-6);
        }
        let res0 = shell_resultants(&mitc, &ul, 0.0, 0.0);
        for (got, want) in res0.iter().zip([
            21.42857142857143,
            107.14285714285715,
            -42.857142857142854,
            71428.57142857148,
            357142.85714285716,
            142857.1428571429,
            -29166.666666666668,
            -27119.047619047622,
        ]) {
            near(*got, want, 1e-6);
        }
        let resd = shell_resultants(&dkq, &ul, 0.2, -0.3);
        for (got, want) in resd.iter().zip([
            10.628571428571423,
            96.85714285714286,
            -42.857142857142854,
            267379.69387755106,
            -307317.53061224497,
            -61742.1428571429,
            0.0,
            0.0,
        ]) {
            near(*got, want, 1e-6);
        }
        let resd0 = shell_resultants(&dkq, &ul, 0.0, 0.0);
        near(resd0[5], -71000.00000000003, 1e-6);
        let m = shell_mass(&p, 7850e-12 * 200.0, None);
        near(m[0], 0.12211111111111114, 1e-15);
        near(m[6], 0.06105555555555555, 1e-15);
        near(m[7 * 24 + 7], 0.12211111111111113, 1e-15);
        near(m[3 * 24 + 3], 0.0, 1e-15);
        near(rotary_lump(7850e-12, 200.0, 700000.0), 915.8333333333334, 1e-9);
        let al = area_load(&p, [0.1, -0.2, 0.3]);
        near(al[0], 17500.0, 1e-6);
        near(al[1], -35000.0, 1e-6);
        near(al[2], 52499.99999999999, 1e-6);
        near(al[6], 17499.999999999996, 1e-6);
        near(al[14], 52500.0, 1e-6);
        // distorted warped quad
        let q = [[0.0, 0.0, 0.0], [1000.0, 50.0, 10.0], [950.0, 700.0, 20.0], [-30.0, 680.0, -15.0]];
        let axq = shell_axes(&q);
        near(axq.ex[0], 0.999117967651712, 1e-14);
        near(axq.ey[1], 0.9993731211964809, 1e-14);
        near(axq.ez[2], 0.9997370680432605, 1e-14);
        near(axq.warp, 0.005253567797110019, 1e-14);
        near(axq.area, 659923.5149810922, 1e-6);
        let eq = shell_k(&q, 30000.0, 0.2, 200.0, "mitc4", 1e-3);
        near(eq.k[0], 2261726.555942313, 1e-5);
        near(eq.k[1], 891181.8804264265, 1e-5);
        near(eq.k[12], -1606895.3300933198, 1e-5);
        near(eq.k[3 * 24 + 3], 130998160092.83188, 1e-2);
        near(eq.k[11 * 24 + 11], 246282370.31749994, 1e-5);
        let mq = shell_mass(&q, 7850e-12 * 200.0, None);
        near(mq[0], 0.11700438897083323, 1e-15);
        near(mq[6], 0.0578679173833728, 1e-15);
        near(mq[3 * 24 + 3], 0.0, 1e-15);
    }
}
