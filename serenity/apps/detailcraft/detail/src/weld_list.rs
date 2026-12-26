//! weld-list.js — what a quality check needs to know about the welds, the weld list, and spot welds read from a CSV
//! file. No DOM. Millimeters.
//!
//! Welds are worked out from the model (`build.rs`) and never stored, so what a person says about them is kept by
//! stable ids: `state.weldQc` (the project's execution class EXC1–EXC4, a class/treatment per connection and per
//! assembly, and the project's own treatment list). Each value is looked up on its own: the connection's, else the
//! assembly's, else the project's (class) or nothing (treatment). `EXC1` to `EXC4` are only labels; nothing here reads
//! or applies an execution standard.
//!
//! Spot welds cannot be derived, so they are stored: `state.spotWelds = [{ id 'q<n>', p, on, d?, name? }]`. Like loose
//! bolts they stay where they are when the model around them moves.
//!
//! Expected values in the tests are a Node run of the reference (`tests/data/weld_list_oracle.json`).
//! Open: the Welds tab (`weld-ui.js`, slice DET-011) and the weld blocks of Properties are UI; the model's read
//! cleaning (`model.rs`, DET-022) calls [`clean_weld_qc`] and [`clean_spot`], and its edits (`setWeldClass`,
//! `setWeldOverride`, `setWeldOverrides`, `setWeldTreatments`, `addSpotWelds`, `removeSpotWelds`) store the record.

use crate::build::{Built, Part};
use crate::csv::cell;
use crate::geom::{V3, len, sub, to_local, to_world};
use crate::i18n::t0;
use crate::js::{
    Obj, clean_text, fixed_num, hypot, hypot3, locale_compare_num, max, min, num, num_to_string, p3v, slice16, to_js_string, trim, truthy,
};
use crate::marks::Marks;
use crate::plate_shape::{centroid, in_polygon, tessellate_loop};
use crate::store::State;
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// The labels a person picks between (`CLASSES`).
pub const CLASSES: [&str; 4] = ["EXC1", "EXC2", "EXC3", "EXC4"];
/// `MAX_SPOTS`.
pub const MAX_SPOTS: usize = 20_000;
/// `MAX_TREATMENTS`.
pub const MAX_TREATMENTS: usize = 40;
/// `SPOT_TOL`: how far from a plate face a spot weld may sit, mm.
pub const SPOT_TOL: f64 = 5.0;
/// `COLUMNS`: the weld list's columns, in table and CSV order.
pub const COLUMNS: [&str; 11] = ["mark", "parts", "kind", "size", "length", "class", "treatment", "x", "y", "z", "name"];

/// `text(v, max)`.
fn text(v: Option<&Value>, max_len: usize) -> String {
    clean_text(v, max_len)
}
/// `text(s, max)` of a string already read.
fn text_str(s: &str, max_len: usize) -> String {
    crate::js::clean_str(s, max_len)
}
/// `ID_RE = /^[a-z]\d+(\.[A-Za-z0-9_-]+)*$/`.
fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0usize;
    if b.first().is_none_or(|c| !c.is_ascii_lowercase()) {
        return false;
    }
    i += 1;
    let d0 = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == d0 {
        return false;
    }
    while i < b.len() {
        if b[i] != b'.' {
            return false;
        }
        i += 1;
        let g0 = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'-') {
            i += 1;
        }
        if i == g0 {
            return false;
        }
    }
    true
}
/// `o[k]` of a plain object (undefined for anything else).
fn prop<'a>(o: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    o.and_then(Value::as_object).and_then(|m| m.get(k))
}
/// The first truthy value as a string (`a || b || ''`).
fn first_text(vs: &[Option<&Value>]) -> String {
    for v in vs {
        if let Some(x) = v
            && truthy(Some(x))
        {
            return to_js_string(x);
        }
    }
    String::new()
}

/// `defaultTreatments()`.
pub fn default_treatments() -> Vec<String> {
    vec![t0("weld.treat.as-welded"), t0("weld.treat.flush"), t0("weld.treat.dressed"), t0("weld.treat.peened")]
}
/// `treatmentsOf(state)`: the project's own list, else the usual one (a non-array is not a list the model stores, and
/// reads as the usual one).
pub fn treatments_of(state: &State) -> Vec<String> {
    if let Some(Value::Array(a)) = prop(state.get("weldQc"), "treatments") {
        return a.iter().map(to_js_string).collect();
    }
    default_treatments()
}
/// `cleanTreatments(list)`.
pub fn clean_treatments(list: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let items: &[Value] = match list {
        Some(Value::Array(a)) => a,
        _ => &[],
    };
    for x in items {
        let v = text(Some(x), 40);
        if !v.is_empty() && !out.contains(&v) && out.len() < MAX_TREATMENTS {
            out.push(v);
        }
    }
    out
}
/// `cleanOverrides(o)`.
fn clean_overrides(o: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(Value::Object(m)) = o else { return out };
    for (id, v) in m.iter().take(40_000) {
        if !id_ok(id) || !truthy(Some(v)) {
            continue;
        }
        let Value::Object(vm) = v else { continue };
        let mut x = Map::new();
        if let Some(cls) = vm.get("cls").and_then(Value::as_str)
            && CLASSES.contains(&cls)
        {
            x.insert("cls".into(), Value::from(cls));
        }
        let tr = text(vm.get("treatment"), 40);
        if !tr.is_empty() {
            x.insert("treatment".into(), Value::from(tr));
        }
        if !x.is_empty() {
            out.insert(id.clone(), Value::Object(x));
        }
    }
    out
}
/// `cleanWeldQc(raw)`: the stored record from an untrusted value; null when it says nothing.
pub fn clean_weld_qc(raw: &Value) -> Option<Value> {
    let Value::Object(m) = raw else { return None };
    let mut out = Map::new();
    if let Some(cls) = m.get("cls").and_then(Value::as_str)
        && CLASSES.contains(&cls)
    {
        out.insert("cls".into(), Value::from(cls));
    }
    for k in ["conn", "asm"] {
        let o = clean_overrides(m.get(k));
        if !o.is_empty() {
            out.insert(k.to_string(), Value::Object(o));
        }
    }
    if let Some(Value::Array(_)) = m.get("treatments") {
        let list: Vec<Value> = clean_treatments(m.get("treatments")).into_iter().map(Value::from).collect();
        out.insert("treatments".into(), Value::Array(list));
    }
    if out.is_empty() { None } else { Some(Value::Object(out)) }
}
/// `cleanSpot(w)`: one stored spot weld from an untrusted value (without its id); null when it is not one.
pub fn clean_spot(w: &Value) -> Option<Value> {
    let Value::Object(m) = w else { return None };
    let pv = m.get("p")?.as_array()?;
    if pv.len() != 3 {
        return None;
    }
    let p: Vec<f64> = pv.iter().map(|v| num(Some(v))).collect();
    if p.iter().any(|v| !v.is_finite() || v.abs() > 1e7) {
        return None;
    }
    let on_s = match m.get("on") {
        None => "undefined".to_string(),
        Some(v) => to_js_string(v),
    };
    let on = if id_ok(&on_s) { on_s } else { String::new() };
    let mut out = Map::new();
    out.insert("p".into(), Value::Array(p.iter().map(|v| Value::from(*v)).collect()));
    out.insert("on".into(), Value::from(on));
    let d = match m.get("d") {
        None => f64::NAN,
        Some(v) => num(Some(v)),
    };
    if d > 0.0 && d <= 100.0 {
        out.insert("d".into(), Value::from(d));
    }
    let name = text(m.get("name"), 40);
    if !name.is_empty() {
        out.insert("name".into(), Value::from(name));
    }
    Some(Value::Object(out))
}

/// The class and treatment of a weld: `{ conn, asm }` where either is a connection id / main part id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effective {
    pub cls: String,
    pub treatment: String,
}
impl Effective {
    pub fn j(&self) -> Value {
        Obj::new().set("cls", self.cls.as_str()).set("treatment", self.treatment.as_str()).done()
    }
}
fn effective_q(q: Option<&Value>, conn: Option<&str>, asm: Option<&str>) -> Effective {
    let c = conn.filter(|s| !s.is_empty()).and_then(|id| prop(prop(q, "conn"), id));
    let a = asm.filter(|s| !s.is_empty()).and_then(|id| prop(prop(q, "asm"), id));
    Effective {
        cls: first_text(&[prop(c, "cls"), prop(a, "cls"), prop(q, "cls")]),
        treatment: first_text(&[prop(c, "treatment"), prop(a, "treatment")]),
    }
}
/// `effective(state, ref)`: the class and treatment of a weld (`ref = { conn, asm }`).
pub fn effective(state: &State, conn: Option<&str>, asm: Option<&str>) -> Effective {
    effective_q(state.get("weldQc"), conn, asm)
}

/// `partMiddle(p)`: the middle of a part: of a shaped plate its centroid, else halfway along it at the middle of its
/// section.
pub fn part_middle(p: &Part) -> V3 {
    if let Some(o) = &p.outline
        && truthy(Some(o))
    {
        let c = centroid(o);
        return to_world(&p.frame, c[0], c[1], 0.0, p.voff);
    }
    to_world(&p.frame, p.length / 2.0, 0.0, 0.0, p.voff)
}

/// A target of the class and treatment choice (`MW.705`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub scope: &'static str,
    pub id: String,
    pub own: Effective,
    pub above: Effective,
}
impl Target {
    pub fn j(&self) -> Value {
        Obj::new().set("scope", self.scope).set("id", self.id.as_str()).set("own", self.own.j()).set("above", self.above.j()).done()
    }
}
/// What a selection of connections, members and stairs stands for: targets (each once) and the refs skipped.
#[derive(Clone, Debug)]
pub struct Many {
    pub targets: Vec<Target>,
    pub skipped: Vec<Value>,
}
impl Many {
    pub fn j(&self) -> Value {
        Obj::new()
            .set("targets", Value::Array(self.targets.iter().map(Target::j).collect()))
            .set("skipped", Value::Array(self.skipped.clone()))
            .done()
    }
}
/// `manyTargets(state, built, marks, refs)`: what class and treatment apply to when several things are picked.
/// `refs = [{ kind, id }]`. A connection with welds is its own target; a member or stair stands for the welded
/// assemblies of its parts. Everything else (no welds) is skipped. A target named twice is taken once.
pub fn many_targets(state: &State, built: &Built, marks: &Marks, refs: &[Value]) -> Many {
    let mut conns: HashSet<String> = HashSet::new();
    let mut mains: HashSet<String> = HashSet::new();
    for w in &built.welds {
        if let Some(c) = w.conn.as_deref().filter(|s| !s.is_empty()) {
            conns.insert(c.to_string());
        }
        if let Some(m) = marks.asm_of(&w.between[1]) {
            mains.insert(m.to_string());
        }
    }
    let mut targets: Vec<Target> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut skipped: Vec<Value> = Vec::new();
    let q = state.get("weldQc");
    let mut add = |scope: &'static str, id: &str, above: Effective| {
        let own_o = prop(prop(q, scope), id);
        let own = Effective { cls: first_text(&[prop(own_o, "cls")]), treatment: first_text(&[prop(own_o, "treatment")]) };
        let key = format!("{scope}:{id}");
        let t = Target { scope, id: id.to_string(), own, above };
        match index.get(&key) {
            Some(&i) => {
                if let Some(slot) = targets.get_mut(i) {
                    *slot = t;
                }
            }
            None => {
                index.insert(key, targets.len());
                targets.push(t);
            }
        }
    };
    let mut stair_parts: HashMap<String, Vec<String>> = HashMap::new();
    for p in &built.parts {
        if let Some(st) = p.stair.as_deref().filter(|s| !s.is_empty()) {
            stair_parts.entry(st.to_string()).or_default().push(p.id.clone());
        }
    }
    for r in refs {
        let kind = r.get("kind").and_then(Value::as_str).unwrap_or("");
        let id = r.get("id").and_then(Value::as_str).unwrap_or("");
        if kind == "conn" && conns.contains(id) {
            if let Some(main) = built.welds.iter().find(|w| w.conn.as_deref() == Some(id)).map(|w| w.between[1].clone()) {
                let above = effective(state, None, marks.asm_of(&main));
                add("conn", id, above);
            }
            continue;
        }
        let parts: Vec<String> = match kind {
            "member" => vec![id.to_string()],
            "stair" => stair_parts.get(id).cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        let found: Vec<String> =
            parts.iter().filter_map(|p| marks.asm_of(p)).filter(|id| !id.is_empty() && mains.contains(*id)).map(str::to_string).collect();
        if found.is_empty() {
            skipped.push(r.clone());
        }
        for id in found {
            let above = effective(state, None, None);
            add("asm", &id, above);
        }
    }
    Many { targets, skipped }
}

/// A row of the weld list.
#[derive(Clone, Debug, PartialEq)]
pub struct WeldRow {
    pub mark: String,
    pub parts: String,
    pub kind: String,
    /// `size`: a number for a derived weld, `None` for a spot weld without a diameter (the JS's `''`).
    pub size: Option<f64>,
    /// `length`: a number for a derived weld, `None` for a spot weld (the JS's `''`).
    pub length: Option<f64>,
    pub class: String,
    pub treatment: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub name: String,
}
impl WeldRow {
    fn cell_json(v: Option<f64>) -> Value {
        v.map_or_else(|| Value::String(String::new()), Value::from)
    }
    pub fn j(&self) -> Value {
        Obj::new()
            .set("mark", self.mark.as_str())
            .set("parts", self.parts.as_str())
            .set("kind", self.kind.as_str())
            .set("size", Self::cell_json(self.size))
            .set("length", Self::cell_json(self.length))
            .set("class", self.class.as_str())
            .set("treatment", self.treatment.as_str())
            .set("x", self.x)
            .set("y", self.y)
            .set("z", self.z)
            .set("name", self.name.as_str())
            .done()
    }
}
fn by_mark(a: &WeldRow, b: &WeldRow) -> Ordering {
    let c = locale_compare_num(&a.mark, &b.mark);
    if c < 0.0 {
        return Ordering::Less;
    }
    if c > 0.0 {
        return Ordering::Greater;
    }
    let c = locale_compare_num(&a.parts, &b.parts);
    if c < 0.0 {
        Ordering::Less
    } else if c > 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}
/// `weldRows(state, built, marks)`: one row per weld the model holds, then one per spot weld, each group in assembly
/// mark order. A derived weld's x, y, z is the middle of the welded part (the second of the two it joins).
pub fn weld_rows(state: &State, built: &Built, marks: &Marks) -> Vec<WeldRow> {
    let asm_of = |id: &str| marks.asm_of(id).unwrap_or("");
    let mark_of = |id: &str| marks.asm_mark(asm_of(id)).unwrap_or("");
    let mut welds: Vec<WeldRow> = Vec::new();
    for w in &built.welds {
        let Some(on) = built.get(&w.between[1]) else { continue };
        let q = effective(state, w.conn.as_deref(), Some(asm_of(&on.id)));
        let [x, y, z] = part_middle(on);
        let parts: Vec<&str> = w.between.iter().filter_map(|id| marks.part_mark(id)).filter(|s| !s.is_empty()).collect();
        welds.push(WeldRow {
            mark: mark_of(&on.id).to_string(),
            parts: parts.join(" + "),
            kind: w.kind.to_string(),
            size: Some(w.size),
            length: Some(w.length),
            class: q.cls,
            treatment: q.treatment,
            x,
            y,
            z,
            name: String::new(),
        });
    }
    let mut spots: Vec<WeldRow> = Vec::new();
    let spot_list: &[Value] = match state.get("spotWelds") {
        Some(Value::Array(a)) => a,
        _ => &[],
    };
    for s in spot_list {
        let on = s.get("on").and_then(Value::as_str).and_then(|id| built.get(id));
        let q = effective(state, on.and_then(|p| p.conn.as_deref()), Some(on.map_or("", |p| asm_of(&p.id))));
        let p = s.get("p");
        let pa = p.and_then(Value::as_array);
        let x = pa.and_then(|a| a.first()).map_or(f64::NAN, |v| crate::js::f(Some(v)));
        let y = pa.and_then(|a| a.get(1)).map_or(f64::NAN, |v| crate::js::f(Some(v)));
        let z = pa.and_then(|a| a.get(2)).map_or(f64::NAN, |v| crate::js::f(Some(v)));
        let size = s.get("d").and_then(|v| if truthy(Some(v)) { v.as_f64() } else { None });
        let name = match s.get("name") {
            Some(v) if truthy(Some(v)) => to_js_string(v),
            _ => String::new(),
        };
        spots.push(WeldRow {
            mark: on.map_or("", |p| mark_of(&p.id)).to_string(),
            parts: on.map_or("", |p| marks.part_mark(&p.id).unwrap_or("")).to_string(),
            kind: "spot".to_string(),
            size,
            length: None,
            class: q.cls,
            treatment: q.treatment,
            x,
            y,
            z,
            name,
        });
    }
    welds.sort_by(by_mark);
    spots.sort_by(by_mark);
    welds.extend(spots);
    welds
}

/// Numbers to a thousandth of a millimeter, as written in the files and the table.
pub fn fmt_num(v: f64) -> String {
    num_to_string(fixed_num(v, 3))
}
/// `fmt(v)`: a number to three decimals as `String(Number(v.toFixed(3)))`, anything else `String(v ?? '')`.
pub fn fmt_value(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(n)) => fmt_num(n.as_f64().unwrap_or(f64::NAN)),
        Some(x) if x.is_null() => String::new(),
        Some(x) => to_js_string(x),
        None => String::new(),
    }
}
/// `kindText(k)`.
pub fn kind_text(k: &str) -> String {
    match k {
        "spot" => t0("weld.kind.spot"),
        "fillet" => t0("weld.kind.fillet"),
        _ => k.to_string(),
    }
}
fn row_cell(r: &WeldRow, c: &str) -> String {
    match c {
        "mark" => r.mark.clone(),
        "parts" => r.parts.clone(),
        "kind" => kind_text(&r.kind),
        "size" => r.size.map_or_else(String::new, fmt_num),
        "length" => r.length.map_or_else(String::new, fmt_num),
        "class" => r.class.clone(),
        "treatment" => r.treatment.clone(),
        "x" => fmt_num(r.x),
        "y" => fmt_num(r.y),
        "z" => fmt_num(r.z),
        "name" => r.name.clone(),
        _ => String::new(),
    }
}
/// `weldCsv(rows)`: the weld list as CSV: a header line, then one line per weld.
pub fn weld_csv(rows: &[WeldRow]) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(rows.len() + 1);
    let head: Vec<String> = COLUMNS.iter().map(|c| cell(&t0(&format!("weld.col.{c}")))).collect();
    lines.push(head.join(","));
    for r in rows {
        let cells: Vec<String> = COLUMNS.iter().map(|c| cell(&row_cell(r, c))).collect();
        lines.push(cells.join(","));
    }
    lines.join("\r\n") + "\r\n"
}
/// `weldJson(rows, model)`: the weld list as JSON: fixed English keys, numbers as numbers, kind as its code.
/// `model` is the model's name; absent (`None`) omits the key, as `JSON.stringify` does for `undefined`.
pub fn weld_json(rows: &[WeldRow], model: Option<&Value>) -> String {
    let n = |v: Option<f64>| -> Value { v.map_or(Value::Null, |x| Value::from(fixed_num(x, 3))) };
    let mut o = Obj::new().set("format", "detailcraft-weld-list");
    if let Some(m) = model {
        o = o.set("model", m);
    }
    let body: Vec<Value> = rows
        .iter()
        .map(|r| {
            let mut m = Map::new();
            for c in COLUMNS {
                let v = match c {
                    "size" => n(r.size),
                    "length" => n(r.length),
                    "x" => Value::from(fixed_num(r.x, 3)),
                    "y" => Value::from(fixed_num(r.y, 3)),
                    "z" => Value::from(fixed_num(r.z, 3)),
                    "kind" => Value::from(r.kind.as_str()),
                    "mark" => Value::from(r.mark.as_str()),
                    "parts" => Value::from(r.parts.as_str()),
                    "class" => Value::from(r.class.as_str()),
                    "treatment" => Value::from(r.treatment.as_str()),
                    "name" => Value::from(r.name.as_str()),
                    _ => Value::Null,
                };
                m.insert(c.to_string(), v);
            }
            Value::Object(m)
        })
        .collect();
    let out = o.set("units", "mm").set("welds", Value::Array(body)).done();
    crate::js::stringify_indent(&out, 1) + "\n"
}

// ---- spot welds from CSV ----
fn split_line(line: &str, delim: char) -> Vec<String> {
    let cs: Vec<char> = line.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut i = 0usize;
    while i < cs.len() {
        let Some(&ch) = cs.get(i) else { break };
        if q {
            if ch == '"' {
                if cs.get(i.saturating_add(1)) == Some(&'"') {
                    cur.push('"');
                    i += 1;
                } else {
                    q = false;
                }
            } else {
                cur.push(ch);
            }
        } else if ch == '"' && trim(&cur).is_empty() {
            q = true;
            cur.clear();
        } else if ch == delim {
            out.push(trim(&cur).to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
        i += 1;
    }
    out.push(trim(&cur).to_string());
    out
}
/// `NUM_RE = /^[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?$/`.
fn is_num_re(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0usize;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let d0 = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - d0;
    let mut ok;
    if int_digits > 0 {
        if i < b.len() && b[i] == b'.' {
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
        }
        ok = true;
    } else if i < b.len() && b[i] == b'.' {
        i += 1;
        let f0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        ok = i > f0;
    } else {
        ok = false;
    }
    if ok && i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let e0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == e0 {
            ok = false;
        }
    }
    ok && i == b.len()
}
/// `HEAD`: the names a header cell may have for each known column.
const HEAD: [(&str, &[&str]); 5] =
    [("x", &["x"]), ("y", &["y"]), ("z", &["z"]), ("d", &["diameter", "d", "dia"]), ("name", &["name", "label", "id"])];
/// A header cell's name: lower case, without anything from `(` or `[` on.
fn header_name(s: &str) -> String {
    let low = s.to_lowercase();
    match low.char_indices().find(|&(_, c)| c == '(' || c == '[') {
        Some((i, _)) => low.get(..i).unwrap_or("").trim_end().to_string(),
        None => low,
    }
}
fn find_index(names: &[String], cands: &[&str]) -> Option<usize> {
    names.iter().position(|n| cands.contains(&n.as_str()))
}
/// One spot weld read from a CSV line.
#[derive(Clone, Debug, PartialEq)]
pub struct SpotPoint {
    pub line: usize,
    pub p: V3,
    pub d: Option<f64>,
    pub name: Option<String>,
}
impl SpotPoint {
    pub fn j(&self) -> Value {
        Obj::new().set("line", self.line).set("p", p3v(self.p)).opt("d", self.d).opt("name", self.name.clone()).done()
    }
}
/// A CSV line the reader refused: its line number, its text (cut to 80 units) and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub line: usize,
    pub text: String,
    pub why: &'static str,
}
impl Refusal {
    pub fn j(&self) -> Value {
        Obj::new().set("line", self.line).set("text", self.text.as_str()).set("why", self.why).done()
    }
}
/// `parseSpotCsv(src)`.
#[derive(Clone, Debug, Default)]
pub struct Parsed {
    pub points: Vec<SpotPoint>,
    pub refused: Vec<Refusal>,
}
impl Parsed {
    pub fn j(&self) -> Value {
        Obj::new()
            .set("points", Value::Array(self.points.iter().map(SpotPoint::j).collect()))
            .set("refused", Value::Array(self.refused.iter().map(Refusal::j).collect()))
            .done()
    }
}
/// The CSV's lines, split on CRLF, CR or LF (`/\r\n|\r|\n/`).
fn split_lines(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    while i < cs.len() {
        let Some(&ch) = cs.get(i) else { break };
        if ch == '\r' {
            out.push(std::mem::take(&mut cur));
            if cs.get(i.saturating_add(1)) == Some(&'\n') {
                i += 1;
            }
        } else if ch == '\n' {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
        i += 1;
    }
    out.push(cur);
    out
}
/// `parseSpotCsv(src)`: x, y, z [, diameter] [, name] per line, in millimeters. Commas, semicolons or tabs between
/// the cells (with semicolons or tabs a decimal comma is read too). A header line naming x, y and z is optional and
/// sets the order of the columns.
pub fn parse_spot_csv(src: &str) -> Parsed {
    let body = src.strip_prefix('\u{feff}').unwrap_or(src);
    let lines = split_lines(body);
    let first = lines.iter().find(|l| !trim(l).is_empty()).map(String::as_str).unwrap_or("");
    let delim = if first.contains(';') {
        ';'
    } else if first.contains('\t') {
        '\t'
    } else {
        ','
    };
    let num = |s: &str| -> f64 {
        let v = if delim == ',' { s.to_string() } else { s.replacen(',', ".", 1) };
        if is_num_re(&v) { crate::js::str_to_number(&v) } else { f64::NAN }
    };
    let mut points: Vec<SpotPoint> = Vec::new();
    let mut refused: Vec<Refusal> = Vec::new();
    let mut cols: Option<[Option<usize>; 5]> = None;
    let mut started = false;
    for (i, raw) in lines.iter().enumerate() {
        if trim(raw).is_empty() {
            continue;
        }
        let c = split_line(raw, delim);
        if !started {
            started = true;
            let names: Vec<String> = c.iter().map(|s| header_name(s)).collect();
            let mut at: [Option<usize>; 5] = [None; 5];
            for (k, (_, cands)) in HEAD.iter().enumerate() {
                at[k] = find_index(&names, cands);
            }
            if at[0].is_some() && at[1].is_some() && at[2].is_some() {
                cols = Some(at);
                continue;
            }
        }
        let t80 = slice16(trim(raw), 80);
        let mut no = |why: &'static str| refused.push(Refusal { line: i + 1, text: t80.clone(), why });
        if points.len() >= MAX_SPOTS {
            no("max");
            break;
        }
        let c_at = |idx: usize| -> Option<String> { c.get(idx).cloned() };
        let (dia, name): (Option<String>, Option<String>) = match cols {
            Some(at) => (
                at[3].and_then(|k| c.get(k).cloned()).filter(|s| !s.is_empty()),
                at[4].and_then(|k| c.get(k).cloned()).filter(|s| !s.is_empty()),
            ),
            None => {
                let c3 = c.get(3).map(String::as_str);
                if c.len() == 4 && c3.is_some_and(|s| !s.is_empty()) && num(c3.unwrap_or("")).is_nan() {
                    (None, c_at(3).filter(|s| !s.is_empty()))
                } else {
                    (c_at(3).filter(|s| !s.is_empty()), c_at(4).filter(|s| !s.is_empty()))
                }
            }
        };
        let (ix, iy, iz) = match cols {
            Some(at) => (at[0].unwrap_or(usize::MAX), at[1].unwrap_or(usize::MAX), at[2].unwrap_or(usize::MAX)),
            None => (0, 1, 2),
        };
        let coord = |idx: usize| -> f64 { num(c.get(idx).map_or("", String::as_str)) };
        let p = [coord(ix), coord(iy), coord(iz)];
        if p.iter().any(|v| !v.is_finite() || v.abs() > 1e7) {
            no("number");
            continue;
        }
        let mut out = SpotPoint { line: i + 1, p, d: None, name: None };
        if let Some(dia) = dia {
            let d = num(&dia);
            if !(d > 0.0 && d <= 100.0) {
                no("diameter");
                continue;
            }
            out.d = Some(d);
        }
        let nm = text_str(name.as_deref().unwrap_or(""), 40);
        if !nm.is_empty() {
            out.name = Some(nm);
        }
        points.push(out);
    }
    Parsed { points, refused }
}

// ---- plate snap points ----
/// What snapping needs of one plate, worked out once. A plate is x along, u across, v through its thickness.
#[derive(Clone, Debug)]
pub struct PlateShape<'a> {
    pub part: &'a Part,
    pub th: f64,
    /// the tessellated outline loops: the outer loop, then any inner loops; `None` for a plain rectangle
    pub polys: Option<Vec<Vec<[f64; 2]>>>,
    /// `[x0, x1, u0, u1]`
    pub box_: [f64; 4],
    pub mid: V3,
    pub r: f64,
}
impl PlateShape<'_> {
    /// The shape's geometry, with its plate's id in place of the whole part (`tests/data/weld_list_oracle.json`).
    pub fn j(&self) -> Value {
        let polys = match &self.polys {
            None => Value::Null,
            Some(ps) => Value::Array(
                ps.iter()
                    .map(|p| Value::Array(p.iter().map(|q| Value::Array(vec![Value::from(q[0]), Value::from(q[1])])).collect()))
                    .collect(),
            ),
        };
        Obj::new()
            .set("id", self.part.id.as_str())
            .set("th", self.th)
            .set("polys", polys)
            .set("box", self.box_)
            .set("mid", p3v(self.mid))
            .set("r", self.r)
            .done()
    }
}
/// `plateShape(part)`.
pub fn plate_shape(part: &Part) -> PlateShape<'_> {
    let th = part.profile.depth;
    let w = part.profile.width;
    let mut x0 = 0.0;
    let mut x1 = part.length;
    let mut u0 = -w / 2.0;
    let mut u1 = w / 2.0;
    let mut polys: Option<Vec<Vec<[f64; 2]>>> = None;
    if let Some(o) = &part.outline
        && truthy(Some(o))
    {
        let mut ps: Vec<Vec<[f64; 2]>> = Vec::new();
        ps.push(tessellate_loop(o.get("pts").unwrap_or(&Value::Null), 2.0));
        if let Some(inner) = o.get("inner").and_then(Value::as_array) {
            for l in inner {
                ps.push(tessellate_loop(l, 2.0));
            }
        }
        if let Some(first) = ps.first() {
            let xs: Vec<f64> = first.iter().map(|q| q[0]).collect();
            let ys: Vec<f64> = first.iter().map(|q| q[1]).collect();
            x0 = crate::js::min_of(xs.iter().copied());
            x1 = crate::js::max_of(xs.iter().copied());
            u0 = crate::js::min_of(ys.iter().copied());
            u1 = crate::js::max_of(ys.iter().copied());
        }
        polys = Some(ps);
    }
    let mid = to_world(&part.frame, (x0 + x1) / 2.0, (u0 + u1) / 2.0, 0.0, part.voff);
    let r = hypot3(x1 - x0, u1 - u0, th) / 2.0;
    PlateShape { part, th, polys, box_: [x0, x1, u0, u1], mid, r }
}
/// The nearest point of the polygon edges to `(x, u)`.
fn on_edges(polys: &[Vec<[f64; 2]>], x: f64, u: f64) -> Option<[f64; 2]> {
    let mut best: Option<[f64; 2]> = None;
    let mut bd = f64::INFINITY;
    for poly in polys {
        let n = poly.len();
        for i in 0..n {
            let Some(&a) = poly.get(i) else { continue };
            let Some(&b) = poly.get((i + 1) % n) else { continue };
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let l2 = dx * dx + dy * dy;
            let k = if l2 > 0.0 { (((x - a[0]) * dx + (u - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let q = [a[0] + k * dx, a[1] + k * dy];
            let d = hypot(x - q[0], u - q[1]);
            if d < bd {
                bd = d;
                best = Some(q);
            }
        }
    }
    best
}
/// A spot weld a point snaps to: the point on the face, the plate's id, how far the point was from the plate and how
/// far it moved.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapHit {
    pub dist: f64,
    pub moved: f64,
    pub p: V3,
    pub on: String,
}
impl SnapHit {
    pub fn j(&self) -> Value {
        Obj::new().set("dist", self.dist).set("move", self.moved).set("p", p3v(self.p)).set("on", self.on.as_str()).done()
    }
}
/// How far `p` is from the plate (0 inside it) and the point of its nearer face it snaps to.
fn on_plate(s: &PlateShape, p: V3) -> SnapHit {
    let l = to_local(&s.part.frame, p, s.part.voff);
    let mut x = l.x;
    let mut u = l.u;
    if let Some(polys) = &s.polys {
        if let Some(outer) = polys.first() {
            let inside = in_polygon([x, u], outer) && !polys.iter().skip(1).any(|h| in_polygon([x, u], h));
            if !inside && let Some(q) = on_edges(polys, x, u) {
                x = q[0];
                u = q[1];
            }
        }
    } else {
        x = max(s.box_[0], min(s.box_[1], x));
        u = max(s.box_[2], min(s.box_[3], u));
    }
    let at = to_world(&s.part.frame, x, u, if l.v >= 0.0 { s.th / 2.0 } else { -s.th / 2.0 }, s.part.voff);
    let dist = hypot3(l.x - x, l.u - u, max(0.0, l.v.abs() - s.th / 2.0));
    let moved = len(sub(at, p));
    SnapHit { dist, moved, p: at, on: s.part.id.clone() }
}
/// `plateShapes(parts)`.
pub fn plate_shapes(parts: &[Part]) -> Vec<PlateShape<'_>> {
    parts.iter().filter(|p| p.kind.as_str() == "plate").map(plate_shape).collect()
}
/// `snapPoint(shapes, p, tol)`: the nearest plate within `tol` of `p`: the point on its face, the plate's id, `dist`
/// and `move`, or `None`.
pub fn snap_point(shapes: &[PlateShape], p: V3, tol: f64) -> Option<SnapHit> {
    let mut best: Option<SnapHit> = None;
    for s in shapes {
        if len(sub(s.mid, p)) > s.r + tol {
            continue;
        }
        let hit = on_plate(s, p);
        let better = match &best {
            None => true,
            Some(b) => hit.dist < b.dist - 1e-9 || (hit.dist < b.dist + 1e-9 && hit.moved < b.moved),
        };
        if hit.dist <= tol + 1e-9 && better {
            best = Some(hit);
        }
    }
    best
}

/// A spot weld a CSV file would add.
#[derive(Clone, Debug, PartialEq)]
pub struct SpotAdd {
    pub p: V3,
    pub on: String,
    pub d: Option<f64>,
    pub name: Option<String>,
}
impl SpotAdd {
    pub fn j(&self) -> Value {
        Obj::new().set("p", p3v(self.p)).set("on", self.on.as_str()).opt("d", self.d).opt("name", self.name.clone()).done()
    }
}
/// What `planSpots` would add and what it refused.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub add: Vec<SpotAdd>,
    pub refused: Vec<Refusal>,
}
impl Plan {
    pub fn j(&self) -> Value {
        Obj::new()
            .set("add", Value::Array(self.add.iter().map(SpotAdd::j).collect()))
            .set("refused", Value::Array(self.refused.iter().map(Refusal::j).collect()))
            .done()
    }
}
/// The `p` of a stored spot weld record (a 3-number array; anything else is ignored).
fn spot_p_of(w: &Value) -> Option<V3> {
    let a = w.get("p")?.as_array()?;
    if a.len() < 3 {
        return None;
    }
    let x = a.first()?.as_f64()?;
    let y = a.get(1)?.as_f64()?;
    let z = a.get(2)?.as_f64()?;
    Some([x, y, z])
}
/// A 1 mm cell key of `p` shifted by `d`: `p.map((v, i) => Math.floor(v) + d[i]).join(',')`.
fn cell_key(p: V3, d: [f64; 3]) -> String {
    format!("{},{},{}", num_to_string(p[0].floor() + d[0]), num_to_string(p[1].floor() + d[1]), num_to_string(p[2].floor() + d[2]))
}
fn taken_has(taken: &HashMap<String, Vec<V3>>, p: V3) -> bool {
    for a in [-1.0, 0.0, 1.0] {
        for b in [-1.0, 0.0, 1.0] {
            for c in [-1.0, 0.0, 1.0] {
                if let Some(list) = taken.get(&cell_key(p, [a, b, c]))
                    && list.iter().any(|q| len(sub(p, *q)) <= 0.5)
                {
                    return true;
                }
            }
        }
    }
    false
}
fn taken_take(taken: &mut HashMap<String, Vec<V3>>, p: V3) {
    let k = cell_key(p, [0.0, 0.0, 0.0]);
    taken.entry(k).or_default().push(p);
}
/// `planSpots(parts, existing, src, tol)`: a CSV file against the model. A point further than `tol` from every plate
/// is refused (`off`), and so is one that lands where a spot weld already is (`dup`, within 0.5 mm).
pub fn plan_spots(parts: &[Part], existing: Option<&Value>, src: &str, tol: f64) -> Plan {
    let parsed = parse_spot_csv(src);
    let shapes = plate_shapes(parts);
    let mut taken: HashMap<String, Vec<V3>> = HashMap::new();
    let existing_list: &[Value] = match existing {
        Some(Value::Array(a)) => a,
        _ => &[],
    };
    let mut total = existing_list.len();
    for w in existing_list {
        if let Some(p) = spot_p_of(w) {
            taken_take(&mut taken, p);
        }
    }
    let mut add: Vec<SpotAdd> = Vec::new();
    let mut refused = parsed.refused;
    for q in &parsed.points {
        let text_of = || -> String {
            let mut s = String::new();
            if let Some(name) = &q.name {
                s.push_str(name);
                s.push_str(": ");
            }
            let coords: Vec<String> = q.p.iter().map(|v| fmt_num(*v)).collect();
            s.push_str(&coords.join(", "));
            s
        };
        let Some(hit) = snap_point(&shapes, q.p, tol) else {
            refused.push(Refusal { line: q.line, text: text_of(), why: "off" });
            continue;
        };
        if taken_has(&taken, hit.p) {
            refused.push(Refusal { line: q.line, text: text_of(), why: "dup" });
            continue;
        }
        if total >= MAX_SPOTS {
            refused.push(Refusal { line: q.line, text: text_of(), why: "max" });
            continue;
        }
        taken_take(&mut taken, hit.p);
        total += 1;
        add.push(SpotAdd { p: hit.p, on: hit.on, d: q.d, name: q.name.clone() });
    }
    refused.sort_by_key(|a| a.line);
    Plan { add, refused }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::build;
    use crate::marks::mark_parts;
    use serde_json::{Value, json};

    /// Whole-valued numbers written as integers on both sides (`JSON.stringify` writes 0, serde keeps 0.0).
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
    fn strings(v: &Value) -> Vec<String> {
        v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
    }
    fn row_of(v: &Value) -> WeldRow {
        WeldRow {
            mark: crate::js::s(v.get("mark")).to_string(),
            parts: crate::js::s(v.get("parts")).to_string(),
            kind: crate::js::s(v.get("kind")).to_string(),
            size: v.get("size").and_then(Value::as_f64),
            length: v.get("length").and_then(Value::as_f64),
            class: crate::js::s(v.get("class")).to_string(),
            treatment: crate::js::s(v.get("treatment")).to_string(),
            x: crate::js::f(v.get("x")),
            y: crate::js::f(v.get("y")),
            z: crate::js::f(v.get("z")),
            name: crate::js::s(v.get("name")).to_string(),
        }
    }
    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/data/weld_list_oracle.json")).unwrap_or(Value::Null)
    }

    #[test]
    fn weld_list_oracle() {
        // oracle: node on app/weld-list.js + build.js + marks.js at detailcraft-v0.16.0 with the 0.16.0 en catalog
        let o = oracle();
        assert_eq!(Value::Array(CLASSES.iter().map(|c| Value::from(*c)).collect()), o["constants"]["classes"]);
        assert_eq!(Value::from(MAX_SPOTS), o["constants"]["max_spots"]);
        assert_eq!(Value::from(MAX_TREATMENTS), o["constants"]["max_treatments"]);
        assert_eq!(o["constants"]["spot_tol"].as_f64(), Some(SPOT_TOL));
        assert_eq!(Value::Array(COLUMNS.iter().map(|c| Value::from(*c)).collect()), o["constants"]["columns"]);
        assert_eq!(Value::Array(default_treatments().into_iter().map(Value::from).collect()), o["default_treatments"]);
        assert_eq!(treatments_of(&State::from_value(json!({}))), strings(&o["treatments_of"]["default"]));
        assert_eq!(
            treatments_of(&State::from_value(json!({"weldQc": {"treatments": ["A", "B"]}}))),
            strings(&o["treatments_of"]["custom"])
        );
        assert_eq!(treatments_of(&State::from_value(json!({"weldQc": {"treatments": []}}))), strings(&o["treatments_of"]["empty"]));

        // cleanTreatments: non-strings as String(), controls stripped, trimmed, 40 units, unique, at most 40
        for c in o["clean_treatments_cases"].as_array().into_iter().flatten() {
            let got: Vec<Value> = clean_treatments(Some(&c["in"])).into_iter().map(Value::from).collect();
            assert_eq!(Value::Array(got), c["out"]);
        }
        // cleanWeldQc / cleanSpot: the stored record from an untrusted value, null when it says nothing
        for c in o["clean_weld_qc_cases"].as_array().into_iter().flatten() {
            assert_eq!(norm(&clean_weld_qc(&c["in"]).unwrap_or(Value::Null)), norm(&c["out"]));
        }
        for c in o["clean_spot_cases"].as_array().into_iter().flatten() {
            assert_eq!(norm(&clean_spot(&c["in"]).unwrap_or(Value::Null)), norm(&c["out"]));
        }
        // effective: conn > asm > project class; treatment only on the conn or asm; empty/absent says nothing
        let est = State::from_value(o["effective"]["state"].clone());
        for c in o["effective"]["cases"].as_array().into_iter().flatten() {
            assert_eq!(norm(&effective(&est, c["conn"].as_str(), c["asm"].as_str()).j()), norm(&c["out"]));
        }
        for c in o["effective"]["alt"].as_array().into_iter().flatten() {
            let st = State::from_value(c["state"].clone());
            assert_eq!(norm(&effective(&st, c["conn"].as_str(), c["asm"].as_str()).j()), norm(&c["out"]));
        }

        // the model: columns, beams, plates (plain, rotated, shaped with a cutout and an arc), a stair, connections
        let base = State::from_value(o["state"].clone());
        let built = build(&base).unwrap_or_default();
        let marks = mark_parts(&built, 1.0, false);
        let mut st = base.clone();
        st.insert("weldQc", o["weld_qc"].clone());
        st.insert("spotWelds", o["spot_welds"].clone());

        // partMiddle: centroid of a shaped plate (with voff), halfway along the others
        for c in o["part_middle"].as_array().into_iter().flatten() {
            let id = c["id"].as_str().unwrap_or("");
            let got = built.get(id).map_or(Value::Null, |p| p3v(part_middle(p)));
            assert_eq!(norm(&got), norm(&c["out"]));
        }
        // manyTargets: connection targets, welded assemblies of members and stairs, duplicates once, rest skipped
        for c in o["many_targets_cases"].as_array().into_iter().flatten() {
            let refs: Vec<Value> = c["refs"].as_array().cloned().unwrap_or_default();
            assert_eq!(norm(&many_targets(&st, &built, &marks, &refs).j()), norm(&c["out"]));
        }
        for c in o["many_targets_plain"].as_array().into_iter().flatten() {
            let refs: Vec<Value> = c["refs"].as_array().cloned().unwrap_or_default();
            assert_eq!(norm(&many_targets(&base, &built, &marks, &refs).j()), norm(&c["out"]));
        }
        // weldRows: welds then spot welds, each group sorted by mark (numeric) then parts; spots with a gone plate,
        // without a diameter, with a name
        let rows = weld_rows(&st, &built, &marks);
        assert_eq!(norm(&Value::Array(rows.iter().map(WeldRow::j).collect())), norm(&o["weld_rows"]));
        let rows_plain = weld_rows(&base, &built, &marks);
        assert_eq!(norm(&Value::Array(rows_plain.iter().map(WeldRow::j).collect())), norm(&o["weld_rows_plain"]));
        assert_eq!(weld_csv(&rows), o["weld_csv"].as_str().unwrap_or(""));
        assert_eq!(weld_json(&rows, Some(&Value::from("Model A"))), o["weld_json"].as_str().unwrap_or(""));

        // the row-level format: rounding to 3 decimals, empty cells, CSV quoting and formula guard, JSON nulls
        let extra: Vec<WeldRow> = o["extra_rows"].as_array().into_iter().flatten().map(row_of).collect();
        assert_eq!(weld_csv(&extra), o["weld_csv_extra"].as_str().unwrap_or(""));
        assert_eq!(weld_json(&extra, Some(&Value::from("M"))), o["weld_json_extra"].as_str().unwrap_or(""));
        assert_eq!(weld_json(&extra, None), o["weld_json_extra_nomodel"].as_str().unwrap_or(""));
        assert_eq!(weld_json(&extra, Some(&Value::Null)), o["weld_json_extra_nullmodel"].as_str().unwrap_or(""));
        for c in o["fmt_cases"].as_array().into_iter().flatten() {
            assert_eq!(fmt_value(Some(&c["in"])), c["out"].as_str().unwrap_or(""));
        }
        assert_eq!(fmt_num(f64::NAN), o["fmt_special"]["nan"].as_str().unwrap_or(""));
        assert_eq!(fmt_num(f64::INFINITY), o["fmt_special"]["inf"].as_str().unwrap_or(""));
        assert_eq!(fmt_num(f64::NEG_INFINITY), o["fmt_special"]["neginf"].as_str().unwrap_or(""));
        for c in o["kind_text_cases"].as_array().into_iter().flatten() {
            assert_eq!(kind_text(c["in"].as_str().unwrap_or("")), c["out"].as_str().unwrap_or(""));
        }

        // parseSpotCsv: delimiters, decimal comma, header order, quotes, BOM, line endings, refusals
        for c in o["parse_spot_csv_cases"].as_array().into_iter().flatten() {
            let src = c["src"].as_str().unwrap_or("");
            assert_eq!(norm(&parse_spot_csv(src).j()), norm(&c["out"]));
        }
        // the 20,000 spot limit stops at the first line over it
        let mut big = String::new();
        for i in 0..20_005 {
            big.push_str(&format!("{i},0,0\n"));
        }
        let pb = parse_spot_csv(&big);
        let sup = &o["parse_spot_max"]["summary"];
        assert_eq!(norm(&Value::from(pb.points.len() as u64)), norm(&sup["points"]));
        assert_eq!(norm(&Value::Array(pb.refused.iter().map(Refusal::j).collect())), norm(&sup["refused"]));
        assert_eq!(norm(&pb.points.first().map_or(Value::Null, SpotPoint::j)), norm(&sup["first"]));
        assert_eq!(norm(&pb.points.last().map_or(Value::Null, SpotPoint::j)), norm(&sup["last"]));

        // plateShapes: rectangular plates clamp; shaped plates tessellate their outline (arcs at 2 degrees) and cutouts
        let shapes = plate_shapes(&built.parts);
        assert_eq!(norm(&Value::Array(shapes.iter().map(PlateShape::j).collect())), norm(&o["plate_shapes"]));
        // snapPoint: face snap, inside snaps to the nearer face, clamp outside a rectangle, nearest edge of an
        // outline (inner cutout, arc), rotated plate, tolerance at 1e-9, nearest then smaller move
        for c in o["snap_cases"].as_array().into_iter().flatten() {
            let p = crate::js::p3_of(Some(&c["p"]));
            let tol = c["tol"].as_f64().unwrap_or(SPOT_TOL);
            let got = snap_point(&shapes, p, tol).map_or(Value::Null, |h| h.j());
            assert_eq!(norm(&got), norm(&c["out"]));
        }
        // planSpots: points snapped to plates, off/dup/diameter/number/max refusals, existing spots, tolerance
        for c in o["plan_cases"].as_array().into_iter().flatten() {
            let existing = if c["existing"].is_null() { None } else { Some(&c["existing"]) };
            let src = c["src"].as_str().unwrap_or("");
            let tol = c["tol"].as_f64().unwrap_or(SPOT_TOL);
            assert_eq!(norm(&plan_spots(&built.parts, existing, src, tol).j()), norm(&c["out"]));
        }
        let existing = Value::Array(
            (0..o["plan_max"]["existing_len"].as_u64().unwrap_or(0)).map(|i| json!({"p": [100000.0 + (i as f64) * 10.0, 0, 0]})).collect(),
        );
        let got = plan_spots(&built.parts, Some(&existing), o["plan_max"]["src"].as_str().unwrap_or(""), SPOT_TOL);
        assert_eq!(norm(&got.j()), norm(&o["plan_max"]["summary"]));
    }
}
