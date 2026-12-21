//! compute/bvh-core.js — the binary BVH (0.7 CU.4): binned SAH build over primitive boxes, a canonical node order,
//! refit, and traversal (closest hit / any hit against triangles). DOM-free, import-free. Ported from
//! `modelcraft-v0.14.0/app/compute/bvh-core.js`: DEFERRED, f32down/f32up (outward f32 rounding), triBoxes, buildTree
//! (opts maxLeaf, bins, deferAbove, axes), canonical, refit, packV1, intersectTri (Möller–Trumbore, double-sided),
//! closestHit, anyHit and sahCost.

use crate::js::{max, min, or};

pub const DEFERRED: u32 = 0xffffffff;

fn fround(x: f64) -> f32 {
    x as f32
}
/// `f32down(x)`: x rounded to f32, then stepped one ulp toward −∞ when rounding went up (boxes as f32 still contain the
/// f64 geometry).
pub fn f32down(x: f64) -> f32 {
    let f = fround(x);
    if f as f64 <= x || !x.is_finite() {
        return f;
    }
    if f == 0.0 {
        return f32::from_bits(0x80000001); // -1.401298464324817e-45
    }
    let bits = if f > 0.0 { f.to_bits() - 1 } else { f.to_bits() + 1 };
    f32::from_bits(bits)
}
/// `f32up(x)`: x rounded to f32, then stepped one ulp toward +∞ when rounding went down.
pub fn f32up(x: f64) -> f32 {
    let f = fround(x);
    if f as f64 >= x || !x.is_finite() {
        return f;
    }
    if f == 0.0 {
        return f32::from_bits(0x00000001); // 1.401298464324817e-45
    }
    let bits = if f > 0.0 { f.to_bits() + 1 } else { f.to_bits() - 1 };
    f32::from_bits(bits)
}

/// Boxes of RENDER-SPEC § 6.2 triangle records (12 floats per triangle: v0.xyz, mat, e1.xyz, 0, e2.xyz, 0).
pub fn tri_boxes(tris: &[f32], n: Option<usize>) -> Vec<f64> {
    let n = n.unwrap_or(tris.len() / 12);
    let mut out = vec![0.0f64; n * 6];
    for i in 0..n {
        let k = i * 12;
        let (x0, y0, z0) = (tris[k] as f64, tris[k + 1] as f64, tris[k + 2] as f64);
        let (x1, y1, z1) = (x0 + tris[k + 4] as f64, y0 + tris[k + 5] as f64, z0 + tris[k + 6] as f64);
        let (x2, y2, z2) = (x0 + tris[k + 8] as f64, y0 + tris[k + 9] as f64, z0 + tris[k + 10] as f64);
        let o = i * 6;
        out[o] = min(x0, min(x1, x2));
        out[o + 1] = min(y0, min(y1, y2));
        out[o + 2] = min(z0, min(z1, z2));
        out[o + 3] = max(x0, max(x1, x2));
        out[o + 4] = max(y0, max(y1, y2));
        out[o + 5] = max(z0, max(z1, z2));
    }
    out
}

fn area(dx: f64, dy: f64, dz: f64) -> f64 {
    if dx < 0.0 || dy < 0.0 || dz < 0.0 { 0.0 } else { dx * dy + dy * dz + dz * dx }
}

/// A binary BVH: nodes `count`, per-node f32 bounds, children/first+count, per-node deferred counts, the slot order.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    pub count: usize,
    pub bmin: Vec<f32>,
    pub bmax: Vec<f32>,
    pub a: Vec<u32>,
    pub b: Vec<u32>,
    pub order: Vec<u32>,
    pub n: usize,
    pub deferred: Vec<u32>,
    pub dcount: Vec<u32>,
}

/// Build options (`{maxLeaf, bins, deferAbove, axes}`): `axes_longest` is `axes === 'longest'` (the default).
#[derive(Debug, Clone, Copy)]
pub struct BuildOpts {
    pub max_leaf: f64,
    pub bins: f64,
    pub defer_above: f64,
    pub axes_longest: bool,
}
impl Default for BuildOpts {
    fn default() -> BuildOpts {
        BuildOpts { max_leaf: 4.0, bins: 12.0, defer_above: 0.0, axes_longest: true }
    }
}

fn scan(d: &[f64], first: usize, cnt: usize, out: &mut [f64; 12]) {
    out[0] = f64::INFINITY;
    out[1] = f64::INFINITY;
    out[2] = f64::INFINITY;
    out[6] = f64::INFINITY;
    out[7] = f64::INFINITY;
    out[8] = f64::INFINITY;
    out[3] = f64::NEG_INFINITY;
    out[4] = f64::NEG_INFINITY;
    out[5] = f64::NEG_INFINITY;
    out[9] = f64::NEG_INFINITY;
    out[10] = f64::NEG_INFINITY;
    out[11] = f64::NEG_INFINITY;
    for s in first..first + cnt {
        let dd = s * 9;
        for k in 0..3 {
            if d[dd + k] < out[k] {
                out[k] = d[dd + k];
            }
            if d[dd + 3 + k] > out[3 + k] {
                out[3 + k] = d[dd + 3 + k];
            }
            if d[dd + 6 + k] < out[6 + k] {
                out[6 + k] = d[dd + 6 + k];
            }
            if d[dd + 6 + k] > out[9 + k] {
                out[9 + k] = d[dd + 6 + k];
            }
        }
    }
}

fn set_box(bmin: &mut [f32], bmax: &mut [f32], node: usize, bx: &[f64; 12], cnt: usize) {
    let k = node * 3;
    if cnt == 0 {
        for q in 0..3 {
            bmin[k + q] = 0.0;
            bmax[k + q] = 0.0;
        }
        return;
    }
    for q in 0..3 {
        bmin[k + q] = f32down(bx[q]);
        bmax[k + q] = f32up(bx[3 + q]);
    }
}

/// Build a binary BVH (iterative, typed arrays; SAH bins on the centroid bounds).
pub fn build_tree(boxes: &[f64], opts: BuildOpts) -> Tree {
    let n = boxes.len() / 6;
    let leaf_max = max(1.0, opts.max_leaf.floor());
    let big_b = max(2.0, min(64.0, opts.bins.floor())) as usize;
    let cap = (2 * n).max(1);
    let mut bmin = vec![0.0f32; cap * 3];
    let mut bmax = vec![0.0f32; cap * 3];
    let mut a = vec![0u32; cap];
    let mut b = vec![0u32; cap];
    let mut dcount = vec![0u32; cap];
    let mut order: Vec<u32> = (0..n as u32).collect();
    let mut d = vec![0.0f64; n * 9];
    for i in 0..n {
        let o = i * 6;
        let dd = i * 9;
        for k in 0..6 {
            d[dd + k] = boxes[o + k];
        }
        for k in 0..3 {
            d[dd + 6 + k] = (boxes[o + k] + boxes[o + 3 + k]) * 0.5;
        }
    }
    let mut bin_count = vec![0u32; 3 * big_b];
    let mut bin_box = vec![0.0f64; 3 * big_b * 12];
    let mut right_area = vec![0.0f64; big_b];
    let mut right_count = vec![0u32; big_b];
    let mut deferred: Vec<u32> = Vec::new();
    let mut ustack: Vec<(usize, usize, usize)> = Vec::new();
    let mut fstack: Vec<[f64; 12]> = Vec::new();
    let push =
        |ustack: &mut Vec<(usize, usize, usize)>, fstack: &mut Vec<[f64; 12]>, node: usize, first: usize, cnt: usize, bx: &[f64; 12]| {
            ustack.push((node, first, cnt));
            fstack.push(*bx);
        };
    let mut cur = [0.0f64; 12];
    let mut lbox = [0.0f64; 12];
    let mut rbox = [0.0f64; 12];
    let mut count = 1usize;
    if n == 0 {
        set_box(&mut bmin, &mut bmax, 0, &cur, 0);
        a[0] = 0;
        b[0] = 0;
        return Tree {
            count,
            bmin: bmin[..count * 3].to_vec(),
            bmax: bmax[..count * 3].to_vec(),
            a: a[..count].to_vec(),
            b: b[..count].to_vec(),
            order,
            n,
            deferred,
            dcount: dcount[..count].to_vec(),
        };
    }
    scan(&d, 0, n, &mut cur);
    push(&mut ustack, &mut fstack, 0, 0, n, &cur);
    while let Some((node, first, cnt)) = ustack.pop() {
        let bx = fstack.pop().unwrap();
        cur = bx;
        set_box(&mut bmin, &mut bmax, node, &cur, cnt);
        if (cnt as f64) <= leaf_max {
            a[node] = first as u32;
            b[node] = cnt as u32;
            continue;
        }
        if (cnt as f64) <= opts.defer_above {
            a[node] = first as u32;
            b[node] = DEFERRED;
            dcount[node] = cnt as u32;
            deferred.push(node as u32);
            continue;
        }
        let (lx, ly, lz) = (cur[6], cur[7], cur[8]);
        let (ex, ey, ez) = (cur[9] - lx, cur[10] - ly, cur[11] - lz);
        let mut kx = if ex > 0.0 { big_b as f64 / ex } else { 0.0 };
        let mut ky = if ey > 0.0 { big_b as f64 / ey } else { 0.0 };
        let mut kz = if ez > 0.0 { big_b as f64 / ez } else { 0.0 };
        let all = [kx, ky, kz];
        if opts.axes_longest {
            let big = if ex >= ey && ex >= ez {
                0
            } else if ey >= ez {
                1
            } else {
                2
            };
            if big != 0 {
                kx = 0.0;
            }
            if big != 1 {
                ky = 0.0;
            }
            if big != 2 {
                kz = 0.0;
            }
        }
        let mut best_axis = -1i32;
        let mut best_bin = -1i32;
        let mut best_cost = f64::INFINITY;
        let end = first + cnt;
        for attempt in 0..2 {
            for c in bin_count.iter_mut() {
                *c = 0;
            }
            let mut i = 0usize;
            while i < bin_box.len() {
                bin_box[i] = f64::INFINITY;
                bin_box[i + 1] = f64::INFINITY;
                bin_box[i + 2] = f64::INFINITY;
                bin_box[i + 3] = f64::NEG_INFINITY;
                bin_box[i + 4] = f64::NEG_INFINITY;
                bin_box[i + 5] = f64::NEG_INFINITY;
                i += 6;
            }
            for s in first..end {
                let dd = s * 9;
                let (x0, y0, z0) = (d[dd], d[dd + 1], d[dd + 2]);
                let (x1, y1, z1) = (d[dd + 3], d[dd + 4], d[dd + 5]);
                let (cx, cy, cz) = (d[dd + 6], d[dd + 7], d[dd + 8]);
                for ax in 0..3usize {
                    let k = if ax == 0 {
                        kx
                    } else if ax == 1 {
                        ky
                    } else {
                        kz
                    };
                    if k == 0.0 {
                        continue;
                    }
                    let val = if ax == 0 {
                        cx - lx
                    } else if ax == 1 {
                        cy - ly
                    } else {
                        cz - lz
                    };
                    let mut bi = (val * k) as i32;
                    if bi >= big_b as i32 {
                        bi = big_b as i32 - 1;
                    } else if bi < 0 {
                        bi = 0;
                    }
                    let j = ax * big_b + bi as usize;
                    let bo = j * 12;
                    bin_count[j] += 1;
                    if x0 < bin_box[bo] {
                        bin_box[bo] = x0;
                    }
                    if y0 < bin_box[bo + 1] {
                        bin_box[bo + 1] = y0;
                    }
                    if z0 < bin_box[bo + 2] {
                        bin_box[bo + 2] = z0;
                    }
                    if x1 > bin_box[bo + 3] {
                        bin_box[bo + 3] = x1;
                    }
                    if y1 > bin_box[bo + 4] {
                        bin_box[bo + 4] = y1;
                    }
                    if z1 > bin_box[bo + 5] {
                        bin_box[bo + 5] = z1;
                    }
                    if cx < bin_box[bo + 6] {
                        bin_box[bo + 6] = cx;
                    }
                    if cx > bin_box[bo + 9] {
                        bin_box[bo + 9] = cx;
                    }
                    if cy < bin_box[bo + 7] {
                        bin_box[bo + 7] = cy;
                    }
                    if cy > bin_box[bo + 10] {
                        bin_box[bo + 10] = cy;
                    }
                    if cz < bin_box[bo + 8] {
                        bin_box[bo + 8] = cz;
                    }
                    if cz > bin_box[bo + 11] {
                        bin_box[bo + 11] = cz;
                    }
                }
            }
            for ax in 0..3usize {
                if (if ax == 0 {
                    kx
                } else if ax == 1 {
                    ky
                } else {
                    kz
                }) == 0.0
                {
                    continue;
                }
                let (mut x0, mut y0, mut z0) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
                let (mut x1, mut y1, mut z1) = (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
                let mut c = 0u32;
                let mut i = big_b;
                while i > 1 {
                    i -= 1;
                    let j = ax * big_b + i;
                    let bo = j * 12;
                    if bin_count[j] != 0 {
                        c += bin_count[j];
                        if bin_box[bo] < x0 {
                            x0 = bin_box[bo];
                        }
                        if bin_box[bo + 1] < y0 {
                            y0 = bin_box[bo + 1];
                        }
                        if bin_box[bo + 2] < z0 {
                            z0 = bin_box[bo + 2];
                        }
                        if bin_box[bo + 3] > x1 {
                            x1 = bin_box[bo + 3];
                        }
                        if bin_box[bo + 4] > y1 {
                            y1 = bin_box[bo + 4];
                        }
                        if bin_box[bo + 5] > z1 {
                            z1 = bin_box[bo + 5];
                        }
                    }
                    right_count[i] = c;
                    right_area[i] = if c != 0 { area(x1 - x0, y1 - y0, z1 - z0) } else { 0.0 };
                }
                x0 = f64::INFINITY;
                y0 = f64::INFINITY;
                z0 = f64::INFINITY;
                x1 = f64::NEG_INFINITY;
                y1 = f64::NEG_INFINITY;
                z1 = f64::NEG_INFINITY;
                c = 0;
                for i in 0..big_b - 1 {
                    let j = ax * big_b + i;
                    let bo = j * 12;
                    if bin_count[j] != 0 {
                        c += bin_count[j];
                        if bin_box[bo] < x0 {
                            x0 = bin_box[bo];
                        }
                        if bin_box[bo + 1] < y0 {
                            y0 = bin_box[bo + 1];
                        }
                        if bin_box[bo + 2] < z0 {
                            z0 = bin_box[bo + 2];
                        }
                        if bin_box[bo + 3] > x1 {
                            x1 = bin_box[bo + 3];
                        }
                        if bin_box[bo + 4] > y1 {
                            y1 = bin_box[bo + 4];
                        }
                        if bin_box[bo + 5] > z1 {
                            z1 = bin_box[bo + 5];
                        }
                    }
                    let rc = right_count[i + 1];
                    if c == 0 || rc == 0 {
                        continue;
                    }
                    let cost = c as f64 * area(x1 - x0, y1 - y0, z1 - z0) + rc as f64 * right_area[i + 1];
                    if cost < best_cost {
                        best_cost = cost;
                        best_axis = ax as i32;
                        best_bin = i as i32;
                    }
                }
            }
            if best_axis >= 0 || !opts.axes_longest || attempt != 0 {
                break;
            }
            let was = [kx, ky, kz];
            kx = if was[0] != 0.0 { 0.0 } else { all[0] };
            ky = if was[1] != 0.0 { 0.0 } else { all[1] };
            kz = if was[2] != 0.0 { 0.0 } else { all[2] };
            if kx == 0.0 && ky == 0.0 && kz == 0.0 {
                break;
            }
        }
        let mid;
        if best_axis < 0 {
            mid = first + (cnt >> 1);
            scan(&d, first, mid - first, &mut lbox);
            scan(&d, mid, end - mid, &mut rbox);
        } else {
            for arr in [&mut lbox, &mut rbox] {
                arr[0] = f64::INFINITY;
                arr[1] = f64::INFINITY;
                arr[2] = f64::INFINITY;
                arr[6] = f64::INFINITY;
                arr[7] = f64::INFINITY;
                arr[8] = f64::INFINITY;
                arr[3] = f64::NEG_INFINITY;
                arr[4] = f64::NEG_INFINITY;
                arr[5] = f64::NEG_INFINITY;
                arr[9] = f64::NEG_INFINITY;
                arr[10] = f64::NEG_INFINITY;
                arr[11] = f64::NEG_INFINITY;
            }
            for i in 0..big_b {
                let j = best_axis as usize * big_b + i;
                if bin_count[j] == 0 {
                    continue;
                }
                let target = if i as i32 <= best_bin { &mut lbox } else { &mut rbox };
                let bo = j * 12;
                for k in 0..3 {
                    if bin_box[bo + k] < target[k] {
                        target[k] = bin_box[bo + k];
                    }
                    if bin_box[bo + 3 + k] > target[3 + k] {
                        target[3 + k] = bin_box[bo + 3 + k];
                    }
                    if bin_box[bo + 6 + k] < target[6 + k] {
                        target[6 + k] = bin_box[bo + 6 + k];
                    }
                    if bin_box[bo + 9 + k] > target[9 + k] {
                        target[9 + k] = bin_box[bo + 9 + k];
                    }
                }
            }
            let lo = if best_axis == 0 {
                lx
            } else if best_axis == 1 {
                ly
            } else {
                lz
            };
            let k = if best_axis == 0 {
                kx
            } else if best_axis == 1 {
                ky
            } else {
                kz
            };
            let off = 6 + best_axis as usize;
            let mut i = first;
            let mut j = end as i64 - 1;
            while (i as i64) <= j {
                let mut bi = ((d[i * 9 + off] - lo) * k) as i32;
                if bi >= big_b as i32 {
                    bi = big_b as i32 - 1;
                } else if bi < 0 {
                    bi = 0;
                }
                if bi <= best_bin {
                    i += 1;
                    continue;
                }
                let jj = j as usize;
                order.swap(i, jj);
                let di = i * 9;
                let dj = jj * 9;
                for q in 0..9 {
                    let v = d[di + q];
                    d[di + q] = d[dj + q];
                    d[dj + q] = v;
                }
                j -= 1;
            }
            mid = i;
        }
        let left = count;
        count += 2;
        a[node] = left as u32;
        b[node] = 0;
        push(&mut ustack, &mut fstack, left + 1, mid, end - mid, &rbox);
        push(&mut ustack, &mut fstack, left, first, mid - first, &lbox);
    }
    Tree {
        count,
        bmin: bmin[..count * 3].to_vec(),
        bmax: bmax[..count * 3].to_vec(),
        a: a[..count].to_vec(),
        b: b[..count].to_vec(),
        order,
        n,
        deferred,
        dcount: dcount[..count].to_vec(),
    }
}

/// Renumber depth first with children in pairs: the same topology gives the same arrays, however it was built.
pub fn canonical(tree: &Tree) -> Tree {
    if tree.n == 0 {
        let mut t = tree.clone();
        t.deferred.clear();
        return t;
    }
    let count = tree.count;
    let mut nb0 = vec![0.0f32; count * 3];
    let mut nb1 = vec![0.0f32; count * 3];
    let mut na = vec![0u32; count];
    let mut nbb = vec![0u32; count];
    let mut stack: Vec<(u32, u32)> = Vec::new();
    let mut next = 1u32;
    stack.push((0, 0));
    while let Some((old, nw)) = stack.pop() {
        let old = old as usize;
        let nw = nw as usize;
        nb0[nw * 3..nw * 3 + 3].copy_from_slice(&tree.bmin[old * 3..old * 3 + 3]);
        nb1[nw * 3..nw * 3 + 3].copy_from_slice(&tree.bmax[old * 3..old * 3 + 3]);
        if tree.b[old] != 0 {
            na[nw] = tree.a[old];
            nbb[nw] = tree.b[old];
            continue;
        }
        let l = next;
        next += 2;
        na[nw] = l;
        nbb[nw] = 0;
        stack.push((tree.a[old] + 1, l + 1));
        stack.push((tree.a[old], l));
    }
    Tree {
        count,
        bmin: nb0,
        bmax: nb1,
        a: na,
        b: nbb,
        order: tree.order.clone(),
        n: tree.n,
        deferred: Vec::new(),
        dcount: vec![0u32; count],
    }
}

/// New primitive boxes, same tree: every node box recomputed bottom up (children have higher indices).
pub fn refit(tree: &mut Tree, boxes: &[f64]) {
    let count = tree.count;
    if tree.n == 0 {
        return;
    }
    for node in (0..count).rev() {
        let k = node * 3;
        let (mut x0, mut y0, mut z0) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let (mut x1, mut y1, mut z1) = (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        if tree.b[node] != 0 {
            for s in tree.a[node] as usize..tree.a[node] as usize + tree.b[node] as usize {
                let o = tree.order[s] as usize * 6;
                if boxes[o] < x0 {
                    x0 = boxes[o];
                }
                if boxes[o + 1] < y0 {
                    y0 = boxes[o + 1];
                }
                if boxes[o + 2] < z0 {
                    z0 = boxes[o + 2];
                }
                if boxes[o + 3] > x1 {
                    x1 = boxes[o + 3];
                }
                if boxes[o + 4] > y1 {
                    y1 = boxes[o + 4];
                }
                if boxes[o + 5] > z1 {
                    z1 = boxes[o + 5];
                }
            }
            tree.bmin[k] = f32down(x0);
            tree.bmin[k + 1] = f32down(y0);
            tree.bmin[k + 2] = f32down(z0);
            tree.bmax[k] = f32up(x1);
            tree.bmax[k + 1] = f32up(y1);
            tree.bmax[k + 2] = f32up(z1);
        } else {
            let l = tree.a[node] as usize * 3;
            let r = (tree.a[node] as usize + 1) * 3;
            for i in 0..3 {
                tree.bmin[k + i] = min(tree.bmin[l + i] as f64, tree.bmin[r + i] as f64) as f32;
                tree.bmax[k + i] = max(tree.bmax[l + i] as f64, tree.bmax[r + i] as f64) as f32;
            }
        }
    }
}

/// RENDER-SPEC § 6.3 v1: 8 words per node, (bmin.xyz, a), (bmax.xyz, b) — as raw u32 words.
pub fn pack_v1(tree: &Tree) -> (Vec<u32>, Vec<u32>) {
    let mut nodes = vec![0u32; tree.count * 8];
    for i in 0..tree.count {
        let o = i * 8;
        let k = i * 3;
        for q in 0..3 {
            nodes[o + q] = tree.bmin[k + q].to_bits();
            nodes[o + 4 + q] = tree.bmax[k + q].to_bits();
        }
        nodes[o + 3] = tree.a[i];
        nodes[o + 7] = tree.b[i];
    }
    (nodes, tree.order.clone())
}

/// A triangle intersection result.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TriHit {
    pub t: f64,
    pub u: f64,
    pub v: f64,
}

/// Möller–Trumbore, double-sided; tris are RENDER-SPEC § 6.2 records (in original triangle order).
#[allow(clippy::too_many_arguments)]
pub fn intersect_tri(
    tris: &[f32],
    i: usize,
    ox: f64,
    oy: f64,
    oz: f64,
    dx: f64,
    dy: f64,
    dz: f64,
    tmin: f64,
    tmax: f64,
    out: Option<&mut TriHit>,
) -> bool {
    if i * 12 + 11 >= tris.len() {
        return false;
    }
    let k = i * 12;
    let e1x = tris[k + 4] as f64;
    let e1y = tris[k + 5] as f64;
    let e1z = tris[k + 6] as f64;
    let e2x = tris[k + 8] as f64;
    let e2y = tris[k + 9] as f64;
    let e2z = tris[k + 10] as f64;
    let px = dy * e2z - dz * e2y;
    let py = dz * e2x - dx * e2z;
    let pz = dx * e2y - dy * e2x;
    let det = e1x * px + e1y * py + e1z * pz;
    if det > -1e-12 && det < 1e-12 {
        return false;
    }
    let inv = 1.0 / det;
    let sx = ox - tris[k] as f64;
    let sy = oy - tris[k + 1] as f64;
    let sz = oz - tris[k + 2] as f64;
    let u = (sx * px + sy * py + sz * pz) * inv;
    if u < 0.0 || u > 1.0 {
        return false;
    }
    let qx = sy * e1z - sz * e1y;
    let qy = sz * e1x - sx * e1z;
    let qz = sx * e1y - sy * e1x;
    let v = (dx * qx + dy * qy + dz * qz) * inv;
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let t = (e2x * qx + e2y * qy + e2z * qz) * inv;
    if !(t > tmin && t < tmax) {
        return false;
    }
    if let Some(o) = out {
        o.t = t;
        o.u = u;
        o.v = v;
    }
    true
}

fn safe_inv(x: f64) -> f64 {
    if x == 0.0 { 1e30 } else { 1.0 / x }
}
#[allow(clippy::too_many_arguments)]
fn slab(bmin: &[f32], bmax: &[f32], k: usize, ox: f64, oy: f64, oz: f64, ix: f64, iy: f64, iz: f64, tmax: f64) -> f64 {
    let t0 = (bmin[k] as f64 - ox) * ix;
    let t1 = (bmax[k] as f64 - ox) * ix;
    let mut lo = if t0 < t1 { t0 } else { t1 };
    let mut hi = if t0 < t1 { t1 } else { t0 };
    let t0 = (bmin[k + 1] as f64 - oy) * iy;
    let t1 = (bmax[k + 1] as f64 - oy) * iy;
    lo = max(lo, if t0 < t1 { t0 } else { t1 });
    hi = min(hi, if t0 < t1 { t1 } else { t0 });
    let t0 = (bmin[k + 2] as f64 - oz) * iz;
    let t1 = (bmax[k + 2] as f64 - oz) * iz;
    lo = max(lo, if t0 < t1 { t0 } else { t1 });
    hi = min(hi, if t0 < t1 { t1 } else { t0 });
    hi *= 1.0 + 4e-7;
    if lo <= hi && hi >= 0.0 && lo <= tmax { max(lo, 0.0) } else { f64::INFINITY }
}

/// A closest-hit result (`prim` the original triangle index).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub t: f64,
    pub prim: i64,
    pub u: f64,
    pub v: f64,
}
impl Default for Hit {
    fn default() -> Hit {
        Hit { t: 0.0, prim: -1, u: 0.0, v: 0.0 }
    }
}

/// Closest hit along o + t·d for 0 < t < tmax.
pub fn closest_hit(tree: &Tree, tris: &[f32], o: [f64; 3], d: [f64; 3], tmax: f64, out: &mut Hit) -> bool {
    if tree.n == 0 {
        return false;
    }
    let (ox, oy, oz) = (o[0], o[1], o[2]);
    let (dx, dy, dz) = (d[0], d[1], d[2]);
    let (ix, iy, iz) = (safe_inv(dx), safe_inv(dy), safe_inv(dz));
    let mut best = tmax;
    let mut hit_prim = -1i64;
    let mut hu = 0.0;
    let mut hv = 0.0;
    if slab(&tree.bmin, &tree.bmax, 0, ox, oy, oz, ix, iy, iz, best) == f64::INFINITY {
        return false;
    }
    let mut stack: Vec<u32> = vec![0];
    let mut tmp = TriHit::default();
    while let Some(node) = stack.pop() {
        let node = node as usize;
        if tree.b[node] != 0 {
            for s in tree.a[node] as usize..tree.a[node] as usize + tree.b[node] as usize {
                let p = tree.order[s] as usize;
                if intersect_tri(tris, p, ox, oy, oz, dx, dy, dz, 0.0, best, Some(&mut tmp)) {
                    best = tmp.t;
                    hit_prim = p as i64;
                    hu = tmp.u;
                    hv = tmp.v;
                }
            }
            continue;
        }
        let l = tree.a[node] as usize;
        let r = l + 1;
        let tl = slab(&tree.bmin, &tree.bmax, l * 3, ox, oy, oz, ix, iy, iz, best);
        let tr = slab(&tree.bmin, &tree.bmax, r * 3, ox, oy, oz, ix, iy, iz, best);
        if tl <= tr {
            if tr != f64::INFINITY {
                stack.push(r as u32);
            }
            if tl != f64::INFINITY {
                stack.push(l as u32);
            }
        } else {
            if tl != f64::INFINITY {
                stack.push(l as u32);
            }
            if tr != f64::INFINITY {
                stack.push(r as u32);
            }
        }
    }
    if hit_prim < 0 {
        return false;
    }
    out.t = best;
    out.prim = hit_prim;
    out.u = hu;
    out.v = hv;
    true
}

/// True when anything is hit with 0 < t < tmax (shadow rays).
pub fn any_hit(tree: &Tree, tris: &[f32], o: [f64; 3], d: [f64; 3], tmax: f64) -> bool {
    if tree.n == 0 {
        return false;
    }
    let (ox, oy, oz) = (o[0], o[1], o[2]);
    let (dx, dy, dz) = (d[0], d[1], d[2]);
    let (ix, iy, iz) = (safe_inv(dx), safe_inv(dy), safe_inv(dz));
    if slab(&tree.bmin, &tree.bmax, 0, ox, oy, oz, ix, iy, iz, tmax) == f64::INFINITY {
        return false;
    }
    let mut stack: Vec<u32> = vec![0];
    while let Some(node) = stack.pop() {
        let node = node as usize;
        if tree.b[node] != 0 {
            for s in tree.a[node] as usize..tree.a[node] as usize + tree.b[node] as usize {
                if intersect_tri(tris, tree.order[s] as usize, ox, oy, oz, dx, dy, dz, 0.0, tmax, None) {
                    return true;
                }
            }
            continue;
        }
        let l = tree.a[node] as usize;
        if slab(&tree.bmin, &tree.bmax, (l + 1) * 3, ox, oy, oz, ix, iy, iz, tmax) != f64::INFINITY {
            stack.push((l + 1) as u32);
        }
        if slab(&tree.bmin, &tree.bmax, l * 3, ox, oy, oz, ix, iy, iz, tmax) != f64::INFINITY {
            stack.push(l as u32);
        }
    }
    false
}

/// SAH cost of a built tree (relative to the root's area).
pub fn sah_cost(tree: &Tree) -> f64 {
    let a = |i: usize| {
        area(
            tree.bmax[i * 3] as f64 - tree.bmin[i * 3] as f64,
            tree.bmax[i * 3 + 1] as f64 - tree.bmin[i * 3 + 1] as f64,
            tree.bmax[i * 3 + 2] as f64 - tree.bmin[i * 3 + 2] as f64,
        )
    };
    let root = or(a(0), 1.0);
    let mut c = 0.0;
    for i in 0..tree.count {
        c += (if tree.b[i] == 0 { 1.0 } else { tree.b[i] as f64 }) * a(i) / root;
    }
    c
}
