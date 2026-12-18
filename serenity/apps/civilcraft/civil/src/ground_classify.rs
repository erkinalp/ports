//! ground-classify.js — find the ground in a point cloud that has no ground class (a drone cloud), 0.8 SU.935: the
//! progressive morphological filter of Zhang et al. (2003) on the grid of the lowest point in each cell.

use crate::geo::P3;
use crate::js::{J, arr};
use serde_json::{Value, json};

pub const DEFAULTS_SLOPE: f64 = 0.3;
pub const DEFAULTS_MAX_OBJECT_CELLS: f64 = 20.0;

/// The filter's settings (`classifyGround(points, opts)`).
#[derive(Clone, Copy, Debug)]
pub struct GroundOpts {
    pub cell: f64,
    pub max_object: Option<f64>,
    pub slope: Option<f64>,
    pub initial_height: Option<f64>,
    pub max_height: Option<f64>,
    pub low_noise: Option<f64>,
    pub max_cells: Option<f64>,
}
impl GroundOpts {
    pub fn new(cell: f64) -> GroundOpts {
        GroundOpts { cell, max_object: None, slope: None, initial_height: None, max_height: None, low_noise: None, max_cells: None }
    }
}

/// Why a cloud could not be classified.
#[derive(Clone, Debug, PartialEq)]
pub enum GroundError {
    Cell,
    Cells { cells: f64, max: f64 },
}
impl GroundError {
    pub fn code(&self) -> &'static str {
        match self {
            GroundError::Cell => "cell",
            GroundError::Cells { .. } => "cells",
        }
    }
    pub fn message(&self) -> String {
        match self {
            GroundError::Cell => "classifyGround: cell must be > 0".to_string(),
            GroundError::Cells { cells, max } => format!("classifyGround: too many cells ({cells} > {max})"),
        }
    }
}

/// The counts of a classification.
#[derive(Clone, Copy, Debug, Default)]
pub struct GroundCounts {
    pub points: usize,
    pub cells: usize,
    pub ground: usize,
    pub objects: usize,
    pub low_noise: usize,
    pub filled: usize,
}
impl J for GroundCounts {
    fn j(&self) -> Value {
        json!({ "points": self.points, "cells": self.cells, "ground": self.ground, "objects": self.objects,
            "lowNoise": self.low_noise, "filled": self.filled })
    }
}

/// The result: the ground points, the counts, the windows tried and the settings used.
#[derive(Clone, Debug)]
pub struct GroundClassify {
    pub ground: Vec<P3>,
    pub counts: GroundCounts,
    pub windows: Vec<usize>,
    pub settings: Value,
}
impl J for GroundClassify {
    fn j(&self) -> Value {
        json!({ "ground": self.ground.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>(),
            "counts": self.counts.j(), "windows": self.windows, "settings": self.settings })
    }
}

fn sweep(src: &[f64], dst: &mut [f64], nx: usize, ny: usize, r: usize, is_min: bool, tmp: &mut [f64]) {
    for j in 0..ny {
        for i in 0..nx {
            let mut v = if is_min { f64::INFINITY } else { f64::NEG_INFINITY };
            let a = i.saturating_sub(r);
            let e = (i + r).min(nx.saturating_sub(1));
            for aa in a..=e {
                if let Some(&s) = src.get(j * nx + aa) {
                    v = if is_min { v.min(s) } else { v.max(s) };
                }
            }
            if let Some(t) = tmp.get_mut(j * nx + i) {
                *t = v;
            }
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let mut v = if is_min { f64::INFINITY } else { f64::NEG_INFINITY };
            let b = j.saturating_sub(r);
            let e = (j + r).min(ny.saturating_sub(1));
            for bb in b..=e {
                if let Some(&s) = tmp.get(bb * nx + i) {
                    v = if is_min { v.min(s) } else { v.max(s) };
                }
            }
            if let Some(d) = dst.get_mut(j * nx + i) {
                *d = v;
            }
        }
    }
}

fn open(src: &[f64], nx: usize, ny: usize, r: usize) -> Vec<f64> {
    let mut a = vec![0.0; src.len()];
    let mut tmp = vec![0.0; src.len()];
    sweep(src, &mut a, nx, ny, r, true, &mut tmp);
    let mut b = vec![0.0; src.len()];
    sweep(&a, &mut b, nx, ny, r, false, &mut tmp);
    b
}

/// `classifyGround(points, opts)`: the progressive morphological filter.
pub fn classify_ground(points: &[P3], opts: &GroundOpts) -> Result<GroundClassify, GroundError> {
    let cell = opts.cell;
    if !(cell > 0.0) {
        return Err(GroundError::Cell);
    }
    let slope = opts.slope.unwrap_or(DEFAULTS_SLOPE);
    let max_object = opts.max_object.unwrap_or(cell * DEFAULTS_MAX_OBJECT_CELLS);
    let h0 = opts.initial_height.unwrap_or(cell * 0.3);
    let h_max = opts.max_height.unwrap_or(cell * 6.0);
    let low_noise = opts.low_noise.unwrap_or(slope * cell * 3.0 + 3.0 * h0);
    let max_cells = opts.max_cells.unwrap_or(2e7);
    let settings =
        json!({ "cell": cell, "slope": slope, "maxObject": max_object, "initialHeight": h0, "maxHeight": h_max, "lowNoise": low_noise });
    let mut counts = GroundCounts { points: points.len(), ..GroundCounts::default() };
    if points.is_empty() {
        return Ok(GroundClassify { ground: Vec::new(), counts, windows: Vec::new(), settings });
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let nx_f = ((max_x - min_x) / cell).floor() + 1.0;
    let ny_f = ((max_y - min_y) / cell).floor() + 1.0;
    if nx_f * ny_f > max_cells {
        return Err(GroundError::Cells { cells: nx_f * ny_f, max: max_cells });
    }
    let nx = crate::js::usize_of(nx_f).unwrap_or(0);
    let ny = crate::js::usize_of(ny_f).unwrap_or(0);
    let n = nx.saturating_mul(ny);
    let mut low = vec![f64::INFINITY; n];
    let mut pick: Vec<i64> = vec![-1; n];
    for (i, p) in points.iter().enumerate() {
        let ix = crate::js::usize_of(((p.x - min_x) / cell).floor().max(0.0)).unwrap_or(0);
        let iy = crate::js::usize_of(((p.y - min_y) / cell).floor().max(0.0)).unwrap_or(0);
        if let Some(c) = iy.checked_mul(nx).and_then(|v| v.checked_add(ix))
            && c < n
            && let Some(lowc) = low.get_mut(c)
            && p.z < *lowc
        {
            *lowc = p.z;
            if let Some(pk) = pick.get_mut(c) {
                *pk = i64::try_from(i).unwrap_or(-1);
            }
        }
    }
    let mut has = vec![false; n];
    for c in 0..n {
        if pick.get(c).copied().unwrap_or(-1) >= 0 {
            if let Some(h) = has.get_mut(c) {
                *h = true;
            }
            counts.cells += 1;
        }
    }
    // stray low points: well under the middle of the 8 neighbours that have points
    let mut stray = vec![false; n];
    let mut nb: Vec<f64> = Vec::new();
    let nx_i = i64::try_from(nx).unwrap_or(0);
    let ny_i = i64::try_from(ny).unwrap_or(0);
    for j in 0..ny {
        for i in 0..nx {
            let c = j * nx + i;
            if !has.get(c).copied().unwrap_or(false) {
                continue;
            }
            nb.clear();
            for dj in -1i64..=1 {
                for di in -1i64..=1 {
                    if di == 0 && dj == 0 {
                        continue;
                    }
                    let (Ok(ii), Ok(jj)) = (i64::try_from(i), i64::try_from(j)) else { continue };
                    let a = ii + di;
                    let b = jj + dj;
                    if a >= 0 && a < nx_i && b >= 0 && b < ny_i {
                        let (Ok(au), Ok(bu)) = (usize::try_from(a), usize::try_from(b)) else { continue };
                        if let Some(idx) = bu.checked_mul(nx).and_then(|v| v.checked_add(au))
                            && has.get(idx).copied().unwrap_or(false)
                            && let Some(&lv) = low.get(idx)
                        {
                            nb.push(lv);
                        }
                    }
                }
            }
            if nb.len() >= 4 {
                nb.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
                let med = (nb.get((nb.len() - 1) >> 1).copied().unwrap_or(0.0) + nb.get(nb.len() >> 1).copied().unwrap_or(0.0)) / 2.0;
                if med - low.get(c).copied().unwrap_or(0.0) > low_noise
                    && let Some(st) = stray.get_mut(c)
                {
                    *st = true;
                }
            }
        }
    }
    // work surface: strays and empty cells take the nearest real cell's value (breadth-first over 4-neighbours)
    let mut z = vec![0.0; n];
    let mut seen = vec![false; n];
    let mut queue: Vec<usize> = Vec::new();
    for c in 0..n {
        if has.get(c).copied().unwrap_or(false)
            && !stray.get(c).copied().unwrap_or(false)
            && let (Some(zv), Some(lv), Some(se)) = (z.get_mut(c), low.get(c), seen.get_mut(c))
        {
            *zv = *lv;
            *se = true;
            queue.push(c);
        }
    }
    if queue.is_empty() {
        return Ok(GroundClassify { ground: Vec::new(), counts, windows: Vec::new(), settings });
    }
    let mut qh = 0usize;
    while qh < queue.len() {
        let Some(&c) = queue.get(qh) else { break };
        qh += 1;
        let i = c % nx;
        let j = c / nx;
        let Some(&zc) = z.get(c) else { continue };
        for (cond, nc) in [(i > 0, c.wrapping_sub(1)), (i + 1 < nx, c + 1), (j > 0, c.wrapping_sub(nx)), (j + 1 < ny, c + nx)] {
            if cond && nc < n && !seen.get(nc).copied().unwrap_or(true) {
                if let (Some(se), Some(zz)) = (seen.get_mut(nc), z.get_mut(nc)) {
                    *se = true;
                    *zz = zc;
                }
                queue.push(nc);
            }
        }
    }
    let mut object = vec![false; n];
    let mut cur = z;
    let mut prev_w = 1usize;
    let mut windows: Vec<usize> = Vec::new();
    let mut k = 1i64;
    loop {
        let w_f = crate::js::pow(2.0, k as f64) + 1.0;
        let w = crate::js::usize_of(w_f).unwrap_or(usize::MAX);
        windows.push(w);
        let r = (w - 1) >> 1;
        let opened = open(&cur, nx, ny, r);
        let dh = h_max.min(slope * (w as f64 - prev_w as f64) * cell + h0);
        for c in 0..n {
            let cur_c = cur.get(c).copied().unwrap_or(f64::NAN);
            let op = opened.get(c).copied().unwrap_or(f64::NAN);
            if has.get(c).copied().unwrap_or(false)
                && !stray.get(c).copied().unwrap_or(false)
                && cur_c - op > dh
                && let Some(o) = object.get_mut(c)
            {
                *o = true;
            }
        }
        cur = opened;
        prev_w = w;
        if w as f64 * cell >= max_object || w > nx.max(ny) || k > 60 {
            break;
        }
        k += 1;
    }
    let mut ground: Vec<P3> = Vec::new();
    for c in 0..n {
        if !has.get(c).copied().unwrap_or(false) {
            continue;
        }
        if stray.get(c).copied().unwrap_or(false) {
            counts.low_noise += 1;
            continue;
        }
        if object.get(c).copied().unwrap_or(false) {
            counts.objects += 1;
            continue;
        }
        if let Ok(pi) = usize::try_from(pick.get(c).copied().unwrap_or(-1))
            && let Some(p) = points.get(pi)
        {
            ground.push(*p);
        }
    }
    counts.ground = ground.len();
    counts.filled = n - counts.cells;
    Ok(GroundClassify { ground, counts, windows, settings })
}

#[allow(dead_code)]
fn _unused(v: Option<&Value>) -> usize {
    arr(v).len()
}
