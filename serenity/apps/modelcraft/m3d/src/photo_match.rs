//! photo-match.js (0.13 MW.23) — fit the 3D camera to a photograph. No DOM, no three.js.
//!
//! Written from the textbook relations of projective geometry (vanishing points of parallel lines, calibration from
//! two or three mutually square directions), as the JS is. Millimetres and picture pixels; the camera's principal
//! point is at the picture centre. Ported from `modelcraft-v0.16.0/app/photo-match.js`.
//!
//!   [`solve_photo_match`] `solvePhotoMatch(input)` → [`PhotoMatchResult`]: the camera (`eye`, `target`, `fov`, `up`,
//!                         `roll`, …) or the refusal `{ok:false, code, message}`
//!   [`project_solved`]    `projectSolved(sol, w, h, p)` → a world point's picture pixel (y down), or `None` behind
//!                         the eye
//!   [`fov_from_focal35`]  `fovFromFocal35(mm, w, h)` → the vertical lens angle in degrees for a 35 mm-equivalent
//!                         focal length on a w × h picture (the longer side is 36 mm, so the frame height is 24 mm
//!                         landscape and 36 mm portrait)
//!   [`focal35_from_fov`]  `focal35FromFov(fovDeg, w, h)` → the 35 mm-equivalent focal length for a vertical lens
//!                         angle
//!
//! The private `pair_info` is `pairInfo` (the two lines of a pair, the angle between them and their picture
//! direction); `line_through` and `dist_to_line` are the JS helpers of the same name.
//!
//! The input's `pairs` are `{x, y, z}` picture lines in pixels (x = red, y = green, z = blue up); at least two of
//! the three are needed. A line is `[[x0,y0],[x1,y1]]`; a pair is two such lines. `origin` is the picture pixel of the
//! model origin. `fov` or `focalMm35` types the lens (needed when a pair is parallel in the picture); `scale` is a
//! segment on the axis line through the origin with its true length; `distance` is the eye-to-origin distance when
//! no scale is given (default 10); `flip` takes the other of the two equally good readings (x and y turned half a turn
//! about blue); `parallelTolDeg` is how close to parallel the lines of a pair may be (default 0.3).
//!
//! Refusal codes: `size`, `origin`, `pairs`, `degenerate`, `fov`, `one-point`, `not-square`, `parallel`, `scale`.
//!
//! Spec gap: in the scale probe the JS reads `ap[0]` where `project` can return `null` (an origin far off to the side
//! makes the axis point fall behind the eye) and throws a V8 TypeError; the port returns
//! [`PhotoMatchResult::TypeError`] there.

use crate::js as v8;
use crate::jsmath::JsMath;

/// A point of the picture in pixels (y down).
pub type P2 = [f64; 2];
/// A point in three dimensions.
pub type P3 = [f64; 3];
/// A guide line: its two ends in picture pixels.
pub type Line = [P2; 2];
/// A pair of guide lines on one model axis.
pub type Pair = [Line; 2];

const DEG: f64 = core::f64::consts::PI / 180.0;

const MSG_ONE_POINT: &str = "Two of the guide-line pairs run parallel in the picture (one-point view), so the lens cannot be worked out from them. Type a lens angle or a 35 mm focal length.";

fn sub3(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot3(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross3(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len3(a: P3) -> f64 {
    v8::hypot3(a[0], a[1], a[2])
}
fn unit3(a: P3) -> P3 {
    let l = len3(a);
    [a[0] / l, a[1] / l, a[2] / l]
}
fn neg3(a: P3) -> P3 {
    [-a[0], -a[1], -a[2]]
}
fn dot2(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn refuse(code: &'static str, message: &'static str) -> PhotoMatchResult {
    PhotoMatchResult::Err { code, message }
}

// ---------------------------------------------------------------- options and results

/// The marked guide-line pairs: at least two of `x`, `y`, `z`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pairs {
    pub x: Option<Pair>,
    pub y: Option<Pair>,
    pub z: Option<Pair>,
}

impl Pairs {
    fn get(&self, i: usize) -> Option<Pair> {
        match i {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }
}

/// `scale`: a segment on the axis line through the origin, `{a, b, axis, length}` — its two picture points on that
/// axis line and its true length in model units.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleSeg {
    pub a: P2,
    pub b: P2,
    /// `'x' | 'y' | 'z'` (red, green, blue); anything else is refused as `scale`.
    pub axis: String,
    pub length: f64,
}

/// `solvePhotoMatch`'s input (the `input` object of the JS).
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoMatchInput {
    /// Picture width in pixels; must be above zero
    pub width: f64,
    /// Picture height in pixels; must be above zero
    pub height: f64,
    pub pairs: Pairs,
    /// Picture pixel of the model origin (required)
    pub origin: Option<P2>,
    /// Typed vertical lens angle in degrees; needed when a pair is parallel in the picture
    pub fov: Option<f64>,
    /// 35 mm-equivalent focal length instead of `fov`
    pub focal_mm35: Option<f64>,
    /// Optional scale segment on an axis line through the origin
    pub scale: Option<ScaleSeg>,
    /// Eye-to-origin distance when no scale is given (`None` = 10)
    pub distance: Option<f64>,
    /// Take the other of the two equally good readings (x and y turned half a turn about blue)
    pub flip: bool,
    /// Lines closer than this angle count as parallel in the picture (`None` = 0.3)
    pub parallel_tol_deg: Option<f64>,
}

impl Default for PhotoMatchInput {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            pairs: Pairs::default(),
            origin: None,
            fov: None,
            focal_mm35: None,
            scale: None,
            distance: None,
            flip: false,
            parallel_tol_deg: None,
        }
    }
}

/// The solved frame's axes in camera coordinates (the columns of the JS `M`: x right, y up, looking down −z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axes {
    pub x: P3,
    pub y: P3,
    pub z: P3,
}

impl Axes {
    /// `M[axis]` for `'x'`, `'y'`, `'z'`; `None` for anything else (the JS `undefined`).
    pub fn get(&self, axis: &str) -> Option<P3> {
        match axis {
            "x" => Some(self.x),
            "y" => Some(self.y),
            "z" => Some(self.z),
            _ => None,
        }
    }
}

fn axis_of(m: &Axes, i: usize) -> P3 {
    match i {
        0 => m.x,
        1 => m.y,
        _ => m.z,
    }
}

/// One axis's figure from `quality.angles` / `quality.pixels`; absent axes are `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AxisValue {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub z: Option<f64>,
}

impl AxisValue {
    fn set(&mut self, i: usize, v: f64) {
        match i {
            0 => self.x = Some(v),
            1 => self.y = Some(v),
            _ => self.z = Some(v),
        }
    }
}

/// The fit's quality figures (`quality`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// The angle between the two lines of each marked pair, in degrees
    pub angles: AxisValue,
    /// The reprojection rms error per axis, in pixels
    pub pixels: AxisValue,
    pub rms: f64,
    pub worst: f64,
    /// How far the solved principal point is from the centre, in pixels
    pub principal_offset: f64,
    /// How strongly the narrowest pair converges, in degrees
    pub min_angle: f64,
}

/// The solved camera and its figures (`solvePhotoMatch`'s `ok:true` result).
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoMatch {
    pub eye: P3,
    pub target: P3,
    /// The vertical lens angle in degrees
    pub fov: f64,
    /// The camera's up direction
    pub up: P3,
    /// The camera's up from the level up (world z), about the view direction, in degrees
    pub roll: f64,
    pub persp: bool,
    /// Eye-to-origin distance
    pub distance: f64,
    /// Whether the distance came from the scale segment
    pub scaled: bool,
    /// Whether the lens angle was solved from the pairs (no `fov` / `focalMm35` typed)
    pub solved_fov: bool,
    /// The solved principal point in pixels from the centre (three pairs); `[0, 0]` otherwise
    pub principal: P2,
    /// The focal length in pixels
    pub focal_px: f64,
    /// The 35 mm-equivalent focal length
    pub focal_mm35: f64,
    pub axes: Axes,
    /// The rms reprojection error (the JS `error`)
    pub error: f64,
    pub quality: Quality,
    /// Poor: lines that do not meet their own axes, a principal point far from the centre (three pairs), or a pair
    /// that barely converges. With two pairs the calibration is exact by construction.
    pub good: bool,
}

/// `solvePhotoMatch`'s result: the camera, the refusal `{ok:false, code, message}`, or the JS TypeError of the
/// scale probe.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum PhotoMatchResult {
    Ok(PhotoMatch),
    Err {
        code: &'static str,
        message: &'static str,
    },
    /// The JS reads `ap[0]` of the `null` `project` in the scale probe and throws a V8 TypeError.
    TypeError,
}

// ---------------------------------------------------------------- helpers

/// `lineThrough(p, q)`: the normalised homogeneous line through two points (unit normal, offset); `None` when the
/// points coincide.
fn line_through(p: P2, q: P2) -> Option<P3> {
    let l = cross3([p[0], p[1], 1.0], [q[0], q[1], 1.0]);
    let n = v8::hypot2(l[0], l[1]);
    if !(n > 1e-12) {
        return None;
    }
    Some([l[0] / n, l[1] / n, l[2] / n])
}

/// `distToLine(l, p)`: the distance in pixels of a point from a line.
fn dist_to_line(l: P3, p: P2) -> f64 {
    (l[0] * p[0] + l[1] * p[1] + l[2]).abs()
}

/// `pairInfo`: a pair's two lines through their vanishing point, the angle between them and their picture direction.
struct PairInfo {
    angle: f64,
    infinite: bool,
    vp: Option<P2>,
    dir: P2,
}

fn pair_info(pair: Pair, w: f64, h: f64, tol_deg: f64) -> Option<PairInfo> {
    let to_c = |p: P2| -> P2 { [p[0] - w / 2.0, h / 2.0 - p[1]] };
    let l1 = line_through(to_c(pair[0][0]), to_c(pair[0][1]))?;
    let l2 = line_through(to_c(pair[1][0]), to_c(pair[1][1]))?;
    let v = cross3(l1, l2);
    let sin_a = v[2].abs();
    let angle = v8::min(1.0, sin_a).jasin() / DEG;
    let infinite = angle < tol_deg;
    let d1 = [l1[1], -l1[0]];
    let mut d2 = [l2[1], -l2[0]];
    if d1[0] * d2[0] + d1[1] * d2[1] < 0.0 {
        d2 = [-d2[0], -d2[1]];
    }
    let dm = [d1[0] + d2[0], d1[1] + d2[1]];
    let dn = v8::or(v8::hypot2(dm[0], dm[1]), 1.0);
    Some(PairInfo { angle, infinite, vp: if infinite { None } else { Some([v[0] / v[2], v[1] / v[2]]) }, dir: [dm[0] / dn, dm[1] / dn] })
}

// ---------------------------------------------------------------- public functions

/// `fovFromFocal35(mm, w, h)`: the vertical lens angle in degrees for a 35 mm-equivalent focal length; the picture's
/// longer side is 36 mm (so the frame height is 24 mm landscape, 36 mm portrait).
pub fn fov_from_focal35(mm: f64, w: f64, h: f64) -> f64 {
    let frame_h = if w >= h { 24.0 } else { 36.0 };
    2.0 * (frame_h / 2.0 / mm).jatan() / DEG
}

/// `focal35FromFov(fovDeg, w, h)`: the 35 mm-equivalent focal length for a vertical lens angle.
pub fn focal35_from_fov(fov_deg: f64, w: f64, h: f64) -> f64 {
    let frame_h = if w >= h { 24.0 } else { 36.0 };
    frame_h / 2.0 / (fov_deg * DEG / 2.0).jtan()
}

/// `solvePhotoMatch(input)`: fit the camera to the marked pairs.
pub fn solve_photo_match(input: &PhotoMatchInput) -> PhotoMatchResult {
    let w = input.width;
    let h = input.height;
    if !(w > 0.0 && h > 0.0) {
        return refuse("size", "The picture has no size.");
    }
    let origin = match input.origin {
        Some(o) => o,
        None => return refuse("origin", "Set the origin point on the picture first."),
    };
    let tol = input.parallel_tol_deg.unwrap_or(0.3);
    let have: Vec<usize> = (0..3).filter(|&i| input.pairs.get(i).is_some()).collect();
    if have.len() < 2 {
        return refuse("pairs", "Mark at least two pairs of guide lines (red and green).");
    }

    let mut info: [Option<PairInfo>; 3] = [None, None, None];
    for &i in &have {
        let pair = match input.pairs.get(i) {
            Some(p) => p,
            None => continue,
        };
        match pair_info(pair, w, h, tol) {
            Some(pi) => info[i] = Some(pi),
            None => return refuse("degenerate", "A guide line has its two ends on the same spot."),
        }
    }
    let (ia, ib) = (have[0], have[1]);
    let fin: Vec<usize> = have
        .iter()
        .copied()
        .filter(|&i| match &info[i] {
            Some(pi) => !pi.infinite,
            None => false,
        })
        .collect();

    // typed lens
    let mut fov: Option<f64> = None;
    if let Some(fv) = input.fov {
        if fv > 0.0 {
            fov = Some(fv);
        }
    }
    if fov.is_none() {
        if let Some(fm) = input.focal_mm35 {
            if fm > 0.0 {
                fov = Some(fov_from_focal35(fm, w, h));
            }
        }
    }
    if let Some(fv) = fov {
        if !(fv > 0.5 && fv < 170.0) {
            return refuse("fov", "The lens angle must be between 1 and 170 degrees.");
        }
    }

    let f: f64;
    let mut principal: P2 = [0.0, 0.0];
    let mut pp: P2 = [0.0, 0.0];
    let solved_fov = fov.is_none();
    let vp_of = |i: usize| -> Option<P2> { info[i].as_ref().and_then(|pi| pi.vp) };
    match fov {
        Some(fv) => {
            f = h / 2.0 / (fv * DEG / 2.0).jtan();
        }
        None => {
            if fin.len() < 2 {
                return refuse("one-point", MSG_ONE_POINT);
            }
            if fin.len() == 3 {
                // the principal point is the orthocentre of the vanishing-point triangle
                let (v1, v2, v3) = match (vp_of(0), vp_of(1), vp_of(2)) {
                    (Some(a), Some(b), Some(c)) => (a, b, c),
                    _ => return refuse("one-point", MSG_ONE_POINT),
                };
                let a = [[v2[0] - v3[0], v2[1] - v3[1]], [v1[0] - v3[0], v1[1] - v3[1]]];
                let b = [dot2(v1, a[0]), dot2(v2, a[1])];
                let det = a[0][0] * a[1][1] - a[0][1] * a[1][0];
                if det.abs() > 1e-9 {
                    pp = [(b[0] * a[1][1] - a[0][1] * b[1]) / det, (a[0][0] * b[1] - b[0] * a[1][0]) / det];
                }
                let f2 = -((v1[0] - pp[0]) * (v2[0] - pp[0]) + (v1[1] - pp[1]) * (v2[1] - pp[1]));
                if !(f2 > 0.0) {
                    return refuse(
                        "not-square",
                        "The three directions cannot be square to each other: check the lines are on the right edges.",
                    );
                }
                f = f2.sqrt();
                principal = pp;
            } else {
                let (va, vb) = match (vp_of(fin[0]), vp_of(fin[1])) {
                    (Some(a), Some(b)) => (a, b),
                    _ => return refuse("one-point", MSG_ONE_POINT),
                };
                let f2 = -(va[0] * vb[0] + va[1] * vb[1]);
                if !(f2 > 0.0) {
                    return refuse("not-square", "The two directions cannot be square to each other: the lines are on the wrong edges.");
                }
                f = f2.sqrt();
            }
        }
    }

    // direction of an axis in camera coords (x right, y up, looking down -z)
    let centre_dir = |inf: &PairInfo| -> P3 {
        if inf.infinite {
            [inf.dir[0], inf.dir[1], 0.0]
        } else {
            match inf.vp {
                Some(vp) => unit3([vp[0] - pp[0], vp[1] - pp[1], -f]),
                None => [0.0, 0.0, 0.0],
            }
        }
    };
    let pa = match &info[ia] {
        Some(pi) => pi,
        None => return refuse("pairs", "Mark at least two pairs of guide lines (red and green)."),
    };
    let pb = match &info[ib] {
        Some(pi) => pi,
        None => return refuse("pairs", "Mark at least two pairs of guide lines (red and green)."),
    };
    let da = centre_dir(pa);
    let db = centre_dir(pb);
    if pa.infinite && pb.infinite && (da[0] * db[1] - da[1] * db[0]).abs() < 1e-3 {
        return refuse("parallel", "The two pairs run the same way in the picture: they must follow different edges.");
    }

    // candidate readings: the sign of each of the two directions
    let mut cands: Vec<Axes> = Vec::new();
    for sa in [1.0, -1.0] {
        for sb in [1.0, -1.0] {
            let a = if sa == 1.0 { da } else { neg3(da) };
            let b0 = if sb == 1.0 { db } else { neg3(db) };
            let d = dot3(b0, a);
            let b = unit3(sub3(b0, [a[0] * d, a[1] * d, a[2] * d])); // square to a
            if !(len3(b) > 0.5) || b[0].is_nan() {
                continue;
            }
            let c = cross3(a, b);
            // right-handed: x × y = z, y × z = x, z × x = y
            let cols = match (ia, ib) {
                (0, 1) => Axes { x: a, y: b, z: c },
                (0, 2) => Axes { x: a, y: neg3(c), z: b },
                _ => Axes { x: c, y: a, z: b }, // 'yz'
            };
            cands.push(cols);
        }
    }
    if cands.is_empty() {
        return refuse("parallel", "The guide lines do not give two different directions.");
    }
    let eps = 1e-9;
    let rank =
        |m: &Axes| -> [i32; 3] { [if m.z[1] > eps { 1 } else { 0 }, if m.x[0] > eps { 1 } else { 0 }, if m.y[0] > eps { 1 } else { 0 }] };
    v8::sort_by(&mut cands, |p, q| {
        let rp = rank(p);
        let rq = rank(q);
        for i in 0..3 {
            if rp[i] != rq[i] {
                return f64::from(rq[i] - rp[i]);
            }
        }
        0.0
    });
    let top = match cands.first() {
        Some(m) => rank(m)[0],
        None => return refuse("parallel", "The guide lines do not give two different directions."),
    };
    let group: Vec<Axes> = cands.iter().copied().filter(|m| rank(m)[0] == top).collect();
    let mi = if input.flip && group.len() > 1 { 1 } else { 0 };
    let m = match group.get(mi) {
        Some(m) => *m,
        None => return refuse("parallel", "The guide lines do not give two different directions."),
    };

    // origin ray
    let o: P2 = [origin[0] - w / 2.0, h / 2.0 - origin[1]];
    let ray = unit3([o[0] - pp[0], o[1] - pp[1], -f]);
    let mut d = match input.distance {
        Some(v) if v > 0.0 => v,
        _ => 10.0,
    };
    let mut scaled = false;

    let project =
        |xc: P3| -> Option<P2> { if xc[2] < -1e-12 { Some([pp[0] + f * xc[0] / -xc[2], pp[1] + f * xc[1] / -xc[2]]) } else { None } };

    if let Some(sc) = &input.scale {
        if sc.length > 0.0 {
            let axis = match m.get(&sc.axis) {
                Some(a) => a,
                None => {
                    return refuse("scale", "Pick the axis the scale segment runs along (red, green or blue).");
                }
            };
            // param s along the axis line through the origin at unit distance; solve from the image point
            let line_param = |pt: P2| -> Result<Option<f64>, ()> {
                let q: P2 = [pt[0] - w / 2.0, h / 2.0 - pt[1]];
                // orthogonally project onto the image line origin -> axis vanishing point
                let ap = match project([ray[0] + axis[0] * 1e-6, ray[1] + axis[1] * 1e-6, ray[2] + axis[2] * 1e-6]) {
                    Some(ap) => ap,
                    None => return Err(()), // the JS reads ap[0] of null and throws a TypeError
                };
                let mut dir = [ap[0] - o[0], ap[1] - o[1]];
                let dl = v8::hypot2(dir[0], dir[1]);
                if !(dl > 0.0) {
                    return Ok(None);
                }
                dir = [dir[0] / dl, dir[1] / dl];
                let tpar = (q[0] - o[0]) * dir[0] + (q[1] - o[1]) * dir[1];
                let qq = [o[0] + tpar * dir[0], o[1] + tpar * dir[1]];
                // f*(t.x + s A.x) / -(t.z + s A.z) = qq.x  (same for y); pick the better-conditioned coordinate
                let mut best: Option<(usize, f64)> = None;
                for c in [0usize, 1] {
                    let den = -qq[c] * axis[2] - f * axis[c];
                    let better = match best {
                        None => true,
                        Some((_, bd)) => den.abs() > bd.abs(),
                    };
                    if better {
                        best = Some((c, den));
                    }
                }
                let (c, den) = match best {
                    Some(b) => b,
                    None => return Ok(None),
                };
                if den.abs() < 1e-12 {
                    return Ok(None);
                }
                Ok(Some((f * ray[c] + qq[c] * ray[2]) / den))
            };
            let sa = match line_param(sc.a) {
                Ok(v) => v,
                Err(()) => return PhotoMatchResult::TypeError,
            };
            let sb = match line_param(sc.b) {
                Ok(v) => v,
                Err(()) => return PhotoMatchResult::TypeError,
            };
            match (sa, sb) {
                (Some(sa), Some(sb)) => {
                    if (sb - sa).abs() < 1e-9 {
                        return refuse("scale", "The scale segment is too short or points straight at the camera.");
                    }
                    d = sc.length / (sb - sa).abs();
                    scaled = true;
                }
                _ => return refuse("scale", "The scale segment is too short or points straight at the camera."),
            }
        }
    }

    let t: P3 = [ray[0] * d, ray[1] * d, ray[2] * d]; // origin in camera coords
    // M columns = world axes in camera coords; camera axes in world = rows of M
    let row = |r: usize| -> P3 { [m.x[r], m.y[r], m.z[r]] };
    let cam_x = row(0);
    let cam_y = row(1);
    let cam_z = row(2);
    // eye = -M^T t, i.e. world coords of the camera centre
    let eye: P3 = [-dot3(m.x, t), -dot3(m.y, t), -dot3(m.z, t)];
    let look = neg3(cam_z);
    let target: P3 = [eye[0] + look[0] * d, eye[1] + look[1] * d, eye[2] + look[2] * d];
    // roll: angle of the camera's up from the level up (world z), about the view direction
    let lv = cross3([0.0, 0.0, 1.0], cam_z);
    let level_x = if len3(lv) > 1e-9 { unit3(lv) } else { [1.0, 0.0, 0.0] };
    let level_y = cross3(cam_z, level_x);
    let roll = dot3(cam_x, level_y).jatan2(dot3(cam_x, level_x)) / DEG;

    let fov_out = 2.0 * (h / 2.0 / f).jatan() / DEG;

    // quality: reprojection of each axis onto the marked lines
    let mut angles = AxisValue::default();
    let mut pixels = AxisValue::default();
    let mut sum = 0.0;
    let mut cnt = 0.0;
    let mut worst = 0.0;
    for &i in &have {
        let (angle, ax) = match &info[i] {
            Some(pi) => (pi.angle, axis_of(&m, i)),
            None => continue,
        };
        angles.set(i, angle);
        let mut pred_vp: Option<P2> = None;
        let mut pred_dir: Option<P2> = None;
        if ax[2] < -1e-9 || ax[2] > 1e-9 {
            pred_vp = Some([pp[0] + f * ax[0] / -ax[2], pp[1] + f * ax[1] / -ax[2]]);
        } else {
            pred_dir = Some([ax[0], ax[1]]);
        }
        let mut e = 0.0;
        let mut n = 0.0;
        let pair = match input.pairs.get(i) {
            Some(p) => p,
            None => continue,
        };
        for l in pair {
            let c0: P2 = [(l[0][0] + l[1][0]) / 2.0 - w / 2.0, h / 2.0 - (l[0][1] + l[1][1]) / 2.0];
            let pts = [[l[0][0] - w / 2.0, h / 2.0 - l[0][1]], [l[1][0] - w / 2.0, h / 2.0 - l[1][1]]];
            let ln = if let Some(pv) = pred_vp {
                // far vanishing points (axis nearly parallel to the picture) are better kept as a direction
                let d = [pv[0] - c0[0], pv[1] - c0[1]];
                let mut line = line_through(c0, [c0[0] + d[0], c0[1] + d[1]]);
                if v8::hypot2(d[0], d[1]) < 1e-9 {
                    line = None;
                }
                line
            } else {
                match pred_dir {
                    Some(pd) => line_through(c0, [c0[0] + pd[0], c0[1] + pd[1]]),
                    None => None,
                }
            };
            let ln = match ln {
                Some(line) => line,
                None => continue,
            };
            for p in pts {
                let dd = dist_to_line(ln, p);
                e += dd * dd;
                n += 1.0;
                worst = v8::max(worst, dd);
            }
        }
        pixels.set(i, if n != 0.0 { (e / n).sqrt() } else { 0.0 });
        sum += e;
        cnt += n;
    }
    let rms = if cnt != 0.0 { (sum / cnt).sqrt() } else { 0.0 };
    let principal_offset = v8::hypot2(principal[0], principal[1]);
    let min_angle = have
        .iter()
        .map(|&i| match &info[i] {
            Some(pi) => pi.angle,
            None => f64::NAN,
        })
        .fold(f64::INFINITY, |acc, v| v8::min(acc, v));
    let good = rms < 3.0 && principal_offset < 0.1 * v8::max(w, h) && (pa.infinite || min_angle >= 2.0);
    let focal_mm35 = focal35_from_fov(fov_out, w, h);
    PhotoMatchResult::Ok(PhotoMatch {
        eye,
        target,
        fov: fov_out,
        up: cam_y,
        roll,
        persp: true,
        distance: d,
        scaled,
        solved_fov,
        principal,
        focal_px: f,
        focal_mm35,
        axes: m,
        error: rms,
        quality: Quality { angles, pixels, rms, worst, principal_offset, min_angle },
        good,
    })
}

/// `projectSolved(sol, w, h, p)`: a world point's picture pixel (y down) through a solved camera; `None` behind the
/// eye.
pub fn project_solved(sol: &PhotoMatch, w: f64, h: f64, p: P3) -> Option<P2> {
    let z = unit3(sub3(sol.eye, sol.target));
    let x = unit3(cross3(sol.up, z));
    let y = cross3(z, x);
    let d = sub3(p, sol.eye);
    let cx = dot3(d, x);
    let cy = dot3(d, y);
    let cz = dot3(d, z);
    if cz >= -1e-12 {
        return None;
    }
    let f = h / 2.0 / (sol.fov * DEG / 2.0).jtan();
    Some([w / 2.0 + f * cx / -cz, h / 2.0 - f * cy / -cz])
}
