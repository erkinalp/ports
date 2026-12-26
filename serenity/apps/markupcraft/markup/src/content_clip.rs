//! `content-clip.js`'s DOM-free clip handling: an untrusted clip (JSON text or object) cleaned, and the `add` item a
//! paste makes. Building the clip from selected page content (`copyContent`) is the base-edit/PDF side's job.

use crate::geom::{Affine, mul};
use crate::js::slice16;
use serde_json::{Map, Value, json};

pub const CONTENT_FORMAT: &str = "markupcraft-content-clip";
pub const CONTENT_KEY: &str = "markupcraft.contentclip";
pub const MAX_CONTENT_BYTES: f64 = 6.0 * 1024.0 * 1024.0;

/// `norm(r)` of content-clip.js: the page rotation turned to 0, 90, 180 or 270.
pub fn norm_rotate(r: f64) -> f64 {
    (((r / 90.0).round() * 90.0) % 360.0 + 360.0) % 360.0
}

/// content-clip.js `str(v, max)`: every control character dropped, ≤ max UTF-16 units.
pub fn clip_str(v: &str, max: usize) -> String {
    let s: String = v.chars().filter(|c| !((*c as u32) < 0x20 || *c as u32 == 0x7f)).collect();
    slice16(&s, max)
}

fn str_of(v: Option<&Value>, max: usize) -> String {
    clip_str(v.and_then(Value::as_str).unwrap_or(""), max)
}

fn base64_ok(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=' || b == b'-' || b == b'_')
}

/// `cleanContentClip(raw)`: a clean clip or None (format, base64 PDF, a non-empty box, valid rotate/n/kinds).
pub fn clean_content_clip(raw: &Value) -> Option<Value> {
    let d = match raw {
        Value::String(s) => {
            if s.len() > (MAX_CONTENT_BYTES as usize) + 4096 {
                return None;
            }
            serde_json::from_str::<Value>(s).ok()?
        }
        v => v.clone(),
    };
    let o = d.as_object()?;
    if o.get("format").and_then(Value::as_str) != Some(CONTENT_FORMAT) || o.get("v").and_then(Value::as_i64) != Some(1) {
        return None;
    }
    let pdf = o.get("pdf").and_then(Value::as_str)?;
    if pdf.len() > 8_000_000 || !pdf.starts_with("JVBERi0") || !base64_ok(pdf) {
        return None;
    }
    let box_ = o.get("box").and_then(Value::as_array)?;
    if box_.len() != 4 {
        return None;
    }
    let b: Vec<f64> = box_.iter().filter_map(Value::as_f64).collect();
    if b.len() != 4 || !(b[2] > b[0] && b[3] > b[1]) {
        return None;
    }
    let mut kinds = Map::new();
    if let Some(k) = o.get("kinds").and_then(Value::as_object) {
        for name in ["shape", "picture", "text", "pasted"] {
            if let Some(n) = k.get(name).and_then(Value::as_i64).filter(|n| *n > 0 && *n <= 1_000_000) {
                kinds.insert(name.to_string(), json!(n));
            }
        }
    }
    let n = o.get("n").and_then(Value::as_i64).filter(|n| *n > 0 && *n <= 1_000_000).unwrap_or(1);
    Some(json!({
        "format": CONTENT_FORMAT, "v": 1,
        "source": str_of(o.get("source"), 80), "sheet": str_of(o.get("sheet"), 80), "at": str_of(o.get("at"), 40),
        "pdf": pdf, "box": [b[0], b[1], b[2], b[3]], "rotate": norm_rotate(o.get("rotate").and_then(Value::as_f64).unwrap_or(0.0)),
        "n": n, "kinds": Value::Object(kinds),
    }))
}

fn translate(x: f64, y: f64) -> Affine {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

/// `pasteContent(clip, {rotate, delta, center}, id)`: the `add` item a paste makes.
pub fn paste_content(clip: &Value, rotate: Option<f64>, delta: Option<[f64; 2]>, center: Option<[f64; 2]>, id: &str) -> Option<Value> {
    let b = clip.get("box").and_then(Value::as_array)?;
    let b: Vec<f64> = b.iter().filter_map(Value::as_f64).collect();
    if b.len() != 4 {
        return None;
    }
    let (x0, y0, x1, y1) = (b[0], b[1], b[2], b[3]);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let turn =
        rotate.map_or(0.0, |r| (norm_rotate(r) - norm_rotate(clip.get("rotate").and_then(Value::as_f64).unwrap_or(0.0)) + 360.0) % 360.0);
    let r = match turn.round() as i64 {
        90 => [0.0, 1.0, -1.0, 0.0],
        180 => [-1.0, 0.0, 0.0, -1.0],
        270 => [0.0, -1.0, 1.0, 0.0],
        _ => [1.0, 0.0, 0.0, 1.0],
    };
    let to = center.unwrap_or([cx + delta.unwrap_or([0.0, 0.0])[0], cy + delta.unwrap_or([0.0, 0.0])[1]]);
    let a = translate(-cx, -cy);
    let rot = [r[0], r[1], r[2], r[3], 0.0, 0.0];
    let t = mul(&mul(&a, &rot), &translate(to[0], to[1]));
    Some(json!({ "id": id, "kind": "pdf", "pdf": clip.get("pdf")?.clone(), "box": [x0, y0, x1, y1], "T": t }))
}
