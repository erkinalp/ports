//! bvh.js — a bounding-box tree over items with boxes (picking, snapping, collisions). Ported from
//! `modelcraft-v0.14.0/app/bvh.js`: BoxTree {box, ray, walk, min/max}, boxesOf and the median select.

const LEAF: usize = 6;

pub struct BoxTree {
    pub n: usize,
    boxes: Vec<f64>,
    idx: Vec<u32>,
    nb: Vec<f64>,
    kid: Vec<i32>,
    count: usize,
    pub min: Option<[f64; 3]>,
    pub max: Option<[f64; 3]>,
}

impl BoxTree {
    /// `new BoxTree(boxes)`: 6 numbers per item (min x y z, max x y z).
    pub fn new(boxes: &[f64]) -> BoxTree {
        let n = boxes.len() / 6;
        let mut idx: Vec<u32> = (0..n as u32).collect();
        let mut cen = vec![0.0; n * 3];
        for i in 0..n {
            for k in 0..3 {
                cen[i * 3 + k] = (boxes[i * 6 + k] + boxes[i * 6 + 3 + k]) / 2.0;
            }
        }
        let cap = (1usize).max((2 * n).div_ceil(LEAF) + 2);
        let mut t = BoxTree {
            n,
            boxes: boxes.to_vec(),
            idx: Vec::new(),
            nb: vec![0.0; cap * 6],
            kid: vec![0; cap * 2],
            count: 0,
            min: None,
            max: None,
        };
        t.idx = std::mem::take(&mut idx);
        if n > 0 {
            t.build(0, n, &cen);
        } else {
            t.node();
        }
        if n > 0 {
            t.min = Some([t.nb[0], t.nb[1], t.nb[2]]);
            t.max = Some([t.nb[3], t.nb[4], t.nb[5]]);
        }
        t
    }
    fn node(&mut self) -> usize {
        if self.count * 6 >= self.nb.len() {
            let mut nb = vec![0.0; self.nb.len() * 2];
            nb[..self.nb.len()].copy_from_slice(&self.nb);
            self.nb = nb;
            let mut kid = vec![0i32; self.kid.len() * 2];
            kid[..self.kid.len()].copy_from_slice(&self.kid);
            self.kid = kid;
        }
        let id = self.count;
        self.count += 1;
        id
    }
    fn build(&mut self, lo: usize, hi: usize, cen: &[f64]) -> usize {
        let id = self.node();
        let b = &self.boxes;
        let idx = &self.idx;
        let (mut x0, mut y0, mut z0, mut x1, mut y1, mut z1) =
            (f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for k in lo..hi {
            let o = idx[k] as usize * 6;
            if b[o] < x0 {
                x0 = b[o];
            }
            if b[o + 1] < y0 {
                y0 = b[o + 1];
            }
            if b[o + 2] < z0 {
                z0 = b[o + 2];
            }
            if b[o + 3] > x1 {
                x1 = b[o + 3];
            }
            if b[o + 4] > y1 {
                y1 = b[o + 4];
            }
            if b[o + 5] > z1 {
                z1 = b[o + 5];
            }
        }
        let nbo = id * 6;
        self.nb[nbo] = x0;
        self.nb[nbo + 1] = y0;
        self.nb[nbo + 2] = z0;
        self.nb[nbo + 3] = x1;
        self.nb[nbo + 4] = y1;
        self.nb[nbo + 5] = z1;
        if hi - lo <= LEAF {
            self.kid[id * 2] = -(lo as i32) - 1;
            self.kid[id * 2 + 1] = (hi - lo) as i32;
            return id;
        }
        let (mut c0, mut c1) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for k in lo..hi {
            for a in 0..3 {
                let v = cen[self.idx[k] as usize * 3 + a];
                if v < c0[a] {
                    c0[a] = v;
                }
                if v > c1[a] {
                    c1[a] = v;
                }
            }
        }
        let ax = if c1[0] - c0[0] >= c1[1] - c0[1] && c1[0] - c0[0] >= c1[2] - c0[2] {
            0
        } else if c1[1] - c0[1] >= c1[2] - c0[2] {
            1
        } else {
            2
        };
        let mid = (lo + hi) >> 1;
        select(&mut self.idx, cen, ax, lo, hi - 1, mid);
        let l = self.build(lo, mid, cen);
        let r = self.build(mid, hi, cen);
        self.kid[id * 2] = l as i32;
        self.kid[id * 2 + 1] = r as i32;
        id
    }
    /// `walk(test, cb)`: cb(i) for items whose box passes test(lo, hi); cb returning true stops the walk.
    pub fn walk<F: FnMut([f64; 3], [f64; 3]) -> bool, G: FnMut(u32) -> bool>(&self, mut test: F, mut cb: G) -> bool {
        if self.n == 0 {
            return false;
        }
        let mut stack = vec![0usize];
        while let Some(id) = stack.pop() {
            let o = id * 6;
            let lo = [self.nb[o], self.nb[o + 1], self.nb[o + 2]];
            let hi = [self.nb[o + 3], self.nb[o + 4], self.nb[o + 5]];
            if !test(lo, hi) {
                continue;
            }
            let a = self.kid[id * 2];
            let c = self.kid[id * 2 + 1];
            if a < 0 {
                let s = (-1 - a) as usize;
                for k in s..s + c as usize {
                    let i = self.idx[k];
                    let q = i as usize * 6;
                    let lo = [self.boxes[q], self.boxes[q + 1], self.boxes[q + 2]];
                    let hi = [self.boxes[q + 3], self.boxes[q + 4], self.boxes[q + 5]];
                    if test(lo, hi) && cb(i) {
                        return true;
                    }
                }
            } else {
                stack.push(c as usize);
                stack.push(a as usize);
            }
        }
        false
    }
    /// The tree's own arrays, for a caller that traverses it itself (print-geom's `rayNearest`/`nearestDist`):
    /// `(nodes, kids, order)` — node boxes (6 numbers each), inner `[left, right]` / leaf `[-1 - start, count]`,
    /// item indices.
    pub fn arrays(&self) -> (&[f64], &[i32], &[u32]) {
        (&self.nb, &self.kid, &self.idx)
    }

    /// `box(min, max, cb)`: cb(i) for items whose box touches [min, max].
    pub fn box_query<G: FnMut(u32) -> bool>(&self, min: [f64; 3], max: [f64; 3], cb: G) -> bool {
        self.walk(
            |lo, hi| lo[0] <= max[0] && hi[0] >= min[0] && lo[1] <= max[1] && hi[1] >= min[1] && lo[2] <= max[2] && hi[2] >= min[2],
            cb,
        )
    }
    /// `ray(o, d, cb, tmax)`: cb(i) for items whose box the ray passes through (0 ≤ t ≤ tmax).
    pub fn ray<G: FnMut(u32) -> bool>(&self, o: [f64; 3], d: [f64; 3], tmax: f64, cb: G) -> bool {
        let ix = 1.0 / d[0];
        let iy = 1.0 / d[1];
        let iz = 1.0 / d[2];
        self.walk(
            |lo, hi| {
                let mut t0 = 0.0_f64;
                let mut t1 = tmax;
                for a in 0..3 {
                    let inv = if a == 0 {
                        ix
                    } else if a == 1 {
                        iy
                    } else {
                        iz
                    };
                    let mut n = (lo[a] - o[a]) * inv;
                    let mut f = (hi[a] - o[a]) * inv;
                    if n.is_nan() || f.is_nan() {
                        if o[a] < lo[a] || o[a] > hi[a] {
                            return false;
                        }
                        continue;
                    }
                    if n > f {
                        std::mem::swap(&mut n, &mut f);
                    }
                    if n > t0 {
                        t0 = n;
                    }
                    if f < t1 {
                        t1 = f;
                    }
                    if t0 > t1 {
                        return false;
                    }
                }
                true
            },
            cb,
        )
    }
}

fn select(idx: &mut [u32], cen: &[f64], ax: usize, mut lo: usize, mut hi: usize, k: usize) {
    while hi > lo {
        let pv = cen[idx[(lo + hi) >> 1] as usize * 3 + ax];
        let mut i = lo;
        let mut j = hi;
        loop {
            while cen[idx[i] as usize * 3 + ax] < pv {
                i += 1;
            }
            while cen[idx[j] as usize * 3 + ax] > pv {
                j -= 1;
            }
            if i <= j {
                idx.swap(i, j);
                i += 1;
                if j == 0 {
                    break;
                }
                j -= 1;
            }
            if i > j {
                break;
            }
        }
        if k <= j {
            hi = j;
        } else if k >= i {
            lo = i;
        } else {
            return;
        }
    }
}

/// `boxesOf(n, pts, pad)`: 6 numbers per item from each item's list of points.
pub fn boxes_of<F: Fn(usize) -> Vec<[f64; 3]>>(n: usize, pts: F, pad: f64) -> Vec<f64> {
    let mut b = vec![0.0; n * 6];
    for i in 0..n {
        let (mut x0, mut y0, mut z0, mut x1, mut y1, mut z1) =
            (f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in pts(i) {
            if p[0] < x0 {
                x0 = p[0];
            }
            if p[1] < y0 {
                y0 = p[1];
            }
            if p[2] < z0 {
                z0 = p[2];
            }
            if p[0] > x1 {
                x1 = p[0];
            }
            if p[1] > y1 {
                y1 = p[1];
            }
            if p[2] > z1 {
                z1 = p[2];
            }
        }
        let o = i * 6;
        b[o] = x0 - pad;
        b[o + 1] = y0 - pad;
        b[o + 2] = z0 - pad;
        b[o + 3] = x1 + pad;
        b[o + 4] = y1 + pad;
        b[o + 5] = z1 + pad;
    }
    b
}
