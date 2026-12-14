//! shapes-shelf-place.js (0.14 MW.445, lane 2) — shapeMesh, the placing matrix, the shelf's icon faces and typed sizes.
//! Ported from `modelcraft-v0.14.0/app/shapes-shelf-place.js`.

use std::collections::HashMap;

use crate::shapeshelf::{Param, Shape, clamp_sizes, shape_sizes};
use crate::vec::{M4, P3, cross, dot, norm, sub};

/// A Mesh from a recipe's {pts, faces} (outward polygon faces, closed): the points and faces as given, with the face
/// count the mesh carries (`m.nf` in the JS).
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeMesh {
    pub pts: Vec<P3>,
    pub faces: Vec<Vec<usize>>,
    pub nf: usize,
}

pub fn shape_mesh(solid: &Shape) -> ShapeMesh {
    ShapeMesh { pts: solid.pts.clone(), faces: solid.faces.clone(), nf: solid.faces.len() }
}

fn unit(a: P3) -> P3 {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Column-major 4x4 that stands a shape on point p with its up (z) along n: the shape's x follows hintX as far as n allows.
pub fn place_matrix(p: P3, n: P3, hint_x: Option<P3>) -> M4 {
    let hint_x = hint_x.unwrap_or([1.0, 0.0, 0.0]);
    let nn = unit(n);
    let d = hint_x[0] * nn[0] + hint_x[1] * nn[1] + hint_x[2] * nn[2];
    let mut u = [hint_x[0] - d * nn[0], hint_x[1] - d * nn[1], hint_x[2] - d * nn[2]];
    if (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt() < 1e-9 {
        let alt = if nn[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
        let da = alt[0] * nn[0] + alt[1] * nn[1] + alt[2] * nn[2];
        u = [alt[0] - da * nn[0], alt[1] - da * nn[1], alt[2] - da * nn[2]];
    }
    let u = unit(u);
    let v = cross(nn, u);
    [u[0], u[1], u[2], 0.0, v[0], v[1], v[2], 0.0, nn[0], nn[1], nn[2], 0.0, p[0], p[1], p[2], 1.0]
}

#[derive(Clone, Debug, PartialEq)]
pub struct IconFace {
    pub depth: f64,
    pub shade: f64,
    pub loop_: Vec<[f64; 2]>,
}

/// The faces to draw as a small picture, far to near, each {loop: [[x, y]], shade}: looked at from the front right and
/// above, back faces left out, the box fitted to 0..1.
pub fn icon_faces(solid: &Shape) -> Vec<IconFace> {
    let view = unit([1.0, -1.2, 0.9]);
    let light = unit([0.4, -0.6, 1.0]);
    let r = unit([view[1], -view[0], 0.0]);
    let up = cross(view, r);
    let sc = |q: P3| -> [f64; 2] { [dot(q, r), dot(q, up)] };
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for q in &solid.pts {
        let s = sc(*q);
        x0 = x0.min(s[0]);
        x1 = x1.max(s[0]);
        y0 = y0.min(s[1]);
        y1 = y1.max(s[1]);
    }
    let k = 1.0 / (x1 - x0).max(y1 - y0).max(1e-300);
    let k = if k.is_finite() { k } else { 1.0 };
    let ox = (1.0 - (x1 - x0) * k) / 2.0;
    let oy = (1.0 - (y1 - y0) * k) / 2.0;
    let mut out: Vec<IconFace> = Vec::new();
    for f in &solid.faces {
        let mut nn = [0.0; 3];
        let mut c = [0.0; 3];
        for i in 0..f.len() {
            let a = solid.pts.get(f[i]).copied().unwrap_or([0.0; 3]);
            let b = solid.pts.get(f[(i + 1) % f.len()]).copied().unwrap_or([0.0; 3]);
            nn[0] += (a[1] - b[1]) * (a[2] + b[2]);
            nn[1] += (a[2] - b[2]) * (a[0] + b[0]);
            nn[2] += (a[0] - b[0]) * (a[1] + b[1]);
            c[0] += a[0];
            c[1] += a[1];
            c[2] += a[2];
        }
        let n = unit(nn);
        if dot(n, view) <= 0.0 {
            continue;
        }
        let depth = dot(c, view) / f.len() as f64;
        let shade = 0.4 + 0.6 * dot(n, light).max(0.0);
        let lp: Vec<[f64; 2]> = f
            .iter()
            .map(|i| {
                let s = sc(solid.pts.get(*i).copied().unwrap_or([0.0; 3]));
                [ox + (s[0] - x0) * k, oy + (y1 - s[1]) * k]
            })
            .collect();
        out.push(IconFace { depth, shade, loop_: lp });
    }
    out.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(core::cmp::Ordering::Equal));
    out
}

/// Each typed text read by parse(text, param) (None = not a number), the result forced into its limits by clampSizes.
pub fn typed_sizes(
    id: &str,
    fields: &HashMap<String, String>,
    parse: &dyn Fn(&str, &Param) -> Option<f64>,
) -> (Option<HashMap<String, f64>>, Vec<String>) {
    let list = shape_sizes(id).unwrap_or_default();
    let mut raw: HashMap<String, f64> = HashMap::new();
    let mut errors: Vec<String> = Vec::new();
    for p in &list {
        let Some(v) = fields.get(p.k) else { continue };
        match parse(v, p).filter(|v| v.is_finite()) {
            Some(v) => {
                raw.insert(p.k.to_string(), v);
            }
            None => errors.push(p.k.to_string()),
        }
    }
    (clamp_sizes(id, Some(&raw)), errors)
}

// keep the normaliser used by the icon's screen axes
#[allow(dead_code)]
fn _keep(p: P3, q: P3) -> P3 {
    let _ = (norm(p), sub(p, q));
    p
}
