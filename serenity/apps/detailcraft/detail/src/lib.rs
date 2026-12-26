//! CadCraft L3: DetailCraft's engine — the Rust form of the DOM-free modules of DetailCraft 0.5
//! (`public_html/assets/apps/detailcraft/dev/`), one module per JS file, the same floating-point order, checked
//! against the frozen JS at zero tolerance by `forks/tools/dcdiff.mjs` (`cadcraft-cli detail <script.json>`).
//!
//! Millimetres throughout, z up. The model's state ([`store::State`]) is the JS's plain object: its members,
//! connections and footings held as compact records ([`jv::JVal`]: no map, no allocation per key or per word), every
//! other field as JSON; its text is the JS's, byte for byte, so the untrusted-file checks ([`model::read_model`]),
//! the undo snapshots, the saved file and Studio Live are the JS's own. The derived modules read it through typed
//! views ([`state`]).
//!
//! - [`sections`] (the shared section table) + [`profiles`], [`geom`], [`model`], [`connections`], [`build`],
//!   [`marks`], [`rebar`], [`stair`], [`csv`], [`zip`], [`sample`] …
//! - [`script`]: the call-script runner behind `cadcraft-cli detail` and the parity harness.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
// `!(x > y)` is how the JS says "not greater, or NaN": kept as written for parity.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::nonminimal_bool)]
// counts become JS numbers (f64) by design
#![allow(clippy::cast_precision_loss)]
#![allow(clippy::type_complexity, clippy::too_many_arguments, clippy::too_many_lines)]

pub mod agents;
pub mod analysis;
pub mod areaclip;
pub mod autopilot;
pub mod build;
pub mod builtup;
pub mod clash;
pub mod clipboard;
pub mod congestion;
pub mod conn_templates;
pub mod connections;
pub mod constructability;
pub mod corbel;
pub mod csv;
pub mod cutfile;
pub mod display;
pub mod drawings;
pub mod elevdepth;
pub mod erection;
pub mod fem_bim;
pub mod fem_dyn;
pub mod fem_frame;
pub mod fem_frame_dyn;
pub mod fem_hinge;
pub mod fem_linalg;
pub mod fem_model;
pub mod fem_push;
pub mod fem_shell;
pub mod fem_stories;
pub mod fem_tet10;
pub mod field_details;
pub mod foundation;
pub mod frame_concrete;
pub mod frame_design;
pub mod frame_design_aisc;
pub mod frame_design_en;
pub mod frame_design_hollow;
pub mod frame_joint_en;
pub mod frame_model;
pub mod frame_solve;
pub mod frame_weld;
pub mod framing;
pub mod geom;
pub mod i18n;
pub mod ids_access;
pub mod ids_check;
pub mod ids_ids;
pub mod ids_problems;
pub mod ids_record;
pub mod ids_session;
pub mod ids_values;
pub mod ids_xml;
pub mod ids_xsd_regex;
pub mod ifc_outline;
pub mod ifc_schema;
pub mod issue_history;
pub mod issues;
pub mod joint_check;
pub mod js;
pub mod jv;
pub mod kiss;
pub mod lasso_core;
pub mod live_state;
pub mod loads_asce7;
pub mod loads_sources;
pub mod marks;
pub mod model;
pub mod myobjects;
pub mod nest;
pub mod nest_splice;
pub mod numtext;
pub mod object_picture;
pub mod paper;
pub mod pdf;
pub mod picture;
pub mod plantsteel;
pub mod plate_bim;
pub mod plate_draw;
pub mod plate_fem;
pub mod plate_mesh;
pub mod plate_model;
pub mod plate_shape;
pub mod plate_solve;
pub mod prep;
pub mod profiles;
pub mod rc;
pub mod rc_design;
pub mod rc_detail;
pub mod read_typed;
pub mod rebar;
#[cfg(any(test, feature = "reference"))]
#[doc(hidden)]
pub mod reference;
pub mod report;
pub mod sample;
pub mod script;
pub mod script_draw;
pub mod script_edit;
mod section_rows;
pub mod sections;
pub mod seismic_asce7;
pub mod shop;
pub mod solidview;
pub mod spectrum_asce7;
pub mod stair;
pub mod state;
pub mod steelstair;
pub mod store;
pub mod supply;
pub mod transform;
pub mod undo_report;
pub mod unit_prefs;
pub mod unit_table;
pub mod usd_build;
pub mod usd_codec;
pub mod usd_geom;
pub mod usd_m3d;
pub mod usd_scene;
pub mod usd_sdf;
pub mod usd_stage;
pub mod usd_usda;
pub mod usda_read;
pub mod usdc_read;
pub mod usdc_write;
pub mod usdz;
pub mod weld_list;
pub mod wind_asce7;
pub mod winsel;
pub mod zip;
