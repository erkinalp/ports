//! picture.js (0.8 D8.15): reference pictures in the model — a copied area of a sheet pasted at its true size, lying
//! flat on a level under the steel: cleanPicture, pictureFromClip, readPictures, size/corners, clipboard recency.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop
)]

use crate::areaclip::{clean_area_clip, parse_date_ms, png_size, size_mm};
use crate::ids_record::ids_hash;
use serde_json::{Map, Value, json};

pub const MAX_PICTURES: usize = 50;
pub const OPACITY_MIN: f64 = 0.05;
pub use crate::ids_record::ids_hash as src_hash;

fn java_number(v: Option<&Value>) -> f64 {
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
                java_number(Some(&a[0]))
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}
fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                format!("{}", n.as_f64().unwrap_or(0.0))
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        Value::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { js_str(x) }).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_string(),
    }
}
fn line(v: Option<&Value>, n: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js_str(x),
    };
    let cleaned: String = s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).collect();
    cleaned.trim().chars().take(n).collect()
}
fn is_hash(s: &str) -> bool {
    s.len() == 19 && s.starts_with("cc53-") && s[5..].chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}
/// `cleanPicture(raw)`: untrusted picture fields, or null.
pub fn clean_picture(raw: &Value) -> Value {
    let Some(obj) = raw.as_object() else { return Value::Null };
    let mut px: Vec<f64> = Vec::new();
    if let Some(arr) = obj.get("px").and_then(Value::as_array) {
        for x in arr {
            px.push(java_number(Some(x)));
        }
    }
    if px.len() != 2 || px.iter().any(|v| !v.is_finite() || v.fract() != 0.0 || *v < 1.0 || *v > 8000.0) {
        return Value::Null;
    }
    let k = java_number(obj.get("mmPerPx"));
    let x = java_number(obj.get("x"));
    let y = java_number(obj.get("y"));
    let z = java_number(obj.get("z"));
    let o = java_number(obj.get("opacity"));
    if !(k > 0.0 && k <= 1e5) || ![x, y, z].iter().all(|v| v.is_finite() && v.abs() <= 1e7) {
        return Value::Null;
    }
    let opacity = if o.is_finite() { OPACITY_MIN.max(1.0f64.min(o)) } else { 1.0 };
    let hash = obj.get("hash").and_then(Value::as_str).filter(|h| is_hash(h)).unwrap_or("");
    json!({
        "name": line(obj.get("name"), 120), "hash": hash, "px": [px[0] as i64, px[1] as i64],
        "mmPerPx": k, "x": x, "y": y, "z": z, "opacity": opacity,
        "size": if obj.get("size").and_then(Value::as_str) == Some("paper") { "paper" } else { "real" }
    })
}
/// `pictureFromClip(raw, { at })`: a clip → the picture to add at `at`, with its PNG.
pub fn picture_from_clip(raw: &Value, at: [f64; 3]) -> Value {
    let clip = clean_area_clip(raw);
    if !clip.is_object() {
        return Value::Null;
    }
    let size = if clip.get("real").is_some_and(|r| !r.is_null()) { "real" } else { "paper" };
    let Some(dims) = size_mm(Some(&clip), size == "real") else { return Value::Null };
    let w = dims[0];
    let clip_px = clip.get("px").and_then(Value::as_array).cloned().unwrap_or_default();
    let px0 = clip_px.first().and_then(Value::as_f64).unwrap_or(1.0);
    let px1 = clip_px.get(1).and_then(Value::as_f64).unwrap_or(1.0);
    let nonempty = |k: &str| clip.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(ToString::to_string);
    let name = nonempty("label").or_else(|| nonempty("sheet")).or_else(|| nonempty("source")).unwrap_or_default();
    let opacity = match clip.get("overlay") {
        Some(Value::Object(ov)) => ov.get("opacity").cloned().unwrap_or(json!(1)),
        _ => json!(1),
    };
    let src = clip.get("src").and_then(Value::as_str).unwrap_or("");
    let hash = ids_hash(src);
    let raw_pic = json!({
        "name": name, "px": [px0, px1], "mmPerPx": w / px0, "x": at[0], "y": at[1], "z": at[2],
        "opacity": opacity, "size": size, "hash": hash
    });
    let picture = clean_picture(&raw_pic);
    if !picture.is_object() {
        return Value::Null;
    }
    json!({ "picture": picture, "src": clip.get("src"), "size": size, "clip": clip })
}
/// `readPictures(list)`: the file's pictures with PNGs that read (header must match px), at most 50.
pub fn read_pictures(list: &Value) -> Value {
    let arr = list.as_array().cloned().unwrap_or_default();
    let mut pictures: Vec<Value> = Vec::new();
    let mut srcs: Vec<Value> = Vec::new();
    let mut dropped = 0usize;
    for raw in arr.iter().take(MAX_PICTURES) {
        let p = clean_picture(raw);
        let src = raw.get("src").cloned().unwrap_or(Value::Null);
        let wh = png_size(&src);
        let p_px = p.get("px").and_then(Value::as_array).cloned().unwrap_or_default();
        let ok_px = match wh {
            Some(wh) => {
                p_px.first().and_then(Value::as_u64) == Some(wh[0] as u64) && p_px.get(1).and_then(Value::as_u64) == Some(wh[1] as u64)
            }
            None => false,
        };
        if !p.is_object() || wh.is_none() || !ok_px {
            dropped += 1;
            continue;
        }
        let hash = ids_hash(src.as_str().unwrap_or(""));
        let mut m = Map::new();
        if let Some(id) = raw.get("id") {
            m.insert("id".into(), id.clone());
        }
        for (k, v) in p.as_object().into_iter().flatten() {
            if k == "hash" {
                m.insert("hash".into(), json!(hash));
            } else {
                m.insert(k.clone(), v.clone());
            }
        }
        pictures.push(Value::Object(m));
        srcs.push(src);
    }
    if arr.len() > MAX_PICTURES {
        dropped += arr.len() - MAX_PICTURES;
    }
    json!({ "pictures": pictures, "srcs": srcs, "dropped": dropped })
}
/// `pictureSizeMm(p)`.
pub fn picture_size_mm(p: &Value) -> [f64; 2] {
    let px = p.get("px").and_then(Value::as_array).cloned().unwrap_or_default();
    let k = p.get("mmPerPx").and_then(Value::as_f64).unwrap_or(0.0);
    [px.first().and_then(Value::as_f64).unwrap_or(0.0) * k, px.get(1).and_then(Value::as_f64).unwrap_or(0.0) * k]
}
/// `pictureCorners(p)`.
pub fn picture_corners(p: &Value) -> [[f64; 3]; 4] {
    let [w, h] = picture_size_mm(p);
    let x = p.get("x").and_then(Value::as_f64).unwrap_or(0.0);
    let y = p.get("y").and_then(Value::as_f64).unwrap_or(0.0);
    let z = p.get("z").and_then(Value::as_f64).unwrap_or(0.0);
    [[x - w / 2.0, y - h / 2.0, z], [x + w / 2.0, y - h / 2.0, z], [x + w / 2.0, y + h / 2.0, z], [x - w / 2.0, y + h / 2.0, z]]
}
/// `clipTime(dc)`: when a DetailCraft clip was made (base-36 prefix of its source), NaN when unknown.
pub fn clip_time(dc: Option<&Value>) -> f64 {
    let source = match dc.and_then(|d| d.get("source")) {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(false)) => String::new(),
        Some(Value::Number(n)) if n.as_f64() == Some(0.0) => String::new(),
        Some(Value::String(s)) if s.is_empty() => String::new(),
        Some(x) => js_str(x),
    };
    let head = source.split('-').next().unwrap_or("");
    if head.is_empty() {
        return f64::NAN;
    }
    let mut val = 0.0f64;
    let mut any = false;
    for c in head.chars() {
        let d = match c.to_ascii_lowercase() {
            c if c.is_ascii_digit() => c as i32 - '0' as i32,
            c if ('a'..='z').contains(&c) => c as i32 - 'a' as i32 + 10,
            _ => break,
        };
        if d >= 36 {
            break;
        }
        val = val * 36.0 + d as f64;
        any = true;
    }
    if any { val } else { f64::NAN }
}
/// `areaClipNewer(area, dcClip, dcAt)`: a copied area wins over DetailCraft's own clipboard when newer.
pub fn area_clip_newer(area: Option<&Value>, dc_clip: Option<&Value>, dc_at: f64) -> bool {
    let Some(a) = area.filter(|v| v.is_object()) else { return false };
    if !dc_clip.is_some_and(|v| v.is_object()) {
        return true;
    }
    let at = a.get("at").and_then(Value::as_str).unwrap_or("");
    let Some(ts) = parse_date_ms(at) else { return false };
    dc_at.is_finite() && ts > dc_at
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picture_oracle() {
        let png = "data:image/png;base64,iVBORwAAAAAAAAAAAAAAAAAAAAoAAAAU";
        assert_eq!(MAX_PICTURES, 50);
        assert_eq!(OPACITY_MIN, 0.05);
        let pic = json!({ "name": " Area ", "px": [10, 20], "mmPerPx": 0.5, "x": 100, "y": 200, "z": 300, "opacity": 2, "size": "paper", "hash": "cc53-0123456789abcd" });
        let cp = clean_picture(&pic);
        assert_eq!(cp["name"], json!("Area"));
        assert_eq!(cp["opacity"], json!(1.0));
        assert_eq!(cp["size"], json!("paper"));
        assert_eq!(cp["hash"], json!("cc53-0123456789abcd"));
        assert_eq!(clean_picture(&json!({ "px": [1.5, 2], "mmPerPx": 1, "x": 0, "y": 0, "z": 0 })), Value::Null);
        let c2 = clean_picture(&json!({ "px": [10, 20], "mmPerPx": 1, "x": 0, "y": 0, "z": 0, "hash": "bad", "opacity": 0.01 }));
        assert_eq!(c2["hash"], json!(""));
        assert_eq!(c2["opacity"], json!(0.05));
        assert_eq!(c2["size"], json!("real"));
        let fclip = clean_area_clip(&json!({
            "format": "cadcraft-area-clip", "v": 1, "src": png, "ptPerPx": 2, "sheet": "S1", "label": "", "source": "src1",
            "real": null, "overlay": { "opacity": 0.4, "tint": "" }, "shape": "rect", "at": "2026-01-02T03:04:05Z"
        }));
        let fc = picture_from_clip(&fclip, [1.0, 2.0, 3.0]);
        assert_eq!(fc["picture"]["name"], json!("S1"));
        assert_eq!(fc["picture"]["hash"], json!("cc53-0db03a98dcd6ec"));
        assert_eq!(fc["picture"]["px"], json!([10, 20]));
        assert!((fc["picture"]["mmPerPx"].as_f64().unwrap_or(0.0) - 0.7055555555555555).abs() < 1e-15);
        assert_eq!(fc["picture"]["x"], json!(1.0));
        assert_eq!(fc["picture"]["opacity"], json!(0.4));
        assert_eq!(fc["picture"]["size"], json!("paper"));
        assert_eq!(fc["src"], json!(png));
        assert_eq!(fc["size"], json!("paper"));
        assert_eq!(fc["clip"]["source"], json!("src1"));
        assert_eq!(picture_from_clip(&json!(null), [0.0; 3]), Value::Null);
        let rfile = json!({ "px": [10, 20], "mmPerPx": 0.5, "x": 0, "y": 0, "z": 0, "size": "real", "hash": "", "src": png, "id": "g1" });
        let mut list = vec![rfile.clone()];
        list.push(json!({ "px": [9, 9], "mmPerPx": 0.5, "x": 0, "y": 0, "z": 0, "size": "real", "hash": "", "src": png, "id": "g2" }));
        for id in ["g3", "g4", "g5", "g6"] {
            let mut x = rfile.clone();
            x["id"] = json!(id);
            list.push(x);
        }
        let rp = read_pictures(&json!(list));
        assert_eq!(rp["dropped"], json!(1));
        assert_eq!(rp["pictures"].as_array().map_or(0, Vec::len), 5);
        assert_eq!(rp["pictures"][0]["id"], json!("g1"));
        assert_eq!(rp["pictures"][0]["hash"], json!("cc53-0db03a98dcd6ec"));
        assert_eq!(rp["srcs"][0], json!(png));
        assert_eq!(rp["pictures"][1]["id"], json!("g3"));
        assert_eq!(picture_size_mm(&pic), [5.0, 10.0]);
        assert_eq!(picture_corners(&pic), [[97.5, 195.0, 300.0], [102.5, 195.0, 300.0], [102.5, 205.0, 300.0], [97.5, 205.0, 300.0]]);
        assert_eq!(clip_time(Some(&json!({ "source": "m123abc-xyz" }))), 47953190136.0);
        assert!(clip_time(Some(&json!({ "source": "-x" }))).is_nan());
        assert!(clip_time(None).is_nan());
        assert_eq!(clip_time(Some(&json!({ "source": "zzz" }))), 46655.0);
        let t1 = parse_date_ms("2026-01-02T03:04:05Z").unwrap_or(0.0);
        let t0 = parse_date_ms("2026-01-02T03:00:00Z").unwrap_or(0.0);
        assert!(!area_clip_newer(None, None, f64::NAN));
        assert!(area_clip_newer(Some(&json!({ "at": "2026-01-02T03:04:05Z" })), None, f64::NAN));
        assert!(area_clip_newer(Some(&json!({ "at": "2026-01-02T03:04:05Z" })), Some(&json!({ "source": "0" })), t0));
        let _ = t1;
        assert!(!area_clip_newer(Some(&json!({ "at": "bad" })), Some(&json!({})), t0));
        assert!(!area_clip_newer(Some(&json!({ "at": "2026-01-02T03:04:05Z" })), Some(&json!({ "source": "zzz" })), f64::NAN));
        assert_eq!(src_hash("abc"), "cc53-11f9f91ac18c8d");
    }
}
