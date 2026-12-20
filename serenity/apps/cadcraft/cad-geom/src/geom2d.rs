//! geom2d.js + geom-vec.js (0.11 PERF.74, shared): the plane-geometry and array-vector one-liners the apps each typed
//! again — point-in-polygon / point-in-ring (the same even-odd ray cast, edges half-open: bottom/left in, top/right
//! out), signed area and ring area (shoelace from point 0 in order), the 3D and 2D vector helpers and the PDF-style
//! 2D affine product. Shared here in cc-cad-geom so no app carries its own copy.

/// `pointInPolygon(x, y, pts)` over `[{x, y}]`-style points. Fewer than 3 points is never inside.
pub fn point_in_polygon(x: f64, y: f64, pts: &[(f64, f64)]) -> bool {
    let n = pts.len();
    if n == 0 {
        return false;
    }
    let mut inside = false;
    for i in 0..n {
        let j = (i + n - 1) % n;
        let (Some(p), Some(q)) = (pts.get(i), pts.get(j)) else { continue };
        if (p.1 > y) != (q.1 > y) && x < ((q.0 - p.0) * (y - p.1)) / (q.1 - p.1) + p.0 {
            inside = !inside;
        }
    }
    inside
}

/// `pointInRing(x, y, ring)` over `[[x, y]]` points: the same arithmetic and edge answers.
pub fn point_in_ring(x: f64, y: f64, ring: &[[f64; 2]]) -> bool {
    let n = ring.len();
    if n == 0 {
        return false;
    }
    let mut inside = false;
    for i in 0..n {
        let j = (i + n - 1) % n;
        let (Some(p), Some(q)) = (ring.get(i), ring.get(j)) else { continue };
        if (p[1] > y) != (q[1] > y) && x < ((q[0] - p[0]) * (y - p[1])) / (q[1] - p[1]) + p[0] {
            inside = !inside;
        }
    }
    inside
}

/// `signedArea(pts)` over `[{x, y}]`: counter-clockwise positive, summed from point 0 in order.
pub fn signed_area(pts: &[(f64, f64)]) -> f64 {
    let mut s = 0.0;
    for (p, q) in pts.iter().zip(pts.iter().cycle().skip(1)) {
        s += p.0 * q.1 - p.1 * q.0;
    }
    s / 2.0
}

/// `ringArea(ring)` over `[[x, y]]`.
pub fn ring_area(ring: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        s += p[0] * q[1] - p[1] * q[0];
    }
    s / 2.0
}

/// `dot3`.
pub fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// `sub3`.
pub fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// `add3`.
pub fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
/// `cross3`.
pub fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// `len3` (`Math.hypot` of the three parts).
pub fn len3(a: [f64; 3]) -> f64 {
    let (x, y, z) = (a[0].abs(), a[1].abs(), a[2].abs());
    let m = x.max(y).max(z);
    if m == 0.0 {
        0.0
    } else {
        let (x, y, z) = (x / m, y / m, z / m);
        m * (x * x + y * y + z * z).sqrt()
    }
}
/// `dist3`.
pub fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    len3(sub3(a, b))
}
/// `scale3`.
pub fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
/// `lerp3`.
pub fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// `unit3`: a zero vector is divided by 1 (so [0, 0, 0] stays [0, 0, 0], NaN stays NaN).
pub fn unit3(a: [f64; 3]) -> [f64; 3] {
    let l = len3(a);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}
/// `dot2`.
pub fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
/// `sub2`.
pub fn sub2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
/// `add2`.
pub fn add2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
/// `cross2`.
pub fn cross2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
/// `len2`.
pub fn len2(a: [f64; 2]) -> f64 {
    a[0].hypot(a[1])
}
/// `dist2`.
pub fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    len2(sub2(a, b))
}
/// `scale2`.
pub fn scale2(a: [f64; 2], s: f64) -> [f64; 2] {
    [a[0] * s, a[1] * s]
}
/// `mid2`.
pub fn mid2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}
/// `unit2`: a zero (or NaN) vector gives [1, 0].
pub fn unit2(v: [f64; 2]) -> [f64; 2] {
    let l = len2(v);
    if l > 0.0 { [v[0] / l, v[1] / l] } else { [1.0, 0.0] }
}
/// `affineMul(a, b)`: the 2D affine product of [a b c d e f] matrices (b first, then a).
pub fn affine_mul(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-12 * (1.0 + a.abs().max(b.abs())), "{a} vs {b}");
    }

    #[test]
    fn geom2d_oracle() {
        // oracle: node on app/geom2d.js + app/geom-vec.js
        let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let ring = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert!(point_in_polygon(5.0, 5.0, &pts));
        assert!(point_in_polygon(0.0, 0.0, &pts));
        assert!(!point_in_polygon(10.0, 5.0, &pts));
        assert!(point_in_polygon(5.0, 0.0, &pts));
        assert!(!point_in_polygon(15.0, 5.0, &pts));
        assert!(!point_in_polygon(1.0, 1.0, &[(0.0, 0.0), (2.0, 0.0)]));
        assert!(point_in_ring(5.0, 5.0, &ring));
        assert!(point_in_ring(0.0, 0.0, &ring));
        assert!(!point_in_ring(10.0, 5.0, &ring));
        assert!(!point_in_ring(5.0, 10.0, &ring));
        assert!(!point_in_ring(5.0, 11.0, &ring));
        assert!(!point_in_ring(5.0, 5.0, &[]));
        near(signed_area(&pts), 100.0);
        let mut rev = pts.to_vec();
        rev.reverse();
        near(signed_area(&rev), -100.0);
        near(signed_area(&[]), 0.0);
        near(ring_area(&ring), 100.0);
        let mut rrev = ring.to_vec();
        rrev.reverse();
        near(ring_area(&rrev), -100.0);
        near(ring_area(&[]), 0.0);
        near(dot3([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), 32.0);
        assert_eq!(sub3([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), [-3.0, -3.0, -3.0]);
        assert_eq!(add3([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), [5.0, 7.0, 9.0]);
        assert_eq!(cross3([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), [-3.0, 6.0, -3.0]);
        near(len3([3.0, 4.0, 12.0]), 13.0);
        near(dist3([1.0, 2.0, 3.0], [4.0, 6.0, 15.0]), 13.0);
        assert_eq!(scale3([1.0, 2.0, 3.0], 2.0), [2.0, 4.0, 6.0]);
        assert_eq!(lerp3([0.0, 0.0, 0.0], [10.0, 20.0, 30.0], 0.25), [2.5, 5.0, 7.5]);
        assert_eq!(unit3([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
        let u = unit3([3.0, 4.0, 12.0]);
        near(u[0], 0.23076923076923078);
        near(u[1], 0.3076923076923077);
        near(u[2], 0.9230769230769231);
        near(dot2([1.0, 2.0], [3.0, 4.0]), 11.0);
        assert_eq!(sub2([1.0, 2.0], [3.0, 4.0]), [-2.0, -2.0]);
        assert_eq!(add2([1.0, 2.0], [3.0, 4.0]), [4.0, 6.0]);
        near(cross2([1.0, 2.0], [3.0, 4.0]), -2.0);
        near(len2([3.0, 4.0]), 5.0);
        near(dist2([1.0, 2.0], [4.0, 6.0]), 5.0);
        assert_eq!(scale2([1.0, 2.0], 3.0), [3.0, 6.0]);
        assert_eq!(mid2([0.0, 0.0], [10.0, 20.0]), [5.0, 10.0]);
        assert_eq!(unit2([0.0, 0.0]), [1.0, 0.0]);
        let u2 = unit2([3.0, 4.0]);
        near(u2[0], 0.6);
        near(u2[1], 0.8);
        assert_eq!(affine_mul([1.0, 2.0, 3.0, 4.0, 5.0, 6.0], [7.0, 8.0, 9.0, 10.0, 11.0, 12.0]), [31.0, 46.0, 39.0, 58.0, 52.0, 76.0]);
    }
}
