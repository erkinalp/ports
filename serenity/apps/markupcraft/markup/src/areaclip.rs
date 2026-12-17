//! `areaclip.js` — a copied area of a sheet, as a picture that knows its size (0.8 D8.15). DOM-free.
//!
//! MarkupCraft's Copy area tool renders part of a sheet (a rectangle, a circle or ellipse, or a freeform shape) to a PNG.
//! The PNG goes on the system clipboard; the clip below goes in localStorage "cadcraft.areaclip", which every app on the
//! same site reads, so a paste knows how big the area is: on paper (`ptPerPx`, PDF points per pixel) and, when the
//! sheet had a scale, in the real world (`real.mmPerPx`). "Copy as overlay" makes the paper see-through and, optionally,
//! gives the lines one colour (`overlay.tint`) and a strength (`overlay.opacity`) that the paste starts at.
//!
//! A clip is { format: 'cadcraft-area-clip', v: 1, app, source, sheet, at, label, src (PNG data URL), px: [w, h],
//!   ptPerPx, real: { mmPerPx, unit } | null, overlay: { opacity, tint } | null, shape: 'rect' | 'ellipse' | 'free' }.
//! Read back it is untrusted: [`clean_area_clip`] checks it field by field and the PNG's own header.
//!
//!   png_size(src)                 → the PNG's own [w, h] from its header, or None
//!   make_area_clip(fields, now)   → clip | null
//!   clean_area_clip(jsonOrObject) → clip | null
//!   same_image(clip, w, h, now, maxAgeMs) → is a picture of w × h pixels this clip's?
//!   size_mm(clip, use)            → [w, h] in mm (real: the drawing's own size; paper: ptPerPx × MM_PER_PT)
//!   ellipse_points(box, n) · shape_box(pts) → the outline of an ellipse in a box · the box round points
//!   overlay_pixels(px, paper, tint) → RGBA in place: paper see-through, the ink in one colour when tint is set
//!   pixels_for(wPt, hPt, dpi, maxPx) → [w, h, dpi] the render size, lowered so neither side passes maxPx
//!   fit_two_points(a1, a2, b1, b2) → { scale, angle, map(p) } | null
//!   turned_size(w, h, angle)      → [w, h] of the box round a w × h picture turned by angle

use crate::imagestamp::b64_decode;
use crate::js::{hypot, is_hex_color, or_str, slice16, to_js_string, to_number, to_number_opt, truthy, JsMath};
use serde_json::{Value, json};

pub const AREA_FORMAT: &str = "cadcraft-area-clip";
pub const AREA_KEY: &str = "cadcraft.areaclip";
/// The PNG (the same cap as a MarkupCraft picture markup).
pub const AREA_MAX_BYTES: usize = 3 * 1024 * 1024;
/// Either side.
pub const AREA_MAX_PX: u32 = 8000;
/// The resolutions offered ('screen' is the view's own).
pub const AREA_DPI: [f64; 3] = [72.0, 150.0, 300.0];
pub const MM_PER_PT: f64 = 25.4 / 72.0;
pub const TINTS: [&str; 6] = ["", "#d0312d", "#1e48c8", "#1b8a3a", "#c06a00", "#7a2fb5"];
/// `sameImage`'s default `maxAgeMs`.
pub const SAME_IMAGE_MAX_AGE_MS: f64 = 6.0 * 3600.0 * 1000.0;
const SHAPES: [&str; 3] = ["rect", "ellipse", "free"];
const UNITS: [&str; 6] = ["ft-in", "ft", "in", "m", "mm", "cm"];

/// `str(v, max)`: String(v ?? ''), control characters removed, cut to `max` UTF-16 code units.
fn clean_str(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    };
    let filtered: String = s.chars().filter(|c| !((*c as u32) <= 0x1f || *c == '\u{7f}')).collect();
    slice16(&filtered, max)
}

/// `pos(v, hi)`: typeof v === 'number' && finite && 0 < v < hi.
fn pos(v: Option<&Value>, hi: f64) -> Option<f64> {
    let n = v?.as_f64()?;
    if n.is_finite() && n > 0.0 && n < hi { Some(n) } else { None }
}

/// `^data:image\/png;base64,([A-Za-z0-9+/]+={0,2})$` → the base64 text.
fn png_b64(src: &str) -> Option<&str> {
    let rest = src.strip_prefix("data:image/png;base64,")?;
    let body = rest.trim_end_matches('=');
    let pad = rest.len().saturating_sub(body.len());
    if body.is_empty() || pad > 2 || !body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/') {
        return None;
    }
    Some(rest)
}

/// A PNG data URL's own size, read from its header; None when it is not a PNG we take.
pub fn png_size(src: &str) -> Option<[u32; 2]> {
    let b64 = png_b64(src)?;
    if (b64.len() as f64 * 3.0) / 4.0 > AREA_MAX_BYTES as f64 {
        return None;
    }
    // b64head(b64, 24): the first ceil(24 / 3) * 4 = 32 characters, decoded
    let head = slice16(b64, 32);
    let b = b64_decode(&head);
    if b.len() < 24 {
        return None;
    }
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    if at(0) != 0x89 || at(1) != 0x50 || at(2) != 0x4e || at(3) != 0x47 {
        return None;
    }
    let be = |i: usize| u32::from_be_bytes([at(i), at(i + 1), at(i + 2), at(i + 3)]);
    let (w, h) = (be(16), be(20));
    if w > 0 && h > 0 && w <= AREA_MAX_PX && h <= AREA_MAX_PX { Some([w, h]) } else { None }
}

fn clean_overlay(o: Option<&Value>) -> Value {
    let empty = serde_json::Map::new();
    let m = match o {
        Some(Value::Object(m)) => m,
        // typeof [] === 'object': an array has no opacity or tint, so the defaults apply
        Some(Value::Array(_)) => &empty,
        _ => return Value::Null,
    };
    let opacity = match m.get("opacity").and_then(Value::as_f64) {
        Some(x) if x.is_finite() => 0.05f64.max(1.0f64.min(x)),
        _ => 0.5,
    };
    let tint = match m.get("tint") {
        None => String::new(),
        Some(v) => {
            let s = to_js_string(v);
            if is_hex_color(&s) { s.to_lowercase() } else { String::new() }
        }
    };
    json!({ "opacity": opacity, "tint": tint })
}

/// A clip from what the Copy area tool made; null when the picture or the sizes are not usable.
/// `now_iso` is the ISO time used when `fields.at` is falsy (the JS `new Date().toISOString()`).
pub fn make_area_clip(fields: &Value, now_iso: &str) -> Value {
    let get = |k: &str, d: Value| -> Value { fields.get(k).cloned().unwrap_or(d) };
    let at_field = get("at", Value::Null);
    let at = if truthy(Some(&at_field)) { at_field } else { Value::from(now_iso) };
    let built = json!({
        "format": AREA_FORMAT,
        "v": 1,
        "app": get("app", Value::from("markupcraft")),
        "source": get("source", Value::from("")),
        "sheet": get("sheet", Value::from("")),
        "label": get("label", Value::from("")),
        "src": get("src", Value::Null),
        "ptPerPx": get("ptPerPx", Value::Null),
        "real": get("real", Value::Null),
        "overlay": get("overlay", Value::Null),
        "shape": get("shape", Value::from("rect")),
        "at": at,
    });
    clean_area_clip(&built)
}

/// An untrusted clip (JSON text, or a parsed object from localStorage) → a clean clip, or null.
pub fn clean_area_clip(raw: &Value) -> Value {
    let d: Value = match raw {
        Value::String(s) => {
            if (s.encode_utf16().count() as f64) > AREA_MAX_BYTES as f64 * 1.4 + 4096.0 {
                return Value::Null;
            }
            match serde_json::from_str::<Value>(s) {
                Ok(v) => v,
                Err(_) => return Value::Null,
            }
        }
        other => other.clone(),
    };
    let Some(obj) = d.as_object() else { return Value::Null };
    if obj.get("format").and_then(Value::as_str) != Some(AREA_FORMAT) {
        return Value::Null;
    }
    if obj.get("v").and_then(Value::as_f64) != Some(1.0) {
        return Value::Null;
    }
    let src_text = or_str(obj.get("src"), "");
    let Some(px) = png_size(&src_text) else { return Value::Null };
    let Some(pt_per_px) = pos(obj.get("ptPerPx"), 1000.0) else { return Value::Null };
    let real = match obj.get("real") {
        Some(Value::Object(r)) => match pos(r.get("mmPerPx"), 1e7) {
            Some(mm) => {
                let unit = match r.get("unit").and_then(Value::as_str) {
                    Some(u) if UNITS.contains(&u) => u.to_string(),
                    _ => "mm".to_string(),
                };
                json!({ "mmPerPx": mm, "unit": unit })
            }
            None => Value::Null,
        },
        _ => Value::Null,
    };
    let shape = match obj.get("shape").and_then(Value::as_str) {
        Some(s) if SHAPES.contains(&s) => s.to_string(),
        _ => "rect".to_string(),
    };
    json!({
        "format": AREA_FORMAT,
        "v": 1,
        "app": clean_str(obj.get("app"), 40),
        "source": clean_str(obj.get("source"), 80),
        "sheet": clean_str(obj.get("sheet"), 120),
        "at": clean_str(obj.get("at"), 40),
        "label": clean_str(obj.get("label"), 120),
        "src": to_js_string(obj.get("src").unwrap_or(&Value::Null)),
        "px": [px[0], px[1]],
        "ptPerPx": pt_per_px,
        "real": real,
        "overlay": clean_overlay(obj.get("overlay")),
        "shape": shape,
    })
}

/// A picture pasted from the system clipboard is this clip when it has the clip's size and the clip is recent
/// (browsers re-encode a PNG on the clipboard, so the bytes can't be compared). `max_age_ms` 0 = any age.
pub fn same_image(clip: &Value, w: f64, h: f64, now: f64, max_age_ms: f64) -> bool {
    let px = clip.get("px");
    let px0 = px.and_then(|p| p.get(0)).and_then(Value::as_f64);
    let px1 = px.and_then(|p| p.get(1)).and_then(Value::as_f64);
    if px0 != Some(w) || px1 != Some(h) {
        return false;
    }
    if max_age_ms == 0.0 || max_age_ms.is_nan() {
        return true;
    }
    let t = clip.get("at").and_then(Value::as_str).map(crate::js::parse_date).unwrap_or(f64::NAN);
    t.is_finite() && now - t >= -60000.0 && now - t <= max_age_ms
}

/// The area's size in mm: on paper, or the drawing's own size when the sheet had a scale ('real'; None without one).
pub fn size_mm(clip: &Value, use_: &str) -> Option<[f64; 2]> {
    let k: f64 = if use_ == "real" {
        clip.get("real").and_then(|r| r.get("mmPerPx")).map(to_number).unwrap_or(f64::NAN)
    } else if truthy(Some(clip)) {
        to_number_opt(clip.get("ptPerPx")) * MM_PER_PT
    } else {
        0.0
    };
    if k == 0.0 || k.is_nan() {
        return None;
    }
    let px = clip.get("px");
    let x = px.and_then(|p| p.get(0)).map(to_number).unwrap_or(f64::NAN);
    let y = px.and_then(|p| p.get(1)).map(to_number).unwrap_or(f64::NAN);
    Some([x * k, y * k])
}

/// The outline of an ellipse in a box [x0, y0, x1, y1], n points round it.
pub fn ellipse_points(box_: [f64; 4], n: usize) -> Vec<[f64; 2]> {
    let [x0, y0, x1, y1] = box_;
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let rx = (x1 - x0).abs() / 2.0;
    let ry = (y1 - y0).abs() / 2.0;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let a = (i as f64 / n as f64) * std::f64::consts::PI * 2.0;
        out.push([cx + rx * a.jcos(), cy + ry * a.jsin()]);
    }
    out
}

/// The box round points: [x0, y0, x1, y1], or None when there are none.
pub fn shape_box(pts: &[[f64; 2]]) -> Option<[f64; 4]> {
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for &[x, y] in pts {
        if x < x0 {
            x0 = x;
        }
        if y < y0 {
            y0 = y;
        }
        if x > x1 {
            x1 = x;
        }
        if y > y1 {
            y1 = y;
        }
    }
    if x1 >= x0 { Some([x0, y0, x1, y1]) } else { None }
}

/// Overlay pixels (RGBA, in place): each pixel's alpha becomes how much darker than the paper it is (at or above
/// `paper` = gone), its colour pulled to full strength so lines keep their colour without a white fringe; with `tint`
/// every pixel that shows takes that colour (the overlay stands out from the drawing under it).
pub fn overlay_pixels(px: &mut [u8], paper: f64, tint: &str) {
    let ink = 1.0f64.max(paper - 40.0);
    let tc: Option<[u8; 3]> = if is_hex_color(tint) {
        let part = |r: std::ops::Range<usize>| -> Option<u8> { tint.get(r).and_then(|h| u8::from_str_radix(h, 16).ok()) };
        match (part(1..3), part(3..5), part(5..7)) {
            (Some(r), Some(g), Some(b)) => Some([r, g, b]),
            _ => None,
        }
    } else {
        None
    };
    for chunk in px.chunks_exact_mut(4) {
        let [r, g, b, al] = chunk else { continue };
        let a0 = f64::from(*al) / 255.0;
        let l = 0.299 * f64::from(*r) + 0.587 * f64::from(*g) + 0.114 * f64::from(*b);
        let a = if l >= paper {
            0.0
        } else if l <= paper - ink {
            1.0
        } else {
            (paper - l) / ink
        };
        if let Some([tr, tg, tb]) = tc {
            *r = tr;
            *g = tg;
            *b = tb;
        } else if a > 0.0 && a < 1.0 {
            let adj = |v: u8| -> u8 {
                let x = 255.0 - (255.0 - f64::from(v)) / a;
                let c = crate::js::max(0.0, crate::js::min(255.0, crate::js::round(x)));
                u8::try_from(crate::js::f2u(c)).unwrap_or(255)
            };
            *r = adj(*r);
            *g = adj(*g);
            *b = adj(*b);
        }
        *al = u8::try_from(crate::js::f2u(crate::js::round(a * a0 * 255.0))).unwrap_or(0);
    }
}

/// The picture's size for an area of wPt × hPt points at `dpi`, lowered (dpi too) so neither side passes maxPx.
/// `max_px` None = `AREA_MAX_PX`.
pub fn pixels_for(w_pt: f64, h_pt: f64, dpi: f64, max_px: Option<f64>) -> [f64; 3] {
    let mut d = crate::js::max(1.0, dpi);
    let max_px = max_px.unwrap_or(AREA_MAX_PX as f64);
    let big = crate::js::max(w_pt, h_pt) * d / 72.0;
    if big > max_px {
        d *= max_px / big;
    }
    [
        crate::js::max(1.0, crate::js::round(w_pt * d / 72.0)),
        crate::js::max(1.0, crate::js::round(h_pt * d / 72.0)),
        d,
    ]
}

/// Two points on the picture (a1, a2) and where they belong (b1, b2) → the scale and turn that carry one pair onto
/// the other, and [`FitTwoPoints::map`] for any point. None when either pair is one point.
#[derive(Clone, Debug, PartialEq)]
pub struct FitTwoPoints {
    pub scale: f64,
    /// Radians, anticlockwise in the points' frame, in (-π, π].
    pub angle: f64,
    a1: [f64; 2],
    b1: [f64; 2],
    c: f64,
    s: f64,
}

impl FitTwoPoints {
    /// `map(p)`: a point of the picture carried onto its place.
    pub fn map(&self, p: [f64; 2]) -> [f64; 2] {
        let dx = p[0] - self.a1[0];
        let dy = p[1] - self.a1[1];
        [self.b1[0] + self.c * dx - self.s * dy, self.b1[1] + self.s * dx + self.c * dy]
    }
}

pub fn fit_two_points(a1: [f64; 2], a2: [f64; 2], b1: [f64; 2], b2: [f64; 2]) -> Option<FitTwoPoints> {
    let ax = a2[0] - a1[0];
    let ay = a2[1] - a1[1];
    let bx = b2[0] - b1[0];
    let by = b2[1] - b1[1];
    let la = hypot(ax, ay);
    let lb = hypot(bx, by);
    if !(la > 1e-9) || !(lb > 1e-9) {
        return None;
    }
    let scale = lb / la;
    let angle = by.jatan2(bx) - ay.jatan2(ax);
    let sa = angle.jsin();
    let ca = angle.jcos();
    let c = ca * scale;
    let s = sa * scale;
    Some(FitTwoPoints { scale, angle: sa.jatan2(ca), a1, b1, c, s })
}

/// [w, h] of the box round a w × h picture turned by angle.
pub fn turned_size(w: f64, h: f64, angle: f64) -> [f64; 2] {
    let c = angle.jcos().abs();
    let s = angle.jsin().abs();
    [w * c + h * s, w * s + h * c]
}
