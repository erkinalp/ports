//! terrain-objects.js — the design objects a terrain can be made of (0.13 FX.778), and the join of their parts.

use crate::i18n::t;
use crate::js::{arr, string_of, truthy};
use crate::re;
use crate::tin::Surface;
use serde_json::{Value, json};

pub const OBJECT_KINDS: [&str; 4] = ["pad", "corridor", "feature", "group"];
pub const MAX_OBJECTS: usize = 50;

fn key_ok(kind: &str, id: &str) -> bool {
    match kind {
        "feature" => crate::js::test(re!(r"^f\d{1,16}$"), id),
        "group" => crate::js::test(re!(r"^fg\d{1,16}$"), id),
        _ => crate::js::test(re!(r"^[A-Za-z]{1,8}\d{1,16}$"), id),
    }
}

/// `cleanObjects(list)` (untrusted: the project file).
pub fn clean_objects(a: Option<&Value>, max: usize) -> Vec<Value> {
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Value> = Vec::new();
    for o in arr(a).iter().take(max * 2) {
        let Some(kind) = o.get("kind").and_then(Value::as_str).filter(|k| OBJECT_KINDS.contains(k)) else { continue };
        let id = string_of(o.get("id"));
        if !key_ok(kind, &id) || seen.contains(&format!("{kind}:{id}")) {
            continue;
        }
        seen.push(format!("{kind}:{id}"));
        out.push(json!({ "kind": kind, "id": id }));
        if out.len() >= max {
            break;
        }
    }
    out
}

/// A terrain-shaped build (the result of `objectPart` / `joinedBuild`): its surface and figures.
#[derive(Debug)]
pub struct TerrainShape {
    pub surface: Option<Surface>,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
    pub outer: Option<Vec<crate::geo::P3>>,
    pub holes: Vec<Vec<crate::geo::P3>>,
    pub stats: Option<Value>,
    pub counts_features: usize,
    pub counts_points: usize,
    pub data_breaklines: Vec<Value>,
    pub data_points: Vec<Value>,
    pub object: Option<Value>,
    pub gone: bool,
    pub parts: Vec<TerrainShape>,
    pub clipped: bool,
}
impl TerrainShape {
    pub fn failed(obj: Option<Value>, problems: Vec<String>) -> TerrainShape {
        TerrainShape {
            surface: None,
            problems,
            notes: Vec::new(),
            outer: None,
            holes: Vec::new(),
            stats: None,
            counts_features: 0,
            counts_points: 0,
            data_breaklines: Vec::new(),
            data_points: Vec::new(),
            object: obj,
            gone: false,
            parts: Vec::new(),
            clipped: false,
        }
    }
    pub fn j(&self) -> Value {
        json!({
            "surface": self.surface.as_ref().map(crate::script_ops::surface_view),
            "problems": self.problems, "notes": self.notes,
            "outer": self.outer.as_ref().map(|o| o.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>()),
            "holes": self.holes.iter().map(|h| h.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "stats": self.stats,
            "counts": { "features": self.counts_features, "points": self.counts_points },
            "data": { "breaklines": self.data_breaklines, "points": self.data_points },
            "object": self.object,
            "parts": self.parts.iter().map(|p| p.j()).collect::<Vec<_>>(),
        })
    }
}

/// `joinParts(parts, problems, notes)`: the parts of a terrain joined into one build.
pub fn join_parts(parts: Vec<TerrainShape>, problems: Vec<String>, notes: Vec<String>) -> TerrainShape {
    if parts.is_empty() {
        let mut b = TerrainShape::failed(None, if problems.is_empty() { vec![t("tn.err.empty", &[])] } else { problems });
        b.notes = notes;
        return b;
    }
    let mut surface = parts.first().and_then(|p| p.surface.clone());
    if parts.len() > 1 {
        let mut pts: Vec<Option<crate::geo::P3>> = Vec::new();
        let mut faces: Vec<Vec<f64>> = Vec::new();
        for p in &parts {
            if let Some(s) = &p.surface {
                let (fp, ff) = s.to_faces();
                let off = pts.len() as f64;
                for q in fp {
                    pts.push(Some(q));
                }
                for f in ff {
                    faces.push(vec![off + f[0] as f64, off + f[1] as f64, off + f[2] as f64]);
                }
            }
        }
        let r = crate::tin::surface_from_faces(&pts, &faces);
        if let Some(s) = r.surface {
            surface = Some(s);
        } else {
            let _ = r.report.errors;
        }
    }
    let Some(s) = surface.as_ref() else {
        let mut b = TerrainShape::failed(None, vec![t("tn.err.empty", &[])]);
        b.notes = notes;
        return b;
    };
    let st = s.stats();
    let all_outer: Vec<crate::geo::P2> =
        parts.iter().filter_map(|p| p.outer.as_ref()).flat_map(|o| o.iter().map(|q| crate::geo::P2 { x: q.x, y: q.y })).collect();
    let outer: Option<Vec<crate::geo::P3>> = if parts.len() == 1 {
        parts.first().and_then(|p| p.outer.clone())
    } else {
        Some(
            crate::tin::convex_hull(&all_outer)
                .into_iter()
                .map(|q| crate::geo::P3 { x: q.x, y: q.y, z: s.elevation_at(q.x, q.y, 1e-6).unwrap_or(0.0) })
                .collect(),
        )
    };
    let holes = if parts.len() == 1 { parts.first().map(|p| p.holes.clone()).unwrap_or_default() } else { Vec::new() };
    let mut joined_notes = notes;
    for p in &parts {
        joined_notes.extend(p.notes.clone());
    }
    let data_breaklines = parts.iter().flat_map(|p| p.data_breaklines.clone()).collect();
    let data_points = parts.iter().flat_map(|p| p.data_points.clone()).collect();
    TerrainShape {
        surface: Some(s.clone()),
        problems: Vec::new(),
        notes: joined_notes,
        outer,
        holes,
        stats: Some(
            json!({ "points": st.points, "triangles": st.triangles, "minZ": st.min_z, "maxZ": st.max_z, "area2d": st.area2d, "area3d": st.area3d }),
        ),
        counts_features: parts.iter().map(|p| p.counts_features).sum(),
        counts_points: parts.iter().map(|p| p.counts_points).sum(),
        data_breaklines,
        data_points,
        object: None,
        gone: false,
        parts,
        clipped: false,
    }
}

#[allow(dead_code)]
fn _unused(v: Option<&Value>) -> bool {
    truthy(v)
}
