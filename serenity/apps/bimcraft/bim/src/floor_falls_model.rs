//! floor-falls-model.js — the finish with falls as an element of its own on a floor by outline (0.14 MW.152): an
//! IfcCovering (.FLOORING.) contained in the floor's level, placed at the floor's top (level + its Offset); Body = the
//! closed mesh (IfcTriangulatedFaceSet; IfcFacetedBrep in an IFC2X3 file); `CadCraft_FloorFalls`: Host (the floor's
//! GlobalId), Fall (rise over run), Least, Limit, Grid, Drains "p:x,y;c:x1,y1,x2,y2" and HostShape (the floor's outline
//! and openings as they were), lengths in the file's unit. The floor itself is not changed. `syncFloorFalls(w)` runs
//! after every change: the finish follows its floor's outline, openings, offset and level; a floor moved, turned or
//! mirrored takes its drains with it; a drain left off the floor goes (with the last one the finish goes); a deleted
//! floor takes its finish along. No DOM (the JavaScript 0.14.0 `app/floor-falls-model.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::{Id, id_key};
use serde_json::{Map, Value as J};

use crate::api::R;
use crate::arch_floor_falls::{
    Drain, DrainInput, FALL_RANGE, FALLS_DEFAULTS, Falls, FallsInput, FallsMesh, LEAST_RANGE, MAX_DRAINS, clean_falls, drain_on_floor,
    falls_mesh,
};
use crate::draw::tr;
use crate::draw::writer::{W, round_d, row};
use crate::js::{num_str, str_num};
use crate::model_floors::{DrawnFloor, read_drawn_floors};
use crate::pin_core::pin_guard;
use crate::wapi::{JV, P};

pub const FALLS_PSET: &str = "CadCraft_FloorFalls";

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { crate::js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn jobj(pairs: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}

/// A finish as read from the file.
#[derive(Debug, Clone, PartialEq)]
pub struct FallsRead {
    pub id: Id,
    pub guid: String,
    pub storey: Option<Id>,
    pub host: String,
    pub falls: Falls,
    pub shape: String,
}

/// `drainsOf(w, text)`: "p:x,y;c:x1,y1,x2,y2" (file units) → drains (mm).
fn drains_of(w: &W<'_>, text: Option<&str>) -> Vec<Drain> {
    let t = text.unwrap_or("");
    let mut out = Vec::new();
    for part in t.split(';') {
        let mut it = part.splitn(2, ':');
        let k = it.next().unwrap_or("");
        let rest = it.next();
        let v: Vec<f64> = match rest {
            Some(r) if !r.is_empty() => r.split(',').map(str_num).collect(),
            _ => Vec::new(),
        };
        let finite = v.iter().all(|x| x.is_finite());
        if k == "p" && v.len() == 2 && finite {
            out.push(Drain::point([v[0] * w.unit_mm, v[1] * w.unit_mm]));
        } else if k == "c" && v.len() == 4 && finite {
            out.push(Drain::channel([v[0] * w.unit_mm, v[1] * w.unit_mm], [v[2] * w.unit_mm, v[3] * w.unit_mm]));
        }
    }
    out
}

/// `drainText(w, drains)`
fn drain_text(w: &W<'_>, drains: &[Drain]) -> String {
    let f = |p: [f64; 2]| format!("{},{}", num_str(round_d(w.u(p[0]), 6)), num_str(round_d(w.u(p[1]), 6)));
    drains.iter().map(|d| if d.point { format!("p:{}", f(d.at)) } else { format!("c:{},{}", f(d.a), f(d.b)) }).collect::<Vec<_>>().join(";")
}

/// `ringsOf(floor)`: the outline and then each opening.
fn rings_of(floor: &DrawnFloor) -> Vec<Vec<[f64; 2]>> {
    let mut out = vec![floor.points.clone()];
    for h in &floor.openings {
        out.push(h.points.clone());
    }
    out
}

/// `shapeText(w, rings)`: the floor's outline and openings as kept (`round(v, 4)`, file units).
fn shape_text(w: &W<'_>, rings: &[Vec<[f64; 2]>]) -> String {
    rings
        .iter()
        .map(|r| {
            r.iter().map(|p| format!("{},{}", num_str(round_d(w.u(p[0]), 4)), num_str(round_d(w.u(p[1]), 4)))).collect::<Vec<_>>().join(";")
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// `ringsFrom(w, text)`: the kept outline text back to mm.
fn rings_from(w: &W<'_>, text: &str) -> Vec<Vec<[f64; 2]>> {
    text.split('|')
        .filter(|r| !r.is_empty())
        .map(|r| {
            r.split(';')
                .map(|x| {
                    let v: Vec<f64> = x.split(',').map(str_num).collect();
                    [v.first().copied().unwrap_or(f64::NAN) * w.unit_mm, v.get(1).copied().unwrap_or(f64::NAN) * w.unit_mm]
                })
                .collect()
        })
        .collect()
}

fn pmm(ps: &HashMap<String, P>, k: &str, d: f64, unit: f64) -> f64 {
    match ps.get(k).map(|p| p.number()) {
        Some(n) if n > 0.0 => n * unit,
        _ => d,
    }
}

/// `readFalls(w, storey?)`: the finishes with falls (optionally of one storey).
pub fn read_falls(w: &mut W<'_>, storey: Option<Id>) -> R<Vec<FallsRead>> {
    let list = w.ids("IFCCOVERING");
    let mut out = Vec::new();
    let mut so: Option<HashMap<u64, Id>> = None;
    let unit = w.unit_mm;
    for id in list {
        let Some(ps) = w.read_pset(id, FALLS_PSET)? else { continue };
        let Some(host_v) = ps.get("Host").filter(|p| p.truthy()) else { continue };
        let host = host_v.string();
        if so.is_none() {
            so = Some(w.storey_of()?);
        }
        let st = so.as_ref().and_then(|m| m.get(&id_key(id)).copied());
        if let Some(storey) = storey {
            if st != Some(storey) {
                continue;
            }
        }
        let fall = match ps.get("Fall").map(|p| p.number()) {
            Some(n) if n != 0.0 && !n.is_nan() => n,
            _ => FALLS_DEFAULTS.0[0],
        };
        let least = pmm(&ps, "Least", FALLS_DEFAULTS.0[1], unit);
        let limit = pmm(&ps, "Limit", FALLS_DEFAULTS.0[2], unit);
        let grid = pmm(&ps, "Grid", FALLS_DEFAULTS.0[3], unit);
        let drains = drains_of(w, ps.get("Drains").map(|p| p.string()).as_deref());
        if drains.is_empty() {
            continue;
        }
        let guid = w.line(id)?.map(|l| l.a("GlobalId").text_or_empty()).unwrap_or_default();
        let shape = ps.get("HostShape").map(|p| if p.truthy() { p.string() } else { String::new() }).unwrap_or_default();
        out.push(FallsRead { id, guid, storey: st, host, falls: Falls { fall, least, limit, grid, drains }, shape });
    }
    Ok(out)
}

/// `fallsOf(floor, falls)`: the mesh of the finish (the JS keeps a small cache; the mesh is pure).
pub fn falls_of(floor: &DrawnFloor, falls: &Falls) -> FallsMesh {
    let openings: Vec<Vec<[f64; 2]>> = floor.openings.iter().map(|h| h.points.clone()).collect();
    falls_mesh(&floor.points, &openings, falls)
}

/// The mesh as a shape item, in the covering's own axes (mm in) → (item id, representation type).
fn body_item(w: &mut W<'_>, closed: &crate::arch_floor_falls::Mesh) -> R<(Id, &'static str)> {
    let xyz: Vec<[f64; 3]> = closed.points.iter().map(|p| [round_d(w.u(p[0]), 6), round_d(w.u(p[1]), 6), round_d(w.u(p[2]), 6)]).collect();
    if w.v4 {
        let coords: Vec<JV> = xyz.iter().map(|c| JV::L(vec![JV::Num(c[0]), JV::Num(c[1]), JV::Num(c[2])])).collect();
        let list = if w.x3 {
            w.make("IFCCARTESIANPOINTLIST3D", vec![JV::L(coords), JV::Null])?
        } else {
            w.make("IFCCARTESIANPOINTLIST3D", vec![JV::L(coords)])?
        };
        let cl = w.t("IFCBOOLEAN", P::Bool(true));
        let idx: Vec<JV> = closed
            .tris
            .iter()
            .map(|t3| {
                let pi = |w: &W<'_>, n: usize| w.t("IFCPOSITIVEINTEGER", P::Num(n.saturating_add(1) as f64));
                JV::L(vec![pi(w, t3[0]), pi(w, t3[1]), pi(w, t3[2])])
            })
            .collect();
        let item = w.make("IFCTRIANGULATEDFACESET", vec![JV::H(list), JV::Null, cl, JV::L(idx), JV::Null])?;
        return Ok((item, "Tessellation"));
    }
    let mut points: Vec<Id> = Vec::new();
    for p in &xyz {
        points.push(w.point3(p[0], p[1], p[2])?);
    }
    let mut faces: Vec<JV> = Vec::new();
    for t3 in &closed.tris {
        let h = |i: usize| points.get(i).copied().map_or(JV::Null, JV::H);
        let lp = w.make("IFCPOLYLOOP", vec![JV::L(vec![h(t3[0]), h(t3[1]), h(t3[2])])])?;
        let tb = w.t("IFCBOOLEAN", P::Bool(true));
        let bound = w.make("IFCFACEOUTERBOUND", vec![JV::H(lp), tb])?;
        faces.push(JV::H(w.make("IFCFACE", vec![JV::L(vec![JV::H(bound)])])?));
    }
    let sh = w.make("IFCCLOSEDSHELL", vec![JV::L(faces)])?;
    let item = w.make("IFCFACETEDBREP", vec![JV::H(sh)])?;
    Ok((item, "Brep"))
}

/// The finish of `floor` written (made when `id` is None) → its express id.
fn write_finish(w: &mut W<'_>, floor: &DrawnFloor, falls: &Falls, id: Option<Id>, guid: &str) -> R<Id> {
    let mesh = falls_of(floor, falls);
    let id = match id {
        None => {
            let Some(storey) = floor.storey else { return Err(crate::api::JsErr("model.err.fl.none".into())) };
            let st = w.must(storey)?;
            let g = w.gid(Some(guid));
            let name = w.l(&tr::t0("falls.element"));
            let lp = w.place_at(st.a("ObjectPlacement").href(), 0.0, 0.0, floor.offset, 0.0)?;
            let oh = w.owner_history();
            let id = w.make(
                "IFCCOVERING",
                vec![w.gid_jv(&g), oh, name.clone(), JV::Null, name, JV::H(lp), JV::Null, JV::Null, JV::e("FLOORING")],
            )?;
            w.note_guid(&g, id);
            w.contain(id, storey)?;
            let mat = w.material(&tr::t0("falls.material"))?;
            w.associate_material(id, mat)?;
            id
        }
        Some(id) => {
            let l = w.must(id)?;
            if let Some(lp) = l.a("ObjectPlacement").href() {
                w.move_placement(lp, 0.0, 0.0, floor.offset, 0.0)?;
            }
            id
        }
    };
    let (item, ty) = body_item(w, &mesh.closed)?;
    let style = w.surface_style(&tr::t0("falls.material"), [0.66, 0.7, 0.72], 0.0)?;
    w.style_item(item, style)?;
    let rep = w.rep("body", "Body", ty, &[item])?;
    w.set_shape(id, &[rep])?;
    let unit = w.unit_mm;
    let host_row = row("Host", "IFCIDENTIFIER", P::s(&floor.guid));
    let fall_row = row("Fall", "IFCREAL", P::Num(falls.fall));
    let least_row = row("Least", "IFCPOSITIVELENGTHMEASURE", P::Num(round_d(falls.least / unit, 6)));
    let limit_row = row("Limit", "IFCPOSITIVELENGTHMEASURE", P::Num(round_d(falls.limit / unit, 6)));
    let grid_row = row("Grid", "IFCPOSITIVELENGTHMEASURE", P::Num(round_d(falls.grid / unit, 6)));
    let drains_s = drain_text(w, &falls.drains);
    let drains_row = row("Drains", "IFCTEXT", P::s(&drains_s));
    let shape_s = shape_text(w, &rings_of(floor));
    let shape_row = row("HostShape", "IFCTEXT", P::s(&shape_s));
    w.upsert_pset(id, FALLS_PSET, &[host_row, fall_row, least_row, limit_row, grid_row, drains_row, shape_row])?;
    w.upsert_qto(
        id,
        "Qto_CoveringBaseQuantities",
        &[("GrossArea".into(), "area", mesh.stats.area), ("NetArea".into(), "area", mesh.stats.area)],
    )?;
    Ok(id)
}

/// A typed parse of the untrusted `falls` object: absent keys take the defaults (as the JS spread does); present
/// keys keep their `Number(v)` value (null → 0, bad text → NaN, refused by the range checks).
struct FallsParsed {
    input: FallsInput,
    drains_raw: Vec<DrainInput>,
    fall: f64,
    least: f64,
    limit: f64,
}

fn pt2(v: Option<&J>) -> Option<[f64; 2]> {
    let a = v?.as_array()?;
    if a.len() != 2 {
        return None;
    }
    Some([js_number(a.first()), js_number(a.get(1))])
}

fn parse_falls(falls: &J) -> FallsParsed {
    let num = |k: &str| falls.get(k).map(|v| js_number(Some(v)));
    let mut raw = Vec::new();
    if let Some(arr) = falls.get("drains").and_then(J::as_array) {
        for d in arr {
            raw.push(DrainInput {
                kind: d.get("kind").and_then(J::as_str).map(str::to_string),
                at: pt2(d.get("at")),
                a: pt2(d.get("a")),
                b: pt2(d.get("b")),
            });
        }
    }
    let (fall, least, limit, grid) = (num("fall"), num("least"), num("limit"), num("grid"));
    let input = FallsInput { fall, least, limit, grid, drains: Some(raw.clone()) };
    FallsParsed {
        input,
        drains_raw: raw,
        fall: fall.unwrap_or(FALLS_DEFAULTS.0[0]),
        least: least.unwrap_or(FALLS_DEFAULTS.0[1]),
        limit: limit.unwrap_or(FALLS_DEFAULTS.0[2]),
    }
}

/// `setFalls(floorGuid, falls | null)`: the finish of a drawn floor written (or taken away when `falls` is null or has
/// no drains), inside the caller's op. Errors: `model.err.fl.none`, `model.err.falls.many` / `.fall` / `.least` /
/// `.drain` / `.limit`, `model.err.fl.thick`; a pinned floor refuses with `model.pin.err`.
pub fn set_falls(w: &mut W<'_>, floor_guid: &str, falls: Option<&J>) -> Result<J, String> {
    let floor = read_drawn_floors(w, None)
        .map_err(|e| e.0)?
        .into_iter()
        .find(|x| x.guid == floor_guid)
        .ok_or_else(|| "model.err.fl.none".to_string())?;
    pin_guard(w, floor.id).map_err(|e| e.key)?;
    let have: Vec<FallsRead> = read_falls(w, None).map_err(|e| e.0)?.into_iter().filter(|x| x.host == floor_guid).collect();
    let parsed = falls.filter(|f| !f.is_null()).map(parse_falls);
    let empty = match &parsed {
        None => true,
        Some(p) => p.drains_raw.is_empty(),
    };
    if empty {
        if !have.is_empty() {
            let ids: Vec<Id> = have.iter().map(|x| x.id).collect();
            w.drop_product(&ids).map_err(|e| e.0)?;
        }
        return Ok(jobj(vec![("id", jnum(floor.id)), ("ids", J::Array(vec![jnum(floor.id)]))]));
    }
    let p = parsed.unwrap_or(FallsParsed {
        input: FallsInput::default(),
        drains_raw: Vec::new(),
        fall: FALLS_DEFAULTS.0[0],
        least: FALLS_DEFAULTS.0[1],
        limit: FALLS_DEFAULTS.0[2],
    });
    if p.drains_raw.len() > MAX_DRAINS {
        return Err("model.err.falls.many".into());
    }
    if !(p.fall >= FALL_RANGE[0] - 1e-12 && p.fall <= FALL_RANGE[1] + 1e-12) {
        return Err("model.err.falls.fall".into());
    }
    if !(p.least >= LEAST_RANGE[0] && p.least <= LEAST_RANGE[1]) {
        return Err("model.err.falls.least".into());
    }
    let opening_pts: Vec<Vec<[f64; 2]>> = floor.openings.iter().map(|h| h.points.clone()).collect();
    let Some(clean) = clean_falls(&p.input, Some(&floor.points), &opening_pts) else {
        return Err(if p.limit >= 1.0 && p.limit <= 2000.0 { "model.err.falls.drain" } else { "model.err.falls.limit" }.into());
    };
    let made = have.first().map(|x| x.guid.clone()).filter(|g| !g.is_empty()).unwrap_or_else(|| w.gid(None));
    let existing = have.first().map(|x| x.id);
    write_finish(w, &floor, &clean, existing, &made).map_err(|e| e.0)?;
    Ok(jobj(vec![("id", jnum(floor.id)), ("ids", J::Array(vec![jnum(floor.id)]))]))
}

/// The move, turn or mirror that takes the old rings to the new ones (`rigidMap(before, after)`), or None when the
/// outline was reshaped instead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigidMap {
    pub a: [f64; 2],
    pub to0: [f64; 2],
    pub flip: f64,
    pub c: f64,
    pub s: f64,
}

impl RigidMap {
    pub fn apply(&self, p: [f64; 2]) -> [f64; 2] {
        let x = p[0] - self.a[0];
        let y = self.flip * (p[1] - self.a[1]);
        [self.to0[0] + self.c * x - self.s * y, self.to0[1] + self.s * x + self.c * y]
    }
}

/// `rigidMap(before, after)`: the affine map of a move, turn or mirror (two corners not where they were), else None.
pub fn rigid_map(before: &[Vec<[f64; 2]>], after: &[Vec<[f64; 2]>]) -> Option<RigidMap> {
    let a = before.first()?;
    let b = after.first()?;
    if a.len() != b.len() || before.len() != after.len() || a.len() < 2 {
        return None;
    }
    let d = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
    if a.iter().zip(b).filter(|(p, q)| d(**p, **q) < 0.5).count() >= 2 {
        return None;
    }
    for flip in [1.0_f64, -1.0_f64] {
        let to: Vec<[f64; 2]> = if flip > 0.0 { b.clone() } else { b.iter().rev().copied().collect() };
        if to.len() < 2 {
            continue;
        }
        let u = [a[1][0] - a[0][0], a[1][1] - a[0][1]];
        let v = [to[1][0] - to[0][0], to[1][1] - to[0][1]];
        let lu = u[0].hypot(u[1]);
        if lu == 0.0 || (lu - v[0].hypot(v[1])).abs() > 0.5 {
            continue;
        }
        let ang = v[1].atan2(v[0]) - (flip * u[1]).atan2(u[0]);
        let map = RigidMap { a: a[0], to0: to[0], flip, c: ang.cos(), s: ang.sin() };
        if !a.iter().enumerate().all(|(i, p)| d(map.apply(*p), to[i]) < 1.0) {
            continue;
        }
        if !before
            .iter()
            .skip(1)
            .all(|r| after.iter().skip(1).any(|q| q.len() == r.len() && r.iter().all(|p| q.iter().any(|x| d(map.apply(*p), *x) < 1.0))))
        {
            continue;
        }
        return Some(map);
    }
    None
}

fn covering_z(w: &mut W<'_>, id: Id) -> R<f64> {
    let Some(lp) = w.must(id)?.a("ObjectPlacement").href() else { return Ok(f64::NAN) };
    let Some(ax) = w.must(lp)?.a("RelativePlacement").href() else { return Ok(f64::NAN) };
    let Some(pt) = w.must(ax)?.a("Location").href() else { return Ok(f64::NAN) };
    let coords = match w.must(pt)?.a("Coordinates") {
        JV::L(v) => v.clone(),
        _ => Vec::new(),
    };
    let z = coords.get(2).map(|c| c.val().number()).unwrap_or(f64::NAN);
    Ok(z * w.unit_mm)
}

/// `syncFloorFalls(w)`: after every change (inside the change's own undo step) → the number of finishes put right.
pub fn sync_floor_falls(w: &mut W<'_>) -> R<usize> {
    let list = read_falls(w, None)?;
    if list.is_empty() {
        return Ok(0);
    }
    let floors = read_drawn_floors(w, None)?;
    let mut n = 0usize;
    let mut seen: HashSet<String> = HashSet::new();
    for x in list {
        let floor = floors.iter().find(|f| f.guid == x.host);
        let Some(floor) = floor.filter(|_| !seen.contains(&x.host)) else {
            w.drop_product(&[x.id])?;
            n += 1;
            continue;
        };
        seen.insert(x.host.clone());
        let z = covering_z(w, x.id)?;
        let same_shape = x.shape == shape_text(w, &rings_of(floor));
        if same_shape && x.storey == floor.storey && (z - floor.offset).abs() < 0.05 {
            continue;
        }
        let mut drains = x.falls.drains.clone();
        let opening_pts: Vec<Vec<[f64; 2]>> = floor.openings.iter().map(|h| h.points.clone()).collect();
        if !same_shape {
            if let Some(map) = rigid_map(&rings_from(w, &x.shape), &rings_of(floor)) {
                drains = drains
                    .into_iter()
                    .map(|d| if d.point { Drain::point(map.apply(d.at)) } else { Drain::channel(map.apply(d.a), map.apply(d.b)) })
                    .collect();
            }
            drains.retain(|d| drain_on_floor(d, &floor.points, &opening_pts));
        }
        n += 1;
        if drains.is_empty() {
            w.drop_product(&[x.id])?;
            continue;
        }
        let falls = Falls { fall: x.falls.fall, least: x.falls.least, limit: x.falls.limit, grid: x.falls.grid, drains };
        if x.storey != floor.storey {
            w.drop_product(&[x.id])?;
            write_finish(w, floor, &falls, None, &x.guid)?;
        } else {
            write_finish(w, floor, &falls, Some(x.id), &x.guid)?;
        }
    }
    Ok(n)
}

/// `drainText` / `drainsOf` round trip for tests and callers (the text written in `CadCraft_FloorFalls.Drains`).
pub fn drains_text(w: &W<'_>, drains: &[Drain]) -> String {
    drain_text(w, drains)
}

/// `drainsOf` for tests and callers.
pub fn parse_drains(w: &W<'_>, text: Option<&str>) -> Vec<Drain> {
    drains_of(w, text)
}

/// `sval` of an optional JSON value (helper for callers).
pub fn text_of(v: Option<&J>) -> String {
    sval(v)
}

/// A JSON string value.
pub fn sj(s: &str) -> J {
    jstr(s)
}

/// `ringsFrom` for tests and callers.
pub fn rings_from_text(w: &W<'_>, text: &str) -> Vec<Vec<[f64; 2]>> {
    rings_from(w, text)
}

/// `shapeText` of a floor's rings for tests and callers.
pub fn shape_text_of(w: &W<'_>, floor: &DrawnFloor) -> String {
    shape_text(w, &rings_of(floor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use serde_json::json;
    use std::sync::Arc;

    fn open_house() -> Editor {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap()
    }

    fn write_floor(w: &mut W<'_>, storey: Id, points: &[[f64; 2]], offset: f64, opening: Option<&[[f64; 2]]>) -> Id {
        let g = w.gid(None);
        let oh = w.owner_history();
        let nm = w.l("Floor");
        let st = w.must(storey).unwrap();
        let lp = w.place_at(st.a("ObjectPlacement").href(), 0.0, 0.0, 0.0, 0.0).unwrap();
        let id =
            w.make("IFCSLAB", vec![w.gid_jv(&g), oh, nm.clone(), JV::Null, nm, JV::H(lp), JV::Null, JV::Null, JV::e("FLOOR")]).unwrap();
        w.note_guid(&g, id);
        w.contain(id, storey).unwrap();
        let unit = w.unit_mm;
        let pts_u: Vec<[f64; 2]> = points.iter().map(|p| [p[0] / unit, p[1] / unit]).collect();
        w.upsert_pset(
            id,
            "CadCraft_DrawnFloor",
            &[
                row("Points", "IFCTEXT", P::s(&crate::model_floors::pts_text(&pts_u))),
                row("Kind", "IFCLABEL", P::s("wood")),
                row("Use", "IFCLABEL", P::s("floor")),
                row("Thickness", "IFCPOSITIVELENGTHMEASURE", P::Num(200.0 / unit)),
                row("Offset", "IFCLENGTHMEASURE", P::Num(offset / unit)),
            ],
        )
        .unwrap();
        if let Some(op) = opening {
            let og = w.gid(None);
            let oh = w.owner_history();
            let onm = w.l("Floor opening");
            let fl = w.must(id).unwrap();
            let ax = w.axis3(0.0, 0.0, 0.0, 0.0).unwrap();
            let opl = w.make("IFCLOCALPLACEMENT", vec![JV::H(fl.a("ObjectPlacement").href().unwrap()), JV::H(ax)]).unwrap();
            let oid = w
                .make(
                    "IFCOPENINGELEMENT",
                    vec![w.gid_jv(&og), oh, onm, JV::Null, JV::Null, JV::H(opl), JV::Null, JV::Null, JV::e("OPENING")],
                )
                .unwrap();
            let pts_o: Vec<[f64; 2]> = op.iter().map(|p| [p[0] / unit, p[1] / unit]).collect();
            w.upsert_pset(oid, "CadCraft_FloorOpening", &[row("Points", "IFCTEXT", P::s(&crate::model_floors::pts_text(&pts_o)))]).unwrap();
            let rg = w.guid();
            let roh = w.owner_history();
            w.make("IFCRELVOIDSELEMENT", vec![rg, roh, JV::Null, JV::Null, JV::H(id), JV::H(oid)]).unwrap();
        }
        id
    }

    #[test]
    fn rigid_map_matches_the_js_oracle() {
        let o: J = serde_json::from_str(include_str!("floor_falls_model_oracle.json")).unwrap();
        let rings = |v: &J| -> Vec<Vec<[f64; 2]>> {
            v.as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    r.as_array()
                        .unwrap()
                        .iter()
                        .map(|p| {
                            let a = p.as_array().unwrap();
                            [a[0].as_f64().unwrap(), a[1].as_f64().unwrap()]
                        })
                        .collect()
                })
                .collect()
        };
        let sample = [[1000.0, 1000.0], [2000.0, 1500.0]];
        for c in o.as_array().unwrap() {
            let before = rings(&c["before"]);
            let after = rings(&c["after"]);
            let map = rigid_map(&before, &after);
            let got = match map {
                None => J::Null,
                Some(m) => J::Array(
                    sample
                        .iter()
                        .map(|p| {
                            let q = m.apply(*p);
                            json!([round_d(q[0], 3), round_d(q[1], 3)])
                        })
                        .collect(),
                ),
            };
            let want = &c["map"];
            let ok = match (want.as_array(), &got) {
                (Some(w), J::Array(g)) => {
                    w.len() == g.len()
                        && w.iter().zip(g).all(|(a, b)| {
                            let wa = a.as_array().unwrap();
                            let gb = b.as_array().unwrap();
                            (wa[0].as_f64().unwrap() - gb[0].as_f64().unwrap()).abs() < 0.01
                                && (wa[1].as_f64().unwrap() - gb[1].as_f64().unwrap()).abs() < 0.01
                        })
                }
                (None, J::Null) => true,
                _ => false,
            };
            assert!(ok, "case {}: got {:?} want {:?}", c["name"], got, want);
        }
    }

    #[test]
    fn floor_falls_model_round_trip() {
        let mut ed = open_house();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            let storey = w.api.ids("IFCBUILDINGSTOREY", false)[0];
            let sq = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
            let hole = [[1000.0, 1000.0], [2000.0, 1000.0], [2000.0, 2000.0], [1000.0, 2000.0]];
            w.begin();
            assert!(read_falls(&mut w, None).unwrap().is_empty());
            let fid = write_floor(&mut w, storey, &sq, 250.0, Some(&hole));
            let floors = read_drawn_floors(&mut w, None).unwrap();
            let fl = floors.iter().find(|f| f.id == fid).unwrap();
            assert_eq!((fl.kind.as_str(), fl.use_.as_str(), fl.openings.len()), ("wood", "floor", 1));
            assert!((fl.area - 12_000_000.0).abs() < 1.0);
            let guid = fl.guid.clone();
            assert_eq!(set_falls(&mut w, "nope", Some(&json!({"drains": []}))).unwrap_err(), "model.err.fl.none");
            assert_eq!(set_falls(&mut w, &guid, Some(&json!({"drains": []}))).unwrap()["id"].as_f64(), Some(fid));
            assert!(read_falls(&mut w, None).unwrap().is_empty());
            // a fall out of range / a least out of range / too many drains
            let bad = json!({"fall": 0.5, "drains": [{"kind": "point", "at": [2000, 1500]}]});
            assert_eq!(set_falls(&mut w, &guid, Some(&bad)).unwrap_err(), "model.err.falls.fall");
            let bad = json!({"least": 1, "drains": [{"kind": "point", "at": [2000, 1500]}]});
            assert_eq!(set_falls(&mut w, &guid, Some(&bad)).unwrap_err(), "model.err.falls.least");
            let many: Vec<J> = (0..13).map(|_| json!({"kind": "point", "at": [2000, 1500]})).collect();
            assert_eq!(set_falls(&mut w, &guid, Some(&json!({"drains": many}))).unwrap_err(), "model.err.falls.many");
            // a drain in the opening is refused; a limit out of range says .limit
            let off = json!({"drains": [{"kind": "point", "at": [1500, 1500]}]});
            assert_eq!(set_falls(&mut w, &guid, Some(&off)).unwrap_err(), "model.err.falls.drain");
            let badlim = json!({"limit": 0.5, "drains": [{"kind": "point", "at": [500, 500]}]});
            assert_eq!(set_falls(&mut w, &guid, Some(&badlim)).unwrap_err(), "model.err.falls.limit");
            // a point drain and a channel on the floor
            let drains = json!({"fall": 0.0125, "least": 20, "limit": 100, "grid": 200,
                "drains": [{"kind": "point", "at": [3000, 2000]}, {"kind": "channel", "a": [2500, 500], "b": [3500, 500]}]});
            let r = set_falls(&mut w, &guid, Some(&drains)).unwrap();
            assert_eq!(r["ids"].as_array().and_then(|a| a.first()).and_then(|v| v.as_f64()), Some(fid));
            let list = read_falls(&mut w, None).unwrap();
            assert_eq!(list.len(), 1);
            let f = &list[0];
            assert_eq!(f.host, guid);
            assert_eq!((f.falls.fall, f.falls.least, f.falls.limit, f.falls.grid), (0.0125, 20.0, 100.0, 200.0));
            assert_eq!(f.falls.drains.len(), 2);
            assert!(f.falls.drains[0].point && (f.falls.drains[0].at[0] - 3000.0).abs() < 1e-6);
            assert!(!f.falls.drains[1].point);
            // the covering element: placement at the floor top, FLOORING, pset + mesh + QTO
            let cov = w.must(f.id).unwrap();
            assert_eq!(cov.class.to_ascii_uppercase(), "IFCCOVERING");
            assert_eq!(cov.a("PredefinedType").val().string().to_uppercase(), "FLOORING");
            assert!((covering_z(&mut w, f.id).unwrap() - 250.0).abs() < 1e-6);
            let ps = w.read_pset(f.id, FALLS_PSET).unwrap().unwrap();
            assert_eq!(ps.get("Host").unwrap().string(), guid);
            assert_eq!(ps.get("HostShape").unwrap().string(), shape_text_of(&w, fl));
            assert_eq!(parse_drains(&w, ps.get("Drains").map(|p| p.string()).as_deref()).len(), 2);
            let fs = w.must(f.id).unwrap();
            assert!(fs.a("Representation").href().is_some());
            // a pinned floor refuses the change
            w.upsert_pset(fid, "CadCraft_Pin", &[row("Pinned", "IFCBOOLEAN", P::Bool(true))]).unwrap();
            assert_eq!(set_falls(&mut w, &guid, None).unwrap_err(), "model.pin.err");
            w.upsert_pset(fid, "CadCraft_Pin", &[row("Pinned", "IFCBOOLEAN", P::Bool(false))]).unwrap();
            // moving the floor (with its opening) moves its drains with it (rigid map), and sync rewrites the finish
            let moved: Vec<[f64; 2]> = sq.iter().map(|p| [p[0] + 500.0, p[1] + 200.0]).collect();
            let moved_hole: Vec<[f64; 2]> = hole.iter().map(|p| [p[0] + 500.0, p[1] + 200.0]).collect();
            let unit = w.unit_mm;
            let pts_u: Vec<[f64; 2]> = moved.iter().map(|p| [p[0] / unit, p[1] / unit]).collect();
            w.upsert_pset(
                fid,
                "CadCraft_DrawnFloor",
                &[
                    row("Points", "IFCTEXT", P::s(&crate::model_floors::pts_text(&pts_u))),
                    row("Kind", "IFCLABEL", P::s("wood")),
                    row("Use", "IFCLABEL", P::s("floor")),
                    row("Thickness", "IFCPOSITIVELENGTHMEASURE", P::Num(200.0 / unit)),
                    row("Offset", "IFCLENGTHMEASURE", P::Num(250.0 / unit)),
                ],
            )
            .unwrap();
            let oid = read_drawn_floors(&mut w, None).unwrap().into_iter().find(|f| f.id == fid).unwrap().openings[0].id;
            let ho_u: Vec<[f64; 2]> = moved_hole.iter().map(|p| [p[0] / unit, p[1] / unit]).collect();
            w.upsert_pset(oid, "CadCraft_FloorOpening", &[row("Points", "IFCTEXT", P::s(&crate::model_floors::pts_text(&ho_u)))]).unwrap();
            let n = sync_floor_falls(&mut w).unwrap();
            assert_eq!(n, 1);
            let list = read_falls(&mut w, None).unwrap();
            assert_eq!(list.len(), 1);
            let d0 = &list[0].falls.drains[0];
            assert!((d0.at[0] - 3500.0).abs() < 1e-6 && (d0.at[1] - 2200.0).abs() < 1e-6, "drain moved to {:?}", d0.at);
            assert!((list[0].falls.drains[1].a[0] - 3000.0).abs() < 1e-6 && (list[0].falls.drains[1].b[0] - 4000.0).abs() < 1e-6);
            // reshaping the floor leaves every drain off it: the finish goes
            let reshaped = [[500.0, 200.0], [2500.0, 200.0], [2500.0, 3200.0], [500.0, 3200.0]];
            let pts_u: Vec<[f64; 2]> = reshaped.iter().map(|p| [p[0] / unit, p[1] / unit]).collect();
            w.upsert_pset(
                fid,
                "CadCraft_DrawnFloor",
                &[
                    row("Points", "IFCTEXT", P::s(&crate::model_floors::pts_text(&pts_u))),
                    row("Kind", "IFCLABEL", P::s("wood")),
                    row("Use", "IFCLABEL", P::s("floor")),
                    row("Thickness", "IFCPOSITIVELENGTHMEASURE", P::Num(200.0 / unit)),
                    row("Offset", "IFCLENGTHMEASURE", P::Num(250.0 / unit)),
                ],
            )
            .unwrap();
            let n = sync_floor_falls(&mut w).unwrap();
            assert_eq!(n, 1);
            assert!(read_falls(&mut w, None).unwrap().is_empty());
            // set, remove, set again; a deleted floor takes its finish along
            let drains = json!({"fall": 0.0125, "least": 20, "limit": 100, "grid": 200, "drains": [{"kind": "point", "at": [1200, 1200]}]});
            set_falls(&mut w, &guid, Some(&drains)).unwrap();
            assert_eq!(read_falls(&mut w, None).unwrap().len(), 1);
            set_falls(&mut w, &guid, None).unwrap();
            assert!(read_falls(&mut w, None).unwrap().is_empty());
            set_falls(&mut w, &guid, Some(&drains)).unwrap();
            assert_eq!(read_falls(&mut w, None).unwrap().len(), 1);
            w.drop_product(&[fid]).unwrap();
            assert_eq!(sync_floor_falls(&mut w).unwrap(), 1);
            assert!(read_falls(&mut w, None).unwrap().is_empty());
        }
    }
}
