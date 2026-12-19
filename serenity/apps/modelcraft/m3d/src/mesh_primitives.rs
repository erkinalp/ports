//! mesh/primitives.js (0.7 MD.2): meshes to start from — plane, grid, cube, circle, cylinder, cone, UV sphere, ico
//! sphere and torus, metres, Z up, centred on the origin (solids stand on z = 0), each with a 'uv' layer and sharp
//! edges where a solid's faces meet at a crease. Ported from `modelcraft-v0.14.0/app/mesh/primitives.js`.

use std::collections::HashMap;

use crate::mesh_ws::{AttrType, Domain, FL_SHARP, Mesh};

pub const PRIMITIVES: [&str; 9] = ["plane", "grid", "cube", "circle", "cylinder", "cone", "uvsphere", "icosphere", "torus"];

fn clamp_int(x: Option<f64>, lo: f64, hi: f64, d: f64) -> usize {
    match x {
        Some(v) if v.is_finite() => v.round().clamp(lo, hi) as usize,
        _ => d as usize,
    }
}
fn clamp_num(x: Option<f64>, lo: f64, hi: f64, d: f64) -> f64 {
    match x {
        Some(v) if v.is_finite() && v > 0.0 => v.clamp(lo, hi),
        _ => d,
    }
}

fn build(pts: &[[f64; 3]], faces: &[Vec<i32>], uvs: Option<&[Vec<[f64; 2]>]>, sharp_deg: f64) -> Result<Mesh, &'static str> {
    let mut m = Mesh::new();
    let p: Vec<f64> = pts.iter().flat_map(|q| q.iter().copied()).collect();
    let fc: Vec<i32> = faces.iter().map(|f| f.len() as i32).collect();
    let fi: Vec<i32> = faces.iter().flatten().copied().collect();
    let keep = m.bulk(&p, pts.len(), &fc, &fi)?;
    if let Some(uvs) = uvs {
        m.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0)?;
        let mut c = 0usize;
        for (i, f) in faces.iter().enumerate() {
            let uv = uvs.get(i);
            for k in 0..f.len() {
                let h = keep.corner_of[c];
                if h >= 0
                    && let Some(uv) = uv
                {
                    m.set_attr("uv", h, &[uv[k][0], uv[k][1]])?;
                }
                c += 1;
            }
        }
    }
    if sharp_deg > 0.0 {
        let lim = (sharp_deg * core::f64::consts::PI / 180.0).cos();
        for h in 0..m.nh {
            let t = m.half_edge_twin(h as i32);
            if t < 0 || t < h as i32 {
                continue;
            }
            let a = m.face_normal(m.half_edge_face(h as i32));
            let b = m.face_normal(m.half_edge_face(t));
            if a[0] * b[0] + a[1] * b[1] + a[2] * b[2] < lim {
                m.or_half_edge_flag(h as i32, FL_SHARP);
                m.or_half_edge_flag(t, FL_SHARP);
            }
        }
    }
    Ok(m)
}

/// `makePrimitive(name, opts)`: opts are size/x/y/r/h/segs/rings/subdiv/R/ring/fill as the JS object.
#[derive(Clone, Default)]
pub struct PrimOpts {
    pub size: Option<f64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub r: Option<f64>,
    pub h: Option<f64>,
    pub segs: Option<f64>,
    pub rings: Option<f64>,
    pub subdiv: Option<f64>,
    pub big_r: Option<f64>,
    pub ring: Option<f64>,
    pub fill_fan: bool,
}

pub fn make_primitive(name: &str, o: &PrimOpts) -> Result<Mesh, &'static str> {
    match name {
        "plane" => {
            let s = clamp_num(o.size, 1e-4, 1e5, 2.0) / 2.0;
            build(
                &[[-s, -s, 0.0], [s, -s, 0.0], [s, s, 0.0], [-s, s, 0.0]],
                &[vec![0, 1, 2, 3]],
                Some(&[vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]]),
                0.0,
            )
        }
        "grid" => {
            let s = clamp_num(o.size, 1e-4, 1e5, 2.0);
            let nx = clamp_int(o.x, 1.0, 1000.0, 10.0);
            let ny = clamp_int(o.y, 1.0, 1000.0, nx as f64);
            let mut pts = Vec::new();
            let mut faces = Vec::new();
            let mut uvs = Vec::new();
            for j in 0..=ny {
                for i in 0..=nx {
                    pts.push([(i as f64 / nx as f64 - 0.5) * s, (j as f64 / ny as f64 - 0.5) * s, 0.0]);
                }
            }
            for j in 0..ny {
                for i in 0..nx {
                    let a = (j * (nx + 1) + i) as i32;
                    faces.push(vec![a, a + 1, a + nx as i32 + 2, a + nx as i32 + 1]);
                    let (u0, u1, v0, v1) =
                        (i as f64 / nx as f64, (i + 1) as f64 / nx as f64, j as f64 / ny as f64, (j + 1) as f64 / ny as f64);
                    uvs.push(vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]]);
                }
            }
            build(&pts, &faces, Some(&uvs), 0.0)
        }
        "cube" => {
            let s = clamp_num(o.size, 1e-4, 1e5, 2.0);
            let h = s / 2.0;
            let pts = [[-h, -h, 0.0], [h, -h, 0.0], [h, h, 0.0], [-h, h, 0.0], [-h, -h, s], [h, -h, s], [h, h, s], [-h, h, s]];
            let faces = vec![vec![0, 3, 2, 1], vec![4, 5, 6, 7], vec![0, 1, 5, 4], vec![1, 2, 6, 5], vec![2, 3, 7, 6], vec![3, 0, 4, 7]];
            let sq = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            let uvs = vec![sq; faces.len()];
            build(&pts, &faces, Some(&uvs), 30.0)
        }
        "circle" => {
            let r = clamp_num(o.r, 1e-4, 1e5, 1.0);
            let n = clamp_int(o.segs, 3.0, 1024.0, 32.0);
            let mut pts = Vec::new();
            let mut uv = Vec::new();
            for i in 0..n {
                let a = 2.0 * core::f64::consts::PI * i as f64 / n as f64;
                pts.push([r * a.cos(), r * a.sin(), 0.0]);
                uv.push([0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]);
            }
            if o.fill_fan {
                pts.push([0.0, 0.0, 0.0]);
                let mut faces = Vec::new();
                let mut uvs = Vec::new();
                for i in 0..n {
                    let j = (i + 1) % n;
                    faces.push(vec![n as i32, i as i32, j as i32]);
                    uvs.push(vec![[0.5, 0.5], uv[i], uv[j]]);
                }
                build(&pts, &faces, Some(&uvs), 0.0)
            } else {
                let ring: Vec<i32> = (0..n as i32).collect();
                build(&pts, &[ring], Some(&[uv]), 0.0)
            }
        }
        "cylinder" | "cone" => {
            let r = clamp_num(o.r, 1e-4, 1e5, 1.0);
            let hh = clamp_num(o.h, 1e-4, 1e5, 2.0);
            let n = clamp_int(o.segs, 3.0, 1024.0, 32.0);
            let cone = name == "cone";
            let mut pts = Vec::new();
            let mut faces = Vec::new();
            let mut uvs = Vec::new();
            for i in 0..n {
                let a = 2.0 * core::f64::consts::PI * i as f64 / n as f64;
                pts.push([r * a.cos(), r * a.sin(), 0.0]);
            }
            if cone {
                pts.push([0.0, 0.0, hh]);
            } else {
                for i in 0..n {
                    let a = 2.0 * core::f64::consts::PI * i as f64 / n as f64;
                    pts.push([r * a.cos(), r * a.sin(), hh]);
                }
            }
            let cap_uv = |i: usize| -> [f64; 2] {
                let a = 2.0 * core::f64::consts::PI * i as f64 / n as f64;
                [0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]
            };
            let mut ring_rev: Vec<i32> = (0..n as i32).collect();
            ring_rev.reverse();
            faces.push(ring_rev.clone());
            uvs.push(ring_rev.iter().map(|&i| cap_uv(i as usize)).collect());
            if cone {
                for i in 0..n {
                    let j = (i + 1) % n;
                    faces.push(vec![i as i32, j as i32, n as i32]);
                    uvs.push(vec![[i as f64 / n as f64, 0.0], [(i + 1) as f64 / n as f64, 0.0], [(i as f64 + 0.5) / n as f64, 1.0]]);
                }
            } else {
                let top: Vec<i32> = (0..n as i32).map(|i| n as i32 + i).collect();
                faces.push(top);
                uvs.push((0..n).map(cap_uv).collect());
                for i in 0..n {
                    let j = (i + 1) % n;
                    faces.push(vec![i as i32, j as i32, n as i32 + j as i32, n as i32 + i as i32]);
                    uvs.push(vec![
                        [i as f64 / n as f64, 0.0],
                        [(i + 1) as f64 / n as f64, 0.0],
                        [(i + 1) as f64 / n as f64, 1.0],
                        [i as f64 / n as f64, 1.0],
                    ]);
                }
            }
            let mut m = build(&pts, &faces, Some(&uvs), 0.0)?;
            for h in 0..m.nh {
                let t = m.half_edge_twin(h as i32);
                if t < 0 {
                    continue;
                }
                let cap_a = m.face_size(m.half_edge_face(h as i32)) == n;
                let cap_b = m.face_size(m.half_edge_face(t)) == n;
                if cap_a != cap_b {
                    m.or_half_edge_flag(h as i32, FL_SHARP);
                }
            }
            Ok(m)
        }
        "uvsphere" => {
            let r = clamp_num(o.r, 1e-4, 1e5, 1.0);
            let n = clamp_int(o.segs, 3.0, 512.0, 32.0);
            let k = clamp_int(o.rings, 2.0, 512.0, 16.0);
            let mut pts = vec![[0.0, 0.0, 0.0]];
            for j in 1..k {
                let th = core::f64::consts::PI * j as f64 / k as f64;
                for i in 0..n {
                    let ph = 2.0 * core::f64::consts::PI * i as f64 / n as f64;
                    pts.push([r * th.sin() * ph.cos(), r * th.sin() * ph.sin(), r - r * th.cos()]);
                }
            }
            pts.push([0.0, 0.0, 2.0 * r]);
            let top = pts.len() - 1;
            let at = |j: usize, i: usize| -> i32 { (1 + (j - 1) * n + (i % n)) as i32 };
            let mut faces = Vec::new();
            let mut uvs = Vec::new();
            for i in 0..n {
                faces.push(vec![0, at(1, i + 1), at(1, i)]);
                uvs.push(vec![
                    [(i as f64 + 0.5) / n as f64, 0.0],
                    [(i + 1) as f64 / n as f64, 1.0 / k as f64],
                    [i as f64 / n as f64, 1.0 / k as f64],
                ]);
            }
            for j in 1..k - 1 {
                for i in 0..n {
                    faces.push(vec![at(j, i), at(j, i + 1), at(j + 1, i + 1), at(j + 1, i)]);
                    uvs.push(vec![
                        [i as f64 / n as f64, j as f64 / k as f64],
                        [(i + 1) as f64 / n as f64, j as f64 / k as f64],
                        [(i + 1) as f64 / n as f64, (j + 1) as f64 / k as f64],
                        [i as f64 / n as f64, (j + 1) as f64 / k as f64],
                    ]);
                }
            }
            for i in 0..n {
                faces.push(vec![top as i32, at(k - 1, i), at(k - 1, i + 1)]);
                uvs.push(vec![
                    [(i as f64 + 0.5) / n as f64, 1.0],
                    [i as f64 / n as f64, (k - 1) as f64 / k as f64],
                    [(i + 1) as f64 / n as f64, (k - 1) as f64 / k as f64],
                ]);
            }
            build(&pts, &faces, Some(&uvs), 0.0)
        }
        "icosphere" => {
            let r = clamp_num(o.r, 1e-4, 1e5, 1.0);
            let sub = clamp_int(o.subdiv, 0.0, 6.0, 2.0);
            let g = (1.0 + 5.0_f64.sqrt()) / 2.0;
            let mut pts: Vec<[f64; 3]> = vec![
                [-1.0, g, 0.0],
                [1.0, g, 0.0],
                [-1.0, -g, 0.0],
                [1.0, -g, 0.0],
                [0.0, -1.0, g],
                [0.0, 1.0, g],
                [0.0, -1.0, -g],
                [0.0, 1.0, -g],
                [g, 0.0, -1.0],
                [g, 0.0, 1.0],
                [-g, 0.0, -1.0],
                [-g, 0.0, 1.0],
            ];
            let mut faces: Vec<[usize; 3]> = vec![
                [0, 11, 5],
                [0, 5, 1],
                [0, 1, 7],
                [0, 7, 10],
                [0, 10, 11],
                [1, 5, 9],
                [5, 11, 4],
                [11, 10, 2],
                [10, 7, 6],
                [7, 1, 8],
                [3, 9, 4],
                [3, 4, 2],
                [3, 2, 6],
                [3, 6, 8],
                [3, 8, 9],
                [4, 9, 5],
                [2, 4, 11],
                [6, 2, 10],
                [8, 6, 7],
                [9, 8, 1],
            ];
            let unit = |p: [f64; 3]| -> [f64; 3] {
                let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                if l > 0.0 { [p[0] / l, p[1] / l, p[2] / l] } else { p }
            };
            for p in pts.iter_mut() {
                *p = unit(*p);
            }
            for _ in 0..sub {
                let mut mid: HashMap<(usize, usize), usize> = HashMap::new();
                let mut next: Vec<[usize; 3]> = Vec::new();
                for &[a, b, c] in &faces {
                    let mp = |a: usize, b: usize, pts: &mut Vec<[f64; 3]>, mid: &mut HashMap<(usize, usize), usize>| -> usize {
                        let k = if a < b { (a, b) } else { (b, a) };
                        if let Some(&i) = mid.get(&k) {
                            return i;
                        }
                        let q = [(pts[a][0] + pts[b][0]) / 2.0, (pts[a][1] + pts[b][1]) / 2.0, (pts[a][2] + pts[b][2]) / 2.0];
                        pts.push(unit(q));
                        let i = pts.len() - 1;
                        mid.insert(k, i);
                        i
                    };
                    let ab = mp(a, b, &mut pts, &mut mid);
                    let bc = mp(b, c, &mut pts, &mut mid);
                    let ca = mp(c, a, &mut pts, &mut mid);
                    next.push([a, ab, ca]);
                    next.push([b, bc, ab]);
                    next.push([c, ca, bc]);
                    next.push([ab, bc, ca]);
                }
                faces = next;
            }
            let p: Vec<[f64; 3]> = pts.iter().map(|q| [q[0] * r, q[1] * r, q[2] * r + r]).collect();
            let f: Vec<Vec<i32>> = faces.iter().map(|t| t.iter().map(|&i| i as i32).collect()).collect();
            let uvs: Vec<Vec<[f64; 2]>> = faces
                .iter()
                .map(|t| {
                    t.iter()
                        .map(|&i| {
                            let a = pts[i];
                            [
                                0.5 + a[1].atan2(a[0]) / (2.0 * core::f64::consts::PI),
                                0.5 + a[2].clamp(-1.0, 1.0).asin() / core::f64::consts::PI,
                            ]
                        })
                        .collect()
                })
                .collect();
            build(&p, &f, Some(&uvs), 0.0)
        }
        "torus" => {
            let big = clamp_num(o.big_r, 1e-4, 1e5, 1.0);
            let rr = clamp_num(o.r, 1e-5, 1e5, 0.25);
            let n = clamp_int(o.segs, 3.0, 512.0, 48.0);
            let k = clamp_int(o.ring, 3.0, 512.0, 12.0);
            let mut pts = Vec::new();
            let mut faces = Vec::new();
            let mut uvs = Vec::new();
            for i in 0..n {
                let a = 2.0 * core::f64::consts::PI * i as f64 / n as f64;
                for j in 0..k {
                    let b = 2.0 * core::f64::consts::PI * j as f64 / k as f64;
                    let w = big + rr * b.cos();
                    pts.push([w * a.cos(), w * a.sin(), rr + rr * b.sin()]);
                }
            }
            let at = |i: usize, j: usize| -> i32 { ((i % n) * k + (j % k)) as i32 };
            for i in 0..n {
                for j in 0..k {
                    faces.push(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                    uvs.push(vec![
                        [i as f64 / n as f64, j as f64 / k as f64],
                        [(i + 1) as f64 / n as f64, j as f64 / k as f64],
                        [(i + 1) as f64 / n as f64, (j + 1) as f64 / k as f64],
                        [i as f64 / n as f64, (j + 1) as f64 / k as f64],
                    ]);
                }
            }
            build(&pts, &faces, Some(&uvs), 0.0)
        }
        _ => Err("makePrimitive: unknown"),
    }
}
