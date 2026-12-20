//! app/fem/hinge.js (0.9 SU.1056): plastic section capacity and the hinge yield function for nonlinear static
//! analysis — exact uniaxial fully plastic N–M for rectangle-built sections, biaxial μ surface, rectBiaxial check.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct Rects {
    pub c: f64,
    pub h: f64,
    pub b: f64,
}
/// Fully plastic capacity of one section shape, with its uniaxial M(N) tables.
#[derive(Clone, Debug)]
pub struct Plastic {
    pub ok: bool,
    pub why: Option<&'static str>,
    pub np: f64,
    pub a: f64,
    pub mpy0: f64,
    pub mpz0: f64,
    pub fy: f64,
    pub strong_is_y: bool,
    ty: Vec<f64>,
    tz: Vec<f64>,
}
pub fn rects_area(rects: &[Rects]) -> f64 {
    rects.iter().map(|r| r.h * r.b).sum()
}
fn forces(rects: &[Rects], fy: f64, y0: f64) -> (f64, f64) {
    let mut n = 0.0;
    let mut m = 0.0;
    for r in rects {
        let (lo, hi) = (r.c - r.h / 2.0, r.c + r.h / 2.0);
        let a0 = lo.max(y0);
        let la = (hi - a0).max(0.0);
        let b1 = hi.min(y0);
        let lb = (b1 - lo).max(0.0);
        n += fy * r.b * (la - lb);
        m += fy * r.b * (la * (a0 + hi) / 2.0 - lb * (lo + b1) / 2.0);
    }
    (n, m)
}
/// `rectsMoment(rects, fy, N)`: fully plastic moment of rectangles under axial force N (tension +).
pub fn rects_moment(rects: &[Rects], fy: f64, n: f64) -> f64 {
    if rects.is_empty() {
        return 0.0;
    }
    let lo = rects.iter().map(|r| r.c - r.h / 2.0).fold(f64::INFINITY, f64::min);
    let hi = rects.iter().map(|r| r.c + r.h / 2.0).fold(f64::NEG_INFINITY, f64::max);
    let np = fy * rects_area(rects);
    let nn = n.abs().min(np);
    let (mut a, mut b) = (lo, hi);
    for _ in 0..80 {
        let m = (a + b) / 2.0;
        if forces(rects, fy, m).0 > nn {
            a = m;
        } else {
            b = m;
        }
    }
    forces(rects, fy, (a + b) / 2.0).1.abs()
}
fn rects_for(shape: &Value, axis: &str) -> Option<Vec<Rects>> {
    let kind = shape.get("kind").and_then(Value::as_str)?;
    let g = |k: &str| shape.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    if kind == "I" {
        let (d, bf, tw, tf) = (g("d"), g("bf"), g("tw"), g("tf"));
        if axis == "strong" {
            return Some(vec![
                Rects { c: (d - tf) / 2.0, h: tf, b: bf },
                Rects { c: -(d - tf) / 2.0, h: tf, b: bf },
                Rects { c: 0.0, h: d - 2.0 * tf, b: tw },
            ]);
        }
        return None;
    }
    if kind == "rect" {
        let (b, h) = (g("b"), g("h"));
        return Some(if axis == "strong" {
            vec![Rects { c: 0.0, h: b.max(h), b: b.min(h) }]
        } else {
            vec![Rects { c: 0.0, h: b.min(h), b: b.max(h) }]
        });
    }
    None
}
fn weak_fix(shape: &Value) -> Option<Vec<Rects>> {
    if shape.get("kind").and_then(Value::as_str) != Some("I") {
        return None;
    }
    let g = |k: &str| shape.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let (d, bf, tw, tf) = (g("d"), g("bf"), g("tw"), g("tf"));
    Some(vec![Rects { c: 0.0, h: bf, b: 2.0 * tf }, Rects { c: 0.0, h: tw, b: d - 2.0 * tf }])
}
/// `plasticOf(section, fy)`: capacities by the 257-point uniaxial tables, or why not.
pub fn plastic_of(section: &Value, fy: f64) -> Plastic {
    let null = |why: &'static str| Plastic {
        ok: false,
        why: Some(why),
        np: 0.0,
        a: 0.0,
        mpy0: 0.0,
        mpz0: 0.0,
        fy,
        strong_is_y: true,
        ty: Vec::new(),
        tz: Vec::new(),
    };
    let Some(shape) = section.get("shape").filter(|s| s.is_object()) else { return null("no-shape") };
    if !(fy > 0.0) {
        return null("no-fy");
    }
    let g = |k: &str| shape.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let kind = shape.get("kind").and_then(Value::as_str).unwrap_or("");
    let ok = (kind == "I" && g("d") > 2.0 * g("tf") && g("bf") > 0.0 && g("tw") > 0.0 && g("tf") > 0.0)
        || (kind == "rect" && g("b") > 0.0 && g("h") > 0.0);
    if !ok {
        return null("bad-shape");
    }
    let Some(strong) = rects_for(shape, "strong") else { return null("bad-shape") };
    let weak = if kind == "I" { weak_fix(shape) } else { rects_for(shape, "weak") };
    let Some(weak) = weak else { return null("bad-shape") };
    let y_strong = !(section.get("Iz").and_then(Value::as_f64).unwrap_or(0.0) > section.get("Iy").and_then(Value::as_f64).unwrap_or(0.0));
    let (ry, rz) = if y_strong { (&strong, &weak) } else { (&weak, &strong) };
    let a = rects_area(ry);
    let np = fy * a;
    const K: usize = 257;
    let mut ty = vec![0.0; K];
    let mut tz = vec![0.0; K];
    for i in 0..K {
        let n = np * i as f64 / (K - 1) as f64;
        ty[i] = rects_moment(ry, fy, n);
        tz[i] = rects_moment(rz, fy, n);
    }
    Plastic { ok: true, why: None, np, a, mpy0: ty[0], mpz0: tz[0], fy, strong_is_y: y_strong, ty, tz }
}
impl Plastic {
    /// `at(|N|)` → [Mpy(N), Mpz(N)] by linear interpolation of the uniaxial tables.
    pub fn at(&self, n: f64) -> [f64; 2] {
        let k = self.ty.len();
        if k < 2 {
            return [0.0, 0.0];
        }
        let x = (n.abs() / self.np).min(1.0) * (k - 1) as f64;
        let i = (x.floor() as usize).min(k - 2);
        let w = x - i as f64;
        let f = |t: &Vec<f64>| (t[i] + w * (t[i + 1] - t[i])).max(1e-4 * t[0]);
        [f(&self.ty), f(&self.tz)]
    }
}
/// `gauge(cap, N, My, Mz)`: yield function value and its gradients.
pub fn gauge(cap: &Plastic, n: f64, my: f64, mz: f64) -> Value {
    let [a, b] = cap.at(n);
    let ey = my / a;
    let ez = mz / b;
    let mu = (ey * ey + ez * ez).sqrt();
    if mu < 1e-14 {
        return json!({ "mu": mu, "gy": 0.0, "gz": 0.0, "mpy": a, "mpz": b });
    }
    json!({ "mu": mu, "gy": ey / (a * mu), "gz": ez / (b * mu), "mpy": a, "mpz": b })
}

fn clip_poly(p: &[[f64; 2]], nx: f64, ny: f64, c: f64, sgn: f64) -> Vec<[f64; 2]> {
    let f = |q: [f64; 2]| sgn * (nx * q[0] + ny * q[1] - c);
    let mut out = Vec::new();
    for i in 0..p.len() {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        let fa = f(a);
        let fb = f(b);
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa >= 0.0) != (fb >= 0.0) {
            let t = fa / (fa - fb);
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    out
}

fn prop(p: &[[f64; 2]]) -> (f64, f64, f64) {
    let mut area = 0.0;
    let mut sz = 0.0;
    let mut sy = 0.0;
    for i in 0..p.len() {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        let cr = a[0] * b[1] - b[0] * a[1];
        area += cr / 2.0;
        sz += (a[0] + b[0]) * cr / 6.0;
        sy += (a[1] + b[1]) * cr / 6.0;
    }
    let sg = if area > 0.0 {
        1.0
    } else if area < 0.0 {
        -1.0
    } else {
        0.0
    };
    (area.abs(), sg * sz, sg * sy)
}

/// `rectBiaxial(b, h, fy, theta, c)`: exact fully plastic moment pair of a rectangle b × h for a tilted neutral
/// axis, for checking the biaxial approximation.
pub fn rect_biaxial(b: f64, h: f64, fy: f64, theta: f64, c: f64) -> Value {
    let nx = theta.cos();
    let ny = theta.sin();
    let poly = [[-b / 2.0, -h / 2.0], [b / 2.0, -h / 2.0], [b / 2.0, h / 2.0], [-b / 2.0, h / 2.0]];
    let up = prop(&clip_poly(&poly, nx, ny, c, 1.0));
    let dn = prop(&clip_poly(&poly, nx, ny, c, -1.0));
    json!({
        "N": fy * (up.0 - dn.0),
        "My": fy * (up.2 - dn.2),
        "Mz": fy * (up.1 - dn.1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn plastic_and_gauge() {
        let cap = plastic_of(
            &json!({ "A": 9000, "Iy": 3.2e8, "Iz": 2.1e7, "shape": { "kind": "I", "d": 400, "bf": 200, "tw": 10, "tf": 16 } }),
            345.0,
        );
        assert!(cap.ok);
        assert!((cap.np - 3477600.0).abs() < 1e-9);
        assert!((cap.a - 10080.0).abs() < 1e-9);
        assert!((cap.mpy0 - 540739200.0).abs() < 1e-6);
        assert!((cap.mpz0 - 113574000.0).abs() < 1e-6);
        assert!(cap.strong_is_y);
        let at = cap.at(100000.0);
        assert!((at[0] - 540011476.171875).abs() < 1e-3);
        assert!((at[1] - 113555806.90429686).abs() < 1e-3);
        let cr = plastic_of(&json!({ "A": 180000, "Iy": 5.4e9, "Iz": 1.35e9, "shape": { "kind": "rect", "b": 300, "h": 600 } }), 28.0);
        assert!((cr.np - 5040000.0).abs() < 1e-9);
        assert!((cr.mpy0 - 756000000.0).abs() < 1e-6);
        assert!((cr.mpz0 - 378000000.0).abs() < 1e-6);
        let gu = gauge(&cap, 100000.0, 30000000.0, 10000000.0);
        assert!((gu["mu"].as_f64().unwrap_or(0.0) - 0.10412146603129821).abs() < 1e-12);
        assert!((gu["gy"].as_f64().unwrap_or(0.0) - 9.880410795423448e-10).abs() < 1e-20);
        assert!((gu["gz"].as_f64().unwrap_or(0.0) - 7.448023364502784e-9).abs() < 1e-18);
        assert_eq!(rects_area(&[Rects { c: 0.0, h: 10.0, b: 5.0 }]), 50.0);
        assert_eq!(rects_moment(&[Rects { c: 0.0, h: 10.0, b: 5.0 }], 100.0, 0.0), 12500.0);
        let bad = plastic_of(&json!({ "shape": { "kind": "rect", "b": 0.0, "h": 600.0 } }), 28.0);
        assert!(!bad.ok);
        assert_eq!(bad.why, Some("bad-shape"));
        // rectBiaxial oracle values from node
        let r = rect_biaxial(300.0, 500.0, 355.0, 0.0, 0.0);
        assert!((r["N"].as_f64().unwrap_or(0.0) - 0.0).abs() < 1e-9);
        assert!((r["My"].as_f64().unwrap_or(0.0) - 0.0).abs() < 1e-9);
        assert!((r["Mz"].as_f64().unwrap_or(0.0) - 3993750000.0).abs() < 1e-3);
        let r = rect_biaxial(300.0, 500.0, 355.0, 0.0, 100.0);
        assert!((r["N"].as_f64().unwrap_or(0.0) - -35500000.0).abs() < 1e-6);
        assert!((r["My"].as_f64().unwrap_or(0.0) - 0.0).abs() < 1e-6);
        assert!((r["Mz"].as_f64().unwrap_or(0.0) - 2218749999.9999995).abs() < 1e-3);
        let r = rect_biaxial(300.0, 500.0, 355.0, 0.5, 0.0);
        assert!((r["N"].as_f64().unwrap_or(0.0) - 0.0).abs() < 1e-6);
        assert!((r["My"].as_f64().unwrap_or(0.0) - 4040362164.4697003).abs() < 1e-3);
        assert!((r["Mz"].as_f64().unwrap_or(0.0) - 2890120044.8397784).abs() < 1e-3);
        let r = rect_biaxial(300.0, 500.0, 355.0, std::f64::consts::FRAC_PI_4, 50.0);
        assert!((r["N"].as_f64().unwrap_or(0.0) - -15061374.439273464).abs() < 1e-4);
        assert!((r["My"].as_f64().unwrap_or(0.0) - 5325000000.0).abs() < 1e-3);
        assert!((r["Mz"].as_f64().unwrap_or(0.0) - 1597500000.0000002).abs() < 1e-3);
        let r = rect_biaxial(200.0, 400.0, 400.0, 0.3, -30.0);
        assert!((r["N"].as_f64().unwrap_or(0.0) - 10048815.374765618).abs() < 1e-4);
        assert!((r["My"].as_f64().unwrap_or(0.0) - 1319834665.001059).abs() < 1e-3);
        assert!((r["Mz"].as_f64().unwrap_or(0.0) - 1238084443.5054526).abs() < 1e-3);
    }
}
