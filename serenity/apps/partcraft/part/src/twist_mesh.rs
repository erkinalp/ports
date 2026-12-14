//! twist-mesh.js — the pure part of a twisted extrude on the mesh kernel (0.14 MW.226).
//!
//! Ported here: [`twist_steps`] (how many steps up the depth), [`poly_groups`] (the outline's polygons grouped
//! outer-with-holes by nesting, outer counter-clockwise, holes clockwise), [`centroid`] (the centre of area of a
//! closed polygon) and [`splits`] (how many pieces each edge is split into). `twistSolid` itself (the level mesh,
//! the caps' triangulation and the 32-bit round trip) is not ported yet.

use crate::i18n::t;
use crate::sketch;
use crate::spline::P2;
use cc_manifold::{Manifold, Mesh};

/// The most steps up the depth (`MAX_STEPS`).
pub const MAX_STEPS: i64 = 720;

/// `twistSteps(twist, segs)`: max(8, ceil(|twist| / 5°)), finer when the part's own circles are finer than 5° a
/// piece; never above 720. `segs` is the part's resolution (64 when unset).
pub fn twist_steps(twist: f64, segs: f64) -> i64 {
    let n = crate::js::max(3.0, segs);
    let step = crate::js::min(5.0, 360.0 / n);
    let raw = (twist.abs() / step - 1e-9).ceil();
    let k = crate::js::max(8.0, if raw.is_nan() { 8.0 } else { raw });
    if k >= MAX_STEPS as f64 { MAX_STEPS } else { k as i64 }
}

/// A polygon's signed area (counter-clockwise positive).
pub fn signed_area(poly: &[P2]) -> f64 {
    let mut a = 0.0;
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        a += p[0] * q[1] - q[0] * p[1];
    }
    a / 2.0
}

/// One outer polygon and its holes, each polygon wound as the material's side needs.
#[derive(Clone, Debug, PartialEq)]
pub struct PolyGroup {
    /// outer first (counter-clockwise), then the holes (clockwise).
    pub polys: Vec<Vec<P2>>,
}

/// The profile's polygons grouped outer-with-holes by nesting (even depth = material), outer counter-clockwise,
/// holes clockwise (`polyGroups(loops)`).
pub fn poly_groups(loops: &[Vec<P2>]) -> Vec<PolyGroup> {
    let n = loops.len();
    let holders: Vec<Vec<usize>> = (0..n)
        .map(|i| {
            let first = loops[i].first().copied();
            (0..n)
                .filter(|&j| j != i && first.is_some_and(|p| sketch::inside_loops(std::slice::from_ref(&loops[j]), p)))
                .collect()
        })
        .collect();
    let turn = |i: usize, ccw: bool| -> Vec<P2> {
        let l = &loops[i];
        if (signed_area(l) > 0.0) == ccw { l.clone() } else { l.iter().rev().copied().collect() }
    };
    (0..n)
        .filter(|i| holders[*i].len() % 2 == 0)
        .map(|i| {
            let mut polys = vec![turn(i, true)];
            for (j, h) in holders.iter().enumerate() {
                if h.len() == holders[i].len() + 1 && h.contains(&i) {
                    polys.push(turn(j, false));
                }
            }
            PolyGroup { polys }
        })
        .collect()
}

/// The centre of area of a closed polygon (summed about its first point, so a sketch far from the origin keeps its
/// digits) (`centroid(poly)`).
pub fn centroid(poly: &[P2]) -> P2 {
    let Some([ox, oy]) = poly.first().copied() else { return [f64::NAN, f64::NAN] };
    let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        let (x0, y0) = (p[0] - ox, p[1] - oy);
        let (x1, y1) = (q[0] - ox, q[1] - oy);
        let c = x0 * y1 - x1 * y0;
        a += c;
        cx += (x0 + x1) * c;
        cy += (y0 + y1) * c;
    }
    [ox + cx / (3.0 * a), oy + cy / (3.0 * a)]
}

/// How many pieces each edge of each loop is split into (taken from the sketch's own outline, the same at every
/// level): at most 48, at least 1 (`splits(loops)`).
pub fn splits(loops: &[Vec<P2>]) -> Vec<Vec<i64>> {
    let lens: Vec<Vec<f64>> = loops
        .iter()
        .map(|p| {
            (0..p.len())
                .map(|i| {
                    let a = p[i];
                    let b = p[(i + 1) % p.len()];
                    crate::js::hypot2(b[0] - a[0], b[1] - a[1])
                })
                .collect()
        })
        .collect();
    let total_max = lens.iter().map(|l| l.iter().sum::<f64>()).fold(f64::NEG_INFINITY, crate::js::max);
    let piece = total_max / 96.0;
    lens.iter()
        .map(|l| l.iter().map(|d| crate::js::min(48.0, crate::js::max(1.0, (d / piece - 1e-9).ceil())) as i64).collect())
        .collect()
}

/// `twistSolid(M, T, groups, { twist, tn, z0, h, segs })` without a taper: the level mesh of a twisted outline in
/// the sketch's frame (z = the sketch normal). Each group's copies are turned about the centroid of its outer
/// outline by twist · z / h; the sides are flat triangles meeting at the surface's own point half a step up; the caps
/// are triangulated by the manifold triangulator and the mesh goes in as 32-bit floats.
pub fn twist_solid(groups: &[PolyGroup], twist: f64, z0: f64, h: f64, segs: f64) -> Result<Manifold, String> {
    let k = twist_steps(twist, segs);
    let mut solids: Vec<Manifold> = Vec::new();
    for g in groups {
        let flat = g.polys.clone();
        let Some(outer) = flat.first() else { continue };
        let n = splits(&flat);
        let c = centroid(outer);
        let two_k = 2.0 * k as f64;
        let z_at = |j: i64| if j == 2 * k { z0 + h } else { z0 + h * (j as f64) / two_k };
        let level = |j: i64| -> Vec<Vec<P2>> {
            let z = z_at(j);
            let a = (twist * std::f64::consts::PI / 180.0) * (z / h);
            let (ca, sa) = (a.cos(), a.sin());
            flat.iter()
                .enumerate()
                .map(|(li, poly)| {
                    let ns = n.get(li).map(Vec::as_slice).unwrap_or(&[]);
                    let m = poly.len();
                    let mut out: Vec<P2> = Vec::new();
                    for i in 0..m {
                        let Some(a) = poly.get(i).copied() else { continue };
                        let b = poly.get((i + 1) % m).copied().unwrap_or(a);
                        let pieces = ns.get(i).copied().unwrap_or(1).max(1);
                        for kk in 0..pieces {
                            let t = if kk == 0 { 0.0 } else { kk as f64 / pieces as f64 };
                            let x = a[0] + (b[0] - a[0]) * t;
                            let y = a[1] + (b[1] - a[1]) * t;
                            let (u, v) = (x - c[0], y - c[1]);
                            out.push([c[0] + u * ca - v * sa, c[1] + u * sa + v * ca]);
                        }
                    }
                    out
                })
                .collect()
        };
        let first = level(0);
        let sizes: Vec<usize> = first.iter().map(Vec::len).collect();
        let mut verts: Vec<[f64; 3]> = Vec::new();
        let mut tris: Vec<u32> = Vec::new();
        let push = |verts: &mut Vec<[f64; 3]>, p: P2, z: f64| -> u32 {
            let i = verts.len() as u32;
            verts.push([p[0], p[1], z]);
            i
        };
        for lp in &first {
            for &p in lp {
                push(&mut verts, p, z_at(0));
            }
        }
        let mut below = 0usize;
        let mut lower = first.clone();
        for kk in 0..k {
            let half = level(2 * kk + 1);
            let upper = level(2 * kk + 2);
            let above = verts.len();
            for lp in &upper {
                for &p in lp {
                    push(&mut verts, p, z_at(2 * kk + 2));
                }
            }
            let mut at = 0usize;
            for (li, lp) in half.iter().enumerate() {
                let m = sizes.get(li).copied().unwrap_or(0);
                for i in 0..m {
                    let a = (below + at + i) as u32;
                    let b = (below + at + (i + 1) % m) as u32;
                    let d = (above + at + i) as u32;
                    let e = (above + at + (i + 1) % m) as u32;
                    let p = lp.get(i).copied().unwrap_or([f64::NAN; 2]);
                    let q = lp.get((i + 1) % m).copied().unwrap_or(p);
                    let mid = push(&mut verts, [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0], z_at(2 * kk + 1));
                    tris.extend_from_slice(&[a, b, mid, b, e, mid, e, d, mid, d, a, mid]);
                }
                at += m;
            }
            below = above;
            lower = upper;
        }
        if let Some(top) = cc_manifold::triangulate_polys(&first) {
            for [a, b, cc] in top {
                tris.extend_from_slice(&[a, cc, b]);
            }
        }
        if let Some(bottom) = cc_manifold::triangulate_polys(&lower) {
            let off = below as u32;
            for [a, b, cc] in bottom {
                tris.extend_from_slice(&[off + a, off + b, off + cc]);
            }
        }
        let props: Vec<f32> = verts.iter().flat_map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
        let mesh = Mesh::new(3, props, tris);
        match Manifold::from_mesh(&mesh) {
            Ok(m) if !m.is_empty() => solids.push(m),
            _ => return Err(t("model.taper.too_large", &[])),
        }
    }
    let Some(first) = solids.first().cloned() else { return Err(t("model.taper.too_large", &[])) };
    Ok(solids.iter().skip(1).fold(first, |a, b| a.add(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_count_follows_the_angle_and_the_resolution() {
        assert_eq!(twist_steps(0.0, 64.0), 8);
        assert_eq!(twist_steps(90.0, 64.0), 18);
        assert_eq!(twist_steps(-90.0, 64.0), 18);
        assert_eq!(twist_steps(4000.0, 64.0), MAX_STEPS);
        // finer circles: segs 180 gives 2° pieces
        assert_eq!(twist_steps(90.0, 180.0), 45);
        assert_eq!(twist_steps(90.0, 8.0), 18);
    }

    #[test]
    fn polygons_are_grouped_outer_with_holes_by_nesting() {
        let outer = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let hole = vec![[2.0, 2.0], [2.0, 4.0], [4.0, 4.0], [4.0, 2.0]];
        let gs = poly_groups(&[outer.clone(), hole]);
        assert_eq!(gs.len(), 1);
        assert_eq!(gs[0].polys.len(), 2);
        assert!(signed_area(&gs[0].polys[0]) > 0.0);
        assert!(signed_area(&gs[0].polys[1]) < 0.0);
        // a lone clockwise outline is turned counter-clockwise
        let cw = vec![[0.0, 0.0], [0.0, 10.0], [10.0, 10.0], [10.0, 0.0]];
        let gs = poly_groups(&[cw]);
        assert_eq!(gs.len(), 1);
        assert!(signed_area(&gs[0].polys[0]) > 0.0);
        assert!(poly_groups(&[]).is_empty());
    }

    #[test]
    fn a_twisted_solid_keeps_its_volume_with_and_without_a_hole() {
        let sq = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let g = poly_groups(&[sq.clone()]);
        let m = twist_solid(&g, 90.0, 0.0, 10.0, 64.0).unwrap_or_else(|e| panic!("{e}"));
        assert!((m.volume() - 1000.0).abs() < 20.0, "volume {}", m.volume());
        let hole = vec![[4.0, 4.0], [4.0, 6.0], [6.0, 6.0], [6.0, 4.0]];
        let g = poly_groups(&[sq, hole]);
        let m = twist_solid(&g, -45.0, 0.0, 10.0, 64.0).unwrap_or_else(|e| panic!("{e}"));
        assert!((m.volume() - 960.0).abs() < 20.0, "volume {}", m.volume());
        // the caps come from the manifold triangulator (holes included)
        let tri = cc_manifold::triangulate_polys(&[vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]]);
        let tri = tri.unwrap_or_default();
        assert!(!tri.is_empty());
    }

    #[test]
    fn the_centroid_and_the_edge_splits() {
        let sq = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let c = centroid(&sq);
        assert!((c[0] - 5.0).abs() < 1e-12 && (c[1] - 5.0).abs() < 1e-12);
        // far from the origin the digits survive
        let far: Vec<P2> = sq.iter().map(|p| [p[0] + 1.0e7, p[1] - 3.0e6]).collect();
        let c = centroid(&far);
        assert!((c[0] - (5.0 + 1.0e7)).abs() < 1e-6 && (c[1] - (5.0 - 3.0e6)).abs() < 1e-6);
        let sp = splits(&[sq]);
        assert_eq!(sp, vec![vec![24, 24, 24, 24]]);
        // one long edge against two tiny ones: 96 pieces capped at 48
        let spike = vec![[0.0, 0.0], [1000.0, 0.0], [0.0, 0.01]];
        let sp = splits(&[spike]);
        assert_eq!(sp[0], vec![48, 48, 1]);
    }
}
