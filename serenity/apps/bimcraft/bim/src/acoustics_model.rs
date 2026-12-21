//! acoustics-model.js (rooms half) — acoustics.js on a BimCraft model (0.8 EG.49, session bim-sim_PART_2): each room
//! (the walls' inner outline) as a box of its floor area and the height of the lowest wall on its level (or the
//! ceiling's height when a ceiling is drawn in it): floor, ceiling and the walls' area less the doors and windows in
//! them, finishes picked per room (the model's floor/ceiling/walls read first, the person's pick wins, the default
//! otherwise), people and furniture sabins, and acoustics.js `reverb()` for each room. No DOM (the JavaScript 0.14.0
//! `app/acoustics-model.js`). Open: `acousticsGeometry` (simplify.js `roomModel`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use serde_json::{Map, Value as J};

use crate::api::R;
use crate::arch_rooms::in_poly;
use crate::ctx_acoustics::{Env, Extra, PERSON_ABSORPTION, Reverb, Room, Surface, furnishing_for, material, reverb};
use crate::draw::levels::Level;
use crate::draw::openings::read_openings;
use crate::draw::slabs::read_derived;
use crate::draw::walls::{read_walls, wall_height, wall_type};
use crate::draw::writer::W;
use crate::js::{num_str, round, str_num};
use crate::people_model::named_rooms;

/// The model's material names (project-materials.js) → absorption keys; anything else is not a finish.
pub const MODEL_FINISH: [(&str, &str); 7] = [
    ("gypsum", "gypsum"),
    ("plaster", "plaster"),
    ("render", "plaster"),
    ("brick", "brick"),
    ("cmu", "concrete"),
    ("block", "concrete"),
    ("concrete", "concrete"),
];
pub const DEFAULT_FINISHES: [(&str, &str); 3] = [("floor", "wood-floor"), ("wall", "gypsum"), ("ceiling", "ceiling-board")];
const CEILING_PATTERNS: [&str; 6] = ["", "600x600", "600x1200", "2x2", "2x4", "custom"];

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { crate::js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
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
fn truthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(J::String(s)) => !s.is_empty(),
        _ => true,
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

fn ring_dist(poly: &[[f64; 2]], x: f64, y: f64) -> f64 {
    let mut d = f64::INFINITY;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let l2 = dx * dx + dy * dy;
        let t = if l2 != 0.0 { (((x - a[0]) * dx + (y - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        d = d.min((x - a[0] - dx * t).hypot(y - a[1] - dy * t));
    }
    d
}

fn perimeter(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    for i in 0..p.len() {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        s += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    s
}

fn seg_dist(x: f64, y: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    let t = if l2 != 0.0 { (((x - a[0]) * dx + (y - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (x - a[0] - dx * t).hypot(y - a[1] - dy * t)
}

/// The finish a wall shows to a room, from its type's layers (exterior first): the last layer's material when known.
fn wall_finish(wall: &crate::draw::walls::Wall) -> Option<&'static str> {
    let ty = wall_type(&wall.type_key)?;
    let last = ty.layers.last()?;
    MODEL_FINISH.iter().find(|(m, _)| *m == last.mat).map(|(_, k)| *k)
}

/// Furniture in the model: [{ name, storey, x, y }] in the storey's plan (mm), from IfcFurniture and IfcFurnishingElement.
pub fn furnishings(w: &mut W<'_>) -> R<Vec<J>> {
    let mut out = Vec::new();
    let so = w.storey_of()?;
    for cls in ["IFCFURNITURE", "IFCFURNISHINGELEMENT"] {
        for id in w.ids(cls) {
            let storey = so.get(&cc_io_ifc::model::id_key(id)).copied();
            let Some(line) = w.line(id)? else { continue };
            let st = match storey {
                Some(s) => w.line(s)?,
                None => None,
            };
            let Some(st) = st else { continue };
            let (Some(st_lp), Some(lp)) = (st.a("ObjectPlacement").href(), line.a("ObjectPlacement").href()) else { continue };
            let Ok(m) = w.rel_matrix(st_lp, lp) else { continue };
            let name = {
                let n = line.a("Name").text_or_empty();
                if !n.is_empty() { n } else { line.a("ObjectType").text_or_empty() }
            };
            let mut o = Map::new();
            o.insert("id".into(), jnum(id));
            o.insert("name".into(), jstr(&name));
            o.insert("storey".into(), storey.map_or(J::Null, jnum));
            o.insert("x".into(), jnum(m[12]));
            o.insert("y".into(), jnum(m[13]));
            out.push(J::Object(o));
        }
    }
    Ok(out)
}

/// The JS `reverb()` result shape of a `Reverb` (ok) or its failure.
fn reverb_json(r: &Reverb) -> J {
    let mut o = Map::new();
    o.insert("ok".into(), J::Bool(r.ok));
    if let Some(reason) = r.reason {
        o.insert("reason".into(), jstr(reason));
    }
    if let Some(key) = &r.key {
        o.insert("key".into(), jstr(key));
    }
    let notes: Vec<J> = r
        .notes
        .iter()
        .map(|n| {
            let mut m = Map::new();
            m.insert("key".into(), jstr(n.key));
            if let Some((k, v)) = n.var {
                m.insert(k.to_string(), jnum(v));
            }
            J::Object(m)
        })
        .collect();
    o.insert("notes".into(), J::Array(notes));
    if !r.ok {
        return J::Object(o);
    }
    let bands: Vec<J> = r
        .bands
        .iter()
        .map(|b| {
            let mut m = Map::new();
            m.insert("f".into(), jnum(b.f));
            m.insert("A".into(), jnum(b.a));
            m.insert("alpha".into(), jnum(b.alpha));
            m.insert("air".into(), jnum(b.air));
            m.insert("sabine".into(), jnum(b.sabine));
            m.insert("eyring".into(), jnum(b.eyring));
            m.insert("T".into(), jnum(b.t));
            J::Object(m)
        })
        .collect();
    let mut mid = Map::new();
    mid.insert("sabine".into(), jnum(r.mid.sabine));
    mid.insert("eyring".into(), jnum(r.mid.eyring));
    mid.insert("T".into(), jnum(r.mid.t));
    o.insert("volume".into(), jnum(r.volume));
    o.insert("area".into(), jnum(r.area));
    o.insert("bands".into(), J::Array(bands));
    o.insert("mean".into(), jnum(r.mean));
    o.insert("mid".into(), J::Object(mid));
    o.insert("meanFreePath".into(), jnum(r.mean_free_path));
    o.insert("dims".into(), jnum(r.dims));
    J::Object(o)
}

fn env_of(settings: &J) -> Env {
    let mut env = Env::default();
    if let Some(e) = settings.get("env").and_then(J::as_object) {
        if let Some(v) = e.get("T") {
            env.t = js_number(Some(v));
        }
        if let Some(v) = e.get("RH") {
            env.rh = js_number(Some(v));
        }
        if let Some(v) = e.get("p") {
            env.p = js_number(Some(v));
        }
        if let Some(v) = e.get("air") {
            env.air = truthy(Some(v));
        }
    }
    env
}

fn surface_json(name: &str, key: &str, area: f64) -> J {
    let mut m = Map::new();
    m.insert("name".into(), jstr(name));
    m.insert("key".into(), jstr(key));
    m.insert("area_m2".into(), jnum(area));
    J::Object(m)
}

/// `acousticsRooms(ed, settings)` → one JSON record per room:
/// `{ id, name, level, levelName, area_m2, height_m, volume_m3, finishSource, people, at, poly, set, spec, surfaces,
///    res, box, edges, openings }`.
pub fn acoustics_rooms(w: &mut W<'_>, settings: &J) -> R<Vec<J>> {
    let (levels, rooms) = named_rooms(w)?;
    let walls = read_walls(w, None)?;
    let ops = read_openings(w, None, &walls)?;
    let derived = read_derived(w)?;
    let ceilings = derived.ceilings.clone();
    let from_model = !matches!(settings.get("fromModel"), Some(J::Bool(false)));
    let defaults_only = truthy(settings.get("defaultsOnly"));
    let floors = if from_model { derived.floors.clone() } else { Vec::new() };
    // ceiling patterns (the ceiling's CadCraft_Ceiling Pattern, when valid)
    let mut ceil_patterns: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
    for c in &ceilings {
        if let Some(ps) = w.read_pset(c.id, "CadCraft_Ceiling")? {
            let pat = ps.get("Pattern").map(|p| if p.truthy() { p.string() } else { String::new() }).unwrap_or_default();
            if CEILING_PATTERNS.contains(&pat.as_str()) {
                ceil_patterns.insert(cc_io_ifc::model::id_key(c.id), pat);
            }
        }
    }
    let things: Vec<J> = if matches!(settings.get("furnishings"), Some(J::Bool(false))) { Vec::new() } else { furnishings(w)? };
    // the defaults merged with the person's defaults
    let mut finish: Vec<(&str, String)> = DEFAULT_FINISHES.iter().map(|(k, v)| (*k, v.to_string())).collect();
    if let Some(d) = settings.get("defaults").and_then(J::as_object) {
        for k in ["floor", "wall", "ceiling"] {
            if let Some(v) = d.get(k) {
                if let Some(slot) = finish.iter_mut().find(|(x, _)| *x == k) {
                    slot.1 = sval(Some(v));
                }
            }
        }
    }
    let mut out = Vec::new();
    for r in &rooms {
        let Some(lv) = levels.iter().find(|l: &&Level| l.guid.as_deref() == Some(r.level.as_str())) else { continue };
        let mine: Vec<&crate::draw::walls::Wall> = walls.iter().filter(|x| x.storey == Some(lv.id)).collect();
        let ceil = ceilings.iter().find(|c| {
            c.storey == Some(lv.id)
                && c.seed[0].is_finite()
                && c.seed[1].is_finite()
                && in_poly(c.seed[0], c.seed[1], &r.poly)
                && c.height > 1500.0
        });
        let hmm = match ceil {
            Some(c) => c.height,
            None => {
                if !mine.is_empty() {
                    mine.iter()
                        .map(|x| {
                            let base = levels.iter().find(|l| Some(l.id) == x.storey);
                            wall_height(x, &levels, base)
                        })
                        .fold(f64::INFINITY, f64::min)
                } else if lv.height != 0.0 && !lv.height.is_nan() {
                    lv.height
                } else {
                    2700.0
                }
            }
        };
        let h = hmm / 1000.0;
        let mine2 = settings.get("rooms").and_then(|m| m.get(&r.id)).cloned().unwrap_or(J::Null);
        let mut set: Map<String, J> = Map::new();
        for (k, v) in &finish {
            set.insert((*k).to_string(), jstr(v));
        }
        let mut src = Map::new();
        for k in ["floor", "wall", "ceiling"] {
            src.insert(k.into(), jstr("default"));
        }
        if from_model {
            let fl = floors
                .iter()
                .find(|f| {
                    f.storey == Some(lv.id) && f.seed[0].is_finite() && f.seed[1].is_finite() && in_poly(f.seed[0], f.seed[1], &r.poly)
                })
                .or_else(|| floors.iter().find(|f| f.storey == Some(lv.id) && f.mode == "building"));
            if let Some(fl) = fl.filter(|_| !defaults_only) {
                let kind = if fl.kind == "concrete" { "concrete" } else { "wood-floor" };
                set.insert("floor".into(), jstr(kind));
                src.insert("floor".into(), jstr("model"));
            }
            if let Some(c) = ceil {
                let pat = ceil_patterns.get(&cc_io_ifc::model::id_key(c.id)).cloned().unwrap_or_default();
                let key = if pat.is_empty() { "ceiling-board" } else { "ceiling-tile" };
                set.insert("ceiling".into(), jstr(key));
                src.insert("ceiling".into(), jstr("model"));
            }
        }
        for k in ["floor", "wall", "ceiling"] {
            if let Some(v) = mine2.get(k).filter(|v| truthy(Some(v))) {
                let s = match v {
                    J::String(s) => s.clone(),
                    other => sval(Some(other)),
                };
                set.insert(k.into(), jstr(&s));
                src.insert(k.into(), jstr("picked"));
            }
        }
        let set_wall = sval(set.get("wall"));
        let set_floor = sval(set.get("floor"));
        let set_ceiling = sval(set.get("ceiling"));
        let floor_area = r.area_m2;
        let per = perimeter(&r.poly) / 1000.0;
        let mut glass = 0.0;
        let mut door = 0.0;
        let mut openings: Vec<J> = Vec::new();
        for o in &ops {
            let Some(wall) = walls.iter().find(|x| x.guid == o.wall_guid) else { continue };
            if wall.storey != Some(lv.id) {
                continue;
            }
            let t = (o.offset + o.width / 2.0) / wall.len.max(1.0);
            let x = wall.a[0] + (wall.b[0] - wall.a[0]) * t;
            let y = wall.a[1] + (wall.b[1] - wall.a[1]) * t;
            if ring_dist(&r.poly, x, y) > wall.t / 2.0 + 60.0 {
                continue;
            }
            let a = (o.width / 1000.0) * (o.height / 1000.0);
            let is_window = !o.door;
            if is_window {
                glass += a;
            } else {
                door += a;
            }
            let mut m = Map::new();
            m.insert("at".into(), J::Array(vec![jnum(x), jnum(y)]));
            m.insert("width".into(), jnum(o.width));
            m.insert("height".into(), jnum(o.height));
            let sill = if o.sill.is_finite() { o.sill } else { 0.0 };
            m.insert("sill".into(), jnum(sill));
            m.insert("key".into(), jstr(if is_window { "glass" } else { "door" }));
            openings.push(J::Object(m));
        }
        // each edge of the room is the wall that stands along it; its inside layer is the finish
        let mut wall_area: Vec<(String, f64)> = Vec::new();
        let add_area = |key: &str, a: f64, wall_area: &mut Vec<(String, f64)>| {
            if let Some(e) = wall_area.iter_mut().find(|(k, _)| k == key) {
                e.1 += a;
            } else {
                wall_area.push((key.to_string(), a));
            }
        };
        let mut edges: Vec<String> = r.poly.iter().map(|_| set_wall.clone()).collect();
        if from_model && !mine2.get("wall").is_some_and(|v| truthy(Some(v))) {
            for i in 0..r.poly.len() {
                let p0 = r.poly[i];
                let p1 = r.poly[(i + 1) % r.poly.len()];
                let mx = (p0[0] + p1[0]) / 2.0;
                let my = (p0[1] + p1[1]) / 2.0;
                let len = (p1[0] - p0[0]).hypot(p1[1] - p0[1]) / 1000.0;
                let mut best: Option<&crate::draw::walls::Wall> = None;
                let mut bd = f64::INFINITY;
                for wl in &mine {
                    let d = seg_dist(mx, my, wl.a, wl.b);
                    if d < bd && d <= wl.t / 2.0 + 80.0 {
                        bd = d;
                        best = Some(wl);
                    }
                }
                let key = best.and_then(wall_finish).map(str::to_string).unwrap_or_else(|| set_wall.clone());
                add_area(&key, len * h, &mut wall_area);
                if let Some(slot) = edges.get_mut(i) {
                    *slot = key;
                }
            }
            if wall_area.iter().any(|(k, _)| *k != finish[1].1) || wall_area.len() > 1 {
                src.insert("wall".into(), jstr("model"));
            }
        } else {
            add_area(&set_wall, per * h, &mut wall_area);
        }
        let gross_walls: f64 = wall_area.iter().map(|(_, v)| *v).sum();
        let net_walls = (gross_walls - glass - door).max(0.0);
        let keep = if gross_walls > 0.0 { net_walls / gross_walls } else { 0.0 };
        let mut surfaces: Vec<J> = vec![surface_json("floor", &set_floor, floor_area), surface_json("ceiling", &set_ceiling, floor_area)];
        let mut surf_keys: Vec<(String, String, f64)> = Vec::new();
        surf_keys.push(("floor".into(), set_floor.clone(), floor_area));
        surf_keys.push(("ceiling".into(), set_ceiling.clone(), floor_area));
        let wkeys = wall_area.clone();
        let multi = wkeys.len() > 1;
        for (key, a2) in &wkeys {
            let nm = if multi { format!("walls:{key}") } else { "walls".to_string() };
            surfaces.push(surface_json(&nm, key, a2 * keep));
            surf_keys.push((nm, key.clone(), a2 * keep));
        }
        if glass > 0.0 {
            surfaces.push(surface_json("windows", "glass", glass));
            surf_keys.push(("windows".into(), "glass".into(), glass));
        }
        if door > 0.0 {
            surfaces.push(surface_json("doors", "door", door));
            surf_keys.push(("doors".into(), "door".into(), door));
        }
        // people and furniture: sabins added to the room
        let mut extra: Vec<J> = mine2.get("extra").and_then(J::as_array).cloned().unwrap_or_default();
        let people_raw = match mine2.get("people") {
            Some(v) if !v.is_null() => v.clone(),
            _ => settings.get("people").and_then(|p| p.get(&r.id)).cloned().unwrap_or_else(|| J::from(0)),
        };
        let people_f = js_number(Some(&people_raw));
        let people = if people_f.is_finite() { people_f.floor().max(0.0) } else { 0.0 };
        if people > 0.0 {
            let mut em = Map::new();
            em.insert("name".into(), jstr("people"));
            em.insert("n".into(), jnum(people));
            em.insert("a".into(), J::Array(PERSON_ABSORPTION.iter().map(|v| jnum(v * people)).collect()));
            extra.push(J::Object(em));
        }
        let pieces: Vec<&J> = things
            .iter()
            .filter(|f| {
                f.get("storey").and_then(J::as_f64) == Some(lv.id) && in_poly(js_number(f.get("x")), js_number(f.get("y")), &r.poly)
            })
            .collect();
        if !pieces.is_empty() {
            let mut sum = [0.0_f64; 6];
            let mut n = 0usize;
            for f in &pieces {
                let name = sval(f.get("name"));
                if let Some(k) = furnishing_for(&name) {
                    n += 1;
                    for i in 0..6 {
                        sum[i] += k.a[i];
                    }
                }
            }
            if n > 0 {
                let mut em = Map::new();
                em.insert("name".into(), jstr("furniture"));
                em.insert("n".into(), jnum(n as f64));
                em.insert("a".into(), J::Array(sum.iter().map(|v| jnum(*v)).collect()));
                extra.push(J::Object(em));
            }
        }
        let xs: Vec<f64> = r.poly.iter().map(|p| p[0]).collect();
        let ys: Vec<f64> = r.poly.iter().map(|p| p[1]).collect();
        let (minx, maxx) = (xs.iter().cloned().fold(f64::INFINITY, f64::min), xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        let (miny, maxy) = (ys.iter().cloned().fold(f64::INFINITY, f64::min), ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        let mut dims = [(maxx - minx) / 1000.0, (maxy - miny) / 1000.0, h];
        dims.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let aspect = dims[2] / dims[0].max(0.1);
        let mut spec = Map::new();
        spec.insert("volume_m3".into(), jnum(floor_area * h));
        spec.insert("surfaces".into(), J::Array(surfaces.clone()));
        spec.insert("extra".into(), J::Array(extra.clone()));
        spec.insert("aspect".into(), jnum(aspect));
        spec.insert("uneven".into(), J::Bool(false));
        let unknown = surf_keys.iter().find(|(_, key, _)| material(key).is_none());
        let res = match unknown {
            Some((_, key, _)) => {
                let mut m = Map::new();
                m.insert("ok".into(), J::Bool(false));
                m.insert("reason".into(), jstr("nomaterial"));
                m.insert("key".into(), jstr(key));
                J::Object(m)
            }
            None => {
                let rsurf: Vec<Surface> = surf_keys
                    .iter()
                    .map(|(name, key, area)| Surface { key: Some(key.clone()), name: Some(name.clone()), area_m2: *area, alpha: None })
                    .collect();
                let rextra: Vec<Extra> = extra
                    .iter()
                    .map(|e| {
                        let mut a = [0.0_f64; 6];
                        if let Some(arr) = e.get("a").and_then(J::as_array) {
                            for (i, v) in arr.iter().take(6).enumerate() {
                                a[i] = js_number(Some(v));
                            }
                        }
                        Extra { name: e.get("name").and_then(J::as_str).map(str::to_string), a }
                    })
                    .collect();
                let room = Room { volume_m3: floor_area * h, surfaces: rsurf, extra: rextra, aspect, uneven: false };
                reverb_json(&reverb(&room, &env_of(settings)))
            }
        };
        let at_source =
            if r.centroid[0].is_finite() && r.centroid[1].is_finite() { r.centroid } else { [(minx + maxx) / 2.0, (miny + maxy) / 2.0] };
        let mut boxm = Map::new();
        boxm.insert("lx".into(), jnum((maxx - minx) / 1000.0));
        boxm.insert("ly".into(), jnum((maxy - miny) / 1000.0));
        boxm.insert("h".into(), jnum(h));
        let mut o = Map::new();
        o.insert("id".into(), jstr(&r.id));
        o.insert("name".into(), jstr(&r.name));
        o.insert("level".into(), jstr(&r.level));
        o.insert("levelName".into(), jstr(&r.level_name));
        o.insert("area_m2".into(), jnum(round(floor_area * 100.0) / 100.0));
        o.insert("height_m".into(), jnum(round(h * 100.0) / 100.0));
        o.insert("volume_m3".into(), jnum(round(floor_area * h * 10.0) / 10.0));
        o.insert("finishSource".into(), J::Object(src));
        o.insert("people".into(), jnum(people));
        o.insert("at".into(), J::Array(at_source.iter().map(|v| jnum(round(*v))).collect()));
        o.insert("poly".into(), J::Array(r.poly.iter().map(|p| J::Array(vec![jnum(p[0]), jnum(p[1])])).collect()));
        o.insert("set".into(), J::Object(set));
        o.insert("spec".into(), J::Object(spec));
        o.insert("surfaces".into(), J::Array(surfaces));
        o.insert("res".into(), res);
        o.insert("box".into(), J::Object(boxm));
        o.insert("edges".into(), J::Array(edges.iter().map(|e| jstr(e)).collect()));
        o.insert("openings".into(), J::Array(openings));
        out.push(J::Object(o));
    }
    Ok(out)
}

/// `DEFAULT_FINISHES` as the JSON object callers pass.
pub fn default_finishes_json() -> J {
    let mut m = Map::new();
    for (k, v) in DEFAULT_FINISHES {
        m.insert(k.to_string(), jstr(v));
    }
    J::Object(m)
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

    #[test]
    fn acoustics_rooms_on_the_house() {
        let mut ed = open_house();
        let mut w = W::new(&mut ed.api).unwrap();
        let (_, named) = named_rooms(&mut w).unwrap();
        assert!(!named.is_empty());
        let rooms = acoustics_rooms(&mut w, &json!({})).unwrap();
        assert_eq!(rooms.len(), named.len());
        for (room, nr) in rooms.iter().zip(&named) {
            assert_eq!(room["id"], json!(nr.id));
            assert_eq!(room["name"], json!(nr.name));
            assert_eq!(room["level"], json!(nr.level));
            assert_eq!(room["levelName"], json!(nr.level_name));
            assert_eq!(room["area_m2"].as_f64(), Some(round(nr.area_m2 * 100.0) / 100.0));
            let h = room["height_m"].as_f64().unwrap();
            assert!((1.0..=20.0).contains(&h), "height of {} is {h}", nr.id);
            assert_eq!(room["box"]["h"].as_f64(), Some(h));
            assert_eq!(room["finishSource"]["floor"], json!("default"));
            assert_eq!(room["set"]["floor"], json!("wood-floor"));
            assert_eq!(room["set"]["wall"], json!("gypsum"));
            assert_eq!(room["set"]["ceiling"], json!("ceiling-board"));
            assert_eq!(room["edges"].as_array().map(|a| a.len()), Some(nr.poly.len()));
            assert_eq!(room["poly"].as_array().map(|a| a.len()), Some(nr.poly.len()));
            let surfaces = room["surfaces"].as_array().unwrap();
            assert_eq!(surfaces[0]["name"], json!("floor"));
            assert_eq!(surfaces[1]["name"], json!("ceiling"));
            assert_eq!(surfaces[0]["area_m2"].as_f64(), Some(nr.area_m2));
            // the result is the reverb of the room's spec
            assert_eq!(room["res"]["ok"], json!(true), "room {} reverb ok", nr.id);
            assert_eq!(room["res"]["volume"].as_f64(), Some(nr.area_m2 * h));
            assert_eq!(room["spec"]["volume_m3"].as_f64(), Some(nr.area_m2 * h));
            assert_eq!(room["res"]["bands"].as_array().map(|a| a.len()), Some(6));
            assert_eq!(room["spec"]["uneven"], json!(false));
        }
        // a picked finish, people and an extra absorber; defaultsOnly keeps the model's floor out
        let id0 = named[0].id.clone();
        let picked = json!({"rooms": {&id0: {"floor": "carpet", "wall": "wood-panel", "ceiling": "ceiling-tile", "people": 3, "extra": [{"name": "rug", "a": [1, 2, 3, 4, 5, 6]}]}}});
        let rooms = acoustics_rooms(&mut w, &picked).unwrap();
        let r0 = rooms.iter().find(|r| r["id"] == json!(id0)).unwrap();
        assert_eq!(r0["finishSource"]["floor"], json!("picked"));
        assert_eq!(r0["set"]["floor"], json!("carpet"));
        assert_eq!(r0["set"]["wall"], json!("wood-panel"));
        assert_eq!(r0["set"]["ceiling"], json!("ceiling-tile"));
        assert_eq!(r0["people"], json!(3));
        let extra = r0["spec"]["extra"].as_array().unwrap();
        assert_eq!(extra.len(), 2);
        assert_eq!(extra[0]["name"], json!("rug"));
        assert_eq!(extra[1]["name"], json!("people"));
        assert_eq!(extra[1]["n"].as_f64(), Some(3.0));
        assert_eq!(extra[1]["a"][0].as_f64(), Some(PERSON_ABSORPTION[0] * 3.0));
        // people from settings.people when the room has none
        let people_setting = json!({"people": {&id0: 2}});
        let rooms = acoustics_rooms(&mut w, &people_setting).unwrap();
        let r0 = rooms.iter().find(|r| r["id"] == json!(id0)).unwrap();
        assert_eq!(r0["people"].as_f64(), Some(2.0));
        // fromModel: false -> all defaults unless picked; an unknown finish is a nomaterial result
        let rooms = acoustics_rooms(&mut w, &json!({"fromModel": false})).unwrap();
        assert_eq!(rooms[0]["finishSource"]["wall"], json!("default"));
        let bad = json!({"rooms": {&id0: {"wall": "nope"}}});
        let rooms = acoustics_rooms(&mut w, &bad).unwrap();
        let r0 = rooms.iter().find(|r| r["id"] == json!(id0)).unwrap();
        assert_eq!(r0["res"]["ok"], json!(false));
        assert_eq!(r0["res"]["reason"], json!("nomaterial"));
        assert_eq!(r0["res"]["key"], json!("nope"));
        // env: air off / cold air changes the result
        let base = acoustics_rooms(&mut w, &json!({})).unwrap();
        let hot = acoustics_rooms(&mut w, &json!({"env": {"T": 15, "RH": 70, "p": 95, "air": true}})).unwrap();
        assert_ne!(hot[0]["res"]["mid"]["T"], base[0]["res"]["mid"]["T"]);
        let noair = acoustics_rooms(&mut w, &json!({"env": {"air": false}})).unwrap();
        assert!(noair[0]["res"]["bands"][0]["air"].as_f64() == Some(0.0));
    }
}
