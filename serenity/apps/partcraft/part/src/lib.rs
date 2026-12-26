//! CadCraft L2: PartCraft's engine — the Rust form of the DOM-free modules of PartCraft 0.5
//! (`public_html/assets/apps/partcraft/dev/`), one module per JS file, the same floating-point order, checked against
//! the frozen JS at zero tolerance by `forks/tools/pcdiff.mjs` (`cadcraft-cli part <script.json>`).
//!
//! Units are millimetres; the world is Y up; base planes front = XY (n +Z), top = XZ (n +Y, sketch y = −Z), right = YZ
//! (n +X, sketch x = −Z). The part document is plain JSON (insertion-ordered `serde_json::Value`), as in the JS, so a
//! file read and written back keeps its key order and `toJSON` gives the JS's text byte for byte.
//!
//! - [`part`] (part.js) with [`readers`] (design-features.js, bodies.js, surface.js, sheetmetal.js, rib.js and
//!   threads.js file readers), [`form`] (the form cage reader), [`gdt`], [`bom`], [`configs`];
//! - [`expr`], [`params`], [`params_part`]: the expression language, the parametric engine, the part adapter;
//! - [`sketch`], [`spline`], [`solver`]: the sketcher;
//! - [`threads`]: thread tables, profiles and callouts; [`font`]: Helvetica metrics;
//! - [`kernel`] (kernel.js: `regenerate`, the mesh kernel on cc-manifold, with [`kernel_edge`] for fillet / chamfer /
//!   shell / draft / threads), [`kernel_section`] (drawing.js `meshSection`), [`kernel_asm`] (assembly.js
//!   `interference` and `motionCheck`); exact-only features answer `kernel.feature.not_built` as the 0.5 build does.
//!
//! Where the JS relies on the engine (V8's TypeError texts, `Object.prototype` names in plain-object tables) the
//! behaviour is reproduced where a file can reach it, and otherwise written next to the code as a "Spec gap".

#![forbid(unsafe_code)]
#![deny(clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
// `!(x > y)` is how the JS says "not greater, or NaN": kept as written for parity.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::nonminimal_bool)]
// counts become JS numbers (f64) by design
#![allow(clippy::cast_precision_loss)]
// the JS's shapes are kept (closures over the document, many small arguments)
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

#[allow(unused_imports)]
pub mod analysis;
pub mod asm;
pub mod asm_bom;
pub mod asm_clash;
pub mod asm_clearance;
pub mod asm_config;
pub mod asm_contact;
pub mod asm_contactset;
pub mod asm_couple;
pub mod asm_drag;
pub mod asm_drawing;
pub mod asm_groups;
pub mod asm_holeset;
pub mod asm_links;
pub mod asm_mirror;
pub mod asm_motion;
pub mod asm_numbering;
pub mod asm_pack;
pub mod asm_pack_ops;
pub mod asm_path;
pub mod asm_pattern;
pub mod asm_place;
pub mod asm_print;
pub mod asm_print_plate;
pub mod asm_rest;
pub mod asm_simplify;
pub mod asm_slow;
pub mod asm_states;
pub mod asm_sub;
pub mod asm_tree;
pub mod asm_unload;
pub mod bom;
pub mod cam;
pub mod cam_cycle;
pub mod cam_fixtures;
pub mod cam_fmt;
pub mod cam_holder;
pub mod cam_kin;
pub mod cam_lead;
pub mod cam_machines;
pub mod cam_machlib;
pub mod cam_materials;
pub mod cam_offset;
pub mod cam_origins;
pub mod cam_pattern;
pub mod cam_postdef;
pub mod cam_tabs;
pub mod cam_tools;
pub mod clipboard;
pub mod code_template;
pub mod config_rules;
pub mod configs;
pub mod corner_relief;
pub mod cutter;
pub mod defeature_model;
pub mod deform_body;
pub mod display_units;
pub mod dome;
pub mod drawing;
pub mod drawing_units;
pub mod emboss;
pub mod expect;
pub mod explode;
pub mod export;
pub mod expr;
pub mod extrude_dir;
pub mod faces;
pub mod fastener_check;
pub mod fdlibm;
pub mod font;
pub mod form;
pub mod gdt;
pub mod gear;
pub mod helix;
pub mod i18n;
pub mod ifc_export;
pub mod js;
pub mod jv;
pub mod kerfbend;
pub mod kernel;
pub mod kernel_asm;
pub mod kernel_edge;
pub mod kernel_section;
pub mod knurl;
pub mod laser;
pub mod lineage;
pub mod lipgroove;
pub mod make_rules;
pub mod marking_menu;
pub mod mate_read;
pub mod measure;
pub mod mesh_import;
pub mod meshfaces;
pub mod motion_trace_read;
pub mod my_objects;
pub mod named_views;
pub mod nest;
pub mod nest_stock;
pub mod omap;
pub mod params;
pub mod params_part;
pub mod params_uses;
pub mod part;
pub mod part_notes;
pub mod part_units;
pub mod pcscript;
pub mod print_lists;
pub mod re;
pub mod readers;
pub mod refgeom;
pub mod refpic;
pub mod refpic_file;
pub mod scaleface;
pub mod script;
pub mod script2;
pub mod script3;
pub mod script4;
pub mod script5;
pub mod script6;
pub mod shapes_parts;
pub mod sheet_form;
pub mod sheet_join;
pub mod sheet_limits;
pub mod sheet_mesh;
pub mod sheet_profile;
pub mod sheetmetal;
pub mod sketch;
pub mod sketch_intersect;
pub mod sketch_text;
pub mod sketch_tools;
pub mod solver;
pub mod spline;
pub mod stackup;
pub mod start_offset;
pub mod stdparts;
pub mod taper_mesh;
pub mod text_font;
pub mod thin_region;
pub mod threads;
pub mod topo_refs;
pub mod twist_mesh;
pub mod typed_size;
pub mod undo_report;
pub mod unit_prefs;
pub mod unit_settings;
pub mod unit_table;
pub mod v8json;
pub mod vec;
pub mod viewcube;
