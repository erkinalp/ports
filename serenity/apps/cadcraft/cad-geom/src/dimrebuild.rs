//! dim-rebuild.js (CadCraft 0.14.0, MW.155): find the dimensions that lie in a drawing as loose pieces: lines, arrow
//! heads and numbers, as a PDF import or EXPLODE leaves them. It only reads; the command (DIMREBUILD) is what changes
//! a drawing, after the person has checked the list.
//!
//! ```text
//! find_dimensions(entities, exo_per_exe) → { finds, scale, stats }
//!   find = { kind: linear | aligned | radius | diameter | angular, p1, p2?, c?, loc, rot?, value, measured, ratio, text,
//!            pieces: [ids], doubt: none | units | value | shared | no-ext | far-text, text_id, text_height, comma,
//!            feet, prefix }
//!   exo_per_exe: the dimension style's offset ÷ extension (used when no object point shows where a line started)
//! ```
//!
//! How it reads: a number is a text that is one number. An end mark is a narrow filled triangle, a short stroke across
//! a line end, or a small filled dot. Marks on one straight carrier are paired with their neighbours; a number beside
//! the middle of a pair makes it a dimension. A number with R or a diameter sign and one mark whose tip is on a circle
//! makes a radius or diameter. An arc with a head at each end along it and a number with a degree sign by its middle makes an
//! angular dimension (degrees only; MW.1139). Ordinate dimensions (the tree has no ordinate dimension to make), tolerances
//! and numbers drawn as outlines are not read.
//!
//! The port is function for function, in the reference's order, because the order decides ties: the grids hand back
//! what lies near a point in the order it was put in (a JS `Set`), and the first or the best of those wins. The limits
//! are the reference's ([`MAX_OBJECTS`], 400 corners to a filled outline, 2000 cells to a line before it goes to the
//! grid's side list, 32 characters to a number). Sorting is by the reference's comparators made total (a NaN goes
//! last), so no drawing can hand a sort an order it cannot keep.

use std::collections::{BTreeMap, BTreeSet};

use cc_cad::entity::{Entity, Geo, Text};
use cc_cad::js;
use cc_geom::P2;

use crate::geom::{K, prims, text_corners};
use crate::jsmath::JsMath;

/// The most objects one search looks at (the rest are left out, and the result says so).
pub const MAX_OBJECTS: usize = 200_000;
/// The band in which numbers ÷ drawn lengths count as one scale (0.5 %).
pub const SCALE_BAND: f64 = 0.005;
/// The reasons a find can be doubtful, first that applies ([`Doubt::key`]).
pub const DOUBTS: [&str; 5] = ["units", "value", "shared", "no-ext", "far-text"];

const PI: f64 = core::f64::consts::PI;
const D2R: f64 = PI / 180.0;

fn pt(x: f64, y: f64) -> P2 {
    P2::new(x, y)
}
fn sub(a: P2, b: P2) -> P2 {
    pt(a.x - b.x, a.y - b.y)
}
fn dot(a: P2, b: P2) -> f64 {
    a.x * b.x + a.y * b.y
}
fn along(q: P2, u: P2, d: f64) -> P2 {
    pt(q.x + u.x * d, q.y + u.y * d)
}
fn unit(v: P2) -> P2 {
    let l = js::or(Some(js::hypot(v.x, v.y)), 1.0);
    pt(v.x / l, v.y / l)
}
/// A line direction in [0, π).
fn axis_of(v: P2) -> f64 {
    let mut a = v.y.jatan2(v.x);
    if a < 0.0 {
        a += PI;
    }
    if a >= PI - 1e-7 {
        a -= PI;
    }
    a
}
/// The angle between two line directions, 0 … π/2.
fn between(a: f64, b: f64) -> f64 {
    let d = (a - b).abs() % PI;
    if d > PI / 2.0 { PI - d } else { d }
}
/// `a - b` as a sort order that is total: a NaN (which the JS comparator leaves wherever it lies) goes last.
fn num_order(a: f64, b: f64) -> core::cmp::Ordering {
    a.partial_cmp(&b).unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
}
/// `Number(x.toPrecision(p))`: the value at `p` significant digits.
pub fn to_precision(x: f64, p: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    js::str_to_number(&js::to_exponential(x, p.saturating_sub(1)))
}

/// A JS `Set` of object ids: each once, in the order they were first put in.
#[derive(Default)]
struct IdSet {
    list: Vec<Option<u64>>,
    seen: BTreeSet<Option<u64>>,
}
impl IdSet {
    fn add(&mut self, id: Option<u64>) {
        if self.seen.insert(id) {
            self.list.push(id);
        }
    }
}

// ------------------------------------------------------------------------------------------------------ numbers

/// What stands before a number: nothing, an R, or a diameter sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefix {
    None,
    R,
    D,
}
impl Prefix {
    /// The reference's value: `''`, `'R'` or `'D'`.
    pub fn as_str(self) -> &'static str {
        match self {
            Prefix::None => "",
            Prefix::R => "R",
            Prefix::D => "D",
        }
    }
}

/// The number a text says (`parseNumber`). `value` is `None` for a size in feet and inches this cannot read for
/// certain.
#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    pub value: Option<f64>,
    pub prefix: Prefix,
    pub unit: String,
    pub comma: bool,
    pub decimals: u32,
    pub feet: bool,
}

fn digits_at(s: &[char], i: usize) -> usize {
    s.get(i..).map_or(0, |r| r.iter().take_while(|c| c.is_ascii_digit()).count())
}
fn skip_ws(s: &[char], i: usize) -> usize {
    i.saturating_add(s.get(i..).map_or(0, |r| r.iter().take_while(|c| js::is_ws(**c)).count()))
}
fn text_of(s: &[char], from: usize, to: usize) -> String {
    s.get(from..to).map_or_else(String::new, |r| r.iter().collect())
}
/// `Number(digits)` for a run of ASCII digits (with at most one decimal point).
fn number_of(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(f64::NAN)
}

/// The groups of `/^(?:(\d+)'\s*-?\s*)?(?:(\d+)(?:[ -]+(\d+)\/(\d+))?|(\d+)\/(\d+))?\s*(")?$/`: feet, whole inches,
/// the fraction after them, a bare fraction, the inch mark.
#[derive(Default)]
struct FeetInches {
    feet: Option<String>,
    whole: Option<String>,
    num: Option<String>,
    den: Option<String>,
    bare_num: Option<String>,
    bare_den: Option<String>,
    mark: bool,
}

fn match_feet_inches(s: &[char]) -> Option<FeetInches> {
    // `\s*(")?$`
    let rest = |i: usize| -> Option<bool> {
        let j = skip_ws(s, i);
        let mark = s.get(j) == Some(&'"');
        let end = if mark { j.saturating_add(1) } else { j };
        (end == s.len()).then_some(mark)
    };
    let mut m = FeetInches::default();
    let mut i = 0usize;
    let n = digits_at(s, 0);
    if n > 0 && s.get(n) == Some(&'\'') {
        m.feet = Some(text_of(s, 0, n));
        i = skip_ws(s, n.saturating_add(1));
        if s.get(i) == Some(&'-') {
            i = i.saturating_add(1);
        }
        i = skip_ws(s, i);
    }
    let n = digits_at(s, i);
    if n > 0 {
        let j = i.saturating_add(n);
        // the first way: whole inches, then perhaps `[ -]+(\d+)\/(\d+)`
        let k = j.saturating_add(s.get(j..).map_or(0, |r| r.iter().take_while(|c| **c == ' ' || **c == '-').count()));
        let a = digits_at(s, k);
        if k > j && a > 0 && s.get(k.saturating_add(a)) == Some(&'/') {
            let d0 = k.saturating_add(a).saturating_add(1);
            let b = digits_at(s, d0);
            if b > 0
                && let Some(mark) = rest(d0.saturating_add(b))
            {
                m.whole = Some(text_of(s, i, j));
                m.num = Some(text_of(s, k, k.saturating_add(a)));
                m.den = Some(text_of(s, d0, d0.saturating_add(b)));
                m.mark = mark;
                return Some(m);
            }
        }
        if let Some(mark) = rest(j) {
            m.whole = Some(text_of(s, i, j));
            m.mark = mark;
            return Some(m);
        }
        // the second way: a bare fraction
        if s.get(j) == Some(&'/') {
            let d0 = j.saturating_add(1);
            let b = digits_at(s, d0);
            if b > 0
                && let Some(mark) = rest(d0.saturating_add(b))
            {
                m.bare_num = Some(text_of(s, i, j));
                m.bare_den = Some(text_of(s, d0, d0.saturating_add(b)));
                m.mark = mark;
                return Some(m);
            }
        }
    }
    let mark = rest(i)?;
    m.mark = mark;
    Some(m)
}

/// The groups of `/^(\d{1,3}(?: \d{3})+|\d+)?(?:([.,])(\d+))?\s*(mm|cm|m|in|ft|'|")?$/`.
struct Decimal {
    whole: Option<String>,
    sep: Option<char>,
    frac: Option<String>,
    unit: String,
}

fn match_decimal(s: &[char]) -> Option<Decimal> {
    // `(?:([.,])(\d+))?\s*(unit)?$`
    let rest = |i: usize| -> Option<(Option<char>, Option<String>, String)> {
        let mut sep = None;
        let mut frac = None;
        let mut j = i;
        if let Some(c) = s.get(i).copied().filter(|c| *c == '.' || *c == ',') {
            let n = digits_at(s, i.saturating_add(1));
            if n > 0 {
                sep = Some(c);
                frac = Some(text_of(s, i.saturating_add(1), i.saturating_add(1).saturating_add(n)));
                j = i.saturating_add(1).saturating_add(n);
            }
        }
        let k = skip_ws(s, j);
        let unit = text_of(s, k, s.len());
        matches!(unit.as_str(), "" | "mm" | "cm" | "m" | "in" | "ft" | "'" | "\"").then_some((sep, frac, unit))
    };
    let n = digits_at(s, 0);
    if n == 0 {
        let (sep, frac, unit) = rest(0)?;
        return Some(Decimal { whole: None, sep, frac, unit });
    }
    // thousands apart by one space: one to three digits, then groups of a space and three
    if n <= 3 {
        let mut j = n;
        let mut groups = 0usize;
        while s.get(j) == Some(&' ') && digits_at(s, j.saturating_add(1)) >= 3 {
            j = j.saturating_add(4);
            groups = groups.saturating_add(1);
        }
        if groups > 0
            && let Some((sep, frac, unit)) = rest(j)
        {
            return Some(Decimal { whole: Some(text_of(s, 0, j)), sep, frac, unit });
        }
    }
    let (sep, frac, unit) = rest(n)?;
    Some(Decimal { whole: Some(text_of(s, 0, n)), sep, frac, unit })
}

/// `/\d\s*'.*\d/.test(s) && /^[\d\s'"/.,-]+$/.test(s)`: digits and marks only, with a foot mark between two numbers.
fn looks_like_feet(s: &[char]) -> bool {
    if s.is_empty() || !s.iter().all(|c| c.is_ascii_digit() || js::is_ws(*c) || matches!(c, '\'' | '"' | '/' | '.' | ',' | '-')) {
        return false;
    }
    let line_end = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    for (i, c) in s.iter().enumerate() {
        if !c.is_ascii_digit() {
            continue;
        }
        let j = skip_ws(s, i.saturating_add(1));
        if s.get(j) != Some(&'\'') {
            continue;
        }
        // `.*\d`: a digit later on the same line
        if s.get(j.saturating_add(1)..).is_some_and(|r| r.iter().take_while(|c| !line_end(**c)).any(char::is_ascii_digit)) {
            return true;
        }
    }
    false
}

/// `parseNumber(raw)`: the number a text says, or `None` when it is not one number.
pub fn parse_number(raw: &str) -> Option<Number> {
    let cleaned: String = raw
        .replace("%%c", "\u{2300}")
        .replace("%%C", "\u{2300}")
        .chars()
        .map(|c| match c {
            '\u{A0}' | '\u{2009}' | '\u{202F}' => ' ',
            '\u{2019}' | '\u{2032}' => '\'',
            '\u{201D}' | '\u{2033}' => '"',
            c => c,
        })
        .collect();
    let trimmed = js::trim(&cleaned);
    if trimmed.is_empty() || trimmed.encode_utf16().count() > 32 || trimmed.contains('\n') {
        return None;
    }
    let mut s: Vec<char> = trimmed.chars().collect();
    let mut prefix = Prefix::None;
    if let Some(first) = s.first().copied()
        && matches!(first, 'R' | 'r' | '\u{2300}' | '\u{D8}' | '\u{F8}' | '\u{2205}')
    {
        prefix = if first == 'R' || first == 'r' { Prefix::R } else { Prefix::D };
        let from = skip_ws(&s, 1);
        s = s.get(from..).map(<[char]>::to_vec).unwrap_or_default();
    }
    let out = |value: Option<f64>, unit: &str, comma: bool, decimals: u32, feet: bool| Number {
        value,
        prefix,
        unit: unit.to_string(),
        comma,
        decimals,
        feet,
    };
    // feet and inches: 5'  5'-6"  5' 6 1/2"  6 1/2"
    if let Some(fi) = match_feet_inches(&s)
        && (fi.feet.is_some() || (fi.mark && (fi.whole.is_some() || fi.bare_num.is_some())))
    {
        let n = |v: &Option<String>, d: f64| v.as_deref().map_or(d, number_of);
        let (ft, whole) = (n(&fi.feet, 0.0), n(&fi.whole, 0.0));
        let num = fi.num.as_deref().or(fi.bare_num.as_deref()).map_or(0.0, number_of);
        let den = fi.den.as_deref().or(fi.bare_den.as_deref()).map_or(1.0, number_of);
        let value = if den != 0.0 && !den.is_nan() { ft * 12.0 + whole + num / den } else { f64::NAN };
        return (value > 0.0).then(|| out(Some(value), "in", false, 6, true));
    }
    let m = match_decimal(&s).filter(|m| m.whole.is_some() || m.frac.is_some());
    let Some(m) = m else {
        return looks_like_feet(&s).then(|| out(None, "in", false, 0, true));
    };
    let mut text: String = m.whole.as_deref().unwrap_or("0").chars().filter(|c| *c != ' ').collect();
    if let Some(f) = &m.frac {
        text.push('.');
        text.push_str(f);
    }
    let value = number_of(&text);
    if !(value > 0.0) || !value.is_finite() {
        return None;
    }
    let decimals = m.frac.as_ref().map_or(0, |f| u32::try_from(f.len()).unwrap_or(u32::MAX));
    Some(out(Some(value), &m.unit, m.sep == Some(','), decimals, false))
}

/// A text that is a number, with where it stands (`numbersOf`'s rows).
#[derive(Clone, Debug)]
struct Num {
    value: Option<f64>,
    prefix: Prefix,
    unit: String,
    comma: bool,
    decimals: u32,
    feet: bool,
    c: P2,
    w: f64,
    h: f64,
    rot: f64,
    raw: String,
    id: Option<u64>,
    ids: Vec<Option<u64>>,
}

/// `textInfo(e)`: the middle of the text's box, its width, height and angle.
fn text_info(t: &Text) -> (P2, f64, f64, f64) {
    let [k0, k1, k2, k3] = text_corners(t);
    let x = (k0.x + k1.x + k2.x + k3.x) / 4.0;
    let y = (k0.y + k1.y + k2.y + k3.y) / 4.0;
    (pt(x, y), js::hypot(k1.x - k0.x, k1.y - k0.y), t.h, js::or(t.rot, 0.0))
}

fn is_sign(s: &str) -> bool {
    matches!(s, "R" | "\u{2300}" | "\u{D8}" | "\u{F8}" | "\u{2205}")
}

/// The texts that are numbers. A lone R or diameter sign right before a number (two runs on a PDF page) is joined to
/// it.
fn numbers_of(ents: &[&Entity]) -> Vec<Num> {
    let texts: Vec<(&Entity, &Text)> = ents
        .iter()
        .filter_map(|e| match &e.geo {
            Geo::Text(t) if t.h > 0.0 && !js::truthy(e.extra.get("attdef")) => Some((*e, t)),
            _ => None,
        })
        .collect();
    let signs: Vec<(&Entity, &Text)> = texts.iter().copied().filter(|(_, t)| is_sign(js::trim(&t.s))).collect();
    let mut out = Vec::new();
    for (e, t) in &texts {
        let Some(mut p) = parse_number(&t.s) else { continue };
        let (mut c, mut w, h, rot) = text_info(t);
        let mut ids = vec![e.id];
        let mut raw = js::trim(&t.s).to_string();
        if p.prefix == Prefix::None && !signs.is_empty() {
            let u = pt(rot.jcos(), rot.jsin());
            for (se, st) in &signs {
                if between(js::or(st.rot, 0.0), rot) > 2.0 * D2R {
                    continue;
                }
                let (sc, sw, _, _) = text_info(st);
                let d = sub(c, sc);
                let gap = dot(d, u) - (w + sw) / 2.0;
                if gap > -0.4 * t.h && gap < 0.8 * t.h && (d.y * u.x - d.x * u.y).abs() < 0.4 * t.h {
                    raw = format!("{}{}", js::trim(&st.s), raw);
                    if let Some(q) = parse_number(&raw) {
                        p = q;
                    }
                    ids.push(se.id);
                    c = along(c, u, -(sw + js::max(0.0, gap)) / 2.0);
                    w += sw + js::max(0.0, gap);
                    break;
                }
            }
        }
        out.push(Num {
            value: p.value,
            prefix: p.prefix,
            unit: p.unit,
            comma: p.comma,
            decimals: p.decimals,
            feet: p.feet,
            c,
            w,
            h,
            rot,
            raw,
            id: e.id,
            ids,
        });
    }
    out
}

// ------------------------------------------------------------------------------------------------------ the grid

/// A cell index as the JS map's key reads it (`i + ':' + j`): −0 is 0, and every NaN is one key.
fn cell_key(v: f64) -> u64 {
    if v.is_nan() {
        f64::NAN.to_bits()
    } else if v == 0.0 {
        0
    } else {
        v.to_bits()
    }
}

/// A uniform grid over segments (or points): put along the segment, read around a box. Very long ones sit in one side
/// list. The things put are indices into the caller's list.
struct Grid {
    cell: f64,
    index: BTreeMap<(u64, u64), usize>,
    /// the cells in the order they were first filled (the JS `Map`'s order)
    cells: Vec<Vec<usize>>,
    long: Vec<usize>,
}

impl Grid {
    fn new(cell: f64) -> Grid {
        Grid { cell, index: BTreeMap::new(), cells: Vec::new(), long: Vec::new() }
    }
    fn put(&mut self, i: f64, j: f64, item: usize) {
        let key = (cell_key(i), cell_key(j));
        match self.index.get(&key).copied() {
            None => {
                self.index.insert(key, self.cells.len());
                self.cells.push(vec![item]);
            }
            Some(at) => {
                if let Some(a) = self.cells.get_mut(at)
                    && a.last() != Some(&item)
                {
                    a.push(item);
                }
            }
        }
    }
    fn add_point(&mut self, q: P2, item: usize) {
        self.put((q.x / self.cell).floor(), (q.y / self.cell).floor(), item);
    }
    fn add_segment(&mut self, a: P2, b: P2, item: usize) {
        let len = js::hypot(b.x - a.x, b.y - a.y);
        let n = js::or(Some((len / (self.cell / 2.0)).ceil()), 1.0);
        if n > 2000.0 {
            self.long.push(item);
            return;
        }
        let mut s = 0.0f64;
        while s <= n {
            self.add_point(pt(a.x + (b.x - a.x) * s / n, a.y + (b.y - a.y) * s / n), item);
            s += 1.0;
        }
    }
    /// Everything put within r of q (a superset: the caller measures), in the order a JS `Set` would hold it.
    fn near(&self, q: P2, r: f64) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut add = |list: &[usize]| {
            for v in list {
                if seen.insert(*v) {
                    out.push(*v);
                }
            }
        };
        add(&self.long);
        let c = self.cell;
        let (i0, i1) = (((q.x - r) / c).floor() - 1.0, ((q.x + r) / c).floor() + 1.0);
        let (j0, j1) = (((q.y - r) / c).floor() - 1.0, ((q.y + r) / c).floor() + 1.0);
        let (ni, nj) = (i1 - i0, j1 - j0);
        #[allow(clippy::cast_precision_loss)]
        let size2 = self.cells.len() as f64 * 2.0;
        // The JS reads every cell when the box of cells is larger than the grid, and otherwise steps `i++` / `j++`
        // from cell to cell. That stepping does not end where a count is infinite, nor where the cells lie so far out
        // that adding 1 no longer moves (a text 1e300 away: node does not come back). Here an infinite count reads
        // the whole grid and a far-out box visits the cells it can name. A count that could only be large with a
        // radius below zero (no caller gives one) reads the whole grid too, so the walk below is bounded by its size.
        let whole = ni * nj > size2 || ni.is_infinite() || nj.is_infinite() || ni > size2 + 4.0 || nj > size2 + 4.0;
        if whole {
            for a in &self.cells {
                add(a);
            }
            return out;
        }
        if !(ni >= 0.0 && nj >= 0.0) {
            return out;
        }
        let mut a = 0.0f64;
        while a <= ni {
            let mut b = 0.0f64;
            while b <= nj {
                if let Some(list) = self.index.get(&(cell_key(i0 + a), cell_key(j0 + b))).and_then(|at| self.cells.get(*at)) {
                    add(list);
                }
                b += 1.0;
            }
            a += 1.0;
        }
        out
    }
}

/// A straight piece: a line, or one straight segment of a polyline.
#[derive(Clone, Debug)]
struct Seg {
    a: P2,
    b: P2,
    len: f64,
    u: P2,
    ang: f64,
    id: Option<u64>,
    /// the whole object is this one piece (a line, or a polyline of two points): it can be taken away
    single: bool,
    layer: Option<String>,
}
#[derive(Clone, Copy, Debug)]
struct Curve {
    cx: f64,
    cy: f64,
    r: f64,
    a0: f64,
    a1: f64,
    id: Option<u64>,
}
/// A point an object has (an end, a corner, a quadrant, a centre), with the line's direction when it is a line's end.
#[derive(Clone, Copy, Debug)]
struct ObjPoint {
    x: f64,
    y: f64,
    id: Option<u64>,
    ang: Option<f64>,
}

/// Distance from p to a segment, and the parameters along and across it: (t, |d|, dist).
fn on_seg(s: &Seg, q: P2) -> (f64, f64, f64) {
    let t = (q.x - s.a.x) * s.u.x + (q.y - s.a.y) * s.u.y;
    let d = (q.y - s.a.y) * s.u.x - (q.x - s.a.x) * s.u.y;
    let over = if t < 0.0 {
        -t
    } else if t > s.len {
        t - s.len
    } else {
        0.0
    };
    (t, d.abs(), js::hypot(d, over))
}

// ------------------------------------------------------------------------------------------------------ pieces and marks

fn segments_of(ents: &[&Entity]) -> (Vec<Seg>, Vec<Curve>, Vec<ObjPoint>) {
    let (mut segs, mut curves, mut points) = (Vec::new(), Vec::new(), Vec::new());
    let add_seg = |segs: &mut Vec<Seg>, a: P2, b: P2, e: &Entity, single: bool| {
        let len = js::hypot(b.x - a.x, b.y - a.y);
        if !(len > 1e-9) {
            return;
        }
        segs.push(Seg {
            a,
            b,
            len,
            u: pt((b.x - a.x) / len, (b.y - a.y) / len),
            ang: axis_of(sub(b, a)),
            id: e.id,
            single,
            layer: e.layer.clone(),
        });
    };
    for e in ents {
        match &e.geo {
            Geo::Line(l) => {
                let (a, b) = (pt(l.x1, l.y1), pt(l.x2, l.y2));
                add_seg(&mut segs, a, b, e, true);
                let ang = Some(axis_of(sub(b, a)));
                points.push(ObjPoint { x: a.x, y: a.y, id: e.id, ang });
                points.push(ObjPoint { x: b.x, y: b.y, id: e.id, ang });
            }
            Geo::Circle(c) => {
                curves.push(Curve { cx: c.cx, cy: c.cy, r: c.r, a0: 0.0, a1: 2.0 * PI, id: e.id });
                for (x, y) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (0.0, 0.0)] {
                    points.push(ObjPoint { x: c.cx + x * c.r, y: c.cy + y * c.r, id: e.id, ang: None });
                }
            }
            Geo::Arc(a) => {
                curves.push(Curve { cx: a.cx, cy: a.cy, r: a.r, a0: a.a0, a1: a.a1, id: e.id });
                for t in [a.a0, a.a1] {
                    points.push(ObjPoint { x: a.cx + a.r * t.jcos(), y: a.cy + a.r * t.jsin(), id: e.id, ang: None });
                }
            }
            Geo::Poly(pl) => {
                let bulged = pl.pts.first().is_some_and(|v| v.b.is_some_and(|b| b != 0.0 && !b.is_nan()));
                let single = pl.pts.len() == 2 && !pl.is_closed() && !bulged;
                for q in &pl.pts {
                    points.push(ObjPoint { x: q.x, y: q.y, id: e.id, ang: None });
                }
                for q in prims(e, None) {
                    match q.k {
                        K::L => add_seg(&mut segs, pt(q.x1, q.y1), pt(q.x2, q.y2), e, single),
                        K::A => curves.push(Curve { cx: q.cx, cy: q.cy, r: q.r, a0: q.a0, a1: q.a1, id: e.id }),
                    }
                }
            }
            _ => {}
        }
    }
    (segs, curves, points)
}

/// The distinct corners of a loop, straight-through points dropped.
fn corners(pts: &[P2], tol: f64) -> Vec<P2> {
    let mut q: Vec<P2> = Vec::new();
    for p in pts {
        if q.last().is_none_or(|l| js::hypot(p.x - l.x, p.y - l.y) > tol) {
            q.push(*p);
        }
    }
    while q.len() > 1 {
        let (Some(a), Some(z)) = (q.first().copied(), q.last().copied()) else { break };
        if js::hypot(a.x - z.x, a.y - z.y) <= tol {
            q.pop();
        } else {
            break;
        }
    }
    let mut i = q.len();
    while i > 0 && q.len() > 3 {
        i -= 1;
        let n = q.len();
        let (Some(a), Some(b), Some(c)) = (q.get((i + n - 1) % n).copied(), q.get(i).copied(), q.get((i + 1) % n).copied()) else {
            continue;
        };
        let ac = sub(c, a);
        let l = js::or(Some(js::hypot(ac.x, ac.y)), 1.0);
        if ((b.y - a.y) * ac.x - (b.x - a.x) * ac.y).abs() / l <= tol {
            q.remove(i);
        }
    }
    q
}

/// A narrow triangle (or dart) read as an arrow head: (tip, dir towards the tip, size).
fn arrow_of(q: &[P2]) -> Option<(P2, P2, f64)> {
    let n = q.len();
    if n != 3 && n != 4 {
        return None;
    }
    let mut best: Option<(usize, f64)> = None;
    for i in 0..n {
        let (Some(prev), Some(here), Some(next)) = (q.get((i + n - 1) % n), q.get(i), q.get((i + 1) % n)) else { continue };
        let (a, b) = (unit(sub(*prev, *here)), unit(sub(*next, *here)));
        let ang = js::max(-1.0, js::min(1.0, dot(a, b))).jacos();
        if best.is_none_or(|(_, least)| ang < least) {
            best = Some((i, ang));
        }
    }
    let (at, ang) = best?;
    if ang > 50.0 * D2R || ang < 3.0 * D2R {
        return None;
    }
    let (tip, w1, w2) = (*q.get(at)?, *q.get((at + 1) % n)?, *q.get((at + n - 1) % n)?);
    let (l1, l2) = (js::hypot(w1.x - tip.x, w1.y - tip.y), js::hypot(w2.x - tip.x, w2.y - tip.y));
    // the two sides of a head are the same length
    if (l1 - l2).abs() > 0.15 * js::max(l1, l2) {
        return None;
    }
    let base = pt((w1.x + w2.x) / 2.0, (w1.y + w2.y) / 2.0);
    let size = js::hypot(tip.x - base.x, tip.y - base.y);
    (size > 0.0).then(|| (tip, unit(sub(tip, base)), size))
}

/// A small filled circle: (centre, diameter).
fn dot_of(q: &[P2]) -> Option<(P2, f64)> {
    if q.len() < 8 {
        return None;
    }
    let (mut x, mut y) = (0.0, 0.0);
    for p in q {
        x += p.x;
        y += p.y;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = q.len() as f64;
    let c = pt(x / n, y / n);
    let (mut lo, mut hi) = (f64::INFINITY, 0.0f64);
    for p in q {
        let r = js::hypot(p.x - c.x, p.y - c.y);
        lo = js::min(lo, r);
        hi = js::max(hi, r);
    }
    (hi > 0.0 && lo > 0.9 * hi).then_some((c, 2.0 * hi))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkKind {
    Arrow,
    Dot,
    Tick,
}
/// An end mark as drawn: an arrow head (its tip and where it points), a dot or a tick (its middle).
#[derive(Clone, Debug)]
struct Mark {
    kind: MarkKind,
    pos: P2,
    dir: P2,
    size: f64,
    ids: Vec<Option<u64>>,
}
/// A mark on one straight line it sits on, with that line's direction. `pos`, `rho` and `t` are set per carrier in
/// [`spans_of`].
#[derive(Clone, Debug)]
struct Entry {
    mark: usize,
    kind: MarkKind,
    pos: P2,
    dir: P2,
    size: f64,
    ang: f64,
    host: usize,
    rho: f64,
    t: f64,
}

fn find_marks(ents: &[&Entity], segs: &[Seg], seg_grid: &Grid, max_h: f64, marks: &mut Vec<Mark>) -> Vec<Entry> {
    let small = 3.2 * max_h;
    // heads drawn twice (a fill and its outline) are one mark
    let mut arrow_at: BTreeMap<(u64, u64, u64), usize> = BTreeMap::new();
    for e in ents {
        let (pts, filled): (Vec<P2>, bool) = match &e.geo {
            Geo::Hatch(h) if h.solid == Some(true) && h.loops.len() == 1 => {
                let Some(l) = h.loops.first() else { continue };
                (l.chunks_exact(2).filter_map(|c| Some(pt(*c.first()?, *c.get(1)?))).collect(), true)
            }
            Geo::Poly(pl)
                if pl.is_closed()
                    && pl.pts.len() >= 3
                    && pl.pts.len() <= 5
                    && pl.pts.iter().all(|v| !v.b.is_some_and(|b| b != 0.0 && !b.is_nan())) =>
            {
                (pl.pts.iter().map(|v| pt(v.x, v.y)).collect(), false)
            }
            _ => continue,
        };
        if pts.len() > 400 {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &pts {
            x0 = js::min(x0, p.x);
            y0 = js::min(y0, p.y);
            x1 = js::max(x1, p.x);
            y1 = js::max(y1, p.y);
        }
        let span = js::max(x1 - x0, y1 - y0);
        if !(span > 0.0) || span > small * 1.5 {
            continue;
        }
        let q = corners(&pts, span * 0.02);
        if let Some((tip, dir, size)) = arrow_of(&q) {
            let k = (
                cell_key(js::round(tip.x / (size * 0.2))),
                cell_key(js::round(tip.y / (size * 0.2))),
                cell_key(js::round(dir.y.jatan2(dir.x) / 0.2)),
            );
            match arrow_at.get(&k).copied() {
                Some(had) => {
                    if let Some(m) = marks.get_mut(had) {
                        m.ids.push(e.id);
                    }
                }
                None => {
                    arrow_at.insert(k, marks.len());
                    marks.push(Mark { kind: MarkKind::Arrow, pos: tip, dir, size, ids: vec![e.id] });
                }
            }
            continue;
        }
        if filled && let Some((c, size)) = dot_of(&q) {
            marks.push(Mark { kind: MarkKind::Dot, pos: c, dir: pt(0.0, 0.0), size, ids: vec![e.id] });
        }
    }

    // each mark → one entry per straight line it sits on, with that line's direction
    let mut out: Vec<Entry> = Vec::new();
    for (mi, m) in marks.iter().enumerate() {
        let (r, tol) = (m.size * 1.2, m.size * 0.12);
        let mut hosts: Vec<usize> = Vec::new();
        for si in seg_grid.near(m.pos, r) {
            let Some(s) = segs.get(si) else { continue };
            if m.kind == MarkKind::Arrow {
                if between(s.ang, axis_of(m.dir)) > 3.0 * D2R {
                    continue;
                }
                let (t, d, _) = on_seg(s, m.pos);
                if d > tol {
                    continue;
                }
                // the line reaches the head: it touches the stretch from the tip to the back of the head
                let back = (m.pos.x - m.dir.x * m.size - s.a.x) * s.u.x + (m.pos.y - m.dir.y * m.size - s.a.y) * s.u.y;
                if js::max(t, back) < -tol || js::min(t, back) > s.len + tol {
                    continue;
                }
                hosts.push(si);
            } else if s.len > 1.5 * m.size {
                let (_, _, dist) = on_seg(s, m.pos);
                if dist <= tol {
                    hosts.push(si);
                }
            }
        }
        let len_of = |i: &usize| segs.get(*i).map_or(f64::NAN, |s| s.len);
        hosts.sort_by(|a, b| num_order(len_of(b), len_of(a)));
        let mut done: Vec<f64> = Vec::new();
        for si in hosts {
            let Some(s) = segs.get(si) else { continue };
            if done.iter().any(|a| between(*a, s.ang) < 3.0 * D2R) {
                continue;
            }
            done.push(s.ang);
            out.push(Entry { mark: mi, kind: m.kind, pos: m.pos, dir: m.dir, size: m.size, ang: s.ang, host: si, rho: 0.0, t: 0.0 });
        }
    }

    // ticks: a short stroke whose middle lies on a longer line, 30 to 60 degrees across it
    for (ki, k) in segs.iter().enumerate() {
        if !k.single || k.len > small {
            continue;
        }
        let (mid, tol) = (along(k.a, k.u, k.len / 2.0), k.len * 0.08);
        let mut mark: Option<usize> = None;
        let mut done: Vec<f64> = Vec::new();
        for si in seg_grid.near(mid, tol) {
            let Some(s) = segs.get(si) else { continue };
            if si == ki || s.len < 1.5 * k.len {
                continue;
            }
            let d = between(s.ang, k.ang);
            if d < 29.0 * D2R || d > 61.0 * D2R || done.iter().any(|a| between(*a, s.ang) < 3.0 * D2R) {
                continue;
            }
            if on_seg(s, mid).2 > tol {
                continue;
            }
            done.push(s.ang);
            let mi = *mark.get_or_insert_with(|| {
                marks.push(Mark { kind: MarkKind::Tick, pos: mid, dir: pt(0.0, 0.0), size: k.len, ids: vec![k.id] });
                marks.len().saturating_sub(1)
            });
            out.push(Entry {
                mark: mi,
                kind: MarkKind::Tick,
                pos: mid,
                dir: pt(0.0, 0.0),
                size: k.len,
                ang: s.ang,
                host: si,
                rho: 0.0,
                t: 0.0,
            });
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------------ straight spans

/// A piece of line lying on a span, with where it runs along it.
#[derive(Clone, Copy, Debug)]
struct SpanSeg {
    s: usize,
    t0: f64,
    t1: f64,
}
/// Two marks on one straight carrier, neighbours along it: a dimension line from `q1` to `q2`.
#[derive(Clone, Debug)]
struct Span {
    /// the two entries
    a: usize,
    b: usize,
    outside: bool,
    size: f64,
    len: f64,
    u: P2,
    n: P2,
    ang: f64,
    ta: f64,
    tb: f64,
    t_min: f64,
    t_max: f64,
    q1: P2,
    q2: P2,
    segs: Vec<SpanSeg>,
    gaps: Vec<(f64, f64)>,
}

/// Marks on one straight carrier, paired with their neighbours along it.
fn spans_of(entries: &mut [Entry], marks: &[Mark], segs: &[Seg], seg_grid: &Grid) -> Vec<Span> {
    let ang_of = |entries: &[Entry], i: usize| entries.get(i).map_or(f64::NAN, |m| m.ang);
    let mut by_ang: Vec<usize> = (0..entries.len()).collect();
    by_ang.sort_by(|a, b| num_order(ang_of(entries, *a), ang_of(entries, *b)));
    let mut groups: Vec<(f64, Vec<usize>)> = Vec::new();
    for i in by_ang {
        let ang = ang_of(entries, i);
        match groups.last_mut() {
            Some(g) if ang - g.0 < 0.5 * D2R => g.1.push(i),
            _ => groups.push((ang, vec![i])),
        }
    }
    let mut spans: Vec<Span> = Vec::new();
    for (g_ang, mut list) in groups {
        let u = pt(g_ang.jcos(), g_ang.jsin());
        let n = pt(-u.y, u.x);
        // rho: how far the carrier is from the origin, measured at the mark along its own host line (exact on long lines)
        for i in &list {
            let Some(m) = entries.get_mut(*i) else { continue };
            let (Some(host), Some(mark)) = (segs.get(m.host), marks.get(m.mark)) else { continue };
            m.pos = along(host.a, host.u, dot(sub(mark.pos, host.a), host.u));
            m.rho = dot(m.pos, n);
            m.t = dot(m.pos, u);
        }
        let entries: &[Entry] = &*entries;
        let get = |i: usize| entries.get(i);
        list.sort_by(|a, b| num_order(get(*a).map_or(f64::NAN, |m| m.rho), get(*b).map_or(f64::NAN, |m| m.rho)));
        let mut lines: Vec<Vec<usize>> = Vec::new();
        for i in list {
            let Some(m) = get(i) else { continue };
            let last_rho = lines.last().and_then(|l| l.last()).and_then(|j| get(*j)).map(|x| x.rho);
            match (lines.last_mut(), last_rho) {
                (Some(l), Some(rho)) if m.rho - rho < m.size * 0.15 => l.push(i),
                _ => lines.push(vec![i]),
            }
        }
        for mut line in lines {
            if line.len() < 2 {
                continue;
            }
            line.sort_by(|a, b| num_order(get(*a).map_or(f64::NAN, |m| m.t), get(*b).map_or(f64::NAN, |m| m.t)));
            let mut stops: Vec<(f64, Vec<usize>)> = Vec::new();
            for i in line {
                let Some(m) = get(i) else { continue };
                match stops.last_mut() {
                    Some(s) if m.t - s.0 < m.size * 0.15 => s.1.push(i),
                    _ => stops.push((m.t, vec![i])),
                }
            }
            let (Some(first), Some(last)) = (stops.first(), stops.last()) else { continue };
            let (t_min, t_max) = (first.0, last.0);
            let face = |m: &Entry| if m.kind == MarkKind::Arrow { js::sign(dot(m.dir, u)) } else { 0.0 };
            for pair in stops.windows(2) {
                let [sa, sb] = pair else { continue };
                let mut found: Option<(usize, usize, bool)> = None;
                'ways: for (fa, fb, outside) in [(-1.0, 1.0, false), (0.0, 0.0, false), (1.0, -1.0, true)] {
                    for ai in &sa.1 {
                        let Some(a) = get(*ai) else { continue };
                        if face(a) != fa {
                            continue;
                        }
                        let b = sb.1.iter().copied().find(|bi| {
                            get(*bi).is_some_and(|x| {
                                face(x) == fb && (fa != 0.0 || x.kind == a.kind) && x.size < a.size * 1.4 && x.size > a.size / 1.4
                            })
                        });
                        if let Some(bi) = b {
                            found = Some((*ai, bi, outside));
                            break 'ways;
                        }
                    }
                }
                let Some((ai, bi, outside)) = found else { continue };
                let (Some(a), Some(b)) = (get(ai), get(bi)) else { continue };
                let (size, len) = ((a.size + b.size) / 2.0, b.t - a.t);
                if !(len > size * 0.2) || (outside && len > 10.0 * size) {
                    continue;
                }
                spans.push(Span {
                    a: ai,
                    b: bi,
                    outside,
                    size,
                    len,
                    u,
                    n,
                    ang: g_ang,
                    ta: a.t,
                    tb: b.t,
                    t_min,
                    t_max,
                    q1: a.pos,
                    q2: b.pos,
                    segs: Vec::new(),
                    gaps: Vec::new(),
                });
            }
        }
    }
    // the lines lying on each span: its dimension line, whole or in two pieces, and the stubs of outside arrows
    for sp in &mut spans {
        let (mid, tol, reach) = (along(sp.q1, sp.u, sp.len / 2.0), sp.size * 0.15, 4.5 * sp.size);
        let line_t0 = dot(sp.q1, sp.u);
        for si in seg_grid.near(mid, sp.len / 2.0 + reach) {
            let Some(s) = segs.get(si) else { continue };
            if between(s.ang, sp.ang) > 1.5 * D2R {
                continue;
            }
            if dot(sub(s.a, sp.q1), sp.n).abs() > tol || dot(sub(s.b, sp.q1), sp.n).abs() > tol {
                continue;
            }
            let (mut t0, mut t1) = (dot(s.a, sp.u), dot(s.b, sp.u));
            if t0 > t1 {
                core::mem::swap(&mut t0, &mut t1);
            }
            // a longer line that only happens to run here
            if t0 < sp.t_min - reach || t1 > sp.t_max + reach {
                continue;
            }
            let overlap = js::min(t1, sp.tb) - js::max(t0, sp.ta);
            let stub =
                ((t1 - sp.ta).abs() < reach && t1 >= sp.ta - 2.5 * sp.size) || ((t0 - sp.tb).abs() < reach && t0 <= sp.tb + 2.5 * sp.size);
            let outer_stub = stub && if t1 <= sp.ta + tol { sp.ta - line_t0 <= sp.t_min - line_t0 + tol } else { sp.tb >= sp.t_max - tol };
            if overlap > tol || (stub && (sp.outside || outer_stub)) {
                sp.segs.push(SpanSeg { s: si, t0, t1 });
            }
        }
        sp.segs.sort_by(|x, y| num_order(x.t0, y.t0));
        // gaps inside the span (the arrow heads themselves may stand clear of the line)
        let mut at = sp.ta + sp.size * 1.05;
        for x in &sp.segs {
            if x.t1 <= at {
                continue;
            }
            if x.t0 > at + tol && at < sp.tb - sp.size * 1.05 {
                sp.gaps.push((at, js::min(x.t0, sp.tb)));
            }
            at = js::max(at, x.t1);
        }
        if at < sp.tb - sp.size * 1.05 - tol {
            sp.gaps.push((at, sp.tb));
        }
    }
    spans
}

/// How a number sits by a span or a leader: lower scores are better.
#[derive(Clone, Debug)]
struct Fit {
    score: f64,
    far: bool,
    /// a leader's: where the new dimension's text goes
    loc: P2,
    /// a leader's: the short level landing that goes with it
    extra: Vec<usize>,
}

/// How well a number belongs to a span, or `None` when not at all.
fn fit_span(sp: &Span, num: &Num) -> Option<Fit> {
    if sp.size < 0.3 * num.h || sp.size > 3.0 * num.h {
        return None;
    }
    let rel = sub(num.c, sp.q1);
    let (perp, t) = (dot(rel, sp.n).abs(), dot(rel, sp.u));
    let aligned = between(num.rot, sp.ang) <= 5.0 * D2R;
    // along the line, or level (the horizontal text style)
    if !aligned && between(num.rot, 0.0) > 2.0 * D2R {
        return None;
    }
    let reach = if aligned { 1.8 * num.h } else { js::max(num.w / 2.0, num.h / 2.0) + 1.2 * num.h };
    if perp > reach {
        return None;
    }
    let off = (t - sp.len / 2.0).abs();
    let beyond = js::max(js::max(0.0, -t), t - sp.len);
    if beyond > num.w / 2.0 + 2.5 * sp.size {
        return None;
    }
    if sp.segs.is_empty() {
        return None;
    }
    if let Some(gap) = sp.gaps.first() {
        // the broken form: one gap, and the number is in it
        let nothing = sp.segs.iter().all(|x| js::min(x.t1, sp.tb) - js::max(x.t0, sp.ta) <= sp.size * 0.15);
        if !(sp.outside && nothing) {
            let tt = dot(num.c, sp.u);
            if sp.gaps.len() > 1 || tt < gap.0 - 0.5 * num.h || tt > gap.1 + 0.5 * num.h || gap.1 - gap.0 > num.w + 4.0 * num.h {
                return None;
            }
        }
    }
    let far = off > js::max(1.5 * num.h, sp.len * 0.04);
    let score =
        perp / num.h + off / js::max(sp.len, 4.0 * num.h) * 2.0 + (if aligned { 0.0 } else { 0.5 }) + (if sp.outside { 0.2 } else { 0.0 });
    Some(Fit { score, far, loc: pt(0.0, 0.0), extra: Vec::new() })
}

// ------------------------------------------------------------------------------------------------------ radius and diameter

fn curve_grid(curves: &[Curve], cell: f64) -> Grid {
    let mut g = Grid::new(cell);
    for (ki, k) in curves.iter().enumerate() {
        let n = (2.0 * PI * k.r / (cell / 2.0)).ceil();
        if !(n <= 2000.0) {
            g.long.push(ki);
            continue;
        }
        let steps = js::max(8.0, n);
        let mut i = 0.0f64;
        while i <= steps {
            let a = i * 2.0 * PI / steps;
            g.add_point(pt(k.cx + k.r * a.jcos(), k.cy + k.r * a.jsin()), ki);
            i += 1.0;
        }
    }
    g
}

/// The curve an arrow head points at along its radius.
fn curve_at(m: &Mark, cg: &Grid, curves: &[Curve]) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for ki in cg.near(m.pos, m.size) {
        let Some(k) = curves.get(ki) else { continue };
        let d = (js::hypot(m.pos.x - k.cx, m.pos.y - k.cy) - k.r).abs();
        if d > js::max(0.1 * m.size, 0.001 * k.r) {
            continue;
        }
        let off = ((k.cy - m.pos.y) * m.dir.x - (k.cx - m.pos.x) * m.dir.y).abs();
        if off > js::max(0.15 * m.size, 0.01 * k.r) {
            continue;
        }
        let mut a = (m.pos.y - k.cy).jatan2(m.pos.x - k.cx) - k.a0;
        a = ((a % (2.0 * PI)) + 2.0 * PI) % (2.0 * PI);
        let span = js::or(Some(((k.a1 - k.a0) % (2.0 * PI) + 2.0 * PI) % (2.0 * PI)), 2.0 * PI);
        let score = d / m.size + off / m.size + (if a <= span + 0.02 { 0.0 } else { 1.0 });
        if best.is_none_or(|(_, least)| score < least) {
            best = Some((ki, score));
        }
    }
    best.map(|(ki, _)| ki)
}

fn box_dist(num: &Num, q: P2) -> f64 {
    let u = pt(num.rot.jcos(), num.rot.jsin());
    let r = sub(q, num.c);
    let x = dot(r, u).abs() - num.w / 2.0;
    let y = (r.y * u.x - r.x * u.y).abs() - num.h / 2.0;
    js::hypot(js::max(0.0, x), js::max(0.0, y))
}

/// A one-headed radius or diameter leader: an arrow on a curve and the line behind it.
#[derive(Clone, Debug)]
struct Leader {
    m: usize,
    k: usize,
    c: P2,
    tip: P2,
    inward: bool,
    away: P2,
    far: f64,
    end: P2,
    segs: Vec<usize>,
    size: f64,
}

/// One-headed radius / diameter leaders: for each arrow on a curve, where its line ends.
fn radial_leaders(entries: &[Entry], marks: &[Mark], curves: &[Curve], cg: &Grid, segs: &[Seg], seg_grid: &Grid) -> Vec<Leader> {
    let mut out = Vec::new();
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    for m in entries {
        if m.kind != MarkKind::Arrow || seen.contains(&m.mark) {
            continue;
        }
        let Some(mark) = marks.get(m.mark) else { continue };
        let Some(ki) = curve_at(mark, cg, curves) else { continue };
        let Some(k) = curves.get(ki) else { continue };
        seen.insert(m.mark);
        let (tip, c) = (mark.pos, pt(k.cx, k.cy));
        let u = unit(sub(tip, c));
        // an arrow pointing at the centre has its line outside
        let inward = dot(mark.dir, u) < 0.0;
        let away = pt(-mark.dir.x, -mark.dir.y);
        // walk the line from the tip towards the back of the head, over collinear pieces
        let mut far = 0.0f64;
        let mut own: Vec<usize> = Vec::new();
        let mut again = true;
        while again {
            again = false;
            for si in seg_grid.near(along(tip, away, far), m.size * 1.5) {
                let Some(s) = segs.get(si) else { continue };
                if own.contains(&si) || between(s.ang, axis_of(away)) > 1.5 * D2R {
                    continue;
                }
                if ((s.a.y - tip.y) * away.x - (s.a.x - tip.x) * away.y).abs() > m.size * 0.15 {
                    continue;
                }
                let (mut t0, mut t1) = (dot(sub(s.a, tip), away), dot(sub(s.b, tip), away));
                if t0 > t1 {
                    core::mem::swap(&mut t0, &mut t1);
                }
                if t0 > far + m.size * 1.2 || t1 < far - m.size * 0.15 || t0 < -m.size * 3.0 {
                    continue;
                }
                own.push(si);
                if t1 > far {
                    far = t1;
                    again = true;
                }
            }
        }
        if own.is_empty() {
            continue;
        }
        out.push(Leader { m: m.mark, k: ki, c, tip, inward, away, far, end: along(tip, away, far), segs: own, size: m.size });
    }
    out
}

/// How a number sits by a leader, or `None`.
fn fit_leader(l: &Leader, num: &Num, segs: &[Seg], seg_grid: &Grid) -> Option<Fit> {
    if l.size < 0.3 * num.h || l.size > 3.0 * num.h {
        return None;
    }
    if l.inward {
        // the line runs outside the circle: its end, then perhaps a short level landing, then the number
        let mut extra: Vec<usize> = Vec::new();
        let mut d = box_dist(num, l.end);
        for si in seg_grid.near(l.end, l.size * 0.15) {
            let Some(s) = segs.get(si) else { continue };
            if l.segs.contains(&si) || s.len > 4.0 * l.size || between(s.ang, 0.0) > 2.0 * D2R {
                continue;
            }
            let other = if js::hypot(s.a.x - l.end.x, s.a.y - l.end.y) < l.size * 0.15 {
                s.b
            } else if js::hypot(s.b.x - l.end.x, s.b.y - l.end.y) < l.size * 0.15 {
                s.a
            } else {
                continue;
            };
            let e = box_dist(num, other);
            if e <= d + 1e-9 {
                d = e;
                extra = vec![si];
            }
        }
        if d > 1.8 * num.h {
            return None;
        }
        return Some(Fit { score: d / num.h, loc: l.end, far: d > 1.2 * num.h, extra });
    }
    let rel = sub(num.c, l.tip);
    let (perp, t) = ((rel.y * l.away.x - rel.x * l.away.y).abs(), dot(rel, l.away));
    if perp > 1.8 * num.h || t < -num.h || t > l.far + num.w / 2.0 + num.h {
        return None;
    }
    if between(num.rot, axis_of(l.away)) > 5.0 * D2R && between(num.rot, 0.0) > 2.0 * D2R {
        return None;
    }
    let loc = along(l.tip, l.away, js::max(0.0, js::min(t, js::hypot(l.tip.x - l.c.x, l.tip.y - l.c.y))));
    Some(Fit { score: perp / num.h + 0.1, loc, far: t > l.far, extra: Vec::new() })
}

// ------------------------------------------------------------------------------------------------------ extension lines

/// The extension line through a span's end, square to it.
#[derive(Clone, Debug)]
struct Extension {
    /// its end by the object
    far: P2,
    /// how far it runs past the dimension line
    over: f64,
    /// unit, from the span's end to `far`
    out: P2,
    /// every copy of that same line (two dimensions of a chain leave it twice)
    copies: Vec<usize>,
}

/// The straight pieces and the points of the sheet, each with its grid.
struct Lines<'a> {
    segs: &'a [Seg],
    seg_grid: &'a Grid,
    points: &'a [ObjPoint],
    point_grid: &'a Grid,
}

/// The extension line through q, square to the span, or `None`. `own`: the pieces of the dimension lines themselves.
fn extension_at(sp: &Span, q: P2, num: &Num, lines: &Lines, own: &BTreeSet<usize>) -> Option<Extension> {
    let Lines { segs, seg_grid, points, point_grid } = *lines;
    let tol = sp.size * 0.15;
    // (far end, overshoot, score)
    let mut best: Option<(P2, f64, f64)> = None;
    let mut passed: Vec<(usize, P2)> = Vec::new();
    for si in seg_grid.near(q, tol) {
        let Some(s) = segs.get(si) else { continue };
        if !s.single || own.contains(&si) || between(s.ang, sp.ang + PI / 2.0) > 1.5 * D2R {
            continue;
        }
        let (t, d, dist) = on_seg(s, q);
        if d > tol || dist > js::max(tol, 0.9 * num.h) {
            continue;
        }
        let (da, db) = (js::hypot(s.a.x - q.x, s.a.y - q.y), js::hypot(s.b.x - q.x, s.b.y - q.y));
        let (far, near) = if da >= db { (s.a, s.b) } else { (s.b, s.a) };
        let inside = t >= -tol && t <= s.len + tol;
        let over = if inside { js::hypot(near.x - q.x, near.y - q.y) } else { 0.0 };
        if over > 3.0 * num.h {
            continue;
        }
        // An extension line's end past the dimension line is free; an object's edge usually carries on into something.
        // With no overshoot the far end must be free too, so that the edge of an outline is never taken (and later
        // removed) as one. The same line drawn twice, as two dimensions of a chain leave it, does not count.
        let end = if over > tol { near } else { far };
        let touches = point_grid.near(end, tol * 0.2).into_iter().filter_map(|pi| points.get(pi)).any(|p| {
            p.id != s.id && p.ang.is_none_or(|a| between(a, s.ang) > 2.0 * D2R) && js::hypot(p.x - end.x, p.y - end.y) < tol * 0.2
        });
        if touches {
            continue;
        }
        let score = dist + (over - 0.5 * sp.size).abs() * 0.1;
        passed.push((si, far));
        if best.is_none_or(|(_, _, least)| score < least) {
            best = Some((far, over, score));
        }
    }
    let (far, over, _) = best?;
    let copies = passed.iter().filter(|(_, f)| js::hypot(f.x - far.x, f.y - far.y) < tol).map(|(si, _)| *si).collect();
    Some(Extension { far, over, out: unit(sub(far, q)), copies })
}

// ------------------------------------------------------------------------------------------------------ scale

/// `commonScale(ratios)`: the ratio the finds agree on (the fullest band of 0.5 %; a tie goes to the one nearest 1).
pub fn common_scale(ratios: &[Option<f64>]) -> Option<f64> {
    let mut r: Vec<f64> = ratios.iter().flatten().copied().filter(|v| *v > 0.0 && v.is_finite()).collect();
    r.sort_by(|a, b| num_order(*a, *b));
    let mut best: Option<(usize, f64)> = None;
    let mut j = 0usize;
    for (i, ri) in r.iter().enumerate() {
        while r.get(j).is_some_and(|rj| *rj <= ri * (1.0 + SCALE_BAND)) {
            j = j.saturating_add(1);
        }
        let n = j.saturating_sub(i);
        let Some(mid) = r.get(i.saturating_add(n >> 1)).copied() else { continue };
        if best.is_none_or(|(bn, bmid)| n > bn || (n == bn && libm::log(mid).abs() < libm::log(bmid).abs())) {
            best = Some((n, mid));
        }
    }
    let (_, mid) = best?;
    let nice = to_precision(mid, 3);
    Some(if (nice / mid - 1.0).abs() < 5e-4 { nice } else { to_precision(mid, 7) })
}

/// The kind of dimension a find is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Linear,
    Aligned,
    Radius,
    Diameter,
    /// the angle between two rays, written in degrees (MW.1139)
    Angular,
}
impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Linear, Kind::Aligned, Kind::Radius, Kind::Diameter, Kind::Angular];
    /// The dimension's `kind` (and the tail of the reference's `dimreb.kind.*` keys).
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Linear => "linear",
            Kind::Aligned => "aligned",
            Kind::Radius => "radius",
            Kind::Diameter => "diameter",
            Kind::Angular => "angular",
        }
    }
}

/// Why a find is doubtful.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    Units,
    Value,
    Shared,
    NoExt,
    FarText,
}
impl Doubt {
    /// The reference's word (the tail of its `dimreb.doubt.*` keys).
    pub fn key(self) -> &'static str {
        match self {
            Doubt::Units => "units",
            Doubt::Value => "value",
            Doubt::Shared => "shared",
            Doubt::NoExt => "no-ext",
            Doubt::FarText => "far-text",
        }
    }
}

/// What the finder noted about a find (`find.flags`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub shared: bool,
    pub far: bool,
    pub no_ext: bool,
}

/// One dimension found in loose pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub kind: Kind,
    pub p1: P2,
    /// linear and aligned
    pub p2: Option<P2>,
    /// radius and diameter
    pub c: Option<P2>,
    pub loc: P2,
    /// linear
    pub rot: Option<f64>,
    /// the number the text says (`None`: feet and inches that cannot be read for certain)
    pub value: Option<f64>,
    pub decimals: u32,
    pub prefix: Prefix,
    pub comma: bool,
    pub feet: bool,
    pub unit: String,
    /// the number as written
    pub text: String,
    pub text_id: Option<u64>,
    pub text_height: f64,
    /// the layer of the first piece of its line
    pub layer: Option<String>,
    pub flags: Flags,
    /// the drawn size
    pub measured: f64,
    /// number ÷ drawn size
    pub ratio: Option<f64>,
    /// the objects it is made of (an object without an id is `None`)
    pub pieces: Vec<Option<u64>>,
    pub doubt: Option<Doubt>,
}

/// `agrees(find, scale)`: does the number agree with the drawn size at this scale (0.5 %, or the rounding of the
/// digits written)?
pub fn agrees(find: &Find, scale: Option<f64>) -> bool {
    if find.kind == Kind::Angular {
        // an angle has no scale
        return find.value.is_some_and(|v| v > 0.0 && (v - find.measured).abs() <= 0.5001 * 10f64.jpow(-f64::from(find.decimals)) + 1e-9);
    }
    let (Some(value), Some(scale)) = (find.value, scale) else { return false };
    if !(value > 0.0) || !(scale > 0.0) {
        return false;
    }
    let want = find.measured * scale;
    (value - want).abs() <= js::max(SCALE_BAND * want, 0.5001 * 10f64.jpow(-f64::from(find.decimals)))
}

/// `doubtAt(find, scale)`: the doubt of a find at a scale: the first of [`DOUBTS`] that applies.
pub fn doubt_at(find: &Find, scale: Option<f64>) -> Option<Doubt> {
    if find.value.is_none() {
        return Some(Doubt::Units);
    }
    if !agrees(find, scale) {
        return Some(Doubt::Value);
    }
    if find.flags.shared {
        Some(Doubt::Shared)
    } else if find.flags.no_ext {
        Some(Doubt::NoExt)
    } else if find.flags.far {
        Some(Doubt::FarText)
    } else {
        None
    }
}

// ------------------------------------------------------------------------------------------------------ the finder

/// What a search looked at and found (`stats`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub looked: usize,
    pub capped: bool,
    pub numbers: usize,
    pub marks: usize,
    /// by [`Kind::ALL`]: linear, aligned, radius, diameter, angular
    pub kinds: [usize; 5],
    pub doubtful: usize,
}
impl Stats {
    pub fn kind(&self, k: Kind) -> usize {
        let [linear, aligned, radius, diameter, angular] = self.kinds;
        match k {
            Kind::Linear => linear,
            Kind::Aligned => aligned,
            Kind::Radius => radius,
            Kind::Diameter => diameter,
            Kind::Angular => angular,
        }
    }
    fn count(&mut self, k: Kind) {
        let [linear, aligned, radius, diameter, angular] = &mut self.kinds;
        let n = match k {
            Kind::Linear => linear,
            Kind::Aligned => aligned,
            Kind::Radius => radius,
            Kind::Diameter => diameter,
            Kind::Angular => angular,
        };
        *n = n.saturating_add(1);
    }
}

/// The result of [`find_dimensions`].
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// top to bottom, then left to right
    pub finds: Vec<Find>,
    /// numbers ÷ drawn lengths, when the finds agree on one
    pub scale: Option<f64>,
    pub stats: Stats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Thing {
    Span(usize),
    Leader(usize),
}
/// One way a number can be a dimension.
#[derive(Clone, Debug)]
struct Choice {
    num: usize,
    thing: Thing,
    circle: Option<usize>,
    fit: Fit,
    score: f64,
    shared: bool,
}

/// `findDimensions(entities, { exoPerExe })`: the dimensions that lie among these objects as loose pieces.
pub fn find_dimensions(entities: &[&Entity], exo_per_exe: Option<f64>) -> Found {
    let exo_per_exe = exo_per_exe.filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(0.5);
    let capped = entities.len() > MAX_OBJECTS;
    let ents = entities.get(..MAX_OBJECTS).unwrap_or(entities);
    let mut stats = Stats { looked: ents.len(), capped, ..Stats::default() };
    let nums = numbers_of(ents);
    stats.numbers = nums.len();
    let angs = angles_of(ents);
    let nothing = |stats: Stats| Found { finds: Vec::new(), scale: None, stats };
    let mut hs: Vec<f64> = if nums.is_empty() { angs.iter().map(|n| n.h).collect() } else { nums.iter().map(|n| n.h).collect() };
    hs.sort_by(|a, b| num_order(*a, *b));
    let (Some(max_h), Some(mid_h)) = (hs.last().copied(), hs.get(hs.len() >> 1).copied()) else { return nothing(stats) };
    let cell = js::max(mid_h * 4.0, 1e-9);

    let (segs, curves, points) = segments_of(ents);
    let mut seg_grid = Grid::new(cell);
    for (i, s) in segs.iter().enumerate() {
        seg_grid.add_segment(s.a, s.b, i);
    }
    let mut point_grid = Grid::new(cell);
    for (i, p) in points.iter().enumerate() {
        point_grid.add_point(pt(p.x, p.y), i);
    }

    let mut marks: Vec<Mark> = Vec::new();
    let mut entries = find_marks(ents, &segs, &seg_grid, max_h, &mut marks);
    stats.marks = entries.iter().map(|e| e.mark).collect::<BTreeSet<usize>>().len();

    let spans = spans_of(&mut entries, &marks, &segs, &seg_grid);
    let cg = curve_grid(&curves, cell);
    let leaders = radial_leaders(&entries, &marks, &curves, &cg, &segs, &seg_grid);
    let mut span_grid = Grid::new(cell);
    for (i, sp) in spans.iter().enumerate() {
        span_grid.add_segment(along(sp.q1, sp.u, -2.0 * sp.size), along(sp.q2, sp.u, 2.0 * sp.size), i);
    }
    let mut leader_grid = Grid::new(cell);
    for (i, l) in leaders.iter().enumerate() {
        leader_grid.add_segment(l.tip, l.end, i);
    }

    // every way a number can be a dimension, best fits first
    let mut options: Vec<Choice> = Vec::new();
    for (ni, num) in nums.iter().enumerate() {
        let around = num.w / 2.0 + 6.0 * num.h;
        if num.prefix != Prefix::None {
            for li in leader_grid.near(num.c, around) {
                let Some(l) = leaders.get(li) else { continue };
                if let Some(f) = fit_leader(l, num, &segs, &seg_grid) {
                    options.push(Choice { num: ni, thing: Thing::Leader(li), circle: None, score: f.score, fit: f, shared: false });
                }
            }
        }
        for si in span_grid.near(num.c, around) {
            let Some(sp) = spans.get(si) else { continue };
            let Some(f) = fit_span(sp, num) else { continue };
            let mut k: Option<usize> = None;
            if num.prefix == Prefix::D && !sp.outside {
                // two heads on opposite sides of a circle
                let mid = along(sp.q1, sp.u, sp.len / 2.0);
                k = cg.near(sp.q1, sp.size).into_iter().find(|ci| {
                    curves.get(*ci).is_some_and(|c| {
                        js::hypot(c.cx - mid.x, c.cy - mid.y) <= js::max(0.15 * sp.size, 0.005 * c.r)
                            && (2.0 * c.r - sp.len).abs() <= js::max(0.2 * sp.size, 0.002 * c.r)
                    })
                });
            }
            let score = f.score - (if k.is_some() { 1.0 } else { 0.0 });
            options.push(Choice { num: ni, thing: Thing::Span(si), circle: k, fit: f, score, shared: false });
        }
    }
    options.sort_by(|a, b| num_order(a.score, b.score));

    let entry_mark = |i: usize| entries.get(i).map(|e| e.mark);
    // the marks of a choice: a span's two, a leader's one
    let marks_of = |o: &Choice| -> Vec<usize> {
        match o.thing {
            Thing::Span(si) => {
                spans.get(si).map_or_else(Vec::new, |sp| [entry_mark(sp.a), entry_mark(sp.b)].into_iter().flatten().collect())
            }
            Thing::Leader(li) => leaders.get(li).map_or_else(Vec::new, |l| vec![l.m]),
        }
    };
    let arrows_of = |o: &Choice| -> Vec<usize> {
        marks_of(o).into_iter().filter(|m| marks.get(*m).is_some_and(|x| x.kind == MarkKind::Arrow)).collect()
    };
    let (mut used_num, mut used_thing, mut used_arrow) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let mut taken: Vec<Choice> = Vec::new();
    for o in &options {
        let arrows = arrows_of(o);
        if used_num.contains(&o.num) || used_thing.contains(&o.thing) || arrows.iter().any(|m| used_arrow.contains(m)) {
            continue;
        }
        used_num.insert(o.num);
        used_thing.insert(o.thing);
        used_arrow.extend(arrows);
        taken.push(o.clone());
    }
    // a second number just as close to a dimension already given away is listed, doubtful
    for o in &options {
        if used_num.contains(&o.num) || !matches!(o.thing, Thing::Span(_)) || !used_thing.contains(&o.thing) || o.score > 1.4 || o.fit.far {
            continue;
        }
        used_num.insert(o.num);
        taken.push(Choice { shared: true, ..o.clone() });
    }

    // the pieces of a choice's own line
    let line_segs = |o: &Choice| -> Vec<usize> {
        match o.thing {
            Thing::Span(si) => spans.get(si).map_or_else(Vec::new, |sp| sp.segs.iter().map(|x| x.s).collect()),
            Thing::Leader(li) => leaders.get(li).map_or_else(Vec::new, |l| l.segs.iter().chain(o.fit.extra.iter()).copied().collect()),
        }
    };
    let mut own_segs: BTreeSet<usize> = BTreeSet::new();
    for o in &taken {
        own_segs.extend(line_segs(o));
    }

    let mut finds: Vec<Find> = Vec::new();
    // (find, span, the extension line at each end, number)
    let mut pending: Vec<(usize, usize, [Option<Extension>; 2], usize)> = Vec::new();
    for o in &taken {
        let Some(num) = nums.get(o.num) else { continue };
        let mut pieces = IdSet::default();
        for id in &num.ids {
            pieces.add(*id);
        }
        let own = line_segs(o);
        for s in own.iter().filter_map(|si| segs.get(*si)) {
            if s.single {
                pieces.add(s.id);
            }
        }
        for m in marks_of(o).into_iter().filter_map(|mi| marks.get(mi)) {
            for id in &m.ids {
                pieces.add(*id);
            }
        }
        let mut f = Find {
            kind: Kind::Linear,
            p1: pt(0.0, 0.0),
            p2: None,
            c: None,
            loc: pt(0.0, 0.0),
            rot: None,
            value: num.value,
            decimals: num.decimals,
            prefix: num.prefix,
            comma: num.comma,
            feet: num.feet,
            unit: num.unit.clone(),
            text: num.raw.clone(),
            text_id: num.id,
            text_height: num.h,
            layer: own.first().and_then(|si| segs.get(*si)).and_then(|s| s.layer.clone()),
            flags: Flags { shared: o.shared, far: o.fit.far, no_ext: false },
            measured: 0.0,
            ratio: None,
            pieces: Vec::new(),
            doubt: None,
        };
        let leader = if let Thing::Leader(li) = o.thing { leaders.get(li) } else { None };
        let span = if let Thing::Span(si) = o.thing { spans.get(si).map(|sp| (si, sp)) } else { None };
        let curve = leader.map(|l| l.k).or(o.circle).and_then(|ki| curves.get(ki));
        if let Some(k) = curve {
            let c = pt(k.cx, k.cy);
            f.kind = if num.prefix == Prefix::R { Kind::Radius } else { Kind::Diameter };
            f.c = Some(c);
            let size = if let Some(l) = leader {
                f.p1 = l.tip;
                f.loc = o.fit.loc;
                l.size
            } else if let Some((_, sp)) = span {
                f.p1 = sp.q2;
                f.loc = along(sp.q1, sp.u, js::max(0.0, js::min(sp.len, dot(sub(num.c, sp.q1), sp.u))));
                sp.size
            } else {
                continue;
            };
            let r = js::hypot(f.p1.x - c.x, f.p1.y - c.y);
            f.measured = if f.kind == Kind::Radius { r } else { 2.0 * r };
            // the little cross at the centre that goes with it
            for si in seg_grid.near(c, size) {
                let Some(s) = segs.get(si) else { continue };
                if !s.single || s.len > 1.3 * size || s.len < 0.7 * size || (between(s.ang, 0.0) > D2R && between(s.ang, PI / 2.0) > D2R) {
                    continue;
                }
                if js::hypot(s.a.x + s.u.x * s.len / 2.0 - c.x, s.a.y + s.u.y * s.len / 2.0 - c.y) < 0.1 * size {
                    pieces.add(s.id);
                    own_segs.insert(si);
                }
            }
        } else if let Some((si, sp)) = span {
            let lines = Lines { segs: &segs, seg_grid: &seg_grid, points: &points, point_grid: &point_grid };
            let ends = [sp.q1, sp.q2].map(|q| extension_at(sp, q, num, &lines, &own_segs));
            for ext in ends.iter().flatten() {
                for s in ext.copies.iter().filter_map(|ci| segs.get(*ci)) {
                    pieces.add(s.id);
                }
            }
            f.flags.no_ext = ends.iter().all(Option::is_none);
            f.measured = sp.len;
            pending.push((finds.len(), si, ends, o.num));
        } else {
            continue;
        }
        f.pieces = pieces.list;
        finds.push(f);
    }

    // origins last: a dimension's own pieces are never taken for the object it measures
    let mut claimed: Vec<Option<u64>> = finds.iter().flat_map(|f| f.pieces.iter().copied()).collect();
    claimed.sort_unstable();
    claimed.dedup();
    let claimed_has = |id: Option<u64>| claimed.binary_search(&id).is_ok();
    for (fi, si, ends, ni) in &pending {
        let (Some(sp), Some(num)) = (spans.get(*si), nums.get(*ni)) else { continue };
        let origin = |q: P2, ext: &Option<Extension>| match ext {
            Some(ext) => origin_of(ext, num, exo_per_exe, &claimed_has, &points, &point_grid),
            None => q,
        };
        let [e1, e2] = ends;
        let (p1, p2) = (origin(sp.q1, e1), origin(sp.q2, e2));
        let Some(f) = finds.get_mut(*fi) else { continue };
        f.p1 = p1;
        f.p2 = Some(p2);
        f.loc = along(sp.q1, sp.u, sp.len / 2.0);
        let (level, upright) = (between(sp.ang, 0.0) < 0.2 * D2R, between(sp.ang, PI / 2.0) < 0.2 * D2R);
        let parallel = between(axis_of(sub(p2, p1)), sp.ang) < 1e-4;
        if level || upright || !parallel {
            f.kind = Kind::Linear;
            f.rot = Some(if level {
                0.0
            } else if upright {
                PI / 2.0
            } else {
                sp.ang
            });
        } else {
            f.kind = Kind::Aligned;
        }
    }

    // angular dimensions (MW.1139): what the older readers took is not taken again
    {
        let mut taken2: BTreeSet<Option<u64>> = finds.iter().flat_map(|f| f.pieces.iter().copied()).collect();
        let mut arcs: Vec<ArcPiece> =
            curves.iter().map(|k| ArcPiece { cx: k.cx, cy: k.cy, r: k.r, a0: k.a0, a1: k.a1, ids: vec![k.id] }).collect();
        if !angs.is_empty() {
            arcs.extend(chain_curves(&segs, cell));
        }
        for mut f in read_angles(&angs, &marks, &arcs, &taken2, &segs, &seg_grid, cell) {
            f.layer = ents.iter().find(|e| e.id == f.text_id).and_then(|e| e.layer.clone());
            taken2.extend(f.pieces.iter().copied());
            finds.push(f);
        }
    }
    for f in &mut finds {
        f.ratio = match f.value {
            Some(v) if f.kind != Kind::Angular && v > 0.0 && f.measured > 0.0 => Some(v / f.measured),
            _ => None,
        };
    }
    let ratios: Vec<Option<f64>> = finds.iter().filter(|f| !f.flags.shared).map(|f| f.ratio).collect();
    let scale = common_scale(&ratios);
    for f in &mut finds {
        f.doubt = doubt_at(f, scale);
        stats.count(f.kind);
        if f.doubt.is_some() {
            stats.doubtful = stats.doubtful.saturating_add(1);
        }
    }
    // `b.loc.y - a.loc.y || a.loc.x - b.loc.x`
    finds.sort_by(|a, b| num_order(b.loc.y, a.loc.y).then(num_order(a.loc.x, b.loc.x)));
    Found { finds, scale, stats }
}

/// Where the extension line started: an object's point just beyond its far end, else the style's offset, else the end.
/// `claimed`: is this id a piece of some find (those are never taken for the object a dimension measures)?
fn origin_of(
    ext: &Extension,
    num: &Num,
    exo_per_exe: f64,
    claimed: &dyn Fn(Option<u64>) -> bool,
    points: &[ObjPoint],
    point_grid: &Grid,
) -> P2 {
    let tol = 0.06 * num.h;
    let mut best: Option<(f64, P2)> = None;
    for pi in point_grid.near(ext.far, 1.6 * num.h) {
        let Some(p) = points.get(pi) else { continue };
        if claimed(p.id) {
            continue;
        }
        let r = pt(p.x - ext.far.x, p.y - ext.far.y);
        let (t, d) = (dot(r, ext.out), (r.y * ext.out.x - r.x * ext.out.y).abs());
        if d > tol || t < -tol || t > 1.5 * num.h {
            continue;
        }
        if best.is_none_or(|(least, _)| t < least) {
            best = Some((t, pt(p.x, p.y)));
        }
    }
    if let Some((_, p)) = best {
        return p;
    }
    along(ext.far, ext.out, js::min(ext.over, 2.0 * num.h) * exo_per_exe)
}

// ------------------------------------------------------------------------------------------------------ angles (MW.1139)

const TAU: f64 = 2.0 * PI;
fn norm(a: f64) -> f64 {
    ((a % TAU) + TAU) % TAU
}

/// An angle number as written: digits and a degree sign.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleNumber {
    pub value: f64,
    pub decimals: u32,
    pub comma: bool,
}

/// `parseAngle(raw)`: an angle number: digits and a degree sign (`°` or `%%d`). Minutes and seconds are not read.
pub fn parse_angle(raw: &str) -> Option<AngleNumber> {
    let s: Vec<char> = js::trim(raw).chars().collect();
    let n = digits_at(&s, 0);
    if !(1..=3).contains(&n) {
        return None;
    }
    let mut i = n;
    let whole = text_of(&s, 0, n);
    let mut frac = String::new();
    let mut comma = false;
    if let Some(sep) = s.get(i).copied().filter(|c| *c == '.' || *c == ',') {
        let f = digits_at(&s, i.saturating_add(1));
        if f > 0 {
            frac = text_of(&s, i.saturating_add(1), i.saturating_add(1).saturating_add(f));
            comma = sep == ',';
            i = i.saturating_add(1).saturating_add(f);
        }
    }
    while s.get(i).is_some_and(|c| js::is_ws(*c)) {
        i = i.saturating_add(1);
    }
    let tail = text_of(&s, i, s.len());
    if !matches!(tail.as_str(), "\u{B0}" | "\u{BA}" | "%%d" | "%%D") {
        return None;
    }
    let value = js::str_to_number(&if frac.is_empty() { whole } else { format!("{whole}.{frac}") });
    (value > 0.0 && value <= 360.0).then(|| AngleNumber { value, decimals: u32::try_from(frac.len()).unwrap_or(u32::MAX), comma })
}

/// A text that is an angle, with where it stands.
#[derive(Clone, Debug)]
struct AngNum {
    value: f64,
    decimals: u32,
    comma: bool,
    c: P2,
    w: f64,
    h: f64,
    rot: f64,
    raw: String,
    id: Option<u64>,
    ids: Vec<Option<u64>>,
}

/// `^\d{1,3}(?:[.,]\d+)?$`
fn is_bare_angle(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    let n = digits_at(&c, 0);
    if !(1..=3).contains(&n) {
        return false;
    }
    if n == c.len() {
        return true;
    }
    matches!(c.get(n), Some('.' | ','))
        && digits_at(&c, n.saturating_add(1)) > 0
        && n.saturating_add(1).saturating_add(digits_at(&c, n.saturating_add(1))) == c.len()
}

/// `anglesOf(ents)`: the texts that are angles. A degree sign drawn as its own text right after the number is joined to
/// it.
fn angles_of(ents: &[&Entity]) -> Vec<AngNum> {
    let texts: Vec<(&Entity, &Text)> = ents
        .iter()
        .filter_map(|e| match &e.geo {
            Geo::Text(t) if t.h > 0.0 && !js::truthy(e.extra.get("attdef")) => Some((*e, t)),
            _ => None,
        })
        .collect();
    let signs: Vec<(&Entity, &Text)> =
        texts.iter().copied().filter(|(_, t)| matches!(js::trim(&t.s), "\u{B0}" | "\u{BA}" | "%%d" | "%%D")).collect();
    let mut out = Vec::new();
    for (e, t) in &texts {
        let mut raw = js::trim(&t.s).to_string();
        let mut p = parse_angle(&raw);
        let (mut c, mut w, h, rot) = text_info(t);
        let mut ids = vec![e.id];
        if p.is_none() && !signs.is_empty() && is_bare_angle(&raw) {
            let u = pt(rot.jcos(), rot.jsin());
            for (se, st) in &signs {
                if between(js::or(st.rot, 0.0), rot) > 2.0 * D2R {
                    continue;
                }
                let (sc, sw, _, _) = text_info(st);
                let d = sub(sc, c);
                let gap = dot(d, u) - (w + sw) / 2.0;
                if gap > -0.4 * t.h && gap < 0.8 * t.h && (d.y * u.x - d.x * u.y).abs() < 0.6 * t.h {
                    raw.push('\u{B0}');
                    p = parse_angle(&raw);
                    ids.push(se.id);
                    c = along(c, u, (sw + js::max(0.0, gap)) / 2.0);
                    w += sw + js::max(0.0, gap);
                    break;
                }
            }
        }
        if let Some(p) = p {
            out.push(AngNum { value: p.value, decimals: p.decimals, comma: p.comma, c, w, h, rot, raw, id: e.id, ids });
        }
    }
    out
}

/// An arc to read an angle on: an arc or circle object, or a run of short straight pieces that lie on one circle.
#[derive(Clone, Debug)]
struct ArcPiece {
    cx: f64,
    cy: f64,
    r: f64,
    a0: f64,
    a1: f64,
    ids: Vec<Option<u64>>,
}

/// `chainCurves(segs, cell)`: arcs that are not one object: a run of short straight pieces whose corners all lie on one
/// circle (a PDF page gives them so).
fn chain_curves(segs: &[Seg], cell: f64) -> Vec<ArcPiece> {
    let mut out = Vec::new();
    let tol = js::max(1e-9, cell * 1e-4);
    let key = |p: P2| (cell_key(js::round(p.x / tol)), cell_key(js::round(p.y / tol)));
    let mut ends: BTreeMap<(u64, u64), Vec<usize>> = BTreeMap::new();
    for (i, s) in segs.iter().enumerate() {
        for p in [s.a, s.b] {
            ends.entry(key(p)).or_default().push(i);
        }
    }
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for (s0, sg0) in segs.iter().enumerate() {
        if used.contains(&s0) {
            continue;
        }
        for start_is_a in [true, false] {
            let start = if start_is_a { sg0.a } else { sg0.b };
            if used.contains(&s0) || ends.get(&key(start)).map_or(0, Vec::len) != 1 {
                continue;
            }
            let mut pts = vec![start];
            let mut run = vec![s0];
            let mut at = if start_is_a { sg0.b } else { sg0.a };
            let mut prev = s0;
            loop {
                pts.push(at);
                let here: &[usize] = ends.get(&key(at)).map_or(&[], Vec::as_slice);
                let next: Vec<usize> = here.iter().copied().filter(|x| *x != prev).collect();
                let (Some(n), 1, 2) = (next.first().copied(), next.len(), here.len()) else { break };
                if run.contains(&n) || run.len() > 5000 {
                    break;
                }
                run.push(n);
                let Some(sn) = segs.get(n) else { break };
                at = if key(sn.a) == key(at) { sn.b } else { sn.a };
                prev = n;
            }
            if run.len() < 3 {
                continue;
            }
            let (Some(a), Some(b), Some(c)) = (pts.first().copied(), pts.get(pts.len() >> 1).copied(), pts.last().copied()) else {
                continue;
            };
            let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
            if d.abs() < 1e-12 || d.is_nan() {
                continue;
            }
            let (a2, b2, c2) = (a.x * a.x + a.y * a.y, b.x * b.x + b.y * b.y, c.x * c.x + c.y * c.y);
            let ux = (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d;
            let uy = (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d;
            let r = js::hypot(a.x - ux, a.y - uy);
            if !(r > 0.0) {
                continue;
            }
            let mut good = true;
            let (mut total, mut sign) = (0.0f64, 0.0f64);
            let first = (a.y - uy).jatan2(a.x - ux);
            let mut last = first;
            for q in pts.iter().skip(1) {
                if (js::hypot(q.x - ux, q.y - uy) - r).abs() > 0.003 * r + 1e-9 {
                    good = false;
                    break;
                }
                let mut turn = (q.y - uy).jatan2(q.x - ux) - last;
                turn = ((turn + PI) % TAU + TAU) % TAU - PI;
                if sign == 0.0 || sign.is_nan() {
                    sign = js::sign(turn);
                }
                if js::sign(turn) != sign || turn.abs() > 1.2 {
                    good = false;
                }
                total += turn;
                last += turn;
                if !good {
                    break;
                }
            }
            if !good || total.abs() >= TAU - 0.05 || total.is_nan() {
                continue;
            }
            used.extend(run.iter().copied());
            let a0 = if total > 0.0 { first } else { first + total };
            let mut ids: Vec<Option<u64>> = Vec::new();
            for x in run.iter().filter_map(|i| segs.get(*i)) {
                if !ids.contains(&x.id) {
                    ids.push(x.id);
                }
            }
            out.push(ArcPiece { cx: ux, cy: uy, r, a0: norm(a0), a1: norm(a0) + total.abs(), ids });
        }
    }
    out
}

/// Arcs that lie on one circle.
struct CircleGroup {
    cx: f64,
    cy: f64,
    r: f64,
    parts: Vec<(f64, f64, Vec<Option<u64>>)>,
}

/// `circleGroups(curves)`: groups of arcs that lie on one circle.
fn circle_groups(curves: &[ArcPiece]) -> Vec<CircleGroup> {
    let mut groups: Vec<CircleGroup> = Vec::new();
    for k in curves {
        let at = groups.iter().position(|x| {
            (x.cx - k.cx).abs() <= 0.004 * x.r + 1e-9
                && (x.cy - k.cy).abs() <= 0.004 * x.r + 1e-9
                && (x.r - k.r).abs() <= 0.004 * x.r + 1e-9
        });
        let gi = at.unwrap_or_else(|| {
            groups.push(CircleGroup { cx: k.cx, cy: k.cy, r: k.r, parts: Vec::new() });
            groups.len().saturating_sub(1)
        });
        let mut span = ((k.a1 - k.a0) % TAU + TAU) % TAU;
        if span == 0.0 || span.is_nan() {
            span = TAU;
        }
        if let Some(g) = groups.get_mut(gi) {
            g.parts.push((norm(k.a0), span, k.ids.clone()));
        }
    }
    groups
}

/// One arrow head on a circle: the mark, its angle round the circle, and the way it points (+1: the way the angle grows).
#[derive(Clone, Copy)]
struct Head {
    m: usize,
    th: f64,
    dir: f64,
}

struct AngleOption {
    g: usize,
    a: Head,
    b: Head,
    num: usize,
    sweep: f64,
    mid: f64,
    size: f64,
    far: bool,
    score: f64,
}

/// `readAngles(...)`: angular dimensions: an arc (broken by its number or whole) with an arrow head at each end lying
/// along the arc, and a number with a degree sign by the middle. Pairs the heads on one circle, in both senses; the arc
/// must be drawn between them.
fn read_angles(
    angs: &[AngNum],
    marks: &[Mark],
    curves: &[ArcPiece],
    claimed: &BTreeSet<Option<u64>>,
    segs: &[Seg],
    seg_grid: &Grid,
    cell: f64,
) -> Vec<Find> {
    let mut finds = Vec::new();
    let arrows: Vec<usize> = marks
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind == MarkKind::Arrow && !m.ids.iter().any(|id| claimed.contains(id)))
        .map(|(i, _)| i)
        .collect();
    if angs.is_empty() || arrows.len() < 2 || curves.is_empty() {
        return finds;
    }
    let groups = circle_groups(curves);
    let mut cg = Grid::new(cell);
    for (gi, g) in groups.iter().enumerate() {
        let n = js::min(2000.0, (TAU * g.r / (cell / 2.0)).ceil());
        let n = js::max(8.0, n);
        let mut j = 0.0f64;
        while j <= n {
            let a = j * TAU / n;
            cg.add_point(pt(g.cx + g.r * a.jcos(), g.cy + g.r * a.jsin()), gi);
            j += 1.0;
        }
    }
    // group → heads, groups in the order their first head was found
    let mut heads: Vec<(usize, Vec<Head>)> = Vec::new();
    for mi in &arrows {
        let Some(m) = marks.get(*mi) else { continue };
        for gi in cg.near(m.pos, m.size) {
            let Some(g) = groups.get(gi) else { continue };
            let rad = js::hypot(m.pos.x - g.cx, m.pos.y - g.cy);
            if (rad - g.r).abs() > js::max(0.12 * m.size, 0.004 * g.r) {
                continue;
            }
            let th = (m.pos.y - g.cy).jatan2(m.pos.x - g.cx);
            let t = pt(-th.jsin(), th.jcos());
            let along2 = dot(m.dir, t);
            if along2.abs() < (10.0 * D2R).jcos() {
                continue;
            }
            let at = match heads.iter().position(|(h, _)| *h == gi) {
                Some(at) => at,
                None => {
                    heads.push((gi, Vec::new()));
                    heads.len().saturating_sub(1)
                }
            };
            if let Some((_, l)) = heads.get_mut(at)
                && !l.iter().any(|h| h.m == *mi)
            {
                l.push(Head { m: *mi, th: norm(th), dir: js::sign(along2) });
            }
        }
    }
    let mut options: Vec<AngleOption> = Vec::new();
    for (gi, hs) in &heads {
        let Some(g) = groups.get(*gi) else { continue };
        if hs.len() < 2 || hs.len() > 60 {
            continue;
        }
        for a in hs {
            for b in hs {
                let (Some(ma), Some(mb)) = (marks.get(a.m), marks.get(b.m)) else { continue };
                if a.m == b.m {
                    continue;
                }
                let sweep = norm(b.th - a.th);
                if !(sweep * g.r > 0.2 * ma.size) || sweep > TAU - 0.01 {
                    continue;
                }
                let size = (ma.size + mb.size) / 2.0;
                if mb.size > 1.4 * ma.size || mb.size < ma.size / 1.4 {
                    continue;
                }
                // inside: the start head points back (against the growing angle), the end head forward; outside: the other way
                let inside = a.dir < 0.0 && b.dir > 0.0;
                let outside = a.dir > 0.0 && b.dir < 0.0;
                if !inside && !outside {
                    continue;
                }
                // the arc is drawn from the start to the end, except for a break the number sits in
                let reach = js::max(0.6 * size, 0.01 * g.r) / g.r;
                let n = js::max(8.0, js::min(720.0, (sweep * g.r / (0.25 * size)).ceil()));
                let mut gaps: Vec<[f64; 2]> = Vec::new();
                let mut open: Option<[f64; 2]> = None;
                let mut any = false;
                let mut i = 0.0f64;
                while i <= n {
                    let phi = a.th + sweep * i / n;
                    let at = sweep * i / n;
                    let cov = g.parts.iter().any(|(a0, span, _)| norm(phi - a0 + reach) <= span + 2.0 * reach);
                    if cov {
                        any = true;
                    }
                    if !cov && open.is_none() {
                        open = Some([at, at]);
                    } else if !cov {
                        if let Some(o) = open.as_mut() {
                            o[1] = at;
                        }
                    } else if let Some(o) = open.take() {
                        gaps.push(o);
                    }
                    i += 1.0;
                }
                if let Some(o) = open {
                    gaps.push(o);
                }
                if !any || gaps.len() > 1 {
                    continue;
                }
                let mid = a.th + sweep / 2.0;
                for (ni, num) in angs.iter().enumerate() {
                    let rel = sub(num.c, pt(g.cx, g.cy));
                    let dr = js::hypot(rel.x, rel.y);
                    let rel_ang = rel.y.jatan2(rel.x);
                    if (dr - g.r).abs() > 1.8 * num.h + 0.5 * num.w * (num.rot - rel_ang - PI / 2.0).jsin().abs() {
                        continue;
                    }
                    if size < 0.3 * num.h || size > 3.0 * num.h {
                        continue;
                    }
                    let mut off = ((rel_ang - mid) % TAU + TAU) % TAU;
                    if off > PI {
                        off -= TAU;
                    }
                    let off_len = off.abs() * g.r;
                    if off_len > sweep * g.r / 2.0 + num.w / 2.0 + 2.5 * size {
                        continue;
                    }
                    let tan = rel_ang + PI / 2.0;
                    if between(num.rot, tan) > 15.0 * D2R && between(num.rot, 0.0) > 2.0 * D2R {
                        continue;
                    }
                    if let Some(gap) = gaps.first() {
                        // the broken form: the number is in the gap
                        let gc = a.th + (gap[0] + gap[1]) / 2.0;
                        let mut d = ((rel_ang - gc) % TAU + TAU) % TAU;
                        if d > PI {
                            d -= TAU;
                        }
                        if d.abs() * g.r > (gap[1] - gap[0]) * g.r / 2.0 + 0.5 * num.h || (gap[1] - gap[0]) * g.r > num.w + 4.0 * num.h {
                            continue;
                        }
                    }
                    options.push(AngleOption {
                        g: *gi,
                        a: *a,
                        b: *b,
                        num: ni,
                        sweep,
                        mid,
                        size,
                        far: off_len > js::max(1.5 * num.h, sweep * g.r * 0.04),
                        score: (dr - g.r).abs() / num.h
                            + off_len / js::max(sweep * g.r, 4.0 * num.h) * 2.0
                            + (if inside { 0.0 } else { 0.3 }),
                    });
                }
            }
        }
    }
    options.sort_by(|x, y| num_order(x.score, y.score));
    let (mut used_num, mut used_head): (BTreeSet<usize>, BTreeSet<usize>) = (BTreeSet::new(), BTreeSet::new());
    for o in &options {
        let (Some(g), Some(num), Some(ma), Some(mb)) = (groups.get(o.g), angs.get(o.num), marks.get(o.a.m), marks.get(o.b.m)) else {
            continue;
        };
        let deg = o.sweep / D2R;
        let tol = 0.5001 * 10f64.jpow(-f64::from(num.decimals)) + 1e-9;
        if used_num.contains(&o.num) || used_head.contains(&o.a.m) || used_head.contains(&o.b.m) {
            continue;
        }
        // the reflex side: the number fits 360 minus the sweep, not the sweep
        if (num.value - deg).abs() > tol && (num.value - (360.0 - deg)).abs() <= tol {
            continue;
        }
        used_num.insert(o.num);
        used_head.insert(o.a.m);
        used_head.insert(o.b.m);
        let pol = |th: f64, r: f64| pt(g.cx + r * th.jcos(), g.cy + r * th.jsin());
        let mut pieces = IdSet::default();
        for id in &num.ids {
            pieces.add(*id);
        }
        for id in ma.ids.iter().chain(mb.ids.iter()) {
            pieces.add(*id);
        }
        for (a0, span, ids) in &g.parts {
            let rel = norm(a0 - o.a.th + 1e-6);
            if rel <= o.sweep + 1e-3 || rel + span > TAU + 1e-3 {
                for id in ids {
                    pieces.add(*id);
                }
            }
        }
        // the sides: the far end of the extension line drawn on each ray, else the end of the arc
        let mut side = |th: f64| -> P2 {
            let u = pt(th.jcos(), th.jsin());
            let c = pt(g.cx, g.cy);
            let mut best: Option<(usize, f64)> = None;
            for si in seg_grid.near(pol(th, g.r), 4.0 * o.size) {
                let Some(s) = segs.get(si) else { continue };
                if !s.single || claimed.contains(&s.id) {
                    continue;
                }
                let (sa, sb) = (dot(sub(s.a, c), u), dot(sub(s.b, c), u));
                let perp = |p: P2| ((p.y - c.y) * u.x - (p.x - c.x) * u.y).abs();
                if perp(s.a) > 0.15 * o.size || perp(s.b) > 0.15 * o.size {
                    continue;
                }
                let (lo, hi) = (js::min(sa, sb), js::max(sa, sb));
                if lo < 0.15 * o.size || lo > g.r || hi < g.r + 0.2 * o.size || hi > g.r + 3.0 * o.size {
                    continue;
                }
                if best.is_none_or(|(_, h)| hi > h) {
                    best = Some((si, hi));
                }
            }
            match best {
                Some((si, hi)) => {
                    if let Some(s) = segs.get(si) {
                        pieces.add(s.id);
                    }
                    pol(th, hi)
                }
                None => pol(th, g.r),
            }
        };
        let p1 = side(o.a.th);
        let p2 = side(o.b.th);
        finds.push(Find {
            kind: Kind::Angular,
            p1,
            p2: Some(p2),
            c: Some(pt(g.cx, g.cy)),
            loc: pol(o.mid, g.r),
            rot: None,
            value: Some(num.value),
            decimals: num.decimals,
            prefix: Prefix::None,
            comma: num.comma,
            feet: false,
            unit: "\u{B0}".to_string(),
            text: num.raw.clone(),
            text_id: num.id,
            text_height: num.h,
            layer: None,
            flags: Flags { shared: false, far: o.far, no_ext: false },
            measured: deg,
            ratio: None,
            pieces: pieces.list,
            doubt: None,
        });
    }
    finds
}

#[cfg(test)]
mod tests {
    //! The finder against the reference's own checks (`tests/tools/cadcraft-test/dim-rebuild.mjs`, in its order): the
    //! loose pieces are what EXPLODE leaves of our own dimensions, and hand-made ones for the forms we do not draw.
    //! The briefs (kind, number, drawn size, doubt, pieces) and the tables of `parseNumber` and `commonScale` are
    //! 0.14.0's `dim-rebuild.js` run under node on the same objects.

    use super::*;
    use crate::corners::explode_entity;
    use serde_json::{Value, json};

    /// Objects with ids in the order they are made, as the reference's `mk`.
    struct Sheet {
        next: u64,
    }
    impl Sheet {
        fn new() -> Sheet {
            Sheet { next: 1 }
        }
        fn mk(&mut self, v: Value) -> Entity {
            let mut e = Entity::from_value(&v);
            e.layer.get_or_insert_with(|| "0".into());
            e.id = Some(self.next);
            self.next += 1;
            e
        }
        fn line(&mut self, a: (f64, f64), b: (f64, f64)) -> Entity {
            self.mk(json!({ "type": "line", "x1": a.0, "y1": a.1, "x2": b.0, "y2": b.1 }))
        }
        fn text(&mut self, s: &str, at: (f64, f64)) -> Entity {
            self.mk(json!({ "type": "text", "s": s, "x": at.0, "y": at.1, "h": 2.5, "rot": 0, "ha": "center", "va": "middle" }))
        }
        /// A filled arrow head 2.5 long, its tip at `tip`, pointing along `ang`.
        fn head(&mut self, tip: (f64, f64), ang: f64) -> Entity {
            let s = 2.5;
            let b = (tip.0 - ang.cos() * s, tip.1 - ang.sin() * s);
            let n = (-ang.sin() * s / 6.0, ang.cos() * s / 6.0);
            self.mk(json!({ "type": "hatch", "solid": true, "loops": [[tip.0, tip.1, b.0 + n.0, b.1 + n.1, b.0 - n.0, b.1 - n.1, tip.0, tip.1]] }))
        }
        /// A line with a head at each end and a number above its middle: no extension lines.
        fn hand(&mut self, x0: f64, x1: f64, y: f64, s: &str) -> Vec<Entity> {
            vec![self.line((x0, y), (x1, y)), self.head((x0, y), PI), self.head((x1, y), 0.0), self.text(s, ((x0 + x1) / 2.0, y + 2.0))]
        }
        /// What EXPLODE leaves of a dimension (`d`: its kind and points; `st`: style overrides).
        fn explode(&mut self, d: Value, st: Value) -> Vec<Entity> {
            let mut m = d.as_object().cloned().expect("an object");
            m.insert("type".into(), json!("dim"));
            m.insert("layer".into(), json!("0"));
            m.insert("text".into(), json!(""));
            m.insert("st".into(), st);
            let parts = explode_entity(&Entity::from_value(&Value::Object(m)), None).expect("a dimension explodes");
            parts
                .into_iter()
                .map(|mut e| {
                    e.id = Some(self.next);
                    self.next += 1;
                    e
                })
                .collect()
        }
    }

    fn rot(x: f64, y: f64, a: f64) -> (f64, f64) {
        (x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos())
    }
    fn xy(p: (f64, f64)) -> Value {
        json!({ "x": p.0, "y": p.1 })
    }
    fn find(ents: &[Entity]) -> Found {
        find_dimensions(&ents.iter().collect::<Vec<_>>(), None)
    }
    /// `[kind, number, drawn size to three places, doubt, pieces]` per find, as the node runs print them.
    fn brief(r: &Found) -> Vec<(&'static str, String, String, &'static str, usize)> {
        r.finds
            .iter()
            .map(|f| (f.kind.as_str(), f.text.clone(), js::to_fixed(f.measured, 3), f.doubt.map_or("", Doubt::key), f.pieces.len()))
            .collect()
    }
    fn row(
        kind: &'static str,
        text: &str,
        measured: &str,
        doubt: &'static str,
        pieces: usize,
    ) -> (&'static str, String, String, &'static str, usize) {
        (kind, text.to_string(), measured.to_string(), doubt, pieces)
    }
    fn same(a: P2, b: (f64, f64), tol: f64) -> bool {
        (a.x - b.0).abs() <= tol && (a.y - b.1).abs() <= tol
    }

    /// Each kind at 0, 90 and 37 degrees: our own pieces give the same points back.
    #[test]
    fn each_kind_at_three_angles_gives_its_points_back() {
        for deg in [0.0f64, 90.0, 37.0] {
            let a = deg * PI / 180.0;
            let mut sh = Sheet::new();
            let (p1, p2, loc) = (rot(0.0, 0.0, a), rot(60.0, 0.0, a), rot(30.0, -12.0, a));
            let r = find(&sh.explode(json!({ "kind": "linear", "p1": xy(p1), "p2": xy(p2), "loc": xy(loc), "rot": a }), json!({})));
            // a linear dimension along a slope comes back as an aligned one (the same lines)
            let kind = if deg == 37.0 { "aligned" } else { "linear" };
            assert_eq!(brief(&r), vec![row(kind, "60", "60.000", "", 6)], "linear at {deg}");
            assert_eq!(r.scale, Some(1.0));
            let f = &r.finds[0];
            let (q1, q2) = (f.p1, f.p2.expect("p2"));
            assert!(
                (same(q1, p1, 1e-6) && same(q2, p2, 1e-6)) || (same(q1, p2, 1e-6) && same(q2, p1, 1e-6)),
                "linear at {deg}: {q1:?} {q2:?}"
            );
            assert!(same(f.loc, loc, 1e-6), "linear at {deg}: loc {:?}", f.loc);
            assert_eq!(f.rot, if deg == 37.0 { None } else { Some(if deg == 0.0 { 0.0 } else { PI / 2.0 }) });

            // aligned along a slope, whose points are not level with the sheet
            let b = a + 0.3;
            let (p1, p2, loc) = (rot(0.0, 0.0, b), rot(50.0, 0.0, b), rot(25.0, 10.0, b));
            let r = find(&sh.explode(json!({ "kind": "aligned", "p1": xy(p1), "p2": xy(p2), "loc": xy(loc) }), json!({})));
            assert_eq!(brief(&r), vec![row("aligned", "50", "50.000", "", 6)], "aligned at {deg} + 17");
            let f = &r.finds[0];
            assert!(same(f.loc, loc, 1e-6) && [p1, p2].iter().all(|p| same(f.p1, *p, 1e-6) || same(f.p2.expect("p2"), *p, 1e-6)));

            // radius and diameter, the number outside and inside
            let c = rot(40.0, 20.0, a);
            for outside in [true, false] {
                for kind in ["radius", "diameter"] {
                    let rr = if outside { 15.0 } else { 30.0 };
                    let u = a + 0.5;
                    let far = if outside { 30.0 } else { 15.0 };
                    let (p1, loc) = ((c.0 + rr * u.cos(), c.1 + rr * u.sin()), (c.0 + far * u.cos(), c.1 + far * u.sin()));
                    let mut ents = vec![sh.mk(json!({ "type": "circle", "cx": c.0, "cy": c.1, "r": rr }))];
                    let parts = sh.explode(json!({ "kind": kind, "c": xy(c), "p1": xy(p1), "loc": xy(loc) }), json!({}));
                    ents.extend(parts.iter().cloned());
                    let r = find(&ents);
                    let what = format!("{kind} {} at {deg}", if outside { "outside" } else { "inside" });
                    let (sign, size) = if kind == "radius" { ("R", rr) } else { ("\u{2300}", 2.0 * rr) };
                    assert_eq!(brief(&r), vec![row(kind, &format!("{sign}{size}"), &js::to_fixed(size, 3), "", parts.len())], "{what}");
                    let f = &r.finds[0];
                    // an inside diameter's number sits at the centre
                    let want = if !outside && kind == "diameter" { c } else { loc };
                    assert!(same(f.c.expect("c"), c, 1e-6) && same(f.p1, p1, 1e-6), "{what}: c, p1");
                    assert!(same(f.loc, want, if outside { 1e-6 } else { 1e-2 }), "{what}: loc {:?}", f.loc);
                    // every loose piece is taken, the circle is not
                    let ids: Vec<Option<u64>> = parts.iter().map(|e| e.id).collect();
                    assert!(f.pieces.iter().all(|p| ids.contains(p)) && f.pieces.len() == ids.len(), "{what}: pieces");
                }
            }
        }
    }

    fn flat() -> Value {
        json!({ "kind": "linear", "p1": { "x": 0, "y": 0 }, "p2": { "x": 80, "y": 0 }, "loc": { "x": 40, "y": 15 }, "rot": 0 })
    }

    /// The number in a break of the line (DIMTAD 0), arrows outside, ticks, dots.
    #[test]
    fn the_broken_form_outside_arrows_ticks_and_dots() {
        let mut sh = Sheet::new();
        let parts = sh.explode(flat(), json!({ "tad": 0 }));
        assert_eq!(parts.iter().filter(|e| matches!(e.geo, Geo::Line(_))).count(), 4, "the broken form has two dimension line pieces");
        assert_eq!(brief(&find(&parts)), vec![row("linear", "80", "80.000", "", parts.len())], "broken line");
        let short = sh.explode(
            json!({ "kind": "linear", "p1": { "x": 0, "y": 0 }, "p2": { "x": 4, "y": 0 }, "loc": { "x": 2, "y": 15 }, "rot": 0 }),
            json!({}),
        );
        assert_eq!(brief(&find(&short)), vec![row("linear", "4", "4.000", "", short.len())], "arrows outside the extension lines");
        for (label, st) in [
            ("ticks", json!({ "tsz": 1.25 })),
            ("tick block", json!({ "blk1": "ARCHTICK", "blk2": "ARCHTICK" })),
            ("dots", json!({ "blk1": "DOT", "blk2": "DOT", "asz": 3 })),
        ] {
            let parts = sh.explode(flat(), st);
            assert_eq!(brief(&find(&parts)), vec![row("linear", "80", "80.000", "", parts.len())], "{label}");
        }
    }

    /// Hand-made pieces: no extension lines, a decimal comma, a unit, a wrong number, feet and inches.
    #[test]
    fn hand_made_pieces_and_what_makes_a_find_doubtful() {
        let mut sh = Sheet::new();
        let r = find(&sh.hand(0.0, 40.0, 0.0, "40"));
        assert_eq!(brief(&r), vec![row("linear", "40", "40.000", "no-ext", 4)]);
        assert!(same(r.finds[0].p1, (0.0, 0.0), 1e-6) && same(r.finds[0].p2.expect("p2"), (40.0, 0.0), 1e-6), "the ends of the line");
        assert_eq!(r.stats, Stats { looked: 4, capped: false, numbers: 1, marks: 2, kinds: [1, 0, 0, 0, 0], doubtful: 1 });

        let comma = sh.explode(
            json!({ "kind": "linear", "p1": { "x": 0, "y": 0 }, "p2": { "x": 12.5, "y": 0 }, "loc": { "x": 6, "y": 9 }, "rot": 0 }),
            json!({ "dsep": "," }),
        );
        let r = find(&comma);
        assert_eq!(brief(&r), vec![row("linear", "12,5", "12.500", "", 6)]);
        assert!(r.finds[0].comma && r.finds[0].value == Some(12.5) && r.finds[0].decimals == 1);

        // a wrong number is doubtful (value); a unit after a number is read
        let mut three = sh.hand(0.0, 40.0, 0.0, "40 mm");
        three.extend(sh.hand(0.0, 30.0, 40.0, "30mm"));
        three.extend(sh.hand(0.0, 20.0, 80.0, "999"));
        let r = find(&three);
        assert_eq!(
            brief(&r),
            vec![
                row("linear", "999", "20.000", "value", 4),
                row("linear", "30mm", "30.000", "no-ext", 4),
                row("linear", "40 mm", "40.000", "no-ext", 4)
            ],
            "top to bottom"
        );
        assert_eq!((r.scale, r.finds[2].unit.as_str()), (Some(1.0), "mm"));

        let r = find(&sh.hand(0.0, 66.0, 0.0, "5'-6\""));
        assert_eq!(brief(&r), vec![row("linear", "5'-6\"", "66.000", "no-ext", 4)]);
        assert!(r.finds[0].value == Some(66.0) && r.finds[0].feet, "feet and inches");
        // not a number: not a dimension
        let r = find(&sh.hand(0.0, 66.0, 0.0, "5'6.5x"));
        assert!(r.finds.is_empty() && r.stats.numbers == 0 && r.scale.is_none());
        // feet and inches that cannot be read for certain: found, and the person is asked (units)
        let r = find(&sh.hand(0.0, 37.5, 0.0, "3' 1.5\""));
        assert_eq!(brief(&r), vec![row("linear", "3' 1.5\"", "37.500", "units", 4)]);
        assert_eq!((r.finds[0].value, r.finds[0].ratio, r.scale), (None, None, None));
    }

    /// `[text, [value, prefix, unit, comma, decimals, feet] | null]`: 0.14.0's `parseNumber`, as node printed it.
    const NUMBERS: &str = r##"[
  ["40",[40,"","",false,0,false]],["40 mm",[40,"","mm",false,0,false]],["30mm",[30,"","mm",false,0,false]],
  ["12,5",[12.5,"","",true,1,false]],["12.50",[12.5,"","",false,2,false]],["R12,5",[12.5,"R","",true,1,false]],
  ["r 7",[7,"R","",false,0,false]],["%%c30",[30,"D","",false,0,false]],["%%C 30",[30,"D","",false,0,false]],
  ["\u00d8 8",[8,"D","",false,0,false]],["\u00f88",[8,"D","",false,0,false]],["\u22058",[8,"D","",false,0,false]],
  ["\u23008.5",[8.5,"D","",false,1,false]],["1 250",[1250,"","",false,0,false]],["1 250,5",[1250.5,"","",true,1,false]],
  ["12 345 678",[12345678,"","",false,0,false]],["1 2345",null],["1234 567",null],["0",null],["0.0",null],
  [".5",[0.5,"","",false,1,false]],[",25",[0.25,"","",true,2,false]],["5.",null],["A1",null],["12-04-2026",null],
  ["1:50",null],["SHEET 3",null],["\u00b10.1",null],["45\u00b0",null],["5'",[60,"","in",false,6,true]],
  ["5'-6\"",[66,"","in",false,6,true]],["5' 6 1/2\"",[66.5,"","in",false,6,true]],["6 1/2\"",[6.5,"","in",false,6,true]],
  ["2'-3 1/2\"",[27.5,"","in",false,6,true]],["1/2\"",[0.5,"","in",false,6,true]],["1/2",null],
  ["3' 1.5\"",[null,"","in",false,0,true]],["5'6.5x",null],["5\u2019-6\u201d",[66,"","in",false,6,true]],
  ["5\u2032 6\u2033",[66,"","in",false,6,true]],["40\"",[40,"","in",false,6,true]],["2.5'",[2.5,"","'",false,1,false]],
  ["2.5\"",[2.5,"","\"",false,1,false]],["12 cm",[12,"","cm",false,0,false]],["3m",[3,"","m",false,0,false]],
  ["4 in",[4,"","in",false,0,false]],["5ft",[5,"","ft",false,0,false]],["5 ft",[5,"","ft",false,0,false]],["7 km",null],
  ["  88  ",[88,"","",false,0,false]],["8\u00a0000",[8000,"","",false,0,false]],
  ["8\u2009000,25",[8000.25,"","",true,2,false]],["",null],["   ",null],["R",null],["R ",null],["\u2300",null],
  ["1/0\"",null],["0'",null],["0'-0\"",null],["5' - 6",[66,"","in",false,6,true]],["5'--6",[null,"","in",false,0,true]],
  ["5' 6-1/2\"",[66.5,"","in",false,6,true]],["3-1/2\"",[3.5,"","in",false,6,true]],
  ["12/5\"",[2.4,"","in",false,6,true]],["1 2/3\"",[1.6666666666666665,"","in",false,6,true]],
  ["1'2'3",[null,"","in",false,0,true]],["5'\n6",null],["5'\r6",[66,"","in",false,6,true]],
  ["4' 3.5",[null,"","in",false,0,true]],["123456789012345678901234567890123",null],
  ["12345678901234567890123456789012",[1.2345678901234567e+31,"","",false,0,false]],["00012",[12,"","",false,0,false]],
  ["1e3",null],["-5",null],["+5",null],["5 -",null],["10 000 mm",[10000,"","mm",false,0,false]],
  ["7' 1/2\"",[84.5,"","in",false,6,true]],["\"",null],["'",null],["5''",null],["1,5,5",null],["1.5.5",null],
  ["999 999 999",[999999999,"","",false,0,false]],["1 000 000.125",[1000000.125,"","",false,3,false]]
]"##;

    /// `parseNumber`: the reference's three checks, then its answers for a table of texts (node).
    #[test]
    fn numbers_are_read_as_the_reference_reads_them() {
        let p = |s: &str| parse_number(s);
        let v = |s: &str| p(s).and_then(|n| n.value);
        assert!(p("R12,5").is_some_and(|n| n.prefix == Prefix::R) && p("%%c30").is_some_and(|n| n.prefix == Prefix::D));
        assert!(v("\u{D8} 8") == Some(8.0) && v("1 250") == Some(1250.0), "numbers: R, diameter signs, thousands");
        assert!(v("2'-3 1/2\"") == Some(27.5) && v("1/2\"") == Some(0.5), "numbers: feet and inches");
        assert!(p("3' 1.5\"").is_some_and(|n| n.value.is_none()), "and one left for the person");
        for s in ["A1", "12-04-2026", "1:50", "SHEET 3", "0", "\u{B1}0.1", "45\u{B0}"] {
            assert_eq!(p(s), None, "numbers: other texts are not: {s}");
        }
        let table: Value = serde_json::from_str(NUMBERS).expect("the table");
        for case in table.as_array().expect("the table") {
            let s = case[0].as_str().expect("a text");
            let got = p(s).map_or(Value::Null, |n| json!([n.value, n.prefix.as_str(), n.unit, n.comma, n.decimals, n.feet]));
            let want = match &case[1] {
                Value::Null => Value::Null,
                w => json!([w[0].as_f64(), w[1], w[2], w[3], w[4], w[5]]),
            };
            assert_eq!(got, want, "{s:?}");
        }
    }

    /// `commonScale`: the fullest band of 0.5 %, a tie to the one nearest 1, three digits when they say it (node).
    #[test]
    fn the_scale_is_the_ratio_most_finds_agree_on() {
        let s = |r: &[f64]| common_scale(&r.iter().map(|v| Some(*v)).collect::<Vec<_>>());
        assert_eq!(s(&[1.0, 1.0, 1.0]), Some(1.0));
        assert_eq!(s(&[10.0, 10.01, 9.99, 3.0]), Some(10.0));
        assert_eq!(s(&[0.0394, 0.03941, 0.0394]), Some(0.0394));
        assert_eq!((s(&[2.0, 0.5]), s(&[0.5, 2.0])), (Some(0.5), Some(0.5)));
        assert_eq!(s(&[1.0049, 1.0, 1.02, 1.021]), Some(1.0049));
        assert_eq!(s(&[25.4, 25.41, 25.39, 1.0, 1.001]), Some(25.4));
        assert_eq!(s(&[0.3048037]), Some(0.3048037));
        assert_eq!(s(&[1.23456789, 1.2346]), Some(1.2346));
        assert_eq!(s(&[3.0, 3.01, 3.02, 3.03, 3.04, 3.05]), Some(3.01));
        assert_eq!(s(&[]), None);
        assert_eq!(common_scale(&[Some(0.0), Some(-1.0), None, Some(f64::NAN), Some(f64::INFINITY)]), None);
    }

    /// The edges of an outline are never taken for extension lines.
    #[test]
    fn an_outline_at_the_ends_of_a_dimension_line_is_not_part_of_the_dimension() {
        let mut sh = Sheet::new();
        let outline = vec![sh.line((40.0, 0.0), (40.0, 20.0)), sh.line((40.0, 20.0), (0.0, 20.0)), sh.line((0.0, 20.0), (0.0, 0.0))];
        let mut ents = outline.clone();
        ents.extend(sh.hand(0.0, 40.0, 0.0, "40"));
        let r = find(&ents);
        assert_eq!(brief(&r), vec![row("linear", "40", "40.000", "no-ext", 4)]);
        assert!(outline.iter().all(|e| !r.finds[0].pieces.contains(&e.id)));
    }

    /// Two dimensions sharing an extension line, and a chain of three.
    #[test]
    fn dimensions_that_share_lines() {
        let mut sh = Sheet::new();
        let lin = |a: f64, b: f64, y: f64| json!({ "kind": "linear", "p1": { "x": a, "y": 0 }, "p2": { "x": b, "y": 0 }, "loc": { "x": (a + b) / 2.0, "y": y }, "rot": 0 });
        let mut two = sh.explode(lin(0.0, 50.0, -10.0), json!({}));
        two.extend(sh.explode(lin(0.0, 90.0, -20.0), json!({})));
        let r = find(&two);
        assert_eq!(
            brief(&r),
            vec![row("linear", "50", "50.000", "", 6), row("linear", "90", "90.000", "", 6)],
            "two dimensions from one point"
        );
        assert!(r.finds.iter().all(|f| same(f.p1, (0.0, 0.0), 1e-6)));

        let chain: Vec<Entity> =
            [(0.0, 30.0), (30.0, 75.0), (75.0, 135.0)].into_iter().flat_map(|(a, b)| sh.explode(lin(a, b, 12.0), json!({}))).collect();
        let r = find(&chain);
        // the line two neighbours share is drawn twice: both copies go with the dimension that takes it
        assert_eq!(
            brief(&r),
            vec![row("linear", "30", "30.000", "", 7), row("linear", "45", "45.000", "", 8), row("linear", "60", "60.000", "", 7)],
            "a chain of three"
        );

        // the same chain drawn with one dimension line and one tick at each join
        let mut one = vec![sh.line((0.0, 12.0), (135.0, 12.0))];
        for x in [0.0, 30.0, 75.0, 135.0] {
            one.push(sh.line((x, 0.6), (x, 13.25)));
            one.push(sh.line((x - 0.9, 11.1), (x + 0.9, 12.9)));
        }
        for (s, x) in [("30", 15.0), ("45", 52.5), ("60", 105.0)] {
            one.push(sh.text(s, (x, 14.0)));
        }
        let r = find(&one);
        assert_eq!(
            brief(&r),
            vec![row("linear", "30", "30.000", "", 6), row("linear", "45", "45.000", "", 6), row("linear", "60", "60.000", "", 6)],
            "one line, four ticks: three"
        );
        assert_eq!(r.stats.marks, 4);
    }

    /// What is not a dimension: a table and a title block, and a line with one head (a leader, not a size).
    #[test]
    fn a_table_and_a_leader_give_no_finds() {
        let mut sh = Sheet::new();
        let mut table = Vec::new();
        for i in 0..=6 {
            table.push(sh.line((0.0, f64::from(i) * 5.0), (80.0, f64::from(i) * 5.0)));
        }
        for j in 0..=4 {
            table.push(sh.line((f64::from(j) * 20.0, 0.0), (f64::from(j) * 20.0, 30.0)));
        }
        for i in 0..6 {
            for j in 0..4 {
                table.push(sh.text(&(10 * (i + 1) + j).to_string(), (f64::from(j) * 20.0 + 10.0, f64::from(i) * 5.0 + 2.5)));
            }
        }
        table.push(sh.line((0.0, -20.0), (30.0, -20.0)));
        table.push(sh.text("30", (15.0, -18.0)));
        table.push(sh.head((30.0, -20.0), 0.0));
        let r = find(&table);
        assert!(r.finds.is_empty() && r.scale.is_none());
        assert_eq!(r.stats, Stats { looked: 39, capped: false, numbers: 25, marks: 1, kinds: [0; 5], doubtful: 0 });
    }

    /// Scale 1, 10 and 0.0394: the numbers are that many times the drawn lengths.
    #[test]
    fn the_scale_of_a_sheet_is_found() {
        for (k, want) in [(1.0, ["300", "200", "100"]), (10.0, ["3000", "2000", "1000"]), (0.0394, ["11.82", "7.88", "3.94"])] {
            let mut sh = Sheet::new();
            let mut ents = Vec::new();
            for (i, len) in [100.0f64, 200.0, 300.0].into_iter().enumerate() {
                // `String(+(len * k).toFixed(2))`
                let s = js::num_to_string(js::str_to_number(&js::to_fixed(len * k, 2)));
                #[allow(clippy::cast_precision_loss)]
                ents.extend(sh.hand(0.0, len, i as f64 * 30.0, &s));
            }
            let r = find(&ents);
            assert_eq!(r.finds.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), want, "scale {k}");
            assert_eq!(r.scale, Some(k), "scale {k}");
            assert!(r.finds.iter().all(|f| f.doubt == Some(Doubt::NoExt)), "scale {k}");
        }
    }

    /// Two numbers by one line: the better fit keeps it, the other is listed doubtful.
    #[test]
    fn two_numbers_by_one_line() {
        let mut sh = Sheet::new();
        let mut ents = sh.hand(0.0, 40.0, 0.0, "40");
        ents.push(sh.text("7", (20.4, 2.6)));
        let r = find(&ents);
        assert_eq!(brief(&r), vec![row("linear", "40", "40.000", "no-ext", 4), row("linear", "7", "40.000", "value", 4)]);
        assert!(r.finds[1].flags.shared && !r.finds[0].flags.shared);
        // five copies of one hand-made dimension: one find takes all the pieces, the other numbers share it
        let mut sh = Sheet::new();
        let copies: Vec<Entity> = (0..5).flat_map(|_| sh.hand(0.0, 40.0, 0.0, "40")).collect();
        let r = find(&copies);
        assert_eq!(r.finds.iter().map(|f| (f.doubt, f.pieces.len())).collect::<Vec<_>>(), {
            let mut want = vec![(Some(Doubt::NoExt), 16)];
            want.extend([(Some(Doubt::Shared), 16); 4]);
            want
        });
        assert_eq!(r.stats.marks, 2, "heads drawn twice are one mark");
    }

    /// 20,000 objects: every one found (the reference also wants it within 8 s; the time is printed, not asserted,
    /// so that a busy machine cannot fail the suite).
    #[test]
    fn twenty_thousand_objects_every_one_found() {
        let mut sh = Sheet::new();
        let per = sh.explode(flat(), json!({})).len();
        let mut big: Vec<Entity> = Vec::new();
        let mut i = 0u32;
        while big.len() < 20_000 {
            let (x, y) = (f64::from(i % 60) * 100.0, f64::from(i / 60) * 40.0);
            big.extend(sh.explode(
                json!({ "kind": "linear", "p1": { "x": x, "y": y }, "p2": { "x": x + 80.0, "y": y }, "loc": { "x": x + 40.0, "y": y + 12.0 }, "rot": 0 }),
                json!({}),
            ));
            i += 1;
        }
        let t0 = std::time::Instant::now();
        let r = find(&big);
        println!("20,000 objects: {} ms", t0.elapsed().as_millis());
        assert_eq!((r.finds.len(), r.stats.doubtful), (big.len() / per, 0));
    }

    /// More forms (node, on these same objects): a sign that is a text of its own, a short level landing, a diameter
    /// across a circle with its centre cross, lines and heads drawn as polylines, a number far from the middle.
    #[test]
    fn signs_apart_landings_crosses_polylines_and_far_numbers() {
        let mut sh = Sheet::new();
        let (r, u) = (10.0f64, PI / 4.0);
        let (tip, end) = ((r * u.cos(), r * u.sin()), (25.0 * u.cos(), 25.0 * u.sin()));
        let width = |s: &str| {
            let t = Entity::from_value(&json!({ "type": "text", "s": s, "x": 0, "y": 0, "h": 2.5, "ha": "center", "va": "middle" }));
            let Geo::Text(t) = &t.geo else { panic!("a text") };
            text_info(t).1
        };
        let (ws, wn, x0) = (width("R"), width("10"), end.0 + 3.0 + 1.0);
        let ents = vec![
            sh.mk(json!({ "type": "arc", "cx": 0, "cy": 0, "r": r, "a0": 0, "a1": PI })),
            sh.line(tip, end),
            sh.head(tip, u + PI),
            sh.line(end, (end.0 + 3.0, end.1)),
            sh.text("R", (x0 + ws / 2.0, end.1)),
            sh.text("10", (x0 + ws + 0.5 + wn / 2.0, end.1)),
        ];
        let found = find(&ents);
        assert_eq!(brief(&found), vec![row("radius", "R10", "10.000", "", 5)]);
        let f = &found.finds[0];
        // the number, the sign, the line, the landing, the head: the arc is not a piece
        assert_eq!(f.pieces, [6, 5, 2, 4, 3].map(Some));
        assert_eq!((f.text_id, f.prefix, f.c), (Some(6), Prefix::R, Some(pt(0.0, 0.0))));
        assert!(same(f.p1, (7.0710678118654755, 7.071067811865475), 1e-12) && same(f.loc, (17.67766952966369, 17.67766952966368), 1e-12));

        let mut sh = Sheet::new();
        let ents = vec![
            sh.mk(json!({ "type": "circle", "cx": 0, "cy": 0, "r": 20 })),
            sh.line((-20.0, 0.0), (20.0, 0.0)),
            sh.head((-20.0, 0.0), PI),
            sh.head((20.0, 0.0), 0.0),
            sh.text("\u{2300}40", (0.0, 2.0)),
            sh.line((-1.25, 0.0), (1.25, 0.0)),
            sh.line((0.0, -1.25), (0.0, 1.25)),
        ];
        let found = find(&ents);
        assert_eq!(brief(&found), vec![row("diameter", "\u{2300}40", "40.000", "", 6)], "the centre cross goes with it");

        let mut sh = Sheet::new();
        let ents = vec![
            sh.mk(json!({ "type": "poly", "closed": false, "pts": [{ "x": 0, "y": 0, "b": 0 }, { "x": 40, "y": 0, "b": 0 }] })),
            sh.mk(json!({ "type": "poly", "closed": true, "pts": [{ "x": 0, "y": 0, "b": 0 }, { "x": 2.5, "y": 0.4, "b": 0 }, { "x": 2.5, "y": -0.4, "b": 0 }] })),
            sh.mk(json!({ "type": "poly", "closed": true,
                "pts": [{ "x": 40, "y": 0, "b": 0 }, { "x": 37.5, "y": 0.4, "b": 0 }, { "x": 37, "y": 0, "b": 0 }, { "x": 37.5, "y": -0.4, "b": 0 }] })),
            sh.text("40", (20.0, 2.0)),
            sh.mk(json!({ "type": "poly", "closed": false, "pts": [{ "x": 0, "y": -3, "b": 0 }, { "x": 0, "y": 1.2, "b": 0 }, { "x": 0, "y": 1.25, "b": 0 }] })),
        ];
        assert_eq!(
            brief(&find(&ents)),
            vec![row("linear", "40", "40.000", "no-ext", 4)],
            "a polyline of three points is not one line to take away"
        );

        let mut sh = Sheet::new();
        let mut ents = sh.hand(0.0, 100.0, 0.0, "100");
        ents.pop();
        ents.push(sh.text("100", (20.0, 2.0)));
        let found = find(&ents);
        assert_eq!(found.finds.len(), 1);
        assert!(found.finds[0].flags.far && found.finds[0].flags.no_ext, "both are noted; the first of the reasons is the doubt");
        assert_eq!(found.finds[0].doubt, Some(Doubt::NoExt));
    }

    /// The style's offset stands in when no object point shows where an extension line started (node: `exoPerExe`
    /// 0, 1.5 and one that is refused).
    #[test]
    fn the_origin_is_an_object_point_or_the_styles_offset() {
        let mut sh = Sheet::new();
        let parts = sh.explode(flat(), json!({}));
        let refs: Vec<&Entity> = parts.iter().collect();
        let y = |exo: Option<f64>| find_dimensions(&refs, exo).finds[0].p1.y;
        // the extension line starts 0.625 above the point and runs 1.25 past the dimension line
        assert!((y(None) - 0.0).abs() < 1e-9, "0.5 × 1.25 back from the line's end: {}", y(None));
        assert!((y(Some(0.0)) - 0.625).abs() < 1e-9);
        assert!((y(Some(1.5)) - (0.625 - 1.875)).abs() < 1e-9);
        assert_eq!(y(Some(-1.0)), y(None), "a bad ratio is the default 0.5");
        assert_eq!(y(Some(f64::NAN)), y(None));
        // with the measured object there, its corner is the origin whatever the ratio
        let mut with = vec![sh.line((0.0, 0.0), (80.0, 0.0))];
        with.extend(parts.iter().cloned());
        let refs: Vec<&Entity> = with.iter().collect();
        let f = &find_dimensions(&refs, Some(1.5)).finds[0];
        assert!(same(f.p1, (0.0, 0.0), 1e-12) && same(f.p2.expect("p2"), (80.0, 0.0), 1e-12));
        assert!(!f.pieces.contains(&with[0].id), "the object is not a piece");
    }

    /// Hostile input ends: more objects than the cap, broken shapes, and coordinates that are not numbers or lie out
    /// of any sheet. Each case beside one good hand-made dimension, with the reference's answer (node, on the same
    /// objects): the dimension is still found, except that a line with an infinite end hides it. A text 1e300 away
    /// is where the reference does not come back at all (its grid walks cell by cell and cannot step that far out;
    /// node was stopped after 5 s); here that search ends, and the dimension is found.
    #[test]
    fn hostile_objects_are_bounded() {
        let mut sh = Sheet::new();
        let mut ents: Vec<Entity> = (0..=MAX_OBJECTS).map(|_| Entity::from_value(&json!({ "type": "point", "x": 0, "y": 0 }))).collect();
        ents.extend(sh.hand(0.0, 40.0, 0.0, "40"));
        let r = find(&ents);
        assert!(r.stats.capped && r.stats.looked == MAX_OBJECTS && r.finds.is_empty(), "what is past the cap is not looked at");

        let good = vec![row("linear", "40", "40.000", "no-ext", 4)];
        // (the bad number, [line end, text place, text height, head corner, circle radius] → numbers read; 0 = the
        // reference finds nothing, 9 = the reference does not answer)
        let cases = [
            (f64::NAN, [1, 2, 1, 1, 1]),
            (f64::INFINITY, [0, 2, 2, 1, 1]),
            (f64::NEG_INFINITY, [0, 2, 1, 1, 1]),
            (1e300, [1, 9, 2, 1, 1]),
            (-1e300, [1, 9, 1, 1, 1]),
            (9.1e15, [1, 2, 2, 1, 1]),
        ];
        for (bad, numbers) in cases {
            for (which, want) in numbers.into_iter().enumerate() {
                let mut sh = Sheet::new();
                let mut ents = sh.hand(0.0, 40.0, 0.0, "40");
                let mut e = match which {
                    0 => sh.line((0.0, 5.0), (10.0, 5.0)),
                    1 => sh.text("12", (5.0, 7.0)),
                    2 => sh.text("12", (5.0, 9.0)),
                    3 => sh.head((0.0, 0.0), 0.0),
                    _ => sh.mk(json!({ "type": "circle", "cx": 0, "cy": 0, "r": 1 })),
                };
                match &mut e.geo {
                    Geo::Line(g) => g.x2 = bad,
                    Geo::Text(g) if which == 1 => g.y = bad,
                    Geo::Text(g) => g.h = bad,
                    Geo::Hatch(g) => {
                        if let Some(x) = g.loops.first_mut().and_then(|l| l.first_mut()) {
                            *x = bad;
                        }
                    }
                    Geo::Circle(g) => g.r = bad,
                    _ => {}
                }
                ents.push(e);
                let r = find(&ents);
                let what = format!("{bad} in object {which}");
                match want {
                    0 => assert_eq!((brief(&r), r.stats.numbers, r.scale), (vec![], 1, None), "{what}"),
                    9 => assert_eq!((brief(&r), r.stats.numbers), (good.clone(), 2), "{what}"),
                    n => assert_eq!((brief(&r), r.stats.numbers, r.scale), (good.clone(), n, Some(1.0)), "{what}"),
                }
            }
        }

        // shapes with nothing in them, a radius below zero, an attribute definition, a text without height (node)
        let mut sh = Sheet::new();
        let mut ents = vec![sh.line((0.0, 0.0), (0.0, 0.0))];
        for v in [
            json!({ "type": "hatch", "solid": true, "loops": [[0, 0, 0, 0, 0, 0]] }),
            json!({ "type": "hatch", "solid": true, "loops": [[1, 1]] }),
            json!({ "type": "hatch", "solid": true, "loops": [[]] }),
            json!({ "type": "hatch", "solid": true, "loops": [[0, 0, 1, 0], [0, 0, 1, 1]] }),
            json!({ "type": "poly", "closed": true, "pts": [] }),
            json!({ "type": "poly", "closed": false, "pts": [{ "x": 0, "y": 0 }] }),
            json!({ "type": "circle", "cx": 0, "cy": 0, "r": 0 }),
            json!({ "type": "circle", "cx": 0, "cy": 0, "r": -5 }),
            json!({ "type": "arc", "cx": 0, "cy": 0, "r": 5, "a0": 1, "a1": 1 }),
            json!({ "type": "text", "s": "", "x": 0, "y": 0, "h": 2.5, "ha": "center", "va": "middle" }),
            json!({ "type": "text", "s": "5", "x": 0, "y": 0, "h": 0, "ha": "center", "va": "middle" }),
            json!({ "type": "text", "s": "5", "x": 0, "y": 0, "h": -1, "ha": "center", "va": "middle" }),
            json!({ "type": "text", "s": "12", "x": 3, "y": 3, "h": 2.5, "attdef": true }),
        ] {
            ents.push(sh.mk(v));
        }
        ents.extend(sh.hand(0.0, 40.0, 10.0, "40"));
        ents.push(sh.mk(json!({ "type": "point", "x": 1, "y": 1 })));
        let r = find(&ents);
        assert_eq!(brief(&r), good);
        assert_eq!(r.stats, Stats { looked: 19, capped: false, numbers: 1, marks: 2, kinds: [1, 0, 0, 0, 0], doubtful: 1 });
    }

    // ---- angular dimensions (MW.1139). The expected briefs and points are 0.16.0's `dim-rebuild.js` run under node on
    // the same objects (the cases of its `tests/tools/cadcraft-test/dim-rebuild.mjs`).

    /// A sector of `deg` degrees at `c` (legs drawn to `leg`, the dimension arc at radius `r`): the legs and the
    /// dimension's pieces.
    #[allow(clippy::too_many_arguments)]
    fn ang_dim(
        sh: &mut Sheet,
        deg: f64,
        a0: f64,
        c: (f64, f64),
        r: f64,
        leg: f64,
        text: Option<&str>,
        adec: f64,
    ) -> (Vec<Entity>, Vec<Entity>) {
        let (a, b) = (a0 * PI / 180.0, a0 * PI / 180.0 + deg * PI / 180.0);
        let at = |th: f64, rr: f64| (c.0 + rr * th.cos(), c.1 + rr * th.sin());
        let legs = vec![sh.line(c, at(a, leg)), sh.line(c, at(b, leg))];
        let d = json!({ "kind": "angular", "c": xy(c), "p1": xy(at(a, leg)), "p2": xy(at(b, leg)), "loc": xy(at((a + b) / 2.0, r)) });
        let mut parts = sh.explode(d, json!({ "adec": adec }));
        // a typed number (the dimension's own text is blanked by `Sheet::explode`)
        if let Some(want) = text {
            for e in &mut parts {
                if let Geo::Text(t) = &mut e.geo {
                    t.s = want.to_string();
                }
            }
        }
        (legs, parts)
    }
    fn all(a: &[Entity], b: &[Entity]) -> Vec<Entity> {
        a.iter().chain(b.iter()).cloned().collect()
    }

    #[test]
    fn angular_dimensions_come_back_with_their_points() {
        // (degrees, a0, centre, radius, leg, adec, p1, p2, loc, pieces)
        type Case = (f64, f64, (f64, f64), f64, f64, f64, (f64, f64), (f64, f64), (f64, f64), usize);
        let cases: [Case; 3] = [
            (30.0, 0.0, (0.0, 0.0), 30.0, 50.0, 0.0, (30.0, 0.0), (25.980762, 15.0), (28.977775, 7.764571), 5),
            (45.0, 20.0, (200.0, 0.0), 30.0, 50.0, 0.0, (228.190779, 10.260604), (212.678548, 27.189234), (222.11832, 20.267706), 5),
            (120.5, 10.0, (400.0, 0.0), 20.0, 15.0, 1.0, (420.927165, 3.690024), (386.199229, 16.158627), (406.758334, 18.82352), 7),
        ];
        for (deg, a0, c, r, leg, adec, p1, p2, loc, pieces) in cases {
            let mut sh = Sheet::new();
            let (legs, parts) = ang_dim(&mut sh, deg, a0, c, r, leg, None, adec);
            let found = find(&all(&legs, &parts));
            let text = format!("{deg}\u{B0}");
            assert_eq!(brief(&found), vec![row("angular", &text, &js::to_fixed(deg, 3), "", pieces)], "{deg}");
            assert_eq!(found.scale, None);
            assert_eq!(found.stats.kind(Kind::Angular), 1);
            assert_eq!(found.stats.doubtful, 0);
            let f = &found.finds[0];
            assert!(same(f.p1, p1, 1e-5) && same(f.p2.expect("p2"), p2, 1e-5) && same(f.loc, loc, 1e-5), "{deg}: {f:?}");
            assert!(same(f.c.expect("c"), c, 1e-9) && f.ratio.is_none() && f.unit == "\u{B0}");
        }
    }

    #[test]
    fn angular_extension_lines_degree_forms_and_runs_of_pieces() {
        // extension lines: the side is the far end of each, and they are taken with it
        let mut sh = Sheet::new();
        let (legs, parts) = ang_dim(&mut sh, 45.0, 0.0, (0.0, 500.0), 60.0, 40.0, None, 0.0);
        let r = find(&all(&legs, &parts));
        assert_eq!(brief(&r), vec![row("angular", "45\u{B0}", "45.000", "", 7)]);
        assert!(same(r.finds[0].p1, (61.25, 500.0), 1e-5) && same(r.finds[0].p2.expect("p2"), (43.31029, 543.31029), 1e-4));
        // %%d is a degree sign
        let mut sh = Sheet::new();
        let (legs, mut parts) = ang_dim(&mut sh, 60.0, 0.0, (0.0, 700.0), 30.0, 50.0, None, 0.0);
        let at = parts.iter().position(|e| matches!(e.geo, Geo::Text(_))).expect("a text");
        let set = |parts: &mut Vec<Entity>, s: &str| {
            if let Some(Geo::Text(t)) = parts.get_mut(at).map(|e| &mut e.geo) {
                t.s = s.to_string();
            }
        };
        set(&mut parts, "60%%d");
        assert_eq!(brief(&find(&all(&legs, &parts))), vec![row("angular", "60%%d", "60.000", "", 5)]);
        // a number without a degree sign is not an angle, and not a linear dimension along the chord
        set(&mut parts, "60");
        let r = find(&all(&legs, &parts));
        assert!(r.finds.is_empty() && r.stats.numbers == 1);
        // a degree sign drawn as its own text is joined to the number
        let Some(Geo::Text(t)) = parts.get(at).map(|e| e.geo.clone()) else { panic!("text") };
        let mut loose: Vec<Entity> = parts.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, e)| e.clone()).collect();
        let mut n = parts.get(at).cloned().expect("text");
        n.id = Some(9001);
        let mut s2 = n.clone();
        s2.id = Some(9002);
        if let (Geo::Text(a), Geo::Text(b)) = (&mut n.geo, &mut s2.geo) {
            a.s = "60".into();
            b.s = "\u{B0}".into();
            b.x = t.x + 2.2 * t.rot.unwrap_or(0.0).cos();
            b.y = t.y + 2.2 * t.rot.unwrap_or(0.0).sin();
        }
        loose.push(n);
        loose.push(s2);
        assert_eq!(brief(&find(&loose)), vec![row("angular", "60\u{B0}", "60.000", "", 6)]);
    }

    #[test]
    fn angular_arc_as_a_run_of_short_pieces_is_read() {
        for as_lines in [false, true] {
            let mut sh = Sheet::new();
            let (legs, parts) = ang_dim(&mut sh, 75.0, 0.0, (0.0, 1500.0), 40.0, 55.0, None, 0.0);
            let mut flat: Vec<Entity> = Vec::new();
            for e in &parts {
                let Geo::Arc(a) = &e.geo else {
                    flat.push(e.clone());
                    continue;
                };
                let span = ((a.a1 - a.a0) % (2.0 * PI) + 2.0 * PI) % (2.0 * PI);
                let pts: Vec<(f64, f64)> = (0..=14)
                    .map(|i| {
                        (a.cx + a.r * (a.a0 + span * f64::from(i) / 14.0).cos(), a.cy + a.r * (a.a0 + span * f64::from(i) / 14.0).sin())
                    })
                    .collect();
                if as_lines {
                    for w in pts.windows(2) {
                        if let [p, q] = w {
                            flat.push(sh.line(*p, *q));
                        }
                    }
                } else {
                    let v: Vec<Value> = pts.iter().map(|p| xy(*p)).collect();
                    flat.push(sh.mk(json!({ "type": "poly", "closed": false, "pts": v })));
                }
            }
            let r = find(&all(&legs, &flat));
            let want = if as_lines { 31 } else { 5 };
            assert_eq!(brief(&r), vec![row("angular", "75\u{B0}", "75.000", "", want)], "lines: {as_lines}");
            assert!(same(r.finds[0].p1, (40.0, 1500.0), 1e-5) && same(r.finds[0].loc, (31.734134, 1524.350457), 1e-4));
        }
    }

    #[test]
    fn angular_wrong_number_and_reflex_side() {
        // 50 degrees on an arc of 45: listed and doubtful (value)
        let mut sh = Sheet::new();
        let (legs, parts) = ang_dim(&mut sh, 45.0, 0.0, (0.0, 900.0), 30.0, 50.0, Some("50\u{B0}"), 0.0);
        let r = find(&all(&legs, &parts));
        assert_eq!(brief(&r), vec![row("angular", "50\u{B0}", "45.000", "value", 5)]);
        assert_eq!(r.stats.doubtful, 1);
        // the reflex side: the number is 360 minus the sweep, the other way is not offered
        let mut sh = Sheet::new();
        let (legs, parts) = ang_dim(&mut sh, 315.0, 0.0, (0.0, 1100.0), 30.0, 50.0, Some("45\u{B0}"), 0.0);
        assert!(find(&all(&legs, &parts)).finds.is_empty());
    }

    #[test]
    fn angle_numbers_and_hostile_input() {
        let a = |s: &str| parse_angle(s).map(|p| (p.value, p.decimals, p.comma));
        assert_eq!(a("45\u{B0}"), Some((45.0, 0, false)));
        assert_eq!(a("120,5 \u{B0}"), Some((120.5, 1, true)));
        assert_eq!(a("30%%d"), Some((30.0, 0, false)));
        assert_eq!(a("360\u{BA}"), Some((360.0, 0, false)));
        for bad in ["", "0\u{B0}", "361\u{B0}", "1234\u{B0}", "45", "45'\u{B0}", "\u{B0}", "4.\u{B0}", "-45\u{B0}", "45\u{B0}x", "%%d"] {
            assert_eq!(a(bad), None, "{bad:?}");
        }
        // nothing but angle texts, a lone arc, NaN and huge sizes: no panic, no finds
        let mut sh = Sheet::new();
        let t = sh.mk(json!({ "type": "text", "s": "45\u{B0}", "x": 1e300, "y": f64::NAN, "h": 1e-300, "rot": 0 }));
        let arc = sh.mk(json!({ "type": "arc", "cx": 0, "cy": 0, "r": 1e300, "a0": 0, "a1": 1 }));
        assert!(find(&[t, arc]).finds.is_empty());
    }
}
