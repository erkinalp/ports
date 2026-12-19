//! `picture.js` — the part of a sheet around a markup (MarkupCraft MW.526). DOM-free: the arithmetic an assistant's
//! picture uses (BCF snapshots, the assistant's pictures).
//!
//!   picture_options(o)        clean the options an assistant gave: size = pixels on the long side, margin = points of
//!                             sheet around the markup (default: a quarter of it, at least 36 pt)
//!   picture_region(pw, ph, box, max_px, margin) → { x0, y0, w, h, scale, width, height }
//!   region_fractions(r, pw, ph) → [x0, y0, x1, y1] as fractions 0..1 from the lower-left corner

use crate::js::{round as js_round, to_number};
use serde_json::{Value, json};

pub const PICTURE_SIZE_MIN: f64 = 200.0;
pub const PICTURE_SIZE_MAX: f64 = 2000.0;
pub const PICTURE_SIZE_DEFAULT: f64 = 900.0;
pub const PICTURE_MARGIN_MAX: f64 = 1000.0;
pub const PICTURE_MAX_COUNT: f64 = 20.0;
pub const PICTURE_MAX_BYTES: f64 = 12.0 * 1024.0 * 1024.0;
pub const PICTURE_MAX_SCALE: f64 = 6.0;

/// `pictureOptions(o)`: { size, margin, redline } or the refusal sentence.
pub fn picture_options(o: &Value) -> Result<Value, String> {
    let absent = |k: &str| o.get(k).is_none_or(Value::is_null);
    let size = if absent("size") { PICTURE_SIZE_DEFAULT } else { to_number(o.get("size").unwrap_or(&Value::Null)) };
    if !size.is_finite() || size < PICTURE_SIZE_MIN || size > PICTURE_SIZE_MAX {
        return Err(format!("size is pixels on the long side, {} to {}.", PICTURE_SIZE_MIN as i64, PICTURE_SIZE_MAX as i64));
    }
    let margin = if absent("margin") {
        None
    } else {
        let m = to_number(o.get("margin").unwrap_or(&Value::Null));
        if !m.is_finite() || m < 0.0 || m > PICTURE_MARGIN_MAX {
            return Err(format!("margin is points of sheet around the markup, 0 to {}.", PICTURE_MARGIN_MAX as i64));
        }
        Some(m)
    };
    let redline = o.get("redline") != Some(&Value::Bool(false));
    Ok(json!({ "size": js_round(size), "margin": margin.map_or(Value::Null, Value::from), "redline": redline }))
}

/// `pictureRegion(pw, ph, box, maxPx, margin)`: the cut-out in the page's reading frame at scale 1 (top-left origin,
/// points) — the region, the scale to draw it at, and the pixel size.
pub fn picture_region(pw: f64, ph: f64, box_: [f64; 4], max_px: f64, margin: Option<f64>) -> Value {
    let mut x0 = box_[0].min(box_[2]);
    let mut y0 = box_[1].min(box_[3]);
    let mut w = (box_[2] - box_[0]).abs();
    let mut h = (box_[3] - box_[1]).abs();
    let m = margin.unwrap_or_else(|| 36.0f64.max(w.max(h) * 0.25));
    x0 = 0.0f64.max(x0 - m);
    y0 = 0.0f64.max(y0 - m);
    w = (pw - x0).min(w + 2.0 * m);
    h = (ph - y0).min(h + 2.0 * m);
    w = w.max(1.0);
    h = h.max(1.0);
    let scale = (max_px / w.max(h)).min(PICTURE_MAX_SCALE);
    json!({
        "x0": x0, "y0": y0, "w": w, "h": h, "scale": scale,
        "width": 1.0f64.max((w * scale).ceil()), "height": 1.0f64.max((h * scale).ceil()),
    })
}

/// The region as fractions 0 to 1 of the sheet from its lower-left corner: [x0, y0, x1, y1].
pub fn region_fractions(r: &Value, pw: f64, ph: f64) -> Value {
    let f = |v: f64| js_round(v * 10000.0) / 10000.0;
    let g = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let (x0, y0, w, h) = (g("x0"), g("y0"), g("w"), g("h"));
    json!([f(x0 / pw), f(1.0 - (y0 + h) / ph), f((x0 + w) / pw), f(1.0 - y0 / ph)])
}
