//! massing.js — building masses on a site (0.7 LC.1 M1/M2). A mass is a footprint, a number of floors and a floor
//! height: the early-design question "how much building fits here, and what does it do to the ground".
//!
//! mass = { id 'm…', name, pts: [{x, y}], floors (1–200), floorHeight, base: 'stepped' | 'podium' | 'cut',
//!          ground: 'eg' | 'fg', use, parcel: id | null }
//! The ground under the footprint is sampled on a grid inside it plus its corners; a spot off the surface counts as missing.

use crate::geo::P2;
use crate::i18n::t;
use crate::js::{J, Obj, fin, hypot, slice16, strip_controls, trim, usize_of};
use crate::re;
use crate::tr;
use crate::units::{fixed, grouped, unit_of};
use serde_json::{Value, json};

pub const BASES: [&str; 3] = ["stepped", "podium", "cut"];
pub const GROUNDS: [&str; 2] = ["eg", "fg"];
pub const MAX_FLOORS: f64 = 200.0;
pub const MAX_MASSES: usize = 500;

/// `FLOOR_HEIGHT` for a units string.
pub fn floor_height_default(units: &str) -> f64 {
    if units == "m" { 3.6 } else { 12.0 }
}

/// A mass.
#[derive(Clone, Debug, PartialEq)]
pub struct Mass {
    pub id: Option<String>,
    pub name: String,
    pub pts: Vec<P2>,
    pub floors: f64,
    pub floor_height: f64,
    pub base: String,
    pub ground: String,
    pub use_: String,
    pub parcel: Option<String>,
}
impl J for Mass {
    fn j(&self) -> Value {
        let mut o = Obj::new();
        o.put("id", &self.id);
        o.put("name", &self.name);
        o.put("pts", &self.pts);
        o.put("floors", self.floors);
        o.put("floorHeight", self.floor_height);
        o.put("base", &self.base);
        o.put("ground", &self.ground);
        o.put("use", &self.use_);
        o.put("parcel", &self.parcel);
        o.done()
    }
}

/// `signedArea(pts)` (geom2d.js): shoelace / 2, positive counter-clockwise.
pub fn signed_area(pts: &[P2]) -> f64 {
    let n = pts.len();
    let mut s = 0.0;
    for i in 0..n {
        let a = pts.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let b = pts.get((i + 1) % n.max(1)).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        s += a.x * b.y - a.y * b.x;
    }
    s / 2.0
}

fn clean_text(s: &str, n: usize) -> String {
    slice16(trim(&strip_controls(s, " ")), n)
}

/// `cleanMass(o, units)` (untrusted: the project file) → mass | null.
pub fn clean_mass(o: &Value, units: &str) -> Option<Mass> {
    if !o.is_object() {
        return None;
    }
    let raw = o.get("pts")?.as_array()?;
    let mut pts: Vec<P2> = Vec::new();
    for p in raw.iter().take(1000) {
        let Some(x) = fin(p.get("x")) else { continue };
        let Some(y) = fin(p.get("y")) else { continue };
        if !(x.abs() < 1e9 && y.abs() < 1e9) {
            continue;
        }
        pts.push(P2 { x, y });
    }
    if pts.len() < 3 || signed_area(&pts).abs() < 1e-9 {
        return None;
    }
    let fh = fin(o.get("floorHeight")).filter(|v| *v > 0.0 && *v < 1000.0).unwrap_or_else(|| floor_height_default(units));
    let floors = match fin(o.get("floors")) {
        Some(f) => crate::js::round(f).clamp(1.0, MAX_FLOORS),
        None => 3.0,
    };
    let id_s = crate::js::string_of(o.get("id"));
    let id_ok = crate::js::test(re!("^m\\d{1,16}$"), &id_s);
    let name = clean_text(&crate::js::string_or_empty(o.get("name")), 120);
    let base = o.get("base").and_then(Value::as_str).filter(|b| BASES.contains(b)).unwrap_or("stepped").to_string();
    let ground = o.get("ground").and_then(Value::as_str).filter(|g| GROUNDS.contains(g)).unwrap_or("eg").to_string();
    let parcel_s = crate::js::string_of(o.get("parcel"));
    let parcel = crate::js::test(re!("^r\\d{1,16}$"), &parcel_s).then_some(parcel_s);
    Some(Mass {
        id: id_ok.then_some(id_s),
        name: if name.is_empty() { tr!("ms.default") } else { name },
        pts,
        floors,
        floor_height: fh,
        base,
        ground,
        use_: clean_text(&crate::js::string_or_empty(o.get("use")), 60),
        parcel,
    })
}

/// `massArea(m)`.
pub fn mass_area(m: &Mass) -> f64 {
    signed_area(&m.pts).abs()
}
/// `massGfa(m)`.
pub fn mass_gfa(m: &Mass) -> f64 {
    mass_area(m) * m.floors
}
/// `massHeight(m)`.
pub fn mass_height(m: &Mass) -> f64 {
    m.floors * m.floor_height
}

/// `centroid(pts)`.
pub fn centroid(pts: &[P2]) -> P2 {
    let a = signed_area(pts);
    if a.abs() < 1e-12 {
        let n = pts.len().max(1) as f64;
        let sx = pts.iter().map(|p| p.x).sum::<f64>();
        let sy = pts.iter().map(|p| p.y).sum::<f64>();
        return P2 { x: sx / n, y: sy / n };
    }
    let mut cx = 0.0;
    let mut cy = 0.0;
    let n = pts.len();
    for i in 0..n {
        let p = pts.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let q = pts.get((i + 1) % n.max(1)).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let k = p.x * q.y - q.x * p.y;
        cx += (p.x + q.x) * k;
        cy += (p.y + q.y) * k;
    }
    P2 { x: cx / (6.0 * a), y: cy / (6.0 * a) }
}

/// Point in polygon (tin.js `pointInPoly`).
pub fn in_poly(x: f64, y: f64, pts: &[P2]) -> bool {
    let mut inside = false;
    let n = pts.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = pts.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let b = pts.get(j).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        if (a.y > y) != (b.y > y) && x < ((b.x - a.x) * (y - a.y)) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A ground sample `{ x, y, z, dA }`.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub d_a: f64,
}
/// The ground under a mass.
#[derive(Clone, Debug)]
pub struct Ground {
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub n: usize,
    pub missing: usize,
    pub cell_area: f64,
    pub samples: Vec<Sample>,
}
impl J for Ground {
    fn j(&self) -> Value {
        let ss: Vec<Value> = self.samples.iter().map(|s| json!({ "x": s.x, "y": s.y, "z": s.z, "dA": s.d_a })).collect();
        json!({ "min": self.min, "max": self.max, "mean": self.mean, "n": self.n, "missing": self.missing, "cellArea": self.cell_area, "samples": ss })
    }
}

/// `groundUnder(m, elevAt, { cells })`: elevations under the footprint; `elev` returns None off the surface.
pub fn ground_under(m: &Mass, elev: &dyn Fn(f64, f64) -> Option<f64>, cells: usize) -> Option<Ground> {
    let p = &m.pts;
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for q in p {
        x0 = x0.min(q.x);
        y0 = y0.min(q.y);
        x1 = x1.max(q.x);
        y1 = y1.max(q.y);
    }
    let nx = cells.max(1);
    let ny = nx;
    let nxf = nx as f64;
    let nyf = ny as f64;
    let dx = (x1 - x0) / nxf;
    let dy = (y1 - y0) / nyf;
    let mut samples: Vec<Sample> = Vec::new();
    let mut missing = 0usize;
    for j in 0..ny {
        for i in 0..nx {
            let x = x0 + (i as f64 + 0.5) * dx;
            let y = y0 + (j as f64 + 0.5) * dy;
            if !in_poly(x, y, p) {
                continue;
            }
            match elev(x, y) {
                Some(z) if z.is_finite() => samples.push(Sample { x, y, z, d_a: 0.0 }),
                _ => missing += 1,
            }
        }
    }
    let a = mass_area(m);
    let n = samples.len() + missing;
    let cell_area = if n > 0 { a / n as f64 } else { 0.0 };
    for s in &mut samples {
        s.d_a = cell_area;
    }
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut sum = 0.0;
    let mut w = 0usize;
    let corners: Vec<f64> = p.iter().filter_map(|q| elev(q.x, q.y)).filter(|z| z.is_finite()).collect();
    for s in &samples {
        min = min.min(s.z);
        max = max.max(s.z);
        sum += s.z;
        w += 1;
    }
    for z in &corners {
        min = min.min(*z);
        max = max.max(*z);
    }
    if w == 0 {
        if corners.is_empty() {
            return None;
        }
        let mean = corners.iter().sum::<f64>() / corners.len() as f64;
        return Some(Ground {
            min,
            max,
            mean,
            n: corners.len(),
            missing: p.len().saturating_sub(corners.len()),
            cell_area,
            samples: Vec::new(),
        });
    }
    Some(Ground { min, max, mean: sum / w as f64, n: w, missing, cell_area, samples })
}

/// `baseLevel(m, ground)`.
pub fn base_level(m: &Mass, ground: Option<&Ground>) -> f64 {
    let Some(g) = ground else { return 0.0 };
    match m.base.as_str() {
        "podium" => g.max,
        "cut" => g.min,
        _ => g.mean,
    }
}

/// `baseVolumes(m, ground, z0)` → (fill, cut).
pub fn base_volumes(ground: Option<&Ground>, z0: f64) -> (f64, f64) {
    let mut fill = 0.0;
    let mut cut = 0.0;
    if let Some(g) = ground {
        for s in &g.samples {
            if s.z < z0 {
                fill += (z0 - s.z) * s.d_a;
            } else {
                cut += (s.z - z0) * s.d_a;
            }
        }
    }
    (fill, cut)
}

/// A mass level `{ n, name, z, top, h }`.
pub fn levels(m: &Mass, z0: f64) -> Vec<Value> {
    let n = if m.floors.is_finite() && m.floors > 0.0 { usize_of(m.floors.min(MAX_FLOORS)).unwrap_or(0) } else { 0 };
    (0..n)
        .map(|i| {
            let k = i as f64;
            json!({ "n": i + 1, "name": t("ms.level", &[("n", (i + 1).into())]), "z": z0 + k * m.floor_height,
                "top": z0 + (k + 1.0) * m.floor_height, "h": m.floor_height })
        })
        .collect()
}

/// `setHeight(m, H)` → the nearest floor count (at least one, capped).
pub fn set_height(m: &Mass, h: f64) -> f64 {
    crate::js::round(h / m.floor_height).clamp(1.0, MAX_FLOORS)
}

/// `triangulate(pts)`: ear clipping of a simple polygon, any winding; indices, counter-clockwise.
pub fn triangulate(pts: &[P2]) -> Vec<usize> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area(pts) < 0.0 {
        idx.reverse();
    }
    let mut out: Vec<usize> = Vec::new();
    let cross = |a: usize, b: usize, c: usize| -> f64 {
        let pa = pts.get(a).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let pb = pts.get(b).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let pc = pts.get(c).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        (pb.x - pa.x) * (pc.y - pa.y) - (pb.y - pa.y) * (pc.x - pa.x)
    };
    let in_tri = |p: usize, a: usize, b: usize, c: usize| -> bool {
        cross(a, b, p) >= -1e-12 && cross(b, c, p) >= -1e-12 && cross(c, a, p) >= -1e-12
    };
    let mut guard = 0usize;
    let limit = n.saturating_mul(n);
    while idx.len() > 3 && guard < limit {
        guard += 1;
        let mut clipped = false;
        let m = idx.len();
        for k in 0..m {
            let a = idx.get((k + m - 1) % m).copied().unwrap_or(0);
            let b = idx.get(k).copied().unwrap_or(0);
            let c = idx.get((k + 1) % m).copied().unwrap_or(0);
            if cross(a, b, c) <= 1e-12 {
                continue;
            }
            let mut ear = true;
            for &p in &idx {
                if p == a || p == b || p == c {
                    continue;
                }
                if in_tri(p, a, b, c) {
                    ear = false;
                    break;
                }
            }
            if !ear {
                continue;
            }
            out.extend_from_slice(&[a, b, c]);
            idx.remove(k);
            clipped = true;
            break;
        }
        if !clipped {
            // a degenerate sliver: drop the flattest corner so the loop always ends
            let mut best = 0usize;
            let mut bv = f64::INFINITY;
            for k in 0..idx.len() {
                let m2 = idx.len();
                let a = idx.get((k + m2 - 1) % m2).copied().unwrap_or(0);
                let b = idx.get(k).copied().unwrap_or(0);
                let c = idx.get((k + 1) % m2).copied().unwrap_or(0);
                let v = cross(a, b, c).abs();
                if v < bv {
                    bv = v;
                    best = k;
                }
            }
            if best < idx.len() {
                idx.remove(best);
            }
        }
    }
    if idx.len() == 3 {
        let a = idx.first().copied().unwrap_or(0);
        let b = idx.get(1).copied().unwrap_or(0);
        let c = idx.get(2).copied().unwrap_or(0);
        if cross(a, b, c) > 1e-12 {
            out.extend_from_slice(&[a, b, c]);
        }
    }
    out
}

/// A mesh with absolute project coordinates.
#[derive(Clone, Debug)]
pub struct Mesh {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub indices: Vec<u32>,
}
impl J for Mesh {
    fn j(&self) -> Value {
        let pos: Vec<f64> = self.positions.iter().map(|v| f64::from(*v)).collect();
        let nor: Vec<f64> = self.normals.iter().map(|v| f64::from(*v)).collect();
        let ind: Vec<u64> = self.indices.iter().map(|v| u64::from(*v)).collect();
        json!({ "positions": pos, "normals": nor, "indices": ind })
    }
}

/// `massMesh(m, z0, zBottom)`: walls from zBottom up to the roof and the roof.
/// The JS returns Float32/Uint32 arrays; the casts are the conversion to the mesh's f32/u32 storage.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn mass_mesh(m: &Mass, z0: f64, z_bottom: f64) -> Mesh {
    let mut p: Vec<P2> = m.pts.clone();
    if signed_area(&p) < 0.0 {
        p.reverse();
    }
    let n = p.len();
    let top = z0 + mass_height(m);
    let bot = z_bottom.min(z0);
    let mut pos: Vec<f32> = Vec::new();
    let mut nor: Vec<f32> = Vec::new();
    let mut ind: Vec<u32> = Vec::new();
    for i in 0..n {
        let a = p.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let b = p.get((i + 1) % n.max(1)).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
        let l = hypot(b.x - a.x, b.y - a.y);
        if l < 1e-12 {
            continue;
        }
        let nx = (b.y - a.y) / l;
        let ny = -(b.x - a.x) / l;
        let k = (pos.len() / 3) as u32;
        pos.extend_from_slice(&[
            a.x as f32, a.y as f32, bot as f32, b.x as f32, b.y as f32, bot as f32, b.x as f32, b.y as f32, top as f32, a.x as f32,
            a.y as f32, top as f32,
        ]);
        for _ in 0..4 {
            nor.extend_from_slice(&[nx as f32, ny as f32, 0.0]);
        }
        ind.extend_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
    }
    let k0 = (pos.len() / 3) as u32;
    for q in &p {
        pos.extend_from_slice(&[q.x as f32, q.y as f32, top as f32]);
        nor.extend_from_slice(&[0.0, 0.0, 1.0]);
    }
    for i in triangulate(&p) {
        ind.push(k0 + i as u32);
    }
    Mesh { positions: pos, normals: nor, indices: ind }
}

/// `planItems(m, { units, unitPerMm })` → scene items on A-MASS.
pub fn plan_items(m: &Mass, units: &str, unit_per_mm: f64) -> Vec<Value> {
    let c = centroid(&m.pts);
    let u = unit_of(units);
    vec![
        json!({ "layer": "A-MASS", "kind": "poly", "pts": m.pts.j(), "closed": true }),
        json!({ "layer": "A-MASS-TEXT", "kind": "text", "x": c.x, "y": c.y + 1.6 * unit_per_mm, "rot": 0.0, "mm": 2.2,
            "align": "center", "middle": true, "text": m.name, "mask": true }),
        json!({ "layer": "A-MASS-TEXT", "kind": "text", "x": c.x, "y": c.y - 1.6 * unit_per_mm, "rot": 0.0, "mm": 1.8,
            "align": "center", "middle": true,
            "text": t("ms.plan.label", &[("floors", m.floors.into()), ("gfa", grouped(mass_gfa(m), 0).into()), ("area", u.area.into())]),
            "mask": true }),
    ]
}

/// `gfaText(m, units)`.
pub fn gfa_text(m: &Mass, units: &str) -> String {
    format!("{} {}", grouped(mass_gfa(m), 0), unit_of(units).area)
}
/// `heightText(m, units)`.
pub fn height_text(m: &Mass, units: &str) -> String {
    format!("{} {}", fixed(mass_height(m), 2), if units == "m" { "m" } else { "ft" })
}

/// The JSON of a mass list for the script runner (`mass.*` ops).
pub fn max_masses() -> usize {
    MAX_MASSES
}
