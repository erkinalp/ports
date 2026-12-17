//! `match.js` (the pure parts) — template matching of symbols on rendered sheets (TakeoffCraft 0.8 EG.67). Ink images:
//! `toInk` (RGBA → darkness), `crop`, `rotate`, `blur`, `trim`, `templateProblem`, `integrals`, `findSymbol` (the
//! sliding correlation at the right angles or every 15°); `suppress` (overlapping finds of one symbol at a threshold)
//! and `workScale` (px per PDF unit so the template's longer side is about `target` px).
//!
//! Landed: `iou`, `suppress`, `work_scale`. Open: the image parts (to_ink, crop, rotate, blur, trim, template_problem,
//! integrals, find_symbol) and `legend::read_legend`/`legend::search_sheet`.

use serde_json::Value;

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn sheet_of(v: &Value) -> String {
    match v.get("sheet") {
        None | Some(Value::Null) => String::new(),
        Some(x) => cc_takeoff_jv_string(x),
    }
}

fn cc_takeoff_jv_string(v: &Value) -> String {
    crate::jv::to_string(Some(v))
}

/// `iou(a, b)` of two boxes { x, y, w, h } (match.js's form: a zero union gives NaN).
pub fn iou(a: &Value, b: &Value) -> f64 {
    let ix = (num(a, "x") + num(a, "w")).min(num(b, "x") + num(b, "w")) - num(a, "x").max(num(b, "x"));
    let iy = (num(a, "y") + num(a, "h")).min(num(b, "y") + num(b, "h")) - num(a, "y").max(num(b, "y"));
    let i = ix.max(0.0) * iy.max(0.0);
    i / (num(a, "w") * num(a, "h") + num(b, "w") * num(b, "h") - i)
}

/// `suppress(cands, threshold, maxOverlap)`: the finds at the threshold, best score first, none overlapping one kept
/// (on the same sheet, IoU above `maxOverlap`).
pub fn suppress(cands: &[Value], threshold: f64, max_overlap: f64) -> Vec<Value> {
    let mut list: Vec<Value> = cands.iter().filter(|c| num(c, "score") >= threshold).cloned().collect();
    list.sort_by(|a, b| num(b, "score").partial_cmp(&num(a, "score")).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<Value> = Vec::new();
    for c in list {
        let cs = sheet_of(&c);
        let clash = keep.iter().any(|k| sheet_of(k) == cs && iou(k, &c) > max_overlap);
        if !clash {
            keep.push(c);
        }
    }
    keep
}

/// `workScale(boxW, boxH, target = 40)`: px per PDF unit so the template's longer side is about `target` px.
pub fn work_scale(box_w: f64, box_h: f64, target: f64) -> f64 {
    (target / box_w.max(box_h)).max(0.2).min(4.0)
}

// ---- the image parts of match.js ----

/// An ink raster: one 0..1 darkness per pixel, row-major (`Float32Array` in the JS; carried as f64 here).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raster {
    pub w: usize,
    pub h: usize,
    pub data: Vec<f64>,
}

impl Raster {
    pub fn new(w: usize, h: usize) -> Raster {
        Raster { w, h, data: vec![0.0; w.saturating_mul(h)] }
    }
    fn at(&self, x: i64, y: i64) -> f64 {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            0.0
        } else {
            self.data.get((y as usize) * self.w + (x as usize)).copied().unwrap_or(0.0)
        }
    }
}

fn f32v(x: f64) -> f64 {
    f64::from(x as f32)
}

/// `toInk(rgba, w, h)`: RGBA bytes → ink darkness (transparent is paper).
pub fn to_ink(rgba: &[u8], w: usize, h: usize) -> Raster {
    let mut out = Raster::new(w, h);
    for i in 0..out.data.len() {
        let j = i.saturating_mul(4);
        let (r, g, b, a) = (
            f64::from(rgba.get(j).copied().unwrap_or(0)) / 255.0,
            f64::from(rgba.get(j + 1).copied().unwrap_or(0)) / 255.0,
            f64::from(rgba.get(j + 2).copied().unwrap_or(0)) / 255.0,
            f64::from(rgba.get(j + 3).copied().unwrap_or(0)) / 255.0,
        );
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        out.data[i] = f32v(1.0 - (lum * a + (1.0 - a)));
    }
    out
}

/// `crop(img, x0, y0, cw, ch)`.
pub fn crop(img: &Raster, x0: f64, y0: f64, cw: f64, ch: f64) -> Raster {
    let x0f = cc_m3d::js::round(x0).max(0.0);
    let y0f = cc_m3d::js::round(y0).max(0.0);
    let cwf = cc_m3d::js::round(cw).min(img.w as f64 - x0f).max(0.0);
    let chf = cc_m3d::js::round(ch).min(img.h as f64 - y0f).max(0.0);
    let (x0, y0, cw, ch) = (x0f as usize, y0f as usize, cwf as usize, chf as usize);
    let mut out = Raster::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let v = img.data.get((y0 + y).saturating_mul(img.w).saturating_add(x0 + x)).copied().unwrap_or(0.0);
            out.data[y * cw + x] = v;
        }
    }
    out
}

/// `rot90(t)`: rotate a raster 90° clockwise (y down).
pub fn rot90(t: &Raster) -> Raster {
    let mut out = Raster::new(t.h, t.w);
    for y in 0..t.h {
        for x in 0..t.w {
            let v = t.data.get(y * t.w + x).copied().unwrap_or(0.0);
            out.data[x * t.h + (t.h - 1 - y)] = v;
        }
    }
    out
}

/// Every 15°: a symbol at any angle is at most 7.5° from one of them.
pub const ANY_ANGLES: [f64; 24] = [
    0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0, 105.0, 120.0, 135.0, 150.0, 165.0, 180.0, 195.0, 210.0, 225.0, 240.0, 255.0, 270.0, 285.0,
    300.0, 315.0, 330.0, 345.0,
];

/// `rotate(t, deg)`: clockwise (y down) about the middle; bilinear, paper outside; right angles exact.
pub fn rotate(t: &Raster, deg: f64) -> Raster {
    let r = ((deg % 360.0) + 360.0) % 360.0;
    if r == 0.0 {
        return t.clone();
    }
    if r % 90.0 == 0.0 {
        let mut o = t.clone();
        for _ in 0..(r / 90.0).round() as usize {
            o = rot90(&o);
        }
        return o;
    }
    let a = r * std::f64::consts::PI / 180.0;
    let (c, s) = (libm::cos(a), libm::sin(a));
    let w = (libm::ceil((t.w as f64 * c).abs() + (t.h as f64 * s).abs())) as usize;
    let h = (libm::ceil((t.w as f64 * s).abs() + (t.h as f64 * c).abs())) as usize;
    let mut out = Raster::new(w, h);
    let (cx0, cy0) = (t.w as f64 / 2.0, t.h as f64 / 2.0);
    let (cx1, cy1) = (w as f64 / 2.0, h as f64 / 2.0);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f64 + 0.5 - cx1;
            let dy = y as f64 + 0.5 - cy1;
            let u = c * dx + s * dy + cx0 - 0.5;
            let v = -s * dx + c * dy + cy0 - 0.5;
            let x0 = libm::floor(u) as i64;
            let y0 = libm::floor(v) as i64;
            let (fx, fy) = (u - libm::floor(u), v - libm::floor(v));
            let f = |xx: i64, yy: i64| t.at(xx, yy);
            out.data[y * w + x] = f32v(
                (f(x0, y0) * (1.0 - fx) + f(x0 + 1, y0) * fx) * (1.0 - fy) + (f(x0, y0 + 1) * (1.0 - fx) + f(x0 + 1, y0 + 1) * fx) * fy,
            );
        }
    }
    out
}

/// `blur(t, passes = 1)`: a 3 × 3 binomial blur (twice ≈ σ 1 px).
pub fn blur(t: &Raster, passes: usize) -> Raster {
    let mut a = t.data.clone();
    for _ in 0..passes {
        let mut b = vec![0.0f64; a.len()];
        let mut c = vec![0.0f64; a.len()];
        for y in 0..t.h {
            for x in 0..t.w {
                let i = y * t.w + x;
                let l = if x > 0 { a.get(i - 1).copied().unwrap_or(0.0) } else { a.get(i).copied().unwrap_or(0.0) };
                let r = if x + 1 < t.w { a.get(i + 1).copied().unwrap_or(0.0) } else { a.get(i).copied().unwrap_or(0.0) };
                b[i] = f32v((l + 2.0 * a.get(i).copied().unwrap_or(0.0) + r) / 4.0);
            }
        }
        for y in 0..t.h {
            for x in 0..t.w {
                let i = y * t.w + x;
                let u = if y > 0 { b.get(i - t.w).copied().unwrap_or(0.0) } else { b.get(i).copied().unwrap_or(0.0) };
                let d = if y + 1 < t.h { b.get(i + t.w).copied().unwrap_or(0.0) } else { b.get(i).copied().unwrap_or(0.0) };
                c[i] = f32v((u + 2.0 * b.get(i).copied().unwrap_or(0.0) + d) / 4.0);
            }
        }
        a = c;
    }
    Raster { w: t.w, h: t.h, data: a }
}

/// `trim(t, ink = 0.08)`: trim blank paper (1 px margin); the origin offset is returned with it.
pub fn trim(t: &Raster, ink: f64) -> (Raster, usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (t.w as i64, t.h as i64, -1i64, -1i64);
    for y in 0..t.h {
        for x in 0..t.w {
            if t.data.get(y * t.w + x).copied().unwrap_or(0.0) > ink {
                if (x as i64) < x0 {
                    x0 = x as i64;
                }
                if (x as i64) > x1 {
                    x1 = x as i64;
                }
                if (y as i64) < y0 {
                    y0 = y as i64;
                }
                if (y as i64) > y1 {
                    y1 = y as i64;
                }
            }
        }
    }
    if x1 < 0 {
        return (t.clone(), 0, 0);
    }
    x0 = (x0 - 1).max(0);
    y0 = (y0 - 1).max(0);
    x1 = (x1 + 1).min(t.w as i64 - 1);
    y1 = (y1 + 1).min(t.h as i64 - 1);
    (crop(t, x0 as f64, y0 as f64, (x1 - x0 + 1) as f64, (y1 - y0 + 1) as f64), x0 as usize, y0 as usize)
}

fn stats(t: &Raster) -> (f64, f64) {
    let n = t.data.len() as f64;
    let (mut s, mut s2) = (0.0, 0.0);
    for v in &t.data {
        s += *v;
        s2 += *v * *v;
    }
    let mean = s / n;
    let v = s2 / n - mean * mean;
    (mean, libm::sqrt(v.max(0.0)))
}

/// `templateProblem(tpl)`: why a template can't be searched for, or None.
pub fn template_problem(tpl: &Raster) -> Option<String> {
    if tpl.w < 4 || tpl.h < 4 {
        return Some(crate::i18n::t("ac.err.small"));
    }
    if stats(tpl).1 < 0.03 {
        return Some(crate::i18n::t("ac.err.empty"));
    }
    None
}

/// A raster's integral images of ink and ink².
#[derive(Clone, Debug, Default)]
pub struct Integrals {
    pub s: Vec<f64>,
    pub s2: Vec<f64>,
    pub w: usize,
}

/// `integrals(img)`.
pub fn integrals(img: &Raster) -> Integrals {
    let w = img.w + 1;
    let mut s = vec![0.0f64; w * (img.h + 1)];
    let mut s2 = vec![0.0f64; w * (img.h + 1)];
    for y in 0..img.h {
        let (mut r, mut r2) = (0.0, 0.0);
        for x in 0..img.w {
            let v = img.data.get(y * img.w + x).copied().unwrap_or(0.0);
            r += v;
            r2 += v * v;
            let i = (y + 1) * w + x + 1;
            s[i] = s.get(y * w + x + 1).copied().unwrap_or(0.0) + r;
            s2[i] = s2.get(y * w + x + 1).copied().unwrap_or(0.0) + r2;
        }
    }
    Integrals { s, s2, w }
}

/// One normalized cross-correlation peak at the top-left of the template (plus sub-pixel offsets).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peak {
    pub x: usize,
    pub y: usize,
    pub dx: f64,
    pub dy: f64,
    pub score: f64,
    pub raw: f64,
}

/// `nccPeaks(img, t, { floor, minStd, I, gate })`.
pub fn ncc_peaks(img: &Raster, t: &Raster, floor: f64, min_std: f64, i: Option<&Integrals>, gate: Option<[f64; 2]>) -> Vec<Peak> {
    let (tm, ts) = stats(t);
    let n = (t.w * t.h) as f64;
    let (mass, g_lo, g_hi) = match gate {
        Some(g) => (tm * n, g[0] * tm * n, g[1] * tm * n),
        None => (0.0, 0.0, 0.0),
    };
    let _ = mass;
    let mut tz = vec![0.0f64; t.data.len()];
    for (i, v) in t.data.iter().enumerate() {
        tz[i] = f32v(*v - tm);
    }
    let tnorm = ts * libm::sqrt(n);
    if t.w > img.w || t.h > img.h {
        return Vec::new();
    }
    let (w, h) = (img.w - t.w + 1, img.h - t.h + 1);
    let mut score = vec![0.0f64; w * h];
    let owned;
    let ints = match i {
        Some(x) => x,
        None => {
            owned = integrals(img);
            &owned
        }
    };
    let iw = ints.w;
    for y in 0..h {
        for x in 0..w {
            let a = y * iw + x;
            let b = a + t.w;
            let c = (y + t.h) * iw + x;
            let e = c + t.w;
            let sum = ints.s.get(e).copied().unwrap_or(0.0) - ints.s.get(b).copied().unwrap_or(0.0) - ints.s.get(c).copied().unwrap_or(0.0)
                + ints.s.get(a).copied().unwrap_or(0.0);
            let sum2 =
                ints.s2.get(e).copied().unwrap_or(0.0) - ints.s2.get(b).copied().unwrap_or(0.0) - ints.s2.get(c).copied().unwrap_or(0.0)
                    + ints.s2.get(a).copied().unwrap_or(0.0);
            let v = sum2 / n - (sum / n) * (sum / n);
            if v < min_std * min_std {
                continue;
            }
            if gate.is_some() && (sum < g_lo || sum > g_hi) {
                continue;
            }
            let mut dot = 0.0;
            let mut k = 0usize;
            for ty in 0..t.h {
                let row = (y + ty) * img.w + x;
                for tx in 0..t.w {
                    dot += tz.get(k).copied().unwrap_or(0.0) * img.data.get(row + tx).copied().unwrap_or(0.0);
                    k += 1;
                }
            }
            score[y * w + x] = f32v(dot / (tnorm * libm::sqrt(v * n)));
        }
    }
    let mut peaks = Vec::new();
    let at = |xx: i64, yy: i64, v: f64| -> f64 {
        if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
            v
        } else {
            score.get((yy as usize) * w + (xx as usize)).copied().unwrap_or(v)
        }
    };
    for y in 0..h {
        for x in 0..w {
            let v = score.get(y * w + x).copied().unwrap_or(0.0);
            if v < floor {
                continue;
            }
            let mut best = true;
            'outer: for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let xx = x as i64 + dx;
                    let yy = y as i64 + dy;
                    if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
                        continue;
                    }
                    let u = score.get((yy as usize) * w + (xx as usize)).copied().unwrap_or(0.0);
                    if u > v || (u == v && (dy < 0 || (dy == 0 && dx < 0))) {
                        best = false;
                        break 'outer;
                    }
                }
            }
            if best {
                let fit = |a: f64, c: f64| -> (f64, f64) {
                    let den = a - 2.0 * v + c;
                    if den >= 0.0 {
                        return (0.0, 0.0);
                    }
                    let d = (((a - c) / (2.0 * den)).clamp(-0.5, 0.5) * 1.0) as f64;
                    (d, -(a - c) * d / 4.0)
                };
                let (dx, gx) = fit(at(x as i64 - 1, y as i64, v), at(x as i64 + 1, y as i64, v));
                let (dy, gy) = fit(at(x as i64, y as i64 - 1, v), at(x as i64, y as i64 + 1, v));
                peaks.push(Peak { x, y, dx, dy, score: (v + gx.max(0.0) + gy.max(0.0)).min(1.0), raw: v });
            }
        }
    }
    peaks
}

/// One find of `findSymbol`: the top-left pixel, template size, angle and score.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hit {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub rot: f64,
    pub score: f64,
}

pub const BLUR: usize = 0;

fn hit_iou(a: &Hit, b: &Hit) -> f64 {
    let ix = (a.x as f64 + a.w as f64).min(b.x as f64 + b.w as f64) - (a.x as f64).max(b.x as f64);
    let iy = (a.y as f64 + a.h as f64).min(b.y as f64 + b.h as f64) - (a.y as f64).max(b.y as f64);
    let i = ix.max(0.0) * iy.max(0.0);
    i / ((a.w * a.h) as f64 + (b.w * b.h) as f64 - i)
}

fn suppress_hits(cands: &[Hit], threshold: f64, max_overlap: f64) -> Vec<Hit> {
    let mut list: Vec<Hit> = cands.iter().filter(|c| c.score >= threshold).cloned().collect();
    list.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<Hit> = Vec::new();
    for c in list {
        if !keep.iter().any(|k| hit_iou(k, &c) > max_overlap) {
            keep.push(c);
        }
    }
    keep
}

fn refine_angle(img: &Raster, template: &Raster, c: &Hit) -> Hit {
    let (cx, cy) = (c.x as f64 + c.w as f64 / 2.0, c.y as f64 + c.h as f64 / 2.0);
    let mut best = c.clone();
    for k in 0..=10 {
        let d = -7.5 + 1.5 * k as f64;
        let r = ((c.rot + d).rem_euclid(360.0) + 360.0) % 360.0;
        let tt = rotate(template, r);
        let pad = 3.0;
        let x0 = ((cx - tt.w as f64 / 2.0).floor() - pad).max(0.0);
        let y0 = ((cy - tt.h as f64 / 2.0).floor() - pad).max(0.0);
        let win = crop(img, x0, y0, tt.w as f64 + 2.0 * pad, tt.h as f64 + 2.0 * pad);
        if win.w < tt.w || win.h < tt.h {
            continue;
        }
        for p in ncc_peaks(&win, &tt, 0.0, 0.02, None, None) {
            if p.score > best.score + 1e-9 {
                best = Hit { x: x0 as usize + p.x, y: y0 as usize + p.y, w: tt.w, h: tt.h, rot: r, score: p.score };
            }
        }
    }
    best
}

/// `findSymbol(img, template, { rotations, floor, smooth, gate })`.
pub fn find_symbol(
    img0: &Raster,
    template0: &Raster,
    rotations: &[f64],
    floor: f64,
    smooth: usize,
    gate: Option<[f64; 2]>,
    stop: Option<&dyn Fn() -> bool>,
) -> Option<Vec<Hit>> {
    let img = if smooth > 0 { blur(img0, smooth) } else { img0.clone() };
    let template = if smooth > 0 { blur(template0, smooth) } else { template0.clone() };
    let ints = integrals(&img);
    let mut list: Vec<f64> = Vec::new();
    for r in rotations {
        let n = ((cc_m3d::js::round(*r) % 360.0) + 360.0) % 360.0;
        if !list.iter().any(|x| *x == n) {
            list.push(n);
        }
    }
    let fine = list.iter().any(|r| r % 90.0 != 0.0);
    let coarse_floor = if fine { (floor - 0.2).max(0.3) } else { floor };
    let mut out: Vec<Hit> = Vec::new();
    for r in &list {
        if stop.is_some_and(|s| s()) {
            return None;
        }
        let tt = rotate(&template, *r);
        let peaks = ncc_peaks(&img, &tt, coarse_floor, 0.02, Some(&ints), gate);
        for p in peaks {
            out.push(Hit { x: p.x, y: p.y, w: tt.w, h: tt.h, rot: *r, score: p.score });
        }
    }
    if !fine {
        return Some(out);
    }
    let best = suppress_hits(&out, coarse_floor, 0.25);
    let mut refined = Vec::new();
    for b in best.iter().take(400) {
        if stop.is_some_and(|s| s()) {
            return None;
        }
        let r = refine_angle(&img, &template, b);
        if r.score >= floor {
            refined.push(r);
        }
    }
    Some(refined)
}
