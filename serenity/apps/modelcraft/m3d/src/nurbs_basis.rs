//! nurbs/basis.js — cc-nurbs (0.8 SU.747b): B-spline basis functions and knot vectors (Piegl & Tiller A2.1–A2.3).
//! Ported from `modelcraft-v0.14.0/app/nurbs/basis.js` (findSpan, basisFuns, dersBasisFuns, multiplicity, distinctKnots,
//! clampedUniform, knotProblem, greville, binomial). Open: the rest of cc-nurbs.

pub const KTOL: f64 = 1e-12;

/// A2.1 `findSpan(n, p, u, U)`.
pub fn find_span(n: usize, p: usize, u: f64, knots: &[f64]) -> usize {
    let end = knots.get(n + 1).copied().unwrap_or(f64::INFINITY);
    if u >= end {
        return n;
    }
    if u <= knots.get(p).copied().unwrap_or(f64::NEG_INFINITY) {
        return p;
    }
    let (mut lo, mut hi) = (p, n + 1);
    let mut mid = (lo + hi) >> 1;
    loop {
        let a = knots.get(mid).copied().unwrap_or(f64::INFINITY);
        let b = knots.get(mid + 1).copied().unwrap_or(f64::INFINITY);
        if !(u < a || u >= b) {
            return mid;
        }
        if u < a {
            hi = mid;
        } else {
            lo = mid;
        }
        mid = (lo + hi) >> 1;
    }
}

/// A2.2 `basisFuns(i, u, p, U)`.
pub fn basis_funs(i: usize, u: f64, p: usize, knots: &[f64]) -> Vec<f64> {
    let mut n = vec![0.0; p + 1];
    let mut left = vec![0.0; p + 1];
    let mut right = vec![0.0; p + 1];
    n[0] = 1.0;
    for j in 1..=p {
        left[j] = u - knots.get(i + 1 - j).copied().unwrap_or(0.0);
        right[j] = knots.get(i + j).copied().unwrap_or(0.0) - u;
        let mut saved = 0.0;
        for r in 0..j {
            let temp = n[r] / (right[r + 1] + left[j - r]);
            n[r] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        n[j] = saved;
    }
    n
}

/// A2.3 `dersBasisFuns(i, u, p, d, U)`: `ders[k][j]` is the k-th derivative of N(i-p+j, p).
pub fn ders_basis_funs(i: usize, u: f64, p: usize, d: usize, knots: &[f64]) -> Vec<Vec<f64>> {
    let mut ndu = vec![vec![0.0; p + 1]; p + 1];
    let mut left = vec![0.0; p + 1];
    let mut right = vec![0.0; p + 1];
    ndu[0][0] = 1.0;
    for j in 1..=p {
        left[j] = u - knots.get(i + 1 - j).copied().unwrap_or(0.0);
        right[j] = knots.get(i + j).copied().unwrap_or(0.0) - u;
        let mut saved = 0.0;
        for r in 0..j {
            ndu[j][r] = right[r + 1] + left[j - r];
            let temp = ndu[r][j - 1] / ndu[j][r];
            ndu[r][j] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        ndu[j][j] = saved;
    }
    let mut ders = vec![vec![0.0; p + 1]; d + 1];
    for j in 0..=p {
        ders[0][j] = ndu[j][p];
    }
    let mut a = vec![vec![0.0; p + 1]; 2];
    for r in 0..=p {
        let (mut s1, mut s2) = (0usize, 1usize);
        a[0][0] = 1.0;
        for k in 1..=d {
            let mut dd = 0.0;
            let (rk, pk) = (r as i64 - k as i64, p as i64 - k as i64);
            if r >= k {
                let v = a[s1][0] / ndu[(pk + 1) as usize][rk as usize];
                a[s2][0] = v;
                dd = v * ndu[rk as usize][pk as usize];
            }
            let j1 = if rk >= -1 { 1 } else { (-rk) as usize };
            let j2 = if r as i64 - 1 <= pk { k - 1 } else { p - r };
            for j in j1..=j2 {
                let v = (a[s1][j] - a[s1][j - 1]) / ndu[(pk + 1) as usize][(rk + j as i64) as usize];
                a[s2][j] = v;
                dd += v * ndu[(rk + j as i64) as usize][pk as usize];
            }
            if r <= pk as usize {
                let v = -a[s1][k - 1] / ndu[(pk + 1) as usize][r];
                a[s2][k] = v;
                dd += v * ndu[r][pk as usize];
            }
            ders[k][r] = dd;
            core::mem::swap(&mut s1, &mut s2);
        }
    }
    let mut f = p as f64;
    for k in 1..=d {
        for j in 0..=p {
            ders[k][j] *= f;
        }
        f *= p as f64 - k as f64;
    }
    ders
}

/// `multiplicity(U, u, tol)`: how many knots are at u.
pub fn multiplicity(knots: &[f64], u: f64, tol: f64) -> usize {
    let first = knots.first().copied().unwrap_or(0.0);
    let last = knots.last().copied().unwrap_or(0.0);
    let span = (last - first).max(1e-300);
    knots.iter().filter(|&&x| (x - u).abs() <= tol * span).count()
}

/// `distinctKnots(U, tol)`: `{u, m}` of each distinct knot in order.
pub fn distinct_knots(knots: &[f64], tol: f64) -> Vec<(f64, usize)> {
    let first = knots.first().copied().unwrap_or(0.0);
    let last = knots.last().copied().unwrap_or(0.0);
    let span = (last - first).max(1e-300);
    let mut out: Vec<(f64, usize)> = Vec::new();
    for &x in knots {
        if let Some(last) = out.last_mut()
            && (x - last.0).abs() <= tol * span
        {
            last.1 += 1;
        } else {
            out.push((x, 1));
        }
    }
    out
}

/// `clampedUniform(count, p, a, b)`: a clamped knot vector with uniform interior knots for `count` control points.
pub fn clamped_uniform(count: usize, p: usize, a: f64, b: f64) -> Vec<f64> {
    let mut u: Vec<f64> = Vec::new();
    for _ in 0..=p {
        u.push(a);
    }
    let inner = count.saturating_sub(p + 1);
    for i in 1..=inner {
        u.push(a + (b - a) * i as f64 / (inner + 1) as f64);
    }
    for _ in 0..=p {
        u.push(b);
    }
    u
}

/// `knotProblem(U, p, count)`: None, or the reader's code for untrusted knots.
pub fn knot_problem(knots: &[f64], p: usize, count: usize) -> Option<&'static str> {
    if knots.len() != count + p + 1 {
        return Some("nurbs.err.knots_count");
    }
    if knots.iter().any(|x| !x.is_finite()) {
        return Some("nurbs.err.knots_value");
    }
    for i in 1..knots.len() {
        if knots[i] < knots[i - 1] {
            return Some("nurbs.err.knots_order");
        }
    }
    let (a, b) = (knots[0], knots[knots.len() - 1]);
    if !(b > a) {
        return Some("nurbs.err.knots_value");
    }
    for i in 0..=p {
        if knots[i] != a || knots[knots.len() - 1 - i] != b {
            return Some("nurbs.err.knots_clamp");
        }
    }
    for (u, m) in distinct_knots(knots, KTOL) {
        if u != a && u != b && m > p {
            return Some("nurbs.err.knots_mult");
        }
    }
    None
}

/// `greville(U, p, count)`: the Greville abscissae, one per control point.
pub fn greville(knots: &[f64], p: usize, count: usize) -> Vec<f64> {
    let mut out = vec![0.0; count];
    for (i, v) in out.iter_mut().enumerate() {
        let mut s = 0.0;
        for k in 1..=p {
            s += knots.get(i + k).copied().unwrap_or(0.0);
        }
        *v = if p > 0 { s / p as f64 } else { (knots.get(i).copied().unwrap_or(0.0) + knots.get(i + 1).copied().unwrap_or(0.0)) / 2.0 };
    }
    out
}

/// `binomial(n, k)`.
pub fn binomial(n: usize, k: i64) -> f64 {
    if k < 0 || k as usize > n {
        return 0.0;
    }
    let mut row = vec![1.0_f64];
    for r in 1..=n {
        let mut next = vec![1.0; r + 1];
        for j in 1..r {
            next[j] = row[j - 1] + row[j];
        }
        row = next;
    }
    row[k as usize]
}
