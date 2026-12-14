//! rc/bars.js — a reinforcing bar as the polyline of its straight legs' centre lines meeting at bend vertices, each bend an
//! arc of one centre-line radius (cc-rc, 0.9 RC.1). No DOM, millimetres.

use crate::js::{acos, cos, hypot3, sin};
use crate::rebar::Bar;
use serde_json::{Map, Value, json};
use std::f64::consts::FRAC_1_SQRT_2;

type V3 = [f64; 3];
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn length(a: V3) -> f64 {
    hypot3(a[0], a[1], a[2])
}
fn norm(a: V3) -> V3 {
    let l = length(a);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// The bend a bar takes: kind `main` (hooks of main bars) or `tie` (stirrups, ties, links).
#[derive(Clone, Copy, Debug)]
pub struct Bend {
    pub d: f64,
    pub rc: f64,
    pub clause: &'static str,
}
/// `bend(bar, kind)`.
pub fn bend(bar: &Bar, kind: &str) -> Bend {
    if kind == "tie" && bar.set != "bs" {
        let d = if bar.db <= 16.0 + 1e-6 { 4.0 } else { 6.0 } * bar.db;
        return Bend { d, rc: d / 2.0 + bar.db / 2.0, clause: "ACI 318-19 Table 25.3.2" };
    }
    Bend {
        d: bar.bend_d,
        rc: bar.bend_d / 2.0 + bar.db / 2.0,
        clause: if bar.set == "bs" { "BS 8666:2020" } else { "ACI 318-19 Table 25.3.1" },
    }
}
/// A hook tail.
#[derive(Clone, Copy, Debug)]
pub struct Tail {
    pub value: f64,
    pub clause: &'static str,
}
/// `hookTail(bar, deg, code, kind)`.
pub fn hook_tail(bar: &Bar, deg: f64, code: &str, kind: &str) -> Tail {
    let d = bar.db;
    if code == "ec2" {
        if deg >= 150.0 {
            return Tail { value: f64::max(5.0 * d, 50.0), clause: "EN 1992-1-1 Figure 8.5" };
        }
        return Tail { value: f64::max(10.0 * d, 70.0), clause: "EN 1992-1-1 Figure 8.5" };
    }
    if kind == "main" {
        if deg >= 180.0 {
            return Tail { value: f64::max(4.0 * d, 65.0), clause: "ACI 318-19 Table 25.3.1" };
        }
        return Tail { value: 12.0 * d, clause: "ACI 318-19 Table 25.3.1" };
    }
    if deg >= 180.0 {
        return Tail { value: f64::max(4.0 * d, 65.0), clause: "ACI 318-19 Table 25.3.2" };
    }
    if deg >= 135.0 {
        return Tail { value: f64::max(6.0 * d, 75.0), clause: "ACI 318-19 Table 25.3.2" };
    }
    let value = if d <= 16.0 + 1e-6 { f64::max(6.0 * d, 75.0) } else { 12.0 * d };
    Tail { value, clause: "ACI 318-19 Table 25.3.2" }
}
/// A segment of the bar's centre line: a straight leg or an arc.
#[derive(Clone, Debug)]
pub enum Seg {
    Line { a: V3, b: V3 },
    Arc { a: V3, m: V3, b: V3, c: V3, r: f64, angle: f64 },
}
/// `segments(pts, rc)`.
pub fn segments(pts: &[V3], rc: f64) -> Vec<Seg> {
    let n = pts.len();
    if n < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut cur = pts.first().copied().unwrap_or([0.0; 3]);
    for i in 1..n.saturating_sub(1) {
        let (Some(&p0), Some(&p1), Some(&p2)) = (pts.get(i - 1), pts.get(i), pts.get(i + 1)) else { continue };
        let a = norm(sub(p1, p0));
        let b = norm(sub(p2, p1));
        let cs = f64::max(-1.0, f64::min(1.0, dot(a, b)));
        let th = acos(cs);
        if th < 1e-6 {
            continue;
        }
        let tl = rc * libm::tan(th / 2.0);
        let t1 = sub(p1, mul(a, tl));
        let t2 = add(p1, mul(b, tl));
        let bis = norm(sub(b, a));
        let c = add(p1, mul(bis, rc / cos(th / 2.0)));
        let m = add(c, mul(norm(sub(p1, c)), rc));
        out.push(Seg::Line { a: cur, b: t1 });
        out.push(Seg::Arc { a: t1, m, b: t2, c, r: rc, angle: th });
        cur = t2;
    }
    let last = pts.get(n - 1).copied().unwrap_or([0.0; 3]);
    out.push(Seg::Line { a: cur, b: last });
    out
}
/// Exact centre-line length.
pub fn center_length(pts: &[V3], rc: f64) -> f64 {
    let mut s = 0.0;
    for g in segments(pts, rc) {
        s += match g {
            Seg::Line { a, b } => length(sub(b, a)),
            Seg::Arc { r, angle, .. } => r * angle,
        };
    }
    s
}
/// Leg lengths between vertices (centre line, vertex to vertex).
pub fn legs(pts: &[V3]) -> Vec<f64> {
    let mut o = Vec::new();
    for i in 1..pts.len() {
        if let (Some(&a), Some(&b)) = (pts.get(i - 1), pts.get(i)) {
            o.push(length(sub(b, a)));
        }
    }
    o
}
/// Out-to-out schedule dimensions.
pub fn out_dims(shape: &str, pts: &[V3], bar: &Bar, rc: f64) -> Value {
    let l = legs(pts);
    let h = bar.db / 2.0;
    let g = |i: usize| l.get(i).copied().unwrap_or(f64::NAN);
    if shape == "S" {
        return json!({ "A": g(0) });
    }
    if shape == "L" {
        return json!({ "A": g(0) + h, "B": g(1) + h });
    }
    if shape == "U" {
        return json!({ "A": g(1) + 2.0 * h, "B": g(0) + h, "C": g(2) + h });
    }
    if shape == "T" {
        return json!({
            "A": g(2) + 2.0 * h,
            "B": g(1) + 2.0 * h,
            "C": g(0) - rc * libm::tan(67.5 * std::f64::consts::PI / 180.0),
        });
    }
    let mut o = Map::new();
    for (i, v) in l.iter().enumerate() {
        let key = match i {
            0 => "A".to_string(),
            1 => "B".to_string(),
            2 => "C".to_string(),
            3 => "D".to_string(),
            4 => "E".to_string(),
            5 => "F".to_string(),
            6 => "G".to_string(),
            7 => "H".to_string(),
            _ => format!("X{i}"),
        };
        o.insert(key, json!(v));
    }
    Value::Object(o)
}
/// Cut length (mm). BS bars of shapes L / U by BS 8666:2020, else the centre line.
pub fn cut_length(shape: &str, pts: &[V3], bar: &Bar, rc: f64) -> f64 {
    if bar.set == "bs" && (shape == "S" || shape == "L" || shape == "U") {
        let d = out_dims(shape, pts, bar, rc);
        let at = |k: &str| d.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        if shape == "S" {
            return at("A");
        }
        if shape == "L" {
            return at("A") + at("B") - 0.5 * bar.r - bar.db;
        }
        return at("A") + at("B") + at("C") - bar.r - 2.0 * bar.db;
    }
    center_length(pts, rc)
}
/// World polyline with arcs tessellated.
pub fn tessellate(pts: &[V3], rc: f64, seg: usize) -> Vec<V3> {
    let segs = segments(pts, rc);
    let Some(first) = segs.first() else {
        return pts.to_vec();
    };
    let mut out = vec![match first {
        Seg::Line { a, .. } => *a,
        Seg::Arc { a, .. } => *a,
    }];
    for g in segs {
        match g {
            Seg::Line { b, .. } => out.push(b),
            Seg::Arc { a, b, c, r, angle, .. } => {
                let u = norm(sub(a, c));
                let w0 = sub(b, c);
                let v = norm(sub(w0, mul(u, dot(w0, u))));
                for i in 1..=seg {
                    let t = angle * (i as f64) / (seg as f64);
                    out.push(add(c, add(mul(u, r * cos(t)), mul(v, r * sin(t)))));
                }
            }
        }
    }
    out
}
/// The closed tie of a rectangle (centre-line corners in a plane) with two 135° hooks at the first corner, as a polyline.
#[allow(clippy::too_many_arguments)]
pub fn closed_tie(o: V3, ex: V3, ey: V3, ez: V3, w: f64, h: f64, tail: f64, db: f64) -> Vec<V3> {
    let p = |y: f64, z: f64, x: f64| -> V3 { add(add(add(o, mul(ey, y)), mul(ez, z)), mul(ex, x)) };
    let y0 = -w / 2.0;
    let y1 = w / 2.0;
    let z0 = -h / 2.0;
    let z1 = h / 2.0;
    let s2 = FRAC_1_SQRT_2;
    let off = db;
    vec![
        p(y0 + tail * s2, z1 - tail * s2, 0.0),
        p(y0, z1, 0.0),
        p(y0, z0, off / 4.0),
        p(y1, z0, off / 2.0),
        p(y1, z1, off * 3.0 / 4.0),
        p(y0, z1, off),
        p(y0 + tail * s2, z1 - tail * s2, off),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rebar::bar;

    #[test]
    fn bends_hooks_and_segments() {
        let b5 = bar("#5").expect("#5");
        let main = bend(b5, "main");
        assert!((main.d - 95.25).abs() < 1e-9);
        assert!((main.rc - 55.5625).abs() < 1e-9);
        assert_eq!(main.clause, "ACI 318-19 Table 25.3.1");
        let tie = bend(b5, "tie");
        assert!((tie.d - 63.5).abs() < 1e-9);
        assert_eq!(tie.clause, "ACI 318-19 Table 25.3.2");
        let b10 = bar("#10").expect("#10");
        assert!((bend(b10, "tie").d - 6.0 * b10.db).abs() < 1e-9);
        assert!((hook_tail(b5, 90.0, "aci", "main").value - 190.5).abs() < 1e-9);
        assert!((hook_tail(b5, 180.0, "aci", "main").value - 65.0).abs() < 1e-9);
        assert!((hook_tail(b5, 90.0, "aci", "tie").value - 95.25).abs() < 1e-9);
        assert!((hook_tail(b5, 135.0, "aci", "tie").value - 95.25).abs() < 1e-9);
        assert!((hook_tail(b5, 180.0, "aci", "tie").value - 65.0).abs() < 1e-9);
        assert!((hook_tail(b5, 90.0, "ec2", "tie").value - 158.75).abs() < 1e-9);
        assert!((hook_tail(b5, 150.0, "ec2", "tie").value - 79.375).abs() < 1e-9);
        let pts = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]];
        let segs = segments(&pts, 50.0);
        assert_eq!(segs.len(), 3);
        match segs.first() {
            Some(Seg::Line { a, b }) => {
                assert_eq!(*a, [0.0, 0.0, 0.0]);
                assert!((b[0] - 950.0).abs() < 1e-9);
            }
            _ => panic!("expected line"),
        }
        match segs.get(1) {
            Some(Seg::Arc { m, r, angle, .. }) => {
                assert!((m[0] - 985.3553390593274).abs() < 1e-9);
                assert!((m[1] - 14.644660940672615).abs() < 1e-9);
                assert!((*r - 50.0).abs() < 1e-9);
                assert!((*angle - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
            }
            _ => panic!("expected arc"),
        }
        assert!((center_length(&pts, 50.0) - 1478.539816339745).abs() < 1e-9);
        assert_eq!(legs(&pts), vec![1000.0, 500.0]);
        let d = out_dims("L", &pts, b5, 50.0);
        assert!((d["A"].as_f64().unwrap_or(0.0) - 1007.9375).abs() < 1e-9);
        assert!((d["B"].as_f64().unwrap_or(0.0) - 507.9375).abs() < 1e-9);
        let bs = bar("H16").expect("H16");
        assert_eq!(cut_length("L", &pts, bs, 50.0), 1484.0);
        let tess = tessellate(&pts, 50.0, 2);
        assert_eq!(tess.len(), 5);
        assert!((tess.get(2).map_or(0.0, |p| p[0]) - 985.3553390593273).abs() < 1e-9);
        let tie_pts = closed_tie([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 300.0, 400.0, 60.0, 10.0);
        assert_eq!(tie_pts.len(), 7);
        assert!((tie_pts[0][1] - -107.57359312880715).abs() < 1e-9);
        assert!((tie_pts[0][2] - 157.57359312880715).abs() < 1e-9);
    }
}
