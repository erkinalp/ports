//! arrays.js (CadCraft 0.16.0, 1.0 ORS.2), slice 1/2: arrays that stay editable — the numbers, where the items go,
//! and the blocks the numbers work out.
//!
//! What an associative array is in a drawing (and so in a DXF or DWG file):
//!
//! * a SOURCE block, anonymous (`*U<n>`): the objects that were arrayed, at the place they were drawn;
//! * an ARRAY block, anonymous (`*U<m>`): one block reference to the source block per item, in item order
//!   (rectangular: row by row; polar: round the center; path: along the curve). A replaced item points at its own
//!   block;
//! * ONE block reference to the array block, carrying the array's numbers as extended data [`ARRAY_APP`]
//!   (JSON in 1000 strings of 200 characters).
//!
//! Another program sees an ordinary block reference to an unnamed block of block references: it can move, copy, plot
//! and explode it. It cannot change the counts; if it keeps extended data, CadCraft can again when the file comes
//! back.
//!
//! The numbers are the truth, the array block is worked out from them ([`sync_array`]). The edit hook that follows a
//! change of the numbers ([`crate`]'s engine hook, `arrayHook`), the curve link pass, the grips, item replacement
//! (`itemAt` / `replaceItems`), the ARRAY commands' associative switch and the ARRAYPATH / ARRAYEDIT / ARRAYCLOSE /
//! ARRAYASSOCIATIVITY commands are slice 2/2; this slice has the data ([`ArrayData`], [`clean_array`], [`array_of`],
//! [`with_array`]), the placement ([`path_sampler`], [`item_count`], [`item_matrices`]), the blocks ([`make_array`],
//! [`sync_array`], [`heal_array`], [`explode_array`], [`anon_name`], [`bounds_of`]), the reference matrix
//! ([`ref_matrix`]) and the curve-link token data ([`link_token`], [`with_link_token`], [`path_shape`]).
//!
//! The data (all lengths and points in the array block's own coordinates, which are the drawing's at the moment it is
//! made):
//!
//! ```text
//! { v: 1, kind: 'rect' | 'polar' | 'path', src: source block name, bx, by: the base point (item 1's place),
//!   rect:  cols, rows, dx, dy, ang (the columns' direction, radians)
//!   polar: cx, cy, items, fill (radians, signed; ±2π = all the way round), rot (true: items turn as they go round)
//!   rows, dr (polar and path, only when there is more than one row, or a distance was set; none = 1 row): rows of
//!          items, the distance between rows (polar: along the radius, negative = to the center; path: to the left of
//!          the curve, negative = right). Item order: row by row, so an array without rows keeps its item numbers.
//!   path:  path (a line, arc, circle, ellipse, polyline or spline, kept inside the array), rev (true: from its other
//!          end), method 'divide' | 'measure', items (measure: 0 = as many as fit), sp (measure: the distance between
//!          items), align (true: items turn with the curve)
//!          link (the token of the curve in the drawing the array follows: extended data [`LINK_APP`] on that curve),
//!          a0 (the curve's start direction the objects were drawn for; set with link, so the first item sits on the
//!          curve's start)
//!   rep:   { "<item index>": block name } replaced items }
//! ```
//!
//! Differences from the reference noted where they bite:
//!
//! * a spline is a curve type the data accepts (`PATH_TYPES` has it, as the JS does), but the port has no spline
//!   entity yet: [`path_sampler`] cannot walk one, so numbers along a spline are refused here where the JS places the
//!   items along it;
//! * [`new_link_token`] counts (a run's start time and a counter) where the reference draws `Math.random()` and the
//!   clock; a token is 12 characters either way and never repeats in a run, but reads the same across runs only when
//!   the reference's draw happens to;
//! * a 200-unit chunk cut inside a surrogate pair puts the pair in the next chunk (a Rust string cannot hold half
//!   of one), so the stored chunks differ from the reference's for a block name with a non-BMP character across a
//!   boundary; the joined text is the same;
//! * [`path_sampler`] returns `None` where a malformed closed curve would make the reference throw; a number out of a
//!   double's range in the numbers text is refused by the JSON reader here, so the object reads as no array, where
//!   the reference's `JSON.parse` gives `Infinity` and `cleanArray` zeroes that field.

#[allow(unused_imports)]
use crate::jsmath::JsMath;
use core::sync::atomic::{AtomicU64, Ordering};
use std::collections::BTreeSet;

use cc_cad::doc::{Doc, DocError, EntOp, SpaceId};
use cc_cad::entity::{Color, Entity, Geo, Insert, Obj};
use cc_cad::js;
use cc_cad::{Block, num};
use cc_geom::P2;
use serde_json::{Map, Value};

use crate::edit::path_of;
use crate::geom::{Blocks, Bounds, M, TAU, insert_matrix, js_keys, m_about, m_apply, m_inverse, m_mul, m_rotate, m_translate};
use crate::pick::{entity_bounds, valid_bounds};
use crate::tx::{Grip, tx_entity};
use crate::walk::js_stringify;

/// The extended-data key a block reference keeps its numbers under (`ARRAY_APP`).
pub const ARRAY_APP: &str = "CADCRAFT_ARRAY";
/// The extended-data key a followed curve keeps its link token under (`LINK_APP`).
pub const LINK_APP: &str = "CADCRAFT_ALINK";
/// The most items an array may have (`MAX_ITEMS`).
pub const MAX_ITEMS: usize = 10_000;
/// The longest piece of the numbers' JSON one 1000 extended-data row holds (`CHUNK`).
const CHUNK: usize = 200;
/// The entity types a path array's curve may be (`PATH_TYPES`).
pub const PATH_TYPES: [&str; 6] = ["line", "arc", "circle", "ellipse", "poly", "spline"];

fn max_items() -> f64 {
    MAX_ITEMS as f64
}

/// `fin(v)`: a finite number in the JSON value.
fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// `whole(v, lo, hi)`: an integer in range, or None (`Number.isInteger` is false for strings, null and fractions).
fn whole(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    let x = v?.as_f64()?;
    (x.is_finite() && x.fract() == 0.0 && x >= lo && x <= hi).then_some(x)
}

/// How rows are spread (`method`: 'divide' or 'measure').
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Divide,
    Measure,
}

/// The kind and its own numbers, as `cleanArray` spells them.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Rect { cols: f64, rows: f64, dx: f64, dy: f64, ang: f64 },
    Polar { items: f64, cx: f64, cy: f64, fill: f64, rot: bool },
    Path { path: Obj, rev: bool, method: Method, align: bool, items: f64, sp: f64 },
}

/// The numbers of one array (`cleanArray`'s result), in the reference's fields and order.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayData {
    pub src: String,
    pub bx: f64,
    pub by: f64,
    pub kind: Kind,
    /// `rows`, present only when the data has it (more than one row, or a non-zero `dr`)
    pub rows: Option<f64>,
    pub dr: f64,
    pub link: Option<String>,
    pub a0: Option<f64>,
    /// replaced items: `(item index key, block name)` in the data's key order (integer-like keys ascending)
    pub rep: Vec<(String, String)>,
}

impl ArrayData {
    pub fn kind_str(&self) -> &'static str {
        match self.kind {
            Kind::Rect { .. } => "rect",
            Kind::Polar { .. } => "polar",
            Kind::Path { .. } => "path",
        }
    }

    /// The block a replaced item shows (`a.rep?.[i]` for a number `i`).
    pub fn rep_at(&self, i: usize) -> Option<&str> {
        let k = i.to_string();
        self.rep.iter().find(|(kk, _)| *kk == k).map(|(_, v)| v.as_str())
    }

    /// `JSON.stringify(a)` as an object: the keys in the order `cleanArray` sets them (`js_stringify` writes it).
    pub fn to_obj(&self) -> Obj {
        let mut m = Obj::new();
        m.insert("v".into(), Value::from(1));
        m.insert("kind".into(), Value::String(self.kind_str().into()));
        m.insert("src".into(), Value::String(self.src.clone()));
        m.insert("bx".into(), num(self.bx));
        m.insert("by".into(), num(self.by));
        match &self.kind {
            Kind::Rect { cols, rows, dx, dy, ang } => {
                m.insert("cols".into(), num(*cols));
                m.insert("rows".into(), num(*rows));
                m.insert("dx".into(), num(*dx));
                m.insert("dy".into(), num(*dy));
                m.insert("ang".into(), num(*ang));
            }
            Kind::Polar { items, cx, cy, fill, rot } => {
                m.insert("items".into(), num(*items));
                m.insert("cx".into(), num(*cx));
                m.insert("cy".into(), num(*cy));
                m.insert("fill".into(), num(*fill));
                m.insert("rot".into(), Value::Bool(*rot));
            }
            Kind::Path { path, rev, method, align, items, sp } => {
                m.insert("path".into(), Value::Object(path.clone()));
                m.insert("rev".into(), Value::Bool(*rev));
                m.insert(
                    "method".into(),
                    Value::String(
                        match method {
                            Method::Divide => "divide",
                            Method::Measure => "measure",
                        }
                        .into(),
                    ),
                );
                m.insert("align".into(), Value::Bool(*align));
                m.insert("items".into(), num(*items));
                m.insert("sp".into(), num(*sp));
            }
        }
        if let Some(rows) = self.rows {
            m.insert("rows".into(), num(rows));
            m.insert("dr".into(), num(self.dr));
        }
        if let Some(link) = &self.link {
            m.insert("link".into(), Value::String(link.clone()));
        }
        if let Some(a0) = self.a0 {
            m.insert("a0".into(), num(a0));
        }
        if !self.rep.is_empty() {
            let mut rep = Obj::new();
            for (k, v) in &self.rep {
                rep.insert(k.clone(), Value::String(v.clone()));
            }
            m.insert("rep".into(), Value::Object(rep));
        }
        m
    }

    pub fn to_value(&self) -> Value {
        Value::Object(self.to_obj())
    }
}

/// The rows of a polar or path array: `(rows, dr)` present only when there is more than one row or a distance was
/// set (`cleanRows`). `r0` = the base point's distance from the center (polar), None for a path. `m` is the numbers
/// object being cleaned.
fn clean_rows(m: &Obj, polar: bool, items: f64, r0: Option<f64>) -> Option<(Option<f64>, f64)> {
    let rows = match m.get("rows") {
        None => 1.0,
        Some(v) => whole(Some(v), 1.0, max_items())?,
    };
    let dr = fin(m.get("dr")).unwrap_or(0.0);
    if polar && rows * items > max_items() {
        return None;
    }
    if rows > 1.0 {
        if dr.abs() < 1e-12 {
            return None;
        }
        if let Some(r0) = r0
            && js::min(r0, r0 + (rows - 1.0) * dr) < 1e-9
            && !(r0 < 1e-9 && dr > 0.0)
        {
            // a row would pass the center
            return None;
        }
    }
    if rows > 1.0 || dr != 0.0 { Some((Some(rows), dr)) } else { Some((None, 0.0)) }
}

/// `rowsOf(a)`: the number of rows, 1 when the data has none.
pub fn rows_of(a: &ArrayData) -> f64 {
    a.rows.filter(|r| *r != 0.0).unwrap_or(1.0)
}

fn is_rep_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 5 && k.bytes().all(|b| b.is_ascii_digit())
}

fn clean_rep_value(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(js::slice16(s, 255)),
        _ => None,
    }
}

/// `o.rep` cleaned: `Object.entries` order (integer-like keys ascending, then the rest in order; an array by its
/// indices), the first `MAX_ITEMS` entries, keys of 1 to 5 digits and non-empty string values sliced to 255 units.
fn clean_rep(v: Option<&Value>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    match v {
        Some(Value::Array(a)) => {
            for (i, val) in a.iter().take(MAX_ITEMS).enumerate() {
                if let Some(name) = clean_rep_value(val) {
                    out.push((i.to_string(), name));
                }
            }
        }
        Some(Value::Object(m)) => {
            for k in js_keys(m).into_iter().take(MAX_ITEMS) {
                if !is_rep_key(k) {
                    continue;
                }
                if let Some(name) = m.get(k).and_then(clean_rep_value) {
                    out.push((k.clone(), name));
                }
            }
        }
        _ => {}
    }
    out
}

/// `cleanArray(o)`: check numbers from a file (or from a command): clean data, or None when they do not describe an
/// array.
pub fn clean_array(o: &Value) -> Option<ArrayData> {
    let m = o.as_object()?;
    let src = match m.get("src") {
        Some(Value::String(s)) => js::slice16(s, 255),
        _ => String::new(),
    };
    let bx = fin(m.get("bx")).unwrap_or(0.0);
    let by = fin(m.get("by")).unwrap_or(0.0);
    let mut data = ArrayData {
        src,
        bx,
        by,
        kind: Kind::Rect { cols: 1.0, rows: 1.0, dx: 0.0, dy: 0.0, ang: 0.0 },
        rows: None,
        dr: 0.0,
        link: None,
        a0: None,
        rep: Vec::new(),
    };
    match m.get("kind").and_then(Value::as_str) {
        Some("rect") => {
            let cols = whole(m.get("cols"), 1.0, max_items())?;
            let rows = whole(m.get("rows"), 1.0, max_items())?;
            if cols * rows > max_items() {
                return None;
            }
            let dx = fin(m.get("dx"))?;
            let dy = fin(m.get("dy"))?;
            let ang = fin(m.get("ang")).unwrap_or(0.0);
            data.kind = Kind::Rect { cols, rows, dx, dy, ang };
        }
        Some("polar") => {
            let items = whole(m.get("items"), 1.0, max_items())?;
            let cx = fin(m.get("cx"))?;
            let cy = fin(m.get("cy"))?;
            let fill = fin(m.get("fill"))?;
            if fill == 0.0 || fill.abs() > TAU + 1e-9 {
                return None;
            }
            let fill = js::max(-TAU, js::min(TAU, fill));
            let rot = !matches!(m.get("rot"), Some(Value::Bool(false)));
            let r0 = js::hypot(bx - cx, by - cy);
            let (rows, dr) = clean_rows(m, true, items, Some(r0))?;
            data.kind = Kind::Polar { items, cx, cy, fill, rot };
            data.rows = rows;
            data.dr = dr;
        }
        Some("path") => {
            let po = m.get("path")?.as_object()?;
            let pt = po.get("type").and_then(Value::as_str).unwrap_or("");
            if !PATH_TYPES.contains(&pt) {
                return None;
            }
            let rev = js::truthy(m.get("rev"));
            let method = if m.get("method").and_then(Value::as_str) == Some("measure") { Method::Measure } else { Method::Divide };
            let align = !matches!(m.get("align"), Some(Value::Bool(false)));
            let items = whole(m.get("items"), if method == Method::Measure { 0.0 } else { 1.0 }, max_items())?;
            let sp = fin(m.get("sp")).filter(|v| *v > 0.0).unwrap_or(0.0);
            if method == Method::Measure && !(sp > 0.0) {
                return None;
            }
            path_sampler(po, rev)?;
            let (rows, dr) = clean_rows(m, false, items, None)?;
            data.kind = Kind::Path { path: po.clone(), rev, method, align, items, sp };
            data.rows = rows;
            data.dr = dr;
            if let Some(Value::String(s)) = m.get("link")
                && !s.is_empty()
            {
                data.link = Some(js::slice16(s, 64));
            }
            data.a0 = fin(m.get("a0"));
            if item_count(&data) > max_items() {
                return None;
            }
        }
        _ => return None,
    }
    let rep = clean_rep(m.get("rep"));
    if !rep.is_empty() {
        data.rep = rep;
    }
    Some(data)
}

/// The second element of an extended-data row: `row?.[1]`, where a row is an array, an object with key "1", or a
/// string (its second UTF-16 unit).
fn second_of(v: &Value) -> Option<Value> {
    match v {
        Value::Array(a) => a.get(1).cloned(),
        Value::Object(m) => m.get("1").cloned(),
        Value::String(s) => s.encode_utf16().nth(1).and_then(|u| char::from_u32(u32::from(u))).map(|c| Value::String(c.to_string())),
        _ => None,
    }
}

/// `rawOf(e)`: the objects' extended-data rows joined (`String(r?.[1] ?? '')`), or "" when the object is not an
/// insert, carries no extended data or has no [`ARRAY_APP`] rows.
pub fn raw_of(e: &Entity) -> String {
    if e.typ() != "insert" {
        return String::new();
    }
    let Some(xd) = e.extra.get("xd").and_then(Value::as_object) else { return String::new() };
    let Some(rows) = xd.get(ARRAY_APP).and_then(Value::as_array) else { return String::new() };
    let mut raw = String::new();
    for r in rows {
        // r?.[1] ?? '' then String(...)
        match second_of(r) {
            None | Some(Value::Null) => {}
            Some(v) => raw.push_str(&js::to_js_string(&v)),
        }
    }
    raw
}

/// `isAnon`: an unnamed block name (`*U<n>`, either case of the U).
pub fn is_anon_name(name: &str) -> bool {
    anon_rest(name).is_some()
}

/// `arrayOf` on an object form (`{ ...e }`, the Properties panel's closures work on one).
pub fn array_of_obj(o: &Obj) -> Option<ArrayData> {
    if o.get("type").and_then(Value::as_str) != Some("insert") {
        return None;
    }
    let rows = o.get("xd")?.as_object()?.get(ARRAY_APP)?.as_array()?;
    let mut raw = String::new();
    for r in rows {
        match second_of(r) {
            None | Some(Value::Null) => {}
            Some(v) => raw.push_str(&js::to_js_string(&v)),
        }
    }
    if raw.is_empty() {
        return None;
    }
    let v: Value = serde_json::from_str(&raw).ok()?;
    clean_array(&v)
}

/// The array a block reference carries, or None (`arrayOf`).
pub fn array_of(e: &Entity) -> Option<ArrayData> {
    let raw = raw_of(e);
    if raw.is_empty() {
        return None;
    }
    let v: Value = serde_json::from_str(&raw).ok()?;
    clean_array(&v)
}

/// [`array_of`] as a predicate (`isArray`).
pub fn is_array(e: &Entity) -> bool {
    array_of(e).is_some()
}

/// The extended-data object with `key` set to `rows` (the key keeps its place when it is already there) or removed;
/// an empty map removes the `xd` key (`withArray`'s `{ ...(e.xd || {}) }` over an object or an array of rows).
fn with_xd_rows(e: &Entity, key: &str, rows: Option<Value>) -> Entity {
    let mut o = e.clone();
    let mut xd: Obj = match o.extra.get("xd") {
        Some(Value::Object(m)) => m.clone(),
        Some(Value::Array(a)) => {
            let mut m = Obj::new();
            for (i, v) in a.iter().enumerate() {
                m.insert(i.to_string(), v.clone());
            }
            m
        }
        _ => Obj::new(),
    };
    match rows {
        Some(v) => {
            xd.insert(key.to_string(), v);
        }
        None => {
            xd.remove(key);
        }
    }
    if xd.is_empty() {
        o.extra.remove("xd");
    } else {
        o.extra.insert("xd".into(), Value::Object(xd));
    }
    o
}

/// The JSON text in 200-unit chunks for the 1000 extended-data rows: `text.slice(i, i + CHUNK)`; a cut inside a
/// surrogate pair moves the pair to the next chunk (the joined text is the reference's).
fn chunks_16(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut units = 0usize;
    for c in text.chars() {
        let w = c.len_utf16();
        if units > 0 && units.saturating_add(w) > CHUNK {
            out.push(std::mem::take(&mut cur));
            units = 0;
        }
        cur.push(c);
        units = units.saturating_add(w);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The reference with these numbers (None takes them off) (`withArray`): the numbers as JSON in 1000 rows of 200
/// characters under [`ARRAY_APP`], other extended data kept.
pub fn with_array(e: &Entity, a: Option<&ArrayData>) -> Entity {
    match a {
        Some(a) => {
            let text = js_stringify(&a.to_value());
            let rows: Vec<Value> = chunks_16(&text).into_iter().map(|c| Value::Array(vec![Value::from(1000), Value::String(c)])).collect();
            with_xd_rows(e, ARRAY_APP, Some(Value::Array(rows)))
        }
        None => with_xd_rows(e, ARRAY_APP, None),
    }
}

// ---------------------------------------------------------------------------
// where the items go

/// A point on a curve with the direction there (`at(s)`'s result).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathPoint {
    pub x: f64,
    pub y: f64,
    pub ang: f64,
}

/// A curve as something to walk along: its length, whether it is closed, and the point and direction a distance from
/// its start (`pathSampler`'s result).
#[derive(Clone, Debug, PartialEq)]
pub struct PathSampler {
    pub length: f64,
    pub closed: bool,
    pts: Vec<P2>,
    cum: Vec<f64>,
}

impl PathSampler {
    fn pt(&self, i: usize) -> P2 {
        self.pts.get(i).copied().unwrap_or(P2::new(0.0, 0.0))
    }

    fn cum_at(&self, i: usize) -> f64 {
        self.cum.get(i).copied().unwrap_or(0.0)
    }

    /// The point and direction at distance `s` from the start: along a closed curve `s` wraps, along an open one it
    /// is clamped to the ends; a zero-length piece steps to the next one that has a direction.
    pub fn at(&self, s: f64) -> PathPoint {
        let s = if self.closed { ((s % self.length) + self.length) % self.length } else { js::max(0.0, js::min(self.length, s)) };
        let n = self.cum.len();
        let mut lo = 0usize;
        let mut hi = n.saturating_sub(1);
        while hi.saturating_sub(lo) > 1 {
            let mid = (lo.saturating_add(hi)) >> 1;
            if self.cum_at(mid) <= s {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mut i = lo;
        while i.saturating_add(2) < n && self.cum_at(i.saturating_add(1)) - self.cum_at(i) < 1e-12 {
            i = i.saturating_add(1);
        }
        while i > 0 && self.cum_at(i.saturating_add(1)) - self.cum_at(i) < 1e-12 {
            i = i.saturating_sub(1);
        }
        let a = self.pt(i);
        let b = self.pt(i.saturating_add(1));
        let d = self.cum_at(i.saturating_add(1)) - self.cum_at(i);
        let u = if d > 0.0 { js::max(0.0, js::min(1.0, (s - self.cum_at(i)) / d)) } else { 0.0 };
        PathPoint { x: a.x + (b.x - a.x) * u, y: a.y + (b.y - a.y) * u, ang: (b.y - a.y).jatan2(b.x - a.x) }
    }
}

/// A curve as something to walk along (`pathSampler`): the shape's points (as `pathOf` gives them), `rev` reversed,
/// a closed curve's first point repeated at the end. None when the shape is not a curve, has fewer than two points
/// or no length.
pub fn path_sampler(p: &Obj, rev: bool) -> Option<PathSampler> {
    let e = Entity::from_value(&Value::Object(p.clone()));
    let (got_pts, closed) = path_of(&e)?;
    if got_pts.len() < 2 {
        return None;
    }
    let mut pts: Vec<P2> = got_pts.into_iter().filter(|q| q.x.is_finite() && q.y.is_finite()).collect();
    if closed {
        let first = pts.first().copied()?;
        pts.push(first);
    }
    if rev {
        pts.reverse();
    }
    let mut cum: Vec<f64> = Vec::with_capacity(pts.len());
    cum.push(0.0);
    for w in pts.windows(2) {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        let d = js::hypot(b.x - a.x, b.y - a.y);
        let last = cum.last().copied().unwrap_or(0.0);
        cum.push(last + d);
    }
    let length = cum.last().copied().unwrap_or(0.0);
    if !(length > 1e-12) {
        return None;
    }
    Some(PathSampler { length, closed, pts, cum })
}

/// How many items a path array has: measure takes as many as fit when `items` is 0, never more than fit
/// (`pathCount`).
fn path_count(a: &ArrayData, s: &PathSampler) -> f64 {
    let Kind::Path { items, sp, method, .. } = &a.kind else {
        return 0.0;
    };
    if *method != Method::Measure {
        return js::max(1.0, *items);
    }
    let fit = if s.closed { js::max(1.0, (s.length / sp - 1e-9).ceil()) } else { (s.length / sp + 1e-9).floor() + 1.0 };
    let want = if *items > 0.0 { *items } else { fit };
    js::max(1.0, js::min(want, js::min(fit, max_items())))
}

/// The distance along the path of each item (`pathStations`).
fn path_stations(a: &ArrayData, s: &PathSampler) -> Vec<f64> {
    let n = path_count(a, s);
    let Kind::Path { sp, method, .. } = &a.kind else {
        return Vec::new();
    };
    let step = if *method == Method::Measure {
        *sp
    } else if s.closed {
        s.length / n
    } else if n > 1.0 {
        s.length / (n - 1.0)
    } else {
        0.0
    };
    let mut out = Vec::new();
    let mut i = 0.0;
    while i < n {
        out.push(i * step);
        i += 1.0;
    }
    out
}

/// How many items the array has (`itemCount`).
pub fn item_count(a: &ArrayData) -> f64 {
    match &a.kind {
        Kind::Rect { cols, rows, .. } => cols * rows,
        Kind::Polar { items, .. } => items * rows_of(a),
        Kind::Path { path, rev, .. } => match path_sampler(path, *rev) {
            Some(s) => path_count(a, &s) * rows_of(a),
            None => 0.0,
        },
    }
}

/// A whole count from cleaned numbers (1..=MAX_ITEMS; 0 for anything else), for loops.
fn count_of(x: f64) -> usize {
    if !x.is_finite() || x <= 0.0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = js::min(x, max_items()) as usize;
    n
}

/// Each item's place: a matrix (a move and a turn) from the source objects to that item, in the array block's
/// coordinates (`itemMatrices`).
pub fn item_matrices(a: &ArrayData) -> Vec<M> {
    let mut out: Vec<M> = Vec::new();
    match &a.kind {
        Kind::Rect { cols, rows, dx, dy, ang } => {
            let (c, s) = (ang.jcos(), ang.jsin());
            for r in 0..count_of(*rows) {
                for k in 0..count_of(*cols) {
                    let (kf, rf) = (k as f64, r as f64);
                    out.push(m_translate(kf * dx * c - rf * dy * s, kf * dx * s + rf * dy * c));
                }
            }
        }
        Kind::Polar { items, cx, cy, fill, rot } => {
            let full = (fill.abs() - TAU).abs() < 1e-9;
            let step = if full {
                fill / items
            } else if *items > 1.0 {
                fill / (items - 1.0)
            } else {
                0.0
            };
            let center = P2::new(*cx, *cy);
            let base = P2::new(a.bx, a.by);
            let r0 = js::hypot(base.x - center.x, base.y - center.y);
            let (ux, uy) = if r0 > 1e-12 { ((base.x - center.x) / r0, (base.y - center.y) / r0) } else { (1.0, 0.0) };
            let nrows = count_of(rows_of(a));
            let nitems = count_of(*items);
            for r in 0..nrows {
                let rf = r as f64;
                let off = m_translate(ux * rf * a.dr, uy * rf * a.dr);
                let rb = m_apply(&off, base);
                for i in 0..nitems {
                    let turn = m_about(center, &m_rotate(step * i as f64));
                    if *rot {
                        out.push(if r > 0 { m_mul(&turn, &off) } else { turn });
                    } else {
                        // the items stay upright
                        let p = m_apply(&turn, rb);
                        out.push(m_translate(p.x - base.x, p.y - base.y));
                    }
                }
            }
        }
        Kind::Path { path, rev, align, .. } => {
            let Some(s) = path_sampler(path, *rev) else { return out };
            let p0 = s.at(0.0);
            let st = path_stations(a, &s);
            // an array that follows a curve puts its first item on the curve's start, whatever the curve now is; one
            // that does not, keeps it at the base point
            let (o, a0) = match a.a0 {
                Some(a0) => (P2::new(a.bx, a.by), a0),
                None => (P2::new(p0.x, p0.y), p0.ang),
            };
            for r in 0..count_of(rows_of(a)) {
                let d = r as f64 * a.dr;
                for &at in &st {
                    let p = s.at(at);
                    // a row = the same stations, to the left of the curve
                    let mv = m_translate(p.x - o.x - p.ang.jsin() * d, p.y - o.y + p.ang.jcos() * d);
                    out.push(if *align { m_mul(&mv, &m_about(o, &m_rotate(p.ang - a0))) } else { mv });
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// blocks

/// The name of the block an object references (`e.block`), for a proper insert or one kept as extra keys.
fn block_of(e: &Entity) -> Option<&str> {
    match &e.geo {
        Geo::Insert(i) => Some(&i.block),
        _ => e.extra.get("block").and_then(Value::as_str),
    }
}

/// `{ ...e, block: name }`: the reference pointing at another block.
fn set_block(e: &mut Entity, name: &str) {
    match &mut e.geo {
        Geo::Insert(i) => i.block = name.to_string(),
        _ => {
            e.extra.insert("block".into(), Value::String(name.to_string()));
        }
    }
}

/// The insert values of a reference, for an entity held as extra keys (`insertMatrix(e, blk)`'s reads of `e.x` etc.).
fn insert_of(e: &Entity) -> Insert {
    match &e.geo {
        Geo::Insert(i) => i.clone(),
        _ => {
            let f = |k: &str| e.extra.get(k).and_then(Value::as_f64);
            Insert {
                block: e.extra.get("block").and_then(Value::as_str).unwrap_or("").to_string(),
                x: f("x").unwrap_or(f64::NAN),
                y: f("y").unwrap_or(f64::NAN),
                sx: f("sx"),
                sy: f("sy"),
                rot: f("rot"),
                attrs: None,
                attloc: None,
                bp: None,
            }
        }
    }
}

/// The next free anonymous block name (`anonName`): one more than the highest `*U<n>` (any case of the `U`), as the
/// JS counts in double precision.
pub fn anon_name(doc: &Doc) -> String {
    let mut n = 0.0f64;
    for k in doc.blocks.keys() {
        if let Some(rest) = anon_rest(k) {
            let v = js::str_to_number(rest);
            n = js::max(n, v);
        }
    }
    let mut guard = 0usize;
    loop {
        let cand = format!("*U{}", js::num_to_string(n + 1.0));
        if !doc.blocks.contains_key(&cand) || guard >= 1024 {
            return cand;
        }
        n += 1.0;
        guard = guard.saturating_add(1);
    }
}

/// The digits of a `*U<n>` block name (`/^\*U(\d+)$/i`).
fn anon_rest(name: &str) -> Option<&str> {
    let b = name.as_bytes();
    if b.len() < 3 || b.first() != Some(&b'*') || !matches!(b.get(1), Some(b'U' | b'u')) {
        return None;
    }
    let rest = name.get(2..)?;
    if rest.is_empty() || !rest.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(rest)
}

/// The block names in the numbers, checked against the array block itself (`healNames`). Another program's save, or
/// a paste into another drawing, renames unnamed blocks: the array block's own references then name the right ones,
/// the numbers do not (and the old name may even be some other block here). `exclude` = names that are being
/// replaced on purpose (the items still show them).
fn heal_names(doc: &Doc, e: &Entity, a: &ArrayData, exclude: Option<&BTreeSet<String>>) -> ArrayData {
    let items: Vec<&Entity> = block_of(e)
        .and_then(|b| doc.blocks.get(b))
        .map(|blk| blk.entities.iter().filter(|x| x.typ() == "insert").collect())
        .unwrap_or_default();
    let rep = a.rep.clone();
    let mut skip: BTreeSet<&str> = BTreeSet::new();
    if let Some(ex) = exclude {
        for x in ex {
            skip.insert(x.as_str());
        }
    }
    for (_, v) in &a.rep {
        skip.insert(v.as_str());
    }
    let mut src = a.src.clone();
    let mut changed = false;
    if !doc.blocks.contains_key(&src) || (!items.is_empty() && !items.iter().any(|x| block_of(x) == Some(src.as_str()))) {
        let mut count: Vec<(String, usize)> = Vec::new();
        for (i, x) in items.iter().enumerate() {
            // `if (!rep[i] && ...)`: an item the numbers replace is not the source
            if rep.iter().any(|(k, v)| *k == i.to_string() && !v.is_empty()) {
                continue;
            }
            let Some(bn) = block_of(x) else { continue };
            if !doc.blocks.contains_key(bn) || skip.contains(bn) {
                continue;
            }
            if let Some(entry) = count.iter_mut().find(|(n, _)| n == bn) {
                entry.1 = entry.1.saturating_add(1);
            } else {
                count.push((bn.to_string(), 1));
            }
        }
        // `[...count].sort((p, q) => q[1] - p[1])[0]`: the highest count, the first seen on a tie
        let mut best: Option<&(String, usize)> = None;
        for c in &count {
            if best.is_none_or(|b| c.1 > b.1) {
                best = Some(c);
            }
        }
        if let Some((bn, _)) = best
            && bn != &src
        {
            src = bn.clone();
            changed = true;
        }
    }
    let mut kept: Vec<(String, String)> = Vec::new();
    for (k, old) in rep {
        let idx = js::str_to_number(&k);
        let it = if idx.is_finite() && idx >= 0.0 && idx.fract() == 0.0 && idx < items.len() as f64 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            items.get(idx as usize).copied()
        } else {
            None
        };
        let ib = it.and_then(block_of);
        let next = match ib {
            Some(ib)
                if doc.blocks.contains_key(ib)
                    && Some(ib) != Some(src.as_str())
                    && ib != old.as_str()
                    && !exclude.is_some_and(|ex| ex.contains(ib)) =>
            {
                changed = true;
                Some(ib.to_string())
            }
            _ => {
                if !doc.blocks.contains_key(&old) {
                    changed = true;
                    None
                } else {
                    Some(old.clone())
                }
            }
        };
        if let Some(v) = next {
            kept.push((k, v));
        }
    }
    if !changed {
        return a.clone();
    }
    let mut out = a.clone();
    out.src = src;
    out.rep = kept;
    out
}

/// The reference with its block names put right (see [`heal_names`]); the same object when they were. Inside
/// `doc.change` when it changes (`healArray`).
pub fn heal_array(doc: &mut Doc, e: &Entity, map: SpaceId) -> Result<Entity, DocError> {
    let Some(a) = array_of(e) else { return Ok(e.clone()) };
    let h = heal_names(doc, e, &a, None);
    if h == a {
        return Ok(e.clone());
    }
    let ent = with_array(e, Some(&h));
    match e.id {
        Some(id) => Ok(doc.update_in(id, ent, map)?.unwrap_or_else(|| e.clone())),
        None => Ok(e.clone()),
    }
}

/// The array block's contents: one reference per item (`itemInserts`).
fn item_inserts(doc: &Doc, a: &ArrayData) -> Vec<Entity> {
    let base = P2::new(a.bx, a.by);
    item_matrices(a)
        .into_iter()
        .enumerate()
        .map(|(i, m)| {
            let name = a.rep_at(i).filter(|n| doc.blocks.contains_key(*n)).unwrap_or(a.src.as_str()).to_string();
            let p = m_apply(&m, base); // every item's block has the array's base point as its own
            let mut o = Obj::new();
            o.insert("type".into(), Value::String("insert".into()));
            o.insert("layer".into(), Value::String("0".into()));
            o.insert("color".into(), Value::from(0));
            o.insert("block".into(), Value::String(name));
            o.insert("x".into(), num(p.x));
            o.insert("y".into(), num(p.y));
            o.insert("sx".into(), Value::from(1));
            o.insert("sy".into(), Value::from(1));
            o.insert("rot".into(), num(m[1].jatan2(m[0])));
            Entity::from_value(&Value::Object(o))
        })
        .collect()
}

/// The bounds of what the objects cover, or None (`boundsOf`).
pub fn bounds_of(ents: &[Entity], blocks: Option<&Blocks>) -> Option<Bounds> {
    let mut b = Bounds { min_x: f64::INFINITY, min_y: f64::INFINITY, max_x: f64::NEG_INFINITY, max_y: f64::NEG_INFINITY };
    for e in ents {
        let eb = entity_bounds(e, blocks);
        if valid_bounds(&eb) {
            b = Bounds {
                min_x: js::min(b.min_x, eb.min_x),
                min_y: js::min(b.min_y, eb.min_y),
                max_x: js::max(b.max_x, eb.max_x),
                max_y: js::max(b.max_y, eb.max_y),
            };
        }
    }
    valid_bounds(&b).then_some(b)
}

/// `{ ...a, src, bx, by }`: the numbers object with the three fields put (or replaced where they stand) in JS object
/// literal order.
fn numbers_with(a: &Value, src: &str, base: P2) -> Obj {
    let mut m = a.as_object().cloned().unwrap_or_default();
    m.insert("src".into(), Value::String(src.to_string()));
    m.insert("bx".into(), num(base.x));
    m.insert("by".into(), num(base.y));
    m
}

/// Inside `doc.change`: the objects (in the open space) become an array. `a` = the numbers without `src` / `bx` /
/// `by` (`bx`, `by` may be given; else the middle of the objects, or the start of the path). → the block reference,
/// or None (nothing to array, refused numbers, too many).
pub fn make_array(doc: &mut Doc, ents: &[Entity], a: &Value, map: SpaceId) -> Result<Option<Entity>, DocError> {
    let src: Vec<Entity> = ents.iter().filter(|e| e.typ() != "viewport").cloned().collect();
    if src.is_empty() {
        return Ok(None);
    }
    let mut base: Option<P2> = match (fin(a.get("bx")), fin(a.get("by"))) {
        (Some(bx), Some(by)) => Some(P2::new(bx, by)),
        _ => None,
    };
    if base.is_none() && a.get("kind").and_then(Value::as_str) == Some("path") {
        let rev = js::truthy(a.get("rev"));
        let Some(s) = a.get("path").and_then(Value::as_object).and_then(|p| path_sampler(p, rev)) else {
            return Ok(None);
        };
        let p = s.at(0.0);
        base = Some(P2::new(p.x, p.y));
    }
    let base = match base {
        Some(b) => b,
        None => match bounds_of(&src, Some(&doc.blocks)) {
            Some(b) => P2::new((b.min_x + b.max_x) / 2.0, (b.min_y + b.max_y) / 2.0),
            None => P2::new(0.0, 0.0),
        },
    };
    let src_name = anon_name(doc);
    let Some(data) = clean_array(&Value::Object(numbers_with(a, &src_name, base))) else { return Ok(None) };
    let n = item_count(&data);
    if !(n >= 1.0) || n > max_items() {
        return Ok(None);
    }
    let src_ents: Vec<Entity> = src
        .iter()
        .map(|e| {
            let mut c = e.clone();
            c.id = None;
            c.extra.remove("id");
            c.extra.remove("key");
            c.extra.remove("handle");
            c
        })
        .collect();
    doc.define_block(&Block::new(&src_name, base, src_ents))?;
    let name = anon_name(doc);
    let inserts = item_inserts(doc, &data);
    doc.define_block(&Block::new(&name, base, inserts))?;
    for e in &src {
        if let Some(id) = e.id
            && doc.space_entities(map).any(|x| x.id == Some(id))
        {
            doc.remove_in(id, map)?;
        }
    }
    let first = src.first();
    let layer = first.map(|e| e.layer_str()).filter(|l| !l.is_empty()).unwrap_or("0").to_string();
    let mut o = Obj::new();
    o.insert("type".into(), Value::String("insert".into()));
    o.insert("layer".into(), Value::String(layer));
    o.insert("color".into(), Value::Null);
    o.insert("block".into(), Value::String(name));
    o.insert("x".into(), num(base.x));
    o.insert("y".into(), num(base.y));
    o.insert("sx".into(), Value::from(1));
    o.insert("sy".into(), Value::from(1));
    o.insert("rot".into(), Value::from(0));
    let ent = with_array(&Entity::from_value(&Value::Object(o)), Some(&data));
    Ok(Some(doc.add_in(ent, map)?))
}

/// Inside `doc.change`: build the array block again from the reference's numbers. A block other references share is
/// left to them. `exclude` = names being replaced on purpose (see [`heal_names`]).
pub fn sync_array(doc: &mut Doc, e: &Entity, map: SpaceId, exclude: Option<&BTreeSet<String>>) -> Result<Entity, DocError> {
    let Some(a) = array_of(e) else { return Ok(e.clone()) };
    let healed = heal_names(doc, e, &a, exclude);
    if !doc.blocks.contains_key(&healed.src) {
        // nothing to build from: the reference stays as the file had it
        return Ok(e.clone());
    }
    let mut cur = e.clone();
    if healed != a {
        let ent = with_array(e, Some(&healed));
        if let Some(id) = e.id
            && let Some(updated) = doc.update_in(id, ent, map)?
        {
            cur = updated;
        }
    }
    let shared = block_of(&cur).is_none_or(|b| !doc.blocks.contains_key(b) || doc.block_uses(b) > 1);
    let name = if shared { anon_name(doc) } else { block_of(&cur).unwrap_or("").to_string() };
    let inserts = item_inserts(doc, &healed);
    doc.define_block(&Block::new(&name, P2::new(healed.bx, healed.by), inserts))?;
    if block_of(&cur) != Some(name.as_str()) {
        let mut upd = cur.clone();
        set_block(&mut upd, &name);
        if let Some(id) = cur.id
            && let Some(updated) = doc.update_in(id, upd, map)?
        {
            cur = updated;
        }
    }
    Ok(cur)
}

// ---------------------------------------------------------------------------
// a path array that follows its curve: the curve carries a token (extended data LINK_APP, so it survives a copy, DXF
// and DWG where a handle would be made again), the array's numbers name it in `link`

/// The curve's link token (`linkToken`), or None.
pub fn link_token(e: &Entity) -> Option<String> {
    let xd = e.extra.get("xd")?.as_object()?;
    let x = xd.get(LINK_APP)?.as_array()?;
    let first = x.first()?;
    let v = second_of(first)?;
    if !js::truthy(Some(&v)) {
        return None;
    }
    Some(js::to_js_string(&v))
}

/// The reference with its link token set, keeping its other extended data (`withLinkToken`).
pub fn with_link_token(e: &Entity, tok: &str) -> Entity {
    with_xd_rows(e, LINK_APP, Some(Value::Array(vec![Value::Array(vec![Value::from(1000), Value::String(tok.to_string())])])))
}

/// The reference's next token: `'k'` and 11 base-36 characters. The reference draws `Math.random()` and the clock;
/// the port takes the run's start time (8 base-36 characters) and a counter (3), so two tokens never match in a run.
pub fn new_link_token() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    static START: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let width = |mut n: u64, w: usize| -> String {
        let mut digits = vec![b'0'; w];
        for d in digits.iter_mut().rev() {
            *d = usize::try_from(n % 36).ok().and_then(|i| ALPHABET.get(i)).copied().unwrap_or(b'0');
            n /= 36;
        }
        String::from_utf8_lossy(&digits).into_owned()
    };
    let start = *START.get_or_init(|| {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        u64::try_from(ms).unwrap_or(0) % 2_821_109_907_456 // 36^8
    });
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("k{}{}", width(start, 8), width(n, 3))
}

/// A curve as the array keeps it: the shape only (`pathShape`: no id, key, handle, layer, colour, extended data,
/// linetype, lineweight or transparency).
pub fn path_shape(e: &Entity) -> Obj {
    let mut p = e.clone();
    p.id = None;
    p.extra.remove("id");
    p.layer = None;
    p.color = None;
    p.lt = None;
    p.lw = None;
    for k in ["key", "handle", "xd", "tr"] {
        p.extra.remove(k);
    }
    p.to_obj()
}

// ---------------------------------------------------------------------------
// the array block's matrix on the reference, and exploding it

/// The array block's matrix on the reference (no drawing needed: the base point is in the numbers) (`refMatrix`).
pub fn ref_matrix(e: &Entity, a: &ArrayData) -> M {
    insert_matrix(&insert_of(e), &Block::new("", P2::new(a.bx, a.by), Vec::new()))
}

/// Plain copies: the source objects once per item, where the array shows them (`explodeArray`). None = not an array
/// (or its blocks are missing).
pub fn explode_array(doc: &Doc, e: &Entity) -> Option<Vec<Entity>> {
    array_of(e)?;
    let blk = block_of(e).and_then(|b| doc.blocks.get(b))?;
    let m = insert_matrix(&insert_of(e), blk);
    let mut out: Vec<Entity> = Vec::new();
    for it in blk.entities.iter() {
        if it.typ() != "insert" {
            let mut c = tx_entity(it, &m);
            c.id = None;
            c.extra.remove("id");
            out.push(c);
            continue;
        }
        let Some(sb) = block_of(it).and_then(|b| doc.blocks.get(b)) else { continue };
        let m2 = m_mul(&m, &insert_matrix(&insert_of(it), sb));
        for c in sb.entities.iter() {
            let mut x = tx_entity(c, &m2);
            if x.layer_str() == "0" {
                x.layer = e.layer.clone();
            }
            if matches!(x.color, Some(Color::Num(n)) if n == 0.0) {
                x.color = Some(e.color.clone().unwrap_or(Color::Null));
            }
            x.id = None;
            x.extra.remove("id");
            x.extra.remove("key");
            x.extra.remove("handle");
            out.push(x);
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// slice 2/2: the edit hook, the curve link pass, item swapping, the grips, the plain copies and the default

/// `arrayCopies(ents, a, limit)`: plain copies of the objects for every item but the first (which is the objects
/// themselves). None = more than `limit`.
pub fn array_copies(ents: &[Entity], a: &ArrayData, limit: usize) -> Option<Vec<Entity>> {
    let mut out: Vec<Entity> = Vec::new();
    let ms = item_matrices(a);
    for m in ms.iter().skip(1) {
        for e in ents {
            out.push(tx_entity(e, m));
            if out.len() > limit {
                return None;
            }
        }
    }
    Some(out)
}

/// `fromPlain(q)`: the numbers ARRAY's own prompt keeps (`{ kind, cols, rows, dx, dy }` / `{ kind, center, items, fill,
/// rotate, rows, dr }`) as array data (before `cleanArray`, which the callers call).
pub fn from_plain(q: &Value) -> Value {
    if q.get("kind").and_then(Value::as_str) == Some("rect") {
        let mut m = Obj::new();
        m.insert("kind".into(), Value::String("rect".into()));
        for k in ["cols", "rows", "dx", "dy"] {
            m.insert(k.into(), q.get(k).cloned().unwrap_or(Value::Null));
        }
        m.insert("ang".into(), Value::from(0));
        return Value::Object(m);
    }
    let center = q.get("center");
    let mut m = Obj::new();
    m.insert("kind".into(), Value::String("polar".into()));
    m.insert("cx".into(), center.and_then(|c| c.get("x")).cloned().unwrap_or(Value::Null));
    m.insert("cy".into(), center.and_then(|c| c.get("y")).cloned().unwrap_or(Value::Null));
    m.insert("items".into(), q.get("items").cloned().unwrap_or(Value::Null));
    m.insert("fill".into(), q.get("fill").cloned().unwrap_or(Value::Null));
    m.insert("rot".into(), Value::Bool(q.get("rotate") != Some(&Value::Bool(false))));
    let rows = q.get("rows").filter(|v| js::truthy(Some(v))).cloned().unwrap_or_else(|| Value::from(1));
    let dr = q.get("dr").filter(|v| js::truthy(Some(v))).cloned().unwrap_or_else(|| Value::from(0));
    m.insert("rows".into(), rows);
    m.insert("dr".into(), dr);
    Value::Object(m)
}

/// `arrayAssocOn(engine)` over the engine's own switch (`engine.arrayAssoc`): false until set.
pub fn array_assoc_on(setting: Option<bool>) -> bool {
    setting.unwrap_or(false)
}

/// `setArrayAssoc(engine, on)` → the new switch. The reference also keeps it in `localStorage`; a host keeps it
/// across runs if it saves the engine's setting.
pub fn set_array_assoc(setting: &mut Option<bool>, on: bool) -> bool {
    *setting = Some(on);
    on
}

/// `itemAt(doc, e, pt)`: which item is at (or nearest) a point of the drawing → index, or -1.
pub fn item_at(doc: &Doc, e: &Entity, pt: P2) -> isize {
    let Some(a) = array_of(e) else { return -1 };
    let Some(blk) = block_of(e).and_then(|b| doc.blocks.get(b)) else { return -1 };
    let m = ref_matrix(e, &a);
    let mut best: isize = -1;
    let mut bd = f64::INFINITY;
    for (i, it) in blk.entities.iter().enumerate() {
        if it.typ() != "insert" {
            continue;
        }
        let ins = insert_of(it);
        let b = block_of(it).and_then(|b| doc.blocks.get(b)).map(|_| entity_bounds(&tx_entity(it, &m), Some(&doc.blocks)));
        let at = m_apply(&m, P2::new(ins.x, ins.y));
        let mut d = js::hypot(at.x - pt.x, at.y - pt.y);
        if let Some(bb) = b.as_ref().filter(|bb| valid_bounds(bb)) {
            let cx = js::max(bb.min_x, js::min(bb.max_x, pt.x));
            let cy = js::max(bb.min_y, js::min(bb.max_y, pt.y));
            let inside = js::hypot(cx - pt.x, cy - pt.y);
            // inside its box wins; the nearest centre breaks a tie
            d = if inside < 1e-12 {
                js::hypot((bb.min_x + bb.max_x) / 2.0 - pt.x, (bb.min_y + bb.max_y) / 2.0 - pt.y) * 1e-6
            } else {
                inside
            };
        }
        if d < bd {
            bd = d;
            best = isize::try_from(i).unwrap_or(-1);
        }
    }
    best
}

/// Inside `doc.change`: the items at `indexes` show `ents` (objects of the open space, taken with `base` as their
/// base point) instead of the source objects → the reference.
pub fn replace_items(doc: &mut Doc, e: &Entity, indexes: &[isize], ents: &[Entity], base: P2, map: SpaceId) -> Result<Entity, DocError> {
    let Some(a) = array_of(e) else { return Ok(e.clone()) };
    let src: Vec<Entity> = ents.iter().filter(|x| x.typ() != "viewport" && x.id != e.id).cloned().collect();
    if src.is_empty() || indexes.is_empty() {
        return Ok(e.clone());
    }
    let name = anon_name(doc);
    // the replacement is kept relative to its base point, placed on the array's base point
    let shift = m_translate(a.bx - base.x, a.by - base.y);
    let entities: Vec<Entity> = src
        .iter()
        .map(|x| {
            let mut c = tx_entity(x, &shift);
            c.id = None;
            c.extra.remove("id");
            c.extra.remove("key");
            c.extra.remove("handle");
            c
        })
        .collect();
    doc.define_block(&Block::new(&name, P2::new(a.bx, a.by), entities))?;
    for x in &src {
        if let Some(id) = x.id
            && doc.space_entities(map).any(|y| y.id == Some(id))
        {
            doc.remove_in(id, map)?;
        }
    }
    let mut rep: Vec<(String, String)> = a.rep.clone();
    let n = item_count(&a);
    for i in indexes {
        if *i >= 0 && (*i as f64) < n {
            let key = i.to_string();
            if let Some(x) = rep.iter_mut().find(|(k, _)| *k == key) {
                x.1 = name.clone();
            } else {
                rep.push((key, name.clone()));
            }
        }
    }
    // Object.entries order: integer-like keys ascending (cleanArray sorts them again on the next read)
    rep.sort_by(|a, b| {
        let (x, y) = (js::str_to_number(&a.0), js::str_to_number(&b.0));
        x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
    });
    let exclude: BTreeSet<String> = a.rep.iter().map(|(_, v)| v.clone()).collect();
    let mut next = a.clone();
    next.rep = rep;
    let updated = with_array(e, Some(&next));
    let cur = match e.id {
        Some(id) => doc.update_in(id, updated, map)?.unwrap_or_else(|| e.clone()),
        None => e.clone(),
    };
    sync_array(doc, &cur, map, Some(&exclude))
}

// ---- grips: the base point (moves the array), a spacing grip at the second item, a count grip past the last one

fn radial_unit(a: &ArrayData) -> P2 {
    let Kind::Polar { cx, cy, .. } = &a.kind else { return P2::new(1.0, 0.0) };
    let r = js::hypot(a.bx - cx, a.by - cy);
    if r > 1e-12 { P2::new((a.bx - cx) / r, (a.by - cy) / r) } else { P2::new(1.0, 0.0) }
}

/// Where item i's base point sits round the center of a polar array (`itemTurnPoint`).
fn item_turn_point(a: &ArrayData, i: f64) -> P2 {
    let Kind::Polar { cx, cy, items, fill, .. } = &a.kind else { return P2::new(a.bx, a.by) };
    let full = (fill.abs() - TAU).abs() < 1e-9;
    let step = if full {
        fill / items
    } else if *items > 1.0 {
        fill / (items - 1.0)
    } else {
        0.0
    };
    m_apply(&m_about(P2::new(*cx, *cy), &m_rotate(step * i)), P2::new(a.bx, a.by))
}

/// `arrayGrips(e)`: the grips of an array reference (None = not an array).
pub fn array_grips(e: &Entity) -> Option<Vec<Grip>> {
    let a = array_of(e)?;
    let m = ref_matrix(e, &a);
    let p = |x: f64, y: f64, key: &str| {
        let q = m_apply(&m, P2::new(x, y));
        Grip { x: q.x, y: q.y, key: key.to_string() }
    };
    let ins = insert_of(e);
    let mut out = vec![Grip { x: ins.x, y: ins.y, key: "p".into() }];
    match &a.kind {
        Kind::Rect { cols, rows, dx, dy, ang } => {
            let c = ang.jcos();
            let s = ang.jsin();
            let col = |k: f64| (a.bx + k * dx * c, a.by + k * dx * s);
            let row = |r: f64| (a.bx - r * dy * s, a.by + r * dy * c);
            if *cols > 1.0 {
                let (x, y) = col(1.0);
                out.push(p(x, y, "arr:dx"));
            }
            let (x, y) = col(cols - 0.5);
            out.push(p(x, y, "arr:cols"));
            if *rows > 1.0 {
                let (x, y) = row(1.0);
                out.push(p(x, y, "arr:dy"));
            }
            let (x, y) = row(rows - 0.5);
            out.push(p(x, y, "arr:rows"));
        }
        Kind::Polar { items, fill, .. } => {
            let full = (fill.abs() - TAU).abs() < 1e-9;
            if *items > 1.0 {
                let q = item_turn_point(&a, 1.0);
                out.push(p(q.x, q.y, "arr:items"));
            }
            if !full && *items > 2.0 {
                let q = item_turn_point(&a, items - 1.0);
                out.push(p(q.x, q.y, "arr:fill"));
            }
            if a.dr != 0.0 {
                let u = radial_unit(&a);
                let at = |k: f64, key: &str| p(a.bx + u.x * k * a.dr, a.by + u.y * k * a.dr, key);
                if rows_of(&a) > 1.0 {
                    out.push(at(1.0, "arr:dy"));
                }
                out.push(at(rows_of(&a) - 0.5, "arr:rows"));
            }
        }
        Kind::Path { path, rev, .. } => {
            if let Some(s) = path_sampler(path, *rev) {
                let st = path_stations(&a, &s);
                if st.len() > 1
                    && let Some(s1) = st.get(1)
                {
                    let q = s.at(*s1);
                    out.push(p(q.x, q.y, "arr:sp"));
                }
                if a.dr != 0.0
                    && let Some(m0) = item_matrices(&a).first().copied()
                {
                    let q = m_apply(&m0, P2::new(a.bx, a.by));
                    let n = s.at(0.0);
                    let at = |k: f64, key: &str| p(q.x - n.ang.jsin() * k * a.dr, q.y + n.ang.jcos() * k * a.dr, key);
                    if rows_of(&a) > 1.0 {
                        out.push(at(1.0, "arr:dy"));
                    }
                    out.push(at(rows_of(&a) - 0.5, "arr:rows"));
                }
            }
        }
    }
    Some(out)
}

/// `arrayGripMove(e, key, to)`: the array with its grip `key` dragged to `to` (None = not an array, not a grip of it,
/// or numbers that are refused).
pub fn array_grip_move(e: &Entity, key: &str, to: P2) -> Option<Entity> {
    let a = array_of(e)?;
    if !key.starts_with("arr:") {
        return None;
    }
    let inv = m_inverse(&ref_matrix(e, &a))?;
    let q = m_apply(&inv, to);
    let dx = q.x - a.bx;
    let dy = q.y - a.by;
    let mut next = a.clone();
    match &a.kind {
        Kind::Rect { dx: sdx, dy: sdy, ang, .. } => {
            let c = ang.jcos();
            let s = ang.jsin();
            let u = dx * c + dy * s;
            let v = -dx * s + dy * c;
            if key == "arr:dx" && u.abs() > 1e-9 {
                next.kind = Kind::Rect { cols: cols_of(&a), rows: rows_of_rect(&a), dx: u, dy: *sdy, ang: *ang };
            } else if key == "arr:dy" && v.abs() > 1e-9 {
                next.kind = Kind::Rect { cols: cols_of(&a), rows: rows_of_rect(&a), dx: *sdx, dy: v, ang: *ang };
            } else if key == "arr:cols" && sdx.abs() > 1e-12 {
                next.kind =
                    Kind::Rect { cols: js::max(1.0, js::round(u / sdx + 0.5)), rows: rows_of_rect(&a), dx: *sdx, dy: *sdy, ang: *ang };
            } else if key == "arr:rows" && sdy.abs() > 1e-12 {
                next.kind = Kind::Rect { cols: cols_of(&a), rows: js::max(1.0, js::round(v / sdy + 0.5)), dx: *sdx, dy: *sdy, ang: *ang };
            } else {
                return None;
            }
        }
        Kind::Polar { items, cx, cy, fill, rot } => {
            if key == "arr:rows" || key == "arr:dy" {
                // the distance along the radius
                let u = radial_unit(&a);
                let v = (q.x - a.bx) * u.x + (q.y - a.by) * u.y;
                let dr = a.dr;
                if key == "arr:dy" {
                    if v.abs() < 1e-9 {
                        return None;
                    }
                    next.dr = v;
                } else if dr.abs() > 1e-12 {
                    next.rows = Some(js::max(1.0, js::round(v / dr + 0.5)));
                } else {
                    return None;
                }
                let c = clean_array(&next.to_value())?;
                return (item_count(&c) <= max_items()).then(|| with_array(e, Some(&c)));
            }
            let a0 = (a.by - cy).jatan2(a.bx - cx);
            let a1 = (q.y - cy).jatan2(q.x - cx);
            let dir = if *fill < 0.0 { -1.0 } else { 1.0 };
            let mut sweep = (a1 - a0) * dir;
            sweep = ((sweep % TAU) + TAU) % TAU;
            if sweep < 1e-6 {
                return None;
            }
            let full = (fill.abs() - TAU).abs() < 1e-9;
            if key == "arr:fill" {
                next.kind = Kind::Polar { items: *items, cx: *cx, cy: *cy, fill: dir * sweep, rot: *rot };
            } else if key == "arr:items" {
                let n = js::max(2.0, js::min(max_items(), if full { js::round(TAU / sweep) } else { js::round(fill.abs() / sweep) + 1.0 }));
                next.kind = Kind::Polar { items: n, cx: *cx, cy: *cy, fill: *fill, rot: *rot };
            } else {
                return None;
            }
        }
        Kind::Path { path, rev, method, align, items, sp } => {
            if key == "arr:rows" || key == "arr:dy" {
                // the distance to the left of the curve
                let s = path_sampler(path, *rev)?;
                let m0 = item_matrices(&a).first().copied()?;
                let q0 = m_apply(&m0, P2::new(a.bx, a.by));
                let n = s.at(0.0);
                let v = (q.x - q0.x) * -n.ang.jsin() + (q.y - q0.y) * n.ang.jcos();
                let dr = a.dr;
                if key == "arr:dy" {
                    if v.abs() < 1e-9 {
                        return None;
                    }
                    next.dr = v;
                } else if dr.abs() > 1e-12 {
                    next.rows = Some(js::max(1.0, js::round(v / dr + 0.5)));
                } else {
                    return None;
                }
                let c = clean_array(&next.to_value())?;
                return (item_count(&c) <= max_items()).then(|| with_array(e, Some(&c)));
            }
            if key != "arr:sp" {
                return None;
            }
            let s = path_sampler(path, *rev)?;
            let m0 = item_matrices(&a).first().copied()?;
            let q0 = m_apply(&m0, P2::new(a.bx, a.by));
            let d = js::hypot(q.x - q0.x, q.y - q0.y);
            if d < 1e-9 {
                return None;
            }
            if *method == Method::Measure {
                next.kind = Kind::Path { path: path.clone(), rev: *rev, method: *method, align: *align, items: *items, sp: d };
            } else {
                let n = js::max(2.0, js::min(max_items(), js::round(s.length / d) + if s.closed { 0.0 } else { 1.0 }));
                next.kind = Kind::Path { path: path.clone(), rev: *rev, method: *method, align: *align, items: n, sp: *sp };
            }
        }
    }
    let clean = clean_array(&next.to_value())?;
    (item_count(&clean) <= max_items()).then(|| with_array(e, Some(&clean)))
}

// ---- the edit hook and the curve link pass

/// `closeTo(a, b)`: numbers within a relative 1e-9, arrays and objects element-wise, everything else equal.
fn close_to(x: &Value, y: &Value) -> bool {
    match (x, y) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            (a - b).abs() <= 1e-9 * js::max(1.0, js::max(a.abs(), b.abs()))
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(p, q)| close_to(p, q)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| close_to(v, w))),
        _ => x == y,
    }
}

fn unlink(a: &ArrayData) -> ArrayData {
    let mut n = a.clone();
    n.link = None;
    n
}

fn tok_of(e: &Option<Entity>) -> Option<String> {
    e.as_ref().and_then(link_token)
}

fn arr_of(e: &Option<Entity>) -> Option<ArrayData> {
    e.as_ref().and_then(array_of)
}

fn link_of(e: &Option<Entity>) -> Option<String> {
    arr_of(e).and_then(|a| a.link)
}

/// One operation record as the link pass keeps it: the object from before the change and from after it.
struct Rec {
    before: Option<Entity>,
    after: Option<Entity>,
}

fn rec_of<'a>(recs: &'a [(u64, Rec)], id: u64) -> Option<&'a Rec> {
    recs.iter().find(|(i, _)| *i == id).map(|(_, r)| r)
}

fn todo_set(todo: &mut Vec<(u64, SpaceId)>, id: u64, space: SpaceId) {
    if let Some(e) = todo.iter_mut().find(|(i, _)| *i == id) {
        e.1 = space;
    } else {
        todo.push((id, space));
    }
}

/// The array's message when its curve can no longer carry it (the catalog's `arrays.follow.curve`, else the
/// reference's English default).
fn curve_note() -> String {
    let cat = cc_cad::i18n::catalog();
    if cat.has("arrays.follow.curve") {
        cat.t("arrays.follow.curve", &[])
    } else {
        "A curve an array follows can no longer carry it: the array keeps its last shape.".to_string()
    }
}

/// The part of [`array_hook`] for curves: copies of a curve or an array, a curve changed or erased. `todo` gets the
/// arrays to build again (`linkPass`).
fn link_pass(doc: &mut Doc, ops: &[EntOp], todo: &mut Vec<(u64, SpaceId)>) -> Result<(), DocError> {
    // map → id → { before (first seen), after (last seen) }, in first-seen order
    let mut by_map: Vec<(SpaceId, Vec<(u64, Rec)>)> = Vec::new();
    for op in ops {
        let recs = if let Some((_, r)) = by_map.iter_mut().find(|(m, _)| *m == op.space) {
            r
        } else {
            by_map.push((op.space, Vec::new()));
            match by_map.last_mut() {
                Some((_, r)) => r,
                None => continue,
            }
        };
        if let Some((_, r)) = recs.iter_mut().find(|(i, _)| *i == op.id) {
            r.after = op.after.clone();
        } else {
            recs.push((op.id, Rec { before: op.before.clone(), after: op.after.clone() }));
        }
    }
    let mut said = false;
    for (map, recs) in by_map {
        if !recs.iter().any(|(_, r)| {
            tok_of(&r.before).is_some() || tok_of(&r.after).is_some() || link_of(&r.after).is_some() || link_of(&r.before).is_some()
        }) {
            continue;
        }
        // a curve copied (its token is then on two objects): the copy gets a token of its own
        let mut renamed: Vec<(String, String)> = Vec::new();
        for (id, r) in &recs {
            let tk = match (&r.before, &r.after) {
                (None, Some(after)) => link_token(after),
                _ => None,
            };
            let Some(tk) = tk else { continue };
            let other = doc.space_entities(map).any(|x| x.id != Some(*id) && link_token(x).as_deref() == Some(tk.as_str()));
            if !other {
                continue;
            }
            let nt = new_link_token();
            if let Some(cur) = doc.get_in(map, *id).cloned() {
                doc.update_in(*id, with_link_token(&cur, &nt), map)?;
            }
            renamed.push((tk, nt));
        }
        // an array that arrived: tied only to a curve that was touched in this same step (the array's own making), or
        // copied with it; else no link
        for (id, r) in &recs {
            let a = match (&r.before, &r.after) {
                (None, Some(after)) => array_of(after),
                _ => None,
            };
            let Some(a) = a else { continue };
            let Some(link) = a.link.clone() else { continue };
            let Some(e) = doc.get_in(map, *id).cloned() else { continue };
            let mut tk: Option<String> = Some(link.clone());
            if let Some((_, nt)) = renamed.iter().find(|(k, _)| *k == link) {
                tk = Some(nt.clone());
            } else {
                let curve = doc.space_entities(map).find(|x| link_token(x).as_deref() == Some(link.as_str())).cloned();
                let touched = curve.and_then(|c| rec_of(&recs, c.id.unwrap_or(0)).map(|rc| rc.after.is_some())).unwrap_or(false);
                if !touched {
                    tk = None; // the curve was not touched in this step: this is a copy of the array alone
                }
            }
            if tk.as_deref() == Some(link.as_str()) {
                continue;
            }
            let next_a = match tk {
                Some(t) => {
                    let mut x = a.clone();
                    x.link = Some(t);
                    x
                }
                None => unlink(&a),
            };
            doc.update_in(*id, with_array(&e, Some(&next_a)), map)?;
            todo_set(todo, *id, map);
        }
        // curves changed or erased
        for (_, r) in &recs {
            let tk = match (&r.before, &r.after) {
                (Some(before), _) => link_token(before).or_else(|| link_token(r.after.as_ref().unwrap_or(before))),
                (None, _) => None,
            };
            let Some(tk) = tk else { continue };
            if r.before.is_none() {
                continue;
            }
            let followers: Vec<(u64, Entity)> = doc
                .space_entities(map)
                .filter(|x| array_of(x).and_then(|a| a.link).as_deref() == Some(tk.as_str()))
                .filter_map(|x| x.id.map(|id| (id, x.clone())))
                .collect();
            for (xid, x) in followers {
                let Some(a) = array_of(&x) else { continue };
                let (a_rev, a_path) = match &a.kind {
                    Kind::Path { rev, path, .. } => (*rev, path.clone()),
                    _ => continue,
                };
                let Some(after) = r.after.as_ref() else {
                    // erased: the array keeps its last shape
                    doc.update_in(xid, with_array(&x, Some(&unlink(&a))), map)?;
                    todo_set(todo, xid, map);
                    continue;
                };
                if link_token(after).as_deref() != Some(tk.as_str()) {
                    doc.update_in(xid, with_array(&x, Some(&unlink(&a))), map)?;
                    todo_set(todo, xid, map);
                    continue;
                }
                let inv = m_inverse(&ref_matrix(&x, &a));
                let next: Option<Obj> = match (inv, PATH_TYPES.contains(&after.typ())) {
                    (Some(inv), true) => Some(path_shape(&tx_entity(after, &inv))),
                    _ => None,
                };
                let Some(next) = next else {
                    if !said {
                        said = true;
                        doc.note(&curve_note());
                    }
                    continue;
                };
                if path_sampler(&next, a_rev).is_none() {
                    if !said {
                        said = true;
                        doc.note(&curve_note());
                    }
                    continue;
                }
                if close_to(&Value::Object(next.clone()), &Value::Object(a_path)) {
                    continue;
                }
                let mut m = a.to_obj();
                m.insert("path".into(), Value::Object(next));
                let Some(c) = clean_array(&Value::Object(m)) else {
                    if !said {
                        said = true;
                        doc.note(&curve_note());
                    }
                    continue;
                };
                doc.update_in(xid, with_array(&x, Some(&c)), map)?;
                todo_set(todo, xid, map);
            }
        }
    }
    Ok(())
}

/// The edit hook: a reference whose numbers changed gets its block built again; an array that was erased (or
/// exploded) takes its unnamed blocks with it when nothing else uses them. All inside the change that caused it, so
/// undo brings everything back (`arrayHook`).
pub fn array_hook(doc: &mut Doc, ops: &[EntOp]) -> Result<(), DocError> {
    let mut todo: Vec<(u64, SpaceId)> = Vec::new();
    let mut gone: Vec<Entity> = Vec::new();
    let mut dropped: BTreeSet<String> = BTreeSet::new();
    let mut fresh: Vec<(u64, SpaceId)> = Vec::new();
    link_pass(doc, ops, &mut todo)?;
    for op in ops {
        let rb = op.before.as_ref().map(raw_of).unwrap_or_default();
        let ra = op.after.as_ref().map(raw_of).unwrap_or_default();
        if !ra.is_empty()
            && let Some(before) = &op.before
            && rb != ra
        {
            todo_set(&mut todo, op.id, op.space);
            if let Some(a) = array_of(before) {
                for (_, n) in &a.rep {
                    dropped.insert(n.clone());
                }
            }
        }
        if !rb.is_empty()
            && op.after.is_none()
            && let Some(b) = &op.before
        {
            gone.push(b.clone());
        }
        if !ra.is_empty() && op.before.is_none() {
            fresh.push((op.id, op.space));
        }
    }
    // an array that just arrived (a paste, a copy from another drawing): its numbers may name blocks by the names
    // they had there
    for (id, map) in fresh {
        if todo.iter().any(|(i, _)| *i == id) {
            continue;
        }
        if let Some(e) = doc.get_in(map, id).cloned()
            && block_of(&e).is_some_and(|b| doc.blocks.contains_key(b))
        {
            let _ = heal_array(doc, &e, map)?;
        }
    }
    for (id, map) in todo {
        if let Some(e) = doc.get_in(map, id).cloned()
            && array_of(&e).is_some()
        {
            let _ = sync_array(doc, &e, map, Some(&dropped))?;
        }
    }
    // a replacement no item shows any more
    for n in &dropped {
        if is_anon_name(n) && doc.blocks.contains_key(n) && doc.block_uses(n) == 0 {
            doc.remove_block(n)?;
        }
    }
    for e in &gone {
        let Some(b) = block_of(e) else { continue };
        if !is_anon_name(b) || !doc.blocks.contains_key(b) || doc.block_uses(b) > 0 {
            continue;
        }
        let inner: BTreeSet<String> = doc
            .blocks
            .get(b)
            .map(|blk| blk.entities.iter().filter(|x| x.typ() == "insert").filter_map(|x| block_of(x).map(str::to_string)).collect())
            .unwrap_or_default();
        doc.remove_block(b)?;
        for n in inner {
            if is_anon_name(&n) && doc.blocks.contains_key(&n) && doc.block_uses(&n) == 0 {
                doc.remove_block(&n)?;
            }
        }
    }
    Ok(())
}

/// Turn the pass on (`Doc.editHooks.add(arrayHook)` when arrays-cmd.js loads): after this, `Doc::change` runs
/// [`array_hook`] with the change's operations inside the same step. The engine installs it once.
pub fn install() {
    cc_cad::doc::install_op_hook(array_hook);
}

fn cols_of(a: &ArrayData) -> f64 {
    match &a.kind {
        Kind::Rect { cols, .. } => *cols,
        _ => 1.0,
    }
}

fn rows_of_rect(a: &ArrayData) -> f64 {
    match &a.kind {
        Kind::Rect { rows, .. } => *rows,
        _ => 1.0,
    }
}

// ---------------------------------------------------------------------------
// tests: the frozen reference under Node v26.15.1

#[cfg(test)]
mod tests {
    use super::*;
    use cc_cad::doc::Doc;

    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/arrays_oracle.json")).expect("the arrays oracle fixture is JSON")
    }

    /// Deep equality where numbers compare as `f64` (the JS writes `5`, serde writes `5.0`; `null` matches null).
    fn same(got: &Value, want: &Value) -> bool {
        match (got, want) {
            (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
            (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| same(x, y)),
            (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w))),
            _ => got == want,
        }
    }

    fn clean_fixture(data: &Value) -> ArrayData {
        clean_array(data).expect("the fixture's data is clean")
    }

    fn ent(v: &Value) -> Entity {
        Entity::from_value(v)
    }

    fn bounds_json(b: Option<Bounds>) -> Value {
        match b {
            Some(b) => serde_json::json!({ "minX": num(b.min_x), "minY": num(b.min_y), "maxX": num(b.max_x), "maxY": num(b.max_y) }),
            None => Value::Null,
        }
    }

    fn mat_json(m: &M) -> Value {
        Value::Array(m.iter().map(|x| num(*x)).collect())
    }

    fn blocks_from(v: &Value) -> Blocks {
        let mut b = Blocks::new();
        if let Some(list) = v.as_array() {
            for blk in list {
                let block = Block::from_value(blk);
                b.insert(block.name.clone(), block);
            }
        }
        b
    }

    #[test]
    fn clean_array_matches_the_oracle() {
        let o = oracle();
        let cases = o.get("clean").and_then(Value::as_array).expect("clean cases");
        let mut refused = 0usize;
        for c in cases {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let input = c.get("input").expect("input");
            let want = c.get("result").expect("result");
            let got = clean_array(input).map_or(Value::Null, |d| d.to_value());
            assert!(same(&got, want), "{label}:\n got {got}\nwant {want}");
            if got.is_null() {
                refused += 1;
            }
        }
        assert!(cases.len() >= 70, "the oracle has {} clean cases", cases.len());
        assert!(refused >= 10, "the oracle refuses {refused} inputs");
    }

    #[test]
    fn array_of_matches_the_oracle() {
        let o = oracle();
        for c in o.get("arrayOf").and_then(Value::as_array).expect("arrayOf cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let e = ent(c.get("entity").expect("entity"));
            let want = c.get("result").expect("result");
            let got = array_of(&e).map_or(Value::Null, |d| d.to_value());
            assert!(same(&got, want), "{label}:\n got {got}\nwant {want}");
            assert_eq!(is_array(&e), !want.is_null(), "{label}: isArray");
        }
    }

    #[test]
    fn with_array_matches_the_oracle() {
        let o = oracle();
        for c in o.get("withArray").and_then(Value::as_array).expect("withArray cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let e = ent(c.get("entity").expect("entity"));
            let data = match c.get("data") {
                Some(d) if !d.is_null() => Some(clean_fixture(d)),
                _ => None,
            };
            let got = with_array(&e, data.as_ref()).to_value();
            let want = c.get("result").expect("result");
            assert!(same(&got, want), "{label}:\n got {got}\nwant {want}");
            if let Some(chunks) = c.get("chunks").and_then(Value::as_array) {
                let rows = got.get("xd").and_then(|x| x.get(ARRAY_APP)).and_then(Value::as_array).expect("rows");
                let got_chunks: Vec<&str> =
                    rows.iter().filter_map(|r| r.as_array().and_then(|r| r.get(1)).and_then(Value::as_str)).collect();
                let want_chunks: Vec<&str> = chunks.iter().filter_map(Value::as_str).collect();
                assert_eq!(got_chunks, want_chunks, "{label}: chunks");
            }
        }
    }

    #[test]
    fn path_sampler_matches_the_oracle() {
        let o = oracle();
        let mut live = 0usize;
        for c in o.get("pathSampler").and_then(Value::as_array).expect("pathSampler cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let path = c.get("path").and_then(Value::as_object).expect("path");
            let rev = c.get("rev").and_then(Value::as_bool).unwrap_or(false);
            let want = c.get("result").expect("result");
            let got = path_sampler(path, rev);
            if want.is_null() {
                assert!(got.is_none(), "{label}: expected no sampler");
                continue;
            }
            live += 1;
            let s = got.unwrap_or_else(|| panic!("{label}: expected a sampler"));
            assert_eq!(num(s.length), *want.get("length").expect("length"), "{label}: length");
            assert_eq!(Value::Bool(s.closed), *want.get("closed").expect("closed"), "{label}: closed");
            for at in want.get("at").and_then(Value::as_array).expect("at") {
                let dist = at.get("s").and_then(Value::as_f64).expect("s");
                let p = s.at(dist);
                let got = serde_json::json!({ "s": num(dist), "x": num(p.x), "y": num(p.y), "ang": num(p.ang) });
                assert!(same(&got, at), "{label} at {dist}:\n got {got}\nwant {at}");
            }
        }
        assert!(live >= 12, "the oracle walks {live} curves");
    }

    #[test]
    fn item_count_and_matrices_match_the_oracle() {
        let o = oracle();
        for c in o.get("itemCount").and_then(Value::as_array).expect("itemCount cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let a = clean_fixture(c.get("data").expect("data"));
            let want = c.get("result").and_then(Value::as_f64).expect("result");
            assert_eq!(item_count(&a), want, "{label}: itemCount");
        }
        for c in o.get("itemMatrices").and_then(Value::as_array).expect("itemMatrices cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let a = clean_fixture(c.get("data").expect("data"));
            let got = Value::Array(item_matrices(&a).iter().map(mat_json).collect());
            let want = c.get("result").expect("result");
            assert!(same(&got, want), "{label}: itemMatrices\n got {got}\nwant {want}");
        }
    }

    #[test]
    fn anon_name_bounds_ref_matrix_and_tokens_match_the_oracle() {
        let o = oracle();
        for c in o.get("anonName").and_then(Value::as_array).expect("anonName cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let mut doc = Doc::new();
            let names: Vec<String> =
                c.get("names").and_then(Value::as_array).expect("names").iter().filter_map(|n| n.as_str().map(str::to_string)).collect();
            doc.change("t", |d| {
                for n in &names {
                    d.define_block(&Block::new(n, P2::new(0.0, 0.0), Vec::new()))?;
                }
                Ok(())
            })
            .expect("blocks");
            assert_eq!(anon_name(&doc), c.get("result").and_then(Value::as_str).expect("result"), "{label}");
        }
        for c in o.get("boundsOf").and_then(Value::as_array).expect("boundsOf cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let ents: Vec<Entity> = c.get("entities").and_then(Value::as_array).expect("entities").iter().map(ent).collect();
            let blocks = blocks_from(c.get("blocks").expect("blocks"));
            let got = bounds_json(bounds_of(&ents, Some(&blocks)));
            assert!(same(&got, c.get("result").expect("result")), "{label}: bounds\n got {got}\nwant {}", c.get("result").expect("result"));
        }
        for c in o.get("refMatrix").and_then(Value::as_array).expect("refMatrix cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let e = ent(c.get("entity").expect("entity"));
            let a = clean_fixture(c.get("data").expect("data"));
            let got = mat_json(&ref_matrix(&e, &a));
            assert!(
                same(&got, c.get("result").expect("result")),
                "{label}: refMatrix\n got {got}\nwant {}",
                c.get("result").expect("result")
            );
        }
        for c in o.get("linkToken").and_then(Value::as_array).expect("linkToken cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let e = ent(c.get("entity").expect("entity"));
            let want = c.get("result").expect("result");
            let got = link_token(&e).map_or(Value::Null, Value::String);
            assert!(same(&got, want), "{label}: linkToken got {got} want {want}");
        }
        for c in o.get("withLinkToken").and_then(Value::as_array).expect("withLinkToken cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let e = ent(c.get("entity").expect("entity"));
            let tok = c.get("token").and_then(Value::as_str).expect("token");
            let got = with_link_token(&e, tok).to_value();
            let want = c.get("result").expect("result");
            assert!(same(&got, want), "{label}: withLinkToken\n got {got}\nwant {want}");
        }
        for c in o.get("pathShape").and_then(Value::as_array).expect("pathShape cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let e = ent(c.get("entity").expect("entity"));
            let got = Value::Object(path_shape(&e));
            let want = c.get("result").expect("result");
            assert!(same(&got, want), "{label}: pathShape\n got {got}\nwant {want}");
        }
    }

    /// Rebuild a drawing from a fixture snapshot: blocks first, then the model objects (in order; ids start at 1).
    fn doc_from(setup: &Value) -> Doc {
        let mut doc = Doc::new();
        doc.change("setup", |d| {
            for blk in setup.get("blocks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
                d.define_block(&Block::from_value(blk))?;
            }
            for e in setup.get("entities").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
                d.add(ent(e))?;
            }
            Ok(())
        })
        .expect("the setup builds");
        doc
    }

    fn doc_snapshot(doc: &Doc) -> Value {
        let entities = Value::Array(doc.entities().map(|e| e.to_value()).collect());
        let blocks: Vec<Value> = doc.blocks.values().map(Block::to_value).collect();
        serde_json::json!({ "entities": entities, "blocks": blocks })
    }

    /// The snapshot of a drawing restored from a fixture setup: the setup replay gives the model objects ids from
    /// 1, where the reference kept the ids its own steps gave them, so the ids are left out here.
    fn lean_snapshot(doc: &Doc) -> Value {
        let mut snap = doc_snapshot(doc);
        if let Some(ents) = snap.get_mut("entities").and_then(Value::as_array_mut) {
            for e in ents {
                if let Some(o) = e.as_object_mut() {
                    o.remove("id");
                    o.remove("key");
                }
            }
        }
        snap
    }

    #[test]
    fn make_array_matches_the_oracle() {
        let o = oracle();
        let cases = o.get("makeArray").and_then(Value::as_array).expect("makeArray cases");
        let mut made = 0usize;
        for c in cases {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let preset = c.get("preset").and_then(Value::as_array).cloned().unwrap_or_default();
            let ents_v = c.get("entities").and_then(Value::as_array).expect("entities").clone();
            let a = c.get("a").expect("a");
            let mut doc = Doc::new();
            let mut ids: Vec<u64> = Vec::new();
            doc.change("setup", |d| {
                for blk in &preset {
                    d.define_block(&Block::from_value(blk))?;
                }
                for e in &ents_v {
                    let added = d.add(ent(e))?;
                    if let Some(id) = added.id {
                        ids.push(id);
                    }
                }
                Ok(())
            })
            .expect("setup");
            let mut result: Option<Entity> = None;
            doc.change("ARRAY", |d| {
                let src: Vec<Entity> = ids.iter().filter_map(|id| d.get(*id).cloned()).collect();
                let map = d.space;
                result = make_array(d, &src, a, map)?;
                Ok(())
            })
            .expect("makeArray");
            let want = c.get("result").expect("result");
            let got = result.as_ref().map_or(Value::Null, |e| e.to_value());
            assert!(same(&got, want), "{label}: result\n got {got}\nwant {want}");
            let after = doc_snapshot(&doc);
            let want_after = c.get("after").expect("after");
            assert!(
                same(after.get("entities").expect("entities"), want_after.get("entities").expect("entities")),
                "{label}: entities after\n got {}\nwant {}",
                after.get("entities").expect("entities"),
                want_after.get("entities").expect("entities")
            );
            assert!(
                same(after.get("blocks").expect("blocks"), want_after.get("blocks").expect("blocks")),
                "{label}: blocks after\n got {}\nwant {}",
                after.get("blocks").expect("blocks"),
                want_after.get("blocks").expect("blocks")
            );
            if result.is_some() {
                made += 1;
            }
        }
        assert!(made >= 10, "the oracle makes {made} arrays");
    }

    #[test]
    fn sync_heal_and_explode_match_the_oracle() {
        let o = oracle();
        for c in o.get("syncArray").and_then(Value::as_array).expect("syncArray cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let setup = c.get("setup").expect("setup");
            let op = c.get("op").expect("op");
            let mut doc = doc_from(setup);
            let target = op.get("target").and_then(Value::as_u64).unwrap_or(0) as usize;
            let tid = {
                let mut ids: Vec<u64> = doc.entities().filter_map(|e| e.id).collect();
                ids.sort_unstable();
                ids.get(target).copied().expect("target entity")
            };
            let kind = op.get("kind").and_then(Value::as_str).expect("kind");
            let patch = op.get("patch").and_then(Value::as_object).cloned();
            let exclude: Option<BTreeSet<String>> =
                op.get("exclude").and_then(Value::as_array).map(|xs| xs.iter().filter_map(|x| x.as_str().map(str::to_string)).collect());
            let mut result: Option<Entity> = None;
            doc.change("op", |d| {
                let mut e = d.get(tid).cloned().expect("target");
                if let Some(patch) = &patch {
                    let a = array_of(&e).expect("an array");
                    let mut nums = a.to_obj();
                    for (k, v) in patch {
                        nums.insert(k.clone(), v.clone());
                    }
                    let data = clean_array(&Value::Object(nums)).expect("patched numbers");
                    let upd = with_array(&e, Some(&data));
                    d.update(tid, upd)?;
                    e = d.get(tid).cloned().expect("updated");
                }
                let map = d.space;
                let got = if kind == "heal" { heal_array(d, &e, map)? } else { sync_array(d, &e, map, exclude.as_ref())? };
                result = Some(got);
                Ok(())
            })
            .expect("op");
            let want = c.get("result").expect("result");
            // ids are not part of the fixture's doc-level results (the setup replay numbers them from 1)
            let mut got = result.expect("result").to_value();
            if let Some(o) = got.as_object_mut() {
                o.remove("id");
            }
            assert!(same(&got, want), "{label}: result\n got {got}\nwant {want}");
            let after = lean_snapshot(&doc);
            let want_after = c.get("after").expect("after");
            assert!(
                same(after.get("entities").expect("entities"), want_after.get("entities").expect("entities")),
                "{label}: entities after\n got {}\nwant {}",
                after.get("entities").expect("entities"),
                want_after.get("entities").expect("entities")
            );
            assert!(
                same(after.get("blocks").expect("blocks"), want_after.get("blocks").expect("blocks")),
                "{label}: blocks after\n got {}\nwant {}",
                after.get("blocks").expect("blocks"),
                want_after.get("blocks").expect("blocks")
            );
        }
        for c in o.get("explodeArray").and_then(Value::as_array).expect("explodeArray cases") {
            let label = c.get("label").and_then(Value::as_str).expect("label");
            let setup = c.get("setup").expect("setup");
            let target = c.get("target").and_then(Value::as_u64).unwrap_or(0) as usize;
            let doc = doc_from(setup);
            let mut ids: Vec<u64> = doc.entities().filter_map(|e| e.id).collect();
            ids.sort_unstable();
            let e = doc.get(ids[target]).expect("target");
            let got = match explode_array(&doc, e) {
                Some(list) => Value::Array(list.iter().map(Entity::to_value).collect()),
                None => Value::Null,
            };
            let want = c.get("result").expect("result");
            assert!(same(&got, want), "{label}: explode\n got {got}\nwant {want}");
        }
    }
    #[test]
    fn hostile_inputs_do_not_panic() {
        // an insert the entity reader did not parse (kept as extra keys) still carries its numbers
        let e = ent(&serde_json::json!({
            "type": "insert", "block": "*U2",
            "xd": { "CADCRAFT_ARRAY": [[1000, "{\"v\":1,\"kind\":\"rect\",\"src\":\"*U1\",\"bx\":0,\"by\":0,\"cols\":1,\"rows\":1,\"dx\":1,\"dy\":1,\"ang\":0}"]] }
        }));
        assert_eq!(array_of(&e).map(|d| d.kind_str()), Some("rect"));
        // a number beyond a double's range: serde_json refuses the text, so no array is read
        let big = ent(&serde_json::json!({
            "type": "insert", "block": "*U2",
            "xd": { "CADCRAFT_ARRAY": [[1000, "{\"v\":1,\"kind\":\"rect\",\"src\":\"S\",\"bx\":1e999,\"by\":0,\"cols\":1,\"rows\":1,\"dx\":1,\"dy\":1,\"ang\":0}"]] }
        }));
        assert!(array_of(&big).is_none());
        // malformed extended data of every shape
        for xd in [
            serde_json::json!({ "CADCRAFT_ARRAY": "text" }),
            serde_json::json!({ "CADCRAFT_ARRAY": [null, 5, "x", [], [1000]] }),
            serde_json::json!([["CADCRAFT_ARRAY", [[1000, "{}"]]]]),
            serde_json::json!(null),
        ] {
            let bad = ent(&serde_json::json!({ "type": "insert", "block": "B", "xd": xd }));
            let _ = array_of(&bad);
            let _ = with_array(&bad, None);
            let _ = with_array(
                &bad,
                Some(&ArrayData {
                    src: "S".into(),
                    bx: 0.0,
                    by: 0.0,
                    kind: Kind::Rect { cols: 1.0, rows: 1.0, dx: 1.0, dy: 1.0, ang: 0.0 },
                    rows: None,
                    dr: 0.0,
                    link: None,
                    a0: None,
                    rep: Vec::new(),
                }),
            );
            let _ = link_token(&bad);
            let _ = path_shape(&bad);
        }
        // a closed curve with no usable points, a lone point, a curve of a type the port has no geometry for
        let line = serde_json::json!({ "type": "line", "x1": 0, "y1": 0, "x2": 0, "y2": 0 });
        let poly1 = serde_json::json!({ "type": "poly", "closed": true, "pts": [{ "x": 0, "y": 0, "b": 0 }] });
        let spline =
            serde_json::json!({ "type": "spline", "closed": false, "fit": [{ "x": 0, "y": 0 }, { "x": 5, "y": 5 }, { "x": 10, "y": 0 }] });
        assert!(path_sampler(line.as_object().expect("obj"), false).is_none());
        assert!(path_sampler(poly1.as_object().expect("obj"), false).is_none());
        assert!(path_sampler(spline.as_object().expect("obj"), false).is_none());
        // clean_array refuses a spline path because the sampler cannot walk it (see the module note)
        assert!(PATH_TYPES.contains(&"spline"));
        let spline_data = serde_json::json!({ "kind": "path", "path": spline, "items": 3, "method": "divide" });
        assert!(clean_array(&spline_data).is_none());
        // clean_array on junk
        for junk in [
            serde_json::json!(null),
            serde_json::json!([]),
            serde_json::json!(5),
            serde_json::json!("x"),
            serde_json::json!({ "kind": "rect", "cols": -1, "rows": 1, "dx": 1, "dy": 1 }),
            serde_json::json!({ "kind": "polar", "items": 2, "cx": 0, "cy": 0, "fill": 1, "rows": 2, "dr": -1, "bx": 0, "by": 0 }),
        ] {
            let _ = clean_array(&junk);
        }
        // a reference with no block name, and one whose block is missing, do not panic
        let mut doc = Doc::new();
        let no_block = ent(
            &serde_json::json!({ "type": "insert", "block": "GONE", "x": 0, "y": 0, "sx": 1, "sy": 1, "rot": 0, "xd": { "CADCRAFT_ARRAY": [[1000, "{\"v\":1,\"kind\":\"rect\",\"src\":\"*U1\",\"bx\":0,\"by\":0,\"cols\":1,\"rows\":1,\"dx\":1,\"dy\":1,\"ang\":0}"]] } }),
        );
        let sp = doc.space;
        assert_eq!(heal_array(&mut doc, &no_block, sp), Ok(no_block.clone()));
        assert!(explode_array(&doc, &no_block).is_none());
    }

    #[test]
    fn a_chunk_cut_inside_a_surrogate_pair_keeps_the_pair_together() {
        let prefix = "{\"v\":1,\"kind\":\"rect\",\"src\":\"".len();
        let pad = 199usize.saturating_sub(prefix);
        let data = ArrayData {
            src: format!("{}😀{}", "a".repeat(pad), "b".repeat(10)),
            bx: 0.0,
            by: 0.0,
            kind: Kind::Rect { cols: 1.0, rows: 1.0, dx: 1.0, dy: 1.0, ang: 0.0 },
            rows: None,
            dr: 0.0,
            link: None,
            a0: None,
            rep: Vec::new(),
        };
        let text = js_stringify(&data.to_value());
        // the emoji straddles the 200-unit boundary: the JS cut would leave half of it at either side
        let units = |s: &str| s.encode_utf16().count();
        assert!(text.contains('😀'));
        let e = ent(&serde_json::json!({ "type": "insert", "layer": "0", "block": "*U2", "x": 0, "y": 0 }));
        let w = with_array(&e, Some(&data));
        let rows = w.extra.get("xd").and_then(|x| x.get(ARRAY_APP)).and_then(Value::as_array).expect("rows");
        let chunks: Vec<String> =
            rows.iter().filter_map(|r| r.as_array().and_then(|r| r.get(1)).and_then(Value::as_str).map(str::to_string)).collect();
        assert!(chunks.len() >= 2, "the numbers span several chunks");
        for c in &chunks {
            assert!(units(c) <= CHUNK, "a chunk overshoots the 200 units only never (got {})", units(c));
        }
        assert_eq!(units(&chunks[0]), 199, "the pair moved whole to the next chunk");
        assert_eq!(chunks.concat(), text, "the joined text is the whole numbers");
        assert_eq!(array_of(&w), Some(data), "the array reads back from the chunks");
    }

    #[test]
    fn link_tokens_are_shaped_and_never_repeat_in_a_run() {
        let a = new_link_token();
        let b = new_link_token();
        assert_ne!(a, b);
        assert_eq!(a.len(), 12);
        assert!(a.starts_with('k'));
        assert!(a.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()));
        assert!(b.starts_with('k') && b.len() == 12);
    }

    #[test]
    fn anon_names_skip_what_the_drawing_uses() {
        let mut doc = Doc::new();
        doc.change("t", |d| {
            for n in ["*U1", "*U2", "*u3", "*U999999999999"] {
                d.define_block(&Block::new(n, P2::new(0.0, 0.0), Vec::new()))?;
            }
            Ok(())
        })
        .expect("blocks");
        assert_eq!(anon_name(&doc), "*U1000000000000");
        let mut huge = Doc::new();
        huge.change("t", |d| d.define_block(&Block::new(&format!("*U{}", "9".repeat(400)), P2::new(0.0, 0.0), Vec::new()))).expect("block");
        assert_eq!(anon_name(&huge), "*UInfinity");
    }
}
