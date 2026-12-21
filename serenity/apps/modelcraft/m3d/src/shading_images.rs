//! shading/images.js (0.7 MT.1) — the pictures a material graph reads, made ready for both bakes: every one becomes the
//! same IMG_SIZE × IMG_SIZE RGBA8 array (rows bottom-up, v = 0 first), so the JS reference and the WGSL bake sample
//! identical bytes. Ported here: IMG_SIZE, resample (area average down, bilinear up, wrapping) and image_keys (the
//! picture keys a graph's nodes name). libraryImage (render/textures.js) and decodeImage (page only) are not ported here.

use serde_json::Value;

use crate::js;
use crate::shading_nodes::{Img, node_type};

/// 512 (= RENDER-SPEC § 6.6's layer size).
pub const IMG_SIZE: usize = 512;

/// `resample(src, flipRows)`: area average down, bilinear up, wrapping; always IMG_SIZE × IMG_SIZE.
pub fn resample(src: &Img, flip_rows: bool) -> Img {
    let s = IMG_SIZE;
    let (w, h) = (src.w, src.h);
    let mut out = vec![0u8; s * s * 4];
    let row = |y: usize| -> usize { if flip_rows { h - 1 - y } else { y } };
    if w == s && h == s && !flip_rows {
        let n = (s * s * 4).min(src.data.len());
        out[..n].copy_from_slice(&src.data[..n]);
        return Img { w: s, h: s, data: out };
    }
    for y in 0..s {
        for x in 0..s {
            let o = (y * s + x) * 4;
            if w >= s && h >= s {
                // area average of the source pixels this one covers
                let x0 = (x * w) / s;
                let x1 = (((x + 1) * w) / s).max(x0 + 1);
                let y0 = (y * h) / s;
                let y1 = (((y + 1) * h) / s).max(y0 + 1);
                let (mut r, mut g, mut b, mut a, mut k) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0u64);
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let q = (row(yy) * w + xx) * 4;
                        r += src.data.get(q).copied().unwrap_or(0) as f64;
                        g += src.data.get(q + 1).copied().unwrap_or(0) as f64;
                        b += src.data.get(q + 2).copied().unwrap_or(0) as f64;
                        a += src.data.get(q + 3).copied().unwrap_or(0) as f64;
                        k += 1;
                    }
                }
                let kf = k as f64;
                let put = |v: f64| -> u8 { (js::round(v / kf) as i64).clamp(0, 255) as u8 };
                out[o] = put(r);
                out[o + 1] = put(g);
                out[o + 2] = put(b);
                out[o + 3] = put(a);
            } else {
                let fx = ((x as f64 + 0.5) * w as f64) / s as f64 - 0.5;
                let fy = ((y as f64 + 0.5) * h as f64) / s as f64 - 0.5;
                let (xi, yi) = (fx.floor() as i64, fy.floor() as i64);
                let (tx, ty) = (fx - xi as f64, fy - yi as f64);
                for c in 0..4 {
                    let mut acc = 0.0_f64;
                    for j in 0..2i64 {
                        for i in 0..2i64 {
                            let sx = (((xi + i) % w as i64) + w as i64) % w as i64;
                            let sy = (((yi + j) % h as i64) + h as i64) % h as i64;
                            let wgt = (if i == 1 { tx } else { 1.0 - tx }) * (if j == 1 { ty } else { 1.0 - ty });
                            let q = (row(sy as usize) * w + sx as usize) * 4 + c;
                            acc += wgt * src.data.get(q).copied().unwrap_or(0) as f64;
                        }
                    }
                    out[o + c] = (js::round(acc) as i64).clamp(0, 255) as u8;
                }
            }
        }
    }
    Img { w: s, h: s, data: out }
}

/// `imageKeys(graph)`: the picture keys a graph's nodes name (every 'image' and 'library' setting), in order.
pub fn image_keys(graph: &Value) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let nodes = graph.get("nodes").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    for n in nodes {
        let Some(t) = n.get("type").and_then(|v| v.as_str()).and_then(node_type) else { continue };
        let params = n.get("params").and_then(|v| v.as_object());
        for p in &t.params {
            let v = params.and_then(|o| o.get(p.id));
            let Some(Value::String(s)) = v else { continue };
            if s.is_empty() {
                continue;
            }
            if p.kind == "image" && !keys.contains(s) {
                keys.push(s.clone());
            }
            if p.kind == "library" {
                let a = format!("lib:{s}:albedo");
                let b = format!("lib:{s}:data");
                if !keys.contains(&a) {
                    keys.push(a);
                }
                if !keys.contains(&b) {
                    keys.push(b);
                }
            }
        }
    }
    keys
}
