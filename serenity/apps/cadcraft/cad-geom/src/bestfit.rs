//! align.js `bestFit` (MW.853, CadCraft 0.15.0): a least-squares fit of source points onto destination points over any
//! number of pairs, either a Helmert transformation (move, turn, one scale, or the scale held at 1) or an affine one
//! (six parameters). Everything is summed about the centroids, so survey coordinates in the millions keep their
//! precision.

use cc_cad::entity::{Entity, Geo};
use cc_cad::js;
use cc_geom::P2;

use crate::geom::{M, dist};
use crate::jsmath::JsMath;

/// One source point and where it should land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub s: P2,
    pub d: P2,
}

/// What kind of transformation is fitted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Method {
    /// move, turn, one scale; `unit` holds the scale at 1
    #[default]
    Helmert,
    Unit,
    Affine,
}

/// Why there is no fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitError {
    /// Helmert needs two pairs, affine three
    Few,
    /// two source points are the same point
    Same,
    /// affine's source points lie on one line
    Line,
    /// the destination points would flatten the drawing
    Flat,
}

impl FitError {
    /// The reference's name of it (the message key is `cmd.bestfit.err.` + this).
    pub fn key(self) -> &'static str {
        match self {
            FitError::Few => "few",
            FitError::Same => "same",
            FitError::Line => "line",
            FitError::Flat => "flat",
        }
    }
}

/// Destination minus fitted, for one pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Residual {
    pub dx: f64,
    pub dy: f64,
    pub d: f64,
    pub used: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub matrix: M,
    pub rotation: f64,
    /// Helmert: the one scale (also `scale_y`)
    pub scale_x: f64,
    /// affine: negative when the fit mirrors
    pub scale_y: f64,
    /// affine: how far the Y axis leans from square
    pub shear: f64,
    pub residuals: Vec<Residual>,
    pub rms: f64,
    /// pairs used
    pub count: usize,
}

/// `samePoint(a, b)`
pub fn same_point(a: P2, b: P2) -> bool {
    dist(a, b) <= 1e-9
}

/// `bestFit(pairs, { method, unit, use })`: `used[i]` false leaves pair i out (a pair `used` says nothing of is used).
pub fn best_fit(pairs: &[Pair], method: Method, used: &[bool]) -> Result<Fit, FitError> {
    let on = |i: usize| used.get(i).copied().unwrap_or(true);
    let list: Vec<Pair> = pairs.iter().enumerate().filter(|(i, _)| on(*i)).map(|(_, p)| *p).collect();
    let affine = method == Method::Affine;
    let Some(first) = list.first().copied().filter(|_| list.len() >= if affine { 3 } else { 2 }) else { return Err(FitError::Few) };
    // by sorting, not pair against pair: two points within 1e-9 are neighbours in x, so only those are compared
    let mut xs: Vec<P2> = list.iter().map(|p| p.s).collect();
    xs.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    for (i, a) in xs.iter().enumerate() {
        if xs.iter().skip(i + 1).take_while(|b| b.x - a.x <= 1e-9).any(|b| same_point(*a, *b)) {
            return Err(FitError::Same);
        }
    }
    let n = list.len() as f64;
    // centroids, summed as offsets from the first point so that large coordinates do not eat the digits
    let centre = |o: P2, of: fn(&Pair) -> P2| {
        let (mut x, mut y) = (0.0, 0.0);
        for p in &list {
            x += of(p).x - o.x;
            y += of(p).y - o.y;
        }
        P2::new(o.x + x / n, o.y + y / n)
    };
    let sc = centre(first.s, |p| p.s);
    let dc = centre(first.d, |p| p.d);
    // lower case: source, upper case (l, m for X, Y): destination
    let (mut xx, mut xy, mut yy, mut xl, mut yl, mut xm, mut ym) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in &list {
        let (x, y, l, m) = (p.s.x - sc.x, p.s.y - sc.y, p.d.x - dc.x, p.d.y - dc.y);
        xx += x * x;
        xy += x * y;
        yy += y * y;
        xl += x * l;
        yl += y * l;
        xm += x * m;
        ym += y * m;
    }
    let spread: f64 = xx + yy;
    if !(spread > 0.0) {
        return Err(FitError::Same);
    }
    // X = a·x + c·y, Y = b·x + d·y (the matrix order)
    let (a, b, c, d, rotation, scale_x, scale_y, shear);
    if affine {
        let det = xx * yy - xy * xy;
        if !(det > 1e-12 * spread * spread) {
            return Err(FitError::Line);
        }
        a = (xl * yy - yl * xy) / det;
        c = (yl * xx - xl * xy) / det;
        b = (xm * yy - ym * xy) / det;
        d = (ym * xx - xm * xy) / det;
        let area = a * d - b * c;
        if !(area.abs() > 1e-12 * (a * a + b * b + c * c + d * d)) {
            return Err(FitError::Flat);
        }
        rotation = b.jatan2(a);
        scale_x = js::hypot(a, b);
        scale_y = area / scale_x;
        shear = (a * c + b * d).jatan2(area);
    } else {
        let (along, across) = (xl + ym, xm - yl);
        let len = js::hypot(along, across);
        if !(len > 1e-12 * spread) {
            return Err(FitError::Flat);
        }
        let k = if method == Method::Unit { 1.0 } else { len / spread };
        a = k * along / len;
        d = a;
        b = k * across / len;
        c = -b;
        rotation = across.jatan2(along);
        (scale_x, scale_y, shear) = (k, k, 0.0);
    }
    let matrix = [a, b, c, d, dc.x - (a * sc.x + c * sc.y), dc.y - (b * sc.x + d * sc.y)];
    let mut sum = 0.0;
    let residuals: Vec<Residual> = pairs
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (x, y) = (p.s.x - sc.x, p.s.y - sc.y);
            let dx = (p.d.x - dc.x) - (a * x + c * y);
            let dy = (p.d.y - dc.y) - (b * x + d * y);
            if on(i) {
                sum += dx * dx + dy * dy;
            }
            Residual { dx, dy, d: js::hypot(dx, dy), used: on(i) }
        })
        .collect();
    let rms = (sum / n).sqrt();
    // coordinates that overflow leave nothing to apply (the reference has no such guard)
    if !matrix.iter().all(|v| v.is_finite()) || !rms.is_finite() {
        return Err(FitError::Flat);
    }
    Ok(Fit { matrix, rotation, scale_x, scale_y, shear, residuals, rms, count: list.len() })
}

/// `affineExact(e)`: the objects an affine transformation reproduces exactly (the others are transformed as by a
/// similarity).
pub fn affine_exact(e: &Entity) -> bool {
    // on a tilted plane the plan shadow is what moves
    if e.get("ext").is_some_and(|v| js::truthy(Some(v))) {
        return false;
    }
    let over = |v: Option<&serde_json::Value>| v.is_some_and(|v| js::to_number(v) > 0.0);
    match &e.geo {
        Geo::Line(_) => true,
        Geo::Poly(p) => {
            !over(e.get("w"))
                && p.pts
                    .iter()
                    .all(|v| !v.b.is_some_and(|b| b != 0.0 && !b.is_nan()) && !over(v.extra.get("sw")) && !over(v.extra.get("ew")))
        }
        _ => matches!(e.typ(), "point" | "xline" | "ray"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pairs(v: &[[f64; 4]]) -> Vec<Pair> {
        v.iter().map(|[a, b, c, d]| Pair { s: P2::new(*a, *b), d: P2::new(*c, *d) }).collect()
    }
    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    /// `bin/test-cadcraft.mjs` "Best fit onto points": corners (±1, ±1), destinations 2·R(30°)·s with the third point
    /// 1 further in x, at the origin and in survey coordinates.
    #[test]
    fn helmert_worked_by_hand() {
        let c30 = 3f64.sqrt() / 2.0;
        let make = |ox: f64, oy: f64| -> Vec<Pair> {
            [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                .iter()
                .enumerate()
                .map(|(i, [x, y])| Pair {
                    s: P2::new(ox + x, oy + y),
                    d: P2::new(
                        ox + 100.0 + 2.0 * (c30 * x - 0.5 * y) + if i == 2 { 1.0 } else { 0.0 },
                        oy + 50.0 + 2.0 * (0.5 * x + c30 * y),
                    ),
                })
                .collect()
        };
        let k = (3f64.sqrt() + 0.125).hypot(0.875);
        let turn = 0.875f64.atan2(3f64.sqrt() + 0.125);
        let r2 = std::f64::consts::SQRT_2;
        for (ox, oy) in [(0.0, 0.0), (5_000_000.0, 4_000_000.0)] {
            let f = best_fit(&make(ox, oy), Method::Helmert, &[]).expect("fits");
            assert!(near(f.scale_x, k, 1e-8) && near(f.rotation, turn, 1e-8));
            for (r, want) in f.residuals.iter().zip([0.0, r2 / 4.0, 0.5, r2 / 4.0]) {
                assert!(near(r.d, want, 1e-7), "{} {want}", r.d);
            }
            assert!(near(f.rms, r2 / 4.0, 1e-7));
            let g = best_fit(&make(ox, oy), Method::Helmert, &[true, true, false, true]).expect("fits");
            assert!(near(g.scale_x, 2.0, 1e-8) && near(g.rotation, std::f64::consts::PI / 6.0, 1e-8) && g.rms < 1e-7);
            assert_eq!(g.count, 3);
            assert!(g.residuals.get(2).is_some_and(|r| !r.used && near(r.d, 1.0, 1e-7)));
        }
        let u = best_fit(&make(0.0, 0.0), Method::Unit, &[true, true, false, true]).expect("fits");
        assert!(u.scale_x == 1.0 && near(u.rotation, std::f64::consts::PI / 6.0, 1e-9) && u.rms > 1.0);
    }

    /// The same test file's affine cases and refusals.
    #[test]
    fn affine_and_refusals() {
        let sh = best_fit(&pairs(&[[0.0, 0.0, 0.0, 0.0], [1.0, 0.0, 2.0, 0.0], [0.0, 1.0, 1.0, 1.0]]), Method::Affine, &[]).expect("fits");
        for (v, want) in sh.matrix.iter().zip([2.0, 0.0, 1.0, 1.0, 0.0, 0.0]) {
            assert!(near(*v, want, 1e-12), "{:?}", sh.matrix);
        }
        assert!(near(sh.scale_x, 2.0, 1e-9) && near(sh.scale_y, 1.0, 1e-9) && near(sh.shear, std::f64::consts::PI / 4.0, 1e-9));
        let four = pairs(&[[0.0, 0.0, 0.0, 0.0], [1.0, 0.0, 1.0, 0.0], [1.0, 1.0, 2.0, 1.0], [0.0, 1.0, 0.0, 1.0]]);
        let four = best_fit(&four, Method::Affine, &[]).expect("fits");
        assert!(four.residuals.iter().all(|r| near(r.d, 0.25, 1e-12)) && near(four.rms, 0.25, 1e-12));
        let same = |p: &[[f64; 2]]| pairs(&p.iter().map(|[x, y]| [*x, *y, *x, *y]).collect::<Vec<_>>());
        let err = |p: Vec<Pair>, m| best_fit(&p, m, &[]).err();
        assert_eq!(err(same(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]]), Method::Affine), Some(FitError::Line));
        assert_eq!(err(same(&[[0.0, 0.0]]), Method::Helmert), Some(FitError::Few));
        assert_eq!(err(Vec::new(), Method::Helmert), Some(FitError::Few));
        assert_eq!(err(same(&[[1.0, 2.0], [1.0, 2.0]]), Method::Helmert), Some(FitError::Same));
        assert_eq!(err(same(&[[1.0, 2.0], [5.0, 2.0], [1.0, 2.0 + 1e-10]]), Method::Helmert), Some(FitError::Same));
        assert_eq!(err(pairs(&[[0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 1.0, 1.0]]), Method::Helmert), Some(FitError::Flat));
        for bad in [f64::INFINITY, f64::NAN, 1e308] {
            assert!(
                best_fit(&pairs(&[[0.0, 0.0, 0.0, 0.0], [bad, 1.0, 1.0, 1.0], [-bad, 3.0, 5.0, 9.0]]), Method::Helmert, &[]).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn what_an_affine_fit_keeps() {
        let e = |v| Entity::from_value(&v);
        assert!(affine_exact(&e(json!({ "type": "line", "x1": 0, "y1": 0, "x2": 1, "y2": 1 }))));
        assert!(affine_exact(&e(json!({ "type": "poly", "pts": [{ "x": 0, "y": 0, "b": 0 }] }))));
        assert!(!affine_exact(&e(json!({ "type": "poly", "pts": [{ "x": 0, "y": 0, "b": 1 }] }))));
        assert!(!affine_exact(&e(json!({ "type": "poly", "w": 2, "pts": [] }))));
        assert!(!affine_exact(&e(json!({ "type": "circle", "cx": 0, "cy": 0, "r": 1 }))));
        assert!(!affine_exact(&e(json!({ "type": "text", "x": 0, "y": 0, "h": 1, "s": "a" }))));
        assert!(!affine_exact(&e(json!({ "type": "line", "x1": 0, "y1": 0, "x2": 1, "y2": 1, "ext": [0, 1, 0] }))));
    }
}
