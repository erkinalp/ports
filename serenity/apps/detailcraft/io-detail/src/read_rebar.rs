//! rc/loose.js `readRebar` — the IFC rebar reader `ifc-import.js` feeds with its acc: every `IfcReinforcingBar`
//! whose body is an `IfcSweptDiskSolid` (or the polygonal variant, directly or through an `IfcMappedItem`) becomes a
//! loose bar — its directrix as points (arc segments become the vertex where the end tangents meet, the bend radius
//! kept), the nominal or swept diameter, the tag, the name and the file length, and its host from `IfcRelAggregates`
//! / `IfcRelNests`; bars that cannot be read are counted by reason. World coordinates in millimetres.

use cc_detail::geom::{V3, add, cross, dot, len, mul, norm, sub};
use cc_detail::js::{num_to_string, round, slice16, str_to_number};
use cc_detail::rc::loose::{arc_vertex, tidy};
use cc_io_ifc::model::{Id, IfcFile, id_key};
use cc_io_ifc::value::Value;
use serde_json::{Map, Value as Json, json};
use std::collections::HashMap;

type R<T> = Result<T, &'static str>;

/// A 4×4 affine as columns X, Y, Z, O (the ifc-import.js `{ X, Y, Z, O }`).
#[derive(Clone, Copy, Debug)]
struct M4 {
    x: V3,
    y: V3,
    z: V3,
    o: V3,
}
fn i4() -> M4 {
    M4 { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], o: [0.0, 0.0, 0.0] }
}
fn or0(v: f64) -> f64 {
    if v == 0.0 || v.is_nan() { 0.0 } else { v }
}
fn apply(m: &M4, p: V3) -> V3 {
    add(add(add(m.o, mul(m.x, p[0])), mul(m.y, p[1])), mul(m.z, or0(p[2])))
}
fn apply_dir(m: &M4, d: V3) -> V3 {
    add(add(mul(m.x, d[0]), mul(m.y, d[1])), mul(m.z, or0(d[2])))
}
fn compose(a: &M4, b: &M4) -> M4 {
    M4 { x: apply_dir(a, b.x), y: apply_dir(a, b.y), z: apply_dir(a, b.z), o: apply(a, b.o) }
}
fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0 + 0.0
}
fn or1(x: f64, d: f64) -> f64 {
    if x == 0.0 || x.is_nan() { d } else { x }
}

/// `Number(val(a))` of an attribute as the JS sees it.
fn num_val(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Num(n)) => *n,
        Some(Value::Null) => 0.0,
        Some(Value::Str(s)) => str_to_number(&s.lossy()),
        Some(Value::Enum(e)) => str_to_number(e),
        Some(Value::Typed(t)) => num_val(Some(&t.1)),
        Some(Value::List(l)) if l.is_empty() => 0.0,
        _ => f64::NAN,
    }
}
fn truthy(v: Option<&Value>) -> bool {
    matches!(v, Some(x) if x.truthy())
}
fn ref_of(v: Option<&Value>) -> Option<Id> {
    v.and_then(Value::as_ref_id)
}
/// `String(val(a) || '')`.
fn s_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::Str(s)) => s.lossy().into_owned(),
        Some(Value::Enum(e)) => e.to_string(),
        Some(Value::Num(n)) => num_to_string(*n),
        Some(Value::Typed(t)) => s_of(Some(&t.1)),
        _ => String::new(),
    }
}
/// `val(a) === false || val(a) === 'F'` for a `SenseAgreement`.
fn sense_false(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Enum(e)) => &**e == "F" || &**e == "false",
        Some(Value::Str(s)) => {
            let l = s.lossy();
            l == "F" || l == "false"
        }
        Some(Value::Typed(t)) => sense_false(Some(&t.1)),
        _ => false,
    }
}

struct CurveOut {
    pts: Vec<V3>,
    rc: f64,
}
struct SolidOut {
    pts: Vec<V3>,
    rc: f64,
    d: f64,
}

struct Reader<'f, 'a> {
    f: &'f IfcFile<'a>,
    to_mm: f64,
    cache: HashMap<u64, M4>,
}

impl<'f, 'a> Reader<'f, 'a> {
    fn a(&self, id: Id, name: &str) -> Option<&'f Value> {
        self.f.attr(id, name).ok().flatten()
    }
    fn ids(&self, up: &str) -> Vec<Id> {
        self.f.of_type(up, false)
    }
    fn line_or_none(&self, id: Option<Id>) -> Option<Id> {
        id.filter(|i| self.f.ty(*i).is_some())
    }
    /// The IFC class name in CamelCase (`clsName`), "IfcEntity" when the schema knows no such name.
    fn cls(&self, id: Id) -> String {
        match self.f.ty(id) {
            Some(t) => self.f.schema.pretty(t).unwrap_or("IfcEntity").to_string(),
            None => "IfcEntity".to_string(),
        }
    }
    fn coords(&self, id: Option<Id>) -> V3 {
        let c: Vec<f64> = match id.and_then(|i| self.a(i, "Coordinates")) {
            Some(Value::List(l)) => l.iter().map(|v| num_val(Some(v))).collect(),
            _ => Vec::new(),
        };
        let g = |i: usize| or0(c.get(i).copied().unwrap_or(f64::NAN));
        [g(0), g(1), g(2)]
    }
    fn dir_of(&self, id: Option<Id>) -> V3 {
        let d: Vec<f64> = match id.and_then(|i| self.a(i, "DirectionRatios")) {
            Some(Value::List(l)) => l.iter().map(|v| num_val(Some(v))).collect(),
            _ => Vec::new(),
        };
        let g = |i: usize| or0(d.get(i).copied().unwrap_or(f64::NAN));
        [g(0), g(1), g(2)]
    }
    /// `P(id, M)`: a point's coordinates applied through M, then in millimetres.
    fn point_mm(&self, id: Option<Id>, m: &M4) -> V3 {
        let c = self.coords(id);
        let p = apply(m, [or0(c[0]), or0(c[1]), or0(c[2])]);
        [p[0] * self.to_mm, p[1] * self.to_mm, p[2] * self.to_mm]
    }
    /// `listPts(id, M)`: the rows of an `IfcCartesianPointList2D/3D`'s `CoordList` in world mm.
    fn list_pts(&self, id: Option<Id>, m: &M4) -> Vec<V3> {
        let Some(id) = id else { return Vec::new() };
        let Some(Value::List(rows)) = self.a(id, "CoordList") else { return Vec::new() };
        rows.iter()
            .map(|row| {
                let c: Vec<f64> = match row {
                    Value::List(q) => q.iter().map(|v| num_val(Some(v))).collect(),
                    _ => Vec::new(),
                };
                let g = |i: usize| or0(c.get(i).copied().unwrap_or(f64::NAN));
                let p = apply(m, [g(0), g(1), g(2)]);
                [p[0] * self.to_mm, p[1] * self.to_mm, p[2] * self.to_mm]
            })
            .collect()
    }
    /// `axis3(id)`: an `IfcAxis2Placement2D/3D` as a frame.
    fn axis3(&self, id: Option<Id>) -> M4 {
        let Some(a) = id.filter(|i| self.f.ty(*i).is_some()) else { return i4() };
        let o = self.coords(ref_of(self.a(a, "Location")));
        if self.cls(a) == "IfcAxis2Placement2D" {
            let x = if truthy(self.a(a, "RefDirection")) { norm(self.dir_of(ref_of(self.a(a, "RefDirection")))) } else { [1.0, 0.0, 0.0] };
            return M4 { x, y: [-x[1], x[0], 0.0], z: [0.0, 0.0, 1.0], o };
        }
        let z = if truthy(self.a(a, "Axis")) { norm(self.dir_of(ref_of(self.a(a, "Axis")))) } else { [0.0, 0.0, 1.0] };
        let mut x = if truthy(self.a(a, "RefDirection")) {
            self.dir_of(ref_of(self.a(a, "RefDirection")))
        } else if z[0].abs() > 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        x = norm(sub(x, mul(z, dot(x, z))));
        if len(x) < 0.5 {
            x = norm(cross(if z[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] }, z));
        }
        M4 { x, y: cross(z, x), z, o }
    }
    /// `placement(id, depth)`: an `IfcLocalPlacement` chain.
    fn placement(&mut self, id: Option<Id>, depth: u32) -> M4 {
        let Some(idv) = id.filter(|v| *v != 0.0 && !v.is_nan()) else { return i4() };
        if depth > 50 {
            return i4();
        }
        if let Some(m) = self.cache.get(&id_key(idv)) {
            return *m;
        }
        let mut m = i4();
        if self.f.ty(idv).is_some() && self.cls(idv) == "IfcLocalPlacement" {
            let rel = ref_of(self.a(idv, "RelativePlacement"));
            let local = if rel.is_some() { self.axis3(rel) } else { i4() };
            let parent = ref_of(self.a(idv, "PlacementRelTo"));
            m = if parent.is_some() {
                let pm = self.placement(parent, depth.saturating_add(1));
                compose(&pm, &local)
            } else {
                local
            };
        }
        self.cache.insert(id_key(idv), m);
        m
    }
    /// `cartOp(id)`: an `IfcCartesianTransformationOperator3D` as a frame (with `Scale` applied to the axes).
    fn cart_op(&self, id: Option<Id>) -> M4 {
        let Some(op) = id.filter(|i| self.f.ty(*i).is_some()) else { return i4() };
        let s = match self.a(op, "Scale") {
            None | Some(Value::Null) => 1.0,
            v => num_val(v),
        };
        let x = if truthy(self.a(op, "Axis1")) { norm(self.dir_of(ref_of(self.a(op, "Axis1")))) } else { [1.0, 0.0, 0.0] };
        let mut z = if truthy(self.a(op, "Axis3")) { norm(self.dir_of(ref_of(self.a(op, "Axis3")))) } else { [0.0, 0.0, 1.0] };
        let y = if truthy(self.a(op, "Axis2")) { norm(self.dir_of(ref_of(self.a(op, "Axis2")))) } else { norm(cross(z, x)) };
        if !truthy(self.a(op, "Axis3")) {
            z = cross(x, y);
        }
        M4 { x: mul(x, s), y: mul(y, s), z: mul(z, s), o: self.coords(ref_of(self.a(op, "LocalOrigin"))) }
    }
    /// `mapped(M, src, it)`: the item's `MappingTarget` applied, then its source's `MappingOrigin`.
    fn mapped(&self, m: &M4, src: Option<Id>, it: Id) -> M4 {
        let target = self.cart_op(ref_of(self.a(it, "MappingTarget")));
        let origin = match src {
            Some(s) => self.axis3(ref_of(self.a(s, "MappingOrigin"))),
            None => i4(),
        };
        compose(&compose(m, &target), &origin)
    }
    /// One curve → vertices + bend radius in world mm, or why not (`curve`, `half-circle`, `trim-params`).
    fn curve(&mut self, id: Option<Id>, m: &M4) -> R<CurveOut> {
        let Some(cid) = self.line_or_none(id) else { return Err("curve") };
        let k = self.cls(cid);
        if k == "IfcPolyline" {
            let mut pts = Vec::new();
            if let Some(Value::List(l)) = self.a(cid, "Points") {
                for p in l {
                    pts.push(self.point_mm(ref_of(Some(p)), m));
                }
            }
            return Ok(CurveOut { pts, rc: 0.0 });
        }
        if k == "IfcIndexedPolyCurve" {
            let pts = self.list_pts(ref_of(self.a(cid, "Points")), m);
            let segs: Vec<Value> = match self.a(cid, "Segments") {
                Some(Value::List(l)) if !l.is_empty() => l.to_vec(),
                _ => return Ok(CurveOut { pts, rc: 0.0 }),
            };
            let mut verts: Vec<V3> = Vec::new();
            let mut rc = 0.0;
            for sg in &segs {
                let (kind, ix): (Option<String>, Vec<f64>) = match sg {
                    Value::Typed(t) => {
                        let nm: String = (&*t.0).to_string();
                        let ix = match &t.1 {
                            Value::List(l) => l.iter().map(|v| num_val(Some(v)) - 1.0).collect(),
                            _ => Vec::new(),
                        };
                        (Some(nm), ix)
                    }
                    _ => (None, Vec::new()),
                };
                if ix.iter().any(|j| !(*j >= 0.0 && (*j as usize) < pts.len())) {
                    return Err("curve");
                }
                let at = |p: usize| -> Option<V3> { ix.get(p).map(|&j| pts[j as usize]) };
                let is_arc = kind.is_some_and(|k| k.to_ascii_uppercase().contains("ARC"));
                if is_arc && ix.len() == 3 {
                    let (Some(p0), Some(pm), Some(p2)) = (at(0), at(1), at(2)) else { return Err("curve") };
                    let Some(av) = arc_vertex(p0, pm, p2) else { return Err("half-circle") };
                    let v = av["v"].as_array().cloned().unwrap_or_default();
                    let g = |i: usize| v.get(i).and_then(Json::as_f64).unwrap_or(0.0);
                    if verts.is_empty() {
                        verts.push(p0);
                    }
                    verts.push([g(0), g(1), g(2)]);
                    rc = av["r"].as_f64().unwrap_or(0.0);
                    verts.push(p2);
                } else {
                    for &j in &ix {
                        if let Some(&pj) = pts.get(j as usize) {
                            if verts.last().is_none_or(|l| len(sub(*l, pj)) > 1e-6) {
                                verts.push(pj);
                            }
                        }
                    }
                }
            }
            return Ok(CurveOut { pts: verts, rc });
        }
        if k == "IfcCompositeCurve" {
            let mut verts: Vec<V3> = Vec::new();
            let mut rc = 0.0;
            let segs: Vec<Value> = match self.a(cid, "Segments") {
                Some(Value::List(l)) => l.to_vec(),
                _ => Vec::new(),
            };
            for sid in &segs {
                let s = self.line_or_none(ref_of(Some(sid)));
                let pc = s.and_then(|s| self.line_or_none(ref_of(self.a(s, "ParentCurve"))));
                let Some(pc) = pc else { return Err("curve") };
                let pk = self.cls(pc);
                if pk == "IfcPolyline" {
                    if let Some(Value::List(l)) = self.a(pc, "Points") {
                        for p in l {
                            verts.push(self.point_mm(ref_of(Some(p)), m));
                        }
                    }
                    continue;
                }
                if pk == "IfcTrimmedCurve" {
                    let basis = self.line_or_none(ref_of(self.a(pc, "BasisCurve")));
                    let Some(basis) = basis.filter(|b| self.cls(*b) == "IfcCircle") else { return Err("curve") };
                    let first_point = |list: Option<&'f Value>| -> Option<Id> {
                        let l = match list {
                            Some(Value::List(l)) => l,
                            _ => return None,
                        };
                        l.iter()
                            .map(|x| ref_of(Some(x)))
                            .find(|x| x.is_some_and(|i| self.f.ty(i).is_some() && self.cls(i) == "IfcCartesianPoint"))
                            .flatten()
                    };
                    let t1 = first_point(self.a(pc, "Trim1"));
                    let t2 = first_point(self.a(pc, "Trim2"));
                    let (Some(t1), Some(t2)) = (t1, t2) else { return Err("trim-params") };
                    let r = num_val(self.a(basis, "Radius")) * self.to_mm;
                    let p1 = self.point_mm(Some(t1), m);
                    let p2 = self.point_mm(Some(t2), m);
                    let pos_m = compose(m, &self.axis3(ref_of(self.a(basis, "Position"))));
                    let ctr = mul(pos_m.o, self.to_mm);
                    let mid = add(ctr, mul(norm(add(sub(p1, ctr), sub(p2, ctr))), r));
                    let sf = sense_false(self.a(pc, "SenseAgreement"));
                    let av = if sf { arc_vertex(p2, mid, p1) } else { arc_vertex(p1, mid, p2) };
                    let Some(av) = av else { return Err("half-circle") };
                    let v = av["v"].as_array().cloned().unwrap_or_default();
                    let g = |i: usize| v.get(i).and_then(Json::as_f64).unwrap_or(0.0);
                    if verts.is_empty() {
                        verts.push(p1);
                    }
                    verts.push([g(0), g(1), g(2)]);
                    verts.push(p2);
                    rc = r;
                    continue;
                }
                return Err("curve");
            }
            return Ok(CurveOut { pts: verts, rc });
        }
        Err("curve")
    }
    /// `solidOf(el)`: the rebar's swept disk solid (through mapped items) → points, bend radius and diameter.
    fn solid_of(&mut self, el: Id) -> R<SolidOut> {
        let Some(pds) = self.line_or_none(ref_of(self.a(el, "Representation"))) else { return Err("no-shape") };
        let m0 = self.placement(ref_of(self.a(el, "ObjectPlacement")), 0);
        let reps: Vec<Value> = match self.a(pds, "Representations") {
            Some(Value::List(l)) => l.to_vec(),
            _ => Vec::new(),
        };
        for rid in &reps {
            let rep = ref_of(Some(rid)).filter(|i| self.f.ty(*i).is_some());
            let items: Vec<Value> =
                rep.and_then(|r| self.a(r, "Items")).and_then(Value::as_list).map(<[Value]>::to_vec).unwrap_or_default();
            for iid in &items {
                let mut it = ref_of(Some(iid)).filter(|i| self.f.ty(*i).is_some());
                let mut m = m0;
                if let Some(i) = it.filter(|i| self.cls(*i) == "IfcMappedItem") {
                    let src = ref_of(self.a(i, "MappingSource")).filter(|s| self.f.ty(*s).is_some());
                    m = self.mapped(&m0, src, i);
                    let mr = src.and_then(|s| self.line_or_none(ref_of(self.a(s, "MappedRepresentation"))));
                    it = mr.and_then(|r| {
                        let first = self.a(r, "Items").and_then(Value::as_list).and_then(|l| l.first()).cloned();
                        self.line_or_none(ref_of(Some(&first?)))
                    });
                }
                let Some(it) = it else { continue };
                let k = self.cls(it);
                if k == "IfcSweptDiskSolid" || k == "IfcSweptDiskSolidPolygonal" {
                    let cv = self.curve(ref_of(self.a(it, "Directrix")), &m)?;
                    let rad = num_val(self.a(it, "Radius")) * self.to_mm;
                    let mut rc = cv.rc;
                    if k == "IfcSweptDiskSolidPolygonal" && self.a(it, "FilletRadius").is_some_and(|f| !matches!(f, Value::Null)) {
                        rc = num_val(self.a(it, "FilletRadius")) * self.to_mm;
                    }
                    return Ok(SolidOut { pts: cv.pts, rc, d: 2.0 * rad });
                }
            }
        }
        Err("not-swept-disk")
    }
}

fn skip(skipped: &mut Vec<(String, i64)>, code: &str) {
    if let Some(e) = skipped.iter_mut().find(|(c, _)| c == code) {
        e.1 += 1;
    } else {
        skipped.push((code.to_string(), 1));
    }
}

/// `readRebar(acc)`: the loose bars of an IFC file — `{ bars, hosts, skipped, read, lengthDiff }` (hosts as an object
/// keyed by guid; `toMm` the file's length unit in millimetres, 1000 for metres).
pub fn read_rebar(f: &IfcFile, to_mm: f64) -> Json {
    let mut rd = Reader { f, to_mm, cache: HashMap::new() };
    // hosts: IfcRelAggregates / IfcRelNests whose relating object is an element
    let mut host_of: HashMap<u64, (String, String, String)> = HashMap::new();
    for ty in ["IFCRELAGGREGATES", "IFCRELNESTS"] {
        for rid in rd.ids(ty) {
            let Some(hid) = ref_of(rd.a(rid, "RelatingObject")).filter(|h| rd.f.ty(*h).is_some()) else { continue };
            let hc = rd.cls(hid);
            if matches!(hc.as_str(), "IfcProject" | "IfcSite" | "IfcBuilding" | "IfcBuildingStorey" | "IfcSpace") {
                continue;
            }
            let host = (s_of(rd.a(hid, "GlobalId")), hc, slice16(&s_of(rd.a(hid, "Name")), 60));
            let rel_list: Vec<Id> = match rd.a(rid, "RelatedObjects") {
                Some(Value::List(l)) => l.iter().filter_map(Value::as_ref_id).collect(),
                _ => match rd.a(rid, "RelatedObjectsGroup") {
                    Some(Value::List(l)) => l.iter().filter_map(Value::as_ref_id).collect(),
                    _ => Vec::new(),
                },
            };
            for o in rel_list {
                host_of.insert(id_key(o), host.clone());
            }
        }
    }
    let mut skipped: Vec<(String, i64)> = Vec::new();
    let mut bars: Vec<Json> = Vec::new();
    let mut hosts: Map<String, Json> = Map::new();
    let mut read = 0i64;
    for id in rd.ids("IFCREINFORCINGBAR") {
        if rd.f.ty(id).is_none() {
            continue;
        }
        let s = match rd.solid_of(id) {
            Ok(s) => s,
            Err(why) => {
                skip(&mut skipped, why);
                continue;
            }
        };
        let pts = tidy(&s.pts);
        if pts.len() < 2 {
            skip(&mut skipped, "curve");
            continue;
        }
        if pts.iter().any(|p| p.iter().any(|v| !v.is_finite() || v.abs() > 1e7)) {
            skip(&mut skipped, "far");
            continue;
        }
        let d_nom = match rd.a(id, "NominalDiameter") {
            None | Some(Value::Null) => s.d,
            v => num_val(v) * to_mm,
        };
        let mut bar = Map::new();
        bar.insert("pts".into(), json!(pts.iter().map(|p| [r3(p[0]), r3(p[1]), r3(p[2])]).collect::<Vec<_>>()));
        bar.insert("rc".into(), json!(r3(or1(s.rc, 0.0))));
        bar.insert("db".into(), json!(r3(or1(d_nom, s.d))));
        bar.insert("mark".into(), json!(slice16(&s_of(rd.a(id, "Tag")), 20)));
        bar.insert("name".into(), json!(slice16(&s_of(rd.a(id, "Name")), 60)));
        if let Some(bl) = rd.a(id, "BarLength").filter(|v| !matches!(v, Value::Null)) {
            bar.insert("fileLength".into(), json!(r3(num_val(Some(bl)) * to_mm)));
        }
        if let Some(h) = host_of.get(&id_key(id)) {
            let hj = json!({ "guid": h.0, "cls": h.1, "name": h.2 });
            bar.insert("host".into(), hj.clone());
            if !h.0.is_empty() {
                hosts.insert(h.0.clone(), hj);
            }
        }
        bars.push(Json::Object(bar));
        read += 1;
    }
    json!({
        "bars": bars, "hosts": hosts, "skipped": skipped.iter().map(|(c, n)| json!({ "code": c, "n": n })).collect::<Vec<_>>(),
        "read": read, "lengthDiff": 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as Json;

    fn norm(v: &Json) -> Json {
        match v {
            Json::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Json::Array(a) => Json::Array(a.iter().map(norm).collect()),
            Json::Object(o) => Json::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }

    const IFC: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('r.ifc','2026-01-01T00:00:00',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
#1=IFCCARTESIANPOINT((0.,0.,0.));\n\
#2=IFCCARTESIANPOINT((0.,0.,0.5));\n\
#3=IFCPOLYLINE((#1,#2));\n\
#4=IFCSWEPTDISKSOLID(#3,0.008,$,$,$);\n\
#5=IFCAXIS2PLACEMENT3D(#1,$,$);\n\
#6=IFCLOCALPLACEMENT($,#5);\n\
#7=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#4));\n\
#8=IFCPRODUCTDEFINITIONSHAPE($,$,(#7));\n\
#9=IFCREINFORCINGBAR('GUID1',$,'Bar 1',$,$,#6,#8,'B1',$,0.016,$,0.5,.MAIN.,$);\n\
#20=IFCCARTESIANPOINTLIST2D(((0.,0.),(1.,0.),(1.,1.),(0.5,0.5)));\n\
#21=IFCINDEXEDPOLYCURVE(#20,(IFCLINEINDEX((1,2)),IFCARCINDEX((2,3,4))),$);\n\
#22=IFCSWEPTDISKSOLIDPOLYGONAL(#21,0.005,$,$,$,0.02);\n\
#23=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#22));\n\
#24=IFCPRODUCTDEFINITIONSHAPE($,$,(#23));\n\
#25=IFCLOCALPLACEMENT($,#5);\n\
#26=IFCREINFORCINGBAR('GUID2',$,'Bar 2',$,$,#25,#24,'B2',$,0.01,$,$,.MAIN.,$);\n\
#30=IFCCARTESIANPOINT((0.5,0.,0.));\n\
#31=IFCCARTESIANPOINT((0.5,0.02,0.));\n\
#32=IFCCARTESIANPOINT((0.52,0.,0.));\n\
#33=IFCCIRCLE(#5,0.02);\n\
#34=IFCTRIMMEDCURVE(#33,(#32),(#31),.T.,.PARAMETER.);\n\
#35=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.T.,#3);\n\
#36=IFCCOMPOSITECURVESEGMENT(.CONTINUOUS.,.T.,#34);\n\
#37=IFCCOMPOSITECURVE((#35,#36),.F.);\n\
#38=IFCSWEPTDISKSOLID(#37,0.01,$,$,$);\n\
#39=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#38));\n\
#40=IFCPRODUCTDEFINITIONSHAPE($,$,(#39));\n\
#41=IFCLOCALPLACEMENT(#6,#5);\n\
#42=IFCREINFORCINGBAR('GUID3',$,'',$,$,#41,#40,'B3',$,0.02,$,$,.MAIN.,$);\n\
#50=IFCSWEPTDISKSOLID(#3,0.006,$,$,$);\n\
#51=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#50));\n\
#52=IFCREPRESENTATIONMAP(#5,#51);\n\
#53=IFCCARTESIANPOINT((1.,0.,0.));\n\
#54=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#53,1.,$);\n\
#55=IFCMAPPEDITEM(#52,#54);\n\
#56=IFCSHAPEREPRESENTATION($,'Body','MappedRepresentation',(#55));\n\
#57=IFCPRODUCTDEFINITIONSHAPE($,$,(#56));\n\
#58=IFCREINFORCINGBAR('GUID4',$,'Mapped',$,$,#25,#57,'B4',$,0.012,$,$,.MAIN.,$);\n\
#59=IFCPOLYLINE((#1));\n\
#60=IFCSWEPTDISKSOLID(#59,0.004,$,$,$);\n\
#61=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#60));\n\
#62=IFCPRODUCTDEFINITIONSHAPE($,$,(#61));\n\
#63=IFCREINFORCINGBAR('GUID5',$,'Flat',$,$,#6,#62,'B5',$,0.008,$,$,.MAIN.,$);\n\
#70=IFCEXTRUDEDAREASOLID(#3,#5,$,10.);\n\
#71=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#70));\n\
#72=IFCPRODUCTDEFINITIONSHAPE($,$,(#71));\n\
#73=IFCREINFORCINGBAR('GUID6',$,'Solid',$,$,#6,#72,'B6',$,0.008,$,$,.MAIN.,$);\n\
#80=IFCREINFORCINGBAR('GUID7',$,'NoShape',$,$,#6,$,'B7',$,0.008,$,$,.MAIN.,$);\n\
#81=IFCCARTESIANPOINT((0.,0.,0.));\n\
#82=IFCCARTESIANPOINT((20000.,0.,0.));\n\
#83=IFCPOLYLINE((#81,#82));\n\
#84=IFCSWEPTDISKSOLID(#83,0.008,$,$,$);\n\
#85=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#84));\n\
#86=IFCPRODUCTDEFINITIONSHAPE($,$,(#85));\n\
#87=IFCREINFORCINGBAR('GUID8',$,'Far',$,$,#6,#86,'B8',$,0.016,$,$,.MAIN.,$);\n\
#100=IFCBEAM('HOSTGUID',$,'Beam H1',$,$,$,$,'T9',.BEAM.);\n\
#101=IFCRELAGGREGATES('RG1',$,$,$,#100,(#9,#26));\n\
#102=IFCRELNESTS('RN1',$,$,$,#100,(#42));\n\
#103=IFCRELAGGREGATES('RG2',$,$,$,#104,(#58));\n\
#104=IFCPROJECT('PRJ',$,'Project',$,$,$,$,$,$);\n\
ENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn read_rebar_oracle() {
        // oracle: node on app/rc/loose.js readRebar with a fake ifc-import acc (placement/axis3/cartOp copied from
        // app/ifc-import.js) over this STEP file's entities
        let o: Json = serde_json::from_str(include_str!("../tests/data/read_rebar_oracle.json")).unwrap_or(Json::Null);
        let f = IfcFile::open(IFC.as_bytes()).expect("open ifc");
        let got = read_rebar(&f, 1000.0);
        assert_eq!(norm(&got), norm(&o), "readRebar");
        // the bars read: a straight bar (16 mm, tag B1, file length 500, host Beam H1), an indexed polycurve with an arc
        // vertex and the polygonal fillet radius as rc, a composite polyline + trimmed circle hook (radius 20 mm),
        // a mapped sweep moved 1 m along x, and the flat bar with no valid points (tidied away → 'curve' skipped)
        let bars = got["bars"].as_array().cloned().unwrap_or_default();
        assert_eq!(bars.len(), 4);
        assert_eq!(bars[0]["mark"], json!("B1"));
        assert_eq!(bars[0]["db"], json!(16.0));
        assert_eq!(bars[0]["fileLength"], json!(500.0));
        assert_eq!(bars[0]["host"], json!({ "guid": "HOSTGUID", "cls": "IfcBeam", "name": "Beam H1" }));
        assert_eq!(bars[1]["rc"], json!(20.0));
        assert_eq!(bars[2]["rc"], json!(20.0));
        assert_eq!(bars[3]["mark"], json!("B4"));
        assert_eq!(got["hosts"].as_object().map_or(0, |m| m.len()), 1);
        let skipped: Vec<String> =
            got["skipped"].as_array().into_iter().flatten().map(|s| s["code"].as_str().unwrap_or("").to_string()).collect();
        assert_eq!(skipped, vec!["curve", "not-swept-disk", "no-shape", "far"]);
        assert_eq!(got["read"], json!(4));
    }
}
