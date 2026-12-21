//! mesh/bake-maps.js (0.14 MW.596 lane 2) — bake maps: the detail of a heavy mesh carried onto a simple one with UVs.
//! For each texel of the simple mesh's UV layer a ray is cast along the interpolated normal both ways to the detailed
//! mesh (a BoxTree over its triangles); the nearest hit gives the normal in the simple mesh's tangent space (OpenGL /
//! glTF), ambient occlusion (cosine-weighted rays over the hemisphere, the share blocked within aoDist) and the color
//! (the hit face's paint or its 'color' layer). Texels no triangle covers are filled outward `margin` pixels. Ported
//! from `modelcraft-v0.14.0/app/mesh/bake-maps.js`: BAKE, bakeError, bake_maps. The JS progress/pause awaits are
//! callbacks here (no page to keep alive): progress is called at the same ticks and cancel is checked at the same places.

use std::collections::HashMap;

use crate::bvh::BoxTree;
use crate::js;
use crate::jsmath::JsMath;
use crate::mesh_paint::linear_to_srgb;
use crate::mesh_ws::Mesh;

/// The bake limits and defaults (`BAKE`).
pub const BAKE_SIZE: (usize, usize) = (64, 4096);
pub const BAKE_RAYS: (usize, usize) = (1, 256);
pub const BAKE_MARGIN: (usize, usize) = (0, 64);
pub const BAKE_DEF_SIZE: usize = 1024;
pub const BAKE_DEF_RAYS: usize = 16;
pub const BAKE_DEF_MARGIN: usize = 8;
pub const BAKE_DEF_REACH: f64 = 0.1;
pub const BAKE_DEF_AODIST: f64 = 0.1;
const DEFAULT_COLOR: &str = "#c8c4bc";

/// Bake options (`opts`); None fields take the JS defaults.
#[derive(Clone, Debug)]
pub struct BakeOpts {
    pub size: Option<f64>,
    pub rays: Option<f64>,
    pub margin: Option<f64>,
    pub normal: Option<bool>,
    pub ao: Option<bool>,
    pub color: Option<bool>,
    pub reach: Option<f64>,
    pub ao_dist: Option<f64>,
    pub layer: Option<String>,
}
impl Default for BakeOpts {
    fn default() -> BakeOpts {
        BakeOpts { size: None, rays: None, margin: None, normal: None, ao: None, color: None, reach: None, ao_dist: None, layer: None }
    }
}

pub struct BakeOut {
    pub size: usize,
    pub normal: Option<Vec<u8>>,
    pub ao: Option<Vec<u8>>,
    pub color: Option<Vec<u8>>,
    pub covered: Vec<u8>,
    pub filled: Option<Vec<u8>>,
    pub hits: usize,
    pub texels: usize,
    pub cancelled: bool,
}

fn clamp_int(x: Option<f64>, lo: usize, hi: usize, d: usize) -> usize {
    match x {
        Some(v) if v.is_finite() => v.round().clamp(lo as f64, hi as f64) as usize,
        _ => d,
    }
}

/// A byte as a Uint8ClampedArray holds it: clamp 0…255, NaN → 0, ties to even.
fn u8c(v: f64) -> u8 {
    if v.is_nan() || v <= 0.0 {
        0
    } else if v >= 255.0 {
        255
    } else {
        v.round_ties_even() as u8
    }
}

fn hex2(h: &str) -> [f64; 3] {
    let s: String = h.chars().skip(1).take_while(|c| c.is_ascii_hexdigit()).collect();
    let n = i64::from_str_radix(&s, 16).unwrap_or(0);
    [((n >> 16) & 255) as f64, ((n >> 8) & 255) as f64, (n & 255) as f64]
}

fn resolve_paint(p: &str, paint: &dyn Fn(&str) -> Option<String>) -> [f64; 3] {
    let mut s = paint(p).or_else(|| Some(crate::paint::paint_hex(p, &|_| None, &|_| None))).unwrap_or_else(|| DEFAULT_COLOR.to_string());
    if s.is_empty() {
        s = DEFAULT_COLOR.to_string();
    }
    hex2(&s)
}

fn mk(fill: [u8; 3], n: usize) -> Vec<u8> {
    let mut a = vec![0u8; n * 4];
    for i in 0..n {
        a[i * 4] = fill[0];
        a[i * 4 + 1] = fill[1];
        a[i * 4 + 2] = fill[2];
        a[i * 4 + 3] = 255;
    }
    a
}

/// `bakeError(low, high, opts)`: why a bake can't start, or None.
pub fn bake_error(low: &Mesh, high: &Mesh, layer: &str) -> Option<&'static str> {
    if std::ptr::eq(low, high) {
        return Some("same");
    }
    let layer = if layer.is_empty() { "uv" } else { layer };
    if !low.has_attr(layer) {
        return Some("no-uv");
    }
    if low.triangulate(false).n < 1 || high.triangulate(false).n < 1 {
        return Some("no-faces");
    }
    None
}

/// Möller–Trumbore against triangle i of the detailed mesh (positions in tp, 9 numbers each): (t, u, v).
fn tri_bake(tp: &[f64], i: usize, o: [f64; 3], d: [f64; 3], tmax: f64) -> Option<(f64, f64, f64)> {
    let a = i * 9;
    let g = |k: usize| tp.get(a + k).copied().unwrap_or(0.0);
    let (e1x, e1y, e1z) = (g(3) - g(0), g(4) - g(1), g(5) - g(2));
    let (e2x, e2y, e2z) = (g(6) - g(0), g(7) - g(1), g(8) - g(2));
    let (px, py, pz) = (d[1] * e2z - d[2] * e2y, d[2] * e2x - d[0] * e2z, d[0] * e2y - d[1] * e2x);
    let det = e1x * px + e1y * py + e1z * pz;
    if det.abs() < 1e-300 {
        return None;
    }
    let iv = 1.0 / det;
    let (tx, ty, tz) = (o[0] - g(0), o[1] - g(1), o[2] - g(2));
    let u = (tx * px + ty * py + tz * pz) * iv;
    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
        return None;
    }
    let (qx, qy, qz) = (ty * e1z - tz * e1y, tz * e1x - tx * e1z, tx * e1y - ty * e1x);
    let v = (d[0] * qx + d[1] * qy + d[2] * qz) * iv;
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return None;
    }
    let t = (e2x * qx + e2y * qy + e2z * qz) * iv;
    if !(0.0..=tmax).contains(&t) {
        return None;
    }
    Some((t, u, v))
}

fn nearest_bake(tree: &BoxTree, tp: &[f64], o: [f64; 3], d: [f64; 3], tmax: f64) -> Option<(usize, f64, f64, f64)> {
    let mut best: Option<(usize, f64, f64, f64)> = None;
    let mut lim = tmax;
    tree.ray(o, d, f64::INFINITY, |i| {
        if let Some((t, u, v)) = tri_bake(tp, i as usize, o, d, lim) {
            lim = t;
            best = Some((i as usize, t, u, v));
        }
        false
    });
    best
}

fn blocked_bake(tree: &BoxTree, tp: &[f64], o: [f64; 3], d: [f64; 3], tmax: f64, eps: f64) -> bool {
    let mut any = false;
    tree.ray(o, d, tmax, |i| {
        if let Some((t, _, _)) = tri_bake(tp, i as usize, o, d, tmax)
            && t > eps
        {
            any = true;
            return true;
        }
        false
    });
    any
}

/// `bakeMaps(low, high, opts)`: the maps (normal, ao, color — RGBA, rows top first), the covered/texel counts and the
/// cancellation flag. `paint(p)` resolves a face paint to '#rrggbb' (the JS `paintHex`; None falls back to `paint_hex`).
/// `cancel` cancels (checked at the same places as the JS `signal.cancelled`), `progress` hears the same fractions.
pub fn bake_maps(
    low: &Mesh,
    high: &Mesh,
    opts: &BakeOpts,
    paint: &dyn Fn(&str) -> Option<String>,
    cancel: Option<&dyn Fn() -> bool>,
    mut progress: Option<&mut dyn FnMut(f64)>,
) -> Result<BakeOut, &'static str> {
    let layer0 = opts.layer.as_deref().unwrap_or("");
    let layer = if layer0.is_empty() { "uv" } else { layer0 };
    if let Some(e) = bake_error(low, high, layer) {
        return Err(match e {
            "same" => "bake:same",
            "no-uv" => "bake:no-uv",
            _ => "bake:no-faces",
        });
    }
    let size = clamp_int(opts.size, BAKE_SIZE.0, BAKE_SIZE.1, BAKE_DEF_SIZE);
    let rays = clamp_int(opts.rays, BAKE_RAYS.0, BAKE_RAYS.1, BAKE_DEF_RAYS);
    let margin = clamp_int(opts.margin, BAKE_MARGIN.0, BAKE_MARGIN.1, BAKE_DEF_MARGIN);
    let has_n = opts.normal.unwrap_or(true);
    let has_a = opts.ao.unwrap_or(true);
    let has_c = opts.color.unwrap_or(true);

    // ---- the detailed mesh: triangles, smooth normals, colors, a tree
    let ht = high.triangulate(false);
    let hn = high.corner_normals(false);
    let hc = high.attr_array("color");
    let nt = ht.n;
    let mut tp = vec![0.0_f64; nt * 9];
    let mut tn = vec![0.0_f64; nt * 9];
    let mut tc = vec![0.0_f64; nt * 9];
    let mut boxes = vec![0.0_f64; nt * 6];
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut paint_rgb: HashMap<String, [f64; 3]> = HashMap::new();
    for i in 0..nt {
        let f = ht.face.get(i).copied().unwrap_or(-1);
        let pnt = high.face_paint(f);
        let key = pnt.clone().unwrap_or_default();
        let rgb = match paint_rgb.get(&key) {
            Some(c) => *c,
            None => {
                let c = match &pnt {
                    Some(p) => resolve_paint(p, paint),
                    None => hex2(DEFAULT_COLOR),
                };
                paint_rgb.insert(key.clone(), c);
                c
            }
        };
        for q in 0..3 {
            let h = ht.tri.get(i * 3 + q).copied().unwrap_or(0);
            let v = high.half_edge_vertex(h);
            let hp = high.pos(v);
            let o = i * 9 + q * 3;
            for k in 0..3 {
                tp[o + k] = hp[k];
                tn[o + k] = hn.get(h as usize * 3 + k).copied().unwrap_or(0.0) as f64;
                if hp[k] < lo[k] {
                    lo[k] = hp[k];
                }
                if hp[k] > hi[k] {
                    hi[k] = hp[k];
                }
            }
            let colored = hc.is_some_and(|c| {
                let o2 = h as usize * 4;
                (0..4).any(|k| c.get(o2 + k).copied().unwrap_or(0.0) != 0.0)
            });
            if let (true, Some(c)) = (colored, hc) {
                for k in 0..3 {
                    tc[o + k] = linear_to_srgb(c.get(h as usize * 4 + k).copied().unwrap_or(0.0).clamp(0.0, 1.0)) * 255.0;
                }
            } else {
                for k in 0..3 {
                    tc[o + k] = rgb[k];
                }
            }
        }
        for k in 0..3 {
            boxes[i * 6 + k] = tp[i * 9 + k].min(tp[i * 9 + 3 + k]).min(tp[i * 9 + 6 + k]);
            boxes[i * 6 + 3 + k] = tp[i * 9 + k].max(tp[i * 9 + 3 + k]).max(tp[i * 9 + 6 + k]);
        }
    }
    let d0 = js::hypot3(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
    let diag = if d0 == 0.0 { 1.0 } else { d0 };
    let tree = BoxTree::new(&boxes);
    let reach0 = opts.reach.unwrap_or(BAKE_DEF_REACH);
    let reach = (if reach0.is_finite() { reach0 } else { BAKE_DEF_REACH }).max(0.0) * diag;
    let aod0 = opts.ao_dist.unwrap_or(BAKE_DEF_AODIST);
    let ao_dist = ((if aod0.is_finite() { aod0 } else { BAKE_DEF_AODIST }) * diag).max(1e-9);
    let eps = diag * 1e-6;

    // ---- the simple mesh: triangles in UV space
    let lt = low.triangulate(false);
    let ln = low.corner_normals(false);
    let Some(uv) = low.attr_array(layer) else { return Err("bake:no-uv") };
    let low_paint = hex2(DEFAULT_COLOR);
    let n = size * size;
    let mut covered = vec![0u8; n];
    let mut o_normal = if has_n { Some(mk([128, 128, 255], n)) } else { None };
    let mut o_ao = if has_a { Some(mk([255, 255, 255], n)) } else { None };
    let mut o_color = if has_c { Some(mk([u8c(low_paint[0]), u8c(low_paint[1]), u8c(low_paint[2])], n)) } else { None };
    let mut hit_done = vec![0u8; n];
    let mut hits = 0usize;
    let mut texels = 0usize;
    let total_tris = lt.n;
    for ti in 0..total_tris {
        if cancel.is_some_and(|c| c()) {
            return Ok(BakeOut { size, normal: o_normal, ao: o_ao, color: o_color, covered, filled: None, hits, texels, cancelled: true });
        }
        let c = [
            lt.tri.get(ti * 3).copied().unwrap_or(0),
            lt.tri.get(ti * 3 + 1).copied().unwrap_or(0),
            lt.tri.get(ti * 3 + 2).copied().unwrap_or(0),
        ];
        let mut cuv = [[0.0_f64; 2]; 3];
        for (q, &h) in c.iter().enumerate() {
            cuv[q] = [uv.get(h as usize * 2).copied().unwrap_or(f64::NAN), uv.get(h as usize * 2 + 1).copied().unwrap_or(f64::NAN)];
        }
        let pp: [[f64; 3]; 3] =
            [low.pos(low.half_edge_vertex(c[0])), low.pos(low.half_edge_vertex(c[1])), low.pos(low.half_edge_vertex(c[2]))];
        let lf = lt.face.get(ti).copied().unwrap_or(-1);
        let lp = if lf >= 0 { low.face_paint(lf) } else { None };
        let lrgb = match &lp {
            Some(p) => resolve_paint(p, paint),
            None => low_paint,
        };
        let area = (cuv[1][0] - cuv[0][0]) * (cuv[2][1] - cuv[0][1]) - (cuv[2][0] - cuv[0][0]) * (cuv[1][1] - cuv[0][1]);
        let finite = cuv.iter().all(|p| p[0].is_finite() && p[1].is_finite());
        if !(area.abs() > 1e-14) || !finite {
            continue;
        }
        let e1 = [pp[1][0] - pp[0][0], pp[1][1] - pp[0][1], pp[1][2] - pp[0][2]];
        let e2 = [pp[2][0] - pp[0][0], pp[2][1] - pp[0][1], pp[2][2] - pp[0][2]];
        let du1 = cuv[1][0] - cuv[0][0];
        let dv1 = cuv[1][1] - cuv[0][1];
        let du2 = cuv[2][0] - cuv[0][0];
        let dv2 = cuv[2][1] - cuv[0][1];
        let r = 1.0 / (du1 * dv2 - du2 * dv1);
        let mut dpu = [0.0_f64; 3];
        let mut dpv = [0.0_f64; 3];
        for k in 0..3 {
            dpu[k] = (e1[k] * dv2 - e2[k] * dv1) * r;
            dpv[k] = (e2[k] * du1 - e1[k] * du2) * r;
        }
        let fminx = ((cuv[0][0].min(cuv[1][0]).min(cuv[2][0]) * size as f64) - 1.0).floor().max(0.0);
        let fmaxx = ((cuv[0][0].max(cuv[1][0]).max(cuv[2][0]) * size as f64) + 1.0).ceil().min((size - 1) as f64);
        let fminy = ((cuv[0][1].min(cuv[1][1]).min(cuv[2][1]) * size as f64) - 1.0).floor().max(0.0);
        let fmaxy = ((cuv[0][1].max(cuv[1][1]).max(cuv[2][1]) * size as f64) + 1.0).ceil().min((size - 1) as f64);
        if fmaxx < fminx || fmaxy < fminy {
            continue;
        }
        let (minx, maxx, miny, maxy) = (fminx as usize, fmaxx as usize, fminy as usize, fmaxy as usize);
        for py in miny..=maxy {
            for px in minx..=maxx {
                let u = (px as f64 + 0.5) / size as f64;
                let v = (py as f64 + 0.5) / size as f64;
                let w1 = ((u - cuv[0][0]) * dv2 - (v - cuv[0][1]) * du2) * (1.0 / (du1 * dv2 - du2 * dv1));
                let w2 = ((v - cuv[0][1]) * du1 - (u - cuv[0][0]) * dv1) * (1.0 / (du1 * dv2 - du2 * dv1));
                let w0 = 1.0 - w1 - w2;
                if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 {
                    continue;
                }
                let row = size - 1 - py;
                let idx = row * size + px;
                if covered[idx] == 0 {
                    texels += 1;
                }
                covered[idx] = 1;
                let mut o = [0.0_f64; 3];
                let mut nrm = [0.0_f64; 3];
                for k in 0..3 {
                    o[k] = pp[0][k] * w0 + pp[1][k] * w1 + pp[2][k] * w2;
                    nrm[k] = ln.get(c[0] as usize * 3 + k).copied().unwrap_or(0.0) as f64 * w0
                        + ln.get(c[1] as usize * 3 + k).copied().unwrap_or(0.0) as f64 * w1
                        + ln.get(c[2] as usize * 3 + k).copied().unwrap_or(0.0) as f64 * w2;
                }
                let nl0 = js::hypot3(nrm[0], nrm[1], nrm[2]);
                let nl = if nl0 == 0.0 { 1.0 } else { nl0 };
                for k in 0..3 {
                    nrm[k] /= nl;
                }
                let q = idx * 4;
                if let Some(col) = &mut o_color {
                    col[q] = u8c(lrgb[0]);
                    col[q + 1] = u8c(lrgb[1]);
                    col[q + 2] = u8c(lrgb[2]);
                }
                // the nearest hit either way along the normal
                let mut found = false;
                let mut ht = 0.0_f64;
                let mut hb = (0usize, 0.0_f64, 0.0_f64);
                for s in [1.0_f64, -1.0] {
                    let dir = [nrm[0] * s, nrm[1] * s, nrm[2] * s];
                    if let Some((bi, t, bu, bv)) = nearest_bake(&tree, &tp, o, dir, reach)
                        && (!found || t < ht)
                    {
                        found = true;
                        ht = t;
                        hb = (bi, bu, bv);
                    }
                }
                if !found {
                    continue;
                }
                if hit_done[idx] == 0 {
                    hit_done[idx] = 1;
                    hits += 1;
                }
                let (bi, hu, hv) = hb;
                let a = bi * 9;
                let w = 1.0 - hu - hv;
                let mut hn = [0.0_f64; 3];
                for k in 0..3 {
                    hn[k] = tn[a + k] * w + tn[a + 3 + k] * hu + tn[a + 6 + k] * hv;
                }
                let hl0 = js::hypot3(hn[0], hn[1], hn[2]);
                let hl = if hl0 == 0.0 { 1.0 } else { hl0 };
                for k in 0..3 {
                    hn[k] /= hl;
                }
                let q = idx * 4;
                if let Some(norm) = &mut o_normal {
                    // tangent frame: T from dP/du made square to the normal, B = N × T turned to follow dP/dv
                    let dd = dpu[0] * nrm[0] + dpu[1] * nrm[1] + dpu[2] * nrm[2];
                    let mut t3 = [dpu[0] - nrm[0] * dd, dpu[1] - nrm[1] * dd, dpu[2] - nrm[2] * dd];
                    let mut tl = js::hypot3(t3[0], t3[1], t3[2]);
                    if !(tl > 1e-30) {
                        let ax = if nrm[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                        t3 = [nrm[1] * ax[2] - nrm[2] * ax[1], nrm[2] * ax[0] - nrm[0] * ax[2], nrm[0] * ax[1] - nrm[1] * ax[0]];
                        tl = js::hypot3(t3[0], t3[1], t3[2]);
                    }
                    for k in 0..3 {
                        t3[k] /= tl;
                    }
                    let mut b3 = [nrm[1] * t3[2] - nrm[2] * t3[1], nrm[2] * t3[0] - nrm[0] * t3[2], nrm[0] * t3[1] - nrm[1] * t3[0]];
                    if b3[0] * dpv[0] + b3[1] * dpv[1] + b3[2] * dpv[2] < 0.0 {
                        b3 = [-b3[0], -b3[1], -b3[2]];
                    }
                    let nx = hn[0] * t3[0] + hn[1] * t3[1] + hn[2] * t3[2];
                    let ny = hn[0] * b3[0] + hn[1] * b3[1] + hn[2] * b3[2];
                    let nz = hn[0] * nrm[0] + hn[1] * nrm[1] + hn[2] * nrm[2];
                    norm[q] = u8c((nx * 0.5 + 0.5) * 255.0);
                    norm[q + 1] = u8c((ny * 0.5 + 0.5) * 255.0);
                    norm[q + 2] = u8c((nz.max(0.0) * 0.5 + 0.5) * 255.0);
                }
                if let Some(col) = &mut o_color {
                    for k in 0..3 {
                        col[q + k] = u8c(tc[a + k] * w + tc[a + 3 + k] * hu + tc[a + 6 + k] * hv);
                    }
                }
                if let Some(aoo) = &mut o_ao {
                    let mut hp = [0.0_f64; 3];
                    for k in 0..3 {
                        hp[k] = (tp[a + k] * w + tp[a + 3 + k] * hu + tp[a + 6 + k] * hv) + hn[k] * diag * 1e-5;
                    }
                    // a frame round the normal, turned a little differently at each texel so the sampling shows as
                    // noise, not bands
                    let ax = if hn[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                    let mut s0 = [hn[1] * ax[2] - hn[2] * ax[1], hn[2] * ax[0] - hn[0] * ax[2], hn[0] * ax[1] - hn[1] * ax[0]];
                    let sl = js::hypot3(s0[0], s0[1], s0[2]);
                    if sl != 0.0 {
                        for k in 0..3 {
                            s0[k] /= sl;
                        }
                    }
                    let s1 = [hn[1] * s0[2] - hn[2] * s0[1], hn[2] * s0[0] - hn[0] * s0[2], hn[0] * s0[1] - hn[1] * s0[0]];
                    let pxf = px as f64;
                    let pyf = py as f64;
                    let rot = (((pxf * 0.06711056 + pyf * 0.00583715) % 1.0 + 1.0) % 1.0) * 6.283185307179586
                        + ((pxf * pxf + pyf * pyf).sqrt() % 1.0);
                    let mut open = 0usize;
                    for s in 0..rays {
                        let rr = ((s as f64 + 0.5) / rays as f64).sqrt();
                        let ang = s as f64 * 2.399963229728653 + rot;
                        let lx = rr * ang.jcos();
                        let ly = rr * ang.jsin();
                        let lz = (1.0 - rr * rr).max(0.0).sqrt();
                        let dir = [
                            s0[0] * lx + s1[0] * ly + hn[0] * lz,
                            s0[1] * lx + s1[1] * ly + hn[1] * lz,
                            s0[2] * lx + s1[2] * ly + hn[2] * lz,
                        ];
                        if !blocked_bake(&tree, &tp, hp, dir, ao_dist, eps) {
                            open += 1;
                        }
                    }
                    let g = u8c((open as f64 / rays as f64) * 255.0);
                    aoo[q] = g;
                    aoo[q + 1] = g;
                    aoo[q + 2] = g;
                }
            }
        }
        if (ti + 1) % 64 == 0
            && let Some(p) = progress.as_mut()
        {
            (**p)(ti as f64 / total_tris as f64 * 0.9);
        }
    }
    // ---- margin: grow the covered texels outward, a pixel at a time
    let mut cov = covered.clone();
    for m in 0..margin {
        let mut next = cov.clone();
        let mut grew = false;
        for y in 0..size {
            for x in 0..size {
                let i = y * size + x;
                if cov[i] != 0 {
                    continue;
                }
                let mut from: Option<usize> = None;
                'outer: for dy in -1i64..=1 {
                    for dx in -1i64..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let xx = x as i64 + dx;
                        let yy = y as i64 + dy;
                        if xx >= 0 && yy >= 0 && (xx as usize) < size && (yy as usize) < size && cov[yy as usize * size + xx as usize] != 0
                        {
                            from = Some(yy as usize * size + xx as usize);
                            break 'outer;
                        }
                    }
                }
                if let Some(fr) = from {
                    for p in [&mut o_normal, &mut o_ao, &mut o_color] {
                        if let Some(p) = p {
                            p[i * 4] = p[fr * 4];
                            p[i * 4 + 1] = p[fr * 4 + 1];
                            p[i * 4 + 2] = p[fr * 4 + 2];
                        }
                    }
                    next[i] = 1;
                    grew = true;
                }
            }
        }
        cov = next;
        if !grew {
            break;
        }
        if m % 2 == 1 {
            if let Some(p) = progress.as_mut() {
                (**p)(0.9 + 0.1 * (m as f64 / margin as f64));
            }
            if cancel.is_some_and(|c| c()) {
                return Ok(BakeOut {
                    size,
                    normal: o_normal,
                    ao: o_ao,
                    color: o_color,
                    covered,
                    filled: None,
                    hits,
                    texels,
                    cancelled: true,
                });
            }
        }
    }
    if let Some(p) = progress.as_mut() {
        (**p)(1.0);
    }
    Ok(BakeOut { size, normal: o_normal, ao: o_ao, color: o_color, covered, filled: Some(cov), hits, texels, cancelled: false })
}
