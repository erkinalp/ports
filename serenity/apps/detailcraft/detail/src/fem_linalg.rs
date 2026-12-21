//! app/fem/linalg.js (0.9 SU.908): the sparse and small dense linear algebra of the frame FEM — growable COO builder
//! with duplicate summing to CSR, IC(0) incomplete Cholesky with diagonal-shift lifting, preconditioned conjugate
//! gradient (ic0/jacobi/none), cyclic Jacobi symmetric eigenproblem (ascending) and dense Gaussian elimination.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop
)]

/// Growable triplet list `(row, col, value)`; `to_csr` sorts by row then column and sums duplicates.
#[derive(Clone, Debug)]
pub struct Coo {
    pub n: usize,
    pub r: Vec<u32>,
    pub c: Vec<u32>,
    pub v: Vec<f64>,
}
impl Coo {
    pub fn new(n: usize) -> Self {
        Coo { n, r: Vec::new(), c: Vec::new(), v: Vec::new() }
    }
    pub fn add(&mut self, i: usize, j: usize, x: f64) {
        self.r.push(i as u32);
        self.c.push(j as u32);
        self.v.push(x);
    }
    /// Sort by row then column (insertion sort per row), adding duplicates.
    pub fn to_csr(&self) -> Csr {
        let n = self.n;
        let m = self.r.len();
        let mut cnt = vec![0usize; n + 1];
        for k in 0..m {
            cnt[self.r[k] as usize + 1] += 1;
        }
        for i in 0..n {
            cnt[i + 1] += cnt[i];
        }
        let mut pos: Vec<usize> = cnt[..n].to_vec();
        let mut col = vec![0u32; m];
        let mut val = vec![0.0f64; m];
        for k in 0..m {
            let p = pos[self.r[k] as usize];
            pos[self.r[k] as usize] += 1;
            col[p] = self.c[k];
            val[p] = self.v[k];
        }
        let mut ptr = vec![0u32; n + 1];
        let mut oc = vec![0u32; m];
        let mut ov = vec![0.0f64; m];
        let mut w = 0usize;
        for i in 0..n {
            let a = cnt[i];
            let b = cnt[i + 1];
            for p in a + 1..b {
                let cc = col[p];
                let vv = val[p];
                let mut q = p;
                while q > a && col[q - 1] > cc {
                    col[q] = col[q - 1];
                    val[q] = val[q - 1];
                    q -= 1;
                }
                col[q] = cc;
                val[q] = vv;
            }
            ptr[i] = w as u32;
            for p in a..b {
                if w > ptr[i] as usize && oc[w - 1] == col[p] {
                    ov[w - 1] += val[p];
                } else {
                    oc[w] = col[p];
                    ov[w] = val[p];
                    w += 1;
                }
            }
        }
        ptr[n] = w as u32;
        oc.truncate(w);
        ov.truncate(w);
        Csr { n, ptr, col: oc, val: ov }
    }
}

/// Symmetric-pattern compressed rows (rows may contain both triangles as assembled).
#[derive(Clone, Debug)]
pub struct Csr {
    pub n: usize,
    pub ptr: Vec<u32>,
    pub col: Vec<u32>,
    pub val: Vec<f64>,
}

/// `y = A x`.
pub fn csr_mul(a: &Csr, x: &[f64], y: &mut [f64]) {
    for i in 0..a.n {
        let mut s = 0.0;
        for p in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            s += a.val[p] * x[a.col[p] as usize];
        }
        y[i] = s;
    }
}
/// The diagonal entries of `A`.
pub fn csr_diag(a: &Csr) -> Vec<f64> {
    let mut d = vec![0.0; a.n];
    for i in 0..a.n {
        for p in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            if a.col[p] as usize == i {
                d[i] = a.val[p];
            }
        }
    }
    d
}
/// Stored bytes (Int32 ptr + Int32 col + Float64 val), as the JS `byteLength` sum.
pub fn csr_bytes(a: &Csr) -> usize {
    a.ptr.len() * 4 + a.col.len() * 4 + a.val.len() * 8
}

/// IC(0): `L` with the pattern of the lower triangle of `A` (diagonal last in each row). A pivot that would not be
/// positive is lifted by a diagonal shift (modified IC) so the factor exists; fails past shift 10.
#[derive(Clone, Debug)]
pub struct Ic0 {
    pub n: usize,
    pub ptr: Vec<u32>,
    pub col: Vec<u32>,
    pub val: Vec<f64>,
    pub shift: f64,
}
pub fn ic0(a: &Csr) -> Result<Ic0, String> {
    let n = a.n;
    let mut ptr = vec![0u32; n + 1];
    for i in 0..n {
        let mut c = 0usize;
        for p in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            if a.col[p] as usize <= i {
                c += 1;
            }
        }
        ptr[i + 1] = ptr[i] + c as u32;
    }
    let total = ptr[n] as usize;
    let mut col = vec![0u32; total];
    let mut val = vec![0.0f64; total];
    let mut av = vec![0.0f64; total];
    for i in 0..n {
        let mut w = ptr[i] as usize;
        for p in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            if a.col[p] as usize <= i {
                col[w] = a.col[p];
                av[w] = a.val[p];
                w += 1;
            }
        }
    }
    let da = csr_diag(a);
    let mut shift = 0.0f64;
    loop {
        let mut work = vec![0.0f64; n];
        let mut broke = false;
        for i in 0..n {
            if broke {
                break;
            }
            let s0 = ptr[i] as usize;
            let s1 = ptr[i + 1] as usize - 1; // the diagonal
            for p in s0..s1 {
                work[col[p] as usize] = 0.0;
            }
            for p in s0..s1 {
                let j = col[p] as usize;
                let mut s = av[p];
                for q in ptr[j] as usize..ptr[j + 1] as usize - 1 {
                    s -= val[q] * work[col[q] as usize];
                }
                let l = s / val[ptr[j + 1] as usize - 1];
                work[j] = l;
                val[p] = l;
            }
            let mut d = av[s1] * (1.0 + shift);
            for p in s0..s1 {
                d -= val[p] * val[p];
            }
            if !(d > 1e-12 * da[i].abs() && d > 0.0) {
                broke = true;
                break;
            }
            val[s1] = d.sqrt();
            for p in s0..s1 {
                work[col[p] as usize] = 0.0;
            }
        }
        if !broke {
            return Ok(Ic0 { n, ptr, col, val, shift });
        }
        if shift > 10.0 {
            return Err("ic0: matrix is not positive definite".to_string());
        }
        shift = if shift != 0.0 { shift * 4.0 } else { 1e-4 };
    }
}
/// `z = (L Lᵀ)⁻¹ r`.
pub fn ic_solve(l: &Ic0, r: &[f64], z: &mut [f64]) {
    let n = l.n;
    for i in 0..n {
        let mut s = r[i];
        for p in l.ptr[i] as usize..l.ptr[i + 1] as usize - 1 {
            s -= l.val[p] * z[l.col[p] as usize];
        }
        z[i] = s / l.val[l.ptr[i + 1] as usize - 1];
    }
    for i in (0..n).rev() {
        let zi = z[i] / l.val[l.ptr[i + 1] as usize - 1];
        z[i] = zi;
        for p in l.ptr[i] as usize..l.ptr[i + 1] as usize - 1 {
            z[l.col[p] as usize] -= l.val[p] * zi;
        }
    }
}

/// Preconditioner choice for `pcg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prec {
    Ic0,
    Jacobi,
    None,
}
/// Options of `pcg` (JS defaults: tol 1e-10, maxIter 0 = auto, prec ic0, no x0, no factor).
#[derive(Clone, Debug)]
pub struct PcgOpts {
    pub tol: f64,
    pub max_iter: usize,
    pub prec: Prec,
    pub x0: Option<Vec<f64>>,
    pub factor: Option<Ic0>,
}
impl Default for PcgOpts {
    fn default() -> Self {
        PcgOpts { tol: 1e-10, max_iter: 0, prec: Prec::Ic0, x0: None, factor: None }
    }
}
/// Result of `pcg`: solution, iteration count, relative residual, convergence flag, stored bytes and the IC factor.
#[derive(Clone, Debug)]
pub struct Pcg {
    pub x: Vec<f64>,
    pub iter: usize,
    pub rel: f64,
    pub ok: bool,
    pub bytes: usize,
    pub factor: Option<Ic0>,
}
/// Preconditioned conjugate gradient (Hestenes & Stiefel 1952; Saad Alg. 9.1). A non-positive `p·Ap` breaks out
/// (a mechanism), reporting `ok` false when the tolerance was not reached.
pub fn pcg(a: &Csr, b: &[f64], o: &PcgOpts) -> Result<Pcg, String> {
    let n = a.n;
    let mut x = match &o.x0 {
        Some(v) => v.clone(),
        None => vec![0.0; n],
    };
    let mut r = vec![0.0; n];
    let mut z = vec![0.0; n];
    let mut p = vec![0.0; n];
    let mut q = vec![0.0; n];
    let bn0: f64 = b.iter().map(|v| v * v).sum::<f64>().sqrt();
    let bn = if bn0 != 0.0 { bn0 } else { 1.0 };
    let mut l: Option<Ic0> = None;
    let mut dg: Option<Vec<f64>> = None;
    let mut bytes = csr_bytes(a);
    match o.prec {
        Prec::Ic0 => {
            let f = match &o.factor {
                Some(f) => f.clone(),
                None => ic0(a)?,
            };
            bytes += f.col.len() * 4 + f.val.len() * 8 + f.ptr.len() * 4;
            l = Some(f);
        }
        Prec::Jacobi => {
            let mut d = csr_diag(a);
            for i in 0..n {
                d[i] = if d[i] > 0.0 { 1.0 / d[i] } else { 1.0 };
            }
            dg = Some(d);
        }
        Prec::None => {}
    }
    let apply = |src: &[f64], dst: &mut [f64], l: &Option<Ic0>, dg: &Option<Vec<f64>>| {
        if let Some(f) = l {
            ic_solve(f, src, dst);
        } else if let Some(d) = dg {
            for i in 0..n {
                dst[i] = src[i] * d[i];
            }
        } else {
            dst.copy_from_slice(src);
        }
    };
    csr_mul(a, &x, &mut q);
    for i in 0..n {
        r[i] = b[i] - q[i];
    }
    apply(&r, &mut z, &l, &dg);
    p.copy_from_slice(&z);
    let mut rz: f64 = (0..n).map(|i| r[i] * z[i]).sum();
    let max_iter = if o.max_iter != 0 { o.max_iter } else { 200.max(4 * n) };
    let mut iter = 0usize;
    let mut rel = r.iter().map(|v| v * v).sum::<f64>().sqrt() / bn;
    while rel > o.tol && iter < max_iter {
        csr_mul(a, &p, &mut q);
        let pq: f64 = (0..n).map(|i| p[i] * q[i]).sum();
        if !(pq > 0.0) {
            break;
        }
        let al = rz / pq;
        let mut rr = 0.0;
        for i in 0..n {
            x[i] += al * p[i];
            r[i] -= al * q[i];
            rr += r[i] * r[i];
        }
        rel = rr.sqrt() / bn;
        iter += 1;
        if rel <= o.tol {
            break;
        }
        apply(&r, &mut z, &l, &dg);
        let mut rz2 = 0.0;
        for i in 0..n {
            rz2 += r[i] * z[i];
        }
        let be = rz2 / rz;
        rz = rz2;
        for i in 0..n {
            p[i] = z[i] + be * p[i];
        }
    }
    Ok(Pcg { x, iter, rel, ok: rel <= o.tol, bytes, factor: l })
}

/// Cyclic Jacobi for a symmetric n×n (row-major, copied). Values ascending; vectors `vectors[k]` matches `values[k]`.
pub fn jacobi_eig(s: &[f64], n: usize) -> (Vec<f64>, Vec<Vec<f64>>) {
    let mut a = s.to_vec();
    let mut v = vec![0.0f64; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    for _sweep in 0..80 {
        let mut off = 0.0;
        let mut dn = 0.0;
        for i in 0..n {
            dn += a[i * n + i].powi(2);
            for j in i + 1..n {
                off += a[i * n + j].powi(2);
            }
        }
        if off <= 1e-30 * (dn + off) || off == 0.0 {
            break;
        }
        for p in 0..n.saturating_sub(1) {
            for q in p + 1..n {
                let apq = a[p * n + q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let th = (a[q * n + q] - a[p * n + p]) / (2.0 * apq);
                let sgn = if th == 0.0 { 1.0 } else { th.signum() };
                let t = sgn / (th.abs() + (th * th + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let akp = a[k * n + p];
                    let akq = a[k * n + q];
                    a[k * n + p] = c * akp - s * akq;
                    a[k * n + q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let apk = a[p * n + k];
                    let aqk = a[q * n + k];
                    a[p * n + k] = c * apk - s * aqk;
                    a[q * n + k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let vkp = v[k * n + p];
                    let vkq = v[k * n + q];
                    v[k * n + p] = c * vkp - s * vkq;
                    v[k * n + q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| a[i * n + i].partial_cmp(&a[j * n + j]).unwrap_or(std::cmp::Ordering::Equal));
    let values: Vec<f64> = order.iter().map(|&i| a[i * n + i]).collect();
    let vectors: Vec<Vec<f64>> = order.iter().map(|&i| (0..n).map(|k| v[k * n + i]).collect()).collect();
    (values, vectors)
}

/// Solves `A x = b` (A n×n row-major, copied) by Gaussian elimination with partial pivoting; `None` when singular.
pub fn solve_dense(a0: &[f64], b0: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut a = a0.to_vec();
    let mut b = b0.to_vec();
    for c in 0..n {
        let mut p = c;
        for r in c + 1..n {
            if a[r * n + c].abs() > a[p * n + c].abs() {
                p = r;
            }
        }
        if a[p * n + c].abs() < 1e-300 {
            return None;
        }
        if p != c {
            for k in 0..n {
                a.swap(c * n + k, p * n + k);
            }
            b.swap(c, p);
        }
        for r in c + 1..n {
            let f = a[r * n + c] / a[c * n + c];
            if f == 0.0 {
                continue;
            }
            for k in c..n {
                a[r * n + k] -= f * a[c * n + k];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0f64; n];
    for r in (0..n).rev() {
        let mut s = b[r];
        for k in r + 1..n {
            s -= a[r * n + k] * x[k];
        }
        x[r] = s / a[r * n + r];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    #[test]
    fn linalg_oracle() {
        // oracle: node on app/fem/linalg.js
        let mut c = Coo::new(4);
        for (i, j, x) in [
            (0, 0, 5.0),
            (0, 1, -2.0),
            (1, 0, -2.0),
            (1, 1, 4.0),
            (0, 1, 1.5),
            (2, 2, 3.0),
            (1, 2, 1.0),
            (2, 1, 1.0),
            (3, 3, 7.0),
            (2, 3, -1.0),
            (3, 2, -1.0),
        ] {
            c.add(i, j, x);
        }
        let a = c.to_csr();
        assert_eq!(a.ptr, vec![0, 2, 5, 8, 10]);
        assert_eq!(a.col, vec![0, 1, 0, 1, 2, 1, 2, 3, 2, 3]);
        assert_eq!(a.val, vec![5.0, -0.5, -2.0, 4.0, 1.0, 1.0, 3.0, -1.0, -1.0, 7.0]);
        assert_eq!(csr_diag(&a), vec![5.0, 4.0, 3.0, 7.0]);
        assert_eq!(csr_bytes(&a), 140);
        let mut y = vec![0.0; 4];
        csr_mul(&a, &[1.0, 2.0, 3.0, 4.0], &mut y);
        assert_eq!(y, vec![4.0, 9.0, 7.0, 25.0]);
        let l = ic0(&a).expect("ic0");
        assert_eq!(l.shift, 0.0);
        assert_eq!(l.ptr, vec![0, 1, 3, 5, 7]);
        assert_eq!(l.col, vec![0, 0, 1, 1, 2, 2, 3]);
        for (got, want) in l.val.iter().zip([
            2.23606797749979,
            -0.8944271909999159,
            1.7888543819998317,
            0.5590169943749475,
            1.6393596310755,
            -0.6099942813304187,
            2.574472174396955,
        ]) {
            near(*got, want, 1e-14);
        }
        let mut z = vec![0.0; 4];
        ic_solve(&l, &[1.0, -2.0, 0.5, 3.0], &mut z);
        for (got, want) in z.iter().zip([-0.07017543859649128, -0.6754385964912282, 0.5614035087719298, 0.5087719298245613]) {
            near(*got, want, 1e-13);
        }
        let b = [1.0, 2.0, 3.0, 4.0];
        let p = pcg(&a, &b, &PcgOpts::default()).expect("pcg");
        for (got, want) in p.x.iter().zip([0.23333333336849285, 0.33333333335828486, 1.13333333335919, 0.7333333333528392]) {
            near(*got, want, 1e-12);
        }
        assert_eq!(p.iter, 16);
        assert!(p.ok);
        assert_eq!(p.bytes, 244);
        near(p.rel, 4.036481363766707e-11, 1e-18);
        assert_eq!(p.factor.map(|f| f.shift), Some(0.0));
        let pj = pcg(&a, &b, &PcgOpts { prec: Prec::Jacobi, ..PcgOpts::default() }).expect("pcg jacobi");
        assert_eq!(pj.iter, 26);
        assert_eq!(pj.bytes, 140);
        assert!(pj.ok);
        for (got, want) in pj.x.iter().zip([0.23333333336604709, 0.3333333334006116, 1.1333333334173612, 0.7333333333523397]) {
            near(*got, want, 1e-12);
        }
        let pn = pcg(&a, &b, &PcgOpts { prec: Prec::None, ..PcgOpts::default() }).expect("pcg none");
        assert_eq!(pn.iter, 200);
        assert_eq!(pn.bytes, 140);
        assert!(!pn.ok);
        near(pn.rel, 2.2956674668789289e-7, 1e-15);
        // lifted pivot: a small pivot gets a shift (c3), while an indefinite matrix fails
        let mut c3 = Coo::new(2);
        c3.add(0, 0, 1.0);
        c3.add(0, 1, 2.0);
        c3.add(1, 0, 2.0);
        c3.add(1, 1, 1.0);
        let l3 = ic0(&c3.to_csr()).expect("shifted ic0");
        assert_eq!(l3.shift, 1.6384);
        for (got, want) in l3.val.iter().zip([1.6243152403397563, 1.2312880839446303, 1.0594006108814364]) {
            near(*got, want, 1e-12);
        }
        let mut c2 = Coo::new(2);
        c2.add(0, 0, 1e-9);
        c2.add(1, 1, 1.0);
        c2.add(0, 1, 0.5);
        c2.add(1, 0, 0.5);
        assert_eq!(ic0(&c2.to_csr()).err().as_deref(), Some("ic0: matrix is not positive definite"));
        let mut cs = Coo::new(2);
        cs.add(0, 0, 1.0);
        cs.add(1, 1, 1.0);
        cs.add(0, 1, 1.0 - 1e-13);
        cs.add(1, 0, 1.0 - 1e-13);
        let ls = ic0(&cs.to_csr()).expect("shifted ic0 2");
        assert_eq!(ls.shift, 0.0001);
        for (got, want) in ls.val.iter().zip([1.0000499987500624, 0.9999500037495876, 0.014141782108335383]) {
            near(*got, want, 1e-12);
        }
        let (vals, vecs) = jacobi_eig(&[4.0, 1.0, 2.0, 1.0, 3.0, 0.5, 2.0, 0.5, 5.0], 3);
        for (got, want) in vals.iter().zip([2.096521617296719, 3.0722239520050736, 6.831254430698207]) {
            near(*got, want, 1e-12);
        }
        for (row, want) in vecs.iter().zip([
            [-0.7167430662893419, 0.5748726248246241, 0.39471615390480125],
            [0.3257672733027809, 0.7765018813719535, -0.5393704773814448],
            [0.6165671582001615, 0.258004444638195, 0.7438270269195073],
        ]) {
            for (got, w) in row.iter().zip(want) {
                near(*got, w, 1e-12);
            }
        }
        let xs = solve_dense(&[2.0, 1.0, 0.0, 1.0, 3.0, 1.0, 0.0, 1.0, 4.0], &[1.0, 2.0, 3.0], 3).expect("dense");
        for (got, want) in xs.iter().zip([0.3333333333333333, 0.33333333333333337, 0.6666666666666666]) {
            near(*got, want, 1e-14);
        }
        assert!(solve_dense(&[1.0, 2.0, 2.0, 4.0], &[1.0, 2.0], 2).is_none());
    }
}
