// Copyright 2026 CadCraft. Clipper2's `ClipperOffset` for closed paths, ported from Clipper2 commit 46f6391
// (clipper.offset.h / clipper.offset.cpp, `EndType::Polygon`), as manifold-3d 3.5.4's `CrossSection::Offset` uses it
// through `InflatePaths(PathsD, delta, join, EndType::Polygon, miter_limit, precision, arc_tolerance)`.
//
// Not ported: open paths (`EndType::Butt`, `Square`, `Round`, `Joined`), the delta callback, and `USINGZ`. The join
// types Square, Bevel, Round and Miter of closed paths are ported.

// The offsets' indices are bounded by the path lengths (every loop walks one path with its own size), as in Clipper2.
#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::indexing_slicing)]

use super::engine::{self, PathType};
use super::{ClipError, ClipType, FillRule, P64, PD, Path64, PathD, area_d};

pub(crate) type Paths64 = Vec<Path64>;

/// `Clipper2Lib::JoinType`: how the offset treats a corner of a contour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinType {
    Square,
    Bevel,
    Round,
    Miter,
}

const FLOATING_POINT_TOLERANCE: f64 = 1e-12;
const ARC_CONST: f64 = 0.002;

fn hypot(x: f64, y: f64) -> f64 {
    x.hypot(y)
}

/// `GetUnitNormal`: the unit normal of the edge pt1 → pt2 (`(dy, -dx)`, to the right of travel).
fn get_unit_normal(pt1: P64, pt2: P64) -> PD {
    if pt1 == pt2 {
        return PD { x: 0.0, y: 0.0 };
    }
    let dx = (pt2.x.wrapping_sub(pt1.x)) as f64;
    let dy = (pt2.y.wrapping_sub(pt1.y)) as f64;
    let inverse_hypot = 1.0 / hypot(dx, dy);
    PD { x: dy * inverse_hypot, y: -dx * inverse_hypot }
}

/// `NormalizeVector` (`AlmostZero(h, 0.001)`).
fn normalize_vector(vec: PD) -> PD {
    let h = hypot(vec.x, vec.y);
    if h.abs() < 0.001 {
        return PD { x: 0.0, y: 0.0 };
    }
    PD { x: vec.x / h, y: vec.y / h }
}

/// `GetAvgUnitVector`.
fn get_avg_unit_vector(vec1: PD, vec2: PD) -> PD {
    normalize_vector(PD { x: vec1.x + vec2.x, y: vec1.y + vec2.y })
}

/// `GetPerpendic`: `Point64(pt.x + norm.x * delta, pt.y + norm.y * delta)` (the Point64 constructor rounds).
fn get_perpendic(pt: P64, norm: PD, delta: f64) -> P64 {
    P64 { x: super::round_i64(pt.x as f64 + norm.x * delta), y: super::round_i64(pt.y as f64 + norm.y * delta) }
}

/// `GetPerpendicD`.
fn get_perpendic_d(pt: P64, norm: PD, delta: f64) -> PD {
    PD { x: pt.x as f64 + norm.x * delta, y: pt.y as f64 + norm.y * delta }
}

/// `TranslatePoint` on `PointD`.
fn translate_point_d(pt: PD, dx: f64, dy: f64) -> PD {
    PD { x: pt.x + dx, y: pt.y + dy }
}

/// `ReflectPoint`.
fn reflect_point(pt: PD, pivot: PD) -> PD {
    PD { x: pivot.x + (pivot.x - pt.x), y: pivot.y + (pivot.y - pt.y) }
}

/// `GetLineIntersectPt` on `PointD` (the default, not hi-precision, variant).
fn line_intersect_d(ln1a: PD, ln1b: PD, ln2a: PD, ln2b: PD) -> PD {
    let dx1 = ln1b.x - ln1a.x;
    let dy1 = ln1b.y - ln1a.y;
    let dx2 = ln2b.x - ln2a.x;
    let dy2 = ln2b.y - ln2a.y;
    let det = dy1 * dx2 - dy2 * dx1;
    if det == 0.0 {
        return ln1a;
    }
    let t = ((ln1a.x - ln2a.x) * dy2 - (ln1a.y - ln2a.y) * dx2) / det;
    if t <= 0.0 {
        ln1a
    } else if t >= 1.0 {
        ln1b
    } else {
        PD { x: ln1a.x + t * dx1, y: ln1a.y + t * dy1 }
    }
}

/// `Point64(PointD)` (explicit constructor: rounds half away from zero).
fn p64_of_d(p: PD) -> P64 {
    P64 { x: super::round_i64(p.x), y: super::round_i64(p.y) }
}

/// `CrossProduct(vec1, vec2)` (Clipper2's sign: `vec1.y * vec2.x - vec2.y * vec1.x`).
fn cross2(a: PD, b: PD) -> f64 {
    a.y * b.x - b.y * a.x
}

/// `DotProduct(vec1, vec2)`.
fn dot2(a: PD, b: PD) -> f64 {
    a.x * b.x + a.y * b.y
}

/// `StripDuplicates(path, true)`: consecutive duplicates and a repeated closing point are dropped.
fn strip_duplicates(path: &mut Path64) {
    if path.is_empty() {
        return;
    }
    let mut out: Path64 = Vec::with_capacity(path.len());
    let first = path[0];
    let mut last = first;
    out.push(first);
    for &pt in &path[1..] {
        if pt != last {
            last = pt;
            out.push(pt);
        }
    }
    while out.len() > 1 && out[0] == *out.last().unwrap_or(&first) {
        out.pop();
    }
    *path = out;
}

/// `Area(Path64)` (its sign is what matters: the same formula as [`area_d`]).
fn path_area(path: &[P64]) -> f64 {
    let pd: Vec<PD> = path.iter().map(|p| PD { x: p.x as f64, y: p.y as f64 }).collect();
    area_d(&pd)
}

/// `GetLowestClosedPathInfo`: the path whose (highest y, then lowest x) point is extreme, and whether its area is
/// negative.
fn get_lowest_closed_path_info(paths: &[Path64]) -> (Option<usize>, bool) {
    let mut idx = None;
    let mut bot = P64 { x: i64::MAX, y: i64::MIN };
    let mut is_neg_area = false;
    for (i, path) in paths.iter().enumerate() {
        let mut a = f64::MAX;
        for pt in path {
            if (pt.y < bot.y) || (pt.y == bot.y && pt.x >= bot.x) {
                continue;
            }
            if a == f64::MAX {
                a = path_area(path);
                if a == 0.0 {
                    break;
                }
                is_neg_area = a < 0.0;
            }
            idx = Some(i);
            bot = *pt;
        }
    }
    (idx, is_neg_area)
}

/// `ClipperOffset::Group` (`EndType::Polygon`).
struct Group {
    paths_in: Paths64,
    lowest_path_idx: Option<usize>,
    is_reversed: bool,
    join_type: JoinType,
}

impl Group {
    fn new(mut paths: Paths64, join_type: JoinType) -> Group {
        for p in &mut paths {
            strip_duplicates(p);
        }
        let (lowest_path_idx, is_neg_area) = get_lowest_closed_path_info(&paths);
        let is_reversed = lowest_path_idx.is_some() && is_neg_area;
        Group { paths_in: paths, lowest_path_idx, is_reversed, join_type }
    }
}

struct ClipperOffset {
    miter_limit: f64,
    arc_tolerance: f64,
    delta: f64,
    group_delta: f64,
    temp_lim: f64,
    steps_per_rad: f64,
    step_sin: f64,
    step_cos: f64,
    norms: Vec<PD>,
    join_type: JoinType,
}

impl ClipperOffset {
    fn new(miter_limit: f64, arc_tolerance: f64) -> ClipperOffset {
        ClipperOffset {
            miter_limit,
            arc_tolerance,
            delta: 0.0,
            group_delta: 0.0,
            temp_lim: 0.0,
            steps_per_rad: 0.0,
            step_sin: 0.0,
            step_cos: 0.0,
            norms: Vec::new(),
            join_type: JoinType::Bevel,
        }
    }

    /// `BuildNormals(path)`: one normal per edge, the last edge closing the path.
    fn build_normals(&mut self, path: &Path64) {
        self.norms.clear();
        if path.is_empty() {
            return;
        }
        self.norms.reserve(path.len());
        for i in 0..path.len() - 1 {
            self.norms.push(get_unit_normal(path[i], path[i + 1]));
        }
        self.norms.push(get_unit_normal(path[path.len() - 1], path[0]));
    }

    fn do_bevel(&self, path: &Path64, j: usize, k: usize, out: &mut Path64) {
        let pj = path[j];
        let (pt1, pt2) = if j == k {
            let abs_delta = self.group_delta.abs();
            (
                PD { x: pj.x as f64 - abs_delta * self.norms[j].x, y: pj.y as f64 - abs_delta * self.norms[j].y },
                PD { x: pj.x as f64 + abs_delta * self.norms[j].x, y: pj.y as f64 + abs_delta * self.norms[j].y },
            )
        } else {
            (
                PD { x: pj.x as f64 + self.group_delta * self.norms[k].x, y: pj.y as f64 + self.group_delta * self.norms[k].y },
                PD { x: pj.x as f64 + self.group_delta * self.norms[j].x, y: pj.y as f64 + self.group_delta * self.norms[j].y },
            )
        };
        out.push(p64_of_d(pt1));
        out.push(p64_of_d(pt2));
    }

    fn do_square(&self, path: &Path64, j: usize, k: usize, out: &mut Path64) {
        let pj = path[j];
        let vec = if j == k {
            PD { x: self.norms[j].y, y: -self.norms[j].x }
        } else {
            get_avg_unit_vector(PD { x: -self.norms[k].y, y: self.norms[k].x }, PD { x: self.norms[j].y, y: -self.norms[j].x })
        };
        let abs_delta = self.group_delta.abs();
        let pt_q = PD { x: pj.x as f64, y: pj.y as f64 };
        let pt_q = translate_point_d(pt_q, abs_delta * vec.x, abs_delta * vec.y);
        let pt1 = translate_point_d(pt_q, self.group_delta * vec.y, self.group_delta * -vec.x);
        let pt2 = translate_point_d(pt_q, self.group_delta * -vec.y, self.group_delta * vec.x);
        let pt3 = get_perpendic_d(path[k], self.norms[k], self.group_delta);
        if j == k {
            let pt4 = PD { x: pt3.x + vec.x * self.group_delta, y: pt3.y + vec.y * self.group_delta };
            let pt = line_intersect_d(pt1, pt2, pt3, pt4);
            out.push(p64_of_d(reflect_point(pt, pt_q)));
            out.push(p64_of_d(pt));
        } else {
            let pt4 = get_perpendic_d(pj, self.norms[k], self.group_delta);
            let pt = line_intersect_d(pt1, pt2, pt3, pt4);
            out.push(p64_of_d(pt));
            out.push(p64_of_d(reflect_point(pt, pt_q)));
        }
    }

    fn do_miter(&self, path: &Path64, j: usize, k: usize, cos_a: f64, out: &mut Path64) {
        let q = self.group_delta / (cos_a + 1.0);
        let pj = path[j];
        out.push(p64_of_d(PD {
            x: pj.x as f64 + (self.norms[k].x + self.norms[j].x) * q,
            y: pj.y as f64 + (self.norms[k].y + self.norms[j].y) * q,
        }));
    }

    fn do_round(&self, path: &Path64, j: usize, k: usize, angle: f64, out: &mut Path64) {
        let pt = path[j];
        let mut offset_vec = PD { x: self.norms[k].x * self.group_delta, y: self.norms[k].y * self.group_delta };
        if j == k {
            offset_vec = PD { x: -offset_vec.x, y: -offset_vec.y };
        }
        out.push(p64_of_d(PD { x: pt.x as f64 + offset_vec.x, y: pt.y as f64 + offset_vec.y }));
        let steps = (self.steps_per_rad * angle.abs()).ceil() as i64;
        for _ in 1..steps {
            offset_vec = PD {
                x: offset_vec.x * self.step_cos - self.step_sin * offset_vec.y,
                y: offset_vec.x * self.step_sin + offset_vec.y * self.step_cos,
            };
            out.push(p64_of_d(PD { x: pt.x as f64 + offset_vec.x, y: pt.y as f64 + offset_vec.y }));
        }
        out.push(get_perpendic(path[j], self.norms[j], self.group_delta));
    }

    /// `OffsetPoint(group, path, j, k)`.
    fn offset_point(&self, path: &Path64, j: usize, k: usize, out: &mut Path64) {
        if path[j] == path[k] {
            return;
        }
        let mut sin_a = cross2(self.norms[j], self.norms[k]);
        let cos_a = dot2(self.norms[j], self.norms[k]);
        sin_a = sin_a.clamp(-1.0, 1.0);
        if self.group_delta.abs() <= FLOATING_POINT_TOLERANCE {
            out.push(path[j]);
            return;
        }
        if cos_a > -0.999 && (sin_a * self.group_delta < 0.0) {
            // concave: three points whose negative region the finishing union removes
            out.push(get_perpendic(path[j], self.norms[k], self.group_delta));
            out.push(path[j]);
            out.push(get_perpendic(path[j], self.norms[j], self.group_delta));
        } else if cos_a > 0.999 && self.join_type != JoinType::Round {
            self.do_miter(path, j, k, cos_a, out);
        } else if self.join_type == JoinType::Miter {
            if cos_a > self.temp_lim - 1.0 {
                self.do_miter(path, j, k, cos_a, out);
            } else {
                self.do_square(path, j, k, out);
            }
        } else if self.join_type == JoinType::Round {
            self.do_round(path, j, k, sin_a.atan2(cos_a), out);
        } else if self.join_type == JoinType::Bevel {
            self.do_bevel(path, j, k, out);
        } else {
            self.do_square(path, j, k, out);
        }
    }

    /// `OffsetPolygon(group, path)`: one offset contour per input contour (self-intersections are cleaned by the
    /// finishing union).
    fn offset_polygon(&self, path: &Path64, out: &mut Path64) {
        out.clear();
        if path.is_empty() {
            return;
        }
        let n = path.len();
        for j in 0..n {
            let k = if j == 0 { n - 1 } else { j - 1 };
            self.offset_point(path, j, k, out);
        }
    }

    /// `DoGroupOffset(group)` for `EndType::Polygon`.
    fn do_group_offset(&mut self, group: &mut Group, solution: &mut Paths64) {
        if group.lowest_path_idx.is_none() {
            self.delta = self.delta.abs();
        }
        self.group_delta = if group.is_reversed { -self.delta } else { self.delta };
        let abs_delta = self.group_delta.abs();
        self.join_type = group.join_type;
        if group.join_type == JoinType::Round {
            let arc_tol =
                if self.arc_tolerance > FLOATING_POINT_TOLERANCE { abs_delta.min(self.arc_tolerance) } else { abs_delta * ARC_CONST };
            let steps_per_360 = (core::f64::consts::PI / (1.0 - arc_tol / abs_delta).acos()).min(abs_delta * core::f64::consts::PI);
            self.step_sin = (2.0 * core::f64::consts::PI / steps_per_360).sin();
            self.step_cos = (2.0 * core::f64::consts::PI / steps_per_360).cos();
            if self.group_delta < 0.0 {
                self.step_sin = -self.step_sin;
            }
            self.steps_per_rad = steps_per_360 / (2.0 * core::f64::consts::PI);
        }
        for path in &group.paths_in {
            let mut path_out: Path64 = Vec::new();
            if path.len() == 1 {
                // a single point: a square of side 2·|delta| (the reference's only use is Round, not ported here)
                if self.group_delta < 1.0 {
                    continue;
                }
                let pt = path[0];
                let d = abs_delta.ceil() as i64;
                path_out = vec![
                    P64 { x: pt.x - d, y: pt.y - d },
                    P64 { x: pt.x + d, y: pt.y - d },
                    P64 { x: pt.x + d, y: pt.y + d },
                    P64 { x: pt.x - d, y: pt.y + d },
                ];
                solution.push(path_out);
                continue;
            }
            self.build_normals(path);
            self.offset_polygon(path, &mut path_out);
            solution.push(path_out);
        }
    }

    /// `ExecuteInternal(delta)` for one group of closed paths.
    fn execute(&mut self, groups: &mut [Group], delta: f64) -> Result<Paths64, ClipError> {
        let mut solution: Paths64 = Vec::new();
        if delta.abs() < 0.5 {
            for g in groups.iter() {
                solution.extend(g.paths_in.iter().cloned());
            }
        } else {
            self.temp_lim = if self.miter_limit <= 1.0 { 2.0 } else { 2.0 / (self.miter_limit * self.miter_limit) };
            self.delta = delta;
            for g in groups.iter_mut() {
                self.do_group_offset(g, &mut solution);
            }
        }
        if solution.is_empty() {
            return Ok(Vec::new());
        }
        let paths_reversed = groups.first().map(|g| g.is_reversed).unwrap_or(false);
        let mut c = engine::Clipper::new();
        c.set_preserve_collinear(false);
        c.set_reverse_solution(paths_reversed);
        c.add_paths(&solution, PathType::Subject).map_err(ClipError::from)?;
        let fr = if paths_reversed { FillRule::Negative } else { FillRule::Positive };
        let out = c.execute_d(ClipType::Union, fr, 1.0)?;
        Ok(out.iter().map(|p| p.iter().map(|q| P64 { x: super::round_i64(q.x), y: super::round_i64(q.y) }).collect()).collect())
    }
}

/// `InflatePaths(PathsD, delta, jt, EndType::Polygon, miter_limit, precision, arc_tolerance)`: the offset contours in
/// the input units (coordinates rounded to the precision grid, as Clipper2 does).
pub(crate) fn inflate_paths_d(
    paths: &[PathD],
    delta: f64,
    join: JoinType,
    miter_limit: f64,
    precision: i32,
    arc_tolerance: f64,
) -> Result<Vec<PathD>, ClipError> {
    if delta == 0.0 {
        return Ok(paths.to_vec());
    }
    if !(-8..=8).contains(&precision) {
        return Err(ClipError::Range);
    }
    let scale = 10f64.powi(precision);
    let scaled = super::scale_paths_to_64(paths, scale)?;
    let mut groups = vec![Group::new(scaled, join)];
    let mut off = ClipperOffset::new(miter_limit, arc_tolerance * scale);
    let sol = off.execute(&mut groups, delta * scale)?;
    Ok(sol.iter().map(|p| p.iter().map(|q| PD { x: q.x as f64 / scale, y: q.y as f64 / scale }).collect()).collect())
}
