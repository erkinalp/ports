//! mesh/paint.js (0.14 MW.140) — painting colors onto a mesh with a round brush. The colors are the mesh's `color` layer
//! (one per face corner, linear RGBA). Every write goes through the mesh, so a stroke is one undo step. Ported from
//! `modelcraft-v0.14.0/app/mesh/paint.js`: MODES/EDGES/WHITE, srgbToLinear/linearToSrgb, hexToColor/colorToHex,
//! cornerColor, standIn (a face's paint standing in for its corner colors, and `paintFromLinear` from io/ply.js), the
//! Painter (hit, refresh, strokeStart, fill, dab paint/blend/erase/smooth with soft/even/hard edges and X mirror, pick,
//! claim) and colorView. The brush's ray and neighbour search are the sculpt brush's (`mesh_sculpt`): the mesh is passed
//! alongside the Painter/Sculptor caches so the Color sculpt brush shares the same state.

use std::collections::HashMap;

use crate::js;
use crate::mesh_sculpt::{Hit, Sculptor};
use crate::mesh_ws::{AttrType, Domain, Mesh};

pub const MODES: [&str; 4] = ["paint", "blend", "smooth", "erase"];
pub const EDGES: [&str; 3] = ["soft", "even", "hard"];
pub const WHITE: [f64; 4] = [1.0, 1.0, 1.0, 1.0];

/// `srgbToLinear(c)`: one sRGB channel to linear.
pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
/// `linearToSrgb(c)`: one linear channel to sRGB.
pub fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}
/// '#rrggbb' (as a color field gives it) → linear [r, g, b, 1].
pub fn hex_to_color(hex: &str) -> [f64; 4] {
    let s: String = hex.chars().skip(1).take_while(|c| c.is_ascii_hexdigit()).collect();
    let n = i64::from_str_radix(&s, 16).unwrap_or(0);
    [
        srgb_to_linear(((n >> 16) & 255) as f64 / 255.0),
        srgb_to_linear(((n >> 8) & 255) as f64 / 255.0),
        srgb_to_linear((n & 255) as f64 / 255.0),
        1.0,
    ]
}
/// Linear [r, g, b, a] → '#rrggbb'.
pub fn color_to_hex(c: [f64; 4]) -> String {
    let mut s = String::from("#");
    for k in 0..3 {
        let v = (linear_to_srgb(c[k].clamp(0.0, 1.0)) * 255.0).round() as i32;
        s.push_str(&format!("{:02x}", v));
    }
    s
}
/// The nearest of 4,096 colours (4 bits a channel) as '#rrggbb', from linear RGB (io/ply.js `paintFromLinear`).
pub fn paint_from_linear(r: f64, g: f64, b: f64) -> String {
    let q = |c: f64| -> String {
        let v = (linear_to_srgb(c.clamp(0.0, 1.0)) * 15.0).round() as i32 * 17;
        format!("{:02x}", v)
    };
    format!("#{}{}{}", q(r), q(g), q(b))
}
/// Corner h of a color layer's array into out (4 numbers); a corner never written (all four zero) counts as white.
pub fn corner_color(a: &[f64], h: usize, out: &mut [f64; 4]) {
    let o = h * 4;
    for (k, slot) in out.iter_mut().enumerate() {
        *slot = a.get(o + k).copied().unwrap_or(0.0);
    }
    if out.iter().all(|x| *x == 0.0) {
        *out = [1.0, 1.0, 1.0, 1.0];
    }
}

/// Is face f's paint only a stand-in for its own corner colors? (A PLY import paints each face the nearest of 4,096
/// colors to its corners' mean.) Painting such a face takes the stand-in away.
pub fn stand_in(mesh: &Mesh, f: i32) -> bool {
    let Some(p) = mesh.face_paint(f) else { return false };
    let Some(a) = mesh.attr_array("color") else { return false };
    if !p.starts_with('#') {
        return false;
    }
    let cs = mesh.face_corners(f);
    let (mut r, mut g, mut b, mut n) = (0.0_f64, 0.0_f64, 0.0_f64, 0usize);
    let mut c = [0.0_f64; 4];
    for h in cs.iter().take(100000) {
        corner_color(a, *h as usize, &mut c);
        r += c[0];
        g += c[1];
        b += c[2];
        n += 1;
    }
    if n == 0 {
        return false;
    }
    let nf = n as f64;
    paint_from_linear(r / nf, g / nf, b / nf) == p.to_lowercase()
}

/// The per-corner cover state of the Paint/Erase modes: where the stroke found the corner and the strongest weight so
/// far (so a stroke lays one even coat however long it dwells).
#[derive(Clone, Debug)]
pub struct Cover {
    pub base: [f64; 4],
    pub k: f64,
}

/// One paint dab's settings.
#[derive(Clone, Debug)]
pub struct PaintDab {
    pub p: [f64; 3],
    pub r: f64,
    pub strength: f64,
    pub mode: String,
    pub color: Option<[f64; 4]>,
    pub edge: String,
    pub sym: String,
    pub face: Option<i32>,
    pub n: Option<[f64; 3]>,
}
impl Default for PaintDab {
    fn default() -> PaintDab {
        PaintDab {
            p: [0.0; 3],
            r: 0.0,
            strength: 1.0,
            mode: String::new(),
            color: None,
            edge: "soft".to_string(),
            sym: String::new(),
            face: None,
            n: None,
        }
    }
}

#[derive(Clone, Copy)]
struct Centre {
    p: [f64; 3],
    face: Option<i32>,
}

fn ensure_layer(mesh: &mut Mesh) {
    if !mesh.has_attr("color") {
        let _ = mesh.add_attr("color", Domain::Corner, 4, AttrType::F32, 1.0);
    }
}
fn read(mesh: &Mesh, h: i32) -> [f64; 4] {
    let mut out = [1.0_f64; 4];
    if let Some(a) = mesh.attr_array("color") {
        corner_color(a, h as usize, &mut out);
    }
    out
}
fn write(mesh: &mut Mesh, h: i32, c: [f64; 4]) -> usize {
    ensure_layer(mesh);
    // the layer is an f32 array in the JS: a written color is kept at f32 precision
    let cv = [(c[0] as f32) as f64, (c[1] as f32) as f64, (c[2] as f32) as f64, (c[3] as f32) as f64];
    let same = match mesh.attr_array("color") {
        Some(a) => {
            let o = h as usize * 4;
            (0..4).all(|q| a.get(o + q).copied().unwrap_or(f64::NAN) == cv[q])
        }
        None => false,
    };
    if same {
        return 0;
    }
    let _ = mesh.set_attr("color", h, &cv);
    1
}
fn claim(mesh: &mut Mesh, faces: &[i32]) {
    if !mesh.has_attr("color") {
        return;
    }
    let mut seen: Vec<i32> = Vec::new();
    for &f in faces {
        if seen.contains(&f) {
            continue;
        }
        seen.push(f);
        if stand_in(mesh, f) {
            mesh.set_face_mat(f, -1);
        }
    }
}

/// The brush's centres: the point, and its mirror across X when asked (on the middle line one does both sides).
fn centres(s: &Sculptor, mesh: &Mesh, at: &PaintDab) -> Vec<Centre> {
    let mut out = vec![Centre { p: at.p, face: at.face }];
    if at.sym == "x" && at.p[0].abs() > at.r * 0.05 {
        let p = [-at.p[0], at.p[1], at.p[2]];
        let mut face = None;
        if at.edge == "hard"
            && let Some(n) = at.n
        {
            // the face under the mirrored point, found by a short ray back onto it
            let nn = [-n[0], n[1], n[2]];
            let k = at.r * 0.5;
            face = s.hit(mesh, [p[0] + nn[0] * k, p[1] + nn[1] * k, p[2] + nn[2] * k], [-nn[0], -nn[1], -nn[2]]).map(|h| h.f);
        }
        out.push(Centre { p, face });
    }
    out
}

/// Faces whose middle is within r of p, and `under` (the face the pointer is on, however big it is).
fn faces_in(s: &Sculptor, mesh: &Mesh, p: [f64; 3], r: f64, under: Option<i32>) -> Vec<i32> {
    let mut seen: Vec<i32> = Vec::new();
    let mut out: Vec<i32> = Vec::new();
    if let Some(u) = under
        && u >= 0
        && !mesh.face_dead(u)
    {
        seen.push(u);
        out.push(u);
    }
    let sl = s.slack;
    let t = &s.tri;
    s.tree.box_query([p[0] - r - sl, p[1] - r - sl, p[2] - r - sl], [p[0] + r + sl, p[1] + r + sl, p[2] + r + sl], |i| {
        let f = t.face.get(i as usize).copied().unwrap_or(-1);
        if seen.contains(&f) {
            return false;
        }
        seen.push(f);
        let vs = mesh.face_verts(f);
        let (mut x, mut y, mut z) = (0.0_f64, 0.0_f64, 0.0_f64);
        for v in &vs {
            let q = mesh.pos(*v);
            x += q[0];
            y += q[1];
            z += q[2];
        }
        let n = vs.len().max(1) as f64;
        if js::hypot3(x / n - p[0], y / n - p[1], z / n - p[2]) <= r {
            out.push(f);
        }
        false
    });
    out
}

fn take_corner(out: &mut Vec<(i32, f64)>, h: i32, w: f64) {
    if let Some(e) = out.iter_mut().find(|(c, _)| *c == h) {
        if w > e.1 {
            e.1 = w;
        }
    } else if w > 0.0 {
        out.push((h, w));
    }
}

/// The corners the brush reaches → [(corner, weight)] (1 even and hard; the falloff for soft).
fn corners(s: &mut Sculptor, mesh: &Mesh, at: &PaintDab) -> Vec<(i32, f64)> {
    let mut out: Vec<(i32, f64)> = Vec::new();
    for c in centres(s, mesh, at) {
        if at.edge == "hard" {
            for f in faces_in(s, mesh, c.p, at.r, c.face) {
                for h in mesh.face_corners(f) {
                    take_corner(&mut out, h, 1.0);
                }
            }
        } else {
            let near = s.near(mesh, c.p, at.r);
            for (v, w) in near {
                if mesh.vertex_half_edge(v) < 0 {
                    continue;
                }
                let k = if at.edge == "even" { 1.0 } else { w };
                if k > 0.0 {
                    for h in mesh.outgoing_ro(v) {
                        take_corner(&mut out, h, k);
                    }
                }
            }
        }
    }
    out
}

/// One paint dab (paint/blend/erase/smooth) → corners changed. The shared core behind [`Painter::dab`] and the sculpt
/// Color brush.
pub fn paint_core(s: &mut Sculptor, cover: &mut HashMap<i32, Cover>, mesh: &mut Mesh, at: &PaintDab) -> usize {
    let mode = if at.mode.is_empty() { "paint" } else { at.mode.as_str() };
    if mode == "smooth" {
        return paint_smooth(s, mesh, at);
    }
    let list = corners(s, mesh, at);
    if list.is_empty() {
        return 0;
    }
    let st = at.strength.clamp(0.0, 1.0);
    let target = if mode == "erase" { WHITE } else { at.color.unwrap_or(WHITE) };
    let faces: Vec<i32> = list.iter().map(|(h, _)| mesh.half_edge_face(*h)).collect();
    claim(mesh, &faces);
    ensure_layer(mesh);
    let mut n = 0usize;
    for &(h, w) in &list {
        let k = st * w;
        let from;
        if mode == "blend" {
            from = read(mesh, h);
        } else {
            // Paint and Erase: the corner goes from where the stroke found it towards the color, as far as the
            // strongest dab
            let base = read(mesh, h);
            let e = cover.entry(h).or_insert(Cover { base, k: 0.0 });
            if k <= e.k {
                continue;
            }
            e.k = k;
            from = e.base;
        }
        let col = if k >= 1.0 {
            target
        } else {
            [
                from[0] + (target[0] - from[0]) * k,
                from[1] + (target[1] - from[1]) * k,
                from[2] + (target[2] - from[2]) * k,
                from[3] + (target[3] - from[3]) * k,
            ]
        };
        n += write(mesh, h, col);
    }
    n
}

fn val_of(val: &[(i32, [f64; 4])], v: i32) -> [f64; 4] {
    val.iter().find(|(k, _)| *k == v).map(|(_, x)| *x).unwrap_or([0.0; 4])
}
fn val_mut<'a>(val: &'a mut Vec<(i32, [f64; 4])>, v: i32) -> Option<&'a mut [f64; 4]> {
    val.iter_mut().find(|(k, _)| *k == v).map(|(_, x)| x)
}
fn delta_add(delta: &mut Vec<(i32, [f64; 4])>, v: i32, q: usize, d: f64) {
    if let Some(e) = delta.iter_mut().find(|(k, _)| *k == v) {
        e.1[q] += d;
    } else {
        let mut a = [0.0_f64; 4];
        a[q] = d;
        delta.push((v, a));
    }
}

/// Smooth: color flows along the mesh's edges between vertices under the brush, from the stronger to the weaker; what
/// one vertex gains the other loses, so the average color over the vertices stays what it was.
fn paint_smooth(s: &mut Sculptor, mesh: &mut Mesh, at: &PaintDab) -> usize {
    if !mesh.has_attr("color") {
        return 0;
    }
    let nb = s.nb.clone();
    let mut weight: Vec<(i32, f64)> = Vec::new();
    for c in centres(s, mesh, at) {
        let near = s.near(mesh, c.p, at.r);
        for (v, w) in near {
            let k = if at.edge == "soft" || at.edge.is_empty() { w } else { 1.0 };
            if mesh.vertex_half_edge(v) >= 0 {
                if let Some(e) = weight.iter_mut().find(|(vv, _)| *vv == v) {
                    if k > e.1 {
                        e.1 = k;
                    }
                } else if k > 0.0 {
                    weight.push((v, k));
                }
            }
        }
    }
    if weight.is_empty() {
        return 0;
    }
    let mut val: Vec<(i32, [f64; 4])> = Vec::new();
    let mut corners_of: Vec<(i32, Vec<i32>)> = Vec::new();
    for &(v, _) in &weight {
        let hs = mesh.outgoing_ro(v);
        let mut sum = [0.0_f64; 4];
        for &h in &hs {
            let c = read(mesh, h);
            for q in 0..4 {
                sum[q] += c[q];
            }
        }
        let len = hs.len().max(1) as f64;
        corners_of.push((v, hs));
        val.push((v, [sum[0] / len, sum[1] / len, sum[2] / len, sum[3] / len]));
    }
    let st = at.strength.clamp(0.0, 1.0);
    let mut changed: Vec<i32> = Vec::new();
    for _pass in 0..2 {
        let mut delta: Vec<(i32, [f64; 4])> = Vec::new();
        for &(v, wv) in &weight {
            let Some(nbv) = nb.get(v as usize) else { continue };
            for &u in nbv {
                if u <= v {
                    continue;
                }
                let Some(&(_, wu)) = weight.iter().find(|(k, _)| *k == u) else { continue };
                let nbu_len = nb.get(u as usize).map(|x| x.len()).unwrap_or(0).max(1);
                let g = (0.9 * st * wv.min(wu)) / nbv.len().max(1).max(nbu_len) as f64;
                if !(g > 0.0) {
                    continue;
                }
                let a = val_of(&val, v);
                let b = val_of(&val, u);
                for q in 0..4 {
                    let d = g * (b[q] - a[q]);
                    if d == 0.0 {
                        continue;
                    }
                    delta_add(&mut delta, v, q, d);
                    delta_add(&mut delta, u, q, -d);
                }
            }
        }
        for &(v, d) in &delta {
            if let Some(a) = val_mut(&mut val, v) {
                for q in 0..4 {
                    a[q] += d[q];
                }
            }
            if !changed.contains(&v) {
                changed.push(v);
            }
        }
    }
    let mut faces: Vec<i32> = Vec::new();
    for v in &changed {
        if let Some((_, hs)) = corners_of.iter().find(|(k, _)| k == v) {
            for &h in hs {
                let f = mesh.half_edge_face(h);
                if !faces.contains(&f) {
                    faces.push(f);
                }
            }
        }
    }
    claim(mesh, &faces);
    let mut n = 0usize;
    for v in &changed {
        let c = val_of(&val, *v);
        if let Some((_, hs)) = corners_of.iter().find(|(k, _)| *k == *v) {
            for &h in hs {
                n += write(mesh, h, c);
            }
        }
    }
    n
}

fn barycentric(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let w = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let d = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let (uu, uv, vv, wu, wv) = (d(u, u), d(u, v), d(v, v), d(w, u), d(w, v));
    let den = uu * vv - uv * uv;
    if den == 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let s = (vv * wu - uv * wv) / den;
    let t = (uu * wv - uv * wu) / den;
    [1.0 - s - t, s, t]
}

/// The Painter: a Sculptor's brush rays and neighbour search plus the paint cover map.
pub struct Painter {
    pub s: Sculptor,
    pub cover: HashMap<i32, Cover>,
}

impl Painter {
    /// `new Painter(mesh)`: the brush's ray and neighbour search are a Sculptor's.
    pub fn new(mesh: &Mesh) -> Painter {
        Painter { s: Sculptor::new(mesh), cover: HashMap::new() }
    }
    pub fn hit(&self, mesh: &Mesh, o: [f64; 3], d: [f64; 3]) -> Option<Hit> {
        self.s.hit(mesh, o, d)
    }
    pub fn refresh(&mut self, mesh: &Mesh) {
        self.s.refresh(mesh);
    }
    /// A new stroke: Paint lays one even coat per stroke, however long it dwells.
    pub fn stroke_start(&mut self) {
        self.cover.clear();
    }
    /// The color layer, added white on first use.
    pub fn layer(&mut self, mesh: &mut Mesh) {
        ensure_layer(mesh);
    }
    pub fn read(&self, mesh: &Mesh, h: i32) -> [f64; 4] {
        read(mesh, h)
    }
    pub fn write(&self, mesh: &mut Mesh, h: i32, c: [f64; 4]) -> usize {
        write(mesh, h, c)
    }
    /// Before faces are written: a face whose paint only stood in for its colors loses it.
    pub fn claim_faces(&self, mesh: &mut Mesh, faces: &[i32]) {
        claim(mesh, faces);
    }
    pub fn dab(&mut self, mesh: &mut Mesh, at: &PaintDab) -> usize {
        paint_core(&mut self.s, &mut self.cover, mesh, at)
    }
    /// Smooth: color flows along the mesh's edges between vertices under the brush.
    pub fn smooth(&mut self, mesh: &mut Mesh, at: &PaintDab) -> usize {
        paint_smooth(&mut self.s, mesh, at)
    }
    /// Color every corner of `faces` (all faces when None).
    pub fn fill(&mut self, mesh: &mut Mesh, faces: Option<&[i32]>, color: [f64; 4]) -> usize {
        let list: Vec<i32> = match faces {
            Some(l) => l.to_vec(),
            None => (0..mesh.nf as i32).filter(|&f| !mesh.face_dead(f)).collect(),
        };
        claim(mesh, &list);
        ensure_layer(mesh);
        let mut n = 0usize;
        for f in list {
            if !mesh.face_dead(f) {
                for h in mesh.face_corners(f) {
                    n += write(mesh, h, color);
                }
            }
        }
        n
    }
    /// The color at a hit: blended across the triangle of face `f` that holds `p`, as it is drawn.
    pub fn pick(&self, mesh: &Mesh, f: i32, p: [f64; 3]) -> [f64; 4] {
        if !mesh.has_attr("color") {
            return [1.0, 1.0, 1.0, 1.0];
        }
        let t = &self.s.tri;
        let mut best: Option<(f64, [i32; 3], [f64; 3])> = None;
        for i in 0..t.n {
            if t.face.get(i).copied().unwrap_or(-1) != f {
                continue;
            }
            let hs = [
                t.tri.get(i * 3).copied().unwrap_or(0),
                t.tri.get(i * 3 + 1).copied().unwrap_or(0),
                t.tri.get(i * 3 + 2).copied().unwrap_or(0),
            ];
            let pos = |h: i32| mesh.pos(mesh.half_edge_vertex(h));
            let (a, b, c) = (pos(hs[0]), pos(hs[1]), pos(hs[2]));
            let w = barycentric(p, a, b, c);
            let out = w[0].min(w[1]).min(w[2]);
            if best.as_ref().is_none_or(|x| out > x.0) {
                best = Some((out, hs, w));
            }
        }
        let Some((_, hs, w)) = best else { return [1.0, 1.0, 1.0, 1.0] };
        let w = [w[0].max(0.0), w[1].max(0.0), w[2].max(0.0)];
        let sum = w[0] + w[1] + w[2];
        let sum = if sum == 0.0 { 1.0 } else { sum };
        let mut res = [0.0_f64; 4];
        for (i, &h) in hs.iter().enumerate() {
            let c = read(mesh, h);
            for q in 0..4 {
                res[q] += (c[q] * w[i]) / sum;
            }
        }
        res
    }
}

/// What the view shows of a mesh's colors: `show` is 'over' (times the material), 'alone' (on plain white) or 'off'.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColorShow {
    Over,
    Alone,
    Off,
}
impl ColorShow {
    pub fn from_str(s: &str) -> ColorShow {
        match s {
            "alone" => ColorShow::Alone,
            "off" => ColorShow::Off,
            _ => ColorShow::Over,
        }
    }
}

/// What the view needs to draw a mesh's colors (MESH_HOOKS.colors): null when there is nothing to draw.
pub struct ColorView<'a> {
    pub alone: bool,
    mesh: &'a Mesh,
}
impl ColorView<'_> {
    /// Is face f to be shown on plain white (alone, or a stand-in paint)?
    pub fn white(&self, f: i32) -> bool {
        self.alone || stand_in(self.mesh, f)
    }
    /// The corner color at half-edge h (never written counts as white).
    pub fn at(&self, h: i32) -> [f64; 4] {
        let mut out = [1.0_f64; 4];
        if let Some(a) = self.mesh.attr_array("color") {
            corner_color(a, h as usize, &mut out);
        }
        out
    }
}
/// `colorView(mesh, show)`: null when show is 'off' or there is no color layer.
pub fn color_view(mesh: &Mesh, show: ColorShow) -> Option<ColorView<'_>> {
    if show == ColorShow::Off || !mesh.has_attr("color") {
        return None;
    }
    Some(ColorView { alone: show == ColorShow::Alone, mesh })
}
