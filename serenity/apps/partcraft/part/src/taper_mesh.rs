//! taper-mesh.js — a tapered extrude on the mesh kernel (0.14 MW.168; DOM-free).
//!
//! The exact kernels' rule: at a distance w from the sketch, along the extrude, every outline is drawn w · tan(taper)
//! into the material (holes grow, so a wall gets thinner); a negative angle draws it out.
//!
//! Ported here: [`taper_loops`], [`level_of`], [`taper_points`], [`taper_surfs`] and the guard mapping (`taper_reason`).
//! Spec gap: `taperSolid` needs `Manifold.warp` (the 32-bit round trip puts each corner back on its 64-bit place),
//! which `cc-manifold` does not have yet; the kernel's tapered extrude stays refused until then.

use serde_json::Value;

use crate::i18n::t;
use crate::js;
use crate::kernel::{self, surf_cone, surf_other, surf_plane, surf_span};
use crate::spline::P2;
use crate::thin_region::{self as tr, Chain, Refuse};
use crate::vec::{self as v, Frame, V3};

/// Layers of a tapered wall where an arc meets another piece at a sharp corner.
pub const SLICES: usize = 24;

/// `fail` after `guard`: a spline corner says so, anything else is a taper too large for the outline.
fn guard_message(r: Refuse) -> String {
    match r {
        Refuse::SplineCorner => t("model.thin.spline_corner", &[]),
        Refuse::Fold => t("model.taper.too_large", &[]),
    }
}

/// `taperLoops(sk, regions)`: groups of `[outer, …holes]` chains, the material on their left.
pub fn taper_loops(sk: &Value, regions: &[Value]) -> Result<Vec<Vec<Chain>>, String> {
    let chains = tr::chains_of(sk, true)?;
    let polys: Vec<Vec<P2>> = chains.iter().map(|c| tr::chain_points(c, &tr::chords_of(c, 64.0))).collect();
    let picked: Vec<(usize, Vec<usize>)> = if !regions.is_empty() {
        kernel::regions_at(&polys, regions)?
    } else {
        let first = |i: usize| polys.get(i).and_then(|p| p.first()).copied().unwrap_or([f64::NAN, f64::NAN]);
        let holders: Vec<Vec<usize>> =
            (0..polys.len()).map(|i| (0..polys.len()).filter(|&j| j != i && tr::point_in(&polys[j], first(i))).collect()).collect();
        (0..polys.len())
            .filter(|&i| holders.get(i).map_or(0, Vec::len) % 2 == 0)
            .map(|i| {
                let n = holders.get(i).map_or(0, Vec::len);
                let holes: Vec<usize> = (0..polys.len())
                    .filter(|&j| holders.get(j).map_or(0, Vec::len) == n + 1 && holders.get(j).is_some_and(|h| h.contains(&i)))
                    .collect();
                (i, holes)
            })
            .collect()
    };
    let turn = |i: usize, ccw: bool| -> Chain {
        let c = chains.get(i).cloned().unwrap_or(Chain { closed: false, segs: Vec::new() });
        let area = polys.get(i).map_or(0.0, |p| tr::signed_area(p));
        if (area > 0.0) == ccw { c } else { tr::reverse_chain(&c) }
    };
    Ok(picked
        .iter()
        .map(|(outer, holes)| {
            let mut g = vec![turn(*outer, true)];
            for &h in holes {
                g.push(turn(h, false));
            }
            g
        })
        .collect())
}

/// One group's loops drawn in by `d`; Err(Fold) when an outline folds, vanishes or two of them meet.
pub fn level_of(group: &[Chain], d: f64, segs: f64) -> Result<Vec<Vec<P2>>, Refuse> {
    let mut loops: Vec<Vec<P2>> = Vec::new();
    for c in group {
        let counts = tr::chords_of(c, segs);
        let base = tr::chain_points(c, &counts);
        if d == 0.0 {
            loops.push(base);
            continue;
        }
        let spline = c.segs.iter().find(|s| s.ty == "spline");
        let spline_points = spline.map_or(0, |s| tr::chords(s, segs));
        let off = tr::offset_chain(c, d, spline_points)?;
        let pts = tr::chain_points(&off, &counts);
        if js_sign(tr::signed_area(&pts)) != js_sign(tr::signed_area(&base)) || !tr::offset_holds(c, &pts, d, segs) {
            return Err(Refuse::Fold);
        }
        loops.push(pts);
    }
    if d != 0.0 {
        if tr::polys_touch(&loops) {
            return Err(Refuse::Fold);
        }
        for i in 1..loops.len() {
            let Some(pi) = loops.get(i).and_then(|l| l.first()).copied() else { continue };
            if !tr::point_in(&loops[0], pi) {
                return Err(Refuse::Fold);
            }
            for j in 1..loops.len() {
                if i != j && tr::point_in(&loops[j], pi) {
                    return Err(Refuse::Fold);
                }
            }
        }
    }
    Ok(loops)
}

fn js_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// `taperPoints(groups, w, tn, segs)`: the outlines' points drawn in at height `w`.
pub fn taper_points(groups: &[Vec<Chain>], w: f64, tn: f64, segs: f64) -> Result<Vec<P2>, String> {
    let mut out: Vec<P2> = Vec::new();
    for g in groups {
        let lv = level_of(g, w * tn, segs).map_err(guard_message)?;
        for loop_ in lv {
            out.extend(loop_);
        }
    }
    Ok(out)
}

/// `taperSurfs(groups, frame, { id, tn, z0, h }, has)`: the named side surfaces.
pub fn taper_surfs(groups: &[Vec<Chain>], frame: &Frame, id: &str, tn: f64, z0: f64, h: f64, has: &dyn Fn(&str) -> bool) -> Vec<Value> {
    let mut surfs: Vec<Value> = Vec::new();
    let at = |p: P2, z: f64| -> V3 { v::add(v::to_world(frame, p[0], p[1]), v::mul(frame.n, z)) };
    for g in groups {
        for c in g {
            for s in &c.segs {
                if !has(&s.id) {
                    continue;
                }
                let nm = format!("{id}.side:{}", s.id);
                if s.ty == "line" {
                    let l = js::hypot2(s.b[0] - s.a[0], s.b[1] - s.a[1]);
                    let left = [-(s.b[1] - s.a[1]) / l, (s.b[0] - s.a[0]) / l];
                    let shift = |p: P2, z: f64| -> V3 { at([p[0] + left[0] * z * tn, p[1] + left[1] * z * tn], z) };
                    let a = shift(s.a, z0);
                    let b = shift(s.b, z0);
                    let normal = v::cross(v::sub(b, a), v::sub(shift(s.a, z0 + h), a));
                    let wide = if tn * (z0 + h / 2.0) < 0.0 { 2.0 * tn.abs() * (z0.abs() + h) / l } else { 0.0 };
                    let sa = at(s.a, 0.0);
                    let sb = at(s.b, 0.0);
                    let d = v::sub(sb, sa);
                    surfs.push(surf_span(surf_plane(&nm, normal, a), v::sub(sa, v::mul(d, wide)), v::add(sb, v::mul(d, wide))));
                } else if s.ty == "arc" || s.ty == "circle" {
                    let k = (if s.ccw { 1.0 } else { -1.0 }) * tn;
                    surfs.push(surf_cone(&nm, at(s.c(), s.r() / k), v::mul(frame.n, if k > 0.0 { -1.0 } else { 1.0 }), k.abs()));
                } else {
                    surfs.push(surf_other(&nm));
                }
            }
        }
    }
    surfs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::t;
    use crate::jv;
    use serde_json::json;

    fn point(id: &str, x: f64, y: f64) -> Value {
        json!({"id": id, "type": "point", "x": x, "y": y})
    }
    fn line(id: &str, p1: &str, p2: &str) -> Value {
        json!({"id": id, "type": "line", "p1": p1, "p2": p2})
    }
    fn square_with_hole() -> Value {
        json!({
            "seq": 1,
            "entities": [
                point("p1", 0.0, 0.0), point("p2", 10.0, 0.0), point("p3", 10.0, 10.0), point("p4", 0.0, 10.0), point("c0", 5.0, 5.0),
                line("l1", "p1", "p2"), line("l2", "p2", "p3"), line("l3", "p3", "p4"), line("l4", "p4", "p1"),
                {"id": "h1", "type": "circle", "c": "c0", "r": 2.0}
            ],
            "constraints": []
        })
    }

    #[test]
    fn taper_loops_group_outer_with_holes_turned_the_material_way() {
        let sk = square_with_hole();
        let groups = taper_loops(&sk, &[]).unwrap_or_default();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].len(), 2);
        let ids: Vec<&str> = groups[0][0].segs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["l1", "l2", "l3", "l4"]);
        assert_eq!(groups[0][0].segs[0].a, [0.0, 0.0]);
        let hole = &groups[0][1];
        assert_eq!(hole.segs.len(), 1);
        assert_eq!(hole.segs[0].id, "h1");
        assert!(!hole.segs[0].ccw);
        // the outer loop counter-clockwise, the hole clockwise
        let outer_pts: Vec<P2> = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert!(tr::signed_area(&outer_pts) > 0.0);
        let outer = tr::chain_points(&groups[0][0], &tr::chords_of(&groups[0][0], 64.0));
        assert!(tr::signed_area(&outer) > 0.0);
        let hp = tr::chain_points(&groups[0][1], &tr::chords_of(&groups[0][1], 64.0));
        assert!(tr::signed_area(&hp) < 0.0);
    }

    #[test]
    fn levels_draw_the_outlines_in_and_out_with_holes_growing() {
        let sk = square_with_hole();
        let groups = taper_loops(&sk, &[]).unwrap_or_default();
        let g = &groups[0];
        let lv = level_of(&[g[0].clone()], 1.0, 64.0).unwrap_or_default();
        assert_eq!(lv, vec![vec![[1.0, 1.0], [9.0, 1.0], [9.0, 9.0], [1.0, 9.0]]]);
        let lv = level_of(g, 1.0, 64.0).unwrap_or_default();
        assert_eq!(lv.len(), 2);
        assert_eq!(lv[0], vec![[1.0, 1.0], [9.0, 1.0], [9.0, 9.0], [1.0, 9.0]]);
        assert_eq!(lv[1].len(), 64);
        let p0 = lv[1][0];
        assert!((p0[0] - 8.0).abs() < 1e-12 && (p0[1] - 5.0).abs() < 1e-12);
        let p1 = lv[1][1];
        assert!((p1[0] - 7.985554180016591).abs() < 1e-9 && (p1[1] - 4.705948579011318).abs() < 1e-9);
        // a zero offset gives the chain's own points
        let lv0 = level_of(g, 0.0, 64.0).unwrap_or_default();
        assert_eq!(lv0[0], vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
        // taper points at height w: the outlines drawn in by w·tn
        let pts = taper_points(&groups, 2.0, 0.1, 64.0).unwrap_or_default();
        assert_eq!(pts.len(), 4 + 64);
        assert!((pts[0][0] - 0.2).abs() < 1e-9 && (pts[0][1] - 0.2).abs() < 1e-9);
        assert!((pts[4][0] - 7.2).abs() < 1e-9 && (pts[4][1] - 5.0).abs() < 1e-9);
        // too large for the outline says why
        assert_eq!(taper_points(&groups, 60.0, 0.1, 64.0).err(), Some(t("model.taper.too_large", &[])));
    }

    #[test]
    fn taper_surfaces_name_lines_and_cones() {
        let sk = square_with_hole();
        let groups = taper_loops(&sk, &[]).unwrap_or_default();
        let frame = v::base_plane("front").unwrap_or(v::frame_for([0.0, 0.0, 1.0], [0.0; 3]));
        let surfs = taper_surfs(&groups, &frame, "f1", 0.1, 0.0, 10.0, &|id| id == "l1");
        assert_eq!(surfs.len(), 1);
        let s = &surfs[0];
        assert_eq!(jv::s(s, "name"), "f1.side:l1");
        assert_eq!(jv::s(s, "type"), "plane");
        let span = s.get("span").cloned().unwrap_or(Value::Null);
        assert!((jv::n(&span, "len") - 10.0).abs() < 1e-9);
        // a circle's side is a cone around the axis with k = |tn|
        let cir =
            json!({"seq": 1, "entities": [point("c0", 0.0, 0.0), {"id": "c1", "type": "circle", "c": "c0", "r": 3.0}], "constraints": []});
        let g = taper_loops(&cir, &[]).unwrap_or_default();
        let surfs = taper_surfs(&g, &frame, "f2", 0.1, 0.0, 10.0, &|_| true);
        assert_eq!(surfs.len(), 1);
        assert_eq!(jv::s(&surfs[0], "type"), "cone");
        assert!((jv::n(&surfs[0], "k") - 0.1).abs() < 1e-12);
    }
}
