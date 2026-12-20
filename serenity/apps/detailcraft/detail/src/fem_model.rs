//! app/fem/model.js (0.9 SU.908): assemble and solve a mixed beam/shell/solid model — beam stiffness from the frame
//! solver (`localK`, `axesOf`), beams with end releases (static condensation + Guyan mass), shell and tet10
//! elements, springs, rigid links, rigid diaphragms, prescribed fix values, lumped masses; reduced COO→CSR
//! assembly, IC(0)-PCG static solve with reactions, subspace-iteration modal with Rayleigh–Ritz, and element results.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

use crate::fem_linalg::{Coo, Csr, Ic0, PcgOpts, Prec, csr_mul, jacobi_eig, pcg, solve_dense};
use crate::fem_shell::{ShellAxes, area_load, rotary_lump, shell_axes, shell_k, shell_mass, shell_resultants, to_local};
use crate::fem_tet10::{face_load, tet_k, tet_m, tet_stress, von_mises};
use crate::frame_model::axes_of;
use crate::frame_solve::local_k;
use serde_json::Value;

pub const NOTE: &str = "Not a code check; your engineer reviews the results.";
const RHO: f64 = 1e-12;

fn gf(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn gu(v: &Value, k: &str) -> usize {
    v.get(k).and_then(Value::as_u64).unwrap_or(0) as usize
}
fn p3(v: &Value) -> [f64; 3] {
    let q = v.as_array();
    [
        q.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
        q.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        q.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
    ]
}
fn arr3(v: &Value) -> [f64; 3] {
    [
        v.get(0).and_then(Value::as_f64).unwrap_or(0.0),
        v.get(1).and_then(Value::as_f64).unwrap_or(0.0),
        v.get(2).and_then(Value::as_f64).unwrap_or(0.0),
    ]
}

/// Member local axes from `frame-model.js`.
#[derive(Clone, Debug)]
pub struct Axes {
    pub l: f64,
    pub ex: [f64; 3],
    pub ey: [f64; 3],
    pub ez: [f64; 3],
}
fn axes(pi: [f64; 3], pj: [f64; 3], roll: f64) -> Axes {
    let a = axes_of(pi, pj, roll);
    Axes {
        l: gf(&a, "L"),
        ex: arr3(a.get("ex").unwrap_or(&Value::Null)),
        ey: arr3(a.get("ey").unwrap_or(&Value::Null)),
        ez: arr3(a.get("ez").unwrap_or(&Value::Null)),
    }
}

fn beam_mass(rho: f64, a: f64, ip: f64, l: f64) -> Vec<f64> {
    let mut m = vec![0.0f64; 144];
    let r = rho * RHO;
    let mut put = |i: usize, j: usize, v: f64| {
        m[i * 12 + j] += v;
    };
    let ax = r * a * l / 6.0;
    put(0, 0, 2.0 * ax);
    put(0, 6, ax);
    put(6, 0, ax);
    put(6, 6, 2.0 * ax);
    let tr = r * ip * l / 6.0;
    put(3, 3, 2.0 * tr);
    put(3, 9, tr);
    put(9, 3, tr);
    put(9, 9, 2.0 * tr);
    let c = r * a * l / 420.0;
    let l2 = l * l;
    let b = [
        [156.0, 22.0 * l, 54.0, -13.0 * l],
        [22.0 * l, 4.0 * l2, 13.0 * l, -3.0 * l2],
        [54.0, 13.0 * l, 156.0, -22.0 * l],
        [-13.0 * l, -3.0 * l2, -22.0 * l, 4.0 * l2],
    ];
    let yp = [1usize, 5, 7, 11];
    let zp = [2usize, 4, 8, 10];
    for a in 0..4 {
        for b2 in 0..4 {
            put(yp[a], yp[b2], c * b[a][b2]);
            let sg = if a % 2 != b2 % 2 { -1.0 } else { 1.0 };
            put(zp[a], zp[b2], c * b[a][b2] * sg);
        }
    }
    m
}
/// The 12×12 block-diagonal rotation matrix of a beam (rows ex, ey, ez per node).
pub fn beam_t(ax: &Axes) -> Vec<f64> {
    let mut t = vec![0.0f64; 144];
    let rows = [ax.ex, ax.ey, ax.ez];
    for b in 0..4 {
        for r in 0..3 {
            for c in 0..3 {
                t[(3 * b + r) * 12 + 3 * b + c] = rows[r][c];
            }
        }
    }
    t
}
/// `Tᵀ k T`.
pub fn congruent(k: &[f64], t: &[f64], n: usize) -> Vec<f64> {
    let mut tmp = vec![0.0f64; n * n];
    let mut out = vec![0.0f64; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut s = 0.0;
            for m in 0..n {
                s += k[i * n + m] * t[m * n + j];
            }
            tmp[i * n + j] = s;
        }
    }
    for i in 0..n {
        for j in 0..n {
            let mut s = 0.0;
            for m in 0..n {
                s += t[m * n + i] * tmp[m * n + j];
            }
            out[i * n + j] = s;
        }
    }
    out
}
/// Released local dofs `rel` taken out of a 12×12 stiffness (static condensation) and mass (Guyan reduction).
pub fn guyan(k: &[f64], m: Option<&[f64]>, rel: &[usize]) -> Result<(Vec<f64>, Option<Vec<f64>>), String> {
    if rel.is_empty() {
        return Ok((k.to_vec(), m.map(|v| v.to_vec())));
    }
    let n = 12usize;
    let r = rel.len();
    let keep: Vec<usize> = (0..n).filter(|i| !rel.contains(i)).collect();
    let mut kbb = vec![0.0f64; r * r];
    for a in 0..r {
        for b in 0..r {
            kbb[a * r + b] = k[rel[a] * n + rel[b]];
        }
    }
    let mut t = vec![0.0f64; n * n];
    for &c in &keep {
        t[c * n + c] = 1.0;
        let rhs: Vec<f64> = (0..r).map(|a| -k[rel[a] * n + c]).collect();
        let x = solve_dense(&kbb, &rhs, r).ok_or_else(|| "release: a member is freed at both ends in the same way".to_string())?;
        for a in 0..r {
            t[rel[a] * n + c] = x[a];
        }
    }
    Ok((congruent(k, &t, n), m.map(|mm| congruent(mm, &t, n))))
}

/// Element kind in the mixed model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElKind {
    Beam,
    Shell,
    Solid,
}
/// One assembled element: its reduced-model dofs, matrix (and local stiffness/mass where needed) plus geometry.
#[derive(Clone, Debug)]
pub struct Element {
    pub kind: ElKind,
    pub idx: usize,
    pub dofs: Vec<usize>,
    pub k: Vec<f64>,
    pub m: Option<Vec<f64>>,
    pub kl: Option<Vec<f64>>,
    pub ax: Option<Axes>,
    pub rel: Vec<usize>,
    pub x: Vec<f64>,
}
fn elements(model: &Value) -> Vec<Element> {
    let p: Vec<[f64; 3]> = model.get("nodes").and_then(Value::as_array).into_iter().flatten().map(p3).collect();
    let mut out = Vec::new();
    for (bi, b) in model.get("beams").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let i = gu(b, "i");
        let j = gu(b, "j");
        let pi = p.get(i).copied().unwrap_or([0.0; 3]);
        let pj = p.get(j).copied().unwrap_or([0.0; 3]);
        let ax = axes(pi, pj, gf(b, "roll"));
        let mut dofs = Vec::new();
        for n in [i, j] {
            for d in 0..6 {
                dofs.push(6 * n + d);
            }
        }
        let mut rel = Vec::new();
        if let Some(r) = b.get("rel").filter(|v| !v.is_null()) {
            for (d, v) in r.get("i").and_then(Value::as_array).into_iter().flatten().enumerate() {
                if v.as_bool().unwrap_or(false) {
                    rel.push(d);
                }
            }
            for (d, v) in r.get("j").and_then(Value::as_array).into_iter().flatten().enumerate() {
                if v.as_bool().unwrap_or(false) {
                    rel.push(6 + d);
                }
            }
        }
        let e = gf(b, "E");
        let g = gf(b, "G");
        let a = gf(b, "A");
        let iy = gf(b, "Iy");
        let iz = gf(b, "Iz");
        let jj = gf(b, "J");
        let rho = gf(b, "rho");
        let lk = local_k(e, g, a, iy, iz, jj, ax.l);
        let lm = if rho != 0.0 { Some(beam_mass(rho, a, iy + iz, ax.l)) } else { None };
        let (kl, ml) = guyan(&lk, lm.as_deref(), &rel).unwrap_or_else(|_| (lk.clone(), lm.clone()));
        let k = congruent(&kl, &beam_t(&ax), 12);
        let m = if rho != 0.0 { ml.map(|mm| congruent(&mm, &beam_t(&ax), 12)) } else { None };
        out.push(Element { kind: ElKind::Beam, idx: bi, dofs, k, m, kl: Some(kl), ax: Some(ax), rel, x: Vec::new() });
    }
    for (si, s) in model.get("shells").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let ns: Vec<usize> = s.get("n").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
        let mut pts = [[0.0f64; 3]; 4];
        let mut dofs = Vec::new();
        for (a, &n) in ns.iter().take(4).enumerate() {
            pts[a] = p.get(n).copied().unwrap_or([0.0; 3]);
        }
        for &n in &ns {
            for d in 0..6 {
                dofs.push(6 * n + d);
            }
        }
        let e = gf(s, "E");
        let nu = gf(s, "nu");
        let t = gf(s, "t");
        let rho = gf(s, "rho");
        let bending = s.get("bending").and_then(Value::as_str).unwrap_or("mitc4");
        let el = shell_k(&pts, e, nu, t, bending, 1e-3);
        let k = el.k.clone();
        let m = if rho != 0.0 {
            let ax: ShellAxes = shell_axes(&pts);
            let mut mm = shell_mass(&pts, rho * RHO * t, Some(&ax));
            let r = rotary_lump(rho * RHO, t, ax.area);
            for i in 0..4 {
                for d in 3..5 {
                    mm[(6 * i + d) * 24 + 6 * i + d] += r;
                }
            }
            Some(mm)
        } else {
            None
        };
        out.push(Element { kind: ElKind::Shell, idx: si, dofs, k, m, kl: None, ax: None, rel: Vec::new(), x: Vec::new() });
    }
    for (ti, s) in model.get("solids").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let ns: Vec<usize> = s.get("n").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
        let mut x = vec![0.0f64; 30];
        let mut dofs = Vec::new();
        for (a, &n) in ns.iter().enumerate() {
            let q = p.get(n).copied().unwrap_or([0.0; 3]);
            if a < 10 {
                x[3 * a] = q[0];
                x[3 * a + 1] = q[1];
                x[3 * a + 2] = q[2];
            }
            for d in 0..3 {
                dofs.push(6 * n + d);
            }
        }
        let e = gf(s, "E");
        let nu = gf(s, "nu");
        let rho = gf(s, "rho");
        let k = tet_k(&x, e, nu);
        let m = if rho != 0.0 { Some(tet_m(&x, rho * RHO)) } else { None };
        out.push(Element { kind: ElKind::Solid, idx: ti, dofs, k, m, kl: None, ax: None, rel: Vec::new(), x });
    }
    out
}

/// The reduced model: CSR K/M, full→reduced map, slave link terms, held and stiff flags.
#[derive(Clone, Debug)]
pub struct Sys {
    pub model: Value,
    pub el: Vec<Element>,
    pub nn: usize,
    pub ndof: usize,
    pub red: Vec<i32>,
    pub slave: Vec<Option<Vec<(usize, f64)>>>,
    pub held: Vec<bool>,
    pub stiff: Vec<bool>,
    pub k: Csr,
    pub m: Option<Csr>,
}
pub fn expand_terms(sys: &Sys, d: usize) -> Vec<(usize, f64)> {
    match &sys.slave[d] {
        Some(terms) => terms.iter().filter_map(|&(m, c)| if sys.red[m] >= 0 { Some((sys.red[m] as usize, c)) } else { None }).collect(),
        None => {
            if sys.red[d] >= 0 {
                vec![(sys.red[d] as usize, 1.0)]
            } else {
                Vec::new()
            }
        }
    }
}
/// Assemble the mixed model; `mass` false skips the mass matrix (M = None).
pub fn build(model: &Value, mass: bool) -> Result<Sys, String> {
    let p: Vec<[f64; 3]> = model.get("nodes").and_then(Value::as_array).into_iter().flatten().map(p3).collect();
    let nn = p.len();
    let el = elements(model);
    let mut stiff = vec![false; 6 * nn];
    for e in &el {
        for (a, &d) in e.dofs.iter().enumerate() {
            if !e.rel.contains(&a) && d < stiff.len() {
                stiff[d] = true;
            }
        }
    }
    let springs = model.get("springs").and_then(Value::as_array).cloned().unwrap_or_default();
    for sp in &springs {
        let d = 6 * gu(sp, "node") + gu(sp, "dof");
        if d < stiff.len() {
            stiff[d] = true;
        }
    }
    let mut held = vec![false; 6 * nn];
    let fixes = model.get("fix").and_then(Value::as_array).cloned().unwrap_or_default();
    for f in &fixes {
        let node = gu(f, "node");
        for d in f.get("dofs").and_then(Value::as_array).into_iter().flatten() {
            let d = d.as_u64().unwrap_or(0) as usize;
            if 6 * node + d < held.len() {
                held[6 * node + d] = true;
            }
        }
    }
    let mut slave: Vec<Option<Vec<(usize, f64)>>> = vec![None; 6 * nn];
    for r in model.get("rigid").and_then(Value::as_array).into_iter().flatten() {
        let master = gu(r, "master");
        let a = p.get(master).copied().unwrap_or([0.0; 3]);
        for sn in r.get("slaves").and_then(Value::as_array).into_iter().flatten() {
            let s = sn.as_u64().unwrap_or(0) as usize;
            let b = p.get(s).copied().unwrap_or([0.0; 3]);
            let rv = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            for d in 0..6 {
                if 6 * s + d < held.len() && held[6 * s + d] {
                    return Err(format!("rigid: slave node {s} has a held dof"));
                }
            }
            let c: [[(usize, f64); 3]; 6] = [
                [(6 * master, 1.0), (6 * master + 4, rv[2]), (6 * master + 5, -rv[1])],
                [(6 * master + 1, 1.0), (6 * master + 5, rv[0]), (6 * master + 3, -rv[2])],
                [(6 * master + 2, 1.0), (6 * master + 3, rv[1]), (6 * master + 4, -rv[0])],
                [(6 * master + 3, 1.0), (0, 0.0), (0, 0.0)],
                [(6 * master + 4, 1.0), (0, 0.0), (0, 0.0)],
                [(6 * master + 5, 1.0), (0, 0.0), (0, 0.0)],
            ];
            let mut terms = [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for (d, row) in c.iter().enumerate() {
                terms[d] = row.iter().filter(|&&(_, cc)| cc != 0.0 || row.len() == 1).copied().collect();
            }
            for d in 0..6 {
                if 6 * s + d < slave.len() {
                    slave[6 * s + d] = Some(std::mem::take(&mut terms[d]));
                }
            }
        }
    }
    for dg in model.get("diaphragms").and_then(Value::as_array).into_iter().flatten() {
        let nodes: Vec<usize> =
            dg.get("nodes").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
        let free: Vec<usize> = nodes
            .into_iter()
            .filter(|&n| {
                let ok = [0usize, 1, 5].iter().all(|&d| {
                    let i = 6 * n + d;
                    i < held.len() && !held[i] && slave[i].is_none() && stiff[i]
                });
                ok
            })
            .collect();
        if free.len() < 2 {
            continue;
        }
        let m = free[0];
        let a = p.get(m).copied().unwrap_or([0.0; 3]);
        for &s in &free[1..] {
            let b = p.get(s).copied().unwrap_or([0.0; 3]);
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            if 6 * s + 5 < slave.len() {
                slave[6 * s] = Some(vec![(6 * m, 1.0), (6 * m + 5, -dy)]);
                slave[6 * s + 1] = Some(vec![(6 * m + 1, 1.0), (6 * m + 5, dx)]);
                slave[6 * s + 5] = Some(vec![(6 * m + 5, 1.0)]);
            }
        }
    }
    let mut red = vec![-1i32; 6 * nn];
    let mut nr = 0usize;
    for d in 0..6 * nn {
        if stiff[d] && !held[d] && slave[d].is_none() {
            red[d] = nr as i32;
            nr += 1;
        }
    }
    let mut sys = Sys {
        model: model.clone(),
        el,
        nn,
        ndof: nr,
        red,
        slave,
        held,
        stiff,
        k: Csr { n: nr, ptr: vec![0; nr + 1], col: Vec::new(), val: Vec::new() },
        m: None,
    };
    let mut kc = Coo::new(nr);
    let mut mc = Coo::new(nr);
    for e in &sys.el {
        scatter(&sys, &mut kc, &e.dofs, &e.k);
        if mass {
            if let Some(m) = &e.m {
                scatter(&sys, &mut mc, &e.dofs, m);
            }
        }
    }
    for sp in &springs {
        let r = expand_terms(&sys, 6 * gu(sp, "node") + gu(sp, "dof"));
        for &(ra, ca) in &r {
            kc.add(ra, ra, gf(sp, "k") * ca * ca);
        }
    }
    if mass {
        for q in model.get("masses").and_then(Value::as_array).into_iter().flatten() {
            let node = gu(q, "node");
            let mv = q.get("m").and_then(Value::as_array).cloned().unwrap_or_default();
            for d in 0..3 {
                let val = mv.get(d).and_then(Value::as_f64).unwrap_or(0.0);
                if val != 0.0 {
                    let e = expand_terms(&sys, 6 * node + d);
                    for &(ra, ca) in &e {
                        for &(rb, cb) in &e {
                            mc.add(ra, rb, ca * cb * val);
                        }
                    }
                }
            }
        }
    }
    sys.k = kc.to_csr();
    if mass {
        sys.m = Some(mc.to_csr());
    }
    Ok(sys)
}
fn scatter(sys: &Sys, c: &mut Coo, dofs: &[usize], ke: &[f64]) {
    let n = dofs.len();
    for a in 0..n {
        let ea = expand_terms(sys, dofs[a]);
        if ea.is_empty() {
            continue;
        }
        for b in 0..n {
            let v = ke[a * n + b];
            if v == 0.0 {
                continue;
            }
            let eb = expand_terms(sys, dofs[b]);
            for &(ra, ca) in &ea {
                for &(rb, cb) in &eb {
                    c.add(ra, rb, ca * cb * v);
                }
            }
        }
    }
}
/// Full-dof vector from a reduced one (held/unstiffened dofs 0, slaves from their masters).
pub fn expand_full(sys: &Sys, u: &[f64]) -> Vec<f64> {
    let mut full = vec![0.0f64; 6 * sys.nn];
    for d in 0..full.len() {
        if sys.red[d] >= 0 {
            full[d] = u.get(sys.red[d] as usize).copied().unwrap_or(0.0);
        }
    }
    for d in 0..full.len() {
        if let Some(terms) = &sys.slave[d] {
            let mut s = 0.0;
            for &(m, c) in terms {
                s += c * full[m];
            }
            full[d] = s;
        }
    }
    full
}
fn reduced_load(sys: &Sys, f_full: &[f64]) -> Vec<f64> {
    let mut f = vec![0.0f64; sys.ndof];
    for d in 0..f_full.len() {
        if f_full[d] != 0.0 {
            for (r, c) in expand_terms(sys, d) {
                f[r] += c * f_full[d];
            }
        }
    }
    f
}
/// Global load vector (6·nodes) from nodal/area/pressure/gravity loads.
pub fn load_vector(sys: &Sys, loads: &Value) -> Vec<f64> {
    let model = &sys.model;
    let nodes: Vec<[f64; 3]> = model.get("nodes").and_then(Value::as_array).into_iter().flatten().map(p3).collect();
    let mut f = vec![0.0f64; 6 * sys.nn];
    for l in loads.get("nodal").and_then(Value::as_array).into_iter().flatten() {
        let node = gu(l, "node");
        let fv = l.get("F").and_then(Value::as_array).cloned().unwrap_or_default();
        for d in 0..6 {
            if 6 * node + d < f.len() {
                f[6 * node + d] += fv.get(d).and_then(Value::as_f64).unwrap_or(0.0);
            }
        }
    }
    for l in loads.get("area").and_then(Value::as_array).into_iter().flatten() {
        let si = gu(l, "shell");
        let Some(s) = model.get("shells").and_then(Value::as_array).and_then(|a| a.get(si)) else { continue };
        let ns: Vec<usize> = s.get("n").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
        let mut pts = [[0.0f64; 3]; 4];
        for (a, &n) in ns.iter().take(4).enumerate() {
            pts[a] = nodes.get(n).copied().unwrap_or([0.0; 3]);
        }
        let q = arr3(l.get("q").unwrap_or(&Value::Null));
        let fa = area_load(&pts, q);
        for (i, &n) in ns.iter().enumerate() {
            for d in 0..3 {
                if 6 * n + d < f.len() {
                    f[6 * n + d] += fa.get(6 * i + d).copied().unwrap_or(0.0);
                }
            }
        }
    }
    for l in loads.get("pressure").and_then(Value::as_array).into_iter().flatten() {
        let si = gu(l, "solid");
        let Some(s) = model.get("solids").and_then(Value::as_array).and_then(|a| a.get(si)) else { continue };
        let Some(e) = sys.el.iter().find(|q| q.kind == ElKind::Solid && q.idx == si) else { continue };
        let face = gu(l, "face");
        let p = gf(l, "p");
        let ff = face_load(&e.x, face, p);
        let ns: Vec<usize> = s.get("n").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
        for (a, &n) in ns.iter().enumerate() {
            for d in 0..3 {
                if 6 * n + d < f.len() {
                    f[6 * n + d] += ff.get(3 * a + d).copied().unwrap_or(0.0);
                }
            }
        }
    }
    if let Some(g) = loads.get("gravity").and_then(Value::as_array) {
        for e in &sys.el {
            let Some(m) = &e.m else { continue };
            let n = e.dofs.len();
            let mut gv = vec![0.0f64; n];
            for (i, &d) in e.dofs.iter().enumerate() {
                gv[i] = g.get(d % 6).and_then(Value::as_f64).unwrap_or(0.0);
            }
            for a in 0..n {
                let mut s = 0.0;
                for b in 0..n {
                    s += m[a * n + b] * gv[b] * 1000.0;
                }
                if e.dofs[a] < f.len() {
                    f[e.dofs[a]] += s;
                }
            }
        }
    }
    f
}
/// Static solve options (JS defaults: tol 1e-10, prec ic0, maxIter 0 = auto).
#[derive(Clone, Debug)]
pub struct StaticOpts {
    pub tol: f64,
    pub prec: Prec,
    pub max_iter: usize,
}
impl Default for StaticOpts {
    fn default() -> Self {
        StaticOpts { tol: 1e-10, prec: Prec::Ic0, max_iter: 0 }
    }
}
/// Static solution: reduced/full displacements, load vector, factor shift, PCG stats and reactions.
#[derive(Clone, Debug)]
pub struct StaticSol {
    pub u: Vec<f64>,
    pub full: Vec<f64>,
    pub f: Vec<f64>,
    pub shift: f64,
    pub iter: usize,
    pub rel: f64,
    pub ok: bool,
    pub bytes: usize,
    pub reactions: Vec<f64>,
}
/// Solve `K u = F` with prescribed held values moved to the right-hand side.
pub fn solve_static(sys: &Sys, loads: &Value, o: &StaticOpts) -> Result<StaticSol, String> {
    let f = load_vector(sys, loads);
    let mut u0 = vec![0.0f64; 6 * sys.nn];
    let mut any = false;
    for fx in sys.model.get("fix").and_then(Value::as_array).into_iter().flatten() {
        let Some(vals) = fx.get("values").and_then(Value::as_array) else { continue };
        let node = gu(fx, "node");
        for (i, d) in fx.get("dofs").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let d = d.as_u64().unwrap_or(0) as usize;
            let v = vals.get(i).and_then(Value::as_f64).unwrap_or(0.0);
            if v != 0.0 && 6 * node + d < u0.len() {
                u0[6 * node + d] = v;
                any = true;
            }
        }
    }
    let mut fr = f.clone();
    if any {
        let r = reactions(sys, &u0, None, true);
        for d in 0..fr.len() {
            fr[d] = f[d] - r[d];
        }
    }
    let red_f = reduced_load(sys, &fr);
    let r = pcg(&sys.k, &red_f, &PcgOpts { tol: o.tol, max_iter: o.max_iter, prec: o.prec, x0: None, factor: None })?;
    let mut full = expand_full(sys, &r.x);
    if any {
        for d in 0..full.len() {
            if sys.held[d] {
                full[d] = u0[d];
            }
        }
    }
    let reac = reactions(sys, &full, Some(&f), false);
    Ok(StaticSol {
        u: r.x,
        full,
        f,
        shift: r.factor.map(|q| q.shift).unwrap_or(0.0),
        iter: r.iter,
        rel: r.rel,
        ok: r.ok,
        bytes: r.bytes,
        reactions: reac,
    })
}
/// Reactions at held dofs (or all dofs with `all`): summed element forces minus applied loads.
pub fn reactions(sys: &Sys, full: &[f64], f: Option<&[f64]>, all: bool) -> Vec<f64> {
    let mut r = vec![0.0f64; 6 * sys.nn];
    for e in &sys.el {
        let k = &e.k;
        let n = e.dofs.len();
        for a in 0..n {
            let mut s = 0.0;
            for b in 0..n {
                let d = e.dofs[b];
                if d < full.len() {
                    s += k[a * n + b] * full[d];
                }
            }
            let d = e.dofs[a];
            if d < r.len() {
                r[d] += s;
            }
        }
    }
    for sp in sys.model.get("springs").and_then(Value::as_array).into_iter().flatten() {
        let d = 6 * gu(sp, "node") + gu(sp, "dof");
        if d < r.len() {
            r[d] += gf(sp, "k") * full[d];
        }
    }
    let mut out = vec![0.0f64; 6 * sys.nn];
    for d in 0..out.len() {
        if all {
            out[d] = r[d];
        } else if sys.held[d] {
            out[d] = r[d] - f.map(|v| v.get(d).copied().unwrap_or(0.0)).unwrap_or(0.0);
        }
    }
    out
}

/// Modal options (JS defaults: tol 1e-9, maxIter 60, extra 0, cgTol 1e-12).
#[derive(Clone, Debug)]
pub struct ModalOpts {
    pub tol: f64,
    pub max_iter: usize,
    pub extra: usize,
    pub cg_tol: f64,
}
impl Default for ModalOpts {
    fn default() -> Self {
        ModalOpts { tol: 1e-9, max_iter: 60, extra: 0, cg_tol: 1e-12 }
    }
}
/// Mode results: angular frequencies, Hz frequencies, mass-normalised full-dof mode shapes, iterations and flag.
#[derive(Clone, Debug)]
pub struct Modal {
    pub omega: Vec<f64>,
    pub freq_hz: Vec<f64>,
    pub modes: Vec<Vec<f64>>,
    pub iter: usize,
    pub ok: bool,
}
/// Subspace iteration (K⁻¹M steps by IC(0)-PCG) with a Rayleigh–Ritz step for the lowest `n_modes`.
pub fn modal(sys: &Sys, n_modes: usize, o: &ModalOpts) -> Result<Modal, String> {
    let n = sys.ndof;
    let m = sys.m.as_ref().ok_or_else(|| "modal: no mass matrix".to_string())?;
    let q = n.min(n_modes + if o.extra != 0 { o.extra } else { 4.max(n_modes) });
    let mut seed: u32 = 12345;
    let rnd = |seed: &mut u32| -> f64 {
        // JS evaluates `(seed * 1103515245 + 12345) >>> 0` in doubles (rounded once past 2^53), then ToUint32
        let prod = (*seed as f64) * 1_103_515_245.0 + 12345.0;
        let r = prod % 4_294_967_296.0;
        *seed = if r < 0.0 { (r + 4_294_967_296.0) as u32 } else { r as u32 };
        (*seed as f64) / 4_294_967_296.0 - 0.5
    };
    let mut x: Vec<Vec<f64>> = (0..q).map(|_| (0..n).map(|_| rnd(&mut seed)).collect()).collect();
    let mut tmp = vec![0.0f64; n];
    let mut x2 = Vec::with_capacity(q);
    for xv in &x {
        csr_mul(m, xv, &mut tmp);
        x2.push(tmp.clone());
    }
    x = x2;
    let dot_m = |a: &[f64], b: &[f64], m: &Csr, tmp: &mut [f64]| -> f64 {
        csr_mul(m, b, tmp);
        let mut s = 0.0;
        for i in 0..a.len() {
            s += a[i] * tmp[i];
        }
        s
    };
    let mut factor: Option<Ic0> = None;
    let mut prev_vals: Option<Vec<f64>> = None;
    let mut iters = 0usize;
    let mut vals: Vec<f64> = Vec::new();
    let mut modes: Vec<Vec<f64>> = Vec::new();
    let mut ok = false;
    while iters < o.max_iter {
        let mut y = Vec::with_capacity(q);
        for xv in &x {
            csr_mul(m, xv, &mut tmp);
            let rhs = tmp.clone();
            let r = pcg(&sys.k, &rhs, &PcgOpts { tol: o.cg_tol, max_iter: 0, prec: Prec::Ic0, x0: None, factor: factor.clone() })?;
            if r.factor.is_some() {
                factor = r.factor.clone();
            }
            y.push(r.x);
        }
        let mut aa = vec![0.0f64; q * q];
        let mut bb = vec![0.0f64; q * q];
        let mut ky = Vec::with_capacity(q);
        let mut my = Vec::with_capacity(q);
        for yv in &y {
            let mut ko = vec![0.0f64; n];
            csr_mul(&sys.k, yv, &mut ko);
            ky.push(ko);
            let mut mo = vec![0.0f64; n];
            csr_mul(m, yv, &mut mo);
            my.push(mo);
        }
        for i in 0..q {
            for j in i..q {
                let mut a = 0.0;
                let mut b = 0.0;
                for k in 0..n {
                    a += y[i][k] * ky[j][k];
                    b += y[i][k] * my[j][k];
                }
                aa[i * q + j] = a;
                aa[j * q + i] = a;
                bb[i * q + j] = b;
                bb[j * q + i] = b;
            }
        }
        let (eb_vals, eb_vecs) = jacobi_eig(&bb, q);
        let keep: Vec<usize> = (0..q).filter(|&i| eb_vals[i] > 1e-12 * eb_vals[q - 1]).collect();
        let mm = keep.len();
        let mut ss = vec![0.0f64; mm * mm];
        let w: Vec<Vec<f64>> = keep.iter().map(|&i| eb_vecs[i].iter().map(|v| v / eb_vals[i].sqrt()).collect()).collect();
        for a in 0..mm {
            for b in 0..mm {
                let mut s = 0.0;
                for i in 0..q {
                    for j in 0..q {
                        s += w[a][i] * aa[i * q + j] * w[b][j];
                    }
                }
                ss[a * mm + b] = s;
            }
        }
        let (es_vals, es_vecs) = jacobi_eig(&ss, mm);
        vals = es_vals.iter().take(n_modes).cloned().collect();
        modes = es_vecs
            .iter()
            .take(q.min(mm))
            .map(|c| {
                let mut phi = vec![0.0f64; n];
                for a in 0..mm {
                    let ca = c[a];
                    for i in 0..q {
                        let co = ca * w[a][i];
                        if co != 0.0 {
                            for k in 0..n {
                                phi[k] += co * y[i][k];
                            }
                        }
                    }
                }
                phi
            })
            .collect();
        let mut nx: Vec<Vec<f64>> = modes.iter().take(q).cloned().collect();
        while nx.len() < q {
            nx.push((0..n).map(|_| rnd(&mut seed)).collect());
        }
        x = nx;
        if let Some(pv) = &prev_vals {
            if vals.len() == n_modes && vals.iter().enumerate().all(|(i, v)| (v - pv[i]).abs() <= o.tol * v.abs()) {
                ok = true;
                iters += 1;
                break;
            }
        }
        prev_vals = Some(vals.clone());
        iters += 1;
    }
    let omega: Vec<f64> = vals.iter().map(|v| v.max(0.0).sqrt()).collect();
    let freq_hz: Vec<f64> = omega.iter().map(|w| w / (2.0 * std::f64::consts::PI)).collect();
    let mut fulls = Vec::new();
    for phi in modes.iter().take(n_modes) {
        let nrm0 = dot_m(phi, phi, m, &mut tmp).sqrt();
        let nrm = if nrm0 != 0.0 { nrm0 } else { 1.0 };
        let scaled: Vec<f64> = phi.iter().map(|v| v / nrm).collect();
        fulls.push(expand_full(sys, &scaled));
    }
    Ok(Modal { omega, freq_hz, modes: fulls, iter: iters, ok })
}

/// Shell resultants [Nx Ny Nxy Mx My Mxy Qx Qy] at (xi, eta) for shell `k`.
pub fn shell_result(sys: &Sys, full: &[f64], k: usize, xi: f64, eta: f64) -> Option<[f64; 8]> {
    let s = sys.model.get("shells").and_then(Value::as_array)?.get(k)?;
    let nodes = sys.model.get("nodes").and_then(Value::as_array)?;
    let ns: Vec<usize> = s.get("n")?.as_array()?.iter().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
    let mut pts = [[0.0f64; 3]; 4];
    for (a, &n) in ns.iter().enumerate().take(4) {
        pts[a] = p3(nodes.get(n)?);
    }
    let e = gf(s, "E");
    let nu = gf(s, "nu");
    let t = gf(s, "t");
    let bending = s.get("bending").and_then(Value::as_str).unwrap_or("mitc4");
    let el = shell_k(&pts, e, nu, t, bending, 1e-3);
    let mut ug = [0.0f64; 24];
    for (i, &n) in ns.iter().enumerate().take(4) {
        for d in 0..6 {
            ug[6 * i + d] = full.get(6 * n + d).copied().unwrap_or(0.0);
        }
    }
    let ul = to_local(&el, &ug);
    Some(shell_resultants(&el, &ul, xi, eta))
}
/// Solid stress [σx σy σz τxy τyz τzx] and von Mises at volume coordinates `l` for solid `k`.
pub fn solid_stress(sys: &Sys, full: &[f64], k: usize, l: [f64; 4]) -> Option<([f64; 6], f64)> {
    let s = sys.model.get("solids").and_then(Value::as_array)?.get(k)?;
    let e = sys.el.iter().find(|q| q.kind == ElKind::Solid && q.idx == k)?;
    let ns: Vec<usize> = s.get("n")?.as_array()?.iter().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
    let mut u = [0.0f64; 30];
    for (a, &n) in ns.iter().enumerate().take(10) {
        for d in 0..3 {
            u[3 * a + d] = full.get(6 * n + d).copied().unwrap_or(0.0);
        }
    }
    let sig = tet_stress(&e.x, &u, gf(s, "E"), gf(s, "nu"), l);
    Some((sig, von_mises(sig)))
}
/// Beam end forces (12) in the member's local axes for beam `k`.
pub fn beam_ends(sys: &Sys, full: &[f64], k: usize) -> Option<[f64; 12]> {
    let e = sys.el.iter().find(|q| q.kind == ElKind::Beam && q.idx == k)?;
    let ax = e.ax.as_ref()?;
    let kl = e.kl.as_ref()?;
    let t = beam_t(ax);
    let ug: Vec<f64> = e.dofs.iter().map(|&d| full.get(d).copied().unwrap_or(0.0)).collect();
    let mut ul = [0.0f64; 12];
    for i in 0..12 {
        let mut s = 0.0;
        for j in 0..12 {
            if j < ug.len() {
                s += t[i * 12 + j] * ug[j];
            }
        }
        ul[i] = s;
    }
    let mut out = [0.0f64; 12];
    for i in 0..12 {
        let mut s = 0.0;
        for j in 0..12 {
            s += kl[i * 12 + j] * ul[j];
        }
        out[i] = s;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn near(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    #[test]
    fn model_oracle() {
        // oracle: node on app/fem/model.js
        let model = json!({
            "nodes": [[0,0,0],[0,0,3000]],
            "beams": [{ "i": 0, "j": 1, "E": 210000, "G": 80769.23076923077, "A": 2500, "Iy": 1e6, "Iz": 1e6, "J": 1e6, "rho": 7850, "roll": 0 }],
            "fix": [{ "node": 0, "dofs": [0,1,2,3,4,5] }],
            "masses": [{ "node": 1, "m": [1,1,1] }]
        });
        let sys = build(&model, true).expect("build");
        assert_eq!(sys.nn, 2);
        assert_eq!(sys.ndof, 6);
        assert_eq!(sys.red, vec![-1, -1, -1, -1, -1, -1, 0, 1, 2, 3, 4, 5]);
        assert_eq!(sys.k.ptr, vec![0, 2, 4, 5, 7, 9, 10]);
        assert_eq!(sys.k.col, vec![0, 4, 1, 3, 2, 1, 3, 0, 4, 5]);
        for (got, want) in sys.k.val.iter().zip([
            93.33333333333333,
            -140000.0,
            93.33333333333333,
            140000.0,
            175000.0,
            140000.0,
            280000000.0,
            -140000.0,
            280000000.0,
            26923076.92307692,
        ]) {
            near(*got, want, 1e-6);
        }
        let m = sys.m.as_ref().expect("mass");
        assert_eq!(m.ptr, vec![0, 2, 4, 5, 7, 9, 10]);
        assert_eq!(m.col, vec![0, 4, 1, 3, 2, 1, 3, 0, 4, 5]);
        for (got, want) in m.val.iter().zip([
            1.0218678571428572,
            -9.251785714285713,
            1.0218678571428572,
            9.251785714285713,
            1.019625,
            9.251785714285713,
            5046.428571428572,
            -9.251785714285713,
            5046.428571428572,
            15.699999999999998,
        ]) {
            near(*got, want, 1e-9);
        }
        let loads = json!({ "nodal": [{ "node": 1, "F": [1000,0,-500,0,0,0] }] });
        let sol = solve_static(&sys, &loads, &StaticOpts::default()).expect("solve");
        for (got, want) in sol.u.iter().zip([42.857142857142875, 0.0, -0.0028571428571428584, 0.0, 0.02142857142857144, 0.0]) {
            near(*got, want, 1e-12);
        }
        for (got, want) in sol.full.iter().zip([
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            42.857142857142875,
            0.0,
            -0.0028571428571428584,
            0.0,
            0.02142857142857144,
            0.0,
        ]) {
            near(*got, want, 1e-12);
        }
        for (got, want) in sol.f.iter().zip([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1000.0, 0.0, -500.0, 0.0, 0.0, 0.0]) {
            near(*got, want, 1e-12);
        }
        assert_eq!(sol.shift, 0.0);
        assert_eq!(sol.iter, 1);
        near(sol.rel, 2.0336919783401659e-16, 1e-18);
        assert!(sol.ok);
        assert_eq!(sol.bytes, 272);
        for (got, want) in
            sol.reactions.iter().zip([-1000.0, 0.0, 500.0000000000002, 0.0, -3000000.0000000014, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
        {
            near(*got, want, 1e-8);
        }
        let be = beam_ends(&sys, &sol.full, 0).expect("beam ends");
        for (got, want) in
            be.iter().zip([500.0000000000002, 0.0, -1000.0, 0.0, 3000000.0000000014, 0.0, -500.0000000000002, 0.0, 1000.0, 0.0, 0.0, 0.0])
        {
            near(*got, want, 1e-8);
        }
        // modal on a non-degenerate beam (Iy != Iz pins the mode shapes)
        let model2 = json!({
            "nodes": [[0,0,0],[0,0,3000]],
            "beams": [{ "i": 0, "j": 1, "E": 210000, "G": 80769.23076923077, "A": 2500, "Iy": 1e6, "Iz": 1.2e6, "J": 1e6, "rho": 7850, "roll": 0 }],
            "fix": [{ "node": 0, "dofs": [0,1,2,3,4,5] }],
            "masses": [{ "node": 1, "m": [1,1,1] }]
        });
        let sys2 = build(&model2, true).expect("build2");
        let md = modal(&sys2, 2, &ModalOpts::default()).expect("modal");
        near(md.omega[0], 4.797277205743937, 1e-12);
        near(md.omega[1], 5.255153880382613, 1e-12);
        near(md.freq_hz[0], 0.763510380676223, 1e-12);
        near(md.freq_hz[1], 0.8363837167714477, 1e-12);
        assert_eq!(md.iter, 3);
        assert!(md.ok);
        for (got, want) in md.modes[0].iter().zip([
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.9931289094867519,
            3.685966439361069e-21,
            -8.191754225323972e-25,
            -1.8414139091908545e-24,
            0.0004960149894546482,
            4.375312240219367e-27,
        ]) {
            near(*got, want, 1e-9);
        }
        for (got, want) in md.modes[1].iter().zip([
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            -4.4231417705852154e-21,
            0.9931289094867519,
            5.799053430094739e-24,
            -0.0004960149894546481,
            -2.2069828822653124e-24,
            3.44793532224246e-26,
        ]) {
            near(*got, want, 1e-9);
        }
        // guyan, beamT, congruent
        let mut k = vec![0.0f64; 144];
        for i in 0..12 {
            k[i * 12 + i] = i as f64 + 1.0;
        }
        k[13] = 5.0;
        k[0] = 4.0;
        k[1] = 1.0;
        k[12] = 1.0;
        let mut mm = vec![0.0f64; 144];
        mm[0] = 2.0;
        let (gk, gm) = guyan(&k, Some(&mm), &[1, 5]).expect("guyan");
        near(gk[0], 3.8, 1e-12);
        near(gk[6], 0.0, 1e-12);
        near(gk[6 * 12 + 6], 7.0, 1e-12);
        let gm = gm.expect("guyan mass");
        near(gm[0], 2.0, 1e-12);
        near(gm[6], 0.0, 1e-12);
        near(gm[6 * 12 + 6], 0.0, 1e-12);
        let ax = Axes { l: 1.0, ex: [1.0, 0.0, 0.0], ey: [0.0, 1.0, 0.0], ez: [0.0, 0.0, 1.0] };
        let t = beam_t(&ax);
        near(t[0], 1.0, 0.0);
        near(t[13], 1.0, 0.0);
        near(t[143], 1.0, 0.0);
        let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        near(congruent(&[1.0, 2.0, 3.0, 4.0], &id, 2)[0], 1.0, 0.0);

        // shell model: two shells, fixed outer nodes, mid nodes free with lumped masses
        let sm = json!({
            "nodes": [[0,0,0],[1000,0,0],[1000,1000,0],[0,1000,0],[2000,0,0],[2000,1000,0]],
            "shells": [
                { "n": [0,1,2,3], "E": 30000, "nu": 0.2, "t": 150, "rho": 2400 },
                { "n": [1,4,5,2], "E": 30000, "nu": 0.2, "t": 150, "rho": 2400 }
            ],
            "fix": [
                { "node": 0, "dofs": [0,1,2,3,4,5] }, { "node": 3, "dofs": [0,1,2,3,4,5] },
                { "node": 4, "dofs": [0,1,2,3,4,5] }, { "node": 5, "dofs": [0,1,2,3,4,5] }
            ],
            "masses": [{ "node": 1, "m": [2,2,2] }, { "node": 2, "m": [2,2,2] }]
        });
        let ssys = build(&sm, true).expect("shell build");
        assert_eq!(ssys.ndof, 12);
        assert_eq!(ssys.red[..12], [-1, -1, -1, -1, -1, -1, 0, 1, 2, 3, 4, 5]);
        let sloads = json!({ "area": [{ "shell": 0, "q": [0,0,-0.02] }] });
        let ssol = solve_static(&ssys, &sloads, &StaticOpts { prec: Prec::Jacobi, ..StaticOpts::default() }).expect("shell solve");
        near(ssol.full[8], -0.0032, 1e-12);
        near(ssol.full[14], -0.0032, 1e-12);
        near(ssol.reactions[2], 7500.0, 1e-6);
        near(ssol.reactions[4], -1250000.0, 1e-6);
        assert_eq!(ssol.iter, 1);
        let sr = shell_result(&ssys, &ssol.full, 0, 0.2, -0.3).expect("shell result");
        for (got, want) in sr.iter().zip([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -5.0, 0.0]) {
            near(*got, want, 1e-6);
        }
        let smd = modal(&ssys, 2, &ModalOpts::default()).expect("shell modal");
        near(smd.omega[0], 511.8462037313985, 1e-6);
        near(smd.omega[1], 858.5035246793229, 1e-6);
        near(smd.freq_hz[0], 81.46285342667339, 1e-6);
        near(smd.freq_hz[1], 136.63507961452922, 1e-6);
        assert_eq!(smd.iter, 6);
        assert!(smd.ok);

        // solid model: one tet10, face-2 pressure, mass off
        let solm = json!({
            "nodes": [[0,0,0],[100,0,0],[0,80,0],[0,0,60],[50,0,0],[50,40,0],[0,40,0],[0,0,30],[50,0,30],[0,40,30]],
            "solids": [{ "n": [0,1,2,3,4,5,6,7,8,9], "E": 30000, "nu": 0.2, "rho": 7850 }],
            "fix": [
                { "node": 0, "dofs": [0,1,2] }, { "node": 1, "dofs": [0,1,2] }, { "node": 2, "dofs": [0,1,2] },
                { "node": 5, "dofs": [0,1,2] }, { "node": 6, "dofs": [0,1,2] }
            ]
        });
        let solsys = build(&solm, false).expect("solid build");
        assert_eq!(solsys.ndof, 15);
        assert!(solsys.m.is_none());
        let solloads = json!({ "pressure": [{ "solid": 0, "face": 2, "p": 0.5 }] });
        let solsol = solve_static(&solsys, &solloads, &StaticOpts { prec: Prec::Jacobi, ..StaticOpts::default() }).expect("solid solve");
        near(solsol.full[18], 0.002693845108, 1e-12);
        near(solsol.full[19], -0.005485004993, 1e-12);
        near(solsol.full[20], -0.002835280197, 1e-12);
        near(solsol.full[24], 0.000145151198, 1e-12);
        near(solsol.full[42], 0.000263100171, 1e-12);
        near(solsol.full[48], -0.000636952025, 1e-12);
        near(solsol.full[54], 0.001459386882, 1e-12);
        near(solsol.full[55], -0.002164787496, 1e-12);
        assert_eq!(solsol.iter, 16);
        near(solsol.rel, 1.3161499947932216e-13, 1e-16);
        assert!(solsol.ok);
        let (sig, vm) = solid_stress(&solsys, &solsol.full, 0, [0.25, 0.25, 0.25, 0.25]).expect("solid stress");
        for (got, want) in sig.iter().zip([
            -0.35137247092930646,
            0.09321593909853398,
            -0.5000000000000311,
            -0.1704962713762781,
            -0.37500000000000233,
            -0.2999999999999908,
        ]) {
            near(*got, want, 1e-9);
        }
        near(vm, 1.0319442859109698, 1e-9);
        // rigid: slave node with held dof is refused
        let rm = json!({
            "nodes": [[0,0,0],[1000,0,0],[1000,1000,0],[0,1000,0]],
            "shells": [{ "n": [0,1,2,3], "E": 30000, "nu": 0.2, "t": 150 }],
            "fix": [
                { "node": 0, "dofs": [0,1,2] }, { "node": 1, "dofs": [0,1,2] },
                { "node": 2, "dofs": [0,1,2] }, { "node": 3, "dofs": [0,1,2] }
            ],
            "diaphragms": [{ "nodes": [0,1,2,3] }],
            "springs": [{ "node": 2, "dof": 5, "k": 1000 }],
            "rigid": [{ "master": 0, "slaves": [3] }]
        });
        let err = build(&rm, true).err().unwrap_or_default();
        assert_eq!(err, "rigid: slave node 3 has a held dof");
    }
}
