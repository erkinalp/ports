//! `render/materials.js` (0.5 RC.11 / RC.7, 0.7 MT.1/MT.6, 0.14 MW.521) — the material library: wood, brick, siding,
//! roofing, stone, tile, concrete, finishes, ground, glass, gems and metal. No DOM. Ported from
//! `modelcraft-v0.14.0/app/render/materials.js`: CATEGORIES, MATERIALS, material, isMaterialId, the open file's node
//! materials (setDocumentMaterials, documentMaterials, onMaterialsChanged, materialLayers), its decals
//! (setDocumentDecals, documentDecals) and the planar UV mapping (planarUV, planarUVs).

use std::cell::RefCell;
use std::sync::{Arc, OnceLock};

use crate::js;
use serde_json::Value;

pub const CATEGORIES: [&str; 11] =
    ["brick", "siding", "roofing", "wood", "stone", "tile", "concrete", "finish", "ground", "glass", "metal"];

/// A material's texture spec (`tex`): kind-specific options as the JS object carries them.
#[derive(Clone, Debug, PartialEq)]
pub struct TexSpec {
    pub kind: String,
    pub color: String,
    pub mortar: Option<String>,
    pub size: [f64; 2],
    pub seed: i32,
    pub boards: Option<i32>,
    pub rows: Option<i32>,
    pub tabs: Option<i32>,
    pub panels: Option<i32>,
    pub grain: bool,
    pub figure: Option<f64>,
    pub ashlar: bool,
    pub cells: Option<i32>,
    pub tiles: Option<i32>,
    pub grout: Option<String>,
    pub rough: Option<f64>,
    pub ties: bool,
}

/// The baked layers of a node material (§ 6.6, as `shading/doc.js`'s entry `layers(size)` returns them).
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialLayers {
    pub base: Option<Vec<u8>>,
    pub data: Option<Vec<u8>>,
    pub emit: Option<Vec<u8>>,
    pub size: [f64; 2],
    pub rough: bool,
    pub normal: bool,
    pub metal: bool,
    pub opacity: bool,
    pub mapping: i32,
    pub sharpness: f64,
    pub normal_strength: f64,
}

/// One material entry: a library entry, or one of the open file's node materials (cat `mine`)
/// with its `pbr` parameters and a `layers(size)` bake.
#[derive(Clone)]
pub struct MaterialEntry {
    pub id: String,
    pub cat: String,
    pub name: String,
    pub color: String,
    pub rough: f64,
    pub metal: f64,
    pub glass: f64,
    pub tex: Option<TexSpec>,
    pub bump: f64,
    pub ior: Option<f64>,
    pub disp: Option<f64>,
    pub node: bool,
    pub pbr: Option<Value>,
    pub mapping: Option<i32>,
    pub size: Option<[f64; 2]>,
    pub rev: Option<i64>,
    pub layers: Option<Arc<dyn Fn(usize) -> Option<MaterialLayers> + Send + Sync>>,
}

impl std::fmt::Debug for MaterialEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MaterialEntry")
            .field("id", &self.id)
            .field("cat", &self.cat)
            .field("color", &self.color)
            .field("rough", &self.rough)
            .field("metal", &self.metal)
            .field("glass", &self.glass)
            .field("tex", &self.tex)
            .field("bump", &self.bump)
            .field("ior", &self.ior)
            .field("disp", &self.disp)
            .finish_non_exhaustive()
    }
}

fn tex(kind: &str, color: &str, size: [f64; 2], seed: i32, f: impl FnOnce(&mut TexSpec)) -> Option<TexSpec> {
    let mut t = TexSpec {
        kind: kind.to_string(),
        color: color.to_string(),
        mortar: None,
        size,
        seed,
        boards: None,
        rows: None,
        tabs: None,
        panels: None,
        grain: false,
        figure: None,
        ashlar: false,
        cells: None,
        tiles: None,
        grout: None,
        rough: None,
        ties: false,
    };
    f(&mut t);
    Some(t)
}

fn m(id: &str, cat: &str, color: &str, look: [f64; 3], tex: Option<TexSpec>, bump: f64) -> MaterialEntry {
    MaterialEntry {
        id: id.to_string(),
        cat: cat.to_string(),
        name: String::new(),
        color: color.to_string(),
        rough: look[0],
        metal: look[1],
        glass: look[2],
        tex,
        bump,
        ior: None,
        disp: None,
        node: false,
        pbr: None,
        mapping: None,
        size: None,
        rev: None,
        layers: None,
    }
}

fn gem(id: &str, color: &str, ior: f64, abbe: f64) -> MaterialEntry {
    let mut e = m(id, "glass", color, [0.02, 0.0, 0.95], None, 0.6);
    e.ior = Some(ior);
    e.disp = Some(abbe);
    e
}

fn build_library() -> Vec<MaterialEntry> {
    vec![
        m(
            "brick-red",
            "brick",
            "#94503c",
            [0.85, 0.0, 0.0],
            tex("brick", "#9c4a35", [0.9, 0.6], 11, |t| t.mortar = Some("#bdb5a8".into())),
            0.6,
        ),
        m(
            "brick-brown",
            "brick",
            "#6f4a38",
            [0.85, 0.0, 0.0],
            tex("brick", "#6e4632", [0.9, 0.6], 12, |t| t.mortar = Some("#a9a095".into())),
            0.6,
        ),
        m(
            "brick-buff",
            "brick",
            "#c1a47c",
            [0.85, 0.0, 0.0],
            tex("brick", "#c9a777", [0.9, 0.6], 13, |t| t.mortar = Some("#d8d0c2".into())),
            0.6,
        ),
        m(
            "brick-painted",
            "brick",
            "#e3dfd6",
            [0.75, 0.0, 0.0],
            tex("brick", "#e8e4dc", [0.9, 0.6], 14, |t| t.mortar = Some("#d6d0c5".into())),
            0.4,
        ),
        m("block-gray", "brick", "#a4a19b", [0.9, 0.0, 0.0], tex("block", "#a7a49e", [0.8, 0.8], 15, |_| {}), 0.6),
        m("siding-white", "siding", "#e8e4dc", [0.55, 0.0, 0.0], tex("siding", "#eeeae2", [1.2, 1.2], 21, |t| t.boards = Some(8)), 0.8),
        m("siding-gray", "siding", "#949ca0", [0.55, 0.0, 0.0], tex("siding", "#9aa3a6", [1.2, 1.2], 22, |t| t.boards = Some(8)), 0.8),
        m("siding-blue", "siding", "#6f8597", [0.55, 0.0, 0.0], tex("siding", "#748b9e", [1.2, 1.2], 23, |t| t.boards = Some(8)), 0.8),
        m(
            "siding-cedar",
            "siding",
            "#9a6542",
            [0.7, 0.0, 0.0],
            tex("siding", "#a0673f", [1.2, 1.2], 24, |t| {
                t.boards = Some(8);
                t.grain = true;
            }),
            0.8,
        ),
        m(
            "shingles-gray",
            "roofing",
            "#5c5e61",
            [0.92, 0.0, 0.0],
            tex("shingles", "#5f6164", [2.0, 1.14], 31, |t| {
                t.rows = Some(8);
                t.tabs = Some(6);
            }),
            0.6,
        ),
        m(
            "shingles-brown",
            "roofing",
            "#584536",
            [0.92, 0.0, 0.0],
            tex("shingles", "#5a4535", [2.0, 1.14], 32, |t| {
                t.rows = Some(8);
                t.tabs = Some(6);
            }),
            0.6,
        ),
        m(
            "shingles-cedar",
            "roofing",
            "#86593c",
            [0.85, 0.0, 0.0],
            tex("shingles", "#8a5a3b", [1.8, 1.0], 33, |t| {
                t.rows = Some(8);
                t.tabs = Some(12);
            }),
            0.6,
        ),
        m("roof-metal", "roofing", "#4b5a63", [0.4, 0.6, 0.0], tex("seam", "#4b5a63", [1.6, 1.6], 34, |t| t.panels = Some(4)), 0.5),
        m(
            "tile-roof",
            "roofing",
            "#a3583a",
            [0.7, 0.0, 0.0],
            tex("shingles", "#b0603e", [1.5, 1.5], 35, |t| {
                t.rows = Some(6);
                t.tabs = Some(5);
            }),
            0.6,
        ),
        m("wood-oak", "wood", "#a97c4f", [0.55, 0.0, 0.0], tex("planks", "#b58552", [2.4, 0.84], 41, |t| t.boards = Some(6)), 0.3),
        m("wood-walnut", "wood", "#644633", [0.5, 0.0, 0.0], tex("planks", "#6b4a32", [2.4, 0.84], 42, |t| t.boards = Some(6)), 0.3),
        m(
            "wood-pine",
            "wood",
            "#c9a675",
            [0.6, 0.0, 0.0],
            tex("planks", "#d4b07a", [2.4, 0.84], 43, |t| {
                t.boards = Some(6);
                t.figure = Some(0.8);
            }),
            0.3,
        ),
        m(
            "wood-deck",
            "wood",
            "#938776",
            [0.8, 0.0, 0.0],
            tex("planks", "#9b8f7f", [2.4, 0.56], 44, |t| {
                t.boards = Some(4);
                t.rough = Some(0.8);
            }),
            0.6,
        ),
        m("stone-field", "stone", "#8b867c", [0.85, 0.0, 0.0], tex("stone", "#8f8a80", [1.2, 1.2], 51, |t| t.cells = Some(7)), 0.9),
        m(
            "stone-limestone",
            "stone",
            "#c8bb9f",
            [0.8, 0.0, 0.0],
            tex("stone", "#cdbfa3", [1.5, 1.5], 52, |t| {
                t.ashlar = true;
                t.rows = Some(5);
            }),
            0.6,
        ),
        m(
            "stone-slate",
            "stone",
            "#53585d",
            [0.6, 0.0, 0.0],
            tex("stone", "#555a60", [1.2, 1.2], 53, |t| {
                t.ashlar = true;
                t.rows = Some(6);
                t.mortar = Some("#3f4246".into());
            }),
            0.5,
        ),
        m(
            "tile-white",
            "tile",
            "#e6e3dc",
            [0.2, 0.0, 0.0],
            tex("tile", "#eceae4", [1.2, 1.2], 61, |t| {
                t.tiles = Some(4);
                t.rough = Some(0.2);
            }),
            0.3,
        ),
        m(
            "tile-terracotta",
            "tile",
            "#b2633f",
            [0.6, 0.0, 0.0],
            tex("tile", "#b8653f", [1.2, 1.2], 62, |t| {
                t.grout = Some("#c9bfae".into());
                t.tiles = Some(4);
                t.rough = Some(0.6);
            }),
            0.4,
        ),
        m(
            "tile-gray",
            "tile",
            "#7e8185",
            [0.35, 0.0, 0.0],
            tex("tile", "#83868a", [1.2, 1.2], 63, |t| {
                t.grout = Some("#a5a39e".into());
                t.tiles = Some(2);
                t.rough = Some(0.35);
            }),
            0.3,
        ),
        m("concrete", "concrete", "#aeaaa3", [0.85, 0.0, 0.0], tex("concrete", "#b3afa8", [2.0, 2.0], 71, |_| {}), 0.4),
        m("concrete-ties", "concrete", "#a5a29c", [0.85, 0.0, 0.0], tex("concrete", "#aaa7a1", [1.2, 1.2], 72, |t| t.ties = true), 0.5),
        m("stucco-white", "finish", "#e3ddd1", [0.9, 0.0, 0.0], tex("stucco", "#e7e1d5", [1.0, 1.0], 81, |_| {}), 0.5),
        m("stucco-sand", "finish", "#d0bd9b", [0.9, 0.0, 0.0], tex("stucco", "#d6c3a0", [1.0, 1.0], 82, |_| {}), 0.5),
        m("grass", "ground", "#5a7a39", [0.95, 0.0, 0.0], tex("grass", "#5d7f3a", [2.0, 2.0], 91, |_| {}), 0.4),
        m("gravel", "ground", "#968f84", [0.95, 0.0, 0.0], tex("gravel", "#9a948a", [1.0, 1.0], 92, |_| {}), 1.0),
        m("glass-clear", "glass", "#c9dbe6", [0.04, 0.0, 0.85], None, 0.6),
        m("glass-tinted", "glass", "#6f8796", [0.04, 0.0, 0.7], None, 0.6),
        gem("gem-diamond", "#f4f8ff", 2.417, 55.0),
        m("metal-steel", "metal", "#9aa0a6", [0.35, 1.0, 0.0], None, 0.6),
        m("metal-dark", "metal", "#3d4247", [0.45, 1.0, 0.0], None, 0.6),
    ]
}

/// `MATERIALS`: the library's material entries (in library order).
pub fn materials() -> &'static [MaterialEntry] {
    static LIB: OnceLock<Vec<MaterialEntry>> = OnceLock::new();
    LIB.get_or_init(build_library)
}

/// `material(id)`: the library's entry, else the open file's own; null for anything else.
pub fn material(id: &str) -> Option<MaterialEntry> {
    if let Some(e) = materials().iter().find(|e| e.id == id) {
        return Some(e.clone());
    }
    with_store(|s| s.mine.iter().find(|e| e.id == id).cloned())
}

/// `isMaterialId(id)`: a library id or one of the open file's own.
pub fn is_material_id(id: &str) -> bool {
    materials().iter().any(|e| e.id == id) || with_store(|s| s.mine.iter().any(|e| e.id == id))
}

fn is_library_id(id: &str) -> bool {
    materials().iter().any(|e| e.id == id)
}

struct Store {
    mine: Vec<MaterialEntry>,
    decals: Vec<Value>,
    listeners: Vec<(usize, Arc<dyn Fn() + Send + Sync>)>,
    next_id: usize,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store { mine: Vec::new(), decals: Vec::new(), listeners: Vec::new(), next_id: 1 });
}

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    STORE.with(|s| f(&mut s.borrow_mut()))
}

fn notify(store: &Store) {
    for (_, fn_) in &store.listeners {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fn_()));
    }
}

/// `setDocumentMaterials(entries)`: the open file's node materials. Ids the library already uses are left out.
pub fn set_document_materials(entries: &[MaterialEntry]) {
    with_store(|s| {
        s.mine.clear();
        for e in entries {
            if !is_library_id(&e.id) {
                s.mine.push(e.clone());
            }
        }
        notify(s);
    });
}

/// `documentMaterials()`: the open file's node materials.
pub fn document_materials() -> Vec<MaterialEntry> {
    with_store(|s| s.mine.clone())
}

/// `onMaterialsChanged(fn)`: called after setDocumentMaterials (and setDocumentDecals); returns an unsubscribe token.
pub fn on_materials_changed(f: Arc<dyn Fn() + Send + Sync>) -> usize {
    with_store(|s| {
        let id = s.next_id;
        s.next_id += 1;
        s.listeners.push((id, f));
        id
    })
}

/// Drop a listener registered with `on_materials_changed` (the JS unsubscribe closure).
pub fn off_materials_changed(id: usize) {
    with_store(|s| s.listeners.retain(|(k, _)| *k != id));
}

/// `setDocumentDecals(list)`: the open file's decals (MT.6); listeners are told as for the materials.
pub fn set_document_decals(list: &[Value]) {
    with_store(|s| {
        s.decals = list.to_vec();
        notify(s);
    });
}

/// `documentDecals()`.
pub fn document_decals() -> Vec<Value> {
    with_store(|s| s.decals.clone())
}

/// `materialLayers(id, size = 512)`: a node material's baked layers, or None for a library id / no layers.
pub fn material_layers(id: &str, size: usize) -> Option<MaterialLayers> {
    with_store(|s| s.mine.iter().find(|e| e.id == id).and_then(|e| e.layers.as_ref()).and_then(|f| f(size)))
}

fn vdot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn vcross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `planarUV(p, n, up = [0, 0, 1])`: u level along the surface, v up it (metres). n need not be unit length.
pub fn planar_uv(p: [f64; 3], n: [f64; 3], up: [f64; 3]) -> [f64; 2] {
    let nl = js::hypot3(n[0], n[1], n[2]);
    let nl = if nl != 0.0 { nl } else { 1.0 };
    let (nx, ny, nz) = (n[0] / nl, n[1] / nl, n[2] / nl);
    let ud = nx * up[0] + ny * up[1] + nz * up[2];
    if ud.abs() > 0.999 {
        // a level surface: u along the first axis square to up (X for Z up and for Y up), v along the other
        let u = if up[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let v = vcross(up, u); // up × u
        return [vdot(p, u), vdot(p, v)];
    }
    // u = up × n (level, along the surface), v = n × u (up the surface)
    let mut u = vcross(up, [nx, ny, nz]);
    let ul = js::hypot3(u[0], u[1], u[2]);
    u = [u[0] / ul, u[1] / ul, u[2] / ul];
    let v = vcross([nx, ny, nz], u);
    [vdot(p, u), vdot(p, v)]
}

/// `planarUVs(positions, normals, up = [0, 0, 1], scale = [1, 1])`: the mapping for every vertex of a mesh.
pub fn planar_uvs(positions: &[f64], normals: &[f64], up: [f64; 3], scale: [f64; 2]) -> Vec<f32> {
    let n = positions.len() / 3;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let [u, v] = planar_uv(
            [positions[i * 3], positions[i * 3 + 1], positions[i * 3 + 2]],
            [normals[i * 3], normals[i * 3 + 1], normals[i * 3 + 2]],
            up,
        );
        out.push((u / scale[0]) as f32);
        out.push((v / scale[1]) as f32);
    }
    out
}
