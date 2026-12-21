//! sunhours.js (0.7 LC.1 M4) core: the sun samples of a day at a site's latitude and longitude (drive.js's NOAA /
//! Meeus sun), the terrain raster and its bilinear sample, the world of building prisms and terrain in a local frame,
//! and one ray toward the sun (`isLit`: the prism's exact footprint crossings and the terrain marched a cell at a time).
//! Named time zones (the Intl lookup) are not ported; a numeric offset is used as typed.

use crate::drive;
use crate::js::{arr, fin, max, min};
use serde_json::{Value, json};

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
/// within ±14; a named IANA zone is looked up for that date (the noon UTC instant, through the host tz database).
/// A zone whose offset carries seconds (historic local mean time) has no `GMT±HH:MM` text in the JS and is refused.
pub fn utc_offset_for(date: &str, zone: Option<&Value>) -> Option<f64> {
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
    if !rest.is_empty() {
        let numeric = {
            let (int_part, frac_part) = match rest.split_once('.') {
                Some((a, b)) => (a, Some(b)),
                None => (rest, None),
            };
            !int_part.is_empty()
                && int_part.bytes().all(|b| b.is_ascii_digit())
                && frac_part.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
        };
        if numeric {
            let n: f64 = s.parse().ok()?;
            return (n.is_finite() && n.abs() <= 14.0).then_some(n);
        }
    }
    if s.is_empty() {
        return None;
    }
    let (y, m, d) = parse_date(date)?;
    // Date.UTC(+y, +m - 1, +d, 12): years 0..99 are 1900 + year, months normalize
    let y = if (0..=99).contains(&y) { y + 1900 } else { y };
    let y = y + (m - 1).div_euclid(12);
    let m = (m - 1).rem_euclid(12) + 1;
    let noon = (days_from_civil(y, m, d) as f64) * 86_400_000.0 + 12.0 * 3_600_000.0;
    let secs = cc_clock::zone_offset_seconds(s, noon)?;
    if secs == 0 {
        return Some(0.0);
    }
    if secs % 60 != 0 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    Some(secs as f64 / 3600.0)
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

/// The ground grid of a sun-hours result: mean hours a day per cell (`-1` where masked), the cell size and the most
/// any cell got.
#[derive(Clone, Debug, Default)]
pub struct Ground {
    pub x0: f64,
    pub y0: f64,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    pub hours: Vec<f64>,
    pub masked: Vec<bool>,
    pub max: f64,
}

/// One wall point: its position (project coordinates), floor and mean hours a day.
#[derive(Clone, Debug)]
pub struct FacadePoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub floor: usize,
    pub hours: f64,
}

/// One wall of a mass: its normal, length, per-floor mean hours, the wall's mean and its points.
#[derive(Clone, Debug)]
pub struct Facade {
    pub mass: String,
    pub name: String,
    pub edge: usize,
    pub normal: f64,
    pub nx: f64,
    pub ny: f64,
    pub length: f64,
    pub floors: Vec<f64>,
    pub mean: f64,
    pub points: Vec<FacadePoint>,
}

/// `sunHours(input)`: the site's hours of direct sun — the ground grid and the walls.
#[derive(Clone, Debug, Default)]
pub struct SunResult {
    pub origin_x: f64,
    pub origin_y: f64,
    pub days: usize,
    pub daylight: f64,
    pub step_min: f64,
    pub ground: Ground,
    pub facades: Vec<Facade>,
}

/// `sunHours(input)` (0.7 LC.1 M4): the ground cells and the wall points lit over the days, mean hours a day.
#[allow(clippy::too_many_arguments)]
pub fn sun_hours(
    masses: &[Value],
    terrain: Option<&Raster>,
    lat: f64,
    lon: f64,
    days: &[(String, f64)],
    step_min: f64,
    cell: Option<f64>,
    margin: Option<f64>,
    wall_step: Option<f64>,
) -> Result<SunResult, String> {
    if masses.is_empty() {
        return Err("no_masses".into());
    }
    let (mut x0, mut y0, mut x1, mut y1, mut hmax) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, 0.0f64);
    for m in masses {
        for p in arr(m.get("pts")) {
            let px = p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let py = p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
            x0 = min(x0, px);
            y0 = min(y0, py);
            x1 = max(x1, px);
            y1 = max(y1, py);
        }
        let f = |k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        hmax = max(hmax, f("z0") + f("floors") * f("floorHeight") - f("zBottom"));
    }
    let origin_x = (x0 + x1) / 2.0;
    let origin_y = (y0 + y1) / 2.0;
    let world = make_world(masses, terrain, origin_x, origin_y);
    let margin = margin.unwrap_or_else(|| max(hmax * 1.5, 10.0));
    let cell = cell.unwrap_or_else(|| max((x1 - x0 + y1 - y0 + 4.0 * margin) / 120.0, 1.0));
    if !(cell > 0.0) || !cell.is_finite() {
        return Err("bad_cell".into());
    }
    let gx0 = x0 - margin;
    let gy0 = y0 - margin;
    let nxf = ((x1 - x0 + 2.0 * margin) / cell).ceil();
    let nyf = ((y1 - y0 + 2.0 * margin) / cell).ceil();
    if !(nxf >= 0.0) || !(nyf >= 0.0) || nxf > 1e6 || nyf > 1e6 || nxf * nyf > 50_000_000.0 {
        return Err("too_large".into());
    }
    let (nx, ny) = (nxf as usize, nyf as usize);
    let count = nx.checked_mul(ny).ok_or_else(|| "too_large".to_string())?;
    let mut hours = vec![0.0f64; count];
    let mut masked = vec![false; count];
    let mut gz = vec![0.0f64; count];
    for j in 0..ny {
        for i in 0..nx {
            let x = gx0 + (i as f64 + 0.5) * cell;
            let y = gy0 + (j as f64 + 0.5) * cell;
            let k = j * nx + i;
            let (lx, ly) = (x - origin_x, y - origin_y);
            let mut under = false;
            for p in &world.prisms {
                if lx >= p.x0 && lx <= p.x1 && ly >= p.y0 && ly <= p.y1 && in_poly(lx, ly, p) {
                    under = true;
                    break;
                }
            }
            let g = world.terrain.as_ref().map_or(0.0, |t| sample_raster(t, lx, ly));
            if under || !g.is_finite() {
                masked[k] = true;
                continue;
            }
            gz[k] = g + 0.01;
        }
    }
    let wall_step = wall_step.unwrap_or_else(|| max(cell, 3.0));
    let mut facades: Vec<Facade> = Vec::new();
    for p in &world.prisms {
        let name = masses
            .iter()
            .find(|m| crate::js::string_or_empty(m.get("id")) == p.id)
            .map(|m| crate::js::string_or_empty(m.get("name")))
            .unwrap_or_default();
        for e in 0..p.n {
            let a = e;
            let b = (e + 1) % p.n;
            let (xa, ya) = (p.xs.get(a).copied().unwrap_or(0.0), p.ys.get(a).copied().unwrap_or(0.0));
            let (xb, yb) = (p.xs.get(b).copied().unwrap_or(0.0), p.ys.get(b).copied().unwrap_or(0.0));
            let (dx, dy) = (xb - xa, yb - ya);
            let len = dx.hypot(dy);
            if len < 1e-9 {
                continue;
            }
            let (nxv, nyv) = (dy / len, -dx / len);
            let cnt = max(1.0, (len / wall_step).ceil()) as usize;
            let mut pts: Vec<FacadePoint> = Vec::new();
            let nf = p.floors.ceil().max(0.0) as usize;
            for f in 0..nf {
                for c in 0..cnt {
                    let u = (c as f64 + 0.5) / (cnt as f64);
                    pts.push(FacadePoint {
                        x: xa + dx * u,
                        y: ya + dy * u,
                        z: p.z0 + (f as f64 + 0.5) * p.floor_height,
                        floor: f,
                        hours: 0.0,
                    });
                }
            }
            facades.push(Facade {
                mass: p.id.clone(),
                name: name.clone(),
                edge: e,
                normal: nyv.atan2(nxv),
                nx: nxv,
                ny: nyv,
                length: len,
                floors: Vec::new(),
                mean: 0.0,
                points: pts,
            });
        }
    }
    let mut daylight = 0.0;
    for (date, utc_offset) in days {
        let sun = sun_samples(date, *utc_offset, lat, lon, step_min)?;
        daylight += sun.day;
        for dir in &sun.dirs {
            let (sx, sy, sz) = (dir[0], dir[1], dir[2]);
            for k in 0..count {
                if masked[k] {
                    continue;
                }
                let i = k % nx;
                let j = k / nx;
                let x = gx0 + (i as f64 + 0.5) * cell;
                let y = gy0 + (j as f64 + 0.5) * cell;
                if lit_local(&world, x - origin_x, y - origin_y, gz[k], sx, sy, sz) {
                    hours[k] += sun.hours;
                }
            }
            for f in &mut facades {
                if f.nx * sx + f.ny * sy <= 1e-9 {
                    continue;
                }
                let eps = 0.02 * max(1.0, f.length / 50.0);
                for p in &mut f.points {
                    if lit_local(&world, p.x + f.nx * eps, p.y + f.ny * eps, p.z, sx, sy, sz) {
                        p.hours += sun.hours;
                    }
                }
            }
        }
    }
    let nd = days.len() as f64;
    let mut gmax = 0.0f64;
    for k in 0..count {
        if masked[k] {
            hours[k] = -1.0;
        } else {
            hours[k] /= nd;
            if hours[k] > gmax {
                gmax = hours[k];
            }
        }
    }
    let mut facade_out: Vec<Facade> = Vec::new();
    for mut f in facades {
        let nf = world.prisms.iter().find(|p| p.id == f.mass).map_or(0, |p| p.floors.ceil().max(0.0) as usize);
        let mut sums = vec![0.0f64; nf];
        let mut nums = vec![0u64; nf];
        for p in &mut f.points {
            p.hours /= nd;
            if let Some(s) = sums.get_mut(p.floor) {
                *s += p.hours;
                if let Some(n) = nums.get_mut(p.floor) {
                    *n += 1;
                }
            }
        }
        f.floors = sums.iter().zip(nums.iter()).map(|(s, n)| if *n > 0 { s / (*n as f64) } else { 0.0 }).collect();
        f.mean = if f.floors.is_empty() { 0.0 } else { f.floors.iter().sum::<f64>() / (f.floors.len() as f64) };
        for p in &mut f.points {
            p.x += origin_x;
            p.y += origin_y;
        }
        facade_out.push(f);
    }
    Ok(SunResult {
        origin_x,
        origin_y,
        days: days.len(),
        daylight: daylight / nd,
        step_min,
        ground: Ground { x0: gx0, y0: gy0, cell, nx, ny, hours, masked, max: gmax },
        facades: facade_out,
    })
}

/// `mergeResults(parts)`: the same site over different days as one, the means weighted by the days.
pub fn merge_results(parts: &[SunResult]) -> Option<SunResult> {
    let first = parts.first()?.clone();
    if parts.len() == 1 {
        return Some(first);
    }
    let total: f64 = parts.iter().map(|p| p.days as f64).sum();
    if !(total > 0.0) {
        return Some(first);
    }
    let mut hours = vec![0.0f64; first.ground.hours.len()];
    let mut gmax = 0.0f64;
    for k in 0..hours.len() {
        if first.ground.masked.get(k).copied().unwrap_or(true) {
            hours[k] = -1.0;
            continue;
        }
        let mut v = 0.0;
        for p in parts {
            v += p.ground.hours.get(k).copied().unwrap_or(0.0) * (p.days as f64);
        }
        hours[k] = v / total;
        if hours[k] > gmax {
            gmax = hours[k];
        }
    }
    let mut facades = first.facades.clone();
    for (i, f) in facades.iter_mut().enumerate() {
        let nf = f.floors.len();
        let mut floors = vec![0.0f64; nf];
        for k in 0..nf {
            let mut v = 0.0;
            for p in parts {
                v += p.facades.get(i).and_then(|g| g.floors.get(k)).copied().unwrap_or(0.0) * (p.days as f64);
            }
            floors[k] = v / total;
        }
        f.mean = if floors.is_empty() { 0.0 } else { floors.iter().sum::<f64>() / (floors.len() as f64) };
        for (n, q) in f.points.iter_mut().enumerate() {
            let mut v = 0.0;
            for p in parts {
                v += p.facades.get(i).and_then(|g| g.points.get(n)).map_or(0.0, |x| x.hours) * (p.days as f64);
            }
            q.hours = v / total;
        }
        f.floors = floors;
    }
    let daylight = parts.iter().map(|p| p.daylight * (p.days as f64)).sum::<f64>() / total;
    Some(SunResult {
        origin_x: first.origin_x,
        origin_y: first.origin_y,
        days: parts.iter().map(|p| p.days).sum(),
        daylight,
        step_min: first.step_min,
        ground: Ground { hours, max: gmax, ..first.ground },
        facades,
    })
}

/// `facadeSummary(result)`: the worst, average and best wall of each mass.
pub fn facade_summary(r: &SunResult) -> Vec<Value> {
    // (mass, name, min, max, sum, n)
    let mut by: Vec<(String, String, f64, f64, f64, u64)> = Vec::new();
    for f in &r.facades {
        match by.iter_mut().find(|s| s.0 == f.mass) {
            Some(s) => {
                s.2 = min(s.2, f.mean);
                s.3 = max(s.3, f.mean);
                s.4 += f.mean;
                s.5 += 1;
            }
            None => by.push((f.mass.clone(), f.name.clone(), f.mean, f.mean, f.mean, 1)),
        }
    }
    by.into_iter()
        .map(|(mass, name, lo, hi, sum, n)| {
            json!({ "mass": mass, "name": name, "min": crate::js::jnum(lo), "mean": crate::js::jnum(sum / (n as f64)), "max": crate::js::jnum(hi) })
        })
        .collect()
}

/// `csvCell(v)`: one RFC 4180 cell; a cell starting with `=` `+` `-` `@` tab or CR gets a leading `'`.
fn csv_cell(v: &str) -> String {
    let mut s = v.to_string();
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        s = format!("'{s}");
    }
    if s.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// `facadeCsv(result)`: one row per wall and floor.
pub fn facade_csv(r: &SunResult) -> String {
    let mut rows: Vec<Vec<String>> =
        vec![vec!["mass".into(), "wall".into(), "facing_deg".into(), "floor".into(), "sun_hours_per_day".into()]];
    for f in &r.facades {
        let facing = ((90.0 - (f.normal * 180.0) / std::f64::consts::PI) % 360.0 + 360.0) % 360.0;
        for (k, h) in f.floors.iter().enumerate() {
            rows.push(vec![csv_cell(&f.name), (f.edge + 1).to_string(), format!("{facing:.0}"), (k + 1).to_string(), format!("{h:.2}")]);
        }
    }
    let mut out: String = rows.iter().map(|r| r.join(",")).collect::<Vec<_>>().join("\n");
    out.push('\n');
    out
}

/// `groundCsv(result)`: one row per unmasked ground cell.
pub fn ground_csv(r: &SunResult) -> String {
    let g = &r.ground;
    let mut out = String::from("x,y,sun_hours_per_day\n");
    for j in 0..g.ny {
        for i in 0..g.nx {
            let Some(&h) = g.hours.get(j * g.nx + i) else { continue };
            if h >= 0.0 {
                out.push_str(&format!("{:.3},{:.3},{:.2}\n", g.x0 + (i as f64 + 0.5) * g.cell, g.y0 + (j as f64 + 0.5) * g.cell, h));
            }
        }
    }
    out
}

/// `runSunHours(input, { workers })` (sunhours-run.js): the days are dealt round-robin to up to `workers` jobs (default
/// one less than the cores, at most 4, at least 1; one day is one job), each runs `sun_hours` over its days and
/// `merge_results` puts the means together. Without a split (one day or no worker) it runs whole.
#[allow(clippy::too_many_arguments)]
pub fn run_sun_hours(
    masses: &[Value],
    terrain: Option<&Raster>,
    lat: f64,
    lon: f64,
    days: &[(String, f64)],
    step_min: f64,
    cell: Option<f64>,
    margin: Option<f64>,
    wall_step: Option<f64>,
    workers: Option<usize>,
) -> Result<SunResult, String> {
    let hw = std::thread::available_parallelism().map_or(2, |n| n.get());
    let want = workers.unwrap_or(hw.saturating_sub(1).max(1));
    let n = want.min(4).min(days.len());
    if n == 0 || days.len() < 2 {
        return sun_hours(masses, terrain, lat, lon, days, step_min, cell, margin, wall_step);
    }
    let mut chunks: Vec<Vec<(String, f64)>> = vec![Vec::new(); n];
    for (i, d) in days.iter().enumerate() {
        if let Some(c) = chunks.get_mut(i % n) {
            c.push(d.clone());
        }
    }
    let mut parts: Vec<SunResult> = Vec::new();
    for c in &chunks {
        if c.is_empty() {
            continue;
        }
        parts.push(sun_hours(masses, terrain, lat, lon, c, step_min, cell, margin, wall_step)?);
    }
    merge_results(&parts).ok_or_else(|| "no_masses".to_string())
}
