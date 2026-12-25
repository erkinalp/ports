//! drafting-path.js — what is drawn along a path in a view (MW.657): soft insulation loops, and the places a repeating
//! detail stands. No DOM (the JavaScript 0.16.0 `app/drafting-path.js`). Plan millimetres, angles in degrees.
//! A path is a list of points `[[x, y]…]` (an arc is handed in as short chords); `closed` joins the last to the first.
//!
//!   pathLength(pts, closed)                                    pointAt(pts, s, closed) → { p, dir: [dx, dy] }
//!   roundCorners(pts, closed, r)                               every corner becomes an arc of radius r (less on short legs)
//!   insulationLoops(pts, closed, { width, ratio }) → [[x, y]…]  one continuous line: round loops that touch the two faces of a band
//!       `width` across, one every `ratio` × width along the path, centered on it. Corners are rounded first, so the loops turn
//!       with the path. A path too long for its pitch gets fewer, longer loops (MAX_LOOPS).
//!   repeatPlaces(pts, closed, { spacing, fit, angle }) → [{ x, y, angle }]   from the start, every `spacing`; fit = stretch the
//!       spacing so the last one stands on the end of the path. Each turned with the path plus `angle`.
//!   setLength(pts, len) → pts with its far end moved along its last leg (or cut back) until the path is `len` long

/// `MAX_LOOPS`
pub const MAX_LOOPS: f64 = 2000.0;
/// `MAX_COPIES`
pub const MAX_COPIES: f64 = 500.0;
/// `MIN_WIDTH`
pub const MIN_WIDTH: f64 = 1.0;
/// `MIN_RATIO`
pub const MIN_RATIO: f64 = 0.2;
/// `MAX_RATIO`
pub const MAX_RATIO: f64 = 1.5;

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn ring(pts: &[[f64; 2]], closed: bool) -> Vec<[f64; 2]> {
    if closed && pts.len() > 2 {
        let mut v = pts.to_vec();
        v.push(pts[0]);
        v
    } else {
        pts.to_vec()
    }
}

/// `pathLength(pts, closed)`: the length along the path, closing it when `closed` and it has more than two points.
pub fn path_length(pts: &[[f64; 2]], closed: bool) -> f64 {
    let p = ring(pts, closed);
    let mut l = 0.0;
    for i in 1..p.len() {
        l += dist(p[i - 1], p[i]);
    }
    l
}

/// The path measured once, so that many places along it are cheap.
struct Walker {
    p: Vec<[f64; 2]>,
    at: Vec<f64>,
    l: f64,
}

impl Walker {
    fn new(pts: &[[f64; 2]], closed: bool) -> Walker {
        let p = ring(pts, closed);
        let mut at = vec![0.0];
        for i in 1..p.len() {
            at.push(at[i - 1] + dist(p[i - 1], p[i]));
        }
        let l = at.last().copied().unwrap_or(0.0);
        Walker { p, at, l }
    }
    /// `at(s)` → `{ p, dir }`.
    fn at(&self, s: f64) -> ([f64; 2], [f64; 2]) {
        let v = crate::js::max(0.0, crate::js::min(self.l, s));
        let mut lo = 1usize;
        let mut hi = self.p.len().saturating_sub(1);
        while lo < hi {
            let m = (lo + hi) >> 1;
            if self.at.get(m).copied().unwrap_or(0.0) >= v {
                hi = m;
            } else {
                lo = m + 1;
            }
        }
        while lo < self.p.len().saturating_sub(1)
            && self.at.get(lo).copied().unwrap_or(0.0) - self.at.get(lo - 1).copied().unwrap_or(0.0) <= 0.0
        {
            lo += 1;
        }
        let a = self.p.get(lo - 1).copied().unwrap_or([0.0, 0.0]);
        let b = self.p.get(lo).copied().unwrap_or(a);
        let len = self.at.get(lo).copied().unwrap_or(0.0) - self.at.get(lo - 1).copied().unwrap_or(0.0);
        let len = if len != 0.0 && !len.is_nan() { len } else { 1.0 };
        let k = (v - self.at.get(lo - 1).copied().unwrap_or(0.0)) / len;
        let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        ([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k], dir)
    }
}

/// `pointAt(pts, s, closed)` → `{ p, dir }`.
pub fn point_at(pts: &[[f64; 2]], s: f64, closed: bool) -> ([f64; 2], [f64; 2]) {
    Walker::new(pts, closed).at(s)
}

/// `roundCorners(pts, closed, r)`: every corner becomes an arc of radius r (less on short legs).
pub fn round_corners(pts: &[[f64; 2]], closed: bool, r: f64) -> Vec<[f64; 2]> {
    let n = pts.len();
    if n < 3 || !(r > 0.0) {
        return pts.to_vec();
    }
    let mut out = Vec::new();
    for i in 0..n {
        let b = pts[i];
        if !closed && (i == 0 || i == n - 1) {
            out.push(b);
            continue;
        }
        let a = pts[(i + n - 1) % n];
        let c = pts[(i + 1) % n];
        let l1 = dist(a, b);
        let l2 = dist(b, c);
        if !(l1 > 0.0 && l2 > 0.0) {
            out.push(b);
            continue;
        }
        let u = [(a[0] - b[0]) / l1, (a[1] - b[1]) / l1];
        let v = [(c[0] - b[0]) / l2, (c[1] - b[1]) / l2];
        let theta = (u[0] * v[0] + u[1] * v[1]).clamp(-1.0, 1.0).acos();
        if theta > std::f64::consts::PI - 0.1 || theta < 0.05 {
            out.push(b);
            continue;
        }
        let half = theta / 2.0;
        let t = (r / half.tan()).min(l1 / 2.0).min(l2 / 2.0);
        let rad = t * half.tan();
        let bis = [u[0] + v[0], u[1] + v[1]];
        let bl = bis[0].hypot(bis[1]);
        let bl = if bl != 0.0 && !bl.is_nan() { bl } else { 1.0 };
        let o = [b[0] + bis[0] / bl * rad / half.sin(), b[1] + bis[1] / bl * rad / half.sin()];
        let p1 = [b[0] + u[0] * t, b[1] + u[1] * t];
        let p2 = [b[0] + v[0] * t, b[1] + v[1] * t];
        let a0 = (p1[1] - o[1]).atan2(p1[0] - o[0]);
        let mut sweep = (p2[1] - o[1]).atan2(p2[0] - o[0]) - a0;
        while sweep > std::f64::consts::PI {
            sweep -= 2.0 * std::f64::consts::PI;
        }
        while sweep < -std::f64::consts::PI {
            sweep += 2.0 * std::f64::consts::PI;
        }
        let steps = (sweep.abs() / (std::f64::consts::PI / 24.0)).ceil().max(2.0);
        let steps = steps as usize;
        for k in 0..=steps {
            let g = a0 + sweep * k as f64 / steps as f64;
            out.push([o[0] + rad * g.cos(), o[1] + rad * g.sin()]);
        }
    }
    out
}

/// `insulationLoops(pts, closed, { width, ratio })`: one continuous line of round loops across a band `width` wide.
pub fn insulation_loops(pts: &[[f64; 2]], closed: bool, width: f64, ratio: f64) -> Vec<[f64; 2]> {
    let w_in = if width != 0.0 && width.is_finite() { width } else { 100.0 };
    let big_w = crate::js::max(MIN_WIDTH, w_in);
    let r_in = if ratio != 0.0 && ratio.is_finite() { ratio } else { 0.4 };
    let k = crate::js::max(MIN_RATIO, crate::js::min(MAX_RATIO, r_in));
    if pts.len() < 2 {
        return Vec::new();
    }
    let rounded = round_corners(pts, closed, big_w / 2.0);
    let walk = Walker::new(&rounded, closed);
    let l = walk.l;
    if !(l > 0.0) {
        return Vec::new();
    }
    let mut n = (l / (k * big_w)).round().max(2.0);
    n = n.min(MAX_LOOPS);
    if closed && (n as i64) % 2 != 0 {
        n += 1.0;
    }
    let nn = n.max(1.0) as usize;
    let p = l / nn as f64;
    let rr = (big_w / 2.0).min(0.7 * p);
    let mid = big_w / 2.0 - rr;
    let mut out: Vec<[f64; 2]> = Vec::new();
    let mut put = |s: f64, t: f64| {
        let ss = if closed { ((s % l) + l) % l } else { s };
        let (q, dir) = walk.at(ss);
        let pt = [q[0] - dir[1] * t, q[1] + dir[0] * t];
        match out.last() {
            Some(last) if dist(*last, pt) <= 0.6 => {}
            _ => out.push(pt),
        }
    };
    for i in 0..nn {
        let s = (i as f64 + 0.5) * p;
        let up = if i % 2 != 0 { -1.0 } else { 1.0 };
        let steps = 8usize;
        for j in 0..=steps {
            let a = std::f64::consts::PI * (1.0 - j as f64 / steps as f64);
            put(s + rr * a.cos(), up * (mid + rr * a.sin()));
        }
        if i == nn - 1 && !closed {
            break;
        }
        let s0 = s + rr;
        let t0 = up * mid;
        let s1 = s + p - rr;
        let t1 = -up * mid;
        for j in 1..4 {
            let f = j as f64 / 4.0;
            put(s0 + (s1 - s0) * f, t0 + (t1 - t0) * f);
        }
    }
    if closed {
        if let Some(first) = out.first().copied() {
            out.push(first);
        }
    }
    out
}

/// One place a repeating detail stands: `{ x, y, angle }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RepeatPlace {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}

/// `repeatPlaces(pts, closed, { spacing, fit, angle })`: from the start, every `spacing`; `fit` stretches the spacing so
/// the last one stands on the end of the path. Each turned with the path plus `angle`.
pub fn repeat_places(pts: &[[f64; 2]], closed: bool, spacing: f64, fit: bool, angle: f64) -> Vec<RepeatPlace> {
    if pts.len() < 2 || !(spacing > 0.0) {
        return Vec::new();
    }
    let walk = Walker::new(pts, closed);
    let l = walk.l;
    let mut step = spacing;
    let mut n: f64;
    if fit {
        let gaps = (l / step).round().max(1.0);
        step = l / gaps;
        n = if closed { gaps } else { gaps + 1.0 };
    } else {
        n = (l / step + 1e-9).floor() + 1.0;
        if closed && l - (n - 1.0) * step < 1e-6 && n > 1.0 {
            n -= 1.0;
        }
    }
    n = crate::js::min(MAX_COPIES, n);
    let count = if n.is_finite() && n > 0.0 { n as usize } else { 0 };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let s = i as f64 * step;
        let (q, dir) = walk.at(s);
        let add = if angle.is_finite() { angle } else { 0.0 };
        out.push(RepeatPlace { x: q[0], y: q[1], angle: dir[1].atan2(dir[0]) * (180.0 / std::f64::consts::PI) + add });
    }
    out
}

/// `setLength(pts, len)`: the path with its far end moved along its last leg (or cut back) until the path is `len` long.
pub fn set_length(pts: &[[f64; 2]], len: f64) -> Vec<[f64; 2]> {
    let l = path_length(pts, false);
    if !(len > 0.0) || pts.len() < 2 || !(l > 0.0) {
        return pts.to_vec();
    }
    if len >= l {
        let a = pts[pts.len() - 2];
        let b = pts[pts.len() - 1];
        let leg = dist(a, b);
        let leg = if leg != 0.0 && !leg.is_nan() { leg } else { 1.0 };
        let more = len - l;
        let mut out = pts[..pts.len() - 1].to_vec();
        out.push([b[0] + (b[0] - a[0]) / leg * more, b[1] + (b[1] - a[1]) / leg * more]);
        return out;
    }
    let mut out = vec![pts[0]];
    let mut sum = 0.0;
    for i in 1..pts.len() {
        let leg = dist(pts[i - 1], pts[i]);
        if sum + leg >= len {
            let d = if leg != 0.0 && !leg.is_nan() { leg } else { 1.0 };
            let k = (len - sum) / d;
            out.push([pts[i - 1][0] + (pts[i][0] - pts[i - 1][0]) * k, pts[i - 1][1] + (pts[i][1] - pts[i - 1][1]) * k]);
            break;
        }
        out.push(pts[i]);
        sum += leg;
    }
    out
}
