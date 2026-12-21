//! render/pt-lighttree.js — many-light sampling for the path tracer (0.7 RN.3; RENDER-SPEC § 5.2, § 6.5): a binary tree over
//! the bounded lights, each node with the lights' bounds, total power and an orientation cone, so a shading point picks a
//! light by walking down the tree with probabilities ∝ each child's importance. No DOM, no imports. Ported from
//! `modelcraft-v0.14.0/app/render/pt-lighttree.js`: NODE_FLOATS, build_light_tree (median split on the longest axis of the
//! centres, balanced and deterministic, cone union as pbrt-v4's DirectionCone), importance (pbrt-v4 LightBounds::
//! Importance), pick, pdf_of. Node (16 floats): (bmin.xyz, power), (bmax.xyz, cos θo), (axis.xyz, cos θe), (child, flags).

use std::f64::consts::PI;

use crate::js::hypot3;
use crate::jsmath::JsMath;

pub const NODE_FLOATS: usize = 16;

fn jmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}
fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}
fn or1(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 1.0 } else { x }
}
fn vlen(v: [f64; 3]) -> f64 {
    hypot3(v[0], v[1], v[2])
}
fn vnorm(v: [f64; 3]) -> [f64; 3] {
    let l = or1(vlen(v));
    [v[0] / l, v[1] / l, v[2] / l]
}
fn safe_sqrt(x: f64) -> f64 {
    jmax(0.0, x).sqrt()
}
fn cos_sub_clamped(sa: f64, ca: f64, sb: f64, cb: f64) -> f64 {
    if ca > cb { 1.0 } else { ca * cb + sa * sb }
}
fn sin_sub_clamped(sa: f64, ca: f64, sb: f64, cb: f64) -> f64 {
    if ca > cb { 0.0 } else { sa * cb - ca * sb }
}

/// A bounded light: bounds, power, orientation cone (axis, cos θo .. cos θe) and whether it is two-sided.
#[derive(Debug, Clone, PartialEq)]
pub struct LightItem {
    pub bmin: [f64; 3],
    pub bmax: [f64; 3],
    pub power: f64,
    pub axis: [f64; 3],
    pub cos_o: f64,
    pub cos_e: f64,
    pub two_sided: bool,
}

/// One node in the 16-float layout: 12 floats rounded to f32, then the child/light index and flags (bit 0 leaf, bit 1 two-sided).
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub lo: [f32; 3],
    pub power: f32,
    pub hi: [f32; 3],
    pub cos_o: f32,
    pub axis: [f32; 3],
    pub cos_e: f32,
    pub child: u32,
    pub flags: u32,
}
impl Default for Node {
    fn default() -> Node {
        Node { lo: [0.0; 3], power: 0.0, hi: [0.0; 3], cos_o: 0.0, axis: [0.0; 3], cos_e: 0.0, child: 0, flags: 0 }
    }
}
impl Node {
    /// The 12 float words as stored (f32 → f64).
    pub fn floats(&self) -> [f64; 12] {
        [
            self.lo[0] as f64,
            self.lo[1] as f64,
            self.lo[2] as f64,
            self.power as f64,
            self.hi[0] as f64,
            self.hi[1] as f64,
            self.hi[2] as f64,
            self.cos_o as f64,
            self.axis[0] as f64,
            self.axis[1] as f64,
            self.axis[2] as f64,
            self.cos_e as f64,
        ]
    }
}

/// The light tree: nodes, each light's path bits and depth, its leaf node and the node count.
#[derive(Debug, Clone, PartialEq)]
pub struct LightTree {
    pub nodes: Vec<Node>,
    pub bits: Vec<u32>,
    pub depth: Vec<u8>,
    pub leaf_of: Vec<i32>,
    pub count: usize,
}

/// The cone holding both cones (axis a, cos θa) and (b, cos θb) — pbrt-v4 DirectionCone Union.
fn cone_union(a: [f64; 3], cos_a: f64, b: [f64; 3], cos_b: f64) -> ([f64; 3], f64) {
    if cos_a <= -1.0 || cos_b <= -1.0 {
        return (a, -1.0);
    }
    let ta = jmin(1.0, jmax(-1.0, cos_a)).jacos();
    let tb = jmin(1.0, jmax(-1.0, cos_b)).jacos();
    let td = jmin(1.0, jmax(-1.0, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])).jacos();
    if jmin(td + tb, PI) <= ta {
        return (a, cos_a);
    }
    if jmin(td + ta, PI) <= tb {
        return (b, cos_b);
    }
    let to = (ta + td + tb) / 2.0;
    if to >= PI {
        return (a, -1.0);
    }
    let tr = to - ta;
    let mut wr = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    if vlen(wr) < 1e-9 {
        return (a, -1.0);
    }
    wr = vnorm(wr);
    // rotate a by tr around wr (Rodrigues)
    let c = tr.jcos();
    let s = tr.jsin();
    let d = wr[0] * a[0] + wr[1] * a[1] + wr[2] * a[2];
    let x = [wr[1] * a[2] - wr[2] * a[1], wr[2] * a[0] - wr[0] * a[2], wr[0] * a[1] - wr[1] * a[0]];
    let mut w = [0.0f64; 3];
    for k in 0..3 {
        w[k] = a[k] * c + x[k] * s + wr[k] * d * (1.0 - c);
    }
    (vnorm(w), to.jcos())
}

/// Build the balanced deterministic tree: split the lights at the median of the longest axis of their centres.
pub fn build_light_tree(items: &[LightItem]) -> Result<LightTree, &'static str> {
    let n = items.len();
    let cap = (2 * n).saturating_sub(1).max(1);
    let mut nodes = vec![Node::default(); cap];
    let mut bits = vec![0u32; n];
    let mut depth = vec![0u8; n];
    let mut leaf_of = vec![-1i32; n];
    if n == 0 {
        return Ok(LightTree { nodes: Vec::new(), bits, depth, leaf_of, count: 0 });
    }
    let mut idx: Vec<usize> = (0..n).collect();
    let mut count = 1usize;
    let cen: Vec<[f64; 3]> = items
        .iter()
        .map(|it| [(it.bmin[0] + it.bmax[0]) / 2.0, (it.bmin[1] + it.bmax[1]) / 2.0, (it.bmin[2] + it.bmax[2]) / 2.0])
        .collect();
    // iterative build: [node, first, end, path bits, depth]
    let mut stack: Vec<(usize, usize, usize, u32, usize)> = vec![(0, 0, n, 0, 0)];
    while let Some((ni, first, end, path, d)) = stack.pop() {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut power = 0.0f64;
        let mut axis: Option<[f64; 3]> = None;
        let mut cos_o = 1.0f64;
        let mut cos_e = -1.0f64;
        let mut two = false;
        for j in first..end {
            let it = &items[idx[j]];
            for k in 0..3 {
                lo[k] = jmin(lo[k], it.bmin[k]);
                hi[k] = jmax(hi[k], it.bmax[k]);
            }
            power += it.power;
            match axis {
                None => {
                    axis = Some(vnorm(it.axis));
                    cos_o = it.cos_o;
                }
                Some(ax) => {
                    let (na, nc) = cone_union(ax, cos_o, vnorm(it.axis), it.cos_o);
                    axis = Some(na);
                    cos_o = nc;
                }
            }
            cos_e = jmax(cos_e, -1.0);
            cos_e = if j == first { it.cos_e } else { jmin(cos_e, it.cos_e) };
            two = two || it.two_sided;
        }
        let axis = axis.unwrap_or([0.0, 0.0, 1.0]);
        nodes[ni] = Node {
            lo: [lo[0] as f32, lo[1] as f32, lo[2] as f32],
            power: power as f32,
            hi: [hi[0] as f32, hi[1] as f32, hi[2] as f32],
            cos_o: cos_o as f32,
            axis: [axis[0] as f32, axis[1] as f32, axis[2] as f32],
            cos_e: cos_e as f32,
            child: 0,
            flags: if two { 2 } else { 0 },
        };
        if end - first == 1 {
            nodes[ni].child = idx[first] as u32;
            nodes[ni].flags |= 1;
            bits[idx[first]] = path;
            depth[idx[first]] = d as u8;
            leaf_of[idx[first]] = ni as i32;
            continue;
        }
        // split at the median of the longest axis of the centres
        let mut cl = [f64::INFINITY; 3];
        let mut ch = [f64::NEG_INFINITY; 3];
        for j in first..end {
            for k in 0..3 {
                cl[k] = jmin(cl[k], cen[idx[j]][k]);
                ch[k] = jmax(ch[k], cen[idx[j]][k]);
            }
        }
        let ex = [ch[0] - cl[0], ch[1] - cl[1], ch[2] - cl[2]];
        let ax = if ex[0] >= ex[1] && ex[0] >= ex[2] {
            0
        } else if ex[1] >= ex[2] {
            1
        } else {
            2
        };
        let mut part: Vec<usize> = idx[first..end].to_vec();
        part.sort_by(|&a, &b| {
            let o = cen[a][ax] - cen[b][ax];
            if o < 0.0 {
                std::cmp::Ordering::Less
            } else if o > 0.0 {
                std::cmp::Ordering::Greater
            } else {
                a.cmp(&b)
            }
        });
        for j in first..end {
            idx[j] = part[j - first];
        }
        let mid = (first + end) >> 1;
        let left = count;
        count += 2;
        nodes[ni].child = left as u32;
        if d >= 31 {
            return Err("light tree too deep");
        }
        stack.push((left + 1, mid, end, path | (1u32 << d), d + 1));
        stack.push((left, first, mid, path, d + 1));
    }
    nodes.truncate(count);
    Ok(LightTree { nodes, bits, depth, leaf_of, count })
}

/// pbrt-v4 LightBounds::Importance at point p with surface normal n (None: a point in a medium).
pub fn importance(nodes: &[Node], ni: usize, p: [f64; 3], n: Option<[f64; 3]>) -> f64 {
    let node = &nodes[ni];
    let power = node.power as f64;
    if !(power > 0.0) {
        return 0.0;
    }
    let (lo0, lo1, lo2) = (node.lo[0] as f64, node.lo[1] as f64, node.lo[2] as f64);
    let (hi0, hi1, hi2) = (node.hi[0] as f64, node.hi[1] as f64, node.hi[2] as f64);
    let pcx = (lo0 + hi0) / 2.0;
    let pcy = (lo1 + hi1) / 2.0;
    let pcz = (lo2 + hi2) / 2.0;
    let diag = hypot3(hi0 - lo0, hi1 - lo1, hi2 - lo2);
    let mut dx = p[0] - pcx;
    let mut dy = p[1] - pcy;
    let mut dz = p[2] - pcz;
    let d2c = dx * dx + dy * dy + dz * dz;
    let d2 = jmax(d2c, diag / 2.0);
    let l = or1(d2c.sqrt());
    dx /= l;
    dy /= l;
    dz /= l;
    let two = (node.flags & 2) != 0;
    let mut cos_w = node.axis[0] as f64 * dx + node.axis[1] as f64 * dy + node.axis[2] as f64 * dz;
    if two {
        cos_w = cos_w.abs();
    }
    let sin_w = safe_sqrt(1.0 - cos_w * cos_w);
    // the angle the box subtends from p (its bounding sphere); inside it: every direction
    let inside = p[0] >= lo0 && p[0] <= hi0 && p[1] >= lo1 && p[1] <= hi1 && p[2] >= lo2 && p[2] <= hi2;
    let r2 = (diag / 2.0) * (diag / 2.0);
    let cos_b = if inside || d2c <= r2 { -1.0 } else { safe_sqrt(1.0 - r2 / d2c) };
    let sin_b = safe_sqrt(1.0 - cos_b * cos_b);
    let cos_o = node.cos_o as f64;
    let sin_o = safe_sqrt(1.0 - cos_o * cos_o);
    let cos_e = node.cos_e as f64;
    let cos_x = cos_sub_clamped(sin_w, cos_w, sin_o, cos_o);
    let sin_x = sin_sub_clamped(sin_w, cos_w, sin_o, cos_o);
    let cos_p = cos_sub_clamped(sin_x, cos_x, sin_b, cos_b);
    if cos_p <= cos_e {
        return 0.0;
    }
    let mut imp = (power * cos_p) / d2;
    if let Some(nn) = n {
        let cos_i = (dx * nn[0] + dy * nn[1] + dz * nn[2]).abs();
        let sin_i = safe_sqrt(1.0 - cos_i * cos_i);
        imp *= cos_sub_clamped(sin_i, cos_i, sin_b, cos_b);
    }
    jmax(0.0, imp)
}

/// Walk down the tree with u: the light and its pdf, or None.
pub fn pick(tree: &LightTree, p: [f64; 3], n: Option<[f64; 3]>, u_in: f64) -> Option<(usize, f64)> {
    if tree.count == 0 {
        return None;
    }
    let nodes = &tree.nodes;
    let mut ni = 0usize;
    let mut pdf = 1.0f64;
    let mut u = u_in;
    if !(importance(nodes, 0, p, n) > 0.0) {
        return None;
    }
    loop {
        let node = &nodes[ni];
        if node.flags & 1 != 0 {
            return Some((node.child as usize, pdf));
        }
        let c = node.child as usize;
        let il = importance(nodes, c, p, n);
        let ir = importance(nodes, c + 1, p, n);
        if !(il + ir > 0.0) {
            return None;
        }
        let pl = il / (il + ir);
        if u < pl {
            u = u / pl;
            ni = c;
            pdf *= pl;
        } else {
            u = (u - pl) / (1.0 - pl);
            ni = c + 1;
            pdf *= 1.0 - pl;
        }
        u = jmin(u, 0.99999994);
    }
}

/// The probability pick gives a light (0 when the light is unknown or the tree has no light at p).
pub fn pdf_of(tree: &LightTree, light: usize, p: [f64; 3], n: Option<[f64; 3]>) -> f64 {
    if tree.count == 0 {
        return 0.0;
    }
    // an out-of-range light: JS reads undefined, passes the `< 0` test, loops zero times and returns 1
    if let Some(lf) = tree.leaf_of.get(light) {
        if *lf < 0 {
            return 0.0;
        }
    }
    let nodes = &tree.nodes;
    if !(importance(nodes, 0, p, n) > 0.0) {
        return 0.0;
    }
    let mut ni = 0usize;
    let mut pdf = 1.0f64;
    let (bits, d) = match (tree.bits.get(light), tree.depth.get(light)) {
        (Some(b), Some(d)) => (*b, *d as usize),
        _ => return 1.0,
    };
    for k in 0..d {
        let c = nodes[ni].child as usize;
        let il = importance(nodes, c, p, n);
        let ir = importance(nodes, c + 1, p, n);
        if !(il + ir > 0.0) {
            return 0.0;
        }
        let right = (bits >> k) & 1;
        pdf *= if right != 0 { ir / (il + ir) } else { il / (il + ir) };
        ni = c + right as usize;
    }
    pdf
}
