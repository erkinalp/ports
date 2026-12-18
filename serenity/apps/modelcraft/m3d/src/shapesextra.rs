//! shapes-shelf-extra.js (0.14 MW.445, lane 3) — letters A–Z and digits 0–9 with their sizes, five starter models built
//! from the shelf's recipes, the convex picture outline of a kept shape, and My shapes in the browser store. Ported
//! from `modelcraft-v0.14.0/app/shapes-shelf-extra.js`; errors are codes the panel words.

use std::collections::HashMap;

use serde_json::Value;

use crate::shapeshelf::{Param, Shape, default_sizes, make_shape, solid_check};
use crate::vec::{M4, P3, apply};

pub const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
pub fn letter_sizes() -> Vec<Param> {
    vec![
        Param { k: "height", def: 0.3, min: 0.001, max: 1000.0, int: false },
        Param { k: "depth", def: 0.05, min: 0.001, max: 1000.0, int: false },
    ]
}

#[derive(Clone, Debug, PartialEq)]
pub struct StarterPart {
    pub shape: &'static str,
    pub sizes: HashMap<String, f64>,
    pub at: P3,
    pub rz: f64,
}

fn part(shape: &'static str, sizes: &[(&str, f64)], at: P3, rz: f64) -> StarterPart {
    StarterPart { shape, sizes: sizes.iter().map(|(k, v)| (k.to_string(), *v)).collect(), at, rz }
}
fn starter(id: &str) -> Option<Vec<StarterPart>> {
    Some(match id {
        "nameTag" => vec![
            part("roundedRect", &[("width", 0.09), ("height", 0.05), ("corner", 0.2), ("thickness", 0.003)], [0.0, -0.025, 0.0], 0.0),
            part("ring", &[("size", 0.016), ("wall", 0.4), ("thickness", 0.003)], [-0.054, 0.0, 0.0], 0.0),
        ],
        "keyRing" => vec![
            part("ring", &[("size", 0.03), ("wall", 0.12), ("thickness", 0.003)], [0.0, 0.0, 0.0], 0.0),
            part("ring", &[("size", 0.014), ("wall", 0.3), ("thickness", 0.003)], [0.0225, 0.0, 0.0], 0.0),
            part("roundedRect", &[("width", 0.035), ("height", 0.02), ("corner", 0.3), ("thickness", 0.003)], [0.047, -0.01, 0.0], 0.0),
        ],
        "phoneStand" => vec![
            part("box", &[("width", 0.09), ("depth", 0.08), ("height", 0.008)], [0.0, 0.0, 0.0], 0.0),
            part("box", &[("width", 0.09), ("depth", 0.008), ("height", 0.022)], [0.0, -0.036, 0.008], 0.0),
            part("wedge", &[("width", 0.05), ("depth", 0.09), ("height", 0.075)], [0.0, 0.03, 0.008], 90.0),
        ],
        "smallHouse" => vec![
            part("box", &[("width", 4.0), ("depth", 3.0), ("height", 2.6)], [0.0, 0.0, 0.0], 0.0),
            part("roof", &[("width", 4.4), ("length", 3.4), ("height", 1.4)], [0.0, 0.0, 2.6], 90.0),
            part("box", &[("width", 0.9), ("depth", 0.1), ("height", 2.0)], [-0.8, -1.5, 0.0], 0.0),
            part("box", &[("width", 0.8), ("depth", 0.1), ("height", 0.8)], [1.0, -1.5, 1.0], 0.0),
            part("box", &[("width", 0.8), ("depth", 0.1), ("height", 0.8)], [0.0, 1.5, 1.0], 0.0),
        ],
        "pot" => vec![
            part("cylinder", &[("radius", 0.11), ("height", 0.012)], [0.0, 0.0, 0.0], 0.0),
            part("tube", &[("radius", 0.09), ("wall", 0.1), ("height", 0.14)], [0.0, 0.0, 0.012], 0.0),
            part("ring", &[("size", 0.21), ("wall", 0.1), ("thickness", 0.02)], [0.0, 0.0, 0.132], 0.0),
            part("cylinder", &[("radius", 0.08), ("height", 0.1)], [0.0, 0.0, 0.012], 0.0),
        ],
        _ => return None,
    })
}
pub const STARTERS: &[&str] = &["nameTag", "keyRing", "phoneStand", "smallHouse", "pot"];

fn rot_z(deg: f64, at: P3) -> M4 {
    let a = deg * core::f64::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    [c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, at[0], at[1], at[2], 1.0]
}

#[derive(Clone, Debug, PartialEq)]
pub struct StartPart {
    pub shape: &'static str,
    pub solid: Shape,
    pub m: M4,
}

/// The parts of a starter model with their placing matrices, or None for an unknown id.
pub fn start_parts(id: &str) -> Option<Vec<StartPart>> {
    let s = starter(id)?;
    let mut out = Vec::new();
    for p in s {
        let def = default_sizes(p.shape)?;
        let mut all = def;
        all.extend(p.sizes);
        let solid = make_shape(p.shape, Some(&all))?;
        out.push(StartPart { shape: p.shape, solid, m: rot_z(p.rz, p.at) });
    }
    Some(out)
}

/// One solid {pts, faces} from all the parts of a starter model (for its picture), or None.
pub fn start_solid(id: &str) -> Option<Shape> {
    let parts = start_parts(id)?;
    let mut pts: Vec<P3> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    for p in parts {
        let base = pts.len();
        for q in &p.solid.pts {
            pts.push(apply(&p.m, *q));
        }
        for f in &p.solid.faces {
            faces.push(f.iter().map(|i| i + base).collect());
        }
    }
    Some(Shape { pts, faces })
}

/// The convex outline of 2D points, counter-clockwise; fewer than 3 distinct points are returned as they are.
pub fn hull2(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut p: Vec<[f64; 2]> = points.iter().copied().filter(|q| q[0].is_finite() && q[1].is_finite()).collect();
    p.sort_by(|a, b| {
        a[0].partial_cmp(&b[0])
            .unwrap_or(core::cmp::Ordering::Equal)
            .then_with(|| a[1].partial_cmp(&b[1]).unwrap_or(core::cmp::Ordering::Equal))
    });
    p.dedup_by(|a, b| a[0] == b[0] && a[1] == b[1]);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lo: Vec<[f64; 2]> = Vec::new();
    for q in &p {
        while lo.len() >= 2 && cross(lo[lo.len() - 2], lo[lo.len() - 1], *q) <= 0.0 {
            lo.pop();
        }
        lo.push(*q);
    }
    let mut up: Vec<[f64; 2]> = Vec::new();
    for q in p.iter().rev() {
        while up.len() >= 2 && cross(up[up.len() - 2], up[up.len() - 1], *q) <= 0.0 {
            up.pop();
        }
        up.push(*q);
    }
    let mut out: Vec<[f64; 2]> = lo.iter().take(lo.len().saturating_sub(1)).copied().collect();
    out.extend(up.iter().take(up.len().saturating_sub(1)));
    out
}

/// The browser store of My shapes and how many it keeps.
pub const MINE_KEY: &str = "cc-mc-my-shapes";
pub const MINE_MAX: usize = 60;
const MAX_BYTES: usize = 1_500_000;

#[derive(Clone, Debug, PartialEq)]
pub struct MineShape {
    pub id: String,
    pub name: String,
    pub clip: Value,
    pub pic: Vec<[f64; 2]>,
}

/// The browser's storage (getItem / setItem); a refused write is false.
pub trait MineStorage {
    fn get_item(&self, key: &str) -> Option<String>;
    fn set_item(&mut self, key: &str, value: &str) -> bool;
}

pub fn clean_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f || c == '<' || c == '>' { ' ' } else { c }).collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect()
}
fn good_clip(c: &Value) -> bool {
    c.as_object().is_some_and(|o| {
        o.get("format").and_then(Value::as_str) == Some("modelcraft-clip")
            && o.get("version").and_then(Value::as_f64) == Some(1.0)
            && o.get("top").is_some_and(|t| !t.is_null() && t.as_bool() != Some(false))
            && o.get("defs").is_some_and(Value::is_array)
    })
}
fn good_pic(p: &Value) -> Option<Vec<[f64; 2]>> {
    let a = p.as_array()?;
    if a.len() > 400 {
        return None;
    }
    let mut out = Vec::new();
    for q in a {
        let b = q.as_array()?;
        if b.len() != 2 {
            return None;
        }
        let (x, y) = (b[0].as_f64()?, b[1].as_f64()?);
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        out.push([x, y]);
    }
    Some(out)
}

pub fn load_mine(st: &dyn MineStorage) -> Vec<MineShape> {
    let raw = st.get_item(MINE_KEY).unwrap_or_else(|| "[]".to_string());
    let Ok(v) = serde_json::from_str::<Value>(&raw) else { return Vec::new() };
    let Some(arr) = v.as_array() else { return Vec::new() };
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<MineShape> = Vec::new();
    for e in arr {
        let Some(o) = e.as_object() else { continue };
        let Some(id) = o.get("id").and_then(Value::as_str) else { continue };
        let id_ok = id.strip_prefix('s').is_some_and(|d| !d.is_empty() && d.len() <= 12 && d.chars().all(|c| c.is_ascii_digit()));
        let name = clean_name(o.get("name").and_then(Value::as_str).unwrap_or(""));
        let clip = o.get("clip").cloned().unwrap_or(Value::Null);
        if !id_ok || seen.iter().any(|s| s == id) || name.is_empty() || !good_clip(&clip) {
            continue;
        }
        seen.push(id.to_string());
        let pic = o.get("pic").and_then(good_pic).unwrap_or_default();
        out.push(MineShape { id: id.to_string(), name, clip, pic });
        if out.len() >= MINE_MAX {
            break;
        }
    }
    out
}
fn save(st: &mut dyn MineStorage, list: &[MineShape]) -> bool {
    let v: Vec<Value> = list.iter().map(|m| serde_json::json!({"id": m.id, "name": m.name, "clip": m.clip, "pic": m.pic.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>()})).collect();
    st.set_item(MINE_KEY, &Value::Array(v).to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct MineResult {
    pub ok: bool,
    pub list: Vec<MineShape>,
    pub id: Option<String>,
    pub error: Option<&'static str>,
}

/// Keep a shape: name cleaned; `clip` must be a modelcraft-clip; over 1.5 MB tooBig; 60 kept then full.
pub fn keep_mine(st: &mut dyn MineStorage, name: &str, clip: &Value, pic: &[[f64; 2]]) -> MineResult {
    let nm = clean_name(name);
    if nm.is_empty() {
        return MineResult { ok: false, list: Vec::new(), id: None, error: Some("emptyName") };
    }
    if !good_clip(clip) {
        return MineResult { ok: false, list: Vec::new(), id: None, error: Some("noClip") };
    }
    if clip.to_string().len() > MAX_BYTES {
        return MineResult { ok: false, list: Vec::new(), id: None, error: Some("tooBig") };
    }
    let list = load_mine(st);
    if list.len() >= MINE_MAX {
        return MineResult { ok: false, list, id: None, error: Some("full") };
    }
    let mut n = 1usize;
    for e in &list {
        if let Some(x) = e.id.strip_prefix('s').and_then(|d| d.parse::<usize>().ok()) {
            n = n.max(x + 1);
        }
    }
    let id = format!("s{n}");
    let pic = if pic.len() <= 400 && pic.iter().all(|p| p[0].is_finite() && p[1].is_finite()) { pic.to_vec() } else { Vec::new() };
    let mut next = list;
    next.push(MineShape { id: id.clone(), name: nm, clip: clip.clone(), pic });
    if !save(st, &next) {
        return MineResult { ok: false, list: Vec::new(), id: None, error: Some("store") };
    }
    MineResult { ok: true, list: next, id: Some(id), error: None }
}

pub fn rename_mine(st: &mut dyn MineStorage, id: &str, name: &str) -> MineResult {
    let nm = clean_name(name);
    if nm.is_empty() {
        return MineResult { ok: false, list: Vec::new(), id: None, error: Some("emptyName") };
    }
    let list = load_mine(st);
    if !list.iter().any(|e| e.id == id) {
        return MineResult { ok: false, list, id: None, error: Some("gone") };
    }
    let next: Vec<MineShape> = list
        .into_iter()
        .map(|mut e| {
            if e.id == id {
                e.name = nm.clone();
            }
            e
        })
        .collect();
    if !save(st, &next) {
        return MineResult { ok: false, list: Vec::new(), id: None, error: Some("store") };
    }
    MineResult { ok: true, list: next, id: None, error: None }
}

pub fn delete_mine(st: &mut dyn MineStorage, id: &str) -> MineResult {
    let next: Vec<MineShape> = load_mine(st).into_iter().filter(|e| e.id != id).collect();
    if !save(st, &next) {
        return MineResult { ok: false, list: Vec::new(), id: None, error: Some("store") };
    }
    MineResult { ok: true, list: next, id: None, error: None }
}

// the starter solids are checked by the test; keep the checker reachable for the panel
pub fn starter_ok(id: &str) -> bool {
    start_solid(id).is_some_and(|s| solid_check(&s).errors.is_empty())
}
