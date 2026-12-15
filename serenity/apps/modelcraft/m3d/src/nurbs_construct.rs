//! nurbs/construct.js — cc-nurbs (0.8 SU.747b): exact constructions from curves. This first part ports compatible,
//! extrude, ruled, revolve (A8.1) and planarPatch; loft, frames, sweep1/sweep2, network, coons, offset, extend,
//! curveCurve, polynomial and rebuild are open.

use crate::nurbs_basis::{distinct_knots, multiplicity};
use crate::nurbs_curve::{Curve, arc, elevate, hcvs, insert_knot, reparam};
use crate::nurbs_fit as f;
use crate::nurbs_surface::{Surface, from_h_grid};
use crate::nurbs_vec as v;

fn union_knots(lists: &[&[f64]]) -> Vec<(f64, usize)> {
    use std::collections::BTreeMap;
    let mut map: BTreeMap<i64, (f64, usize)> = BTreeMap::new();
    for lst in lists {
        for (u, m) in distinct_knots(lst, crate::nurbs_basis::KTOL) {
            let key = (u * 1e12).round() as i64;
            let e = map.entry(key).or_insert((key as f64 / 1e12, 0));
            if m > e.1 {
                e.1 = m;
            }
        }
    }
    map.into_values().collect()
}

/// `compatible(curves)`: bring curves to one degree, on [0, 1] and one knot vector (no curve moves).
pub fn compatible(curves: &[Curve]) -> Result<Vec<Curve>, &'static str> {
    if curves.is_empty() {
        return Ok(Vec::new());
    }
    let p = curves.iter().map(|c| c.deg).max().unwrap_or(1);
    let mut cs = Vec::new();
    for c in curves {
        let r = reparam(c, 0.0, 1.0);
        let e = elevate(&r, p - c.deg)?;
        cs.push(e);
    }
    let ls: Vec<&[f64]> = cs.iter().map(|c| c.knots.as_slice()).collect();
    let all = union_knots(&ls);
    for c in cs.iter_mut() {
        for (u, m) in &all {
            if *u <= 0.0 || *u >= 1.0 {
                continue;
            }
            let have = multiplicity(&c.knots, *u, 1e-12);
            if *m > have {
                *c = insert_knot(c, *u, *m - have)?;
            }
        }
    }
    let k = cs[0].knots.clone();
    for c in cs.iter_mut() {
        c.knots = k.clone();
    }
    Ok(cs)
}

/// `extrude(curve, dir)`: a ruled surface from the curve to its copy moved by dir.
pub fn extrude(curve: &Curve, dir: [f64; 3]) -> Surface {
    let h = hcvs(curve);
    let cvs: Vec<Vec<[f64; 4]>> =
        h.iter().map(|q| vec![*q, [q[0] + dir[0] * q[3], q[1] + dir[1] * q[3], q[2] + dir[2] * q[3], q[3]]]).collect();
    from_h_grid(curve.deg, 1, &curve.knots, &[0.0, 0.0, 1.0, 1.0], &cvs)
}

/// `ruled(a, b)`: the ruled surface between two curves.
pub fn ruled(a: &Curve, b: &Curve) -> Result<Surface, &'static str> {
    let cs = compatible(&[a.clone(), b.clone()])?;
    let (ca, cb) = (&cs[0], &cs[1]);
    let ha = hcvs(ca);
    let hb = hcvs(cb);
    let cvs: Vec<Vec<[f64; 4]>> = ha.iter().zip(&hb).map(|(q, r)| vec![*q, *r]).collect();
    Ok(from_h_grid(ca.deg, 1, &ca.knots, &[0.0, 0.0, 1.0, 1.0], &cvs))
}

/// A8.1 `revolve(profile, axisPoint, axisDir, angle)`: profile in u, the rotation in v (rational quadratic arcs).
pub fn revolve(profile: &Curve, axis_point: [f64; 3], axis_dir: [f64; 3], angle: f64) -> Result<Surface, &'static str> {
    let z = v::norm(&axis_dir);
    let zl = v::len(&z);
    if zl == 0.0 {
        return Err("nurbs.err.axis");
    }
    let zv = [z[0], z[1], z[2]];
    let h = hcvs(profile);
    let mut refdir: Option<[f64; 3]> = None;
    let mut rows: Vec<([f64; 3], Option<[f64; 3]>, f64, f64)> = Vec::new();
    for (i, p) in profile.cvs.iter().enumerate() {
        let d = v::sub(p, &axis_point);
        let proj = v::dot(&d, &zv);
        let o = v::add(&axis_point, &v::mul(&zv, proj));
        let x = v::sub(p, &o);
        let r = v::len(&x);
        if r > 1e-14 && refdir.is_none() {
            let n = v::norm(&x);
            refdir = Some([n[0], n[1], n[2]]);
        }
        let dir = if r > 1e-14 {
            let n = v::norm(&x);
            Some([n[0], n[1], n[2]])
        } else {
            None
        };
        rows.push(([o[0], o[1], o[2]], dir, r, h[i][3]));
    }
    let Some(refd) = refdir else { return Err("nurbs.err.on_axis") };
    let mut arc_knots: Vec<f64> = Vec::new();
    let mut cvs: Vec<Vec<[f64; 4]>> = Vec::new();
    for (o, xdir, r, w) in rows {
        let x = xdir.unwrap_or(refd);
        let y = v::cross(zv, x);
        let a = arc(o, x, y, r, 0.0, angle)?;
        arc_knots = a.knots.clone();
        let ah = hcvs(&a);
        cvs.push(ah.iter().map(|q| [q[0] * w, q[1] * w, q[2] * w, q[3] * w]).collect());
    }
    Ok(from_h_grid(profile.deg, 2, &profile.knots, &arc_knots, &cvs))
}

/// `planarPatch([p00, p10, p11, p01])`: a bilinear patch.
pub fn planar_patch(p00: [f64; 3], p10: [f64; 3], p11: [f64; 3], p01: [f64; 3]) -> Surface {
    Surface {
        deg_u: 1,
        deg_v: 1,
        knots_u: vec![0.0, 0.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        cvs: vec![vec![p00, p01], vec![p10, p11]],
        w: None,
    }
}

/// § 10.3 `skinParams(H, kind)`: v parameters averaged over the control-point columns (chord or centripetal).
fn skin_params(h: &[Vec<[f64; 4]>], kind: &str) -> Vec<f64> {
    let ns = h.len();
    if ns < 2 {
        return vec![0.0];
    }
    let cols = h[0].len();
    let mut t = vec![0.0; ns];
    for j in 0..cols {
        let pts: Vec<[f64; 3]> = h
            .iter()
            .map(|row| {
                let q = row[j];
                [q[0] / q[3], q[1] / q[3], q[2] / q[3]]
            })
            .collect();
        let tj = f::params(&pts, kind);
        for k in 0..ns {
            t[k] += tj.get(k).copied().unwrap_or(0.0) / cols as f64;
        }
    }
    t[0] = 0.0;
    t[ns - 1] = 1.0;
    t
}

pub struct Loft {
    pub surface: Surface,
    pub params: Vec<f64>,
}

/// `loft(sections, {degree, params, kind, d0, d1})`: one interpolation per control-point column, all sharing the
/// homogeneous values, so rational sections stay exact. (The JS d0/d1-as-function option of MW.408 is open.)
pub fn loft(
    sections: &[Curve],
    degree: usize,
    params_in: Option<&[f64]>,
    kind: &str,
    d0: Option<&[[f64; 4]]>,
    d1: Option<&[[f64; 4]]>,
) -> Result<Loft, &'static str> {
    if sections.len() < 2 {
        return Err("nurbs.err.sections");
    }
    let cs = compatible(sections)?;
    let h: Vec<Vec<[f64; 4]>> = cs.iter().map(hcvs).collect();
    let t: Vec<f64> = match params_in {
        Some(p) => p.to_vec(),
        None => skin_params(&h, kind),
    };
    for k in 1..t.len() {
        if !(t[k] > t[k - 1]) {
            return Err("nurbs.err.sections_order");
        }
    }
    let cols = h[0].len();
    let lists: Vec<Vec<[f64; 4]>> = (0..cols).map(|i| h.iter().map(|row| row[i]).collect()).collect();
    let r = f::interpolate_many(&lists, &t, degree, d0, d1)?;
    let surface = from_h_grid(cs[0].deg, r.deg, &cs[0].knots, &r.knots, &r.rows);
    Ok(Loft { surface, params: t })
}
