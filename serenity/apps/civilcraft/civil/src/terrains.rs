//! terrains.js — proposed terrains built from feature lines (0.12 SU.2115): a terrain's own lines and points, its exterior
//! and interior boundaries, `buildTerrain`, `clipRuns`, `cleanTerrain` and the project file's `terrains`.

use crate::geo::{P2, P3};
use crate::i18n::t;
use crate::js::{J, arr, fin, hypot, is_integer, slice16, string_of, strip_controls, trim, truthy};
use crate::points::Pt;
use crate::re;
use crate::terrain_objects::clean_objects;
use crate::tin::{Breakline, Surface, ZPt, build_surface, surface_from_faces};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const MAX_TERRAINS: usize = 200;
pub const TERRAIN_USES: [&str; 3] = ["design", "existing", "independent"];
const MAX_MEMBERS: usize = 5000;
const MAX_POINTS: usize = 200_000;

/// `useOf(tn)`.
pub fn use_of(tn: &Value) -> &'static str {
    match tn.get("use").and_then(Value::as_str) {
        Some("existing") => "existing",
        Some("independent") => "independent",
        _ => "design",
    }
}

fn fid(v: Option<&Value>) -> Option<String> {
    let s = crate::js::string_of(v);
    crate::js::test(re!(r"^f\d{1,16}$"), &s).then_some(s)
}
fn ids(a: Option<&Value>, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in arr(a).iter().take(max * 2) {
        if let Some(id) = fid(Some(x))
            && !out.contains(&id)
        {
            out.push(id);
        }
    }
    out.truncate(max);
    out
}
fn clean_name(s: &str) -> String {
    slice16(trim(&strip_controls(s, " ")), 120)
}

/// `cleanTerrain(obj)` (untrusted: the project file).
pub fn clean_terrain(o: Option<&Value>) -> Option<Value> {
    let o = o.filter(|o| o.is_object())?;
    let id_s = string_of(o.get("id"));
    let id = if crate::js::test(re!(r"^tn\d{1,16}$"), &id_s) { Some(Value::String(id_s)) } else { None };
    let name_raw = string_of(o.get("name"));
    let name = clean_name(&name_raw);
    let name = if name.is_empty() { t("tn.name.default", &[]) } else { name };
    let mut m = Map::new();
    m.insert("id".into(), id.unwrap_or(Value::Null));
    m.insert("name".into(), Value::String(name));
    m.insert("on".into(), Value::Bool(o.get("on") != Some(&Value::Bool(false))));
    if let Some(u) = o.get("use").and_then(Value::as_str).filter(|u| *u == "existing" || *u == "independent") {
        m.insert("use".into(), Value::String(u.to_string()));
    }
    m.insert("features".into(), Value::Array(ids(o.get("features"), MAX_MEMBERS).into_iter().map(Value::String).collect()));
    let mut pts: Vec<String> = Vec::new();
    for n in arr(o.get("points")).iter().take(MAX_POINTS) {
        let s = match n {
            Value::String(s) => slice16(s, 60),
            Value::Number(_) => slice16(&string_of(Some(n)), 60),
            _ => String::new(),
        };
        if !s.is_empty() && !pts.contains(&s) {
            pts.push(s);
        }
    }
    m.insert("points".into(), Value::Array(pts.into_iter().map(Value::String).collect()));
    m.insert("boundary".into(), fid(o.get("boundary")).map_or(Value::Null, Value::String));
    m.insert("holes".into(), Value::Array(ids(o.get("holes"), 500).into_iter().map(Value::String).collect()));
    if let Some(fl) = o.get("filters").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        let mut out: Vec<String> = Vec::new();
        for x in fl.iter().take(100) {
            let s = string_of(Some(x));
            if crate::js::test(re!(r"^tf\d{1,16}$"), &s) && !out.contains(&s) {
                out.push(s);
                if out.len() >= 50 {
                    break;
                }
            }
        }
        if !out.is_empty() {
            m.insert("filters".into(), Value::Array(out.into_iter().map(Value::String).collect()));
        }
    }
    let objs = clean_objects(o.get("objects"), 50);
    if !objs.is_empty() {
        m.insert("objects".into(), Value::Array(objs));
    }
    if o.get("contours") == Some(&Value::Bool(true)) {
        m.insert("contours".into(), Value::Bool(true));
    }
    if o.get("view3d") == Some(&Value::Bool(true)) {
        m.insert("view3d".into(), Value::Bool(true));
    }
    Some(Value::Object(m))
}

fn feature_pts(f: &Value) -> Vec<P3> {
    crate::geo::read_p3s(f.get("pts"))
}
fn ring_of(f: &Value) -> Vec<P3> {
    let pts = feature_pts(f);
    let closed = f.get("closed") == Some(&Value::Bool(true));
    let mut flat: Vec<P3> = crate::featureline::flatten_pts(&pts, closed).into_iter().map(|p| P3 { x: p.x, y: p.y, z: p.z }).collect();
    if flat.len() > 1 {
        flat.pop();
    }
    flat
}

/// `terrainData(tn, features, points, units)`: what a terrain is made of, read from the project's feature lines and points.
pub fn terrain_data(tn: &Value, features: &[Value], points: &[Pt], units: &str) -> Value {
    let by_id: HashMap<String, Value> =
        features.iter().filter_map(|f| f.get("id").and_then(Value::as_str).map(|id| (id.to_string(), f.clone()))).collect();
    let mut breaklines: Vec<Value> = Vec::new();
    let mut open: Vec<String> = Vec::new();
    let mut miss_f = 0usize;
    let mut seen: HashSet<String> = HashSet::new();
    let add = |id: &str, breaklines: &mut Vec<Value>, miss_f: &mut usize, seen: &mut HashSet<String>| {
        if seen.contains(id) {
            return;
        }
        seen.insert(id.to_string());
        let Some(f) = by_id.get(id) else {
            *miss_f += 1;
            return;
        };
        let pts = feature_pts(f);
        if pts.len() < 2 {
            *miss_f += 1;
            return;
        }
        if truthy(f.get("construction")) {
            return;
        }
        let closed = f.get("closed") == Some(&Value::Bool(true));
        let stroke = f.get("stroke").and_then(Value::as_f64).filter(|v| v.is_finite() && *v >= 0.0 && *v < 1e6);
        let st = crate::featureline::stroked_pts(&pts, closed, crate::featureline::stroke_of(stroke, units, None));
        breaklines.push(json!({ "name": f.get("name").cloned().unwrap_or(Value::Null), "feature": id,
            "pts": st.iter().map(|q| json!({ "x": q.x, "y": q.y, "z": q.z })).collect::<Vec<_>>() }));
    };
    let closed_ring = |id: &str, open: &mut Vec<String>| -> Option<Vec<P3>> {
        let f = by_id.get(id)?;
        if f.get("closed") != Some(&Value::Bool(true)) {
            open.push(f.get("name").and_then(Value::as_str).unwrap_or("").to_string());
            return None;
        }
        let r = ring_of(f);
        (r.len() >= 3).then_some(r)
    };
    let outer = tn.get("boundary").and_then(|b| b.as_str()).filter(|b| !b.is_empty()).and_then(|id| closed_ring(id, &mut open));
    if let Some(b) = tn.get("boundary").and_then(Value::as_str).filter(|b| !b.is_empty())
        && outer.is_some()
    {
        add(b, &mut breaklines, &mut miss_f, &mut seen);
    }
    let mut holes: Vec<Vec<P3>> = Vec::new();
    for h in arr(tn.get("holes")) {
        if let Some(id) = h.as_str()
            && !id.is_empty()
            && let Some(r) = closed_ring(id, &mut open)
        {
            holes.push(r);
            add(id, &mut breaklines, &mut miss_f, &mut seen);
        }
    }
    for f in arr(tn.get("features")) {
        if let Some(id) = f.as_str() {
            add(id, &mut breaklines, &mut miss_f, &mut seen);
        }
    }
    let want: HashSet<String> = arr(tn.get("points")).iter().map(|x| string_of(Some(x))).collect();
    let mut want = want;
    let mut pts_out: Vec<Value> = Vec::new();
    for p in points {
        if want.contains(&p.n)
            && let Some(z) = p.z.filter(|z| z.is_finite())
        {
            pts_out.push(json!({ "x": p.x, "y": p.y, "z": z }));
            want.remove(&p.n);
        }
    }
    json!({
        "breaklines": breaklines,
        "points": pts_out,
        "outer": outer.map(|r| r.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>()),
        "holes": holes.iter().map(|r| r.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "missing": { "features": miss_f, "points": want.len() },
        "open": open,
    })
}

/// A terrain's own surface and figures.
#[derive(Clone, Debug)]
pub struct TerrainBuild {
    pub surface: Option<Surface>,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
    pub outer: Option<Vec<P3>>,
    pub holes: Vec<Vec<P3>>,
    pub stats: Option<Value>,
    pub counts_features: usize,
    pub counts_points: usize,
    pub data: Value,
    /// the parts of a terrain made of design objects (empty unless joined from several pieces)
    pub parts: Vec<TerrainBuild>,
}
impl TerrainBuild {
    pub fn j(&self) -> Value {
        json!({
            "surface": self.surface.as_ref().map(crate::script_ops::surface_view),
            "problems": self.problems, "notes": self.notes,
            "outer": self.outer.as_ref().map(|r| r.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>()),
            "holes": self.holes.iter().map(|r| r.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "stats": self.stats,
            "counts": { "features": self.counts_features, "points": self.counts_points },
            "data": self.data,
        })
    }
}

fn pts_from_values(v: Option<&Value>) -> Vec<P3> {
    arr(v).iter().map(|p| P3 { x: crate::js::numf(p.get("x")), y: crate::js::numf(p.get("y")), z: crate::js::numf(p.get("z")) }).collect()
}

/// `buildTerrain(tn, features, points, units)`.
pub fn build_terrain(tn: &Value, features: &[Value], points: &[Pt], units: &str) -> TerrainBuild {
    let d = terrain_data(tn, features, points, units);
    let mut problems: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let outer = d.get("outer").filter(|o| o.is_array()).map(|o| pts_from_values(Some(o)));
    let holes: Vec<Vec<P3>> = arr(d.get("holes")).iter().map(|h| pts_from_values(Some(h))).collect();
    let mf = d.get("missing").and_then(|m| m.get("features")).and_then(Value::as_u64).unwrap_or(0);
    let mp = d.get("missing").and_then(|m| m.get("points")).and_then(Value::as_u64).unwrap_or(0);
    if mf > 0 {
        notes.push(t("tn.note.missing.features", &[("n", usize::try_from(mf).unwrap_or(0).into())]));
    }
    if mp > 0 {
        notes.push(t("tn.note.missing.points", &[("n", usize::try_from(mp).unwrap_or(0).into())]));
    }
    for name in arr(d.get("open")) {
        notes.push(t("tn.note.open", &[("name", string_of(Some(name)).into())]));
    }
    let bpts = arr(d.get("breaklines"));
    let n: usize = arr(d.get("points")).len() + bpts.iter().map(|b| arr(b.get("pts")).len()).sum::<usize>();
    let counts_features = bpts.len();
    let counts_points = arr(d.get("points")).len();
    if n < 3 {
        problems.push(t("tn.err.empty", &[]));
        return TerrainBuild {
            surface: None,
            problems,
            notes,
            outer,
            holes,
            stats: None,
            counts_features,
            counts_points,
            data: d,
            parts: Vec::new(),
        };
    }
    let zpts: Vec<ZPt> = arr(d.get("points"))
        .iter()
        .map(|p| ZPt {
            x: p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
            y: p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
            z: p.get("z").and_then(Value::as_f64),
        })
        .collect();
    let bl: Vec<Breakline> = bpts
        .iter()
        .map(|b| Breakline {
            name: b.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
            pts: pts_from_values(b.get("pts")),
            from_group: false,
        })
        .collect();
    let bnd: Option<Vec<P2>> = outer.as_ref().map(|o| o.iter().map(|p| P2 { x: p.x, y: p.y }).collect());
    let r = build_surface(&zpts, &bl, bnd.as_deref(), 0.0);
    let Some(mut surface) = r.surface else {
        if r.report.errors.is_empty() {
            problems.push(t("tn.err.flat", &[]));
        } else {
            problems.extend(r.report.errors.clone());
        }
        return TerrainBuild {
            surface: None,
            problems,
            notes,
            outer,
            holes,
            stats: None,
            counts_features,
            counts_points,
            data: d,
            parts: Vec::new(),
        };
    };
    notes.extend(r.report.notes.clone());
    if !holes.is_empty() {
        let (fp, ff) = surface.to_faces();
        let holes2: Vec<Vec<P2>> = holes.iter().map(|h| h.iter().map(|p| P2 { x: p.x, y: p.y }).collect()).collect();
        let in_hole = |x: f64, y: f64| holes2.iter().any(|h| crate::massing::in_poly(x, y, h));
        let faces: Vec<[u32; 3]> = ff
            .iter()
            .copied()
            .filter(|f| {
                let p = |i: usize| {
                    let idx = f.get(i).copied().and_then(|v| usize::try_from(v).ok()).unwrap_or(usize::MAX);
                    fp.get(idx).copied().unwrap_or(P3 { x: 0.0, y: 0.0, z: 0.0 })
                };
                let (a, b, c) = (p(0), p(1), p(2));
                !in_hole((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0)
            })
            .collect::<Vec<[u32; 3]>>();
        if faces.is_empty() {
            problems.push(t("tn.err.holes", &[]));
            return TerrainBuild {
                surface: None,
                problems,
                notes,
                outer,
                holes,
                stats: None,
                counts_features,
                counts_points,
                data: d,
                parts: Vec::new(),
            };
        }
        let faces_v: Vec<Vec<f64>> = faces.iter().map(|f| vec![f[0] as f64, f[1] as f64, f[2] as f64]).collect();
        let s2 = surface_from_faces(&fp.iter().map(|p| Some(*p)).collect::<Vec<_>>(), &faces_v);
        let Some(s2s) = s2.surface else {
            problems.extend(s2.report.errors.clone());
            return TerrainBuild {
                surface: None,
                problems,
                notes,
                outer,
                holes,
                stats: None,
                counts_features,
                counts_points,
                data: d,
                parts: Vec::new(),
            };
        };
        surface = s2s;
    }
    let outer = match outer {
        Some(o) => Some(o),
        None => Some(
            surface.hull().into_iter().map(|q| P3 { x: q.x, y: q.y, z: surface.elevation_at(q.x, q.y, 1e-6).unwrap_or(0.0) }).collect(),
        ),
    };
    let st = surface.stats();
    let stats = Some(
        json!({ "points": st.points, "triangles": st.triangles, "minZ": st.min_z, "maxZ": st.max_z, "area2d": st.area2d, "area3d": st.area3d }),
    );
    TerrainBuild {
        surface: Some(surface),
        problems,
        notes,
        outer,
        holes,
        stats,
        counts_features,
        counts_points,
        data: d,
        parts: Vec::new(),
    }
}

fn pull(r: Vec<P3>, d: f64, end: bool) -> Option<Vec<P3>> {
    if d <= 0.0 {
        return Some(r);
    }
    let mut p = if end { r.iter().rev().copied().collect::<Vec<_>>() } else { r };
    let mut left = d;
    while p.len() >= 2 {
        let (Some(&a), Some(&b)) = (p.first(), p.get(1)) else { break };
        let l = hypot(b.x - a.x, b.y - a.y);
        if l > left {
            let u = left / l;
            if let Some(slot) = p.first_mut() {
                *slot = P3 { x: a.x + (b.x - a.x) * u, y: a.y + (b.y - a.y) * u, z: a.z + (b.z - a.z) * u };
            }
            if end {
                p.reverse();
            }
            return Some(p);
        }
        left -= l;
        p.remove(0);
    }
    None
}

/// `clipRuns(pts, rings, keep, back)`: a polyline cut where it crosses the rings; the stretches `keep` accepts.
pub fn clip_runs(pts: &[P3], rings: &[Vec<P3>], keep: &dyn Fn(f64, f64) -> bool, back: f64) -> Vec<Vec<P3>> {
    let mut runs: Vec<Vec<P3>> = Vec::new();
    let mut run: Vec<P3> = Vec::new();
    let mut run_cut = false;
    let flush = |runs: &mut Vec<Vec<P3>>, run: &mut Vec<P3>, run_cut: &mut bool, cut_end: bool| {
        if run.len() >= 2 {
            let mut r = run.clone();
            if back > 0.0 {
                let r1 = pull(r.clone(), if *run_cut { back } else { 0.0 }, false);
                if let Some(r1) = r1 {
                    r = pull(r1, if cut_end { back } else { 0.0 }, true).unwrap_or_default();
                } else {
                    r = Vec::new();
                }
            }
            if r.len() >= 2 {
                runs.push(r);
            }
        }
        run.clear();
        *run_cut = false;
    };
    for i in 1..pts.len() {
        let (Some(a), Some(b)) = (pts.get(i - 1).copied(), pts.get(i).copied()) else { continue };
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        if !(hypot(dx, dy) > 1e-12) {
            continue;
        }
        let mut us: Vec<f64> = vec![0.0, 1.0];
        for r in rings {
            let n = r.len();
            for j in 0..n {
                let (Some(c), Some(d)) = (r.get(j).copied(), r.get((j + 1) % n).copied()) else { continue };
                let ex = d.x - c.x;
                let ey = d.y - c.y;
                let den = dx * ey - dy * ex;
                if den.abs() < 1e-15 {
                    continue;
                }
                let u = ((c.x - a.x) * ey - (c.y - a.y) * ex) / den;
                let v = ((c.x - a.x) * dy - (c.y - a.y) * dx) / den;
                if u > 1e-12 && u < 1.0 - 1e-12 && (-1e-12..=1.0 + 1e-12).contains(&v) {
                    us.push(u);
                }
            }
        }
        us.sort_by(|m, n| m.partial_cmp(n).unwrap_or(std::cmp::Ordering::Equal));
        for k in 1..us.len() {
            let (Some(&u0), Some(&u1)) = (us.get(k - 1), us.get(k)) else { continue };
            if u1 - u0 < 1e-12 {
                continue;
            }
            let um = (u0 + u1) / 2.0;
            let at = |u: f64| P3 { x: a.x + dx * u, y: a.y + dy * u, z: a.z + (b.z - a.z) * u };
            if !keep(a.x + dx * um, a.y + dy * um) {
                flush(&mut runs, &mut run, &mut run_cut, true);
                continue;
            }
            if run.is_empty() {
                run.push(if u0 == 0.0 { a } else { at(u0) });
                run_cut = u0 != 0.0;
            }
            run.push(if u1 == 1.0 { b } else { at(u1) });
        }
    }
    flush(&mut runs, &mut run, &mut run_cut, false);
    runs
}

const GAP: f64 = 0.05;

fn near_ring(p: &P3, poly: &[P3], tol: f64) -> bool {
    let n = poly.len();
    for i in 0..n {
        let (Some(&a), Some(&b)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let l = dx * dx + dy * dy;
        let u = if l != 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        if hypot(p.x - a.x - dx * u, p.y - a.y - dy * u) <= tol {
            return true;
        }
    }
    false
}

/// A closed ring moved `d` toward its inside (mitred corners; a corner sharper than about 12° is left out).
fn inset_ring(r: &[P3], d: f64) -> Vec<P2> {
    let mut a2 = 0.0;
    let n = r.len();
    for i in 0..n {
        let (Some(p), Some(q)) = (r.get(i).copied(), r.get((i + 1) % n).copied()) else { continue };
        a2 += p.x * q.y - q.x * p.y;
    }
    let sg = if a2 >= 0.0 { 1.0 } else { -1.0 };
    let mut out: Vec<P2> = Vec::new();
    if n == 0 {
        return out;
    }
    for i in 0..n {
        let (Some(a), Some(p), Some(b)) = (r.get((i + n - 1) % n).copied(), r.get(i).copied(), r.get((i + 1) % n).copied()) else {
            continue;
        };
        let l1 = hypot(p.x - a.x, p.y - a.y);
        let l2 = hypot(b.x - p.x, b.y - p.y);
        if !(l1 > 1e-12) || !(l2 > 1e-12) {
            continue;
        }
        let n1 = P2 { x: (-(p.y - a.y) / l1) * sg, y: ((p.x - a.x) / l1) * sg };
        let n2 = P2 { x: (-(b.y - p.y) / l2) * sg, y: ((b.x - p.x) / l2) * sg };
        let (bx, by) = (n1.x + n2.x, n1.y + n2.y);
        let bl = hypot(bx, by);
        if bl < 0.2 {
            continue;
        }
        let c = (bx * n1.x + by * n1.y) / bl;
        out.push(P2 { x: p.x + (bx / bl) * (d / c), y: p.y + (by / bl) * (d / c) });
    }
    out
}

/// One part of a terrain laid in: the piece of the proposed surface it replaces.
fn piece_patch(tn: &Value, b: &TerrainBuild, surf: &Surface) -> Option<crate::grading::Patch> {
    let bs = b.surface.as_ref()?;
    let outer = b.outer.as_ref()?;
    if outer.len() < 3 {
        return None;
    }
    let holes = &b.holes;
    let outer_xy: Vec<P2> = outer.iter().map(|p| P2 { x: p.x, y: p.y }).collect();
    let hole_xy: Vec<Vec<P2>> = holes.iter().map(|h| h.iter().map(|p| P2 { x: p.x, y: p.y }).collect()).collect();
    let in_outer = |x: f64, y: f64| crate::massing::in_poly(x, y, &outer_xy);
    let in_hole = |x: f64, y: f64| hole_xy.iter().any(|h| crate::massing::in_poly(x, y, h));
    let keep_t = |x: f64, y: f64| in_outer(x, y) && !in_hole(x, y);
    let (fp, _ff) = bs.to_faces();
    let points: Vec<P3> = fp
        .iter()
        .copied()
        .filter(|p| {
            (in_outer(p.x, p.y) || near_ring(p, outer, 1e-6)) && (!in_hole(p.x, p.y) || holes.iter().any(|h| near_ring(p, h, 1e-6)))
        })
        .collect();
    let name = tn.get("name").and_then(Value::as_str).unwrap_or("");
    let mut bls: Vec<Breakline> = Vec::new();
    for ring in std::iter::once(outer).chain(holes.iter()) {
        let mut pts = ring.clone();
        if let Some(f) = pts.first().copied() {
            pts.push(f);
        }
        bls.push(Breakline { name: name.to_string(), pts, from_group: false });
    }
    let boundary = tn.get("boundary").and_then(Value::as_str).unwrap_or("");
    let hole_ids: Vec<String> = arr(tn.get("holes")).iter().map(|x| crate::js::string_of(Some(x))).collect();
    let rings: Vec<Vec<P3>> = std::iter::once(outer.clone()).chain(holes.iter().cloned()).collect();
    for b0 in arr(b.data.get("breaklines")) {
        let fid = b0.get("feature").and_then(Value::as_str).unwrap_or("");
        if !fid.is_empty() && (fid == boundary || hole_ids.iter().any(|h| h == fid)) {
            continue;
        }
        let pts = crate::geo::read_p3s(b0.get("pts"));
        for r in clip_runs(&pts, &rings, &keep_t, 0.0) {
            bls.push(Breakline { name: b0.get("name").and_then(Value::as_str).unwrap_or("").to_string(), pts: r, from_group: false });
        }
    }
    let mut points = points;
    for h in holes {
        let r: Vec<P3> = inset_ring(h, GAP)
            .iter()
            .filter_map(|q| surf.elevation_at(q.x, q.y, 1e-6).map(|z| P3 { x: q.x, y: q.y, z }))
            .filter(|q| {
                holes.iter().any(|hh| crate::massing::in_poly(q.x, q.y, &hh.iter().map(|p| P2 { x: p.x, y: p.y }).collect::<Vec<_>>()))
            })
            .collect();
        if r.len() >= 3 {
            let mut pts = r.clone();
            if let Some(f) = r.first().copied() {
                pts.push(f);
            }
            bls.push(Breakline { name: name.to_string(), pts, from_group: false });
        } else {
            points.extend(r);
        }
    }
    Some(crate::grading::Patch {
        problems: Vec::new(),
        region: Some(outer.iter().map(|p| P3 { x: p.x, y: p.y, z: p.z }).collect()),
        points,
        breaklines: bls,
        info: json!({ "poly": outer.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect::<Vec<_>>(), "terrain": true, "holes": holes.len(), "stats": b.stats }),
        holes: holes.clone(),
        base_gap: GAP,
        more: Vec::new(),
        clip_rings: None,
    })
}

/// `terrainItem(tn, getBuilt).patch(surface)`: the terrain laid into the proposed surface inside its outer edge.
pub fn terrain_patch(tn: &Value, b: &TerrainBuild, surf: &Surface) -> crate::grading::Patch {
    let pieces: Vec<&TerrainBuild> = if b.parts.is_empty() { vec![b] } else { b.parts.iter().collect() };
    let mut patches: Vec<crate::grading::Patch> = pieces.iter().filter_map(|p| piece_patch(tn, p, surf)).collect();
    if patches.is_empty() {
        return crate::grading::Patch {
            problems: if b.problems.is_empty() { vec![t("tn.err.empty", &[])] } else { b.problems.clone() },
            region: None,
            points: Vec::new(),
            breaklines: Vec::new(),
            info: json!({ "terrain": true }),
            ..Default::default()
        };
    }
    let mut main = patches.remove(0);
    main.more = patches;
    main
}

/// `terrainDeps(state, pointsVersion)`: what the terrains depend on (for the project's memo keys).
pub fn terrain_deps(state: &Value, points_version: u64) -> String {
    let t_list = arr(state.get("terrains"));
    if t_list.is_empty() {
        return String::new();
    }
    let mut used: HashSet<String> = HashSet::new();
    for tn in t_list {
        for k in ["features", "holes"] {
            for x in arr(tn.get(k)) {
                if let Some(s) = x.as_str() {
                    used.insert(s.to_string());
                }
            }
        }
        if let Some(b) = tn.get("boundary").and_then(Value::as_str) {
            used.insert(b.to_string());
        }
    }
    let mut deps = Vec::new();
    for tn in t_list {
        let mut o = tn.as_object().cloned().unwrap_or_default();
        for k in ["contours", "view3d", "filters"] {
            o.shift_remove(k);
        }
        deps.push(Value::Object(o));
    }
    let feats: Vec<Value> = arr(state.get("features"))
        .iter()
        .filter(|f| f.get("id").and_then(Value::as_str).is_some_and(|id| used.contains(id)))
        .map(|f| json!([f.get("id"), f.get("pts"), f.get("closed"), f.get("stroke")]))
        .collect();
    let any_pts = t_list.iter().any(|tn| !arr(tn.get("points")).is_empty());
    let v = json!([deps, feats, state.get("units"), if any_pts { crate::js::jnum(points_version as f64) } else { json!(0) }]);
    crate::project::js_stringify(&v)
}

/// `existingTerrains()`: the terrains that are on with the use "added to existing ground" and something of their own.
pub fn existing_terrains(state: &Value) -> Vec<Value> {
    arr(state.get("terrains"))
        .iter()
        .filter(|tn| {
            tn.get("on") != Some(&Value::Bool(false))
                && use_of(tn) == "existing"
                && (!arr(tn.get("features")).is_empty() || !arr(tn.get("points")).is_empty() || crate::js::truthy(tn.get("boundary")))
        })
        .cloned()
        .collect()
}

/// A joined terrain shape as the `TerrainBuild` of `terrainBuilt`.
fn build_from_shape(shape: crate::terrain_objects::TerrainShape) -> TerrainBuild {
    TerrainBuild {
        surface: shape.surface,
        problems: shape.problems,
        notes: shape.notes,
        outer: shape.outer,
        holes: shape.holes,
        stats: shape.stats,
        counts_features: shape.counts_features,
        counts_points: shape.counts_points,
        data: json!({ "breaklines": shape.data_breaklines, "points": shape.data_points }),
        parts: shape.parts.into_iter().map(build_from_shape).collect(),
    }
}

/// A TerrainBuild as a terrain object's shape (the inverse of `build_from_shape`).
fn shape_from_build(b: TerrainBuild, object: Option<Value>) -> crate::terrain_objects::TerrainShape {
    crate::terrain_objects::TerrainShape {
        surface: b.surface,
        problems: b.problems,
        notes: b.notes,
        outer: b.outer,
        holes: b.holes,
        stats: b.stats,
        counts_features: b.counts_features,
        counts_points: b.counts_points,
        data_breaklines: arr(b.data.get("breaklines")).to_vec(),
        data_points: arr(b.data.get("points")).to_vec(),
        object,
        gone: false,
        parts: b.parts.into_iter().map(|p| shape_from_build(p, None)).collect(),
        clipped: false,
    }
}

/// `installTerrains`'s project methods.
impl crate::project::Project {
    /// `terrainBuilt(tn)`: its own lines and points, and its design objects as parts (0.13 FX.778).
    pub fn terrain_built(&mut self, tn: &Value) -> TerrainBuild {
        if !arr(tn.get("objects")).is_empty() {
            let own = !arr(tn.get("features")).is_empty()
                || !arr(tn.get("points")).is_empty()
                || crate::js::truthy(tn.get("boundary"))
                || !arr(tn.get("holes")).is_empty();
            let lines = if own {
                let feats = arr(self.state.get("features"));
                let pts: Vec<Pt> = if arr(tn.get("points")).is_empty() { Vec::new() } else { self.points.clone() };
                let units = self.units().to_string();
                Some(build_terrain(tn, feats, &pts, &units))
            } else {
                None
            };
            let shape = self.joined_build(tn, lines);
            return build_from_shape(shape);
        }
        let feats = arr(self.state.get("features"));
        let pts: Vec<Pt> = if arr(tn.get("points")).is_empty() { Vec::new() } else { self.points.clone() };
        build_terrain(tn, feats, &pts, self.units())
    }
    /// Every design object a terrain can be made of, in grading order (0.13 FX.778; pads here; corridors / groups
    /// await their modules).
    pub fn design_objects(&self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        for p in arr(self.state.get("pads")) {
            if arr(p.get("pts")).len() < 3 {
                continue;
            }
            out.push(json!({ "kind": "pad", "id": p.get("id").cloned().unwrap_or(Value::Null), "name": crate::js::string_or_empty(p.get("name")) }));
        }
        for a in arr(self.state.get("alignments")) {
            if !a.get("corridor").and_then(|c| c.get("on")).is_some_and(|v| crate::js::truthy(Some(v))) {
                continue;
            }
            out.push(json!({ "kind": "corridor", "id": a.get("id").cloned().unwrap_or(Value::Null), "name": crate::js::string_or_empty(a.get("name")) }));
        }
        for g in arr(self.state.get("featureGroups")) {
            out.push(json!({ "kind": "group", "id": g.get("id").cloned().unwrap_or(Value::Null), "name": crate::js::string_or_empty(g.get("name")) }));
        }
        out
    }
    /// `groupBuilt(g)`: a group's own surface and figures, with the lines of its template members (feature-templates.js).
    pub fn group_built(&mut self, g: &Value) -> TerrainBuild {
        let units = self.units().to_string();
        let eg = self.eg();
        let (g2, st2) = crate::feature_templates::group_with_template_lines(&self.state, &units, eg.surface.as_ref(), g);
        crate::feature_groups::group_built(&st2, &self.points, &units, &g2)
    }
    /// `groupOutline(id)`: a group's outline in plan, or None.
    pub fn group_outline(&self, id: &str) -> Option<Vec<Value>> {
        crate::feature_groups::group_outline(&self.state, &self.points, self.units(), id)
    }
    /// `terrainsOfObject(kind, id)`.
    pub fn terrains_of_object(&self, kind: &str, id: &str) -> Vec<Value> {
        arr(self.state.get("terrains"))
            .iter()
            .filter(|tn| {
                arr(tn.get("objects"))
                    .iter()
                    .any(|o| o.get("kind").and_then(Value::as_str) == Some(kind) && o.get("id").and_then(Value::as_str) == Some(id))
            })
            .cloned()
            .collect()
    }
    /// `proposedFromTerrains()`.
    pub fn proposed_from_terrains(&self) -> bool {
        self.state.get("proposedFrom").and_then(Value::as_str) == Some("terrains")
    }
    /// With `proposedFrom = 'terrains'`: the design objects in no terrain that is on (so not in the proposed surface).
    pub fn objects_outside_terrains(&self) -> Vec<Value> {
        if !self.proposed_from_terrains() {
            return Vec::new();
        }
        let mut held: Vec<String> = Vec::new();
        for tn in arr(self.state.get("terrains")) {
            if tn.get("on") == Some(&Value::Bool(false)) || !matches!(use_of(tn), "design") {
                continue;
            }
            for o in arr(tn.get("objects")) {
                held.push(format!(
                    "{}:{}",
                    o.get("kind").and_then(Value::as_str).unwrap_or(""),
                    o.get("id").and_then(Value::as_str).unwrap_or("")
                ));
            }
        }
        self.design_objects()
            .into_iter()
            .filter(|o| {
                !held.contains(&format!(
                    "{}:{}",
                    o.get("kind").and_then(Value::as_str).unwrap_or(""),
                    o.get("id").and_then(Value::as_str).unwrap_or("")
                ))
            })
            .collect()
    }
    /// `objectPart(kind, id)`: a design object's own graded surface (pads and corridor alignments here; feature
    /// groups await their module).
    pub fn object_part(&mut self, kind: &str, id: &str) -> crate::terrain_objects::TerrainShape {
        use crate::terrain_objects::TerrainShape;
        if kind == "group" {
            let Some(g) = arr(self.state.get("featureGroups")).iter().find(|g| g.get("id").and_then(Value::as_str) == Some(id)).cloned()
            else {
                return TerrainShape::failed(
                    Some(json!({ "kind": kind, "id": id, "name": id })),
                    vec![t("tn.obj.gone", &[("id", id.into())])],
                );
            };
            let name = crate::js::string_or_empty(g.get("name"));
            let b = crate::feature_groups::group_built(&self.state, &self.points, self.units(), &g);
            if b.surface.is_none() {
                let problems = if b.problems.is_empty() { vec![t("tn.err.empty", &[])] } else { b.problems };
                return TerrainShape::failed(Some(json!({ "kind": "group", "id": id, "name": name })), problems);
            }
            return shape_from_build(b, Some(json!({ "kind": "group", "id": id, "name": name })));
        }
        let (obj, name) = match kind {
            "pad" => {
                let Some(pv) = arr(self.state.get("pads")).iter().find(|p| p.get("id").and_then(Value::as_str) == Some(id)).cloned() else {
                    return TerrainShape::failed(
                        Some(json!({ "kind": kind, "id": id, "name": id })),
                        vec![t("tn.obj.gone", &[("id", id.into())])],
                    );
                };
                let name = crate::js::string_or_empty(pv.get("name"));
                (json!({ "kind": "pad", "id": id, "name": name, "raw": pv }), name)
            }
            "corridor" => {
                let Some(av) = arr(self.state.get("alignments")).iter().find(|a| a.get("id").and_then(Value::as_str) == Some(id)).cloned()
                else {
                    return TerrainShape::failed(
                        Some(json!({ "kind": kind, "id": id, "name": id })),
                        vec![t("tn.obj.gone", &[("id", id.into())])],
                    );
                };
                let name = crate::js::string_or_empty(av.get("name"));
                (json!({ "kind": "corridor", "id": id, "name": name, "raw": av }), name)
            }
            _ => {
                return TerrainShape::failed(Some(json!({ "kind": kind, "id": id })), vec![format!("{kind} objects are not ported yet")]);
            }
        };
        let obj_out = json!({ "kind": obj.get("kind").cloned().unwrap_or(Value::Null), "id": id, "name": name });
        let eg = self.eg();
        let Some(base) = eg.surface.as_ref() else {
            return TerrainShape::failed(Some(obj_out), vec![t("tn.obj.noground", &[("name", name.clone().into())])]);
        };
        let units = self.units().to_string();
        let raw = obj.get("raw").cloned().unwrap_or(Value::Null);
        let pt = if kind == "pad" {
            let Some(pad) = crate::project::Project::pad_from_value(&raw, &units) else {
                return TerrainShape::failed(Some(obj_out), vec![t("tn.obj.nosurface", &[("name", name.clone().into())])]);
            };
            crate::grading::pad_patch(base, &pad)
        } else {
            let al = self.alignment(&raw);
            if !al.ok() {
                return TerrainShape::failed(Some(obj_out), vec![t("tn.obj.nosurface", &[("name", name.clone().into())])]);
            }
            let prof = self.design_profile(&raw);
            let asm = crate::corridor::read_assembly(raw.get("corridor").unwrap_or(&Value::Null), &units);
            crate::corridor::corridor_patch(base, Some(&al), Some(&prof), &asm).patch
        };
        let Some(region) = pt.region.clone().filter(|r| r.len() >= 3 && pt.problems.is_empty()) else {
            let problems = if pt.problems.is_empty() { vec![t("tn.obj.nosurface", &[("name", name.clone().into())])] } else { pt.problems };
            return TerrainShape::failed(Some(obj_out), problems);
        };
        let bls: Vec<Breakline> = pt.breaklines.iter().filter(|b| b.pts.len() >= 2).cloned().collect();
        let zpts: Vec<ZPt> = pt.points.iter().map(|p| ZPt { x: p.x, y: p.y, z: Some(p.z) }).collect();
        let boundary: Vec<P2> = region.iter().map(|p| P2 { x: p.x, y: p.y }).collect();
        let r = build_surface(&zpts, &bls, Some(&boundary), 0.0);
        let Some(sf) = r.surface else {
            let problems = if r.report.errors.is_empty() { vec![t("tn.err.flat", &[])] } else { r.report.errors };
            return TerrainShape::failed(Some(obj_out), problems);
        };
        let outer: Vec<P3> = region
            .iter()
            .map(|p| P3 { x: p.x, y: p.y, z: if p.z.is_finite() { p.z } else { sf.elevation_at(p.x, p.y, 1e-6).unwrap_or(0.0) } })
            .collect();
        let stats_json = {
            let st = sf.stats();
            json!({ "points": st.points, "triangles": st.triangles, "minZ": st.min_z, "maxZ": st.max_z, "area2d": st.area2d, "area3d": st.area3d })
        };
        TerrainShape {
            surface: Some(sf),
            problems: Vec::new(),
            notes: r.report.notes,
            outer: Some(outer),
            holes: Vec::new(),
            stats: Some(stats_json),
            counts_features: bls.len(),
            counts_points: zpts.len(),
            data_breaklines: bls
                .iter()
                .map(
                    |b| json!({ "name": b.name, "pts": b.pts.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>() }),
                )
                .collect(),
            data_points: Vec::new(),
            object: Some(obj_out),
            gone: false,
            parts: Vec::new(),
            clipped: false,
        }
    }
    /// `joinedBuild(tn, linesBuild)`: its own lines (if any) and each object, as parts of one terrain.
    pub fn joined_build(&mut self, tn: &Value, lines: Option<TerrainBuild>) -> crate::terrain_objects::TerrainShape {
        use crate::terrain_objects::{TerrainShape, join_parts};
        let mut parts: Vec<TerrainShape> = Vec::new();
        let mut problems: Vec<String> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        if let Some(lb) = lines {
            if let Some(s) = lb.surface.clone() {
                let bls = arr(lb.data.get("breaklines")).to_vec();
                parts.push(TerrainShape {
                    surface: Some(s),
                    problems: lb.problems.clone(),
                    notes: lb.notes.clone(),
                    outer: lb.outer.clone(),
                    holes: lb.holes.clone(),
                    stats: lb.stats.clone(),
                    counts_features: lb.counts_features,
                    counts_points: lb.counts_points,
                    data_breaklines: bls,
                    data_points: arr(lb.data.get("points")).to_vec(),
                    object: None,
                    gone: false,
                    parts: Vec::new(),
                    clipped: false,
                });
            } else {
                let own = lb.counts_features > 0 || lb.counts_points > 0 || crate::js::truthy(tn.get("boundary"));
                if own {
                    problems.extend(lb.problems.clone());
                }
            }
            notes.extend(lb.notes);
        }
        for o in arr(tn.get("objects")) {
            let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
            let id = o.get("id").and_then(Value::as_str).unwrap_or("");
            let mut p = self.object_part(kind, id);
            if p.surface.is_some() {
                if p.parts.len() > 1 && p.clipped {
                    let ps = std::mem::take(&mut p.parts);
                    parts.extend(ps);
                } else {
                    parts.push(p);
                }
            } else if p.gone {
                if let Some(f) = p.problems.first() {
                    notes.push(f.clone());
                }
            } else {
                let name = p.object.as_ref().and_then(|o| o.get("name")).and_then(Value::as_str).unwrap_or("").to_string();
                for w in &p.problems {
                    problems.push(if name.is_empty() { w.clone() } else { format!("{name}: {w}") });
                }
            }
        }
        if parts.is_empty() {
            let mut b = join_parts(Vec::new(), problems.clone(), notes);
            if !problems.is_empty() {
                b.problems = problems;
            }
            return b;
        }
        if !problems.is_empty() {
            notes.extend(problems);
        }
        join_parts(parts, Vec::new(), notes)
    }
    /// `terrainOwnBuilt(tn)`: a terrain's own surface from its lines and points only (never its design objects).
    pub fn terrain_own_built(&self, tn: &Value) -> TerrainBuild {
        let mut own = tn.clone();
        if let Some(o) = own.as_object_mut() {
            o.shift_remove("objects");
        }
        let feats = arr(self.state.get("features"));
        let pts: Vec<Pt> = if arr(tn.get("points")).is_empty() { Vec::new() } else { self.points.clone() };
        build_terrain(&own, feats, &pts, self.units())
    }
    /// `layExistingTerrains(base, basePts, baseBl, build)`: the "added to existing ground" terrains laid into the
    /// existing ground, each inside its outer edge as a design terrain is laid into the proposed surface.
    pub fn lay_existing_terrains(&mut self, base: crate::tin::Built) -> crate::tin::Built {
        let ts = existing_terrains(&self.state);
        if ts.is_empty() {
            return base;
        }
        let Some(base_s) = base.surface.as_ref() else { return base };
        let as_tin = self.has_tin_for_terrains();
        let (base_pts, base_bl): (Vec<crate::tin::ZPt>, Vec<crate::tin::Breakline>) = if as_tin {
            (base_s.to_faces().0.iter().map(|p| crate::tin::ZPt { x: p.x, y: p.y, z: Some(p.z) }).collect(), Vec::new())
        } else {
            (Self::zpts_for_terrains(&self.eg_points()), self.eg_breaklines())
        };
        let bnd = if as_tin { None } else { self.boundary_for_terrains() };
        let me = if as_tin { 0.0 } else { self.max_edge_for_terrains() };
        let build = |pts: &[crate::tin::ZPt], bls: &[crate::tin::Breakline]| crate::tin::build_surface(pts, bls, bnd.as_deref(), me);
        let mut items: Vec<(String, crate::grading::Item)> = Vec::new();
        for tn in &ts {
            let built = self.terrain_own_built(tn);
            let name = tn.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let t = tn.clone();
            items.push((name, crate::grading::Item::Patch(Box::new(move |surf: &Surface| terrain_patch(&t, &built, surf)))));
        }
        let r = crate::grading::graded_surface(base_s, &base_pts, &base_bl, &items, &build);
        drop(items);
        let Some(surface) = r.surface else { return base };
        let mut report = base.report;
        report.notes.extend(r.notes);
        crate::tin::Built { surface: Some(surface), report }
    }

    /// The terrains that are on and laid into the design (use 'design').
    pub fn terrain_list(&self) -> Vec<Value> {
        arr(self.state.get("terrains")).to_vec()
    }
    /// `terrainContours(tn)`: a terrain's own contours at the display interval.
    pub fn terrain_contours(&mut self, tn: &Value) -> Vec<Value> {
        let interval = crate::js::number_or0(self.state.get("display").and_then(|d| d.get("interval")));
        if !(interval > 0.0) {
            return Vec::new();
        }
        let b = self.terrain_built(tn);
        let Some(s) = b.surface else { return Vec::new() };
        s.contours(interval, 0.0, 2000.0).map(|c| c.iter().map(|x| x.j()).collect()).unwrap_or_default()
    }
    /// `terrainViews3d()`: the terrains shown in the 3D view on their own (surface + contours).
    pub fn terrain_views3d(&mut self) -> Vec<Value> {
        let list: Vec<Value> =
            arr(self.state.get("terrains")).iter().filter(|tn| tn.get("view3d") == Some(&Value::Bool(true))).cloned().collect();
        let mut out: Vec<Value> = Vec::new();
        for tn in list {
            let b = self.terrain_built(&tn);
            let Some(s) = b.surface else { continue };
            let contours = self.terrain_contours(&tn);
            out.push(json!({ "id": tn.get("id").cloned().unwrap_or(Value::Null), "name": tn.get("name").cloned().unwrap_or(Value::Null),
                "surface": crate::script_ops::surface_view(&s), "contours": contours }));
        }
        out
    }
    /// `terrainTriangleItems(tag)`: the triangle edges (plan items) of the terrains that are on and not already inside
    /// the surface the plan shows.
    pub fn terrain_triangle_items(&mut self, tag: &str) -> Vec<Value> {
        let list: Vec<Value> = arr(self.state.get("terrains")).to_vec();
        let mut out: Vec<Value> = Vec::new();
        for tn in list {
            let u = use_of(&tn);
            if tn.get("on") == Some(&Value::Bool(false)) || u == "existing" || (tag == "fg" && u == "design") {
                continue;
            }
            let b = self.terrain_built(&tn);
            let Some(s) = b.surface else { continue };
            let e = s.edges();
            let mut i = 0;
            while i + 1 < e.len() {
                let (Some(&ea), Some(&ec)) = (e.get(i), e.get(i + 1)) else { break };
                let a = usize::try_from(ea).unwrap_or(usize::MAX);
                let c = usize::try_from(ec).unwrap_or(usize::MAX);
                let (pa, pc) = (s.x.g(a), s.y.g(a));
                let (pb, pd) = (s.x.g(c), s.y.g(c));
                out.push(json!({ "layer": "C-TOPO-TINN", "kind": "poly",
                    "pts": [{ "x": pa + s.ox, "y": pc + s.oy }, { "x": pb + s.ox, "y": pd + s.oy }] }));
                i += 2;
            }
        }
        out
    }
}

#[allow(dead_code)]
fn _unused(v: Option<&Value>) -> bool {
    fin(v).is_some() && is_integer(0.0) && truthy(None)
}
