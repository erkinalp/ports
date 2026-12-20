//! sunhours.js (0.7 LC.1 M4) core: the sun samples of a day at a site's latitude and longitude (drive.js's NOAA /
//! Meeus sun), the terrain raster and its bilinear sample, the world of building prisms and terrain in a local frame,
//! and one ray toward the sun (`isLit`: the prism's exact footprint crossings and the terrain marched a cell at a time).
//! Named time zones (the Intl lookup) are not ported; a numeric offset is used as typed.

use crate::drive;
use crate::js::{arr, fin, max, min};
use serde_json::Value;

/// A terrain raster: the elevation grid at `x0 + i·cell`, `y0 + j·cell`, NaN off the surface.
#[derive(Clone, Debug, Default)]
pub struct Raster {
    pub x0: f64,
    pub y0: f64,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    pub z: Vec<f64>,
}

/// One building mass as a prism: its footprint (counter-clockwise, local frame), its bounds and heights.
#[derive(Clone, Debug)]
pub struct Prism {
    pub id: String,
    pub name: String,
    pub n: usize,
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub z_lo: f64,
    pub z_hi: f64,
    pub z0: f64,
    pub floors: f64,
    pub floor_height: f64,
}

/// The world in its local frame: the prisms, the shifted terrain and its highest ground.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub prisms: Vec<Prism>,
    pub terrain: Option<Raster>,
    pub zmax: f64,
    pub origin_x: f64,
    pub origin_y: f64,
}

/// The sun samples of one day: the directions (east, north, up) of the above-horizon steps, their altitudes and
/// azimuths, the step in hours and the day's hours above the horizon.
#[derive(Clone, Debug, Default)]
pub struct SunSamples {
    pub dirs: Vec<[f64; 3]>,
    pub alt: Vec<f64>,
    pub az: Vec<f64>,
    pub hours: f64,
    pub day: f64,
}

/// `utcOffsetFor(date, zone)`: hours from UTC for a date in a zone: a number (or numeric string) is used as typed
/// within ±14; a named zone is not resolved here (`None`).
pub fn utc_offset_for(_date: &str, zone: Option<&Value>) -> Option<f64> {
    let Some(v) = zone else { return None };
    if let Some(n) = fin(Some(v)) {
        return (n.abs() <= 14.0).then_some(n);
    }
    let s = v.as_str()?.trim();
    let bytes = s.as_bytes();
    let mut i = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    let rest = &s[i..];
    if rest.is_empty() {
        return None;
    }
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    if int_part.is_empty()
        || !int_part.bytes().all(|b| b.is_ascii_digit())
        || frac_part.is_some_and(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let n: f64 = s.parse().ok()?;
    (n.is_finite() && n.abs() <= 14.0).then_some(n)
}

/// Days since 1970-01-01 for a civil date (Date.UTC's day part).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn parse_date(date: &str) -> Option<(i64, i64, i64)> {
    let b = date.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let p = |a: usize, z: usize| -> Option<i64> { date.get(a..z)?.parse::<i64>().ok() };
    if !date.get(0..4)?.bytes().all(|c| c.is_ascii_digit())
        || !date.get(5..7)?.bytes().all(|c| c.is_ascii_digit())
        || !date.get(8..10)?.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some((p(0, 4)?, p(5, 7)?, p(8, 10)?))
}

/// `sunSamples({ date, utcOffset, lat, lon, stepMin })`: the sun every `stepMin` minutes of the local day, the
/// above-horizon steps kept.
pub fn sun_samples(date: &str, utc_offset: f64, lat: f64, lon: f64, step_min: f64) -> Result<SunSamples, String> {
    let Some((y, m, d)) = parse_date(date) else { return Err("bad_date".into()) };
    let day0 = (days_from_civil(y, m, d) as f64) * 86_400_000.0;
    let n = (1440.0 / step_min).round();
    let mut out = SunSamples::default();
    let mut k = 0i64;
    while (k as f64) < n && k < 100_000 {
        let minute = (k as f64 + 0.5) * step_min;
        let p = drive::sun_position(day0 + (minute - utc_offset * 60.0) * 60_000.0, lat, lon);
        if p[1] > 0.0 {
            let v = drive::sun_vector(p[0], p[1]);
            out.dirs.push(v);
            out.alt.push(p[1]);
            out.az.push(p[0]);
        }
        k += 1;
    }
    out.hours = step_min / 60.0;
    out.day = (out.dirs.len() as f64) * out.hours;
    Ok(out)
}

/// `terrainRaster(elevAt, bounds, cell)`: the elevation grid (NaN off the surface).
pub fn terrain_raster(mut elev_at: impl FnMut(f64, f64) -> f64, min_x: f64, min_y: f64, max_x: f64, max_y: f64, cell: f64) -> Raster {
    if !(cell > 0.0) || !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
        return Raster { x0: min_x, y0: min_y, cell, ..Raster::default() };
    }
    let nx = max(2.0, ((max_x - min_x) / cell).ceil() + 1.0) as usize;
    let ny = max(2.0, ((max_y - min_y) / cell).ceil() + 1.0) as usize;
    let mut z = Vec::with_capacity(nx.saturating_mul(ny));
    for j in 0..ny {
        for i in 0..nx {
            let v = elev_at(min_x + (i as f64) * cell, min_y + (j as f64) * cell);
            z.push(if v.is_finite() { v } else { f64::NAN });
        }
    }
    Raster { x0: min_x, y0: min_y, cell, nx, ny, z }
}

/// `sampleRaster(r, x, y)`: the bilinear height, NaN outside the raster.
pub fn sample_raster(r: &Raster, x: f64, y: f64) -> f64 {
    if r.nx < 2 || r.ny < 2 || !(r.cell > 0.0) {
        return f64::NAN;
    }
    let fx = (x - r.x0) / r.cell;
    let fy = (y - r.y0) / r.cell;
    if fx < 0.0 || fy < 0.0 || fx > (r.nx - 1) as f64 || fy > (r.ny - 1) as f64 {
        return f64::NAN;
    }
    let i = min((r.nx - 2) as f64, fx.floor());
    let j = min((r.ny - 2) as f64, fy.floor());
    let (u, v) = (fx - i, fy - j);
    let (i, j) = (i as usize, j as usize);
    let g = |ii: usize, jj: usize| r.z.get(jj * r.nx + ii).copied().unwrap_or(f64::NAN);
    let (a, b, c, d) = (g(i, j), g(i + 1, j), g(i, j + 1), g(i + 1, j + 1));
    (a * (1.0 - u) + b * u) * (1.0 - v) + (c * (1.0 - u) + d * u) * v
}

/// `prismOf(m, ox, oy)`: a mass as a prism in the local frame (the footprint made counter-clockwise).
fn prism_of(m: &Value, ox: f64, oy: f64) -> Prism {
    let pts: Vec<(f64, f64)> = arr(m.get("pts"))
        .iter()
        .map(|p| (p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN)))
        .collect();
    let n = pts.len();
    let mut area = 0.0;
    for i in 0..n {
        let p = pts.get(i).copied().unwrap_or((0.0, 0.0));
        let q = pts.get((i + 1) % n).copied().unwrap_or((0.0, 0.0));
        area += p.0 * q.1 - q.0 * p.1;
    }
    let pts: Vec<(f64, f64)> = if area < 0.0 { pts.into_iter().rev().collect() } else { pts };
    let xs: Vec<f64> = pts.iter().map(|p| p.0 - ox).collect();
    let ys: Vec<f64> = pts.iter().map(|p| p.1 - oy).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for i in 0..n {
        let (x, y) = (xs.get(i).copied().unwrap_or(f64::NAN), ys.get(i).copied().unwrap_or(f64::NAN));
        x0 = min(x0, x);
        y0 = min(y0, y);
        x1 = max(x1, x);
        y1 = max(y1, y);
    }
    let f = |k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let z0 = f("z0");
    let floors = f("floors");
    let floor_height = f("floorHeight");
    Prism {
        id: crate::js::string_or_empty(m.get("id")),
        name: crate::js::string_or_empty(m.get("name")),
        n,
        xs,
        ys,
        x0,
        y0,
        x1,
        y1,
        z_lo: f("zBottom"),
        z_hi: z0 + floors * floor_height,
        z0,
        floors,
        floor_height,
    }
}

/// `makeWorld(masses, terrain, origin)`: the world in its local frame.
pub fn make_world(masses: &[Value], terrain: Option<&Raster>, origin_x: f64, origin_y: f64) -> World {
    let prisms: Vec<Prism> = masses.iter().map(|m| prism_of(m, origin_x, origin_y)).collect();
    let mut zmax = f64::NEG_INFINITY;
    if let Some(t) = terrain {
        for &v in &t.z {
            if v > zmax {
                zmax = v;
            }
        }
    }
    World { prisms, terrain: terrain.map(|t| Raster { x0: t.x0 - origin_x, y0: t.y0 - origin_y, ..t.clone() }), zmax, origin_x, origin_y }
}

/// `inPoly(x, y, P)`: the point-in-polygon test on the prism's footprint.
fn in_poly(x: f64, y: f64, p: &Prism) -> bool {
    if p.n == 0 {
        return false;
    }
    let mut c = false;
    let mut j = p.n - 1;
    for i in 0..p.n {
        let (xi, yi) = (p.xs.get(i).copied().unwrap_or(0.0), p.ys.get(i).copied().unwrap_or(0.0));
        let (xj, yj) = (p.xs.get(j).copied().unwrap_or(0.0), p.ys.get(j).copied().unwrap_or(0.0));
        if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

/// `hitsPrism(px, py, pz, sx, sy, sz, P)`: does the ray pass through the prism?
fn hits_prism(px: f64, py: f64, pz: f64, sx: f64, sy: f64, sz: f64, p: &Prism) -> bool {
    if sz <= 1e-9 {
        return false;
    }
    let mut lo = max((p.z_lo - pz) / sz, 1e-9);
    let mut hi = (p.z_hi - pz) / sz;
    if hi <= lo {
        return false;
    }
    let h2 = sx * sx + sy * sy;
    if h2 < 1e-18 {
        if px < p.x0 || px > p.x1 || py < p.y0 || py > p.y1 {
            return false;
        }
        return in_poly(px, py, p);
    }
    for (q, s, a, b) in [(px, sx, p.x0, p.x1), (py, sy, p.y0, p.y1)] {
        if s.abs() < 1e-12 {
            if q < a || q > b {
                return false;
            }
            continue;
        }
        let mut t1 = (a - q) / s;
        let mut t2 = (b - q) / s;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        if t1 > lo {
            lo = t1;
        }
        if t2 < hi {
            hi = t2;
        }
        if hi <= lo {
            return false;
        }
    }
    let l = h2.sqrt();
    let (ux, uy, n) = (sx / l, sy / l, p.n);
    let mut ts: Vec<f64> = Vec::new();
    for i in 0..n {
        let j = if i + 1 == n { 0 } else { i + 1 };
        let (xi, yi) = (p.xs.get(i).copied().unwrap_or(f64::NAN), p.ys.get(i).copied().unwrap_or(f64::NAN));
        let (xj, yj) = (p.xs.get(j).copied().unwrap_or(f64::NAN), p.ys.get(j).copied().unwrap_or(f64::NAN));
        let da = ux * (yi - py) - uy * (xi - px);
        let db = ux * (yj - py) - uy * (xj - px);
        if (da > 0.0) == (db > 0.0) {
            continue;
        }
        let f = da / (da - db);
        let qx = xi + (xj - xi) * f - px;
        let qy = yi + (yj - yi) * f - py;
        ts.push((qx * ux + qy * uy) / l);
    }
    if ts.len() < 2 {
        return false;
    }
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut k = 0;
    while k + 1 < ts.len() {
        let (ta, tb) = (ts[k], ts[k + 1]);
        if ta < hi && tb > lo && min(tb, hi) - max(ta, lo) > 1e-9 {
            return true;
        }
        k += 2;
    }
    false
}

fn lit_local(world: &World, px: f64, py: f64, pz: f64, sx: f64, sy: f64, sz: f64) -> bool {
    if sz <= 1e-9 {
        return false;
    }
    for p in &world.prisms {
        if hits_prism(px, py, pz, sx, sy, sz, p) {
            return false;
        }
    }
    if let Some(t) = &world.terrain
        && pz < world.zmax
    {
        let h = sx.hypot(sy);
        if h > 1e-9 {
            let ds = t.cell;
            let rise = (sz / h) * ds;
            let (dx, dy) = ((sx / h) * ds, (sy / h) * ds);
            let kmax = min(600.0, ((world.zmax - pz) / rise).ceil()).max(0.0) as i64;
            let (mut x, mut y, mut zz) = (px, py, pz);
            for _ in 1..=kmax {
                x += dx;
                y += dy;
                zz += rise;
                let g = sample_raster(t, x, y);
                if g > zz + 1e-3 {
                    return false;
                }
            }
        }
    }
    true
}

/// `isLit(world, x, y, z, dir)`: one ray toward the sun from a point in project coordinates.
pub fn is_lit(world: &World, x: f64, y: f64, z: f64, dir: [f64; 3]) -> bool {
    lit_local(world, x - world.origin_x, y - world.origin_y, z, dir[0], dir[1], dir[2])
}
