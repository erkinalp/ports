//! chamfernote.js (CadCraft 0.14.0, MW.336; the settings as 0.14.2 keeps them): chamfer notes — the note of a chamfer, such as `2 x 45°`, `2 x 2`, `C2`,
//! or its length and angle, worked out from the chamfer line and the two lines it joins. Ported function for function;
//! CHAMFERNOTE (`cc-engine/src/cmd/chamfernote.rs`) places the note.
//!
//! ```text
//! Mech, clean_mech(v)                  the drawing's note settings { fmt, mult, place } (untrusted input is cleaned);
//!                                      since 0.14.2 also the hole note, thread note and centre mark groups
//!                                      (crate::holenote), for the drawing or for each dimension style
//! segments_of(e)                       the straight pieces of a line or polyline
//! chamfer_at(doc, id, at, piece)       → Chamfer { a, b, v, d1, d2, len, angle, lead, … } | ChamferErr
//! chamfer_text(m, st, num)             the note's text for the measured chamfer under the settings
//! note_xd(…) / read_note_xd(e)         what a note keeps about its chamfer (extended data)
//! ```
//!
//! Also here, from `chamfernote-cmd.js`, because the drawing's change pass needs them below the command layer: the
//! length writer, the settings of a drawing (`doc.meta.mech`), a new object key, and [`follow`] — the pass that
//! rewrites a note when its chamfer or one of its sides changes, in the same undo step ([`install`]).
//!
//! **Object keys.** A note names its chamfer and the two sides by their object keys (`e.key`, file-keys.js). The
//! reference gives every object a key when its "keys on objects" setting is on, and when it is off CHAMFERNOTE gives
//! one to the three objects that lack it. This port has no keys on every object, so it always takes that second path:
//! the three objects get a key when the note is placed. Two things follow, and both are what the reference does with
//! the setting off: a copy of a keyed object carries the same key (the last such object in the drawing is the one a
//! note follows), and the key is the port's to keep in a file (no reader or writer of this port carries it yet).
//! The reference draws a new key from random numbers; the port counts ([`new_key`]), as `dimassoc::new_token` does, so
//! a command stays repeatable.
//!
//! What a file carries is hostile input: a key is 1 to 40 characters of `[A-Za-z0-9._-]`, a piece number a whole
//! number from 0, a count 2 to 999; anything else reads as "no note".

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use cc_cad::entity::{Entity, Geo};
use cc_cad::{Doc, DocError, js};
use cc_geom::P2;
use serde_json::{Map, Value};

use crate::holenote::{Cm, Hole, Thread, clean_cm, clean_hole, clean_thread};
use crate::jsmath::JsMath;

/// The note's formats (`FORMATS`): leg × angle, leg × leg, C and the leg, length / angle.
pub const FORMATS: [&str; 4] = ["multx", "multxy", "c", "lenang"];
/// The multiplier signs (`MULTS`): the letter x and the multiplication sign.
pub const MULTS: [&str; 2] = ["x", "×"];
/// Where a note goes (`PLACES`).
pub const PLACES: [&str; 2] = ["leader", "along"];
/// The application name a note's record is kept under (`APP`).
pub const APP: &str = "CADCRAFT_CHAMFERNOTE";
/// Where the drawing keeps its note settings (`doc.meta.mech`).
pub const MECH_KEY: &str = "mech";

const D2R: f64 = core::f64::consts::PI / 180.0;

/// The hole note, thread note and centre mark groups one dimension style keeps of its own (0.14.2, MW.609), each
/// only when set.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StyleGroups {
    pub hole: Option<Hole>,
    pub thread: Option<Thread>,
    pub cm: Option<Cm>,
}

/// The note settings: `dec` (decimals of the note, 0 to 8, when it is not the dimensions' own) and `count` (ask how
/// many identical features and write `4x` in front) are kept only when set. So are, since 0.14.2 (MW.609), the hole
/// note, thread note and centre mark groups, `scope` when it is `style` (each dimension style keeps the three groups
/// of its own) and then `styles`: a build without them drops these and keeps the rest.
#[derive(Clone, Debug, PartialEq)]
pub struct Mech {
    pub fmt: &'static str,
    pub mult: &'static str,
    pub place: &'static str,
    pub dec: Option<u8>,
    pub count: bool,
    pub hole: Option<Hole>,
    pub thread: Option<Thread>,
    pub cm: Option<Cm>,
    /// `drawing` or `style` (crate::holenote::SCOPES)
    pub scope: &'static str,
    /// the groups each dimension style keeps, by style name, in the order the reference lists them
    pub styles: Vec<(String, StyleGroups)>,
}

impl Default for Mech {
    /// `MECH_DEFAULTS`
    fn default() -> Self {
        Mech {
            fmt: "multx",
            mult: "x",
            place: "leader",
            dec: None,
            count: false,
            hole: None,
            thread: None,
            cm: None,
            scope: "drawing",
            styles: Vec::new(),
        }
    }
}

fn one_of(list: &[&'static str], v: Option<&Value>) -> Option<&'static str> {
    let s = v?.as_str()?;
    list.iter().copied().find(|k| *k == s)
}

/// `grp(v)`: a group is kept when it is an object (a list counts, as it does in the reference, and cleans to the
/// defaults).
fn group(v: Option<&Value>) -> Option<&Value> {
    v.filter(|v| v.is_object() || v.is_array())
}

/// The three groups an object carries, each only when set.
fn style_groups(v: &Value) -> StyleGroups {
    StyleGroups {
        hole: group(v.get("hole")).map(|g| clean_hole(Some(g))),
        thread: group(v.get("thread")).map(|g| clean_thread(Some(g))),
        cm: group(v.get("cm")).map(|g| clean_cm(Some(g))),
    }
}

/// The number a key is when the reference's objects list it first: a whole number below 2^32 − 1 written without a
/// sign or leading zeros. Such keys come first, in ascending order; the others follow in the order they were written.
fn index_key(k: &str) -> Option<u32> {
    if k.is_empty() || (k.len() > 1 && k.starts_with('0')) || !k.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    k.parse::<u32>().ok().filter(|n| *n != u32::MAX)
}

/// The groups each dimension style keeps (`cleanMech`'s `styles`): a style name is 1 to 255 characters, and a style
/// whose value is no object is dropped.
fn clean_styles(v: Option<&Value>) -> Vec<(String, StyleGroups)> {
    let entries: Vec<(String, &Value)> = match v {
        Some(Value::Object(o)) => o.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Some(Value::Array(a)) => a.iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
        _ => Vec::new(),
    };
    let mut out: Vec<(String, StyleGroups)> = Vec::new();
    for (k, v) in entries {
        // `by['__proto__'] = …` names no style in the reference
        if k.is_empty() || k.encode_utf16().count() > 255 || k == "__proto__" || group(Some(v)).is_none() {
            continue;
        }
        out.push((k, style_groups(v)));
    }
    // the order `Object.entries` lists them in
    out.sort_by_key(|(k, _)| index_key(k).map_or((1u8, 0u32), |n| (0u8, n)));
    out
}

/// The settings from untrusted input (`cleanMech`).
pub fn clean_mech(v: Option<&Value>) -> Mech {
    let d = Mech::default();
    let Some(o) = v.and_then(Value::as_object) else { return d };
    let dec = o.get("dec").and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && (0.0..=8.0).contains(n));
    let by_style = o.get("scope").and_then(Value::as_str) == Some("style");
    Mech {
        fmt: one_of(&FORMATS, o.get("fmt")).unwrap_or(d.fmt),
        mult: one_of(&MULTS, o.get("mult")).unwrap_or(d.mult),
        place: one_of(&PLACES, o.get("place")).unwrap_or(d.place),
        dec: dec.and_then(|n| (0u8..=8).find(|k| f64::from(*k) == n)),
        count: o.get("count") == Some(&Value::Bool(true)),
        hole: group(o.get("hole")).map(|g| clean_hole(Some(g))),
        thread: group(o.get("thread")).map(|g| clean_thread(Some(g))),
        cm: group(o.get("cm")).map(|g| clean_cm(Some(g))),
        scope: if by_style { "style" } else { d.scope },
        styles: if by_style { clean_styles(o.get("styles")) } else { Vec::new() },
    }
}

/// The groups that are set, written into `m` in the reference's order.
fn put_groups(m: &mut Map<String, Value>, hole: Option<&Hole>, thread: Option<&Thread>, cm: Option<&Cm>) {
    if let Some(h) = hole {
        m.insert("hole".into(), h.to_value());
    }
    if let Some(t) = thread {
        m.insert("thread".into(), t.to_value());
    }
    if let Some(c) = cm {
        m.insert("cm".into(), c.to_value());
    }
}

impl Mech {
    /// The settings as the reference's plain object.
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("fmt".into(), Value::String(self.fmt.into()));
        m.insert("mult".into(), Value::String(self.mult.into()));
        m.insert("place".into(), Value::String(self.place.into()));
        if let Some(d) = self.dec {
            m.insert("dec".into(), Value::from(d));
        }
        if self.count {
            m.insert("count".into(), Value::Bool(true));
        }
        put_groups(&mut m, self.hole.as_ref(), self.thread.as_ref(), self.cm.as_ref());
        if self.scope == "style" {
            m.insert("scope".into(), Value::String("style".into()));
            let mut by = Map::new();
            for (k, g) in &self.styles {
                let mut o = Map::new();
                put_groups(&mut o, g.hole.as_ref(), g.thread.as_ref(), g.cm.as_ref());
                by.insert(k.clone(), Value::Object(o));
            }
            if !by.is_empty() {
                m.insert("styles".into(), Value::Object(by));
            }
        }
        Value::Object(m)
    }
}

/// The drawing's note settings (`settingsOf`).
pub fn settings_of(doc: &Doc) -> Mech {
    clean_mech(doc.meta.get(MECH_KEY))
}

/// The count written before a note: 4 → `4x ` (or `4 × ` with the multiplication sign); 1 or less, or more than 999 →
/// nothing (`countPrefix`).
pub fn count_prefix(n: u32, mult: &str) -> String {
    if n > 1 && n <= 999 { format!("{n}{}", if mult == "×" { " × " } else { "x " }) } else { String::new() }
}

/// One straight piece: its ends and its place in a polyline (0 for a line).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg {
    pub a: P2,
    pub b: P2,
    pub i: usize,
}

/// The straight pieces of a line or a polyline (arcs are left out): `segmentsOf`.
pub fn segments_of(e: &Entity) -> Vec<Seg> {
    match &e.geo {
        Geo::Line(l) => vec![Seg { a: P2::new(l.x1, l.y1), b: P2::new(l.x2, l.y2), i: 0 }],
        Geo::Poly(p) if p.pts.len() > 1 => {
            let n = p.pts.len();
            let last = if p.is_closed() { n } else { n - 1 };
            let mut out = Vec::new();
            for i in 0..last {
                let (Some(a), Some(b)) = (p.pts.get(i), p.pts.get((i + 1) % n)) else { continue };
                if a.bulge() == 0.0 {
                    out.push(Seg { a: a.p(), b: b.p(), i });
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

fn dseg(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 != 0.0 { js::max(0.0, js::min(1.0, ((p.x - a.x) * dx + (p.y - a.y) * dy) / l2)) } else { 0.0 };
    js::hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy))
}

/// Why a chamfer could not be measured (the words are `chamfer.err.<code>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChamferErr {
    NotLine,
    NoSides,
    Parallel,
    NoCorner,
}

impl ChamferErr {
    pub fn code(self) -> &'static str {
        match self {
            ChamferErr::NotLine => "notline",
            ChamferErr::NoSides => "nosides",
            ChamferErr::Parallel => "parallel",
            ChamferErr::NoCorner => "nocorner",
        }
    }
}

/// A measured chamfer: its ends `a` and `b`, the corner `v` it cut off, the legs `d1` (from `v` to `a`) and `d2`
/// (to `b`), its length, the angle (degrees) between it and the side with the longer leg, and the longer leg.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chamfer {
    pub a: P2,
    pub b: P2,
    pub v: P2,
    pub d1: f64,
    pub d2: f64,
    pub len: f64,
    pub angle: f64,
    pub lead: f64,
    /// the chamfer's object and the piece's place in a polyline (`ref`)
    pub id: u64,
    pub piece: usize,
    /// the objects the two sides belong to (`sides`)
    pub sides: [Option<u64>; 2],
}

/// Measure the chamfer at piece `id` (the line, or the polyline piece numbered `piece`, else the one nearest `at`):
/// the two pieces that touch its ends give the sides; the sides, extended, meet at the corner the chamfer cut off
/// (`chamferAt`). Objects are read from the open space, as the reference reads them.
pub fn chamfer_at(doc: &Doc, id: u64, at: Option<P2>, piece: Option<usize>) -> Result<Chamfer, ChamferErr> {
    let e = doc.get(id).ok_or(ChamferErr::NotLine)?;
    let segs = segments_of(e);
    let mut s = *segs.first().ok_or(ChamferErr::NotLine)?;
    let poly = match &e.geo {
        Geo::Poly(p) => Some(p),
        _ => None,
    };
    if poly.is_some() {
        if let Some(k) = piece {
            s = *segs.iter().find(|x| x.i == k).ok_or(ChamferErr::NotLine)?;
        } else if let Some(at) = at {
            for x in &segs {
                if dseg(at, x.a, x.b) < dseg(at, s.a, s.b) {
                    s = *x;
                }
            }
        }
    }
    let (a, b) = (s.a, s.b);
    let scale = [a.x.abs(), a.y.abs(), b.x.abs(), b.y.abs()].into_iter().fold(1.0, js::max);
    let tol = 1e-7 * scale;
    if js::hypot(b.x - a.x, b.y - a.y) <= tol {
        return Err(ChamferErr::NotLine);
    }
    let near = |p: P2, q: P2| js::hypot(p.x - q.x, p.y - q.y) <= tol;
    // the piece that continues from `end` (not the chamfer itself): its far point and the object it belongs to
    let far = |end: P2, is_a: bool| -> Option<(P2, Option<u64>)> {
        let mut cand: Vec<(P2, Option<u64>)> = Vec::new();
        if let Some(p) = poly {
            let n = p.pts.len();
            let i = s.i;
            if n > 0 {
                let prev = p.pts.get((i + n - 1) % n);
                let next = p.pts.get((i + 2) % n);
                let pj = p.pts.get((i + 1) % n);
                if is_a
                    && (p.is_closed() || i > 0)
                    && let Some(q) = prev.filter(|q| q.bulge() == 0.0)
                {
                    cand.push((q.p(), e.id));
                }
                if !is_a
                    && (p.is_closed() || i + 1 < n - 1)
                    && pj.is_some_and(|q| q.bulge() == 0.0)
                    && let Some(q) = next
                {
                    cand.push((q.p(), e.id));
                }
            }
        }
        for o in doc.entities() {
            if o.id == e.id {
                continue;
            }
            for g in segments_of(o) {
                if near(g.a, end) {
                    cand.push((g.b, o.id));
                } else if near(g.b, end) {
                    cand.push((g.a, o.id));
                }
            }
            // a chamfer between a line and an arc: the arc's side is its tangent at the shared end, going into the arc
            if let Geo::Arc(arc) = &o.geo
                && arc.r > 0.0
            {
                let c0 = P2::new(arc.cx + arc.r * arc.a0.jcos(), arc.cy + arc.r * arc.a0.jsin());
                let c1 = P2::new(arc.cx + arc.r * arc.a1.jcos(), arc.cy + arc.r * arc.a1.jsin());
                if near(c0, end) {
                    cand.push((P2::new(end.x - arc.a0.jsin(), end.y + arc.a0.jcos()), o.id));
                } else if near(c1, end) {
                    cand.push((P2::new(end.x + arc.a1.jsin(), end.y - arc.a1.jcos()), o.id));
                }
            }
        }
        cand.into_iter().find(|(p, _)| !near(*p, end))
    };
    let (Some((f1, o1)), Some((f2, o2))) = (far(a, true), far(b, false)) else { return Err(ChamferErr::NoSides) };
    let unit = |p: P2, q: P2| {
        let l = js::hypot(q.x - p.x, q.y - p.y);
        P2::new((q.x - p.x) / l, (q.y - p.y) / l)
    };
    // along each side, toward the corner
    let (w1, w2) = (unit(f1, a), unit(f2, b));
    let den = w1.x * w2.y - w1.y * w2.x;
    if den.abs() < 1e-9 {
        return Err(ChamferErr::Parallel);
    }
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let d1 = (dx * w2.y - dy * w2.x) / den;
    let d2 = (dx * w1.y - dy * w1.x) / den; // B + d2 w2 = A + d1 w1  ->  A - B = d2 w2 - d1 w1
    let v = P2::new(a.x + d1 * w1.x, a.y + d1 * w1.y);
    let v2 = P2::new(b.x + d2 * w2.x, b.y + d2 * w2.y);
    if !(d1 > tol) || !(d2 > tol) || js::hypot(v.x - v2.x, v.y - v2.y) > 1e-6 * scale {
        return Err(ChamferErr::NoCorner);
    }
    let len = js::hypot(dx, dy);
    let (p, q) = if d1 >= d2 { (a, b) } else { (b, a) };
    let (pq, pv) = (P2::new(q.x - p.x, q.y - p.y), P2::new(v.x - p.x, v.y - p.y));
    let cos = (pq.x * pv.x + pq.y * pv.y) / (js::hypot(pq.x, pq.y) * js::hypot(pv.x, pv.y));
    let angle = js::max(-1.0, js::min(1.0, cos)).jacos() / D2R;
    Ok(Chamfer { a, b, v, d1, d2, len, angle, lead: js::max(d1, d2), id, piece: s.i, sides: [o1, o2] })
}

/// How the reference writes an angle: at most 2 decimals.
pub fn angle_text(a: f64) -> String {
    js::num_to_string(js::round(a * 100.0) / 100.0)
}

/// The note's text and whether "C" had to be written as legs (`chamferText`). `num` writes a length; angles come with
/// at most 2 decimals.
pub fn chamfer_text(m: &Chamfer, st: &Mech, num: &dyn Fn(f64) -> String) -> (String, bool) {
    let x = format!(" {} ", st.mult);
    let equal = (m.d1 - m.d2).abs() <= 1e-6 * js::max(js::max(1.0, m.d1), m.d2);
    let legs = || format!("{}{x}{}", num(js::max(m.d1, m.d2)), num(js::min(m.d1, m.d2)));
    match st.fmt {
        "multxy" => (legs(), false),
        "c" => {
            if equal {
                (format!("C{}", num(m.d1)), false)
            } else {
                (legs(), true)
            }
        }
        "lenang" => (format!("{} / {}°", num(m.len), angle_text(m.angle)), false),
        _ => (format!("{}{x}{}°", num(m.lead), angle_text(m.angle)), false),
    }
}

/// Writes a length the way the drawing's dimension settings count decimals, without trailing zeros (`lengthWriter`):
/// the settings' own decimals when they are set, else the dimensions' (`doc.current.dim.dec`, 0 to 8), else 2.
pub fn length_writer(doc: &Doc, st: Option<&Mech>) -> impl Fn(f64) -> String + use<> {
    let own = st.and_then(|s| s.dec).map(i32::from);
    let dims = doc.current.dim.get("dec").and_then(Value::as_f64).filter(|d| d.fract() == 0.0).map(|d| js::max(0.0, js::min(8.0, d)));
    let dec = own.or_else(|| dims.and_then(|d| (0i32..=8).find(|k| f64::from(*k) == d))).unwrap_or(2);
    let p = 10f64.powi(dec);
    move |v: f64| js::num_to_string(js::round(v * p) / p)
}

/// Is this an object key (`validKey`, file-keys.js): 1 to 40 characters of `[A-Za-z0-9._-]`?
pub fn valid_key(k: &str) -> bool {
    (1..=40).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// An object's key, when it has a valid one.
pub fn key_of(e: &Entity) -> Option<&str> {
    e.extra.get("key").and_then(Value::as_str).filter(|k| valid_key(k))
}

static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

/// The `n`-th key the port counts out: `n` and ten base-36 characters.
fn key_number(mut n: u64) -> String {
    const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut digits = [b'0'; 10];
    for d in digits.iter_mut().rev() {
        *d = usize::try_from(n % 36).ok().and_then(|i| ALPHABET.get(i)).copied().unwrap_or(b'0');
        n /= 36;
    }
    format!("n{}", String::from_utf8_lossy(&digits))
}

/// Every key the drawing has in use: the keys its objects have, and every key-shaped text in the objects' extended
/// data, which is where a note keeps the keys of the objects it follows. A note can outlive the key it names: the
/// DXF and DWG files this port writes keep a note's record and not its object's key, and an object can be erased
/// while its note stays. A new key equal to such a name would make that note follow the wrong object.
fn keys_in_use(doc: &Doc) -> BTreeSet<&str> {
    let mut used = BTreeSet::new();
    for e in doc.every_entity() {
        if let Some(k) = key_of(e) {
            used.insert(k);
        }
        let Some(xd) = e.extra.get("xd").and_then(Value::as_object) else { continue };
        for rows in xd.values().filter_map(Value::as_array) {
            let texts = rows.iter().filter_map(|r| r.as_array().and_then(|r| r.get(1)).and_then(Value::as_str));
            used.extend(texts.filter(|t| valid_key(t)));
        }
    }
    used
}

/// [`new_key`], counting on `next`.
fn new_key_counting(doc: &Doc, next: &AtomicU64) -> String {
    let used = keys_in_use(doc);
    loop {
        let key = key_number(next.fetch_add(1, Ordering::Relaxed));
        if !used.contains(key.as_str()) {
            return key;
        }
    }
}

/// A key the drawing does not use (`newKey`, file-keys.js): `n` and ten base-36 characters, which no object has and
/// no note names. The reference draws them from random numbers; the port counts (see the module's note), from 1 in
/// each run, so a key of an earlier run comes up again and must be stepped over.
pub fn new_key(doc: &Doc) -> String {
    new_key_counting(doc, &NEXT_KEY)
}

/// The extended data a note keeps: the chamfer's object key (and the piece in a polyline), the settings it was written
/// with, the two sides' keys and, above 1, the count (`noteXd`). The value of the note's `xd`.
pub fn note_xd(key: &str, piece: usize, st: &Mech, k1: &str, k2: &str, n: u32) -> Value {
    let s = |v: &str| Value::Array(vec![Value::from(1000), Value::String(v.into())]);
    // `i | 0`: a piece number past 32 bits wraps in the reference; a polyline has no such piece, so it is cut instead
    let piece = i32::try_from(piece).unwrap_or(i32::MAX);
    let mut rows = vec![
        s("CN1"),
        s(key),
        Value::Array(vec![Value::from(1070), Value::from(piece)]),
        s(st.fmt),
        s(if st.mult == "×" { "u" } else { "x" }),
        s(k1),
        s(k2),
    ];
    if n > 1 {
        rows.push(Value::Array(vec![Value::from(1070), Value::from(n)]));
    }
    let mut m = Map::new();
    m.insert(APP.into(), Value::Array(rows));
    Value::Object(m)
}

/// What a note keeps about its chamfer.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// the chamfer's key
    pub key: String,
    /// the piece's place in a polyline
    pub piece: usize,
    /// how many alike (1 = no count)
    pub n: u32,
    /// the format and multiplier sign it was written with
    pub st: Mech,
    /// the chamfer's key and the sides' keys, the ones that are valid
    pub keys: Vec<String>,
}

/// The record of a note, or None when the object has none that reads (`readNoteXd`).
pub fn read_note_xd(e: &Entity) -> Option<Note> {
    let x = e.extra.get("xd")?.get(APP)?.as_array()?;
    if x.len() < 5 {
        return None;
    }
    // the reference indexes each of the first five rows: one that is null stops it
    if x.iter().take(5).any(Value::is_null) {
        return None;
    }
    let item = |i: usize| x.get(i).and_then(Value::as_array).and_then(|r| r.get(1));
    if item(0).and_then(Value::as_str) != Some("CN1") {
        return None;
    }
    // `String(x[1][1] ?? '')`
    let key = match item(1) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => js::to_js_string(v),
    };
    // `Number(x[2][1])`: a whole number from 0
    let i = item(2).map_or(f64::NAN, js::to_number);
    if !valid_key(&key) || !(i.fract() == 0.0 && i >= 0.0 && i.is_finite()) {
        return None;
    }
    // a polyline has no piece past 2^32: such a record names nothing
    if i > 4_294_967_295.0 {
        return None;
    }
    let piece = i as usize;
    let side = |i: usize| item(i).and_then(Value::as_str).filter(|k| valid_key(k)).map(str::to_string);
    let n = item(7)
        .map(js::to_number)
        .filter(|n| n.fract() == 0.0 && *n > 1.0 && *n <= 999.0)
        .and_then(|n| (2u32..=999).find(|k| f64::from(*k) == n))
        .unwrap_or(1);
    let fmt = one_of(&FORMATS, item(3)).unwrap_or("multx");
    let mult = if item(4).and_then(Value::as_str) == Some("u") { "×" } else { "x" };
    let mut keys = vec![key.clone()];
    keys.extend(side(5));
    keys.extend(side(6));
    Some(Note { key, piece, n, st: Mech { fmt, mult, ..Mech::default() }, keys })
}

/// The words of a note (a text's or a multileader's `s`).
pub fn note_text(e: &Entity) -> Option<&str> {
    match &e.geo {
        Geo::Text(t) => Some(t.s.as_str()),
        Geo::Mleader(m) => m.s.as_deref(),
        _ => None,
    }
}

/// The note with other words.
fn with_text(e: &Entity, s: String) -> Entity {
    let mut o = e.clone();
    match &mut o.geo {
        Geo::Text(t) => t.s = s,
        Geo::Mleader(m) => m.s = Some(s),
        _ => {}
    }
    o
}

/// The note follows its chamfer (`chamfernote-cmd.js`'s edit hook): when a change touched an object whose key a note
/// names, each note that names one is written again from its chamfer, inside the change, so the new words are part of
/// its undo step. `touched` = the keys of the model objects the change touched, as they were before and as they are.
pub fn follow(doc: &mut Doc, touched: &[String]) -> Result<(), DocError> {
    let notes: Vec<(Entity, Note)> = doc
        .model()
        .filter(|e| e.extra.get("xd").is_some_and(|x| x.get(APP).is_some()))
        .filter_map(|e| read_note_xd(e).map(|r| (e.clone(), r)))
        .collect();
    if notes.is_empty() {
        return Ok(());
    }
    // only the notes that name a touched object: the others' chamfers are as they were (the reference writes every
    // note again, to the same words; with many notes that made each edit cost notes × objects)
    let hit: BTreeSet<&str> = touched.iter().map(String::as_str).collect();
    let notes: Vec<(Entity, Note)> = notes.into_iter().filter(|(_, r)| r.keys.iter().any(|k| hit.contains(k.as_str()))).collect();
    if notes.is_empty() {
        return Ok(());
    }
    let watched: BTreeSet<&str> = notes.iter().flat_map(|(_, r)| r.keys.iter().map(String::as_str)).collect();
    // key → the object that has it (the last one, when a copy shares a key)
    let mut by_key: BTreeMap<String, (u64, bool)> = BTreeMap::new();
    for e in doc.model() {
        if let (Some(k), Some(id)) = (e.extra.get("key").and_then(Value::as_str), e.id)
            && watched.contains(k)
        {
            by_key.insert(k.to_string(), (id, matches!(e.geo, Geo::Poly(_))));
        }
    }
    let num = length_writer(doc, Some(&settings_of(doc)));
    for (e, r) in notes {
        let Some((ch, is_poly)) = by_key.get(&r.key).copied() else { continue };
        let Ok(m) = chamfer_at(doc, ch, None, if is_poly { Some(r.piece) } else { None }) else { continue };
        let text = format!("{}{}", count_prefix(r.n, r.st.mult), chamfer_text(&m, &r.st, &num).0);
        if note_text(&e) != Some(text.as_str())
            && let Some(id) = e.id
        {
            doc.update(id, with_text(&e, text))?;
        }
    }
    Ok(())
}

/// Turn the pass on (`Doc.editHooks.add(…)` when `chamfernote-cmd.js` loads): after this, `Doc::change` runs
/// [`follow`] before it records a step that touched a keyed object of the model. The engine installs it once. The
/// drawing keeps one such pass, so what is installed is the one that runs this module's [`follow`] and then the hole
/// notes' ([`crate::holenote::follow_notes`], 0.14.2).
pub fn install() {
    cc_cad::doc::install_key_hook(crate::holenote::follow_notes);
}

#[cfg(test)]
mod tests {
    //! Expected values: the reference's `chamfernote.js` and `chamfernote-cmd.js` (`lengthWriter`) run under Node
    //! (CadCraft 0.14.0) on the same drawings.
    use super::*;
    use serde_json::json;
    use std::f64::consts::PI;

    fn doc(ents: Value) -> Doc {
        let mut d = Doc::new();
        d.load(&json!({ "layers": [{ "name": "0" }], "entities": ents }));
        d
    }
    fn line(id: u64, a: (f64, f64), b: (f64, f64)) -> Value {
        json!({ "id": id, "type": "line", "layer": "0", "x1": a.0, "y1": a.1, "x2": b.0, "y2": b.1 })
    }
    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9
    }
    /// a, b, v, d1, d2, len, angle, lead, id, piece, sides
    type Want = ((f64, f64), (f64, f64), (f64, f64), f64, f64, f64, f64, f64, u64, usize, [u64; 2]);
    fn same(m: &Chamfer, w: Want) {
        let pt = |p: P2, q: (f64, f64)| close(p.x, q.0) && close(p.y, q.1);
        assert!(pt(m.a, w.0) && pt(m.b, w.1) && pt(m.v, w.2), "{m:?}");
        assert!(close(m.d1, w.3) && close(m.d2, w.4) && close(m.len, w.5) && close(m.angle, w.6) && close(m.lead, w.7), "{m:?}");
        assert_eq!((m.id, m.piece, m.sides), (w.8, w.9, [Some(w.10[0]), Some(w.10[1])]));
    }
    fn square() -> Doc {
        doc(json!([line(1, (0.0, 0.0), (8.0, 0.0)), line(2, (8.0, 0.0), (10.0, 2.0)), line(3, (10.0, 2.0), (10.0, 10.0))]))
    }
    fn unequal() -> Doc {
        doc(json!([line(1, (0.0, 0.0), (7.0, 0.0)), line(2, (7.0, 0.0), (10.0, 1.5)), line(3, (10.0, 10.0), (10.0, 1.5))]))
    }
    const EQUAL: Want = ((8.0, 0.0), (10.0, 2.0), (10.0, 0.0), 2.0, 2.0, 2.8284271247461903, 45.00000000000001, 2.0, 2, 0, [1, 3]);

    #[test]
    fn a_chamfer_between_two_lines_is_measured_from_the_corner_it_cut_off() {
        let d = square();
        same(&chamfer_at(&d, 2, None, None).expect("a chamfer"), EQUAL);
        // a side is not a chamfer: nothing continues from its far end
        assert_eq!(chamfer_at(&d, 1, None, None), Err(ChamferErr::NoSides));
        assert_eq!(chamfer_at(&d, 3, None, None), Err(ChamferErr::NoSides));
        assert_eq!(chamfer_at(&d, 99, None, None), Err(ChamferErr::NotLine));
        // unequal legs: the angle is to the side with the longer leg, whichever way the side was drawn
        same(
            &chamfer_at(&unequal(), 2, None, None).expect("a chamfer"),
            ((7.0, 0.0), (10.0, 1.5), (10.0, 0.0), 3.0, 1.5, 3.3541019662496847, 26.56505117707799, 3.0, 2, 0, [1, 3]),
        );
    }

    #[test]
    fn a_polylines_piece_is_taken_by_the_point_or_by_its_number() {
        let plate = json!({ "id": 1, "type": "poly", "layer": "0", "closed": true, "pts": [
            { "x": 0, "y": 0, "b": 0 }, { "x": 35, "y": 0, "b": 0 }, { "x": 40, "y": 5, "b": 0 }, { "x": 40, "y": 20, "b": 0 }, { "x": 0, "y": 20, "b": 0 }] });
        let d = doc(json!([plate]));
        let want: Want = ((35.0, 0.0), (40.0, 5.0), (40.0, 0.0), 5.0, 5.0, 7.0710678118654755, 45.00000000000001, 5.0, 1, 1, [1, 1]);
        same(&chamfer_at(&d, 1, Some(P2::new(38.0, 2.5)), None).expect("by the point"), want);
        same(&chamfer_at(&d, 1, None, Some(1)).expect("by its number"), want);
        assert_eq!(chamfer_at(&d, 1, None, Some(7)), Err(ChamferErr::NotLine));
        // another piece, and no point at all (the first piece): what the reference measures there
        let bottom: Want =
            ((0.0, 0.0), (35.0, 0.0), (0.0, -35.0), 35.0, 49.49747468305833, 35.0, 45.00000000000001, 49.49747468305833, 1, 0, [1, 1]);
        same(&chamfer_at(&d, 1, Some(P2::new(20.0, -1.0)), None).expect("the bottom"), bottom);
        same(&chamfer_at(&d, 1, None, None).expect("the first piece"), bottom);
        // an open polyline whose first piece is the chamfer: one side is its own next piece, the other a separate line
        let open = json!({ "id": 1, "type": "poly", "layer": "0", "closed": false, "pts": [{ "x": 8, "y": 0, "b": 0 }, { "x": 10, "y": 2, "b": 0 }, { "x": 10, "y": 10, "b": 0 }] });
        let d = doc(json!([open, line(2, (8.0, 0.0), (0.0, 0.0))]));
        same(
            &chamfer_at(&d, 1, Some(P2::new(9.0, 1.0)), None).expect("a chamfer"),
            ((8.0, 0.0), (10.0, 2.0), (10.0, 0.0), 2.0, 2.0, 2.8284271247461903, 45.00000000000001, 2.0, 1, 0, [2, 1]),
        );
        assert_eq!(chamfer_at(&d, 1, Some(P2::new(10.0, 6.0)), None), Err(ChamferErr::NoSides), "the last piece has one neighbor");
        // the piece after the chamfer is an arc: no straight side there
        let arc = json!({ "id": 1, "type": "poly", "layer": "0", "closed": false, "pts": [
            { "x": 0, "y": 0, "b": 0 }, { "x": 8, "y": 0, "b": 0 }, { "x": 10, "y": 2, "b": 0.5 }, { "x": 10, "y": 10, "b": 0 }] });
        assert_eq!(chamfer_at(&doc(json!([arc])), 1, Some(P2::new(9.0, 1.0)), None), Err(ChamferErr::NoSides));
    }

    #[test]
    fn what_is_not_a_chamfer_is_refused_with_the_references_code() {
        let parallel = doc(json!([line(1, (0.0, 0.0), (8.0, 0.0)), line(2, (8.0, 0.0), (10.0, 2.0)), line(3, (10.0, 2.0), (20.0, 2.0))]));
        assert_eq!(chamfer_at(&parallel, 2, None, None), Err(ChamferErr::Parallel));
        let apart = doc(json!([line(1, (0.0, 0.0), (8.0, 0.0)), line(2, (8.0, 0.0), (10.0, 2.0)), line(3, (10.0, 2.0), (20.0, 1.0))]));
        assert_eq!(chamfer_at(&apart, 2, None, None), Err(ChamferErr::NoCorner));
        let lone = doc(json!([
            line(1, (0.0, 0.0), (8.0, 0.0)),
            line(2, (8.0, 0.0), (10.0, 2.0)),
            { "id": 3, "type": "circle", "layer": "0", "cx": 0, "cy": 0, "r": 1 },
            line(4, (5.0, 5.0), (5.0, 5.0))
        ]));
        assert_eq!(chamfer_at(&lone, 2, None, None), Err(ChamferErr::NoSides));
        assert_eq!(chamfer_at(&lone, 3, None, None), Err(ChamferErr::NotLine), "a circle");
        assert_eq!(chamfer_at(&lone, 4, None, None), Err(ChamferErr::NotLine), "a line of no length");
        assert_eq!((ChamferErr::NoSides.code(), ChamferErr::NoCorner.code()), ("nosides", "nocorner"));
        // a chamfer between a line and an arc: the arc's side is its tangent at the shared end
        let arc = doc(json!([
            line(1, (0.0, 0.0), (8.0, 0.0)),
            line(2, (8.0, 0.0), (10.0, 2.0)),
            { "id": 3, "type": "arc", "layer": "0", "cx": 20, "cy": 2, "r": 10, "a0": PI / 2.0, "a1": PI }
        ]));
        same(&chamfer_at(&arc, 2, None, None).expect("a chamfer"), EQUAL);
    }

    #[test]
    fn the_note_is_written_in_the_four_formats_with_either_sign() {
        let (m, m2) = (chamfer_at(&square(), 2, None, None).expect("equal"), chamfer_at(&unequal(), 2, None, None).expect("unequal"));
        let num = length_writer(&square(), None);
        // fmt, mult → the equal chamfer's text, the unequal one's, and whether "C" fell back to the legs there
        let rows = [
            ("multx", "x", "2 x 45°", "3 x 26.57°", false),
            ("multx", "×", "2 × 45°", "3 × 26.57°", false),
            ("multxy", "x", "2 x 2", "3 x 1.5", false),
            ("multxy", "×", "2 × 2", "3 × 1.5", false),
            ("c", "x", "C2", "3 x 1.5", true),
            ("c", "×", "C2", "3 × 1.5", true),
            ("lenang", "x", "2.83 / 45°", "3.35 / 26.57°", false),
            ("lenang", "×", "2.83 / 45°", "3.35 / 26.57°", false),
        ];
        for (fmt, mult, a, b, fell) in rows {
            let st = clean_mech(Some(&json!({ "fmt": fmt, "mult": mult })));
            assert_eq!(chamfer_text(&m, &st, &num), (a.to_string(), false), "{fmt} {mult}");
            assert_eq!(chamfer_text(&m2, &st, &num), (b.to_string(), fell), "{fmt} {mult}");
        }
    }

    #[test]
    fn a_length_is_written_with_the_notes_decimals_or_the_dimensions() {
        let mut d = square();
        assert_eq!(length_writer(&d, None)(2.828427), "2.83");
        assert_eq!(length_writer(&d, Some(&Mech { dec: Some(0), ..Mech::default() }))(2.828427), "3");
        assert_eq!(length_writer(&d, Some(&Mech { dec: Some(4), ..Mech::default() }))(2.828427), "2.8284");
        d.current.dim.insert("dec".into(), json!(3));
        assert_eq!(length_writer(&d, None)(2.828427), "2.828");
        assert_eq!(length_writer(&d, Some(&Mech::default()))(2.828427), "2.828", "settings without decimals of their own");
        d.current.dim.insert("dec".into(), json!(12));
        assert_eq!(length_writer(&d, None)(2.828427123456789), "2.82842712", "at most 8");
        d.current.dim.insert("dec".into(), json!(1.5));
        assert_eq!(length_writer(&d, None)(2.828427123456789), "2.83", "not a whole number: 2");
        assert_eq!(angle_text(26.56505117707799), "26.57");
        assert_eq!(angle_text(45.00000000000001), "45");
    }

    #[test]
    fn the_settings_and_the_count_are_cleaned() {
        assert_eq!(clean_mech(None), Mech::default());
        assert_eq!(clean_mech(Some(&json!("x"))), Mech::default());
        let full = clean_mech(Some(&json!({ "fmt": "c", "mult": "×", "place": "along", "dec": 3, "count": true })));
        assert_eq!(full, Mech { fmt: "c", mult: "×", place: "along", dec: Some(3), count: true, ..Mech::default() });
        assert_eq!(full.to_value(), json!({ "fmt": "c", "mult": "×", "place": "along", "dec": 3, "count": true }));
        assert_eq!(clean_mech(Some(&json!({ "fmt": "nope", "mult": "X", "place": 5, "dec": 9, "count": 1 }))), Mech::default());
        assert_eq!(clean_mech(Some(&json!({ "dec": 2.5 }))), Mech::default());
        assert_eq!(clean_mech(Some(&json!({ "dec": 0 }))).dec, Some(0));
        assert_eq!(Mech::default().to_value(), json!({ "fmt": "multx", "mult": "x", "place": "leader" }));
        // countPrefix(n, 'x') for 0, 1, 2, 4, 999, 1000 and countPrefix(4, '×')
        let got: Vec<String> = [0, 1, 2, 4, 999, 1000].into_iter().map(|n| count_prefix(n, "x")).collect();
        assert_eq!(got, ["", "", "2x ", "4x ", "999x ", ""]);
        assert_eq!(count_prefix(4, "×"), "4 × ");
    }

    /// 0.14.2 (MW.609). Expected values: the reference's own test (`tests/tools/cadcraft-test/holenote.mjs`, "settings")
    /// for the first two cases, and `JSON.stringify(cleanMech(input))` of 0.14.2's `chamfernote.js` under Node for
    /// every text.
    #[test]
    fn the_hole_thread_and_centre_mark_groups_are_kept_only_when_set() {
        let text = |v: Value| serde_json::to_string(&clean_mech(Some(&v)).to_value()).expect("JSON");
        const HOLE: &str = r#"{"ord":"cdp","sep":" ","sym":"sym","thru":"THRU","up":true}"#;
        // holenote.mjs: a file without the new fields is as before
        assert_eq!(serde_json::to_string(&clean_mech(None).to_value()).expect("JSON"), r#"{"fmt":"multx","mult":"x","place":"leader"}"#);
        assert_eq!(text(json!({ "fmt": "c" })), r#"{"fmt":"c","mult":"x","place":"leader"}"#);
        // holenote.mjs: groups kept and cleaned; a style with no name is dropped
        let m1 = json!({ "hole": { "ord": "dpc", "up": false }, "cm": { "size": 3, "lines": true, "over": 3 }, "scope": "style",
            "styles": { "A": { "hole": { "sym": "words" } }, "": { "hole": {} } } });
        let m = clean_mech(Some(&m1));
        assert_eq!((m.hole.map(|h| (h.ord, h.up)), m.cm.map(|c| c.over), m.scope), (Some(("dpc", false)), Some(3.0), "style"));
        assert_eq!(m.styles.iter().map(|(k, g)| (k.as_str(), g.hole.map(|h| h.sym))).collect::<Vec<_>>(), [("A", Some("words"))]);
        assert_eq!(
            text(m1),
            r#"{"fmt":"multx","mult":"x","place":"leader","hole":{"ord":"dpc","sep":" ","sym":"sym","thru":"THRU","up":false},"cm":{"size":3,"lines":true,"over":3,"pct":false},"scope":"style","styles":{"A":{"hole":{"ord":"cdp","sep":" ","sym":"words","thru":"THRU","up":true}}}}"#
        );
        // a group that is a list cleans to the defaults; one that is no object is not set; styles count only per style
        assert_eq!(
            text(json!({ "hole": [], "thread": 5, "cm": "x", "scope": "drawing", "styles": { "A": { "hole": {} } } })),
            format!(r#"{{"fmt":"multx","mult":"x","place":"leader","hole":{HOLE}}}"#)
        );
        assert_eq!(text(json!({ "scope": "style" })), r#"{"fmt":"multx","mult":"x","place":"leader","scope":"style"}"#);
        assert_eq!(
            text(json!({ "scope": "style", "styles": { "A": 5, "B": null } })),
            r#"{"fmt":"multx","mult":"x","place":"leader","scope":"style"}"#
        );
        // style names that are whole numbers come first, as the reference's objects list them; a name is at most 255
        // characters; a style with no group is kept empty
        let mut styles = Map::new();
        styles.insert("B".into(), json!({}));
        styles.insert("10".into(), json!({ "thread": { "pitch": true } }));
        styles.insert("2".into(), json!({ "cm": { "size": 1 } }));
        styles.insert("k".repeat(256), json!({ "hole": {} }));
        styles.insert("k".repeat(255), json!({ "hole": {} }));
        assert_eq!(
            text(json!({ "scope": "style", "styles": styles })),
            format!(
                r#"{{"fmt":"multx","mult":"x","place":"leader","scope":"style","styles":{{"2":{{"cm":{{"size":1,"lines":false,"over":0,"pct":false}}}},"10":{{"thread":{{"pitch":true,"dword":"sym","sep":" "}}}},"B":{{}},"{}":{{"hole":{HOLE}}}}}}}"#,
                "k".repeat(255)
            )
        );
        let full = json!({ "fmt": "c", "mult": "×", "place": "along", "dec": 3, "count": true, "hole": {}, "thread": { "pitch": true }, "cm": {},
            "scope": "style", "styles": { "Alt": { "hole": { "sep": ", " }, "thread": {}, "cm": { "over": 2, "pct": true } } } });
        let want = r#"{"fmt":"c","mult":"×","place":"along","dec":3,"count":true,"hole":{"ord":"cdp","sep":" ","sym":"sym","thru":"THRU","up":true},"thread":{"pitch":true,"dword":"sym","sep":" "},"cm":{"size":0,"lines":false,"over":0,"pct":false},"scope":"style","styles":{"Alt":{"hole":{"ord":"cdp","sep":", ","sym":"sym","thru":"THRU","up":true},"thread":{"pitch":false,"dword":"sym","sep":" "},"cm":{"size":0,"lines":false,"over":2,"pct":true}}}}"#;
        assert_eq!(text(full.clone()), want);
        // what was cleaned cleans to itself, so a drawing that carries the groups keeps them through CHAMFERNOTE's
        // Settings (which writes the cleaned settings back)
        assert_eq!(text(clean_mech(Some(&full)).to_value()), want);
        // `__proto__` names no style in the reference; styles given as a list are named by their places
        let proto: Value = serde_json::from_str(r#"{"scope":"style","styles":{"__proto__":{"hole":{}},"A":{"hole":{}}}}"#).expect("JSON");
        assert_eq!(
            text(proto),
            format!(r#"{{"fmt":"multx","mult":"x","place":"leader","scope":"style","styles":{{"A":{{"hole":{HOLE}}}}}}}"#)
        );
        assert_eq!(
            text(json!({ "scope": "style", "styles": [{ "hole": { "up": false } }] })),
            r#"{"fmt":"multx","mult":"x","place":"leader","scope":"style","styles":{"0":{"hole":{"ord":"cdp","sep":" ","sym":"sym","thru":"THRU","up":false}}}}"#
        );
    }

    #[test]
    fn a_note_keeps_its_chamfer_in_extended_data_and_reads_it_back() {
        let st = clean_mech(Some(&json!({ "fmt": "c", "mult": "×" })));
        let xd = note_xd("nabc", 2, &st, "k1", "k2", 4);
        assert_eq!(
            xd,
            json!({ "CADCRAFT_CHAMFERNOTE": [[1000, "CN1"], [1000, "nabc"], [1070, 2], [1000, "c"], [1000, "u"], [1000, "k1"], [1000, "k2"], [1070, 4]] })
        );
        let plain = note_xd("nabc", 0, &Mech::default(), "", "", 1);
        assert_eq!(
            plain,
            json!({ "CADCRAFT_CHAMFERNOTE": [[1000, "CN1"], [1000, "nabc"], [1070, 0], [1000, "multx"], [1000, "x"], [1000, ""], [1000, ""]] })
        );
        let note = |xd: Value| {
            read_note_xd(&Entity::from_value(&json!({ "type": "text", "id": 1, "layer": "0", "x": 0, "y": 0, "h": 1, "s": "n", "xd": xd })))
        };
        let rows = |rows: Value| note(json!({ "CADCRAFT_CHAMFERNOTE": rows }));
        assert_eq!(
            note(xd),
            Some(Note {
                key: "nabc".into(),
                piece: 2,
                n: 4,
                st: Mech { fmt: "c", mult: "×", ..Mech::default() },
                keys: vec!["nabc".into(), "k1".into(), "k2".into()]
            })
        );
        assert_eq!(note(plain), Some(Note { key: "nabc".into(), piece: 0, n: 1, st: Mech::default(), keys: vec!["nabc".into()] }));
        // what does not read is no note
        for bad in [
            json!([[1000, "CN2"], [1000, "k"], [1070, 0], [1000, "c"], [1000, "x"]]),
            json!([[1000, "CN1"], [1000, "k k"], [1070, 0], [1000, "c"], [1000, "x"]]),
            json!([[1000, "CN1"], [1000, "k"], [1070, -1], [1000, "c"], [1000, "x"]]),
            json!([[1000, "CN1"], [1000, "k"], [1070, 1.5], [1000, "c"], [1000, "x"]]),
            json!([[1000, "CN1"], [1000, "k"], [1070, 0], [1000, "c"]]),
            json!("x"),
            json!([[1000, "CN1"], null, [1070, 0], [1000, "c"], [1000, "x"]]),
            json!([[1000, "CN1"], [1000, "k"], [1070], [1000, "c"], [1000, "x"]]),
            json!([[1000, "CN1"], [1000, "k".repeat(41)], [1070, 0], [1000, "c"], [1000, "x"]]),
        ] {
            assert_eq!(rows(bad.clone()), None, "{bad}");
        }
        // the reference's loose readings: a number as a key, a piece as text, an unknown format, a side's bad key, a
        // count past 999
        assert_eq!(
            rows(json!([[1000, "CN1"], [1000, 5], [1070, "3"], [1000, "zz"], [1000, "u"], [1000, "bad key"], [1000, "ok"], [1070, 1000]])),
            Some(Note { key: "5".into(), piece: 3, n: 1, st: Mech { mult: "×", ..Mech::default() }, keys: vec!["5".into(), "ok".into()] })
        );
        assert_eq!(
            rows(json!([[1000, "CN1"], [1000, "k"], [1070, null], [1000, "c"], [1000, "x"], null, null, [1070, 7]])),
            Some(Note { key: "k".into(), piece: 0, n: 7, st: Mech { fmt: "c", ..Mech::default() }, keys: vec!["k".into()] })
        );
    }

    #[test]
    fn a_new_key_is_valid_and_no_object_has_it() {
        let mut d = square();
        let a = new_key(&d);
        assert!(valid_key(&a) && a.len() == 11 && a.starts_with('n'), "{a}");
        let mut e = d.get(1).cloned().expect("a line");
        e.extra.insert("key".into(), json!(a.clone()));
        d.change("key", |d| d.update(1, e)).expect("kept");
        let b = new_key(&d);
        assert_ne!(a, b);
        assert_eq!(key_of(d.get(1).expect("a line")), Some(a.as_str()));
        assert!(!valid_key("") && !valid_key("a b") && !valid_key(&"k".repeat(41)) && valid_key("A.z_9-"));
    }

    #[test]
    fn a_new_key_is_not_one_a_note_still_names() {
        // FP142.15: a drawing saved as DXF and opened again keeps a note's record and not its object's key; the
        // count starts at 1 again, and the first new key was the one the old note names, so that note followed the
        // wrong object. The same after an object is erased and its note stays.
        let (first, second, third) = (key_number(1), key_number(2), key_number(3));
        assert_eq!((first.as_str(), second.as_str()), ("n0000000001", "n0000000002"));
        let mut d = Doc::new();
        d.load(&json!({ "layers": [{ "name": "0" }], "entities": [
            { "id": 1, "type": "circle", "layer": "0", "cx": 0, "cy": 0, "r": 3 },
            { "id": 2, "type": "mleader", "layer": "0", "pts": [{ "x": 3, "y": 0 }, { "x": 8, "y": 5 }], "dir": 1, "s": "Ø6 THRU", "h": 2.5,
              "xd": { "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, first.clone()], [1000, "h"], [1000, "0"], [1000, ""], [1000, "0"], [1070, 1], [1000, "0"], [1000, "{}"]] } },
            { "id": 3, "type": "mleader", "layer": "0", "pts": [{ "x": 0, "y": 0 }, { "x": 5, "y": 5 }], "dir": 1, "s": "2 x 45°", "h": 2.5,
              "xd": { "CADCRAFT_CHAMFERNOTE": [[1000, "CN1"], [1000, "kx"], [1070, 0], [1000, "multx"], [1000, "x"], [1000, second.clone()], [1000, "ky"]] } }
        ] }));
        let used = keys_in_use(&d);
        assert!(used.contains(first.as_str()) && used.contains(second.as_str()) && used.contains("ky"), "{used:?}");
        let next = AtomicU64::new(1);
        assert_eq!(new_key_counting(&d, &next), third, "the keys two notes name are stepped over");
        assert_eq!(new_key_counting(&Doc::new(), &AtomicU64::new(1)), first, "an empty drawing starts at the first");
    }

    #[test]
    fn a_note_follows_its_chamfer_inside_the_change() {
        install();
        let mut d = square();
        // key the chamfer and its sides, and place a text that names them, as CHAMFERNOTE does
        let st = Mech::default();
        d.change("note", |d| {
            for (id, k) in [(1, "ka"), (2, "kc"), (3, "kb")] {
                let mut e = d.get(id).cloned().expect("a line");
                e.extra.insert("key".into(), json!(k));
                d.update(id, e)?;
            }
            let mut note = Entity::from_value(&json!({ "type": "text", "layer": "0", "x": 9, "y": 1, "h": 2.5, "s": "2 x 45°" }));
            note.extra.insert("xd".into(), note_xd("kc", 0, &st, "ka", "kb", 1));
            d.add(note).map(|_| ())
        })
        .expect("placed");
        let words = |d: &Doc| d.get(4).and_then(note_text).map(str::to_string);
        assert_eq!(words(&d), Some("2 x 45°".into()));
        // the corner is cut deeper: the chamfer now runs from (6, 0) to (10, 4)
        let depth = d.undo_stack.len();
        d.change("stretch", |d| {
            d.update(1, Entity::from_value(&json!({ "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 6, "y2": 0, "key": "ka" })))?;
            d.update(2, Entity::from_value(&json!({ "type": "line", "layer": "0", "x1": 6, "y1": 0, "x2": 10, "y2": 4, "key": "kc" })))?;
            d.update(3, Entity::from_value(&json!({ "type": "line", "layer": "0", "x1": 10, "y1": 4, "x2": 10, "y2": 10, "key": "kb" })))
                .map(|_| ())
        })
        .expect("stretched");
        assert_eq!(words(&d), Some("4 x 45°".into()));
        assert_eq!(d.undo_stack.len(), depth + 1, "the new words are part of the same step");
        d.undo();
        assert_eq!(words(&d), Some("2 x 45°".into()));
        // a change that touches no keyed object, or leaves no chamfer to measure, changes no note
        d.change("other", |d| {
            d.add(Entity::from_value(&json!({ "type": "circle", "layer": "0", "cx": 50, "cy": 50, "r": 1 }))).map(|_| ())
        })
        .expect("added");
        d.change("gone", |d| d.remove(3)).expect("erased");
        assert_eq!(words(&d), Some("2 x 45°".into()), "a chamfer with one side keeps its last words");
    }
}
