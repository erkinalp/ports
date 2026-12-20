//! app/fem/frame-push.js (0.9 SU.1056, part 1): the nonlinear system of a frame model with lumped plastic hinges —
//! beam elements with end releases, P-delta tangent (geometric stiffness), hinge capacities from `hinge.js`,
//! exact piecewise-local member loads, closest-point return mapping with hardening and the elastoplastic tangent,
//! and assembly of internal force/tangent for the reduced model.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

use crate::fem_bim::{FemConv, from_frame};
use crate::fem_dyn::{G_MM, csr_comb, dot, influence, mul_csr, rayleigh_coeffs, reduce_vec, resample};
use crate::fem_frame::modal_of_frame;
use crate::fem_hinge::{Plastic, gauge, plastic_of};
use crate::fem_linalg::{Coo, Csr, PcgOpts, Prec, csr_mul, pcg, solve_dense};
use crate::fem_model::{Axes, ElKind, Sys, beam_t, build, congruent, expand_full, expand_terms, guyan};
use crate::fem_stories::{drift_rows, drift_vector, floor_motion, stories_of};
use crate::frame_model::axes_of;
use crate::frame_solve::{add_geometric, load_set, local_k};
use serde_json::{Value, json};
use std::collections::HashSet;

pub const PUSH_NOTE: &str = crate::fem_dyn::NOTE;
const AX: [&str; 3] = ["X", "Y", "Z"];
pub const ROT: [[usize; 2]; 2] = [[4, 5], [10, 11]];
const G4: [[f64; 2]; 4] = [
    [-0.861_136_311_594_052_6, 0.347_854_845_137_453_8],
    [-0.339_981_043_584_856_3, 0.652_145_154_862_546_1],
    [0.339_981_043_584_856_3, 0.652_145_154_862_546_1],
    [0.861_136_311_594_052_6, 0.347_854_845_137_453_8],
];

fn gf(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Static condensation of a local load vector at released dofs.
pub fn solve_local_load(k0: &[f64], p: &[f64], rel: &[usize]) -> Vec<f64> {
    if rel.is_empty() {
        return p.to_vec();
    }
    let n = 12usize;
    let r = rel.len();
    let keep: Vec<usize> = (0..n).filter(|i| !rel.contains(i)).collect();
    let mut krr = vec![0.0f64; r * r];
    for a in 0..r {
        for b in 0..r {
            krr[a * r + b] = k0[rel[a] * n + rel[b]];
        }
    }
    let rhs: Vec<f64> = rel.iter().map(|&d| p[d]).collect();
    let x = solve_dense(&krr, &rhs, r).unwrap_or_else(|| vec![0.0; r]);
    let mut out = vec![0.0f64; n];
    for &i in &keep {
        let mut s = p[i];
        for a in 0..r {
            s -= k0[i * n + rel[a]] * x[a];
        }
        out[i] = s;
    }
    out
}
fn dense(k: &Csr) -> Vec<f64> {
    let n = k.n;
    let mut a = vec![0.0f64; n * n];
    for i in 0..n {
        for p in k.ptr[i] as usize..k.ptr[i + 1] as usize {
            a[i * n + k.col[p] as usize] += k.val[p];
        }
    }
    a
}

/// One nonlinear beam element: frame beam geometry, hinge capacity/ends, local stiffness and cached tangent.
#[derive(Clone, Debug)]
pub struct NlEl {
    pub e: f64,
    pub g: f64,
    pub a: f64,
    pub iy: f64,
    pub iz: f64,
    pub j: f64,
    pub ax: Axes,
    pub t: Vec<f64>,
    pub dofs: Vec<usize>,
    pub rel: Vec<usize>,
    pub cap: Plastic,
    pub end: [bool; 2],
    pub k0: Vec<f64>,
    pub kt: Option<Vec<f64>>,
    pub kt_n: f64,
    pub peq: Option<Vec<f64>>,
}
/// The nonlinear system of a frame model.
pub struct NlSys {
    pub conv: FemConv,
    pub fem: Value,
    pub sys: Sys,
    pub els: Vec<NlEl>,
    pub kother: Csr,
    pub fg: Vec<f64>,
    pub alpha: f64,
    pub pdelta: bool,
    pub warnings: Vec<Value>,
    pub nb: usize,
    pub nn: usize,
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
/// Equivalent nodal loads of one local piece (same shape functions as `frame-solve equivalentLoads`).
fn add_eq(p: &mut [f64; 12], pz: &Value, l: f64) {
    let comp = pz.get("comp").and_then(Value::as_u64).unwrap_or(0) as usize;
    let add = |p: &mut [f64; 12], xi: f64, q: f64| {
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
    if pz.get("kind").and_then(Value::as_str) == Some("point") {
        add(p, gf(pz, "a") / l, gf(pz, "P"));
    } else {
        let (a0, b0) = (gf(pz, "a"), gf(pz, "b"));
        let (w1, w2) = (gf(pz, "w1"), gf(pz, "w2"));
        let h = (b0 - a0) / 2.0;
        for &[g, wt] in &G4 {
            let x = a0 + h * (g + 1.0);
            add(p, x / l, (w1 + (w2 - w1) * (x - a0) / (b0 - a0)) * wt * h);
        }
    }
}

/// `nlSystem(frame, { fy, r, pdelta, masses, gravity, prep, bending })`.
pub fn nl_system(
    frame: &Value,
    fy: f64,
    r: f64,
    pdelta: bool,
    masses: Option<&Value>,
    gravity: Option<&Value>,
    prep: Option<&Value>,
    bending: &str,
) -> Result<NlSys, String> {
    let conv = from_frame(frame);
    let mut fem = conv.model.clone();
    if let Some(shs) = fem.get_mut("shells").and_then(Value::as_array_mut) {
        for s in shs {
            if let Some(o) = s.as_object_mut() {
                o.insert("bending".into(), json!(bending));
            }
        }
    }
    if let Some(ms) = masses.filter(|m| m.as_array().is_some_and(|a| !a.is_empty())) {
        if let Some(o) = fem.as_object_mut() {
            o.insert("masses".into(), ms.clone());
        }
    }
    let sys = build(&fem, true)?;
    let nn = fem.get("nodes").and_then(Value::as_array).map_or(0, Vec::len);
    let beams = fem.get("beams").and_then(Value::as_array).cloned().unwrap_or_default();
    let nb = beams.len();
    let r_eff = r.clamp(1e-4, 0.5);
    let alpha = r_eff / (1.0 - r_eff);
    let mut warnings = Vec::new();
    let secs = frame.get("sections").and_then(Value::as_array).cloned().unwrap_or_default();
    let members = frame.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut els = Vec::with_capacity(nb);
    for (k, b) in beams.iter().enumerate() {
        let m = members.get(k).cloned().unwrap_or(Value::Null);
        let bi = b.get("i").and_then(Value::as_u64).unwrap_or(0) as usize;
        let bj = b.get("j").and_then(Value::as_u64).unwrap_or(0) as usize;
        let p_i = fem.get("nodes").and_then(Value::as_array).and_then(|a| a.get(bi)).map(|v| {
            let q = v.as_array();
            [
                q.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                q.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                q.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        });
        let p_j = fem.get("nodes").and_then(Value::as_array).and_then(|a| a.get(bj)).map(|v| {
            let q = v.as_array();
            [
                q.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                q.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                q.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        });
        let axj = axes_of(p_i.unwrap_or([0.0; 3]), p_j.unwrap_or([0.0; 3]), gf(b, "roll"));
        let ax = Axes {
            l: gf(&axj, "L"),
            ex: [axj["ex"][0].as_f64().unwrap_or(0.0), axj["ex"][1].as_f64().unwrap_or(0.0), axj["ex"][2].as_f64().unwrap_or(0.0)],
            ey: [axj["ey"][0].as_f64().unwrap_or(0.0), axj["ey"][1].as_f64().unwrap_or(0.0), axj["ey"][2].as_f64().unwrap_or(0.0)],
            ez: [axj["ez"][0].as_f64().unwrap_or(0.0), axj["ez"][1].as_f64().unwrap_or(0.0), axj["ez"][2].as_f64().unwrap_or(0.0)],
        };
        let t = beam_t(&ax);
        let mut dofs = Vec::new();
        for n in [bi, bj] {
            for d in 0..6 {
                dofs.push(6 * n + d);
            }
        }
        let mut rel = Vec::new();
        if let Some(rr) = b.get("rel").filter(|v| !v.is_null()) {
            for (d, q) in rr.get("i").and_then(Value::as_array).into_iter().flatten().enumerate() {
                if q.as_bool().unwrap_or(false) {
                    rel.push(d);
                }
            }
            for (d, q) in rr.get("j").and_then(Value::as_array).into_iter().flatten().enumerate() {
                if q.as_bool().unwrap_or(false) {
                    rel.push(6 + d);
                }
            }
        }
        let sid = m.get("section").and_then(Value::as_str).unwrap_or("");
        let sec = secs.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(sid)).cloned().unwrap_or(Value::Null);
        let cap = plastic_of(&sec, fy);
        let mut end = [false, false];
        for e in 0..2 {
            end[e] = cap.ok && !rel.contains(&ROT[e][0]) && !rel.contains(&ROT[e][1]);
        }
        let e = gf(b, "E");
        let g = gf(b, "G");
        let a = gf(b, "A");
        let iy = gf(b, "Iy");
        let iz = gf(b, "Iz");
        let j = gf(b, "J");
        let k0 = local_k(e, g, a, iy, iz, j, ax.l);
        els.push(NlEl { e, g, a, iy, iz, j, ax, t, dofs, rel, cap, end, k0, kt: None, kt_n: f64::NAN, peq: None });
    }
    let no_cap = els.iter().filter(|e| !e.cap.ok).count();
    let pinned = els.iter().filter(|e| e.rel.len() >= 8 || (!e.end[0] && !e.end[1])).count();
    if no_cap > 0 {
        warnings.push(json!({ "code": "no-shape", "n": no_cap }));
    }
    if pinned > 0 {
        warnings.push(json!({ "code": "braces", "n": pinned }));
    }
    let mut ko = Coo::new(sys.ndof);
    for e in &sys.el {
        if e.kind != ElKind::Beam {
            scatter(&sys, &mut ko, &e.dofs, &e.k);
        }
    }
    let springs = fem.get("springs").and_then(Value::as_array).cloned().unwrap_or_default();
    for sp in &springs {
        let d =
            6 * sp.get("node").and_then(Value::as_u64).unwrap_or(0) as usize + sp.get("dof").and_then(Value::as_u64).unwrap_or(0) as usize;
        for (ra, ca) in expand_terms(&sys, d) {
            ko.add(ra, ra, gf(sp, "k") * ca * ca);
        }
    }
    let kother = ko.to_csr();
    let mut fg = vec![0.0f64; sys.ndof];
    let has_gravity = gravity.and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    if has_gravity && prep.is_some() {
        let cases = frame.get("cases").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut entries_json = Vec::new();
        let mut entries_meta: Vec<(Value, f64)> = Vec::new();
        for gv in gravity.and_then(Value::as_array).into_iter().flatten() {
            let cid = gv.get("case").and_then(Value::as_str).unwrap_or("");
            let f = gf(gv, "f");
            if f == 0.0 {
                continue;
            }
            let Some(c) = cases.iter().find(|q| q.get("id").and_then(Value::as_str) == Some(cid)) else { continue };
            let mut cl = c.clone();
            let kept: Vec<Value> = c
                .get("loads")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|l| l.get("type").and_then(Value::as_str) != Some("area"))
                .cloned()
                .collect();
            if let Some(o) = cl.as_object_mut() {
                o.insert("loads".into(), json!(kept));
            }
            entries_json.push(json!({ "c": cl, "f": f }));
            entries_meta.push((c.clone(), f));
        }
        if let Some(prep_v) = prep {
            let ls = load_set(prep_v, &Value::Array(entries_json));
            let node_f = ls.get("nodeF").and_then(Value::as_array).cloned().unwrap_or_default();
            let mem_loads = ls.get("memLoads").and_then(Value::as_array).cloned().unwrap_or_default();
            let mut full = vec![0.0f64; 6 * nn];
            for (q, v) in node_f.iter().enumerate() {
                if q < full.len() {
                    full[q] = v.as_f64().unwrap_or(0.0);
                }
            }
            for (k, e) in els.iter_mut().enumerate() {
                let mut p = [0.0f64; 12];
                for pz in mem_loads.get(k).and_then(Value::as_array).into_iter().flatten() {
                    add_eq(&mut p, pz, e.ax.l);
                }
                e.peq = Some(solve_local_load(&e.k0, &p, &e.rel));
            }
            let plates = frame.get("plates").and_then(Value::as_array).cloned().unwrap_or_default();
            for (c, f) in &entries_meta {
                let shells = fem.get("shells").and_then(Value::as_array).cloned().unwrap_or_default();
                for (si, s) in shells.iter().enumerate() {
                    let Some(pl) = plates.get(si) else { continue };
                    let ns: Vec<usize> =
                        s.get("n").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
                    if ns.len() < 4 {
                        continue;
                    }
                    let nodes = fem.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
                    let mut pts = [[0.0f64; 3]; 4];
                    for (a, &n) in ns.iter().take(4).enumerate() {
                        let qv = nodes.get(n).and_then(Value::as_array);
                        pts[a] = [
                            qv.as_ref().and_then(|q| q.first()).and_then(Value::as_f64).unwrap_or(0.0),
                            qv.as_ref().and_then(|q| q.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                            qv.as_ref().and_then(|q| q.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
                        ];
                    }
                    let d1 = [pts[2][0] - pts[0][0], pts[2][1] - pts[0][1], pts[2][2] - pts[0][2]];
                    let d2 = [pts[3][0] - pts[1][0], pts[3][1] - pts[1][1], pts[3][2] - pts[1][2]];
                    let cr = [d1[1] * d2[2] - d1[2] * d2[1], d1[2] * d2[0] - d1[0] * d2[2], d1[0] * d2[1] - d1[1] * d2[0]];
                    let ar = 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
                    let den = if 2.0 * ar != 0.0 { 2.0 * ar } else { 1.0 };
                    let nrm = cr.map(|v| v / den);
                    let mut q = [0.0f64; 3];
                    let sw = gf(c, "selfWeight");
                    let rho = gf(s, "rho");
                    if sw != 0.0 && rho != 0.0 {
                        q[2] -= sw * f * rho * 1e-9 * 9.80665 * gf(s, "t");
                    }
                    let plid = pl.get("id").and_then(Value::as_str).unwrap_or("");
                    for l in c.get("loads").and_then(Value::as_array).into_iter().flatten() {
                        if l.get("type").and_then(Value::as_str) == Some("area") && l.get("plate").and_then(Value::as_str) == Some(plid) {
                            let g = match l.get("dir").and_then(Value::as_str).unwrap_or("") {
                                "X" => [1.0, 0.0, 0.0],
                                "Y" => [0.0, 1.0, 0.0],
                                "Z" => [0.0, 0.0, 1.0],
                                _ => nrm,
                            };
                            let p = gf(l, "p");
                            for a in 0..3 {
                                q[a] += g[a] * p * f;
                            }
                        }
                    }
                    for &n in &ns {
                        for a in 0..3 {
                            if 6 * n + a < full.len() {
                                full[6 * n + a] += q[a] * ar / 4.0;
                            }
                        }
                    }
                }
            }
            for d in 0..full.len() {
                if full[d] != 0.0 {
                    for (rr, c) in expand_terms(&sys, d) {
                        fg[rr] += c * full[d];
                    }
                }
            }
        }
    }
    Ok(NlSys { conv, fem, sys, els, kother, fg, alpha, pdelta, warnings, nb, nn })
}

/// The committed hinge state: plastic rotations (4 per member), hardening parameter (2) and axial force.
#[derive(Clone, Debug)]
pub struct NlState {
    pub dp: Vec<[f64; 4]>,
    pub kap: Vec<[f64; 2]>,
    pub n: Vec<f64>,
}
/// `newState(nl)`: zero hinge state.
pub fn new_state(nl: &NlSys) -> NlState {
    NlState { dp: vec![[0.0; 4]; nl.els.len()], kap: vec![[0.0; 2]; nl.els.len()], n: vec![0.0; nl.els.len()] }
}
fn clone_state(s: &NlState) -> NlState {
    NlState { dp: s.dp.clone(), kap: s.kap.clone(), n: s.n.clone() }
}

fn tangent_of(nl: &mut NlSys, k: usize, n: f64) -> Vec<f64> {
    let ng = if nl.pdelta { n } else { 0.0 };
    let e0 = &nl.els[k];
    if let Some(kt) = &e0.kt {
        if e0.kt_n == ng {
            return kt.clone();
        }
    }
    let mut kk = e0.k0.clone();
    if ng != 0.0 {
        add_geometric(&mut kk, ng, nl.els[k].ax.l);
    }
    let kt = match guyan(&kk, None, &nl.els[k].rel) {
        Ok((kk, _)) => kk,
        Err(_) => kk,
    };
    let e = &mut nl.els[k];
    e.kt = Some(kt.clone());
    e.kt_n = ng;
    kt
}
fn mv(k: &[f64], x: &[f64], n: usize) -> Vec<f64> {
    let mut y = vec![0.0f64; n];
    for i in 0..n {
        let mut s = 0.0;
        for j in 0..n {
            s += k[i * n + j] * x.get(j).copied().unwrap_or(0.0);
        }
        y[i] = s;
    }
    y
}
struct GInfo {
    mu: f64,
    gy: f64,
    gz: f64,
    hs: f64,
    an: f64,
}
/// One beam's hinge response: local end forces, tangent, plastic state and active hinges.
#[derive(Clone, Debug)]
pub struct BeamResp {
    pub f: Vec<f64>,
    pub kep: Vec<f64>,
    pub dp: [f64; 4],
    pub kap: [f64; 2],
    pub n: f64,
    pub active: Vec<usize>,
}
fn beam_response(nl: &mut NlSys, k: usize, ul: &[f64], st: &NlState) -> BeamResp {
    let kt = tangent_of(nl, k, st.n[k]);
    let mut dp = st.dp[k];
    let mut kap = st.kap[k];
    let mut ueff = ul.to_vec();
    for h in 0..2 {
        ueff[ROT[h][0]] -= dp[2 * h];
        ueff[ROT[h][1]] -= dp[2 * h + 1];
    }
    let peq = nl.els[k].peq.clone();
    let force = |u: &[f64]| {
        let mut f = mv(&kt, u, 12);
        if let Some(q) = &peq {
            for i in 0..12 {
                f[i] -= q[i];
            }
        }
        f
    };
    let f0 = force(&ueff);
    let cap = nl.els[k].cap.clone();
    let (e_b, iy, iz, l, alpha) = (nl.els[k].e, nl.els[k].iy, nl.els[k].iz, nl.els[k].ax.l, nl.alpha);
    let info = |ff: &[f64], h: usize| -> GInfo {
        let n = (ff[6] - ff[0]) / 2.0;
        let my = ff[ROT[h][0]];
        let mz = ff[ROT[h][1]];
        let g = gauge(&cap, n, my, mz);
        let mu = g["mu"].as_f64().unwrap_or(0.0);
        let gy = g["gy"].as_f64().unwrap_or(0.0);
        let gz = g["gz"].as_f64().unwrap_or(0.0);
        let mpy = g["mpy"].as_f64().unwrap_or(1.0);
        let mpz = g["mpz"].as_f64().unwrap_or(1.0);
        let mom = (my * my + mz * mz).sqrt();
        let mom = if mom != 0.0 { mom } else { 1.0 };
        let uy = my / mom;
        let uz = mz / mom;
        let rho = 1.0 / (uy / mpy).hypot(uz / mpz);
        let kref = 4.0 * e_b * (iy * uy * uy + iz * uz * uz) / l;
        let _ = (mpy, mpz);
        GInfo { mu, gy, gz, hs: alpha * kref / rho, an: gy.hypot(gz) }
    };
    let out =
        |ff: Vec<f64>, active: Vec<usize>, a_mat: Option<&[Vec<f64>]>, h_vec: Option<&[f64]>, dp: [f64; 4], kap: [f64; 2]| -> BeamResp {
            let mut kep = kt.clone();
            if !active.is_empty() {
                if let (Some(a), Some(hv)) = (a_mat, h_vec) {
                    let m = active.len();
                    let ka: Vec<Vec<f64>> = a.iter().map(|ai| mv(&kt, ai, 12)).collect();
                    let mut s = vec![0.0f64; m * m];
                    for i in 0..m {
                        for j in 0..m {
                            s[i * m + j] = dot(&a[i], &ka[j]) + if i == j { hv[i] } else { 0.0 };
                        }
                    }
                    let mut inv: Vec<Vec<f64>> = Vec::new();
                    for j in 0..m {
                        let mut e = vec![0.0f64; m];
                        e[j] = 1.0;
                        match solve_dense(&s, &e, m) {
                            Some(col) => inv.push(col),
                            None => {
                                let nn0 = (ff[6] - ff[0]) / 2.0;
                                return BeamResp { f: ff, kep: kt.clone(), dp, kap, n: nn0, active: Vec::new() };
                            }
                        }
                    }
                    for a_i in 0..12 {
                        for b_i in 0..12 {
                            let mut sm = 0.0;
                            for i in 0..m {
                                for j in 0..m {
                                    sm += ka[i][a_i] * inv[j][i] * ka[j][b_i];
                                }
                            }
                            kep[a_i * 12 + b_i] -= sm;
                        }
                    }
                }
            }
            BeamResp { n: (ff[6] - ff[0]) / 2.0, f: ff, kep, dp, kap, active }
        };
    if !cap.ok || (!nl.els[k].end[0] && !nl.els[k].end[1]) {
        return out(f0, Vec::new(), None, None, dp, kap);
    }
    let kap0 = kap;
    let dp0 = dp;
    let yielded = |ff: &[f64], h: usize| -> bool {
        let g = info(ff, h);
        g.mu - 1.0 - g.hs * kap0[h] > 1e-9
    };
    let end = nl.els[k].end;
    let mut active: Vec<usize> = (0..2).filter(|&h| end[h] && yielded(&f0, h)).collect();
    if active.is_empty() {
        return out(f0, Vec::new(), None, None, dp, kap);
    }
    let mut dl = vec![0.0f64; active.len()];
    let mut fc = f0.clone();
    for _pass in 0..3 {
        for _it in 0..60 {
            let gi: Vec<GInfo> = active.iter().map(|&h| info(&fc, h)).collect();
            let a: Vec<Vec<f64>> = gi
                .iter()
                .enumerate()
                .map(|(i, g)| {
                    let mut av = vec![0.0f64; 12];
                    av[ROT[active[i]][0]] = g.gy;
                    av[ROT[active[i]][1]] = g.gz;
                    av
                })
                .collect();
            let res: Vec<f64> = gi.iter().enumerate().map(|(i, g)| g.mu - 1.0 - g.hs * (kap0[active[i]] + dl[i] * g.an)).collect();
            if res.iter().all(|v| v.abs() < 1e-10) {
                break;
            }
            let ka: Vec<Vec<f64>> = a.iter().map(|ai| mv(&kt, ai, 12)).collect();
            let m = active.len();
            let mut j_mat = vec![0.0f64; m * m];
            for i in 0..m {
                for j in 0..m {
                    j_mat[i * m + j] = dot(&a[i], &ka[j]) + if i == j { gi[i].hs * gi[i].an } else { 0.0 };
                }
            }
            let Some(d) = solve_dense(&j_mat, &res, m) else { break };
            for i in 0..m {
                dl[i] = 0f64.max(dl[i] + d[i]);
            }
            fc = f0.clone();
            let kan: Vec<Vec<f64>> = active
                .iter()
                .enumerate()
                .map(|(i, &h)| {
                    let mut av = vec![0.0f64; 12];
                    av[ROT[h][0]] = gi[i].gy;
                    av[ROT[h][1]] = gi[i].gz;
                    mv(&kt, &av, 12)
                })
                .collect();
            for i in 0..active.len() {
                for a_i in 0..12 {
                    fc[a_i] -= dl[i] * kan[i][a_i];
                }
            }
        }
        let others: Vec<usize> = (0..2).filter(|h| end[*h] && !active.contains(h) && yielded(&fc, *h)).collect();
        if others.is_empty() {
            break;
        }
        for hh in &others {
            active.push(*hh);
        }
        dl.extend(others.iter().map(|_| 0.0));
    }
    let f = fc;
    let mut live = Vec::new();
    let mut a2: Vec<Vec<f64>> = Vec::new();
    let mut h2: Vec<f64> = Vec::new();
    for (i, &h) in active.iter().enumerate() {
        let g = info(&f, h);
        dp[2 * h] = dp0[2 * h] + dl[i] * g.gy;
        dp[2 * h + 1] = dp0[2 * h + 1] + dl[i] * g.gz;
        kap[h] = kap0[h] + dl[i] * g.an;
        if dl[i] > 0.0 && g.an > 0.0 {
            let mut av = vec![0.0f64; 12];
            av[ROT[h][0]] = g.gy;
            av[ROT[h][1]] = g.gz;
            live.push(h);
            a2.push(av);
            h2.push(g.hs * g.an);
        }
    }
    out(f, live, Some(&a2), Some(&h2), dp, kap)
}

/// Internal force vector, tangent, next hinge state and element responses at reduced displacement `u`.
pub struct Asm {
    pub fint: Vec<f64>,
    pub k: Csr,
    pub next: NlState,
    pub resp: Vec<BeamResp>,
    pub full: Vec<f64>,
}
/// `assemble(nl, u, st)`: internal forces and tangent without mutating `st`.
pub fn assemble(nl: &mut NlSys, u: &[f64], st: &NlState) -> Asm {
    let ndof = nl.sys.ndof;
    let full = expand_full(&nl.sys, u);
    let mut fint = vec![0.0f64; ndof];
    csr_mul(&nl.kother, u, &mut fint);
    let mut c = Coo::new(ndof);
    for i in 0..nl.kother.n {
        for p in nl.kother.ptr[i] as usize..nl.kother.ptr[i + 1] as usize {
            c.add(i, nl.kother.col[p] as usize, nl.kother.val[p]);
        }
    }
    let mut next = clone_state(st);
    let mut resp = Vec::with_capacity(nl.els.len());
    for k in 0..nl.els.len() {
        let dofs = nl.els[k].dofs.clone();
        let t = nl.els[k].t.clone();
        let ug: Vec<f64> = dofs.iter().map(|&d| full.get(d).copied().unwrap_or(0.0)).collect();
        let ul = mv(&t, &ug, 12);
        let r = beam_response(nl, k, &ul, st);
        next.dp[k] = r.dp;
        next.kap[k] = r.kap;
        next.n[k] = r.n;
        let mut fg = vec![0.0f64; 12];
        for a in 0..12 {
            let mut s = 0.0;
            for b in 0..12 {
                s += t[b * 12 + a] * r.f[b];
            }
            fg[a] = s;
        }
        let kg = congruent(&r.kep, &t, 12);
        for a in 0..12 {
            let ea = expand_terms(&nl.sys, dofs[a]);
            if ea.is_empty() {
                continue;
            }
            for &(ra, ca) in &ea {
                fint[ra] += ca * fg[a];
            }
            for b in 0..12 {
                let v = kg[a * 12 + b];
                if v == 0.0 {
                    continue;
                }
                let eb = expand_terms(&nl.sys, dofs[b]);
                for &(ra, ca) in &ea {
                    for &(rb, cb) in &eb {
                        c.add(ra, rb, ca * cb * v);
                    }
                }
            }
        }
        resp.push(r);
    }
    Asm { fint, k: c.to_csr(), next, resp, full }
}

/// `linSolve(K, rhs, n)`: PCG with a shared IC(0) factor, else dense Gaussian elimination (up to n = 1500).
pub fn lin_solve(k: &Csr, rhs: &[Vec<f64>], _n: usize) -> Option<Vec<Vec<f64>>> {
    let mut out = Vec::new();
    let mut ok = true;
    let mut factor = None;
    for b in rhs {
        let r = pcg(k, b, &PcgOpts { tol: 1e-12, max_iter: 300.max(4 * k.n), prec: Prec::Ic0, x0: None, factor: factor.clone() });
        match r {
            Ok(r) => {
                if r.factor.is_some() {
                    factor = r.factor.clone();
                }
                if !r.ok {
                    ok = false;
                    break;
                }
                out.push(r.x);
            }
            Err(_) => {
                ok = false;
                break;
            }
        }
    }
    if ok {
        return Some(out);
    }
    if k.n > 1500 {
        return None;
    }
    let a = dense(k);
    let sols: Vec<Option<Vec<f64>>> = rhs.iter().map(|b| solve_dense(&a, b, k.n)).collect();
    if sols.iter().all(Option::is_some) { Some(sols.into_iter().flatten().collect()) } else { None }
}

/// Replace row and column `c` of K by the identity row; returns the modified matrix and the original row.
pub fn fix_control(k: &Csr, c: usize) -> (Csr, Vec<f64>) {
    let mut kp = k.clone();
    let mut row = vec![0.0f64; k.n];
    for i in 0..k.n {
        for p in k.ptr[i] as usize..k.ptr[i + 1] as usize {
            let col = k.col[p] as usize;
            if i == c {
                row[col] += k.val[p];
                kp.val[p] = if col == c { 1.0 } else { 0.0 };
            } else if col == c {
                kp.val[p] = 0.0;
            }
        }
    }
    (kp, row)
}

fn nvo(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(d)
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn arr_usize(v: Option<&Value>) -> Vec<usize> {
    v.and_then(Value::as_array).into_iter().flatten().map(|x| x.as_u64().unwrap_or(0) as usize).collect()
}
fn farr(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0)).collect()
}

/// `pushoverOfFrame(frame, opts)`: displacement-controlled pushover with lumped hinges, gravity first,
/// adaptive step halving and the control-dof bordered Newton–Raphson.
pub fn pushover_of_frame(frame: &Value, opts: &Value) -> Value {
    let mut warnings: Vec<Value> = Vec::new();
    let dir = if opts.get("dir").and_then(Value::as_str) == Some("Y") { "Y" } else { "X" };
    let ai = AX.iter().position(|a| *a == dir).unwrap_or(0);
    let fy = nvo(opts, "fy", 355.0);
    let r_ratio = nvo(opts, "r", 0.0);
    let pdelta = truthy(opts.get("pdelta"));
    let masses = opts.get("massList").filter(|v| !v.is_null());
    let gravity = opts.get("gravity").filter(|v| !v.is_null());
    let prep = opts.get("prep").filter(|v| !v.is_null());
    let mut nl = match nl_system(frame, fy, r_ratio, pdelta, masses, gravity, prep, "mitc4") {
        Ok(n) => n,
        Err(e) => return json!({ "ok": false, "error": { "code": "internal", "message": e }, "warnings": warnings }),
    };
    warnings.extend(nl.warnings.clone());
    if nl.sys.ndof == 0 {
        return json!({ "ok": false, "error": { "code": "no-dofs" }, "warnings": warnings });
    }
    if !nl.els.iter().any(|e| e.cap.ok && (e.end[0] || e.end[1])) {
        return json!({ "ok": false, "error": { "code": "no-hinges" }, "warnings": warnings });
    }
    let ndof = nl.sys.ndof;
    let r = influence(&nl.sys, ai);
    let Some(mmat) = nl.sys.m.as_ref() else {
        return json!({ "ok": false, "error": { "code": "no-mass" }, "warnings": warnings });
    };
    let mr = mul_csr(mmat, &r);
    let flump: Vec<f64> = (0..ndof).map(|i| if r[i] != 0.0 { mr[i] } else { 0.0 }).collect();
    let mut fp = flump.clone();
    if opts.get("pattern").and_then(Value::as_str) != Some("uniform") {
        let mo = modal_of_frame(frame, 3.0, "mitc4", masses);
        if !mo.ok {
            return json!({ "ok": false, "error": { "code": "no-modes", "inner": mo.error }, "warnings": warnings });
        }
        let (Some(msys), Some(mmodal)) = (mo.sys.as_ref(), mo.modal.as_ref()) else {
            return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings });
        };
        let phi = reduce_vec(msys, &mmodal.modes[0]);
        fp = (0..ndof).map(|i| flump[i] * phi.get(i).copied().unwrap_or(0.0)).collect();
        if fp.iter().all(|v| *v == 0.0) || dot(&fp, &r) < 0.0 {
            for v in &mut fp {
                *v = -*v;
            }
        }
        if !(dot(&fp, &r).abs() > 0.0) {
            return json!({ "ok": false, "error": { "code": "bad-pattern" }, "warnings": warnings });
        }
    }
    let stories_v = stories_of(&nl.fem, frame);
    let stories = stories_v.get("stories").cloned().unwrap_or(json!([]));
    let st_arr = stories.as_array().cloned().unwrap_or_default();
    if st_arr.is_empty() {
        return json!({ "ok": false, "error": { "code": "no-floors" }, "warnings": warnings });
    }
    let base_z = stories_v.get("baseZ").and_then(Value::as_f64).unwrap_or(0.0);
    let top = st_arr[st_arr.len() - 1].clone();
    let mut c: isize = -1;
    for n in arr_usize(top.get("nodes")) {
        let t = expand_terms(&nl.sys, 6 * n + ai);
        if t.len() == 1 && t[0].1 == 1.0 {
            c = t[0].0 as isize;
            break;
        }
    }
    if c < 0 {
        return json!({ "ok": false, "error": { "code": "no-control" }, "warnings": warnings });
    }
    let c = c as usize;
    let top_z = top.get("z").and_then(Value::as_f64).unwrap_or(0.0);
    let h_height = top_z - base_z;
    let target = if nvo(opts, "target", 0.0) > 0.0 { nvo(opts, "target", 0.0) } else { 0.02 * h_height };
    let steps_in = nvo(opts, "steps", 0.0);
    let nsteps = 5.0f64.max(400.0f64.min(if steps_in != 0.0 { steps_in } else { 60.0 }));
    let n = ndof;
    let mut st = new_state(&nl);
    let mut u = vec![0.0f64; n];
    let newton = |nl: &mut NlSys, u: &mut Vec<f64>, st: &NlState, fixed_control: bool, lam0: f64| -> Option<(Asm, f64)> {
        let mut lam = lam0;
        let mut gn0 = 0.0;
        let ref0 = dot(&nl.fg, &nl.fg).sqrt() + (lam0.abs() + 1e-3) * dot(&fp, &fp).sqrt();
        for it in 0..30 {
            let a = assemble(nl, u, st);
            let mut g = vec![0.0f64; n];
            for i in 0..n {
                g[i] = a.fint[i] - nl.fg[i] - lam * fp[i];
            }
            let mut gn = 0.0;
            for i in 0..n {
                if i != c || !fixed_control {
                    gn += g[i] * g[i];
                }
            }
            let gn = gn.sqrt();
            let refv = 1e-9f64.max(dot(&nl.fg, &nl.fg).sqrt() + lam.abs() * dot(&fp, &fp).sqrt());
            if it == 0 {
                gn0 = gn;
            }
            if !(gn <= 1e3 * gn0.max(ref0)) || !lam.is_finite() {
                return None;
            }
            if gn <= 1e-7 * refv + 1e-7 * dot(&a.fint, &a.fint).sqrt() + 1e-9 {
                return Some((a, lam));
            }
            if !fixed_control {
                let rhs = vec![g.iter().map(|v| -v).collect::<Vec<f64>>()];
                let sol = lin_solve(&a.k, &rhs, n)?;
                for i in 0..n {
                    u[i] += sol[0][i];
                }
                continue;
            }
            let (kp, row) = fix_control(&a.k, c);
            let rhs1: Vec<f64> = g.iter().enumerate().map(|(i, v)| if i == c { 0.0 } else { -v }).collect();
            let rhs2: Vec<f64> = fp.iter().enumerate().map(|(i, v)| if i == c { 0.0 } else { *v }).collect();
            let sol = lin_solve(&kp, &[rhs1, rhs2], n)?;
            let mut sr = 0.0;
            let mut sf = 0.0;
            for j in 0..n {
                if j != c {
                    sr += row[j] * sol[0][j];
                    sf += row[j] * sol[1][j];
                }
            }
            let dlam = -(g[c] + sr) / (sf - fp[c]);
            for i in 0..n {
                u[i] += sol[0][i] + dlam * sol[1][i];
            }
            lam += dlam;
        }
        None
    };
    if nl.fg.iter().any(|v| *v != 0.0) {
        match newton(&mut nl, &mut u, &st, false, 0.0) {
            Some((a, _)) => {
                st = a.next;
                if st.kap.iter().any(|k| k[0] > 0.0 || k[1] > 0.0) {
                    warnings.push(json!({ "code": "gravity-yield" }));
                }
            }
            None => return json!({ "ok": false, "error": { "code": "gravity-failed" }, "warnings": warnings }),
        }
    }
    let u0 = u[c];
    let mut curve = vec![json!({ "delta": 0.0, "V": 0.0, "lambda": 0.0 })];
    let mut events: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut lam = 0.0f64;
    let mut stopped: Option<&str> = None;
    let mut ud = u[c] - u0;
    let mut peak_v = 0.0f64;
    let mut peak_delta = 0.0f64;
    let mut step = 0usize;
    let mut dstep = target / nsteps;
    let mut halvings = 0usize;
    let mut last: Option<Asm> = None;
    let v_of = |l: f64| -> f64 { l * dot(&fp, &r) };
    while ud < target - 1e-9 * target && (step as f64) < nsteps * 8.0 {
        let save_u = u.clone();
        let save_st = st.clone();
        let save_lam = lam;
        let inc = dstep.min(target - ud);
        u[c] += inc;
        match newton(&mut nl, &mut u, &st, true, lam) {
            None => {
                u = save_u;
                st = save_st;
                lam = save_lam;
                halvings += 1;
                if halvings > 6 {
                    stopped = Some("no-convergence");
                    break;
                }
                dstep /= 2.0;
                continue;
            }
            Some((a, l)) => {
                halvings = 0;
                step += 1;
                lam = l;
                ud = u[c] - u0;
                st = a.next.clone();
                let v = v_of(lam);
                curve.push(json!({ "delta": ud, "V": v, "lambda": lam }));
                if v > peak_v {
                    peak_v = v;
                    peak_delta = ud;
                }
                for (m, kk) in st.kap.iter().enumerate() {
                    for (h, val) in kk.iter().enumerate() {
                        let key = format!("{m}:{h}");
                        if *val > 0.0 && !seen.contains(&key) {
                            seen.insert(key);
                            let mid = frame
                                .get("members")
                                .and_then(Value::as_array)
                                .and_then(|a| a.get(m))
                                .and_then(|x| x.get("id"))
                                .cloned()
                                .unwrap_or(Value::Null);
                            events.push(json!({ "member": mid, "index": m, "end": if h == 0 { "i" } else { "j" }, "delta": ud, "V": v, "step": step }));
                        }
                    }
                }
                if v < 0.2 * peak_v && peak_v > 0.0 {
                    stopped = Some("strength-lost");
                    last = Some(a);
                    break;
                }
                last = Some(a);
                dstep = (target / nsteps).min(dstep * 1.5);
            }
        }
    }
    let members_v = frame.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut hinges: Vec<Value> = Vec::new();
    for (m, e) in nl.els.iter().enumerate() {
        for h in 0..2 {
            if !e.cap.ok || !e.end[h] {
                continue;
            }
            let f = last.as_ref().and_then(|a| a.resp.get(m)).map(|x| x.f.clone());
            let (n_ax, my, mz, mu) = match &f {
                Some(ff) => {
                    let nn = (ff[6] - ff[0]) / 2.0;
                    let g = gauge(&e.cap, nn, ff[ROT[h][0]], ff[ROT[h][1]]);
                    (nn, ff[ROT[h][0]], ff[ROT[h][1]], g["mu"].as_f64().unwrap_or(0.0))
                }
                None => (0.0, 0.0, 0.0, 0.0),
            };
            let kap = st.kap[m][h];
            if kap > 0.0 || mu > 0.7 {
                let mid = members_v.get(m).and_then(|x| x.get("id")).cloned().unwrap_or(Value::Null);
                hinges.push(json!({
                    "member": mid, "index": m, "end": if h == 0 { "i" } else { "j" },
                    "mu": mu, "rotation": kap, "yielded": kap > 0.0,
                    "N": n_ax, "My": my, "Mz": mz
                }));
            }
        }
    }
    hinges.sort_by(|a, b| {
        let ra = a["rotation"].as_f64().unwrap_or(0.0);
        let rb = b["rotation"].as_f64().unwrap_or(0.0);
        let ma = a["mu"].as_f64().unwrap_or(0.0);
        let mb = b["mu"].as_f64().unwrap_or(0.0);
        rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal).then_with(|| mb.partial_cmp(&ma).unwrap_or(std::cmp::Ordering::Equal))
    });
    let full_end = expand_full(&nl.sys, &u);
    let dv = drift_rows(&stories, &drift_vector(&nl.fem, &stories, &full_end));
    let k0 = curve
        .get(1)
        .map(|c1| {
            let d = c1["delta"].as_f64().unwrap_or(0.0);
            if d != 0.0 { c1["V"].as_f64().unwrap_or(0.0) / d } else { 0.0 }
        })
        .unwrap_or(0.0);
    json!({
        "ok": true, "curve": curve, "events": events, "hinges": hinges,
        "peak": { "V": peak_v, "delta": peak_delta },
        "stopped": stopped, "target": target, "steps": step,
        "control": { "dir": dir, "height": h_height },
        "pattern": if opts.get("pattern").and_then(Value::as_str) == Some("uniform") { "uniform" } else { "mode" },
        "drifts": dv, "k0": k0,
        "gravity": nl.fg.iter().any(|v| *v != 0.0), "pdelta": pdelta, "r": r_ratio, "fy": fy,
        "warnings": warnings, "note": PUSH_NOTE, "stories": stories, "fem": nl.fem,
        "state": { "dp": st.dp, "kap": st.kap, "N": st.n }
    })
}

/// `nlTimeHistoryOfFrame(frame, opts)`: Newmark average acceleration with Newton–Raphson on the hinge system.
pub fn nl_time_history_of_frame(frame: &Value, opts: &Value) -> Value {
    let mut warnings: Vec<Value> = Vec::new();
    let dir = opts.get("dir").and_then(Value::as_str).unwrap_or("X");
    let ai = AX.iter().position(|a| *a == dir).unwrap_or(0);
    let rec = opts.get("record").cloned().unwrap_or(Value::Null);
    let rec_a = farr(rec.get("a"));
    if rec_a.len() < 2 {
        return json!({ "ok": false, "error": { "code": "no-record" }, "warnings": warnings });
    }
    let fy = nvo(opts, "fy", 355.0);
    let r_ratio = nvo(opts, "r", 0.0);
    let pdelta = truthy(opts.get("pdelta"));
    let masses = opts.get("massList").filter(|v| !v.is_null());
    let gravity = opts.get("gravity").filter(|v| !v.is_null());
    let prep = opts.get("prep").filter(|v| !v.is_null());
    let mut nl = match nl_system(frame, fy, r_ratio, pdelta, masses, gravity, prep, "mitc4") {
        Ok(n) => n,
        Err(e) => return json!({ "ok": false, "error": { "code": "internal", "message": e }, "warnings": warnings }),
    };
    warnings.extend(nl.warnings.clone());
    let n = nl.sys.ndof;
    if !nl.els.iter().any(|e| e.cap.ok && (e.end[0] || e.end[1])) {
        return json!({ "ok": false, "error": { "code": "no-hinges" }, "warnings": warnings });
    }
    let mo = modal_of_frame(frame, 4.0, "mitc4", masses);
    if !mo.ok {
        return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings });
    }
    let (Some(msys), Some(mmodal)) = (mo.sys.as_ref(), mo.modal.as_ref()) else {
        return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings });
    };
    let _ = msys;
    let w = mmodal.omega.clone();
    let n_o = w.len();
    if n_o == 0 {
        return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings });
    }
    let dm = opts.get("damping").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({ "xi": 0.05 }));
    let modes_arr = farr(dm.get("modes"));
    let m0 = modes_arr.first().copied().unwrap_or(1.0);
    let i1 = (1.0f64.max(m0).min(n_o as f64)) as usize;
    let m1 = modes_arr.get(1).copied().unwrap_or((3usize.min(n_o)) as f64);
    let j1 = (1.0f64.max(m1).min(n_o as f64)) as usize;
    let wj = if j1 == i1 { n_o.min(i1 + 1) - 1 } else { j1 - 1 };
    let ray = rayleigh_coeffs(w[i1 - 1], w[wj], nvo(&dm, "xi", 0.05));
    let unit = match opts.get("unit").and_then(Value::as_str) {
        Some("g") => G_MM,
        Some("mms2") => 1.0,
        _ => 1000.0,
    };
    let sc = nvo(opts, "scale", 1.0) * unit;
    let rec_dt = rec.get("dt").and_then(Value::as_f64).unwrap_or(0.0);
    let h = if nvo(opts, "h", 0.0) > 0.0 { nvo(opts, "h", 0.0) } else { rec_dt };
    let tail = nvo(opts, "tail", 0.0);
    let rs = resample(&rec, h, tail);
    let ag: Vec<f64> = farr(rs.get("a")).iter().map(|v| v * sc).collect();
    let ns = ag.len();
    if ns > 40000 {
        return json!({ "ok": false, "error": { "code": "too-many-steps", "n": ns }, "warnings": warnings });
    }
    let r = influence(&nl.sys, ai);
    let Some(mmat) = nl.sys.m.clone() else {
        return json!({ "ok": false, "error": { "code": "no-mass" }, "warnings": warnings });
    };
    let mr = mul_csr(&mmat, &r);
    let k0 = nl.sys.k.clone();
    let fem_v = nl.fem.clone();
    let stories_v = stories_of(&fem_v, frame);
    let stories = stories_v.get("stories").cloned().unwrap_or(json!([]));
    let st_arr = stories.as_array().cloned().unwrap_or_default();
    let top = st_arr.len() as isize - 1;
    let np: usize = st_arr.iter().map(|s| s.get("probes").and_then(Value::as_array).map_or(0, Vec::len)).sum();
    let beta = 0.25f64;
    let gamma = 0.5f64;
    let c1 = 1.0 / (beta * h * h);
    let c2 = 1.0 / (beta * h);
    let c3 = 1.0 / (2.0 * beta) - 1.0;
    let cv = |v: &[f64]| -> Vec<f64> {
        let a = mul_csr(&mmat, v);
        let b = mul_csr(&k0, v);
        (0..a.len()).map(|i| ray.0 * a[i] + ray.1 * b[i]).collect()
    };
    let mut st = new_state(&nl);
    let mut u = vec![0.0f64; n];
    if nl.fg.iter().any(|v| *v != 0.0) {
        for _it in 0..20 {
            let a = assemble(&mut nl, &u, &st);
            let g: Vec<f64> = (0..n).map(|i| a.fint[i] - nl.fg[i]).collect();
            if dot(&g, &g).sqrt() <= 1e-9 * (1.0 + dot(&nl.fg, &nl.fg).sqrt()) {
                st = a.next;
                break;
            }
            let rhs = vec![g.iter().map(|x| -x).collect::<Vec<f64>>()];
            let Some(s) = lin_solve(&a.k, &rhs, n) else {
                return json!({ "ok": false, "error": { "code": "gravity-failed" }, "warnings": warnings });
            };
            for i in 0..n {
                u[i] += s[0][i];
            }
            st = a.next;
        }
    }
    let fg = nl.fg.clone();
    let mut v = vec![0.0f64; n];
    let a0g = ag.first().copied().unwrap_or(0.0);
    let mut acc: Vec<f64> = r.iter().map(|x| -x * a0g).collect();
    let mut roof = vec![0.0f64; ns];
    let mut base = vec![0.0f64; ns];
    let mut t = vec![0.0f64; ns];
    let mut dmax = vec![0.0f64; 2 * np];
    let mut events: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let axis = if ai == 1 { 1 } else { 0 };
    let record = |i: usize, full: &[f64], a: &Asm, roof: &mut Vec<f64>, base: &mut Vec<f64>, dmax: &mut Vec<f64>| {
        roof[i] = if top >= 0 { floor_motion(&fem_v, &stories[top as usize], full)[axis] } else { 0.0 };
        let mut vb = 0.0;
        for q in 0..n {
            if r[q] != 0.0 {
                vb += a.fint[q] - fg[q];
            }
        }
        base[i] = vb;
        let d = drift_vector(&fem_v, &stories, full);
        for k in 0..d.len().min(dmax.len()) {
            dmax[k] = dmax[k].max(d[k].abs());
        }
    };
    {
        let a0s = assemble(&mut nl, &u, &st);
        let full = expand_full(&nl.sys, &u);
        record(0, &full, &a0s, &mut roof, &mut base, &mut dmax);
    }
    let members_v = frame.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    for i in 0..ns.saturating_sub(1) {
        t[i + 1] = (i + 1) as f64 * h;
        let x1: Vec<f64> = (0..n).map(|k| c2 * v[k] + c3 * acc[k]).collect();
        let x2: Vec<f64> = (0..n).map(|k| (gamma / beta - 1.0) * v[k] + h * (gamma / (2.0 * beta) - 1.0) * acc[k]).collect();
        let pm = mul_csr(&mmat, &x1);
        let pc = cv(&x2);
        let mut un = u.clone();
        let mut conv = false;
        let mut a_last: Option<Asm> = None;
        for _it in 0..25 {
            let a = assemble(&mut nl, &un, &st);
            let du: Vec<f64> = (0..n).map(|k| un[k] - u[k]).collect();
            let mu = mul_csr(&mmat, &du);
            let cu = cv(&du);
            let mut g = vec![0.0f64; n];
            for k in 0..n {
                g[k] = c1 * mu[k] + (a.fint[k] - fg[k]) + gamma / (beta * h) * cu[k] - (-mr[k] * ag[i + 1] + pm[k] + pc[k]);
            }
            let gn = dot(&g, &g).sqrt();
            let refv = 1e-9 + 1e-6 * (dot(&pm, &pm).sqrt() + dot(&a.fint, &a.fint).sqrt());
            if gn <= refv {
                conv = true;
                a_last = Some(a);
                break;
            }
            let keff = csr_comb(1.0, &a.k, c1 + gamma / (beta * h) * ray.0, Some(&mmat));
            let kd = if ray.1 != 0.0 { csr_comb(1.0, &keff, gamma / (beta * h) * ray.1, Some(&k0)) } else { keff };
            let rhs = vec![g.iter().map(|q| -q).collect::<Vec<f64>>()];
            let Some(s) = lin_solve(&kd, &rhs, n) else {
                return json!({ "ok": false, "error": { "code": "solver", "step": i + 1 }, "warnings": warnings, "t": t[..=i].to_vec() });
            };
            for k in 0..n {
                un[k] += s[0][k];
            }
        }
        if !conv {
            return json!({ "ok": false, "error": { "code": "no-convergence", "step": i + 1 }, "warnings": warnings });
        }
        let Some(a) = a_last else {
            return json!({ "ok": false, "error": { "code": "no-convergence", "step": i + 1 }, "warnings": warnings });
        };
        st = a.next.clone();
        let du: Vec<f64> = (0..n).map(|k| un[k] - u[k]).collect();
        let vn: Vec<f64> =
            (0..n).map(|k| gamma / (beta * h) * du[k] + (1.0 - gamma / beta) * v[k] + h * (1.0 - gamma / (2.0 * beta)) * acc[k]).collect();
        let an: Vec<f64> = (0..n).map(|k| c1 * du[k] - c2 * v[k] - c3 * acc[k]).collect();
        u = un;
        v = vn;
        acc = an;
        record(i + 1, &a.full, &a, &mut roof, &mut base, &mut dmax);
        for (m, kk) in st.kap.iter().enumerate() {
            for (hh, val) in kk.iter().enumerate() {
                let key = format!("{m}:{hh}");
                if *val > 0.0 && !seen.contains(&key) {
                    seen.insert(key);
                    let mid = members_v.get(m).and_then(|x| x.get("id")).cloned().unwrap_or(Value::Null);
                    events.push(json!({ "member": mid, "index": m, "end": if hh == 0 { "i" } else { "j" }, "t": (i + 1) as f64 * h }));
                }
            }
        }
    }
    let peak = |arr: &[f64]| -> Value {
        let mut m = 0.0f64;
        let mut k = 0usize;
        for (i, x) in arr.iter().enumerate() {
            if x.abs() > m {
                m = x.abs();
                k = i;
            }
        }
        json!({ "value": m, "t": k as f64 * h })
    };
    let mut off = 0usize;
    let mut drifts = Vec::new();
    for s2 in &st_arr {
        let probes = s2.get("probes").and_then(Value::as_array).map_or(0, Vec::len);
        let mut mx = 0.0f64;
        let mut my = 0.0f64;
        for pi in 0..probes {
            if 2 * (off + pi) < dmax.len() {
                mx = mx.max(dmax[2 * (off + pi)]);
            }
            if 2 * (off + pi) + 1 < dmax.len() {
                my = my.max(dmax[2 * (off + pi) + 1]);
            }
        }
        off += probes;
        let hh = s2.get("h").and_then(Value::as_f64).unwrap_or(0.0);
        drifts.push(json!({
            "name": s2.get("name"), "z": s2.get("z"), "h": s2.get("h"), "dx": mx, "dy": my,
            "ratioX": if hh > 0.0 { Some(mx / hh) } else { None },
            "ratioY": if hh > 0.0 { Some(my / hh) } else { None }
        }));
    }
    let mut hinges: Vec<Value> = Vec::new();
    for (m, _e) in nl.els.iter().enumerate() {
        for hh in 0..2 {
            let kap = st.kap[m][hh];
            if kap > 0.0 {
                let mid = members_v.get(m).and_then(|x| x.get("id")).cloned().unwrap_or(Value::Null);
                hinges.push(json!({
                    "member": mid, "index": m, "end": if hh == 0 { "i" } else { "j" },
                    "rotation": kap, "yielded": true
                }));
            }
        }
    }
    hinges.sort_by(|a, b| {
        b["rotation"].as_f64().unwrap_or(0.0).partial_cmp(&a["rotation"].as_f64().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal)
    });
    let residual_roof = roof.last().copied().unwrap_or(0.0);
    json!({
        "ok": true, "t": t, "h": h, "steps": ns,
        "series": {
            "roof": { "data": roof, "peak": peak(&roof) },
            "base": { "data": base, "peak": peak(&base) },
            "input": { "data": ag, "peak": peak(&ag) }
        },
        "drifts": drifts, "hinges": hinges, "events": events,
        "damping": { "a0": ray.0, "a1": ray.1 }, "dir": dir,
        "warnings": warnings, "note": PUSH_NOTE, "stories": stories, "fem": fem_v,
        "residual": { "roof": residual_roof }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t * b.abs().max(1.0), "{a} vs {b}");
    }

    fn frame() -> Value {
        json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [{ "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 0, "y": 0, "z": 3000 }],
            "materials": [{ "id": "m1", "E": 30000, "G": 12500, "rho": 0 }],
            "sections": [{ "id": "s1", "A": 150000, "Iy": 3.125e9, "Iz": 1.125e9, "J": 4e9, "shape": { "kind": "rect", "b": 300, "h": 500 } }],
            "members": [{ "id": "e1", "i": "n1", "j": "n2", "section": "s1", "material": "m1", "roll": 0 }],
            "supports": [{ "node": "n1", "fix": [true, true, true, true, true, true] }],
            "plates": [], "diaphragms": [], "cases": [], "combos": []
        })
    }

    #[test]
    fn push_core_oracle() {
        // oracle: node on app/fem/frame-push.js
        let frame = frame();
        let mut nl = nl_system(&frame, 20.0, 0.0, false, None, None, None, "mitc4").expect("nlSystem");
        assert_eq!(nl.sys.ndof, 6);
        assert_eq!(nl.nn, 2);
        assert_eq!(nl.nb, 1);
        rel(nl.alpha, 0.00010001000100010001, 1e-15);
        assert_eq!(nl.warnings, Vec::<Value>::new());
        assert_eq!(nl.kother.ptr, vec![0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(nl.fg, vec![0.0; 6]);
        let cap = nl.els[0].cap.clone();
        assert!(cap.ok);
        assert_eq!(cap.np, 3000000.0);
        assert_eq!(cap.mpy0, 375000000.0);
        assert_eq!(cap.mpz0, 225000000.0);
        assert_eq!(nl.els[0].end, [true, true]);
        assert!(nl.els[0].rel.is_empty());
        let k0d = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| nl.els[0].k0[i * 12 + i]);
        for (got, want) in
            k0d.iter().zip([1500000.0, 15000.0, 41666.666666666664, 16666666666.666666, 125000000000.0, 45000000000.0, 1500000.0, 15000.0])
        {
            rel(*got, want, 1e-12);
        }
        for (i, want) in [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0].iter().enumerate() {
            assert_eq!(nl.els[0].t[i], *want);
        }
        assert_eq!(nl.els[0].dofs, vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        let st = new_state(&nl);
        assert_eq!(st.dp, vec![[0.0; 4]]);
        assert_eq!(st.kap, vec![[0.0; 2]]);
        assert_eq!(st.n, vec![0.0]);
        let u = [0.05, 0.5, 0.0, 0.0005, 0.0035, 0.0];
        let a = assemble(&mut nl, &u, &st);
        for (got, want) in a.fint.iter().zip([-185429.71743402263, 16322.956462499602, 0.0, 28895912.924999204, 371901101.53471196, 0.0]) {
            rel(*got, want, 1e-10);
        }
        assert_eq!(a.k.ptr, vec![0, 4, 8, 9, 13, 17, 18]);
        assert_eq!(a.k.col, vec![0, 1, 3, 4, 0, 1, 3, 4, 2, 0, 1, 3, 4, 0, 1, 3, 4, 5]);
        for (got, want) in a.k.val.iter().zip([
            10935.187723323204,
            2387.7695869648155,
            4775539.173929631,
            -1037042.1133130863,
            2387.7695869648155,
            14814.475456552374,
            22128950.913104746,
            -4775539.17392963,
            1500000.0,
            4775539.173929631,
            22128950.913104746,
            44257901826.209496,
            -9551078347.85926,
            -1037042.1133130863,
            -4775539.173929631,
            -9551078347.85926,
            2074084226.6261902,
            16666666666.666666,
        ]) {
            rel(*got, want, 1e-7);
        }
        for (got, want) in a.full.iter().zip([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.05, 0.5, 0.0, 0.0005, 0.0035, 0.0]) {
            assert_eq!(*got, want);
        }
        for (got, want) in a.next.dp[0].iter().zip([0.0, 0.0, -0.0004997911877223043, 0.00010786860166668436]) {
            rel(*got, want, 1e-9);
        }
        for (got, want) in a.next.kap[0].iter().zip([0.0, 0.0005112991947484344]) {
            rel(*got, want, 1e-9);
        }
        assert_eq!(a.next.n, vec![0.0]);
        let r0 = &a.resp[0];
        assert_eq!(r0.n, 0.0);
        assert_eq!(r0.active, vec![1]);
        for (got, want) in r0.f.iter().zip([
            0.0,
            16322.956462499602,
            185429.71743402263,
            0.0,
            -184388050.76735598,
            20072956.462499604,
            0.0,
            -16322.956462499602,
            -185429.71743402263,
            0.0,
            -371901101.53471196,
            28895912.924999204,
        ]) {
            rel(*got, want, 1e-9);
        }
        assert_eq!(r0.kep[0], 1500000.0);
        rel(r0.kep[7 * 12 + 7], 14814.475456552374, 1e-8);
        // second moderate displacement (both moments present)
        let u2 = [0.05, 0.5, 0.0, 0.001, 0.0032, 0.001];
        let a2 = assemble(&mut nl, &u2, &st);
        for (got, want) in
            a2.fint.iter().zip([-181958.80479268605, 27738.255797388578, 0.0, 51726511.59477715, 364959276.2520388, 16666666.666666666])
        {
            rel(*got, want, 1e-9);
        }
        for (got, want) in a2.resp[0].f.iter().zip([
            0.0,
            27738.255797388578,
            181958.80479268605,
            -16666666.666666666,
            -180917138.1260194,
            31488255.797388576,
            0.0,
            -27738.255797388578,
            -181958.80479268605,
            16666666.666666666,
            -364959276.2520388,
            51726511.59477715,
        ]) {
            rel(*got, want, 1e-9);
        }
        for (got, want) in a2.next.kap[0].iter().zip([0.0, 0.00027440102840532336]) {
            rel(*got, want, 1e-9);
        }
        for (got, want) in a2.next.dp[0].iter().zip([0.0, 0.0, -0.0002553257899836895, 0.00010052196456050769]) {
            rel(*got, want, 1e-9);
        }
        rel(a2.resp[0].kep[7 * 12 + 7], 14405.488507378628, 1e-8);
        // P-delta variant
        let mut nl2 = nl_system(&frame, 20.0, 0.05, true, None, None, None, "mitc4").expect("pdelta");
        let st2 = new_state(&nl2);
        let a3 = assemble(&mut nl2, &u, &st2);
        for (got, want) in a3.fint.iter().zip([-187012.32408846397, 16445.92158385188, 0.0, 29141843.167703755, 375066314.8435946, 0.0]) {
            rel(*got, want, 1e-9);
        }
        for (got, want) in a3.next.kap[0].iter().zip([0.0, 0.000485394440030143]) {
            rel(*got, want, 1e-9);
        }
        for (got, want) in a3.next.dp[0].iter().zip([0.0, 0.0, -0.000474469481251243, 0.00010240348516213878]) {
            rel(*got, want, 1e-9);
        }
        assert_eq!(a3.next.n, vec![0.0]);
        for (got, want) in a3.resp[0].f.iter().zip([
            0.0,
            16445.92158385188,
            187012.32408846397,
            0.0,
            -185970657.4217973,
            20195921.583851878,
            0.0,
            -16445.92158385188,
            -187012.32408846397,
            0.0,
            -375066314.8435946,
            29141843.167703755,
        ]) {
            rel(*got, want, 1e-9);
        }
        assert_eq!(a3.resp[0].active, vec![1]);
        // no-shape member warning and no hinge ends
        let mut f2 = frame.clone();
        f2["sections"][0].as_object_mut().map(|o| o.remove("shape"));
        let nl3 = nl_system(&f2, 20.0, 0.0, false, None, None, None, "mitc4").expect("noshape");
        assert_eq!(nl3.warnings, vec![json!({ "code": "no-shape", "n": 1 }), json!({ "code": "braces", "n": 1 })]);
        assert!(!nl3.els[0].cap.ok);
        assert_eq!(nl3.els[0].end, [false, false]);
    }

    #[test]
    fn push_and_dynamic_oracle() {
        // oracle: node on app/fem/frame-push.js (two-column portal)
        let frame = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [
                { "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 1000, "y": 0, "z": 0 },
                { "id": "n3", "x": 0, "y": 0, "z": 3000 }, { "id": "n4", "x": 1000, "y": 0, "z": 3000 }
            ],
            "materials": [{ "id": "m1", "E": 30000, "G": 12500, "rho": 2400 }],
            "sections": [{ "id": "s1", "A": 150000, "Iy": 3.125e9, "Iz": 1.125e9, "J": 4e9, "shape": { "kind": "rect", "b": 300, "h": 500 } }],
            "members": [
                { "id": "e1", "i": "n1", "j": "n3", "section": "s1", "material": "m1", "roll": 0 },
                { "id": "e2", "i": "n2", "j": "n4", "section": "s1", "material": "m1", "roll": 0 }
            ],
            "supports": [
                { "node": "n1", "fix": [true, true, true, true, true, true] },
                { "node": "n2", "fix": [true, true, true, true, true, true] }
            ],
            "plates": [], "diaphragms": [], "cases": [], "combos": []
        });
        let po = pushover_of_frame(&frame, &json!({ "fy": 20, "dir": "X", "pattern": "uniform", "target": 10, "steps": 10, "r": 0.02 }));
        assert_eq!(po["ok"], json!(true));
        assert_eq!(po["stopped"], Value::Null);
        assert_eq!(po["steps"], json!(10));
        assert_eq!(po["target"], json!(10.0));
        assert_eq!(po["control"], json!({ "dir": "X", "height": 3000.0 }));
        assert_eq!(po["pattern"], json!("uniform"));
        rel(po["k0"].as_f64().unwrap_or(0.0), 20833.33333333333, 1e-9);
        let curve = po["curve"].as_array().cloned().unwrap_or_default();
        assert_eq!(curve.len(), 11);
        rel(curve[1]["delta"].as_f64().unwrap_or(0.0), 1.0, 1e-9);
        rel(curve[1]["V"].as_f64().unwrap_or(0.0), 20833.33333333333, 1e-9);
        rel(curve[1]["lambda"].as_f64().unwrap_or(0.0), 25967.47388414054, 1e-8);
        rel(curve[10]["delta"].as_f64().unwrap_or(0.0), 10.0, 1e-9);
        rel(curve[10]["V"].as_f64().unwrap_or(0.0), 208333.33333333328, 1e-8);
        rel(curve[10]["lambda"].as_f64().unwrap_or(0.0), 259674.7388414054, 1e-8);
        assert!(po["events"].as_array().is_some_and(Vec::is_empty));
        let hinges = po["hinges"].as_array().cloned().unwrap_or_default();
        assert_eq!(hinges.len(), 2);
        assert_eq!(hinges[0]["member"], json!("e1"));
        assert_eq!(hinges[0]["end"], json!("i"));
        rel(hinges[0]["mu"].as_f64().unwrap_or(0.0), 0.8333333333333335, 1e-8);
        assert_eq!(hinges[0]["yielded"], json!(false));
        assert_eq!(hinges[0]["rotation"], json!(0.0));
        rel(hinges[0]["My"].as_f64().unwrap_or(0.0), 312500000.00000006, 1e-8);
        rel(po["peak"]["V"].as_f64().unwrap_or(0.0), 208333.33333333328, 1e-8);
        rel(po["peak"]["delta"].as_f64().unwrap_or(0.0), 10.0, 1e-9);
        assert_eq!(po["drifts"][0]["name"], json!("Level 1"));
        rel(po["drifts"][0]["ratioX"].as_f64().unwrap_or(0.0), 0.0033333333333333327, 1e-9);
        assert!(po["warnings"].as_array().is_some_and(Vec::is_empty));
        assert_eq!(po["gravity"], json!(false));
        assert_eq!(po["pdelta"], json!(false));
        assert_eq!(po["fy"], json!(20.0));

        let rec = json!({ "dt": 0.02, "a": [0, 0.1, 0.2, 0.1, 0] });
        let nt = nl_time_history_of_frame(
            &frame,
            &json!({ "fy": 20, "dir": "X", "record": rec, "unit": "g", "scale": 0.02, "h": 0.02, "damping": { "kind": "modal", "xi": 0.05 } }),
        );
        assert_eq!(nt["ok"], json!(true));
        assert_eq!(nt["steps"], json!(5));
        assert_eq!(nt["h"], json!(0.02));
        for (got, want) in nt["t"].as_array().into_iter().flatten().zip([0.0, 0.02, 0.04, 0.06, 0.08]) {
            rel(got.as_f64().unwrap_or(0.0), want, 1e-12);
        }
        for (i, want) in
            [0.0, -0.00045817831966265437, -0.0013039855912358239, -0.0008207069684237799, 0.0003187001421845057].iter().enumerate()
        {
            rel(nt["series"]["roof"]["data"][i].as_f64().unwrap_or(0.0), *want, 1e-6);
        }
        for (i, want) in [0.0, -12.163500850617154, -34.40086198408939, -21.584942393221972, 8.266565368804354].iter().enumerate() {
            rel(nt["series"]["base"]["data"][i].as_f64().unwrap_or(0.0), *want, 1e-6);
        }
        for (i, want) in [0.0, 19.613300000000002, 39.226600000000005, 19.613300000000002, 0.0].iter().enumerate() {
            rel(nt["series"]["input"]["data"][i].as_f64().unwrap_or(0.0), *want, 1e-12);
        }
        rel(nt["drifts"][0]["dx"].as_f64().unwrap_or(0.0), 0.0013039855912358239, 1e-6);
        rel(nt["drifts"][0]["ratioX"].as_f64().unwrap_or(0.0), 4.3466186374527463e-7, 1e-12);
        assert!(nt["hinges"].as_array().is_some_and(Vec::is_empty));
        assert!(nt["events"].as_array().is_some_and(Vec::is_empty));
        rel(nt["damping"]["a0"].as_f64().unwrap_or(0.0), 7.511622984535795, 1e-7);
        rel(nt["damping"]["a1"].as_f64().unwrap_or(0.0), 0.0003120164583373108, 1e-9);
        rel(nt["residual"]["roof"].as_f64().unwrap_or(0.0), 0.0003187001421845057, 1e-6);
        assert!(nt["warnings"].as_array().is_some_and(Vec::is_empty));
    }
}
