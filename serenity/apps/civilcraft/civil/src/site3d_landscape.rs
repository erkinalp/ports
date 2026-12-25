//! site3d-landscape.js — 0.7.1 71.19 (FIX-071-CIVIL-3D): what the 3D site view adds for the road and the Landscape
//! workspace. No DOM, no GPU types: the 3D view calls these while it builds its scene, the exporters take the plants
//! written out as plain meshes ([`expand_instances`]).
//!
//! Ported here (the self-contained half of the module):
//!
//! - [`road_mesh`] — the corridor's road body from its sections: lanes, shoulders, gutters, curbs, strips and walks in
//!   their own colours (the daylight slopes are the graded ground); the tie zones where one road lies on another and
//!   the junction corner fills (0.10.1 #1977, 0.12 SU.1937c).
//! - [`hard_mesh`] — paving and paths (slabs with their falls), walls, kerbs, ramps (sloped, with their landings), steps;
//!   the ground callback stands in for the `zAt` field the landscape input attaches to a ramp.
//! - [`ramp_profile`] — a ramp's top along its line: sloped runs with level landings between them.
//! - [`wall_mesh`] — retaining walls of pads and platforms (0.7.1 71.22).
//! - [`proto`], [`plant_parts`], [`plant_instances`] — the plant forms (tree, shrub, grass, climber …), one instance set
//!   per shape (thousands of plants = a few draw calls), the variation seeded per plant, owner de-duplication and the
//!   cap [`MAX_PLANTS_3D`].
//! - [`normalize_model`], [`own_proto`] — a record's own 3D model (0.8 LA.7), normalised to the unit box once;
//!   [`offset_line`] from landscape/planting.js, which [`hard_mesh`] needs for ramps.
//! - [`expand_instances`] — the instances as ordinary triangles for GLB / OBJ / USD (with the 0.7.1 71.26 quaternion
//!   `rot` used by railway sleepers).
//! - [`pick_instances`] — the nearest plant whose box the ray meets.
//!
//! What stays open (the rest of the module): `landscapeInput(project, { species, zAt })` needs the Landscape
//! workspace's own modules — `landscape/planting.js` (`placed`, `speciesIndex`, `unitM`), `landscape/plants.js`
//! (`sizeOf`, `displayName`), `landscape/hardscape.js` (`pavingSurface`, `pathStrip`, `rampLayout`, `hardElements`) —
//! and the project's `state.landscape` (plants, beds, hedges, areas, hardscape, palette, own assets), which the Rust
//! project model does not keep yet (`ifc_civil_model` documents the same gap). The site view's wiring (`site3d.rs`:
//! `SiteInput` carrying corridor sections and `landscape`, `Scene.instances`, the road / hardscape / wall meshes,
//! `pickSite`'s plant branch, `bboxOf`'s plant boxes, `DEFAULT_COLORS` merging [`LANDSCAPE_COLORS`]) is the site3d
//! slice, so the caller here assembles the JS-shaped `corridors` / `hard` / `plants` / walls input.
//!
//! Positions are computed in f64 and stored as f32 where the JS stores into a `Float32Array` (`positions`, `normals`,
//! `colors`, `at`, `size`, `instOwner`); the builder keeps its sums in f64 until [`Builder::done`], as `meshBuilder()`
//! does. Normals, colours and the owner list match the JS at every stage.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Map, Value};

use crate::geo::P2;
use crate::js::{fin, hypot, hypot3, max, min, numf, to_js_string, truthy};
use crate::massing;

/// `MAX_PLANTS_3D`: the most plants the 3D view and the exporters draw.
pub const MAX_PLANTS_3D: usize = 100_000;
/// `SYMBOL_LIMITS.tris` (landscape/symbols.js): the most triangles an own 3D model may have.
pub const MAX_MODEL_TRIS: usize = 50_000;

/// `LANDSCAPE_COLORS`: physical colours (the same on paper and model): road parts, plants, hardscape.
pub const LANDSCAPE_COLORS: [(&str, &str); 17] = [
    ("asphalt", "#55595e"),
    ("shoulder", "#8b8e90"),
    ("concrete", "#c4c0b6"),
    ("strip", "#7f9b5c"),
    ("walk", "#d0cbbf"),
    ("foliage", "#6d9f48"),
    ("evergreen", "#3f7f46"),
    ("semi", "#5a8f45"),
    ("grass", "#9aab58"),
    ("trunk", "#6b4f35"),
    ("flower", "#7b8f4a"),
    ("paving", "#b9b1a2"),
    ("path", "#c7b89a"),
    ("wall", "#9c9488"),
    ("kerb", "#bdb8ad"),
    ("ramp", "#cbc2b0"),
    ("steps", "#c0b9aa"),
];

/// A colour lookup object `C` (`{ ...DEFAULT_COLORS, ...opts.colors }`) restricted to the landscape entries; a missing
/// key reads as undefined (`""` here, so [`rgb_of`] gives black as the JS `rgbOf(undefined)` does).
#[derive(Clone, Debug)]
pub struct Palette {
    entries: Vec<(String, String)>,
}
impl Palette {
    /// The landscape defaults ([`LANDSCAPE_COLORS`]), in order.
    pub fn new() -> Palette {
        Palette { entries: LANDSCAPE_COLORS.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect() }
    }
    /// The same palette with one key overridden (the last assignment wins, as an object spread does).
    pub fn with(mut self, key: &str, color: &str) -> Palette {
        if let Some(e) = self.entries.iter_mut().find(|(k, _)| k == key) {
            e.1 = color.to_string();
        } else {
            self.entries.push((key.to_string(), color.to_string()));
        }
        self
    }
    /// `C[key]` as a string (undefined → `""`).
    pub fn get(&self, key: &str) -> &str {
        self.entries.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v.as_str())
    }
}
impl Default for Palette {
    fn default() -> Self {
        Palette::new()
    }
}

/// `rgbOf(hex)`: `parseInt(String(hex).replace('#', ''), 16) || 0`, split into r, g, b in 0–1.
pub fn rgb_of(hex: &str) -> [f64; 3] {
    let cleaned = hex.replacen('#', "", 1);
    let parsed = parse_int_base16(&cleaned);
    let n = if parsed == 0.0 || parsed.is_nan() { 0.0 } else { parsed };
    let v = n as i64;
    [((v >> 16) & 255) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0]
}

/// JS `parseInt(s, 16)`: leading whitespace, an optional sign, an optional `0x` / `0X`, then hex digits; NaN when there
/// is no digit at all.
fn parse_int_base16(s: &str) -> f64 {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < chars.len() && crate::js::is_ws(chars[i]) {
        i += 1;
    }
    let mut sign = 1.0;
    if let Some(&c) = chars.get(i) {
        if c == '+' {
            i += 1;
        } else if c == '-' {
            sign = -1.0;
            i += 1;
        }
    }
    if chars.get(i) == Some(&'0') && matches!(chars.get(i + 1), Some('x' | 'X')) {
        i += 2;
    }
    let start = i;
    let mut v = 0.0f64;
    while let Some(&c) = chars.get(i) {
        let d = match c {
            '0'..='9' => (c as i32) - ('0' as i32),
            'a'..='f' => (c as i32) - ('a' as i32) + 10,
            'A'..='F' => (c as i32) - ('A' as i32) + 10,
            _ => break,
        };
        v = v * 16.0 + f64::from(d);
        i += 1;
    }
    if i == start { f64::NAN } else { sign * v }
}

// ---------------------------------------------------------------------------- owners

/// A scene owner `{ kind, id, name }` as the JS passes it (`id` / `name` may be undefined).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Owner {
    pub kind: String,
    pub id: Option<Value>,
    pub name: Option<Value>,
}
impl Owner {
    /// Read an owner object; a missing `kind` reads as `"undefined"`.
    pub fn read(v: Option<&Value>) -> Owner {
        Owner {
            kind: v.and_then(|o| o.get("kind")).map_or_else(|| "undefined".to_string(), to_js_string),
            id: v.and_then(|o| o.get("id")).cloned(),
            name: v.and_then(|o| o.get("name")).cloned(),
        }
    }
    /// The key `owner.kind + ':' + owner.id` the plant sets de-duplicate owners by.
    fn key(&self) -> String {
        format!("{}:{}", self.kind, js_str(self.id.as_ref()))
    }
}
impl crate::js::J for Owner {
    fn j(&self) -> Value {
        let mut m = Map::new();
        m.insert("kind".into(), Value::String(self.kind.clone()));
        if let Some(id) = &self.id {
            m.insert("id".into(), id.clone());
        }
        if let Some(n) = &self.name {
            m.insert("name".into(), n.clone());
        }
        Value::Object(m)
    }
}

/// `String(v)` with undefined → `"undefined"` (JS string concatenation).
fn js_str(v: Option<&Value>) -> String {
    v.map_or_else(|| "undefined".to_string(), to_js_string)
}

// ---------------------------------------------------------------------------- the mesh builder

/// One owned mesh, as `meshBuilder().done()` in site3d.js returns it: positions, normals and colours in f32, indices
/// and the per-triangle owner index.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LandscapeMesh {
    pub key: String,
    pub name: String,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub colors: Vec<f32>,
    pub indices: Vec<u32>,
    pub owners: Vec<Owner>,
    pub tri_owner: Vec<u32>,
}

/// `meshBuilder()`: `owner(o)`, `vert(p, n, c)`, `tri(a, b, c)`, `done()`. The JS builder's sums stay f64 until
/// `done()`, which stores them into `Float32Array`s; this builder does the same.
#[derive(Clone, Debug, Default)]
pub struct Builder {
    pos: Vec<f64>,
    nor: Vec<f64>,
    col: Vec<f64>,
    idx: Vec<u32>,
    tri_owner: Vec<u32>,
    owners: Vec<Owner>,
}
impl Builder {
    pub fn new() -> Builder {
        Builder::default()
    }
    /// `owner(o)`: append the owner the following triangles belong to.
    pub fn owner(&mut self, o: Owner) {
        self.owners.push(o);
    }
    /// `tri(a, b, c)`: push one triangle, owned by the last owner (`owners.length - 1`, as the JS typed array stores
    /// it: `-1` wraps to `u32::MAX`).
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
        let t = self.owners.len() as i64 - 1;
        self.tri_owner.push(t as u32);
    }
    /// `vert(p, n, c)`: append a vertex and return its index.
    pub fn vert(&mut self, p: [f64; 3], n: [f64; 3], c: [f64; 3]) -> u32 {
        self.pos.extend_from_slice(&p);
        self.nor.extend_from_slice(&n);
        self.col.extend_from_slice(&c);
        let i = self.pos.len() / 3;
        u32::try_from(i.saturating_sub(1)).unwrap_or(u32::MAX)
    }
    /// `owners.length` (`count()`).
    pub fn count(&self) -> usize {
        self.owners.len()
    }
    /// `done()`: the typed-array form, with `key` and `name` attached by the caller.
    pub fn done(&self, key: &str, name: &str) -> LandscapeMesh {
        let f32s = |v: &[f64]| -> Vec<f32> { v.iter().map(|&x| x as f32).collect() };
        LandscapeMesh {
            key: key.to_string(),
            name: name.to_string(),
            positions: f32s(&self.pos),
            normals: f32s(&self.nor),
            colors: f32s(&self.col),
            indices: self.idx.clone(),
            owners: self.owners.clone(),
            tri_owner: self.tri_owner.clone(),
        }
    }
}

// ---------------------------------------------------------------------------- the road

/// What a section point's code makes of the stretch that ends at it (corridor.js codes; D7.35 parts).
fn part_of(code: &str) -> Option<&'static str> {
    if code.is_empty() || code == "CL" {
        return None;
    }
    if code.starts_with("LANE") || code.starts_with("EOP") {
        return Some("asphalt");
    }
    if code.starts_with("SH") {
        return Some("shoulder");
    }
    if code.starts_with("FL") || code.starts_with("TOC") || code.starts_with("BOC") || code.starts_with("BC") {
        return Some("concrete");
    }
    if code.starts_with("STRIP") {
        return Some("strip");
    }
    if code.starts_with("WALK") {
        return Some("walk");
    }
    None // DL: the daylight slope is the graded ground itself
}

#[derive(Clone, Debug, Default)]
struct SidePt {
    x: f64,
    y: f64,
    z: f64,
    code: String,
    open: bool,
}

/// One side of a section as `[{x, y, z, code, open}]` from the centreline out (the plain assembly: lane, shoulder,
/// shoulder, daylight; `sec[side] = [CL, EOP, SH, DL]`).
fn side_points(sec: &Value, side: &str) -> Vec<SidePt> {
    let det = sec.get("det").and_then(|d| d.get(side));
    if truthy(det) {
        return crate::js::arr(det)
            .iter()
            .enumerate()
            .map(|(i, q)| SidePt {
                x: numf(q.get("x")),
                y: numf(q.get("y")),
                z: numf(q.get("z")),
                code: if i == 0 { "CL".to_string() } else { js_str(q.get("code")) },
                open: truthy(q.get("open")),
            })
            .collect();
    }
    let a = sec.get(side);
    if !truthy(a) {
        return Vec::new();
    }
    let codes = ["CL", "EOP", "SH", "DL"];
    let mut out = Vec::with_capacity(4);
    for (i, code) in codes.iter().enumerate() {
        let q = a.and_then(|a| a.get(i));
        out.push(SidePt {
            x: numf(q.and_then(|q| q.get("x"))),
            y: numf(q.and_then(|q| q.get("y"))),
            z: numf(q.and_then(|q| q.get("z"))),
            code: (*code).to_string(),
            open: q.is_some_and(|q| truthy(q.get("open"))),
        });
    }
    out
}

/// A flat-shaded triangle in local space; faces turned up unless it stands (a curb face).
fn face(b: &mut Builder, a: [f64; 3], b0: [f64; 3], c0: [f64; 3], col: [f64; 3], up: bool) {
    let (ux, uy, uz) = (b0[0] - a[0], b0[1] - a[1], b0[2] - a[2]);
    let (vx, vy, vz) = (c0[0] - a[0], c0[1] - a[1], c0[2] - a[2]);
    let (mut nx, mut ny, mut nz) = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
    let l = hypot3(nx, ny, nz);
    if !(l > 1e-12) {
        return;
    }
    let (mut vb, mut vc) = (b0, c0);
    if up && nz < 0.0 {
        nx = -nx;
        ny = -ny;
        nz = -nz;
        std::mem::swap(&mut vb, &mut vc);
    }
    let n = [nx / l, ny / l, nz / l];
    let ia = b.vert(a, n, col);
    let ib = b.vert(vb, n, col);
    let ic = b.vert(vc, n, col);
    b.tri(ia, ib, ic);
}

/// `roadMesh(B, corridors, L, exag, C)`: the corridor's road body from its sections, returns how many stretches were
/// drawn. `corridors` entries are site3d's: `{ id, name, sections: [{ L, R, det?: { L, R }, tie? }], cornerFill? }`.
/// `l` maps a project point to the scene's local coordinates (`[x - origin.x, y - origin.y, (z - origin.z) * exag]`).
pub fn road_mesh(b: &mut Builder, corridors: &[Value], l: &dyn Fn(f64, f64, f64) -> [f64; 3], _exag: f64, c: &Palette) -> usize {
    let mut n = 0usize;
    for cor in corridors {
        let secs = crate::js::arr(cor.get("sections"));
        if secs.len() < 2 {
            continue;
        }
        b.owner(Owner { kind: "alignment".to_string(), id: cor.get("id").cloned(), name: cor.get("name").cloned() });
        for i in 0..secs.len().saturating_sub(1) {
            let (sa, sb) = match (secs.get(i), secs.get(i + 1)) {
                (Some(a), Some(b)) => (a, b),
                _ => continue,
            };
            for side in ["L", "R"] {
                // 0.10.1 #1977: where this road lies ON the road or pad it joins (both sections in the tie zone) that
                // one is drawn, not this
                if truthy(sa.get("tie")) && truthy(sb.get("tie")) {
                    continue;
                }
                let a = side_points(sa, side);
                let bs = side_points(sb, side);
                let mut by_code: HashMap<String, usize> = HashMap::new();
                for (k, q) in bs.iter().enumerate() {
                    by_code.insert(q.code.clone(), k);
                }
                for k in 1..a.len() {
                    let (Some(&kb), Some(&kb0)) = (by_code.get(&a[k].code), by_code.get(&a[k - 1].code)) else {
                        continue;
                    };
                    let (Some(ak), Some(akm1), Some(bk), Some(bkm1)) = (a.get(k), a.get(k - 1), bs.get(kb), bs.get(kb0)) else {
                        continue;
                    };
                    // an opening for another road's mouth is pavement
                    let part = if ak.open && bk.open { Some("asphalt") } else { part_of(&ak.code) };
                    let Some(part) = part else {
                        continue;
                    };
                    let p0 = l(akm1.x, akm1.y, akm1.z);
                    let p1 = l(ak.x, ak.y, ak.z);
                    let q0 = l(bkm1.x, bkm1.y, bkm1.z);
                    let q1 = l(bk.x, bk.y, bk.z);
                    let col = rgb_of(c.get(part));
                    let standing = ak.code.starts_with("TOC") || ak.code.starts_with("BC");
                    face(b, p0, p1, q1, col, !standing);
                    face(b, p0, q1, q0, col, !standing);
                    n += 1;
                }
            }
        }
        // 0.12 SU.1937c: the pavement inside each curb return of a junction (corner polygon fans from junction-corner.js)
        for f in crate::js::arr(cor.get("cornerFill")) {
            for tri in crate::js::arr(f.get("fan")) {
                let t = crate::js::arr(Some(tri));
                let p = |k: usize| -> [f64; 3] {
                    let q = t.get(k);
                    l(numf(q.and_then(|q| q.get("x"))), numf(q.and_then(|q| q.get("y"))), numf(q.and_then(|q| q.get("z"))))
                };
                face(b, p(0), p(1), p(2), rgb_of(c.get("asphalt")), true);
                n += 1;
            }
        }
    }
    n
}

// ---------------------------------------------------------------------------- hardscape

/// A solid between a top and a bottom outline of the same points (closed: a slab; open strips use `closed = false`).
fn solid(b: &mut Builder, top: &[[f64; 3]], bot: &[[f64; 3]], col: [f64; 3], closed: bool) {
    let n = top.len();
    if n < 3 {
        return;
    }
    let nan3 = [f64::NAN; 3];
    let pts: Vec<P2> = top.iter().map(|p| P2 { x: p[0], y: p[1] }).collect();
    let tri = massing::triangulate(&pts);
    let mut i = 0usize;
    while i + 2 < tri.len() {
        let ta = tri[i];
        let tb = tri[i + 1];
        let tc = tri[i + 2];
        let top_at = |k: usize| top.get(k).copied().unwrap_or(nan3);
        let bot_at = |k: usize| bot.get(k).copied().unwrap_or(nan3);
        face(b, top_at(ta), top_at(tb), top_at(tc), col, true);
        face(b, bot_at(ta), bot_at(tc), bot_at(tb), col, false);
        i += 3;
    }
    let count = if closed { n } else { n.saturating_sub(1) };
    for i in 0..count {
        let j = (i + 1) % n;
        let top_at = |k: usize| top.get(k).copied().unwrap_or(nan3);
        let bot_at = |k: usize| bot.get(k).copied().unwrap_or(nan3);
        face(b, top_at(i), bot_at(i), bot_at(j), col, false);
        face(b, top_at(i), bot_at(j), top_at(j), col, false);
    }
}

/// A point of a strip's left or right line: `{x, y, z, zb?}`.
#[derive(Clone, Copy, Debug, Default)]
struct LinePt {
    x: f64,
    y: f64,
    z: f64,
    zb: Option<f64>,
}
fn line_pt(q: &Value) -> LinePt {
    let zb = match q.get("zb") {
        None | Some(Value::Null) => None,
        Some(v) => Some(numf(Some(v))),
    };
    LinePt { x: numf(q.get("x")), y: numf(q.get("y")), z: numf(q.get("z")), zb }
}

/// A strip between a left and a right line (same count, with z), thickness `th` below: top, bottom, both sides, both
/// ends.
fn strip(b: &mut Builder, left: &[LinePt], right: &[LinePt], th: f64, l: &dyn Fn(f64, f64, f64) -> [f64; 3], col: [f64; 3]) {
    let n = left.len();
    if n == 0 {
        return;
    }
    let nanpt = LinePt { x: f64::NAN, y: f64::NAN, z: f64::NAN, zb: None };
    let t = |q: &LinePt| l(q.x, q.y, q.z);
    let d = |q: &LinePt| l(q.x, q.y, q.zb.unwrap_or(q.z - th));
    let lget = |k: usize| left.get(k).copied().unwrap_or(nanpt);
    let rget = |k: usize| right.get(k).copied().unwrap_or(nanpt);
    for i in 0..n.saturating_sub(1) {
        let (li, li1, ri, ri1) = (lget(i), lget(i + 1), rget(i), rget(i + 1));
        let a = t(&li);
        let b_ = t(&li1);
        let c = t(&ri1);
        let dd = t(&ri);
        face(b, a, b_, c, col, true);
        face(b, a, c, dd, col, true);
        let a2 = d(&li);
        let b2 = d(&li1);
        let c2 = d(&ri1);
        let d2 = d(&ri);
        face(b, a2, c2, b2, col, false);
        face(b, a2, d2, c2, col, false);
        face(b, a, a2, b2, col, false);
        face(b, a, b2, b_, col, false);
        face(b, dd, c2, d2, col, false);
        face(b, dd, c, c2, col, false);
    }
    let ends: [usize; 2] = if n == 1 { [0, 0] } else { [0, n - 1] };
    for i in ends {
        let (li, ri) = (lget(i), rget(i));
        let a = t(&li);
        let dd = t(&ri);
        let a2 = d(&li);
        let d2 = d(&ri);
        face(b, a, a2, d2, col, false);
        face(b, a, d2, dd, col, false);
    }
}

/// `rampLayout(...)`'s fields [`ramp_profile`] reads: the run count and the start / end elevations.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RampLay {
    pub runs: f64,
    pub zs: f64,
    pub ze: f64,
}
impl RampLay {
    /// Read `{ runs, zs, ze }` from a ramp element's `lay` (missing fields read as NaN, which the JS `|| 1` / NaN
    /// arithmetic turn into the same values).
    pub fn read(v: Option<&Value>) -> RampLay {
        RampLay { runs: numf(v.and_then(|x| x.get("runs"))), zs: numf(v.and_then(|x| x.get("zs"))), ze: numf(v.and_then(|x| x.get("ze"))) }
    }
}

/// The ramp's top along its line: sloped runs with level landings between them.
#[derive(Clone, Debug, PartialEq)]
pub struct RampProfile {
    pub breaks: Vec<f64>,
    zs: f64,
    ze: f64,
    len: f64,
    fallback: bool,
    run: f64,
    runs: f64,
    landing: f64,
    dz: f64,
}
impl RampProfile {
    /// The top elevation at `s` along the ramp line.
    pub fn z_at(&self, s: f64) -> f64 {
        if self.fallback {
            return self.zs + if self.len > 0.0 { (s / self.len) * (self.ze - self.zs) } else { 0.0 };
        }
        let per = self.run + self.landing;
        let k = min(self.runs - 1.0, (s / per).floor());
        let u = s - k * per;
        self.zs + self.dz * k + if u >= self.run { self.dz } else { (self.dz * max(0.0, u)) / self.run }
    }
}

/// `rampProfile(len, lay, landing)`: `breaks` = the stations where a landing starts / ends; `z_at(s)` = the elevation.
pub fn ramp_profile(len: f64, lay: &RampLay, landing: f64) -> RampProfile {
    let r = if lay.runs == 0.0 || lay.runs.is_nan() { 1.0 } else { lay.runs };
    let runs = max(1.0, r);
    let lands = max(0.0, runs - 1.0);
    let run = (len - lands * landing) / runs;
    let dz = (lay.ze - lay.zs) / runs;
    if !(run > 1e-9) {
        return RampProfile { breaks: Vec::new(), zs: lay.zs, ze: lay.ze, len, fallback: true, run, runs, landing, dz };
    }
    let mut breaks = Vec::new();
    let mut k = 1i64;
    while (k as f64) <= lands {
        let kf = k as f64;
        breaks.push(kf * run + (kf - 1.0) * landing);
        breaks.push(kf * (run + landing));
        k += 1;
    }
    RampProfile { breaks, zs: lay.zs, ze: lay.ze, len, fallback: false, run, runs, landing, dz }
}

/// `offsetLine(pts, d)` from landscape/planting.js: a polyline moved `d` to its left (the normal is the left of each
/// segment; a corner is mitred, the cos clamped to ≥ 0.25).
fn offset_line(pts: &[P2], d: f64) -> Vec<P2> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    let nrm = |a: P2, b: P2| -> P2 {
        let l = hypot(b.x - a.x, b.y - a.y);
        let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
        P2 { x: -(b.y - a.y) / l, y: (b.x - a.x) / l }
    };
    for i in 0..n {
        let p = pts[i];
        let n0 = if i > 0 { Some(nrm(pts[i - 1], p)) } else { None };
        let n1 = if i + 1 < n { Some(nrm(p, pts[i + 1])) } else { None };
        let raw = match (n0, n1) {
            (Some(a), Some(b)) => (a.x + b.x, a.y + b.y),
            (Some(a), None) => (a.x, a.y),
            (None, Some(b)) => (b.x, b.y),
            (None, None) => (0.0, 0.0),
        };
        let lm = hypot(raw.0, raw.1);
        let lm = if lm != 0.0 && !lm.is_nan() { lm } else { 1.0 };
        let m = P2 { x: raw.0 / lm, y: raw.1 / lm };
        let cos = match (n0, n1) {
            (Some(_), Some(b)) => max(0.25, m.x * b.x + m.y * b.y),
            _ => 1.0,
        };
        out.push(P2 { x: p.x + (m.x * d) / cos, y: p.y + (m.y * d) / cos });
    }
    out
}

/// `C[kind] || C.paving` for hardscape elements.
fn hard_color(c: &Palette, kind: &str) -> String {
    let v = c.get(kind);
    if !v.is_empty() { v.to_string() } else { c.get("paving").to_string() }
}

/// One station of the ramp top (the JS `at(i, f)` closure inside `hardMesh`): both sides, left then right.
#[allow(clippy::too_many_arguments)]
fn ramp_at(
    i: usize,
    f: f64,
    cum: &[f64],
    lf: &[P2],
    rt: &[P2],
    prof: &RampProfile,
    slab: f64,
    z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>,
    left: &mut Vec<LinePt>,
    right: &mut Vec<LinePt>,
) {
    let ci = cum.get(i).copied().unwrap_or(f64::NAN);
    let ci1 = cum.get(i + 1).copied().unwrap_or(f64::NAN);
    let s = ci + f * (ci1 - ci);
    let z = prof.z_at(s);
    for (src, dst) in [(lf, left), (rt, right)] {
        let a = src.get(i).copied().unwrap_or(P2 { x: f64::NAN, y: f64::NAN });
        let b = src.get(i + 1).copied().unwrap_or(P2 { x: f64::NAN, y: f64::NAN });
        let x = a.x + f * (b.x - a.x);
        let y = a.y + f * (b.y - a.y);
        let g = z_at.and_then(|za| za(x, y)).filter(|v| v.is_finite());
        let base = z - slab;
        let zb = min(base, g.unwrap_or(base));
        dst.push(LinePt { x, y, z, zb: Some(zb) });
    }
}

/// `hardMesh(B, hard, L, exag, C)`: paving and paths (slabs with their falls), walls, kerbs, ramps (sloped, with their
/// landings), steps; returns how many elements were drawn. `z_at` is the ground under a ramp (the `zAt` callback the
/// landscape input attaches to each ramp; `None` = no ground, so the ramp's bottom is `z - slab`).
pub fn hard_mesh(
    b: &mut Builder,
    hard: &[Value],
    l: &dyn Fn(f64, f64, f64) -> [f64; 3],
    _exag: f64,
    c: &Palette,
    z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>,
) -> usize {
    let mut n = 0usize;
    for h in hard {
        let kind = h.get("kind").map_or_else(|| "undefined".to_string(), to_js_string);
        let col = rgb_of(&hard_color(c, &kind));
        b.owner(Owner::read(h.get("owner")));
        if kind == "paving" {
            let all = crate::js::arr(h.get("top"));
            let top: Vec<&Value> = all.iter().filter(|q| fin(q.get("z")).is_some()).collect();
            if top.len() < 3 || top.len() != all.len() {
                continue;
            }
            let th = numf(h.get("th"));
            let top_pts: Vec<[f64; 3]> = top.iter().map(|q| l(numf(q.get("x")), numf(q.get("y")), numf(q.get("z")))).collect();
            let bot_pts: Vec<[f64; 3]> = top.iter().map(|q| l(numf(q.get("x")), numf(q.get("y")), numf(q.get("z")) - th)).collect();
            solid(b, &top_pts, &bot_pts, col, true);
        } else if kind == "path" {
            let left: Vec<LinePt> = crate::js::arr(h.get("left")).iter().map(line_pt).collect();
            let right: Vec<LinePt> = crate::js::arr(h.get("right")).iter().map(line_pt).collect();
            strip(b, &left, &right, numf(h.get("th")), l, col);
        } else if kind == "ramp" {
            let pv = crate::js::arr(h.get("pts"));
            let pts: Vec<P2> = pv.iter().map(|q| P2 { x: numf(q.get("x")), y: numf(q.get("y")) }).collect();
            let mut cum = vec![0.0f64];
            for i in 1..pts.len() {
                let a = pts[i - 1];
                let b_ = pts[i];
                let prev = cum.get(i - 1).copied().unwrap_or(0.0);
                cum.push(prev + hypot(b_.x - a.x, b_.y - a.y));
            }
            let len = cum.last().copied().unwrap_or(0.0);
            if !(len > 1e-9) {
                continue;
            }
            let width = numf(h.get("width"));
            let lf = offset_line(&pts, width / 2.0);
            let rt = offset_line(&pts, -width / 2.0);
            let prof = ramp_profile(len, &RampLay::read(h.get("lay")), numf(h.get("landing")));
            let slab = numf(h.get("slab"));
            let mut left: Vec<LinePt> = Vec::new();
            let mut right: Vec<LinePt> = Vec::new();
            for i in 0..pts.len().saturating_sub(1) {
                let ci = cum.get(i).copied().unwrap_or(f64::NAN);
                let ci1 = cum.get(i + 1).copied().unwrap_or(f64::NAN);
                let mut fs = vec![0.0f64];
                for &s in &prof.breaks {
                    if s > ci + 1e-9 && s < ci1 - 1e-9 {
                        fs.push((s - ci) / (ci1 - ci));
                    }
                }
                for f in fs {
                    ramp_at(i, f, &cum, &lf, &rt, &prof, slab, z_at, &mut left, &mut right);
                }
            }
            if pts.len() >= 2 {
                ramp_at(pts.len() - 2, 1.0, &cum, &lf, &rt, &prof, slab, z_at, &mut left, &mut right);
            }
            strip(b, &left, &right, slab, l, col);
        } else if truthy(h.get("el")) {
            if let Some(e) = h.get("el") {
                let body = e.get("body");
                let bk = body.and_then(|x| x.get("kind")).map_or_else(|| "undefined".to_string(), to_js_string);
                let list: Vec<&Value> = if bk == "prisms" {
                    crate::js::arr(body.and_then(|x| x.get("list"))).iter().collect()
                } else if bk == "prism" {
                    body.into_iter().collect()
                } else {
                    Vec::new()
                };
                let at = e.get("at");
                let ax = numf(at.and_then(|a| a.get("x")));
                let ay = numf(at.and_then(|a| a.get("y")));
                let az = numf(at.and_then(|a| a.get("z")));
                for pr in list {
                    let pts = crate::js::arr(pr.get("pts"));
                    let z1 = numf(pr.get("z1"));
                    let z0 = numf(pr.get("z0"));
                    let top: Vec<[f64; 3]> = pts.iter().map(|q| l(numf(q.get("x")) + ax, numf(q.get("y")) + ay, az + z1)).collect();
                    let bot: Vec<[f64; 3]> = pts.iter().map(|q| l(numf(q.get("x")) + ax, numf(q.get("y")) + ay, az + z0)).collect();
                    solid(b, &top, &bot, col, true);
                }
            }
        } else {
            continue;
        }
        n += 1;
    }
    n
}

// ---------------------------------------------------------------------------- retaining walls (0.7.1 71.22)

/// `wallMesh(B, list, L, C)`: retaining walls of pads and platforms (sides.js wallRuns): between the pad edge and the
/// outer face, from the lower to the higher of the pad and the ground at each station; every run one solid, owned by
/// its pad or platform. `list` = `[{ walls: [{ pts: [{ x, y, ox, oy, top, bottom }], closed }], owner }]`.
pub fn wall_mesh(b: &mut Builder, list: &[Value], l: &dyn Fn(f64, f64, f64) -> [f64; 3], c: &Palette) -> usize {
    let mut n = 0usize;
    let col = rgb_of(c.get("wall"));
    for it in list {
        for w in crate::js::arr(it.get("walls")) {
            let pts = crate::js::arr(w.get("pts"));
            let m = pts.len();
            if m < 2 {
                continue;
            }
            b.owner(Owner::read(it.get("owner")));
            let closed = truthy(w.get("closed"));
            let segs = if closed { m } else { m.saturating_sub(1) };
            let ip = |p: &Value, z: f64| l(numf(p.get("x")), numf(p.get("y")), z);
            let op = |p: &Value, z: f64| l(numf(p.get("ox")), numf(p.get("oy")), z);
            for i in 0..segs {
                let (a, bb) = (pts.get(i), pts.get((i + 1) % m));
                let (Some(a), Some(bb)) = (a, bb) else {
                    continue;
                };
                let (at, ab) = (numf(a.get("top")), numf(a.get("bottom")));
                let (bt, bbot) = (numf(bb.get("top")), numf(bb.get("bottom")));
                face(b, ip(a, at), op(a, at), op(bb, bt), col, true);
                face(b, ip(a, at), op(bb, bt), ip(bb, bt), col, true);
                face(b, ip(a, ab), op(bb, bbot), op(a, ab), col, false);
                face(b, ip(a, ab), ip(bb, bbot), op(bb, bbot), col, false);
                face(b, ip(a, ab), ip(bb, bt), ip(bb, bbot), col, false);
                face(b, ip(a, ab), ip(a, at), ip(bb, bt), col, false);
                face(b, op(a, ab), op(bb, bbot), op(bb, bt), col, false);
                face(b, op(a, ab), op(bb, bt), op(a, at), col, false);
            }
            if !closed {
                for p in [pts.first(), pts.last()].into_iter().flatten() {
                    let (pt, pb) = (numf(p.get("top")), numf(p.get("bottom")));
                    face(b, ip(p, pb), op(p, pb), op(p, pt), col, false);
                    face(b, ip(p, pb), op(p, pt), ip(p, pt), col, false);
                }
            }
            n += 1;
        }
    }
    n
}

// ---------------------------------------------------------------------------- plants

/// A unit shape: x and y in −0.5 … 0.5, z in 0 … 1 (scaled to a plant's width and height). Positions, normals and
/// indices are the typed arrays the JS keeps (`Float32Array` / `Uint32Array`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proto {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub indices: Vec<u32>,
}

fn proto_shape(shape: &str) -> Proto {
    let mut pos: Vec<f64> = Vec::new();
    let mut nor: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut v = |x: f64, y: f64, z: f64, nx: f64, ny: f64, nz: f64| -> u32 {
        pos.extend_from_slice(&[x, y, z]);
        let l = hypot3(nx, ny, nz);
        let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
        nor.extend_from_slice(&[nx / l, ny / l, nz / l]);
        u32::try_from(pos.len() / 3).unwrap_or(u32::MAX).saturating_sub(1)
    };
    const S: usize = 12;
    if shape == "sphere" || shape == "dome" {
        let r = if shape == "dome" { 4usize } else { 8usize };
        let rf = r as f64;
        let a0 = if shape == "dome" { 0.0 } else { -std::f64::consts::FRAC_PI_2 };
        for ring in 0..=r {
            let a = a0 + ((std::f64::consts::FRAC_PI_2 - a0) * (ring as f64)) / rf;
            let cz = a.sin();
            let cr = a.cos();
            for k in 0..S {
                let b = (2.0 * std::f64::consts::PI * (k as f64)) / S as f64;
                let _ = v(
                    0.5 * cr * b.cos(),
                    0.5 * cr * b.sin(),
                    if shape == "dome" { cz } else { 0.5 + 0.5 * cz },
                    cr * b.cos(),
                    cr * b.sin(),
                    cz,
                );
            }
        }
        for r0 in 0..r {
            for k in 0..S {
                let a = (r0 * S + k) as u32;
                let b = (r0 * S + (k + 1) % S) as u32;
                let step = S as u32;
                idx.extend_from_slice(&[a, b, b + step, a, b + step, a + step]);
            }
        }
    } else {
        // 'cone' and 'cyl': a ring at the bottom, a ring (or the tip) at the top, a bottom cap
        let top = if shape == "cyl" { 0.5 } else { 0.0 };
        let n = if shape == "cyl" { 8usize } else { S };
        let nf = n as f64;
        for k in 0..n {
            let b = (2.0 * std::f64::consts::PI * (k as f64)) / nf;
            let (c, s_) = (b.cos(), b.sin());
            let nz = if shape == "cyl" { 0.0 } else { 0.5 };
            let _ = v(0.5 * c, 0.5 * s_, 0.0, c, s_, nz);
            let _ = v(top * c, top * s_, 1.0, c, s_, nz);
        }
        for k in 0..n {
            let a = (2 * k) as u32;
            let b = (2 * ((k + 1) % n)) as u32;
            idx.extend_from_slice(&[a, b, b + 1, a, b + 1, a + 1]);
        }
        let cb = v(0.0, 0.0, 0.0, 0.0, 0.0, -1.0);
        let mut ring: Vec<u32> = Vec::with_capacity(n);
        for k in 0..n {
            let b = (2.0 * std::f64::consts::PI * (k as f64)) / nf;
            ring.push(v(0.5 * b.cos(), 0.5 * b.sin(), 0.0, 0.0, 0.0, -1.0));
        }
        for k in 0..n {
            let k1 = ring.get((k + 1) % n).copied().unwrap_or(0);
            let k0 = ring.get(k).copied().unwrap_or(0);
            idx.extend_from_slice(&[cb, k1, k0]);
        }
        if shape == "cyl" {
            let ct = v(0.0, 0.0, 1.0, 0.0, 0.0, 1.0);
            let mut rt: Vec<u32> = Vec::with_capacity(n);
            for k in 0..n {
                let b = (2.0 * std::f64::consts::PI * (k as f64)) / nf;
                rt.push(v(0.5 * b.cos(), 0.5 * b.sin(), 1.0, 0.0, 0.0, 1.0));
            }
            for k in 0..n {
                let k0 = rt.get(k).copied().unwrap_or(0);
                let k1 = rt.get((k + 1) % n).copied().unwrap_or(0);
                idx.extend_from_slice(&[ct, k0, k1]);
            }
        }
    }
    Proto { positions: pos.iter().map(|&x| x as f32).collect(), normals: nor.iter().map(|&x| x as f32).collect(), indices: idx }
}

struct CacheEntry {
    proto: Arc<Proto>,
    sig: Option<String>,
}

fn protos() -> &'static Mutex<HashMap<String, CacheEntry>> {
    static PROTOS: OnceLock<Mutex<HashMap<String, CacheEntry>>> = OnceLock::new();
    PROTOS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// `proto(shape)`: the unit shape, built once and shared (the JS `PROTOS` Map; `"sphere"`, `"dome"`, `"cone"`,
/// `"cyl"`, or `"own:<id>"` registered by [`own_proto`]).
pub fn proto(shape: &str) -> Arc<Proto> {
    let mut map = protos().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(e) = map.get(shape) {
        return e.proto.clone();
    }
    let p = Arc::new(proto_shape(shape));
    map.insert(shape.to_string(), CacheEntry { proto: p.clone(), sig: None });
    p
}

/// `ownProto(id, a)`: register a record's own model as the shape `"own:<id>"`. It is normalised once; an asset that
/// does not read is left out (its cache entry dropped). A second call with the same lengths is a no-op.
pub fn own_proto(id: &str, positions: &[f64], indices: &[f64]) {
    let key = format!("own:{id}");
    let sig = format!("{}:{}", positions.len(), indices.len());
    let mut map = protos().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(was) = map.get(&key) {
        if was.sig.as_deref() == Some(sig.as_str()) {
            return;
        }
    }
    match normalize_model(positions, indices, None) {
        Ok(norm) => {
            map.insert(key, CacheEntry { proto: Arc::new(norm), sig: Some(sig) });
        }
        Err(_) => {
            map.remove(&key);
        }
    }
}

/// Store three consecutive f32 values at `o` when the slice is long enough (typed-array assignment semantics).
fn set3(v: &mut [f32], o: usize, x: f32, y: f32, z: f32) {
    if let Some(s) = v.get_mut(o) {
        *s = x;
    }
    if let Some(s) = v.get_mut(o + 1) {
        *s = y;
    }
    if let Some(s) = v.get_mut(o + 2) {
        *s = z;
    }
}

/// `normalizeModel(positions, indices, { maxTris })` from landscape/symbols.js (0.8 LA.7): flat-shaded, three corners
/// per triangle, in the unit box (x, y −0.5 … 0.5, z 0 … 1). `Err("too-big")` past `maxTris` (default
/// [`MAX_MODEL_TRIS`]); `Err("empty")` when the arrays hold no triangle or a bad value.
pub fn normalize_model(positions: &[f64], indices: &[f64], max_tris: Option<usize>) -> Result<Proto, &'static str> {
    let max_tris = max_tris.unwrap_or(MAX_MODEL_TRIS);
    let p = positions;
    let ix = indices;
    if (ix.len() as f64) / 3.0 > max_tris as f64 {
        return Err("too-big");
    }
    let nv = (p.len() as f64) / 3.0;
    if p.len() < 9
        || ix.len() < 3
        || p.iter().any(|v| !v.is_finite())
        || ix.iter().any(|v| !crate::js::is_integer(*v) || *v < 0.0 || *v >= nv)
    {
        return Err("empty");
    }
    let (mut x0, mut y0, mut z0) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1, mut z1) = (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut i = 0usize;
    while i + 2 < p.len() {
        x0 = min(x0, p[i]);
        x1 = max(x1, p[i]);
        y0 = min(y0, p[i + 1]);
        y1 = max(y1, p[i + 1]);
        z0 = min(z0, p[i + 2]);
        z1 = max(z1, p[i + 2]);
        i += 3;
    }
    let mw = max(x1 - x0, y1 - y0);
    let w = if mw != 0.0 && !mw.is_nan() { mw } else { 1.0 };
    let mh = z1 - z0;
    let h = if mh != 0.0 && !mh.is_nan() { mh } else { 1.0 };
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let total = ix.len().saturating_mul(3);
    let mut pos = vec![0.0f32; total];
    let mut nor = vec![0.0f32; total];
    let mut out_idx = vec![0u32; ix.len()];
    let mut t = 0usize;
    while t + 2 < ix.len() {
        let mut c = [[0.0f64; 3]; 3];
        for k in 0..3 {
            let idx = ix.get(t + k).copied().unwrap_or(f64::NAN);
            let vi = if idx >= 0.0 && idx.is_finite() { (idx as usize).saturating_mul(3) } else { usize::MAX };
            let px = p.get(vi).copied().unwrap_or(f64::NAN);
            let py = p.get(vi + 1).copied().unwrap_or(f64::NAN);
            let pz = p.get(vi + 2).copied().unwrap_or(f64::NAN);
            c[k] = [(px - cx) / w, (py - cy) / w, (pz - z0) / h];
        }
        let (ux, uy, uz) = (c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]);
        let (vx, vy, vz) = (c[2][0] - c[0][0], c[2][1] - c[0][1], c[2][2] - c[0][2]);
        let mut nx = uy * vz - uz * vy;
        let mut ny = uz * vx - ux * vz;
        let mut nz = ux * vy - uy * vx;
        let l = hypot3(nx, ny, nz);
        let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
        nx /= l;
        ny /= l;
        nz /= l;
        for k in 0..3 {
            let o = (t + k).saturating_mul(3);
            set3(&mut pos, o, c[k][0] as f32, c[k][1] as f32, c[k][2] as f32);
            set3(&mut nor, o, nx as f32, ny as f32, nz as f32);
            if let Some(slot) = out_idx.get_mut(t + k) {
                *slot = u32::try_from(t + k).unwrap_or(u32::MAX);
            }
        }
        t += 3;
    }
    Ok(Proto { positions: pos, normals: nor, indices: out_idx })
}

/// A plant as the landscape input hands it to [`plant_instances`] (metres, the size the plan shows).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plant {
    pub x: f64,
    pub y: f64,
    /// `null` when the plant stands on the ground passed to [`plant_instances`] (`groundZ`)
    pub z: Option<f64>,
    pub h: f64,
    pub s: f64,
    pub type_: String,
    pub form: String,
    pub foliage: String,
    pub owner: Owner,
    pub seed: String,
    /// 0.8 LA.7: the id of the plant's own 3D model (registered with [`own_proto`])
    pub own: Option<String>,
    /// 0.8 LA.7: the simple mass (a sphere) instead of the built-in forms
    pub simple: bool,
}
impl Plant {
    /// Read a plant object `{ x, y, z, h, s, type, form, foliage, owner, seed, own?, simple? }`.
    pub fn read(v: &Value) -> Plant {
        let z = v.get("z").and_then(Value::as_f64).filter(|x| x.is_finite());
        Plant {
            x: numf(v.get("x")),
            y: numf(v.get("y")),
            z,
            h: numf(v.get("h")),
            s: numf(v.get("s")),
            type_: v.get("type").map_or_else(|| "undefined".to_string(), to_js_string),
            form: v.get("form").map_or_else(|| "undefined".to_string(), to_js_string),
            foliage: v.get("foliage").map_or_else(|| "undefined".to_string(), to_js_string),
            owner: Owner::read(v.get("owner")),
            seed: v.get("seed").map_or_else(|| "undefined".to_string(), to_js_string),
            own: if truthy(v.get("own")) { Some(js_str(v.get("own"))) } else { None },
            simple: truthy(v.get("simple")),
        }
    }
}

/// One part of a plant: `[shape, z0 (fraction of h), height (fraction), width (fraction of the spread), colour token]`.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantPart {
    pub shape: String,
    pub z0: f64,
    pub height: f64,
    pub width: f64,
    pub token: Option<String>,
}
impl PlantPart {
    fn new(shape: &str, z0: f64, height: f64, width: f64, token: Option<&str>) -> PlantPart {
        PlantPart { shape: shape.to_string(), z0, height, width, token: token.map(str::to_string) }
    }
    /// The JS array `[shape, z0, height, width, token]`.
    pub fn j(&self) -> Value {
        Value::Array(vec![
            Value::String(self.shape.clone()),
            crate::js::jnum(self.z0),
            crate::js::jnum(self.height),
            crate::js::jnum(self.width),
            match &self.token {
                Some(t) => Value::String(t.clone()),
                None => Value::Null,
            },
        ])
    }
}

/// `plantParts(p)`: the parts of one plant (a tree a trunk and a round crown, a cone for a conifer, a tuft high on a
/// tall trunk for a palm; a shrub, hedge plant, perennial or groundcover a dome; a grass a tuft (cone); a climber a thin
/// column).
pub fn plant_parts(p: &Plant) -> Vec<PlantPart> {
    if let Some(own) = &p.own {
        return vec![PlantPart::new(&format!("own:{own}"), 0.0, 1.0, 1.0, None)];
    }
    if p.simple {
        return vec![PlantPart::new("sphere", 0.0, 1.0, 1.0, None)];
    }
    if p.type_ == "tree" {
        if p.form == "palm" {
            return vec![
                PlantPart::new("cyl", 0.0, 0.8, 0.07, Some("trunk")),
                PlantPart::new("sphere", 0.66, 0.34, 1.0, Some("evergreen")),
            ];
        }
        if p.form == "conifer" {
            return vec![PlantPart::new("cyl", 0.0, 0.18, 0.08, Some("trunk")), PlantPart::new("cone", 0.1, 0.9, 1.0, Some("evergreen"))];
        }
        if p.form == "columnar" {
            return vec![PlantPart::new("cyl", 0.0, 0.15, 0.12, Some("trunk")), PlantPart::new("sphere", 0.08, 0.92, 1.0, None)];
        }
        return vec![
            PlantPart::new("cyl", 0.0, 0.4, 0.07, Some("trunk")),
            PlantPart::new("sphere", 0.28, 0.72, if p.form == "upright" { 0.8 } else { 1.0 }, None),
        ];
    }
    if p.type_ == "grass" {
        return vec![PlantPart::new("cone", 0.0, 1.0, 1.0, Some("grass"))];
    }
    if p.type_ == "climber" {
        return vec![PlantPart::new("cyl", 0.0, 1.0, 0.3, None)];
    }
    if p.type_ == "perennial" {
        return vec![PlantPart::new("dome", 0.0, 1.0, 1.0, Some("flower"))];
    }
    vec![PlantPart::new("dome", 0.0, 1.0, 1.0, None)] // shrub, hedge, groundcover
}

/// `hash(s)` inside `plantInstances`: FNV-1a over the UTF-16 code units, `(h >>> 0) % 1000 / 1000`.
fn hash(s: &str) -> f64 {
    let mut h: u32 = 2_166_136_261;
    for c in s.encode_utf16() {
        h = (h ^ u32::from(c)).wrapping_mul(16_777_619);
    }
    f64::from(h % 1000) / 1000.0
}

/// One instance set (one shape): the bottom middle of each shape's box (`at`), its full width, depth, height (`size`),
/// its colour (`colors`) and the owner index (`inst_owner`).
#[derive(Clone, Debug)]
pub struct PlantSet {
    pub key: String,
    pub shape: String,
    pub name: String,
    pub at: Vec<f32>,
    pub size: Vec<f32>,
    pub colors: Vec<f32>,
    pub owners: Vec<Owner>,
    pub inst_owner: Vec<u32>,
    pub count: usize,
    pub proto: Arc<Proto>,
    /// 0.7.1 71.26: `x, y, z, w` per instance (railway sleepers); `None` for plants
    pub rot: Option<Vec<f32>>,
}

/// `plantInstances(...)`'s result: one set per shape, the number of plants considered and whether the cap cut the
/// list.
#[derive(Clone, Debug)]
pub struct PlantInstances {
    pub sets: Vec<PlantSet>,
    pub count: usize,
    pub cut: bool,
}

/// `plantInstances(plants, L, exag, C, { max, groundZ })` options.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlantOpts {
    /// `max` (default [`MAX_PLANTS_3D`])
    pub max: Option<usize>,
    /// `groundZ` (default 0): where a plant with no `z` stands
    pub ground_z: Option<f64>,
}

/// `plantInstances(plants, L, exag, C, { max, groundZ })`: one set per shape, drawn as instances (thousands of plants =
/// a few draw calls). The plants stand on the exaggerated ground, in their own true proportions.
pub fn plant_instances(
    plants: &[Plant],
    l: &dyn Fn(f64, f64, f64) -> [f64; 3],
    _exag: f64,
    c: &Palette,
    opts: PlantOpts,
) -> PlantInstances {
    let max_n = opts.max.unwrap_or(MAX_PLANTS_3D);
    let ground_z = opts.ground_z.unwrap_or(0.0);
    let cut = plants.len() > max_n;
    let list = if cut { plants.get(..max_n).unwrap_or(plants) } else { plants };
    let set_name = crate::tr!("s3.plants");
    let mut sets: Vec<PlantSet> = Vec::new();
    let mut set_index: HashMap<String, usize> = HashMap::new();
    let mut owner_maps: Vec<HashMap<String, u32>> = Vec::new();
    for p in list {
        if !(p.h > 0.0) || !(p.s > 0.0) {
            continue;
        }
        let z = p.z.filter(|v| v.is_finite()).unwrap_or(ground_z);
        let vary = 0.9 + 0.2 * hash(&p.seed);
        for part in plant_parts(p) {
            let key = format!("plants-{}{}", part.shape, if part.token.as_deref() == Some("trunk") { "-trunk" } else { "" });
            let si = match set_index.get(&key).copied() {
                Some(i) => i,
                None => {
                    let i = sets.len();
                    sets.push(PlantSet {
                        key: key.clone(),
                        shape: part.shape.clone(),
                        name: set_name.clone(),
                        at: Vec::new(),
                        size: Vec::new(),
                        colors: Vec::new(),
                        owners: Vec::new(),
                        inst_owner: Vec::new(),
                        count: 0,
                        proto: proto(&part.shape),
                        rot: None,
                    });
                    owner_maps.push(HashMap::new());
                    set_index.insert(key, i);
                    i
                }
            };
            let w = max(p.s * part.width, 0.01);
            let mut base = l(p.x, p.y, z);
            base[2] += p.h * part.z0 * vary;
            let color_key = part.token.clone().unwrap_or_else(|| {
                if p.foliage == "evergreen" {
                    "evergreen".to_string()
                } else if p.foliage == "semi" {
                    "semi".to_string()
                } else {
                    "foliage".to_string()
                }
            });
            let col = rgb_of(c.get(&color_key));
            let k = if part.token.as_deref() == Some("trunk") { 1.0 } else { 0.88 + 0.24 * hash(&format!("{}c", p.seed)) };
            let ok = p.owner.key();
            let oi = match owner_maps.get_mut(si).and_then(|m| m.get(&ok).copied()) {
                Some(i) => i,
                None => {
                    let i = sets[si].owners.len() as u32;
                    sets[si].owners.push(p.owner.clone());
                    if let Some(m) = owner_maps.get_mut(si) {
                        m.insert(ok, i);
                    }
                    i
                }
            };
            let s = &mut sets[si];
            s.at.push(base[0] as f32);
            s.at.push(base[1] as f32);
            s.at.push(base[2] as f32);
            s.size.push((w * vary) as f32);
            s.size.push((w * vary) as f32);
            s.size.push((p.h * part.height * vary) as f32);
            s.colors.push(min(1.0, col[0] * k) as f32);
            s.colors.push(min(1.0, col[1] * k) as f32);
            s.colors.push(min(1.0, col[2] * k) as f32);
            s.inst_owner.push(oi);
        }
    }
    for s in &mut sets {
        s.count = s.inst_owner.len();
    }
    PlantInstances { sets, count: list.len(), cut }
}

/// The plants (or sleepers) as plain meshes for the exporters: every instance's shape scaled and moved, its normals
/// through the scale (or the instance's quaternion when it has `rot`). `scene_exag` is `scene.exag || 1`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExpandedMesh {
    pub key: String,
    pub name: String,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub colors: Vec<f32>,
    pub indices: Vec<u32>,
    pub owners: Vec<Owner>,
    pub tri_owner: Vec<u32>,
}

/// `rotQ([x, y, z, w], [vx, vy, vz])`: a vector turned by the quaternion.
fn rot_q(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let [x, y, z, w] = q;
    let [vx, vy, vz] = v;
    let tx = 2.0 * (y * vz - z * vy);
    let ty = 2.0 * (z * vx - x * vz);
    let tz = 2.0 * (x * vy - y * vx);
    [vx + w * tx + (y * tz - z * ty), vy + w * ty + (z * tx - x * tz), vz + w * tz + (x * ty - y * tx)]
}

/// `expandInstances(scene)`: the plants as ordinary triangles (GLB / OBJ / USD). The exporters take everything back
/// to true scale (z ÷ exag); plants are already true, so their height is put in the view's exaggerated space here and
/// comes out true in the file.
pub fn expand_instances(scene_exag: Option<f64>, sets: &[PlantSet]) -> Vec<ExpandedMesh> {
    let ex = match scene_exag {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => 1.0,
    };
    let mut out = Vec::with_capacity(sets.len());
    for s in sets {
        let p = &s.proto.positions;
        let nrm = &s.proto.normals;
        let ip = &s.proto.indices;
        let nv = p.len() / 3;
        let n = s.count;
        let total_v = nv.saturating_mul(n);
        let total_t = ip.len().saturating_mul(n);
        let mut pos = vec![0.0f32; total_v.saturating_mul(3)];
        let mut nor = vec![0.0f32; total_v.saturating_mul(3)];
        let mut col = vec![0.0f32; total_v.saturating_mul(3)];
        let mut idx = vec![0u32; total_t];
        let mut tri_owner = vec![0u32; (ip.len() / 3).saturating_mul(n)];
        for i in 0..n {
            let at = |k: usize| -> f64 { f64::from(s.at.get(k).copied().unwrap_or(f32::NAN)) };
            let sz = |k: usize| -> f64 { f64::from(s.size.get(k).copied().unwrap_or(f32::NAN)) };
            let col_at = |k: usize| -> f32 { s.colors.get(k).copied().unwrap_or(f32::NAN) };
            let (ax, ay, az) = (at(3 * i), at(3 * i + 1), at(3 * i + 2));
            let (sx, sy, szz) = (sz(3 * i), sz(3 * i + 1), sz(3 * i + 2) * ex);
            let q = s.rot.as_ref().map(|r| {
                let g = |k: usize| f64::from(r.get(k).copied().unwrap_or(f32::NAN));
                [g(4 * i), g(4 * i + 1), g(4 * i + 2), g(4 * i + 3)]
            });
            for j in 0..nv {
                let o = 3 * (i * nv + j);
                let pf = |k: usize| -> f64 { f64::from(p.get(k).copied().unwrap_or(f32::NAN)) };
                let nf = |k: usize| -> f64 { f64::from(nrm.get(k).copied().unwrap_or(f32::NAN)) };
                let (vx, vy, vz, nx, ny, nz) = if let Some(q) = q {
                    let v = rot_q(q, [pf(3 * j) * sz(3 * i), pf(3 * j + 1) * sz(3 * i + 1), pf(3 * j + 2) * sz(3 * i + 2)]);
                    let m = rot_q(q, [nf(3 * j), nf(3 * j + 1), nf(3 * j + 2)]);
                    (ax + v[0], ay + v[1], az + v[2] * ex, m[0], m[1], m[2])
                } else {
                    let px = ax + pf(3 * j) * sx;
                    let py = ay + pf(3 * j + 1) * sy;
                    let pz = az + pf(3 * j + 2) * szz;
                    let mx = nf(3 * j) / sx;
                    let my = nf(3 * j + 1) / sy;
                    let mz = nf(3 * j + 2) / szz;
                    let l = hypot3(mx, my, mz);
                    let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
                    (px, py, pz, mx / l, my / l, mz / l)
                };
                set3(&mut pos, o, vx as f32, vy as f32, vz as f32);
                set3(&mut nor, o, nx as f32, ny as f32, nz as f32);
                set3(&mut col, o, col_at(3 * i), col_at(3 * i + 1), col_at(3 * i + 2));
            }
            let base = i.saturating_mul(ip.len());
            for (k, &ix) in ip.iter().enumerate() {
                if let Some(slot) = idx.get_mut(base + k) {
                    let add = i as u64 * nv as u64;
                    *slot = (u64::from(ix) + add) as u32;
                }
            }
            let start = i.saturating_mul(ip.len()) / 3;
            let end = (i.saturating_add(1)).saturating_mul(ip.len()) / 3;
            let val = s.inst_owner.get(i).copied().unwrap_or(0);
            for slot in tri_owner.iter_mut().take(end).skip(start) {
                *slot = val;
            }
        }
        out.push(ExpandedMesh {
            key: s.key.clone(),
            name: s.name.clone(),
            positions: pos,
            normals: nor,
            colors: col,
            indices: idx,
            owners: s.owners.clone(),
            tri_owner,
        });
    }
    out
}

/// `pickInstances(scene, o, d)`: the nearest plant whose box (its shape's extent) the ray `o + t·d` meets, or `None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    /// distance along the ray (clamped at 0 when the origin is inside the box)
    pub t: f64,
    /// the set's index in the scene's `instances`
    pub set: usize,
    /// the instance's index within the set
    pub i: usize,
}

/// `pickInstances(scene, o, d)` over the instance sets.
pub fn pick_instances(sets: &[PlantSet], o: [f64; 3], d: [f64; 3]) -> Option<Pick> {
    let mut best: Option<Pick> = None;
    for (si, s) in sets.iter().enumerate() {
        for i in 0..s.count {
            let at = |k: usize| -> f64 { f64::from(s.at.get(k).copied().unwrap_or(f32::NAN)) };
            let sz = |k: usize| -> f64 { f64::from(s.size.get(k).copied().unwrap_or(f32::NAN)) };
            let hx = sz(3 * i) / 2.0;
            let hy = sz(3 * i + 1) / 2.0;
            let lo = [at(3 * i) - hx, at(3 * i + 1) - hy, at(3 * i + 2)];
            let hi = [at(3 * i) + hx, at(3 * i + 1) + hy, at(3 * i + 2) + sz(3 * i + 2)];
            let mut t0 = f64::NEG_INFINITY;
            let mut t1 = f64::INFINITY;
            let mut k = 0usize;
            while k < 3 && t0 <= t1 {
                if d[k].abs() < 1e-12 {
                    if o[k] < lo[k] || o[k] > hi[k] {
                        t0 = f64::INFINITY;
                    }
                    k += 1;
                    continue;
                }
                let a = (lo[k] - o[k]) / d[k];
                let b = (hi[k] - o[k]) / d[k];
                t0 = max(t0, min(a, b));
                t1 = min(t1, max(a, b));
                k += 1;
            }
            let cand = max(0.0, t0);
            if t0 <= t1 && t1 >= 0.0 && best.is_none_or(|b| cand < b.t) {
                best = Some(Pick { t: cand, set: si, i });
            }
        }
    }
    best
}
