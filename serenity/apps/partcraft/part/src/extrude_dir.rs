//! extrude-dir.js — 0.14 MW.549: Extrude and Cut along a line (Direction: Along a line).
//!
//! The outline travels along a direction d that leans out of the sketch plane instead of running square to it. The
//! solid is a sheared prism: every level z above the start plane (measured along the sketch normal n) is the same
//! outline moved sideways by z · (d / (d·n) − n). The caps stay parallel to the sketch plane, so the solid is the
//! straight prism of the same height sheared; its volume is area · height, where height = depth · (d·n) when the
//! depth is measured along d (the cosine of the angle between d and n), or the depth itself when "Depth square to
//! the sketch" is ticked.
//!
//! The direction's sign: d is turned to the side of n (the boss grows to the same side as a square extrude); Reverse
//! flips it. A direction within 1° of the sketch plane (|d·n| < sin 1°) is refused: the outline would never leave
//! the plane. Pure maths on 64-bit numbers; no tolerance but that angle is used.

use crate::js;
use crate::vec::{self as v, Frame, M4, V3};

/// sin of the smallest angle between the direction and the sketch plane that is built (1°).
pub fn min_lean() -> f64 {
    js::sin(std::f64::consts::PI / 180.0)
}

/// The lean of a direction against a sketch normal: `{ d: unit direction turned to n's side, cos: d·n (> 0),
/// s: world vector moved per unit of height }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lean {
    pub d: V3,
    pub cos: f64,
    pub s: V3,
}

/// [`lean_of`]'s refusal: the lang key (`model.extrude_dir.in_plane`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InPlane;

/// `leanOf(d, n)`: the lean of direction `d` (any length) against the sketch normal `n` (unit).
pub fn lean_of(d: V3, n: V3) -> Result<Lean, InPlane> {
    let len = v::len(d);
    if !(len > 1e-12) {
        return Err(InPlane);
    }
    let mut u = v::mul(d, 1.0 / len);
    let mut c = v::dot(u, n);
    if c.abs() < min_lean() {
        return Err(InPlane);
    }
    if c < 0.0 {
        u = v::mul(u, -1.0);
        c = -c;
    }
    Ok(Lean { d: u, cos: c, s: v::sub(v::mul(u, 1.0 / c), n) })
}

/// The 4×4 matrix (column by column, as manifold takes it) of p → p + s · (n · (p − o)): the shear about the start
/// plane.
pub fn shear_matrix(frame: &Frame, s: V3) -> M4 {
    let n = frame.n;
    let o = frame.o;
    let k = v::dot(n, o);
    let col = |j: usize| -> [f64; 4] {
        let mut e = [0.0, 0.0, 0.0];
        if let Some(slot) = e.get_mut(j) {
            *slot = 1.0;
        }
        let nj = n.get(j).copied().unwrap_or(0.0);
        [e[0] + s[0] * nj, e[1] + s[1] * nj, e[2] + s[2] * nj, 0.0]
    };
    let c0 = col(0);
    let c1 = col(1);
    let c2 = col(2);
    [c0[0], c0[1], c0[2], c0[3], c1[0], c1[1], c1[2], c1[3], c2[0], c2[1], c2[2], c2[3], -s[0] * k, -s[1] * k, -s[2] * k, 1.0]
}

/// The point of the solid's level z (along n above the start plane) that the sketch point `p` (on the plane) moves
/// to.
pub fn leaned_point(frame: &Frame, s: V3, p: V3, z: f64) -> V3 {
    v::add(v::add(p, v::mul(frame.n, z)), v::mul(s, z))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front() -> Frame {
        v::base_plane("front").unwrap_or(Frame { o: [0.0; 3], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], n: [0.0, 0.0, 1.0] })
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn leans_and_refuses_in_plane() {
        let n = [0.0, 0.0, 1.0];
        let l = lean_of([0.0, 0.0, 2.0], n).expect("square");
        assert_eq!(l.d, [0.0, 0.0, 1.0]);
        assert!(near(l.cos, 1.0));
        assert_eq!(l.s, [0.0, 0.0, 0.0]);
        // the direction's sign is turned to the normal's side
        let l = lean_of([0.0, 0.0, -3.0], n).expect("reversed");
        assert_eq!(l.d, [0.0, 0.0, 1.0]);
        assert!(near(l.cos, 1.0));
        // a 45° lean
        let l = lean_of([1.0, 0.0, 1.0], n).expect("45");
        assert!(near(l.d[0], std::f64::consts::FRAC_1_SQRT_2));
        assert!(near(l.d[2], std::f64::consts::FRAC_1_SQRT_2));
        assert!(near(l.cos, std::f64::consts::FRAC_1_SQRT_2));
        assert!(near(l.s[0], 1.0));
        assert!(near(l.s[1], 0.0));
        assert!(near(l.s[2], 0.0));
        // the volume is area times the height along the direction
        assert!(near(l.cos, std::f64::consts::FRAC_1_SQRT_2));
        // a direction in or within 1° of the plane is refused, and a zero direction
        assert_eq!(lean_of([1.0, 0.0, 0.0], n), Err(InPlane));
        assert_eq!(lean_of([0.0, 0.0, 0.0], n), Err(InPlane));
        let small = [1.0, 0.0, min_lean() * 0.99];
        assert_eq!(lean_of(small, n), Err(InPlane));
        let ok = [1.0, 0.0, min_lean() * 1.01];
        assert!(lean_of(ok, n).is_ok());
        assert!(min_lean() > 0.0174 && min_lean() < 0.0175);
    }

    #[test]
    fn the_shear_about_the_start_plane() {
        let f = front();
        let m = shear_matrix(&f, [1.0, 0.0, 0.0]);
        assert_eq!(m, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        // a plane at z = 2: the translation is −s · (n·o)
        let f2 = v::frame_for([0.0, 0.0, 1.0], [0.0, 0.0, 2.0]);
        let m = shear_matrix(&f2, [0.5, 0.0, 0.0]);
        assert!(near(m[8], 0.5));
        assert!(near(m[12], -1.0));
        // a point on the plane stays; a point at height z moves by s·z
        assert_eq!(leaned_point(&f, [1.0, 0.0, 0.0], [1.0, 2.0, 0.0], 0.0), [1.0, 2.0, 0.0]);
        assert_eq!(leaned_point(&f, [1.0, 0.0, 0.0], [1.0, 2.0, 0.0], 3.0), [4.0, 2.0, 3.0]);
        // matrix times point agrees with leaned_point (for the point relative to the start plane's origin)
        let f3 = v::frame_for([0.0, 0.0, 1.0], [0.0, 0.0, 2.0]);
        let s = [0.25, 0.0, 0.0];
        let m = shear_matrix(&f3, s);
        let p = [1.0, 2.0, 5.0];
        let q = v::apply_mat(&m, p);
        // the same point from its foot on the start plane (z = 5 − 2 above it)
        let foot = v::sub(p, v::mul(f3.n, v::dot(f3.n, v::sub(p, f3.o))));
        let want = leaned_point(&f3, s, foot, v::dot(f3.n, v::sub(p, f3.o)));
        assert!(near(q[0], want[0]) && near(q[1], want[1]) && near(q[2], want[2]), "{q:?} vs {want:?}");
    }
}
