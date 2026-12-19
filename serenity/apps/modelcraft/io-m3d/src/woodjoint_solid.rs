//! wood-joint.js `jointSolids` (0.13 MW.106) — the tenon and its mortise, a housing or a rebate, with the app's
//! manifold kernel: the tongue outline from the seat and shoulders, the thickness probe, the tongue added and the
//! pocket cut, the split test and the added/removed volumes. Ported from `modelcraft-v0.14.0/app/wood-joint.js`.

use cc_m3d::error::{Error, Res};
use cc_m3d::woodjoint::Seat;
use cc_manifold::{Manifold, Mesh};

use crate::gridbin_bool::{origin, to_manifold, tris_of};

type Tri = [[f64; 3]; 3];
type P2 = [f64; 2];

#[derive(Clone, Debug)]
pub struct JointOpts {
    pub kind: String,
    pub shoulders: [f64; 4],
    pub length: Option<f64>,
    pub through: bool,
    pub gap: f64,
    pub bottom_gap: f64,
}
impl Default for JointOpts {
    fn default() -> Self {
        JointOpts { kind: "tenon".into(), shoulders: [0.0; 4], length: None, through: false, gap: 0.0, bottom_gap: 0.0 }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct JointStats {
    pub kind: String,
    pub tongue_width: f64,
    pub tongue_height: f64,
    pub length: f64,
    pub pocket_depth: f64,
    pub through: f64,
    pub added: f64,
    pub removed: f64,
    pub inset: Option<&'static str>,
}
#[derive(Clone, Debug)]
pub struct Joint {
    pub a: Vec<Tri>,
    pub b: Vec<Tri>,
    pub stats: JointStats,
}

fn dist_seg(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}
fn dist_boundary(p: P2, poly: &[P2]) -> f64 {
    let mut m = f64::INFINITY;
    for i in 0..poly.len() {
        m = m.min(dist_seg(p, poly[i], poly[(i + 1) % poly.len()]));
    }
    m
}
fn grow_rect(poly: &[P2], g: f64) -> Option<Vec<P2>> {
    if !(g > 0.0) {
        return Some(poly.to_vec());
    }
    let rect = cc_m3d::woodjoint::rect_of_public(poly, 1e-9)?;
    Some(vec![[rect.u0 - g, rect.v0 - g], [rect.u1 + g, rect.v0 - g], [rect.u1 + g, rect.v1 + g], [rect.u0 - g, rect.v1 + g]])
}

fn round_f32(m: &Manifold) -> Manifold {
    let g = m.get_mesh();
    let mesh = Mesh::new(3, g.vert_properties.clone(), g.tri_verts.clone());
    Manifold::from_mesh_unchecked(&mesh)
}

fn prism(poly: &[P2], from: f64, to: f64, m4: &[f64; 16], org: [f64; 3]) -> Res<Manifold> {
    let ex = Manifold::extrude(&[poly.to_vec()], to - from, 0, 0.0, [1.0, 1.0]);
    let moved = ex.translate([0.0, 0.0, from]);
    // m4 is the JS column-major seat frame with the origin offset
    let _ = org;
    Ok(round_f32(&moved.transform_mat4(m4)))
}

fn make_m4(seat: &Seat, org: [f64; 3]) -> [f64; 16] {
    let p = &seat.plane;
    let o = [p.o[0] - org[0], p.o[1] - org[1], p.o[2] - org[2]];
    [p.u[0], p.u[1], p.u[2], 0.0, p.v[0], p.v[1], p.v[2], 0.0, p.n[0], p.n[1], p.n[2], 0.0, o[0], o[1], o[2], 1.0]
}

/// `jointSolids(trisA, trisB, seat, o)` → the two boards after the joint, or a refusal code.
pub fn joint_solids(tris_a: &[Tri], tris_b: &[Tri], seat: &Seat, o: &JointOpts) -> Result<Joint, &'static str> {
    let kind = o.kind.as_str();
    let tongues_a = seat.tongue == 'a';
    let tb: &[Tri] = if tongues_a { tris_a } else { tris_b };
    let ob: &[Tri] = if tongues_a { tris_b } else { tris_a };
    let eps = seat.eps;
    let bb = origin(&[tris_a, tris_b]);
    let org = bb;
    let pl = &seat.plane;
    let gap = o.gap;
    let bgap = o.bottom_gap;
    if !(gap.is_finite() && gap >= 0.0 && bgap.is_finite() && bgap >= 0.0) {
        return Err("bad");
    }
    let shoulders = if kind == "tenon" { o.shoulders } else { [0.0; 4] };
    if shoulders.iter().any(|x| !(x.is_finite() && *x >= 0.0)) {
        return Err("bad");
    }
    let through = o.through && kind == "tenon";
    if !through && !o.length.is_some_and(|l| l.is_finite() && l > 0.0) {
        return Err("bad");
    }
    if kind == "rebate" {
        let edge = seat.outline.iter().enumerate().any(|(i, p)| {
            let q = seat.outline[(i + 1) % seat.outline.len()];
            dist_boundary(*p, &seat.host_outline) <= eps
                || dist_boundary([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0], &seat.host_outline) <= eps
        });
        if !edge {
            return Err("not-edge");
        }
    }
    let inset = None;
    let tongue2: Vec<P2> = if let Some(r) = seat.rect {
        let [top, right, bottom, left] = shoulders;
        let (u0, u1, v0, v1) = (r.u0 + left, r.u1 - right, r.v0 + bottom, r.v1 - top);
        if u1 - u0 <= eps || v1 - v0 <= eps {
            return Err("too-big");
        }
        vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]]
    } else {
        let big = shoulders.iter().copied().fold(0.0, f64::max);
        if big > 0.0 {
            // the JS insets a non-rectangular outline with a CrossSection offset; the kernel here has no offset yet
            return Err("too-big");
        }
        seat.outline.clone()
    };
    let _ = inset;
    let ub: Vec<f64> = tongue2.iter().map(|p| p[0]).collect();
    let vb: Vec<f64> = tongue2.iter().map(|p| p[1]).collect();
    let tongue_width = ub.iter().copied().fold(f64::NEG_INFINITY, f64::max) - ub.iter().copied().fold(f64::INFINITY, f64::min);
    let tongue_height = vb.iter().copied().fold(f64::NEG_INFINITY, f64::max) - vb.iter().copied().fold(f64::INFINITY, f64::min);
    let dlt = 10.0 * eps;
    let m4 = make_m4(seat, org);
    let to_m = |t: &[Tri]| -> Result<Manifold, &'static str> { to_manifold(t, org).map_err(|_| "empty") };
    let t_man = to_m(tb)?;
    let o_man = to_m(ob)?;
    let size = seat.size;
    let probe = prism(&tongue2, -dlt, size * 2.0, &m4, org).map_err(|_| "empty")?.intersect(&o_man);
    if probe.is_empty() {
        return Err("empty");
    }
    let mut far = f64::NEG_INFINITY;
    {
        let g = probe.get_mesh();
        let np = usize::try_from(g.num_prop).unwrap_or(3);
        let vp = |i: usize, k: usize| g.vert_properties.get(i * np + k).copied().unwrap_or(0.0);
        let nv = g.num_vert();
        for i in 0..nv {
            let x = f64::from(vp(i, 0)) + org[0] - pl.o[0];
            let y = f64::from(vp(i, 1)) + org[1] - pl.o[1];
            let z = f64::from(vp(i, 2)) + org[2] - pl.o[2];
            far = far.max(x * pl.n[0] + y * pl.n[1] + z * pl.n[2]);
        }
    }
    let length = if through { far } else { o.length.unwrap_or(0.0) };
    if !through && length + bgap > far + eps {
        return Err("too-long");
    }
    let pocket_to = if through { far + dlt } else { length + bgap };
    let tongue_solid = prism(&tongue2, -dlt, length, &m4, org).map_err(|_| "empty")?;
    let pocket_poly = grow_rect(&tongue2, gap).ok_or("bad")?;
    let pocket = prism(&pocket_poly, -dlt, pocket_to, &m4, org).map_err(|_| "empty")?;
    let new_t = t_man.add(&tongue_solid);
    let new_o = o_man.subtract(&pocket);
    if new_o.is_empty() || new_t.is_empty() {
        return Err("empty");
    }
    let wide_poly = grow_rect(&tongue2, gap + 3.0 * eps).ok_or("bad")?;
    let wide = prism(&wide_poly, -dlt, pocket_to, &m4, org).map_err(|_| "empty")?;
    let test = o_man.subtract(&wide);
    let pieces = if test.is_empty() { 0 } else { test.decompose_count() };
    if pieces > 1 {
        return Err("splits");
    }
    let added = new_t.volume() - t_man.volume();
    let removed = o_man.volume() - new_o.volume();
    let tt = tris_of(&new_t, org);
    let oo = tris_of(&new_o, org);
    let (a, b) = if tongues_a { (tt, oo) } else { (oo, tt) };
    Ok(Joint {
        a,
        b,
        stats: JointStats {
            kind: kind.to_string(),
            tongue_width,
            tongue_height,
            length,
            pocket_depth: if through { far } else { length + bgap },
            through: far,
            added,
            removed,
            inset,
        },
    })
}

// keep Res/Error names for the next slice's Refusal mapping
#[allow(dead_code)]
fn _later(e: Error) -> Res<()> {
    Err(e)
}
