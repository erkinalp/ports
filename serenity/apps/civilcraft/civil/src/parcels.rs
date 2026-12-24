//! parcels.js — parcels (0.4 V21): areas, bearing and distance labels, closure of deed calls, a legal description.
//! A corner's `b` is the bulge of the course that starts there (DXF style: tan(Δ/4), + = curving left).

use crate::alignment::{Alignment, Element};
use crate::geo::{P2, XY};
use crate::i18n::t;
use crate::js::{
    J, JsMath, Obj, exec, hypot, is_integer, max, min, num_to_string, pad_start, replace, round, sign, slice16, slice16_range,
    str_to_number, strip_controls, test, trim, upper,
};
use crate::units::{bearing, dms, fixed, grouped, unit_of};
use crate::{re, tr};
use serde_json::Value;
use std::cmp::Ordering;
use std::f64::consts::PI;

const TAU: f64 = PI * 2.0;
/// The most corners one parcel holds.
pub const MAX_CORNERS: usize = 5000;
/// The most parcels one joined parcel keeps.
pub const MAX_MEMBERS: usize = 200;
/// How near two points, or a point and a side, must be to count as the same / on it.
pub const EDIT_TOL: f64 = ROW_TOL;
/// The default tolerance of the right of way's straight courses along spirals.
pub const ROW_TOL: f64 = 0.01;
fn wrap(a: f64) -> f64 {
    let a = a % TAU;
    if a < 0.0 { a + TAU } else { a }
}

/// A parcel corner `{ x, y, b? }`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Corner {
    pub x: f64,
    pub y: f64,
    pub b: Option<f64>,
}
impl Corner {
    /// `p.b` truthy.
    pub fn bulge(&self) -> Option<f64> {
        self.b.filter(|b| *b != 0.0 && !b.is_nan())
    }
}
impl J for Corner {
    fn j(&self) -> Value {
        Obj::new().set("x", self.x).set("y", self.y).opt("b", self.b).done()
    }
}
impl crate::geo::XY for Corner {
    fn x(&self) -> f64 {
        self.x
    }
    fn y(&self) -> f64 {
        self.y
    }
}
crate::und_default!(Corner);

/// A parcel.
#[derive(Clone, Debug, PartialEq)]
pub struct Parcel {
    pub id: Option<String>,
    pub name: String,
    pub pts: Vec<Corner>,
    pub pob: Option<String>,
    /// a parcel style's id (`parcel-styles.js`); none = Standard
    pub style: Option<String>,
    /// element style name (`es`) and the existing-on-site flag (`styleKeys`)
    pub es: Option<String>,
    pub existing: bool,
    /// the members of a joined parcel (0.16 MW.1061)
    pub members: Option<Vec<Parcel>>,
}
impl J for Parcel {
    fn j(&self) -> Value {
        let mut o = Obj::new()
            .set("id", &self.id)
            .set("name", &self.name)
            .set("pts", &self.pts)
            .opt("pob", self.pob.as_ref())
            .opt("style", self.style.as_ref())
            .opt("es", self.es.as_ref());
        if self.existing {
            o = o.set("existing", true);
        }
        o.opt("members", self.members.as_ref()).done()
    }
}
fn read_corner(p: &Value) -> Corner {
    Corner {
        x: crate::js::numf(p.get("x")),
        y: crate::js::numf(p.get("y")),
        b: p.get("b").filter(|b| !b.is_null()).map(|b| crate::js::numf(Some(b))),
    }
}
/// A parcel as given (trusted).
pub fn read_parcel(o: &Value) -> Parcel {
    Parcel {
        id: o.get("id").and_then(Value::as_str).map(str::to_string),
        name: crate::js::string_or_empty(o.get("name")),
        pts: crate::js::arr(o.get("pts")).iter().map(read_corner).collect(),
        pob: o.get("pob").and_then(Value::as_str).map(str::to_string),
        style: o.get("style").and_then(Value::as_str).map(str::to_string),
        es: o.get("es").and_then(Value::as_str).map(str::to_string),
        existing: o.get("existing") == Some(&Value::Bool(true)),
        members: o.get("members").and_then(Value::as_array).map(|a| a.iter().map(read_parcel).collect()),
    }
}
pub fn read_corners(v: Option<&Value>) -> Vec<Corner> {
    crate::js::arr(v).iter().map(read_corner).collect()
}

fn fin(v: Option<&Value>) -> Option<f64> {
    crate::js::fin(v)
}
/// `element-styles.js` `cleanName(v)`: controls to spaces, runs of space to one, trim, at most 80 UTF-16 units.
fn clean_name(v: &str) -> String {
    let mut s = String::with_capacity(v.len());
    for c in v.chars() {
        let u = c as u32;
        if u < 0x20 || (0x7f..=0x9f).contains(&u) {
            s.push(' ');
        } else {
            s.push(c);
        }
    }
    let mut collapsed = String::with_capacity(s.len());
    let mut prev_ws = false;
    for c in s.chars() {
        let ws = crate::js::is_ws(c);
        if ws {
            if !prev_ws {
                collapsed.push(' ');
            }
        } else {
            collapsed.push(c);
        }
        prev_ws = ws;
    }
    slice16(trim(&collapsed), 80)
}
/// `cleanParcel(o)` (untrusted).
pub fn clean_parcel(o: &Value) -> Option<Parcel> {
    if !o.is_object() {
        return None;
    }
    let pts_v = o.get("pts")?.as_array()?;
    let pts: Vec<Corner> = pts_v
        .iter()
        .filter_map(|p| {
            let x = fin(p.get("x"))?;
            let y = fin(p.get("y"))?;
            (x.abs() < 1e9 && y.abs() < 1e9).then_some((x, y, p))
        })
        .take(5000)
        .map(|(x, y, p)| {
            let b = fin(p.get("b")).filter(|&b| b != 0.0 && b.abs() <= 1.0);
            Corner { x, y, b }
        })
        .collect();
    if pts.len() < 2 || (pts.len() == 2 && !pts.iter().any(|p| p.bulge().is_some())) {
        return None;
    }
    let pob = slice16(trim(&strip_controls(&crate::js::string_or_empty(o.get("pob")), " ")), 200);
    let id_s = crate::js::string_of(o.get("id"));
    let id_ok = id_s.len() >= 2
        && id_s.len() <= 10
        && id_s.starts_with('r')
        && id_s.get(1..).is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()));
    let name = slice16(trim(&strip_controls(&crate::js::string_or_empty(o.get("name")), " ")), 120);
    let style_raw = crate::js::string_of(o.get("style"));
    let style = test(re!(r"^(lot|row|ease|open|ps\d{1,16})$"), &style_raw).then_some(style_raw);
    let es = {
        let e = clean_name(&crate::js::string_or_empty(o.get("es")));
        (!e.is_empty()).then_some(e)
    };
    let existing = o.get("existing") == Some(&Value::Bool(true));
    let members = clean_members(o.get("members"));
    Some(Parcel {
        id: id_ok.then_some(id_s),
        name: if name.is_empty() { "Parcel".into() } else { name },
        pts,
        pob: (!pob.is_empty()).then_some(pob),
        style,
        es,
        existing,
        members,
    })
}
/// A joined parcel's members (untrusted): 2 to MAX_MEMBERS parcels, none with members of its own; anything else → None.
fn clean_members(list: Option<&Value>) -> Option<Vec<Parcel>> {
    let arr = list?.as_array()?;
    if arr.len() < 2 || arr.len() > MAX_MEMBERS {
        return None;
    }
    let mut out = Vec::with_capacity(arr.len());
    for m in arr {
        if !m.is_object() || m.get("members").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
            return None;
        }
        out.push(clean_parcel(m)?);
    }
    Some(out)
}

// ------------------------------------------------------------------ lot numbers (0.15 MW.846)

/// `splitNumber(name)`: `{ prefix, n, width }` | None when the name does not end in a number.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitNumber {
    pub prefix: String,
    pub n: f64,
    pub width: usize,
}
impl J for SplitNumber {
    fn j(&self) -> Value {
        crate::jo! { "prefix" => self.prefix, "n" => self.n, "width" => self.width }
    }
}
/// `splitNumber(name)`.
pub fn split_number(name: &str) -> Option<SplitNumber> {
    let m = exec(re!(r"^(.*?)(\d{1,9})$"), name)?;
    let prefix = m.get(1).cloned().flatten()?;
    let digits = m.get(2).cloned().flatten()?;
    if test(re!(r"\d$"), &prefix) {
        return None;
    }
    let n = str_to_number(&digits);
    let width = if digits.len() > 1 && digits.starts_with('0') { digits.len() } else { 0 };
    Some(SplitNumber { prefix, n, width })
}
/// `lotLabel(prefix, n, width)`: a typed prefix and a number as a parcel's name.
pub fn lot_label(prefix: &str, n: f64, width: usize) -> String {
    let p = slice16(trim(prefix), 100);
    let num = pad_start(&num_to_string(n), width, '0');
    let punct = p.chars().last().is_some_and(|c| matches!(c, '-' | '.' | '/' | '#' | '_' | ':'));
    if p.is_empty() || punct { format!("{p}{num}") } else { format!("{p} {num}") }
}
/// `prefixInUse(parcels, fallback, prefer)`: the numbering the next new parcel follows.
pub fn prefix_in_use(parcels: &[Parcel], fallback: &str, prefer: Option<&str>) -> String {
    let mut seen: Vec<(String, usize, usize)> = Vec::new();
    for (i, p) in parcels.iter().enumerate() {
        if let Some(s) = split_number(&p.name) {
            if let Some(c) = seen.iter_mut().find(|x| x.0 == s.prefix) {
                c.1 = c.1.saturating_add(1);
                c.2 = i;
            } else {
                seen.push((s.prefix, 1, i));
            }
        }
    }
    if let Some(pref) = prefer {
        if seen.iter().any(|x| x.0 == pref) {
            return pref.to_string();
        }
    }
    if let Some(best) = seen.iter().filter(|x| x.1 >= 2).max_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2))) {
        return best.0.clone();
    }
    slice16_range(&lot_label(fallback, 0.0, 0), 0, Some(-1))
}
/// `namesAfter(parcels, prefix, count)`: `count` names after the highest number of `prefix`.
pub fn names_after(parcels: &[Parcel], prefix: &str, count: usize) -> Vec<String> {
    let mut mx = 0.0f64;
    let mut width = 0usize;
    for p in parcels {
        if let Some(s) = split_number(&p.name) {
            if s.prefix == prefix && s.n >= mx {
                mx = s.n;
                width = s.width;
            }
        }
    }
    (0..count).map(|i| format!("{}{}", prefix, pad_start(&num_to_string(mx + 1.0 + i as f64), width, '0'))).collect()
}
/// `nextNames(parcels, count, fallback, prefer)`.
pub fn next_names(parcels: &[Parcel], count: usize, fallback: &str, prefer: Option<&str>) -> Vec<String> {
    let pref = prefix_in_use(parcels, fallback, prefer);
    names_after(parcels, &pref, count)
}
/// `renumberPlan` options (the JS destructuring defaults).
#[derive(Clone, Debug, Default)]
pub struct RenumberOpts {
    /// None = every parcel
    pub ids: Option<Vec<String>>,
    pub prefix: String,
    pub first: f64,
    pub step: f64,
    /// "list" (as listed) | "lr" (by the middle, left to right, then top to bottom) | "line" (along a → b)
    pub order: String,
    pub a: Option<P2>,
    pub b: Option<P2>,
}
impl RenumberOpts {
    pub fn list() -> Self {
        RenumberOpts { ids: None, prefix: String::new(), first: 1.0, step: 1.0, order: "list".into(), a: None, b: None }
    }
}
/// One planned renumbering.
#[derive(Clone, Debug, PartialEq)]
pub struct RenumberItem {
    pub id: Option<String>,
    pub name: String,
}
impl J for RenumberItem {
    fn j(&self) -> Value {
        crate::jo! { "id" => self.id, "name" => self.name }
    }
}
/// `renumberPlan(parcels, opts)` → `[{ id, name }]` in the order the numbers go.
pub fn renumber_plan(parcels: &[Parcel], opts: &RenumberOpts) -> Vec<RenumberItem> {
    let want: Option<std::collections::HashSet<&str>> = opts.ids.as_ref().map(|v| v.iter().map(String::as_str).collect());
    let mut list: Vec<(usize, &Parcel, P2)> = Vec::new();
    for p in parcels {
        let keep = match &want {
            None => true,
            Some(w) => p.id.as_deref().is_some_and(|id| w.contains(id)),
        };
        if keep {
            let i = list.len();
            list.push((i, p, centroid(&p.pts)));
        }
    }
    if opts.order == "lr" {
        list.sort_by(|u, v| {
            let dx = u.2.x - v.2.x;
            if dx != 0.0 && !dx.is_nan() {
                return dx.partial_cmp(&0.0).unwrap_or(Ordering::Equal);
            }
            let dy = v.2.y - u.2.y;
            if dy != 0.0 && !dy.is_nan() {
                return dy.partial_cmp(&0.0).unwrap_or(Ordering::Equal);
            }
            u.0.cmp(&v.0)
        });
    } else if opts.order == "line" {
        let (Some(a), Some(b)) = (opts.a, opts.b) else {
            return Vec::new();
        };
        if !(hypot(b.x - a.x, b.y - a.y) > 0.0) {
            return Vec::new();
        }
        let at = |c: P2| (c.x - a.x) * (b.x - a.x) + (c.y - a.y) * (b.y - a.y);
        list.sort_by(|u, v| {
            let d = at(u.2) - at(v.2);
            if d != 0.0 && !d.is_nan() { d.partial_cmp(&0.0).unwrap_or(Ordering::Equal) } else { u.0.cmp(&v.0) }
        });
    }
    list.iter()
        .enumerate()
        .map(|(k, (_, p, _))| RenumberItem { id: p.id.clone(), name: lot_label(&opts.prefix, opts.first + opts.step * k as f64, 0) })
        .collect()
}

// ------------------------------------------------------------------ bearings

/// The numbers `\d+(?:\.\d+)?` in a text.
fn numbers(s: &str) -> Vec<f64> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        if b.get(i).is_some_and(u8::is_ascii_digit) {
            let st = i;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i = i.saturating_add(1);
            }
            if b.get(i) == Some(&b'.') && b.get(i.saturating_add(1)).is_some_and(u8::is_ascii_digit) {
                i = i.saturating_add(1);
                while b.get(i).is_some_and(u8::is_ascii_digit) {
                    i = i.saturating_add(1);
                }
            }
            out.push(str_to_number(s.get(st..i).unwrap_or("")));
        } else {
            i = i.saturating_add(1);
        }
    }
    out
}

/// `parseAngle(x)` → degrees | None.
pub fn parse_angle(x: &str) -> Option<f64> {
    let n = numbers(x);
    if n.is_empty() || n.len() > 3 {
        return None;
    }
    let d = n.first().copied().unwrap_or(0.0);
    let m = n.get(1).copied().unwrap_or(0.0);
    let sec = n.get(2).copied().unwrap_or(0.0);
    if m >= 60.0 || sec >= 60.0 || (n.len() > 1 && !is_integer(d)) || (n.len() > 2 && !is_integer(m)) {
        return None;
    }
    Some(d + m / 60.0 + sec / 3600.0)
}

/// `parseBearing(s)` → direction (radians, 0 = east, CCW) | None.
pub fn parse_bearing(s: &str) -> Option<f64> {
    let s0 = upper(trim(s));
    let s1: String = s0
        .chars()
        .map(|c| match c {
            '’' | '′' => '\'',
            '”' | '″' => '"',
            'º' => '°',
            _ => c,
        })
        .collect();
    let s = s1.as_str();
    if s.is_empty() || s.encode_utf16().count() > 60 {
        return None;
    }
    if let Some(az) = exec(re!(r"^AZ(?:IMUTH)?\s*(.+)$"), s) {
        let a = parse_angle(az.get(1).cloned().flatten().as_deref().unwrap_or(""))?;
        return if a > 360.0 { None } else { Some(wrap(((90.0 - a) * PI) / 180.0)) };
    }
    let m = exec(re!(r"^([NS])\s*(.*?)\s*([EW])$"), s)?;
    let g = |i: usize| m.get(i).cloned().flatten().unwrap_or_default();
    let a = parse_angle(&g(2))?;
    if a > 90.0 {
        return None;
    }
    let azd = if g(1) == "N" {
        if g(3) == "E" { a } else { 360.0 - a }
    } else if g(3) == "E" {
        180.0 - a
    } else {
        180.0 + a
    };
    Some(wrap(((90.0 - azd) * PI) / 180.0))
}

// ------------------------------------------------------------------ deed calls

/// A deed call.
#[derive(Clone, Copy, Debug)]
pub enum Call {
    Line { dir: f64, dist: f64 },
    Curve { r: f64, delta: f64, turn: f64, chord_dir: Option<f64> },
}
impl J for Call {
    fn j(&self) -> Value {
        match self {
            Call::Line { dir, dist } => crate::jo! { "kind" => "line", "dir" => *dir, "dist" => *dist },
            Call::Curve { r, delta, turn, chord_dir } => {
                crate::jo! { "kind" => "curve", "R" => *r, "delta" => *delta, "turn" => *turn, "chordDir" => *chord_dir }
            }
        }
    }
}
pub fn read_call(v: &Value) -> Call {
    let n = |k: &str| crate::js::numf(v.get(k));
    if v.get("kind").and_then(Value::as_str) == Some("curve") {
        Call::Curve {
            r: n("R"),
            delta: n("delta"),
            turn: n("turn"),
            chord_dir: v.get("chordDir").filter(|c| !c.is_null()).map(|c| crate::js::numf(Some(c))),
        }
    } else {
        Call::Line { dir: n("dir"), dist: n("dist") }
    }
}
/// A line error `{ line, msg }`.
#[derive(Clone, Debug)]
pub struct LineErr {
    pub line: usize,
    pub msg: String,
}
impl J for LineErr {
    fn j(&self) -> Value {
        crate::jo! { "line" => self.line, "msg" => self.msg }
    }
}

/// `text.split(/\r?\n/)`.
pub fn split_crlf(s: &str) -> Vec<&str> {
    s.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect()
}

/// `parseCalls(text)` → (calls, errors).
pub fn parse_calls(text: &str) -> (Vec<Call>, Vec<LineErr>) {
    let mut calls = Vec::new();
    let mut errors = Vec::new();
    for (i, raw) in split_crlf(text).into_iter().take(2000).enumerate() {
        let l1 = replace(re!(r"^\s*(?:thence|then)\b[\s,]*", i), raw, "", false);
        let l2 = replace(re!(r"\b(?:feet|foot|ft|meters?|metres?|m)\b\.?", i), &l1, " ", true);
        let l3: String = l2.chars().map(|c| if c == ';' || c == ',' { ' ' } else { c }).collect();
        let line = trim(&l3).to_string();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let n = i.saturating_add(1);
        if test(re!(r"^(?:C|CURVE)\b", i), &line) {
            let rest = replace(re!(r"^(?:C|CURVE)\b", i), &line, " ", false);
            let num = |m: Option<Vec<Option<String>>>| m.and_then(|g| g.get(1).cloned().flatten()).map(|s| str_to_number(&s));
            let r = num(exec(re!(r"\bR(?:ADIUS)?\s*=?\s*(\d+(?:\.\d+)?)", i), &rest));
            let l = num(exec(re!(r"\bL(?:ENGTH)?\s*=?\s*(\d+(?:\.\d+)?)", i), &rest));
            let dm = exec(re!(r#"\b(?:D|DELTA|Δ)\s*=?\s*([0-9°'".\-\s]+?)(?=\s+(?:LEFT|RIGHT|CB|R\b|L\b)|\s*$)"#, i), &rest);
            let turn = if test(re!(r"\bLEFT\b", i), &rest) {
                1.0
            } else if test(re!(r"\bRIGHT\b", i), &rest) {
                -1.0
            } else {
                0.0
            };
            let cb = exec(re!(r"\bCB\s*(.+?)\s*$", i), &rest);
            let mut delta: Option<f64> = None;
            if let Some(dm) = dm {
                delta = parse_angle(dm.get(1).cloned().flatten().as_deref().unwrap_or("")).map(|a| (a * PI) / 180.0);
            }
            let Some(r) = r.filter(|&r| r > 0.0) else {
                errors.push(LineErr { line: n, msg: t("pc.err.radius", &[]) });
                continue;
            };
            if turn == 0.0 {
                errors.push(LineErr { line: n, msg: t("pc.err.turn", &[]) });
                continue;
            }
            if let Some(l) = l.filter(|&l| l > 0.0) {
                delta = Some(l / r);
            }
            let Some(delta) = delta.filter(|&d| d > 0.0 && d < TAU) else {
                errors.push(LineErr { line: n, msg: t("pc.err.delta", &[]) });
                continue;
            };
            let mut chord_dir = None;
            if let Some(cb) = cb {
                chord_dir = parse_bearing(cb.get(1).cloned().flatten().as_deref().unwrap_or(""));
                if chord_dir.is_none() {
                    errors.push(LineErr { line: n, msg: t("pc.err.bearing", &[]) });
                    continue;
                }
            }
            calls.push(Call::Curve { r, delta, turn, chord_dir });
            continue;
        }
        let m = exec(re!(r"^(.*?[EW])\s+(\d+(?:\.\d+)?)\s*'?\s*$", i), &line)
            .or_else(|| exec(re!(r#"^(AZ(?:IMUTH)?\s*[0-9°'".\-\s]+?)\s+(\d+(?:\.\d+)?)\s*'?\s*$"#, i), &line));
        let Some(m) = m else {
            errors.push(LineErr { line: n, msg: t("pc.err.read", &[]) });
            continue;
        };
        let g = |k: usize| m.get(k).cloned().flatten().unwrap_or_default();
        let dir = parse_bearing(&g(1));
        let dist = str_to_number(&g(2));
        let Some(dir) = dir else {
            errors.push(LineErr { line: n, msg: t("pc.err.bearing", &[]) });
            continue;
        };
        if !(dist > 0.0) {
            errors.push(LineErr { line: n, msg: t("pc.err.dist", &[]) });
            continue;
        }
        calls.push(Call::Line { dir, dist });
    }
    (calls, errors)
}

/// `runCalls(start, calls)` result.
#[derive(Clone, Debug)]
pub struct Run {
    pub pts: Vec<Corner>,
    pub dx: f64,
    pub dy: f64,
    pub dist: f64,
    pub dir: f64,
    pub length: f64,
    pub precision: f64,
}
impl J for Run {
    fn j(&self) -> Value {
        crate::jo! {
            "pts" => self.pts, "misclosure" => crate::jo! { "dx" => self.dx, "dy" => self.dy, "dist" => self.dist, "dir" => self.dir },
            "length" => self.length, "precision" => self.precision,
        }
    }
}
/// `runCalls(start, calls)`.
pub fn run_calls(start: P2, calls: &[Call]) -> Run {
    let mut pts = vec![Corner { x: start.x, y: start.y, b: None }];
    let mut p = start;
    let mut heading: Option<f64> = None;
    let mut length = 0.0;
    for c in calls {
        match *c {
            Call::Line { dir, dist } => {
                p = P2 { x: p.x + dist * dir.jcos(), y: p.y + dist * dir.jsin() };
                heading = Some(dir);
                length += dist;
                pts.push(Corner { x: p.x, y: p.y, b: None });
            }
            Call::Curve { r, delta, turn, chord_dir } => {
                let cd = chord_dir.unwrap_or_else(|| heading.map_or(0.0, |h| h + (turn * delta) / 2.0));
                let chord = 2.0 * r * (delta / 2.0).jsin();
                if let Some(last) = pts.last_mut() {
                    last.b = Some(turn * (delta / 4.0).jtan());
                }
                p = P2 { x: p.x + chord * cd.jcos(), y: p.y + chord * cd.jsin() };
                heading = Some(cd + (turn * delta) / 2.0);
                length += r * delta;
                pts.push(Corner { x: p.x, y: p.y, b: None });
            }
        }
    }
    let dx = p.x - start.x;
    let dy = p.y - start.y;
    let dist = hypot(dx, dy);
    Run { pts, dx, dy, dist, dir: dy.jatan2(dx), length, precision: if dist > 1e-9 { length / dist } else { f64::INFINITY } }
}

// ------------------------------------------------------------------ courses, area

/// An arc course's facts.
#[derive(Clone, Copy, Debug)]
pub struct ArcFacts {
    pub r: f64,
    pub l: f64,
    pub delta: f64,
    pub turn: f64,
    pub chord_dir: f64,
    pub chord: f64,
    pub dir_in: f64,
    pub dir_out: f64,
    pub c: P2,
}
fn arc_of(a: &Corner, b: &Corner, bulge: f64) -> ArcFacts {
    arc_of_p2(P2 { x: a.x, y: a.y }, P2 { x: b.x, y: b.y }, bulge)
}
/// `arcOf(a, b, bulge)` on bare points.
fn arc_of_p2(a: P2, b: P2, bulge: f64) -> ArcFacts {
    let chord = hypot(b.x - a.x, b.y - a.y);
    let delta = 4.0 * bulge.abs().jatan();
    let turn = if bulge > 0.0 { 1.0 } else { -1.0 };
    let r = chord / (2.0 * (delta / 2.0).jsin());
    let chord_dir = (b.y - a.y).jatan2(b.x - a.x);
    let dir_in = chord_dir - (turn * delta) / 2.0;
    let dir_out = chord_dir + (turn * delta) / 2.0;
    let to_c = dir_in + (turn * PI) / 2.0;
    ArcFacts {
        r,
        l: r * delta,
        delta,
        turn,
        chord_dir,
        chord,
        dir_in,
        dir_out,
        c: P2 { x: a.x + r * to_c.jcos(), y: a.y + r * to_c.jsin() },
    }
}
/// A course.
#[derive(Clone, Copy, Debug)]
pub enum Course {
    Line { from: Corner, to: Corner, dir: f64, dist: f64 },
    Curve { from: Corner, to: Corner, a: ArcFacts },
}
impl J for Course {
    fn j(&self) -> Value {
        match self {
            Course::Line { from, to, dir, dist } => {
                crate::jo! { "kind" => "line", "from" => *from, "to" => *to, "dir" => *dir, "dist" => *dist }
            }
            Course::Curve { from, to, a } => Obj::new()
                .set("kind", "curve")
                .set("from", *from)
                .set("to", *to)
                .set("R", a.r)
                .set("L", a.l)
                .set("delta", a.delta)
                .set("turn", a.turn)
                .set("chordDir", a.chord_dir)
                .set("chord", a.chord)
                .set("dirIn", a.dir_in)
                .set("dirOut", a.dir_out)
                .set("c", a.c)
                .done(),
        }
    }
}
/// `courses(pts)`.
pub fn courses(pts: &[Corner]) -> Vec<Course> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let a = pts.get(i).copied().unwrap_or_default();
            let b = pts.get((i + 1) % n).copied().unwrap_or_default();
            match a.bulge() {
                Some(bu) => Course::Curve { from: a, to: b, a: arc_of(&a, &b, bu) },
                None => Course::Line { from: a, to: b, dir: (b.y - a.y).jatan2(b.x - a.x), dist: hypot(b.x - a.x, b.y - a.y) },
            }
        })
        .collect()
}
/// `parcelArea(pts)` (curves exact).
pub fn parcel_area(pts: &[Corner]) -> f64 {
    signed_parcel_area(pts).abs()
}
/// `signedParcelArea(pts)`: positive when the outline runs counter-clockwise.
pub fn signed_parcel_area(pts: &[Corner]) -> f64 {
    let n = pts.len();
    let mut a = 0.0;
    for i in 0..n {
        let p = pts.get(i).copied().unwrap_or_default();
        let q = pts.get((i + 1) % n).copied().unwrap_or_default();
        a += p.x * q.y - q.x * p.y;
        if let Some(b) = p.bulge() {
            let c = arc_of(&p, &q, b);
            a += 2.0 * sign(b) * ((c.r * c.r) / 2.0) * (c.delta - c.delta.jsin());
        }
    }
    a / 2.0
}
/// `perimeter(pts)`.
pub fn perimeter(pts: &[Corner]) -> f64 {
    courses(pts).iter().fold(0.0, |m, c| {
        m + match c {
            Course::Line { dist, .. } => *dist,
            Course::Curve { a, .. } => a.l,
        }
    })
}

// ------------------------------------------------------------------ an outline as straight pieces

/// `flattenOutline(pts, sag)`: straight pieces, a curve's chords within `sag` of it.
pub fn flatten_outline(pts: &[Corner], sag: f64) -> Vec<P2> {
    let mut out = Vec::new();
    for c in courses(pts) {
        match c {
            Course::Line { from, .. } => out.push(P2 { x: from.x, y: from.y }),
            Course::Curve { from, a, .. } => {
                out.push(P2 { x: from.x, y: from.y });
                let step = 2.0 * max(-1.0, 1.0 - sag / a.r).jacos();
                let n = min(2000.0, max(2.0, (a.delta / max(step, 1e-4)).ceil()));
                let a0 = (from.y - a.c.y).jatan2(from.x - a.c.x);
                let mut k = 1.0;
                while k < n {
                    let ang = a0 + (a.turn * a.delta * k) / n;
                    out.push(P2 { x: a.c.x + a.r * ang.jcos(), y: a.c.y + a.r * ang.jsin() });
                    k += 1.0;
                }
            }
        }
    }
    out
}
/// Whether two sides of a closed outline cross each other (touching does not count).
fn crosses(q: &[P2]) -> bool {
    let n = q.len();
    if n < 2 {
        return false;
    }
    #[derive(Clone, Copy)]
    struct Seg {
        i: usize,
        a: P2,
        b: P2,
        x0: f64,
        x1: f64,
        y0: f64,
        y1: f64,
    }
    let mut seg: Vec<Seg> = (0..n)
        .map(|i| {
            let a = q.get(i).copied().unwrap_or_default();
            let b = q.get((i + 1) % n).copied().unwrap_or_default();
            Seg { i, a, b, x0: min(a.x, b.x), x1: max(a.x, b.x), y0: min(a.y, b.y), y1: max(a.y, b.y) }
        })
        .collect();
    seg.sort_by(|u, v| u.x0.partial_cmp(&v.x0).unwrap_or(Ordering::Equal));
    let side = |a: P2, b: P2, p: P2| -> i32 {
        let v = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        let e = 1e-9 * {
            let h = hypot(b.x - a.x, b.y - a.y);
            if h == 0.0 { 1.0 } else { h }
        };
        if v > e {
            1
        } else if v < -e {
            -1
        } else {
            0
        }
    };
    for i in 0..n {
        let Some(s) = seg.get(i).copied() else { continue };
        let mut j = i.saturating_add(1);
        while j < n {
            let Some(o) = seg.get(j).copied() else { break };
            if o.x0 > s.x1 {
                break;
            }
            let gap = s.i.abs_diff(o.i);
            if gap == 1 || gap + 1 == n || o.y0 > s.y1 || o.y1 < s.y0 {
                j = j.saturating_add(1);
                continue;
            }
            if side(s.a, s.b, o.a) * side(s.a, s.b, o.b) < 0 && side(o.a, o.b, s.a) * side(o.a, o.b, s.b) < 0 {
                return true;
            }
            j = j.saturating_add(1);
        }
    }
    false
}

// ------------------------------------------------------------------ a right of way along an alignment

/// A point of the offset chains (`b` is its course's bulge, 0 for straight).
#[derive(Clone, Copy, Debug)]
struct Vtx {
    x: f64,
    y: f64,
    b: f64,
}
#[derive(Clone, Copy, Debug)]
struct Own {
    x: f64,
    y: f64,
    dir: f64,
}
fn own_point(al: &Alignment, e: &Element, s: f64) -> Own {
    match e {
        Element::Line { p0, dir, .. } => Own { x: p0.x + dir.jcos() * s, y: p0.y + dir.jsin() * s, dir: *dir },
        Element::Arc(a) => {
            let g = a.a0 + ((if a.ccw { 1.0 } else { -1.0 }) * s) / a.r;
            Own { x: a.c.x + g.jcos() * a.r, y: a.c.y + g.jsin() * a.r, dir: g + if a.ccw { PI / 2.0 } else { -PI / 2.0 } }
        }
        Element::Spiral(_) => match al.point_at(e.sta() + max(s, 1e-9)) {
            Some(at) => Own { x: at.x, y: at.y, dir: at.dir },
            None => Own { x: e.p0().x, y: e.p0().y, dir: 0.0 },
        },
    }
}
fn off(q: Own, d: f64) -> Vtx {
    Vtx { x: q.x - d * q.dir.jsin(), y: q.y + d * q.dir.jcos(), b: 0.0 }
}
fn vtx_to_corner(v: Vtx) -> Corner {
    let b = (!v.b.is_nan() && v.b != 0.0).then_some(v.b);
    Corner { x: v.x, y: v.y, b }
}
fn out_of(pts: &[Corner]) -> Vec<Corner> {
    pts.iter()
        .map(|p| {
            let b = p.bulge();
            Corner { x: p.x, y: p.y, b }
        })
        .collect()
}
/// `rightOfWay(al, { left, right, sta0, sta1, tol })`: the strip of land along a built alignment as one parcel outline.
/// `sta0` / `sta1` None = the alignment's ends.
#[allow(clippy::too_many_lines)]
pub fn right_of_way(al: &Alignment, left: f64, right: f64, sta0: Option<f64>, sta1: Option<f64>, tol: f64) -> Value {
    let no = |code: &str| crate::jo! { "ok" => false, "code" => code };
    if !al.ok() {
        return no("alignment");
    }
    let fin = |v: f64| v.is_finite();
    if !fin(left) || !fin(right) || left < 0.0 || right < 0.0 || left > 1e6 || right > 1e6 || !(left + right > 0.0) {
        return no("width");
    }
    if !fin(tol) || !(tol > 0.0) {
        return no("tol");
    }
    let mut a = sta0.unwrap_or(al.start);
    let mut b = sta1.unwrap_or(al.end);
    let slack = 0.0051;
    if !fin(a) || !fin(b) || a < al.start - slack || b > al.end + slack || a > al.end || b < al.start {
        return crate::jo! { "ok" => false, "code" => "range", "start" => al.start, "end" => al.end };
    }
    a = max(a, al.start);
    b = min(b, al.end);
    if !(b - a > 1e-6) {
        return no("empty");
    }
    struct Piece<'a> {
        e: &'a Element,
        s0: f64,
        s1: f64,
    }
    let mut pieces: Vec<Piece> = Vec::new();
    for e in &al.elements {
        let s0 = max(0.0, a - e.sta());
        let s1 = min(e.len(), b - e.sta());
        if s1 - s0 > 1e-7 {
            pieces.push(Piece { e, s0, s1 });
        }
    }
    if pieces.is_empty() {
        return no("empty");
    }
    let own = |p: &Piece, s: f64| own_point(al, p.e, s);
    // curves tighter than the width on their inside
    for (side, d) in [("left", left), ("right", -right)] {
        for p in &pieces {
            let e = p.e;
            if let Element::Arc(arc) = e {
                let inside = if arc.ccw { d } else { -d };
                if inside >= arc.r - 1e-6 {
                    return crate::jo! {
                        "ok" => false, "code" => "radius", "side" => side, "width" => d.abs(), "radius" => arc.r,
                        "sta" => e.sta() + p.s0,
                    };
                }
            }
            if !matches!(e, Element::Spiral(_)) || d == 0.0 {
                continue;
            }
            let n = 200.0;
            let h = min(1e-3, (p.s1 - p.s0) / 4.0);
            let mut k = 0.0;
            while k <= n {
                let s = min(p.s1 - h, max(p.s0 + h, p.s0 + ((p.s1 - p.s0) * k) / n));
                let d1 = own(p, s + h).dir - own(p, s - h).dir;
                let turn = d1.jsin().jatan2(d1.jcos());
                let curvature = turn / (2.0 * h);
                if curvature * d >= 1.0 - 1e-6 {
                    return crate::jo! {
                        "ok" => false, "code" => "radius", "side" => side, "width" => d.abs(),
                        "radius" => (1.0 / curvature).abs(), "sta" => e.sta() + s,
                    };
                }
                k += 1.0;
            }
        }
    }
    struct SpiralRec {
        sta: f64,
        left: usize,
        right: usize,
        piece: usize,
    }
    let mut spirals: Vec<SpiralRec> = Vec::new();
    for (idx, p) in pieces.iter().enumerate() {
        if matches!(p.e, Element::Spiral(_)) {
            spirals.push(SpiralRec { sta: p.e.sta() + p.s0, left: 0, right: 0, piece: idx });
        }
    }
    let mut corners = 0usize;
    let side_line = |side: &str, d: f64, corners: &mut usize, spirals: &mut [SpiralRec]| -> Result<Vec<Vtx>, Value> {
        let mut chains: Vec<Vec<Vtx>> = Vec::new();
        for (pi, p) in pieces.iter().enumerate() {
            let e = p.e;
            let mut v: Vec<Vtx> = Vec::new();
            match e {
                Element::Line { .. } => {
                    v.push(off(own(p, p.s0), d));
                    v.push(off(own(p, p.s1), d));
                }
                Element::Arc(arc) => {
                    let sweep = (p.s1 - p.s0) / arc.r;
                    let n = max(1.0, (sweep / PI - 1e-9).ceil());
                    let bulge = (if arc.ccw { 1.0 } else { -1.0 }) * (sweep / n / 4.0).jtan();
                    let mut k = 0.0;
                    while k <= n {
                        let mut q = off(own(p, p.s0 + ((p.s1 - p.s0) * k) / n), d);
                        if k < n {
                            q.b = bulge;
                        }
                        v.push(q);
                        k += 1.0;
                    }
                }
                Element::Spiral(_) => {
                    let delta = match e {
                        Element::Spiral(sp) => sp.delta,
                        _ => 0.0,
                    };
                    let pt = |s: f64| off(own(p, s), d);
                    fn split(pt: &dyn Fn(f64) -> Vtx, v: &mut Vec<Vtx>, s: f64, t2: f64, q0: Vtx, q1: Vtx, depth: usize, tol: f64) {
                        if v.len() > MAX_CORNERS * 4 {
                            return;
                        }
                        let dx = q1.x - q0.x;
                        let dy = q1.y - q0.y;
                        let len = {
                            let h = hypot(dx, dy);
                            if h == 0.0 { 1e-12 } else { h }
                        };
                        let far = [0.25, 0.5, 0.75].iter().any(|f| {
                            let m = pt(s + (t2 - s) * f);
                            ((m.x - q0.x) * dy - (m.y - q0.y) * dx).abs() / len > tol
                        });
                        if far && depth < 24 {
                            let mid = (s + t2) / 2.0;
                            let qm = pt(mid);
                            split(pt, v, s, mid, q0, qm, depth + 1, tol);
                            split(pt, v, mid, t2, qm, q1, depth + 1, tol);
                        } else {
                            v.push(q1);
                        }
                    }
                    let n = max(2.0, (delta / 0.2).ceil());
                    v.push(pt(p.s0));
                    let mut k = 0.0;
                    while k < n {
                        let s = p.s0 + ((p.s1 - p.s0) * k) / n;
                        let t2 = p.s0 + ((p.s1 - p.s0) * (k + 1.0)) / n;
                        split(&pt, &mut v, s, t2, pt(s), pt(t2), 0, tol);
                        k += 1.0;
                    }
                    if let Some(rec) = spirals.iter_mut().find(|x| x.piece == pi) {
                        if side == "left" {
                            rec.left = v.len().saturating_sub(1);
                        } else {
                            rec.right = v.len().saturating_sub(1);
                        }
                    }
                }
            }
            *corners = corners.saturating_add(v.len().saturating_sub(1));
            chains.push(v);
        }
        // join the pieces: smooth where the alignment is, mitred at an angle point
        let mut trimmed = vec![0.0f64; chains.len()];
        for i in 1..pieces.len() {
            let Some(p) = pieces.get(i - 1) else { continue };
            let Some(q) = pieces.get(i) else { continue };
            let end = own(p, p.s1);
            let start = own(q, q.s0);
            let bend = (start.dir - end.dir).jsin().jatan2((start.dir - end.dir).jcos());
            if bend.abs() < 1e-6 || d == 0.0 {
                continue;
            }
            let sta = q.e.sta() + q.s0;
            if !matches!(p.e, Element::Line { .. }) || !matches!(q.e, Element::Line { .. }) || bend.abs() > (170.0 * PI) / 180.0 {
                return Err(crate::jo! { "ok" => false, "code" => "kink", "sta" => sta });
            }
            let cut = d.abs() * (bend.abs() / 2.0).jtan();
            if d * bend > 0.0 {
                trimmed[i - 1] += cut;
                trimmed[i] += cut;
                let tprev = trimmed.get(i - 1).copied().unwrap_or(0.0);
                if tprev >= p.s1 - p.s0 - 1e-9 || cut >= q.s1 - q.s0 - 1e-9 {
                    return Err(crate::jo! { "ok" => false, "code" => "tight", "side" => side, "sta" => sta });
                }
            }
            let n1 = P2 { x: -end.dir.jsin(), y: end.dir.jcos() };
            let n2 = P2 { x: -start.dir.jsin(), y: start.dir.jcos() };
            let k = d / (1.0 + n1.x * n2.x + n1.y * n2.y);
            let m = Vtx { x: start.x + (n1.x + n2.x) * k, y: start.y + (n1.y + n2.y) * k, b: 0.0 };
            if let Some(ch) = chains.get_mut(i - 1) {
                if let Some(last) = ch.last_mut() {
                    *last = m;
                }
            }
            if let Some(ch) = chains.get_mut(i) {
                if let Some(first) = ch.first_mut() {
                    *first = m;
                }
            }
        }
        let mut out: Vec<Vtx> = Vec::new();
        for v in &chains {
            if let Some(first) = v.first() {
                if let Some(last) = out.last() {
                    if hypot(last.x - first.x, last.y - first.y) < 1e-6 {
                        out.pop();
                    }
                }
            }
            out.extend(v.iter().copied());
        }
        Ok(out)
    };
    let r_side = match side_line("right", -right, &mut corners, &mut spirals) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let l_side = match side_line("left", left, &mut corners, &mut spirals) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let mut back: Vec<Vtx> = Vec::new();
    let mut k = l_side.len();
    while k > 0 {
        k = k.saturating_sub(1);
        let q = l_side.get(k).copied().unwrap_or(Vtx { x: 0.0, y: 0.0, b: 0.0 });
        let b = if k > 0 { -l_side.get(k - 1).map_or(0.0, |p| p.b) } else { 0.0 };
        back.push(Vtx { x: q.x, y: q.y, b });
    }
    let all: Vec<Corner> = r_side.iter().chain(back.iter()).map(|q| vtx_to_corner(*q)).collect();
    if all.len() > MAX_CORNERS || corners > MAX_CORNERS * 4 {
        return crate::jo! { "ok" => false, "code" => "corners", "n" => all.len(), "max" => MAX_CORNERS };
    }
    let area = signed_parcel_area(&all);
    if !(area > 0.0) || crosses(&flatten_outline(&all, max((left + right) / 20.0, 1e-3))) {
        return no("cross");
    }
    let sp: Vec<Value> = spirals.iter().map(|s| crate::jo! { "sta" => s.sta, "left" => s.left, "right" => s.right }).collect();
    crate::jo! { "ok" => true, "pts" => all, "spirals" => sp, "sta0" => a, "sta1" => b, "area" => area }
}

// ------------------------------------------------------------------ corners and sides, joined parcels (0.16 MW.1061)

/// An edge of a ring: from `a` to `b` with the course's bulge `bu` (0 = straight).
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub a: P2,
    pub b: P2,
    pub bu: f64,
}
impl J for Edge {
    fn j(&self) -> Value {
        crate::jo! { "a" => self.a, "b" => self.b, "bu" => self.bu }
    }
}
fn near_xy(ax: f64, ay: f64, bx: f64, by: f64, tol: f64) -> bool {
    hypot(ax - bx, ay - by) <= tol
}
fn near_p(p: &impl XY, q: &impl XY) -> bool {
    near_xy(p.x(), p.y(), q.x(), q.y(), EDIT_TOL)
}
/// The same outline run the other way round from the same first corner.
fn reverse_ring(pts: &[Corner]) -> Vec<Corner> {
    let n = pts.len();
    if n == 0 {
        return Vec::new();
    }
    (0..n)
        .map(|k| {
            let p = pts.get((n.wrapping_sub(k)) % n).copied().unwrap_or_default();
            let prev = pts.get((n.wrapping_sub(k).wrapping_sub(1).wrapping_add(n)) % n).copied().unwrap_or_default();
            let b = -prev.bulge().unwrap_or(0.0);
            Corner { x: p.x, y: p.y, b: (b != 0.0 && !b.is_nan()).then_some(b) }
        })
        .collect()
}
fn edges_of(pts: &[Corner]) -> Vec<Edge> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let p = pts.get(i).copied().unwrap_or_default();
            let q = pts.get((i + 1) % n).copied().unwrap_or_default();
            Edge { a: P2 { x: p.x, y: p.y }, b: P2 { x: q.x, y: q.y }, bu: p.bulge().unwrap_or(0.0) }
        })
        .collect()
}
fn edge_length(e: &Edge) -> f64 {
    if e.bu != 0.0 && !e.bu.is_nan() { arc_of_p2(e.a, e.b, e.bu).l } else { hypot(e.b.x - e.a.x, e.b.y - e.a.y) }
}
/// How far along edge `e` the point nearest to p lies (not limited to the edge).
fn param_of(e: &Edge, p: &impl XY) -> f64 {
    if e.bu == 0.0 || e.bu.is_nan() {
        let dx = e.b.x - e.a.x;
        let dy = e.b.y - e.a.y;
        let h = hypot(dx, dy);
        let len = if h == 0.0 { 1e-12 } else { h };
        return ((p.x() - e.a.x) * dx + (p.y() - e.a.y) * dy) / len;
    }
    let c = arc_of_p2(e.a, e.b, e.bu);
    let a = (p.y() - c.c.y).jatan2(p.x() - c.c.x);
    let a0 = (e.a.y - c.c.y).jatan2(e.a.x - c.c.x);
    wrap(c.turn * (a - a0)) * c.r
}
/// The point at `s` along edge `e`.
fn point_along(e: &Edge, s: f64) -> P2 {
    if e.bu == 0.0 || e.bu.is_nan() {
        let l = edge_length(e);
        let len = if l == 0.0 { 1e-12 } else { l };
        return P2 { x: e.a.x + ((e.b.x - e.a.x) * s) / len, y: e.a.y + ((e.b.y - e.a.y) * s) / len };
    }
    let c = arc_of_p2(e.a, e.b, e.bu);
    let g = (e.a.y - c.c.y).jatan2(e.a.x - c.c.x) + (c.turn * s) / c.r;
    P2 { x: c.c.x + c.r * g.jcos(), y: c.c.y + c.r * g.jsin() }
}
/// The distance along edge `e` of point p when p lies on the edge, further than `tol` from both ends.
fn along(e: &Edge, p: &impl XY, tol: f64) -> Option<f64> {
    let len = edge_length(e);
    if e.bu == 0.0 || e.bu.is_nan() {
        let dx = e.b.x - e.a.x;
        let dy = e.b.y - e.a.y;
        let h = hypot(dx, dy);
        let l = if h == 0.0 { 1e-12 } else { h };
        let s = ((p.x() - e.a.x) * dx + (p.y() - e.a.y) * dy) / l;
        return (s > tol && s < len - tol && ((p.x() - e.a.x) * dy - (p.y() - e.a.y) * dx).abs() / l <= tol).then_some(s);
    }
    let c = arc_of_p2(e.a, e.b, e.bu);
    if (hypot(p.x() - c.c.x, p.y() - c.c.y) - c.r).abs() > tol {
        return None;
    }
    let s = param_of(e, p);
    (s > tol && s < len - tol).then_some(s)
}
/// Edge `e` cut at the lengths `ss` (sorted, strictly inside).
fn cut_edge(e: &Edge, ss: &[f64]) -> Vec<Edge> {
    if ss.is_empty() {
        return vec![*e];
    }
    let len = edge_length(e);
    let mut cuts: Vec<f64> = Vec::with_capacity(ss.len() + 2);
    cuts.push(0.0);
    cuts.extend(ss.iter().copied());
    cuts.push(len);
    let pts: Vec<P2> = cuts
        .iter()
        .enumerate()
        .map(|(k, s)| {
            if k == 0 {
                e.a
            } else if k + 1 == cuts.len() {
                e.b
            } else {
                point_along(e, *s)
            }
        })
        .collect();
    let c = (e.bu != 0.0 && !e.bu.is_nan()).then(|| arc_of_p2(e.a, e.b, e.bu));
    (0..pts.len().saturating_sub(1))
        .map(|k| {
            let a = pts.get(k).copied().unwrap_or_default();
            let b = pts.get(k + 1).copied().unwrap_or_default();
            let bu = match c {
                Some(c) => {
                    let d0 = cuts.get(k).copied().unwrap_or(0.0);
                    let d1 = cuts.get(k + 1).copied().unwrap_or(0.0);
                    c.turn * ((d1 - d0) / c.r / 4.0).jtan()
                }
                None => 0.0,
            };
            Edge { a, b, bu }
        })
        .collect()
}
/// Every edge cut at the points of `verts` that lie on it.
fn split_at(edges: &[Edge], verts: &[impl XY], tol: f64) -> Vec<Edge> {
    let mut out = Vec::new();
    for e in edges {
        let mut sorted: Vec<f64> = verts.iter().filter_map(|v| along(e, v, tol)).collect();
        sorted.sort_by(|u, v| u.partial_cmp(v).unwrap_or(Ordering::Equal));
        let ss: Vec<f64> = sorted
            .iter()
            .enumerate()
            .filter(|(i, s)| *i == 0 || **s - sorted.get(i.wrapping_sub(1)).copied().unwrap_or(0.0) > tol)
            .map(|(_, s)| *s)
            .collect();
        out.extend(cut_edge(e, &ss));
    }
    out
}
/// Drop corners where two straight sides run on in one line (never corner 0, the point of beginning).
fn tidy_ring(pts: &[Corner]) -> Vec<Corner> {
    let mut out: Vec<Corner> = pts.to_vec();
    let mut i = out.len() as isize - 1;
    while i >= 1 && out.len() > 3 {
        let idx = i as usize;
        let n = out.len();
        let a = out.get(idx - 1).copied().unwrap_or_default();
        let p = out.get(idx).copied().unwrap_or_default();
        let q = out.get((idx + 1) % n).copied().unwrap_or_default();
        if a.bulge().is_none() && p.bulge().is_none() {
            let ux = p.x - a.x;
            let uy = p.y - a.y;
            let vx = q.x - p.x;
            let vy = q.y - p.y;
            let lu = hypot(ux, uy);
            let lv = hypot(vx, vy);
            if lu > 0.0 && lv > 0.0 && (ux * vy - uy * vx).abs() / lu <= EDIT_TOL && ux * vx + uy * vy > 0.0 {
                out.remove(idx);
            }
        }
        i -= 1;
    }
    out
}
fn sag_of(pts: &[Corner]) -> f64 {
    let a = parcel_area(pts);
    let s = if a == 0.0 || a.is_nan() { 1.0 } else { a };
    max(ROW_TOL, s.sqrt() / 200.0)
}
/// The new outline of an edit is good when its sides do not cross and it still runs the same way round.
fn sound(was: &[Corner], now: &[Corner]) -> Option<&'static str> {
    let a0 = signed_parcel_area(was);
    let a1 = signed_parcel_area(now);
    if !(a0 * a1 > 0.0) {
        return Some("cross");
    }
    crosses(&flatten_outline(now, sag_of(now))).then_some("cross")
}
/// The edited parcel: the given fields, the new outline, the point of beginning dropped when asked.
fn edited(parcel: &Parcel, pts: &[Corner], drop_pob: bool) -> Parcel {
    Parcel {
        id: parcel.id.clone(),
        name: parcel.name.clone(),
        pts: out_of(pts),
        pob: if parcel.pob.is_some() && !drop_pob { parcel.pob.clone() } else { None },
        style: parcel.style.clone(),
        es: parcel.es.clone(),
        existing: parcel.existing,
        members: parcel.members.clone(),
    }
}
fn why(w: &'static str) -> Value {
    crate::jo! { "ok" => false, "why" => w }
}
fn joined(parcel: &Parcel) -> bool {
    parcel.members.as_ref().is_some_and(|m| !m.is_empty())
}
/// `addCorner(parcel, side, at)`: a corner on side `side` at `at` (a distance, or a point near the side).
pub fn add_corner(parcel: &Parcel, side: i64, at: &Value) -> Value {
    if joined(parcel) {
        return why("joined");
    }
    let pts = &parcel.pts;
    if pts.len() < 2 {
        return why("few");
    }
    if side < 0 || side as usize >= pts.len() {
        return why("side");
    }
    if pts.len() >= MAX_CORNERS {
        return why("corners");
    }
    let sides = edges_of(pts);
    let Some(e) = sides.get(side as usize).copied() else {
        return why("side");
    };
    let len = edge_length(&e);
    let s = match at {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        _ => {
            let x = fin(at.get("x"));
            let y = fin(at.get("y"));
            match (x, y) {
                (Some(x), Some(y)) => param_of(&e, &P2 { x, y }),
                _ => f64::NAN,
            }
        }
    };
    if !s.is_finite() {
        return why("at");
    }
    if !(s > EDIT_TOL && s < len - EDIT_TOL) {
        return why("end");
    }
    let cut = cut_edge(&e, &[s]);
    let (Some(h1), Some(h2)) = (cut.first().copied(), cut.get(1).copied()) else {
        return why("end");
    };
    let mut out = pts.clone();
    if let Some(o) = out.get_mut(side as usize) {
        o.b = (h1.bu != 0.0 && !h1.bu.is_nan()).then_some(h1.bu);
    }
    let nb = (h2.bu != 0.0 && !h2.bu.is_nan()).then_some(h2.bu);
    out.insert((side as usize).saturating_add(1), Corner { x: h2.a.x, y: h2.a.y, b: nb });
    crate::jo! { "ok" => true, "parcel" => edited(parcel, &out, false), "index" => side.saturating_add(1) }
}
/// `removeCorner(parcel, i)`: corner `i` taken out; its two sides become one straight side.
pub fn remove_corner(parcel: &Parcel, i: i64) -> Value {
    if joined(parcel) {
        return why("joined");
    }
    let pts = &parcel.pts;
    if i < 0 || i as usize >= pts.len() {
        return why("corner");
    }
    if pts.len() <= 3 {
        return why("few");
    }
    let idx = i as usize;
    let mut out = pts.clone();
    let prev = (idx + out.len() - 1) % out.len();
    if let Some(o) = out.get_mut(prev) {
        o.b = None;
    }
    out.remove(idx);
    if let Some(bad) = sound(pts, &out) {
        return why(bad);
    }
    crate::jo! { "ok" => true, "parcel" => edited(parcel, &out, i == 0), "pobMoved" => i == 0 }
}
/// `removeSide(parcel, side)`: the two sides beside it are run on to where they meet (straight neighbors only).
pub fn remove_side(parcel: &Parcel, side: i64) -> Value {
    if joined(parcel) {
        return why("joined");
    }
    let pts = &parcel.pts;
    if side < 0 || side as usize >= pts.len() {
        return why("side");
    }
    let n = pts.len();
    if n <= 3 {
        return why("few");
    }
    let si = side as usize;
    let ia = (si + n - 1) % n;
    let ib = si;
    let ic = (si + 1) % n;
    let id = (si + 2) % n;
    let (A, B, C, D) = (
        pts.get(ia).copied().unwrap_or_default(),
        pts.get(ib).copied().unwrap_or_default(),
        pts.get(ic).copied().unwrap_or_default(),
        pts.get(id).copied().unwrap_or_default(),
    );
    if A.bulge().is_some() || C.bulge().is_some() {
        return why("curved");
    }
    let ux = B.x - A.x;
    let uy = B.y - A.y;
    let vx = D.x - C.x;
    let vy = D.y - C.y;
    let lu = hypot(ux, uy);
    let lv = hypot(vx, vy);
    let den = ux * vy - uy * vx;
    if !(lu > 0.0 && lv > 0.0) || den.abs() <= 1e-9 * lu * lv {
        return why("parallel");
    }
    let t = ((C.x - A.x) * vy - (C.y - A.y) * vx) / den;
    let u = ((C.x - A.x) * uy - (C.y - A.y) * ux) / den;
    if t < 1.0 - EDIT_TOL / lu || u > EDIT_TOL / lv {
        return why("behind");
    }
    let x = A.x + t * ux;
    let y = A.y + t * uy;
    let mut out = pts.clone();
    let (keep, drop) = if ic == 0 { (ic, ib) } else { (ib, ic) };
    if let Some(o) = out.get_mut(keep) {
        *o = Corner { x, y, b: None };
    }
    out.remove(drop);
    if let Some(bad) = sound(pts, &out) {
        return why(bad);
    }
    let moved = keep == 0;
    crate::jo! { "ok" => true, "parcel" => edited(parcel, &out, moved), "pobMoved" => moved }
}
/// The side nearest to point p: `{ side, dist, s, at }` | None.
pub fn nearest_side(pts: &[Corner], p: &impl XY) -> Option<Value> {
    let mut best: Option<(usize, f64, f64, P2)> = None;
    for (side, e) in edges_of(pts).iter().enumerate() {
        let len = edge_length(e);
        let mut s = max(0.0, min(len, param_of(e, p)));
        if e.bu != 0.0 && !e.bu.is_nan() {
            let c = arc_of_p2(e.a, e.b, e.bu);
            let raw = param_of(e, p);
            if raw > len {
                s = if raw - len < (c.r * TAU - len) / 2.0 { len } else { 0.0 };
            }
        }
        let at = point_along(e, s);
        let dist = hypot(at.x - p.x(), at.y - p.y());
        if best.as_ref().is_none_or(|b| dist < b.1) {
            best = Some((side, dist, s, at));
        }
    }
    best.map(|(side, dist, s, at)| crate::jo! { "side" => side, "dist" => dist, "s" => s, "at" => at })
}
/// The corner nearest to point p: `{ i, dist }` | None.
pub fn nearest_corner(pts: &[Corner], p: &impl XY) -> Option<Value> {
    let mut best: Option<(usize, f64)> = None;
    for (i, q) in pts.iter().enumerate() {
        let dist = hypot(q.x - p.x(), q.y - p.y());
        if best.as_ref().is_none_or(|b| dist < b.1) {
            best = Some((i, dist));
        }
    }
    best.map(|(i, dist)| crate::jo! { "i" => i, "dist" => dist })
}

// ---- joined parcels

enum JoinOutcome {
    Ok(Vec<Corner>),
    Why(&'static str),
}
/// Two outlines (both counter-clockwise) run into one along the sides they share.
fn join_rings(a: &[Corner], b: &[Corner]) -> JoinOutcome {
    let ea0 = edges_of(a);
    let eb0 = edges_of(b);
    let ea = split_at(&ea0, b, EDIT_TOL);
    let eb = split_at(&eb0, a, EDIT_TOL);
    let mut shared_a = vec![false; ea.len()];
    let mut shared_b = vec![false; eb.len()];
    for (i, e) in ea.iter().enumerate() {
        for (j, f) in eb.iter().enumerate() {
            if shared_b.get(j).copied().unwrap_or(false) || shared_a.get(i).copied().unwrap_or(false) {
                continue;
            }
            if !near_p(&e.a, &f.b) || !near_p(&e.b, &f.a) {
                continue;
            }
            if (e.bu + f.bu).abs() > 1e-6 {
                continue;
            }
            if let Some(s) = shared_a.get_mut(i) {
                *s = true;
            }
            if let Some(s) = shared_b.get_mut(j) {
                *s = true;
            }
        }
    }
    let any_shared = shared_a.iter().any(|s| *s) || shared_b.iter().any(|s| *s);
    if !any_shared {
        return JoinOutcome::Why("apart");
    }
    let mut left: Vec<Edge> = ea
        .iter()
        .enumerate()
        .filter(|(i, _)| !shared_a.get(*i).copied().unwrap_or(false))
        .map(|(_, e)| *e)
        .chain(eb.iter().enumerate().filter(|(j, _)| !shared_b.get(*j).copied().unwrap_or(false)).map(|(_, e)| *e))
        .collect();
    if left.is_empty() {
        return JoinOutcome::Why("overlap");
    }
    let mut verts: Vec<P2> = Vec::new();
    let mut vid = |p: &P2| -> usize {
        if let Some(k) = verts.iter().position(|q| near_p(p, q)) {
            return k;
        }
        let k = verts.len();
        verts.push(*p);
        k
    };
    struct WEdge {
        a: P2,
        b: P2,
        bu: f64,
        i: usize,
        j: usize,
    }
    let es: Vec<WEdge> = left
        .drain(..)
        .map(|e| {
            let i = vid(&e.a);
            let j = vid(&e.b);
            WEdge { a: e.a, b: e.b, bu: e.bu, i, j }
        })
        .collect();
    let mut outs: Vec<Vec<usize>> = vec![Vec::new(); verts.len()];
    for (k, e) in es.iter().enumerate() {
        if let Some(list) = outs.get_mut(e.i) {
            list.push(k);
        }
    }
    if outs.iter().any(|l| l.len() > 1) {
        return JoinOutcome::Why("touch");
    }
    let Some(first_a) = a.first() else {
        return JoinOutcome::Why("apart");
    };
    let start = es.iter().position(|e| near_p(&e.a, first_a)).unwrap_or(0);
    let mut ring: Vec<usize> = Vec::new();
    let mut cur = Some(start);
    let mut end_at_start = false;
    while let Some(ci) = cur {
        ring.push(ci);
        let Some(e) = es.get(ci) else {
            cur = None;
            break;
        };
        let next = outs.get(e.j).and_then(|l| l.first().copied());
        match next {
            None => {
                cur = None;
                end_at_start = false;
                break;
            }
            Some(n) => {
                if n == start {
                    cur = Some(n);
                    end_at_start = true;
                    break;
                }
                if ring.len() > es.len() {
                    end_at_start = false;
                    break;
                }
                cur = Some(n);
            }
        }
    }
    if !end_at_start {
        return JoinOutcome::Why("hole");
    }
    if ring.len() < es.len() {
        return JoinOutcome::Why("hole");
    }
    let raw: Vec<Corner> = ring
        .iter()
        .filter_map(|k| es.get(*k))
        .map(|x| Corner { x: x.a.x, y: x.a.y, b: (x.bu != 0.0 && !x.bu.is_nan()).then_some(x.bu) })
        .collect();
    let pts = tidy_ring(&raw);
    let sum = parcel_area(a) + parcel_area(b);
    let got = signed_parcel_area(&pts);
    if !(got > 0.0) || (got - sum).abs() > 1e-6 * sum + 1e-6 || crosses(&flatten_outline(&pts, sag_of(&pts))) {
        return JoinOutcome::Why("overlap");
    }
    JoinOutcome::Ok(pts)
}
fn shared_prefix(names: &[String]) -> Option<Vec<SplitNumber>> {
    let s: Option<Vec<SplitNumber>> = names.iter().map(|n| split_number(n)).collect();
    let s = s?;
    let first = s.first()?;
    s.iter().all(|x| x.prefix == first.prefix).then_some(s)
}
/// `joinParcels(list)`: join parcels that share boundary runs into one, keeping them as its members.
pub fn join_parcels(list: &[Value]) -> Value {
    if list.len() < 2 {
        return why("few");
    }
    let ps: Vec<Option<Parcel>> = list.iter().map(clean_parcel).collect();
    if ps.iter().any(|p| p.as_ref().is_none_or(|q| q.pts.len() < 3)) {
        return why("bad");
    }
    let mut flat: Vec<Value> = Vec::new();
    for p in &ps {
        let Some(p) = p else { return why("bad") };
        if let Some(m) = &p.members {
            for mm in m {
                flat.push(mm.j());
            }
        } else {
            flat.push(p.j());
        }
    }
    if flat.len() > MAX_MEMBERS {
        return why("many");
    }
    let ccw = |p: &Parcel| -> Vec<Corner> { if signed_parcel_area(&p.pts) > 0.0 { p.pts.clone() } else { reverse_ring(&p.pts) } };
    let Some(first) = ps.first().and_then(|p| p.as_ref()) else {
        return why("bad");
    };
    let first_ccw = signed_parcel_area(&first.pts) > 0.0;
    let mut acc = ccw(first);
    let mut rest: Vec<Vec<Corner>> = ps.iter().skip(1).filter_map(|p| p.as_ref()).map(ccw).collect();
    while !rest.is_empty() {
        let mut hit: Option<usize> = None;
        for (k, r) in rest.iter().enumerate() {
            match join_rings(&acc, r) {
                JoinOutcome::Ok(pts) => {
                    acc = pts;
                    hit = Some(k);
                    break;
                }
                JoinOutcome::Why("apart") => continue,
                JoinOutcome::Why(w) => return why(w),
            }
        }
        let Some(h) = hit else {
            return why("apart");
        };
        rest.remove(h);
    }
    let pts = if first_ccw { acc } else { reverse_ring(&acc) };
    let names: Vec<String> = ps.iter().filter_map(|p| p.as_ref().map(|q| q.name.clone())).collect();
    let name = match shared_prefix(&names) {
        Some(s) => {
            let mut m = 0usize;
            for (i, x) in s.iter().enumerate() {
                if let Some(cur) = s.get(m) {
                    if x.n < cur.n {
                        m = i;
                    }
                }
            }
            names.get(m).cloned().unwrap_or_default()
        }
        None => {
            let joined = names.join(" + ");
            slice16(&joined, 120)
        }
    };
    let mut parcel = Obj::new().set("id", Value::Null).set("name", name).set("pts", out_of(&pts));
    if let Some(st) = first.style.as_ref() {
        parcel = parcel.set("style", st);
    }
    if let Some(es) = first.es.as_ref() {
        parcel = parcel.set("es", es);
    }
    if first.existing {
        parcel = parcel.set("existing", true);
    }
    let parcel = parcel.set("members", flat).done();
    crate::jo! { "ok" => true, "parcel" => parcel }
}
/// `takeApart(parcel)`: a joined parcel's members, as they were joined.
pub fn take_apart(parcel: &Parcel) -> Value {
    match &parcel.members {
        Some(m) if m.len() >= 2 => crate::jo! { "ok" => true, "parcels" => m },
        _ => why("single"),
    }
}
/// `memberLines(parcel)`: the lines between a joined parcel's members that are not on its outer outline.
pub fn member_lines(parcel: &Parcel) -> Vec<Edge> {
    let Some(members) = &parcel.members else {
        return Vec::new();
    };
    if members.is_empty() {
        return Vec::new();
    }
    let mut all: Vec<Corner> = Vec::new();
    for m in members {
        all.extend(m.pts.iter().copied());
    }
    let outer = edges_of(&parcel.pts);
    let mut verts: Vec<Corner> = all;
    verts.extend(parcel.pts.iter().copied());
    let on_outer = |p: &P2| -> bool { outer.iter().any(|e| near_p(p, &e.a) || near_p(p, &e.b) || along(e, p, EDIT_TOL).is_some()) };
    let mut seen: Vec<(i64, i64, i64, i64)> = Vec::new();
    let mut out: Vec<Edge> = Vec::new();
    for m in members {
        let edges = edges_of(&m.pts);
        for e in split_at(&edges, &verts, EDIT_TOL) {
            let mid = point_along(&e, edge_length(&e) / 2.0);
            if on_outer(&mid) {
                continue;
            }
            let kx1 = round(e.a.x / EDIT_TOL) as i64;
            let ky1 = round(e.a.y / EDIT_TOL) as i64;
            let kx2 = round(e.b.x / EDIT_TOL) as i64;
            let ky2 = round(e.b.y / EDIT_TOL) as i64;
            let p1 = (kx1, ky1);
            let p2 = (kx2, ky2);
            let k = if p1 <= p2 { (p1.0, p1.1, p2.0, p2.1) } else { (p2.0, p2.1, p1.0, p1.1) };
            if seen.contains(&k) {
                continue;
            }
            seen.push(k);
            out.push(e);
        }
    }
    out
}
/// `labelLength(v, units)`: a length as the plan labels and the course table write it.
pub fn label_length(v: f64, units: &str) -> String {
    format!("{}{}", fixed(v, 2), if units != "m" { "'" } else { " m" })
}

// ------------------------------------------------------------------ the legal description

fn len_word(units: &str) -> String {
    t(if units == "m" { "pc.lw.m" } else { "pc.lw.ft" }, &[])
}
/// `areaWords(a, units)`.
pub fn area_words(a: f64, units: &str) -> String {
    if units == "m" {
        tr!("pc.area.m", a = grouped(a, 0), ha = fixed(a / 10000.0, 4))
    } else {
        tr!("pc.area.ft", a = grouped(a, 0), ac = fixed(a / 43560.0, 3))
    }
}
/// `legalDescription(parcel, { units, pob })`.
pub fn legal_description(parcel: &Parcel, units: &str, pob: Option<&str>) -> String {
    let pts = &parcel.pts;
    let cs = courses(pts);
    let lw = len_word(units);
    let d = |v: f64| format!("{} {}", fixed(v, 2), lw);
    let p0 = pts.first().copied().unwrap_or(Corner { x: f64::NAN, y: f64::NAN, b: None });
    let start = match pob.filter(|p| !p.is_empty()) {
        Some(p) => p.to_string(),
        None => tr!("pc.pob.at", n = fixed(p0.y, 3), e = fixed(p0.x, 3)),
    };
    let nc = cs.len();
    let mut lines = vec![parcel.name.clone(), String::new(), format!("{};", tr!("pc.begin", at = start))];
    for (i, c) in cs.iter().enumerate() {
        let last = i + 1 == nc;
        let s = match c {
            Course::Line { dir, dist, .. } => tr!("pc.call.line", b = bearing(*dir), d = d(*dist)),
            Course::Curve { a, .. } => tr!(
                if a.turn > 0.0 { "pc.call.left" } else { "pc.call.right" },
                r = d(a.r),
                l = d(a.l),
                delta = dms((a.delta * 180.0) / PI),
                cb = bearing(a.chord_dir),
                cd = d(a.chord)
            ),
        };
        lines.push(format!("{}{}", tr!("pc.thence", call = s), if last { format!(" {}.", t("pc.to.pob", &[])) } else { ";".into() }));
    }
    lines.push(String::new());
    lines.push(tr!("pc.containing", area = area_words(parcel_area(pts), units)));
    lines.join("\n")
}

// ------------------------------------------------------------------ plan labels

fn signed_area(pts: &[Corner]) -> f64 {
    let n = pts.len();
    let mut a = 0.0;
    for i in 0..n {
        let p = pts.get(i).copied().unwrap_or_default();
        let q = pts.get((i + 1) % n).copied().unwrap_or_default();
        a += p.x * q.y - q.x * p.y;
    }
    a / 2.0
}
/// `centroid(pts)`.
pub fn centroid(pts: &[Corner]) -> P2 {
    let a = signed_area(pts);
    let n = pts.len();
    if a.abs() < 1e-12 {
        return P2 { x: pts.iter().fold(0.0, |m, p| m + p.x) / n as f64, y: pts.iter().fold(0.0, |m, p| m + p.y) / n as f64 };
    }
    let (mut cx, mut cy) = (0.0, 0.0);
    for i in 0..n {
        let p = pts.get(i).copied().unwrap_or_default();
        let q = pts.get((i + 1) % n).copied().unwrap_or_default();
        let k = p.x * q.y - q.x * p.y;
        cx += (p.x + q.x) * k;
        cy += (p.y + q.y) * k;
    }
    P2 { x: cx / (6.0 * a), y: cy / (6.0 * a) }
}

/// `parcelLabels(parcel, { units, unitPerMm })` → scene items (JSON, as scene.js reads them).
pub fn parcel_labels(parcel: &Parcel, units: &str, unit_per_mm: f64) -> Vec<Value> {
    let mut items = Vec::new();
    let pts = &parcel.pts;
    let cs = courses(pts);
    let u = unit_of(units);
    let ft = units != "m";
    let len = |v: f64| label_length(v, units);
    let ccw = signed_area(pts) > 0.0;
    for c in &cs {
        match c {
            Course::Line { from, to, .. } => items.push(crate::jo! { "layer" => "V-PROP", "kind" => "poly", "pts" => vec![*from, *to] }),
            Course::Curve { from, to, a } => {
                let a0 = (from.y - a.c.y).jatan2(from.x - a.c.x);
                let a1 = (to.y - a.c.y).jatan2(to.x - a.c.x);
                items.push(crate::jo! { "layer" => "V-PROP", "kind" => "arc", "c" => a.c, "r" => a.r, "a0" => if a.turn > 0.0 { a0 } else { a1 }, "a1" => if a.turn > 0.0 { a1 } else { a0 } });
            }
        }
        let (mid, dir) = match c {
            Course::Line { from, to, dir, .. } => (P2 { x: (from.x + to.x) / 2.0, y: (from.y + to.y) / 2.0 }, *dir),
            Course::Curve { from, a, .. } => {
                let am = (from.y - a.c.y).jatan2(from.x - a.c.x) + (a.turn * a.delta) / 2.0;
                (P2 { x: a.c.x + a.r * am.jcos(), y: a.c.y + a.r * am.jsin() }, am + (a.turn * PI) / 2.0)
            }
        };
        let out = dir + if ccw { -PI / 2.0 } else { PI / 2.0 };
        let off = 1.6 * unit_per_mm;
        let mut rot = dir;
        if rot.jcos() < -1e-9 || (rot.jcos().abs() <= 1e-9 && rot.jsin() < 0.0) {
            rot += PI;
        }
        let text = match c {
            Course::Line { dir, dist, .. } => format!("{}  {}", bearing(*dir), len(*dist)),
            Course::Curve { a, .. } => format!("R={}  L={}  Delta={}", len(a.r), len(a.l), dms((a.delta * 180.0) / PI)),
        };
        items.push(crate::jo! {
            "layer" => "V-PROP-TEXT", "kind" => "text", "x" => mid.x + out.jcos() * off, "y" => mid.y + out.jsin() * off, "rot" => rot,
            "mm" => 1.6, "align" => "center", "middle" => true, "text" => text,
        });
    }
    let ctr = centroid(pts);
    let a = parcel_area(pts);
    items.push(crate::jo! {
        "layer" => "V-PROP-TEXT", "kind" => "text", "x" => ctr.x, "y" => ctr.y + 1.6 * unit_per_mm, "rot" => 0.0, "mm" => 2.2,
        "align" => "center", "middle" => true, "text" => parcel.name, "mask" => true,
    });
    let area_t = format!(
        "{} {}  {}",
        grouped(a, 0),
        u.area,
        if ft { format!("{} ac", fixed(a / 43560.0, 3)) } else { format!("{} ha", fixed(a / 10000.0, 4)) }
    );
    items.push(crate::jo! {
        "layer" => "V-PROP-TEXT", "kind" => "text", "x" => ctr.x, "y" => ctr.y - 1.6 * unit_per_mm, "rot" => 0.0, "mm" => 1.8,
        "align" => "center", "middle" => true, "text" => area_t, "mask" => true,
    });
    if let Some(members) = parcel.members.as_ref().filter(|m| !m.is_empty()) {
        // a joined parcel (0.16 MW.1061): the count, the lines between the members (dashed, half weight) and each member's own name
        items.push(crate::jo! {
            "layer" => "V-PROP-TEXT", "kind" => "text", "x" => ctr.x, "y" => ctr.y - 4.2 * unit_per_mm, "rot" => 0.0, "mm" => 1.8,
            "align" => "center", "middle" => true, "text" => tr!("pc.joined.count", n = members.len()), "mask" => true,
        });
        for e in member_lines(parcel) {
            if e.bu != 0.0 && !e.bu.is_nan() {
                let c = arc_of_p2(e.a, e.b, e.bu);
                let a0 = (e.a.y - c.c.y).jatan2(e.a.x - c.c.x);
                let a1 = (e.b.y - c.c.y).jatan2(e.b.x - c.c.x);
                items.push(crate::jo! {
                    "layer" => "V-PROP", "kind" => "arc", "c" => c.c, "r" => c.r,
                    "a0" => if c.turn > 0.0 { a0 } else { a1 }, "a1" => if c.turn > 0.0 { a1 } else { a0 },
                    "inner" => true, "dashed" => true, "dash" => vec![3i32, 2i32],
                });
            } else {
                items.push(crate::jo! {
                    "layer" => "V-PROP", "kind" => "poly", "pts" => vec![e.a, e.b], "inner" => true, "dashed" => true,
                    "dash" => vec![3i32, 2i32],
                });
            }
        }
        for m in members {
            let q = centroid(&m.pts);
            items.push(crate::jo! {
                "layer" => "V-PROP-TEXT", "kind" => "text", "x" => q.x, "y" => q.y, "rot" => 0.0, "mm" => 1.3,
                "align" => "center", "middle" => true, "text" => m.name, "mask" => true, "member" => true,
            });
        }
    }
    items
}
