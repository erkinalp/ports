//! autopilot.js — connection autopilot (0.8 round 2, EG.73). No DOM: `bin/test-detailcraft.mjs` and
//! `tests/bin/test-autopilot.mjs` run it in Node.
//!
//! - `propose(state, opts)` → proposal: every joint that has no connection yet, with the connection to put there and why
//! - `apply(tx, proposal)` → ids: adds them in the open change (one undo step for the whole lot)
//! - `autopilotProblems(proposal)` → [problem]: the joints it left for the person, in the shared Problems shape
//!
//! `opts = { moment: [beam ids]` beams whose ends are moment connections (end plates); everything else is a simple shear
//! connection, `reactionKN: { beamId: kN } | number` the end shear of each beam when known, `uniformKNm: number` or a
//! uniform load on every beam (kN per metre: end shear = w·L/2, statics), `mitres: true` also puts mitres where two
//! members meet end to end at an angle (off: a mitre is the person's choice), `grade: 'A325' | 'A490'`,
//! `code: 'en'` }`.
//!
//! What it is: the starting values a detailer would pick, from the shapes and (when given) the end shear — not a
//! connection design. DetailCraft checks no connection strength (connections.js header), and neither does this. Where
//! an end shear is given the bolt count comes from the bolt's single-shear design strength φ·Fnv·Ab (AISC 360-16 J3.6,
//! Table J3.2: φ = 0.75; Fnv = 372 MPa for A325-N and 457 MPa for A490-N, threads in the shear plane); that count is
//! checked only against how many bolts FIT. Bearing, block shear, plate and weld strength, and the column's side, are
//! the engineer's. The proposal says so on every line.
//!
//! 0.13 FX.745: with `code: 'en'` the bolt count comes from EN 1993-1-8 Table 3.4 (JRC Table 2.4): the smaller of the
//! bolt's single shear and the bearing on the web (shear tab) or plate (end plate), class `opts.boltClass` (default
//! 8.8), steel `opts.steel` (default S355); the connections get `boltClass`, `grade` and `plateGrade` as EN values, so
//! Check to EN 1993-1-8 reads them. No code named in `opts` = the project's: a project that designs to EN (Analysis ›
//! Design checks) gets EN bolt counts and EN grades.
//!
//! Two quirks of the reference are kept: the sections of a beam's connection are looked up in `state.customProfiles`
//! (the field the reference reads there; `state.profiles` is what `findMitres` reads), and a beam marked moment that
//! meets a column's web or a skew still gets a note (`moment-face`) and the simple shear tab the else branch sizes.
//!
//! Expected values in the tests are a Node run of the reference (`tests/data/autopilot_oracle.json`; autopilot.js +
//! its imports at detailcraft-v0.16.0, with the reference `Model` for the apply/undo cases). The
//! `connection_autopilot` assistant tool (`agents.js`) calls [`propose`] and [`apply`] from `agents::AgentApp::run`.
//! Open: the Autopilot tab (`autopilot-ui.js`, a deferred UI slice).

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::collapsible_if, clippy::too_many_lines, clippy::similar_names)]

use crate::connections::{defaults_of, dg1_row, find_joints, free_brace_ends, free_mitres, free_splices};
use crate::frame_design::{clean_design, grades};
use crate::frame_joint_en::{bolt_bearing, bolt_class, bolt_shear, bolt_stress_area, clean_joint_na};
use crate::geom::dist;
use crate::js::{arr, max, min, round, to_js_string, to_number, truthy};
use crate::profiles::get_profile_str;
use crate::state::Mem;
use crate::store::State;
use serde_json::{Map, Value, json};
use std::f64::consts::PI;

/// MPa, threads in the shear plane (AISC 360-16 Table J3.2): A325-N.
const FNV_A325: f64 = 372.0;
/// MPa, threads in the shear plane (AISC 360-16 Table J3.2): A490-N.
const FNV_A490: f64 = 457.0;
/// The resistance factor for bolts in shear (AISC 360-16 J3.6).
const PHI: f64 = 0.75;

/// `up(v, step) = Math.ceil(v / step - 1e-9) * step`.
fn up(v: f64, step: f64) -> f64 {
    (v / step - 1e-9).ceil() * step
}

/// A number as JSON (whole values written as integers as `JSON.stringify` does; non-finite as null).
fn njson(x: f64) -> Value {
    if !x.is_finite() {
        Value::Null
    } else if x.fract() == 0.0 && x.abs() < 9.0e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

/// `${v}` of a property (absent = undefined).
fn jsp(v: Option<&Value>) -> String {
    v.map_or_else(|| "undefined".to_string(), to_js_string)
}

/// `v || fallback`, keeping the raw truthy value.
fn or_val(v: Option<&Value>, fallback: Value) -> Value {
    match v {
        Some(x) if truthy(Some(x)) => x.clone(),
        _ => fallback,
    }
}

/// `opts.code === 'en'`.
fn code_is_en(opts: Option<&Value>) -> bool {
    opts.and_then(|o| o.get("code")).and_then(Value::as_str) == Some("en")
}

/// SameValueZero for the values a `Set` of option ids holds (objects compare by reference: never equal here).
fn same_value_zero(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
            (x.is_nan() && y.is_nan()) || x == y
        }
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Null, Value::Null) => true,
        _ => false,
    }
}

/// `[...new Set(v || [])]` for the moment-beam list (an iterable: an array, or a string's characters).
fn set_of(v: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut push = |x: Value| {
        if !out.iter().any(|y| same_value_zero(y, &x)) {
            out.push(x);
        }
    };
    match v {
        Some(Value::Array(a)) => {
            for x in a {
                push(x.clone());
            }
        }
        Some(Value::String(s)) => {
            for c in s.chars() {
                push(Value::String(c.to_string()));
            }
        }
        _ => {}
    }
    out
}

/// `set.has(s)` for the string ids the joints carry.
fn in_set(set: &[Value], s: &str) -> bool {
    set.iter().any(|v| matches!(v, Value::String(x) if x == s))
}

/// `v[key]` for the plain values a reaction map can be (an object's own property, an array index, a string's
/// characters; anything else has none).
fn js_index(v: &Value, key: &str) -> Option<Value> {
    match v {
        Value::Object(m) => m.get(key).cloned(),
        Value::Array(a) => {
            if key.is_empty() || (key.len() > 1 && key.starts_with('0')) {
                return None;
            }
            let n: usize = key.parse().ok()?;
            if n.to_string() == key { a.get(n).cloned() } else { None }
        }
        Value::String(s) => {
            if key.is_empty() || (key.len() > 1 && key.starts_with('0')) {
                return None;
            }
            let n: usize = key.parse().ok()?;
            if n.to_string() == key { s.chars().nth(n).map(|c| Value::String(c.to_string())) } else { None }
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// the bolt counts

/// One bolt's single-shear design strength in kN (AISC 360-16 J3.6): φ·Fnv·Ab/1000, threads in the shear plane.
/// `grade` is the option's grade; anything but `A490` falls back to A325 as `FNV[grade] || FNV.A325` does.
pub fn bolt_shear_kn(bolt_d: f64, grade: &str) -> f64 {
    let fnv = match grade {
        "A490" => FNV_A490,
        _ => FNV_A325,
    };
    PHI * fnv * (PI * bolt_d * bolt_d / 4.0) / 1000.0
}

/// EN 1993-1-8: one bolt's resistance in kN, the smaller of single shear (Table 3.4) and bearing on a part of
/// thickness `t` and steel `steel` with end distance `edge` and pitch `pitch`.
///
/// `o` is the options object `{ cls = '8.8', t = 0, steel = 'S355', edge = 38, pitch = 75, hole = null }` (absent
/// options keep the defaults; an explicit `null` is the JS's `null`, not the default).
pub fn bolt_en_kn(bolt_d: f64, o: Option<&Value>) -> Option<f64> {
    let o = o.filter(|v| v.is_object());
    let get = |k: &str| o.and_then(|x| x.get(k));
    let cls_val = get("cls").cloned().unwrap_or_else(|| json!("8.8"));
    let cls_name = if truthy(Some(&cls_val)) { to_js_string(&cls_val) } else { String::new() };
    let c = bolt_class(&cls_name)?;
    let a_s = bolt_stress_area(bolt_d)?;
    let na = clean_joint_na(Some(&json!({})));
    let shear = bolt_shear(&c, a_s, 1.0, None, false, &na).get("FvRd").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let steel_key = match get("steel") {
        Some(v) => to_js_string(v),
        None => "S355".to_string(),
    };
    let gr = grades();
    let en = gr.get("en");
    let fu = en
        .and_then(|e| e.get(&steel_key))
        .or_else(|| en.and_then(|e| e.get("S355")))
        .and_then(|g| g.get("fu"))
        .and_then(Value::as_f64)
        .unwrap_or(f64::NAN);
    let t_n = get("t").map_or(0.0, to_number);
    let bearing = if t_n > 0.0 {
        // `edge` and `pitch`: absent keeps the default, null is passed as null (boltBearing skips it), anything else is
        // the number its arithmetic coerces it to.
        let opt_num = |k: &str, d: f64| -> Value {
            match get(k) {
                None => njson(d),
                Some(Value::Null) => Value::Null,
                Some(v) => njson(to_number(v)),
            }
        };
        let d0 = match get("hole") {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => njson(bolt_d + 2.0),
        };
        let fub = c.get("fub").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let bo = json!({
            "d": njson(bolt_d), "d0": d0, "t": njson(t_n), "fu": njson(fu), "fub": njson(fub),
            "e1": opt_num("edge", 38.0), "p1": opt_num("pitch", 75.0), "conservative": true
        });
        bolt_bearing(&bo, &na).get("FbRd").and_then(Value::as_f64).unwrap_or(f64::NAN)
    } else {
        f64::INFINITY
    };
    Some(min(shear, bearing) / 1000.0)
}

/// Bolt diameter by the beam's depth: 16 to 250 mm, 20 to 450, 22 to 700, then 24.
pub fn bolt_for(depth: f64) -> f64 {
    if depth <= 250.0 {
        16.0
    } else if depth <= 450.0 {
        20.0
    } else if depth <= 700.0 {
        22.0
    } else {
        24.0
    }
}

/// `holeFor(d)`: the hole 2 mm over the bolt, 3 mm over from M24.
fn hole_for(d: f64) -> f64 {
    d + if d >= 24.0 { 3.0 } else { 2.0 }
}

// ---------------------------------------------------------------------------------------------------------------
// the sizes

/// The beam-end options `boltEnKN` takes: class and steel from the options (`||` defaults), the rest given.
fn per_bolt_kn(bolt_d: f64, opts: Option<&Value>, t: f64, edge: f64, pitch: f64, hole: f64) -> Option<f64> {
    if code_is_en(opts) {
        let o = json!({
            "cls": or_val(opts.and_then(|o| o.get("boltClass")), json!("8.8")),
            "steel": or_val(opts.and_then(|o| o.get("steel")), json!("S355")),
            "t": njson(t), "edge": njson(edge), "pitch": njson(pitch), "hole": njson(hole)
        });
        bolt_en_kn(bolt_d, Some(&o))
    } else {
        let g = or_val(opts.and_then(|o| o.get("grade")), json!("A325"));
        Some(bolt_shear_kn(bolt_d, &to_js_string(&g)))
    }
}

/// `enParams(opts)`: params that turn a connection into an EN one (inserted in the reference's key order: `boltClass`
/// is new and appended, `grade` and `plateGrade` update the defaults in their places).
fn apply_en_params(m: &mut Map<String, Value>, opts: Option<&Value>) {
    let bc = or_val(opts.and_then(|o| o.get("boltClass")), json!("8.8"));
    let pl = or_val(opts.and_then(|o| o.get("steel")), json!("S355"));
    m.insert("boltClass".into(), bc.clone());
    m.insert("grade".into(), bc);
    m.insert("plateGrade".into(), pl);
}

/// The section numbers `sec(m, custom)` takes from a profile (`p.d ?? p.depth`, `p.bf ?? p.width`, `p.tw ?? 8`,
/// `p.tf ?? 12`, `p.r ?? 0`).
#[derive(Clone, Copy, Debug)]
struct Sec {
    d: f64,
    bf: f64,
    tw: f64,
    tf: f64,
    r: f64,
    depth: f64,
    width: f64,
}
fn sec(m: &Mem, custom: &[Value]) -> Option<Sec> {
    let p = get_profile_str(&m.profile, custom)?;
    Some(Sec {
        d: p.s.d.unwrap_or(p.depth),
        bf: p.s.bf.unwrap_or(p.width),
        tw: p.s.tw.unwrap_or(8.0),
        tf: p.s.tf.unwrap_or(12.0),
        r: p.s.r.unwrap_or(0.0),
        depth: p.depth,
        width: p.width,
    })
}

/// The end shear of a beam (kN) from the options, or None when none is known (`reactionOf(beam, opts)`).
fn reaction_of(beam: &Mem, opts: &Value) -> Option<f64> {
    let r = opts.get("reactionKN");
    if let Some(Value::Number(n)) = r {
        if let Some(x) = n.as_f64() {
            if x > 0.0 {
                return Some(x);
            }
        }
    }
    if let Some(rv) = r.filter(|v| truthy(Some(v))) {
        if let Some(x) = js_index(rv, &beam.id) {
            let n = to_number(&x);
            if n > 0.0 {
                return Some(n);
            }
        }
    }
    let u = crate::js::num(opts.get("uniformKNm"));
    if u > 0.0 {
        return Some(u * dist(beam.start, beam.end) / 1000.0 / 2.0);
    }
    None
}

/// The result of sizing one beam end (`sizeShearTab` / `sizeEndPlate`).
struct Size {
    fits: bool,
    need: f64,
    max_rows: f64,
    r: Option<f64>,
    per: Option<f64>,
    params: Value,
}
impl Size {
    /// The reference's return object, keys in order: fits, need, maxRows, R, per, params.
    fn value(&self) -> Value {
        json!({
            "fits": self.fits, "need": njson(self.need), "maxRows": njson(self.max_rows),
            "R": self.r.map_or(Value::Null, njson), "per": self.per.map_or(Value::Null, njson),
            "params": self.params
        })
    }
}

/// A shear tab for a beam end: bolts in one column, as many as the end shear needs and the web depth takes.
fn size_shear_tab_inner(beam: &Mem, opts: Option<&Value>, custom: &[Value]) -> Option<Size> {
    let o = opts.unwrap_or(&Value::Null);
    let s = sec(beam, custom)?;
    let bolt_d = bolt_for(s.d);
    let edge = if bolt_d >= 22.0 { 45.0 } else { 38.0 };
    let pitch = 75.0;
    let clear = s.d - 2.0 * (s.tf + s.r); // the straight part of the web
    let max_rows = max(1.0, ((clear - 2.0 * edge) / pitch).floor() + 1.0);
    let r = reaction_of(beam, o);
    let per = per_bolt_kn(bolt_d, opts, s.tw, edge, pitch, hole_for(bolt_d));
    let need = match r {
        None => max(2.0, min(max_rows, round((clear - 2.0 * edge) / 150.0) + 1.0)),
        Some(rv) => max(2.0, (rv / per.unwrap_or(0.0)).ceil()),
    };
    let fits = need <= max_rows;
    let rows = min(need, max_rows);
    let tp = max(8.0, min(16.0, 2.0 * round(bolt_d / 4.0)));
    let mut params = defaults_of("sheartab").unwrap_or_else(|| json!({}));
    if let Some(m) = params.as_object_mut() {
        m.insert("boltD".into(), njson(bolt_d));
        m.insert("hole".into(), njson(hole_for(bolt_d)));
        m.insert("edge".into(), njson(edge));
        m.insert("pitch".into(), njson(pitch));
        m.insert("rows".into(), njson(rows));
        m.insert("tp".into(), njson(tp));
        m.insert("grade".into(), or_val(o.get("grade"), json!("A325")));
        if code_is_en(opts) {
            apply_en_params(m, opts);
        }
    }
    Some(Size { fits, need, max_rows, r, per, params })
}

/// An end plate: as wide as the beam's flange (rounded up to 10); rows of two bolts, four rows at least, more when
/// the end shear needs them and the depth takes them.
fn size_end_plate_inner(beam: &Mem, opts: Option<&Value>, custom: &[Value]) -> Option<Size> {
    let o = opts.unwrap_or(&Value::Null);
    let s = sec(beam, custom)?;
    let bolt_d = bolt_for(s.d);
    let pitch = 75.0;
    let r = reaction_of(beam, o);
    let tpl = max(16.0, up(bolt_d, 2.0));
    let per = per_bolt_kn(bolt_d, opts, tpl, 40.0, pitch, hole_for(bolt_d));
    let max_rows = max(2.0, ((s.d - 2.0 * 40.0) / pitch).floor() + 1.0);
    // two bolts a row
    let wanted = max(
        4.0,
        match r {
            None => 4.0,
            Some(rv) => 2.0 * (rv / per.unwrap_or(0.0) / 4.0).ceil(),
        },
    );
    let even = max_rows - (max_rows % 2.0);
    let rows = min(even, wanted);
    let mut params = defaults_of("endplate").unwrap_or_else(|| json!({}));
    if let Some(m) = params.as_object_mut() {
        m.insert("boltD".into(), njson(bolt_d));
        m.insert("hole".into(), njson(hole_for(bolt_d)));
        m.insert("pitch".into(), njson(pitch));
        m.insert("rows".into(), njson(max(2.0, rows)));
        m.insert("tp".into(), njson(max(16.0, up(bolt_d, 2.0))));
        m.insert("width".into(), njson(max(150.0, up(s.bf, 10.0))));
        m.insert("gauge".into(), njson(max(90.0, round((s.bf * 0.55) / 5.0) * 5.0)));
        m.insert("grade".into(), or_val(o.get("grade"), json!("A325")));
        if code_is_en(opts) {
            apply_en_params(m, opts);
        }
    }
    Some(Size { fits: wanted <= even, need: wanted, max_rows, r, per, params })
}

/// A shear tab for a beam end, as JSON (`{ fits, need, maxRows, R, per, params }`), or null when the profile is
/// unknown.
pub fn size_shear_tab(beam: &Mem, opts: Option<&Value>, custom: &[Value]) -> Option<Value> {
    size_shear_tab_inner(beam, opts, custom).map(|s| s.value())
}

/// An end plate for a beam end, as JSON, or null when the profile is unknown.
pub fn size_end_plate(beam: &Mem, opts: Option<&Value>, custom: &[Value]) -> Option<Value> {
    size_end_plate_inner(beam, opts, custom).map(|s| s.value())
}

/// A base plate: the column's footprint plus 150 mm each way (rounded up to 25, at least 300), rods inside it.
pub fn size_base_plate(col: &Mem, custom: &[Value]) -> Option<Value> {
    let s = sec(col, custom)?;
    let length = max(300.0, up(s.depth + 150.0, 25.0));
    let width = max(300.0, up(s.width + 150.0, 25.0));
    let rod_d = if s.depth >= 400.0 { 24.0 } else { 20.0 };
    let row = dg1_row(rod_d);
    let tp = if s.depth >= 400.0 { 32.0 } else { 25.0 };
    let hole = match row {
        Some(r) => round(r.hole),
        None => 33.0, // BASEPLATE_DEFAULTS.hole
    };
    let mut params = defaults_of("baseplate").unwrap_or_else(|| json!({}));
    if let Some(m) = params.as_object_mut() {
        m.insert("tp".into(), njson(tp));
        m.insert("length".into(), njson(length));
        m.insert("width".into(), njson(width));
        m.insert("rodD".into(), njson(rod_d));
        m.insert("hole".into(), njson(hole));
        m.insert("sx".into(), njson(length - 100.0));
        m.insert("sy".into(), njson(width - 100.0));
    }
    Some(params)
}

/// Columns that stand on the ground side: no other column ends where this one starts.
///
/// The reference narrows the candidates with a 2 mm point grid; the grid only narrows the pairs that the exact test
/// below then rejects or keeps, so the same exact test over the vertical columns in order is the same result.
pub fn base_columns(state: &State) -> Vec<Mem> {
    let cols: Vec<Mem> = crate::state::members(state)
        .into_iter()
        .filter(|m| m.kind.as_str() == "column" && (m.start[0] - m.end[0]).abs() < 1.0 && (m.start[1] - m.end[1]).abs() < 1.0)
        .collect();
    let mut out = Vec::new();
    for (i, c) in cols.iter().enumerate() {
        let low = if c.start[2] <= c.end[2] { c.start } else { c.end };
        let carried = cols.iter().enumerate().any(|(j, o)| {
            j != i
                && (o.start[0] - low[0]).abs() < 1.0
                && (o.start[1] - low[1]).abs() < 1.0
                && max(o.start[2], o.end[2]) >= low[2] - 1.0
                && min(o.start[2], o.end[2]) < low[2] - 1.0
        });
        if !carried {
            out.push(c.clone());
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// propose / apply / problems

/// One joint left for the person: `{ about: [{ kind: 'member', id }], code, vars }`.
fn note(left: &mut Vec<Value>, about: &str, code: &str, vars: Value) {
    left.push(json!({
        "about": [ { "kind": "member", "id": about } ],
        "code": code,
        "vars": vars
    }));
}

/// The defaults of a connection kind with `enParams(opts)` merged over them (`{ ...KIND_DEFAULTS, ...enParams(opts) }`).
fn defaults_with_en(kind: &str, opts: Option<&Value>) -> Value {
    let mut p = defaults_of(kind).unwrap_or_else(|| json!({}));
    if code_is_en(opts) {
        if let Some(m) = p.as_object_mut() {
            apply_en_params(m, opts);
        }
    }
    p
}

/// `propose(state, opts)` → the proposal `{ items, left, counts, opts }`.
///
/// Every joint with no connection yet: beam ends at columns (a shear tab, or an end plate for a moment beam on a
/// column flange; too much shear for the web on a flange face upgrades to an end plate), base plates under columns that
/// stand on the ground, free splices, free brace ends, and mitres when asked and not on an end this proposal connects.
pub fn propose(state: &State, opts_in: Option<&Value>) -> Value {
    // No code named = the project's: a project that designs to EN gets EN bolt counts and EN grades.
    let mut om: Map<String, Value> = match opts_in {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    if !truthy(om.get("code")) {
        let design = state.get("analysis").and_then(|a| a.get("design"));
        let en = clean_design(design).get("code").and_then(Value::as_str) == Some("en");
        om.insert("code".into(), json!(if en { "en" } else { "aisc" }));
    }
    let opts = Value::Object(om);
    let custom: Vec<Value> = arr(state.get("customProfiles")).to_vec();
    let profiles: Vec<Value> = arr(state.get("profiles")).to_vec();
    let ms = crate::state::members(state);
    let cs = crate::state::conns(state);
    // `new Map(state.members.map(m => [m.id, m]))`: a later member with the same id wins
    let by_id = |id: &str| ms.iter().rev().find(|m| m.id == id);
    let moment = set_of(opts.get("moment"));
    let mut items: Vec<Value> = Vec::new();
    let mut left: Vec<Value> = Vec::new();
    let taken: Vec<String> =
        cs.iter().filter(|c| c.is_beam_end()).map(|c| format!("{}:{}", c.beam.as_deref().unwrap_or("undefined"), c.end)).collect();
    for j in find_joints(&ms) {
        if taken.iter().any(|t| *t == format!("{}:{}", j.beam, j.end)) {
            continue;
        }
        let Some(beam) = by_id(&j.beam) else { continue };
        let wants_moment = in_set(&moment, &j.beam);
        if wants_moment && j.face != "flange" {
            note(&mut left, &j.beam, "moment-face", json!({ "face": j.face }));
        }
        let is_plate = wants_moment && j.face == "flange";
        let ty = if is_plate { "endplate" } else { "sheartab" };
        let size =
            if is_plate { size_end_plate_inner(beam, Some(&opts), &custom) } else { size_shear_tab_inner(beam, Some(&opts), &custom) };
        let Some(size) = size else {
            note(&mut left, &j.beam, "no-profile", json!({}));
            continue;
        };
        if !size.fits {
            if ty == "sheartab" && j.face == "flange" {
                // too much shear for the web depth: the end plate takes more bolts
                if let Some(alt) = size_end_plate_inner(beam, Some(&opts), &custom) {
                    if alt.fits {
                        let vars = json!({
                            "rows": alt.params.get("rows").cloned().unwrap_or(Value::Null),
                            "kn": njson(round(size.r.unwrap_or(0.0))),
                            "need": njson(size.need),
                            "max": njson(size.max_rows)
                        });
                        items.push(json!({
                            "conn": { "type": "endplate", "beam": j.beam.clone(), "end": j.end, "column": j.column.clone(), "params": alt.params },
                            "about": j.beam, "rule": "upgrade", "vars": vars
                        }));
                        continue;
                    }
                }
            }
            let vars = json!({
                "kn": njson(round(size.r.unwrap_or(0.0))),
                "need": njson(size.need),
                "max": njson(size.max_rows),
                "type": ty
            });
            note(&mut left, &j.beam, "no-fit", vars);
            continue;
        }
        let rows = size.params.get("rows").cloned().unwrap_or(Value::Null);
        let bolt_d = size.params.get("boltD").cloned().unwrap_or(Value::Null);
        let kn = match size.r {
            None => json!(0),
            Some(x) => njson(round(x)),
        };
        let per = njson(round(size.per.unwrap_or(0.0) * 10.0) / 10.0);
        let rule = if size.r.is_none() { format!("{ty}-geom") } else { format!("{ty}-shear") };
        let vars = json!({ "rows": rows, "boltD": bolt_d, "kn": kn, "per": per });
        items.push(json!({
            "conn": { "type": ty, "beam": j.beam.clone(), "end": j.end, "column": j.column.clone(), "params": size.params },
            "about": j.beam, "rule": rule, "vars": vars
        }));
    }
    let based: Vec<Option<String>> = cs.iter().filter(|c| c.kind == "baseplate").map(|c| c.column.clone()).collect();
    for c in base_columns(state) {
        if based.iter().any(|x| x.as_deref() == Some(c.id.as_str())) {
            continue;
        }
        let mut params_opt = size_base_plate(&c, &custom);
        if code_is_en(Some(&opts)) {
            if let Some(m) = params_opt.as_mut().and_then(Value::as_object_mut) {
                apply_en_params(m, Some(&opts));
                m.insert("concrete".into(), json!("C25/30"));
            }
        }
        let Some(params) = params_opt else {
            note(&mut left, &c.id, "no-profile", json!({}));
            continue;
        };
        let vars = json!({
            "length": params.get("length").cloned().unwrap_or(Value::Null),
            "width": params.get("width").cloned().unwrap_or(Value::Null),
            "tp": params.get("tp").cloned().unwrap_or(Value::Null),
            "rodD": params.get("rodD").cloned().unwrap_or(Value::Null)
        });
        items.push(json!({
            "conn": { "type": "baseplate", "column": c.id.clone(), "params": params },
            "about": c.id, "rule": "baseplate", "vars": vars
        }));
    }
    for j in free_splices(&ms, &cs, None) {
        items.push(json!({
            "conn": { "type": "splice", "a": j.a.clone(), "aEnd": j.a_end, "b": j.b.clone(),
                      "params": defaults_of("splice").unwrap_or(Value::Null) },
            "about": j.a, "rule": "splice", "vars": {}
        }));
    }
    for j in free_brace_ends(&ms, &cs, None) {
        let params = defaults_with_en("gusset", Some(&opts));
        items.push(json!({
            "conn": { "type": "gusset", "brace": j.brace.clone(), "end": j.end, "support": j.support.clone(), "params": params },
            "about": j.brace, "rule": "gusset", "vars": {}
        }));
    }
    if truthy(opts.get("mitres")) {
        // a mitre is a design choice (a knee, a ridge): only when asked for, and never on an end that already has its
        // connection in this proposal
        let used: Vec<String> = items
            .iter()
            .filter_map(|i| {
                let conn = i.get("conn")?;
                let b = conn.get("beam")?;
                if !truthy(Some(b)) {
                    return None;
                }
                Some(format!("{}:{}", to_js_string(b), jsp(conn.get("end"))))
            })
            .collect();
        for j in free_mitres(&ms, &profiles, &cs, None) {
            if used.iter().any(|u| *u == format!("{}:{}", j.a, j.a_end)) || used.iter().any(|u| *u == format!("{}:{}", j.b, j.b_end)) {
                continue;
            }
            items.push(json!({
                "conn": { "type": "mitre", "a": j.a.clone(), "aEnd": j.a_end, "b": j.b.clone(), "bEnd": j.b_end,
                          "params": defaults_of("mitre").unwrap_or(Value::Null) },
                "about": j.a, "rule": "mitre", "vars": {}
            }));
        }
    }
    let mut counts: Vec<(String, usize)> = Vec::new();
    for i in &items {
        let ty = i.get("conn").and_then(|c| c.get("type")).map(|v| to_js_string(v)).unwrap_or_default();
        if let Some(e) = counts.iter_mut().find(|(k, _)| *k == ty) {
            e.1 += 1;
        } else {
            counts.push((ty, 1));
        }
    }
    let mut counts_val = Map::new();
    for (k, v) in counts {
        counts_val.insert(k, json!(v));
    }
    let with_shear = items.iter().any(|i| {
        let rule = i.get("rule").and_then(Value::as_str).unwrap_or("");
        rule.ends_with("-shear") || rule == "upgrade"
    });
    let mut po = Map::new();
    po.insert("grade".into(), or_val(opts.get("grade"), json!("A325")));
    if code_is_en(Some(&opts)) {
        po.insert("code".into(), json!("en"));
    }
    po.insert("moment".into(), Value::Array(moment));
    po.insert("uniformKNm".into(), or_val(opts.get("uniformKNm"), json!(0)));
    po.insert("withShear".into(), Value::Bool(with_shear));
    json!({
        "items": items,
        "left": left,
        "counts": Value::Object(counts_val),
        "opts": Value::Object(po)
    })
}

/// Adds the proposal in the open change; returns the new connection ids (`proposal.items.map(i => tx.addConnection(i.conn))`).
pub fn apply(tx: &mut crate::model::Tx, proposal: &Value) -> crate::js::Res<Vec<Value>> {
    let items = arr(proposal.get("items"));
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(tx.add_connection(i.get("conn"))?);
    }
    Ok(out)
}

/// The joints left for the person, as Problems (notes: nothing is wrong yet, a joint is waiting).
///
/// `label_of` maps a member id to its part mark (the default is the id itself, as `labelOf = (id) => id`), and `t`
/// speaks a key with its vars (absent: the English fallback text the reference carries).
pub fn autopilot_problems(
    proposal: &Value,
    label_of: Option<&dyn Fn(&Value) -> Value>,
    t: Option<&dyn Fn(&str, Option<&Value>) -> String>,
) -> Vec<Value> {
    let source = json!({ "kind": "engine", "name": "detailcraft.autopilot" });
    let left = arr(proposal.get("left"));
    let mut out = Vec::with_capacity(left.len());
    for (i, l) in left.iter().enumerate() {
        let about_in = arr(l.get("about"));
        let first = about_in.first();
        let id_val = first.and_then(|a| a.get("id")).cloned().unwrap_or(Value::Null);
        let mark = match label_of {
            Some(f) => f(&id_val),
            None => id_val,
        };
        let mut vars = Map::new();
        vars.insert("mark".into(), mark);
        if let Some(Value::Object(lv)) = l.get("vars") {
            for (k, v) in lv {
                vars.insert(k.clone(), v.clone());
            }
        }
        let vars_v = Value::Object(vars);
        let lcode = l.get("code").and_then(Value::as_str).unwrap_or("");
        let key = format!("auto.prob.{lcode}");
        let code = format!("auto.{lcode}");
        let id = format!("auto:{lcode}:{}:{i}", jsp(first.and_then(|a| a.get("id"))));
        let msg = json!({ "key": key, "vars": vars_v });
        let label = vars_v.get("mark").cloned().unwrap_or(Value::Null);
        let about: Vec<Value> = about_in
            .iter()
            .map(|a| {
                let mut m = Map::new();
                if let Some(o) = a.as_object() {
                    for (k, v) in o {
                        m.insert(k.clone(), v.clone());
                    }
                }
                m.insert("label".into(), label.clone());
                Value::Object(m)
            })
            .collect();
        let mark_s = jsp(vars_v.get("mark"));
        let fallback = match lcode {
            "no-fit" => format!(
                "{mark_s}: {} kN needs {} bolts; {} fit in the web.",
                jsp(vars_v.get("kn")),
                jsp(vars_v.get("need")),
                jsp(vars_v.get("max"))
            ),
            "moment-face" => {
                format!("{mark_s} is marked moment but meets the column's {}: no end plate fits.", jsp(vars_v.get("face")))
            }
            _ => format!("{mark_s}: no section to size a connection from."),
        };
        let text = match t {
            Some(f) => f(&key, Some(&vars_v)),
            None => fallback,
        };
        out.push(json!({
            "id": id, "code": code, "severity": "note", "msg": msg, "about": about, "source": source, "text": text
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use crate::state::Mem;
    use serde_json::Value;

    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/data/autopilot_oracle.json")).unwrap_or(Value::Null)
    }
    /// Numbers compare by value (JavaScript's JSON writes whole numbers without `.0`), objects by key set and order
    /// like the reference's own insertion order.
    fn close(a: &Value, b: &Value, path: &str) {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
                assert!((x - y).abs() <= 1e-9 + 1e-9 * x.abs().max(y.abs()), "{path}: {x} vs {y}");
            }
            (Value::Array(x), Value::Array(y)) => {
                assert_eq!(x.len(), y.len(), "{path}: length {} vs {}", x.len(), y.len());
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    close(u, v, &format!("{path}[{i}]"));
                }
            }
            (Value::Object(x), Value::Object(y)) => {
                assert_eq!(
                    x.keys().collect::<Vec<_>>(),
                    y.keys().collect::<Vec<_>>(),
                    "{path}: keys {:?} vs {:?}",
                    x.keys().collect::<Vec<_>>(),
                    y.keys().collect::<Vec<_>>()
                );
                for (k, u) in x {
                    close(u, &y[k], &format!("{path}.{k}"));
                }
            }
            _ => assert_eq!(a, b, "{path}"),
        }
    }
    fn beam(v: &Value) -> Mem {
        Mem::from_value(v)
    }
    fn state(v: &Value) -> State {
        State::from_value(v.clone())
    }

    /// Expected values are a Node run of the reference (`tests/data/autopilot_oracle.json`; autopilot.js + its imports
    /// at detailcraft-v0.16.0, with the reference `Model` for the apply/undo cases).
    #[test]
    fn autopilot_016_oracle() {
        let o = oracle();
        // constants
        assert_eq!(o["constants"]["phi"].as_f64(), Some(PHI));
        assert_eq!(o["constants"]["fnv_a325"].as_f64(), Some(FNV_A325));
        assert_eq!(o["constants"]["fnv_a490"].as_f64(), Some(FNV_A490));

        // boltShearKN: 16–24 mm A325 and A490, unknown grades fall back to A325
        for c in o["bolt_shear"].as_array().into_iter().flatten() {
            let d = c[0].as_f64().unwrap_or(0.0);
            let g = c[1].as_str().unwrap_or("");
            let got = bolt_shear_kn(d, g);
            let want = c[2].as_f64().unwrap_or(f64::NAN);
            assert!((got - want).abs() <= 1e-9, "bolt_shear({d}, {g}): {got} vs {want}");
        }
        // boltFor: the depth bands (250, 450, 700 boundaries)
        for c in o["bolt_for"].as_array().into_iter().flatten() {
            let d = c[0].as_f64().unwrap_or(f64::NAN);
            let got = bolt_for(d);
            let want = c[1].as_f64().unwrap_or(f64::NAN);
            assert_eq!(got, want, "bolt_for({d})");
        }
        // boltEnKN: class, steel, thickness, edge/pitch/hole, shear vs bearing, invalid class/diameter → null
        for c in o["bolt_en"].as_array().into_iter().flatten() {
            let d = c["d"].as_f64().unwrap_or(f64::NAN);
            let opts = c.get("o").filter(|v| v.is_object());
            let got = bolt_en_kn(d, opts);
            match (got, &c["out"]) {
                (Some(g), Value::Number(_)) => {
                    let w = c["out"].as_f64().unwrap_or(f64::NAN);
                    assert!((g - w).abs() <= 1e-9 + 1e-9 * w.abs(), "bolt_en/{}/{}: {g} vs {w}", c["name"], d);
                }
                (None, Value::Null) => {}
                (g, w) => {
                    let same = g.is_some() == w.is_number() && g.is_none() == w.is_null();
                    assert!(same, "bolt_en/{}/{}: {:?} vs {w}", c["name"], d, g);
                }
            }
        }
        // sizeShearTab / sizeEndPlate / sizeBasePlate: the sizes, their fits, and the params key order
        for c in o["size_shear_tab"].as_array().into_iter().flatten() {
            let b = beam(&c["beam"]);
            let custom: Vec<Value> = c.get("custom").and_then(Value::as_array).cloned().unwrap_or_default();
            let got = size_shear_tab(&b, c.get("opts"), &custom);
            match got {
                Some(g) => close(&g, &c["out"], &format!("size_shear_tab/{}", c["name"])),
                None => assert!(c["out"].is_null(), "size_shear_tab/{}: expected null", c["name"]),
            }
        }
        for c in o["size_end_plate"].as_array().into_iter().flatten() {
            let b = beam(&c["beam"]);
            let custom: Vec<Value> = c.get("custom").and_then(Value::as_array).cloned().unwrap_or_default();
            let got = size_end_plate(&b, c.get("opts"), &custom);
            match got {
                Some(g) => close(&g, &c["out"], &format!("size_end_plate/{}", c["name"])),
                None => assert!(c["out"].is_null(), "size_end_plate/{}: expected null", c["name"]),
            }
        }
        for c in o["size_base_plate"].as_array().into_iter().flatten() {
            let col = beam(&c["beam"]);
            let custom: Vec<Value> = c.get("custom").and_then(Value::as_array).cloned().unwrap_or_default();
            let got = size_base_plate(&col, &custom);
            match got {
                Some(g) => close(&g, &c["out"], &format!("size_base_plate/{}", c["name"])),
                None => assert!(c["out"].is_null(), "size_base_plate/{}: expected null", c["name"]),
            }
        }

        // propose: joints, base plates, splices, gussets, mitres, moment faces, upgrades, no-fit, no-profile, EN code
        for c in o["propose"].as_array().into_iter().flatten() {
            let st = state(&c["state"]);
            let got = propose(&st, c.get("opts"));
            close(&got, &c["out"], &format!("propose/{}", c["name"]));
        }

        // autopilotProblems: the default (identity labels, English fallbacks), a label map, and a translator
        for c in o["problems"].as_array().into_iter().flatten() {
            let proposal = &c["proposal"];
            let labels = c.get("labels");
            let label_of = |v: &Value| -> Value {
                let id = v.as_str().unwrap_or("");
                labels.and_then(|m| m.get(id)).cloned().unwrap_or_else(|| v.clone())
            };
            let got = autopilot_problems(proposal, Some(&label_of), None);
            close(&Value::Array(got), &c["out"], &format!("problems/{}", c["name"]));
            if c.get("t").and_then(Value::as_bool) == Some(true) {
                let tr =
                    |k: &str, vars: Option<&Value>| -> String { format!("{k}|{}", crate::js::stringify(vars.unwrap_or(&Value::Null))) };
                let got_t = autopilot_problems(proposal, Some(&label_of), Some(&tr));
                close(&Value::Array(got_t), &c["out_t"], &format!("problems_t/{}", c["name"]));
            }
        }

        // apply: the reference Model's one undo step, ids in order, nothing added twice, undo takes them all back
        for c in o["apply"].as_array().into_iter().flatten() {
            let mut m = Model::new(state(&c["state"]));
            let proposal = propose(&m.state, c.get("opts"));
            let before_conns = m.state.len_of("connections");
            let before_undo = m.undo_stack.len();
            let ids = m.change("Autopilot", |tx| apply(tx, &proposal)).unwrap_or_default();
            let n = ids.len();
            assert_eq!(n, c["added"].as_u64().unwrap_or(0) as usize, "apply/{}: ids", c["name"]);
            close(&Value::Array(ids), &c["ids"], &format!("apply/{}/ids", c["name"]));
            assert_eq!(m.state.len_of("connections"), before_conns + n, "apply/{}: connections", c["name"]);
            assert_eq!(m.undo_stack.len(), before_undo + c["undo"].as_u64().unwrap_or(0) as usize, "apply/{}: undo steps", c["name"]);
            let kept: Vec<Value> = m.state.list("connections").iter().map(|c| c.to_value()).collect();
            close(&Value::Array(kept), &c["connections"], &format!("apply/{}/connections", c["name"]));
            let after = propose(&m.state, c.get("opts"));
            close(&after, &c["after"], &format!("apply/{}/after", c["name"]));
            let undone = m.undo();
            assert_eq!(
                undone.is_some(),
                c["undo"].as_u64().unwrap_or(0) > 0,
                "apply/{}: undo returns a step only when one was pushed",
                c["name"]
            );
            assert_eq!(m.state.len_of("connections"), before_conns, "apply/{}: undo restores", c["name"]);
        }
    }
}
