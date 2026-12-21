//! rain.js: "Make it rain" — 2D overland flow on the graded ground. This part is the grid (from a surface or a ready
//! grid), painting blocks / roughness / losses, the Priority-Flood depressions (Barnes, Lehman and Mulla 2014) and the
//! design-storm helpers (rain at a time, the hyetograph depth, the alternating-block storm from an IDF curve).
//! Everything inside is SI (metres, seconds); a DEM keeps `cellM` (metres) and `unit` (project length per metre).

use crate::js::{hypot, max, min, pow, round, truthy};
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

/// The simulation options (`rain.js` `new RainSim(dem, opts)`).
#[derive(Clone, Debug)]
struct Opts {
    rain: Value,
    duration: f64,
    t_end: f64,
    n: f64,
    loss_rate: f64,
    abstraction: f64,
    edge: String,
    edge_slope: f64,
    alpha: f64,
    dt_max: f64,
    hmin: f64,
    min_pond: f64,
    sides: Value,
    frames: f64,
    frame_bytes: f64,
    rec: f64,
}

fn opt_f(opts: &Value, key: &str, d: f64) -> f64 {
    opts.get(key).filter(|v| !v.is_null()).and_then(Value::as_f64).unwrap_or(d)
}

#[derive(Clone, Debug)]
struct Drain {
    name: String,
    cell: usize,
    cap: f64,
    taken: f64,
    offered: f64,
}

#[derive(Clone, Debug)]
struct Gauge {
    name: String,
    cell: usize,
    t: Vec<f64>,
    depth: Vec<f64>,
}

#[derive(Clone, Debug)]
struct SimPond {
    id: usize,
    cells: usize,
    area: f64,
    volume: f64,
    max_depth: f64,
    sill: f64,
    x: f64,
    y: f64,
    peak_volume: f64,
    end_volume: f64,
    overtopped: bool,
    overtop_at: f64,
    spilled: f64,
    cell_list: Vec<usize>,
}

/// `new RainSim(dem, opts)`: the 2D overland flow simulation on the DEM — the local inertial face flows (Bates,
/// Horritt and Fewtrell 2010), the rain and losses (depression storage then the infiltration rate), the drains, the
/// edge / rim outflow, the hydrograph, the gauges, the frames and the ponds.
pub struct RainSim {
    dem: Dem,
    o: Opts,
    t: f64,
    steps: usize,
    h: Vec<f64>,
    qx: Vec<f64>,
    qy: Vec<f64>,
    n_cell: Option<Vec<f64>>,
    loss_cell: Option<Vec<f64>>,
    abs_left: Vec<f64>,
    max_depth: Vec<f32>,
    max_speed: Vec<f32>,
    first_wet: Vec<f32>,
    area: f64,
    vol_rain: f64,
    vol_loss: f64,
    vol_out: f64,
    vol_drained: f64,
    hydro: Vec<Value>,
    frames: Vec<Value>,
    hmax: f64,
    live: Vec<usize>,
    active_cells: usize,
    frame_every: f64,
    next_frame: f64,
    rec_every: f64,
    next_rec: f64,
    drains: Vec<Drain>,
    gauges: Vec<Gauge>,
    problems: Vec<Value>,
    ponds: Vec<SimPond>,
    pond_of: Vec<i32>,
    rims: Vec<(u8, usize, i32, i32)>,
    pond_vol: Vec<f64>,
    spill_out: Vec<f64>,
    done: bool,
    tmp_add: Vec<f64>,
    has_holes: Option<bool>,
    filled: Option<Vec<f64>>,
    negative_seen: bool,
}

impl RainSim {
    /// The constructor: the options' defaults, the live cells, the drain and gauge cells, the depressions and rims.
    pub fn new(dem: Dem, opts: &Value) -> RainSim {
        let nx = dem.nx;
        let ny = dem.ny;
        let n = nx.saturating_mul(ny);
        let duration = opt_f(opts, "duration", 60.0);
        let o = Opts {
            rain: opts.get("rain").filter(|v| !v.is_null()).cloned().unwrap_or(json!(50)),
            duration,
            t_end: opt_f(opts, "tEnd", duration + 30.0),
            n: opt_f(opts, "n", 0.035),
            loss_rate: opt_f(opts, "lossRate", 0.0),
            abstraction: opt_f(opts, "abstraction", 0.0),
            edge: match opts.get("edge").and_then(Value::as_str) {
                Some(s) => s.to_string(),
                None => "open".to_string(),
            },
            edge_slope: opt_f(opts, "edgeSlope", 0.001),
            alpha: opt_f(opts, "alpha", 0.7),
            dt_max: opt_f(opts, "dtMax", 5.0),
            hmin: opt_f(opts, "hmin", 1e-5),
            min_pond: opt_f(opts, "minPond", 0.005),
            sides: opts.get("sides").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| json!({})),
            frames: opt_f(opts, "frames", 60.0),
            frame_bytes: opt_f(opts, "frameBytes", 96e6),
            rec: opt_f(opts, "rec", 0.0),
        };
        let live: Vec<usize> = (0..n)
            .filter(|&k| !dem.z.get(k).copied().unwrap_or(f64::NAN).is_nan() && dem.block.get(k).copied().unwrap_or(1) == 0)
            .collect();
        let active_cells = live.len();
        let t_end_s = o.t_end * 60.0;
        let n_f = max(2.0, min(o.frames, (o.frame_bytes / max(1.0, (n as f64) * 4.0)).floor()));
        let frame_every = t_end_s / n_f;
        let rec_every = if o.rec > 0.0 { o.rec } else { max(1.0, t_end_s / 400.0) };
        let mut drains: Vec<Drain> = Vec::new();
        if let Some(arr) = opts.get("drains").and_then(Value::as_array) {
            for (k, d) in arr.iter().enumerate() {
                let name = match d.get("name").filter(|v| truthy(Some(v))) {
                    Some(v) => crate::js::to_js_string(v),
                    None => format!("D{}", k + 1),
                };
                let x = d.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let y = d.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let cell = cell_at(&dem, x, y);
                let cap_raw = match d.get("cap") {
                    Some(v) if truthy(Some(v)) => v.as_f64().unwrap_or(f64::NAN),
                    _ => 0.0,
                };
                let cap = max(0.0, cap_raw) / 1000.0;
                if cell >= 0 {
                    let ci = cell as usize;
                    if ci < n && !dem.z[ci].is_nan() {
                        drains.push(Drain { name, cell: ci, cap, taken: 0.0, offered: 0.0 });
                    }
                }
            }
        }
        let mut gauges: Vec<Gauge> = Vec::new();
        if let Some(arr) = opts.get("gauges").and_then(Value::as_array) {
            for (k, g) in arr.iter().enumerate() {
                let name = match g.get("name").filter(|v| truthy(Some(v))) {
                    Some(v) => crate::js::to_js_string(v),
                    None => format!("G{}", k + 1),
                };
                let x = g.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let y = g.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let cell = cell_at(&dem, x, y);
                if cell >= 0 && (cell as usize) < n {
                    gauges.push(Gauge { name, cell: cell as usize, t: Vec::new(), depth: Vec::new() });
                }
            }
        }
        let dep = find_depressions(&dem, Some(o.min_pond));
        let mut ponds: Vec<SimPond> = dep
            .ponds
            .iter()
            .map(|p| SimPond {
                id: p.id,
                cells: p.cells,
                area: p.area,
                volume: p.volume,
                max_depth: p.max_depth,
                sill: p.sill,
                x: p.x,
                y: p.y,
                peak_volume: 0.0,
                end_volume: 0.0,
                overtopped: false,
                overtop_at: -1.0,
                spilled: 0.0,
                cell_list: Vec::new(),
            })
            .collect();
        for k in 0..n {
            let l = dep.label.get(k).copied().unwrap_or(-1);
            if l >= 0 {
                if let Some(p) = ponds.get_mut(l as usize) {
                    p.cell_list.push(k);
                }
            }
        }
        let pond_of = dep.label.clone();
        let mut rims: Vec<(u8, usize, i32, i32)> = Vec::new();
        if !ponds.is_empty() {
            for j in 0..ny {
                for i in 1..nx {
                    let a = pond_of[j * nx + i - 1];
                    let b = pond_of[j * nx + i];
                    if a != b {
                        rims.push((0, j * (nx + 1) + i, a, b));
                    }
                }
            }
            for j in 1..ny {
                for i in 0..nx {
                    let a = pond_of[(j - 1) * nx + i];
                    let b = pond_of[j * nx + i];
                    if a != b {
                        rims.push((1, j * nx + i, a, b));
                    }
                }
            }
        }
        let n_ponds = ponds.len();
        let tmp_add = vec![0.0; n];
        let abs_left = vec![o.abstraction / 1000.0; n];
        let n_cell = dem.n.clone();
        let loss_cell = dem.loss.clone();
        let area_cell = dem.cell_m * dem.cell_m;
        RainSim {
            dem,
            o,
            t: 0.0,
            steps: 0,
            h: vec![0.0; n],
            qx: vec![0.0; (nx + 1) * ny],
            qy: vec![0.0; nx * (ny + 1)],
            n_cell,
            loss_cell,
            abs_left,
            max_depth: vec![0.0f32; n],
            max_speed: vec![0.0f32; n],
            first_wet: vec![-1.0f32; n],
            area: area_cell,
            vol_rain: 0.0,
            vol_loss: 0.0,
            vol_out: 0.0,
            vol_drained: 0.0,
            hydro: Vec::new(),
            frames: Vec::new(),
            hmax: 0.01,
            live,
            active_cells,
            frame_every,
            next_frame: 0.0,
            rec_every,
            next_rec: 0.0,
            drains,
            gauges,
            problems: Vec::new(),
            ponds,
            pond_of,
            rims,
            pond_vol: vec![0.0; n_ponds],
            spill_out: vec![0.0; n_ponds],
            done: false,
            tmp_add,
            has_holes: None,
            filled: None,
            negative_seen: false,
        }
    }

    /// `intensity(t)`: the rain rate (m/s) at time t seconds; 0 after the storm's duration.
    fn intensity(&self, t: f64) -> f64 {
        if t >= self.o.duration * 60.0 { 0.0 } else { rain_at(&self.o.rain, t / 60.0) / 3.6e6 }
    }

    fn open_at(&self, side: &str) -> bool {
        match self.o.sides.get(side) {
            None => self.o.edge == "open",
            Some(v) => truthy(Some(v)),
        }
    }

    fn n_of(&self, k: usize) -> f64 {
        match self.n_cell.as_ref().and_then(|v| v.get(k)).copied() {
            Some(v) if !v.is_nan() => v,
            _ => self.o.n,
        }
    }

    /// `step()`: one time step of the local inertial scheme.
    pub fn step(&mut self) {
        let nx = self.dem.nx;
        let ny = self.dem.ny;
        let dx = self.dem.cell_m;
        let edge_open = self.o.edge == "open";
        let mut dt = min(self.o.dt_max, (self.o.alpha * dx) / (G * max(self.hmax, 0.01)).sqrt());
        let t_end_s = self.o.t_end * 60.0;
        if self.t + dt > t_end_s {
            dt = t_end_s - self.t;
        }
        if dt <= 0.0 {
            self.done = true;
            return;
        }
        let hmin = self.o.hmin;
        let n_links = nx.saturating_mul(ny);
        let wet = |z: &Vec<f64>, block: &Vec<u8>, k: i64| -> bool {
            k >= 0 && (k as usize) < z.len() && !z[k as usize].is_nan() && block[k as usize] == 0
        };
        // ---- face flows: x faces (between cell i-1 and i of row j)
        for j in 0..ny {
            for i in 0..=nx {
                let f = j * (nx + 1) + i;
                let a: i64 = if i > 0 { (j * nx + i - 1) as i64 } else { -1 };
                let b: i64 = if i < nx { (j * nx + i) as i64 } else { -1 };
                let aw = wet(&self.dem.z, &self.dem.block, a);
                let bw = wet(&self.dem.z, &self.dem.block, b);
                if aw && bw {
                    let (ai, bi) = (a as usize, b as usize);
                    let ea = self.dem.z[ai] + self.h[ai];
                    let eb = self.dem.z[bi] + self.h[bi];
                    let hf = max(ea, eb) - max(self.dem.z[ai], self.dem.z[bi]);
                    if hf <= hmin {
                        self.qx[f] = 0.0;
                        continue;
                    }
                    let n = (self.n_of(ai) + self.n_of(bi)) / 2.0;
                    let q0 = self.qx[f];
                    let mut q = (q0 - G * hf * dt * ((eb - ea) / dx)) / (1.0 + (G * dt * n * n * q0.abs()) / pow(hf, 7.0 / 3.0));
                    let lim = hf * (G * hf).sqrt();
                    if q > lim {
                        q = lim;
                    } else if q < -lim {
                        q = -lim;
                    }
                    self.qx[f] = q;
                } else if aw != bw {
                    let c = if aw { a } else { b } as usize;
                    let w = if aw { b } else { a };
                    let open = if w < 0 { self.open_at(if i == 0 { "w" } else { "e" }) } else { edge_open };
                    if !open || (w >= 0 && self.dem.block[w as usize] != 0) || self.h[c] <= hmin {
                        self.qx[f] = 0.0;
                        continue;
                    }
                    let inner: i64 = if aw {
                        if i >= 2 { (j * nx + i - 2) as i64 } else { -1 }
                    } else if i + 1 < nx {
                        (j * nx + i + 1) as i64
                    } else {
                        -1
                    };
                    let mut s = self.o.edge_slope;
                    if inner >= 0 && wet(&self.dem.z, &self.dem.block, inner) {
                        s = max(s, (self.dem.z[c] - self.dem.z[inner as usize]) / dx);
                    }
                    let q = pow(self.h[c], 5.0 / 3.0) * s.sqrt() / self.n_of(c);
                    let lim = self.h[c] * (G * self.h[c]).sqrt();
                    self.qx[f] = (if aw { 1.0 } else { -1.0 }) * min(q, lim);
                } else {
                    self.qx[f] = 0.0;
                }
            }
        }
        for j in 0..=ny {
            for i in 0..nx {
                let f = j * nx + i;
                let a: i64 = if j > 0 { ((j - 1) * nx + i) as i64 } else { -1 };
                let b: i64 = if j < ny { (j * nx + i) as i64 } else { -1 };
                let aw = wet(&self.dem.z, &self.dem.block, a);
                let bw = wet(&self.dem.z, &self.dem.block, b);
                if aw && bw {
                    let (ai, bi) = (a as usize, b as usize);
                    let ea = self.dem.z[ai] + self.h[ai];
                    let eb = self.dem.z[bi] + self.h[bi];
                    let hf = max(ea, eb) - max(self.dem.z[ai], self.dem.z[bi]);
                    if hf <= hmin {
                        self.qy[f] = 0.0;
                        continue;
                    }
                    let n = (self.n_of(ai) + self.n_of(bi)) / 2.0;
                    let q0 = self.qy[f];
                    let mut q = (q0 - G * hf * dt * ((eb - ea) / dx)) / (1.0 + (G * dt * n * n * q0.abs()) / pow(hf, 7.0 / 3.0));
                    let lim = hf * (G * hf).sqrt();
                    if q > lim {
                        q = lim;
                    } else if q < -lim {
                        q = -lim;
                    }
                    self.qy[f] = q;
                } else if aw != bw {
                    let c = if aw { a } else { b } as usize;
                    let w = if aw { b } else { a };
                    let open = if w < 0 { self.open_at(if j == 0 { "s" } else { "n" }) } else { edge_open };
                    if !open || (w >= 0 && self.dem.block[w as usize] != 0) || self.h[c] <= hmin {
                        self.qy[f] = 0.0;
                        continue;
                    }
                    let inner: i64 = if aw {
                        if j >= 2 { ((j - 2) * nx + i) as i64 } else { -1 }
                    } else if j + 1 < ny {
                        ((j + 1) * nx + i) as i64
                    } else {
                        -1
                    };
                    let mut s = self.o.edge_slope;
                    if inner >= 0 && wet(&self.dem.z, &self.dem.block, inner) {
                        s = max(s, (self.dem.z[c] - self.dem.z[inner as usize]) / dx);
                    }
                    let q = pow(self.h[c], 5.0 / 3.0) * s.sqrt() / self.n_of(c);
                    let lim = self.h[c] * (G * self.h[c]).sqrt();
                    self.qy[f] = (if aw { 1.0 } else { -1.0 }) * min(q, lim);
                } else {
                    self.qy[f] = 0.0;
                }
            }
        }
        // ---- rain and losses first, then continuity with a limiter
        let rain = self.intensity(self.t + dt / 2.0);
        let rain_d = rain * dt;
        let loss_d = (self.o.loss_rate / 3.6e6) * dt;
        let mut hmax = 0.0f64;
        let mut rain_v = 0.0f64;
        let mut loss_v = 0.0f64;
        let k2 = dt / dx;
        for m in 0..self.live.len() {
            let k = self.live[m];
            let i = k % nx;
            let j = k / nx;
            let mut add = rain_d;
            rain_v += rain_d;
            let mut have = self.h[k] + add;
            if self.abs_left[k] > 0.0 && have > 0.0 {
                let s = min(self.abs_left[k], have);
                self.abs_left[k] -= s;
                have -= s;
                add -= s;
                loss_v += s;
            }
            let lr = match &self.loss_cell {
                Some(lc) if !lc.get(k).copied().unwrap_or(f64::NAN).is_nan() => (lc[k] / 3.6e6) * dt,
                _ => loss_d,
            };
            if lr > 0.0 && have > 0.0 {
                let s = min(lr, have);
                add -= s;
                have -= s;
                loss_v += s;
            }
            let f_w = j * (nx + 1) + i;
            let f_e = f_w + 1;
            let f_s = j * nx + i;
            let f_n = f_s + nx;
            let mut out = 0.0;
            if self.qx[f_w] < 0.0 {
                out -= self.qx[f_w];
            }
            if self.qx[f_e] > 0.0 {
                out += self.qx[f_e];
            }
            if self.qy[f_s] < 0.0 {
                out -= self.qy[f_s];
            }
            if self.qy[f_n] > 0.0 {
                out += self.qy[f_n];
            }
            let avail = max(0.0, self.h[k] + add);
            if out * k2 > avail && out > 0.0 {
                let s = avail / (out * k2);
                if self.qx[f_w] < 0.0 {
                    self.qx[f_w] *= s;
                }
                if self.qx[f_e] > 0.0 {
                    self.qx[f_e] *= s;
                }
                if self.qy[f_s] < 0.0 {
                    self.qy[f_s] *= s;
                }
                if self.qy[f_n] > 0.0 {
                    self.qy[f_n] *= s;
                }
            }
            self.tmp_add[k] = add;
        }
        for m in 0..self.live.len() {
            let k = self.live[m];
            let i = k % nx;
            let j = k / nx;
            let f_w = j * (nx + 1) + i;
            let f_e = f_w + 1;
            let f_s = j * nx + i;
            let f_n = f_s + nx;
            let inflow = self.qx[f_w] - self.qx[f_e] + self.qy[f_s] - self.qy[f_n];
            let mut hn = self.h[k] + self.tmp_add[k] + k2 * inflow;
            if hn < 0.0 {
                if hn < -1e-12 {
                    self.negative_seen = true;
                }
                hn = 0.0;
            }
            self.h[k] = hn;
            if hn > hmax {
                hmax = hn;
            }
            if hn > self.max_depth[k] as f64 {
                self.max_depth[k] = hn as f32;
            }
            if hn > hmin {
                if self.first_wet[k] < 0.0 {
                    self.first_wet[k] = (self.t + dt) as f32;
                }
                let u = (self.qx[f_w] + self.qx[f_e]) / 2.0;
                let v = (self.qy[f_s] + self.qy[f_n]) / 2.0;
                let sp = hypot(u, v) / hn;
                if sp > self.max_speed[k] as f64 {
                    self.max_speed[k] = sp as f32;
                }
            }
        }
        // ---- drains (storm inlets)
        let area = self.area;
        for d in self.drains.iter_mut() {
            let want = d.cap * dt;
            let have = self.h[d.cell] * area;
            let take = min(want, have);
            d.offered += max(want, 0.0);
            d.taken += take;
            self.vol_drained += take;
            self.h[d.cell] -= take / area;
            if self.h[d.cell] < 0.0 {
                self.h[d.cell] = 0.0;
            }
        }
        // ---- water leaving across the edges, rims, hydrograph
        let mut out_v = 0.0f64;
        let mut spills: Vec<(i32, f64)> = Vec::new();
        let n_ponds = self.spill_out.len();
        let mut edge_spill = |pond_of: &Vec<i32>, spills: &mut Vec<(i32, f64)>, k: usize, q: f64| {
            let pid = pond_of.get(k).copied().unwrap_or(-1);
            if pid >= 0 && (pid as usize) < n_ponds {
                spills.push((pid, q * dx * dt));
            }
        };
        for j in 0..ny {
            let a = j * nx;
            let b = j * nx + nx - 1;
            let f0 = j * (nx + 1);
            let f1 = f0 + nx;
            if !self.dem.z[a].is_nan() && self.dem.block[a] == 0 && self.qx[f0] < 0.0 {
                out_v -= self.qx[f0];
                edge_spill(&self.pond_of, &mut spills, a, -self.qx[f0]);
            }
            if !self.dem.z[b].is_nan() && self.dem.block[b] == 0 && self.qx[f1] > 0.0 {
                out_v += self.qx[f1];
                edge_spill(&self.pond_of, &mut spills, b, self.qx[f1]);
            }
        }
        for i in 0..nx {
            let a = i;
            let b = (ny - 1) * nx + i;
            if !self.dem.z[a].is_nan() && self.dem.block[a] == 0 && self.qy[i] < 0.0 {
                out_v -= self.qy[i];
                edge_spill(&self.pond_of, &mut spills, a, -self.qy[i]);
            }
            if !self.dem.z[b].is_nan() && self.dem.block[b] == 0 && self.qy[ny * nx + i] > 0.0 {
                out_v += self.qy[ny * nx + i];
                edge_spill(&self.pond_of, &mut spills, b, self.qy[ny * nx + i]);
            }
        }
        let has_holes = *self.has_holes.get_or_insert_with(|| self.dem.z.iter().any(|v| v.is_nan()));
        let mut hole_out = 0.0f64;
        if has_holes {
            for j in 0..ny {
                for i in 0..nx {
                    let k = j * nx + i;
                    if !wet(&self.dem.z, &self.dem.block, k as i64) {
                        continue;
                    }
                    let f_w = j * (nx + 1) + i;
                    let f_e = f_w + 1;
                    let f_s = j * nx + i;
                    let f_n = f_s + nx;
                    if i > 0 && self.dem.z[k - 1].is_nan() && self.qx[f_w] < 0.0 {
                        hole_out -= self.qx[f_w];
                        edge_spill(&self.pond_of, &mut spills, k, -self.qx[f_w]);
                    }
                    if i + 1 < nx && self.dem.z[k + 1].is_nan() && self.qx[f_e] > 0.0 {
                        hole_out += self.qx[f_e];
                        edge_spill(&self.pond_of, &mut spills, k, self.qx[f_e]);
                    }
                    if j > 0 && self.dem.z[k - nx].is_nan() && self.qy[f_s] < 0.0 {
                        hole_out -= self.qy[f_s];
                        edge_spill(&self.pond_of, &mut spills, k, -self.qy[f_s]);
                    }
                    if j + 1 < ny && self.dem.z[k + nx].is_nan() && self.qy[f_n] > 0.0 {
                        hole_out += self.qy[f_n];
                        edge_spill(&self.pond_of, &mut spills, k, self.qy[f_n]);
                    }
                }
            }
        }
        for (pid, m) in spills {
            self.spill_out[pid as usize] += m;
        }
        out_v += hole_out;
        let out_step = out_v * dx * dt;
        self.vol_out += out_step;
        self.vol_rain += rain_v * area;
        self.vol_loss += loss_v * area;
        for r in 0..self.rims.len() {
            let (kind, face, low_p, high_p) = self.rims[r];
            let q = if kind == 0 { self.qx[face] } else { self.qy[face] };
            if q == 0.0 {
                continue;
            }
            let m = q.abs() * dx * dt;
            if q > 0.0 && low_p >= 0 {
                self.spill_out[low_p as usize] += m;
            } else if q < 0.0 && high_p >= 0 {
                self.spill_out[high_p as usize] += m;
            }
        }
        self.t += dt;
        self.steps += 1;
        self.hmax = hmax;
        for p in 0..self.ponds.len() {
            let pv = self.ponds[p].volume;
            if !self.ponds[p].overtopped && self.spill_out[p] > max(1e-3 * pv, 1e-4) {
                self.ponds[p].overtopped = true;
                self.ponds[p].overtop_at = self.t;
            }
        }
        if self.t >= self.next_rec - 1e-9 {
            self.next_rec += self.rec_every;
            let mut stored = 0.0;
            for m in 0..self.live.len() {
                stored += self.h[self.live[m]];
            }
            let mut hr = Map::new();
            hr.insert("t".into(), json!(self.t));
            hr.insert("out".into(), json!(out_v * dx));
            hr.insert("rain".into(), json!(rain * (self.active_cells as f64) * area));
            hr.insert("stored".into(), json!(stored * area));
            self.hydro.push(Value::Object(hr));
            for g in self.gauges.iter_mut() {
                g.t.push(self.t);
                g.depth.push(self.h[g.cell]);
            }
            let min_pond = self.o.min_pond;
            if self.filled.is_none() {
                self.filled = Some(find_depressions(&self.dem, Some(min_pond)).filled);
            }
            let filled = self.filled.clone().unwrap_or_default();
            let z = &self.dem.z;
            for p in 0..self.ponds.len() {
                let mut v = 0.0f64;
                for m in 0..self.ponds[p].cell_list.len() {
                    let k = self.ponds[p].cell_list[m];
                    let d = min(self.h[k], max(0.0, filled[k] - z[k] + 0.0) + self.h[k]);
                    v += min(d, self.h[k]);
                }
                v *= area;
                self.pond_vol[p] = v;
                if v > self.ponds[p].peak_volume {
                    self.ponds[p].peak_volume = v;
                }
            }
        }
        if self.t >= self.next_frame - 1e-9 && (self.frames.len() as f64) < self.o.frames + 1.0 {
            self.next_frame += self.frame_every;
            let depth: Vec<Value> = self.h.iter().map(|x| json!(*x as f32)).collect::<Vec<Value>>();
            self.frames.push(json!({ "t": self.t, "depth": depth }));
        }
        if self.t >= t_end_s - 1e-9 {
            self.done = true;
        }
        let _ = n_links;
    }

    /// `advance(maxSteps)`: step up to maxSteps; true while there is more to do.
    pub fn advance(&mut self, max_steps: usize) -> bool {
        let mut s = 0usize;
        while s < max_steps && !self.done {
            self.step();
            s += 1;
        }
        !self.done
    }

    /// `run()`: run it all and return the result.
    pub fn run(&mut self) -> Value {
        while !self.done {
            self.step();
        }
        self.result()
    }

    /// `result()`: the numbers — volumes, hydrograph, max depth and speed, first wet times, end depth, frames, the
    /// ponds with their peak and end volumes and overtopping, the drains, gauges, the peak outflow and the problems.
    pub fn result(&mut self) -> Value {
        let n = self.dem.nx.saturating_mul(self.dem.ny);
        let mut stored = 0.0;
        for m in 0..self.live.len() {
            stored += self.h[self.live[m]];
        }
        stored *= self.area;
        let error = if self.vol_rain > 0.0 {
            (self.vol_rain - self.vol_loss - self.vol_out - self.vol_drained - stored) / self.vol_rain
        } else {
            0.0
        };
        let min_pond = self.o.min_pond;
        if self.filled.is_none() {
            self.filled = Some(find_depressions(&self.dem, Some(min_pond)).filled);
        }
        let filled = self.filled.clone().unwrap_or_default();
        let z = &self.dem.z;
        let mut ponds: Vec<Value> = Vec::new();
        for p in 0..self.ponds.len() {
            let mut held = 0.0f64;
            for k in &self.ponds[p].cell_list {
                held += min(self.h[*k], max(0.0, filled[*k] - z[*k]) + 0.0);
            }
            let sp = &self.ponds[p];
            let mut o = Map::new();
            o.insert("id".into(), json!(sp.id));
            o.insert("cells".into(), json!(sp.cells));
            o.insert("area".into(), json!(sp.area));
            o.insert("volume".into(), json!(sp.volume));
            o.insert("maxDepth".into(), json!(sp.max_depth));
            o.insert("sill".into(), json!(sp.sill));
            o.insert("x".into(), json!(sp.x));
            o.insert("y".into(), json!(sp.y));
            o.insert("peakVolume".into(), json!(sp.peak_volume));
            o.insert("endVolume".into(), json!(held * self.area));
            o.insert("overtopped".into(), json!(sp.overtopped));
            o.insert("overtopAt".into(), json!(sp.overtop_at));
            o.insert("spilled".into(), json!(self.spill_out[sp.id]));
            ponds.push(Value::Object(o));
        }
        let mut peak_q = 0.0;
        let mut peak_t = 0.0;
        for r in &self.hydro {
            let q = r.get("out").and_then(Value::as_f64).unwrap_or(0.0);
            if q > peak_q {
                peak_q = q;
                peak_t = r.get("t").and_then(Value::as_f64).unwrap_or(0.0);
            }
        }
        let mut problems: Vec<Value> = Vec::new();
        if self.negative_seen {
            problems.push(json!({ "code": "negative" }));
        }
        if error.abs() > 0.02 {
            problems.push(json!({ "code": "balance", "error": error }));
        }
        for p in &ponds {
            if p.get("overtopped") == Some(&Value::Bool(true)) {
                problems.push(json!({
                    "code": "overtop",
                    "pond": p.get("id").cloned().unwrap_or(Value::Null),
                    "x": p.get("x").cloned().unwrap_or(Value::Null),
                    "y": p.get("y").cloned().unwrap_or(Value::Null),
                    "at": p.get("overtopAt").cloned().unwrap_or(Value::Null),
                    "spilled": p.get("spilled").cloned().unwrap_or(Value::Null)
                }));
            }
        }
        let drains: Vec<Value> = self
            .drains
            .iter()
            .map(|d| json!({ "name": d.name, "taken": d.taken, "offered": d.offered, "bypass": max(0.0, d.offered - d.taken) }))
            .collect();
        let gauges: Vec<Value> =
            self.gauges.iter().map(|g| json!({ "name": g.name, "cell": g.cell, "t": g.t, "depth": g.depth })).collect();
        let mut dm = Map::new();
        dm.insert("nx".into(), json!(self.dem.nx));
        dm.insert("ny".into(), json!(self.dem.ny));
        dm.insert("cell".into(), json!(self.dem.cell));
        dm.insert("cellM".into(), json!(self.dem.cell_m));
        dm.insert("unit".into(), json!(self.dem.unit));
        dm.insert("x0".into(), json!(self.dem.x0));
        dm.insert("y0".into(), json!(self.dem.y0));
        let _ = n;
        json!({
            "t": self.t,
            "steps": self.steps,
            "cells": self.active_cells,
            "volumes": { "rain": self.vol_rain, "loss": self.vol_loss, "out": self.vol_out, "drained": self.vol_drained, "stored": stored, "error": error },
            "hydrograph": self.hydro,
            "maxDepth": self.max_depth.iter().map(|x| json!(*x)).collect::<Vec<Value>>(),
            "maxSpeed": self.max_speed.iter().map(|x| json!(*x)).collect::<Vec<Value>>(),
            "firstWet": self.first_wet.iter().map(|x| json!(*x)).collect::<Vec<Value>>(),
            "endDepth": self.h,
            "frames": self.frames,
            "ponds": ponds,
            "drains": drains,
            "gauges": gauges,
            "peak": { "q": peak_q, "t": peak_t },
            "problems": problems,
            "dem": Value::Object(dm)
        })
    }
}

/// `runSliced(sim, { slice, onProgress })`: run the whole simulation in slices, calling onProgress every slice
/// (the UI's play button; the JS awaits a tick between slices, the Rust caller drives its own loop).
pub fn run_sliced(sim: &mut RainSim, slice: usize, mut on_progress: Option<&mut dyn FnMut(&RainSim)>) -> Value {
    while sim.advance(slice) {
        if let Some(cb) = on_progress.as_mut() {
            cb(sim);
        }
    }
    sim.result()
}
