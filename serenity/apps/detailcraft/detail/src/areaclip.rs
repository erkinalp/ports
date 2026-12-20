//! areaclip.js (0.8 D8.15; shared with the other apps): a copied area of a sheet as a picture that knows its size —
//! the clip constants, PNG data-URL header size, untrusted clip cleaning, image matching, paper/real size in mm,
//! ellipse/box helpers, overlay pixel processing, render size at a dpi, two-point fit and turned-box size.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop
)]

use serde_json::{Value, json};

pub const AREA_FORMAT: &str = "cadcraft-area-clip";
pub const AREA_KEY: &str = "cadcraft.areaclip";
pub const AREA_MAX_BYTES: usize = 3 * 1024 * 1024;
pub const AREA_MAX_PX: u32 = 8000;
pub const AREA_DPI: [u32; 3] = [72, 150, 300];
pub const MM_PER_PT: f64 = 25.4 / 72.0;
pub const TINTS: [&str; 6] = ["", "#d0312d", "#1e48c8", "#1b8a3a", "#c06a00", "#7a2fb5"];
const SHAPES: [&str; 3] = ["rect", "ellipse", "free"];
const UNITS: [&str; 6] = ["ft-in", "ft", "in", "m", "mm", "cm"];

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn num_text(f: f64) -> String {
    if f == 0.0 {
        "0".to_string()
    } else if f.fract() == 0.0 && f.abs() < 1e15 {
        format!("{}", f as i64)
    } else {
        format!("{f}")
    }
}
fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                num_text(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        Value::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { js_str(x) }).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_string(),
    }
}
fn js_number(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) }
        }
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                js_number(Some(&a[0]))
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn is_hex6(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}
/// `str(v, max)`: controls stripped (no space), sliced.
fn str_clean(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js_str(x),
    };
    s.chars().filter(|c| (*c as u32) > 0x1f && *c != '\u{7f}').take(max).collect()
}
fn pos(v: Option<&Value>, hi: f64) -> Option<f64> {
    let n = js_number(v);
    if n.is_finite() && n > 0.0 && n < hi { Some(n) } else { None }
}
fn b64_val(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a') as u32 + 26),
        b'0'..=b'9' => Some((c - b'0') as u32 + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}
fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if b.len() % 4 != 0 {
        // Node's Buffer.from is lenient; atob needs proper padding. Accept only valid groups.
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c0 = b64_val(b[i])?;
        let c1 = if i + 1 < b.len() && b[i + 1] != b'=' { b64_val(b[i + 1])? } else { 0 };
        let pad1 = i + 1 < b.len() && b[i + 1] == b'=';
        let (c2, c3, pad2, pad3);
        if i + 2 < b.len() {
            if b[i + 2] == b'=' {
                c2 = 0;
                pad2 = true;
            } else {
                c2 = b64_val(b[i + 2])?;
                pad2 = false;
            }
        } else {
            c2 = 0;
            pad2 = true;
        }
        if i + 3 < b.len() {
            if b[i + 3] == b'=' {
                c3 = 0;
                pad3 = true;
            } else {
                c3 = b64_val(b[i + 3])?;
                pad3 = false;
            }
        } else {
            c3 = 0;
            pad3 = true;
        }
        let n = (c0 << 18) | (c1 << 12) | (c2 << 6) | c3;
        out.push(((n >> 16) & 0xff) as u8);
        if !pad1 && !pad2 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if !pad1 && !pad2 && !pad3 {
            out.push((n & 0xff) as u8);
        }
        if pad1 || pad2 || pad3 {
            break;
        }
        i += 4;
    }
    Some(out)
}
/// `pngSize(src)`: the PNG data URL's own size from its header, or null.
pub fn png_size(src: &Value) -> Option<[u32; 2]> {
    let s = match src {
        Value::String(x) => x.as_str(),
        Value::Null => "",
        _ => "",
    };
    let Some(rest) = s.strip_prefix("data:image/png;base64,") else { return None };
    if rest.is_empty() {
        return None;
    }
    // /^[A-Za-z0-9+/]+={0,2}$/
    let body = rest.trim_end_matches('=');
    let pad = rest.len() - body.len();
    if pad > 2 || body.is_empty() || !body.bytes().all(|c| b64_val(c).is_some()) {
        return None;
    }
    if (rest.len() * 3) as f64 / 4.0 > AREA_MAX_BYTES as f64 {
        return None;
    }
    let take = ((24usize.div_ceil(3)) * 4).min(rest.len());
    let head = rest.get(..take).unwrap_or("");
    let b = b64_decode(head)?;
    if b.len() < 24 || b[0] != 0x89 || b[1] != 0x50 || b[2] != 0x4e || b[3] != 0x47 {
        return None;
    }
    let u32_at = |o: usize| -> u32 { ((b[o] as u32) << 24) + ((b[o + 1] as u32) << 16) + ((b[o + 2] as u32) << 8) + b[o + 3] as u32 };
    let w = u32_at(16);
    let h = u32_at(20);
    if w > 0 && h > 0 && w <= AREA_MAX_PX && h <= AREA_MAX_PX { Some([w, h]) } else { None }
}
fn clean_overlay(o: Option<&Value>) -> Value {
    let Some(Value::Object(ov)) = o else { return Value::Null };
    let op = match ov.get("opacity") {
        Some(Value::Number(n)) if n.as_f64().is_some_and(f64::is_finite) => {
            let x = n.as_f64().unwrap_or(0.5);
            0.05f64.max(1.0f64.min(x))
        }
        _ => 0.5,
    };
    let tint = ov.get("tint").and_then(Value::as_str).filter(|t| is_hex6(t)).map(str::to_lowercase).unwrap_or_default();
    json!({ "opacity": op, "tint": tint })
}
/// `makeAreaClip(fields)`: a clip from what the Copy area tool made.
pub fn make_area_clip(fields: &Value) -> Value {
    let g = |k: &str| fields.get(k).cloned().unwrap_or(Value::Null);
    let at = match fields.get("at") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => json!(datetime_now_like()),
    };
    let app = fields.get("app").cloned().unwrap_or_else(|| json!("markupcraft"));
    let source = fields.get("source").cloned().unwrap_or_else(|| json!(""));
    let sheet = fields.get("sheet").cloned().unwrap_or_else(|| json!(""));
    let label = fields.get("label").cloned().unwrap_or_else(|| json!(""));
    let real = fields.get("real").cloned().unwrap_or(Value::Null);
    let overlay = fields.get("overlay").cloned().unwrap_or(Value::Null);
    let shape = fields.get("shape").cloned().unwrap_or_else(|| json!("rect"));
    clean_area_clip(&json!({
        "format": AREA_FORMAT, "v": 1, "app": app, "source": source, "sheet": sheet, "label": label,
        "src": g("src"), "ptPerPx": g("ptPerPx"), "real": real, "overlay": overlay, "shape": shape, "at": at
    }))
}
fn datetime_now_like() -> String {
    // ISO instant; hosts pass `at` explicitly when a fixed date matters
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{secs}")
}
/// `cleanAreaClip(raw)`: untrusted JSON text or object → clean clip, or null.
pub fn clean_area_clip(raw: &Value) -> Value {
    let owned: Value;
    let d = match raw {
        Value::String(s) => {
            if s.chars().count() as f64 > AREA_MAX_BYTES as f64 * 1.4 + 4096.0 {
                return Value::Null;
            }
            match serde_json::from_str::<Value>(s) {
                Ok(v) => {
                    owned = v;
                    &owned
                }
                Err(_) => return Value::Null,
            }
        }
        other => other,
    };
    let Some(obj) = d.as_object() else { return Value::Null };
    if d.get("format").and_then(Value::as_str) != Some(AREA_FORMAT) {
        return Value::Null;
    }
    let ver = d.get("v").map(|v| js_number(Some(v))).unwrap_or(f64::NAN);
    if ver != 1.0 {
        return Value::Null;
    }
    let Some(px) = png_size(d.get("src").unwrap_or(&Value::Null)) else { return Value::Null };
    let Some(pt) = pos(d.get("ptPerPx"), 1000.0) else { return Value::Null };
    let real = match d.get("real") {
        Some(Value::Object(r)) => {
            if let Some(k) = pos(r.get("mmPerPx"), 1e7) {
                let unit = r.get("unit").and_then(Value::as_str).filter(|u| UNITS.contains(u)).unwrap_or("mm");
                json!({ "mmPerPx": k, "unit": unit })
            } else {
                Value::Null
            }
        }
        _ => Value::Null,
    };
    let shape = obj.get("shape").and_then(Value::as_str).filter(|s| SHAPES.contains(s)).unwrap_or("rect");
    json!({
        "format": AREA_FORMAT, "v": 1, "app": str_clean(obj.get("app"), 40), "source": str_clean(obj.get("source"), 80),
        "sheet": str_clean(obj.get("sheet"), 120), "at": str_clean(obj.get("at"), 40), "label": str_clean(obj.get("label"), 120),
        "src": match d.get("src") { Some(Value::String(x)) => x.clone(), Some(Value::Null) | None => "null".to_string(), Some(x) => js_str(x) },
        "px": px, "ptPerPx": pt, "real": real, "overlay": clean_overlay(obj.get("overlay")), "shape": shape
    })
}
/// Parse an ISO UTC date (`YYYY-MM-DD[THH:MM:SS[.fff][Z|±hh:mm]]`) to milliseconds; None when unreadable.
pub fn parse_date_ms(s: &str) -> Option<f64> {
    let t = s.trim();
    let b = t.as_bytes();
    if b.len() < 10 {
        return None;
    }
    let y: i64 = t.get(0..4)?.parse().ok()?;
    if b[4] != b'-' {
        return None;
    }
    let mo: i64 = t.get(5..7)?.parse().ok()?;
    if b[7] != b'-' {
        return None;
    }
    let d: i64 = t.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    let (mut hh, mut mm, mut ss, mut ms) = (0i64, 0i64, 0i64, 0i64);
    let mut tz_off_min = 0i64;
    if b.len() > 10 {
        if b[10] != b'T' && b[10] != b' ' {
            return None;
        }
        let rest = t.get(11..)?;
        let time_part = rest.trim_end_matches('Z').trim_end_matches('z');
        // strip timezone offset
        let (tp, off) = if let Some(pos) = time_part.rfind(['+', '-']) {
            let sign = if &time_part[pos..pos + 1] == "-" { -1 } else { 1 };
            let off_txt = &time_part[pos + 1..];
            let off_min = parse_off(off_txt)? * sign;
            (&time_part[..pos], off_min)
        } else {
            (time_part, 0)
        };
        tz_off_min = off;
        let parts: Vec<&str> = tp.split(':').collect();
        if parts.is_empty() || parts.len() > 3 {
            return None;
        }
        hh = parts[0].parse().ok()?;
        if parts.len() > 1 {
            mm = parts[1].parse().ok()?;
        }
        if parts.len() > 2 {
            let sp = parts[2];
            if let Some((a, bb)) = sp.split_once('.') {
                ss = a.parse().ok()?;
                let frac: String = bb.chars().take(3).collect();
                let mut f = frac.clone();
                while f.len() < 3 {
                    f.push('0');
                }
                ms = f.parse().ok()?;
            } else {
                ss = sp.parse().ok()?;
            }
        }
    }
    // days from civil (Howard Hinnant)
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let millis = days * 86_400_000 + hh * 3_600_000 + mm * 60_000 + ss * 1000 + ms - tz_off_min * 60_000;
    Some(millis as f64)
}
fn parse_off(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() == 5 && s.chars().nth(2) == Some(':') {
        let h: i64 = s.get(0..2)?.parse().ok()?;
        let m: i64 = s.get(3..5)?.parse().ok()?;
        Some(h * 60 + m)
    } else {
        None
    }
}
/// `sameImage(clip, w, h, { now, maxAgeMs })`.
pub fn same_image(clip: Option<&Value>, w: u32, h: u32, now: f64, max_age_ms: f64) -> bool {
    let Some(c) = clip else { return false };
    let px = c.get("px").and_then(Value::as_array).cloned().unwrap_or_default();
    let pw = px.first().and_then(Value::as_u64).unwrap_or(0) as u32;
    let ph = px.get(1).and_then(Value::as_u64).unwrap_or(0) as u32;
    if pw != w || ph != h {
        return false;
    }
    if max_age_ms == 0.0 {
        return true;
    }
    let at = c.get("at").and_then(Value::as_str).unwrap_or("");
    let Some(t) = parse_date_ms(at) else { return false };
    let d = now - t;
    d >= -60_000.0 && d <= max_age_ms
}
/// `sizeMm(clip, { use })`: the area's size in mm on paper (`paper`) or its drawing size (`real`); None without one.
pub fn size_mm(clip: Option<&Value>, use_real: bool) -> Option<[f64; 2]> {
    let c = clip?;
    let px = c.get("px").and_then(Value::as_array).cloned().unwrap_or_default();
    let p0 = px.first().and_then(Value::as_f64).unwrap_or(0.0);
    let p1 = px.get(1).and_then(Value::as_f64).unwrap_or(0.0);
    let k = if use_real {
        c.pointer("/real/mmPerPx").and_then(Value::as_f64).unwrap_or(0.0)
    } else {
        c.get("ptPerPx").and_then(Value::as_f64).unwrap_or(0.0) * MM_PER_PT
    };
    if k != 0.0 { Some([p0 * k, p1 * k]) } else { None }
}
/// `ellipsePoints([x0, y0, x1, y1], n)`.
pub fn ellipse_points(box4: [f64; 4], n: usize) -> Vec<[f64; 2]> {
    let [x0, y0, x1, y1] = box4;
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let rx = (x1 - x0).abs() / 2.0;
    let ry = (y1 - y0).abs() / 2.0;
    (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64) * std::f64::consts::PI * 2.0;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}
/// `shapeBox(pts)`: the box round points, or None when empty.
pub fn shape_box(pts: &[[f64; 2]]) -> Option<[f64; 4]> {
    if pts.is_empty() {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for [x, y] in pts {
        if *x < x0 {
            x0 = *x;
        }
        if *y < y0 {
            y0 = *y;
        }
        if *x > x1 {
            x1 = *x;
        }
        if *y > y1 {
            y1 = *y;
        }
    }
    if x1 >= x0 { Some([x0, y0, x1, y1]) } else { None }
}
/// `overlayPixels(px, { paper, tint })`: RGBA in place.
pub fn overlay_pixels(px: &mut [u8], paper: f64, tint: &str) {
    let ink = 1.0f64.max(paper - 40.0);
    let tc: Option<[f64; 3]> = if is_hex6(tint) {
        let p = |i: usize| u8::from_str_radix(&tint[i..i + 2], 16).ok().map(f64::from).unwrap_or(0.0);
        Some([p(1), p(3), p(5)])
    } else {
        None
    };
    let mut i = 0;
    while i + 3 < px.len() {
        let a0 = px[i + 3] as f64 / 255.0;
        let l = 0.299 * px[i] as f64 + 0.587 * px[i + 1] as f64 + 0.114 * px[i + 2] as f64;
        let a = if l >= paper {
            0.0
        } else if l <= paper - ink {
            1.0
        } else {
            (paper - l) / ink
        };
        if let Some(tc) = tc {
            px[i] = tc[0] as u8;
            px[i + 1] = tc[1] as u8;
            px[i + 2] = tc[2] as u8;
        } else if a > 0.0 && a < 1.0 {
            for k in 0..3 {
                let v = 255.0 - (255.0 - px[i + k] as f64) / a;
                px[i + k] = js_round(0.0f64.max(255.0f64.min(v))) as u8;
            }
        }
        px[i + 3] = js_round(a * a0 * 255.0) as u8;
        i += 4;
    }
}
/// `pixelsFor(wPt, hPt, dpi, maxPx)`.
pub fn pixels_for(w_pt: f64, h_pt: f64, dpi: f64, max_px: f64) -> [f64; 3] {
    let mut d = 1.0f64.max(dpi);
    let big = w_pt.max(h_pt) * d / 72.0;
    if big > max_px {
        d *= max_px / big;
    }
    [1.0f64.max(js_round(w_pt * d / 72.0)), 1.0f64.max(js_round(h_pt * d / 72.0)), d]
}
/// `fitTwoPoints`: scale, turn and `map` carrying a1,a2 onto b1,b2.
#[derive(Clone, Debug)]
pub struct Fit {
    pub scale: f64,
    pub angle: f64,
    c: f64,
    s: f64,
    a1: [f64; 2],
    b1: [f64; 2],
}
impl Fit {
    pub fn map(&self, p: [f64; 2]) -> [f64; 2] {
        let dx = p[0] - self.a1[0];
        let dy = p[1] - self.a1[1];
        [self.b1[0] + self.c * dx - self.s * dy, self.b1[1] + self.s * dx + self.c * dy]
    }
    pub fn to_json(&self) -> Value {
        json!({ "scale": self.scale, "angle": self.angle })
    }
}
/// `fitTwoPoints(a1, a2, b1, b2)` → None when either pair is one point.
pub fn fit_two_points(a1: [f64; 2], a2: [f64; 2], b1: [f64; 2], b2: [f64; 2]) -> Option<Fit> {
    let (ax, ay) = (a2[0] - a1[0], a2[1] - a1[1]);
    let (bx, by) = (b2[0] - b1[0], b2[1] - b1[1]);
    let la = ax.hypot(ay);
    let lb = bx.hypot(by);
    if !(la > 1e-9) || !(lb > 1e-9) {
        return None;
    }
    let scale = lb / la;
    let angle = by.atan2(bx) - ay.atan2(ax);
    let c = angle.cos() * scale;
    let s = angle.sin() * scale;
    let na = angle.sin().atan2(angle.cos());
    Some(Fit { scale, angle: na, c, s, a1, b1 })
}
/// `turnedSize(w, h, angle)`.
pub fn turned_size(w: f64, h: f64, angle: f64) -> [f64; 2] {
    let c = angle.cos().abs();
    let s = angle.sin().abs();
    [w * c + h * s, w * s + h * c]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    #[test]
    fn areaclip_oracle() {
        // minimal PNG header: width 10, height 20
        let png = "data:image/png;base64,iVBORwAAAAAAAAAAAAAAAAAAAAoAAAAU";
        assert_eq!(png_size(&json!(png)), Some([10, 20]));
        assert_eq!(png_size(&json!("data:image/png;base64,AAAA")), None);
        assert_eq!(png_size(&json!("x")), None);
        assert_eq!(AREA_FORMAT, "cadcraft-area-clip");
        assert_eq!(AREA_KEY, "cadcraft.areaclip");
        assert_eq!(AREA_MAX_BYTES, 3145728);
        assert_eq!(AREA_MAX_PX, 8000);
        assert_eq!(AREA_DPI, [72, 150, 300]);
        rel(MM_PER_PT, 0.35277777777777775, 1e-15);
        assert_eq!(TINTS[0], "");
        let clip = clean_area_clip(&json!({
            "format": "cadcraft-area-clip", "v": 1, "app": "markupcraft", "source": "sheet-3", "sheet": "S1",
            "at": "2026-01-02T03:04:05Z", "label": "Area", "src": png, "px": [10, 20], "ptPerPx": 2,
            "real": { "mmPerPx": 0.5, "unit": "mm" }, "overlay": { "opacity": 2, "tint": "#D0312D" }, "shape": "ellipse"
        }));
        assert_eq!(clip["format"], json!("cadcraft-area-clip"));
        assert_eq!(clip["app"], json!("markupcraft"));
        assert_eq!(clip["px"], json!([10, 20]));
        assert_eq!(clip["real"], json!({ "mmPerPx": 0.5, "unit": "mm" }));
        assert_eq!(clip["overlay"], json!({ "opacity": 1.0, "tint": "#d0312d" }));
        assert_eq!(clip["shape"], json!("ellipse"));
        let cs = clean_area_clip(&json!(format!(
            "{{\"format\":\"cadcraft-area-clip\",\"v\":1,\"src\":\"{png}\",\"ptPerPx\":2,\"shape\":\"free\"}}"
        )));
        assert_eq!(cs["shape"], json!("free"));
        assert_eq!(cs["real"], Value::Null);
        assert_eq!(cs["overlay"], Value::Null);
        assert_eq!(cs["app"], json!(""));
        assert_eq!(clean_area_clip(&json!(null)), Value::Null);
        assert_eq!(clean_area_clip(&json!({ "format": "cadcraft-area-clip", "v": 2, "src": png, "ptPerPx": 2 })), Value::Null);
        assert_eq!(clean_area_clip(&json!({ "format": "craft", "v": 1, "src": png, "ptPerPx": 2 })), Value::Null);
        assert_eq!(clean_area_clip(&json!({ "format": "cadcraft-area-clip", "v": 1, "src": png, "ptPerPx": 0 })), Value::Null);
        let made = make_area_clip(&json!({
            "src": png, "ptPerPx": 2, "app": "detailcraft", "source": "s", "sheet": "sh", "label": "L",
            "real": { "mmPerPx": 3, "unit": "cm" }, "overlay": null, "shape": "rect", "at": "2026-02-01T00:00:00Z"
        }));
        assert_eq!(made["real"], json!({ "mmPerPx": 3.0, "unit": "cm" }));
        assert_eq!(made["shape"], json!("rect"));
        assert_eq!(made["at"], json!("2026-02-01T00:00:00Z"));
        let r = size_mm(Some(&clip), true).unwrap_or([0.0; 2]);
        assert_eq!(r, [5.0, 10.0]);
        let p = size_mm(Some(&clip), false).unwrap_or([0.0; 2]);
        rel(p[0], 7.055555555555555, 1e-12);
        rel(p[1], 14.11111111111111, 1e-12);
        assert!(size_mm(Some(&json!({ "px": [10, 20], "ptPerPx": 2, "real": null })), true).is_none());
        assert!(size_mm(Some(&json!({ "px": [10, 20], "ptPerPx": 0, "real": null })), false).is_none());
        let now = parse_date_ms("2026-01-02T04:00:00Z").unwrap_or(0.0);
        assert!(same_image(Some(&clip), 10, 20, now, 6.0 * 3600.0 * 1000.0));
        assert!(!same_image(Some(&clip), 10, 21, now, 6.0 * 3600.0 * 1000.0));
        assert!(!same_image(Some(&clip), 10, 20, parse_date_ms("2026-01-03T00:00:00Z").unwrap_or(0.0), 1000.0));
        assert!(same_image(Some(&clip), 10, 20, now, 0.0));
        let ep = ellipse_points([0.0, 0.0, 10.0, 6.0], 8);
        assert_eq!(ep.len(), 8);
        rel(ep[0][0], 10.0, 1e-12);
        rel(ep[0][1], 3.0, 1e-12);
        rel(ep[1][0], 8.535533905932738, 1e-12);
        rel(ep[1][1], 5.121320343559642, 1e-12);
        rel(ep[2][0], 5.0, 1e-12);
        rel(ep[2][1], 6.0, 1e-12);
        rel(ep[3][0], 1.4644660940672627, 1e-12);
        rel(ep[3][1], 5.121320343559643, 1e-12);
        rel(ep[4][0], 0.0, 1e-12);
        rel(ep[4][1], 3.0000000000000004, 1e-12);
        rel(ep[5][0], 1.4644660940672614, 1e-12);
        rel(ep[5][1], 0.8786796564403576, 1e-12);
        rel(ep[6][0], 4.999999999999999, 1e-12);
        rel(ep[6][1], 0.0, 1e-12);
        rel(ep[7][0], 8.535533905932738, 1e-12);
        rel(ep[7][1], 0.8786796564403572, 1e-12);
        assert_eq!(shape_box(&ep), Some([0.0, 0.0, 10.0, 6.0]));
        assert_eq!(shape_box(&[]), None);
        let mut px = vec![200u8, 200, 200, 255, 100, 50, 0, 255, 240, 240, 240, 128, 130, 130, 130, 255];
        overlay_pixels(&mut px, 235.0, "");
        assert_eq!(px, vec![0, 0, 0, 46, 83, 28, 0, 230, 240, 240, 240, 0, 23, 23, 23, 137]);
        let mut px2 = vec![200u8, 200, 200, 255, 100, 50, 0, 255, 240, 240, 240, 128, 130, 130, 130, 255];
        overlay_pixels(&mut px2, 235.0, "#1e48c8");
        assert_eq!(px2, vec![30, 72, 200, 46, 30, 72, 200, 230, 30, 72, 200, 0, 30, 72, 200, 137]);
        assert_eq!(pixels_for(100.0, 50.0, 300.0, 8000.0), [417.0, 208.0, 300.0]);
        assert_eq!(pixels_for(1000.0, 2000.0, 300.0, 500.0), [250.0, 500.0, 18.0]);
        assert_eq!(pixels_for(100.0, 50.0, 0.0, 8000.0), [1.0, 1.0, 1.0]);
        let fit = fit_two_points([0.0, 0.0], [10.0, 0.0], [100.0, 100.0], [100.0, 120.0]).expect("fit");
        rel(fit.scale, 2.0, 1e-12);
        rel(fit.angle, 1.5707963267948966, 1e-12);
        let m = fit.map([10.0, 10.0]);
        rel(m[0], 80.0, 1e-9);
        rel(m[1], 120.0, 1e-9);
        let m0 = fit.map([0.0, 0.0]);
        rel(m0[0], 100.0, 1e-12);
        rel(m0[1], 100.0, 1e-12);
        assert!(fit_two_points([0.0, 0.0], [0.0, 0.0], [1.0, 1.0], [2.0, 2.0]).is_none());
        let ts = turned_size(10.0, 20.0, std::f64::consts::FRAC_PI_2);
        rel(ts[0], 20.0, 1e-12);
        rel(ts[1], 10.000000000000002, 1e-12);
    }
}
