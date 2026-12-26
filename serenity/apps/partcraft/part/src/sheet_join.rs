//! sheet-join.js: "Join by bend" geometry (0.14 MW.484; DOM-free, no kernel) — two separate sheet metal walls
//! whose thickness-side edges are parallel joined by one bend of the part's inside radius.
//!
//! Seen along the edges (the section) each wall is a line (its face A) with the thickness on the nB side:
//! `wall = { p, dir, nB, edge, t, len? }` (`p` a point of the edge on face A, `dir` unit along the wall past the edge,
//! `nB` unit from face A to face B, `edge` the edge's direction, `t` the thickness, `len` the flat length from the
//! wall's far end to the edge, what a trim may take away).
//!
//! The path through the part goes along wall 1 (direction w1 = dir1), turns, and runs on into wall 2 (w2 = −dir2).
//! The two face-A lines meet at X. The bend's turn is φ = angle(w1, w2); the bend is tangent to both lines, so each
//! flat ends T = tan(φ/2)·R_A before X (R_A = the radius on face A: r when A is the inside face, r + t when it is
//! the outside face). [`join_by_bend`] returns the walls' changes, the tangents, the corner and `bend_of`'s allowance,
//! or a refusal code with its parameters. The verdicts' words come with the feature (`sheet.join.err.<code>`).

use crate::js;
use crate::jv;
use crate::sheet_mesh::bend_of;
use crate::vec::{self as v, V3};
use serde_json::Value;

/// `JOIN_TOUCH`: mm.
pub const JOIN_TOUCH: f64 = 1e-6;
/// `ANG_TOL`: radians, parallel / in line.
const ANG_TOL: f64 = 1e-6;

/// A wall as `joinByBend` reads it.
#[derive(Clone, Debug)]
pub struct JoinWall {
    /// a point of the edge, on face A
    pub p: V3,
    /// unit, along the wall past the edge (the way the wall would grow)
    pub dir: V3,
    /// unit, from face A toward face B
    pub nb: V3,
    /// the edge's direction
    pub edge: V3,
    /// thickness (mm)
    pub t: f64,
    /// the wall's flat length from its far end to the edge (mm; what a trim may take away)
    pub len: Option<f64>,
}

/// The two walls' changes and the bend: `joinByBend` when it succeeds.
#[derive(Clone, Debug)]
pub struct JoinOk {
    /// the bend angle in degrees
    pub angle: f64,
    /// the bend angle in radians
    pub theta: f64,
    /// A is the inside face
    pub up: bool,
    pub r: f64,
    pub r_a: f64,
    pub r_b: f64,
    pub setback: f64,
    /// X in the section of wall 1's edge point
    pub corner: V3,
    /// where the flats end on face A
    pub tangents: [V3; 2],
    /// `change` (mm along dir: > 0 extends the wall past its edge, < 0 trims it) of each wall
    pub changes: [f64; 2],
    /// `bendOf()`'s `{ ba, from, missing, deduction }`
    pub bend: Value,
    /// bend allowance (mm)
    pub flat: f64,
}

/// A refusal: the code (`parallel_edges`, `thickness`, `section`, `parallel_walls`, `sides`, `touching`,
/// `too_short`, `bad_radius`) and its parameters (`a`/`b` for `thickness`, `wall`/`need`/`have` for `too_short`).
#[derive(Clone, Debug)]
pub struct JoinNo {
    pub code: &'static str,
    pub params: Value,
}

/// The result of [`join_by_bend`].
pub type JoinOut = Result<JoinOk, JoinNo>;

fn no(code: &'static str) -> JoinOut {
    Err(JoinNo { code, params: jv::obj(vec![]) })
}

fn no_with(code: &'static str, params: Value) -> JoinOut {
    Err(JoinNo { code, params })
}

fn finite(p: V3) -> bool {
    p[0].is_finite() && p[1].is_finite() && p[2].is_finite()
}

/// `joinByBend(w1, w2, sheet)`: see the module comment. `sheet` is the bend's sheet (`{ t, r, k, table? }`, with `r`
/// already at the bend's own radius).
pub fn join_by_bend(w1: &JoinWall, w2: &JoinWall, sheet: &Value) -> JoinOut {
    let r = sheet.get("r").and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
    if !r.is_finite() || r < 0.0 || !w1.t.is_finite() || !w2.t.is_finite() {
        return no("bad_radius");
    }
    for w in [w1, w2] {
        if !(finite(w.p) && finite(w.dir) && finite(w.nb) && finite(w.edge))
            || v::len(w.dir) < 1e-12
            || v::len(w.nb) < 1e-12
            || v::len(w.edge) < 1e-12
        {
            return no("section");
        }
    }
    let e1 = v::norm(w1.edge);
    let e2 = v::norm(w2.edge);
    if v::len(v::cross(e1, e2)) > ANG_TOL {
        return no("parallel_edges");
    }
    if (w1.t - w2.t).abs() > 1e-9 * js::max(1.0, w1.t) {
        return no_with("thickness", jv::obj(vec![("a", jv::num(w1.t)), ("b", jv::num(w2.t))]));
    }
    let th = w1.t;
    // both walls must lie in the section (their direction and thickness side are square to the edges)
    let d1 = v::norm(w1.dir);
    let d2 = v::norm(w2.dir);
    let n1 = v::norm(w1.nb);
    let n2 = v::norm(w2.nb);
    if [d1, n1].iter().any(|x| v::dot(*x, e1).abs() > 1e-6) || [d2, n2].iter().any(|x| v::dot(*x, e1).abs() > 1e-6) {
        return no("section");
    }
    // the section: points projected square to the edges
    let flat = |p: V3| v::sub(p, v::mul(e1, v::dot(p, e1)));
    let p1 = flat(w1.p);
    let p2 = flat(w2.p);
    let c = v::cross(d1, d2);
    let cn = v::dot(c, e1); // sine of the angle between the wall lines (signed about the edge)
    if cn.abs() < ANG_TOL {
        return no("parallel_walls");
    }
    // X = p1 + s1·d1 = p2 + s2·d2 -> s1 = ((p2 − p1) × d2)·e / (d1 × d2)·e
    let q = v::sub(p2, p1);
    let s1 = v::dot(v::cross(q, d2), e1) / cn;
    let s2 = v::dot(v::cross(q, d1), e1) / cn;
    let x = v::add(p1, v::mul(d1, s1));
    let w1v = d1;
    let w2v = v::mul(d2, -1.0);
    let cos_phi = js::max(-1.0, js::min(1.0, v::dot(w1v, w2v)));
    let phi = js::acos(cos_phi);
    // touching: the edges' faces already meet (same place in the section, or the two edge lines cross each other)
    if v::len(v::sub(p1, p2)) <= JOIN_TOUCH {
        return no("touching");
    }
    // the turn: left (+) or right (−) of the path; the thickness must turn with the path, never flip
    let turn = if v::dot(v::cross(w1v, w2v), e1) < 0.0 {
        -1.0
    } else if v::dot(v::cross(w1v, w2v), e1) > 0.0 {
        1.0
    } else {
        0.0
    };
    let left = |w: V3| v::cross(e1, w); // 90° to the left of w about the edge direction
    let toward1 = v::dot(n1, left(w1v)) * turn;
    let toward2 = v::dot(n2, left(w2v)) * turn; // + : the thickness lies toward the bend's centre
    if toward1.abs() < 1e-6 || toward2.abs() < 1e-6 || (toward1 < 0.0) != (toward2 < 0.0) {
        return no("sides");
    }
    let up = toward1 < 0.0; // face A is the inside of the bend when the thickness (toward B) points away from the centre
    let r_a = if up { r } else { r + th };
    let r_b = if up { r + th } else { r };
    let t_len = js::tan(phi / 2.0) * r_a;
    // each flat ends T before X, along its own face-A line
    let end1 = s1 - t_len;
    let end2 = s2 - t_len; // along dir1 / dir2 from the edge points: > 0 extends, < 0 trims
    if let Some(l1) = w1.len
        && end1 <= -l1 + 1e-9
    {
        return no_with("too_short", jv::obj(vec![("wall", 1.into()), ("need", jv::num(-end1)), ("have", jv::num(l1))]));
    }
    if let Some(l2) = w2.len
        && end2 <= -l2 + 1e-9
    {
        return no_with("too_short", jv::obj(vec![("wall", 2.into()), ("need", jv::num(-end2)), ("have", jv::num(l2))]));
    }
    let lift = |p: V3, e: V3| v::add(p, v::mul(e1, v::dot(e, e1))); // back to the edge's own place along the edge axis
    let tan1 = lift(v::add(p1, v::mul(d1, end1)), w1.p);
    let tan2 = lift(v::add(p2, v::mul(d2, end2)), w2.p);
    let theta = phi;
    let bend = bend_of(sheet, theta, r, None);
    let flat_ba = jv::n(&bend, "ba");
    Ok(JoinOk {
        angle: phi * 180.0 / core::f64::consts::PI,
        theta,
        up,
        r,
        r_a,
        r_b,
        setback: t_len,
        corner: lift(x, w1.p),
        tangents: [tan1, tan2],
        changes: [end1, end2],
        bend,
        flat: flat_ba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn wall(p: [f64; 3], dir: [f64; 3], nb: [f64; 3], edge: [f64; 3], t: f64, len: Option<f64>) -> JoinWall {
        JoinWall { p, dir, nb, edge, t, len }
    }

    #[test]
    fn two_walls_at_a_right_angle_join_with_one_bend() {
        // wall 1: a plate on z = 0 (face A at z = 0, metal toward +z) running along +x, edge along +y
        // wall 2: a wall standing at x = 10 with its face A at x = 10 (metal toward -x), edge along +y, growing down
        let w1 = wall([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 1.0, Some(100.0));
        let w2 = wall([10.0, 0.0, 0.0], [0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, Some(100.0));
        let sheet = json!({ "t": 1.0, "r": 1.0, "k": 0.5 });
        let g = join_by_bend(&w1, &w2, &sheet).unwrap();
        assert!((g.angle - 90.0).abs() < 1e-9);
        // face A is outside the bend (the metal lies between the path and the centre)
        assert!(!g.up);
        assert!((g.r_a - 2.0).abs() < 1e-12 && (g.r_b - 1.0).abs() < 1e-12);
        assert!((g.setback - 2.0).abs() < 1e-9);
        // each face-A line ends 2 mm before X = (10, 0, 0) along its own line: wall 1 extends 8 mm (to x = 8),
        // wall 2 is trimmed 2 mm back (its edge at z = 0 moves to z = 2)
        assert!((g.changes[0] - 8.0).abs() < 1e-9, "{:?}", g.changes);
        assert!((g.changes[1] + 2.0).abs() < 1e-9, "{:?}", g.changes);
        assert!((g.tangents[0][0] - 8.0).abs() < 1e-9);
        assert!((g.tangents[1][2] - 2.0).abs() < 1e-9);
        assert!((g.corner[0] - 10.0).abs() < 1e-9 && g.corner[2].abs() < 1e-9);
    }

    #[test]
    fn parallel_walls_and_edges_are_refused() {
        let w1 = wall([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 1.0, None);
        let sheet = json!({ "t": 1.0, "r": 1.0, "k": 0.5 });
        // parallel walls (same direction, shifted along the section)
        let w2 = wall([0.0, 0.0, 5.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 1.0, None);
        assert_eq!(join_by_bend(&w1, &w2, &sheet).unwrap_err().code, "parallel_walls");
        // edges not parallel
        let mut w3 = w2.clone();
        w3.edge = [1.0, 1.0, 0.0];
        w3.dir = [0.0, 0.0, 1.0];
        assert_eq!(join_by_bend(&w1, &w3, &sheet).unwrap_err().code, "parallel_edges");
        // two thicknesses
        let w4 = wall([10.0, 0.0, 0.0], [0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 2.0, None);
        assert_eq!(join_by_bend(&w1, &w4, &sheet).unwrap_err().code, "thickness");
        // walls too short to be trimmed
        let w5 = wall([10.0, 0.0, 0.0], [0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, Some(1.0));
        let e = join_by_bend(&w1, &w5, &sheet).unwrap_err();
        assert_eq!(e.code, "too_short");
        assert_eq!(jv::n(&e.params, "wall"), 2.0);
    }
}
