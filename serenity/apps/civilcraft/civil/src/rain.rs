//! rain.js: "Make it rain" — 2D overland flow on the graded ground. This part is the grid (from a surface or a ready
//! grid), painting blocks / roughness / losses, the Priority-Flood depressions (Barnes, Lehman and Mulla 2014) and the
//! design-storm helpers (rain at a time, the hyetograph depth, the alternating-block storm from an IDF curve).
//! Everything inside is SI (metres, seconds); a DEM keeps `cellM` (metres) and `unit` (project length per metre).

use crate::js::{max, min, round};
use serde_json::{Map, Value, json};

/// `G`: gravity (m/s²).
pub const G: f64 = 9.80665;
const FT: f64 = 0.3048;

/// The grid of a DEM (`demFromGrid` / `demFromSurface`): the elevations in metres (NaN = no ground), the block mask,
/// the optional roughness and loss arrays, the cell and the project-unit frame.
#[derive(Clone, Debug)]
pub struct Dem {
    pub nx: usize,
    pub ny: usize,
    pub cell: f64,
    pub cell_m: f64,
    pub unit: f64,
    pub x0: f64,
    pub y0: f64,
    pub z: Vec<f64>,
    pub block: Vec<u8>,
    pub n: Option<Vec<f64>>,
    pub loss: Option<Vec<f64>>,
}

impl Dem {
    /// `demFromGrid(z, nx, ny, cellM, { x0, y0, unit })`: a ready grid.
    pub fn from_grid(z: Vec<f64>, nx: usize, ny: usize, cell_m: f64, x0: f64, y0: f64, unit: f64) -> Dem {
        Dem { nx, ny, cell: cell_m * unit, cell_m, unit, x0, y0, z, block: vec![0; nx.saturating_mul(ny)], n: None, loss: None }
    }
}

fn val_or_null(x: f64) -> Value {
    if x.is_finite() { json!(x) } else { Value::Null }
}

/// The DEM as JSON (the typed arrays as arrays; NaN / Infinity as null).
pub fn dem_json(d: &Dem) -> Value {
    json!({
        "nx": d.nx,
        "ny": d.ny,
        "cell": d.cell,
        "cellM": d.cell_m,
        "unit": d.unit,
        "x0": d.x0,
        "y0": d.y0,
        "z": d.z.iter().map(|x| val_or_null(*x)).collect::<Vec<Value>>(),
        "block": d.block.iter().map(|x| json!(x)).collect::<Vec<Value>>(),
        "n": match &d.n { Some(a) => Value::Array(a.iter().map(|x| val_or_null(*x)).collect()), None => Value::Null },
        "loss": match &d.loss { Some(a) => Value::Array(a.iter().map(|x| val_or_null(*x)).collect()), None => Value::Null }
    })
}

/// `demFromGrid(z, nx, ny, cellM, opts)` with optional `{ x0, y0, unit }`.
pub fn dem_from_grid(z: Vec<f64>, nx: usize, ny: usize, cell_m: f64, x0: f64, y0: f64, unit: f64) -> Dem {
    Dem::from_grid(z, nx, ny, cell_m, x0, y0, unit)
}

/// `demFromSurface(surface, { cell, units, bounds, maxCells, mask })`: the DEM sampled at the cell centres over the
/// surface's bounds (or the given bounds); null without a surface or a zero-area box; the cell coarsened by 1.25 while
/// the cell count exceeds `max_cells` (default 4e6).
pub fn dem_from_surface(
    surface: Option<&crate::tin::Surface>,
    cell: Option<f64>,
    units: &str,
    bounds: Option<(f64, f64, f64, f64)>,
    max_cells: f64,
    mask: Option<&dyn Fn(f64, f64) -> bool>,
) -> Option<Dem> {
    let surface = surface?;
    let (min_x, min_y, max_x, max_y) = match bounds {
        Some(b) => b,
        None => {
            let b = surface.stats().bounds;
            (b.min_x, b.min_y, b.max_x, b.max_y)
        }
    };
    let w = max_x - min_x;
    let h = max_y - min_y;
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    let mut c = match cell {
        Some(x) if x > 0.0 => x,
        _ => (w * h / 40000.0).sqrt(),
    };
    while (w / c) * (h / c) > max_cells {
        c *= 1.25;
    }
    let unit = if units == "m" { 1.0 } else { 1.0 / FT };
    let f = if units == "m" { 1.0 } else { FT };
    let nx = max(1.0, round(w / c)) as usize;
    let ny = max(1.0, round(h / c)) as usize;
    let c = max(w / (nx as f64), h / (ny as f64));
    let mut z = vec![0.0f64; nx.saturating_mul(ny)];
    for j in 0..ny {
        for i in 0..nx {
            let x = min_x + (i as f64 + 0.5) * c;
            let y = min_y + (j as f64 + 0.5) * c;
            let v = surface.z_at(x, y);
            z[j * nx + i] = match v {
                Some(v) if v.is_finite() => v * f,
                _ => f64::NAN,
            };
        }
    }
    let mut dem =
        Dem { nx, ny, cell: c, cell_m: c * f, unit, x0: min_x, y0: min_y, z, block: vec![0; nx.saturating_mul(ny)], n: None, loss: None };
    if let Some(mask) = mask {
        let c = dem.cell;
        for k in 0..dem.z.len() {
            let x = dem.x0 + ((k % dem.nx) as f64 + 0.5) * c;
            let y = dem.y0 + ((k / dem.nx) as f64 + 0.5) * c;
            if !mask(x, y) {
                dem.z[k] = f64::NAN;
            }
        }
    }
    Some(dem)
}

/// `pointInPolygon(x, y, pts)` from geom2d.js: even-odd ray cast over `[{x, y}]` (the ring is closed by itself).
fn point_in_polygon(x: f64, y: f64, pts: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let n = pts.len();
    let mut j = n.saturating_sub(1);
    for i in 0..n {
        let p = pts[i];
        let q = pts[j];
        if (p.1 > y) != (q.1 > y) && x < ((q.0 - p.0) * (y - p.1)) / (q.1 - p.1) + p.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// `paint(dem, polys, field, value)`: set the cells whose centres lie inside any polygon (`polys` a polygon or an
/// array of polygons); `field` is `block` / `n` / `loss`. Returns the cells set.
pub fn paint(dem: &mut Dem, polys: &Value, field: &str, value: f64) -> usize {
    if !matches!(field, "block" | "n" | "loss") {
        return 0;
    }
    let n_cells = dem.nx.saturating_mul(dem.ny);
    if field == "n" && dem.n.is_none() {
        dem.n = Some(vec![f64::NAN; n_cells]);
    }
    if field == "loss" && dem.loss.is_none() {
        dem.loss = Some(vec![f64::NAN; n_cells]);
    }
    let single = !polys.as_array().and_then(|a| a.first()).is_some_and(|f| f.is_array());
    let list: Vec<&Value> = if single { vec![polys] } else { polys.as_array().map(|a| a.iter().collect()).unwrap_or_default() };
    let mut count = 0usize;
    for poly in list {
        let Some(arr) = poly.as_array() else { continue };
        if arr.len() < 3 {
            continue;
        }
        let pts: Vec<(f64, f64)> = arr
            .iter()
            .map(|p| (p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN)))
            .collect();
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &pts {
            x0 = min(x0, p.0);
            y0 = min(y0, p.1);
            x1 = max(x1, p.0);
            y1 = max(y1, p.1);
        }
        let i0 = max(0.0, ((x0 - dem.x0) / dem.cell).floor());
        let i1 = min((dem.nx as f64) - 1.0, ((x1 - dem.x0) / dem.cell).ceil());
        let j0 = max(0.0, ((y0 - dem.y0) / dem.cell).floor());
        let j1 = min((dem.ny as f64) - 1.0, ((y1 - dem.y0) / dem.cell).ceil());
        if !(i0 <= i1 && j0 <= j1) {
            continue;
        }
        for j in (j0 as usize)..=(j1 as usize) {
            for i in (i0 as usize)..=(i1 as usize) {
                if !point_in_polygon(dem.x0 + (i as f64 + 0.5) * dem.cell, dem.y0 + (j as f64 + 0.5) * dem.cell, &pts) {
                    continue;
                }
                let k = j * dem.nx + i;
                if field == "block" {
                    dem.block[k] = if value != 0.0 && !value.is_nan() { 1 } else { 0 };
                } else if field == "n" {
                    if let Some(nv) = dem.n.as_mut() {
                        nv[k] = value;
                    }
                } else if let Some(lv) = dem.loss.as_mut() {
                    lv[k] = value;
                }
                count += 1;
            }
        }
    }
    count
}

/// `cellAt(dem, x, y)`: the cell index at a point, or -1 outside.
pub fn cell_at(dem: &Dem, x: f64, y: f64) -> i64 {
    let i = ((x - dem.x0) / dem.cell).floor();
    let j = ((y - dem.y0) / dem.cell).floor();
    if i >= 0.0 && j >= 0.0 && i < dem.nx as f64 && j < dem.ny as f64 { (j as usize * dem.nx + i as usize) as i64 } else { -1 }
}

/// The default `minDepth` of `findDepressions`: 5 mm.
pub const DEFAULT_MIN_DEPTH: f64 = 0.005;

/// A depression found by `findDepressions`: its cell count, plan area, volume (m³), the deepest water, its sill
/// elevation, the lowest cell's centre and the lowest ground elevation.
#[derive(Clone, Debug)]
pub struct Pond {
    pub id: usize,
    pub cells: usize,
    pub area: f64,
    pub volume: f64,
    pub max_depth: f64,
    pub sill: f64,
    pub x: f64,
    pub y: f64,
    pub low: f64,
}

/// `findDepressions(dem, { minDepth })`: the Priority-Flood fill and the ponds it holds — `filled` (the filled
/// surface), `label` (the pond id of each pond cell, -1 elsewhere) and `ponds`.
pub struct Depressions {
    pub filled: Vec<f64>,
    pub label: Vec<i32>,
    pub ponds: Vec<Pond>,
}

/// The depressions as JSON (`filled` / `label` / `ponds`, the non-finite filled values as null).
pub fn depressions_json(d: &Depressions) -> Value {
    let ponds: Vec<Value> = d
        .ponds
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "cells": p.cells,
                "area": p.area,
                "volume": p.volume,
                "maxDepth": p.max_depth,
                "sill": val_or_null(p.sill),
                "x": p.x,
                "y": p.y,
                "low": val_or_null(p.low)
            })
        })
        .collect();
    json!({
        "filled": d.filled.iter().map(|x| val_or_null(*x)).collect::<Vec<Value>>(),
        "label": d.label.iter().map(|x| json!(x)).collect::<Vec<Value>>(),
        "ponds": ponds
    })
}

struct Heap {
    k: Vec<f64>,
    v: Vec<usize>,
}

impl Heap {
    fn new() -> Heap {
        Heap { k: Vec::new(), v: Vec::new() }
    }
    fn size(&self) -> usize {
        self.k.len()
    }
    fn push(&mut self, key: f64, val: usize) {
        let mut i = self.k.len();
        self.k.push(key);
        self.v.push(val);
        while i > 0 {
            let p = (i - 1) >> 1;
            if self.k[p] <= key {
                break;
            }
            self.k[i] = self.k[p];
            self.v[i] = self.v[p];
            i = p;
        }
        self.k[i] = key;
        self.v[i] = val;
    }
    fn pop(&mut self) -> usize {
        let rv = self.v[0];
        let lk = self.k.pop().unwrap_or(f64::NAN);
        let lv = self.v.pop().unwrap_or(0);
        let n = self.k.len();
        if n > 0 {
            let mut i = 0usize;
            loop {
                let mut c = 2 * i + 1;
                if c >= n {
                    break;
                }
                if c + 1 < n && self.k[c + 1] < self.k[c] {
                    c += 1;
                }
                if self.k[c] >= lk {
                    break;
                }
                self.k[i] = self.k[c];
                self.v[i] = self.v[c];
                i = c;
            }
            self.k[i] = lk;
            self.v[i] = lv;
        }
        rv
    }
}

/// `findDepressions(dem, { minDepth = 0.005 })`: the Priority-Flood fill (the map edge and cells next to no ground
/// are outlets; walls are not usable) and the ponds — each connected run of cells whose fill depth exceeds minDepth,
/// with its area, volume, deepest water, sill and lowest cell.
pub fn find_depressions(dem: &Dem, min_depth: Option<f64>) -> Depressions {
    let min_depth = min_depth.unwrap_or(DEFAULT_MIN_DEPTH);
    let (nx, ny) = (dem.nx, dem.ny);
    let n = nx.saturating_mul(ny);
    let z = &dem.z;
    let block = &dem.block;
    let mut filled = vec![f64::INFINITY; n];
    let mut done = vec![false; n];
    let mut heap = Heap::new();
    let usable = |k: usize| -> bool { !z.get(k).copied().unwrap_or(f64::NAN).is_nan() && block.get(k).copied().unwrap_or(1) == 0 };
    let nb: [(i64, i64); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    for j in 0..ny {
        for i in 0..nx {
            let k = j * nx + i;
            if !usable(k) {
                continue;
            }
            let mut edge = i == 0 || j == 0 || i + 1 == nx || j + 1 == ny;
            if !edge {
                for (di, dj) in nb {
                    let m = (k as i64) + dj * (nx as i64) + di;
                    if m >= 0 && (m as usize) < n && z[m as usize].is_nan() {
                        edge = true;
                        break;
                    }
                }
            }
            if edge {
                filled[k] = z[k];
                done[k] = true;
                heap.push(z[k], k);
            }
        }
    }
    while heap.size() > 0 {
        let k = heap.pop();
        let i = (k % nx) as i64;
        let j = (k / nx) as i64;
        for (di, dj) in nb {
            let a = i + di;
            let b = j + dj;
            if a < 0 || b < 0 || a >= nx as i64 || b >= ny as i64 {
                continue;
            }
            let m = (b as usize) * nx + a as usize;
            if done[m] || !usable(m) {
                continue;
            }
            done[m] = true;
            filled[m] = max(z[m], filled[k]);
            heap.push(filled[m], m);
        }
    }
    let mut label = vec![-1i32; n];
    let mut ponds: Vec<Pond> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for k in 0..n {
        if label[k] >= 0 || !done[k] || filled[k] - z[k] <= min_depth {
            continue;
        }
        let id = ponds.len();
        let mut p = Pond { id, cells: 0, area: 0.0, volume: 0.0, max_depth: 0.0, sill: f64::NEG_INFINITY, x: 0.0, y: 0.0, low: z[k] };
        stack.push(k);
        label[k] = id as i32;
        while let Some(q) = stack.pop() {
            let i = (q % nx) as i64;
            let j = (q / nx) as i64;
            let d = filled[q] - z[q];
            p.cells += 1;
            p.volume += d;
            if d > p.max_depth {
                p.max_depth = d;
            }
            if filled[q] > p.sill {
                p.sill = filled[q];
            }
            if z[q] < p.low {
                p.low = z[q];
                p.x = dem.x0 + (i as f64 + 0.5) * dem.cell;
                p.y = dem.y0 + (j as f64 + 0.5) * dem.cell;
            }
            for (di, dj) in nb {
                let a = i + di;
                let b = j + dj;
                if a < 0 || b < 0 || a >= nx as i64 || b >= ny as i64 {
                    continue;
                }
                let m = (b as usize) * nx + a as usize;
                if label[m] >= 0 || !done[m] || filled[m] - z[m] <= min_depth {
                    continue;
                }
                label[m] = id as i32;
                stack.push(m);
            }
        }
        p.area = (p.cells as f64) * dem.cell_m * dem.cell_m;
        p.volume *= dem.cell_m * dem.cell_m;
        ponds.push(p);
    }
    Depressions { filled, label, ponds }
}

/// `rainAt(rain, tMin)`: the rainfall intensity (mm/h) at a time in minutes — a number, or the last `{ t, i }` whose
/// `t` is not after the time; 0 when no block has started.
pub fn rain_at(rain: &Value, t_min: f64) -> f64 {
    match rain {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Array(rows) => {
            let mut v = 0.0;
            for r in rows {
                let t = r.get("t").and_then(Value::as_f64).unwrap_or(f64::NAN);
                if t <= t_min {
                    v = r.get("i").and_then(Value::as_f64).unwrap_or(f64::NAN);
                } else {
                    break;
                }
            }
            v
        }
        _ => 0.0,
    }
}

/// `hyetoDepth(rain, duration)`: the rain's depth (mm) over its duration.
pub fn hyeto_depth(rain: &Value, duration: f64) -> f64 {
    match rain {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN) * duration / 60.0,
        Value::Array(rows) => {
            let mut mm = 0.0;
            for (k, r) in rows.iter().enumerate() {
                let a = r.get("t").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let b = if k + 1 < rows.len() {
                    min(rows[k + 1].get("t").and_then(Value::as_f64).unwrap_or(f64::NAN), duration)
                } else {
                    duration
                };
                if b > a {
                    mm += r.get("i").and_then(Value::as_f64).unwrap_or(f64::NAN) * (b - a) / 60.0;
                }
            }
            mm
        }
        _ => 0.0,
    }
}

/// `alternatingBlock(idf, duration, step = 5)`: the design storm from an IDF curve `idf(minutes) -> mm/h` — the
/// biggest block in the middle, the next to its right, then left, and so on; `[{ t, i }]` (minutes, mm/h).
pub fn alternating_block(idf: &dyn Fn(f64) -> f64, duration: f64, step: f64) -> Value {
    let n = max(1.0, round(duration / step)) as usize;
    let mut depths: Vec<f64> = Vec::with_capacity(n);
    let mut prev = 0.0;
    for k in 1..=n {
        let d = idf(k as f64 * step) * (k as f64 * step) / 60.0;
        depths.push(d - prev);
        prev = d;
    }
    let mut out = vec![0.0f64; n];
    let mut lo: i64 = ((n as i64) - 1) / 2;
    let mut hi: i64 = lo + 1;
    let mut right = true;
    out[lo as usize] = depths[0];
    lo -= 1;
    for k in 1..n {
        if right && (hi as usize) < n {
            out[hi as usize] = depths[k];
            hi += 1;
        } else if lo >= 0 {
            out[lo as usize] = depths[k];
            lo -= 1;
        } else {
            out[hi as usize] = depths[k];
            hi += 1;
        }
        right = !right;
    }
    Value::Array(
        out.iter()
            .enumerate()
            .map(|(k, d)| {
                let mut m = Map::new();
                m.insert("t".into(), json!(k as f64 * step));
                m.insert("i".into(), json!((d * 60.0) / step));
                Value::Object(m)
            })
            .collect(),
    )
}
