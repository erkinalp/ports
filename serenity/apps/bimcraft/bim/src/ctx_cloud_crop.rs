//! cloud-crop.js — a crop box for a point cloud (0.14; the JavaScript 0.14.0 `app/cloud-crop.js`): the points outside
//! a box are not drawn, not measured and not snapped to. Pure: no DOM, no three.js. The box lives in MODEL space (the
//! first model's IFC coordinates, metres, Z up), not in the cloud's own space: a cloud that was turned, registered or
//! placed still meets the same box. The drawing (`pointcloud-three.js` setCrop) cuts where the points are drawn, on
//! the graphics card; nothing here is run per point per frame.
//!
//!   crop = { on, hideInside, center [x, y, z], size [x, y, z], angle }   angle = degrees about the vertical,
//!                                                                         counter-clockwise from above
//!   normalize_crop(c) → crop (finite numbers, sizes ≥ 0.01 m, angle in (−180, 180]) · crop_key(c) · same_crop(a, b)
//!   keeps(crop, p) → true when the model-space point p [x, y, z] is kept (a box that is off keeps everything)
//!   box_to_model(crop) / model_to_box(crop) → column-major 4 × 4: the box's own axes (middle = 0) ↔ model space
//!   fit_bounds(min, max, margin) → the box round a model-space box (axis-aligned, angle 0, on)
//!   union_bounds(list of Bounds3) → Bounds3 | None
//!   move_face(crop, axis 0|1|2, side −1|+1, s) → the face reaches s (metres along the box's own axis, from its middle)
//!   encode_crop(c) / decode_crop(s) → text kept on a saved 3D view ("cx cy cz sx sy sz angle on hide") / crop | None
//!   stem(name) · JSON shapes (Crop::to_json / normalize_crop)
//! Open: `loadCrop`/`saveCrop` (localStorage per file name) — the storage driver stays in the UI.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use serde_json::Value as J;

use crate::js::{num_str, round, str_num};
use crate::util::M4;

pub const MIN_SIZE: f64 = 0.01;
const LIMIT: f64 = 1e9;

/// A crop box: on/off, whether the inside is hidden, its centre and size (metres) in model space, and its rotation
/// about the vertical in degrees (counter-clockwise from above).
#[derive(Debug, Clone, PartialEq)]
pub struct Crop {
    pub on: bool,
    pub hide_inside: bool,
    pub center: [f64; 3],
    pub size: [f64; 3],
    pub angle: f64,
}

impl Default for Crop {
    fn default() -> Self {
        Crop { on: false, hide_inside: false, center: [0.0, 0.0, 0.0], size: [1.0, 1.0, 1.0], angle: 0.0 }
    }
}

impl Crop {
    /// The JS shape of a crop (key order on, hideInside, center, size, angle).
    pub fn to_json(&self) -> J {
        serde_json::json!({
            "on": self.on,
            "hideInside": self.hide_inside,
            "center": [crate::js::jn(self.center[0]), crate::js::jn(self.center[1]), crate::js::jn(self.center[2])],
            "size": [crate::js::jn(self.size[0]), crate::js::jn(self.size[1]), crate::js::jn(self.size[2])],
            "angle": crate::js::jn(self.angle)
        })
    }
}

fn fin(x: f64) -> bool {
    x.is_finite() && x.abs() < LIMIT
}

fn num_of(v: Option<&J>) -> f64 {
    match v {
        None | Some(J::Null) => 0.0,
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                num_of(a.first())
            } else {
                f64::NAN
            }
        }
        Some(_) => f64::NAN,
    }
}

fn truthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().map_or(false, |x| x != 0.0 && !x.is_nan()),
        Some(J::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn wrap(a: f64) -> f64 {
    let v0 = if a.is_finite() { a } else { 0.0 };
    let v0 = if v0 == 0.0 { 0.0 } else { v0 };
    let mut v = ((v0 % 360.0) + 540.0) % 360.0 - 180.0;
    if v == -180.0 {
        v = 180.0;
    }
    round(v * 1e4) / 1e4
}

fn r6(x: f64) -> f64 {
    round(x * 1e6) / 1e6
}

fn normalize_values(on: bool, hide: bool, center: [f64; 3], size: [f64; 3], angle: f64) -> Crop {
    let center = [0, 1, 2].map(|k| if fin(center[k]) { center[k] } else { 0.0 });
    let size = [0, 1, 2].map(|k| if fin(size[k]) { MIN_SIZE.max(size[k].abs()) } else { 1.0 });
    Crop { on, hide_inside: hide, center, size, angle: wrap(angle) }
}

fn normalize_crop_value(c: &Crop) -> Crop {
    normalize_values(c.on, c.hide_inside, c.center, c.size, c.angle)
}

/// `normalizeCrop(c)`: finite numbers, sizes ≥ 0.01 m, angle in (−180, 180]; `None`/partial data takes the defaults.
pub fn normalize_crop(c: Option<&J>) -> Crop {
    let arr = |name: &str| -> [f64; 3] {
        let a = c.and_then(|v| v.get(name));
        [0, 1, 2].map(|k| match a.and_then(|v| v.get(k)) {
            Some(_) => num_of(a.and_then(|v| v.get(k))),
            None => f64::NAN,
        })
    };
    let on = truthy(c.and_then(|v| v.get("on")));
    let hide = truthy(c.and_then(|v| v.get("hideInside")));
    let angle = num_of(c.and_then(|v| v.get("angle")));
    let center = arr("center");
    let size_raw = arr("size");
    let size = [0, 1, 2].map(|k| if fin(size_raw[k]) { size_raw[k] } else { 1.0 });
    normalize_values(on, hide, center, size, if angle.is_finite() { angle } else { 0.0 })
}

/// `normalizeCrop` of this crop (idempotent cleaning).
pub fn normalize_crop_owned(c: &Crop) -> Crop {
    normalize_crop_value(c)
}

/// `cropKey(c)`: on, hide, centre and size rounded to 1e-6, angle, joined by spaces.
pub fn crop_key(c: &Crop) -> String {
    let x = normalize_crop_value(c);
    let mut parts: Vec<String> = vec![(if x.on { 1 } else { 0 }).to_string(), (if x.hide_inside { 1 } else { 0 }).to_string()];
    for v in x.center.iter().chain(x.size.iter()) {
        parts.push(num_str(r6(*v)));
    }
    parts.push(num_str(x.angle));
    parts.join(" ")
}

/// `sameCrop(a, b)`.
pub fn same_crop(a: &Crop, b: &Crop) -> bool {
    crop_key(a) == crop_key(b)
}

/// cos/sin of an angle in degrees, exact for multiples of 90.
fn cs(deg: f64) -> [f64; 2] {
    let q = deg / 90.0;
    if q.is_finite() && q == q.trunc() && q.abs() < 9e15 {
        let k = (((q as i64) % 4) + 4) % 4;
        let c = [1.0, 0.0, -1.0, 0.0][k as usize];
        let s = [0.0, 1.0, 0.0, -1.0][k as usize];
        return [c, s];
    }
    let a = deg * std::f64::consts::PI / 180.0;
    [a.cos(), a.sin()]
}

/// Is this model-space point kept? A box that is off keeps everything.
pub fn keeps(crop: &Crop, p: [f64; 3]) -> bool {
    let c = normalize_crop_value(crop);
    if !c.on {
        return true;
    }
    let [co, si] = cs(-c.angle);
    let dx = p[0] - c.center[0];
    let dy = p[1] - c.center[1];
    let dz = p[2] - c.center[2];
    let lx = co * dx - si * dy;
    let ly = si * dx + co * dy;
    let inside = lx.abs() <= c.size[0] / 2.0 && ly.abs() <= c.size[1] / 2.0 && dz.abs() <= c.size[2] / 2.0;
    if c.hide_inside { !inside } else { inside }
}

/// `boxToModel(crop)`: the box's own axes (middle = 0) to model space, column-major 4 × 4.
pub fn box_to_model(crop: &Crop) -> M4 {
    let c = normalize_crop_value(crop);
    let [co, si] = cs(c.angle);
    [co, si, 0.0, 0.0, -si, co, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, c.center[0], c.center[1], c.center[2], 1.0]
}

/// `modelToBox(crop)`: model space to the box's own axes, column-major 4 × 4.
pub fn model_to_box(crop: &Crop) -> M4 {
    let c = normalize_crop_value(crop);
    let [co, si] = cs(-c.angle);
    let mut m: M4 = [co, si, 0.0, 0.0, -si, co, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let tx = -c.center[0];
    let ty = -c.center[1];
    let tz = -c.center[2];
    m[12] = co * tx - si * ty;
    m[13] = si * tx + co * ty;
    m[14] = tz;
    m
}

/// A model-space bounding box in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct Bounds3 {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// `unionBounds(list)`: the combined box of the valid boxes, or `None` when there is none.
pub fn union_bounds(list: &[Bounds3]) -> Option<Bounds3> {
    let mut lo: Option<[f64; 3]> = None;
    let mut hi: Option<[f64; 3]> = None;
    for b in list {
        if !b.min.iter().chain(b.max.iter()).all(|v| fin(*v)) {
            continue;
        }
        lo = Some(match lo {
            Some(l) => [0, 1, 2].map(|k| l[k].min(b.min[k])),
            None => b.min,
        });
        hi = Some(match hi {
            Some(h) => [0, 1, 2].map(|k| h[k].max(b.max[k])),
            None => b.max,
        });
    }
    match (lo, hi) {
        (Some(min), Some(max)) => Some(Bounds3 { min, max }),
        _ => None,
    }
}

/// `fitBounds(min, max, margin)`: the box round a model-space box (axis-aligned, angle 0), on.
pub fn fit_bounds(min: [f64; 3], max: [f64; 3], margin: f64) -> Crop {
    let center = [0, 1, 2].map(|k| (min[k] + max[k]) / 2.0);
    let size = [0, 1, 2].map(|k| MIN_SIZE.max(max[k] - min[k] + 2.0 * margin));
    normalize_values(true, false, center, size, 0.0)
}

/// `moveFace(crop, axis, side, s)`: the face reaches s (metres along the box's own axis, from its middle); the other
/// face stays.
pub fn move_face(crop: &Crop, axis: usize, side: f64, s: f64) -> Crop {
    let c = normalize_crop_value(crop);
    if axis > 2 {
        return c;
    }
    let h = c.size[axis] / 2.0;
    let mut lo = -h;
    let mut hi = h;
    if side > 0.0 {
        hi = (lo + MIN_SIZE).max(s);
    } else {
        lo = (hi - MIN_SIZE).min(s);
    }
    let [co, si] = cs(c.angle);
    let shift = (lo + hi) / 2.0;
    let dir = match axis {
        0 => [co, si, 0.0],
        1 => [-si, co, 0.0],
        _ => [0.0, 0.0, 1.0],
    };
    let mut size = c.size;
    size[axis] = hi - lo;
    let center = [0, 1, 2].map(|k| c.center[k] + dir[k] * shift);
    normalize_values(c.on, c.hide_inside, center, size, c.angle)
}

/// `encodeCrop(c)`: the text kept on a saved 3D view ("cx cy cz sx sy sz angle on hide").
pub fn encode_crop(c: &Crop) -> String {
    let x = normalize_crop_value(c);
    let vals: Vec<String> = x.center.iter().chain(x.size.iter()).chain(std::iter::once(&x.angle)).map(|v| num_str(r6(*v))).collect();
    format!("{} {} {}", vals.join(" "), if x.on { 1 } else { 0 }, if x.hide_inside { 1 } else { 0 })
}

/// `decodeCrop(s)`: a crop from the saved text, checked (nine finite numbers, sizes positive); `None` otherwise.
pub fn decode_crop(s: &str) -> Option<Crop> {
    let a: Vec<f64> = s.split_whitespace().map(str_num).collect();
    if a.len() != 9 || !a.iter().all(|v| fin(*v)) || a[3] <= 0.0 || a[4] <= 0.0 || a[5] <= 0.0 {
        return None;
    }
    Some(normalize_values(a[7] == 1.0, a[8] == 1.0, [a[0], a[1], a[2]], [a[3], a[4], a[5]], a[6]))
}

/// `stem(name)`: a point-cloud file name without its extension, lower-cased.
pub fn stem(name: &str) -> String {
    let lower = name.to_lowercase();
    for ext in [".las", ".laz", ".e57", ".ply", ".obj", ".usdz", ".usdc", ".glb", ".pcd", ".ptx", ".pts", ".xyz"] {
        if let Some(s) = lower.strip_suffix(ext) {
            return s.to_string();
        }
    }
    lower
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crop(on: bool, hide: bool, center: [f64; 3], size: [f64; 3], angle: f64) -> Crop {
        Crop { on, hide_inside: hide, center, size, angle }
    }

    #[test]
    fn cloud_crop_normalize_keep_and_matrices() {
        // Node oracle values from app/cloud-crop.js (2026-12-20).
        let nc = normalize_crop(None);
        assert_eq!(nc, Crop::default());
        let j = |s: &str| serde_json::from_str::<J>(s).unwrap();
        let nc2 = normalize_crop(Some(&j(r#"{"on":1,"hideInside":1,"center":[1,2,3],"size":[-2,0,5],"angle":200}"#)));
        assert_eq!(nc2, crop(true, true, [1.0, 2.0, 3.0], [2.0, 0.01, 5.0], -160.0));
        let nc3 = normalize_crop(Some(&j(r#"{"center":["x",2,3],"size":[0.001,2,3],"angle":-180}"#)));
        assert_eq!(nc3, crop(false, false, [0.0, 2.0, 3.0], [0.01, 2.0, 3.0], 180.0));
        let nc4 = normalize_crop(Some(&j(r#"{"angle":180.0000123}"#)));
        assert_eq!(nc4.angle, -180.0);

        let cr = crop(true, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], 30.0);
        assert_eq!(crop_key(&cr), "1 0 10 20 5 8 6 4 30");
        assert!(same_crop(&cr, &crop(true, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], 30.0)));
        assert!(!same_crop(&cr, &crop(true, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.1], 30.0)));

        assert!(keeps(&cr, [10.0, 20.0, 5.0]));
        assert!(!keeps(&cr, [15.0, 20.0, 5.0]));
        assert!(!keeps(&cr, [20.0, 30.0, 5.0]));
        assert!(!keeps(&crop(true, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], 0.0), [15.0, 20.0, 5.0]));
        assert!(!keeps(&crop(true, true, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], 30.0), [10.0, 20.0, 5.0]));
        assert!(keeps(&crop(false, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], 30.0), [1000.0, 0.0, 0.0]));

        let b = box_to_model(&cr);
        assert_eq!(b[0], 0.8660254037844387);
        assert_eq!(b[1], 0.49999999999999994);
        assert_eq!((b[4], b[5], b[12], b[13], b[14]), (-0.49999999999999994, 0.8660254037844387, 10.0, 20.0, 5.0));
        let m = model_to_box(&cr);
        assert_eq!((m[0], m[1], m[4], m[5]), (0.8660254037844387, -0.49999999999999994, 0.49999999999999994, 0.8660254037844387));
        assert_eq!((m[12], m[13], m[14]), (-18.660254037844386, -12.320508075688775, -5.0));
        assert_eq!(
            box_to_model(&crop(true, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], 0.0)),
            [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 5.0, 1.0]
        );
        assert_eq!(
            box_to_model(&crop(true, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], 90.0)),
            [0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 5.0, 1.0]
        );
        assert_eq!(
            box_to_model(&crop(true, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], 180.0)),
            [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 5.0, 1.0]
        );
        assert_eq!(
            box_to_model(&crop(true, false, [10.0, 20.0, 5.0], [8.0, 6.0, 4.0], -90.0)),
            [0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 5.0, 1.0]
        );

        let ub = union_bounds(&[
            Bounds3 { min: [0.0, 0.0, 0.0], max: [10.0, 10.0, 10.0] },
            Bounds3 { min: [-5.0, 2.0, 2.0], max: [5.0, 20.0, 3.0] },
            Bounds3 { min: [0.0, 0.0, 0.0], max: [f64::NAN, 0.0, 0.0] },
        ]);
        assert_eq!(ub, Some(Bounds3 { min: [-5.0, 0.0, 0.0], max: [10.0, 20.0, 10.0] }));
        assert_eq!(union_bounds(&[]), None);
        let fb = fit_bounds([0.0, 10.0, 20.0], [10.0, 30.0, 40.0], 0.1);
        assert_eq!(fb, crop(true, false, [5.0, 20.0, 30.0], [10.2, 20.2, 20.2], 0.0));
        assert_eq!(fit_bounds([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], 0.5), crop(true, false, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 0.0));

        let mf0 = move_face(&cr, 0, 1.0, 10.0);
        assert_eq!(mf0.size, [14.0, 6.0, 4.0]);
        assert!((mf0.center[0] - 12.598076211353316).abs() < 1e-9 && (mf0.center[1] - 21.5).abs() < 1e-9 && mf0.center[2] == 5.0);
        let mf1 = move_face(&cr, 1, -1.0, -5.0);
        assert_eq!(mf1.size, [8.0, 8.0, 4.0]);
        assert!((mf1.center[0] - 10.5).abs() < 1e-9 && (mf1.center[1] - 19.133974596215563).abs() < 1e-9);
        let mf2 = move_face(&cr, 2, 1.0, 2.0);
        assert_eq!(mf2, cr);
        let mf3 = move_face(&cr, 0, -1.0, 3.99);
        assert_eq!(mf3.size, [0.01, 6.0, 4.0]);
        assert!((mf3.center[0] - 13.459771488118832).abs() < 1e-9 && (mf3.center[1] - 21.9975).abs() < 1e-9);

        let enc = encode_crop(&cr);
        assert_eq!(enc, "10 20 5 8 6 4 30 1 0");
        assert_eq!(decode_crop(&enc), Some(cr.clone()));
        assert_eq!(decode_crop("1 2 3"), None);
        assert_eq!(decode_crop("0 0 0 0 1 1 0 1 0"), None);
        assert_eq!(decode_crop("0 0 0 1 1 1 0 2 0"), Some(Crop::default()));
        assert_eq!(decode_crop(""), None);
        assert_eq!(stem("Scan_01.LAS"), "scan_01");
        assert_eq!(stem("cloud.e57"), "cloud");
        assert_eq!(stem("noext"), "noext");
    }
}
