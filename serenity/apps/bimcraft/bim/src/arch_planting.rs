//! planting.js — the placement behind a Planting element (MW.368 lane 2; the JavaScript 0.14.0 `app/planting.js`).
//! No DOM, no dependency. Metres, plan x/y.
//!   plant_area(opts) → {plants:[{x,y,z,key,kind,width,height,pinned?}], skipped}
//!   plant_line(opts) → same, along a polyline
//!   count_by(plants) → key → n
//! Blue-noise dart throwing: each plant's clear radius is half its width, and no two plants are closer than the sum
//! of their clear radii (crowns never overlap at maturity). Regularity 1 starts from a grid; 0 throws darts
//! anywhere. Same seed → same layout. Pinned plants are kept as they are, count towards the clearances, and are
//! never re-rolled.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]

use serde_json::Value as J;

use crate::js::{jn, max, min};

/// One entry of the planting mix.
#[derive(Debug, Clone, Default)]
pub struct Mix {
    pub key: String,
    /// `tree` or `shrub` (absent means `tree`).
    pub kind: Option<String>,
    pub share: Option<f64>,
    pub min_width: Option<f64>,
    pub max_width: Option<f64>,
    pub height: Option<f64>,
    pub shape: Option<String>,
    /// `Some(false)` rides along as `leaf: false`.
    pub leaf: Option<bool>,
    pub name: Option<String>,
}

/// A plant the person placed by hand: kept as it is, counted for clearances.
#[derive(Debug, Clone, Default)]
pub struct Pinned {
    pub x: f64,
    pub y: f64,
    pub z: Option<f64>,
    pub key: String,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub kind: Option<String>,
}

/// A plant in the result.
#[derive(Debug, Clone, PartialEq)]
pub struct Plant {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub key: String,
    pub kind: String,
    pub width: f64,
    pub height: f64,
    pub pinned: bool,
    pub shape: Option<String>,
    pub leaf: Option<bool>,
    pub name: Option<String>,
}

impl Plant {
    /// The JS shape of the plant (pinned plants carry `pinned: true`; shape/leaf/name only when set).
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("x".into(), jn(self.x));
        o.insert("y".into(), jn(self.y));
        o.insert("z".into(), jn(self.z));
        o.insert("key".into(), J::String(self.key.clone()));
        o.insert("kind".into(), J::String(self.kind.clone()));
        o.insert("width".into(), jn(self.width));
        o.insert("height".into(), jn(self.height));
        if self.pinned {
            o.insert("pinned".into(), J::Bool(true));
        }
        if let Some(s) = &self.shape {
            o.insert("shape".into(), J::String(s.clone()));
        }
        if self.leaf == Some(false) {
            o.insert("leaf".into(), J::Bool(false));
        }
        if let Some(n) = &self.name {
            o.insert("name".into(), J::String(n.clone()));
        }
        J::Object(o)
    }
}

/// The result of a planting layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub plants: Vec<Plant>,
    pub skipped: usize,
}

/// Area options: `area` (metres), `mix`, `spacing` or `count`, `regularity`, `sizeVar`, `seed`, `keepOut`,
/// `margin`, `ground`, `pinned`.
pub struct AreaOpts<'a> {
    pub area: Vec<[f64; 2]>,
    pub mix: Vec<Mix>,
    pub spacing: Option<f64>,
    pub count: Option<f64>,
    pub regularity: Option<f64>,
    pub size_var: Option<f64>,
    pub seed: Option<f64>,
    pub keep_out: Vec<Vec<[f64; 2]>>,
    pub margin: Option<f64>,
    pub ground: Option<&'a dyn Fn(f64, f64) -> f64>,
    pub pinned: Vec<Pinned>,
}

impl Default for AreaOpts<'_> {
    fn default() -> Self {
        AreaOpts {
            area: Vec::new(),
            mix: Vec::new(),
            spacing: None,
            count: None,
            regularity: None,
            size_var: None,
            seed: None,
            keep_out: Vec::new(),
            margin: None,
            ground: None,
            pinned: Vec::new(),
        }
    }
}

/// Line options: `line` (a polyline), the mix and the shared randomness/size settings plus `offset` and `offsetVar`.
pub struct LineOpts<'a> {
    pub line: Vec<[f64; 2]>,
    pub mix: Vec<Mix>,
    pub spacing: Option<f64>,
    pub count: Option<f64>,
    pub regularity: Option<f64>,
    pub size_var: Option<f64>,
    pub seed: Option<f64>,
    pub keep_out: Vec<Vec<[f64; 2]>>,
    pub margin: Option<f64>,
    pub ground: Option<&'a dyn Fn(f64, f64) -> f64>,
    pub pinned: Vec<Pinned>,
    pub offset: Option<f64>,
    pub offset_var: Option<f64>,
}

impl Default for LineOpts<'_> {
    fn default() -> Self {
        LineOpts {
            line: Vec::new(),
            mix: Vec::new(),
            spacing: None,
            count: None,
            regularity: None,
            size_var: None,
            seed: None,
            keep_out: Vec::new(),
            margin: None,
            ground: None,
            pinned: Vec::new(),
            offset: None,
            offset_var: None,
        }
    }
}

/// The mulberry32 generator `const rnd = mulberry(seed)`: same seed → same sequence.
pub struct Mulberry {
    a: u32,
}

impl Mulberry {
    /// `mulberry(s)`: `a = (s >>> 0) || 1`.
    pub fn new(seed: f64) -> Self {
        let u = to_u32(seed);
        Mulberry { a: if u == 0 { 1 } else { u } }
    }
    /// The next value in [0, 1).
    pub fn next(&mut self) -> f64 {
        self.a = self.a.wrapping_add(0x6D2B_79F5);
        let mut t = self.a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4294967296.0
    }
}

/// JS `x >>> 0` (ToUint32).
fn to_u32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let t = if x < 0.0 { x.ceil() } else { x.floor() };
    let m = t.rem_euclid(4294967296.0);
    m as u32
}

/// `inPoly(x, y, poly)`: is the point inside the polygon (even-odd)?
pub fn in_poly(x: f64, y: f64, poly: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (Some(pi), Some(pj)) = (poly.get(i), poly.get(j)) else {
            j = i;
            continue;
        };
        let (xi, yi) = (pi[0], pi[1]);
        let (xj, yj) = (pj[0], pj[1]);
        if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

/// `distSeg(x, y, a, b)`: distance from the point to the segment.
pub fn dist_seg(x: f64, y: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l = dx * dx + dy * dy;
    let t = if l != 0.0 { max(0.0, min(1.0, ((x - a[0]) * dx + (y - a[1]) * dy) / l)) } else { 0.0 };
    (x - (a[0] + t * dx)).hypot(y - (a[1] + t * dy))
}

/// `distPoly(x, y, poly)`: 0 inside, else to the nearest edge.
pub fn dist_poly(x: f64, y: f64, poly: &[[f64; 2]]) -> f64 {
    if in_poly(x, y, poly) {
        return 0.0;
    }
    let mut m = f64::INFINITY;
    let n = poly.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        m = min(m, dist_seg(x, y, *a, *b));
    }
    m
}

fn share_of(m: &Mix) -> f64 {
    // `Math.max(0, +m.share || 0)`: absent, NaN or 0 gives 0.
    match m.share {
        Some(s) if s.is_finite() && s != 0.0 => s.max(0.0),
        _ => 0.0,
    }
}

fn pick_mix<'a>(mix: &'a [Mix], rnd: &mut Mulberry) -> Option<&'a Mix> {
    let sum: f64 = mix.iter().map(share_of).sum();
    let tot = if sum != 0.0 { sum } else { 1.0 };
    let mut r = rnd.next() * tot;
    for m in mix {
        r -= share_of(m);
        if r <= 0.0 {
            return Some(m);
        }
    }
    mix.last()
}

fn default_mix() -> Vec<Mix> {
    vec![Mix {
        key: "tree".into(),
        kind: Some("tree".into()),
        share: Some(1.0),
        min_width: Some(3.0),
        max_width: Some(4.0),
        height: None,
        shape: None,
        leaf: None,
        name: None,
    }]
}

fn make(m: &Mix, rnd: &mut Mulberry, size_var: f64) -> Plant {
    let lo = m.min_width.or(m.max_width).unwrap_or(3.0);
    let hi = max(lo, m.max_width.unwrap_or(lo));
    let k = 1.0 - size_var + size_var * rnd.next();
    let width = max(0.2, lo + (hi - lo) * if size_var != 0.0 { rnd.next() } else { 0.5 });
    let kind = match m.kind.as_deref() {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => "tree".to_string(),
    };
    let h_base = m.height.unwrap_or(if kind == "shrub" { width * 0.8 } else { width * 1.6 });
    let h = h_base * (1.0 - 0.15 * size_var + 0.3 * size_var * (k - (1.0 - size_var)));
    Plant {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        key: m.key.clone(),
        kind,
        width,
        height: max(0.2, h),
        pinned: false,
        shape: m.shape.clone().filter(|s| !s.is_empty()),
        leaf: if m.leaf == Some(false) { Some(false) } else { None },
        name: m.name.clone().filter(|s| !s.is_empty()),
    }
}

fn make_pinned(p: &Pinned, ground: &dyn Fn(f64, f64) -> f64) -> Plant {
    Plant {
        x: p.x,
        y: p.y,
        z: p.z.unwrap_or_else(|| ground(p.x, p.y)),
        key: p.key.clone(),
        kind: match p.kind.as_deref() {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => "tree".to_string(),
        },
        width: p.width.unwrap_or(3.0),
        height: p.height.unwrap_or(5.0),
        pinned: true,
        shape: None,
        leaf: None,
        name: None,
    }
}

fn ok_at(x: f64, y: f64, w: f64, placed: &[Plant], keep_out: &[Vec<[f64; 2]>], margin: f64) -> bool {
    let r = w / 2.0;
    for p in placed {
        if (x - p.x).hypot(y - p.y) < r + p.width / 2.0 - 1e-9 {
            return false;
        }
    }
    for k in keep_out {
        if dist_poly(x, y, k) < margin + 1e-9 {
            return false;
        }
    }
    true
}

fn area_of(poly: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = poly.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        s += a[0] * b[1] - b[0] * a[1];
    }
    s.abs() / 2.0
}

fn count_of(c: Option<f64>) -> Option<f64> {
    // JS truthiness: absent, NaN and 0 are false.
    c.filter(|v| v.is_finite() && *v != 0.0)
}

/// `plantArea(opts)`.
pub fn plant_area(o: &AreaOpts<'_>) -> Layout {
    let poly = &o.area;
    let mix = if o.mix.is_empty() { default_mix() } else { o.mix.clone() };
    let mut rnd = Mulberry::new(o.seed.unwrap_or(1.0));
    let reg = min(1.0, max(0.0, o.regularity.unwrap_or(0.3)));
    let sv = min(1.0, max(0.0, o.size_var.unwrap_or(0.2)));
    let margin = o.margin.unwrap_or(0.5);
    let ground: &dyn Fn(f64, f64) -> f64 = o.ground.unwrap_or(&|_, _| 0.0);
    let a = area_of(poly);
    let count = count_of(o.count);
    let spacing = match count {
        Some(c) => (a / max(1.0, c)).sqrt(),
        None => max(0.3, o.spacing.unwrap_or(4.0)),
    };
    let want = match count {
        Some(c) => max(0.0, c.floor()),
        None => f64::INFINITY,
    };
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for p in poly {
        x0 = min(x0, p[0]);
        x1 = max(x1, p[0]);
        y0 = min(y0, p[1]);
        y1 = max(y1, p[1]);
    }
    let pinned: Vec<Plant> = o.pinned.iter().map(|p| make_pinned(p, ground)).collect();
    let mut placed = pinned.clone();
    let mut free = if want.is_finite() { max(0.0, want - pinned.len() as f64) } else { f64::INFINITY };
    let mut skipped: usize = 0;
    let mut cand: Vec<[f64; 2]> = Vec::new();
    let j = (1.0 - reg) * spacing * 0.5;
    let mut y = y0 + spacing / 2.0;
    while y < y1 {
        let mut x = x0 + spacing / 2.0;
        while x < x1 {
            let cx = x + (rnd.next() - 0.5) * 2.0 * j;
            let cy = y + (rnd.next() - 0.5) * 2.0 * j;
            cand.push([cx, cy]);
            x += spacing;
        }
        y += spacing;
    }
    let loose = 1.0 - reg;
    if loose > 0.0 {
        let extra = (cand.len() as f64 * loose * 3.0).ceil();
        if extra.is_finite() && extra > 0.0 {
            for _ in 0..(extra as usize) {
                let cx = x0 + rnd.next() * (x1 - x0);
                let cy = y0 + rnd.next() * (y1 - y0);
                cand.push([cx, cy]);
            }
        }
    }
    if loose > 0.001 {
        let mut i = cand.len().saturating_sub(1);
        while i > 0 {
            if rnd.next() < loose {
                let k = ((rnd.next() * (i as f64 + 1.0)).floor() as usize).min(i);
                cand.swap(i, k);
            }
            i -= 1;
        }
    }
    let min_gap = spacing * (0.55 + 0.45 * reg);
    for [x, y] in cand {
        if free <= 0.0 {
            break;
        }
        if !in_poly(x, y, poly) {
            continue;
        }
        let Some(m) = pick_mix(&mix, &mut rnd) else { continue };
        let m = m.clone();
        let mut pl = make(&m, &mut rnd, sv);
        if placed.iter().any(|p| (x - p.x).hypot(y - p.y) < max(min_gap, pl.width / 2.0 + p.width / 2.0) - 1e-9) {
            skipped += 1;
            continue;
        }
        if !ok_at(x, y, pl.width, &placed, &o.keep_out, margin) {
            skipped += 1;
            continue;
        }
        pl.x = x;
        pl.y = y;
        pl.z = ground(x, y);
        placed.push(pl);
        free -= 1.0;
    }
    Layout { plants: placed, skipped }
}

/// `plantLine(opts)`.
pub fn plant_line(o: &LineOpts<'_>) -> Layout {
    let line = &o.line;
    let mix = if o.mix.is_empty() { default_mix() } else { o.mix.clone() };
    let mut rnd = Mulberry::new(o.seed.unwrap_or(1.0));
    let sv = min(1.0, max(0.0, o.size_var.unwrap_or(0.2)));
    let reg = min(1.0, max(0.0, o.regularity.unwrap_or(0.8)));
    let margin = o.margin.unwrap_or(0.5);
    let ground: &dyn Fn(f64, f64) -> f64 = o.ground.unwrap_or(&|_, _| 0.0);
    let off = o.offset.unwrap_or(0.0);
    let ov = o.offset_var.unwrap_or(0.5 * (1.0 - reg));
    let mut total = 0.0;
    for i in 1..line.len() {
        let (Some(prev), Some(cur)) = (line.get(i - 1), line.get(i)) else { continue };
        total += (cur[0] - prev[0]).hypot(cur[1] - prev[1]);
    }
    let count = count_of(o.count);
    let step = match count {
        Some(c) => total / max(1.0, c),
        None => max(0.3, o.spacing.unwrap_or(4.0)),
    };
    let mut placed: Vec<Plant> = o.pinned.iter().map(|p| make_pinned(p, ground)).collect();
    let mut skipped: usize = 0;
    let mut d = step / 2.0;
    let mut free = match count {
        Some(c) => max(0.0, c - placed.len() as f64),
        None => f64::INFINITY,
    };
    let at = |s: f64| -> Option<[f64; 4]> {
        let mut acc = 0.0;
        for i in 0..line.len().saturating_sub(1) {
            let (Some(a), Some(b)) = (line.get(i), line.get(i + 1)) else { continue };
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            if s <= acc + l || i + 2 == line.len() {
                let t = if l != 0.0 { (s - acc) / l } else { 0.0 };
                let ux = (b[0] - a[0]) / if l != 0.0 { l } else { 1.0 };
                let uy = (b[1] - a[1]) / if l != 0.0 { l } else { 1.0 };
                return Some([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, -uy, ux]);
            }
            acc += l;
        }
        None
    };
    while d < total && free > 0.0 {
        let s = min(total, max(0.0, d + (rnd.next() - 0.5) * step * (1.0 - reg) * 0.8));
        let Some(q) = at(s) else { break };
        let side = off + (rnd.next() - 0.5) * 2.0 * ov * step * 0.5;
        let x = q[0] + q[2] * side;
        let y = q[1] + q[3] * side;
        let Some(m) = pick_mix(&mix, &mut rnd) else { break };
        let m = m.clone();
        let mut pl = make(&m, &mut rnd, sv);
        if !ok_at(x, y, pl.width, &placed, &o.keep_out, margin) {
            skipped += 1;
            d += step;
            continue;
        }
        pl.x = x;
        pl.y = y;
        pl.z = ground(x, y);
        placed.push(pl);
        free -= 1.0;
        d += step;
    }
    Layout { plants: placed, skipped }
}

/// `countBy(plants)`: plants per key, in first-seen order.
pub fn count_by(plants: &[Plant]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for p in plants {
        if let Some(e) = out.iter_mut().find(|(k, _)| *k == p.key) {
            e.1 += 1;
        } else {
            out.push((p.key.clone(), 1));
        }
    }
    out
}

/// `countBy` as the JS object.
pub fn count_by_json(plants: &[Plant]) -> J {
    let mut o = serde_json::Map::new();
    for (k, n) in count_by(plants) {
        o.insert(k, J::from(n));
    }
    J::Object(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn planting_geometry_and_area() {
        // Node oracle values from app/planting.js (2026-12-20).
        let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert!(in_poly(5.0, 5.0, &sq));
        assert!(!in_poly(15.0, 5.0, &sq));
        assert_eq!(dist_seg(5.0, 5.0, [0.0, 0.0], [10.0, 0.0]), 5.0);
        assert_eq!(dist_seg(-3.0, 4.0, [0.0, 0.0], [10.0, 0.0]), 5.0);
        assert_eq!(dist_poly(5.0, 5.0, &sq), 0.0);
        assert_eq!(dist_poly(-3.0, 4.0, &sq), 3.0);

        let ground = |x: f64, y: f64| x * 0.01 + y * 0.02;
        let area = AreaOpts {
            area: vec![[0.0, 0.0], [12.0, 0.0], [12.0, 8.0], [0.0, 8.0]],
            mix: vec![
                Mix {
                    key: "oak".into(),
                    kind: Some("tree".into()),
                    share: Some(2.0),
                    min_width: Some(3.0),
                    max_width: Some(5.0),
                    height: Some(6.0),
                    ..Default::default()
                },
                Mix {
                    key: "box".into(),
                    kind: Some("shrub".into()),
                    share: Some(1.0),
                    min_width: Some(1.0),
                    max_width: Some(2.0),
                    ..Default::default()
                },
            ],
            spacing: Some(3.0),
            regularity: Some(0.3),
            size_var: Some(0.2),
            seed: Some(7.0),
            keep_out: vec![vec![[5.0, 0.0], [7.0, 0.0], [7.0, 4.0], [5.0, 4.0]]],
            margin: Some(0.5),
            ground: Some(&ground),
            ..Default::default()
        };
        let a = plant_area(&area);
        assert_eq!((a.plants.len(), a.skipped), (8, 28));
        let p0 = &a.plants[0];
        assert!(approx(p0.x, 3.9914126781513914) && approx(p0.y, 3.7774915642803535) && approx(p0.z, 0.115463958067121));
        assert_eq!((p0.key.as_str(), p0.kind.as_str()), ("oak", "tree"));
        assert!(approx(p0.width, 4.9656315241009) && approx(p0.height, 5.883093965090811));
        let p2 = &a.plants[2];
        assert_eq!(p2.key, "oak");
        assert!(approx(p2.x, 10.429088528291322) && approx(p2.y, 0.9538428904255853));
        let p3 = &a.plants[3];
        assert_eq!((p3.key.as_str(), p3.kind.as_str()), ("box", "shrub"));
        assert!(approx(p3.width, 1.3569119728635997) && approx(p3.height, 1.0585628070238853));
        let last = &a.plants[7];
        assert!(approx(last.x, 11.525980710983276) && approx(last.y, 6.703659802675247));
        assert_eq!(count_by_json(&a.plants), serde_json::json!({"oak": 5, "box": 3}));
        let pj = a.plants[0].to_json();
        assert_eq!(pj["kind"], "tree");
        assert!(pj.get("pinned").is_none());

        let area2 = AreaOpts {
            area: sq.to_vec(),
            mix: vec![Mix {
                key: "pine".into(),
                kind: Some("tree".into()),
                share: Some(1.0),
                min_width: Some(2.0),
                max_width: Some(3.0),
                ..Default::default()
            }],
            count: Some(4.0),
            seed: Some(3.0),
            regularity: Some(1.0),
            size_var: Some(0.0),
            pinned: vec![Pinned {
                x: 5.0,
                y: 5.0,
                z: None,
                key: "old".into(),
                width: Some(4.0),
                height: Some(7.0),
                kind: Some("tree".into()),
            }],
            ..Default::default()
        };
        let a2 = plant_area(&area2);
        assert_eq!(a2.plants.len(), 1);
        assert_eq!(a2.skipped, 4);
        let pin = &a2.plants[0];
        assert_eq!((pin.x, pin.y, pin.z, pin.width, pin.height, pin.pinned), (5.0, 5.0, 0.0, 4.0, 7.0, true));
    }

    #[test]
    fn planting_line_and_count() {
        // Node oracle values from app/planting.js (2026-12-20).
        let ground = |_: f64, _: f64| 2.0;
        let line = LineOpts {
            line: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 5.0]],
            mix: vec![Mix {
                key: "maple".into(),
                kind: Some("tree".into()),
                share: Some(1.0),
                min_width: Some(2.0),
                max_width: Some(3.0),
                ..Default::default()
            }],
            spacing: Some(4.0),
            seed: Some(5.0),
            offset: Some(1.0),
            offset_var: Some(0.2),
            ground: Some(&ground),
            ..Default::default()
        };
        let l = plant_line(&line);
        assert_eq!((l.plants.len(), l.skipped), (4, 0));
        let p0 = &l.plants[0];
        assert!(approx(p0.x, 2.1214559429883955) && approx(p0.y, 1.2181946186348795) && p0.z == 2.0);
        assert!(approx(p0.width, 2.0851372012402862) && approx(p0.height, 3.2610816725535057));
        let p2 = &l.plants[2];
        assert!(approx(p2.x, 8.807509749941527) && approx(p2.y, 0.17911258518695838));
        let p3 = &l.plants[3];
        assert!(approx(p3.x, 8.682760173641146) && approx(p3.y, 3.872291245758534));

        let line2 = LineOpts {
            line: vec![[0.0, 0.0], [8.0, 0.0]],
            mix: vec![Mix {
                key: "maple".into(),
                kind: Some("tree".into()),
                share: Some(1.0),
                min_width: Some(2.0),
                max_width: Some(2.0),
                ..Default::default()
            }],
            count: Some(3.0),
            seed: Some(1.0),
            regularity: Some(1.0),
            size_var: Some(0.5),
            pinned: vec![Pinned { x: 0.0, y: 0.0, z: None, key: "p".into(), width: Some(1.0), height: None, kind: None }],
            ..Default::default()
        };
        let l2 = plant_line(&line2);
        assert_eq!(l2.plants.len(), 3);
        assert_eq!(l2.skipped, 1);
        assert_eq!((l2.plants[0].key.as_str(), l2.plants[0].pinned, l2.plants[0].height), ("p", true, 5.0));
        assert_eq!((l2.plants[1].x, l2.plants[1].y), (4.0, 0.0));
        assert!(approx(l2.plants[1].height, 3.0621912685036663));
        assert_eq!((l2.plants[2].x, l2.plants[2].y), (6.666666666666666, 0.0));
        assert!(approx(l2.plants[2].height, 3.056898743622005));
        assert_eq!(count_by(&l2.plants), vec![("p".to_string(), 1), ("maple".to_string(), 2)]);
        // the mulberry helper itself.
        let mut r = Mulberry::new(7.0);
        let first = r.next();
        let mut r2 = Mulberry::new(7.0);
        assert_eq!(first, r2.next());
        assert!(first >= 0.0 && first < 1.0);
    }
}
