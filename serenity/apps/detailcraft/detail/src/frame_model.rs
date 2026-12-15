//! frame-model.js — analytical section properties from a section outline (0.6 LC.4): polygon area/centroid/moments
//! (`polySection`), the catalogue torsion constant (`torsionJ`) and `sectionOf` (principal-axis handling for angles).

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
use crate::profiles::Profile;
use crate::sections::Loop;
use serde_json::{Value, json};

/// `polySection(loops)`: area, centroid and second moments of an outline in (u, v).
pub fn poly_section(loops: &[Loop]) -> Value {
    let mut a: f64 = 0.0;
    let mut su: f64 = 0.0;
    let mut sv: f64 = 0.0;
    let mut iuu: f64 = 0.0;
    let mut ivv: f64 = 0.0;
    let mut iuv: f64 = 0.0;
    for (k, lp) in loops.iter().enumerate() {
        let n = lp.len();
        let (mut aa, mut s1, mut s2, mut i1, mut i2, mut i12): (f64, f64, f64, f64, f64, f64) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for i in 0..n {
            let u0: f64 = lp[i][0];
            let v0: f64 = lp[i][1];
            let u1: f64 = lp[(i + 1) % n][0];
            let v1: f64 = lp[(i + 1) % n][1];
            let c = u0 * v1 - u1 * v0;
            aa += c;
            s1 += (u0 + u1) * c;
            s2 += (v0 + v1) * c;
            i2 += (u0 * u0 + u0 * u1 + u1 * u1) * c;
            i1 += (v0 * v0 + v0 * v1 + v1 * v1) * c;
            i12 += (u0 * v1 + 2.0 * u0 * v0 + 2.0 * u1 * v1 + u1 * v0) * c;
        }
        let sign = (if k == 0 { 1.0 } else { -1.0 }) * if aa == 0.0 { 1.0 } else { aa.signum() };
        a += sign * aa / 2.0;
        su += sign * s1 / 6.0;
        sv += sign * s2 / 6.0;
        ivv += sign * i2 / 12.0;
        iuu += sign * i1 / 12.0;
        iuv += sign * i12 / 24.0;
    }
    let cu = su / a;
    let cv = sv / a;
    let iyy = iuu - a * cv * cv;
    let izz = ivv - a * cu * cu;
    let iyz = iuv - a * cu * cv;
    let m = (iyy + izz) / 2.0;
    let r = ((iyy - izz) / 2.0).hypot(iyz);
    let angle = 0.5 * (-2.0 * iyz).atan2(iyy - izz) * 180.0 / std::f64::consts::PI;
    json!({
        "A": a, "cu": cu, "cv": cv, "Iyy": iyy, "Izz": izz, "Iyz": iyz,
        "I1": m + r, "I2": m - r,
        "angle": if iyz.abs() < 1e-9 * (iyy + izz) { 0.0 } else { angle }
    })
}
/// `torsionJ(p)` for a catalogue-style section.
pub fn torsion_j(p: &ShapeFields) -> f64 {
    let kind = p.kind.as_str();
    match kind {
        "I" => {
            if p.r > 0.0 {
                let (b, t_f, d, t_w, r) = (p.bf, p.tf, p.d, p.tw, p.r);
                let a = -0.042 + 0.2204 * t_w / t_f + 0.1355 * r / t_f - 0.0865 * r * t_w / (t_f * t_f) - 0.0725 * t_w * t_w / (t_f * t_f);
                let d1 = ((t_f + r).powi(2) + (r + t_w / 4.0) * t_w) / (2.0 * r + t_f);
                return 2.0 / 3.0 * b * t_f.powi(3) + (d - 2.0 * t_f) * t_w.powi(3) / 3.0 + 2.0 * a * d1.powi(4) - 0.420 * t_f.powi(4);
            }
            (2.0 * p.bf * p.tf.powi(3) + (p.d - p.tf) * p.tw.powi(3)) / 3.0
        }
        "C" => (2.0 * p.bf * p.tf.powi(3) + (p.d - p.tf) * p.tw.powi(3)) / 3.0,
        "L" => {
            let h = if p.h > 0.0 { p.h } else { p.b };
            ((p.b - p.t / 2.0) + (h - p.t / 2.0)) * p.t.powi(3) / 3.0
        }
        "RHS" => {
            let t = p.t;
            let am = (p.h - t) * (p.b - t);
            let per = 2.0 * ((p.h - t) + (p.b - t));
            4.0 * am * am * t / per
        }
        "CHS" => std::f64::consts::PI * (p.dd.powi(4) - (p.dd - 2.0 * p.t).powi(4)) / 32.0,
        "PL" => {
            let b = p.b.max(p.t);
            let t = p.b.min(p.t);
            b * t.powi(3) * (1.0 / 3.0 - 0.21 * (t / b) * (1.0 - t.powi(4) / (12.0 * b.powi(4))))
        }
        "T" => (p.bf * p.tf.powi(3) + (p.d - p.tf / 2.0) * p.tw.powi(3)) / 3.0,
        _ => f64::NAN,
    }
}
/// The shape fields `torsionJ` reads (all in mm).
pub struct ShapeFields {
    pub kind: String,
    pub bf: f64,
    pub tf: f64,
    pub d: f64,
    pub tw: f64,
    pub r: f64,
    pub b: f64,
    pub t: f64,
    pub h: f64,
    pub dd: f64,
}
fn fields(p: &Profile) -> ShapeFields {
    let s = &p.s;
    let f = |v: Option<f64>| v.unwrap_or(f64::NAN);
    ShapeFields {
        kind: s.kind.clone(),
        bf: f(s.bf),
        tf: f(s.tf),
        d: f(s.d),
        tw: f(s.tw),
        r: s.r.unwrap_or(0.0),
        b: f(s.b),
        t: f(s.t),
        h: s.h.unwrap_or(f(s.b)),
        dd: f(s.dd),
    }
}
/// `sectionOf(p, name)` (name defaults to p.name): area, Iy/Iz (principal for a rolled angle) and J.
pub fn section_of(p: &Profile, name: Option<&str>) -> Value {
    let loops = crate::sections::outline(&p.s, 16);
    let s = poly_section(&loops);
    let j = torsion_j(&fields(p));
    let a = if p.area.is_finite() && p.area > 0.0 { p.area } else { s["A"].as_f64().unwrap_or(0.0) };
    let angle = s["angle"].as_f64().unwrap_or(0.0);
    let nm = name.map(str::to_string).unwrap_or_else(|| p.name.clone());
    if angle == 0.0 {
        json!({ "name": nm, "A": a, "Iy": s["Iyy"], "Iz": s["Izz"], "J": j, "roll": 0.0 })
    } else {
        json!({ "name": nm, "A": a, "Iy": s["I1"], "Iz": s["I2"], "J": j, "roll": angle })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::get_profile_str;
    use serde_json::json as _j;
    #[test]
    fn section_properties() {
        let p = get_profile_str("W16x26", &[]).expect("W16x26");
        let s = section_of(&p, None);
        assert_eq!(s["name"], _j!("W16x26"));
        assert!((s["A"].as_f64().unwrap_or(0.0) - 4958.843024751711).abs() < 1e-3);
        assert!((s["Iy"].as_f64().unwrap_or(0.0) - 125641944.51380448).abs() < 1e-2);
        assert!((s["Iz"].as_f64().unwrap_or(0.0) - 3993061.024293942).abs() < 1e-2);
        assert_eq!(s["roll"].as_f64(), Some(0.0));
        assert!(s["J"].as_f64().unwrap_or(0.0) > 0.0);
    }
}
