//! ifc-civil-model.js — 0.7.1 71.24 (semhustej: "IFC support handled as a first class citizen … 2x3, 4.0, 4.3"): what
//! the project IFC export (ifc-civil.js) writes, gathered from a Project into plain data. The writer and the
//! schema tables are a later slice (`ifc-civil`, `ifc-civil-corridors`, `ifc-civil-corridors`); this module is the
//! gatherer they read.
//!
//!   civil_ifc_model(project, { species, lat, lon }) → model
//!   horizontal_segments(al) → [{ type 'LINE'|'CIRCULARARC'|TRANSITION_TYPES[kind], x, y, dir, dir1, r0, r1, len, sta, … }]
//!   TRANSITION_TYPES  alignment.js transition kind → IfcAlignmentHorizontalSegmentTypeEnum
//!   vertical_segments(prof, al) → [{ type 'CONSTANTGRADIENT'|'PARABOLICARC', sta, len, z0, g0, g1 }] (clipped)
//!   part_of(code) → 'lane'|'shoulder'|'gutter'|'curb'|'strip'|'walk'|'slope'|null
//!   rail_outline(name, units) → the rail's outline around its head centre
//!
//! Everything is in project units and absolute project coordinates (the writer moves it to the file's origin).
//! Areas and volumes stay in square / cubic project units here; the writer converts them to SI for quantities.
//!
//! What the Rust project has and this gatherer reads: alignments (horizontal and vertical segments, the polyline,
//! superelevation transition stations, the design speed / class, the railway cant plan), corridors (parts, cut and
//! fill daylight meshes, pavement course solids, track solids when the corridor's info carries them), the existing
//! and graded surfaces and the extra TIN surfaces, pads (top, slopes, retaining walls), the storm / sanitary network
//! (structures with their types, pipes with slopes / cover), parcels (curves as short chords), masses and the
//! water mains and utility networks when the project state holds them.
//!
//! What stays open, honestly: the Landscape workspace (plants, beds, hedges, hardscape, freeform objects) and
//! fences are not in the Rust project model yet (`landscape` and `fences` are never kept by `Project::from_json`,
//! and the planting / hardscape / freeform / fence modules are not ported), so `landscape` is always `[]`, no
//! `fences` key is written and the `species` option is unused. The flat stand-in ground for corridors with no
//! existing ground (`project.standInCorridors`) is not ported either: with no EG the Rust `graded()` has no items,
//! so no corridor is gathered and no `standin` note is written. A railway corridor's `info.rail` is not produced by
//! the Rust corridor builder (the track geometry in `corridor.js` is not ported), but `track_solids` is ported and
//! reads an `info.rail` shaped like the JS builder's when one is supplied.

use crate::alignment::Alignment;
use crate::corridor_parts::{course_quantities, lane_run_width, nc_of, preset_parts};
use crate::js::{J, arr, fin, hypot, jnum, num_to_string, number, numf, round_fixed, sort_by, string_of, to_js_string, truthy};
use crate::profile::Profile;
use crate::project::Project;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::f64::consts::PI;

/// The transition kinds an IFC horizontal segment can name, as `TRANSITION_TYPES`.
pub const TRANSITION_KINDS: [(&str, &str); 6] = [
    ("clothoid", "CLOTHOID"),
    ("cubic", "CUBIC"),
    ("bloss", "BLOSSCURVE"),
    ("helmert", "HELMERTCURVE"),
    ("sinehalf", "COSINECURVE"),
    ("sine", "SINECURVE"),
];
/// `TRANSITION_TYPES`.
pub fn transition_types() -> Value {
    let mut m = Map::new();
    for (k, v) in TRANSITION_KINDS {
        m.insert(k.into(), Value::String(v.into()));
    }
    Value::Object(m)
}
fn transition_type(kind: &str) -> Option<&'static str> {
    TRANSITION_KINDS.iter().find(|(k, _)| *k == kind).map(|(_, v)| *v)
}

/// A number as JSON writes it: finite numbers as numbers, everything else as `null` (JS `JSON.stringify`).
fn num(x: f64) -> Value {
    if x.is_finite() { if x == 0.0 { json!(0.0) } else { json!(x) } } else { Value::Null }
}

// ---------------------------------------------------------------------------- meshes

/// A mesh: shared vertices `pos` (x, y, z, …), triangles `idx` (three indices each), `closed` for a solid.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub pos: Vec<f64>,
    pub idx: Vec<u32>,
    pub closed: bool,
}
impl J for Mesh {
    fn j(&self) -> Value {
        let pos: Vec<Value> = self.pos.iter().map(|x| num(*x)).collect();
        let idx: Vec<Value> = self.idx.iter().map(|i| json!(i)).collect();
        json!({ "pos": pos, "idx": idx, "closed": self.closed })
    }
}

/// `meshOf(closed)`: a mesh builder with shared vertices (welded on exact coordinates).
#[derive(Clone, Debug)]
pub struct MeshOf {
    pub pos: Vec<f64>,
    pub idx: Vec<u32>,
    pub closed: bool,
    at: HashMap<String, u32>,
}

impl MeshOf {
    pub fn new(closed: bool) -> MeshOf {
        MeshOf { pos: Vec::new(), idx: Vec::new(), closed, at: HashMap::new() }
    }
    /// JS `m.v(p)`.
    pub fn v(&mut self, x: f64, y: f64, z: f64) -> u32 {
        let key = format!("{},{},{}", num_to_string(x), num_to_string(y), num_to_string(z));
        if let Some(i) = self.at.get(&key) {
            return *i;
        }
        let i = (self.pos.len() / 3) as u32;
        self.pos.extend([x, y, z]);
        self.at.insert(key, i);
        i
    }
    /// JS `m.tri(a, b, c)`: the three welded vertices, a triangle when none coincide.
    pub fn tri(&mut self, a: (f64, f64, f64), b: (f64, f64, f64), c: (f64, f64, f64)) {
        let i = self.v(a.0, a.1, a.2);
        let j = self.v(b.0, b.1, b.2);
        let k = self.v(c.0, c.1, c.2);
        if i != j && j != k && i != k {
            self.idx.extend([i, j, k]);
        }
    }
    /// JS `m.quad(a, b, c, d)`.
    pub fn quad(&mut self, a: (f64, f64, f64), b: (f64, f64, f64), c: (f64, f64, f64), d: (f64, f64, f64)) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
    /// JS `done(m)`: the mesh, or none when it has no triangle.
    pub fn done(self) -> Option<Mesh> {
        if self.idx.is_empty() { None } else { Some(Mesh { pos: self.pos, idx: self.idx, closed: self.closed }) }
    }
    /// `meshArea(m)` on the builder's positions and indices.
    pub fn area(&self) -> f64 {
        mesh_area_parts(&self.pos, &self.idx)
    }
}

/// `meshOf(closed)`.
pub fn mesh_of(closed: bool) -> MeshOf {
    MeshOf::new(closed)
}

fn tri_area(p: &[f64], a: u32, b: u32, c: u32) -> f64 {
    let (a, b, c) = (a as usize * 3, b as usize * 3, c as usize * 3);
    let at = |i: usize| p.get(i).copied().unwrap_or(f64::NAN);
    let (ux, uy, uz) = (at(b) - at(a), at(b + 1) - at(a + 1), at(b + 2) - at(a + 2));
    let (vx, vy, vz) = (at(c) - at(a), at(c + 1) - at(a + 1), at(c + 2) - at(a + 2));
    hypot(hypot(uy * vz - uz * vy, uz * vx - ux * vz), ux * vy - uy * vx) / 2.0
}
fn mesh_area_parts(pos: &[f64], idx: &[u32]) -> f64 {
    let mut a = 0.0;
    let mut i = 0;
    while i + 2 < idx.len() {
        a += tri_area(pos, idx[i], idx[i + 1], idx[i + 2]);
        i += 3;
    }
    a
}
/// `meshArea(m)`.
pub fn mesh_area(m: &Mesh) -> f64 {
    mesh_area_parts(&m.pos, &m.idx)
}

/// `meshSurface(key, name, mesh)`: a model surface held as its typed arrays (0.13 PERF.79). `pts` / `faces` are
/// the lazy views in JS, not enumerable — the same data is `mesh`.
pub fn mesh_surface(key: &str, name: &str, mesh: &Mesh) -> Value {
    json!({
        "key": key, "name": name,
        "mesh": { "pos": mesh.pos.iter().map(|x| num(*x)).collect::<Vec<_>>(), "idx": mesh.idx.iter().map(|i| json!(i)).collect::<Vec<_>>() },
        "npts": mesh.pos.len() / 3, "ntris": mesh.idx.len() / 3
    })
}

/// Turn a closed mesh's faces outward (positive volume).
fn outward(m: &mut MeshOf) {
    let mut vol = 0.0;
    let p = &m.pos;
    let mut i = 0;
    while i + 2 < m.idx.len() {
        let a = m.idx[i] as usize * 3;
        let b = m.idx[i + 1] as usize * 3;
        let c = m.idx[i + 2] as usize * 3;
        let at = |k: usize| p.get(k).copied().unwrap_or(f64::NAN);
        vol += at(a) * (at(b + 1) * at(c + 2) - at(b + 2) * at(c + 1)) - at(a + 1) * (at(b) * at(c + 2) - at(b + 2) * at(c))
            + at(a + 2) * (at(b) * at(c + 1) - at(b + 1) * at(c));
        i += 3;
    }
    if vol < 0.0 {
        let mut i = 0;
        while i + 2 < m.idx.len() {
            m.idx.swap(i + 1, i + 2);
            i += 3;
        }
    }
}

// ---------------------------------------------------------------------------- alignments

/// `horizontalSegments(al)`: the IFC horizontal alignment segments (line, circular arc, transition).
pub fn horizontal_segments(al: &Alignment) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for e in &al.elements {
        let sg = if e.ccw() { 1.0 } else { -1.0 };
        match e {
            crate::alignment::Element::Line { p0, dir, len, sta, .. } => {
                out.push(json!({
                    "type": "LINE", "x": num(p0.x), "y": num(p0.y), "dir": num(*dir), "dir1": num(*dir),
                    "r0": 0.0, "r1": 0.0, "len": num(*len), "sta": num(*sta)
                }));
            }
            crate::alignment::Element::Arc(a) => {
                let d0 = if a.dir_in.is_finite() { a.dir_in } else { a.a0 + sg * PI / 2.0 };
                let d1 = if a.dir_out.is_finite() { a.dir_out } else { d0 + sg * a.delta };
                out.push(json!({
                    "type": "CIRCULARARC", "x": num(a.p0.x), "y": num(a.p0.y), "dir": num(d0), "dir1": num(d1),
                    "r0": num(sg * a.r), "r1": num(sg * a.r), "len": num(a.len), "sta": num(a.sta)
                }));
            }
            crate::alignment::Element::Spiral(s) => {
                if s.io == "cs" {
                    out.push(json!({
                        "type": "CLOTHOID", "kind": "clothoid", "Lp": num(s.len),
                        "x": num(s.p0.x), "y": num(s.p0.y), "dir": num(s.dir0), "dir1": num(s.dir1),
                        "r0": num(s.k1.signum() * s.r1), "r1": num(s.k2.signum() * s.r2),
                        "len": num(s.len), "sta": num(s.sta), "cs": true
                    }));
                } else {
                    let kind = transition_type(s.tr).map_or("clothoid", |_| s.tr);
                    let ty = transition_type(kind).unwrap_or("CLOTHOID");
                    let lp = if s.lp.is_finite() { s.lp } else { s.ls };
                    out.push(json!({
                        "type": ty, "kind": kind, "Lp": num(lp),
                        "x": num(s.p0.x), "y": num(s.p0.y), "dir": num(s.dir0), "dir1": num(s.dir1),
                        "r0": num(if s.io == "in" { 0.0 } else { sg * s.r }),
                        "r1": num(if s.io == "in" { sg * s.r } else { 0.0 }),
                        "len": num(s.len), "sta": num(s.sta)
                    }));
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum VSeg {
    Const(f64, f64),
    Arc(f64, f64),
}
impl VSeg {
    fn a(&self) -> f64 {
        match self {
            VSeg::Const(a, _) | VSeg::Arc(a, _) => *a,
        }
    }
    fn b(&self) -> f64 {
        match self {
            VSeg::Const(_, b) | VSeg::Arc(_, b) => *b,
        }
    }
    fn is_const(&self) -> bool {
        matches!(self, VSeg::Const(..))
    }
}

/// `verticalSegments(prof, al)`: the IFC vertical alignment segments (grades and parabolic vertical curves),
/// clipped to the alignment's station range. `None` when the profile or alignment is not ok or the ranges do
/// not overlap.
pub fn vertical_segments(prof: &Profile, al: &Alignment) -> Option<Vec<Value>> {
    if !prof.ok() || !al.ok() {
        return None;
    }
    let a_max = max_f64(prof.start, al.start);
    let b_min = min_f64(prof.end, al.end);
    if !(b_min - a_max > 1e-9) {
        return None;
    }
    let mut raw: Vec<VSeg> = Vec::new();
    let mut cur = prof.start;
    for c in &prof.curves {
        if c.bvc - cur > 1e-9 {
            raw.push(VSeg::Const(cur, c.bvc));
        }
        raw.push(VSeg::Arc(c.bvc, c.evc));
        cur = c.evc;
    }
    if prof.end - cur > 1e-9 {
        raw.push(VSeg::Const(cur, prof.end));
    }
    // grade breaks with no curve: one constant segment per grade
    let mut split: Vec<VSeg> = Vec::new();
    for s in raw {
        if !s.is_const() {
            split.push(s);
            continue;
        }
        let mut a = s.a();
        for p in &prof.pvis {
            if p.sta > a + 1e-9 && p.sta < s.b() - 1e-9 {
                split.push(VSeg::Const(a, p.sta));
                a = p.sta;
            }
        }
        split.push(VSeg::Const(a, s.b()));
    }
    let mut out: Vec<Value> = Vec::new();
    for s in split {
        let a = max_f64(s.a(), a_max);
        let b = min_f64(s.b(), b_min);
        if !(b - a > 1e-9) {
            continue;
        }
        let g0 = if s.is_const() { prof.grade_at(a + (b - a) / 2.0) } else { prof.grade_at(a) };
        let g1 = if s.is_const() { g0 } else { prof.grade_at(b) };
        let z0 = prof.elevation_at(a);
        out.push(json!({
            "type": if s.is_const() { "CONSTANTGRADIENT" } else { "PARABOLICARC" },
            "sta": num(a), "len": num(b - a),
            "z0": z0.map_or(Value::Null, num), "g0": g0.map_or(Value::Null, num), "g1": g1.map_or(Value::Null, num)
        }));
    }
    Some(out)
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}
fn min_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}

// ---------------------------------------------------------------------------- corridors

/// `partOf(code)`: a corridor section point's code → its part.
pub fn part_of(code: Option<&str>) -> Option<&'static str> {
    let code = code.filter(|c| !c.is_empty() && *c != "CL")?;
    if code.starts_with("LANE") || code.starts_with("EOP") {
        return Some("lane");
    }
    if code.starts_with("SH") {
        return Some("shoulder");
    }
    if code.starts_with("FL") {
        return Some("gutter");
    }
    if code.starts_with("TOC") || code.starts_with("BOC") || code.starts_with("BC") {
        return Some("curb");
    }
    if code.starts_with("STRIP") {
        return Some("strip");
    }
    if code.starts_with("WALK") {
        return Some("walk");
    }
    if code == "DL" {
        return Some("slope");
    }
    None
}

fn assembly_merged(a: &Value, units: &str) -> Value {
    let mut m = Map::new();
    if let Value::Object(d) = crate::corridor::default_assembly(units).j() {
        m.extend(d);
    }
    if let Some(c) = a.get("corridor").and_then(Value::as_object) {
        for (k, v) in c {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

/// One section point of a side with its code: the JS `sidePoints` (the JS section's `det` when there is one; the
/// Rust section's `L` / `R` already carry the codes of the parts, and a plain section's four points are coded
/// CL, EOP, SH, DL).
fn side_points(sec: &Value, side: &str) -> Vec<Value> {
    let list = arr(sec.get(side));
    let plain = ["CL", "EOP", "SH", "DL"];
    list.iter()
        .enumerate()
        .map(|(i, q)| {
            let code = q.get("code").and_then(Value::as_str).map(str::to_string).or_else(|| plain.get(i).map(|s| s.to_string()));
            json!({
                "x": q.get("x").cloned().unwrap_or(Value::Null), "y": q.get("y").cloned().unwrap_or(Value::Null),
                "z": q.get("z").cloned().unwrap_or(Value::Null),
                "code": code.map_or(Value::Null, Value::String),
                "kind": q.get("kind").cloned().unwrap_or(Value::Null)
            })
        })
        .collect()
}

fn p3(q: &Value) -> (f64, f64, f64) {
    (
        q.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
        q.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
        q.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN),
    )
}

/// `assemblyText(asm, units)`: the assembly as the IFC file's English text.
fn assembly_text(asm: &Value, units: &str) -> String {
    let u = if units == "m" { "m" } else { "ft" };
    let f = |v: f64| -> String { num_to_string(round_fixed(v, 3)) };
    let lane = asm.get("lane").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let lane_slope = asm.get("laneSlope").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let shoulder = asm.get("shoulder").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let shoulder_slope = asm.get("shoulderSlope").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let parts = asm.get("parts").filter(|p| truthy(Some(p)));
    let Some(parts) = parts else {
        return format!(
            "lane {} {} @ {}%, shoulder {} {} @ {}%",
            f(lane),
            u,
            f(lane_slope * 100.0),
            f(shoulder),
            u,
            f(shoulder_slope * 100.0)
        );
    };
    let side = |list: Option<&Value>| -> String {
        let l: Vec<Value> = match list.filter(|v| !arr(Some(v)).is_empty()) {
            Some(v) => arr(Some(v)).to_vec(),
            None => preset_parts("rural", units),
        };
        l.iter()
            .map(|q| {
                let ty = q.get("type").and_then(Value::as_str).unwrap_or("");
                let g = |k: &str| q.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
                match ty {
                    "curb" => format!("curb h {} w {}", f(g("h")), f(g("w"))),
                    "daylight" => format!("daylight {}:1 / {}:1", f(g("cut")), f(g("fill"))),
                    _ => format!("{} {} {} @ {}%", ty, f(g("w")), u, f(g("slope") * 100.0)),
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let l = side(parts.get("L"));
    let r = side(parts.get("R"));
    format!("L: {l} | R: {r}")
}

/// `corridorOf(project, a, info, { standIn, volumes })`: the corridor's parts meshes, cut / fill daylight meshes,
/// course solids, track solids and the assembly facts. `None` when fewer than two sections.
pub fn corridor_of(a: &Value, info: &Value, stand_in: bool, volumes: Value, units: &str) -> Option<Value> {
    let secs = arr(info.get("sections"));
    if secs.len() < 2 {
        return None;
    }
    let asm = assembly_merged(a, units);
    // parts in insertion order (side:part), like the JS Map
    let mut parts: Vec<(String, String, String, MeshOf)> = Vec::new(); // (key, part, side, mesh)
    let mut cut = mesh_of(false);
    let mut fill = mesh_of(false);
    for i in 0..secs.len() - 1 {
        for side in ["L", "R"] {
            let a_pts = side_points(&secs[i], side);
            let b_pts = side_points(&secs[i + 1], side);
            let mut by_code: HashMap<String, usize> = HashMap::new();
            for (k, q) in b_pts.iter().enumerate() {
                if let Some(c) = q.get("code").and_then(Value::as_str) {
                    by_code.insert(c.to_string(), k);
                }
            }
            for k in 1..a_pts.len() {
                let Some(code) = a_pts[k].get("code").and_then(Value::as_str) else { continue };
                let Some(part) = part_of(Some(code)) else { continue };
                let prev_code = a_pts[k - 1].get("code").and_then(Value::as_str).unwrap_or("");
                let (Some(kb), Some(kb0)) = (by_code.get(code).copied(), by_code.get(prev_code).copied()) else { continue };
                let p0 = p3(&a_pts[k - 1]);
                let p1 = p3(&a_pts[k]);
                let q0 = p3(&b_pts[kb0]);
                let q1 = p3(&b_pts[kb]);
                if part == "slope" {
                    if stand_in {
                        continue; // daylight slopes on made-up ground are not written
                    }
                    let ka = a_pts[k].get("kind").and_then(Value::as_str);
                    let kb2 = b_pts[kb].get("kind").and_then(Value::as_str);
                    let kind = match ka {
                        Some(k @ ("cut" | "fill")) => Some(k),
                        _ => kb2,
                    };
                    match kind {
                        Some("cut") => cut.quad(p0, p1, q1, q0),
                        Some("fill") => fill.quad(p0, p1, q1, q0),
                        _ => {}
                    }
                    continue;
                }
                let key = format!("{side}:{part}");
                let idx = match parts.iter().position(|(k, _, _, _)| *k == key) {
                    Some(i) => i,
                    None => {
                        parts.push((key, part.to_string(), side.to_string(), mesh_of(false)));
                        parts.len() - 1
                    }
                };
                if let Some((_, _, _, m)) = parts.get_mut(idx) {
                    m.quad(p0, p1, q1, q0);
                }
            }
        }
    }
    let length = info.get("to").map_or(f64::NAN, |v| numf(Some(v))) - info.get("from").map_or(f64::NAN, |v| numf(Some(v)));
    let list: Vec<Value> = parts
        .into_iter()
        .filter(|(_, _, _, m)| !m.idx.is_empty())
        .map(|(_, part, side, m)| {
            let area = m.area();
            let mesh = m.done().map_or(Value::Null, |x| x.j());
            json!({ "part": part, "side": side, "mesh": mesh, "area": num(area), "length": num(length) })
        })
        .collect();
    let parts_v = asm.get("parts").filter(|p| truthy(Some(p)));
    let side_len = |s: &str| -> usize { parts_v.and_then(|p| p.get(s)).map_or(0, |v| arr(Some(v)).len()) };
    let custom = parts_v.is_some_and(|_| side_len("L") > 0 || side_len("R") > 0);
    let side_list = |s: &str| -> Vec<Value> {
        match parts_v.and_then(|p| p.get(s)) {
            Some(v) if !arr(Some(v)).is_empty() => arr(Some(v)).to_vec(),
            _ => preset_parts("rural", units),
        }
    };
    let lanes: usize = if custom {
        ["L", "R"].iter().map(|s| side_list(s).iter().filter(|q| q.get("type").and_then(Value::as_str) == Some("lane")).count()).sum()
    } else {
        2
    };
    let first_lane: Option<Value> = if custom {
        ["L", "R"].iter().find_map(|s| {
            parts_v
                .and_then(|p| p.get(*s))
                .and_then(|v| arr(Some(v)).iter().find(|q| q.get("type").and_then(Value::as_str) == Some("lane")).cloned())
        })
    } else {
        None
    };
    let nc = if custom { nc_of(Some(&asm)) } else { asm.get("laneSlope").and_then(Value::as_f64).unwrap_or(f64::NAN) };
    let lane_width = first_lane
        .as_ref()
        .and_then(|q| q.get("w").and_then(Value::as_f64))
        .unwrap_or_else(|| asm.get("lane").and_then(Value::as_f64).unwrap_or(f64::NAN));
    let asm_super_on = asm.get("super").and_then(|s| s.get("on")).is_some_and(|v| truthy(Some(v)));
    let rail = info.get("rail").filter(|r| truthy(Some(r)));
    let units = units.to_string();
    let track = match rail {
        Some(_) => track_solids(info, &units).unwrap_or(Value::Null),
        None => Value::Null,
    };
    Some(json!({
        "id": a.get("id").cloned().unwrap_or(Value::Null), "name": a.get("name").cloned().unwrap_or(Value::Null),
        "alignment": a.get("id").cloned().unwrap_or(Value::Null), "standIn": stand_in,
        "from": info.get("from").cloned().unwrap_or(Value::Null), "to": info.get("to").cloned().unwrap_or(Value::Null),
        "parts": list, "cut": cut.done().map_or(Value::Null, |m| m.j()), "fill": fill.done().map_or(Value::Null, |m| m.j()),
        "volumes": volumes,
        "nc": num(nc), "laneWidth": num(lane_width), "laneRun": num(lane_run_width(Some(&asm))), "lanes": lanes,
        "assembly": assembly_text(&asm, &units),
        "cutSlope": asm.get("cut").cloned().unwrap_or(Value::Null), "fillSlope": asm.get("fill").cloned().unwrap_or(Value::Null),
        "step": asm.get("step").cloned().unwrap_or(Value::Null),
        "superOn": asm_super_on,
        "design": a.get("design").filter(|d| truthy(Some(d))).cloned().unwrap_or(Value::Null),
        "courses": course_solids(info),
        "facility": if rail.is_some() { "rail" } else { "road" },
        "track": track
    }))
}

/// 0.7.1 71.24: every pavement course as a closed solid under its part: the part's inner and outer top edges at
/// each section, lowered by the depth of the course's top and bottom (straight down), with its quantities
/// (corridor.js courseQuantities).
pub fn course_solids(info: &Value) -> Vec<Value> {
    let q = course_quantities(Some(info));
    let mut out: Vec<Value> = Vec::new();
    for c in arr(info.get("courses")) {
        let mut top = 0.0f64;
        let layers = arr(c.get("layers"));
        let edges = arr(c.get("edges"));
        let side = c.get("side").cloned().unwrap_or(Value::Null);
        let code = c.get("code").cloned().unwrap_or(Value::Null);
        for (k, l) in layers.iter().enumerate() {
            let t = l.get("t").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let bot = top + t;
            let mut m = mesh_of(true);
            let at = |e: &Value, key: &str, d: f64| -> (f64, f64, f64) {
                let p = e.get(key).cloned().unwrap_or(Value::Null);
                let (x, y, z) = p3(&p);
                (x, y, z - d)
            };
            for j in 0..edges.len().saturating_sub(1) {
                let (a, b) = (&edges[j], &edges[j + 1]);
                m.quad(at(a, "i", top), at(a, "o", top), at(b, "o", top), at(b, "i", top));
                m.quad(at(a, "i", bot), at(b, "i", bot), at(b, "o", bot), at(a, "o", bot));
                m.quad(at(a, "i", top), at(b, "i", top), at(b, "i", bot), at(a, "i", bot));
                m.quad(at(a, "o", top), at(a, "o", bot), at(b, "o", bot), at(b, "o", top));
            }
            if let (Some(f), Some(l)) = (edges.first(), edges.last()) {
                m.quad(at(f, "i", top), at(f, "i", bot), at(f, "o", bot), at(f, "o", top));
                m.quad(at(l, "i", top), at(l, "o", top), at(l, "o", bot), at(l, "i", bot));
            }
            outward(&mut m);
            let qq = q.iter().find(|x| {
                x.get("side") == Some(&side) && x.get("code") == Some(&code) && x.get("k").and_then(Value::as_f64) == Some(k as f64)
            });
            if let Some(mesh) = m.done() {
                let mut o = match qq {
                    Some(Value::Object(m)) => m.clone(),
                    _ => Map::new(),
                };
                o.insert("mesh".into(), mesh.j());
                out.push(Value::Object(o));
            }
            top = bot;
        }
    }
    out
}

/// A rail's outline (head, web, foot) around its head centre (o, z = top of rail), in project units:
/// `[(o, z)]` counter-clockwise.
pub fn rail_outline(name: &str, units: &str) -> Vec<(f64, f64)> {
    let profiles = crate::rail::rail_profiles();
    let p = profiles.get(name).unwrap_or_else(|| &profiles["60E1"]);
    let k = if units == "m" { 0.001 } else { 0.001 / 0.3048006096 };
    let g = |key: &str| p.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let h = g("h") * k;
    let hd = g("head") * k / 2.0;
    let ft = g("foot") * k / 2.0;
    let wb = g("web") * k / 2.0;
    let hh = h * 0.27;
    let fh = h * 0.12;
    vec![
        (-ft, -h),
        (ft, -h),
        (ft, -h + fh),
        (wb, -h + fh * 2.0),
        (wb, -hh),
        (hd, -hh),
        (hd, 0.0),
        (-hd, 0.0),
        (-hd, -hh),
        (-wb, -hh),
        (-wb, -h + fh * 2.0),
        (-ft, -h + fh),
    ]
}

type Pt3 = (f64, f64, f64);

/// `loft(rings)`: rings of one length lofted into a closed solid, the ends closed by a fan from their middle.
fn loft(rings: &[Vec<Pt3>]) -> Option<Mesh> {
    let mut m = mesh_of(true);
    let first = rings.first()?.len();
    let ok: Vec<&Vec<Pt3>> = rings.iter().filter(|r| r.len() >= 3 && r.len() == first).collect();
    if ok.len() < 2 {
        return None;
    }
    let n = ok[0].len();
    for j in 0..ok.len() - 1 {
        for i in 0..n {
            let k = (i + 1) % n;
            m.quad(ok[j][i], ok[j][k], ok[j + 1][k], ok[j + 1][i]);
        }
    }
    for (idx, back) in [(0usize, true), (ok.len() - 1, false)] {
        let r = ok[idx];
        let c = (
            r.iter().map(|q| q.0).sum::<f64>() / n as f64,
            r.iter().map(|q| q.1).sum::<f64>() / n as f64,
            r.iter().map(|q| q.2).sum::<f64>() / n as f64,
        );
        for i in 0..n {
            let k = (i + 1) % n;
            if back {
                m.tri(c, r[k], r[i]);
            } else {
                m.tri(c, r[i], r[k]);
            }
        }
    }
    outward(&mut m);
    m.done()
}

/// The track of a railway corridor (`info.rail`, rail.js trackShape per section): each rail as a solid along its
/// head line, each track's sleepers at their spacing, the ballast bed and the sub-ballast as solids, and the
/// quantities (rail.js trackQuantities). Project units, absolute.
pub fn track_solids(info: &Value, units: &str) -> Option<Value> {
    let r = info.get("rail").filter(|r| truthy(Some(r)))?;
    let rail = r.get("rail")?;
    let secs: Vec<&Value> = arr(info.get("sections")).iter().filter(|s| s.get("track").is_some_and(|t| truthy(Some(t)))).collect();
    if secs.len() < 2 {
        return None;
    }
    let wz = |sec: &Value, o: f64, z: f64| -> Pt3 {
        let t = sec.get("track").cloned().unwrap_or(Value::Null);
        let px = t.get("p").and_then(|q| q.get("x")).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let py = t.get("p").and_then(|q| q.get("y")).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let rx = t.get("r").and_then(|q| q.get("x")).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let ry = t.get("r").and_then(|q| q.get("y")).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let z0 = t.get("z0").and_then(Value::as_f64).unwrap_or(f64::NAN);
        (px + rx * o, py + ry * o, z0 + z)
    };
    let outline = rail_outline(rail.get("rail").and_then(Value::as_str).unwrap_or("60E1"), units);
    let n = rail.get("tracks").and_then(Value::as_f64).unwrap_or(1.0).max(0.0) as usize;
    let shape = |s: &Value| s.get("track").and_then(|t| t.get("shape")).cloned().unwrap_or(Value::Null);
    let tracks_of = |s: &Value| -> Vec<Value> { arr(shape(s).get("tracks")).to_vec() };
    let mut rails: Vec<Value> = Vec::new();
    for k in 0..n {
        for j in 0..2 {
            let mut rings: Vec<Vec<Pt3>> = Vec::new();
            for s in &secs {
                let ts = tracks_of(s);
                let Some(tk) = ts.get(k) else { continue };
                let Some(hc) = arr(tk.get("rails")).get(j) else { continue };
                let sl = tk.get("slope").and_then(Value::as_f64).unwrap_or(0.0);
                let c = sl.atan().cos();
                let sn = sl.atan().sin();
                let ho = hc.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let hz = hc.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
                rings.push(outline.iter().map(|q| wz(s, ho + q.0 * c - q.1 * sn, hz + q.0 * sn + q.1 * c)).collect());
            }
            if let Some(mesh) = loft(&rings) {
                let qlen = r
                    .get("quantities")
                    .and_then(|q| q.get("tracks"))
                    .and_then(|t| t.get(k))
                    .and_then(|x| x.get("rail"))
                    .and_then(Value::as_f64)
                    .map_or(0.0, |v| v / 2.0);
                let kg = crate::rail::rail_profiles()
                    .get(rail.get("rail").and_then(Value::as_str).unwrap_or("60E1"))
                    .and_then(|p| p.get("kg"))
                    .cloned()
                    .unwrap_or_else(|| json!(60.21));
                rails.push(json!({
                    "track": k, "side": if j == 0 { "L" } else { "R" }, "mesh": mesh.j(), "length": num(qlen),
                    "profile": rail.get("rail").cloned().unwrap_or(Value::Null), "kg": kg
                }));
            }
        }
    }
    // sleepers: along each track's centre line, every `spacing` from its start, between the neighbouring sections
    let sdef = rail.get("sleeper").cloned().unwrap_or(Value::Null);
    let spacing = sdef.get("spacing").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let mut sleepers: Vec<Value> = Vec::new();
    for k in 0..n {
        let mut pos: Vec<Value> = Vec::new();
        let mut dist = 0.0f64;
        let mut next = 0.0f64;
        for j in 1..secs.len() {
            let (sa, sb) = (secs[j - 1], secs[j]);
            let ta = tracks_of(sa).get(k).cloned().unwrap_or(Value::Null);
            let tb = tracks_of(sb).get(k).cloned().unwrap_or(Value::Null);
            let mid = |t: &Value| -> (f64, f64) {
                let sl = arr(t.get("sleeper"));
                let o = (sl.first().and_then(|q| q.get("o")).and_then(Value::as_f64).unwrap_or(f64::NAN)
                    + sl.get(1).and_then(|q| q.get("o")).and_then(Value::as_f64).unwrap_or(f64::NAN))
                    / 2.0;
                let z = (sl.first().and_then(|q| q.get("z")).and_then(Value::as_f64).unwrap_or(f64::NAN)
                    + sl.get(1).and_then(|q| q.get("z")).and_then(Value::as_f64).unwrap_or(f64::NAN))
                    / 2.0;
                (o, z)
            };
            let ca = ta.get("c").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let cb = tb.get("c").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let a = wz(sa, ca, 0.0);
            let b = wz(sb, cb, 0.0);
            let len = hypot(b.0 - a.0, b.1 - a.1);
            let (pa, pb) = (mid(&ta), mid(&tb));
            let wa = wz(sa, pa.0, pa.1);
            let wb = wz(sb, pb.0, pb.1);
            let rx0 = sa.get("track").and_then(|t| t.get("r")).and_then(|q| q.get("x")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let ry0 = sa.get("track").and_then(|t| t.get("r")).and_then(|q| q.get("y")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let rx1 = sb.get("track").and_then(|t| t.get("r")).and_then(|q| q.get("x")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let ry1 = sb.get("track").and_then(|t| t.get("r")).and_then(|q| q.get("y")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let sla = ta.get("slope").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let slb = tb.get("slope").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let lerp = |p: f64, q: f64, u: f64| p + (q - p) * u;
            while next <= dist + len + 1e-9 {
                let u = if len > 0.0 { (next - dist) / len } else { 0.0 };
                let rx = lerp(rx0, rx1, u);
                let ry = lerp(ry0, ry1, u);
                let rl = if hypot(rx, ry) == 0.0 { 1.0 } else { hypot(rx, ry) };
                pos.push(json!({
                    "x": num(lerp(wa.0, wb.0, u)), "y": num(lerp(wa.1, wb.1, u)), "z": num(lerp(wa.2, wb.2, u)),
                    "across": { "x": num(rx / rl), "y": num(ry / rl) }, "slope": num(lerp(sla, slb, u))
                }));
                next += spacing;
            }
            dist += len;
        }
        sleepers.push(json!({
            "track": k, "at": pos, "length": sdef.get("length").cloned().unwrap_or(Value::Null),
            "width": sdef.get("width").cloned().unwrap_or(Value::Null), "depth": sdef.get("depth").cloned().unwrap_or(Value::Null),
            "material": sdef.get("material").cloned().unwrap_or(Value::Null), "spacing": sdef.get("spacing").cloned().unwrap_or(Value::Null)
        }));
    }
    let ring = |key: &str| -> Vec<Vec<Pt3>> {
        secs.iter()
            .map(|s| {
                arr(shape(s).get(key))
                    .iter()
                    .map(|q| {
                        wz(
                            s,
                            q.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN),
                            q.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN),
                        )
                    })
                    .collect()
            })
            .collect()
    };
    let ballast = loft(&ring("ballast"));
    let sub = loft(&ring("sub"));
    Some(json!({
        "rail": rail, "rails": rails, "sleepers": sleepers,
        "ballast": ballast.map_or(Value::Null, |m| m.j()), "sub": sub.map_or(Value::Null, |m| m.j()),
        "quantities": r.get("quantities").cloned().unwrap_or(Value::Null),
        "base": num(crate::rail::base_of(Some(rail)))
    }))
}

// ---------------------------------------------------------------------------- pads and walls

fn wall_meshes(walls: &[Value], thickness: f64) -> Vec<Value> {
    let solids = crate::sides::wall_solids(walls);
    let mut out: Vec<Value> = Vec::new();
    for (i, w) in solids.iter().enumerate() {
        let inner = arr(w.get("inner"));
        let outer = arr(w.get("outer"));
        let top = arr(w.get("top"));
        let bottom = arr(w.get("bottom"));
        let n = inner.len();
        if n == 0 || outer.len() != n || top.len() != n || bottom.len() != n {
            continue;
        }
        let mut m = mesh_of(true);
        let pt = |v: &Value, zs: &Value| -> Pt3 {
            (
                v.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
                v.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
                zs.as_f64().unwrap_or(f64::NAN),
            )
        };
        let it: Vec<Pt3> = inner.iter().enumerate().map(|(k, v)| pt(v, &top[k])).collect();
        let ot: Vec<Pt3> = outer.iter().enumerate().map(|(k, v)| pt(v, &top[k])).collect();
        let ib: Vec<Pt3> = inner.iter().enumerate().map(|(k, v)| pt(v, &bottom[k])).collect();
        let ob: Vec<Pt3> = outer.iter().enumerate().map(|(k, v)| pt(v, &bottom[k])).collect();
        let closed = w.get("closed") == Some(&Value::Bool(true));
        let segs = if closed { n } else { n.saturating_sub(1) };
        for k in 0..segs {
            let j = (k + 1) % n;
            m.quad(it[k], it[j], ot[j], ot[k]); // top
            m.quad(ib[k], ob[k], ob[j], ib[j]); // bottom
            m.quad(it[k], ib[k], ib[j], it[j]); // inner face
            m.quad(ot[k], ot[j], ob[j], ob[k]); // outer face
        }
        if !closed {
            m.quad(it[0], ot[0], ob[0], ib[0]);
            m.quad(it[n - 1], ib[n - 1], ob[n - 1], ot[n - 1]);
        }
        outward(&mut m);
        let one = crate::sides::wall_quantities(&[walls[i].clone()]);
        let g = |k: &str| one.get(k).cloned().unwrap_or(Value::Null);
        let face = one.get("faceArea").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let Some(mesh) = m.done() else { continue };
        out.push(json!({
            "mesh": mesh.j(), "length": g("length"), "maxH": g("maxH"), "avgH": g("avgH"),
            "faceArea": num(face), "thickness": num(thickness), "volume": num(face * thickness),
            "sides": walls[i].get("k").cloned().unwrap_or(Value::Null)
        }));
    }
    out
}

/// `padOf(pad, info, volumes)`: the pad's top triangulated, its cut / fill slopes between neighbouring rays, its
/// retaining walls as closed solids and its volume row.
pub fn pad_of(pad: &Value, info: Option<&Value>, volumes: Value) -> Value {
    let poly: Vec<Value> = match info.and_then(|i| i.get("poly")).filter(|p| truthy(Some(p))) {
        Some(p) => arr(Some(p)).to_vec(),
        None => arr(pad.get("pts")).to_vec(),
    };
    let z = number(pad.get("z"));
    let zv = |p: &Value| p.get("z").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(z);
    let mut top = mesh_of(false);
    let pts2: Vec<crate::geo::P2> = poly
        .iter()
        .map(|p| crate::geo::P2 {
            x: p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
            y: p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
        })
        .collect();
    let tri = crate::massing::triangulate(&pts2);
    let mut i = 0;
    while i + 2 < tri.len() {
        let ia = tri[i];
        let ib = tri[i + 1];
        let ic = tri[i + 2];
        if let (Some(a), Some(b), Some(c)) = (poly.get(ia), poly.get(ib), poly.get(ic)) {
            let (ax, ay) = (a.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), a.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN));
            let (bx, by) = (b.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), b.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN));
            let (cx, cy) = (c.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), c.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN));
            let o = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
            let p = |q: &Value| -> Pt3 {
                (q.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), q.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN), zv(q))
            };
            if o >= 0.0 {
                top.tri(p(a), p(b), p(c));
            } else {
                top.tri(p(a), p(c), p(b));
            }
        }
        i += 3;
    }
    let mut area = 0.0;
    for k in 0..poly.len() {
        let p = &poly[k];
        let q = &poly[(k + 1) % poly.len().max(1)];
        let g = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
        area += g(p, "x") * g(q, "y") - g(q, "x") * g(p, "y");
    }
    let (mut cut, mut fill) = (mesh_of(false), mesh_of(false));
    let rays: Vec<Value> = arr(info.and_then(|i| i.get("rays")))
        .iter()
        .filter(|r| matches!(r.get("kind").and_then(Value::as_str), Some("cut" | "fill" | "flat")))
        .cloned()
        .collect();
    for k in 0..rays.len() {
        if rays.len() <= 1 {
            break;
        }
        let r = &rays[k];
        let s = &rays[(k + 1) % rays.len()];
        let kind = if r.get("kind").and_then(Value::as_str) != Some("flat") {
            r.get("kind").and_then(Value::as_str)
        } else {
            s.get("kind").and_then(Value::as_str)
        };
        let Some(kind @ ("cut" | "fill")) = kind else { continue };
        let z0 = |q: &Value| q.get("z0").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(z);
        let g = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let quad = (
            (g(r, "x0"), g(r, "y0"), z0(r)),
            (g(r, "x"), g(r, "y"), g(r, "z")),
            (g(s, "x"), g(s, "y"), g(s, "z")),
            (g(s, "x0"), g(s, "y0"), z0(s)),
        );
        if kind == "cut" {
            cut.quad(quad.0, quad.1, quad.2, quad.3);
        } else {
            fill.quad(quad.0, quad.1, quad.2, quad.3);
        }
    }
    let walls_raw = arr(info.and_then(|i| i.get("walls")));
    let thickness = pad.get("sides").and_then(|s| s.get("wallT")).and_then(Value::as_f64).unwrap_or(0.0);
    let walls = if walls_raw.is_empty() { Vec::new() } else { wall_meshes(walls_raw, thickness) };
    let num_or_null = |v: Option<&Value>| match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() => num(x),
        _ => Value::Null,
    };
    json!({
        "id": pad.get("id").cloned().unwrap_or(Value::Null), "name": pad.get("name").cloned().unwrap_or(Value::Null),
        "z": num(z), "top": top.done().map_or(Value::Null, |m| m.j()), "area": num((area / 2.0).abs()),
        "cut": cut.done().map_or(Value::Null, |m| m.j()), "fill": fill.done().map_or(Value::Null, |m| m.j()),
        "volumes": volumes, "cutSlope": num_or_null(pad.get("cut")), "fillSlope": num_or_null(pad.get("fill")),
        "walls": walls
    })
}

// ---------------------------------------------------------------------------- the project

/// As `structs.js` `typeOf(s, net)`: a structure's type from the network's type list.
fn struct_type_of(s: &Value, net: &Value) -> Option<Value> {
    let ty = s.get("type").filter(|v| truthy(Some(v)))?;
    arr(net.get("types")).iter().find(|k| k.get("id") == Some(ty)).cloned()
}

/// As `structs.js` `structGeom(s, net, units)`: the inside / outside sizes and wall of a structure.
fn struct_geom(s: &Value, net: &Value, units: &str) -> Value {
    let per = crate::pipes::per_unit(units);
    let Some(k) = struct_type_of(s, net) else {
        let d = (number(s.get("dia")) / per).max(0.0);
        return json!({ "shape": "round", "inW": num(d), "inL": num(d), "outW": num(d), "outL": num(d), "wall": 0.0, "frame": Value::Null, "type": Value::Null });
    };
    let wall = k.get("wall").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0) / per;
    let shape = k.get("shape").and_then(Value::as_str).unwrap_or("round");
    let g = |key: &str| k.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let in_w = (if shape == "round" { g("dia") } else { g("w") }) / per;
    let in_l = (if shape == "round" { g("dia") } else { g("l") }) / per;
    let frame = match k.get("frame").filter(|f| truthy(Some(f))) {
        Some(f) => {
            let fs = f.get("shape").and_then(Value::as_str).unwrap_or("round");
            let w = (if fs == "round" {
                f.get("dia").and_then(Value::as_f64).unwrap_or(f64::NAN)
            } else {
                f.get("w").and_then(Value::as_f64).unwrap_or(f64::NAN)
            }) / per;
            let l = (if fs == "round" {
                f.get("dia").and_then(Value::as_f64).unwrap_or(f64::NAN)
            } else {
                f.get("l").and_then(Value::as_f64).unwrap_or(f64::NAN)
            }) / per;
            let h = f.get("h").and_then(Value::as_f64).unwrap_or(0.0) / per;
            json!({ "shape": fs, "w": num(w), "l": num(l), "h": num(h) })
        }
        None => Value::Null,
    };
    json!({
        "shape": shape, "inW": num(in_w), "inL": num(in_l), "outW": num(in_w + 2.0 * wall), "outL": num(in_l + 2.0 * wall),
        "wall": num(wall), "frame": frame, "type": k
    })
}

fn predefined_of(kind: &str) -> &'static str {
    match kind {
        "inlet" => "SUMP",
        "junction" => "INSPECTIONCHAMBER",
        "outlet" => "USERDEFINED",
        _ => "MANHOLE",
    }
}

/// `Number(x) || 0`.
fn numeric_or_zero(v: Option<&Value>) -> Value {
    let n = number(v);
    num(if n == 0.0 || n.is_nan() { 0.0 } else { n })
}

/// `alignmentOf(project, a)`: the alignment's segments, profile polyline, PIs / PVIs, design, railway cant plan.
fn alignment_of(p: &mut Project, a: &Value, units: &str) -> Option<Value> {
    let al = p.alignment(a);
    if !al.ok() {
        return None;
    }
    let prof = if arr(a.get("pvis")).len() >= 2 { Some(p.design_profile(a)) } else { None };
    let profile = prof.filter(|x| x.ok());
    let v = profile.as_ref().and_then(|pr| vertical_segments(pr, &al));
    let step = max_f64(al.length / 400.0, if units == "m" { 1.0 } else { 3.0 });
    let poly: Vec<Value> = al
        .polyline(step, PI / 180.0)
        .into_iter()
        .map(|(x, y, sta)| {
            json!({ "x": num(x), "y": num(y), "sta": num(sta), "z": profile.as_ref().and_then(|pr| pr.elevation_at(sta)).map_or(Value::Null, num) })
        })
        .collect();
    // 0.7.1 71.26 / B: the cant plan (rail.js cantPlan) of a railway alignment
    let mut cant = Value::Null;
    let rail_on = a.get("rail").and_then(|r| r.get("on")).is_some_and(|v| truthy(Some(v)));
    if rail_on {
        let design_unit = a.get("design").and_then(|d| d.get("unit")).and_then(Value::as_str);
        let unit = design_unit.unwrap_or(if units == "m" { "km/h" } else { "mph" });
        let speed_n = a.get("design").and_then(|d| d.get("speed")).cloned().unwrap_or(Value::Null);
        let speed = crate::rail::kmh(Some(&speed_n), unit);
        let min_n = a.get("rail").and_then(|r| r.get("minSpeed")).cloned().unwrap_or(Value::Null);
        let min_speed = crate::rail::kmh(Some(&min_n), unit);
        let mut rail_val = a.get("rail").cloned().unwrap_or(Value::Null);
        if let Some(o) = rail_val.as_object_mut() {
            o.insert("speed".into(), speed.clone());
            o.insert("minSpeed".into(), min_speed.clone());
            o.insert("id".into(), a.get("id").cloned().unwrap_or(Value::Null));
            o.insert("name".into(), a.get("name").cloned().unwrap_or(Value::Null));
        }
        let sf = speed.as_f64().filter(|x| x.is_finite());
        let msf = min_speed.as_f64().filter(|x| x.is_finite());
        let id = string_of(a.get("id"));
        let name = string_of(a.get("name"));
        let plan = crate::rail::cant_plan(&al, &rail_val, sf, msf, units, &id, &name);
        if arr(plan.get("segments")).len() > 0 {
            cant = json!({
                "base": num(crate::rail::base_of(a.get("rail"))),
                "segments": plan.get("segments").cloned().unwrap_or(json!([])),
                "curves": plan.get("curves").cloned().unwrap_or(json!([]))
            });
        }
    }
    Some(json!({
        "id": a.get("id").cloned().unwrap_or(Value::Null), "name": a.get("name").cloned().unwrap_or(Value::Null),
        "start": num(al.start), "end": num(al.end), "length": num(al.length),
        "h": horizontal_segments(&al), "v": v.map_or(Value::Null, |x| Value::Array(x)),
        "pis": a.get("pis").cloned().unwrap_or(json!([])), "pvis": a.get("pvis").cloned().unwrap_or(json!([])),
        "poly": poly, "superEvents": [],
        "design": a.get("design").filter(|d| truthy(Some(d))).cloned().unwrap_or(Value::Null),
        "rail": if rail_on { a.get("rail").cloned().unwrap_or(Value::Null) } else { Value::Null },
        "cant": cant
    }))
}

fn surface_mesh(s: &crate::tin::Surface) -> Mesh {
    let (pts, faces) = s.to_faces();
    let mut pos: Vec<f64> = Vec::with_capacity(pts.len() * 3);
    for p in &pts {
        pos.extend([p.x, p.y, p.z]);
    }
    let mut idx: Vec<u32> = Vec::with_capacity(faces.len() * 3);
    for f in &faces {
        idx.extend([f[0], f[1], f[2]]);
    }
    Mesh { pos, idx, closed: false }
}

/// `civilIfcModel(project, { species, lat, lon })` → model.
pub fn civil_ifc_model(p: &mut Project, opts: &Value) -> Value {
    let s = p.state.clone();
    let units = p.units().to_string();
    let mut notes: Vec<Value> = Vec::new();
    let eg = p.eg();
    let eg_s: Option<std::sync::Arc<crate::tin::Surface>> = eg.surface.clone().map(std::sync::Arc::new);
    let g = p.graded();
    let fg_s: Option<std::sync::Arc<crate::tin::Surface>> = g.surface.clone();
    let vol = if eg_s.is_some() && fg_s.is_some() { p.volumes(f64::NAN) } else { None };
    let vol_of = |id: &Value| -> Value {
        let Some(v) = vol.as_ref() else { return Value::Null };
        let Some(item) = arr(v.get("items")).iter().find(|x| x.get("id") == Some(id)) else { return Value::Null };
        json!({ "cut": item.get("cut").cloned().unwrap_or(Value::Null), "fill": item.get("fill").cloned().unwrap_or(Value::Null) })
    };
    let lat = opts.get("lat").cloned().unwrap_or(Value::Null);
    let lon = opts.get("lon").cloned().unwrap_or(Value::Null);
    let mut model = json!({
        "name": s.get("name").cloned().unwrap_or(Value::Null), "units": units, "crs": s.get("crs").cloned().unwrap_or(Value::Null),
        "lat": lat, "lon": lon,
        "alignments": [], "corridors": [], "surfaces": [], "pads": [], "network": Value::Null,
        "parcels": [], "landscape": [], "masses": [], "notes": []
    });

    // alignments
    let mut al_ids: Vec<String> = Vec::new();
    let als_state: Vec<Value> = arr(s.get("alignments")).to_vec();
    for a in &als_state {
        if let Some(x) = alignment_of(p, a, &units) {
            let id = string_of(x.get("id"));
            al_ids.push(id);
            if let Some(list) = model.get_mut("alignments").and_then(Value::as_array_mut) {
                list.push(x);
            }
        }
    }

    // corridors: graded into the existing ground; with no ground the Rust project grades nothing (no stand-in)
    let items: Vec<(Value, Value)> = if eg_s.is_some() {
        g.items
            .iter()
            .filter(|it| it.kind == "corridor" && !arr(it.info.get("sections")).is_empty())
            .map(|it| (it.id.clone(), it.info.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let mut stood_in = false;
    for (id, it) in &items {
        let aid = it.get("alignment").cloned().unwrap_or_else(|| id.clone());
        let Some(a) = als_state.iter().find(|a| a.get("id") == Some(&aid)) else { continue };
        if !al_ids.iter().any(|x| *x == string_of(Some(&aid))) {
            continue;
        }
        let volumes = vol_of(id);
        if let Some(c) = corridor_of(a, it, false, volumes, &units) {
            if let Some(list) = model.get_mut("corridors").and_then(Value::as_array_mut) {
                list.push(c);
            }
        }
        // superelevation: the lanes' slopes at every transition station (A.superEvents)
        let asm = assembly_merged(a, &units);
        let super_on = asm.get("super").and_then(|x| x.get("on")).is_some_and(|v| truthy(Some(v)));
        if super_on {
            let parts = asm.get("parts").filter(|p| truthy(Some(p)));
            let side_len = |sd: &str| -> usize { parts.and_then(|p| p.get(sd)).map_or(0, |v| arr(Some(v)).len()) };
            let custom = parts.is_some_and(|_| side_len("L") > 0 || side_len("R") > 0);
            let nc = if custom { nc_of(Some(&asm)) } else { asm.get("laneSlope").and_then(Value::as_f64).unwrap_or(f64::NAN) };
            let lane = if custom { lane_run_width(Some(&asm)) } else { asm.get("lane").and_then(Value::as_f64).unwrap_or(f64::NAN) };
            let sp = crate::superelev::clean_super(asm.get("super"), &units);
            let al = p.alignment(a);
            let plan = crate::superelev::super_plan(&al, sp.as_ref(), nc, lane);
            let mut stas: Vec<f64> = crate::superelev::key_stations(&plan)
                .into_iter()
                .map(|v| round_fixed(v, 6))
                .filter(|v| *v >= al.start - 1e-9 && *v <= al.end + 1e-9)
                .collect();
            stas.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            stas.dedup();
            let events: Vec<Value> = stas
                .iter()
                .map(|sta| {
                    let (l, r) = crate::superelev::slopes_at(&plan, *sta, nc);
                    json!({ "sta": num(*sta), "L": num(l), "R": num(r) })
                })
                .collect();
            if let Some(list) = model.get_mut("alignments").and_then(Value::as_array_mut)
                && let Some(x) = list.iter_mut().find(|x| x.get("id") == Some(&aid))
                && let Some(o) = x.as_object_mut()
            {
                o.insert("superEvents".into(), Value::Array(events));
            }
        }
    }
    if eg_s.is_none() && stood_in {
        notes.push(Value::String("standin".into()));
    }

    // surfaces: existing ground, graded surface, the extra TIN surfaces
    let surf_name =
        s.get("surface").and_then(|x| x.get("name")).and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or("Existing ground");
    if let Some(egs) = &eg_s {
        if let Some(list) = model.get_mut("surfaces").and_then(Value::as_array_mut) {
            list.push(mesh_surface("eg", surf_name, &surface_mesh(egs)));
        }
    }
    if let Some(fgs) = &fg_s {
        if let Some(list) = model.get_mut("surfaces").and_then(Value::as_array_mut) {
            list.push(mesh_surface("fg", "Proposed (graded) surface", &surface_mesh(fgs)));
        }
    }
    for x in p.extra_for_export() {
        let id = string_of(x.get("id"));
        if let Some(list) = model.get_mut("surfaces").and_then(Value::as_array_mut) {
            list.push(json!({
                "key": format!("xs:{id}"), "name": x.get("name").cloned().unwrap_or(Value::Null),
                "pts": x.get("pts").cloned().unwrap_or(json!([])), "faces": x.get("faces").cloned().unwrap_or(json!([]))
            }));
        }
    }

    // pads
    for pad in arr(s.get("pads")) {
        if arr(pad.get("pts")).len() < 3 {
            continue;
        }
        let info = if eg_s.is_some() {
            g.items.iter().find(|x| x.kind == "pad" && x.id == *pad.get("id").unwrap_or(&Value::Null)).map(|x| x.info.clone())
        } else {
            None
        };
        let volumes = vol_of(pad.get("id").unwrap_or(&Value::Null));
        let out = pad_of(pad, info.as_ref(), volumes);
        if let Some(list) = model.get_mut("pads").and_then(Value::as_array_mut) {
            list.push(out);
        }
    }

    // the storm / sanitary network
    if let Some(net) = s.get("network").filter(|n| n.is_object()) {
        let structures_raw = arr(net.get("structures"));
        let pipes_raw = arr(net.get("pipes"));
        if !structures_raw.is_empty() || !pipes_raw.is_empty() {
            let chk = p.network_check();
            let per = crate::pipes::per_unit(&units);
            let structures: Vec<Value> = structures_raw
                .iter()
                .filter_map(|x| {
                    let id = string_of(x.get("id"));
                    let info = chk.as_ref().and_then(|c| c.structs.iter().find(|(k, _)| *k == id).map(|(_, v)| v.clone()));
                    let rim = info.as_ref().and_then(|i| i.rim).or(fin(x.get("rim")));
                    let rim = rim?;
                    if !rim.is_finite() {
                        return None;
                    }
                    let mut bottom = info.as_ref().and_then(|i| i.sump).filter(|b| b.is_finite());
                    if bottom.is_none() {
                        bottom = Some(rim - if units == "m" { 1.5 } else { 5.0 });
                    }
                    let bottom = bottom?;
                    if !(bottom < rim) {
                        return None;
                    }
                    let geo = struct_geom(x, net, &units);
                    let k = struct_type_of(x, net);
                    let out_pipe = pipes_raw.iter().find(|q| q.get("from") == x.get("id"));
                    let to = out_pipe.and_then(|q| {
                        let to_id = q.get("to")?;
                        structures_raw.iter().find(|st| st.get("id") == Some(to_id))
                    });
                    let xg = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
                    let ang = to.map_or(0.0, |t| (xg(t, "y") - xg(x, "y")).atan2(xg(t, "x") - xg(x, "x")));
                    let kind = k.as_ref().and_then(|k| k.get("kind")).and_then(Value::as_str).unwrap_or("manhole");
                    let type_name = k.as_ref().and_then(|k| k.get("name")).cloned().unwrap_or_else(|| json!(""));
                    let shape = geo.get("shape").cloned().unwrap_or_else(|| json!("round"));
                    let has_type = geo.get("type").is_some_and(|v| truthy(Some(v)));
                    let dia = (number(x.get("dia")) / per).max(0.0);
                    let w = if has_type { geo.get("outW").cloned().unwrap_or(Value::Null) } else { num(dia) };
                    let l = if has_type { geo.get("outL").cloned().unwrap_or(Value::Null) } else { num(dia) };
                    Some(json!({
                        "id": x.get("id").cloned().unwrap_or(Value::Null), "name": x.get("name").cloned().unwrap_or(Value::Null),
                        "x": num(xg(x, "x")), "y": num(xg(x, "y")), "rim": num(rim), "bottom": num(bottom),
                        "shape": shape, "w": w, "l": l, "ang": num(ang), "kind": kind,
                        "predefined": predefined_of(kind), "typeName": type_name,
                        "sumpDepth": numeric_or_zero(x.get("sumpDepth")),
                        "rimFrom": info.as_ref().and_then(|i| i.rim_from).map_or(Value::Null, |r| Value::String(r.to_string()))
                    }))
                })
                .collect();
            let pipes: Vec<Value> = pipes_raw
                .iter()
                .filter_map(|q| {
                    let a = structures_raw.iter().find(|st| st.get("id") == q.get("from"))?;
                    let b = structures_raw.iter().find(|st| st.get("id") == q.get("to"))?;
                    let fin_q = |key: &str| q.get(key).and_then(Value::as_f64).filter(|v| v.is_finite());
                    let (up, dn) = (fin_q("invUp")?, fin_q("invDn")?);
                    let d = number(q.get("dia")) / per;
                    if !(d > 0.0) {
                        return None;
                    }
                    let id = string_of(q.get("id"));
                    let info = chk.as_ref().and_then(|c| c.pipes.iter().find(|(k, _)| *k == id).map(|(_, v)| v.clone()));
                    let xg = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
                    let (ax, ay) = (xg(a, "x"), xg(a, "y"));
                    let (bx, by) = (xg(b, "x"), xg(b, "y"));
                    let dia_text =
                        format!("{} {}", to_js_string(q.get("dia").unwrap_or(&Value::Null)), if units == "m" { "mm" } else { "in" });
                    Some(json!({
                        "id": q.get("id").cloned().unwrap_or(Value::Null), "name": q.get("name").cloned().unwrap_or(Value::Null),
                        "a": { "x": num(ax), "y": num(ay), "z": num(up) }, "b": { "x": num(bx), "y": num(by), "z": num(dn) },
                        "dia": num(d), "diaText": dia_text, "len": num(hypot(bx - ax, by - ay)),
                        "slope": info.as_ref().and_then(|i| i.slope).map_or(Value::Null, num),
                        "cover": info.as_ref().and_then(|i| i.cover).map_or(Value::Null, num),
                        "from": a.get("name").cloned().unwrap_or(Value::Null), "to": b.get("name").cloned().unwrap_or(Value::Null)
                    }))
                })
                .collect();
            if let Some(o) = model.as_object_mut() {
                o.insert(
                    "network".into(),
                    json!({
                        "name": net.get("name").cloned().unwrap_or(Value::Null), "type": net.get("type").cloned().unwrap_or(Value::Null),
                        "structures": structures, "pipes": pipes,
                        "rules": net.get("rules").filter(|r| truthy(Some(r))).cloned().unwrap_or(json!({}))
                    }),
                );
            }
        }
    }

    // utility networks (utilnet.js), the water mains (water-objects.js): when the state holds them
    let ground_surface = p.graded().surface.clone().or_else(|| p.eg().surface.clone().map(std::sync::Arc::new));
    if let Some(u) = s.get("utilities").filter(|u| !arr(u.get("runs")).is_empty() || !arr(u.get("nodes")).is_empty()) {
        let uu = crate::utilnet::clean_utilities(Some(u), &units);
        let z = |x: f64, y: f64| ground_surface.as_ref().and_then(|sf| sf.elevation_at(x, y, 1e-6)).filter(|v| v.is_finite());
        let um = crate::utilnet::ifc_model(&uu, if units == "m" { "m" } else { "ft" }, Some(&z));
        if truthy(Some(&um))
            && let Some(o) = model.as_object_mut()
        {
            o.insert("utilities".into(), um);
        }
    }
    if let Some(w) = s.get("water").filter(|w| !arr(w.get("pipes")).is_empty()) {
        let wat = crate::water::clean_water(Some(w), &units);
        let per = crate::pipes::per_unit(&units);
        let z = |x: f64, y: f64| ground_surface.as_ref().and_then(|sf| sf.elevation_at(x, y, 1e-6)).filter(|v| v.is_finite());
        let lay = crate::water_objects::layout(&wat, &units, None, Some(&z));
        let pipes: Vec<Value> = arr(lay.get("pipes"))
            .iter()
            .filter(|p| p.get("kind").and_then(Value::as_str) == Some("pipe"))
            .filter(|p| {
                let fz = |k: &str| p.get(k).and_then(|q| q.get("z")).and_then(Value::as_f64).is_some_and(|z| z.is_finite());
                fz("a") && fz("b") && p.get("d").and_then(Value::as_f64).is_some_and(|d| d > 0.0)
            })
            .map(|p| {
                let d = p.get("d").and_then(Value::as_f64).unwrap_or(0.0);
                json!({
                    "id": p.get("id").cloned().unwrap_or(Value::Null), "name": p.get("name").cloned().unwrap_or(Value::Null),
                    "a": p.get("a").cloned().unwrap_or(Value::Null), "b": p.get("b").cloned().unwrap_or(Value::Null),
                    "dia": num(d / per), "diaText": format!("{} {}", to_js_string(&p.get("d").cloned().unwrap_or(Value::Null)), if units == "m" { "mm" } else { "in" }),
                    "len": p.get("len").cloned().unwrap_or(Value::Null), "cover": lay.get("cover").cloned().unwrap_or(Value::Null)
                })
            })
            .collect();
        let fixtures: Vec<Value> = arr(lay.get("fixtures"))
            .iter()
            .filter(|f| f.get("z").and_then(Value::as_f64).is_some_and(|z| z.is_finite()))
            .map(|f| {
                let d = f.get("dia").and_then(Value::as_f64).filter(|d| d.is_finite()).map_or(0.0, |d| d / per);
                json!({
                    "id": f.get("id").cloned().unwrap_or(Value::Null), "kind": f.get("kind").cloned().unwrap_or(Value::Null),
                    "name": f.get("name").cloned().unwrap_or(Value::Null), "x": f.get("x").cloned().unwrap_or(Value::Null),
                    "y": f.get("y").cloned().unwrap_or(Value::Null), "z": f.get("z").cloned().unwrap_or(Value::Null),
                    "dia": num(d), "angle": f.get("angle").cloned().unwrap_or(Value::Null), "source": f.get("source").cloned().unwrap_or(Value::Null)
                })
            })
            .collect();
        if !pipes.is_empty() {
            let name = w.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or("Water mains");
            if let Some(o) = model.as_object_mut() {
                o.insert(
                    "water".into(),
                    json!({ "name": name, "pipes": pipes, "fixtures": fixtures, "cover": lay.get("cover").cloned().unwrap_or(Value::Null) }),
                );
            }
        }
    }

    // parcels
    for r in arr(s.get("parcels")) {
        if arr(r.get("pts")).len() < 3 {
            continue;
        }
        let Some(parcel) = crate::parcels::clean_parcel(r) else { continue };
        let mut pts: Vec<Value> = Vec::new();
        for c in crate::parcels::courses(&parcel.pts) {
            match c {
                crate::parcels::Course::Line { from, .. } => pts.push(json!({ "x": num(from.x), "y": num(from.y) })),
                crate::parcels::Course::Curve { from, a, .. } => {
                    pts.push(json!({ "x": num(from.x), "y": num(from.y) }));
                    let n = max_f64(2.0, (a.delta / (PI / 36.0)).ceil());
                    let a0 = (from.y - a.c.y).atan2(from.x - a.c.x);
                    let mut k = 1.0;
                    while k < n {
                        let ang = a0 + a.turn * a.delta * k / n;
                        pts.push(json!({ "x": num(a.c.x + a.r * ang.cos()), "y": num(a.c.y + a.r * ang.sin()) }));
                        k += 1.0;
                    }
                }
            }
        }
        let area = crate::parcels::parcel_area(&parcel.pts);
        if let Some(list) = model.get_mut("parcels").and_then(Value::as_array_mut) {
            list.push(json!({
                "id": r.get("id").cloned().unwrap_or(Value::Null), "name": r.get("name").cloned().unwrap_or(Value::Null),
                "pts": pts, "area": num(area)
            }));
        }
    }

    // the building masses
    for m in arr(s.get("masses")) {
        let sf = if m.get("ground").and_then(Value::as_str) == Some("fg") && fg_s.is_some() {
            fg_s.clone().or_else(|| eg_s.clone())
        } else {
            eg_s.clone()
        };
        let elev: Option<Box<dyn Fn(f64, f64) -> Option<f64>>> = sf.as_ref().map(|sf| {
            let sf = sf.clone();
            Box::new(move |x: f64, y: f64| sf.elevation_at(x, y, 1e-6).filter(|z| z.is_finite())) as Box<dyn Fn(f64, f64) -> Option<f64>>
        });
        let z0 = match (crate::massing::clean_mass(m, &units), elev.as_ref()) {
            (Some(mass), Some(e)) => {
                let gr = crate::massing::ground_under(&mass, e.as_ref(), 40);
                if gr.is_some() { crate::massing::base_level(&mass, gr.as_ref()) } else { 0.0 }
            }
            _ => 0.0,
        };
        let parcel_name = arr(s.get("parcels"))
            .iter()
            .find(|r| r.get("id").is_some() && r.get("id") == m.get("parcel"))
            .and_then(|r| r.get("name"))
            .cloned()
            .unwrap_or_else(|| json!(""));
        if let Some(list) = model.get_mut("masses").and_then(Value::as_array_mut) {
            list.push(json!({
                "id": m.get("id").cloned().unwrap_or(Value::Null), "name": m.get("name").cloned().unwrap_or(Value::Null),
                "use": m.get("use").cloned().unwrap_or(Value::Null), "pts": m.get("pts").cloned().unwrap_or(json!([])),
                "floors": m.get("floors").cloned().unwrap_or(Value::Null),
                "floorHeight": m.get("floorHeight").cloned().unwrap_or(Value::Null),
                "z0": num(z0), "base": m.get("base").cloned().unwrap_or(Value::Null),
                "ground": m.get("ground").cloned().unwrap_or(Value::Null), "parcel": parcel_name
            }));
        }
    }
    if let Some(o) = model.as_object_mut() {
        o.insert("notes".into(), Value::Array(notes));
    }
    model
}

/// `modelEmpty(m)`: nothing to write?
pub fn model_empty(m: &Value) -> bool {
    let empty = |k: &str| arr(m.get(k)).is_empty();
    let truthy_key = |k: &str| m.get(k).is_some_and(|v| truthy(Some(v)));
    empty("alignments")
        && empty("corridors")
        && empty("surfaces")
        && empty("pads")
        && !truthy_key("network")
        && !truthy_key("water")
        && !truthy_key("utilities")
        && empty("fences")
        && empty("parcels")
        && empty("landscape")
        && empty("masses")
}
