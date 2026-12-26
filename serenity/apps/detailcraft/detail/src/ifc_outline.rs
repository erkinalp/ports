//! ifc-outline.js — the 2D curves of an IFC profile as loops [[x, y, bulge?]] in the file's units (FX.852). No DOM.
//!
//! `curveReader({ line, ref, val, clsName, angle })` → `(curveId)` → `{ loop }` | `{ circle: { c: [x, y], r } }` |
//! null. Reads `IfcPolyline`, `IfcIndexedPolyCurve` (line and three-point arc segments), `IfcCircle`, and
//! `IfcCompositeCurve` made of polylines, indexed curves and trimmed lines or circles. `angle` is what one plane angle
//! unit of the file is in radians. An arc of more than half a turn comes back as two. Anything else gives null (the
//! importer says why).
//!
//! The source is abstracted (`OutlineSource`) with the `line` / `ref` / `val` / `clsName` surface `ifc-import.js`
//! hands the reader: a line's class name and its attributes as the ifc API sees them (handles, typed values, lists,
//! numbers, strings, booleans, null). The 0.16.0 `ifc-import.js` builds the reader over its `line`, `ref`, `val`,
//! `clsName` and plane-angle unit; `cc-io-detail`'s `ifc_import` does not adapt `cc_io_ifc::IfcFile` to this surface
//! yet (its profile reader still only recognises a rectangular `IfcPolyline`/`IfcIndexedPolyCurve`).
//!
//! Expected values in the tests are a Node run of the reference (`tests/data/ifc_outline_oracle.json`; ifc-outline.js
//! and plate.js at detailcraft-v0.16.0) over the fixture entities stored in that file: a fake `line` / `ref` / `val` /
//! `clsName` built exactly like `ifc-import.js`'s helpers (references are `{ type: 5, value: id }`, typed values
//! `{ type: 4, name, value }`).

use crate::js::{atan, atan2, cos, hypot, max, num_to_string, sin, str_to_number};
use crate::plate_shape::bulge_through;
use serde_json::{Value, json};
use std::f64::consts::PI;

/// What went wrong where the JS throws (a TypeError on a missing circle position, an uniterable list).
pub type R<T> = Result<T, String>;

/// An attribute or list member as the ifc API exposes it to `ifc-outline.js`.
#[derive(Clone, Debug, PartialEq)]
pub enum OValue {
    /// `undefined` (an attribute the line does not have)
    Undef,
    /// `null`
    Null,
    /// `{ type: 0, value: null, derived: true }`
    Derived,
    Num(f64),
    Bool(bool),
    Str(String),
    /// `{ type: 5, value: id }`
    Handle(f64),
    /// `{ type: 4, name, value }` (an `IfcArcIndex`, an `IfcBoolean`, a measure)
    Typed {
        name: String,
        value: Box<OValue>,
    },
    List(Vec<OValue>),
    /// any other object (no `value` member the reader reads)
    Obj,
}

fn truthy_num(n: f64) -> bool {
    n != 0.0 && !n.is_nan()
}

/// `String(x)` of one array element inside `Array.prototype.toString` (null and undefined empty, objects
/// `[object Object]`, nested arrays joined with commas).
fn element_string(v: &OValue) -> String {
    match v {
        OValue::Undef | OValue::Null => String::new(),
        OValue::Bool(b) => b.to_string(),
        OValue::Num(n) => num_to_string(*n),
        OValue::Str(s) => s.clone(),
        OValue::List(l) => l.iter().map(element_string).collect::<Vec<_>>().join(","),
        OValue::Handle(_) | OValue::Typed { .. } | OValue::Obj | OValue::Derived => "[object Object]".into(),
    }
}

impl OValue {
    /// JS truthiness (objects and arrays always true).
    pub fn truthy(&self) -> bool {
        match self {
            OValue::Undef | OValue::Null => false,
            OValue::Bool(b) => *b,
            OValue::Num(n) => truthy_num(*n),
            OValue::Str(s) => !s.is_empty(),
            OValue::Derived | OValue::Handle(_) | OValue::Typed { .. } | OValue::List(_) | OValue::Obj => true,
        }
    }
    /// `val(x)` for a number: `Number(x)` after the API's `{ value }` unwrap.
    pub fn number(&self) -> f64 {
        match self {
            OValue::Undef => f64::NAN,
            OValue::Null => 0.0,
            OValue::Derived => 0.0,
            OValue::Num(n) => *n,
            OValue::Bool(b) => f64::from(u8::from(*b)),
            OValue::Str(s) => str_to_number(s),
            OValue::Handle(n) => *n,
            OValue::Typed { value, .. } => value.number(),
            OValue::List(l) => str_to_number(&l.iter().map(element_string).collect::<Vec<_>>().join(",")),
            OValue::Obj => f64::NAN,
        }
    }
    /// `ref(x)`: a handle's id, or a plain number; anything else null.
    pub fn as_ref(&self) -> Option<f64> {
        match self {
            OValue::Handle(n) | OValue::Num(n) => Some(*n),
            _ => None,
        }
    }
}

/// `val(s) === false || val(s) === 'F'` (with `s === false` as the identity case).
fn sense_false(v: &OValue) -> bool {
    match v {
        OValue::Bool(false) => true,
        OValue::Str(s) => s == "F",
        // val(typed) is its value; val(derived) is null
        OValue::Typed { value, .. } => sense_false(value),
        _ => false,
    }
}

/// The lines the reader asks of the IFC file: `clsName(line(id))` and `line(id)?.attr`.
pub trait OutlineSource {
    /// `clsName(line(id))`; None when `line(id)` is null / undefined.
    fn line_class(&self, id: f64) -> R<Option<String>>;
    /// `line(id)?.<name>`; None when the line or the attribute is undefined.
    fn attr(&self, id: f64, name: &str) -> R<Option<OValue>>;
}

/// One point of a loop: `[x, y]` or `[x, y, bulge]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopPoint {
    pub x: f64,
    pub y: f64,
    /// the edge that leaves this point (tan of the included angle / 4); None when the JS array has two elements
    pub bulge: Option<f64>,
}
impl LoopPoint {
    fn xy(x: f64, y: f64) -> Self {
        LoopPoint { x, y, bulge: None }
    }
    /// the point as the reference writes it: two numbers, or three with the bulge when the array has one
    pub fn to_json(&self) -> Value {
        match self.bulge {
            Some(b) => json!([self.x, self.y, b]),
            None => json!([self.x, self.y]),
        }
    }
}

/// What `curveReader` returns for one curve id.
#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    /// `{ loop: [[x, y, bulge?], …] }`
    Loop(Vec<LoopPoint>),
    /// `{ circle: { c: [x, y], r } }`
    Circle { c: [f64; 2], r: f64 },
}
impl Curve {
    /// the reference's JSON shape
    pub fn to_json(&self) -> Value {
        match self {
            Curve::Loop(pts) => {
                let out: Vec<Value> = pts.iter().map(LoopPoint::to_json).collect();
                json!({ "loop": out })
            }
            Curve::Circle { c, r } => json!({ "circle": { "c": [c[0], c[1]], "r": r } }),
        }
    }
}

/// `curveReader({ line, ref, val, clsName, angle })`.
#[derive(Clone, Copy)]
pub struct CurveReader<'a> {
    src: &'a dyn OutlineSource,
    angle: f64,
}
impl<'a> CurveReader<'a> {
    /// `curveReader` with the default angle (1 radian per plane angle unit).
    pub fn new(src: &'a dyn OutlineSource) -> Self {
        CurveReader { src, angle: 1.0 }
    }
    /// `curveReader({ …, angle })`.
    pub fn with_angle(src: &'a dyn OutlineSource, angle: f64) -> Self {
        CurveReader { src, angle }
    }

    fn point(&self, id: Option<f64>) -> R<[f64; 2]> {
        let coords: Vec<f64> = match id {
            None => Vec::new(),
            Some(i) => match self.src.attr(i, "Coordinates")? {
                // `line(id)?.Coordinates || []`: a falsy attribute (null, false, 0, '') is an empty list
                None => Vec::new(),
                Some(v) if !v.truthy() => Vec::new(),
                Some(OValue::List(l)) => l.iter().map(OValue::number).collect(),
                Some(_) => return Err("TypeError: (line(id)?.Coordinates || []).map is not a function".into()),
            },
        };
        let g = |k: usize| -> f64 {
            let v = coords.get(k).copied().unwrap_or(f64::NAN);
            if truthy_num(v) { v } else { 0.0 }
        };
        Ok([g(0), g(1)])
    }

    fn index_value(v: &OValue, k: usize) -> R<OValue> {
        match v {
            OValue::List(l) => Ok(l.get(k).cloned().unwrap_or(OValue::Undef)),
            OValue::Null => Err(format!("TypeError: Cannot read properties of null (reading '{k}')")),
            OValue::Undef => Err(format!("TypeError: Cannot read properties of undefined (reading '{k}')")),
            OValue::Str(s) => Ok(s.chars().nth(k).map_or(OValue::Undef, |c| OValue::Str(c.to_string()))),
            _ => Ok(OValue::Undef),
        }
    }

    /// `for (const x of list || [])` with the trim list's two readings: a handle is a point, anything else non-null
    /// a parameter.
    fn trim_pick(&self, list: Option<OValue>) -> R<(Option<[f64; 2]>, Option<f64>)> {
        let items = iterable(list, "list")?;
        let mut pt: Option<[f64; 2]> = None;
        let mut par: Option<f64> = None;
        for x in &items {
            if let OValue::Handle(id) = x {
                pt = Some(self.point(Some(*id))?);
            } else if !matches!(x, OValue::Null | OValue::Undef) {
                par = Some(x.number());
            }
        }
        Ok((pt, par))
    }

    fn trimmed(&self, id: f64) -> R<Option<Vec<LoopPoint>>> {
        let basis_id = self.src.attr(id, "BasisCurve")?.and_then(|v| v.as_ref());
        let Some(basis_id) = basis_id else { return Ok(None) };
        let Some(basis_cls) = self.src.line_class(basis_id)? else { return Ok(None) };
        let trim1_attr = self.src.attr(id, "Trim1")?;
        let trim2_attr = self.src.attr(id, "Trim2")?;
        let (t1_pt, t1_par) = self.trim_pick(trim1_attr)?;
        let (t2_pt, t2_par) = self.trim_pick(trim2_attr)?;
        let agree = !self.src.attr(id, "SenseAgreement")?.as_ref().is_some_and(sense_false);
        if basis_cls == "IfcLine" {
            let (Some(p1), Some(p2)) = (t1_pt, t2_pt) else { return Ok(None) };
            return Ok(Some(vec![LoopPoint::xy(p1[0], p1[1]), LoopPoint::xy(p2[0], p2[1])]));
        }
        if basis_cls != "IfcCircle" {
            return Ok(None);
        }
        let place_id = self.src.attr(basis_id, "Position")?.and_then(|v| v.as_ref());
        let Some(place_id) = place_id else {
            return Err("TypeError: Cannot read properties of undefined (reading 'Location')".into());
        };
        if self.src.line_class(place_id)?.is_none() {
            return Err("TypeError: Cannot read properties of undefined (reading 'Location')".into());
        }
        let loc = self.src.attr(place_id, "Location")?;
        let c = self.point(loc.and_then(|v| v.as_ref()))?;
        let r = self.src.attr(basis_id, "Radius")?.unwrap_or(OValue::Undef).number();
        let refdir = self.src.attr(place_id, "RefDirection")?;
        let d: Vec<f64> = if refdir.as_ref().is_some_and(OValue::truthy) {
            let rid = refdir.and_then(|v| v.as_ref());
            match rid {
                Some(rid) if self.src.line_class(rid)?.is_some() => match self.src.attr(rid, "DirectionRatios")? {
                    Some(v) if v.truthy() => match v {
                        OValue::List(l) => l.iter().map(OValue::number).collect(),
                        _ => return Err("TypeError: (line(ref(place.RefDirection))?.DirectionRatios || []).map is not a function".into()),
                    },
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            }
        } else {
            vec![1.0, 0.0]
        };
        let d1 = match d.get(1).copied() {
            Some(v) if truthy_num(v) => v,
            _ => 0.0,
        };
        let d0 = d.first().copied().unwrap_or(1.0);
        let a0 = atan2(d1, d0);
        let ang = |pt: Option<[f64; 2]>, par: Option<f64>| -> f64 {
            match par {
                Some(p) => a0 + p * self.angle,
                None => {
                    let q = pt.unwrap_or([0.0, 0.0]);
                    atan2(q[1] - c[1], q[0] - c[0])
                }
            }
        };
        if (t1_par.is_none() && t1_pt.is_none()) || (t2_par.is_none() && t2_pt.is_none()) {
            return Ok(None);
        }
        let from = ang(t1_pt, t1_par);
        let to = ang(t2_pt, t2_par);
        let sign = if agree { 1.0 } else { -1.0 };
        let mut sweep = ((to - from) * sign) % (2.0 * PI);
        if sweep <= 1e-9 {
            sweep += 2.0 * PI;
        }
        sweep *= sign;
        let n = max(1.0, (sweep.abs() / PI - 1e-9).ceil());
        let k = (sweep / n / 4.0).tan();
        let at = |t: f64| -> [f64; 2] { [c[0] + r * cos(t), c[1] + r * sin(t)] };
        let mut out: Vec<LoopPoint> = Vec::new();
        let mut i = 0.0_f64;
        while i < n {
            let q = at(from + sweep * i / n);
            out.push(LoopPoint { x: q[0], y: q[1], bulge: Some(k) });
            i += 1.0;
        }
        let e = at(from + sweep);
        out.push(LoopPoint::xy(e[0], e[1]));
        Ok(Some(out))
    }
}

fn same(a: &LoopPoint, b: &LoopPoint) -> bool {
    let d = hypot(a.x - b.x, a.y - b.y);
    d < 1e-6 * max(1.0, max(a.x.abs(), a.y.abs()))
}

/// `for (const x of v || [])`: an array yields its items, a string its code points; any other truthy value is not
/// iterable (`TypeError: … is not iterable`).
fn iterable(v: Option<OValue>, what: &str) -> R<Vec<OValue>> {
    match v {
        None => Ok(Vec::new()),
        Some(v) if !v.truthy() => Ok(Vec::new()),
        Some(OValue::List(l)) => Ok(l),
        Some(OValue::Str(s)) => Ok(s.chars().map(|c| OValue::Str(c.to_string())).collect()),
        Some(_) => Err(format!("TypeError: {what} is not iterable")),
    }
}

fn pt_index(pts: &[[f64; 2]], i: f64) -> Option<[f64; 2]> {
    let k = i - 1.0;
    if k.is_finite() && k >= 0.0 && k.fract() == 0.0 { pts.get(k as usize).copied() } else { None }
}

fn put(pts: &[[f64; 2]], out: &mut Vec<LoopPoint>, i: f64, b: Option<f64>) -> bool {
    let Some(p) = pt_index(pts, i) else { return false };
    let cand = LoopPoint::xy(p[0], p[1]);
    if let Some(last) = out.last_mut() {
        if same(last, &cand) {
            if let Some(b) = b.filter(|b| truthy_num(*b)) {
                last.bulge = Some(b);
            }
            return true;
        }
    }
    match b.filter(|b| truthy_num(*b)) {
        Some(b) => out.push(LoopPoint { x: p[0], y: p[1], bulge: Some(b) }),
        None => out.push(cand),
    }
    true
}

/// `reverseRun(r)`: the run walked backwards, each edge's bulge negated.
fn reverse_run(r: &[LoopPoint]) -> Vec<LoopPoint> {
    let n = r.len();
    let mut out: Vec<LoopPoint> = Vec::with_capacity(n);
    for i in 0..n {
        let p = match r.get(n.saturating_sub(1).saturating_sub(i)) {
            Some(p) => *p,
            None => continue,
        };
        let k = if i + 1 < n { r.get(n.saturating_sub(2).saturating_sub(i)).and_then(|q| q.bulge).unwrap_or(0.0) } else { 0.0 };
        let bulge = if truthy_num(k) { Some(-k) } else { None };
        out.push(LoopPoint { x: p.x, y: p.y, bulge });
    }
    out
}

impl CurveReader<'_> {
    /// The indexed poly curve's line and arc segments.
    fn indexed_segments(&self, pts: &[[f64; 2]], segs: &[OValue]) -> R<Option<Vec<LoopPoint>>> {
        let mut out: Vec<LoopPoint> = Vec::new();
        for s in segs {
            let ix: Vec<f64> = match s {
                OValue::Handle(n) => {
                    if truthy_num(*n) {
                        return Err("TypeError: (s.value || []).map is not a function".into());
                    }
                    Vec::new()
                }
                OValue::Typed { value, .. } => {
                    let v = &**value;
                    if v.truthy() {
                        match v {
                            OValue::List(l) => l.iter().map(OValue::number).collect(),
                            _ => return Err("TypeError: (s.value || []).map is not a function".into()),
                        }
                    } else {
                        Vec::new()
                    }
                }
                _ => Vec::new(),
            };
            let is_arc = matches!(s, OValue::Typed { name, .. } if name.to_lowercase().contains("arc"));
            if is_arc {
                let a = ix.first().and_then(|i| pt_index(pts, *i));
                let m = ix.get(1).and_then(|i| pt_index(pts, *i));
                let b = ix.get(2).and_then(|i| pt_index(pts, *i));
                let (Some(a), Some(m), Some(b)) = (a, m, b) else { return Ok(None) };
                let k = bulge_through(a, m, b);
                let i0 = ix.first().copied().unwrap_or(f64::NAN);
                if k.abs() <= 1.0 {
                    let i2 = ix.get(2).copied().unwrap_or(f64::NAN);
                    if !put(pts, &mut out, i0, Some(k)) || !put(pts, &mut out, i2, None) {
                        return Ok(None);
                    }
                } else {
                    let i1 = ix.get(1).copied().unwrap_or(f64::NAN);
                    let i2 = ix.get(2).copied().unwrap_or(f64::NAN);
                    let kh = libm::tan(atan(k) / 2.0);
                    if !put(pts, &mut out, i0, Some(kh)) || !put(pts, &mut out, i1, Some(kh)) || !put(pts, &mut out, i2, None) {
                        return Ok(None);
                    }
                }
            } else {
                for i in ix {
                    if !put(pts, &mut out, i, None) {
                        return Ok(None);
                    }
                }
            }
        }
        Ok(Some(out))
    }

    fn indexed(&self, id: f64) -> R<Option<Vec<LoopPoint>>> {
        let list_ref = self.src.attr(id, "Points")?.and_then(|v| v.as_ref());
        let mut pts: Vec<[f64; 2]> = Vec::new();
        if let Some(lid) = list_ref {
            if self.src.line_class(lid)?.is_some() {
                let coord = self.src.attr(lid, "CoordList")?;
                let entries: Vec<OValue> = match coord {
                    // `list?.CoordList || []`: falsy is empty, a truthy non-array has no `.map`
                    None => Vec::new(),
                    Some(v) if !v.truthy() => Vec::new(),
                    Some(OValue::List(l)) => l,
                    Some(_) => return Err("TypeError: (line(ref(cv.Points))?.CoordList || []).map is not a function".into()),
                };
                for p in &entries {
                    let a = Self::index_value(p, 0)?;
                    let b = Self::index_value(p, 1)?;
                    pts.push([a.number(), b.number()]);
                }
            }
        }
        let seg_attr = self.src.attr(id, "Segments")?;
        let segs = match seg_attr {
            // `if (!cv.Segments) return pts;`
            None => return Ok(Some(pts.iter().map(|p| LoopPoint::xy(p[0], p[1])).collect())),
            Some(v) if !v.truthy() => return Ok(Some(pts.iter().map(|p| LoopPoint::xy(p[0], p[1])).collect())),
            Some(v) => iterable(Some(v), "cv.Segments")?,
        };
        self.indexed_segments(&pts, &segs)
    }

    fn composite(&self, id: f64, depth: u32) -> R<Option<Vec<LoopPoint>>> {
        let seg_attr = self.src.attr(id, "Segments")?;
        let segs = iterable(seg_attr, "cv.Segments")?;
        let mut out: Vec<LoopPoint> = Vec::new();
        for s in &segs {
            let Some(sid) = s.as_ref() else { return Ok(None) };
            if self.src.line_class(sid)?.is_none() {
                return Ok(None);
            }
            let parent = self.src.attr(sid, "ParentCurve")?.and_then(|v| v.as_ref());
            let Some(pid) = parent else { return Ok(None) };
            let Some(mut part) = self.run(pid, depth.saturating_add(1))? else { return Ok(None) };
            if part.len() < 2 {
                return Ok(None);
            }
            if self.src.attr(sid, "SameSense")?.as_ref().is_some_and(sense_false) {
                part = reverse_run(&part);
            }
            if !out.is_empty() {
                let first = match part.first().copied() {
                    Some(p) => p,
                    None => return Ok(None),
                };
                let Some(last) = out.last_mut() else { return Ok(None) };
                if !same(last, &first) {
                    return Ok(None);
                }
                if let Some(b) = first.bulge.filter(|b| truthy_num(*b)) {
                    last.bulge = Some(b);
                }
                part.remove(0);
            }
            out.extend(part);
        }
        Ok(Some(out))
    }

    fn run(&self, id: f64, depth: u32) -> R<Option<Vec<LoopPoint>>> {
        let Some(cls) = self.src.line_class(id)? else { return Ok(None) };
        if depth > 4 {
            return Ok(None);
        }
        match cls.as_str() {
            "IfcPolyline" => {
                let list = match self.src.attr(id, "Points")? {
                    None => Vec::new(),
                    Some(v) if !v.truthy() => Vec::new(),
                    Some(OValue::List(l)) => l,
                    Some(_) => return Err("TypeError: (cv.Points || []).map is not a function".into()),
                };
                let mut out: Vec<LoopPoint> = Vec::with_capacity(list.len());
                for p in &list {
                    let pt = self.point(p.as_ref())?;
                    out.push(LoopPoint::xy(pt[0], pt[1]));
                }
                Ok(Some(out))
            }
            "IfcIndexedPolyCurve" => self.indexed(id),
            "IfcTrimmedCurve" => self.trimmed(id),
            "IfcCompositeCurve" => self.composite(id, depth),
            _ => Ok(None),
        }
    }

    /// `curveReader(...)(id)`.
    pub fn read(&self, id: Option<f64>) -> R<Option<Curve>> {
        let Some(id) = id else { return Ok(None) };
        let Some(cls) = self.src.line_class(id)? else { return Ok(None) };
        if cls == "IfcCircle" {
            let pos = self.src.attr(id, "Position")?.and_then(|v| v.as_ref());
            let Some(place_id) = pos else {
                return Err("TypeError: Cannot read properties of undefined (reading 'Location')".into());
            };
            if self.src.line_class(place_id)?.is_none() {
                return Err("TypeError: Cannot read properties of undefined (reading 'Location')".into());
            }
            let loc = self.src.attr(place_id, "Location")?;
            let c = self.point(loc.and_then(|v| v.as_ref()))?;
            let r = self.src.attr(id, "Radius")?.unwrap_or(OValue::Undef).number();
            return Ok(Some(Curve::Circle { c, r }));
        }
        let Some(mut r) = self.run(id, 0)? else { return Ok(None) };
        if r.len() < 2 || r.iter().any(|p| !p.x.is_finite() || !p.y.is_finite() || p.bulge.is_some_and(|b| !b.is_finite())) {
            return Ok(None);
        }
        if let (Some(first), Some(last)) = (r.first(), r.last()) {
            if same(first, last) {
                r.pop();
            }
        }
        Ok(Some(Curve::Loop(r)))
    }
}

/// `curveReader(...)`: the default angle reader.
pub fn curve_reader(src: &dyn OutlineSource) -> CurveReader<'_> {
    CurveReader::new(src)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/data/ifc_outline_oracle.json")).unwrap_or(Value::Null)
    }

    struct Fixture {
        entities: serde_json::Map<String, Value>,
    }
    fn oval(v: &Value) -> OValue {
        match v {
            Value::Null => OValue::Null,
            Value::Bool(b) => OValue::Bool(*b),
            Value::Number(n) => OValue::Num(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => OValue::Str(s.clone()),
            Value::Array(a) => OValue::List(a.iter().map(oval).collect()),
            Value::Object(o) => {
                if let Some(r) = o.get("ref").and_then(Value::as_f64) {
                    OValue::Handle(r)
                } else if let Some(name) = o.get("typed").and_then(Value::as_str) {
                    OValue::Typed { name: name.to_string(), value: Box::new(oval(o.get("value").unwrap_or(&Value::Null))) }
                } else if o.get("derived").and_then(Value::as_bool) == Some(true) {
                    OValue::Derived
                } else {
                    OValue::Obj
                }
            }
        }
    }
    impl OutlineSource for Fixture {
        fn line_class(&self, id: f64) -> R<Option<String>> {
            Ok(self.entities.get(&num_to_string(id)).and_then(|e| e.get("cls")).and_then(Value::as_str).map(str::to_string))
        }
        fn attr(&self, id: f64, name: &str) -> R<Option<OValue>> {
            Ok(self
                .entities
                .get(&num_to_string(id))
                .and_then(|e| e.get("attrs"))
                .and_then(Value::as_object)
                .and_then(|m| m.get(name))
                .map(oval))
        }
    }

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
                assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>(), "{path}: keys");
                for (k, u) in x {
                    close(u, &y[k], &format!("{path}.{k}"));
                }
            }
            _ => assert_eq!(a, b, "{path}"),
        }
    }

    /// Expected values are a Node run of the reference (`tests/data/ifc_outline_oracle.json`; ifc-outline.js +
    /// plate.js at detailcraft-v0.16.0) with a fake ifc-import acc over the entities in the file.
    #[test]
    fn ifc_outline_016_oracle() {
        let o = oracle();
        let entities = o["entities"].as_object().cloned().unwrap_or_default();
        let fx = Fixture { entities };
        let mut n = 0usize;
        for c in o["cases"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            let id = c["id"].as_f64();
            let reader = match c.get("angle").and_then(Value::as_f64) {
                Some(a) => CurveReader::with_angle(&fx, a),
                None => CurveReader::new(&fx),
            };
            let got = reader.read(id);
            if let Some(t) = c.get("throw").and_then(Value::as_str) {
                match got {
                    Err(e) => assert_eq!(e, t, "throw/{name}"),
                    Ok(v) => panic!("throw/{name}: expected {t}, got {v:?}"),
                }
            } else {
                match got {
                    Ok(Some(curve)) => close(&curve.to_json(), &c["out"], name),
                    Ok(None) => assert!(c["out"].is_null(), "case/{name}: expected {}, got null", c["out"]),
                    Err(e) => panic!("case/{name}: unexpected error {e}"),
                }
            }
            n += 1;
        }
        assert_eq!(n, o["cases"].as_array().map_or(0, Vec::len), "every case ran");
        assert!(n >= 80, "the oracle covers the reader's branches ({n} cases)");
    }

    #[test]
    fn js_number_and_handle_semantics() {
        assert_eq!(OValue::Undef.number().is_nan(), true);
        assert_eq!(OValue::Null.number(), 0.0);
        assert_eq!(OValue::Bool(true).number(), 1.0);
        assert_eq!(OValue::Str(" 3.5 ".into()).number(), 3.5);
        assert_eq!(OValue::List(vec![OValue::Num(5.0)]).number(), 5.0);
        assert_eq!(OValue::List(vec![OValue::Num(1.0), OValue::Num(2.0)]).number().is_nan(), true);
        assert_eq!(OValue::List(vec![OValue::Null]).number(), 0.0);
        assert_eq!(OValue::Handle(42.0).as_ref(), Some(42.0));
        assert_eq!(OValue::Num(7.0).as_ref(), Some(7.0));
        assert_eq!(OValue::Typed { name: "IfcArcIndex".into(), value: Box::new(OValue::List(vec![OValue::Num(1.0)])) }.as_ref(), None);
        assert_eq!(json!(3.5), json!(3.5));
    }

    /// `(x || [])` over a falsy attribute is an empty list, not a TypeError; a truthy non-array still throws.
    #[test]
    fn falsy_attribute_lists_are_empty() {
        let mut entities = serde_json::Map::new();
        entities.insert("2".into(), json!({ "cls": "IfcCartesianPoint", "attrs": { "Coordinates": 0 } }));
        entities.insert("3".into(), json!({ "cls": "IfcAxis2Placement2D", "attrs": { "Location": { "ref": 2 } } }));
        entities.insert("4".into(), json!({ "cls": "IfcCircle", "attrs": { "Position": { "ref": 3 }, "Radius": 2 } }));
        entities.insert("5".into(), json!({ "cls": "IfcPolyline", "attrs": { "Points": "" } }));
        let fx = Fixture { entities };
        let reader = CurveReader::new(&fx);
        assert_eq!(reader.read(Some(4.0)), Ok(Some(Curve::Circle { c: [0.0, 0.0], r: 2.0 })));
        assert_eq!(reader.read(Some(5.0)), Ok(None));
        let mut bad = serde_json::Map::new();
        bad.insert("9".into(), json!({ "cls": "IfcPolyline", "attrs": { "Points": true } }));
        let fb = Fixture { entities: bad };
        assert!(matches!(CurveReader::new(&fb).read(Some(9.0)), Err(e) if e.contains("is not a function")));
    }

    /// `for (const x of v || [])`: arrays and strings iterate, other truthy values throw.
    #[test]
    fn iterable_semantics() {
        assert_eq!(iterable(None, "x").unwrap(), Vec::new());
        assert_eq!(iterable(Some(OValue::Bool(false)), "x").unwrap(), Vec::new());
        assert_eq!(iterable(Some(OValue::List(vec![OValue::Num(1.0)])), "x").unwrap(), vec![OValue::Num(1.0)]);
        assert_eq!(iterable(Some(OValue::Str("ab".into())), "x").unwrap(), vec![OValue::Str("a".into()), OValue::Str("b".into())]);
        assert_eq!(iterable(Some(OValue::Num(5.0)), "x").unwrap_err(), "TypeError: x is not iterable");
    }
}
