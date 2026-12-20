//! asm-simplify.js — 0.14 MW.154: a simplified copy of an assembly, its outside without its insides (DOM-free;
//! millimetres). What is outside is found by looking: the parts are drawn orthographically from the 26 cube
//! directions into a depth buffer that remembers which part owns each pixel; a part that owns at least MIN_PIXELS pixels
//! in some direction is seen. A part that alone holds an extreme face of the bounding box is kept whatever the picture
//! says. `innerShells` drops closed hollows, `simplify` / `simplifySteps` give the copy and its stats, and `joined`
//! merges the kept solids through `cc-manifold`.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const PICTURE: usize = 512;
pub const MIN_PIXELS: i64 = 4;
pub const WELD: f64 = 1e-3;

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug)]
struct Instance {
    id: String,
    part_id: Value,
    name: Value,
    color: Value,
    mesh: MeshData,
}

#[derive(Clone, Copy)]
struct Box3 {
    min: [f64; 3],
    max: [f64; 3],
    size: [f64; 3],
}

/// The 26 directions from a cube's centre to its faces, edges and corners, unit length.
pub fn directions() -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for x in -1..=1i32 {
        for y in -1..=1i32 {
            for z in -1..=1i32 {
                if x == 0 && y == 0 && z == 0 {
                    continue;
                }
                let l = js::hypot3(f64::from(x), f64::from(y), f64::from(z));
                out.push([f64::from(x) / l, f64::from(y) / l, f64::from(z) / l]);
            }
        }
    }
    out
}

fn parse_mesh(v: &Value) -> MeshData {
    MeshData {
        positions: jv::arr(v.get("positions")).iter().filter_map(|x| jv::as_num(Some(x))).collect(),
        indices: jv::arr(v.get("indices")).iter().filter_map(|x| jv::as_num(Some(x))).map(|x| x as u32).collect(),
    }
}

fn mesh_json(m: &MeshData) -> Value {
    let idx: Vec<f64> = m.indices.iter().map(|x| f64::from(*x)).collect();
    jv::obj(vec![("positions", jv::nums(&m.positions)), ("indices", jv::nums(&idx))])
}

fn box_to_json(b: Option<Box3>) -> Value {
    match b {
        Some(b) => jv::obj(vec![("min", jv::nums(&b.min)), ("max", jv::nums(&b.max)), ("size", jv::nums(&b.size))]),
        None => Value::Null,
    }
}

fn box_of_meshes(list: &[MeshData]) -> Option<Box3> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for m in list {
        for &i in &m.indices {
            let v = (i as usize).saturating_mul(3);
            for k in 0..3 {
                let c = m.positions.get(v + k).copied().unwrap_or(f64::NAN);
                if c < lo[k] {
                    lo[k] = c;
                }
                if c > hi[k] {
                    hi[k] = c;
                }
            }
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    Some(Box3 { min: lo, max: hi, size: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]] })
}

/// `boxOf(list)`: the bounds of the vertices the triangles use (null when there is nothing to draw).
pub fn box_of(list: &Value) -> Value {
    let meshes: Vec<MeshData> = jv::arr(Some(list)).iter().map(parse_mesh).collect();
    box_to_json(box_of_meshes(&meshes))
}

fn diag_of(b: Option<Box3>) -> f64 {
    match b {
        Some(b) => js::hypot3(b.size[0], b.size[1], b.size[2]),
        None => 0.0,
    }
}

fn basis(d: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let a = if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let mut u = [a[1] * d[2] - a[2] * d[1], a[2] * d[0] - a[0] * d[2], a[0] * d[1] - a[1] * d[0]];
    let l = js::hypot3(u[0], u[1], u[2]);
    u = [u[0] / l, u[1] / l, u[2] / l];
    let v = [d[1] * u[2] - d[2] * u[1], d[2] * u[0] - d[0] * u[2], d[0] * u[1] - d[1] * u[0]];
    (u, v)
}

#[allow(clippy::too_many_arguments)]
fn fill(
    s: f64,
    n: i32,
    eps: f64,
    depth: &mut [f32],
    owner: &mut [i32],
    size: usize,
    x0: f64,
    y0: f64,
    z0: f64,
    x1: f64,
    y1: f64,
    z1: f64,
    x2: f64,
    y2: f64,
    z2: f64,
) {
    let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
    if !(area.abs() > 1e-12) {
        return;
    }
    let xa_f = js::max(0.0, (js::min_of([x0, x1, x2]) - 0.5).ceil());
    let xb_f = (size as f64 - 1.0).min((js::max_of([x0, x1, x2]) - 0.5).floor());
    let ya_f = js::max(0.0, (js::min_of([y0, y1, y2]) - 0.5).ceil());
    let yb_f = (size as f64 - 1.0).min((js::max_of([y0, y1, y2]) - 0.5).floor());
    if !(xa_f <= xb_f) || !(ya_f <= yb_f) {
        return;
    }
    let (xa, xb, ya, yb) = (xa_f as i64, xb_f as i64, ya_f as i64, yb_f as i64);
    let inv = 1.0 / area;
    let mut y = ya;
    while y <= yb {
        let py = y as f64 + 0.5;
        let mut x = xa;
        while x <= xb {
            let px = x as f64 + 0.5;
            let w0 = ((x1 - px) * (y2 - py) - (y1 - py) * (x2 - px)) * inv;
            if w0 < -s {
                x += 1;
                continue;
            }
            let w1 = ((x2 - px) * (y0 - py) - (y2 - py) * (x0 - px)) * inv;
            if w1 < -s {
                x += 1;
                continue;
            }
            let w2 = 1.0 - w0 - w1;
            if w2 < -s {
                x += 1;
                continue;
            }
            let z = w0 * z0 + w1 * z1 + w2 * z2;
            let k = (y as usize) * size + (x as usize);
            if k < depth.len() && z < f64::from(depth[k]) - eps {
                depth[k] = z as f32;
                owner[k] = n;
            }
            x += 1;
        }
        y += 1;
    }
}

struct Look {
    seen: HashSet<String>,
    pixels: Vec<(String, i64)>,
    resolves: f64,
}

fn look(instances: &[Instance], size: usize, mut progress: Option<&mut dyn FnMut(usize, usize)>) -> Look {
    let meshes: Vec<MeshData> = instances.iter().map(|i| i.mesh.clone()).collect();
    let box3 = box_of_meshes(&meshes);
    let diag = diag_of(box3);
    let mut seen: HashSet<String> = HashSet::new();
    let mut pixels: Vec<(String, i64)> = Vec::new();
    for inst in instances {
        if !pixels.iter().any(|(id, _)| id == &inst.id) {
            pixels.push((inst.id.clone(), 0));
        }
    }
    let resolves = diag / size as f64;
    if !(diag > 0.0) {
        return Look { seen, pixels, resolves: 0.0 };
    }
    let box3 = box3.unwrap_or(Box3 { min: [0.0; 3], max: [0.0; 3], size: [0.0; 3] });
    let c = [(box3.min[0] + box3.max[0]) / 2.0, (box3.min[1] + box3.max[1]) / 2.0, (box3.min[2] + box3.max[2]) / 2.0];
    let n_pix = size * size;
    let mut depth: Vec<f32> = vec![f32::INFINITY; n_pix];
    let mut owner: Vec<i32> = vec![-1; n_pix];
    let mut count: Vec<i32> = vec![0; instances.len()];
    let eps = diag * 2e-7;
    let scale = size as f64 / diag;
    let half = size as f64 / 2.0;
    let mut most = 0usize;
    for inst in instances {
        most = most.max(inst.mesh.positions.len());
    }
    let mut proj: Vec<f64> = vec![0.0; most];
    let directions = directions();
    for (di, d) in directions.iter().enumerate() {
        let d = *d;
        let (u, v) = basis(d);
        depth.fill(f32::INFINITY);
        owner.fill(-1);
        count.fill(0);
        for (n, inst) in instances.iter().enumerate() {
            let p = &inst.mesh.positions;
            let ind = &inst.mesh.indices;
            let mut i = 0usize;
            while i < p.len() {
                let x = p[i] - c[0];
                let y = p.get(i + 1).copied().unwrap_or(f64::NAN) - c[1];
                let z = p.get(i + 2).copied().unwrap_or(f64::NAN) - c[2];
                if i < proj.len() {
                    proj[i] = (x * u[0] + y * u[1] + z * u[2]) * scale + half;
                }
                if i + 1 < proj.len() {
                    proj[i + 1] = (x * v[0] + y * v[1] + z * v[2]) * scale + half;
                }
                if i + 2 < proj.len() {
                    proj[i + 2] = x * d[0] + y * d[1] + z * d[2];
                }
                i += 3;
            }
            let mut t = 0usize;
            while t < ind.len() {
                let a = ind.get(t).copied().unwrap_or(0) as usize * 3;
                let b = ind.get(t + 1).copied().unwrap_or(0) as usize * 3;
                let e = ind.get(t + 2).copied().unwrap_or(0) as usize * 3;
                let g = |k: usize| proj.get(k).copied().unwrap_or(f64::NAN);
                fill(
                    1e-9,
                    n as i32,
                    eps,
                    &mut depth,
                    &mut owner,
                    size,
                    g(a),
                    g(a + 1),
                    g(a + 2),
                    g(b),
                    g(b + 1),
                    g(b + 2),
                    g(e),
                    g(e + 1),
                    g(e + 2),
                );
                t += 3;
            }
        }
        for k in 0..owner.len() {
            if owner[k] >= 0 {
                let idx = owner[k] as usize;
                if idx < count.len() {
                    count[idx] += 1;
                }
            }
        }
        for (n, inst) in instances.iter().enumerate() {
            let c_n = count[n] as i64;
            if let Some(entry) = pixels.iter_mut().find(|(id, _)| id == &inst.id)
                && c_n > entry.1
            {
                entry.1 = c_n;
            }
            if c_n >= MIN_PIXELS {
                seen.insert(inst.id.clone());
            }
        }
        if let Some(cb) = progress.as_mut() {
            let cb: &mut dyn FnMut(usize, usize) = *cb;
            cb(di + 1, directions.len());
        }
    }
    Look { seen, pixels, resolves }
}

fn parse_instances(v: &Value) -> Vec<Instance> {
    jv::arr(Some(v))
        .iter()
        .map(|i| Instance {
            id: js::string_of(i.get("id")),
            part_id: i.get("partId").cloned().unwrap_or(Value::Null),
            name: i.get("name").cloned().unwrap_or(Value::Null),
            color: i.get("color").cloned().unwrap_or(Value::Null),
            mesh: parse_mesh(i),
        })
        .collect()
}

/// `seenFrom(instances, { size })` → `{ seen: [ids], pixels: [[id, count] …], resolves }` (the set / map as arrays).
pub fn seen_from(instances: &Value, size: Option<f64>) -> Value {
    let insts = parse_instances(instances);
    let size = size.filter(|x| x.is_finite() && *x >= 1.0).map_or(PICTURE, |x| x as usize);
    let r = look(&insts, size, None);
    let seen: Vec<Value> = insts.iter().filter(|i| r.seen.contains(&i.id)).map(|i| Value::String(i.id.clone())).collect();
    let pixels: Vec<Value> =
        r.pixels.iter().map(|(id, count)| Value::Array(vec![Value::String(id.clone()), jv::num(*count as f64)])).collect();
    jv::obj(vec![("seen", Value::Array(seen)), ("pixels", Value::Array(pixels)), ("resolves", jv::num(r.resolves))])
}

fn weld_vertex(
    v: usize,
    p: &[f64],
    map: &mut [i32],
    pts: &mut Vec<f64>,
    cells: &mut HashMap<(i64, i64, i64), Vec<usize>>,
    tol: f64,
    t2: f64,
    step: f64,
) -> u32 {
    let mapped = map.get(v).copied().unwrap_or(-1);
    if mapped >= 0 {
        return mapped as u32;
    }
    let x = p.get(v * 3).copied().unwrap_or(f64::NAN);
    let y = p.get(v * 3 + 1).copied().unwrap_or(f64::NAN);
    let z = p.get(v * 3 + 2).copied().unwrap_or(f64::NAN);
    let cx = (x / step).floor();
    let cy = (y / step).floor();
    let cz = (z / step).floor();
    let near = |c: f64, f: f64| -> i64 {
        if f - c * step <= tol {
            -1
        } else if (c + 1.0) * step - f <= tol {
            1
        } else {
            0
        }
    };
    let (nx, ny, nz) = (near(cx, x), near(cy, y), near(cz, z));
    let lim_i = if nx != 0 { 1 } else { 0 };
    let lim_j = if ny != 0 { 1 } else { 0 };
    let lim_k = if nz != 0 { 1 } else { 0 };
    for i in 0..=lim_i {
        for j in 0..=lim_j {
            for k in 0..=lim_k {
                let key = (
                    (cx + (i as f64) * (nx as f64)) as i64,
                    (cy + (j as f64) * (ny as f64)) as i64,
                    (cz + (k as f64) * (nz as f64)) as i64,
                );
                if let Some(list) = cells.get(&key) {
                    for &q in list {
                        let dx = pts[q * 3] - x;
                        let dy = pts[q * 3 + 1] - y;
                        let dz = pts[q * 3 + 2] - z;
                        if dx * dx + dy * dy + dz * dz <= t2 {
                            if let Some(m) = map.get_mut(v) {
                                *m = q as i32;
                            }
                            return q as u32;
                        }
                    }
                }
            }
        }
    }
    let q = pts.len() / 3;
    let key = (cx as i64, cy as i64, cz as i64);
    pts.extend_from_slice(&[x, y, z]);
    cells.entry(key).or_default().push(q);
    if let Some(m) = map.get_mut(v) {
        *m = q as i32;
    }
    q as u32
}

fn cancel_flaps(tris: &[u32], _nv: usize) -> Vec<u32> {
    let mut waiting: HashMap<(u32, u32, u32), (usize, i8)> = HashMap::new();
    let nt = tris.len() / 3;
    let mut gone = vec![false; nt];
    let mut t = 0usize;
    while t + 2 < tris.len() {
        let mut a = tris[t];
        let mut b = tris[t + 1];
        let mut c = tris[t + 2];
        if b < a && b < c {
            let (na, nb, nc) = (b, c, a);
            a = na;
            b = nb;
            c = nc;
        } else if c < a && c < b {
            let (na, nb, nc) = (c, a, b);
            a = na;
            b = nb;
            c = nc;
        }
        let turn: i8 = if b < c { 1 } else { -1 };
        let key = (a, b.min(c), b.max(c));
        let ti = t / 3;
        match waiting.get(&key) {
            Some(&(other, other_turn)) if other_turn != turn => {
                gone[ti] = true;
                if let Some(g) = gone.get_mut(other) {
                    *g = true;
                }
                waiting.remove(&key);
            }
            _ => {
                waiting.insert(key, (ti, turn));
            }
        }
        t += 3;
    }
    let mut out = Vec::new();
    let mut t = 0usize;
    while t + 2 < tris.len() {
        if !gone[t / 3] {
            out.push(tris[t]);
            out.push(tris[t + 1]);
            out.push(tris[t + 2]);
        }
        t += 3;
    }
    out
}

fn weld_mesh(mesh: &MeshData, tol: f64) -> MeshData {
    let p = &mesh.positions;
    let ind = &mesh.indices;
    let step = tol * 4.0;
    let t2 = tol * tol;
    let mut cells: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    let mut pts: Vec<f64> = Vec::new();
    let mut map: Vec<i32> = vec![-1; p.len() / 3];
    let mut out: Vec<u32> = Vec::new();
    let mut t = 0usize;
    while t + 2 < ind.len() {
        let a = weld_vertex(ind[t] as usize, p, &mut map, &mut pts, &mut cells, tol, t2, step);
        let b = weld_vertex(ind[t + 1] as usize, p, &mut map, &mut pts, &mut cells, tol, t2, step);
        let c = weld_vertex(ind[t + 2] as usize, p, &mut map, &mut pts, &mut cells, tol, t2, step);
        if a != b && b != c && a != c {
            out.push(a);
            out.push(b);
            out.push(c);
        }
        t += 3;
    }
    let nv = pts.len() / 3;
    MeshData { positions: pts, indices: cancel_flaps(&out, nv) }
}

/// `weld(mesh, tol)`: points closer than `tol` become one; triangles that collapse are dropped.
pub fn weld(mesh: &Value, tol: Option<f64>) -> Value {
    let m = parse_mesh(mesh);
    let tol = tol.unwrap_or(WELD);
    mesh_json(&weld_mesh(&m, tol))
}

fn is_open(indices: &[u32], _nv: usize) -> bool {
    let mut uses: HashMap<(u32, u32), i32> = HashMap::new();
    let mut t = 0usize;
    while t + 2 < indices.len() {
        for k in 0..3 {
            let a = indices[t + k];
            let b = indices[t + (k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            *uses.entry(key).or_insert(0) += 1;
        }
        t += 3;
    }
    uses.values().any(|&n| n == 1)
}

struct Shell {
    tris: Vec<usize>,
    volume: f64,
    min: [f64; 3],
    max: [f64; 3],
    o: usize,
}

fn root_of(parent: &mut [usize], mut v: usize) -> usize {
    while parent[v] != v {
        let pv = parent[v];
        if let Some(pp) = parent.get(pv).copied() {
            parent[v] = pp;
        }
        v = parent[v];
    }
    v
}

fn shells_of(p: &[f64], ind: &[u32]) -> Vec<Shell> {
    let nv = p.len() / 3;
    let mut parent: Vec<usize> = (0..nv).collect();
    let mut t = 0usize;
    while t + 2 < ind.len() {
        let a = root_of(&mut parent, ind[t] as usize);
        let rb = root_of(&mut parent, ind[t + 1] as usize);
        if rb < parent.len() {
            parent[rb] = a;
        }
        let rc = root_of(&mut parent, ind[t + 2] as usize);
        if rc < parent.len() {
            parent[rc] = a;
        }
        t += 3;
    }
    let mut shells: Vec<Shell> = Vec::new();
    let mut by: HashMap<usize, usize> = HashMap::new();
    let mut t = 0usize;
    while t + 2 < ind.len() {
        let r = root_of(&mut parent, ind[t] as usize);
        let idx = match by.get(&r) {
            Some(&i) => i,
            None => {
                let i = shells.len();
                shells.push(Shell {
                    tris: Vec::new(),
                    volume: 0.0,
                    min: [f64::INFINITY; 3],
                    max: [f64::NEG_INFINITY; 3],
                    o: ind[t] as usize * 3,
                });
                by.insert(r, i);
                i
            }
        };
        let s = &mut shells[idx];
        s.tris.push(t);
        let o = s.o;
        let a = ind[t] as usize * 3;
        let b = ind[t + 1] as usize * 3;
        let c = ind[t + 2] as usize * 3;
        let g = |v: usize| p.get(v).copied().unwrap_or(f64::NAN);
        let (ax, ay, az) = (g(a) - g(o), g(a + 1) - g(o + 1), g(a + 2) - g(o + 2));
        let (bx, by_, bz) = (g(b) - g(o), g(b + 1) - g(o + 1), g(b + 2) - g(o + 2));
        let (cx, cy, cz) = (g(c) - g(o), g(c + 1) - g(o + 1), g(c + 2) - g(o + 2));
        s.volume += (ax * (by_ * cz - bz * cy) + ay * (bz * cx - bx * cz) + az * (bx * cy - by_ * cx)) / 6.0;
        for v in [a, b, c] {
            for k in 0..3 {
                let x = g(v + k);
                if x < s.min[k] {
                    s.min[k] = x;
                }
                if x > s.max[k] {
                    s.max[k] = x;
                }
            }
        }
        t += 3;
    }
    shells
}

fn within(a: &Shell, b: &Shell, tol: f64) -> bool {
    (0..3).all(|k| a.min[k] >= b.min[k] - tol && a.max[k] <= b.max[k] + tol)
}

fn in_shell(p: &[f64], ind: &[u32], shell: &Shell, pt: &[f64; 3]) -> bool {
    let d = [0.5377, 0.6921, 0.4813];
    let mut n = 0i32;
    let g = |v: usize| p.get(v).copied().unwrap_or(f64::NAN);
    for &t in &shell.tris {
        let a = ind[t] as usize * 3;
        let b = ind[t + 1] as usize * 3;
        let c = ind[t + 2] as usize * 3;
        let e1 = [g(b) - g(a), g(b + 1) - g(a + 1), g(b + 2) - g(a + 2)];
        let e2 = [g(c) - g(a), g(c + 1) - g(a + 1), g(c + 2) - g(a + 2)];
        let q = [d[1] * e2[2] - d[2] * e2[1], d[2] * e2[0] - d[0] * e2[2], d[0] * e2[1] - d[1] * e2[0]];
        let det = e1[0] * q[0] + e1[1] * q[1] + e1[2] * q[2];
        if det.abs() < 1e-14 {
            continue;
        }
        let s = [pt[0] - g(a), pt[1] - g(a + 1), pt[2] - g(a + 2)];
        let u = (s[0] * q[0] + s[1] * q[1] + s[2] * q[2]) / det;
        if u < 0.0 || u > 1.0 {
            continue;
        }
        let r = [s[1] * e1[2] - s[2] * e1[1], s[2] * e1[0] - s[0] * e1[2], s[0] * e1[1] - s[1] * e1[0]];
        let v = (d[0] * r[0] + d[1] * r[1] + d[2] * r[2]) / det;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        if (e2[0] * r[0] + e2[1] * r[1] + e2[2] * r[2]) / det > 0.0 {
            n += 1;
        }
    }
    n % 2 == 1
}

fn compact(p: &[f64], ind: &[u32], tris: &[usize]) -> MeshData {
    let mut map: HashMap<u32, u32> = HashMap::new();
    let mut pts: Vec<f64> = Vec::new();
    let mut out: Vec<u32> = Vec::new();
    for &t in tris {
        for k in 0..3 {
            let v = ind.get(t + k).copied().unwrap_or(0);
            let q = match map.get(&v) {
                Some(&q) => q,
                None => {
                    let q = (pts.len() / 3) as u32;
                    map.insert(v, q);
                    let o = v as usize * 3;
                    pts.extend_from_slice(&[
                        p.get(o).copied().unwrap_or(f64::NAN),
                        p.get(o + 1).copied().unwrap_or(f64::NAN),
                        p.get(o + 2).copied().unwrap_or(f64::NAN),
                    ]);
                    q
                }
            };
            out.push(q);
        }
    }
    MeshData { positions: pts, indices: out }
}

struct Inner {
    mesh: MeshData,
    hollows: usize,
    open: bool,
}

fn inner_shells_mesh(mesh: &MeshData, welding: bool, drop: bool) -> Inner {
    let w = if welding { weld_mesh(mesh, WELD) } else { mesh.clone() };
    let p = w.positions;
    let ind = w.indices;
    if ind.is_empty() || is_open(&ind, p.len() / 3) {
        return Inner { mesh: mesh.clone(), hollows: 0, open: true };
    }
    let shells = shells_of(&p, &ind);
    if !drop || shells.len() < 2 {
        return Inner { mesh: MeshData { positions: p, indices: ind }, hollows: 0, open: false };
    }
    let solid: Vec<usize> = shells.iter().enumerate().filter(|(_, s)| s.volume > 0.0).map(|(i, _)| i).collect();
    let holes: Vec<usize> = shells
        .iter()
        .enumerate()
        .filter(|(i, s)| s.volume < 0.0 && solid.iter().any(|&o| within(s, &shells[o], WELD)))
        .map(|(i, _)| i)
        .collect();
    if holes.is_empty() {
        return Inner { mesh: MeshData { positions: p, indices: ind }, hollows: 0, open: false };
    }
    let mut out: HashSet<usize> = holes.iter().copied().collect();
    for (i, s) in shells.iter().enumerate() {
        if out.contains(&i) {
            continue;
        }
        let v = ind[s.tris[0]] as usize * 3;
        let pt =
            [p.get(v).copied().unwrap_or(f64::NAN), p.get(v + 1).copied().unwrap_or(f64::NAN), p.get(v + 2).copied().unwrap_or(f64::NAN)];
        if holes.iter().any(|&h| within(s, &shells[h], -WELD) && in_shell(&p, &ind, &shells[h], &pt)) {
            out.insert(i);
        }
    }
    let mut keep: Vec<usize> = Vec::new();
    for (i, s) in shells.iter().enumerate() {
        if !out.contains(&i) {
            keep.extend(s.tris.iter().copied());
        }
    }
    let m = compact(&p, &ind, &keep);
    Inner { mesh: m, hollows: holes.len(), open: false }
}

/// `innerShells(mesh, { weld, drop })`: a closed mesh without its closed hollows; an open one as given.
pub fn inner_shells(mesh: &Value, welding: Option<bool>, drop: Option<bool>) -> Value {
    let m = parse_mesh(mesh);
    let r = inner_shells_mesh(&m, welding.unwrap_or(true), drop.unwrap_or(true));
    jv::obj(vec![
        ("positions", jv::nums(&r.mesh.positions)),
        ("indices", jv::nums(&r.mesh.indices.iter().map(|x| f64::from(*x)).collect::<Vec<f64>>())),
        ("hollows", jv::unum(r.hollows)),
        ("open", r.open.into()),
    ])
}

fn keep_outermost(all: &[Instance], seen: &mut HashSet<String>) {
    let meshes: Vec<MeshData> = all.iter().map(|i| i.mesh.clone()).collect();
    let Some(box3) = box_of_meshes(&meshes) else { return };
    let tol = js::max(1e-4, diag_of(Some(box3)) * 1e-7);
    let own: Vec<Option<Box3>> = all.iter().map(|i| box_of_meshes(std::slice::from_ref(&i.mesh))).collect();
    for k in 0..3 {
        for side_min in [true, false] {
            let ext = if side_min { box3.min[k] } else { box3.max[k] };
            let reaches = |n: usize| -> bool {
                let Some(b) = own[n] else { return false };
                let v = if side_min { b.min[k] } else { b.max[k] };
                (v - ext).abs() <= tol
            };
            if all.iter().enumerate().any(|(n, i)| seen.contains(&i.id) && reaches(n)) {
                continue;
            }
            for (n, i) in all.iter().enumerate() {
                if reaches(n) {
                    seen.insert(i.id.clone());
                }
            }
        }
    }
}

fn opts_of(opts: Option<&Value>) -> (bool, f64, bool, usize) {
    let get = |k: &str| opts.and_then(|o| o.get(k));
    let hidden = match get("hidden") {
        None => true,
        Some(v) => jv::truthy(Some(v)),
    };
    let smaller_than = match get("smallerThan") {
        None => 0.0,
        Some(v) => cc_cad::js::to_number_opt(Some(v)),
    };
    let hollows = match get("hollows") {
        None => true,
        Some(v) => jv::truthy(Some(v)),
    };
    let size = match get("size") {
        None => PICTURE,
        Some(v) => {
            let x = cc_cad::js::to_number_opt(Some(v));
            if x.is_finite() && x >= 1.0 { x as usize } else { PICTURE }
        }
    };
    (hidden, smaller_than, hollows, size)
}

fn simplify_run(instances: &[Instance], opts: Option<&Value>, progress: Option<&mut dyn FnMut(usize, usize)>) -> Value {
    let (hidden, smaller_than, hollows, size) = opts_of(opts);
    let mut left: Vec<Value> = Vec::new();
    let mut candidates: Vec<Instance> = Vec::new();
    for i in instances {
        let b = box_of_meshes(std::slice::from_ref(&i.mesh));
        let Some(b) = b else { continue };
        if smaller_than > 0.0 && diag_of(Some(b)) < smaller_than {
            left.push(jv::obj(vec![("id", Value::String(i.id.clone())), ("name", i.name.clone()), ("why", "small".into())]));
        } else {
            candidates.push(i.clone());
        }
    }
    let all_meshes: Vec<MeshData> = instances.iter().map(|i| i.mesh.clone()).collect();
    let bbox_before = box_of_meshes(&all_meshes);
    let cand_meshes: Vec<MeshData> = candidates.iter().map(|i| i.mesh.clone()).collect();
    let mut resolves = diag_of(box_of_meshes(&cand_meshes)) / size as f64;
    let mut seen: Option<HashSet<String>> = None;
    if hidden && !candidates.is_empty() {
        let r = look(&candidates, size, progress);
        let mut s = r.seen;
        resolves = r.resolves;
        keep_outermost(&candidates, &mut s);
        seen = Some(s);
    }
    let mut kept: Vec<Value> = Vec::new();
    let mut kept_meshes: Vec<MeshData> = Vec::new();
    let mut n_hollows = 0usize;
    let mut n_open = 0usize;
    let mut tris_after = 0usize;
    for i in &candidates {
        if let Some(s) = &seen
            && !s.contains(&i.id)
        {
            left.push(jv::obj(vec![("id", Value::String(i.id.clone())), ("name", i.name.clone()), ("why", "hidden".into())]));
            continue;
        }
        let m = inner_shells_mesh(&i.mesh, true, hollows);
        n_hollows += m.hollows;
        if m.open {
            n_open += 1;
        }
        tris_after += m.mesh.indices.len() / 3;
        let idx: Vec<f64> = m.mesh.indices.iter().map(|x| f64::from(*x)).collect();
        kept_meshes.push(m.mesh.clone());
        kept.push(jv::obj(vec![
            ("id", Value::String(i.id.clone())),
            ("partId", i.part_id.clone()),
            ("name", i.name.clone()),
            ("color", i.color.clone()),
            ("positions", jv::nums(&m.mesh.positions)),
            ("indices", jv::nums(&idx)),
            ("open", m.open.into()),
        ]));
    }
    let bbox_after = box_of_meshes(&kept_meshes);
    let tris_before: usize = instances.iter().map(|i| i.mesh.indices.len() / 3).sum();
    let stats = jv::obj(vec![
        ("partsBefore", jv::unum(instances.len())),
        ("partsAfter", jv::unum(kept.len())),
        ("trisBefore", jv::unum(tris_before)),
        ("trisAfter", jv::unum(tris_after)),
        ("bboxBefore", box_to_json(bbox_before)),
        ("bboxAfter", box_to_json(bbox_after)),
        ("hollows", jv::unum(n_hollows)),
        ("open", jv::unum(n_open)),
        ("resolves", jv::num(resolves)),
        ("looked", seen.is_some().into()),
    ]);
    jv::obj(vec![("kept", Value::Array(kept)), ("left", Value::Array(left)), ("stats", stats)])
}

/// `simplify(instances, opts)` → `{ kept, left, stats }`.
pub fn simplify(instances: &Value, opts: Option<&Value>) -> Value {
    let insts = parse_instances(instances);
    simplify_run(&insts, opts, None)
}

/// `simplifySteps(instances, opts)`: the same as a generator; `progress(done, total)` is called after each direction.
pub fn simplify_steps(instances: &Value, opts: Option<&Value>, progress: Option<&mut dyn FnMut(usize, usize)>) -> Value {
    let insts = parse_instances(instances);
    simplify_run(&insts, opts, progress)
}

/// `joined(kept, { hollows })`: the kept closed solids merged into one through `cc-manifold`; then its hollows
/// dropped. An open or invalid part answers `{ ok: false, code: 'not-solid', names }`.
pub fn joined(kept: &Value, hollows: Option<bool>) -> Value {
    let hollows = hollows.unwrap_or(true);
    let mut made: Vec<cc_manifold::Manifold> = Vec::new();
    let mut bad: Vec<String> = Vec::new();
    for k in jv::arr(Some(kept)) {
        let open = jv::truthy(k.get("open"));
        let name = js::string_of(k.get("name"));
        let mut solid: Option<cc_manifold::Manifold> = None;
        if !open {
            let positions: Vec<f32> = jv::arr(k.get("positions")).iter().filter_map(|x| jv::as_num(Some(x))).map(|x| x as f32).collect();
            let tri_verts: Vec<u32> = jv::arr(k.get("indices")).iter().filter_map(|x| jv::as_num(Some(x))).map(|x| x as u32).collect();
            let mesh = cc_manifold::Mesh::new(3, positions, tri_verts);
            if let Ok(m) = cc_manifold::Manifold::from_mesh(&mesh)
                && !m.is_empty()
            {
                solid = Some(m);
            }
        }
        match solid {
            Some(m) => made.push(m),
            None => bad.push(name),
        }
    }
    if !bad.is_empty() || made.is_empty() {
        let mut seen: HashSet<&str> = HashSet::new();
        let mut names: Vec<Value> = Vec::new();
        for b in &bad {
            if seen.insert(b.as_str()) {
                names.push(Value::String(b.clone()));
            }
        }
        return jv::obj(vec![("ok", false.into()), ("code", "not-solid".into()), ("names", Value::Array(names))]);
    }
    let all = cc_manifold::Manifold::union(&made);
    let g = all.get_mesh();
    let n = g.num_prop as usize;
    let nv = if n > 0 { g.vert_properties.len() / n } else { 0 };
    let mut pos = vec![0.0f64; nv * 3];
    for v in 0..nv {
        for c in 0..3.min(n) {
            pos[v * 3 + c] = f64::from(g.vert_properties.get(v * n + c).copied().unwrap_or(0.0));
        }
    }
    let mut to: Vec<u32> = (0..nv as u32).collect();
    for (i, &from) in g.merge_from_vert.iter().enumerate() {
        let to_v = g.merge_to_vert.get(i).copied().unwrap_or(from);
        if let Some(t) = to.get_mut(from as usize) {
            *t = to_v;
        }
    }
    let idx: Vec<u32> = g.tri_verts.iter().map(|&v| to.get(v as usize).copied().unwrap_or(v)).collect();
    let m = inner_shells_mesh(&MeshData { positions: pos, indices: idx }, false, hollows);
    let shells = shells_of(&m.mesh.positions, &m.mesh.indices);
    let pieces = shells.iter().filter(|s| s.volume > 0.0).count();
    let volume: f64 = shells.iter().map(|s| s.volume).sum();
    jv::obj(vec![
        ("ok", true.into()),
        ("mesh", mesh_json(&m.mesh)),
        ("hollows", jv::unum(m.hollows)),
        ("pieces", jv::unum(pieces)),
        ("volume", jv::num(volume)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    const CUBE_POS: [f64; 24] =
        [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0];
    const CUBE_IDX: [f64; 36] = [
        0.0, 2.0, 1.0, 0.0, 3.0, 2.0, 4.0, 5.0, 6.0, 4.0, 6.0, 7.0, 0.0, 1.0, 5.0, 0.0, 5.0, 4.0, 1.0, 2.0, 6.0, 1.0, 6.0, 5.0, 2.0, 3.0,
        7.0, 2.0, 7.0, 6.0, 3.0, 0.0, 4.0, 3.0, 4.0, 7.0,
    ];

    fn cube(w: f64, d: f64, h: f64, x: f64, y: f64, z: f64) -> Value {
        let pos: Vec<f64> = CUBE_POS
            .iter()
            .enumerate()
            .map(|(i, v)| match i % 3 {
                0 => v * w + x,
                1 => v * d + y,
                _ => v * h + z,
            })
            .collect();
        jv::obj(vec![("positions", jv::nums(&pos)), ("indices", jv::nums(&CUBE_IDX))])
    }

    fn hollow_cube() -> Value {
        let o = cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0);
        let i = cube(4.0, 4.0, 4.0, 3.0, 3.0, 3.0);
        let mut pos = jv::arr(o.get("positions")).to_vec();
        pos.extend(jv::arr(i.get("positions")).iter().cloned());
        let mut idx = jv::arr(o.get("indices")).to_vec();
        let ii = jv::arr(i.get("indices"));
        let mut t = 0;
        while t + 2 < ii.len() {
            idx.push(jv::num(jv::as_num(ii.get(t)).unwrap_or(0.0) + 8.0));
            idx.push(jv::num(jv::as_num(ii.get(t + 2)).unwrap_or(0.0) + 8.0));
            idx.push(jv::num(jv::as_num(ii.get(t + 1)).unwrap_or(0.0) + 8.0));
            t += 3;
        }
        jv::obj(vec![("positions", Value::Array(pos)), ("indices", Value::Array(idx))])
    }

    fn open_cube() -> Value {
        let c = cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0);
        let idx = jv::arr(c.get("indices"))[..33].to_vec();
        jv::obj(vec![("positions", c.get("positions").cloned().unwrap()), ("indices", Value::Array(idx))])
    }

    fn dup_cube() -> Value {
        let c = cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0);
        let base: Vec<Value> = jv::arr(c.get("positions")).to_vec();
        let mut pos: Vec<Value> = base.clone();
        for v in &base {
            pos.push(jv::num(jv::as_num(Some(v)).unwrap_or(0.0) + 0.0002));
        }
        let bi: Vec<Value> = jv::arr(c.get("indices")).to_vec();
        let mut idx = bi.clone();
        for v in &bi {
            idx.push(jv::num(jv::as_num(Some(v)).unwrap_or(0.0) + 8.0));
        }
        jv::obj(vec![("positions", Value::Array(pos)), ("indices", Value::Array(idx))])
    }

    fn flap_mesh() -> Value {
        json!({"positions": [0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0], "indices": [0, 1, 2, 0, 2, 1]})
    }

    fn unused_vertex() -> Value {
        let c = cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0);
        let mut pos = jv::arr(c.get("positions")).to_vec();
        pos.extend([json!(99), json!(99), json!(99)]);
        jv::obj(vec![("positions", Value::Array(pos)), ("indices", c.get("indices").cloned().unwrap())])
    }

    fn inst(id: &str, mesh: &Value, part: &str, name: &str, color: &str) -> Value {
        jv::obj(vec![
            ("id", id.into()),
            ("partId", part.into()),
            ("name", name.into()),
            ("color", color.into()),
            ("positions", mesh.get("positions").cloned().unwrap()),
            ("indices", mesh.get("indices").cloned().unwrap()),
        ])
    }

    #[test]
    fn simplify_matches_the_js_under_node() {
        // the hashes of `node tests/asm_simplify_oracle.mjs <js-apps>/partcraft/app/asm-simplify.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let dirs: Vec<Value> = directions().iter().map(|d| jv::nums(d)).collect();
        let consts = jv::obj(vec![
            ("PICTURE", jv::unum(PICTURE)),
            ("MIN_PIXELS", jv::num(MIN_PIXELS as f64)),
            ("WELD", jv::num(WELD)),
            ("DIRECTIONS", Value::Array(dirs)),
        ]);
        check("consts", &consts, "58c129957dd6cd07");

        let empty = json!({});
        let box_cases = Value::Array(vec![
            box_of(&json!([cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0)])),
            box_of(&json!([empty])),
            box_of(&json!([unused_vertex()])),
            box_of(&json!([cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0), cube(2.0, 2.0, 2.0, 20.0, 0.0, 0.0)])),
        ]);
        check("boxOf", &box_cases, "fe051dcd178e0ead");

        let cube10 = cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0);
        let cube3 = cube(3.0, 3.0, 3.0, 3.0, 3.0, 3.0);
        let far = cube(10.0, 10.0, 10.0, 30.0, 0.0, 0.0);
        let sf64 = json!([
            inst("a", &cube10, "p1", "Outer", "#ff0000"),
            inst("b", &cube3, "p2", "Inner", "#ff0000"),
            inst("c", &far, "p3", "Far", "#ff0000")
        ]);
        check("seenFrom64", &seen_from(&sf64, Some(64.0)), "1ee20c7ae0e095d7");
        check("seenFrom32", &seen_from(&sf64, Some(32.0)), "f319f35c4b91cf78");
        let tiny = cube(0.2, 0.2, 0.2, 0.5, 0.5, 0.5);
        let sf16 = json!([inst("a", &cube10, "p1", "Outer", "#ff0000"), inst("tiny", &tiny, "p2", "Tiny", "#ff0000")]);
        check("seenFrom16", &seen_from(&sf16, Some(16.0)), "3dc0a01c42a1bcbb");
        check("seenFromEmpty", &seen_from(&json!([]), Some(64.0)), "d311faaae3239020");

        let weld_cases = Value::Array(vec![
            weld(&dup_cube(), None),
            weld(&dup_cube(), Some(1e-6)),
            weld(&cube10, None),
            weld(&flap_mesh(), None),
            weld(&empty, None),
        ]);
        check("weld", &weld_cases, "e567642d97ce1914");

        let inner_cases = Value::Array(vec![
            inner_shells(&hollow_cube(), None, None),
            inner_shells(&hollow_cube(), Some(false), None),
            inner_shells(&hollow_cube(), None, Some(false)),
            inner_shells(&open_cube(), None, None),
            inner_shells(&cube10, None, None),
            inner_shells(&flap_mesh(), None, None),
        ]);
        check("innerShells", &inner_cases, "627b1eac8a1497df");

        let hollow = hollow_cube();
        let open = open_cube();
        let small = cube(0.5, 0.5, 0.5, 60.0, 0.0, 0.0);
        let insts_simp = json!([
            inst("a", &cube10, "p1", "Outer", "#ff0000"),
            inst("b", &cube3, "p2", "Inner", "#ff0000"),
            inst("c", &far, "p3", "Far", "#ff0000"),
            inst("d", &hollow, "p4", "Hollow", "#ff0000"),
            inst("e", &open, "p5", "Open", "#ff0000"),
            inst("s", &small, "p6", "Small", "#ff0000")
        ]);
        let simplify_cases = Value::Array(vec![
            simplify(&insts_simp, Some(&json!({"size": 64}))),
            simplify(&insts_simp, Some(&json!({"size": 64, "hidden": false}))),
            simplify(&insts_simp, Some(&json!({"size": 64, "smallerThan": 5}))),
            simplify(&insts_simp, Some(&json!({"size": 64, "hollows": false}))),
            simplify(&json!([]), Some(&json!({"size": 64}))),
            simplify(&json!([inst("h", &hollow, "p1", "Hollow", "#ff0000")]), Some(&json!({"size": 32}))),
        ]);
        check("simplify", &simplify_cases, "c52e2a2a4067da9d");

        let steps = |insts: &Value, opts: Value| -> Value {
            let mut yields: Vec<Value> = Vec::new();
            let mut cb = |done: usize, total: usize| {
                yields.push(jv::obj(vec![("done", jv::unum(done)), ("total", jv::unum(total))]));
            };
            let result = simplify_steps(insts, Some(&opts), Some(&mut cb));
            jv::obj(vec![("yields", Value::Array(yields)), ("result", result)])
        };
        check("stepsHidden", &steps(&insts_simp, json!({"size": 64})), "070abf5fe9f10928");
        check("stepsNoHidden", &steps(&insts_simp, json!({"size": 64, "hidden": false})), "8d017e93d504b080");
        check("stepsEmpty", &steps(&json!([]), json!({"size": 32})), "768a896e9c1e525d");

        // `joined` goes through cc-manifold (the JS takes the manifold-3d module as its M argument); checked here.
        let kept_one = json!([{"id": "a", "partId": "p1", "name": "Box", "color": "#ff0000", "positions": cube10.get("positions").cloned().unwrap(), "indices": cube10.get("indices").cloned().unwrap(), "open": false}]);
        let j = joined(&kept_one, None);
        assert_eq!(j.get("ok"), Some(&json!(true)), "joined cube: {j}");
        assert_eq!(j.get("pieces"), Some(&json!(1)), "joined cube pieces: {j}");
        assert_eq!(j.get("hollows"), Some(&json!(0)), "joined cube hollows: {j}");
        let j_open = joined(&json!([{"open": true, "name": "Open"}, {"open": true, "name": "Open"}]), None);
        assert_eq!(j_open, json!({"ok": false, "code": "not-solid", "names": ["Open"]}));
        assert!(bad.is_empty(), "{bad:?}");
    }
}
