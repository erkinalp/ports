//! model.js — the DetailCraft model and its one edit path. The state is the JS's plain data ([`State`]: members,
//! connections and footings as compact records, the rest JSON; its text the JS's): every edit goes
//! through [`Model::change`] (JSON-text snapshots, 200 deep; an edit that fails changes nothing), the edit vocabulary is
//! [`Tx`], and [`read_model`] checks an untrusted file field by field (controls stripped, bad parts dropped with
//! warnings, ids made unique, a newer version refused). Millimetres, z up.

use crate::connections::defaults_of;
use crate::corbel::clean_corbels;
use crate::geom::{add, frame, mul};
use crate::i18n::{F, t, t0};
use crate::js::{
    Res, arr, clean_text, hypot3, is_integer, num, num_or0, num_to_string, parse, round, s, spread, str_to_number, to_js_string, truthy,
    upper,
};
use crate::jv::{JObj, JStr, JVal, Jsv};
use crate::plate_shape::{clean_outline, fit_outline, is_rectangle};
use crate::profiles::{clean_custom, get_profile, get_profile_str, plate_name};
use crate::read_typed::{ConnSrc, MemberSrc, Src};
use crate::rebar::{clean_footing, footing_defaults};
use crate::stair::{clean_stair_value, stair_defaults};
use crate::state::{is_beam_end_v, members_of_v};
use crate::store::State;
use crate::weld_list::{CLASSES, MAX_SPOTS, clean_spot, clean_treatments, clean_weld_qc};
use serde_json::{Map, Value, json};

pub const FORMAT: &str = "detailcraft";
pub const VERSION: f64 = 4.0;
pub const MAX_PHASE: f64 = 999.0;
pub const MEMBER_TYPES: [&str; 4] = ["beam", "column", "brace", "plate"];
pub const MATERIALS: [&str; 7] = ["A992", "A36", "A572 Gr 50", "A500 Gr C", "S235", "S275", "S355"];
const UNDO_DEPTH: usize = 200;
/// Caps on what an edit takes from its caller (the JS has none; a list this long is refused instead of walked).
const MAX_LIST: usize = 1_000_000;

// ---------------------------------------------------------------------------------------------------------------
// JS value helpers

/// `o.k` for any JS value (only objects have the fields asked for here).
#[inline]
pub fn field<'a, T: Jsv>(v: Option<&'a T>, k: &str) -> Option<&'a T::Item> {
    v.and_then(|v| v.js_get(k))
}
/// `a === b` (absent = undefined; objects never equal: they are distinct references here).
pub fn strict_eq<A: Jsv, B: Jsv>(a: Option<&A>, b: Option<&B>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => {
            if let (Some(p), Some(q)) = (x.js_str(), y.js_str()) {
                p == q
            } else if let (Some(p), Some(q)) = (x.js_f64(), y.js_f64()) {
                p == q
            } else if x.js_null() && y.js_null() {
                true
            } else if let (Some(p), Some(q)) = (x.js_bool(), y.js_bool()) {
                p == q
            } else {
                false
            }
        }
        _ => false,
    }
}
/// A value as `===` tells values apart (None: equal to nothing, as NaN or an object).
fn eq_key<T: Jsv>(v: Option<&T>) -> Option<String> {
    let Some(v) = v else { return Some("u".into()) };
    Some(if let Some(s) = v.js_str() {
        format!("s{s}")
    } else if let Some(f) = v.js_f64() {
        if f.is_nan() {
            return None;
        }
        format!("n{}", if f == 0.0 { 0.0f64 } else { f }.to_bits())
    } else if v.js_null() {
        "z".into()
    } else if v.js_bool()? {
        "b1".into()
    } else {
        "b0".into()
    })
}

/// What [`Tx::add_connection_in`] checks a new connection against: the beam ends, base plates, splices and gussets
/// taken, and the members (their types) — made once for a whole paste instead of scanning the lists for each.
#[derive(Debug, Default)]
pub struct ConnIndex {
    beam_ends: std::collections::HashSet<(String, String)>,
    bases: std::collections::HashSet<String>,
    splice_a_end: std::collections::HashSet<(String, String)>,
    splice_ab: std::collections::HashSet<(String, String)>,
    gussets: std::collections::HashSet<(String, String)>,
    /// member id → type of the first member with it
    members: std::collections::HashMap<String, String>,
}

impl ConnIndex {
    /// The index of a state's connections and members.
    pub fn of(state: &State) -> ConnIndex {
        let mut ix = ConnIndex::default();
        for m in state.list("members") {
            if let Some(k) = eq_key(m.get("id")) {
                ix.members.entry(k).or_insert_with(|| m.get("type").and_then(JVal::as_str).unwrap_or("\u{0}").to_string());
            }
        }
        for c in state.list("connections") {
            ix.learn(c);
        }
        ix
    }
    fn learn<T: Jsv>(&mut self, x: &T) {
        let k2 = |a: &str, b: &str| eq_key(x.js_get(a)).zip(eq_key(x.js_get(b)));
        if is_beam_end_v(x)
            && let Some(p) = k2("beam", "end")
        {
            self.beam_ends.insert(p);
        }
        match x.js_get("type").and_then(Jsv::js_str) {
            Some("baseplate") => {
                if let Some(k) = eq_key(x.js_get("column")) {
                    self.bases.insert(k);
                }
            }
            Some("splice") => {
                if let Some(p) = k2("a", "aEnd") {
                    self.splice_a_end.insert(p);
                }
                if let Some(p) = k2("a", "b") {
                    self.splice_ab.insert(p);
                }
            }
            Some("gusset") => {
                if let Some(p) = k2("brace", "end") {
                    self.gussets.insert(p);
                }
            }
            _ => {}
        }
    }
    fn pair(a: Option<&Value>, b: Option<&Value>) -> Option<(String, String)> {
        eq_key(a).zip(eq_key(b))
    }
    fn beam_end_taken(&self, beam: Option<&Value>, end: Option<&Value>) -> bool {
        Self::pair(beam, end).is_some_and(|p| self.beam_ends.contains(&p))
    }
    fn base_taken(&self, column: Option<&Value>) -> bool {
        eq_key(column).is_some_and(|k| self.bases.contains(&k))
    }
    fn splice_taken(&self, a: Option<&Value>, a_end: Option<&Value>, b: Option<&Value>) -> bool {
        Self::pair(a, a_end).is_some_and(|p| self.splice_a_end.contains(&p))
            || Self::pair(b, a).is_some_and(|p| self.splice_ab.contains(&p))
            || Self::pair(a, b).is_some_and(|p| self.splice_ab.contains(&p))
    }
    fn gusset_taken(&self, brace: Option<&Value>, end: Option<&Value>) -> bool {
        Self::pair(brace, end).is_some_and(|p| self.gussets.contains(&p))
    }
    fn member_type(&self, id: Option<&Value>) -> Option<&str> {
        eq_key(id).and_then(|k| self.members.get(&k)).map(String::as_str)
    }
}

/// `new Set(list).has(v)`.
fn set_has<T: Jsv>(list: &[Value], v: Option<&T>) -> bool {
    v.is_some_and(|v| list.iter().any(|x| strict_eq(Some(x), Some(v))))
}
/// `[...list].includes(v)` for a string list.
fn includes<T: Jsv>(list: &[&str], v: Option<&T>) -> bool {
    v.and_then(Jsv::js_str).is_some_and(|s| list.contains(&s))
}
/// `Array.isArray(v) ? v : []`, capped.
fn list_of<T: Jsv>(v: Option<&T>, cap: usize) -> &[T::Item] {
    let a = arr(v);
    a.get(..a.len().min(cap)).unwrap_or(a)
}
/// A record as an object to change (anything else becomes `{}` first, as `m_of`).
fn jm_of(v: &mut JVal) -> &mut JObj {
    if !v.is_object() {
        *v = JVal::Obj(JObj::new());
    }
    match v {
        JVal::Obj(m) => m,
        // replaced by an object just above
        _ => unreachable_jmap(),
    }
}
#[allow(clippy::unreachable)]
fn unreachable_jmap() -> &'static mut JObj {
    unreachable!("jm_of makes the value an object first")
}
/// A record's list field to change (made an array first, as `arr_mut`).
fn jarr_mut<'a>(m: &'a mut JObj, k: &str) -> &'a mut Vec<JVal> {
    if !m.get(k).is_some_and(JVal::is_array) {
        m.insert(k, JVal::Arr(Vec::new()));
    }
    match m.get_mut(k) {
        Some(JVal::Arr(a)) => a,
        _ => unreachable_jvec(),
    }
}
#[allow(clippy::unreachable)]
fn unreachable_jvec() -> &'static mut Vec<JVal> {
    unreachable!("jarr_mut makes the value an array first")
}
fn m_of(v: &mut Value) -> &mut Map<String, Value> {
    if !v.is_object() {
        *v = Value::Object(Map::new());
    }
    match v {
        Value::Object(m) => m,
        // replaced by an object just above
        _ => unreachable_map(),
    }
}
#[allow(clippy::unreachable)]
fn unreachable_map() -> &'static mut Map<String, Value> {
    unreachable!("m_of makes the value an object first")
}
/// `Object.entries(v)` for a value spread or walked as entries (objects; strings and arrays by index).
fn entries(v: Option<&Value>) -> Vec<(String, Value)> {
    spread(v, None).into_iter().collect()
}
/// `s[k] = v` on an object state.
fn put(s: &mut State, k: &str, v: Value) {
    s.insert(k, v);
}
fn n(x: f64) -> Value {
    Value::from(x)
}
/// A fill from a JS value: undefined and null leave the `{name}` in the text, as i18n.js `fill` does.
fn fill_of<'a, T: Jsv>(k: &'a str, v: Option<&T>) -> Option<(&'a str, F)> {
    match v {
        None => None,
        Some(x) if x.js_null() => None,
        Some(x) => Some((k, F::S(to_js_string(x)))),
    }
}

// ---------------------------------------------------------------------------------------------------------------

/// `emptyState(name)`.
pub fn empty_state(name: &str) -> State {
    State::from_value(json!({
        "format": FORMAT, "version": 2, "name": name,
        "grids": { "x": [], "y": [] }, "levels": [{ "name": t("model.level", &[("n", F::N(1.0))]), "z": 0 }],
        "members": [], "connections": [], "footings": [], "stairs": [], "bolts": [], "profiles": [], "seq": 1,
        "phases": [{ "n": 1, "name": "" }], "numbering": { "perPhase": true }, "issues": [],
    }))
}
/// `emptyState()` with the default name.
pub fn empty_state_default() -> State {
    empty_state(&t0("model.name.untitled"))
}
/// `cleanPhase(v)`.
pub fn clean_phase<T: Jsv>(v: Option<&T>) -> Option<f64> {
    let x = num(v);
    if is_integer(x) && (1.0..=MAX_PHASE).contains(&x) { Some(x) } else { None }
}
fn with_used_phases(phases: &[Value], state: &State) -> Vec<Value> {
    let mut out: Vec<Value> = phases.iter().map(|p| Value::Object(spread(Some(p), None))).collect();
    // each phase's `n`, beside it (a member's phase is looked up in these, not in the objects' maps)
    let mut ns: Vec<Option<Value>> = out.iter().map(|p| p.get("n").cloned()).collect();
    fn add<T: Jsv>(x: &T, out: &mut Vec<Value>, ns: &mut Vec<Option<Value>>) {
        let ph = x.js_get("phase");
        if !ns.iter().any(|n| strict_eq(n.as_ref(), ph)) {
            let mut o = Map::new();
            let v = ph.map(|v| v.js_value().into_owned());
            if let Some(v) = &v {
                o.insert("n".into(), v.clone());
            }
            o.insert("name".into(), Value::from(""));
            out.push(Value::Object(o));
            ns.push(v);
        }
    }
    for x in state.list("members").iter().chain(state.list("footings")) {
        add(x, &mut out, &mut ns);
    }
    for x in arr(state.get("stairs")) {
        add(x, &mut out, &mut ns);
    }
    for x in arr(state.get("plant")) {
        add(x, &mut out, &mut ns);
    }
    for x in arr(state.get("rc").and_then(|r| r.get("elements"))) {
        add(x, &mut out, &mut ns);
    }
    out.sort_by(|a, b| crate::js::ord(num(a.get("n")) - num(b.get("n"))));
    out
}
/// `connPhase(state, c)`.
pub fn conn_phase<T: Jsv>(state: &State, c: &T) -> f64 {
    let main = members_of_v(c).first().copied().flatten();
    let m = state.list("members").iter().find(|m| strict_eq(m.get("id"), main));
    crate::js::or(m.map_or(f64::NAN, |m| crate::js::f(m.get("phase"))), 1.0)
}

/// `starterState(name)`.
pub fn starter_state(name: &str) -> State {
    let mut s = empty_state(name);
    if let Ok(g) = grids_from_spacings("1 2 3", "6000 6000", "A B", "6000") {
        put(&mut s, "grids", g);
    }
    put(
        &mut s,
        "levels",
        json!([{ "name": t("model.level", &[("n", F::N(1.0))]), "z": 0 }, { "name": t("model.level", &[("n", F::N(2.0))]), "z": 4000 }]),
    );
    s
}

fn split_ws_comma(s: &str) -> Vec<String> {
    s.split(|c: char| cc_cad::js::is_ws(c) || c == ',').filter(|x| !x.is_empty()).map(str::to_string).collect()
}
/// `gridsFromSpacings(xLabels, xSpacings, yLabels, ySpacings)`.
pub fn grids_from_spacings(xl: &str, xs: &str, yl: &str, ys: &str) -> Res<Value> {
    let axis = |labels: &str, spacings: &str, which: String| -> Res<Value> {
        let ls = split_ws_comma(labels);
        let ss: Vec<f64> = split_ws_comma(spacings).iter().map(|x| str_to_number(x)).collect();
        if ls.len() > 60 {
            return Err(t("model.err.grid-max", &[("max", F::N(60.0))]));
        }
        if !ls.is_empty() && ss.len() != ls.len().saturating_sub(1) {
            return Err(t(
                "model.err.grid-spacings",
                &[("which", F::from(which.as_str())), ("n", F::N(ls.len().saturating_sub(1) as f64))],
            ));
        }
        if ss.iter().any(|v| !v.is_finite() || *v <= 0.0 || *v > 200_000.0) {
            return Err(t("model.err.grid-positive", &[("which", F::from(which.as_str()))]));
        }
        let mut uniq: Vec<&String> = Vec::new();
        for l in &ls {
            if !uniq.contains(&l) {
                uniq.push(l);
            }
        }
        if uniq.len() != ls.len() {
            return Err(t("model.err.grid-labels", &[("which", F::from(which.as_str()))]));
        }
        let mut at = 0.0;
        let mut out = Vec::new();
        for (i, label) in ls.iter().enumerate() {
            if i > 0 {
                at += ss.get(i - 1).copied().unwrap_or(f64::NAN);
            }
            out.push(json!({ "label": crate::js::slice16(label, 8), "at": at }));
        }
        Ok(Value::Array(out))
    };
    let x = axis(xl, xs, t0("model.grids.numbered"))?;
    let y = axis(yl, ys, t0("model.grids.lettered"))?;
    Ok(json!({ "x": x, "y": y }))
}
/// `spacingsOf(lines)`.
pub fn spacings_of(lines: &[Value]) -> String {
    let mut out = Vec::new();
    for (i, g) in lines.iter().enumerate().skip(1) {
        let prev = lines.get(i - 1).map_or(f64::NAN, |p| num(p.get("at")));
        out.push(num_to_string(crate::js::fixed_num(num(g.get("at")) - prev, 3)));
    }
    out.join(" ")
}
/// `nodes(state)`.
pub fn nodes(state: &State) -> Vec<Value> {
    let mut out = Vec::new();
    let grids = state.get("grids");
    for lv in arr(state.get("levels")) {
        for gx in arr(field(grids, "x")) {
            for gy in arr(field(grids, "y")) {
                out.push(json!({ "p": [gx.get("at"), gy.get("at"), lv.get("z")], "gx": gx.get("label"), "gy": gy.get("label"), "level": lv.get("name") }));
            }
        }
    }
    out
}
/// `nodeName(state, p)`.
pub fn node_name(state: &State, p: [f64; 3]) -> String {
    let grids = state.get("grids");
    let gx = arr(field(grids, "x")).iter().find(|g| (num(g.get("at")) - p[0]).abs() < 0.5);
    let gy = arr(field(grids, "y")).iter().find(|g| (num(g.get("at")) - p[1]).abs() < 0.5);
    let lv = arr(state.get("levels")).iter().find(|l| (num(l.get("z")) - p[2]).abs() < 0.5);
    let xy = match (gx, gy) {
        (Some(gx), Some(gy)) => format!("{}/{}", crate::js::string_of(gy.get("label")), crate::js::string_of(gx.get("label"))),
        _ => format!("({}, {})", num_to_string(round(p[0])), num_to_string(round(p[1]))),
    };
    match lv {
        Some(lv) => {
            let mut vars = vec![("xy", F::from(xy))];
            vars.extend(fill_of("level", lv.get("name")));
            t("model.node.at", &vars)
        }
        None => t("model.node.atz", &[("xy", F::from(xy)), ("z", F::N(round(p[2])))]),
    }
}
/// `pointAt(state, gy, gx, level)`.
pub fn point_at(state: &State, gy: &Value, gx: &Value, level: &Value) -> Option<[f64; 3]> {
    let grids = state.get("grids");
    let x = arr(field(grids, "x")).iter().find(|g| strict_eq(g.get("label"), Some(gx)))?;
    let y = arr(field(grids, "y")).iter().find(|g| strict_eq(g.get("label"), Some(gy)))?;
    let l = arr(state.get("levels")).iter().find(|l| strict_eq(l.get("name"), Some(level)))?;
    Some([num(x.get("at")), num(y.get("at")), num(l.get("z"))])
}
/// `defaultsFor(type)`.
pub fn defaults_for(kind: &str) -> (&'static str, &'static str, &'static str) {
    match kind {
        "column" => ("W12x50", "A992", "middle"),
        "brace" => ("HSS6x6x1/4", "A500 Gr C", "middle"),
        "plate" => ("PL20x200", "A36", "middle"),
        _ => ("W16x26", "A992", "top"),
    }
}

/// One undo / redo step.
#[derive(Clone, Debug)]
pub struct Step {
    pub label: String,
    pub json: String,
}

/// `new Model(state)`.
#[derive(Clone, Debug)]
pub struct Model {
    pub state: State,
    pub undo_stack: Vec<Step>,
    pub redo_stack: Vec<Step>,
    pub version: u64,
    pub saved_version: u64,
}
impl Default for Model {
    fn default() -> Self {
        Model::new(starter_state(&t0("model.name.untitled")))
    }
}
impl Model {
    pub fn new(state: State) -> Model {
        Model { state, undo_stack: vec![], redo_stack: vec![], version: 0, saved_version: 0 }
    }
    pub fn dirty(&self) -> bool {
        self.version != self.saved_version
    }
    pub fn mark_saved(&mut self) {
        self.saved_version = self.version;
    }
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
    /// One undo step: `f(tx)` edits through the Tx; an error restores the state and is returned.
    pub fn change<T>(&mut self, label: &str, f: impl FnOnce(&mut Tx) -> Res<T>) -> Res<T> {
        let before = self.state.stringify();
        let result = {
            let mut tx = Tx { s: &mut self.state };
            f(&mut tx)
        };
        let result = match result {
            Ok(r) => r,
            Err(e) => {
                self.state = State::parse(&before).unwrap_or_else(|_| State::from_value(Value::Null));
                return Err(e);
            }
        };
        let after = self.state.stringify();
        if after == before {
            return Ok(result);
        }
        self.undo_stack.push(Step { label: label.to_string(), json: before });
        if self.undo_stack.len() > UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.version = self.version.saturating_add(1);
        Ok(result)
    }
    pub fn undo(&mut self) -> Option<String> {
        let s = self.undo_stack.pop()?;
        self.redo_stack.push(Step { label: s.label.clone(), json: self.state.stringify() });
        self.state = State::parse(&s.json).unwrap_or_else(|_| State::from_value(Value::Null));
        self.version = self.version.saturating_add(1);
        Some(s.label)
    }
    pub fn redo(&mut self) -> Option<String> {
        let s = self.redo_stack.pop()?;
        self.undo_stack.push(Step { label: s.label.clone(), json: self.state.stringify() });
        self.state = State::parse(&s.json).unwrap_or_else(|_| State::from_value(Value::Null));
        self.version = self.version.saturating_add(1);
        Some(s.label)
    }
    /// `toJSON()` = `JSON.stringify(state, null, 1)`.
    pub fn to_json(&self) -> String {
        let mut v = self.state.to_value();
        let has_outline = crate::js::arr(v.get("members")).iter().any(|m| m.get("outline").is_some_and(|o| truthy(Some(o))));
        if has_outline && let Some(o) = v.as_object_mut() {
            o.insert("version".into(), json!(3));
        }
        // 0.14 MW.586: a concrete element that sets its bars out by a rule needs the newer reader
        let rc_elems = v.get("rc").and_then(|r| r.get("elements")).cloned().unwrap_or(json!([]));
        if crate::js::stringify(&rc_elems).contains("\"rule\":")
            && let Some(o) = v.as_object_mut()
        {
            o.insert("version".into(), json!(4));
        }
        // 0.11 DC.27 (b): every normal save writes the id-block format version (history/ids.js FILE_IDS)
        if let Some(o) = v.as_object_mut() {
            o.insert("formatVersion".into(), json!(3));
        }
        crate::js::stringify_indent(&v, 1)
    }
    /// `load(text)` → warnings.
    pub fn load(&mut self, text: &Value) -> Res<Vec<String>> {
        let (state, warnings) = read_model(text)?;
        self.state = state;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.version = self.version.saturating_add(1);
        self.saved_version = self.version;
        Ok(warnings)
    }
    pub fn reset(&mut self, state: State) {
        self.state = state;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.version = self.version.saturating_add(1);
        self.saved_version = self.version;
    }
}

/// The edit vocabulary; each checks its input so a bad edit fails before anything is kept.
pub struct Tx<'a> {
    pub s: &'a mut State,
}

// ---------------------------------------------------------------------------------------------------------------
// 0.12: a file an add-on importer read (api.files.importer), turned into a model

/// Why an imported hole or cut was not kept (`cleanHole` / `cleanCut` said no): the code of its message,
/// `'import.loss.<code>'` in the language files. A hole with a slot run is kept as a round hole and reported as
/// `'hole-slot'` by [`model_from_import`] (the model has no slots yet).
pub fn import_loss_code(what: &str, v: Option<&Value>) -> &'static str {
    if what == "cut" {
        // v && v.kind && v.kind !== 'cope'
        let kind = v.and_then(Value::as_object).and_then(|m| m.get("kind"));
        let hit = kind.is_some_and(|k| truthy(Some(k)) && k.as_str() != Some("cope"));
        return if hit { "cut-kind" } else { "cut-other" };
    }
    let o = v.and_then(Value::as_object);
    let face_ok = o.and_then(|m| m.get("face")).and_then(Value::as_str).is_some_and(|f| ["web", "top", "bottom", "plate"].contains(&f));
    if !face_ok {
        return "hole-face";
    }
    let d = num(o.and_then(|m| m.get("d")));
    if d == 0.0 { "hole-mark" } else { "hole-size" }
}
/// The losses of [`model_from_import`] as one line of text (empty when nothing was lost).
pub fn import_loss_text(losses: Option<&Value>) -> String {
    let items = losses.map(|l| arr(Some(l))).unwrap_or(&[]);
    if items.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|l| {
            let code = l.get("code").map_or_else(|| "undefined".to_string(), crate::js::to_js_string);
            let mut vars: Vec<(&str, F)> = Vec::new();
            if let Some(v) = l.get("n").filter(|v| !v.is_null()) {
                vars.push(("n", f_of_value(Some(v))));
            }
            t(&format!("import.loss.{code}"), &vars)
        })
        .collect();
    t("import.loss.lead", &[("list", F::S(parts.join("; ")))])
}
/// A JS value as an i18n fill (a number stays a number; anything else is its `String()`).
fn f_of_value(v: Option<&Value>) -> F {
    match v {
        Some(Value::Number(x)) => F::N(x.as_f64().unwrap_or(f64::NAN)),
        None => F::S("undefined".into()),
        Some(x) => F::S(to_js_string(x)),
    }
}
/// What [`model_from_import`] gives: the model, how many holes and cuts it refused, the importer's notes that still
/// apply (not the ones that said a contour was lost, for the parts whose contour came in), and why a hole or cut was
/// not kept as the file had it: `[{ code, n }]`.
#[derive(Clone, Debug)]
pub struct ImportOutcome {
    pub model: Model,
    pub dropped: usize,
    pub notes: Vec<Value>,
    pub losses: Vec<Value>,
}
/// A part an add-on importer read (`got = { name, members: [{ type, profile, fallback?, material, name, length,
/// holes: [{ face, x, y, d, slot?, run?, cone? }], cuts: [cope], outline?, contourNote? }], notes: [text] }`).
/// `fallback` is a custom profile (`addProfile`) for a profile name the catalogue does not know. The members stand
/// end to end along x, 1 m apart. Throws a plain message when a member cannot be made.
pub fn model_from_import(got: Option<&Value>) -> Res<ImportOutcome> {
    let name = clean_text(field(got, "name"), 60);
    let mut m = Model::new(if name.is_empty() { empty_state_default() } else { empty_state(&name) });
    let mut dropped = 0usize;
    let mut x0 = 0.0f64;
    let mut drawn_notes: Vec<Value> = Vec::new();
    let mut lost: Vec<(String, f64)> = Vec::new();
    let members: Vec<Value> = arr(field(got, "members")).to_vec();
    m.change("import", |tx| {
        let lose = |lost: &mut Vec<(String, f64)>, code: &str| {
            if let Some(e) = lost.iter_mut().find(|(c, _)| c == code) {
                e.1 += 1.0;
            } else {
                lost.push((code.to_string(), 1.0));
            }
        };
        for p in &members {
            let mut profile = match field(Some(p), "profile") {
                Some(v) if truthy(Some(v)) => to_js_string(v),
                _ => String::new(),
            };
            let mut profile_val = Value::from(profile.clone());
            if get_profile_str(&profile, &tx.profiles()).is_none() {
                let Some(fb) = field(Some(p), "fallback").filter(|v| truthy(Some(*v))) else {
                    return Err(t("model.err.profile-unknown", &[("name", F::S(profile.clone()))]));
                };
                tx.add_profile(Some(fb))?;
                profile_val = fb.get("name").cloned().unwrap_or(Value::Null);
            }
            // FX.852: a plate with its true contour: the outline's box is the part; holes keep their place on the steel
            let mut length = num(field(Some(p), "length"));
            let mut outline: Option<Value> = None;
            let mut off = [0.0f64, 0.0];
            let pr0 = if field(Some(p), "type").and_then(Value::as_str) == Some("plate")
                && field(Some(p), "outline").is_some_and(|o| truthy(Some(o)))
            {
                get_profile_str(&profile, &tx.profiles())
            } else {
                None
            };
            if let Some(p0) = pr0 {
                let c = clean_outline(field(Some(p), "outline").unwrap_or(&Value::Null));
                if c.get("error").is_none() {
                    let fit = fit_outline(c.get("outline").unwrap_or(&Value::Null));
                    outline = fit.get("outline").cloned();
                    length = num(fit.get("L"));
                    off = [num(fit.get("dx")), num(fit.get("dy"))];
                    profile = plate_name(p0.t(), num(fit.get("w")));
                    profile_val = Value::from(profile.clone());
                    if let Some(note) = field(Some(p), "contourNote").filter(|v| truthy(Some(*v))) {
                        drawn_notes.push(note.clone());
                    }
                }
            }
            let mut mv = Map::new();
            mv.insert("type".into(), field(Some(p), "type").cloned().unwrap_or(Value::Null));
            mv.insert("profile".into(), profile_val);
            mv.insert("material".into(), field(Some(p), "material").cloned().unwrap_or(Value::Null));
            mv.insert("name".into(), field(Some(p), "name").cloned().unwrap_or(Value::Null));
            mv.insert("start".into(), json!([x0, 0, 0]));
            mv.insert("end".into(), json!([x0 + length, 0, 0]));
            if let Some(o) = &outline {
                mv.insert("outline".into(), o.clone());
            }
            let id = tx.add_member(Some(&Value::Object(mv)))?;
            let id_v = Value::from(to_js_string(&id));
            let pr = get_profile_str(&profile, &tx.profiles());
            let faces: Vec<&str> = match pr.as_deref() {
                Some(pf) if pf.kind == "L" => vec!["web", "bottom"],
                _ => crate::profiles::hole_faces(pr.as_deref()),
            };
            for h in arr(field(Some(p), "holes")) {
                let h_ok = truthy(Some(h));
                let face_ok = h.get("face").and_then(Value::as_str).is_some_and(|f| faces.contains(&f));
                if h_ok && !face_ok {
                    dropped += 1;
                    lose(&mut lost, "hole-face");
                    continue;
                }
                let mut hv = spread(Some(h), None);
                let nx = h.get("x").map_or(f64::NAN, crate::js::to_number) - off[0];
                let ny = h.get("y").map_or(f64::NAN, crate::js::to_number) - off[1];
                hv.insert("x".into(), n(nx));
                hv.insert("y".into(), n(ny));
                match tx.add_hole(Some(&id_v), Some(&Value::Object(hv))) {
                    Ok(_) => {
                        if h_ok && (truthy(h.get("slot")) || truthy(h.get("run"))) {
                            lose(&mut lost, "hole-slot");
                        }
                    }
                    Err(_) => {
                        dropped += 1;
                        lose(&mut lost, import_loss_code("hole", Some(h)));
                    }
                }
            }
            for c in arr(field(Some(p), "cuts")) {
                if tx.add_cut(Some(&id_v), Some(c)).is_err() {
                    dropped += 1;
                    lose(&mut lost, import_loss_code("cut", Some(c)));
                }
            }
            x0 += length + 1000.0;
        }
        Ok(())
    })?;
    // the import is the starting point: no undo step back to an empty model
    m.undo_stack.clear();
    m.redo_stack.clear();
    // FX.852: the notes that said a contour was lost, for the parts whose contour came in
    let notes: Vec<Value> =
        arr(field(got, "notes")).iter().filter(|nn| !drawn_notes.iter().any(|k| strict_eq(Some(k), Some(*nn)))).cloned().collect();
    let losses: Vec<Value> = lost.into_iter().map(|(code, n)| json!({ "code": code, "n": n })).collect();
    Ok(ImportOutcome { model: m, dropped, notes, losses })
}

fn vec3(p: Option<&Value>) -> Res<Value> {
    let a = match p {
        Some(Value::Array(a)) if a.len() == 3 => a,
        _ => return Err(t0("model.err.point")),
    };
    let v = [num(a.first()), num(a.get(1)), num(a.get(2))];
    if v.iter().any(|x| !x.is_finite() || x.abs() > 1e7) {
        return Err(t0("model.err.coords"));
    }
    Ok(Value::Array(v.into_iter().map(n).collect()))
}
/// [`vec3`]'s point as numbers.
fn vec3_p<T: Jsv>(p: Option<&T>) -> Res<[f64; 3]> {
    let a = match p.and_then(Jsv::js_arr) {
        Some(a) if a.len() == 3 => a,
        _ => return Err(t0("model.err.point")),
    };
    let v = [num(a.first()), num(a.get(1)), num(a.get(2))];
    if v.iter().any(|x| !x.is_finite() || x.abs() > 1e7) {
        return Err(t0("model.err.coords"));
    }
    Ok(v)
}
/// `checkMember(m, custom)` on a member object (fixes material and rotation in place).
fn check_member(m: &mut Map<String, Value>, custom: &[Value]) -> Res<()> {
    let prof = m.get("profile").cloned().unwrap_or(Value::Null);
    if get_profile(&prof, custom).is_none() {
        let vars: Vec<(&str, F)> = fill_of("name", m.get("profile")).into_iter().collect();
        return Err(t("model.err.profile-unknown", &vars));
    }
    let mat = m.get("material");
    if !includes(&MATERIALS, mat) && clean_text(mat, 30).is_empty() {
        return Err(t0("model.err.material"));
    }
    let cm = clean_text(mat, 30);
    m.insert("material".into(), Value::from(cm));
    if !includes(&["top", "middle", "bottom"], m.get("position")) {
        return Err(t0("model.err.position"));
    }
    let rot = match m.get("rotation") {
        Some(Value::Number(x)) => x.as_f64().unwrap_or(f64::NAN),
        _ => f64::NAN,
    };
    if !rot.is_finite() {
        return Err(t0("model.err.rotation"));
    }
    m.insert("rotation".into(), n(((rot % 360.0) + 360.0) % 360.0));
    let st = crate::js::arr(m.get("start"));
    let en = crate::js::arr(m.get("end"));
    let g = |a: &[Value], i: usize| num(a.get(i));
    let (dx, dy, dz) = (g(en, 0) - g(st, 0), g(en, 1) - g(st, 1), g(en, 2) - g(st, 2));
    if hypot3(dx, dy, dz) < 1.0 {
        return Err(t0("model.err.same-points"));
    }
    if m.get("outline").is_some_and(|v| truthy(Some(v))) {
        shape_member(m, custom)?;
    }
    Ok(())
}
fn r3v(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0 + 0.0
}
/// `shapeFields(mem, src)`: the optional shaped-plate and assembly fields of an untrusted member/patch.
fn shape_fields(mem: &mut Map<String, Value>, src: &Value) {
    let ty_plate = mem.get("type").and_then(Value::as_str) == Some("plate");
    if let Some(o) = src.get("outline").filter(|v| truthy(Some(v)))
        && ty_plate
    {
        mem.insert("outline".into(), o.clone());
    }
    if let Some(a) = src.get("attach").and_then(Value::as_str)
        && !a.is_empty()
        && a.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && a.bytes().next().is_some_and(|c| c.is_ascii_lowercase())
        && mem.get("id").and_then(Value::as_str) != Some(a)
    {
        mem.insert("attach".into(), Value::from(a));
    }
    let w = num(src.get("weld"));
    if w > 0.0 && w <= 100.0 {
        mem.insert("weld".into(), n(w));
    }
    if let Some(v) = src.get("asmAs").and_then(Value::as_str)
        && (v == "beam" || v == "column")
    {
        mem.insert("asmAs".into(), Value::from(v));
    }
    if let Some(v) = src.get("role").and_then(Value::as_str)
        && ["web", "top", "bottom"].contains(&v)
    {
        mem.insert("role".into(), Value::from(v));
    }
    // FX.1099: left out of the erection plan
    if src.get("noLift") == Some(&Value::Bool(true)) {
        mem.insert("noLift".into(), Value::from(true));
    }
    if let Some(b) = src.get("builtup").filter(|v| truthy(Some(v))) {
        let c = crate::builtup::clean_builtup(b);
        if c.get("ok").and_then(Value::as_bool) == Some(true)
            && let Some(spec) = c.get("spec")
        {
            mem.insert("builtup".into(), spec.clone());
        }
    }
}
/// `shapeMember(m, custom)`: a plate with an outline is checked and its line and width are made the outline's box
/// (holes keep their place on the steel). A rectangle that fills the box is stored as an ordinary plate.
fn shape_member(m: &mut Map<String, Value>, custom: &[Value]) -> Res<()> {
    if m.get("type").and_then(Value::as_str) != Some("plate") {
        m.remove("outline");
        return Ok(());
    }
    let raw = m.get("outline").cloned().unwrap_or(Value::Null);
    let c = clean_outline(&raw);
    if let Some(e) = c.get("error").and_then(Value::as_str) {
        return Err(t(&format!("plate.err.{e}"), &[]));
    }
    let prof_name = crate::js::string_of(m.get("profile"));
    let Some(prof) = get_profile_str(&prof_name, custom).filter(|p| p.kind == "PL") else {
        return Err(t0("plate.err.profile"));
    };
    let fit = fit_outline(c.get("outline").unwrap_or(&Value::Null));
    let dx = fit.get("dx").and_then(Value::as_f64).unwrap_or(0.0);
    let dy = fit.get("dy").and_then(Value::as_f64).unwrap_or(0.0);
    let l = fit.get("L").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let w = fit.get("w").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let p3 = |key: &str| -> [f64; 3] {
        let a = crate::js::arr(m.get(key));
        [num(a.first()), num(a.get(1)), num(a.get(2))]
    };
    let start = p3("start");
    let end = p3("end");
    let rot = num(m.get("rotation"));
    let f = frame(start, end, rot);
    let start2 = add(add(start, mul(f.x, dx)), mul(f.u, dy));
    let end2 = add(start2, mul(f.x, l));
    let name = plate_name(prof.t(), w);
    if !(l >= 1.0) || get_profile_str(&name, custom).is_none() {
        return Err(t0("plate.err.size"));
    }
    let moved = dx.abs() > 0.0 || dy.abs() > 0.0 || (f.len - l).abs() > 0.002;
    if moved {
        m.insert("start".into(), json!([r3v(start2[0]), r3v(start2[1]), r3v(start2[2])]));
        m.insert("end".into(), json!([r3v(end2[0]), r3v(end2[1]), r3v(end2[2])]));
    }
    if (dx != 0.0 || dy != 0.0)
        && let Some(holes) = m.get_mut("holes").and_then(Value::as_array_mut)
    {
        for h in holes {
            if let Some(o) = h.as_object_mut() {
                let x = num(o.get("x")) - dx;
                let y = num(o.get("y")) - dy;
                o.insert("x".into(), n(r3v(x)));
                o.insert("y".into(), n(r3v(y)));
            }
        }
    }
    m.insert("profile".into(), Value::from(name));
    if !matches!(m.get("position"), Some(Value::String(s)) if !s.is_empty()) {
        m.insert("position".into(), Value::from("middle"));
    }
    let out = fit.get("outline").cloned().unwrap_or(Value::Null);
    if is_rectangle(&out, l, w) {
        m.remove("outline");
    } else {
        m.insert("outline".into(), out);
    }
    Ok(())
}
/// `cleanText` of a JS value.
pub fn clean(v: Option<&Value>, max: usize) -> String {
    clean_text(v, max)
}
fn regex_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}
fn regex_hash(s: &str) -> bool {
    s.len() == 8 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn regex_rev(s: &str) -> bool {
    !s.is_empty() && s.len() <= 5 && s.bytes().all(|c| c.is_ascii_uppercase())
}
fn regex_part_key(k: &str) -> bool {
    let rest = k.strip_prefix("part:").or_else(|| k.strip_prefix("footing:"));
    rest.is_some_and(|r| {
        let n = r.encode_utf16().count();
        (1..=80).contains(&n) && r.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == ':' || c == '-')
    })
}
/// `cleanBolt(b)`.
pub fn clean_bolt(b: &Value) -> Option<Map<String, Value>> {
    if !(b.is_object() || b.is_array()) {
        return None;
    }
    let bo = Some(b);
    let d = num(field(bo, "d"));
    let l = num(field(bo, "length"));
    let head: Vec<f64> = arr(field(bo, "head")).iter().map(|x| num(Some(x))).collect();
    let ax: Vec<f64> = arr(field(bo, "axis")).iter().map(|x| num(Some(x))).collect();
    if !(3.0..=100.0).contains(&d)
        || !(5.0..=5000.0).contains(&l)
        || head.len() != 3
        || ax.len() != 3
        || head.iter().chain(&ax).any(|v| !v.is_finite())
        || head.iter().any(|v| v.abs() > 1e7)
    {
        return None;
    }
    let nn = crate::js::hypot_n(&ax);
    if nn < 1e-9 {
        return None;
    }
    let r = |v: f64| round(v * 1000.0) / 1000.0;
    let mut o = Map::new();
    o.insert("d".into(), n(r(d)));
    o.insert("length".into(), n(r(l)));
    o.insert("grade".into(), Value::from(clean_text(field(bo, "grade"), 20)));
    o.insert(
        "kind".into(),
        Value::from(if field(bo, "kind").and_then(Value::as_str) == Some("ANCHORBOLT") { "ANCHORBOLT" } else { "BOLT" }),
    );
    o.insert("head".into(), Value::Array(head.iter().map(|&v| n(r(v))).collect()));
    o.insert("axis".into(), Value::Array(ax.iter().map(|&v| n(round(v / nn * 1e6) / 1e6)).collect()));
    o.insert("phase".into(), n(clean_phase(field(bo, "phase")).unwrap_or(1.0)));
    Some(o)
}
/// `cleanIssue(x)`.
pub fn clean_issue(x: &Value) -> Option<Map<String, Value>> {
    if !(x.is_object() || x.is_array()) {
        return None;
    }
    let xo = Some(x);
    let sheet = clean_text(field(xo, "sheet"), 120);
    let number = clean_text(field(xo, "number"), 30);
    let rev = upper(&clean_text(field(xo, "rev"), 5));
    let ds = crate::js::string_of(field(xo, "date"));
    let date = if regex_date(&ds) { ds } else { String::new() };
    let hs = crate::js::string_of(field(xo, "hash"));
    let hash = if regex_hash(&hs) { upper(&hs) } else { String::new() };
    if sheet.is_empty() || number.is_empty() || !regex_rev(&rev) || hash.is_empty() {
        return None;
    }
    let mut out = Map::new();
    out.insert("sheet".into(), Value::from(sheet));
    out.insert("number".into(), Value::from(number));
    out.insert("rev".into(), Value::from(rev));
    out.insert("date".into(), Value::from(date));
    out.insert("note".into(), Value::from(clean_text(field(xo, "note"), 60)));
    out.insert("hash".into(), Value::from(hash));
    if let Some(Value::Object(parts)) = field(xo, "parts") {
        let mut p = Map::new();
        for (k, v) in parts.iter().take(5000) {
            let vs = to_js_string(v);
            if regex_part_key(k) && regex_hash(&vs) {
                p.insert(k.clone(), Value::from(upper(&vs)));
            }
        }
        out.insert("parts".into(), Value::Object(p));
    }
    Some(out)
}
fn clean_hole_s<S: Src>(h: &S) -> Option<JObj> {
    if !h.truthy() {
        return None;
    }
    if !includes(&["web", "top", "bottom", "plate"], h.get("face")) {
        return None;
    }
    let (x, y, d) = (num(h.get("x")), num(h.get("y")), num(h.get("d")));
    if ![x, y, d].iter().all(|v| v.is_finite()) || d <= 0.0 || d > 200.0 || x.abs() > 1e6 || y.abs() > 1e4 {
        return None;
    }
    let mut o = JObj::with_capacity(5);
    o.0.push((JStr::S("face"), h.get("face").map_or(JVal::Null, Jsv::js_jval)));
    o.0.push((JStr::S("x"), JVal::num(x)));
    o.0.push((JStr::S("y"), JVal::num(y)));
    o.0.push((JStr::S("d"), JVal::num(d)));
    // FX.1154: optional; a cone that does not fit this hole is dropped, never kept
    let cv = h.get("cone").map(|c| c.js_value().into_owned());
    if let Some(cone) = crate::prep::clean_cone(cv.as_ref()) {
        let big = num(cone.get("D"));
        if big > d {
            o.0.push((JStr::S("cone"), JVal::from_value(&cone)));
        }
    }
    Some(o)
}
fn clean_cut_s<S: Src>(c: &S) -> Option<JObj> {
    if !c.truthy() {
        return None;
    }
    if c.get("kind").and_then(Jsv::js_str) != Some("cope")
        || !includes(&["start", "end"], c.get("end"))
        || !includes(&["top", "bottom"], c.get("side"))
    {
        return None;
    }
    let (length, depth) = (num(c.get("length")), num(c.get("depth")));
    if !(length > 0.0 && length < 1e5 && depth > 0.0 && depth < 5000.0) {
        return None;
    }
    let mut o = JObj::with_capacity(6);
    o.0.push((JStr::S("kind"), JVal::Str(JStr::S("cope"))));
    o.0.push((JStr::S("end"), c.get("end").map_or(JVal::Null, Jsv::js_jval)));
    o.0.push((JStr::S("side"), c.get("side").map_or(JVal::Null, Jsv::js_jval)));
    o.0.push((JStr::S("length"), JVal::num(length)));
    o.0.push((JStr::S("depth"), JVal::num(depth)));
    Some(o)
}

impl Tx<'_> {
    fn st(&mut self) -> &mut State {
        self.s.obj_mut()
    }
    /// A field's list that is not one of the records' (`Array.isArray(s[k]) ? s[k] : []`).
    fn list(&self, k: &str) -> &[Value] {
        arr(self.s.get(k))
    }
    /// The members, connections or footings.
    fn recs(&self, k: &str) -> &[JVal] {
        self.s.list(k)
    }
    fn profiles(&self) -> Vec<Value> {
        self.list("profiles").to_vec()
    }
    /// `nextId(prefix)`.
    pub fn next_id(&mut self, prefix: &str) -> String {
        let st = self.st();
        let x = num(st.get("seq").or(Some(&Value::Null)));
        // `this.s.seq++`: the old value as a number, then one more
        st.insert("seq", n(x + 1.0));
        format!("{prefix}{}", num_to_string(x))
    }
    pub fn set_name(&mut self, name: Option<&Value>) {
        let c = clean_text(name, 80);
        let v = if c.is_empty() { t0("model.name.untitled") } else { c };
        self.st().insert("name", Value::from(v));
    }
    pub fn set_grids(&mut self, grids: Option<&Value>) -> Res<()> {
        let x = field(grids, "x").and_then(Value::as_array).ok_or_else(|| "grids.x.map is not a function".to_string())?;
        let y = field(grids, "y").and_then(Value::as_array).ok_or_else(|| "grids.y.map is not a function".to_string())?;
        // DC.132: a grid keeps the elevation depth it had when it is made again under the same label
        let old = |state: &State, axis: &str, label: &str| -> Option<Value> {
            arr(state.get("grids").and_then(|g| g.get(axis)))
                .iter()
                .find(|o| crate::js::string_of(o.get("label")) == label)
                .and_then(|o| o.get("depth"))
                .cloned()
        };
        let cp = |state: &State, axis: &str, a: &Vec<Value>| -> Value {
            Value::Array(
                a.iter()
                    .take(MAX_LIST)
                    .map(|g| {
                        let mut o = spread(Some(g), None);
                        if !o.contains_key("depth") {
                            let label = crate::js::string_of(g.get("label"));
                            if let Some(d) = old(state, axis, &label) {
                                o.insert("depth".into(), d);
                            }
                        }
                        Value::Object(o)
                    })
                    .collect(),
            )
        };
        let g = {
            let sx = cp(self.s, "x", x);
            let sy = cp(self.s, "y", y);
            json!({ "x": sx, "y": sy })
        };
        self.st().insert("grids", g);
        Ok(())
    }
    /// `setElevDepth(v)` (DC.132): the project's default elevation depth; null or '' clears it (back to 1000).
    pub fn set_elev_depth(&mut self, v: Option<&Value>) -> Res<()> {
        let d = crate::elevdepth::clean_elev_depth(v);
        let blank = matches!(v, None | Some(Value::Null)) || matches!(v, Some(Value::String(s)) if s.is_empty());
        if d.is_none() && !blank {
            return Err(t(
                "model.err.elevdepth",
                &[("min", F::N(crate::elevdepth::ELEV_DEPTH_MIN)), ("max", F::N(crate::elevdepth::ELEV_DEPTH_MAX))],
            ));
        }
        match d {
            Some(v) => self.st().insert("elevDepth", n(v)),
            None => self.st().remove("elevDepth"),
        }
        Ok(())
    }
    /// `setGridDepth(axis, label, v)` (DC.132): one elevation's own depth; null or '' clears it.
    pub fn set_grid_depth(&mut self, axis: &str, label: &str, v: Option<&Value>) -> Res<()> {
        let d = crate::elevdepth::clean_elev_depth(v);
        let blank = matches!(v, None | Some(Value::Null)) || matches!(v, Some(Value::String(s)) if s.is_empty());
        let st = self.st();
        let ok = arr(st.get("grids").and_then(|g| g.get(axis))).iter().any(|g| crate::js::string_of(g.get("label")) == label);
        if !ok {
            return Err(t("model.err.elevdepth-grid", &[("label", F::from(label))]));
        }
        if d.is_none() && !blank {
            return Err(t(
                "model.err.elevdepth",
                &[("min", F::N(crate::elevdepth::ELEV_DEPTH_MIN)), ("max", F::N(crate::elevdepth::ELEV_DEPTH_MAX))],
            ));
        }
        if let Some(g) = st.get_mut("grids").and_then(|g| g.get_mut(axis)).and_then(Value::as_array_mut)
            && let Some(o) = g.iter_mut().find(|x| crate::js::string_of(x.get("label")) == label)
            && let Some(m) = o.as_object_mut()
        {
            match d {
                Some(v) => {
                    m.insert("depth".into(), n(v));
                }
                None => {
                    m.remove("depth");
                }
            }
        }
        Ok(())
    }
    pub fn set_levels(&mut self, levels: Option<&Value>) -> Res<()> {
        let ls = levels.and_then(Value::as_array).ok_or_else(|| "levels.map is not a function".to_string())?;
        if ls.is_empty() {
            return Err(t0("model.err.level-keep"));
        }
        let mut names: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for l in ls.iter().take(MAX_LIST) {
            if l.is_null() {
                return Err("Cannot read properties of null (reading 'name')".into());
            }
            let name = clean_text(field(Some(l), "name"), 40);
            let z = num(field(Some(l), "z"));
            if name.is_empty() {
                return Err(t0("model.err.level-name"));
            }
            if names.contains(&name) {
                return Err(t("model.err.level-twice", &[("name", F::from(name.as_str()))]));
            }
            if !z.is_finite() || z.abs() > 1e6 {
                return Err(t0("model.err.level-z"));
            }
            names.push(name.clone());
            out.push(json!({ "name": name, "z": z }));
        }
        out.sort_by(|a, b| crate::js::ord(num(a.get("z")) - num(b.get("z"))));
        self.st().insert("levels", Value::Array(out));
        Ok(())
    }
    /// `ensurePhase(n)`.
    pub fn ensure_phase(&mut self, ph: f64) {
        let st = self.st();
        if !st.get("phases").is_some_and(Value::is_array) {
            st.insert("phases", json!([{ "n": 1, "name": "" }]));
        }
        if !truthy(st.get("numbering")) {
            st.insert("numbering", json!({ "perPhase": true }));
        }
        let phases = st.arr_mut("phases");
        if !phases.iter().any(|p| num(p.get("n")) == ph && p.get("n").is_some_and(Value::is_number)) {
            phases.push(json!({ "n": ph, "name": "" }));
            phases.sort_by(|a, b| crate::js::ord(num(a.get("n")) - num(b.get("n"))));
        }
    }
    pub fn add_phase(&mut self, name: Option<&Value>) -> Res<f64> {
        let mut mx = 0.0;
        for p in self.list("phases") {
            mx = crate::js::max(mx, num(p.get("n")));
        }
        let nn = mx + 1.0;
        if nn > MAX_PHASE {
            return Err(t("phase.err.max", &[("max", F::N(MAX_PHASE))]));
        }
        let nm = clean_text(Some(name.unwrap_or(&Value::from(""))), 40);
        self.st().arr_mut("phases").push(json!({ "n": nn, "name": nm }));
        Ok(nn)
    }
    pub fn rename_phase(&mut self, ph: Option<&Value>, name: Option<&Value>) -> Res<()> {
        let nm = clean_text(name, 40);
        let phases = self.st().arr_mut("phases");
        let p = phases.iter_mut().find(|x| strict_eq(x.get("n"), ph)).ok_or_else(|| t0("phase.err.gone"))?;
        m_of(p).insert("name".into(), Value::from(nm));
        Ok(())
    }
    pub fn remove_phase(&mut self, ph: Option<&Value>) -> Res<()> {
        let used = self.recs("members").iter().chain(self.recs("footings")).filter(|x| strict_eq(x.get("phase"), ph)).count()
            + self.list("stairs").iter().filter(|x| strict_eq(x.get("phase"), ph)).count()
            + arr(self.s.get("rc").and_then(|r| r.get("elements"))).iter().filter(|x| strict_eq(x.get("phase"), ph)).count();
        if used > 0 {
            let mut vars = vec![("n", F::N(used as f64))];
            vars.extend(fill_of("phase", ph));
            return Err(t("phase.err.used", &vars));
        }
        if self.list("phases").len() <= 1 {
            return Err(t0("phase.err.last"));
        }
        self.st().arr_mut("phases").retain(|p| !strict_eq(p.get("n"), ph));
        Ok(())
    }
    pub fn set_numbering(&mut self, o: Option<&Value>) {
        let pp = truthy(field(o, "perPhase"));
        self.st().insert("numbering", json!({ "perPhase": pp }));
    }
    pub fn add_issues(&mut self, list: Option<&Value>) -> Res<()> {
        let items = list.and_then(Value::as_array).cloned().unwrap_or_default();
        let st = self.st();
        if !st.get("issues").is_some_and(Value::is_array) {
            st.insert("issues", json!([]));
        }
        for x in items.iter().take(MAX_LIST) {
            let c = clean_issue(x).ok_or_else(|| t0("issue.err.bad"))?;
            self.st().arr_mut("issues").push(Value::Object(c));
        }
        Ok(())
    }
    pub fn set_phase_of(&mut self, refs: Option<&Value>, ph: Option<&Value>) -> Res<()> {
        let p = clean_phase(ph).ok_or_else(|| t("phase.err.number", &[("max", F::N(MAX_PHASE))]))?;
        self.ensure_phase(p);
        let ids: Vec<String> = arr(refs)
            .iter()
            .map(|r| format!("{}:{}", crate::js::string_of(field(Some(r), "kind")), crate::js::string_of(field(Some(r), "id"))))
            .collect();
        let st = self.st();
        for (key, pre) in [("members", "member:"), ("footings", "footing:")] {
            if let Some(list) = st.held_mut(key) {
                for x in list.iter_mut() {
                    let k = format!("{pre}{}", crate::js::string_of(x.get("id")));
                    if ids.contains(&k) {
                        jm_of(x).insert("phase", JVal::num(p));
                    }
                }
            }
        }
        if let Some(Value::Array(list)) = st.get_mut("stairs") {
            for x in list.iter_mut() {
                let k = format!("stair:{}", crate::js::string_of(x.get("id")));
                if ids.contains(&k) {
                    m_of(x).insert("phase".into(), n(p));
                }
            }
        }
        if let Some(Value::Array(list)) = st.get_mut("rc").and_then(|r| r.as_object_mut()).and_then(|o| o.get_mut("elements")) {
            for x in list.iter_mut() {
                let k = format!("rc:{}", crate::js::string_of(x.get("id")));
                if ids.contains(&k) {
                    m_of(x).insert("phase".into(), n(p));
                }
            }
        }
        Ok(())
    }

    pub fn add_member(&mut self, m: Option<&Value>) -> Res<Value> {
        let ty = if includes(&MEMBER_TYPES, field(m, "type")) {
            field(m, "type").and_then(Value::as_str).unwrap_or("beam").to_string()
        } else {
            "beam".into()
        };
        let (dp, dmat, dpos) = defaults_for(&ty);
        let id = self.next_id("m");
        let or_d = |k: &str, d: &str| match field(m, k) {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => Value::from(d),
        };
        let start = vec3(field(m, "start"))?;
        let end = vec3(field(m, "end"))?;
        let rot = {
            let v = match field(m, "rotation") {
                None | Some(Value::Null) => 0.0,
                Some(v) => num(Some(v)),
            };
            if v == 0.0 || v.is_nan() { 0.0 } else { v }
        };
        let name = clean_text(Some(crate::js::nullish(field(m, "name"), &Value::from(""))), 40);
        let phase = clean_phase(field(m, "phase")).unwrap_or(1.0);
        let mut mem = Map::new();
        mem.insert("id".into(), Value::from(id.clone()));
        mem.insert("type".into(), Value::from(ty));
        mem.insert("profile".into(), or_d("profile", dp));
        mem.insert("material".into(), or_d("material", dmat));
        mem.insert("start".into(), start);
        mem.insert("end".into(), end);
        mem.insert("rotation".into(), n(rot));
        mem.insert("position".into(), or_d("position", dpos));
        mem.insert("name".into(), Value::from(name));
        mem.insert("cuts".into(), json!([]));
        mem.insert("holes".into(), json!([]));
        mem.insert("phase".into(), n(phase));
        // 0.8 round 3 (EG.6): a piece of a placed framing panel; 0.13 FX.745: `<plant id>:<key>`, a member a plant
        // steel record made
        if let Some(p) = field(m, "panel").filter(|v| truthy(Some(*v))) {
            let v = clean_text(Some(p), 40);
            mem.insert("panel".into(), Value::from(v));
        }
        if let Some(g) = field(m, "gen").filter(|v| truthy(Some(*v))) {
            let v = clean_text(Some(g), 60);
            mem.insert("gen".into(), Value::from(v));
        }
        shape_fields(&mut mem, m.unwrap_or(&Value::Null));
        if let Some(a) = mem.get("attach").and_then(Value::as_str).map(str::to_string)
            && !self.recs("members").iter().any(|x| strict_eq(x.get("id"), Some(&Value::from(a.as_str()))))
        {
            mem.remove("attach");
        }
        let custom = self.profiles();
        check_member(&mut mem, &custom)?;
        self.ensure_phase(phase);
        self.st().members_mut().push(JVal::Obj(JObj::from_map_owned(mem)));
        Ok(Value::from(id))
    }
    pub fn update_member(&mut self, id: Option<&Value>, patch: Option<&Value>) -> Res<()> {
        let custom = self.profiles();
        let idx = self.recs("members").iter().position(|x| strict_eq(x.get("id"), id)).ok_or_else(|| t0("model.err.member-gone"))?;
        let cur = self.recs("members").get(idx).map_or(Value::Null, JVal::to_value);
        let mut next = spread(Some(&cur), patch);
        next.remove("rigid");
        if truthy(field(patch, "start")) {
            next.insert("start".into(), vec3(field(patch, "start"))?);
        }
        if truthy(field(patch, "end")) {
            next.insert("end".into(), vec3(field(patch, "end"))?);
        }
        if field(patch, "name").is_some() {
            next.insert("name".into(), Value::from(clean_text(field(patch, "name"), 40)));
        }
        if field(patch, "rotation").is_some() {
            next.insert("rotation".into(), n(num(field(patch, "rotation"))));
        }
        if field(patch, "noLift").is_some() {
            // FX.1099: only `true` keeps it
            if field(patch, "noLift") == Some(&Value::Bool(true)) {
                next.insert("noLift".into(), Value::from(true));
            } else {
                next.remove("noLift");
            }
        }
        let mut ph = None;
        if field(patch, "phase").is_some() {
            let p = clean_phase(field(patch, "phase"));
            match p {
                Some(p) => {
                    next.insert("phase".into(), n(p));
                    ph = Some(p);
                }
                None => {
                    return Err(t("phase.err.number", &[("max", F::N(MAX_PHASE))]));
                }
            }
        }
        if let Some(p) = ph {
            self.ensure_phase(p);
        }
        let reshaped = !field(patch, "rigid").is_some_and(|v| truthy(Some(v)))
            && (field(patch, "outline").is_some() || (field(patch, "profile").is_some() && field(patch, "profile") != cur.get("profile")));
        check_member(&mut next, &custom)?;
        for k in ["outline", "attach", "weld", "builtup", "role", "asmAs", "noLift"] {
            if next.get(k).is_none_or(Value::is_null) {
                next.remove(k);
            }
        }
        let role = next.get("role").cloned();
        let attach = next.get("attach").cloned();
        if let Some(list) = self.st().held_mut("members")
            && let Some(m) = list.get_mut(idx)
        {
            let mm = jm_of(m);
            for k in ["outline", "attach", "weld", "builtup", "role", "asmAs", "noLift"] {
                mm.0.retain(|(key, _)| key.as_str() != k);
            }
            for (k, v) in next {
                mm.insert(JStr::from_string(k), JVal::from(v));
            }
        }
        if reshaped && role.is_some() {
            let main =
                attach.and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| id.and_then(Value::as_str).unwrap_or("").to_string());
            if let Some(list) = self.st().held_mut("members")
                && let Some(m) = list.iter_mut().find(|x| strict_eq(x.get("id"), Some(&Value::from(main.as_str()))))
            {
                jm_of(m).0.retain(|(key, _)| key.as_str() != "builtup");
            }
        }
        Ok(())
    }
    /// `setAttach(ids, mainId, weld)` (FX.852): welds members to a main one (one assembly), or takes them out of theirs.
    pub fn set_attach(&mut self, ids: Option<&Value>, main_id: Option<&Value>, weld: Option<f64>) -> Res<()> {
        let main_str = main_id.and_then(Value::as_str).map(str::to_string);
        let ids_str: Vec<String> = arr(ids).iter().filter(|v| truthy(Some(*v))).map(|v| crate::js::string_of(Some(v))).collect();
        let weld = weld.unwrap_or(0.0);
        if let Some(mid) = &main_str
            && !self.recs("members").iter().any(|m| crate::js::s(m.get("id")) == mid)
        {
            return Err(t0("model.err.member-gone"));
        }
        if let Some(mid) = &main_str
            && let Some(list) = self.st().held_mut("members")
            && let Some(m) = list.iter_mut().find(|x| strict_eq(x.get("id"), Some(&Value::from(mid.as_str()))))
        {
            let mm = jm_of(m);
            for k in ["attach", "weld"] {
                mm.0.retain(|(key, _)| key.as_str() != k);
            }
        }
        let mut drop_builtup: Vec<String> = Vec::new();
        let st = self.st();
        if let Some(list) = st.held_mut("members") {
            let n = list.len();
            for i in 0..n {
                let (mid, att, has_role) = match list.get(i) {
                    Some(m) => (
                        crate::js::s(m.get("id")).to_string(),
                        m.get("attach").and_then(Jsv::js_str).map(str::to_string),
                        m.get("role").is_some_and(|v| !v.js_null()),
                    ),
                    None => continue,
                };
                if !ids_str.contains(&mid) || main_str.as_ref() == Some(&mid) {
                    continue;
                }
                if let Some(main_id) = &main_str {
                    if let Some(m) = list.get_mut(i) {
                        let mm = jm_of(m);
                        mm.insert(JStr::S("attach"), JVal::Str(JStr::from_string(main_id.clone())));
                        if weld > 0.0 {
                            mm.insert(JStr::S("weld"), JVal::num(weld));
                        } else {
                            mm.0.retain(|(k, _)| k.as_str() != "weld");
                        }
                    }
                } else {
                    if let Some(a) = att
                        && has_role
                    {
                        drop_builtup.push(a);
                    }
                    if let Some(m) = list.get_mut(i) {
                        let mm = jm_of(m);
                        for k in ["attach", "weld", "role", "builtup"] {
                            mm.0.retain(|(key, _)| key.as_str() != k);
                        }
                    }
                }
            }
            for target in drop_builtup {
                if let Some(m) = list.iter_mut().find(|x| strict_eq(x.get("id"), Some(&Value::from(target.as_str())))) {
                    jm_of(m).0.retain(|(k, _)| k.as_str() != "builtup");
                }
            }
            if let Some(main_id) = &main_str {
                for m in list.iter_mut() {
                    let att = m.get("attach").and_then(Jsv::js_str).map(str::to_string);
                    if let Some(att) = att
                        && ids_str.contains(&att)
                    {
                        jm_of(m).insert(JStr::S("attach"), JVal::Str(JStr::from_string(main_id.clone())));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn remove_members(&mut self, ids: Option<&Value>) {
        let set = arr(ids).to_vec();
        let st = self.st();
        st.members_mut().retain(|m| !set_has(&set, m.get("id")));
        for m in st.members_mut() {
            let lost = m.get("attach").is_some_and(|a| set_has(&set, Some(a)));
            if lost {
                let mm = jm_of(m);
                for k in ["attach", "weld", "role"] {
                    mm.0.retain(|(key, _)| key.as_str() != k);
                }
            }
        }
        st.connections_mut().retain(|c| !members_of_v(c).iter().any(|id| set_has(&set, *id)));
    }
    pub fn add_hole(&mut self, member: Option<&Value>, h: Option<&Value>) -> Res<Value> {
        let idx = self.recs("members").iter().position(|x| strict_eq(x.get("id"), member)).ok_or_else(|| t0("model.err.member-gone"))?;
        let mut hole = h.and_then(clean_hole_s).ok_or_else(|| t0("model.err.hole"))?;
        let id = self.next_id("h");
        hole.insert("id", JVal::from(id.clone()));
        if let Some(list) = self.st().held_mut("members")
            && let Some(m) = list.get_mut(idx)
        {
            jarr_mut(jm_of(m), "holes").push(JVal::Obj(hole));
        }
        Ok(Value::from(id))
    }
    pub fn remove_hole(&mut self, member: Option<&Value>, hole: Option<&Value>) {
        if let Some(list) = self.st().held_mut("members")
            && let Some(m) = list.iter_mut().find(|x| strict_eq(x.get("id"), member))
        {
            jarr_mut(jm_of(m), "holes").retain(|h| !strict_eq(h.get("id"), hole));
        }
    }
    pub fn add_cut(&mut self, member: Option<&Value>, c: Option<&Value>) -> Res<Value> {
        let idx = self.recs("members").iter().position(|x| strict_eq(x.get("id"), member)).ok_or_else(|| t0("model.err.member-gone"))?;
        let mut cut = c.and_then(clean_cut_s).ok_or_else(|| t0("model.err.cope"))?;
        let id = self.next_id("k");
        cut.insert("id", JVal::from(id.clone()));
        if let Some(list) = self.st().held_mut("members")
            && let Some(m) = list.get_mut(idx)
        {
            jarr_mut(jm_of(m), "cuts").push(JVal::Obj(cut));
        }
        Ok(Value::from(id))
    }
    pub fn remove_cut(&mut self, member: Option<&Value>, cut: Option<&Value>) {
        if let Some(list) = self.st().held_mut("members")
            && let Some(m) = list.iter_mut().find(|x| strict_eq(x.get("id"), member))
        {
            jarr_mut(jm_of(m), "cuts").retain(|h| !strict_eq(h.get("id"), cut));
        }
    }

    pub fn add_connection(&mut self, c: Option<&Value>) -> Res<Value> {
        self.add_connection_in(c, None)
    }

    /// [`Tx::add_connection`] checking against `idx` (what is taken, the members) instead of scanning the lists: the same
    /// decisions, for pasting thousands at once; `idx` learns the new one.
    pub fn add_connection_in(&mut self, c: Option<&Value>, idx: Option<&mut ConnIndex>) -> Res<Value> {
        let id = self.next_id("j");
        let ty = field(c, "type");
        let params_with = |kind: &str| -> Value {
            let base = defaults_of(kind).unwrap_or(Value::Null);
            let extra = field(c, "params").filter(|v| truthy(Some(v)));
            Value::Object(spread(Some(&base), extra))
        };
        let conns = self.recs("connections");
        let mut o = Map::new();
        let cv = c.cloned().unwrap_or(Value::Null);
        if is_beam_end_v(&cv) {
            let taken = match idx.as_deref() {
                Some(ix) => ix.beam_end_taken(field(c, "beam"), field(c, "end")),
                None => conns
                    .iter()
                    .any(|x| is_beam_end_v(x) && strict_eq(x.get("beam"), field(c, "beam")) && strict_eq(x.get("end"), field(c, "end"))),
            };
            if taken {
                return Err(t0("model.err.end-taken"));
            }
            let kind = ty.and_then(Value::as_str).unwrap_or("");
            o.insert("id".into(), Value::from(id.clone()));
            o.insert("type".into(), Value::from(kind));
            if let Some(b) = field(c, "beam") {
                o.insert("beam".into(), b.clone());
            }
            o.insert("end".into(), Value::from(if field(c, "end").and_then(Value::as_str) == Some("start") { "start" } else { "end" }));
            if let Some(b) = field(c, "column") {
                o.insert("column".into(), b.clone());
            }
            o.insert("params".into(), params_with(kind));
        } else if ty.and_then(Value::as_str) == Some("baseplate") {
            let taken = match idx.as_deref() {
                Some(ix) => ix.base_taken(field(c, "column")),
                None => conns
                    .iter()
                    .any(|x| x.get("type").and_then(JVal::as_str) == Some("baseplate") && strict_eq(x.get("column"), field(c, "column"))),
            };
            if taken {
                return Err(t0("model.err.base-taken"));
            }
            o.insert("id".into(), Value::from(id.clone()));
            o.insert("type".into(), Value::from("baseplate"));
            if let Some(b) = field(c, "column") {
                o.insert("column".into(), b.clone());
            }
            o.insert("params".into(), params_with("baseplate"));
        } else if ty.and_then(Value::as_str) == Some("splice") {
            let ms = self.recs("members");
            let (a, b) = (field(c, "a"), field(c, "b"));
            let has_m = |v: Option<&Value>| match idx.as_deref() {
                Some(ix) => ix.member_type(v).is_some(),
                None => ms.iter().any(|m| strict_eq(m.get("id"), v)),
            };
            if !has_m(a) || !has_m(b) || strict_eq(a, b) {
                return Err(t0("model.err.conn-gone"));
            }
            let a_end = if field(c, "aEnd").and_then(Value::as_str) == Some("start") { "start" } else { "end" };
            let a_end_v = Value::from(a_end);
            let taken = match idx.as_deref() {
                Some(ix) => ix.splice_taken(a, Some(&a_end_v), b),
                None => conns.iter().any(|x| {
                    x.get("type").and_then(JVal::as_str) == Some("splice")
                        && ((strict_eq(x.get("a"), a) && strict_eq(x.get("aEnd"), Some(&a_end_v)))
                            || (strict_eq(x.get("a"), b) && strict_eq(x.get("b"), a))
                            || (strict_eq(x.get("a"), a) && strict_eq(x.get("b"), b)))
                }),
            };
            if taken {
                return Err(t0("model.err.splice-taken"));
            }
            o.insert("id".into(), Value::from(id.clone()));
            o.insert("type".into(), Value::from("splice"));
            if let Some(v) = a {
                o.insert("a".into(), v.clone());
            }
            o.insert("aEnd".into(), a_end_v);
            if let Some(v) = b {
                o.insert("b".into(), v.clone());
            }
            o.insert("params".into(), params_with("splice"));
        } else if ty.and_then(Value::as_str) == Some("gusset") {
            let ms = self.recs("members");
            let (br, sp) = (field(c, "brace"), field(c, "support"));
            let (br_type, sp_ok) = match idx.as_deref() {
                Some(ix) => (ix.member_type(br).map(|t| t.to_string()), ix.member_type(sp).is_some()),
                None => (
                    ms.iter()
                        .find(|m| strict_eq(m.get("id"), br))
                        .map(|m| m.get("type").and_then(JVal::as_str).unwrap_or("\u{0}").to_string()),
                    ms.iter().any(|m| strict_eq(m.get("id"), sp)),
                ),
            };
            if br_type.as_deref() != Some("brace") || !sp_ok || strict_eq(br, sp) {
                return Err(t0("model.err.conn-gone"));
            }
            let end = if field(c, "end").and_then(Value::as_str) == Some("start") { "start" } else { "end" };
            let end_v = Value::from(end);
            let taken = match idx.as_deref() {
                Some(ix) => ix.gusset_taken(br, Some(&end_v)),
                None => conns.iter().any(|x| {
                    x.get("type").and_then(JVal::as_str) == Some("gusset")
                        && strict_eq(x.get("brace"), br)
                        && strict_eq(x.get("end"), Some(&end_v))
                }),
            };
            if taken {
                return Err(t0("model.err.end-taken"));
            }
            o.insert("id".into(), Value::from(id.clone()));
            o.insert("type".into(), Value::from("gusset"));
            if let Some(v) = br {
                o.insert("brace".into(), v.clone());
            }
            o.insert("end".into(), end_v);
            if let Some(v) = sp {
                o.insert("support".into(), v.clone());
            }
            o.insert("params".into(), params_with("gusset"));
        } else if ty.and_then(Value::as_str) == Some("mitre") {
            let ms = self.recs("members");
            let (a, b) = (field(c, "a"), field(c, "b"));
            let has_m = |v: Option<&Value>| match idx.as_deref() {
                Some(ix) => ix.member_type(v).is_some(),
                None => ms.iter().any(|m| strict_eq(m.get("id"), v)),
            };
            if !has_m(a) || !has_m(b) || strict_eq(a, b) {
                return Err(t0("model.err.conn-gone"));
            }
            let a_end = if field(c, "aEnd").and_then(Value::as_str) == Some("start") { "start" } else { "end" };
            let b_end = if field(c, "bEnd").and_then(Value::as_str) == Some("start") { "start" } else { "end" };
            let (a_end_v, b_end_v) = (Value::from(a_end), Value::from(b_end));
            // the ends any existing mitre takes: each new end is refused when it is one of them
            let taken = conns.iter().any(|x| {
                x.get("type").and_then(JVal::as_str) == Some("mitre")
                    && [("a", "aEnd"), ("b", "bEnd")].iter().any(|&(idk, endk)| {
                        let xe = x.get(endk);
                        (strict_eq(x.get(idk), a) && strict_eq(xe, Some(&a_end_v)))
                            || (strict_eq(x.get(idk), b) && strict_eq(xe, Some(&b_end_v)))
                    })
            });
            if taken {
                return Err(t0("model.err.end-taken"));
            }
            o.insert("id".into(), Value::from(id.clone()));
            o.insert("type".into(), Value::from("mitre"));
            if let Some(v) = a {
                o.insert("a".into(), v.clone());
            }
            o.insert("aEnd".into(), a_end_v);
            if let Some(v) = b {
                o.insert("b".into(), v.clone());
            }
            o.insert("bEnd".into(), b_end_v);
            o.insert("params".into(), params_with("mitre"));
        } else {
            return Err(t0("model.err.conn-unknown"));
        }
        let made = Value::Object(o);
        if let Some(ix) = idx {
            ix.learn(&made);
        }
        self.st().connections_mut().push(JVal::from(made));
        Ok(Value::from(id))
    }
    /// `addTemplate(tpl)` (0.14 MW.502): keeps a connection template in the project; returns its id.
    pub fn add_template(&mut self, tpl: Option<&Value>) -> Res<String> {
        let c = crate::conn_templates::clean_template(tpl.unwrap_or(&Value::Null)).ok_or_else(|| t0("model.err.template"))?;
        let list = arr(self.s.get("connTemplates")).to_vec();
        let ty = c.get("type").and_then(Value::as_str).unwrap_or("");
        let name = c.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase();
        let had = list.iter().find(|x| {
            let lower = x.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase();
            x.get("type").and_then(Value::as_str) == Some(ty) && lower == name
        });
        if had.is_none() && list.len() >= crate::conn_templates::MAX_TEMPLATES {
            return Err(t0("model.err.template"));
        }
        let id = match had.and_then(|h| h.get("id")).and_then(Value::as_str) {
            Some(s) => s.to_string(),
            None => self.next_id("t"),
        };
        let mut with_id = c;
        if let Some(m) = with_id.as_object_mut() {
            m.insert("id".into(), Value::from(id.clone()));
        }
        let next = crate::conn_templates::with_template(&Value::Array(list), &with_id);
        self.st().insert("connTemplates", next);
        Ok(id)
    }
    /// `removeTemplate(id)`.
    pub fn remove_template(&mut self, id: &str) {
        let kept: Vec<Value> =
            arr(self.s.get("connTemplates")).iter().filter(|x| x.get("id").and_then(Value::as_str) != Some(id)).cloned().collect();
        self.st().insert("connTemplates", Value::Array(kept));
    }
    pub fn update_connection(&mut self, id: Option<&Value>, params: Option<&Value>) -> Res<()> {
        let idx = self.recs("connections").iter().position(|x| strict_eq(x.get("id"), id)).ok_or_else(|| t0("model.err.conn-gone"))?;
        let cur = self.recs("connections").get(idx).map_or(Value::Null, JVal::to_value);
        let mut next = spread(cur.get("params"), None);
        for (k, v) in entries(params) {
            let Some(old) = next.get(&k) else { continue };
            if old.is_number() {
                let x = num(Some(&v));
                if !x.is_finite() || x < 0.0 || x > 10000.0 {
                    return Err(t("model.err.param-mm", &[("name", F::from(k.as_str()))]));
                }
                next.insert(k, n(x));
            } else {
                next.insert(k, Value::from(clean_text(Some(&v), 30)));
            }
        }
        if let Some(list) = self.st().held_mut("connections")
            && let Some(c) = list.get_mut(idx)
        {
            jm_of(c).insert("params", JVal::Obj(JObj::from_map_owned(next)));
        }
        Ok(())
    }
    pub fn remove_connections(&mut self, ids: Option<&Value>) {
        let set = arr(ids).to_vec();
        self.st().connections_mut().retain(|c| !set_has(&set, c.get("id")));
    }

    fn footing_input(base: &Value, f: Option<&Value>) -> Value {
        let mut m = spread(Some(base), f);
        let sub = |k: &str| {
            let extra = field(f, k).filter(|v| truthy(Some(v)));
            Value::Object(spread(base.get(k), extra))
        };
        m.insert("mat".into(), sub("mat"));
        m.insert("starters".into(), sub("starters"));
        Value::Object(m)
    }
    pub fn add_footing(&mut self, f: Option<&Value>) -> Res<Value> {
        let id = self.next_id("f");
        if f.is_none_or(Value::is_null) {
            return Err(format!("Cannot read properties of {} (reading 'mat')", if f.is_none() { "undefined" } else { "null" }));
        }
        let r = clean_footing(&Self::footing_input(&footing_defaults(), f))?;
        let phase = clean_phase(field(f, "phase")).unwrap_or(1.0);
        self.ensure_phase(phase);
        let mut o = Map::new();
        o.insert("id".into(), Value::from(id.clone()));
        o.extend(r.fields());
        o.insert("phase".into(), n(phase));
        self.st().footings_mut().push(JVal::Obj(JObj::from_map_owned(o)));
        Ok(Value::from(id))
    }
    pub fn update_footing(&mut self, id: Option<&Value>, patch: Option<&Value>) -> Res<()> {
        let i = self.recs("footings").iter().position(|x| strict_eq(x.get("id"), id)).ok_or_else(|| t0("model.err.footing-gone"))?;
        let f = self.recs("footings").get(i).map_or(Value::Null, JVal::to_value);
        let r = clean_footing(&Self::footing_input(&f, patch))?;
        let phase = if field(patch, "phase").is_some() {
            clean_phase(field(patch, "phase"))
        } else {
            Some(crate::js::or(num(f.get("phase")), 1.0))
        };
        let phase = phase.ok_or_else(|| t("phase.err.number", &[("max", F::N(MAX_PHASE))]))?;
        self.ensure_phase(phase);
        let mut o = Map::new();
        o.insert("id".into(), id.cloned().unwrap_or(Value::Null));
        o.extend(r.fields());
        o.insert("phase".into(), n(phase));
        if let Some(slot) = self.st().footings_mut().get_mut(i) {
            *slot = JVal::Obj(JObj::from_map_owned(o));
        }
        Ok(())
    }
    pub fn remove_footings(&mut self, ids: Option<&Value>) {
        let set = arr(ids).to_vec();
        self.st().footings_mut().retain(|c| !set_has(&set, c.get("id")));
    }
    // ---- reinforced concrete (0.9 RC.1, rc-detail.js) ----
    /// The `rc` record, made with the defaults when the state has none (rcState).
    fn rc_json(&self) -> Value {
        match self.s.get("rc") {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => json!({ "settings": crate::rc::elements::clean_settings(None), "elements": [], "loose": [] }),
        }
    }
    /// `dropRcIfEmpty()`: an `rc` with no elements, no loose bars and nothing touched is taken away.
    fn drop_rc_if_empty(&mut self) {
        let empty = match self.s.get("rc") {
            Some(r) if truthy(Some(r)) => arr(r.get("elements")).is_empty() && arr(r.get("loose")).is_empty() && !truthy(r.get("touched")),
            _ => false,
        };
        if empty {
            self.s.remove("rc");
        }
    }
    fn rc_bar_ok(n: &str) -> bool {
        !crate::rc_detail::bar_of(n).is_null()
    }
    /// `addRc(e)`: a cleaned concrete element with a new `r` id and phase; its id.
    pub fn add_rc(&mut self, e: Option<&Value>) -> Res<Value> {
        let mut rc = self.rc_json();
        if arr(rc.get("elements")).len() >= crate::rc_detail::MAX_ELEMENTS {
            return Err(t("rc.err.too-many", &[("n", F::N(crate::rc_detail::MAX_ELEMENTS as f64))]));
        }
        let r = crate::rc::elements::clean_element(e.unwrap_or(&Value::Null), &Self::rc_bar_ok);
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(crate::rc_detail::err_text(&r));
        }
        let phase = clean_phase(field(e, "phase")).unwrap_or(1.0);
        self.ensure_phase(phase);
        let id = self.next_id("r");
        let mut rec = Map::new();
        rec.insert("id".into(), Value::from(id.clone()));
        rec.insert("phase".into(), n(phase));
        if let Some(o) = r.get("element").and_then(Value::as_object) {
            for (k, v) in o {
                rec.insert(k.clone(), v.clone());
            }
        }
        if let Some(list) = rc.get_mut("elements").and_then(Value::as_array_mut) {
            list.push(Value::Object(rec));
        }
        self.s.insert("rc", rc);
        Ok(Value::from(id))
    }
    /// `updateRc(id, patch)`: the element with the patch merged in, cleaned; phase changed only when patched.
    pub fn update_rc(&mut self, id: Option<&Value>, patch: Option<&Value>) -> Res<()> {
        let mut rc = self.rc_json();
        let Some(i) = arr(rc.get("elements")).iter().position(|x| strict_eq(x.get("id"), id)) else {
            return Err(t0("rc.err.gone"));
        };
        let cur = arr(rc.get("elements")).get(i).cloned().unwrap_or(Value::Null);
        let merged = crate::rc_detail::merge_into(&cur, patch.unwrap_or(&Value::Null));
        let r = crate::rc::elements::clean_element(&merged, &Self::rc_bar_ok);
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(crate::rc_detail::err_text(&r));
        }
        let phase = if field(patch, "phase").is_some() {
            clean_phase(field(patch, "phase"))
        } else {
            Some(crate::js::or(num(cur.get("phase")), 1.0))
        };
        let phase = phase.ok_or_else(|| t("phase.err.number", &[("max", F::N(MAX_PHASE))]))?;
        self.ensure_phase(phase);
        let mut rec = Map::new();
        rec.insert("id".into(), id.cloned().unwrap_or(Value::Null));
        rec.insert("phase".into(), n(phase));
        if let Some(o) = r.get("element").and_then(Value::as_object) {
            for (k, v) in o {
                rec.insert(k.clone(), v.clone());
            }
        }
        if let Some(list) = rc.get_mut("elements").and_then(Value::as_array_mut)
            && let Some(slot) = list.get_mut(i)
        {
            *slot = Value::Object(rec);
        }
        self.s.insert("rc", rc);
        Ok(())
    }
    /// `removeRc(ids)`.
    pub fn remove_rc(&mut self, ids: Option<&Value>) {
        if !truthy(self.s.get("rc")) || arr(ids).is_empty() {
            return;
        }
        let set = arr(ids).to_vec();
        let mut rc = self.rc_json();
        if let Some(list) = rc.get_mut("elements").and_then(Value::as_array_mut) {
            list.retain(|x| !set_has(&set, x.get("id")));
        }
        self.s.insert("rc", rc);
        self.drop_rc_if_empty();
    }
    /// `saveMeshType(type)` (MW.407): a mesh sheet type kept with the structure (same name replaces), at most 100.
    pub fn save_mesh_type(&mut self, ty: Option<&Value>) -> Res<()> {
        let mut rc = self.rc_json();
        let r = crate::rc::mesh::clean_sheet_type(ty.unwrap_or(&Value::Null));
        let name = r.get("type").and_then(|t| t.get("name")).and_then(Value::as_str).unwrap_or("").to_string();
        if r.get("ok").and_then(Value::as_bool) != Some(true) || name.is_empty() {
            let code = r.get("code").and_then(Value::as_str).unwrap_or("mesh-type");
            return Err(crate::rc_detail::rc_err_text(code, r.get("vars")));
        }
        let mut mt: Vec<Value> =
            arr(rc.get("meshTypes")).iter().filter(|x| x.get("name").and_then(Value::as_str) != Some(name.as_str())).cloned().collect();
        if let Some(t) = r.get("type") {
            mt.push(t.clone());
        }
        mt.truncate(100);
        rc["meshTypes"] = Value::Array(mt);
        rc["touched"] = json!(true);
        self.s.insert("rc", rc);
        Ok(())
    }
    /// `deleteMeshType(name)`: taken away; the key goes when none is left.
    pub fn delete_mesh_type(&mut self, name: Option<&Value>) {
        let mut rc = self.rc_json();
        let nm = crate::js::string_of(name);
        let mt: Vec<Value> =
            arr(rc.get("meshTypes")).iter().filter(|x| x.get("name").and_then(Value::as_str) != Some(nm.as_str())).cloned().collect();
        if mt.is_empty() {
            if let Some(o) = rc.as_object_mut() {
                o.remove("meshTypes");
            }
        } else {
            rc["meshTypes"] = Value::Array(mt);
        }
        rc["touched"] = json!(true);
        self.s.insert("rc", rc);
    }
    /// `setRcSettings(patch)`: the settings cleaned over the current ones; the structure is touched.
    pub fn set_rc_settings(&mut self, patch: Option<&Value>) {
        let mut rc = self.rc_json();
        let next = Value::Object(spread(rc.get("settings"), patch));
        rc["settings"] = crate::rc::elements::clean_settings(Some(&next));
        rc["touched"] = json!(true);
        self.s.insert("rc", rc);
    }
    /// `addLoose(list)`: loose bars (already checked by cleanRc / the importer) with new `x` ids.
    pub fn add_loose(&mut self, list: Option<&Value>) -> Value {
        let mut rc = self.rc_json();
        let mut ids: Vec<Value> = Vec::new();
        for b in arr(list) {
            let id = self.next_id("x");
            let mut rec = Map::new();
            rec.insert("id".into(), Value::from(id.clone()));
            if let Some(o) = b.as_object() {
                for (k, v) in o {
                    rec.insert(k.clone(), v.clone());
                }
            }
            if let Some(l) = rc.get_mut("loose").and_then(Value::as_array_mut) {
                l.push(Value::Object(rec));
            }
            ids.push(Value::from(id));
        }
        self.s.insert("rc", rc);
        Value::Array(ids)
    }
    /// `removeLoose(ids = null)`: those ids, or every loose bar when the argument is absent or null.
    pub fn remove_loose(&mut self, ids: Option<&Value>) {
        if !truthy(self.s.get("rc")) {
            return;
        }
        let mut rc = self.rc_json();
        if ids.is_some_and(|v| truthy(Some(v))) {
            let set = arr(ids).to_vec();
            if let Some(l) = rc.get_mut("loose").and_then(Value::as_array_mut) {
                l.retain(|b| !set_has(&set, b.get("id")));
            }
        } else {
            rc["loose"] = json!([]);
        }
        self.s.insert("rc", rc);
        self.drop_rc_if_empty();
    }
    fn stair_input(base: &Value, x: Option<&Value>) -> Value {
        let mut m = spread(Some(base), x);
        let extra = field(x, "tread").filter(|v| truthy(Some(v)));
        m.insert("tread".into(), Value::Object(spread(base.get("tread"), extra)));
        Value::Object(m)
    }
    pub fn add_stair(&mut self, x: Option<&Value>) -> Res<Value> {
        let id = self.next_id("s");
        if x.is_none_or(Value::is_null) {
            return Err(format!("Cannot read properties of {} (reading 'tread')", if x.is_none() { "undefined" } else { "null" }));
        }
        let r = clean_stair_value(&Self::stair_input(&stair_defaults(), x)).map_err(|e| t("stair.err.field", &[("name", F::from(e))]))?;
        let phase = clean_phase(field(x, "phase")).unwrap_or(1.0);
        self.ensure_phase(phase);
        let st = self.st();
        if !st.get("stairs").is_some_and(Value::is_array) {
            st.insert("stairs", json!([]));
        }
        let mut o = Map::new();
        o.insert("id".into(), Value::from(id.clone()));
        if let Value::Object(m) = r {
            o.extend(m);
        }
        o.insert("phase".into(), n(phase));
        self.st().arr_mut("stairs").push(Value::Object(o));
        Ok(Value::from(id))
    }
    pub fn update_stair(&mut self, id: Option<&Value>, patch: Option<&Value>) -> Res<()> {
        let i = self.list("stairs").iter().position(|x| strict_eq(x.get("id"), id)).ok_or_else(|| t0("stair.err.gone"))?;
        let x = self.list("stairs").get(i).cloned().unwrap_or(Value::Null);
        let r = clean_stair_value(&Self::stair_input(&x, patch)).map_err(|e| t("stair.err.field", &[("name", F::from(e))]))?;
        let phase = if field(patch, "phase").is_some() {
            clean_phase(field(patch, "phase"))
        } else {
            Some(crate::js::or(num(x.get("phase")), 1.0))
        };
        let phase = phase.ok_or_else(|| t("phase.err.number", &[("max", F::N(MAX_PHASE))]))?;
        self.ensure_phase(phase);
        let mut o = Map::new();
        o.insert("id".into(), id.cloned().unwrap_or(Value::Null));
        if let Value::Object(m) = r {
            o.extend(m);
        }
        o.insert("phase".into(), n(phase));
        if let Some(slot) = self.st().arr_mut("stairs").get_mut(i) {
            *slot = Value::Object(o);
        }
        Ok(())
    }
    pub fn add_bolt(&mut self, b: Option<&Value>) -> Res<Value> {
        let c = b.and_then(clean_bolt).ok_or_else(|| t0("model.err.bolt"))?;
        let st = self.st();
        if !st.get("bolts").is_some_and(Value::is_array) {
            st.insert("bolts", json!([]));
        }
        let id = self.next_id("k");
        let mut o = Map::new();
        o.insert("id".into(), Value::from(id.clone()));
        o.extend(c);
        self.st().arr_mut("bolts").push(Value::Object(o));
        Ok(Value::from(id))
    }
    pub fn remove_bolts(&mut self, ids: Option<&Value>) {
        let set = ids.filter(|v| truthy(Some(v))).map(|v| arr(Some(v)).to_vec());
        let st = self.st();
        match set {
            Some(set) => {
                let keep: Vec<Value> = arr(st.get("bolts")).iter().filter(|b| !set_has(&set, b.get("id"))).cloned().collect();
                st.insert("bolts", Value::Array(keep));
            }
            None => {
                st.insert("bolts", json!([]));
            }
        }
    }
    pub fn remove_stairs(&mut self, ids: Option<&Value>) {
        let set = arr(ids).to_vec();
        let st = self.st();
        let keep: Vec<Value> = arr(st.get("stairs")).iter().filter(|x| !set_has(&set, x.get("id"))).cloned().collect();
        st.insert("stairs", Value::Array(keep));
    }
    pub fn add_profile(&mut self, p: Option<&Value>) -> Res<()> {
        let r = clean_custom(p.unwrap_or(&Value::Null), false)?;
        let name = upper(s(r.get("name")));
        if self.list("profiles").iter().any(|x| upper(s(x.get("name"))) == name) {
            return Err(t("model.err.profile-taken", &[("name", F::from(s(r.get("name"))))]));
        }
        self.st().arr_mut("profiles").push(r);
        Ok(())
    }
    /// `dropBuiltup(mainId)` (FX.852): the sizes a tapered beam was made from are forgotten; the plates and their
    /// assembly stay.
    pub fn drop_builtup(&mut self, main_id: Option<&Value>) {
        if let Some(list) = self.st().held_mut("members")
            && let Some(m) = list.iter_mut().find(|x| strict_eq(x.get("id"), main_id))
            && m.get("builtup").is_some_and(|b| truthy(Some(b)))
        {
            jm_of(m).0.retain(|(k, _)| k.as_str() != "builtup");
        }
    }

    // ---- 0.14 MW.659: weld execution class and treatment, spot welds (weld-list.js) ----
    /// `_weldQc(fn)`: changes a copy of the record, cleans it and keeps it (or takes it out when it says nothing).
    /// A stored record that is not an object is treated as no record (a script-made state; the JS throws on it).
    fn weld_qc_edit(&mut self, f: impl FnOnce(&mut Map<String, Value>)) {
        let mut q = match self.s.get("weldQc") {
            Some(Value::Object(m)) => m.clone(),
            _ => Map::new(),
        };
        f(&mut q);
        match clean_weld_qc(&Value::Object(q)) {
            Some(c) => {
                self.st().insert("weldQc", c);
            }
            None => self.st().remove("weldQc"),
        }
    }
    /// `setWeldClass(cls)`: the project's execution class (`''` = not said).
    pub fn set_weld_class(&mut self, cls: Option<&Value>) {
        self.weld_qc_edit(|q| {
            if includes(&CLASSES, cls) {
                let v = cls.and_then(Value::as_str).unwrap_or("").to_string();
                q.insert("cls".into(), Value::from(v));
            } else {
                q.remove("cls");
            }
        });
    }
    /// `setWeldOverride(scope, id, patch)`: scope `'conn'` (a connection id) or `'asm'` (an assembly's main part
    /// id); patch `{ cls?, treatment? }`, `''` = as above it.
    pub fn set_weld_override(&mut self, scope: Option<&Value>, id: Option<&Value>, patch: Option<&Value>) {
        let key = if scope.and_then(Value::as_str) == Some("asm") { "asm" } else { "conn" };
        let idk = key_of(id);
        self.weld_qc_edit(|q| {
            let mut all: Map<String, Value> = match q.get(key) {
                Some(Value::Object(m)) => m.clone(),
                Some(v) if truthy(Some(v)) => return, // the JS throws on a truthy non-object; nothing is kept here
                _ => Map::new(),
            };
            let merged = spread(all.get(&idk), patch);
            all.insert(idk.clone(), Value::Object(merged));
            q.insert(key.to_string(), Value::Object(all));
        });
    }
    /// MW.705: the same patch on many `[{ scope, id }]` at once (one pass over the record).
    pub fn set_weld_overrides(&mut self, list: Option<&Value>, patch: Option<&Value>) -> Res<()> {
        let items: &[Value] = match list {
            Some(Value::Array(a)) => a,
            _ => return Err("list is not iterable".to_string()),
        };
        let mut pairs: Vec<(&'static str, String)> = Vec::with_capacity(items.len());
        for el in items {
            let Some(o) = el.as_object() else {
                return Err(format!("Cannot destructure property 'scope' of '{}' as it is not an object.", to_js_string(el)));
            };
            let scope = o.get("scope");
            let key = if scope.and_then(Value::as_str) == Some("asm") { "asm" } else { "conn" };
            pairs.push((key, key_of(o.get("id"))));
        }
        self.weld_qc_edit(|q| {
            for (key, idk) in &pairs {
                let mut all: Map<String, Value> = match q.get(*key) {
                    Some(Value::Object(m)) => m.clone(),
                    Some(v) if truthy(Some(v)) => continue,
                    _ => Map::new(),
                };
                let merged = spread(all.get(idk), patch);
                all.insert(idk.clone(), Value::Object(merged));
                q.insert((*key).to_string(), Value::Object(all));
            }
        });
        Ok(())
    }
    /// `setWeldTreatments(list)`: the project's treatment list; null = the usual ones again.
    pub fn set_weld_treatments(&mut self, list: Option<&Value>) {
        self.weld_qc_edit(|q| {
            if list.is_some_and(|l| truthy(Some(l))) {
                let t: Vec<Value> = clean_treatments(list).into_iter().map(Value::from).collect();
                q.insert("treatments".into(), Value::Array(t));
            } else {
                q.remove("treatments");
            }
        });
    }
    /// `addSpotWelds(list)`: each a spot weld `{ p, on, d?, name? }` from an untrusted list (cleaned; ids `q<n>`).
    pub fn add_spot_welds(&mut self, list: Option<&Value>) -> Res<()> {
        let items: &[Value] = match list {
            Some(Value::Array(a)) => a,
            Some(v) if !truthy(Some(v)) => &[],
            _ => return Err("list is not iterable".to_string()),
        };
        let mut out: Vec<Value> = match self.s.get("spotWelds") {
            Some(Value::Array(a)) => a.clone(),
            Some(v) if truthy(Some(v)) => return Err("spotWelds is not iterable".to_string()),
            _ => Vec::new(),
        };
        for w in items {
            let Some(c) = clean_spot(w) else { continue };
            if out.len() >= MAX_SPOTS {
                continue;
            }
            let id = self.next_id("q");
            let mut o = Map::new();
            o.insert("id".into(), Value::from(id));
            if let Value::Object(cm) = c {
                o.extend(cm);
            }
            out.push(Value::Object(o));
        }
        if !out.is_empty() {
            self.st().insert("spotWelds", Value::Array(out));
        }
        Ok(())
    }
    /// `removeSpotWelds(ids)`: ids = null removes them all.
    pub fn remove_spot_welds(&mut self, ids: Option<&Value>) {
        let set = ids.filter(|v| truthy(Some(*v))).map(|v| arr(Some(v)).to_vec());
        let out: Vec<Value> = match set {
            None => Vec::new(),
            Some(set) => arr(self.s.get("spotWelds")).iter().filter(|w| !set_has(&set, w.get("id"))).cloned().collect(),
        };
        if !out.is_empty() {
            self.st().insert("spotWelds", Value::Array(out));
        } else {
            self.st().remove("spotWelds");
        }
    }

    // ---- 0.16 FX.1153 / FX.1154: edge preparations and cone holes (prep.js) ----
    /// `addPrep(memberId, g)`: an edge preparation on a plate (prep.js). Replaces the one already on that edge.
    /// Returns its id.
    pub fn add_prep(&mut self, member: Option<&Value>, g: Option<&Value>) -> Res<Value> {
        let idx = self.recs("members").iter().position(|x| strict_eq(x.get("id"), member)).ok_or_else(|| t0("model.err.member-gone"))?;
        let m = self.recs("members").get(idx).map(JVal::to_value).unwrap_or(Value::Null);
        let prof = match (
            m.get("type").and_then(Value::as_str) == Some("plate"),
            get_profile(&m.get("profile").cloned().unwrap_or(Value::Null), &self.profiles()),
        ) {
            (true, Some(p)) if p.kind == "PL" => p,
            _ => return Err(t0("prep.err.not-plate")),
        };
        let mut rec = crate::prep::clean_prep(g).ok_or_else(|| t0("prep.err.values"))?;
        // `m.outline?.pts?.length || 4`
        let n_edges = match m.get("outline").and_then(Value::as_object).and_then(|o| o.get("pts")) {
            Some(Value::Array(a)) => a.len(),
            Some(Value::String(t)) => t.encode_utf16().count(),
            _ => 0,
        };
        let edges = if n_edges > 0 { n_edges as f64 } else { 4.0 };
        if let Some(why) = crate::prep::prep_problem(&rec, prof.t(), edges) {
            return Err(t0(why));
        }
        let keep: Vec<Value> = arr(m.get("preps")).iter().filter(|x| !strict_eq(x.get("edge"), rec.get("edge"))).cloned().collect();
        if keep.len() >= crate::prep::MAX_PREPS {
            return Err(t0("prep.err.values"));
        }
        let id = self.next_id("g");
        if let Some(o) = rec.as_object_mut() {
            o.insert("id".into(), Value::from(id.clone()));
        }
        let mut newlist = keep;
        newlist.push(rec);
        if let Some(list) = self.st().held_mut("members")
            && let Some(mv) = list.get_mut(idx)
        {
            jm_of(mv).insert(JStr::S("preps"), JVal::Arr(newlist.iter().map(JVal::from_value).collect()));
        }
        Ok(Value::from(id))
    }
    /// `removePrep(memberId, prepId)`: one edge preparation taken off (the member keeps its others).
    pub fn remove_prep(&mut self, member: Option<&Value>, prep: Option<&Value>) {
        if let Some(list) = self.st().held_mut("members")
            && let Some(mv) = list.iter_mut().find(|x| strict_eq(x.get("id"), member))
        {
            let mm = jm_of(mv);
            if !mm.get("preps").is_some_and(|v| truthy(Some(v))) {
                return;
            }
            let Some(JVal::Arr(a)) = mm.get("preps") else { return };
            let keep: Vec<JVal> = a.iter().filter(|g| !strict_eq(g.get("id"), prep)).cloned().collect();
            if keep.is_empty() {
                mm.0.retain(|(k, _)| k.as_str() != "preps");
            } else if let Some(JVal::Arr(slot)) = mm.get_mut("preps") {
                *slot = keep;
            }
        }
    }
    /// FX.1154: a cone on a hole (`cone = { D, angle, side }`), or none (a falsy cone).
    pub fn set_hole_cone(&mut self, member: Option<&Value>, hole: Option<&Value>, cone: Option<&Value>) -> Res<()> {
        let idx = self.recs("members").iter().position(|x| strict_eq(x.get("id"), member)).ok_or_else(|| t0("model.err.member-gone"))?;
        let m = self.recs("members").get(idx).map(JVal::to_value).unwrap_or(Value::Null);
        let holes: Vec<Value> = match m.get("holes") {
            Some(Value::Array(a)) => a.clone(),
            Some(_) => return Err("m.holes.find is not a function".to_string()),
            None => return Err("Cannot read properties of undefined (reading 'find')".to_string()),
        };
        let hidx = holes.iter().position(|x| strict_eq(x.get("id"), hole)).ok_or_else(|| t0("model.err.member-gone"))?;
        if !cone.is_some_and(|c| truthy(Some(c))) {
            self.member_hole_mut(idx, hidx, |h| {
                jm_of(h).0.retain(|(k, _)| k.as_str() != "cone");
            });
            return Ok(());
        }
        let c = crate::prep::clean_cone(cone).ok_or_else(|| t0("prep.err.values"))?;
        if let Some(pf) = get_profile(&m.get("profile").cloned().unwrap_or(Value::Null), &self.profiles()) {
            let hd = num(holes.get(hidx).and_then(|h| h.get("d")));
            let face = holes.get(hidx).and_then(|h| h.get("face")).and_then(Value::as_str).unwrap_or("").to_string();
            let wall = crate::prep::cone_wall(&crate::profiles::profile_json(&pf, false), &face);
            if let Some(why) = crate::prep::cone_problem(hd, &c, wall) {
                return Err(t0(why));
            }
        }
        self.member_hole_mut(idx, hidx, |h| {
            jm_of(h).insert(JStr::S("cone"), JVal::from_value(&c));
        });
        Ok(())
    }
    /// A stored member's hole, to change in place.
    fn member_hole_mut(&mut self, midx: usize, hidx: usize, f: impl FnOnce(&mut JVal)) {
        if let Some(ms) = self.st().held_mut("members")
            && let Some(mv) = ms.get_mut(midx)
            && let Some(JVal::Arr(holes)) = jm_of(mv).get_mut("holes")
            && let Some(h) = holes.get_mut(hidx)
        {
            f(h);
        }
    }

    /// Runs one Tx method by name with JSON arguments (the scripts' and the harness's way in).
    pub fn call(&mut self, op: &str, a: &[Value]) -> Res<Option<Value>> {
        let g = |i: usize| a.get(i);
        Ok(match op {
            "nextId" => Some(Value::from(self.next_id(&crate::js::string_of(g(0))))),
            "setName" => {
                self.set_name(g(0));
                None
            }
            "setGrids" => {
                self.set_grids(g(0))?;
                None
            }
            "setLevels" => {
                self.set_levels(g(0))?;
                None
            }
            "ensurePhase" => {
                self.ensure_phase(num(g(0)));
                None
            }
            "addPhase" => Some(n(self.add_phase(g(0))?)),
            "renamePhase" => {
                self.rename_phase(g(0), g(1))?;
                None
            }
            "removePhase" => {
                self.remove_phase(g(0))?;
                None
            }
            "setNumbering" => {
                self.set_numbering(g(0));
                None
            }
            "addIssues" => {
                self.add_issues(g(0))?;
                None
            }
            "setPhaseOf" => {
                self.set_phase_of(g(0), g(1))?;
                None
            }
            "addMember" => Some(self.add_member(g(0))?),
            "updateMember" => {
                self.update_member(g(0), g(1))?;
                None
            }
            "removeMembers" => {
                self.remove_members(g(0));
                None
            }
            "addHole" => Some(self.add_hole(g(0), g(1))?),
            "removeHole" => {
                self.remove_hole(g(0), g(1));
                None
            }
            "addCut" => Some(self.add_cut(g(0), g(1))?),
            "removeCut" => {
                self.remove_cut(g(0), g(1));
                None
            }
            "addConnection" => Some(self.add_connection(g(0))?),
            "updateConnection" => {
                self.update_connection(g(0), g(1))?;
                None
            }
            "removeConnections" => {
                self.remove_connections(g(0));
                None
            }
            "addFooting" => Some(self.add_footing(g(0))?),
            "updateFooting" => {
                self.update_footing(g(0), g(1))?;
                None
            }
            "removeFootings" => {
                self.remove_footings(g(0));
                None
            }
            "addRc" => Some(self.add_rc(g(0))?),
            "updateRc" => {
                self.update_rc(g(0), g(1))?;
                None
            }
            "removeRc" => {
                self.remove_rc(g(0));
                None
            }
            "saveMeshType" => {
                self.save_mesh_type(g(0))?;
                None
            }
            "deleteMeshType" => {
                self.delete_mesh_type(g(0));
                None
            }
            "setRcSettings" => {
                self.set_rc_settings(g(0));
                None
            }
            "addLoose" => Some(self.add_loose(g(0))),
            "removeLoose" => {
                self.remove_loose(g(0));
                None
            }
            "addStair" => Some(self.add_stair(g(0))?),
            "updateStair" => {
                self.update_stair(g(0), g(1))?;
                None
            }
            "addBolt" => Some(self.add_bolt(g(0))?),
            "removeBolts" => {
                self.remove_bolts(g(0));
                None
            }
            "removeStairs" => {
                self.remove_stairs(g(0));
                None
            }
            "addProfile" => {
                self.add_profile(g(0))?;
                None
            }
            "dropBuiltup" => {
                self.drop_builtup(g(0));
                None
            }
            "setWeldClass" => {
                self.set_weld_class(g(0));
                None
            }
            "setWeldOverride" => {
                self.set_weld_override(g(0), g(1), g(2));
                None
            }
            "setWeldOverrides" => {
                self.set_weld_overrides(g(0), g(1))?;
                None
            }
            "setWeldTreatments" => {
                self.set_weld_treatments(g(0));
                None
            }
            "addSpotWelds" => {
                self.add_spot_welds(g(0))?;
                None
            }
            "removeSpotWelds" => {
                self.remove_spot_welds(g(0));
                None
            }
            "addPrep" => Some(self.add_prep(g(0), g(1))?),
            "removePrep" => {
                self.remove_prep(g(0), g(1));
                None
            }
            "setHoleCone" => {
                self.set_hole_cone(g(0), g(1), g(2))?;
                None
            }
            _ => return Err(format!("tx.{op} is not a function")),
        })
    }
}

/// `String(id)` of a property key (absent = `undefined`).
fn key_of(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(x) => to_js_string(x),
    }
}

/// `readModel(text)` → (state, warnings), or the refusal.
pub fn read_model(input: &Value) -> Res<(State, Vec<String>)> {
    // S.15: a file's text is read typed (members and connections straight into their fields); text that is not a
    // JSON object, or that the typed read refuses, is read as JSON below, which gives the same result or error
    if let Value::String(text) = input
        && let Some(f) = crate::read_typed::parse_file(text)
    {
        let j = Value::Object(f.rest);
        return read_core(&j, &f.members.0, &f.connections.0, &f.footings.0);
    }
    match input {
        Value::String(text) => read_model_json(text),
        j => read_value(j),
    }
}

/// readModel of a file's text through the JSON tree (the whole text parsed into values, then read): what the typed
/// read is checked against (tests, fuzz target `detail_read_typed`), and the route for text it refuses.
pub fn read_model_json(text: &str) -> Res<(State, Vec<String>)> {
    let j = parse(text).map_err(|_| t0("model.err.not-json"))?;
    read_value(&j)
}

fn read_value(j: &Value) -> Res<(State, Vec<String>)> {
    read_core(j, list_of(j.get("members"), 20000), list_of(j.get("connections"), 20000), list_of(j.get("footings"), 5000))
}

/// readModel after the parse: `j` the file's fields (members and connections given apart, already capped).
fn read_core<M: MemberSrc, C: ConnSrc, FT: Jsv>(
    j: &Value,
    members_in: &[M],
    conns_in: &[C],
    footings_in: &[FT],
) -> Res<(State, Vec<String>)> {
    if !truthy(Some(j)) || j.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(t0("model.err.not-model"));
    }
    let ver = match j.get("version") {
        Some(Value::Number(x)) => x.as_f64().unwrap_or(f64::NAN),
        _ => f64::NAN,
    };
    if !is_integer(ver) || ver < 1.0 {
        return Err(t0("model.err.no-version"));
    }
    if ver > VERSION {
        return Err(t("model.err.newer", &[("version", F::N(ver))]));
    }
    let mut warnings = Vec::new();
    let nm = clean_text(j.get("name"), 80);
    let mut s = empty_state(&if nm.is_empty() { t0("model.name.untitled") } else { nm });
    let gl = |a: Option<&Value>| -> Vec<Value> {
        let mut out: Vec<Value> = list_of(a, 60)
            .iter()
            .filter_map(|g| {
                let l = clean_text(field(Some(g), "label"), 8);
                let at = num(field(Some(g), "at"));
                if l.is_empty() || !at.is_finite() {
                    return None;
                }
                let mut o = serde_json::Map::new();
                o.insert("label".into(), Value::from(l));
                o.insert("at".into(), n(at));
                // DC.132: depth = this elevation's own depth (a bad value is dropped, not refused)
                if let Some(dp) = crate::elevdepth::clean_elev_depth(field(Some(g), "depth")) {
                    o.insert("depth".into(), n(dp));
                }
                Some(Value::Object(o))
            })
            .collect();
        out.sort_by(|a, b| crate::js::ord(num(a.get("at")) - num(b.get("at"))));
        out
    };
    let grids = j.get("grids");
    put(&mut s, "grids", json!({ "x": gl(field(grids, "x")), "y": gl(field(grids, "y")) }));
    // DC.132: the project's default elevation depth; a file without it keeps 1000 (elevdepth.js)
    if let Some(ed) = crate::elevdepth::clean_elev_depth(j.get("elevDepth")) {
        put(&mut s, "elevDepth", n(ed));
    }
    let mut lv: Vec<Value> = list_of(j.get("levels"), 200)
        .iter()
        .map(|l| (clean_text(field(Some(l), "name"), 40), num(field(Some(l), "z"))))
        .filter(|(nm, z)| !nm.is_empty() && z.is_finite())
        .map(|(nm, z)| json!({ "name": nm, "z": z }))
        .collect();
    if !lv.is_empty() {
        lv.sort_by(|a, b| crate::js::ord(num(a.get("z")) - num(b.get("z"))));
        put(&mut s, "levels", Value::Array(lv));
    }
    let mut profiles: Vec<Value> = Vec::new();
    for p in list_of(j.get("profiles"), 500) {
        match clean_custom(p, true) {
            Ok(r) if !profiles.iter().any(|x| upper(s_(x.get("name"))) == upper(s_(r.get("name")))) => profiles.push(r),
            _ => warnings.push(t0("model.warn.profile")),
        }
    }
    // the largest number after an id's letter (readModel's seq scan over the ids kept, made as they are kept)
    let mut max_seq = 0.0;
    // every kept id is a letter and digits (the check below, or made so): kept as a number, no copy of the text
    let mut id_set: std::collections::HashSet<u128, cc_m3d::omap::FxBuild> = std::collections::HashSet::default();
    id_set.reserve(members_in.len().saturating_add(conns_in.len()));
    // `uid(cleanText(id, 20), prefix)`
    let mut uid = |cleaned: String, prefix: &str| -> String {
        let mut v = cleaned;
        // /^[a-z]\d+$/ (a letter, then ASCII digits: bytes are enough)
        let ok = match v.as_bytes() {
            [c, rest @ ..] => c.is_ascii_lowercase() && !rest.is_empty() && rest.iter().all(u8::is_ascii_digit),
            [] => false,
        };
        if !ok || id_key(&v).is_none_or(|k| id_set.contains(&k)) {
            v = format!("{prefix}{}", 100_000usize.saturating_add(id_set.len()));
        }
        if let Some(k) = id_key(&v)
            && id_set.insert(k)
        {
            // every kept id starts with one ASCII letter
            let rest = v.get(1..).unwrap_or("");
            max_seq = crate::js::max(max_seq, crate::js::or(str_to_number(rest), 0.0));
        }
        v
    };
    // 0.13 FX.745: a member keeps its `gen` tag only while the record it names is in this file (a paste brings none)
    let mut plant_ids: std::collections::HashSet<String, cc_m3d::omap::FxBuild> = std::collections::HashSet::default();
    for x in crate::js::arr(j.get("plant")) {
        let idv = field(Some(x), "id").filter(|v| truthy(Some(*v))).map_or_else(String::new, to_js_string);
        plant_ids.insert(idv);
    }
    let mut members: Vec<JVal> = Vec::with_capacity(members_in.len());
    let mut dropped = 0usize;
    // whether a profile name is one (getProfile against the file's own profiles, which stay as they are here)
    let mut known: std::collections::HashMap<String, bool, cc_m3d::omap::FxBuild> = std::collections::HashMap::default();
    for m in members_in {
        if Src::is_null(m) {
            dropped = dropped.saturating_add(1);
            continue;
        }
        let id = JStr::from_string(uid(clean_text(Src::get(m, "id"), 20), "m"));
        let ty = match Src::get(m, "type").and_then(Jsv::js_str) {
            Some(t) if MEMBER_TYPES.contains(&t) => JStr::new(t),
            _ => JStr::S("beam"),
        };
        let profile = crate::js::clean_jstr(Src::get(m, "profile"), 40);
        let mat = crate::js::clean_jstr(Src::get(m, "material"), 30);
        let mat = if mat.is_empty() { JStr::S("A992") } else { mat };
        let (Ok(start), Ok(end)) = (vec3_p(Src::get(m, "start")), vec3_p(Src::get(m, "end"))) else {
            // the end's uid calls never happen when start or end throws
            dropped = dropped.saturating_add(1);
            continue;
        };
        let rot = num_or0(Src::get(m, "rotation"));
        let pos = match Src::get(m, "position").and_then(Jsv::js_str) {
            Some(p) if ["top", "middle", "bottom"].contains(&p) => JStr::new(p),
            _ => JStr::S("middle"),
        };
        let name = crate::js::clean_jstr(Src::get(m, "name"), 40);
        let mut cuts = Vec::new();
        for c in m.list("cuts", 50) {
            if let Some(mut k) = clean_cut_s(c) {
                k.0.push((JStr::S("id"), JVal::Str(JStr::from_string(uid(clean_text(Src::get(c, "id"), 20), "k")))));
                cuts.push(JVal::Obj(k));
            }
        }
        let mut holes = Vec::new();
        for h in m.list("holes", 2000) {
            if let Some(mut k) = clean_hole_s(h) {
                k.0.push((JStr::S("id"), JVal::Str(JStr::from_string(uid(clean_text(Src::get(h, "id"), 20), "h")))));
                holes.push(JVal::Obj(k));
            }
        }
        // FX.1153: a plate's edge preparations from an untrusted file; only on plates, one per edge, ids made unique
        let mut preps: Vec<JVal> = Vec::new();
        if Src::get(m, "type").and_then(Jsv::js_str) == Some("plate") {
            let mut seen: Vec<Value> = Vec::new();
            for g in m.raw_list("preps", crate::prep::MAX_PREPS) {
                let Some(mut k) = crate::prep::clean_prep(Some(&g)) else { continue };
                let edge = k.get("edge").cloned().unwrap_or(Value::Null);
                if seen.iter().any(|x| strict_eq(Some(x), Some(&edge))) {
                    continue;
                }
                seen.push(edge);
                let id = uid(clean_text(g.get("id"), 20), "g");
                if let Some(o) = k.as_object_mut() {
                    o.insert("id".into(), Value::from(id));
                }
                preps.push(JVal::from_value(&k));
            }
        }
        let panel = Src::get(m, "panel").filter(|v| crate::js::truthy(Some(*v))).map(|v| clean_text(Some(v), 40));
        let gen_tag = match Src::get(m, "gen").and_then(Jsv::js_str) {
            Some(g) if plant_ids.contains(g.split(':').next().unwrap_or("")) => Some(clean_text(Src::get(m, "gen"), 60)),
            _ => None,
        };
        let phase = clean_phase(Src::get(m, "phase")).unwrap_or(1.0);
        // checkMember: the profile is one, the material and position are (made so above), the rotation a number
        // (num || 0 is one unless it is ±∞), start and end apart
        let ok_profile = match known.get(profile.as_str()) {
            Some(k) => *k,
            None => {
                let k = get_profile_str(&profile, &profiles).is_some();
                known.insert(profile.as_str().to_string(), k);
                k
            }
        };
        if !ok_profile || !rot.is_finite() || hypot3(end[0] - start[0], end[1] - start[1], end[2] - start[2]) < 1.0 {
            dropped = dropped.saturating_add(1);
            continue;
        }
        let p3 = |p: [f64; 3]| JVal::Arr(vec![JVal::num(p[0]), JVal::num(p[1]), JVal::num(p[2])]);
        let mut mem = JObj::with_capacity(12);
        mem.0.push((JStr::S("id"), JVal::Str(id)));
        mem.0.push((JStr::S("type"), JVal::Str(ty)));
        mem.0.push((JStr::S("profile"), JVal::Str(profile)));
        mem.0.push((JStr::S("material"), JVal::Str(mat)));
        mem.0.push((JStr::S("start"), p3(start)));
        mem.0.push((JStr::S("end"), p3(end)));
        mem.0.push((JStr::S("rotation"), JVal::num(((rot % 360.0) + 360.0) % 360.0)));
        mem.0.push((JStr::S("position"), JVal::Str(pos)));
        mem.0.push((JStr::S("name"), JVal::Str(name)));
        mem.0.push((JStr::S("cuts"), JVal::Arr(cuts)));
        mem.0.push((JStr::S("holes"), JVal::Arr(holes)));
        mem.0.push((JStr::S("phase"), JVal::num(phase)));
        if !preps.is_empty() {
            mem.0.push((JStr::S("preps"), JVal::Arr(preps)));
        }
        if let Some(p) = panel {
            mem.0.push((JStr::S("panel"), JVal::Str(JStr::from_string(p))));
        }
        if let Some(g) = gen_tag {
            mem.0.push((JStr::S("gen"), JVal::Str(JStr::from_string(g))));
        }
        let mut srcv = Map::new();
        for k in ["id", "outline", "attach", "weld", "asmAs", "role", "noLift", "builtup"] {
            if let Some(v) = Src::get(m, k) {
                srcv.insert(k.to_string(), v.js_value().into_owned());
            }
        }
        let mut mm = JVal::Obj(mem).to_value().as_object().cloned().unwrap_or_default();
        shape_fields(&mut mm, &Value::Object(srcv));
        if mm.get("outline").is_some_and(|v| truthy(Some(v))) && shape_member(&mut mm, &profiles).is_err() {
            dropped = dropped.saturating_add(1);
            continue;
        }
        members.push(JVal::from(Value::Object(mm)));
    }
    if dropped > 0 {
        warnings.push(t("model.warn.members", &[("n", F::N(dropped as f64))]));
    }
    let heads: std::collections::HashMap<String, bool, cc_m3d::omap::FxBuild> =
        members.iter().map(|m| (crate::js::s(m.get("id")).to_string(), m.get("attach").is_some_and(|a| !a.js_null()))).collect();
    for m in members.iter_mut() {
        if let Some(att) = m.get("attach").filter(|a| !a.js_null()).and_then(Jsv::js_str)
            && heads.get(att).copied() != Some(false)
        {
            let mm = jm_of(m);
            for k in ["attach", "weld", "role"] {
                mm.0.retain(|(key, _)| key.as_str() != k);
            }
        }
    }
    let member_ids: std::collections::HashSet<&str, cc_m3d::omap::FxBuild> = members.iter().map(|m| crate::js::s(m.get("id"))).collect();
    let has_member = |v: Option<&str>| v.is_some_and(|x| member_ids.contains(x));
    let mut conns: Vec<JVal> = Vec::with_capacity(conns_in.len());
    let mut dropped_c = 0usize;
    for c in conns_in {
        let ty = Src::get(c, "type").and_then(Jsv::js_str).unwrap_or("");
        let base = Src::get(c, "type").and_then(Jsv::js_str).and_then(crate::connections::defaults_ref);
        let Some(base) = base else {
            dropped_c = dropped_c.saturating_add(1);
            continue;
        };
        if !members_of_s(c).iter().all(|id| has_member(id.and_then(Jsv::js_str)))
            || ((ty == "splice" || ty == "mitre") && strict_eq(Src::get(c, "a"), Src::get(c, "b")))
            || (ty == "gusset" && strict_eq(Src::get(c, "brace"), Src::get(c, "support")))
        {
            dropped_c = dropped_c.saturating_add(1);
            continue;
        }
        let kp = crate::state::kind_params(ty);
        let mut params = JObj::with_capacity(kp.len());
        // params: the defaults' keys in their order, each the file's value when it is a good one
        let _ = base;
        for &(k, bv, i) in kp {
            let v = match c.param_i(k, i) {
                None => JVal::from_value(bv),
                Some(v) if bv.is_number() => {
                    let x = num(Some(v));
                    if x.is_finite() && (0.0..=10000.0).contains(&x) { JVal::num(x) } else { JVal::from_value(bv) }
                }
                Some(v) => {
                    let cv = crate::js::clean_jstr(Some(v), 30);
                    if cv.is_empty() { JVal::from_value(bv) } else { JVal::Str(cv) }
                }
            };
            params.0.push((JStr::S(k), v));
        }
        let mut o = JObj::with_capacity(7);
        let g = |k: &str| Src::get(c, k);
        let gv = |k: &str| g(k).map_or(JVal::Null, Jsv::js_jval);
        let end_of = |k: &str| JVal::Str(JStr::S(if g(k).and_then(Jsv::js_str) == Some("start") { "start" } else { "end" }));
        o.0.push((JStr::S("id"), JVal::Str(JStr::from_string(uid(clean_text(g("id"), 20), "j")))));
        match ty {
            "splice" => {
                o.0.push((JStr::S("type"), JVal::Str(JStr::S("splice"))));
                o.0.push((JStr::S("a"), gv("a")));
                o.0.push((JStr::S("aEnd"), end_of("aEnd")));
                o.0.push((JStr::S("b"), gv("b")));
                o.0.push((JStr::S("params"), JVal::Obj(params)));
            }
            "gusset" => {
                o.0.push((JStr::S("type"), JVal::Str(JStr::S("gusset"))));
                o.0.push((JStr::S("brace"), gv("brace")));
                o.0.push((JStr::S("end"), end_of("end")));
                o.0.push((JStr::S("support"), gv("support")));
                o.0.push((JStr::S("params"), JVal::Obj(params)));
            }
            "mitre" => {
                o.0.push((JStr::S("type"), JVal::Str(JStr::S("mitre"))));
                o.0.push((JStr::S("a"), gv("a")));
                o.0.push((JStr::S("aEnd"), end_of("aEnd")));
                o.0.push((JStr::S("b"), gv("b")));
                o.0.push((JStr::S("bEnd"), end_of("bEnd")));
                o.0.push((JStr::S("params"), JVal::Obj(params)));
            }
            _ => {
                o.0.push((JStr::S("type"), JVal::str(ty)));
                if let Some(v) = g("column") {
                    o.0.push((JStr::S("column"), v.js_jval()));
                }
                o.0.push((JStr::S("params"), JVal::Obj(params)));
            }
        }
        if is_beam_end_s(c) {
            o.0.push((JStr::S("beam"), gv("beam")));
            o.0.push((JStr::S("end"), end_of("end")));
        }
        conns.push(JVal::Obj(o));
    }
    if dropped_c > 0 {
        warnings.push(t("model.warn.connections", &[("n", F::N(dropped_c as f64))]));
    }
    let mut footings: Vec<JVal> = Vec::new();
    for f in footings_in {
        match clean_footing(f) {
            Ok(r) => {
                let mut o = JObj::with_capacity(12);
                o.0.push((JStr::S("id"), JVal::Str(JStr::from_string(uid(clean_text(field(Some(f), "id"), 20), "f")))));
                r.fields_j(&mut o);
                o.insert("phase", JVal::num(clean_phase(field(Some(f), "phase")).unwrap_or(1.0)));
                footings.push(JVal::Obj(o));
            }
            Err(e) => warnings.push(t("model.warn.footing", &[("error", F::from(e))])),
        }
    }
    let mut bolts = Vec::new();
    for b in list_of(j.get("bolts"), 200_000) {
        if let Some(c) = clean_bolt(b) {
            let mut o = Map::new();
            o.insert("id".into(), Value::from(uid(clean_text(field(Some(b), "id"), 20), "k")));
            o.extend(c);
            bolts.push(Value::Object(o));
        }
    }
    let mut stairs = Vec::new();
    for x in list_of(j.get("stairs"), 2000) {
        match clean_stair_value(x) {
            Ok(r) => {
                let mut o = Map::new();
                o.insert("id".into(), Value::from(uid(clean_text(field(Some(x), "id"), 20), "s")));
                if let Value::Object(m) = r {
                    o.extend(m);
                }
                o.insert("phase".into(), n(clean_phase(field(Some(x), "phase")).unwrap_or(1.0)));
                stairs.push(Value::Object(o));
            }
            Err(e) => warnings.push(t("model.warn.stair", &[("name", F::from(e))])),
        }
    }
    // 0.13 FX.745: plant steel records (plantsteel.js checks every field); the key exists only when there is one
    let mut plant: Vec<Value> = Vec::new();
    for x in list_of(j.get("plant"), 2000) {
        let rec = field(Some(x), "rec").and_then(crate::plantsteel::clean);
        let Some(rec) = rec else {
            warnings.push(t0("model.warn.plant"));
            continue;
        };
        let det: Vec<Value> = arr(field(Some(x), "detached"))
            .iter()
            .take(5000)
            .map(|k| clean_text(Some(k), 40))
            .filter(|v| !v.is_empty())
            .map(Value::from)
            .collect();
        let id = uid(clean_text(field(Some(x), "id"), 20), "w");
        let mut o = Map::new();
        o.insert("id".into(), Value::from(id));
        o.insert("kind".into(), rec.get("kind").cloned().unwrap_or(Value::Null));
        o.insert("rec".into(), rec);
        o.insert("phase".into(), n(clean_phase(field(Some(x), "phase")).unwrap_or(1.0)));
        if !det.is_empty() {
            o.insert("detached".into(), Value::Array(det));
        }
        plant.push(Value::Object(o));
    }
    let mut ph: Vec<Value> = Vec::new();
    for p in list_of(j.get("phases"), 999) {
        if let Some(nn) = clean_phase(field(Some(p), "n"))
            && !ph.iter().any(|x| num(x.get("n")) == nn)
        {
            ph.push(json!({ "n": nn, "name": clean_text(field(Some(p), "name"), 40) }));
        }
    }
    put(&mut s, "profiles", Value::Array(profiles));
    s.set_records("members", members);
    s.set_records("connections", conns);
    s.set_records("footings", footings);
    put(&mut s, "bolts", Value::Array(bolts));
    put(&mut s, "stairs", Value::Array(stairs));
    if !plant.is_empty() {
        put(&mut s, "plant", Value::Array(plant));
    }
    // 0.9 RC.1: the reinforced concrete structure (rc-detail.js cleanRc: settings, elements, loose bars, mesh types)
    let rc_in = j.get("rc").map(|v| v.js_value().into_owned()).unwrap_or(Value::Null);
    let rc_clean = {
        let mut u = |id: &Value, p: &str| -> String { uid(clean_text(Some(id), 20), p) };
        crate::rc_detail::clean_rc_uid(&rc_in, &mut u)
    };
    if !rc_clean.is_null() {
        let mut rc = rc_clean;
        for w in arr(rc.get("warnings")).to_vec() {
            warnings.push(crate::js::string_of(Some(&w)));
        }
        if let Some(o) = rc.as_object_mut() {
            o.remove("warnings");
            if truthy(rc_in.get("touched")) {
                o.insert("touched".into(), json!(true));
            }
        }
        put(&mut s, "rc", rc);
    }
    let base_ph = if ph.is_empty() { vec![json!({ "n": 1, "name": "" })] } else { ph };
    let phases = with_used_phases(&base_ph, &s);
    put(&mut s, "phases", Value::Array(phases));
    let pp = field(j.get("numbering"), "perPhase").and_then(Value::as_bool) != Some(false);
    put(&mut s, "numbering", json!({ "perPhase": pp }));
    // 0.14 MW.502: connection templates kept in the project; bad ones dropped, valid ones kept with ids
    let mut tpls = Value::Array(Vec::new());
    if let Some(a) = j.get("connTemplates").and_then(Value::as_array) {
        for x in a.iter().take(crate::conn_templates::MAX_TEMPLATES) {
            if let Some(c) = crate::conn_templates::clean_template(x) {
                let id = uid(clean_text(x.get("id"), 20), "t");
                let mut o = c;
                if let Some(m) = o.as_object_mut() {
                    m.insert("id".into(), Value::from(id));
                }
                tpls = crate::conn_templates::with_template(&tpls, &o);
            }
        }
    }
    if tpls.as_array().is_some_and(|a| !a.is_empty()) {
        put(&mut s, "connTemplates", tpls);
    }
    // 0.8 EG.5: foundation soil settings and column loads kept in the file
    let foundation_v = j.get("foundation").map(|v| v.js_value().into_owned()).unwrap_or(Value::Null);
    if let Some(fd) = crate::foundation::clean_foundation(&foundation_v) {
        put(&mut s, "foundation", fd);
    }
    // 0.14 MW.1055: concrete corbels (corbel.js checks every field); nothing written when there is none
    let cbl = clean_corbels(j.get("corbels").unwrap_or(&Value::Null));
    if !cbl.is_empty() {
        put(&mut s, "corbels", Value::Array(cbl));
    }
    // 0.8 EG.51: supplier stock and lead-time rows kept in the file (only when the file has them)
    let supply_v = j.get("supply").map(|v| v.js_value().into_owned()).unwrap_or(Value::Null);
    if let Some(sp) = crate::supply::read_supply(&supply_v) {
        put(&mut s, "supply", sp);
    }
    // 0.14 MW.659: the weld execution class, overrides and treatments, and the spot welds (weld-list.js)
    if let Some(wq) = clean_weld_qc(j.get("weldQc").unwrap_or(&Value::Null)) {
        put(&mut s, "weldQc", wq);
    }
    let mut spots: Vec<Value> = Vec::new();
    for w in list_of(j.get("spotWelds"), MAX_SPOTS) {
        let Some(c) = clean_spot(w) else { continue };
        let id = uid(clean_text(field(Some(w), "id"), 20), "q");
        let mut o = Map::new();
        o.insert("id".into(), Value::from(id));
        if let Value::Object(cm) = c {
            o.extend(cm);
        }
        spots.push(Value::Object(o));
    }
    if !spots.is_empty() {
        put(&mut s, "spotWelds", Value::Array(spots));
    }
    put(&mut s, "issues", Value::Array(list_of(j.get("issues"), 20000).iter().filter_map(clean_issue).map(Value::Object).collect()));
    let seq0 = crate::js::or(num(j.get("seq")), 1.0);
    put(&mut s, "seq", n(crate::js::max(seq0, max_seq + 1.0)));
    Ok((s, warnings))
}

/// An id of a letter and at most 19 digits as one number (the letter, the digit count, the digits), else `None`.
fn id_key(v: &str) -> Option<u128> {
    let (c, rest) = v.as_bytes().split_first()?;
    if rest.is_empty() || rest.len() > 19 || !rest.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let digits = rest.iter().try_fold(0u64, |a, d| a.checked_mul(10)?.checked_add(u64::from(d.checked_sub(b'0')?)))?;
    let len = u128::try_from(rest.len()).ok()?;
    Some((u128::from(*c) << 72) | (len << 64) | u128::from(digits))
}

/// `isBeamEnd(c)` of a connection being read.
fn is_beam_end_s<S: Src>(c: &S) -> bool {
    matches!(c.get("type").and_then(Jsv::js_str), Some("endplate" | "sheartab"))
}
/// `membersOf(c)` of a connection being read (as state.rs `members_of_v`).
fn members_of_s<S: Src>(c: &S) -> Vec<Option<&S::V>> {
    let g = |k: &str| c.get(k);
    match c.get("type").and_then(Jsv::js_str) {
        Some("splice" | "mitre") => vec![g("a"), g("b")],
        Some("gusset") => vec![g("support"), g("brace")],
        _ if is_beam_end_s(c) => vec![g("beam"), g("column")],
        _ => vec![g("column")],
    }
}

fn s_<T: Jsv>(v: Option<&T>) -> &str {
    s(v)
}

#[cfg(test)]
mod conn_index_tests {
    use super::*;

    /// The index decides as the scans do: every existing connection again is refused the same way, and a fresh one
    /// on a free joint is made by both.
    #[test]
    fn the_index_decides_as_the_scans() {
        let m = crate::sample::sample_model("Sample frame").expect("sample");
        let conns: Vec<Value> = m.state.list("connections").iter().map(JVal::to_value).collect();
        assert!(!conns.is_empty());
        for c in &conns {
            let mut a = m.state.clone();
            let mut b = m.state.clone();
            let slow = Tx { s: &mut a }.add_connection(Some(c));
            let mut ix = ConnIndex::of(&b);
            let fast = Tx { s: &mut b }.add_connection_in(Some(c), Some(&mut ix));
            assert_eq!(slow, fast, "{c}");
            assert_eq!(a.stringify(), b.stringify());
        }
        // a splice of two members that don't meet still goes through the same member checks
        let s = json!({"type": "splice", "a": "m7", "aEnd": "end", "b": "m404"});
        let (mut a, mut b) = (m.state.clone(), m.state.clone());
        let mut ix = ConnIndex::of(&b);
        assert_eq!(Tx { s: &mut a }.add_connection(Some(&s)), Tx { s: &mut b }.add_connection_in(Some(&s), Some(&mut ix)));
        assert_eq!(eq_key(Some(&json!(-0.0))), eq_key(Some(&json!(0))));
    }
}
/// S.15: the typed read of a file's text gives what the JSON read gives (same state and warnings, or the same error)
/// on the sample and 20,000 files made from it: fields of members, holes, copes, connections and params replaced by
/// values of every kind, dropped or added, lists of the wrong kind, members and connections duplicated or dropped,
/// then a third of them damaged as text (duplicated and escaped keys, cut files, stray bytes, deep nesting, numbers
/// out of range, lone surrogates, trailing text).
#[cfg(test)]
mod typed_read_tests {
    use super::*;

    #[test]
    fn typed_read_reads_as_the_json_does() {
        let mut typed = 0usize;
        let mut ok = 0usize;
        for t in corpus(20_000).iter().chain([r#""p""#.to_string(), "[]".into(), "{}".into(), "nul".into()].iter()) {
            let (a, b) = (digest(t), digest_json(t));
            assert_eq!(a, b, "{}", t.get(..t.len().min(400)).unwrap_or(""));
            if parse(t).is_ok_and(|v| v.is_object()) {
                assert!(crate::read_typed::parse_file(t).is_some(), "the typed read took every object");
                typed += 1;
            }
            ok += usize::from(a.starts_with("ok"));
        }
        assert!(typed > 17_000 && ok > 15_000, "{typed} typed, {ok} read");
    }

    /// S.16: the state held as records reads every file as the model before it did (one JSON value): the same state
    /// text and warnings, or the same error, on 24,000 random and broken files.
    #[test]
    fn state_reads_as_the_reference() {
        for t in corpus(24_000).iter().chain([r#""p""#.to_string(), "[]".into(), "{}".into(), "nul".into(), "5".into()].iter()) {
            if let Err(e) = crate::reference::check_read(t) {
                panic!("{e}\n{}", t.get(..t.len().min(400)).unwrap_or(""));
            }
        }
    }
    /// S.16: random edits (every Tx method, with arguments of every kind; several to a step) with undo and redo, from
    /// the sample, the starter state, an empty and a broken state and 400 states read from random files: the results,
    /// errors and state text after every step are the old model's.
    #[test]
    fn edits_as_the_reference() {
        let mut starts: Vec<Value> = vec![
            crate::sample::sample_model("Sample frame").expect("sample").state.to_value(),
            starter_state("S").to_value(),
            json!({}),
            json!({ "members": 5, "connections": [null, 3, {"id": "j1", "type": "endplate"}], "footings": "x", "seq": "a" }),
            Value::Null,
        ];
        for t in corpus(2_000).iter().step_by(5) {
            if let Ok((s, _)) = crate::reference::read_model(&Value::String(t.clone())) {
                starts.push(s);
            }
        }
        let mut steps = 0usize;
        for (i, st) in starts.iter().enumerate() {
            for k in 0..4u64 {
                let mut p = crate::reference::Picks::seeded((i as u64) * 7919 + k * 104_729 + 1);
                if let Err(e) = crate::reference::check_edits(st, &mut p, 40) {
                    panic!("start {i} seed {k}: {e}");
                }
                steps += 40;
            }
        }
        assert!(steps > 50_000, "{steps}");
    }

    /// A small deterministic generator (xorshift64*).
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }
        fn below(&mut self, n: usize) -> usize {
            usize::try_from(self.next() % (n.max(1) as u64)).unwrap_or(0)
        }
        fn chance(&mut self, k: usize) -> bool {
            self.below(k) == 0
        }
    }

    /// A value of any kind, the kinds a hostile file puts where the reader expects a number, a word or a list.
    fn junk(r: &mut Rng, depth: usize) -> Value {
        match r.below(if depth > 3 { 9 } else { 12 }) {
            0 => Value::Null,
            1 => json!(true),
            2 => json!(false),
            3 => json!(0),
            4 => json!(-0.0),
            5 => json!(r.below(5000) as f64 - 500.0),
            6 => json!(1.5e300),
            7 => json!(["", "web", "top", "start", "end", "cope", "A36", " W14x90 ", "m1", "beam", "1e3", "\u{7}x"][r.below(12)]),
            8 => json!(u64::MAX),
            9 => json!([junk(r, depth + 1), junk(r, depth + 1)]),
            10 => json!({ "x": junk(r, depth + 1) }),
            _ => json!([1, 2, 3]),
        }
    }

    /// The sample and the frames model, then fields of members, holes, copes, connections and their params replaced
    /// by junk, dropped or added; lists of the wrong kind; members and connections of other kinds.
    fn mutate(r: &mut Rng, base: &Value) -> Value {
        let mut v = base.clone();
        let n = 1 + r.below(12);
        for _ in 0..n {
            let list = ["members", "connections"][r.below(2)];
            let Some(a) = v.get_mut(list).and_then(Value::as_array_mut) else { continue };
            if a.is_empty() {
                continue;
            }
            let i = r.below(a.len());
            let Some(x) = a.get_mut(i) else { continue };
            match r.below(10) {
                0 => *x = junk(r, 0),
                1 | 2 => {
                    if let Some(o) = x.as_object_mut() {
                        let keys: Vec<String> = o.keys().cloned().collect();
                        if let Some(k) = keys.get(r.below(keys.len())) {
                            if r.chance(3) {
                                o.remove(k);
                            } else {
                                o.insert(k.clone(), junk(r, 0));
                            }
                        }
                    }
                }
                3 => {
                    if let Some(o) = x.as_object_mut() {
                        let ks = [
                            "id", "type", "profile", "material", "start", "end", "rotation", "position", "name", "phase", "cuts", "holes",
                            "params", "a", "b", "aEnd", "beam", "column", "brace", "support", "zz",
                        ];
                        o.insert(ks[r.below(ks.len())].to_string(), junk(r, 0));
                    }
                }
                4 => {
                    // a hole or a cope changed
                    for k in ["holes", "cuts"] {
                        if let Some(h) = x.get_mut(k).and_then(Value::as_array_mut) {
                            if r.chance(2) {
                                h.push(junk(r, 0));
                            }
                            if let Some(e) = h.first_mut().and_then(Value::as_object_mut) {
                                let ks = ["id", "face", "x", "y", "d", "kind", "end", "side", "length", "depth"];
                                e.insert(ks[r.below(ks.len())].to_string(), junk(r, 0));
                            }
                        }
                    }
                    if let Some(o) = x.as_object_mut()
                        && r.chance(3)
                    {
                        o.insert("holes".into(), json!([{ "face": "web", "x": 100, "y": 0, "d": 22, "id": "h7" }, null, 5]));
                        o.insert("cuts".into(), json!([{ "kind": "cope", "end": "start", "side": "top", "length": 100, "depth": 30 }]));
                    }
                }
                5 => {
                    if let Some(p) = x.get_mut("params").and_then(Value::as_object_mut) {
                        let keys: Vec<String> = p.keys().cloned().collect();
                        if let Some(k) = keys.get(r.below(keys.len())) {
                            p.insert(k.clone(), junk(r, 0));
                        }
                    } else if let Some(o) = x.as_object_mut() {
                        o.insert("params".into(), junk(r, 0));
                    }
                }
                6 => {
                    let dup = x.clone();
                    a.push(dup);
                }
                7 => {
                    a.remove(i);
                }
                8 => {
                    if let Some(o) = x.as_object_mut() {
                        o.insert(
                            "id".into(),
                            [json!("m1"), json!("j1"), json!("x"), json!("m100000"), json!("k3"), json!(7)][r.below(6)].clone(),
                        );
                    }
                }
                _ => {
                    if let Some(o) = x.as_object_mut() {
                        o.insert(
                            "type".into(),
                            json!(
                                ["beam", "column", "brace", "plate", "splice", "gusset", "endplate", "sheartab", "baseplate", "x"]
                                    [r.below(10)]
                            ),
                        );
                    }
                }
            }
        }
        if r.chance(20)
            && let Some(o) = v.as_object_mut()
        {
            let k = ["members", "connections"][r.below(2)];
            o.insert(k.into(), junk(r, 0));
        }
        v
    }

    /// Text-level damage: duplicated keys, escaped keys, cut files, a stray byte, deep nesting, a number too big.
    fn damage(r: &mut Rng, text: String) -> String {
        match r.below(14) {
            0 => {
                let cut = r.below(text.len());
                let mut c = cut;
                while !text.is_char_boundary(c) {
                    c -= 1;
                }
                text[..c].to_string()
            }
            1 => text.replacen("\"members\"", "\"m\\u0065mbers\"", 1),
            2 => text.replacen("{\"id\"", "{\"id\":\"m5\",\"id\"", 1 + r.below(3)),
            3 => text.replacen("\"params\":{", "\"params\":{\"bolts\":3,\"bolts\":\"x\",", 1 + r.below(3)),
            4 => text.replacen("\"members\":[", "\"members\":[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]],", 1),
            5 => text.replacen("\"d\":22", "\"d\":1e400", 1),
            6 => text.replacen("\"connections\":[", "\"connections\":[{\"zz\":[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]}],", 1),
            7 => {
                let mut b = text.into_bytes();
                let i = r.below(b.len());
                if let Some(x) = b.get_mut(i) {
                    *x = b"{}[],:\"\\ 0e-x"[r.below(13)];
                }
                String::from_utf8_lossy(&b).into_owned()
            }
            8 => format!("{text} x"),
            9 => format!("[{text}]"),
            10 => text.replacen("\"members\":", "\"members\":[],\"members\":", 1),
            11 => text.replacen("\"name\":\"", "\"name\":\"\\ud800", 1),
            _ => text,
        }
    }

    pub(super) fn corpus(n: usize) -> Vec<String> {
        let mut out = Vec::with_capacity(n);
        let sample = parse(&crate::sample::sample_model("Sample frame").expect("sample").to_json()).expect("sample json");
        let mut r = Rng(0x9e37_79b9_7f4a_7c15);
        for i in 0..n {
            let v = mutate(&mut r, &sample);
            let t = if i % 3 == 0 { crate::js::stringify_indent(&v, 1) } else { crate::js::stringify(&v) };
            out.push(if r.chance(3) { damage(&mut r, t) } else { t });
        }
        out
    }

    fn show(r: Res<(State, Vec<String>)>) -> String {
        match r {
            Ok((s, w)) => format!("ok {} {}", s.stringify(), w.join("|")),
            Err(e) => format!("err {e}"),
        }
    }
    /// The typed read of the text.
    pub(super) fn digest(text: &str) -> String {
        show(read_model(&Value::String(text.to_string())))
    }
    /// The JSON read: the text parsed, then read as a value.
    pub(super) fn digest_json(text: &str) -> String {
        show(read_model_json(text))
    }
}

#[cfg(test)]
mod rc_model_tests {
    use super::*;
    use crate::i18n::{F, t, t0};
    use serde_json::{Value, json};

    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }
    fn id(r: Res<Option<Value>>) -> Value {
        r.ok().flatten().unwrap_or(Value::Null)
    }
    fn call(m: &mut Model, op: &str, args: &[Value]) -> Res<Option<Value>> {
        let a = args.to_vec();
        m.change(op, move |tx| tx.call(op, &a))
    }

    #[test]
    fn rc_model_tx_oracle() {
        // oracle: node on app/model.js (Model over starterState, levels renamed to the catalog's "Level 1/2")
        let o: Value = serde_json::from_str(include_str!("../tests/data/rc_model_oracle.json")).unwrap_or(Value::Null);
        let mut a = Model::new(starter_state("T"));
        let beam = json!({ "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [4000, 0, 3000], "w": 300, "h": 600, "stir": { "bar": "#3", "hook": 135, "s": 250, "ends": { "len": 1200, "s": 125 }, "first": 50, "rule": { "k": "fixed", "n": 5 } } });
        let beam2 = json!({ "kind": "beam", "name": "B2", "a": [0, 0, 3000], "b": [4000, 0, 3000], "w": 300, "h": 600 });
        let col = json!({ "kind": "column", "name": "C1", "x": 0, "y": 0, "z0": 0, "z1": 3000, "w": 400, "d": 400, "phase": 2 });
        let wall = json!({ "kind": "wall", "name": "W1", "a": [0, 0], "b": [4000, 0], "z0": 0, "z1": 3000, "phase": 5 });
        let r1 = id(call(&mut a, "addRc", &[beam.clone()]));
        let r2 = id(call(&mut a, "addRc", &[col.clone()]));
        assert_eq!(r1, json!("r1"));
        assert_eq!(r2, json!("r2"));
        call(&mut a, "updateRc", &[r1.clone(), json!({ "h": 650, "top": { "bar": "#7", "n": 3 } })]).expect("update r1");
        call(&mut a, "updateRc", &[r2.clone(), json!({ "phase": 3 })]).expect("update r2 phase");
        call(&mut a, "setRcSettings", &[json!({ "code": "ec2", "fc": 35, "stock": 9000 })]).expect("settings");
        call(&mut a, "saveMeshType", &[json!({ "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 })]).expect("mesh M1");
        call(&mut a, "saveMeshType", &[json!({ "name": "M1", "dL": 8, "dC": 8, "pL": 200, "pC": 200 })]).expect("mesh M1 replaced");
        assert_eq!(
            call(&mut a, "saveMeshType", &[json!({ "name": "M2", "dL": 1 })]).err(),
            Some(crate::rc_detail::rc_err_text("mesh-type-dl", Some(&json!({ "min": 2, "max": 32 }))))
        );
        let loose = id(call(
            &mut a,
            "addLoose",
            &[json!([
                { "pts": [[0, 0, 0], [1000, 0, 0]], "db": 12.7, "rc": 50 },
                { "pts": [[0, 0, 0], [0, 800, 0]], "db": 19, "rc": 40, "bar": "#6" }
            ])],
        ));
        assert_eq!(loose, json!(["x3", "x4"]));
        call(&mut a, "removeLoose", &[json!([loose[0].clone()])]).expect("remove one loose");
        call(&mut a, "removeRc", &[json!([r2.clone()])]).expect("remove r2");
        call(&mut a, "deleteMeshType", &[json!("M1")]).expect("delete M1");
        call(&mut a, "saveMeshType", &[json!({ "name": "M3", "dL": 6, "dC": 6, "pL": 200, "pC": 200 })]).expect("mesh M3");
        call(&mut a, "removeLoose", &[Value::Null]).expect("remove all loose");
        assert_eq!(call(&mut a, "updateRc", &[json!("nope"), json!({ "h": 700 })]).err(), Some(t0("rc.err.gone")));
        assert_eq!(call(&mut a, "addRc", &[json!({ "kind": "footing" })]).err(), Some(t0("rc.err.kind")));
        assert_eq!(
            call(&mut a, "updateRc", &[r1.clone(), json!({ "phase": 0 })]).err(),
            Some(t("phase.err.number", &[("max", F::N(999.0))]))
        );
        call(&mut a, "setPhaseOf", &[json!([{ "kind": "rc", "id": r1 }]), json!(2)]).expect("set phase of r1");
        let r3 = id(call(&mut a, "addRc", &[wall.clone()]));
        assert_eq!(r3, json!("r5"));
        assert_eq!(norm(&a.state.to_value()), norm(&o["a"]["state"]));
        assert_eq!(a.to_json(), o["a"]["json"].as_str().unwrap_or(""));
        // Model B: the only element removed, nothing touched → rc taken away; no rule → version 2
        let mut b = Model::new(starter_state("B"));
        let b1 = id(call(&mut b, "addRc", &[beam2]));
        assert_eq!(b1, json!("r1"));
        call(&mut b, "removeRc", &[json!([b1])]).expect("remove b1");
        assert_eq!(norm(&b.state.to_value()), norm(&o["b"]["state"]));
        assert_eq!(b.to_json(), o["b"]["json"].as_str().unwrap_or(""));
        assert!(b.state.to_value().get("rc").is_none());
        // a file with rc read back: the cleaned structure, its warnings, the touched flag and its phases
        let mut m = Model::new(empty_state("Rd"));
        let file = json!({
            "format": "detailcraft", "name": "Rd", "version": 4,
            "rc": {
                "settings": { "code": "ec2", "stock": 9000 },
                "elements": [
                    { "id": "r1", "phase": 2, "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [4000, 0, 3000], "w": 300, "h": 600 },
                    { "id": "r2", "kind": "footing" }
                ],
                "loose": [{ "id": "x1", "pts": [[0, 0, 0], [1000, 0, 0]], "db": 12.7, "rc": 50 }, { "id": "x2", "pts": [[0, 0, 0]] }],
                "meshTypes": [{ "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 }],
                "touched": true
            }
        });
        let warnings = m.load(&Value::from(serde_json::to_string(&file).unwrap_or_default())).unwrap_or_default();
        let st = m.state.to_value();
        let rc = &st["rc"];
        assert_eq!(rc["settings"]["code"], json!("ec2"));
        assert_eq!(rc["settings"]["stock"].as_f64(), Some(9000.0));
        assert_eq!(rc["elements"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(rc["elements"][0]["id"], json!("r1"));
        assert_eq!(rc["elements"][0]["phase"].as_f64(), Some(2.0));
        assert_eq!(rc["loose"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(rc["loose"][0]["id"], json!("x1"));
        assert_eq!(rc["loose"][0]["bar"], json!("#4"));
        assert_eq!(rc["meshTypes"][0]["name"], json!("M1"));
        assert_eq!(rc["touched"], json!(true));
        assert!(rc.get("warnings").is_none());
        assert_eq!(warnings.len(), 2);
        assert!(st["phases"].as_array().is_some_and(|a| a.iter().any(|p| p["n"].as_f64() == Some(2.0))));
    }
}

#[cfg(test)]
mod mitre_model_tests {
    use super::*;
    use crate::i18n::t0;
    use serde_json::{Value, json};

    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }
    fn id(r: Res<Option<Value>>) -> Value {
        r.ok().flatten().unwrap_or(Value::Null)
    }
    fn call(m: &mut Model, op: &str, args: &[Value]) -> Res<Option<Value>> {
        let a = args.to_vec();
        m.change(op, move |tx| tx.call(op, &a))
    }

    #[test]
    fn mitre_model_tx_oracle() {
        // oracle: node on app/model.js (addConnection/updateConnection of a mitre, file read of mitre connections)
        let o: Value = serde_json::from_str(include_str!("../tests/data/mitre_model_oracle.json")).unwrap_or(Value::Null);
        let mut a = Model::new(starter_state("M"));
        let m1 = id(call(&mut a, "addMember", &[json!({ "type": "beam", "profile": "W12x50", "start": [0, 0, 0], "end": [4000, 0, 0] })]));
        let m2 =
            id(call(&mut a, "addMember", &[json!({ "type": "beam", "profile": "W12x50", "start": [4000, 0, 0], "end": [4000, 3000, 0] })]));
        assert_eq!(m1, json!("m1"));
        assert_eq!(m2, json!("m2"));
        let j1 = id(call(
            &mut a,
            "addConnection",
            &[json!({ "type": "mitre", "a": m1, "aEnd": "end", "b": m2, "bEnd": "start", "params": { "plates": 0, "tp": 16 } })],
        ));
        assert_eq!(j1, json!("j3"));
        assert_eq!(
            call(&mut a, "addConnection", &[json!({ "type": "mitre", "a": m1, "aEnd": "end", "b": m2, "bEnd": "end" })]).err(),
            Some(t0("model.err.end-taken"))
        );
        assert_eq!(
            call(&mut a, "addConnection", &[json!({ "type": "mitre", "a": m2, "aEnd": "start", "b": m1, "bEnd": "start" })]).err(),
            Some(t0("model.err.end-taken"))
        );
        assert_eq!(
            call(&mut a, "addConnection", &[json!({ "type": "mitre", "a": m1, "aEnd": "start", "b": m1, "bEnd": "end" })]).err(),
            Some(t0("model.err.conn-gone"))
        );
        assert_eq!(
            call(&mut a, "addConnection", &[json!({ "type": "mitre", "a": m1, "aEnd": "start", "b": "m999", "bEnd": "start" })]).err(),
            Some(t0("model.err.conn-gone"))
        );
        call(&mut a, "updateConnection", &[j1, json!({ "mGap": 6, "stiffs": 1, "plateGrade": "A572 Gr 50" })]).expect("update j3");
        assert_eq!(norm(&a.state.to_value()), norm(&o["a"]["state"]));
        assert_eq!(a.to_json(), o["a"]["json"].as_str().unwrap_or(""));
        // a file with mitre connections: params cleaned against the mitre defaults, a===b or missing member dropped
        let file = json!({
            "format": "detailcraft", "version": 2, "name": "MR",
            "grids": { "x": [{ "label": "1", "at": 0 }], "y": [{ "label": "A", "at": 0 }] },
            "levels": [{ "name": "Level 1", "z": 0 }],
            "members": [
                { "id": "m1", "type": "beam", "profile": "W12x50", "material": "A992", "start": [0, 0, 0], "end": [4000, 0, 0] },
                { "id": "m2", "type": "beam", "profile": "W12x50", "material": "A992", "start": [4000, 0, 0], "end": [4000, 3000, 0] },
            ],
            "connections": [
                { "id": "j1", "type": "mitre", "a": "m1", "aEnd": "end", "b": "m2", "bEnd": "start", "params": { "mGap": 4, "tp": 99999, "plates": "yes", "grade": "", "stiffT": 14 } },
                { "id": "j2", "type": "mitre", "a": "m1", "aEnd": "start", "b": "m2", "bEnd": "end", "params": { "mGap": 3, "plates": 0 } },
                { "id": "j3", "type": "mitre", "a": "m1", "aEnd": "start", "b": "m1", "bEnd": "end", "params": {} },
                { "id": "j4", "type": "mitre", "a": "m1", "aEnd": "start", "b": "m9", "bEnd": "end", "params": {} },
            ],
            "footings": [], "stairs": [], "bolts": [], "profiles": [], "phases": [{ "n": 1, "name": "" }], "numbering": { "perPhase": true }, "issues": []
        });
        let mut m = Model::new(starter_state("X"));
        let warnings = m.load(&Value::from(serde_json::to_string(&file).unwrap_or_default())).expect("load");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains('2'));
        assert_eq!(norm(&m.state.to_value()), norm(&o["read"]["state"]));
        let conns = crate::state::conns(&m.state);
        assert_eq!(conns.len(), 2);
        assert_eq!(conns[0].kind, "mitre");
        assert_eq!(conns[0].a_end, "end");
        assert_eq!(conns[0].b_end, "start");
        assert_eq!(conns[0].p("mGap"), 4.0);
        assert_eq!(conns[0].p("tp"), 20.0);
        assert_eq!(conns[0].p("plates"), 1.0);
        assert_eq!(conns[0].p("stiffT"), 14.0);
        assert_eq!(conns[1].a_end, "start");
        assert_eq!(conns[1].b_end, "end");
        assert_eq!(conns[1].p("mGap"), 3.0);
        assert_eq!(conns[1].p("plates"), 0.0);
    }
}

/// 0.16.0 / 0.14 additions to the model (modelFromImport, the weld QC and spot welds, edge preparations and cone
/// holes, corbels, generator stairs, plant records, the member `panel`/`gen`/`noLift` fields): expected values are a
/// Node run of the reference (`tests/data/model_oracle.json`; model.js at detailcraft-v0.16.0 with the 0.16.0 English
/// catalog): 9 imports, 54 loss codes, 6 loss texts, 4 files read (`weldQcSpotCorbels`, `memberFields`, `plantBad`,
/// `genMemberOnly`) and 47 edits on a starter model.
#[cfg(test)]
mod model_016_tests {
    use super::*;
    use serde_json::{Value, json};

    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }
    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/data/model_oracle.json")).unwrap_or(Value::Null)
    }

    #[test]
    fn model_from_import_oracle() {
        let o = oracle();
        for c in o["lossCodes"].as_array().into_iter().flatten() {
            let what = c["what"].as_str().unwrap_or("");
            assert_eq!(Value::from(import_loss_code(what, c.get("v"))), c["code"], "importLossCode {c}");
        }
        for c in o["lossTexts"].as_array().into_iter().flatten() {
            assert_eq!(import_loss_text(c.get("losses")), c["text"].as_str().unwrap_or(""), "importLossText {c}");
        }
        for c in o["imports"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            let r = &c["result"];
            let res = model_from_import(c.get("got"));
            if let Some(err) = r.get("error") {
                assert_eq!(res.err().as_deref(), err.as_str(), "{name}: the error");
                continue;
            }
            let out = res.unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(Value::from(out.dropped), r["dropped"], "{name}: dropped");
            assert_eq!(norm(&Value::Array(out.notes.clone())), norm(&r["notes"]), "{name}: notes");
            assert_eq!(norm(&Value::Array(out.losses.clone())), norm(&r["losses"]), "{name}: losses");
            assert_eq!(
                import_loss_text(Some(&Value::Array(out.losses.clone()))),
                r["lossText"].as_str().unwrap_or(""),
                "{name}: loss text"
            );
            assert_eq!(norm(&out.model.state.to_value()), norm(&r["state"]), "{name}: state");
            assert_eq!(out.model.to_json(), r["json"].as_str().unwrap_or(""), "{name}: json");
            assert_eq!(out.model.can_undo(), r["canUndo"].as_bool().unwrap_or(false), "{name}: canUndo");
            assert_eq!(out.model.version, r["version"].as_u64().unwrap_or(0), "{name}: version");
        }
    }

    #[test]
    fn model_read_weld_prep_corbel_plant_oracle() {
        let o = oracle();
        for c in o["reads"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            let file = serde_json::to_string(&c["file"]).unwrap_or_default();
            let r = &c["result"];
            // the typed read of the text and the plain JSON read agree, and are the reference's
            let (state, warnings) = read_model(&Value::String(file.clone())).unwrap_or_else(|e| panic!("{name}: {e}"));
            let (state_j, warnings_j) = read_model_json(&file).unwrap_or_else(|e| panic!("{name} json: {e}"));
            assert_eq!(norm(&state_j.to_value()), norm(&state.to_value()), "{name}: typed read agrees with the JSON read");
            assert_eq!(warnings_j, warnings, "{name}: same warnings both ways");
            let wv = Value::Array(warnings.iter().map(|w| Value::from(w.as_str())).collect());
            assert_eq!(wv, r["warnings"], "{name}: warnings");
            assert_eq!(norm(&state.to_value()), norm(&r["state"]), "{name}: state");
            let mut m = Model::new(starter_state("X"));
            m.load(&Value::String(file)).unwrap_or_else(|e| panic!("{name}: load {e}"));
            assert_eq!(m.to_json(), r["json"].as_str().unwrap_or(""), "{name}: json");
        }
    }

    #[test]
    fn model_edits_weld_prep_corbel_stair_oracle() {
        let o = oracle();
        let mut edit = Model::new(starter_state("E"));
        let mut log: Vec<Value> = Vec::new();
        let run = |edit: &mut Model, log: &mut Vec<Value>, label: &str, op: &str, args: Vec<Value>| -> Option<String> {
            let res = edit.change(label, |tx| tx.call(op, &args));
            match res {
                Ok(Some(v)) => {
                    log.push(json!({ "op": op, "ok": norm(&v) }));
                    v.as_str().map(str::to_string)
                }
                Ok(None) => {
                    log.push(json!({ "op": op, "ok": null }));
                    None
                }
                Err(e) => {
                    log.push(json!({ "op": op, "error": e }));
                    None
                }
            }
        };
        let id = |x: Option<String>| x.unwrap_or_default();
        let plate = id(run(
            &mut edit,
            &mut log,
            "add plate",
            "addMember",
            vec![
                json!({ "type": "plate", "profile": "PL20x200", "material": "A36", "name": "P1", "start": [0, 0, 0], "end": [0, 0, 300] }),
            ],
        ));
        let beam = id(run(
            &mut edit,
            &mut log,
            "add beam",
            "addMember",
            vec![
                json!({ "type": "beam", "profile": "W12x50", "material": "A992", "name": "B1", "start": [1000, 0, 0], "end": [5000, 0, 0], "panel": "PNL1", "gen": "w1:k1", "noLift": true }),
            ],
        ));
        run(
            &mut edit,
            &mut log,
            "add beam 2",
            "addMember",
            vec![
                json!({ "type": "beam", "profile": "W12x50", "material": "A992", "name": "B2", "start": [1000, 3000, 0], "end": [5000, 3000, 0], "gen": "zz:k", "noLift": false }),
            ],
        );
        run(&mut edit, &mut log, "noLift off", "updateMember", vec![json!(beam), json!({ "noLift": false })]);
        run(&mut edit, &mut log, "noLift on", "updateMember", vec![json!(beam), json!({ "noLift": true })]);
        run(&mut edit, &mut log, "panel off", "updateMember", vec![json!(beam), json!({ "panel": null })]);
        run(&mut edit, &mut log, "panel on", "updateMember", vec![json!(beam), json!({ "panel": "P2" })]);
        let p1 = run(
            &mut edit,
            &mut log,
            "prep 1",
            "addPrep",
            vec![json!(plate), json!({ "edge": 0, "type": "v", "angle": 45, "land": 2, "gap": 1, "side": "near" })],
        );
        run(
            &mut edit,
            &mut log,
            "prep dup edge",
            "addPrep",
            vec![json!(plate), json!({ "edge": 0, "type": "bevel", "angle": 30, "land": 0, "gap": 0, "side": "far" })],
        );
        run(
            &mut edit,
            &mut log,
            "prep 2",
            "addPrep",
            vec![json!(plate), json!({ "edge": 3, "type": "double-v", "angle": 60, "land": 1, "gap": 2 })],
        );
        run(&mut edit, &mut log, "prep beam", "addPrep", vec![json!(beam), json!({ "edge": 0, "type": "v", "angle": 45, "land": 2 })]);
        run(&mut edit, &mut log, "prep bad", "addPrep", vec![json!(plate), json!({ "edge": 0, "type": "x", "angle": 45, "land": 2 })]);
        run(
            &mut edit,
            &mut log,
            "prep edge gone",
            "addPrep",
            vec![json!(plate), json!({ "edge": 9, "type": "v", "angle": 45, "land": 2 })],
        );
        run(&mut edit, &mut log, "prep land", "addPrep", vec![json!(plate), json!({ "edge": 1, "type": "v", "angle": 45, "land": 25 })]);
        run(&mut edit, &mut log, "prep gone", "addPrep", vec![json!("nope"), json!({ "edge": 0, "type": "v", "angle": 45, "land": 2 })]);
        run(&mut edit, &mut log, "prep remove", "removePrep", vec![json!(plate), json!(p1)]);
        let p3 = run(
            &mut edit,
            &mut log,
            "_prep3",
            "addPrep",
            vec![json!(plate), json!({ "edge": 1, "type": "bevel", "angle": 20, "land": 0, "gap": 0, "side": "far" })],
        );
        run(&mut edit, &mut log, "prep remove last", "removePrep", vec![json!(plate), json!(p3)]);
        let hole =
            id(run(&mut edit, &mut log, "hole", "addHole", vec![json!(plate), json!({ "face": "plate", "x": 10, "y": 0, "d": 18 })]));
        run(&mut edit, &mut log, "cone off", "setHoleCone", vec![json!(plate), json!(hole), Value::Null]);
        run(&mut edit, &mut log, "cone wide", "setHoleCone", vec![json!(plate), json!(hole), json!({ "D": 10 })]);
        run(&mut edit, &mut log, "cone", "setHoleCone", vec![json!(plate), json!(hole), json!({ "D": 30, "angle": 90, "side": "far" })]);
        run(&mut edit, &mut log, "cone deep", "setHoleCone", vec![json!(plate), json!(hole), json!({ "D": 100, "angle": 20 })]);
        run(&mut edit, &mut log, "cone bad", "setHoleCone", vec![json!(plate), json!(hole), json!({ "D": 30, "angle": 5 })]);
        run(&mut edit, &mut log, "cone no hole", "setHoleCone", vec![json!(plate), json!("h999"), json!({ "D": 30 })]);
        run(&mut edit, &mut log, "cone no member", "setHoleCone", vec![json!("nope"), json!(hole), json!({ "D": 30 })]);
        run(&mut edit, &mut log, "weld class", "setWeldClass", vec![json!("EXC2")]);
        run(&mut edit, &mut log, "weld class bad", "setWeldClass", vec![json!("EXC9")]);
        run(&mut edit, &mut log, "weld class 2", "setWeldClass", vec![json!("EXC3")]);
        run(
            &mut edit,
            &mut log,
            "weld override",
            "setWeldOverride",
            vec![json!("conn"), json!("j1"), json!({ "cls": "EXC2", "treatment": "flush" })],
        );
        run(
            &mut edit,
            &mut log,
            "weld overrides",
            "setWeldOverrides",
            vec![
                json!([{ "scope": "conn", "id": "j1" }, { "scope": "asm", "id": beam }, { "scope": "x", "id": "j2" }]),
                json!({ "treatment": "peened" }),
            ],
        );
        run(&mut edit, &mut log, "weld override asm", "setWeldOverride", vec![json!("asm"), json!(beam), json!({ "cls": "EXC4" })]);
        run(&mut edit, &mut log, "weld override bad id", "setWeldOverride", vec![json!("conn"), json!("Bad Id"), json!({ "cls": "EXC2" })]);
        run(&mut edit, &mut log, "weld treatments", "setWeldTreatments", vec![json!(["Flush", "flush", "", "Peened", "Flush"])]);
        run(&mut edit, &mut log, "weld treatments null", "setWeldTreatments", vec![Value::Null]);
        run(&mut edit, &mut log, "weld treatments empty", "setWeldTreatments", vec![json!([])]);
        run(
            &mut edit,
            &mut log,
            "spot",
            "addSpotWelds",
            vec![json!([
                { "p": [0, 0, 0], "on": plate, "d": 12, "name": "S1" },
                { "p": [1, 2, 3], "on": beam },
                { "p": [1] },
                "x",
                { "p": [0, 0, 0], "on": "bad on" },
                { "p": [0, 0, 0], "on": beam, "name": "  " }
            ])],
        );
        let spot1: Vec<String> =
            arr(edit.state.get("spotWelds")).iter().filter_map(|w| w.get("id").and_then(Value::as_str).map(str::to_string)).collect();
        run(&mut edit, &mut log, "spot remove one", "removeSpotWelds", vec![json!([spot1.first().cloned().unwrap_or_default()])]);
        run(&mut edit, &mut log, "spot remove bad ids", "removeSpotWelds", vec![json!("x")]);
        run(&mut edit, &mut log, "spot remove all", "removeSpotWelds", vec![Value::Null]);
        run(&mut edit, &mut log, "spot add", "addSpotWelds", vec![json!([{ "p": [5, 5, 5], "on": beam, "d": 20 }])]);
        run(&mut edit, &mut log, "spot remove none", "removeSpotWelds", vec![json!(["nope"])]);
        let gs = id(run(
            &mut edit,
            &mut log,
            "gen stair",
            "addStair",
            vec![json!({ "gen": 1, "rule": "ibc", "rise": 3200, "width": 1100, "treadType": "chequer" })],
        ));
        run(
            &mut edit,
            &mut log,
            "gen stair update",
            "updateStair",
            vec![json!(gs), json!({ "dir": 90, "rise": 3600, "landings": 1, "landingDepth": 1100 })],
        );
        run(&mut edit, &mut log, "straight stair", "addStair", vec![json!({ "rise": 3000, "width": 1000 })]);
        run(&mut edit, &mut log, "gen stair bad", "addStair", vec![json!({ "gen": 1, "rise": 5 })]);
        run(&mut edit, &mut log, "gen stair rm", "removeStairs", vec![json!([gs])]);

        assert_eq!(norm(&Value::Array(log)), norm(&o["edits"]["log"]), "the edit log");
        assert_eq!(norm(&edit.state.to_value()), norm(&o["edits"]["state"]), "the state after the edits");
        assert_eq!(edit.to_json(), o["edits"]["json"].as_str().unwrap_or(""), "the saved text");
        let undo: Vec<Value> = edit.undo_stack.iter().map(|s| Value::from(s.label.as_str())).collect();
        assert_eq!(Value::Array(undo), o["edits"]["undo"], "the undo labels");
    }
}
