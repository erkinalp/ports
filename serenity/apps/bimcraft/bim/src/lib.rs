//! CadCraft L4: BimCraft's DOM-free engine modules (CadCraft 0.5, `public_html/assets/apps/bimcraft/dev/`), one for
//! one, at exact parity with the frozen JS (`forks/tools/bimdiff.mjs` runs both on the same jobs and compares the
//! canonical JSON, CSV text and BCF bytes at zero tolerance):
//!
//! - [`model`]: ifc-model.js `load()` — spatial tree, storeys, classes, geometry batches with element runs
//!   (on `cc-io-ifc`: the STEP index, the attributes, the ifc-geom port).
//! - [`api`]: the line objects of cc-ifc's IfcAPI (`GetLine`, `toApi`) the modules read.
//! - [`props`]: ifc-props.js — the property index, Color by, colour schemes.
//! - [`find`] (ifc-find.js), [`qto`] (ifc-qto.js), [`checks`] (ifc-checks.js), [`compare`] (ifc-compare.js),
//!   [`clash`] (clash.js; clash-worker.js is only its worker shell), [`bcf`] + [`xml`] (bcf.js),
//!   [`tree`] (ifc-tree.js), [`vis`] (ifc-vis.js), [`elements`] (ifc-elements.js, the reading half),
//!   [`util`] (ifc-util.js matrices).
//! - [`job`]: parity jobs (JSON in, JSON out) for `cadcraft-cli bim`.
//!
//! Everything read from a file or from storage is hostile: no panics, counts and depths capped, the JS's own caps
//! kept (BCF zips: 20 MB per file, 200 MB total, 5,000 entries, 64 levels, 2,000 topics). No UI toolkit, no clock.

#![forbid(unsafe_code)]
#![deny(clippy::panic, clippy::unimplemented, clippy::todo)]
// `!(x > y)` is how the JS says "not greater, or NaN": kept as written for parity.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod acoustics_model;
pub mod analysis_bim;
pub mod api;
pub mod appraisal;
pub mod arch_curtain_roof_cut;
pub mod arch_floor_falls;
pub mod arch_floor_outline;
pub mod arch_guides;
pub mod arch_planting;
pub mod arch_profiles;
pub mod arch_rooms;
pub mod arch_sweeps;
pub mod arch_symbol_sets;
pub mod bcf;
pub mod beam_cuts;
pub mod carbon;
pub mod carbon_factors;
pub mod carbon_ifc;
pub mod carbon_model;
pub mod carbon_panel;
pub mod checks;
pub mod clash;
pub mod climate;
pub mod climate_fwi;
pub mod climate_morph;
pub mod climate_pack;
pub mod compare;
pub mod ctx_acoustics;
pub mod ctx_acoustics_ir;
pub mod ctx_cloud_crop;
pub mod ctx_cloud_slice;
pub mod ctx_fit_check;
pub mod ctx_furnish;
pub mod curtains;
pub mod curtains_model;
pub mod daylight;
pub mod daylight_bim;
pub mod daylight_ifc;
pub mod daylight_setup;
pub mod daylight_sky;
pub mod digest;
pub mod display_units;
pub mod doc_docx;
pub mod doc_issue_fields;
pub mod doc_issue_history;
pub mod doc_keynotes;
pub mod doc_permit_package;
pub mod doc_query;
pub mod doc_sheet_marks;
pub mod doc_sheet_notes;
pub mod doc_sheet_positions;
pub mod doc_sheet_sets;
pub mod doc_templates;
pub mod doc_view_folders;
pub mod doc_view_looks;
pub mod doc_view_schemes;
pub mod drafting;
pub mod drafting_path;
pub mod drafting_pattern;
pub mod drafting_pieces;
pub mod drafting_spline;
pub mod draw;
pub mod elec_loads;
pub mod elec_wire;
pub mod elements;
pub mod energy;
pub mod energy_bim;
pub mod energy_gather;
pub mod energy_setup;
pub mod export_collada;
pub mod family_categories;
pub mod family_csv;
pub mod family_edit;
pub mod family_model;
pub mod family_ops;
pub mod family_script;
pub mod family_starters;
pub mod family_symbol;
pub mod fee_time;
pub mod find;
pub mod floor_falls_model;
pub mod frame_asce7;
pub mod frame_chart;
pub mod frame_spectrum;
pub mod furnish_model;
pub mod guides_model;
pub mod hatch_patterns;
pub mod job;
pub mod js;
pub mod libitem;
pub mod live_shared;
pub mod mep_autoroute;
pub mod mep_calc_units;
pub mod mep_carrier;
pub mod mep_check;
pub mod mep_connections;
pub mod mep_drainage;
pub mod mep_equipment;
pub mod mep_fixtures;
pub mod mep_flex;
pub mod mep_flow;
pub mod mep_follow;
pub mod mep_from2d;
pub mod mep_gas;
pub mod mep_hvac;
pub mod mep_inline;
pub mod mep_layout;
pub mod mep_loose;
pub mod mep_manifold;
pub mod mep_model;
pub mod mep_network;
pub mod mep_oem;
pub mod mep_pcf;
pub mod mep_photometry;
pub mod mep_pipes;
pub mod mep_plant;
pub mod mep_ports;
pub mod mep_problems;
pub mod mep_reroute;
pub mod mep_route;
pub mod mep_route_gravity;
pub mod mep_route_network;
pub mod mep_route_refrigerant;
pub mod mep_route_systems;
pub mod mep_route_water;
pub mod mep_sizing;
pub mod mep_slope;
pub mod mep_spool_sheet;
pub mod mep_spools;
pub mod mep_standard;
pub mod mep_structure;
pub mod mep_systems;
pub mod mep_ufh_geom;
pub mod mep_ufh_model;
pub mod mep_write;
pub mod model;
pub mod model_floors;
pub mod model_links;
pub mod number_rules;
pub mod number_rules_model;
pub mod people_model;
pub mod pin_core;
pub mod pipe_specs;
pub mod pipe_specs_model;
pub mod pipe_tables;
pub mod props;
pub mod pv_shade;
pub mod pv_string;
pub mod pv_sun;
pub mod pv_yield;
pub mod qto;
pub mod res_elec;
pub mod snap_core;
pub mod snap_feats;
pub mod steel_stair;
pub mod sun;
pub mod tree;
pub mod undo_report;
pub mod unit_prefs;
pub mod unit_table;
pub mod util;
pub mod vis;
pub mod wapi;
pub mod wind_seismic_asce7;
pub mod xml;
