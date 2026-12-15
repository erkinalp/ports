//! nurbs/vec.js — cc-nurbs (0.8 SU.747b): the few vector helpers the library needs (plain arrays of any length).
//! Ported from `modelcraft-v0.14.0/app/nurbs/vec.js`.

pub fn add(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}
pub fn sub(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}
pub fn mul(a: &[f64], s: f64) -> Vec<f64> {
    a.iter().map(|x| x * s).collect()
}
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
pub fn len(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}
pub fn dist(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f64>().sqrt()
}
pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norm(a: &[f64]) -> Vec<f64> {
    let l = len(a);
    if l > 1e-300 { mul(a, 1.0 / l) } else { vec![0.0; a.len()] }
}
pub fn lerp(a: &[f64], b: &[f64], t: f64) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x + (y - x) * t).collect()
}
/// a·s + b·t.
pub fn comb(a: &[f64], s: f64, b: &[f64], t: f64) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x * s + y * t).collect()
}
/// Angle between two vectors in radians (0…π); 0 when either is zero.
pub fn angle(a: &[f64], b: &[f64]) -> f64 {
    let (la, lb) = (len(a), len(b));
    if la < 1e-300 || lb < 1e-300 {
        return 0.0;
    }
    let d = dot(a, b);
    let c = if a.len() == 3 { len(&cross([a[0], a[1], a[2]], [b[0], b[1], b[2]])) } else { (la * la * lb * lb - d * d).max(0.0).sqrt() };
    c.atan2(d)
}
/// Any unit vector perpendicular to a 3-vector.
pub fn perp(a: [f64; 3]) -> [f64; 3] {
    let (ax, ay, az) = (a[0].abs(), a[1].abs(), a[2].abs());
    let o = if ax <= ay && ax <= az {
        [1.0, 0.0, 0.0]
    } else if ay <= az {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let q = norm(&cross(a, o));
    [q[0], q[1], q[2]]
}
/// Apply a 4×4 affine matrix (row-major, 16 numbers; the last row is ignored) to a point or (w = 0) a direction.
pub fn xform(m: &[f64; 16], p: [f64; 3], w: f64) -> [f64; 3] {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3] * w,
        m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7] * w,
        m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11] * w,
    ]
}
/// Solve A x = B (A n×n, B n×k, rows) by Gaussian elimination with partial pivoting; None when singular.
pub fn solve(a: &[Vec<f64>], b: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    if n == 0 || b.len() != n {
        return None;
    }
    let k = b[0].len();
    if b.iter().any(|r| r.len() != k) || a.iter().any(|r| r.len() != n) {
        return None;
    }
    let mut m: Vec<Vec<f64>> = a
        .iter()
        .zip(b)
        .map(|(r, q)| {
            let mut row = r.clone();
            row.extend_from_slice(q);
            row
        })
        .collect();
    for c in 0..n {
        let mut piv = c;
        let mut best = m[c][c].abs();
        for r in c + 1..n {
            let v = m[r][c].abs();
            if v > best {
                best = v;
                piv = r;
            }
        }
        if best < 1e-14 {
            return None;
        }
        if piv != c {
            m.swap(c, piv);
        }
        let inv = 1.0 / m[c][c];
        for r in c + 1..n {
            let f = m[r][c] * inv;
            if f == 0.0 {
                continue;
            }
            for j in c..n + k {
                m[r][j] -= f * m[c][j];
            }
        }
    }
    let mut x = vec![vec![0.0; k]; n];
    for r in (0..n).rev() {
        for j in 0..k {
            let mut s = m[r][n + j];
            for c in r + 1..n {
                s -= m[r][c] * x[c][j];
            }
            x[r][j] = s / m[r][r];
        }
    }
    Some(x)
}
