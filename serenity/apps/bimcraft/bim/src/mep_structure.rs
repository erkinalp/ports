//! mep/structure.js — MEP against the structure: the clash sets the Clash check offers (`SETS`, `setKeys`), soft
//! clearances between MEP and structural elements from their triangles (`clearances`), the openings a run's centre line
//! needs through walls and slabs (`openings`), the openings CSV and the BCF topics (`openingsCsv`, `openingTopics`).
//! The run's centre line comes from its layout (`mep_layout`); `planLayout`'s spool weld cuts wait on the writer half
//! (for a run that is not spooled the centre line is identical; a spooled run's part indices would shift).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::collapsible_if
)]

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::mep_layout::{LayRun, LayoutPart, mep_layout};
use crate::mep_model::{Run, section_of};
use crate::pipe_specs::SpecRegistry;

pub const MEP_CLASSES: [&str; 7] =
    ["IfcPipeSegment", "IfcPipeFitting", "IfcDuctSegment", "IfcDuctFitting", "IfcValve", "IfcFlowSegment", "IfcFlowFitting"];
/// Walls and slabs need openings; beams and columns are clashes (a pipe through a beam is the engineer's call).
pub const WALLS: [&str; 3] = ["IfcWall", "IfcWallStandardCase", "IfcCurtainWall"];
pub const SLABS: [&str; 2] = ["IfcSlab", "IfcRoof"];
pub const BEAMS: [&str; 2] = ["IfcBeam", "IfcBeamStandardCase"];
pub const COLUMNS: [&str; 2] = ["IfcColumn", "IfcColumnStandardCase"];
/// mm round a sleeve or duct in an opening, a typed default, not a code value.
pub const DEFAULT_GAP: f64 = 25.0;

/// `SETS[set]`: the IFC class names of one clash set (None for an unknown set name).
pub fn set_members(set: &str) -> Option<Vec<&'static str>> {
    match set {
        "mep" => Some(MEP_CLASSES.to_vec()),
        "walls" => Some(WALLS.to_vec()),
        "slabs" => Some(SLABS.to_vec()),
        "beams" => Some(BEAMS.to_vec()),
        "columns" => Some(COLUMNS.to_vec()),
        "structure" => Some(WALLS.iter().chain(SLABS.iter()).chain(BEAMS.iter()).chain(COLUMNS.iter()).copied().collect()),
        _ => None,
    }
}

/// `setKeys(classOf, set, keyBase)`: the element ids of one set in a model's class map (`(id, 'IfcWall')` pairs in its
/// own order), `keyBase` added.
pub fn set_keys(class_of: &[(Id, &str)], set: &str, key_base: Id) -> Vec<Id> {
    let Some(want) = set_members(set) else { return Vec::new() };
    class_of.iter().filter(|(_, c)| want.contains(c)).map(|(id, _)| key_base + *id).collect()
}

// ---- small geometry (metres) ----
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn vlen(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn boxes_near(a: &[f64; 6], b: &[f64; 6], d: f64) -> bool {
    a[0] - d <= b[3] && b[0] - d <= a[3] && a[1] - d <= b[4] && b[1] - d <= a[4] && a[2] - d <= b[5] && b[2] - d <= a[5]
}

/// An element's mesh as the clash elements give it: its key, optional class, box `[minx,miny,minz,maxx,maxy,maxz]` and
/// triangle batches (each a flat array of 9 numbers per triangle: `el.parts`, or one batch `[el.tris]`).
#[derive(Debug, Clone, PartialEq)]
pub struct StructureEl {
    pub key: f64,
    pub cls: String,
    pub box3: [f64; 6],
    pub parts: Vec<Vec<f64>>,
}

fn tris_of(el: &StructureEl) -> Vec<[[f64; 3]; 3]> {
    let mut out: Vec<[[f64; 3]; 3]> = Vec::new();
    for t in &el.parts {
        let mut i = 0usize;
        while i + 8 < t.len() {
            out.push([[t[i], t[i + 1], t[i + 2]], [t[i + 3], t[i + 4], t[i + 5]], [t[i + 6], t[i + 7], t[i + 8]]]);
            i += 9;
        }
    }
    out
}

fn verts_of(el: &StructureEl) -> Vec<[f64; 3]> {
    let mut seen: std::collections::HashSet<(i64, i64, i64)> = std::collections::HashSet::new();
    let mut out: Vec<[f64; 3]> = Vec::new();
    for t in &el.parts {
        let mut i = 0usize;
        while i + 2 < t.len() {
            let k = ((t[i] * 1e4).round() as i64, (t[i + 1] * 1e4).round() as i64, (t[i + 2] * 1e4).round() as i64);
            if seen.insert(k) {
                out.push([t[i], t[i + 1], t[i + 2]]);
            }
            i += 3;
        }
    }
    out
}

/// The closest point of triangle (a, b, c) to p (Ericson, Real-Time Collision Detection 5.1.5): its distance.
fn point_tri(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return vlen(ap);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return vlen(bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return vlen(sub(p, add(a, mul(ab, d1 / (d1 - d3)))));
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return vlen(cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return vlen(sub(p, add(a, mul(ac, d2 / (d2 - d6)))));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return vlen(sub(p, add(b, mul(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))))));
    }
    let den = 1.0 / (va + vb + vc);
    vlen(sub(p, add(a, add(mul(ab, vb * den), mul(ac, vc * den)))))
}

/// Where segment p→q crosses triangle (a, b, c) (Möller–Trumbore): its parameter in [0, 1], or None.
fn seg_tri(p: [f64; 3], q: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<f64> {
    let d = sub(q, p);
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let h = cross(d, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-14 {
        return None;
    }
    let f = 1.0 / det;
    let s = sub(p, a);
    let u = f * dot(s, h);
    if u < -1e-9 || u > 1.0 + 1e-9 {
        return None;
    }
    let qv = cross(s, e1);
    let v = f * dot(d, qv);
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return None;
    }
    let t = f * dot(e2, qv);
    if t >= -1e-9 && t <= 1.0 + 1e-9 { Some(t.clamp(0.0, 1.0)) } else { None }
}

/// A soft clearance: an MEP element closer to a structural one than its insulation + gap (metres).
#[derive(Debug, Clone, PartialEq)]
pub struct Clearance {
    pub a: f64,
    pub b: f64,
    pub gap: f64,
    pub need: f64,
}

/// `clearances({ mep, structure, gapMm, insulationOf, skip })`: soft clearances from the triangles (touching pairs are
/// hard clashes and not reported), sorted by gap.
pub fn clearances(
    mep: &[StructureEl],
    structure: &[StructureEl],
    gap_mm: f64,
    insulation_of: &dyn Fn(f64) -> f64,
    skip: &dyn Fn(f64, f64) -> bool,
) -> Vec<Clearance> {
    let mut out: Vec<Clearance> = Vec::new();
    for a in mep {
        let need = (insulation_of(a.key) + gap_mm) / 1000.0;
        if !(need > 0.0) {
            continue;
        }
        let mut va: Option<Vec<[f64; 3]>> = None;
        let mut ta: Option<Vec<[[f64; 3]; 3]>> = None;
        for b in structure {
            if a.key == b.key || !boxes_near(&a.box3, &b.box3, need) || skip(a.key, b.key) {
                continue;
            }
            if va.is_none() {
                va = Some(verts_of(a));
            }
            if ta.is_none() {
                ta = Some(tris_of(a));
            }
            let va_ref = va.as_ref().unwrap();
            let ta_ref = ta.as_ref().unwrap();
            let tb = tris_of(b);
            let vb = verts_of(b);
            let mut d = f64::INFINITY;
            for p in va_ref {
                for t in &tb {
                    let x = point_tri(*p, t[0], t[1], t[2]);
                    if x < d {
                        d = x;
                    }
                }
            }
            for p in &vb {
                for t in ta_ref {
                    let x = point_tri(*p, t[0], t[1], t[2]);
                    if x < d {
                        d = x;
                    }
                }
            }
            if d > 1e-6 && d < need - 1e-6 {
                out.push(Clearance { a: a.key, b: b.key, gap: d, need });
            }
        }
    }
    out.sort_by(|x, y| x.gap.partial_cmp(&y.gap).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// One opening where a run's centre line crosses a wall or slab.
#[derive(Debug, Clone, PartialEq)]
pub struct Opening {
    pub run: String,
    pub system: String,
    pub kind: String,
    pub size_label: String,
    pub shape: String,
    pub w: f64,
    pub h: f64,
    pub insulation: f64,
    pub gap: f64,
    pub element: f64,
    pub cls: String,
    pub at: [f64; 3],
    pub storey: Option<Id>,
    pub through: f64,
    pub part: f64,
    pub s: f64,
}

/// `openings({ runs, structure, toViewer, keyOf, gapMm })`: where a run's centre line passes through a wall or slab
/// (the opening = its outside size + 2 × insulation + 2 × gap, in mm); `toViewer(storey, [x, y, z])` maps the storey's
/// plan mm to the viewer's metres and `keyOf(part id)` gives the part's viewer key.
pub fn openings(
    runs: &[Run],
    structure: &[StructureEl],
    to_viewer: &dyn Fn(Option<Id>, [f64; 3]) -> [f64; 3],
    key_of: &dyn Fn(Option<Id>) -> f64,
    gap_mm: f64,
    reg: Option<&SpecRegistry>,
) -> Vec<Opening> {
    let walls: Vec<&StructureEl> =
        structure.iter().filter(|s| WALLS.contains(&s.cls.as_str()) || SLABS.contains(&s.cls.as_str())).collect();
    let mut rows: Vec<Opening> = Vec::new();
    // group the runs by storey (first appearance order, like the JS Map)
    let mut by_storey: Vec<(Option<Id>, Vec<&Run>)> = Vec::new();
    for r in runs {
        match by_storey.iter_mut().find(|(st, _)| *st == r.storey) {
            Some((_, list)) => list.push(r),
            None => by_storey.push((r.storey, vec![r])),
        }
    }
    for (storey, list) in by_storey {
        let lay_runs: Vec<LayRun> = list.iter().map(|r| LayRun::from_run(r, reg)).collect();
        let layout = mep_layout(&lay_runs, None);
        if layout.error.is_some() {
            continue;
        }
        for r in list {
            let Some(sec) = section_of(r, reg) else { continue };
            let Some(parts) = layout.runs.iter().find(|(g, _)| *g == r.guid).map(|(_, p)| p) else { continue };
            // the centre line as pieces, each with the part it belongs to (plan mm)
            let mut pieces: Vec<([f64; 3], [f64; 3], f64)> = Vec::new();
            for (i, p) in parts.iter().enumerate() {
                let key = key_of(r.parts.get(i).copied());
                match p {
                    LayoutPart::Bend { b, .. } => {
                        let n = 8usize;
                        let mut prev: Option<[f64; 3]> = None;
                        for k in 0..=n {
                            let a = b.th * k as f64 / n as f64;
                            let (c, s) = (a.cos(), a.sin());
                            let q = [0usize, 1, 2].map(|j| b.center[j] + (-b.n[j] * c + b.d1[j] * s) * b.r);
                            if let Some(prev) = prev {
                                pieces.push((prev, q, key));
                            }
                            prev = Some(q);
                        }
                    }
                    LayoutPart::Tee { at, d, m, .. } => {
                        pieces.push((sub(*at, mul(*d, *m)), add(*at, mul(*d, *m)), key));
                    }
                    LayoutPart::Segment { a, b, .. } => pieces.push((*a, *b, key)),
                    LayoutPart::Reducer { a, b, .. } | LayoutPart::Valve { a, b, .. } => pieces.push((*a, *b, key)),
                }
            }
            let ins = if r.insulation.is_finite() && r.insulation != 0.0 { r.insulation } else { 0.0 };
            let ow = sec.w + 2.0 * ins + 2.0 * gap_mm;
            let oh = (if sec.round { sec.w } else { sec.h }) + 2.0 * ins + 2.0 * gap_mm;
            for el in &walls {
                // crossings along the whole line, in order: they pair up enter → leave (a closed body)
                let mut hits: Vec<(f64, [f64; 3], f64)> = Vec::new();
                let mut s0 = 0.0;
                for (pa, pb, key) in &pieces {
                    let a = to_viewer(storey, *pa);
                    let b = to_viewer(storey, *pb);
                    let lmm = vlen(sub(*pb, *pa));
                    let bb = [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2]), a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])];
                    if boxes_near(&bb, &el.box3, 1e-6) {
                        for t in tris_of(el) {
                            if let Some(u) = seg_tri(a, b, t[0], t[1], t[2]) {
                                hits.push((s0 + u * lmm, lerp(*pa, *pb, u), *key));
                            }
                        }
                    }
                    s0 += lmm;
                }
                hits.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
                // one crossing per face: hits on a shared triangle edge come twice
                let uniq: Vec<(f64, [f64; 3], f64)> =
                    hits.iter().enumerate().filter(|(i, h)| *i == 0 || h.0 - hits[*i - 1].0 > 0.5).map(|(_, h)| *h).collect();
                let mut i = 0usize;
                while i + 1 < uniq.len() {
                    let a = uniq[i];
                    let b = uniq[i + 1];
                    rows.push(Opening {
                        run: r.guid.clone(),
                        system: r.system.clone(),
                        kind: r.kind.clone(),
                        size_label: sec.label.clone(),
                        shape: if sec.round { "round".to_string() } else { sec.shape.to_string() },
                        w: ow,
                        h: oh,
                        insulation: ins,
                        gap: gap_mm,
                        element: el.key,
                        cls: el.cls.clone(),
                        at: lerp(a.1, b.1, 0.5),
                        storey,
                        through: b.0 - a.0,
                        part: a.2,
                        s: a.0,
                    });
                    i += 2;
                }
            }
        }
    }
    rows
}

fn csv_cell(v: &str) -> String {
    let safe = match v.chars().next() {
        Some(c) if matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{v}"),
        _ => v.to_string(),
    };
    if safe.contains('"') || safe.contains(',') || safe.contains('\r') || safe.contains('\n') || safe.contains(';') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// `openingsCsv(rows, head, cells)`: the opening rows as CRLF CSV with the cells the caller gives; a cell starting
/// `= + - @` is text, cells with a quote, comma, semicolon or line break are quoted.
pub fn openings_csv(rows: &[Opening], head: &[&str], cells: &dyn Fn(&Opening) -> Vec<String>) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(head.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
    for r in rows {
        lines.push(cells(r).iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

/// A number as the JS `JSON.stringify` prints it (integral values without `.0`, −0 → 0).
fn jnum(x: f64) -> J {
    if !x.is_finite() {
        return J::Null;
    }
    let r = if x == 0.0 { 0.0 } else { x };
    if r.fract() == 0.0 && r.abs() < 9e15 { J::from(r as i64) } else { serde_json::Number::from_f64(r).map(J::Number).unwrap_or(J::Null) }
}
fn jarr(v: [f64; 3]) -> J {
    J::Array(vec![jnum(v[0]), jnum(v[1]), jnum(v[2])])
}

/// `openingTopics(rows, opts)`: BCF topics, one per opening — a camera 3 m off looking at it, the run's part and the
/// element selected (in the `bcf.js` `writeBcf` topic shape).
pub struct TopicOpts<'a> {
    pub author: &'a str,
    pub now: &'a str,
    pub title: &'a dyn Fn(&Opening, usize) -> String,
    pub description: &'a dyn Fn(&Opening, usize) -> String,
    pub guid_of: &'a dyn Fn(Option<Id>) -> Option<String>,
    pub world_of: &'a dyn Fn(&Opening) -> [f64; 3],
    pub new_guid: &'a mut dyn FnMut() -> String,
}

pub fn opening_topics(rows: &[Opening], opts: &mut TopicOpts) -> Vec<J> {
    let mut out: Vec<J> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        // the JS object literal evaluates its properties in order: the topic's guid, title and description first,
        // then the viewpoint's guid, camera and selection
        let topic_guid = (opts.new_guid)();
        let title = (opts.title)(r, i);
        let description = (opts.description)(r, i);
        let p = (opts.world_of)(r);
        let eye = [p[0] - 2.2, p[1] - 2.2, p[2] + 1.6];
        let dir = [2.2, 2.2, -1.6];
        let dl = vlen(dir);
        let mut vp = Map::new();
        vp.insert("guid".into(), J::String((opts.new_guid)()));
        let mut camera = Map::new();
        camera.insert("kind".into(), J::String("perspective".into()));
        camera.insert("viewPoint".into(), jarr(eye));
        camera.insert("direction".into(), jarr([dir[0] / dl, dir[1] / dl, dir[2] / dl]));
        camera.insert("up".into(), jarr([0.0, 0.0, 1.0]));
        camera.insert("fov".into(), jnum(60.0));
        vp.insert("camera".into(), J::Object(camera));
        let selection: Vec<J> = [Some(r.part), Some(r.element)].into_iter().filter_map(|k| (opts.guid_of)(k)).map(J::String).collect();
        vp.insert("selection".into(), J::Array(selection));
        let mut vis = Map::new();
        vis.insert("defaultVisible".into(), J::Bool(true));
        vis.insert("exceptions".into(), J::Array(Vec::new()));
        vp.insert("visibility".into(), J::Object(vis));
        vp.insert("clipping".into(), J::Array(Vec::new()));
        vp.insert("snapshot".into(), J::Null);
        let mut t = Map::new();
        t.insert("guid".into(), J::String(topic_guid));
        t.insert("title".into(), J::String(title));
        t.insert("status".into(), J::String("Open".into()));
        t.insert("type".into(), J::String("Clash".into()));
        t.insert("author".into(), J::String(opts.author.to_string()));
        t.insert("created".into(), J::String(opts.now.to_string()));
        t.insert("description".into(), J::String(description));
        t.insert("comments".into(), J::Array(Vec::new()));
        t.insert("viewpoints".into(), J::Array(vec![J::Object(vp)]));
        out.push(J::Object(t));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mep_model::Run;
    use serde_json::json;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }
    fn vclose(a: [f64; 3], b: [f64; 3]) {
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() < 1e-6, "{} vs {} at {i}", a[i], b[i]);
        }
    }

    fn box_tris(a: [f64; 3], b: [f64; 3]) -> Vec<f64> {
        let v = [
            [a[0], a[1], a[2]],
            [b[0], a[1], a[2]],
            [b[0], b[1], a[2]],
            [a[0], b[1], a[2]],
            [a[0], a[1], b[2]],
            [b[0], a[1], b[2]],
            [b[0], b[1], b[2]],
            [a[0], b[1], b[2]],
        ];
        let faces = [[0usize, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
        let mut out: Vec<f64> = Vec::new();
        for f in faces {
            for idx in [f[0], f[1], f[2], f[0], f[2], f[3]] {
                out.extend_from_slice(&v[idx]);
            }
        }
        out
    }

    fn el(key: f64, cls: &str, a: [f64; 3], b: [f64; 3]) -> StructureEl {
        StructureEl { key, cls: cls.into(), box3: [a[0], a[1], a[2], b[0], b[1], b[2]], parts: vec![box_tris(a, b)] }
    }

    fn run_obj(insulation: f64, points: Vec<[f64; 3]>) -> Run {
        Run {
            id: 0.0,
            guid: "R1".into(),
            storey: Some(200.0),
            kind: "pipe".into(),
            system: "cw".into(),
            points,
            mat: "copper".into(),
            cls: "L".into(),
            size: "3/4".into(),
            shape: "round".into(),
            flex: false,
            w: 0.0,
            h: 0.0,
            slope: 0.0,
            flow: 0.0,
            role: "branch".into(),
            junction: None,
            valves: Vec::new(),
            ends: [None, None],
            instruments: Vec::new(),
            instruments_set: false,
            insulation,
            spool_max: 0.0,
            line: String::new(),
            open_why: String::new(),
            open_why_set: false,
            field_welds: Vec::new(),
            parts: vec![4455.0],
        }
    }

    #[test]
    fn mep_structure_sets_clearances_and_openings_as_the_js() {
        // setKeys on a model's class map
        let class_of = [
            (1.0, "IfcWall"),
            (2.0, "IfcDuctSegment"),
            (3.0, "IfcWallStandardCase"),
            (4.0, "IfcSlab"),
            (5.0, "IfcBeam"),
            (6.0, "IfcColumn"),
            (7.0, "IfcPipeSegment"),
        ];
        assert_eq!(set_keys(&class_of, "walls", 100.0), vec![101.0, 103.0]);
        assert_eq!(set_keys(&class_of, "structure", 0.0), vec![1.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(set_keys(&class_of, "mep", 0.0), vec![2.0, 7.0]);
        assert!(set_keys(&class_of, "nope", 0.0).is_empty());
        assert_eq!(set_members("structure").unwrap().len(), 9);
        assert_eq!(MEP_CLASSES.len(), 7);
        assert_eq!(DEFAULT_GAP, 25.0);

        // clearances: a duct box 25 mm from a slab face (0.025 m), insulation 30 mm + gap 10 mm = need 0.04;
        // a touching box (hard clash) and a far box are not reported
        let mep = [
            el(11.0, "IfcDuctSegment", [0.0, 0.0, 0.0], [1.0, 1.0, 0.2]),
            el(12.0, "IfcDuctSegment", [2.0, 0.0, 0.0], [3.0, 1.0, 0.2]),
            el(13.0, "IfcDuctSegment", [5.0, 5.0, 5.0], [6.0, 6.0, 6.0]),
        ];
        let structure = [el(21.0, "IfcSlab", [0.0, 1.025, 0.0], [3.0, 1.2, 0.2]), el(22.0, "IfcWall", [2.0, 1.0, 0.0], [3.0, 1.2, 0.2])];
        let ins = |k: f64| if k == 11.0 || k == 12.0 { 30.0 } else { 0.0 };
        let got = clearances(&mep, &structure, 10.0, &ins, &|_, _| false);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].a, got[0].b), (11.0, 21.0));
        close(got[0].gap, 0.025);
        close(got[0].need, 0.04);
        assert_eq!((got[1].a, got[1].b), (12.0, 21.0));
        close(got[1].gap, 0.025);
        close(got[1].need, 0.04);
        let ins30 = |_: f64| 30.0;
        let got = clearances(&mep, &structure, 10.0, &ins30, &|a, b| a == 11.0 && b == 21.0);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].a, got[0].b), (12.0, 21.0));

        // openings: a pipe run crossing a wall (viewer y 2.0..2.2 m); 0 insulation, gap 25 -> 22.225 + 50 = 72.225 mm
        let to_viewer = |_st: Option<Id>, p: [f64; 3]| [p[0] / 1000.0, p[1] / 1000.0, p[2] / 1000.0];
        let key_of = |id: Option<Id>| match id {
            Some(v) => 7000.0 + v,
            None => f64::NAN,
        };
        let wall = el(21.0, "IfcWall", [-1.0, 2.0, 0.0], [1.0, 2.2, 3.0]);
        let beam = el(31.0, "IfcBeam", [-1.0, 2.0, 0.0], [1.0, 2.2, 3.0]);
        let run = run_obj(0.0, vec![[0.0, 0.0, 500.0], [0.0, 5000.0, 500.0]]);
        let rows = openings(&[run.clone()], &[wall.clone(), beam.clone()], &to_viewer, &key_of, 25.0, None);
        assert_eq!(rows.len(), 1); // beams are clashes, not openings
        let r = &rows[0];
        assert_eq!(
            (r.run.as_str(), r.system.as_str(), r.kind.as_str(), r.size_label.as_str(), r.shape.as_str()),
            ("R1", "cw", "pipe", "3/4\"", "round")
        );
        close(r.w, 72.225);
        close(r.h, 72.225);
        close(r.insulation, 0.0);
        close(r.gap, 25.0);
        assert_eq!((r.element, r.cls.as_str()), (21.0, "IfcWall"));
        vclose(r.at, [0.0, 2100.0, 500.0]);
        assert_eq!(r.storey, Some(200.0));
        close(r.through, 200.0);
        assert_eq!(r.part, 11455.0);
        close(r.s, 2000.0);
        // 30 mm insulation and a 10 mm gap: 22.225 + 60 + 20 = 102.225
        let run2 = run_obj(30.0, vec![[0.0, 0.0, 500.0], [0.0, 5000.0, 500.0]]);
        let rows2 = openings(&[run2], &[wall.clone()], &to_viewer, &key_of, 10.0, None);
        assert_eq!(rows2.len(), 1);
        close(rows2[0].w, 102.225);
        close(rows2[0].h, 102.225);
        close(rows2[0].insulation, 30.0);
        close(rows2[0].gap, 10.0);
        // a run that misses the wall: no rows
        let miss = run_obj(0.0, vec![[0.0, 3000.0, 500.0], [0.0, 6000.0, 500.0]]);
        assert!(openings(&[miss], &[wall.clone()], &to_viewer, &key_of, 25.0, None).is_empty());

        // openingsCsv: CRLF CSV, cells from the caller, formula guards
        let csv = openings_csv(&rows, &["Run", "Element", "Size", "Note"], &|r| {
            vec![r.run.clone(), crate::js::num_str(r.element), crate::js::num_str(r.w), "=SUM(1)".into()]
        });
        assert_eq!(csv, "Run,Element,Size,Note\r\nR1,21,72.225,'=SUM(1)\r\n");

        // openingTopics: BCF topic shape with the camera 3 m off and the part and element selected
        let mut n = 0usize;
        let mut new_guid = move || {
            n += 1;
            format!("id{n}")
        };
        let title = |_: &Opening, i: usize| format!("Opening {}", i + 1);
        let description = |r: &Opening, _: usize| format!("through {}", crate::js::num_str(r.element) + ".0");
        // the oracle's description is "through 21" (String(21)); build it the same way
        let description2 = |r: &Opening, _: usize| format!("through {}", crate::js::num_str(r.element));
        let guid_of = |k: Option<Id>| k.map(|v| format!("G{}", crate::js::num_str(v)));
        let world_of = |r: &Opening| [r.at[0] / 1000.0, r.at[1] / 1000.0, r.at[2] / 1000.0];
        let _ = description;
        let mut opts = TopicOpts {
            author: "tester",
            now: "2026-12-20T10:00:00Z",
            title: &title,
            description: &description2,
            guid_of: &guid_of,
            world_of: &world_of,
            new_guid: &mut new_guid,
        };
        let topics = opening_topics(&rows, &mut opts);
        assert_eq!(topics.len(), 1);
        let t = &topics[0];
        assert_eq!(t["guid"], "id1");
        assert_eq!(t["title"], "Opening 1");
        assert_eq!(t["status"], "Open");
        assert_eq!(t["type"], "Clash");
        assert_eq!(t["author"], "tester");
        assert_eq!(t["created"], "2026-12-20T10:00:00Z");
        assert_eq!(t["description"], "through 21");
        assert_eq!(t["comments"], json!([]));
        let vp = &t["viewpoints"][0];
        assert_eq!(vp["guid"], "id2");
        assert_eq!(vp["camera"]["kind"], "perspective");
        let eye = vp["camera"]["viewPoint"].as_array().unwrap();
        close(eye[0].as_f64().unwrap(), -2.2);
        close(eye[1].as_f64().unwrap(), -0.1);
        close(eye[2].as_f64().unwrap(), 2.1);
        let dir = vp["camera"]["direction"].as_array().unwrap();
        close(dir[0].as_f64().unwrap(), 0.628828);
        close(dir[1].as_f64().unwrap(), 0.628828);
        close(dir[2].as_f64().unwrap(), -0.45733);
        assert_eq!(vp["camera"]["up"], json!([0, 0, 1]));
        assert_eq!(vp["camera"]["fov"], json!(60));
        assert_eq!(vp["selection"], json!(["G11455", "G21"]));
        assert_eq!(vp["visibility"], json!({"defaultVisible": true, "exceptions": []}));
        assert_eq!(vp["clipping"], json!([]));
        assert_eq!(vp["snapshot"], J::Null);
    }
}
