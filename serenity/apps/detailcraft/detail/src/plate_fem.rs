//! plate.js (0.8 SU.1056 step 1): the 4-node flat shell element — Mindlin–Reissner plate with MITC4 transverse
//! shear plus a membrane with Taylor's incompatible modes, its axes, stiffness, resultants and corner areas.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop
)]
use serde_json::{Value, json};

pub const SHEAR_K: f64 = 5.0 / 6.0;
const G: f64 = 0.5773502691896257;
const GAUSS: [[f64; 2]; 4] = [[-G, -G], [G, -G], [G, G], [-G, G]];
const XI: [f64; 4] = [-1.0, 1.0, 1.0, -1.0];
const ETA: [f64; 4] = [-1.0, -1.0, 1.0, 1.0];

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}
struct Shape {
    n: [f64; 4],
    dx: [f64; 4],
    de: [f64; 4],
}
fn shape(xi: f64, eta: f64) -> Shape {
    let mut n = [0.0; 4];
    let mut dx = [0.0; 4];
    let mut de = [0.0; 4];
    for i in 0..4 {
        n[i] = 0.25 * (1.0 + XI[i] * xi) * (1.0 + ETA[i] * eta);
        dx[i] = 0.25 * XI[i] * (1.0 + ETA[i] * eta);
        de[i] = 0.25 * ETA[i] * (1.0 + XI[i] * xi);
    }
    Shape { n, dx, de }
}
struct Jac {
    det: f64,
    inv: [f64; 4],
}
fn jac(xy: &[[f64; 2]; 4], s: &Shape) -> Jac {
    let (mut a, mut b, mut c, mut d) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..4 {
        a += s.dx[i] * xy[i][0];
        b += s.dx[i] * xy[i][1];
        c += s.de[i] * xy[i][0];
        d += s.de[i] * xy[i][1];
    }
    let det = a * d - b * c;
    Jac { det, inv: [d / det, -b / det, -c / det, a / det] }
}
/// The plate's axes and its corners in them.
#[derive(Clone, Debug)]
pub struct PlateAxes {
    pub ex: [f64; 3],
    pub ey: [f64; 3],
    pub ez: [f64; 3],
    pub c: [f64; 3],
    pub xy: [[f64; 2]; 4],
    pub order: [usize; 4],
    pub warp: f64,
    pub area: f64,
}
pub fn plate_axes(p: &[[f64; 3]; 4]) -> PlateAxes {
    let n0 =
        unit(cross([p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]], [p[3][0] - p[1][0], p[3][1] - p[1][1], p[3][2] - p[1][2]]));
    let (ex, ey, ez) = if n0[2].abs() > 0.999999 {
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])
    } else {
        let mut n = n0;
        let mut x = [-n[1], n[0], 0.0];
        if x[0] < -1e-9 || (x[0].abs() <= 1e-9 && x[1] < 0.0) {
            n = [-n[0], -n[1], -n[2]];
            x = [-x[0], -x[1], 0.0];
        }
        let ex = unit(x);
        let ez = n;
        let ey = cross(ez, ex);
        (ex, ey, ez)
    };
    let c = [
        (p[0][0] + p[1][0] + p[2][0] + p[3][0]) / 4.0,
        (p[0][1] + p[1][1] + p[2][1] + p[3][1]) / 4.0,
        (p[0][2] + p[1][2] + p[2][2] + p[3][2]) / 4.0,
    ];
    let mut loc = [[0.0; 3]; 4];
    for i in 0..4 {
        let d = [p[i][0] - c[0], p[i][1] - c[1], p[i][2] - c[2]];
        loc[i] = [dot(d, ex), dot(d, ey), dot(d, ez)];
    }
    let warp = loc.iter().map(|q| q[2].abs()).fold(0.0f64, f64::max);
    let mut a2 = 0.0;
    for i in 0..4 {
        let p0 = loc[i];
        let q = loc[(i + 1) % 4];
        a2 += p0[0] * q[1] - q[0] * p0[1];
    }
    let order = if a2 >= 0.0 { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
    let mut xy = [[0.0; 2]; 4];
    for i in 0..4 {
        xy[i] = [loc[order[i]][0], loc[order[i]][1]];
    }
    PlateAxes { ex, ey, ez, c, xy, order, warp, area: a2.abs() / 2.0 }
}
pub fn axes_json(ax: &PlateAxes) -> Value {
    json!({
        "ex": ax.ex, "ey": ax.ey, "ez": ax.ez, "c": ax.c,
        "xy": [[ax.xy[0][0], ax.xy[0][1]], [ax.xy[1][0], ax.xy[1][1]], [ax.xy[2][0], ax.xy[2][1]], [ax.xy[3][0], ax.xy[3][1]]],
        "order": ax.order, "warp": ax.warp, "area": ax.area
    })
}
fn d_mat(f: f64, nu: f64) -> [f64; 9] {
    let k = f / (1.0 - nu * nu);
    [k, k * nu, 0.0, k * nu, k, 0.0, 0.0, 0.0, k * (1.0 - nu) / 2.0]
}
#[derive(Clone, Debug)]
pub struct PlateEl {
    pub kg: Vec<f64>,
    pub kl: Vec<f64>,
    pub ax: PlateAxes,
    pub t: [f64; 9],
    pub thick: f64,
    pub e: f64,
    pub nu: f64,
    pub dm: [f64; 9],
    pub db: [f64; 9],
    pub ds: f64,
    pub r: Vec<f64>,
}
pub fn plate_stiffness(p: &[[f64; 3]; 4], e: f64, nu: f64, t: f64) -> PlateEl {
    let ax = plate_axes(p);
    let xy = &ax.xy;
    let gm = e / (2.0 * (1.0 + nu));
    let dm = d_mat(e * t, nu);
    let db = d_mat(e * t * t * t / 12.0, nu);
    let ds = SHEAR_K * gm * t;
    let mut kl = vec![0.0; 576];
    let mut kcc = vec![0.0; 64];
    let mut kci = vec![0.0; 32];
    let mut kii = vec![0.0; 16];
    let j0 = jac(xy, &shape(0.0, 0.0));
    for gp in &GAUSS {
        let s = shape(gp[0], gp[1]);
        let j = jac(xy, &s);
        let w = j.det;
        let mut bm = [0.0; 24];
        for i in 0..4 {
            let nx = j.inv[0] * s.dx[i] + j.inv[1] * s.de[i];
            let ny = j.inv[2] * s.dx[i] + j.inv[3] * s.de[i];
            bm[2 * i] = nx;
            bm[8 + 2 * i + 1] = ny;
            bm[16 + 2 * i] = ny;
            bm[16 + 2 * i + 1] = nx;
        }
        let sc = j0.det / j.det;
        let d1 = [-2.0 * gp[0], 0.0];
        let d2 = [0.0, -2.0 * gp[1]];
        let cart = |d: [f64; 2]| [sc * (j0.inv[0] * d[0] + j0.inv[1] * d[1]), sc * (j0.inv[2] * d[0] + j0.inv[3] * d[1])];
        let p1 = cart(d1);
        let p2 = cart(d2);
        let mut bi = [0.0; 12];
        bi[0] = p1[0];
        bi[1] = p2[0];
        bi[4 + 2] = p1[1];
        bi[4 + 3] = p2[1];
        bi[8] = p1[1];
        bi[9] = p2[1];
        bi[10] = p1[0];
        bi[11] = p2[0];
        let d_b = |b: &[f64], cols: usize, dm: &[f64; 9]| -> Vec<f64> {
            let mut o = vec![0.0; 3 * cols];
            for r in 0..3 {
                for c in 0..cols {
                    o[r * cols + c] = dm[r * 3] * b[c] + dm[r * 3 + 1] * b[cols + c] + dm[r * 3 + 2] * b[2 * cols + c];
                }
            }
            o
        };
        let dbm = d_b(&bm, 8, &dm);
        let dbi = d_b(&bi, 4, &dm);
        for a in 0..8 {
            for b in 0..8 {
                let mut v = 0.0;
                for r in 0..3 {
                    v += bm[r * 8 + a] * dbm[r * 8 + b];
                }
                kcc[a * 8 + b] += v * w;
            }
        }
        for a in 0..8 {
            for b in 0..4 {
                let mut v = 0.0;
                for r in 0..3 {
                    v += bm[r * 8 + a] * dbi[r * 4 + b];
                }
                kci[a * 4 + b] += v * w;
            }
        }
        for a in 0..4 {
            for b in 0..4 {
                let mut v = 0.0;
                for r in 0..3 {
                    v += bi[r * 4 + a] * dbi[r * 4 + b];
                }
                kii[a * 4 + b] += v * w;
            }
        }
    }
    let kii_inv = inv4(&kii);
    let mut r = vec![0.0; 32];
    for a in 0..4 {
        for b in 0..8 {
            let mut v = 0.0;
            for c in 0..4 {
                v += kii_inv[a * 4 + c] * kci[b * 4 + c];
            }
            r[a * 8 + b] = v;
        }
    }
    let mdof = |k: usize| 6 * (k >> 1) + (k & 1);
    for a in 0..8 {
        for b in 0..8 {
            let mut v = kcc[a * 8 + b];
            for c in 0..4 {
                v -= kci[a * 4 + c] * r[c * 8 + b];
            }
            kl[mdof(a) * 24 + mdof(b)] += v;
        }
    }
    let tie = tying(xy);
    let pdof = |k: usize| 6 * (k / 3) + 2 + (k % 3);
    for gp in &GAUSS {
        let s = shape(gp[0], gp[1]);
        let j = jac(xy, &s);
        let w = j.det;
        let bb = bend_b(&s, &j);
        let bs = shear_b(&tie, &j, gp[0], gp[1]);
        for a in 0..12 {
            for b in 0..12 {
                let mut v = 0.0;
                for rr in 0..3 {
                    v += bb[rr * 12 + a] * (db[rr * 3] * bb[b] + db[rr * 3 + 1] * bb[12 + b] + db[rr * 3 + 2] * bb[24 + b]);
                }
                v += ds * (bs[a] * bs[b] + bs[12 + a] * bs[12 + b]);
                if v != 0.0 {
                    kl[pdof(a) * 24 + pdof(b)] += v * w;
                }
            }
        }
    }
    let tr = [ax.ex[0], ax.ex[1], ax.ex[2], ax.ey[0], ax.ey[1], ax.ey[2], ax.ez[0], ax.ez[1], ax.ez[2]];
    let kg = transform(&kl, &tr);
    PlateEl { kg, kl, ax, t: tr, thick: t, e, nu, dm, db, ds, r }
}
fn bend_b(s: &Shape, j: &Jac) -> [f64; 36] {
    let mut b = [0.0; 36];
    for i in 0..4 {
        let nx = j.inv[0] * s.dx[i] + j.inv[1] * s.de[i];
        let ny = j.inv[2] * s.dx[i] + j.inv[3] * s.de[i];
        let cx = 3 * i + 1;
        let cy = 3 * i + 2;
        b[cy] += nx;
        b[12 + cx] -= ny;
        b[24 + cy] += ny;
        b[24 + cx] -= nx;
    }
    b
}
struct Tie {
    xi_b: [f64; 12],
    xi_t: [f64; 12],
    et_l: [f64; 12],
    et_r: [f64; 12],
}
fn tying(xy: &[[f64; 2]; 4]) -> Tie {
    let row = |xi: f64, eta: f64, dir: usize| -> [f64; 12] {
        let s = shape(xi, eta);
        let d = if dir == 0 { &s.dx } else { &s.de };
        let (mut xd, mut yd) = (0.0, 0.0);
        for i in 0..4 {
            xd += d[i] * xy[i][0];
            yd += d[i] * xy[i][1];
        }
        let mut r = [0.0; 12];
        for i in 0..4 {
            r[3 * i] = d[i];
            r[3 * i + 2] += xd * s.n[i];
            r[3 * i + 1] -= yd * s.n[i];
        }
        r
    };
    Tie { xi_b: row(0.0, -1.0, 0), xi_t: row(0.0, 1.0, 0), et_l: row(-1.0, 0.0, 1), et_r: row(1.0, 0.0, 1) }
}
fn shear_b(tie: &Tie, j: &Jac, xi: f64, eta: f64) -> [f64; 24] {
    let mut b = [0.0; 24];
    for k in 0..12 {
        let gx = 0.5 * (1.0 - eta) * tie.xi_b[k] + 0.5 * (1.0 + eta) * tie.xi_t[k];
        let ge = 0.5 * (1.0 - xi) * tie.et_l[k] + 0.5 * (1.0 + xi) * tie.et_r[k];
        b[k] = j.inv[0] * gx + j.inv[1] * ge;
        b[12 + k] = j.inv[2] * gx + j.inv[3] * ge;
    }
    b
}
fn inv4(m: &[f64]) -> Vec<f64> {
    let mut a = vec![vec![0.0; 8]; 4];
    for i in 0..4 {
        for j in 0..4 {
            a[i][j] = m[i * 4 + j];
            a[i][4 + j] = if i == j { 1.0 } else { 0.0 };
        }
    }
    for c in 0..4 {
        let mut p = c;
        for r in (c + 1)..4 {
            if a[r][c].abs() > a[p][c].abs() {
                p = r;
            }
        }
        a.swap(c, p);
        let d = a[c][c];
        for j in 0..8 {
            a[c][j] /= d;
        }
        for r in 0..4 {
            if r != c && a[r][c] != 0.0 {
                let f = a[r][c];
                for j in 0..8 {
                    a[r][j] -= f * a[c][j];
                }
            }
        }
    }
    let mut o = vec![0.0; 16];
    for i in 0..4 {
        for j in 0..4 {
            o[i * 4 + j] = a[i][4 + j];
        }
    }
    o
}
fn transform(kl: &[f64], r: &[f64; 9]) -> Vec<f64> {
    let mut kg = vec![0.0; 576];
    for bi in 0..8 {
        for bj in 0..8 {
            for rr in 0..3 {
                for q in 0..3 {
                    let mut s = 0.0;
                    for a in 0..3 {
                        let ra = r[a * 3 + rr];
                        if ra == 0.0 {
                            continue;
                        }
                        for b in 0..3 {
                            s += ra * kl[(bi * 3 + a) * 24 + bj * 3 + b] * r[b * 3 + q];
                        }
                    }
                    kg[(bi * 3 + rr) * 24 + bj * 3 + q] = s;
                }
            }
        }
    }
    kg
}
/// Local dofs (24) from the element's global dofs (24, corners in `order`).
pub fn to_local(el: &PlateEl, ug: &[f64]) -> Vec<f64> {
    let r = &el.t;
    let mut ul = vec![0.0; 24];
    for b in 0..8 {
        for a in 0..3 {
            ul[b * 3 + a] = r[a * 3] * ug[b * 3] + r[a * 3 + 1] * ug[b * 3 + 1] + r[a * 3 + 2] * ug[b * 3 + 2];
        }
    }
    ul
}
/// Resultants `[Nx, Ny, Nxy, Mx, My, Mxy, Qx, Qy]` at `(xi, eta)` from the local dofs.
pub fn plate_resultants(el: &PlateEl, ul: &[f64], xi: f64, eta: f64) -> [f64; 8] {
    let xy = el.ax.xy;
    let s = shape(xi, eta);
    let j = jac(&xy, &s);
    let j0 = jac(&xy, &shape(0.0, 0.0));
    let mut um = [0.0; 8];
    for i in 0..4 {
        um[2 * i] = ul[6 * i];
        um[2 * i + 1] = ul[6 * i + 1];
    }
    let mut alpha = [0.0; 4];
    for a in 0..4 {
        let mut v = 0.0;
        for b in 0..8 {
            v -= el.r[a * 8 + b] * um[b];
        }
        alpha[a] = v;
    }
    let (mut ex, mut ey, mut gxy) = (0.0, 0.0, 0.0);
    for i in 0..4 {
        let nx = j.inv[0] * s.dx[i] + j.inv[1] * s.de[i];
        let ny = j.inv[2] * s.dx[i] + j.inv[3] * s.de[i];
        ex += nx * um[2 * i];
        ey += ny * um[2 * i + 1];
        gxy += ny * um[2 * i] + nx * um[2 * i + 1];
    }
    let sc = j0.det / j.det;
    let cart = |d: [f64; 2]| [sc * (j0.inv[0] * d[0] + j0.inv[1] * d[1]), sc * (j0.inv[2] * d[0] + j0.inv[3] * d[1])];
    let p1 = cart([-2.0 * xi, 0.0]);
    let p2 = cart([0.0, -2.0 * eta]);
    ex += p1[0] * alpha[0] + p2[0] * alpha[1];
    ey += p1[1] * alpha[2] + p2[1] * alpha[3];
    gxy += p1[1] * alpha[0] + p2[1] * alpha[1] + p1[0] * alpha[2] + p2[0] * alpha[3];
    let d = &el.dm;
    let nx = d[0] * ex + d[1] * ey;
    let ny = d[3] * ex + d[4] * ey;
    let nxy = d[8] * gxy;
    let mut up = [0.0; 12];
    for i in 0..4 {
        up[3 * i] = ul[6 * i + 2];
        up[3 * i + 1] = ul[6 * i + 3];
        up[3 * i + 2] = ul[6 * i + 4];
    }
    let bb = bend_b(&s, &j);
    let bs = shear_b(&tying(&xy), &j, xi, eta);
    let mut k = [0.0; 3];
    for r in 0..3 {
        let mut v = 0.0;
        for c in 0..12 {
            v += bb[r * 12 + c] * up[c];
        }
        k[r] = v;
    }
    let mut g = [0.0; 2];
    for r in 0..2 {
        let mut v = 0.0;
        for c in 0..12 {
            v += bs[r * 12 + c] * up[c];
        }
        g[r] = v;
    }
    let db = &el.db;
    let mx = -(db[0] * k[0] + db[1] * k[1]);
    let my = -(db[3] * k[0] + db[4] * k[1]);
    let mxy = -db[8] * k[2];
    [nx, ny, nxy, mx, my, mxy, el.ds * g[0], el.ds * g[1]]
}
/// The four Gauss points' resultants (order of `GAUSS`).
pub fn plate_gauss_resultants(el: &PlateEl, ul: &[f64]) -> [[f64; 8]; 4] {
    let mut out = [[0.0; 8]; 4];
    for (i, gp) in GAUSS.iter().enumerate() {
        out[i] = plate_resultants(el, ul, gp[0], gp[1]);
    }
    out
}
/// Gauss-point values → corner values (bilinear extrapolation through the 2 × 2 points).
pub fn extrapolate(gv: &[[f64; 8]; 4]) -> [[f64; 8]; 4] {
    let s3 = 3.0f64.sqrt();
    let mut out = [[0.0; 8]; 4];
    for n in 0..4 {
        let xi = XI[n] * s3;
        let eta = ETA[n] * s3;
        let mut w = [0.0; 4];
        for (k, gp) in GAUSS.iter().enumerate() {
            w[k] = 0.25 * (1.0 + gp[0].signum() * xi) * (1.0 + gp[1].signum() * eta);
        }
        for c in 0..8 {
            let mut s = 0.0;
            for k in 0..4 {
                s += w[k] * gv[k][c];
            }
            out[n][c] = s;
        }
    }
    out
}
/// The four Gauss points in plate axes (relative to the plate's centre).
pub fn gauss_points(ax: &PlateAxes) -> [[f64; 2]; 4] {
    let mut out = [[0.0; 2]; 4];
    for (k, gp) in GAUSS.iter().enumerate() {
        let s = shape(gp[0], gp[1]);
        for c in 0..2 {
            let mut t = 0.0;
            for i in 0..4 {
                t += s.n[i] * ax.xy[i][c];
            }
            out[k][c] = t;
        }
    }
    out
}
/// `∫ Nᵢ dA` for each corner (in `order`).
pub fn corner_areas(ax: &PlateAxes) -> [f64; 4] {
    let mut out = [0.0; 4];
    for gp in &GAUSS {
        let s = shape(gp[0], gp[1]);
        let j = jac(&ax.xy, &s);
        for i in 0..4 {
            out[i] += s.n[i] * j.det;
        }
    }
    out
}

fn arr(v: &Value, n: usize) -> Vec<f64> {
    let a: Vec<f64> = v.as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    let mut o = vec![0.0; n];
    for (i, x) in a.into_iter().take(n).enumerate() {
        o[i] = x;
    }
    o
}
impl PlateEl {
    /// The element as the JS object's own shape (`kg`, `kl`, `ax`, `T`, `E`, `nu`, `t`, `Dm`, `Db`, `Ds`, `R`).
    pub fn to_json(&self) -> Value {
        json!({
            "kg": self.kg, "kl": self.kl, "ax": axes_json(&self.ax),
            "T": self.t, "E": self.e, "nu": self.nu, "t": self.thick, "Dm": self.dm, "Db": self.db, "Ds": self.ds, "R": self.r
        })
    }
    /// Rebuild an element stored in that shape.
    pub fn from_json(v: &Value) -> Option<PlateEl> {
        let axv = v.get("ax")?;
        let a3 = |k: &str| -> [f64; 3] {
            let a = arr(axv.get(k).unwrap_or(&Value::Null), 3);
            [a[0], a[1], a[2]]
        };
        let c = arr(axv.get("c").unwrap_or(&Value::Null), 3);
        let mut xy = [[0.0; 2]; 4];
        for i in 0..4 {
            if let Some(p) = axv.get("xy").and_then(|x| x.get(i)) {
                let a = arr(p, 2);
                xy[i] = [a[0], a[1]];
            }
        }
        let mut order = [0usize; 4];
        for (i, x) in axv.get("order").and_then(Value::as_array).into_iter().flatten().enumerate().take(4) {
            order[i] = x.as_u64().unwrap_or(0) as usize;
        }
        let ax = PlateAxes {
            ex: a3("ex"),
            ey: a3("ey"),
            ez: a3("ez"),
            c: [c[0], c[1], c[2]],
            xy,
            order,
            warp: axv.get("warp").and_then(Value::as_f64).unwrap_or(0.0),
            area: axv.get("area").and_then(Value::as_f64).unwrap_or(0.0),
        };
        let mut t = [0.0; 9];
        for (i, x) in arr(v.get("T").unwrap_or(&Value::Null), 9).into_iter().enumerate() {
            t[i] = x;
        }
        let mut dm = [0.0; 9];
        for (i, x) in arr(v.get("Dm").unwrap_or(&Value::Null), 9).into_iter().enumerate() {
            dm[i] = x;
        }
        let mut db = [0.0; 9];
        for (i, x) in arr(v.get("Db").unwrap_or(&Value::Null), 9).into_iter().enumerate() {
            db[i] = x;
        }
        Some(PlateEl {
            kg: arr(v.get("kg").unwrap_or(&Value::Null), 576),
            kl: arr(v.get("kl").unwrap_or(&Value::Null), 576),
            ax,
            t,
            thick: v.get("t").and_then(Value::as_f64).unwrap_or(0.0),
            e: v.get("E").and_then(Value::as_f64).unwrap_or(0.0),
            nu: v.get("nu").and_then(Value::as_f64).unwrap_or(0.0),
            dm,
            db,
            ds: v.get("Ds").and_then(Value::as_f64).unwrap_or(0.0),
            r: arr(v.get("R").unwrap_or(&Value::Null), 32),
        })
    }
}
/// Rebuild plate axes stored as `axes_json`.
pub fn axes_from_json(v: &Value) -> Option<PlateAxes> {
    let el = PlateEl::from_json(&json!({ "ax": v }))?;
    Some(el.ax)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plate_axes_stiffness_and_resultants_oracle() {
        let p = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 700.0, 0.0], [0.0, 700.0, 0.0]];
        let ax = plate_axes(&p);
        assert_eq!(ax.xy[0], [-500.0, -350.0]);
        assert_eq!(ax.xy[2], [500.0, 350.0]);
        assert_eq!(ax.order, [0, 1, 2, 3]);
        assert_eq!(ax.warp, 0.0);
        assert!((ax.area - 700000.0).abs() < 1e-9);
        let el = plate_stiffness(&p, 30000.0, 0.2, 150.0);
        let near = |a: f64, b: f64, t: f64| assert!((a - b).abs() <= t, "{a} vs {b}");
        near(el.kg[0], 1752455.3571428575, 1e-6);
        near(el.kg[1], 703125.0000000001, 1e-6);
        near(el.kg[7], -234375.00000000006, 1e-6);
        near(el.kg[144], -413169.6428571432, 1e-6);
        near(el.kl[5], 0.0, 1e-9);
        near(el.kl[100], 94870721726.19052, 1e-2);
        near(el.r[7], 0.03571428571428571, 1e-12);
        let mut ul = [0.0; 24];
        for i in 0..24 {
            let s = if i % 3 != 0 { 1.0 } else { -1.0 };
            ul[i] = 0.001 * (i as f64 + 1.0) * s;
        }
        let r = plate_resultants(&el, &ul, 0.0, 0.0);
        let want = [
            16.071428571428573,
            80.35714285714286,
            -32.14285714285714,
            -30133.928571428583,
            -150669.64285714284,
            -60267.85714285715,
            21875.000000000004,
            20339.285714285717,
        ];
        for i in 0..8 {
            near(r[i], want[i], 1e-6);
        }
        let gv = plate_gauss_resultants(&el, &ul);
        near(gv[1][4], -113264.304546364, 1e-4);
        let ex = extrapolate(&gv);
        near(ex[2][3], 37667.410714286, 1e-4);
        near(ex[0][6], 12509.375, 1e-6);
        let gp = gauss_points(&ax);
        near(gp[0][0], -288.6751345948129, 1e-9);
        near(gp[0][1], -202.07259421636905, 1e-9);
        let ca = corner_areas(&ax);
        near(ca[0], 175000.0, 1e-6);
    }
    #[test]
    fn distorted_quad_oracle() {
        let p2 = [[0.0, 0.0, 10.0], [1200.0, 50.0, -20.0], [1150.0, 650.0, 15.0], [-30.0, 700.0, -5.0]];
        let ax = plate_axes(&p2);
        let near = |a: f64, b: f64, t: f64| assert!((a - b).abs() <= t, "{a} vs {b}");
        near(ax.ex[0], 0.9635179096299407, 1e-9);
        near(ax.ez[2], 0.9998767970113126, 1e-9);
        near(ax.warp, 12.855558818716878, 1e-9);
        near(ax.area, 773595.3092541344, 1e-6);
        near(ax.xy[0][0], -652.5157399104987, 1e-9);
        let el = plate_stiffness(&p2, 25000.0, 0.15, 80.0);
        near(el.kg[0], 781580.6163620156, 1e-5);
        near(el.kg[1], 288453.54072716995, 1e-5);
        near(el.kg[27], -2347969.20027976, 1e-4);
        near(el.kg[300], 813870.3066830756, 1e-4);
        near(el.kg[575], 11390382.727635963, 1e-3);
        let mut ul = [0.0; 24];
        for i in 0..24 {
            ul[i] = 1e-4 * ((i * 7 % 13) as f64 - 6.0);
        }
        let r = plate_resultants(&el, &ul, 0.3, -0.4);
        let want = [
            0.2664690432119309,
            -2.3977398416534714,
            0.4199677514085747,
            -527.9328883291561,
            -1383.5410762982096,
            -449.89956119379224,
            -32.39204891244424,
            14.737280123017777,
        ];
        for i in 0..8 {
            near(r[i], want[i], 1e-9);
        }
        let ul2 = to_local(&el, &ul);
        near(ul2[0], -0.000551346359399355, 1e-15);
        near(ul2[1], 0.00024905803349399656, 1e-15);
    }
}
