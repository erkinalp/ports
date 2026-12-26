//! CadCraft L1: the 3D model kernel — the Rust form of ModelCraft's (0.5) `model.js` with `vec.js`, `earcut.js` and
//! the words of `i18n.js` it uses.
//!
//! Units and conventions: metres, Z up, X red, Y green, Z blue; matrices are 16 numbers column-major; ids are JS
//! numbers handed out by counters exactly as the JS hands them out (so `f64`); maps keep JS `Map` insertion order
//! ([`omap`]). Every function is ported one for one with the same order of floating-point operations, V8's
//! `Math.hypot` / `Math.round` / `Math.sin` / `Math.cos` ([`js`], [`jsmath`]) and `JSON.stringify`'s number text
//! ([`json`]), and is checked against the frozen JS by `forks/tools/mdiff.mjs` (`cadcraft-cli m3d`) at zero tolerance.
//!
//! - [`def`]: definitions (vertices, edges, faces, placements, smooth-curve points) and their basic queries.
//! - [`edges`]: addEdge / reface / cleanup / soften / smooth normals — the sticky geometry.
//! - [`ops`]: push/pull, erase, move/rotate/scale/flip, copy, shapes, curves, smooth curves, hide, follow me.
//! - [`offset`], [`paint`], [`solids`], [`mesh`] (meshDef / edgesDef / worldTriangles / intersectFaces).
//! - [`model`]: the Model — undo / redo / amend / previews over JSON snapshots, groups and components, tags,
//!   sections, axes, scenes, lamps, guides, clipboard; [`dims`]: dimensions; [`file`]: toJSON / load.
//! - [`model_extra`]: the 0.7–0.16 additions — the divide cluster, multi-face Follow me, `invertHidden`, the
//!   whole-object colour scope, group-mods and baked-map helpers.
//! - [`mesh_def`]: the mesh ↔ push/pull bridge (`geometryFromMesh`, `meshFromGeometry`, `meshGeometry`).
//! - [`block_build`]: Build from blocks (0.13 MW.112) — `fillGrid` on a cell grid, `blocksTris`, `layBricks` courses
//!   and bond, `brickTris` with studs, `studPrisms` / `courseTris` and the brick counts.
//! - [`lamp_solid`]: the lamp shade and the night light (0.15 MW.806) — `shadeSolid` (the wall plus a fitter ring on
//!   spokes unioned), `nightSolids` (a base with a pocket and cable notch, and a closed shade), `bulbShape` and
//!   `bulbGap` for the bulb clearance, on the vase's body and cross-section (`vase-solid.js`).
//! - [`scatter_copies`]: scatter copies (0.13 MW.116; 0.16 MW.1146) — where copies stand over faces or a ground
//!   shape (`scatterRandom` with a seeded mulberry, `minDist` and a `thick` pattern mask; `scatterSunflower`,
//!   `scatterSpiral`, `tufts`), how each is sized and turned (`vary`), the pattern, `areaOfFaces`/`areaOfShape` and
//!   `pickWeighted`.
//! - [`script`]: the op-script runner behind `cadcraft-cli m3d` and the parity harness.
//!
//! Where the JS would throw a TypeError on input it does not expect, the port returns [`error::Error::Type`]; where
//! the JS relies on the engine (V8's sort, its stack depth, `Date.now` in a session id) the difference is written next
//! to the code as a "Spec gap".

#![forbid(unsafe_code)]
#![deny(clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
// `!(x > y)` is how the JS says "not greater, or NaN": kept as written for parity.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
// ids and counts are JS numbers (f64) by design
#![allow(clippy::cast_precision_loss)]

#[allow(unused_imports)]
pub mod attrs;
pub mod bclass;
pub mod block_build;
pub mod bvh;
pub mod bvh_core;
pub mod bvh_scene;
pub mod bvh_wide;
pub mod cutlist;
pub mod def;
pub mod dense;
pub mod dims;
pub mod earcut;
pub mod edges;
pub mod engines;
pub mod error;
pub mod exr_cube;
pub mod exr_hdr;
pub mod exr_util;
pub mod exr_write;
pub mod faceangle;
pub mod file;
pub mod freehand;
pub mod gridbin;
pub mod hull;
pub mod i18n;
pub mod js;
pub mod jsmath;
pub mod json;
pub mod keep_copy;
pub mod lamp_solid;
pub mod lencalc;
pub mod looks;
pub mod loopcut;
pub mod lumber_sizes;
pub mod materials;
pub mod mesh;
pub mod mesh_bake;
pub mod mesh_curve;
pub mod mesh_def;
pub mod mesh_inflate;
pub mod mesh_lasso;
pub mod mesh_modifiers;
pub mod mesh_ops;
pub mod mesh_paint;
pub mod mesh_paint_select;
pub mod mesh_pattern;
pub mod mesh_pick;
pub mod mesh_primitives;
pub mod mesh_reduce;
pub mod mesh_relief;
pub mod mesh_remesh;
pub mod mesh_sculpt;
pub mod mesh_select;
pub mod mesh_sets;
pub mod mesh_uv;
pub mod mesh_ws;
pub mod meshin;
pub mod model;
pub mod model_extra;
pub mod myobjects_folders;
pub mod nurbs_analysis;
pub mod nurbs_basis;
pub mod nurbs_construct;
pub mod nurbs_curve;
pub mod nurbs_fit;
pub mod nurbs_surface;
pub mod nurbs_vec;
pub mod offset;
pub mod omap;
pub mod ops;
pub mod paint;
pub mod part;
pub mod photo_match;
pub mod pictureframe;
pub mod pinned_sizes;
pub mod pt_adapt;
pub mod pt_bsdf;
pub mod pt_camera;
pub mod pt_caustic;
pub mod pt_denoise;
pub mod pt_ggx;
pub mod pt_ies;
pub mod pt_lights;
pub mod pt_lighttree;
pub mod pt_mix;
pub mod pt_output;
pub mod pt_pack;
pub mod pt_post;
pub mod pt_ref;
pub mod pt_sampler;
pub mod pt_sky;
pub mod pt_spec;
pub mod pt_tables;
pub mod pt_volume;
pub mod report;
pub mod scale_factors;
pub mod scatter_copies;
pub mod script;
pub mod shading_bake;
pub mod shading_compile;
pub mod shading_decal;
pub mod shading_graph;
pub mod shading_images;
pub mod shading_lib;
pub mod shading_nodes;
pub mod shading_texset;
pub mod shading_wgsl;
pub mod shapesextra;
pub mod shapeshelf;
pub mod shapesplace;
pub mod soften;
pub mod solids;
pub mod sort;
pub mod subdiv;
pub mod textures;
pub mod undo_report;
pub mod unit_prefs;
pub mod unit_table;
pub mod units;
pub mod variables;
pub mod vase;
pub mod vec;
pub mod weld;
pub mod woodjoint;
pub mod workspaces;
pub mod wrap;

pub use def::Def;
pub use error::{Error, Res};
pub use model::Model;
pub use ops::Sel;
