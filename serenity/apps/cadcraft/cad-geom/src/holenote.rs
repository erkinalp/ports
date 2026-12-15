//! holenote.js (CadCraft 0.14.2, MW.609): hole notes, thread notes, counterbore and countersink notes, and the centre
//! mark settings. Ported function for function; HOLENOTE, THREADNOTE, CBORENOTE, CSINKNOTE and UPDATENOTES
//! (`cc-engine/src/cmd/holenote.rs`) place and rewrite the notes.
//!
//! ```text
//! Hole / Thread / Cm, clean_hole(v) / clean_thread(v) / clean_cm(v)   the three groups of settings (untrusted input is cleaned)
//! hole_text(st, dia, depth, count, num)                               "4x Ø6.5 THRU"
//! thread_text(st, hole, name, pitch, depth, count, num)               "2x M6x1 ↧12"
//! bore_text(st, bore, num)                                            "4x Ø6.5 THRU ⌴ Ø11 ↧6.5" / "Ø6.5 THRU ⌵ Ø13 x 90°"
//! threads_near(dia)                                                   the metric coarse sizes a hole of that diameter can be
//! equal_circles(doc, id)                                              the circles of the same radius on the same layer
//! concentric_pair(doc, id) / equal_pairs(doc, pair)                   the two circles of a counterbore, and how many alike
//! note_xd / read_note_xd, note_xd2 / read_note_xd2, cm_xd / read_cm_xd   what a note (a centre mark) keeps about its circle
//! cm_length(cm, r)                                                    how far a centre mark's lines pass the circle
//! ```
//!
//! Also here, from `holenote-cmd.js`, because the drawing's change pass needs them below the command layer: the
//! settings as they apply now ([`groups_of`]), the pass that writes the notes again ([`rewrite`], [`update_notes`]) and
//! [`follow`], which runs it when a circle a note belongs to is moved or resized, in the same undo step ([`install`]).
//!
//! **Not ported:** `cmLines` and `redrawCenterMarks` (this port has no CENTERMARK command, so no drawn centre mark
//! carries the record [`cm_xd`] writes; [`update_notes`] rewrites notes only), and the Mechanical page that sets the
//! three groups (they are kept and read, and a file that carries them sets them).
//!
//! **Where the port differs from the reference**, each for a stated reason:
//! - a record with a `null` row, or whose settings text is the JSON `null`, makes the reference throw; here it reads
//!   as "no note" ([`read_note_xd`], [`read_note_xd2`], [`read_cm_xd`]);
//! - the reference rewrites any object that carries a note's record (it sets `s` and moves `pts` on whatever it is);
//!   the port rewrites multileaders, which is what the commands make, and the words of a text, and leaves any other
//!   object alone;
//! - a note is read from the model and written back to the model. The reference writes it back to the open space, so
//!   on a layout tab its UPDATENOTES counts the notes and changes none;
//! - this port keeps no name for the current dimension style, so settings kept per style are looked up under
//!   "Standard" unless a name is given ([`groups_of`]);
//! - object keys are the port's counted keys (see [`crate::chamfernote`]).
//!
//! What a file carries is hostile input: a key is 1 to 40 characters of `[A-Za-z0-9._-]`, a count 2 to 999, a number
//! that is not finite reads as 0, a thread's text is cut at 80 characters.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use cc_cad::entity::{Entity, Geo};
use cc_cad::{Doc, DocError, MODEL, js};
use cc_geom::P2;
use serde_json::{Map, Value};

use crate::chamfernote::{MECH_KEY, Mech, clean_mech, length_writer, valid_key};
use crate::jsmath::JsMath;

/// The orders of a hole note (`HOLE_ORDERS`): count, diameter, depth | diameter, depth, count.
pub const HOLE_ORDERS: [&str; 2] = ["cdp", "dpc"];
/// What stands between the parts of a note (`HOLE_SEPS`).
pub const HOLE_SEPS: [&str; 3] = [" ", ", ", " - "];
/// Symbols or words (`SYMBOLS`).
pub const SYMBOLS: [&str; 2] = ["sym", "words"];
/// The wordings of "through" (`THRU_WORDS`).
pub const THRU_WORDS: [&str; 3] = ["THRU", "THROUGH", "THRU ALL"];
/// Who keeps the three groups (`SCOPES`): the drawing, or each dimension style.
pub const SCOPES: [&str; 2] = ["drawing", "style"];
/// The application name a hole or thread note's record is kept under (`APP`).
pub const APP: &str = "CADCRAFT_HOLENOTE";
/// ... a counterbore or countersink note's (`APP2`): a build that does not know it keeps the leader and its text.
pub const APP2: &str = "CADCRAFT_HOLENOTE2";
/// ... a centre mark's lines (`CM_APP`).
pub const CM_APP: &str = "CADCRAFT_CENTERMARK";
/// The dimension style whose settings apply when none is named: this port keeps no current style name.
pub const STANDARD: &str = "Standard";

const DEPTH_SYM: &str = "↧";
const DIA_SYM: &str = "Ø";

/// The hole note settings (`HOLE_DEFAULTS`): order, separator, symbols or words, the THRU wording, upper case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hole {
    pub ord: &'static str,
    pub sep: &'static str,
    pub sym: &'static str,
    pub thru: &'static str,
    pub up: bool,
}
impl Default for Hole {
    fn default() -> Self {
        Hole { ord: "cdp", sep: " ", sym: "sym", thru: "THRU", up: true }
    }
}

/// The thread note settings (`THREAD_DEFAULTS`): write the pitch, the depth as a symbol or a word, the separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thread {
    pub pitch: bool,
    pub dword: &'static str,
    pub sep: &'static str,
}
impl Default for Thread {
    fn default() -> Self {
        Thread { pitch: false, dword: "sym", sep: " " }
    }
}

/// The centre mark settings (`CM_DEFAULTS`): the cross's size (0 = the dimensions' own), whether lines pass the
/// circle, how far (`over`), and whether that is a share of the radius in percent (`pct`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cm {
    pub size: f64,
    pub lines: bool,
    pub over: f64,
    pub pct: bool,
}

/// `o.k` of a value that may not be an object.
fn field<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    v.and_then(Value::as_object).and_then(|o| o.get(k))
}

/// `pick(v, list, d)`: `v` when it is one of the list's words.
fn pick(v: Option<&Value>, list: &[&'static str], d: &'static str) -> &'static str {
    v.and_then(Value::as_str).and_then(|s| list.iter().copied().find(|k| *k == s)).unwrap_or(d)
}

/// The same for a word already in hand.
fn pick_str(s: &str, list: &[&'static str], d: &'static str) -> &'static str {
    list.iter().copied().find(|k| *k == s).unwrap_or(d)
}

/// The hole note settings from untrusted input (`cleanHole`).
pub fn clean_hole(v: Option<&Value>) -> Hole {
    let d = Hole::default();
    Hole {
        ord: pick(field(v, "ord"), &HOLE_ORDERS, d.ord),
        sep: pick(field(v, "sep"), &HOLE_SEPS, d.sep),
        sym: pick(field(v, "sym"), &SYMBOLS, d.sym),
        thru: pick(field(v, "thru"), &THRU_WORDS, d.thru),
        up: field(v, "up") != Some(&Value::Bool(false)),
    }
}

/// The thread note settings from untrusted input (`cleanThread`).
pub fn clean_thread(v: Option<&Value>) -> Thread {
    let d = Thread::default();
    Thread {
        pitch: field(v, "pitch") == Some(&Value::Bool(true)),
        dword: pick(field(v, "dword"), &SYMBOLS, d.dword),
        sep: pick(field(v, "sep"), &HOLE_SEPS, d.sep),
    }
}

/// The centre mark settings from untrusted input (`cleanCm`): a size or a reach is a number from 0 to 1e6, else 0.
pub fn clean_cm(v: Option<&Value>) -> Cm {
    let nn = |k: &str| {
        field(v, k).filter(|x| x.is_number()).and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0 && *x <= 1e6).unwrap_or(0.0)
    };
    Cm {
        size: nn("size"),
        lines: field(v, "lines") == Some(&Value::Bool(true)),
        over: nn("over"),
        pct: field(v, "pct") == Some(&Value::Bool(true)),
    }
}

impl Hole {
    /// The settings with every word one of its list's (what `cleanHole` makes of them again).
    fn cleaned(&self) -> Hole {
        let d = Hole::default();
        Hole {
            ord: pick_str(self.ord, &HOLE_ORDERS, d.ord),
            sep: pick_str(self.sep, &HOLE_SEPS, d.sep),
            sym: pick_str(self.sym, &SYMBOLS, d.sym),
            thru: pick_str(self.thru, &THRU_WORDS, d.thru),
            up: self.up,
        }
    }
    /// The settings as the reference's plain object.
    pub fn to_value(&self) -> Value {
        let s = self.cleaned();
        let mut m = Map::new();
        m.insert("ord".into(), Value::String(s.ord.into()));
        m.insert("sep".into(), Value::String(s.sep.into()));
        m.insert("sym".into(), Value::String(s.sym.into()));
        m.insert("thru".into(), Value::String(s.thru.into()));
        m.insert("up".into(), Value::Bool(s.up));
        Value::Object(m)
    }
    /// `JSON.stringify(cleanHole(st))`: every word is one of a fixed list, none of which needs an escape.
    fn json(&self) -> String {
        let s = self.cleaned();
        format!(r#"{{"ord":"{}","sep":"{}","sym":"{}","thru":"{}","up":{}}}"#, s.ord, s.sep, s.sym, s.thru, s.up)
    }
}

impl Thread {
    fn cleaned(&self) -> Thread {
        let d = Thread::default();
        Thread { pitch: self.pitch, dword: pick_str(self.dword, &SYMBOLS, d.dword), sep: pick_str(self.sep, &HOLE_SEPS, d.sep) }
    }
    /// The settings as the reference's plain object.
    pub fn to_value(&self) -> Value {
        let s = self.cleaned();
        let mut m = Map::new();
        m.insert("pitch".into(), Value::Bool(s.pitch));
        m.insert("dword".into(), Value::String(s.dword.into()));
        m.insert("sep".into(), Value::String(s.sep.into()));
        Value::Object(m)
    }
    /// `JSON.stringify(cleanThread(st))`
    fn json(&self) -> String {
        let s = self.cleaned();
        format!(r#"{{"pitch":{},"dword":"{}","sep":"{}"}}"#, s.pitch, s.dword, s.sep)
    }
}

impl Cm {
    /// The settings as the reference's plain object.
    pub fn to_value(&self) -> Value {
        let nn = |v: f64| if v.is_finite() && (0.0..=1e6).contains(&v) { v } else { 0.0 };
        let mut m = Map::new();
        m.insert("size".into(), cc_cad::num(nn(self.size)));
        m.insert("lines".into(), Value::Bool(self.lines));
        m.insert("over".into(), cc_cad::num(nn(self.over)));
        m.insert("pct".into(), Value::Bool(self.pct));
        Value::Object(m)
    }
}

/// How far a centre mark's lines pass the circle (`cmLength`): a length, or (`pct`) a share of the radius in percent.
pub fn cm_length(cm: &Cm, r: f64) -> f64 {
    if cm.pct { (r * cm.over) / 100.0 } else { cm.over }
}

/// `4x` in front of a note; 1 or fewer, or more than 999 → nothing (`countText`).
pub fn count_text(n: u32) -> String {
    if n > 1 && n <= 999 { format!("{n}x") } else { String::new() }
}

/// The words of a depth (`depthText`): none, or one that is not above 0 → the THRU wording; else the depth with its
/// symbol or word.
pub fn depth_text(depth: Option<f64>, sym: &str, thru: &str, num: &dyn Fn(f64) -> String) -> String {
    match depth {
        Some(d) if d.is_finite() && d > 0.0 => format!("{}{}", if sym == "words" { "DEEP " } else { DEPTH_SYM }, num(d)),
        _ => thru.to_string(),
    }
}

/// A hole note's text (`holeText`): `4x Ø6.5 THRU`. `num` writes a length.
pub fn hole_text(st: &Hole, dia: f64, depth: Option<f64>, count: u32, num: &dyn Fn(f64) -> String) -> String {
    let s = st.cleaned();
    let d = format!("{}{}", if s.sym == "words" { "DIA " } else { DIA_SYM }, num(dia));
    let p = depth_text(depth, s.sym, s.thru, num);
    let n = count_text(count);
    let core = format!("{d}{}{p}", s.sep);
    let dpc = s.ord == "dpc";
    let text = match (n.is_empty(), dpc) {
        (true, _) => core,
        (false, true) => format!("{core}{}{n}", s.sep),
        (false, false) => format!("{n} {core}"),
    };
    if s.up { text.to_uppercase() } else { text }
}

/// `/^M\d/.test(name)`: a metric designation, the only kind the pitch is written after.
fn metric_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.first() == Some(&b'M') && b.get(1).is_some_and(u8::is_ascii_digit)
}

/// A thread note's text (`threadText`): `2x M6x1 ↧12`. The THRU wording and the upper case are the hole settings'.
pub fn thread_text(
    st: &Thread,
    hole: &Hole,
    name: &str,
    pitch: f64,
    depth: Option<f64>,
    count: u32,
    num: &dyn Fn(f64) -> String,
) -> String {
    let (s, h) = (st.cleaned(), hole.cleaned());
    let desig = if s.pitch && pitch > 0.0 && metric_name(name) { format!("{name}x{}", num(pitch)) } else { name.to_string() };
    let p = depth_text(depth, s.dword, h.thru, num);
    let n = count_text(count);
    let core = format!("{desig}{}{p}", s.sep);
    let text = if n.is_empty() { core } else { format!("{n} {core}") };
    if h.up { text.to_uppercase() } else { text }
}

/// One thread size: its name, nominal diameter and pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadSize {
    pub name: &'static str,
    pub d: f64,
    pub pitch: f64,
}

/// ISO 261 coarse pitches, M1.6 to M64: name, nominal diameter, pitch (`METRIC_COARSE`; the same rows as PartCraft's
/// `ISO_METRIC`). The reference offers no inch sizes: its inch tables are not proofed against the standard.
pub const METRIC_COARSE: [(&str, f64, f64); 29] = [
    ("M1.6", 1.6, 0.35),
    ("M2", 2.0, 0.4),
    ("M2.5", 2.5, 0.45),
    ("M3", 3.0, 0.5),
    ("M3.5", 3.5, 0.6),
    ("M4", 4.0, 0.7),
    ("M5", 5.0, 0.8),
    ("M6", 6.0, 1.0),
    ("M8", 8.0, 1.25),
    ("M10", 10.0, 1.5),
    ("M12", 12.0, 1.75),
    ("M14", 14.0, 2.0),
    ("M16", 16.0, 2.0),
    ("M18", 18.0, 2.5),
    ("M20", 20.0, 2.5),
    ("M22", 22.0, 2.5),
    ("M24", 24.0, 3.0),
    ("M27", 27.0, 3.0),
    ("M30", 30.0, 3.5),
    ("M33", 33.0, 3.5),
    ("M36", 36.0, 4.0),
    ("M39", 39.0, 4.0),
    ("M42", 42.0, 4.5),
    ("M45", 45.0, 4.5),
    ("M48", 48.0, 5.0),
    ("M52", 52.0, 5.0),
    ("M56", 56.0, 5.5),
    ("M60", 60.0, 5.5),
    ("M64", 64.0, 6.0),
];

/// The sizes a circle of diameter `dia` can stand for (`threadsNear`): the circle is the thread's outside (nominal)
/// diameter or the hole to tap (nominal less the pitch, at the smallest the minor diameter D − 1.0825 P). Nearest
/// first.
pub fn threads_near(dia: f64) -> Vec<ThreadSize> {
    if !(dia > 0.0) {
        return Vec::new();
    }
    let mut out: Vec<(f64, ThreadSize)> = Vec::new();
    for (name, d, pitch) in METRIC_COARSE {
        let minor = d - 1.0825 * pitch;
        if dia >= minor - 1e-9 && dia <= d + 1e-9 {
            out.push((js::min((dia - d).abs(), (dia - (d - pitch)).abs()), ThreadSize { name, d, pitch }));
        }
    }
    // the gaps are finite and not negative, so this is the reference's `a.gap - b.gap`; the sort keeps equal gaps in
    // the table's order, as the reference's does
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, t)| t).collect()
}

/// A circle of the drawing as a note reads it: its id, centre, radius and layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Cir {
    pub id: u64,
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub layer: Option<String>,
}

/// The circle an object is, when it is one.
pub fn cir_of(e: &Entity) -> Option<Cir> {
    match &e.geo {
        Geo::Circle(c) => Some(Cir { id: e.id?, cx: c.cx, cy: c.cy, r: c.r, layer: e.layer.clone() }),
        _ => None,
    }
}

/// The circles equal to the picked one (`equalCircles`): same radius (to 1e-9 of its size) and same layer; the picked
/// one first. Read from the open space, as the reference reads them.
pub fn equal_circles(doc: &Doc, id: u64) -> Vec<u64> {
    let Some(e) = doc.get(id).and_then(cir_of) else { return Vec::new() };
    let mut out = vec![id];
    for o in doc.entities().filter_map(cir_of) {
        if o.id == id || o.layer != e.layer {
            continue;
        }
        if (o.r - e.r).abs() <= 1e-9 * js::max(1.0, e.r) {
            out.push(o.id);
        }
    }
    out
}

/// `SAME(a, b)`: equal to 1e-9 of their size.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * js::max(js::max(1.0, a.abs()), b.abs())
}

/// The two circles of a counterbore or countersink.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub hole: Cir,
    pub outer: Cir,
}

/// The two circles of a counterbore or countersink (`concentricPair`): the picked circle and one that shares its
/// centre on the same layer. A picked circle with a larger partner is the hole (the nearest larger one is the bore);
/// else it is the bore of the nearest smaller one.
pub fn concentric_pair(doc: &Doc, id: u64) -> Option<Pair> {
    let e = doc.get(id).and_then(cir_of)?;
    let mut bigger: Option<Cir> = None;
    let mut smaller: Option<Cir> = None;
    for o in doc.entities().filter_map(cir_of) {
        if o.id == id || o.layer != e.layer || !same(o.cx, e.cx) || !same(o.cy, e.cy) || same(o.r, e.r) {
            continue;
        }
        // the first of the nearest ones, as the reference's stable sort leaves it
        if o.r > e.r {
            if bigger.as_ref().is_none_or(|b| o.r < b.r) {
                bigger = Some(o);
            }
        } else if o.r < e.r && smaller.as_ref().is_none_or(|s| o.r > s.r) {
            smaller = Some(o);
        }
    }
    match (bigger, smaller) {
        (Some(outer), _) => Some(Pair { hole: e, outer }),
        (None, Some(hole)) => Some(Pair { hole, outer: e }),
        (None, None) => None,
    }
}

/// How many holes match this pair (`equalPairs`): circles of the hole's radius with a same-centre circle of the outer
/// radius, on the same layer (the pair itself counts).
pub fn equal_pairs(doc: &Doc, pair: &Pair) -> u32 {
    let on_layer: Vec<Cir> = doc.entities().filter_map(cir_of).filter(|o| o.layer == pair.hole.layer).collect();
    let outers: Vec<&Cir> = on_layer.iter().filter(|p| same(p.r, pair.outer.r)).collect();
    let n =
        on_layer.iter().filter(|o| same(o.r, pair.hole.r)).filter(|o| outers.iter().any(|p| same(p.cx, o.cx) && same(p.cy, o.cy))).count();
    u32::try_from(n).unwrap_or(u32::MAX).max(1)
}

/// What a note over one circle is: a hole (`h`) or a thread (`t`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    Hole,
    Thread,
}
impl NoteKind {
    pub fn code(self) -> &'static str {
        match self {
            NoteKind::Hole => "h",
            NoteKind::Thread => "t",
        }
    }
}

/// What a note over two circles is: a counterbore (`b`) or a countersink (`s`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoreKind {
    Bore,
    Sink,
}
impl BoreKind {
    pub fn code(self) -> &'static str {
        match self {
            BoreKind::Bore => "b",
            BoreKind::Sink => "s",
        }
    }
}

/// What a counterbore or countersink note says: the hole's diameter and depth, the outer diameter, the counterbore's
/// depth (`cdepth`) or the countersink's included angle (`angle`), and the count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bore {
    pub kind: BoreKind,
    pub dia: f64,
    pub depth: Option<f64>,
    pub outer: f64,
    pub cdepth: f64,
    pub angle: f64,
    pub count: u32,
}

/// `4x Ø6.5 THRU ⌴ Ø11 ↧6.5` (a counterbore: bore diameter and depth) or `Ø6.5 THRU ⌵ Ø13 x 90°` (a countersink:
/// diameter at the surface and the included angle): `boreText`. The hole part follows the hole settings; words mode
/// writes CBORE / CSK.
pub fn bore_text(st: &Hole, b: &Bore, num: &dyn Fn(f64) -> String) -> String {
    let s = st.cleaned();
    let w = s.sym == "words";
    let main = hole_text(&Hole { up: false, ..s }, b.dia, b.depth, b.count, num);
    let extra = match (b.kind, w) {
        (BoreKind::Sink, true) => format!("CSK DIA {} X {} DEG", num(b.outer), num(b.angle)),
        (BoreKind::Sink, false) => format!("⌵ {DIA_SYM}{} x {}°", num(b.outer), num(b.angle)),
        (BoreKind::Bore, true) => {
            format!("CBORE DIA {}{}", num(b.outer), if b.cdepth > 0.0 { format!(" DEEP {}", num(b.cdepth)) } else { String::new() })
        }
        (BoreKind::Bore, false) => {
            format!("⌴ {DIA_SYM}{}{}", num(b.outer), if b.cdepth > 0.0 { format!(" {DEPTH_SYM}{}", num(b.cdepth)) } else { String::new() })
        }
    };
    let text = format!("{main} {extra}");
    if s.up { text.to_uppercase() } else { text }
}

/// What a hole or thread note keeps: the circle's key, what kind it is, the depth (0 = through), the thread's name
/// and pitch, the count, where on the circle the leader starts (an angle, radians) and the settings it was written
/// with.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub key: String,
    pub kind: NoteKind,
    pub depth: f64,
    pub name: String,
    pub pitch: f64,
    pub count: u32,
    pub ang: f64,
    pub hole: Hole,
    pub thread: Thread,
}

/// What a counterbore or countersink note keeps: the hole circle's key, the outer circle's, the kind, the hole's
/// depth, the bore's depth or the countersink's angle, the count, the angle of the leader and the hole settings.
#[derive(Clone, Debug, PartialEq)]
pub struct BoreNote {
    pub key: String,
    pub key2: String,
    pub kind: BoreKind,
    pub depth: f64,
    pub cdepth: f64,
    pub count: u32,
    pub ang: f64,
    pub hole: Hole,
}

/// `[code, value]`
fn row(code: u32, v: Value) -> Value {
    Value::Array(vec![Value::from(code), v])
}
fn text_row(s: &str) -> Value {
    row(1000, Value::String(s.into()))
}
/// `[1000, String(n)]`
fn num_row(n: f64) -> Value {
    row(1000, Value::String(js::num_to_string(n)))
}
/// `[1070, count | 0]`
fn count_row(n: u32) -> Value {
    row(1070, cc_cad::num(js::int32(f64::from(n))))
}
/// `{ [app]: rows }`
fn under(app: &str, rows: Value) -> Value {
    let mut m = Map::new();
    m.insert(app.into(), rows);
    Value::Object(m)
}

/// The rows of a hole or thread note's record.
fn note_rows(n: &Note) -> Value {
    Value::Array(vec![
        text_row("HN1"),
        text_row(&n.key),
        text_row(n.kind.code()),
        num_row(if n.depth > 0.0 { n.depth } else { 0.0 }),
        text_row(&n.name),
        // `pitch || 0`
        num_row(if n.pitch == 0.0 || n.pitch.is_nan() { 0.0 } else { n.pitch }),
        count_row(n.count),
        num_row(n.ang),
        text_row(&format!(r#"{{"h":{},"t":{}}}"#, n.hole.json(), n.thread.json())),
    ])
}

/// The extended data a hole or thread note keeps (`noteXd`), so DXF and DWG carry it. The value of the note's `xd`.
pub fn note_xd(n: &Note) -> Value {
    under(APP, note_rows(n))
}

/// The rows of a counterbore or countersink note's record.
fn note_rows2(n: &BoreNote) -> Value {
    Value::Array(vec![
        text_row("HN2"),
        text_row(&n.key),
        text_row(&n.key2),
        text_row(n.kind.code()),
        num_row(if n.depth > 0.0 { n.depth } else { 0.0 }),
        // `cdepth || 0`
        num_row(if n.cdepth == 0.0 || n.cdepth.is_nan() { 0.0 } else { n.cdepth }),
        count_row(n.count),
        num_row(n.ang),
        text_row(&format!(r#"{{"h":{}}}"#, n.hole.json())),
    ])
}

/// The extended data a counterbore or countersink note keeps (`noteXd2`).
pub fn note_xd2(n: &BoreNote) -> Value {
    under(APP2, note_rows2(n))
}

/// What a drawn centre mark keeps (`cmXd`): its circle's key and the turn of its cross (radians).
pub fn cm_xd(key: &str, rot: f64) -> Value {
    under(CM_APP, Value::Array(vec![text_row("CM1"), text_row(key), num_row(rot)]))
}

/// The reference's `x[i][1]` on a row no code checked first: the second item of an array, the property `1` of an
/// object, the second character of a text; nothing for a number or a truth value. `Err` where the reference throws
/// (a row that is `null`, or missing).
fn cell(x: &[Value], i: usize) -> Result<Option<Cow<'_, Value>>, ()> {
    match x.get(i) {
        None | Some(Value::Null) => Err(()),
        Some(Value::Array(a)) => Ok(a.get(1).map(Cow::Borrowed)),
        Some(Value::Object(o)) => Ok(o.get("1").map(Cow::Borrowed)),
        Some(Value::String(s)) => Ok(s.encode_utf16().nth(1).map(|u| Cow::Owned(Value::String(String::from_utf16_lossy(&[u]))))),
        Some(Value::Bool(_) | Value::Number(_)) => Ok(None),
    }
}

/// `String(v ?? '')`
fn text_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => js::to_js_string(v),
    }
}

/// `Number(v)`, 0 when it is not finite.
fn finite_of(v: Option<&Value>) -> f64 {
    let n = js::to_number_opt(v);
    if n.is_finite() { n } else { 0.0 }
}

/// `Math.max(0, n)` of a finite number, without the sign of a zero.
fn not_below_zero(n: f64) -> f64 {
    if n > 0.0 { n } else { 0.0 }
}

/// A count as a record keeps it: a whole number from 2 to 999, else 1.
fn count_of(v: Option<&Value>) -> u32 {
    let c = finite_of(v).trunc();
    if !(2.0..=999.0).contains(&c) {
        return 1;
    }
    (2u32..=999).find(|k| f64::from(*k) == c).unwrap_or(1)
}

/// The longest settings text a record is read with, in bytes. The text this module writes is about 110 bytes; the
/// reference parses any length. A file can carry megabytes there, and parsing them would cost memory many times
/// their size at every edit that the notes follow, so a longer text reads as "no settings" (the defaults).
pub const SETTINGS_TEXT_MAX: usize = 2048;

/// The settings a record was written with: `JSON.parse(text)`, an empty object when it does not parse or is longer
/// than [`SETTINGS_TEXT_MAX`]. `Err` for the JSON `null`, where the reference throws.
fn settings_of_record(text: &str) -> Result<Option<Value>, ()> {
    if text.len() > SETTINGS_TEXT_MAX {
        return Ok(None);
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Null) => Err(()),
        Ok(v) => Ok(Some(v)),
        Err(_) => Ok(None),
    }
}

/// The rows a record is kept in: `e.xd[app]`, when it is a list.
fn rows_of<'a>(e: &'a Entity, app: &str) -> Option<&'a Vec<Value>> {
    e.extra.get("xd")?.get(app)?.as_array()
}

/// The record of a hole or thread note, or None when the object has none that reads (`readNoteXd`).
pub fn read_note_xd(e: &Entity) -> Option<Note> {
    let x = rows_of(e, APP)?;
    if x.len() < 9 || cell(x, 0).ok()?.as_deref().and_then(Value::as_str) != Some("HN1") {
        return None;
    }
    let key = text_of(cell(x, 1).ok()?.as_deref());
    if !valid_key(&key) {
        return None;
    }
    // `String(x[8][1])` inside the reference's `try`: a row that is null there is "no settings", not an error
    let set = match cell(x, 8) {
        Ok(v) => settings_of_record(&v.as_deref().map_or_else(|| "undefined".to_string(), js::to_js_string)).ok()?,
        Err(()) => None,
    };
    let count = count_of(cell(x, 6).ok()?.as_deref());
    let kind = if cell(x, 2).ok()?.as_deref().and_then(Value::as_str) == Some("t") { NoteKind::Thread } else { NoteKind::Hole };
    Some(Note {
        key,
        kind,
        depth: not_below_zero(finite_of(cell(x, 3).ok()?.as_deref())),
        name: js::slice16(&text_of(cell(x, 4).ok()?.as_deref()), 80),
        pitch: not_below_zero(finite_of(cell(x, 5).ok()?.as_deref())),
        count,
        ang: finite_of(cell(x, 7).ok()?.as_deref()),
        hole: clean_hole(field(set.as_ref(), "h")),
        thread: clean_thread(field(set.as_ref(), "t")),
    })
}

/// The record of a counterbore or countersink note, or None when the object has none that reads (`readNoteXd2`).
pub fn read_note_xd2(e: &Entity) -> Option<BoreNote> {
    let x = rows_of(e, APP2)?;
    if x.len() < 9 || cell(x, 0).ok()?.as_deref().and_then(Value::as_str) != Some("HN2") {
        return None;
    }
    let k = |i: usize| cell(x, i).map(|v| text_of(v.as_deref()));
    let (key, key2) = (k(1).ok()?, k(2).ok()?);
    if !valid_key(&key) || !valid_key(&key2) {
        return None;
    }
    let set = match k(8) {
        Ok(text) => settings_of_record(&text).ok()?,
        Err(()) => None,
    };
    let count = count_of(cell(x, 6).ok()?.as_deref());
    Some(BoreNote {
        key,
        key2,
        kind: if k(3).ok()? == "s" { BoreKind::Sink } else { BoreKind::Bore },
        depth: not_below_zero(finite_of(cell(x, 4).ok()?.as_deref())),
        cdepth: not_below_zero(finite_of(cell(x, 5).ok()?.as_deref())),
        count,
        ang: finite_of(cell(x, 7).ok()?.as_deref()),
        hole: clean_hole(field(set.as_ref(), "h")),
    })
}

/// What a drawn centre mark keeps, or None when the object has no record that reads (`readCmXd`): the circle's key
/// and the turn of the cross.
pub fn read_cm_xd(e: &Entity) -> Option<(String, f64)> {
    let x = rows_of(e, CM_APP)?;
    if x.len() < 3 || cell(x, 0).ok()?.as_deref().and_then(Value::as_str) != Some("CM1") {
        return None;
    }
    let key = text_of(cell(x, 1).ok()?.as_deref());
    let rot = finite_of(cell(x, 2).ok()?.as_deref());
    valid_key(&key).then_some((key, rot))
}

// ---- from holenote-cmd.js: the settings as they apply, and the pass that writes the notes again ----

/// The Mechanical page's three groups as they apply now, and the whole of the drawing's note settings (`set`).
#[derive(Clone, Debug, PartialEq)]
pub struct Groups {
    pub hole: Hole,
    pub thread: Thread,
    pub cm: Cm,
    /// the centre mark group is set (not the defaults standing in)
    pub cm_set: bool,
    /// `drawing` or `style`
    pub scope: &'static str,
    pub set: Mech,
}

/// The three groups as they apply now (`groupsOf`): this drawing's, or a dimension style's when the settings are kept
/// per style and that style has groups of its own. `style_name` = the style to read (None: the current one, which in
/// this port is always [`STANDARD`]).
pub fn groups_of(doc: &Doc, style_name: Option<&str>) -> Groups {
    let m = clean_mech(doc.meta.get(MECH_KEY));
    let by_style = m.scope == "style";
    let name = style_name.filter(|n| !n.is_empty()).unwrap_or(STANDARD);
    let own = if by_style { m.styles.iter().find(|(k, _)| k == name).map(|(_, g)| *g) } else { None };
    let (hole, thread, cm) = match own {
        Some(g) => (g.hole, g.thread, g.cm),
        None => (m.hole, m.thread, m.cm),
    };
    Groups {
        hole: hole.unwrap_or_default(),
        thread: thread.unwrap_or_default(),
        cm: cm.unwrap_or_default(),
        cm_set: cm.is_some(),
        scope: if by_style { "style" } else { "drawing" },
        set: m,
    }
}

/// `e.xd && e.xd[app]`: the object carries something under the application's name.
fn carries(e: &Entity, app: &str) -> bool {
    e.extra.get("xd").and_then(|x| x.get(app)).is_some_and(|v| js::truthy(Some(v)))
}

/// The circles of the model that have one of these keys, by key (the last one, when two share a key).
fn circles_by_key(doc: &Doc, watched: &BTreeSet<String>) -> BTreeMap<String, Cir> {
    let mut by_key = BTreeMap::new();
    for e in doc.model() {
        if let Some(k) = e.extra.get("key").and_then(Value::as_str).filter(|k| watched.contains(*k))
            && let Some(c) = cir_of(e)
        {
            by_key.insert(k.to_string(), c);
        }
    }
    by_key
}

/// Does a pass over `only` write this note again: every note (None), or the ones that name a changed circle?
fn wanted(only: Option<&BTreeSet<&str>>, key: &str, key2: Option<&str>) -> bool {
    only.is_none_or(|o| o.contains(key) || key2.is_some_and(|k| o.contains(k)))
}

/// The circle keys the notes of a pass name (`only` as in [`rewrite`]): empty when the pass has nothing to write.
fn watched_keys(doc: &Doc, only: Option<&BTreeSet<&str>>) -> BTreeSet<String> {
    let mut watched = BTreeSet::new();
    for e in doc.model() {
        if carries(e, APP)
            && let Some(r) = read_note_xd(e)
            && wanted(only, &r.key, None)
        {
            watched.insert(r.key);
        }
        if carries(e, APP2)
            && let Some(r) = read_note_xd2(e)
            && wanted(only, &r.key, Some(&r.key2))
        {
            watched.insert(r.key);
            watched.insert(r.key2);
        }
    }
    watched
}

/// The note with its words, its leader moved so it starts at `p0`, and (Update) its record: None when nothing of it
/// changes, or when the object is neither a multileader nor a text.
fn rewritten(e: &Entity, text: &str, p0: P2, record: Option<(&str, Value)>) -> Option<Entity> {
    let mut next = e.clone();
    let mut changed = false;
    match &mut next.geo {
        Geo::Mleader(m) => {
            if m.s.as_deref() != Some(text) {
                m.s = Some(text.to_string());
                changed = true;
            }
            if m.pts.len() >= 2
                && let Some(first) = m.pts.first().copied()
                && ((first.x - p0.x).abs() > 1e-12 || (first.y - p0.y).abs() > 1e-12)
            {
                let (dx, dy) = (p0.x - first.x, p0.y - first.y);
                for q in &mut m.pts {
                    q.x += dx;
                    q.y += dy;
                }
                changed = true;
            }
        }
        Geo::Text(t) => {
            if t.s != text {
                t.s = text.to_string();
                changed = true;
            }
        }
        _ => return None,
    }
    if let Some((app, rows)) = record {
        // `{ ...e.xd, ...noteXd(…) }`
        let mut xd = e.extra.get("xd").and_then(Value::as_object).cloned().unwrap_or_default();
        xd.insert(app.to_string(), rows);
        next.extra.insert("xd".into(), Value::Object(xd));
        changed = true;
    }
    changed.then_some(next)
}

/// Write every hole, thread, counterbore and countersink note of the model again from its circle (`rewrite`): with
/// the page's wording (`fresh`, which also puts that wording in the note's record) or the wording the note was
/// written with (the circle changed). `only` = the keys of the circles that changed (None: every note). Inside a
/// change → the number of notes written.
pub fn rewrite(doc: &mut Doc, g: &Groups, fresh: bool, only: Option<&BTreeSet<&str>>) -> Result<usize, DocError> {
    let watched = watched_keys(doc, only);
    rewrite_watched(doc, g, fresh, only, &watched)
}

/// [`rewrite`], with the circle keys its notes name already read (`watched`, from [`watched_keys`] on the same `only`).
/// The reference reads every note and every keyed circle at each followed edit; here a pass reads the records once to
/// find the notes it is about, and nothing more of the drawing when there are none.
fn rewrite_watched(
    doc: &mut Doc,
    g: &Groups,
    fresh: bool,
    only: Option<&BTreeSet<&str>>,
    watched: &BTreeSet<String>,
) -> Result<usize, DocError> {
    if watched.is_empty() {
        return Ok(0);
    }
    let by_key = circles_by_key(doc, watched);
    let num = length_writer(doc, Some(&g.set));
    let mut n = 0usize;
    let notes: Vec<(Entity, Note)> = doc
        .model()
        .filter(|e| carries(e, APP))
        .filter_map(|e| read_note_xd(e).filter(|r| wanted(only, &r.key, None)).map(|r| (e.clone(), r)))
        .collect();
    for (e, r) in notes {
        let Some(cir) = by_key.get(&r.key) else { continue };
        let (hole, thread) = if fresh { (g.hole, g.thread) } else { (r.hole, r.thread) };
        let text = match r.kind {
            NoteKind::Thread => thread_text(&thread, &hole, &r.name, r.pitch, Some(r.depth), r.count, &num),
            NoteKind::Hole => hole_text(&hole, 2.0 * cir.r, Some(r.depth), r.count, &num),
        };
        let p0 = P2::new(cir.cx + r.ang.jcos() * cir.r, cir.cy + r.ang.jsin() * cir.r);
        let record = fresh.then(|| (APP, note_rows(&Note { hole: g.hole, thread: g.thread, ..r.clone() })));
        if let (Some(next), Some(id)) = (rewritten(&e, &text, p0, record), e.id)
            && doc.replace_in(id, next, MODEL)?
        {
            n = n.saturating_add(1);
        }
    }
    // read after the first pass wrote: a note that carries both records gets the counterbore's words and leader
    let notes: Vec<(Entity, BoreNote)> = doc
        .model()
        .filter(|e| carries(e, APP2))
        .filter_map(|e| read_note_xd2(e).filter(|r| wanted(only, &r.key, Some(&r.key2))).map(|r| (e.clone(), r)))
        .collect();
    for (e, r) in notes {
        let (Some(cir), Some(out)) = (by_key.get(&r.key), by_key.get(&r.key2)) else { continue };
        if out.r <= cir.r {
            continue;
        }
        let hole = if fresh { g.hole } else { r.hole };
        let bore = Bore {
            kind: r.kind,
            dia: 2.0 * cir.r,
            depth: Some(r.depth),
            outer: 2.0 * out.r,
            cdepth: r.cdepth,
            angle: r.cdepth,
            count: r.count,
        };
        let text = bore_text(&hole, &bore, &num);
        let p0 = P2::new(out.cx + r.ang.jcos() * out.r, out.cy + r.ang.jsin() * out.r);
        let record = fresh.then(|| (APP2, note_rows2(&BoreNote { hole: g.hole, ..r.clone() })));
        if let (Some(next), Some(id)) = (rewritten(&e, &text, p0, record), e.id)
            && doc.replace_in(id, next, MODEL)?
        {
            n = n.saturating_add(1);
        }
    }
    Ok(n)
}

/// Rewrite every note with the page's wording (`fresh`) or its own (`updateNotes`), as one undo step → the number
/// written. The reference also draws the centre marks again here; this port has none (see the module's note).
pub fn update_notes(doc: &mut Doc, fresh: bool) -> Result<usize, DocError> {
    let g = groups_of(doc, None);
    doc.change("UPDATENOTES", |d| rewrite(d, &g, fresh, None))
}

/// The note follows its circle (`holenote-cmd.js`'s edit hook): when a change touched a circle a note names, the
/// note's leader end and numbers are written again inside the change, so they are part of its undo step. `touched` =
/// the keys of the model objects the change touched, as they were before and as they are.
pub fn follow(doc: &mut Doc, touched: &[String]) -> Result<(), DocError> {
    if touched.is_empty() {
        return Ok(());
    }
    let hit: BTreeSet<&str> = touched.iter().map(String::as_str).collect();
    // no note names a touched circle (the usual edit): the settings and the circles are not read at all
    let watched = watched_keys(doc, Some(&hit));
    if watched.is_empty() {
        return Ok(());
    }
    let g = groups_of(doc, None);
    rewrite_watched(doc, &g, false, Some(&hit), &watched).map(|_| ())
}

/// The pass the drawing runs when keyed objects change: the chamfer notes', then the hole notes' (the order the
/// reference's two modules add their hooks in). The drawing keeps one such pass, so both notes share it.
pub fn follow_notes(doc: &mut Doc, touched: &[String]) -> Result<(), DocError> {
    crate::chamfernote::follow(doc, touched)?;
    follow(doc, touched)
}

/// Turn the pass on (`Doc.editHooks.add(…)` when `holenote-cmd.js` loads): after this, `Doc::change` runs
/// [`follow_notes`] before it records a step that touched a keyed object of the model. The engine installs it once;
/// [`crate::chamfernote::install`] installs the same pass.
pub fn install() {
    cc_cad::doc::install_key_hook(follow_notes);
}

#[cfg(test)]
mod tests {
    //! Expected values: the reference's own test (`tests/tools/cadcraft-test/holenote.mjs`, CadCraft 0.14.2) where a
    //! case says "holenote.mjs"; every other value is `holenote.js` / `holenote-cmd.js` of 0.14.2 run under Node on
    //! the same input. Where the reference throws, the test says so and expects "no note".
    use super::*;
    use serde_json::json;
    use std::f64::consts::PI;

    /// holenote.mjs's `num`: at most 2 decimals.
    fn num(v: f64) -> String {
        js::num_to_string(js::round(v * 100.0) / 100.0)
    }
    fn hole(v: Value) -> Hole {
        clean_hole(Some(&v))
    }
    fn thread(v: Value) -> Thread {
        clean_thread(Some(&v))
    }
    fn doc(ents: Value) -> Doc {
        let mut d = Doc::new();
        d.load(&json!({ "layers": [{ "name": "0" }, { "name": "B" }], "entities": ents }));
        d
    }
    fn circ(id: u64, x: f64, y: f64, r: f64, layer: &str) -> Value {
        json!({ "id": id, "type": "circle", "layer": layer, "cx": x, "cy": y, "r": r })
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9
    }

    #[test]
    fn a_hole_note_is_written_with_symbols_or_words_in_either_order() {
        let d = Hole::default();
        // holenote.mjs, "hole text"
        assert_eq!(hole_text(&d, 6.5, None, 4, &num), "4X Ø6.5 THRU");
        assert_eq!(hole_text(&hole(json!({ "up": false })), 6.5, None, 4, &num), "4x Ø6.5 THRU");
        assert_eq!(hole_text(&hole(json!({ "sym": "words", "up": false })), 6.5, Some(12.0), 1, &num), "DIA 6.5 DEEP 12");
        assert_eq!(hole_text(&hole(json!({ "ord": "dpc", "sep": ", " })), 6.5, Some(12.0), 4, &num), "Ø6.5, ↧12, 4X");
        assert_eq!(hole_text(&hole(json!({ "thru": "THRU ALL" })), 8.0, None, 1, &num), "Ø8 THRU ALL");
        assert_eq!(
            hole_text(&hole(json!({ "sep": "junk", "ord": "zz", "thru": "x" })), 5.0, None, 1, &num),
            "Ø5 THRU",
            "bad settings fall back"
        );
        assert_eq!(hole_text(&d, 5.0, None, 1000, &num), "Ø5 THRU", "a count over 999 is not written");
        // under Node
        assert_eq!(hole_text(&hole(json!({ "sym": "words" })), 6.5, None, 4, &num), "4X DIA 6.5 THRU");
        assert_eq!(hole_text(&hole(json!({ "sep": " - ", "up": false })), 6.5, Some(3.0), 2, &num), "2x Ø6.5 - ↧3");
        let all = hole(json!({ "ord": "dpc", "sep": " - ", "sym": "words", "thru": "THROUGH", "up": false }));
        assert_eq!(hole_text(&all, 6.5, None, 3, &num), "DIA 6.5 - THROUGH - 3x");
        assert_eq!(hole_text(&hole(json!({ "ord": "dpc" })), 6.5, None, 1, &num), "Ø6.5 THRU");
        assert_eq!(hole_text(&hole(json!({ "ord": "dpc", "up": false })), 6.5, None, 2, &num), "Ø6.5 THRU 2x");
        // a depth that is not above 0, or not a number, is "through"
        assert_eq!(hole_text(&d, 6.5, Some(-1.0), 1, &num), "Ø6.5 THRU");
        assert_eq!(hole_text(&d, 6.5, Some(f64::INFINITY), 1, &num), "Ø6.5 THRU");
        assert_eq!(hole_text(&d, 6.5, Some(f64::NAN), 999, &num), "999X Ø6.5 THRU");
        // countText(0, 1, 2, 4, 999, 1000) and depthText
        let counts: Vec<String> = [0, 1, 2, 4, 999, 1000].into_iter().map(count_text).collect();
        assert_eq!(counts, ["", "", "2x", "4x", "999x", ""]);
        assert_eq!(depth_text(Some(12.0), "sym", "THRU", &num), "↧12");
        assert_eq!(depth_text(Some(12.0), "words", "THRU", &num), "DEEP 12");
        assert_eq!(depth_text(Some(0.0), "sym", "THRU ALL", &num), "THRU ALL");
        assert_eq!(depth_text(None, "words", "THROUGH", &num), "THROUGH");
        // settings made by hand with a word of no list are cleaned again, as `holeText` cleans what it is given
        let odd = Hole { ord: "zz", sep: "\"", sym: "?", thru: "x", up: false };
        assert_eq!(hole_text(&odd, 5.0, None, 2, &num), "2x Ø5 THRU");
    }

    #[test]
    fn a_thread_note_is_the_name_with_the_pitch_when_asked_and_the_depth() {
        let (t, h) = (Thread::default(), Hole::default());
        // holenote.mjs, "thread text"
        assert_eq!(thread_text(&t, &h, "M6", 1.0, Some(12.0), 1, &num), "M6 ↧12");
        assert_eq!(thread_text(&thread(json!({ "pitch": true })), &h, "M6", 1.0, None, 2, &num), "2X M6X1 THRU");
        let words = thread(json!({ "pitch": true, "dword": "words" }));
        let low = hole(json!({ "up": false }));
        assert_eq!(thread_text(&words, &low, "1/4-20 UNC", 0.0, Some(10.0), 1, &num), "1/4-20 UNC DEEP 10", "typed text gets no pitch");
        // under Node
        let comma = thread(json!({ "pitch": true, "sep": ", " }));
        assert_eq!(
            thread_text(&comma, &hole(json!({ "up": false, "thru": "THRU ALL" })), "M12", 1.75, None, 3, &num),
            "3x M12x1.75, THRU ALL"
        );
        let pitch = thread(json!({ "pitch": true }));
        assert_eq!(thread_text(&pitch, &low, "Mx", 1.0, None, 1, &num), "Mx THRU", "M and no digit: no pitch");
        assert_eq!(thread_text(&pitch, &low, "M6", 0.0, None, 1, &num), "M6 THRU", "no pitch known");
        assert_eq!(thread_text(&thread(json!({ "dword": "words", "sep": " - " })), &h, "m8", 1.25, Some(2.5), 1, &num), "M8 - DEEP 2.5");
        assert_eq!(thread_text(&pitch, &low, "straße M1", 1.0, Some(4.0), 1, &num), "straße M1 ↧4");
        assert_eq!(thread_text(&t, &h, "straße", 1.0, None, 1, &num), "STRASSE THRU", "upper case as the reference writes it");
    }

    #[test]
    fn the_thread_list_is_the_metric_coarse_sizes_a_circle_can_stand_for() {
        let names = |dia: f64| {
            threads_near(dia)
                .iter()
                .map(|n| format!("{}:{}:{}", n.name, js::num_to_string(n.d), js::num_to_string(n.pitch)))
                .collect::<Vec<_>>()
                .join(" ")
        };
        // holenote.mjs, "thread list": a 6 circle offers M6 first, a 5 hole (tap drill) offers M6, nothing for absurd
        // diameters, M64 at the top
        assert_eq!(threads_near(6.0).first().map(|n| n.name), Some("M6"));
        assert!(threads_near(5.0).iter().any(|n| n.name == "M6"));
        assert!(threads_near(0.5).is_empty() && threads_near(500.0).is_empty());
        assert_eq!(threads_near(64.0).first().map(|n| n.name), Some("M64"));
        // under Node: the whole lists, nearest first
        let rows = [
            (6.0, "M6:6:1"),
            (5.0, "M5:5:0.8 M6:6:1"),
            (10.2, "M12:12:1.75"),
            (3.3, "M4:4:0.7 M3.5:3.5:0.6"),
            (0.5, ""),
            (500.0, ""),
            (64.0, "M64:64:6"),
            (1.6, "M1.6:1.6:0.35 M2:2:0.4"),
            (0.0, ""),
            (-3.0, ""),
            (12.0, "M12:12:1.75 M14:14:2"),
            (2.459, "M2.5:2.5:0.45 M3:3:0.5"),
            (57.546, "M64:64:6 M60:60:5.5"),
            (8.5, "M10:10:1.5"),
        ];
        for (dia, want) in rows {
            assert_eq!(names(dia), want, "{dia}");
        }
        assert!(threads_near(f64::NAN).is_empty() && threads_near(f64::INFINITY).is_empty());
        // METRIC_COARSE as the reference lists it (29 rows)
        let table = METRIC_COARSE
            .iter()
            .map(|(n, d, p)| format!("{n}/{}/{}", js::num_to_string(*d), js::num_to_string(*p)))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            table,
            "M1.6/1.6/0.35 M2/2/0.4 M2.5/2.5/0.45 M3/3/0.5 M3.5/3.5/0.6 M4/4/0.7 M5/5/0.8 M6/6/1 M8/8/1.25 M10/10/1.5 M12/12/1.75 M14/14/2 \
             M16/16/2 M18/18/2.5 M20/20/2.5 M22/22/2.5 M24/24/3 M27/27/3 M30/30/3.5 M33/33/3.5 M36/36/4 M39/39/4 M42/42/4.5 M45/45/4.5 \
             M48/48/5 M52/52/5 M56/56/5.5 M60/60/5.5 M64/64/6"
        );
    }

    #[test]
    fn the_three_groups_are_cleaned_to_known_values() {
        let d = Hole::default();
        assert_eq!(d.to_value(), json!({ "ord": "cdp", "sep": " ", "sym": "sym", "thru": "THRU", "up": true }));
        for bad in [json!("x"), json!([]), json!({ "ord": 5, "sep": ",", "sym": "WORDS", "thru": "thru", "up": 0 }), json!({ "up": null })]
        {
            assert_eq!(hole(bad.clone()), d, "{bad}");
        }
        assert_eq!(clean_hole(None), d);
        let all = hole(json!({ "ord": "dpc", "sep": " - ", "sym": "words", "thru": "THROUGH", "up": false }));
        assert_eq!(all, Hole { ord: "dpc", sep: " - ", sym: "words", thru: "THROUGH", up: false });
        assert_eq!(all.to_value(), json!({ "ord": "dpc", "sep": " - ", "sym": "words", "thru": "THROUGH", "up": false }));
        assert_eq!(clean_thread(Some(&Value::Null)), Thread::default());
        assert_eq!(Thread::default().to_value(), json!({ "pitch": false, "dword": "sym", "sep": " " }));
        assert_eq!(thread(json!({ "pitch": true, "dword": "words", "sep": ", " })), Thread { pitch: true, dword: "words", sep: ", " });
        assert_eq!(thread(json!({ "pitch": 1, "dword": "x", "sep": "" })), Thread::default());
        let cm = |v: Value| clean_cm(Some(&v));
        assert_eq!(clean_cm(None), Cm::default());
        assert_eq!(Cm::default().to_value(), json!({ "size": 0, "lines": false, "over": 0, "pct": false }));
        assert_eq!(cm(json!({ "size": 3, "lines": true, "over": 30, "pct": true })), Cm { size: 3.0, lines: true, over: 30.0, pct: true });
        // holenote.mjs: bad centre mark values to zero
        assert_eq!(cm(json!({ "size": -1, "over": "x", "lines": 1, "pct": "yes" })), Cm::default());
        assert_eq!(cm(json!({ "size": 1e6, "over": 1_000_001 })), Cm { size: 1e6, ..Cm::default() });
        assert_eq!(cm(json!({ "size": 2.5 })).to_value(), json!({ "size": 2.5, "lines": false, "over": 0, "pct": false }));
        // holenote.mjs: the centre mark's pass is a length or a share of the radius
        assert_eq!(cm_length(&cm(json!({ "over": 3 })), 10.0), 3.0);
        assert_eq!(cm_length(&cm(json!({ "over": 30, "pct": true })), 10.0), 3.0);
        assert_eq!(cm_length(&Cm::default(), 10.0), 0.0);
        assert_eq!(cm_length(&cm(json!({ "over": 12.5, "pct": true })), 8.0), 1.0);
    }

    #[test]
    fn a_counterbore_and_a_countersink_note_follow_the_hole_settings() {
        let b = |kind, depth, outer, cdepth, angle, count| Bore { kind, dia: 6.5, depth, outer, cdepth, angle, count };
        let d = Hole::default();
        let low = hole(json!({ "up": false }));
        // holenote.mjs, "counterbore, countersink"
        assert_eq!(bore_text(&d, &b(BoreKind::Bore, None, 11.0, 6.5, 90.0, 2), &num), "2X Ø6.5 THRU ⌴ Ø11 ↧6.5");
        assert_eq!(bore_text(&low, &b(BoreKind::Sink, None, 13.0, 0.0, 90.0, 1), &num), "Ø6.5 THRU ⌵ Ø13 x 90°");
        let words = hole(json!({ "sym": "words" }));
        assert_eq!(bore_text(&words, &b(BoreKind::Bore, Some(12.0), 11.0, 6.0, 90.0, 1), &num), "DIA 6.5 DEEP 12 CBORE DIA 11 DEEP 6");
        // under Node
        assert_eq!(bore_text(&words, &b(BoreKind::Sink, None, 13.0, 0.0, 82.0, 4), &num), "4X DIA 6.5 THRU CSK DIA 13 X 82 DEG");
        let words_low = hole(json!({ "sym": "words", "up": false }));
        assert_eq!(bore_text(&words_low, &b(BoreKind::Sink, None, 13.0, 0.0, 82.0, 4), &num), "4x DIA 6.5 THRU CSK DIA 13 X 82 DEG");
        assert_eq!(bore_text(&d, &b(BoreKind::Sink, None, 13.0, 0.0, 90.0, 4), &num), "4X Ø6.5 THRU ⌵ Ø13 X 90°");
        assert_eq!(bore_text(&low, &b(BoreKind::Bore, None, 11.0, 0.0, 90.0, 1), &num), "Ø6.5 THRU ⌴ Ø11", "no counterbore depth");
        assert_eq!(bore_text(&words_low, &b(BoreKind::Bore, None, 11.0, 0.0, 90.0, 1), &num), "DIA 6.5 THRU CBORE DIA 11");
        let dpc = hole(json!({ "ord": "dpc", "sep": ", ", "up": false }));
        assert_eq!(bore_text(&dpc, &b(BoreKind::Bore, Some(20.0), 11.0, 6.5, 90.0, 2), &num), "Ø6.5, ↧20, 2x ⌴ Ø11 ↧6.5");
    }

    /// holenote.mjs's plate: four 6.5 holes and a 12 hole on layer 0, one 6.5 hole on layer B.
    fn plate() -> Doc {
        doc(json!([
            circ(1, 10.0, 10.0, 3.25, "0"),
            circ(2, 40.0, 10.0, 3.25, "0"),
            circ(3, 10.0, 30.0, 3.25, "0"),
            circ(4, 40.0, 30.0, 3.25, "0"),
            circ(5, 25.0, 20.0, 6.0, "0"),
            circ(6, 5.0, 5.0, 3.25, "B"),
            { "id": 7, "type": "line", "layer": "0", "x1": 0, "y1": 50, "x2": 50, "y2": 50 }
        ]))
    }

    #[test]
    fn equal_circles_and_the_two_circles_of_a_counterbore_are_found() {
        // holenote.mjs: equal circles are the same radius and layer only (4 of 6)
        let d = plate();
        assert_eq!(equal_circles(&d, 1), [1, 2, 3, 4]);
        // under Node
        assert_eq!(equal_circles(&d, 3), [3, 1, 2, 4], "the picked one first");
        assert_eq!(equal_circles(&d, 6), [6]);
        assert_eq!(equal_circles(&d, 5), [5]);
        assert!(equal_circles(&d, 7).is_empty() && equal_circles(&d, 99).is_empty(), "a line, and no object");
        // holenote.mjs: three counterbored holes (two alike) and a lone circle
        let b = doc(json!([
            circ(1, 10.0, 10.0, 3.25, "0"),
            circ(2, 10.0, 10.0, 5.5, "0"),
            circ(3, 40.0, 10.0, 3.25, "0"),
            circ(4, 40.0, 10.0, 5.5, "0"),
            circ(5, 70.0, 10.0, 3.0, "0"),
            circ(6, 70.0, 10.0, 6.0, "0"),
            circ(7, 100.0, 10.0, 2.0, "0")
        ]));
        let ids = |p: Option<Pair>| p.map(|p| (p.hole.id, p.outer.id));
        let pr = concentric_pair(&b, 2).expect("a pair");
        assert_eq!((pr.hole.r, pr.outer.r), (3.25, 5.5), "found from the outer circle");
        assert_eq!(ids(concentric_pair(&b, 1)), Some((1, 2)), "found from the inner circle");
        assert_eq!(concentric_pair(&b, 7), None, "a lone circle has no pair");
        assert_eq!(concentric_pair(&b, 99), None);
        assert_eq!(equal_pairs(&b, &pr), 2, "2 of 3");
        let p5 = concentric_pair(&b, 5).expect("a pair");
        assert_eq!(((p5.hole.id, p5.outer.id), equal_pairs(&b, &p5)), ((5, 6), 1));
        // under Node: rings. The nearest larger circle is the bore; from the outermost, the nearest smaller is the
        // hole; another layer does not pair; a centre or a radius within 1e-9 of its size is the same
        let d = doc(json!([
            circ(1, 0.0, 0.0, 2.0, "0"),
            circ(2, 0.0, 0.0, 4.0, "0"),
            circ(3, 0.0, 0.0, 6.0, "0"),
            circ(4, 0.0, 0.0, 5.0, "B"),
            circ(5, 1e-12, 0.0, 3.0, "0"),
            circ(6, 0.0, 0.0, 4.0, "0"),
            circ(7, 0.0, 0.0, 2.000000001, "0")
        ]));
        let got: Vec<Option<(u64, u64)>> = (1..=7).map(|i| ids(concentric_pair(&d, i))).collect();
        assert_eq!(got, [Some((1, 5)), Some((2, 3)), Some((2, 3)), None, Some((5, 2)), Some((6, 3)), Some((7, 5))]);
        assert_eq!((equal_circles(&d, 1), equal_circles(&d, 2), equal_circles(&d, 4)), (vec![1, 7], vec![2, 6], vec![4]));
    }

    const SET: &str = r#"{"h":{"ord":"cdp","sep":" ","sym":"sym","thru":"THRU","up":true},"t":{"pitch":false,"dword":"sym","sep":" "}}"#;

    fn note(key: &str, kind: NoteKind) -> Note {
        Note {
            key: key.into(),
            kind,
            depth: 0.0,
            name: String::new(),
            pitch: 0.0,
            count: 1,
            ang: 0.0,
            hole: Hole::default(),
            thread: Thread::default(),
        }
    }
    fn bore_note(kind: BoreKind) -> BoreNote {
        BoreNote { key: "k1".into(), key2: "k2".into(), kind, depth: 0.0, cdepth: 0.0, count: 1, ang: 0.0, hole: Hole::default() }
    }

    #[test]
    fn a_note_keeps_its_circle_in_extended_data() {
        // noteXd('nabc', 'h', { depth: 0, count: 4, ang: Math.PI / 4, hole: { sym: 'words' }, thread: { pitch: true } })
        let n = Note {
            count: 4,
            ang: PI / 4.0,
            hole: hole(json!({ "sym": "words" })),
            thread: thread(json!({ "pitch": true })),
            ..note("nabc", NoteKind::Hole)
        };
        assert_eq!(
            note_xd(&n),
            json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "nabc"], [1000, "h"], [1000, "0"], [1000, ""], [1000, "0"], [1070, 4], [1000, "0.7853981633974483"],
                [1000, "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"words\",\"thru\":\"THRU\",\"up\":true},\"t\":{\"pitch\":true,\"dword\":\"sym\",\"sep\":\" \"}}"]] })
        );
        // noteXd('nabc', 't', { depth: 12, name: 'M6', pitch: 1, count: 1, ang: -0.5 })
        let t = Note { depth: 12.0, name: "M6".into(), pitch: 1.0, ang: -0.5, ..note("nabc", NoteKind::Thread) };
        assert_eq!(
            note_xd(&t),
            json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "nabc"], [1000, "t"], [1000, "12"], [1000, "M6"], [1000, "1"], [1070, 1], [1000, "-0.5"], [1000, SET]] })
        );
        // noteXd('k', 'h', { depth: -3, pitch: NaN, count: 2, ang: 1e21 })
        let odd = Note { depth: -3.0, pitch: f64::NAN, count: 2, ang: 1e21, ..note("k", NoteKind::Hole) };
        assert_eq!(
            note_xd(&odd),
            json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "k"], [1000, "h"], [1000, "0"], [1000, ""], [1000, "0"], [1070, 2], [1000, "1e+21"], [1000, SET]] })
        );
        // noteXd2('k1', 'k2', 'b', { depth: 12, cdepth: 6.5, count: 2, ang: Math.PI / 4, hole: { up: false } })
        let b =
            BoreNote { depth: 12.0, cdepth: 6.5, count: 2, ang: PI / 4.0, hole: hole(json!({ "up": false })), ..bore_note(BoreKind::Bore) };
        assert_eq!(
            note_xd2(&b),
            json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, "k1"], [1000, "k2"], [1000, "b"], [1000, "12"], [1000, "6.5"], [1070, 2], [1000, "0.7853981633974483"],
                [1000, "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"sym\",\"thru\":\"THRU\",\"up\":false}}"]] })
        );
        // noteXd2('k1', 'k2', 's', { cdepth: 90 })
        let s = BoreNote { cdepth: 90.0, ..bore_note(BoreKind::Sink) };
        assert_eq!(
            note_xd2(&s),
            json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, "k1"], [1000, "k2"], [1000, "s"], [1000, "0"], [1000, "90"], [1070, 1], [1000, "0"],
                [1000, "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"sym\",\"thru\":\"THRU\",\"up\":true}}"]] })
        );
        // cmXd('k') and cmXd('k', Math.PI / 6)
        assert_eq!(cm_xd("k", 0.0), json!({ "CADCRAFT_CENTERMARK": [[1000, "CM1"], [1000, "k"], [1000, "0"]] }));
        assert_eq!(cm_xd("k", PI / 6.0), json!({ "CADCRAFT_CENTERMARK": [[1000, "CM1"], [1000, "k"], [1000, "0.5235987755982988"]] }));
        // what was written reads back
        let on = |xd: Value| {
            Entity::from_value(
                &json!({ "type": "mleader", "id": 1, "layer": "0", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }], "s": "n", "xd": xd }),
            )
        };
        let full = Note { kind: NoteKind::Thread, depth: 12.0, name: "M6".into(), pitch: 1.0, ..n.clone() };
        assert_eq!(read_note_xd(&on(note_xd(&full))), Some(full));
        let sink =
            BoreNote { depth: 3.0, cdepth: 82.0, count: 2, ang: -1.0, hole: hole(json!({ "up": false })), ..bore_note(BoreKind::Sink) };
        assert_eq!(read_note_xd2(&on(note_xd2(&sink))), Some(sink));
        assert_eq!(read_cm_xd(&on(cm_xd("k", 0.25))), Some(("k".into(), 0.25)));
        assert_eq!(read_note_xd(&on(json!({}))), None);
        assert_eq!(read_note_xd2(&on(note_xd(&n))), None, "another record is not this one");
    }

    #[test]
    fn a_hostile_record_reads_as_no_note_or_with_its_bad_values_replaced() {
        let on = |app: &str, rows: Value| {
            let mut xd = Map::new();
            xd.insert(app.to_string(), rows);
            Entity::from_value(
                &json!({ "type": "mleader", "id": 1, "layer": "0", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }], "s": "n", "xd": xd }),
            )
        };
        let read = |rows: Value| read_note_xd(&on(APP, rows));
        let good: Vec<Value> = vec![
            json!([1000, "HN1"]),
            json!([1000, "k"]),
            json!([1000, "t"]),
            json!([1000, "12"]),
            json!([1000, "M6"]),
            json!([1000, "1"]),
            json!([1070, 4]),
            json!([1000, "0.5"]),
            json!([1000, "{\"h\":{\"ord\":\"dpc\",\"up\":false},\"t\":{\"pitch\":true}}"]),
        ];
        let w = |i: usize, v: Value| {
            let mut r = good.clone();
            r[i] = v;
            Value::Array(r)
        };
        let want = Note {
            key: "k".into(),
            kind: NoteKind::Thread,
            depth: 12.0,
            name: "M6".into(),
            pitch: 1.0,
            count: 4,
            ang: 0.5,
            hole: Hole { ord: "dpc", up: false, ..Hole::default() },
            thread: Thread { pitch: true, ..Thread::default() },
        };
        assert_eq!(read(Value::Array(good.clone())), Some(want.clone()));
        let mut longer = good.clone();
        longer.push(json!([1000, "more"]));
        assert_eq!(read(Value::Array(longer)), Some(want.clone()), "rows after the ninth are not read");
        // no note: too short, not a list, another tag, a key that is none
        for (what, rows) in [
            ("short", Value::Array(good.iter().take(8).cloned().collect())),
            ("not a list", json!("x")),
            ("tag", w(0, json!([1000, "HN2"]))),
            ("a space in the key", w(1, json!([1000, "k k"]))),
            ("a key of 41", w(1, json!([1000, "k".repeat(41)]))),
            ("an empty key", w(1, json!([1000, ""]))),
            ("a null key", w(1, json!([1000, null]))),
            ("no key", w(1, json!([1000]))),
        ] {
            assert_eq!(read(rows), None, "{what}");
        }
        // where the reference throws (a row that is null, settings that are the JSON null): no note, and no panic
        for (what, rows) in [
            ("row 1 null", w(1, Value::Null)),
            ("row 4 null", w(4, Value::Null)),
            ("row 0 null", w(0, Value::Null)),
            ("row 7 null", w(7, Value::Null)),
            ("settings null", w(8, json!([1000, "null"]))),
        ] {
            assert_eq!(read(rows), None, "{what}");
        }
        // the reference's loose readings, each changing one value of the good record
        let default_set = Note { hole: Hole::default(), thread: Thread::default(), ..want.clone() };
        let cases: Vec<(&str, Value, Note)> = vec![
            ("a key of 40", w(1, json!([1000, "k".repeat(40)])), Note { key: "k".repeat(40), ..want.clone() }),
            ("a number as the key", w(1, json!([1000, 5])), Note { key: "5".into(), ..want.clone() }),
            ("a text as a row: its second character", w(1, json!("ab")), Note { key: "b".into(), ..want.clone() }),
            ("an object as a row: its property 1", w(1, json!({ "1": "kk" })), Note { key: "kk".into(), ..want.clone() }),
            ("a number as a row", w(3, json!(7)), Note { depth: 0.0, ..want.clone() }),
            ("another kind", w(2, json!([1000, "x"])), Note { kind: NoteKind::Hole, ..want.clone() }),
            ("a depth below 0", w(3, json!([1000, "-4"])), Note { depth: 0.0, ..want.clone() }),
            ("a depth that is no number", w(3, json!([1000, "abc"])), Note { depth: 0.0, ..want.clone() }),
            ("a depth past the largest number", w(3, json!([1000, "1e400"])), Note { depth: 0.0, ..want.clone() }),
            ("an infinite depth", w(3, json!([1000, "Infinity"])), Note { depth: 0.0, ..want.clone() }),
            ("a depth kept as a number", w(3, json!([1040, 2.5])), Note { depth: 2.5, ..want.clone() }),
            ("a name of 81", w(4, json!([1000, "N".repeat(81)])), Note { name: "N".repeat(80), ..want.clone() }),
            ("a number as the name", w(4, json!([1000, 12])), Note { name: "12".into(), ..want.clone() }),
            ("a null name", w(4, json!([1000, null])), Note { name: String::new(), ..want.clone() }),
            ("a pitch below 0", w(5, json!([1000, "-1"])), Note { pitch: 0.0, ..want.clone() }),
            ("an infinite pitch", w(5, json!([1000, "-Infinity"])), Note { pitch: 0.0, ..want.clone() }),
            ("a count of 1000", w(6, json!([1070, 1000])), Note { count: 1, ..want.clone() }),
            ("a count of 999", w(6, json!([1070, 999])), Note { count: 999, ..want.clone() }),
            ("a count of 2.9", w(6, json!([1070, 2.9])), Note { count: 2, ..want.clone() }),
            ("a count as text", w(6, json!([1070, "7"])), Note { count: 7, ..want.clone() }),
            ("a count below 0", w(6, json!([1070, -5])), Note { count: 1, ..want.clone() }),
            ("a count that is no number", w(6, json!([1070, "x"])), Note { count: 1, ..want.clone() }),
            ("an angle that is no number", w(7, json!([1000, "NaN"])), Note { ang: 0.0, ..want.clone() }),
            ("an infinite angle", w(7, json!([1000, "Infinity"])), Note { ang: 0.0, ..want.clone() }),
            ("an angle", w(7, json!([1000, "-2.5e-1"])), Note { ang: -0.25, ..want.clone() }),
            ("settings that do not parse", w(8, json!([1000, "{bad"])), default_set.clone()),
            ("settings that are a number", w(8, json!([1000, "5"])), default_set.clone()),
            ("settings that are a list", w(8, json!([1000, "[1]"])), default_set.clone()),
            ("settings that are a text", w(8, json!([1000, "\"x\""])), default_set.clone()),
            ("no settings", w(8, json!([1000])), default_set.clone()),
            ("the settings row null", w(8, Value::Null), default_set.clone()),
            ("settings kept as an object", w(8, json!([1000, { "h": { "up": false } }])), default_set.clone()),
            ("groups that are no objects", w(8, json!([1000, "{\"h\":null,\"t\":5}"])), default_set.clone()),
            (
                "words",
                w(
                    8,
                    json!([
                        1000,
                        "{\"h\":{\"sym\":\"words\",\"thru\":\"THRU ALL\",\"sep\":\" - \"},\"t\":{\"dword\":\"words\",\"sep\":\", \"}}"
                    ]),
                ),
                Note {
                    hole: Hole { sep: " - ", sym: "words", thru: "THRU ALL", ..Hole::default() },
                    thread: Thread { dword: "words", sep: ", ", ..Thread::default() },
                    ..want.clone()
                },
            ),
        ];
        for (what, rows, note) in cases {
            assert_eq!(read(rows), Some(note), "{what}");
        }

        // a counterbore or countersink note's record
        let read2 = |rows: Value| read_note_xd2(&on(APP2, rows));
        let good2: Vec<Value> = vec![
            json!([1000, "HN2"]),
            json!([1000, "k1"]),
            json!([1000, "k2"]),
            json!([1000, "s"]),
            json!([1000, "12"]),
            json!([1000, "82"]),
            json!([1070, 3]),
            json!([1000, "1.25"]),
            json!([1000, "{\"h\":{\"sym\":\"words\"}}"]),
        ];
        let w2 = |i: usize, v: Value| {
            let mut r = good2.clone();
            r[i] = v;
            Value::Array(r)
        };
        let want2 = BoreNote {
            key: "k1".into(),
            key2: "k2".into(),
            kind: BoreKind::Sink,
            depth: 12.0,
            cdepth: 82.0,
            count: 3,
            ang: 1.25,
            hole: Hole { sym: "words", ..Hole::default() },
        };
        assert_eq!(read2(Value::Array(good2.clone())), Some(want2.clone()));
        for (what, rows) in [
            ("short", Value::Array(good2.iter().take(8).cloned().collect())),
            ("tag", w2(0, json!([1000, "HN1"]))),
            ("a bad first key", w2(1, json!([1000, "a/b"]))),
            ("an empty second key", w2(2, json!([1000, ""]))),
            ("not a list", json!(7)),
            // the reference throws on these
            ("row 2 null", w2(2, Value::Null)),
            ("row 5 null", w2(5, Value::Null)),
            ("settings null", w2(8, json!([1000, "null"]))),
        ] {
            assert_eq!(read2(rows), None, "{what}");
        }
        let cases2: Vec<(&str, Value, BoreNote)> = vec![
            ("another kind", w2(3, json!([1000, "x"])), BoreNote { kind: BoreKind::Bore, ..want2.clone() }),
            ("a depth below 0", w2(4, json!([1000, "-1"])), BoreNote { depth: 0.0, ..want2.clone() }),
            ("an infinite bore depth", w2(5, json!([1000, "Infinity"])), BoreNote { cdepth: 0.0, ..want2.clone() }),
            ("a bore depth below 0", w2(5, json!([1000, "-3"])), BoreNote { cdepth: 0.0, ..want2.clone() }),
            ("a count of 1000", w2(6, json!([1070, 1000])), BoreNote { count: 1, ..want2.clone() }),
            ("an angle that is no number", w2(7, json!([1000, "q"])), BoreNote { ang: 0.0, ..want2.clone() }),
            ("settings that do not parse", w2(8, json!([1000, "{"])), BoreNote { hole: Hole::default(), ..want2.clone() }),
            ("the settings row null", w2(8, Value::Null), BoreNote { hole: Hole::default(), ..want2.clone() }),
        ];
        for (what, rows, note) in cases2 {
            assert_eq!(read2(rows), Some(note), "{what}");
        }

        // a centre mark's record
        let readc = |rows: Value| read_cm_xd(&on(CM_APP, rows));
        assert_eq!(readc(json!([[1000, "CM1"], [1000, "k"], [1000, "0.5"]])), Some(("k".into(), 0.5)));
        assert_eq!(readc(json!([[1000, "CM1"], [1000, "k"], [1000, "x"]])), Some(("k".into(), 0.0)));
        assert_eq!(readc(json!([[1000, "CM1"], [1000, "k"], [1000, "Infinity"]])), Some(("k".into(), 0.0)));
        for bad in [
            json!([[1000, "CM1"], [1000, "k"]]),
            json!([[1000, "CM2"], [1000, "k"], [1000, "0"]]),
            json!([[1000, "CM1"], [1000, "k!"], [1000, "0"]]),
            // the reference throws on these
            json!([[1000, "CM1"], null, [1000, "0"]]),
            json!([[1000, "CM1"], [1000, "k"], null]),
        ] {
            assert_eq!(readc(bad.clone()), None, "{bad}");
        }
    }

    #[test]
    fn the_groups_apply_to_the_drawing_or_to_each_dimension_style() {
        let mut d = Doc::new();
        let words_low = Hole { sym: "words", up: false, ..Hole::default() };
        // holenote.mjs, "settings": per style, each style its own wording
        d.meta.insert(
            MECH_KEY.into(),
            json!({ "fmt": "multx", "scope": "style", "styles": { "Alt": { "hole": { "sym": "words", "up": false } } } }),
        );
        let alt = groups_of(&d, Some("Alt"));
        assert_eq!((alt.hole, alt.thread, alt.cm, alt.cm_set, alt.scope), (words_low, Thread::default(), Cm::default(), false, "style"));
        assert_eq!(groups_of(&d, Some("Standard")).hole, Hole::default());
        assert_eq!(groups_of(&d, None).hole, Hole::default(), "no name: Standard");
        // ... per drawing, the same for every style
        d.meta.insert(MECH_KEY.into(), json!({ "hole": { "sym": "words" } }));
        let words = Hole { sym: "words", ..Hole::default() };
        let g = groups_of(&d, Some("Alt"));
        assert_eq!((g.hole, g.scope, g.set.hole), (words, "drawing", Some(words)));
        assert_eq!(groups_of(&d, Some("Standard")).hole, words);
        // under Node: a style with groups of its own does not fall back to the drawing's for the ones it lacks; a
        // style without an entry takes the drawing's
        d.meta.insert(
            MECH_KEY.into(),
            json!({ "hole": { "sym": "words" }, "thread": { "pitch": true }, "cm": { "size": 3 }, "scope": "style",
                "styles": { "Standard": { "thread": { "dword": "words" } }, "Other": {} } }),
        );
        let std = groups_of(&d, None);
        assert_eq!(
            (std.hole, std.thread, std.cm, std.cm_set),
            (Hole::default(), Thread { dword: "words", ..Thread::default() }, Cm::default(), false)
        );
        let other = groups_of(&d, Some("Other"));
        assert_eq!((other.hole, other.thread, other.cm_set), (Hole::default(), Thread::default(), false));
        let none = groups_of(&d, Some("None"));
        assert_eq!(
            (none.hole, none.thread, none.cm, none.cm_set, none.scope),
            (words, Thread { pitch: true, ..Thread::default() }, Cm { size: 3.0, ..Cm::default() }, true, "style")
        );
        // no settings at all
        let plain = groups_of(&Doc::new(), None);
        assert_eq!(
            (plain.hole, plain.thread, plain.cm_set, plain.scope, plain.set),
            (Hole::default(), Thread::default(), false, "drawing", Mech::default())
        );
    }

    /// A note as the tests read it: its id, its words and its leader's points.
    type Said = (u64, String, Vec<(f64, f64)>);
    /// The same, as a test writes what it expects.
    type Want<'a> = (u64, &'a str, &'a [(f64, f64)]);

    /// The words and the leader's points of each object that is not a circle, by id.
    fn say(d: &Doc) -> Vec<Said> {
        d.model()
            .filter_map(|e| match &e.geo {
                Geo::Mleader(m) => Some((e.id?, m.s.clone().unwrap_or_default(), m.pts.iter().map(|p| (p.x, p.y)).collect())),
                Geo::Text(t) => Some((e.id?, t.s.clone(), Vec::new())),
                _ => None,
            })
            .collect()
    }
    fn same(got: &[Said], want: &[Want<'_>]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert_eq!((g.0, g.1.as_str(), g.2.len()), (w.0, w.1, w.2.len()), "{g:?}");
            assert!(g.2.iter().zip(w.2).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1)), "{g:?} is not {w:?}");
        }
    }
    fn set_r(d: &mut Doc, id: u64, r: f64) {
        let mut e = d.get(id).cloned().expect("a circle");
        if let Geo::Circle(c) = &mut e.geo {
            c.r = r;
        }
        d.change("resize", |d| d.update(id, e)).expect("resized");
    }
    fn set_c(d: &mut Doc, id: u64, cx: f64, cy: f64) {
        let mut e = d.get(id).cloned().expect("a circle");
        if let Geo::Circle(c) = &mut e.geo {
            (c.cx, c.cy) = (cx, cy);
        }
        d.change("move", |d| d.update(id, e)).expect("moved");
    }

    /// A drawing as a file brings it: two keyed circles and notes that name them, some with records that do not
    /// read. The reference's run of the same file (keys on objects kept by the file) gives every value here.
    fn carried() -> Doc {
        let ml = |id: u64, xd: Value| json!({ "id": id, "type": "mleader", "layer": "0", "pts": [{ "x": 0, "y": 0 }, { "x": 5, "y": 5 }], "dir": 1, "s": "old", "h": 2.5, "xd": xd });
        let hn = |key: &str, kind: &str, depth: &str, name: &str, pitch: &str, count: f64, ang: &str, set: &str| json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, key], [1000, kind], [1000, depth], [1000, name], [1000, pitch], [1070, count], [1000, ang], [1000, set]] });
        let hn2 = |k1: &str, k2: &str, kind: &str, cdepth: &str, count: u32, set: &str| json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, k1], [1000, k2], [1000, kind], [1000, "0"], [1000, cdepth], [1070, count], [1000, "0"], [1000, set]] });
        let mut c1 = circ(1, 10.0, 10.0, 3.25, "0");
        let mut c2 = circ(2, 10.0, 10.0, 5.5, "0");
        c1["key"] = json!("kc");
        c2["key"] = json!("ko");
        doc(json!([
            c1,
            c2,
            ml(3, hn("kc", "h", "0", "", "0", 4.0, "0", SET)),
            ml(4, hn("kc", "t", "8", "M6", "1", 1.0, "1.5707963267948966", SET)),
            ml(5, hn("nokey", "h", "0", "", "0", 1.0, "0", SET)),
            ml(6, hn("bad key", "h", "0", "", "0", 1.0, "0", SET)),
            ml(7, json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "kc"]] })),
            ml(8, hn("kc", "h", "NaN", "", "-1", 1e9, "Infinity", "{bad")),
            ml(9, hn2("kc", "ko", "b", "6.5", 2, "{\"h\":{\"up\":false}}")),
            ml(10, hn2("ko", "kc", "s", "90", 1, SET)),
            ml(11, hn2("kc", "k?", "s", "90", 1, SET)),
            { "id": 12, "type": "mleader", "layer": "0", "pts": [{ "x": 1, "y": 1 }], "dir": 1, "s": "old", "h": 2.5,
              "xd": hn("kc", "h", "2", "", "0", 1.0, "3.141592653589793", SET) },
            { "id": 13, "type": "text", "layer": "0", "x": 1, "y": 2, "h": 2.5, "s": "old", "xd": hn("kc", "h", "0", "", "0", 2.0, "0", SET) },
            ml(14, json!({ "CADCRAFT_HOLENOTE": "x", "CADCRAFT_HOLENOTE2": 5 })),
            ml(15, json!({ "CADCRAFT_HOLENOTE": [], "CADCRAFT_HOLENOTE2": [[1000, "HN2"]] })),
            // records the reference throws on (they were not in its run): a null row, settings that are null
            ml(16, json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "kc"], null, null, null, null, null, null, null] })),
            ml(17, hn("kc", "h", "0", "", "0", 1.0, "0", "null")),
            ml(18, json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, "kc"], [1000, "ko"], null, null, null, null, null, null] }))
        ]))
    }

    const OLD: &[(f64, f64)] = &[(0.0, 0.0), (5.0, 5.0)];

    #[test]
    fn notes_a_file_carries_follow_their_circle_and_bad_records_are_left_alone() {
        install();
        let mut d = carried();
        let depth = d.undo_stack.len();
        set_r(&mut d, 1, 4.0);
        // the leader's start goes to the circle (the outer one for a counterbore), every point moving with it; a
        // leader of one point and a text get the words only
        same(
            &say(&d),
            &[
                (3, "4X Ø8 THRU", &[(14.0, 10.0), (19.0, 15.0)]),
                (4, "M6 ↧8", &[(10.0, 14.0), (15.0, 19.0)]),
                (5, "old", OLD),
                (6, "old", OLD),
                (7, "old", OLD),
                (8, "Ø8 THRU", &[(14.0, 10.0), (19.0, 15.0)]),
                (9, "2x Ø8 THRU ⌴ Ø11 ↧6.5", &[(15.5, 10.0), (20.5, 15.0)]),
                (10, "old", OLD),
                (11, "old", OLD),
                (12, "Ø8 ↧2", &[(1.0, 1.0)]),
                (13, "2X Ø8 THRU", &[]),
                (14, "old", OLD),
                (15, "old", OLD),
                (16, "old", OLD),
                (17, "old", OLD),
                (18, "old", OLD),
            ],
        );
        assert_eq!(d.undo_stack.len(), depth + 1, "the notes changed in the circle's own step");
        d.undo();
        assert!(say(&d).iter().all(|(_, s, _)| s == "old"), "undo takes the circle and the notes back");
        assert_eq!(d.get(1).and_then(cir_of).map(|c| c.r), Some(3.25));
        // Update writes the six notes that read, with the page's wording, and puts that wording in their records
        assert_eq!(update_notes(&mut d, true), Ok(6));
        same(
            &say(&d),
            &[
                (3, "4X Ø6.5 THRU", &[(13.25, 10.0), (18.25, 15.0)]),
                (4, "M6 ↧8", &[(10.0, 13.25), (15.0, 18.25)]),
                (5, "old", OLD),
                (6, "old", OLD),
                (7, "old", OLD),
                (8, "Ø6.5 THRU", &[(13.25, 10.0), (18.25, 15.0)]),
                (9, "2X Ø6.5 THRU ⌴ Ø11 ↧6.5", &[(15.5, 10.0), (20.5, 15.0)]),
                (10, "old", OLD),
                (11, "old", OLD),
                (12, "Ø6.5 ↧2", &[(1.0, 1.0)]),
                (13, "2X Ø6.5 THRU", &[]),
                (14, "old", OLD),
                (15, "old", OLD),
                (16, "old", OLD),
                (17, "old", OLD),
                (18, "old", OLD),
            ],
        );
        let xd = |d: &Doc, id: u64| d.get(id).and_then(|e| e.extra.get("xd").cloned());
        assert_eq!(
            xd(&d, 8),
            Some(
                json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "kc"], [1000, "h"], [1000, "0"], [1000, ""], [1000, "0"], [1070, 1], [1000, "0"], [1000, SET]] })
            ),
            "the record is written again from what was read"
        );
        assert_eq!(
            xd(&d, 9),
            Some(
                json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, "kc"], [1000, "ko"], [1000, "b"], [1000, "0"], [1000, "6.5"], [1070, 2], [1000, "0"],
                [1000, "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"sym\",\"thru\":\"THRU\",\"up\":true}}"]] })
            )
        );
        assert_eq!(d.undo_stack.len(), depth + 1, "Update is one step");
        // a second Update writes the same six again (the reference counts every note it reads)
        assert_eq!(update_notes(&mut d, true), Ok(6));
        // the wording the notes were written with is used when the circle changes, the page's on Update
        d.meta.insert(MECH_KEY.into(), json!({ "hole": { "sym": "words", "ord": "dpc", "up": false } }));
        set_c(&mut d, 1, 20.0, 15.0);
        let moved = say(&d);
        assert_eq!(moved[0].1, "4X Ø6.5 THRU");
        assert!(
            near(moved[0].2[0].0, 23.25) && near(moved[0].2[0].1, 15.0) && near(moved[0].2[1].0, 28.25) && near(moved[0].2[1].1, 20.0),
            "{moved:?}"
        );
        // the counterbore's two circles no longer share a centre: the note still reads both and starts on the outer
        assert_eq!(moved[6].1, "2X Ø6.5 THRU ⌴ Ø11 ↧6.5");
        assert_eq!(update_notes(&mut d, true), Ok(6));
        assert_eq!(say(&d)[0].1, "DIA 6.5 THRU 4x");
        assert_eq!(update_notes(&mut d, false), Ok(0), "nothing to write with the notes' own wording");
        // a change that touches no keyed circle, and one that erases the circle, leave the notes as they are
        let before = say(&d);
        d.change("other", |d| {
            d.add(Entity::from_value(&json!({ "type": "circle", "layer": "0", "cx": 50, "cy": 50, "r": 1 }))).map(|_| ())
        })
        .expect("added");
        d.change("gone", |d| d.remove(1)).expect("erased");
        assert_eq!(say(&d), before);
        assert_eq!(update_notes(&mut d, true), Ok(0), "no circle, no note to write");
    }

    #[test]
    fn a_settings_text_longer_than_the_cap_reads_as_no_settings() {
        // FP142.15: a file can carry megabytes in the settings row, parsed at every followed edit. Over the cap the
        // text is not parsed: the note reads with the default wording (as a text that does not parse does).
        let long = format!("{{\"h\":{{\"up\":false}},\"x\":[{}0]}}", "0,".repeat(SETTINGS_TEXT_MAX));
        assert!(long.len() > SETTINGS_TEXT_MAX && serde_json::from_str::<Value>(&long).is_ok());
        assert_eq!(settings_of_record(&long), Ok(None));
        let short = "{\"h\":{\"up\":false}}";
        assert_eq!(settings_of_record(short), Ok(Some(json!({ "h": { "up": false } }))));
        let ml = |set: &str| {
            let d = doc(
                json!([{ "id": 1, "type": "mleader", "layer": "0", "pts": [{ "x": 0, "y": 0 }, { "x": 5, "y": 5 }], "dir": 1, "s": "old", "h": 2.5,
                "xd": { "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "kc"], [1000, "h"], [1000, "0"], [1000, ""], [1000, "0"], [1070, 1], [1000, "0"], [1000, set]] } }]),
            );
            read_note_xd(d.get(1).expect("a note")).expect("a record")
        };
        assert!(!ml(short).hole.up, "the settings of a short text are read");
        assert_eq!(ml(&long).hole, Hole::default(), "a text over the cap is the defaults");
    }

    #[test]
    fn a_pass_reads_only_the_notes_that_name_a_changed_circle() {
        // FP142.15: the pass after an edit is about the notes that name a touched circle, and no others
        let d = carried();
        let none: BTreeSet<&str> = ["other"].into_iter().collect();
        assert!(watched_keys(&d, Some(&none)).is_empty(), "no note names it: the pass reads nothing more");
        let outer: BTreeSet<&str> = ["ko"].into_iter().collect();
        let both: BTreeSet<String> = ["kc".to_string(), "ko".to_string()].into_iter().collect();
        assert_eq!(watched_keys(&d, Some(&outer)), both, "the counterbore notes name the outer circle");
        let all = watched_keys(&d, None);
        assert!(all.contains("kc") && all.contains("ko") && all.contains("nokey"), "{all:?}");
        // a change of the outer circle alone writes the counterbore note (9) and leaves the hole notes as they were
        install();
        let mut d = carried();
        set_r(&mut d, 2, 6.0);
        let said = say(&d);
        let words = |id: u64| said.iter().find(|s| s.0 == id).map(|s| s.1.clone()).unwrap_or_default();
        assert_eq!(words(9), "2x Ø6.5 THRU ⌴ Ø12 ↧6.5");
        assert!([3, 4, 5, 8, 12, 13].into_iter().all(|id| words(id) == "old"), "{said:?}");
    }

    #[test]
    fn a_note_on_a_layout_tab_is_written_in_the_model() {
        // not the reference's behaviour (see the module's note): its Update counts the model's notes from a layout
        // tab and changes none
        install();
        let mut d = carried();
        let layout = d.new_space();
        d.set_space_id(layout);
        assert_eq!(update_notes(&mut d, true), Ok(6));
        d.set_space_id(MODEL);
        assert_eq!(say(&d)[0].1, "4X Ø6.5 THRU");
        d.undo();
        assert_eq!(say(&d)[0].1, "old");
    }
}
