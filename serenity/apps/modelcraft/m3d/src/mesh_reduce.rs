//! mesh-reduce.js (0.14 MW.149, the levels of detail of the Game engine set): fewer triangles that keep the shape by
//! edge collapse with quadric error metrics (Garland & Heckbert 1997). Ported from
//! `modelcraft-v0.14.0/app/mesh-reduce.js`: read/weld/normalise, quadrics, border/UV/paint planes, collapse candidates
//! (end, end, mid, least-error), the heap with version checks, face keeping (no flip > 90°, no flattening, no doubled
//! faces), UV transfer, and the SAMPLES=2000 deviation report.

const SAMPLES: usize = 2000;
const BORDER_WEIGHT: f64 = 1000.0;

fn dist2(p: &[f64], a: usize, b: usize) -> f64 {
    let (ax, ay, az) = (p[a * 3], p[a * 3 + 1], p[a * 3 + 2]);
    let (bx, by, bz) = (p[b * 3], p[b * 3 + 1], p[b * 3 + 2]);
    (ax - bx).powi(2) + (ay - by).powi(2) + (az - bz).powi(2)
}

fn normal_at(ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64, cx: f64, cy: f64, cz: f64) -> [f64; 3] {
    let (ux, uy, uz) = (bx - ax, by - ay, bz - az);
    let (vx, vy, vz) = (cx - ax, cy - ay, cz - az);
    [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx]
}

fn add_plane(q: &mut [f64], v: usize, nx: f64, ny: f64, nz: f64, d: f64, w: f64) {
    let o = v * 10;
    q[o] += w * nx * nx;
    q[o + 1] += w * nx * ny;
    q[o + 2] += w * nx * nz;
    q[o + 3] += w * nx * d;
    q[o + 4] += w * ny * ny;
    q[o + 5] += w * ny * nz;
    q[o + 6] += w * ny * d;
    q[o + 7] += w * nz * nz;
    q[o + 8] += w * nz * d;
    q[o + 9] += w * d * d;
}

fn error_of(q: &[f64], x: f64, y: f64, z: f64) -> f64 {
    q[0] * x * x
        + 2.0 * q[1] * x * y
        + 2.0 * q[2] * x * z
        + 2.0 * q[3] * x
        + q[4] * y * y
        + 2.0 * q[5] * y * z
        + 2.0 * q[6] * y
        + q[7] * z * z
        + 2.0 * q[8] * z
        + q[9]
}

#[derive(Clone, Debug)]
struct Entry {
    key: f64,
    a: usize,
    b: usize,
    va: i64,
    vb: i64,
    k: usize,
}
fn less(x: &Entry, y: &Entry) -> bool {
    x.key < y.key || (x.key == y.key && (x.a < y.a || (x.a == y.a && x.b < y.b)))
}
struct Heap {
    h: Vec<Entry>,
}
impl Heap {
    fn new() -> Heap {
        Heap { h: Vec::new() }
    }
    fn size(&self) -> usize {
        self.h.len()
    }
    fn push(&mut self, e: Entry) {
        let h = &mut self.h;
        let mut i = h.len();
        h.push(e.clone());
        while i > 0 {
            let p = (i - 1) >> 1;
            if !less(&e, &h[p]) {
                break;
            }
            h[i] = h[p].clone();
            i = p;
        }
        h[i] = e;
    }
    fn pop(&mut self) -> Option<Entry> {
        let h = &mut self.h;
        if h.is_empty() {
            return None;
        }
        let top = h[0].clone();
        let last = h.pop()?;
        if !h.is_empty() {
            let mut i = 0usize;
            loop {
                let mut c = 2 * i + 1;
                if c >= h.len() {
                    break;
                }
                if c + 1 < h.len() && less(&h[c + 1], &h[c]) {
                    c += 1;
                }
                if !less(&h[c], &last) {
                    break;
                }
                h[i] = h[c].clone();
                i = c;
            }
            h[i] = last;
        }
        Some(top)
    }
}

#[derive(Clone)]
pub struct ReduceInput<'a> {
    pub positions: &'a [f64],
    pub indices: &'a [u32],
    pub paints: Option<&'a [String]>,
    pub uvs: Option<&'a [f64]>,
}

struct Read {
    p: Vec<f64>,
    orig: Vec<f64>,
    f: Vec<usize>,
    paint: Vec<Option<String>>,
    uv: Option<Vec<f64>>,
    centre: [f64; 3],
    diag: f64,
    nv: usize,
    nf: usize,
}

fn read(input: &ReduceInput) -> Option<Read> {
    let (positions, indices) = (input.positions, input.indices);
    if positions.is_empty() || indices.is_empty() || positions.len() % 3 != 0 || indices.len() % 3 != 0 {
        return None;
    }
    let n_in = positions.len() / 3;
    let (mut mn, mut mx) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for (i, &x) in positions.iter().enumerate() {
        if !x.is_finite() {
            return None;
        }
        let k = i % 3;
        if x < mn[k] {
            mn[k] = x;
        }
        if x > mx[k] {
            mx[k] = x;
        }
    }
    let diag = ((mx[0] - mn[0]).powi(2) + (mx[1] - mn[1]).powi(2) + (mx[2] - mn[2]).powi(2)).sqrt();
    if !(diag > 0.0) {
        return None;
    }
    if let Some(uv) = input.uvs {
        if uv.len() != indices.len() * 2 {
            return None;
        }
    }
    if let Some(pl) = input.paints {
        if pl.len() != indices.len() / 3 {
            return None;
        }
    }
    let centre = [(mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0, (mn[2] + mx[2]) / 2.0];
    let grid = diag * 1e-9;
    let mut key: std::collections::HashMap<(i64, i64, i64), u32> = std::collections::HashMap::new();
    let mut orig: Vec<f64> = Vec::new();
    let mut to: Vec<usize> = vec![0; n_in];
    for i in 0..n_in {
        let (x, y, z) = (positions[i * 3], positions[i * 3 + 1], positions[i * 3 + 2]);
        let k = (((x - mn[0]) / grid).round() as i64, ((y - mn[1]) / grid).round() as i64, ((z - mn[2]) / grid).round() as i64);
        let v = match key.get(&k) {
            Some(&v) => v as usize,
            None => {
                let v = (orig.len() / 3) as u32;
                key.insert(k, v);
                orig.push(x);
                orig.push(y);
                orig.push(z);
                v as usize
            }
        };
        to[i] = v;
    }
    let mut f: Vec<usize> = Vec::new();
    let mut paint: Vec<Option<String>> = Vec::new();
    let mut uv: Option<Vec<f64>> = if input.uvs.is_some() { Some(Vec::new()) } else { None };
    for t in 0..indices.len() / 3 {
        let mut c = [0usize; 3];
        for k in 0..3 {
            let i = indices[t * 3 + k] as usize;
            if i >= n_in {
                return None;
            }
            c[k] = to[i];
        }
        if c[0] == c[1] || c[1] == c[2] || c[0] == c[2] {
            continue;
        }
        f.extend_from_slice(&c);
        paint.push(input.paints.map(|pl| pl[t].clone()));
        if let (Some(in_uv), Some(uvv)) = (input.uvs, uv.as_mut()) {
            for k in 0..6 {
                let x = in_uv.get(t * 6 + k).copied().unwrap_or(0.0);
                uvv.push(if x == 0.0 { 0.0 } else { x });
            }
        }
    }
    let mut p = vec![0.0; orig.len()];
    for i in 0..orig.len() {
        p[i] = (orig[i] - centre[i % 3]) / diag;
    }
    let nv = orig.len() / 3;
    let nf = f.len() / 3;
    Some(Read { p, orig, f, paint, uv, centre, diag, nv, nf })
}

struct Sim {
    p: Vec<f64>,
    f: Vec<usize>,
    uv: Option<Vec<f64>>,
    q: Vec<f64>,
    vf: Vec<Vec<usize>>,
    dead: Vec<bool>,
    moved: Vec<bool>,
    ver: Vec<i64>,
    gone: Vec<bool>,
    live: usize,
    heap: Heap,
}

#[derive(Clone, Copy)]
struct Place {
    key: f64,
    p: [f64; 3],
}

impl Sim {
    fn face_normal(&self, f: usize) -> Option<[f64; 3]> {
        let a = self.f[f * 3] * 3;
        let b = self.f[f * 3 + 1] * 3;
        let c = self.f[f * 3 + 2] * 3;
        let n = normal_at(
            self.p[a],
            self.p[a + 1],
            self.p[a + 2],
            self.p[b],
            self.p[b + 1],
            self.p[b + 2],
            self.p[c],
            self.p[c + 1],
            self.p[c + 2],
        );
        if n[0] == 0.0 && n[1] == 0.0 && n[2] == 0.0 { None } else { Some(n) }
    }
    fn corner_of(&self, f: usize, v: usize) -> Option<usize> {
        for k in 0..3 {
            if self.f[f * 3 + k] == v {
                return Some(k);
            }
        }
        None
    }
    fn uv_at(&self, f: usize, v: usize) -> Option<[f64; 2]> {
        let c = self.corner_of(f, v)?;
        let o = (f * 3 + c) * 2;
        let uv = self.uv.as_ref()?;
        Some([uv.get(o).copied().unwrap_or(0.0), uv.get(o + 1).copied().unwrap_or(0.0)])
    }
    fn same_uv(x: [f64; 2], y: [f64; 2]) -> bool {
        (x[0] - y[0]).abs() < 1e-9 && (x[1] - y[1]).abs() < 1e-9
    }
    fn places(&self, a: usize, b: usize) -> Vec<Place> {
        let mut q = [0.0_f64; 10];
        for i in 0..10 {
            q[i] = self.q[a * 10 + i] + self.q[b * 10 + i];
        }
        let av = [self.p[a * 3], self.p[a * 3 + 1], self.p[a * 3 + 2]];
        let bv = [self.p[b * 3], self.p[b * 3 + 1], self.p[b * 3 + 2]];
        let mid = [(av[0] + bv[0]) / 2.0, (av[1] + bv[1]) / 2.0, (av[2] + bv[2]) / 2.0];
        let len2 = dist2(&self.p, a, b);
        let mut out: Vec<(f64, [f64; 3], i64)> = Vec::new();
        let add = |out: &mut Vec<(f64, [f64; 3], i64)>, p: [f64; 3], rank: i64| {
            out.push((error_of(&q, p[0], p[1], p[2]).max(0.0), p, rank));
        };
        add(&mut out, av, 0);
        add(&mut out, bv, 1);
        add(&mut out, mid, 2);
        let (a11, a12, a13, b1, a22, a23, b2, a33, b3) = (q[0], q[1], q[2], q[3], q[4], q[5], q[6], q[7], q[8]);
        let c11 = a22 * a33 - a23 * a23;
        let c12 = a13 * a23 - a12 * a33;
        let c13 = a12 * a23 - a13 * a22;
        let det = a11 * c11 + a12 * c12 + a13 * c13;
        let size = a11.abs().max(a22.abs()).max(a33.abs());
        if det.abs() > 1e-9 * size * size * size {
            let c22 = a11 * a33 - a13 * a13;
            let c23 = a12 * a13 - a11 * a23;
            let c33 = a11 * a22 - a12 * a12;
            let pt =
                [-(c11 * b1 + c12 * b2 + c13 * b3) / det, -(c12 * b1 + c22 * b2 + c23 * b3) / det, -(c13 * b1 + c23 * b2 + c33 * b3) / det];
            if (pt[0] - mid[0]).powi(2) + (pt[1] - mid[1]).powi(2) + (pt[2] - mid[2]).powi(2) <= 4.0 * len2 {
                add(&mut out, pt, 3);
            }
        }
        out.sort_by(
            |x, y| {
                if (x.0 - y.0).abs() <= 1e-18 { x.2.cmp(&y.2) } else { x.0.partial_cmp(&y.0).unwrap_or(core::cmp::Ordering::Equal) }
            },
        );
        out.into_iter().map(|(cost, p, _)| Place { key: cost + 1e-9 * len2 * len2, p }).collect()
    }
    fn push_edge(&mut self, a: usize, b: usize) {
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        let pl = self.places(lo, hi);
        let key = pl.first().map(|p| p.key).unwrap_or(f64::INFINITY);
        self.heap.push(Entry { key, a: lo, b: hi, va: self.ver[lo], vb: self.ver[hi], k: 0 });
    }
    fn around(&self, v: usize) -> std::collections::BTreeSet<usize> {
        let mut s = std::collections::BTreeSet::new();
        for &f in &self.vf[v] {
            for k in 0..3 {
                let w = self.f[f * 3 + k];
                if w != v {
                    s.insert(w);
                }
            }
        }
        s
    }
    fn is_open(&self, v: usize) -> bool {
        let mut count: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for &f in &self.vf[v] {
            for k in 0..3 {
                let w = self.f[f * 3 + k];
                if w != v {
                    *count.entry(w).or_insert(0) += 1;
                }
            }
        }
        count.values().any(|c| *c == 1)
    }
    fn joinable(&self, a: usize, b: usize) -> Option<Vec<usize>> {
        let shared: Vec<usize> = self.vf[a].iter().copied().filter(|&f| self.corner_of(f, b).is_some()).collect();
        if shared.is_empty() || shared.len() > 2 {
            return None;
        }
        let na = self.around(a);
        let nb = self.around(b);
        let common = na.iter().filter(|w| nb.contains(w)).count();
        if common != shared.len() {
            return None;
        }
        if shared.len() == 2 && self.is_open(a) && self.is_open(b) {
            return None;
        }
        let mut seen: std::collections::HashSet<(usize, usize, usize)> = std::collections::HashSet::new();
        for v in [a, b] {
            for &f in &self.vf[v] {
                if self.corner_of(f, a).is_some() && self.corner_of(f, b).is_some() {
                    continue;
                }
                let mut t = [self.f[f * 3], self.f[f * 3 + 1], self.f[f * 3 + 2]].map(|x| if x == b { a } else { x });
                t.sort_unstable();
                let key = (t[0], t[1], t[2]);
                if !seen.insert(key) {
                    return None;
                }
            }
        }
        Some(shared)
    }
    fn keeps_faces(&self, a: usize, b: usize, p: [f64; 3]) -> bool {
        for v in [a, b] {
            for &f in &self.vf[v] {
                if self.corner_of(f, a).is_some() && self.corner_of(f, b).is_some() {
                    continue;
                }
                let Some(o0) = self.face_normal(f) else { continue };
                let Some(c) = self.corner_of(f, v) else { continue };
                let ii = self.f[f * 3 + ((c + 1) % 3)] * 3;
                let jj = self.f[f * 3 + ((c + 2) % 3)] * 3;
                let o1 =
                    normal_at(p[0], p[1], p[2], self.p[ii], self.p[ii + 1], self.p[ii + 2], self.p[jj], self.p[jj + 1], self.p[jj + 2]);
                let was = o0[0] * o0[0] + o0[1] * o0[1] + o0[2] * o0[2];
                if !(was > 0.0) {
                    continue;
                }
                let is = o1[0] * o1[0] + o1[1] * o1[1] + o1[2] * o1[2];
                let edge2 = (self.p[ii] - p[0]).powi(2)
                    + (self.p[ii + 1] - p[1]).powi(2)
                    + (self.p[ii + 2] - p[2]).powi(2)
                    + (self.p[jj] - p[0]).powi(2)
                    + (self.p[jj + 1] - p[1]).powi(2)
                    + (self.p[jj + 2] - p[2]).powi(2)
                    + dist2(&self.p, ii / 3, jj / 3);
                if !(is > 1e-10 * edge2 * edge2) || !(o0[0] * o1[0] + o0[1] * o1[1] + o0[2] * o1[2] > 0.0) {
                    return false;
                }
            }
        }
        true
    }
    fn collapse(&mut self, a: usize, b: usize, p: [f64; 3], shared: &[usize]) {
        if self.uv.is_some() {
            let mut to_a: Vec<([f64; 2], [f64; 2])> = Vec::new();
            let mut to_b: Vec<([f64; 2], [f64; 2])> = Vec::new();
            for &f in shared {
                if let (Some(ua), Some(ub)) = (self.uv_at(f, a), self.uv_at(f, b)) {
                    to_a.push((ub, ua));
                    to_b.push((ua, ub));
                }
            }
            let da = (p[0] - self.p[a * 3]).powi(2) + (p[1] - self.p[a * 3 + 1]).powi(2) + (p[2] - self.p[a * 3 + 2]).powi(2);
            let db = (p[0] - self.p[b * 3]).powi(2) + (p[1] - self.p[b * 3 + 1]).powi(2) + (p[2] - self.p[b * 3 + 2]).powi(2);
            let (from, map) = if da <= db { (b, to_a) } else { (a, to_b) };
            let vf_from = self.vf[from].clone();
            for f in vf_from {
                if shared.contains(&f) {
                    continue;
                }
                if let Some(c) = self.corner_of(f, from) {
                    let o = (f * 3 + c) * 2;
                    let cur = {
                        let uv = self.uv.as_ref().unwrap();
                        [uv[o], uv[o + 1]]
                    };
                    if let Some((_, to)) = map.iter().find(|(x, _)| Sim::same_uv(*x, cur)) {
                        if let Some(uv) = self.uv.as_mut() {
                            uv[o] = to[0];
                            uv[o + 1] = to[1];
                        }
                    }
                }
            }
        }
        self.p[a * 3] = p[0];
        self.p[a * 3 + 1] = p[1];
        self.p[a * 3 + 2] = p[2];
        self.moved[a] = true;
        for i in 0..10 {
            self.q[a * 10 + i] += self.q[b * 10 + i];
        }
        for &f in shared {
            self.dead[f] = true;
            self.live = self.live.saturating_sub(1);
            for k in 0..3 {
                let v = self.f[f * 3 + k];
                if v != b
                    && let Some(at) = self.vf[v].iter().position(|&x| x == f)
                {
                    self.vf[v].remove(at);
                }
            }
        }
        let vf_b = self.vf[b].clone();
        for f in vf_b {
            if self.dead[f] {
                continue;
            }
            if let Some(c) = self.corner_of(f, b) {
                self.f[f * 3 + c] = a;
                self.vf[a].push(f);
            }
        }
        self.vf[b].clear();
        self.gone[b] = true;
        self.ver[a] += 1;
        self.ver[b] += 1;
        let around = self.around(a);
        for w in around {
            self.push_edge(a, w);
        }
    }
}

struct Done {
    dead: Vec<bool>,
    moved: Vec<bool>,
}

fn simplify(m: &mut Read, target: usize, keep_borders: bool) -> Done {
    let nv = m.nv;
    let nf = m.nf;
    let mut q = vec![0.0_f64; nv * 10];
    let mut vf: Vec<Vec<usize>> = vec![Vec::new(); nv];
    let dead = vec![false; nf];
    let moved = vec![false; nv];
    let ver = vec![0i64; nv];
    let gone = vec![false; nv];
    let f = m.f.clone();
    let p = m.p.clone();
    let face_normal2 = |ff: usize, p: &[f64], f: &[usize]| -> Option<[f64; 3]> {
        let a = f[ff * 3] * 3;
        let b = f[ff * 3 + 1] * 3;
        let c = f[ff * 3 + 2] * 3;
        let n = normal_at(p[a], p[a + 1], p[a + 2], p[b], p[b + 1], p[b + 2], p[c], p[c + 1], p[c + 2]);
        if n[0] == 0.0 && n[1] == 0.0 && n[2] == 0.0 { None } else { Some(n) }
    };
    for ff in 0..nf {
        for k in 0..3 {
            vf[f[ff * 3 + k]].push(ff);
        }
        let Some(n) = face_normal2(ff, &p, &f) else { continue };
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if !(l > 0.0) {
            continue;
        }
        let (nx, ny, nz) = (n[0] / l, n[1] / l, n[2] / l);
        let a = f[ff * 3] * 3;
        let d = -(nx * p[a] + ny * p[a + 1] + nz * p[a + 2]);
        for k in 0..3 {
            add_plane(&mut q, f[ff * 3 + k], nx, ny, nz, d, l / 2.0);
        }
    }
    // borders: open edges, edges between two paints and UV seams
    let mut edges: std::collections::BTreeMap<(usize, usize), Vec<usize>> = std::collections::BTreeMap::new();
    for ff in 0..nf {
        for k in 0..3 {
            let a = f[ff * 3 + k];
            let b = f[ff * 3 + ((k + 1) % 3)];
            let key = if a < b { (a, b) } else { (b, a) };
            edges.entry(key).or_default().push(ff);
        }
    }
    if keep_borders {
        for (&(a, b), fs) in &edges {
            let mut border = fs.len() != 2;
            if !border {
                border = m.paint[fs[0]] != m.paint[fs[1]];
                if !border && let Some(uv) = &m.uv {
                    let uv_at = |ff: usize, v: usize, f: &[usize]| -> Option<[f64; 2]> {
                        let c = (0..3).find(|&k| f[ff * 3 + k] == v)?;
                        let o = (ff * 3 + c) * 2;
                        Some([uv[o], uv[o + 1]])
                    };
                    if let (Some(ua0), Some(ua1), Some(ub0), Some(ub1)) =
                        (uv_at(fs[0], a, &f), uv_at(fs[1], a, &f), uv_at(fs[0], b, &f), uv_at(fs[1], b, &f))
                    {
                        if !Sim::same_uv(ua0, ua1) || !Sim::same_uv(ub0, ub1) {
                            border = true;
                        }
                    }
                }
            }
            if !border {
                continue;
            }
            let (ex, ey, ez) = (p[b * 3] - p[a * 3], p[b * 3 + 1] - p[a * 3 + 1], p[b * 3 + 2] - p[a * 3 + 2]);
            for &ff in fs {
                let Some(n) = face_normal2(ff, &p, &f) else { continue };
                let (mut px, mut py, mut pz) = (ey * n[2] - ez * n[1], ez * n[0] - ex * n[2], ex * n[1] - ey * n[0]);
                let l = (px * px + py * py + pz * pz).sqrt();
                if !(l > 0.0) {
                    continue;
                }
                px /= l;
                py /= l;
                pz /= l;
                let d = -(px * p[a * 3] + py * p[a * 3 + 1] + pz * p[a * 3 + 2]);
                let w = BORDER_WEIGHT * (ex * ex + ey * ey + ez * ez);
                add_plane(&mut q, a, px, py, pz, d, w);
                add_plane(&mut q, b, px, py, pz, d, w);
            }
        }
    }
    let mut sim = Sim { p, f, uv: m.uv.clone(), q, vf, dead, moved, ver, gone, live: nf, heap: Heap::new() };
    let mut first = true;
    while sim.live > target {
        if first {
            for &(a, b) in edges.keys() {
                sim.push_edge(a, b);
            }
        } else {
            for v in 0..nv {
                if sim.gone[v] {
                    continue;
                }
                let around = sim.around(v);
                for w in around {
                    if w > v {
                        sim.push_edge(v, w);
                    }
                }
            }
        }
        first = false;
        let before = sim.live;
        while sim.live > target && sim.heap.size() > 0 {
            let Some(e) = sim.heap.pop() else { break };
            if sim.gone[e.a] || sim.gone[e.b] || sim.ver[e.a] != e.va || sim.ver[e.b] != e.vb {
                continue;
            }
            let Some(shared) = sim.joinable(e.a, e.b) else { continue };
            let list = sim.places(e.a, e.b);
            let mut k = e.k;
            while k < list.len() {
                if list[k].key > e.key * (1.0 + 1e-9) + 1e-24 {
                    sim.heap.push(Entry { key: list[k].key, a: e.a, b: e.b, va: e.va, vb: e.vb, k });
                    break;
                }
                if sim.keeps_faces(e.a, e.b, list[k].p) {
                    sim.collapse(e.a, e.b, list[k].p, &shared);
                    break;
                }
                k += 1;
            }
        }
        if sim.live == before {
            break;
        }
    }
    m.f = sim.f.clone();
    m.p = sim.p.clone();
    m.uv = sim.uv.clone();
    Done { dead: sim.dead.clone(), moved: sim.moved.clone() }
}

/// Squared distance from p to the triangle at offset o of T (nine numbers a triangle).
fn point_tri2(px: f64, py: f64, pz: f64, t: &[f64], o: usize) -> f64 {
    let (ax, ay, az) = (t[o], t[o + 1], t[o + 2]);
    let (abx, aby, abz) = (t[o + 3] - ax, t[o + 4] - ay, t[o + 5] - az);
    let (acx, acy, acz) = (t[o + 6] - ax, t[o + 7] - ay, t[o + 8] - az);
    let (apx, apy, apz) = (px - ax, py - ay, pz - az);
    let d1 = abx * apx + aby * apy + abz * apz;
    let d2 = acx * apx + acy * apy + acz * apz;
    let at = |v: f64, w: f64| -> f64 {
        (apx - v * abx - w * acx).powi(2) + (apy - v * aby - w * acy).powi(2) + (apz - v * abz - w * acz).powi(2)
    };
    if d1 <= 0.0 && d2 <= 0.0 {
        return at(0.0, 0.0);
    }
    let (bpx, bpy, bpz) = (apx - abx, apy - aby, apz - abz);
    let d3 = abx * bpx + aby * bpy + abz * bpz;
    let d4 = acx * bpx + acy * bpy + acz * bpz;
    if d3 >= 0.0 && d4 <= d3 {
        return at(1.0, 0.0);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(d1 / (d1 - d3), 0.0);
    }
    let (cpx, cpy, cpz) = (apx - acx, apy - acy, apz - acz);
    let d5 = abx * cpx + aby * cpy + abz * cpz;
    let d6 = acx * cpx + acy * cpy + acz * cpz;
    if d6 >= 0.0 && d5 <= d6 {
        return at(0.0, 1.0);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return at(1.0 - w, w);
    }
    let s = va + vb + vc;
    at(vb / s, vc / s)
}

/// The largest distance from SAMPLES points spread over the original surface (triangles A) to the reduced one (B).
fn deviation_of(a: &[f64], b: &[f64]) -> f64 {
    let n_a = a.len() / 9;
    let n_b = b.len() / 9;
    if n_a == 0 || n_b == 0 {
        return 0.0;
    }
    let mut area = vec![0.0_f64; n_a];
    let mut total = 0.0_f64;
    for t in 0..n_a {
        let o = t * 9;
        let n = normal_at(a[o], a[o + 1], a[o + 2], a[o + 3], a[o + 4], a[o + 5], a[o + 6], a[o + 7], a[o + 8]);
        total += (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        area[t] = total;
    }
    let (mut mn, mut mx) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for (i, &x) in b.iter().enumerate() {
        let k = i % 3;
        if x < mn[k] {
            mn[k] = x;
        }
        if x > mx[k] {
            mx[k] = x;
        }
    }
    let res = (1usize).max((48usize).min(((n_b as f64).sqrt() / 2.0).round() as usize));
    let cell = (mx[0] - mn[0]).max(mx[1] - mn[1]).max(mx[2] - mn[2]).max(1e-12) / res as f64;
    let dim: [usize; 3] = [0, 1, 2].map(|k| (1usize).max(((mx[k] - mn[k]) / cell).ceil() as usize));
    let ix = |x: f64, k: usize| -> usize {
        let v = ((x - mn[k]) / cell).floor();
        if v < 0.0 { 0 } else { (v as usize).min(dim[k] - 1) }
    };
    let mut cells: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for t in 0..n_b {
        let o = t * 9;
        let mut lo = [0usize; 3];
        let mut hi = [0usize; 3];
        for k in 0..3 {
            lo[k] = ix(b[o + k].min(b[o + 3 + k]).min(b[o + 6 + k]), k);
            hi[k] = ix(b[o + k].max(b[o + 3 + k]).max(b[o + 6 + k]), k);
        }
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    let key = x + dim[0] * (y + dim[1] * z);
                    cells.entry(key).or_default().push(t);
                }
            }
        }
    }
    let nearest2 = |p: [f64; 3]| -> f64 {
        let c = [ix(p[0], 0), ix(p[1], 1), ix(p[2], 2)];
        let far = dim[0].max(dim[1]).max(dim[2]);
        let mut best = f64::INFINITY;
        for r in 0..=far {
            let x0 = c[0].saturating_sub(r);
            let x1 = (c[0] + r).min(dim[0] - 1);
            let y0 = c[1].saturating_sub(r);
            let y1 = (c[1] + r).min(dim[1] - 1);
            for x in x0..=x1 {
                for y in y0..=y1 {
                    let inner = x.abs_diff(c[0]) < r && y.abs_diff(c[1]) < r;
                    let step = if inner && r > 0 { 2 * r } else { 1 };
                    let mut z = c[2] as i64 - r as i64;
                    while z <= c[2] as i64 + r as i64 {
                        if z >= 0 && (z as usize) < dim[2] {
                            let key = x + dim[0] * (y + dim[1] * (z as usize));
                            if let Some(list) = cells.get(&key) {
                                for &t in list {
                                    let d = point_tri2(p[0], p[1], p[2], b, t * 9);
                                    if d < best {
                                        best = d;
                                    }
                                }
                            }
                        }
                        z += step as i64;
                    }
                }
            }
            if best <= (r as f64 * cell).powi(2) {
                break;
            }
        }
        best
    };
    let mut worst = 0.0_f64;
    let mut t = 0usize;
    for k in 0..SAMPLES {
        let want = (k as f64 + 0.5) / SAMPLES as f64 * total;
        while t < n_a - 1 && area[t] < want {
            t += 1;
        }
        let mut u = (0.5 + k as f64 * 0.7548776662466927) % 1.0;
        let mut v = (0.5 + k as f64 * 0.5698402909980532) % 1.0;
        if u + v > 1.0 {
            u = 1.0 - u;
            v = 1.0 - v;
        }
        let o = t * 9;
        let p = [0, 1, 2].map(|j| a[o + j] + u * (a[o + 3 + j] - a[o + j]) + v * (a[o + 6 + j] - a[o + j]));
        let d = nearest2(p);
        if d > worst {
            worst = d;
        }
    }
    worst.sqrt()
}

pub struct ReduceOut {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
    pub paints: Option<Vec<String>>,
    pub uvs: Option<Vec<f64>>,
    pub before: usize,
    pub after: usize,
    pub deviation: f64,
}

/// `reduce(input, {share | triangles, keepBorders})`: fewer triangles that keep the shape; codes bad / too-small.
pub fn reduce(input: &ReduceInput, share: Option<f64>, triangles: Option<f64>, keep_borders: bool) -> Result<ReduceOut, &'static str> {
    let mut m = read(input).ok_or("bad")?;
    let before = m.nf;
    let target_f = match triangles {
        Some(t) => t,
        None => {
            let Some(s) = share else { return Err("bad") };
            if !(s > 0.0 && s <= 1.0) {
                return Err("bad");
            }
            (before as f64 * s).round()
        }
    };
    if !target_f.is_finite() {
        return Err("bad");
    }
    let target = (target_f.round() as i64).max(4) as usize;
    if before < 8 || target >= before {
        return Err("too-small");
    }
    fn surface_of(m: &Read, p: &[f64], dead: Option<&[bool]>) -> Vec<f64> {
        let mut t = Vec::new();
        for ff in 0..m.nf {
            if dead.is_some_and(|d| d[ff]) {
                continue;
            }
            for k in 0..3 {
                let v = m.f[ff * 3 + k] * 3;
                t.push(p[v]);
                t.push(p[v + 1]);
                t.push(p[v + 2]);
            }
        }
        t
    }
    let a_surface = surface_of(&m, &m.p, None);
    let done = simplify(&mut m, target, keep_borders);
    let b_surface = surface_of(&m, &m.p, Some(&done.dead));
    let deviation = deviation_of(&a_surface, &b_surface) * m.diag;
    let mut to = vec![-1i64; m.nv];
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut paints: Vec<String> = Vec::new();
    let mut uvs: Option<Vec<f64>> = if m.uv.is_some() { Some(Vec::new()) } else { None };
    for ff in 0..m.nf {
        if done.dead[ff] {
            continue;
        }
        for k in 0..3 {
            let v = m.f[ff * 3 + k];
            if to[v] < 0 {
                to[v] = (pos.len() / 3) as i64;
                for j in 0..3 {
                    if done.moved[v] {
                        pos.push(m.p[v * 3 + j] * m.diag + m.centre[j]);
                    } else {
                        pos.push(m.orig[v * 3 + j]);
                    }
                }
            }
            idx.push(to[v] as u32);
        }
        if input.paints.is_some() {
            paints.push(m.paint.get(ff).and_then(|x| x.clone()).unwrap_or_default());
        }
        if let (Some(in_uv), Some(uvv)) = (m.uv.as_ref(), uvs.as_mut()) {
            for k in 0..6 {
                uvv.push(in_uv.get(ff * 6 + k).copied().unwrap_or(0.0));
            }
        }
    }
    let after = idx.len() / 3;
    Ok(ReduceOut {
        positions: pos,
        indices: idx,
        paints: if input.paints.is_some() { Some(paints) } else { None },
        uvs,
        before,
        after,
        deviation,
    })
}
