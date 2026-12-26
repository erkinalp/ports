//! drafting-pattern.js — where a hatch region's pattern sits (MW.706): a start point (plan mm; in an elevation or drafting
//! view, the view's own mm) and an angle (degrees, counter-clockwise). No value, or 0, 0 and 0, is the drawing as it was.
//! No DOM (the JavaScript 0.16.0 `app/drafting-pattern.js`).
//!
//!   placeOf(d) → { origin: [x, y], angle } | null (not placed)        cleanOrigin(v) · cleanAngle(v) (-180 < a ≤ 180; bad → 0)
//!   inFrame(outer, holes, place, draw) → strokes [x1, y1, x2, y2, …]: the region is taken into the pattern's own axes, draw(outer,
//!       holes) fills it there as always, and the strokes are brought back
//!   edgeAngle(a, b) → the direction of a picked edge, -90 < a ≤ 90 (courses run along it, never upside down)
//!   placedFamilies(families, place) → line families { angle, x, y, dx, dy, dashes } moved and turned (x, y the line's base point;
//!       dx, dy along and across the line, so they do not change)

use crate::js;

const RAD: f64 = std::f64::consts::PI / 180.0;

fn num(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// `cleanAngle(v)`: -180 &lt; a ≤ 180; a bad value is 0.
pub fn clean_angle(v: f64) -> f64 {
    let mut a = num(v) % 360.0;
    if a > 180.0 {
        a -= 360.0;
    } else if a <= -180.0 {
        a += 360.0;
    }
    if a == 0.0 || a.is_nan() { 0.0 } else { a }
}

/// `cleanOrigin(v)`: two finite numbers (0 when bad).
pub fn clean_origin(origin: Option<[f64; 2]>) -> [f64; 2] {
    match origin {
        Some([x, y]) => [num(x), num(y)],
        None => [0.0, 0.0],
    }
}

/// A pattern's place: its origin and angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub origin: [f64; 2],
    pub angle: f64,
}

/// `placeOf(d)`: the pattern's place, or None when it is not placed (0, 0 and 0).
pub fn place_of(pattern_origin: Option<[f64; 2]>, pattern_angle: f64) -> Option<Place> {
    let origin = clean_origin(pattern_origin);
    let angle = clean_angle(pattern_angle);
    if origin[0] != 0.0 || origin[1] != 0.0 || angle != 0.0 { Some(Place { origin, angle }) } else { None }
}

/// `inFrame(outer, holes, place, draw)`: the region is taken into the pattern's own axes, `draw` fills it there, and the
/// strokes are brought back.
pub fn in_frame(
    outer: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    place: Option<Place>,
    draw: impl FnOnce(&[[f64; 2]], &[Vec<[f64; 2]>]) -> Vec<f64>,
) -> Vec<f64> {
    let Some(place) = place else { return draw(outer, holes) };
    let c = (place.angle * RAD).cos();
    let s = (place.angle * RAD).sin();
    let [ox, oy] = place.origin;
    let to = |ring: &[[f64; 2]]| -> Vec<[f64; 2]> {
        ring.iter().map(|[x, y]| [(x - ox) * c + (y - oy) * s, -(x - ox) * s + (y - oy) * c]).collect()
    };
    let outer_t = to(outer);
    let holes_t: Vec<Vec<[f64; 2]>> = holes.iter().map(|h| to(h)).collect();
    let segs = draw(&outer_t, &holes_t);
    let mut out = vec![0.0; segs.len()];
    let mut i = 0usize;
    while i + 1 < segs.len() {
        let u = segs[i];
        let v = segs[i + 1];
        out[i] = ox + u * c - v * s;
        out[i + 1] = oy + u * s + v * c;
        i += 2;
    }
    out
}

/// `edgeAngle(a, b)`: the direction of a picked edge, -90 &lt; a ≤ 90 (courses run along it, never upside down).
pub fn edge_angle(a: [f64; 2], b: [f64; 2]) -> f64 {
    let mut d = (b[1] - a[1]).atan2(b[0] - a[0]) / RAD;
    if d > 90.0 {
        d -= 180.0;
    } else if d <= -90.0 {
        d += 180.0;
    }
    let r = js::round(d * 1e9) / 1e9;
    if r == 0.0 || r.is_nan() { 0.0 } else { r }
}

/// One line family as patternFamilies returns it (angle in degrees, base point x / y, offsets dx / dy, dashes).
#[derive(Clone, Debug, PartialEq)]
pub struct FamilyLine {
    pub angle: f64,
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
    pub dashes: Vec<f64>,
}

/// `placedFamilies(families, place)`: line families moved and turned (x, y the line's base point; dx, dy unchanged).
pub fn placed_families(families: &[FamilyLine], place: Option<Place>) -> Vec<FamilyLine> {
    let Some(place) = place else { return families.to_vec() };
    let c = (place.angle * RAD).cos();
    let s = (place.angle * RAD).sin();
    let [ox, oy] = place.origin;
    families
        .iter()
        .map(|f| FamilyLine {
            angle: f.angle + place.angle,
            x: ox + f.x * c - f.y * s,
            y: oy + f.x * s + f.y * c,
            dx: f.dx,
            dy: f.dy,
            dashes: f.dashes.clone(),
        })
        .collect()
}
