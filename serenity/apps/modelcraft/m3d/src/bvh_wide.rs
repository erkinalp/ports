//! compute/bvh-wide.js — compressed 4-wide BVH nodes (0.7 CU.4), the layout the GPU and CPU kernels traverse
//! (RENDER-SPEC § 6.3 v2). Ported from `modelcraft-v0.14.0/app/compute/bvh-wide.js`: WORDS, toWide (collapse a
//! canonical binary tree, quantized child boxes), childInfo, decodeChild, refitWide and traverseWide (generic
//! closest-hit traversal of one wide tree with a leaf callback).

use crate::bvh_core::{Tree, f32down, f32up};
use crate::js::{max, min};

pub const WORDS: usize = 16;

fn fr(x: f64) -> f64 {
    (x as f32) as f64
}
fn popcount4(x: u32) -> u32 {
    let x = x & 15;
    (x & 1) + ((x >> 1) & 1) + ((x >> 2) & 1) + ((x >> 3) & 1)
}

/// Quantize the child boxes of one node into its words. `node_box` holds the node's exact f32 box.
fn quantize(words: &mut [u32], base: usize, node_box: &[f64], nb0: usize, kid_kind: &[u8], kid_boxes: &[f64]) {
    let ox = node_box[nb0];
    let oy = node_box[nb0 + 1];
    let oz = node_box[nb0 + 2];
    let mut ebits: u32 = 0;
    let (mut l0, mut l1, mut l2, mut h0, mut h1, mut h2) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    let mut inner_mask: u32 = 0;
    let mut s = [0.0f64; 3];
    let o = [ox, oy, oz];
    for ax in 0..3 {
        let ext = node_box[nb0 + 3 + ax] - node_box[nb0 + ax];
        let mut e = if ext > 0.0 { (ext / 255.0).log2().ceil() as i32 } else { -126 };
        if e < -126 {
            e = -126;
        }
        if e > 127 {
            e = 127;
        }
        while e < 127 && 255.0 * 2f64.powi(e) < ext {
            e += 1;
        }
        s[ax] = 2f64.powi(e);
        ebits |= (((e + 127) & 255) as u32) << (8 * ax);
    }
    words[base] = (ox as f32).to_bits();
    words[base + 1] = (oy as f32).to_bits();
    words[base + 2] = (oz as f32).to_bits();
    for i in 0..4 {
        let kind = kid_kind[i];
        if kind == 0 {
            continue;
        }
        if kind == 1 {
            inner_mask |= 1 << i;
        }
        let kb = i * 6;
        for ax in 0..3 {
            let oo = o[ax];
            let ss = s[ax];
            let mut ql = ((kid_boxes[kb + ax] - oo) / ss).floor() as i32;
            let mut qh = ((kid_boxes[kb + 3 + ax] - oo) / ss).ceil() as i32;
            ql = if ql < 0 {
                0
            } else if ql > 255 {
                255
            } else {
                ql
            };
            qh = if qh < 0 {
                0
            } else if qh > 255 {
                255
            } else {
                qh
            };
            while ql > 0 && fr(oo + ql as f64 * ss) > kid_boxes[kb + ax] {
                ql -= 1;
            }
            while qh < 255 && fr(oo + qh as f64 * ss) < kid_boxes[kb + 3 + ax] {
                qh += 1;
            }
            let sh = 8 * i;
            if ax == 0 {
                l0 |= (ql as u32) << sh;
                h0 |= (qh as u32) << sh;
            } else if ax == 1 {
                l1 |= (ql as u32) << sh;
                h1 |= (qh as u32) << sh;
            } else {
                l2 |= (ql as u32) << sh;
                h2 |= (qh as u32) << sh;
            }
        }
    }
    words[base + 3] = ebits | ((inner_mask & 15) << 24);
    words[base + 8] = l0;
    words[base + 9] = l1;
    words[base + 10] = l2;
    words[base + 11] = h0;
    words[base + 12] = h1;
    words[base + 13] = h2;
}

/// A wide BVH: raw u32 node words (f32 bits share the same words), the node boxes used by refit, the slot order.
#[derive(Debug, Clone, PartialEq)]
pub struct Wide {
    pub count: usize,
    pub words: Vec<u32>,
    pub order: Vec<u32>,
    pub boxes: Vec<f32>,
    pub node_offset: usize,
    pub prim_offset: usize,
}
impl Wide {
    fn f_at(&self, i: usize) -> f64 {
        f32::from_bits(self.words[i]) as f64
    }
}

/// Collapse a canonical binary tree into wide nodes (`{nodeOffset, primOffset}` make childBase/primBase absolute).
pub fn to_wide(tree: &Tree, node_offset: usize, prim_offset: usize) -> Result<Wide, String> {
    let max_nodes = tree.count.max(1);
    let mut words = vec![0u32; max_nodes * WORDS];
    let mut boxes = vec![0.0f32; max_nodes * 6];
    let mut order = vec![0u32; tree.order.len()];
    let mut ar = vec![0.0f64; tree.count];
    for i in 0..tree.count {
        let dx = tree.bmax[i * 3] as f64 - tree.bmin[i * 3] as f64;
        let dy = tree.bmax[i * 3 + 1] as f64 - tree.bmin[i * 3 + 1] as f64;
        let dz = tree.bmax[i * 3 + 2] as f64 - tree.bmin[i * 3 + 2] as f64;
        ar[i] = dx * dy + dy * dz + dz * dx;
    }
    let mut queue = vec![0usize; max_nodes];
    let mut qn = 1usize;
    let mut count = 1usize;
    let mut cursor = 0usize;
    queue[0] = 0;
    let mut kids = [0i32; 4];
    let mut kind = [0u8; 4];
    let mut kb = [0.0f64; 24];
    let mut nb = [0.0f64; 6];
    let mut w = 0usize;
    while w < qn {
        let bn = queue[w];
        let base = w * WORDS;
        let nk: usize;
        if tree.n == 0 {
            nk = 0;
        } else if tree.b[bn] != 0 {
            kids[0] = bn as i32;
            nk = 1;
        } else {
            kids[0] = tree.a[bn] as i32;
            kids[1] = tree.a[bn] as i32 + 1;
            let mut nk2 = 2usize;
            while nk2 < 4 {
                let mut pick = -1i32;
                let mut best = -1.0f64;
                for i in 0..nk2 {
                    if tree.b[kids[i] as usize] == 0 && ar[kids[i] as usize] > best {
                        best = ar[kids[i] as usize];
                        pick = i as i32;
                    }
                }
                if pick < 0 {
                    break;
                }
                let c = kids[pick as usize] as usize;
                let mut i = nk2;
                while i > pick as usize + 1 {
                    kids[i] = kids[i - 1];
                    i -= 1;
                }
                kids[pick as usize] = tree.a[c] as i32;
                kids[pick as usize + 1] = tree.a[c] as i32 + 1;
                nk2 += 1;
            }
            nk = nk2;
        }
        for k in 0..3 {
            nb[k] = tree.bmin[bn * 3 + k] as f64;
            nb[3 + k] = tree.bmax[bn * 3 + k] as f64;
        }
        for k in 0..6 {
            boxes[w * 6 + k] = nb[k] as f32;
        }
        let child_base = count;
        let prim_base = cursor;
        let mut counts: u32 = 0;
        for i in 0..4 {
            kind[i] = 0;
            if i >= nk {
                continue;
            }
            let c = kids[i] as usize;
            for k in 0..3 {
                kb[i * 6 + k] = tree.bmin[c * 3 + k] as f64;
                kb[i * 6 + 3 + k] = tree.bmax[c * 3 + k] as f64;
            }
            if tree.b[c] == 0 {
                kind[i] = 1;
                queue[qn] = c;
                qn += 1;
                count += 1;
            } else {
                if tree.b[c] > 255 {
                    return Err("bvh: leaf larger than 255 primitives".to_string());
                }
                for s in tree.a[c] as usize..tree.a[c] as usize + tree.b[c] as usize {
                    order[cursor] = tree.order[s];
                    cursor += 1;
                }
                counts |= tree.b[c] << (8 * i);
                kind[i] = if tree.b[c] != 0 { 2 } else { 0 };
            }
        }
        words[base + 4] = child_base.wrapping_add(node_offset) as u32;
        words[base + 5] = prim_base.wrapping_add(prim_offset) as u32;
        words[base + 6] = counts;
        quantize(&mut words, base, &nb, 0, &kind, &kb);
        w += 1;
    }
    words.truncate(count * WORDS);
    boxes.truncate(count * 6);
    Ok(Wide { count, words, order, boxes, node_offset, prim_offset })
}

/// Child i of a node: inner node index or leaf (first slot, count), or None for an empty slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Child {
    Inner(usize),
    Leaf { first: usize, count: usize },
}
/// `childInfo(words, node, i)`.
pub fn child_info(words: &[u32], node: usize, i: usize) -> Option<Child> {
    let base = node * WORDS;
    let mask = words[base + 3] >> 24;
    if mask & (1 << i) != 0 {
        return Some(Child::Inner((words[base + 4].wrapping_add(popcount4(mask & ((1 << i) - 1)))) as usize));
    }
    let counts = words[base + 6];
    let c = (counts >> (8 * i)) & 255;
    if c == 0 {
        return None;
    }
    let mut first = words[base + 5];
    for j in 0..i {
        if mask & (1 << j) == 0 {
            first = first.wrapping_add((counts >> (8 * j)) & 255);
        }
    }
    Some(Child::Leaf { first: first as usize, count: c as usize })
}

/// The decoded box of child i, as the kernels compute it (f32), or None for an empty slot.
pub fn decode_child(words: &[u32], node: usize, i: usize) -> Option<[f64; 6]> {
    let base = node * WORDS;
    let mask = words[base + 3] >> 24;
    let c = (words[base + 6] >> (8 * i)) & 255;
    if mask & (1 << i) == 0 && c == 0 {
        return None;
    }
    let e = words[base + 3];
    let mut out = [0.0f64; 6];
    for ax in 0..3 {
        let s = 2f64.powi((((e >> (8 * ax)) & 255) as i32) - 127);
        let o = f32::from_bits(words[base + ax]) as f64;
        out[ax] = fr(o + (((words[base + 8 + ax] >> (8 * i)) & 255) as f64) * s);
        out[3 + ax] = fr(o + (((words[base + 11 + ax] >> (8 * i)) & 255) as f64) * s);
    }
    Some(out)
}

/// New primitive boxes (same topology): each node's exact box recomputed bottom up, then re-quantized.
pub fn refit_wide(w: &mut Wide, prim_boxes: &[f64]) {
    let mut kind = [0u8; 4];
    let mut kb = [0.0f64; 24];
    let count = w.count;
    for node in (0..count).rev() {
        let base = node * WORDS;
        let mask = w.words[base + 3] >> 24;
        let counts = w.words[base + 6];
        let mut ci = w.words[base + 4] as usize - w.node_offset;
        let mut slot = w.words[base + 5] as usize - w.prim_offset;
        let mut nb = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for i in 0..4 {
            kind[i] = 0;
            let bx;
            if mask & (1 << i) != 0 {
                let mut b = [0.0f64; 6];
                for k in 0..6 {
                    b[k] = w.boxes[ci * 6 + k] as f64;
                }
                ci += 1;
                kind[i] = 1;
                bx = b;
            } else {
                let c = (counts >> (8 * i)) & 255;
                if c == 0 {
                    continue;
                }
                let mut b = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
                for s in slot..slot + c as usize {
                    let p = w.order[s] as usize * 6;
                    for k in 0..3 {
                        let lo = prim_boxes.get(p + k).copied().unwrap_or(f64::NAN);
                        let hi = prim_boxes.get(p + 3 + k).copied().unwrap_or(f64::NAN);
                        if lo < b[k] {
                            b[k] = lo;
                        }
                        if hi > b[3 + k] {
                            b[3 + k] = hi;
                        }
                    }
                }
                for k in 0..3 {
                    b[k] = f32down(b[k]) as f64;
                    b[3 + k] = f32up(b[3 + k]) as f64;
                }
                slot += c as usize;
                kind[i] = 2;
                bx = b;
            }
            kb[i * 6..i * 6 + 6].copy_from_slice(&bx);
            for k in 0..3 {
                if bx[k] < nb[k] {
                    nb[k] = bx[k];
                }
                if bx[3 + k] > nb[3 + k] {
                    nb[3 + k] = bx[3 + k];
                }
            }
        }
        if nb[0] == f64::INFINITY {
            nb = [0.0; 6];
        }
        for k in 0..6 {
            w.boxes[node * 6 + k] = nb[k] as f32;
        }
        quantize(&mut w.words, base, &nb, 0, &kind, &kb);
    }
}

fn safe_inv(x: f64) -> f64 {
    if x == 0.0 { 1e30 } else { 1.0 / x }
}

/// A traversal ray.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ray {
    pub ox: f64,
    pub oy: f64,
    pub oz: f64,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub inst: i64,
}

/// A traversal stack (`newStack()`).
#[derive(Debug, Clone, Default)]
pub struct Stack {
    pub s: Vec<u32>,
    pub t: Vec<f64>,
}
/// `newStack`.
pub fn new_stack() -> Stack {
    Stack { s: Vec::with_capacity(256), t: Vec::with_capacity(256) }
}

/// Generic closest-hit traversal of one wide tree, from node `root`. `leaf_hit(firstSlot, count, ray, tmax)` returns
/// the nearest hit among those slots (< tmax) or infinity; it records what it hit. Returns the nearest t.
pub fn traverse_wide<F: FnMut(usize, usize, &Ray, f64) -> f64>(
    words: &[u32],
    root: usize,
    ray: &Ray,
    tmax: f64,
    leaf_hit: &mut F,
    any: bool,
    stack: &mut Stack,
) -> f64 {
    let (ox, oy, oz) = (ray.ox, ray.oy, ray.oz);
    let (dx, dy, dz) = (ray.dx, ray.dy, ray.dz);
    let (ix, iy, iz) = (safe_inv(dx), safe_inv(dy), safe_inv(dz));
    let mut best = tmax;
    stack.s.clear();
    stack.t.clear();
    stack.s.push(root as u32);
    stack.t.push(0.0);
    let mut ct = [0.0f64; 4];
    let mut ck = [0u32; 4];
    while let Some(node) = stack.s.pop() {
        let tval = stack.t.pop().unwrap();
        if tval > best {
            continue;
        }
        let node = node as usize;
        let base = node * WORDS;
        let e = words[base + 3];
        let mask = e >> 24;
        let counts = words[base + 6];
        let sx = 2f64.powi((e & 255) as i32 - 127);
        let sy = 2f64.powi(((e >> 8) & 255) as i32 - 127);
        let sz = 2f64.powi(((e >> 16) & 255) as i32 - 127);
        let nx = f32::from_bits(words[base]) as f64;
        let ny = f32::from_bits(words[base + 1]) as f64;
        let nz = f32::from_bits(words[base + 2]) as f64;
        let mut ci = words[base + 4];
        let mut slot = words[base + 5];
        let mut nk = 0usize;
        for i in 0..4 {
            let sh = 8 * i;
            let inner = (mask >> i) & 1;
            let c = (counts >> sh) & 255;
            if inner == 0 && c == 0 {
                continue;
            }
            let x0 = fr(nx + (((words[base + 8] >> sh) & 255) as f64) * sx);
            let x1 = fr(nx + (((words[base + 11] >> sh) & 255) as f64) * sx);
            let y0 = fr(ny + (((words[base + 9] >> sh) & 255) as f64) * sy);
            let y1 = fr(ny + (((words[base + 12] >> sh) & 255) as f64) * sy);
            let z0 = fr(nz + (((words[base + 10] >> sh) & 255) as f64) * sz);
            let z1 = fr(nz + (((words[base + 13] >> sh) & 255) as f64) * sz);
            let mut a0 = (x0 - ox) * ix;
            let mut a1 = (x1 - ox) * ix;
            let mut lo = if a0 < a1 { a0 } else { a1 };
            let mut hi = if a0 < a1 { a1 } else { a0 };
            a0 = (y0 - oy) * iy;
            a1 = (y1 - oy) * iy;
            lo = max(lo, if a0 < a1 { a0 } else { a1 });
            hi = min(hi, if a0 < a1 { a1 } else { a0 });
            a0 = (z0 - oz) * iz;
            a1 = (z1 - oz) * iz;
            lo = max(lo, if a0 < a1 { a0 } else { a1 });
            hi = min(hi, if a0 < a1 { a1 } else { a0 });
            hi *= 1.0 + 4e-7;
            let hit = lo <= hi && hi >= 0.0 && lo <= best;
            if inner != 0 {
                if hit {
                    ct[nk] = max(lo, 0.0);
                    ck[nk] = ci;
                    nk += 1;
                }
                ci = ci.wrapping_add(1);
            } else {
                if hit {
                    let t = leaf_hit(slot as usize, c as usize, ray, best);
                    if t < best {
                        best = t;
                        if any {
                            return best;
                        }
                    }
                }
                slot = slot.wrapping_add(c);
            }
        }
        for i in 1..nk {
            let t = ct[i];
            let k = ck[i];
            let mut j = i as i32 - 1;
            while j >= 0 && ct[j as usize] < t {
                ct[j as usize + 1] = ct[j as usize];
                ck[j as usize + 1] = ck[j as usize];
                j -= 1;
            }
            ct[(j + 1) as usize] = t;
            ck[(j + 1) as usize] = k;
        }
        for i in 0..nk {
            stack.s.push(ck[i]);
            stack.t.push(ct[i]);
        }
    }
    best
}

/// The decodable child box helper used by tests (`decodeChild(words, node, i)`).
pub fn decode_child_from_wide(w: &Wide, node: usize, i: usize) -> Option<[f64; 6]> {
    decode_child(&w.words, node, i)
}
/// The float view helper for tests: the f32 at word index `i` of a wide buffer.
pub fn word_f(w: &Wide, i: usize) -> f64 {
    w.f_at(i)
}
