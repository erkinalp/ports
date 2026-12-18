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

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub o: [f64; 3],
    pub t: [f64; 3],
    pub r: [f64; 3],
    pub s: [f64; 3],
}

/// `frames(rail, ts, {frame, up})`: rotation-minimising (double reflection) from the start's frame, or fixed.
pub fn frames(rail: &Curve, ts: &[f64], frame: &str, up: Option<[f64; 3]>) -> Vec<Frame> {
    let (a, b) = crate::nurbs_curve::domain(rail);
    let n = 64usize.max(ts.len() * 8);
    let mut all: Vec<f64> = (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect();
    all.extend_from_slice(ts);
    all.sort_by(|x, y| x.partial_cmp(y).unwrap_or(core::cmp::Ordering::Equal));
    all.dedup_by(|x, y| (*x - *y).abs() < 1e-15);
    let t0 = crate::nurbs_curve::tangent(rail, all[0]);
    let mut r = match up {
        Some(u) => {
            let d = v::dot(&u, &t0);
            let q = v::sub(&u, &v::mul(&t0, d));
            let q = v::norm(&q);
            [q[0], q[1], q[2]]
        }
        None => [0.0; 3],
    };
    if v::len(&r) < 1e-9 {
        let kv = crate::nurbs_curve::curvature_vector(rail, all[0]);
        if v::len(&kv) > 1e-9 {
            let q = v::norm(&kv);
            r = [q[0], q[1], q[2]];
        } else {
            r = crate::nurbs_vec::perp(t0);
        }
    }
    let mut out: Vec<(f64, Frame)> = Vec::new();
    let mut x = crate::nurbs_curve::point(rail, all[0]);
    let mut t = t0;
    out.push((all[0], Frame { o: x, t, r, s: v::cross(t, r) }));
    for &u in all.iter().skip(1) {
        let x1 = crate::nurbs_curve::point(rail, u);
        let t1 = crate::nurbs_curve::tangent(rail, u);
        if frame == "fixed" {
            let d = v::dot(&r, &t1);
            let q = v::norm(&v::sub(&r, &v::mul(&t1, d)));
            r = [q[0], q[1], q[2]];
        } else {
            let v1 = v::sub(&x1, &x);
            let c1 = v::dot(&v1, &v1);
            if c1 > 1e-300 {
                let f = 2.0 / c1;
                let rl = v::sub(&r, &v::mul(&v1, f * v::dot(&v1, &r)));
                let tl = v::sub(&t, &v::mul(&v1, f * v::dot(&v1, &t)));
                let v2 = v::sub(&t1, &tl);
                let c2 = v::dot(&v2, &v2);
                r = if c2 > 1e-300 {
                    let q = v::sub(&rl, &v::mul(&v2, 2.0 / c2 * v::dot(&v2, &rl)));
                    [q[0], q[1], q[2]]
                } else {
                    [rl[0], rl[1], rl[2]]
                };
            }
            let d = v::dot(&r, &t1);
            let q = v::norm(&v::sub(&r, &v::mul(&t1, d)));
            r = [q[0], q[1], q[2]];
        }
        x = x1;
        t = t1;
        out.push((u, Frame { o: x1, t: t1, r, s: v::cross(t1, r) }));
    }
    ts.iter()
        .map(|&want| {
            out.iter()
                .min_by(|(u, _), (w, _)| (u - want).abs().partial_cmp(&(w - want).abs()).unwrap_or(core::cmp::Ordering::Equal))
                .map(|(_, f)| *f)
                .unwrap_or(out[0].1)
        })
        .collect()
}

fn place_profile(profile: &Curve, f0: &Frame, f: &Frame, scale: f64, twist: f64) -> Curve {
    let (c, sn) = (twist.cos(), twist.sin());
    let cvs: Vec<[f64; 3]> = profile
        .cvs
        .iter()
        .map(|p| {
            let d = v::sub(p, &f0.o);
            let a0 = v::dot(&d, &f0.r);
            let b0 = v::dot(&d, &f0.s);
            let z = v::dot(&d, &f0.t);
            let a = (a0 * c - b0 * sn) * scale;
            let b = (a0 * sn + b0 * c) * scale;
            let zz = z * scale;
            let q = v::add(&f.o, &v::add(&v::add(&v::mul(&f.r, a), &v::mul(&f.s, b)), &v::mul(&f.t, zz)));
            [q[0], q[1], q[2]]
        })
        .collect();
    Curve { deg: profile.deg, knots: profile.knots.clone(), cvs, w: profile.w.clone() }
}

fn sweep_by<F: Fn(&[f64]) -> Vec<Curve>>(place: F, tol: f64, max_sections: usize, degree: usize) -> Result<(Surface, f64), &'static str> {
    let mut n = 4usize;
    loop {
        let ts: Vec<f64> = (0..=n).map(|i| i as f64 / n as f64).collect();
        let secs = place(&ts);
        let l = loft(&secs, degree, Some(&ts), "chord", None, None)?;
        let mids: Vec<f64> = (0..n).map(|i| (ts[i] + ts[i + 1]) / 2.0).collect();
        let refs = place(&mids);
        let mut dev = 0.0_f64;
        for (k, &vv) in mids.iter().enumerate() {
            let sec = &refs[k];
            let (a, b) = crate::nurbs_curve::domain(sec);
            for i in 0..=12 {
                let u = a + (b - a) * i as f64 / 12.0;
                let d = v::dist(&crate::nurbs_surface::point(&l.surface, (u - a) / (b - a), vv), &crate::nurbs_curve::point(sec, u));
                if d > dev {
                    dev = d;
                }
            }
        }
        if dev <= tol || n >= max_sections {
            return Ok((l.surface, dev));
        }
        n = max_sections.min(n * 2);
    }
}

/// `sweep1(profile, rail, {tol, frame, scale, twist, up, maxSections})`: the profile swept along the rail.
pub fn sweep1(
    profile: &Curve,
    rail: &Curve,
    tol: f64,
    frame: &str,
    up: Option<[f64; 3]>,
    scale: Option<&dyn Fn(f64) -> f64>,
    twist: Option<&dyn Fn(f64) -> f64>,
    max_sections: usize,
) -> Result<(Surface, f64), &'static str> {
    let r = reparam(rail, 0.0, 1.0);
    let pr = reparam(profile, 0.0, 1.0);
    let f0 = frames(&r, &[0.0], frame, up)[0];
    sweep_by(
        |ts| {
            let fs = frames(&r, ts, frame, up);
            ts.iter()
                .enumerate()
                .map(|(k, &t)| place_profile(&pr, &f0, &fs[k], scale.map_or(1.0, |s| s(t)), twist.map_or(0.0, |w| w(t))))
                .collect()
        },
        tol,
        max_sections,
        3,
    )
}

/// `sweep2(profile, rail1, rail2, {tol, keepHeight, maxSections})`: the profile swept between two rails.
pub fn sweep2(
    profile: &Curve,
    rail1: &Curve,
    rail2: &Curve,
    tol: f64,
    keep_height: bool,
    max_sections: usize,
) -> Result<(Surface, f64), &'static str> {
    let r1 = reparam(rail1, 0.0, 1.0);
    let r2 = reparam(rail2, 0.0, 1.0);
    let pr = reparam(profile, 0.0, 1.0);
    let frame_at = |t: f64| -> Result<([f64; 3], [f64; 3], [f64; 3], [f64; 3], f64), &'static str> {
        let a = crate::nurbs_curve::point(&r1, t);
        let bp = crate::nurbs_curve::point(&r2, t);
        let x = v::sub(&bp, &a);
        let d = v::len(&x);
        if d < 1e-12 {
            return Err("nurbs.err.rails_meet");
        }
        let xx = v::mul(&x, 1.0 / d);
        let t1 = crate::nurbs_curve::tangent(&r1, t);
        let t2 = crate::nurbs_curve::tangent(&r2, t);
        let mut z = v::add(&t1, &t2);
        z = v::sub(&z, &v::mul(&xx, v::dot(&z, &xx)));
        let mut zv = {
            let q = v::norm(&z);
            [q[0], q[1], q[2]]
        };
        if v::len(&zv) < 1e-12 {
            let p = crate::nurbs_vec::perp([xx[0], xx[1], xx[2]]);
            zv = p;
        }
        let y = v::cross(zv, [xx[0], xx[1], xx[2]]);
        Ok((a, [xx[0], xx[1], xx[2]], y, zv, d))
    };
    let (g0o, g0x, g0y, g0z, g0d) = frame_at(0.0)?;
    let (e0, e1) = crate::nurbs_curve::ends_of(&pr);
    let limit = tol.max(1e-6 * g0d) * 10.0;
    let end_b = v::add(&g0o, &v::mul(&g0x, g0d));
    if v::dist(&e0, &g0o) > limit || v::dist(&e1, &end_b) > limit {
        return Err("nurbs.err.profile_off_rails");
    }
    let local: Vec<[f64; 3]> = pr
        .cvs
        .iter()
        .map(|p| {
            let d = v::sub(p, &g0o);
            [v::dot(&d, &g0x), v::dot(&d, &g0y), v::dot(&d, &g0z)]
        })
        .collect();
    let prc = pr.clone();
    let localc = local.clone();
    sweep_by(
        |ts| {
            ts.iter()
                .map(|&t| {
                    let (go, gx, gy, gz, gd) = frame_at(t).unwrap_or((g0o, g0x, g0y, g0z, g0d));
                    let s = gd / g0d;
                    let sh = if keep_height { 1.0 } else { s };
                    let cvs: Vec<[f64; 3]> = localc
                        .iter()
                        .map(|&[a, b, c]| {
                            let q = v::add(&go, &v::add(&v::add(&v::mul(&gx, a * s), &v::mul(&gy, b * sh)), &v::mul(&gz, c * sh)));
                            [q[0], q[1], q[2]]
                        })
                        .collect();
                    Curve { deg: prc.deg, knots: prc.knots.clone(), cvs, w: prc.w.clone() }
                })
                .collect()
        },
        tol,
        max_sections,
        3,
    )
}

/// `polynomial(c, tol)`: a rational curve fitted by a polynomial one within tol (fitTo of its reparametrisation).
pub fn polynomial(c: &Curve, tol: f64) -> Result<(Curve, f64), &'static str> {
    if c.w.is_none() {
        return Ok((c.clone(), 0.0));
    }
    let r = reparam(c, 0.0, 1.0);
    let deg = c.deg.max(3);
    f::fit_to(&|t| crate::nurbs_curve::point(&r, t), deg, tol, 400, 6, Some(c.cvs.len() * 2))
}

fn make_same(surfs: &[Surface]) -> Result<Vec<Surface>, &'static str> {
    let du = surfs.iter().map(|s| s.deg_u).max().unwrap_or(1);
    let dv = surfs.iter().map(|s| s.deg_v).max().unwrap_or(1);
    let mut ss: Vec<Surface> = Vec::new();
    for s in surfs {
        let mut o = s.clone();
        if o.deg_u < du {
            o = crate::nurbs_surface::elevate(&o, 'u', du - o.deg_u)?;
        }
        if o.deg_v < dv {
            o = crate::nurbs_surface::elevate(&o, 'v', dv - o.deg_v)?;
        }
        ss.push(o);
    }
    for dir in ['u', 'v'] {
        let ls: Vec<&[f64]> = ss.iter().map(|s| if dir == 'u' { s.knots_u.as_slice() } else { s.knots_v.as_slice() }).collect();
        let all = union_knots(&ls);
        for i in 0..ss.len() {
            for (x, m) in &all {
                if *x <= 0.0 || *x >= 1.0 {
                    continue;
                }
                let k = if dir == 'u' { &ss[i].knots_u } else { &ss[i].knots_v };
                let have = multiplicity(k, *x, 1e-12);
                if *m > have {
                    ss[i] = crate::nurbs_surface::insert_knot(&ss[i], dir, *x, *m - have)?;
                }
            }
        }
        let kk = if dir == 'u' { ss[0].knots_u.clone() } else { ss[0].knots_v.clone() };
        for s in ss.iter_mut() {
            if dir == 'u' {
                s.knots_u = kk.clone();
            } else {
                s.knots_v = kk.clone();
            }
        }
    }
    Ok(ss)
}

fn sum_nets(a: &Surface, b: &Surface, c: &Surface) -> Surface {
    let cvs: Vec<Vec<[f64; 3]>> = a
        .cvs
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(|(j, p)| {
                    let q = b.cvs.get(i).and_then(|r| r.get(j)).copied().unwrap_or([0.0; 3]);
                    let r = c.cvs.get(i).and_then(|r| r.get(j)).copied().unwrap_or([0.0; 3]);
                    [p[0] + q[0] - r[0], p[1] + q[1] - r[1], p[2] + q[2] - r[2]]
                })
                .collect()
        })
        .collect();
    Surface { deg_u: a.deg_u, deg_v: a.deg_v, knots_u: a.knots_u.clone(), knots_v: a.knots_v.clone(), cvs, w: None }
}

pub struct Coons {
    pub surface: Surface,
    pub exact: bool,
    pub deviation: f64,
    pub corner_gap: f64,
}

/// `coons(c0, c1, d0, d1, {tol})`: the bilinearly blended Coons patch of four boundary curves (a, b bottom/top, l, r
/// left/right), oriented to meet and converted to polynomial pieces.
pub fn coons(c0: &Curve, c1: &Curve, d0: &Curve, d1: &Curve, tol: f64) -> Result<Coons, &'static str> {
    let mut a = reparam(c0, 0.0, 1.0);
    let mut b = reparam(c1, 0.0, 1.0);
    let mut l = reparam(d0, 0.0, 1.0);
    let mut r = reparam(d1, 0.0, 1.0);
    let ends = crate::nurbs_curve::ends_of;
    let near = |p: [f64; 3], q: [f64; 3]| v::dist(&p, &q);
    let (a0, a1) = ends(&a);
    let (l0, l1) = ends(&l);
    if near(a0, l0) > near(a1, l0) && near(a1, l0) < near(a0, l1) {
        a = crate::nurbs_curve::reverse(&a);
    }
    let (a0, a1) = ends(&a);
    if near(l0, a0) > near(l1, a0) {
        l = crate::nurbs_curve::reverse(&l);
    }
    let (r0, r1) = ends(&r);
    if near(r0, a1) > near(r1, a1) {
        r = crate::nurbs_curve::reverse(&r);
    }
    let (_, l1) = ends(&l);
    let (b0, b1) = ends(&b);
    if near(b0, l1) > near(b1, l1) {
        b = crate::nurbs_curve::reverse(&b);
    }
    let (a0, a1) = ends(&a);
    let (l0, l1) = ends(&l);
    let (r0, r1) = ends(&r);
    let (b0, b1) = ends(&b);
    let _ = (l0, r1);
    let (p00, p10, p01, p11) = (a0, a1, b0, b1);
    let gap = near(p00, l0).max(near(p10, r0)).max(near(p01, l1)).max(near(p11, r1));
    let size = near(p00, p11).max(near(p10, p01)).max(1e-9);
    if gap > tol.max(1e-9 * size) * 1e3 {
        return Err("nurbs.err.corners");
    }
    let mut dev = 0.0_f64;
    let mut poly = |c: &Curve| -> Result<Curve, &'static str> {
        let (q, d) = polynomial(c, tol)?;
        if d > dev {
            dev = d;
        }
        Ok(q)
    };
    let a = poly(&a)?;
    let b = poly(&b)?;
    let l = poly(&l)?;
    let r = poly(&r)?;
    let ru = ruled(&a, &b)?;
    let rv = crate::nurbs_surface::swap(&ruled(&l, &r)?);
    let t = planar_patch(p00, p10, p11, p01);
    let ss = make_same(&[ru, rv, t])?;
    let surface = sum_nets(&ss[0], &ss[1], &ss[2]);
    Ok(Coons { surface, exact: dev == 0.0, deviation: dev, corner_gap: gap })
}

/// `offset(s, d, {tol, maxCvs})`: a new surface at distance d along the normal, fitted to tolerance.
pub fn offset(s: &Surface, d: f64, tol: f64, max_cvs: usize) -> Result<(Surface, f64), &'static str> {
    let s01 = crate::nurbs_surface::reparam(s, (0.0, 1.0), (0.0, 1.0));
    let du = s.deg_u.max(3);
    let dv = s.deg_v.max(3);
    let f = |u: f64, vv: f64| -> [f64; 3] {
        let p = crate::nurbs_surface::point(&s01, u, vv);
        let n = crate::nurbs_surface::normal(&s01, u, vv);
        [p[0] + n[0] * d, p[1] + n[1] * d, p[2] + n[2] * d]
    };
    let (surf, dev) = f::fit_surface_to(&f, du, dv, tol, max_cvs, 4, Some((s.cvs.len(), s.cvs[0].len())))?;
    Ok((surf, dev))
}

/// `rebuild(s, nu, nv, du, dv)`: resample the surface and fit it on clamped uniform knots (same parameterisation).
pub fn rebuild_surface(s: &Surface, nu: usize, nv: usize, du: usize, dv: usize) -> Result<(Surface, f64), &'static str> {
    let s01 = crate::nurbs_surface::reparam(s, (0.0, 1.0), (0.0, 1.0));
    let su = (nu * 4).max(16);
    let sv = (nv * 4).max(16);
    let tu: Vec<f64> = (0..=su).map(|i| i as f64 / su as f64).collect();
    let tv: Vec<f64> = (0..=sv).map(|j| j as f64 / sv as f64).collect();
    let q: Vec<Vec<[f64; 3]>> = tu.iter().map(|&u| tv.iter().map(|&v| crate::nurbs_surface::point(&s01, u, v)).collect()).collect();
    let du2 = du.min(nu.saturating_sub(1));
    let dv2 = dv.min(nv.saturating_sub(1));
    let ku = crate::nurbs_basis::clamped_uniform(nu, du2, 0.0, 1.0);
    let kv = crate::nurbs_basis::clamped_uniform(nv, dv2, 0.0, 1.0);
    let out = f::fit_surface_grid(&q, &tu, &tv, du2, dv2, &ku, &kv)?;
    let mut dev = 0.0_f64;
    for i in 0..su {
        for j in 0..sv {
            let u = (i as f64 + 0.5) / su as f64;
            let v = (j as f64 + 0.5) / sv as f64;
            let d = v::dist(&crate::nurbs_surface::point(&out, u, v), &crate::nurbs_surface::point(&s01, u, v));
            if d > dev {
                dev = d;
            }
        }
    }
    Ok((out, dev))
}

/// Monotone cubic (PCHIP) interpolation of (x, y) (the JS pchip).
struct Pchip {
    x: Vec<f64>,
    y: Vec<f64>,
    h: Vec<f64>,
    m: Vec<f64>,
}

impl Pchip {
    fn new(x: &[f64], y: &[f64]) -> Self {
        let n = x.len();
        let mut h = Vec::new();
        let mut dlt = Vec::new();
        for i in 0..n.saturating_sub(1) {
            let hi = x[i + 1] - x[i];
            h.push(hi);
            dlt.push((y[i + 1] - y[i]) / hi);
        }
        let mut m = vec![0.0; n];
        if n == 2 {
            m[0] = dlt[0];
            m[1] = dlt[0];
        } else if n >= 3 {
            for i in 1..n - 1 {
                if dlt[i - 1] * dlt[i] <= 0.0 {
                    m[i] = 0.0;
                } else {
                    let w1 = 2.0 * h[i] + h[i - 1];
                    let w2 = h[i] + 2.0 * h[i - 1];
                    m[i] = (w1 + w2) / (w1 / dlt[i - 1] + w2 / dlt[i]);
                }
            }
            m[0] = ((2.0 * h[0] + h[1]) * dlt[0] - h[0] * dlt[1]) / (h[0] + h[1]);
            if m[0].signum() != dlt[0].signum() {
                m[0] = 0.0;
            } else if dlt[0].signum() != dlt[1].signum() && m[0].abs() > 3.0 * dlt[0].abs() {
                m[0] = 3.0 * dlt[0];
            }
            let k = n - 1;
            m[k] = ((2.0 * h[k - 1] + h[k - 2]) * dlt[k - 1] - h[k - 1] * dlt[k - 2]) / (h[k - 1] + h[k - 2]);
            if m[k].signum() != dlt[k - 1].signum() {
                m[k] = 0.0;
            } else if dlt[k - 1].signum() != dlt[k - 2].signum() && m[k].abs() > 3.0 * dlt[k - 1].abs() {
                m[k] = 3.0 * dlt[k - 1];
            }
        }
        Pchip { x: x.to_vec(), y: y.to_vec(), h, m }
    }
    fn eval(&self, t: f64) -> f64 {
        let n = self.x.len();
        let mut i = 0;
        while i + 2 < n && t > self.x[i + 1] {
            i += 1;
        }
        let hh = self.h[i];
        let s = (t - self.x[i]) / hh;
        let s2 = s * s;
        let s3 = s2 * s;
        (2.0 * s3 - 3.0 * s2 + 1.0) * self.y[i]
            + (s3 - 2.0 * s2 + s) * hh * self.m[i]
            + (-2.0 * s3 + 3.0 * s2) * self.y[i + 1]
            + (s3 - s2) * hh * self.m[i + 1]
    }
}

fn norm01(a: &[f64]) -> Vec<f64> {
    let first = a.first().copied().unwrap_or(0.0);
    let last = a.last().copied().unwrap_or(0.0);
    let span = last - first;
    a.iter().map(|x| if span == 0.0 { 0.0 } else { (x - first) / span }).collect()
}

fn family(curves: &[Curve], own: &[Vec<f64>], common: &[f64], fit_tol: f64) -> Result<(Vec<Curve>, bool), &'static str> {
    let mut exact = true;
    let mut out = Vec::new();
    for (k, c) in curves.iter().enumerate() {
        let same = own[k].iter().enumerate().all(|(j, x)| common.get(j).is_some_and(|c| (x - c).abs() <= 1e-9));
        if same && c.w.is_none() {
            out.push(c.clone());
            continue;
        }
        exact = false;
        let r = Pchip::new(common, &own[k]);
        let (q, _) =
            f::fit_to(&|t| crate::nurbs_curve::point(c, r.eval(t)), c.deg.max(3), fit_tol, 400, 6, Some(c.cvs.len() + common.len()))?;
        out.push(q);
    }
    Ok((out, exact))
}

pub struct Network {
    pub surface: Surface,
    pub exact: bool,
    pub deviation: f64,
    pub gap: f64,
    pub profiles: usize,
    pub guides: usize,
    pub u_params: Vec<f64>,
    pub v_params: Vec<f64>,
}

/// `network(profiles, guides, {tol, fitTol})`: the transfinite Coons/Gordon surface through an ordered grid of curves,
/// fitted as a polynomial net.
pub fn network(profiles: &[Curve], guides: &[Curve], tol: f64, fit_tol: Option<f64>) -> Result<Network, &'static str> {
    if profiles.len() < 2 || guides.len() < 2 {
        return Err("nurbs.err.network_size");
    }
    let fit_tol = fit_tol.unwrap_or(tol / 10.0);
    let p0: Vec<Curve> = profiles.iter().map(|c| reparam(c, 0.0, 1.0)).collect();
    let g0: Vec<Curve> = guides.iter().map(|c| reparam(c, 0.0, 1.0)).collect();
    let order_by = |list: &[Curve], r: &Curve| -> Vec<Curve> {
        let mut v: Vec<(f64, Curve)> = list.iter().map(|c| (crate::nurbs_curve::curve_curve(r, c).s, c.clone())).collect();
        v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
        v.into_iter().map(|(_, c)| c).collect()
    };
    let g = order_by(&g0, &p0[0]);
    let mut p = order_by(&p0, &g[0]);
    let mut g = g;
    let cross = |p: &[Curve], g: &[Curve]| -> Vec<Vec<crate::nurbs_curve::CurvePair>> {
        p.iter().map(|pp| g.iter().map(|gg| crate::nurbs_curve::curve_curve(pp, gg)).collect()).collect()
    };
    let x = cross(&p, &g);
    let mut gap = 0.0_f64;
    for row in &x {
        for q in row {
            if q.d > gap {
                gap = q.d;
            }
        }
    }
    if gap > tol {
        return Err("nurbs.err.network_gap");
    }
    for k in 0..p.len() {
        if x[k][x[k].len() - 1].s < x[k][0].s {
            p[k] = crate::nurbs_curve::reverse(&p[k]);
        }
    }
    for j in 0..g.len() {
        if x[x.len() - 1][j].t < x[0][j].t {
            g[j] = crate::nurbs_curve::reverse(&g[j]);
        }
    }
    let y = cross(&p, &g);
    let own_u: Vec<Vec<f64>> = y.iter().map(|row| row.iter().map(|q| q.s).collect()).collect();
    let own_v: Vec<Vec<f64>> = (0..g.len()).map(|j| y.iter().map(|row| row[j].t).collect()).collect();
    let ubar: Vec<f64> = (0..g.len()).map(|j| own_u.iter().map(|row| row[j]).sum::<f64>() / p.len() as f64).collect();
    let vbar: Vec<f64> = (0..p.len()).map(|k| own_v.iter().map(|row| row[k]).sum::<f64>() / g.len() as f64).collect();
    let ub = norm01(&ubar);
    let vb = norm01(&vbar);
    let trim_to = |c: &Curve, a: f64, b: f64| -> Result<Curve, &'static str> {
        let seg = crate::nurbs_curve::segment(c, a.max(0.0), b.min(1.0))?;
        Ok(reparam(&seg, 0.0, 1.0))
    };
    let mut pt = Vec::new();
    for k in 0..p.len() {
        pt.push(trim_to(&p[k], own_u[k][0], own_u[k][g.len() - 1])?);
    }
    let mut gt = Vec::new();
    for j in 0..g.len() {
        gt.push(trim_to(&g[j], own_v[j][0], own_v[j][p.len() - 1])?);
    }
    let own_u2: Vec<Vec<f64>> = own_u.iter().map(|r| norm01(r)).collect();
    let own_v2: Vec<Vec<f64>> = own_v.iter().map(|r| norm01(r)).collect();
    let (fp, exact_p) = family(&pt, &own_u2, &ub, fit_tol)?;
    let (fg, exact_g) = family(&gt, &own_v2, &vb, fit_tol)?;
    let lu = loft(&fp, p.len().saturating_sub(1).min(3), Some(&vb), "chord", None, None)?.surface;
    let lv = crate::nurbs_surface::swap(&loft(&fg, g.len().saturating_sub(1).min(3), Some(&ub), "chord", None, None)?.surface);
    let mut q: Vec<Vec<[f64; 4]>> = Vec::new();
    for j in 0..ub.len() {
        let mut row = Vec::new();
        for k in 0..vb.len() {
            let a = crate::nurbs_curve::point(&fp[k], ub[j]);
            let b = crate::nurbs_curve::point(&fg[j], vb[k]);
            row.push([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0, 1.0]);
        }
        q.push(row);
    }
    let dv = p.len().saturating_sub(1).min(3);
    let rows_v = f::interpolate_many(&q, &vb, dv, None, None)?;
    let nvc = rows_v.rows[0].len();
    let cols: Vec<Vec<[f64; 4]>> = (0..nvc).map(|jj| rows_v.rows.iter().map(|r| r[jj]).collect()).collect();
    let du = g.len().saturating_sub(1).min(3);
    let cols_u = f::interpolate_many(&cols, &ub, du, None, None)?;
    let nuc = cols_u.rows[0].len();
    let cvs: Vec<Vec<[f64; 3]>> = (0..nuc)
        .map(|i| {
            (0..nvc)
                .map(|j| {
                    let c = cols_u.rows[j][i];
                    [c[0], c[1], c[2]]
                })
                .collect()
        })
        .collect();
    let t = Surface { deg_u: cols_u.deg, deg_v: rows_v.deg, knots_u: cols_u.knots.clone(), knots_v: rows_v.knots.clone(), cvs, w: None };
    let ss = make_same(&[lu, lv, t])?;
    let surface = sum_nets(&ss[0], &ss[1], &ss[2]);
    let mut dev = 0.0_f64;
    for k in 0..pt.len() {
        let pc = Pchip::new(&ub, &own_u2[k]);
        for i in 0..=24 {
            let u = i as f64 / 24.0;
            let prm = if own_u2[k].is_empty() { u } else { pc.eval(u) };
            let d = v::dist(&crate::nurbs_surface::point(&surface, u, vb[k]), &crate::nurbs_curve::point(&pt[k], prm));
            if d > dev {
                dev = d;
            }
        }
    }
    for j in 0..gt.len() {
        let pc = Pchip::new(&vb, &own_v2[j]);
        for i in 0..=24 {
            let vv = i as f64 / 24.0;
            let prm = if own_v2[j].is_empty() { vv } else { pc.eval(vv) };
            let d = v::dist(&crate::nurbs_surface::point(&surface, ub[j], vv), &crate::nurbs_curve::point(&gt[j], prm));
            if d > dev {
                dev = d;
            }
        }
    }
    Ok(Network { surface, exact: exact_p && exact_g, deviation: dev, gap, profiles: p.len(), guides: g.len(), u_params: ub, v_params: vb })
}

/// `extend(s, edge, length)`: carry the surface on past an edge by `length` (de Casteljau continuation of the last knot
/// span's polynomial; exact, the joint knot left at multiplicity p). Returns the new surface and the length/joint
/// actually reached.
pub fn extend(s: &Surface, edge: &str, length: f64) -> Result<(Surface, f64, f64), &'static str> {
    if !(length > 0.0) {
        return Err("nurbs.err.length");
    }
    crate::nurbs_surface::edge_params(s, edge)?;
    let dir = edge.chars().next().unwrap_or('u');
    let flip = edge.chars().nth(1) == Some('0');
    let mut w = s.clone();
    if dir == 'v' {
        w = crate::nurbs_surface::swap(&w);
    }
    if flip {
        w = crate::nurbs_surface::reverse(&w, 'u')?;
    }
    w = crate::nurbs_surface::reparam(&w, (0.0, 1.0), (0.0, 1.0));
    let p = w.deg_u;
    let ks: Vec<f64> = crate::nurbs_basis::distinct_knots(&w.knots_u, crate::nurbs_basis::KTOL).into_iter().map(|(u, _)| u).collect();
    let last = if ks.len() >= 2 { ks[ks.len() - 2] } else { 0.0 };
    let piece = if last > 0.0 { crate::nurbs_surface::split(&w, 'u', last)?.1 } else { w.clone() };
    let hp = crate::nurbs_surface::hgrid(&piece);
    let vcount = hp[0].len();
    let build = |du: f64| -> (Surface, Surface) {
        let t = (1.0 + du - last) / (1.0 - last);
        let s_cut = (1.0 - last) / (1.0 + du - last);
        let mut ext_rows: Vec<Vec<[f64; 4]>> = Vec::new();
        for j in 0..vcount {
            let mut q: Vec<[f64; 4]> = hp.iter().map(|r| r[j]).collect();
            let mut left = vec![q[0]];
            for _r in 1..=p {
                let nx: Vec<[f64; 4]> = q
                    .windows(2)
                    .map(|w| {
                        let c = v::comb(&w[0], 1.0 - t, &w[1], t);
                        [c[0], c[1], c[2], c[3]]
                    })
                    .collect();
                q = nx;
                left.push(q[0]);
            }
            let mut z = left;
            let mut right = Vec::new();
            for _r in 1..=p {
                right.push(z[z.len() - 1]);
                let nx: Vec<[f64; 4]> = z
                    .windows(2)
                    .map(|w| {
                        let c = v::comb(&w[0], 1.0 - s_cut, &w[1], s_cut);
                        [c[0], c[1], c[2], c[3]]
                    })
                    .collect();
                z = nx;
            }
            right.push(z[0]);
            right.reverse();
            ext_rows.push(right);
        }
        let mut knots_u = w.knots_u[..w.knots_u.len() - 1].to_vec();
        for _ in 0..=p {
            knots_u.push(1.0 + du);
        }
        let mut net = crate::nurbs_surface::hgrid(&w);
        for i in 1..=p {
            net.push(ext_rows.iter().map(|row| row[i]).collect());
        }
        let mut knots_ext = vec![0.0; p + 1];
        knots_ext.extend(vec![1.0; p + 1]);
        let ext_pw: Vec<Vec<[f64; 4]>> = (0..p + 1).map(|i| ext_rows.iter().map(|row| row[i]).collect()).collect();
        let ext = from_h_grid(p, w.deg_v, &knots_ext, &w.knots_v, &ext_pw);
        let kn: Vec<f64> = knots_u.iter().map(|x| x / (1.0 + du)).collect();
        let out = from_h_grid(p, w.deg_v, &kn, &w.knots_v, &net);
        (out, ext)
    };
    let len_of = |du: f64| -> f64 {
        let (_, ext) = build(du);
        let c = crate::nurbs_surface::iso_curve(&ext, 'v', 0.5);
        crate::nurbs_curve::arc_length(&c, None, None)
    };
    let d0_den = {
        let d = crate::nurbs_surface::derivs(&w, 1.0, 0.5, 1);
        let l = v::len(&d[1][0]);
        if l == 0.0 { 1.0 } else { l }
    };
    let mut d0 = length / d0_den;
    let mut l0 = len_of(d0);
    let mut d1 = d0 * length / l0.max(1e-300);
    let mut l1 = len_of(d1);
    for _ in 0..30 {
        if (l1 - length).abs() <= 1e-10 * length {
            break;
        }
        let dn = if l1 == l0 { d1 * length / l1 } else { d1 + (length - l1) * (d1 - d0) / (l1 - l0) };
        d0 = d1;
        l0 = l1;
        d1 = if dn > 0.0 { dn } else { d1 / 2.0 };
        l1 = len_of(d1);
    }
    let (mut out, _) = build(d1);
    if flip {
        out = crate::nurbs_surface::reverse(&out, 'u')?;
    }
    if dir == 'v' {
        out = crate::nurbs_surface::swap(&out);
    }
    let joint = if flip { d1 / (1.0 + d1) } else { 1.0 / (1.0 + d1) };
    Ok((out, l1, joint))
}
