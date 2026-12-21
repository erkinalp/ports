//! connections.js — the connections DetailCraft builds, as generators (nothing derived is stored): end plates (beam to
//! column flange or web), shear tabs (square, skewed, sloped), base plates (with grout, stiffeners, a shear lug, plate
//! washers), bolted splices with cover plates, brace gussets; the joint finders (`findJoints`, `findSplices`,
//! `findBraceEnds` …) and "apply to similar". Defaults are starting values, not design; checks are EN 1993-1-8 Table
//! 3.3 minimums and fit checks, as warnings.

use crate::geom::{Frame, V3, add, cross, dot, frame, len, mul, norm, sub};
use crate::i18n::{F, t, t0};
use crate::js::{Obj, acos, asin, atan2, fixed_num, max, max_of, min, min_of, num_to_string, p3v, round, sign};
use crate::profiles::{P, get_profile_str};
use crate::state::{Conn, Mem};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::f64::consts::PI;

const TOL: f64 = 1.0;
/// Degrees between the two members of a mitre; sharper is refused (the cut would run along the member).
const MITRE_MIN_ANGLE: f64 = 15.0;
/// Loop cap for counts taken from connection parameters (the model keeps them ≤ 10 000).
const MAX_N: f64 = 10_001.0;

/// The defaults of a connection type, as the JS objects (key order kept).
pub fn defaults_of(kind: &str) -> Option<Value> {
    Some(match kind {
        "endplate" => {
            serde_json::json!({ "tp": 20, "width": 180, "extTop": 0, "extBottom": 0, "boltD": 20, "hole": 22, "grade": "A325", "rows": 4, "pitch": 75, "gauge": 100, "allowance": 30, "weld": 8, "plateGrade": "A36", "cstSides": 0, "cstT": 12, "cstWidth": 0, "cstClip": 20, "cstWeld": 6 })
        }
        "sheartab" => {
            serde_json::json!({ "tp": 10, "width": 115, "boltD": 20, "hole": 22, "grade": "A325", "rows": 3, "pitch": 75, "edge": 38, "ev": 0, "gap": 13, "eh": 65, "allowance": 30, "weld": 6, "plateGrade": "A36" })
        }
        "baseplate" => {
            serde_json::json!({ "tp": 25, "length": 450, "width": 400, "rodD": 20, "hole": 33, "grade": "F1554 Gr 36", "sx": 350, "sy": 300, "projection": 100, "embed": 450, "weld": 8, "plateGrade": "A36", "grout": 0, "stiffeners": 0, "stiffT": 12, "stiffH": 150, "lugD": 0, "lugT": 25, "lugW": 150, "washers": 0, "washerSize": 0, "washerT": 0 })
        }
        "splice" => {
            serde_json::json!({ "jointGap": 10, "boltD": 20, "hole": 22, "grade": "A325", "allowance": 30, "plateGrade": "A36", "flangeT": 12, "flangeRows": 3, "flangePitch": 75, "flangeGauge": 0, "flangeEdge": 40, "webT": 8, "webRows": 3, "webCols": 2, "webPitch": 75, "webPitchX": 75, "webEdge": 40, "webH": 0 })
        }
        "gusset" => {
            serde_json::json!({ "tp": 12, "braceGap": 25, "boltD": 20, "hole": 22, "grade": "A325", "bolts": 3, "bracePitch": 75, "braceEdge": 40, "braceGauge": 0, "allowance": 30, "lap": 200, "weld": 6, "plateGrade": "A36" })
        }
        "mitre" => {
            serde_json::json!({ "mGap": 0, "plates": 1, "tp": 20, "mWidth": 0, "extOuter": 0, "extInner": 0, "boltD": 20, "hole": 22, "grade": "A325", "rows": 4, "mPitch": 0, "mGauge": 0, "outRow": 0, "allowance": 30, "weld": 8, "stiffs": 0, "stiffT": 10, "stiffDist": 50, "plateGrade": "A36" })
        }
        _ => return None,
    })
}

/// [`defaults_of`] made once per kind (S.16: a model's read copies them instead of building each one again).
pub fn defaults_ref(kind: &str) -> Option<&'static Value> {
    static KINDS: std::sync::OnceLock<Vec<(&'static str, Value)>> = std::sync::OnceLock::new();
    let all = KINDS.get_or_init(|| {
        ["endplate", "sheartab", "baseplate", "splice", "gusset", "mitre"]
            .into_iter()
            .filter_map(|k| defaults_of(k).map(|v| (k, v)))
            .collect()
    });
    all.iter().find(|(k, _)| *k == kind).map(|(_, v)| v)
}

/// `stiffFull(cp)`: the full width of a column stiffener, from the web face to the flange tip, to 0.1 mm down.
pub fn stiff_full(p: &P) -> f64 {
    ((p.bf() - p.tw()) * 5.0 + 1e-9).floor() / 10.0
}
/// `maxStiffClip(w, L)`: largest clip of a column stiffener's corners at the web (half its width, a quarter of its length).
pub fn max_stiff_clip(w: f64, l: f64) -> f64 {
    min(w / 2.0, l / 4.0)
}

/// AISC Design Guide 1, 2nd ed., Table 2.3: [rod, hole, min. washer, min. washer thickness] (in).
pub const DG1_TABLE_2_3: [[f64; 4]; 8] = [
    [0.75, 1.0 + 5.0 / 16.0, 2.0, 0.25],
    [0.875, 1.0 + 9.0 / 16.0, 2.5, 5.0 / 16.0],
    [1.0, 1.0 + 13.0 / 16.0, 3.0, 0.375],
    [1.25, 2.0 + 1.0 / 16.0, 3.0, 0.5],
    [1.5, 2.0 + 5.0 / 16.0, 3.5, 0.5],
    [1.75, 2.75, 4.0, 0.625],
    [2.0, 3.25, 5.0, 0.75],
    [2.5, 3.25, 5.5, 0.875],
];
/// `dg1Row(rodD)`.
#[derive(Clone, Copy, Debug)]
pub struct Dg1 {
    pub rod: f64,
    pub hole: f64,
    pub washer: f64,
    pub washer_t: f64,
    pub inch: [f64; 4],
}
pub fn dg1_row(rod_d: f64) -> Option<Dg1> {
    let r = DG1_TABLE_2_3.iter().find(|r| r[0] * 25.4 >= rod_d - 0.5)?;
    Some(Dg1 { rod: r[0] * 25.4, hole: r[1] * 25.4, washer: r[2] * 25.4, washer_t: r[3] * 25.4, inch: *r })
}

/// `PARAM_LABEL_KEYS[name]` for the two the splice check names.
fn param_label_key(name: &str) -> &'static str {
    match name {
        "flangeEdge" => "conn.param.flange-edge",
        _ => "conn.param.web-edge",
    }
}

/// `num(v)` = `String(Number(Number(v).toFixed(1)))`.
pub fn num1(v: f64) -> String {
    num_to_string(fixed_num(v, 1))
}
fn fs(v: f64) -> F {
    F::S(num1(v))
}

// ---------------------------------------------------------------------------------------------------------------
// what a connection makes

/// A plate a connection adds.
#[derive(Clone, Debug)]
pub struct PlateDraft {
    pub key: String,
    pub role: String,
    pub profile_name: String,
    pub material: String,
    pub start: V3,
    pub end: V3,
    pub rotation: f64,
    pub attach_to: Option<String>,
    pub loose: bool,
    /// a shaped plate's outline (`plate.js`): clipped column stiffeners carry one
    pub outline: Option<Value>,
}
/// A hole in world space, for a member or a plate.
#[derive(Clone, Debug)]
pub struct WHole {
    pub target: String,
    pub world: V3,
    pub face: &'static str,
    pub d: f64,
}
/// A bolt or anchor rod.
#[derive(Clone, Debug)]
pub struct Bolt {
    pub conn: Option<String>,
    pub loose: Option<String>,
    pub d: f64,
    pub length: f64,
    pub grip: f64,
    pub grade: String,
    pub head: V3,
    pub axis: V3,
    pub kind: String,
    pub phase: f64,
}
/// A weld.
#[derive(Clone, Debug)]
pub struct Weld {
    pub conn: Option<String>,
    pub stair: Option<String>,
    pub kind: &'static str,
    pub size: f64,
    pub between: [String; 2],
    pub length: f64,
    pub r#where: String,
    pub all_round: bool,
}
/// A cut-back of a member end.
#[derive(Clone, Debug)]
pub struct Setback {
    pub member: String,
    pub end: String,
    pub by: f64,
}
/// A cut plane a connection puts on a member end (`{ member, end, n, p }`): n points out of the member.
#[derive(Clone, Debug)]
pub struct Plane {
    pub member: String,
    pub end: String,
    pub n: V3,
    pub p: V3,
}
/// What a builder returns: `built` false = `{ problems }` only (it cannot be built).
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub built: bool,
    pub setbacks: Vec<Setback>,
    pub planes: Vec<Plane>,
    pub plates: Vec<PlateDraft>,
    pub holes: Vec<WHole>,
    pub bolts: Vec<Bolt>,
    pub welds: Vec<Weld>,
    pub problems: Vec<String>,
    pub info: Option<Value>,
}
fn fail(problems: Vec<String>) -> Made {
    Made { built: false, problems, ..Made::default() }
}
fn uniq(v: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(v.len());
    for s in v {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// A member as a connection sees it while building (`{ m, profile, frame, voff }`).
#[derive(Clone, Debug)]
pub struct Draft {
    pub m: Mem,
    pub profile: P,
    pub frame: Frame,
    pub voff: f64,
    pub setback: [f64; 2],
    /// cut planes on the start and end (`plane.start`, `plane.end`)
    pub plane: [Option<Plane>; 2],
}
/// `ctx.parts`: drafts by member id, in the state's order.
#[derive(Default)]
pub struct Drafts {
    pub list: Vec<Draft>,
    pub by: HashMap<String, usize, cc_m3d::omap::FxBuild>,
}
impl Drafts {
    pub fn get(&self, id: Option<&str>) -> Option<&Draft> {
        id.and_then(|k| self.by.get(k)).and_then(|&i| self.list.get(i))
    }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Draft> {
        let i = *self.by.get(id)?;
        self.list.get_mut(i)
    }
    pub fn insert(&mut self, d: Draft) {
        match self.by.get(&d.m.id) {
            Some(&i) => {
                if let Some(slot) = self.list.get_mut(i) {
                    *slot = d;
                }
            }
            None => {
                self.by.insert(d.m.id.clone(), self.list.len());
                self.list.push(d);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// joints

/// Distance from P to the segment a–b.
fn seg_dist(p: V3, a: V3, b: V3) -> f64 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let k = if l2 > 0.0 { max(0.0, min(1.0, dot(sub(p, a), ab) / l2)) } else { 0.0 };
    len(sub(p, add(a, mul(ab, k))))
}

/// `isVertical(m)`.
pub fn is_vertical(m: &Mem) -> bool {
    (m.start[0] - m.end[0]).abs() < TOL && (m.start[1] - m.end[1]).abs() < TOL && (m.start[2] - m.end[2]).abs() >= TOL
}

/// A brace end on a member.
#[derive(Clone, Debug)]
pub struct BraceEnd {
    pub brace: String,
    pub end: &'static str,
    pub support: String,
    pub others: Vec<String>,
}
/// `findBraceEnds(state, ids)`.
pub fn find_brace_ends(ms: &[Mem], ids: Option<&[String]>) -> Vec<BraceEnd> {
    let mut out = Vec::new();
    for b in ms {
        if b.kind != "brace" || ids.is_some_and(|ids| !ids.contains(&b.id)) {
            continue;
        }
        for end in ["start", "end"] {
            let p = b.at(end);
            let at: Vec<&Mem> =
                ms.iter().filter(|m| m.id != b.id && seg_dist(p, m.start, m.end) <= TOL).filter(|m| m.kind != "brace").collect();
            let Some(&first) = at.first() else { continue };
            let sup = at.iter().copied().find(|m| m.kind == "column").unwrap_or(first);
            out.push(BraceEnd {
                brace: b.id.clone(),
                end,
                support: sup.id.clone(),
                others: at.iter().filter(|m| !std::ptr::eq(**m, sup)).map(|m| m.id.clone()).collect(),
            });
        }
    }
    out
}
/// `freeBraceEnds(state, ids)`.
pub fn free_brace_ends(ms: &[Mem], cs: &[Conn], ids: Option<&[String]>) -> Vec<BraceEnd> {
    let taken: Vec<String> =
        cs.iter().filter(|c| c.kind == "gusset").map(|c| format!("{}:{}", c.brace.as_deref().unwrap_or("undefined"), c.end)).collect();
    find_brace_ends(ms, ids).into_iter().filter(|j| !taken.contains(&format!("{}:{}", j.brace, j.end))).collect()
}
/// `similarBraceEnds(state, conn)` (conn: `{ brace, support }`).
pub fn similar_brace_ends(ms: &[Mem], cs: &[Conn], brace: Option<&str>, support: Option<&str>) -> Vec<BraceEnd> {
    let by: HashMap<&str, &Mem> = ms.iter().map(|m| (m.id.as_str(), m)).collect();
    let up = |id: Option<&str>| id.and_then(|i| by.get(i)).map_or_else(|| "undefined".to_string(), |m| crate::js::upper(&m.profile));
    let k = format!("{}|{}", up(brace), up(support));
    free_brace_ends(ms, cs, None).into_iter().filter(|j| format!("{}|{}", up(Some(&j.brace)), up(Some(&j.support))) == k).collect()
}

/// Where two I-shaped members meet end to end at an angle (0.7.1 71.20): a's end within 1 mm of b's end, not in
/// line, among `ids` (all members if None). The angle is between the two members (90 = square).
#[derive(Clone, Debug)]
pub struct MitreJoint {
    pub a: String,
    pub a_end: &'static str,
    pub b: String,
    pub b_end: &'static str,
    pub angle: f64,
}
fn other_end(e: &str) -> &'static str {
    if e == "start" { "end" } else { "start" }
}
/// `findMitres(state, ids)`.
pub fn find_mitres(ms: &[Mem], custom: &[Value], ids: Option<&[String]>) -> Vec<MitreJoint> {
    let sel: Vec<&Mem> = ms
        .iter()
        .filter(|m| {
            m.kind != "plate"
                && ids.is_none_or(|ids| ids.contains(&m.id))
                && get_profile_str(&m.profile, custom).is_some_and(|p| p.kind == "I")
        })
        .collect();
    let mut out = Vec::new();
    for (i, a) in sel.iter().enumerate() {
        for b in sel.iter().skip(i.saturating_add(1)) {
            for a_end in ["start", "end"] {
                for b_end in ["start", "end"] {
                    if len(sub(a.at(a_end), b.at(b_end))) > TOL {
                        continue;
                    }
                    let e_a = norm(sub(a.at(other_end(a_end)), a.at(a_end)));
                    let e_b = norm(sub(b.at(other_end(b_end)), b.at(b_end)));
                    let c = dot(e_a, e_b);
                    if c < -0.9998 {
                        continue;
                    }
                    let angle = c.clamp(-1.0, 1.0).acos() * 180.0 / PI;
                    out.push(MitreJoint { a: a.id.clone(), a_end, b: b.id.clone(), b_end, angle });
                }
            }
        }
    }
    out
}
/// `freeMitres(state, ids)`: joints neither end of which has a mitre yet.
pub fn free_mitres(ms: &[Mem], custom: &[Value], cs: &[Conn], ids: Option<&[String]>) -> Vec<MitreJoint> {
    let mut taken: Vec<String> = Vec::new();
    for c in cs.iter().filter(|c| c.kind == "mitre") {
        for (id, end) in [(c.a.clone(), c.a_end.clone()), (c.b.clone(), c.b_end.clone())] {
            let id = id.unwrap_or_else(|| "undefined".to_string());
            taken.push(format!("{id}:{end}"));
        }
    }
    find_mitres(ms, custom, ids)
        .into_iter()
        .filter(|j| !taken.contains(&format!("{}:{}", j.a, j.a_end)) && !taken.contains(&format!("{}:{}", j.b, j.b_end)))
        .collect()
}
/// `similarMitres(state, conn)`: free joints like the mitre (same two profiles, the angle within half a degree).
pub fn similar_mitres(ms: &[Mem], custom: &[Value], cs: &[Conn], conn: &Conn) -> Vec<MitreJoint> {
    let ids: Vec<String> = [conn.a.clone(), conn.b.clone()].into_iter().flatten().collect();
    let cands = find_mitres(ms, custom, Some(&ids));
    let src = cands
        .iter()
        .find(|j| {
            Some(j.a.as_str()) == conn.a.as_deref()
                && j.a_end == conn.a_end
                && Some(j.b.as_str()) == conn.b.as_deref()
                && j.b_end == conn.b_end
        })
        .or_else(|| cands.iter().find(|j| Some(j.b.as_str()) == conn.a.as_deref() && Some(j.a.as_str()) == conn.b.as_deref()))
        .cloned();
    let Some(src) = src else { return Vec::new() };
    let by: HashMap<&str, &Mem> = ms.iter().map(|m| (m.id.as_str(), m)).collect();
    let key = |j: &MitreJoint| -> String {
        let pa = by.get(j.a.as_str()).map(|m| crate::js::upper(&m.profile)).unwrap_or_default();
        let pb = by.get(j.b.as_str()).map(|m| crate::js::upper(&m.profile)).unwrap_or_default();
        let mut v = [pa, pb];
        v.sort();
        v.join("|")
    };
    let k = key(&src);
    free_mitres(ms, custom, cs, None).into_iter().filter(|j| key(j) == k && (j.angle - src.angle).abs() <= 0.5).collect()
}

/// Two members end to end in line.
#[derive(Clone, Debug)]
pub struct SpliceJoint {
    pub a: String,
    pub a_end: &'static str,
    pub b: String,
    pub b_end: &'static str,
    pub gap: f64,
}
/// `findSplices(state, ids)`.
pub fn find_splices(ms: &[Mem], ids: Option<&[String]>) -> Vec<SpliceJoint> {
    let sel: Vec<&Mem> = ms.iter().filter(|m| ids.is_none_or(|ids| ids.contains(&m.id))).collect();
    let mut out = Vec::new();
    for (i, a) in sel.iter().enumerate() {
        for b in sel.iter().skip(i.saturating_add(1)) {
            let da = norm(sub(a.end, a.start));
            let db = norm(sub(b.end, b.start));
            if dot(da, db).abs() < 0.9999 {
                continue;
            }
            for a_end in ["start", "end"] {
                for b_end in ["start", "end"] {
                    let (p, q) = (a.at(a_end), b.at(b_end));
                    let d = sub(q, p);
                    let along = dot(d, da);
                    let off = len(sub(d, mul(da, along)));
                    if off > TOL || len(d) > 50.0 {
                        continue;
                    }
                    let out_ = if a_end == "end" { 1.0 } else { -1.0 };
                    let b_other = b.at(if b_end == "start" { "end" } else { "start" });
                    if dot(sub(b_other, p), da) * out_ <= 0.0 {
                        continue;
                    }
                    out.push(SpliceJoint { a: a.id.clone(), a_end, b: b.id.clone(), b_end, gap: along.abs() });
                }
            }
        }
    }
    out
}

/// A beam end at a column.
#[derive(Clone, Debug)]
pub struct Joint {
    pub beam: String,
    pub end: &'static str,
    pub column: String,
    pub face: &'static str,
    pub away: V3,
}
/// `findJoints(state)`.
pub fn find_joints(ms: &[Mem]) -> Vec<Joint> {
    let cols: Vec<&Mem> = ms.iter().filter(|m| m.kind == "column" && is_vertical(m)).collect();
    let mut out = Vec::new();
    for b in ms {
        if b.kind != "beam" {
            continue;
        }
        for end in ["start", "end"] {
            let n = b.at(end);
            let o = if end == "start" { b.end } else { b.start };
            for c in &cols {
                let z0 = min(c.start[2], c.end[2]);
                let z1 = max(c.start[2], c.end[2]);
                if (n[0] - c.start[0]).abs() > TOL || (n[1] - c.start[1]).abs() > TOL || n[2] < z0 - TOL || n[2] > z1 + TOL {
                    continue;
                }
                let away = norm([o[0] - n[0], o[1] - n[1], 0.0]);
                if len(away) < 0.5 {
                    continue;
                }
                let fc = frame(c.start, c.end, c.rotation);
                let (dv, du) = (dot(away, fc.v), dot(away, fc.u));
                let face = if dv.abs() > 0.9999 {
                    "flange"
                } else if du.abs() > 0.9999 {
                    "web"
                } else {
                    "skew"
                };
                out.push(Joint { beam: b.id.clone(), end, column: c.id.clone(), face, away });
                break;
            }
        }
    }
    out
}
/// `similarJoints(state, conn)` (conn: `{ beam, end }`).
pub fn similar_joints(ms: &[Mem], cs: &[Conn], beam: Option<&str>, end: &str) -> Vec<Joint> {
    let by: HashMap<&str, &Mem> = ms.iter().map(|m| (m.id.as_str(), m)).collect();
    let joints = find_joints(ms);
    let Some(src) = joints.iter().find(|j| Some(j.beam.as_str()) == beam && j.end == end) else { return vec![] };
    let key = |j: &Joint| {
        let p = |id: &str| by.get(id).map_or_else(String::new, |m| crate::js::upper(&m.profile));
        format!("{}|{}|{}", p(&j.beam), p(&j.column), j.face)
    };
    let k = key(src);
    let taken: Vec<String> =
        cs.iter().filter(|c| c.is_beam_end()).map(|c| format!("{}:{}", c.beam.as_deref().unwrap_or("undefined"), c.end)).collect();
    joints.iter().filter(|j| key(j) == k && !taken.contains(&format!("{}:{}", j.beam, j.end))).cloned().collect()
}
/// `freeSplices(state, ids)`.
pub fn free_splices(ms: &[Mem], cs: &[Conn], ids: Option<&[String]>) -> Vec<SpliceJoint> {
    let by: HashMap<&str, &Mem> = ms.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut taken: Vec<String> = Vec::new();
    for c in cs.iter().filter(|c| c.kind == "splice") {
        let (a, b) = (c.a.as_deref().unwrap_or("undefined"), c.b.as_deref().unwrap_or("undefined"));
        taken.push(format!("{a}|{b}"));
        taken.push(format!("{b}|{a}"));
    }
    let mut seen: Vec<String> = Vec::new();
    find_splices(ms, None)
        .into_iter()
        .filter(|j| {
            if ids.is_some_and(|ids| !ids.contains(&j.a) && !ids.contains(&j.b)) {
                return false;
            }
            let (Some(a), Some(b)) = (by.get(j.a.as_str()), by.get(j.b.as_str())) else { return false };
            if crate::js::upper(&a.profile) != crate::js::upper(&b.profile) || taken.contains(&format!("{}|{}", j.a, j.b)) {
                return false;
            }
            let mut pair = [j.a.clone(), j.b.clone()];
            pair.sort_by(|x, y| crate::js::utf16_cmp(x, y));
            let k = pair.join("|");
            if seen.contains(&k) {
                return false;
            }
            seen.push(k);
            true
        })
        .collect()
}
/// `similarSplices(state, conn)` (conn: `{ a }`).
pub fn similar_splices(ms: &[Mem], cs: &[Conn], a: Option<&str>) -> Vec<SpliceJoint> {
    let Some(am) = ms.iter().find(|m| Some(m.id.as_str()) == a) else { return vec![] };
    let pa = crate::js::upper(&am.profile);
    free_splices(ms, cs, None)
        .into_iter()
        .filter(|j| ms.iter().find(|m| m.id == j.a).is_some_and(|m| crate::js::upper(&m.profile) == pa))
        .collect()
}
/// `similarColumns(state, conn)` (conn: `{ column }`).
pub fn similar_columns(ms: &[Mem], cs: &[Conn], column: Option<&str>) -> Vec<String> {
    let Some(src) = ms.iter().find(|m| Some(m.id.as_str()) == column) else { return vec![] };
    let taken: Vec<&str> = cs.iter().filter(|c| c.kind == "baseplate").filter_map(|c| c.column.as_deref()).collect();
    let cols: Vec<&Mem> = ms.iter().filter(|m| m.kind == "column" && is_vertical(m)).collect();
    let bottom_of = |m: &Mem| if m.start[2] <= m.end[2] { m.start } else { m.end };
    let top_of = |m: &Mem| if m.start[2] <= m.end[2] { m.end } else { m.start };
    let stands_on = |m: &Mem| {
        cols.iter().any(|o| {
            !std::ptr::eq(*o, m)
                && (top_of(o)[0] - bottom_of(m)[0]).abs() < TOL
                && (top_of(o)[1] - bottom_of(m)[1]).abs() < TOL
                && (top_of(o)[2] - bottom_of(m)[2]).abs() < TOL
        })
    };
    let pu = crate::js::upper(&src.profile);
    cols.iter()
        .filter(|m| m.id != src.id && !taken.contains(&m.id.as_str()) && crate::js::upper(&m.profile) == pu && !stands_on(m))
        .map(|m| m.id.clone())
        .collect()
}

fn ceil5(v: f64) -> f64 {
    (v / 5.0 - 1e-9).ceil() * 5.0
}
fn pl(tk: f64, w: f64) -> String {
    format!("PL{}x{}", num1(tk), num1(w))
}
fn deg(a: f64) -> f64 {
    a * 180.0 / PI
}

// ---------------------------------------------------------------------------------------------------------------
// builders

/// `buildEndPlate(conn, ctx)`.
fn column_stiffeners(
    conn: &Conn,
    p: &dyn Fn(&str) -> f64,
    bb: &Draft,
    cc: &Draft,
    beam_top: f64,
    problems: &mut Vec<String>,
) -> (Vec<PlateDraft>, Vec<Weld>) {
    let mut plates = Vec::new();
    let mut welds = Vec::new();
    let cp = &cc.profile;
    let bp = &bb.profile;
    let fc = &cc.frame;
    let l = cp.d() - 2.0 * cp.tf();
    let full = stiff_full(cp);
    if !(l > 1.0) || !(full > 1.0) {
        problems.push(t0("conn.warn.cst-small"));
        return (plates, welds);
    }
    let mut w = if p("cstWidth") > 0.0 { (p("cstWidth") * 10.0 + 1e-9).floor() / 10.0 } else { full };
    if w > full + 1e-6 {
        problems.push(t("conn.warn.cst-width", &[("from", fs(w)), ("to", fs(full))]));
        w = full;
    }
    let mut c = p("cstClip");
    let c_max = max_stiff_clip(w, l);
    if c > c_max + 1e-6 {
        problems.push(t("conn.warn.cst-clip-max", &[("from", fs(c)), ("to", fs(c_max))]));
        c = c_max;
    } else if c > 0.0 && c < cp.r() - 1e-6 {
        let to = min(cp.r(), c_max);
        problems.push(t("conn.warn.cst-clip-min", &[("from", fs(c)), ("to", fs(to)), ("r", fs(cp.r()))]));
        c = to;
    }
    if p("cstWeld") > p("cstT") + 1e-6 {
        problems.push(t("conn.warn.cst-weld", &[("weld", fs(p("cstWeld"))), ("t", fs(p("cstT")))]));
    }
    let cv = norm([fc.v[0], fc.v[1], 0.0]);
    let cu = norm([fc.u[0], fc.u[1], 0.0]);
    let z0 = min(cc.m.start[2], cc.m.end[2]);
    let z1 = max(cc.m.start[2], cc.m.end[2]);
    let levels = [(beam_top - bp.tf() / 2.0, "t"), (beam_top - bp.d() + bp.tf() / 2.0, "b")];
    let ax = [cc.m.start[0], cc.m.start[1]];
    let sides: Vec<f64> = if p("cstSides") >= 2.0 { vec![1.0, -1.0] } else { vec![1.0] };
    let tag = |lv: &str| t0(if lv == "t" { "conn.cst.top" } else { "conn.cst.bottom" });
    for (li, (z, lv)) in levels.iter().enumerate() {
        if z - p("cstT") / 2.0 < z0 - 1e-6 || z + p("cstT") / 2.0 > z1 + 1e-6 {
            problems.push(t("conn.warn.cst-off", &[("at", F::S(tag(lv)))]));
            continue;
        }
        for (si, sg) in sides.iter().enumerate() {
            let mid = [ax[0] + cu[0] * sg * (cp.tw() / 2.0 + w / 2.0), ax[1] + cu[1] * sg * (cp.tw() / 2.0 + w / 2.0), *z];
            let st = [mid[0] - cv[0] * l / 2.0, mid[1] - cv[1] * l / 2.0, *z];
            let en = [mid[0] + cv[0] * l / 2.0, mid[1] + cv[1] * l / 2.0, *z];
            let f0 = frame(st, en, 0.0);
            let web_at_minus = dot(f0.u, cu) * sg > 0.0;
            let hw = w / 2.0;
            let outline = if c > 1e-6 {
                let pts = if web_at_minus {
                    json!([[0.0, -hw + c], [c, -hw], [l - c, -hw], [l, -hw + c], [l, hw], [0.0, hw]])
                } else {
                    json!([[0.0, -hw], [l, -hw], [l, hw - c], [l - c, hw], [c, hw], [0.0, hw - c]])
                };
                Some(json!({ "pts": pts }))
            } else {
                None
            };
            let key = format!("{}.cs{}", conn.id, li * 2 + si + 1);
            plates.push(PlateDraft {
                key: key.clone(),
                role: t0("conn.role.col-stiffener"),
                profile_name: format!("PL{}x{}", num1(p("cstT")), num1(w)),
                material: conn.ps("plateGrade", "A36"),
                start: st,
                end: en,
                rotation: 0.0,
                attach_to: conn.column.clone(),
                loose: false,
                outline,
            });
            welds.push(Weld {
                conn: Some(conn.id.clone()),
                stair: None,
                kind: "fillet",
                size: p("cstWeld"),
                between: [conn.column.clone().unwrap_or_default(), key],
                length: 2.0 * (l - 2.0 * c) + 4.0 * (w - c),
                r#where: t0("conn.weld.col-stiffener"),
                all_round: false,
            });
        }
    }
    (plates, welds)
}

pub fn build_end_plate(conn: &Conn, parts: &Drafts) -> Made {
    let (Some(bb), Some(cc)) = (parts.get(conn.beam.as_deref()), parts.get(conn.column.as_deref())) else {
        return fail(vec![t0("conn.err.part-missing")]);
    };
    let p = |k: &str| conn.p(k);
    if bb.profile.kind != "I" {
        return fail(vec![t0("conn.err.ep-beam-i")]);
    }
    if cc.profile.kind != "I" {
        return fail(vec![t0("conn.err.ep-column-i")]);
    }
    if !is_vertical(&cc.m) {
        return fail(vec![t0("conn.err.column-not-vertical")]);
    }
    let n = bb.m.at(&conn.end);
    let o = if conn.end == "start" { bb.m.end } else { bb.m.start };
    let z0 = min(cc.m.start[2], cc.m.end[2]);
    let z1 = max(cc.m.start[2], cc.m.end[2]);
    if (n[0] - cc.m.start[0]).abs() > TOL || (n[1] - cc.m.start[1]).abs() > TOL || n[2] < z0 - TOL || n[2] > z1 + TOL {
        return fail(vec![t0("conn.err.beam-off-column")]);
    }
    if (n[2] - o[2]).abs() > TOL {
        return fail(vec![t0("conn.err.ep-level-only")]);
    }
    if (bb.frame.v[2] - 1.0).abs() > 1e-6 {
        return fail(vec![t0("conn.err.ep-upright")]);
    }
    let away = norm([o[0] - n[0], o[1] - n[1], 0.0]);
    let fc = &cc.frame;
    let dv = dot(away, fc.v);
    let du = dot(away, fc.u);
    let on_web = du.abs() > 0.9999;
    if dv.abs() < 0.9999 && !on_web {
        return fail(vec![t0("conn.err.skew")]);
    }
    let mut problems = Vec::new();
    let (bp, cp) = (&bb.profile, &cc.profile);
    let face_off = if on_web { cp.tw() / 2.0 } else { cp.d() / 2.0 };
    let beam_top = n[2] + bb.voff + bp.d() / 2.0;
    let hp = bp.d() + p("extTop") + p("extBottom");
    let z_bot = beam_top - bp.d() - p("extBottom");
    let z_top = beam_top + p("extTop");
    let ctr = add(n, mul(away, face_off + p("tp") / 2.0));
    let rot = deg(atan2(away[1], away[0]));
    let plate = PlateDraft {
        key: format!("{}.plate", conn.id),
        role: t0("conn.role.endplate"),
        profile_name: pl(p("tp"), p("width")),
        material: conn.ps("plateGrade", "A36"),
        start: [ctr[0], ctr[1], z_bot],
        end: [ctr[0], ctr[1], z_top],
        rotation: rot,
        attach_to: conn.beam.clone(),
        loose: false,
        outline: None,
    };
    let w = norm([away[1], -away[0], 0.0]);
    let zc = (z_bot + z_top) / 2.0;
    let rows = max(1.0, round(p("rows")));
    let (mut holes, mut bolts) = (Vec::new(), Vec::new());
    let face_name = if on_web {
        "web"
    } else if dv > 0.0 {
        "top"
    } else {
        "bottom"
    };
    let flange_face = add(n, mul(away, face_off));
    let grip = p("tp") + if on_web { cp.tw() } else { cp.tf() };
    let bolt_len = ceil5(grip + p("allowance"));
    let col = conn.column.clone().unwrap_or_default();
    let mut i = 0.0;
    while i < rows && i < MAX_N {
        let z = zc + ((rows - 1.0) / 2.0 - i) * p("pitch");
        for sgn in [1.0, -1.0] {
            let on_face = [flange_face[0] + w[0] * sgn * p("gauge") / 2.0, flange_face[1] + w[1] * sgn * p("gauge") / 2.0, z];
            holes.push(WHole { target: plate.key.clone(), world: add(on_face, mul(away, p("tp") / 2.0)), face: "plate", d: p("hole") });
            holes.push(WHole { target: col.clone(), world: on_face, face: face_name, d: p("hole") });
            bolts.push(Bolt {
                conn: Some(conn.id.clone()),
                loose: None,
                d: p("boltD"),
                length: bolt_len,
                grip,
                grade: conn.pv("grade"),
                head: add(on_face, mul(away, p("tp"))),
                axis: mul(away, -1.0),
                kind: "BOLT".into(),
                phase: f64::NAN,
            });
        }
        i += 1.0;
    }
    let d0 = p("hole");
    let e1 = (hp - (rows - 1.0) * p("pitch")) / 2.0;
    let e2 = (p("width") - p("gauge")) / 2.0;
    if e1 < 1.2 * d0 {
        problems.push(t("conn.warn.e1", &[("e", fs(e1)), ("min", fs(1.2 * d0))]));
    }
    if e2 < 1.2 * d0 {
        problems.push(t("conn.warn.e2", &[("e", fs(e2)), ("min", fs(1.2 * d0))]));
    }
    if rows > 1.0 && p("pitch") < 2.2 * d0 {
        problems.push(t("conn.warn.pitch", &[("pitch", fs(p("pitch"))), ("min", fs(2.2 * d0))]));
    }
    if p("gauge") < 2.4 * d0 {
        problems.push(t("conn.warn.gauge", &[("gauge", fs(p("gauge"))), ("min", fs(2.4 * d0))]));
    }
    if on_web {
        let clear = cp.d() - 2.0 * cp.tf() - 2.0 * cp.r();
        if p("width") > clear + 1e-6 {
            problems.push(t("conn.warn.web-plate-wide", &[("w", fs(p("width"))), ("clear", fs(clear))]));
        }
        if bp.bf() > cp.d() - 2.0 * cp.tf() + 1e-6 {
            problems.push(t("conn.warn.web-beam-wide", &[("bf", fs(bp.bf())), ("clear", fs(cp.d() - 2.0 * cp.tf()))]));
        }
    } else {
        if p("gauge") / 2.0 - d0 / 2.0 < cp.tw() / 2.0 + cp.r() {
            problems.push(t0("conn.warn.holes-web"));
        }
        if p("gauge") / 2.0 + d0 / 2.0 > cp.bf() / 2.0 {
            problems.push(t0("conn.warn.holes-off-flange"));
        }
        if p("width") > cp.bf() + 1e-6 {
            problems.push(t0("conn.warn.plate-wide"));
        }
    }
    let mut i = 0.0;
    while i < rows && i < MAX_N {
        let z = zc + ((rows - 1.0) / 2.0 - i) * p("pitch");
        let in_beam = z > beam_top - bp.d() && z < beam_top;
        if in_beam && ((z - (beam_top - bp.d() / 2.0)).abs() + d0 / 2.0 > bp.d() / 2.0 - bp.tf() - p("weld")) {
            problems.push(t("conn.warn.row-near-flange", &[("row", F::N(i + 1.0))]));
        }
        if in_beam && p("gauge") / 2.0 - d0 / 2.0 < bp.tw() / 2.0 + p("weld") {
            problems.push(t0("conn.warn.gauge-tight"));
        }
        i += 1.0;
    }
    let beam = conn.beam.clone().unwrap_or_default();
    let mut plates = vec![plate.clone()];
    let mut welds = vec![Weld {
        conn: Some(conn.id.clone()),
        stair: None,
        kind: "fillet",
        size: p("weld"),
        between: [beam.clone(), plate.key.clone()],
        length: bp.perimeter,
        r#where: t0("conn.weld.beam-end"),
        all_round: true,
    }];
    let cst_sides = p("cstSides");
    if cst_sides.is_finite() && cst_sides != 0.0 {
        if on_web {
            problems.push(t0("conn.warn.cst-web"));
        } else {
            let (cs_p, cs_w) = column_stiffeners(conn, &p, bb, cc, beam_top, &mut problems);
            plates.extend(cs_p);
            welds.extend(cs_w);
        }
    }
    Made {
        built: true,
        planes: vec![],
        setbacks: vec![Setback { member: beam.clone(), end: conn.end.clone(), by: face_off + p("tp") }],
        welds,
        plates,
        holes,
        bolts,
        problems: uniq(problems),
        info: None,
    }
}

/// `buildShearTab(conn, ctx)`.
pub fn build_shear_tab(conn: &Conn, parts: &Drafts) -> Made {
    let (Some(bb), Some(cc)) = (parts.get(conn.beam.as_deref()), parts.get(conn.column.as_deref())) else {
        return fail(vec![t0("conn.err.part-missing")]);
    };
    let p = |k: &str| conn.p(k);
    if bb.profile.kind != "I" && bb.profile.kind != "C" {
        return fail(vec![t0("conn.err.st-beam")]);
    }
    if cc.profile.kind != "I" {
        return fail(vec![t0("conn.err.st-column-i")]);
    }
    if !is_vertical(&cc.m) {
        return fail(vec![t0("conn.err.column-not-vertical")]);
    }
    let n = bb.m.at(&conn.end);
    let o = if conn.end == "start" { bb.m.end } else { bb.m.start };
    let z0 = min(cc.m.start[2], cc.m.end[2]);
    let z1 = max(cc.m.start[2], cc.m.end[2]);
    if (n[0] - cc.m.start[0]).abs() > TOL || (n[1] - cc.m.start[1]).abs() > TOL || n[2] < z0 - TOL || n[2] > z1 + TOL {
        return fail(vec![t0("conn.err.beam-off-column")]);
    }
    let dir = norm(sub(o, n));
    let away_h = norm([dir[0], dir[1], 0.0]);
    if len(away_h) < 0.5 {
        return fail(vec![t0("conn.err.st-vertical-beam")]);
    }
    let (fc, bp, cp) = (&cc.frame, &bb.profile, &cc.profile);
    let dv = dot(away_h, fc.v);
    let du = dot(away_h, fc.u);
    let on_web = du.abs() > dv.abs();
    let nn = if on_web { mul(fc.u, sign(du)) } else { mul(fc.v, sign(dv)) };
    let face_off = if on_web { cp.tw() / 2.0 } else { cp.d() / 2.0 };
    let cos_a = dot(dir, nn);
    if cos_a < 0.5 {
        return fail(vec![t0("conn.err.st-too-skewed")]);
    }
    let mut problems = Vec::new();
    let bf = &bb.frame;
    let (uu, vv) = (bf.u, bf.v);
    let (w2, d2) = (bp.width / 2.0, bp.depth / 2.0);
    let mut setback = 0.0;
    for [u, v] in [[-w2, -d2], [w2, -d2], [w2, d2], [-w2, d2]] {
        let off = dot(add(mul(uu, u), mul(vv, v + bb.voff)), nn);
        setback = max(setback, (face_off + p("gap") - off) / cos_a);
    }
    let at = |s: f64, u: f64, v: f64| add(n, add(mul(dir, s), add(mul(uu, u), mul(vv, v + bb.voff))));
    let u_web = if bp.kind == "C" { -bp.bf() / 2.0 + bp.tw() } else { bp.tw() / 2.0 };
    let u_mid = u_web + p("tp") / 2.0;
    let mut s_face = 0.0;
    for u in [u_web, u_web + p("tp")] {
        s_face = max(s_face, (face_off - dot(mul(uu, u), nn)) / cos_a);
    }
    let rows = max(1.0, round(p("rows")));
    let vc = p("ev");
    let len_ = (rows - 1.0) * p("pitch") + 2.0 * p("edge");
    let s_mid = s_face + p("width") / 2.0;
    let s_bolt = s_face + p("eh");
    let c0 = at(s_mid, u_mid, vc - len_ / 2.0);
    let c1 = at(s_mid, u_mid, vc + len_ / 2.0);
    let f0 = frame(c0, c1, 0.0);
    let rot = deg(atan2(-dot(uu, f0.u), dot(uu, f0.v)));
    let plate = PlateDraft {
        key: format!("{}.plate", conn.id),
        role: t0("conn.role.sheartab"),
        profile_name: pl(p("tp"), p("width")),
        material: conn.ps("plateGrade", "A36"),
        start: c0,
        end: c1,
        rotation: rot,
        attach_to: conn.column.clone(),
        loose: false,
        outline: None,
    };
    let (mut holes, mut bolts) = (Vec::new(), Vec::new());
    let grip = p("tp") + bp.tw();
    let bolt_len = ceil5(grip + p("allowance"));
    let beam = conn.beam.clone().unwrap_or_default();
    let mut i = 0.0;
    while i < rows && i < MAX_N {
        let v = vc + ((rows - 1.0) / 2.0 - i) * p("pitch");
        holes.push(WHole { target: beam.clone(), world: at(s_bolt, u_web - bp.tw() / 2.0, v), face: "web", d: p("hole") });
        holes.push(WHole { target: plate.key.clone(), world: at(s_bolt, u_mid, v), face: "plate", d: p("hole") });
        bolts.push(Bolt {
            conn: Some(conn.id.clone()),
            loose: None,
            d: p("boltD"),
            length: bolt_len,
            grip,
            grade: conn.pv("grade"),
            head: at(s_bolt, u_web + p("tp"), v),
            axis: mul(uu, -1.0),
            kind: "BOLT".into(),
            phase: f64::NAN,
        });
        i += 1.0;
    }
    let d0 = p("hole");
    if p("edge") < 1.2 * d0 {
        problems.push(t("conn.warn.e1", &[("e", fs(p("edge"))), ("min", fs(1.2 * d0))]));
    }
    if p("width") - p("eh") < 1.2 * d0 {
        problems.push(t("conn.warn.st-e2", &[("e", fs(p("width") - p("eh"))), ("min", fs(1.2 * d0))]));
    }
    if rows > 1.0 && p("pitch") < 2.2 * d0 {
        problems.push(t("conn.warn.pitch", &[("pitch", fs(p("pitch"))), ("min", fs(2.2 * d0))]));
    }
    let clear_depth = bp.depth - 2.0 * (bp.tf() + bp.r_or0());
    if vc.abs() + len_ / 2.0 > clear_depth / 2.0 + 1e-6 {
        problems.push(t("conn.warn.st-tab-deep", &[("l", fs(len_)), ("clear", fs(clear_depth))]));
    }
    if p("eh") - setback + s_face < 1.5 * d0 {
        problems.push(t("conn.warn.st-beam-edge", &[("e", fs(p("eh") - (setback - s_face)))]));
    }
    if on_web && bp.bf() > cp.d() - 2.0 * cp.tf() + 1e-6 {
        problems.push(t("conn.warn.web-beam-wide", &[("bf", fs(bp.bf())), ("clear", fs(cp.d() - 2.0 * cp.tf()))]));
    }
    if !on_web && p("tp") > cp.bf() {
        problems.push(t0("conn.warn.plate-wide"));
    }
    let skew = deg(acos(min(1.0, dot(away_h, nn))));
    let slope = deg(asin(min(1.0, dir[2].abs())));
    let colid = conn.column.clone().unwrap_or_default();
    Made {
        built: true,
        planes: vec![],
        setbacks: vec![Setback { member: beam, end: conn.end.clone(), by: setback }],
        welds: vec![Weld {
            conn: Some(conn.id.clone()),
            stair: None,
            kind: "fillet",
            size: p("weld"),
            between: [colid, plate.key.clone()],
            length: 2.0 * len_,
            r#where: t0("conn.weld.tab"),
            all_round: false,
        }],
        plates: vec![plate],
        holes,
        bolts,
        problems: uniq(problems),
        info: Some(Obj::new().set("face", if on_web { "web" } else { "flange" }).set("skew", skew).set("slope", slope).done()),
    }
}

/// `buildBasePlate(conn, ctx)`.
pub fn build_base_plate(conn: &Conn, parts: &Drafts) -> Made {
    let Some(cc) = parts.get(conn.column.as_deref()) else { return fail(vec![t0("conn.err.column-missing")]) };
    let p = |k: &str| conn.p(k);
    if !is_vertical(&cc.m) {
        return fail(vec![t0("conn.err.bp-vertical")]);
    }
    let bottom_end = if cc.m.start[2] <= cc.m.end[2] { "start" } else { "end" };
    let bn = cc.m.at(bottom_end);
    let fc = &cc.frame;
    let cv = norm([fc.v[0], fc.v[1], 0.0]);
    let cu = norm([fc.u[0], fc.u[1], 0.0]);
    let zc = bn[2] + p("tp") / 2.0;
    let s = add(add(bn, mul(cv, -p("length") / 2.0)), [0.0, 0.0, p("tp") / 2.0]);
    let e = add(add(bn, mul(cv, p("length") / 2.0)), [0.0, 0.0, p("tp") / 2.0]);
    let plate_grade = conn.ps("plateGrade", "A36");
    let col = conn.column.clone().unwrap_or_default();
    let plate = PlateDraft {
        key: format!("{}.plate", conn.id),
        role: t0("conn.role.baseplate"),
        profile_name: pl(p("tp"), p("width")),
        material: plate_grade.clone(),
        start: [s[0], s[1], zc],
        end: [e[0], e[1], zc],
        rotation: 0.0,
        attach_to: conn.column.clone(),
        loose: false,
        outline: None,
    };
    let (mut holes, mut bolts) = (Vec::new(), Vec::new());
    let grout = crate::js::or(p("grout"), 0.0);
    let rod_len = p("embed") + grout + p("tp") + p("projection");
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            let pt = add(add(bn, mul(cv, a * p("sx") / 2.0)), mul(cu, b * p("sy") / 2.0));
            holes.push(WHole { target: plate.key.clone(), world: [pt[0], pt[1], zc], face: "plate", d: p("hole") });
            bolts.push(Bolt {
                conn: Some(conn.id.clone()),
                loose: None,
                d: p("rodD"),
                length: rod_len,
                grip: p("tp"),
                grade: conn.pv("grade"),
                head: [pt[0], pt[1], bn[2] + p("tp") + p("projection")],
                axis: [0.0, 0.0, -1.0],
                kind: "ANCHORBOLT".into(),
                phase: f64::NAN,
            });
        }
    }
    let mut problems = Vec::new();
    let cp = &cc.profile;
    let d0 = p("hole");
    let mut plates = vec![plate.clone()];
    let mut welds = vec![Weld {
        conn: Some(conn.id.clone()),
        stair: None,
        kind: "fillet",
        size: p("weld"),
        between: [col.clone(), plate.key.clone()],
        length: cp.perimeter,
        r#where: t0("conn.weld.column-base"),
        all_round: true,
    }];
    let top = bn[2] + p("tp");
    let stiff = p("stiffeners");
    if stiff == 2.0 || stiff == 4.0 {
        let hd = cp.depth / 2.0;
        let hw = if cp.kind == "I" || cp.kind == "C" { cp.tw() / 2.0 } else { cp.width / 2.0 };
        let mut runs = vec![(cv, hd, p("length") / 2.0), (mul(cv, -1.0), hd, p("length") / 2.0)];
        if stiff == 4.0 {
            runs.push((cu, hw, p("width") / 2.0));
            runs.push((mul(cu, -1.0), hw, p("width") / 2.0));
        }
        for (i, (dir, from, to)) in runs.into_iter().enumerate() {
            if to - from < 20.0 {
                problems.push(t0("conn.warn.stiff-room"));
                continue;
            }
            let a = add(bn, mul(dir, from));
            let b = add(bn, mul(dir, to));
            let z = top + p("stiffH") / 2.0;
            let st = PlateDraft {
                key: format!("{}.st{}", conn.id, i.saturating_add(1)),
                role: t0("conn.role.stiffener"),
                profile_name: pl(p("stiffT"), p("stiffH")),
                material: plate_grade.clone(),
                start: [a[0], a[1], z],
                end: [b[0], b[1], z],
                rotation: 90.0,
                attach_to: conn.column.clone(),
                loose: false,
                outline: None,
            };
            welds.push(Weld {
                conn: Some(conn.id.clone()),
                stair: None,
                kind: "fillet",
                size: p("weld"),
                between: [col.clone(), st.key.clone()],
                length: 2.0 * (p("stiffH") + (to - from)),
                r#where: t0("conn.weld.stiffener"),
                all_round: false,
            });
            plates.push(st);
        }
    } else if stiff != 0.0 && !stiff.is_nan() {
        problems.push(t0("conn.warn.stiff-count"));
    }
    if p("lugD") > 0.0 {
        let a = add(bn, mul(cv, -p("lugW") / 2.0));
        let b = add(bn, mul(cv, p("lugW") / 2.0));
        let z = bn[2] - p("lugD") / 2.0;
        let lug = PlateDraft {
            key: format!("{}.lug", conn.id),
            role: t0("conn.role.lug"),
            profile_name: pl(p("lugT"), p("lugD")),
            material: plate_grade.clone(),
            start: [a[0], a[1], z],
            end: [b[0], b[1], z],
            rotation: 90.0,
            attach_to: conn.column.clone(),
            loose: false,
            outline: None,
        };
        welds.push(Weld {
            conn: Some(conn.id.clone()),
            stair: None,
            kind: "fillet",
            size: p("weld"),
            between: [col.clone(), lug.key.clone()],
            length: 2.0 * (p("lugW") + p("lugT")),
            r#where: t0("conn.weld.lug"),
            all_round: true,
        });
        plates.push(lug);
        if p("lugD") <= grout + 1e-6 {
            problems.push(t("conn.warn.lug-grout", &[("d", fs(p("lugD"))), ("g", fs(grout))]));
        }
        if p("lugW") > p("length") || p("lugT") > p("width") {
            problems.push(t0("conn.warn.lug-big"));
        }
    }
    let washers = p("washers");
    if washers != 0.0 && !washers.is_nan() {
        let row = dg1_row(p("rodD"));
        let ws = crate::js::or(p("washerSize"), row.map_or(f64::NAN, |r| r.washer));
        let wt = crate::js::or(p("washerT"), row.map_or(f64::NAN, |r| r.washer_t));
        if ws == 0.0 || ws.is_nan() || wt == 0.0 || wt.is_nan() {
            problems.push(t0("conn.warn.washer-size"));
        } else {
            let heads: Vec<V3> = bolts.iter().map(|b| b.head).collect();
            for (i, head) in heads.into_iter().enumerate() {
                let c0 = [head[0], head[1]];
                let z = top + wt / 2.0;
                let w = PlateDraft {
                    key: format!("{}.w{}", conn.id, i.saturating_add(1)),
                    role: t0("conn.role.washer"),
                    profile_name: pl(wt, ws),
                    material: plate_grade.clone(),
                    start: [c0[0] - cv[0] * ws / 2.0, c0[1] - cv[1] * ws / 2.0, z],
                    end: [c0[0] + cv[0] * ws / 2.0, c0[1] + cv[1] * ws / 2.0, z],
                    rotation: 0.0,
                    attach_to: conn.column.clone(),
                    loose: true,
                    outline: None,
                };
                holes.push(WHole { target: w.key.clone(), world: [c0[0], c0[1], z], face: "plate", d: p("rodD") + 25.4 / 16.0 });
                plates.push(w);
            }
            let ws_set = p("washerSize");
            if row.is_some() && (ws_set == 0.0 || ws_set.is_nan()) && ws < p("hole") + 1e-6 {
                problems.push(t0("conn.warn.washer-hole"));
            }
            if p("projection") < wt + p("rodD") {
                problems.push(t("conn.warn.washer-projection", &[("min", fs(wt + p("rodD")))]));
            }
        }
    }
    if (p("length") - p("sx")) / 2.0 < 1.2 * d0 || (p("width") - p("sy")) / 2.0 < 1.2 * d0 {
        problems.push(t("conn.warn.rod-edge", &[("min", fs(1.2 * d0))]));
    }
    if p("sx") / 2.0 - d0 / 2.0 < cp.depth / 2.0 && p("sy") / 2.0 - d0 / 2.0 < cp.width / 2.0 {
        problems.push(t0("conn.warn.rods-inside"));
    }
    if p("length") < cp.depth || p("width") < cp.width {
        problems.push(t0("conn.warn.plate-small"));
    }
    Made {
        built: true,
        planes: vec![],
        setbacks: vec![Setback { member: col, end: bottom_end.into(), by: p("tp") }],
        plates,
        holes,
        bolts,
        welds,
        problems: uniq(problems),
        info: None,
    }
}

/// `buildSplice(conn, ctx)`.
pub fn build_splice(conn: &Conn, parts: &Drafts) -> Made {
    let (Some(aa), Some(bb)) = (parts.get(conn.a.as_deref()), parts.get(conn.b.as_deref())) else {
        return fail(vec![t0("conn.err.part-missing")]);
    };
    let p = |k: &str| conn.p(k);
    if aa.profile.kind != "I" || bb.profile.kind != "I" {
        return fail(vec![t0("conn.err.sp-i")]);
    }
    let (ap, bpf) = (&aa.profile, &bb.profile);
    if (ap.d() - bpf.d()).abs() > 1.0 || (ap.bf() - bpf.bf()).abs() > 1.0 {
        return fail(vec![t0("conn.err.sp-size")]);
    }
    let j = aa.m.at(&conn.a_end);
    let ax = aa.frame.x;
    let out_ = if conn.a_end == "end" { ax } else { mul(ax, -1.0) };
    let b_ax = bb.frame.x;
    if dot(ax, b_ax).abs() < 0.9999 {
        return fail(vec![t0("conn.err.sp-line")]);
    }
    let b_near = if dot(sub(bb.m.start, j), out_) < dot(sub(bb.m.end, j), out_) { "start" } else { "end" };
    let dj = sub(bb.m.at(b_near), j);
    if len(sub(dj, mul(ax, dot(dj, ax)))) > TOL || len(dj) > 50.0 {
        return fail(vec![t0("conn.err.sp-line")]);
    }
    let mut problems = Vec::new();
    if dot(aa.frame.v, bb.frame.v) < 0.9999 || (aa.voff - bb.voff).abs() > 0.5 {
        problems.push(t0("conn.warn.sp-turned"));
    }
    let (uu, vv) = (aa.frame.u, aa.frame.v);
    let mid = add(j, mul(out_, dot(dj, out_) / 2.0));
    let wp = |s: f64, u: f64, v: f64| add(mid, add(mul(out_, s), add(mul(uu, u), mul(vv, v + aa.voff))));
    let d2 = ap.d() / 2.0;
    let gap = p("jointGap");
    let a_id = conn.a.clone().unwrap_or_default();
    let b_id = conn.b.clone().unwrap_or_default();
    let setbacks = vec![
        Setback { member: a_id.clone(), end: conn.a_end.clone(), by: max(0.0, gap / 2.0 - dot(dj, out_) / 2.0) },
        Setback { member: b_id.clone(), end: b_near.into(), by: max(0.0, gap / 2.0 - dot(dj, out_) / 2.0) },
    ];
    let (mut plates, mut holes, mut bolts) = (Vec::new(), Vec::new(), Vec::new());
    let plate_grade = conn.ps("plateGrade", "A36");
    let plate_along =
        |plates: &mut Vec<PlateDraft>, key: &str, role: String, t_: f64, width: f64, length: f64, u: f64, v: f64, wdir: V3| -> String {
            let c0 = wp(-length / 2.0, u, v);
            let c1 = wp(length / 2.0, u, v);
            let f0 = frame(c0, c1, 0.0);
            let rot = deg(atan2(dot(wdir, f0.v), dot(wdir, f0.u)));
            let k = format!("{}.{}", conn.id, key);
            plates.push(PlateDraft {
                key: k.clone(),
                role,
                profile_name: pl(t_, width),
                material: plate_grade.clone(),
                start: c0,
                end: c1,
                rotation: rot,
                attach_to: conn.a.clone(),
                loose: false,
                outline: None,
            });
            k
        };
    let face_of = |part: &Draft, normal: V3| if dot(normal, part.frame.v) > 0.0 { "top" } else { "bottom" };
    let n_f = max(1.0, round(p("flangeRows")));
    let lf = gap + 2.0 * (2.0 * p("flangeEdge") + (n_f - 1.0) * p("flangePitch"));
    let g_f = crate::js::or(p("flangeGauge"), ap.bf() - 80.0);
    for sg in [1.0, -1.0] {
        let key = plate_along(
            &mut plates,
            if sg > 0.0 { "ft" } else { "fb" },
            t0(if sg > 0.0 { "conn.role.sp-flange-top" } else { "conn.role.sp-flange-bottom" }),
            p("flangeT"),
            ap.bf(),
            lf,
            0.0,
            sg * (d2 + p("flangeT") / 2.0),
            uu,
        );
        let grip = ap.tf() + p("flangeT");
        let bl = ceil5(grip + p("allowance"));
        for side in [-1.0, 1.0] {
            let mut i = 0.0;
            while i < n_f && i < MAX_N {
                for gu in [-g_f / 2.0, g_f / 2.0] {
                    let sx = side * (gap / 2.0 + p("flangeEdge") + i * p("flangePitch"));
                    let (member_id, part) = if side < 0.0 { (&a_id, aa) } else { (&b_id, bb) };
                    holes.push(WHole {
                        target: member_id.clone(),
                        world: wp(sx, gu, sg * (d2 - ap.tf() / 2.0)),
                        face: face_of(part, mul(vv, sg)),
                        d: p("hole"),
                    });
                    holes.push(WHole {
                        target: key.clone(),
                        world: wp(sx, gu, sg * (d2 + p("flangeT") / 2.0)),
                        face: "plate",
                        d: p("hole"),
                    });
                    bolts.push(Bolt {
                        conn: Some(conn.id.clone()),
                        loose: None,
                        d: p("boltD"),
                        length: bl,
                        grip,
                        grade: conn.pv("grade"),
                        head: wp(sx, gu, sg * (d2 + p("flangeT"))),
                        axis: mul(vv, -sg),
                        kind: "BOLT".into(),
                        phase: f64::NAN,
                    });
                }
                i += 1.0;
            }
        }
    }
    let clear = ap.d() - 2.0 * (ap.tf() + ap.r_or0());
    let n_w = max(1.0, round(p("webRows")));
    let c_w = max(1.0, round(p("webCols")));
    // Spec gap: the JS has no limit on webRows × webCols (each up to 10 000 in a file: 10⁸ bolts, which no page
    // survives); past 100 000 web bolts the splice is refused here instead of exhausting memory.
    if n_w * c_w > 100_000.0 {
        return fail(vec![t0("conn.warn.sp-web-rows")]);
    }
    let hw = crate::js::or(p("webH"), ((clear - 20.0) / 5.0).floor() * 5.0);
    let lw = gap + 2.0 * (2.0 * p("webEdge") + (c_w - 1.0) * p("webPitchX"));
    let mut wps = Vec::new();
    for sg in [1.0, -1.0] {
        wps.push(plate_along(
            &mut plates,
            if sg > 0.0 { "w1" } else { "w2" },
            t0("conn.role.sp-web"),
            p("webT"),
            hw,
            lw,
            sg * (ap.tw() / 2.0 + p("webT") / 2.0),
            0.0,
            vv,
        ));
    }
    let grip_w = ap.tw() + 2.0 * p("webT");
    let bl_w = ceil5(grip_w + p("allowance"));
    for side in [-1.0, 1.0] {
        let mut jj = 0.0;
        while jj < c_w && jj < MAX_N {
            let mut i = 0.0;
            while i < n_w && i < MAX_N {
                let sx = side * (gap / 2.0 + p("webEdge") + jj * p("webPitchX"));
                let v = ((n_w - 1.0) / 2.0 - i) * p("webPitch");
                holes.push(WHole {
                    target: if side < 0.0 { a_id.clone() } else { b_id.clone() },
                    world: wp(sx, 0.0, v),
                    face: "web",
                    d: p("hole"),
                });
                for (k, key) in wps.iter().enumerate() {
                    let sgn = if k == 0 { 1.0 } else { -1.0 };
                    holes.push(WHole {
                        target: key.clone(),
                        world: wp(sx, sgn * (ap.tw() / 2.0 + p("webT") / 2.0), v),
                        face: "plate",
                        d: p("hole"),
                    });
                }
                bolts.push(Bolt {
                    conn: Some(conn.id.clone()),
                    loose: None,
                    d: p("boltD"),
                    length: bl_w,
                    grip: grip_w,
                    grade: conn.pv("grade"),
                    head: wp(sx, ap.tw() / 2.0 + p("webT"), v),
                    axis: mul(uu, -1.0),
                    kind: "BOLT".into(),
                    phase: f64::NAN,
                });
                i += 1.0;
            }
            jj += 1.0;
        }
    }
    let d0 = p("hole");
    for (e, name) in [(p("flangeEdge"), "flangeEdge"), (p("webEdge"), "webEdge")] {
        if e < 1.2 * d0 {
            problems.push(t("conn.warn.sp-edge", &[("name", F::S(t0(param_label_key(name)))), ("e", fs(e)), ("min", fs(1.2 * d0))]));
        }
    }
    if n_f > 1.0 && p("flangePitch") < 2.2 * d0 {
        problems.push(t("conn.warn.pitch", &[("pitch", fs(p("flangePitch"))), ("min", fs(2.2 * d0))]));
    }
    if n_w > 1.0 && p("webPitch") < 2.4 * d0 {
        problems.push(t("conn.warn.pitch", &[("pitch", fs(p("webPitch"))), ("min", fs(2.4 * d0))]));
    }
    if g_f < 2.4 * d0 {
        problems.push(t("conn.warn.sp-gauge", &[("g", fs(g_f)), ("min", fs(2.4 * d0))]));
    }
    if (ap.bf() - g_f) / 2.0 < 1.2 * d0 {
        problems.push(t("conn.warn.sp-gauge-edge", &[("e", fs((ap.bf() - g_f) / 2.0)), ("min", fs(1.2 * d0))]));
    }
    if g_f / 2.0 - d0 / 2.0 < ap.tw() / 2.0 + ap.r_or0() {
        problems.push(t0("conn.warn.sp-gauge-web"));
    }
    if hw > clear + 1e-6 {
        problems.push(t("conn.warn.sp-web-deep", &[("h", fs(hw)), ("clear", fs(clear))]));
    }
    if (n_w - 1.0) * p("webPitch") + 2.0 * 1.2 * d0 > hw + 1e-6 {
        problems.push(t0("conn.warn.sp-web-rows"));
    }
    Made { built: true, planes: vec![], setbacks, plates, holes, bolts, welds: vec![], problems: uniq(problems), info: None }
}

/// `buildGusset(conn, ctx)` (`conns`: the model's connections, for a base plate under the support).
pub fn build_gusset(conn: &Conn, parts: &Drafts, conns: &[Conn]) -> Made {
    let (Some(bb), Some(ss)) = (parts.get(conn.brace.as_deref()), parts.get(conn.support.as_deref())) else {
        return fail(vec![t0("conn.err.part-missing")]);
    };
    let p = |k: &str| conn.p(k);
    let bp = &bb.profile;
    let kind = bp.kind.as_str();
    if !["L", "PL", "RHS", "CHS"].contains(&kind) {
        return fail(vec![t0("conn.err.gu-brace")]);
    }
    let n = bb.m.at(&conn.end);
    if seg_dist(n, ss.m.start, ss.m.end) > TOL {
        return fail(vec![t0("conn.err.gu-off")]);
    }
    let d = norm(sub(if conn.end == "start" { bb.m.end } else { bb.m.start }, n));
    let sx = ss.frame.x;
    let cr = [d[1] * sx[2] - d[2] * sx[1], d[2] * sx[0] - d[0] * sx[2], d[0] * sx[1] - d[1] * sx[0]];
    if len(cr) < 0.2 {
        return fail(vec![t0("conn.err.gu-along")]);
    }
    let np = norm(cr);
    let mut wv = norm([np[1] * sx[2] - np[2] * sx[1], np[2] * sx[0] - np[0] * sx[2], np[0] * sx[1] - np[1] * sx[0]]);
    if dot(wv, d) < 0.0 {
        wv = mul(wv, -1.0);
    }
    let (uu, vv, bv) = (bb.frame.u, bb.frame.v, bb.voff);
    let mut problems = Vec::new();
    let tg = p("tp");
    let bolt_mode;
    let mut o = 0.0;
    let mut hole: Option<(&'static str, f64, f64)> = None;
    let mut leg_t = 0.0;
    let at = |s_: f64, u: f64, v: f64| add(n, add(mul(d, s_), add(mul(uu, u), mul(vv, v + bv))));
    if kind == "RHS" || kind == "CHS" {
        bolt_mode = false;
    } else if kind == "PL" {
        if dot(vv, np).abs() < 0.99 {
            return fail(vec![t0("conn.err.gu-turn")]);
        }
        bolt_mode = true;
        leg_t = bp.t();
        o = dot(vv, np) * (-bp.t() / 2.0 + bv - tg / 2.0);
        hole = Some(("plate", crate::js::or(p("braceGauge"), 0.0), 0.0));
    } else {
        let leg1 = dot(vv, np).abs() > 0.99;
        let leg2 = dot(uu, np).abs() > 0.99;
        if !leg1 && !leg2 {
            return fail(vec![t0("conn.err.gu-turn")]);
        }
        bolt_mode = true;
        leg_t = bp.t();
        let g = crate::js::or(p("braceGauge"), bp.b() / 2.0);
        let h = bp.b() / 2.0;
        if leg1 {
            o = dot(vv, np) * (-h + bv - tg / 2.0);
            hole = Some(("bottom", -h + g, -h + bp.t() / 2.0));
        } else {
            o = dot(uu, np) * (-h - tg / 2.0) + dot(vv, np) * bv;
            hole = Some(("web", -h + bp.t() / 2.0, -h + g));
        }
        if bp.b() - g < 1.2 * p("hole") {
            problems.push(t("conn.warn.gu-toe", &[("e", fs(bp.b() - g)), ("min", fs(1.2 * p("hole")))]));
        }
        if g - p("hole") / 2.0 < bp.t() {
            problems.push(t0("conn.warn.gu-heel"));
        }
    }
    let (w2, h2) = (bp.width / 2.0, bp.depth / 2.0);
    let corners: Vec<V3> = [[-w2, -h2], [w2, -h2], [w2, h2], [-w2, h2]].iter().map(|&[u, v]| add(mul(uu, u), mul(vv, v + bv))).collect();
    let others: Vec<&Draft> = parts.list.iter().filter(|x| x.m.id != bb.m.id && seg_dist(n, x.m.start, x.m.end) <= TOL).collect();
    let mut setback = 0.0;
    let need = |nv: V3, off: f64| -> f64 {
        let dn = dot(d, nv);
        if dn < 0.05 {
            return f64::INFINITY;
        }
        max(0.0, max_of(corners.iter().map(|&c| (off + p("braceGap") - dot(c, nv)) / dn)))
    };
    for x in &others {
        let xa = x.frame.x;
        let nl = sub(d, mul(xa, dot(d, xa)));
        let xc: Vec<V3> = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .iter()
            .map(|&[a, b]| add(mul(x.frame.u, a * x.profile.width / 2.0), mul(x.frame.v, b * x.profile.depth / 2.0 + x.voff)))
            .collect();
        let mut s_x = f64::INFINITY;
        if len(nl) > 1e-6 {
            let nv = norm(nl);
            s_x = need(nv, max_of(xc.iter().map(|&c| dot(c, nv))));
        }
        for e in ["start", "end"] {
            if len(sub(x.m.at(e), n)) > TOL {
                continue;
            }
            let axv = if e == "end" { xa } else { mul(xa, -1.0) };
            s_x = min(s_x, need(axv, 0.0));
        }
        if s_x.is_finite() {
            setback = max(setback, s_x);
        }
    }
    let base = conns.iter().find(|c| c.kind == "baseplate" && c.column.as_deref() == Some(ss.m.id.as_str()));
    let s_bottom = if ss.m.start[2] <= ss.m.end[2] { "start" } else { "end" };
    let on_base = base.is_some() && len(sub(ss.m.at(s_bottom), n)) <= TOL;
    let base_tp = base.map_or(f64::NAN, |b| b.p("tp"));
    if on_base {
        setback = max(setback, need([0.0, 0.0, 1.0], base_tp));
    }
    let brace_id = conn.brace.clone().unwrap_or_default();
    let support_id = conn.support.clone().unwrap_or_default();
    let setbacks = vec![Setback { member: brace_id.clone(), end: conn.end.clone(), by: setback }];
    let gpt = |q: V3| [dot(sub(q, n), sx), dot(sub(q, n), wv)];
    let on_plane = |q: V3| add(q, mul(np, o - dot(sub(q, n), np)));
    let (mut holes, mut bolts, mut welds) = (Vec::new(), Vec::new(), Vec::new());
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let gkey = format!("{}.gusset", conn.id);
    if bolt_mode {
        let (hface, hu, hv) = hole.unwrap_or(("plate", 0.0, 0.0));
        let nb = max(1.0, round(p("bolts")));
        let away = {
            let sg = sign(o - dot(at(0.0, hu, hv), np));
            if sg == 0.0 || sg.is_nan() { 1.0 } else { sg }
        };
        let grip = leg_t + tg;
        let bl = ceil5(grip + p("allowance"));
        let mut k = 0.0;
        while k < nb && k < MAX_N {
            let s_k = setback + p("braceEdge") + k * p("bracePitch");
            let pp = at(s_k, hu, hv);
            let qq = on_plane(pp);
            holes.push(WHole { target: brace_id.clone(), world: pp, face: hface, d: p("hole") });
            holes.push(WHole { target: gkey.clone(), world: qq, face: "plate", d: p("hole") });
            bolts.push(Bolt {
                conn: Some(conn.id.clone()),
                loose: None,
                d: p("boltD"),
                length: bl,
                grip,
                grade: conn.pv("grade"),
                head: add(qq, mul(np, -away * (tg / 2.0 + leg_t))),
                axis: mul(np, away),
                kind: "BOLT".into(),
                phase: f64::NAN,
            });
            pts.push(gpt(qq));
            k += 1.0;
        }
        if p("braceEdge") < 1.2 * p("hole") {
            problems.push(t("conn.warn.e1", &[("e", fs(p("braceEdge"))), ("min", fs(1.2 * p("hole")))]));
        }
        if nb > 1.0 && p("bracePitch") < 2.2 * p("hole") {
            problems.push(t("conn.warn.pitch", &[("pitch", fs(p("bracePitch"))), ("min", fs(2.2 * p("hole")))]));
        }
    } else {
        for s_ in [setback, setback + p("lap")] {
            for &c in &corners {
                pts.push(gpt(on_plane(add(add(n, mul(d, s_)), c))));
            }
        }
        welds.push(Weld {
            conn: Some(conn.id.clone()),
            stair: None,
            kind: "fillet",
            size: p("weld"),
            between: [brace_id.clone(), gkey.clone()],
            length: 4.0 * p("lap"),
            r#where: t0("conn.weld.knife"),
            all_round: false,
        });
    }
    let sc: Vec<V3> = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
        .iter()
        .map(|&[a, b]| add(mul(ss.frame.u, a * ss.profile.width / 2.0), mul(ss.frame.v, b * ss.profile.depth / 2.0 + ss.voff)))
        .collect();
    let w0 = max_of(sc.iter().map(|&c| dot(c, wv)));
    let mg = if bolt_mode { p("braceEdge") } else { 2.0 * p("weld") + 10.0 };
    let mut a0 = min_of(pts.iter().map(|q| q[0])) - mg;
    let mut a1 = max_of(pts.iter().map(|q| q[0])) + mg;
    let w1 = max_of(pts.iter().map(|q| q[1])) + mg;
    let need0 = min_of(pts.iter().map(|q| q[0]));
    let need1 = max_of(pts.iter().map(|q| q[0]));
    let s_a = [dot(sub(ss.m.start, n), sx), dot(sub(ss.m.end, n), sx)];
    let mut lo = min(s_a[0], s_a[1]);
    let mut hi = max(s_a[0], s_a[1]);
    if on_base {
        if s_bottom == "start" {
            lo = max(lo, dot(sub(ss.m.start, n), sx) + base_tp);
        } else {
            hi = min(hi, dot(sub(ss.m.end, n), sx) - base_tp);
        }
    }
    for x in &others {
        if x.m.id == ss.m.id || dot(x.frame.x, wv).abs() < 0.5 {
            continue;
        }
        let xs: Vec<f64> = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .iter()
            .map(|&[a, b]| {
                dot(
                    add(
                        add(sub(x.m.start, n), mul(x.frame.u, a * x.profile.width / 2.0)),
                        mul(x.frame.v, b * x.profile.depth / 2.0 + x.voff),
                    ),
                    sx,
                )
            })
            .collect();
        let xlo = min_of(xs.iter().copied());
        let xhi = max_of(xs.iter().copied());
        if need1 <= xlo {
            hi = min(hi, xlo);
        } else if need0 >= xhi {
            lo = max(lo, xhi);
        }
    }
    if on_base && s_bottom == "start" && dot(d, sx) > 0.0 {
        a0 = lo;
    }
    if on_base && s_bottom == "end" && dot(d, sx) < 0.0 {
        a1 = hi;
    }
    a0 = max(a0, lo);
    a1 = min(a1, hi);
    let room = if bolt_mode { min(p("braceEdge"), 1.2 * p("hole")) } else { p("weld") };
    if a0 > need0 - room + 1e-6 || a1 < need1 + room - 1e-6 || a1 - a0 < 20.0 {
        problems.push(t0("conn.warn.gu-fit"));
    }
    if a1 - a0 < 20.0 {
        problems.push(t0("conn.err.gu-room"));
        return fail(problems);
    }
    let wm = (w0 + w1) / 2.0;
    let qa = |a: f64| add(n, add(mul(np, o), add(mul(sx, a), mul(wv, wm))));
    let (c0, c1) = (qa(a0), qa(a1));
    let f0 = frame(c0, c1, 0.0);
    let rot = deg(atan2(dot(wv, f0.v), dot(wv, f0.u)));
    let plates = vec![PlateDraft {
        key: gkey.clone(),
        role: t0("conn.role.gusset"),
        profile_name: pl(tg, round(w1 - w0)),
        material: conn.ps("plateGrade", "A36"),
        start: c0,
        end: c1,
        rotation: rot,
        attach_to: conn.support.clone(),
        loose: false,
        outline: None,
    }];
    welds.insert(
        0,
        Weld {
            conn: Some(conn.id.clone()),
            stair: None,
            kind: "fillet",
            size: p("weld"),
            between: [support_id, gkey],
            length: 2.0 * (a1 - a0),
            r#where: t0("conn.weld.gusset"),
            all_round: false,
        },
    );
    Made {
        built: true,
        planes: vec![],
        setbacks,
        plates,
        holes,
        bolts,
        welds,
        problems: uniq(problems),
        info: Some(Obj::new().set("mode", if bolt_mode { "bolt" } else { "knife" }).set("setback", setback).done()),
    }
}

/// `buildMitre(conn, ctx)`. The section center lines of the two members must meet (within 1 mm; members on one node
/// meet there, or wherever their offsets take the center lines in the plane they share). n, the mitre plane's normal,
/// points from a's side to b's; `out` runs in the plane toward the outside corner; `w` across (the joint plane's normal).
pub fn build_mitre(conn: &Conn, parts: &Drafts) -> Made {
    let (Some(a), Some(b)) = (parts.get(conn.a.as_deref()), parts.get(conn.b.as_deref())) else {
        return fail(vec![t0("conn.err.part-missing")]);
    };
    let p = |k: &str| conn.p(k);
    if a.profile.kind != "I" || b.profile.kind != "I" {
        return fail(vec![t0("conn.err.mi-i")]);
    }
    let oa = add(a.frame.o, mul(a.frame.v, a.voff));
    let ob = add(b.frame.o, mul(b.frame.v, b.voff));
    let (xa, xb) = (a.frame.x, b.frame.x);
    let bxd = dot(xa, xb);
    let den = 1.0 - bxd * bxd;
    if den < 1e-8 {
        return fail(vec![t0("conn.err.mi-line")]);
    }
    let r = sub(oa, ob);
    let (da, db) = (dot(xa, r), dot(xb, r));
    let sa = (bxd * db - da) / den;
    let sb = (db - bxd * da) / den;
    let pa = add(oa, mul(xa, sa));
    let pb = add(ob, mul(xb, sb));
    if len(sub(pa, pb)) > TOL {
        return fail(vec![t("conn.err.mi-meet", &[("d", fs(len(sub(pa, pb))))])]);
    }
    let j = mul(add(pa, pb), 0.5);
    // each member must reach the joint with the end named (its far end on the other side)
    let reach = 2.0 * max(a.profile.depth, b.profile.depth) + 50.0;
    let ea = if conn.a_end == "end" { mul(xa, -1.0) } else { xa };
    let eb = if conn.b_end == "end" { mul(xb, -1.0) } else { xb };
    for (d, e, end, o) in [(&*a, ea, conn.a_end.as_str(), oa), (&*b, eb, conn.b_end.as_str(), ob)] {
        let near_ = add(o, mul(d.frame.x, if end == "start" { 0.0 } else { d.frame.len }));
        let far_ = add(o, mul(d.frame.x, if end == "start" { d.frame.len } else { 0.0 }));
        if len(sub(near_, j)) > reach || dot(sub(far_, j), e) <= 0.0 {
            return fail(vec![t("conn.err.mi-meet", &[("d", fs(len(sub(near_, j))))])]);
        }
    }
    let cos_t = dot(ea, eb);
    let angle = acos(max(-1.0, min(1.0, cos_t))) * 180.0 / PI;
    if cos_t < -0.9998 {
        return fail(vec![t0("conn.err.mi-line")]);
    }
    if angle < MITRE_MIN_ANGLE {
        return fail(vec![t("conn.err.mi-sharp", &[("a", fs(angle)), ("min", F::N(MITRE_MIN_ANGLE))])]);
    }
    let n = norm(sub(eb, ea));
    let out_dir = norm(mul(add(ea, eb), -1.0));
    let w = norm(cross(ea, eb));
    let mut problems: Vec<String> = Vec::new();
    let in_web_plane = |d: &Draft| dot(w, d.frame.u).abs() > 0.9999;
    let square = |d: &Draft| in_web_plane(d) || dot(w, d.frame.v).abs() > 0.9999;
    if !square(a) || !square(b) {
        problems.push(t0("conn.warn.mi-twisted"));
    }
    let (ap, bp) = (&a.profile, &b.profile);
    if (ap.d() - bp.d()).abs() > 1.0 || (ap.bf() - bp.bf()).abs() > 1.0 {
        problems.push(t("conn.warn.mi-size", &[("a", F::from(ap.name.as_str())), ("b", F::from(bp.name.as_str()))]));
    }
    let plates_f = p("plates");
    let plates_on = plates_f.is_finite() && plates_f != 0.0;
    if plates_on && !(in_web_plane(a) && in_web_plane(b)) {
        problems.push(t0("conn.err.mi-plates-web"));
        return fail(problems);
    }
    let a_id = conn.a.clone().unwrap_or_else(|| a.m.id.clone());
    let b_id = conn.b.clone().unwrap_or_else(|| b.m.id.clone());
    let off = p("mGap") / 2.0 + if plates_on { p("tp") } else { 0.0 };
    let face_a = sub(j, mul(n, off));
    let face_b = add(j, mul(n, off));
    let planes = vec![
        Plane { member: a_id.clone(), end: conn.a_end.clone(), n, p: face_a },
        Plane { member: b_id.clone(), end: conn.b_end.clone(), n: mul(n, -1.0), p: face_b },
    ];
    // a member's section edge lines (u, v from its center) cut by its face: [along out, across w] from the face's point
    let cut_at = |d: &Draft, face: V3, nn: V3, u: f64, v: f64| -> [f64; 2] {
        let q = add(add(d.frame.o, mul(d.frame.u, u)), mul(d.frame.v, v + d.voff));
        let k = dot(nn, sub(face, q)) / dot(nn, d.frame.x);
        let x = sub(add(q, mul(d.frame.x, k)), face);
        [dot(x, out_dir), dot(x, w)]
    };
    let corners = |d: &Draft| -> [[f64; 2]; 4] {
        let (u2, v2) = (d.profile.width / 2.0, d.profile.depth / 2.0);
        [[-u2, -v2], [u2, -v2], [u2, v2], [-u2, v2]]
    };
    let cut_a: Vec<[f64; 2]> = corners(a).iter().map(|&[u, v]| cut_at(a, face_a, n, u, v)).collect();
    let cut_b: Vec<[f64; 2]> = corners(b).iter().map(|&[u, v]| cut_at(b, face_b, n, u, v)).collect();
    let mut all: Vec<[f64; 2]> = Vec::with_capacity(8);
    all.extend(cut_a.iter().copied());
    all.extend(cut_b.iter().copied());
    let o0 = all.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min);
    let o1 = all.iter().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max);
    let w0 = all.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min);
    let w1 = all.iter().map(|q| q[1]).fold(f64::NEG_INFINITY, f64::max);
    let wm = (w0 + w1) / 2.0;
    let info = Obj::new()
        .set("angle", angle)
        .set("cut", (180.0 - angle) / 2.0)
        .set("J", p3v(j))
        .set("n", p3v(n))
        .set("out", p3v(out_dir))
        .set("w", p3v(w))
        .done();
    let mut out = Made {
        built: true,
        planes,
        plates: Vec::new(),
        holes: Vec::new(),
        bolts: Vec::new(),
        welds: Vec::new(),
        problems: Vec::new(),
        info: Some(info),
        ..Made::default()
    };
    let d0 = p("hole");
    let plate_grade = conn.ps("plateGrade", "A36");
    if plates_on {
        let mw = p("mWidth");
        let width = if mw.is_finite() && mw != 0.0 { mw } else { round(w1 - w0) };
        let s0 = o0 - p("extInner");
        let s1 = o1 + p("extOuter");
        let plate = |key: &str, member: &str, face: V3, toward: f64| -> PlateDraft {
            let c = add(add(face, mul(n, toward * p("tp") / 2.0)), mul(w, wm));
            let st = add(c, mul(out_dir, s0));
            let en = add(c, mul(out_dir, s1));
            let f0 = frame(st, en, 0.0);
            let rot = atan2(-dot(n, f0.u), dot(n, f0.v)) * 180.0 / PI;
            PlateDraft {
                key: format!("{}.{}", conn.id, key),
                role: t0("conn.role.mitre-plate"),
                profile_name: format!("PL{}x{}", num1(p("tp")), num1(width)),
                material: plate_grade.clone(),
                start: st,
                end: en,
                rotation: rot,
                attach_to: Some(member.to_string()),
                loose: false,
                outline: None,
            }
        };
        let pa_plate = plate("pa", &a_id, face_a, 1.0);
        let pb_plate = plate("pb", &b_id, face_b, -1.0);
        let (key_a, key_b) = (pa_plate.key.clone(), pb_plate.key.clone());
        out.plates.push(pa_plate);
        out.plates.push(pb_plate);
        // bolt rows along `out`: between the flanges (spread, or at a pitch about the middle), and one in the outside extension
        let inner = |d: &Draft, face: V3, nn: V3| -> [f64; 2] {
            let mut res = [0.0; 2];
            for (i, &sg) in [-1.0, 1.0].iter().enumerate() {
                res[i] = cut_at(d, face, nn, 0.0, sg * (d.profile.depth / 2.0 - d.profile.tf()))[0];
            }
            res
        };
        let ia = inner(a, face_a, n);
        let ib = inner(b, face_b, mul(n, -1.0));
        let c0 = max(min_of(ia), min_of(ib));
        let c1 = min(max_of(ia), max_of(ib));
        let rows = max(1.0, round(p("rows")));
        let mut ts: Vec<f64> = Vec::new();
        if p("mPitch") > 0.0 {
            for i in 0..rows as usize {
                ts.push((c0 + c1) / 2.0 + ((rows - 1.0) / 2.0 - i as f64) * p("mPitch"));
            }
        } else {
            let a_ = c0 + p("weld") + d0;
            let b_ = c1 - p("weld") - d0;
            for i in 0..rows as usize {
                ts.push(if rows == 1.0 { (a_ + b_) / 2.0 } else { a_ + i as f64 * (b_ - a_) / (rows - 1.0) });
            }
        }
        let out_row_f = p("outRow");
        let out_row = out_row_f.is_finite() && out_row_f != 0.0;
        if out_row {
            ts.push(o1 + p("extOuter") / 2.0);
        }
        let mg = p("mGauge");
        let g = if mg.is_finite() && mg != 0.0 { mg } else { max(((2.4 * d0 / 5.0).ceil()) * 5.0, round(width / 2.0 / 5.0) * 5.0) };
        let grip = 2.0 * p("tp") + p("mGap");
        let bolt_len = ((grip + p("allowance")) / 5.0).ceil() * 5.0;
        for &tt in &ts {
            for &sg in &[1.0, -1.0] {
                let m = add(j, add(mul(out_dir, tt), mul(w, wm + sg * g / 2.0)));
                out.holes.push(WHole {
                    target: key_a.clone(),
                    world: sub(m, mul(n, p("mGap") / 2.0 + p("tp") / 2.0)),
                    face: "plate",
                    d: d0,
                });
                out.holes.push(WHole {
                    target: key_b.clone(),
                    world: add(m, mul(n, p("mGap") / 2.0 + p("tp") / 2.0)),
                    face: "plate",
                    d: d0,
                });
                out.bolts.push(Bolt {
                    conn: Some(conn.id.clone()),
                    loose: None,
                    d: p("boltD"),
                    length: bolt_len,
                    grip,
                    grade: conn.pv("grade"),
                    head: sub(m, mul(n, p("mGap") / 2.0 + p("tp"))),
                    axis: n,
                    kind: "BOLT".into(),
                    phase: f64::NAN,
                });
            }
        }
        for (d, key) in [(a, key_a), (b, key_b)] {
            let cos_x = dot(n, d.frame.x).abs();
            out.welds.push(Weld {
                conn: Some(conn.id.clone()),
                stair: None,
                kind: "fillet",
                size: p("weld"),
                between: [d.m.id.clone(), key],
                length: d.profile.perimeter / cos_x,
                r#where: t0("conn.weld.mitre"),
                all_round: true,
            });
        }
        // checks (warnings; EN 1993-1-8 Table 3.3 minimums as for end plates)
        let e2 = (width - g) / 2.0;
        if e2 < 1.2 * d0 {
            problems.push(t("conn.warn.e2", &[("e", fs(e2)), ("min", fs(1.2 * d0))]));
        }
        if g < 2.4 * d0 {
            problems.push(t("conn.warn.gauge", &[("gauge", fs(g)), ("min", fs(2.4 * d0))]));
        }
        let mut sorted = ts.clone();
        sorted.sort_by(|x, y| crate::js::ord(x - y));
        for i in 1..sorted.len() {
            let gap = sorted[i] - sorted[i - 1];
            if gap < 2.2 * d0 - 1e-6 {
                problems.push(t("conn.warn.pitch", &[("pitch", fs(gap)), ("min", fs(2.2 * d0))]));
                break;
            }
        }
        let e1 = if sorted.is_empty() { 0.0 } else { min(sorted[0] - s0, s1 - sorted[sorted.len() - 1]) };
        if e1 < 1.2 * d0 {
            problems.push(t("conn.warn.e1", &[("e", fs(e1)), ("min", fs(1.2 * d0))]));
        }
        let between = &ts[..ts.len().min(rows as usize)];
        if between.iter().any(|&tt| tt - d0 / 2.0 < c0 + p("weld") - 1e-6 || tt + d0 / 2.0 > c1 - p("weld") + 1e-6) {
            problems.push(t0("conn.warn.mi-row-flange"));
        }
        if g / 2.0 - d0 / 2.0 < max(ap.tw(), bp.tw()) / 2.0 + p("weld") {
            problems.push(t0("conn.warn.gauge-tight"));
        }
        if out_row && p("extOuter") < 2.0 * 1.2 * d0 {
            problems.push(t("conn.warn.mi-out-row", &[("min", fs(2.0 * 1.2 * d0))]));
        }
        if width < max(ap.bf(), bp.bf()) - 1e-6 {
            problems.push(t0("conn.warn.mi-plate-narrow"));
        }
    }
    // web stiffeners: a pair in each member, square to it, stiffDist past the far end of its cut
    let stiffs_f = p("stiffs");
    if stiffs_f.is_finite() && stiffs_f != 0.0 {
        for (d, e, face, nn, tag, end, o) in
            [(a, ea, face_a, n, "a", conn.a_end.as_str(), oa), (b, eb, face_b, mul(n, -1.0), "b", conn.b_end.as_str(), ob)]
        {
            let pr = &d.profile;
            let far = max_of(corners(d).iter().map(|&[u, v]| {
                let q = add(add(d.frame.o, mul(d.frame.u, u)), mul(d.frame.v, v + d.voff));
                let k = dot(nn, sub(face, q)) / dot(nn, d.frame.x);
                dot(sub(add(q, mul(d.frame.x, k)), j), e)
            }));
            let at = far + p("stiffDist") + p("stiffT") / 2.0;
            let reach_far = dot(sub(add(o, mul(d.frame.x, if end == "start" { d.frame.len } else { 0.0 })), j), e);
            if at + p("stiffT") / 2.0 > reach_far - 1e-6 {
                problems.push(t0("conn.warn.mi-stiff-room"));
                continue;
            }
            let h_s = pr.d() - 2.0 * pr.tf();
            let w_s = (pr.bf() - pr.tw()) / 2.0;
            let c = add(j, mul(e, at));
            for &sg in &[1.0, -1.0] {
                let cc = add(c, mul(d.frame.u, sg * (pr.tw() / 2.0 + w_s / 2.0)));
                let st = sub(cc, mul(d.frame.v, h_s / 2.0));
                let en = add(cc, mul(d.frame.v, h_s / 2.0));
                let f0 = frame(st, en, 0.0);
                let rot = atan2(-dot(e, f0.u), dot(e, f0.v)) * 180.0 / PI;
                let key = format!("{}.s{}{}", conn.id, tag, if sg > 0.0 { "1" } else { "2" });
                out.plates.push(PlateDraft {
                    key: key.clone(),
                    role: t0("conn.role.mitre-stiffener"),
                    profile_name: format!("PL{}x{}", num1(p("stiffT")), num1(w_s)),
                    material: plate_grade.clone(),
                    start: st,
                    end: en,
                    rotation: rot,
                    attach_to: Some(d.m.id.clone()),
                    loose: false,
                    outline: None,
                });
                out.welds.push(Weld {
                    conn: Some(conn.id.clone()),
                    stair: None,
                    kind: "fillet",
                    size: min(p("weld"), p("stiffT")),
                    between: [d.m.id.clone(), key],
                    length: 2.0 * h_s + 4.0 * w_s,
                    r#where: t0("conn.weld.mitre-stiffener"),
                    all_round: false,
                });
            }
        }
    }
    out.problems = uniq(problems);
    out
}

#[cfg(test)]
mod cst_tests {
    use super::*;
    use crate::build::build;
    use crate::model::{Model, starter_state};
    use crate::profiles::get_profile_str;
    use serde_json::json;

    fn joint(col: &str, beam: &str, extra: Value) -> (Model, String, String) {
        let mut m = Model::new(starter_state("S"));
        let c = m
            .change("C", |tx| {
                tx.add_member(Some(&json!({ "type": "column", "profile": col, "start": [0, 0, 0], "end": [0, 0, 6000], "rotation": 0 })))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("column");
        let b = m
            .change("B", |tx| {
                tx.add_member(Some(&json!({ "type": "beam", "profile": beam, "start": [0, 0, 4000], "end": [6000, 0, 4000] })))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("beam");
        let mut params = serde_json::Map::new();
        if let Some(o) = extra.as_object() {
            for (k, v) in o {
                params.insert(k.clone(), v.clone());
            }
        }
        let j = m
            .change("EP", |tx| {
                tx.add_connection(Some(
                    &json!({ "type": "endplate", "beam": b.clone(), "end": "start", "column": c.clone(), "params": Value::Object(params) }),
                ))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("conn");
        (m, c, j)
    }
    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn column_flange_stiffeners() {
        let cp = get_profile_str("W12x50", &[]).expect("W12x50");
        let bp = get_profile_str("W16x26", &[]).expect("W16x26");
        let l = cp.d() - 2.0 * cp.tf();
        let full = stiff_full(&cp);
        let (m, c, j) = joint("W12x50", "W16x26", json!({}));
        let r = build(&m.state).expect("build");
        assert_eq!(r.parts.iter().filter(|p| p.id.starts_with(&format!("{j}.cs"))).count(), 0);
        let s = r.parts.iter().filter(|p| p.id.starts_with(&format!("{j}.cs"))).count();
        assert_eq!(s, 0);
        let _ = c;
        let (m, c, j) = joint("W12x50", "W16x26", json!({ "cstSides": 2, "cstT": 12, "cstWidth": 0, "cstClip": 20, "cstWeld": 6 }));
        let r = build(&m.state).expect("build");
        let sp: Vec<_> = r.parts.iter().filter(|p| p.id.starts_with(&format!("{j}.cs"))).collect();
        assert_eq!(sp.len(), 4);
        assert!(sp.iter().all(|p| p.attach_to.as_deref() == Some(c.as_str())));
        assert!(near(sp[0].length, l, 1e-6));
        assert!(near(sp[0].profile.b(), full, 1e-9));
        assert!(full <= (cp.bf() - cp.tw()) / 2.0 && (cp.bf() - cp.tw()) / 2.0 - full < 0.1);
        let mut zs: Vec<f64> = sp.iter().map(|p| p.start[2]).collect();
        zs.sort_by(|a, b| a.total_cmp(b));
        assert!(near(zs[0], 4000.0 - bp.d() + bp.tf() / 2.0, 1e-6));
        assert!(near(zs[3], 4000.0 - bp.tf() / 2.0, 1e-6));
        let o = sp[0].outline.clone().expect("outline");
        let area = crate::plate_shape::outline_area(&o);
        assert!(near(area, full * l - 2.0 * (20.0 * 20.0 / 2.0), 1e-6));
        assert!(near(sp[0].weight, area * 12.0 * 7850.0 * 1e-9, 1e-9));
        let w = r.welds.iter().find(|x| x.between[1] == format!("{j}.cs1")).cloned().expect("weld");
        assert!(near(w.length, 2.0 * (l - 40.0) + 4.0 * (full - 20.0), 1e-6));
        let marks = crate::marks::mark_parts(&r, 1.0, true);
        let uniq: std::collections::HashSet<Option<String>> = sp.iter().map(|p| marks.part_mark(&p.id).map(str::to_string)).collect();
        assert_eq!(uniq.len(), 1);
        let bom = crate::marks::bom_tables(&marks, &r.bolts);
        let cm = marks.part_mark(&c).unwrap_or("").to_string();
        assert!(bom.assemblies.iter().any(|a| a.get(1) == Some(&cm) && a.get(2).is_some_and(|s| s.matches("p1").count() == 4)));
        // one side: two plates
        let (m, _c, j) = joint("W12x50", "W16x26", json!({ "cstSides": 1 }));
        let r = build(&m.state).expect("build");
        assert_eq!(r.parts.iter().filter(|p| p.id.starts_with(&format!("{j}.cs"))).count(), 2);
        // a width and clip that do not fit are changed and listed; no clip keeps a rectangle
        let (m, _c, j) = joint("W12x50", "W16x26", json!({ "cstSides": 2, "cstWidth": 500, "cstClip": 200 }));
        let r = build(&m.state).expect("build");
        let sp: Vec<_> = r.parts.iter().filter(|p| p.id.starts_with(&format!("{j}.cs"))).collect();
        assert!(near(sp[0].profile.b(), full, 1e-6));
        let pr = r.problems.iter().filter(|p| p.r#ref.as_deref() == Some(j.as_str())).map(|p| p.text.clone()).collect::<Vec<_>>().join("|");
        assert!(pr.contains("changed to") && pr.to_lowercase().contains("width"), "{pr}");
        let c_max = max_stiff_clip(full, l);
        let area2 = crate::plate_shape::outline_area(&sp[0].outline.clone().unwrap_or(Value::Null));
        assert!(near(area2, full * l - 2.0 * (c_max * c_max / 2.0), 1e-6));
        let (m, _c, _j) = joint("W12x50", "W16x26", json!({ "cstSides": 1, "cstClip": 2 }));
        let r = build(&m.state).expect("build");
        assert!(r.problems.iter().any(|p| p.text.to_lowercase().contains("fillet")));
        let (m, _c, _j) = joint("W12x50", "W16x26", json!({ "cstSides": 1, "cstWidth": 60, "cstClip": 0 }));
        let r = build(&m.state).expect("build");
        let sp = r.parts.iter().find(|p| p.id.contains(".cs")).cloned().expect("stiff");
        assert!(near(sp.profile.b(), 60.0, 1e-9));
        assert!(sp.outline.is_none());
        // to a column web: refused with a note, nothing added
        let mut m = Model::new(starter_state("W"));
        let c = m
            .change("C", |tx| {
                tx.add_member(Some(
                    &json!({ "type": "column", "profile": "W12x50", "start": [0, 0, 0], "end": [0, 0, 6000], "rotation": 90 }),
                ))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("col");
        let b = m
            .change("B", |tx| {
                tx.add_member(Some(&json!({ "type": "beam", "profile": "W16x26", "start": [0, 0, 4000], "end": [6000, 0, 4000] })))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("beam");
        let j = m
            .change("EP", |tx| {
                tx.add_connection(Some(&json!({ "type": "endplate", "beam": b, "end": "start", "column": c, "params": { "cstSides": 2 } })))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("conn");
        let r = build(&m.state).expect("build");
        assert_eq!(r.parts.iter().filter(|p| p.id.starts_with(&format!("{j}.cs"))).count(), 0);
        assert!(r.problems.iter().any(|p| p.r#ref.as_deref() == Some(j.as_str()) && p.text.contains("flange only")));
    }

    #[test]
    fn mitre_finders_oracle() {
        // oracle: node on app/connections.js findMitres/freeMitres/similarMitres + MITRE_DEFAULTS + membersOf
        let m = |id: &str, profile: &str, start: [f64; 3], end: [f64; 3], ty: &str| {
            Mem::from_value(&crate::jv::JVal::from_value(
                &json!({ "id": id, "type": ty, "profile": profile, "start": start, "end": end, "rotation": 0, "position": "middle", "name": id, "cuts": [], "holes": [], "phase": 1 }),
            ))
        };
        let ms = vec![
            m("m1", "W12x50", [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], "beam"),
            m("m2", "W12x50", [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0], "beam"),
            m("m3", "HSS4x4x1/4", [4000.0, 0.0, 0.0], [4000.0, -3000.0, 0.0], "beam"),
            m("m4", "W12x50", [4000.0, 0.0, 0.0], [4000.0, 0.0, 3000.0], "beam"),
            m("m5", "W14x22", [0.0, 4000.0, 0.0], [0.0, 0.0, 0.0], "beam"),
            m("m6", "W12x50", [4000.0, 0.0, 0.0], [3000.0, 0.0, 0.0], "beam"),
            m("m7", "PL10x100", [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], "plate"),
            m("m8", "W12x50", [10000.0, 0.0, 0.0], [8000.0, 0.0, 0.0], "beam"),
            m("m9", "W12x50", [8000.0, 0.0, 0.0], [8000.0, 3000.0, 0.0], "beam"),
            m("m10", "W14x22", [8000.0, 3000.0, 0.0], [8000.0, 6000.0, 0.0], "beam"),
        ];
        let cs = vec![
            Conn::from_json(&json!({ "id": "c1", "type": "mitre", "a": "m1", "aEnd": "end", "b": "m2", "bEnd": "start" })),
            Conn::from_json(&json!({ "id": "c2", "type": "mitre", "a": "m8", "aEnd": "end", "b": "m10", "bEnd": "end" })),
        ];
        let fmt = |js: &[MitreJoint]| -> Value {
            Value::Array(js.iter().map(|j| json!([j.a, j.a_end, j.b, j.b_end, (j.angle * 1e9).round() / 1e9])).collect())
        };
        assert_eq!(
            fmt(&find_mitres(&ms, &[], None)),
            json!([
                ["m1", "end", "m2", "start", 90.0],
                ["m1", "end", "m4", "start", 90.0],
                ["m1", "start", "m5", "end", 90.0],
                ["m1", "end", "m6", "start", 0.0],
                ["m2", "start", "m4", "start", 90.0],
                ["m2", "start", "m6", "start", 90.0],
                ["m4", "start", "m6", "start", 90.0],
                ["m8", "end", "m9", "start", 90.0]
            ])
        );
        let ids = vec!["m8".to_string(), "m9".to_string()];
        assert_eq!(fmt(&find_mitres(&ms, &[], Some(&ids))), json!([["m8", "end", "m9", "start", 90.0]]));
        assert_eq!(
            fmt(&free_mitres(&ms, &[], &cs, None)),
            json!([["m1", "start", "m5", "end", 90.0], ["m4", "start", "m6", "start", 90.0]])
        );
        assert_eq!(fmt(&free_mitres(&ms, &[], &cs, Some(&ids))), Value::Array(vec![]));
        assert_eq!(fmt(&similar_mitres(&ms, &[], &cs, &cs[0])), json!([["m4", "start", "m6", "start", 90.0]]));
        assert_eq!(fmt(&similar_mitres(&ms, &[], &cs, &cs[1])), Value::Array(vec![]));
        assert_eq!(
            defaults_of("mitre").unwrap_or(Value::Null),
            json!({ "mGap": 0, "plates": 1, "tp": 20, "mWidth": 0, "extOuter": 0, "extInner": 0, "boltD": 20, "hole": 22, "grade": "A325", "rows": 4, "mPitch": 0, "mGauge": 0, "outRow": 0, "allowance": 30, "weld": 8, "stiffs": 0, "stiffT": 10, "stiffDist": 50, "plateGrade": "A36" })
        );
        assert!(defaults_ref("mitre").is_some());
        let c = Conn::from_json(&json!({ "id": "cm", "type": "mitre", "a": "m1", "aEnd": "end", "b": "m2", "bEnd": "start" }));
        assert_eq!(c.members_of(), vec![Some("m1"), Some("m2")]);
        assert_eq!(c.b_end, "start");
        let mvj = json!({ "type": "mitre", "a": "m1", "b": "m2" });
        let mv = crate::state::members_of_v(&mvj);
        assert_eq!(mv.iter().map(|x| x.and_then(|v| v.as_str())).collect::<Vec<_>>(), vec![Some("m1"), Some("m2")]);
    }
}
